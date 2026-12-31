//! A station's offers follow each deal at once, as X4 has it: when a deal is booked there, when its goods go or its booking
//! ends, and when a script books by hand, X4 renews them, so that nobody else is promised the same goods.
//! The record of a deal called X4 for just that, and nothing came of it. Records are done behind a call of the UI's scripts,
//! and whatever brings a station up to date behind such a call is a menu's question, which leaves no trace
//! (presentation/ui/replay/ui_lazy). It is the same on every PC, so nobody parted by it: until its own renewal, 60 to 69
//! seconds later, a station went on to offer what was sold. MEASURED in five saves of games with owners: 16 to 26 pairs of
//! station and ware with more promised to traders than there was, 1 in two games without; in near24-save 20 ships had been
//! promised 4,506 of a ware of which 312 were there. The renewals and the looks at stock that owners tell (`RENEW`,
//! `STOCK`) did nothing either.
//! So in the step of a deal's record every PC
//! - brings the stations of a transfer up to date before it (`before`), as X4 does when it counts and takes their wares,
//! - and renews the offers of those it is about behind it (`behind`).
//! Which ones the record alone says. What X4 itself asks for on the way stays left out, as before: it is not the same on
//! every PC, for a trade may have ended on one already (MEASURED, plain20-load: 144 and 186 of some 3,900 renewals were
//! one PC's alone). Both lie outside `holds::through`: what a station makes meanwhile is no move of the record's.
//! A build that begins asks for its wares at once, too, and one that is over for no more (`changes`, asked by `built`).
//! An end renews only where something was still booked for the trade, as with X4; its owner tells that with it (`booked`).
//! `sown_so_offers` and `sown_so_stock` are the same on every PC and above 0; `sown_so_passed` is what ui_lazy let pass for
//! them, above both. `sown_rn_sum` says that the offers are the same behind each.
//! Not covered: a ship that offers something itself (X4 asks it, too); what the owner's scripts have promised and nobody was
//! told of yet, a few steps' worth: another script of the same sector may be promised it as well.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, guard};

use super::deal::{self, NOT_BOOKED, Trade};
use super::{END, HAND, MADE, RENEWS, START, apart, holds, sites};
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::records::Numbers;
use crate::perf::sector_owner::stock;

/// Every PC brings a station up to date now, in a record's step.
static IS_TOLD: AtomicBool = AtomicBool::new(false);
/// Stations whose offers were renewed behind a deal's record,
static OFFERS: AtomicU64 = AtomicU64::new(0);
/// and those brought up to date before one.
static STOCK: AtomicU64 = AtomicU64::new(0);
/// What of it came to ui_lazy, each part of a station that is brought up to date for itself.
static PASSED: AtomicU64 = AtomicU64::new(0);

/// See `IS_TOLD`; asked on the frame thread. What X4 brings up to date then is no question of a menu's or a script's.
pub(crate) fn is_told() -> bool {
    IS_TOLD.load(Relaxed)
}

/// X4 did so with one part of the station.
pub(crate) fn passed() {
    count(&PASSED);
}

/// Every PC in a record's step: `work` brings a station up to date.
fn told(work: impl FnOnce()) {
    let before = IS_TOLD.swap(true, Relaxed);
    guard::finally(work, || IS_TOLD.store(before, Relaxed));
}

/// Every PC in a record's step: X4 renews the offers of the live `station`, `now` or if they are due.
pub(super) fn renew(station: Address, now: bool) {
    stock::renews_now(station);
    told(|| sites::renew(station, now));
    stock::renewed(station);
}

/// The same, of the wares that are due there.
pub(super) fn bring_up_to_date(station: Address) {
    told(|| holds::bring_up_to_date(station));
}

/// Whose wares the record `numbers` counts or takes; 0: nobody.
pub(super) const fn who_moves(kind: u8, numbers: &Numbers) -> [u64; 2] {
    let [_, object, other, ..] = *numbers;
    if kind == START { [object, other] } else { [0; 2] }
}

/// Who offers something else behind it; 0: nobody.
pub(super) const fn who_offers(kind: u8, numbers: &Numbers) -> [u64; 2] {
    let [first, second, third, fourth, fifth, _, seventh, _] = *numbers;
    match kind {
        MADE if seventh as u32 & NOT_BOOKED == 0 => [second, 0],
        START if apart(fourth)[1] & RENEWS != 0 => [second, 0],
        END => [if fifth & 1 != 0 { third } else { 0 }, if fifth & 2 != 0 { fourth } else { 0 }],
        HAND => [first, 0],
        _ => [0; 2],
    }
}

/// The owner, for the end of the trade `number`: at which of its two sides something is booked for it, a bit for each.
pub(super) fn booked(number: u64) -> u64 {
    let sides = Trade::find(number).map_or([None; 2], Trade::sides);
    let is_booked = |side: Option<Address>| side.is_some_and(|side| holds::is_booked(side, number));
    u64::from(is_booked(sides[0])) | u64::from(is_booked(sides[1])) << 1
}

/// Those of `keys` that are here, on every PC, and make or offer something.
fn stations(keys: [u64; 2]) -> impl Iterator<Item = Address> {
    keys.into_iter().filter(|&key| key != 0).filter_map(deal::object).filter(|&own| stock::is_common(own))
}

/// Every PC, before it does this record.
pub(super) fn before(kind: u8, numbers: &Numbers) {
    for station in stations(who_moves(kind, numbers)) {
        bring_up_to_date(station);
        count(&STOCK);
    }
}

/// And behind it.
pub(super) fn behind(kind: u8, numbers: &Numbers) {
    stations(who_offers(kind, numbers)).for_each(changes);
}

/// Every PC in a record's step: what the live `station` has, needs or makes has changed. X4 renews its offers at once then.
pub(in crate::perf::sector_owner) fn changes(station: Address) {
    if stock::is_common(station) {
        renew(station, true);
        count(&OFFERS);
    }
}

/// Its part of the `PERF_LATEST` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    for (name, own) in [("sown_so_offers", &OFFERS), ("sown_so_stock", &STOCK), ("sown_so_passed", &PASSED)] {
        row.u64(name, own.load(Relaxed));
    }
}
