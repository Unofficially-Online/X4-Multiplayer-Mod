//! Single canonical step-barrier commit (`apply_sorted`) and shadow verification (`verify_against_native`)
//! for OwnPath Design A. Commits private generation outputs in `(sector_id, group_id, rid)` order.

use core::cmp::Ordering;

use x4::{float, lockstep, math};

use super::snapshot::cmp_agent_key;
use super::solver::{FLAG_ARRIVED, FLAG_AVOIDED_OBSTACLE, FLAG_GROUP_SEPARATED, FLAG_VALID, PathResult};

/// Domain seed for combining one generation's canonical path results into a 64-bit digest.
const GEN_DIGEST_DOMAIN: u64 = 0x4f57_4e50_4745_4e31;

/// Summary counters returned by `apply_sorted` at the step barrier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ApplyStats {
    /// Total valid agent results committed to the published generation.
    pub(crate) applied: u32,
    /// Agents that reached their goal during this pass.
    pub(crate) arrived: u32,
    /// Agents whose steering deflected around a static obstacle.
    pub(crate) avoided: u32,
    /// Agents whose steering included formation/group peer separation.
    pub(crate) separated: u32,
    /// Canonical 64-bit digest across all committed results.
    pub(crate) digest: u64,
}

/// Native X4 pathing output sample captured for `mode=1` shadow verification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NativePathSample {
    /// Authoritative runtime ID of the agent.
    pub(crate) rid: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Native post-step world position `[x, y, z]` in meters.
    pub(crate) pos: [f64; 3],
    /// Native post-step velocity `[vx, vy, vz]` in m/s.
    pub(crate) vel: [f32; 3],
    /// Native target waypoint `[x, y, z]` in meters.
    pub(crate) waypoint: [f64; 3],
}

/// Position, velocity, and waypoint error tolerances for `verify_against_native`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VerifyTolerance {
    /// Maximum allowed Euclidean position delta in meters.
    pub(crate) max_pos_err: f64,
    /// Maximum allowed Euclidean velocity delta in m/s.
    pub(crate) max_vel_err: f64,
    /// Maximum allowed Euclidean waypoint delta in meters.
    pub(crate) max_wp_err: f64,
}

impl VerifyTolerance {
    /// Default shadow verification tolerances (0.25 m position, 0.50 m/s velocity, 2.0 m waypoint).
    pub(crate) const DEFAULT: Self = Self { max_pos_err: 0.25, max_vel_err: 0.50, max_wp_err: 2.0 };
}

/// Aggregate report produced by `verify_against_native` in shadow mode (`mode=1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VerifyReport {
    /// Number of agents paired and compared against native samples.
    pub(crate) compared: u32,
    /// Number of paired agents exceeding position, velocity, or waypoint tolerances.
    pub(crate) mismatches: u32,
    /// Computed agents with no matching native sample by `rid`.
    pub(crate) missing_native: u32,
    /// Native samples not present in the computed generation.
    pub(crate) extra_native: u32,
    /// Maximum observed position delta across paired agents, in millimeters.
    pub(crate) max_pos_err_mm: u64,
    /// Maximum observed velocity delta across paired agents, in millimeters per second.
    pub(crate) max_vel_err_mms: u64,
    /// First mismatched agent runtime ID (`0` when all matched).
    pub(crate) first_mismatch_rid: u64,
}

/// Compare two `PathResult` slots by canonical `(sector_id, group_id, rid)` order.
#[inline]
pub(crate) fn cmp_result(a: &PathResult, b: &PathResult) -> Ordering {
    cmp_agent_key(a.sector_id, a.group_id, a.rid, b.sector_id, b.group_id, b.rid)
}

/// Restore max-heap invariant on `slice[0..end]` by canonical `(sector_id, group_id, rid)`.
fn sift_down_results(slice: &mut [PathResult], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_result(&slice[largest], &slice[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_result(&slice[largest], &slice[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `results` in place into canonical `(sector_id, group_id, rid)` order using O(n log n) heapsort.
pub(crate) fn sort_results(results: &mut [PathResult]) {
    let n = results.len();
    if n <= 1 {
        return;
    }
    let mut already_sorted = true;
    for i in 1..n {
        if cmp_result(&results[i], &results[i - 1]) == Ordering::Less {
            already_sorted = false;
            break;
        }
    }
    if already_sorted {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_results(results, start, n);
    }
    for end in (1..n).rev() {
        results.swap(0, end);
        sift_down_results(results, 0, end);
    }
}

/// Single canonical step-barrier commit: sort `staged`, publish into `published`, and return generation stats.
pub(crate) fn apply_sorted(staged: &mut [PathResult], published: &mut [PathResult]) -> ApplyStats {
    sort_results(staged);
    let mut stats = ApplyStats { digest: lockstep::mix(GEN_DIGEST_DOMAIN), ..ApplyStats::default() };
    let limit = staged.len().min(published.len());
    let mut out_idx = 0usize;

    for res in &staged[..limit] {
        if (res.flags & FLAG_VALID) == 0 {
            continue;
        }
        published[out_idx] = *res;
        out_idx += 1;
        stats.applied += 1;
        if (res.flags & FLAG_ARRIVED) != 0 {
            stats.arrived += 1;
        }
        if (res.flags & FLAG_AVOIDED_OBSTACLE) != 0 {
            stats.avoided += 1;
        }
        if (res.flags & FLAG_GROUP_SEPARATED) != 0 {
            stats.separated += 1;
        }
        stats.digest = lockstep::mix(stats.digest ^ res.digest);
    }
    for slot in &mut published[out_idx..] {
        *slot = PathResult::EMPTY;
    }
    stats.digest = lockstep::mix(stats.digest ^ u64::from(stats.applied));
    stats
}

/// Euclidean distance between two 3D `f64` vectors using strictly non-FMA IEEE-754 operations.
#[inline]
fn dist3_f64(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    let d2 = dx * dx + dy * dy + dz * dz;
    if d2 > 0.0 && d2.is_finite() { math::sqrt(d2) } else { 0.0 }
}

/// Euclidean distance between two 3D `f32` vectors promoted explicitly to `f64`.
#[inline]
fn dist3_f32(a: [f32; 3], b: [f32; 3]) -> f64 {
    let dx = f64::from(a[0]) - f64::from(b[0]);
    let dy = f64::from(a[1]) - f64::from(b[1]);
    let dz = f64::from(a[2]) - f64::from(b[2]);
    let d2 = dx * dx + dy * dy + dz * dz;
    if d2 > 0.0 && d2.is_finite() { math::sqrt(d2) } else { 0.0 }
}

/// Convert a non-negative meter delta to saturated integer millimeters via C-exact conversion.
#[inline]
fn meters_to_mm(err: f64) -> u64 {
    if !err.is_finite() || err <= 0.0 {
        return 0;
    }
    let scaled = err * 1000.0;
    if scaled >= 9.0e15 { u64::MAX } else { float::to_u64_c(scaled) }
}

/// Locate a native sample matching `rid`, using binary search when `sorted_by_rid` holds.
#[inline]
fn find_native_by_rid(
    native: &[NativePathSample],
    rid: u64,
    sorted_by_rid: bool,
) -> Option<&NativePathSample> {
    if sorted_by_rid {
        let mut lo = 0usize;
        let mut hi = native.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match native[mid].rid.cmp(&rid) {
                Ordering::Equal => return Some(&native[mid]),
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
            }
        }
        None
    } else {
        native.iter().find(|s| s.rid == rid)
    }
}

/// Compare `computed` path results against `native` X4 pathing samples (`mode=1` shadow comparator).
pub(crate) fn verify_against_native(
    computed: &[PathResult],
    native: &[NativePathSample],
    tol: VerifyTolerance,
) -> VerifyReport {
    let mut report = VerifyReport::default();
    let mut sorted_by_rid = true;
    for i in 1..native.len() {
        if native[i].rid < native[i - 1].rid {
            sorted_by_rid = false;
            break;
        }
    }

    let mut matched_native = 0u32;
    for res in computed {
        if (res.flags & FLAG_VALID) == 0 {
            continue;
        }
        let Some(nat) = find_native_by_rid(native, res.rid, sorted_by_rid) else {
            report.missing_native = report.missing_native.saturating_add(1);
            if report.first_mismatch_rid == 0 {
                report.first_mismatch_rid = res.rid;
            }
            continue;
        };
        matched_native = matched_native.saturating_add(1);
        report.compared = report.compared.saturating_add(1);

        let pos_err = dist3_f64(res.next_pos, nat.pos);
        let vel_err = dist3_f32(res.steer_vel, nat.vel);
        let wp_err = dist3_f64(res.waypoint, nat.waypoint);

        let pos_mm = meters_to_mm(pos_err);
        let vel_mms = meters_to_mm(vel_err);
        if pos_mm > report.max_pos_err_mm {
            report.max_pos_err_mm = pos_mm;
        }
        if vel_mms > report.max_vel_err_mms {
            report.max_vel_err_mms = vel_mms;
        }

        let sector_bad = res.sector_id != nat.sector_id;
        let out_of_tol = sector_bad
            || !pos_err.is_finite()
            || !vel_err.is_finite()
            || !wp_err.is_finite()
            || pos_err > tol.max_pos_err
            || vel_err > tol.max_vel_err
            || wp_err > tol.max_wp_err;
        if out_of_tol {
            report.mismatches = report.mismatches.saturating_add(1);
            if report.first_mismatch_rid == 0 {
                report.first_mismatch_rid = res.rid;
            }
        }
    }

    let native_count = native.len().min(u32::MAX as usize) as u32;
    report.extra_native = native_count.saturating_sub(matched_native);
    report
}
