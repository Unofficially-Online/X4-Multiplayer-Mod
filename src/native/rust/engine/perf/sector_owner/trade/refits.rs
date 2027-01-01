//! What a refit gives back. A yard, or a supply ship, that fits a docked ship out takes the load apart that the ship is not to have any more,
//! its mines, laser towers and flares, and X4 puts half of what they are made of into the yard's holds as far as there is room, without
//! a row in the log (READING, the builder 0x38eb90: what is freed 0x3a3430, its share 0x8f1520, what the yard takes 0x3fdc20, put in by
//! 0x355f50, the call at 0x38ffa3). Each PC does that in the stage of the build, which is told and goes on in one step on every PC
//! (`built`), from the ship's load as it is there. The call at 0x3a5227 is the same for the modules of a station that is built anew.
//! Until 0595w28 that one alone was asked: it is no ship's, and nothing was ever told (every `sown_rf_` 0 in 27 games).
//!
//! MEASURED (vm2-day0595w14-1, row 578, both saves of 36,812 and both logs): in 36,206 both PCs took 2,518 energy cells and 2,705
//! missile components out of a supply ship's hold for a refit, by the next offer, 36,312, the owner's PC had 1,871 of the cells more
//! and the other had none, in no row of the log of goods, with the stages alike (`sown_bu_done`, `_sum`). Its offer was 647 cells at
//! 12.34 on one PC and 2,518 at 13.33 on the other, until 39,935. Behind the refit the docked ship was the same on both. r60on-dayB-
//! 0595w14-2, 60,723 (row 582): another such ship with 2,594 cells and 10 composites more on one PC. CALCULATED: that is half of
//! the 173 mines, 77 towers and 20 flares another destroyer of that kind carries there, rounded to whole ones. A trader of everybody's
//! sectors reads such an offer on every PC (READING). r60on-dayBr-0595w25-1, world 2, 28,387: a supply ship with 1,490 smart chips, 10
//! composites and 1,103 cells more on its owner's PC. CALCULATED: of the 174 mines, 76 towers and 20 flares the destroyer docked there
//! had no more, half is 1,490 chips and 10 composites, to the piece; of the cells, half is 2,571, and not all found room (INFERENCE).
//! NOT SHOWN: why X4 put nothing in on the other PC. `sown_rf_own_sum` says from now on what it would have put in on each.
//!
//! So in a sector with an owner no PC puts anything in by itself. The owner tells what came back, ware by ware (`trade::STOWED` with
//! `FOR_ALL`), and in the record's step every PC, the owner's too, has X4's own function put it in, as far as there is room THEN: the
//! holds are alike, so that is the same everywhere. Whoever owns the sector by then, or nobody, it is done once. A yard that is gone gets
//! nothing on any PC. It is noted as goods a record moves (`holds::through`).
//! LATER THAN X4 by as many steps as a record is on its way.
//! A build only this PC knows (`built::is_alone`) took its wares here alone, and gives back here alone, as before.
//! `X4MP_REFIT_BACK=0`, the host's: X4 puts it in on each PC, as before.
//!
//! The same on every PC: `sown_rf_done`, loads put in; `sown_rf_sum`, made of them and of how much went in; `sown_rf_gone`, told for a
//! yard that was not there any more. `sown_rf_short`, those of which less went in, as X4 has it where a hold is full: alike, or the holds
//! were not.
//! Each PC's own: `sown_rf_told`, loads this PC told as the owner; `sown_rf_own` and `sown_rf_own_sum`, what X4 would have put in here:
//! WHERE THE SUM IS UNLIKE THIS WAS NEEDED. `sown_rf_nameless`, goal 0: the yard or a ware has no name for all, and X4 did it here.
//! `sown_rf_alone` and `sown_rf_everybodys`: X4 did it here because only this PC knows the build, or because all work the sector out.
//! ALL OF THESE 0 IN A GAME WITH REFITS: X4 was not asked here at all, and this does nothing.
//! Not covered: what comes back of a whole ship or module that is taken apart (0x390c42, 0x390ce8): that goes by the hull all know of
//! (`hurt`); and the exchange at 0x38f9b6, which puts in what the same stage takes out again.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::ware_amounts::proposed::COUNT;
use x4::{Address, Row, gate, lockstep};

use super::{STOWED, deal, stowed, tell};
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::records::Numbers;
use crate::perf::sector_owner::wanted::x4s;
use crate::perf::sector_owner::{Decides, built, decides, drops, local, turns};

/// X4 puts wares into the holds of a container as far as there is room: the container, the list of what went in, the wares, whether
/// it only asks, and two marks.
pub(super) type PutFn = extern "C" fn(Address, Address, Address, u8, u8, u8);
/// Where that stands (9.00). `sites` has its call for the modules of a station.
pub(super) const PUT: u32 = 0x3f_aff0;
/// X4 puts wares into the holds of a container as far as there is room, and asks nothing else: the container, the wares.
pub(super) type GiveFn = extern "C" fn(Address, Address);
/// Where that stands (9.00). `sites` has its call in a ship's refit.
pub(super) const GIVE: u32 = 0x35_5f50;
/// The switch.
const SWITCH: &CStr = c"X4MP_REFIT_BACK";
/// In the place behind what `stowed` tells: the owner has not put it in either.
const FOR_ALL: u64 = 1;
/// That place.
const WHO: usize = 4;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the top of the file.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static DONE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static GONE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static OWN: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static OWN_SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static EVERYBODYS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SUM, &OWN_SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
}

/// The record of a load that came back to the yard `yard`: the ware, how much, the owner's game time.
pub(super) const fn numbers(yard: u64, ware: u64, much: u32, at: f64) -> Numbers {
    let mut all = stowed::numbers(yard, ware, much, at);
    all[WHO] = FOR_ALL;
    all
}

/// The record `numbers`, a `STOWED`, is one of these.
pub(super) const fn is_its(numbers: &Numbers) -> bool {
    numbers[WHO] == FOR_ALL
}

/// The `wares` that come back to `yard` are not for X4 to put in now: the owner of its sector tells them, and another PC waits for that.
fn is_told(yard: Address, wares: Address) -> bool {
    if !IS_ON.load(Relaxed) {
        return false;
    }
    if built::is_alone() {
        count(&ALONE);
        return false;
    }
    let there = decides(local::sector_key(yard.value()));
    if there == Decides::Everyone {
        count(&EVERYBODYS);
        return false;
    }
    let all = || drops::amounts(wares).filter(|own| own.1 != 0);
    let named = deal::key(yard).zip(deal::now()).filter(|_| all().all(|own| deal::ware_key(own.0).is_some()));
    let Some((key, at)) = named else {
        count(&NAMELESS);
        return false;
    };
    for (ware, much) in all().filter_map(|(ware, much)| Some((deal::ware_key(ware)?, much))) {
        count(&OWN);
        OWN_SUM.fetch_add(lockstep::seed(0, gate::tick(), key, ware, much.into(), 0), Relaxed);
        if there == Decides::Here && tell(STOWED, Some(numbers(key, ware, much, at))) {
            count(&TOLD);
        }
    }
    true
}

/// X4 puts into the holds of the station `yard` what comes back of its modules. See `PutFn`.
pub(super) extern "C" fn on_put(yard: Address, went_in: Address, wares: Address, asks: u8, a: u8, b: u8) {
    if asks != 0 || !is_told(yard, wares) {
        return x4s::<PutFn>(PUT)(yard, went_in, wares, asks, a, b);
    }
    went_in.offset(COUNT).store_plain::<usize>(0); // X4 notes what went in behind this: nothing yet
}

/// X4 puts into the holds of `yard` what comes back of the refit of a docked ship. See `GiveFn`.
pub(super) extern "C" fn on_give(yard: Address, wares: Address) {
    if !is_told(yard, wares) {
        x4s::<GiveFn>(GIVE)(yard, wares);
    }
}

/// Do such a record: every PC in this step.
pub(super) fn go(numbers: &Numbers) -> Option<()> {
    let [yard, ware, much, at, ..] = *numbers;
    let Some((to, of)) = deal::object(yard).zip(deal::ware_of(ware)) else {
        count(&GONE);
        return Some(());
    };
    let (mut wares, mut done) = (drops::One::new(), drops::One::new());
    let (wares, done) = (wares.fill(of, much as u32), done.empty());
    x4s::<PutFn>(PUT)(to, done, wares, 0, 0, 0);
    let went_in = drops::amounts(done).map(|own| u64::from(own.1)).sum::<u64>();
    count(&DONE);
    SHORT.fetch_add((went_in != much).into(), Relaxed);
    SUM.store(built::more(SUM.load(Relaxed), yard ^ ware, much << 32 | went_in, at), Relaxed);
    Some(())
}

/// The part of the `PERF_NEXT` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_rf_told", &TOLD),
        ("sown_rf_done", &DONE),
        ("sown_rf_gone", &GONE),
        ("sown_rf_short", &SHORT),
        ("sown_rf_own", &OWN),
        ("sown_rf_nameless", &NAMELESS),
        ("sown_rf_alone", &ALONE),
        ("sown_rf_everybodys", &EVERYBODYS),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_rf_sum", SUM.load(Relaxed)).hex_u64("sown_rf_own_sum", OWN_SUM.load(Relaxed));
}
