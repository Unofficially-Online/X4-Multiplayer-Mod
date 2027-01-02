//! In which order a ship's steering adds up what it gives way to.
//!
//! X4 makes the list of what a ship gives way to out of its radar's contacts, in the order of their runtime IDs (READING: 0xeaf660,
//! copied by 0x10ac970), and its steering adds the push of each to the way the ship wants to go, one behind the other (0xecbef0).
//! Floats added up in another order end in other last digits. What is made while its sector has an owner has its ID from each
//! PC's own list, and keeps it for good, so behind the opening it may stand elsewhere in that list on each PC. MEASURED
//! (shipped95u, 0595u, both saves, row 495): of 17 fighting drones in 9e573 three stood at place 714 to 716 of its 717 ships on PC 1
//! and at 480 to 482 on PC 2. That a game parted by the pushes alone is INFERENCE: several parted by one ship's last digits (row 421).
//!
//! Now the things with a number of each PC's own stand behind all others, by the keys all PCs know, the highest first; the others
//! stay as they are, for their numbers are the same on every PC. What has no key, the small traffic one PC has alone, comes last.
//! It is done on the thread that makes the list, in the pass.
//! Not covered: a list X4 made before, which it carries along until the radar's next look; the second list (0x10acb00).
//!
//! In `PERF_NEXT`, of ships every PC works out with such a thing in their list: `sown_gp_lists`, and `sown_gp_sum`, made of who they
//! are and those of these things that have a key, in order. These two go apart in nearly every long game (MEASURED, row 618,
//! r60on-server4-0595w28-1: 12,799 lists on two PCs, 12,520 on the third), for one of two reasons, and can not say which: a thing
//! has a number of its own on one PC and a shared one on another, which parts nobody, for the steering goes by the keys (READING,
//! `around`); or one PC has a thing in a list that another has not, which can, if it is near enough to be given way to.
//! Each PC's own: `sown_gp_was`, made of the places X4 had them at: unlike on two PCs, THE CASE HAS COME; `sown_gp_moved`, lists
//! that were changed (above 0: this did something); `sown_gp_over`, lists with more than `MOST` such things, left as they were, to
//! be 0.
//! In `PERF_FRESH`, a witness for row 618, of every list of such a ship, whatever is in it: `sown_gp_all`, how many, and
//! `sown_gp_keys`, made of the step, whose each is and the keys of all that is in it, in no order. The same on every PC: it is
//! the first reason. Unlike: other things were in a list, or it was made in another step. `sown_gp_nameless`, things in them
//! without a key, which `sown_gp_keys` leaves out: to be 0.
//! `X4MP_GIVES_ORDER=0`: as before, for the red twin of a test; the same on every PC.
use core::cmp::Reverse;
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::{Address, Row, gate, lockstep, net, registry};

use super::{attention, everybodys, leave};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;

/// 0: X4's own order.
const SWITCH: &CStr = c"X4MP_GIVES_ORDER";
/// Things with a number of each PC's own in one list, at most.
pub(super) const MOST: usize = 1024;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Lists with such a thing, of ships every PC works out,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// one made of the places X4 had these things at,
static WAS: AtomicU64 = AtomicU64::new(0);
/// and how many were changed.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Lists of ships every PC works out, whatever is in them,
static ALL: AtomicU64 = AtomicU64::new(0);
/// one number made of the keys of everything in them,
static KEYS: AtomicU64 = AtomicU64::new(0);
/// and the things in them that have none.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Lists there was no room for.
static OVER: AtomicU64 = AtomicU64::new(0);

/// A thing with a number of each PC's own: its key (0: none), its place in X4's list, the thing as X4 lists it.
type Own = (u64, usize, usize);

/// What came of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Put {
    /// One number made of such things in the order they have now,
    pub(super) is: u64,
    /// one made of the places X4 had them at,
    pub(super) was: u64,
    /// and whether the list is another one now.
    pub(super) is_moved: bool,
}

/// Those of `all` that `key_of` has an answer for have a number of each PC's own: they go behind the others, by their keys, the
/// highest first, and those without one (0) behind them, as they stood. None: there is none. Err: there are too many.
pub(super) fn line(all: &mut [usize], key_of: impl Fn(usize) -> Option<u64>) -> Result<Option<Put>, ()> {
    let Some(first) = all.iter().position(|&thing| key_of(thing).is_some()) else { return Ok(None) };
    let mut room: [Own; MOST] = [(0, 0, 0); MOST];
    let mut many = 0;
    for (at, &thing) in all.iter().enumerate().skip(first) {
        if let Some(key) = key_of(thing) {
            *room.get_mut(many).ok_or(())? = (key, at, thing);
            many += 1;
        }
    }
    let own = &mut room[..many];
    let was = own.iter().fold(0, |sum, &(key, at, _)| lockstep::mix(lockstep::mix(sum ^ key) ^ at as u64));
    // Those before the first such thing stay where they are.
    let (mut to, mut next) = (first, 0);
    for at in first..all.len() {
        if own.get(next).is_some_and(|own| own.1 == at) {
            next += 1;
        } else {
            all[to] = all[at];
            to += 1;
        }
    }
    own.sort_unstable_by_key(|&(key, at, _)| (Reverse(key), at));
    let mut is_moved = false;
    for (place, &(_, at, thing)) in (to..).zip(own.iter()) {
        all[place] = thing;
        is_moved |= place != at;
    }
    let is = own.iter().filter(|own| own.0 != 0).fold(0, |sum, &(key, ..)| lockstep::mix(sum ^ key));
    Ok(Some(Put { is, was, is_moved }))
}

/// One number of the keys of everything in `all`, in whatever order it stands there, and how many things have none.
pub(super) fn everything(all: &[usize], key_of: impl Fn(usize) -> Option<u64>) -> (u64, u64) {
    all.iter().fold((0, 0), |(keys, nameless), &thing| match key_of(thing) {
        Some(key) => (keys.wrapping_add(lockstep::mix(key)), nameless),
        None => (keys, nameless + 1),
    })
}

/// Any thread of a pass: X4 has copied what the ship with the runtime ID `ship` is to give way to, `many` things from `from` on.
pub(crate) fn put(ship: u64, from: Address, many: usize) {
    if many == 0 || !super::may_decide() || !IS_ON.load(Relaxed) {
        return;
    }
    let all = slice_mut(from.value() as *mut usize, many);
    let add = |to: &AtomicU64, whose: u64, what: u64| {
        to.fetch_add(lockstep::mix(lockstep::mix(gate::tick() ^ whose) ^ what), Relaxed);
    };
    // None: it is not a ship every PC works out.
    let whose = registry::find(ship)
        .is_some_and(|own| everybodys::has(Address::of(own)))
        .then(|| leave::key_by_all(ship).unwrap_or(0));
    if let Some(whose) = whose {
        let key_of = |thing: usize| leave::key_by_all(attention::runtime_of(Address::new(thing)));
        let (keys, nameless) = everything(all, key_of);
        ALL.fetch_add(1, Relaxed);
        NAMELESS.fetch_add(nameless, Relaxed);
        add(&KEYS, whose, keys);
    }
    let key_of = |thing: usize| {
        let runtime = attention::runtime_of(Address::new(thing));
        is_own(runtime).then(|| leave::key_by_all(runtime).unwrap_or(0))
    };
    let put = match line(all, key_of) {
        Ok(Some(put)) => put,
        Ok(None) => return,
        Err(()) => {
            OVER.fetch_add(1, Relaxed);
            return;
        }
    };
    MOVED.fetch_add(put.is_moved.into(), Relaxed);
    let Some(whose) = whose else { return };
    LISTS.fetch_add(1, Relaxed);
    add(&SUM, whose, put.is);
    add(&WAS, whose, put.was);
}

/// Another session begins.
pub(super) fn forget() {
    let counts = [&LISTS, &SUM, &WAS, &MOVED, &OVER, &ALL, &KEYS, &NAMELESS];
    counts.into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gp_lists", LISTS.load(Relaxed)).hex_u64("sown_gp_sum", SUM.load(Relaxed));
    row.u64("sown_gp_moved", MOVED.load(Relaxed)).hex_u64("sown_gp_was", WAS.load(Relaxed));
    row.u64("sown_gp_over", OVER.load(Relaxed));
}

/// The part of the `PERF_FRESH` row: the witness of row 618.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_gp_all", ALL.load(Relaxed)).hex_u64("sown_gp_keys", KEYS.load(Relaxed));
    row.u64("sown_gp_nameless", NAMELESS.load(Relaxed));
}
