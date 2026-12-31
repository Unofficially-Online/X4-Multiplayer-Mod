//! Part (b): direct z-translation comparator for `AnarkRenderEngine::vfunc29`'s `qsort` (`0x13af6bb`).
//!
//! X4's comparator `0x13af6e0` transforms `(0, 0, 0)` through each node's 4x4 matrix at `node + 0xc8` via
//! `vec3_transform` (`0x13bc080`, 12 calls to `0xae8730` per node = 24 calls per comparison) solely to read
//! the Z translation `m[3][2]` at `(node + 0xc8) + 0x38 = node + 0x100`, then compares `d = z_a - z_b`
//! against `0.0f` (`+1` if `d > 0.0`, `-1` if `d < 0.0`, `0` otherwise including `±0.0`, subnormal underflow
//! to `0.0`, and `NaN`).
//!
//! We hook the single `call qsort` at `0x13af6bb` (634655 `0x13af82b`), keeping X4's own `qsort`
//! (`0x1a111a0` / 634655 `0x1a11310`) so tie order stays identical, and substitute `fast_z_cmp` (mode `2`)
//! or `compare_z_cmp` (mode `1`, running both comparators on every pair and returning X4's result).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::ui_render_fast::{NODE_Z_OFFSET, function, site as facts};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image, os};

use super::{COMPARE, FAST, active_mode};

/// UCRT `qsort(base, count, elem_size, cmp)`.
type QsortFn = extern "C" fn(usize, usize, usize, usize);
/// `qsort` comparator `cmp(elem_a, elem_b) -> i32`.
type CmpFn = extern "C" fn(usize, usize) -> i32;

/// Patch site for `call qsort` at `0x13af6bb`.
static SITE: Site = Site::new();
/// Near jump stub page pointing to `qsort_hook` (kept across sessions).
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Cached address of X4's `qsort` (`0x1a111a0` / 634655 `0x1a11310`).
static ORIG_QSORT: AtomicUsize = AtomicUsize::new(0);
/// Cached address of X4's comparator `0x13af6e0` (634655 `0x13af850`).
static ORIG_CMP: AtomicUsize = AtomicUsize::new(0);

/// Total `qsort` calls reaching Part (b).
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Total comparator calls executed inside Part (b).
static CMPS: AtomicU64 = AtomicU64::new(0);
/// Pairwise sign differences against X4 in compare mode (must stay 0).
static DIFFS: AtomicU64 = AtomicU64::new(0);
/// Fallbacks to X4's original `qsort` arguments.
static FALLBACKS: AtomicU64 = AtomicU64::new(0);
/// Total nanoseconds spent inside Part (b)'s `qsort` calls.
static TOTAL_NS: AtomicU64 = AtomicU64::new(0);

/// Single-thread counter increment (no `lock xadd` overhead inside `qsort`'s inner loop).
#[inline(always)]
fn add_single_thread(counter: &AtomicU64, by: u64) {
    counter.store(counter.load(Relaxed).wrapping_add(by), Relaxed);
}

/// Exact bit-for-bit comparator matching `0x13af739..0x13af76c`:
/// `d = z_a - z_b`; `d > 0.0 => 1`, `d < 0.0 => -1`, else `0` (covering `+0.0`, `-0.0`, subnormal
/// differences rounding to `0.0`, and `NaN` where `comiss 0.0, d` sets `CF=1, ZF=1` so `setbe; dec` = `0`).
#[inline(always)]
fn compare_z(z_a: f32, z_b: f32) -> i32 {
    let d = z_a - z_b;
    if d > 0.0 {
        1
    } else if d < 0.0 {
        -1
    } else {
        0
    }
}

/// Read a render node's translation Z (`m[3][2]` at `node + 0x100`) through a `RenderObject*` slot.
#[inline(always)]
fn read_node_z(elem_ptr: usize) -> f32 {
    let node = Address::new(elem_ptr).load_plain::<Address>();
    node.offset(NODE_Z_OFFSET as usize).load_plain::<f32>()
}

/// Fast `qsort` comparator (mode `2`): reads `node + 0x100` directly for both elements.
extern "C" fn fast_z_cmp(elem_a: usize, elem_b: usize) -> i32 {
    add_single_thread(&CMPS, 1);
    compare_z(read_node_z(elem_a), read_node_z(elem_b))
}

/// Compare-mode `qsort` comparator (mode `1`): runs X4's comparator and ours, counts diffs, returns X4's.
extern "C" fn compare_z_cmp(elem_a: usize, elem_b: usize) -> i32 {
    add_single_thread(&CMPS, 1);
    let Some(orig_cmp) = Address::new(ORIG_CMP.load(Relaxed)).as_c_fn::<CmpFn>() else { return 0 };
    let x4_res = orig_cmp(elem_a, elem_b);
    let ours = compare_z(read_node_z(elem_a), read_node_z(elem_b));
    if ours != x4_res {
        DIFFS.fetch_add(1, Relaxed);
    }
    x4_res
}

/// Replacement called from `0x13af6bb` (`call qsort` inside `AnarkRenderEngine::vfunc29`).
extern "C" fn qsort_hook(base: usize, count: usize, elem_size: usize, cmp: usize) {
    let Some(orig_qsort) = Address::new(ORIG_QSORT.load(Relaxed)).as_c_fn::<QsortFn>() else { return };
    let mode = active_mode();
    if mode == 0 {
        orig_qsort(base, count, elem_size, cmp);
        return;
    }
    let start = os::now_ns();
    CALLS.fetch_add(1, Relaxed);
    if elem_size != size_of::<Address>() || cmp != ORIG_CMP.load(Relaxed) {
        FALLBACKS.fetch_add(1, Relaxed);
        orig_qsort(base, count, elem_size, cmp);
    } else if mode == FAST {
        let fast = Code::of::<CmpFn>(fast_z_cmp).address().value();
        orig_qsort(base, count, elem_size, fast);
    } else if mode == COMPARE {
        let check = Code::of::<CmpFn>(compare_z_cmp).address().value();
        orig_qsort(base, count, elem_size, check);
    } else {
        orig_qsort(base, count, elem_size, cmp);
    }
    TOTAL_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Install the `call qsort` hook at `0x13af6bb`; returns false if unmapped or refused.
pub(super) fn arm() -> bool {
    let mapped = image::mapped(facts::SORT_QSORT_CALL.rva)
        && image::mapped(function::CRT_QSORT.rva)
        && image::mapped(function::ANARK_Z_COMPARE.rva);
    if !mapped {
        return false;
    }
    ORIG_QSORT.store(image::address(function::CRT_QSORT.rva).value(), Relaxed);
    ORIG_CMP.store(image::address(function::ANARK_Z_COMPARE.rva).value(), Relaxed);

    SITE.aim_call(&facts::SORT_QSORT_CALL, c"ui_render_fast_b", None);
    let wrapper = Code::of::<QsortFn>(qsort_hook);
    let near = || Stub::near(&facts::SORT_QSORT_CALL, wrapper, |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));

    SITE.aim_call(&facts::SORT_QSORT_CALL, c"ui_render_fast_b", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// Restore `0x13af6bb` if installed.
pub(super) fn restore() -> bool {
    !SITE.installed() || SITE.restore()
}

/// Emit Part (b) counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("uir_b_n", CALLS.load(Relaxed));
    row.u64("uir_b_cmp", CMPS.load(Relaxed));
    row.u64("uir_b_diff", DIFFS.load(Relaxed));
    row.u64("uir_b_fb", FALLBACKS.load(Relaxed));
    row.u64("uir_b_ns", TOTAL_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comparator matches `0x13af6e0` for ordered pairs, `+0.0`/`-0.0`, subnormals, infinities, and `NaN`.
    #[test]
    fn compare_z_matches_x4_edge_cases() {
        assert_eq!(compare_z(2.5, 1.0), 1);
        assert_eq!(compare_z(1.0, 2.5), -1);
        assert_eq!(compare_z(1.0, 1.0), 0);

        // Signed zeros: (-0.0) - (+0.0) = -0.0 and (+0.0) - (-0.0) = +0.0 both give 0.
        assert_eq!(compare_z(-0.0, 0.0), 0);
        assert_eq!(compare_z(0.0, -0.0), 0);
        assert_eq!(compare_z(-0.0, -0.0), 0);

        // Distinct tiny subnormals remain ordered (non-zero difference).
        let tiny = f32::from_bits(1);
        assert_eq!(compare_z(tiny, 0.0), 1);
        assert_eq!(compare_z(0.0, tiny), -1);
        assert_eq!(compare_z(tiny, tiny), 0);

        // NaN and inf - inf: comiss sets CF=1, ZF=1 -> setbe=1 -> dec=0.
        assert_eq!(compare_z(f32::NAN, 0.0), 0);
        assert_eq!(compare_z(0.0, f32::NAN), 0);
        assert_eq!(compare_z(f32::NAN, f32::NAN), 0);
        assert_eq!(compare_z(f32::INFINITY, f32::INFINITY), 0);
        assert_eq!(compare_z(f32::NEG_INFINITY, f32::NEG_INFINITY), 0);

        // Ordered infinities.
        assert_eq!(compare_z(f32::INFINITY, 1.0), 1);
        assert_eq!(compare_z(f32::NEG_INFINITY, 1.0), -1);
    }
}
