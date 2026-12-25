//! The settled pose restore and the cached parent keep (session/join/join_world/poses.h): after the steps T+1 and
//! T+2 the joiner puts the session's published pose back into each view of a low-attention (or, with
//! native_gate_join_gravp_settled, a settled) object, and the session's cached parents of ships at a low live
//! attention, taking and giving their references as the engine does. Every X4 read goes through the join's reader.
//! Kept C, reached by import: the restore's set (join_gravp_set) and the keep's list (join_gravd_keep) with their
//! capacities, every counter and switch (status rows and tests read them by name), and GRAVP's shape check.
use x4::Address;
use x4::c::*;
use x4::math::sqrtf;

use super::c_api::{self, Tables};
use super::radar_capture::{VIEW_POSE, VIEW_SLOTS, view_index};
use super::records::*;

/// Below this published attention a settled object is restored too (C's JOIN_GRAVP_SETTLED_KEEP).
pub const SETTLED_KEEP: u32 = 6;
/// The boundaries an extra (settled) entry is restored at (C's JOIN_GRAVP_SETTLED_STEPS).
pub const SETTLED_STEPS: u32 = 1;
/// The load publishes at T+1 and T+2; later publications are the engine's own (C's JOIN_GRAVP_LOAD_STEPS).
pub const LOAD_STEPS: u32 = 2;
/// SPEC: a one-shot cache specification (C's JOIN_SPEC_ONE_SHOT).
pub const SPEC_ONE_SHOT: u32 = 7;
/// A counted object's reference count (C's JOIN_REF_COUNT) ...
pub const REF_COUNT: usize = 0x40;
/// ... and its state word (C's JOIN_REF_STATE).
pub const REF_STATE: usize = 0x44;
/// A component's live parent (C's JOIN_KEEP_LIVE_PARENT).
pub const KEEP_LIVE_PARENT: usize = 0x70;
/// A view block's flags word (C's JOIN_KEEP_VIEW_WORD).
pub const KEEP_VIEW_WORD: usize = 0x3c;
/// The stride from one view's block to the next.
const VIEW_STRIDE: usize = 0x80;
/// A published pose's bytes.
const POSE: usize = 0x40;
/// A frame is 1/30 s: a specification run within this of T ran in T's frame.
const FRAME_WINDOW: f64 = 0.05;

/// One entry of the restore's set (C's join_gravp_settled): an object's view and the session's pose for it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravpSettled {
    /// The joiner's runtime ID of the object.
    pub runtime: u64,
    /// The view's slot.
    pub slot: u32,
    /// The slot is the engine's for good (the head's).
    pub dropped: u32,
    /// The session's pose (a record of the package).
    pub pose: usize,
    /// The view's cached parent at the end of the admission.
    pub parent: usize,
    /// The slot's first publication since the admission (the head's).
    pub own0: [u8; POSE],
    /// own0 holds it (the head's).
    pub seen: c_int,
    /// Restored at the first boundary only.
    pub extra: c_int,
    /// The first entry of the same object and slot.
    pub head: u32,
}

/// One entry of the cached parent keep (C's join_gravd_keep_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravdKeep {
    /// The ship's runtime ID.
    pub runtime: u64,
    /// The session's parent's runtime ID (0: none).
    pub want: u64,
    /// The ship's live parent at the admission.
    pub live: Address,
    /// The view's slot.
    pub slot: u32,
    /// The session's unpublished view word (VIEWK) ...
    pub word: u32,
    /// ... when there is one.
    pub has_word: u32,
    /// The entry is the engine's for good.
    pub dropped: u32,
}

/// The restore set's order: by object, then slot (C's join_gravp_set_cmp).
pub fn settled_order(x: &GravpSettled, y: &GravpSettled) -> i32 {
    (x.runtime, x.slot).cmp(&(y.runtime, y.slot)) as i32
}

/// C's binary search over `n` sorted records: the first index whose record is not `below`.
fn lower_bound(n: u32, below: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0u32, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if below(mid as usize) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as usize
}

/// A u64 counter of C's incremented by `n` (C's unsigned arithmetic).
fn add(counter: &CVar<u64>, n: u64) {
    counter.set(counter.get().wrapping_add(n));
}

/// The distance between two published positions (a pose's first three floats); NaN counts as far.
fn distance(own: &[u8], want: &[u8]) -> f32 {
    let lane = |p: &[u8], k: usize| f32::from_ne_bytes([p[4 * k], p[4 * k + 1], p[4 * k + 2], p[4 * k + 3]]);
    let (dx, dy, dz) =
        (lane(own, 0) - lane(want, 0), lane(own, 1) - lane(want, 1), lane(own, 2) - lane(want, 2));
    let d2 = dx * dx + dy * dy + dz * dz;
    if d2.is_nan() { f32::INFINITY } else { sqrtf(d2) }
}

/// The set sorted by (object, slot), each entry's head the first one of its object and slot.
pub fn set_heads() {
    if c_api::settled_count() > 1 {
        c_api::settled_sort();
    }
    let set = c_api::settled();
    for i in 0..set.len() {
        let same = i > 0 && set[i - 1].runtime == set[i].runtime && set[i - 1].slot == set[i].slot;
        set[i].head = if same { set[i - 1].head } else { i as u32 };
    }
}

/// Both of the object's published attention words (VIEWF) below `keep`; false for an unknown object.
fn attention_below(s: Tables, portable: u64, keep: u32) -> bool {
    let viewf = s.viewf();
    let lo = lower_bound(viewf.len() as u32, |mid| viewf[mid].portable < portable);
    if lo >= viewf.len() || viewf[lo].portable != portable {
        return false;
    }
    viewf[lo].attention[0] < keep && (viewf[lo].attention[1] & !VIEWF_INFLIGHT) < keep
}

/// The object's published attention below VIEWF_KEEP.
fn low_attention(s: Tables, portable: u64) -> bool {
    attention_below(s, portable, VIEWF_KEEP)
}

/// GRAVP record `i`'s object has two views, both present and equal (GRAVP sorted by (portable, rel)).
pub fn views_equal(s: Tables, i: u32) -> bool {
    let gravp = s.gravp();
    let i = i as usize;
    let a = &gravp[i];
    let b = if i + 1 < gravp.len() && gravp[i + 1].portable == a.portable {
        Some(&gravp[i + 1])
    } else if i > 0 && gravp[i - 1].portable == a.portable {
        Some(&gravp[i - 1])
    } else {
        None
    };
    b.is_some_and(|b| b.rel != a.rel && (a.flags & b.flags & GRAVP_PRESENT) != 0 && a.pose == b.pose)
}

/// The object's live attention at T (ATTN), u32::MAX without a record.
pub fn live_attention(s: Tables, portable: u64) -> u32 {
    let attn = s.attn();
    let lo = lower_bound(attn.len() as u32, |mid| attn[mid].portable < portable);
    if lo < attn.len() && attn[lo].portable == portable { attn[lo].level } else { u32::MAX }
}

/// The session had a publication of the object in progress at T: a one-shot specification run in T's frame
/// (SPEC sorted by portable ID and kind).
pub fn spec_in_progress(s: Tables, portable: u64) -> bool {
    let spec = s.spec();
    let lo = lower_bound(spec.len() as u32, |mid| {
        spec[mid].portable < portable || (spec[mid].portable == portable && spec[mid].kind < SPEC_ONE_SHOT)
    });
    if lo >= spec.len() || spec[lo].portable != portable || spec[lo].kind != SPEC_ONE_SHOT {
        return false;
    }
    let (now, last) = (f64::from_bits(s.game()), f64::from_bits(spec[lo].last));
    last > now - FRAME_WINDOW && last < now + FRAME_WINDOW
}

/// How the restore takes an object: 1 the whole window, 2 the first boundary only (extra), 0 not; and whether the
/// live attention classed it (stale). equal: the session's two views hold one pose. X4 publishes an object at a low
/// live attention no more: where its attention fell in the middle of a move the session keeps two different poses.
pub fn class(s: Tables, portable: u64, equal: bool) -> (c_int, bool) {
    let settled = c_api::gravp_settled_on.get() != 0;
    if settled && spec_in_progress(s, portable) {
        // the session completes it at T+1
        add(&c_api::gravp_progress, 1);
        return (0, false);
    }
    if low_attention(s, portable) {
        return (1, false);
    }
    if !settled {
        return (0, false);
    }
    let live = live_attention(s, portable);
    if live < VIEWF_KEEP {
        (1, true)
    } else if !equal {
        (0, false) // in flight
    } else if attention_below(s, portable, SETTLED_KEEP) {
        (2, false)
    } else if live < SETTLED_KEEP {
        (2, true)
    } else {
        (0, false)
    }
}

/// An entry of the set for the joiner's object `runtime` in `slot`, the session's pose at `pose`.
fn settled_entry(runtime: u64, slot: u32, pose: &[u8; POSE], low: bool) -> GravpSettled {
    GravpSettled {
        runtime,
        slot,
        dropped: 0,
        pose: pose.as_ptr() as usize,
        parent: 0,
        own0: [0; POSE],
        seen: 0,
        extra: c_int::from(!low),
        head: 0,
    }
}

/// The restore's set built at the admission from GRAVP (the current view's and the other's) and VIEWP (both
/// slots); the counters reset.
pub fn settled_build(s: Tables, mine: Tables) {
    let cur = view_index();
    c_api::settled_drop();
    for counter in [
        &c_api::gravp_restored,
        &c_api::gravp_checked,
        &c_api::gravp_gone,
        &c_api::gravp_moved,
        &c_api::gravp_moved_pose,
        &c_api::gravp_late,
        &c_api::gravp_settled_extra,
        &c_api::gravp_stale,
        &c_api::gravp_progress,
    ] {
        counter.set(0);
    }
    c_api::gravp_first_reset();
    let gravp = s.gravp();
    for (i, a) in gravp.iter().enumerate() {
        if (a.flags & GRAVP_PRESENT) == 0 || a.rel > 1 {
            continue;
        }
        let equal = low_attention(s, a.portable) || views_equal(s, i as u32);
        let (klass, stale) = class(s, a.portable, equal);
        if klass == 0 {
            continue;
        }
        let low = klass == 1;
        let runtime = c_api::runtime_of(mine, a.portable);
        if runtime != 0 && !c_api::settled_push(&settled_entry(runtime, cur ^ a.rel, &a.pose, low)) {
            set_heads();
            return;
        }
        if runtime != 0 && !low {
            add(&c_api::gravp_settled_extra, 1);
        }
        if runtime != 0 && stale {
            add(&c_api::gravp_stale, 1);
        }
    }
    // VIEWP: the other zone-held objects' settled poses, both slots
    for p in s.viewp() {
        let (klass, stale) = class(s, p.portable, true);
        if klass == 0 {
            continue;
        }
        let low = klass == 1;
        let runtime = c_api::runtime_of(mine, p.portable);
        if runtime != 0 && !low {
            add(&c_api::gravp_settled_extra, 2);
        }
        if runtime != 0 && stale {
            add(&c_api::gravp_stale, 2);
        }
        for slot in 0..2u32 {
            if runtime == 0 {
                break;
            }
            if !c_api::settled_push(&settled_entry(runtime, slot, &p.pose, low)) {
                set_heads();
                return;
            }
        }
    }
    set_heads();
}

/// One reference given back as the engine does. `Some(false)`: it is the last one and stays; `None`: the count does
/// not read.
pub fn ref_give(object: Address) -> Option<bool> {
    if object.is_null() {
        return None;
    }
    let count = object.offset(REF_COUNT);
    c_api::reader().read::<i32>(count)?;
    loop {
        let seen = count.load_plain::<i32>();
        if seen <= 1 {
            return Some(false);
        }
        if count.compare_exchange_i32(seen, seen - 1) == seen {
            return Some(true);
        }
    }
}

/// A view's cached parent set to `want`, references taken and given as the engine does (an old parent's last one
/// kept: join_parent_last); false when unread, equal or `want` unreadable.
pub fn view_parent_set(slot: Address, want: Address) -> bool {
    let reader = c_api::reader();
    let Some(have) = reader.read::<usize>(slot) else {
        return false;
    };
    if have == want.value() {
        return false;
    }
    if !want.is_null() {
        if reader.read::<i32>(want.offset(REF_COUNT)).is_none() {
            return false;
        }
        want.offset(REF_STATE).compare_exchange_i32(1, 2);
        want.offset(REF_COUNT).increment_i32();
    }
    slot.store_plain::<usize>(want.value());
    if ref_give(Address::new(have)) == Some(false) {
        add(&c_api::parent_last, 1);
    }
    true
}

/// The session's unpublished view word of the object's view `rel` (VIEWK sorted by component and view), when read.
fn viewk_word(s: Tables, portable: u64, rel: u32) -> Option<u32> {
    let viewk = s.viewk();
    let lo = lower_bound(viewk.len() as u32, |mid| {
        viewk[mid].portable < portable || (viewk[mid].portable == portable && viewk[mid].rel < rel)
    });
    let found =
        lo < viewk.len() && viewk[lo].portable == portable && viewk[lo].rel == rel && viewk[lo].flags == 0;
    found.then(|| viewk[lo].vflags)
}

/// The keep's list built at the admission: every mapped ship view of GRAVD at a low live attention whose
/// publication was not in progress at T, with the ship's live parent then.
pub fn gravd_keep_build(s: Tables, mine: Tables) {
    let cur = view_index();
    c_api::keep_drop();
    c_api::gravd_kept.set(0);
    c_api::gravd_keep_dropped.set(0);
    if c_api::gravp_settled_on.get() == 0 {
        return;
    }
    let reader = c_api::reader();
    for r in s.gravd() {
        if (r.flags & GRAVD_UNMAPPED) != 0 || r.rel > 1 || live_attention(s, r.portable) >= VIEWF_KEEP {
            continue;
        }
        if spec_in_progress(s, r.portable) {
            continue; // the session completes this publication at T+1: the engine's
        }
        let runtime = c_api::runtime_of(mine, r.portable);
        let object = c_api::object(runtime);
        if object.is_null() {
            continue;
        }
        let Some(live) = reader.read::<usize>(object.offset(KEEP_LIVE_PARENT)) else {
            continue;
        };
        let mut want = 0;
        if (r.flags & GRAVD_NONE) == 0 {
            want = c_api::runtime_of(mine, r.parent);
            if want == 0 {
                continue;
            }
        }
        let word = viewk_word(s, r.portable, r.rel);
        let e = GravdKeep {
            runtime,
            want,
            live: Address::new(live),
            slot: cur ^ r.rel,
            word: word.unwrap_or(0),
            has_word: u32::from(word.is_some()),
            dropped: 0,
        };
        if !c_api::keep_push(&e) {
            return;
        }
    }
}

/// After a step of the load's publications (T+1, T+2), before the poses' restore: each kept view's cached parent
/// put back where a publication changed it, unless the ship's live parent changed in that step.
pub fn gravd_keep_apply() {
    let reader = c_api::reader();
    for e in c_api::keep() {
        if e.dropped != 0 {
            continue;
        }
        let object = c_api::object(e.runtime);
        let want = if e.want != 0 { c_api::object(e.want) } else { Address::NULL };
        if object.is_null() || (e.want != 0 && want.is_null()) {
            e.dropped = 1;
            continue;
        }
        let Some(live) = reader.read::<usize>(object.offset(KEEP_LIVE_PARENT)) else {
            e.dropped = 1;
            continue;
        };
        if live != e.live.value() {
            // the ship changed its parent in this step: the engine's own
            e.dropped = 1;
            add(&c_api::gravd_keep_dropped, 1);
            continue;
        }
        let slot = object.offset(VIEW_SLOTS + e.slot as usize * VIEW_STRIDE);
        if reader.read::<usize>(slot).is_none_or(|have| have == want.value()) {
            continue;
        }
        if !view_parent_set(slot, want) {
            continue;
        }
        add(&c_api::gravd_kept, 1);
        if e.has_word != 0 {
            c_api::poke(slot.offset(KEEP_VIEW_WORD), &e.word.to_ne_bytes());
        }
    }
}

/// Each entry's view's cached parent at the end of the admission, after GRAVD wrote the ships' ones.
pub fn settled_parents() {
    let reader = c_api::reader();
    for e in c_api::settled() {
        let object = c_api::object(e.runtime);
        if object.is_null() {
            continue;
        }
        let slot = object.offset(VIEW_SLOTS + e.slot as usize * VIEW_STRIDE);
        if let Some(parent) = reader.read::<usize>(slot) {
            e.parent = parent;
        }
    }
}

/// The distance bucket of a slot's first publication: < 1 m, < 100 m, < 1 km, < 10 km, more.
fn first_bucket(d: f32) -> u32 {
    if d < 1.0 {
        0
    } else if d < 100.0 {
        1
    } else if d < 1000.0 {
        2
    } else if d < 10000.0 {
        3
    } else {
        4
    }
}

/// The restore after a boundary (join_gravp_step steps after T): each entry's view gets the session's pose back
/// while the slot is the load's; a slot the engine republished drops for good.
pub fn restore() {
    if (c_api::view_skip.get() & 4) != 0 {
        return;
    }
    let reader = c_api::reader();
    let step = c_api::gravp_step.get();
    let set = c_api::settled();
    // set[i] and its head set[h] (the same entry or an earlier one) in one pass
    #[allow(clippy::needless_range_loop)]
    for i in 0..set.len() {
        // h: the state of the object's slot
        let h = set[i].head as usize;
        if set[h].dropped != 0 || (set[i].extra != 0 && step > SETTLED_STEPS) {
            continue;
        }
        let object = c_api::object(set[i].runtime);
        if object.is_null() {
            add(&c_api::gravp_gone, 1);
            continue;
        }
        let view = object.offset(VIEW_SLOTS + set[i].slot as usize * VIEW_STRIDE);
        let Some(parent) = reader.read::<usize>(view) else {
            continue;
        };
        if parent != set[i].parent {
            // republished by the engine
            set[h].dropped = 1;
            add(&c_api::gravp_moved, 1);
            continue;
        }
        let Some(pose) = reader.read::<usize>(view.offset(VIEW_POSE)).filter(|&p| p != 0) else {
            continue;
        };
        let mut own = [0u8; POSE];
        if !reader.read_into(Address::new(pose), &mut own) {
            continue;
        }
        add(&c_api::gravp_checked, 1);
        let want = refer_slice(set[i].pose as *const u8, POSE);
        if own[..] == want[..] {
            continue; // the session's pose
        }
        if step > LOAD_STEPS {
            // after the load's frames: the engine's own
            set[h].dropped = 1;
            add(&c_api::gravp_late, 1);
            continue;
        }
        if set[h].seen == 0 {
            // the slot's first publication since the admission: the load's
            c_api::gravp_first_add(first_bucket(distance(&own, want)));
            set[h].own0 = own;
            set[h].seen = 1;
        } else if own != set[h].own0 {
            // the engine's own
            set[h].dropped = 1;
            add(&c_api::gravp_moved_pose, 1);
            continue;
        }
        if c_api::poke(Address::new(pose), want) != 0 {
            add(&c_api::gravp_restored, 1);
        }
    }
}
