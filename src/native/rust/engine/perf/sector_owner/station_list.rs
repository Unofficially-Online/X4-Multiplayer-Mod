//! ALL STATIONS AND BUILDING SITES OF THE GALAXY, FOR A TEST'S LOG, once in a round of turns on every PC.
//! The check of every step has never held a station, and the slow one leaves out each sector that has or had an owner. So a
//! station could stand in another zone on another PC and nobody saw it. MEASURED (rs-E-0536): the computer's factions began two
//! factories in other places on the two PCs in 9,305 and 9,329, and the game went on for 15,700 steps with every check alike.
//! WHAT IS WRITTEN, the row SECTOR_OWNER_STATIONS: how many there are, how many of them are sites, one number of them all and one
//! for each of `GROUPS` groups by key; and behind it each that is otherwise than in this PC's list a round ago, with its sector,
//! its zone, one number for where the zone and it stand, one for whose it is, its state, and how many of its parts stand of how
//! many it has. The first list has the numbers alone. A reader puts the rows of a PC together and compares what comes out
//! (rigs/share-audit/stations.py).
//! WHAT ONE PC WORKS OUT ALONE COMES TO THE OTHERS WITH THE TURNS, so a state or a number of parts may be otherwise for one list.
//! One that is otherwise in two lists behind each other, and any other sector, zone, place or owner, is a fault.
//! Not covered: what a station has in stock, its people, its plan and its offers. Missions on offer have a row of their own.
//! It only reads, and only in a game whose log is full (X4LS_LOG_ROWS) or has the sums (`check=true`).
use core::cmp::Ordering;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{class_id, component, zone};
use x4::{Address, Cell, Row, image, lockstep, os};

use super::{PLAN, built, hands, leave, persons, pieces};

/// Stations and sites in one list, at most; X4's busy save has 2,344.
const MOST: usize = 1 << 13;
/// A PC's list has so many numbers, each of the keys with one rest.
pub(super) const GROUPS: usize = 32;
/// Letters of a row, at most: X4's log cuts a line at 8,191,
const ROW: usize = 8000;
/// and one station needs so many of them, at most.
const LINE: usize = 160;
/// X4's class of building sites, by where its functions stand (9.00).
const SITE: usize = 0x2aa_ca18;

/// A station or a building site.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Stands {
    /// Its key,
    pub(super) key: u64,
    /// its sector's
    pub(super) sector: u64,
    /// and its zone's.
    pub(super) zone: u64,
    /// One number for where its zone stands and where it stands in there,
    pub(super) place: u32,
    /// one for whose it is,
    pub(super) owner: u32,
    /// X4's word for whether it stands (0), is a wreck (1) or in work (2),
    pub(super) state: u32,
    /// and how many of its parts stand, and how many it has.
    pub(super) parts: [u32; 2],
}

impl Stands {
    /// None.
    const NONE: Self = Self { key: 0, sector: 0, zone: 0, place: 0, owner: 0, state: 0, parts: [0; 2] };

    /// All of it in one number.
    fn number(&self) -> u32 {
        let [some, all] = self.parts.map(u64::from);
        let own = [
            self.key,
            self.sector,
            self.zone,
            self.place.into(),
            self.owner.into(),
            self.state.into(),
            some,
            all,
        ];
        own.into_iter().fold(1, |sum, word| lockstep::mix(sum ^ word)) as u32
    }
}

/// This list and the one before, in turn,
static LISTS: [[Cell<Stands>; MOST]; 2] = [const { [const { Cell::new(Stands::NONE) }; MOST] }; 2];
/// and how many are in each.
static COUNTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Lists made so far; the last one stands in `LISTS` by its last bit,
static MADE: AtomicUsize = AtomicUsize::new(0);
/// the step it is of,
static TICK: AtomicU64 = AtomicU64::new(0);
/// the sites in it,
static SITES: AtomicUsize = AtomicUsize::new(0);
/// stations without room there, must be 0,
static FULL: AtomicUsize = AtomicUsize::new(0);
/// microseconds it took,
static US: AtomicU64 = AtomicU64::new(0);
/// rows written of it, and lines in them.
static ROWS: AtomicUsize = AtomicUsize::new(0);
/// See `ROWS`.
static LINES: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    COUNTS.iter().chain([&MADE, &SITES, &FULL, &ROWS, &LINES]).for_each(|own| own.store(0, Relaxed));
    [&TICK, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The live `object` is a station; else whether it is a building site.
fn is_site(object: Address) -> Option<bool> {
    if object.component()?.is_class(class_id::proposed::STATION as i32) == Some(true) {
        return Some(false);
    }
    (image::rva900_of(object.load_plain::<Address>()) == SITE).then_some(true)
}

/// The key of the live `object`; 0: it has none.
fn key_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_by_all).unwrap_or(0)
}

/// What the live `own` is in the `zone` of the `sector`, which stands at `place`.
fn stands(own: Address, sector: u64, zone: u64, place: u64) -> Stands {
    let mut parts = [0; 2];
    for part in built::children(own) {
        parts[0] += u32::from(built::stands(part));
        parts[1] += 1;
    }
    Stands {
        key: key_of(own),
        sector,
        zone,
        place: lockstep::mix(place ^ persons::placed(own).unwrap_or(0)) as u32,
        owner: hands::owner_of(own) as u32,
        state: own.offset(component::CREATION_MODE).load_plain::<u32>(),
        parts,
    }
}

/// Goes through all sectors of the plan: a new list, of the step `tick`.
fn list(tick: u64) {
    let from = os::performance_counter();
    let made = MADE.fetch_add(1, Relaxed) + 1;
    let room = &LISTS[made % 2];
    let [mut count, mut sites, mut full] = [0; 3];
    let is_zone =
        |own: &Address| own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
    for key in (0..PLAN.count()).filter_map(|at| PLAN.named(at)).map(|(key, _)| key) {
        for zone in leave::here(key).into_iter().flat_map(built::children).filter(is_zone) {
            let (name, place) = (key_of(zone), persons::placed(zone).unwrap_or(0));
            for (own, is_site) in built::children(zone).filter_map(|own| Some((own, is_site(own)?))) {
                let Some(to) = room.get(count) else {
                    full += 1;
                    continue;
                };
                to.set(stands(own, key, name, place));
                count += 1;
                sites += usize::from(is_site);
            }
        }
    }
    slice_mut(room.as_ptr().cast::<Stands>().cast_mut(), count).sort_unstable_by_key(|own| own.key);
    COUNTS[made % 2].store(count, Relaxed);
    [(&SITES, sites), (&FULL, full), (&ROWS, 0), (&LINES, 0)]
        .into_iter()
        .for_each(|(to, own)| to.store(own, Relaxed));
    TICK.store(tick, Relaxed);
    US.store(pieces::us_since(from), Relaxed);
}

/// The last list, or the one before.
fn all(last: bool) -> impl Iterator<Item = Stands> {
    let which = (MADE.load(Relaxed) + usize::from(!last)) % 2;
    LISTS[which].iter().take(COUNTS[which].load(Relaxed)).map(Cell::get)
}

/// What is otherwise in `new` than in `old`, both in the order of their keys: the key, and what it is now; None: it is gone.
pub(super) fn changes(
    old: impl Iterator<Item = Stands>,
    new: impl Iterator<Item = Stands>,
) -> impl Iterator<Item = (u64, Option<Stands>)> {
    let (mut old, mut new) = (old.peekable(), new.peekable());
    core::iter::from_fn(move || {
        loop {
            let order = match (old.peek(), new.peek()) {
                (None, None) => return None,
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(was), Some(is)) => was.key.cmp(&is.key),
            };
            let was = if order.is_le() { old.next() } else { None };
            let is = if order.is_ge() { new.next() } else { None };
            if was != is {
                return was.or(is).map(|own| (own.key, is));
            }
        }
    })
}

/// One number of `all` of them, and one for each group.
pub(super) fn numbers(all: impl Iterator<Item = Stands>) -> (u32, [u32; GROUPS]) {
    let mut groups = [0_u32; GROUPS];
    for own in all {
        let group = &mut groups[own.key as usize % GROUPS];
        *group = group.wrapping_add(own.number());
    }
    (groups.iter().fold(1, |sum, &own| lockstep::mix(u64::from(sum) << 32 | u64::from(own)) as u32), groups)
}

/// The line of one that is otherwise.
pub(super) fn write(row: &mut Row<'_>, key: u64, own: Option<Stands>) {
    row.append_text(" *").append_hex_u64(key).append_text(":");
    let Some(own) = own else {
        row.append_text("gone");
        return;
    };
    row.append_hex_u64(own.sector)
        .append_text("/")
        .append_hex_u64(own.zone)
        .append_text("/")
        .append_hex(own.place);
    row.append_text("/").append_hex(own.owner).append_text("/").append_uint(own.state);
    row.append_text("/").append_uint(own.parts[0]).append_text(".").append_uint(own.parts[1]);
}

/// The next row of the list of the step `tick`, if that ends a round of `every`; its letters, 0: there is none, or no more.
fn take(tick: u64, every: u64, out: &mut [u8]) -> usize {
    let room = out.len().min(ROW);
    if every == 0 || !tick.is_multiple_of(every) || PLAN.count() == 0 || room < 8 * LINE {
        return 0;
    }
    if TICK.load(Relaxed) != tick {
        list(tick);
    }
    let is_first = MADE.load(Relaxed) == 1;
    let (rows, written) = (ROWS.load(Relaxed), LINES.load(Relaxed));
    let mut left =
        changes(all(false), all(true)).skip(written).take(if is_first { 0 } else { usize::MAX }).peekable();
    if rows > 0 && left.peek().is_none() {
        return 0;
    }
    let mut row = Row::begin(out);
    row.append_text("tick=").append_u64(tick).append_text(" row=").append_u64(rows as u64);
    if rows == 0 {
        let (sum, groups) = numbers(all(true));
        row.append_text(" all=").append_u64(all(true).count() as u64);
        row.append_text(" sites=").append_u64(SITES.load(Relaxed) as u64);
        row.append_text(" full=").append_u64(FULL.load(Relaxed) as u64);
        row.append_text(" us=").append_u64(US.load(Relaxed));
        row.append_text(" sum=").append_hex(sum).append_text(" groups=");
        for (at, own) in groups.into_iter().enumerate() {
            row.append_text(if at > 0 { "," } else { "" }).append_hex(own);
        }
    }
    let mut lines = 0;
    while row.len() + LINE < room
        && let Some((key, own)) = left.next()
    {
        write(&mut row, key, own);
        lines += 1;
    }
    ROWS.store(rows + 1, Relaxed);
    LINES.store(written + lines, Relaxed);
    row.len()
}

/// What C asks behind a step of a test (session/own_snap).
mod to_c {
    x4::c_api_function! { [] x4sown stations_take(tick: u64, every: u64, out: *mut u8, capacity: usize) -> usize =
    super::take(tick, every, x4::c::slice_mut(out, capacity)) }
}
