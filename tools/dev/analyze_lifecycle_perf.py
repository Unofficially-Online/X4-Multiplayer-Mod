"""Fleet-wide client lifecycle & MSI performance analyzer.

Reads a directory of fetched report folders, report.zip archives, or summary.json
files and prints a p50 / p90 / p99 / max + sample-count table grouped by
lifecycle category/phase (msi, launch, host, join, hotjoin, load, save, resync)
plus a hardware-tier breakdown from machine.json.

Usage:
    python tools/dev/analyze_lifecycle_perf.py <path> [<path> ...]
    python tools/dev/analyze_lifecycle_perf.py reports_dir --json
    python tools/dev/analyze_lifecycle_perf.py reports_dir --category load --category resync
"""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import sys
import zipfile

CATEGORY_ORDER = ('msi', 'launch', 'host', 'join', 'hotjoin', 'load', 'save', 'resync')
KEY_TIER_PHASES = (
    ('msi', 'total'),
    ('launch', 'x4_spawn_to_lobby_ready'),
    ('host', 'new_session_total'),
    ('host', 'upload_session'),
    ('join', 'download_session'),
    ('load', 'load_to_tick0'),
    ('load', 'total_to_playable'),
    ('save', 'periodic_save'),
    ('resync', 'total_ms'),
)


def percentile(values, pct):
    """Linearly interpolated percentile (pct in 0..100) of a sorted or unsorted sequence."""
    if not values:
        return None
    ordered = sorted(float(v) for v in values)
    if len(ordered) == 1:
        return ordered[0]
    rank = (pct / 100.0) * (len(ordered) - 1)
    lo = int(math.floor(rank))
    hi = min(len(ordered) - 1, lo + 1)
    frac = rank - lo
    return ordered[lo] + (ordered[hi] - ordered[lo]) * frac


def _safe_json(text):
    try:
        data = json.loads(text)
        return data if isinstance(data, dict) else None
    except (ValueError, TypeError):
        return None


def _parse_jsonl(text):
    out = []
    for line in (text or '').splitlines():
        line = line.strip()
        if not line:
            continue
        item = _safe_json(line)
        if item and isinstance(item.get('cat'), str) and isinstance(item.get('phase'), str) and isinstance(item.get('ms'), (int, float)):
            out.append(item)
    return out


def _install_events(install_data):
    """Convert an install-perf.json dict into synthetic (cat='msi', phase, ms) records."""
    if not isinstance(install_data, dict):
        return []
    stages = install_data.get('stages_ms')
    if not isinstance(stages, dict):
        return []
    meta = {}
    if isinstance(install_data.get('upgrade'), bool):
        meta['upgrade'] = install_data['upgrade']
    if isinstance(install_data.get('file_count'), int):
        meta['file_count'] = install_data['file_count']
    events = []
    for stage, val in stages.items():
        if isinstance(val, (int, float)) and not isinstance(val, bool) and val >= 0:
            events.append({'cat': 'msi', 'phase': str(stage), 'ms': float(val), **meta})
    return events


def _summary_fallback_events(summary):
    """Extract approximate samples from summary.json['perf'] when raw perf-timings.jsonl is absent."""
    perf = summary.get('perf') if isinstance(summary, dict) else None
    if not isinstance(perf, dict):
        return []
    events = []
    cats = perf.get('categories')
    if isinstance(cats, dict):
        for cat, cat_val in cats.items():
            if not isinstance(cat_val, dict):
                continue
            phases = cat_val.get('phases') if isinstance(cat_val.get('phases'), dict) else cat_val
            for phase, stats in phases.items():
                if not isinstance(stats, dict):
                    continue
                n = int(stats.get('n') or 0)
                p50 = stats.get('p50_ms')
                mx = stats.get('max_ms')
                total_bytes = stats.get('bytes')
                mbps = stats.get('mbps')
                if mbps is None and isinstance(stats.get('mb_s'), (int, float)):
                    mbps = float(stats['mb_s']) * 1.048576   # MiB/s -> MB/s
                if n <= 0 or not isinstance(p50, (int, float)):
                    continue
                ev = {'cat': str(cat), 'phase': str(phase), 'ms': float(p50)}
                if isinstance(total_bytes, (int, float)) and total_bytes > 0:
                    ev['bytes'] = int(total_bytes / n)
                if isinstance(mbps, (int, float)) and mbps > 0:
                    ev['mbps'] = float(mbps)
                events.append(ev)
                if n > 1 and isinstance(mx, (int, float)):
                    ev2 = {'cat': str(cat), 'phase': str(phase), 'ms': float(mx)}
                    if isinstance(mbps, (int, float)) and mbps > 0:
                        ev2['mbps'] = float(mbps)
                    events.append(ev2)
    install = perf.get('install')
    if isinstance(install, dict):
        events.extend(_install_events(install))
    return events


def hardware_tiers(machine):
    """Extract coarse hardware tier labels from machine.json (or {} if absent)."""
    if not isinstance(machine, dict):
        return {}
    hw = machine.get('hardware') if isinstance(machine.get('hardware'), dict) else {}
    tiers = {}

    # RAM tier
    mem = hw.get('memory') if isinstance(hw.get('memory'), dict) else {}
    ram_gb = mem.get('total_gb') or mem.get('total_gib')
    if ram_gb is None and isinstance(mem.get('total_bytes'), (int, float)):
        ram_gb = mem['total_bytes'] / float(1 << 30)
    if isinstance(ram_gb, (int, float)) and ram_gb > 0:
        if ram_gb <= 18:
            tiers['ram'] = '<=16 GB'
        elif ram_gb <= 40:
            tiers['ram'] = '32 GB'
        else:
            tiers['ram'] = '64+ GB'

    # CPU core tier
    cpu = hw.get('cpu') if isinstance(hw.get('cpu'), dict) else {}
    cores = cpu.get('physical_cores') or cpu.get('cores') or cpu.get('logical_cores')
    if isinstance(cores, (int, float)) and cores > 0:
        if cores <= 6:
            tiers['cpu'] = '<=6 cores'
        elif cores <= 12:
            tiers['cpu'] = '8-12 cores'
        else:
            tiers['cpu'] = '16+ cores'

    # Storage tier (optional field in machine.json if present)
    storage = hw.get('storage') or hw.get('disk')
    disk_kind = None
    if isinstance(storage, dict):
        disk_kind = storage.get('type') or storage.get('media') or storage.get('kind')
    elif isinstance(storage, str):
        disk_kind = storage
    if isinstance(disk_kind, str) and disk_kind.strip():
        up = disk_kind.strip().upper()
        if 'NVME' in up:
            tiers['storage'] = 'NVMe/SSD'
        elif 'SSD' in up:
            tiers['storage'] = 'SSD'
        elif 'HDD' in up:
            tiers['storage'] = 'HDD'
        else:
            tiers['storage'] = disk_kind.strip()[:16]

    # OS tier
    os_info = machine.get('os') if isinstance(machine.get('os'), dict) else {}
    sys_name = str(os_info.get('system') or os_info.get('name') or '').strip()
    if sys_name:
        if 'win' in sys_name.lower():
            tiers['os'] = 'Windows'
        elif 'linux' in sys_name.lower():
            tiers['os'] = 'Linux'
        else:
            tiers['os'] = sys_name[:16]

    return tiers


def load_zip_report(zip_path):
    """Read perf events + machine.json from a single report.zip archive."""
    events = []
    machine = None
    summary = None
    install_seen = False
    try:
        with zipfile.ZipFile(zip_path, 'r') as zf:
            names = zf.namelist()
            if 'machine.json' in names:
                machine = _safe_json(zf.read('machine.json').decode('utf-8', 'replace'))
            if 'summary.json' in names:
                summary = _safe_json(zf.read('summary.json').decode('utf-8', 'replace'))
            if 'install-perf.json' in names:
                inst = _safe_json(zf.read('install-perf.json').decode('utf-8', 'replace'))
                if inst:
                    events.extend(_install_events(inst))
                    install_seen = True
            jsonl_names = [n for n in names if n.endswith('perf-timings.jsonl')]
            for name in jsonl_names:
                events.extend(_parse_jsonl(zf.read(name).decode('utf-8', 'replace')))
    except (OSError, zipfile.BadZipFile):
        return None

    if not events and summary is not None:
        events.extend(_summary_fallback_events(summary))
    elif not install_seen and isinstance(summary, dict):
        inst = (summary.get('perf') or {}).get('install') if isinstance(summary.get('perf'), dict) else None
        if isinstance(inst, dict):
            events.extend(_install_events(inst))

    return {'source': zip_path.name, 'events': events, 'tiers': hardware_tiers(machine)}


def load_dir_report(folder):
    """Read perf events + machine.json from an extracted report or run directory."""
    folder = Path(folder)
    machine = None
    summary = None
    events = []
    install_seen = False

    mpath = folder / 'machine.json'
    if mpath.is_file():
        machine = _safe_json(mpath.read_text(encoding='utf-8', errors='replace'))
    spath = folder / 'summary.json'
    if spath.is_file():
        summary = _safe_json(spath.read_text(encoding='utf-8', errors='replace'))
    ipath = folder / 'install-perf.json'
    if ipath.is_file():
        inst = _safe_json(ipath.read_text(encoding='utf-8', errors='replace'))
        if inst:
            events.extend(_install_events(inst))
            install_seen = True

    for jpath in sorted(folder.rglob('perf-timings.jsonl')):
        try:
            events.extend(_parse_jsonl(jpath.read_text(encoding='utf-8', errors='replace')))
        except OSError:
            pass

    if not events and summary is not None:
        events.extend(_summary_fallback_events(summary))
    elif not install_seen and isinstance(summary, dict):
        inst = (summary.get('perf') or {}).get('install') if isinstance(summary.get('perf'), dict) else None
        if isinstance(inst, dict):
            events.extend(_install_events(inst))

    return {'source': folder.name, 'events': events, 'tiers': hardware_tiers(machine)}


def discover_reports(paths):
    """Discover report bundles from a list of files or directories."""
    reports = []
    visited_dirs = set()

    def scan_dir(root):
        root = Path(root)
        rkey = str(root.resolve())
        if rkey in visited_dirs:
            return
        visited_dirs.add(rkey)

        has_report_files = any((root / name).is_file()
                               for name in ('summary.json', 'perf-timings.jsonl', 'install-perf.json', 'report.json'))
        zips = sorted(p for p in root.iterdir() if p.is_file() and p.suffix.lower() == '.zip')
        subdirs = sorted(p for p in root.iterdir() if p.is_dir())

        if has_report_files:
            rep = load_dir_report(root)
            if rep and rep['events']:
                reports.append(rep)
            # Don't double-count nested runs/ subdirs already absorbed by load_dir_report
            return

        for zp in zips:
            rep = load_zip_report(zp)
            if rep and rep['events']:
                reports.append(rep)
        for sub in subdirs:
            scan_dir(sub)

    for raw in paths:
        p = Path(raw)
        if p.is_file():
            if p.suffix.lower() == '.zip':
                rep = load_zip_report(p)
                if rep and rep['events']:
                    reports.append(rep)
            elif p.name == 'summary.json':
                summary = _safe_json(p.read_text(encoding='utf-8', errors='replace'))
                if summary:
                    mpath = p.with_name('machine.json')
                    machine = _safe_json(mpath.read_text(encoding='utf-8', errors='replace')) if mpath.is_file() else None
                    events = _summary_fallback_events(summary)
                    if events:
                        reports.append({'source': p.name, 'events': events, 'tiers': hardware_tiers(machine)})
            elif p.name == 'perf-timings.jsonl':
                events = _parse_jsonl(p.read_text(encoding='utf-8', errors='replace'))
                if events:
                    reports.append({'source': p.name, 'events': events, 'tiers': {}})
            elif p.name == 'install-perf.json':
                inst = _safe_json(p.read_text(encoding='utf-8', errors='replace'))
                events = _install_events(inst)
                if events:
                    reports.append({'source': p.name, 'events': events, 'tiers': {}})
        elif p.is_dir():
            scan_dir(p)

    return reports


def aggregate(reports, categories=None):
    """Aggregate report samples into per-(category, phase) metrics and hardware tier breakdowns."""
    allowed = set(categories) if categories else None
    buckets = defaultdict(list)
    tier_buckets = defaultdict(lambda: defaultdict(list))  # (axis, tier_val) -> (cat, phase) -> [ms]

    total_events = 0
    for rep in reports:
        tiers = rep.get('tiers') or {}
        for ev in rep.get('events') or ():
            cat = ev['cat']
            if allowed is not None and cat not in allowed:
                continue
            phase = ev['phase']
            ms = float(ev['ms'])
            total_events += 1
            buckets[(cat, phase)].append(ev)
            for axis, label in tiers.items():
                tier_buckets[(axis, label)][(cat, phase)].append(ms)

    def summarize_events(items):
        ms_vals = [float(e['ms']) for e in items]
        mbps_vals = []
        total_bytes = 0
        hits = 0
        hit_total = 0
        for e in items:
            b = e.get('bytes')
            if isinstance(b, (int, float)) and not isinstance(b, bool) and b > 0:
                total_bytes += int(b)
                if e['ms'] > 0:
                    mbps_vals.append((b / 1e6) / (float(e['ms']) / 1000.0))
            elif isinstance(e.get('mbps'), (int, float)) and e['mbps'] > 0:
                mbps_vals.append(float(e['mbps']))
            if isinstance(e.get('cache_hit'), bool):
                hit_total += 1
                if e['cache_hit']:
                    hits += 1
        row = {
            'n': len(ms_vals),
            'p50_ms': round(percentile(ms_vals, 50), 1),
            'p90_ms': round(percentile(ms_vals, 90), 1),
            'p99_ms': round(percentile(ms_vals, 99), 1),
            'max_ms': round(max(ms_vals), 1),
        }
        if total_bytes > 0:
            row['bytes'] = total_bytes
        if mbps_vals:
            row['avg_mbps'] = round(sum(mbps_vals) / len(mbps_vals), 2)
        if hit_total > 0:
            row['cache_hit_pct'] = round(100.0 * hits / hit_total, 1)
        return row

    cat_summary = {}
    ordered_cats = list(CATEGORY_ORDER) + sorted({c for c, _ in buckets if c not in CATEGORY_ORDER})
    for cat in ordered_cats:
        phases = sorted(p for c, p in buckets if c == cat)
        if not phases:
            continue
        cat_summary[cat] = {p: summarize_events(buckets[(cat, p)]) for p in phases}

    tier_summary = {}
    for (axis, label), phase_map in sorted(tier_buckets.items()):
        axis_dict = tier_summary.setdefault(axis, {})
        entries = {}
        for (cat, phase), vals in sorted(phase_map.items()):
            if (cat, phase) in KEY_TIER_PHASES or len(phase_map) <= 6:
                entries[f'{cat}.{phase}'] = {
                    'n': len(vals),
                    'p50_ms': round(percentile(vals, 50), 1),
                    'p90_ms': round(percentile(vals, 90), 1),
                    'max_ms': round(max(vals), 1),
                }
        if entries:
            axis_dict[label] = entries

    return {
        'reports': len(reports),
        'events': total_events,
        'categories': cat_summary,
        'hardware_tiers': tier_summary,
    }


def _fmt_ms(ms):
    if ms is None:
        return '-'
    if ms >= 10000:
        return f'{ms / 1000.0:.1f}s'
    return f'{ms:.0f}ms'


def format_table(summary):
    """Render a crisp ASCII report of lifecycle performance percentiles + hardware tiers."""
    lines = [
        f"X4 Online Lifecycle Performance Summary ({summary['reports']} report(s), {summary['events']} sample(s))",
        '=' * 88,
        f"{'Category':<10} {'Phase':<28} {'N':>4} {'p50':>9} {'p90':>9} {'p99':>9} {'max':>9} {'Notes'}",
        '-' * 88,
    ]
    cats = summary.get('categories') or {}
    if not cats:
        lines.append('(no lifecycle timing samples found)')
        return '\n'.join(lines)

    for cat, phases in cats.items():
        first = True
        for phase, s in phases.items():
            notes = []
            if 'avg_mbps' in s:
                notes.append(f"{s['avg_mbps']:.1f} MB/s")
            if 'cache_hit_pct' in s:
                notes.append(f"hit {s['cache_hit_pct']:.0f}%")
            lines.append(
                f"{(cat if first else ''):<10} {phase:<28} {s['n']:>4} "
                f"{_fmt_ms(s['p50_ms']):>9} {_fmt_ms(s['p90_ms']):>9} "
                f"{_fmt_ms(s['p99_ms']):>9} {_fmt_ms(s['max_ms']):>9} {' '.join(notes)}"
            )
            first = False
        lines.append('-' * 88)

    tiers = summary.get('hardware_tiers') or {}
    if tiers:
        lines.append('')
        lines.append('Hardware Tier Breakdown (key lifecycle stages)')
        lines.append('=' * 88)
        for axis in ('storage', 'ram', 'cpu', 'os'):
            if axis not in tiers:
                continue
            lines.append(f"[{axis.upper()}]")
            for label, stages in sorted(tiers[axis].items()):
                parts = [f"{stage}: p50={_fmt_ms(st['p50_ms'])} (n={st['n']})" for stage, st in sorted(stages.items())]
                lines.append(f"  {label:<12} | " + '; '.join(parts))
    return '\n'.join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description='Aggregate X4 Online client lifecycle & MSI perf timings across reports.')
    parser.add_argument('paths', nargs='+', help='Report folders, report.zip archives, or summary.json files')
    parser.add_argument('--category', action='append', dest='categories',
                        help='Filter to specific category (repeatable: msi, launch, host, join, hotjoin, load, save, resync)')
    parser.add_argument('--json', nargs='?', const='-', default=None,
                        help='Export JSON summary (stdout if no path given, or write to file path)')
    args = parser.parse_args(argv)

    reports = discover_reports(args.paths)
    summary = aggregate(reports, categories=args.categories)

    if args.json is not None:
        encoded = json.dumps(summary, indent=2, sort_keys=True) + '\n'
        if args.json == '-':
            sys.stdout.write(encoded)
        else:
            Path(args.json).write_text(encoded, encoding='utf-8')
    else:
        print(format_table(summary))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
