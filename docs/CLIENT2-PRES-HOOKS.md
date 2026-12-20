# Client-2 `PresContext` Read-Hooks (`X4MP_PRES_HOOKS`)

## 1. Problem Statement & M1 Gap

In Milestone M1 (`X4MP_PICTURE_WINDOW=6` + `X4MP_UI_THREAD=5|6` + `X4MP_OWN_UI=2`), Client 1 achieves `win_open = 100%` (`~13.5 ms/step`), while Client 2 stays at `win_open = 0%` (`~18.0 ms/step`). The sole reason is `src/native/rust/engine/presentation/render/render_rng/early.rs`: `freeze()` returns `None` whenever `c_api::presenting_other() != 0`.

Why that guard existed: Client `k >= 2` currently renders inside `pilot_present/scope.h` (`pres_enter`/`pres_leave`), which mutates `slot 1`'s canonical `U::Player` object (`pslot_p1`) and six X4 image-global input/environment regions in place. Opening `pilot_present`'s in-place swap on the presentation pool helper while `MoveWorker` executes simulation slots `4..9` would expose Client `k`'s bytes to simulation and cause immediate lockstep desyncs.

## 2. `cs1` Census Audit (`pilot_present/census.h`)

The live two-client `cs1` hardware-debug-register census (`X4MP_PRES_CENSUS=4`, 10,553 render calls on Client 2, build `634655`, 0 capped / 0 dropped / 0 strays, in sync across 5,777 ticks) watched all **12 swapped fields** across three 4-register sets:

| Set | Slot | Backing | 9.00 Offset / RVA | Width | Semantic Role | `cs1` Sites | `cs1` Hits |
|---|---|---|---:|---:|---|---:|---:|
| 1 | 0 | `Player` | `0x70` (`PRES_PARENT`) | 8 B | Parent / room link | 27 | 1,856,080 |
| 1 | 1 | `Player` | `0x308` (`PRES_VECTOR`) | 24 B | Controlled-object vector `[begin, end, cap]` | 4 | 159,202 |
| 1 | 2 | `Player` | `0x6ab8` (`PRES_POSITION`) | 4 B | Control position tag | 4 | 299,561 |
| 1 | 3 | Image | `0x6b661e8` | 8 B | Environment zone pointer | 0 | 0 |
| 2 | 0 | `Player` | `0x6dd0` (`PRES_TARGET`) | 8 B | Soft target runtime ID | 4 | 52,790 |
| 2 | 1 | `Player` | `0x6aa8` | 8 B | HUD anchor state word | 0 | 0 |
| 2 | 2 | Image | `0x2f4b750` | 8 B | Input rotation state | 0 | 0 |
| 2 | 3 | Image | `0x31be630` | 8 B | Flight coefficients | 0 | 0 |
| 3 | 0 | Image | `0x38f0728` | 8 B | Trigger input bytes | 0 | 0 |
| 3 | 1 | Image | `0x2f4b7d0` | 8 B | Input full-stop state | 0 | 0 |
| 3 | 2 | Image | `0x2f4b828` | 8 B | Input flight-control state | 1 | 9,910 |
| 3 | 3 | `Player` | `0x6c00` | 8 B | Player room / cockpit word | 0 | 0 |
| **Total** | **12** | | | | | **40** | **2,396,999** |

**Key build-mapping finding:** `cs1` ran on hotfix `634655`, where every `.text` RVA in `0x241faf..0x121d161` shifts by **`+0x120` (`+288` bytes)** relative to base `9.00` (`611726`) inside a single `build_table.h` segment (`{0x241fafu, 0x121d161u, 288}`). All 40 instruction sites and all **30 unique enclosing root functions** (after resolving `.pdata` `UNW_FLAG_CHAININFO` split chunks) are 16-byte aligned and cleanly mapped on both `611726` and `634655`.

## 3. Function-Level vs. Mid-Function Coverage Analysis

Resolving all 40 `cs1` instruction sites to their 30 enclosing `.pdata` root functions yields three clean tiers:

1. **Tier 1 — 16 Safe Function-Entry Hooks (`engine/perf/pres_hooks/`, implemented now):**
   - Pure getters, predicates, and `rcx == p1_ptr` component-argument redirectors installed via `x4::patch::CodePage<4096>` + `patch::freeze()` + atomic `patch::swap_block` (exact `perf/own_ui/listeners.rs` fail-closed pattern; `#![no_std]`, `#![forbid(unsafe_code)]`).
   - Covers **20 of 40 distinct read sites**, **1,121,987 / 2,396,999 hits (46.81%)**, including the **#1 hottest site (`0x7d4900`, 25.3%)**, **100% of Set 2 (`0x9fccd0` + `0x9fcd70`, also eliminating stale-target writes to `p1+0x6dd0`)**, and **100% of Set 3 (`0x81bb50`)**.
   - **Zero** entry conflicts with existing gate hooks (`0x81bb50` is vtable-hooked by `pilot_aim`, leaving entry bytes clean after boot pinning).
2. **Tier 2 — 5 Large Renderers With Inlined `Universe::GetPlayer()` (next follow-up via `x4::register_thunk!`):**
   - `0x7d4ab0` (570,499 hits, 23.8%), `0x775e70` (399,940 hits, 16.7%), `0x773980` (162,000 hits, 6.8%), `0x3c9410` (21,969 hits, 0.9%), and `0x779a00` (3,600 hits, 0.15%).
   - Together these 5 functions account for **1,158,008 hits (48.31%)**, bringing combined **Tier 1 + Tier 2 coverage to 2,279,995 / 2,396,999 hits (95.12%)** with only 21 total hooks.
   - Each reads `[g_Universe + 0x230]` once; redirecting that single load on a bound presentation helper thread to `PresBinding::pk_ptr` requires no body reimplementation.
3. **Tier 3 — Remaining 9 Low-Hit Functions (4.88% of hits):**
   - `0x7461c0` (`Positional::GetLocalTransform`, 33,154), `0x3db8a0` (`TransformRelativeTo`, 33,093), `0x3d8cd0` (16,577), `0xdb6770` (`IconColour`, 11,849 — already entry-hooked by `player_colours`), `0xdf2bc0` (10,320), `0x6ba660` (6,915), `0x9859e0` (3,600), `0x77b890` (`RenderZone`, 1,428), and `0x44d680` (`Ship::GetControlEntity`, 68).

## 4. Verified Tier-1 Site Table (`611726` & `634655`)

All 16 Tier-1 entries are 16-byte aligned, have relative-free stolen prologues (`5` or `6` bytes), and are verified by exact 16-byte entry SHA-256 digests on both `611726` (9.00) and `634655`. The 5 Universe-singleton getters whose bytes `12..15` encode the RIP-relative `g_Universe` displacement carry both exact 16-byte digests (`digest_900` and `digest_634`); the other 11 have byte-identical 16-byte entries across both builds.

| # | Name | 9.00 RVA | 634655 RVA | Len | Arity | Sets | `cs1` Hits | 16B Entry Match | 9.00 SHA-256 (prefix) |
|---:|---|---:|---:|---:|---:|---|---:|---|---|
| 0 | `is_camera_or_player_ship` | `0x7d4900` | `0x7d4a20` | 6 | 4 | 1.0 | 605,610 | Identical | `ae81a412cf94e853...` |
| 1 | `get_player_controlled_ship` | `0x9f9250` | `0x9f9370` | 5 | 4 | 1.0, 1.1 | 270,352 | Dual-pinned | `ba4a7d395ff696dc...` / `1dd02a53d31645ba...` |
| 2 | `owned_by_player_or_ship` | `0x6defa0` | `0x6df0c0` | 5 | 4 | 1.0 | 122,350 | Dual-pinned | `5f7266678e24b6e4...` / `e5aaa44e7fd80a21...` |
| 3 | `get_player_soft_target` | `0x9fccd0` | `0x9fcdf0` | 5 | 4 | 2.0 | 31,770 | Dual-pinned | `ee739f6a7212fa1c...` / `92fe886da2c81e0b...` |
| 4 | `get_player_soft_target_obj` | `0x9fcd70` | `0x9fce90` | 5 | 4 | 2.0 | 21,020 | Dual-pinned | `4963da540d366f1b...` / `89ab215dc2a99e9a...` |
| 5 | `entity_forward_controlled` | `0x55b2d0` | `0x55b3f0` | 5 | 5 | 1.1 | 13,156 | Identical | `442a19659fe9096d...` |
| 6 | `should_render_for_player` | `0x3c9370` | `0x3c9490` | 6 | 4 | 1.0 | 13,142 | Identical | `5723b7e76f47f12b...` |
| 7 | `player_is_seated` | `0xd7d2e0` | `0xd7d400` | 6 | 4 | 1.2 | 12,745 | Identical | `f3275e26ce7804c6...` |
| 8 | `entity_controlled_or_parent` | `0x55b370` | `0x55b490` | 5 | 4 | 1.0, 1.1 | 10,802 | Identical | `cc42c0bc351fedee...` |
| 9 | `weapon_aim_indicator` | `0x81bb50` | `0x81bc70` | 6 | 4 | 3.2 | 9,910 | Identical | `e363d747b655be52...` |
| 10 | `walkable_room` | `0x75b5f0` | `0x75b710` | 5 | 4 | 1.0 | 3,600 | Identical | `a4728bd4217fe547...` |
| 11 | `comp_parent_check` | `0x3c91e0` | `0x3c9300` | 5 | 4 | 1.0 | 3,614 | Identical | `cc42c0bc351fedee...` |
| 12 | `get_player_ancestor_58` | `0x9f9680` | `0x9f97a0` | 5 | 4 | 1.0 | 979 | Dual-pinned | `adf4cd237f15f691...` / `536b23a7438b3ae6...` |
| 13 | `comp_ancestor_75` | `0x5554b0` | `0x5555d0` | 5 | 4 | 1.0 | 979 | Identical | `753ac03a05872154...` |
| 14 | `comp_ancestor_58` | `0x51a930` | `0x51aa50` | 5 | 4 | 1.0 | 979 | Identical | `753ac03a05872154...` |
| 15 | `get_player_ancestor_6d33` | `0x9f7c20` | `0x9f7d40` | 5 | 4 | 1.0 | 979 | Identical | `09cd23d78fe8d8bc...` |

## 5. Runtime Modes & Zero-Overhead Fast Path

- **`X4MP_PRES_HOOKS=0` (default OFF):** No hooks installed (`prh_mask=0`). Zero overhead.
- **`X4MP_PRES_HOOKS=1` (shadow-verify):** Installs all 16 hooks atomically; when a thread enters a `PresBinding` alongside `pilot_present`'s scope, compares X4's swapped answer against `PresBinding`'s shadow answer, recording `prh_v_checked` and `prh_v_diffs` (and `pcx_v_checked` / `pcx_v_diffs` in `perf_engine::pres_context`) while returning X4's original value untouched.
- **`X4MP_PRES_HOOKS=2` (active TLS serve):** On any thread with an active `PresBinding` (the Client-2 Presentation Window helper), serves Client 2's pre-captured fields/pointers directly or redirects `rcx` from `p1_ptr` to `pk_ptr`, never mutating `slot 1`. Outside bound helper threads (`MoveWorker` running simulation slots `4..9`), a single atomic `active_count == 0` check bypasses straight to X4's trampoline.

## 6. Coordinator Wiring Snippets

1. **`src/native/rust/engine/perf/mod.rs`:**
   - Add `pub(crate) mod pres_hooks;` (alphabetically between `pose_guard` and `rows`).
   - In `restore()`, add `ok &= pres_hooks::restore();`.
2. **`src/native/rust/engine/perf/rows.rs`:**
   - In `write(row)`, add `if super::pres_hooks::requested() { super::pres_hooks::fields(row); }`.
3. **`src/native/rust/engine/presentation/render/render_rng/early.rs`:**
   - In `freeze(tick, bank)`: replace the unconditional `if c_api::presenting_other() != 0 { return None; }` refusal with:
     ```rust
     if c_api::presenting_other() != 0 && !crate::perf::pres_hooks::active_for_client2() {
         return None;
     }
     ```
   - Before invoking `original(call.object)` inside `run_with` on the pool helper when `call.player >= 2`, enter `pres_hooks::enter_helper(binding)` and release via `pres_hooks::exit_helper()` inside `guard::finally`.
4. **Install trigger:** Call `crate::perf::pres_hooks::install()` once on the frame thread at `tick > 0` alongside `own_ui::arm()` / `background::window` arming (after boot-time pin checks finish).
