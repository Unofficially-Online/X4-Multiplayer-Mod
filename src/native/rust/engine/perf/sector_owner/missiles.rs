//! When a missile looks along its way. X4 does it before it moves the missile, when 0.05 s have gone since the last look
//! (0x566d20), and writes down the moment: a step is 0.05 s, so rounding decides whether that is with the next step or the one
//! behind it. While a sector has an owner the others get his missile with a turn, some steps after he shot it, and it looks in
//! other steps there. What it is about to hit it would hit in another step on each PC once the sector is everybody's.
//! So in the step a sector is handed over (`handed`) all of them have looked at the same moment on every PC, and look in the
//! same steps from then on. The next step's look is left out: a missile that the owner's record has just put elsewhere still
//! stands at its old place there, and would look along the way between the two (own_snap/drifts_of.h).
//! WHAT A SHIP THAT WAS OTHERWISE HAS IN THE AIR (`ended`): while a sector flies all PCs look whether its ships are equal
//! (`equal`), and one that is not is put right. The missile it shot before is on one PC alone, or on another way, and so is
//! one that flies at it, or that it met. No PC can say which: a missile shot there has a number of each PC's own. So in the
//! step a look begins behind a ship that was put, all missiles and flares in the sector end on every PC, as when their time
//! is up: they burst and do no damage. What they did before stands in hull and shields, which that look reads. It costs the
//! missiles in the air at such a meeting, a player's own too; none where no ship had to be put right.
//! IN A SECTOR THAT STANDS (`stood`) nothing is put with a look that flies, and what its owner has in the air is there on no
//! other PC: a turn tells where a missile is that everybody has, not a new one. MEASURED: in every game of 0550 to 0555 with a
//! missile in the air at a hand-over (`sown_mi_anew`) one PC alone had it, 16 of 16. Where the sector flies the first look
//! ends them; in one that stands they fly on, and what they hit when it is everybody's is hit on that PC alone (READING; two
//! such hand-overs were seen, docks52-own1-ways 3,440 and s3-0553h-12-ring3 3,980, no parting behind them has its cause here).
//! So they end in the step of the hand-over there, too. Nobody is near enough to see it. `sown_mi_stood` counts them.
//! WHAT THE NUMBERS SAY. `sown_mi_anew` and `sown_mi_sum` are to be the same on every PC, so they have only missiles that were in the
//! air before the sector had an owner. One shot under an owner is on his PC alone, as above: `sown_mi_alone`, in `PERF_NOW`, how
//! many of those were there at a hand-over, each PC's own. MEASURED (first93-0593, 1,580): three on PC 1, and with them
//! `sown_kp_ships`, `sown_kp_in_flight` and `sown_cu_ships` were unlike by exactly three for good, in a game in step. So a
//! missile is in none of those any more, nor in `sown_wh_made` (`kept`, `missed`, `whose`).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, countermeasure, missile};
use x4::{Address, Cell, Row, guard, image, lockstep, registry};

use super::ahead::now;
use super::events::count;
use super::{leave, local};

/// In a missile: when it last looked, a game time.
const LOOKED: usize = 0x420;
/// They looked so many seconds after the step of the hand-over: the next step is too early for a look, the one behind it not.
const AFTER: f64 = 0.01;
/// Why X4 ends a missile whose time is up (0x606450).
const TIME_UP: u32 = 0xe;

/// U::Component's own end of an object: the object, why, who did it, when.
type KillFn = extern "C" fn(Address, u32, Address, f64);

/// Missiles that look anew, from before their sector had an owner,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// and one number made of them all, in no order: both the same on every PC, or a missile is not there on one.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those shot under an owner: each PC's own number.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Looks behind a ship that was put, at whose begin all missiles ended: the same on every PC.
static CLEARED: AtomicU64 = AtomicU64::new(0);
/// Missiles and flares that ended then: each PC's own number.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Those that ended at the hand-over of a sector that stands: each PC's own number.
static STOOD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ANEW, &SUM, &ALONE, &CLEARED, &ENDED, &STOOD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// `object` is a missile.
pub(super) fn is_one(object: Address) -> bool {
    object.read::<Address>() == Some(image::address(missile::global::VTABLE.rva))
}

/// When the missile at `own` looked last, as it is written there.
pub(super) fn when_looked(own: Address) -> u64 {
    own.offset(LOOKED).load_plain()
}

/// The missile at `own` looked at `now`, as far as the next step goes.
pub(super) fn looked(own: Address, now: f64) {
    own.offset(LOOKED).store_plain::<f64>(now + AFTER);
}

/// Every PC, in the step a sector with the `objects` is nobody's again.
pub(super) fn handed(objects: &[Cell<u64>]) {
    let Some(now) = now() else { return };
    for runtime in objects.iter().map(Cell::get) {
        let Some(own) = registry::find(runtime).map(Address::of).filter(|&own| is_one(own)) else {
            continue;
        };
        looked(own, now);
        if leave::only_here(runtime) {
            count(&ALONE);
            continue;
        }
        count(&ANEW);
        SUM.fetch_add(lockstep::mix(leave::key_by_all(runtime).unwrap_or(0)), Relaxed);
    }
}

/// `object` is a flare.
fn is_flare(object: Address) -> bool {
    object.read::<Address>() == Some(image::address(countermeasure::global::VTABLE.rva))
}

/// Every PC, in the step a look begins at a sector with the `objects` that flies, behind a ship that was put: what flies there
/// ends. X4 hears of it in the next step, when the sector still has its owner: what comes of it has numbers of each PC's own.
pub(super) fn ended(objects: &[Cell<u64>]) {
    count(&CLEARED);
    end(objects, &ENDED);
}

/// Every PC, in the step a sector with the `objects` is handed over that stands until its ships are found equal.
pub(super) fn stood(objects: &[Cell<u64>]) {
    end(objects, &STOOD);
}

/// The missiles and flares among the `objects` end, and `why` counts them.
fn end(objects: &[Cell<u64>], why: &AtomicU64) {
    let Some(now) = now() else { return };
    let all = objects.iter().filter_map(|own| registry::find(own.get()).map(Address::of));
    let kill = |own| component::function::KILL.as_c_fn::<KillFn>()(own, TIME_UP, Address::NULL, now);
    let as_is = leave::is_as_is();
    leave::as_is(true); // no record tells it: every PC does it by itself
    let end_all = || {
        for own in all.filter(|&own| is_one(own) || is_flare(own)) {
            local::by_some(|| kill(own));
            count(why);
        }
    };
    guard::finally(end_all, || leave::as_is(as_is));
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mi_anew", ANEW.load(Relaxed));
    row.hex_u64("sown_mi_sum", SUM.load(Relaxed));
    row.u64("sown_mi_cleared", CLEARED.load(Relaxed));
    row.u64("sown_mi_ended", ENDED.load(Relaxed));
    row.u64("sown_mi_stood", STOOD.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_mi_alone", ALONE.load(Relaxed));
}
