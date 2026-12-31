//! Part (c): direct vtable checks in front of `__RTDynamicCast` (`0x19efb18`) at 7 hot Anark UI sites.
//!
//! All 7 call sites downcast `UI::XAnark::ReleasePresentationNode*` (`vfdelta = 0`, `isReference = 0`)
//! within a closed single-inheritance hierarchy (`offset = 0`, `mdisp = 0` for all 5 classes verified from
//! MSVC RTTI):
//! - `RenderObject` (`0x2bc0c18` / 634655 `0x2bc0d18`)
//! - `TextRenderObject` (`0x2bc0bb0` / 634655 `0x2bc0c90`, inherits `RenderObject`)
//! - `MaterialNode` (`0x2bc0bd8` / 634655 `0x2bc0cb8`)
//! - `TextureNode` (`0x2bc0b90` / 634655 `0x2bc0cd8`)
//! - `ReleasePresentationNode` (`0x2bc0c40` / 634655 `0x2bc0d40`, base)
//!
//! Any unknown vtable, non-zero `vfdelta`, or non-zero `isReference` falls back immediately to X4's
//! `__RTDynamicCast` (`0x19efb18` / 634655 `0x19efc88`) and increments `uir_c_fb`.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::ui_render_fast::{function, global, site as facts};
use x4::facts::Site as Fact;
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image, os};

use super::{COMPARE, FAST, active_mode};

/// MSVC `__RTDynamicCast(inptr, vfdelta, srcType, dstType, isReference) -> outptr`.
type CastFn = extern "C" fn(usize, i32, usize, usize, i32) -> usize;

/// Number of `RenderObject` cast sites.
const RO_SITES: usize = 5;
/// Total hooked `__RTDynamicCast` call sites (`5 RenderObject + 1 MaterialNode + 1 TextureNode`).
const SITE_COUNT: usize = RO_SITES + 2;
/// Clock sampling stride (time 1 in 64 casts and weight by 64 so `QPC` never dominates a 5 ns check).
const SAMPLE_SHIFT: u32 = 6;
/// Bitmask matching every `1 << SAMPLE_SHIFT` call.
const SAMPLE_MASK: u64 = (1u64 << SAMPLE_SHIFT) - 1;
/// Weight applied to each sampled cast duration.
const SAMPLE_WEIGHT: u64 = 1u64 << SAMPLE_SHIFT;

/// The 5 `RenderObject` cast call sites.
const RO_FACTS: [&Fact; RO_SITES] = [
    &facts::CAST_RO_VFUNC7,
    &facts::CAST_RO_VFUNC5,
    &facts::CAST_RO_VFUNC14,
    &facts::CAST_RO_VFUNC4,
    &facts::CAST_RO_VFUNC6,
];

/// Destination concrete class checked by each specialized hook.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    /// Cast to `UI::XAnark::RenderObject*` (`RenderObject` or `TextRenderObject`).
    RenderObject,
    /// Cast to `UI::XAnark::MaterialNode*`.
    MaterialNode,
    /// Cast to `UI::XAnark::TextureNode*`.
    TextureNode,
}

/// Resolved vtable addresses of the closed 5-class `ReleasePresentationNode` hierarchy.
#[derive(Clone, Copy)]
struct Vtables {
    /// `UI::XAnark::RenderObject`.
    render_object: usize,
    /// `UI::XAnark::TextRenderObject` (inherits `RenderObject`).
    text_render_object: usize,
    /// `UI::XAnark::MaterialNode`.
    material_node: usize,
    /// `UI::XAnark::TextureNode`.
    texture_node: usize,
    /// `UI::XAnark::ReleasePresentationNode` (base).
    base_node: usize,
}

/// Patch sites for all 7 `__RTDynamicCast` calls (`0..5` RenderObject, `5` MaterialNode, `6` TextureNode).
static SITES: [Site; SITE_COUNT] = [const { Site::new() }; SITE_COUNT];
/// Near jump stub for `cast_render_object` (shared across sites `0..5`).
static STUB_RO: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Near jump stub for `cast_material_node` (site `5`).
static STUB_MAT: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Near jump stub for `cast_texture_node` (site `6`).
static STUB_TEX: Cell<Option<Stub<4096>>> = Cell::new(None);

/// Cached address of X4's `__RTDynamicCast` (`0x19efb18` / 634655 `0x19efc88`).
static ORIG_CAST: AtomicUsize = AtomicUsize::new(0);
/// Cached `RenderObject` vtable address.
static VT_RENDER_OBJECT: AtomicUsize = AtomicUsize::new(0);
/// Cached `TextRenderObject` vtable address.
static VT_TEXT_RENDER_OBJECT: AtomicUsize = AtomicUsize::new(0);
/// Cached `MaterialNode` vtable address.
static VT_MATERIAL_NODE: AtomicUsize = AtomicUsize::new(0);
/// Cached `TextureNode` vtable address.
static VT_TEXTURE_NODE: AtomicUsize = AtomicUsize::new(0);
/// Cached `ReleasePresentationNode` vtable address.
static VT_BASE_NODE: AtomicUsize = AtomicUsize::new(0);

/// Total casts reaching Part (c).
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Compare-mode differences against `__RTDynamicCast` (must stay 0).
static DIFFS: AtomicU64 = AtomicU64::new(0);
/// Fallbacks to `__RTDynamicCast` (unknown vtable or non-zero `vfdelta`/`isReference`).
static FALLBACKS: AtomicU64 = AtomicU64::new(0);
/// Sampled total nanoseconds spent inside Part (c).
static TOTAL_NS: AtomicU64 = AtomicU64::new(0);

/// Single-thread counter increment returning the previous value (avoids `lock xadd` per cast).
#[inline(always)]
fn add_single_thread(counter: &AtomicU64, by: u64) -> u64 {
    let prev = counter.load(Relaxed);
    counter.store(prev.wrapping_add(by), Relaxed);
    prev
}

/// Load the 5 cached vtable addresses.
#[inline(always)]
fn cached_vtables() -> Vtables {
    Vtables {
        render_object: VT_RENDER_OBJECT.load(Relaxed),
        text_render_object: VT_TEXT_RENDER_OBJECT.load(Relaxed),
        material_node: VT_MATERIAL_NODE.load(Relaxed),
        texture_node: VT_TEXTURE_NODE.load(Relaxed),
        base_node: VT_BASE_NODE.load(Relaxed),
    }
}

/// Classify `vtable` against `target` within the closed 5-vtable hierarchy.
/// Returns `Some(true)` on match, `Some(false)` on known non-match, or `None` for unknown vtable.
#[inline(always)]
fn classify(vtable: usize, target: Target, vt: Vtables) -> Option<bool> {
    if vtable == 0 {
        return None;
    }
    match target {
        Target::RenderObject => {
            if vtable == vt.render_object || vtable == vt.text_render_object {
                Some(true)
            } else if vtable == vt.material_node || vtable == vt.texture_node || vtable == vt.base_node {
                Some(false)
            } else {
                None
            }
        }
        Target::MaterialNode => {
            if vtable == vt.material_node {
                Some(true)
            } else if vtable == vt.render_object
                || vtable == vt.text_render_object
                || vtable == vt.texture_node
                || vtable == vt.base_node
            {
                Some(false)
            } else {
                None
            }
        }
        Target::TextureNode => {
            if vtable == vt.texture_node {
                Some(true)
            } else if vtable == vt.render_object
                || vtable == vt.text_render_object
                || vtable == vt.material_node
                || vtable == vt.base_node
            {
                Some(false)
            } else {
                None
            }
        }
    }
}

/// Call X4's original `__RTDynamicCast`.
#[inline]
fn call_original(inptr: usize, vfdelta: i32, src_type: usize, dst_type: usize, is_ref: i32) -> usize {
    let Some(orig) = Address::new(ORIG_CAST.load(Relaxed)).as_c_fn::<CastFn>() else { return 0 };
    orig(inptr, vfdelta, src_type, dst_type, is_ref)
}

/// Shared fast/compare dispatch for all 3 specialized cast hooks.
#[inline(always)]
fn cast_dispatch(
    target: Target,
    inptr: usize,
    vfdelta: i32,
    src_type: usize,
    dst_type: usize,
    is_ref: i32,
) -> usize {
    let mode = active_mode();
    if mode == 0 {
        return call_original(inptr, vfdelta, src_type, dst_type, is_ref);
    }
    let seq = add_single_thread(&CALLS, 1);
    let sample = (seq & SAMPLE_MASK) == 0;
    let start = if sample { os::now_ns() } else { 0 };

    let fast_answer = if vfdelta != 0 || is_ref != 0 {
        None
    } else if inptr == 0 {
        Some(0)
    } else {
        let vtable = Address::new(inptr).load_plain::<usize>();
        classify(vtable, target, cached_vtables()).map(|matched| if matched { inptr } else { 0 })
    };

    let result = if mode == FAST {
        if let Some(ans) = fast_answer {
            ans
        } else {
            FALLBACKS.fetch_add(1, Relaxed);
            call_original(inptr, vfdelta, src_type, dst_type, is_ref)
        }
    } else if mode == COMPARE {
        let x4_res = call_original(inptr, vfdelta, src_type, dst_type, is_ref);
        match fast_answer {
            Some(ans) if ans != x4_res => {
                DIFFS.fetch_add(1, Relaxed);
            }
            None => {
                FALLBACKS.fetch_add(1, Relaxed);
            }
            _ => {}
        }
        x4_res
    } else {
        call_original(inptr, vfdelta, src_type, dst_type, is_ref)
    };

    if sample {
        let elapsed = os::now_ns().saturating_sub(start).saturating_mul(SAMPLE_WEIGHT);
        add_single_thread(&TOTAL_NS, elapsed);
    }
    result
}

/// Hook for the 5 `ReleasePresentationNode -> RenderObject` cast sites.
extern "C" fn cast_render_object(
    inptr: usize,
    vfdelta: i32,
    src_type: usize,
    dst_type: usize,
    is_ref: i32,
) -> usize {
    cast_dispatch(Target::RenderObject, inptr, vfdelta, src_type, dst_type, is_ref)
}

/// Hook for the `ReleasePresentationNode -> MaterialNode` cast site (`0xb3403d`).
extern "C" fn cast_material_node(
    inptr: usize,
    vfdelta: i32,
    src_type: usize,
    dst_type: usize,
    is_ref: i32,
) -> usize {
    cast_dispatch(Target::MaterialNode, inptr, vfdelta, src_type, dst_type, is_ref)
}

/// Hook for the `ReleasePresentationNode -> TextureNode` cast site (`0xb3425f`).
extern "C" fn cast_texture_node(
    inptr: usize,
    vfdelta: i32,
    src_type: usize,
    dst_type: usize,
    is_ref: i32,
) -> usize {
    cast_dispatch(Target::TextureNode, inptr, vfdelta, src_type, dst_type, is_ref)
}

/// Aim and install one single-site cast hook using its near jump stub.
fn arm_one(site: &Site, fact: &'static Fact, stub_cell: &Cell<Option<Stub<4096>>>, wrapper: Code) -> bool {
    site.aim_call(fact, c"ui_render_fast_c", None);
    let near = || Stub::near(fact, wrapper, |code| site.reaches(code));
    let Some(stub) = stub_cell.get().or_else(near) else { return false };
    stub_cell.set(Some(stub));
    site.aim_call(fact, c"ui_render_fast_c", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// Install all 7 `__RTDynamicCast` call sites, or roll back cleanly on any refusal.
pub(super) fn arm() -> bool {
    let vtable_rvas = [
        global::VTABLE_RENDER_OBJECT.rva,
        global::VTABLE_TEXT_RENDER_OBJECT.rva,
        global::VTABLE_MATERIAL_NODE.rva,
        global::VTABLE_TEXTURE_NODE.rva,
        global::VTABLE_RELEASE_PRESENTATION_NODE.rva,
    ];
    let mapped = image::mapped(function::RT_DYNAMIC_CAST.rva)
        && vtable_rvas.iter().all(|&rva| image::mapped(rva))
        && RO_FACTS.iter().all(|fact| image::mapped(fact.rva))
        && image::mapped(facts::CAST_MATERIAL_NODE.rva)
        && image::mapped(facts::CAST_TEXTURE_NODE.rva);
    if !mapped {
        return false;
    }

    ORIG_CAST.store(image::address(function::RT_DYNAMIC_CAST.rva).value(), Relaxed);
    VT_RENDER_OBJECT.store(image::address(global::VTABLE_RENDER_OBJECT.rva).value(), Relaxed);
    VT_TEXT_RENDER_OBJECT.store(image::address(global::VTABLE_TEXT_RENDER_OBJECT.rva).value(), Relaxed);
    VT_MATERIAL_NODE.store(image::address(global::VTABLE_MATERIAL_NODE.rva).value(), Relaxed);
    VT_TEXTURE_NODE.store(image::address(global::VTABLE_TEXTURE_NODE.rva).value(), Relaxed);
    VT_BASE_NODE.store(image::address(global::VTABLE_RELEASE_PRESENTATION_NODE.rva).value(), Relaxed);

    for (site, fact) in SITES[..RO_SITES].iter().zip(RO_FACTS) {
        site.aim_call(fact, c"ui_render_fast_c", None);
    }
    let ro_wrapper = Code::of::<CastFn>(cast_render_object);
    let ro_near =
        || Stub::near(RO_FACTS[0], ro_wrapper, |code| SITES[..RO_SITES].iter().all(|s| s.reaches(code)));
    let Some(ro_stub) = STUB_RO.get().or_else(ro_near) else { return false };
    STUB_RO.set(Some(ro_stub));

    for (site, fact) in SITES[..RO_SITES].iter().zip(RO_FACTS) {
        site.aim_call(fact, c"ui_render_fast_c", Some(ro_stub.code()));
        if !(site.reaches(ro_stub.code()) && site.install()) {
            let _ = restore();
            return false;
        }
    }

    let ok = arm_one(
        &SITES[RO_SITES],
        &facts::CAST_MATERIAL_NODE,
        &STUB_MAT,
        Code::of::<CastFn>(cast_material_node),
    ) && arm_one(
        &SITES[RO_SITES + 1],
        &facts::CAST_TEXTURE_NODE,
        &STUB_TEX,
        Code::of::<CastFn>(cast_texture_node),
    );
    if !ok {
        let _ = restore();
    }
    ok
}

/// Restore every installed Part (c) call site without short-circuiting.
pub(super) fn restore() -> bool {
    let mut ok = true;
    for site in &SITES {
        if site.installed() {
            ok &= site.restore();
        }
    }
    ok
}

/// Emit Part (c) counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("uir_c_n", CALLS.load(Relaxed));
    row.u64("uir_c_diff", DIFFS.load(Relaxed));
    row.u64("uir_c_fb", FALLBACKS.load(Relaxed));
    row.u64("uir_c_ns", TOTAL_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closed 5-vtable classification matches inheritance and falls back (`None`) on any unknown vtable.
    #[test]
    fn classify_matches_closed_hierarchy_and_falls_back_on_unknown() {
        let vt = Vtables {
            render_object: 0x1000,
            text_render_object: 0x2000,
            material_node: 0x3000,
            texture_node: 0x4000,
            base_node: 0x5000,
        };

        assert_eq!(classify(vt.render_object, Target::RenderObject, vt), Some(true));
        assert_eq!(classify(vt.text_render_object, Target::RenderObject, vt), Some(true));
        assert_eq!(classify(vt.material_node, Target::RenderObject, vt), Some(false));
        assert_eq!(classify(vt.texture_node, Target::RenderObject, vt), Some(false));
        assert_eq!(classify(vt.base_node, Target::RenderObject, vt), Some(false));
        assert_eq!(classify(0x9999, Target::RenderObject, vt), None);
        assert_eq!(classify(0, Target::RenderObject, vt), None);

        assert_eq!(classify(vt.material_node, Target::MaterialNode, vt), Some(true));
        assert_eq!(classify(vt.render_object, Target::MaterialNode, vt), Some(false));
        assert_eq!(classify(vt.text_render_object, Target::MaterialNode, vt), Some(false));
        assert_eq!(classify(vt.texture_node, Target::MaterialNode, vt), Some(false));
        assert_eq!(classify(vt.base_node, Target::MaterialNode, vt), Some(false));
        assert_eq!(classify(0x9999, Target::MaterialNode, vt), None);

        assert_eq!(classify(vt.texture_node, Target::TextureNode, vt), Some(true));
        assert_eq!(classify(vt.render_object, Target::TextureNode, vt), Some(false));
        assert_eq!(classify(vt.text_render_object, Target::TextureNode, vt), Some(false));
        assert_eq!(classify(vt.material_node, Target::TextureNode, vt), Some(false));
        assert_eq!(classify(vt.base_node, Target::TextureNode, vt), Some(false));
        assert_eq!(classify(0x9999, Target::TextureNode, vt), None);
    }
}
