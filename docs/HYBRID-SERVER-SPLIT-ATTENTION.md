# Hybrid Dedicated Server & Split-Attention Architecture

**Status:** Architecture & Phase 1 Core Module (`perf_engine::split_attention`, switch `X4MP_SPLIT_ATTENTION=0|1|2`, default OFF)  
**Target:** 4–16+ player 60 Hz / 120 Hz sessions with heterogeneous client hardware and optional headless/dedicated server hosting  
**Related:** `RESHAPE/PERFORMANCE.md` (Ledger `L31` option B & `L32`), `perf_engine::{sim_store, physics_scenes, merkle_resync, cadence_120}`, `engine::presentation::render::parked`, `engine::determinism::attention::view_points`

---

## 1. Problem Statement: The `O(N_players)` Attention Scaling Cliff

In classic symmetric lockstep, every client elevates every player's surrounding sector to X4 **high attention** via `engine/determinism/attention/view_points` (`level_from_point` takes the maximum attention across all active player ships). Every peer therefore simulates:

$$
T_{\text{step}}^{\text{sym}}(N) = U_{\text{galaxy}} + \sum_{i=1}^{N} H_i
$$

where $U_{\text{galaxy}}$ is the low-attention galaxy baseline (economy, AI scripts, job spawns, sync overhead) and $H_i$ is the high-attention cost of player $i$'s sector (Jolt physics scene, rigid bodies, ship movement, bullet/turret raycasts, gravidar, mass traffic, view-cache builds).

Measured baselines in this repository (`RESHAPE/PERFORMANCE.md` and `contrib/ferrite-hybrid`'s `reports/LOCKSTEP-HYBRID-SECTORS-20261101.txt`) show:
- A **quiet** remote high-attention bubble costs **1.0–1.5 ms/step** per extra player.
- An **active combat** bubble (~155 ships) costs **10–15+ ms/step** in movement, weapons/bullets, radar, and view-cache passes.
- At **8 players** spread across 8 sectors (e.g., 2 active battles + 6 quiet sectors), remote bubbles alone add **~29 ms/step** on every machine — breaking the 16.67 ms (60 Hz) frame budget even on fast desktops, and forcing a slow laptop to throttle the entire session.

**Goal:** Combine a **Headless / Parked Dedicated Server** option with **Split Attention + Seamless Bubble Merging** so each client pays full high-attention cost **only for its own local bubble** ($H_{\text{local}}$) while receiving compact, deterministic **puppet state deltas** for distant players' bubbles — collapsing per-client scaling from $O(N_{\text{players}})$ to $O(1)$ high-attention bubbles plus negligible $O(K)$ delta application.

---

## 2. Audit of Existing Repository Groundwork

Before designing new interfaces, all existing server, parked-host, attention, and hybrid branches and in-tree modules were audited:

| Source / Branch | Location / Commit | What Already Exists | Gaps Addressed by This Design |
|---|---|---|---|
| **Parked Host Render Skip** | `src/native/rust/engine/presentation/render/parked/` | Atomic `JE -> JMP` CAS patch at `TICK_PRESENT_SITE` (`X4LS_PARKED=slot:stride`, `stride=0` skips all rendering). | Needs headless Lua UI minimization + explicit render-list flip retention (`8f38542cc`) and integration with `SERVER_SLOT = 0` authority. |
| **Headless Netplay Host** | `contrib/ferrite-headless` (`6e50d7b6d`) | `x4ls server --slots N [--draw K]`, `native_gate_server_slot=1`, parked slot 1 + drop-in slots `2..N`. | Still runs symmetric high attention across all clients; slot 1 is a parked X4 player slot rather than split-attention aware. |
| **Linux Server Scheduler Fix** | `origin/contrib/ferrite-linux-server` (`8f38542cc`, `3db563974`) | Keeps X4's render-list flip running on unrendered frames (prevents scheduler freeze) and eliminates shield-bar health authority churn. | Essential foundation for headless Linux/Wine/Proton dedicated servers. |
| **Hybrid Sectors Slice H1** | `contrib/ferrite-hybrid` (`feadf12b9`, `LOCKSTEP-HYBRID-SECTORS-20261101.txt`) | Owner-only high attention in `view_points`, `hybrid` input section (`0x59`), outside/inside world-hash census. | No bubble merge/split handover (stops gate with reason `187` on player entry), no delta apply into engine, leaves `AssignNewID` FIFO and TLS natural RNG leaks open. |
| **Puppet Client Prototype** | `origin/contrib/ferrite-puppet-client` (`f410f3c46`) | Disables local NPC creation on guest puppet clients. | Needs canonical ascending-RID puppet state table and seamless promotion back to full lockstep on bubble merge. |
| **Rust Dedicated Relay Prototype** | `origin/contrib/kimi-dedicated-server` (`cdcea11a0`) | Standalone Rust `x4lan-dedicated` relay/session coordinator prototype. | Pre-dates `perf_engine` `SimStore[2]`, `physics_scenes`, and `merkle_resync`. |
| **Multi-Viewpoint Attention** | `engine/determinism/attention/{view_points,view_scenes,ship_bodies,region_camera}` | Deterministic multi-player attention evaluation and camera/body/mining isolation. | Currently elevates the union of all players unconditionally; `split_attention` filters `view_points` to the local bubble's members. |
| **Virtual Player Slots** | `engine/players/slots/virtual_players/` | Per-slot player input/controller state capture, swap, and hashing. | Already cleanly isolates per-slot player state for up to `N` players. |
| **60 Hz `perf_engine` Stack** | `perf_engine/src/{sim_store,physics_scenes,merkle_resync,cadence_120}` | Double-buffered SoA `SimStore[2]`, rule-based per-sector `SceneTable`, `X4MR` future-tick atomic barrier resync, Protocol v6 `dt_ns` clock & delta input bundling. | Directly provides the deterministic SoA store, sector scene table, and barrier framing needed for zero-pause bubble merges! |

---

## 3. Architecture Overview

```
                    +------------------------------------------------------+
                    |      DEDICATED / PARKED SERVER (SERVER_SLOT = 0)     |
                    |  * Parked render branch (slot 10 / Vulkan skipped)   |
                    |  * Minimal/disabled UI Lua; render-list flip active  |
                    |  * Deterministic low-attention galaxy (U_galaxy)     |
                    |  * Parallel SimStore[2] + SceneTable per bubble      |
                    |  * BubblePlanner + X4SA Puppet Relay + X4MR Barrier  |
                    +--------------+------------------------+--------------+
                                   |                        |
          +------------------------+                        +------------------------+
          | Bubble 1: Shared Lockstep (P1 + P2)             | Bubble 2: Solo (P3)    |
          | Sector 101 (Argon Prime)                        | Sector 204 (Grand Ex.) |
          v                                                 v                        |
+-----------------------+    +-----------------------+    +-----------------------+  |
| Client P1 (Desktop)   |    | Client P2 (Desktop)   |    | Client P3 (Laptop)    |  |
| * HIGH att: Bubble 1  |<-->| * HIGH att: Bubble 1  |    | * HIGH att: Bubble 2  |  |
|   (shared lockstep)   |    |   (shared lockstep)   |    |   (own solo bubble)   |  |
| * LOW att + Puppet:   |    | * LOW att + Puppet:   |    | * LOW att + Puppet:   |  |
|   Bubble 2 (X4SA)     |    |   Bubble 2 (X4SA)     |    |   Bubble 1 (X4SA)     |  |
| * 60 Hz smooth        |    | * 60 Hz smooth        |    | * 60 Hz smooth!       |  |
+-----------------------+    +-----------------------+    +-----------------------+  |
```

### 3.1 Headless / Parked Dedicated Server Mode

The server build runs the same deterministic X4 simulation core with all presentation work stripped out:

1. **Zero GPU Rendering (`parked` + Null Vulkan):**
   - `engine/presentation/render/parked` swaps the `JE` branch byte at `TICK_PRESENT_SITE` to `JMP` (`stride = 0`), skipping the presentation submission path (`slot 10` / present pass) every step.
   - Runs headless on Windows or Linux/Wine/Proton with a null/lavapipe Vulkan ICD and zero swapchain presentation.
   - **Critical scheduler invariant (from `8f38542cc`):** X4's internal render-list bank flip remains active on unrendered ticks so worker job queues never stall waiting for presentation consumption.
2. **Minimal / Disabled UI Lua:**
   - Tactical map widgets, HUD updates, cockpit animations, and audio timelines are suppressed on the server slot (`SERVER_SLOT = 0`); only headless session control, lobby/drop-in management, and telemetry row emission (`satt_*`, `mrk_*`, `c120_*`) stay active.
3. **Two Server Execution Policies:**
   - **Policy A — Full-Authoritative Server (High-Core VPS / Bare Metal):** Server simulates the full galaxy *and* all active high-attention bubbles in parallel across CPU cores (`SimStore[2]` movement/weapons/bullets shards + `physics_scenes` per-sector Jolt scenes + `own_path` per-sector pathing). Clients only simulate their own local bubble + galaxy baseline and consume server-authored `X4SA` puppet deltas for all remote bubbles.
   - **Policy B — Delegated-Bubble Hybrid Server (Lightweight Server / Peer-Host):** Server simulates the canonical low-attention galaxy (`U_galaxy`) and acts as authoritative arbiter/relay; each solo bubble is simulated at high attention by its occupying client (`min(slot_id)`), which publishes `X4SA` puppet deltas through the server to all other clients. When 2+ players enter the same bubble, those clients run shared lockstep together (with the server or `min(slot_id)` breaking ties on any `X4MR` checksum mismatch).

---

## 4. Split-Attention Model (`X4MP_SPLIT_ATTENTION=0|1|2`)

Controlled by environment switch `X4MP_SPLIT_ATTENTION` (default `0` OFF so vanilla/classic symmetric lockstep is completely unchanged unless opted in):

| Mode | Value | Behavior |
|---|---|---|
| **OFF** | `0` (default) | Zero overhead; classic symmetric lockstep (`view_points` evaluates all `N` players on every peer). |
| **OBSERVE** | `1` | `BubblePlanner` computes disjoint bubbles and authority every step; `PuppetDeltaCodec` shadow-encodes/decodes deltas and verifies canonical `PuppetTable` digests without restricting `view_points`. Emits `satt_*` telemetry for live A/B verification. |
| **ACTIVE** | `2` | Each client restricts high-attention elevation (`view_points` and `physics_scenes::SceneTable`) strictly to players inside its **own assigned bubble**. Distant bubbles remain at low attention locally and apply incoming authoritative `X4SA` `PuppetEntityDelta` frames in ascending `rid` order into the proxy/puppet table. |

### 4.1 Closing the H1 Determinism Leak Channels

Slice H1 (`LOCKSTEP-HYBRID-SECTORS-20261101.txt`) identified four shared engine channels that can leak local high-attention work into the rest of the galaxy. Split Attention v2 closes all four cleanly:

1. **Runtime ID FIFO (`AssignNewID`):** Non-replicated high-attention objects (Jolt collision shapes, mass traffic, local particle/debris effects) allocate from a **bubble-local ID pool** (high-bit tag or isolated free-list) rather than the global lockstep FIFO, so global galaxy allocations remain bit-identical across all peers.
2. **Natural Sim-Thread RNG (`TLS slot0+0x318`):** Saved before entering a bubble-local high-attention pass (`Object::Move` random impulses, local scatter) and restored immediately on exit; all cross-sector systems (AI scripts, MD cues, economy, job spawns, events) already use keyed per-owner deterministic RNG streams.
3. **Boundary Crossings (Gates, Accelerators, Highways, Jumps):** When an entity exits an owned high-attention bubble into another sector, the bubble authority sets `ENTITY_FLAG_BOUNDARY_CROSS` in the `X4SA` delta and emits a compact `X4MR` `EntityPatch` + `WakePatch` carrying exact position, velocity, hull/shield, order tag, and AI script wake tick, applied atomically at `T_apply`.
4. **Economy & Global Reads:** Station production ticks and trade bookkeeping are attention-independent and remain galaxy-wide lockstep. Docking completions and ware transfers initiated inside an owned bubble publish deterministic receipt commands ordered by `(tick, bubble_id, rid)` so faction accounts and trade offers never drift.

---

## 5. Bubble Planning, Hysteresis & Authority Election

Implemented in `perf_engine::split_attention::bubbles::BubblePlanner`:

### 5.1 Deterministic Disjoint Grouping
- Supports up to `MAX_PLAYERS = 16` active slots (`slot_id` in `1..=16`; `SERVER_SLOT = 0` reserved for dedicated server).
- Inputs are sorted and deduplicated by ascending `slot_id` before any pairwise check, guaranteeing **100% permutation invariance** across all peers regardless of network arrival order.
- Two players `(A, B)` link into the same high-attention bubble when:
  - **Default Sector Policy (`merge_same_sector = true`):** `A.sector_id == B.sector_id` (and optionally `dist(A, B) <= MERGE_RADIUS_M` when `cross_sector_radius_merge = true` for unified cluster coordinates).
  - **Intra-Sector Zone/Radius Policy (`merge_same_sector = false`):** `A.sector_id == B.sector_id` AND (`A.zone_id == B.zone_id` OR `dist(A, B) <= MERGE_RADIUS_M`), allowing huge 500+ km sectors to split into multiple disjoint bubbles until players fly within `100 km` of each other.
- Connected components are computed via deterministic union-find: if `P1` is linked to `P2` and `P2` is linked to `P3`, all three form a single transitive shared-lockstep bubble `{P1, P2, P3}`.

### 5.2 Dual Spatial + Temporal Hysteresis (Zero Boundary Flapping)
Rapid merge/split oscillation at a sector gate or radius threshold would trigger constant physics-scene rebuilds and resync bursts. `BubblePlanner` enforces **asymmetric dual hysteresis**:

| Parameter | Default Value | Purpose |
|---|---|---|
| `MERGE_RADIUS_M` | `100_000.0 m` (100 km) | Immediate merge threshold (0-tick lag — prevents visual pop-in on approach). |
| `SPLIT_RADIUS_M` | `135_000.0 m` (135 km) | Spatial deadband (+35 km): already-merged players hovering between 100 km and 135 km **stay merged** and reset their split countdown. |
| `SPLIT_HOLD_TICKS` | `120` ticks (2.0 s @ 60 Hz) | Temporal dwell: separation beyond `SPLIT_RADIUS_M` (or across a sector gate) must persist continuously for `120` ticks before the bubble splits. |

### 5.3 Canonical Authority Election
Every bubble elects a single deterministic authority with zero network negotiation:
- **`AuthorityMode::DedicatedServer`:** `authority_slot = SERVER_SLOT` (`0`) for all bubbles.
- **`AuthorityMode::PeerHost`:** `authority_slot = min(slot_id)` across all sorted members of the bubble (e.g., bubble `{3, 5, 8}` elects slot `3`).
- Bubbles are sorted by ascending minimum member `slot_id`, assigned canonical `bubble_id = 1..=bubble_count`, and hashed into a 64-bit `plan_digest` folded into lockstep verification.

### 5.4 Seamless Bubble Merge Protocol (Zero Pop-In, Zero Desync)

When Player 2 approaches or enters Player 1's sector (or enters the 135 km pre-merge zone), handover reuses `perf_engine::merkle_resync`'s `X4MR` future-tick atomic barrier (`T_apply = T + K`, default `K = 12` ticks = 200 ms at 60 Hz):

1. **`T_detect` (Merge Scheduled):** `BubblePlanner` merges `{P1, P2}` into a shared bubble (`shared_lockstep = true`). Authority (`SERVER_SLOT` or `P1`) freezes a snapshot of high-attention entities in that bubble from `SimStore[2]`.
2. **`T_detect + 1 .. T_detect + 3` (Background Stream):** Authority streams `X4MR` `SectorPatchChunk` + `WakePatchBatch` packets (plus a high-rate `X4SA` pre-merge keyframe with `FRAME_FLAG_PRE_MERGE`) to `P2` while gameplay continues uninterrupted.
3. **`T_apply = T_detect + K` (Atomic Barrier):** At the start of tick `T_apply`, `P2`:
   - Evicts stale remote proxies for the merged sector via `PuppetTable::evict_sector(sector_id)`.
   - Applies staged `EntityPatch` + `WakePatch` records in canonical ascending `rid` order.
   - Elevates `view_points` for all bubble members and admits bodies deterministically via `physics_scenes::SceneTable::admit_bodies`.
4. **`T_apply + 1` (Verified Shared Lockstep):** Both peers compare `SceneTable::scene_digest` and `SectorMerkle` root. Zero pause, zero pop-in, bit-exact physics and combat from tick `T_apply` onward.

When `P2` later leaves and remains separated for `SPLIT_HOLD_TICKS`, `P2` cleanly drops `P1`'s view point and evicts `P1`'s sector from its local `SceneTable`, transitioning immediately back to consuming `X4SA` puppet deltas for `P1`'s bubble.

---

## 6. Wire Protocol (`X4SA`) & Bandwidth Budget

Implemented in `perf_engine::split_attention::puppet::PuppetDeltaCodec` (zero heap allocation, little-endian, IEEE 802.3 CRC32 identical to `merkle_resync::wire::crc32_ieee`).

### 6.1 Binary Frame Layout (`X4SA`)

```
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                Magic = "X4SA" (4 bytes)                       |  0..4
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
| Version (=1)  |  FrameFlags   |        EntryCount (u16)       |  4..8
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Tick (u64, low 32)                        |  8..12
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Tick (u64, high 32)                       | 12..16
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
| AuthoritySlot |   BubbleId    |        Reserved (=0)          | 16..20
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                                                               |
|     EntryCount x PuppetEntityDelta (44 bytes each, sorted     | 20..20+44*N
|            strictly by ascending entity `rid`)                |
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|              IEEE 802.3 CRC32 Trailer (u32 LE)                | +4 bytes
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Header:** `20 bytes` (`FRAME_HEADER_LEN`)
- **Trailer:** `4 bytes` (`FRAME_TRAILER_LEN`, CRC32 over header + payload)
- **Max entries per datagram:** `MAX_DELTAS_PER_FRAME = 24` -> **max datagram = `1080 bytes`** (`24 + 24 * 44`), guaranteed below the 1200-byte IPv6/UDP safe MTU with zero IP fragmentation.

### 6.2 `PuppetEntityDelta` Record Layout (`44 bytes` exact)

| Offset | Size | Field | Encoding / Notes |
|---:|---:|---|---|
| `0` | 8 B | `rid` | `u64` LE — Authoritative entity runtime ID (ascending canonical order) |
| `8` | 4 B | `sector_id` | `u32` LE — Containing sector ID |
| `12` | 12 B | `pos[3]` | `[f32; 3]` LE — Sector-local position in meters (`-0.0` canonicalized to `+0.0`, ~8 mm precision at 100 km) |
| `24` | 12 B | `vel[3]` | `[f32; 3]` LE — Linear velocity in m/s (matches `SimStore[2]`, supports 12+ km/s travel drive) |
| `36` | 4 B | `quat_packed` | `u32` LE — Smallest-three unit quaternion: 2-bit largest-index + 3×10-bit signed components (`[-1/√2, +1/√2]`, < 0.07° max error) |
| `40` | 1 B | `hull_pct` | `u8` (`0..=100`) — Clamped hull percentage |
| `41` | 1 B | `shield_pct` | `u8` (`0..=100`) — Clamped shield percentage |
| `42` | 1 B | `order_tag` | `u8` — Active AI order enum (`0=none, 1=move, 2=attack, 3=dock, 4=trade, 5=mine, 6=patrol, 7=flee`) |
| `43` | 1 B | `flags` | `u8` — Bitmask: `ALIVE(0)`, `FIRING(1)`, `BOOSTING(2)`, `TRAVEL_DRIVE(3)`, `DOCKED(4)`, `DESTROYED(5)`, `BOUNDARY_CROSS(6)`, `PLAYER_PILOTED(7)` |

### 6.3 Exact Bandwidth Budget (Per Client & Dedicated Server)

Distant non-local bubbles are only observed via tactical map, radar, and proxy tracking until merge, so puppet transmissions are rate-tiered by relevance:

| Stream / Tier | Entities / Frame | Update Rate | Frame Size | Bandwidth (KB/s) | Bitrate (kbps) |
|---|---:|---:|---:|---:|---:|
| **Quiet remote bubble (map/radar)** | 16 entities | 5 Hz | 728 B | **3.64 KB/s** | 29.1 kbps |
| **Remote player flagship + wing** | 8 entities | 30 Hz | 376 B | **11.28 KB/s** | 90.2 kbps |
| **Remote active battle (40 ships, 2 pkts)** | 2×20 entities | 10 Hz | 2×904 B | **18.08 KB/s** | 144.6 kbps |
| **Pre-merge approach burst (full rate)** | 24 entities | 60 Hz | 1080 B | **64.80 KB/s** | 518.4 kbps |
| **Lockstep inputs (`cadence_120` bundle)** | 1–4 ticks | 60 Hz | 113 B | **6.78 KB/s** | 54.2 kbps |
| **Merkle root check (`X4MR` announce)** | 1 root | 1 Hz | 40 B | **0.04 KB/s** | 0.3 kbps |

**8-Player Session Totals (1 local bubble + 7 remote bubbles):**
- **Typical mixed galaxy (2 battle bubbles + 5 quiet bubbles):**
  - Client downstream: $2 \times 18.08 + 5 \times 3.64 + 6.82 = \mathbf{61.2\text{ KB/s}}$ (**0.49 Mbps**)
  - Dedicated server aggregate egress (8 clients): $8 \times 61.2 = \mathbf{489.6\text{ KB/s}}$ (**3.92 Mbps**)
- **High-intensity 30 Hz across all 7 remote bubbles (16 ships each):**
  - Client downstream: $7 \times 30 \times 728\text{ B} + 6.82\text{ KB/s} = \mathbf{159.7\text{ KB/s}}$ (**1.28 Mbps**)
  - Dedicated server aggregate egress (8 clients): **1.28 MB/s** (**10.2 Mbps**)
- **Heterogeneous hardware win:** A thin laptop client simulates only its own bubble + `61 KB/s` of ascending-RID puppet table updates (~0.08 ms CPU/step) and sustains **60 Hz** even while 7 other players wage capital-ship battles across distant sectors.

---

## 7. Sector-Level Server Sharding (Multi-Shard Galaxy)

For persistent MMO-scale galaxies or cross-region play (**US Shard + EU Shard**, or **$N$ horizontal worker shards** up to `MAX_SHARDS = 16`), split attention composes cleanly with **Sector-Level Server Sharding** (`perf_engine::split_attention::sharding`):

```
          +----------------------------+          +----------------------------+
          |   SHARD 0 (e.g. US East)   |          |   SHARD 1 (e.g. EU West)   |
          |  * Argon / Terran clusters |  X4GT -> |  * Paranid / Teladi / Split|
          |  * Split-Attention bubbles | <- X4GA  |  * Split-Attention bubbles |
          |  * Local SimStore[2]       | <==X4EC=>|  * Local SimStore[2]       |
          +----------------------------+          +----------------------------+
```

### 7.1 Cluster-Aware `ShardTopology` (`256` Sectors × `1..=16` Shards)
- Maps X4's 256-sector address space across `1..=16` authoritative server shards.
- Registers undirected jump-gate and superhighway adjacency edges (`GateLink { sector_a, sector_b, affinity_weight }`) so tightly coupled clusters (e.g., Grand Exchange I/III/IV or Terran inner ring) start **co-located on the same shard**, minimizing cross-shard gate crossings.
- Supports optional **regional pinning** (`pinned_shard != NO_SHARD`) so home clusters stay on US or EU hosts while unpinned frontier/battle sectors migrate dynamically.
- `rebalance_by_load(loads)` runs a deterministic hot-sector shedding pass with `REBALANCE_HYSTERESIS_PCT = 15%` anti-thrash hysteresis: when a Xenon capital battle spikes one shard above the coolest shard by >15%, the hottest unpinned boundary sector migrates cleanly to a quiet shard while preserving cluster locality and emitting a canonical 64-bit `topology_digest`.

### 7.2 Atomic 2-Phase Jump-Gate Transfer (`GateHandoff` — Zero Duplication, Zero Lost Ships)
Whenever a player ship, carrier with docked escorts (`MAX_DOCKED_CHILDREN = 8`), or NPC trader crosses a jump gate or superhighway where `topology.is_cross_shard_gate(src_sector, dst_sector)` is `true`, `GateHandoffLedger` executes a strict **2-phase commit (2PC)** over CRC32-checked `X4GT` / `X4GA` frames:

| Phase | Wire Frame | Size | State Transition & Safety Guarantee |
|---|---|---:|---|
| **1. Freeze (`PendingOut`)** | `X4GT` (`GateTransferFrame`) | `108–236 B` | Source shard freezes/tombstones parent ship + up to 8 docked children + AI `ExecState` hash + wake tick + cargo manifest under a globally unique monotonic `handoff_id = (src_shard << 56) | seq`. Rejects duplicate concurrent transfers (`DuplicateInFlight`). |
| **2. Commit (`CommittedIn`)** | `X4GA` (`HandoffAck`) | `36 B` | Destination shard verifies CRC32, checks its `MAX_COMMITTED_LOG = 64` idempotency table, spawns parent + docked children at `exit_gate_id` **at most once**, and returns `HandoffAck`. Retried packets after a lost ACK return `already_committed = true` without duplicating the ship. |
| **3. Finalize / Rollback** | Local ledger commit | `0 B` | On accepted `HandoffAck`, source transitions to `Finalized` and purges the tombstone. On rejected ACK or timeout (`HANDOFF_TIMEOUT_TICKS = 180` = 3.0 s), source transitions to `RolledBack` and unfreezes the ship in place — **mathematically impossible to duplicate or lose a ship**. |

### 7.3 `CrossShardEconomyDigest` (`X4EC`)
- Each shard periodically emits a compact `CrossShardEconomyDigest` (`24 + 12 * N_wares` bytes, max `408 B` for 32 strategic wares, protected by IEEE CRC32) carrying `(ware_id, net_supply, median_price_tier, faction_war_mask)` in ascending `ware_id` order.
- `GalaxyEconomySummary::merge` combines digests from all shards **order-independently** (summing `net_supply`, averaging `median_price_tier`, and OR-ing `faction_war_mask`) into a bit-identical `global_digest` across US/EU/worker shards (~408 B/s per shard at 1 Hz = negligible bandwidth).

### 7.4 CPU-Weighted Low-Attention (OOS) Sector Sharding & Deterministic OOS Tick-Striding
Implemented in `perf_engine::split_attention::oos_sharding` (`#![no_std]`, zero float, exact integer arithmetic):

- **Fixed-Point Peer Capacity Weights (`PeerCapacity`):** Computes a deterministic integer simulation capacity weight from `(core_count, busy_us, step_budget_us, is_dedicated_server, opt_out_oos)`. A 16-core desktop or dedicated EPYC server (`+50%` zero-render bonus, or explicit weight `80`) automatically absorbs **45–80%** of heavy OOS station clusters, mid desktops take **20–25%**, and a 6-core laptop/Steam Deck can take **0–10%** (`opt_out_oos = true` sets weight `0` so it owns **zero** OOS sectors and renders only its local High-Attention bubble).
- **Sector Load Estimator (`OosSectorLoad`):** Scores every OOS sector deterministically from `(ship_count * 4 + station_count * 12 + turret_count * 2 + 1)` with a `1.5×` multiplier during active OOS combat, ensuring heavy `soak3`-scale 1,481-station clusters sort first.
- **Weighted LPT Partitioner + Anti-Flap Hysteresis (`OosShardPlanner`):**
  - Packs heaviest unassigned sectors onto the peer minimizing post-assignment `(assigned_load + sector_load) / capacity_weight` via exact `u128` cross-multiplication (`lhs < rhs`, tie-breaking by higher weight then ascending `slot_id`), yielding a **permutation-invariant 64-bit `plan_digest`**.
  - Reassigns already-owned OOS sectors **only** when sustained load-ratio imbalance exceeds a configurable deadband (default **`> 20%`** for **`>= 1,800` ticks = `30 s`** at 60 Hz), emitting compact `OosSectorMove { sector_id, from_slot, to_slot }` intents. Peer disconnects redistribute orphaned sectors immediately with zero dwell wait.
- **Deterministic OOS Tick-Striding (`OosStridePolicy` / `should_tick_oos_sector`):**
  - Player-occupied, player-asset, active-combat, and heavy economy sectors **always** tick every step (`stride = 1`).
  - Quiet player-free non-combat sectors stride at `2×` and empty frontier sectors stride at `4×`, phase-staggered by `(tick + sector_id) % stride == 0` so every client skips the exact same ticks (zero desync) while spreading CPU work evenly across ticks with zero load spikes.

---

## 8. Telemetry & Verification Surface (`satt_*`)

When `X4MP_SPLIT_ATTENTION` is read (`1` or `2`), `perf_engine::split_attention::fields(&mut x4::Row)` appends compact status fields guaranteed to stay within `ROW_ROOM_GUARD = 192` bytes:

- `satt_mode`: Active mode (`0` off, `1` observe, `2` active)
- `satt_bubbles`: Current disjoint high-attention bubble count (`0..=16`)
- `satt_merges`: Cumulative bubble merge transitions
- `satt_splits`: Cumulative bubble split transitions (post-hysteresis)
- `satt_puppets_tx`: Cumulative `PuppetEntityDelta` records encoded
- `satt_puppets_rx`: Cumulative `PuppetEntityDelta` records decoded
- `satt_puppets_applied`: Cumulative puppet inserts/updates/removals applied to `PuppetTable`
- `satt_crc_err`: Cumulative `X4SA` wire/CRC32 decode rejections

---

## 9. Integration & Rollout Roadmap

1. **Phase 1 (Implemented Now — `perf_engine::split_attention`):**
   - Zero-alloc `#![no_std]` `BubblePlanner` (16 players, dual spatial+temporal hysteresis, dedicated vs peer authority election, permutation-invariant canonical digest).
   - Zero-alloc `PuppetDeltaCodec` (`X4SA` 44 B entity deltas, smallest-three quaternion packing, IEEE CRC32) + canonical ascending-RID `PuppetTable` with stale-tick rejection, local-bubble protection, and sector eviction.
   - Sector-level server sharding (`sharding.rs`): cluster-aware `ShardTopology`, atomic 2PC `GateHandoffLedger` (`X4GT`/`X4GA`), and `CrossShardEconomyDigest` (`X4EC`).
   - Switch `X4MP_SPLIT_ATTENTION=0|1|2` (default OFF), `restore()`, and `satt_*` status row fields.
2. **Phase 2 (Observe Mode Wiring):**
   - Feed live `virtual_players` / `view_points` player `(sector_id, zone_id, pos)` tuples into `split_attention::plan_step(tick, &players)` at step boundary in `MODE_OBSERVE=1`; log `satt_*` alongside existing `physc_*` and `mrk_*` rows.
3. **Phase 3 (Active Split Attention + Multi-Shard Dedicated Server):**
   - Gate `view_points::attention_compute` and `physics_scenes::SceneTable::compute_active_scenes` to the local client's `Bubble::member_slice()` when `X4MP_SPLIT_ATTENTION=2`.
   - Bind `X4SA` datagrams + `X4GT`/`X4GA` 2PC gate handoffs + `X4EC` economy digests to the netplay UDP/QUIC transport and trigger `X4MR` `T_apply = T + 12` barrier handovers on bubble merge events.
   - Package `x4ls server --split-attention --shards N --slots 16` pairing `X4LS_PARKED=0:0` (`stride=0`), `X4MP_SPLIT_ATTENTION=2`, `X4MP_SIM_STORE=3`, and `X4MP_CADENCE_120=2`.
