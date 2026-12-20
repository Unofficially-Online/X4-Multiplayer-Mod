"""Automated desync hunter for the Wave-3/4/5/6 X4-Multiplayer 60Hz/120Hz stack.

Actively tries to trigger lockstep desyncs, overflow aborts, clock splits, and
P1-vs-P2 asymmetries (including Mouse+KB vs Gamepad/Controller/HOTAS setups)
across disposable profiles (`X4LS_FIRST_PROFILE=4`, lanes `C:\\x4ls-lanes-60hz-m0`),
automatically invokes `tools/dev/desync_explain.py` on any divergence, and writes
a structured JSON verdict report.

Usage:
    python tools/dev/desync_hunt.py --scenario all --dry-run
    python tools/dev/desync_hunt.py --scenario smoke-wave6
    python tools/dev/desync_hunt.py --scenario stress-combat-actions
    python tools/dev/desync_hunt.py --scenario stress-jitter-rate
    python tools/dev/desync_hunt.py --scenario stress-controller
    python tools/dev/desync_hunt.py --self-test
"""
from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
DEV = Path(__file__).resolve().parent
LOCAL = ROOT / '.local'
DEFAULT_LANES = r'C:\x4ls-lanes-60hz-m0'
DEFAULT_FIRST_PROFILE = 4
DEFAULT_PORT = 47780
DEFAULT_NET_DELAY_JITTER = 80
DEFAULT_REPORT_DIR = LOCAL / 'desync-hunt'

SCENARIO_NAMES = (
    'smoke-wave6',
    'stress-combat-actions',
    'stress-jitter-rate',
    'stress-controller',
)

# Full Wave-5/6 aggressive performance stack switches (verified against Rust source).
WAVE6_ENV: dict[str, str] = {
    'X4MP_OOS_STRIDE': '2',
    'X4MP_SPIKE_LOG': '25',
    'X4MP_SIM_BYPASS': '2',
    'X4MP_SEARCH_BYPASS': '2',
    'X4MP_SCRIPT_BYPASS': '2',
    'X4MP_PRES_HOOKS': '2',
    'X4MP_OWN_PATH': '2',
    'X4MP_OWN_UI': '2',
    'X4MP_PICTURE_WINDOW': '6',
    'X4MP_BANK_PAR': '1',
    'X4MP_RATE_120HZ': '1',
    'X4LS_RATE_60HZ': '1',
    'X4MP_LOAD_FAST': '1',
    'X4MP_BACKGROUND': '1',
}

# High-risk action_tests.py scenarios paired with all Wave-5/6 perf bypasses ON.
DEFAULT_COMBAT_ACTIONS: tuple[dict[str, Any], ...] = (
    {'name': 'getupkey', 'args': ['--clients', '2', '--near'], 'minutes': 6,
     'why': 'Spacesuit boarding (#15), standing/sitting seat sync'},
    {'name': 'empbomb', 'args': [], 'minutes': 6,
     'why': 'Spacesuit bomb launcher camera pick + secondary trigger'},
    {'name': 'aim_target', 'args': [], 'minutes': 7,
     'why': 'Combat fire/aim manual + assist + cone parity'},
    {'name': 'provoke', 'args': [], 'minutes': 8,
     'why': 'Combat relation boost, bail roll, suit repair laser'},
    {'name': 'orders', 'args': [], 'minutes': 8,
     'why': 'Fleet orders (fly/explore/patrol/dock) + OOS/path_parallel'},
    {'name': 'trade', 'args': [], 'minutes': 9,
     'why': 'Docking, trade UI replay, credits/cargo sync'},
    {'name': 'stationbuild', 'args': [], 'minutes': 8,
     'why': 'Station construction plan commits + build replay'},
    {'name': 'map_travel', 'args': [], 'minutes': 6,
     'why': 'Map open/close in travel drive + Pause refusal probe'},
    {'name': 'modes', 'args': [], 'minutes': 7,
     'why': 'Travel/scan/LRS/SETA/autopilot + P2 sensory audio/HUD parity'},
)

# Asymmetric Mouse+KB (Client 1) vs Xbox/PS Controller + HOTAS (Client 2) config.xml settings.
CONTROLLER_CLIENT_CONFIG = (
    '1:gamepadmode=false,improvedcontrollermode=false,togglemouselook=false,'
    'aimassist=false,forceshootatcursor=true;'
    '2:gamepadmode=true,improvedcontrollermode=true,togglemouselook=true,'
    'aimassist=true,forceshootatcursor=false'
)

# Asymmetric inputmap.xml templates imported by ownsettings.py via X4LS_TEST_OWN_PROFILE.
INPUTMAP_MOUSE_KB = """<?xml version="1.0" encoding="UTF-8"?>
<inputmap version="3">
  <config>
    <param name="stick_steering_adaptive" value="false"/>
    <param name="invert_steering_roll" value="false"/>
    <param name="invert_direct_mouse_steering_roll" value="false"/>
    <param name="bidirectionalthrottle" value="true"/>
    <param name="deadzone" value="0.05"/>
  </config>
</inputmap>
"""

INPUTMAP_CONTROLLER_HOTAS = """<?xml version="1.0" encoding="UTF-8"?>
<inputmap version="3">
  <config>
    <param name="stick_steering_adaptive" value="true"/>
    <param name="invert_steering_roll" value="true"/>
    <param name="invert_direct_mouse_steering_roll" value="true"/>
    <param name="bidirectionalthrottle" value="false"/>
    <param name="deadzone" value="0.18"/>
  </config>
</inputmap>
"""

# Regexes for automated divergence, stop, overflow, and bypass-verify detection.
RE_DESYNC_LINE = re.compile(
    r'(?:NATIVE_GATE\s+(?:DESYNC|MISMATCH|CLOCK_SPLIT)\b|'
    r'\b(?:DESYNC_RECORD|SYNCVIEW_OUT)\s+first=\d+|'
    r'\bWORLD_HASH\b.*\b(?:MISMATCH|DIFF)\b)',
    re.IGNORECASE,
)
RE_DESYNCS_LOG_REAL = re.compile(r'\b(?:DESYNC|MISMATCH|DIVERG|CLOCK_SPLIT)\b', re.IGNORECASE)
RE_STOP_LINE = re.compile(
    r'(?:NATIVE_GATE STOP|PILOT_STOP_WHY|stock_overflow|stock_delay_mismatch|'
    r'stock_foreign_handler|stock_missing|FOOT_FIGURE_REFUSED|TRATE_STOP)',
    re.IGNORECASE,
)
RE_BYPASS_DIFF = re.compile(r'\b(?:M2_BYPASS|M3_BYPASS|PRES_HOOKS)\b.*\bdiffs=([1-9]\d*)')
RE_SPIKE_LINE = re.compile(r'NATIVE_GATE SPIKE tick=(\d+) sim_us=(\d+)')
RE_WORLD_HASH = re.compile(r'WORLD_HASH tick=(\d+) .*?hash=([0-9a-fA-F]+)')
RE_DIGEST_PART = re.compile(r'DIGEST_PARTS tick=(\d+) (.*?) hash=([0-9a-fA-F]+)')
RE_LIKELY_CAUSE = re.compile(r'^likely cause:\s*(.+)$', re.MULTILINE)
RE_FIRST_DIFF_TICK = re.compile(r'first differing step:\s*(\d+)|first step with a differing ship:\s*(\d+)')


def _first_existing(candidates: list[Path]) -> Path | None:
    for path in candidates:
        if path and path.is_file():
            return path
    return None


def discover_gate_dll(explicit: Path | None = None) -> Path | None:
    """Locate the built x4lan_gate_64.dll without triggering any build."""
    if explicit is not None:
        return explicit
    return _first_existing([
        LOCAL / 'native-lockstep' / 'build' / 'x4lan_gate_64.dll',
        LOCAL / 'wave5-play-overlay' / 'native' / 'x4lan_gate_64.dll',
        LOCAL / 'combined-m1-m6-overlay' / 'native' / 'x4lan_gate_64.dll',
    ])


def discover_snapshot(kind: str, explicit: Path | None = None) -> Path | None:
    """Locate standard snapshots (`action`, `lc1`, `soak3`) across local & sibling checkouts."""
    if explicit is not None:
        return explicit
    mods_root = ROOT.parent
    if kind == 'action':
        return _first_existing([
            LOCAL / 'snap' / 'save_009.xml.gz',
            mods_root / 'X4-Multiplayer-patch2' / '.local' / 'snap' / 'save_009.xml.gz',
            mods_root / 'X4-Multiplayer-batch2' / '.local' / 'snap' / 'save_009.xml.gz',
            mods_root / 'X4-Multiplayer-gate1' / '.local' / 'snap' / 'save_009.xml.gz',
            mods_root / 'X4-Multiplayer-tele11' / '.local' / 'snap' / 'save_009.xml.gz',
            mods_root / 'RESHAPE' / 'private-evidence' / 'boarding-20261209-1628' / 'save_009.xml.gz',
        ])
    if kind == 'lc1':
        return _first_existing([
            LOCAL / 'snap' / 'lc1.xml.gz',
            LOCAL / 'snap' / 'save_lc1.xml.gz',
            LOCAL / 'bench' / 'lc1.xml.gz',
            mods_root / 'X4-Multiplayer-patch2' / '.local' / 'snap' / 'lc1.xml.gz',
        ])
    if kind == 'soak3':
        return _first_existing([
            LOCAL / 'snap' / 'soak3.xml.gz',
            LOCAL / 'snap' / 'save_soak3.xml.gz',
            LOCAL / 'bench' / 'soak3.xml.gz',
            mods_root / 'X4-Multiplayer-patch2' / '.local' / 'snap' / 'soak3.xml.gz',
        ])
    return None


def make_controller_profiles(work_dir: Path) -> tuple[Path, Path]:
    """Create disposable asymmetric own-profile directories for Client 1 (M+KB) and Client 2 (Controller)."""
    p1 = work_dir / 'own_profile_c1_mkb'
    p2 = work_dir / 'own_profile_c2_controller'
    p1.mkdir(parents=True, exist_ok=True)
    p2.mkdir(parents=True, exist_ok=True)
    (p1 / 'inputmap.xml').write_text(INPUTMAP_MOUSE_KB, encoding='utf-8')
    (p2 / 'inputmap.xml').write_text(INPUTMAP_CONTROLLER_HOTAS, encoding='utf-8')
    return p1, p2


def build_controller_stock_script_lua() -> str:
    """Build a Lua `native_gate_pilot_stock_script` exercising analog sticks, triggers, throttle & bursts.

    - Slot 1 (Mouse+KB): digital thrust (`state 0xd`), roll/yaw keys, stop (`0x7b`).
    - Slot 2 (Controller/HOTAS):
      * `STEERING_PRIMARY` (`0x15`) & `STEERING_SECONDARY` (`0x16`) through `pstk_axis_dispatch`
        (tests `stick_steering_adaptive` + `invert_steering_roll` capture normalization!).
      * `THROTTLE_AXIS` (`4`) across `-1.0..1.0` (tests one-way vs two-way throttle normalization!).
      * `PITCH` (`2`), `STRAFE_UD` (`5`), `STRAFE_LR` (`6`) multi-axis simultaneous burst
        (probes `PSTK_EVENTS_MAX = 31` `stock_overflow` boundary!).
      * Travel (`0x12f`), LRS (`0x131`), and Stop (`0x7b`) interleaved with deflected sticks.
    """
    slot1_events = [
        "{300,'state',0xd,1}",
        "{340,'range',1,0.25}",
        "{380,'range',1,0.0}",
        "{420,'state',0xd,0}",
        "{460,'action',0x7b,0}",
        "{600,'action',0x12f,0}",
        "{720,'action',0x12f,0}",
    ]
    slot2_events = [
        # Adaptive stick primary (0x15) + secondary (0x16) + pitch (2) + one-way throttle (4)
        "{300,'range',0x15,0.65}",
        "{300,'range',0x16,-0.45}",
        "{300,'range',2,0.35}",
        "{300,'range',4,-0.50}",
        "{300,'range',5,0.40}",
        "{300,'range',6,-0.40}",
        # Rapid 6-axis multi-sample burst in one tick (42 events > PSTK_EVENTS_MAX=31: proves coalescing fix!)
        "{320,'range',0x15,0.80}",
        "{320,'range',0x16,-0.60}",
        "{320,'range',2,-0.25}",
        "{320,'range',4,0.20}",
        "{320,'range',5,-0.30}",
        "{320,'range',6,0.30}",
        "{320,'range',0x15,0.75}",
        "{320,'range',0x16,-0.55}",
        "{320,'range',2,-0.20}",
        "{320,'range',4,0.30}",
        "{320,'range',5,-0.25}",
        "{320,'range',6,0.25}",
        "{320,'range',0x15,0.70}",
        "{320,'range',0x16,-0.50}",
        "{320,'range',2,-0.15}",
        "{320,'range',4,0.40}",
        "{320,'range',5,-0.20}",
        "{320,'range',6,0.20}",
        "{320,'range',0x15,0.65}",
        "{320,'range',0x16,-0.45}",
        "{320,'range',2,-0.10}",
        "{320,'range',4,0.45}",
        "{320,'range',5,-0.15}",
        "{320,'range',6,0.15}",
        "{320,'range',0x15,0.60}",
        "{320,'range',0x16,-0.40}",
        "{320,'range',2,-0.05}",
        "{320,'range',4,0.50}",
        "{320,'range',5,-0.10}",
        "{320,'range',6,0.10}",
        "{320,'range',0x15,0.55}",
        "{320,'range',0x16,-0.35}",
        "{320,'range',2,0.05}",
        "{320,'range',4,0.55}",
        "{320,'range',5,-0.05}",
        "{320,'range',6,0.05}",
        "{320,'range',0x15,0.50}",
        "{320,'range',0x16,-0.30}",
        "{320,'range',2,0.10}",
        "{320,'range',4,0.60}",
        "{320,'range',5,0.05}",
        "{320,'range',6,-0.05}",
        # Full throttle + strafe + travel toggle while sticks deflected
        "{360,'range',4,1.0}",
        "{360,'action',0x12f,0}",
        "{420,'range',0x15,-0.70}",
        "{420,'range',0x16,0.50}",
        "{420,'range',4,-1.0}",
        # Center sticks & stop ship
        "{460,'range',0x15,0.0}",
        "{460,'range',0x16,0.0}",
        "{460,'range',2,0.0}",
        "{460,'range',5,0.0}",
        "{460,'range',6,0.0}",
        "{460,'action',0x7b,0}",
        # Long-range scan + second stick sweep
        "{540,'action',0x131,0}",
        "{600,'range',0x15,0.55}",
        "{600,'range',4,0.75}",
        "{660,'range',0x15,0.0}",
        "{660,'range',4,-1.0}",
        "{700,'action',0x7b,0}",
    ]
    return '{[1]={' + ','.join(slot1_events) + '},[2]={' + ','.join(slot2_events) + '}}'


def build_controller_local_script_lua() -> str:
    """Build a Lua `native_gate_pilot_local_script` toggling map/menus on Client 2 mid-stick-deflection."""
    # {slot, tick, kind, id, value}: 0x71 = INPUT_ACTION_OPEN_MAP, 0x75 = pause (refused if not local)
    events = [
        "{2,350,'action',0x71,0}",  # Client 2 opens map while sticks deflected
        "{2,410,'action',0x71,0}",  # Client 2 closes map
        "{1,480,'action',0x71,0}",  # Client 1 opens map
        "{1,520,'action',0x71,0}",  # Client 1 closes map
    ]
    return '{' + ','.join(events) + '}'


def common_env(
    args: argparse.Namespace,
    extra: dict[str, str] | None = None,
) -> dict[str, str]:
    """Assemble isolated environment with Wave-6 flags and disposable profile index."""
    env = dict(os.environ)
    env.update(WAVE6_ENV)
    env['X4LS_FIRST_PROFILE'] = str(args.first_profile)
    if args.spike_log is not None:
        env['X4MP_SPIKE_LOG'] = str(args.spike_log)
    if extra:
        env.update(extra)
    return env


def build_action_cmd(
    scenario: str,
    snapshot: Path,
    gate_dll: Path,
    args: argparse.Namespace,
    extra_args: list[str] | None = None,
    sets: list[str] | None = None,
    minutes: int | None = None,
    port: int | None = None,
) -> list[str]:
    """Build an `action_tests.py run` command targeting disposable profiles and isolated lanes."""
    cmd = [
        sys.executable,
        str(DEV / 'action_tests.py'),
        'run',
        scenario,
        '--snapshot', str(snapshot),
        '--gate-dll', str(gate_dll),
        '--first-profile', str(args.first_profile),
        '--lanes', str(args.lanes),
        '--size', args.size,
    ]
    if minutes is not None:
        cmd += ['--minutes', str(minutes)]
    if port is not None:
        cmd += ['--port', str(port)]
    if args.game:
        cmd += ['--game', str(args.game)]
    if args.display is not None:
        cmd += ['--display', str(args.display)]
    if extra_args:
        cmd += list(extra_args)
    for item in sets or []:
        cmd += ['--set', item]
    return cmd


def build_smoke_overlay_and_play_cmds(
    label: str,
    snapshot: Path,
    gate_dll: Path,
    overlay_dir: Path,
    args: argparse.Namespace,
    sets: list[str],
    minutes: int,
    port: int,
    net_delay_ms: int | None = None,
) -> tuple[list[str], list[str]]:
    """Build (`build_play_overlay.py`, `x4ls.py play`) commands for raw snapshot soak/smoke runs."""
    overlay_cmd = [
        sys.executable,
        str(ROOT / 'tools' / 'build_play_overlay.py'),
        '--snapshot', str(snapshot),
        '--gate-dll', str(gate_dll),
        '--out', str(overlay_dir),
        '--players', '2',
        '--mode', 'coop',
        '--minutes', str(minutes),
    ]
    for item in sets:
        overlay_cmd += ['--set', item]
    play_cmd = [
        sys.executable,
        str(ROOT / 'tools' / 'x4ls.py'),
        'play',
        '--clients', '2',
        '--overlay', str(overlay_dir),
        '--snapshot', str(snapshot),
        '--lanes', str(args.lanes),
        '--size', args.size,
        '--port', str(port),
        '--never-focus',
    ]
    if net_delay_ms is not None:
        play_cmd += ['--net-delay', str(net_delay_ms)]
    if args.game:
        play_cmd += ['--game', str(args.game)]
    if args.display is not None:
        play_cmd += ['--display', str(args.display)]
    return overlay_cmd, play_cmd


def _profile_log_paths(first_profile: int, clients: int = 2) -> list[Path]:
    """Resolve disposable X4 profile log paths (`x4ls-c1.log`, `x4ls-c2.log`) using launcher.profile."""
    sys.path.insert(0, str(ROOT / 'src'))
    old = os.environ.get('X4LS_FIRST_PROFILE')
    try:
        os.environ['X4LS_FIRST_PROFILE'] = str(first_profile)
        from lockstep.launcher import profile
        return [
            profile.profile_dir(profile.PROFILES[i]) / f'x4ls-c{i + 1}.log'
            for i in range(clients)
        ]
    except Exception:
        return []
    finally:
        if old is None:
            os.environ.pop('X4LS_FIRST_PROFILE', None)
        else:
            os.environ['X4LS_FIRST_PROFILE'] = old


def scan_logs_for_desyncs(
    run_dir: Path | None,
    client_logs: list[Path],
) -> dict[str, Any]:
    """Inspect run artifacts and client logs for desyncs, stops, hash mismatches, and verify diffs."""
    findings: dict[str, Any] = {
        'desync_detected': False,
        'stops': [],
        'desync_lines': [],
        'bypass_diffs': [],
        'world_hash_mismatches': [],
        'digest_part_mismatches': [],
        'errors_log': [],
        'desyncs_log_lines': [],
        'spike_count': 0,
        'max_spike_us': 0,
    }
    if run_dir and run_dir.is_dir():
        dlog = run_dir / 'desyncs.log'
        if dlog.is_file():
            all_lines = [ln.strip() for ln in dlog.read_text(encoding='utf-8', errors='replace').splitlines() if ln.strip()]
            real_lines = [ln for ln in all_lines if RE_DESYNCS_LOG_REAL.search(ln)]
            if real_lines:
                findings['desyncs_log_lines'] = real_lines[:20]
                findings['desync_detected'] = True
        elog = run_dir / 'errors.log'
        if elog.is_file():
            lines = [ln.strip() for ln in elog.read_text(encoding='utf-8', errors='replace').splitlines() if ln.strip()]
            if lines:
                findings['errors_log'] = lines[:20]
        for ds_name in ('desync-status.json', 'desync_status.json'):
            dstatus = run_dir / ds_name
            if dstatus.is_file():
                try:
                    ds = json.loads(dstatus.read_text(encoding='utf-8', errors='replace'))
                    findings['desync_status'] = ds
                    if ds.get('desync') or (ds.get('mismatches') or 0) > 0 or (ds.get('clock_splits') or 0) > 0:
                        findings['desync_detected'] = True
                except ValueError:
                    pass
                break

    per_client_world: list[dict[int, str]] = []
    per_client_digest: list[dict[int, tuple[str, str]]] = []
    for idx, log_path in enumerate(client_logs, 1):
        wh_map: dict[int, str] = {}
        dp_map: dict[int, tuple[str, str]] = {}
        if log_path.is_file():
            with open(log_path, encoding='utf-8', errors='replace') as fh:
                for line in fh:
                    if RE_STOP_LINE.search(line):
                        if len(findings['stops']) < 30:
                            findings['stops'].append(f'c{idx}: {line.strip()[:260]}')
                    if RE_DESYNC_LINE.search(line):
                        if len(findings['desync_lines']) < 30:
                            findings['desync_lines'].append(f'c{idx}: {line.strip()[:260]}')
                    m_diff = RE_BYPASS_DIFF.search(line)
                    if m_diff:
                        findings['bypass_diffs'].append(f'c{idx}: {line.strip()[:260]}')
                    m_spike = RE_SPIKE_LINE.search(line)
                    if m_spike:
                        findings['spike_count'] += 1
                        findings['max_spike_us'] = max(findings['max_spike_us'], int(m_spike.group(2)))
                    m_wh = RE_WORLD_HASH.search(line)
                    if m_wh:
                        wh_map[int(m_wh.group(1))] = m_wh.group(2)
                    m_dp = RE_DIGEST_PART.search(line)
                    if m_dp:
                        dp_map[int(m_dp.group(1))] = (m_dp.group(2).strip(), m_dp.group(3))
        per_client_world.append(wh_map)
        per_client_digest.append(dp_map)

    if len(per_client_world) >= 2:
        shared_wh = sorted(set(per_client_world[0]) & set(per_client_world[1]))
        for tick in shared_wh:
            if per_client_world[0][tick] != per_client_world[1][tick]:
                findings['world_hash_mismatches'].append({
                    'tick': tick,
                    'c1': per_client_world[0][tick],
                    'c2': per_client_world[1][tick],
                })
                findings['desync_detected'] = True
                if len(findings['world_hash_mismatches']) >= 10:
                    break

    if len(per_client_digest) >= 2:
        shared_dp = sorted(set(per_client_digest[0]) & set(per_client_digest[1]))
        for tick in shared_dp:
            if per_client_digest[0][tick][1] != per_client_digest[1][tick][1]:
                findings['digest_part_mismatches'].append({
                    'tick': tick,
                    'c1_hash': per_client_digest[0][tick][1],
                    'c2_hash': per_client_digest[1][tick][1],
                    'c1_parts': per_client_digest[0][tick][0],
                    'c2_parts': per_client_digest[1][tick][0],
                })
                findings['desync_detected'] = True
                if len(findings['digest_part_mismatches']) >= 10:
                    break

    if findings['stops'] and findings.get('desync_status'):
        ds = findings['desync_status']
        if ds.get('done') and not ds.get('desync') and not ds.get('mismatches') and ds.get('failure') is None:
            # Filter normal tick-limit shutdown rows (`reason=1` / `reason=91` with `fail=-`).
            abnormal = [
                s for s in findings['stops']
                if not ('reason=1 ' in s or ('PILOT_STOP_WHY reason=91' in s and 'fail=-' in s))
            ]
            findings['stops'] = abnormal

    if findings['stops'] or findings['bypass_diffs'] or findings['desync_lines']:
        findings['desync_detected'] = True
    return findings


def invoke_desync_explain(
    pc1: Path,
    pc2: Path,
    x4_exe: Path | None = None,
    around: int = 40,
) -> dict[str, Any]:
    """Run `tools/dev/desync_explain.py` on two client logs/folders and parse the verdict."""
    cmd = [sys.executable, str(DEV / 'desync_explain.py'), str(pc1), str(pc2), '--around', str(around)]
    if x4_exe and x4_exe.is_file():
        cmd += ['--x4', str(x4_exe)]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=120)
    text = proc.stdout or ''
    cause_m = RE_LIKELY_CAUSE.search(text)
    tick_m = RE_FIRST_DIFF_TICK.search(text)
    first_tick = None
    if tick_m:
        first_tick = int(tick_m.group(1) or tick_m.group(2))
    return {
        'command': cmd,
        'returncode': proc.returncode,
        'first_diff_tick': first_tick,
        'likely_cause': cause_m.group(1).strip() if cause_m else None,
        'stdout': text[-8000:],
        'stderr': (proc.stderr or '')[-2000:],
    }


def _find_latest_run(before: set[Path]) -> Path | None:
    runs_dir = LOCAL / 'runs'
    if not runs_dir.is_dir():
        return None
    fresh = sorted(set(runs_dir.glob('2*')) - before)
    return fresh[-1] if fresh else None


def execute_action_job(
    job_id: str,
    description: str,
    cmd: list[str],
    env: dict[str, str],
    args: argparse.Namespace,
) -> dict[str, Any]:
    """Execute (or dry-run) one `action_tests.py` job and run `desync_explain.py` on any mismatch."""
    record: dict[str, Any] = {
        'id': job_id,
        'description': description,
        'command': cmd,
        'env_overrides': {k: v for k, v in env.items() if k.startswith(('X4MP_', 'X4LS_'))},
        'dry_run': args.dry_run,
    }
    if args.dry_run:
        record['status'] = 'DRY_RUN'
        return record

    before = set((LOCAL / 'runs').glob('2*')) if (LOCAL / 'runs').is_dir() else set()
    print(f'[desync_hunt] START {job_id}: {description}', flush=True)
    t0 = time.time()
    proc = subprocess.run(cmd, cwd=str(ROOT), env=env, capture_output=True, text=True)
    elapsed = round(time.time() - t0, 2)
    run_dir = _find_latest_run(before)
    client_logs = _profile_log_paths(args.first_profile, 2)
    findings = scan_logs_for_desyncs(run_dir, client_logs)
    explain = None
    if (proc.returncode != 0 or findings['desync_detected']) and len(client_logs) >= 2:
        if client_logs[0].is_file() and client_logs[1].is_file():
            explain = invoke_desync_explain(client_logs[0], client_logs[1], x4_exe=args.x4_exe)

    status = 'PASS'
    if findings['desync_detected']:
        status = 'DESYNC'
    elif proc.returncode != 0:
        status = 'FAIL'
    print(f'[desync_hunt] DONE  {job_id}: status={status} rc={proc.returncode} elapsed={elapsed}s run={run_dir}', flush=True)

    record.update({
        'status': status,
        'returncode': proc.returncode,
        'elapsed_s': elapsed,
        'run_dir': str(run_dir) if run_dir else None,
        'client_logs': [str(p) for p in client_logs],
        'findings': findings,
        'desync_explain': explain,
        'stdout_tail': (proc.stdout or '')[-4000:],
        'stderr_tail': (proc.stderr or '')[-2000:],
    })
    return record


def execute_soak_job(
    job_id: str,
    description: str,
    overlay_cmd: list[str],
    play_cmd: list[str],
    env: dict[str, str],
    duration_s: int,
    args: argparse.Namespace,
) -> dict[str, Any]:
    """Build overlay and run `x4ls.py play` for `duration_s`, then clean up and check for desyncs."""
    record: dict[str, Any] = {
        'id': job_id,
        'description': description,
        'overlay_command': overlay_cmd,
        'play_command': play_cmd,
        'duration_s': duration_s,
        'env_overrides': {k: v for k, v in env.items() if k.startswith(('X4MP_', 'X4LS_'))},
        'dry_run': args.dry_run,
    }
    if args.dry_run:
        record['status'] = 'DRY_RUN'
        return record

    print(f'[desync_hunt] START {job_id}: {description} (duration={duration_s}s)', flush=True)
    t0 = time.time()
    ov = subprocess.run(overlay_cmd, cwd=str(ROOT), env=env, capture_output=True, text=True)
    if ov.returncode != 0:
        print(f'[desync_hunt] ERROR {job_id}: build_play_overlay rc={ov.returncode}', flush=True)
        record.update({
            'status': 'ERROR',
            'stage': 'build_play_overlay',
            'returncode': ov.returncode,
            'stderr_tail': (ov.stdout + '\n' + ov.stderr)[-3000:],
        })
        return record

    before = set((LOCAL / 'runs').glob('2*')) if (LOCAL / 'runs').is_dir() else set()
    proc = subprocess.Popen(play_cmd, cwd=str(ROOT), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    run_dir: Path | None = None
    early_desync = False
    try:
        deadline = time.time() + duration_s + 180
        started_at: float | None = None
        while time.time() < deadline:
            time.sleep(3)
            if run_dir is None:
                run_dir = _find_latest_run(before)
            if proc.poll() is not None:
                break
            if run_dir:
                dlog = run_dir / 'desyncs.log'
                if dlog.is_file() and dlog.stat().st_size > 0:
                    dtext = dlog.read_text(encoding='utf-8', errors='replace')
                    if any(RE_DESYNCS_LOG_REAL.search(ln) for ln in dtext.splitlines()):
                        early_desync = True
                        break
                rlog = run_dir / 'relay.log'
                if started_at is None and rlog.is_file():
                    tail = rlog.read_text(encoding='utf-8', errors='replace')[-2000:]
                    if re.search(r'^NATIVE_GATE tick=\d{2,} ', tail, re.M):
                        started_at = time.time()
                if started_at is not None and (time.time() - started_at) >= duration_s:
                    break
    finally:
        subprocess.run(
            [sys.executable, str(ROOT / 'tools' / 'x4ls.py'), 'clean'],
            cwd=str(ROOT), env=env, capture_output=True, text=True,
        )
        try:
            out_text, _ = proc.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            out_text, _ = proc.communicate(timeout=10)

    elapsed = round(time.time() - t0, 2)
    client_logs = _profile_log_paths(args.first_profile, 2)
    findings = scan_logs_for_desyncs(run_dir, client_logs)
    if early_desync:
        findings['desync_detected'] = True
    explain = None
    if findings['desync_detected'] and len(client_logs) >= 2:
        if client_logs[0].is_file() and client_logs[1].is_file():
            explain = invoke_desync_explain(client_logs[0], client_logs[1], x4_exe=args.x4_exe)

    status = 'DESYNC' if findings['desync_detected'] else 'PASS'
    print(f'[desync_hunt] DONE  {job_id}: status={status} elapsed={elapsed}s run={run_dir}', flush=True)
    record.update({
        'status': status,
        'elapsed_s': elapsed,
        'run_dir': str(run_dir) if run_dir else None,
        'client_logs': [str(p) for p in client_logs],
        'findings': findings,
        'desync_explain': explain,
        'stdout_tail': (out_text or '')[-4000:],
    })
    return record


def plan_smoke_wave6(args: argparse.Namespace, work_dir: Path, gate_dll: Path) -> list[dict[str, Any]]:
    """Build jobs for `smoke-wave6`: Wave-6 full flags + 20..120 Hz dynamic flips on lc1 & soak3."""
    jobs: list[dict[str, Any]] = []
    targets = [
        ('lc1', discover_snapshot('lc1', args.lc1_snapshot)),
        ('soak3', discover_snapshot('soak3', args.soak3_snapshot)),
    ]
    # Fallback to action snapshot if neither lc1 nor soak3 is locally present so dry-run/smoke always works.
    if all(snap is None for _, snap in targets):
        fallback = discover_snapshot('action', args.snapshot)
        targets = [('lc1-fallback', fallback)]

    sets = [
        "native_gate_tick_dynamic='20:120'",
        'native_gate_digest_parts={1,90000}',
        'native_gate_world_pages_window={600,18000}',
        'native_gate_created_rows=true',
        'native_gate_runtime_ids_rows=true',
    ]
    env = common_env(args, {'X4MP_RATE_120HZ': '1', 'X4LS_RATE_60HZ': '1'})
    for idx, (tag, snap) in enumerate(targets):
        if snap is None:
            jobs.append({
                'id': f'smoke-wave6:{tag}',
                'status': 'SKIPPED',
                'reason': f'snapshot for {tag} not found (pass --{tag}-snapshot)',
            })
            continue
        ov_dir = work_dir / f'smoke-wave6-{tag}-overlay'
        ov_cmd, play_cmd = build_smoke_overlay_and_play_cmds(
            label=tag,
            snapshot=snap,
            gate_dll=gate_dll,
            overlay_dir=ov_dir,
            args=args,
            sets=sets,
            minutes=args.minutes or 5,
            port=args.port + idx,
        )
        jobs.append(execute_soak_job(
            job_id=f'smoke-wave6:{tag}',
            description=f'Wave-6 full flags (OOS_STRIDE=2, all =2 bypasses, 20..120 Hz) on {tag}',
            overlay_cmd=ov_cmd,
            play_cmd=play_cmd,
            env=env,
            duration_s=(args.minutes or 5) * 60,
            args=args,
        ))
    return jobs


def plan_stress_combat_actions(args: argparse.Namespace, gate_dll: Path) -> list[dict[str, Any]]:
    """Build jobs for `stress-combat-actions`: high-risk action_tests.py gauntlet + all Wave-5/6 flags ON."""
    snap = discover_snapshot('action', args.snapshot)
    if snap is None:
        return [{'id': 'stress-combat-actions', 'status': 'ERROR', 'reason': 'action snapshot save_009.xml.gz not found'}]

    wanted = [x.strip() for x in args.actions.split(',') if x.strip()] if args.actions else None
    env = common_env(args)
    sets = [
        "native_gate_tick_dynamic='20:120'",
        'native_gate_digest_parts={1,90000}',
        'native_gate_created_rows=true',
        'native_gate_runtime_ids_rows=true',
    ]
    jobs: list[dict[str, Any]] = []
    for idx, spec in enumerate(DEFAULT_COMBAT_ACTIONS):
        if wanted is not None and spec['name'] not in wanted:
            continue
        extra_sets = list(sets)
        if spec['name'] == 'map_travel':
            # Also probe Pause (0x75) refusal while map opens/closes in travel drive.
            extra_sets.append("native_gate_pilot_local_script={{1,900,'action',0x71,0},{2,920,'action',0x71,0}}")
        cmd = build_action_cmd(
            scenario=spec['name'],
            snapshot=snap,
            gate_dll=gate_dll,
            args=args,
            extra_args=spec['args'],
            sets=extra_sets,
            minutes=args.minutes or spec['minutes'],
            port=args.port + idx,
        )
        jobs.append(execute_action_job(
            job_id=f"stress-combat-actions:{spec['name']}",
            description=f"{spec['why']} (with full Wave-5/6 perf bypasses)",
            cmd=cmd,
            env=env,
            args=args,
        ))
    return jobs


def plan_stress_jitter_rate(args: argparse.Namespace, work_dir: Path, gate_dll: Path) -> list[dict[str, Any]]:
    """Build jobs for `stress-jitter-rate`: --net-delay 80 + 20..120 Hz swings stressing pilot_early & oos_stride."""
    snap = discover_snapshot('action', args.snapshot) or discover_snapshot('lc1', args.lc1_snapshot)
    if snap is None:
        return [{'id': 'stress-jitter-rate', 'status': 'ERROR', 'reason': 'no snapshot found for jitter test'}]

    net_delay = args.net_delay if args.net_delay is not None else DEFAULT_NET_DELAY_JITTER
    env = common_env(args, {
        'X4LS_NET_DELAY_MS': str(net_delay),
        'X4LS_RATE_60HZ': '1',
        'X4MP_RATE_120HZ': '1',
        'X4MP_OOS_STRIDE': '2',
    })
    sets = [
        "native_gate_tick_dynamic='20:120'",
        'native_gate_digest_parts={1,90000}',
        'native_gate_created_rows=true',
        'native_gate_runtime_ids_rows=true',
    ]
    jobs: list[dict[str, Any]] = []
    # Sub-job 1: Active flight/modes under 80 ms RTT + dynamic 20..120 Hz swings.
    cmd_modes = build_action_cmd(
        scenario='modes',
        snapshot=snap,
        gate_dll=gate_dll,
        args=args,
        sets=sets,
        minutes=args.minutes or 6,
        port=args.port,
    )
    jobs.append(execute_action_job(
        job_id='stress-jitter-rate:modes-80ms',
        description=f'Modes + travel/LRS/SETA under {net_delay} ms emulated RTT and 20..120 Hz rate swings',
        cmd=cmd_modes,
        env=env,
        args=args,
    ))
    # Sub-job 2: Raw soak with explicit --net-delay 80 + active stock steering/throttle traffic.
    ov_dir = work_dir / 'stress-jitter-rate-overlay'
    ov_cmd, play_cmd = build_smoke_overlay_and_play_cmds(
        label='jitter-80ms',
        snapshot=snap,
        gate_dll=gate_dll,
        overlay_dir=ov_dir,
        args=args,
        sets=sets + [f'native_gate_pilot_stock_script={build_controller_stock_script_lua()}'],
        minutes=args.minutes or 5,
        port=args.port + 1,
        net_delay_ms=net_delay,
    )
    jobs.append(execute_soak_job(
        job_id='stress-jitter-rate:soak-80ms-20-120hz',
        description=f'Soak with --net-delay {net_delay} ms + 20..120 Hz dynamic flips stressing pilot_early & oos_stride',
        overlay_cmd=ov_cmd,
        play_cmd=play_cmd,
        env=env,
        duration_s=(args.minutes or 5) * 60,
        args=args,
    ))
    return jobs


def plan_stress_controller(args: argparse.Namespace, work_dir: Path, gate_dll: Path) -> list[dict[str, Any]]:
    """Build jobs for `stress-controller`: asymmetric Mouse+KB (C1) vs Gamepad/Controller+HOTAS (C2).

    Exercises:
    - Asymmetric `config.xml`: `gamepadmode`, `improvedcontrollermode`, `togglemouselook`,
      `aimassist`, `forceshootatcursor` (`X4LS_CLIENT_CONFIG`).
    - Asymmetric `inputmap.xml`: `stick_steering_adaptive`, `invert_steering_roll`,
      `invert_direct_mouse_steering_roll`, `bidirectionalthrottle` (one-way vs two-way),
      and deadzones (`X4LS_TEST_OWN_PROFILE`).
    - `aim` (`AimSource`), `aim_target` (manual vs assist cone parity), and scripted analog
      controller sticks (`0x15`, `0x16`, `2`, `4`, `5`, `6`), bursts (`PSTK_EVENTS_MAX`),
      and menu toggles mid-deflection under full Wave-5/6 perf flags.
    """
    snap = discover_snapshot('action', args.snapshot)
    if snap is None:
        return [{'id': 'stress-controller', 'status': 'ERROR', 'reason': 'action snapshot save_009.xml.gz not found'}]

    p1_dir, p2_dir = make_controller_profiles(work_dir)
    ctrl_env = common_env(args, {
        'X4LS_CLIENT_CONFIG': CONTROLLER_CLIENT_CONFIG,
        'X4LS_TEST_OWN_PROFILE': f'1={p1_dir};2={p2_dir}',
    })
    base_sets = [
        "native_gate_tick_dynamic='20:120'",
        'native_gate_digest_parts={1,90000}',
        'native_gate_created_rows=true',
        'native_gate_runtime_ids_rows=true',
    ]
    jobs: list[dict[str, Any]] = []

    # 1. Fire source parity (mouse cursor vs pad/stick straight fire) with asymmetric gamepadmode/aimassist.
    # Note: `aim` scenario checks straight fire after stick press, which requires forceshootatcursor=false on both;
    # job #2 (`aim_target`) and job #3 (`analog-sticks-throttle-burst`) test forceshootatcursor=true vs false.
    aim_env = dict(ctrl_env)
    aim_env['X4LS_CLIENT_CONFIG'] = (
        '1:gamepadmode=false,improvedcontrollermode=false,togglemouselook=false,'
        'aimassist=false,forceshootatcursor=false;'
        '2:gamepadmode=true,improvedcontrollermode=true,togglemouselook=true,'
        'aimassist=true,forceshootatcursor=false'
    )
    cmd_aim = build_action_cmd(
        scenario='aim',
        snapshot=snap,
        gate_dll=gate_dll,
        args=args,
        sets=base_sets,
        minutes=args.minutes or 6,
        port=args.port,
    )
    jobs.append(execute_action_job(
        job_id='stress-controller:aim-source-asymmetric',
        description='Client 1 Mouse+KB vs Client 2 gamepadmode+improvedcontrollermode+aimassist fire source parity',
        cmd=cmd_aim,
        env=aim_env,
        args=args,
    ))

    # 2. Target aim assist + manual cone parity with asymmetric aimassist/forceshootatcursor.
    cmd_aim_target = build_action_cmd(
        scenario='aim_target',
        snapshot=snap,
        gate_dll=gate_dll,
        args=args,
        sets=base_sets,
        minutes=args.minutes or 7,
        port=args.port + 1,
    )
    jobs.append(execute_action_job(
        job_id='stress-controller:aim-target-asymmetric',
        description='Asymmetric aimassist/forceshootatcursor combat aim cone & hit parity',
        cmd=cmd_aim_target,
        env=ctrl_env,
        args=args,
    ))

    # 3. Analog stick (0x15/0x16), one-way throttle (4), 6-axis bursts, and menu toggle mid-deflection.
    ov_dir = work_dir / 'stress-controller-axes-overlay'
    axis_sets = base_sets + [
        f'native_gate_pilot_stock_script={build_controller_stock_script_lua()}',
        f'native_gate_pilot_local_script={build_controller_local_script_lua()}',
        'native_gate_flight_pose=30',
    ]
    ov_cmd, play_cmd = build_smoke_overlay_and_play_cmds(
        label='controller-axes',
        snapshot=snap,
        gate_dll=gate_dll,
        overlay_dir=ov_dir,
        args=args,
        sets=axis_sets,
        minutes=args.minutes or 5,
        port=args.port + 2,
    )
    jobs.append(execute_soak_job(
        job_id='stress-controller:analog-sticks-throttle-burst',
        description='Scripted gamepad/HOTAS axes (0x15/0x16/2/4/5/6), one-way throttle, 6-axis bursts, and map toggle',
        overlay_cmd=ov_cmd,
        play_cmd=play_cmd,
        env=ctrl_env,
        duration_s=(args.minutes or 5) * 60,
        args=args,
    ))
    return jobs


def summarize_verdict(jobs: list[dict[str, Any]], scenarios: list[str], args: argparse.Namespace) -> dict[str, Any]:
    """Assemble the final JSON verdict report across all executed/planned jobs."""
    counts: dict[str, int] = {}
    desyncs: list[dict[str, Any]] = []
    for job in jobs:
        st = job.get('status', 'UNKNOWN')
        counts[st] = counts.get(st, 0) + 1
        if st in ('DESYNC', 'FAIL', 'ERROR'):
            explain = job.get('desync_explain') or {}
            desyncs.append({
                'id': job.get('id'),
                'status': st,
                'first_diff_tick': explain.get('first_diff_tick'),
                'likely_cause': explain.get('likely_cause') or job.get('reason'),
                'stops': (job.get('findings') or {}).get('stops', [])[:5],
                'world_hash_mismatches': (job.get('findings') or {}).get('world_hash_mismatches', [])[:3],
                'digest_part_mismatches': (job.get('findings') or {}).get('digest_part_mismatches', [])[:3],
                'run_dir': job.get('run_dir'),
            })
    if args.dry_run:
        overall = 'DRY_RUN'
    elif counts.get('DESYNC', 0) > 0:
        overall = 'DESYNC_FOUND'
    elif counts.get('FAIL', 0) > 0 or counts.get('ERROR', 0) > 0:
        overall = 'FAIL'
    else:
        overall = 'CLEAN'
    return {
        'timestamp_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'verdict': overall,
        'scenarios': scenarios,
        'lanes': str(args.lanes),
        'first_profile': args.first_profile,
        'dry_run': args.dry_run,
        'counts': counts,
        'desyncs': desyncs,
        'jobs': jobs,
    }


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(
        description='Automated desync hunter for the Wave-3/4/5/6 X4-Multiplayer 60Hz/120Hz stack.',
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    p.add_argument(
        '--scenario',
        default='all',
        help='Scenario(s) to run: smoke-wave6, stress-combat-actions, stress-jitter-rate, '
             'stress-controller, comma-separated list, or all (default: all)',
    )
    p.add_argument('--lanes', default=DEFAULT_LANES, help=f'Isolated client lanes folder (default: {DEFAULT_LANES})')
    p.add_argument('--first-profile', type=int, default=DEFAULT_FIRST_PROFILE,
                   help=f'X4LS_FIRST_PROFILE disposable profile index (default: {DEFAULT_FIRST_PROFILE})')
    p.add_argument('--port', type=int, default=DEFAULT_PORT, help=f'Base relay port (default: {DEFAULT_PORT})')
    p.add_argument('--size', default='1280x720', help='Client window size (default: 1280x720)')
    p.add_argument('--game', help='Optional X4 installation path (--game)')
    p.add_argument('--display', type=int, help='Optional monitor index (--display)')
    p.add_argument('--gate-dll', type=Path, help='Path to x4lan_gate_64.dll (auto-detected if omitted)')
    p.add_argument('--snapshot', type=Path, help='Action-test two-player snapshot (save_009.xml.gz)')
    p.add_argument('--lc1-snapshot', type=Path, help='Snapshot path for smoke-wave6 lc1')
    p.add_argument('--soak3-snapshot', type=Path, help='Snapshot path for smoke-wave6 soak3')
    p.add_argument('--x4-exe', type=Path, help='Optional X4.exe path passed to desync_explain.py --x4')
    p.add_argument('--actions', help='Comma-separated subset of action_tests.py scenarios for stress-combat-actions')
    p.add_argument('--minutes', type=int, help='Override per-job duration in minutes')
    p.add_argument('--net-delay', type=int, help=f'Emulated RTT ms for stress-jitter-rate (default: {DEFAULT_NET_DELAY_JITTER})')
    p.add_argument('--spike-log', type=int, default=25, help='X4MP_SPIKE_LOG threshold ms (default: 25)')
    p.add_argument('--out', type=Path, help='Output JSON verdict report path')
    p.add_argument('--dry-run', action='store_true', help='Print execution plan and JSON report without launching X4')
    p.add_argument('--self-test', action='store_true', help='Run built-in unit self-tests (zero X4 launches)')
    return p.parse_args(argv)


class _SelfTest(unittest.TestCase):
    """Zero-launch unit tests covering log scanning, verdict triage, and scenario builders."""

    def test_scan_logs_detects_world_hash_and_digest_and_overflow(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            run_dir = root / 'run'
            run_dir.mkdir()
            (run_dir / 'desyncs.log').write_text(
                '22:48:10 NATIVE_GATE STALL slot=2 tick=0 waited_ms=1000\n'
                '22:48:20 NATIVE_GATE DESYNC tick=120 mismatch c1!=c2\n',
                encoding='utf-8',
            )
            c1 = root / 'c1.log'
            c2 = root / 'c2.log'
            c1.write_text(
                'WORLD_HASH tick=600 hash=aaaa1111\n'
                'DIGEST_PARTS tick=120 rid=1111 motion=2222 hash=dead0001\n'
                'NATIVE_GATE SPIKE tick=121 sim_us=31200 s1_ev=100\n',
                encoding='utf-8',
            )
            c2.write_text(
                'WORLD_HASH tick=600 hash=bbbb2222\n'
                'DIGEST_PARTS tick=120 rid=1111 motion=9999 hash=dead0002\n'
                'PILOT_STOP_WHY stock_overflow\n'
                'M3_BYPASS verify checked=10 diffs=1\n',
                encoding='utf-8',
            )
            res = scan_logs_for_desyncs(run_dir, [c1, c2])
            self.assertTrue(res['desync_detected'])
            self.assertEqual(len(res['world_hash_mismatches']), 1)
            self.assertEqual(res['world_hash_mismatches'][0]['tick'], 600)
            self.assertEqual(len(res['digest_part_mismatches']), 1)
            self.assertEqual(res['digest_part_mismatches'][0]['tick'], 120)
            self.assertTrue(any('stock_overflow' in s for s in res['stops']))
            self.assertEqual(len(res['bypass_diffs']), 1)
            self.assertEqual(res['spike_count'], 1)
            self.assertEqual(res['max_spike_us'], 31200)

    def test_scan_logs_clean_run(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            run_dir = root / 'run'
            run_dir.mkdir()
            c1 = root / 'c1.log'
            c2 = root / 'c2.log'
            line = 'WORLD_HASH tick=600 hash=abcd1234\nDIGEST_PARTS tick=120 rid=1111 hash=cafe0001\n'
            c1.write_text(line, encoding='utf-8')
            c2.write_text(line, encoding='utf-8')
            res = scan_logs_for_desyncs(run_dir, [c1, c2])
            self.assertFalse(res['desync_detected'])
            self.assertEqual(res['world_hash_mismatches'], [])
            self.assertEqual(res['digest_part_mismatches'], [])
            self.assertEqual(res['stops'], [])

    def test_controller_profiles_and_lua_scripts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            p1, p2 = make_controller_profiles(Path(tmp))
            t1 = (p1 / 'inputmap.xml').read_text(encoding='utf-8')
            t2 = (p2 / 'inputmap.xml').read_text(encoding='utf-8')
            self.assertIn('bidirectionalthrottle" value="true"', t1)
            self.assertIn('bidirectionalthrottle" value="false"', t2)
            self.assertIn('stick_steering_adaptive" value="true"', t2)
            stock_lua = build_controller_stock_script_lua()
            self.assertIn("0x15", stock_lua)
            self.assertIn("0x16", stock_lua)
            local_lua = build_controller_local_script_lua()
            self.assertIn("0x71", local_lua)

    def test_invoke_desync_explain_on_synthetic_logs(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            c1 = root / 'c1.log'
            c2 = root / 'c2.log'
            c1.write_text('DIGEST_PARTS tick=50 rid=aaaa motion=1111 hash=0001\n', encoding='utf-8')
            c2.write_text('DIGEST_PARTS tick=50 rid=aaaa motion=2222 hash=0002\n', encoding='utf-8')
            out = invoke_desync_explain(c1, c2)
            self.assertEqual(out['returncode'], 0)
            self.assertIn('50', out['stdout'])


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTest)
        res = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if res.wasSuccessful() else 1

    raw_scenarios = [s.strip() for s in args.scenario.split(',') if s.strip()]
    scenarios = list(SCENARIO_NAMES) if 'all' in raw_scenarios else raw_scenarios
    unknown = [s for s in scenarios if s not in SCENARIO_NAMES]
    if unknown:
        print(f'Unknown scenario(s): {", ".join(unknown)}. Valid: {", ".join(SCENARIO_NAMES)}, all', file=sys.stderr)
        return 2

    gate_dll = discover_gate_dll(args.gate_dll)
    if gate_dll is None:
        if args.dry_run:
            gate_dll = LOCAL / 'native-lockstep' / 'build' / 'x4lan_gate_64.dll'
        else:
            print('x4lan_gate_64.dll not found; pass --gate-dll PATH', file=sys.stderr)
            return 2

    stamp = datetime.datetime.now().strftime('%Y%m%d-%H%M%S')
    work_dir = DEFAULT_REPORT_DIR / f'work-{stamp}'
    work_dir.mkdir(parents=True, exist_ok=True)

    jobs: list[dict[str, Any]] = []
    for name in scenarios:
        if name == 'smoke-wave6':
            jobs.extend(plan_smoke_wave6(args, work_dir, gate_dll))
        elif name == 'stress-combat-actions':
            jobs.extend(plan_stress_combat_actions(args, gate_dll))
        elif name == 'stress-jitter-rate':
            jobs.extend(plan_stress_jitter_rate(args, work_dir, gate_dll))
        elif name == 'stress-controller':
            jobs.extend(plan_stress_controller(args, work_dir, gate_dll))

    report = summarize_verdict(jobs, scenarios, args)
    out_path = args.out or (DEFAULT_REPORT_DIR / f'{stamp}-verdict.json')
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')

    print(json.dumps({
        'verdict': report['verdict'],
        'counts': report['counts'],
        'desyncs': report['desyncs'],
        'report_path': str(out_path),
    }, indent=2))
    if report['verdict'] in ('CLEAN', 'DRY_RUN'):
        return 0
    return 1


if __name__ == '__main__':
    sys.exit(main())
