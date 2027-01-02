"""A report's one-screen summary (summary.json in every report zip; docs/NETPLAY.md "Problem reports", "What a desync
report needs to be replayed"): what the developers read first and what tools/dev/fetch_reports.py compares slot by slot.

Made from machine.json (machine.report_files: the cached PC facts and the game's cheap files) and the game folder's
small files, never from the X4 log's middle: the release and the gate's SHA-256, this PC's X4 (build, size, SHA-256,
Steam build, language), its DLCs and other extensions, the session's switches (the gate's DEFAULTS digest and the
overlay's config block, its SHA-256), the start and the session save's SHA-256 (the base a replay starts from), the
first desync step and how it was seen, the hot joins and resyncs of the game (relay and launcher rows), the step rate
and hitches before the split (the relay's PACE / HITCH rows, the probe's PACE row), and, for the reproduction part,
which files it carries and which were left out.

`builds_line` / `differences` compare the summaries of one game's slots (BUILDS DIFFER, DLCS DIFFER, ...)."""
from collections import deque
import json
import os
from pathlib import Path
import re

SCHEMA = 1
SESSION_CONFIG = 'ui/config.lua.append'    # the overlay's config block: every session switch the launcher set
CONFIG_MAX = 512 * 1024
ROWS_READ = 2 << 20                        # bytes read of a log's start and end for its rows
JOIN_ROW = re.compile(r'NATIVE_GATE (?:RELAY JOIN|RELAY STAND_IN|RESYNC_REJOIN|HOTJOIN\w*|JOIN_ADMIT\w*)\b[^\n]{0,240}')
RESYNC_LINE = re.compile(r'[^\n]{0,40}\bresync\b[^\n]{0,200}', re.IGNORECASE)
PACE_ROW = re.compile(r'NATIVE_GATE PACE ticks=(\d+) from=(\d+)[^\n]{0,400}')
PROBE_PACE = re.compile(r'\bPACE tick=(\d+)[^\n]{0,300}')
HITCH_ROW = re.compile(r'NATIVE_GATE HITCH tick=(\d+)[^\n]{0,300}')
# The probe's PHASES rows (native_gate_phase_summary): where a step's time went on this PC, one row a window.
PHASES_ROW = re.compile(rb'NATIVE_GATE PHASES (tick=(\d+)[^\r\n]{0,400})')
TIMING_BEFORE = 1800                       # ticks before the first desync whose hitches the summary names
# the extensions the game's X4 loaded (netlobby.GAME_EXTENSIONS_ROW: its view's folders), the last row of the launcher's
# log; the X4 folder's own list (machine.x4_facts) holds every installed mod, also the ones a game never loads
GAME_EXTENSIONS = re.compile(r"lobby: X4's extensions for this game: ([^\n]{0,2000})")
LOADED_EXTENSIONS = re.compile(r'NATIVE_GATE LOADED_EXTENSIONS count=(\d+) exts=([^\r\n]{0,2000})')
EXT_MISMATCH_ROW = re.compile(r'NATIVE_GATE (?:EXTENSIONS_MISMATCH|DESYNC_CAUSE)\b.*?\breason=([^\r\n]{1,500})')
# The gate's rows on whether X4's picture fits its window (presentation/render/picture_fit.h)
PICTURE_ROW = re.compile(r'NATIVE_GATE PICTURE_FIT (at=\w+ step=\d+ [^\r\n]{0,600})')
ROWS_KEPT = 12
PHASES_KEPT = 30                           # the last PHASES rows a summary keeps (half an hour at 1800 steps a row)
PHASES_CHUNK = 4 << 20                     # bytes read at a time when the X4 log is searched for them


def read_ends(path, limit=ROWS_READ):
    """A text file's first and last `limit` bytes (one text; the middle of a long one left out)."""
    with open(path, 'rb') as handle:
        handle.seek(0, os.SEEK_END)
        size = handle.tell()
        handle.seek(0)
        text = handle.read(limit)
        if size > limit:
            handle.seek(max(limit, size - limit))
            text += b'\n' + handle.read(limit)
    return text.decode('utf-8', 'replace')


def safe(probe, *args, default=None):
    try:
        return probe(*args)
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        return default


def session_config(overlay):
    """(text, SHA-256) of the session's config block (the overlay's ui/config.lua.append: the template, its relay
    token a placeholder), or (None, '')."""
    from . import prepfinger
    if overlay is None:
        return None, ''
    path = Path(overlay) / SESSION_CONFIG
    if not path.is_file() or path.stat().st_size > CONFIG_MAX:
        return None, ''
    return path.read_text(encoding='utf-8', errors='replace'), prepfinger.file_sha(path)


def base_save(snapshot):
    """{name, bytes, sha256} of the session's save (what every PC of the game loaded: a replay's base), or None."""
    from . import prepfinger
    if snapshot is None or not Path(snapshot).is_file():
        return None
    path = Path(snapshot)
    return {'name': path.name, 'bytes': path.stat().st_size, 'sha256': prepfinger.file_sha(path)}


def joins_and_resyncs(run):
    """The game's hot joins and stand-ins (relay rows, on the PC that ran the relay) and its resyncs (the launcher's
    lines), at most ROWS_KEPT each."""
    found = {'joins': [], 'resyncs': []}
    if run is None:
        return found
    relay = Path(run) / 'relay.log'
    if relay.is_file():
        relay_text = safe(read_ends, relay, default='') or ''
        found['joins'] = [m.group(0) for m in JOIN_ROW.finditer(relay_text)][:ROWS_KEPT]
        mismatches = [m.group(1).strip() for m in EXT_MISMATCH_ROW.finditer(relay_text)]
        if mismatches:
            found['mod_mismatch'] = mismatches[-1]
    desyncs = Path(run) / 'desyncs.log'
    if 'mod_mismatch' not in found and desyncs.is_file():
        dtext = safe(read_ends, desyncs, default='') or ''
        mismatches = [m.group(1).strip() for m in EXT_MISMATCH_ROW.finditer(dtext)]
        if mismatches:
            found['mod_mismatch'] = mismatches[-1]
    launcher = Path(run) / 'launcher.log'
    if launcher.is_file():
        text = safe(read_ends, launcher, default='') or ''
        lines = [m.group(0).strip() for m in RESYNC_LINE.finditer(text)]
        found['resyncs'] = lines[:ROWS_KEPT]
        found['resync_lines'] = len(lines)
        loaded = [m.group(1).strip() for m in GAME_EXTENSIONS.finditer(text)]
        if loaded:
            found['extensions'] = [name.strip() for name in loaded[-1].split(',') if name.strip()]
    return found


def timing(run, log, tick):
    """The step rate and the hitches before the first desync: the relay's last PACE rows and its HITCH rows within
    TIMING_BEFORE ticks before `tick` (relay.log, the relay's PC), this X4's last PACE row before it and its last PHASES_KEPT
    PHASES rows up to it (the text after 'PHASES ': tick= n= sampled= sps_x10= fps_x10= <phase>=<mean us>/<max us> ...)."""
    found = {}
    relay = Path(run) / 'relay.log' if run is not None else None
    if relay is not None and relay.is_file():
        text = safe(read_ends, relay, default='') or ''
        paces = [m for m in PACE_ROW.finditer(text) if tick is None or int(m.group(2)) <= tick]
        found['relay_pace'] = [m.group(0) for m in paces[-3:]]
        found['hitches'] = [m.group(0) for m in HITCH_ROW.finditer(text)
                            if tick is None or tick - TIMING_BEFORE <= int(m.group(1)) <= tick][-ROWS_KEPT:]
    if log is not None and Path(log).is_file():
        paces = [m for m in PROBE_PACE.finditer(safe(read_ends, log, default='') or '')
                 if tick is None or int(m.group(1)) <= tick]
        if paces:
            found['client_pace'] = paces[-1].group(0)
        phases = safe(phases_rows, log, tick, default=[]) or []
        if phases:
            found['phases'] = phases
    return found


def phases_rows(log, tick=None, chunk=PHASES_CHUNK):
    """The last PHASES_KEPT PHASES rows of the whole X4 log up to `tick` (one row a minute: the middle of a long log
    holds them, so the file is read through in chunks, only the rows kept)."""
    kept, tail = deque(maxlen=PHASES_KEPT), b''
    with open(log, 'rb') as handle:
        while True:
            block = handle.read(chunk)
            text = tail + block
            cut = text.rfind(b'\n') + 1 if block else len(text)
            for m in PHASES_ROW.finditer(text, 0, cut):
                if tick is None or int(m.group(2)) <= tick:
                    kept.append(m.group(1).decode('ascii', 'replace'))
            tail = text[cut:]
            if not block:
                return list(kept)


def picture_words(text):
    """What the PICTURE_FIT rows of an X4 log say, a sentence for each stretch in which the picture did not fit the window
    (the last ROWS_KEPT; a log holds several rounds of one X4, each begins with at=start)."""
    stretches, running = [], False
    for m in PICTURE_ROW.finditer(text):
        row = dict(part.split('=', 1) for part in m.group(1).split() if '=' in part)
        answer, since = row.get('answer'), row.get('since')
        if row.get('at') == 'start' or (running and since != stretches[-1]['since']):
            running = False
        if answer in ('no_longer_fits', 'refused'):
            if not running:
                stretches.append({})
                running = True
            stretches[-1].update(row, end=None)
        elif answer == 'fits' and running:
            stretches[-1].update(pictures=row.get('pictures'), end=row.get('step'))
            running = False
    return [f"the picture did not fit the window from step {r.get('since')} {'to step ' + r['end'] if r['end'] else 'on'},"
            f" {r.get('pictures')} pictures ({r.get('driver')} {r.get('number')}, {r.get('card')}; X4 wanted {r.get('wanted')},"
            f" images {r.get('images')}, surface {r.get('surface')}, {'full screen' if r.get('full') == '1' else 'not full screen'})"
            for r in stretches[-ROWS_KEPT:]]


def x4_of(machine):
    x4 = machine.get('x4') or {}
    build = x4.get('exe_build') or {}
    log = x4.get('log') or {}
    return {'shop': x4.get('shop'), 'build': build.get('name'), 'build_number': build.get('number') or (log.get('x4_build') or {}).get('number'),
            'steam_build': x4.get('steam_build'), 'exe_size': x4.get('exe_size'), 'exe_sha256': x4.get('exe_sha256'),
            'version': log.get('x4_version'), 'language': x4.get('language'),
            'dlcs': x4.get('dlcs') or {}, 'extensions': {str(e.get('id')): e.get('version')
                                                          for e in x4.get('extensions') or () if isinstance(e, dict)
                                                          and str(e.get('enabled', 'true')).lower() != 'false'}}


def make(machine, meta, run=None, log=None, tick=None, config_sha='', base=None, desync=None, local=None):
    """The summary of one report (a dict): machine.json's essentials and the game's, see the module text."""
    machine = machine if isinstance(machine, dict) else {}
    mod = machine.get('mod') or {}
    defaults = mod.get('defaults') or {}
    session = machine.get('session') or {}
    network = machine.get('network') or {}
    found = {'schema': SCHEMA, 'release': meta.get('release'), 'game': meta.get('game'), 'slot': meta.get('slot'),
             'kind': meta.get('kind'), 'part': meta.get('part'),
             'players': session.get('players'), 'role': session.get('role'), 'path': network.get('path'),
             'x4': x4_of(machine),
             'mod': {'gate_sha256': mod.get('gate_sha256'), 'defaults_stack': defaults.get('stack_digest'),
                     'defaults_off': defaults.get('off_keys'), 'defaults_skipped': defaults.get('skipped_keys'),
                     'config_sha256': config_sha or None},
             'session': {'start': session.get('start'), 'base_save': base},
             'desync': {'first_step': tick, **(desync or {})} if tick is not None else None}
    if isinstance(meta.get('player'), str) and meta['player'].strip():
        found['player'] = meta['player'].strip()
    if isinstance(meta.get('steam_user'), str) and meta['steam_user'].strip():
        found['steam_user'] = meta['steam_user'].strip()
    found['session'].update(safe(joins_and_resyncs, run, default={}) or {})
    if log is not None and Path(log).is_file():
        log_text = safe(read_ends, log, default='') or ''
        picture = safe(picture_words, log_text, default=[])
        if picture:
            found['picture'] = picture
        loaded_rows = [m.group(2).strip() for m in LOADED_EXTENSIONS.finditer(log_text)]
        if loaded_rows:
            found['session']['loaded_extensions'] = [item.strip() for item in loaded_rows[-1].split(',') if item.strip()]
    if found['desync'] is not None and found['session'].get('mod_mismatch') and 'cause' not in found['desync']:
        found['desync']['cause'] = found['session']['mod_mismatch']
    found['timing'] = safe(timing, run, log, tick, default={}) or {}
    from . import perflog
    perf = safe(perflog.summarize_report, run, local, default=None)
    if perf:
        found['perf'] = perf
    return found


def text(found):
    return json.dumps(found, indent=1, ensure_ascii=False, default=str) + '\n'


# ---- one game's slots side by side (fetch_reports.py game) ----
def build_key(x4):
    """What two players' X4 are compared by: the X4 build's number, when both shops' X4.exe of it are in the table; an
    X4.exe the table does not name by its file."""
    if x4.get('shop') and x4.get('build') and x4.get('build_number'):
        return [x4['build_number']]
    return (x4.get('build'), x4.get('build_number'), x4.get('exe_size'), x4.get('exe_sha256'))


COMPARED = (('BUILDS DIFFER', lambda s: build_key(s['x4'])),
            ('SHOPS DIFFER', lambda s: s['x4'].get('shop')),   # Steam's and GOG's X4 of one build play together
            ('X4 VERSIONS DIFFER', lambda s: s['x4'].get('version')),
            ('DLCS DIFFER', lambda s: sorted((s['x4'].get('dlcs') or {}).items())),
            # what the game's X4 loaded (its view) vs. what the X4 folder holds (a game runs only its listed mods)
            ('GAME EXTENSIONS DIFFER', lambda s: (s.get('session') or {}).get('extensions')),
            ('LOADED EXTENSIONS DIFFER', lambda s: (s.get('session') or {}).get('loaded_extensions')),
            ('INSTALLED EXTENSIONS DIFFER', lambda s: sorted((s['x4'].get('extensions') or {}).items())),
            ('LANGUAGES DIFFER', lambda s: s['x4'].get('language')),
            ('RELEASES DIFFER', lambda s: s.get('release')),
            ('GATES DIFFER', lambda s: s['mod'].get('gate_sha256')),
            ('SWITCHES DIFFER', lambda s: (s['mod'].get('defaults_stack'), s['mod'].get('config_sha256'))),
            ('BASE SAVES DIFFER', lambda s: ((s['session'].get('base_save') or {}).get('sha256'))))


def differences(summaries):
    """[(word, {slot: value})] of what differs between the summaries of one game ({slot: summary}); a value nobody
    knows (None on one side) is not a difference."""
    out = []
    for word, value in COMPARED:
        values = {}
        for slot, found in summaries.items():
            try:
                got = value(found)
            except (KeyError, TypeError, AttributeError):
                continue
            if got not in (None, [], {}, (None, None), (None, None, None, None)):
                values[slot] = got
        if len({json.dumps(v, sort_keys=True, default=str) for v in values.values()}) > 1:
            out.append((word, values))
    return out


def game_lines(summaries):
    """The game's summary for the analyst: one line per slot, then what differs (or 'same builds')."""
    lines = []
    for slot in sorted(summaries, key=lambda s: int(s) if str(s).isdigit() else 99):
        s = summaries[slot]
        x4 = s.get('x4') or {}
        desync = s.get('desync') or {}
        base = (s.get('session') or {}).get('base_save') or {}
        lines.append(f"slot {slot}: release {s.get('release')}  X4 {x4.get('build') or '?'} #{x4.get('build_number')}"
                     f" ({x4.get('exe_size')} B{', ' + str(x4.get('exe_sha256'))[:12] if x4.get('exe_sha256') else ''})"
                     f"  DLCs {','.join(sorted(x4.get('dlcs') or {})) or '-'}  ext {len(x4.get('extensions') or {})}"
                     f"  lang {x4.get('language') or '?'}  first desync {desync.get('first_step')}"
                     f"  base {str(base.get('sha256') or '?')[:12]}  {s.get('role') or ''} {s.get('path') or ''}")
        lines.extend(f'slot {slot}: {words}' for words in s.get('picture') or ())
    found = differences(summaries)
    if not found:
        lines.append('same builds, DLCs, extensions, release, gate and switches' if len(summaries) > 1
                     else 'one slot only: nothing to compare')
    for word, values in found:
        lines.append(f'{word}: ' + '; '.join(f'slot {slot} {json.dumps(value, default=str)[:80]}'
                                             for slot, value in sorted(values.items())))
    return lines
