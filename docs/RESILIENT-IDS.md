# Resilient ID Partitioning & Creator-Keyed Runtime IDs (`X4MP_RESILIENT_IDS`)

## 1. Problem: Why a `+1` Allocation Offset Breaks Vanilla `AutoIDMap`

X4 assigns every `XLib::IDBase<U::UniverseID>` from one global FIFO free list (`g_UniverseIDMap`,
`AssignNewID`), encoding `(generation16 << 25) | slot25` across 32 blocks of $2^{20}$ slots (see
`docs/native/history/runtime_ids.md` and `src/native/rust/engine/determinism/creation/runtime_ids/`).
Although `runtime_ids` isolates UI (`block 31`), view (`block 30`), and hot-joiner load (`block 29`)
allocations and suppresses free-list recycling on the shared list (`blocks 0..28`), a single unrouted
or extra shared allocation on one client permanently shifts `head` by `+1`. Every subsequent ship,
station, bullet, MD cue, and AI script across the entire galaxy then receives a shifted `runtime_id`,
poisoning order-dependent hashes, seeds, and Merkle roots until a full reload.

The **3-Layer Cascade-Proof Runtime ID Architecture** in
`src/native/rust/perf_engine/src/resilient_ids/` eliminates global counter coupling in three progressive
layers while staying `#![no_std]`, `#![forbid(unsafe_code)]`, zero-heap-allocation, and strictly
**LuaJIT `double`-exact (`< 2^53`)**.

---

## 2. 53-Bit LuaJIT-Exact Namespace Layout

X4's LuaJIT scripting layer stores runtime IDs as IEEE-754 `double` numbers, which represent integers
without precision loss strictly below `LUA_EXACT_ID_LIMIT = 1u64 << 53` (`9_007_199_254_740_992`;
matches `EXACT_INDEX_LIMIT` in `runtime_ids/lua_export.rs`). Meanwhile, every vanilla / save-loaded X4
`AutoIDMap` ID fits inside 41 bits (`VANILLA_ID_LIMIT = 1u64 << 41`, 16-bit generation + 25-bit slot).

Resilient IDs use the top 3 exact bits (`bits 52..=50`) as a self-describing lane tag so every
generated ID satisfies `VANILLA_ID_LIMIT <= rid < LUA_EXACT_ID_LIMIT` and `(rid as f64) as u64 == rid`:

```text
Bit:  63..53   52..50        49..42         41..36         35..32        31..0
     +-------+----------+--------------+--------------+--------------+--------------+
     | 000.. | tag (3b) |  sector (8b) |  owner (6b)  | category(4b) |   seq (32b)  |  Layer 1 Pool
     +-------+----------+--------------+--------------+--------------+--------------+
     | 000.. | tag (3b) |  sector (8b) |           hash payload (42b, != 0)         |  Layer 2 Creator
     +-------+----------+--------------+--------------------------------------------+
     | 000.. |   111    |                local proxy payload (50b, != 0)            |  Layer 3 Local
     +-------+----------+-----------------------------------------------------------+
     | 000.. |   000    | 000000000 |    gen (16b)    |          slot (25b)         |  X4 Vanilla
     +-------+----------+-----------+-----------------+-----------------------------+
```

| `tag` (`bits 52..=50`) | Namespace / Layer | Description |
| :--- | :--- | :--- |
| `0b000` (`0`) | X4 Vanilla (`< 2^41`) | Existing save-loaded & vanilla `AutoIDMap` IDs (100% untouched & disjoint) |
| `0b001` (`1`) | Layer 1 — `Ephemeral` Pool | Bullets, projectiles, crates, mass-traffic, drones, wrecks |
| `0b010` (`2`) | Layer 1 — `Persistent` Pool | Ships, NPCs, fleets, AI orders |
| `0b011` (`3`) | Layer 1 — `Structural` Pool | Stations, modules, gates, MD cues, sector objects |
| `0b100` (`4`) | Layer 2 — Creator `Ephemeral` | Creator-keyed deterministic ephemeral IDs (zero intra-sector cascade) |
| `0b101` (`5`) | Layer 2 — Creator `Persistent` | Creator-keyed deterministic persistent IDs |
| `0b110` (`6`) | Layer 2 — Creator `Structural` | Creator-keyed deterministic structural IDs |
| `0b111` (`7`) | Layer 3 — `TranslatedLocal` | Hybrid dedicated server / split-attention local proxy IDs |

Because `tag` is embedded directly in bits `52..=50`, `classify_rid(rid)` identifies any ID's layer,
persistence tier, and sector bucket in O(1) bitwise instructions with zero table lookups.

---

## 3. The 3 Cascade-Proof Layers

### Layer 1 — Partitioned ID Pools (`pools.rs`)
- **Persistence Isolation (`PersistenceClass`):** `Ephemeral` objects (`Bullet`, `Projectile`, `Crate`,
  `MassTraffic`, `Drone`, `Wreck`) draw from `tag = 1`. Even `+100` extra bullets can **never** shift a
  `Ship` (`tag = 2`) or `Station` / `MissionCue` (`tag = 3`).
- **Sector & Owner Isolation (`LaneKey`):** Each `(class, sector_slot[0..=255], owner_slot[0..=63],
  category[0..=15])` lane maintains its own 32-bit monotonic sequence counter (`1..=u32::MAX`, >4.29B
  IDs per lane). A `+1` allocation offset inside Argon Prime (`sector 1`) **cannot** shift any ID in
  Grand Exchange or any other sector (`sectors 2..=255`).
- **Fail-Closed Overflow:** Fixed-size `.bss` `PartitionedPoolTable<1024>` refuses to wrap on `u32::MAX`
  (`PoolError::LaneExhausted`) or overflow its probe window (`PoolError::TableFull`).

### Layer 2 — Creator-Keyed Deterministic IDs (`creator_hash.rs`)
- **Zero Intra-Sector Cascade:** `assign_creator_id_in_lane(class, sector_slot, tick, creator_rid,
  class_id, per_creator_seq, is_occupied)` derives a non-zero 42-bit payload via `x4::lockstep::mix`
  (SplitMix64 bijective finalizer) over each key component independently.
- If **Ship A** fires 1 extra bullet (or skips 1 spawn) on tick `T`, **Ship B** on tick `T`, **Ship C**
  on tick `T+1`, and even **Ship A** on tick `T+1` all receive **bit-identical `runtime_id`s** on every
  client.
- **Deterministic Bounded Collision Probing:** If `is_occupied(candidate)` is `true`, probing steps up
  to `MAX_PROBE_STEPS = 64` using an odd golden-ratio stride (`PROBE_STRIDE`, coprime to $2^{42}$) so
  both clients deterministically select the exact same fallback ID, failing closed with
  `CreatorHashError::ProbeExhausted` if all 64 candidates are occupied.
- **Zero-Allocation Sequence Ring (`CreatorSeqRing<512>`):** O(1) open-addressed table mapping
  `(tick, creator_rid, class_id) -> per_creator_seq` that lazily recycles stale slots (`slot.tick <
  tick`) with zero O(N) tick-boundary sweeps.

### Layer 3 — Merkle Orphan Reconciliation & Hybrid `RidTranslationTable` (`reconcile.rs`)
- **Merkle Orphan Quarantine (`reconcile_sector_rids`):** Compares `host_rids` vs `client_rids` for a
  diverging sector in canonical ascending `rid` order:
  - `OrphanClass::EphemeralOrphan` → emits `DeleteOrphan` (client-only extra bullet/crate) or
    `SpawnMissingWithExactRid` (host-only missing ephemeral). Bridges directly into
    `merkle_resync::DiffBatch` (`DiffKind::RemoveClientOnly` / `DiffKind::Entity`) so `X4MR` heals the
    sector in place with **0 cascade** and **0 full reload**.
  - `OrphanClass::PersistentMismatch` → checks `RidTranslationTable` for an active `host_rid <->
    local_rid` link and emits `RemapPersistent` when matched; otherwise fails closed with
    `EscalateReload(UnmappedPersistentMismatch)`.
  - `OrphanClass::StructuralDivergence` (stations, modules, gates, MD cues, or unpartitioned vanilla
    `< 2^41` shifts) → emits `EscalateReload` → `DiffKind::StructuralUnrepairable(rid)`, guaranteeing
    `DiffBatch::apply_in_place` aborts fail-closed into full save resync.
- **Bidirectional `RidTranslationTable<512>`:** O(1) open-addressed forward (`server_rid -> local_rid`)
  and reverse (`local_rid -> server_rid`) tables with monotonic generation tags and O(1)-stack in-place
  tombstone compaction (automatically triggered at `CAP / 4` tombstones). Includes direct helpers
  `translate_puppet_to_local` and `translate_puppet_to_server` for `split_attention::puppet::PuppetEntityDelta`.

---

## 4. Switch, Telemetry & `perf_engine/src/lib.rs` Wiring

- **Environment Switch:** `X4MP_RESILIENT_IDS` (default `0` = OFF):
  - `0`: Disabled (zero overhead, classic `AutoIDMap` shared free-list).
  - `1`: Shadow-verify (`MODE_SHADOW`) — computes Layer 1/2 IDs and records `shadow_rid <-> vanilla_rid`
    in `RidTranslationTable` alongside X4's `AutoIDMap` without altering live X4 allocation.
  - `2`: Active (`MODE_ACTIVE`) — partitioned/creator-keyed assignment and Layer 3 reconciliation active.
- **Status Row Fields (`fields(row)`):** `rid_mode`, `rid_ephem`, `rid_persist`, `rid_creator`,
  `rid_probes`, `rid_healed`, `rid_escalated` (~92 bytes, well inside `ROW_ROOM_GUARD = 192`).

### Exact `perf_engine/src/lib.rs` Wiring Snippet

```rust
// 1. Module declaration (alphabetical among completed modules):
#[allow(dead_code, unused_imports)]
pub mod resilient_ids;

// 2. Inside restore_all():
ok &= resilient_ids::restore();

// 3. Inside write_rows(row: &mut Row<'_>):
if resilient_ids::mode() != 0 {
    append_if_room(row, resilient_ids::fields);
}
```

---

## 5. Wave 3 Integration Plan

### A. Wiring `engine/determinism/creation/runtime_ids/assign_apply.rs`
1. **Shadow Mode (`X4MP_RESILIENT_IDS=1`):** Inside `assign_apply::assign(object, caller)` after
   `created_assign_execute` returns `vanilla_rid`, when `route == ROUTE_SHARED`, classify the caller
   stack / component type into `(sector_slot, owner_slot, EntityCategory)` and call
   `perf_engine::resilient_ids::shadow_record_vanilla(vanilla_rid, sector_slot, owner_slot, category)`.
   Verify zero drift across clients via `PartitionedPoolTable::digest()` at gate boundaries without
   altering X4's live `AutoIDMap` slots.
2. **Active Mode (`X4MP_RESILIENT_IDS=2`) — Two Complementary Paths:**
   - **Native `AutoIDMap` Block Sub-Pools:** Extend `lists_apply::list_in` / `list_out` to carve
     dedicated X4 `AutoIDMap` blocks (e.g. blocks `24..=28` for ephemeral categories, blocks `1..=23`
     partitioned by sector bucket) under X4's recursive map lock so even native C++ `Find(id)` calls stay
     isolated per persistence class and sector.
   - **Boundary Translation (`RidTranslationTable`):** For hybrid/dedicated-server and creator-keyed
     spawns, allow each client's local X4 `AutoIDMap` to allocate freely (`local_rid < 2^41` or
     `pack_translated_local_rid`), bind `server_rid <-> local_rid` inside `RidTranslationTable` on
     `AssignNewID` and evict it in `remove_apply::remove_call`. All network messages (`X4MR`, `X4SA`),
     Lua scripts, and Merkle digests speak canonical 53-bit Resilient IDs while X4's internal pointer
     lookup uses `local_rid`.

### B. Pairing with `merkle_resync` (`X4MR`)
When `AsyncResyncSession` identifies a diverging sector mask (`SubtreeRequest`), run
`resilient_ids::reconcile_sector(sector_id, &host_rids, &client_rids)` before streaming full sector
state:
- If `!plan.needs_reload()`, push `plan.push_to_diff_batch(&mut batch)` directly into `X4MR`
  `SectorPatchChunk` / `DiffBatch` to delete client-only ephemeral orphans and spawn missing ephemeral
  entities with their exact canonical IDs at `T_apply` — **zero pause, zero reload**.
- If `plan.needs_reload()`, the emitted `DiffKind::StructuralUnrepairable` automatically triggers
  `BARRIER_STAGE_ESCALATE` into the existing full save-reload fallback.

### C. Pairing with `split_attention::puppet` (`X4SA`)
When a hybrid dedicated server or remote bubble authority streams `PuppetEntityDelta` frames:
- On receive (`split_attention::receive_puppet_frame`), translate incoming canonical `server_rid`s via
  `RidTranslationTable::translate_puppet_to_local` when binding proxies to local X4 visuals, and evict
  mappings on `ENTITY_FLAG_DESTROYED` or `evict_puppet_sector`.
- Because `RidTranslationTable` decouples `server_rid` from each client's `AutoIDMap`, distant bubbles
  and sharded clients never share global `AutoIDMap` free-list counters.
