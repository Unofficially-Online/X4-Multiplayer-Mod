//! WHO DIED IN THE DOCK OF A SHIP THAT IS DEAD STAYS WHERE IT DIED, on every PC.
//! When X4's event says of a ship in a dock that it was killed, X4 frees that dock: it moves the dead one into the store of the ship
//! or station the dock is part of (READING of 0x7cd6d0, which asks 0x418250). It leaves it where it is as long as the dock is busy
//! with a start or a landing (its state is 3 to 6), and that state is each PC's own: only the sector's owner works the start out.
//! MEASURED, far22-0584, both logs and both saves of 18,375: a fighter under fire laid out the laser tower 80246984775fcfb6
//! in 9,321 and died 17 steps later, with the tower in its bay on both PCs. In 9,341 the other PC alone moved the dead tower from the
//! bay into the store. At the owner it still lay in the bay 9,000 steps later. Every turn since was refused for it (`dock_kind:1`),
//! and the look of 18,612 found it once more (`sown_tu_unlike` 1). Nothing parted. That the owner's dock was busy is INFERENCE: no
//! row and no save has its state.
//! Nobody needs a dock of a dead ship again. So where a sector has an owner the answer is no for a dead ship in a dead one's dock.
//! A dead ship in the dock of one that lives is still X4's to decide, on each PC by its own dock: that is not covered.
//!
//! In `PERF_SINCE`: `sown_kd_stay`, dead ships that stay where they died, and `sown_kd_stay_sum`, made of them: the same on every PC,
//! and above 0 this stands. `sown_kd_else`, each PC's own: those X4 would have moved here; unlike, it was needed. `sown_kd_lives`,
//! X4's answers for a dead ship in the dock of one that lives, and `sown_kd_lives_sum`, made of them: unlike, the case that is not
//! covered came. `X4MP_DEAD_STAY=0`: X4 decides alone, as before; the same on every PC, for a counter-proof.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, lockstep, net};

use super::events::count;
use super::{leave, told};

/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// The random word's domain of the sums, "X4LDOCKD".
const DOMAIN: u64 = 0x5834_4c44_4f43_4b44;

/// See the head.
const SWITCH: &CStr = c"X4MP_DEAD_STAY";
/// See `SWITCH`.
static STAYS: AtomicBool = AtomicBool::new(true);
/// See the head: `sown_kd_stay`,
static STAY: AtomicU64 = AtomicU64::new(0);
/// `sown_kd_stay_sum`,
static STAY_SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_kd_else`,
static ELSE: AtomicU64 = AtomicU64::new(0);
/// `sown_kd_lives`
static LIVES: AtomicU64 = AtomicU64::new(0);
/// and `sown_kd_lives_sum`.
static LIVES_SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let is_off = net::environment_variable(SWITCH, &mut text) == 1 && text[0] == b'0';
    STAYS.store(!is_off, Relaxed);
    [&STAY, &STAY_SUM, &ELSE, &LIVES, &LIVES_SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Whether a dead ship goes into the store, where X4 says `may`: not one in a dock of what is dead itself.
pub(super) const fn is_stored(may: bool, holder_is_dead: bool) -> bool {
    may && !holder_is_dead
}

/// One ship's part of a sum: whoever has the same ships and answers has the same sum, in any order.
pub(super) fn mark(ship: u64, may: bool) -> u64 {
    lockstep::seed(DOMAIN, ship, may as u64, 0, 0, 0)
}

/// X4 asks whether `ship`, in a dock of `holder` in a sector with an owner, goes into the store there, and says `may` itself: what it
/// hears.
pub(super) fn answer(holder: Address, ship: Address, may: bool) -> bool {
    let is_dead = |own: Address| own.offset(component::CREATION_MODE).read::<u32>() == Some(WRECK);
    if !is_dead(ship) {
        return may;
    }
    let holder_is_dead = is_dead(holder);
    let (all, sum) = if holder_is_dead { (&STAY, &STAY_SUM) } else { (&LIVES, &LIVES_SUM) };
    count(all);
    // Of one that stays X4's own answer is each PC's own, so it is no part of that sum.
    let key = leave::key_by_all(told::runtime_of(ship)).unwrap_or(0);
    sum.fetch_add(mark(key, may && !holder_is_dead), Relaxed);
    if !STAYS.load(Relaxed) {
        return may;
    }
    let is_stored = is_stored(may, holder_is_dead);
    ELSE.fetch_add(u64::from(may != is_stored), Relaxed);
    is_stored
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_kd_stay", STAY.load(Relaxed)).hex64("sown_kd_stay_sum", STAY_SUM.load(Relaxed));
    row.u64("sown_kd_else", ELSE.load(Relaxed));
    row.u64("sown_kd_lives", LIVES.load(Relaxed)).hex64("sown_kd_lives_sum", LIVES_SUM.load(Relaxed));
}
