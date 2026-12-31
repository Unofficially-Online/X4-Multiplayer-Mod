//! What a ship takes aboard beside a player: a rock its script has shot and collects, a rock it touches, a crate, and what a
//! drone brings home. X4 puts the wares straight into the hold, by one function (`STOW`) at five places. In a sector with an
//! owner that is on the owner's PC alone. Far from everybody the same miner takes its ore out of the field, and that is told
//! (`super::FIELD`); this was not. The holds are looked at with every turn and not set (`holds`), so the others' miner went
//! on without that ore, and when it threw some out or sold it, a crate or a deal was made on one PC and not on the other.
//! MEASURED: far3-turns-0505 parted so in step 6,340 and cost-less14-0503 in 7,423, by one crate of the same miner;
//! share-audit found the door.
//!
//! So the owner lets X4 do it, for the script reads the hold at once, and tells the ship, the ware and how much went in, which
//! may be less than there was. In the record's step all others put as much in. In between no script from outside hears of
//! it (`dug`). On a PC that is not the owner its own copy of the ship takes nothing: the record brings it. A ship whose sector
//! nobody owns takes it on every PC, as X4 has it.
//!
//! `sown_ho_done` and `sown_ho_sum` are the same on every PC; above 0 this stands. `sown_ho_told` and `sown_ho_none`, what a
//! copy did not take, are each PC's own. `sown_ho_nameless`: only this PC has the ship, or the ware has no name: untold.
//! `sown_ho_left`: a crate kept some, for the hold was full; then the others' crate has more than the owner's. Not cured, for
//! no game has had one. Not covered either: ammunition in a crate, which X4 puts aboard by another function (0x4e1420).
//! `sown_ho_beside`: on another thread than a step's, where nobody can say whose it is; must be 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::ware_amounts::proposed::COUNT;
use x4::{Address, Row, gate};

use super::{STOWED, deal, tell};
use crate::determinism::attention::view_points;
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::records::Numbers;
use crate::perf::sector_owner::wanted::x4s;
use crate::perf::sector_owner::{Decides, built, drops, dug, loot, requested, undone};

/// X4 puts wares into the holds of a ship as far as there is room: the ship, the list of what went in, the wares, what for,
/// and two marks it hands on.
pub(in crate::perf::sector_owner) type StowFn = extern "C" fn(Address, Address, Address, u32, usize, usize);
/// Where that stands (9.00).
pub(super) const STOW: u32 = 0x3f_c680;

/// Loads this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and a number made of them, the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See the top of the file.
static NONE: AtomicU64 = AtomicU64::new(0);
/// See `NONE`.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// See `NONE`.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// See `NONE`.
static BESIDE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
}

/// The record of a load: the ship, the ware, how much, the owner's game time.
pub(super) const fn numbers(ship: u64, ware: u64, much: u32, at: f64) -> Numbers {
    [ship, ware, much as u64, at.to_bits(), 0, 0, 0, 0]
}

/// See `StowFn`, at the five places.
pub(super) extern "C" fn on_stow(
    ship: Address,
    went_in: Address,
    wares: Address,
    what_for: u32,
    a: usize,
    b: usize,
) {
    let own = || x4s::<StowFn>(STOW)(ship, went_in, wares, what_for, a, b);
    if requested() && !gate::on_frame_thread() {
        count(&BESIDE);
    }
    match loot::taker(ship) {
        Decides::Everyone => own(),
        // Nothing went in. The list may be the one with the wares, and what it has X4 lets go of itself.
        Decides::Elsewhere => {
            went_in.offset(COUNT).store_plain::<usize>(0);
            count(&NONE);
        }
        Decides::Here => {
            // Only a crate gives X4 one list for both.
            let much = || drops::amounts(went_in).map(|own| u64::from(own.1)).sum::<u64>();
            let before = if went_in == wares { much() } else { 0 };
            own();
            LEFT.fetch_add(u64::from(before > much()), Relaxed);
            let key = deal::key(ship);
            for (ware, much) in drops::amounts(went_in).filter(|own| own.1 != 0) {
                let load = key.zip(deal::ware_key(ware)).zip(deal::now());
                let is_told = tell(STOWED, load.map(|((ship, ware), at)| numbers(ship, ware, much, at)));
                if let Some(((ship, ware), _)) = load.filter(|_| is_told) {
                    dug::digs(ship, ware, much); // in the hold at once, and nobody else knows of it yet
                }
                count(if is_told { &TOLD } else { &NAMELESS });
            }
        }
    }
}

/// Do `STOWED`, told by `slot`: on the others the ship has what it took on the owner.
pub(super) fn go(slot: u32, numbers: &Numbers) -> Option<()> {
    let [ship, ware, much, at, ..] = *numbers;
    count(&DONE);
    SUM.store(built::more(SUM.load(Relaxed), ship ^ ware, much, at), Relaxed);
    if slot != view_points::local_slot_now() || dug::comes(ship, ware, much as u32) {
        let took = deal::collect(deal::object(ship)?, deal::ware_of(ware)?, much as u32, f64::from_bits(at));
        undone::goods(ship, much as u32, took);
    }
    Some(())
}

/// Its part of the `PERF_NEAR` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_ho_told", &TOLD),
        ("sown_ho_done", &DONE),
        ("sown_ho_none", &NONE),
        ("sown_ho_nameless", &NAMELESS),
        ("sown_ho_left", &LEFT),
        ("sown_ho_beside", &BESIDE),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_ho_sum", SUM.load(Relaxed));
}
