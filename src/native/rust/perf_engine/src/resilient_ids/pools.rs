//! Layer 1 — Partitioned 53-bit LuaJIT-exact runtime ID pools (`no_std`, zero heap allocation).
//! Isolates ephemeral spawns, sectors, and owners into disjoint lanes strictly below `2^53`.

use x4::lockstep;

/// Strict upper bound for exact integer representation in IEEE-754 `f64` / LuaJIT `double` (`2^53`).
pub const LUA_EXACT_ID_LIMIT: u64 = 1u64 << 53;
/// Upper bound of X4's vanilla `AutoIDMap` IDs (`16`-bit generation `<< 25 | 25`-bit slot `< 2^41`).
pub const VANILLA_ID_LIMIT: u64 = 1u64 << 41;

/// Bit shift of the 3-bit namespace/persistence lane tag (`bits 52..=50`).
pub const TAG_SHIFT: u32 = 50;
/// Mask for the 3-bit namespace/persistence lane tag.
pub const TAG_MASK: u64 = 0x7;
/// Bit shift of the 8-bit sector bucket (`bits 49..=42`, matching `merkle_resync::MAX_SECTORS`).
pub const SECTOR_SHIFT: u32 = 42;
/// Mask for the 8-bit sector bucket (`0..=255`).
pub const SECTOR_MASK: u64 = 0xff;
/// Bit shift of the 6-bit owner bucket (`bits 41..=36`, `0` = world/AI, `1..=63` = players/factions).
pub const OWNER_SHIFT: u32 = 36;
/// Mask for the 6-bit owner bucket (`0..=63`).
pub const OWNER_MASK: u64 = 0x3f;
/// Bit shift of the 4-bit entity category nibble (`bits 35..=32`).
pub const CATEGORY_SHIFT: u32 = 32;
/// Mask for the 4-bit entity category nibble (`0..=15`).
pub const CATEGORY_MASK: u64 = 0xf;
/// Mask for the 32-bit per-lane monotonic sequence number (`bits 31..=0`).
pub const SEQ_MASK: u64 = 0xffff_ffff; // x4_build_table: not an RVA

/// Namespace tag `0`: vanilla or save-loaded X4 `AutoIDMap` IDs (`< 2^41`).
pub const LANE_TAG_VANILLA: u8 = 0;
/// Namespace tag `1`: Layer 1 partitioned ephemeral pool (bullets, crates, drones, mass-traffic).
pub const LANE_TAG_EPHEMERAL: u8 = 1;
/// Namespace tag `2`: Layer 1 partitioned persistent pool (ships, NPCs, fleets, trade orders).
pub const LANE_TAG_PERSISTENT: u8 = 2;
/// Namespace tag `3`: Layer 1 partitioned structural pool (stations, modules, gates, MD cues).
pub const LANE_TAG_STRUCTURAL: u8 = 3;
/// Namespace tag `4`: Layer 2 creator-keyed deterministic ephemeral IDs.
pub const LANE_TAG_CREATOR_EPHEMERAL: u8 = 4;
/// Namespace tag `5`: Layer 2 creator-keyed deterministic persistent IDs.
pub const LANE_TAG_CREATOR_PERSISTENT: u8 = 5;
/// Namespace tag `6`: Layer 2 creator-keyed deterministic structural IDs.
pub const LANE_TAG_CREATOR_STRUCTURAL: u8 = 6;
/// Namespace tag `7`: Layer 3 hybrid/sharded locally translated proxy IDs.
pub const LANE_TAG_TRANSLATED_LOCAL: u8 = 7;

/// Maximum valid 6-bit owner slot index (`0..=63`).
pub const MAX_OWNER_SLOT: u8 = 63;
/// Default power-of-two capacity of active `(class, sector, owner, category)` lanes in `.bss`.
pub const DEFAULT_POOL_LANES: usize = 1024;
/// Maximum open-addressing probe steps before reporting `PoolError::TableFull`.
const MAX_LANE_PROBES: usize = 32;
/// Domain salt for hashing active pool lane states into a lockstep digest.
const POOL_DIGEST_SALT: u64 = 0x5834_5249_4450_4f4c; // x4_build_table: not an RVA

/// Persistence lifetime tier separating short-lived entities from long-lived simulation graph nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PersistenceClass {
    /// Short-lived objects (bullets, crates, mass-traffic, drones, wrecks); never shifts ships/stations.
    Ephemeral = 1,
    /// Long-lived mobile actors (ships, NPCs, pilots, fleets, orders).
    Persistent = 2,
    /// Structural world graph entities (stations, modules, gates, MD cues, sectors).
    Structural = 3,
}

impl PersistenceClass {
    /// Return the Layer 1 pooled namespace tag (`1..=3`) for this persistence class.
    pub const fn pool_tag(self) -> u8 {
        match self {
            Self::Ephemeral => LANE_TAG_EPHEMERAL,
            Self::Persistent => LANE_TAG_PERSISTENT,
            Self::Structural => LANE_TAG_STRUCTURAL,
        }
    }

    /// Return the Layer 2 creator-keyed namespace tag (`4..=6`) for this persistence class.
    pub const fn creator_tag(self) -> u8 {
        match self {
            Self::Ephemeral => LANE_TAG_CREATOR_EPHEMERAL,
            Self::Persistent => LANE_TAG_CREATOR_PERSISTENT,
            Self::Structural => LANE_TAG_CREATOR_STRUCTURAL,
        }
    }

    /// Return `true` when this class is ephemeral and safe for in-place orphan healing.
    pub const fn is_ephemeral(self) -> bool {
        matches!(self, Self::Ephemeral)
    }
}

/// Entity category nibble (`0..=15`) mapping each X4 object kind to its persistence class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EntityCategory {
    /// Ephemeral weapon bolt or beam projectile.
    Bullet = 0,
    /// Ephemeral missile, mine, or countermeasure projectile.
    Projectile = 1,
    /// Ephemeral floating ware crate or lockbox drop.
    Crate = 2,
    /// Ephemeral civilian mass-traffic vehicle.
    MassTraffic = 3,
    /// Ephemeral defense, cargo, or repair drone.
    Drone = 4,
    /// Ephemeral temporary wreck or debris chunk.
    Wreck = 5,
    /// Persistent space ship.
    Ship = 6,
    /// Persistent NPC pilot, captain, or crew member.
    Npc = 7,
    /// Persistent fleet or subordinate assignment record.
    Fleet = 8,
    /// Persistent AI order or trade reservation object.
    Order = 9,
    /// Structural station container.
    Station = 10,
    /// Structural station build module or dock bay.
    Module = 11,
    /// Structural jump gate, accelerator, or superhighway entry.
    Gate = 12,
    /// Structural Mission Director (MD) cue instance.
    MissionCue = 13,
    /// Structural sector or zone spatial node.
    SectorObject = 14,
    /// Fallback structural entity category.
    GenericStructural = 15,
}

impl EntityCategory {
    /// Convert a 4-bit raw category code (`0..=15`) into an `EntityCategory`.
    pub const fn from_u8(raw: u8) -> Self {
        match raw & 0x0f {
            0 => Self::Bullet,
            1 => Self::Projectile,
            2 => Self::Crate,
            3 => Self::MassTraffic,
            4 => Self::Drone,
            5 => Self::Wreck,
            6 => Self::Ship,
            7 => Self::Npc,
            8 => Self::Fleet,
            9 => Self::Order,
            10 => Self::Station,
            11 => Self::Module,
            12 => Self::Gate,
            13 => Self::MissionCue,
            14 => Self::SectorObject,
            _ => Self::GenericStructural,
        }
    }

    /// Return the `PersistenceClass` owning this entity category.
    pub const fn persistence_class(self) -> PersistenceClass {
        match self {
            Self::Bullet | Self::Projectile | Self::Crate | Self::MassTraffic | Self::Drone | Self::Wreck => {
                PersistenceClass::Ephemeral
            }
            Self::Ship | Self::Npc | Self::Fleet | Self::Order => PersistenceClass::Persistent,
            Self::Station
            | Self::Module
            | Self::Gate
            | Self::MissionCue
            | Self::SectorObject
            | Self::GenericStructural => PersistenceClass::Structural,
        }
    }
}

/// Decoded namespace origin and metadata extracted in O(1) from any 64-bit runtime ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidOrigin {
    /// Vanilla or save-loaded X4 `AutoIDMap` runtime ID (`1..2^41`).
    Vanilla,
    /// Layer 1 partitioned monotonic pool ID (`bits 52..=50 in 1..=3`).
    Pool {
        /// Persistence tier owning this lane.
        class: PersistenceClass,
        /// Sector bucket (`0..=255`).
        sector_slot: u8,
        /// Owner bucket (`0..=63`).
        owner_slot: u8,
        /// Entity category nibble (`0..=15`).
        category: EntityCategory,
        /// 1-based monotonic sequence inside this lane.
        seq: u32,
    },
    /// Layer 2 creator-keyed deterministic hash ID (`bits 52..=50 in 4..=6`).
    CreatorKeyed {
        /// Persistence tier owning this lane.
        class: PersistenceClass,
        /// Sector bucket (`0..=255`).
        sector_slot: u8,
        /// Non-zero 42-bit deterministic hash payload.
        payload: u64,
    },
    /// Layer 3 hybrid/sharded local proxy ID (`bits 52..=50 == 7`).
    TranslatedLocal {
        /// Non-zero 50-bit local proxy payload.
        payload: u64,
    },
    /// Zero, above LuaJIT `2^53` exact ceiling, or reserved gap (`2^41..2^50`).
    Invalid,
}

/// Return `true` when `rid` is non-zero and strictly below the `2^53` LuaJIT `double` exact ceiling.
#[inline]
pub const fn is_lua_exact(rid: u64) -> bool {
    rid != 0 && rid < LUA_EXACT_ID_LIMIT
}

/// Pack a Layer 1 partitioned pool ID from its lane coordinates and 1-based `seq` (`seq != 0`).
pub const fn pack_pool_rid(lane: LaneKey, seq: u32) -> u64 {
    let tag = lane.class.pool_tag() as u64;
    let sector = lane.sector_slot as u64;
    let owner = (lane.owner_slot as u64) & OWNER_MASK;
    let cat = (lane.category as u64) & CATEGORY_MASK;
    (tag << TAG_SHIFT)
        | (sector << SECTOR_SHIFT)
        | (owner << OWNER_SHIFT)
        | (cat << CATEGORY_SHIFT)
        | (seq as u64)
}

/// Decode any 64-bit runtime ID into its `RidOrigin` in O(1) bitwise instructions.
pub const fn classify_rid(rid: u64) -> RidOrigin {
    if !is_lua_exact(rid) {
        return RidOrigin::Invalid;
    }
    let tag = ((rid >> TAG_SHIFT) & TAG_MASK) as u8;
    let sector_slot = ((rid >> SECTOR_SHIFT) & SECTOR_MASK) as u8;
    match tag {
        LANE_TAG_VANILLA => {
            if rid < VANILLA_ID_LIMIT {
                RidOrigin::Vanilla
            } else {
                RidOrigin::Invalid
            }
        }
        LANE_TAG_EPHEMERAL | LANE_TAG_PERSISTENT | LANE_TAG_STRUCTURAL => {
            let class = match tag {
                LANE_TAG_EPHEMERAL => PersistenceClass::Ephemeral,
                LANE_TAG_PERSISTENT => PersistenceClass::Persistent,
                _ => PersistenceClass::Structural,
            };
            let owner_slot = ((rid >> OWNER_SHIFT) & OWNER_MASK) as u8;
            let category = EntityCategory::from_u8(((rid >> CATEGORY_SHIFT) & CATEGORY_MASK) as u8);
            let seq = (rid & SEQ_MASK) as u32;
            if seq == 0 {
                RidOrigin::Invalid
            } else {
                RidOrigin::Pool { class, sector_slot, owner_slot, category, seq }
            }
        }
        LANE_TAG_CREATOR_EPHEMERAL | LANE_TAG_CREATOR_PERSISTENT | LANE_TAG_CREATOR_STRUCTURAL => {
            let class = match tag {
                LANE_TAG_CREATOR_EPHEMERAL => PersistenceClass::Ephemeral,
                LANE_TAG_CREATOR_PERSISTENT => PersistenceClass::Persistent,
                _ => PersistenceClass::Structural,
            };
            let payload = rid & ((1u64 << SECTOR_SHIFT) - 1);
            if payload == 0 {
                RidOrigin::Invalid
            } else {
                RidOrigin::CreatorKeyed { class, sector_slot, payload }
            }
        }
        LANE_TAG_TRANSLATED_LOCAL => {
            let payload = rid & ((1u64 << TAG_SHIFT) - 1);
            if payload == 0 { RidOrigin::Invalid } else { RidOrigin::TranslatedLocal { payload } }
        }
        _ => RidOrigin::Invalid,
    }
}

/// Partition coordinate identifying one independent monotonic ID lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneKey {
    /// Persistence tier owning this lane.
    pub class: PersistenceClass,
    /// Sector bucket (`0..=255`).
    pub sector_slot: u8,
    /// Owner bucket (`0..=63`).
    pub owner_slot: u8,
    /// Entity category (`0..=15`).
    pub category: EntityCategory,
}

impl LaneKey {
    /// Construct a `LaneKey` deriving its `PersistenceClass` automatically from `category`.
    pub const fn for_category(sector_slot: u8, owner_slot: u8, category: EntityCategory) -> Self {
        Self { class: category.persistence_class(), sector_slot, owner_slot, category }
    }

    /// Pack `(class, sector_slot, owner_slot, category)` into a non-zero 32-bit table key.
    pub const fn packed(self) -> u32 {
        ((self.class.pool_tag() as u32) << 18)
            | ((self.sector_slot as u32) << 10)
            | (((self.owner_slot & MAX_OWNER_SLOT) as u32) << 4)
            | ((self.category as u32) & 0x0f)
    }
}

/// Fail-closed error returned by `PartitionedPoolTable` when a lane or table cannot allocate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolError {
    /// Owner slot exceeded `MAX_OWNER_SLOT` (`63`).
    InvalidOwnerSlot,
    /// Lane monotonic sequence reached `u32::MAX` (refuses to wrap or spill into another lane).
    LaneExhausted,
    /// Fixed-size lane table probe window filled before finding an open slot.
    TableFull,
}

/// One fixed-size slot in `PartitionedPoolTable`.
#[derive(Clone, Copy, Debug)]
struct LaneSlot {
    /// Packed `LaneKey` (`0` when empty).
    key_packed: u32,
    /// Next 1-based sequence number to hand out (`1..=u32::MAX`, `0` when exhausted after `u32::MAX`).
    next_seq: u32,
    /// `true` once this lane has allocated `u32::MAX` and cannot issue any further IDs.
    exhausted: bool,
}

impl LaneSlot {
    /// Empty unused lane slot for const `.bss` initialization.
    const EMPTY: Self = Self { key_packed: 0, next_seq: 0, exhausted: false };
}

/// Fixed-capacity `#![no_std]` partitioned allocator isolating `(class, sector, owner, category)` lanes.
#[derive(Clone, Copy, Debug)]
pub struct PartitionedPoolTable<const CAP: usize = DEFAULT_POOL_LANES> {
    /// Open-addressed backing array (`CAP` must be a non-zero power of two).
    slots: [LaneSlot; CAP],
    /// Number of active lanes currently tracked.
    active: usize,
}

impl<const CAP: usize> PartitionedPoolTable<CAP> {
    /// Const-initialize an empty partitioned pool table in `.bss`.
    pub const fn new() -> Self {
        Self { slots: [LaneSlot::EMPTY; CAP], active: 0 }
    }

    /// Clear all active lanes and reset counters to zero.
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            *slot = LaneSlot::EMPTY;
        }
        self.active = 0;
    }

    /// Return the number of distinct `(class, sector, owner, category)` lanes allocated so far.
    pub const fn active_lanes(&self) -> usize {
        self.active
    }

    /// Allocate the next LuaJIT-exact 53-bit ID in `(sector_slot, owner_slot, category)`'s lane.
    pub fn alloc(
        &mut self,
        sector_slot: u8,
        owner_slot: u8,
        category: EntityCategory,
    ) -> Result<u64, PoolError> {
        if owner_slot > MAX_OWNER_SLOT {
            return Err(PoolError::InvalidOwnerSlot);
        }
        self.alloc_lane(LaneKey::for_category(sector_slot, owner_slot, category))
    }

    /// Allocate the next LuaJIT-exact 53-bit ID in `lane`, failing closed on lane or table overflow.
    pub fn alloc_lane(&mut self, lane: LaneKey) -> Result<u64, PoolError> {
        if lane.owner_slot > MAX_OWNER_SLOT {
            return Err(PoolError::InvalidOwnerSlot);
        }
        let key = lane.packed();
        let mask = CAP - 1;
        let start = (lockstep::mix(u64::from(key)) as usize) & mask;
        for step in 0..MAX_LANE_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = &mut self.slots[idx];
            if slot.key_packed == 0 {
                slot.key_packed = key;
                slot.next_seq = 2;
                slot.exhausted = false;
                self.active += 1;
                return Ok(pack_pool_rid(lane, 1));
            }
            if slot.key_packed == key {
                if slot.exhausted {
                    return Err(PoolError::LaneExhausted);
                }
                let seq = slot.next_seq;
                if seq == u32::MAX {
                    slot.exhausted = true;
                    slot.next_seq = 0;
                } else {
                    slot.next_seq = seq + 1;
                }
                return Ok(pack_pool_rid(lane, seq));
            }
        }
        Err(PoolError::TableFull)
    }

    /// Seed a lane's next sequence counter (used by tests or snapshot restore to verify exhaustion).
    pub fn set_lane_next_seq(&mut self, lane: LaneKey, next_seq: u32) -> Result<(), PoolError> {
        if lane.owner_slot > MAX_OWNER_SLOT {
            return Err(PoolError::InvalidOwnerSlot);
        }
        let key = lane.packed();
        let mask = CAP - 1;
        let start = (lockstep::mix(u64::from(key)) as usize) & mask;
        for step in 0..MAX_LANE_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = &mut self.slots[idx];
            if slot.key_packed == 0 {
                slot.key_packed = key;
                slot.next_seq = next_seq;
                slot.exhausted = next_seq == 0;
                self.active += 1;
                return Ok(());
            }
            if slot.key_packed == key {
                slot.next_seq = next_seq;
                slot.exhausted = next_seq == 0;
                return Ok(());
            }
        }
        Err(PoolError::TableFull)
    }

    /// Inspect the next 1-based sequence number that `lane` will issue (`1` if unused, `0` if exhausted).
    pub fn peek_next(&self, lane: LaneKey) -> u32 {
        let key = lane.packed();
        let mask = CAP - 1;
        let start = (lockstep::mix(u64::from(key)) as usize) & mask;
        for step in 0..MAX_LANE_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = &self.slots[idx];
            if slot.key_packed == 0 {
                return 1;
            }
            if slot.key_packed == key {
                return if slot.exhausted { 0 } else { slot.next_seq };
            }
        }
        0
    }

    /// Compute an order-independent 64-bit digest across all active lane cursors for lockstep checks.
    pub fn digest(&self) -> u64 {
        let mut acc = lockstep::mix(POOL_DIGEST_SALT ^ (self.active as u64));
        for slot in &self.slots {
            if slot.key_packed != 0 {
                let word = (u64::from(slot.key_packed) << 32)
                    | u64::from(slot.next_seq)
                    | (u64::from(slot.exhausted) << 63);
                acc = acc.wrapping_add(lockstep::mix(word));
            }
        }
        lockstep::mix(acc)
    }
}

impl<const CAP: usize> Default for PartitionedPoolTable<CAP> {
    /// Construct an empty `PartitionedPoolTable`.
    fn default() -> Self {
        Self::new()
    }
}
