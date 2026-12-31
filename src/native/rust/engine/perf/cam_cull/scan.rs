//! Exact live container bucket scanner and virtual dispatch helpers for `perf::cam_cull`.
//!
//! Matches X4's component container layout (`+0xa8` CHILDREN / `+0xa0` ATTACHMENTS):
//! - `container + 0x08`: `buckets_begin` (`*const Bucket`)
//! - `container + 0x10`: `buckets_end` (`*const Bucket`)
//! - `container + 0x20`: `total_count` (`u32`)
//! - Each `Bucket` (`0x20` bytes): `{ vec_begin: *const usize, vec_end: *const usize, ... }`.
//! Scanning in bucket-major, index-minor order reproduces X4's exact iterator pointer set and order.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::cam_cull::{
    COMP_ATTACHMENTS_OFFSET, COMP_CHILDREN_OFFSET, COMP_STATE_OFFSET, VSLOT_CAN_HAVE_OCTREE, VSLOT_IS_CLASS,
    VSLOT_IS_CLASS_REAL, VSLOT_QUEUE_CULLED, VSLOT_QUEUE_DISTANT, VSLOT_QUEUE_VISIBLE,
};
use x4::data::component;
use x4::facts::Function;
use x4::{Address, image};

use super::cache::MAX_ENTRIES;

/// Common ABI of `vfunc693` (QueueVisible), `vfunc694` (QueueDistant), and `vfunc695` (QueueCulled).
pub(super) type RenderWalkFn = extern "C" fn(usize, usize, u8, f32, f32, usize);
/// `Component::IsClassOrSubClass` (`vtable[+0x11e0]`) and `IsClassReal` (`vtable[+0x11e8]`).
type IsClassFn = extern "C" fn(usize, i32) -> u8;
/// `Object::CanHaveOctree` (`vtable[+0x1bf0]`).
type OctreeFn = extern "C" fn(usize) -> u8;

/// Container field offsets.
const BUCKETS_BEGIN: usize = 0x08;
/// Container `buckets_end` pointer offset.
const BUCKETS_END: usize = 0x10;
/// Container total element count (`u32`) offset.
const CONTAINER_COUNT: usize = 0x20;
/// Byte stride of one container bucket (`{ begin, end, cap, pad }`).
const BUCKET_STRIDE: usize = 0x20;
/// Bit shift for packing a loop tag into the top byte of a 64-bit entry (x64 user pointers use `< 48` bits).
pub(super) const TAG_SHIFT: u32 = 56;
/// Mask extracting the 56-bit component pointer from a packed `u64` entry.
pub(super) const PTR_MASK: u64 = (1u64 << TAG_SHIFT) - 1;

/// Pack a loop tag (`0..=255`) and component pointer into one `u64`.
#[inline(always)]
pub(super) const fn pack_tagged(tag: u8, ptr: usize) -> u64 {
    ((tag as u64) << TAG_SHIFT) | ((ptr as u64) & PTR_MASK)
}

/// Unpack `(tag, ptr)` from a packed `u64`.
#[inline(always)]
pub(super) const fn unpack_tagged(entry: u64) -> (u8, usize) {
    ((entry >> TAG_SHIFT) as u8, (entry & PTR_MASK) as usize)
}

/// Read `Component::RUNTIME_ID` (`*(u64*)(comp + 0x08)`).
#[inline(always)]
pub(super) fn runtime_id(comp: Address) -> u64 {
    comp.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Read `Component` operational state (`*(u32*)(comp + 0x68)`): `0` operational, `1` wreck, `2` building.
#[inline(always)]
pub(super) fn is_operational(comp: Address) -> bool {
    comp.offset(COMP_STATE_OFFSET as usize).load_plain::<u32>() == 0
}

/// Read `this + 0xa8` (`CHILDREN` container pointer).
#[inline(always)]
pub(super) fn children_container(comp: Address) -> Address {
    comp.offset(COMP_CHILDREN_OFFSET as usize).load_plain::<Address>()
}

/// Read `this + 0xa0` (`ATTACHMENTS` container pointer).
#[inline(always)]
pub(super) fn attachments_container(comp: Address) -> Address {
    comp.offset(COMP_ATTACHMENTS_OFFSET as usize).load_plain::<Address>()
}

/// Call `comp->vtable[+0x11e0](comp, class_id) != 0` (`IsClassOrSubClass`, used by container iterators).
#[inline(always)]
pub(super) fn is_class(comp: Address, class_id: i32) -> bool {
    let vtable = comp.load_plain::<Address>();
    let Some(func) = vtable.offset(VSLOT_IS_CLASS as usize).load_plain::<Address>().as_c_fn::<IsClassFn>()
    else {
        return false;
    };
    func(comp.value(), class_id) != 0
}

/// Call `comp->vtable[+0x11e8](comp, class_id) != 0` (`IsClassReal`, used by `OctreeChecker` & `Ship`).
#[inline(always)]
pub(super) fn is_class_real(comp: Address, class_id: i32) -> bool {
    let vtable = comp.load_plain::<Address>();
    let Some(func) =
        vtable.offset(VSLOT_IS_CLASS_REAL as usize).load_plain::<Address>().as_c_fn::<IsClassFn>()
    else {
        return false;
    };
    func(comp.value(), class_id) != 0
}

/// Call `comp->vtable[+0x1bf0](comp) == 1` (`Object::CanHaveOctree`, used by `Zone::vfunc694` Loop 7).
#[inline(always)]
pub(super) fn can_have_octree(comp: Address) -> bool {
    let vtable = comp.load_plain::<Address>();
    let Some(func) =
        vtable.offset(VSLOT_CAN_HAVE_OCTREE as usize).load_plain::<Address>().as_c_fn::<OctreeFn>()
    else {
        return false;
    };
    func(comp.value()) == 1
}

/// Invoke `obj->vfunc693` (`QueueVisible`, `+0x15a8`).
#[inline(always)]
pub(super) fn call_vfunc693(
    obj: Address,
    view: usize,
    with_children: u8,
    detail: f32,
    scale: f32,
    extra: usize,
) {
    let vtable = obj.load_plain::<Address>();
    if let Some(func) =
        vtable.offset(VSLOT_QUEUE_VISIBLE as usize).load_plain::<Address>().as_c_fn::<RenderWalkFn>()
    {
        func(obj.value(), view, with_children, detail, scale, extra);
    }
}

/// Invoke `obj->vfunc694` (`QueueDistant`, `+0x15b0`).
#[inline(always)]
pub(super) fn call_vfunc694(
    obj: Address,
    view: usize,
    with_children: u8,
    detail: f32,
    scale: f32,
    extra: usize,
) {
    let vtable = obj.load_plain::<Address>();
    if let Some(func) =
        vtable.offset(VSLOT_QUEUE_DISTANT as usize).load_plain::<Address>().as_c_fn::<RenderWalkFn>()
    {
        func(obj.value(), view, with_children, detail, scale, extra);
    }
}

/// Invoke `obj->vfunc695` (`QueueCulled`, `+0x15b8`).
#[inline(always)]
pub(super) fn call_vfunc695(
    obj: Address,
    view: usize,
    with_children: u8,
    detail: f32,
    scale: f32,
    extra: usize,
) {
    let vtable = obj.load_plain::<Address>();
    if let Some(func) =
        vtable.offset(VSLOT_QUEUE_CULLED as usize).load_plain::<Address>().as_c_fn::<RenderWalkFn>()
    {
        func(obj.value(), view, with_children, detail, scale, extra);
    }
}

/// The words of X4's iterator: the bucket first (0: the end), then the last one, the place in the bucket at `+0x10`.
const ITER_WORDS: usize = 5;
/// The place in the bucket.
const ITER_INDEX: usize = 0x10;
/// The states X4's walks ask for: a bit for each, 0 alone (at work).
const ITER_STATES: u8 = 1;
/// `start(out, container + 8, 0, states)`.
type StartInFn = extern "C" fn(usize, usize, usize, usize) -> usize;
/// `start(parent, out)`.
type StartAtFn = extern "C" fn(usize, usize) -> usize;
/// `next(out)`.
type NextFn = extern "C" fn(usize) -> usize;

/// Lists held against X4's own walk (`=1`).
static HELD: AtomicU64 = AtomicU64::new(0);
/// Lists that could not be: X4's iterator is not known on this build, or there were too many children.
static NOT_HELD: AtomicU64 = AtomicU64::new(0);

/// What an iterator of X4's starts from.
pub(super) enum WalkFrom {
    /// The parent's container of children.
    Children,
    /// The parent.
    Parent,
}

/// One of X4's walks over a parent's children, by the iterator its drawing function itself uses.
pub(super) struct X4Walk {
    /// What the start takes.
    pub(super) from: WalkFrom,
    /// The first child.
    pub(super) start: Function,
    /// The next one.
    pub(super) next: Function,
}

impl X4Walk {
    /// Append what X4's walk meets, in its order; false when it does not fit.
    fn append(&self, parent: Address, tag: u8, out: &mut [u64; MAX_ENTRIES], used: &mut usize) -> bool {
        let mut words = [0u64; ITER_WORDS];
        let at = core::ptr::from_mut(&mut words) as usize;
        let states = ITER_STATES;
        match self.from {
            WalkFrom::Children => {
                let children = children_container(parent);
                if children.is_null() {
                    return true;
                }
                let states = core::ptr::from_ref(&states) as usize;
                self.start.as_c_fn::<StartInFn>()(at, children.offset(BUCKETS_BEGIN).value(), 0, states);
            }
            WalkFrom::Parent => {
                self.start.as_c_fn::<StartAtFn>()(parent.value(), at);
            }
        }
        let (iter, next) = (Address::new(at), self.next.as_c_fn::<NextFn>());
        loop {
            let bucket = iter.load_plain::<Address>();
            if bucket.is_null() {
                return true;
            }
            if *used >= MAX_ENTRIES {
                return false;
            }
            let index = iter.offset(ITER_INDEX).load_plain::<u32>() as usize;
            let child = bucket.load_plain::<Address>().offset(index * size_of::<usize>());
            out[*used] = pack_tagged(tag, child.load_plain::<usize>());
            *used += 1;
            next(at);
        }
    }
}

/// The children X4's own `walks` of `parent` meet, one walk after the other, each with its number as the tag. X4's
/// iterators leave out what is not at work themselves. None: not known.
pub(super) fn x4_list(walks: &[X4Walk], parent: Address, out: &mut [u64; MAX_ENTRIES]) -> Option<usize> {
    let mut used = 0;
    let known = walks.iter().all(|walk| image::mapped(walk.start.rva) && image::mapped(walk.next.rva));
    let whole =
        known && walks.iter().enumerate().all(|(tag, walk)| walk.append(parent, tag as u8, out, &mut used));
    let count = if whole { &HELD } else { &NOT_HELD };
    count.fetch_add(1, Relaxed);
    whole.then_some(used)
}

/// Whether X4's own walk over the attachments of `parent` that begins with `start` meets anything. None: not known.
pub(super) fn x4_has_attachment(start: &Function, parent: Address) -> Option<bool> {
    let known = image::mapped(start.rva);
    let count = if known { &HELD } else { &NOT_HELD };
    count.fetch_add(1, Relaxed);
    let attachments = attachments_container(parent);
    if !known || attachments.is_null() {
        return known.then_some(false);
    }
    let mut words = [0u64; ITER_WORDS];
    let at = core::ptr::from_mut(&mut words) as usize;
    start.as_c_fn::<StartInFn>()(at, attachments.offset(BUCKETS_BEGIN).value(), 0, 0);
    Some(Address::new(at).load_plain::<usize>() != 0)
}

/// Lists held against X4's own walks, and those that could not be.
pub(super) fn held() -> (u64, u64) {
    (HELD.load(Relaxed), NOT_HELD.load(Relaxed))
}

/// Scan `container` from `start_bucket` (requiring `total_count > 0` and `num_buckets >= min_buckets`),
/// passing `pack_tagged(tag, child)` to `push` for each matching child; returns `false` if `push` fails.
pub(super) fn scan_class_sink(
    container: Address,
    start_bucket: usize,
    min_buckets: usize,
    class_id: i32,
    tag: u8,
    push: &mut impl FnMut(u64) -> bool,
) -> bool {
    if container.is_null() {
        return true;
    }
    if container.offset(CONTAINER_COUNT).load_plain::<u32>() == 0 {
        return true;
    }
    let b_begin = container.offset(BUCKETS_BEGIN).load_plain::<Address>();
    let b_end = container.offset(BUCKETS_END).load_plain::<Address>();
    if b_begin.is_null() || b_end.value() <= b_begin.value() {
        return true;
    }
    let num_buckets = (b_end.value() - b_begin.value()) / BUCKET_STRIDE;
    if num_buckets < min_buckets || start_bucket >= num_buckets {
        return true;
    }
    for b in start_bucket..num_buckets {
        let bucket = b_begin.offset(b * BUCKET_STRIDE);
        let v_begin = bucket.load_plain::<Address>();
        let v_end = bucket.offset(8).load_plain::<Address>();
        if v_begin.is_null() || v_end.value() <= v_begin.value() {
            continue;
        }
        let count = (v_end.value() - v_begin.value()) / size_of::<usize>();
        for i in 0..count {
            let child = v_begin.offset(i * size_of::<usize>()).load_plain::<Address>();
            if child.is_null() {
                continue;
            }
            if is_class(child, class_id) && !push(pack_tagged(tag, child.value())) {
                return false;
            }
        }
    }
    true
}

/// Whether `parent` holds `child` now. Of the child nothing is read: only its address is looked for.
#[cold]
#[inline(never)]
pub(super) fn holds(parent: Address, child: usize) -> bool {
    let container = children_container(parent);
    if container.is_null() || container.offset(CONTAINER_COUNT).load_plain::<u32>() == 0 {
        return false;
    }
    let words = |begin: Address, end: Address, stride: usize| {
        let bytes = if begin.is_null() { 0 } else { end.value().saturating_sub(begin.value()) };
        (0..bytes / stride).map(move |i| begin.offset(i * stride))
    };
    let begin = container.offset(BUCKETS_BEGIN).load_plain::<Address>();
    let end = container.offset(BUCKETS_END).load_plain::<Address>();
    words(begin, end, BUCKET_STRIDE).any(|bucket| {
        let (first, last) = (bucket.load_plain::<Address>(), bucket.offset(8).load_plain::<Address>());
        words(first, last, size_of::<usize>()).any(|at| at.load_plain::<usize>() == child)
    })
}

/// Scan `container` from `start_bucket` (requiring at least `min_buckets` buckets and `total_count > 0`),
/// appending `pack_tagged(tag, child)` into `out[*used..]` for every child matching `is_class(class_id)`.
/// Returns `false` if `out` would overflow `MAX_ENTRIES`.
pub(super) fn scan_class_into(
    container: Address,
    start_bucket: usize,
    min_buckets: usize,
    class_id: i32,
    tag: u8,
    out: &mut [u64; MAX_ENTRIES],
    used: &mut usize,
) -> bool {
    scan_class_sink(container, start_bucket, min_buckets, class_id, tag, &mut |entry| {
        if *used >= MAX_ENTRIES {
            return false;
        }
        out[*used] = entry;
        *used += 1;
        true
    })
}

/// Return `true` iff `container` has at least one non-null child matching `is_class(class_id)` in buckets
/// `>= start_bucket` (requiring `total_count > 0` and `num_buckets >= min_buckets`).
pub(super) fn container_has_class(
    container: Address,
    start_bucket: usize,
    min_buckets: usize,
    class_id: i32,
) -> bool {
    if container.is_null() {
        return false;
    }
    if container.offset(CONTAINER_COUNT).load_plain::<u32>() == 0 {
        return false;
    }
    let b_begin = container.offset(BUCKETS_BEGIN).load_plain::<Address>();
    let b_end = container.offset(BUCKETS_END).load_plain::<Address>();
    if b_begin.is_null() || b_end.value() <= b_begin.value() {
        return false;
    }
    let num_buckets = (b_end.value() - b_begin.value()) / BUCKET_STRIDE;
    if num_buckets < min_buckets || start_bucket >= num_buckets {
        return false;
    }
    for b in start_bucket..num_buckets {
        let bucket = b_begin.offset(b * BUCKET_STRIDE);
        let v_begin = bucket.load_plain::<Address>();
        let v_end = bucket.offset(8).load_plain::<Address>();
        if v_begin.is_null() || v_end.value() <= v_begin.value() {
            continue;
        }
        let count = (v_end.value() - v_begin.value()) / size_of::<usize>();
        for i in 0..count {
            let child = v_begin.offset(i * size_of::<usize>()).load_plain::<Address>();
            if !child.is_null() && is_class(child, class_id) {
                return true;
            }
        }
    }
    false
}
