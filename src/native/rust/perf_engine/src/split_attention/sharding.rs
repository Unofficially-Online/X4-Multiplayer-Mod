//! Sector-Level Server Sharding: cluster-aware `ShardTopology`, atomic 2-phase `GateHandoff`,
//! and `CrossShardEconomyDigest` for multi-shard galaxy coherence (e.g. US/EU or N worker shards).

use x4::lockstep;

use super::puppet::crc32_ieee;

/// Maximum number of concurrent server shards in one galaxy (`0..16`).
pub const MAX_SHARDS: usize = 16;
/// Fixed sector address space supported by `ShardTopology` (`0..256`).
pub const MAX_SHARD_SECTORS: usize = 256;
/// Maximum gate/superhighway adjacency edges tracked for cluster co-location.
pub const MAX_GATE_LINKS: usize = 512;
/// Sentinel shard ID indicating a sector is not pinned to a specific regional shard.
pub const NO_SHARD: u8 = u8::MAX;
/// Minimum relative load margin (%) required before migrating a hot sector (anti-thrash hysteresis).
pub const REBALANCE_HYSTERESIS_PCT: u32 = 15;
/// Maximum migration steps executed in a single `rebalance_by_load` pass.
pub const MAX_MIGRATIONS_PER_PASS: usize = 32;

/// Four-byte ASCII magic header identifying a Gate Transfer wire frame (`X4GT`).
pub const TRANSFER_MAGIC: [u8; 4] = *b"X4GT";
/// Four-byte ASCII magic header identifying a Gate Transfer ACK frame (`X4GA`).
pub const ACK_MAGIC: [u8; 4] = *b"X4GA";
/// Four-byte ASCII magic header identifying a Cross-Shard Economy Digest frame (`X4EC`).
pub const ECON_MAGIC: [u8; 4] = *b"X4EC";
/// Binary wire version for `X4GT`, `X4GA`, and `X4EC` frames.
pub const SHARD_WIRE_VERSION: u8 = 1;

/// Maximum docked/escort children atomically bundled inside one `GateTransferFrame`.
pub const MAX_DOCKED_CHILDREN: usize = 8;
/// Maximum concurrent in-flight outbound gate transfers per shard ledger.
pub const MAX_PENDING_HANDOFFS: usize = 32;
/// Maximum remembered committed handoff IDs on destination for idempotent retry deduplication.
pub const MAX_COMMITTED_LOG: usize = 64;
/// Default outbound handoff timeout in simulation ticks before clean rollback (3.0 s at 60 Hz).
pub const HANDOFF_TIMEOUT_TICKS: u64 = 180;
/// Maximum distinct wares carried in one `CrossShardEconomyDigest`.
pub const MAX_WARES: usize = 32;

/// Fixed byte size of the `GateTransferFrame` header + parent entity body before children.
pub const TRANSFER_FIXED_LEN: usize = 104;
/// Serialized byte size of one `DockedChildState` record inside `GateTransferFrame`.
pub const DOCKED_CHILD_WIRE_BYTES: usize = 16;
/// Fixed serialized byte size of one `HandoffAck` frame (including 4-byte CRC32 trailer).
pub const ACK_WIRE_LEN: usize = 36;
/// Maximum serialized byte size of one `GateTransferFrame` (`104 + 8 * 16 + 4 = 236 bytes`).
pub const MAX_TRANSFER_WIRE_LEN: usize =
    TRANSFER_FIXED_LEN + MAX_DOCKED_CHILDREN * DOCKED_CHILD_WIRE_BYTES + 4;
/// Fixed byte size of one `WareShardDelta` record inside `CrossShardEconomyDigest`.
pub const WARE_DELTA_WIRE_BYTES: usize = 12;
/// Maximum serialized byte size of one `CrossShardEconomyDigest` (`20 + 32 * 12 + 4 = 408 bytes`).
pub const MAX_ECON_WIRE_LEN: usize = 20 + MAX_WARES * WARE_DELTA_WIRE_BYTES + 4;

/// Per-sector CPU load sample fed into `ShardTopology::rebalance_by_load`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectorLoad {
    /// Sector index (`0..MAX_SHARD_SECTORS`).
    pub sector_id: u16,
    /// Composite CPU simulation load (entities, physics bodies, active combat intensity).
    pub load_units: u32,
    /// Active human player count currently inside `sector_id`.
    pub player_count: u8,
    /// Optional fixed regional shard assignment (`NO_SHARD` when free to migrate).
    pub pinned_shard: u8,
}

impl SectorLoad {
    /// Empty placeholder load sample.
    pub const EMPTY: Self = Self { sector_id: 0, load_units: 0, player_count: 0, pinned_shard: NO_SHARD };
}

/// Undirected jump-gate or superhighway link between two sectors with co-location affinity weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateLink {
    /// First connected sector index (`0..MAX_SHARD_SECTORS`).
    pub sector_a: u16,
    /// Second connected sector index (`0..MAX_SHARD_SECTORS`).
    pub sector_b: u16,
    /// Co-location preference weight (higher for intra-cluster superhighways).
    pub affinity_weight: u16,
}

impl GateLink {
    /// Empty placeholder gate link.
    pub const EMPTY: Self = Self { sector_a: 0, sector_b: 0, affinity_weight: 0 };
}

/// Summary produced by `ShardTopology::rebalance_by_load`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RebalanceReport {
    /// Number of active shards in the topology (`1..=MAX_SHARDS`).
    pub active_shards: u8,
    /// Number of sectors migrated to a different shard during this pass.
    pub migrations: u32,
    /// Highest total load across all shards after rebalancing.
    pub max_shard_load: u32,
    /// Lowest total load across all shards after rebalancing.
    pub min_shard_load: u32,
    /// Number of gate links currently spanning two different shards.
    pub cross_shard_edges: u32,
    /// Canonical 64-bit digest of the resulting sector-to-shard ownership map.
    pub topology_digest: u64,
}

/// Deterministic 256-sector to `1..=16` shard ownership planner respecting gate-connected clusters.
#[derive(Clone, Copy, Debug)]
pub struct ShardTopology {
    /// Number of active server shards (`1..=MAX_SHARDS`).
    shard_count: u8,
    /// Shard index (`0..shard_count`) currently owning each sector `0..256`.
    owner: [u8; MAX_SHARD_SECTORS],
    /// Registered jump-gate and superhighway adjacency links.
    links: [GateLink; MAX_GATE_LINKS],
    /// Number of valid entries in `links[..link_len]`.
    link_len: usize,
    /// `true` once initial cluster placement has run at least once.
    initialized: bool,
}

impl ShardTopology {
    /// Create a new topology across `shard_count` shards (clamped to `1..=MAX_SHARDS`).
    pub const fn new(shard_count: u8) -> Self {
        let count = if shard_count == 0 {
            1
        } else if shard_count as usize > MAX_SHARDS {
            MAX_SHARDS as u8
        } else {
            shard_count
        };
        let mut owner = [0u8; MAX_SHARD_SECTORS];
        let mut s = 0usize;
        while s < MAX_SHARD_SECTORS {
            owner[s] = ((s * count as usize) / MAX_SHARD_SECTORS) as u8;
            s += 1;
        }
        Self {
            shard_count: count,
            owner,
            links: [GateLink::EMPTY; MAX_GATE_LINKS],
            link_len: 0,
            initialized: false,
        }
    }

    /// Return the configured shard count (`1..=MAX_SHARDS`).
    pub const fn shard_count(&self) -> u8 {
        self.shard_count
    }

    /// Return the shard index currently owning `sector_id` (or `0` if out of range).
    pub const fn owner_of(&self, sector_id: u16) -> u8 {
        if (sector_id as usize) < MAX_SHARD_SECTORS { self.owner[sector_id as usize] } else { 0 }
    }

    /// Explicitly assign `sector_id` to `shard_id`; returns `false` if either index is out of range.
    pub fn set_owner(&mut self, sector_id: u16, shard_id: u8) -> bool {
        if (sector_id as usize) >= MAX_SHARD_SECTORS || shard_id >= self.shard_count {
            return false;
        }
        self.owner[sector_id as usize] = shard_id;
        true
    }

    /// Register an undirected gate or superhighway edge between `sector_a` and `sector_b`.
    pub fn add_gate_link(&mut self, sector_a: u16, sector_b: u16, affinity_weight: u16) -> bool {
        if (sector_a as usize) >= MAX_SHARD_SECTORS
            || (sector_b as usize) >= MAX_SHARD_SECTORS
            || sector_a == sector_b
            || self.link_len >= MAX_GATE_LINKS
        {
            return false;
        }
        let (a, b) = if sector_a < sector_b { (sector_a, sector_b) } else { (sector_b, sector_a) };
        let weight = affinity_weight.max(1);
        for existing in &mut self.links[..self.link_len] {
            if existing.sector_a == a && existing.sector_b == b {
                existing.affinity_weight = existing.affinity_weight.max(weight);
                return true;
            }
        }
        self.links[self.link_len] = GateLink { sector_a: a, sector_b: b, affinity_weight: weight };
        self.link_len += 1;
        true
    }

    /// Return `true` when crossing between `src_sector` and `dst_sector` crosses server shards.
    pub const fn is_cross_shard_gate(&self, src_sector: u16, dst_sector: u16) -> bool {
        self.owner_of(src_sector) != self.owner_of(dst_sector)
    }

    /// Count how many registered gate links currently span two different shards.
    pub fn cross_shard_edge_count(&self) -> u32 {
        let mut count = 0u32;
        for link in &self.links[..self.link_len] {
            if self.owner[link.sector_a as usize] != self.owner[link.sector_b as usize] {
                count += 1;
            }
        }
        count
    }

    /// Compute a canonical 64-bit digest over `shard_count` and all 256 sector owners.
    pub fn topology_digest(&self) -> u64 {
        let mut h = lockstep::mix(0x5348_5244_544f_5031 ^ u64::from(self.shard_count));
        for (idx, &sh) in self.owner.iter().enumerate() {
            h = lockstep::mix(h ^ ((idx as u64) << 8 | u64::from(sh)));
        }
        h
    }

    /// Sum affinity weights connecting `sector_id` to neighbouring sectors currently owned by `shard_id`.
    fn neighbor_affinity_on_shard(&self, sector_id: u16, shard_id: u8) -> u32 {
        let mut total = 0u32;
        for link in &self.links[..self.link_len] {
            let other = if link.sector_a == sector_id {
                link.sector_b
            } else if link.sector_b == sector_id {
                link.sector_a
            } else {
                continue;
            };
            if self.owner[other as usize] == shard_id {
                total = total.saturating_add(u32::from(link.affinity_weight));
            }
        }
        total
    }

    /// Rebalance sector ownership by `loads`, co-locating gate clusters while shedding hot battle sectors.
    pub fn rebalance_by_load(&mut self, loads: &[SectorLoad]) -> RebalanceReport {
        let shards = usize::from(self.shard_count);
        let mut sec_load = [0u32; MAX_SHARD_SECTORS];
        let mut sec_pinned = [NO_SHARD; MAX_SHARD_SECTORS];
        let mut active_sector = [false; MAX_SHARD_SECTORS];
        let prev_owner = self.owner;

        for entry in loads {
            let s = usize::from(entry.sector_id);
            if s >= MAX_SHARD_SECTORS {
                continue;
            }
            sec_load[s] = entry.load_units;
            active_sector[s] = true;
            if entry.pinned_shard < self.shard_count {
                sec_pinned[s] = entry.pinned_shard;
                self.owner[s] = entry.pinned_shard;
            }
        }

        // First pass on an uninitialized topology: assign gate-connected clusters together to least-loaded shards.
        if !self.initialized {
            let mut parent = [0u16; MAX_SHARD_SECTORS];
            for (i, slot) in parent.iter_mut().enumerate() {
                *slot = i as u16;
            }
            for link in &self.links[..self.link_len] {
                let mut ra = link.sector_a;
                while parent[ra as usize] != ra {
                    ra = parent[ra as usize];
                }
                let mut rb = link.sector_b;
                while parent[rb as usize] != rb {
                    rb = parent[rb as usize];
                }
                if ra < rb {
                    parent[rb as usize] = ra;
                } else if rb < ra {
                    parent[ra as usize] = rb;
                }
            }
            let mut cluster_load = [0u32; MAX_SHARD_SECTORS];
            let mut cluster_pin = [NO_SHARD; MAX_SHARD_SECTORS];
            let mut cluster_present = [false; MAX_SHARD_SECTORS];
            for s in 0..MAX_SHARD_SECTORS {
                let mut r = s as u16;
                while parent[r as usize] != r {
                    r = parent[r as usize];
                }
                parent[s] = r;
                if active_sector[s] || sec_load[s] > 0 {
                    cluster_present[r as usize] = true;
                    cluster_load[r as usize] = cluster_load[r as usize].saturating_add(sec_load[s]);
                    if sec_pinned[s] != NO_SHARD && cluster_pin[r as usize] == NO_SHARD {
                        cluster_pin[r as usize] = sec_pinned[s];
                    }
                }
            }

            // Place clusters in descending total-load order onto the coolest shard.
            let mut shard_totals = [0u32; MAX_SHARDS];
            let mut placed = [false; MAX_SHARD_SECTORS];
            loop {
                let mut best_root = MAX_SHARD_SECTORS;
                let mut best_load = 0u32;
                for r in 0..MAX_SHARD_SECTORS {
                    if cluster_present[r]
                        && !placed[r]
                        && (best_root == MAX_SHARD_SECTORS || cluster_load[r] > best_load)
                    {
                        best_root = r;
                        best_load = cluster_load[r];
                    }
                }
                if best_root == MAX_SHARD_SECTORS {
                    break;
                }
                placed[best_root] = true;
                let target_shard = if cluster_pin[best_root] < self.shard_count {
                    usize::from(cluster_pin[best_root])
                } else {
                    let mut min_s = 0usize;
                    for sh in 1..shards {
                        if shard_totals[sh] < shard_totals[min_s] {
                            min_s = sh;
                        }
                    }
                    min_s
                };
                for s in 0..MAX_SHARD_SECTORS {
                    if parent[s] as usize == best_root && sec_pinned[s] == NO_SHARD {
                        self.owner[s] = target_shard as u8;
                    }
                }
                shard_totals[target_shard] = shard_totals[target_shard].saturating_add(best_load);
            }
            self.initialized = true;
        }

        // Compute current shard loads.
        let mut shard_loads = [0u32; MAX_SHARDS];
        for (s, &load) in sec_load.iter().enumerate() {
            let sh = usize::from(self.owner[s]);
            if sh < shards {
                shard_loads[sh] = shard_loads[sh].saturating_add(load);
            }
        }

        // Second pass: iteratively shed hot unpinned sectors from hottest shard to coolest shard with hysteresis.
        for _ in 0..MAX_MIGRATIONS_PER_PASS {
            if shards < 2 {
                break;
            }
            let mut hot = 0usize;
            let mut cool = 0usize;
            for sh in 1..shards {
                if shard_loads[sh] > shard_loads[hot] {
                    hot = sh;
                }
                if shard_loads[sh] < shard_loads[cool] {
                    cool = sh;
                }
            }
            if hot == cool {
                break;
            }
            let hot_load = shard_loads[hot];
            let cool_load = shard_loads[cool];
            let hysteresis_margin = (cool_load.saturating_mul(REBALANCE_HYSTERESIS_PCT) / 100).max(1);
            if hot_load <= cool_load.saturating_add(hysteresis_margin) {
                break;
            }

            // Pick best unpinned sector on `hot` whose peak-load reduction outweighs its edge-cut cost.
            let mut best_sec = MAX_SHARD_SECTORS;
            let mut best_score = 0i64;
            for (s, &w) in sec_load.iter().enumerate() {
                if usize::from(self.owner[s]) != hot || sec_pinned[s] != NO_SHARD || w == 0 {
                    continue;
                }
                let new_hot = hot_load.saturating_sub(w);
                let new_cool = cool_load.saturating_add(w);
                let new_peak = new_hot.max(new_cool);
                if new_peak >= hot_load {
                    continue;
                }
                let peak_gain = i64::from(hot_load - new_peak);
                let cut_cost = i64::from(self.neighbor_affinity_on_shard(s as u16, hot as u8)) * 32;
                let join_gain = i64::from(self.neighbor_affinity_on_shard(s as u16, cool as u8)) * 32;
                let score = peak_gain + join_gain - cut_cost;
                if score > best_score {
                    best_score = score;
                    best_sec = s;
                }
            }

            if best_sec == MAX_SHARD_SECTORS {
                break;
            }
            let w = sec_load[best_sec];
            self.owner[best_sec] = cool as u8;
            shard_loads[hot] = shard_loads[hot].saturating_sub(w);
            shard_loads[cool] = shard_loads[cool].saturating_add(w);
        }

        let mut migrations = 0u32;
        for (s, &prev) in prev_owner.iter().enumerate() {
            if self.owner[s] != prev {
                migrations += 1;
            }
        }
        let mut max_load = shard_loads[0];
        let mut min_load = shard_loads[0];
        for &ld in &shard_loads[1..shards] {
            if ld > max_load {
                max_load = ld;
            }
            if ld < min_load {
                min_load = ld;
            }
        }

        RebalanceReport {
            active_shards: self.shard_count,
            migrations,
            max_shard_load: max_load,
            min_shard_load: min_load,
            cross_shard_edges: self.cross_shard_edge_count(),
            topology_digest: self.topology_digest(),
        }
    }
}

/// Compact docked-ship or escort-wing child state carried atomically inside `GateTransferFrame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockedChildState {
    /// Child entity runtime ID (`rid`).
    pub rid: u64,
    /// Child hull percentage (`0..=100`).
    pub hull_pct: u8,
    /// Child shield percentage (`0..=100`).
    pub shield_pct: u8,
    /// Child AI order tag (`ORDER_*`).
    pub order_tag: u8,
    /// Child status flags (`ENTITY_FLAG_*`).
    pub flags: u8,
    /// Total cargo units carried by this docked child.
    pub cargo_units: u32,
}

impl DockedChildState {
    /// Empty placeholder child state.
    pub const EMPTY: Self =
        Self { rid: 0, hull_pct: 0, shield_pct: 0, order_tag: 0, flags: 0, cargo_units: 0 };
}

/// Complete frozen ship + docked-children + AI `ExecState` payload for a cross-shard jump-gate transfer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateTransferFrame {
    /// Monotonic globally unique transfer ID (`(src_shard << 56) | seq`).
    pub handoff_id: u64,
    /// Simulation tick when the source shard froze this entity at the entry gate.
    pub tick: u64,
    /// Source shard index (`0..MAX_SHARDS`).
    pub src_shard: u8,
    /// Destination shard index (`0..MAX_SHARDS`).
    pub dst_shard: u8,
    /// Entry sector ID on `src_shard`.
    pub src_sector: u16,
    /// Exit sector ID on `dst_shard`.
    pub dst_sector: u16,
    /// Target exit gate / superhighway portal identifier in `dst_sector`.
    pub exit_gate_id: u32,
    /// Authoritative runtime ID of the transferring parent ship.
    pub entity_rid: u64,
    /// Human owner slot (`0` for NPC trader/military, `1..=16` for player ship).
    pub owner_slot: u8,
    /// Parent hull percentage (`0..=100`).
    pub hull_pct: u8,
    /// Parent shield percentage (`0..=100`).
    pub shield_pct: u8,
    /// Parent active AI order tag.
    pub order_tag: u8,
    /// Parent entity status bitmask.
    pub flags: u8,
    /// Exit-relative spawn position `[x, y, z]` in meters.
    pub pos: [f32; 3],
    /// Exit linear velocity `[vx, vy, vz]` in m/s.
    pub vel: [f32; 3],
    /// Packed orientation quaternion (`pack_quat`).
    pub quat_packed: u32,
    /// Deterministic hash of the entity's serialized AI `ExecState` script frame.
    pub ai_exec_hash: u64,
    /// Scheduled next AI wake tick carried across the shard boundary.
    pub ai_wake_tick: u64,
    /// Deterministic hash of cargo hold ware manifest.
    pub cargo_hash: u64,
    /// Total cargo units in parent hold.
    pub cargo_units: u32,
    /// Number of valid docked/escort children in `children[..child_count]`.
    pub child_count: u8,
    /// Docked ships or escort wingmen travelling atomically with `entity_rid`.
    pub children: [DockedChildState; MAX_DOCKED_CHILDREN],
}

impl GateTransferFrame {
    /// Empty placeholder transfer frame.
    pub const EMPTY: Self = Self {
        handoff_id: 0,
        tick: 0,
        src_shard: 0,
        dst_shard: 0,
        src_sector: 0,
        dst_sector: 0,
        exit_gate_id: 0,
        entity_rid: 0,
        owner_slot: 0,
        hull_pct: 0,
        shield_pct: 0,
        order_tag: 0,
        flags: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        quat_packed: 0,
        ai_exec_hash: 0,
        ai_wake_tick: 0,
        cargo_hash: 0,
        cargo_units: 0,
        child_count: 0,
        children: [DockedChildState::EMPTY; MAX_DOCKED_CHILDREN],
    };

    /// Borrow the active docked children slice (`0..child_count`).
    pub fn child_slice(&self) -> &[DockedChildState] {
        let len = usize::from(self.child_count).min(MAX_DOCKED_CHILDREN);
        &self.children[..len]
    }
}

/// Destination-to-source 2PC commit acknowledgement for one `GateTransferFrame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandoffAck {
    /// Handoff identifier matching the originating `GateTransferFrame`.
    pub handoff_id: u64,
    /// Originating source shard index.
    pub src_shard: u8,
    /// Committing destination shard index.
    pub dst_shard: u8,
    /// Runtime ID of the transferred parent entity.
    pub entity_rid: u64,
    /// Destination simulation tick at which the entity was committed into `dst_sector`.
    pub commit_tick: u64,
    /// `true` when destination committed the entity; `false` triggers immediate source rollback.
    pub accepted: bool,
    /// `true` when this ACK answered an idempotent retry of an already-committed `handoff_id`.
    pub already_committed: bool,
}

/// Lifecycle state of a single 2-phase gate handoff transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffState {
    /// Unused ledger slot.
    Empty,
    /// Source has frozen/tombstoned entity and awaits `HandoffAck` from destination.
    PendingOut,
    /// Destination inserted entity at exit gate and emitted `HandoffAck`.
    CommittedIn,
    /// Source received matching accepted `HandoffAck` and deleted the tombstoned entity.
    Finalized,
    /// Transfer timed out or was rejected; source cleanly unfroze the entity.
    RolledBack,
}

/// Errors produced by `GateHandoffLedger` and sharding wire codecs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShardError {
    /// Caller buffer is too small for the encoded or decoded frame.
    BufferTooSmall,
    /// Wire magic did not match `X4GT`, `X4GA`, or `X4EC`.
    BadMagic,
    /// Unsupported binary wire version byte.
    UnsupportedVersion(u8),
    /// Frame is shorter or longer than its declared schema length.
    MalformedFrame,
    /// IEEE 802.3 CRC32 trailer mismatch.
    ChecksumMismatch {
        /// CRC32 read from wire trailer.
        expected: u32,
        /// CRC32 computed over frame body.
        actual: u32,
    },
    /// Transfer attempted for an entity that already has an active `PendingOut` handoff.
    DuplicateInFlight,
    /// Source and destination shard IDs are identical or invalid.
    InvalidShardRoute,
    /// Transfer ledger reached `MAX_PENDING_HANDOFFS` capacity.
    LedgerFull,
    /// Received `HandoffAck` did not match any active `PendingOut` entry.
    UnknownHandoff,
}

/// Write little-endian `u16` at `dst[off..off + 2]`.
#[inline]
fn put_u16(dst: &mut [u8], off: usize, v: u16) {
    dst[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// Write little-endian `u32` at `dst[off..off + 4]`.
#[inline]
fn put_u32(dst: &mut [u8], off: usize, v: u32) {
    dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// Write little-endian `i32` at `dst[off..off + 4]`.
#[inline]
fn put_i32(dst: &mut [u8], off: usize, v: i32) {
    dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// Write little-endian `u64` at `dst[off..off + 8]`.
#[inline]
fn put_u64(dst: &mut [u8], off: usize, v: u64) {
    dst[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Read little-endian `u16` from `src[off..off + 2]`.
#[inline]
fn get_u16(src: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([src[off], src[off + 1]])
}

/// Read little-endian `u32` from `src[off..off + 4]`.
#[inline]
fn get_u32(src: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]])
}

/// Read little-endian `i32` from `src[off..off + 4]`.
#[inline]
fn get_i32(src: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]])
}

/// Read little-endian `u64` from `src[off..off + 8]`.
#[inline]
fn get_u64(src: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        src[off],
        src[off + 1],
        src[off + 2],
        src[off + 3],
        src[off + 4],
        src[off + 5],
        src[off + 6],
        src[off + 7],
    ])
}

/// Canonicalize `f32` (`-0.0` or non-finite -> `+0.0`) before wire encoding.
#[inline]
fn canon_f32(v: f32) -> f32 {
    if !v.is_finite() || v == 0.0 { 0.0 } else { v }
}

/// Encode a `GateTransferFrame` (`X4GT`) with docked children and trailing IEEE CRC32 into `out`.
pub fn encode_transfer_frame(frame: &GateTransferFrame, out: &mut [u8]) -> Result<usize, ShardError> {
    let child_count = usize::from(frame.child_count);
    if child_count > MAX_DOCKED_CHILDREN {
        return Err(ShardError::MalformedFrame);
    }
    let total_len = TRANSFER_FIXED_LEN + child_count * DOCKED_CHILD_WIRE_BYTES + 4;
    if out.len() < total_len {
        return Err(ShardError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(&TRANSFER_MAGIC);
    out[4] = SHARD_WIRE_VERSION;
    out[5] = frame.child_count;
    out[6] = frame.src_shard;
    out[7] = frame.dst_shard;
    put_u64(out, 8, frame.handoff_id);
    put_u64(out, 16, frame.tick);
    put_u16(out, 24, frame.src_sector);
    put_u16(out, 26, frame.dst_sector);
    put_u32(out, 28, frame.exit_gate_id);
    put_u64(out, 32, frame.entity_rid);
    out[40] = frame.owner_slot;
    out[41] = frame.hull_pct.min(100);
    out[42] = frame.shield_pct.min(100);
    out[43] = frame.order_tag;
    out[44] = frame.flags;
    out[45] = 0;
    out[46] = 0;
    out[47] = 0;
    put_u32(out, 48, canon_f32(frame.pos[0]).to_bits());
    put_u32(out, 52, canon_f32(frame.pos[1]).to_bits());
    put_u32(out, 56, canon_f32(frame.pos[2]).to_bits());
    put_u32(out, 60, canon_f32(frame.vel[0]).to_bits());
    put_u32(out, 64, canon_f32(frame.vel[1]).to_bits());
    put_u32(out, 68, canon_f32(frame.vel[2]).to_bits());
    put_u32(out, 72, frame.quat_packed);
    put_u32(out, 76, frame.cargo_units);
    put_u64(out, 80, frame.ai_exec_hash);
    put_u64(out, 88, frame.ai_wake_tick);
    put_u64(out, 96, frame.cargo_hash);

    let mut off = TRANSFER_FIXED_LEN;
    for child in &frame.children[..child_count] {
        put_u64(out, off, child.rid);
        out[off + 8] = child.hull_pct.min(100);
        out[off + 9] = child.shield_pct.min(100);
        out[off + 10] = child.order_tag;
        out[off + 11] = child.flags;
        put_u32(out, off + 12, child.cargo_units);
        off += DOCKED_CHILD_WIRE_BYTES;
    }

    let crc = crc32_ieee(&out[..off]);
    put_u32(out, off, crc);
    Ok(total_len)
}

/// Validate magic, version, length, and IEEE CRC32, then decode one `GateTransferFrame` (`X4GT`).
pub fn decode_transfer_frame(data: &[u8]) -> Result<GateTransferFrame, ShardError> {
    if data.len() < TRANSFER_FIXED_LEN + 4 {
        return Err(ShardError::MalformedFrame);
    }
    if data[0..4] != TRANSFER_MAGIC {
        return Err(ShardError::BadMagic);
    }
    if data[4] != SHARD_WIRE_VERSION {
        return Err(ShardError::UnsupportedVersion(data[4]));
    }
    let child_count = usize::from(data[5]);
    if child_count > MAX_DOCKED_CHILDREN {
        return Err(ShardError::MalformedFrame);
    }
    let expected_len = TRANSFER_FIXED_LEN + child_count * DOCKED_CHILD_WIRE_BYTES + 4;
    if data.len() != expected_len {
        return Err(ShardError::MalformedFrame);
    }
    let trailer_off = expected_len - 4;
    let expected_crc = get_u32(data, trailer_off);
    let actual_crc = crc32_ieee(&data[..trailer_off]);
    if expected_crc != actual_crc {
        return Err(ShardError::ChecksumMismatch { expected: expected_crc, actual: actual_crc });
    }

    let mut frame = GateTransferFrame {
        handoff_id: get_u64(data, 8),
        tick: get_u64(data, 16),
        src_shard: data[6],
        dst_shard: data[7],
        src_sector: get_u16(data, 24),
        dst_sector: get_u16(data, 26),
        exit_gate_id: get_u32(data, 28),
        entity_rid: get_u64(data, 32),
        owner_slot: data[40],
        hull_pct: data[41].min(100),
        shield_pct: data[42].min(100),
        order_tag: data[43],
        flags: data[44],
        pos: [
            canon_f32(f32::from_bits(get_u32(data, 48))),
            canon_f32(f32::from_bits(get_u32(data, 52))),
            canon_f32(f32::from_bits(get_u32(data, 56))),
        ],
        vel: [
            canon_f32(f32::from_bits(get_u32(data, 60))),
            canon_f32(f32::from_bits(get_u32(data, 64))),
            canon_f32(f32::from_bits(get_u32(data, 68))),
        ],
        quat_packed: get_u32(data, 72),
        cargo_units: get_u32(data, 76),
        ai_exec_hash: get_u64(data, 80),
        ai_wake_tick: get_u64(data, 88),
        cargo_hash: get_u64(data, 96),
        child_count: data[5],
        children: [DockedChildState::EMPTY; MAX_DOCKED_CHILDREN],
    };

    let mut off = TRANSFER_FIXED_LEN;
    for child in &mut frame.children[..child_count] {
        *child = DockedChildState {
            rid: get_u64(data, off),
            hull_pct: data[off + 8].min(100),
            shield_pct: data[off + 9].min(100),
            order_tag: data[off + 10],
            flags: data[off + 11],
            cargo_units: get_u32(data, off + 12),
        };
        off += DOCKED_CHILD_WIRE_BYTES;
    }

    Ok(frame)
}

/// Encode a `HandoffAck` (`X4GA`) with trailing IEEE CRC32 into `out` (`36 bytes`).
pub fn encode_ack(ack: HandoffAck, out: &mut [u8]) -> Result<usize, ShardError> {
    if out.len() < ACK_WIRE_LEN {
        return Err(ShardError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(&ACK_MAGIC);
    out[4] = SHARD_WIRE_VERSION;
    out[5] = ack.src_shard;
    out[6] = ack.dst_shard;
    out[7] = (u8::from(ack.accepted)) | (u8::from(ack.already_committed) << 1);
    put_u64(out, 8, ack.handoff_id);
    put_u64(out, 16, ack.entity_rid);
    put_u64(out, 24, ack.commit_tick);
    let crc = crc32_ieee(&out[..32]);
    put_u32(out, 32, crc);
    Ok(ACK_WIRE_LEN)
}

/// Validate magic, version, length, and CRC32, then decode a `HandoffAck` (`X4GA`).
pub fn decode_ack(data: &[u8]) -> Result<HandoffAck, ShardError> {
    if data.len() != ACK_WIRE_LEN {
        return Err(ShardError::MalformedFrame);
    }
    if data[0..4] != ACK_MAGIC {
        return Err(ShardError::BadMagic);
    }
    if data[4] != SHARD_WIRE_VERSION {
        return Err(ShardError::UnsupportedVersion(data[4]));
    }
    let expected_crc = get_u32(data, 32);
    let actual_crc = crc32_ieee(&data[..32]);
    if expected_crc != actual_crc {
        return Err(ShardError::ChecksumMismatch { expected: expected_crc, actual: actual_crc });
    }
    let bits = data[7];
    Ok(HandoffAck {
        handoff_id: get_u64(data, 8),
        src_shard: data[5],
        dst_shard: data[6],
        entity_rid: get_u64(data, 16),
        commit_tick: get_u64(data, 24),
        accepted: (bits & 1) != 0,
        already_committed: (bits & 2) != 0,
    })
}

/// One in-flight outbound transfer record stored in `GateHandoffLedger`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PendingOutbound {
    /// Lifecycle state (`Empty`, `PendingOut`, `Finalized`, or `RolledBack`).
    state: HandoffState,
    /// Tick when `begin_transfer` froze the entity.
    start_tick: u64,
    /// Complete frozen transfer frame retained for retries or clean rollback.
    frame: GateTransferFrame,
}

impl PendingOutbound {
    /// Empty unused outbound record.
    const EMPTY: Self = Self { state: HandoffState::Empty, start_tick: 0, frame: GateTransferFrame::EMPTY };
}

/// One committed inbound transfer record retained for destination idempotency checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CommittedInbound {
    /// Globally unique handoff ID that was committed.
    handoff_id: u64,
    /// Parent entity runtime ID committed into destination shard.
    entity_rid: u64,
    /// Destination tick when committed.
    commit_tick: u64,
}

impl CommittedInbound {
    /// Empty unused inbound idempotency slot.
    const EMPTY: Self = Self { handoff_id: 0, entity_rid: 0, commit_tick: 0 };
}

/// Atomic 2-phase jump-gate transfer ledger preventing ship duplication or loss across shards.
#[derive(Clone, Copy, Debug)]
pub struct GateHandoffLedger {
    /// Local shard index owning this ledger.
    local_shard: u8,
    /// Strictly monotonic per-shard outbound transfer sequence counter.
    next_seq: u64,
    /// Outbound timeout in ticks before automatic rollback.
    timeout_ticks: u64,
    /// Fixed table of in-flight outbound transfers.
    pending: [PendingOutbound; MAX_PENDING_HANDOFFS],
    /// Fixed ring log of recently committed inbound `handoff_id` values for idempotent retries.
    committed: [CommittedInbound; MAX_COMMITTED_LOG],
    /// Next write cursor into `committed`.
    committed_cursor: usize,
    /// Cumulative inbound ships actually inserted (never incremented on duplicate retries).
    inbound_inserted: u64,
    /// Cumulative duplicate inbound retries safely deduplicated.
    inbound_deduped: u64,
    /// Cumulative outbound transfers finalized cleanly on ACK.
    outbound_finalized: u64,
    /// Cumulative outbound transfers rolled back on timeout or rejection.
    outbound_rolled_back: u64,
}

impl GateHandoffLedger {
    /// Create a new atomic 2PC handoff ledger for `local_shard`.
    pub const fn new(local_shard: u8, timeout_ticks: u64) -> Self {
        let timeout = if timeout_ticks == 0 { HANDOFF_TIMEOUT_TICKS } else { timeout_ticks };
        Self {
            local_shard,
            next_seq: 1,
            timeout_ticks: timeout,
            pending: [PendingOutbound::EMPTY; MAX_PENDING_HANDOFFS],
            committed: [CommittedInbound::EMPTY; MAX_COMMITTED_LOG],
            committed_cursor: 0,
            inbound_inserted: 0,
            inbound_deduped: 0,
            outbound_finalized: 0,
            outbound_rolled_back: 0,
        }
    }

    /// Return `true` if `entity_rid` is currently frozen in `PendingOut` on this source shard.
    pub fn is_frozen(&self, entity_rid: u64) -> bool {
        self.pending.iter().any(|p| p.state == HandoffState::PendingOut && p.frame.entity_rid == entity_rid)
    }

    /// Return number of currently active `PendingOut` transfers.
    pub fn pending_count(&self) -> usize {
        self.pending.iter().filter(|p| p.state == HandoffState::PendingOut).count()
    }

    /// Cumulative unique inbound ships committed on this shard (excludes deduplicated retries).
    pub const fn inbound_inserted(&self) -> u64 {
        self.inbound_inserted
    }

    /// Cumulative duplicate inbound transfer retries safely absorbed without duplication.
    pub const fn inbound_deduped(&self) -> u64 {
        self.inbound_deduped
    }

    /// Cumulative outbound transfers finalized and deleted on source after `HandoffAck`.
    pub const fn outbound_finalized(&self) -> u64 {
        self.outbound_finalized
    }

    /// Cumulative outbound transfers rolled back cleanly on timeout or negative ACK.
    pub const fn outbound_rolled_back(&self) -> u64 {
        self.outbound_rolled_back
    }

    /// Phase 1 (Source): freeze entity + docked children into `PendingOut` and assign monotonic `handoff_id`.
    pub fn begin_transfer(
        &mut self,
        tick: u64,
        mut frame: GateTransferFrame,
    ) -> Result<GateTransferFrame, ShardError> {
        if frame.src_shard != self.local_shard
            || frame.dst_shard == self.local_shard
            || usize::from(frame.dst_shard) >= MAX_SHARDS
            || frame.entity_rid == 0
        {
            return Err(ShardError::InvalidShardRoute);
        }
        if self.is_frozen(frame.entity_rid) {
            return Err(ShardError::DuplicateInFlight);
        }
        let Some(slot) = self.pending.iter_mut().find(|p| p.state != HandoffState::PendingOut) else {
            return Err(ShardError::LedgerFull);
        };
        let handoff_id = (u64::from(self.local_shard) << 56) | (self.next_seq & 0x00ff_ffff_ffff_ffff);
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        frame.handoff_id = handoff_id;
        frame.tick = tick;
        *slot = PendingOutbound { state: HandoffState::PendingOut, start_tick: tick, frame };
        Ok(frame)
    }

    /// Phase 2 (Destination): commit inbound transfer idempotently at exit gate and emit `HandoffAck`.
    pub fn receive_transfer(
        &mut self,
        commit_tick: u64,
        frame: &GateTransferFrame,
    ) -> Result<HandoffAck, ShardError> {
        if frame.dst_shard != self.local_shard || frame.src_shard == self.local_shard || frame.handoff_id == 0
        {
            return Err(ShardError::InvalidShardRoute);
        }
        // Idempotency check: duplicate retry returns ACK without re-inserting the ship or children.
        if let Some(prev) = self.committed.iter().find(|c| c.handoff_id == frame.handoff_id) {
            self.inbound_deduped += 1;
            return Ok(HandoffAck {
                handoff_id: frame.handoff_id,
                src_shard: frame.src_shard,
                dst_shard: self.local_shard,
                entity_rid: prev.entity_rid,
                commit_tick: prev.commit_tick,
                accepted: true,
                already_committed: true,
            });
        }
        self.committed[self.committed_cursor] =
            CommittedInbound { handoff_id: frame.handoff_id, entity_rid: frame.entity_rid, commit_tick };
        self.committed_cursor = (self.committed_cursor + 1) % MAX_COMMITTED_LOG;
        self.inbound_inserted += 1;
        Ok(HandoffAck {
            handoff_id: frame.handoff_id,
            src_shard: frame.src_shard,
            dst_shard: self.local_shard,
            entity_rid: frame.entity_rid,
            commit_tick,
            accepted: true,
            already_committed: false,
        })
    }

    /// Phase 3 (Source): apply `HandoffAck` to finalize (delete tombstone) or roll back immediately.
    pub fn apply_ack(&mut self, ack: HandoffAck) -> Result<HandoffState, ShardError> {
        let Some(slot) = self.pending.iter_mut().find(|p| {
            p.state == HandoffState::PendingOut
                && p.frame.handoff_id == ack.handoff_id
                && p.frame.entity_rid == ack.entity_rid
        }) else {
            return Err(ShardError::UnknownHandoff);
        };
        if ack.accepted {
            slot.state = HandoffState::Finalized;
            self.outbound_finalized += 1;
            Ok(HandoffState::Finalized)
        } else {
            slot.state = HandoffState::RolledBack;
            self.outbound_rolled_back += 1;
            Ok(HandoffState::RolledBack)
        }
    }

    /// Roll back any `PendingOut` transfer whose ACK did not arrive within `timeout_ticks`.
    pub fn expire_timeouts(&mut self, now_tick: u64) -> u32 {
        let mut rolled = 0u32;
        for slot in &mut self.pending {
            if slot.state == HandoffState::PendingOut
                && now_tick.saturating_sub(slot.start_tick) >= self.timeout_ticks
            {
                slot.state = HandoffState::RolledBack;
                self.outbound_rolled_back += 1;
                rolled += 1;
            }
        }
        rolled
    }
}

/// Compact per-ware economic summary reported by one server shard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WareShardDelta {
    /// Canonical ware identifier (`1..=u16::MAX`).
    pub ware_id: u16,
    /// Net supply surplus (`> 0`) or shortage (`< 0`) across this shard's sectors.
    pub net_supply: i32,
    /// Quantized median price tier (`0` = floor, `128` = nominal average, `255` = ceiling).
    pub median_price_tier: u8,
    /// Bitmask of factions experiencing war-driven demand shocks for this ware.
    pub faction_war_mask: u32,
}

impl WareShardDelta {
    /// Empty placeholder ware delta.
    pub const EMPTY: Self = Self { ware_id: 0, net_supply: 0, median_price_tier: 128, faction_war_mask: 0 };
}

/// Periodic compact economic summary emitted by one server shard (`X4EC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossShardEconomyDigest {
    /// Simulation tick when this digest was sampled.
    pub tick: u64,
    /// Originating server shard index (`0..MAX_SHARDS`).
    pub shard_id: u8,
    /// Number of valid ware entries in `wares[..ware_count]`.
    pub ware_count: u8,
    /// Ware deltas kept strictly in ascending `ware_id` order.
    pub wares: [WareShardDelta; MAX_WARES],
}

impl CrossShardEconomyDigest {
    /// Create an empty economy digest for `(tick, shard_id)`.
    pub const fn new(tick: u64, shard_id: u8) -> Self {
        Self { tick, shard_id, ware_count: 0, wares: [WareShardDelta::EMPTY; MAX_WARES] }
    }

    /// Insert or update one ware entry, keeping `wares[..ware_count]` sorted by ascending `ware_id`.
    pub fn upsert_ware(&mut self, delta: WareShardDelta) -> bool {
        if delta.ware_id == 0 {
            return false;
        }
        let len = usize::from(self.ware_count);
        match self.wares[..len].binary_search_by_key(&delta.ware_id, |w| w.ware_id) {
            Ok(idx) => {
                self.wares[idx] = delta;
                true
            }
            Err(pos) => {
                if len >= MAX_WARES {
                    return false;
                }
                let mut k = len;
                while k > pos {
                    self.wares[k] = self.wares[k - 1];
                    k -= 1;
                }
                self.wares[pos] = delta;
                self.ware_count += 1;
                true
            }
        }
    }

    /// Borrow all populated ware deltas in ascending `ware_id` order.
    pub fn as_slice(&self) -> &[WareShardDelta] {
        let len = usize::from(self.ware_count).min(MAX_WARES);
        &self.wares[..len]
    }
}

/// Encode a `CrossShardEconomyDigest` (`X4EC`) with IEEE 802.3 CRC32 trailer into `out`.
pub fn encode_economy_digest(digest: &CrossShardEconomyDigest, out: &mut [u8]) -> Result<usize, ShardError> {
    let count = usize::from(digest.ware_count);
    if count > MAX_WARES {
        return Err(ShardError::MalformedFrame);
    }
    let total_len = 20 + count * WARE_DELTA_WIRE_BYTES + 4;
    if out.len() < total_len {
        return Err(ShardError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(&ECON_MAGIC);
    out[4] = SHARD_WIRE_VERSION;
    out[5] = digest.shard_id;
    out[6] = digest.ware_count;
    out[7] = 0;
    put_u64(out, 8, digest.tick);
    put_u32(out, 16, 0);

    let mut off = 20usize;
    for w in &digest.wares[..count] {
        put_u16(out, off, w.ware_id);
        out[off + 2] = w.median_price_tier;
        out[off + 3] = 0;
        put_i32(out, off + 4, w.net_supply);
        put_u32(out, off + 8, w.faction_war_mask);
        off += WARE_DELTA_WIRE_BYTES;
    }

    let crc = crc32_ieee(&out[..off]);
    put_u32(out, off, crc);
    Ok(total_len)
}

/// Validate magic, version, length, and CRC32, then decode a `CrossShardEconomyDigest` (`X4EC`).
pub fn decode_economy_digest(data: &[u8]) -> Result<CrossShardEconomyDigest, ShardError> {
    if data.len() < 24 {
        return Err(ShardError::MalformedFrame);
    }
    if data[0..4] != ECON_MAGIC {
        return Err(ShardError::BadMagic);
    }
    if data[4] != SHARD_WIRE_VERSION {
        return Err(ShardError::UnsupportedVersion(data[4]));
    }
    let count = usize::from(data[6]);
    if count > MAX_WARES {
        return Err(ShardError::MalformedFrame);
    }
    let expected_len = 20 + count * WARE_DELTA_WIRE_BYTES + 4;
    if data.len() != expected_len {
        return Err(ShardError::MalformedFrame);
    }
    let trailer_off = expected_len - 4;
    let expected_crc = get_u32(data, trailer_off);
    let actual_crc = crc32_ieee(&data[..trailer_off]);
    if expected_crc != actual_crc {
        return Err(ShardError::ChecksumMismatch { expected: expected_crc, actual: actual_crc });
    }

    let mut digest = CrossShardEconomyDigest::new(get_u64(data, 8), data[5]);
    let mut off = 20usize;
    for _ in 0..count {
        let delta = WareShardDelta {
            ware_id: get_u16(data, off),
            median_price_tier: data[off + 2],
            net_supply: get_i32(data, off + 4),
            faction_war_mask: get_u32(data, off + 8),
        };
        let _ = digest.upsert_ware(delta);
        off += WARE_DELTA_WIRE_BYTES;
    }
    Ok(digest)
}

/// Aggregated galaxy-wide ware view merged deterministically across all reporting server shards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobalWareState {
    /// Canonical ware identifier.
    pub ware_id: u16,
    /// Summed net supply surplus/deficit across all shards.
    pub total_net_supply: i64,
    /// Mean quantized price tier (`0..=255`) across reporting shards.
    pub global_price_tier: u8,
    /// Bitwise union of `faction_war_mask` across all shards.
    pub faction_war_mask: u32,
    /// Number of shards that reported this ware.
    pub reporting_shards: u8,
}

impl GlobalWareState {
    /// Empty placeholder global ware record.
    pub const EMPTY: Self = Self {
        ware_id: 0,
        total_net_supply: 0,
        global_price_tier: 128,
        faction_war_mask: 0,
        reporting_shards: 0,
    };
}

/// Order-independent galaxy-wide economy aggregator merging per-shard `CrossShardEconomyDigest` frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GalaxyEconomySummary {
    /// Number of distinct wares aggregated in `wares[..ware_count]`.
    pub ware_count: usize,
    /// Aggregated ware states kept strictly in ascending `ware_id` order.
    pub wares: [GlobalWareState; MAX_WARES],
    /// Canonical 64-bit digest identical on every shard regardless of digest arrival order.
    pub global_digest: u64,
}

impl GalaxyEconomySummary {
    /// Merge `digests` from multiple shards deterministically (independent of input order).
    pub fn merge(digests: &[CrossShardEconomyDigest]) -> Self {
        let mut wares = [GlobalWareState::EMPTY; MAX_WARES];
        let mut tier_sums = [0u32; MAX_WARES];
        let mut ware_count = 0usize;

        for digest in digests {
            for &w in digest.as_slice() {
                if w.ware_id == 0 {
                    continue;
                }
                match wares[..ware_count].binary_search_by_key(&w.ware_id, |g| g.ware_id) {
                    Ok(idx) => {
                        wares[idx].total_net_supply =
                            wares[idx].total_net_supply.saturating_add(i64::from(w.net_supply));
                        tier_sums[idx] = tier_sums[idx].saturating_add(u32::from(w.median_price_tier));
                        wares[idx].faction_war_mask |= w.faction_war_mask;
                        wares[idx].reporting_shards = wares[idx].reporting_shards.saturating_add(1);
                    }
                    Err(pos) => {
                        if ware_count >= MAX_WARES {
                            continue;
                        }
                        let mut k = ware_count;
                        while k > pos {
                            wares[k] = wares[k - 1];
                            tier_sums[k] = tier_sums[k - 1];
                            k -= 1;
                        }
                        wares[pos] = GlobalWareState {
                            ware_id: w.ware_id,
                            total_net_supply: i64::from(w.net_supply),
                            global_price_tier: w.median_price_tier,
                            faction_war_mask: w.faction_war_mask,
                            reporting_shards: 1,
                        };
                        tier_sums[pos] = u32::from(w.median_price_tier);
                        ware_count += 1;
                    }
                }
            }
        }

        let mut h = lockstep::mix(0x5834_4543_474c_4231 ^ (ware_count as u64));
        for i in 0..ware_count {
            let n = u32::from(wares[i].reporting_shards).max(1);
            wares[i].global_price_tier = (tier_sums[i] / n).min(255) as u8;
            let g = wares[i];
            h = lockstep::mix(h ^ (u64::from(g.ware_id) << 32 | u64::from(g.faction_war_mask)));
            h = lockstep::mix(h ^ (g.total_net_supply as u64));
            h = lockstep::mix(h ^ (u64::from(g.global_price_tier) << 8 | u64::from(g.reporting_shards)));
        }

        Self { ware_count, wares, global_digest: h }
    }

    /// Borrow all aggregated global wares in ascending `ware_id` order.
    pub fn as_slice(&self) -> &[GlobalWareState] {
        &self.wares[..self.ware_count]
    }

    /// Look up one aggregated ware by `ware_id`.
    pub fn get(&self, ware_id: u16) -> Option<&GlobalWareState> {
        self.as_slice().binary_search_by_key(&ware_id, |w| w.ware_id).ok().map(|idx| &self.wares[idx])
    }
}
