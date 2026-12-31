//! HOW FAST THE OTHERS TAKE A PLAYER'S SHIP TO BE. Every autopilot that gives way to a ship reads its speed where X4's pathing has
//! it, in the one of two banks of the ship's Agent whose turn it is. For a ship that steers itself each pass writes it there.
//! For one that a player flies by hand X4 writes only its place in each step. Its speed stays as it was written last, and that is
//! done when the ship changes its zone (0xea5790, both banks: 0xe981b0), and when something else sets its speed (0xd8a5d0, that
//! one bank alone which is written to). And no pass takes it from one bank into the other for such a ship (READING, 0xe8f250).
//! So what others give way to is how fast it was at some earlier time, and in a sector with an owner that is another time on
//! each PC. When a sector is handed over, the state of its ships has no part that says it; `level` sets the ship's own speed,
//! and by that one of the two banks, which one is each PC's own.
//! MEASURED (near21-stay, test-meets-0521, kit 0521): a few steps behind a hand-over with a player's ship among them ships of X4
//! had the same things around them on both PCs and other numbers for them, and flew apart. That it was this speed is
//! INFERENCE.
//! So wherever a flight forgets what each PC kept for itself (`kept`: a hand-over, an opening, a ship that crosses from
//! one sector of an owner into another) both banks say how fast the ship is now, which was told (`level`). X4 writes the
//! very same words there when it sets the speed of such a ship. If one of X4's own orders to set it still waits for the next
//! step on this PC, it says the same from then on, else it would write the older speed over both (`waits`).
//! Behind it all PCs have the same: the ship changes its zone in the same step on all of them. A ship that comes over a border
//! with its sector does so, too, and X4 writes both banks then.
//! Not for a ship that X4's autopilot flies for its player, or a highway: it has a model that flies it, and each pass writes.
//! `sown_sw_set`: ships whose banks were set so, and `sown_sw_sum`, what they say: the same on every PC. In a sector that flies
//! until it is found equal the ship is some steps further on at its player's PC, and the sum has it only when that opens.
//! `sown_sw_other`: those where a bank said something else on this PC, so here two PCs could have parted; `sown_sw_waited`: orders
//! that waited: both each PC's own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, pathing_manager, pathing_state, player_controller};
use x4::{Address, Row, gate, image, lockstep};

use super::events::count;
use super::{built, hushed};
use crate::determinism::navigation::path_transforms;
use crate::perf::pipe_path;

/// Speed and spin, four numbers each, of which X4 uses three: where the controller has them, in a bank, and in an order.
type Motion = [u64; 4];
/// In a bank: the speed, and the spin behind it.
const SPEED: usize = pathing_state::proposed::LINEAR_VELOCITY;
/// In one of X4's orders to set them.
const ORDERED: usize = 0x10;
/// The class of that order (`U::Path::SetVelocityOrder`).
const SETS_SPEED: u64 = 0x2c5_1498;

/// Ships whose banks were set,
static SET: AtomicU64 = AtomicU64::new(0);
/// and what they say. The same on every PC.
pub(super) static SUM: AtomicU64 = AtomicU64::new(0);
/// Those where a bank said something else here,
static OTHER: AtomicU64 = AtomicU64::new(0);
/// and orders that waited here.
static WAITED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SET, &SUM, &OTHER, &WAITED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step, between two steps: the `ship` with this `key` and the ID `runtime`, which the controller `own`
/// steers by `agent`, is as fast for the others as it is, when a player flies it by hand.
pub(super) fn anew([ship, agent, own]: [Address; 3], key: u64, runtime: u64) {
    let has_model = !agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>().is_null();
    if has_model || !path_transforms::has_player_controller(ship) {
        return;
    }
    pipe_path::before_lock(); // a pass at work reads what goes here
    let now = own.offset(player_controller::VELOCITY).load_plain::<Motion>();
    OTHER.fetch_add(says(agent, now).into(), Relaxed);
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if !manager.is_null() {
        let class =
            |order: Address| order.read::<Address>().map_or(0, |table| image::rva900_of(table) as u64);
        WAITED.fetch_add(waits(manager.offset(pathing_manager::ORDERS), runtime, now, class), Relaxed);
    }
    count(&SET);
    SUM.fetch_add(sum(key, now, gate::tick()), Relaxed);
}

/// Both banks of `agent` say that its ship moves so: `now`. Whether one said something else.
pub(super) fn says(agent: Address, now: Motion) -> bool {
    let banks = agent.offset(navigation_agent::STATE_BANKS + SPEED);
    let mut other = false;
    for at in [0, pathing_state::BANK_SIZE as usize].map(|bank| banks.offset(bank)) {
        other |= at.load_plain::<Motion>() != now;
        at.store_plain::<Motion>(now);
    }
    other
}

/// What waits in X4's `list` to set the speed of the ship `runtime` sets it to `now`; how many orders that were.
pub(super) fn waits(list: Address, runtime: u64, now: Motion, class: impl Fn(Address) -> u64) -> u64 {
    let nodes = core::iter::successors(hushed::first_of(list), |&node| hushed::behind(list, node));
    let of_it = nodes
        .take(hushed::ENTRIES)
        .filter(|node| runtime != 0 && node.offset(hushed::SHIP).load_plain::<u64>() == runtime)
        .map(|node| node.offset(hushed::ORDER).load_plain::<Address>());
    of_it
        .filter(|&order| !order.is_null() && class(order) == SETS_SPEED)
        .map(|order| order.offset(ORDERED).store_plain::<Motion>(now))
        .count() as u64
}

/// One number for the ship `key` that moves so in step `tick`. Added up, so the order of the ships does not matter.
pub(super) fn sum(key: u64, now: Motion, tick: u64) -> u64 {
    let [speed, ahead, spin, last] = now;
    lockstep::mix(built::more(built::more(key, speed, ahead, tick), spin, last, 0))
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_sw_set", SET.load(Relaxed));
    row.hex_u64("sown_sw_sum", SUM.load(Relaxed));
    row.u64("sown_sw_other", OTHER.load(Relaxed));
    row.u64("sown_sw_waited", WAITED.load(Relaxed));
}
