//! DRONES ON THEIR WAY HOME ARE AT HOME ON EVERY PC AS THEIR SECTOR CHANGES HANDS (row 522).
//! The drones that repair a ship or a station are those that build in its slots. When their work is over X4 gives each back as its
//! last flight ends, by an event some time later (READING, 0x89fd10). Their ship or station takes it in and deals it out to a slot
//! of its own that can do with one, at once (0x4d9b50, 0x4dccb0, 0x3a2fd0): the traffic of that slot has one group of drones more
//! from then on, and a slot without a traffic gets one (0x39cfe0).
//! While a sector has an owner drones fly on that PC alone. What a script had sent out there ends at the hand-over
//! (`traffic::handed`), but its drones are still in the air, and each comes home on that PC alone: behind the hand-over, or behind
//! the opening. `yard_ends` sees to it in the hand-over's step for the ships and stations whose drones build, and for no other. From
//! the hand-over to the opening the small traffic is off on every PC (`craft::handed`), so what ends there ends alike.
//! MEASURED (a round of three players on the kit 02993a, two of the three logs): a sector was handed over some 60 steps before it
//! opened, with its owner's player in it. At the hand-over that PC alone ended one traffic of a script or of a deal by drones
//! (`sown_mt_ended`), at the opening all PCs had the same slots with the same drones (`sown_ye_open_sum`), and six steps later
//! that PC alone had one group more in what goes on there (`sown_qu_others` 11 and 10). 464 steps behind the opening, when a player
//! came near, X4 made four drones of it on that PC, which took 36 of the shared numbers, and the round parted for good. That the
//! group came with a drone that came home is INFERENCE, out of the reading: no script that sends drones ran in those steps.
//!
//! So in the step of a hand-over, before `yard_ends`, and in that of an opening every PC has the drones of everybody there home that
//! are on their way: they are out no longer, and no slot gets them for it. Those in the air are nobody's from then on, so X4 does
//! not give them back once more. Every PC has as many at home and at work then, and the same groups.
//! WHAT A PLAYER LOSES: nothing. Who sees such a drone sees it fly on. No work stops for it: a slot goes on with the drones it has,
//! and X4 gives it those that are at home when its next stage begins (READING, 0x38eb90); a stage has a length without any, too
//! (0x38ce10). Only the one stage that goes on then does not get faster by them. A repair goes on by its script, which sends out
//! what is at home.
//! NOT COVERED: drones that bring goods, whose deal ends first (`trade::air`), and those whose ship has gone into another sector
//! while they were on their way.
//! What an owner tells of a ship or a station has them at home as well (`stores`): told as out they stayed out for good wherever
//! they had come home before.
//! `X4MP_DRONES_HOME=0` leaves it to X4, for a game that is to show the fault.
//!
//! In `PERF_NEXT`, each PC's own: `sown_hr_flying`, those in the air, `sown_hr_posted`, those X4 had the event of already,
//! `sown_hr_last`, the last of them: `step:ship or station:how many`, and `sown_hr_home`, those that were at home at once by this:
//! above 0 it stands. The same on every PC: `sown_hr_out`, the drones that were out as sectors opened, and `sown_hr_out_sum`,
//! whose and which.
//! `sown_hr_out_last`, the same on every PC like the two before it: the last twelve of them, `step:ship or station:how many`. MEASURED
//! (r60on-dayA-0595w14-1, share-audit): behind an opening 60 were out on one PC and 59 on the other, and no row said whose the one was.
//!
//! A DRONE THAT BRINGS GOODS AND IS OUT FOR NOTHING (row 645, a witness alone, the cause is not known). MEASURED, out of the sums of
//! four games: as a sector opened one station or ship had one to four empty cargo drones more out on one PC (52905 in 25,739 of
//! r60on-server4-0595wsp10-1, 3b7b0, 1bf1d, a7bc7 in three older ones). At the hand-over that PC had them in none of its traffics
//! of deals. So at each hand-over and opening, behind all that brings drones home, whoever has more such drones out than fly for
//! a deal is written down. In `PERF_SINCE`: `sown_hr_astray`, how many they were, and `sown_hr_astray_last`, the last six:
//! `step:ship or station:out:those that fly for a deal:events of their return that wait for it:such that are in X4's common queue
//! still:1 the sector opens, 0 it is handed over`. NOT EVERY ONE IS A FAULT: a drone that fetches what floats about is out too and flies
//! as a ship (`launched`). It is the same on every PC, or the one that has it more is this row's.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, mass_traffic};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::ahead::now;
use super::lasts::Lasts;
use super::trade::holds;
use super::yard_ends::{RETURNED, RETURNS};
use super::{books, leave, pending, pilot, stores, takers, traffic};

/// See the head of this file.
const SWITCH: &CStr = c"X4MP_DRONES_HOME";
/// It is not `0`.
static AT_ONCE: AtomicBool = AtomicBool::new(true);
/// See `sown_hr_flying`,
static FLYING: AtomicU64 = AtomicU64::new(0);
/// `sown_hr_posted`
static POSTED: AtomicU64 = AtomicU64::new(0);
/// `sown_hr_home`
static HOME: AtomicU64 = AtomicU64::new(0);
/// `sown_hr_out`
static OUT: AtomicU64 = AtomicU64::new(0);
/// `sown_hr_out_sum`
static OUT_SUM: AtomicU64 = AtomicU64::new(0);
/// and `sown_hr_last`.
static LAST: Lasts<3, 4> = Lasts::new();
/// See `sown_hr_out_last`.
static HOLDERS: Lasts<3, 12> = Lasts::new();

/// See `sown_hr_astray`.
static ASTRAY: AtomicU64 = AtomicU64::new(0);
/// See `sown_hr_astray_last`.
static ASTRAY_LAST: Lasts<7, 6> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    ASTRAY_LAST.clear();
    [&FLYING, &POSTED, &HOME, &OUT, &OUT_SUM, &ASTRAY].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    HOLDERS.clear();
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    AT_ONCE.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hr_flying", FLYING.load(Relaxed)).u64("sown_hr_posted", POSTED.load(Relaxed));
    row.u64("sown_hr_home", HOME.load(Relaxed));
    row.u64("sown_hr_out", OUT.load(Relaxed)).hex_u64("sown_hr_out_sum", OUT_SUM.load(Relaxed));
    LAST.field(row, "sown_hr_last");
    HOLDERS.field(row, "sown_hr_out_last");
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_hr_astray", ASTRAY.load(Relaxed));
    ASTRAY_LAST.field(row, "sown_hr_astray_last");
}

/// Drones on their way home count as home from this game time on; None: X4 is to have them back first (`SWITCH`).
pub(super) fn since() -> Option<f64> {
    if AT_ONCE.load(Relaxed) { now() } else { None }
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// `each` gets the macro of every drone that is home already by X4's event, which has not reached the live `home` yet.
pub(super) fn posted(home: Address, mut each: impl FnMut(Address)) {
    pending::events(home, |event, _| {
        if books::kind_of(event) == RETURNS {
            each(event.offset(RETURNED).load_plain::<Address>());
        }
    });
}

/// `many` drones of the kind `thing` are on their way to the ship or station with the runtime ID `home`, and it has some out:
/// these are at home now when `at_once`. So many of them it had.
fn comes(home: u64, thing: Address, many: u32, at_once: bool) -> u32 {
    let holder = registry::find(home).map(Address::of);
    let has_out = |own: &Address| stores::out_of(*own, thing).is_some_and(|out| out != 0);
    let Some(holder) = holder.filter(has_out) else { return 0 };
    if at_once {
        stores::comes_home(holder, thing, many);
        HOME.fetch_add(many.into(), Relaxed);
    }
    many
}

/// `many` of the ship or station with the runtime ID `home` were on their way, one of `all` the ways there are.
fn notes(home: u64, many: u32, all: &AtomicU64) {
    if many != 0 {
        all.fetch_add(many.into(), Relaxed);
        LAST.add([gate::tick(), leave::key_by_all(home).unwrap_or(0), many.into()]);
    }
}

/// `each` drone in the live `zone` that is on its way home at `now`, as `traffic::returning` has it. When `at_once`, X4 has
/// nobody to give it back to from then on.
pub(super) fn in_the_air(zone: Address, now: f64, at_once: bool, mut each: impl FnMut(u64, Address, u32)) {
    traffic::returning(zone, now, |own, home, thing, many| {
        each(home, thing, many);
        if at_once {
            traffic::is_nobodys_now(own);
        }
    });
}

/// Every PC, in the step a sector with the `objects` is handed over or opens, behind the ends of its traffic.
pub(super) fn handed(objects: &[Cell<u64>]) {
    let Some(now) = now() else { return };
    let at_once = AT_ONCE.load(Relaxed);
    let live = || objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    // X4 has this lock whenever it is at the traffic of a zone, on whatever thread.
    X4Lock::at(image::address(mass_traffic::global::LOCK.rva)).plain(|| {
        for zone in live().filter(traffic::is_zone) {
            in_the_air(zone, now, at_once, |home, thing, many| {
                notes(home, comes(home, thing, many, at_once), &FLYING);
            });
        }
    });
    for home in live().filter(|&own| holds::is_holder(runtime_of(own))) {
        let (mut is_any, mut many) = (false, 0);
        posted(home, |thing| {
            is_any = true;
            many += comes(runtime_of(home), thing, 1, at_once);
        });
        notes(runtime_of(home), many, &POSTED);
        if is_any && at_once {
            books::cancel(home, &[RETURNS]);
        }
    }
    if at_once {
        live().filter(|&own| pilot::is_ship(own)).for_each(takers::comes_to_itself);
    }
}

/// Every PC, in the step a sector with the `objects` is handed over or `opens`, behind all that brings drones home there: see
/// `sown_hr_astray`. Only looks.
pub(super) fn astray(objects: &[Cell<u64>], opens: bool) {
    for own in objects.iter().map(Cell::get).filter(|&own| holds::is_holder(own)) {
        let Some(home) = registry::find(own).map(Address::of) else { continue };
        stores::carriers_out(home, |thing, out| {
            let mut flies = 0;
            // See `handed`.
            X4Lock::at(image::address(mass_traffic::global::LOCK.rva)).plain(|| {
                traffic::carriers_of(home, |own, many| flies += if own == thing { many } else { 0 });
            });
            if out <= flies {
                return;
            }
            let (mut waits, mut given) = (0, 0);
            posted(home, |own| waits += u64::from(own == thing));
            pending::on_their_way(|whose, event| {
                given += u64::from(whose == own && books::kind_of(event) == RETURNS);
            });
            let key = leave::key_by_all(own).unwrap_or(0);
            ASTRAY.fetch_add(u64::from(out - flies), Relaxed);
            ASTRAY_LAST.add([gate::tick(), key, out.into(), flies.into(), waits, given, opens.into()]);
        });
    }
}

/// Every PC, in the step a sector with the `objects` opens, behind `handed` and `yard_ends`: who is out then.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let holders = objects.iter().map(Cell::get).filter(|&own| holds::is_holder(own));
    for (runtime, own) in holders.filter_map(|own| Some((own, registry::find(own)?))) {
        let Some((key, things)) = leave::key_by_all(runtime).zip(stores::counted(Address::of(own))) else {
            continue;
        };
        for thing in things.all().iter().filter(|own| own.out != 0) {
            OUT.fetch_add(thing.out.into(), Relaxed);
            HOLDERS.add([gate::tick(), key, thing.out.into()]);
            let one = lockstep::seed(key, gate::tick(), thing.name, thing.out.into(), 0, 0);
            OUT_SUM.fetch_add(one, Relaxed);
        }
    }
}
