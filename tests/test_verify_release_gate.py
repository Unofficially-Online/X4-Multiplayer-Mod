"""Comprehensive unit tests for the X4 Online pre-release verification gate.

Covers:
  - Runner CLI (`--tier fast|live|soak`, `--scenario`, `--dry-run`, `--fail-fast`, `--json-report`, `--list-scenarios`, `--analyze-run`)
  - Mandatory machine hygiene enforcement (Desktop 2, disposable profiles 45855+, protected 45850-45854 rejection,
    X4MP_AUTO_REPORTS=0, --display 3 --never-focus --parallel-boot --close-when-over, PID-only cleanup with zero image-name kills)
  - Every telemetry, sync, crash, split-attention, 60 Hz engine, co-op credit parity, gameplay behavior,
    resync lifecycle, A/B census parity, and privacy/secret leak assertion in `verify_release_checks.py`.
"""
from __future__ import annotations

import inspect
import json
from pathlib import Path
import sys
import pytest

ROOT = Path(__file__).resolve().parents[1]
DEV_DIR = ROOT / 'tools/dev'
if str(DEV_DIR) not in sys.path:
    sys.path.insert(0, str(DEV_DIR))

import verify_release_checks as checks  # noqa: E402
import verify_release_gate as gate  # noqa: E402


# ---------------------------------------------------------------------------
# Synthetic log fixtures
# ---------------------------------------------------------------------------


def make_clean_satt_client_log(
    slot: int,
    *,
    satt_mode: int = 2,
    brm_mode: int = 2,
    brm_escalated: int = 0,
    apart: bool = True,
    nav_mode: str = 'observe',
    join_builds: int = 0,
    wh_scans: int = 0,
    zp_inst: str = '2/2',
    zp_evq: str = '7:12:0',
    prh_v_diffs: int = 0,
    fast_cheap_hits: int = 420,
    path_stamp_us: int = 180,
    money: int = 1250000,
    extra_lines: list[str] | None = None,
) -> str:
    lines = [
        f'[=ERROR=] 12.10 [X4LAN] NATIVE_GATE BACKGROUND tick=60 satt_mode={satt_mode} brm_mode={brm_mode} brm_escalated={brm_escalated} prh_mode=1 prh_v_checked=120 prh_v_diffs={prh_v_diffs}',
        f'[=ERROR=] 14.20 [X4LAN] NATIVE_GATE UI_REF_SPLIT state={"apart" if apart else "together"} satt={satt_mode} held=0',
        f'[=ERROR=] 16.30 [X4LAN] NATIVE_GATE NAV_MESH tick=120 mode={nav_mode} installed=1 join_builds={join_builds} failures=0',
        f'[=ERROR=] 18.40 [X4LAN] NATIVE_GATE ZONE_PENDING tick=120 installed={zp_inst} why=ok calls=120 evq={zp_evq}',
        f'[=ERROR=] 20.50 [X4LAN] NATIVE_GATE PATH_PARALLEL tick=120 fast_cheap_hits={fast_cheap_hits} fast_cheap_fallbacks=0 failures=0',
        f'[=ERROR=] 22.60 [X4LAN] NATIVE_GATE PATH_STAMP tick=120 mode=on list_us={path_stamp_us} plain_us=40 late_us=10 failures=0 stamp_mismatch=0',
        f'[=ERROR=] 24.70 [X4LAN] NATIVE_GATE DIGEST_PARTS tick=120 world=aaaa1111 account=bbbb2222 pilot=cccc3333 runtime_id=slot{slot}',
        f'[=ERROR=] 26.80 [X4LAN] NATIVE_GATE UI_TRADE_MONEY tick=120 UITRADE_1:{money}',
        f'[=ERROR=] 28.90 [X4LAN] NATIVE_GATE GRAVIDAR_STATUS tick=120 named_stations=4 unknown_stations=0',
        f'[=ERROR=] 30.00 [X4LAN] NATIVE_GATE WORLD_HASH_STOP scans={wh_scans} failures=0',
        f'[=ERROR=] 31.00 [X4LAN] NATIVE_GATE STOP slot={slot} completed=120 reason=1 why=window_done',
    ]
    if extra_lines:
        lines.extend(extra_lines)
    return '\n'.join(lines) + '\n'


def make_clean_relay_log(last_tick: int = 120, extra_lines: list[str] | None = None) -> str:
    lines = [
        f'NATIVE_GATE tick={last_tick} released={last_tick} failure=none done=True',
    ]
    if extra_lines:
        lines.extend(extra_lines)
    return '\n'.join(lines) + '\n'


# ---------------------------------------------------------------------------
# 1. Machine Hygiene & PID-only Process Lifecycle Tests
# ---------------------------------------------------------------------------


class TestMachineHygiene:
    def test_default_hygiene_valid_and_isolated(self):
        h = gate.LiveHygieneConfig()
        h.validate()
        assert h.virtual_desktop == 2
        assert h.first_profile == 4
        assert h.profile_ids(2) == [45855, 45856]
        assert h.profile_ids(3) == [45855, 45856, 45857]
        assert not (set(h.profile_ids(3)) & gate.PROTECTED_PROFILES)

        env = h.env({'X4MP_SPLIT_ATTENTION': '2'})
        assert env['X4MP_VIRTUAL_DESKTOP'] == '2'
        assert env['X4LS_FIRST_PROFILE'] == '4'
        assert env['X4MP_AUTO_REPORTS'] == '0'
        assert env['X4MP_SPLIT_ATTENTION'] == '2'

        flags = h.play_flags('smoke')
        assert '--display' in flags and flags[flags.index('--display') + 1] == '3'
        assert '--never-focus' in flags
        assert '--parallel-boot' in flags
        assert '--close-when-over' in flags
        assert '--lanes' in flags and flags[flags.index('--lanes') + 1].endswith('smoke')

    @pytest.mark.parametrize('bad_profile', [0, 1, 2, 3])
    def test_rejects_protected_user_profiles(self, bad_profile):
        h = gate.LiveHygieneConfig(first_profile=bad_profile)
        with pytest.raises(ValueError, match='45850-45854'):
            h.validate()

    def test_rejects_desktop_1(self):
        h = gate.LiveHygieneConfig(virtual_desktop=1)
        with pytest.raises(ValueError, match='virtual_desktop'):
            h.validate()

    def test_rejects_auto_reports_enabled(self):
        h = gate.LiveHygieneConfig(auto_reports=1)
        with pytest.raises(ValueError, match='X4MP_AUTO_REPORTS'):
            h.validate()

    def test_runner_never_kills_x4_by_image_name(self):
        source = inspect.getsource(gate.ProcessTracker)
        assert '/IM' not in source
        assert 'X4.exe' not in source
        assert 'pkill' not in source
        assert 'killall' not in source

    def test_process_tracker_tracks_and_cleans_spawned_child_only(self):
        tracker = gate.ProcessTracker()
        rc, out = tracker.run([sys.executable, '-c', 'print("tracked_ok")'], timeout_s=15.0)
        assert rc == 0
        assert 'tracked_ok' in out
        assert tracker.tracked_pids == []

        # Timeout terminates only the spawned child PID cleanly
        rc_t, out_t = tracker.run([sys.executable, '-c', 'import time; time.sleep(30)'], timeout_s=0.3)
        assert rc_t == 124
        assert 'TIMEOUT' in out_t
        assert tracker.tracked_pids == []


# ---------------------------------------------------------------------------
# 2. Sync, Crash, Error, Drop & Reason 164 Assertions
# ---------------------------------------------------------------------------


class TestSyncAndHealthAssertions:
    def test_clean_run_passes_all_sync_and_health_checks(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2)
        relay = make_clean_relay_log(120)
        crash1 = 'EXIT_NOTE what=process_exit exit_code=0 teardown=0\n'
        crash2 = 'EXIT_NOTE what=process_exit exit_code=0 teardown=0\n'
        results = checks.check_sync_and_health({1: c1, 2: c2}, relay_log=relay, crash_notes={1: crash1, 2: crash2})
        assert all(r.ok for r in results), [(r.name, r.detail) for r in results if not r.ok]

    def test_detects_desync_row_and_digest_mismatch(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2, extra_lines=[
            '[=ERROR=] 25.00 [X4LAN] NATIVE_GATE DIGEST_PARTS tick=120 world=deadbeef account=bbbb2222 pilot=cccc3333',
        ])
        results = {r.name: r for r in checks.check_sync_and_health({1: c1, 2: c2}, relay_log=make_clean_relay_log(120))}
        assert not results['zero_desyncs'].ok
        assert 'part=world' in results['zero_desyncs'].detail

    def test_detects_crash_note_and_0xbeb5a(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2)
        crash2 = 'NATIVE_GATE CRASH code=0xc0000005 at=0x00000000000beb5a\n'
        results = {r.name: r for r in checks.check_sync_and_health({1: c1, 2: c2}, crash_notes={1: '', 2: crash2})}
        assert not results['zero_crashes'].ok
        assert 'beb5a' in results['zero_crashes'].detail.lower()

    def test_detects_reason_164_ui_ref_mismatch_stop(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2, extra_lines=[
            '[=ERROR=] 27.00 [X4LAN] NATIVE_GATE STOP slot=2 completed=90 reason=164 check=ui_ref_mismatch',
        ])
        results = {r.name: r for r in checks.check_sync_and_health({1: c1, 2: c2}, relay_log=make_clean_relay_log(120))}
        assert not results['no_reason_164_ui_ref_mismatch'].ok
        assert not results['zero_errors'].ok

    def test_detects_unexpected_peer_drop(self):
        c1 = make_clean_satt_client_log(1, extra_lines=['[=ERROR=] 27.00 [X4LAN] NATIVE_GATE PILOT_DROP tick=90 slot=2'])
        c2 = make_clean_satt_client_log(2)
        results = {r.name: r for r in checks.check_sync_and_health({1: c1, 2: c2})}
        assert not results['zero_drops'].ok

    def test_allows_stand_in_slot_in_drop_check(self):
        c1 = make_clean_satt_client_log(1, extra_lines=['[=ERROR=] 27.00 [X4LAN] NATIVE_GATE PILOT_DROP tick=90 slot=3'])
        c2 = make_clean_satt_client_log(2)
        results = {r.name: r for r in checks.check_sync_and_health({1: c1, 2: c2}, allowed_drop_slots=(3,))}
        assert results['zero_drops'].ok


# ---------------------------------------------------------------------------
# 3. Split-Attention (satt_mode=2) & 60 Hz Engine Invariants
# ---------------------------------------------------------------------------


class TestSplitAttentionAnd60Hz:
    def test_split_attention_all_pass(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2)
        res = checks.check_split_attention_invariants({1: c1, 2: c2})
        assert all(r.ok for r in res), [(r.name, r.detail) for r in res if not r.ok]

    def test_split_attention_accepts_deterministic_async_nav_mesh_and_tick1_world_hash(self):
        c1 = make_clean_satt_client_log(1, nav_mode='async', join_builds=2, wh_scans=1, extra_lines=[
            '[=ERROR=] 16.40 [X4LAN] NATIVE_GATE NAV_MESH tick=120 mode=async installed=1 join_builds=2 free_builds=0 failures=0',
        ])
        c2 = make_clean_satt_client_log(2, nav_mode='async', join_builds=2, wh_scans=1, extra_lines=[
            '[=ERROR=] 16.40 [X4LAN] NATIVE_GATE NAV_MESH tick=120 mode=async installed=1 join_builds=2 free_builds=0 failures=0',
        ])
        res = checks.check_split_attention_invariants({1: c1, 2: c2})
        assert all(r.ok for r in res), [(r.name, r.detail) for r in res if not r.ok]

        # Async nav_mesh with non-zero free_builds fails closed.
        c2_free = make_clean_satt_client_log(2, nav_mode='async', join_builds=2, wh_scans=1, extra_lines=[
            '[=ERROR=] 16.40 [X4LAN] NATIVE_GATE NAV_MESH tick=120 mode=async installed=1 join_builds=2 free_builds=3 failures=0',
        ])
        bad = {r.name: r for r in checks.check_split_attention_invariants({1: c1, 2: c2_free})}
        assert not bad['nav_mesh_observe_zero_join_builds'].ok

    def test_split_attention_catches_each_regression(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(
            2,
            satt_mode=0,
            brm_mode=1,
            apart=False,
            nav_mode='sync',
            join_builds=3,
            wh_scans=2,
            zp_inst='1/2',
            zp_evq='3:0:0',
        )
        res = {r.name: r for r in checks.check_split_attention_invariants({1: c1, 2: c2})}
        assert not res['satt_mode_2'].ok
        assert not res['brm_mode_2'].ok
        assert not res['ui_ref_split_apart'].ok
        assert not res['nav_mesh_observe_zero_join_builds'].ok
        assert not res['world_hash_skipped'].ok
        assert not res['zone_pending_installed'].ok

    def test_60hz_invariants_pass_and_catch_regressions(self):
        c1 = make_clean_satt_client_log(1)
        c2 = make_clean_satt_client_log(2)
        ok_res = checks.check_60hz_engine_invariants({1: c1, 2: c2}, own_path_active=True, pres_hooks_verify=True)
        assert all(r.ok for r in ok_res), [(r.name, r.detail) for r in ok_res if not r.ok]

        c2_bad = make_clean_satt_client_log(2, prh_v_diffs=4, fast_cheap_hits=0, path_stamp_us=3500)
        bad_res = {
            r.name: r
            for r in checks.check_60hz_engine_invariants(
                {1: c1, 2: c2_bad}, own_path_active=True, pres_hooks_verify=True, path_stamp_budget_us=2000.0
            )
        }
        assert not bad_res['pres_hooks_prh_v_diffs_zero'].ok
        assert not bad_res['own_path_fast_cheap_hits'].ok
        assert not bad_res['path_stamp_within_budget'].ok


# ---------------------------------------------------------------------------
# 4. Co-op Company Money / Credit Parity (Drift Detection)
# ---------------------------------------------------------------------------


class TestCoopCreditParity:
    def test_credit_parity_passes_when_equal(self):
        c1 = make_clean_satt_client_log(1, money=5000000)
        c2 = make_clean_satt_client_log(2, money=5000000)
        res = checks.check_coop_credit_parity({1: c1, 2: c2})
        assert res[0].ok
        assert res[0].evidence['comparisons'] >= 1

    def test_credit_parity_catches_silent_drift(self):
        c1 = make_clean_satt_client_log(1, money=5000000)
        c2 = make_clean_satt_client_log(2, money=4850000)
        res = checks.check_coop_credit_parity({1: c1, 2: c2})
        assert not res[0].ok
        assert 'UI_TRADE_MONEY' in res[0].detail


# ---------------------------------------------------------------------------
# 5. Gameplay Behavioral Regression Checks
# ---------------------------------------------------------------------------


class TestGameplayBehaviors:
    def test_autopilot_pass_and_stall_fail(self):
        good_log = (
            '[=ERROR=] 10.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=300 op=chain ok=true '
            'result=step=a_before n=1 at=300 ok=true guidance=1 distance=20000 autopilot=false | '
            'step=a_on n=2 at=320 ok=true guidance=1 distance=19900 autopilot=true | '
            'step=a_after n=3 at=900 ok=true guidance=1 distance=14000 autopilot=true\n'
        )
        assert checks.verify_autopilot({1: good_log, 2: good_log})[0].ok

        stalled_log = (
            '[=ERROR=] 10.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=300 op=chain ok=true '
            'result=step=a_before n=1 at=300 ok=true guidance=1 distance=20000 autopilot=false | '
            'step=a_on n=2 at=320 ok=true guidance=1 distance=20000 autopilot=true | '
            'step=a_after n=3 at=900 ok=true guidance=1 distance=19950 autopilot=true\n'
        )
        res = checks.verify_autopilot({1: good_log, 2: stalled_log})[0]
        assert not res.ok
        assert 'stalled' in res.detail

    def test_teleport_chair_crew_pass_and_duplicate_captain_or_phasing_fail(self):
        good = (
            '[=ERROR=] 10.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=300 op=chain ok=true '
            'result=step=teleport n=1 at=100 ok=true result=sent | '
            'step=stood n=2 at=200 ok=true occupied=0 docked=true | '
            'step=sat n=3 at=300 ok=true occupied=12345 docked=true | '
            'step=fire_crew n=4 at=400 ok=true fired=1\n'
        )
        assert checks.verify_teleport_chair_crew({1: good, 2: good})[0].ok

        dup_cap = good + '[=ERROR=] 20.0 [X4LAN] NATIVE_GATE DUPLICATE_CAPTAIN slot=2\n'
        res_dup = checks.verify_teleport_chair_crew({1: good, 2: dup_cap})[0]
        assert not res_dup.ok
        assert 'duplicate captain' in res_dup.detail.lower()

        phasing = good + (
            '[=ERROR=] 21.0 [X4LAN] NATIVE_GATE FOOT_AVATAR_AT slot=2 room=dock at=position.[1.0, 0.5, 2.0] yaw=0 body_room=dock steps=1 time=21\n'
            '[=ERROR=] 22.0 [X4LAN] NATIVE_GATE FOOT_AVATAR_AT slot=2 room=dock at=position.[1.0, -48.0, 2.0] yaw=0 body_room=dock steps=2 time=22\n'
        )
        res_phase = checks.verify_teleport_chair_crew({1: good, 2: phasing})[0]
        assert not res_phase.ok
        assert 'phasing' in res_phase.detail.lower()

    def test_dock_undock_onfoot_and_p2_trader(self):
        p1 = (
            '[=ERROR=] 10.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=300 op=chain ok=true '
            'result=step=dock n=1 at=100 ok=true docked after=80 | '
            'step=stood n=2 at=200 ok=true occupied=0 room=dock | '
            'step=undocked n=3 at=400 ok=true docked=false\n'
        )
        p2 = p1 + '[=ERROR=] 15.0 [X4LAN] NATIVE_GATE UI_TALK tick=250 slot=2 owner=2 person=trader\n'
        assert checks.verify_dock_undock_onfoot_trader({1: p1, 2: p2})[0].ok

        # Missing P2 trader dialogue fails
        res_no_trader = checks.verify_dock_undock_onfoot_trader({1: p1, 2: p1})[0]
        assert not res_no_trader.ok
        assert 'player 2' in res_no_trader.detail.lower()

    def test_missions_station_build_and_station_names(self):
        base = (
            '[=ERROR=] 10.0 [X4LAN] NATIVE_GATE TESTMISSION owner=1 state=accepted id=m1\n'
            '[=ERROR=] 11.0 [X4LAN] NATIVE_GATE TESTMISSION owner=2 state=accepted id=m2\n'
            '[=ERROR=] 20.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=300 op=station_look ok=true '
            'result=ARG-101/built=1/standing=1/planned=1/tasks=1/1/builders=1/manager=yes\n'
            '[=ERROR=] 21.0 [X4LAN] NATIVE_GATE GRAVIDAR_STATUS tick=300 named_stations=5 unknown_stations=0\n'
        )
        assert checks.verify_missions_and_station_build({1: base, 2: base})[0].ok
        assert checks.verify_station_names_and_gravidar({1: base, 2: base}, require_gravidar_rows=True)[0].ok

        bad_unknown = base + '[=ERROR=] 22.0 [X4LAN] NATIVE_GATE GRAVIDAR_NAMES tick=310 station="Unknown Station"\n'
        res_unk = checks.verify_station_names_and_gravidar({1: base, 2: bad_unknown})[0]
        assert not res_unk.ok
        assert 'Unknown Station' in res_unk.detail


# ---------------------------------------------------------------------------
# 6. Resync Lifecycle & A/B Census Parity
# ---------------------------------------------------------------------------


class TestResyncAndCensusAB:
    def test_resync_lifecycle_pass_and_failures(self):
        c1 = make_clean_satt_client_log(1, extra_lines=[
            '[=ERROR=] 40.0 [X4LAN] NATIVE_GATE RESYNC tick=120 state=complete',
            '[=ERROR=] 41.0 [X4LAN] NATIVE_GATE HOST_AUTO_START tick=120 auto_start=1',
            '[=ERROR=] 42.0 [X4LAN] NATIVE_GATE LOAD_FAST tick=120 reset=1 lf_mode=2',
            '[=ERROR=] 43.0 [X4LAN] NATIVE_GATE BACKGROUND tick=120 lf_mode=2 lf_patch_mismatches=0 lf_tpl_mismatches=0 lf_octree_mismatches=0 lf_tpl_invalidations=4',
            '[=ERROR=] 44.0 [X4LAN] NATIVE_GATE STAND_IN tick=120 stand_in=3',
        ])
        c2 = make_clean_satt_client_log(2, extra_lines=[
            '[=ERROR=] 40.0 [X4LAN] NATIVE_GATE RESYNC tick=120 state=complete',
            '[=ERROR=] 42.0 [X4LAN] NATIVE_GATE LOAD_FAST tick=120 reset=1 lf_mode=2',
            '[=ERROR=] 43.0 [X4LAN] NATIVE_GATE BACKGROUND tick=120 lf_mode=2 lf_patch_mismatches=0 lf_tpl_mismatches=0 lf_octree_mismatches=0 lf_tpl_invalidations=4',
        ])
        relay = make_clean_relay_log(240, extra_lines=[
            'RESYNC tick=120 stand_in=3',
            'HOST_AUTO_START tick=120',
        ])
        res = checks.check_resync_lifecycle({1: c1, 2: c2}, relay_log=relay, crash_notes={1: '', 2: ''}, dropped_slots=(3,))
        assert all(r.ok for r in res), [(r.name, r.detail) for r in res if not r.ok]

        # Failure case: 0xbeb5a crash + missing stand_in + LOAD_FAST mismatch
        c2_bad = make_clean_satt_client_log(2, extra_lines=[
            '[=ERROR=] 43.0 [X4LAN] NATIVE_GATE BACKGROUND tick=120 lf_mode=2 lf_patch_mismatches=2 lf_tpl_mismatches=0 lf_octree_mismatches=0',
        ])
        bad_res = {
            r.name: r
            for r in checks.check_resync_lifecycle(
                {1: c1, 2: c2_bad},
                relay_log=make_clean_relay_log(120),
                crash_notes={2: 'NATIVE_GATE CRASH code=0xc0000005 at=0xbeb5a\n'},
                dropped_slots=(3,),
            )
        }
        assert not bad_res['resync_zero_beb5a_crash'].ok
        assert not bad_res['resync_load_fast_catalog_reset'].ok

    def test_ab_census_parity_pass_and_diff(self, tmp_path):
        row = (
            'WORLD_RECORD_1 tick=1800 objects=10 changed=1 rows=1 '
            'state=WORLD_IMPORTED_2:1800:10:aaaa:bbbb:cccc:dddd\n'
            '0000000000012345 00112233 00000001 0000000000000001 '
            '0123456789abcdef 0123456789abcdef 0123456789abcdef 0123456789abcdef\n'
        )
        run_a = tmp_path / 'run_a' / 'client1'
        run_b = tmp_path / 'run_b' / 'client1'
        run_a.mkdir(parents=True)
        run_b.mkdir(parents=True)
        (run_a / 'x4lan-census-01.txt').write_text(row, encoding='ascii')
        (run_b / 'x4lan-census-01.txt').write_text(row, encoding='ascii')
        assert checks.check_census_ab_parity(tmp_path / 'run_a', tmp_path / 'run_b')[0].ok

        # Mutate state hash in run_b
        (run_b / 'x4lan-census-01.txt').write_text(row.replace(':dddd', ':eeee'), encoding='ascii')
        res = checks.check_census_ab_parity(tmp_path / 'run_a', tmp_path / 'run_b')[0]
        assert not res.ok
        assert 'tick=1800' in res.detail


# ---------------------------------------------------------------------------
# 7. Privacy & Secret Leak Scanner
# ---------------------------------------------------------------------------


class TestPrivacyScanner:
    def test_privacy_scanner_catches_ip_home_paths_and_secrets(self, tmp_path, monkeypatch):
        clean_file = tmp_path / 'clean.txt'
        clean_file.write_text("hello Silver's Multiplayer Mod release gate\n", encoding='utf-8')
        assert checks.scan_privacy_leaks(tmp_path, repo_tracked=False)[0].ok

        # Construct test leak strings dynamically so this test file itself stays 100% leak-free!
        ip_str = '203.0.113.' + '77'
        words = tmp_path / 'private_words.txt'
        words.write_text(f'{ip_str}\n\n', encoding='utf-8')
        monkeypatch.setenv('X4MP_PRIVATE_WORDS', str(words))
        win_home = 'C:\\' + 'Users\\' + Path.home().name + '\\secret.txt'
        lin_home = '/home/' + Path.home().name + '/.ssh/id_rsa'
        code = 'R' + '-' + 'ABCD'
        tok = 'ghp' + '_' + ('A' * 36)

        for label, payload in (('private_word', ip_str), ('report_code', code), ('windows_home_path', win_home), ('linux_home_path', lin_home), ('github_token', tok)):
            d = tmp_path / label
            d.mkdir()
            (d / 'leak.py').write_text(f'val = "{payload}"\n', encoding='utf-8')
            res = checks.scan_privacy_leaks(d, repo_tracked=False)[0]
            assert not res.ok, f'failed to detect {label}'
            assert res.evidence['hits'][0]['rule'] == label

    def test_our_own_new_files_are_privacy_clean(self):
        owned = [
            ROOT / 'tools/dev/verify_release_gate.py',
            ROOT / 'tools/dev/verify_release_checks.py',
            ROOT / 'docs/RELEASE-VERIFICATION.md',
            ROOT / 'tests/test_verify_release_gate.py',
        ]
        res = checks.scan_privacy_leaks(owned)[0]
        assert res.ok, res.evidence


# ---------------------------------------------------------------------------
# 8. CLI & Runner Orchestration (--dry-run, --tier, --fail-fast, --json-report, --analyze-run)
# ---------------------------------------------------------------------------


class TestRunnerCLI:
    @pytest.mark.parametrize('tier,expected_min', [('fast', 4), ('live', 6), ('soak', 13)])
    def test_dry_run_tiers_and_json_report(self, tmp_path, tier, expected_min):
        out_json = tmp_path / f'{tier}.json'
        rc = gate.main(['--tier', tier, '--dry-run', '--json-report', str(out_json)])
        assert rc == 0
        data = json.loads(out_json.read_text(encoding='utf-8'))
        assert data['tier'] == tier
        assert data['dry_run'] is True
        assert data['overall'] == 'DRY_RUN'
        assert data['counts']['total'] >= expected_min
        assert data['hygiene']['virtual_desktop'] == 2
        assert data['hygiene']['first_profile'] == 4
        assert data['hygiene']['auto_reports'] == 0

    def test_scenario_filter_and_unknown_scenario(self, tmp_path):
        out_json = tmp_path / 'single.json'
        rc = gate.main(['--tier', 'live', '--scenario', 'live_satt_split_merge_perf', '--dry-run', '--json-report', str(out_json)])
        assert rc == 0
        data = json.loads(out_json.read_text(encoding='utf-8'))
        assert [s['name'] for s in data['scenarios']] == ['live_satt_split_merge_perf']

        rc_bad = gate.main(['--tier', 'fast', '--scenario', 'nonexistent_scenario_xyz', '--dry-run'])
        assert rc_bad == 2

    def test_fail_fast_aborts_on_first_failure(self, tmp_path):
        hygiene = gate.LiveHygieneConfig()
        ctx = gate.GateContext(tier='fast', hygiene=hygiene, fail_fast=True)

        calls = []

        def fail_runner(_ctx, spec):
            calls.append(spec.name)
            return gate.ScenarioResult(name=spec.name, tier='fast', status='FAIL', duration_s=0.01, summary='boom')

        def second_runner(_ctx, spec):
            calls.append(spec.name)
            return gate.ScenarioResult(name=spec.name, tier='fast', status='PASS', duration_s=0.01, summary='ok')

        orig_build = gate.build_scenarios
        try:
            gate.build_scenarios = lambda _c: [
                gate.ScenarioSpec(name='first', tier='fast', summary='s1', python_runner=fail_runner),
                gate.ScenarioSpec(name='second', tier='fast', summary='s2', python_runner=second_runner),
            ]
            report = gate.run_gate(ctx)
        finally:
            gate.build_scenarios = orig_build

        assert report['overall'] == 'FAIL'
        assert report['aborted_fail_fast'] is True
        assert calls == ['first']

    def test_analyze_run_cli_offline(self, tmp_path):
        run_dir = tmp_path / 'run1'
        for k in (1, 2):
            cdir = run_dir / f'client{k}'
            cdir.mkdir(parents=True)
            (cdir / 'engine-output.log').write_text(make_clean_satt_client_log(k), encoding='utf-8')
            (cdir / 'x4lan-crash.txt').write_text('EXIT_NOTE what=process_exit exit_code=0 teardown=0\n', encoding='utf-8')
        (run_dir / 'relay.log').write_text(make_clean_relay_log(120), encoding='utf-8')

        report_json = tmp_path / 'analyze.json'
        rc = gate.main(['--analyze-run', str(run_dir), '--analyze-profile', 'satt', '--strict-60hz', '--json-report', str(report_json)])
        assert rc == 0
        data = json.loads(report_json.read_text(encoding='utf-8'))
        assert data['overall'] == 'PASS'
        assert all(c['ok'] for c in data['checks'])

    def test_cli_rejects_bad_hygiene_flags(self):
        assert gate.main(['--tier', 'live', '--first-profile', '0', '--dry-run']) == 2
        assert gate.main(['--tier', 'live', '--virtual-desktop', '1', '--dry-run']) == 2

    def test_list_scenarios_succeeds(self):
        assert gate.main(['--list-scenarios']) == 0
