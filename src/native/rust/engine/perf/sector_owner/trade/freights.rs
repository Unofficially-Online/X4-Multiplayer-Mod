//! The goods of a deal go from one hold into the other in one of two ways. When the two are docked X4 posts one event, and it
//! brings everything some seconds later. When they are not, drones carry the goods load by load, in a small traffic made for this
//! deal, and each load that arrives posts an event of its own (0x89ea70).
//!
//! THE FAULT. The event of the first way has its date from the start, so it comes in the same step on every PC. Of the drones each
//! PC works out for itself how they fly, and in a sector with an owner that is another way on each: on the PCs that do not own the
//! sector the small traffic hardly goes on. A deal that starts there goes the first way on every PC, or by drones that only the
//! owner's PC has (`air`). One whose drones were in the air when the sector got its owner did not. MEASURED (test-meets-0520, second world, a station's dock and the
//! ship at it): on the owner's PC the last load came before step 1,196, on the other in 2,365, 1,100 steps behind the opening,
//! when 78 of 203 pieces had come there. The ship undocked in 1,329 on one PC and in 2,537 on the other. By then the station's holds
//! had been set to the owner's long ago, goods and all, and the load came on top of that (READING). It was the only such deal in
//! eight games of that kit, and they had 3,286 arrivals in opened sectors: few deals go by drones, and most are over in time.
//!
//! THE CURE. In the step a sector gets an owner it is still everybody's, and its drones are the same on every PC. So every PC has
//! all that is still to come arrive in that step (`closes`), by the function X4's own event calls: the goods, the money and the
//! deal's end are as they always are, only up to about a minute sooner. The drones fly on. X4 finds no deal any more when one
//! arrives, and gives it back to its ship, as for a deal that was called off. One that arrives before that, in the second in which
//! X4 still knows the deal, is left alone (`air::on_arrived`).
//!
//! `sown_fr_deals`, `sown_fr_goods` and `sown_fr_sum`: deals ended so, their goods, and both as one number: the same on every PC.
//! `sown_fr_full`: more such deals in one sector than there is room for, must be 0. `sown_fr_late`: when a sector was handed over
//! goods were still on their way by drones, goal 0: a deal that began there without a script would show itself so.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::deal::{self, Trade};
use super::name;
use super::sites::{self, Site};
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::{built, traffic};

/// Goods of a deal have arrived: at whom, twice (whoever hears it, and whose event it was), the game time, the deal's number, how
/// much, when the load left, and the deal this one is a part of.
/// That is slot 85 of all that has holds, and nobody overrides it (`Site::Arrived`).
pub(super) type ArrivedFn = extern "C" fn(Address, Address, f64, u64, u32, u64, u64);

/// Deals with drones in one sector, at most.
const MOST: usize = 128;

/// See the top of the file.
static DEALS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static GOODS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LATE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
}

/// Who has the trade `number` in the list of what is under way now, the trade, and how much is still to come.
pub(super) fn under_way(number: u64) -> Option<(Address, u32)> {
    let trade = Trade::find(number)?;
    let side = trade.sides().into_iter().flatten().find(|&side| deal::is_under_way(side, number))?;
    let [to_come, _] = trade.amounts();
    (to_come != 0).then_some((side, to_come))
}

/// The trade `number` is under way: some of its goods are still to come.
pub(in crate::perf::sector_owner) fn is_under_way(number: u64) -> bool {
    under_way(number).is_some()
}

/// Every one of `found`, a name and a number, once and in the order of the names, into `room`; how many, and for how many there
/// was none. X4's list of traffic may have another order on each PC.
pub(super) fn in_order(found: impl Iterator<Item = [u64; 2]>, room: &mut [[u64; 2]]) -> (usize, u64) {
    let (mut used, mut left) = (0, 0);
    for own in found {
        if room[..used].contains(&own) {
            continue;
        }
        if let Some(place) = room.get_mut(used) {
            *place = own;
            used += 1;
        } else {
            left += 1;
        }
    }
    room[..used].sort_unstable();
    (used, left)
}

/// Every PC, in the step the live `sector` gets an owner, and before it does: what drones still carry there arrives now.
pub(in crate::perf::sector_owner) fn closes(sector: Address) {
    let Some(now) = deal::now() else { return };
    let mut room = [[0; 2]; MOST];
    let numbers = traffic::zones_under(sector).flat_map(traffic::all_in).filter_map(traffic::trade_of);
    let (used, left) = in_order(numbers.map(|number| [name(number).unwrap_or(0), number]), &mut room);
    FULL.fetch_add(left, Relaxed);
    for &[name, number] in &room[..used] {
        let Some((side, to_come)) = under_way(number) else { continue };
        sites::original::<ArrivedFn>(Site::Arrived)(side, side, now, number, to_come, now.to_bits(), 0);
        count(&DEALS);
        GOODS.fetch_add(to_come.into(), Relaxed);
        SUM.store(built::more(SUM.load(Relaxed), name, to_come.into(), now.to_bits()), Relaxed);
    }
}

/// A sector is handed over with this `traffic` in it. Only looks.
pub(in crate::perf::sector_owner) fn handed(traffic: Address) {
    if traffic::trade_of(traffic).and_then(under_way).is_some() {
        count(&LATE);
    }
}

/// Its part of the `PERF_LATEST` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_fr_deals", &DEALS),
        ("sown_fr_goods", &GOODS),
        ("sown_fr_full", &FULL),
        ("sown_fr_late", &LATE),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_fr_sum", SUM.load(Relaxed));
}
