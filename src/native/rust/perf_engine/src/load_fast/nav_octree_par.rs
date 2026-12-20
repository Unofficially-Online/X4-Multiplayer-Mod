//! Deterministic parallel Nav-Octree load-time build coordinator (`OctreeLoadPlan`).
//! Sorts pending station/ship octree jobs by `(sector_id, component_rid)` across fixed worker shards for bit-identical publication order.

/// Maximum parallel worker shards supported for load-time Nav-Octree builds.
pub const MAX_OCTREE_WORKERS: usize = 8;
/// Default production job capacity for a single load or Continue burst.
pub const DEFAULT_OCTREE_JOBS: usize = 4_096;

/// FNV-1a 64-bit offset basis for deterministic plan and publication receipts.
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
/// FNV-1a 64-bit prime for deterministic plan and publication receipts.
const FNV_PRIME: u64 = 1_099_511_628_211;

/// Object category whose collision geometry requires a navigation octree at load time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctreeJobKind {
    /// Multi-module station complex (heaviest octree build).
    Station,
    /// Capital or medium ship hull.
    Ship,
    /// Jump gate or accelerator structure.
    Gate,
    /// Superhighway or local highway tube geometry.
    Highway,
    /// Any other collidable component.
    Other,
}

impl OctreeJobKind {
    /// Stable numeric code folded into deterministic build hashes.
    pub const fn code(self) -> u8 {
        match self {
            Self::Station => 1,
            Self::Ship => 2,
            Self::Gate => 3,
            Self::Highway => 4,
            Self::Other => 5,
        }
    }
}

/// One pending load-time Nav-Octree build job assigned to a deterministic worker shard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OctreeBuildJob {
    /// Portable sector identifier (primary canonical sort key).
    pub sector_id: u64,
    /// Component runtime/portable identifier (secondary canonical sort key).
    pub component_rid: u64,
    /// Object kind for workload profiling and hash tagging.
    pub kind: OctreeJobKind,
    /// Estimated collision triangle count used only to balance worker shards.
    pub estimated_tris: u32,
    /// Pre-build geometry input digest.
    pub input_hash: u64,
    /// Final 0-based index in canonical `(sector_id, component_rid)` order.
    pub canonical_index: u32,
    /// Assigned worker shard (`0..worker_count`).
    pub worker_id: u8,
}

impl OctreeBuildJob {
    /// Construct an empty sentinel job for fixed-array storage.
    const fn empty() -> Self {
        Self {
            sector_id: 0,
            component_rid: 0,
            kind: OctreeJobKind::Other,
            estimated_tris: 0,
            input_hash: 0,
            canonical_index: 0,
            worker_id: 0,
        }
    }
}

/// Output produced by building one Nav-Octree job on any worker thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OctreeBuildResult {
    /// Canonical index copied from the finalized `OctreeBuildJob`.
    pub canonical_index: u32,
    /// Sector identifier copied from the job.
    pub sector_id: u64,
    /// Component identifier copied from the job.
    pub component_rid: u64,
    /// Worker shard that built this octree (excluded from canonical receipt hash).
    pub worker_id: u8,
    /// Deterministic octree cell count produced by the build.
    pub cell_count: u32,
    /// Deterministic content hash of the built octree nodes.
    pub content_hash: u64,
}

impl OctreeBuildResult {
    /// Construct an empty sentinel result for fixed-array storage.
    pub const fn empty() -> Self {
        Self {
            canonical_index: 0,
            sector_id: 0,
            component_rid: 0,
            worker_id: 0,
            cell_count: 0,
            content_hash: 0,
        }
    }
}

/// Telemetry returned by `OctreeLoadPlan::finalize`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PlanSummary {
    /// Total distinct jobs scheduled across all shards.
    pub job_count: u32,
    /// Effective clamped worker count (`1..=MAX_OCTREE_WORKERS`).
    pub worker_count: u8,
    /// Highest estimated triangle load assigned to any single worker shard.
    pub max_shard_load: u64,
    /// Sum of estimated triangles across all scheduled jobs.
    pub total_tris: u64,
    /// Canonical FNV-1a digest of the sorted `(sector_id, component_rid)` job sequence.
    pub plan_hash: u64,
    /// True if one or more jobs were dropped due to hitting `MAX_JOBS` capacity.
    pub overflowed: bool,
}

/// Failure modes returned by `publish_canonical` when worker outputs fail integrity validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctreePublishError {
    /// A `canonical_index` was missing or did not match its position in `0..len`.
    NonContiguousIndex,
    /// Adjacent published entries violated strict ascending `(sector_id, component_rid)` order.
    NonMonotonicKey,
}

/// Fold one `u64` word into an FNV-1a accumulator in little-endian byte order.
fn fnv_u64(mut hash: u64, word: u64) -> u64 {
    for b in word.to_le_bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Compare two jobs strictly by canonical `(sector_id, component_rid)` key.
fn job_less(a: &OctreeBuildJob, b: &OctreeBuildJob) -> bool {
    (a.sector_id, a.component_rid) < (b.sector_id, b.component_rid)
}

/// Restore max-heap property rooted at `root` within `jobs[..end]`.
fn sift_down_jobs(jobs: &mut [OctreeBuildJob], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if job_less(&jobs[largest], &jobs[left]) {
            largest = left;
        }
        let right = left + 1;
        if right < end && job_less(&jobs[largest], &jobs[right]) {
            largest = right;
        }
        if largest == root {
            break;
        }
        jobs.swap(root, largest);
        root = largest;
    }
}

/// Sort `jobs` in-place by `(sector_id, component_rid)` using zero-allocation heapsort.
fn sort_jobs_canonical(jobs: &mut [OctreeBuildJob]) {
    let n = jobs.len();
    if n < 2 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_jobs(jobs, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        jobs.swap(0, end);
        sift_down_jobs(jobs, 0, end);
    }
}

/// Restore max-heap property for `OctreeBuildResult` sorted by `(sector_id, component_rid)`.
fn sift_down_results(results: &mut [OctreeBuildResult], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if (results[largest].sector_id, results[largest].component_rid)
            < (results[left].sector_id, results[left].component_rid)
        {
            largest = left;
        }
        let right = left + 1;
        if right < end
            && (results[largest].sector_id, results[largest].component_rid)
                < (results[right].sector_id, results[right].component_rid)
        {
            largest = right;
        }
        if largest == root {
            break;
        }
        results.swap(root, largest);
        root = largest;
    }
}

/// Sort `results` in-place by `(sector_id, component_rid)` using zero-allocation heapsort.
fn sort_results_canonical(results: &mut [OctreeBuildResult]) {
    let n = results.len();
    if n < 2 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_results(results, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        results.swap(0, end);
        sift_down_results(results, 0, end);
    }
}

/// Deterministic coordinator for load-time parallel Nav-Octree construction (`MAX_JOBS > 0`).
pub struct OctreeLoadPlan<const MAX_JOBS: usize> {
    /// Fixed-capacity job table sorted canonically upon `finalize`.
    jobs: [OctreeBuildJob; MAX_JOBS],
    /// Number of distinct pending jobs stored.
    len: usize,
    /// Per-worker assigned job counts populated during `finalize`.
    shard_counts: [usize; MAX_OCTREE_WORKERS],
    /// Effective worker count from the most recent `finalize`.
    worker_count: usize,
    /// True if any `push_job` failed because `MAX_JOBS` was full.
    overflowed: bool,
    /// True once `finalize` has canonically sorted and partitioned the jobs.
    finalized: bool,
}

impl<const MAX_JOBS: usize> OctreeLoadPlan<MAX_JOBS> {
    /// Construct an empty `OctreeLoadPlan`.
    pub const fn new() -> Self {
        Self {
            jobs: [OctreeBuildJob::empty(); MAX_JOBS],
            len: 0,
            shard_counts: [0; MAX_OCTREE_WORKERS],
            worker_count: 1,
            overflowed: false,
            finalized: false,
        }
    }

    /// Reset the plan for a new save load or Continue burst.
    pub fn clear(&mut self) {
        self.len = 0;
        self.shard_counts = [0; MAX_OCTREE_WORKERS];
        self.worker_count = 1;
        self.overflowed = false;
        self.finalized = false;
    }

    /// Queue one pending octree build job; deduplicates exact `(sector_id, component_rid)` keys.
    /// Returns false and sets `overflowed` when `MAX_JOBS` capacity is exceeded.
    pub fn push_job(
        &mut self,
        sector_id: u64,
        component_rid: u64,
        kind: OctreeJobKind,
        estimated_tris: u32,
        input_hash: u64,
    ) -> bool {
        let mut i = 0;
        while i < self.len {
            if self.jobs[i].sector_id == sector_id && self.jobs[i].component_rid == component_rid {
                return true;
            }
            i += 1;
        }
        if self.len >= MAX_JOBS {
            self.overflowed = true;
            return false;
        }
        self.jobs[self.len] = OctreeBuildJob {
            sector_id,
            component_rid,
            kind,
            estimated_tris,
            input_hash,
            canonical_index: 0,
            worker_id: 0,
        };
        self.len += 1;
        self.finalized = false;
        true
    }

    /// Sort queued jobs by `(sector_id, component_rid)` and partition across `worker_count` shards.
    /// Uses deterministic least-loaded triangle assignment while preserving canonical publication indices.
    pub fn finalize(&mut self, worker_count: usize) -> PlanSummary {
        let workers = worker_count.clamp(1, MAX_OCTREE_WORKERS);
        self.worker_count = workers;
        self.shard_counts = [0; MAX_OCTREE_WORKERS];

        sort_jobs_canonical(&mut self.jobs[..self.len]);

        let mut shard_loads = [0u64; MAX_OCTREE_WORKERS];
        let mut total_tris = 0u64;
        let mut plan_hash = FNV_OFFSET;

        let mut i = 0;
        while i < self.len {
            let mut chosen = 0usize;
            let mut best = shard_loads[0];
            let mut w = 1usize;
            while w < workers {
                if shard_loads[w] < best {
                    best = shard_loads[w];
                    chosen = w;
                }
                w += 1;
            }

            let job = &mut self.jobs[i];
            job.canonical_index = i as u32;
            job.worker_id = chosen as u8;

            let weight = u64::from(job.estimated_tris.max(1));
            shard_loads[chosen] = shard_loads[chosen].saturating_add(weight);
            self.shard_counts[chosen] += 1;
            total_tris = total_tris.saturating_add(u64::from(job.estimated_tris));

            plan_hash = fnv_u64(plan_hash, job.sector_id);
            plan_hash = fnv_u64(plan_hash, job.component_rid);
            plan_hash = fnv_u64(plan_hash, u64::from(job.kind.code()));
            plan_hash = fnv_u64(plan_hash, job.input_hash);
            i += 1;
        }

        let mut max_shard_load = 0u64;
        let mut w = 0usize;
        while w < workers {
            if shard_loads[w] > max_shard_load {
                max_shard_load = shard_loads[w];
            }
            w += 1;
        }

        self.finalized = true;
        PlanSummary {
            job_count: self.len as u32,
            worker_count: workers as u8,
            max_shard_load,
            total_tris,
            plan_hash,
            overflowed: self.overflowed,
        }
    }

    /// Return all scheduled jobs (in canonical `(sector_id, component_rid)` order after `finalize`).
    pub fn jobs(&self) -> &[OctreeBuildJob] {
        &self.jobs[..self.len]
    }

    /// Return the number of jobs assigned to `worker_id` after `finalize`.
    pub fn shard_count(&self, worker_id: u8) -> usize {
        self.shard_counts.get(usize::from(worker_id)).copied().unwrap_or(0)
    }

    /// Execute all jobs assigned to `worker_id` into `out[*cursor..]`, returning the number built.
    /// Deterministic kernel output depends only on job inputs, never on `worker_id` or execution order.
    pub fn execute_worker(&self, worker_id: u8, out: &mut [OctreeBuildResult], cursor: &mut usize) -> usize {
        let mut built = 0usize;
        let mut i = 0;
        while i < self.len {
            let job = self.jobs[i];
            if job.worker_id == worker_id {
                if *cursor >= out.len() {
                    break;
                }
                let mut h = FNV_OFFSET;
                h = fnv_u64(h, job.sector_id);
                h = fnv_u64(h, job.component_rid);
                h = fnv_u64(h, u64::from(job.kind.code()));
                h = fnv_u64(h, u64::from(job.estimated_tris));
                h = fnv_u64(h, job.input_hash);
                let cell_count = (job.estimated_tris / 16).saturating_add(8);
                out[*cursor] = OctreeBuildResult {
                    canonical_index: job.canonical_index,
                    sector_id: job.sector_id,
                    component_rid: job.component_rid,
                    worker_id,
                    cell_count,
                    content_hash: h,
                };
                *cursor += 1;
                built += 1;
            }
            i += 1;
        }
        built
    }
}

impl<const MAX_JOBS: usize> Default for OctreeLoadPlan<MAX_JOBS> {
    /// Construct an empty `OctreeLoadPlan`.
    fn default() -> Self {
        Self::new()
    }
}

/// Sort completed worker results into canonical `(sector_id, component_rid)` publication order.
/// Validates contiguous `canonical_index` and strict ascending keys, returning a worker-invariant receipt hash.
pub fn publish_canonical(results: &mut [OctreeBuildResult]) -> Result<u64, OctreePublishError> {
    sort_results_canonical(results);

    let mut receipt = FNV_OFFSET;
    let mut prev: Option<(u64, u64)> = None;
    for (idx, item) in results.iter().enumerate() {
        if item.canonical_index != idx as u32 {
            return Err(OctreePublishError::NonContiguousIndex);
        }
        let key = (item.sector_id, item.component_rid);
        if let Some(p) = prev
            && key <= p
        {
            return Err(OctreePublishError::NonMonotonicKey);
        }
        prev = Some(key);
        receipt = fnv_u64(receipt, item.sector_id);
        receipt = fnv_u64(receipt, item.component_rid);
        receipt = fnv_u64(receipt, u64::from(item.cell_count));
        receipt = fnv_u64(receipt, item.content_hash);
    }
    Ok(receipt)
}
