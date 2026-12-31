//! WHO CAME BEHIND THE LIST OF THE LOOK THAT OPENED A SECTOR. It is counted, and nothing is done about it.
//! A look at a sector that flies lists the ships there when it begins, and the marks of all PCs open the sector some steps later. A
//! ship that crosses the border in between stands in no list, and nobody compares it: for one with a player in it there is a look
//! more (`equal`, `FOR_PLAYERS`), for any other there is none. READING: its crossing is a record, with which every PC sets it from
//! the same numbers, so it may be the same everywhere all the same. No game says how often that comes, or that it did harm.
//! In `PERF_NOW`, the same on every PC: `sown_nc_late`, such ships that were in a sector when it opened; `sown_nc_sum`, made of
//! their keys; `sown_nc_last`, the last `LAST` of them, each with the step of the opening. A game that parts by a ship of this row
//! behind that step shows that they have to be looked at.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, lockstep, registry};

use super::events::count;
use super::{craft, hangs, leave, pilot};

/// So many are named.
const LAST: usize = 8;
/// The random word's domain of the sum, "X4LNOTCD".
const DOMAIN: u64 = 0x5834_4c4e_4f54_4344;

/// See the head: `sown_nc_late`,
static LATE: AtomicU64 = AtomicU64::new(0);
/// `sown_nc_sum`
static SUM: AtomicU64 = AtomicU64::new(0);
/// and `sown_nc_last`: the keys and the steps, each new one in the place of the oldest; 0: none.
static NAMED: [Cell<(u64, u64)>; LAST] = [const { Cell::new((0, 0)) }; LAST];

/// Another session begins.
pub(super) fn forget() {
    [&LATE, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    NAMED.iter().for_each(|own| own.set((0, 0)));
}

/// A ship's part of the sum: whoever has the same ships at the same openings has the same sum, in any order.
pub(super) fn mark(key: u64, tick: u64) -> u64 {
    lockstep::seed(DOMAIN, key, tick, 0, 0, 0)
}

/// The key of what has the runtime ID `runtime`, if it is a ship a look lists: one aboard no other that is not about to end.
fn listed(runtime: u64) -> Option<u64> {
    let own = Address::of(registry::find(runtime)?);
    let is_own =
        pilot::is_ship(own) && hangs::ship_over(hangs::parent_of(own)).is_none() && !craft::is_over(own);
    is_own.then(|| leave::key_by_all(runtime)).flatten()
}

/// Every PC, in step `tick`: a sector with these `objects` opens. `is_new` says of a key that the look that opens it did not list it.
pub(super) fn opens(tick: u64, objects: &[Cell<u64>], is_new: impl Fn(u64) -> bool) {
    for key in objects.iter().filter_map(|own| listed(own.get())).filter(|&key| is_new(key)) {
        NAMED[LATE.load(Relaxed) as usize % LAST].set((key, tick));
        count(&LATE);
        SUM.fetch_add(mark(key, tick), Relaxed);
    }
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_nc_late", LATE.load(Relaxed)).hex64("sown_nc_sum", SUM.load(Relaxed)).key("sown_nc_last");
    let named = NAMED.iter().map(Cell::get).filter(|own| own.0 != 0);
    if named.clone().count() == 0 {
        row.append_text("0");
    }
    for (n, (key, tick)) in named.enumerate() {
        row.append_text(if n == 0 { "" } else { "," }).append_hex_u64(key).append_text("@").append_u64(tick);
    }
}
