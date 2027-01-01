//! AN ORDER THAT HAS BEGUN, AND NOBODY IS AT IT, IS READY AGAIN (row 520).
//! X4's first script of a pilot (`orders.base`, READING) takes up the order its ship is at only when that is `ready`. When it is
//! `started` or `critical` somebody else's script must be at it: then it asks for another one, makes the ship a new default order,
//! to wait, looks again a tenth of a second later, and so on for ever, until somebody gives the ship a new order. X4 itself never
//! has such an order: with the script that was at it, it makes it ready. COUNTED in two saves of the owner's game (16,033 and
//! 16,472 orders): of X4's own ships not one is `started` or `critical` without a script.
//! WE HAVE SUCH ONES. In the copies of a sector another PC works out the orders are ready ones, for they were made anew and no
//! script runs there; but those of a player's ships are shown with the state they have on that PC, for the maps (`order_lists`).
//! When the copies' pilots then begin without new orders, those ships stand for good, on every PC alike, so that nothing parts:
//! - behind a PC that LEFT: nobody tells what its sectors' pilots are to do, and they go on with what the copies have
//!   (`travel::free`). MEASURED (the owner's game, build 0.29.9.3, 31 Dec): place 2 of three dropped out at 4,680. Its sector with
//!   five ships of its company opened at 4,699, and 45 seconds later, in the save, those five stood with `started` orders and the
//!   first script alone, in a sector where all ships of X4's own flew on. The next round was loaded from that save;
//! - behind a hand-over, a ship that came into the sector while it was on its way (`travel::came`) and was shown since (READING);
//! - behind the load of a save in which one PC's copies were written as they were: an autosave (READING).
//!
//! SO A PILOT WHO BEGINS FINDS READY ORDERS (`travel::begin`, `pilot_begins`): each of his ship's that has begun and has no script
//! is made ready, right before he begins. Nobody hears of it. What the order is about, where it goes and its deal stay.
//! AND SO DOES EVERYBODY BEHIND A LOAD: before the first step of a session all orders X4 has are looked at once, those of ships on
//! a highway and in a dock, too, and the same is done. Every PC has loaded the same save. Whoever joins loads what the others
//! made ready in the step of the save (`joiners::step`), so there is nothing left to do for that PC alone.
//!
//! In `PERF_NEXT`: `sown_ua_begun`, orders made ready for a pilot who began, and `_begun_sum`, one number of them: the same on
//! every PC behind one that left; behind a hand-over each PC's own, for the sector's owner has none. `sown_ua_seen`, the orders
//! that were looked at behind a load, above 0 or nobody looked; `_healed`, those of them made ready, and `_healed_sum`: the same on
//! every PC. `_healed` above 0: that save would have had ships that stand.
//! `X4MP_ORDERS_READY=0`, the host's word for all: nothing is done, to have the fault once more.
//! Not covered: a ship that stood for a while has lost the default order it had, for X4's script made it one to wait, and nobody
//! can say what it was. An order that waited for others at a point and was shown as one that had come there does not wait for
//! them a second time. An order with goods on their way (`critical`) begins at its start, as when X4 puts another pilot in.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::ai_order;
use x4::{Address, Row, gate, lockstep};

use super::orders::{self, ENDING, READY};
use super::{numbers, turns, world_stands};

/// The switch.
const SWITCH: &CStr = c"X4MP_ORDERS_READY";
/// The random word's domain, "X4LUNATT".
const DOMAIN: u64 = 0x5834_4c55_4e41_5454;

/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// The session's first step has begun, and all orders were looked at.
static IS_DONE: AtomicBool = AtomicBool::new(false);
static BEGUN: AtomicU64 = AtomicU64::new(0);
static BEGUN_SUM: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static HEALED: AtomicU64 = AtomicU64::new(0);
static HEALED_SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&BEGUN, &BEGUN_SUM, &SEEN, &HEALED, &HEALED_SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_DONE.store(false, Relaxed);
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
}

/// An order in `state` whose script stands at `script`, 0: none is at it, has begun and nobody goes on with it.
pub(super) const fn is_left(state: u32, script: usize) -> bool {
    state > READY && state < ENDING && script == 0
}

/// `order` is ready when nobody is at it. Whether it was made so.
pub(super) fn is_made_ready(order: Address) -> bool {
    let state = order.offset(ai_order::STATE);
    let is_left = is_left(state.load_plain::<u32>(), order.offset(ai_order::CONTEXT).load_plain::<usize>());
    if is_left {
        state.store_plain::<u32>(READY);
    }
    is_left
}

/// The pilot of `ship`, which has the key `key`, begins in step `tick`.
pub(super) fn pilot_begins(tick: u64, ship: Address, key: u64) {
    if IS_OFF.load(Relaxed) {
        return;
    }
    for (at, order) in orders::queue(ship).chain(orders::default_of(ship)).enumerate() {
        if !order.is_null() && is_made_ready(order) {
            BEGUN.fetch_add(1, Relaxed);
            BEGUN_SUM.fetch_add(lockstep::seed(DOMAIN, tick, key, at as u64, 0, 0), Relaxed);
        }
    }
}

/// On the frame thread at the start of every step: before the session's first one all orders are looked at.
pub(crate) fn step_begin() {
    if !IS_DONE.load(Relaxed) && gate::boot_phase() == 3 && world_stands() {
        IS_DONE.store(true, Relaxed);
        look();
    }
}

/// Every PC in the same step, or behind the load of the same save: whoever's order has begun and has no script has a ready one.
pub(super) fn look() {
    if IS_OFF.load(Relaxed) {
        return;
    }
    numbers::each_order(|order| {
        SEEN.fetch_add(1, Relaxed);
        if is_made_ready(order) {
            let ship = order.offset(ai_order::proposed::SHIP).load_plain::<u64>();
            HEALED.fetch_add(1, Relaxed);
            HEALED_SUM.fetch_add(lockstep::seed(DOMAIN, ship, orders::number_here(order), 1, 0, 0), Relaxed);
        }
    });
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ua_begun", BEGUN.load(Relaxed)).hex64("sown_ua_begun_sum", BEGUN_SUM.load(Relaxed));
    row.u64("sown_ua_seen", SEEN.load(Relaxed)).u64("sown_ua_healed", HEALED.load(Relaxed));
    row.hex64("sown_ua_healed_sum", HEALED_SUM.load(Relaxed));
}
