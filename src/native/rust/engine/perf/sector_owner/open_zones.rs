//! THE ZONE A PLAYER FLIES IN, in the open space of their own place.
//! X4 makes a zone where a ship comes into open space. In a sector with an owner that is made on its owner's PC alone, and
//! by the rule `near` no turn tells it before the sector is handed over. A name the others do not have is no name, so the ship
//! was told in the frame of its sector (`flown`), and a script that asked for `player.zone` heard of none, on every PC: no
//! parting, but not what X4 says to who plays alone. Some 110 places in X4's scripts ask for it, most of them to put something
//! there. MEASURED (docks10-harm, 0510, step 1,981): both PCs heard `null`, and what was to be put into that zone was refused;
//! 1,388 of the 2,355 records of that ship had no zone, in near10-shapes 385 of 456, in near11-shapes 522 of 620.
//!
//! So the owner tells the zone, when the ship is in it, by a record of its own (`records::ZONE`): its name, its sector and
//! where it lies. In the record's step every other PC makes the same (session/own_snap/brings_of.h, as for a ship that
//! crosses), with a number of its own list and the owner's name for it. From then on `leave::key_told` has a name for it
//! (`has`), the ship is told in it, and `hangs` answers with it on every PC. Until then the ship is told in the zone it was in
//! before, if it was in one of that sector: scripts hear of a new zone some steps later than X4 has it, and not of none in
//! between.
//! So the owner also tells the zone in which somebody dies or throws something out (`drops::told_place`): what falls out is named
//! by it.
//! And a ship's owner tells the zone a script puts that ship into (`whereto`), also in a sector of another PC's.
//! It stays until the hand-over, on its owner's PC (`hangs::begins`) and on the others (`zones::stays`). X4 would take it away
//! a minute after the last ship has left it: then a script that keeps it would hear on one PC that it is gone. How many there
//! are by then is not measured; for more than `MOST` it is as before. The last turn before the hand-over tells it as any other
//! new one, all PCs have it by then, and `zones::handed` has them look at it in the same steps again.
//!
//! One a ship is to go into is told also when it is gone on its owner's PC by now: then he makes it again (`whereto`,
//! `sown_oz_back`).
//!
//! ONE THAT X4 HAS LET GO BUT THAT HAS ITS NAME STILL IS NONE (row 525). X4 takes a zone off its sector, ends it two seconds later, and
//! keeps it for as long as anything holds it; until then it is found by its name, and hangs on nothing. So a record found it here,
//! nothing was made, and X4 puts nobody into such a zone (READING, 0x6cf760). MEASURED (nat-0595w1-1, kit 0595w1, both logs): PC 1
//! works 770 out and let the zone 8002e56412968f78 go in 13,164; no turn had said so when a script put player 2 into 770 in
//! 13,500, and PC 2 told that zone. In 13,633 the ship was sent there on both PCs, came on PC 2 alone, and the games parted.
//! Now the name goes from the old one to a new one that is made at the told place, as where nothing was left of it
//! (`begins_anew`). `sown_oz_fading`: how often a record found such a zone; `sown_oz_anew`: how often its name went to a new one;
//! each PC's own, and above 0 this was needed. Goal 0: `sown_oz_saved`, those whose name is one of the save, which nothing that is
//! made can have: there it is as before. `X4MP_ZONE_ANEW=0`: all of them as before, for the red twin of a test; the same on every PC.
//!
//! `sown_oz_done` counts the records and `sown_oz_sum` is made of them: the same on every PC, and above 0 this stands. `_told`
//! is each PC's own. Goal 0: `_short`, zones this PC could not make, and `_full`, zones there was no room for, whose ship is
//! told as before.
//! Not covered: a player who comes into a sector right into open space, by no gate, is in no zone for scripts until the first
//! record is done. And a zone that is new when the last turns before a hand-over have begun waits for the last of them.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, guard, lockstep, net, registry};

use super::attention::runtime_of;
use super::events::count;
use super::records::{self, Numbers};
use super::{
    Decides, PLAN, bays, decides, flies, hangs, known, leave, local, share, travel, turns, whereto, zones,
};
use crate::determinism::attention::view_points;
use crate::determinism::creation::world_created;

/// 0: a zone X4 has let go keeps its name.
const SWITCH: &CStr = c"X4MP_ZONE_ANEW";
/// Zones told and not handed over yet, of all players, at most.
const MOST: usize = 512;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// Where a record has the zone's runtime ID, when that is one all PCs share; 0: it is the teller's own.
const NUMBER: usize = 4;
/// The random word's domain of `SUM`, "X4LOPENZ".
const DOMAIN: u64 = 0x5834_4c4f_5045_4e5a;

/// Zones by their keys, each with the key of its sector.
pub(super) struct Zones<const N: usize> {
    /// In any order; 0: none.
    all: [Cell<[u64; 2]>; N],
}

impl<const N: usize> Zones<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new([0; 2]) }; N] }
    }

    /// The zone `key` of the sector `sector`. False: there is no room.
    pub(super) fn add(&self, key: u64, sector: u64) -> bool {
        let place = |of: u64| self.all.iter().find(|own| own.get()[0] == of);
        let free = place(key).or_else(|| place(0));
        if let Some(free) = free {
            free.set([key, sector]);
        }
        free.is_some()
    }

    /// The zone `key` is one of them.
    pub(super) fn has(&self, key: u64) -> bool {
        key != 0 && self.all.iter().any(|own| own.get()[0] == key)
    }

    /// There is no room for one more, also when those go of which `goes` says yes to the sector's key.
    pub(super) fn is_full(&self, goes: impl Fn(u64) -> bool) -> bool {
        self.all.iter().map(Cell::get).all(|[key, sector]| key != 0 && !goes(sector))
    }

    /// Those of which `goes` says yes to the key and the sector's key are none any longer.
    pub(super) fn end(&self, goes: impl Fn(u64, u64) -> bool) {
        for own in &self.all {
            let [key, sector] = own.get();
            if key != 0 && goes(key, sector) {
                own.set([0; 2]);
            }
        }
    }
}

/// Zones whose record is done: the same on every PC.
static HAVE: Zones<MOST> = Zones::new();
/// Those this PC has told, and the record is on its way.
static LINE: Zones<MOST> = Zones::new();
/// Zones this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and one number made of them: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Zones that are not here behind their record.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// Records behind which there was no room, the same on every PC, and zones this PC had no room to tell.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Zones of this PC's sectors that were gone when another PC's record told them.
static BACK: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Those X4 had let go, and that had their names still:
static FADING: AtomicU64 = AtomicU64::new(0);
/// the name went to a new one,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// or it is one of the save, and can not.
static SAVED: AtomicU64 = AtomicU64::new(0);
/// Turns that said a zone is gone which a record had told since they were read.
static OLDER: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&HAVE, &LINE].into_iter().for_each(|own| own.end(|_, _| true));
    [&TOLD, &DONE, &SUM, &SHORT, &FULL, &BACK, &FADING, &ANEW, &SAVED, &OLDER]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
}

/// Every PC has the zone with the key `key`, for a record told it.
pub(super) fn has(key: u64) -> bool {
    HAVE.has(key)
}

/// No zone can be noted any more: only a hand-over makes room. The same on every PC.
pub(super) fn is_full() -> bool {
    HAVE.is_full(|sector| decides(sector) == Decides::Everyone)
}

/// The zone at `own`, of a sector this PC works out, stays: the others have it, or will have it soon.
pub(super) fn stays(own: Address) -> bool {
    leave::key_by_all(runtime_of(own)).is_some_and(|key| HAVE.has(key) || LINE.has(key))
}

/// A turn says that the zone at `own` is gone. True: it was read before a record told the zone. Its owner has it since then, and
/// keeps it until the hand-over, so it stays here too.
pub(super) fn is_newer(own: Address) -> bool {
    let is_newer = leave::key_by_all(runtime_of(own)).is_some_and(has);
    if is_newer {
        count(&OLDER);
    }
    is_newer
}

/// Every PC, in the step the sector with the key `sector` is handed over: its zones are as all others.
pub(super) fn handed(sector: u64) {
    [&HAVE, &LINE].into_iter().for_each(|own| own.end(|_, of| of == sector));
}

/// The last turns of the sector with the key `sector` have begun, or it was handed over and flies: they tell its zones.
fn is_left(sector: u64) -> bool {
    PLAN.place_of(sector).is_some_and(travel::leaves) || flies::is_so(sector)
}

/// What this PC tells hangs in the zone with the runtime ID `runtime`, which has no name for the others: it is told, when it
/// is one of this PC's own. True: they have it some steps from now.
pub(super) fn wants(runtime: u64) -> bool {
    tells(runtime, zones::is_no_more, |sector| decides(sector) == Decides::Here && !is_left(sector))
}

/// The same of the zone a ship of this PC's is put into, whoever works its sector out. While that one flies behind its hand-over
/// no turn is to come that would tell the zone; only while its last turns are told it waits. One its owner told as gone counts
/// again from then on, unless X4 takes it away here at this moment.
pub(super) fn wants_for_a_ship(runtime: u64) -> bool {
    tells(runtime, zones::is_taken, may_for_a_ship)
}

/// See `wants_for_a_ship`: whether a zone of `sector` may be told now.
fn may_for_a_ship(sector: u64) -> bool {
    decides(sector) != Decides::Everyone && !PLAN.place_of(sector).is_some_and(travel::leaves)
}

/// A zone of `sector` that a ship is put into can be told in this step, so it may get its name now (`whereto::names`): one with a name
/// that no record tells would stay on this PC alone.
pub(super) fn can_tell(sector: u64) -> bool {
    may_for_a_ship(sector) && records::free() > SPARE && !LINE.is_full(|_| false)
}

/// See `wants`; `is_lost` says that it is no zone any longer, `may` whether one of this sector may be told now.
fn tells(runtime: u64, is_lost: impl Fn(Address) -> bool, may: impl Fn(u64) -> bool) -> bool {
    let named = leave::key_by_all(runtime).filter(|&key| gate::on_frame_thread() && bays::is_zone(key));
    let Some((key, own)) = named.zip(registry::find(runtime).map(Address::of)) else { return false };
    if HAVE.has(key) || LINE.has(key) {
        return true;
    }
    let sector = local::sector_key(own.value());
    if !may(sector) || is_lost(own) {
        return false;
    }
    let at = leave::here(sector).and_then(|space| share::place_in(own, space));
    let Some(at) = at.filter(|_| records::free() > SPARE) else { return false };
    if !LINE.add(key, sector) {
        count(&FULL);
        return false;
    }
    let mut numbers = numbers_of(key, sector, at);
    numbers[NUMBER] = if leave::only_here(runtime) { 0 } else { runtime };
    let is_told = records::tell(records::ZONE, &numbers);
    if is_told {
        count(&TOLD);
    } else {
        LINE.end(|own, _| own == key);
    }
    is_told
}

/// The record of the zone `key` at the place `at` in the sector `sector`.
pub(super) fn numbers_of(key: u64, sector: u64, at: [f32; 3]) -> Numbers {
    let [x, y, z] = at.map(|part| u64::from(part.to_bits()));
    [key, sector, x | y << 32, z, 0, 0, 0, 0]
}

/// The place in such a record.
pub(super) fn place_in(numbers: &Numbers) -> [f32; 3] {
    [numbers[2], numbers[2] >> 32, numbers[3]].map(|part| f32::from_bits(part as u32))
}

/// Whether a told zone is made anew here although it has its name still: X4 `has_let_it_go`, and a PC works its sector out, as `who`
/// says. In a sector that is everybody's all PCs have the same zones, the one that told it, too, and none makes one alone.
pub(super) const fn begins_anew(who: Decides, has_let_it_go: bool) -> bool {
    has_let_it_go && !matches!(who, Decides::Everyone)
}

/// X4 has let the zone at `own` go, which has the name `key`; None: what has that name is in no world.
fn is_over(own: Option<Address>, key: u64) -> bool {
    own.map_or_else(
        || world_created::runtime_of(key) != 0,
        |own| zones::is_let_go(true, hangs::parent_of(own)),
    )
}

/// What has the name `key` here gives it up for the zone a record tells.
fn gives_up(key: u64) {
    count(&FADING);
    if IS_ON.load(Relaxed) {
        world_created::lets_go(leave::runtime_of(key));
        count(if leave::here(key).is_none() { &ANEW } else { &SAVED });
    }
}

/// Every PC in the same step: the zone of a record that slot `slot` told is here from now on.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let &[key, sector, xy, z, ..] = numbers;
    count(&DONE);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, sector, xy, z), Relaxed);
    let is_ours = slot == view_points::local_slot_now();
    if is_ours {
        LINE.end(|own, _| own == key);
    }
    if !is_ours || decides(sector) == Decides::Elsewhere {
        let (own, who) = (leave::here(key), decides(sector));
        if begins_anew(who, is_over(own, key)) {
            gives_up(key);
        } else if own.is_none() && who == Decides::Here {
            count(&BACK);
        }
        whereto::is_named(numbers[NUMBER], key, sector, place_in(numbers));
        // Also when it is here: a ship that crossed may have brought it, and only this notes that its owner has it.
        make(key, sector, place_in(numbers));
    }
    if leave::here(key).is_none() {
        count(&SHORT);
    }
    // One that is handed over by now is as any other.
    if decides(sector) == Decides::Everyone || HAVE.add(key, sector) {
        return;
    }
    // Sectors whose owner has left the game were not handed over.
    HAVE.end(|_, of| decides(of) == Decides::Everyone);
    if !HAVE.add(key, sector) {
        count(&FULL);
    }
}

/// X4 makes the zone `key` at the place `at` in the sector `sector`, unless it is here, and it stays as one its owner told
/// (`zones::stays`). That PC has it, so nobody hears of it, and what X4 makes has numbers of this PC's own.
pub(super) fn make(key: u64, sector: u64, at: [f32; 3]) {
    let before = local::is_written();
    local::written(true);
    guard::finally(|| known::by_itself(|| turns::make_zone(key, sector, &at)), || local::written(before));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_oz_anew", ANEW.load(Relaxed));
    row.u64("sown_oz_saved", SAVED.load(Relaxed));
}

/// The part of the row for the newest.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_oz_back", BACK.load(Relaxed));
    row.u64("sown_oz_older", OLDER.load(Relaxed));
    row.u64("sown_oz_fading", FADING.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_oz_told", TOLD.load(Relaxed));
    row.u64("sown_oz_done", DONE.load(Relaxed));
    row.hex_u64("sown_oz_sum", SUM.load(Relaxed));
    row.u64("sown_oz_short", SHORT.load(Relaxed));
    row.u64("sown_oz_full", FULL.load(Relaxed));
}
