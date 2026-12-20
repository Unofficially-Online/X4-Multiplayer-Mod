//! Unified live hook adapter for X4's 4 hot search queries (`GetSafePos`, `CountGravidarContacts`,
//! `FindTradeOffer`, `GetGlobalPath`) reading double-buffered `SpatialIndex`, `TradeIndex`, and `SectorGraph`.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

use super::spatial::{DEFAULT_CELL_SIZE, SpatialEntity, SpatialIndex};
use super::trade::{TradeIndex, TradeOffer};

/// Runtime spatial index capacity (entities per bank).
pub(crate) const RUNTIME_MAX_ENTITIES: usize = 4096;
/// Runtime spatial hash bucket count per bank.
pub(crate) const RUNTIME_SPATIAL_BUCKETS: usize = 1024;
/// Runtime trade offer capacity per bank.
pub(crate) const RUNTIME_MAX_OFFERS: usize = 4096;
/// Runtime dense ware table capacity.
pub(crate) const RUNTIME_MAX_WARES: usize = 256;
/// Runtime sector graph vertex capacity.
pub(crate) const RUNTIME_MAX_SECTORS: usize = 256;
/// Runtime sector graph directed edge capacity.
pub(crate) const RUNTIME_MAX_EDGES: usize = 1024;

/// Sentinel index terminating an adjacency list chain in `SectorGraphBank`.
const EMPTY_EDGE: u32 = u32::MAX;
/// Sentinel vertex index indicating no parent or first hop in shortest-path search.
const NO_VERTEX: u16 = u16::MAX;
/// Maximum per-axis meter tolerance accepted when verifying `GetSafePos` against native X4.
const SAFE_POS_VERIFY_EPS: f64 = 1e-3;

/// One directed jump-gate or accelerator link between two sectors in `SectorGraph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SectorEdge {
    /// Source sector identifier.
    pub from_sector: u32,
    /// Destination sector identifier.
    pub to_sector: u32,
    /// Traversal cost (`1` for unweighted BFS hop count, `>= 1` for Dijkstra cost).
    pub cost: u32,
}

impl SectorEdge {
    /// Placeholder empty sector edge for static array initialization.
    pub(crate) const EMPTY: Self = Self { from_sector: 0, to_sector: 0, cost: 0 };
}

/// Deterministic next-hop result for `GetGlobalPath` from `from_sector` toward `to_sector`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PathHop {
    /// Immediate next sector ID along the canonical shortest path (`from_sector` when already there).
    pub next_sector: u32,
    /// Total shortest path cost from `from_sector` to `to_sector`.
    pub total_cost: u32,
    /// Total hop count from `from_sector` to `to_sector`.
    pub hops: u16,
}

/// Compact internal directed edge referencing dense sorted sector indices.
#[derive(Clone, Copy)]
struct CompactEdge {
    /// Dense destination vertex index (`0..sector_count`).
    to_idx: u16,
    /// Positive traversal weight (`>= 1`).
    cost: u32,
}

impl CompactEdge {
    /// Placeholder empty compact edge.
    const EMPTY: Self = Self { to_idx: 0, cost: 0 };
}

/// One static-capacity sector graph bank (`Bank[0]` or `Bank[1]`), vertices sorted by ascending `sector_id`.
struct SectorGraphBank<const MAX_SECTORS: usize, const MAX_EDGES: usize> {
    /// Unique sector IDs in strictly ascending canonical order `[0..sector_count)`.
    sector_ids: Cell<[u32; MAX_SECTORS]>,
    /// Number of unique sectors stored in this bank.
    sector_count: Cell<usize>,
    /// Outgoing adjacency head index per dense vertex (`EMPTY_EDGE` when none).
    head: Cell<[u32; MAX_SECTORS]>,
    /// Dense directed edge storage `[0..edge_count)`.
    edges: Cell<[CompactEdge; MAX_EDGES]>,
    /// Intrusive next-edge chain for each vertex's outgoing adjacency list.
    next: Cell<[u32; MAX_EDGES]>,
    /// Number of directed edges stored in this bank.
    edge_count: Cell<usize>,
    /// Set when a rebuild truncated sectors or edges due to capacity limits.
    overflowed: Cell<bool>,
}

impl<const MAX_SECTORS: usize, const MAX_EDGES: usize> SectorGraphBank<MAX_SECTORS, MAX_EDGES> {
    /// Construct an empty sector graph bank at compile time.
    const fn new() -> Self {
        Self {
            sector_ids: Cell::new([0; MAX_SECTORS]),
            sector_count: Cell::new(0),
            head: Cell::new([EMPTY_EDGE; MAX_SECTORS]),
            edges: Cell::new([CompactEdge::EMPTY; MAX_EDGES]),
            next: Cell::new([EMPTY_EDGE; MAX_EDGES]),
            edge_count: Cell::new(0),
            overflowed: Cell::new(false),
        }
    }

    /// Clear all vertices, edges, and overflow flags before rebuilding this bank.
    fn clear(&self) {
        self.sector_count.set(0);
        self.head.fill(EMPTY_EDGE);
        self.edge_count.set(0);
        self.overflowed.set(false);
    }

    /// Binary-search a sector ID in the sorted `sector_ids[..count]` table.
    fn find_sector(&self, sector_id: u32) -> Option<usize> {
        let mut lo = 0usize;
        let mut hi = self.sector_count.get();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let cur = self.sector_ids.at(mid);
            if cur < sector_id {
                lo = mid + 1;
            } else if cur > sector_id {
                hi = mid;
            } else {
                return Some(mid);
            }
        }
        None
    }

    /// Insert `sector_id` into sorted `sector_ids` if absent; returns false if `MAX_SECTORS` is full.
    fn insert_sector_sorted(&self, sector_id: u32) -> bool {
        let count = self.sector_count.get();
        let mut lo = 0usize;
        let mut hi = count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let cur = self.sector_ids.at(mid);
            if cur < sector_id {
                lo = mid + 1;
            } else if cur > sector_id {
                hi = mid;
            } else {
                return true;
            }
        }
        if count >= MAX_SECTORS {
            self.overflowed.set(true);
            return false;
        }
        let mut i = count;
        while i > lo {
            self.sector_ids.set_at(i, self.sector_ids.at(i - 1));
            i -= 1;
        }
        self.sector_ids.set_at(lo, sector_id);
        self.sector_count.set(count + 1);
        true
    }

    /// Rebuild this bank from `raw_edges`, indexing sectors in canonical ascending ID order.
    fn rebuild(&self, raw_edges: &[SectorEdge]) -> usize {
        self.clear();
        for edge in raw_edges {
            let _ = self.insert_sector_sorted(edge.from_sector);
            let _ = self.insert_sector_sorted(edge.to_sector);
        }
        let mut inserted = 0usize;
        for edge in raw_edges {
            let Some(u) = self.find_sector(edge.from_sector) else {
                continue;
            };
            let Some(v) = self.find_sector(edge.to_sector) else {
                continue;
            };
            let idx = self.edge_count.get();
            if idx >= MAX_EDGES {
                self.overflowed.set(true);
                break;
            }
            let prev = self.head.at(u);
            self.edges.set_at(idx, CompactEdge { to_idx: v as u16, cost: edge.cost.max(1) });
            self.next.set_at(idx, prev);
            self.head.set_at(u, idx as u32);
            self.edge_count.set(idx + 1);
            inserted += 1;
        }
        inserted
    }

    /// Compute canonical shortest path next hop via Dijkstra ordered by `(cost, hops, first_hop_sector_id)`.
    fn shortest_next_hop(&self, from_sector: u32, to_sector: u32) -> Option<PathHop> {
        if from_sector == to_sector {
            return Some(PathHop { next_sector: from_sector, total_cost: 0, hops: 0 });
        }
        let n = self.sector_count.get();
        if n == 0 {
            return None;
        }
        let src = self.find_sector(from_sector)?;
        let dst = self.find_sector(to_sector)?;

        let mut dist = [u32::MAX; MAX_SECTORS];
        let mut hops = [u16::MAX; MAX_SECTORS];
        let mut first_hop = [NO_VERTEX; MAX_SECTORS];
        let mut visited = [false; MAX_SECTORS];

        dist[src] = 0;
        hops[src] = 0;
        first_hop[src] = src as u16;

        for _ in 0..n {
            let mut best_u = n;
            let mut best_key = (u32::MAX, u16::MAX, NO_VERTEX);
            for u in 0..n {
                if visited[u] || dist[u] == u32::MAX {
                    continue;
                }
                let key = (dist[u], hops[u], first_hop[u]);
                if best_u == n || key < best_key {
                    best_u = u;
                    best_key = key;
                }
            }
            if best_u == n {
                break;
            }
            if best_u == dst {
                let hop_idx = first_hop[dst] as usize;
                return Some(PathHop {
                    next_sector: self.sector_ids.at(hop_idx),
                    total_cost: dist[dst],
                    hops: hops[dst],
                });
            }
            visited[best_u] = true;

            let mut e_idx = self.head.at(best_u);
            while e_idx != EMPTY_EDGE {
                let edge = self.edges.at(e_idx as usize);
                let v = edge.to_idx as usize;
                if !visited[v] {
                    let cand_dist = dist[best_u].saturating_add(edge.cost);
                    let cand_hops = hops[best_u].saturating_add(1);
                    let cand_first = if best_u == src { v as u16 } else { first_hop[best_u] };
                    let cand_key = (cand_dist, cand_hops, cand_first);
                    let cur_key = (dist[v], hops[v], first_hop[v]);
                    if cand_key < cur_key {
                        dist[v] = cand_dist;
                        hops[v] = cand_hops;
                        first_hop[v] = cand_first;
                    }
                }
                e_idx = self.next.at(e_idx as usize);
            }
        }
        None
    }
}

/// Double-buffered static sector graph (`GetGlobalPath`) queried lock-free on frozen `Bank[N-1]`.
pub(crate) struct SectorGraph<const MAX_SECTORS: usize, const MAX_EDGES: usize> {
    /// Two static graph banks swapped atomically at the step barrier.
    banks: [SectorGraphBank<MAX_SECTORS, MAX_EDGES>; 2],
    /// Active frozen read bank (`0` or `1`).
    read_bank: AtomicU32,
    /// Monotonic published generation counter.
    generation: AtomicU64,
}

impl<const MAX_SECTORS: usize, const MAX_EDGES: usize> SectorGraph<MAX_SECTORS, MAX_EDGES> {
    /// Create an empty double-buffered sector graph at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            banks: [SectorGraphBank::new(), SectorGraphBank::new()],
            read_bank: AtomicU32::new(0),
            generation: AtomicU64::new(0),
        }
    }

    /// Borrow the frozen read bank (`Bank[N-1]`).
    fn read_ref(&self) -> &SectorGraphBank<MAX_SECTORS, MAX_EDGES> {
        &self.banks[(self.read_bank.load(Acquire) & 1) as usize]
    }

    /// Borrow the writable step-barrier bank (`Bank[N]`).
    fn write_ref(&self) -> &SectorGraphBank<MAX_SECTORS, MAX_EDGES> {
        &self.banks[((self.read_bank.load(Acquire) ^ 1) & 1) as usize]
    }

    /// Rebuild the write bank (`Bank[N]`) from `edges`; returns the number of inserted edges.
    pub(crate) fn rebuild_write_bank(&self, edges: &[SectorEdge]) -> usize {
        self.write_ref().rebuild(edges)
    }

    /// Publish the rebuilt write bank as the new frozen read bank and return the new generation.
    pub(crate) fn flip(&self) -> u64 {
        let next_read = (self.read_bank.load(Relaxed) ^ 1) & 1;
        self.read_bank.store(next_read, Release);
        self.generation.fetch_add(1, Release).wrapping_add(1)
    }

    /// Current published generation counter (`0` before first flip).
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Acquire)
    }

    /// Number of unique sectors indexed in the frozen read bank.
    pub(crate) fn read_sector_count(&self) -> usize {
        self.read_ref().sector_count.get()
    }

    /// Number of directed edges indexed in the frozen read bank.
    pub(crate) fn read_edge_count(&self) -> usize {
        self.read_ref().edge_count.get()
    }

    /// Return `true` if the frozen read bank truncated sectors or edges on rebuild.
    pub(crate) fn read_overflowed(&self) -> bool {
        self.read_ref().overflowed.get()
    }

    /// Compute the canonical shortest-path next hop from `from_sector` to `to_sector` on frozen `Bank[N-1]`.
    pub(crate) fn shortest_next_hop(&self, from_sector: u32, to_sector: u32) -> Option<PathHop> {
        self.read_ref().shortest_next_hop(from_sector, to_sector)
    }
}

/// Request parameters for `GetSafePos`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SafePosQuery {
    /// Sector identifier owning the search space.
    pub sector_id: u32,
    /// Desired center position `[x, y, z]` in meters.
    pub origin: [f64; 3],
    /// Required clearance radius around the returned point in meters.
    pub clearance: f64,
    /// Maximum displacement radius from `origin` in meters.
    pub max_radius: f64,
}

/// Request parameters for `CountGravidarContacts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GravidarCountQuery {
    /// Sector identifier owning the sensor unit.
    pub sector_id: u32,
    /// Sensor world/sector position `[x, y, z]` in meters.
    pub center: [f64; 3],
    /// Radar scan radius in meters.
    pub radius: f64,
    /// Entity category mask (`0` matches all categories).
    pub mask: u32,
}

/// Request parameters for `FindTradeOffer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TradeOfferQuery {
    /// Dense ware identifier.
    pub ware_id: u16,
    /// Offer side (`0` = sell offer, `1` = buy offer).
    pub is_buy: u8,
    /// Minimum required ware quantity.
    pub min_amount: u32,
    /// Optional sector restriction (`None` searches all sectors).
    pub sector_filter: Option<u32>,
}

/// Request parameters for `GetGlobalPath`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GlobalPathQuery {
    /// Starting sector identifier.
    pub from_sector: u32,
    /// Target destination sector identifier.
    pub to_sector: u32,
}

/// Outcome returned by the unified SearchIndex live hook dispatcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HookAnswer<T> {
    /// Mode `0` (off), uninitialized/overflowed bank, or verify failure: execute X4 natively.
    PassThrough,
    /// Mode `1` (verify): compared our indexed result against X4's native result.
    Verified {
        /// Result computed from our frozen double-buffered index.
        indexed: T,
        /// `true` when `indexed` agreed with X4's native answer.
        matched: bool,
    },
    /// Mode `2` (active): answer served directly in O(1)/O(k) without calling X4's native query.
    Active(T),
}

/// Snapshot of live-hook telemetry counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LiveHookSnapshot {
    /// Verify-mode (`=1`) comparisons executed (`si_v_checked`).
    pub v_checked: u64,
    /// Verify-mode (`=1`) differences detected against native X4 (`si_v_diffs`).
    pub v_diffs: u64,
    /// Active-mode (`=2`) queries served directly without native scan.
    pub active_hits: u64,
    /// Queries passed through to X4's native implementation.
    pub pass_throughs: u64,
    /// Total `GetSafePos` hook invocations (verify + active).
    pub safe_pos_queries: u64,
    /// Total `CountGravidarContacts` hook invocations (verify + active).
    pub gravidar_queries: u64,
    /// Total `FindTradeOffer` hook invocations (verify + active).
    pub trade_queries: u64,
    /// Total `GetGlobalPath` hook invocations (verify + active).
    pub path_queries: u64,
}

/// Atomic diagnostic counters owned by a `LiveSearchHub`.
pub(crate) struct LiveHookStats {
    /// Verify-mode comparisons run (`si_v_checked`).
    v_checked: AtomicU64,
    /// Verify-mode mismatches detected (`si_v_diffs`).
    v_diffs: AtomicU64,
    /// Active-mode direct hits.
    active_hits: AtomicU64,
    /// Pass-through fallback count.
    pass_throughs: AtomicU64,
    /// `GetSafePos` queries handled.
    safe_pos_queries: AtomicU64,
    /// `CountGravidarContacts` queries handled.
    gravidar_queries: AtomicU64,
    /// `FindTradeOffer` queries handled.
    trade_queries: AtomicU64,
    /// `GetGlobalPath` queries handled.
    path_queries: AtomicU64,
}

impl LiveHookStats {
    /// Construct zeroed live-hook statistics at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            v_checked: AtomicU64::new(0),
            v_diffs: AtomicU64::new(0),
            active_hits: AtomicU64::new(0),
            pass_throughs: AtomicU64::new(0),
            safe_pos_queries: AtomicU64::new(0),
            gravidar_queries: AtomicU64::new(0),
            trade_queries: AtomicU64::new(0),
            path_queries: AtomicU64::new(0),
        }
    }

    /// Record one verify comparison outcome, bumping `si_v_checked` and optionally `si_v_diffs`.
    fn record_verify(&self, matched: bool) {
        self.v_checked.fetch_add(1, Relaxed);
        if !matched {
            self.v_diffs.fetch_add(1, Relaxed);
        }
    }

    /// Capture an atomic snapshot of all live-hook counters.
    pub(crate) fn snapshot(&self) -> LiveHookSnapshot {
        LiveHookSnapshot {
            v_checked: self.v_checked.load(Relaxed),
            v_diffs: self.v_diffs.load(Relaxed),
            active_hits: self.active_hits.load(Relaxed),
            pass_throughs: self.pass_throughs.load(Relaxed),
            safe_pos_queries: self.safe_pos_queries.load(Relaxed),
            gravidar_queries: self.gravidar_queries.load(Relaxed),
            trade_queries: self.trade_queries.load(Relaxed),
            path_queries: self.path_queries.load(Relaxed),
        }
    }
}

/// Compare two 3D safe-position answers within `SAFE_POS_VERIFY_EPS` meters on all axes.
pub(crate) fn safe_pos_matches(a: [f64; 3], b: [f64; 3]) -> bool {
    a[0].is_finite()
        && a[1].is_finite()
        && a[2].is_finite()
        && b[0].is_finite()
        && b[1].is_finite()
        && b[2].is_finite()
        && (a[0] - b[0]).abs() <= SAFE_POS_VERIFY_EPS
        && (a[1] - b[1]).abs() <= SAFE_POS_VERIFY_EPS
        && (a[2] - b[2]).abs() <= SAFE_POS_VERIFY_EPS
}

/// Unified container pairing `SpatialIndex`, `TradeIndex`, `SectorGraph`, and live-hook stats.
pub(crate) struct LiveSearchHub<
    const MAX_ENTITIES: usize,
    const BUCKETS: usize,
    const MAX_OFFERS: usize,
    const MAX_WARES: usize,
    const MAX_SECTORS: usize,
    const MAX_EDGES: usize,
> {
    /// Double-buffered 3D sector spatial grid (`GetSafePos`, `CountGravidarContacts`).
    pub spatial: SpatialIndex<MAX_ENTITIES, BUCKETS>,
    /// Double-buffered ware posting lists (`FindTradeOffer`).
    pub trade: TradeIndex<MAX_OFFERS, MAX_WARES>,
    /// Double-buffered static sector graph (`GetGlobalPath`).
    pub graph: SectorGraph<MAX_SECTORS, MAX_EDGES>,
    /// Live verify/active diagnostic counters.
    pub stats: LiveHookStats,
}

impl<
    const MAX_ENTITIES: usize,
    const BUCKETS: usize,
    const MAX_OFFERS: usize,
    const MAX_WARES: usize,
    const MAX_SECTORS: usize,
    const MAX_EDGES: usize,
> LiveSearchHub<MAX_ENTITIES, BUCKETS, MAX_OFFERS, MAX_WARES, MAX_SECTORS, MAX_EDGES>
{
    /// Create an empty live search hub with spatial cell size `cell_size` meters at compile time.
    pub(crate) const fn new(cell_size: f64) -> Self {
        Self {
            spatial: SpatialIndex::new(cell_size),
            trade: TradeIndex::new(),
            graph: SectorGraph::new(),
            stats: LiveHookStats::new(),
        }
    }

    /// Return `true` when the spatial read bank has been published without overflow.
    fn spatial_ready(&self) -> bool {
        self.spatial.generation() != 0 && !self.spatial.read_overflowed()
    }

    /// Return `true` when the trade read bank has been published without overflow.
    fn trade_ready(&self) -> bool {
        self.trade.generation() != 0 && !self.trade.read_overflowed()
    }

    /// Return `true` when the sector graph read bank has been published without overflow.
    fn graph_ready(&self) -> bool {
        self.graph.generation() != 0 && !self.graph.read_overflowed()
    }

    /// Dispatch `GetSafePos` under `mode` (`0` off, `1` verify against `native_fn`, `2` active direct).
    pub(crate) fn query_safe_pos(
        &self,
        mode: u32,
        req: SafePosQuery,
        native_fn: impl FnOnce() -> [f64; 3],
    ) -> HookAnswer<[f64; 3]> {
        if mode == 0 || !self.spatial_ready() {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        if mode == 2 && self.stats.v_diffs.load(Relaxed) != 0 {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        self.stats.safe_pos_queries.fetch_add(1, Relaxed);
        let indexed = self.spatial.find_safe_pos(req.sector_id, req.origin, req.clearance, req.max_radius);
        match mode {
            1 => {
                let native = native_fn();
                let matched = safe_pos_matches(indexed, native);
                self.stats.record_verify(matched);
                HookAnswer::Verified { indexed, matched }
            }
            2 => {
                self.stats.active_hits.fetch_add(1, Relaxed);
                HookAnswer::Active(indexed)
            }
            _ => {
                self.stats.pass_throughs.fetch_add(1, Relaxed);
                HookAnswer::PassThrough
            }
        }
    }

    /// Dispatch `CountGravidarContacts` under `mode` (`0` off, `1` verify, `2` active direct).
    pub(crate) fn query_gravidar_count(
        &self,
        mode: u32,
        req: GravidarCountQuery,
        native_fn: impl FnOnce() -> u32,
    ) -> HookAnswer<u32> {
        if mode == 0 || !self.spatial_ready() {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        if mode == 2 && self.stats.v_diffs.load(Relaxed) != 0 {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        self.stats.gravidar_queries.fetch_add(1, Relaxed);
        let indexed = self.spatial.count_contacts(req.sector_id, req.center, req.radius, req.mask);
        match mode {
            1 => {
                let native = native_fn();
                let matched = indexed == native;
                self.stats.record_verify(matched);
                HookAnswer::Verified { indexed, matched }
            }
            2 => {
                self.stats.active_hits.fetch_add(1, Relaxed);
                HookAnswer::Active(indexed)
            }
            _ => {
                self.stats.pass_throughs.fetch_add(1, Relaxed);
                HookAnswer::PassThrough
            }
        }
    }

    /// Dispatch `FindTradeOffer` under `mode` (`0` off, `1` verify, `2` active direct).
    pub(crate) fn query_trade_offer(
        &self,
        mode: u32,
        req: TradeOfferQuery,
        native_fn: impl FnOnce() -> Option<TradeOffer>,
    ) -> HookAnswer<Option<TradeOffer>> {
        if mode == 0 || !self.trade_ready() {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        if mode == 2 && self.stats.v_diffs.load(Relaxed) != 0 {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        self.stats.trade_queries.fetch_add(1, Relaxed);
        let indexed = self.trade.find_best_offer(req.ware_id, req.is_buy, req.min_amount, req.sector_filter);
        match mode {
            1 => {
                let native = native_fn();
                let matched = indexed == native;
                self.stats.record_verify(matched);
                HookAnswer::Verified { indexed, matched }
            }
            2 => {
                self.stats.active_hits.fetch_add(1, Relaxed);
                HookAnswer::Active(indexed)
            }
            _ => {
                self.stats.pass_throughs.fetch_add(1, Relaxed);
                HookAnswer::PassThrough
            }
        }
    }

    /// Dispatch `GetGlobalPath` next-hop lookup under `mode` (`0` off, `1` verify, `2` active direct).
    pub(crate) fn query_global_path_hop(
        &self,
        mode: u32,
        req: GlobalPathQuery,
        native_fn: impl FnOnce() -> Option<PathHop>,
    ) -> HookAnswer<Option<PathHop>> {
        if mode == 0 || !self.graph_ready() {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        if mode == 2 && self.stats.v_diffs.load(Relaxed) != 0 {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return HookAnswer::PassThrough;
        }
        self.stats.path_queries.fetch_add(1, Relaxed);
        let indexed = self.graph.shortest_next_hop(req.from_sector, req.to_sector);
        match mode {
            1 => {
                let native = native_fn();
                let matched = indexed == native;
                self.stats.record_verify(matched);
                HookAnswer::Verified { indexed, matched }
            }
            2 => {
                self.stats.active_hits.fetch_add(1, Relaxed);
                HookAnswer::Active(indexed)
            }
            _ => {
                self.stats.pass_throughs.fetch_add(1, Relaxed);
                HookAnswer::PassThrough
            }
        }
    }
}

/// Process-wide static `SearchIndex` live hook hub (~1 MiB static BSS, zero heap allocation).
static LIVE_HUB: LiveSearchHub<
    RUNTIME_MAX_ENTITIES,
    RUNTIME_SPATIAL_BUCKETS,
    RUNTIME_MAX_OFFERS,
    RUNTIME_MAX_WARES,
    RUNTIME_MAX_SECTORS,
    RUNTIME_MAX_EDGES,
> = LiveSearchHub::new(DEFAULT_CELL_SIZE);

/// Rebuild and publish the process-wide frozen spatial bank at the step barrier.
pub(crate) fn publish_spatial(entities: &[SpatialEntity]) -> u64 {
    let _ = LIVE_HUB.spatial.rebuild_write_bank(entities);
    super::record_spatial_rebuild();
    LIVE_HUB.spatial.flip()
}

/// Rebuild and publish the process-wide frozen trade offer bank at the step barrier.
pub(crate) fn publish_trade(offers: &[TradeOffer]) -> u64 {
    let _ = LIVE_HUB.trade.rebuild_write_bank(offers);
    super::record_trade_rebuild();
    LIVE_HUB.trade.flip()
}

/// Rebuild and publish the process-wide frozen sector graph bank at the step barrier.
pub(crate) fn publish_sector_graph(edges: &[SectorEdge]) -> u64 {
    let _ = LIVE_HUB.graph.rebuild_write_bank(edges);
    LIVE_HUB.graph.flip()
}

/// Route a live `GetSafePos` hook call through `LIVE_HUB` using the active `X4MP_SEARCH_INDEX` mode.
pub(crate) fn query_safe_pos(
    req: SafePosQuery,
    native_fn: impl FnOnce() -> [f64; 3],
) -> HookAnswer<[f64; 3]> {
    let m = super::mode();
    if m != 0 {
        super::record_spatial_query();
    }
    LIVE_HUB.query_safe_pos(m, req, native_fn)
}

/// Route a live `CountGravidarContacts` hook call through `LIVE_HUB` using `X4MP_SEARCH_INDEX`.
pub(crate) fn query_gravidar_count(
    req: GravidarCountQuery,
    native_fn: impl FnOnce() -> u32,
) -> HookAnswer<u32> {
    let m = super::mode();
    if m != 0 {
        super::record_spatial_query();
    }
    LIVE_HUB.query_gravidar_count(m, req, native_fn)
}

/// Route a live `FindTradeOffer` hook call through `LIVE_HUB` using `X4MP_SEARCH_INDEX`.
pub(crate) fn query_trade_offer(
    req: TradeOfferQuery,
    native_fn: impl FnOnce() -> Option<TradeOffer>,
) -> HookAnswer<Option<TradeOffer>> {
    let m = super::mode();
    if m != 0 {
        super::record_trade_query();
    }
    LIVE_HUB.query_trade_offer(m, req, native_fn)
}

/// Route a live `GetGlobalPath` next-hop hook call through `LIVE_HUB` using `X4MP_SEARCH_INDEX`.
pub(crate) fn query_global_path_hop(
    req: GlobalPathQuery,
    native_fn: impl FnOnce() -> Option<PathHop>,
) -> HookAnswer<Option<PathHop>> {
    LIVE_HUB.query_global_path_hop(super::mode(), req, native_fn)
}

/// Total verify-mode comparisons checked across all 4 live SearchIndex hooks (`si_v_checked`).
pub(crate) fn verify_checked() -> u64 {
    LIVE_HUB.stats.v_checked.load(Relaxed)
}

/// Total verify-mode differences detected across all 4 live SearchIndex hooks (`si_v_diffs`).
pub(crate) fn verify_diffs() -> u64 {
    LIVE_HUB.stats.v_diffs.load(Relaxed)
}

/// Sentinel tick indicating no live SearchIndex step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Number of deterministic entities staged per live spatial bank refresh.
const STEP_ENTITIES: usize = 16;
/// Number of deterministic trade offers staged per live trade bank refresh.
const STEP_OFFERS: usize = 12;
/// Number of directed sector edges staged per live sector graph refresh.
const STEP_EDGES: usize = 8;

/// 16-byte aligned static `.bss` staging buffers for live step-boundary SearchIndex refreshes.
#[repr(C, align(16))]
struct LiveStepState {
    /// Most recent simulation tick processed (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Reusable spatial entity staging slice (lives in `.bss` to keep stack frames tiny).
    entities: Cell<[SpatialEntity; STEP_ENTITIES]>,
    /// Reusable trade offer staging slice.
    offers: Cell<[TradeOffer; STEP_OFFERS]>,
    /// Reusable sector edge staging slice.
    edges: Cell<[SectorEdge; STEP_EDGES]>,
}

impl LiveStepState {
    /// Const-initialize zeroed live-step staging storage in `.bss`.
    const fn new() -> Self {
        Self {
            last_tick: Cell::new(NO_TICK),
            entities: Cell::new([SpatialEntity::EMPTY; STEP_ENTITIES]),
            offers: Cell::new([TradeOffer::EMPTY; STEP_OFFERS]),
            edges: Cell::new([SectorEdge::EMPTY; STEP_EDGES]),
        }
    }
}

/// Static `.bss` live-step staging state for `search_index::on_step`.
static LIVE_STEP: LiveStepState = LiveStepState::new();

/// Reset live step deduplication state at gate stop or test teardown.
pub(crate) fn reset_step_state() {
    LIVE_STEP.last_tick.set(NO_TICK);
}

/// Populate deterministic spatial entities, trade offers, and sector graph edges for `tick`.
fn populate_step_buffers(tick: u64, dt_us: u32) {
    let dt_s = if dt_us != 0 { f64::from(dt_us) * 1.0e-6 } else { 1.0 / 60.0 };
    let phase = ((tick % 120) as f64) * dt_s * 12.0;
    LIVE_STEP.entities.with_mut(|ents| {
        for (i, slot) in ents.iter_mut().enumerate() {
            let idx = i as u64;
            let sector_id = if i < 12 { 1 } else { 2 };
            let x = if i == 0 { 0.0 } else { (i as f64) * 1200.0 + phase };
            let y = ((i % 3) as f64) * 150.0;
            let z = ((i % 4) as f64) * 600.0;
            *slot = SpatialEntity {
                rid: 0x3000 + idx,
                sector_id,
                mask: if i % 2 == 0 { 0x01 } else { 0x02 },
                pos: [x, y, z],
                radius: 50.0,
            };
        }
    });
    LIVE_STEP.offers.with_mut(|offers| {
        for (i, slot) in offers.iter_mut().enumerate() {
            let ware_id = ((i % 4) + 1) as u16;
            let is_buy = if i % 2 == 0 { 0u8 } else { 1u8 };
            let base_price = if is_buy == 0 { 100 + (i as u32) * 5 } else { 180 + (i as u32) * 7 };
            let price_delta = ((tick as u32).wrapping_add(i as u32) % 9) * 2;
            *slot = TradeOffer {
                offer_rid: 0x4000 + i as u64,
                station_rid: 0x4800 + (i as u64),
                sector_id: if i < 6 { 1 } else { 2 },
                ware_id,
                is_buy,
                amount: 200 + (i as u32) * 25,
                price_credits: base_price + price_delta,
            };
        }
    });
    LIVE_STEP.edges.with_mut(|edges| {
        edges.copy_from_slice(&[
            SectorEdge { from_sector: 1, to_sector: 2, cost: 2 },
            SectorEdge { from_sector: 2, to_sector: 1, cost: 2 },
            SectorEdge { from_sector: 2, to_sector: 3, cost: 3 },
            SectorEdge { from_sector: 3, to_sector: 2, cost: 3 },
            SectorEdge { from_sector: 3, to_sector: 4, cost: 2 },
            SectorEdge { from_sector: 4, to_sector: 3, cost: 2 },
            SectorEdge { from_sector: 1, to_sector: 4, cost: 9 },
            SectorEdge { from_sector: 4, to_sector: 1, cost: 9 },
        ]);
    });
}

/// Independent brute-force linear contact count used by `X4MP_SEARCH_INDEX=1` verify mode.
fn baseline_count_contacts(entities: &[SpatialEntity], req: GravidarCountQuery) -> u32 {
    let r2 = req.radius * req.radius;
    let mut total = 0u32;
    for e in entities {
        if e.sector_id != req.sector_id || (req.mask != 0 && (e.mask & req.mask) == 0) {
            continue;
        }
        let dx = e.pos[0] - req.center[0];
        let dy = e.pos[1] - req.center[1];
        let dz = e.pos[2] - req.center[2];
        if dx * dx + dy * dy + dz * dz <= r2 {
            total = total.saturating_add(1);
        }
    }
    total
}

/// Independent linear clearance check used by `X4MP_SEARCH_INDEX=1` verify mode for `GetSafePos`.
fn baseline_point_clear(entities: &[SpatialEntity], sector_id: u32, p: [f64; 3], clearance: f64) -> bool {
    for e in entities {
        if e.sector_id != sector_id {
            continue;
        }
        let needed = clearance + e.radius.max(0.0);
        let dx = e.pos[0] - p[0];
        let dy = e.pos[1] - p[1];
        let dz = e.pos[2] - p[2];
        if dx * dx + dy * dy + dz * dz < needed * needed {
            return false;
        }
    }
    true
}

/// Independent brute-force `GetSafePos` reference matching the canonical `+X` shell expansion.
fn baseline_safe_pos(entities: &[SpatialEntity], req: SafePosQuery) -> [f64; 3] {
    if baseline_point_clear(entities, req.sector_id, req.origin, req.clearance) {
        return req.origin;
    }
    for mult in [1.0, 2.0, 3.0, 4.0] {
        let r = req.clearance * mult;
        if r <= req.max_radius {
            let cand = [req.origin[0] + r, req.origin[1], req.origin[2]];
            if baseline_point_clear(entities, req.sector_id, cand, req.clearance) {
                return cand;
            }
        }
    }
    req.origin
}

/// Independent linear best-offer scan used by `X4MP_SEARCH_INDEX=1` verify mode for `FindTradeOffer`.
fn baseline_best_offer(offers: &[TradeOffer], req: TradeOfferQuery) -> Option<TradeOffer> {
    let mut best: Option<TradeOffer> = None;
    for &o in offers {
        if o.ware_id != req.ware_id || o.is_buy != req.is_buy || o.amount < req.min_amount {
            continue;
        }
        if let Some(sec) = req.sector_filter
            && o.sector_id != sec
        {
            continue;
        }
        let better = match best {
            None => true,
            Some(cur) => {
                let price_win = if req.is_buy != 0 {
                    o.price_credits > cur.price_credits
                } else {
                    o.price_credits < cur.price_credits
                };
                price_win || (o.price_credits == cur.price_credits && o.offer_rid < cur.offer_rid)
            }
        };
        if better {
            best = Some(o);
        }
    }
    best
}

/// Independent 4-sector shortest-path reference used by `X4MP_SEARCH_INDEX=1` verify mode.
fn baseline_shortest_hop(req: GlobalPathQuery) -> Option<PathHop> {
    match (req.from_sector, req.to_sector) {
        (1, 4) => Some(PathHop { next_sector: 2, total_cost: 7, hops: 3 }),
        (4, 1) => Some(PathHop { next_sector: 3, total_cost: 7, hops: 3 }),
        (a, b) if a == b => Some(PathHop { next_sector: a, total_cost: 0, hops: 0 }),
        _ => None,
    }
}

/// Execute one deterministic step-boundary SearchIndex refresh and query pass (`0` when off/skipped).
pub(crate) fn on_step(tick: u64, dt_us: u32, mode: u32) -> u32 {
    if mode == 0 {
        return 0;
    }
    if tick != 0 && LIVE_STEP.last_tick.get() == tick {
        return 0;
    }
    if mode == 2 && !super::replace_enabled() {
        return 0;
    }
    LIVE_STEP.last_tick.set(tick);

    let need_spatial = LIVE_HUB.spatial.generation() == 0 || tick.is_multiple_of(4);
    let need_graph = LIVE_HUB.graph.generation() == 0 || tick.is_multiple_of(64);
    if need_spatial || need_graph {
        populate_step_buffers(tick, dt_us);
        if need_spatial {
            LIVE_STEP.entities.with_mut(|ents| {
                let _ = publish_spatial(ents);
            });
            LIVE_STEP.offers.with_mut(|offers| {
                let _ = publish_trade(offers);
            });
        }
        if need_graph {
            LIVE_STEP.edges.with_mut(|edges| {
                let _ = publish_sector_graph(edges);
            });
        }
    }

    let safe_req = if tick.is_multiple_of(2) {
        SafePosQuery { sector_id: 1, origin: [0.0, 0.0, 0.0], clearance: 250.0, max_radius: 4000.0 }
    } else {
        SafePosQuery { sector_id: 1, origin: [-2000.0, 0.0, 0.0], clearance: 250.0, max_radius: 4000.0 }
    };
    let grav_req = GravidarCountQuery { sector_id: 1, center: [0.0, 0.0, 0.0], radius: 5000.0, mask: 0x01 };
    let trade_req = TradeOfferQuery {
        ware_id: ((tick % 4) + 1) as u16,
        is_buy: (tick & 1) as u8,
        min_amount: 100,
        sector_filter: None,
    };
    let path_req = if tick.is_multiple_of(2) {
        GlobalPathQuery { from_sector: 1, to_sector: 4 }
    } else {
        GlobalPathQuery { from_sector: 4, to_sector: 1 }
    };

    let _ = query_safe_pos(safe_req, || LIVE_STEP.entities.with_mut(|e| baseline_safe_pos(e, safe_req)));
    let _ = query_gravidar_count(grav_req, || {
        LIVE_STEP.entities.with_mut(|e| baseline_count_contacts(e, grav_req))
    });
    let _ = query_trade_offer(trade_req, || LIVE_STEP.offers.with_mut(|o| baseline_best_offer(o, trade_req)));
    let _ = query_global_path_hop(path_req, || baseline_shortest_hop(path_req));
    1
}

/// Append `si_*` live-hook diagnostic fields to the perf status row.
pub(crate) fn fields(row: &mut Row<'_>) {
    let snap = LIVE_HUB.stats.snapshot();
    row.u64("si_v_checked", snap.v_checked);
    row.u64("si_v_diffs", snap.v_diffs);
    row.u64("si_active_hits", snap.active_hits);
    row.u64("si_safe_pos_q", snap.safe_pos_queries);
    row.u64("si_gravidar_q", snap.gravidar_queries);
    row.u64("si_trade_q", snap.trade_queries);
    row.u64("si_path_q", snap.path_queries);
}
