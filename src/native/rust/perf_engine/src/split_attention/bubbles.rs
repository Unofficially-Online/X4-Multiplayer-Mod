//! Deterministic high-attention bubble planner with dual spatial/temporal hysteresis and authority election.
//! Maps up to 16 active players into disjoint shared-lockstep bubbles with permutation-invariant digests.

use x4::lockstep;

/// Maximum number of concurrent player slots tracked by `BubblePlanner` (`slot_id` in `1..=16`).
pub const MAX_PLAYERS: usize = 16;
/// Canonical authority slot ID for a headless/dedicated server (`0`).
pub const SERVER_SLOT: u8 = 0;
/// Default distance threshold in meters within which two players merge immediately (100 km).
pub const MERGE_RADIUS_M: f64 = 100_000.0;
/// Default distance threshold in meters beyond which merged players begin split dwell (135 km).
pub const SPLIT_RADIUS_M: f64 = 135_000.0;
/// Default consecutive separated ticks required before splitting a merged pair (2.0 s at 60 Hz).
pub const SPLIT_HOLD_TICKS: u32 = 120;

/// Authority election policy for active high-attention bubbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorityMode {
    /// Peer-hosted hybrid mode: each bubble elects its minimum member `slot_id` (`1..=16`).
    PeerHost,
    /// Dedicated/parked server mode: `SERVER_SLOT` (`0`) owns canonical authority for every bubble.
    DedicatedServer,
}

/// Configuration controlling merge radius, split deadband, hold dwell, and authority election.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleConfig {
    /// Policy selecting canonical bubble authority (`PeerHost` or `DedicatedServer`).
    pub authority_mode: AuthorityMode,
    /// Immediate merge radius in meters (`<= merge_radius_m` merges on tick 0).
    pub merge_radius_m: f64,
    /// Split deadband radius in meters (`>= split_radius_m` starts split hold countdown).
    pub split_radius_m: f64,
    /// Consecutive separated ticks required before breaking a previously merged link.
    pub split_hold_ticks: u32,
    /// When `true`, any two players sharing the same `sector_id` always merge regardless of distance.
    pub merge_same_sector: bool,
    /// When `true`, `merge_radius_m`/`split_radius_m` also apply across differing `sector_id` values.
    pub cross_sector_radius_merge: bool,
}

impl BubbleConfig {
    /// Default peer-hosted configuration (same-sector merge, 100 km / 135 km hysteresis, 120-tick dwell).
    pub const fn default_peer() -> Self {
        Self {
            authority_mode: AuthorityMode::PeerHost,
            merge_radius_m: MERGE_RADIUS_M,
            split_radius_m: SPLIT_RADIUS_M,
            split_hold_ticks: SPLIT_HOLD_TICKS,
            merge_same_sector: true,
            cross_sector_radius_merge: false,
        }
    }

    /// Default dedicated-server configuration (`SERVER_SLOT = 0` authority for every bubble).
    pub const fn default_dedicated() -> Self {
        Self {
            authority_mode: AuthorityMode::DedicatedServer,
            merge_radius_m: MERGE_RADIUS_M,
            split_radius_m: SPLIT_RADIUS_M,
            split_hold_ticks: SPLIT_HOLD_TICKS,
            merge_same_sector: true,
            cross_sector_radius_merge: false,
        }
    }

    /// Intra-sector zone/radius configuration allowing large sectors to split beyond `SPLIT_RADIUS_M`.
    pub const fn zone_radius(authority_mode: AuthorityMode) -> Self {
        Self {
            authority_mode,
            merge_radius_m: MERGE_RADIUS_M,
            split_radius_m: SPLIT_RADIUS_M,
            split_hold_ticks: SPLIT_HOLD_TICKS,
            merge_same_sector: false,
            cross_sector_radius_merge: false,
        }
    }
}

impl Default for BubbleConfig {
    /// Default to peer-hosted sector split-attention configuration.
    fn default() -> Self {
        Self::default_peer()
    }
}

/// Snapshot of one active player's spatial presence for bubble planning at a simulation tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerPresence {
    /// Player slot identifier (`1..=16`; `0` is reserved for `SERVER_SLOT` and ignored if passed).
    pub slot_id: u8,
    /// Current sector runtime identifier containing this player's view point.
    pub sector_id: u32,
    /// Current zone identifier within `sector_id` (`0` if unspecified).
    pub zone_id: u32,
    /// Sector-space (or cluster-space) position `[x, y, z]` in meters.
    pub pos: [f64; 3],
}

impl PlayerPresence {
    /// Empty placeholder presence for fixed-capacity array initialization.
    pub const EMPTY: Self = Self { slot_id: 0, sector_id: 0, zone_id: 0, pos: [0.0; 3] };
}

/// One disjoint high-attention bubble covering one solo player or a merged shared-lockstep group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bubble {
    /// Canonical 1-based bubble identifier assigned in ascending minimum-member order.
    pub bubble_id: u8,
    /// Elected canonical authority (`SERVER_SLOT = 0` in dedicated mode, else `min(slot_id)`).
    pub authority_slot: u8,
    /// Lowest `sector_id` represented among this bubble's members.
    pub primary_sector_id: u32,
    /// Number of valid member slots stored in `members[..member_count]`.
    pub member_count: u8,
    /// Sorted ascending player slot IDs (`1..=16`) belonging to this bubble.
    pub members: [u8; MAX_PLAYERS],
    /// `true` when 2 or more players share this bubble in deterministic shared lockstep.
    pub shared_lockstep: bool,
}

impl Bubble {
    /// Empty placeholder bubble for fixed-capacity array initialization.
    pub const EMPTY: Self = Self {
        bubble_id: 0,
        authority_slot: 0,
        primary_sector_id: 0,
        member_count: 0,
        members: [0; MAX_PLAYERS],
        shared_lockstep: false,
    };

    /// Borrow the sorted active member slot IDs belonging to this bubble.
    pub fn member_slice(&self) -> &[u8] {
        let len = usize::from(self.member_count).min(MAX_PLAYERS);
        &self.members[..len]
    }

    /// Return `true` if `slot_id` is a member of this bubble.
    pub fn contains_slot(&self, slot_id: u8) -> bool {
        self.member_slice().binary_search(&slot_id).is_ok()
    }

    /// Return `true` if `local_slot` is the elected canonical authority for this bubble.
    pub const fn is_local_authority(&self, local_slot: u8) -> bool {
        self.authority_slot == local_slot
    }
}

/// Output of one deterministic `BubblePlanner::plan` evaluation at `tick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BubblePlan {
    /// Simulation tick for which this plan was computed.
    pub tick: u64,
    /// Number of active disjoint bubbles in `bubbles[..bubble_count]`.
    pub bubble_count: usize,
    /// Active disjoint bubbles sorted by ascending minimum member `slot_id`.
    pub bubbles: [Bubble; MAX_PLAYERS],
    /// Pairwise merge transitions that fired on this tick.
    pub merges_this_tick: u32,
    /// Pairwise split transitions that fired on this tick after dwell expiry.
    pub splits_this_tick: u32,
    /// Canonical 64-bit digest over all bubbles, authorities, sectors, and member lists.
    pub plan_digest: u64,
}

impl BubblePlan {
    /// Empty bubble plan for initialization.
    pub const EMPTY: Self = Self {
        tick: 0,
        bubble_count: 0,
        bubbles: [Bubble::EMPTY; MAX_PLAYERS],
        merges_this_tick: 0,
        splits_this_tick: 0,
        plan_digest: 0,
    };

    /// Borrow all active bubbles in canonical order.
    pub fn as_slice(&self) -> &[Bubble] {
        let len = self.bubble_count.min(MAX_PLAYERS);
        &self.bubbles[..len]
    }

    /// Look up the bubble containing `slot_id`, if present in this plan.
    pub fn bubble_for_slot(&self, slot_id: u8) -> Option<&Bubble> {
        self.as_slice().iter().find(|b| b.contains_slot(slot_id))
    }

    /// Return `true` when `slot_a` and `slot_b` currently share the same high-attention bubble.
    pub fn is_same_bubble(&self, slot_a: u8, slot_b: u8) -> bool {
        match (self.bubble_for_slot(slot_a), self.bubble_for_slot(slot_b)) {
            (Some(a), Some(b)) => a.bubble_id == b.bubble_id,
            _ => false,
        }
    }

    /// Return `true` when `local_slot` should elevate `target_slot` to local high attention.
    pub fn is_high_attention_peer(&self, local_slot: u8, target_slot: u8) -> bool {
        local_slot == SERVER_SLOT || self.is_same_bubble(local_slot, target_slot)
    }
}

/// Squared 3D Euclidean distance between positions `a` and `b` in square meters.
#[inline]
fn dist_sq_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// Sort `players` in-place by ascending `slot_id` using insertion sort (`len <= 16`).
fn sort_players_by_slot(players: &mut [PlayerPresence]) {
    for i in 1..players.len() {
        let key = players[i];
        let mut j = i;
        while j > 0 && players[j - 1].slot_id > key.slot_id {
            players[j] = players[j - 1];
            j -= 1;
        }
        players[j] = key;
    }
}

/// Find the union-find root of `idx` with path halving.
fn uf_find(parent: &mut [usize; MAX_PLAYERS], mut idx: usize) -> usize {
    while parent[idx] != idx {
        let grand = parent[parent[idx]];
        parent[idx] = grand;
        idx = grand;
    }
    idx
}

/// Unite the union-find components of `a` and `b`, always attaching the larger root under the smaller.
fn uf_union(parent: &mut [usize; MAX_PLAYERS], a: usize, b: usize) {
    let ra = uf_find(parent, a);
    let rb = uf_find(parent, b);
    if ra < rb {
        parent[rb] = ra;
    } else if rb < ra {
        parent[ra] = rb;
    }
}

/// Compute a canonical 64-bit lockstep digest over `bubbles`.
fn compute_plan_digest(bubbles: &[Bubble]) -> u64 {
    let mut h = lockstep::mix(0x5341_5454_4255_4231 ^ (bubbles.len() as u64));
    for b in bubbles {
        let header = (u64::from(b.bubble_id) << 48)
            | (u64::from(b.authority_slot) << 40)
            | (u64::from(b.member_count) << 32)
            | u64::from(b.primary_sector_id);
        h = lockstep::mix(h ^ header);
        for &slot in b.member_slice() {
            h = lockstep::mix(h ^ u64::from(slot));
        }
    }
    h
}

/// Stateful zero-alloc planner grouping up to 16 players into disjoint bubbles with anti-flap hysteresis.
#[derive(Clone, Copy, Debug)]
pub struct BubblePlanner {
    /// Active merge/split geometry, dwell, and authority configuration.
    config: BubbleConfig,
    /// Pairwise merged flags indexed by `(slot_a - 1, slot_b - 1)` for `slot_a < slot_b`.
    pair_merged: [[bool; MAX_PLAYERS]; MAX_PLAYERS],
    /// Consecutive ticks each currently merged pair has remained beyond split criteria.
    pair_sep_ticks: [[u32; MAX_PLAYERS]; MAX_PLAYERS],
    /// Presence mask from the previous tick so disconnected slots clear stale hysteresis links.
    prev_present_mask: u32,
    /// Cumulative pairwise merge transitions observed.
    total_merges: u64,
    /// Cumulative pairwise split transitions observed.
    total_splits: u64,
    /// Most recent planned bubble count.
    last_bubble_count: usize,
    /// Most recent tick planned.
    last_tick: u64,
}

impl BubblePlanner {
    /// Const-initialize a new `BubblePlanner` with `config` and clean hysteresis matrices.
    pub const fn new(config: BubbleConfig) -> Self {
        Self {
            config,
            pair_merged: [[false; MAX_PLAYERS]; MAX_PLAYERS],
            pair_sep_ticks: [[0; MAX_PLAYERS]; MAX_PLAYERS],
            prev_present_mask: 0,
            total_merges: 0,
            total_splits: 0,
            last_bubble_count: 0,
            last_tick: 0,
        }
    }

    /// Return the active `BubbleConfig`.
    pub const fn config(&self) -> BubbleConfig {
        self.config
    }

    /// Replace configuration and keep sanitized split radius (`>= merge_radius_m`).
    pub fn set_config(&mut self, mut config: BubbleConfig) {
        if config.merge_radius_m < 0.0 || !config.merge_radius_m.is_finite() {
            config.merge_radius_m = MERGE_RADIUS_M;
        }
        if config.split_radius_m < config.merge_radius_m || !config.split_radius_m.is_finite() {
            config.split_radius_m = config.merge_radius_m;
        }
        self.config = config;
    }

    /// Clear all hysteresis link state and transition counters while preserving `config`.
    pub fn reset(&mut self) {
        self.pair_merged = [[false; MAX_PLAYERS]; MAX_PLAYERS];
        self.pair_sep_ticks = [[0; MAX_PLAYERS]; MAX_PLAYERS];
        self.prev_present_mask = 0;
        self.total_merges = 0;
        self.total_splits = 0;
        self.last_bubble_count = 0;
        self.last_tick = 0;
    }

    /// Cumulative merge transitions counted across all calls to `plan`.
    pub const fn total_merges(&self) -> u64 {
        self.total_merges
    }

    /// Cumulative split transitions counted across all calls to `plan`.
    pub const fn total_splits(&self) -> u64 {
        self.total_splits
    }

    /// Most recent active bubble count produced by `plan`.
    pub const fn last_bubble_count(&self) -> usize {
        self.last_bubble_count
    }

    /// Evaluate `(merge_trigger, split_trigger)` for two active players under `self.config`.
    fn pair_triggers(&self, a: PlayerPresence, b: PlayerPresence) -> (bool, bool) {
        // Never split while either player's sector is unresolved (`0` during boot or gate/highway transit).
        if a.sector_id == 0 || b.sector_id == 0 {
            return (true, false);
        }
        let same_sec = a.sector_id == b.sector_id;
        let same_zone = same_sec && a.zone_id == b.zone_id && a.zone_id != 0;
        let merge_r_sq = self.config.merge_radius_m * self.config.merge_radius_m;
        let split_r_sq = self.config.split_radius_m * self.config.split_radius_m;
        let d_sq = dist_sq_m(a.pos, b.pos);

        if self.config.merge_same_sector {
            if self.config.cross_sector_radius_merge {
                let merge = same_sec || d_sq <= merge_r_sq;
                let split = !same_sec && d_sq >= split_r_sq;
                (merge, split)
            } else {
                (same_sec, !same_sec)
            }
        } else if self.config.cross_sector_radius_merge {
            let merge = same_zone || d_sq <= merge_r_sq;
            let split = !same_zone && d_sq >= split_r_sq;
            (merge, split)
        } else {
            let merge = same_sec && (same_zone || d_sq <= merge_r_sq);
            let split = !same_sec || (!same_zone && d_sq >= split_r_sq);
            (merge, split)
        }
    }

    /// Plan disjoint high-attention bubbles for `players` at `tick`, applying hysteresis and authority election.
    pub fn plan(&mut self, tick: u64, players: &[PlayerPresence]) -> BubblePlan {
        // 1. Filter valid slots (1..=MAX_PLAYERS), sort ascending by slot_id, and deduplicate.
        let mut raw = [PlayerPresence::EMPTY; MAX_PLAYERS];
        let mut raw_len = 0usize;
        for &p in players {
            if p.slot_id == SERVER_SLOT || usize::from(p.slot_id) > MAX_PLAYERS {
                continue;
            }
            if raw_len < MAX_PLAYERS {
                raw[raw_len] = p;
                raw_len += 1;
            }
        }
        sort_players_by_slot(&mut raw[..raw_len]);

        let mut active = [PlayerPresence::EMPTY; MAX_PLAYERS];
        let mut active_len = 0usize;
        let mut present_mask = 0u32;
        for &p in &raw[..raw_len] {
            if active_len > 0 && active[active_len - 1].slot_id == p.slot_id {
                active[active_len - 1] = p;
                continue;
            }
            active[active_len] = p;
            active_len += 1;
            present_mask |= 1u32 << (p.slot_id - 1);
        }

        // Clear hysteresis state for any slot that left the session since the previous tick.
        let departed = self.prev_present_mask & !present_mask;
        if departed != 0 {
            for i in 0..MAX_PLAYERS {
                if (departed & (1u32 << i)) != 0 {
                    for j in 0..MAX_PLAYERS {
                        self.pair_merged[i][j] = false;
                        self.pair_merged[j][i] = false;
                        self.pair_sep_ticks[i][j] = 0;
                        self.pair_sep_ticks[j][i] = 0;
                    }
                }
            }
        }
        self.prev_present_mask = present_mask;

        // 2. Update pairwise hysteresis matrix and build union-find components.
        let mut parent = [0usize; MAX_PLAYERS];
        for (i, slot) in parent.iter_mut().enumerate().take(active_len) {
            *slot = i;
        }

        let mut merges_this_tick = 0u32;
        let mut splits_this_tick = 0u32;

        for i in 0..active_len {
            for j in (i + 1)..active_len {
                let a = active[i];
                let b = active[j];
                let ia = usize::from(a.slot_id - 1);
                let ib = usize::from(b.slot_id - 1);
                let was_merged = self.pair_merged[ia][ib];
                let (merge_now, split_now) = self.pair_triggers(a, b);

                if merge_now {
                    if !was_merged {
                        merges_this_tick += 1;
                    }
                    self.pair_merged[ia][ib] = true;
                    self.pair_sep_ticks[ia][ib] = 0;
                } else if was_merged {
                    if split_now {
                        let sep = self.pair_sep_ticks[ia][ib].saturating_add(1);
                        if sep >= self.config.split_hold_ticks {
                            self.pair_merged[ia][ib] = false;
                            self.pair_sep_ticks[ia][ib] = 0;
                            splits_this_tick += 1;
                        } else {
                            self.pair_sep_ticks[ia][ib] = sep;
                        }
                    } else {
                        // Inside hysteresis deadband: remain merged and reset separation dwell.
                        self.pair_sep_ticks[ia][ib] = 0;
                    }
                } else {
                    self.pair_sep_ticks[ia][ib] = 0;
                }

                if self.pair_merged[ia][ib] {
                    uf_union(&mut parent, i, j);
                }
            }
        }

        // 3. Collect disjoint components in canonical ascending min(slot_id) order.
        let mut root_to_bubble = [usize::MAX; MAX_PLAYERS];
        let mut bubbles = [Bubble::EMPTY; MAX_PLAYERS];
        let mut bubble_count = 0usize;

        for (i, &act) in active.iter().enumerate().take(active_len) {
            let root = uf_find(&mut parent, i);
            let b_idx = if root_to_bubble[root] == usize::MAX {
                let idx = bubble_count;
                root_to_bubble[root] = idx;
                bubble_count += 1;
                bubbles[idx].bubble_id = (idx + 1) as u8;
                bubbles[idx].primary_sector_id = act.sector_id;
                idx
            } else {
                root_to_bubble[root]
            };

            let b = &mut bubbles[b_idx];
            let m = usize::from(b.member_count);
            b.members[m] = act.slot_id;
            b.member_count += 1;
            if act.sector_id < b.primary_sector_id {
                b.primary_sector_id = act.sector_id;
            }
        }

        // 4. Elect deterministic authority and mark shared-lockstep groups.
        for b in &mut bubbles[..bubble_count] {
            b.shared_lockstep = b.member_count > 1;
            b.authority_slot = match self.config.authority_mode {
                AuthorityMode::DedicatedServer => SERVER_SLOT,
                AuthorityMode::PeerHost => b.members[0],
            };
        }

        let plan_digest = compute_plan_digest(&bubbles[..bubble_count]);
        self.total_merges = self.total_merges.saturating_add(u64::from(merges_this_tick));
        self.total_splits = self.total_splits.saturating_add(u64::from(splits_this_tick));
        self.last_bubble_count = bubble_count;
        self.last_tick = tick;

        BubblePlan { tick, bubble_count, bubbles, merges_this_tick, splits_this_tick, plan_digest }
    }
}

impl Default for BubblePlanner {
    /// Default `BubblePlanner` using peer-host sector configuration.
    fn default() -> Self {
        Self::new(BubbleConfig::default_peer())
    }
}
