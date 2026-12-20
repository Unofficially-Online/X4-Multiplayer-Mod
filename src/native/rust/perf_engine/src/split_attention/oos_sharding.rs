//! CPU-weighted Low-Attention (OOS) sector sharding planner and deterministic OOS tick-stride policy.
//! Assigns heavy OOS sectors proportionally to each peer's CPU headroom using exact integer arithmetic.

use x4::lockstep;

/// Maximum galaxy sectors tracked by `OosShardPlanner` (`0..256`).
pub const MAX_OOS_SECTORS: usize = 256;
/// Maximum concurrent peers tracked (`SERVER_SLOT = 0` plus player slots `1..=16`).
pub const MAX_OOS_PEERS: usize = 17;
/// Sentinel owner slot indicating a sector is inactive or not yet assigned.
pub const NO_OOS_OWNER: u8 = u8::MAX;
/// Maximum sector migration intents emitted during a single rebalance pass.
pub const MAX_OOS_MOVES_PER_PASS: usize = 32;
/// Default sustained load-ratio imbalance percentage required before migrating an owned sector (`20%`).
pub const DEFAULT_REBALANCE_DEADBAND_PCT: u32 = 20;
/// Default sustained imbalance dwell before rebalancing (`1,800` ticks = `30 s` at 60 Hz).
pub const DEFAULT_REBALANCE_HOLD_TICKS: u64 = 1_800;
/// Default 60 Hz simulation step budget in microseconds (`16,667 us`).
pub const DEFAULT_STEP_BUDGET_US: u32 = 16_667;
/// Dedicated/parked server capacity bonus in percent (`150%` due to zero GPU/render overhead).
pub const DEDICATED_SERVER_BONUS_PCT: u32 = 150;
/// Tick stride for player-occupied, combat, or heavy OOS sectors (every tick).
pub const STRIDE_EVERY_TICK: u8 = 1;
/// Tick stride for quiet, player-free, non-combat OOS sectors (every 2nd tick).
pub const STRIDE_QUIET_2X: u8 = 2;
/// Tick stride for empty, player-free, non-combat OOS sectors (every 4th tick).
pub const STRIDE_EMPTY_4X: u8 = 4;

/// Fixed-point CPU capacity profile for one session peer (`SERVER_SLOT = 0` or player `1..=16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerCapacity {
    /// Session slot (`0` = dedicated server, `1..=16` = player slot).
    pub slot_id: u8,
    /// CPU cores available to simulation workers on this peer.
    pub core_count: u16,
    /// Recent measured simulation step busy time in microseconds (`0` = idle/unknown).
    pub busy_us: u32,
    /// Target step budget in microseconds (`0` defaults to `DEFAULT_STEP_BUDGET_US`).
    pub step_budget_us: u32,
    /// `true` for a headless/parked dedicated server with no local rendering overhead.
    pub is_dedicated_server: bool,
    /// `true` to opt this peer out of OOS ownership (`weight = 0`, renders only local bubble).
    pub opt_out_oos: bool,
    /// Optional explicit positive weight override (`0` computes dynamically from cores and headroom).
    pub explicit_weight: u32,
}

impl PeerCapacity {
    /// Empty placeholder peer capacity for fixed-array initialization.
    pub const EMPTY: Self = Self {
        slot_id: NO_OOS_OWNER,
        core_count: 0,
        busy_us: 0,
        step_budget_us: DEFAULT_STEP_BUDGET_US,
        is_dedicated_server: false,
        opt_out_oos: true,
        explicit_weight: 0,
    };

    /// Construct a standard dynamic peer capacity from `(slot_id, core_count, busy_us)`.
    pub const fn new(slot_id: u8, core_count: u16, busy_us: u32) -> Self {
        Self {
            slot_id,
            core_count,
            busy_us,
            step_budget_us: DEFAULT_STEP_BUDGET_US,
            is_dedicated_server: false,
            opt_out_oos: false,
            explicit_weight: 0,
        }
    }

    /// Construct a peer capacity with an explicit fixed integer weight (`0` opts out of OOS ownership).
    pub const fn with_weight(slot_id: u8, weight: u32, is_dedicated_server: bool) -> Self {
        Self {
            slot_id,
            core_count: 1,
            busy_us: 0,
            step_budget_us: DEFAULT_STEP_BUDGET_US,
            is_dedicated_server,
            opt_out_oos: weight == 0,
            explicit_weight: weight,
        }
    }

    /// Compute deterministic fixed-point capacity weight (`0` when opted out, else `>= 1`).
    pub const fn compute_weight(&self) -> u32 {
        if self.opt_out_oos {
            return 0;
        }
        if self.explicit_weight > 0 {
            return self.explicit_weight;
        }
        let budget = if self.step_budget_us == 0 { DEFAULT_STEP_BUDGET_US } else { self.step_budget_us };
        let cores = if self.core_count == 0 { 1u64 } else { self.core_count as u64 };
        // Spare headroom in permille (50..=1000) so overloaded machines receive minimal OOS load.
        let headroom_permille = if self.busy_us >= budget {
            50u64
        } else {
            let spare = (budget - self.busy_us) as u64;
            let raw = (spare * 1_000) / (budget as u64);
            if raw < 50 { 50 } else { raw }
        };
        let bonus = if self.is_dedicated_server { DEDICATED_SERVER_BONUS_PCT as u64 } else { 100u64 };
        let scaled = (cores * headroom_permille * bonus) / 10_000;
        if scaled == 0 {
            1
        } else if scaled > u32::MAX as u64 {
            u32::MAX
        } else {
            scaled as u32
        }
    }
}

/// Deterministic integer workload inputs for one Low-Attention (OOS) sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosSectorLoad {
    /// Sector identifier (`0..MAX_OOS_SECTORS`).
    pub sector_id: u16,
    /// Active AI and civilian ships simulating in OOS within `sector_id`.
    pub ship_count: u32,
    /// Active stations and production complexes in `sector_id`.
    pub station_count: u32,
    /// Active station/ship turrets resolving OOS combat in `sector_id`.
    pub turret_count: u32,
    /// `true` when active OOS combat is occurring inside `sector_id`.
    pub active_combat: bool,
    /// `true` when any human player owns ships or stations inside `sector_id`.
    pub has_player_assets: bool,
}

impl OosSectorLoad {
    /// Empty placeholder OOS sector load.
    pub const EMPTY: Self = Self {
        sector_id: 0,
        ship_count: 0,
        station_count: 0,
        turret_count: 0,
        active_combat: false,
        has_player_assets: false,
    };

    /// Compute deterministic positive integer OOS simulation load score for this sector.
    pub const fn load_score(&self) -> u32 {
        let base = 1u64
            + (self.ship_count as u64) * 4
            + (self.station_count as u64) * 12
            + (self.turret_count as u64) * 2;
        let weighted = if self.active_combat { base + base / 2 } else { base };
        if weighted > u32::MAX as u64 { u32::MAX } else { weighted as u32 }
    }
}

/// Compact sector ownership transfer emitted when `OosShardPlanner` moves an OOS sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosSectorMove {
    /// Sector being reassigned.
    pub sector_id: u16,
    /// Previous owner slot (`NO_OOS_OWNER` is never emitted here).
    pub from_slot: u8,
    /// New authoritative owner slot.
    pub to_slot: u8,
}

impl OosSectorMove {
    /// Empty placeholder sector move.
    pub const EMPTY: Self = Self { sector_id: 0, from_slot: NO_OOS_OWNER, to_slot: NO_OOS_OWNER };
}

/// Anti-flap rebalance hysteresis and migration-rate settings for `OosShardPlanner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosShardConfig {
    /// Sustained load-ratio imbalance percentage required before migrating an owned sector (`> pct`).
    pub rebalance_deadband_pct: u32,
    /// Consecutive ticks imbalance must persist before migrating owned sectors (`1,800` = `30 s` @ 60 Hz).
    pub rebalance_hold_ticks: u64,
    /// Maximum owned sectors migrated in a single rebalance pass (`1..=MAX_OOS_MOVES_PER_PASS`).
    pub max_moves_per_pass: usize,
}

impl OosShardConfig {
    /// Default anti-flap configuration (`> 20%` deadband, `1,800`-tick / `30 s` hold, up to 32 moves/pass).
    pub const DEFAULT: Self = Self {
        rebalance_deadband_pct: DEFAULT_REBALANCE_DEADBAND_PCT,
        rebalance_hold_ticks: DEFAULT_REBALANCE_HOLD_TICKS,
        max_moves_per_pass: MAX_OOS_MOVES_PER_PASS,
    };
}

impl Default for OosShardConfig {
    /// Default anti-flap OOS sharding configuration.
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Output of one deterministic `OosShardPlanner::plan` evaluation at `tick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosShardPlan {
    /// Simulation tick when this OOS ownership plan was computed.
    pub tick: u64,
    /// Number of canonical peers recorded in `peer_*[..active_peer_count]`.
    pub active_peer_count: usize,
    /// Number of active OOS sectors assigned to an owner.
    pub assigned_sector_count: usize,
    /// Authoritative owner slot per sector `0..256` (`NO_OOS_OWNER` when inactive).
    pub owner: [u8; MAX_OOS_SECTORS],
    /// Active peer slot IDs sorted in ascending order.
    pub peer_slots: [u8; MAX_OOS_PEERS],
    /// Deterministic capacity weight per sorted active peer.
    pub peer_weights: [u32; MAX_OOS_PEERS],
    /// Total assigned OOS load score per sorted active peer.
    pub peer_loads: [u64; MAX_OOS_PEERS],
    /// Assigned OOS sector count per sorted active peer.
    pub peer_sector_counts: [u16; MAX_OOS_PEERS],
    /// Number of sector migration intents recorded in `moves[..move_count]`.
    pub move_count: usize,
    /// Sector ownership transfers emitted during this step.
    pub moves: [OosSectorMove; MAX_OOS_MOVES_PER_PASS],
    /// Permutation-invariant 64-bit digest over peer weights and sector ownership.
    pub plan_digest: u64,
}

impl OosShardPlan {
    /// Empty placeholder OOS shard plan.
    pub const EMPTY: Self = Self {
        tick: 0,
        active_peer_count: 0,
        assigned_sector_count: 0,
        owner: [NO_OOS_OWNER; MAX_OOS_SECTORS],
        peer_slots: [NO_OOS_OWNER; MAX_OOS_PEERS],
        peer_weights: [0; MAX_OOS_PEERS],
        peer_loads: [0; MAX_OOS_PEERS],
        peer_sector_counts: [0; MAX_OOS_PEERS],
        move_count: 0,
        moves: [OosSectorMove::EMPTY; MAX_OOS_MOVES_PER_PASS],
        plan_digest: 0,
    };

    /// Return the authoritative owner slot of `sector_id`, if assigned.
    pub const fn owner_of(&self, sector_id: u16) -> Option<u8> {
        if (sector_id as usize) >= MAX_OOS_SECTORS {
            return None;
        }
        let slot = self.owner[sector_id as usize];
        if slot == NO_OOS_OWNER { None } else { Some(slot) }
    }

    /// Borrow all sector migration intents emitted on this tick.
    pub fn moves_slice(&self) -> &[OosSectorMove] {
        let len = self.move_count.min(MAX_OOS_MOVES_PER_PASS);
        &self.moves[..len]
    }

    /// Look up the sorted peer index for `slot_id`.
    fn peer_index(&self, slot_id: u8) -> Option<usize> {
        self.peer_slots[..self.active_peer_count].binary_search(&slot_id).ok()
    }

    /// Return total assigned OOS load score owned by `slot_id`.
    pub fn load_for_slot(&self, slot_id: u8) -> u64 {
        self.peer_index(slot_id).map_or(0, |i| self.peer_loads[i])
    }

    /// Return number of OOS sectors owned by `slot_id`.
    pub fn sector_count_for_slot(&self, slot_id: u8) -> u16 {
        self.peer_index(slot_id).map_or(0, |i| self.peer_sector_counts[i])
    }

    /// Return computed capacity weight for `slot_id`.
    pub fn weight_for_slot(&self, slot_id: u8) -> u32 {
        self.peer_index(slot_id).map_or(0, |i| self.peer_weights[i])
    }

    /// Return summed OOS load score across all active sectors.
    pub fn total_load(&self) -> u64 {
        let mut total = 0u64;
        for &ld in &self.peer_loads[..self.active_peer_count] {
            total = total.saturating_add(ld);
        }
        total
    }

    /// Return `slot_id`'s assigned share of total OOS load in integer permille (`0..=1000`).
    pub fn load_share_permille(&self, slot_id: u8) -> u32 {
        let total = self.total_load();
        if total == 0 {
            return 0;
        }
        let mine = self.load_for_slot(slot_id);
        ((u128::from(mine) * 1_000) / u128::from(total)) as u32
    }
}

/// Compare two exact rational ratios `num_a / den_a < num_b / den_b` without floating point.
#[inline]
const fn ratio_lt(num_a: u64, den_a: u32, num_b: u64, den_b: u32) -> bool {
    (num_a as u128) * (den_b as u128) < (num_b as u128) * (den_a as u128)
}

/// Compare two exact rational ratios `num_a / den_a > num_b / den_b` without floating point.
#[inline]
const fn ratio_gt(num_a: u64, den_a: u32, num_b: u64, den_b: u32) -> bool {
    (num_a as u128) * (den_b as u128) > (num_b as u128) * (den_a as u128)
}

/// Return `true` when `hot` exceeds `cool`'s load-per-capacity ratio by strictly more than `deadband_pct`.
#[inline]
const fn exceeds_deadband(
    hot_load: u64,
    hot_cap: u32,
    hot_sectors: u16,
    cool_load: u64,
    cool_cap: u32,
    deadband_pct: u32,
) -> bool {
    if cool_load == 0 {
        return hot_load > 0 && hot_sectors > 1;
    }
    let lhs = (hot_load as u128) * (cool_cap as u128) * 100;
    let rhs = (cool_load as u128) * (hot_cap as u128) * ((100u64 + deadband_pct as u64) as u128);
    lhs > rhs
}

/// Sort peer `(slot_id, weight)` pairs ascending by `(slot_id, weight)` for permutation invariance.
fn sort_peers_by_slot(peers: &mut [(u8, u32)]) {
    for i in 1..peers.len() {
        let key = peers[i];
        let mut j = i;
        while j > 0 && (peers[j - 1].0 > key.0 || (peers[j - 1].0 == key.0 && peers[j - 1].1 > key.1)) {
            peers[j] = peers[j - 1];
            j -= 1;
        }
        peers[j] = key;
    }
}

/// Sort `(sector_id, load_score)` pairs ascending by `(sector_id, load_score)` for deduplication.
fn sort_sectors_by_id(sectors: &mut [(u16, u32)]) {
    for i in 1..sectors.len() {
        let key = sectors[i];
        let mut j = i;
        while j > 0 && (sectors[j - 1].0 > key.0 || (sectors[j - 1].0 == key.0 && sectors[j - 1].1 > key.1)) {
            sectors[j] = sectors[j - 1];
            j -= 1;
        }
        sectors[j] = key;
    }
}

/// Sort unassigned `(sector_id, load_score)` pairs descending by `load_score`, then ascending `sector_id`.
fn sort_sectors_lpt(sectors: &mut [(u16, u32)]) {
    for i in 1..sectors.len() {
        let key = sectors[i];
        let mut j = i;
        while j > 0 && (sectors[j - 1].1 < key.1 || (sectors[j - 1].1 == key.1 && sectors[j - 1].0 > key.0)) {
            sectors[j] = sectors[j - 1];
            j -= 1;
        }
        sectors[j] = key;
    }
}

/// Compute a permutation-invariant 64-bit digest over active peer weights and sector ownership.
fn compute_oos_digest(
    peer_slots: &[u8],
    peer_weights: &[u32],
    owner: &[u8; MAX_OOS_SECTORS],
    assigned_count: usize,
) -> u64 {
    let mut h =
        lockstep::mix(0x4f4f_5353_4852_4431 ^ ((peer_slots.len() as u64) << 16 | assigned_count as u64));
    for (&slot, &weight) in peer_slots.iter().zip(peer_weights.iter()) {
        h = lockstep::mix(h ^ ((u64::from(slot) << 32) | u64::from(weight)));
    }
    for (sec, &slot) in owner.iter().enumerate() {
        if slot != NO_OOS_OWNER {
            h = lockstep::mix(h ^ ((sec as u64) << 8 | u64::from(slot)));
        }
    }
    h
}

/// Stateful deterministic CPU-weighted LPT OOS sector shard planner with anti-flap hysteresis (`no_std`).
#[derive(Clone, Copy, Debug)]
pub struct OosShardPlanner {
    /// Active anti-flap rebalance deadband, dwell ticks, and move cap.
    config: OosShardConfig,
    /// Persistent owner slot per sector `0..256` (`NO_OOS_OWNER` when unassigned).
    owner: [u8; MAX_OOS_SECTORS],
    /// Tick when sustained load-ratio imbalance first exceeded `deadband_pct` (`u64::MAX` = balanced).
    imbalance_since: u64,
    /// Cumulative sector migrations executed across all rebalance and failover passes.
    total_migrations: u64,
    /// Most recent tick planned.
    last_tick: u64,
}

impl OosShardPlanner {
    /// Const-initialize a new `OosShardPlanner` with `config` and clean ownership state.
    pub const fn new(config: OosShardConfig) -> Self {
        Self {
            config,
            owner: [NO_OOS_OWNER; MAX_OOS_SECTORS],
            imbalance_since: u64::MAX,
            total_migrations: 0,
            last_tick: 0,
        }
    }

    /// Return the active `OosShardConfig`.
    pub const fn config(&self) -> OosShardConfig {
        self.config
    }

    /// Reset all ownership, hysteresis dwell timers, and cumulative migration counters.
    pub fn reset(&mut self) {
        self.owner = [NO_OOS_OWNER; MAX_OOS_SECTORS];
        self.imbalance_since = u64::MAX;
        self.total_migrations = 0;
        self.last_tick = 0;
    }

    /// Return cumulative sector migrations performed across all passes.
    pub const fn total_migrations(&self) -> u64 {
        self.total_migrations
    }

    /// Find the eligible peer indices `(hot, cool)` with maximum and minimum `load / weight` ratios.
    fn find_hot_and_cool(
        peer_count: usize,
        peer_weights: &[u32; MAX_OOS_PEERS],
        peer_loads: &[u64; MAX_OOS_PEERS],
    ) -> Option<(usize, usize)> {
        let mut hot = usize::MAX;
        let mut cool = usize::MAX;
        for i in 0..peer_count {
            let cap = peer_weights[i];
            if cap == 0 {
                continue;
            }
            if hot == usize::MAX
                || ratio_gt(peer_loads[i], cap, peer_loads[hot], peer_weights[hot])
                || ((peer_loads[i] as u128) * (peer_weights[hot] as u128)
                    == (peer_loads[hot] as u128) * (cap as u128)
                    && peer_loads[i] > peer_loads[hot])
            {
                hot = i;
            }
            if cool == usize::MAX
                || ratio_lt(peer_loads[i], cap, peer_loads[cool], peer_weights[cool])
                || ((peer_loads[i] as u128) * (peer_weights[cool] as u128)
                    == (peer_loads[cool] as u128) * (cap as u128)
                    && cap > peer_weights[cool])
            {
                cool = i;
            }
        }
        if hot == usize::MAX || cool == usize::MAX { None } else { Some((hot, cool)) }
    }

    /// Pick the eligible peer minimizing post-assignment `(load + sector_load) / weight` via integer cross-multiply.
    fn pick_lpt_peer(
        sector_load: u32,
        peer_count: usize,
        peer_weights: &[u32; MAX_OOS_PEERS],
        peer_loads: &[u64; MAX_OOS_PEERS],
    ) -> usize {
        let mut best = usize::MAX;
        let add = u64::from(sector_load);
        for i in 0..peer_count {
            let cap = peer_weights[i];
            if cap == 0 {
                continue;
            }
            if best == usize::MAX {
                best = i;
                continue;
            }
            let best_cap = peer_weights[best];
            let cand_load = peer_loads[i].saturating_add(add);
            let best_load = peer_loads[best].saturating_add(add);
            let lhs = u128::from(cand_load) * u128::from(best_cap);
            let rhs = u128::from(best_load) * u128::from(cap);
            if lhs < rhs || (lhs == rhs && cap > best_cap) {
                best = i;
            }
        }
        best
    }

    /// Compute deterministic CPU-weighted OOS sector ownership at `tick` with anti-flap rebalance hysteresis.
    pub fn plan(&mut self, tick: u64, peers: &[PeerCapacity], sectors: &[OosSectorLoad]) -> OosShardPlan {
        // 1. Canonicalize peers in ascending slot_id order (100% permutation invariant).
        let mut raw_peers = [(NO_OOS_OWNER, 0u32); MAX_OOS_PEERS];
        let mut raw_peer_len = 0usize;
        for p in peers {
            if usize::from(p.slot_id) >= MAX_OOS_PEERS {
                continue;
            }
            if raw_peer_len < MAX_OOS_PEERS {
                raw_peers[raw_peer_len] = (p.slot_id, p.compute_weight());
                raw_peer_len += 1;
            }
        }
        sort_peers_by_slot(&mut raw_peers[..raw_peer_len]);

        let mut plan = OosShardPlan { tick, ..OosShardPlan::EMPTY };
        let mut eligible_count = 0usize;
        for &(slot, weight) in &raw_peers[..raw_peer_len] {
            if plan.active_peer_count > 0 && plan.peer_slots[plan.active_peer_count - 1] == slot {
                let last = plan.active_peer_count - 1;
                if plan.peer_weights[last] == 0 && weight > 0 {
                    eligible_count += 1;
                }
                plan.peer_weights[last] = weight;
                continue;
            }
            let idx = plan.active_peer_count;
            plan.peer_slots[idx] = slot;
            plan.peer_weights[idx] = weight;
            plan.active_peer_count += 1;
            if weight > 0 {
                eligible_count += 1;
            }
        }
        if plan.active_peer_count == 0 {
            self.owner = [NO_OOS_OWNER; MAX_OOS_SECTORS];
            self.imbalance_since = u64::MAX;
            self.last_tick = tick;
            return plan;
        }
        // Fail-safe: if every connected peer opted out of OOS, lowest slot_id acts as fallback authority.
        if eligible_count == 0 {
            plan.peer_weights[0] = 1;
            eligible_count = 1;
        }

        // 2. Canonicalize active sectors by ascending sector_id and deduplicate.
        let mut raw_secs = [(0u16, 0u32); MAX_OOS_SECTORS];
        let mut raw_sec_len = 0usize;
        for s in sectors {
            if usize::from(s.sector_id) >= MAX_OOS_SECTORS {
                continue;
            }
            if raw_sec_len < MAX_OOS_SECTORS {
                raw_secs[raw_sec_len] = (s.sector_id, s.load_score());
                raw_sec_len += 1;
            }
        }
        sort_sectors_by_id(&mut raw_secs[..raw_sec_len]);

        let mut sec_load = [0u32; MAX_OOS_SECTORS];
        let mut sec_active = [false; MAX_OOS_SECTORS];
        let mut unassigned = [(0u16, 0u32); MAX_OOS_SECTORS];
        let mut unassigned_len = 0usize;
        let mut prev_owner_map = [NO_OOS_OWNER; MAX_OOS_SECTORS];

        let mut dedup_secs = [(0u16, 0u32); MAX_OOS_SECTORS];
        let mut dedup_len = 0usize;
        for &(sec, load) in &raw_secs[..raw_sec_len] {
            if dedup_len > 0 && dedup_secs[dedup_len - 1].0 == sec {
                dedup_secs[dedup_len - 1].1 = load;
            } else {
                dedup_secs[dedup_len] = (sec, load);
                dedup_len += 1;
            }
        }

        // Clear inactive sectors from persistent owner table and tally still-valid owners.
        for &(sec, load) in &dedup_secs[..dedup_len] {
            let s = usize::from(sec);
            sec_active[s] = true;
            sec_load[s] = load;
            let prev = self.owner[s];
            prev_owner_map[s] = prev;
            if let Ok(p_idx) = plan.peer_slots[..plan.active_peer_count].binary_search(&prev)
                && plan.peer_weights[p_idx] > 0
            {
                plan.owner[s] = prev;
                plan.peer_loads[p_idx] = plan.peer_loads[p_idx].saturating_add(u64::from(load));
                plan.peer_sector_counts[p_idx] = plan.peer_sector_counts[p_idx].saturating_add(1);
                plan.assigned_sector_count += 1;
            } else {
                unassigned[unassigned_len] = (sec, load);
                unassigned_len += 1;
            }
        }
        for (owner_slot, &active) in self.owner.iter_mut().zip(sec_active.iter()) {
            if !active {
                *owner_slot = NO_OOS_OWNER;
            }
        }

        // 3. CPU-weighted LPT assignment for all newly added or disconnected-owner sectors.
        sort_sectors_lpt(&mut unassigned[..unassigned_len]);
        let max_moves = self.config.max_moves_per_pass.clamp(1, MAX_OOS_MOVES_PER_PASS);
        for &(sec, load) in &unassigned[..unassigned_len] {
            let s = usize::from(sec);
            let p_idx =
                Self::pick_lpt_peer(load, plan.active_peer_count, &plan.peer_weights, &plan.peer_loads);
            let dst_slot = plan.peer_slots[p_idx];
            plan.owner[s] = dst_slot;
            self.owner[s] = dst_slot;
            plan.peer_loads[p_idx] = plan.peer_loads[p_idx].saturating_add(u64::from(load));
            plan.peer_sector_counts[p_idx] = plan.peer_sector_counts[p_idx].saturating_add(1);
            plan.assigned_sector_count += 1;

            let prev = prev_owner_map[s];
            if prev != NO_OOS_OWNER && prev != dst_slot {
                self.total_migrations = self.total_migrations.saturating_add(1);
                if plan.move_count < MAX_OOS_MOVES_PER_PASS {
                    plan.moves[plan.move_count] =
                        OosSectorMove { sector_id: sec, from_slot: prev, to_slot: dst_slot };
                    plan.move_count += 1;
                }
            }
        }

        // 4. Anti-flap rebalance hysteresis: migrate owned sectors only after sustained >deadband imbalance.
        if eligible_count >= 2 && plan.assigned_sector_count >= 2 {
            if let Some((hot, cool)) =
                Self::find_hot_and_cool(plan.active_peer_count, &plan.peer_weights, &plan.peer_loads)
            {
                let imbalanced = hot != cool
                    && exceeds_deadband(
                        plan.peer_loads[hot],
                        plan.peer_weights[hot],
                        plan.peer_sector_counts[hot],
                        plan.peer_loads[cool],
                        plan.peer_weights[cool],
                        self.config.rebalance_deadband_pct,
                    );
                if !imbalanced {
                    self.imbalance_since = u64::MAX;
                } else {
                    if self.imbalance_since == u64::MAX {
                        self.imbalance_since = tick;
                    }
                    if tick.saturating_sub(self.imbalance_since) >= self.config.rebalance_hold_ticks {
                        let mut moved_any = false;
                        for _ in 0..max_moves {
                            let Some((h_idx, c_idx)) = Self::find_hot_and_cool(
                                plan.active_peer_count,
                                &plan.peer_weights,
                                &plan.peer_loads,
                            ) else {
                                break;
                            };
                            if h_idx == c_idx
                                || !exceeds_deadband(
                                    plan.peer_loads[h_idx],
                                    plan.peer_weights[h_idx],
                                    plan.peer_sector_counts[h_idx],
                                    plan.peer_loads[c_idx],
                                    plan.peer_weights[c_idx],
                                    self.config.rebalance_deadband_pct,
                                )
                            {
                                break;
                            }
                            let h_slot = plan.peer_slots[h_idx];
                            let c_slot = plan.peer_slots[c_idx];
                            let h_cap = plan.peer_weights[h_idx];
                            let c_cap = plan.peer_weights[c_idx];
                            let old_h_load = plan.peer_loads[h_idx];
                            let old_c_load = plan.peer_loads[c_idx];

                            // Pick sector on `h_idx` whose transfer most reduces max(hot_ratio, cool_ratio).
                            let mut best_sec = MAX_OOS_SECTORS;
                            let mut best_peak_num = old_h_load;
                            let mut best_peak_den = h_cap;

                            for s in 0..MAX_OOS_SECTORS {
                                if !sec_active[s] || plan.owner[s] != h_slot {
                                    continue;
                                }
                                let w = u64::from(sec_load[s]);
                                let new_h = old_h_load.saturating_sub(w);
                                let new_c = old_c_load.saturating_add(w);
                                let (peak_num, peak_den) = if ratio_gt(new_c, c_cap, new_h, h_cap) {
                                    (new_c, c_cap)
                                } else {
                                    (new_h, h_cap)
                                };
                                if ratio_lt(peak_num, peak_den, best_peak_num, best_peak_den) {
                                    best_peak_num = peak_num;
                                    best_peak_den = peak_den;
                                    best_sec = s;
                                }
                            }
                            if best_sec == MAX_OOS_SECTORS {
                                break;
                            }

                            let w = u64::from(sec_load[best_sec]);
                            plan.owner[best_sec] = c_slot;
                            self.owner[best_sec] = c_slot;
                            plan.peer_loads[h_idx] = plan.peer_loads[h_idx].saturating_sub(w);
                            plan.peer_loads[c_idx] = plan.peer_loads[c_idx].saturating_add(w);
                            plan.peer_sector_counts[h_idx] = plan.peer_sector_counts[h_idx].saturating_sub(1);
                            plan.peer_sector_counts[c_idx] = plan.peer_sector_counts[c_idx].saturating_add(1);
                            self.total_migrations = self.total_migrations.saturating_add(1);
                            moved_any = true;
                            if plan.move_count < MAX_OOS_MOVES_PER_PASS {
                                plan.moves[plan.move_count] = OosSectorMove {
                                    sector_id: best_sec as u16,
                                    from_slot: h_slot,
                                    to_slot: c_slot,
                                };
                                plan.move_count += 1;
                            }
                        }
                        if moved_any {
                            self.imbalance_since = u64::MAX;
                        }
                    }
                }
            }
        } else {
            self.imbalance_since = u64::MAX;
        }

        plan.plan_digest = compute_oos_digest(
            &plan.peer_slots[..plan.active_peer_count],
            &plan.peer_weights[..plan.active_peer_count],
            &plan.owner,
            plan.assigned_sector_count,
        );
        self.last_tick = tick;
        plan
    }
}

impl Default for OosShardPlanner {
    /// Default `OosShardPlanner` with standard `20%` / `30 s` anti-flap hysteresis.
    fn default() -> Self {
        Self::new(OosShardConfig::DEFAULT)
    }
}

/// Deterministic zero-desync OOS tick-stride policy for empty/quiet player-free sectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosStridePolicy {
    /// Maximum load score eligible for `empty_stride` (`4x` stride by default).
    pub empty_load_max: u32,
    /// Maximum load score eligible for `quiet_stride` (`2x` stride by default).
    pub quiet_load_max: u32,
    /// Tick stride applied to quiet player-free non-combat sectors (`2`).
    pub quiet_stride: u8,
    /// Tick stride applied to empty player-free non-combat sectors (`4`).
    pub empty_stride: u8,
}

impl OosStridePolicy {
    /// Default lockstep OOS tick-stride policy (`4x` empty, `2x` quiet, `1x` player/combat/heavy).
    pub const DEFAULT: Self = Self {
        empty_load_max: 5,
        quiet_load_max: 24,
        quiet_stride: STRIDE_QUIET_2X,
        empty_stride: STRIDE_EMPTY_4X,
    };

    /// Return the deterministic tick stride (`1`, `2`, or `4`) for one OOS sector.
    pub const fn stride_for_sector(&self, load: OosSectorLoad, has_player_assets: bool) -> u8 {
        if has_player_assets || load.has_player_assets || load.active_combat {
            return STRIDE_EVERY_TICK;
        }
        let score = load.load_score();
        if score <= self.empty_load_max {
            if self.empty_stride == 0 { STRIDE_EVERY_TICK } else { self.empty_stride }
        } else if score <= self.quiet_load_max {
            if self.quiet_stride == 0 { STRIDE_EVERY_TICK } else { self.quiet_stride }
        } else {
            STRIDE_EVERY_TICK
        }
    }

    /// Return `true` when `sector_id` should simulate on `tick` (phase-staggered evenly across ticks).
    pub const fn should_tick_oos_sector(
        &self,
        tick: u64,
        sector_id: u16,
        load: OosSectorLoad,
        has_player_assets: bool,
    ) -> bool {
        let stride = self.stride_for_sector(load, has_player_assets) as u64;
        if stride <= 1 {
            return true;
        }
        tick.wrapping_add(sector_id as u64).is_multiple_of(stride)
    }
}

impl Default for OosStridePolicy {
    /// Default lockstep OOS tick-stride policy.
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Evaluate `OosStridePolicy::DEFAULT` for `(tick, sector_id, load, has_player_assets)`.
pub const fn should_tick_oos_sector(
    tick: u64,
    sector_id: u16,
    load: OosSectorLoad,
    has_player_assets: bool,
) -> bool {
    OosStridePolicy::DEFAULT.should_tick_oos_sector(tick, sector_id, load, has_player_assets)
}
