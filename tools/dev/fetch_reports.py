"""The players' problem reports on the master, over ssh (docs/NETPLAY.md, "Problem reports").

    py -3.12 tools/dev/fetch_reports.py --ssh root@MASTER list [--date 2026-12-01] [--release R] [--desyncs] [--auto|--manual]
    py -3.12 tools/dev/fetch_reports.py --ssh root@MASTER get R-7KQ2 [R-...]
    py -3.12 tools/dev/fetch_reports.py --ssh root@MASTER game 0123456789abcdef
    py -3.12 tools/dev/fetch_reports.py show .local/reports/R-7KQ2
    py -3.12 tools/dev/fetch_reports.py census .local/reports/R-7KQ2 .local/reports/R-9XWZ [--x4 X4.exe]
    py -3.12 tools/dev/fetch_reports.py machine .local/reports/R-7KQ2 .local/reports/R-9XWZ
    py -3.12 tools/dev/fetch_reports.py summary .local/reports/R-7KQ2 .local/reports/R-9XWZ

The master keeps every report under <data>/reports/<date>/<code>/ (report.zip, meta.json, relay/ when it relayed the
game) and one row per report in <data>/reports/index.jsonl; a relay-mode game's own relay files are kept there as
G-<game id> after the game, whether or not anybody sent a report. There is no HTTP listing: this tool reads the index
and the folders with ssh (--ssh, or the environment variable X4MP_REPORTS_SSH; nothing of it is stored here).

get and game download into .local/reports/<code>/ (report.zip unpacked into files/, the relay files into relay/) and
print a one-screen summary of each: the release, the game and slot, why it was sent, the note, the players, the first
desync tick and the digest parts that differ there, the stop reasons, and the first lines of errors.log.

A desync report (kind desync, part 1 and 2, sent by every player's launcher while the game runs) and any report made
during a game hold the census records of the player's X4 (x4lan-census-*.txt, the captures around the first differing
step). game (and census, for fetched folders) puts each slot's records of all its reports together in
.local/reports/game-<id>/slot<k>/ and compares every slot with the lowest one (tools/dev/census_record_diff.py): the
first capture the players' census differs at, its roots, and the objects that differ.

Every report has machine.json (src/lockstep/launcher/machine.py: the PC, its OS, X4 and the mod, the session profile's
settings, the game's network and session). game (and machine, for fetched folders) prints every slot's side by side
on one screen, '*' at what differs (CPU vendor, threads, X4's workers, effect distance, ...).

A report at every autosave (0.29.6; src/lockstep/launcher/savereport.py) is one report of a game round on one PC, kind
session, whose X4 log comes in pieces while the game runs; the game's end report and a desync's second part name its code
and go on from its last piece. list counts its pieces; get, game and show lay them together by their bytes (ONE REPORT:
from, to, and every hole): game with the end's and the desync's logs, in .local/reports/game-<id>/slot<k>/<run>/.

Every report of 0.27.0 on has summary.json (src/lockstep/launcher/reportsummary.py): game prints the GAME SUMMARY
first, one line per slot (release, X4 build and size and SHA-256, DLCs, language, first desync, base save) and what
differs: BUILDS DIFFER, DLCS DIFFER, GAME EXTENSIONS DIFFER (what the game's X4 loaded), INSTALLED EXTENSIONS DIFFER
(the X4 folders), SWITCHES DIFFER, BASE SAVES DIFFER, ... (summary does the same for fetched folders)."""
import argparse
import importlib.util
import io
import json
import lzma
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
def default_data():
    """The master's data folder on its server: $X4MP_MASTER_DATA, else the one line of ~/.x4mp/master_data.txt, else
    a generic path (deployments differ; the repository names no server account)."""
    env = os.environ.get('X4MP_MASTER_DATA')
    if env:
        return env
    note = Path.home() / '.x4mp' / 'master_data.txt'
    try:
        return note.read_text(encoding='utf-8').strip() or '/srv/x4mp-master/data'
    except OSError:
        return '/srv/x4mp-master/data'


DATA = default_data()
CODE = re.compile(r'(?:R-[A-HJ-NP-Z2-9]{4}|G-[0-9a-f]{16})')
GAME = re.compile(r'[A-Za-z0-9_-]{1,64}')
DATE = re.compile(r'\d{4}-\d{2}-\d{2}')
STOP_ROW = re.compile(r'(SESSION_ENDED [^\n]*|NATIVE_GATE STOP[^\n]*|stopped[^\n]{0,120})')


def ssh_run(target, command, run=subprocess.run):
    done = run(['ssh', '-o', 'BatchMode=yes', target, command], capture_output=True)
    if done.returncode:
        raise SystemExit(f'ssh {command.split()[0]}: {done.stderr.decode(errors="replace").strip()[:300]}')
    return done.stdout


def index_rows(target, data=DATA, run=subprocess.run):
    text = ssh_run(target, f'cat {data}/reports/index.jsonl 2>/dev/null || true', run).decode('utf-8', 'replace')
    rows = []
    for line in text.splitlines():
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if isinstance(row, dict) and CODE.fullmatch(str(row.get('code') or '')):
            rows.append(row)
    return rows


def matching(rows, date='', release='', desyncs=False, auto=None, game='', player=''):
    out = []
    needle = player.strip().casefold()
    for row in rows:
        if date and row.get('date') != date:
            continue
        if release and row.get('release') != release:
            continue
        if game and row.get('game') != game and (pieces_of(row) or ('',))[0] != game:
            continue
        if needle and needle not in str(row.get('player') or '').casefold() and needle not in str(row.get('steam_user') or '').casefold():
            continue
        if desyncs and not (row.get('kind') == 'desync' or row.get('desync')):
            continue
        if auto is not None and bool(row.get('auto')) != auto:
            continue
        out.append(row)
    return out


def split_logs(rows):
    """(the report rows, {code: [its whole logs' rows]}): the master adds a row of kind 'log' once a report's whole X4
    log has arrived (its bytes count as the report's)."""
    logs = {}
    for row in rows:
        if row.get('kind') == 'log':
            logs.setdefault(row['code'], []).append(row)
    return [row for row in rows if row.get('kind') != 'log'], logs


def row_line(row, logs=()):
    note = f'  "{row["note"][:50]}"' if row.get('note') else ''
    if logs:
        what = f'{len(logs)} piece{"s" if len(logs) > 1 else ""} of the log' if pieces_of(row) else f'whole log{"s" if len(logs) > 1 else ""}'
        note = f'  + {what} {sum(int(log.get("size") or 0) for log in logs) >> 20} MiB' + note
    extra = ''
    if row.get('kind') == 'relay':
        extra = f'  step {row.get("step")}, desync {row.get("desync")}, first {row.get("first_mismatch")}'
    elif row.get('part') or row.get('tick') is not None:
        extra = (f'  part {row.get("part")}' if row.get('part') else '') + \
            (f'  desync step {row.get("tick")}' if row.get('tick') is not None else '')
    player = ''
    if row.get('player'):
        player = f'  by {row["player"]}'
        if row.get('steam_user') and row['steam_user'] != row['player']:
            player += f' (steam:{row["steam_user"]})'
    elif row.get('steam_user'):
        player = f'  by steam:{row["steam_user"]}'
    return (f'{row.get("date", "?")}  {row["code"]:<19} {row.get("kind", "?"):<8} {"auto" if row.get("auto") else "hand":<4} '
            f'game {row.get("game") or "-":<16} slot {row.get("slot", 0)}{player}  {row.get("release", "?")}  '
            f'{int(row.get("size") or 0) >> 10} KiB{extra}{note}')


def download(target, row, out_root, data=DATA, run=subprocess.run):
    """The report's folder from the master (a tar over ssh), unpacked safely into out_root/<code>/."""
    code, date = row['code'], row.get('date', '')
    if not CODE.fullmatch(code) or not DATE.fullmatch(date):
        raise SystemExit(f'not a report row: {row}')
    raw = ssh_run(target, f'tar -C {data}/reports/{date} -cf - {code}', run)
    out = Path(out_root)
    out.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(raw)) as tar:
        for member in tar.getmembers():
            parts = Path(member.name).parts
            if not member.isfile() or member.name.startswith('/') or '..' in parts or parts[0] != code:
                continue
            dest = out.joinpath(*parts)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(tar.extractfile(member).read())
    folder = out / code
    shutil.rmtree(folder / 'whole', ignore_errors=True)   # made from an earlier fetch's files
    unpack(folder)
    unpack_relay(folder)
    return folder


def unpack(folder):
    """report.zip into files/ (names checked: nothing outside the folder)."""
    archive = Path(folder) / 'report.zip'
    if not archive.is_file():
        return
    dest = Path(folder) / 'files'
    with zipfile.ZipFile(archive) as z:
        for info in z.infolist():
            parts = Path(info.filename).parts
            if info.is_dir() or info.filename.startswith(('/', '\\')) or '..' in parts or ':' in info.filename:
                continue
            target = dest.joinpath(*parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(z.read(info))


def unpack_relay(folder):
    """The master keeps a large relay file xz-compressed (relay/<name>.xz): unpacked beside it."""
    for path in sorted((Path(folder) / 'relay').glob('*.xz')):
        target = path.with_suffix('')
        if not target.exists():
            with lzma.open(path) as source, target.open('wb') as sink:
                shutil.copyfileobj(source, sink, 1 << 20)


def unpack_logs(folder):
    """The whole X4 logs that came after the report's zip (logs/<name>.xz, put together by the master from their
    parts) unpacked into whole/<name without .xz>: {name: meta.json's info plus 'path'}. A log whose parts did not all
    arrive is not in meta.json: its parts are counted under 'parts'."""
    folder = Path(folder)
    meta = read_json(folder / 'meta.json') or {}
    found = {}
    for name, info in sorted((meta.get('logs') or {}).items()):
        parts = Path(name).parts
        source = folder / 'logs' / name
        if not isinstance(info, dict) or not name.endswith('.xz') or '..' in parts or name.startswith('/') \
                or not source.is_file():
            continue
        target = folder / 'whole' / name[:-3]
        if not target.exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            with lzma.open(source) as packed, target.open('wb') as sink:
                shutil.copyfileobj(packed, sink, 1 << 20)
        found[name] = {**info, 'path': target}
    return found


def unfinished_logs(folder):
    """The logs of which only some parts arrived: {name: parts here}."""
    found = {}
    logs = Path(folder) / 'logs'
    for path in sorted(logs.rglob('*.part*')) if logs.is_dir() else []:
        name = str(path.relative_to(logs).as_posix()).rsplit('.part', 1)[0]
        found[name] = found.get(name, 0) + 1
    return found


def log_client(name):
    """clientK of a whole log's name (live/clientK/engine-output.log.xz, runs/<game>/clientK/engine-output.log.xz); clientK-startN
    for the log of an X4 that ended before the game's own did (runs/<game>-startN/clientK/..., report.log_place)."""
    parts = name.split('/')
    if len(parts) < 2:
        return ''
    earlier = re.search(r'-start\d+\Z', parts[-3]) if len(parts) >= 3 else None
    return parts[-2] + (earlier.group(0) if earlier else '')


def log_ranges(folder, client):
    """The stretches of one PC's X4 log in a fetched report: [(start, end, path, code)] by the log's own bytes."""
    return [(int(info.get('start') or 0), int(info.get('end') or 0), info['path'], Path(folder).name)
            for name, info in unpack_logs(folder).items() if log_client(name) == client]


def follows(folder):
    """The codes of the reports this one goes on from, the newest first."""
    inside = read_json(Path(folder) / 'files' / 'report.json') or {}
    return [str(code) for code in reversed(inside.get('follows') or ()) if CODE.fullmatch(str(code))]


def copy_log(source, sink, beside=None):
    """An X4 log's stretch into `sink`. An autosave's piece (src/lockstep/launcher/savereport.py) holds the new rows of small
    files behind the log's, '[@launcher.log] ...': they go to beside(name), a binary sink, not into the log."""
    with Path(source).open('rb') as handle:
        for line in handle:
            if line.startswith(PIECE_FILE_MARK):
                continue
            match = PIECE_FILE_ROW.match(line)
            if match is None:
                sink.write(line)
            elif beside is not None:
                beside(match.group(1).decode('ascii')).write(line[match.end():])


def join_logs(folder, fetch, out=print):
    """A whole log that goes on from earlier reports of the game (start > 0: the autosaves' pieces or a desync report's
    part 2 had the X4 log up to there) is joined with their stretches, so whole/<name> holds the log from its first
    byte. fetch(code): the folder of an earlier report (report.json's follows), fetched when needed, or None. Returns
    {name: info} as unpack_logs, each joined one with 'joined' (the codes its earlier bytes came from)."""
    folder = Path(folder)
    logs = unpack_logs(folder)
    for name, info in logs.items():
        start = int(info.get('start') or 0)
        if not start or info.get('joined') or PIECE_NAME.fullmatch(name):
            continue
        ranges, chain, at, base = [], [], start, 0
        asked, wanted = {folder.name}, follows(folder)
        while at:   # backwards: the longest stretch that ends where the next one starts (a double one falls out)
            before = min((row for row in ranges if row[1] == at and row[0] < at), default=None, key=lambda row: row[0])
            if before is not None:
                chain.insert(0, before)
                at = before[0]
                continue
            code = next((code for code in wanted if code not in asked), None)
            if code is None or at == base:
                break
            asked.add(code)
            other = fetch(code)
            if other is not None:
                ranges += log_ranges(other, log_client(name))
                wanted += follows(other)
                first = (read_json(Path(other) / 'files' / 'report.json') or {}).get('from')
                base = first if isinstance(first, int) else base
        if at:
            out(f'whole log {name}: starts at byte {at}' + (': this round\'s first (X4 was kept from the round before)' if at == base
                                                           else '; the earlier part (a report it follows) is not here'))
        if not chain:
            continue
        joined = info['path'].with_name(info['path'].name + '.joined')
        with joined.open('wb') as sink:
            for _start, _end, path, _code in chain:
                copy_log(path, sink)
            with info['path'].open('rb') as source:
                shutil.copyfileobj(source, sink, 1 << 20)
        os.replace(joined, info['path'])
        with info['path'].open('rb') as source:
            lines = sum(block.count(b'\n') for block in iter(lambda: source.read(1 << 20), b''))
        info.update(joined=list(dict.fromkeys(row[3] for row in chain)), start=at, raw=int(info.get('end') or 0) - at, lines=lines)
        meta = read_json(folder / 'meta.json') or {}
        meta.setdefault('logs', {}).setdefault(name, {}).update({key: info[key] for key in ('joined', 'start', 'raw', 'lines')})
        (folder / 'meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
    return logs


# ---- the report at every autosave (src/lockstep/launcher/savereport.py): one report of a game round on one PC ----
PIECES_NOTE = re.compile(r'pieces of game (\S+) run (\S+) slot (\d+)')
PIECE_NAME = re.compile(r'runs/.+\.([0-9a-f]{6})\.(\d+)-(\d+)/client\d+/engine-output\.log\.xz')
PIECE_FILE_MARK = b'[X4 Online report piece] '
PIECE_FILE_ROW = re.compile(rb'\[@([A-Za-z0-9_.-]{1,40})\] ')


def pieces_of(row):
    """(game id, run, slot) of a report made of the autosaves' pieces, by its note (index row or meta.json), or None."""
    match = PIECES_NOTE.fullmatch(str(row.get('note') or '')) if row.get('kind') == 'session' and row.get('auto') else None
    return match.groups() if match else None


def one_report(folder, others=(), out=print, target=None):
    """The one report of a game round on one PC: the pieces of `folder` and the logs of the reports that name it (`others`
    whose report.json follows its code: a desync's second part, the game's end) laid together by their bytes into
    `target` (default <folder>/whole/one): engine-output.log and the small files. Doubles fall out; a hole is named.
    Returns {client: {'from', 'to', 'holes', 'reports', 'path'}}."""
    folder = Path(folder)
    meta = read_json(folder / 'meta.json') or {}
    game, run, slot = pieces_of(meta) or ('-', '-', '?')
    family = [folder] + [Path(other) for other in others if folder.name in
                         ((read_json(Path(other) / 'files' / 'report.json') or {}).get('follows') or ())]
    rows = [(log_client(name), PIECE_NAME.fullmatch(name), int(info.get('start') or 0), int(info.get('end') or 0), info['path'],
             member.name) for member in family for name, info in unpack_logs(member).items() if not info.get('joined')]
    found = {}
    for client in sorted({row[0] for row in rows}):
        mine = [row for row in rows if row[0] == client]
        logs = list(dict.fromkeys(row[1].group(1) for row in mine if row[1]))   # an X4 that started again wrote a new log
        for number, log in enumerate(logs or ['']):
            ranges = [row[2:] for row in mine if (row[1].group(1) == log if row[1] else log == (logs or [''])[-1])]
            at = first = min(row[0] for row in ranges)
            chain, holes = [], []
            while True:
                here = max((row for row in ranges if row[0] == at and row[1] > at), default=None, key=lambda row: row[1])
                if here is None:
                    later = min((row[0] for row in ranges if row[0] > at), default=None)
                    if later is None:
                        break
                    holes.append((at, later))
                    at = later
                    continue
                chain.append(here)
                at = here[1]
            place = Path(target or folder / 'whole' / 'one') / client / (f'log{number + 1}' if len(logs) > 1 else '')
            place.mkdir(parents=True, exist_ok=True)
            sinks = {}

            def beside(name, sinks=sinks, place=place):
                if name not in sinks:
                    sinks[name] = (place / name).open('wb')
                return sinks[name]
            try:
                for _start, _end, path, _code in chain:
                    copy_log(path, beside('engine-output.log'), beside)
            finally:
                for sink in sinks.values():
                    sink.close()
            codes = list(dict.fromkeys(row[3] for row in chain))
            found[client + (f' log {number + 1}' if len(logs) > 1 else '')] = {
                'from': first, 'to': at, 'holes': holes, 'reports': codes, 'path': place / 'engine-output.log'}
            out(f'ONE REPORT of game {game}, slot {slot}, run {run}, {client}: X4 log bytes {first} to {at} of '
                f'{len(chain)} piece(s) in {", ".join(codes)}, ' + (', '.join(f'HOLE {a} to {b}' for a, b in holes) or 'no hole')
                + f'  -> {place}')
    return found


def logs_summary(folder, out=print):
    """The report's whole X4 logs, one line each."""
    for name, info in unpack_logs(folder).items():
        if PIECE_NAME.fullmatch(name):   # one_report tells of them
            continue
        joined = f', joined with {", ".join(info["joined"])} (from byte 0)' if info.get('joined') else \
            f', from byte {info.get("start")}' if info.get('start') else ''
        mode = {'rows': ' -- too large: the gate\'s rows only', 'status': ' -- too large: the gate\'s status rows only',
                'status-cut': ' -- too large: the gate\'s status rows, cut'}.get(info.get('mode'), '')
        out(f'whole log {name[:-3]}: {int(info.get("raw") or 0) / 1e6:.1f} MB raw, {info.get("lines", "?")} lines, '
            f'{int(info.get("bytes") or 0) / 1e6:.1f} MB xz{joined}{mode}  -> {info["path"]}')
    for name, have in unfinished_logs(folder).items():
        out(f'whole log {name}: only {have} part(s) arrived (the sender may still be sending)')


def read_json(path):
    try:
        return json.loads(Path(path).read_text(encoding='utf-8', errors='replace'))
    except (OSError, ValueError):
        return None


def digest_parts(barrier):
    """The parts of the digest rows that differ at the first mismatch: (tick, ['part: slot1=.. slot2=..', ...])."""
    if not isinstance(barrier, dict):
        return None, []
    first = barrier.get('first_digest_mismatch')
    states = barrier.get('states') if isinstance(barrier.get('states'), dict) else {}
    rows = states.get(str(first)) if first is not None else None
    if not isinstance(rows, dict):
        return first, []
    slots = {str(slot): row for slot, row in rows.items() if isinstance(row, dict)}
    keys = sorted({key for row in slots.values() for key in row})
    differ = []
    for key in keys:
        values = {slot: row.get(key) for slot, row in slots.items()}
        if key in ('blob', 'real', 'arrived') or len({json.dumps(value, sort_keys=True) for value in values.values()}) < 2:
            continue
        shown = ' '.join(f'{slot}={str(value)[:24]}' for slot, value in sorted(values.items()))
        differ.append(f'{key}: {shown}')
    return first, differ[:8]


def summary(folder, out=print):
    """One screen about a fetched report folder."""
    folder = Path(folder)
    meta = read_json(folder / 'meta.json') or {}
    files = folder / 'files'
    inside = read_json(files / 'report.json') or {}
    out(f'== {meta.get("code", folder.name)}  {meta.get("kind", inside.get("kind", "?"))}'
        f'{" (auto)" if meta.get("auto") else ""}  {meta.get("date", "")}')
    player = meta.get('player') or inside.get('player') or ''
    steam_user = meta.get('steam_user') or inside.get('steam_user') or ''
    who = ''
    if player:
        who = f'  player {player}' + (f' (steam: {steam_user})' if steam_user and steam_user != player else '')
    elif steam_user:
        who = f'  steam {steam_user}'
    out(f'release {meta.get("release") or inside.get("release")}  game {meta.get("game") or inside.get("game") or "-"}  '
        f'slot {meta.get("slot", inside.get("slot"))}{who}')
    if meta.get('note') or inside.get('note'):
        out(f'note: {meta.get("note") or inside.get("note")}')
    if inside.get('scrubbed'):
        out('taken out: ' + ', '.join(f'{key} {value}' for key, value in sorted(inside['scrubbed'].items())))
    if inside.get('part') or inside.get('desync_tick') is not None:
        desync = inside.get('desync') if isinstance(inside.get('desync'), dict) else {}
        out(f'desync report part {inside.get("part") or "-"}: first differing step {inside.get("desync_tick")}, seen by '
            f'{inside.get("source") or "?"}' + (f', follows {", ".join(inside["follows"])}' if inside.get('follows') else '')
            + (f', sync view {inside["sync_view"]}' if inside.get('sync_view') else ''))
        for name, window in sorted((desync.get('window') or {}).items()):
            if isinstance(window, dict):
                out(f'  log window {name}: steps {window.get("first")}..{window.get("last")}')
    records = census_in(folder)
    if records:
        out('census records: ' + ', '.join(f'step {tick}' for tick in sorted(records)))
    summaries = sorted(files.glob('runs/*/summary.json')) if files.is_dir() else []
    for path in summaries:
        data = read_json(path) or {}
        out(f'run {path.parent.name}: {data.get("outcome")}, slot {data.get("slot")}, mode {data.get("mode")}, '
            f'tick {data.get("tick")}, ended: {str(data.get("ended") or "")[:80]}')
        if data.get('stopped') or data.get('session_ended'):
            out(f'  stops: {data.get("stopped") or {}}  session ended: {data.get("session_ended") or {}}')
        if data.get('first_desync') is not None:
            out(f'  first desync {data.get("first_desync")}, desync ticks {data.get("desync_ticks")}')
    for name in ('relay/desync-status.json', 'desync-status.json', *(str(p.relative_to(folder)) for p in sorted(files.glob('runs/*/desync-status.json')))):
        status = read_json(folder / name)
        if isinstance(status, dict):
            out(f'{name}: tick {status.get("tick")}, desync {status.get("desync")}, first {status.get("first_mismatch")}, '
                f'mismatches {status.get("mismatches")}, slots {status.get("slots")}')
    for path in [folder / 'relay/native-barrier.json', folder / 'native-barrier.json', *sorted(files.glob('runs/*/native-barrier.json'))]:
        first, differ = digest_parts(read_json(path))
        if first is not None:
            out(f'{path.relative_to(folder)}: first digest mismatch {first}' + (': ' if differ else ''))
            for line in differ:
                out(f'  {line}')
    stops = []
    for path in sorted(files.glob('**/*.log')) if files.is_dir() else []:
        if path.name in ('launcher.log', 'engine-output.log'):
            text = path.read_text(encoding='utf-8', errors='replace')
            stops += [f'{path.parent.name}/{path.name}: {m[:140]}' for m in STOP_ROW.findall(text) if 'SESSION_ENDED' in m
                      or 'NATIVE_GATE STOP' in m][:3]
    for line in stops[:6]:
        out(f'stop: {line}')
    for path in sorted(files.glob('runs/*/errors.log')) if files.is_dir() else []:
        lines = [line for line in path.read_text(encoding='utf-8', errors='replace').splitlines() if line.strip()]
        if lines:
            out(f'{path.relative_to(files)} ({len(lines)} lines):')
            for line in lines[:8]:
                out(f'  {line[:150]}')
    for path in sorted(files.glob('**/x4lan-crash.txt')) if files.is_dir() else []:
        lines = [line for line in path.read_text(encoding='utf-8', errors='replace').splitlines() if line.strip()]
        # the step watch's lines (STEP_HANG) and what the gate did at the world's teardown or the quit (EXIT_NOTE): no crash
        crash = [line for line in lines if 'NATIVE_GATE STEP_HANG' not in line and 'NATIVE_GATE EXIT_NOTE' not in line]
        notes = [line for line in lines if 'NATIVE_GATE EXIT_NOTE ' in line]
        hangs = [line for line in lines if 'NATIVE_GATE STEP_HANG ' in line]   # the step watch's (diagnostics/watches/step_watch.h)
        if crash:
            out(f'crash: {chr(10).join(crash).strip()[:200]}')
        if hangs:
            out(f'hang: {len(hangs)} STEP_HANG line(s), first: {hangs[0].split("NATIVE_GATE ", 1)[-1][:200]}')
        if notes:
            out(f'exit: {len(notes)} EXIT_NOTE line(s), first: {notes[0].split("NATIVE_GATE ", 1)[-1][:200]}')
    if inside.get('left_out'):
        out(f'left out: {", ".join(entry["name"] for entry in inside["left_out"][:6])}')
    own = read_json(files / 'summary.json')
    if isinstance(own, dict):
        x4 = own.get('x4') or {}
        timing = own.get('timing') or {}
        out(f'X4 {x4.get("build")} #{x4.get("build_number")} ({x4.get("exe_size")} B), DLCs '
            f'{",".join(sorted(x4.get("dlcs") or {})) or "-"}, language {x4.get("language")}, switches '
            f'{(own.get("mod") or {}).get("defaults_stack")} / {str((own.get("mod") or {}).get("config_sha256"))[:12]}, '
            f'base save {str(((own.get("session") or {}).get("base_save") or {}).get("sha256"))[:12]}')
        for row in (timing.get('relay_pace') or [])[-1:] + (timing.get('hitches') or [])[-3:]:
            out(f'  timing: {row[:160]}')
        for row in ((own.get('session') or {}).get('joins') or [])[:4]:
            out(f'  join: {row[:160]}')
    logs_summary(folder, out)


CENSUS_HEAD = re.compile(r'WORLD_RECORD_[12] tick=(\d+) ')


def census_in(folder):
    """{tick: path} of the census records in a fetched report folder (files/**/x4lan-census-*.txt). A step that more than
    one round has: the newest round's (live/ first, then the game folders, whose names start with their time)."""
    found = {}
    files = Path(folder) / 'files'
    def rank(path):
        parts = path.relative_to(files).parts
        return parts[0] == 'live', parts[1] if parts[0] == 'runs' else '', path.name.startswith('x4lan-census-first-')   # (whole ones)
    records = sorted(files.rglob('x4lan-census-*.txt')) if files.is_dir() else []
    for path in sorted(records, key=rank, reverse=True):
        try:
            with path.open('r', encoding='ascii', errors='replace') as handle:
                match = CENSUS_HEAD.match(handle.readline())
        except OSError:
            continue
        if match:
            found.setdefault(int(match.group(1)), path)
    return found


def report_summaries(folders):
    """{slot: summary.json} of fetched report folders (one per slot: the desync report's highest part, else the newest
    report with one; files/summary.json, src/lockstep/launcher/reportsummary.py)."""
    found = {}
    for folder in folders:
        data = read_json(Path(folder) / 'files' / 'summary.json')
        if not isinstance(data, dict) or not isinstance(data.get('x4'), dict):
            continue
        slot = folder_slot(folder)
        rank = (1 if data.get('kind') == 'desync' else 0, int(data.get('part') or 0))
        if slot not in found or rank >= found[slot][0]:
            found[slot] = (rank, data)
    return {slot: data for slot, (_rank, data) in found.items()}


def game_summary(folders, out=print):
    """The game's one screen first: every slot's release, X4 build, DLCs, language, first desync and base save, and
    what differs between them (BUILDS DIFFER, ...: reportsummary.differences)."""
    summaries = report_summaries(folders)
    if not summaries:
        out('game summary: no report of this game has a summary.json (a release before 0.27.0)')
        return summaries
    out('== GAME SUMMARY')
    for line in reportsummary().game_lines(summaries):
        out(line)
    return summaries


def reportsummary():
    """src/lockstep/launcher/reportsummary.py (no package import: the launcher's imports stay out of this tool)."""
    spec = importlib.util.spec_from_file_location('reportsummary', ROOT / 'src/lockstep/launcher/reportsummary.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def folder_slot(folder):
    meta = read_json(Path(folder) / 'meta.json') or {}
    inside = read_json(Path(folder) / 'files' / 'report.json') or {}
    slot = meta.get('slot', inside.get('slot'))
    return int(slot) if isinstance(slot, int) or str(slot or '').isdigit() else 0


def census_sides(folders, out_root):
    """Every slot's census records of these report folders together: {slot: out_root/slot<k>} (a record of one tick
    once per slot, whichever report brought it)."""
    sides = {}
    for folder in folders:
        slot = folder_slot(folder)
        for tick, path in census_in(folder).items():
            dest = Path(out_root) / f'slot{slot}'
            dest.mkdir(parents=True, exist_ok=True)
            target = dest / f'x4lan-census-t{tick}.txt'
            if not target.exists():
                target.write_bytes(path.read_bytes())
            sides[slot] = dest
    return sides


def census_tool():
    spec = importlib.util.spec_from_file_location('census_record_diff', ROOT / 'tools/dev/census_record_diff.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def compare_sides(sides, out=print, x4=None, limit=12):
    """Each slot against the lowest: the captures both have, and at the first one that differs its roots and objects
    (census_record_diff.compare). Returns {slot: first differing tick or None}."""
    tool = census_tool()
    slots = sorted(sides)
    if len(slots) < 2:
        out(f'census: the records of {len(slots)} slot(s) only: {", ".join(map(str, slots)) or "none"} (need two)')
        return {}
    first, found = slots[0], {}
    for other in slots[1:]:
        try:
            report = tool.compare(sides[first], sides[other])
        except ValueError as error:
            out(f'census slot {first} vs slot {other}: {error}')
            continue
        ticks = [entry['tick'] for entry in report]
        split = next((entry for entry in report if not entry['equal']), None)
        found[other] = split['tick'] if split else None
        out(f'census slot {first} vs slot {other}: captures in both {ticks or "none"}; '
            + ('equal at every one' if split is None and ticks else 'no capture in both' if not ticks else
               f'first differing capture {split["tick"]} ({"exact: the one before agreed" if split["exact"] else "no equal capture before it in both"}), '
               f'roots {", ".join(split["roots"]) or "-"}, {len(split["objects"])} object(s)'))
        if split is not None:
            names = tool.class_names(x4, {o[2] for o in split['objects'][:limit]}) if x4 else {}
            for saved, side, kind, parent, domains, *raw in split['objects'][:limit]:
                out(f'  {saved} {names.get(kind, kind)} parent {parent} {"/".join(domains)}'
                    + ('' if side == 'both' else f' (changed on slot {first if side == "a" else other} only)'))
                for field, (p, q) in ((raw[0] if raw else None) or {}).items():   # record 2: the two numbers
                    out(f'      {field}: slot {first} {tool.raw_value(p)}, slot {other} {tool.raw_value(q)}')
    return found


def pick(data, *path):
    """data[path...], or None."""
    for key in path:
        if isinstance(data, dict):
            data = data.get(key)
        elif isinstance(data, list) and isinstance(key, int) and -len(data) <= key < len(data):
            data = data[key]
        else:
            return None
    return data


def joined(*values, sep=' / '):
    shown = ['-' if value is None else str(value) for value in values]
    return None if all(value == '-' for value in shown) else sep.join(shown)


def primary_display(data):
    displays = [d for d in pick(data, 'hardware', 'displays') or [] if isinstance(d, dict)]
    main = next((d for d in displays if d.get('primary')), displays[0] if displays else None)
    return None if main is None else f'{main.get("width")}x{main.get("height")}@{main.get("refresh_hz")} ({len(displays)})'


def display_gpu(data):
    """The GPU that drives the main display (X4 renders on it): the adapter named by the main display, else the one
    with the most memory. The registry's first adapter can be a CPU's integrated one (a 512 MB iGPU shown for a PC
    whose display and X4 run on a discrete card)."""
    gpus = [g for g in pick(data, 'hardware', 'gpus') or [] if isinstance(g, dict)]
    displays = [d for d in pick(data, 'hardware', 'displays') or [] if isinstance(d, dict)]
    main = next((d for d in displays if d.get('primary')), displays[0] if displays else None)
    adapter = (main or {}).get('adapter')
    named = [g for g in gpus if adapter and g.get('name') == adapter]
    if named:
        return named[0]
    return max(gpus, key=lambda g: g.get('vram_mb') if isinstance(g.get('vram_mb'), int) else -1, default=None)


def features(data):
    found = pick(data, 'hardware', 'cpu', 'features')
    if not isinstance(found, dict):
        return None
    return ' '.join(name for name in ('sse4_2', 'avx', 'avx2', 'avx512f', 'fma3') if found.get(name)) or 'none'


def rtt(data):
    status = pick(data, 'network', 'relay_status', 'rtt_p90_ms')
    if isinstance(status, dict) and status:
        return 'p90 ' + ' '.join(f's{slot}={round(value)}' for slot, value in sorted(status.items())
                                 if isinstance(value, (int, float)))
    planned = pick(data, 'network', 'planned_ping_ms')
    return None if planned is None else f'planned {planned}'


# (label, how to read it of a machine.json): the rows of the side-by-side, in order
MACHINE_ROWS = (
    ('CPU', lambda d: pick(d, 'hardware', 'cpu', 'brand')),
    ('CPU vendor', lambda d: pick(d, 'hardware', 'cpu', 'vendor')),
    ('family/model/stepping', lambda d: joined(*(pick(d, 'hardware', 'cpu', name) for name in ('family', 'model', 'stepping')), sep='/')),
    ('cores / threads', lambda d: joined(pick(d, 'hardware', 'cpu', 'physical_cores'), pick(d, 'hardware', 'cpu', 'logical_cpus'))),
    ('X4 workers (layout)', lambda d: joined(pick(d, 'hardware', 'cpu', 'x4_native_workers'),
                                             pick(d, 'x4', 'log', 'worker_layout', 'layout'), sep=' ')),
    ('CPU features', features),
    ('RAM MB', lambda d: pick(d, 'hardware', 'memory', 'total_mb')),
    ('RAM free MB (at the report)', lambda d: pick(d, 'hardware', 'memory_now', 'available_mb')),
    ('page file MB', lambda d: pick(d, 'hardware', 'memory', 'page_file_mb')),
    ('GPU', lambda d: pick(display_gpu(d), 'name')),
    ('GPU driver (VRAM MB)', lambda d: joined(pick(display_gpu(d), 'driver'), pick(display_gpu(d), 'vram_mb'), sep=' ')),
    ('display (count)', primary_display),
    ('OS', lambda d: joined(pick(d, 'os', 'name'), pick(d, 'os', 'build'), sep=' ')),
    ('Wine / kernel', lambda d: joined(pick(d, 'os', 'wine'), pick(d, 'os', 'kernel'))),
    ('locale (decimal)', lambda d: joined(pick(d, 'os', 'locale', 'name'), pick(d, 'os', 'locale', 'decimal'), sep=' ')),
    ('UTC offset min', lambda d: pick(d, 'os', 'utc_offset_min')),
    ('X4 build', lambda d: pick(d, 'x4', 'log', 'x4_version') or pick(d, 'x4', 'exe_build', 'number')),
    ('Steam build', lambda d: pick(d, 'x4', 'steam_build')),
    ('DLCs', lambda d: ' '.join(f'{k.replace("ego_dlc_", "")}={v}' for k, v in sorted((pick(d, 'x4', 'dlcs') or {}).items())) or None),
    ('other extensions', lambda d: None if pick(d, 'x4', 'extensions') is None else len(pick(d, 'x4', 'extensions'))),
    ('release', lambda d: pick(d, 'mod', 'release')),
    ('gate sha256', lambda d: (pick(d, 'mod', 'gate_sha256') or '')[:16] or None),
    ('defaults appl/expl/off/skip', lambda d: joined(*(pick(d, 'mod', 'defaults', name) for name in ('applied', 'explicit', 'off', 'skipped')), sep='/')),
    ('defaults digest', lambda d: (pick(d, 'mod', 'defaults', 'stack_digest') or '')[:16] or None),
    ('resolution', lambda d: joined(pick(d, 'settings', 'config', 'res_width'), pick(d, 'settings', 'config', 'res_height'), sep='x')),
    *((f'config {tag}', (lambda tag: lambda d: pick(d, 'settings', 'config', tag))(tag))
      for tag in ('effectdistance', 'lodfactor', 'chardensity', 'trafficdensity', 'gamespeed', 'fov', 'gfxquality',
                  'shadows', 'ssao', 'texturequality', 'antialiasing', 'presentmode', 'frameratelimit', 'frameratetarget', 'nosound')),
    ('path', lambda d: pick(d, 'network', 'path')),
    ('delay k / pilot', lambda d: joined(pick(d, 'network', 'client', 'last', 'k') or pick(d, 'network', 'relay_status', 'k'),
                                         pick(d, 'network', 'client', 'last', 'pilot_delay'))),
    ('input delay ms', lambda d: pick(d, 'network', 'input_delay_ms')),
    ('RTT ms', rtt),
    ('resends / dup / stale', lambda d: joined(*(pick(d, 'network', 'client', 'last', name) for name in ('resends', 'duplicates', 'stale')))),
    ('peer links', lambda d: pick(d, 'network', 'peer_links')),
    ('start', lambda d: pick(d, 'session', 'start')),
    ('players / role', lambda d: joined(pick(d, 'session', 'players'), pick(d, 'session', 'role'))),
    ('universe', lambda d: pick(d, 'session', 'universe') or 'full'),
)


def machine_of(folder):
    """A fetched report's machine.json (files/machine.json), or None."""
    data = read_json(Path(folder) / 'files' / 'machine.json')
    return data if isinstance(data, dict) else None


def cell(value, width):
    text = '-' if value is None else str(value)
    return text if len(text) <= width else text[:width - 1] + '~'


def machine_table(folders, out=print, width=118):
    """Every slot's machine.json side by side (a slot's newest report that has one), '*' at the rows that differ: the
    rows of MACHINE_ROWS, then every other config.xml setting that differs. Returns the labels that differ."""
    slots = {}
    for folder in folders:
        data = machine_of(folder)
        if data is not None:
            slots[folder_slot(folder)] = (Path(folder).name, data)
    if not slots:
        out('machine: no machine.json in these reports (sent by a release without it, or not made)')
        return []
    order = sorted(slots)
    rows = []
    for label, read in MACHINE_ROWS:
        try:
            rows.append((label, [read(slots[slot][1]) for slot in order]))
        except (TypeError, ValueError, AttributeError):
            rows.append((label, [None] * len(order)))
    shown = {label.split(' ', 1)[1] for label, _ in rows if label.startswith('config ')} | {'res_width', 'res_height'}
    others = sorted({tag for slot in order for tag in (pick(slots[slot][1], 'settings', 'config') or {})} - shown)
    for tag in others:
        values = [pick(slots[slot][1], 'settings', 'config', tag) for slot in order]
        if len({json.dumps(value) for value in values}) > 1:
            rows.append((f'config {tag}', values))
    label_width = 30
    column = max(12, min(40, (width - label_width - 2) // len(order) - 1))
    out(f'machine.json side by side ({"* = differs" if len(order) > 1 else "one slot"}):')
    out(f'  {"":<{label_width}}' + ' '.join(cell(f'slot {slot} {slots[slot][0]}', column).ljust(column) for slot in order))
    differ = []
    for label, values in rows:
        mark = '*' if len(order) > 1 and len({json.dumps(value, default=str) for value in values}) > 1 else ' '
        if mark == '*':
            differ.append(label)
        out(f'{mark} {label:<{label_width}}' + ' '.join(cell(value, column).ljust(column) for value in values).rstrip())
    if differ:
        out(f'differs: {", ".join(differ)}')
    return differ


def main(argv=None, run=subprocess.run, out=print):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--ssh', default=os.environ.get('X4MP_REPORTS_SSH', ''), help='USER@MASTER (or X4MP_REPORTS_SSH)')
    parser.add_argument('--data', default=DATA, help=f'the master\'s data folder (default {DATA})')
    parser.add_argument('--out', default=str(ROOT / '.local/reports'), help='where reports are unpacked')
    sub = parser.add_subparsers(dest='command', required=True)
    listing = sub.add_parser('list', help='the index, newest last')
    listing.add_argument('--date', default='')
    listing.add_argument('--release', default='')
    listing.add_argument('--game', default='')
    listing.add_argument('--player', default='', help='filter by reporter username or Steam name (case-insensitive substring)')
    listing.add_argument('--desyncs', action='store_true', help='desync reports and relay files of desynced games only')
    kind = listing.add_mutually_exclusive_group()
    kind.add_argument('--auto', action='store_true', help='automatic reports only')
    kind.add_argument('--manual', action='store_true', help='reports sent by hand only')
    listing.add_argument('--last', type=int, default=50)
    getting = sub.add_parser('get', help='fetch reports by code')
    getting.add_argument('codes', nargs='+')
    game = sub.add_parser('game', help='fetch every report of a game id (and the relay files of that game)')
    game.add_argument('game_id')
    show = sub.add_parser('show', help='the summary of a fetched report folder')
    show.add_argument('folder')
    census = sub.add_parser('census', help="compare the census records of fetched report folders, slot by slot")
    census.add_argument('folders', nargs='+')
    machine = sub.add_parser('machine', help="every slot's machine.json of fetched report folders, side by side")
    machine.add_argument('folders', nargs='+')
    summing = sub.add_parser('summary', help="the game summary of fetched report folders (what differs between slots)")
    summing.add_argument('folders', nargs='+')
    for command in (game, census):
        command.add_argument('--x4', default=None, help='X4.exe: name the object types (census_record_diff --x4)')
    args = parser.parse_args(argv)
    if args.command == 'show':
        summary(args.folder, out)
        if pieces_of(read_json(Path(args.folder) / 'meta.json') or {}):
            one_report(args.folder, (), out)
        return 0
    if args.command == 'summary':
        game_summary([Path(folder) for folder in args.folders], out)
        return 0
    if args.command == 'machine':
        machine_table([Path(folder) for folder in args.folders], out)
        return 0
    if args.command == 'census':
        folders = [Path(folder) for folder in args.folders]
        name = '-'.join(sorted({folder.name for folder in folders}))[:80]
        compare_sides(census_sides(folders, Path(args.out) / f'census-{name}'), out, args.x4)
        return 0
    if not args.ssh:
        parser.error('--ssh USER@MASTER (or the environment variable X4MP_REPORTS_SSH)')
    rows, logs = split_logs(index_rows(args.ssh, args.data, run))
    if args.command == 'list':
        auto = True if args.auto else False if args.manual else None
        found = matching(rows, args.date, args.release, args.desyncs, auto, args.game, args.player)
        for row in found[-args.last:]:
            out(row_line(row, logs.get(row['code'], ())))
        out(f'{len(found)} of {len(rows)} rows')
        return 0
    if args.command == 'get':
        wanted = [code.upper() if code.upper().startswith('R-') else code for code in args.codes]
        found = [row for row in rows if row['code'] in wanted]
        missing = sorted(set(wanted) - {row['code'] for row in found})
        if missing:
            out(f'not in the index: {", ".join(missing)}')
    else:
        if not GAME.fullmatch(args.game_id):
            parser.error('a game id')
        found = matching(rows, game=args.game_id)
        out(f'game {args.game_id}: {len(found)} report(s) and relay files: '
            + ', '.join(f'{row["code"]} (slot {row.get("slot")}, {row.get("kind")})' for row in found))
    folders = []
    fetched = {}

    def fetch(code):
        """An earlier report of the same game (a whole log goes on from its log): fetched once."""
        if code not in fetched:
            row = next((row for row in rows if row['code'] == code), None)
            fetched[code] = download(args.ssh, row, args.out, args.data, run) if row is not None else None
        return fetched[code]
    for row in found:
        fetched[row['code']] = download(args.ssh, row, args.out, args.data, run)
    if args.command == 'game':   # the game's one screen first (builds per slot: BUILDS DIFFER, ...)
        game_summary([fetched[row['code']] for row in found if not row['code'].startswith('G-')], out)
        out('')
    for row in found:
        folder = fetched[row['code']]
        join_logs(folder, fetch, out)
        folders.append(folder)
        out('')
        summary(folder, out)
        if pieces_of(row):
            one_report(folder, [fetched[other['code']] for other in found if other is not row], out,
                       Path(args.out) / f'game-{args.game_id}' / f'slot{row.get("slot")}' / pieces_of(row)[1]
                       if args.command == 'game' else None)
    if args.command == 'game' and folders:   # the players' PCs and both sides of the game's census, side by side
        out('')
        machine_table([f for f in folders if not f.name.startswith('G-')], out)
        out('')
        compare_sides(census_sides([f for f in folders if not f.name.startswith('G-')],
                                   Path(args.out) / f'game-{args.game_id}'), out, args.x4)
    return 0 if found else 1


if __name__ == '__main__':
    sys.exit(main())
