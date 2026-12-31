//! THE ROOMS A SEARCH FOR A PLACE GOES THROUGH stand in one order on every PC.
//! A script that wants a free place for somebody on a ship has X4 collect the ship's rooms, shuffle them and take the first with
//! a place that is free. The shuffle draws from the script's dice, which are the same on every PC (`determinism/scripts`). What it
//! shuffles stands as this PC has it: X4 collects from its list of all that hangs below a ship, in the order that came. A PC on
//! which rooms or bays came and went otherwise has another order there, and the same dice find it another room.
//! MEASURED (near37-shots, kit 0537, step 3,911): a member of the crew of player 1's big ship wanted a place. Every PC found the
//! six on the bridge taken, asked in the same order; then PC 1 took the free one in bay 92e45 and PC 2 that in bay 92e29. The search
//! beside it, for a place to walk by, had the same four bays on both. From there on the person went two ways, and the shared numbers
//! parted in step 6,039. The same steps in near36-shots and near38-shots were alike: it does not come in every game.
//! READING: the dice are alike, the bridge is looked at first, and a room is not told from another by how far it is; so the
//! list was unlike, in its order or in what stands in it. This puts the order right. Were a room missing on one PC it would not
//! help, and `sown_rm_sum` would say so.
//! `determinism/scripts/find_order` does the same for the searches for ships, stations and other objects; those for places and way
//! points have code of their own in X4, and were in no order.
//!
//! So the list is put in the order of the portable keys, on every PC, at three kinds of place in X4:
//! - where it has collected the rooms of a ship (`ROOMS`): the shuffle behind that has no function of its own;
//! - where it calls the shuffle such lists have in common (`SHUFFLE`), for the rooms and modules of a station, for a room for
//!   somebody who comes aboard, and for a place for a crate. A script's own shuffle of a group is left as it is;
//! - where a script gets what a search has found (`STORE`), all of it or one that X4 draws: the five for places on things, for
//!   places and way points for people, for crates and for props end there.
//!
//! What has no key stands behind the others, in X4's order. Places in one room stay as X4 has them: that order is the room's plan.
//! Only the order changes: who finds a place still hangs on the dice.
//!
//! In the log of a test (`asks`) a list is `=4004` with the first in it, and how many there are and their number.
//! `sown_rm_asked`, the lists of two and more in scripts that every PC runs, and `sown_rm_sum`, made of what stood in them, are the
//! same on every PC; `_sum` unlike: a room is missing on one. Each PC's own: `sown_rm_own`, made of the same lists as X4 had them,
//! `sown_rm_moved`, those with another order here, and `sown_rm_nameless`, what had no key. `_own` unlike with `_sum` alike says
//! that this stands: another order there would have been another place. `sown_rm_left`, lists too long, must stay 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::{Address, Cell, Row, gate, image};

use super::events::count;
use super::{answers, asks, attention, built, leave, looks, told};
use crate::determinism::scripts::radar::target_asks::people;

/// X4 puts the rooms of a ship that suit behind a list: the ship, the list, which suit, whether it empties the list before.
pub(super) type RoomsFn = extern "C" fn(Address, Address, Address, usize) -> usize;
/// X4 shuffles a list of things.
pub(super) type ShuffleFn = extern "C" fn(Address) -> usize;
/// X4 gives a script the places found, all or one: where the script wants them, the list, the script.
pub(super) type StoreFn = extern "C" fn(Address, Address, Address) -> usize;
/// Where the first stands (9.00),
pub(super) const ROOMS: u32 = 0x3f_6d60;
/// the second
pub(super) const SHUFFLE: u32 = 0x49_3920;
/// and the third.
pub(super) const STORE: u32 = 0xd2_a600;

/// Words of one in a list of things, and
const THING: usize = 1;
/// of one in a list of places: the thing, its place.
const PLACE: usize = 2;
/// A list has at most so many.
pub(super) const MOST: usize = 1 << 12;
/// The number the log has for these lists (`asks`).
const LISTED: u32 = 0x4004;

/// One in a list.
#[derive(Clone, Copy)]
struct One {
    /// Whether it has no key, the key, and its place before: the order,
    stands: (bool, u64, usize),
    /// and its words.
    words: [usize; PLACE],
}

/// The list at hand; the frame thread's.
static LIST: [Cell<One>; MOST] =
    [const { Cell::new(One { stands: (false, 0, 0), words: [0; PLACE] }) }; MOST];

/// See the head: `sown_rm_asked`,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// `_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `_own`,
static OWN: AtomicU64 = AtomicU64::new(0);
/// `_moved`,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// `_nameless`
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and `_left`.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &OWN, &MOVED, &NAMELESS, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What was done with a list.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Did {
    /// How many stand in it,
    pub(super) many: usize,
    /// those of them with another place now,
    pub(super) moved: usize,
    /// and those without a key.
    pub(super) nameless: usize,
    /// Of the keys as they stand now,
    pub(super) sum: u64,
    /// and as X4 had them.
    pub(super) own: u64,
}

/// Puts the list with its first and its end at `list`, each of `words` words with the thing first, in the order of the things'
/// keys. None: it is too long, and nothing was changed.
pub(super) fn in_order(list: Address, words: usize, key: impl Fn(Address) -> Option<u64>) -> Option<Did> {
    let [first, end] = list.load_plain::<[usize; 2]>();
    let many = (end - first) / (words * size_of::<usize>());
    let mut did = Did { many, ..Did::default() };
    if many < 2 {
        return Some(did);
    }
    let all = LIST.get(..many)?;
    let word = |one: usize, at: usize| Address::new(first).offset((one * words + at) * size_of::<usize>());
    for (i, one) in all.iter().enumerate() {
        let mut own = [0; PLACE];
        own[..words].iter_mut().zip(0..).for_each(|(to, at)| *to = word(i, at).load_plain::<usize>());
        let key = key(Address::new(own[0]));
        did.nameless += usize::from(key.is_none());
        did.own = built::more(did.own, key.unwrap_or(0), 0, 0);
        one.set(One { stands: (key.is_none(), key.unwrap_or(0), i), words: own });
    }
    slice_mut(LIST.as_ptr().cast::<One>().cast_mut(), many).sort_unstable_by_key(|one| one.stands);
    for (i, one) in all.iter().map(Cell::get).enumerate() {
        did.sum = built::more(did.sum, one.stands.1, 0, 0);
        if one.stands.2 != i {
            did.moved += 1;
            one.words[..words].iter().zip(0..).for_each(|(&own, at)| word(i, at).store_plain(own));
        }
    }
    Some(did)
}

/// Puts X4's list at `list` in order, if sectors have owners in this step, and counts it.
fn put(list: Address, words: usize) {
    if !super::is_shared() || !gate::on_frame_thread() {
        return;
    }
    let key = |own: Address| {
        Some(own).filter(|own| !own.is_null()).and_then(|own| leave::key_by_all(attention::runtime_of(own)))
    };
    let Some(did) = in_order(list, words, key) else {
        return count(&LEFT);
    };
    if did.many < 2 || !told::is_common() || answers::asking() || looks::is_checking() {
        return;
    }
    count(&ASKED);
    SUM.store(built::more(SUM.load(Relaxed), did.sum, did.many as u64, gate::tick()), Relaxed);
    OWN.store(built::more(OWN.load(Relaxed), did.own, did.many as u64, gate::tick()), Relaxed);
    MOVED.fetch_add((did.moved != 0).into(), Relaxed);
    NAMELESS.fetch_add(did.nameless as u64, Relaxed);
    let first = list.load_plain::<Address>().load_plain::<usize>();
    people::asked(people::ROOMS, key(Address::new(first)).unwrap_or(0), did.many as u64, did.sum, did.own);
    if asks::wanted() {
        asks::answered(0, first, LISTED, (did.many as u64) << 32 | did.sum & u64::from(u32::MAX));
    }
}

/// X4 has collected the rooms of `ship` in `list` and shuffles them next.
pub(super) extern "C" fn on_rooms(ship: Address, list: Address, suits: Address, empties: usize) -> usize {
    let own = image::address(ROOMS).as_c_fn::<RoomsFn>().expect("rooms: a ship's");
    let done = own(ship, list, suits, empties);
    put(list, THING);
    done
}

/// X4 shuffles the rooms or modules in `list`.
pub(super) extern "C" fn on_shuffle(list: Address) -> usize {
    put(list, THING);
    image::address(SHUFFLE).as_c_fn::<ShuffleFn>().expect("rooms: the shuffle")(list)
}

/// X4 gives a script what stands in `list`, places it has found.
pub(super) extern "C" fn on_store(to: Address, list: Address, script: Address) -> usize {
    put(list, PLACE);
    image::address(STORE).as_c_fn::<StoreFn>().expect("rooms: what was found")(to, list, script)
}

/// Its part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rm_asked", ASKED.load(Relaxed));
    row.hex64("sown_rm_sum", SUM.load(Relaxed));
    row.hex64("sown_rm_own", OWN.load(Relaxed));
    row.u64("sown_rm_moved", MOVED.load(Relaxed));
    row.u64("sown_rm_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_rm_left", LEFT.load(Relaxed));
}
