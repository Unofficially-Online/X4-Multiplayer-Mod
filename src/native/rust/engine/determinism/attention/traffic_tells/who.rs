//! Who is in a small traffic of X4's, and the lots of drones in it (X4's thread of the pass, which has the lock on all traffic).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::data::event_source::function::POST_EVENT_DEFERRED;
use x4::data::mass_traffic_object::proposed::{
    GROUPS_USED, GROUPS_USED_LOCK, GROUPS_WAITING, GROUPS_WAITING_LOCK,
};
use x4::sync::X4Lock;
use x4::{Address, image, mem};

use super::NEVER;

/// X4 makes the event of a thing that is in no traffic any longer.
type MakeFn = extern "C" fn() -> Address;
/// X4's question whether a thing is in a traffic, by itself or by the ship or station it belongs to: the traffic, the runtime ID.
type IsInFn = extern "C" fn(Address, *const u64) -> u8;
/// X4's `EventSource::PostEventDeferred(source, event, due)`.
type PostFn = extern "C" fn(Address, Address, f64);

/// See `MakeFn`.
const MAKE: u32 = 0x00a6_f0d0;
/// See `IsInFn`.
const IS_IN: u32 = 0x008b_c520;
/// These two, with the SHA-256 of their first 16 bytes.
const CALLED: [(u32, &CStr); 2] = [
    (MAKE, c"a83e4bf3b4e8c3dd719a60c2aeef6e2d88db0e64a473bf8d4ff5fc3b186249e9"),
    (IS_IN, c"df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000"),
];

/// In a traffic: X4's two sets of the runtime IDs of who is in it, trees whose end is the set itself: whom it was made for,
const MADE_FOR: usize = 0x110;
/// and who really is; if that is empty X4 tells the first ones (0x831440).
const REALLY: usize = 0x150;
/// In a traffic: X4's lock on these two.
pub(super) const LOCK: usize = 0x200;
/// In a set: its first node,
const FIRST: usize = 0x20;
/// and how many it has.
const NODES: usize = 0x28;
/// In a node: the one it hangs on,
const ABOVE: usize = 0x0;
/// the ones before it
const BEFORE: usize = 0x8;
/// and behind it that hang on it,
const BEHIND: usize = 0x10;
/// and the runtime ID.
const WHICH: usize = 0x20;
/// No tree of X4's is that high.
const HIGHEST: usize = 128;
/// A set or a list has at most so many places.
const MOST: usize = 1024;

/// In a group of drones: the two ends of the list of its lots,
const LOTS: usize = 0x10;
/// when it ends,
const END: usize = 0x38;
/// a byte: it has begun
const BEGAN: usize = 0x50;
/// and the number of the traffic it is in.
const TRAFFIC: usize = 0xb8;

/// How often a group that is in another traffic kept one that was over: X4 looks at that one, we do not.
pub(super) static OTHERS: AtomicU64 = AtomicU64::new(0);

/// This X4 has the functions called here.
pub(super) fn are_known() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// The runtime ID of the live thing at `own`.
pub(super) fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).load_plain()
}

/// The node behind `own` in one of X4's trees; None: it is none.
fn next(own: Address) -> Option<Address> {
    let at = |own: Address, place: usize| own.offset(place).load_plain::<Address>();
    let mut own = own;
    if !at(own, BEHIND).is_null() {
        own = at(own, BEHIND);
        for _ in 0..HIGHEST {
            if at(own, BEFORE).is_null() {
                return Some(own);
            }
            own = at(own, BEFORE);
        }
        return None;
    }
    for _ in 0..HIGHEST {
        let above = at(own, ABOVE);
        if above.is_null() || at(above, BEFORE) == own {
            return Some(above).filter(|above| !above.is_null());
        }
        own = above;
    }
    None
}

/// Where the runtime IDs in one of the live `traffic`'s two sets stand, in X4's order.
fn places(traffic: Address, which: usize) -> impl Iterator<Item = Address> {
    let set = traffic.offset(which);
    let many = set.offset(NODES).load_plain::<usize>().min(MOST);
    let is_node = move |own: &Address| !own.is_null() && *own != set;
    let mut own = Some(set.offset(FIRST).load_plain::<Address>()).filter(is_node);
    core::iter::from_fn(move || {
        let this = own?;
        own = next(this).filter(is_node);
        Some(this.offset(WHICH))
    })
    .take(many)
}

/// Whom X4 tells when the live `traffic` goes: their runtime IDs, in X4's order.
pub(super) fn hearers(traffic: Address) -> impl Iterator<Item = u64> {
    let is_empty = traffic.offset(REALLY + NODES).load_plain::<usize>() == 0;
    places(traffic, if is_empty { MADE_FOR } else { REALLY }).map(|own| own.load_plain())
}

/// Nobody is in the live `traffic`, or no longer (`let_go`).
pub(super) fn is_nobodys(traffic: Address) -> bool {
    [MADE_FOR, REALLY]
        .into_iter()
        .flat_map(|set| places(traffic, set))
        .all(|own| own.load_plain::<u64>() == 0)
}

/// Nobody is in the live `traffic` any longer, for X4's questions and when it tells who was: each name in its sets is nobody's,
/// and the order of these is as good as before. The sets themselves are X4's to give back.
pub(super) fn let_go(traffic: Address) {
    [MADE_FOR, REALLY].into_iter().flat_map(|set| places(traffic, set)).for_each(|own| own.store_plain(0u64));
}

/// X4's own answer whether the thing with this runtime ID is in the live `traffic`.
pub(super) fn is_in(traffic: Address, runtime: u64) -> bool {
    image::address(IS_IN).as_c_fn::<IsInFn>().is_some_and(|ask| ask(traffic, &runtime) != 0)
}

/// The live thing at `own` hears at `due` that it is in no traffic any longer; false: X4 had no memory for it.
pub(super) fn post(own: Address, due: f64) -> bool {
    let event = image::address(MAKE).as_c_fn::<MakeFn>().map(|make| make()).filter(|event| !event.is_null());
    let post = image::address(POST_EVENT_DEFERRED.rva).as_c_fn::<PostFn>();
    event.zip(post).map(|(event, post)| post(own, event, due)).is_some()
}

/// X4 is done with every group of drones of the live `traffic` at `now` (0x8bb8a0). `number`: its own.
pub(super) fn groups_are_past(traffic: Address, number: u64, now: f64) -> bool {
    let all = |ends: usize| {
        let [first, end] = traffic.offset(ends).load_plain::<[usize; 2]>();
        let many = (end.saturating_sub(first) / size_of::<Address>()).min(MOST);
        (0..many).all(|i| {
            let group = Address::new(first + i * size_of::<Address>()).load_plain::<Address>();
            group.is_null() || is_past(group, number, now)
        })
    };
    // X4's order of its two locks.
    X4Lock::at(traffic.offset(GROUPS_WAITING_LOCK)).plain(|| {
        X4Lock::at(traffic.offset(GROUPS_USED_LOCK)).plain(|| all(GROUPS_USED) && all(GROUPS_WAITING))
    })
}

/// X4 is done with the `group` at `now`: it has no lots, is in no traffic, or had an end that is past. One in another traffic
/// than `number` is X4's to look at.
fn is_past(group: Address, number: u64, now: f64) -> bool {
    let [first, end] = group.offset(LOTS).load_plain::<[usize; 2]>();
    let own = group.offset(TRAFFIC).load_plain::<u64>();
    if first == end || own == 0 {
        return true;
    }
    if own != number {
        OTHERS.fetch_add(1, Relaxed);
        return false;
    }
    let ended = group.offset(END).load_plain::<f64>();
    group.offset(BEGAN).load_plain::<u8>() != 0 && ended > NEVER && ended < now
}
