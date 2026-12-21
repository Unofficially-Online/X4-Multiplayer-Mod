"""Journal replay of a played game (docs/LAUNCHER.md "Journal replay of a live game"): the files and the command line.

    python tools/dev/journal_replay.py prepare RUN [SESSION] OUT [--session SESSION] [--dll DLL] [--ui FILE ...] [--set 'X4LAN_CONFIG.key = value' ...]
    python tools/dev/journal_replay.py from-report REPORT_DIR --out OUT [--saves-dir SAVES_DIR] [--relay-dir RELAY_DIR] [--dll DLL] [--game GAME_DIR] [--session SESSION] [--ui FILE ...] [--set ...]
    python tools/dev/journal_replay.py line OUT [--ticks T] [--net-delay MS]
    python tools/dev/journal_replay.py compare RECORDED REPLAYED

RUN is the game's run folder (relay.log with its PLAN line, native-inputs.jsonl), SESSION the kit's session folder the game
was hosted or continued from (overlay/, session-save.xml.gz); without it, the one launcher.log names ('continued session
..'; a '.new-N' folder the launcher renamed afterwards is found under its final name). OUT gets a copy of the overlay (the
gate DLL swapped with --dll, each --ui file put over the overlay's ui/ file of its name (a newer probe or defaults: a test op
of a later tree), the --set lines appended to ui/config.lua.append, x4lane-manifest.json written again), the snapshot, the
journal and replay.json (the recorded plan, the session's players, the recorded stand-ins and drops, the last tick). It
prints the x4ls play line (x4ls sets X4LAN_REPLAY_INPUTS=1 for X4 itself when the relay arguments hold --replay-journal).

A continued game without some of its saved players (relay.log 'RELAY STAND_IN slots=..'; the journal has no rows of theirs)
is replayed with the session's own player count and the same stand-ins: `--stand-in K` after `--`, so the relay stands in
for them again from tick 0 with the drop mask and x4ls starts no client for them (their ships stay parked, as live).

`line OUT` prints the play line again for a prepared folder (also one prepared before stand-ins were known: they are read
from OUT/recorded-relay.log). `compare` names, per slot, the first step whose digest in the replay's journal
(the replay run's native-inputs.jsonl) differs from the recorded journal's. The originals are only read."""
import argparse
import hashlib
import json
import lzma
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from native_gate_adaptive import recorded_slots  # noqa: E402

PLAN = re.compile(r'NATIVE_GATE PLAN epoch=1 k=(\d+) lag=\d+ pilot_delay=(\d+)')
CONTINUED = re.compile(r'continued session (.+?): from ')
RENAMED = re.compile(r'\.new-\d+$')


def recorded_plan(relay_log):
    """(k, pilot) of the game's first plan, from its relay log."""
    for line in Path(relay_log).read_text(encoding='utf-8', errors='replace').splitlines():
        m = PLAN.search(line)
        if m:
            return int(m.group(1)), int(m.group(2))
    raise SystemExit(f'{relay_log}: no PLAN line (not a protocol 5 game)')


def journal_shape(journal):
    """(players, last tick) of an input journal: players is its highest slot (a stood-in slot has no rows)."""
    players, last = 0, -1
    with open(journal, encoding='ascii') as lines:
        for line in lines:
            if line.strip():
                row = json.loads(line)
                players = max(players, max(int(k) for k in row['rows']))
                last = max(last, int(row['tick']))
    return players, last


def journal_digests(journal):
    """tick -> {slot: digest} of an input journal."""
    out = {}
    with open(journal, encoding='ascii') as lines:
        for line in lines:
            if line.strip():
                row = json.loads(line)
                out[int(row['tick'])] = {int(s): r.get('digest', '') for s, r in row['rows'].items()}
    return out


def session_of_run(run):
    """The session folder a game was continued from, as its launcher.log names it ('continued session PATH: from ..'); the
    launcher writes it as PATH.new-N and renames it to PATH once made, so PATH is taken when PATH.new-N is gone."""
    log = Path(run) / 'launcher.log'
    if not log.exists():
        raise SystemExit(f'{log} missing: give the session folder')
    for line in log.read_text(encoding='utf-8', errors='replace').splitlines():
        m = CONTINUED.search(line)
        if m:
            path = Path(m.group(1).strip())
            if not path.exists() and RENAMED.search(path.name):
                path = path.with_name(RENAMED.sub('', path.name))
            return path
    raise SystemExit(f'{log}: no continued session named: give the session folder')


def session_players(session, journal_players):
    """The session's player count: its overlay's play recipe ('players'), else the journal's highest slot."""
    recipe = Path(session) / 'overlay' / 'play-recipe.json'
    if recipe.exists():
        players = json.loads(recipe.read_text(encoding='utf-8')).get('players')
        if isinstance(players, int) and players >= journal_players:
            return players
    return journal_players


def write_manifest(overlay):
    manifest = {p.relative_to(overlay).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                for p in sorted(Path(overlay).rglob('*')) if p.is_file() and p.name != 'x4lane-manifest.json'}
    (Path(overlay) / 'x4lane-manifest.json').write_text(json.dumps(manifest, indent=1, sort_keys=True))
    return manifest


def recorded_slot_info(relay_log, players):
    """(stand_in, drops) of the recorded game, checked against its player count."""
    stand_in, drops = recorded_slots(Path(relay_log).read_text(encoding='utf-8', errors='replace'))
    if any(not 1 <= s <= players for s in stand_in) or len(stand_in) >= players:
        raise SystemExit(f'{relay_log}: stand-ins {stand_in} do not fit a session of {players} players')
    return stand_in, drops


def prepare(run, session, out, dll=None, sets=(), ui=()):
    run, out = Path(run), Path(out)
    session = Path(session) if session else session_of_run(run)
    for need in (run / 'relay.log', run / 'native-inputs.jsonl', session / 'overlay', session / 'session-save.xml.gz'):
        if not need.exists():
            raise SystemExit(f'{need} missing')
    if out.exists():
        raise SystemExit(f'{out} exists')
    k, pilot = recorded_plan(run / 'relay.log')
    journal_players, last = journal_shape(run / 'native-inputs.jsonl')
    players = session_players(session, journal_players)
    stand_in, drops = recorded_slot_info(run / 'relay.log', players)
    out.mkdir(parents=True)
    shutil.copytree(session / 'overlay', out / 'overlay')
    shutil.copy2(session / 'session-save.xml.gz', out / 'session-save.xml.gz')
    shutil.copy2(run / 'native-inputs.jsonl', out / 'journal.jsonl')
    shutil.copy2(run / 'relay.log', out / 'recorded-relay.log')
    if dll:
        shutil.copy2(dll, out / 'overlay' / 'native' / 'x4lan_gate_64.dll')
    for path in ui:
        target = out / 'overlay' / 'ui' / Path(path).name
        if not target.exists():
            raise SystemExit(f'{target}: the overlay has no ui file of that name')
        shutil.copy2(path, target)
    if sets:
        config = out / 'overlay' / 'ui' / 'config.lua.append'
        text = config.read_text(encoding='utf-8')
        text += ('' if text.endswith('\n') else '\n') + '-- journal replay\n' + ''.join(line + '\n' for line in sets)
        config.write_text(text, encoding='utf-8', newline='\n')
    write_manifest(out / 'overlay')
    info = {'plan': f'{k}:{pilot}', 'players': players, 'stand_in': stand_in, 'drops': [list(d) for d in drops],
            'last_tick': last, 'run': str(run), 'session': str(session),
            'dll': str(dll) if dll else None, 'sets': list(sets), 'ui': [str(p) for p in ui]}
    (out / 'replay.json').write_text(json.dumps(info, indent=1))
    return info


def prepared_info(out):
    """replay.json of a prepared folder, with the session's players and the recorded stand-ins and drops filled in when it
    was written before they were kept (read from its overlay and recorded-relay.log)."""
    out = Path(out)
    info = json.loads((out / 'replay.json').read_text(encoding='utf-8'))
    if 'stand_in' not in info:
        recipe = out / 'overlay' / 'play-recipe.json'
        players = json.loads(recipe.read_text(encoding='utf-8')).get('players') if recipe.exists() else None
        info['players'] = max(info['players'], players if isinstance(players, int) else 0)
        stand_in, drops = recorded_slot_info(out / 'recorded-relay.log', info['players'])
        info['stand_in'], info['drops'] = stand_in, [list(d) for d in drops]
    return info


def play_line(out, info, ticks=None, net_delay=0, game=None):
    out = Path(out)
    stand_in = info.get('stand_in') or []
    game_dir = game or info.get('game')
    return (f'X4LAN_REPLAY_INPUTS=1 python tools/x4ls.py play'
            + (f' --game "{game_dir}"' if game_dir else '')
            + f' --overlay "{out / "overlay"}" --snapshot "{out / "session-save.xml.gz"}" '
            f'--clients {info["players"]} --net-delay {net_delay:g} --ticks {ticks or info["last_tick"]} -- '
            f'--replay-journal "{out / "journal.jsonl"}" --replay-log "{out / "recorded-relay.log"}" --replay-plan {info["plan"]}'
            + (f' --stand-in {",".join(map(str, stand_in))}' if stand_in else ''))


def _read_json_if(path):
    path = Path(path)
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
        return data if isinstance(data, dict) else None
    except (OSError, ValueError):
        return None


def _copy_or_decompress(src, dest):
    """Copy `src` to `dest`, transparently decompressing .xz files."""
    src, dest = Path(src), Path(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    if src.suffix.lower() == '.xz':
        with lzma.open(src, 'rb') as fin, dest.open('wb') as fout:
            shutil.copyfileobj(fin, fout, 1 << 20)
    else:
        shutil.copy2(src, dest)
    return dest


def _find_first(candidates):
    for path in candidates:
        if path is not None and Path(path).is_file():
            return Path(path)
    return None


def _default_dll():
    for candidate in (ROOT / 'src/native/build/x4lan_gate_64.dll', ROOT / '.local/gate/x4lan_gate_64.dll'):
        if candidate.is_file():
            return candidate
    return None


def build_overlay_command(recipe, save_path, dll_path, out_overlay, session_path=None):
    """Build the tools/build_play_overlay.py argument list from a play-recipe.json dict."""
    cmd = ['--snapshot', str(Path(save_path).resolve()), '--gate-dll', str(Path(dll_path).resolve()),
           '--out', str(Path(out_overlay).resolve()), '--players', str(recipe['players']),
           '--mode', str(recipe['mode']), '--minutes', repr(recipe['minutes']),
           '--lua-block', str(recipe.get('lua_block', '')),
           '--join-mode', str(recipe.get('join_mode', 'report')),
           '--save-every', repr(recipe.get('save_every', 0))]
    if recipe.get('open'):
        cmd += ['--open', ','.join(map(str, recipe['open']))]
    if recipe.get('rejoin'):
        cmd += ['--rejoin', ','.join(map(str, recipe['rejoin']))]
    if recipe.get('full_logs'):
        cmd.append('--full-logs')
    if recipe.get('mixed_platform'):
        cmd.append('--mixed-platform')
    if recipe.get('seta'):
        cmd += ['--seta', str(recipe['seta'])]
    if recipe.get('mode') == 'factions':
        cmd += ['--relations', str(recipe.get('relations') or 'neutral')]
    if recipe.get('companies'):
        cmd += ['--companies', str(recipe['companies'])]
    if recipe.get('ships') and not recipe.get('open') and session_path is None:
        cmd += ['--ships', str(recipe['ships'])]
    if session_path is not None:
        cmd += ['--session', str(Path(session_path).resolve())]
        if recipe.get('snapshot_sha'):
            cmd += ['--snapshot-sha', str(recipe['snapshot_sha'])]
    for item in recipe.get('set') or ():
        cmd += ['--set', str(item)]
    return cmd


def rebuild_overlay(recipe_path, save_path, dll_path, out_overlay, session_path=None):
    """Rebuild a valid play overlay from play-recipe.json + session-save.xml.gz + gate DLL."""
    recipe = json.loads(Path(recipe_path).read_text(encoding='utf-8'))
    cmd = build_overlay_command(recipe, save_path, dll_path, out_overlay, session_path=session_path)
    result = subprocess.run([sys.executable, str(ROOT / 'tools/build_play_overlay.py'), *cmd],
                            cwd=ROOT, capture_output=True, text=True)
    if result.returncode:
        sys.stdout.write(result.stdout[-4000:])
        sys.stderr.write(result.stderr[-4000:])
        raise SystemExit(f'build_play_overlay.py failed ({result.returncode})')
    return Path(out_overlay)


def from_report(report_dir, out, saves_dir=None, relay_dir=None, dll=None, game=None, session=None, sets=(), ui=()):
    """Reconstruct a runnable journal replay folder OUT from a master report folder (R-XXXX or G-<game>),
    auto-resolving deduplicated saves, sibling G-<game> relay folders, .xz journals/relay logs, and rebuilding
    overlay/ from play-recipe.json when --session is not given."""
    report_dir, out = Path(report_dir), Path(out)
    if not report_dir.is_dir():
        raise SystemExit(f'{report_dir}: report directory not found')
    if out.exists():
        raise SystemExit(f'{out} exists')

    report_meta = _read_json_if(report_dir / 'meta.json') or {}
    if relay_dir is not None:
        relay_dir = Path(relay_dir)
    else:
        game_id = report_meta.get('game')
        if isinstance(game_id, str) and game_id:
            sibling = report_dir.parent / f'G-{game_id}'
            if sibling.is_dir() and sibling.resolve() != report_dir.resolve():
                relay_dir = sibling

    if saves_dir is not None:
        saves_dir = Path(saves_dir)
    else:
        standard = report_dir.parent.parent / 'saves'
        sibling_saves = report_dir.parent / 'saves'
        saves_dir = standard if standard.is_dir() else (sibling_saves if sibling_saves.is_dir() else standard)

    bundles = []
    for base in (report_dir, relay_dir):
        if base is not None and base.is_dir():
            data = _read_json_if(base / 'replay-bundle.json')
            if data:
                bundles.append((base, data))

    def bundle_path(key):
        for base, data in bundles:
            rel = data.get(key)
            if isinstance(rel, str) and rel:
                candidate = base / rel
                if candidate.is_file():
                    return candidate
        return None

    def search_dirs():
        return [d for d in (report_dir, relay_dir) if d is not None and d.is_dir()]

    save_sha = None
    for _base, data in bundles:
        if isinstance(data.get('save_sha256'), str) and data['save_sha256']:
            save_sha = data['save_sha256'].lower()
            break
    if not save_sha:
        save_sha = (report_meta.get('save_sha256')
                    or ((report_meta.get('replay') or {}).get('save') or {}).get('sha256'))
    if not save_sha:
        summary = _read_json_if(report_dir / 'files' / 'summary.json') or _read_json_if(report_dir / 'summary.json')
        base_save = ((summary or {}).get('session') or {}).get('base_save') or {}
        if isinstance(base_save.get('sha256'), str) and base_save['sha256']:
            save_sha = base_save['sha256'].lower()

    journal_src = bundle_path('journal') or _find_first(
        d / sub / name for d in search_dirs() for sub in ('replay', 'relay', '')
        for name in ('native-inputs.jsonl.xz', 'native-inputs.jsonl')
    )
    if journal_src is None:
        raise SystemExit(f'{report_dir}: no native-inputs.jsonl(.xz) found')

    relay_log_src = bundle_path('relay_log') or _find_first(
        d / sub / name for d in search_dirs() for sub in ('replay', 'relay', '')
        for name in ('relay.log.xz', 'relay.log')
    )
    if relay_log_src is None:
        raise SystemExit(f'{report_dir}: no relay.log(.xz) found')

    recipe_src = bundle_path('recipe') or _find_first(
        d / sub / 'play-recipe.json' for d in search_dirs() for sub in ('replay', '')
    )
    session_json_src = bundle_path('session') or _find_first(
        d / sub / 'session.json' for d in search_dirs() for sub in ('replay', '')
    )

    save_src = None
    if session is not None and (Path(session) / 'session-save.xml.gz').is_file():
        save_src = Path(session) / 'session-save.xml.gz'
    if save_src is None and save_sha and saves_dir is not None:
        candidate = saves_dir / f'{save_sha}.xml.gz'
        if candidate.is_file():
            save_src = candidate
    if save_src is None:
        save_src = _find_first(
            d / sub / 'session-save.xml.gz' for d in search_dirs() for sub in ('replay', '')
        )
    if save_src is None:
        hint = f' (expected {saves_dir / (save_sha + ".xml.gz")})' if save_sha else ''
        raise SystemExit(f'{report_dir}: no session-save.xml.gz found{hint}')

    with tempfile.TemporaryDirectory(prefix='x4replay-report-') as stage_tmp:
        stage = Path(stage_tmp)
        stage_run = stage / 'run'
        _copy_or_decompress(journal_src, stage_run / 'native-inputs.jsonl')
        _copy_or_decompress(relay_log_src, stage_run / 'relay.log')

        if session is not None:
            stage_session = Path(session)
            dll_for_prepare = dll
        else:
            if recipe_src is None:
                raise SystemExit(f'{report_dir}: no play-recipe.json found (pass --session SESSION to supply an overlay)')
            dll_path = Path(dll) if dll is not None else _default_dll()
            if dll_path is None or not dll_path.is_file():
                raise SystemExit('pass --dll PATH to x4lan_gate_64.dll to rebuild the overlay from play-recipe.json')
            stage_session = stage / 'session'
            stage_session.mkdir(parents=True)
            shutil.copy2(save_src, stage_session / 'session-save.xml.gz')
            effective_session_json = session_json_src
            if effective_session_json is None:
                recipe_data = _read_json_if(recipe_src) or {}
                if isinstance(recipe_data.get('session'), dict):
                    effective_session_json = stage_session / 'session.json'
                    effective_session_json.write_text(json.dumps(recipe_data['session'], indent=1), encoding='utf-8')
            rebuild_overlay(recipe_src, stage_session / 'session-save.xml.gz', dll_path,
                            stage_session / 'overlay', session_path=effective_session_json)
            dll_for_prepare = None   # rebuild_overlay already embedded dll_path

        info = prepare(stage_run, stage_session, out, dll=dll_for_prepare, sets=sets, ui=ui)

    info['report_dir'] = str(report_dir)
    info['relay_dir'] = str(relay_dir) if relay_dir else None
    info['save_sha256'] = save_sha
    info['save_src'] = str(save_src)
    if game is not None:
        info['game'] = str(game)
    (out / 'replay.json').write_text(json.dumps(info, indent=1), encoding='utf-8')
    return info


def compare(recorded, replayed):
    """Per slot of the replay: (first tick whose digest differs from the recording's or None, ticks compared, last tick
    compared). Step 0 is left out (the gate's own boot digest: another DLL may differ there)."""
    a, b = journal_digests(recorded), journal_digests(replayed)
    out = {}
    for tick in sorted(set(a) & set(b)):
        if not tick:
            continue
        for s, digest in b[tick].items():
            if s not in a[tick] or not digest:
                continue
            first, count, last = out.get(s, (None, 0, -1))
            if first is None and digest != a[tick][s]:
                first = tick
            out[s] = (first, count+1, tick)
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest='command', required=True)
    pr = sub.add_parser('prepare')
    pr.add_argument('paths', nargs='+', type=Path, metavar='RUN [SESSION] OUT')
    pr.add_argument('--session', type=Path, help="the kit's session folder (default: the one the run's launcher.log names)")
    pr.add_argument('--dll', type=Path, help='the gate to replay with (default: the kit overlay\'s own)')
    pr.add_argument('--ui', action='append', default=[], type=Path, metavar='FILE',
                    help="a Lua file put over the overlay's ui/ file of the same name (repeatable)")
    pr.add_argument('--set', dest='sets', action='append', default=[], metavar='LINE', help='a config line to append (repeatable)')
    pr.add_argument('--ticks', type=int, help='where the replay ends (default: the journal\'s last tick)')
    pr.add_argument('--net-delay', type=float, default=0, metavar='MS', help='the play line\'s emulated round trip (default 0)')
    fr = sub.add_parser('from-report', help='reconstruct a runnable replay folder from a master report (R-XXXX or G-<game>)')
    fr.add_argument('report_dir', type=Path, metavar='REPORT_DIR')
    fr.add_argument('--out', type=Path, required=True, help='output replay folder (must not exist)')
    fr.add_argument('--saves-dir', type=Path, help='deduplicated save store (default: <REPORT_DIR>/../../saves)')
    fr.add_argument('--relay-dir', type=Path, help='optional sibling G-<game> relay folder')
    fr.add_argument('--session', type=Path, help='optional existing session folder (skip rebuilding overlay from play-recipe.json)')
    fr.add_argument('--dll', type=Path, help='gate DLL to build/replay with')
    fr.add_argument('--game', type=Path, help='X4 game directory for the printed x4ls play command')
    fr.add_argument('--ui', action='append', default=[], type=Path, metavar='FILE',
                    help="a Lua file put over the overlay's ui/ file of the same name (repeatable)")
    fr.add_argument('--set', dest='sets', action='append', default=[], metavar='LINE', help='a config line to append (repeatable)')
    fr.add_argument('--ticks', type=int, help='where the replay ends (default: the journal\'s last tick)')
    fr.add_argument('--net-delay', type=float, default=0, metavar='MS', help='the play line\'s emulated round trip (default 0)')
    li = sub.add_parser('line')
    li.add_argument('out', type=Path)
    li.add_argument('--ticks', type=int)
    li.add_argument('--net-delay', type=float, default=0, metavar='MS')
    co = sub.add_parser('compare')
    co.add_argument('recorded', type=Path)
    co.add_argument('replayed', type=Path)
    args = p.parse_args(argv)
    if args.command == 'prepare':
        if len(args.paths) not in (2, 3) or (len(args.paths) == 3 and args.session):
            p.error('prepare RUN [SESSION] OUT (or RUN OUT --session SESSION)')
        run, out = args.paths[0], args.paths[-1]
        session = args.paths[1] if len(args.paths) == 3 else args.session
        info = prepare(run, session, out, args.dll, args.sets, args.ui)
    elif args.command == 'from-report':
        out = args.out
        info = from_report(args.report_dir, out, saves_dir=args.saves_dir, relay_dir=args.relay_dir,
                           dll=args.dll, game=args.game, session=args.session, sets=args.sets, ui=args.ui)
    elif args.command == 'line':
        out, info = args.out, prepared_info(args.out)
    else:
        result = compare(args.recorded, args.replayed)
        for s, (first, count, last) in sorted(result.items()):
            print(f'slot {s}: ' + (f'FIRST DIFFERS tick={first}' if first is not None else 'equal') + f' (compared {count}, to {last})')
        return 1 if any(first is not None for first, _, _ in result.values()) else 0
    print(f'plan {info["plan"]}, {info["players"]} players'
          + (f', stood in: {",".join(map(str, info["stand_in"]))}' if info.get('stand_in') else '')
          + (f', recorded drops: {",".join(f"{s}@{t}" for s, t in info["drops"])}' if info.get('drops') else '')
          + f', journal to tick {info["last_tick"]}')
    print(play_line(out, info, args.ticks, args.net_delay, getattr(args, 'game', None)))
    return 0


if __name__ == '__main__':
    sys.exit(main())
