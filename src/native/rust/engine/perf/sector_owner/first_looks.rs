//! WHAT THE RADARS OF A SECTOR DO BEHIND ITS OPENING, one by one, for a test's log (row 162).
//! `knew` counts the contacts that are new at the radars' first looks. MEASURED (loop3-0562-newborn): the sector 9f3 was PC 2's
//! and opened in 1,833. On PCs 1 and 3 every radar looked within 40 steps; on PC 2 that of one frigate did not, and PC 2 heard of
//! 26 contacts fewer. It hung on a thing with the nearness 2 there. How that was on the other PCs no row said.
//! READING of X4: its thread for the radars goes through a list of sectors, and of zones in each. A zone gets in there when its
//! nearness rises above 7 and is taken out when it falls to 7 or less, both by way of a list of its own that the next frame empties,
//! first that of the fallen. One that has fallen and rises again before that is not put into the other, and is gone then.
//! THE ROW: `SECTOR_OWNER_PEOPLE` with `looks` in place of `age`: the sector, the step it opened in, and its radars:
//! ` key:zone/near/marks:after/zone/near/marks/news`. First as they are in the step of the opening: what the ship or station hangs
//! on, how near somebody is to that, and where X4's thread has it. Then how many steps later the radar looked, and the same again
//! then, with the number of new contacts; `-`: it had not looked `knew::LOOKS_WITHIN` steps behind the opening.
//! The marks, added up: 1, X4's thread has the sector; 2, and that zone in it; 4, it is about to get the zone; 8, about to lose it.
//! WHAT HANGS ON SOMETHING IN A ZONE. READING (0x10b34c0): from each of its zones the thread goes down the lists X4 publishes of what a
//! thing holds, not the live ones, so what is missing in one is neither asked nor seen, with all it holds. Something new in a thing
//! makes that list old (0x3d7010), but nothing asks for a new one, and what is far away X4 publishes seldom. MEASURED
//! (tbr162-0566-looks): the sector 436 opened in 2,087, and on PC 1, which had worked it out, four ships did not look, and nine others
//! heard of exactly four fewer; each of the four hung on a thing of its own that was in none of the thread's zones by itself.
//! So there are four marks more: 16, the published list of what it hangs on has it; 32, and what that hangs on has that, and so on up
//! to the zone; 64, X4 knows that the first of these lists is old; 128, it hangs on something in the zone, not on the zone.
//! The marks 1 to 8 are of the zone in any case.
//! In front of them `full`: radars of this game so far that had no room here, so one looked for may be missing where that is above 0.
//! It only reads, between two steps, and only when the log is full. X4 changes these lists in the frame that steps (READING, 0x10b12c0),
//! never in the thread that goes through them.
//! Each PC's own: nothing is worked out with it. Not covered: radars without room here (`LOOKS`), and those of a sector that has an
//! owner again before.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::{component, gravidar, gravidar_sector_entry, gravidar_zone_group};
use x4::{Address, Cell, Row, image};

use super::{attention, knew, leave, underway};

/// Radars of the last openings, at most: the busiest sector has some 700.
const LOOKS: usize = 1 << 11;
/// Letters of a row, at most, see `people_list`,
const ROW: usize = 7900;
/// and one radar needs so many of them, at most.
const LINE: usize = 100;

/// See above: X4's thread has the sector,
pub(super) const HAS_SECTOR: u8 = 1;
/// and the zone in it,
pub(super) const HAS_ZONE: u8 = 2;
/// is about to get it,
pub(super) const GETS: u8 = 4;
/// or about to lose it.
pub(super) const LOSES: u8 = 8;
/// What X4 publishes of the thing it hangs on has it,
pub(super) const LISTED: u8 = 16;
/// and each thing from there up to the zone is in what is published of the next,
pub(super) const REACHED: u8 = 32;
/// the first of these lists is old,
pub(super) const OLD: u8 = 64;
/// and that thing is no zone itself.
pub(super) const INSIDE: u8 = 128;

/// In a thing's published bank: what of it X4 has to publish anew,
const DUE: usize = 0x3c;
/// and the bit there for what hangs on it (READING, 0x3d46b0).
const DUE_CHILDREN: u32 = 2;

/// What a ship or station hangs on, and how that stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hangs {
    pub(super) zone: u64,
    pub(super) near: u8,
    pub(super) marks: u8,
}

impl Hangs {
    const NOWHERE: Self = Self { zone: 0, near: 0, marks: 0 };
}

/// One radar behind an opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look {
    /// Whose it is, by runtime ID and by key,
    pub(super) runtime: u64,
    pub(super) key: u64,
    pub(super) sector: u64,
    /// the step its sector opened in, and how it stood then,
    pub(super) opened: u64,
    pub(super) began: Hangs,
    /// how it stood at its first look, and how many steps later that was: None, not yet,
    pub(super) then: Hangs,
    pub(super) after: Option<u16>,
    /// and whom it saw then that it had not known.
    pub(super) news: u16,
    /// It is ready for the log: it has looked, or has been waited for.
    pub(super) is_done: bool,
}

impl Look {
    const NONE: Self = Self {
        runtime: 0,
        key: 0,
        sector: 0,
        opened: 0,
        began: Hangs::NOWHERE,
        then: Hangs::NOWHERE,
        after: None,
        news: 0,
        is_done: false,
    };
}

/// The radars of the last openings, those that opened first first,
static ALL: [Cell<Look>; LOOKS] = [const { Cell::new(Look::NONE) }; LOOKS];
/// how many, and how many of them stand in the log.
static USED: AtomicUsize = AtomicUsize::new(0);
/// See `USED`.
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
/// Radars there was no room for.
static FULL: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&USED, &WRITTEN, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Whether the vector of things at `list` has `one`.
fn has(list: Address, one: Address, stride: usize) -> bool {
    let [from, to] = list.load_plain::<[usize; 2]>();
    (from..to).step_by(stride).any(|at| Address::new(at).load_plain::<Address>() == one)
}

/// Where X4's thread for the radars has the live `zone`.
fn marks_of(zone: Address) -> u8 {
    let all = image::load_global(&gravidar::global::INSTANCE);
    if all.is_null() {
        return 0;
    }
    let word = size_of::<Address>();
    let mut marks = 0;
    if has(all.offset(gravidar::PENDING_ACTIVE_SOURCES), zone, word) {
        marks |= GETS;
    }
    if has(all.offset(gravidar::PENDING_REMOVED_SOURCES), zone, word) {
        marks |= LOSES;
    }
    let [from, to] = all.offset(gravidar::SECTOR_LIST).load_plain::<[usize; 2]>();
    let entry = (from..to).step_by(gravidar::SECTOR_ENTRY_SIZE as usize).map(Address::new).find(|entry| {
        let sector = entry.load_plain::<Address>();
        attention::chain(zone).any(|own| own == sector)
    });
    if let Some(entry) = entry {
        marks |= HAS_SECTOR;
        let stride = gravidar_zone_group::proposed::SIZE as usize;
        if has(entry.offset(gravidar_sector_entry::GROUPS), zone, stride) {
            marks |= HAS_ZONE;
        }
    }
    marks
}

/// The live thing at `own` is a zone, or what those are in.
fn is_space(own: Address) -> bool {
    own.component().and_then(|own| own.is_class(attention::SPACE)) == Some(true)
}

/// What X4 publishes of what the live `object` hangs on, `up`, and of all that is in.
fn lists_of(object: Address, up: Address) -> u8 {
    let published = image::read_global::<u32>(&component::global::VIEW_CACHE_INDEX).unwrap_or(0) & 1;
    let bank = published as usize * component::VIEW_CACHE_STRIDE;
    let is_listed = |own: Address| {
        attention::parent_of(own).is_some_and(|up| {
            has(up.offset(component::proposed::VIEW_CHILDREN + bank), own, size_of::<Address>())
        })
    };
    let due = up.offset(component::VIEW_CACHE + bank + DUE).load_plain::<u32>();
    [
        (LISTED, is_listed(object)),
        (REACHED, attention::chain(up).take_while(|&own| !is_space(own)).all(is_listed)),
        (OLD, due & DUE_CHILDREN != 0),
        (INSIDE, !is_space(up)),
    ]
    .into_iter()
    .filter(|own| own.1)
    .fold(0, |sum, own| sum | own.0)
}

/// How the live ship or station at `object` stands.
fn hangs(object: Address) -> Hangs {
    attention::parent_of(object).map_or(Hangs::NOWHERE, |up| {
        let zone = attention::chain(up).find(|&own| is_space(own)).unwrap_or(up);
        Hangs {
            zone: leave::key_by_all(attention::runtime_of(up)).unwrap_or(0),
            near: attention::here(up).clamp(0, u8::MAX.into()) as u8,
            marks: marks_of(zone) | lists_of(object, up),
        }
    })
}

/// The sector of the live ship or station at `object` opens in this step, `tick`, and its radar begins anew.
pub(super) fn begins(runtime: u64, object: Address, tick: u64) {
    if WRITTEN.load(Relaxed) == USED.load(Relaxed) {
        [&USED, &WRITTEN].into_iter().for_each(|own| own.store(0, Relaxed)); // all of them are in the log
    }
    let Some(to) = ALL.get(USED.load(Relaxed)) else {
        FULL.fetch_add(1, Relaxed);
        return;
    };
    to.set(Look {
        runtime,
        key: leave::key_with_drones(runtime).unwrap_or(0),
        sector: underway::sector_of(object),
        opened: tick,
        began: hangs(object),
        ..Look::NONE
    });
    USED.fetch_add(1, Relaxed);
}

/// The radar of the live `object` has looked for the first time, `after` steps behind the opening, and `news` were new to it; None:
/// it has not, and is not waited for any longer.
pub(super) fn ends(runtime: u64, object: Address, after: Option<u64>, news: u64) {
    let waiting = ALL[..USED.load(Relaxed)].iter().rev().map(|own| (own, own.get()));
    let Some((to, own)) = waiting.into_iter().find(|own| own.1.runtime == runtime && !own.1.is_done) else {
        return;
    };
    let short = |own: u64| own.min(u16::MAX.into()) as u16;
    to.set(Look { then: hangs(object), after: after.map(short), news: short(news), is_done: true, ..own });
}

/// In the step `tick` a look is written that is done, or that nobody waits for any more: its sector has an owner again, or it is
/// gone.
pub(super) fn is_ready(own: &Look, tick: u64) -> bool {
    tick > own.opened + knew::LOOKS_WITHIN
}

/// The part of the row about `own`.
pub(super) fn write(row: &mut Row<'_>, own: &Look) {
    let hangs = |row: &mut Row<'_>, own: Hangs| {
        row.append_hex_u64(own.zone).append_char(b'/').append_uint(own.near.into());
        row.append_char(b'/').append_uint(own.marks.into());
    };
    row.append_char(b' ').append_hex_u64(own.key).append_char(b':');
    hangs(row, own.began);
    row.append_char(b':');
    match own.after {
        Some(after) => row.append_uint(after.into()),
        None => row.append_char(if own.is_done { b'-' } else { b'?' }),
    };
    if own.is_done {
        row.append_char(b'/');
        hangs(row, own.then);
        row.append_char(b'/').append_uint(own.news.into());
    }
}

/// The next row about the radars, in the step `tick`: those of one sector, as many as there is room for. Nothing: there is none.
pub(super) fn next(row: &mut Row<'_>, tick: u64) {
    let (from, used) = (WRITTEN.load(Relaxed), USED.load(Relaxed));
    let left = || ALL[..used].iter().skip(from).map(Cell::get);
    let Some(first) = left().next().filter(|own| is_ready(own, tick)) else { return };
    row.key("sector").append_hex_u64(first.sector).u64("looks", first.opened);
    row.u64("full", FULL.load(Relaxed) as u64);
    let mut to = from;
    for own in left().take_while(|own| own.sector == first.sector && own.opened == first.opened) {
        if row.len() + LINE >= ROW {
            break;
        }
        write(row, &own);
        to += 1;
    }
    WRITTEN.store(to, Relaxed);
}
