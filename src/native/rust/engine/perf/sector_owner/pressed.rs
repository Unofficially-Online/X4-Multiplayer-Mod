//! A CUBE OF PRESSED SCRAP, in a sector with an owner.
//! A ship that cuts a wreck up keeps the scrap in the part that cuts, and when there is enough X4 makes a cube of it: in the
//! ship, which lets it go two seconds later. No script has a hand in that. The part looks once a minute by itself, and in an
//! owned sector the wreck is cut up on the owner's PC alone (`takers`). So there alone were the cubes, for the hour they last:
//! no turn makes a thing, and what is told because somebody has to do with it comes out of a region (`region_things`), which
//! a cube does not. MEASURED in the two saves of near18-long (0518): of the cubes made while player 1's PC had their sectors
//! nine were in no world but his, the oldest for 334 s, in three sectors. Those from before stood in both, at the same
//! places. What comes of it is READING: such a sector opens with things one PC alone has, and the tugs that every PC works
//! out from then on find them there and nowhere else. In a save one PC makes for all, the cubes of the others were missing.
//!
//! So where X4 comes to make one (`PRESS`, called at one place) the owner makes none. He tells the ship, the scrap, how much of
//! it the part keeps and the zone the ship is in, as if a script had it throw something out: it is a record of `drops`. In that
//! record's step every PC, the owner too, puts the ship into that zone, gives the part the scrap that was told, and has X4 press
//! the cube, with the record's random word and numbers all PCs share. What X4 posts for the moment it is let go is then the
//! same everywhere, too. The ship may be some metres apart there; the owner's turns say where the cube floats, as of all things.
//! What the owner's part has cut while the record was on its way stays in it. The others' part has what it had, less the cube:
//! what is in it counts when the sector is handed over, and that is told (`takers`).
//! X4 HAS TWO KINDS OF SCRAP, and a cube gets a share of every ware in the list. When a ship begins with a wreck of the other
//! kind X4 presses what there is, also when that is less than a whole cube, and puts the new kind into the list right behind it
//! (READING). So in the record's step the list has nothing but what was told, and what was in it otherwise comes back behind it.
//! X4 presses the next one seven seconds later at the earliest, as behind one it has made. If the record found no room it
//! tries again after four, as X4 does by itself.
//! A cube comes so a few steps later than in X4 alone.
//!
//! In `PERF_HANDS`, the same on every PC: `sown_cb_out`, cubes made in a record's step, above 0 this was needed and stands;
//! `_none`, X4 made none then (another one hung there still); `_sum`, one number made of the ships and the scrap in their cubes.
//! In `PERF_UNLIKE`, this PC's own: `sown_cb_told`; `_waits`, one was on its way or found no room; `_alone`, X4 looked at a ship
//! only this PC has; `_hushed`, the part of a copy in another PC's sector had enough for one as well, and pressed none. That is no
//! fault: it looks in the step in which the owner tells it (MEASURED in near21-save: 24 such looks beside 35 told, 31 cubes on
//! both PCs, and in the 4 records without one another cube hung there still).
//! Not covered: a cube that hangs in its ship when the sector gets an owner is on every PC, and each lets it go itself. And
//! when both kinds of scrap are in the list and together enough, the cube is made of the one there is more of.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, gate, image, lockstep, mem};

use super::events::count;
use super::trade::deal;
use super::wanted::{as_its, x4s};
use super::{Decides, decides, drops, leave, local, takers};

/// X4 presses a cube out of what the part of a ship keeps that cuts wrecks up: the part, and whether less than a whole one will
/// do, too. Whether there was one.
pub(super) type PressFn = extern "C" fn(Address, u8) -> u8;
/// What all parts of a kind have in common, from their macro.
type KindFn = extern "C" fn(Address) -> Address;
/// The room all wares of a list take.
type RoomFn = extern "C" fn(Address) -> i64;

/// See `PressFn`. X4 calls it at one place, where `trade::sites` stands.
pub(super) const PRESS: u32 = 0x58_0270;
/// See `KindFn`.
const KIND: u32 = 0x5a_5d90;
/// See `RoomFn`.
const ROOM: u32 = 0x8f_0aa0;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 3] = [
    (PRESS, c"30216306b0b1efad3b5a30f0d115d0cbfdbd7c3c0b4725aafb7bd9c1b38511bf"),
    (KIND, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
    (ROOM, c"5c59807148cbfcf68ea44c85bd6edff594ea5ebf0f0b8777b373a215fa5d8035"),
];
/// Wares in the list of a part at most; X4 has two kinds of scrap.
const KINDS: usize = 8;
/// In a kind of such parts: the room the scrap of one cube takes.
const WHOLE: usize = 0x220;
/// The random word's domain of `SUM`, "X4LCUBES".
const DOMAIN: u64 = 0x5834_4c43_5542_4553;

/// Cubes that were made in a record's step: the same on every PC.
static OUT: AtomicU64 = AtomicU64::new(0);
/// Records in whose step X4 made none: the same on every PC.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Out of which ships, how much scrap there was and how much of it went into the cube: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Told by this PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Not told: one of this ship is on its way, or there was no room.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Asked for by a ship only this PC has: X4 does it here alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Ships in another PC's sector whose part was to press one here.
static HUSHED: AtomicU64 = AtomicU64::new(0);

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    [&OUT, &NONE, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 makes a cube of scrap that takes `room`: when that is a `whole` one, or when `less` will do.
pub(super) const fn is_enough(room: i64, whole: i32, less: bool) -> bool {
    room > 0 && (less || room >= whole as i64)
}

/// What a part keeps of the ware it had `before`: X4 took the cube out of the `told` amount there, and left `now` of that.
pub(super) const fn left(before: u32, told: u32, now: u32) -> u32 {
    before.saturating_sub(told.saturating_sub(now))
}

/// X4 is to press a cube out of the scrap in `part`, if there is enough. What it hears says when it tries again.
pub(super) extern "C" fn on_press(part: Address, less: u8) -> u8 {
    let ship = if super::requested() { deal::ship_of(part) } else { None };
    let side = ship.map_or(Decides::Everyone, |ship| decides(local::sector_key(ship.value())));
    match (side, ship) {
        (Decides::Here, Some(ship)) if !drops::is_common(ship) => {
            count(&ALONE);
            x4s::<PressFn>(PRESS)(part, less)
        }
        (Decides::Here, Some(ship)) => u8::from(tells(ship, part, less != 0)),
        (Decides::Elsewhere, _) => {
            HUSHED.fetch_add(is_due(part, less != 0).into(), Relaxed);
            0
        }
        _ => x4s::<PressFn>(PRESS)(part, less),
    }
}

/// The live `part` keeps enough for a cube.
fn is_due(part: Address, less: bool) -> bool {
    let kind = x4s::<KindFn>(KIND)(part.offset(component::MACRO).load_plain::<Address>());
    let room = x4s::<RoomFn>(ROOM)(takers::scrap_at(part));
    is_enough(room, kind.offset(WHOLE).load_plain::<i32>(), less)
}

/// The owner of the live `ship` tells that its `part` presses a cube. False: there is too little scrap, or it can not be told now.
fn tells(ship: Address, part: Address, less: bool) -> bool {
    if !is_due(part, less) || leave::is_as_is() {
        return false;
    }
    let (ware, amount) = takers::scrap_of(part);
    let is_told = drops::presses(ship, ware, amount);
    count(if is_told { &TOLD } else { &WAITS });
    is_told
}

/// What a part keeps of the ware and the amount `own` when X4 made a cube of what was `told`, a ware and an amount, and left
/// `now` of that.
pub(super) fn stays(own: (Address, u32), told: (Address, u32), now: u32) -> (Address, u32) {
    if own.0 == told.0 { (own.0, left(own.1, told.1, now)) } else { own }
}

/// Every PC, in the record's step: the live `ship` with the key `key` presses a cube out of the ware and the amount `told`, be it
/// a whole one or not. False: X4 made none.
pub(super) fn out(ship: Address, key: u64, told: (Address, u32)) -> bool {
    let Some(part) = takers::part_of(ship) else { return false };
    let mut own = [(Address::NULL, 0); KINDS];
    own.iter_mut().zip(drops::amounts(takers::scrap_at(part))).for_each(|(to, own)| *to = own);
    takers::keeps(part, [told]);
    let mut came = 0;
    as_its(ship, || came = x4s::<PressFn>(PRESS)(part, 1));
    let now = takers::amount_in(takers::scrap_at(part), told.0);
    takers::keeps(part, own.map(|own| stays(own, told, now)));
    let is_out = came != 0;
    count(if is_out { &OUT } else { &NONE });
    let numbers = [told.1.into(), now.into(), is_out.into()];
    let sum = SUM.load(Relaxed) ^ DOMAIN;
    SUM.store(lockstep::seed(sum, gate::tick(), key, numbers[0], numbers[1], numbers[2]), Relaxed);
    is_out
}

/// The part of the `PERF_HANDS` row: the same on every PC.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_cb_out", OUT.load(Relaxed));
    row.u64("sown_cb_none", NONE.load(Relaxed));
    row.hex_u64("sown_cb_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row: this PC's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_cb_told", TOLD.load(Relaxed));
    row.u64("sown_cb_waits", WAITS.load(Relaxed));
    row.u64("sown_cb_alone", ALONE.load(Relaxed));
    row.u64("sown_cb_hushed", HUSHED.load(Relaxed));
}
