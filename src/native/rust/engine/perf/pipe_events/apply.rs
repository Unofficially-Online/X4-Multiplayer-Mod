//! The merged calls run through X4's own routines on the main thread. A source or a listener is taken only when
//! X4's ID map still answers its runtime ID with the same object.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{universe_id, universe_id_map};
use x4::{Address, Row, gate, guard, image, lockstep, os, tls};

use crate::determinism::random::move_rng::c_api::world_identity_key;

use super::queue::{self, Call, Kind};
use super::sites::{self, Cancel, Defer, Post, Raw, Site};

/// X4's per-thread game time.
const GAME_TIME: usize = 0x300;
/// PostEvent delivers an immediate post at once when it is due before now + this.
const DUE_NOW: f64 = 0.0001;
/// The source's own pending queue (a tree: root +8, begin +0x20, count +0x28; node time +0x20, event +0x28).
const QUEUE: usize = 0x20;
/// An event's handle on its source.
const EVENT_HANDLE: usize = 0x10;
/// The random words of the calls run here ("PEVCALLS").
const DOMAIN: u64 = 0x5045_5643_414c_4c53;
/// The weak handle of a source (virtual function at this byte offset); its state at +0xc, 3 = being destroyed.
const HANDLE_VFUNC: usize = 0x11a8;

/// Calls run at an apply point.
static APPLIED: AtomicU64 = AtomicU64::new(0);
/// Of them at a lane's.
static LANES: AtomicU64 = AtomicU64::new(0);
/// Calls that went through the entry form one by one (proof drive 1).
static THROUGH: AtomicU64 = AtomicU64::new(0);
/// Calls dropped: the source had gone.
static DEAD_SOURCE: AtomicU64 = AtomicU64::new(0);
/// Calls dropped: the listener had gone.
static DEAD_LISTENER: AtomicU64 = AtomicU64::new(0);
/// Objects without a runtime ID, taken by pointer (must stay 0).
static NO_ID: AtomicU64 = AtomicU64::new(0);
/// Releases X4 had already taken.
static RELEASED: AtomicU64 = AtomicU64::new(0);
/// Calls whose listeners drew random numbers.
static DREW: AtomicU64 = AtomicU64::new(0);
/// Time applying.
static NS: AtomicU64 = AtomicU64::new(0);
/// Verify: posts not in their source's queue.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Verify: posts checked.
static CHECKED: AtomicU64 = AtomicU64::new(0);

/// A word of X4's memory.
fn word(at: usize, offset: usize) -> Option<usize> {
    Address::new(at).offset(offset).read::<usize>()
}

/// The virtual function at byte offset `slot` of `object`.
fn vfunc(object: usize, slot: usize) -> Option<Raw> {
    word(object, 0).and_then(|table| word(table, slot)).and_then(|at| Address::new(at).as_c_fn::<Raw>())
}

/// The object X4's ID map holds for a runtime ID, 0 when none.
pub(super) fn find(id: u64) -> usize {
    let map = image::load_global(&universe_id::global::MAP);
    if map.is_null() {
        return 0;
    }
    universe_id_map::function::FIND.as_c_fn::<Raw>()(map.value(), id as usize, 0, 0)
}

/// `object` still answers to the ID it had when the call was recorded.
fn alive(object: usize, id: u64) -> bool {
    if id == 0 {
        NO_ID.fetch_add(1, Relaxed);
        return object != 0;
    }
    find(id) == object
}

/// The type of an event X4 has just handed us (live: plain reads), its second virtual function.
pub(super) fn event_type(event: usize) -> u32 {
    let table = Address::new(event).load_plain::<Address>();
    let get = table.offset(8).load_plain::<Address>().as_c_fn::<Raw>();
    get.map_or(u32::MAX, |get| get(event, 0, 0, 0) as u32)
}

/// Delete an event nobody will deliver, as PostEvent does for a dead source: no handle, the deleting destructor.
fn delete_event(event: usize) {
    if event == 0 {
        return;
    }
    Address::new(event).offset(EVENT_HANDLE).store_plain::<usize>(0);
    if let Some(delete) = vfunc(event, 0) {
        delete(event, 1, 0, 0);
    }
}

/// The kinds that name a listener.
const fn names_listener(kind: Kind) -> bool {
    matches!(kind, Kind::Add | Kind::Remove | Kind::Drop | Kind::ScriptAdd)
}

/// `listener` into the source's own list of a type, made when there is none (outside every scope).
pub(super) fn add(source: usize, kind: usize, listener: usize) -> usize {
    let list = sites::original::<Raw>(Site::List)(source, kind, 1, 0);
    if list == 0 { 0 } else { sites::original::<Raw>(Site::Append)(list, source, listener, 0) }
}

/// One call through X4's own routine (main thread, outside every scope).
fn run_one(call: &Call) {
    if call.kind == Kind::Release {
        if call.id == 0 || queue::released_id(call.source) != call.id {
            RELEASED.fetch_add(1, Relaxed);
            return;
        }
        sites::original::<Raw>(Site::Release)(call.source, 0, 0, 0);
        return;
    }
    if !alive(call.source, call.id) {
        DEAD_SOURCE.fetch_add(1, Relaxed);
        if matches!(call.kind, Kind::Post | Kind::Defer) {
            delete_event(call.other);
        }
        return;
    }
    if names_listener(call.kind) && !alive(call.other, call.other_id) {
        DEAD_LISTENER.fetch_add(1, Relaxed);
        return;
    }
    let (source, other, kind) = (call.source, call.other, call.event_type as usize);
    let raw = |site: Site| sites::original::<Raw>(site);
    match call.kind {
        Kind::Post => {
            let post = sites::original::<Post>(Site::Post);
            post(source, other, call.time, u8::from(call.immediate));
        }
        Kind::Defer => sites::original::<Defer>(Site::Defer)(source, other, call.time),
        Kind::Cancel => {
            sites::original::<Cancel>(Site::Cancel)(source, kind, call.time, 0.0);
        }
        Kind::DeferCancel => {
            raw(Site::DeferCancel)(source, kind, 0, 0);
        }
        Kind::Add => {
            // X4's callers empty the command queue first, then make the type's list and append.
            sites::flush_now();
            add(source, kind, other);
        }
        Kind::Remove => {
            raw(Site::Remove)(source, other, kind, 0);
        }
        Kind::Drop => {
            raw(Site::Drop)(source, other, 0, 0);
        }
        Kind::ScriptAdd => {
            raw(Site::ScriptAdd)(source, other, kind, 0);
        }
        Kind::Unregister => {
            raw(Site::Unregister)(source, 0, 0, 0);
        }
        Kind::Unlink => {
            raw(Site::Unlink)(source, 0, 0, 0);
        }
        Kind::Release => {}
    }
}

/// The random word of one call: the step, what it was asked for and when. No place in the queue: while the players are
/// far apart (`X4MP_SPLIT_ATTENTION=2`) one client has calls of its near ships that another has not.
const fn seed(tick: u64, source: u64, call: &Call) -> u64 {
    lockstep::seed(DOMAIN, tick, source, call.event_type as u64, call.time.to_bits(), call.kind as u64)
}

/// The source as every client names it: its portable key, else its type, as `event_rng` does (a runtime ID may differ).
fn portable(call: &Call) -> u64 {
    match world_identity_key(call.id, &mut 0) {
        0 => word(call.source, 0).map_or(0, |table| image::rva900_of(Address::new(table)) as u64),
        key => key,
    }
}

/// One call on its own random word: an immediate post reaches its listeners here, and they draw. The caller puts the
/// thread's word back.
fn run_on_own_word(call: &Call) {
    let word = seed(gate::tick(), portable(call), call);
    let set = tls::set_random_word(word);
    super::locked(|| run_one(call));
    DREW.fetch_add(u64::from(set && tls::random_word() != Some(word)), Relaxed);
}

/// The `count` merged calls, in order (mode 1: only checked, X4's calls ran already). Nothing here moves the thread's
/// shared random word: X4 draws from it next, on every client alike.
pub(super) fn run(count: usize, section: bool) {
    let start = os::now_ns();
    if super::mode() == 1 {
        verify(count);
    } else {
        let shared = tls::random_word();
        guard::finally(
            || (0..count).filter_map(queue::call).for_each(|call| run_on_own_word(&call)),
            || {
                if let Some(word) = shared {
                    tls::set_random_word(word);
                }
            },
        );
        APPLIED.fetch_add(count as u64, Relaxed);
        if !section {
            LANES.fetch_add(count as u64, Relaxed);
        }
    }
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Proof drive 1: a call of the main thread through the same form and the same checks, at once.
pub(super) fn through(call: &Call) {
    THROUGH.fetch_add(1, Relaxed);
    queue::count(call.kind);
    super::locked(|| run_one(call));
}

/// Whether `event` waits in the source's own queue; None when the queue cannot be read.
fn queued(source: usize, event: usize) -> Option<bool> {
    let tree = word(source, QUEUE)?;
    if tree == 0 {
        return Some(false);
    }
    let count = word(tree, 0x28)?;
    let mut stack = [0usize; 64];
    let mut top = 0;
    let push = |stack: &mut [usize; 64], top: &mut usize, node: usize| {
        if node == 0 {
            return true;
        }
        let Some(place) = stack.get_mut(*top) else { return false };
        *place = node;
        *top += 1;
        true
    };
    push(&mut stack, &mut top, word(tree, 8)?);
    let mut seen = 0;
    while top > 0 {
        top -= 1;
        let node = stack[top];
        seen += 1;
        if seen > count + 4 {
            return None;
        }
        if word(node, 0x28)? == event {
            return Some(true);
        }
        for child in [word(node, 8)?, word(node, 0x10)?] {
            if !push(&mut stack, &mut top, child) {
                return None;
            }
        }
    }
    Some(false)
}

/// The source is being destroyed: X4 drops posts to it.
fn dying(source: usize) -> bool {
    vfunc(source, HANDLE_VFUNC)
        .map(|get| get(source, 0, 0, 0))
        .is_some_and(|handle| handle != 0 && word(handle, 0xc).is_some_and(|state| state as u32 == 3))
}

/// Mode 1, after X4's own calls: a recorded scheduled post waits in its source's queue, unless a later recorded
/// cancellation of its type took it out or the source has gone.
fn verify(count: usize) {
    let now = tls::block_load::<f64>(GAME_TIME).unwrap_or(f64::MAX);
    for i in 0..count {
        let Some(post) = queue::call(i).filter(|call| call.kind == Kind::Post) else { continue };
        if (post.immediate && post.time < now + DUE_NOW) || find(post.id) != post.source {
            continue;
        }
        let cancelled = (i + 1..count).filter_map(queue::call).any(|later| {
            later.kind == Kind::Cancel
                && later.source == post.source
                && later.event_type == post.event_type
                && (later.time <= -0.9999 || post.time >= later.time)
        });
        CHECKED.fetch_add(1, Relaxed);
        if !cancelled && queued(post.source, post.other) == Some(false) && !dying(post.source) {
            MISSING.fetch_add(1, Relaxed);
        }
    }
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pev_applied", APPLIED.load(Relaxed));
    row.u64("pev_applied_lanes", LANES.load(Relaxed));
    row.u64("pev_through", THROUGH.load(Relaxed));
    row.u64("pev_dead_source", DEAD_SOURCE.load(Relaxed));
    row.u64("pev_dead_listener", DEAD_LISTENER.load(Relaxed));
    row.u64("pev_no_id", NO_ID.load(Relaxed));
    row.u64("pev_released", RELEASED.load(Relaxed));
    row.u64("pev_drew", DREW.load(Relaxed));
    row.u64("pev_checked", CHECKED.load(Relaxed));
    row.u64("pev_missing", MISSING.load(Relaxed));
    row.u64("pev_ns", NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call's word follows from the step, the source, the type, the time and the kind, and from nothing else.
    #[test]
    fn every_call_has_its_own_word() {
        let post = Call {
            kind: Kind::Post,
            event_type: 3,
            immediate: true,
            source: 0x1000,
            id: 7,
            other: 0x2000,
            other_id: 0,
            time: 1.5,
        };
        let word = seed(9, 70, &post);
        let elsewhere = Call { source: 0x3000, id: 8, other: 0x4000, ..post };
        assert_eq!(word, seed(9, 70, &elsewhere), "addresses and runtime IDs differ between clients");
        let others = [
            seed(10, 70, &post),
            seed(9, 71, &post),
            seed(9, 70, &Call { event_type: 4, ..post }),
            seed(9, 70, &Call { time: 1.75, ..post }),
            seed(9, 70, &Call { kind: Kind::Defer, ..post }),
        ];
        assert!(!others.contains(&word));
    }

    /// Only listener kinds are checked for a live listener.
    #[test]
    fn listener_kinds() {
        let named = (1..=11).filter_map(Kind::of).filter(|&kind| names_listener(kind)).count();
        assert_eq!(named, 4);
        assert!(!names_listener(Kind::Post) && !names_listener(Kind::Unregister));
    }
}
