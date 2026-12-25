//! Navigation octree sites, pinned functions and the layout of a captured builder part.
use x4::data::nav_octree::proposed::{function as octree, site as requests};
use x4::data::nav_octree_cache::proposed::{function as cache, site as worker};
use x4::data::object_nav_octree_builder::proposed::site as collector_site;
use x4::data::{
    component, container, docking_bay, nav_octree, nav_octree_builder, nav_octree_cache, positional, sector,
};
use x4::facts::{Function, Site};
use x4::{Address, Cell, data};

use super::types::{BUILD, EXISTING, GET, INVALIDATE, MAKE, PLACE, POP, POSE, REQUEST, Redirect, SITES};

/// The collector's bounding box in a builder (checked against the builder's fact in types.rs).
pub const BOUNDS_BYTES: usize = 0x30;
/// In a part: its own place in its component. READING of X4's answer for a part that rests (0x74ccb0).
const PART_AT_REST: usize = 0xf0;
/// A near call or jump with a four-byte displacement.
pub const INSTRUCTION: usize = 5;
/// Near call with a return address.
const CALL: u8 = 0xe8;
/// Tail jump without a return address.
const JUMP: u8 = 0xe9;

/// Some facts name only the instruction. Check any recorded target against the intercepted function.
const fn redirect(instruction: &Site, op: u8, kind: u8) -> Redirect {
    let target = match kind {
        POP => cache::POP.rva,
        BUILD => nav_octree_cache::function::BUILD.rva,
        MAKE => nav_octree_builder::proposed::function::MAKE.rva,
        REQUEST => cache::REQUEST.rva,
        INVALIDATE => octree::INVALIDATE.rva,
        GET => cache::LOOKUP.rva,
        EXISTING => cache::FIND_BY_ROOT.rva,
        POSE => component::proposed::rva::PUBLISHED_PART_POSE,
        PLACE => component::proposed::function::GET_WORLD_TRANSFORM.rva,
        _ => panic!("unknown octree redirect"),
    };
    assert!(instruction.target == 0 || instruction.target == target);
    Redirect { rva: instruction.rva, target, op, kind, pad: [0; 2] }
}

/// Stub indices are shared with the installation order, the status rows and the C tests.
const REDIRECTS: [Redirect; SITES] = [
    redirect(&worker::THREAD_CALL_POP_A, CALL, POP),
    redirect(&worker::THREAD_CALL_POP_B, CALL, POP),
    redirect(&nav_octree_cache::site::THREAD_CALL_BUILD, CALL, BUILD),
    redirect(&worker::BUILD_CALL_MAKE, CALL, MAKE),
    redirect(&requests::REQUEST_CALL_CACHE_REQUEST, CALL, REQUEST),
    redirect(&nav_octree::site::REQUEST_TAIL_REQUEST, JUMP, REQUEST),
    redirect(&worker::LOOKUP_CALL_REQUEST, CALL, REQUEST),
    redirect(&positional::site::DESTROY_CALL_NAV_OCTREE_INVALIDATE, CALL, INVALIDATE),
    redirect(&positional::site::TEARDOWN_FOR_DELETION_CALL_NAV_OCTREE_INVALIDATE, CALL, INVALIDATE),
    redirect(&positional::proposed::site::ATTENTION_CHANGE_CALL_NAV_OCTREE_INVALIDATE, CALL, INVALIDATE),
    redirect(&requests::REQUEST_TAIL_INVALIDATE, JUMP, INVALIDATE),
    redirect(&sector::proposed::site::DESTRUCTOR_CALL_INVALIDATE, CALL, INVALIDATE),
    redirect(&container::site::NAV_OCTREE_LOOKUP_WITH_TRIGGER_PARTS_CALL_CACHE_GET, CALL, GET),
    redirect(&docking_bay::site::CALL_OCTREE_LOOKUP_A, CALL, GET),
    redirect(&docking_bay::site::CALL_OCTREE_LOOKUP_B, CALL, GET),
    redirect(&positional::site::NAV_OCTREE_LOOKUP_WITHOUT_TRIGGER_PARTS_CALL_CACHE_GET, CALL, GET),
    redirect(&worker::BUILD_CALL_FIND_BY_ROOT, CALL, EXISTING),
    redirect(&collector_site::COLLECT_CALL_PART_POSE, CALL, POSE),
    redirect(&collector_site::COLLECT_CALL_CHILD_PLACE, CALL, PLACE),
];

/// One table for the gate and the C tests that build a synthetic image from it.
pub static PATCH_SITES: Cell<[Redirect; SITES]> = Cell::new(REDIRECTS);

/// Read a descriptor without keeping a reference across an image read.
pub fn site(index: usize) -> Redirect {
    PATCH_SITES.at(index)
}

/// Base-build return address of a call intercepted by the lookup or invalidation stub.
const fn return_rva(index: usize) -> u32 {
    assert!(REDIRECTS[index].op == CALL);
    REDIRECTS[index].rva + INSTRUCTION as u32
}

/// Four cache lookups, four invalidation calls and a zero for the tail jump with no return address.
pub static LOOK_RETURNS: Cell<[u32; 9]> = Cell::new([
    return_rva(12),
    return_rva(13),
    return_rva(14),
    return_rva(15),
    return_rva(7),
    return_rva(8),
    return_rva(9),
    return_rva(11),
    0,
]);

/// Every mode checks the worker loop and the cache operations in this order.
pub static BASE_PINS: [&Function; 5] = [
    &cache::THREAD_LOOP,
    &cache::POP,
    &cache::REQUEST,
    &nav_octree_cache::function::BUILD,
    &cache::SWAP_INVALIDATED,
];

/// Collection also verifies the builder, its helpers and the request and invalidation paths.
pub static SNAPSHOT_PINS: [&Function; 10] = [
    &data::object_nav_octree_builder::proposed::function::COLLECT,
    &data::component_registry::function::FIND_POSITIONAL_REF,
    &data::ptr_transform_vector::function::EMPLACE_REALLOCATE,
    &cache::LOOKUP,
    &octree::INVALIDATE,
    &octree::REQUEST,
    &positional::pin::DESTROY_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &positional::pin::TEARDOWN_FOR_DELETION_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &positional::proposed::pin::ATTENTION_CHANGE_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &sector::proposed::pin::DESTRUCTOR_INVALIDATE_BLOCK,
];

/// Publication control checks all lookup and invalidation paths, including shared snapshot pins.
pub static DEADLINE_PINS: [&Function; 13] = [
    &cache::LOOKUP,
    &octree::INVALIDATE,
    &octree::REQUEST,
    &container::function::NAV_OCTREE_LOOKUP_WITH_TRIGGER_PARTS,
    &positional::function::NAV_OCTREE_LOOKUP_WITHOUT_TRIGGER_PARTS,
    &nav_octree_builder::proposed::function::MAKE,
    &cache::FIND_BY_ROOT,
    &positional::pin::DESTROY_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &positional::pin::TEARDOWN_FOR_DELETION_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &positional::proposed::pin::ATTENTION_CHANGE_NAV_OCTREE_INVALIDATE_BLOCK_BYTES,
    &sector::proposed::pin::DESTRUCTOR_INVALIDATE_BLOCK,
    &docking_bay::proposed::pin::OCTREE_LOOKUP_BLOCK_A,
    &docking_bay::proposed::pin::OCTREE_LOOKUP_BLOCK_B,
];

/// A part's own place in its component, whether X4 moves the part or not (what X4 answers for a part that rests).
pub fn part_at_rest(part: Address) -> Address {
    part.offset(PART_AT_REST)
}

/// The append callback takes the entry and its embedded transform separately.
pub fn part_transform(entry: Address) -> Address {
    entry.offset(0x10)
}

/// Each cell in the octree's packed array occupies twelve bytes.
pub fn cell_count(bytes: usize) -> u64 {
    (bytes / 12) as u64
}

/// The collector's vtable entry used for snapshot replay.
pub fn collector_entry() -> Address {
    x4::image::address(x4::data::object_nav_octree_builder::proposed::site::VTABLE_COLLECT.rva)
}

/// Original collection method saved in the vtable before the gate arms.
pub fn collector() -> Address {
    x4::image::address(x4::data::object_nav_octree_builder::proposed::function::COLLECT.rva)
}

/// Resolve an object and take its reference.
pub fn object_lookup() -> Address {
    x4::image::address(x4::data::component_registry::function::FIND_POSITIONAL_REF.rva)
}

/// Grow the parts vector during replay.
pub fn append() -> Address {
    x4::image::address(x4::data::ptr_transform_vector::function::EMPLACE_REALLOCATE.rva)
}
