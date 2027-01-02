#!/usr/bin/env python3
"""Opt-in heavy-battle and busy-station 2-client lockstep performance benchmark and telemetry harness.

Orchestrates repeatable multi-minute 2-client lockstep benchmarks against user-supplied saves
(never committing save files or local paths), aggregates structured JSON telemetry per client and
relay, tags host-load cleanliness so noisy runs are never mistaken for clean baselines, and renders
Baseline vs. Candidate Markdown comparison tables with all figures explicitly labeled MEASURED.

Subcommands:
    # Two released versions on one save, their games in turn, in the background (docs/BENCHMARK.md, for testers):
    python tools/dev/perf_bench.py versus --a X4-Online-<one>.msi --b X4-Online-<other>.msi --save newest \
        --solo 1 --minutes 3 --repeats 3 --background

    # Run repeatable 2-client benchmark against a user-supplied save (windowed, disposable profiles):
    python tools/dev/perf_bench.py run --scenario heavy-battle --label baseline \\
        --save /path/to/battle.xml.gz --gate-dll /path/to/x4lan_gate_64.dll \\
        --minutes 5 --repeats 2 --out .local/perf-bench/heavy-baseline.json

    # Aggregate an existing x4ls run folder offline (no X4 launched):
    python tools/dev/perf_bench.py aggregate .local/runs/20261220-010000 \\
        --scenario heavy-battle --label candidate --out .local/perf-bench/heavy-candidate.json

    # Produce a Markdown comparison table (Baseline vs. Candidate, all figures labeled MEASURED):
    python tools/dev/perf_bench.py compare --baseline baseline.json --candidate candidate.json \\
        --out .local/perf-bench/comparison.md

    # Compare multiple scenarios in one Markdown report:
    python tools/dev/perf_bench.py compare \\
        --pair heavy-battle=battle-base.json:battle-cand.json \\
        --pair busy-station=station-base.json:station-cand.json

Safety & honesty:
  - Runs X4 only through tools/x4ls.py (windowed, disposable profiles, isolated game views);
    never reads, modifies, or deletes the player's normal X4 profile, saves, or settings.
  - Stores only safe labels/basenames (never raw local save paths or process command lines)
    in benchmark JSON and Markdown outputs.
  - Never fabricates metrics; missing signals are recorded as null / n/a.
  - --background: the game stays behind your other windows, muted, below normal priority, and never takes the keyboard
    or the mouse (src/lockstep/launcher/background.py). The result says so, and a comparison of a background run with
    a visible one is marked as not comparable.
"""
from __future__ import annotations

import argparse
from collections import Counter
from datetime import datetime, timezone
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
if str(ROOT / 'src') not in sys.path:
    sys.path.insert(0, str(ROOT / 'src'))

SCHEMA_VERSION = 1
DEFAULT_WARMUP_TICKS = 600
DEFAULT_MINUTES = 3.0
DEFAULT_TICK_HZ = 30
DEFAULT_WINDOW_SIZE = '960x540'
DEFAULT_CLIENTS = 2
DEFAULT_HOST_POLL_S = 5.0
DEFAULT_PREFLIGHT_SAMPLE_S = 1.0
# With extra frames on (native_gate_render_fps) the gate draws at most 60 pictures a second while its window is not in
# front. A benchmark in the background is meant to measure the game as it is played: the limits of a window in front (the
# display's rate) count. Without extra frames (the default of the overlay builder) there is no such limit, and the
# option rules refuse the setting.
BACKGROUND_SETS = ('native_gate_render_background_fps=240',)
# The X4 profile (its index in the launcher's list: 45863) of a benchmark. A play start empties its profile, and the first
# ones are X4 Online's own: the loadouts, station plans and custom starts a person saved in multiplayer are there. No game
# of this tool plays in one of those, also when it is told to.
OWN_PROFILE, PLAYERS_PROFILES = 12, 4
EXTRA_FRAMES, OFF_WORDS = 'native_gate_render_fps', ('false', '0', 'off', 'nil')
VISIBLE, BACKGROUND = 'visible', 'background'

FRAME_TIMING_FIELDS = (
    'sim_us',
    'outside_us',
    'slot10_us',
    'pre_us',
    'checks_us',
    'join_us',
    'wait_us',
    'probe_us',
)
RENDER_MIDSTEP_FIELDS = ('rate_hz', 'busy_us')
TRAVEL_DET_FIELDS = ('pass_us', 'join_wait_us')

# Processes known to cause significant CPU/I/O/GPU contention when running concurrently.
HEAVY_PROCESS_NAMES = frozenset({
    '7z.exe', '7za.exe', '7z', 'blender.exe', 'blender', 'cargo.exe', 'cargo',
    'cinebench.exe', 'cl.exe', 'clang.exe', 'clang++.exe', 'clang', 'clang++',
    'cmake.exe', 'ffmpeg.exe', 'ffmpeg', 'gcc.exe', 'g++.exe', 'gcc', 'g++',
    'handbrakecli.exe', 'handbrake.exe', 'link.exe', 'lld.exe', 'lld-link.exe',
    'msbuild.exe', 'ninja.exe', 'obs64.exe', 'obs32.exe', 'obs', 'prime95.exe',
    'rustc.exe', 'rustc', 'winrar.exe', 'zig.exe', 'zig',
})

IDLE_PROCESS_NAMES = frozenset({
    'system idle process',
    'idle',
    'system',
    'memory compression',
})

DEFAULT_HOST_THRESHOLDS = {
    'other_x4_max': 0,
    'proc_core_pct': 50.0,
    'proc_host_pct': 10.0,
    'known_heavy_core_pct': 15.0,
    'non_bench_host_cpu_pct': 15.0,
    'min_free_ram_gb': 4.0,
    'preflight_min_free_ram_gb': 8.0,
}

# Patterns matching native gate / relay / launcher log lines.
KV_RE = re.compile(r'([A-Za-z_][\w.]*)=(\S+)')
CLIENT_DIR_RE = re.compile(r'^client(\d+)$')
CLIENT_PID_RE = re.compile(r'client\s+(\d+):\s+pid\s+(\d+)')
RELAY_RATE_RE = re.compile(
    r'NATIVE_GATE RATE epoch=(\d+) from=(\d+) hz=(\d+)->(\d+) why=(\S+) '
    r'slot=(\S+) busy_ms=(\S+) frame_ms=(\S+)(?:.*?released=(\d+))?'
)
RELAY_TICK_DYN_RE = re.compile(
    r'NATIVE_GATE RELAY TICK_DYNAMIC min=(\d+) max=(\d+) start=(\d+)'
)
RELAY_LATENCY_RE = re.compile(r'NATIVE_GATE RELAY LATENCY round_trip_ms=([\d.]+)')
RELAY_HITCH_RE = re.compile(
    r'NATIVE_GATE HITCH tick=(\d+) gap_ms=(\d+) kind=(\w+) held_by=(\S+)(?: late=(\S+))?'
)
RELAY_PACE_RE = re.compile(
    r'NATIVE_GATE PACE ticks=(\d+) from=(\d+) steps_per_s=([\d.]+) '
    r'p50_ms=([\d.]+) p90_ms=([\d.]+) p99_ms=([\d.]+) max_ms=(\d+)'
)
RELAY_TICK_RE = re.compile(
    r'NATIVE_GATE tick=(-?\d+) failure=(\S+) done=(\S+)'
    r'(?: first_mismatch=(\d+) mismatches=(\d+))?'
)
CLOCK_SPLIT_RE = re.compile(
    r'NATIVE_GATE CLOCK_SPLIT tick=(\d+) why=(\S+) splits=(\d+)'
)
DESYNC_ROW_RE = re.compile(
    r'NATIVE_GATE DESYNC\b[^\r\n]*\btick=(\d+)(?:[^\r\n]*\bfirst=(\d+))?(?:[^\r\n]*\bmismatches=(\d+))?'
)
RELEASED_AT_RE = re.compile(r'^\{\s*"tick"\s*:\s*(\d+)\s*,\s*"released_at"\s*:\s*([\d.]+)')
ISO_TS_RE = re.compile(
    r'(\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:?\d{2})?)'
)
HMS_TS_RE = re.compile(r'^(\d{2}:\d{2}:\d{2}(?:\.\d+)?)\s+')


# ---------------------------------------------------------------------------------------------------------------------
# Basic utilities and percentile math

def open_text(path: Path):
    """Open plain or .gz log/JSONL text safely."""
    path = Path(path)
    if path.suffix == '.gz':
        return gzip.open(path, 'rt', encoding='utf-8', errors='replace')
    return path.open('r', encoding='utf-8', errors='replace')


def file_sha256_prefix(path: Path, length: int = 12) -> str | None:
    try:
        h = hashlib.sha256()
        with open(path, 'rb') as f:
            for chunk in iter(lambda: f.read(1 << 20), b''):
                h.update(chunk)
        return h.hexdigest()[:length]
    except OSError:
        return None


def parse_kv_first(text: str) -> dict[str, str]:
    """Parse key=value pairs keeping the FIRST occurrence of each key.

    Important for status rows such as TRAVEL_DETERMINISM where the probe prefixes
    `tick=<probe_tick>` and the gate status string also contains its own inner `tick=`.
    """
    out: dict[str, str] = {}
    for key, value in KV_RE.findall(text):
        if key not in out:
            out[key] = value
    return out


def parse_int(value: Any) -> int | None:
    if value is None or isinstance(value, bool):
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def parse_float(value: Any) -> float | None:
    if value is None or isinstance(value, bool):
        return None
    if isinstance(value, str) and value in ('-', 'None', 'null', 'nan', 'NaN', ''):
        return None
    try:
        v = float(value)
    except (TypeError, ValueError):
        return None
    return v if math.isfinite(v) else None


def percentile(values: list[float] | tuple[float, ...], p: float) -> float | None:
    """Linear-interpolation percentile (R-7 / NIST / numpy default) for p in [0, 100]."""
    if not 0.0 <= p <= 100.0:
        raise ValueError(f'percentile p must be within [0, 100], got {p!r}')
    finite = sorted(float(v) for v in values if v is not None and math.isfinite(float(v)))
    n = len(finite)
    if n == 0:
        return None
    if n == 1:
        return finite[0]
    rank = (p / 100.0) * (n - 1)
    lo = math.floor(rank)
    hi = math.ceil(rank)
    if lo == hi:
        return finite[lo]
    frac = rank - lo
    return finite[lo] + frac * (finite[hi] - finite[lo])


def summarize_series(values: list[float] | tuple[float, ...]) -> dict[str, Any]:
    """Return count, mean, p50, p90, p95, and max for a numeric series."""
    finite = sorted(float(v) for v in values if v is not None and math.isfinite(float(v)))
    if not finite:
        return {'count': 0, 'mean': None, 'p50': None, 'p90': None, 'p95': None, 'max': None}
    return {
        'count': len(finite),
        'mean': statistics.fmean(finite),
        'p50': percentile(finite, 50.0),
        'p90': percentile(finite, 90.0),
        'p95': percentile(finite, 95.0),
        'max': finite[-1],
    }


def _in_window(tick: int, warmup_ticks: int, end_tick: int | None) -> bool:
    if tick < warmup_ticks:
        return False
    if end_tick is not None and tick > end_tick:
        return False
    return True


# ---------------------------------------------------------------------------------------------------------------------
# Client log discovery and parsing

def discover_client_logs(run_dir: Path) -> dict[int, Path]:
    """Return {slot: log_path} for a run folder (engine-output.log or x4ls-cK.log, plain or .gz)."""
    run_dir = Path(run_dir)
    found: dict[int, Path] = {}
    if not run_dir.is_dir():
        return found
    for child in sorted(run_dir.iterdir()):
        if not child.is_dir():
            continue
        match = CLIENT_DIR_RE.match(child.name)
        if not match:
            continue
        slot = int(match.group(1))
        candidates = (
            child / 'engine-output.log',
            child / f'x4ls-c{slot}.log',
            child / 'engine-output.log.gz',
            child / f'x4ls-c{slot}.log.gz',
        )
        for path in candidates:
            if path.is_file():
                found[slot] = path
                break
    return found


def _parse_cut_names(text: str | None) -> dict[str, int]:
    out: dict[str, int] = {}
    if not text or text == '-':
        return out
    for part in text.split(','):
        name, sep, count_s = part.partition(':')
        count = parse_int(count_s)
        if sep and name and count is not None:
            out[name] = max(out.get(name, 0), count)
    return out


def parse_client_log(
    path: Path,
    warmup_ticks: int = DEFAULT_WARMUP_TICKS,
    end_tick: int | None = None,
) -> dict[str, Any]:
    """Parse one client's engine-output.log / x4ls-cK.log into structured telemetry metrics."""
    ft_samples: dict[str, list[float]] = {k: [] for k in FRAME_TIMING_FIELDS}
    rm_samples: dict[str, list[float]] = {k: [] for k in RENDER_MIDSTEP_FIELDS}
    td_samples: dict[str, list[float]] = {k: [] for k in TRAVEL_DET_FIELDS}

    all_first_tick: int | None = None
    all_last_tick: int | None = None
    win_first_tick: int | None = None
    win_last_tick: int | None = None
    ft_rows_total = 0
    ft_rows_measured = 0
    rm_rows_measured = 0
    td_rows_measured = 0

    status_cut_gate_max = 0
    status_cut_markers = 0
    status_cut_events = 0
    status_cut_names: dict[str, int] = {}
    gate_tick_hz: int | None = None
    non_normal_stops: list[str] = []

    def note_tick(t: int) -> None:
        nonlocal all_first_tick, all_last_tick, win_first_tick, win_last_tick
        if all_first_tick is None or t < all_first_tick:
            all_first_tick = t
        if all_last_tick is None or t > all_last_tick:
            all_last_tick = t
        if _in_window(t, warmup_ticks, end_tick):
            if win_first_tick is None or t < win_first_tick:
                win_first_tick = t
            if win_last_tick is None or t > win_last_tick:
                win_last_tick = t

    with open_text(Path(path)) as handle:
        for raw_line in handle:
            line = raw_line.rstrip('\r\n')
            at = line.find('NATIVE_GATE ')
            if at < 0:
                continue
            payload = line[at + 12:]
            if payload.endswith(' ...CUT'):
                status_cut_markers += 1

            kind, _, rest = payload.partition(' ')
            if kind == 'ERROR' and rest.startswith('STATUS_ROW_CUT '):
                status_cut_events += 1
                f = parse_kv_first(rest[len('STATUS_ROW_CUT '):])
                cuts = parse_int(f.get('cuts'))
                if cuts is not None:
                    status_cut_gate_max = max(status_cut_gate_max, cuts)
                row_name = f.get('name')
                seen = parse_int(f.get('seen'))
                if row_name and seen is not None:
                    status_cut_names[row_name] = max(status_cut_names.get(row_name, 0), seen)
                for method_name, count in _parse_cut_names(f.get('names')).items():
                    status_cut_names[method_name] = max(status_cut_names.get(method_name, 0), count)
                continue

            if kind == 'FRAME_TIMING':
                f = parse_kv_first(rest)
                tick = parse_int(f.get('tick'))
                if tick is None:
                    continue
                ft_rows_total += 1
                note_tick(tick)
                if not _in_window(tick, warmup_ticks, end_tick):
                    continue
                ft_rows_measured += 1
                for field in FRAME_TIMING_FIELDS:
                    val = parse_float(f.get(field))
                    if val is None:
                        continue
                    # probe_us is emitted as -1 before the first measured probe frame.
                    if field == 'probe_us' and val < 0:
                        continue
                    ft_samples[field].append(val)
                continue

            if kind == 'RENDER_MIDSTEP':
                f = parse_kv_first(rest)
                tick = parse_int(f.get('tick'))
                if tick is None:
                    continue
                note_tick(tick)
                if not _in_window(tick, warmup_ticks, end_tick):
                    continue
                rm_rows_measured += 1
                armed = parse_int(f.get('armed'))
                window_n = parse_int(f.get('window_n'))

                rate_hz = parse_float(f.get('rate_hz'))
                if rate_hz is None:
                    rate_x100 = parse_int(f.get('rate_x100'))
                    if rate_x100 is not None:
                        # Before the rolling window fills (window_n == 0) or when unarmed,
                        # gate emits rate_x100=0 as an uninitialized sentinel.
                        if not (rate_x100 == 0 and (window_n == 0 or armed == 0)):
                            rate_hz = rate_x100 / 100.0
                if rate_hz is not None and rate_hz >= 0:
                    rm_samples['rate_hz'].append(rate_hz)

                busy_us = parse_float(f.get('busy_us'))
                if busy_us is not None and busy_us >= 0:
                    if not (busy_us == 0 and armed == 0):
                        rm_samples['busy_us'].append(busy_us)
                continue

            if kind in ('TRAVEL_DETERMINISM', 'TRAVEL_DET'):
                f = parse_kv_first(rest)
                tick = parse_int(f.get('tick'))
                if tick is None:
                    continue
                note_tick(tick)
                if not _in_window(tick, warmup_ticks, end_tick):
                    continue
                td_rows_measured += 1
                for field in TRAVEL_DET_FIELDS:
                    val = parse_float(f.get(field))
                    if val is not None and val >= 0:
                        td_samples[field].append(val)
                continue

            if kind == 'PACE':
                f = parse_kv_first(rest)
                hz = parse_int(f.get('hz'))
                if hz is not None and hz > 0:
                    gate_tick_hz = hz
                continue

            if kind == 'STOP':
                f = parse_kv_first(rest)
                reason = parse_int(f.get('reason'))
                if reason is not None and reason != 1:
                    non_normal_stops.append(payload[:200])

    status_row_cuts = max(status_cut_gate_max, status_cut_markers, status_cut_events)
    return {
        'log_name': Path(path).name,
        'tick_range': {
            'all_first_tick': all_first_tick,
            'all_last_tick': all_last_tick,
            'measured_first_tick': win_first_tick,
            'measured_last_tick': win_last_tick,
        },
        'rows': {
            'frame_timing_total': ft_rows_total,
            'frame_timing_measured': ft_rows_measured,
            'render_midstep_measured': rm_rows_measured,
            'travel_det_measured': td_rows_measured,
        },
        'frame_timing': {field: summarize_series(ft_samples[field]) for field in FRAME_TIMING_FIELDS},
        'render_midstep': {field: summarize_series(rm_samples[field]) for field in RENDER_MIDSTEP_FIELDS},
        'travel_det': {field: summarize_series(td_samples[field]) for field in TRAVEL_DET_FIELDS},
        'status_row_cuts': status_row_cuts,
        'status_row_cut_details': {
            'gate_cuts_max': status_cut_gate_max,
            'cut_marker_lines': status_cut_markers,
            'error_events': status_cut_events,
            'names': dict(sorted(status_cut_names.items())),
        },
        'gate_tick_hz': gate_tick_hz,
        'non_normal_stops': non_normal_stops[:10],
    }


# ---------------------------------------------------------------------------------------------------------------------
# Relay, errors.log, sync/splits, and load-time parsing

def _read_json_optional(path: Path) -> dict[str, Any]:
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8'))
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _read_text_optional(path: Path) -> str:
    try:
        with open_text(Path(path)) as handle:
            return handle.read()
    except OSError:
        return ''


def parse_relay_rate_transitions(
    relay_log_text: str,
    barrier_data: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Parse Relay RATE transition history from relay.log and/or native-barrier.json."""
    barrier_data = barrier_data or {}
    tick_rate = barrier_data.get('tick_rate') or {}

    dyn_match = RELAY_TICK_DYN_RE.search(relay_log_text)
    dynamic_range = (
        {'min_hz': int(dyn_match.group(1)), 'max_hz': int(dyn_match.group(2)), 'start_hz': int(dyn_match.group(3))}
        if dyn_match else None
    )

    by_key: dict[tuple[int, int], dict[str, Any]] = {}
    for m in RELAY_RATE_RE.finditer(relay_log_text):
        epoch = int(m.group(1))
        from_tick = int(m.group(2))
        old_hz = int(m.group(3))
        new_hz = int(m.group(4))
        slot_raw = m.group(6)
        by_key[(epoch, from_tick)] = {
            'epoch': epoch,
            'from_tick': from_tick,
            'old_hz': old_hz,
            'new_hz': new_hz,
            'why': m.group(5),
            'slot': parse_int(slot_raw),
            'busy_ms': parse_float(m.group(7)),
            'frame_ms': parse_float(m.group(8)),
            'released': parse_int(m.group(9)),
        }

    for item in tick_rate.get('changes') or ():
        if not isinstance(item, dict):
            continue
        epoch = parse_int(item.get('epoch'))
        from_tick = parse_int(item.get('start'))
        new_hz = parse_int(item.get('hz'))
        if epoch is None or from_tick is None or new_hz is None:
            continue
        key = (epoch, from_tick)
        if key not in by_key:
            by_key[key] = {
                'epoch': epoch,
                'from_tick': from_tick,
                'old_hz': parse_int(item.get('from')),
                'new_hz': new_hz,
                'why': item.get('why'),
                'slot': parse_int(item.get('slot')),
                'busy_ms': parse_float(item.get('busy_ms')),
                'frame_ms': parse_float(item.get('frame_ms')),
                'released': parse_int(item.get('released')),
            }

    transitions = sorted(by_key.values(), key=lambda r: (r['from_tick'], r['epoch']))

    base_hz = parse_int(tick_rate.get('base'))
    if base_hz is None and dynamic_range is not None:
        base_hz = dynamic_range['start_hz']
    if base_hz is None and transitions and transitions[0]['old_hz'] is not None:
        base_hz = transitions[0]['old_hz']
    if base_hz is None:
        base_hz = parse_int(barrier_data.get('tick_hz'))

    hz_seen = [h for h in ([base_hz] + [t['new_hz'] for t in transitions]) if h is not None]
    final_hz = transitions[-1]['new_hz'] if transitions else (parse_int(tick_rate.get('now')) or base_hz)

    return {
        'base_hz': base_hz,
        'final_hz': final_hz,
        'min_hz': min(hz_seen) if hz_seen else None,
        'max_hz': max(hz_seen) if hz_seen else None,
        'dynamic_range': dynamic_range,
        'transition_count': len(transitions),
        'transitions': transitions,
    }


def compute_tick_weighted_target_hz(
    base_hz: int | float | None,
    transitions: list[dict[str, Any]],
    start_tick: int | None,
    end_tick: int | None,
) -> float | None:
    """Compute tick-weighted average target Hz over inclusive tick interval [start_tick, end_tick].

    Follows RateSchedule semantics (tools/dev/native_gate_tick_rate.py):
    each transition takes effect at tick == from_tick and holds until the next transition's
    from_tick - 1. Transitions before start_tick update the active target Hz entering the window.
    """
    if base_hz is None or start_tick is None or end_tick is None or end_tick < start_tick:
        return None

    ordered = sorted(
        (t for t in transitions if t.get('from_tick') is not None and t.get('new_hz') is not None),
        key=lambda t: (int(t['from_tick']), int(t.get('epoch') or 0)),
    )

    cur_hz = float(base_hz)
    # Build piecewise-constant segments [(seg_start, seg_end, hz)] covering [start_tick, end_tick].
    cursor = int(start_tick)
    weighted_sum = 0.0
    total_ticks = 0

    for tr in ordered:
        tr_tick = int(tr['from_tick'])
        tr_hz = float(tr['new_hz'])
        if tr_tick <= cursor:
            cur_hz = tr_hz
            continue
        if tr_tick > end_tick:
            break
        seg_ticks = tr_tick - cursor
        weighted_sum += seg_ticks * cur_hz
        total_ticks += seg_ticks
        cursor = tr_tick
        cur_hz = tr_hz

    if cursor <= end_tick:
        seg_ticks = int(end_tick) - cursor + 1
        weighted_sum += seg_ticks * cur_hz
        total_ticks += seg_ticks

    return (weighted_sum / total_ticks) if total_ticks > 0 else None


def parse_relay_hitches(
    relay_log_text: str,
    warmup_ticks: int = DEFAULT_WARMUP_TICKS,
    end_tick: int | None = None,
) -> dict[str, Any]:
    """Parse NATIVE_GATE HITCH rows from relay.log."""
    all_events: list[dict[str, Any]] = []
    in_window_events: list[dict[str, Any]] = []
    for m in RELAY_HITCH_RE.finditer(relay_log_text):
        tick = int(m.group(1))
        gap_ms = int(m.group(2))
        kind = m.group(3)
        held_raw = m.group(4)
        held_by = [int(s) for s in held_raw.split(',') if s.isdigit()] if held_raw != '-' else []
        ev = {'tick': tick, 'gap_ms': gap_ms, 'kind': kind, 'held_by': held_by}
        all_events.append(ev)
        if _in_window(tick, warmup_ticks, end_tick):
            in_window_events.append(ev)

    by_kind_all = dict(sorted(Counter(e['kind'] for e in all_events).items()))
    by_kind_win = dict(sorted(Counter(e['kind'] for e in in_window_events).items()))
    return {
        'total_count': len(all_events),
        'in_window_count': len(in_window_events),
        'max_gap_ms': max((e['gap_ms'] for e in in_window_events), default=0),
        'total_gap_ms': sum(e['gap_ms'] for e in in_window_events),
        'all_max_gap_ms': max((e['gap_ms'] for e in all_events), default=0),
        'by_kind': by_kind_win,
        'all_by_kind': by_kind_all,
        'events': in_window_events[:100],
    }


def _journal_parts(run_dir: Path) -> list[Path]:
    """Return input journal files in tick order (native-inputs.jsonl[.gz] plus any rotated late parts)."""
    run_dir = Path(run_dir)
    base = run_dir / 'native-inputs.jsonl'
    gz = run_dir / 'native-inputs.jsonl.gz'
    if base.is_file():
        late = sorted(
            run_dir.glob('native-inputs-late*.jsonl*'),
            key=lambda p: parse_int(re.search(r'late(\d+)', p.name).group(1)) if re.search(r'late(\d+)', p.name) else 0,
        )
        return [base, *late]
    if gz.is_file():
        return [gz]
    return []


def parse_release_times(run_dir: Path, barrier_data: dict[str, Any] | None = None) -> dict[int, float]:
    """Extract {tick: released_at} from native-barrier.json or native-inputs.jsonl(.gz)."""
    barrier_data = barrier_data or {}
    released = barrier_data.get('released_at')
    if isinstance(released, dict) and released:
        out: dict[int, float] = {}
        for k, v in released.items():
            t = parse_int(k)
            at = parse_float(v)
            if t is not None and at is not None:
                out[t] = at
        if out:
            return out

    out = {}
    for part in _journal_parts(run_dir):
        try:
            with open_text(part) as handle:
                for line in handle:
                    m = RELEASED_AT_RE.match(line)
                    if m:
                        out[int(m.group(1))] = float(m.group(2))
                        continue
                    if '"released_at"' in line:
                        try:
                            row = json.loads(line)
                        except ValueError:
                            continue
                        t = parse_int(row.get('tick'))
                        at = parse_float(row.get('released_at'))
                        if t is not None and at is not None:
                            out[t] = at
        except OSError:
            continue
    return out


def compute_achieved_tps(
    release_times: dict[int, float],
    relay_log_text: str,
    start_tick: int,
    end_tick: int | None,
) -> float | None:
    """Compute achieved steps/sec over [start_tick, end_tick] from released_at stamps or PACE rows."""
    ticks = sorted(t for t in release_times if _in_window(t, start_tick, end_tick))
    if len(ticks) >= 2:
        t0, t1 = ticks[0], ticks[-1]
        span_s = release_times[t1] - release_times[t0]
        if span_s > 0 and t1 > t0:
            return (t1 - t0) / span_s

    # Fallback: tick-weighted steps/s from relay PACE rows inside the window.
    total_ticks = 0
    total_seconds = 0.0
    for m in RELAY_PACE_RE.finditer(relay_log_text):
        n_ticks = int(m.group(1))
        from_tick = int(m.group(2))
        sps = float(m.group(3))
        if sps <= 0 or n_ticks <= 0:
            continue
        if from_tick + n_ticks < start_tick:
            continue
        if end_tick is not None and from_tick > end_tick:
            continue
        total_ticks += n_ticks
        total_seconds += n_ticks / sps
    return (total_ticks / total_seconds) if total_seconds > 0 else None


def parse_errors_log(run_dir: Path) -> dict[str, Any]:
    """Read errors.log byte size, line count, and any STATUS_ROW_CUT entries."""
    path = Path(run_dir) / 'errors.log'
    if not path.is_file():
        return {
            'present': False,
            'bytes': 0,
            'lines': 0,
            'status_row_cut_lines': 0,
            'status_row_cuts_max': 0,
        }
    size = path.stat().st_size
    lines = 0
    cut_lines = 0
    cuts_max = 0
    with open_text(path) as handle:
        for raw_line in handle:
            s = raw_line.strip()
            if not s:
                continue
            lines += 1
            if 'STATUS_ROW_CUT ' in s:
                cut_lines += 1
                f = parse_kv_first(s.split('STATUS_ROW_CUT ', 1)[1])
                c = parse_int(f.get('cuts'))
                if c is not None:
                    cuts_max = max(cuts_max, c)
    return {
        'present': True,
        'bytes': size,
        'lines': lines,
        'status_row_cut_lines': cut_lines,
        'status_row_cuts_max': cuts_max,
    }


def _count_or_len(val: Any) -> int | None:
    if isinstance(val, list):
        return len(val)
    return parse_int(val)


def parse_sync_and_splits(
    run_dir: Path,
    relay_log_text: str,
    barrier_data: dict[str, Any],
    status_data: dict[str, Any],
    summary_data: dict[str, Any],
) -> dict[str, Any]:
    """Cross-check desync and clock_splits counts across all authoritative run artifacts."""
    desync_counts: list[int] = []
    first_desync_candidates: list[int] = []
    clock_split_counts: list[int] = []
    first_clock_split_candidates: list[int] = []

    # 1. desync-status.json
    if status_data:
        m = parse_int(status_data.get('mismatches'))
        if m is not None:
            desync_counts.append(m)
        fm = parse_int(status_data.get('first_mismatch'))
        if fm is not None:
            first_desync_candidates.append(fm)
        cs = _count_or_len(status_data.get('clock_splits'))
        if cs is not None:
            clock_split_counts.append(cs)
        fcs = parse_int(status_data.get('first_clock_split'))
        if fcs is not None:
            first_clock_split_candidates.append(fcs)

    # 2. native-barrier.json (note: clock_splits is a list here, int in desync-status/summary!)
    if barrier_data:
        dmc = parse_int(barrier_data.get('digest_mismatch_count'))
        if dmc is not None:
            desync_counts.append(dmc)
        dmt = barrier_data.get('digest_mismatch_ticks')
        if isinstance(dmt, list):
            desync_counts.append(len(dmt))
            if dmt and parse_int(dmt[0]) is not None:
                first_desync_candidates.append(int(dmt[0]))
        fm = parse_int(barrier_data.get('first_digest_mismatch'))
        if fm is not None:
            first_desync_candidates.append(fm)
        bcs = barrier_data.get('clock_splits')
        if isinstance(bcs, list):
            clock_split_counts.append(len(bcs))
            if bcs and isinstance(bcs[0], list) and bcs[0] and parse_int(bcs[0][0]) is not None:
                first_clock_split_candidates.append(int(bcs[0][0]))
        elif parse_int(bcs) is not None:
            clock_split_counts.append(int(bcs))

    # 3. summary.json
    if summary_data:
        dt = parse_int(summary_data.get('desync_ticks'))
        if dt is not None:
            desync_counts.append(dt)
        fd = parse_int(summary_data.get('first_desync'))
        if fd is not None:
            first_desync_candidates.append(fd)
        scs = _count_or_len(summary_data.get('clock_splits'))
        if scs is not None:
            clock_split_counts.append(scs)

    # 4. relay.log & desyncs.log
    desyncs_text = _read_text_optional(Path(run_dir) / 'desyncs.log')
    combined = relay_log_text + '\n' + desyncs_text
    relay_last_tick: int | None = None
    relay_failure: str | None = None
    for m in RELAY_TICK_RE.finditer(relay_log_text):
        relay_last_tick = int(m.group(1))
        fail = m.group(2)
        if fail and fail != 'none':
            relay_failure = fail
        if m.group(4) is not None:
            first_desync_candidates.append(int(m.group(4)))
        if m.group(5) is not None:
            desync_counts.append(int(m.group(5)))

    desync_ticks_seen: set[int] = set()
    for m in DESYNC_ROW_RE.finditer(combined):
        desync_ticks_seen.add(int(m.group(1)))
        first_desync_candidates.append(int(m.group(2) or m.group(1)))
        if m.group(3) is not None:
            desync_counts.append(int(m.group(3)))
    if desync_ticks_seen:
        desync_counts.append(len(desync_ticks_seen))

    for m in CLOCK_SPLIT_RE.finditer(combined):
        first_clock_split_candidates.append(int(m.group(1)))
        clock_split_counts.append(int(m.group(3)))

    desync_count = max(desync_counts) if desync_counts else 0
    clock_splits_count = max(clock_split_counts) if clock_split_counts else 0
    if first_desync_candidates and desync_count == 0:
        desync_count = 1
    if first_clock_split_candidates and clock_splits_count == 0:
        clock_splits_count = 1

    verdict = barrier_data.get('verdict') or summary_data.get('outcome')
    failure = barrier_data.get('failure') or status_data.get('failure') or relay_failure

    return {
        'desync_count': desync_count,
        'first_desync_tick': min(first_desync_candidates) if first_desync_candidates else None,
        'diverged_now': bool(status_data.get('diverged_now', False)) if status_data else (desync_count > 0),
        'clock_splits_count': clock_splits_count,
        'first_clock_split_tick': min(first_clock_split_candidates) if first_clock_split_candidates else None,
        'relay_last_tick': relay_last_tick,
        'verdict': verdict,
        'failure': failure,
    }


def _parse_iso_epoch(text: str | None) -> float | None:
    if not text:
        return None
    try:
        s = text.strip()
        if s.endswith('Z'):
            s = s[:-1] + '+00:00'
        dt = datetime.fromisoformat(s)
        if dt.tzinfo is None:
            dt = dt.replace(tzinfo=timezone.utc)
        return dt.timestamp()
    except ValueError:
        return None


def _parse_hms_seconds(text: str) -> float | None:
    parts = text.split(':')
    if len(parts) != 3:
        return None
    try:
        return int(parts[0]) * 3600 + int(parts[1]) * 60 + float(parts[2])
    except ValueError:
        return None


def parse_load_time(run_dir: Path, meta_data: dict[str, Any] | None = None) -> dict[str, Any]:
    """Extract wall-clock load time (launch -> Tick 0) from bench-meta.json or timestamped logs."""
    run_dir = Path(run_dir)
    meta = dict(meta_data) if meta_data else _read_json_optional(run_dir / 'bench-meta.json')

    # Priority 1: Live monotonic measurement recorded by perf_bench.py run.
    direct = parse_float(meta.get('load_time_s'))
    if direct is not None and direct >= 0:
        return {
            'load_time_s': direct,
            'source': meta.get('load_time_source') or 'harness_monotonic',
            'client_launch_to_tick0_s': meta.get('client_launch_to_tick0_s') or {},
        }

    t0_mono = parse_float(meta.get('launch_monotonic'))
    t1_mono = parse_float(meta.get('tick0_monotonic'))
    if t0_mono is not None and t1_mono is not None and t1_mono >= t0_mono:
        return {
            'load_time_s': round(t1_mono - t0_mono, 3),
            'source': 'harness_monotonic',
            'client_launch_to_tick0_s': meta.get('client_launch_to_tick0_s') or {},
        }

    t0_ep = parse_float(meta.get('launch_epoch_s')) or _parse_iso_epoch(meta.get('launch_utc'))
    t1_ep = parse_float(meta.get('tick0_epoch_s')) or _parse_iso_epoch(meta.get('tick0_utc'))
    if t0_ep is not None and t1_ep is not None and t1_ep >= t0_ep:
        return {
            'load_time_s': round(t1_ep - t0_ep, 3),
            'source': 'harness_wall_clock',
            'client_launch_to_tick0_s': meta.get('client_launch_to_tick0_s') or {},
        }

    # Priority 2: Timestamped launcher/runner log lines (ISO-8601 or HH:MM:SS).
    for name in ('bench-runner.log', 'launcher.log'):
        path = run_dir / name
        if not path.is_file():
            continue
        launch_iso = tick0_iso = None
        launch_hms = tick0_hms = None
        with open_text(path) as handle:
            for raw_line in handle:
                line = raw_line.strip()
                if not line:
                    continue
                is_launch = ('BENCH_LAUNCH' in line or 'session seed ' in line or 'client 1: pid ' in line)
                is_tick0 = ('BENCH_TICK0' in line or 'NATIVE_GATE tick=0' in line)
                if not (is_launch or is_tick0):
                    continue
                iso_m = ISO_TS_RE.search(line)
                if iso_m:
                    ep = _parse_iso_epoch(iso_m.group(1))
                    if ep is not None:
                        if is_launch and launch_iso is None:
                            launch_iso = ep
                        if is_tick0 and tick0_iso is None:
                            tick0_iso = ep
                else:
                    hms_m = HMS_TS_RE.match(line)
                    if hms_m:
                        sec = _parse_hms_seconds(hms_m.group(1))
                        if sec is not None:
                            if is_launch and launch_hms is None:
                                launch_hms = sec
                            if is_tick0 and tick0_hms is None:
                                tick0_hms = sec
        if launch_iso is not None and tick0_iso is not None and tick0_iso >= launch_iso:
            return {'load_time_s': round(tick0_iso - launch_iso, 3), 'source': f'log_iso:{name}', 'client_launch_to_tick0_s': {}}
        if launch_hms is not None and tick0_hms is not None:
            delta = tick0_hms - launch_hms
            if delta < 0:
                delta += 86400.0  # midnight rollover
            if 0.0 <= delta < 43200.0:
                return {'load_time_s': round(delta, 3), 'source': f'log_hms:{name}', 'client_launch_to_tick0_s': {}}

    return {'load_time_s': None, 'source': None, 'client_launch_to_tick0_s': {}}


# ---------------------------------------------------------------------------------------------------------------------
# Host load sanity check

def _is_x4_process(name: str) -> bool:
    return name.lower() in ('x4.exe', 'x4')


def _is_idle_process(name: str, pid: int) -> bool:
    return pid == 0 or name.lower() in IDLE_PROCESS_NAMES


def _is_known_heavy(name: str) -> bool:
    return name.lower() in HEAVY_PROCESS_NAMES


def windows_process_rows() -> tuple[list[dict[str, Any]], float, float] | None:
    """The PC's programs by Windows' own calls, for a Python without psutil (a release's own): rows with pid, name, start
    time and processor seconds, and the memory (free, all; GB). None where that cannot be read."""
    if os.name != 'nt':
        return None
    import ctypes
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('usage', wintypes.DWORD), ('pid', wintypes.DWORD),
                    ('heap', ctypes.c_size_t), ('module', wintypes.DWORD), ('threads', wintypes.DWORD),
                    ('parent', wintypes.DWORD), ('priority', wintypes.LONG), ('flags', wintypes.DWORD),
                    ('name', wintypes.WCHAR * 260)]

    class Memory(ctypes.Structure):
        _fields_ = [('length', wintypes.DWORD), ('load', wintypes.DWORD), ('total', ctypes.c_uint64),
                    ('free', ctypes.c_uint64), ('rest', ctypes.c_uint64 * 5)]
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.CreateToolhelp32Snapshot.restype = kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    for name in ('Process32FirstW', 'Process32NextW'):
        getattr(kernel, name).argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    times = [wintypes.FILETIME() for _ in range(4)]
    kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    memory = Memory()
    memory.length = ctypes.sizeof(Memory)
    if not kernel.GlobalMemoryStatusEx(ctypes.byref(memory)):
        return None
    listed = kernel.CreateToolhelp32Snapshot(0x2, 0)   # TH32CS_SNAPPROCESS
    if not listed or listed == ctypes.c_void_p(-1).value:
        return None
    rows: list[dict[str, Any]] = []
    entry = Entry()
    entry.size = ctypes.sizeof(Entry)
    try:
        more = kernel.Process32FirstW(listed, ctypes.byref(entry))
        while more:
            handle = kernel.OpenProcess(0x1000, False, entry.pid) if entry.pid else None   # QUERY_LIMITED_INFORMATION
            if handle:   # a program of the system itself does not say its time
                if kernel.GetProcessTimes(handle, *(ctypes.byref(t) for t in times)):
                    made, _, inside, outside = ((t.dwHighDateTime << 32 | t.dwLowDateTime) / 1e7 for t in times)
                    rows.append({'pid': int(entry.pid), 'name': entry.name, 'create_time': made, 'cpu_s': inside + outside})
                kernel.CloseHandle(handle)
            more = kernel.Process32NextW(listed, ctypes.byref(entry))
    finally:
        kernel.CloseHandle(listed)
    return rows, memory.free / (1 << 30), memory.total / (1 << 30)


def sample_host_snapshot(
    own_pids: set[int] | list[int] | tuple[int, ...] = (),
    prev_cpu_times: dict[tuple[int, float], float] | None = None,
    elapsed_s: float | None = None,
    phase: str = 'in_run',
    tick: int | None = None,
    thresholds: dict[str, float] | None = None,
    *,
    process_rows: list[dict[str, Any]] | None = None,
    logical_cpus: int | None = None,
    total_cpu_pct: float | None = None,
    available_ram_gb: float | None = None,
    total_ram_gb: float | None = None,
) -> tuple[dict[str, Any], dict[tuple[int, float], float]]:
    """Capture one host-load snapshot using psutil (or injected process_rows for offline testing).

    Returns (snapshot_dict, next_cpu_times_map). Never stores raw command lines or user paths.
    """
    th = dict(DEFAULT_HOST_THRESHOLDS)
    if thresholds:
        th.update(thresholds)
    own = {int(p) for p in own_pids}
    own.add(os.getpid())

    next_times: dict[tuple[int, float], float] = {}
    rows: list[dict[str, Any]] = []

    if process_rows is not None:
        rows = list(process_rows)
        n_cpus = max(1, int(logical_cpus or os.cpu_count() or 1))
    else:
        try:
            import psutil
        except ImportError:
            psutil = None
        listed = windows_process_rows() if psutil is None else None
        if psutil is None and listed is None:
            snap = {
                't': round(time.time(), 3),
                'phase': phase,
                'tick': tick,
                'psutil_available': False,
                'logical_cpus': max(1, int(os.cpu_count() or 1)),
                'total_cpu_pct': None,
                'available_ram_gb': None,
                'total_ram_gb': None,
                'own_pids': sorted(own),
                'other_x4': [],
                'heavy_processes': [],
                'non_bench_host_cpu_pct': None,
            }
            return snap, next_times

        n_cpus = max(1, int(logical_cpus or (psutil and psutil.cpu_count(logical=True)) or os.cpu_count() or 1))
        if listed is not None:
            for row in listed[0]:
                key = (row['pid'], row['create_time'])
                next_times[key] = row['cpu_s']
                known = prev_cpu_times is not None and elapsed_s and elapsed_s > 0 and key in prev_cpu_times
                rows.append({'pid': row['pid'], 'name': row['name'],
                             'core_pct': 100.0 * max(0.0, row['cpu_s'] - prev_cpu_times[key]) / elapsed_s if known else 0.0})
            available_ram_gb = listed[1] if available_ram_gb is None else available_ram_gb
            total_ram_gb = listed[2] if total_ram_gb is None else total_ram_gb
        if listed is None and total_cpu_pct is None:
            total_cpu_pct = float(psutil.cpu_percent(interval=None))
        if listed is None and (available_ram_gb is None or total_ram_gb is None):
            vm = psutil.virtual_memory()
            available_ram_gb = round(vm.available / (1 << 30), 3)
            total_ram_gb = round(vm.total / (1 << 30), 3)

        for proc in psutil.process_iter(['pid', 'name', 'create_time', 'cpu_times']) if listed is None else ():
            try:
                info = proc.info
                pid = int(info['pid'])
                name = str(info.get('name') or '')
                ctime = float(info.get('create_time') or 0.0)
                ct = info.get('cpu_times')
                cpu_s = float(ct.user + ct.system) if ct is not None else 0.0
                key = (pid, ctime)
                next_times[key] = cpu_s
                core_pct = 0.0
                if prev_cpu_times is not None and elapsed_s and elapsed_s > 0 and key in prev_cpu_times:
                    delta = max(0.0, cpu_s - prev_cpu_times[key])
                    core_pct = (delta / elapsed_s) * 100.0
                rows.append({'pid': pid, 'name': name, 'core_pct': core_pct})
            except (psutil.Error, OSError, KeyError, ValueError, TypeError):
                continue

    other_x4: list[dict[str, Any]] = []
    heavy: list[dict[str, Any]] = []
    non_bench_core_sum = 0.0

    for r in rows:
        pid = int(r['pid'])
        name = str(r.get('name') or '')
        if pid in own or _is_idle_process(name, pid):
            continue
        core_pct = float(r.get('core_pct') or 0.0)
        host_pct = core_pct / n_cpus
        non_bench_core_sum += core_pct

        if _is_x4_process(name):
            other_x4.append({
                'pid': pid,
                'name': name,
                'core_pct': round(core_pct, 1),
                'host_pct': round(host_pct, 2),
            })
            continue

        known = _is_known_heavy(name)
        is_heavy = (
            core_pct >= th['proc_core_pct']
            or host_pct >= th['proc_host_pct']
            or (known and core_pct >= th['known_heavy_core_pct'])
        )
        if is_heavy:
            heavy.append({
                'pid': pid,
                'name': name,
                'core_pct': round(core_pct, 1),
                'host_pct': round(host_pct, 2),
                'known_heavy': known,
            })

    heavy.sort(key=lambda item: (-item['core_pct'], item['name'].lower()))
    non_bench_host_cpu_pct = round(min(100.0, non_bench_core_sum / n_cpus), 2) if rows else None

    snap = {
        't': round(time.time(), 3),
        'phase': phase,
        'tick': tick,
        'psutil_available': True,   # measured (without psutil: by Windows' own calls)
        'logical_cpus': n_cpus,
        'total_cpu_pct': round(float(total_cpu_pct), 2) if total_cpu_pct is not None else None,
        'available_ram_gb': round(float(available_ram_gb), 3) if available_ram_gb is not None else None,
        'total_ram_gb': round(float(total_ram_gb), 3) if total_ram_gb is not None else None,
        'own_pids': sorted(own),
        'other_x4': other_x4,
        'heavy_processes': heavy[:16],
        'non_bench_host_cpu_pct': non_bench_host_cpu_pct,
    }
    return snap, next_times


def evaluate_host_load(
    samples: list[dict[str, Any]],
    thresholds: dict[str, float] | None = None,
    release_check_cpu_rows: list[dict[str, Any]] | None = None,
    warmup_ticks: int = DEFAULT_WARMUP_TICKS,
    end_tick: int | None = None,
) -> dict[str, Any]:
    """Evaluate host-load samples into a CLEAN / NOISY / UNKNOWN sanity verdict."""
    th = dict(DEFAULT_HOST_THRESHOLDS)
    if thresholds:
        th.update(thresholds)

    valid_samples = [s for s in samples if s.get('psutil_available', True)]
    if not valid_samples:
        if release_check_cpu_rows:
            filtered = [
                r for r in release_check_cpu_rows
                if 'others' in r and (r.get('tick') is None or _in_window(int(r['tick']), warmup_ticks, end_tick))
            ]
            if filtered:
                other_max = max(len(r.get('others') or ()) for r in filtered)
                if other_max > th['other_x4_max']:
                    return {
                        'status': 'NOISY',
                        'is_clean': False,
                        'flags': ['other_x4_running'],
                        'sample_count': len(filtered),
                        'other_x4_max': other_max,
                        'peak_non_bench_host_cpu_pct': None,
                        'min_available_ram_gb': None,
                        'offending_processes': [{'name': 'X4.exe', 'hits': sum(1 for r in filtered if r.get('others')), 'peak_core_pct': None, 'peak_host_pct': None}],
                        'thresholds': th,
                        'notes': ['evaluated from release-check-cpu.jsonl (other X4 processes detected)'],
                    }
                return {
                    'status': 'UNKNOWN',
                    'is_clean': None,
                    'flags': [],
                    'sample_count': len(filtered),
                    'other_x4_max': 0,
                    'peak_non_bench_host_cpu_pct': None,
                    'min_available_ram_gb': None,
                    'offending_processes': [],
                    'thresholds': th,
                    'notes': ['only release-check-cpu.jsonl present (0 other X4 seen, but general concurrent processes were not sampled)'],
                }
        return {
            'status': 'UNKNOWN',
            'is_clean': None,
            'flags': [],
            'sample_count': 0,
            'other_x4_max': None,
            'peak_non_bench_host_cpu_pct': None,
            'min_available_ram_gb': None,
            'offending_processes': [],
            'thresholds': th,
            'notes': ['no host-load samples recorded for this run'],
        }

    flags: list[str] = []
    notes: list[str] = []
    other_x4_max = 0
    peak_non_bench_cpu: float | None = None
    min_avail_ram: float | None = None
    offenders: dict[str, dict[str, Any]] = {}
    low_ram_triggered = False

    for snap in valid_samples:
        phase = snap.get('phase') or 'in_run'
        others = snap.get('other_x4') or []
        other_x4_max = max(other_x4_max, len(others))
        for item in others:
            name = str(item.get('name') or 'X4.exe')
            rec = offenders.setdefault(name, {'name': name, 'hits': 0, 'peak_core_pct': 0.0, 'peak_host_pct': 0.0, 'other_x4': True})
            rec['hits'] += 1
            rec['peak_core_pct'] = max(rec['peak_core_pct'], float(item.get('core_pct') or 0.0))
            rec['peak_host_pct'] = max(rec['peak_host_pct'], float(item.get('host_pct') or 0.0))

        for item in snap.get('heavy_processes') or []:
            core_pct = float(item.get('core_pct') or 0.0)
            host_pct = float(item.get('host_pct') or 0.0)
            known = bool(item.get('known_heavy'))
            if (
                core_pct >= th['proc_core_pct']
                or host_pct >= th['proc_host_pct']
                or (known and core_pct >= th['known_heavy_core_pct'])
            ):
                name = str(item.get('name') or 'unknown')
                rec = offenders.setdefault(name, {'name': name, 'hits': 0, 'peak_core_pct': 0.0, 'peak_host_pct': 0.0, 'other_x4': False})
                rec['hits'] += 1
                rec['peak_core_pct'] = max(rec['peak_core_pct'], core_pct)
                rec['peak_host_pct'] = max(rec['peak_host_pct'], host_pct)

        nb_cpu = parse_float(snap.get('non_bench_host_cpu_pct'))
        if nb_cpu is not None:
            peak_non_bench_cpu = nb_cpu if peak_non_bench_cpu is None else max(peak_non_bench_cpu, nb_cpu)

        avail = parse_float(snap.get('available_ram_gb'))
        if avail is not None:
            min_avail_ram = avail if min_avail_ram is None else min(min_avail_ram, avail)
            ram_floor = th['preflight_min_free_ram_gb'] if phase == 'preflight' else th['min_free_ram_gb']
            if avail < ram_floor:
                low_ram_triggered = True

    if other_x4_max > th['other_x4_max']:
        flags.append('other_x4_running')
        notes.append(f'{other_x4_max} concurrent non-benchmark X4 process(es) detected')

    non_x4_offenders = [v for v in offenders.values() if not v.get('other_x4')]
    if non_x4_offenders:
        flags.append('heavy_concurrent_processes')
        top_names = ', '.join(
            f"{p['name']} ({p['peak_core_pct']:.0f}% core)"
            for p in sorted(non_x4_offenders, key=lambda x: -x['peak_core_pct'])[:5]
        )
        notes.append(f'concurrent heavy process(es): {top_names}')

    if peak_non_bench_cpu is not None and peak_non_bench_cpu >= th['non_bench_host_cpu_pct']:
        flags.append('high_non_bench_cpu')
        notes.append(f'peak non-benchmark host CPU reached {peak_non_bench_cpu:.1f}% (>= {th["non_bench_host_cpu_pct"]:.1f}%)')

    if low_ram_triggered:
        flags.append('low_available_memory')
        notes.append(f'available RAM dipped to {min_avail_ram:.2f} GB')

    offending_list = sorted(
        offenders.values(),
        key=lambda x: (not x.get('other_x4', False), -x['peak_core_pct'], x['name'].lower()),
    )
    is_clean = not flags
    return {
        'status': 'CLEAN' if is_clean else 'NOISY',
        'is_clean': is_clean,
        'flags': flags,
        'sample_count': len(valid_samples),
        'other_x4_max': other_x4_max,
        'peak_non_bench_host_cpu_pct': round(peak_non_bench_cpu, 2) if peak_non_bench_cpu is not None else None,
        'min_available_ram_gb': round(min_avail_ram, 3) if min_avail_ram is not None else None,
        'offending_processes': offending_list[:12],
        'thresholds': th,
        'notes': notes,
    }


def _read_jsonl_optional(path: Path) -> list[dict[str, Any]]:
    if not Path(path).is_file():
        return []
    rows: list[dict[str, Any]] = []
    with open_text(Path(path)) as handle:
        for line in handle:
            s = line.strip()
            if not s:
                continue
            try:
                obj = json.loads(s)
            except ValueError:
                continue
            if isinstance(obj, dict):
                rows.append(obj)
    return rows


def preflight_host_check(
    sample_s: float = DEFAULT_PREFLIGHT_SAMPLE_S,
    thresholds: dict[str, float] | None = None,
) -> tuple[dict[str, Any], dict[str, Any]]:
    """Run a brief two-point preflight host-load check before launching X4."""
    _, prev = sample_host_snapshot(phase='preflight', thresholds=thresholds)
    t0 = time.monotonic()
    time.sleep(max(0.1, sample_s))
    snap, _ = sample_host_snapshot(
        prev_cpu_times=prev,
        elapsed_s=max(0.05, time.monotonic() - t0),
        phase='preflight',
        thresholds=thresholds,
    )
    verdict = evaluate_host_load([snap], thresholds=thresholds)
    return snap, verdict


class HostLoadMonitor(threading.Thread):
    """Background host-load poller that writes bench-host-load.jsonl during a live run."""

    def __init__(
        self,
        out_path: Path,
        own_pids_fn,
        tick_fn=None,
        poll_s: float = DEFAULT_HOST_POLL_S,
        thresholds: dict[str, float] | None = None,
        preflight_snap: dict[str, Any] | None = None,
    ):
        super().__init__(daemon=True)
        self.out_path = Path(out_path)
        self.own_pids_fn = own_pids_fn
        self.tick_fn = tick_fn
        self.poll_s = max(0.5, float(poll_s))
        self.thresholds = thresholds
        self.preflight_snap = preflight_snap
        self.stop_event = threading.Event()
        self.samples: list[dict[str, Any]] = []

    def run(self) -> None:
        self.out_path.parent.mkdir(parents=True, exist_ok=True)
        with self.out_path.open('a', encoding='utf-8') as out:
            if self.preflight_snap is not None:
                self.samples.append(self.preflight_snap)
                out.write(json.dumps(self.preflight_snap) + '\n')
                out.flush()
            _, prev = sample_host_snapshot(own_pids=self.own_pids_fn(), phase='in_run', thresholds=self.thresholds)
            last_t = time.monotonic()
            while not self.stop_event.wait(self.poll_s):
                now = time.monotonic()
                tick = self.tick_fn() if callable(self.tick_fn) else None
                snap, prev = sample_host_snapshot(
                    own_pids=self.own_pids_fn(),
                    prev_cpu_times=prev,
                    elapsed_s=max(0.05, now - last_t),
                    phase='in_run',
                    tick=tick,
                    thresholds=self.thresholds,
                )
                last_t = now
                self.samples.append(snap)
                out.write(json.dumps(snap) + '\n')
                out.flush()

    def stop(self) -> None:
        self.stop_event.set()
        self.join(timeout=10.0)


# ---------------------------------------------------------------------------------------------------------------------
# Run aggregation and multi-repeat combination

def aggregate_run(
    run_dir: Path,
    warmup_ticks: int = DEFAULT_WARMUP_TICKS,
    end_tick: int | None = None,
    label: str | None = None,
    scenario: str | None = None,
    meta_override: dict[str, Any] | None = None,
    host_thresholds: dict[str, float] | None = None,
) -> dict[str, Any]:
    """Aggregate one x4ls run directory into structured JSON telemetry per client and relay."""
    run_dir = Path(run_dir)
    if not run_dir.is_dir():
        raise FileNotFoundError(f'run directory not found: {run_dir}')

    meta = _read_json_optional(run_dir / 'bench-meta.json')
    if meta_override:
        meta.update({k: v for k, v in meta_override.items() if v is not None})

    barrier_data = _read_json_optional(run_dir / 'native-barrier.json')
    status_data = _read_json_optional(run_dir / 'desync-status.json')
    summary_data = _read_json_optional(run_dir / 'summary.json')
    relay_log_text = _read_text_optional(run_dir / 'relay.log')

    client_paths = discover_client_logs(run_dir)
    clients: dict[str, dict[str, Any]] = {}
    client_first_ticks: list[int] = []
    client_last_ticks: list[int] = []
    client_win_first_ticks: list[int] = []
    client_win_last_ticks: list[int] = []
    client_gate_hz: int | None = None

    for slot, path in sorted(client_paths.items()):
        parsed = parse_client_log(path, warmup_ticks=warmup_ticks, end_tick=end_tick)
        clients[str(slot)] = parsed
        tr = parsed['tick_range']
        if tr['all_first_tick'] is not None:
            client_first_ticks.append(tr['all_first_tick'])
        if tr['all_last_tick'] is not None:
            client_last_ticks.append(tr['all_last_tick'])
        if tr['measured_first_tick'] is not None:
            client_win_first_ticks.append(tr['measured_first_tick'])
        if tr['measured_last_tick'] is not None:
            client_win_last_ticks.append(tr['measured_last_tick'])
        if parsed['gate_tick_hz'] is not None:
            client_gate_hz = parsed['gate_tick_hz']

    release_times = parse_release_times(run_dir, barrier_data)
    sync = parse_sync_and_splits(run_dir, relay_log_text, barrier_data, status_data, summary_data)
    rate_info = parse_relay_rate_transitions(relay_log_text, barrier_data)

    # Determine overall and measured tick boundaries across relay and client logs.
    last_tick_candidates = [
        t for t in (
            max(release_times) if release_times else None,
            sync['relay_last_tick'],
            parse_int(status_data.get('tick')),
            parse_int(summary_data.get('tick')),
            max(client_last_ticks) if client_last_ticks else None,
        )
        if t is not None and t >= 0
    ]
    full_last_tick = max(last_tick_candidates) if last_tick_candidates else None
    full_first_tick = min(
        [t for t in ([min(release_times)] if release_times else []) + client_first_ticks if t >= 0],
        default=(0 if full_last_tick is not None else None),
    )

    measured_end = min(end_tick, full_last_tick) if (end_tick is not None and full_last_tick is not None) else (
        full_last_tick if full_last_tick is not None else end_tick
    )
    measured_start = warmup_ticks if (measured_end is not None and measured_end >= warmup_ticks) else (
        min(client_win_first_ticks) if client_win_first_ticks else None
    )

    base_hz = rate_info['base_hz'] or client_gate_hz
    if base_hz is None:
        for cfg_path in sorted(run_dir.glob('client*/installed/x4_lan_lab-config.lua')):
            m_hz = re.search(r'native_gate_tick_hz\s*=\s*(\d+)', _read_text_optional(cfg_path))
            if m_hz:
                base_hz = int(m_hz.group(1))
                break
    if rate_info['base_hz'] is None and base_hz is not None:
        rate_info['base_hz'] = base_hz
        rate_info['final_hz'] = rate_info['final_hz'] or base_hz
        rate_info['min_hz'] = rate_info['min_hz'] or base_hz
        rate_info['max_hz'] = rate_info['max_hz'] or base_hz

    tw_hz_measured = compute_tick_weighted_target_hz(
        base_hz, rate_info['transitions'], measured_start, measured_end
    )
    tw_hz_full = compute_tick_weighted_target_hz(
        base_hz, rate_info['transitions'], full_first_tick, full_last_tick
    )

    hitches = parse_relay_hitches(relay_log_text, warmup_ticks=warmup_ticks, end_tick=end_tick)
    achieved_tps = compute_achieved_tps(release_times, relay_log_text, warmup_ticks, end_tick)
    errors_info = parse_errors_log(run_dir)
    load_info = parse_load_time(run_dir, meta)

    net_delay_match = RELAY_LATENCY_RE.search(relay_log_text)
    net_delay_ms = float(net_delay_match.group(1)) if net_delay_match else parse_float(meta.get('net_delay_ms'))

    total_status_row_cuts = sum(c['status_row_cuts'] for c in clients.values())
    if not clients and errors_info['status_row_cuts_max']:
        total_status_row_cuts = max(errors_info['status_row_cuts_max'], errors_info['status_row_cut_lines'])

    host_samples = _read_jsonl_optional(run_dir / 'bench-host-load.jsonl')
    rc_cpu_rows = _read_jsonl_optional(run_dir / 'release-check-cpu.jsonl')
    host_load = evaluate_host_load(
        host_samples,
        thresholds=host_thresholds,
        release_check_cpu_rows=rc_cpu_rows,
        warmup_ticks=warmup_ticks,
        end_tick=end_tick,
    )

    # Privacy/path hygiene: never emit raw local paths from summary/meta; keep basenames only.
    save_name = meta.get('save_name')
    if not save_name and summary_data.get('snapshot'):
        save_name = Path(str(summary_data['snapshot'])).name

    return {
        'schema_version': SCHEMA_VERSION,
        'kind': 'perf_bench_run',
        'measured': True,
        'metadata': {
            'run_id': run_dir.name,
            'label': label or meta.get('label') or run_dir.name,
            'scenario': scenario or meta.get('scenario') or 'unspecified',
            'save_name': save_name,
            'save_sha256': meta.get('save_sha256'),
            'gate_dll_sha256': meta.get('gate_dll_sha256'),
            'clients_count': len(clients) or parse_int(barrier_data.get('clients')),
            'net_delay_ms': net_delay_ms,
            'extra_sets': list(meta.get('extra_sets') or ()),
            'window_mode': meta.get('window_mode') or (BACKGROUND if summary_data.get('background') else VISIBLE),
            'background': meta.get('background') or summary_data.get('background'),
            'collected_utc': datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
        },
        'window': {
            'warmup_ticks': warmup_ticks,
            'end_tick': end_tick,
            'full_first_tick': full_first_tick,
            'full_last_tick': full_last_tick,
            'measured_first_tick': measured_start,
            'measured_last_tick': measured_end,
            'measured_ticks': (measured_end - measured_start + 1) if (measured_start is not None and measured_end is not None and measured_end >= measured_start) else 0,
        },
        'load_time': load_info,
        'clients': clients,
        'relay': {
            'base_hz': rate_info['base_hz'],
            'final_hz': rate_info['final_hz'],
            'min_hz': rate_info['min_hz'],
            'max_hz': rate_info['max_hz'],
            'dynamic_range': rate_info['dynamic_range'],
            'rate_transition_count': rate_info['transition_count'],
            'rate_transitions': rate_info['transitions'],
            'tick_weighted_target_hz': round(tw_hz_measured, 4) if tw_hz_measured is not None else None,
            'full_run_tick_weighted_target_hz': round(tw_hz_full, 4) if tw_hz_full is not None else None,
            'achieved_tps': round(achieved_tps, 4) if achieved_tps is not None else None,
            'hitches': hitches,
            'errors_log_bytes': errors_info['bytes'],
            'errors_log_lines': errors_info['lines'],
            'errors_log_present': errors_info['present'],
            'status_row_cuts': total_status_row_cuts,
            'desync_count': sync['desync_count'],
            'first_desync_tick': sync['first_desync_tick'],
            'diverged_now': sync['diverged_now'],
            'clock_splits_count': sync['clock_splits_count'],
            'first_clock_split_tick': sync['first_clock_split_tick'],
            'verdict': sync['verdict'],
            'failure': sync['failure'],
        },
        'host_load': host_load,
    }


def _median_or_none(values: list[float | int | None]) -> float | None:
    clean = [float(v) for v in values if v is not None and math.isfinite(float(v))]
    return statistics.median(clean) if clean else None


def aggregate_repeats(
    runs: list[dict[str, Any]],
    label: str | None = None,
    scenario: str | None = None,
) -> dict[str, Any]:
    """Combine N repeat run reports into a single structured report (median across repeats)."""
    if not runs:
        raise ValueError('aggregate_repeats requires at least one run report')
    if len(runs) == 1:
        r = dict(runs[0])
        if label:
            r['metadata'] = dict(r['metadata'], label=label)
        if scenario:
            r['metadata'] = dict(r['metadata'], scenario=scenario)
        return r

    first_meta = runs[0]['metadata']
    slots = sorted({s for r in runs for s in r.get('clients', {})}, key=int)

    def combine_dist(getter) -> dict[str, Any]:
        dists = [getter(r) for r in runs]
        counts = [d['count'] for d in dists if d and d.get('count') is not None]
        return {
            'count': sum(counts),
            'mean': _median_or_none([d.get('mean') for d in dists if d]),
            'p50': _median_or_none([d.get('p50') for d in dists if d]),
            'p90': _median_or_none([d.get('p90') for d in dists if d]),
            'p95': _median_or_none([d.get('p95') for d in dists if d]),
            'max': max((d['max'] for d in dists if d and d.get('max') is not None), default=None),
        }

    clients_combined: dict[str, Any] = {}
    for slot in slots:
        clients_combined[slot] = {
            'frame_timing': {
                field: combine_dist(lambda r, s=slot, f=field: r['clients'].get(s, {}).get('frame_timing', {}).get(f))
                for field in FRAME_TIMING_FIELDS
            },
            'render_midstep': {
                field: combine_dist(lambda r, s=slot, f=field: r['clients'].get(s, {}).get('render_midstep', {}).get(f))
                for field in RENDER_MIDSTEP_FIELDS
            },
            'travel_det': {
                field: combine_dist(lambda r, s=slot, f=field: r['clients'].get(s, {}).get('travel_det', {}).get(f))
                for field in TRAVEL_DET_FIELDS
            },
            'status_row_cuts': sum(r['clients'].get(slot, {}).get('status_row_cuts', 0) for r in runs),
        }

    # Conservative host-load aggregation: NOISY if any repeat was noisy.
    hl_statuses = [r['host_load']['status'] for r in runs]
    all_flags = sorted({fl for r in runs for fl in r['host_load'].get('flags', ())})
    if 'NOISY' in hl_statuses:
        hl_status, hl_clean = 'NOISY', False
    elif all(s == 'CLEAN' for s in hl_statuses):
        hl_status, hl_clean = 'CLEAN', True
    else:
        hl_status, hl_clean = 'UNKNOWN', None

    return {
        'schema_version': SCHEMA_VERSION,
        'kind': 'perf_bench_repeats',
        'measured': True,
        'repeats': len(runs),
        'metadata': {
            'run_id': ','.join(r['metadata']['run_id'] for r in runs),
            'label': label or first_meta.get('label'),
            'scenario': scenario or first_meta.get('scenario'),
            'save_name': first_meta.get('save_name'),
            'save_sha256': first_meta.get('save_sha256'),
            'gate_dll_sha256': first_meta.get('gate_dll_sha256'),
            'clients_count': first_meta.get('clients_count'),
            'net_delay_ms': first_meta.get('net_delay_ms'),
            'extra_sets': first_meta.get('extra_sets'),
            'window_mode': '+'.join(sorted({window_mode(r) for r in runs})),
            'background': [r['metadata'].get('background') for r in runs],
            'collected_utc': datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
        },
        'window': runs[0]['window'],
        'load_time': {
            'load_time_s': _median_or_none([r['load_time'].get('load_time_s') for r in runs]),
            'source': runs[0]['load_time'].get('source'),
            'per_repeat_s': [r['load_time'].get('load_time_s') for r in runs],
        },
        'clients': clients_combined,
        'relay': {
            'base_hz': runs[0]['relay'].get('base_hz'),
            'final_hz': runs[-1]['relay'].get('final_hz'),
            'min_hz': min((r['relay']['min_hz'] for r in runs if r['relay'].get('min_hz') is not None), default=None),
            'max_hz': max((r['relay']['max_hz'] for r in runs if r['relay'].get('max_hz') is not None), default=None),
            'rate_transition_count': sum(r['relay'].get('rate_transition_count', 0) for r in runs),
            'rate_transitions': [t for r in runs for t in r['relay'].get('rate_transitions', ())],
            'tick_weighted_target_hz': _median_or_none([r['relay'].get('tick_weighted_target_hz') for r in runs]),
            'full_run_tick_weighted_target_hz': _median_or_none([r['relay'].get('full_run_tick_weighted_target_hz') for r in runs]),
            'achieved_tps': _median_or_none([r['relay'].get('achieved_tps') for r in runs]),
            'hitches': {
                'total_count': sum(r['relay']['hitches']['total_count'] for r in runs),
                'in_window_count': sum(r['relay']['hitches']['in_window_count'] for r in runs),
                'max_gap_ms': max((r['relay']['hitches']['max_gap_ms'] for r in runs), default=0),
                'total_gap_ms': sum(r['relay']['hitches']['total_gap_ms'] for r in runs),
                'by_kind': dict(sorted(sum((Counter(r['relay']['hitches']['by_kind']) for r in runs), Counter()).items())),
            },
            'errors_log_bytes': sum(r['relay'].get('errors_log_bytes', 0) for r in runs),
            'errors_log_lines': sum(r['relay'].get('errors_log_lines', 0) for r in runs),
            'errors_log_present': any(r['relay'].get('errors_log_present') for r in runs),
            'status_row_cuts': sum(r['relay'].get('status_row_cuts', 0) for r in runs),
            'desync_count': sum(r['relay'].get('desync_count', 0) for r in runs),
            'clock_splits_count': sum(r['relay'].get('clock_splits_count', 0) for r in runs),
        },
        'host_load': {
            'status': hl_status,
            'is_clean': hl_clean,
            'flags': all_flags,
            'sample_count': sum(r['host_load'].get('sample_count', 0) for r in runs),
            'other_x4_max': max((r['host_load']['other_x4_max'] for r in runs if r['host_load'].get('other_x4_max') is not None), default=None),
            'peak_non_bench_host_cpu_pct': max(
                (r['host_load']['peak_non_bench_host_cpu_pct'] for r in runs if r['host_load'].get('peak_non_bench_host_cpu_pct') is not None),
                default=None,
            ),
            'min_available_ram_gb': min(
                (r['host_load']['min_available_ram_gb'] for r in runs if r['host_load'].get('min_available_ram_gb') is not None),
                default=None,
            ),
            'per_repeat_status': hl_statuses,
            'notes': [n for r in runs for n in r['host_load'].get('notes', ())],
        },
        'runs': runs,
    }


def load_benchmark_report(path: Path, warmup_ticks: int = DEFAULT_WARMUP_TICKS) -> dict[str, Any]:
    """Load a benchmark JSON report, or aggregate a run directory on the fly."""
    path = Path(path)
    if path.is_dir():
        return aggregate_run(path, warmup_ticks=warmup_ticks)
    data = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(data, dict) or 'relay' not in data or 'clients' not in data:
        raise ValueError(f'{path}: not a perf_bench JSON report')
    return data


# ---------------------------------------------------------------------------------------------------------------------
# Live benchmark preparation and execution (always via x4ls, disposable profiles, windowed)

def sidecar_path_for(save_path: Path) -> Path:
    """Return the expected x4ls sidecar .json path for a .xml.gz or .xml save."""
    save_path = Path(save_path)
    name = save_path.name
    if name.endswith('.xml.gz'):
        return save_path.with_name(name[:-7] + '.json')
    if name.endswith('.xml'):
        return save_path.with_name(name[:-4] + '.json')
    return save_path.with_suffix('.json')


def detect_save_mode(
    save_path: Path | None = None,
    session_json: Path | None = None,
    overlay_dir: Path | None = None,
    session_dir: Path | None = None,
) -> str:
    """Choose how to prepare a benchmark session: 'overlay', 'session_dir', 'continue', or 'raw_save'."""
    if overlay_dir is not None:
        return 'overlay'
    if session_dir is not None:
        return 'session_dir'
    if save_path is None:
        raise ValueError('one of --save, --session-dir, or --overlay must be provided')
    if session_json is not None or sidecar_path_for(save_path).is_file():
        return 'continue'
    return 'raw_save'


def build_benchmark_sets(
    extra_sets: list[str] | tuple[str, ...] = (),
    probe_profile: bool = False,
    sample_ms: int | None = None,
    status_stride: int | None = None,
    fixed_hz: int | None = None,
    tick_dynamic: str | None = None,
) -> list[str]:
    """Assemble --set native_gate_* flags for a benchmark overlay (deduplicated by key)."""
    sets: list[str] = ['native_gate_frame_timing=true']
    if probe_profile:
        sets.append('native_gate_probe_profile=true')
    if sample_ms is not None and sample_ms > 0:
        sets.append(f'native_gate_sample_profile={int(sample_ms)}')
    if status_stride is not None and status_stride > 0:
        sets.append(f'native_gate_status_stride={int(status_stride)}')
    if fixed_hz is not None:
        sets.append(f'native_gate_tick_hz={int(fixed_hz)}')
        sets.append('native_gate_tick_dynamic=false')
    elif tick_dynamic is not None:
        sets.append(f"native_gate_tick_dynamic='{tick_dynamic}'")
    sets.extend(extra_sets)

    # Keep the last assignment per key so caller --set overrides defaults cleanly.
    ordered: list[tuple[str, str]] = []
    seen_idx: dict[str, int] = {}
    for item in sets:
        key = item.split('=', 1)[0].strip()
        if key in seen_idx:
            ordered[seen_idx[key]] = (key, item)
        else:
            seen_idx[key] = len(ordered)
            ordered.append((key, item))
    return [item for _, item in ordered]


def build_prepare_command(
    mode: str,
    out_dir: Path,
    gate_dll: Path,
    minutes: float,
    sets: list[str],
    *,
    save_path: Path | None = None,
    session_json: Path | None = None,
    recipe_overlay: Path | None = None,
    session_dir: Path | None = None,
    players: int = DEFAULT_CLIENTS,
    play_mode: str = 'coop',
    save_every: float = 0.0,
    ships: str | None = None,
    keep_flight: bool = False,
    game_dir: Path | None = None,
    python_exe: str | None = None,
    root: Path = ROOT,
) -> tuple[list[str], Path, Path]:
    """Build the overlay/session preparation command and return (cmd, overlay_dir, snapshot_path)."""
    py = python_exe or sys.executable
    out_dir = Path(out_dir)

    if mode == 'continue':
        if save_path is None:
            raise ValueError('continue mode requires save_path')
        cmd = [
            py, str(root / 'tools' / 'x4ls.py'), 'continue',
            '--save', str(save_path),
            '--gate-dll', str(gate_dll),
            '--out', str(out_dir),
            '--minutes', str(minutes),
            '--save-every', str(save_every),
        ]
        if session_json is not None:
            cmd += ['--session', str(session_json)]
        if recipe_overlay is not None:
            cmd += ['--overlay', str(recipe_overlay)]
        if keep_flight:
            cmd += ['--keep-flight']
        if game_dir is not None:
            cmd += ['--game', str(game_dir)]
        for s in sets:
            cmd += ['--set', s]
        return cmd, out_dir / 'overlay', out_dir / 'session-save.xml.gz'

    if mode == 'session_dir':
        if session_dir is None:
            raise ValueError('session_dir mode requires session_dir')
        snap = Path(session_dir) / 'session-save.xml.gz'
        sess = Path(session_dir) / 'session.json'
        sess_data = _read_json_optional(sess)
        resolved_mode = sess_data.get('mode') or play_mode
        resolved_players = int(sess_data.get('players') or players)
        overlay_out = out_dir / 'overlay'
        cmd = [
            py, str(root / 'tools' / 'build_play_overlay.py'),
            '--snapshot', str(snap),
            '--session', str(sess),
            '--gate-dll', str(gate_dll),
            '--out', str(overlay_out),
            '--players', str(resolved_players),
            '--mode', str(resolved_mode),
            '--minutes', str(minutes),
            '--save-every', str(save_every),
        ]
        for s in sets:
            cmd += ['--set', s]
        return cmd, overlay_out, snap

    if mode == 'raw_save':
        if save_path is None:
            raise ValueError('raw_save mode requires save_path')
        overlay_out = out_dir / 'overlay'
        cmd = [
            py, str(root / 'tools' / 'build_play_overlay.py'),
            '--snapshot', str(save_path),
            '--gate-dll', str(gate_dll),
            '--out', str(overlay_out),
            '--players', str(players),
            '--mode', str(play_mode),
            '--minutes', str(minutes),
            '--save-every', str(save_every),
        ]
        if ships:
            cmd += ['--ships', ships]
        for s in sets:
            cmd += ['--set', s]
        return cmd, overlay_out, Path(save_path)

    raise ValueError(f'unsupported prepare mode: {mode!r}')


def build_play_command(
    overlay_dir: Path,
    snapshot_path: Path,
    *,
    clients: int = DEFAULT_CLIENTS,
    ticks: int | None = None,
    size: str = DEFAULT_WINDOW_SIZE,
    display: int | None = None,
    lanes: Path | None = None,
    game_dir: Path | None = None,
    net_delay_ms: float | None = None,
    timeout_s: int | None = None,
    python_exe: str | None = None,
    solo: int | None = None,
    background: bool = False,
    root: Path = ROOT,
) -> list[str]:
    """Build a safe, windowed, disposable-profile `x4ls play` command.

    background: this tool itself keeps the windows behind the others (execute_play_run), so that every version is
    measured the same way, one from before `x4ls play --background` too; x4ls only opens them without activating them."""
    py = python_exe or sys.executable
    cmd = [
        py, str(root / 'tools' / 'x4ls.py'), 'play',
        *(['--solo', str(solo)] if solo is not None else ['--clients', str(clients)]),
        '--overlay', str(overlay_dir),
        '--snapshot', str(snapshot_path),
        '--close-when-over',
        '--no-focus' if background else '--never-focus',
        '--size', str(size),
    ]
    if ticks is not None:
        cmd += ['--ticks', str(ticks)]
    if display is not None:
        cmd += ['--display', str(display)]
    if lanes is not None:
        cmd += ['--lanes', str(lanes)]
    if game_dir is not None:
        cmd += ['--game', str(game_dir)]
    if net_delay_ms is not None:
        cmd += ['--net-delay', f'{net_delay_ms:g}']
    if timeout_s is not None:
        cmd += ['--timeout', str(timeout_s)]
    return cmd


def _last_relay_tick_fast(run_dir: Path | None) -> int | None:
    if run_dir is None:
        return None
    try:
        with open(Path(run_dir) / 'relay.log', 'rb') as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 4096))
            ticks = re.findall(rb'NATIVE_GATE tick=(\d+) ', f.read())
        return int(ticks[-1]) if ticks else None
    except OSError:
        return None


def _relay_has_tick0(run_dir: Path) -> bool:
    relay_log = Path(run_dir) / 'relay.log'
    if relay_log.is_file():
        try:
            text = relay_log.read_text(encoding='utf-8', errors='replace')
            if 'NATIVE_GATE tick=0 ' in text:
                return True
        except OSError:
            pass
    journal = Path(run_dir) / 'native-inputs.jsonl'
    if journal.is_file():
        try:
            with journal.open('r', encoding='utf-8', errors='replace') as f:
                first = f.readline()
            if re.search(r'"tick"\s*:\s*0\b', first):
                return True
        except OSError:
            pass
    return False


def safe_profile(first: int, clients: int = 1) -> int:
    """The index of client 1's profile, refused where a client would empty one of X4 Online's own (the list wraps round)."""
    from lockstep.launcher.profile import ALL_PROFILES
    if not PLAYERS_PROFILES <= first <= len(ALL_PROFILES) - clients:
        raise SystemExit(f'--first-profile {first}: a benchmark empties its X4 profiles, and the first {PLAYERS_PROFILES} are '
                         f"the ones Silver's Multiplayer Mod plays in; {PLAYERS_PROFILES} to {len(ALL_PROFILES) - clients} are free for it")
    return first


def stay_awake() -> None:
    """Windows keeps the PC and its screen on until this tool ends (nobody may touch it for half an hour)."""
    if os.name == 'nt':
        import ctypes
        ctypes.windll.kernel32.SetThreadExecutionState(0x80000003)   # ES_CONTINUOUS, ES_SYSTEM_REQUIRED, ES_DISPLAY_REQUIRED


def execute_play_run(
    play_cmd: list[str],
    meta_seed: dict[str, Any],
    *,
    runs_root: Path | None = None,
    first_profile: int = OWN_PROFILE,
    host_poll_s: float = DEFAULT_HOST_POLL_S,
    preflight_sample_s: float = DEFAULT_PREFLIGHT_SAMPLE_S,
    strict_host_load: bool = False,
    host_thresholds: dict[str, float] | None = None,
    log=print,
    background: bool = False,
    root: Path = ROOT,
) -> Path:
    """Execute one x4ls play run, recording exact launch->Tick 0 timing and host-load telemetry."""
    runs_root = Path(runs_root or (root / '.local' / 'runs'))
    preflight_snap, preflight_verdict = preflight_host_check(
        sample_s=preflight_sample_s,
        thresholds=host_thresholds,
    )
    if not preflight_verdict['is_clean']:
        flags_s = ', '.join(preflight_verdict['flags'])
        notes_s = '; '.join(preflight_verdict['notes'])
        msg = f"HOST LOAD WARNING ({preflight_verdict['status']} [{flags_s}]): {notes_s}" if notes_s else (
            f"HOST LOAD WARNING ({preflight_verdict['status']} [{flags_s}])"
        )
        log(msg)
        if strict_host_load:
            raise RuntimeError(f'refused (--strict-host-load): {msg}')

    before = set(runs_root.glob('2*')) if runs_root.is_dir() else set()
    env = {**os.environ, 'X4LS_FIRST_PROFILE': str(safe_profile(first_profile)), **kit_environment(root)}
    stay_awake()

    launch_mono = time.monotonic()
    launch_utc = datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.%fZ')
    launch_epoch = time.time()

    proc = subprocess.Popen(
        play_cmd,
        cwd=root,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding='utf-8',
        errors='replace',
        bufsize=1,
    )

    state: dict[str, Any] = {
        'run_dir': None,
        'own_pids': {os.getpid(), proc.pid},
        'client_pids': {},
        'client_launch_mono': {},
        'tick0_mono': None,
        'tick0_utc': None,
        'tick0_epoch': None,
        'lines': [],
    }
    lock = threading.Lock()

    def reader() -> None:
        assert proc.stdout is not None
        for line in proc.stdout:
            s = line.rstrip('\r\n')
            now_m = time.monotonic()
            stamp = datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.%fZ')
            with lock:
                state['lines'].append(f'{stamp} {s}')
                m = CLIENT_PID_RE.search(s)
                if m:
                    slot, pid = int(m.group(1)), int(m.group(2))
                    state['client_pids'][slot] = pid
                    state['own_pids'].add(pid)
                    state['client_launch_mono'][slot] = now_m
            log(f'  [x4ls] {s}')

    reader_thread = threading.Thread(target=reader, daemon=True)
    reader_thread.start()

    def client_pids() -> list[int]:
        with lock:
            return list(state['client_pids'].values())

    keeper = None
    if background:
        from lockstep.launcher.background import Keeper
        keeper = Keeper(client_pids, log)
        keeper.start()

    def get_own_pids() -> set[int]:
        with lock:
            pids = set(state['own_pids'])
        try:
            import psutil
            for child in psutil.Process(proc.pid).children(recursive=True):
                pids.add(child.pid)
        except Exception:
            pass
        return pids

    monitor: HostLoadMonitor | None = None
    try:
        while proc.poll() is None:
            with lock:
                run_dir = state['run_dir']
            if run_dir is None and runs_root.is_dir():
                fresh = sorted(set(runs_root.glob('2*')) - before)
                if fresh:
                    run_dir = fresh[-1]
                    with lock:
                        state['run_dir'] = run_dir
                    monitor = HostLoadMonitor(
                        run_dir / 'bench-host-load.jsonl',
                        own_pids_fn=get_own_pids,
                        tick_fn=lambda rd=run_dir: _last_relay_tick_fast(rd),
                        poll_s=host_poll_s,
                        thresholds=host_thresholds,
                        preflight_snap=preflight_snap,
                    )
                    monitor.start()
            if run_dir is not None and state['tick0_mono'] is None:
                if _relay_has_tick0(run_dir):
                    with lock:
                        state['tick0_mono'] = time.monotonic()
                        state['tick0_utc'] = datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.%fZ')
                        state['tick0_epoch'] = time.time()
                        load_s = state['tick0_mono'] - launch_mono
                    log(f'perf_bench: Tick 0 reached in {load_s:.2f} s (wall-clock load time)')
            time.sleep(0.25)
    finally:
        reader_thread.join(timeout=10.0)
        if monitor is not None:
            monitor.stop()
        behind = keeper.stop() if keeper is not None else None

    fresh = sorted(set(runs_root.glob('2*')) - before) if runs_root.is_dir() else []
    run_dir = state['run_dir'] or (fresh[-1] if fresh else None)
    if run_dir is None:
        raise RuntimeError(f'x4ls play exited ({proc.returncode}) without creating a run directory')

    # Save runner log (timestamped, no raw local secrets) and bench-meta.json sidecar.
    runner_log = run_dir / 'bench-runner.log'
    with runner_log.open('w', encoding='utf-8') as f:
        f.write(f'{launch_utc} BENCH_LAUNCH\n')
        for ln in state['lines']:
            f.write(ln + '\n')
        if state['tick0_utc']:
            f.write(f'{state["tick0_utc"]} BENCH_TICK0\n')

    if monitor is None:
        # Run ended before run_dir was spotted; still persist preflight host-load sample.
        with (run_dir / 'bench-host-load.jsonl').open('a', encoding='utf-8') as f:
            f.write(json.dumps(preflight_snap) + '\n')

    load_time_s = (
        round(state['tick0_mono'] - launch_mono, 3)
        if state['tick0_mono'] is not None else None
    )
    client_load_s = {
        str(slot): round(state['tick0_mono'] - t_m, 3)
        for slot, t_m in sorted(state['client_launch_mono'].items())
        if state['tick0_mono'] is not None and state['tick0_mono'] >= t_m
    }
    meta = dict(meta_seed)
    meta.update({
        'launch_utc': launch_utc,
        'launch_epoch_s': round(launch_epoch, 3),
        'launch_monotonic': round(launch_mono, 6),
        'tick0_utc': state['tick0_utc'],
        'tick0_epoch_s': round(state['tick0_epoch'], 3) if state['tick0_epoch'] is not None else None,
        'tick0_monotonic': round(state['tick0_mono'], 6) if state['tick0_mono'] is not None else None,
        'load_time_s': load_time_s,
        'load_time_source': 'harness_monotonic' if load_time_s is not None else None,
        'client_launch_to_tick0_s': client_load_s,
        'x4ls_returncode': proc.returncode,
        'window_mode': BACKGROUND if background else VISIBLE,
        'background': behind,
    })
    (run_dir / 'bench-meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
    return run_dir


# ---------------------------------------------------------------------------------------------------------------------
# Markdown comparison formatting (Baseline vs. Candidate, explicitly labeled MEASURED)

def _fmt_num(val: float | int | None, decimals: int = 1, unit: str = '') -> str:
    if val is None:
        return 'n/a'
    if decimals == 0:
        s = f'{int(round(val)):,}'
    else:
        s = f'{val:,.{decimals}f}'
    return f'{s} {unit}'.strip() if unit else s


def _fmt_delta(base: float | int | None, cand: float | int | None, decimals: int = 1, unit: str = '') -> tuple[str, str]:
    if base is None or cand is None:
        return 'n/a', 'n/a'
    diff = float(cand) - float(base)
    sign = '+' if diff > 0 else ''
    if decimals == 0:
        delta_s = f'{sign}{int(round(diff)):,}'
    else:
        delta_s = f'{sign}{diff:,.{decimals}f}'
    if unit:
        delta_s = f'{delta_s} {unit}'
    if base == 0:
        pct_s = 'n/a' if diff != 0 else '0.0%'
    else:
        pct = (diff / abs(float(base))) * 100.0
        pct_sign = '+' if pct > 0 else ''
        pct_s = f'{pct_sign}{pct:.1f}%'
    return delta_s, pct_s


def _md_row(metric: str, b_str: str, c_str: str, delta: str, pct: str) -> str:
    return f'| {metric} | {b_str} | {c_str} | {delta} | {pct} |'


def window_mode(report: dict[str, Any]) -> str:
    """How the game was shown: 'visible' (also every report from before the option) or 'background'."""
    return (report.get('metadata') or {}).get('window_mode') or VISIBLE


def window_text(report: dict[str, Any]) -> str:
    """The window mode with what the background run did."""
    mode, done = window_mode(report), (report.get('metadata') or {}).get('background')
    runs = [d for d in (done if isinstance(done, list) else [done]) if d]
    if mode != BACKGROUND or not runs:
        return mode
    hidden = [d['hidden_share'] for d in runs if d.get('hidden_share') is not None]
    return (f"{mode}, {round(100 * sum(hidden) / len(hidden))} % hidden behind other windows" if hidden else mode) + (
        ', in front by a click' if any(d.get('chosen_by_the_person') for d in runs) else '')


def _host_load_badge(hl: dict[str, Any]) -> str:
    status = hl.get('status') or 'UNKNOWN'
    flags = hl.get('flags') or []
    if status == 'CLEAN':
        return 'CLEAN'
    if status == 'NOISY':
        return f"NOISY ({', '.join(flags)})" if flags else 'NOISY'
    return 'UNKNOWN'


def _integrity_ok(report: dict[str, Any]) -> bool:
    r = report.get('relay') or {}
    return (
        (r.get('desync_count') or 0) == 0
        and (r.get('clock_splits_count') or 0) == 0
        and (r.get('errors_log_bytes') or 0) == 0
        and (r.get('status_row_cuts') or 0) == 0
    )


def format_comparison_markdown(
    baseline: dict[str, Any],
    candidate: dict[str, Any],
    *,
    baseline_label: str | None = None,
    candidate_label: str | None = None,
    scenario: str | None = None,
) -> str:
    """Render a Baseline vs. Candidate Markdown comparison table with all figures labeled MEASURED."""
    b_meta = baseline.get('metadata') or {}
    c_meta = candidate.get('metadata') or {}
    b_lbl = baseline_label or b_meta.get('label') or 'Baseline'
    c_lbl = candidate_label or c_meta.get('label') or 'Candidate'
    scen = scenario or c_meta.get('scenario') or b_meta.get('scenario') or 'benchmark'

    b_hl = baseline.get('host_load') or {}
    c_hl = candidate.get('host_load') or {}
    b_rel = baseline.get('relay') or {}
    c_rel = candidate.get('relay') or {}

    lines: list[str] = [
        f'## Performance Benchmark Comparison — `{scen}` (MEASURED)',
        '',
        '> **All numerical figures in this report are MEASURED from recorded lockstep telemetry** '
        '(nothing is estimated or extrapolated).',
    ]

    # Loudly warn if either side had noisy host load or integrity faults.
    warnings: list[str] = []
    if window_mode(baseline) != window_mode(candidate):
        warnings.append(f'**The two sides were not shown the same way** (baseline {window_mode(baseline)}, candidate {window_mode(candidate)}): '
                        'NOT comparable. Run both the same way.')
    if b_hl.get('status') == 'NOISY':
        warnings.append(f'**Baseline (`{b_lbl}`) host load was NOISY:** {", ".join(b_hl.get("flags") or ())}. Do NOT treat as a clean baseline.')
    elif b_hl.get('status') == 'UNKNOWN':
        warnings.append(f'Baseline (`{b_lbl}`) host-load status is UNKNOWN (no host-load log present).')
    if c_hl.get('status') == 'NOISY':
        warnings.append(f'**Candidate (`{c_lbl}`) host load was NOISY:** {", ".join(c_hl.get("flags") or ())}. Do NOT treat as a clean measurement.')
    elif c_hl.get('status') == 'UNKNOWN':
        warnings.append(f'Candidate (`{c_lbl}`) host-load status is UNKNOWN (no host-load log present).')
    if not _integrity_ok(baseline):
        warnings.append(
            f'**Baseline (`{b_lbl}`) had session anomalies:** '
            f'desyncs={b_rel.get("desync_count", 0)}, clock_splits={b_rel.get("clock_splits_count", 0)}, '
            f'errors.log={b_rel.get("errors_log_bytes", 0)} B, status_row_cuts={b_rel.get("status_row_cuts", 0)}.'
        )
    if not _integrity_ok(candidate):
        warnings.append(
            f'**Candidate (`{c_lbl}`) had session anomalies:** '
            f'desyncs={c_rel.get("desync_count", 0)}, clock_splits={c_rel.get("clock_splits_count", 0)}, '
            f'errors.log={c_rel.get("errors_log_bytes", 0)} B, status_row_cuts={c_rel.get("status_row_cuts", 0)}.'
        )
    if warnings:
        lines.append('')
        lines.append('> [!WARNING]')
        for w in warnings:
            lines.append(f'> - {w}')

    lines += [
        '',
        '### Run Provenance (MEASURED)',
        '',
        f'- **Baseline (`{b_lbl}`):** save `{b_meta.get("save_name") or "n/a"}`, '
        f'clients={b_meta.get("clients_count") or "n/a"}, '
        f'window ticks `{baseline.get("window", {}).get("measured_first_tick")}..{baseline.get("window", {}).get("measured_last_tick")}` '
        f'(warmup={baseline.get("window", {}).get("warmup_ticks")}), '
        f'repeats={baseline.get("repeats", 1)}, window=`{window_text(baseline)}`, host_load=`{_host_load_badge(b_hl)}`',
        f'- **Candidate (`{c_lbl}`):** save `{c_meta.get("save_name") or "n/a"}`, '
        f'clients={c_meta.get("clients_count") or "n/a"}, '
        f'window ticks `{candidate.get("window", {}).get("measured_first_tick")}..{candidate.get("window", {}).get("measured_last_tick")}` '
        f'(warmup={candidate.get("window", {}).get("warmup_ticks")}), '
        f'repeats={candidate.get("repeats", 1)}, window=`{window_text(candidate)}`, host_load=`{_host_load_badge(c_hl)}`',
        '',
        '### Session, Relay & Integrity Metrics (MEASURED)',
        '',
        f'| Metric (MEASURED) | Baseline: {b_lbl} (MEASURED) | Candidate: {c_lbl} (MEASURED) | Delta | % Change |',
        '| --- | ---: | ---: | ---: | ---: |',
    ]

    b_load = (baseline.get('load_time') or {}).get('load_time_s')
    c_load = (candidate.get('load_time') or {}).get('load_time_s')
    d, p = _fmt_delta(b_load, c_load, 2, 's')
    lines.append(_md_row('Wall-clock load time (launch -> Tick 0)', _fmt_num(b_load, 2, 's'), _fmt_num(c_load, 2, 's'), d, p))

    b_tps, c_tps = b_rel.get('achieved_tps'), c_rel.get('achieved_tps')
    d, p = _fmt_delta(b_tps, c_tps, 2, 'Hz')
    lines.append(_md_row('Relay achieved step rate', _fmt_num(b_tps, 2, 'Hz'), _fmt_num(c_tps, 2, 'Hz'), d, p))

    b_tw, c_tw = b_rel.get('tick_weighted_target_hz'), c_rel.get('tick_weighted_target_hz')
    d, p = _fmt_delta(b_tw, c_tw, 2, 'Hz')
    lines.append(_md_row('Relay `tick_weighted_target_hz`', _fmt_num(b_tw, 2, 'Hz'), _fmt_num(c_tw, 2, 'Hz'), d, p))

    b_rt, c_rt = b_rel.get('rate_transition_count', 0), c_rel.get('rate_transition_count', 0)
    d, p = _fmt_delta(b_rt, c_rt, 0)
    lines.append(_md_row('Relay `RATE` transitions', _fmt_num(b_rt, 0), _fmt_num(c_rt, 0), d, p))

    b_h = (b_rel.get('hitches') or {}).get('in_window_count', 0)
    c_h = (c_rel.get('hitches') or {}).get('in_window_count', 0)
    d, p = _fmt_delta(b_h, c_h, 0)
    lines.append(_md_row('Relay hitches (in window)', _fmt_num(b_h, 0), _fmt_num(c_h, 0), d, p))

    b_hmax = (b_rel.get('hitches') or {}).get('max_gap_ms', 0)
    c_hmax = (c_rel.get('hitches') or {}).get('max_gap_ms', 0)
    d, p = _fmt_delta(b_hmax, c_hmax, 0, 'ms')
    lines.append(_md_row('Relay hitch max gap', _fmt_num(b_hmax, 0, 'ms'), _fmt_num(c_hmax, 0, 'ms'), d, p))

    b_err, c_err = b_rel.get('errors_log_bytes', 0), c_rel.get('errors_log_bytes', 0)
    d, p = _fmt_delta(b_err, c_err, 0, 'B')
    lines.append(_md_row('`errors.log` byte size', _fmt_num(b_err, 0, 'B'), _fmt_num(c_err, 0, 'B'), d, p))

    b_cuts, c_cuts = b_rel.get('status_row_cuts', 0), c_rel.get('status_row_cuts', 0)
    d, p = _fmt_delta(b_cuts, c_cuts, 0)
    lines.append(_md_row('`status_row_cuts` (all clients)', _fmt_num(b_cuts, 0), _fmt_num(c_cuts, 0), d, p))

    b_des, c_des = b_rel.get('desync_count', 0), c_rel.get('desync_count', 0)
    d, p = _fmt_delta(b_des, c_des, 0)
    lines.append(_md_row('Desync count', _fmt_num(b_des, 0), _fmt_num(c_des, 0), d, p))

    b_cs, c_cs = b_rel.get('clock_splits_count', 0), c_rel.get('clock_splits_count', 0)
    d, p = _fmt_delta(b_cs, c_cs, 0)
    lines.append(_md_row('`clock_splits` count', _fmt_num(b_cs, 0), _fmt_num(c_cs, 0), d, p))

    lines.append(_md_row('Host load sanity check', f'`{_host_load_badge(b_hl)}`', f'`{_host_load_badge(c_hl)}`', '-', '-'))

    # Per-client tables
    slots = sorted(
        set((baseline.get('clients') or {}).keys()) | set((candidate.get('clients') or {}).keys()),
        key=int,
    )
    for slot in slots:
        bc = (baseline.get('clients') or {}).get(slot) or {}
        cc = (candidate.get('clients') or {}).get(slot) or {}

        lines += [
            '',
            f'### Client {slot} — `FRAME_TIMING` (MEASURED, us)',
            '',
            f'| Field / Quantile (MEASURED) | Baseline: {b_lbl} (MEASURED) | Candidate: {c_lbl} (MEASURED) | Delta | % Change |',
            '| --- | ---: | ---: | ---: | ---: |',
        ]
        for field in FRAME_TIMING_FIELDS:
            bd = (bc.get('frame_timing') or {}).get(field) or {}
            cd = (cc.get('frame_timing') or {}).get(field) or {}
            for q_name in ('p50', 'p90', 'p95', 'max'):
                bv, cv = bd.get(q_name), cd.get(q_name)
                d, p = _fmt_delta(bv, cv, 0, 'us')
                lines.append(_md_row(f'`{field}` {q_name}', _fmt_num(bv, 0, 'us'), _fmt_num(cv, 0, 'us'), d, p))

        lines += [
            '',
            f'### Client {slot} — `RENDER_MIDSTEP` (MEASURED)',
            '',
            f'| Field / Quantile (MEASURED) | Baseline: {b_lbl} (MEASURED) | Candidate: {c_lbl} (MEASURED) | Delta | % Change |',
            '| --- | ---: | ---: | ---: | ---: |',
        ]
        for field, dec, unit in (('rate_hz', 2, 'Hz'), ('busy_us', 0, 'us')):
            bd = (bc.get('render_midstep') or {}).get(field) or {}
            cd = (cc.get('render_midstep') or {}).get(field) or {}
            for q_name in ('p50', 'p90', 'p95', 'max'):
                bv, cv = bd.get(q_name), cd.get(q_name)
                d, p = _fmt_delta(bv, cv, dec, unit)
                lines.append(_md_row(f'`{field}` {q_name}', _fmt_num(bv, dec, unit), _fmt_num(cv, dec, unit), d, p))

        lines += [
            '',
            f'### Client {slot} — `TRAVEL_DET` / `TRAVEL_DETERMINISM` (MEASURED, us)',
            '',
            f'| Field / Quantile (MEASURED) | Baseline: {b_lbl} (MEASURED) | Candidate: {c_lbl} (MEASURED) | Delta | % Change |',
            '| --- | ---: | ---: | ---: | ---: |',
        ]
        for field in TRAVEL_DET_FIELDS:
            bd = (bc.get('travel_det') or {}).get(field) or {}
            cd = (cc.get('travel_det') or {}).get(field) or {}
            for q_name in ('p50', 'p95'):
                bv, cv = bd.get(q_name), cd.get(q_name)
                d, p = _fmt_delta(bv, cv, 0, 'us')
                lines.append(_md_row(f'`{field}` {q_name}', _fmt_num(bv, 0, 'us'), _fmt_num(cv, 0, 'us'), d, p))

    # Relay RATE transition history summary
    b_trs = b_rel.get('rate_transitions') or []
    c_trs = c_rel.get('rate_transitions') or []
    if b_trs or c_trs:
        lines += ['', '### Relay `RATE` Transition History (MEASURED)', '']
        for heading, trs in ((f'Baseline ({b_lbl})', b_trs), (f'Candidate ({c_lbl})', c_trs)):
            if not trs:
                lines.append(f'- **{heading}:** 0 transitions (constant target rate)')
                continue
            compact = ', '.join(
                f"t={t['from_tick']}: {t.get('old_hz', '?')}->{t['new_hz']}Hz ({t.get('why') or '?'})"
                for t in trs[:12]
            )
            extra = f' ... (+{len(trs) - 12} more)' if len(trs) > 12 else ''
            lines.append(f'- **{heading} ({len(trs)}):** {compact}{extra}')

    return '\n'.join(lines) + '\n'


def format_multi_scenario_markdown(
    pairs: list[tuple[str, dict[str, Any], dict[str, Any]]],
    *,
    baseline_label: str | None = None,
    candidate_label: str | None = None,
) -> str:
    """Format one or more (scenario, baseline, candidate) pairs into a single Markdown document."""
    if len(pairs) == 1:
        scen, base, cand = pairs[0]
        return format_comparison_markdown(
            base, cand, baseline_label=baseline_label, candidate_label=candidate_label, scenario=scen
        )

    parts = [
        '# Multi-Scenario Lockstep Performance Comparison (MEASURED)',
        '',
        '> **All figures below are MEASURED from recorded lockstep telemetry.**',
        '',
        '| Scenario | Metric (MEASURED) | Baseline (MEASURED) | Candidate (MEASURED) | Delta | % Change | Host Load (Base / Cand) |',
        '| --- | --- | ---: | ---: | ---: | ---: | --- |',
    ]
    for scen, base, cand in pairs:
        b_hl = _host_load_badge(base.get('host_load') or {})
        c_hl = _host_load_badge(cand.get('host_load') or {})
        hl_cell = f'`{b_hl}` / `{c_hl}`'
        c1_b = ((base.get('clients') or {}).get('1') or {}).get('frame_timing', {}).get('sim_us', {}).get('p50')
        c1_c = ((cand.get('clients') or {}).get('1') or {}).get('frame_timing', {}).get('sim_us', {}).get('p50')
        d, p = _fmt_delta(c1_b, c1_c, 0, 'us')
        parts.append(f'| `{scen}` | c1 `sim_us` p50 | {_fmt_num(c1_b, 0, "us")} | {_fmt_num(c1_c, 0, "us")} | {d} | {p} | {hl_cell} |')

        tw_b = (base.get('relay') or {}).get('tick_weighted_target_hz')
        tw_c = (cand.get('relay') or {}).get('tick_weighted_target_hz')
        d, p = _fmt_delta(tw_b, tw_c, 2, 'Hz')
        parts.append(f'| `{scen}` | `tick_weighted_target_hz` | {_fmt_num(tw_b, 2, "Hz")} | {_fmt_num(tw_c, 2, "Hz")} | {d} | {p} | {hl_cell} |')

    for scen, base, cand in pairs:
        parts.append('')
        parts.append(format_comparison_markdown(
            base, cand, baseline_label=baseline_label, candidate_label=candidate_label, scenario=scen
        ).rstrip())
    return '\n'.join(parts) + '\n'


# ---------------------------------------------------------------------------------------------------------------------
# CLI handlers

# ---------------------------------------------------------------------------------------------------------------------
# A released version: an installed X4 Online, an unpacked installer, or this checkout


def kit_file(root: Path, *parts: str) -> Path | None:
    """A file of the release this repo folder belongs to (<release>/repo, python, native), or None in a checkout."""
    path = Path(root).parent.joinpath(*parts)
    return path if (Path(root).parent / 'release.json').is_file() and path.is_file() else None


def installed_repo(python: str | None = None) -> Path | None:
    """The repo folder of the X4 Online whose Python runs this, or None. This tool may lie in a folder of its own: the
    saves and the chosen X4 folder are the installed one's. Only read."""
    try:
        home = Path(python or sys.executable).resolve().parents[1]
    except IndexError:
        return None
    return home / 'repo' if (home / 'release.json').is_file() and (home / 'repo').is_dir() else None


def kit_environment(root: Path) -> dict[str, str]:
    """Another version reads the game data this one unpacked (it is X4's, the same for both)."""
    if Path(root) == ROOT or os.environ.get('X4LS_GAMEDATA'):
        return {}
    return {'X4LS_GAMEDATA': str(ROOT / '.local' / 'x4ls' / 'gamedata')}


def unpack_msi(msi: Path, folder: Path, run=subprocess.run) -> Path:
    """The installer's files into a folder of this tool's: nothing is installed or registered, the installed X4 Online
    stays as it is. Once per installer."""
    if not (folder / 'unpacked').is_file():
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        print(f'perf_bench: unpacking {Path(msi).name} (it is not installed)...', flush=True)
        done = run(['msiexec', '/a', str(Path(msi).resolve()), '/qn', f'TARGETDIR={folder}'])
        if done.returncode != 0:
            raise SystemExit(f'{Path(msi).name} could not be unpacked (msiexec {done.returncode})')
        (folder / 'unpacked').write_text(Path(msi).name + '\n', encoding='utf-8')
    found = next((p.parent for p in folder.rglob('release.json') if (p.parent / 'repo' / 'tools' / 'x4ls.py').is_file()), None)
    if found is None:
        raise SystemExit(f"{Path(msi).name} is no installer of Silver's Multiplayer Mod")
    return found


def version_of(source: Path, work_root: Path) -> dict[str, Any]:
    """What `versus` runs for one side: {label, root, python, dll} of an .msi, an install folder or a repo folder."""
    source = Path(source)
    if source.suffix.lower() == '.msi':
        if not source.is_file():
            raise SystemExit(f'no such file: {source}')
        source = unpack_msi(source, work_root / 'versions' / _slug(source.stem))
    root = next((r for r in (source / 'repo', source) if (r / 'tools' / 'x4ls.py').is_file()), None)
    if root is None:
        raise SystemExit(f"{source} is no installer of Silver's Multiplayer Mod (.msi), install folder or repository folder")
    dll = kit_file(root, 'native', 'x4lan_gate_64.dll')
    if dll is None:
        raise SystemExit(f'{source} has no native\\x4lan_gate_64.dll beside its repo folder')
    release = _read_json_optional(root.parent / 'release.json')
    return {'label': str(release.get('version') or release.get('release') or source.name), 'root': root,
            'python': str(kit_file(root, 'python', 'python.exe') or sys.executable), 'dll': dll}


def newest_save(runs: Path | None = None) -> Path:
    """The newest multiplayer save this X4 Online has (--save newest)."""
    from lockstep.launcher import game, savedgames
    repo = installed_repo() or ROOT
    found = savedgames.scan(runs or game.default_runs(repo, local=repo / '.local'))
    if not found:
        raise SystemExit('no saved multiplayer game here: host one from your save, save in it, or name the file (--save FILE)')
    return Path(found[0]['save'])


def background_lanes(game_dir: Path | None) -> Path | None:
    """The game views of games in the background (their mute stays with their path); None where no X4 is found."""
    from lockstep.launcher import background, game
    try:
        return background.lanes(game.lanes_root(game_dir or game.find_install()))
    except SystemExit:
        return None


def _slug(text: str) -> str:
    return re.sub(r'[^A-Za-z0-9._-]+', '-', text).strip('-') or 'bench'


def extra_frames_on(settings: list[str]) -> bool:
    """Extra frames are asked for in KEY=VALUE settings (the last word on them wins)."""
    words = [value.strip() for key, _, value in (item.partition('=') for item in settings) if key.strip() == EXTRA_FRAMES]
    return bool(words) and words[-1] not in OFF_WORDS


def background_limit(overlay_dir: Path) -> str | None:
    """A finished overlay with extra frames and no word on the background: what that does to the result."""
    try:
        text = (Path(overlay_dir) / 'ui' / 'config.lua.append').read_text(encoding='utf-8')
    except OSError:
        return None
    settings = [line.strip().removeprefix('X4LAN_CONFIG.') for line in text.splitlines()]
    if not extra_frames_on(settings) or any(item.startswith('native_gate_render_background_fps') for item in settings):
        return None
    return (f'perf_bench: NOTE: {overlay_dir} has extra frames on and no {BACKGROUND_SETS[0]}: '
            'it draws at most 60 pictures a second in the background')


def chosen_game() -> Path | None:
    """The X4 folder the person chose in X4 Online: an unpacked version does not know it, so it is told."""
    from lockstep.launcher import game
    return game.chosen_folder(local=(installed_repo() or ROOT) / '.local')


def _complete(args: argparse.Namespace) -> None:
    """What run and versus fill in by themselves."""
    args.game = args.game or chosen_game()
    if args.first_profile is None:
        args.first_profile = int(os.environ.get('X4LS_FIRST_PROFILE') or OWN_PROFILE)
    safe_profile(args.first_profile, args.clients)
    if args.save is not None and str(args.save) == 'newest':
        args.save = newest_save()
        print(f'perf_bench: the newest save is {args.save.name}', flush=True)
    if args.background:
        if extra_frames_on(args.set):
            args.set = [*BACKGROUND_SETS, *args.set]
        args.lanes = args.lanes or background_lanes(args.game)


def cmd_versus(args: argparse.Namespace) -> int:
    """Two versions on one save, their games in turn (A B, B A, A B, ...): what changes on the PC meanwhile (heat, your
    own work) meets both alike. Every version's own code and files make and play its games."""
    if args.repeats < 1:
        raise SystemExit('--repeats must be 1 or more')
    work_root = ROOT / '.local' / 'perf-bench'
    sides = {'a': version_of(args.a, work_root), 'b': version_of(args.b, work_root)}
    if sides['a']['label'] == sides['b']['label']:
        for name, side in sides.items():
            side['label'] = f"{side['label']} ({name})"
    _complete(args)
    if args.save is None:
        raise SystemExit('--save FILE or --save newest')
    mode = detect_save_mode(save_path=args.save, session_json=args.session)
    sets = build_benchmark_sets(extra_sets=args.set)
    out_dir = Path(args.out) if args.out else work_root / 'results' / f"{time.strftime('%Y%m%d-%H%M%S')}-versus"
    for name, side in sides.items():
        side['prepare'], side['overlay'], snapshot = build_prepare_command(
            mode, work_root / 'overlays' / f'{out_dir.name}-{name}', side['dll'], args.minutes, sets, save_path=args.save,
            session_json=args.session, recipe_overlay=args.recipe, players=args.clients, game_dir=args.game, python_exe=side['python'], root=side['root'])
        side['play'] = build_play_command(
            side['overlay'], snapshot, clients=args.clients, solo=args.solo, size=args.size, display=args.display, lanes=args.lanes,
            game_dir=args.game, net_delay_ms=args.net_delay, timeout_s=int(args.minutes * 60 * 3 + 900),
            python_exe=side['python'], root=side['root'], background=args.background)
    order = [name for i in range(args.repeats) for name in (('a', 'b') if i % 2 == 0 else ('b', 'a'))]
    if args.dry_run:
        for name, side in sides.items():
            print(f"PREPARE {name} ({side['label']}):", ' '.join(side['prepare']))
            print(f"PLAY {name} ({side['label']}):   ", ' '.join(side['play']))
        print('ORDER:', ' '.join(order))
        return 0
    for name, side in sides.items():
        print(f"perf_bench: preparing {side['label']}...", flush=True)
        (work_root / 'overlays').mkdir(parents=True, exist_ok=True)
        done = subprocess.run(side['prepare'], cwd=side['root'], env={**os.environ, **kit_environment(side['root'])})
        if done.returncode != 0:
            raise SystemExit(f"{side['label']} could not prepare this save (exit code {done.returncode})")
        if args.background and (note := background_limit(side['overlay'])):
            print(note, flush=True)
    reports: dict[str, list[dict[str, Any]]] = {'a': [], 'b': []}
    for i, name in enumerate(order, 1):
        side = sides[name]
        print(f"perf_bench: game {i} of {len(order)}: {side['label']}", flush=True)
        run_dir = execute_play_run(
            side['play'],
            {'label': side['label'], 'scenario': args.scenario, 'save_name': args.save.name,
             'save_sha256': file_sha256_prefix(args.save), 'gate_dll_sha256': file_sha256_prefix(side['dll']),
             'extra_sets': sets, 'net_delay_ms': args.net_delay, 'minutes': args.minutes, 'warmup_ticks': args.warmup_ticks},
            first_profile=args.first_profile, background=args.background, root=side['root'])
        reports[name].append(aggregate_run(run_dir, warmup_ticks=args.warmup_ticks, label=side['label'], scenario=args.scenario))
    out_dir.mkdir(parents=True, exist_ok=True)
    whole = {name: aggregate_repeats(rows, label=sides[name]['label'], scenario=args.scenario) for name, rows in reports.items()}
    for name, report in whole.items():
        (out_dir / f'{name}.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    text = format_turns(whole['a'], whole['b'], reports, order) + '\n' + format_comparison_markdown(whole['a'], whole['b'], scenario=args.scenario)
    (out_dir / 'comparison.md').write_text(text, encoding='utf-8')
    print(format_turns(whole['a'], whole['b'], reports, order))
    print(f'perf_bench: wrote {out_dir}', flush=True)
    return 0


def _turn_values(report: dict[str, Any]) -> dict[str, float | None]:
    """One game's three numbers: steps a second, the slowest client's step time (ms) and its pictures a second."""
    clients = (report.get('clients') or {}).values()

    def of(part: str, field: str, pick) -> float | None:
        values = [v for v in (((c.get(part) or {}).get(field) or {}).get('p50') for c in clients) if v is not None]
        return pick(values) if values else None
    step = of('frame_timing', 'sim_us', max)
    return {'steps a second': (report.get('relay') or {}).get('achieved_tps'),
            'ms a step': step / 1000.0 if step is not None else None,
            'pictures a second': of('render_midstep', 'rate_hz', min)}


def format_turns(a: dict[str, Any], b: dict[str, Any], reports: dict[str, list[dict[str, Any]]], order: list[str]) -> str:
    """Every game's numbers side by side, and whether the two versions differ by more than one version's games do."""
    labels = {'a': a['metadata']['label'], 'b': b['metadata']['label']}
    values = {name: [_turn_values(r) for r in rows] for name, rows in reports.items()}
    lines = [f"## {labels['a']} against {labels['b']} (MEASURED)", '',
             f"Games in turn: {', '.join(labels[name] for name in order)}. Window: a {window_text(a)}; b {window_text(b)}. "
             f"PC: a {_host_load_badge(a['host_load'])}; b {_host_load_badge(b['host_load'])}.", '',
             f"| | {labels['a']} | {labels['b']} | difference |", '| --- | --- | --- | --- |']
    for key in ('steps a second', 'ms a step', 'pictures a second'):
        got = {name: [v[key] for v in rows if v[key] is not None] for name, rows in values.items()}
        if not got['a'] or not got['b']:
            lines.append(f'| {key} | n/a | n/a | n/a |')
            continue
        middle = {name: statistics.median(rows) for name, rows in got.items()}
        apart = max(got['a']) < min(got['b']) or max(got['b']) < min(got['a'])
        text = f"{middle['b'] - middle['a']:+.2f}"
        if len(got['a']) < 2 or len(got['b']) < 2:
            text += ' (one game each: says little)'
        elif not apart:
            text += ' (no clear difference: the games of one version overlap the other\'s)'
        cells = [f"{middle[name]:.2f} ({', '.join(f'{v:.2f}' for v in got[name])})" for name in ('a', 'b')]
        lines.append(f'| {key} | {cells[0]} | {cells[1]} | {text} |')
    return '\n'.join(lines) + '\n'


def cmd_run(args: argparse.Namespace) -> int:
    _complete(args)
    if args.gate_dll is None and args.overlay is None:
        args.gate_dll = kit_file(ROOT, 'native', 'x4lan_gate_64.dll')   # an installed X4 Online: its own
    mode = detect_save_mode(
        save_path=args.save,
        session_json=args.session,
        overlay_dir=args.overlay,
        session_dir=args.session_dir,
    )
    sets = build_benchmark_sets(
        extra_sets=args.set,
        probe_profile=args.probe_profile,
        sample_ms=args.sample_ms,
        status_stride=args.status_stride,
        fixed_hz=args.fixed_hz,
        tick_dynamic=args.tick_dynamic,
    )

    stamp = time.strftime('%Y%m%d-%H%M%S')
    work_root = ROOT / '.local' / 'perf-bench'
    run_slug = f'{stamp}-{_slug(args.scenario)}-{_slug(args.label)}'

    if mode == 'overlay':
        if args.snapshot is None:
            raise SystemExit('--overlay requires --snapshot')
        prepare_cmd = None
        overlay_dir = Path(args.overlay)
        snapshot_path = Path(args.snapshot)
    else:
        if args.gate_dll is None:
            raise SystemExit(f'mode {mode!r} requires --gate-dll')
        prep_out = work_root / 'overlays' / run_slug
        prepare_cmd, overlay_dir, snapshot_path = build_prepare_command(
            mode,
            prep_out,
            args.gate_dll,
            args.minutes,
            sets,
            save_path=args.save,
            session_json=args.session,
            recipe_overlay=args.recipe,
            session_dir=args.session_dir,
            players=args.clients,
            play_mode=args.mode,
            save_every=args.save_every,
            ships=args.ships,
            keep_flight=args.keep_flight,
            game_dir=args.game,
        )

    play_cmd = build_play_command(
        overlay_dir,
        snapshot_path,
        clients=args.clients,
        ticks=args.ticks,
        size=args.size,
        display=args.display,
        lanes=args.lanes,
        game_dir=args.game,
        net_delay_ms=args.net_delay,
        timeout_s=args.timeout or int(args.minutes * 60 * 3 + 900),
        solo=args.solo,
        background=args.background,
    )

    if args.dry_run:
        if prepare_cmd:
            print('PREPARE:', ' '.join(prepare_cmd))
        print('PLAY:   ', ' '.join(play_cmd))
        return 0

    if prepare_cmd:
        prep_out.parent.mkdir(parents=True, exist_ok=True)
        if prep_out.exists():
            shutil.rmtree(prep_out)
        print('perf_bench: preparing overlay...', flush=True)
        res = subprocess.run(prepare_cmd, cwd=ROOT)
        if res.returncode != 0:
            raise SystemExit(f'overlay preparation failed with exit code {res.returncode}')
    if args.background and (note := background_limit(overlay_dir)):
        print(note, flush=True)

    save_src = args.save or args.snapshot or (Path(args.session_dir) / 'session-save.xml.gz' if args.session_dir else None)
    meta_seed = {
        'label': args.label,
        'scenario': args.scenario,
        'save_name': Path(save_src).name if save_src else None,
        'save_sha256': file_sha256_prefix(Path(save_src)) if save_src and Path(save_src).is_file() else None,
        'gate_dll_sha256': file_sha256_prefix(Path(args.gate_dll)) if args.gate_dll and Path(args.gate_dll).is_file() else None,
        'extra_sets': sets,
        'net_delay_ms': args.net_delay,
        'minutes': args.minutes,
        'warmup_ticks': args.warmup_ticks,
    }

    run_reports: list[dict[str, Any]] = []
    for idx in range(1, args.repeats + 1):
        print(f'perf_bench: [{args.scenario} / {args.label}] repeat {idx}/{args.repeats}', flush=True)
        run_dir = execute_play_run(
            play_cmd,
            meta_seed,
            first_profile=args.first_profile,
            host_poll_s=args.host_poll_s,
            preflight_sample_s=args.preflight_sample_s,
            strict_host_load=args.strict_host_load,
            background=args.background,
        )
        rep = aggregate_run(
            run_dir,
            warmup_ticks=args.warmup_ticks,
            end_tick=args.end_tick,
            label=args.label,
            scenario=args.scenario,
        )
        run_reports.append(rep)

    combined = aggregate_repeats(run_reports, label=args.label, scenario=args.scenario)
    out_path = Path(args.out) if args.out else (work_root / 'results' / f'{run_slug}.json')
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(combined, indent=2) + '\n', encoding='utf-8')
    print(f'perf_bench: wrote {out_path}', flush=True)
    _print_compact_summary(combined)

    if args.fail_on_issues:
        if not _integrity_ok(combined) or combined['host_load']['status'] == 'NOISY':
            return 1
    return 0


def _print_compact_summary(report: dict[str, Any]) -> None:
    meta = report['metadata']
    rel = report['relay']
    hl = report['host_load']
    load_s = report['load_time'].get('load_time_s')
    print(
        f"MEASURED [{meta.get('scenario')} / {meta.get('label')}]: "
        f"load={_fmt_num(load_s, 2, 's')} | tps={_fmt_num(rel.get('achieved_tps'), 2, 'Hz')} | "
        f"target_hz={_fmt_num(rel.get('tick_weighted_target_hz'), 2, 'Hz')} | "
        f"rate_changes={rel.get('rate_transition_count', 0)} | hitches={rel['hitches'].get('in_window_count', 0)} | "
        f"errors_log={rel.get('errors_log_bytes', 0)}B | cuts={rel.get('status_row_cuts', 0)} | "
        f"desyncs={rel.get('desync_count', 0)} | clock_splits={rel.get('clock_splits_count', 0)} | "
        f"window={window_text(report)} | host_load={_host_load_badge(hl)}",
        flush=True,
    )


def cmd_aggregate(args: argparse.Namespace) -> int:
    run_reports = [
        aggregate_run(
            run_dir,
            warmup_ticks=args.warmup_ticks,
            end_tick=args.end_tick,
            label=args.label,
            scenario=args.scenario,
        )
        for run_dir in args.runs
    ]
    combined = aggregate_repeats(run_reports, label=args.label, scenario=args.scenario)
    text = json.dumps(combined, indent=2) + '\n'
    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(text, encoding='utf-8')
        print(f'perf_bench: wrote {out_path}', flush=True)
        _print_compact_summary(combined)
    else:
        sys.stdout.write(text)
    if args.fail_on_issues and (not _integrity_ok(combined) or combined['host_load']['status'] == 'NOISY'):
        return 1
    return 0


def _parse_pair_spec(spec: str) -> tuple[str, Path, Path]:
    if '=' not in spec:
        raise ValueError(f'--pair must be SCENARIO=BASELINE:CANDIDATE, got {spec!r}')
    scenario, _, paths_part = spec.partition('=')
    # Split on ':' while respecting Windows drive letters (e.g. C:\foo.json:D:\bar.json).
    match = re.match(r'^((?:[A-Za-z]:)?[^:]+):((?:[A-Za-z]:)?.+)$', paths_part)
    if not match or not scenario.strip():
        raise ValueError(f'--pair must be SCENARIO=BASELINE:CANDIDATE, got {spec!r}')
    return scenario.strip(), Path(match.group(1)), Path(match.group(2))


def cmd_compare(args: argparse.Namespace) -> int:
    pairs: list[tuple[str, dict[str, Any], dict[str, Any]]] = []
    if args.pair:
        for spec in args.pair:
            try:
                scen, b_path, c_path = _parse_pair_spec(spec)
            except ValueError as err:
                raise SystemExit(str(err)) from None
            pairs.append((
                scen,
                load_benchmark_report(b_path, warmup_ticks=args.warmup_ticks),
                load_benchmark_report(c_path, warmup_ticks=args.warmup_ticks),
            ))
    else:
        if not args.baseline or not args.candidate:
            raise SystemExit('compare requires either --baseline and --candidate, or at least one --pair')
        base = load_benchmark_report(args.baseline, warmup_ticks=args.warmup_ticks)
        cand = load_benchmark_report(args.candidate, warmup_ticks=args.warmup_ticks)
        scen = args.scenario or cand['metadata'].get('scenario') or base['metadata'].get('scenario') or 'benchmark'
        pairs.append((scen, base, cand))

    md = format_multi_scenario_markdown(
        pairs,
        baseline_label=args.baseline_label,
        candidate_label=args.candidate_label,
    )
    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(md, encoding='utf-8')
        print(f'perf_bench: wrote {out_path}', flush=True)
    else:
        sys.stdout.write(md)
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog='perf_bench.py',
        description=__doc__.split('\n\n')[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    sub = p.add_subparsers(dest='command', required=True)

    r = sub.add_parser('run', help='run repeatable 2-client lockstep benchmarks against a user-supplied save')
    r.add_argument('--scenario', required=True, help='scenario label (e.g. heavy-battle, busy-station)')
    r.add_argument('--label', required=True, help='build/run label (e.g. baseline, candidate)')
    r.add_argument('--save', type=Path, help="user-supplied .xml.gz save (never committed), or 'newest': the newest multiplayer save here")
    r.add_argument('--session', type=Path, help='session.json for a save without a sidecar')
    r.add_argument('--recipe', type=Path, help='first session play overlay directory for a save without a sidecar')
    r.add_argument('--session-dir', type=Path, help='folder with session-save.xml.gz and session.json')
    r.add_argument('--overlay', type=Path, help='pre-built play overlay directory (skips overlay build)')
    r.add_argument('--snapshot', type=Path, help='snapshot .xml.gz to pair with --overlay')
    r.add_argument('--gate-dll', type=Path, help="x4lan_gate_64.dll to benchmark (default: the installed mod's own)")
    r.add_argument('--clients', type=int, default=DEFAULT_CLIENTS, help='number of lockstep clients (default 2)')
    r.add_argument('--mode', choices=('coop', 'factions'), default='coop', help='play mode for raw saves')
    r.add_argument('--ships', help='comma-separated saved ship IDs for raw saves (slot 1 first)')
    r.add_argument('--keep-flight', action='store_true', help='keep ships flying as saved when continuing')
    r.add_argument('--minutes', type=float, default=DEFAULT_MINUTES, help='benchmark length in game minutes (default 3.0)')
    r.add_argument('--ticks', type=int, help='explicit relay tick limit override')
    r.add_argument('--warmup-ticks', type=int, default=DEFAULT_WARMUP_TICKS, help='initial ticks skipped in percentiles (default 600)')
    r.add_argument('--end-tick', type=int, help='optional upper tick bound for aggregation')
    r.add_argument('--repeats', type=int, default=1, help='number of repeat runs (default 1)')
    r.add_argument('--save-every', type=float, default=0.0, help='periodic save interval in minutes (default 0: off for clean timing)')
    r.add_argument('--probe-profile', action='store_true', help='also enable native_gate_probe_profile=true')
    r.add_argument('--sample-ms', type=int, help='also enable native_gate_sample_profile=MS')
    r.add_argument('--status-stride', type=int, help='override native_gate_status_stride=N')
    r.add_argument('--fixed-hz', type=int, help='disable dynamic tick rate and lock to fixed Hz')
    r.add_argument('--tick-dynamic', help='override native_gate_tick_dynamic=MIN:MAX')
    r.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=VALUE', help='extra gate settings')
    r.add_argument('--net-delay', type=float, default=None, metavar='MS', help='emulated relay round trip in ms (0 for none)')
    r.add_argument('--background', action='store_true',
                   help='a game that runs while you work: behind your other windows, muted, below normal priority, never with '
                        'the keyboard or the mouse; the result says so')
    r.add_argument('--solo', type=int, metavar='K', help='one X4 only, for player K (the other players sit idle in their ships)')
    r.add_argument('--size', default=DEFAULT_WINDOW_SIZE, help='window size WIDTHxHEIGHT (default 960x540)')
    r.add_argument('--display', type=int, help='monitor index for windowed clients')
    r.add_argument('--lanes', type=Path, help='lanes root directory for isolated game views')
    r.add_argument('--game', type=Path, help='X4 installation directory')
    r.add_argument('--first-profile', type=int, metavar='N',
                   help=f'the X4 profile of client 1 (default {OWN_PROFILE}; {PLAYERS_PROFILES} or more: a play start empties it)')
    r.add_argument('--timeout', type=int, help='hard timeout in seconds per run')
    r.add_argument('--host-poll-s', type=float, default=DEFAULT_HOST_POLL_S, help='host-load poll interval in seconds')
    r.add_argument('--preflight-sample-s', type=float, default=DEFAULT_PREFLIGHT_SAMPLE_S, help='preflight CPU check window in seconds')
    r.add_argument('--strict-host-load', action='store_true', help='refuse to launch if preflight host load is NOISY')
    r.add_argument('--fail-on-issues', action='store_true', help='exit 1 on desyncs, clock_splits, errors.log > 0, cuts > 0, or NOISY host')
    r.add_argument('--dry-run', action='store_true', help='print prepare/play commands without launching X4')
    r.add_argument('--out', type=Path, help='output JSON path (default .local/perf-bench/results/<stamp>-<scenario>-<label>.json)')

    v = sub.add_parser('versus', help='two versions on one save, their games in turn, and what differs (docs/BENCHMARK.md)')
    v.add_argument('--a', type=Path, required=True, metavar='VERSION', help="an installer of Silver's Multiplayer Mod (.msi: unpacked, not installed) or folder")
    v.add_argument('--b', type=Path, required=True, metavar='VERSION', help='the other one')
    v.add_argument('--save', type=Path, required=True, help="a multiplayer save (.xml.gz) with its .json beside it, or 'newest'")
    v.add_argument('--session', type=Path, help='session.json for a save without a sidecar')
    v.add_argument('--recipe', type=Path, help='first session play overlay directory for a save without a sidecar')
    v.add_argument('--scenario', default='my-save', help='a word for the result')
    v.add_argument('--clients', type=int, default=DEFAULT_CLIENTS, help='number of lockstep clients (default 2)')
    v.add_argument('--minutes', type=float, default=DEFAULT_MINUTES, help='length of one game in game minutes (default 3.0)')
    v.add_argument('--repeats', type=int, default=3, help='games of each version (default 3)')
    v.add_argument('--warmup-ticks', type=int, default=DEFAULT_WARMUP_TICKS, help='first steps that do not count (default 600)')
    v.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=VALUE', help='extra gate settings, for both')
    v.add_argument('--net-delay', type=float, default=None, metavar='MS', help='emulated relay round trip in ms (0 for none)')
    v.add_argument('--size', default=DEFAULT_WINDOW_SIZE, help='window size WIDTHxHEIGHT (default 960x540)')
    v.add_argument('--display', type=int, help='monitor index for windowed clients')
    v.add_argument('--lanes', type=Path, help='lanes root directory for isolated game views')
    v.add_argument('--game', type=Path, help='X4 installation directory')
    v.add_argument('--first-profile', type=int, metavar='N',
                   help=f'the X4 profile of client 1 (default {OWN_PROFILE}; {PLAYERS_PROFILES} or more: a play start empties it)')
    v.add_argument('--dry-run', action='store_true', help='print the commands without launching X4')
    v.add_argument('--out', type=Path, help='folder for a.json, b.json and comparison.md (default .local/perf-bench/results/<time>-versus)')
    v.add_argument('--background', action='store_true',
                   help='a game that runs while you work: behind your other windows, muted, below normal priority, never with '
                        'the keyboard or the mouse; the result says so')
    v.add_argument('--solo', type=int, metavar='K', help='one X4 only, for player K (the other players sit idle in their ships)')

    a = sub.add_parser('aggregate', help='aggregate existing x4ls run folder(s) into structured benchmark JSON (offline)')
    a.add_argument('runs', nargs='+', type=Path, help='one or more x4ls run directories')
    a.add_argument('--scenario', help='scenario label (e.g. heavy-battle, busy-station)')
    a.add_argument('--label', help='build/run label (e.g. baseline, candidate)')
    a.add_argument('--warmup-ticks', type=int, default=DEFAULT_WARMUP_TICKS, help='initial ticks skipped in percentiles (default 600)')
    a.add_argument('--end-tick', type=int, help='optional upper tick bound')
    a.add_argument('--fail-on-issues', action='store_true', help='exit 1 on desyncs, clock_splits, errors.log > 0, cuts > 0, or NOISY host')
    a.add_argument('--out', type=Path, help='write JSON to file (default stdout)')

    c = sub.add_parser('compare', help='render Baseline vs. Candidate Markdown comparison table (all figures MEASURED)')
    c.add_argument('--baseline', type=Path, help='baseline JSON report or x4ls run directory')
    c.add_argument('--candidate', type=Path, help='candidate JSON report or x4ls run directory')
    c.add_argument('--pair', action='append', default=[], metavar='SCENARIO=BASE:CAND',
                   help='repeatable multi-scenario comparison pair (JSON report or run directory)')
    c.add_argument('--scenario', help='scenario heading override for single-pair compare')
    c.add_argument('--baseline-label', help='override baseline column label')
    c.add_argument('--candidate-label', help='override candidate column label')
    c.add_argument('--warmup-ticks', type=int, default=DEFAULT_WARMUP_TICKS, help='warmup ticks when passing raw run dirs')
    c.add_argument('--out', type=Path, help='write Markdown to file (default stdout)')

    return p


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command == 'run':
        return cmd_run(args)
    if args.command == 'versus':
        return cmd_versus(args)
    if args.command == 'aggregate':
        return cmd_aggregate(args)
    if args.command == 'compare':
        return cmd_compare(args)
    raise SystemExit(f'unknown command: {args.command}')


if __name__ == '__main__':
    sys.exit(main())
