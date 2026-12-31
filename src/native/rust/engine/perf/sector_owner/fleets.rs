//! A commander takes a ship of a job that has lost its fleet, and X4 puts the commander's whole fleet in the order the jobs
//! ask for: ships that hang at the wrong one of it get another leader. In an owned sector the commander's script runs on the
//! owner's PC alone, and the leaders of some ships were others there from then on (MEASURED, s58-fight, step 1,195).
//!
//! That the ship has a new leader is told by `leaders`, and is done some steps later on every PC, the owner's too. So X4 does
//! not put the fleet in order at once: the ship is not in it yet. The owner tells that behind it in the same line
//! (`records`), and in that record's step every PC has X4 do it. The script asks nothing back.
//! X4 walks a list of jobs for it, in the order of their names: determinism/scripts/order_canon.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::controllable::proposed::GROUP_COUNT;
use x4::{Address, Row, gate};

use super::commands::Runs;
use super::events::count;
use super::gives::key_at;
use super::job_notes::{NOTES, NotesFn};
use super::leaders::role_in;
use super::records::{self, Numbers};
use super::wanted::{as_its, who, x4s};
use super::wishes::Asks;
use super::{built, leave};

/// X4 puts the fleet of a ship in order: the ship's job, the ship.
pub(super) type OrderFn = extern "C" fn(Address, Address);

/// See `OrderFn`. X4's scripts call it at one place, where `trade::sites` stands.
pub(super) const ORDER: u32 = 0xef_f400;
/// In X4's notes of a ship: its job by address, 0: none.
const JOB: usize = 8;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// Fleets put in order on every PC, by a record or because all of them run the script: the same on every PC.
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// Those that have other groups of followers since: the same on every PC.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Those, with the ship, its groups and the step: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    SUM.store(0, Relaxed);
}

/// A script has the fleet of `ship`, of the job `job`, put in order.
pub(super) extern "C" fn on_order(job: Address, ship: Address) {
    match who() {
        Runs::Elsewhere => {}
        Runs::Here => {
            // The second number is another one each time: a fleet that gets two ships in one step is put in order twice.
            let what = key_at(ship).map(|key| [key, ASKS.told.load(Relaxed), 0, 0]);
            ASKS.ask(records::FLEET_ORDER, what);
            if what.is_none() {
                // Only this PC has the ship: X4 does it, as it always did.
                x4s::<OrderFn>(ORDER)(job, ship);
            }
        }
        Runs::Everyone => order(job, ship),
    }
}

/// Every PC, in the record's step: the fleet is put in order.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |&[ship, ..]| {
        let Some(ship) = leave::here(ship) else {
            return false;
        };
        let notes = x4s::<NotesFn>(NOTES)(ship);
        let job = if notes.is_null() { Address::NULL } else { notes.offset(JOB).load_plain::<Address>() };
        if job.is_null() {
            return false;
        }
        as_its(ship, || order(job, ship));
        true
    });
}

/// Every PC has X4 do it, and notes what came of it.
fn order(job: Address, ship: Address) {
    let before = groups(ship);
    x4s::<OrderFn>(ORDER)(job, ship);
    let now = groups(ship);
    count(&ORDERED);
    if now != before {
        count(&CHANGED);
    }
    let key = key_at(ship).unwrap_or(0);
    SUM.store(built::more(SUM.load(Relaxed), key, u64::from(now), gate::tick()), Relaxed);
}

/// Which groups of followers the live ship `ship` has: bit n: its group n has a role.
pub(super) fn groups(ship: Address) -> u32 {
    let used = |&group: &u32| !role_in(ship, group).is_null();
    (1..GROUP_COUNT).filter(used).fold(0, |all, group| all | 1 << group)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_og_told", &ASKS.told),
        ("sown_og_strangers", &ASKS.strangers),
        ("sown_og_unsent", &ASKS.unsent),
        ("sown_og_done", &ASKS.done),
        ("sown_og_void", &ASKS.void),
        ("sown_og_ordered", &ORDERED),
        ("sown_og_changed", &CHANGED),
        ("sown_og_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_og_sum", SUM.load(Relaxed));
}
