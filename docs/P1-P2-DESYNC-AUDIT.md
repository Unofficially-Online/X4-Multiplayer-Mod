# Player 1 vs. Player 2 Desync & Parity Audit (`contrib/ferrite-60hz`)

> **Date:** 2026-12-19  
> **Target tree:** `C:\Users\james\Documents\X4Mods\X4-Multiplayer-60hz` (branch `contrib/ferrite-60hz`, HEAD `af79ea3e0` + active Wave-1/2 M1/M2 working-tree changes)  
> **Evidence sources:** `RESHAPE/KNOWN-ISSUES.md`, `RESHAPE/state/{desync-motion,desync-live,desync-replay,bug-plotcourse,bug-joinerui,bug-dockstore,bug-research,bug-mapvision,bug-stationaudio,bug-doorblock,copy-audit,owncompany-ledger,p1-scope,rel-p6,parity}.md`, `X4-Multiplayer-60hz/.local/runs/*`, and direct source audit of C/Rust/Lua/Python lockstep & 60 Hz subsystems.

---

## Executive Summary

"Issues between Player 1 and Player 2 with mod desyncs" break down into **four distinct buckets**:

1. **Ready-to-cherry-pick P5/P6/P7 bugfix branches already solved & proven in git (NOT YET on `contrib/ferrite-60hz`):**
   - `contrib/ferrite-60hz` branched off `792c7ceab` (before the P5b / P6 cuts), so it is missing **39 commits on `contrib/ferrite-rel-p6`** plus **6 specialized P2 fix branches** (`bug-plotcourse-4`, `bug-research-unlock`, `owncompany` CP2, `bug-livestream`, `doors2`, `p1-scope-c2`).
   - Cherry-picking P5b + P6 + `bug-plotcourse-4` + `bug-research-unlock` immediately closes **11+ live Player-2 failures** (station plans, station docking, bought-ship pilot/Patrol, plot-course/autopilot on Continue, failed-order `X`, paid build plots, research unlocks during play, bulk station-plan queue stalls).
2. **Active, unfixed simulation desyncs (true P1-vs-P2 lockstep splits):**
   - **#1 (Top live desync):** **Miner / Asteroid Field Creation Race** (`KNOWN-ISSUES #2`, `desync-motion-15`) — splits 100% independent of job-thread count (`18v30` 4/4, `18v18` 2/2, `30v30` 3/5). Earliest measured divergence (`dmE1` step 236): `ResourceObjectField::vfunc21` spawns asteroid `rt 15b52c` with a different created-ID ordinal and `~1.3 km` position offset because `Field::vfunc10` (`Region::Move`) drains a **pointer-keyed `std::multimap` (keyed by cell-zone memory address)** and AI field searches pick different store records.
   - **#2:** **Intermittent Resync-Hold Step-1 Split (1 of 9 on continued saves)** (`KNOWN-ISSUES #36`, `resync-hold-1`) & **Step 8,535 Research-Test Desync** (`KNOWN-ISSUES #34`).
   - **#3:** **Out-of-Sync Cascade Stops & Unmatched UI Actions** (`KNOWN-ISSUES #4`, `desync-live.md` `session-live-2`): once apart, `UI_REF_MISMATCH` (`ui_replay`) refuses P1/P2 orders and `pilot_native/pass.h` raises fatal stop `155` (`stock_controller_changed`) on P2's client when P1 walks into a seat/suit.
   - **#4:** **Own-Companies Structural Parity & Desync Surface (`owncompany-ledger.md`)**: ~3,900 `faction.player` / `isplayerowned` / `g_PlayerFaction` sites cause P2's ships, stations, missions, and research to diverge from P1 (14 broken features; 3 structural engine choke points CP1/CP2/CP3 identified).
3. **New 60 Hz / M0 / M1 / M2 Client-1 vs. Client-2 Hazards (direct code audit of `X4-Multiplayer-60hz`):**
   - **`X4MP_PRES_HOOKS=2` (`perf/pres_hooks/dispatch.rs` + `mid.rs` + `render_rng/early.rs`)** has **5 concrete Client-2 defects & concurrency risks** when unlocking the Presentation Window for Client 2 (reads unswapped P1 `INPUT_FLIGHT_CONTROL`, hardcodes `p1_ship_player_owned: false`, breaks `F2`/`F3` external camera, TOCTOU race in `M5 StandingPosCmp`, 5 unhooked `cs1` read sites + `paimp_enter` thread-ID skip).
   - **`X4LS_RATE_60HZ=1` (`lookahead_max=12`, `pilot_max=14`)** leaves **`native_gate_own_predict_horizon` capped at 10**, **`adapt_fwd_top` initialized to `GATE_LOOKAHEAD_MAX` (8)** until `NGFWDW` arrives (disabling forwarding when `k >= 8`), and **`native_gate_player_orders_delay` default `3 < max+1 = 13`** (`native_gate_probe.lua:122`, safe in play sessions only because `native_gate_player_orders` is excluded from adaptive play, but trips any scripted test enabling both).
   - **M0 (`1e8a4d454`), `X4MP_PIN_STRIDE=8`, `X4MP_CHECK_STRIDE=8`, `X4MP_BANK_PAR=1`, `X4MP_SPREAD_SKIP`, `X4MP_UI_THREAD=5|6`, `X4MP_OWN_UI=2`, `decimal_round.rs`:** Audited clean for Client-1/Client-2 lockstep safety (with minor notes below on `X4MP_SIM_BYPASS=2` and `X4MP_UI_THREAD` Client-2 fallback).
4. **Recent `.local/runs` Desync Check (`20261219-152902` & `20261219-155051`):**
   - Both runs in `X4-Multiplayer-60hz/.local/runs/` showed `DESYNC tick=120`, **NOT** from an organic mod bug: `DIGEST_PARTS` diff confirms every real part (`sample`, `pilot`, `identity`, `rid`, `motion`, `navmesh`, `input`, `world`) was byte-identical; Client 2 carried `test=cb0da430bf1f5b3c` (synthetic test desync injector for manual `/resync` testing). The latest run `20261219-161611` (`lookahead=12`, `pilot_delay=6`, `tick_hz=25`) ran in sync with **0 mismatches** to tick 3,500.

---

## Part 1: Ready-to-Cherry-Pick Bugfix Branches Missing From `contrib/ferrite-60hz`

`contrib/ferrite-60hz` diverged from the release line at `792c7ceab` (early P5). The following **already-written and proven** fixes sit on sibling branches in the same git repository and can be cherry-picked cleanly:

| Priority | Branch / Commit(s) | Scope | Player-1 vs. Player-2 Issue Fixed | Proof Status |
|---:|---|---|---|---|
| **P0** | `contrib/ferrite-patch2-p5` (`82ebf7a2a`, `b92df0c43`, `b827156a6`, `258bbe8fd`, `8f716cb3d`, `86766f913`, `eca2e8082`) | MD / Python / Tests (no DLL) | **#11** P2 station plan edits never applied (build-storage manager missing); **#13** host/NPC ships stuck docking at P2's station (missing defence officer/engineer); **#14** P2 bought ships missing pilot & undocking on NPC Patrol instead of Wait. | **PROVEN** in sync on owner's save (`dk0`/`dk1`, `bp0`/`bp1`, `bw1`, `planedit`) |
| **P0** | `contrib/ferrite-bug-plotcourse-4` (`6bac9ffed`) | Lua only (`native_gate_probe.lua`) | **#21** Player 2 Plot Course & Shift+A autopilot broken on continued saves: `SAVE_OWNERS` restored `md.Guidance`'s `GuidanceMission` cue as owned by slot 1, so `mpp_active_own` refused every P2 course (`guidance=0/4`). Fix leaves `guidance` unowned on restore. | **FIX WRITTEN + UNIT TESTED** (`p4c` live proof running) |
| **P0** | `contrib/ferrite-rel-p6` (`077cb2279`..`7ab4410df`, esp. `f412bc389`, `907d7ecb5`) | Engine (C+Rust) + Lua | **#33** Clicking `X` to remove a FAILED order/behaviour (`RemoveOrderFailure` `0x1fead0`, `RemoveDefaultOrderFailure` `0x1fe820`) was `UI_GUARD_REFUSED` for all players. Added to queue replay family (`covered=132`, `UIREP_PAGE 0x2000`). | **PROVEN** (`f7a`, in sync 1..1673) |
| **P0** | `contrib/ferrite-rel-p6` (`72beb9826`..`3d8177212`, `d6e597787`) | Engine (C+Rust) + Relay | **#32** Station-plan bulk lane + plan record v2: eliminates 252-action UI replay queue backlog behind a 129-module confirm (`124 -> 14` steps; subsequent P2 orders wait `5` steps instead of `50`), eliminating "actions not arriving / autopilot refused" stalls. | **PROVEN** on owner's save, in sync |
| **P1** | `contrib/ferrite-copy-audit` (`006858895`, in `rel-p6` as `258da1551`) | MD / Python / Tests (no DLL) | Copied P2 stations had **unpaid build plots** (charging P2 full plot cost on edit; causing coop police "illegal plot" rep loss), missing officers, and weaker manager/pilot skills than P1. | **PROVEN** (`ca1`, in sync 3,600) |
| **P1** | `contrib/ferrite-bug-research-unlock` (`f016670ab`, `ce8d5384f`) | Lua / MD / Python (no DLL) | **#12 (open half)** Research unlocked *during* play (Timelines ships, Cypher, Xenon equipment, Diplomacy Embassy, Xenon crisis) never reached P2's company; `KIT_KNOWN` also leaked P1's earned researches. | **FIX WRITTEN** (`rsC` control reproduced; `rsF` queued) |
| **P1** | `contrib/ferrite-rel-p6` (`82a911ff8`..`c7f725eb9`) | Launcher / Python | **#5, #6, #7, #9** Resync race stuck in "saving", 128 MB log re-read, and fast resync prep (`132 s -> 102–109 s`). | **PROVEN** (`rqF1`/`rqF2`, 4 resyncs held) |
| **P2** | `contrib/ferrite-owncompany` (`ec8775a7b`..`4edcab447`) | Engine (`mission_owners/ai.h`) | **CP2 (#19)** Runs AI frames of P2+'s unseated ships/stations in slot `k`'s faction scope (fixes blacklists, fight rules, restock, trader logic, docking queue, mining). Currently behind off-switch pending live proof. | **FIX WRITTEN**, live test pending |
| **P2** | `contrib/ferrite-bug-livestream` (`54d243cc5`, `87b524091`) | Engine (`md_presentation`, `mission_owners`) | **#22** Live-stream banner and muffled sound leak onto the other player's client. | **FIX WRITTEN**, build pending |
| **P2** | `contrib/ferrite-doors2` (`a1acaee08`..`552f50929`) | Engine (`pilot_foot_doors/listen.h`) | **#26** Station doors stay in state `1` (opening) forever for P2+ because `ActivationStateListener` slots 569/570 (`0x116db00`/`0x116dc00`) only update `Universe+0x230` (P1's player). | **FIX WRITTEN**, build `dd1c` pending |
| **P2** | `contrib/ferrite-p1-scope-c2` (`b2bd4be0c`..`56f03f5cd`) | Engine (`pilot_present/present.h`) | Unified `present(k)` guard & `PRESENT_LEAK` detector across 10/15 presentation roots (`character`, `mission`, `research`, `scan`, `eye`, `foot`, `known`), preventing silent P2 presentation leaks into simulation. | **FIX WRITTEN**, build `p1c` pending |

---

## Part 2: Ranked Active / Unfixed Player 1 vs. Player 2 Desync Root Causes

### Rank 1 (CRITICAL — Active Lockstep Desync): Asteroid-Field Creation Order Race ("Miner Desync", `KNOWN-ISSUES #2`)

- **Evidence:** `RESHAPE/state/desync-motion.md` (`desync-motion-14`/`15`), `dmE1`, `dmS1`, `dmS2`, `dmQ1`, `dmQ2`, `dmK1`, `dmF3`, `g33`/`g33r2`.
- **Repro rate:** Splits **independent of thread count** (`18v30`: 4/4; `18v18`: 2/2; `30v30`: 3/5; `contrib/ferrite-samethreads` ruled out thread-count equalization as a cure).
- **Root cause (measured in `dmE1` event/damage rings):**
  1. Earlier splits appeared at step 259 (`DIGEST_PARTS rid` first, then miner `7ca88`/`7cb5c` motion & cargo full/loop divergence in `mining.collect.ship.medium`).
  2. Re-reading `dmE1` proved the earliest divergence is at **step 236** in asteroid zone `7a5a7` (sector `7a57b`): `ResourceObjectField::vfunc21` -> `ComponentFactory::Create` spawns asteroid `rt 15b52c` on both PCs, but with **different created IDs** (`8000ec804d064d95` host vs `8000ecbd09eb9864` joiner) and **~1.3 km position offset** (`(-26779, 1998, -24417)` vs `(-27603, 2052, -23374)`).
  3. Because `world`/`motion` digests do not hash asteroids, the split stays invisible until bullets fire at different target positions at step 258/259 (`RID` digest splits) and miners collect different yields (`g33` step 6496, `dmQ4c` step 10827).
  4. **Atlas root-cause candidate (`desync-motion-15`):** `Field::vfunc10` (`Region::Move`) drains each field's pending `std::multimap` **keyed by cell-zone heap pointer address** -> `vfunc21`, and AI searches `0xeedbe0` / `0xeee270` (`FindRegionObjectWithYield`) pick store records whose order depends on allocator addresses / `region_camera/fill.h` timing.
  5. **Secondary contributor in same family (`desync-motion-12`):** Even with `breakup_rng.h` keying Asteroid/MiningNode vfunc 960 RNG draws, `Destructible::vfunc960` (`0x524140`) builds the fragment list; if piece order differs across PCs, sequential `Random::U32` ware-share assignment diverges.
- **Concrete surgical fix:**
  1. Finish `dmdiag5` (`X`/`P`/`S`/`E`/`R` ring rows on `contrib/ferrite-miner-diag5-p5`) to confirm whether `Field::vfunc10`'s pending-tree drain or `FindRegionObjectWithYield` (`0xeee270`) produces the step-236 order difference.
  2. Sort `Field::vfunc10`'s pending creation batch by **portable `(sector_key, cell_coord)`** (instead of raw cell-zone pointer address) before invoking `ResourceObjectField::vfunc21`, matching the proven `gravidar_wide` portable-order pattern.
  3. In `determinism/random/breakup_rng.h`, sort the fragment list by portable/runtime creation order before `Asteroid::vfunc960` distributes ware shares.

---

### Rank 2 (CRITICAL — Active Lockstep Desync): Intermittent Step-1 Resync Split (`KNOWN-ISSUES #36`, `resync-hold-1`) & Mid-Game Step-8,535 Split (`#34`)

- **Evidence:** `RESHAPE/MAINLOG.md:8867` (`rqB1`: 1 of 9 resyncs on owner's save split at step 1 despite identical prepared save packages; subsequent forced resync held); `RESHAPE/state/bug-joinerui.md:67-68` (`hs1`: in sync 1..8534 on P5, real split at step 8535 after P2 started research).
- **Root cause:**
  - While P5's `fd35041cb` fixed the deterministic step-1 view-site runtime-ID leak (`KNOWN-ISSUES #1`), an intermittent 1-in-9 residual step-1 split remains on in-place reload (`rqB1`). Likely culprit: a residual lazy/presentation object created between load completion and step-1 gate arm, or un-reset static state across in-place reload (note: radar clock reset `241cd56fc` was reverted in `cdec5f2b8`, and `gravidar_wide` / `world_identity` caches must verify epoch/generation resets across in-place loads).
  - Step-8,535 split (`hs1`) has not yet been diffed from `20261219-131302-desync-step8535` on the master.
- **Concrete surgical fix:**
  1. Run `tools/dev/desync_explain.py` on `rqB1` (step 1) and `hs1` (`20261219-131302-desync-step8535`) to classify `DIGEST_PARTS` (`rid` vs `motion` vs `world` vs `pilot`).
  2. Audit every static cache introduced in M0/P5 (including `gwide_rec_cache` / `gwide_sector_cache` in `gravidar_wide/entries.h`) to ensure full zeroing in `*_reset()` / `*_arm()` on in-place reload.

---

### Rank 3 (HIGH — Desync Cascade & P2-Only Fatal Disconnect): Out-of-Sync `pilot_native` Stop `155` & ID-Coupled UI Replay (`KNOWN-ISSUES #4`, `desync-live.md`)

- **Evidence:** `RESHAPE/state/desync-live.md:37-49` (`session-live-2`, `g33r2`): after diverging at step 8,763, Client 2 suffered fatal `STOP reason=155` (`pilot=stock_controller_changed`) at tick 37,068 when Player 1 walked into a seat/suit while Player 2 was idle; Client 1 continued playing alone. Also `KNOWN-ISSUES #4`: once out of sync, `ui_replay/apply.h` refuses host/joiner order actions with `UI_REF_MISMATCH` (29/69 host orders refused in `bug-joinerui-1`).
- **Root cause:**
  - Only `ui_replay/apply.h` (`164 ui_ref_mismatch`) checks `uirep_split.apart`; `pilot_native/pass.h:78-81` (`pnat_check` -> `pnat_fail_changed` -> stop `155`) and the other 9 `pilot_stop_reason` codes unconditionally terminate Client 2's session even when the session is already flagged `apart` waiting for `/resync`.
  - UI replay resolves targets solely by runtime/created ID, so any 1-ID offset causes cascading order loss between P1 and P2.
- **Concrete surgical fix:**
  1. Gate non-fatal `pilot_native` consistency stops (`155 stock_controller_changed`) behind the `apart` flag (`uirep_split.apart`) so Client 2 stays alive until the host triggers `/resync` instead of dropping out of the session.
  2. Add a secondary ID-free fallback key (e.g. `(owner_company, macro_hash, ship_id_code)` / station name) in `ui_replay` target resolution when `apart` is active (already proposed in `KNOWN-ISSUES #4`).

---

### Rank 4 (HIGH — P1 vs. P2 Structural Divergence in Own-Companies Mode): `faction.player` / `isplayerowned` Asymmetry (`owncompany-ledger.md`, `KNOWN-ISSUES #3, #15, #16, #17, #19, #23, #35`)

- **Evidence:** `RESHAPE/state/owncompany-ledger.md` (measured 3,900 sites across MD/AI/Lua/Engine; 14 features broken for P2+, 4 unknown) + `KNOWN-ISSUES.md` rows `#3, #15, #16, #17, #19, #23, #35`.
- **Key active P1-vs-P2 gaps:**
  1. **Unseated P2 ships run NPC AI (`#19`, ledger #4/#6/#11/#19/#20/#21/#28):** `mission_owners/ai.h` only enters slot `k`'s faction scope for `k`'s player entity and seated ship; all other P2 ships ignore blacklists, fight rules, restock settings, and trade rules. **Fix:** land & prove **CP2** (`contrib/ferrite-owncompany`, `ec8775a7b`).
  2. **Folded `faction.player` constant in MD/AI (`#19`, ledger #9/#12/#15/#22/#27):** `ExprParser_IsFoldableOperand` (`0xca3530`) + `EvaluateKeywordProperty` (`0xcd64b5`) fold `faction.player` to P1's faction at script load, handing P2's mission/story ship & station rewards to P1. **Fix:** **CP1** un-fold reading the **simulation scope's own cell** (NEVER the UI-swapped `g_PlayerFaction` global, which would cause an immediate P1/P2 desync!).
  3. **Outside-scope `U::IsPlayerOwned` (`0xf08b0`) / `0xcf3fde` (`#19`, ledger #18):** Police scans, retaliation, Kha'ak/crisis targeting ignore P2. **Fix:** **CP3** ("any player company" outside scopes; scope's company inside scopes).
  4. **Map vision cross-company leak (`#16`, `bug-mapvision.md`):** Scouts now reveal for P2, but explored sectors still leak to the other company's map (`reveals1_other`/`reveals2_other` fail due to `answers_resolve` "either" rule and unexplained X4 slot-129 credit tracked by `mv7` `space_x4`).
  5. **P2 spacesuit spawns ~84 km from ship (`#35`):** Observed twice on owner's save in `resync-prep-4`; unanalyzed (suspect: suit launch transform reading P1's zone/ship origin or stale `pilot_slots` ship position).
  6. **Continue missions restore off-by-one (`#3`, `bug-plotcourse.md:19-20`):** `CONTINUE_MISSIONS_FAILED saved=14 found=13 wrong=12:1:2,13:2:1,14:1:nil` — positional index shift causes missions to restore with swapped P1/P2 owners after every load.
  7. **Station audio leak (`#23`, `bug-stationaudio.md`):** 25 emitter-less 2D sound calls (e.g. `0x710ad0` from stand-up `0x716e20`) play on P1 when P2 acts at a station because P1 has no sound-source stub (`pilot_present` only hooks clients 2..N).
  8. **Docked ship storage (`#15`, `bug-dockstore.md`) & P2 order failures (`bug-joinerui.md:11-13`):** `PutShipIntoStorage`/`RequestShipFromInternalStorage2` are not in `uibuild_scoped_names` (run in slot 1's scope), and X4 appears to record `<failed>` order entries only for `faction.player`.

---

## Part 3: Audit of New 60 Hz / M0 / M1 / M2 Changes for P1-vs-P2 Desync Hazards

Every new optimization in `contrib/ferrite-60hz` and its working tree was audited directly at source level:

### 3.1 `X4MP_PRES_HOOKS=2` + `X4MP_PICTURE_WINDOW=6` (Client-2 Presentation Window) — **HIGH RISK (5 Concrete Client-2 Defects)**

Files audited: `src/native/rust/engine/perf/pres_hooks/{mod,dispatch,mid}.rs`, `src/native/rust/engine/presentation/render/render_rng/{early,renders_set,c_api}.rs`.

When `X4MP_PRES_HOOKS=2` enables `early::freeze()` for Client 2 (`presenting_other() != 0`), Client 2's `GameRender::Move` runs on the background pool helper **concurrently with `MoveWorker` executing simulation slots `4..9`** without entering `pilot_present/scope.h`:

1. **Bug — Client 2 reads Player 1's `INPUT_FLIGHT_CONTROL` (`dispatch.rs:380-381`):**
   ```rust
   let input_flight_control =
       image::read_global::<u8>(&player_controller::global::INPUT_FLIGHT_CONTROL).unwrap_or(0);
   ```
   `capture_binding()` runs at slot 3's bank swap when `pilot_present`'s scope is **closed**, so `0x2f4b828` holds **Player 1's** byte, not Client 2's (`pslots[k]` / `pres_saved`). This corrupts `0x81bb50` (`Weapon::AimIndicatorWanted`) for Client 2 whenever P1 and P2 differ in flight-control mode.
2. **Bug — `p1_ship_player_owned` hardcoded `false` (`dispatch.rs:390`):**
   In coop mode (or whenever P1's ship belongs to the same faction), `eval_predicate` for `0x6defa0` (`owned_by_player_or_ship`) unconditionally returns `0` for P1's occupied ship on Client 2 instead of querying faction ownership.
3. **Bug — External camera (`F2`/`F3`) broken on Client 2 (`dispatch.rs:400-401`):**
   `show_own_exterior` and `show_own_interior` are hardcoded to `!is_seated` (`standing`), ignoring X4's actual camera exterior/interior predicates (`0x9fd770` / `0x9fd710`), hiding Client 2's ship hull in external camera.
4. **Concurrency Hazard — TOCTOU race in `M5` (`mid.rs:132-143`, `dispatch.rs:569-580`, `612-625`):**
   `mid_standing_pos_cmp_hook` (`0x77a335`) reads `[p1 + 0x6ab8]` on the pool helper to synthesize an `eax` value that makes the immediately following `cmp [rcx + 0x6ab8], eax` produce Client 2's equality result. Because `MoveWorker` is executing simulation slots `4..9` concurrently, if Player 1 sits down or stands up between the hook read and X4's `cmp`, Client 2 gets an inverted branch.
5. **Coverage Gap — 5 unhooked `cs1` read sites (2.09% of hits) + `ui_thread` display-scope skips:**
   - Sites in `0x3d8cd0` (16,577 hits), `0xdb6770` (`IconColour`, 11,849 hits), `0x9859e0` (3,600 hits), `0x77b890` (`RenderZone`, 1,428 hits), and `0x44d680` (`Ship::GetControlEntity`, 68 hits) still read live `p1` (`slot 1`) memory on the pool helper while `MoveWorker` mutates `p1` in slots `4..9`.
   - Inside `renders_set::scoped()` (`early.rs:205`), `paimp_enter()` (`pilot_aim_present/frame.h:16`) checks `GetCurrentThreadId() != ui_thread`, so it silently returns `0` on the pool helper — dropping Client 2's presented aim indicators.
- **Lockstep Verdict:** Does **not** mutate `p1` (so zero direct simulation-write corruption by `pres_hooks` itself), **but** produces Client-2 visual/HUD corruption and unsynchronized concurrent reads of `p1` during slots `4..9`. **Keep `X4MP_PRES_HOOKS=0` (default) until all 5 defects are fixed and Mode 1 `prh_v_diffs == 0` is proven on a live 2-client run (seated, external camera, on-foot, coop, own-companies).**

---

### 3.2 `X4LS_RATE_60HZ=1` (`lookahead_max = 12`, `pilot_max = 14`) — **MEDIUM RISK (3 Asymmetric Cap / Config Mismatches)**

Files audited: `src/lockstep/launcher/session.py:344-535`, `tools/dev/native_gate_probe.lua:108-140, 12189`, `tools/dev/native_gate_adaptive.py`, `src/native/engine/core/net/adaptive.h`, `src/native/rust/engine/core/net/adaptive/{types,permits_decode,protocol_arm,lua_export}.rs`, `src/native/engine/core/net/wire/types.h`.

1. **Ring-buffer capacity check (SAFE):** `GATE_FORWARD_MAX = 16u` (`core/net/wire/types.h:14`), `LOOKAHEAD_RING = 17` (`FORWARD_MAX + 1`), `ADAPT_FWD_RING = 32`, `PILOT_DELAY_MAX = 30`. So `kmax = 12` (`lag <= 13`, `pilot <= 14`) **fits cleanly** inside all C and Rust permit/report/run/confirm rings — **no ring overflow**.
2. **`native_gate_player_orders_delay < lookahead_max + 1` (`native_gate_probe.lua:121-123`):**
   - `assert((cfg.native_gate_player_orders_delay or 3) >= max + 1)` **fails** whenever `native_gate_player_orders = true` is combined with `native_gate_lookahead_max = 12` (default `3 < 13`, and even old `9 < 13`).
   - **In real play sessions:** SAFE today because `FIXED_WINDOW_KEYS` (`session.py:440`) excludes `native_gate_player_orders` from adaptive sessions (real play carries orders via UI replay, not the legacy scripted orders adapter).
   - **Hazard:** Any test overlay that sets `native_gate_player_orders = true` + `native_gate_lookahead = 'adaptive'` under `X4LS_RATE_60HZ=1` will abort at boot unless `native_gate_player_orders_delay >= 13`.
3. **Relay forwarding window startup floor (`adaptive.h:62, 88`, `adaptive/types.rs:36`):**
   - `adapt_fwd_top` / `FWD_TOP_FIRST` is initialized to `GATE_LOOKAHEAD_MAX` (**8**), NOT `adapt_kmax` (12).
   - At 60 Hz over 150 ms RTT (`k = 10`), `adapt_fwd_window()` computes `k < adapt_fwd_top ? adapt_fwd_top - k : 0` = **`0`** until the relay sends `NGFWDW` widening `adapt_fwd_top` up to `GATE_FORWARD_MAX` (16).
   - **Fix:** Initialize `adapt_fwd_top = max(GATE_LOOKAHEAD_MAX, adapt_kmax)` (or ensure `NGFWDW` is always negotiated at tick 0 before plan commit).
4. **Own-ship prediction horizon clamped below 60 Hz pilot delay (`native_gate_defaults.lua:1086`, `session.py:347-348`):**
   - `ADAPTIVE_PILOT_MAX_60HZ = 14`, while `native_gate_own_predict_horizon` still defaults to **`10`** ticks. When `pilot_delay` rises to `11..14`, local ship prediction falls 1–4 ticks behind real input latency (display-only feel degradation, not a desync).
   - **Fix:** Raise `native_gate_own_predict_horizon` to `14` in `session.py::adaptive_tail()` when `X4LS_RATE_60HZ=1`.

---

### 3.3 `X4MP_SIM_BYPASS=2` (`perf/m2_bypasses/`) — **HIGH DESYNC HAZARD IF ENABLED WITHOUT MODE-1 PROOF**

- File audited: `src/native/rust/engine/perf/m2_bypasses/{mod,dispatch}.rs` (default OFF: `X4MP_SIM_BYPASS=0`).
- Intercepts **simulation** functions (`U::Weapon::Move` `0x8132d0`, `U::Bullet::UpdateFlight` `0xd4f240`, `U::Positional::Move` `0x748120`) and skips X4's body in Mode 2.
- **Desync risk:** If `bullet_bypass_eligible` (`next_test_time > game_time`) skips any subtle position integration, lifetime check, or `bullet_cadence` side effect — OR if `weapon_bypass_eligible` / `positional_bypass_eligible` misinterprets `state_68 != 0` — one client could diverge on bullet expiry/hit or weapon cooldown (directly touching the Rank-1 bullet/miner desync family!).
- **Safeguard:** Keep default OFF (`X4MP_SIM_BYPASS=0`); require `m2b_v_diffs == 0` in Mode 1 across a full 15-minute 2-client battle/miner run before ever testing Mode 2 in multiplayer.

---

### 3.4 Audited & Confirmed Lockstep-Safe (M0 / M1 / 60 Hz Switches)

| Feature / Switch | Files Audited | Verdict | Notes |
|---|---|---|---|
| `X4MP_BANK_PAR=1` | `perf/bank_writer/mod.rs` (`01ed5a5c6`..`4e9241a47`) | **SAFE** | Disjoint zone-child subtrees, frame-thread ref-count/free after join, `SETTLE_TICKS = 2` bypasses load/resync/join, refuses to arm on unmapped RVAs. |
| `X4MP_PIN_STRIDE=8` | `core/gate/pins_turn.rs` (`1425554dc`, `0823e6146`) | **SAFE** | Read-only code-byte integrity checks; failure flags remain checked every tick; zero simulation mutation. |
| `X4MP_CHECK_STRIDE=8` | `core/gate/checks_tick.rs`, `tick_body.h` (`cc32c3199`, `1e8a4d454`) | **SAFE** | `work_only()` executes all working rows (`sclock_tick`, `laud_frame`, `fpcx_cut_guard`, `hown_sweep`, `brk_tick`, `fpenv_tick`, 7 no-stop checks, `cplay_keep_frame`, `areaj_release`) on every step. |
| `X4MP_SPREAD_SKIP` | `session/world_hash/rows_skip.rs` (`edcc992f0`) | **SAFE** | Skips lookups only for runtime IDs already absent (X4 never reuses runtime IDs); `verify` mode cross-checks `0` mismatches. |
| `X4MP_UI_THREAD=5\|6` + `X4MP_OWN_UI=2` | `ui_replay/ui_thread/{mod,worker}.rs`, `perf/own_ui/mod.rs` | **SAFE (P1 only)** | `ui_thread::launch()` explicitly refuses offload when `presenting_other() != 0` (Client 2 stays serial on MoveWorker so `pilot_present`'s in-place swap never runs off MoveWorker). `own_ui::prefetch()` runs on MoveWorker while helper is idle. |
| M0 `1e8a4d454` (`gravidar_wide`, `world_created`, `world_identity`, lazy `DIGEST_PARTS`) | `gravidar_wide/{entries,order,plans}.h`, `world_created/frame_resolve.rs`, `world_identity/keys_compute.rs`, `native_gate_probe.lua` | **SAFE (1 hygiene note)** | `gwide_rec_cache` / `gwide_sector_cache` run serially on `MoveWorker` under Gravidar ready lock and re-validate every hit via `gwide_record_holds`; `SAVED_FRONT` checks `(epoch, count, table)` and only caches sealed saved IDs; lazy `DIGEST_PARTS` does not alter the wire hash. **Hygiene:** zero `gwide_rec_cache` / `gwide_sector_cache` inside `gwide_plan_flush()` for clean in-place reloads. |
| `portable_decimal.c` / `decimal_round.rs` (`u128` fast path) | `portable_decimal.c`, `decimal_round.rs` | **SAFE** | Max shift `m_bits + extra <= 64 + 53 + 3 = 120 < 128`; `m * t < 10^38 < 2^128`; unit-tested bit-for-bit identical against multi-limb path. |
| `path_parallel` `X4MP_OWN_PATH=2` | `path_parallel/walk_finish.rs` | **SAFE** | `priority_slot` stays within `0..=largest` and only reorders independent root groups. |

---

## Part 4: Prioritized Action Plan

1. **Immediate (zero-risk, biggest P1-vs-P2 win today):**
   - Rebase/cherry-pick **`contrib/ferrite-rel-p6` (`82ebf7a2a`..`258da1551`)** + **`contrib/ferrite-bug-plotcourse-4` (`6bac9ffed`)** + **`contrib/ferrite-bug-research-unlock` (`f016670ab`, `ce8d5384f`)** onto `contrib/ferrite-60hz`. This resolves 11+ proven Player-2 issues without changing any 60 Hz perf subsystem.
2. **Next (top true simulation desync):**
   - Close **Rank 1 (Miner/Asteroid Field Race, `KNOWN-ISSUES #2`)** by completing `dmdiag5` on `Field::vfunc10` / `FindRegionObjectWithYield` and sorting pending field asteroid spawns by portable `(sector_key, cell_coord)` + sorting `breakup_rng` fragment lists.
3. **Next (prevent desync cascade disconnects):**
   - Gate `pilot_native` stop `155` behind `uirep_split.apart`, and diagnose the 1-in-9 `resync-hold-1` step-1 split (`#36`) + `hs1` step-8,535 split (`#34`).
4. **Before enabling `X4MP_PRES_HOOKS=2` or `X4LS_RATE_60HZ=1` by default:**
   - Fix all 5 Client-2 `PresBinding` defects in `perf/pres_hooks/{dispatch,mid}.rs` (and prove `prh_v_diffs == 0` in Mode 1 across seated/F2/on-foot/coop/factions).
   - Bump `adapt_fwd_top` init to `max(8, adapt_kmax)` and `native_gate_own_predict_horizon` to `14` under `X4LS_RATE_60HZ=1`.
   - Keep `X4MP_SIM_BYPASS=0` until Mode-1 verify proves `m2b_v_diffs == 0` across combat + mining runs.
5. **Structural P2 parity (0.27.3 track):**
   - Land & prove **CP2** (`contrib/ferrite-owncompany`), **CP1** (un-fold `faction.player` via sim-scope cell), **CP3** (outside-scope `IsPlayerOwned`), `p1-scope-c2` (`present(k)` leak guard), `doors2`, `bug-livestream`, and fix `CONTINUE_MISSIONS_FAILED` owner shift (`#3`).
