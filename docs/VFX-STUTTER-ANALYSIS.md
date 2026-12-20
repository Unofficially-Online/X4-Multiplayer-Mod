# Long-Range Scan & Graphical Effect Stutter: Root Cause Analysis & Patch Plan

Status: **2 localized root causes fixed in code** (`render_display`, `display_clock`, `scan_long`); **1 Player-2-specific root cause (`U::Player` render-walk omission)** and **unaudited VFX draws** documented with exact X4 9.00 RVAs and patch/verification plans below.

---

## 1. Executive Summary

User report: *"some graphical effects like long range scans stutter quite badly"* (especially noticeable between Player 1 and Player 2).

Investigation across `presentation/ui/scan_long`, `presentation/render/display_clock`, `presentation/render/render_display`, `presentation/render/render_rng`, `presentation/render/render_midstep`, `players/slots/pilot_present`, and historical findings (`RESHAPE/state/lrs-fix-1.md`) identified **five interacting root causes**:

| # | Root Cause | Affects | Status |
|---|---|---|---|
| **1** | `rdisp_display_offset()` collapsed to `0.0` whenever `rdisp_enter()` swapped no pose block or camera (stationary ship / quiet zone), freezing `display_clock` and `scan_long` on every render-only & midstep frame | P1 & P2 — **all** `EffectObject`s (LRS pulse wave, explosions, impacts), `GlowRenderParam`s, main-thread shaders (`g_RenderRealDelta = 0`), and LRS charge ring | **FIXED** (`render_display` C + Rust) |
| **2** | `scan_long::display_now()` ignored `display_clock`'s monotonic, pause-aware `dclk_frame_d` (no monotonic hold, used `gate_step_dt()` during pauses, unclamped offset); `display_clock::calls_set::enter()` also rejected `X4MP_PICTURE=4` helper threads | P1 & P2 — LRS charge ring + helper-thread VFX | **FIXED** (`display_clock` + `scan_long`) |
| **3** | `pilot_present` only swaps `p1`'s upward pointers; `p1` remains in Slot 1's cockpit room view-cache child list, so X4's downward render walk never visits `U::Player::vfunc693/695` (`0x709120`) through Ship `k` when Ship `k` is not culled (and double-draws when Ship 1 is in view) | **Player 2..N only** — LRS charge ring flickers / disappears / double-draws | **Patch plan ready** (needs X4 vtable hook + live 60 fps visual check) |
| **4** | Slow-save step-rate amplification (`15 steps/s` -> `render_midstep` skips ~96% as `behind`) + `s = 1.0` extrapolation ceiling causing a duplicate `still` frame on the next step (`g_RenderRealDelta = 0`) | P1 & P2 (worse on slower client) | Documented; mitigated by perf work + Fix 1/2 |
| **5** | Unaudited X4 draws intentionally left on the step clock (`Engine` slot 843 `0x54ea10`, `Positional/Controllable` `0x751770`, `Zone` `0x8429a0`, `Highway` `0x5fe110`, `UniverseMapBehavior` `0xdc3a00`), plus deliberate step-only layers (`holo_steponly`, `anim_clock` held units) | P1 & P2 — engine trails/flares, station/ship part animations, radar/holo maps | Audit roadmap below |

---

## 2. Detailed Root Cause Breakdown

### Root Cause 1 (FIXED): `rdisp_display_offset()` Collapsed to `0.0` on Stationary / Quiet Frames

- **Call order in `src/native/rust/engine/presentation/render/render_rng/renders_set.rs:49-65`**:
  1. `rdisp_sample()` (`render_display/apply.h:11-74`, Rust `frame_sample.rs:130-157`) computes `rdisp_s_world` (e.g. `0.5` on a midstep/render-only frame in default `extrapolate` mode, or `-0.5` in `interpolate` mode) and sets `rdisp_window = 1`.
  2. `own_predict`, `render_shots`, and `render_foot` read `rdisp_s_world` while `rdisp_window == 1` — so they were **unaffected**.
  3. `rdisp_enter()` (`render_display/camera.h:289-334`, Rust `frame_draw.rs:34-36, 85-106`) immediately clears `rdisp_window = 0` (`camera.h:291`), and whenever no moving object in the camera zone was swapped and the camera transform was identity (`!rdisp_swap_count && !rdisp_cam_open_count`, `camera.h:168-171, 331-334`), clears **`rdisp_open = 0`** and returns `0`.
  4. Immediately **after** `rdisp_enter()`, `dclk_frame_enter()` (`display_clock/times_compute.rs:39`), `scl_ring_enter()` (`scan_long/screens_set.rs:77`), and `pres_render_call()` -> `scl_present_enter()` (`scan_long/screens_set.rs:28`) call `rdisp_display_offset()`.
- **The bug (`render_display/apply.h:6-8`, Rust `frame_sample.rs:10-12`)**:
  ```c
  return rdisp_window || rdisp_open ? rdisp_s_world : 0.0;
  ```
  Because both `rdisp_window == 0` and `rdisp_open == 0` whenever the player stopped to scan in a quiet zone / asteroid field (or whenever `rdisp_armed == 0`), `rdisp_display_offset()` returned **`0.0`** instead of `rdisp_s_world`!
- **Visual impact**:
  - `display_clock` computed `d = t + 0.0 * dt = t` on every render-only and midstep frame (`still++`), and `display_clock/mains_set.rs:49-61` set `g_RenderRealDelta = (d - last) = 0.0f` (`our_zero++`) and froze the main-thread view shader clock (`0x1216770`).
  - Every `U::EffectObject` (the Long-Range Scan expanding pulse wave, ping effects, explosions, weapon impacts), every `XGfx::GlowRenderParam`, every main-thread shader animation, and both players' Long-Range Scan charge rings **froze between simulation steps (stuttering at 15–30 Hz even at 60–120 fps)**.
  - Worse, whenever a single distant ship entered/left motion or the player nudged the mouse intermittently, `rdisp_open` flip-flopped `0 <-> 1`, making `s` jump `0.5 -> 0.0 -> 0.5` (`extrapolate`) or `-0.5 -> 0.0 -> -0.5` (`interpolate`).
- **Fix applied**:
  - `rdisp_display_offset()` / `frame_sample::offset()` now returns `rdisp_s_world` directly throughout slot 10 (`src/native/engine/presentation/render/render_display/apply.h:6-8`, `src/native/rust/engine/presentation/render/render_display/frame_sample.rs:9-12`).
  - `rdisp_leave(entered)` / `frame_draw::leave(entered)` unconditionally clears `rdisp_s_world = 0.0` **before** `if (!entered) return;` (`camera.h:353-357`, `frame_draw.rs:124-128`). Because `render_rng` always invokes `rdisp_leave(entered.displayed)` inside `guard::finally` / `__finally` (even when `entered == 0` or on unwind), `rdisp_display_offset()` stays `0.0` outside slot 10 (e.g. VBI slot 6 `pres_ui_move`) while remaining valid across the entire slot 10 draw even on stationary frames.

---

### Root Cause 2 (FIXED): `scan_long` Bypassed `display_clock`'s Monotonic Clock + Helper-Thread Rejection

- **In `src/native/rust/engine/presentation/ui/scan_long/charge_compute.rs:84-90`**:
  - `display_now(now)` previously computed `now + rdisp_display_offset() * gate_step_dt()` directly with no clamp, no monotonic hold, and fixed `gate_step_dt()` instead of `display_clock`'s measured `frame.dt = t - step_t`.
  - Consequence: during pause (`frame.dt == 0`), the ring still advanced by `offset * gate_step_dt()` and snapped back; during any slight offset decrease (render-only after midstep, clock jitter), `power` stepped backward (`scl_ring_back`) while `display_clock` held monotonically.
- **In `src/native/rust/engine/presentation/render/display_clock/calls_set.rs:18`**:
  - Checked `os::thread_id() != c_api::ui_thread()`, so under `X4MP_PICTURE=4` (`render_rng/early.rs:run_scoped`), where `modules_enter()` and X4's `GameRender::Move` run on a presentation helper thread, every `U::EffectObject` and `XGfx::GlowRenderParam` draw was rejected (`calls++`, `given` unchanged) and fell back to the frozen step time.
- **Fix applied**:
  - `display_clock/times_compute.rs` now tracks `OWNER_THREAD: AtomicU32` (set on `enter()`, cleared on `leave()`) and exports `display_clock::frame_time(step_time: f64) -> Option<f64>`.
  - `display_clock/calls_set.rs` compares `os::thread_id()` against the recorded `owner_thread()` (falling back to `c_api::ui_thread()` if `0`), enabling smooth VFX on both MoveWorker and `X4MP_PICTURE=4` helper threads while still rejecting unrelated threads.
  - `scan_long/charge_compute.rs::display_now(now)` preserves `STATE.offset_test` for C tests, otherwise uses `display_clock::frame_time(now)` when active inside slot 10, and clamps fallback offsets to `[-1.0, 1.0]` when `display_clock` is off.
  - Pure unit tests added in both `display_clock/times_compute.rs` and `scan_long/charge_compute.rs`.

---

### Root Cause 3 (PLAYER 2 SPECIFIC — PATCH PLAN): `U::Player` Render-Walk Flicker on Clients 2..N

Why **Player 2** sees severe Long-Range Scan charge-ring flicker/stutter that **Player 1 does not**:

1. **Downward child-list mismatch (`src/native/engine/players/slots/pilot_present/scope.h:66-108`, matching `RESHAPE/state/lrs-fix-1.md`)**:
   - X4 draws the charge ring ONLY in `0x709120` (`X4_RVA_PLAYER_DRAW_LRS_INDICATOR`), called exclusively from `U::Player::vfunc693` (`0x7099c0`) and `U::Player::vfunc695` (`0x70a490`).
   - X4's render walk (`Positional::vfunc693` `0x751770`) reaches `U::Player` via two paths:
     - **Path (1) — Own ship culled**: `Positional::vfunc693` -> `Ship::vfunc695` (`0x7d4ab0`), which walks `p1`'s **upward** `+0x70` parent chain looking for class-`0x75` ancestor `== this` and (when `0x9fd770 == 0`) calls `p1->vfunc695` (`vtable +0x15b8`) directly. Because `pres_enter()` swaps `p1`'s upward pointers to slot `k`'s room, Path (1) works for Ship `k`.
     - **Path (2) — Own ship NOT culled** (external camera F2/F3, cockpit/monitor/reflection passes, or `0x9fd770 != 0`): `Component::vfunc693` (`0x3e6af0`) walks **downward** through view-cache children (`+0xe0 + A*0x80 + 0x10/+0x18`) from Ship `k` -> cockpit room `k` -> children. Because `pilot_present/scope.h:66` swaps **upward pointers only** (*"its children and the room's children stay"*), `p1` is **absent from Ship `k`'s room's child list** and **remains in Ship 1's room's child list**.
   - **Result on Client `k >= 2`**:
     - Frames where Ship `k` is not culled and Ship 1 is out of view -> **ring is not drawn at all** (blank frame / severe flicker).
     - Frames where Ship `k` is culled and Ship 1 is visible -> **ring is drawn twice** in the same pass.
     - Player 1 is unaffected because `p1` natively resides in Ship 1's room child list.
     - Same fault affects `0x707f20` (other drawing in `U::Player::vfunc695`).
2. **Secondary Player-2 gap under `X4MP_PRES_HOOKS=2` (`src/native/rust/engine/perf/pres_hooks/dispatch.rs:47-87`)**:
   - `PresBinding` captures slot `k`'s ship, room, parent, soft target, and visibility predicates, but does **not** carry or intercept `LRS_CHARGING` (`+0x8a660`), `SCAN_PROGRESS` (`+0x8a678`), `LRS_CHARGE_START` (`0x2f4b6c0`), or `LRS_CHARGE_DURATION` (`0x2f4b6ac`). When `X4MP_PRES_HOOKS=2` is turned on for Client 2's early pictures, the helper thread will see Slot 1's LRS charge state instead of Slot `k`'s unless `PresBinding` + `0x709120` (or `U::Player::vfunc693/695`) is hooked too.
3. **Slot 6 vs. Slot 10 offset asymmetry (minor, non-flicker)**:
   - `pres_ui_move` (VBI slot 6) calls `pres_enter()` -> `scl_present_enter(p1, k, now)` outside slot 10 (`offset = 0.0`, step clock), while `pres_render_call` (VBI slot 10) calls `scl_present_enter` inside slot 10 (now using `display_clock::frame_time(now)`). Because `0x709120` draws in slot 10, the ring now gets the smooth display clock, while slot 6 UI scripts see the exact step power.
4. **Minor telemetry omission**:
   - `scan_long/status_write.rs:85-96` prints `frames/moved/still/back|step_moved/step_still` without `step_back` (already tracked in `STATE.ring.step_back`).

#### Exact Patch Plan for Root Cause 3 (`native_gate_present_player_draw`)

Implement after Wave 2 merges (requires X4 9.00 image pin verification + live 60 fps visual check):

1. **New module**: `src/native/rust/engine/presentation/render/present_player_draw/` (gated by `native_gate_present_player_draw`, default `true` on clients `2..=8`, no-op on client 1).
2. **X4 9.00 vtable hooks** (all 8-byte aligned vtable entries, pinned by SHA-256 of target functions):
   - **Ship vtables** (all 7 ship classes from `ship_sound/types.h` + `render_ahead.h`: `U::Ship` `0x2b84a98`, `ShipXS` `0x2b7d738`, `ShipS` `0x2b7feb8`, `ShipM` `0x2b82440`, `ShipL`, `ShipXL`, `SpaceSuit`):
     - Wrap **slot 693** (`Positional::vfunc693` `0x751770`, offset `693 * 8 = 0x15a8`) and **slot 695** (`Ship::vfunc695` `0x7d4ab0`, offset `695 * 8 = 0x15b8`).
   - **`U::Player` vtable (`0x2b329a8`)**:
     - Wrap **slot 693** (`0x7099c0`, `+0x15a8`) and **slot 695** (`0x70a490`, `+0x15b8`).
3. **Per-pass state (frame thread, active only while `pres_open != 0 && render_rng_in_slot != 0`)**:
   - Track `(pass_ctx: usize, inside_own_ship: bool, player_drawn: bool)` keyed by `param_2` (render context pointer passed to vfunc693/695).
   - When `Ship::vfunc693(this, ctx, ...)` enters for `this == pslots[pres_slot].ship`:
     - Mark `inside_own_ship = true`, `player_drawn = false` for this `ctx`, call original `Ship::vfunc693`.
     - On return, if `!player_drawn` (ship was NOT culled, so Path 1 didn't fire and Path 2 didn't find `p1` in room `k`'s child list), invoke original `U::Player::vfunc695(p1, ctx, ...)` once (matching `Ship::vfunc695` `0x7d4ab0`) and mark `player_drawn = true` (`draws_gate++`).
     - Restore `inside_own_ship = false`.
   - When `U::Player::vfunc693/695(this, ctx, ...)` enters while `pres_open != 0`:
     - If `!inside_own_ship` (visited via Slot 1's cockpit room child list): skip and return (`draws_skipped++`).
     - If `player_drawn` already true for `ctx`: skip duplicate draw (`draws_double++`).
     - Otherwise set `player_drawn = true`, increment `draws_own++`, and call original.
   - Verify via live check that skipping Slot 1's `U::Player` draw does not hide Player 1's pilot figure (Player 1's visible avatar is drawn via `foot_figure` / NPC entity, not `U::Player`).
4. **Follow-up for `X4MP_PRES_HOOKS=2`**:
   - Add `lrs_charging: u8`, `lrs_power: f32`, `lrs_start: f64`, `lrs_duration: f32` to `PresBinding` (populated from `scan_long` at `capture_binding`) and hook `0x709120` when helper-bound.
5. **Verification recipe** (2 clients, 150 ms RTT, both players apart AND players in same view):
   - Record Client 2 at 60 fps while holding secondary fire in LRS mode for 2 s and releasing (both F1 cockpit and F2 external camera); repeat on Client 1 as reference.
   - Assert: ring present in 100% of charge frames, `SCAN_LONG ring=` shows `back=0` and `still` near 0, `DISPLAY_CLOCK` shows `still` near 0 and `our_zero` near 0 while parked stationary, `draws_gate > 0` in F2 / unculled passes, `draws_double == 0`, 0 desyncs.

---

## 3. Root Cause 4: Slow-Save Step Rate & Extrapolation Ceiling

- On heavy saves running at ~15 steps/sec (`KNOWN-ISSUES.md #30`), `render_midstep/worker_join.rs:103` (`adaptive_fits`) skips ~96% of midsteps as `behind` (`PIPELINING.md:190-200`), and `render_frames` has no idle gap between steps -> total FPS drops to 15 fps. That affects the whole picture, not just VFX; ongoing Wave-2 perf work addresses the underlying step time.
- When FPS *is* high (60–120 fps) and a late render-only frame hits the extrapolation ceiling `s = 1.0` (`d = T_N + dt = T_{N+1}`), the very next step frame (`s = 0.0`, `d = T_{N+1}`) draws at the exact same timestamp (`d == last`), causing one `still` frame (`g_RenderRealDelta = 0.0`). This is an inherent boundary of 1-step `gap` + `extrapolate` clamping; `native_gate_render_clock = 'smooth'` / `'best'` smooths across step boundaries once re-enabled from `PARKED_OFF`.

---

## 4. Root Cause 5: Inventory of Other Graphical Effects & Unaudited Draws

Every visual effect class and whether it currently animates smoothly between simulation steps:

| Visual Effect / Layer | Current Clock / Driver | Smooth Between Steps? | Notes / Next Step |
|---|---|---|---|
| **LRS Charge Ring** (`0x709120`) | `scan_long` -> `display_clock::frame_time()` | **Yes (P1)** after Fix 1+2; **Flickers on P2** until Root Cause 3 | Fix 1+2 eliminate stationary freeze & backward jumps; Root Cause 3 fixes P2 unculled-ship flicker |
| **LRS Pulse Wave & Pings** (`U::EffectObject` `0xd79d40`) | `display_clock` (`SITE_EFFECT`) + main-thread shader clock (`0x1216770`) | **Yes** after Fix 1 | Previously froze whenever ship was parked (`rdisp_open == 0`); Fix 1 restores full frame-rate animation |
| **Explosions, Impacts, Sparks** (`U::EffectObject` `0xd79d40`) | `display_clock` (`SITE_EFFECT`) | **Yes** after Fix 1 | Same Fix 1 benefit when camera/zone is stationary |
| **Station / Ship Glows** (`XGfx::GlowRenderParam` `0xf54980`) | `display_clock` (`SITE_GLOW`) | **Yes** after Fix 1 | Same Fix 1 benefit |
| **View Shaders / Upscaler Delta** (`0x1216770`, `g_RenderRealDelta`) | `display_clock` (`mains_set.rs`) | **Yes** after Fix 1 | Previously received `our_zero` (`delta = 0.0`) on stationary frames |
| **Bullets / Projectiles** | `render_shots` (`rshot_sample` reads `rdisp_s_world` before `rdisp_enter`) | **Yes** | Already unaffected by Bug 1; own-ship lead & incoming bend active |
| **Engine Flares / Thruster Plumes** (`Engine` slot 843 `0x54ea10`) | Step clock (`TLS+0x300`) | **No (15–30 Hz)** | Explicitly left unaudited in `display_clock.md:30`. **Audit Priority #1** |
| **Zone Animated Connections** (`Zone` slot 693 `0x8429a0`) | Step clock | **No (15–30 Hz)** | Left unaudited (`display_clock.md:29`). **Audit Priority #2** |
| **Ship / Station Animated Parts & Fades** (`Positional/Controllable` `0x751770`) | Step clock + `anim_clock` | **No (15–30 Hz)** | `anim_clock` (`hold_rules.rs`) intentionally holds weapons, docking bays & production modules during render to prevent client-divergent state transitions |
| **Highways** (`Highway` slot 693 `0x5fe110`) | Step clock | **No (15–30 Hz)** | Left unaudited (`display_clock.md:31`). **Audit Priority #3** |
| **HUD Radar / Minimap Holo** (`holo_steponly`) | Step frames only (floor timer for pause/stalls) | **No (by design)** | `native_gate_holo_steponly = 1` intentionally skips holo queue prep on render-only/midstep frames (~0.40 ms/step savings); `render_radar` still turns the radar camera every frame |
| **Map Behaviors** (`UniverseMapBehavior` `0xdc3a00`) | Step clock (`ui_frames` moves map camera/drag) | **Partial** | Camera/drag smooth via `ui_frames`; map icons/pulse animations step-rate |

### Recommended Audit Order for Remaining Unaudited VFX Draws
1. **`Engine` slot 843 (`0x54ea10`)** — verify whether it writes only render-side thruster ramp/plume parameters (no simulation-shared state); if clean, add `SITE_ENGINE` to `display_clock`.
2. **`Zone` slot 693 (`0x8429a0`)** — check whether `GetConnectionTransform` writes a lock-free pose cache read by simulation passes (similar to `PlayerController::GetTransform` `0xd8a680`); only wrap if purely render-local.
3. **`Highway` slot 693 (`0x5fe110`)** — audit for pure render queue emission; if clean, add to `display_clock`.
