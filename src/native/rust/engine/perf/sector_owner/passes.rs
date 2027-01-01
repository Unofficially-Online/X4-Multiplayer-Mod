//! WHICH THINGS X4 LETS PASS THROUGH EACH OTHER (row 486). A WITNESS: it reads, and changes nothing (`passes_end` does).
//! READING: before two bodies touch X4 looks for their owners in a list of pairs (0xb71d0, 0xb9020): a missile and who shot it or what
//! it may not hit (0x606f20, 0x6065f0), a ship and its dock, what a script says. The list knows a thing by the low 25 bits of its
//! runtime ID, without its age, and no end of a thing takes its pairs out: 0xb8f20 does that, and none of its seven callers is an
//! end. So the next thing with a freed number flies through what the one before it did not touch. `x4/join/apart.h` says the
//! same of the late join. Where such a pair stands on one PC alone, a missile goes through a ship there and bursts at it on the
//! others: that is how row 438 looks (floors420-0586), and perhaps row 434. THAT IT IS SO IS INFERENCE: no log has had the list.
//! X4 HAS A SECOND LIST of this kind, which a burst asks (0x87c380): what it stands there with takes no damage of it. One place
//! puts pairs in, where a player goes into a suit or to another ship (0x70efd0), and nothing takes any out (READING), so a later
//! thing with such a number takes none either. Both lists are looked at, and the same pair in the second is another word.
//!
//! When a sector is everybody's again, every PC in the same step, the pairs with something in it are counted:
//! `sown_px_pairs`, `sown_px_sum`: those of two things that every PC has, and one number of them all by their keys: both the
//! same on every PC, or two things meet on one of them alone.
//! `sown_px_gone`: those whose other end is no more: what is made with its number passes through this one. Each PC's own: while
//! players are apart each PC gives freed numbers out by itself (runtime_ids/recycle_apart.h), so the next thing with it is another
//! one on each PC, too. `sown_px_all`: how long both lists were then, each PC's own.
//! `sown_px_own`: those with a number or a thing of this PC's own: each PC's own. `sown_px_looks`: openings looked at.
//! `sown_px_full`: looks in which the list was not read to its end, or there was no room for a pair or a missile; goal 0.
//! In the log of a test (check=true) the row `SECTOR_OWNER_PASSES` has the first `SHOWN` of them, and every `EVERY` steps each
//! missile in a sector of everybody's has a line `y`: its key, the step, how many things it passes through, how many of these are
//! no more (times 65,536), the same two of the second list (times 2^32), and the largest key of them all, or 1 in the highest
//! bit and the number of one that is no more.
//! Two are its own from the shot on; one that is no more, right behind the shot, came with the number. `sown_px_lines`,
//! `sown_px_line_sum`, which has what is there alone: the same on every PC, or a missile meets something on one of them alone; 0
//! without check=true.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::ignore_collision_map::proposed::{FIRST, LOCK_COUNT, PAIRS, PAIRS_2, global::INSTANCE};
use x4::data::universe_id;
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{asks, hangs, leave, local, missiles, poses, stepped, wrote};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::perf::pipe_path;

/// X4's two lists: of those that pass through each other, and of those a burst does not harm.
const LISTS: [usize; 2] = [PAIRS, PAIRS_2];
/// The letter of the lines.
const LETTER: u8 = b'y';
/// From one look at the missiles to the next, in steps.
const EVERY: u64 = 8;
/// So many pairs are looked at,
const ROOM: usize = 1 << 15;
/// so many missiles,
const MISSILES: usize = 256;
/// and so many pairs are in the row.
const SHOWN: u64 = 40;
/// X4's list has at most so many things, each with so many others, and its tree is so deep: our bounds.
const MOST: usize = 1 << 18;
/// See `MOST`.
const DEEP: usize = 64;
/// The list's lock, 8 before its count (0xb8db0).
const LOCK: usize = LOCK_COUNT - 8;
/// A thing in the list: what is above it, the lower and the higher ones, its number, and those it passes through: where they
/// are, how much room that has, how many they are (x4/join/apart.h). Two find room in the thing itself.
const UP: usize = 0;
const LOWER: usize = 8;
const HIGHER: usize = 0x10;
const NUMBER: usize = 0x20;
const OTHERS: usize = 0x28;
const OTHERS_ROOM: usize = 0x30;
const OTHERS_COUNT: usize = 0x38;
const IN_ITSELF: u64 = 2;
/// In a line: a number of something that is no more.
const NO_MORE: u64 = 1 << 63;

/// The pairs of this look,
static FOUND: [Cell<[u32; 2]>; ROOM] = [const { Cell::new([0; 2]) }; ROOM];
/// and the missiles: number and key.
static FLYING: [Cell<(u32, u64)>; MISSILES] = [const { Cell::new((0, 0)) }; MISSILES];

/// See the head.
static LOOKS: AtomicU64 = AtomicU64::new(0);
static SO_MANY: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static GONE: AtomicU64 = AtomicU64::new(0);
static OWN: AtomicU64 = AtomicU64::new(0);
static ALL: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static LINES: AtomicU64 = AtomicU64::new(0);
static LINE_SUM: AtomicU64 = AtomicU64::new(0);

/// One end of a pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// Something every PC has, by its key.
    Key(u64),
    /// A number that is not of this PC's own part, and nothing has it now.
    Gone(u32),
    /// A thing or a number of this PC's own.
    Own,
}

impl End {
    /// Its word in a sum and in a row.
    pub(super) const fn word(self) -> u64 {
        match self {
            Self::Key(key) => key,
            Self::Gone(number) => NO_MORE | number as u64,
            Self::Own => 0,
        }
    }
}

/// What the pairs of a look come to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Tally {
    pub(super) pairs: u64,
    pub(super) sum: u64,
    pub(super) gone: u64,
    pub(super) own: u64,
}

impl Tally {
    /// One pair more, whichever of its ends comes first and whatever came before.
    pub(super) fn add(&mut self, ends: [End; 2]) {
        if ends.contains(&End::Own) {
            self.own += 1;
        } else if ends.iter().any(|end| matches!(end, End::Gone(_))) {
            self.gone += 1;
        } else {
            let [a, b] = ends.map(End::word);
            self.pairs += 1;
            self.sum = self.sum.wrapping_add(lockstep::mix(lockstep::mix(a.min(b)) ^ a.max(b)));
        }
    }
}

/// Another session begins.
pub(super) fn forget() {
    [&LOOKS, &SO_MANY, &SUM, &GONE, &OWN, &ALL, &FULL, &LINES, &LINE_SUM]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// See the head.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_px_looks", LOOKS.load(Relaxed));
    row.u64("sown_px_pairs", SO_MANY.load(Relaxed)).hex_u64("sown_px_sum", SUM.load(Relaxed));
    row.u64("sown_px_gone", GONE.load(Relaxed)).u64("sown_px_own", OWN.load(Relaxed));
    row.u64("sown_px_all", ALL.load(Relaxed));
    row.u64("sown_px_full", FULL.load(Relaxed));
    row.u64("sown_px_lines", LINES.load(Relaxed)).hex_u64("sown_px_line_sum", LINE_SUM.load(Relaxed));
}

/// Every PC in the same step, between two: the sector `sector` is everybody's again.
pub(super) fn opens(sector: u64) {
    count(&LOOKS);
    let Some(map) = registry::map() else { return };
    ALL.store(0, Relaxed);
    for list in 0..LISTS.len() {
        opens_list(list, sector, map);
    }
}

/// See `opens`; `list`: which of `LISTS`, `map`: where X4 has its things.
fn opens_list(list: usize, sector: u64, map: Address) {
    let found = pairs_with(list, |_| true);
    ALL.fetch_add(found as u64, Relaxed);
    let mut all = Tally::default();
    let in_it = |ends: [Option<Address>; 2]| {
        ends.into_iter().flatten().any(|own| local::sector_key(own.value()) == sector)
    };
    let those = || {
        FOUND[..found].iter().filter_map(|pair| {
            let pair = pair.get();
            let things = pair.map(|number| registry::numbered(map, number).map(Address::of));
            in_it(things).then(|| [end_of(pair[0], things[0]), end_of(pair[1], things[1])])
        })
    };
    those().for_each(|ends| all.add(ends));
    let sum = of_list(list, all.sum);
    for (counter, more) in [(&SO_MANY, all.pairs), (&SUM, sum), (&GONE, all.gone), (&OWN, all.own)] {
        counter.fetch_add(more, Relaxed);
    }
    if !asks::wanted() {
        return;
    }
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_PASSES ").u64("tick", gate::tick()).hex_u64("sector", sector);
        row.u64("list", list as u64).u64("pairs", all.pairs).hex_u64("sum", all.sum).u64("gone", all.gone);
        row.u64("own", all.own).key("of");
        for (_, ends) in (0..SHOWN).zip(those()) {
            let [one, other] = ends.map(End::word);
            row.append_hex_u64(one).append_text(":").append_hex_u64(other).append_text(",");
        }
        true
    });
}

/// Every PC after step `tick`, in a test: what each missile in a sector of everybody's passes through.
pub(super) fn go(tick: u64) {
    if !tick.is_multiple_of(EVERY) || !asks::wanted() {
        return;
    }
    pipe_path::before_lock(); // a pass at work writes what is read here
    let mut many = 0;
    poses::each_body(|_, _, owner| {
        if !missiles::is_one(owner) || !stepped::is_everybodys(local::sector_key(owner.value())) {
            return;
        }
        let runtime = hangs::runtime_of(owner);
        let number = runtime as u32 & universe_id::INDEX_MASK;
        let is_new = !FLYING[..many].iter().any(|own| own.get().0 == number);
        let key = leave::key_by_all(runtime).filter(|_| is_new);
        let Some(key) = key else { return };
        let Some(place) = FLYING.get(many) else { return count(&FULL) };
        place.set((number, key));
        many += 1;
    });
    if many == 0 {
        return;
    }
    let all = &FLYING[..many];
    let Some(map) = registry::map() else { return };
    let mut lines = [(0, 0); MISSILES];
    let mut words = [0_u64; MISSILES];
    for list in 0..LISTS.len() {
        let found = pairs_with(list, |pair| all.iter().any(|own| pair.contains(&own.get().0)));
        for ((own, line), word) in all.iter().zip(&mut lines).zip(&mut words) {
            let others = FOUND[..found].iter().map(Cell::get).filter_map(|pair| other_of(pair, own.get().0));
            let ends = others.map(|other| end_of(other, registry::numbered(map, other).map(Address::of)));
            let ends = ends.inspect(|end| *word = word.wrapping_add(of_list(list, there(*end))));
            let (parts, last) = line_of(ends);
            *line = (line.0 | parts << (32 * list), line.1.max(last));
        }
    }
    for (((_, key), (parts, last)), those) in all.iter().map(Cell::get).zip(lines).zip(words) {
        asks::of_ship(LETTER, key, tick as u32, parts, last);
        count(&LINES);
        // In no order: a PC walks its bodies in its own.
        let word = [key, tick, those].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own));
        LINE_SUM.fetch_add(word, Relaxed);
    }
}

/// The other end of the `pair` of which `number` is one; None: it is neither.
pub(super) fn other_of(pair: [u32; 2], number: u32) -> Option<u32> {
    match pair {
        [one, other] if one == number => Some(other),
        [other, one] if one == number => Some(other),
        _ => None,
    }
}

/// The word of something every PC has in the sum of a missile's line; 0: of anything else.
pub(super) fn there(end: End) -> u64 {
    if let End::Key(key) = end { lockstep::mix(key) } else { 0 }
}

/// What the line of a missile says of all it passes through: how many, with those that are no more, and the largest word.
pub(super) fn line_of(ends: impl Iterator<Item = End>) -> (u64, u64) {
    ends.fold((0, 0), |(parts, last), end| {
        let is_gone = matches!(end, End::Gone(_));
        (parts + 1 + (u64::from(is_gone) << 16), last.max(end.word()))
    })
}

/// The end of a pair with this `number`, which `thing` has now.
fn end_of(number: u32, thing: Option<Address>) -> End {
    match thing {
        Some(thing) => leave::key_by_all(hangs::runtime_of(thing)).map_or(End::Own, End::Key),
        None if is_own(number.into()) => End::Own,
        None => End::Gone(number),
    }
}

/// The sum `own` of the `list` with this place in `LISTS`, so that the same pair in the other list is another one.
pub(super) fn of_list(list: usize, own: u64) -> u64 {
    if list == 0 || own == 0 { own } else { lockstep::mix(own ^ list as u64) }
}

/// Each pair of both lists with a number nothing has now goes to `over`, with what has the lists and where its own is. How many.
pub(super) fn each_over(mut over: impl FnMut(Address, Address, [u32; 2])) -> u64 {
    let settings = image::load_global(&INSTANCE);
    let Some(map) = registry::map().filter(|_| !settings.is_null()) else { return 0 };
    let has = |number: u32| registry::numbered(map, number).is_some();
    let mut all = 0;
    for (list, at) in LISTS.into_iter().enumerate() {
        let found = pairs_with(list, |pair| is_over(pair, has));
        FOUND[..found].iter().for_each(|pair| over(settings, settings.offset(at), pair.get()));
        all += found as u64;
    }
    all
}

/// Nothing has one of the numbers of this `pair`; `has`: something has a number.
pub(super) fn is_over(pair: [u32; 2], has: impl Fn(u32) -> bool) -> bool {
    !pair.into_iter().all(has)
}

/// The pairs of the `list` with this place in `LISTS` that are `wanted` are in `FOUND` now: so many.
fn pairs_with(list: usize, wanted: impl Fn([u32; 2]) -> bool) -> usize {
    let mut found = 0;
    let mut has_room = true;
    let is_whole = each_pair(list, |pair| {
        if !wanted(pair) {
            return;
        }
        match FOUND.get(found) {
            Some(place) => {
                place.set(pair);
                found += 1;
            }
            None => has_room = false,
        }
    });
    if !is_whole || !has_room {
        count(&FULL);
    }
    found
}

/// Every pair of the `list` with this place in `LISTS` goes to `see`, in the order of their numbers; X4 puts none in and takes none
/// out meanwhile. False: it was not read to its end.
fn each_pair(list: usize, see: impl FnMut([u32; 2])) -> bool {
    let settings = image::load_global(&INSTANCE);
    if settings.is_null() {
        return false;
    }
    X4Lock::at(settings.offset(LOCK)).plain(|| walk(settings.offset(LISTS[list]), see))
}

/// The same for the list at `list`, which nobody changes.
pub(super) fn walk(list: Address, mut see: impl FnMut([u32; 2])) -> bool {
    let mut at = list.offset(FIRST).read::<Address>();
    for _ in 0..MOST {
        let Some(own) = at else { return false };
        if own.is_null() || own == list {
            return true;
        }
        let Some(((number, count), (room, apart))) = (own.offset(NUMBER).read::<u32>())
            .zip(own.offset(OTHERS_COUNT).read::<u64>())
            .zip(own.offset(OTHERS_ROOM).read::<u64>().zip(own.offset(OTHERS).read::<Address>()))
        else {
            return false;
        };
        let others = if room == IN_ITSELF { own.offset(OTHERS) } else { apart };
        for i in 0..(count as usize).min(MOST) {
            let Some(other) = others.offset(i * size_of::<u32>()).read::<u32>() else { return false };
            see([number, other]);
        }
        at = behind(own);
    }
    false
}

/// The thing behind the one at `at`: the lowest of the higher ones, else the first above that has it among its lower ones. The
/// list itself has all things there, so it is the last. None: it cannot be read.
fn behind(at: Address) -> Option<Address> {
    let way = |own: Address, to: usize| own.offset(to).read::<Address>();
    let higher = way(at, HIGHER)?;
    let goes_down = !higher.is_null();
    let mut own = if goes_down { higher } else { at };
    for _ in 0..DEEP {
        let next = way(own, if goes_down { LOWER } else { UP })?;
        if goes_down && next.is_null() {
            return Some(own);
        }
        if !goes_down && way(next, LOWER)? == own {
            return Some(next);
        }
        own = next;
    }
    None
}
