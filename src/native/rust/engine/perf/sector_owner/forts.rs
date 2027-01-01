//! THE GUNS OF A STATION WHOSE SECTOR FLIES WHILE ALL PCs LOOK WHETHER IT IS EQUAL (`equal`, `flies`).
//! A sector a player is in goes on through its last turns: the owner's station shoots on, and on the others it stands from the
//! turn that was read to the step all are level. The steps they missed are made up for by the ships' autopilots alone
//! (`missed`), and the looks compared ships alone. So every gun of a station that fights came out of such a hand-over with other
//! times than on its owner's PC, and nobody saw it.
//! MEASURED (gate24-df, kit 0524): sector 4fa79 opened in 1,734 with all its ships equal, and of the 370 guns of its station that
//! waited for their next update not one had the same time on both PCs. The first shot was otherwise in 1,741, the first hit in 1,751 on
//! one PC and in 1,754 on the other, and all else followed. In gate23b-bf and gate23-cf, which stayed in step, nobody fought at that
//! station when the same sector opened.
//! WHAT IS DONE. In a look at a sector that flies each station with guns has a number of its own like a ship, made of its guns
//! alone (own_snap/guns_of.h): when each is updated next, its last shot, magazine, barrels, whom it aims at and how it is turned,
//! what all may shoot at, and with which gun X4 goes on, for it updates 25 in a step. Where that is otherwise the owner tells
//! them with the ships of the round (`again`), and every PC, his too, sets them in the step the ships are put, behind
//! the ships. What was shot meanwhile is over with the next look (`shots`, `missiles`).
//! WHAT THE GUNS MISSED IS NOT SHOT IN ONE GO: they are as they were some steps ago on the owner's PC. A gun whose time has
//! come since then shoots once, on every PC in the same step.
//! In the lists of the looks and in the records a station goes by its key turned over (`name_of`): as a thing of its sector it has
//! a number by its key already, which says only that it is there.
//! IT DOES NOT HOLD A SECTOR FOR EVER: behind `ROUNDS` rounds the looks are about ships alone, as before, and the sector opens.
//! THEN ITS GUNS GET WHAT WAS TOLD LAST ONCE MORE, IN THE STEP THE SECTOR OPENS (row 551). MEASURED (yard551-0595w11-1, both guns'
//! logs): a wharf in a fight was otherwise in every look from round 3 to 6, each time it had been told and set, and the sector
//! opened in 7,774 with four of its guns otherwise, far ones, in their last shot and their aim; 33 steps later one shot on one PC
//! alone and took a number all PCs share. Why such guns do not come equal in flight is not known: READING, X4 updates a far gun
//! by how near somebody is, and that is another level on each PC until the sector is open. Behind the opening it is the same one.
//! So every PC keeps the last piece of a station, and where the looks have left the stations of a sector out it is put again in the
//! opening's step, on its owner's PC, too. What those guns did since, some seventy steps, is undone, as by every put before it, and
//! what they shot since, each PC its own, is over there as at a look (`shots::opened`).
//! `sown_fg_last`: stations so set, and `sown_fg_last_sum`, which, when and what they were then: the same on every PC, and above 0
//! this was needed and stands. `sown_fg_last_full` must stay 0: a piece without room. `X4MP_STATION_GUNS_LAST=0`: counted and left.
//! In a sector that stands nobody shoots between the turn, which tells the guns, and the opening: nothing is done there.
//! NOT COVERED: what its guns do while a sector goes on behind its opening (`mend`), and a MISSILE a left-out station sent off
//! between the last look and the opening, which is there on one PC alone. A station's hull and shields: `wounds`.
//!
//! `sown_fg_told`: stations whose guns were told and set, `sown_fg_sum`: which, when, and what they were then: the same on every PC,
//! and above 0 they say that this stands. `sown_fg_looks`: numbers made of a station, the same too. `sown_fg_left`: looks that left
//! stations out behind those rounds, the same: the ships took longer than that, and the guns may have opened otherwise. No fault by
//! itself: one only where `guns` is unlike in the row of that opening (`sums`, a test's). `sown_fg_guns`: guns set,
//! `sown_fg_absent`: those told and not here, must be 0, `sown_fg_failed`: stations that could not be read, written or set, must
//! be 0, and `sown_fg_us`, the longest time one took: each PC's own.
//! WHICH GUN AND WHICH WORD (row 584). `sown_fg_sum` was unlike on two PCs from the first setting on in one game (builtmad569-0595w15,
//! 3,020), where no gun was missing: something of a gun is not what was told once all of it is set. So where a test's log is asked
//! for (check=true) the guns are written down once more behind a setting, and each word that is otherwise than told has a line `c`
//! there, on the PC where it is so: the gun, `FIELDS` and which of its records, what was told and what is there.
//! `sown_fg_unlike` counts these words, each PC's own. Nothing hangs on them.
use core::ffi::CStr;
use core::iter;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::{Address, Cell, Row, gate, guard, lockstep, net, os, registry};

use super::events::count;
use super::{again, asks, hangs, leave, level, loaded, local, pieces, pilot, shots, stores};

/// X4's number for what can have guns, a `defensible` (its test of that, 0x126690).
const ARMED: i32 = 0x23;
/// Things between a gun and its station, at most.
const LINKS: usize = 32;
/// Stations with guns in one sector, at most; the others are not looked at.
const STATIONS: usize = 64;
/// Objects under one station, at most,
const OBJECTS: usize = 1 << 15;
/// and its guns, itself among them.
const GUNS: usize = 1 << 12;
/// Rounds in which stations are looked at. One that is otherwise still has no more, or it alone would keep a player waiting.
pub(super) const ROUNDS: u32 = 6;
/// What the piece of a station begins with, "SOFORT01": a ship's begins with its key.
const MAGIC: u64 = 0x3130_5452_4f46_4f53;
/// That, its key, and the bytes of what C wrote.
const HEAD: usize = 3 * size_of::<u64>();

/// The objects under the station that is read now, on the frame thread,
static UNDER: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];
/// and it and its guns.
static OWN: [Cell<u64>; GUNS] = [const { Cell::new(0) }; GUNS];

/// The switch: `0`, what the looks left out stays as it is.
const LAST_SWITCH: &CStr = c"X4MP_STATION_GUNS_LAST";
/// Stations whose last piece is kept, at most,
pub(super) const LASTS: usize = 8;
/// and the words one has room for: a station's 370 guns take some 130 KB.
const LAST_WORDS: usize = 1 << 15;
/// The kept ones: the sector, the station's key and the bytes of its piece; a key of 0: a free place.
static LAST: [Cell<(u64, u64, usize)>; LASTS] = [const { Cell::new((0, 0, 0)) }; LASTS];
/// The pieces.
static LAST_ROOM: [[Cell<u64>; LAST_WORDS]; LASTS] = [const { [const { Cell::new(0) }; LAST_WORDS] }; LASTS];
/// The sectors whose stations the looks have left out; 0: a free place.
static LEFT_OUT: [Cell<u64>; LASTS] = [const { Cell::new(0) }; LASTS];
/// See `LAST_SWITCH`.
static LAST_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static LAST_SET: AtomicU64 = AtomicU64::new(0);
static LAST_SUM: AtomicU64 = AtomicU64::new(0);
static LAST_FULL: AtomicU64 = AtomicU64::new(0);

/// Stations whose guns were set,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// one number of them in their order,
static SUM: AtomicU64 = AtomicU64::new(0);
/// numbers made of a station in a look,
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// and looks without them.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Guns that were set here,
static SET: AtomicU64 = AtomicU64::new(0);
/// those told that are not here,
static ABSENT: AtomicU64 = AtomicU64::new(0);
/// stations that could not be read, written or set,
static FAILED: AtomicU64 = AtomicU64::new(0);
/// and the longest time one took, in microseconds.
static US: AtomicU64 = AtomicU64::new(0);

/// Words of guns that were otherwise than told behind a setting.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// Words of one record (own_snap/drives_of.h): the gun's key, its last shot, a number of what it aims with, a barrel, whom it aims at,
/// a barrel, its magazine and how it stands, its next update.
pub(super) const FIELDS: usize = 8;
/// Bytes C has behind the records: how many, the step and a mark.
pub(super) const TAIL: usize = 24;
/// Lines of one setting, at most.
const LINES: usize = 24;
/// The letter of these lines.
const LETTER: u8 = b'c';
/// The guns as they are behind a setting, in a test.
static AGAIN: [Cell<u64>; LAST_WORDS] = [const { Cell::new(0) }; LAST_WORDS];

/// Another session begins.
pub(super) fn forget() {
    UNLIKE.store(0, Relaxed);
    let all = [&TOLD, &SUM, &LOOKS, &LEFT, &SET, &ABSENT, &FAILED, &US, &LAST_SET, &LAST_SUM, &LAST_FULL];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.iter().for_each(|own| own.set((0, 0, 0)));
    LEFT_OUT.iter().for_each(|own| own.set(0));
    let mut text = [0; 4];
    let length = net::environment_variable(LAST_SWITCH, &mut text);
    LAST_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// What the station with this key goes by in a look and in its record.
pub(super) const fn name_of(key: u64) -> u64 {
    !key
}

/// The key of the station that goes by `name`; None: it is the key of a ship, or of what is gone.
pub(super) fn key_of(name: u64) -> Option<u64> {
    let is_one = |key: &u64| leave::here(*key).is_some_and(|own| !pilot::is_ship(own));
    Some(name_of(name)).filter(|key| leave::here(name).is_none() && is_one(key))
}

/// Look number `round` of a hand-over is about stations, too. Counts those that are not.
pub(super) fn are_in(round: u32) -> bool {
    let is_so = round <= ROUNDS;
    LEFT.fetch_add((!is_so).into(), Relaxed);
    is_so
}

/// The live object with this runtime ID is no ship: in a look's list it is a station.
pub(super) fn is_one(runtime: u64) -> bool {
    registry::find(runtime).map(Address::of).is_some_and(|own| !pilot::is_ship(own))
}

/// Whose gun the live object at `gun` is: the next one over it that can have some.
pub(super) fn holder_of(gun: Address) -> Option<Address> {
    let up = |at: &Address| Some(hangs::parent_of(*at)).filter(|up| !up.is_null());
    let is_armed = |own: &Address| own.component().and_then(|own| own.is_class(ARMED)) == Some(true);
    iter::successors(up(&gun), up).take(LINKS).find(is_armed)
}

/// Runtime IDs, each once, in the order they came.
pub(super) struct Found<const N: usize> {
    /// They,
    all: [u64; N],
    /// and how many.
    count: usize,
}

impl<const N: usize> Found<N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { all: [0; N], count: 0 }
    }

    /// One that was met: it is kept if it is new and has room. Guns of one station come one behind the other.
    pub(super) fn meets(&mut self, own: u64) {
        if !self.all().iter().rev().any(|&other| other == own)
            && let Some(to) = self.all.get_mut(self.count)
        {
            *to = own;
            self.count += 1;
        }
    }

    /// All of them.
    pub(super) fn all(&self) -> &[u64] {
        &self.all[..self.count]
    }
}

/// The stations of a sector with guns, as a walk through it meets those.
pub(super) type Stations = Found<STATIONS>;

/// The live object at `own`, which is in no ship, is one of a sector's: if it is a gun its station is among `stations`.
pub(super) fn met(stations: &mut Stations, own: Address) {
    if let Some(holder) = Some(own).filter(|&own| level::is_gun(own)).and_then(holder_of) {
        stations.meets(hangs::runtime_of(holder));
    }
}

/// The live `station`, or a ship, and its guns into `OWN`: their runtime IDs. None: X4 keeps them otherwise, or they are
/// too many.
pub(super) fn guns_of(station: Address) -> Option<&'static [u64]> {
    let count = pieces::under(station, &UNDER)?;
    let is_its = |own: &Address| level::is_gun(*own) && holder_of(*own) == Some(station);
    let guns = UNDER[..count].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let mut all = 0;
    for own in iter::once(station).chain(guns.filter(is_its)) {
        OWN.get(all)?.set(hangs::runtime_of(own));
        all += 1;
    }
    Some(slice(OWN.as_ptr().cast::<u64>(), all))
}

/// `what` came of a station since the count `from`: how long it took, and whether it was anything.
fn done<T>(from: i64, what: Option<T>) -> Option<T> {
    US.fetch_max(pieces::us_since(from), Relaxed);
    FAILED.fetch_add(what.is_none().into(), Relaxed);
    what
}

/// One number of the guns of the station with this runtime ID, and two bits of its parts, as `equal` has them of a ship.
/// None: they could not be read.
pub(super) fn number(runtime: u64) -> Option<(u32, u64)> {
    let from = os::performance_counter();
    count(&LOOKS);
    let guns = registry::find(runtime).map(Address::of).and_then(guns_of);
    done(from, guns.and_then(pieces::guns))
}

/// Write the guns of the station with this key down as they are after step `tick`; the bytes, None: it could not be done.
pub(super) fn write(room: &mut [u8], key: u64, tick: u64) -> Option<usize> {
    let from = os::performance_counter();
    done(from, written(room, key, tick))
}

/// See `write`.
fn written(room: &mut [u8], key: u64, tick: u64) -> Option<usize> {
    let guns = guns_of(leave::here(key)?)?;
    let (head, rest) = room.split_at_mut_checked(HEAD)?;
    let bytes = pieces::guns_state(guns, tick, rest)?;
    let loaded = loaded::write(guns, rest.get_mut(bytes..)?)?;
    begins(head, key, bytes);
    Some(HEAD + bytes + loaded)
}

/// The `head` of a piece of the station `key` with so many `bytes` of C's.
pub(super) fn begins(head: &mut [u8], key: u64, bytes: usize) {
    for (to, own) in head.chunks_exact_mut(size_of::<u64>()).zip([MAGIC, key, bytes as u64]) {
        to.copy_from_slice(&own.to_le_bytes());
    }
}

/// The key of a piece `write` wrote, what C wrote, and what is loaded; None: it is another one, a ship's.
pub(super) fn read(piece: &[u8]) -> Option<(u64, &[u8], &[u8])> {
    let (head, rest) = piece.split_at_checked(HEAD)?;
    let word = |at: usize| Some(u64::from_le_bytes(*head.get(at * size_of::<u64>()..)?.first_chunk()?));
    let (state, loaded) = rest.split_at_checked(usize::try_from(word(2)?).ok()?)?;
    (word(0)? == MAGIC).then_some((word(1)?, state, loaded))
}

/// The piece is a station's.
pub(super) fn is_piece(piece: &[u8]) -> bool {
    read(piece).is_some()
}

/// Every PC, its owner's too, in the step the ships of its round are put, behind them: the guns are what `piece` says. What
/// they are then, in one number, as `pieces::put_staying` says it; None: the station is not here, or it could not be done.
pub(super) fn put(piece: &[u8]) -> Option<[u64; 2]> {
    let (key, number) = set(piece)?;
    keeps(key, piece);
    count(&TOLD);
    SUM.store(again::sum(SUM.load(Relaxed), key, gate::tick(), number.into()), Relaxed);
    Some([lockstep::mix(number.into()), 0])
}

/// The guns are what `piece` says: the key of their station and one number of what they are then. None: see `put`.
fn set(piece: &[u8]) -> Option<(u64, u32)> {
    let from = os::performance_counter();
    let is_set = read(piece).and_then(|(key, state, loaded)| {
        let guns = guns_of(leave::here(key)?)?;
        local::written(true);
        let absent = guard::finally(|| pieces::guns_set(state), || local::written(false))?;
        if !stores::set(loaded) {
            return None;
        }
        ABSENT.fetch_add(absent, Relaxed);
        SET.fetch_add(guns.len() as u64 - 1, Relaxed);
        let (number, _) = pieces::guns(guns)?;
        if asks::wanted() {
            log_unlike(guns, state);
        }
        Some((key, number))
    });
    done(from, is_set)
}

/// The words of `told`, as C writes guns down, that are others in `here`: the gun, which word of which of its records, counted from 0 in
/// `FIELDS` and above, what was told and what is here. A record that is not there at all has the key itself for its word.
pub(super) fn unlike<'a>(
    told: &'a [u8],
    here: &'a [u8],
) -> impl Iterator<Item = (u64, usize, [u64; 2])> + 'a {
    let records = |from: &'a [u8]| {
        let body = from.len().saturating_sub(TAIL);
        from[..body].chunks_exact(FIELDS * size_of::<u64>()).map(words)
    };
    records(told).enumerate().flat_map(move |(at, one)| {
        let of_gun = |own: &[u64; FIELDS]| own[0] == one[0];
        let nth = records(told).take(at).filter(of_gun).count();
        let other = records(here).filter(of_gun).nth(nth);
        let first = usize::from(other.is_some()); // the key is the same then
        let other = other.unwrap_or([0; FIELDS]);
        let last = if first == 0 { 1 } else { FIELDS };
        (first..last)
            .filter(move |&word| one[word] != other[word])
            .map(move |word| (one[0], nth * FIELDS + word, [one[word], other[word]]))
    })
}

/// The words of one record.
fn words(record: &[u8]) -> [u64; FIELDS] {
    let (all, _) = record.as_chunks::<8>();
    core::array::from_fn(|at| all.get(at).map_or(0, |own| u64::from_le_bytes(*own)))
}

/// A test's log gets what these `guns` have otherwise than `told`, right behind their setting.
fn log_unlike(guns: &[u64], told: &[u8]) {
    let room = slice_mut(AGAIN.as_ptr().cast::<u8>().cast_mut(), size_of_val(&AGAIN));
    let Some(bytes) = pieces::guns_state(guns, gate::tick(), room) else { return };
    for (line, (gun, word, [told, here])) in unlike(told, &room[..bytes]).enumerate() {
        count(&UNLIKE);
        if line < LINES {
            asks::of_ship(LETTER, gun, word as u32, told, here);
        }
    }
}

/// Where the piece of the station `key` goes among those kept: in its own place, else in a free one.
pub(super) fn place_for(kept: &[Cell<(u64, u64, usize)>], key: u64) -> Option<usize> {
    let of = |key: u64| kept.iter().position(|own| own.get().1 == key);
    of(key).or_else(|| of(0))
}

/// Every PC, as the guns of the station with this key were put: its `piece` is the last one.
fn keeps(key: u64, piece: &[u8]) {
    let sector = leave::here(key).map_or(0, |own| local::sector_key(own.value()));
    let Some(at) = place_for(&LAST, key).filter(|_| piece.len() <= LAST_WORDS * size_of::<u64>()) else {
        LAST.iter().filter(|own| own.get().1 == key).for_each(|own| own.set((0, 0, 0))); // an older one is not the last
        return count(&LAST_FULL);
    };
    slice_mut(LAST_ROOM[at].as_ptr().cast::<u8>().cast_mut(), piece.len()).copy_from_slice(piece);
    LAST[at].set((sector, key, piece.len()));
}

/// Every PC in the same step: a look at the flying sector with this key is not about its stations any more.
pub(super) fn leaves_out(sector: u64) {
    if !LEFT_OUT.iter().any(|own| own.get() == sector)
        && let Some(free) = LEFT_OUT.iter().find(|own| own.get() == 0)
    {
        free.set(sector);
    }
}

/// Every PC, in the step the sector with this key opens: see the head. What was kept for it goes.
pub(super) fn opens(sector: u64) {
    let left = LEFT_OUT.iter().filter(|own| own.get() == sector);
    let was_left = left.inspect(|own| own.set(0)).count() != 0;
    let mut is_set = false;
    for (own, room) in LAST.iter().zip(&LAST_ROOM) {
        let (_, key, bytes) = own.get();
        if key == 0 || own.get().0 != sector {
            continue;
        }
        if was_left {
            count(&LAST_SET);
            let piece = slice(room.as_ptr().cast::<u8>(), bytes);
            let is_on = LAST_ON.load(Relaxed);
            is_set |= is_on;
            let number = if is_on { set(piece).map_or(0, |(_, number)| number) } else { 0 };
            LAST_SUM.store(again::sum(LAST_SUM.load(Relaxed), key, gate::tick(), number.into()), Relaxed);
        }
        own.set((0, 0, 0));
    }
    if is_set {
        shots::opened(sector, gate::tick());
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_fg_last", LAST_SET.load(Relaxed)).hex64("sown_fg_last_sum", LAST_SUM.load(Relaxed));
    row.u64("sown_fg_last_full", LAST_FULL.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_fg_told", TOLD.load(Relaxed)).hex64("sown_fg_sum", SUM.load(Relaxed));
    row.u64("sown_fg_looks", LOOKS.load(Relaxed)).u64("sown_fg_left", LEFT.load(Relaxed));
    row.u64("sown_fg_guns", SET.load(Relaxed)).u64("sown_fg_absent", ABSENT.load(Relaxed));
    row.u64("sown_fg_unlike", UNLIKE.load(Relaxed));
    row.u64("sown_fg_failed", FAILED.load(Relaxed)).u64("sown_fg_us", US.load(Relaxed));
}
