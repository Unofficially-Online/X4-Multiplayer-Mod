//! What comes and goes in a sector stands in one order on every PC once the sector is nobody's again.
//! X4 has what hangs on an object in lists by class, in the order it came: a zone its ships, a ship its parts. Its scripts
//! and its own step go through them in that order. While a sector has an owner, his PC hangs a ship on a zone when it flies
//! in, and the others do it with his next turn, in the order he wrote things down. So the same ships stood in another order
//! here, and nothing put that right after the sector was handed over (MEASURED: in one game's sector the order alone was
//! unequal, still 283 steps later).
//! So in the step a sector is handed over every PC puts the lists of what comes and goes in the order of the portable keys
//! (`handed`): all of a zone and of the sector, and those with ships in them, such as a dock's. What has no key stands
//! behind the others. Only places change: X4 counts on each child being in the list of its class once, wherever, and an
//! empty place stays empty.
//! What was made while the sector had an owner, a zone or a crate, has a key as everything has, but its number is from
//! each PC's own list, which made it look like a thing only this PC has. It stood behind the others then, in the order it
//! had come there: another one on each PC. So the key counts here, whichever list the number is from.
//! SO DOES A SHIP OF WHICH X4 SAYS THAT IT IS NONE: one that is not in working order yet, or a wreck (`pilot::is_or_was_ship`).
//! MEASURED (names415-0592, three PCs, line `o`): in 384 three such ships went into the store of a dock while the sector had an
//! owner: on that PC they stood in the order they had come, on the others in that of their keys. It opened in 2,493, that list
//! held none but these, so it counted as parts that stay, stood otherwise on PC 2 alone, and `sown_ki_parts` was unlike from then
//! to the end (row 311). Up to kit 0592 only a ship in working order had its list put in order.
//! PEOPLE COME AND GO, TOO: from room to room in a ship or a station. Beside a player they walk, and hang on the next room when
//! they get there; elsewhere X4 has them there at once, so two of them came to a room in another order on another PC. The look
//! found the ship otherwise in the order of its children alone, and no turn tells that: it was told in eight rounds, was
//! otherwise in each, and the sector opened loud. MEASURED: test-meets-0517, world 2, steps 1,137 to 1,700, the ship of
//! player 1; `sown_ki_parts` was unlike there from the first hand-over on, and in two worlds of test-meets-0516. That it was
//! its people is INFERENCE: of all that hangs on a ship they alone move. So a list with people in it is put in order as well,
//! and in a ship that leaves such a sector, too (`crosses`: `sown_ki_aboard`, and `_aboard_sum`, equal on all PCs). Between two
//! looks they walk on, so a look asks nothing of the order of those one PC tells of (own_snap/sums.h, `own_snap_sum_order`).
//! `sown_ki_sum` AND `sown_ki_parts` ARE MADE OF EACH SECTOR THAT OPENS: equal on all PCs, or something hangs elsewhere on one. A
//! sector that is handed over and stands is not in it, for the look behind that finds what is unlike there, and heals it; and
//! whoever goes on by one PC's word is not (`persons::goes_by_a_word`), for a walker hangs on the next room when he gets there.
//! MEASURED (27 games, kit 0557b), when both were in it: it was unlike in 34 windows of 60 steps; 23 held such a hand-over, 3 an
//! opening with one such walker in another room (10-gate-away in 2,196), and in 276 with openings and nobody elsewhere it was
//! alike. The last openings' numbers, for space, for what ships are docked at and for rooms, are in the row `SECTOR_OWNER_PEOPLE`,
//! too (`numbers_of`).
//! NOR ARE THE PLACES A MINER SHOOTS AT (`strewn::is_shot_at`): each PC has its own as long as the sector has an owner, and ends
//! them in the step it opens. They were in `sown_ki_parts` until kit 0571. MEASURED (alone311-0571-pieces, 0571, 7b354 in 3,434):
//! unlike with 6,812 | 6,851 things, 317 | 356 such places ended in that step (`sown_ro_shot_at`), and one step later both PCs
//! had the same 6,495 things, key by key.
//! NOR IS A CRYSTAL EACH PC HANGS BY THE NAME OF ITS ROCK (`last_word`): one PC may have it some steps before the others.
//! A test's log (check=true) has a line for each object of a player's ship with parts that stay: `_` and its key, how many
//! children, the number of them, and the first four; of so many objects at a time (`NOTED`). It says which one is unlike.
//! And of each object whose parts stay as they are, when its sector opens: which children it has, in their order (`kid_lines`).
//! The parts of a ship or a station stay as they are. X4's scripts read that order: a fighter fires its torpedoes only when
//! its last weapon is a launcher; and the keys of what one step made are in no order. `sown_ki_parts` is made of them as
//! they stand: unequal, a ship was made in another order here, and that is its maker's to put right.
//! X4's two views of an object have its children too, copied from there. A view that has what stood there before gets the
//! new order in the same moment. Another one is older than a child that came or went, and X4 copies that one anew by itself.
//! Not covered: the other list of children, of what is attached for the eye, and X4's list of a zone's ships by owner; what
//! a script finds there is put in order before it gets it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{child_table::proposed as table, component, sector, zone};
use x4::{Address, Cell, Row, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::{
    asks, built, craft, equal, granted, hangs, kid_lines, last_word, leave, persons, pilot, strewn,
    who_crosses,
};
use crate::perf::pipe_path;

/// X4's two views of an object: where each has the children in one list, and its flags.
const VIEWS: [(usize, usize); 2] = [view(0), view(1)];
/// A view with this in its flags is to get the children anew.
const IS_OLDER: u32 = 2;
/// An object has at most so many lists,
const LISTS: usize = 256;
/// and in all of them so many children.
const MOST: usize = 1 << 14;
/// So many objects have a line in a test's log at a hand-over, for that has room for so many letters only,
const NOTED: usize = 24;
/// and each names so many of its children.
const NAMED: usize = 4;
/// What a list hangs on, for the numbers of an opening: space, what ships are docked at, and rooms with people.
pub(super) const KINDS: usize = 3;
/// So many openings' numbers are kept.
const OPENED: usize = 8;
/// Bytes of a place in a list.
const PLACE: usize = size_of::<usize>();

/// A child: where it stands, by its list, whether it has no key, the key, and its place before,
type Stands = (usize, bool, u64, usize);

/// and the child.
#[derive(Clone, Copy)]
struct Child {
    /// Its place in the new order,
    stands: Stands,
    /// and where it lies.
    own: usize,
}

/// The children of one object, in the order they are to have,
static NEW: [Cell<Child>; MOST] = [const { Cell::new(Child { stands: (0, false, 0, 0), own: 0 }) }; MOST];
/// and in the order they had.
static OLD: [Cell<usize>; MOST] = [const { Cell::new(0) }; MOST];

/// Lists of what comes and goes.
static SORTED: AtomicU64 = AtomicU64::new(0);
/// Children that got another place here,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// and children that have no key.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Views of an object with another order now that had other children than it: X4 copies them anew,
static OLDER: AtomicU64 = AtomicU64::new(0);
/// and those of them it does not mean to. Must stay 0.
static STUCK: AtomicU64 = AtomicU64::new(0);
/// Objects with too many children, or that X4 has otherwise: left as they were. Must stay 0.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Made of every list that was put in order as its sector opened: equal on all PCs, or one has another child.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The same for each of the last openings: the sector's key, and the numbers by `KINDS`;
static NUMBERS: [Cell<(u64, [u64; KINDS])>; OPENED] = [const { Cell::new((0, [0; KINDS])) }; OPENED];
/// so many there were.
static OPENINGS: AtomicU64 = AtomicU64::new(0);
/// Made in the same steps of the lists of parts, which stay: equal on all PCs, or a ship's parts stand in another order on one.
static PARTS: AtomicU64 = AtomicU64::new(0);

/// See `VIEWS`.
const fn view(at: usize) -> (usize, usize) {
    let at = at * component::VIEW_CACHE_STRIDE;
    (component::proposed::VIEW_CHILDREN + at, component::VIEW_BANK_FLAGS + at)
}

/// Lists put in order in ships that crossed out of a sector with an owner,
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// and made of them: equal on all PCs.
static ABOARD_SUM: AtomicU64 = AtomicU64::new(0);
/// The longest one sector took, in microseconds.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// What was done with an object's children.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Did {
    /// How many it has,
    pub(super) all: usize,
    /// in how many lists of what comes and goes.
    pub(super) sorted: usize,
    /// Children that got another place,
    pub(super) moved: usize,
    /// and those without a key.
    pub(super) alone: usize,
    /// Views that had other children,
    pub(super) older: usize,
    /// and those of them X4 does not mean to copy anew.
    pub(super) stuck: usize,
    /// Of the keys in the new order, but for those that do not count, and
    pub(super) sum: u64,
    /// of those in the lists that stay.
    pub(super) parts: u64,
}

/// The places from the first one to the end of the list whose two ends stand at `ends`. None: X4 has it otherwise.
fn places(ends: Address, size: usize) -> Option<impl Iterator<Item = Address>> {
    let [first, end] = ends.read::<[usize; 2]>()?;
    let bytes = end.checked_sub(first).filter(|bytes| bytes % size == 0)?;
    Some((0..bytes / size).map(move |i| Address::new(first).offset(i * size)))
}

/// Puts the children of the live object `of` in the order of their keys, in each list with one that `comes_and_goes`; `counts`:
/// whether one is in the number of them. None: it has too many, or X4 has them otherwise, and nothing was changed.
pub(super) fn in_order(
    of: Address,
    key: impl Fn(Address) -> Option<u64>,
    comes_and_goes: impl Fn(Address) -> bool,
    counts: impl Fn(Address) -> bool,
) -> Option<Did> {
    let mut did = Did::default();
    let lists = of.offset(component::CHILDREN).read::<Address>()?;
    if lists.is_null() {
        return Some(did);
    }
    let lists = || places(lists.offset(table::BUCKETS), table::BUCKET_SIZE as usize);
    if lists()?.count() > LISTS {
        return None;
    }
    let mut used = 0;
    for (at, list) in lists()?.enumerate() {
        let first = used;
        for place in places(list, PLACE)? {
            let own = place.read::<Address>()?;
            if own.is_null() {
                continue;
            }
            let key = key(own);
            NEW.get(used)?
                .set(Child { stands: (at, key.is_none(), key.unwrap_or(0), used), own: own.value() });
            OLD[used].set(own.value());
            used += 1;
        }
        let list = &NEW[first..used];
        let has_key = |child: &Child| !child.stands.1;
        if list.iter().map(Cell::get).any(|child| has_key(&child) && comes_and_goes(Address::new(child.own)))
        {
            did.sorted += 1;
            continue;
        }
        for (child, place) in list.iter().zip(first..) {
            let Child { stands, own } = child.get();
            if has_key(&child.get()) {
                did.parts = built::more(did.parts, stands.2, at as u64, 0);
            }
            child.set(Child { stands: (at, false, 0, place), own });
        }
    }
    did.all = used;
    if did.sorted == 0 {
        return Some(did);
    }
    slice_mut(NEW.as_ptr().cast::<Child>().cast_mut(), used).sort_unstable_by_key(|child| child.stands);
    let new = || NEW[..used].iter().map(Cell::get);
    did.alone = new().filter(|child| child.stands.1).count();
    let in_number = new().filter(|child| child.stands.2 != 0 && counts(Address::new(child.own)));
    did.sum = in_number.fold(0, |sum, child| built::more(sum, child.stands.2, child.stands.0 as u64, 0));
    did.moved = new().zip(&OLD).filter(|(child, old)| child.own != old.get()).count();
    if did.moved == 0 {
        return Some(did);
    }
    // The views first: they are compared with what stands there now.
    for (view, flags) in VIEWS {
        let had = || places(of.offset(view), PLACE).into_iter().flatten();
        let is_same = had().count() == used
            && had().zip(&OLD).all(|(place, old)| place.read::<usize>() == Some(old.get()));
        if is_same {
            had().zip(new()).for_each(|(place, child)| place.store_plain(child.own));
        } else {
            did.older += 1;
            let flags = of.offset(flags).read::<u32>().unwrap_or(0);
            did.stuck += usize::from(flags & IS_OLDER == 0);
        }
    }
    let taken = lists()?
        .filter_map(|list| places(list, PLACE))
        .flatten()
        .filter(|place| place.load_plain::<usize>() != 0);
    taken.zip(new()).for_each(|(place, child)| place.store_plain(child.own));
    Some(did)
}

/// The key of the object at `own`, whichever list its number is from.
fn key_at(own: Address) -> Option<u64> {
    own.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_by_all)
}

/// A test's line of the object `of` with the key `key`, whose parts stay as they are and hang on a player's ship: see above.
/// Is there one?
fn note(of: Address, key: u64, did: &Did) -> bool {
    let is_theirs = |ship: Address| equal::with_players().any(|theirs| theirs == ship);
    if did.all < 2 || !asks::wanted() || !hangs::ship_over(of).is_some_and(is_theirs) {
        return false;
    }
    let mut first = [0; asks::NAMED];
    let named = NAMED.min(did.all);
    for (to, child) in first.iter_mut().zip(&NEW[..named]) {
        *to = key_at(Address::new(child.get().own)).unwrap_or(0);
    }
    asks::of_words(b'_', key, did.all as u32, did.parts, first, named);
    true
}

/// The key and the list of a `child` behind `in_order`, if that list stays as it is; one without a key has 0.
fn stays(child: Child) -> Option<(u64, u64)> {
    let (list, is_nameless, key, _) = child.stands;
    (!is_nameless && key == 0).then(|| (key_at(Address::new(child.own)).unwrap_or(0), list as u64))
}

/// The live `child` is no part of what it hangs on: a ship in a dock, whatever state it is in, or somebody in a room.
pub(super) fn comes_and_goes(child: Address) -> bool {
    pilot::is_or_was_ship(child) || persons::is_person(child)
}

/// Every PC in the same step: `ship` leaves the `sector`, which has an owner, and these `objects` are it and all that is in it.
pub(super) fn crosses(ship: Address, sector: u64, objects: &[Cell<u64>]) {
    pipe_path::before_lock();
    let (mut lists, mut all) = (0, 0u64);
    for own in objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of) {
        let did = in_order(own, key_at, comes_and_goes, |_| true).unwrap_or_else(|| {
            count(&LEFT);
            Did::default()
        });
        if let Some(key) = key_at(own).filter(|_| did.sorted > 0) {
            lists += did.sorted as u64;
            all = all.wrapping_add(built::more(did.sum, key, 0, 0));
        }
    }
    ABOARD.fetch_add(lists, Relaxed);
    ABOARD_SUM.fetch_add(all, Relaxed);
    who_crosses::crossed(ship, sector, objects, [lists, all]);
}

/// Every PC, in the step the sector `sector` with the `objects`, itself among them, is nobody's again; `step`: whether it opens.
pub(super) fn handed(sector: u64, objects: &[Cell<u64>], step: granted::Step) {
    let from = os::performance_counter();
    pipe_path::before_lock(); // a pass at work goes through the views
    let mut noted = 0;
    let (mut numbers, mut parts) = ([0u64; KINDS], 0u64);
    kid_lines::begins();
    for own in objects.iter().filter_map(|own| registry::find(own.get())) {
        let is_space = [sector::CLASS_ID, zone::CLASS_ZONE as i32]
            .iter()
            .any(|&class| own.is_class(class) == Some(true));
        let own = Address::of(own);
        // What ends in this step, and one PC alone may have, stands behind the others, in no number: a ship of the traffic,
        // and a place a miner shoots at.
        let hangs_late = |own: Address| strewn::is_shot_at(own) || last_word::is_by_name(own);
        let ends = |own: Address| craft::ends_here(own) || hangs_late(own);
        let key = |child: Address| Some(child).filter(|&child| !ends(child)).and_then(key_at);
        let counts = |child: Address| !persons::goes_by_a_word(child, sector);
        let Some(did) = in_order(own, key, |child| is_space || comes_and_goes(child), &counts) else {
            count(&LEFT);
            continue;
        };
        SORTED.fetch_add(did.sorted as u64, Relaxed);
        MOVED.fetch_add(did.moved as u64, Relaxed);
        ALONE.fetch_add(did.alone as u64, Relaxed);
        OLDER.fetch_add(did.older as u64, Relaxed);
        STUCK.fetch_add(did.stuck as u64, Relaxed);
        let is_over = || hangs_late(own) || hangs::ship_over(own).is_some_and(craft::ends_here);
        if let Some(key) = key_at(own).filter(|_| !is_over()) {
            // A room with nobody but walkers is as an empty one, which it is on another PC.
            if did.sum != 0 {
                let mut children = NEW[..did.all].iter().map(|child| Address::new(child.get().own));
                let is_room = !is_space && children.any(|child| persons::is_person(child) && counts(child));
                let kind = if is_space { 0 } else { 1 + usize::from(is_room) };
                numbers[kind] = numbers[kind].wrapping_add(built::more(did.sum, key, 0, 0));
            }
            parts = parts.wrapping_add(built::more(did.parts, key, 0, 0));
            noted += usize::from(noted < NOTED && note(own, key, &did));
            if step == granted::Step::Opens {
                kid_lines::tell(key, NEW[..did.all].iter().map(Cell::get).filter_map(stays));
            }
        }
    }
    if step == granted::Step::Opens {
        SUM.fetch_add(numbers.iter().fold(0, |sum, own| sum.wrapping_add(*own)), Relaxed);
        PARTS.fetch_add(parts, Relaxed);
        let at = OPENINGS.fetch_add(1, Relaxed) as usize;
        NUMBERS[at % OPENED].set((sector, numbers));
    }
    LONGEST.fetch_max(us_since(from), Relaxed);
}

/// The numbers of the last opening of the sector `sector`, by `KINDS`, if it is one of the last ones.
pub(super) fn numbers_of(sector: u64) -> Option<[u64; KINDS]> {
    let made = OPENINGS.load(Relaxed) as usize;
    let mut last = (made.saturating_sub(OPENED)..made).rev().map(|at| NUMBERS[at % OPENED].get());
    last.find(|own| own.0 == sector).map(|own| own.1)
}

/// Another session begins.
pub(super) fn forget() {
    [&SORTED, &MOVED, &ALONE, &OLDER, &STUCK, &LEFT, &SUM, &OPENINGS, &PARTS, &ABOARD, &ABOARD_SUM, &LONGEST]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ki_sorted", SORTED.load(Relaxed));
    row.u64("sown_ki_moved", MOVED.load(Relaxed));
    row.u64("sown_ki_alone", ALONE.load(Relaxed));
    row.u64("sown_ki_older", OLDER.load(Relaxed));
    row.u64("sown_ki_stuck", STUCK.load(Relaxed));
    row.u64("sown_ki_left", LEFT.load(Relaxed));
    row.hex_u64("sown_ki_sum", SUM.load(Relaxed));
    row.hex_u64("sown_ki_parts", PARTS.load(Relaxed));
    row.u64("sown_ki_aboard", ABOARD.load(Relaxed));
    row.hex_u64("sown_ki_aboard_sum", ABOARD_SUM.load(Relaxed));
    row.u64("sown_ki_us", LONGEST.load(Relaxed));
}
