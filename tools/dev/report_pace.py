#!/usr/bin/env python3
"""A fetched report's speed in one command: the step rate per minute, who the lockstep waited for, the rate changes and
their reasons, each PC's frames, and where a step's time went (the gate's PHASES rows).

    python tools/dev/report_pace.py FOLDER [FOLDER ...] [--windows N]

FOLDER: a fetched report (.local/reports/<code>/ of tools/dev/fetch_reports.py: report.zip unpacked into files/), a run
folder, or any folder holding them. Local files only; nothing is sent or changed. Read per folder:
- machine.json: the PC's class (CPU, cores, memory, graphics card, display rate);
- summary.json: slot and players; timing.relay_pace (the relay's last PACE rows) and timing.phases (the gate's last
  PHASES rows, src/lockstep/launcher/reportsummary.py);
- relay.log (the host's PC; tools/dev/native_gate_relay.py PaceWatch): every 'NATIVE_GATE PACE' row, one a minute:
    ticks=N from=T steps_per_s=R p50_ms= p90_ms= p99_ms= max_ms= slips=A/B held=S:MS/C,...
  R = the steps released in the window over its seconds; p50..max = the intervals between two releases; slips = intervals
  over 50 / 100 ms; held S:MS/C = in C releases that came more than 1.2 steps after the one before, the last report in
  was slot S's, and the release waited MS ms in all for it after the second-to-last one (or the release before). The
  share MS over the window's seconds is the time everybody waited for that one PC: the host's own slot can be held too
  (its X4 reports to the relay like every other). The HITCH rows' kinds (slot / every / relay / drop / hold) and the
  RATE rows (the dynamic step rate: why=down slot=S busy_ms=<that PC's own work a step>) say the rest;
- engine-output.log (each PC's X4): the last RENDER_PACE row (frames as shown: int_x1000 = the mean interval between
  two shown frames in steps of 1/hz; a frame advancing under 0.05 steps is a stall), the gate's own PACE rows (pace
  holds = steps that waited for the clock: this PC was ahead; slips = steps whose inputs came after their deadline:
  it waited for the others or for itself), and the PHASES rows (native_gate_phase_summary; mean and max ms a step of
  each phase over the window, steps and frames a second).
"""
import argparse
import json
import math
import re
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

PACE = re.compile(r'NATIVE_GATE PACE ticks=(\d+) from=(\d+) steps_per_s=([\d.]+) p50_ms=([\d.]+) p90_ms=([\d.]+) '
                  r'p99_ms=([\d.]+) max_ms=(\d+) slips=(\d+)/(\d+) held=(\S+)')
HITCH = re.compile(r'NATIVE_GATE HITCH tick=(\d+) gap_ms=(\d+) kind=(\w+) held_by=(\S+)')
RATE = re.compile(r'NATIVE_GATE RATE epoch=\d+ from=(\d+) hz=(\d+)->(\d+) why=(\w+) slot=(\S+) busy_ms=(\S+) frame_ms=(\S+)')
GATE_PACE = re.compile(r'NATIVE_GATE PACE tick=(\d+) pace=\d+ hz=(\d+) holds=(\d+) held_us=(\d+) slips=(\d+) '
                       r'slipped_us=(\d+)')
RENDER = re.compile(r'NATIVE_GATE RENDER_PACE tick=(\d+) .*? n=(\d+) int_x1000=(\d+) .*? stalls=(\d+) w_n=(\d+) '
                    r'w_int_x1000=(\d+) .*? w_stalls=(\d+)')
PHASES = re.compile(r'NATIVE_GATE PHASES (tick=\d+ [^\r\n]*)')
MB = 1 << 20


def held_of(text):
    """'1:8/1,2:1347/33' -> {slot: (ms, releases)}; '-' -> {}."""
    out = {}
    for part in text.split(','):
        slot, _, rest = part.partition(':')
        ms, _, count = rest.partition('/')
        if slot.isdigit() and ms.isdigit() and count.isdigit():
            out[int(slot)] = (int(ms), int(count))
    return out


def pace_rows(text):
    rows = []
    for m in PACE.finditer(text):
        ticks, sps = int(m.group(1)), float(m.group(3))
        rows.append({'from': int(m.group(2)), 'ticks': ticks, 'steps_per_s': sps, 'seconds': ticks / sps if sps else 0.0,
                     'p50': float(m.group(4)), 'p99': float(m.group(6)), 'max': int(m.group(7)),
                     'slips': (int(m.group(8)), int(m.group(9))), 'held': held_of(m.group(10))})
    return rows


def pace_totals(rows):
    """The ticks-weighted steps a second and each slot's held share of all the windows' seconds."""
    seconds = sum(r['seconds'] for r in rows)
    held = defaultdict(int)
    for r in rows:
        for slot, (ms, _) in r['held'].items():
            held[slot] += ms
    return {'windows': len(rows), 'steps_per_s': sum(r['ticks'] for r in rows) / seconds if seconds else 0.0,
            'seconds': seconds, 'held_share': {s: ms / 1000 / seconds for s, ms in sorted(held.items())} if seconds else {},
            'p50_median': statistics.median(r['p50'] for r in rows) if rows else 0.0}


def held_text(held, seconds):
    return ' '.join(f'{s}:{100 * ms / 1000 / seconds:4.1f}%/{n}' for s, (ms, n) in sorted(held.items())) if seconds else '-'


def phases_of(text):
    """A PHASES row's fields: tick=, n=, sps_x10=, fps_x10=, then <phase>=<mean us>/<max us>."""
    out = {}
    for field in text.split():
        key, _, value = field.partition('=')
        out[key] = value
    return out


def read(path, limit=None):
    with open(path, 'rb') as handle:
        data = handle.read() if limit is None else handle.read(limit)
    return data.decode('utf-8', 'replace')


def machine_line(path):
    try:
        d = json.loads(read(path))
    except (OSError, ValueError):
        return None
    hw = d.get('hardware') or {}
    cpu, mem = hw.get('cpu') or {}, hw.get('memory') or {}
    gpus = [g.get('name') for g in hw.get('gpus') or () if isinstance(g, dict) and (g.get('vram_mb') or 0) > 2048]
    hz = [x.get('refresh_hz') for x in hw.get('displays') or () if isinstance(x, dict) and x.get('primary')]
    return (f"cpu={cpu.get('brand')} cores={cpu.get('physical_cores')}/{cpu.get('logical_cpus')} "
            f"ram_gb={round((mem.get('total_mb') or 0) / 1024)} gpu={','.join(gpus) or '-'} display_hz={hz[0] if hz else '-'}")


def engine_lines(path):
    text = read(path)
    lines = []
    gate = [tuple(int(x) for x in m.groups()) for m in GATE_PACE.finditer(text)]
    hz = gate[-1][1] if gate else 0
    renders = [tuple(int(x) for x in m.groups()) for m in RENDER.finditer(text)]
    renders = [r for r in renders if r[1]]
    if renders and hz:
        tick, n, mean, stalls, w_n, w_mean, w_stalls = renders[-1]
        windows = [hz * 1000 / r[5] for r in renders if r[5]]
        lines.append(f'  frames: {hz * 1000 / mean:.0f} a second over the run (to tick {tick}, {n} frames, stalls '
                     f'{100 * stalls / n:.1f}%); per row window {min(windows):.0f}..{max(windows):.0f}, last {windows[-1]:.0f}'
                     if windows else f'  frames: {hz * 1000 / mean:.0f} a second (to tick {tick})')
    if len(gate) >= 2:
        a, b = gate[0], gate[-1]
        steps = b[0] - a[0]
        if steps > 0:
            lines.append(f'  own pace ticks {a[0]}..{b[0]} at hz={hz}: clock holds {100 * (b[2] - a[2]) / steps:.0f}% of the steps '
                         f'({(b[3] - a[3]) / 1000 / steps:.1f} ms a step: ahead), slips {100 * (b[4] - a[4]) / steps:.0f}% '
                         f'({(b[5] - a[5]) / 1000 / steps:.1f} ms a step: behind)')
    phases = [phases_of(m.group(1)) for m in PHASES.finditer(text)]
    if phases:
        lines += ['  phases (engine log):'] + phase_table(phases)
    return lines


def phase_table(rows, keep=8):
    """The PHASES rows: per phase the mean of the windows' means and the largest max (ms a step), then the last rows."""
    means, maxes = defaultdict(list), defaultdict(int)
    for row in rows:
        for key, value in row.items():
            # Lua floors the window mean but preserves fractional microseconds in its maximum.
            times = re.fullmatch(r'([0-9]+)/([0-9]+(?:\.[0-9]+)?)', value)
            if times:
                mean, top = map(float, times.groups())
                if math.isfinite(mean) and math.isfinite(top):
                    means[key].append(mean)
                    maxes[key] = max(maxes[key], top)
    order = sorted(means, key=lambda k: -statistics.fmean(means[k]))
    out = ['    ' + ' '.join(f'{k}={statistics.fmean(means[k]) / 1000:.2f}/{maxes[k] / 1000:.0f}' for k in order) +
           '  (ms a step: mean/max)']
    sps = [int(r['sps_x10']) / 10 for r in rows if r.get('sps_x10', '').isdigit()]
    fps = [int(r['fps_x10']) / 10 for r in rows if r.get('fps_x10', '').isdigit()]
    if sps:
        out.append(f'    steps a second {min(sps):.1f}..{max(sps):.1f}' + (f', frames {min(fps):.0f}..{max(fps):.0f}' if fps else ''))
    return out


def relay_lines(path, windows):
    text = read(path)
    rows = pace_rows(text)
    lines = []
    if rows:
        t = pace_totals(rows)
        lines.append(f'  pace: {t["windows"]} windows, {t["steps_per_s"]:.1f} steps a second, p50 {t["p50_median"]:.0f} ms; '
                     'waited for: ' + (' '.join(f'slot {s} {100 * v:.1f}%' for s, v in t['held_share'].items()) or '-'))
        for r in rows[-windows:] if windows else rows:
            lines.append(f'    from {r["from"]:>6} {r["steps_per_s"]:5.1f}/s p50 {r["p50"]:5.1f} p99 {r["p99"]:6.1f} '
                         f'max {r["max"]:>5} slips {r["slips"][0]}/{r["slips"][1]} held {held_text(r["held"], r["seconds"])}')
    hitches = [m.groups() for m in HITCH.finditer(text)]
    if hitches:
        kinds = Counter((k, h) for _, _, k, h in hitches)
        lines.append('  hitches: ' + ' '.join(f'{k}:{h}={n}' for (k, h), n in kinds.most_common(8)))
    rates = [m.groups() for m in RATE.finditer(text)]
    if rates:
        why = Counter((w, s) for _, _, _, w, s, _, _ in rates)
        busy = defaultdict(list)
        for _, _, _, _, s, b, _ in rates:
            try:
                busy[s].append(float(b))
            except ValueError:
                pass
        lines.append(f'  rate: {rates[0][1]} -> {rates[-1][2]} Hz in {len(rates)} changes; ' +
                     ' '.join(f'{w}:slot{s}={n}' for (w, s), n in why.most_common(6)) + '; busy ms a step (median): ' +
                     ' '.join(f'slot{s}={statistics.median(v):.1f}' for s, v in sorted(busy.items())))
    return lines


def report(folder, windows=0, out=print):
    folder = Path(folder)
    out(f'== {folder}')
    for path in sorted(folder.rglob('machine.json'))[:1]:
        line = machine_line(path)
        if line:
            out('  machine: ' + line)
    for path in sorted(folder.rglob('summary.json')):
        try:
            s = json.loads(read(path))
        except (OSError, ValueError):
            continue
        if 'timing' in s:
            phases = [phases_of(r) for r in (s['timing'] or {}).get('phases') or ()]
            out(f'  summary {path.relative_to(folder)}: slot {s.get("slot")} of {s.get("players")}, '
                f'{len((s["timing"] or {}).get("relay_pace") or ())} pace rows, {len(phases)} phase rows')
            if phases:
                out('\n'.join(phase_table(phases)))
    seen = set()
    for path in sorted(folder.rglob('*.log')):
        key = (path.name, path.stat().st_size)
        if key in seen:
            continue
        seen.add(key)
        lines = relay_lines(path, windows) if path.name == 'relay.log' else (
            engine_lines(path) if path.name == 'engine-output.log' else [])
        if lines:
            out(f' {path.relative_to(folder)} ({path.stat().st_size / MB:.1f} MB)')
            out('\n'.join(lines))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('folders', nargs='+')
    parser.add_argument('--windows', type=int, default=0, help='PACE windows listed per relay log (0: all)')
    args = parser.parse_args(argv)
    for folder in args.folders:
        report(folder, args.windows)
    return 0


if __name__ == '__main__':
    sys.exit(main())
