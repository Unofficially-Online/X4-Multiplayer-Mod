# 60 Steps/s Native Engine Reimplementation Plan

> **Goal:** Bring lockstep step time to **`<= 16.7 ms/step` (`60 steps/s`)**, one picture per step (not frame interpolation), deterministic across heterogeneous CPUs and core counts, beating **both** today's mod and plain X4.
>
> **Rules:** All replacement code is original Rust under `src/native/rust/engine/` (`#![no_std]`, `#![forbid(unsafe_code)]`), runtime memory patches only, exact X4 build verification (pinned `9.00` build `611726` and Steam hotfix `634655`), fail-closed, default-OFF switches until proven (`docs/ENGINE-REIMPLEMENTATION.txt`, `RESHAPE/state/OWN-PROJECT.md`). No "run vanilla work less often / every Nth step" shortcuts; small deterministic behavior changes are permitted when documented in one plain sentence and identical on all clients.

---

## 1. Why Patching X4 In Place Hits a ~25–30 ms Wall

Measurements across `RESHAPE/PERFORMANCE.md` (Sections 4B, 6, 8, 10) and `RESHAPE/KNOWN-ISSUES.md` established four structural limits:

1. **Single-threaded `MoveWorker` critical path.** Even in plain X4, `UniverseFrameUpdate` (movement, weapons, bullets, AI, scripts, physics, due events), `BuildCache` (slot 3), `UI Move` (slot 6), and `GameRender` (slot 10) run sequentially on `MoveWorker`. Beating plain X4 requires moving presentation off `MoveWorker` and parallelizing hot simulation passes.
2. **Three shared-state crash/desync nexuses block every worker-thread hook:**
   - **Unlocked `EventSchedule`** (5 writers, destructor erase-by-earliest-time, 7 listener-table writers) — caused crashes in threaded movement (`as37d2`, `as42e1`), parallel AI (`bfs30`, `b2v`), and UI thread (`ux45`, `ux5`).
   - **Unlocked `PlayerController::GetTransform` pose map** (`0xd8a680` + slot-k vtable route) — caused crashes in Bank Writer, Weapons RT8, Picture Window (`pwdy`), and UI thread (`ux45`/`ux5`/`ux6`). *(Unified behind `perf/pose_guard`.)*
   - **Mutable-in-place world & non-atomic script values + canonical-player byte-swapping (`pilot_present` / `pslot_enter`)** — caused 2-player desyncs in `MOVE_SECTOR 5` (`u3m5a`/`u3m5r`), `OWN_PATH 3` (`u3l8p`/`u3l8b1`), and excluded Clients `2..N` from Picture Window (`uxpb`, `sy5`).
3. **Mirrors do not pay.** `own_motion` v1/v2 verified 0 mismatches in 509M entries but cost `0.33–0.70 ms/step` pure upkeep because X4 stayed the writer. A Rust subsystem only pays when **our Rust data is the single source of truth**.
4. **Core contention haircut (~20–30%).** Overlapping workers with `MoveWorker` adds measurable contention to frame-thread blocks (`u3ophb`: `-4.87 ms` joint wait yielded `-2.10 ms` net step gain; `u3olq50`: `-0.65 ms` weapon pass yielded `~0 ms` step gain). The budgets below explicitly reserve `+2.0–3.0 ms/step` for overlap/barrier overhead.

---

## 2. Target Step Budgets (`<= 16.7 ms/step` = 60 steps/s)

Baselines are **MEASURED** or **READING** (profiler splits) from `RESHAPE/PERFORMANCE.md`; targets are **FORECAST**.

### A. 186-Ship Battle (`gum155`, quiet 7950X, 1 client unpaced `1/60 s`)

| Subsystem | Today (MEASURED / READING) | Plan Phase | Target on Critical Path (FORECAST) | Net Saving (FORECAST) |
|---|---:|---|---:|---:|
| Gate / probe / mod overhead | `3.1–4.5 ms` | Phase 0 | `1.3–1.8 ms` | `-1.8 to -2.7 ms` |
| View cache (`BuildCache`, slot 3) | `2.0–2.5 ms` | Phase 0 (`bank_writer`) | `1.1–1.4 ms` | `-1.0 ms` (MEASURED `u3bw2s`) |
| `Positional::Move` (weapons `2.7` + bullets `1.2` + self `1.3` + flight `0.5` + rest `1.1`) | `6.7–6.9 ms` (`u3of41b`) | Phase 2 | `1.6–2.0 ms` | `-4.8 to -5.2 ms` |
| Pathing + Radar + Traffic/Region + Physics | `5.8–6.8 ms` | Phase 3 | `1.5–2.2 ms` | `-4.0 to -4.8 ms` |
| AI + Scripts + MD + Due Events | `2.9–3.2 ms` (`u3mbh`) | Phase 4 | `1.0–1.4 ms` | `-1.6 to -2.0 ms` |
| Presentation (`GameRender` slot 10 `2.5–3.6` + `UI Move` slot 6 `3.2–6.7` + audio/anim `1.0`) | `6.7–11.3 ms` | Phase 5 | `0.6–1.0 ms` | `-6.0 to -10.0 ms` |
| Contention / barrier haircut | — | All | `+2.0–2.5 ms` | `+2.0 to +2.5 ms` |
| **Total Step Time** | **`~31.0–32.9 ms`** (~31 Hz) | **Phases 0–5** | **`~10.5–13.5 ms`** | **~74–95 steps/s** |

### B. Busy Late-Game Save (`~530k–700k` objects, 2–3 players; Desktop vs. Laptop)

| Subsystem | Desktop Today (READING) | Plan Phase | Desktop Target (FORECAST) | Net Saving (FORECAST) |
|---|---:|---|---:|---:|
| Pathing + Radar + Traffic/Region joins | `12.0 ms` (`7.0 + 2.6 + 2.4`) | Phase 3 | `2.5–3.5 ms` | `-8.5 to -9.5 ms` |
| Scripts + AI + MD + Due Events | `7.5–9.0 ms` | Phase 4 | `2.0–3.0 ms` | `-5.0 to -6.5 ms` |
| Ship / Weapon / Object Movement | `3.5–5.0 ms` | Phase 2 | `1.2–1.6 ms` | `-2.3 to -3.4 ms` |
| View Cache + Physics (grows per player) | `2.8–4.4 ms` | Phase 0 + 3c | `1.2–1.8 ms` | `-1.6 to -2.6 ms` |
| Render Prep (slot 10) + UI/HUD (docked/map up to `14 ms`) | `6.8–14.0 ms` | Phase 5 | `0.8–1.2 ms` | `-6.0 to -12.8 ms` |
| Mod hooks + gate bookkeeping | `4.5–5.5 ms` | Phase 0 | `1.8–2.3 ms` | `-2.5 to -3.2 ms` |
| Contention / barrier haircut | — | All | `+2.5–3.0 ms` | `+2.5 to +3.0 ms` |
| **Total Step Time (Desktop)** | **`~37–45 ms`** (~24 Hz) | **Phases 0–5** | **`~12.5–16.0 ms`** | **~62–80 steps/s** |
| **Weak Laptop Client (slot 3, ~2x slower core)** | **`~50–65 ms`** (~16 Hz) | **+ Phase 6b** | `~22–28 ms` pure / **`<= 16.7 ms` hybrid** | See Phase 6b |

---

## 3. Architectural Principles

1. **Double-buffered SoA state (`Bank[N-1]` read-only, `Bank[N]` write-only):** Workers never read a field another worker can write during the same phase. Eliminates cross-ship read races even in a 186-ship single-sector battle.
2. **Fixed deterministic sharding + fixed-order commit:** Split by dense ID ranges or sorted sector IDs. All side effects (spawns, kills, damage, events, orders, runtime IDs) go into per-worker command buffers and are committed in `(owner_rid, local_seq)` order at one barrier on the step thread.
3. **Per-object deterministic RNG:** Inside parallel subsystems, replace walk-order `TLS+0x318` draws with `lockstep::mix(step_tick, object_rid, draw_index)`. Core count and thread scheduling can never shift a random draw.
4. **Zero-copy presentation from frozen banks:** Render, extra frames, and UI read `Bank[N-1]` / X4's published view-cache bank `W(N)` + a per-client read-only `PresContext`, never mutating canonical player simulation bytes.
5. **Four-gate proof ladder per slice:**
   `(1) Verify/Shadow mode (0 unexpected mismatches) -> (2) Quiet 1-game swapped-schedule bracket -> (3) 2- and 3-client sync pairs (together, apart, resync, both 611726 and 634655 images) with Client-2 presentation equivalence -> (4) Default ON`.

---

## 4. Phased Reimplementation Roadmap

### Phase 0 — Land Finished Cuts & Crush the Mod/Gate Floor (`-2.5 to -4.0 ms`)

- **0a. Land ready Rust perf work:**
  - Parallel `bank_writer` + shared `pose_guard` (`contrib/ferrite-bank-634655`, `-1.0 ms/step` MEASURED `u3bw2s`, leak-free after load, both game images).
  - `own-code` cuts 2/3/4 (`own-code-12-pick`, `-0.34 ms/step` MEASURED `u3oc7q2`/`u3oc7q3`/`u3oc10q1`, sync + desync detection proven in `oc10s1`/`oc10s2`).
  - Make `core/scope_flags` (and subsequently `core/gate`) Rust by default in `src/native/rust/modules.txt`.
- **0b. Zero-desync mod-overhead cuts (`-1.5 to -2.5 ms/step` FORECAST):**
  - `world_created`: fast-path empty-frame exit & dirty-set pruning without re-scanning static tables.
  - `gravidar_wide`: hash-indexed remap avoiding `O(N log N)`/`O(N^2)` linear searches on the radar thread.
  - `world_identity` / `runtime_ids`: eliminate redundant lookups and hot-path allocations.
  - Probe Lua hot path: lazy `DIGEST_PARTS` hashing (only on desync report), native `gate.step_report()` assembly, `gate.poll()` reuse/userdata, and menu-open hooks instead of per-step polling in `S.frame`.

### Phase 1 — Lockstep Foundation: `OwnEventBus`, `SimStore[2]` & Client-2 `PresContext` (`0 ms` direct; unlocks Phases 2–5)

- **1a. `perf/own_events` (`OwnEventBus`, switch `X4MP_OWN_EVENTS_BUS`):**
  - Authoritative Rust ID-keyed event schedule ordered by `(due_time_bits, target_rid, event_type, seq)` — stores runtime IDs, never raw source pointers (eliminates freed-source crashes without a pre-due walk).
  - Per-worker lock-free post/cancel queues merged deterministically at one step-thread barrier before `ProcessDueEvents`.
  - Presentation/UI listener add/remove queue drained at the same barrier (replaces unlocked listener mutations across all 7 X4 listener-table entry points).
- **1b. `perf/sim_store` (Double-Buffered SoA `SimStore[2]`, switch `X4MP_SIM_STORE`):**
  - Dense `rid -> dense_idx` open-addressed slot table + double-buffered SoA arrays (`poses[2]`, `combat[2]`, `bullets`).
  - `Bank[N-1]` strictly immutable during parallel worker phases; `Bank[N]` written by disjoint owner shards; `bank_writer` publishes `Bank[N]` straight into X4's view cache `W(N)` with zero extra mirror tax.
- **1c. `perf/pres_context` (Client-2 Read-Only Presentation Context, switch `X4MP_PRES_CONTEXT`):**
  - Uses the `cs1` census (40 distinct X4 read sites, top 2 sites = 50% of hits) to serve per-client presentation identity from a TLS immutable `PresContext` snapshot instead of swapping live canonical player simulation bytes.
  - Gives Clients `2..N` full equivalence with the host for Phase 5.

### Phase 2 — Combat, Bullets & Movement SoA (`Positional::Move` tree: `-4.8 to -5.2 ms` battle / `-2.3 to -3.4 ms` busy save)

- **2a. `own_weapons` & `own_bullets` (`~3.9 ms -> ~0.6 ms` FORECAST):**
  - Parallel by fixed `weapon_rid` / `bullet_rid` shards against frozen `SimStore[N-1]`.
  - Reimplements launch/zone transforms, target lead solver, aim-at, fire decision, projectile flight, and swept raycasts using per-object deterministic RNG (`lockstep::mix`).
  - Ordered barrier commit applies spawns, damage, shields, kills, and event posts in `(rid, seq)` order.
  - *Allowed behavior changes:* Guns aim using step-start (`N-1`) poses; all projectile hits in a step are tested against step-start poses and applied together at step end in ID order.
- **2b. `own_positional` & `own_flight` (`~1.8 ms -> ~0.4 ms` FORECAST):**
  - Parallel `Positional::Move` local-pose integration, child attachment propagation, and steering solver (`0x1197fe0`, verified 0 mismatches in 51,389 calls and 1.6x faster in Rust) across fixed ship-ID shards.
  - Double-buffering eliminates the `u3m5a`/`u3m5r` cross-ship read race even in single-sector battles.

### Phase 3 — Decoupled Navigation, Radar, Traffic/Region & Deterministic Jolt (`-4.0 to -9.5 ms`)

- **3a. `own_path` (Design A private generation) + `own_radar` + dirty stamps (`-2.9 to -4.5 ms`):**
  - Isolate deferred pathing writes into a private output generation reading frozen `SimStore[N-1]` and publishing at one fixed barrier in `rid` order (fixes `u3l8b1` while keeping `u3ophb`'s `-2.1 ms` gain).
  - Move `path_det_collect` + stamps (`1.2–1.7 ms` in `pre_us`) to dirty-only Rust tracking on the worker pool.
- **3b. `own_traffic_region` (`-0.8 ms` battle / `-2.4 ms` busy save):**
  - Pair Traffic Mode 4 (`0.00 ms` traffic + region wait) with a double-buffered `RegionStore[N-1]` so AI region searches never observe mid-pass mutations (`u2qm38`).
- **3c. `own_physics` — Rebuilt Multi-Threaded Deterministic Jolt + Rule-Based Scenes (`-0.5 to -1.8 ms`):**
  - Rebuild MIT-licensed Jolt Physics from official sources with `JPH_CROSS_PLATFORM_DETERMINISTIC` and wire its `JobSystem` to our deterministic worker pool (`docs/ENGINE-REIMPLEMENTATION.txt`).
  - Step per-sector physics scenes in parallel with rule-based scene ownership (all player view points, never player-1 biased) and deterministic `BodyID` assignment.

### Phase 4 — Rust Spatial/Economy Indexes & Hot AI/MD Bytecode VM (`-1.6 ms` battle / `-5.0 to -6.5 ms` busy save)

- **4a. `perf/search_index` (Authoritative Incremental Search Indexes, switch `X4MP_SEARCH_INDEX`, `-1.5 to -2.5 ms` busy save):**
  - Incremental ware-to-trade-offer posting lists, sector spatial grid/BVH (shared with radar and weapons), and cached galaxy route graph updated at the step barrier and queried lock-free against `Bank[N-1]`.
  - Answers `FindTradeOffer`, `FindComponent`/gatherer, `CountGravidarContacts`, and `GetSafePos` directly.
- **4b. `perf/script_vm` (Deterministic Rust AI/MD Bytecode VM, `-3.5 to -4.0 ms` busy save):**
  - Lower hot XML `aiscripts/*.xml` and `md/*.xml` definitions into a compact Rust register VM with arena/copy-on-write values (zero global refcount lists, zero expression lock).
  - Execute hot scripts in parallel across fixed entity-ID shards with ordered command-buffer commit; fall back transparently to X4's VM for rare/modded scripts.
  - *Allowed behavior change:* Script blackboard writes, orders, and signals become visible to other scripts at the step's ordered commit barrier (`1/60 s` later).

### Phase 5 — Full Presentation Offload off `MoveWorker` (`-6.0 to -12.8 ms`)

- **5a. Dedicated Presentation Thread for `GameRender` (slot 10) + Cameras + Extra Frames (`-2.5 to -4.2 ms`):**
  - At `slot 3` end (`bank_writer` swap), hand off frozen bank `W(N)` + `present_snapshot` ring `S(N-1), S(N)` + per-client `PresContext` to the Presentation Thread; `MoveWorker` immediately starts step `N+1`.
- **5b. Offload `UI Move` (slot 6) + Lua HUD / Open Map (`-3.2 to -7.3 ms`, up to `-14 ms` with map open):**
  - Run UI Move on the Presentation Thread reading `W(N)` + `pose FRONT` + `PresContext`, queueing listener changes into `OwnEventBus` and player actions into `slot 4` / UI replay.
  - Eliminates the `win_ui_skip` / `fence 1.5 ms` collision of Picture Window modes 3–5 and works identically for all players `1..N`.
- **5c. Offload Presentation-Only Audio & Unseen Bone Animation (`-0.8 to -1.5 ms`).**

### Phase 6 — 60 Hz Lockstep Pacing, Hybrid Fallback & Zero-Pause Async Resync

- **6a. 60 Hz Rate & Game-Time Cadences:** Raise dynamic tick ceiling to `60 Hz`, decouple `k` negotiation from rate (`~9–10` steps at `150 ms` RTT), and convert step-counted mod cadences (census, statuses, predictions, saves) to game-seconds.
- **6b. Optional Hybrid/Puppet Fallback:** Compose `merge-puppet` / `merge-far` / `own-snap` over `SimStore[2]` so a weak 3rd-player laptop on a 700k-object save can still participate at 60 Hz without capping desktop clients.
- **6c. Zero-Pause Async Merkle Resync (`perf/merkle_resync`, switch `X4MP_MERKLE_RESYNC`):**
  - **Sector Merkle Tree (`< 1 s` detection):** Maintain per-sector digests updated in `O(dirty)` via `dirty_pages` (`< 3 KB` for ~150 sectors) so splits are pinpointed to the exact diverging sector while only `1–86` objects differ.
  - **Zero-Wait Async Streaming + Future-Tick Apply:** Capture only the diverging sector (or frozen `SimStore[N-1]` on a background thread, `0–8 ms` pause), stream the compact diff asynchronously while play continues at 60 Hz (`0 ms` network stall), then stamp `apply_at = T + lead` once all clients ACK so the client patches the differing objects in place inside a single frame (`< 5 ms`).
  - **Close `own-snap-25` State Gaps:** Include AI script `ExecState` (`script_id`, `pc`, `wake_tick`, order tag) alongside motion/health/tempzones, support 2-round micro-convergence for in-flight drift, and fail closed to full resync on unrepairable structural mismatches.

---

## 5. Execution Milestones

| Milestone | Scope | Battle Target (7950X) | Busy-Save Target (Desktop) |
|---|---|---:|---:|
| **M0** | Phase 0 (`bank_writer`, `own-code` cuts 2–4, zero-desync mod/probe cuts) | `~28.5 ms` (~35 Hz) | `~33 ms` (~30 Hz) |
| **M1** | Phase 1a (`OwnEventBus`) + 1c (`PresContext`) + Phase 5 (Render + UI offload) | `~20–22 ms` (~47 Hz) | `~23–26 ms` (~40 Hz) |
| **M2** | Phase 1b (`SimStore[2]`) + Phase 2 (Weapons/Bullets/Positional/Flight) + Phase 3 (Path A/Radar/Region/Jolt) | `~12–14 ms` (**60+ Hz**) | `~17–20 ms` (~53 Hz) |
| **M3** | Phase 4 (Search Indexes + Hot AI/MD Rust VM) + Phase 6a (60 Hz pacing) | `~10.5–13 ms` (**60+ Hz**) | `~12.5–16 ms` (**60+ Hz**) |
| **M4** | Section 6 Systems Boosters (AVX2 SoA, CCD/V-Cache pinning, PGO/LTO, AI JIT/AOT, dirty-page tracking) + Phase 6c Zero-Pause Merkle Resync | `~7–10 ms` (**100+ Hz headroom**) | `~9–12 ms` (**80+ Hz headroom**) |
| **M5** | Flat SoA View Cache (`own_viewcache`), UI LuaJIT + Rust HUD Batcher (`own_ui_native`), Flat SoA Economy (`own_economy`), Exact Hierarchical Timing Wheel (`own_wakewheel`) | `~5–8 ms` (beats vanilla everywhere, incl. map-open) | `~6–9 ms` (Day-200 runs like Day-1) |
| **M6** | Zero-Freeze CoW Autosaves (`cow_save`), Decoupled Triple-Buffered Vulkan Present Pacing (`present_pace`), Protocol v6 90–120 Hz Lockstep Cadence (`cadence_120`) | `~5–8 ms` (**90–120 steps/s**, `< 12 ms` p99, `0 s` autosave) | `~6–9 ms` (**90–120 steps/s**, `0 s` autosave) |

---

## 6. High-Leverage Systems Optimizations (Lockstep-Safe)

These six systems-level multipliers layer directly on top of Phases 1–6 without violating determinism (and explicitly avoid GPU compute shaders for *simulation*, where cross-vendor float divergence and PCIe/Vulkan fence latency lose to multi-core AVX2 CPU):

1. **Strict IEEE-754 Non-FMA AVX2 (8-Wide) / AVX-512 (16-Wide) SoA Kernels on `SimStore[2]`:**
   - Vectorize swept bullet raycasts, weapon lead checks, radar distance checks, and ship pose integration across contiguous SoA lanes with `-C target-feature=-fma` so rounding stays bit-identical across Intel and AMD x86-64 CPUs (`4–8x` per-core throughput, zero GPU fence latency).
2. **AOT / Template-JIT Lowering of Hot XML AI Scripts to Native x86-64:**
   - Beyond Phase 4b's `perf/script_vm` register bytecode interpreter, compile the top ~20 hot `aiscripts/*.xml` definitions into native x86-64 / Rust functions at session load, eliminating bytecode dispatch overhead while preserving identical ordered barrier commits (`7–9 ms -> < 1 ms` busy-save AI target).
3. **CCD / 3D V-Cache & P-Core Isolation + 2 MB Large Pages (`MEM_LARGE_PAGES`):**
   - `u3bwsd` showed X4 sets no affinity and migrates `MoveWorker` across 8 logical CPUs (19 migrations / 240 steps). Pin `MoveWorker` + simulation workers to one CCD (e.g., the 3D V-Cache CCD on Ryzen X3D, or P-cores on Intel hybrid) and pin the Presentation/UI Thread to the other CCD / E-cores to cut the `+1–2 ms` L3/SMT contention haircut (`u3ophb`).
   - Back `SimStore[2]` and `SearchIndex` with `MEM_LARGE_PAGES` + explicit software prefetching to cut dTLB misses across X4's 4–8 GB working set.
4. **PGO (Profile-Guided Optimization) + ThinLTO + `-C target-cpu=x86-64-v3` (`-fma`) for `x4lan_gate_64.dll`:**
   - Addresses `PERFORMANCE.md` item `A55`: profile-guided layout and LTO across all Rust engine crates for a free `10–25%` speedup on every native subsystem while preserving strict IEEE-754 determinism (no FMA contraction).
5. **Hardware Dirty-Page Tracking (`MEM_WRITE_WATCH`) for Zero-Pause Saves, Resyncs & World Census:**
   - Track modified pages on our Rust stores (and dirty bitmaps on `SimStore[2]`) so world census hashing, periodic saves, and `own-snap` diff captures scale with `O(dirty)` instead of `O(universe)` (`530k–700k` objects).
6. **Endgame GGPO-Style 1-Step Speculative Execution (Post-M3):**
   - Once hot simulation state resides inside double-buffered `SimStore[2]`, speculatively step `N+1` assuming remote players hold their last input while packets are in flight, rolling back via an `O(1)` bank flip + re-step only when a remote input changes — decoupling 60 Hz pacing from network RTT.

*(Presentation-only GPU note: Vulkan compute culling / indirect draws and UBO-only matrix updates on retained draw lists for 120–240 Hz in-between frames remain safe future presentation upgrades because they never read back to CPU simulation.)*

---

## 7. Beyond 60 Hz — Milestones M5 & M6

Once M0–M4 reach `<= 16.7 ms/step` (60 steps/s), M5 and M6 attack the remaining native X4 cliffs (map-open UI, dense stations, 100+ hour mega-empire saves, periodic autosave freezes, GPU present backpressure, and 90–120 steps/s lockstep):

### Milestone M5 — Beat Vanilla X4 Everywhere (Map-Open, Dense Stations & 100+ Hour Saves)

- **M5-A. Flat SoA View Cache (`perf/own_viewcache`, `X4MP_OWN_VIEWCACHE=0|1|2`, `-1.5 to -3.0 ms`):**
  - Replace X4's pointer-chasing `BuildCache` / `CopyToViewCache` walk with a level-ordered flat SoA transform tree (`depth 0..=7`), non-FMA AVX2 4-wide 4x4 matrix-chain batching, and `dirty_epoch` clean-subtree skipping for static stations and asteroids.
- **M5-B. UI LuaJIT + Native Rust HUD Batcher (`docs/UI-LUAJIT-AUDIT.md`, `-1.5 to -4.0 ms`):**
  - Audit drop-in LuaJIT 2.1 ABI compatibility on presentation-only `lua51_64.dll` (zero lockstep risk) and batch screen-space target/map-box projection in Rust SIMD directly from `PresContext` instead of hundreds of Lua C-API round trips per frame.
- **M5-C. Flat SoA Economy & Ware Ledger (`perf/own_economy`, `X4MP_OWN_ECONOMY=0|1|2`, `-2.0 to -6.0 ms` late-game):**
  - Incremental flat integer ware ledger (`station_rid`, `sector_id`, `ware_id`, `stock`, `capacity`, `reserved_buy`, `reserved_sell`, `price_tier`) updated in `O(1)` on dock/transfer events, with deterministic parallel per-ware order matching sorted by canonical `(ware_id, score_desc, buyer_rid, seller_rid)`.
- **M5-D. Exact Hierarchical Timing Wheel (`perf/own_wakewheel`, `X4MP_OWN_WAKEWHEEL=0|1|2`, `-2.0 to -5.0 ms` aged saves):**
  - Exact `O(1)` 2-level hierarchical timing wheel (`256` single-tick slots + `256` coarse 256-tick buckets + overflow list) waking entities on their **100% vanilla-exact tick** in ascending `entity_rid` order — never touching dormant ships, stations, or sleeping scripts in L1 cache while they sleep.

### Milestone M6 — 90–120 Steps/s & Zero-Hitch Multiplayer

- **M6-A. Zero-Freeze CoW Autosaves & Instant Join-in-Progress (`perf/cow_save`, `X4MP_COW_SAVE=0|1|2`, `0 s` autosave freeze):**
  - Freeze an immutable tick-stamped CoW snapshot at the step boundary in `O(1)`, copy-on-write any page mutated while background serialization runs on CCD 1 / E-cores, and stream deterministic canonical chunks through `resync_fast_pack.py` — eliminating 3–12 s autosave freezes.
- **M6-B. Decoupled Triple-Buffered Present Pacing (`perf/present_pace`, `X4MP_PRESENT_PACE=0|1|2`, `< 12 ms` p99):**
  - Lock-free triple-buffered presentation mailbox so `MoveWorker` never blocks on GPU/swapchain backpressure (`vkAcquireNextImage` / driver spikes), paired with an adaptive low-latency submit deadline pacer.
- **M6-C. Protocol v6 90–120 Hz Lockstep Cadence (`perf/cadence_120`, `X4MP_CADENCE_120=0|1|2`, `90–120 steps/s`):**
  - Extend the dynamic rate ladder to `[20, 25, 30, 40, 45, 50, 60, 75, 90, 120]` Hz with dynamic `kmax` up to `20`, exact integer-nanosecond game-time cadence invariance (`dt_ns` accumulator with zero float drift), GGPO 1–2 step speculation budget, and compact 1–4 tick delta-bundled input frames with sequence ACK bitmasks.


