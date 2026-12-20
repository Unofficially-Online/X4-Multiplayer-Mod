//! Level-ordered flat SoA transform tree (`depth 0..=7`) for `perf/own_viewcache`.
//! Supports O(1) clean-subtree skipping via monotonic `dirty_epoch` and deterministic 4-wide sharded updates.

use super::matmul_batch::{
    IDENTITY_MAT4, IDENTITY_QUAT, UNIT_SCALE, compose_world_batch4, compose_world_scalar, max_abs_diff,
};

/// Maximum hierarchy depth supported by the flat SoA tree (`depth 0..=7`).
pub(crate) const MAX_DEPTH: usize = 8;

/// Sentinel parent index for root nodes at `depth == 0`.
pub(crate) const NO_PARENT: u32 = u32::MAX;

/// Default static runtime capacity (~480 KiB in `.bss`).
pub(crate) const RUNTIME_NODES: usize = 4096;

/// Input descriptor used to populate one node in the flat SoA transform tree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NodeDesc {
    /// Authoritative component runtime ID.
    pub(crate) rid: u64,
    /// Parent node index in the level-ordered tree (`NO_PARENT` for roots at `depth == 0`).
    pub(crate) parent: u32,
    /// Hierarchy depth (`0..=7`).
    pub(crate) depth: u8,
    /// Local translation `[x, y, z]`.
    pub(crate) pos: [f32; 3],
    /// Local unit orientation quaternion `[x, y, z, w]`.
    pub(crate) rot: [f32; 4],
    /// Local scale `[sx, sy, sz]`.
    pub(crate) scale: [f32; 3],
}

impl NodeDesc {
    /// Construct a static identity node at `depth` under `parent`.
    pub(crate) const fn new(rid: u64, parent: u32, depth: u8, pos: [f32; 3]) -> Self {
        Self { rid, parent, depth, pos, rot: IDENTITY_QUAT, scale: UNIT_SCALE }
    }
}

/// Per-frame update statistics returned by `ViewCacheTree::update_sharded`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UpdateReport {
    /// Nodes whose world matrix was recomputed during this pass.
    pub(crate) computed: u32,
    /// Clean static nodes skipped without matrix math.
    pub(crate) skipped: u32,
    /// Full 4-wide `compose_world_batch4` calls executed.
    pub(crate) batches4: u32,
    /// Entire depth levels skipped in O(1) because no ancestor or local node was dirty.
    pub(crate) levels_skipped: u32,
}

/// Shadow verification result returned by `ViewCacheTree::verify_against_native`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VerifyReport {
    /// Total active nodes compared against X4's native view-cache matrices.
    pub(crate) checked: u32,
    /// Nodes exceeding the allowed absolute tolerance (or mismatching count).
    pub(crate) mismatches: u32,
    /// Worst elementwise absolute delta observed across all compared nodes.
    pub(crate) max_abs_diff: f32,
}

/// Level-ordered flat SoA transform hierarchy with O(1) clean-subtree skip (`zero heap allocation`).
#[derive(Clone, Copy)]
pub(crate) struct ViewCacheTree<const N: usize> {
    /// Number of active nodes currently stored (`0..=N`).
    count: usize,
    /// Current monotonic frame epoch (starts at `1`).
    epoch: u32,
    /// Start index of each depth level `0..MAX_DEPTH` in the contiguous SoA arrays.
    level_start: [usize; MAX_DEPTH],
    /// Exclusive end index of each depth level `0..MAX_DEPTH`.
    level_end: [usize; MAX_DEPTH],
    /// Number of nodes locally dirtied at each depth level since the last update.
    level_local_dirty: [u32; MAX_DEPTH],
    /// Whether an entire level still holds uncomputed initial nodes (`computed_epoch == 0`).
    level_has_uninit: [bool; MAX_DEPTH],
    /// Authoritative component runtime IDs.
    rid: [u64; N],
    /// Parent indices (`NO_PARENT` for depth 0; strictly `< i` and at `depth - 1` for `depth > 0`).
    parent: [u32; N],
    /// Node depth (`0..=7`).
    depth: [u8; N],
    /// Local translation `[x, y, z]`.
    local_pos: [[f32; 3]; N],
    /// Local unit orientation quaternion `[x, y, z, w]`.
    local_rot: [[f32; 4]; N],
    /// Local non-uniform scale `[sx, sy, sz]`.
    local_scale: [[f32; 3]; N],
    /// Published world-space column-major 4x4 transform matrices.
    world_mat: [[f32; 16]; N],
    /// Latest epoch at which this node or any ancestor was modified.
    dirty_epoch: [u32; N],
    /// Latest epoch for which `world_mat` was computed (`0` = never computed).
    computed_epoch: [u32; N],
}

impl<const N: usize> ViewCacheTree<N> {
    /// Const-initialize an empty level-ordered SoA transform tree in static `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            count: 0,
            epoch: 1,
            level_start: [0; MAX_DEPTH],
            level_end: [0; MAX_DEPTH],
            level_local_dirty: [0; MAX_DEPTH],
            level_has_uninit: [false; MAX_DEPTH],
            rid: [0; N],
            parent: [NO_PARENT; N],
            depth: [0; N],
            local_pos: [[0.0; 3]; N],
            local_rot: [IDENTITY_QUAT; N],
            local_scale: [UNIT_SCALE; N],
            world_mat: [IDENTITY_MAT4; N],
            dirty_epoch: [0; N],
            computed_epoch: [0; N],
        }
    }

    /// Reset the tree to empty while preserving zero heap allocation.
    pub(crate) fn clear(&mut self) {
        self.count = 0;
        self.epoch = 1;
        self.level_start = [0; MAX_DEPTH];
        self.level_end = [0; MAX_DEPTH];
        self.level_local_dirty = [0; MAX_DEPTH];
        self.level_has_uninit = [false; MAX_DEPTH];
    }

    /// Number of active nodes in the tree.
    pub(crate) fn len(&self) -> usize {
        self.count
    }

    /// Current monotonic dirty epoch.
    #[allow(dead_code)]
    pub(crate) fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Inclusive-exclusive index range `[start, end)` of nodes at hierarchy `depth`.
    #[allow(dead_code)]
    pub(crate) fn level_range(&self, depth: usize) -> (usize, usize) {
        if depth >= MAX_DEPTH {
            return (0, 0);
        }
        (self.level_start[depth], self.level_end[depth])
    }

    /// Append one node in non-decreasing `depth` order (`0..=7`), returning its dense index.
    /// Returns `None` if capacity is full, `depth >= MAX_DEPTH`, level order is violated, or `parent` is invalid.
    pub(crate) fn push_level_ordered(&mut self, desc: NodeDesc) -> Option<u32> {
        let d = desc.depth as usize;
        if self.count >= N || d >= MAX_DEPTH {
            return None;
        }
        // Reject out-of-order depths: any deeper level must still be empty.
        for deeper in (d + 1)..MAX_DEPTH {
            if self.level_end[deeper] > self.level_start[deeper] {
                return None;
            }
        }
        if d == 0 {
            if desc.parent != NO_PARENT {
                return None;
            }
        } else {
            let p = desc.parent as usize;
            if p >= self.count || usize::from(self.depth[p]) != d - 1 {
                return None;
            }
        }

        let idx = self.count;
        if self.level_end[d] == self.level_start[d] {
            self.level_start[d] = idx;
        }
        self.level_end[d] = idx + 1;
        self.level_has_uninit[d] = true;
        self.level_local_dirty[d] = self.level_local_dirty[d].saturating_add(1);

        self.rid[idx] = desc.rid;
        self.parent[idx] = desc.parent;
        self.depth[idx] = desc.depth;
        self.local_pos[idx] = desc.pos;
        self.local_rot[idx] = desc.rot;
        self.local_scale[idx] = desc.scale;
        self.world_mat[idx] = IDENTITY_MAT4;
        self.dirty_epoch[idx] = self.epoch;
        self.computed_epoch[idx] = 0;
        self.count = idx + 1;
        Some(idx as u32)
    }

    /// Advance the frame epoch by 1, handling `u32::MAX` wrap by scheduling a clean full refresh.
    pub(crate) fn advance_epoch(&mut self) -> u32 {
        if self.epoch == u32::MAX {
            self.epoch = 1;
            for i in 0..self.count {
                self.dirty_epoch[i] = 1;
                self.computed_epoch[i] = 0;
            }
            for d in 0..MAX_DEPTH {
                if self.level_end[d] > self.level_start[d] {
                    self.level_has_uninit[d] = true;
                }
            }
        } else {
            self.epoch += 1;
        }
        self.epoch
    }

    /// Update a node's local transform and stamp `dirty_epoch` so only its subtree recomputes next pass.
    pub(crate) fn set_local_transform(
        &mut self,
        idx: usize,
        pos: [f32; 3],
        rot: [f32; 4],
        scale: [f32; 3],
    ) -> bool {
        if idx >= self.count {
            return false;
        }
        self.local_pos[idx] = pos;
        self.local_rot[idx] = rot;
        self.local_scale[idx] = scale;
        self.mark_dirty(idx)
    }

    /// Mark node `idx` dirty at the current epoch without altering its local transform.
    pub(crate) fn mark_dirty(&mut self, idx: usize) -> bool {
        if idx >= self.count {
            return false;
        }
        let d = usize::from(self.depth[idx]);
        if self.dirty_epoch[idx] < self.epoch {
            self.dirty_epoch[idx] = self.epoch;
            self.level_local_dirty[d] = self.level_local_dirty[d].saturating_add(1);
        }
        true
    }

    /// Read the computed world 4x4 matrix of node `idx`.
    #[allow(dead_code)]
    pub(crate) fn world_matrix(&self, idx: usize) -> Option<&[f32; 16]> {
        (idx < self.count).then(|| &self.world_mat[idx])
    }

    /// Read the runtime ID of node `idx`.
    #[allow(dead_code)]
    pub(crate) fn node_rid(&self, idx: usize) -> Option<u64> {
        (idx < self.count).then(|| self.rid[idx])
    }

    /// Read the effective `dirty_epoch` of node `idx`.
    #[allow(dead_code)]
    pub(crate) fn node_dirty_epoch(&self, idx: usize) -> Option<u32> {
        (idx < self.count).then(|| self.dirty_epoch[idx])
    }

    /// Compute effective dirty epoch for node `idx` given its parent's already-propagated `dirty_epoch`.
    #[inline]
    fn effective_dirty(&self, idx: usize) -> u32 {
        let own = self.dirty_epoch[idx];
        let p = self.parent[idx];
        if p == NO_PARENT { own } else { own.max(self.dirty_epoch[p as usize]) }
    }

    /// Update one shard slice `[lo..hi)` within a single depth level using 4-wide non-FMA batching.
    fn update_level_slice(&mut self, lo: usize, hi: usize) -> (u32, u32, u32) {
        let mut computed = 0u32;
        let mut skipped = 0u32;
        let mut batches4 = 0u32;

        let mut batch_idx = [0usize; 4];
        let mut batch_eff = [0u32; 4];
        let mut batch_len = 0usize;

        for i in lo..hi {
            let eff = self.effective_dirty(i);
            if self.computed_epoch[i] != 0 && eff <= self.computed_epoch[i] {
                skipped += 1;
                continue;
            }
            batch_idx[batch_len] = i;
            batch_eff[batch_len] = eff;
            batch_len += 1;
            if batch_len == 4 {
                self.flush_batch4(batch_idx, batch_eff);
                computed += 4;
                batches4 += 1;
                batch_len = 0;
            }
        }

        for lane in 0..batch_len {
            let i = batch_idx[lane];
            let p = self.parent[i];
            let parent_mat = if p == NO_PARENT { &IDENTITY_MAT4 } else { &self.world_mat[p as usize] };
            self.world_mat[i] =
                compose_world_scalar(parent_mat, self.local_pos[i], self.local_rot[i], self.local_scale[i]);
            self.dirty_epoch[i] = batch_eff[lane];
            self.computed_epoch[i] = batch_eff[lane];
            computed += 1;
        }

        (computed, skipped, batches4)
    }

    /// Execute one 4-wide `compose_world_batch4` call and commit the 4 world matrices and epochs.
    #[inline]
    fn flush_batch4(&mut self, idxs: [usize; 4], effs: [u32; 4]) {
        let mut parents = [IDENTITY_MAT4; 4];
        let mut pos = [[0.0_f32; 3]; 4];
        let mut rot = [IDENTITY_QUAT; 4];
        let mut scale = [UNIT_SCALE; 4];
        for lane in 0..4 {
            let i = idxs[lane];
            let p = self.parent[i];
            if p != NO_PARENT {
                parents[lane] = self.world_mat[p as usize];
            }
            pos[lane] = self.local_pos[i];
            rot[lane] = self.local_rot[i];
            scale[lane] = self.local_scale[i];
        }
        let worlds = compose_world_batch4(&parents, &pos, &rot, &scale);
        for lane in 0..4 {
            let i = idxs[lane];
            self.world_mat[i] = worlds[lane];
            self.dirty_epoch[i] = effs[lane];
            self.computed_epoch[i] = effs[lane];
        }
    }

    /// Update all dirty subtrees level-by-level across `shards` deterministic partitions (`1, 2, 4, 8`).
    /// Output matrices are guaranteed bit-identical across all shard counts.
    pub(crate) fn update_sharded(&mut self, shards: usize) -> UpdateReport {
        let shard_count = shards.max(1);
        let mut report = UpdateReport::default();
        let mut parent_level_computed = false;

        for d in 0..MAX_DEPTH {
            let start = self.level_start[d];
            let end = self.level_end[d];
            if start >= end {
                parent_level_computed = false;
                continue;
            }
            let level_len = end - start;
            if !parent_level_computed && self.level_local_dirty[d] == 0 && !self.level_has_uninit[d] {
                report.skipped += level_len as u32;
                report.levels_skipped += 1;
                parent_level_computed = false;
                continue;
            }

            let mut level_computed = 0u32;
            let active_shards = shard_count.min(level_len);
            let chunk = level_len.div_ceil(active_shards);
            for s in 0..active_shards {
                let lo = start + s * chunk;
                if lo >= end {
                    break;
                }
                let hi = (lo + chunk).min(end);
                let (c, sk, b4) = self.update_level_slice(lo, hi);
                level_computed += c;
                report.computed += c;
                report.skipped += sk;
                report.batches4 += b4;
            }

            self.level_local_dirty[d] = 0;
            self.level_has_uninit[d] = false;
            parent_level_computed = level_computed != 0;
        }

        report
    }

    /// Recompute every node from scratch with scalar reference math (used for shadow verification tests).
    #[allow(dead_code)]
    pub(crate) fn compute_scalar_reference(&self, out: &mut [[f32; 16]]) -> usize {
        let n = self.count.min(out.len());
        for i in 0..n {
            let p = self.parent[i];
            let parent_mat = if p == NO_PARENT { &IDENTITY_MAT4 } else { &out[p as usize] };
            out[i] =
                compose_world_scalar(parent_mat, self.local_pos[i], self.local_rot[i], self.local_scale[i]);
        }
        n
    }

    /// Compare published SoA world matrices against X4's native view-cache matrices (`mode=1` shadow verify).
    pub(crate) fn verify_against_native(&self, native_mats: &[[f32; 16]], tol: f32) -> VerifyReport {
        let common = self.count.min(native_mats.len());
        let mut mismatches = self.count.abs_diff(native_mats.len()) as u32;
        let mut worst = 0.0_f32;
        for (i, native) in native_mats.iter().enumerate().take(common) {
            let delta = max_abs_diff(&self.world_mat[i], native);
            if delta > worst {
                worst = delta;
            }
            if delta > tol || delta.is_nan() {
                mismatches = mismatches.saturating_add(1);
            }
        }
        VerifyReport { checked: common as u32, mismatches, max_abs_diff: worst }
    }
}
