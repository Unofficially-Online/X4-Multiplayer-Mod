#!/usr/bin/env python3
"""The players' reports of a time, one line a build: speed, who everybody waited for, stalls, desyncs, where a step went.

    python tools/dev/build_report.py FOLDER [--release NAMES.json] [--runs]

FOLDER holds unpacked reports, one folder each (summary.json, runs/<time>/relay.log). Local files only; nothing is sent.
A game counts once: the host's relay.log is read, the copy with the most time wins (two reports of one game, a report sent
twice). --release: {"<first letters of the release id>": "0.28.13", ...}. --runs: one line a game too, with its PCs' CPUs.

  steps/s      the steps released over the time of the relay's PACE rows, with the 10 % and 90 % minutes
  waited       the share of that time everybody waited for the host's PC / a joiner's (PACE held=; report_pace.py says how
               it is counted: a joiner's way to the relay is in it)
  up-down      steps up in rate taken back within 20 s, an hour
  desync       games with a DESYNC row of the relay; with Dynamic Sector Loading on (X4MP_SPLIT_ATTENTION=2) the relay compares
               identity and inputs only, so 0 says nothing there
  phases       means of the PHASES rows (native_gate_phase_summary), ms a step; '-' for builds that write none

Builds are played by other people, with other saves and on other PCs: a difference between two lines is a question, not a
measurement. Compare a build with another on the same PCs (--runs) before calling it faster.
"""
import argparse
import json
import re
import statistics
import sys
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from functools import partial
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from report_pace import PACE, RATE, held_of                                    # noqa: E402

CPU = re.compile(r'(Ryzen(?: Threadripper)? \w+(?: \d\w+)?|Threadripper \w+|i\d-\d+\w*|Ultra \d \w+)')
DESYNC = re.compile(r'NATIVE_GATE DESYNC tick=(\d+)')
PHASE = re.compile(r'(\w+)=(\d+)/\d+')
MIN_MINUTES = 2      # a game shorter than this says nothing about speed
FLIP_S = 20.0


def read_json(path):
    try:
        found = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def flips(rates):
    """Steps up that were taken back within FLIP_S: rates = [(first step, from hz, to hz)]."""
    return sum(1 for a, b in zip(rates, rates[1:]) if a[2] > a[1] and b[2] < b[1] and (b[0]-a[0])/a[2] <= FLIP_S)


def game_of(text):
    """One relay.log's numbers, None without two minutes of steps."""
    pace = [(int(m[1]), int(m[2]), float(m[3]), held_of(m[10])) for m in PACE.finditer(text)]
    pace = [row for row in pace if row[2] > 0]
    if len(pace) < MIN_MINUTES:
        return None
    seconds = sum(ticks/sps for ticks, _, sps, _ in pace)
    held = Counter()
    for _, _, _, slots in pace:
        for slot, (ms, _) in slots.items():
            held[slot] += ms/1000
    rates = [(int(m[1]), int(m[2]), int(m[3])) for m in RATE.finditer(text)]
    first = DESYNC.search(text)
    return {'key': (pace[0][1], pace[0][2], pace[1][2]), 'seconds': seconds, 'steps': sum(row[0] for row in pace),
            'minutes': [row[2] for row in pace], 'held': dict(held), 'flips': flips(rates), 'changes': len(rates),
            'desync': int(first[1]) if first else None}


def report_of(folder, names):
    """(build, session, slot, CPU, games, phase rows) of one report."""
    folder = Path(folder)
    summary = read_json(folder/'summary.json')
    release = str(summary.get('release') or '')
    if not release:
        return None
    build = next((name for start, name in names.items() if release.startswith(start)), release[:12])
    cpu = CPU.search(json.dumps(read_json(folder/'machine.json').get('hardware', {})))
    games = []
    for path in sorted(folder.glob('runs/*/relay.log')):
        found = game_of(path.read_text(encoding='utf-8', errors='replace'))
        if found:
            games.append(found)
    rows = (summary.get('timing') or {}).get('phases') or []
    phases = [{k: int(v)/1000 for k, v in PHASE.findall(str(row))} for row in rows]
    return build, summary.get('game'), summary.get('slot'), cpu[1] if cpu else '?', games, [p for p in phases if p]


def percentile(values, share):
    values = sorted(values)
    return values[min(len(values)-1, int(share*len(values)))]


def line(name, games, phases):
    seconds = sum(g['seconds'] for g in games)
    minutes = [v for g in games for v in g['minutes']]
    host = sum(g['held'].get(1, 0.0) for g in games)
    joiner = sum(v for g in games for slot, v in g['held'].items() if slot != 1)
    text = (f"{name:<14} games {len(games):>3}  hours {seconds/3600:5.1f}  steps/s {sum(g['steps'] for g in games)/seconds:4.1f} "
            f"({percentile(minutes, 0.1):.0f}-{percentile(minutes, 0.9):.0f})  waited for host {100*host/seconds:4.1f}% "
            f"joiner {100*joiner/seconds:4.1f}%  up-down/h {3600*sum(g['flips'] for g in games)/seconds:5.1f}  "
            f"desync {sum(g['desync'] is not None for g in games)}/{len(games)}  phases ")
    if not phases:
        return text+'-'
    keys = list(dict.fromkeys(key for row in phases for key in row))
    return text+' '.join(f'{key} {statistics.mean(row[key] for row in phases if key in row):.1f}' for key in keys)


def collect(reports):
    """{build: ([its games, each once], [its PHASES rows])}; a game carries its PCs' CPUs by slot."""
    cpus, best, phases = defaultdict(dict), {}, defaultdict(list)
    for build, session, slot, cpu, games, rows in reports:
        if session and slot:
            cpus[session][slot] = cpu
        phases[build] += rows
        for game in games:
            key = (build, game['key'])
            if key not in best or game['seconds'] > best[key]['seconds']:
                best[key] = dict(game, session=session)
    out = defaultdict(lambda: ([], []))
    for (build, _), game in best.items():
        game['cpus'] = dict(sorted(cpus.get(game['session'], {}).items()))
        out[build][0].append(game)
    for build, rows in phases.items():
        out[build][1].extend(rows)
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('folder', type=Path)
    p.add_argument('--release', type=Path, help='a JSON file: release id (its first letters) -> version')
    p.add_argument('--runs', action='store_true', help='one line a game too')
    args = p.parse_args(argv)
    names = read_json(args.release) if args.release else {}
    folders = sorted(path.parent for path in args.folder.glob('*/summary.json'))
    if not folders:
        raise SystemExit(f'no unpacked reports under {args.folder}')
    with ProcessPoolExecutor(min(6, len(folders))) as pool:
        reports = [r for r in pool.map(partial(report_of, names=names), folders, chunksize=4) if r]
    for build, (games, phases) in sorted(collect(reports).items()):
        if not games:
            continue
        print(line(build, games, phases))
        for game in sorted(games, key=lambda g: -g['seconds']) if args.runs else ():
            print('    '+line('', [game], []).strip()[:-len('  phases -')], ' ', ', '.join(f'{s}: {c}' for s, c in game['cpus'].items()))
    return 0


if __name__ == '__main__':
    sys.exit(main())
