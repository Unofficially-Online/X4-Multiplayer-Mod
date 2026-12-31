//! WHEN A SHIP'S SECOND BODY GETS OR LOSES THE PARTS OF WHAT HANGS ON IT, for the log of a test (check=true). Nothing is done
//! about it.
//! A ship is two bodies for the physics. The second one has its hull and the solid parts of all that hangs on it, engines, guns
//! and shields, and it is the one a bullet meets (READING, the filter at 0xb52c0).
//! MEASURED (floors420-0586, kit 0586, both logs): behind the opening of 6,044 the second bodies of 38 small ships of a battle had
//! the hull alone on PC 1, and the hull with five to thirteen parts on PC 2. It was so at the opening before, in 5,688, for
//! 62 ships; 30 of them had lost those parts on PC 2 as well when the sector opened again. Of the ships that were alike some
//! had them and some had not, of the same kinds, made in the same steps. So something takes them out while a ship lives,
//! on every PC when all work it out, and on one PC alone when its sector has an owner. No line says when, nor what.
//!
//! So after every step each ship whose second body has another number of parts than after the step before has a line: `b`, its key,
//! the step, and four letters each for how many it had (0 of a ship that is new here; 8 in front: it is a new body; 4: its
//! sector has an owner), how many it has, how near it was to a player before and is now, and how many things hang on it and are
//! in the world; behind them the key of its zone.
//! `sown_br_lines`: how many lines, each PC's own; `sown_br_full`: ships there was no room for, goal 0. Both 0 without check=true.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, destructible, physics_record};
use x4::{Address, Cell, Row};

use super::events::count;
use super::{asks, built, guided, hangs, leave, local, pilot, poses, stepped};
use crate::perf::pipe_path;

/// The letter of the lines.
const LETTER: u8 = b'b';
/// So many ships are kept,
const ROOM: usize = 1 << 12;
/// each in one of so many places from where its key puts it.
const TRIES: usize = 16;
/// In front of the number of parts it had: the body is a new one,
pub(super) const NEW: u64 = 0x8000;
/// or the ship is in a sector with an owner.
pub(super) const OWNED: u64 = 0x4000;

/// A ship as it was after a step: its key, that step, the record of its second body, how many parts that had, and how near
/// the ship was.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Was {
    pub(super) key: u64,
    pub(super) seen: u64,
    pub(super) record: usize,
    pub(super) parts: u64,
    pub(super) level: u64,
}

/// The ships.
static SHIPS: [Cell<Was>; ROOM] =
    [const { Cell::new(Was { key: 0, seen: 0, record: 0, parts: 0, level: 0 }) }; ROOM];

/// See the head.
static LINES: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LINES, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
    SHIPS.iter().for_each(|own| own.set(Was::default()));
}

/// Each PC's own.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_br_lines", LINES.load(Relaxed)).u64("sown_br_full", FULL.load(Relaxed));
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !asks::wanted() {
        return;
    }
    pipe_path::before_lock(); // a pass at work writes what is read here
    poses::each_body(|record, _, ship| {
        let second = ship.offset(destructible::PHYSICS_RECORDS + size_of::<Address>()).read::<Address>();
        if second != Some(record) || !pilot::is_ship(ship) {
            return;
        }
        let Some(key) = leave::key_by_all(hangs::runtime_of(ship)) else { return };
        let level = ship.offset(component::ATTENTION.offset).load_plain::<u32>().into();
        let now = Was { key, seen: tick, record: record.value(), parts: parts_of(record), level };
        match kept(&SHIPS, now) {
            Some(was) if was.parts != now.parts => tell(ship, was, now),
            Some(_) => {}
            None => count(&FULL),
        }
    });
}

/// How many parts the body with this `record` has.
fn parts_of(record: Address) -> u64 {
    let holder = record.offset(physics_record::proposed::SHAPE_HOLDER).read::<Address>();
    let shape = holder.filter(|holder| !holder.is_null()).and_then(poses::shape_in);
    poses::records_in(shape).0
}

/// The line of a `ship` that is another one `now` than it `was`.
fn tell(ship: Address, was: Was, now: Was) {
    let hang = built::children(ship).fold([0, 0], |[all, there], own| {
        [all + 1, there + u64::from(own.offset(component::IN_UNIVERSE.offset).load_plain::<u8>() != 0)]
    });
    let is_owned = !stepped::is_everybodys(local::sector_key(ship.value()));
    let zone = stepped::zone_around(hangs::parent_of(ship));
    let zone = if zone.is_null() { 0 } else { leave::key_by_all(hangs::runtime_of(zone)).unwrap_or(0) };
    asks::of_ship(LETTER, now.key, now.seen as u32, words(was, now, is_owned, hang), zone);
    count(&LINES);
}

/// The four words of a line, see the head; `hang`: how many things hang on the ship, and how many of them are in the world.
pub(super) fn words(was: Was, now: Was, is_owned: bool, hang: [u64; 2]) -> u64 {
    let marks = [(was.record != now.record, NEW), (is_owned, OWNED)];
    let marks = marks.into_iter().filter(|mark| mark.0).fold(0, |all, mark| all | mark.1);
    let two = |[one, other]: [u64; 2]| one.min(0xff) << 8 | other.min(0xff);
    guided::packed([was.parts.min(OWNED - 1) | marks, now.parts, two([was.level, now.level]), two(hang)])
}

/// What `list` had of the ship that is `now` so, which it keeps instead: nothing of one that is new. None: there is no room,
/// for whoever else is there was seen after the last step.
pub(super) fn kept(list: &[Cell<Was>], now: Was) -> Option<Was> {
    let from = (now.key ^ now.key >> 20) as usize;
    let places = || (0..TRIES).map(|at| &list[(from + at) % list.len()]);
    let own = places().find(|own| own.get().key == now.key);
    let place = own.or_else(|| places().find(|own| own.get().key == 0 || own.get().seen + 1 < now.seen))?;
    let was = place.get();
    place.set(now);
    Some(if was.key == now.key { was } else { Was::default() })
}
