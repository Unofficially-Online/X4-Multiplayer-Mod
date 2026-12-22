"""Performance Workstream A verification tests:
1. PERF_ENGINE & STEP_BREAKDOWN emission alongside BACKGROUND (no 2048 B drops).
2. Play-mode release hot-path diagnostic row suppression + full desync ring dump.
3. SPLIT_ATTENTION single SHA-256 + single state query + gate.poll('step') fast path.
4. LuaJIT syntax check + hot-path microbenchmark proving measurable savings.
"""
from pathlib import Path
import time
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
PROBE = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')


def _make_harness(extra_lua: str = ''):
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(r"""
logs = {}
function DebugError(s) logs[#logs + 1] = tostring(s) end
function RegisterEvent() end
function AddUITriggeredEvent() end
function SignalObject() end
function GetSaveList() return {} end
function GetComponentData() return false end
function ConvertIDTo64Bit(x) return x end
function ConvertStringTo64Bit(x) return x end
function ConvertStringToLuaID(x) return x end
function LoadGame() end
update = nil
function SetScript(name, fn) if name == 'onUpdate' then update = fn end end

local ffi_stub = {
  cdef = function() end,
  typeof = function() return true end,
  string = function(s) return tostring(s) end,
  cast = function(_, v) return v end,
  C = {
    GetCurrentGameTime = function() return 1.0 end,
    GetSaveFolderPath = function() return 'C:/tmp/45850/save' end,
    GetObjectPositionInSector = function() return {x=0,y=0,z=0,yaw=0,pitch=0,roll=0} end,
    IsComponentOperational = function() return true end,
    IsStartmenu = function() return false end,
    IsSaveListLoadingComplete = function() return true end,
    ReloadSaveList = function() end,
    GetNumUpgradeSlots = function() return 0 end,
    GetUpgradeSlotCurrentComponent = function() return 0 end,
    GetPlayerContainerID = function() return 0 end,
    GetPlayerOccupiedShipID = function() return 0 end,
    GetPlayerControlledShipID = function() return 0 end,
    GetObjectIDCode = function() return 'ABC-123' end,
    GetCurrentUTCDataTime = function() return 0 end,
    IsHeadTrackingActive = function() return false end,
    GetActiveHeadTrackerName = function() return '' end,
  },
}
package.preload.ffi = function() return ffi_stub end
package.loaded.ffi = ffi_stub
local orig_require = require
function require(name)
  if name == 'ffi' then return ffi_stub end
  return orig_require(name)
end

state = {
  issued = 0, completed = 0, waits = 0, report_tick = 0, game = 0, real = 0,
  wait_game_delta = 0, max_dt_error = 0, active = 1, reason = 0, restored = 0, slot = 1,
  boot_phase = 3, wire_version = 3, clients = 2, inputs = {'', ''}, rng = '0000000000000001',
  rng_schema = 2, path_joins = 0, path_restored = 1, rng_seeds = 0, dt_restored = 1,
  world_identity_calls = 0, world_identity_count = 0, world_identity_late = 0,
  world_identity_restored = 1, world_identity_failures = 0,
}
counts = {
  poll_step = 0, poll_full = 0, sha256 = 0, lua_sha256 = 0, satt_state = 0,
  ui_lazy_row = 0, nav_octree_lookup_row = 0, anim_load_row = 0,
  anim_listeners_row = 0, anim_clock_hold_row = 0, warp_rng_row = 0,
  body_pose_row = 0, path_transforms_row = 0, mpp_notice_rows = 0,
  runtime_ids_caller_row = 0,
}
reports = 0
sb_window_tick = 0

mock_gate = {
  boot = function() return 0 end,
  wire = function() return 1 end,
  play_mode = function() return 1 end,
  load_requested = function() state.boot_phase = 1; return 1 end,
  poll = function(mode)
    if mode == 'step' then counts.poll_step = counts.poll_step + 1 else counts.poll_full = counts.poll_full + 1 end
    return state
  end,
  start = function() return 1 end,
  stop = function() state.active = 0; return 1 end,
  report = function(tick, hash) reports = reports + 1; state.report_tick = tick; return 1 end,
  propose = function() return 1 end,
  sha256 = function(s) counts.sha256 = counts.sha256 + 1; return string.format('%064x', #s) end,
  qpc_us = function() return state.issued * 1000 end,
  split_attention_state = function() counts.satt_state = counts.satt_state + 1; return 2, 1, 2 end,
  path_parallel = function() return 1 end,
  path_parallel_status = function(kind)
    if kind == 'background' then return 'bg=on workers=7 win_open=100 win_shut=0 sb_tick=' .. sb_window_tick end
    if kind == 'perf' then return 'pe=on oos_mode=2 m2b_hits=42 lf_hits=99' end
    if kind == 'step' then
      if sb_window_tick == 0 then return nil end
      return 'tick=' .. sb_window_tick .. ' n=200 total_us=12000 max_us=18000 bcache_us=900 path_us=2100 move_us=5100 render_us=300 ui_us=2600 wait_us=400 other_us=1000'
    end
    return 'armed=1 installed=1 helpers=7 failures=0'
  end,
  ui_lazy = function() return 1 end,
  ui_lazy_status = function() return 'armed=1' end,
  ui_lazy_callers = function() return 'callers=0' end,
  ui_lazy_row = function(i)
    counts.ui_lazy_row = counts.ui_lazy_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) .. ' target=units' end
    return nil
  end,
  nav_octree = function() return 1 end,
  nav_octree_status = function() return 'armed=1' end,
  nav_octree_row = function() return nil end,
  nav_octree_lookup_row = function(i)
    counts.nav_octree_lookup_row = counts.nav_octree_lookup_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) .. ' site=75b0db' end
    return nil
  end,
  anim_load = function() return 1 end,
  anim_load_status = function() return 'armed=1' end,
  anim_load_row = function(i)
    counts.anim_load_row = counts.anim_load_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) end
    return nil
  end,
  anim_listeners = function() return 1 end,
  anim_listeners_status = function() return 'armed=1' end,
  anim_listeners_row = function(i)
    counts.anim_listeners_row = counts.anim_listeners_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) end
    return nil
  end,
  anim_clock = function() return 1 end,
  anim_clock_status = function() return 'armed=1' end,
  anim_clock_hold_row = function(i)
    counts.anim_clock_hold_row = counts.anim_clock_hold_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) end
    return nil
  end,
  warp_rng = function() return 1 end,
  warp_rng_status = function() return 'armed=1' end,
  warp_rng_row = function(i)
    counts.warp_rng_row = counts.warp_rng_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) end
    return nil
  end,
  body_pose = function() return 1 end,
  body_pose_status = function() return 'armed=1' end,
  body_pose_row = function(i)
    counts.body_pose_row = counts.body_pose_row + 1
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) .. ' site=greet' end
    return nil
  end,
  path_transforms = function() return 1 end,
  path_transforms_status = function() return 'armed=1' end,
  path_transforms_row = function(i)
    counts.path_transforms_row = counts.path_transforms_row + 1
    if i == -1 then return state.issued end
    if i < state.issued then return 'index=' .. i .. ' tick=' .. (i + 1) end
    return nil
  end,
  runtime_ids = function() return 1 end,
  runtime_ids_status = function() return 'armed=1' end,
  runtime_ids_word = function() return '0000000000000001' end,
  runtime_ids_map_row = function() return 'base=65536' end,
  runtime_ids_caller_row = function(i)
    counts.runtime_ids_caller_row = counts.runtime_ids_caller_row + 1
    if i < 4 then return 'phase=play thread=moveworker route=shared count=' .. (state.issued + i) .. ' frames=abc' .. i end
    return nil
  end,
  world_identities = function() return 1 end,
  travel_determinism = function() return 1 end,
  travel_determinism_status = function() return 'armed=1' end,
  path_budget = function() return 1 end,
  path_budget_status = function() return 'armed=1' end,
  path_determinism = function() return 1 end,
  path_determinism_status = function() return 'armed=1' end,
  serial_pathing = function() return 1 end,
  body_clock = function() return 1 end,
  body_clock_rows = function() return 1 end,
  body_clock_row = function() return nil end,
  render_frames_status = function() return 'fps=0 steps=200 rframes=0' end,
  mpp_notice_rows = function()
    counts.mpp_notice_rows = counts.mpp_notice_rows + 1
    return 'MPP_NOTICE tick=' .. state.issued .. ' slot=1'
  end,
}

package.loadlib = function() return function() return mock_gate end end
X4LAN_SHA256 = {
  digest = function(s)
    counts.lua_sha256 = counts.lua_sha256 + 1
    return string.format('%064x', #s)
  end,
}
X4LAN_FIXED60 = { start = function() return 'fixed' end }
X4LAN_INPUT_MUX_CORE = {
  mux = function()
    return {
      owner = 'mux',
      register = function() end,
      apply = function() return 'INPUTS_1' end,
      proposal = function() return '' end,
    }
  end,
}
X4LAN_CONFIG = {
  native_gate_test = true,
  native_gate_defaults = false,
  native_gate_hash = 'clock',
  native_gate_snapshot_sha = string.rep('a', 64),
  native_gate_clients = 2,
  slot = 'p1',
  test_profile = '45850',
  port = 40000,
  token = string.rep('c', 32),
  native_gate_status_stride = 60,
  native_gate_status_phase = true,
  native_gate_play_mode = true,
  native_gate_desync_record = true,
  native_gate_probe_lazy_parts = 'fast',
  native_gate_world_identities = true,
  native_gate_serial_pathing = true,
  native_gate_path_determinism = 3,
  native_gate_travel_determinism = true,
  native_gate_path_budget = 100,
  native_gate_path_parallel = 7,
  native_gate_path_transforms = 'all+outside',
  native_gate_body_pose = 'sim',
  native_gate_ui_lazy = 'key',
  native_gate_anim_load = 'sync',
  native_gate_anim_clock = 'events',
  native_gate_warp_rng = true,
  native_gate_body_clock = true,
}
""")
    if extra_lua:
        lua.execute(extra_lua)
    lua.execute(PROBE)
    return lua


class PerfWorkstreamATests(unittest.TestCase):
    def test_luajit_syntax_and_zero_banner_clean(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        res = lua.eval('function(src) local fn, err = loadstring(src, "@native_gate_probe.lua"); return fn ~= nil, err end')(PROBE)
        ok, err = res
        self.assertTrue(ok, f'LuaJIT syntax error in native_gate_probe.lua: {err}')

    def test_perf_engine_and_step_breakdown_emit_cleanly_without_2048b_drops(self):
        lua = _make_harness()
        lua.execute("""
for t = 1, 260 do
  state.issued = t
  if t >= 200 then sb_window_tick = 200 end
  update()
end
""")
        lines = list(lua.globals().logs.values())
        self.assertTrue(any('BACKGROUND tick=200 ' in l and 'win_open=100' in l for l in lines))
        self.assertTrue(any('PERF_ENGINE tick=200 pe=on oos_mode=2 m2b_hits=42 lf_hits=99' in l for l in lines))
        sb_lines = [l for l in lines if 'STEP_BREAKDOWN tick=200 ' in l]
        # Emitted exactly once for the tick=200 window (deduplicated across subsequent status ticks).
        self.assertEqual(len(sb_lines), 1)
        for key in ('total_us=12000', 'max_us=18000', 'bcache_us=900', 'path_us=2100', 'move_us=5100',
                    'render_us=300', 'ui_us=2600', 'wait_us=400', 'other_us=1000'):
            self.assertIn(key, sb_lines[0])
        lua.execute("state.active = 0; update()")
        stop_lines = list(lua.globals().logs.values())
        self.assertTrue(any('PERF_ENGINE_STOP pe=on' in l for l in stop_lines))
        self.assertTrue(any('STEP_BREAKDOWN_STOP tick=200 ' in l for l in stop_lines))

    def test_play_mode_release_eliminates_hot_path_log_flood_and_dumps_on_desync(self):
        lua = _make_harness()
        lua.execute("""
for t = 1, 120 do
  state.issued = t
  update()
end
""")
        lines = list(lua.globals().logs.values())
        counts = dict(lua.globals().counts.items())
        # Calm play_mode + release: ZERO live row flood for any deferred ring family!
        for noisy in ('UI_LAZY_ROW', 'ANIM_LOAD_ROW', 'ANIM_CLOCK_HOLD_ROW', 'WARP_RNG_ROW',
                      'BODY_POSE_ROW', 'PATH_TRANSFORMS_ROW'):
            self.assertFalse(any(noisy in l for l in lines), f'unexpected live {noisy} in play_mode/release')
        self.assertEqual(counts['ui_lazy_row'], 0)
        self.assertEqual(counts['anim_load_row'], 0)
        self.assertEqual(counts['anim_clock_hold_row'], 0)
        self.assertEqual(counts['warp_rng_row'], 0)
        self.assertEqual(counts['body_pose_row'], 0)
        # Single SHA-256 + single split_attention_state query + gate.poll('step') fast path (zero full polls on active ticks)!
        self.assertGreaterEqual(counts['poll_step'], 120)
        self.assertEqual(counts['poll_full'], 0, 'expected zero full gate.poll() calls during active ticks')
        self.assertEqual(counts['sha256'], 121, 'expected 1 arm-check + 1 SHA-256 per tick under SPLIT_ATTENTION (no dead full hash)')
        self.assertEqual(counts['satt_state'], 121, 'expected 1 boot + 1 split_attention_state() call per tick')

        # Trigger desync: EVERY deferred native ring tail is dumped automatically!
        lua.execute("X4LAN_SYNCVIEW = { out_first = 115 }; X4LAN_STATUS_ROWS('desync')")
        after = list(lua.globals().logs.values())
        for expected_tag in ('UI_LAZY_ROW', 'ANIM_LOAD_ROW', 'ANIM_CLOCK_HOLD_ROW',
                             'WARP_RNG_ROW', 'BODY_POSE_ROW', 'PATH_TRANSFORMS_ROW'):
            self.assertTrue(
                any(f'DESYNC_RING_TAIL tag={expected_tag} ' in l for l in after),
                f'missing {expected_tag} dump on desync',
            )

    def test_hot_path_microbenchmark_play_mode_release_vs_full(self):
        """Measure per-tick Lua probe wall time & log-line reduction: release (quiet rings) vs full (eager flood)."""
        n_ticks = 300
        # Release play_mode
        lua_rel = _make_harness()
        t0 = time.perf_counter()
        lua_rel.execute(f"for t = 1, {n_ticks} do state.issued = t; update() end")
        rel_ms = (time.perf_counter() - t0) * 1000.0
        rel_lines = len(list(lua_rel.globals().logs.values()))
        rel_ffi = sum(dict(lua_rel.globals().counts.items())[k] for k in (
            'ui_lazy_row', 'anim_load_row', 'anim_clock_hold_row', 'warp_rng_row', 'body_pose_row'))

        # Full eager logging
        lua_full = _make_harness("X4LAN_CONFIG.native_gate_row_detail = 'full'")
        t1 = time.perf_counter()
        lua_full.execute(f"for t = 1, {n_ticks} do state.issued = t; update() end")
        full_ms = (time.perf_counter() - t1) * 1000.0
        full_lines = len(list(lua_full.globals().logs.values()))
        full_ffi = sum(dict(lua_full.globals().counts.items())[k] for k in (
            'ui_lazy_row', 'anim_load_row', 'anim_clock_hold_row', 'warp_rng_row', 'body_pose_row'))

        self.assertEqual(rel_ffi, 0)
        self.assertGreater(full_ffi, n_ticks * 5)
        self.assertLess(rel_lines * 10, full_lines,
                        f'expected >10x log-line reduction (release={rel_lines}, full={full_lines})')
        self.assertLess(rel_ms, full_ms,
                        f'expected release ({rel_ms:.2f} ms) faster than full ({full_ms:.2f} ms)')
        print(
            f'\n[PERF_WS_A BENCH n={n_ticks}] '
            f'release={rel_ms:.2f}ms ({rel_ms * 1000 / n_ticks:.1f}us/tick, {rel_lines} lines, {rel_ffi} ring FFI) vs '
            f'full={full_ms:.2f}ms ({full_ms * 1000 / n_ticks:.1f}us/tick, {full_lines} lines, {full_ffi} ring FFI) '
            f'=> {full_ms / max(rel_ms, 0.001):.2f}x faster, {full_lines / max(rel_lines, 1):.1f}x fewer log lines'
        )


if __name__ == '__main__':
    unittest.main()
