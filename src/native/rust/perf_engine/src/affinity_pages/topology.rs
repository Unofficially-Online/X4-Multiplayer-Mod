//! Pure safe CPU topology and CCD / P-core thread-isolation planner (Section 6 #3).
//! Handles dual-CCD AMD, Intel hybrid P+E, and homogeneous single-CCD topologies while staying strictly inside
//! the caller's process affinity mask (fail-closed).

/// Maximum logical processors representable in a single 64-bit Windows affinity mask.
pub const MAX_LOGICAL_CPUS: usize = 64;

/// Hardware placement attributes for one logical processor within a 64-bit affinity group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoreInfo {
    /// Logical processor index within the 64-bit affinity mask (`0..64`).
    pub logical_id: u8,
    /// Physical core identifier shared by SMT siblings.
    pub physical_core: u8,
    /// Shared L3 cache / CCD group identifier (lowest is preferred, e.g. V-Cache CCD 0).
    pub l3_group: u8,
    /// Performance tier (higher = P-core, lower = E-core, matching Windows `EfficiencyClass`).
    pub efficiency_class: u8,
}

/// Detected processor topology archetype among the allowed logical CPUs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TopologyKind {
    /// Single L3 cache group and uniform core efficiency class (or empty topology).
    #[default]
    Homogeneous,
    /// Multiple shared L3 / CCD groups (e.g. AMD Ryzen dual-CCD / X3D).
    MultiCcd,
    /// Multiple efficiency tiers (e.g. Intel hybrid P-cores and E-cores).
    Hybrid,
    /// An L3 cache for every core (rented servers show each processor as a socket): which share one is not told.
    Hidden,
}

impl TopologyKind {
    /// Short lowercase telemetry tag for status rows (`aff_kind`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Homogeneous => "homog",
            Self::MultiCcd => "multi_ccd",
            Self::Hybrid => "hybrid",
            Self::Hidden => "hidden",
        }
    }

    /// Numeric discriminant for compact atomic storage (`0` homog, `1` multi_ccd, `2` hybrid, `3` hidden).
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Homogeneous => 0,
            Self::MultiCcd => 1,
            Self::Hybrid => 2,
            Self::Hidden => 3,
        }
    }

    /// Decode a numeric discriminant back into a `TopologyKind`.
    pub const fn from_u32(code: u32) -> Self {
        match code {
            1 => Self::MultiCcd,
            2 => Self::Hybrid,
            3 => Self::Hidden,
            _ => Self::Homogeneous,
        }
    }
}

/// Planned affinity masks for the gate's thread roles, strictly bounded by `process_mask`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlacementPlan {
    /// Single logical CPU bit pinned to `MoveWorker` (the lockstep frame thread).
    pub move_worker_mask: u64,
    /// Logical CPUs pinned to parallel simulation workers (same CCD / P-cores as `MoveWorker`).
    pub sim_workers_mask: u64,
    /// Logical CPUs pinned to the Presentation / UI thread (dedicated P-core / isolated CCD / dedicated physical core).
    pub presentation_mask: u64,
    /// Logical CPUs pinned to background housekeeping and telemetry tasks (E-cores on hybrid CPUs).
    pub background_mask: u64,
}

impl PlacementPlan {
    /// Combined simulation-lane mask (`move_worker_mask | sim_workers_mask`) so `MoveWorker` never loses core 0.
    pub const fn sim_lane_mask(&self) -> u64 {
        self.move_worker_mask | self.sim_workers_mask
    }

    /// Bitwise union of all assigned role masks.
    pub const fn all_mask(&self) -> u64 {
        self.move_worker_mask | self.sim_workers_mask | self.presentation_mask | self.background_mask
    }

    /// True when every assigned logical CPU bit lies inside `process_mask`.
    pub const fn is_subset_of(&self, process_mask: u64) -> bool {
        (self.all_mask() & !process_mask) == 0
    }

    /// True when all four thread roles received at least one logical CPU.
    pub const fn is_assigned(&self) -> bool {
        self.move_worker_mask != 0
            && self.sim_workers_mask != 0
            && self.presentation_mask != 0
            && self.background_mask != 0
    }
}

/// Fixed-capacity logical CPU table for zero-heap topology classification and affinity planning.
#[derive(Clone, Copy, Debug)]
pub struct CpuTopology {
    /// Registered logical processor descriptors in `0..count`.
    cores: [CoreInfo; MAX_LOGICAL_CPUS],
    /// Number of valid descriptors in `cores`.
    count: usize,
}

impl Default for CpuTopology {
    /// An empty topology with zero registered logical CPUs.
    fn default() -> Self {
        Self::new()
    }
}

impl CpuTopology {
    /// Create an empty CPU topology table.
    pub const fn new() -> Self {
        Self {
            cores: [CoreInfo { logical_id: 0, physical_core: 0, l3_group: 0, efficiency_class: 0 };
                MAX_LOGICAL_CPUS],
            count: 0,
        }
    }

    /// Build a topology table from a slice of `CoreInfo`, ignoring out-of-range (`>= 64`) or duplicate IDs.
    pub fn from_slice(infos: &[CoreInfo]) -> Self {
        let mut topo = Self::new();
        for &info in infos {
            topo.push(info);
        }
        topo
    }

    /// Build a topology table from a host logical CPU count and group-0 L3 cache bitmasks.
    pub fn from_l3_masks(logical_count: u32, l3_masks: &[u64]) -> Self {
        Self::from_host_topology(logical_count, l3_masks, &[])
    }

    /// Build a topology table from host logical CPU count, group-0 L3 masks, and `RelationProcessorCore` records.
    pub fn from_host_topology(
        logical_count: u32,
        l3_masks: &[u64],
        core_records: &[x4::thread::ProcessorCoreRecord],
    ) -> Self {
        // Deterministically sort non-empty physical core records by their lowest logical CPU bit.
        let mut sorted = [x4::thread::ProcessorCoreRecord::default(); MAX_LOGICAL_CPUS];
        let mut core_len = 0usize;
        for &rec in core_records {
            if rec.mask == 0 || core_len >= MAX_LOGICAL_CPUS {
                continue;
            }
            sorted[core_len] = rec;
            core_len += 1;
        }
        let mut i = 1;
        while i < core_len {
            let key = sorted[i];
            let key_lo = key.mask.trailing_zeros();
            let mut j = i;
            while j > 0 && sorted[j - 1].mask.trailing_zeros() > key_lo {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = key;
            i += 1;
        }

        // Windows 10, VBS/Hyper-V VMs, and older Wine/Proton layers sometimes report uniform
        // `EfficiencyClass == 0` across all physical cores even on Intel hybrid P(SMT)+E(no-SMT) CPUs
        // (e.g. i7-13620H 6P+4E, i7-13700K 8P+8E, i9-12900KS 8P+8E). When `EfficiencyClass` is
        // uniform across all cores yet the machine mixes SMT cores (`>= 2` logical CPUs) with
        // single-thread cores (`1` logical CPU), promote SMT cores to efficiency class 1 so P-cores
        // and E-cores are still isolated accurately.
        let mut infer_hybrid_from_smt = false;
        if core_len >= 2 {
            let first_eff = sorted[0].efficiency_class;
            let uniform_eff = sorted[..core_len].iter().all(|r| r.efficiency_class == first_eff);
            if uniform_eff {
                let has_smt = sorted[..core_len].iter().any(|r| r.mask.count_ones() >= 2);
                let has_single = sorted[..core_len].iter().any(|r| r.mask.count_ones() == 1);
                infer_hybrid_from_smt = has_smt && has_single;
            }
        }

        let mut topo = Self::new();
        let count = (logical_count as usize).min(MAX_LOGICAL_CPUS);
        for id in 0..count {
            let logical_id = id as u8;
            let cpu_bit = bit(logical_id);
            let mut l3_group = 0u8;
            for (group_idx, &mask) in l3_masks.iter().enumerate() {
                if (mask & cpu_bit) != 0 {
                    l3_group = group_idx.min(u8::MAX as usize) as u8;
                    break;
                }
            }
            let mut physical_core = logical_id;
            let mut efficiency_class = 0u8;
            for (phys_idx, rec) in sorted[..core_len].iter().enumerate() {
                if (rec.mask & cpu_bit) != 0 {
                    physical_core = phys_idx as u8;
                    efficiency_class = if infer_hybrid_from_smt {
                        u8::from(rec.mask.count_ones() >= 2)
                    } else {
                        rec.efficiency_class
                    };
                    break;
                }
            }
            topo.push(CoreInfo { logical_id, physical_core, l3_group, efficiency_class });
        }
        topo
    }

    /// Register one logical processor; returns false if full, `logical_id >= 64`, or duplicate.
    pub fn push(&mut self, info: CoreInfo) -> bool {
        if self.count >= MAX_LOGICAL_CPUS || usize::from(info.logical_id) >= MAX_LOGICAL_CPUS {
            return false;
        }
        if self.cores[..self.count].iter().any(|c| c.logical_id == info.logical_id) {
            return false;
        }
        self.cores[self.count] = info;
        self.count += 1;
        true
    }

    /// Number of registered logical processors.
    pub const fn len(&self) -> usize {
        self.count
    }

    /// True when no logical processors have been registered.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Slice of all registered logical processor descriptors.
    pub fn as_slice(&self) -> &[CoreInfo] {
        &self.cores[..self.count]
    }

    /// Mask of all SMT siblings sharing the same `(l3_group, physical_core)` as `logical_id` (excluding itself).
    pub fn smt_siblings_of(&self, logical_id: u8) -> u64 {
        let Some(&target) = self.as_slice().iter().find(|c| c.logical_id == logical_id) else {
            return 0;
        };
        smt_siblings_in(self.as_slice(), target)
    }

    /// Classify the effective topology restricted to logical CPUs enabled in `process_mask`.
    pub fn classify(&self, process_mask: u64) -> TopologyKind {
        let (allowed, len) = self.filter_allowed(process_mask);
        classify_slice(&allowed[..len])
    }

    /// Compute a fail-closed `PlacementPlan` strictly within `process_mask`.
    pub fn plan(&self, process_mask: u64) -> PlacementPlan {
        let (allowed, len) = self.filter_allowed(process_mask);
        let slice = &allowed[..len];
        if slice.is_empty() {
            return PlacementPlan::default();
        }
        let plan = match classify_slice(slice) {
            TopologyKind::Hybrid => plan_hybrid(slice),
            TopologyKind::MultiCcd => plan_multi_ccd(slice),
            TopologyKind::Homogeneous => plan_homogeneous(slice),
            TopologyKind::Hidden => plan_hidden(slice),
        };
        // Defense-in-depth fail-closed clamp: never emit any bit outside `process_mask`.
        PlacementPlan {
            move_worker_mask: plan.move_worker_mask & process_mask,
            sim_workers_mask: plan.sim_workers_mask & process_mask,
            presentation_mask: plan.presentation_mask & process_mask,
            background_mask: plan.background_mask & process_mask,
        }
    }

    /// Wide-mask placement for `<= 8` logical CPUs (`X4MP_HELPER_POOL` bit 4): keeps `MoveWorker`'s soft
    /// ideal core on core 0, avoids stranding SMT siblings or an exclusive 1-core Presentation island, and
    /// guarantees every role mask is a superset of `plan(process_mask)` so no borrowed `JobThread` is ever
    /// pinned narrower than before.
    pub fn plan_few_cores(&self, process_mask: u64) -> PlacementPlan {
        let base = self.plan(process_mask);
        let (allowed, len) = self.filter_allowed(process_mask);
        let slice = &allowed[..len];
        if slice.is_empty() || len > 8 {
            return base;
        }
        let all = mask_of(slice) & process_mask;
        let move_worker_mask = base.move_worker_mask;
        let wide = if len <= 4 {
            all
        } else {
            let rest = all & !move_worker_mask;
            if rest != 0 { rest } else { all }
        };
        PlacementPlan {
            move_worker_mask,
            sim_workers_mask: (wide | base.sim_workers_mask) & process_mask,
            presentation_mask: (wide | base.presentation_mask) & process_mask,
            background_mask: (wide | base.background_mask) & process_mask,
        }
    }

    /// Filter registered cores to `process_mask` and sort ascending by `logical_id`.
    fn filter_allowed(&self, process_mask: u64) -> ([CoreInfo; MAX_LOGICAL_CPUS], usize) {
        let mut out = [CoreInfo::default(); MAX_LOGICAL_CPUS];
        let mut len = 0usize;
        for &core in self.as_slice() {
            if usize::from(core.logical_id) < MAX_LOGICAL_CPUS && (process_mask & bit(core.logical_id)) != 0 {
                out[len] = core;
                len += 1;
            }
        }
        // Insertion sort by logical_id keeps planning deterministic regardless of OS enumeration order.
        let mut i = 1;
        while i < len {
            let key = out[i];
            let mut j = i;
            while j > 0 && out[j - 1].logical_id > key.logical_id {
                out[j] = out[j - 1];
                j -= 1;
            }
            out[j] = key;
            i += 1;
        }
        (out, len)
    }
}

/// Bitmask for one logical CPU index (`0..64`).
const fn bit(logical_id: u8) -> u64 {
    1u64 << (logical_id as u32)
}

/// True when no two physical cores share an L3 cache.
fn caches_hidden(allowed: &[CoreInfo]) -> bool {
    allowed
        .iter()
        .all(|a| allowed.iter().all(|b| a.l3_group != b.l3_group || a.physical_core == b.physical_core))
}

/// Classify a sorted slice of allowed logical processors into Hybrid, Hidden, MultiCcd, or Homogeneous.
fn classify_slice(allowed: &[CoreInfo]) -> TopologyKind {
    if allowed.is_empty() {
        return TopologyKind::Homogeneous;
    }
    let mut min_eff = allowed[0].efficiency_class;
    let mut max_eff = allowed[0].efficiency_class;
    let mut min_l3 = allowed[0].l3_group;
    let mut max_l3 = allowed[0].l3_group;
    for core in &allowed[1..] {
        min_eff = min_eff.min(core.efficiency_class);
        max_eff = max_eff.max(core.efficiency_class);
        min_l3 = min_l3.min(core.l3_group);
        max_l3 = max_l3.max(core.l3_group);
    }
    if max_eff > min_eff {
        TopologyKind::Hybrid
    } else if max_l3 > min_l3 {
        if caches_hidden(allowed) { TopologyKind::Hidden } else { TopologyKind::MultiCcd }
    } else {
        TopologyKind::Homogeneous
    }
}

/// Bitmask of SMT siblings sharing `(l3_group, physical_core)` with `target` inside `allowed`.
fn smt_siblings_in(allowed: &[CoreInfo], target: CoreInfo) -> u64 {
    let mut mask = 0u64;
    for &core in allowed {
        if core.l3_group == target.l3_group
            && core.physical_core == target.physical_core
            && core.logical_id != target.logical_id
        {
            mask |= bit(core.logical_id);
        }
    }
    mask
}

/// Collect one primary (lowest `logical_id`) entry per distinct `(l3_group, physical_core)` matching `pred`.
fn collect_primaries(
    allowed: &[CoreInfo],
    pred: impl Fn(&CoreInfo) -> bool,
) -> ([CoreInfo; MAX_LOGICAL_CPUS], usize) {
    let mut out = [CoreInfo::default(); MAX_LOGICAL_CPUS];
    let mut len = 0usize;
    for &core in allowed {
        if !pred(&core) {
            continue;
        }
        let seen =
            out[..len].iter().any(|p| p.l3_group == core.l3_group && p.physical_core == core.physical_core);
        if !seen {
            out[len] = core;
            len += 1;
        }
    }
    (out, len)
}

/// Bitwise OR of all `logical_id` bits in `cores`.
fn mask_of(cores: &[CoreInfo]) -> u64 {
    let mut mask = 0u64;
    for core in cores {
        mask |= bit(core.logical_id);
    }
    mask
}

/// Bitmask of `core` together with all of its SMT siblings inside `allowed`.
fn full_core_mask(allowed: &[CoreInfo], core: CoreInfo) -> u64 {
    bit(core.logical_id) | smt_siblings_in(allowed, core)
}

/// Bitwise OR of all logical CPUs (primary plus SMT siblings) across `primaries`.
fn full_cores_mask(allowed: &[CoreInfo], primaries: &[CoreInfo]) -> u64 {
    let mut mask = 0u64;
    for &core in primaries {
        mask |= full_core_mask(allowed, core);
    }
    mask
}

/// Plan `MoveWorker` + sim workers on primary cores of the simulation domain, sparing `MoveWorker`'s SMT sibling.
fn assign_sim_domain(allowed: &[CoreInfo], primaries: &[CoreInfo]) -> (u64, u64) {
    let move_core = primaries[0];
    let move_mask = bit(move_core.logical_id);
    let sim_mask = if primaries.len() > 1 {
        mask_of(&primaries[1..])
    } else {
        let sib = smt_siblings_in(allowed, move_core);
        if sib != 0 { sib } else { move_mask }
    };
    (move_mask, sim_mask)
}

/// Split secondary physical cores between Presentation and Background, falling back to SMT sibling when only one exists.
fn assign_secondary_domain(allowed: &[CoreInfo], primaries: &[CoreInfo]) -> (u64, u64) {
    if primaries.len() >= 2 {
        let split = primaries.len() / 2;
        (mask_of(&primaries[..split]), mask_of(&primaries[split..]))
    } else {
        let primary = primaries[0];
        let pres_mask = bit(primary.logical_id);
        let sib = smt_siblings_in(allowed, primary);
        let bg_mask = if sib != 0 { sib } else { pres_mask };
        (pres_mask, bg_mask)
    }
}

/// The last L3 group of the simulation's lane: the first group, and where that has fewer than `SMALL` cores (Ryzen 5 of
/// the 1000 to 3000 series, some Threadrippers) as many more as `ENOUGH` cores need. None: no group is left over.
fn last_sim_group(allowed: &[CoreInfo]) -> Option<u8> {
    /// A group of this many cores is the lane by itself.
    const SMALL: usize = 4;
    /// The cores a lane of several groups goes for.
    const ENOUGH: usize = 6;
    let next = |after: Option<u8>| {
        allowed.iter().map(|c| c.l3_group).filter(|&g| after.is_none_or(|last| g > last)).min()
    };
    let mut last = next(None)?;
    if collect_primaries(allowed, |c| c.l3_group == last).1 < SMALL {
        while collect_primaries(allowed, |c| c.l3_group <= last).1 < ENOUGH {
            last = next(Some(last))?;
        }
    }
    next(Some(last)).map(|_| last)
}

/// Multi-CCD planner (e.g. Ryzen 7950X / 7950X3D): sim stays on the first/V-Cache CCD, Presentation on the second CCD.
fn plan_multi_ccd(allowed: &[CoreInfo]) -> PlacementPlan {
    let Some(sim_l3) = last_sim_group(allowed) else {
        return plan_homogeneous(allowed);
    };
    let (sim_buf, sim_len) = collect_primaries(allowed, |c| c.l3_group <= sim_l3);
    let (move_worker_mask, sim_workers_mask) = assign_sim_domain(allowed, &sim_buf[..sim_len]);

    let mut pres_l3 = u8::MAX;
    for core in allowed {
        if core.l3_group > sim_l3 {
            pres_l3 = pres_l3.min(core.l3_group);
        }
    }
    let (pres_buf, pres_len) = collect_primaries(allowed, |c| c.l3_group == pres_l3);
    let (extra_buf, extra_len) = collect_primaries(allowed, |c| c.l3_group > sim_l3 && c.l3_group != pres_l3);
    let (presentation_mask, background_mask) = if extra_len > 0 {
        (mask_of(&pres_buf[..pres_len]), mask_of(&extra_buf[..extra_len]))
    } else {
        assign_secondary_domain(allowed, &pres_buf[..pres_len])
    };

    PlacementPlan { move_worker_mask, sim_workers_mask, presentation_mask, background_mask }
}

/// Intel hybrid planner: `MoveWorker` + sim workers on P-cores (1 thread/core), Presentation on dedicated
/// P-core(s) when >= 3 P-cores exist (never pinned to a single E-core), and background housekeeping on E-cores.
fn plan_hybrid(allowed: &[CoreInfo]) -> PlacementPlan {
    let mut max_eff = 0u8;
    for core in allowed {
        max_eff = max_eff.max(core.efficiency_class);
    }
    let (p_buf, p_len) = collect_primaries(allowed, |c| c.efficiency_class == max_eff);
    let (e_buf, e_len) = collect_primaries(allowed, |c| c.efficiency_class < max_eff);
    let p_cores = &p_buf[..p_len];
    let e_cores = &e_buf[..e_len];

    if p_len >= 3 {
        // Dedicate the top physical P-core pair (or top 2 non-HT P-cores on >= 6P Arrow Lake) to Presentation,
        // keeping MoveWorker + sim workers strictly on the remaining P-cores and offloading background to E-cores.
        let top_has_smt = smt_siblings_in(allowed, p_cores[p_len - 1]) != 0;
        let pres_p_count = if !top_has_smt && p_len >= 6 { 2 } else { 1 };
        let sim_p_len = p_len - pres_p_count;
        let (move_worker_mask, sim_workers_mask) = assign_sim_domain(allowed, &p_cores[..sim_p_len]);
        let presentation_mask = full_cores_mask(allowed, &p_cores[sim_p_len..]);
        let background_mask = full_cores_mask(allowed, e_cores);
        PlacementPlan { move_worker_mask, sim_workers_mask, presentation_mask, background_mask }
    } else {
        let (move_worker_mask, sim_workers_mask) = assign_sim_domain(allowed, p_cores);
        // On 3-tier hybrid CPUs (e.g. Meteor Lake P=2, E=1, LP-E=0) with <= 2 P-cores,
        // prefer the higher-efficiency E-cores for Presentation and relegate LP-E cores to Background.
        let mut max_e_eff = 0u8;
        let mut min_e_eff = u8::MAX;
        for c in e_cores {
            max_e_eff = max_e_eff.max(c.efficiency_class);
            min_e_eff = min_e_eff.min(c.efficiency_class);
        }
        let (presentation_mask, background_mask) = if max_e_eff > min_e_eff {
            let (hi_buf, hi_len) = collect_primaries(allowed, |c| c.efficiency_class == max_e_eff);
            let (lo_buf, lo_len) = collect_primaries(allowed, |c| c.efficiency_class < max_e_eff);
            (full_cores_mask(allowed, &hi_buf[..hi_len]), full_cores_mask(allowed, &lo_buf[..lo_len]))
        } else {
            assign_secondary_domain(allowed, e_cores)
        };
        PlacementPlan { move_worker_mask, sim_workers_mask, presentation_mask, background_mask }
    }
}

/// Planner for a machine that hides its caches. The first cache's cores are one core there, and as the simulation's
/// lane it held `MoveWorker` and every helper (x4-big, 24 Dec: about half the steps a second). So the simulation gets
/// all cores but the last ones, as on one CCD; with many cores Presentation has two and background a quarter.
fn plan_hidden(allowed: &[CoreInfo]) -> PlacementPlan {
    /// From here on Presentation and background need not share a core.
    const MANY: usize = 12;
    let (buf, len) = collect_primaries(allowed, |_| true);
    let primaries = &buf[..len];
    if len < MANY {
        return plan_homogeneous(allowed);
    }
    let presentation = len - 2;
    let background = presentation - len / 4;
    let (move_worker_mask, sim_workers_mask) = assign_sim_domain(allowed, &primaries[..background]);
    PlacementPlan {
        move_worker_mask,
        sim_workers_mask,
        presentation_mask: full_cores_mask(allowed, &primaries[presentation..]),
        background_mask: full_cores_mask(allowed, &primaries[background..presentation]),
    }
}

/// Single-CCD homogeneous planner: core 0 for `MoveWorker` (SMT spared), middle physical cores for sim,
/// and the last physical core (both SMT siblings together, zero SMT conflict with sim) for Presentation.
fn plan_homogeneous(allowed: &[CoreInfo]) -> PlacementPlan {
    let (prim_buf, prim_len) = collect_primaries(allowed, |_| true);
    let primaries = &prim_buf[..prim_len];
    let move_core = primaries[0];
    let move_worker_mask = bit(move_core.logical_id);

    match primaries.len() {
        n if n >= 3 => {
            let pres_core = primaries[n - 1];
            let presentation_mask = full_core_mask(allowed, pres_core);
            let sim_workers_mask = mask_of(&primaries[1..n - 1]);
            let pres_sib = smt_siblings_in(allowed, pres_core);
            let background_mask = if pres_sib != 0 { pres_sib } else { presentation_mask };
            PlacementPlan { move_worker_mask, sim_workers_mask, presentation_mask, background_mask }
        }
        2 => {
            let other = primaries[1];
            let sim_workers_mask = bit(other.logical_id);
            let sib = smt_siblings_in(allowed, other);
            let presentation_mask = if sib != 0 { sib } else { sim_workers_mask };
            PlacementPlan {
                move_worker_mask,
                sim_workers_mask,
                presentation_mask,
                background_mask: presentation_mask,
            }
        }
        _ => {
            let sib = smt_siblings_in(allowed, move_core);
            let fallback = if sib != 0 { sib } else { move_worker_mask };
            PlacementPlan {
                move_worker_mask,
                sim_workers_mask: fallback,
                presentation_mask: fallback,
                background_mask: fallback,
            }
        }
    }
}
