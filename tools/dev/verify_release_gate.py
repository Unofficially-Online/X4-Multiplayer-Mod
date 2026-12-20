"""Comprehensive Pre-Release Desync, Crash, Perf & Gameplay-Behavior Regression Suite for X4 Online.

Usage examples:
    python tools/dev/verify_release_gate.py --tier fast
    python tools/dev/verify_release_gate.py --tier fast --exhaustive-math --json-report .local/verify-gate/fast.json
    python tools/dev/verify_release_gate.py --tier live --gate-dll .local/native-lockstep/build/x4lan_gate_64.dll
    python tools/dev/verify_release_gate.py --tier live --scenario live_satt_split_merge_perf --dry-run
    python tools/dev/verify_release_gate.py --tier soak --soak-ticks 3600 --dist-dir dist/
    python tools/dev/verify_release_gate.py --analyze-run .local/runs/20261220-120000 --analyze-profile satt

Machine hygiene for ALL live X4 runs is enforced unconditionally:
  - Isolated onto Desktop 2 (`X4MP_VIRTUAL_DESKTOP=2`)
  - Disposable profiles `X4LS_FIRST_PROFILE=4` (`45855`, `45856`, `45857` — NEVER `45850–45854`)
  - Dedicated lanes folder (`.local/verify-gate/lanes`)
  - `--display 3 --never-focus --parallel-boot --close-when-over`
  - `X4MP_AUTO_REPORTS=0`
  - Child-PID-only lifecycle management (NEVER kills `X4.exe` by image name)
"""
from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass, field
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
from typing import Any, Callable, Sequence

DEV_DIR = Path(__file__).resolve().parent
ROOT = DEV_DIR.parents[1]
if str(DEV_DIR) not in sys.path:
    sys.path.insert(0, str(DEV_DIR))

import verify_release_checks as checks  # noqa: E402

# ---------------------------------------------------------------------------
# Machine hygiene constants & validation
# ---------------------------------------------------------------------------

# Mirrors src/lockstep/launcher/profile.py ALL_PROFILES order.
PROFILE_IDS: tuple[int, ...] = (
    45850, 45851, 45853, 45854,
    45855, 45856, 45857, 45858, 45859, 45860, 45861, 45862,
    45863, 45864, 45865, 45866, 45867, 45868, 45869, 45870,
)
PROTECTED_PROFILES: frozenset[int] = frozenset({45850, 45851, 45852, 45853, 45854})
DEFAULT_FIRST_PROFILE = 4  # -> 45855, 45856, 45857
DEFAULT_VIRTUAL_DESKTOP = 2
DEFAULT_DISPLAY = 3
DEFAULT_LANES = ROOT / '.local/verify-gate/lanes'
DEFAULT_GATE_DLL = ROOT / '.local/native-lockstep/build/x4lan_gate_64.dll'
DEFAULT_SNAPSHOT = ROOT / '.local/snap/save_009.xml.gz'
USER_PLAYING_LOCK = Path(os.environ.get('X4LS_LOCKS', 'C:/x4ls-locks')) / 'USER-PLAYING.txt'

# Pytest test patterns for Tier 1 (fast) covering every required subsystem
FAST_PYTEST_PATTERNS: tuple[str, ...] = (
    'test_launcher*.py',
    'test_master*.py',
    'test_netplay*.py',
    'test_linux*.py',
    'test_lockstep_gate_linux.py',
    'test_native_gate_tick_rate*.py',
    'test_split_attention_wire.py',
    'test_attn_split.py',
    'test_gate_check_split.py',
    'test_native_gate_lobby_*.py',
    'test_resync_fast_pack.py',
    'test_merkle_resync_wire.py',
    'test_native_gate_stand_in.py',
    'test_verify_release_gate.py',
)


@dataclass(frozen=True)
class LiveHygieneConfig:
    """Validated isolation & hygiene configuration for live X4 sessions."""

    virtual_desktop: int = DEFAULT_VIRTUAL_DESKTOP
    first_profile: int = DEFAULT_FIRST_PROFILE
    display: int = DEFAULT_DISPLAY
    lanes: Path = DEFAULT_LANES
    players: int = 2
    auto_reports: int = 0
    never_focus: bool = True
    parallel_boot: bool = True
    close_when_over: bool = True

    def profile_ids(self, players: int | None = None) -> list[int]:
        count = players if players is not None else self.players
        return [PROFILE_IDS[(self.first_profile + i) % len(PROFILE_IDS)] for i in range(count)]

    def validate(self, players: int | None = None) -> None:
        if self.virtual_desktop < 2:
            raise ValueError(
                f'virtual_desktop must be >= 2 to isolate live X4 off Desktop 1 (got {self.virtual_desktop})'
            )
        if self.first_profile < 4:
            raise ValueError(
                f'first_profile must be >= 4 (45855+) so user profiles 45850-45854 are never touched (got {self.first_profile})'
            )
        assigned = self.profile_ids(players)
        overlap = sorted(set(assigned) & PROTECTED_PROFILES)
        if overlap:
            raise ValueError(f'assigned profile IDs {assigned} touch protected user profiles {overlap}')
        if self.auto_reports != 0:
            raise ValueError('X4MP_AUTO_REPORTS must be 0 during automated verification runs')
        if not (self.never_focus and self.parallel_boot and self.close_when_over):
            raise ValueError('live runs require --never-focus, --parallel-boot, and --close-when-over')

    def env(self, extra: dict[str, str] | None = None) -> dict[str, str]:
        self.validate()
        merged = dict(os.environ)
        merged['X4MP_VIRTUAL_DESKTOP'] = str(self.virtual_desktop)
        merged['X4LS_FIRST_PROFILE'] = str(self.first_profile)
        merged['X4MP_AUTO_REPORTS'] = '0'
        merged['PYTEST_DISABLE_PLUGIN_AUTOLOAD'] = '1'
        if extra:
            merged.update({k: str(v) for k, v in extra.items()})
        return merged

    def play_flags(self, lane_subdir: str | None = None) -> list[str]:
        self.validate()
        lane_path = (self.lanes / lane_subdir) if lane_subdir else self.lanes
        return [
            '--display', str(self.display),
            '--never-focus',
            '--parallel-boot',
            '--close-when-over',
            '--lanes', str(lane_path),
        ]

    def to_dict(self) -> dict[str, Any]:
        return {
            'virtual_desktop': self.virtual_desktop,
            'first_profile': self.first_profile,
            'profile_ids_2p': self.profile_ids(2),
            'profile_ids_3p': self.profile_ids(3),
            'display': self.display,
            'lanes': str(self.lanes),
            'auto_reports': self.auto_reports,
            'play_flags': self.play_flags(),
        }


# ---------------------------------------------------------------------------
# Strict child-PID process tracker (NEVER kills by image name)
# ---------------------------------------------------------------------------


class ProcessTracker:
    """Tracks only subprocesses directly spawned by this runner and terminates only by PID."""

    def __init__(self) -> None:
        self._procs: dict[int, subprocess.Popen[Any]] = {}

    @property
    def tracked_pids(self) -> list[int]:
        return sorted(self._procs)

    def spawn(
        self,
        cmd: Sequence[str],
        *,
        cwd: Path | None = None,
        env: dict[str, str] | None = None,
        stdout: Any = subprocess.PIPE,
        stderr: Any = subprocess.STDOUT,
    ) -> subprocess.Popen[Any]:
        kwargs: dict[str, Any] = {
            'cwd': str(cwd) if cwd else str(ROOT),
            'env': env,
            'stdout': stdout,
            'stderr': stderr,
            'text': True,
            'encoding': 'utf-8',
            'errors': 'replace',
        }
        if os.name == 'nt':
            # CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS so background tests never disrupt Desktop 1
            kwargs['creationflags'] = 0x08000000 | 0x00004000
        proc = subprocess.Popen(list(cmd), **kwargs)
        self._procs[proc.pid] = proc
        return proc

    def terminate_pid(self, pid: int, grace_s: float = 3.0) -> None:
        """Terminate a single tracked child process tree by exact PID (never by image name)."""
        proc = self._procs.get(pid)
        if proc is None:
            return
        if proc.poll() is None:
            try:
                proc.terminate()
                proc.wait(timeout=grace_s)
            except subprocess.TimeoutExpired:
                if os.name == 'nt':
                    # PID-targeted tree kill ONLY (never by image name)
                    subprocess.run(
                        ['taskkill', '/PID', str(pid), '/T', '/F'],
                        capture_output=True,
                        timeout=15,
                    )
                else:
                    try:
                        os.kill(pid, signal.SIGKILL)
                    except OSError:
                        pass
                try:
                    proc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    pass
            except OSError:
                pass
        self._procs.pop(pid, None)

    def terminate_all(self) -> None:
        for pid in list(self._procs):
            self.terminate_pid(pid)

    def run(
        self,
        cmd: Sequence[str],
        *,
        cwd: Path | None = None,
        env: dict[str, str] | None = None,
        timeout_s: float | None = None,
    ) -> tuple[int, str]:
        """Run one tracked command, returning `(returncode, combined_output)`."""
        proc = self.spawn(cmd, cwd=cwd, env=env)
        try:
            out, _ = proc.communicate(timeout=timeout_s)
            self._procs.pop(proc.pid, None)
            return proc.returncode, out or ''
        except subprocess.TimeoutExpired:
            self.terminate_pid(proc.pid)
            return 124, f'TIMEOUT after {timeout_s}s: {" ".join(cmd)}'
        except KeyboardInterrupt:
            self.terminate_pid(proc.pid)
            raise


# ---------------------------------------------------------------------------
# Scenario specification & result structures
# ---------------------------------------------------------------------------


@dataclass
class CommandPlan:
    """Single subprocess invocation planned for a scenario."""

    label: str
    cmd: list[str]
    cwd: Path
    env_overrides: dict[str, str] = field(default_factory=dict)
    timeout_s: float = 900.0
    is_live_x4: bool = False

    def to_dict(self) -> dict[str, Any]:
        return {
            'label': self.label,
            'cmd': self.cmd,
            'cwd': str(self.cwd),
            'env_overrides': dict(self.env_overrides),
            'timeout_s': self.timeout_s,
            'is_live_x4': self.is_live_x4,
        }


@dataclass
class ScenarioSpec:
    """Declarative definition of a release-gate scenario."""

    name: str
    tier: str  # 'fast' | 'live' | 'soak'
    summary: str
    commands: list[CommandPlan] = field(default_factory=list)
    assertions: list[str] = field(default_factory=list)
    analyze_profile: str | None = None
    players: int = 2
    dropped_slots: tuple[int, ...] = ()
    optional: bool = False
    python_runner: Callable[['GateContext', 'ScenarioSpec'], 'ScenarioResult'] | None = None

    def to_plan_dict(self) -> dict[str, Any]:
        return {
            'name': self.name,
            'tier': self.tier,
            'summary': self.summary,
            'players': self.players,
            'dropped_slots': list(self.dropped_slots),
            'optional': self.optional,
            'commands': [c.to_dict() for c in self.commands],
            'assertions': list(self.assertions),
        }


@dataclass
class ScenarioResult:
    """Execution outcome for one scenario."""

    name: str
    tier: str
    status: str  # 'PASS' | 'FAIL' | 'SKIP' | 'DRY_RUN' | 'ERROR'
    duration_s: float
    summary: str
    checks: list[checks.CheckResult] = field(default_factory=list)
    commands_run: list[dict[str, Any]] = field(default_factory=list)
    run_dir: str | None = None
    output_tail: str = ''

    def to_dict(self) -> dict[str, Any]:
        return {
            'name': self.name,
            'tier': self.tier,
            'status': self.status,
            'duration_s': round(self.duration_s, 3),
            'summary': self.summary,
            'run_dir': self.run_dir,
            'checks': [c.to_dict() for c in self.checks],
            'commands_run': self.commands_run,
            'output_tail': self.output_tail,
        }


@dataclass
class GateContext:
    """Resolved runtime options for a gate invocation."""

    tier: str
    hygiene: LiveHygieneConfig
    dry_run: bool = False
    fail_fast: bool = False
    exhaustive_math: bool = False
    allow_skip: list[str] = field(default_factory=list)
    privacy_dir: Path | None = None
    gate_dll: Path = DEFAULT_GATE_DLL
    snapshot: Path = DEFAULT_SNAPSHOT
    session_dir: Path | None = None
    dist_dir: Path | None = None
    package: Path | None = None
    strict_60hz: bool = False
    soak_ticks: int = 3600
    tracker: ProcessTracker = field(default_factory=ProcessTracker)


# ---------------------------------------------------------------------------
# Discovery helpers
# ---------------------------------------------------------------------------


def discover_fast_pytest_files(tests_dir: Path | None = None) -> list[str]:
    """Resolve existing Tier-1 pytest files matching `FAST_PYTEST_PATTERNS`."""
    tdir = tests_dir or (ROOT / 'tests')
    found: set[Path] = set()
    if tdir.is_dir():
        for pattern in FAST_PYTEST_PATTERNS:
            for p in tdir.glob(pattern):
                if p.is_file():
                    found.add(p)
    return [str(p.relative_to(ROOT)).replace('\\', '/') if p.is_relative_to(ROOT) else str(p) for p in sorted(found)]


def discover_linux_package(dist_dir: Path | None, package: Path | None) -> Path | None:
    """Locate a `.tar.gz` or `.run` Linux Proton package if provided or inside `dist_dir`."""
    if package is not None:
        return package
    if dist_dir is None or not dist_dir.is_dir():
        return None
    for pat in ('*linux-proton*.tar.gz', '*linux-proton*.run'):
        matches = sorted(dist_dir.glob(pat))
        if matches:
            return matches[-1]
    return None


def find_newest_run_dir(search_roots: Sequence[Path], since_epoch: float) -> Path | None:
    """Return the newest run folder containing `summary.json` modified after `since_epoch`."""
    candidates: list[Path] = []
    for root in search_roots:
        if not root.is_dir():
            continue
        for summary in root.rglob('summary.json'):
            try:
                if summary.stat().st_mtime >= since_epoch - 1.0:
                    candidates.append(summary.parent)
            except OSError:
                continue
    if not candidates:
        return None
    return max(candidates, key=lambda d: (d / 'summary.json').stat().st_mtime)


# ---------------------------------------------------------------------------
# Custom Python-native scenario runners (Privacy Scan, A/B Census, etc.)
# ---------------------------------------------------------------------------


def _run_privacy_scan(ctx: GateContext, spec: ScenarioSpec) -> ScenarioResult:
    t0 = time.monotonic()
    target = ctx.privacy_dir or ROOT
    repo_tracked = ctx.privacy_dir is None
    res = checks.scan_privacy_leaks(target, repo_tracked=repo_tracked)
    failed = any(r.is_failure for r in res)
    return ScenarioResult(
        name=spec.name,
        tier=spec.tier,
        status='FAIL' if failed else 'PASS',
        duration_s=time.monotonic() - t0,
        summary=res[0].detail,
        checks=res,
    )


def _run_ab_census_scenario(ctx: GateContext, spec: ScenarioSpec) -> ScenarioResult:
    """Run paired A/B live sessions and assert bit-identical census records."""
    t0 = time.monotonic()
    if len(spec.commands) != 2:
        return ScenarioResult(
            name=spec.name,
            tier=spec.tier,
            status='ERROR',
            duration_s=0.0,
            summary='A/B scenario requires exactly 2 command plans (ON and OFF)',
        )
    if USER_PLAYING_LOCK.exists():
        return ScenarioResult(
            name=spec.name,
            tier=spec.tier,
            status='ERROR',
            duration_s=0.0,
            summary=f'refusing to launch live X4 while {USER_PLAYING_LOCK} exists',
        )
    run_dirs: list[Path] = []
    cmds_log: list[dict[str, Any]] = []
    for plan in spec.commands:
        started = time.time()
        env = ctx.hygiene.env(plan.env_overrides)
        rc, out = ctx.tracker.run(plan.cmd, cwd=plan.cwd, env=env, timeout_s=plan.timeout_s)
        cmds_log.append({'label': plan.label, 'returncode': rc, 'cmd': plan.cmd})
        if rc != 0:
            return ScenarioResult(
                name=spec.name,
                tier=spec.tier,
                status='FAIL',
                duration_s=time.monotonic() - t0,
                summary=f'{plan.label} failed with exit code {rc}',
                commands_run=cmds_log,
                output_tail=out[-1200:],
            )
        rdir = find_newest_run_dir([ROOT / '.local/runs', ctx.hygiene.lanes], started)
        if rdir is None:
            return ScenarioResult(
                name=spec.name,
                tier=spec.tier,
                status='ERROR',
                duration_s=time.monotonic() - t0,
                summary=f'{plan.label} produced no run directory with summary.json',
                commands_run=cmds_log,
                output_tail=out[-1200:],
            )
        run_dirs.append(rdir)

    ab_results = checks.check_census_ab_parity(run_dirs[0], run_dirs[1], label=spec.name)
    failed = any(r.is_failure for r in ab_results)
    return ScenarioResult(
        name=spec.name,
        tier=spec.tier,
        status='FAIL' if failed else 'PASS',
        duration_s=time.monotonic() - t0,
        summary=ab_results[0].detail,
        checks=ab_results,
        commands_run=cmds_log,
        run_dir=f'{run_dirs[0]} vs {run_dirs[1]}',
    )


# ---------------------------------------------------------------------------
# Scenario catalog builder
# ---------------------------------------------------------------------------


def build_scenarios(ctx: GateContext) -> list[ScenarioSpec]:
    """Build the ordered scenario catalog for all 3 tiers."""
    py = sys.executable
    rust_dir = ROOT / 'src/native/rust'
    pytest_files = discover_fast_pytest_files()
    play_flags = ctx.hygiene.play_flags

    # ---- TIER 1: FAST (headless, 1-3 min) ----
    fast: list[ScenarioSpec] = [
        ScenarioSpec(
            name='rust_workspace_tests',
            tier='fast',
            summary='Rust workspace unit tests (`cargo test --workspace`)',
            commands=[
                CommandPlan(
                    label='cargo_test_workspace',
                    cmd=['cargo', 'test', '--workspace'],
                    cwd=rust_dir,
                    timeout_s=600.0,
                )
            ],
            assertions=['cargo_exit_0'],
        ),
    ]

    if ctx.exhaustive_math:
        fast.append(ScenarioSpec(
            name='rust_exhaustive_math',
            tier='fast',
            summary='Exhaustive portable_math release verification (`X4MP_PM_EXHAUSTIVE=1`)',
            commands=[
                CommandPlan(
                    label='cargo_exhaustive_portable_math',
                    cmd=['cargo', 'test', '--release', '-p', 'engine', 'portable_math'],
                    cwd=rust_dir,
                    env_overrides={'X4MP_PM_EXHAUSTIVE': '1'},
                    timeout_s=900.0,
                )
            ],
            assertions=['cargo_exhaustive_exit_0'],
            optional=True,
        ))

    fast.append(ScenarioSpec(
        name='python_pytest_suite',
        tier='fast',
        summary='Python regression suite (launcher, master, linux-proton, tick-rate, split-attention, zero-restart, lobby-first, resync, verify-gate)',
        commands=[
            CommandPlan(
                label='pytest_core',
                cmd=[py, '-m', 'pytest', '-q', *(pytest_files or ['tests/test_verify_release_gate.py'])],
                cwd=ROOT,
                env_overrides={'PYTEST_DISABLE_PLUGIN_AUTOLOAD': '1'},
                timeout_s=600.0,
            )
        ],
        assertions=['pytest_exit_0'],
    ))

    static_cmds = [
        CommandPlan(
            label='check_gate_options',
            cmd=[py, str(DEV_DIR / 'check_gate_options.py'), str(ROOT / 'src/lockstep/profiles/soak.lua')],
            cwd=ROOT,
            timeout_s=120.0,
        ),
        CommandPlan(
            label='probe_globals_check',
            cmd=[py, str(DEV_DIR / 'probe_globals_check.py')],
            cwd=ROOT,
            timeout_s=120.0,
        ),
        CommandPlan(
            label='dev_check_py',
            cmd=[py, str(DEV_DIR / 'check.py'), *[arg for txt in ctx.allow_skip for arg in ('--allow-skip', txt)]],
            cwd=ROOT,
            timeout_s=300.0,
        ),
    ]
    fast.append(ScenarioSpec(
        name='static_and_probe_checks',
        tier='fast',
        summary='Static gate option rules, LuaJIT probe globals audit, and dev check.py',
        commands=static_cmds,
        assertions=['check_gate_options_ok', 'probe_globals_ok', 'check_py_ok'],
    ))

    fast.append(ScenarioSpec(
        name='privacy_leak_scan',
        tier='fast',
        summary='Scan tracked files (or --privacy-dir) for private IPs, user home paths, and secrets',
        assertions=['zero_private_ips', 'zero_user_home_paths', 'zero_secrets'],
        python_runner=_run_privacy_scan,
    ))

    # ---- TIER 2: LIVE (2P/3P X4 on Desktop 2, 5-10 min) ----
    satt_env = {
        'X4MP_SPLIT_ATTENTION': '2',
        'X4MP_BUBBLE_REMERGE': '2',
        'X4MP_OWN_PATH': '2',
        'X4MP_PRES_HOOKS': '1' if ctx.strict_60hz else '0',
    }
    live: list[ScenarioSpec] = [
        ScenarioSpec(
            name='live_satt_split_merge_perf',
            tier='live',
            summary='Dynamic Sector Loading (satt_mode=2) Split + Merge + Puppet + 60Hz Perf Gate + Co-op Credit Parity',
            players=ctx.hygiene.players,
            commands=[
                CommandPlan(
                    label='action_tests_apart_satt2',
                    cmd=[
                        py, str(DEV_DIR / 'action_tests.py'), 'run', 'apart',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'satt-split-merge'),
                        '--set', "native_gate_nav_mesh='observe'",
                        '--set', 'native_gate_zone_pending=true',
                        '--set', 'native_gate_path_stamp=true',
                    ],
                    cwd=ROOT,
                    env_overrides=satt_env,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
            ],
            assertions=[
                'zero_desyncs', 'zero_errors', 'zero_crashes', 'zero_drops',
                'no_reason_164_ui_ref_mismatch',
                'satt_mode_2', 'brm_mode_2', 'ui_ref_split_apart',
                'nav_mesh_observe_zero_join_builds', 'world_hash_skipped', 'zone_pending_installed',
                'pres_hooks_prh_v_diffs_zero', 'own_path_fast_cheap_hits', 'path_stamp_within_budget',
                'coop_credit_parity', 'station_names_and_gravidar',
            ],
            analyze_profile='satt',
        ),
        ScenarioSpec(
            name='live_autopilot',
            tier='live',
            summary='Autopilot regression: Shift+A engages and moves ship toward target (apdock)',
            players=2,
            commands=[
                CommandPlan(
                    label='feature_matrix_apdock',
                    cmd=[
                        py, str(DEV_DIR / 'feature_matrix.py'), '_at', str(ROOT),
                        'run', 'apdock',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'autopilot'),
                    ],
                    cwd=ROOT,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
            ],
            assertions=['zero_desyncs', 'zero_crashes', 'gameplay_autopilot', 'coop_credit_parity'],
            analyze_profile='autopilot',
        ),
        ScenarioSpec(
            name='live_teleport_chair_crew',
            tier='live',
            summary="Teleport + Captain's Chair stand/sit (no phasing) + Crew Fire (no duplicate captain)",
            players=2,
            commands=[
                CommandPlan(
                    label='action_tests_teleport',
                    cmd=[
                        py, str(DEV_DIR / 'action_tests.py'), 'run', 'teleport',
                        '--first', '2',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'chair-teleport'),
                    ],
                    cwd=ROOT,
                    timeout_s=720.0,
                    is_live_x4=True,
                ),
                CommandPlan(
                    label='feature_matrix_dockseat',
                    cmd=[
                        py, str(DEV_DIR / 'feature_matrix.py'), '_at', str(ROOT),
                        'run', 'dockseat',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'chair-dockseat'),
                    ],
                    cwd=ROOT,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
                CommandPlan(
                    label='action_tests_crew',
                    cmd=[
                        py, str(DEV_DIR / 'action_tests.py'), 'run', 'crew',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'chair-crew'),
                    ],
                    cwd=ROOT,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
            ],
            assertions=['zero_desyncs', 'zero_crashes', 'gameplay_teleport_chair_crew'],
            analyze_profile='teleport_chair_crew',
        ),
        ScenarioSpec(
            name='live_dock_onfoot_trader',
            tier='live',
            summary='Dock / Undock + On-Foot Platform UI + Player 2 Trader Dialogue',
            players=2,
            commands=[
                CommandPlan(
                    label='station_walk_test',
                    cmd=[
                        py, str(DEV_DIR / 'station_walk_test.py'), 'run',
                        '--scenario', 'walk',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'dock-walk'),
                    ],
                    cwd=ROOT,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
                CommandPlan(
                    label='action_tests_itemtrader',
                    cmd=[
                        py, str(DEV_DIR / 'action_tests.py'), 'run', 'itemtrader',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'dock-trader'),
                    ],
                    cwd=ROOT,
                    timeout_s=900.0,
                    is_live_x4=True,
                ),
            ],
            assertions=['zero_desyncs', 'zero_crashes', 'gameplay_dock_undock_onfoot_trader'],
            analyze_profile='dock_onfoot_trader',
        ),
        ScenarioSpec(
            name='live_missions_station_build',
            tier='live',
            summary='Mission Accept (P1 & P2) + Station Build + Station Names / Gravidar Visibility',
            players=2,
            commands=[
                (
                    CommandPlan(
                        label='test_missions_fresh',
                        cmd=[
                            py, str(DEV_DIR / 'test_missions.py'), 'run',
                            '--name', 'verify-gate-missions',
                            '--cells', 'approach_object,approach_area:1,2:fresh',
                            '--session-dir', str(ctx.session_dir),
                            '--gate-dll', str(ctx.gate_dll),
                        ],
                        cwd=ROOT,
                        timeout_s=900.0,
                        is_live_x4=True,
                    )
                    if ctx.session_dir is not None
                    else CommandPlan(
                        label='release_check_missions',
                        cmd=[
                            py, str(DEV_DIR / 'release_check.py'), 'missions',
                            '--gate-dll', str(ctx.gate_dll),
                            '--players', '2',
                            '--fresh',
                            '--first-profile', str(ctx.hygiene.first_profile),
                            '--lanes', str(ctx.hygiene.lanes / 'missions'),
                        ],
                        cwd=ROOT,
                        timeout_s=900.0,
                        is_live_x4=True,
                    )
                ),
                CommandPlan(
                    label='station_build_test',
                    cmd=[
                        py, str(DEV_DIR / 'station_build_test.py'), 'run',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--input', 'window',
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'station-build'),
                    ],
                    cwd=ROOT,
                    timeout_s=1050.0,
                    is_live_x4=True,
                ),
            ],
            assertions=[
                'zero_desyncs', 'zero_crashes',
                'gameplay_missions_station_build', 'station_names_and_gravidar', 'coop_credit_parity',
            ],
            analyze_profile='missions_station_build',
        ),
        ScenarioSpec(
            name='live_resync_lifecycle',
            tier='live',
            summary='In-Place /resync + Zero-Restart Host Auto-Start + LOAD_FAST Reset + 3P Dropped-Slot stand_in',
            players=3,
            dropped_slots=(3,),
            commands=[
                CommandPlan(
                    label='x4ls_play_resync_stand_in',
                    cmd=[
                        py, str(ROOT / 'tools/x4ls.py'), 'play',
                        '--snapshot', str(ctx.snapshot),
                        '--clients', '3',
                        '--stand-in', '3',
                        *play_flags('resync-3p-standin'),
                        '--timeout', '600',
                    ],
                    cwd=ROOT,
                    env_overrides={'X4MP_LOAD_FAST': '2', 'X4MP_SPLIT_ATTENTION': '2'},
                    timeout_s=720.0,
                    is_live_x4=True,
                ),
            ],
            assertions=[
                'zero_desyncs', 'zero_crashes',
                'resync_zero_beb5a_crash', 'resync_host_auto_start',
                'station_names_and_gravidar', 'resync_load_fast_catalog_reset',
                'resync_dropped_slot_stand_in',
            ],
            analyze_profile='resync',
        ),
    ]

    # ---- TIER 3: SOAK (pre-stable, 20-30 min) ----
    soak: list[ScenarioSpec] = [
        ScenarioSpec(
            name='soak_extended_3600',
            tier='soak',
            summary=f'Extended {ctx.soak_ticks}-tick highway / combat / split-merge soak on Desktop 2',
            players=3,
            commands=[
                CommandPlan(
                    label='action_tests_highway_laps_soak',
                    cmd=[
                        py, str(DEV_DIR / 'action_tests.py'), 'run', 'highway_laps',
                        '--clients', '3',
                        '--snapshot', str(ctx.snapshot),
                        '--gate-dll', str(ctx.gate_dll),
                        '--minutes', str(max(4, round(ctx.soak_ticks / 1800) + 2)),
                        '--first-profile', str(ctx.hygiene.first_profile),
                        '--display', str(ctx.hygiene.display),
                        '--lanes', str(ctx.hygiene.lanes / 'soak-3600'),
                    ],
                    cwd=ROOT,
                    env_overrides=satt_env,
                    timeout_s=1800.0,
                    is_live_x4=True,
                ),
            ],
            assertions=[
                'zero_desyncs', 'zero_errors', 'zero_crashes', 'zero_drops',
                'satt_mode_2', 'brm_mode_2', 'coop_credit_parity',
            ],
            analyze_profile='soak',
        ),
        ScenarioSpec(
            name='soak_ab_fast_cheap_linear',
            tier='soak',
            summary='A/B Census Parity: X4MP_OWN_PATH=2 (fast_cheap_linear) ON vs OFF bit-identical census',
            players=2,
            commands=[
                CommandPlan(
                    label='ab_fast_cheap_on',
                    cmd=[
                        py, str(ROOT / 'tools/x4ls.py'), 'play',
                        '--snapshot', str(ctx.snapshot),
                        '--clients', '2',
                        *play_flags('ab-ownpath-on'),
                        '--timeout', '480',
                    ],
                    cwd=ROOT,
                    env_overrides={'X4MP_OWN_PATH': '2'},
                    timeout_s=600.0,
                    is_live_x4=True,
                ),
                CommandPlan(
                    label='ab_fast_cheap_off',
                    cmd=[
                        py, str(ROOT / 'tools/x4ls.py'), 'play',
                        '--snapshot', str(ctx.snapshot),
                        '--clients', '2',
                        *play_flags('ab-ownpath-off'),
                        '--timeout', '480',
                    ],
                    cwd=ROOT,
                    env_overrides={'X4MP_OWN_PATH': '0'},
                    timeout_s=600.0,
                    is_live_x4=True,
                ),
            ],
            assertions=['ab_census_bit_identical'],
            python_runner=_run_ab_census_scenario,
        ),
        ScenarioSpec(
            name='soak_ab_perf_pipeline',
            tier='soak',
            summary='A/B Census Parity: BACKGROUND / PICTURE / UI_THREAD ON vs OFF bit-identical census',
            players=2,
            commands=[
                CommandPlan(
                    label='ab_perf_pipeline_on',
                    cmd=[
                        py, str(ROOT / 'tools/x4ls.py'), 'play',
                        '--snapshot', str(ctx.snapshot),
                        '--clients', '2',
                        *play_flags('ab-pipeline-on'),
                        '--timeout', '480',
                    ],
                    cwd=ROOT,
                    env_overrides={'X4MP_BACKGROUND': '1', 'X4MP_PICTURE': '1', 'X4MP_UI_THREAD': '1'},
                    timeout_s=600.0,
                    is_live_x4=True,
                ),
                CommandPlan(
                    label='ab_perf_pipeline_off',
                    cmd=[
                        py, str(ROOT / 'tools/x4ls.py'), 'play',
                        '--snapshot', str(ctx.snapshot),
                        '--clients', '2',
                        *play_flags('ab-pipeline-off'),
                        '--timeout', '480',
                    ],
                    cwd=ROOT,
                    env_overrides={'X4MP_BACKGROUND': '0', 'X4MP_PICTURE': '0', 'X4MP_UI_THREAD': '0'},
                    timeout_s=600.0,
                    is_live_x4=True,
                ),
            ],
            assertions=['ab_census_bit_identical'],
            python_runner=_run_ab_census_scenario,
        ),
    ]

    pkg = discover_linux_package(ctx.dist_dir, ctx.package)
    if pkg is not None or ctx.dist_dir is not None:
        pkg_cmds = []
        if pkg is not None:
            pkg_cmds.append(CommandPlan(
                label='make_linux_package_check',
                cmd=[py, str(ROOT / 'tools/make_linux_package.py'), '--check', str(pkg)],
                cwd=ROOT,
                timeout_s=180.0,
            ))
        soak.append(ScenarioSpec(
            name='soak_linux_package_check',
            tier='soak',
            summary='Linux Proton package integrity (`make_linux_package.py --check`) and dist privacy audit',
            commands=pkg_cmds,
            assertions=['linux_package_manifest_ok', 'dist_privacy_clean'],
            optional=True,
        ))

    return fast + live + soak


def select_scenarios(
    catalog: Sequence[ScenarioSpec],
    tier: str,
    requested_scenarios: Sequence[str] = (),
) -> list[ScenarioSpec]:
    """Filter catalog by tier (`fast` -> fast; `live` -> live; `soak` -> fast + live + soak) and optional scenario names."""
    if requested_scenarios:
        want = [s.strip() for item in requested_scenarios for s in item.split(',') if s.strip()]
        by_name = {s.name: s for s in catalog}
        unknown = [n for n in want if n not in by_name]
        if unknown:
            raise ValueError(f'unknown scenario(s): {", ".join(unknown)} (valid: {", ".join(by_name)})')
        return [by_name[n] for n in want]

    if tier == 'fast':
        allowed_tiers = {'fast'}
    elif tier == 'live':
        allowed_tiers = {'live'}
    elif tier == 'soak':
        allowed_tiers = {'fast', 'live', 'soak'}
    else:
        raise ValueError(f'unknown tier: {tier!r}')
    return [s for s in catalog if s.tier in allowed_tiers]


# ---------------------------------------------------------------------------
# Scenario execution
# ---------------------------------------------------------------------------


def execute_scenario(ctx: GateContext, spec: ScenarioSpec) -> ScenarioResult:
    """Execute one scenario (or emit dry-run plan without spawning any processes)."""
    if ctx.dry_run:
        return ScenarioResult(
            name=spec.name,
            tier=spec.tier,
            status='DRY_RUN',
            duration_s=0.0,
            summary=f'[dry-run] {spec.summary}',
            commands_run=[c.to_dict() for c in spec.commands],
        )

    if spec.python_runner is not None:
        return spec.python_runner(ctx, spec)

    t0 = time.monotonic()
    has_live = any(c.is_live_x4 for c in spec.commands)
    if has_live:
        ctx.hygiene.validate(spec.players)
        if USER_PLAYING_LOCK.exists():
            return ScenarioResult(
                name=spec.name,
                tier=spec.tier,
                status='ERROR',
                duration_s=0.0,
                summary=f'refusing to launch live X4 while {USER_PLAYING_LOCK} exists',
            )

    cmds_log: list[dict[str, Any]] = []
    tail = ''
    last_run_dir: Path | None = None

    for plan in spec.commands:
        started = time.time()
        env = ctx.hygiene.env(plan.env_overrides) if plan.is_live_x4 else {
            **os.environ,
            'PYTEST_DISABLE_PLUGIN_AUTOLOAD': '1',
            **plan.env_overrides,
        }
        rc, out = ctx.tracker.run(plan.cmd, cwd=plan.cwd, env=env, timeout_s=plan.timeout_s)
        cmds_log.append({'label': plan.label, 'returncode': rc, 'cmd': plan.cmd})
        tail = out[-1500:]
        if plan.is_live_x4:
            rdir = find_newest_run_dir([ROOT / '.local/runs', ctx.hygiene.lanes], started)
            if rdir is not None:
                last_run_dir = rdir
        if rc != 0:
            return ScenarioResult(
                name=spec.name,
                tier=spec.tier,
                status='FAIL',
                duration_s=time.monotonic() - t0,
                summary=f'command {plan.label!r} failed with exit code {rc}',
                commands_run=cmds_log,
                run_dir=str(last_run_dir) if last_run_dir else None,
                output_tail=tail,
            )

    extra_checks: list[checks.CheckResult] = []
    if spec.analyze_profile and last_run_dir is not None:
        extra_checks = checks.analyze_run_directory(
            last_run_dir,
            profile=spec.analyze_profile,
            players=spec.players,
            strict_60hz=ctx.strict_60hz,
            dropped_slots=spec.dropped_slots,
        )
    elif spec.name == 'soak_linux_package_check' and ctx.dist_dir is not None:
        extra_checks = checks.scan_privacy_leaks(ctx.dist_dir, repo_tracked=False)

    failed_checks = [c for c in extra_checks if c.is_failure]
    status = 'FAIL' if failed_checks else 'PASS'
    summary = (
        f'{len(failed_checks)} assertion(s) failed: {failed_checks[0].name} ({failed_checks[0].detail})'
        if failed_checks
        else f'{spec.summary} — OK'
    )
    return ScenarioResult(
        name=spec.name,
        tier=spec.tier,
        status=status,
        duration_s=time.monotonic() - t0,
        summary=summary,
        checks=extra_checks,
        commands_run=cmds_log,
        run_dir=str(last_run_dir) if last_run_dir else None,
        output_tail=tail,
    )


def run_gate(ctx: GateContext, requested_scenarios: Sequence[str] = ()) -> dict[str, Any]:
    """Run all selected scenarios and build the structured gate report."""
    ctx.hygiene.validate()
    catalog = build_scenarios(ctx)
    selected = select_scenarios(catalog, ctx.tier, requested_scenarios)

    started_at = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
    t0 = time.monotonic()
    results: list[ScenarioResult] = []
    aborted = False

    try:
        for spec in selected:
            res = execute_scenario(ctx, spec)
            results.append(res)
            if ctx.fail_fast and res.status in ('FAIL', 'ERROR'):
                aborted = True
                break
    finally:
        ctx.tracker.terminate_all()

    failed = [r for r in results if r.status in ('FAIL', 'ERROR')]
    overall = 'DRY_RUN' if ctx.dry_run else ('FAIL' if failed else 'PASS')
    return {
        'schema_version': 1,
        'tier': ctx.tier,
        'dry_run': ctx.dry_run,
        'started_at': started_at,
        'duration_s': round(time.monotonic() - t0, 3),
        'overall': overall,
        'aborted_fail_fast': aborted,
        'hygiene': ctx.hygiene.to_dict(),
        'counts': {
            'total': len(results),
            'passed': sum(1 for r in results if r.status == 'PASS'),
            'failed': len(failed),
            'dry_run': sum(1 for r in results if r.status == 'DRY_RUN'),
        },
        'scenarios': [r.to_dict() for r in results],
    }


# ---------------------------------------------------------------------------
# CLI formatting & entry point
# ---------------------------------------------------------------------------


def format_summary(report: dict[str, Any]) -> str:
    lines = [
        f"=== X4 Online Release Gate ({report['tier'].upper()}{' / DRY-RUN' if report['dry_run'] else ''}) ===",
        f"Hygiene: Desktop {report['hygiene']['virtual_desktop']}, "
        f"X4LS_FIRST_PROFILE={report['hygiene']['first_profile']} "
        f"(profiles {report['hygiene']['profile_ids_3p']}), "
        f"display={report['hygiene']['display']}, "
        f"X4MP_AUTO_REPORTS={report['hygiene']['auto_reports']}, "
        f"lanes={report['hygiene']['lanes']}",
    ]
    for sc in report['scenarios']:
        lines.append(f"  [{sc['status']:7}] {sc['name']:30} ({sc['duration_s']:6.2f}s) {sc['summary']}")
        if report['dry_run']:
            for cmd in sc['commands_run']:
                env_note = f" env={cmd['env_overrides']}" if cmd.get('env_overrides') else ''
                lines.append(f"            $ {' '.join(cmd['cmd'])}{env_note}")
        for chk in sc['checks']:
            if not chk['ok']:
                lines.append(f"            FAIL {chk['name']}: {chk['detail']}")
    lines.append(
        f"Overall: {report['overall']} "
        f"(total={report['counts']['total']}, passed={report['counts']['passed']}, "
        f"failed={report['counts']['failed']}, dry_run={report['counts']['dry_run']})"
    )
    return '\n'.join(lines)


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description='Comprehensive Pre-Release Desync, Crash, Perf & Gameplay-Behavior Regression Suite for X4 Online.',
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    p.add_argument('--tier', choices=('fast', 'live', 'soak'), default='fast', help='verification tier to execute')
    p.add_argument('--scenario', action='append', default=[], help='specific scenario name(s), repeatable or comma-separated')
    p.add_argument('--list-scenarios', action='store_true', help='list all tiers and scenarios and exit')
    p.add_argument('--json-report', type=Path, help='write structured JSON report to this file path')
    p.add_argument('--fail-fast', action='store_true', help='stop immediately after the first failing scenario')
    p.add_argument('--dry-run', action='store_true', help='print commands, hygiene config, and assertion plan without executing')
    p.add_argument('--exhaustive-math', action='store_true', help='include exhaustive portable_math Rust release tests')
    p.add_argument('--allow-skip', action='append', default=[], help='pass --allow-skip TEXT through to tools/dev/check.py')
    p.add_argument('--privacy-dir', type=Path, help='directory to scan for privacy/secret leaks instead of git tracked files')
    p.add_argument('--gate-dll', type=Path, default=DEFAULT_GATE_DLL, help='path to x4lan_gate_64.dll for live/soak tiers')
    p.add_argument('--snapshot', type=Path, default=DEFAULT_SNAPSHOT, help='path to snapshot .xml.gz for live/soak tiers')
    p.add_argument('--session-dir', type=Path, help='optional session directory for test_missions / resync scenarios')
    p.add_argument('--dist-dir', type=Path, help='optional dist directory for package & privacy checks in soak tier')
    p.add_argument('--package', type=Path, help='explicit Linux Proton .tar.gz or .run package to verify')
    p.add_argument('--players', type=int, default=2, choices=(2, 3), help='player count for live split-attention run (2 or 3)')
    p.add_argument('--lanes', type=Path, default=DEFAULT_LANES, help='dedicated lanes folder (default: .local/verify-gate/lanes)')
    p.add_argument('--first-profile', type=int, default=DEFAULT_FIRST_PROFILE, help='disposable profile index >=4 (45855+)')
    p.add_argument('--display', type=int, default=DEFAULT_DISPLAY, help='display index for live X4 windows (default: 3)')
    p.add_argument('--virtual-desktop', type=int, default=DEFAULT_VIRTUAL_DESKTOP, help='Desktop index >=2 (default: 2)')
    p.add_argument('--strict-60hz', action='store_true', help='strictly require X4MP_OWN_PATH=2 & X4MP_PRES_HOOKS=1 60Hz telemetry')
    p.add_argument('--soak-ticks', type=int, default=3600, help='tick target for extended soak scenario (default: 3600)')
    p.add_argument('--analyze-run', type=Path, help='offline mode: run verify_release_checks on an existing run directory')
    p.add_argument(
        '--analyze-profile',
        choices=('satt', 'autopilot', 'teleport_chair_crew', 'dock_onfoot_trader', 'missions_station_build', 'resync', 'soak', 'all'),
        default='satt',
        help='assertion profile when using --analyze-run',
    )
    return p


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    hygiene = LiveHygieneConfig(
        virtual_desktop=args.virtual_desktop,
        first_profile=args.first_profile,
        display=args.display,
        lanes=args.lanes,
        players=args.players,
    )
    try:
        hygiene.validate()
    except ValueError as err:
        print(f'ERROR: machine hygiene violation: {err}', file=sys.stderr)
        return 2

    if args.analyze_run is not None:
        res = checks.analyze_run_directory(
            args.analyze_run,
            profile=args.analyze_profile,
            players=args.players,
            strict_60hz=args.strict_60hz,
        )
        failed = [c for c in res if c.is_failure]
        report = {
            'schema_version': 1,
            'mode': 'analyze_run',
            'run_dir': str(args.analyze_run),
            'profile': args.analyze_profile,
            'overall': 'FAIL' if failed else 'PASS',
            'checks': [c.to_dict() for c in res],
        }
        for c in res:
            tag = 'PASS' if c.ok else ('FAIL' if c.is_failure else c.severity.upper())
            print(f'  [{tag:4}] {c.name:34} {c.detail}')
        if args.json_report:
            args.json_report.parent.mkdir(parents=True, exist_ok=True)
            args.json_report.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
        return 1 if failed else 0

    ctx = GateContext(
        tier=args.tier,
        hygiene=hygiene,
        dry_run=args.dry_run,
        fail_fast=args.fail_fast,
        exhaustive_math=args.exhaustive_math,
        allow_skip=list(args.allow_skip),
        privacy_dir=args.privacy_dir,
        gate_dll=args.gate_dll,
        snapshot=args.snapshot,
        session_dir=args.session_dir,
        dist_dir=args.dist_dir,
        package=args.package,
        strict_60hz=args.strict_60hz,
        soak_ticks=args.soak_ticks,
    )

    if args.list_scenarios:
        catalog = build_scenarios(ctx)
        for spec in catalog:
            print(f'[{spec.tier:4}] {spec.name:30} {spec.summary}')
        return 0

    try:
        report = run_gate(ctx, requested_scenarios=args.scenario)
    except ValueError as err:
        print(f'ERROR: {err}', file=sys.stderr)
        return 2

    print(format_summary(report))
    if args.json_report:
        args.json_report.parent.mkdir(parents=True, exist_ok=True)
        args.json_report.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')

    return 1 if report['overall'] == 'FAIL' else 0


if __name__ == '__main__':
    raise SystemExit(main())
