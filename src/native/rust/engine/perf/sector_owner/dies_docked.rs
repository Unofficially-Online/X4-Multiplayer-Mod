//! WHO DIED IN THE DOCK OF A SHIP THAT IS DEAD STAYS WHERE IT DIED, on every PC.
//! When X4's event says of a ship in a dock that it was killed, X4 frees that dock: it moves the dead one into the store of the ship
//! or station the dock is part of (READING of 0x7cd6d0, which asks 0x418250). It leaves it where it is as long as the dock is busy
//! with a start or a landing (its state is 3 to 6), and that state is each PC's own: only the sector's owner works the start out.
//! MEASURED, far22-0584 (x4-pool26), both logs and both saves of 18,375: a fighter under fire laid out the laser tower 80246984775fcfb6
//! in 9,321 and died 17 steps later, with the tower in its bay on both PCs. In 9,341 the other PC alone moved the dead tower from the
//! bay into the store. At the owner it still lay in the bay 9,000 steps later. Every turn since was refused for it (`dock_kind:1`),
//! and the look of 18,612 found it once more (`sown_tu_unlike` 1). Nothing parted. That the owner's dock was busy is INFERENCE: no
//! row and no save has its state.
//! Nobody needs a dock of a dead ship again. So where a sector has an owner the answer is no for whoever is in a dead one's dock.
//! A dead ship in the dock of one that lives is still X4's to decide, on each PC by its own dock: that is not covered.
//! NEITHER IS A WRECK YET WHEN X4 ASKS (row 552). X4's kill tells the ship and all that hangs on it first, and marks them as wrecks
//! behind that (READING of 0x516ae0). So this rule, which went by that mark alone, never acted: MEASURED, `sown_kd_stay` 0 in all of
//! 143 test games with it, and in s6-0595w4-02-fight-own the fault itself, both logs and both saves of 17,067. A fighter laid out a
//! tower in 11,582 and was killed some 45 steps later, on both PCs at one game time; both are wrecks on both PCs, the tower in the bay
//! at its owner and in the store on the other PC, and the turn of 11,643 was refused for it. In a round of the published 0.29.9.3
//! four turns in a row were, for a tower of the same kind, and then a sector counts as lost (`misfits`). So whom a record had X4
//! kill in this step or the one before counts as dead here, too (`leave::stays_dead`).
//!
//! In `PERF_SINCE`: `sown_kd_stay`, ships that stay in a dead one's dock, and `sown_kd_stay_sum`, made of them: the same on every PC,
//! and above 0 this stands. Each ship counts once in them and in the two below, however often X4 asks. MEASURED (bay552-0595w11,
//! both logs and both saves): one answer on one PC and two on the other for each of two towers, and each lay in one place on both PCs
//! all the same; the sums were unlike by that alone. (That the second question came from those who wait for a dock is INFERENCE.)
//! `sown_kd_else`, each PC's own: answers of X4 that were turned round here. `sown_kd_lives`, dead ships in the dock of one that
//! lives, and `sown_kd_lives_sum`, made of them and X4's first answer: unlike, the case that is not covered came.
//! `X4MP_DEAD_STAY=0`: X4 decides alone, as before, here and in `aboard::killed`; the same on every PC, for a counter-proof.
//! `X4MP_TEST_LAYER_DIES=1`, for a test only: a ship whose script lays a laser tower out is shot down by nobody soon after
//! (`behind`), with the tower in its bay or about to leave it, but not a player's. `sown_kd_shot`, in `PERF_NEXT`, counts those, each
//! PC its own; 0 in every other game. Then no ship is told to go free of what dies, as if its zone had no name for all: that came by
//! itself once in some 155 games (r60on-dayB-0595w7, row 557), and it has X4 about to let go whom every PC was told to keep. Without
//! that ten of twelve ships told aboard were told to go free (MEASURED, bay552-0595w11), and all eight of its red twin.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, net};

use super::events::count;
use super::lasts::Lasts;
use super::{Decides, decides, jumps, leave, local, told};

/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// The random word's domain of the sums, "X4LDOCKD".
const DOMAIN: u64 = 0x5834_4c44_4f43_4b44;

/// See the head.
const SWITCH: &CStr = c"X4MP_DEAD_STAY";
/// See `SWITCH`.
static STAYS: AtomicBool = AtomicBool::new(true);
/// `1`, for a test: see the head.
const TEST: &CStr = c"X4MP_TEST_LAYER_DIES";
/// See `TEST`.
static LAYERS_DIE: AtomicBool = AtomicBool::new(false);
/// See `behind`: the fewest steps,
const BEHIND: u64 = 10;
/// and how many more at most.
const SPREAD: u64 = 36;
/// X4's reason for what was shot down.
const SHOT_DOWN: u32 = 2;
/// The ships that are to be shot, each with the step it laid its tower out in.
static LAID: [Cell<[u64; 2]>; 16] = [const { Cell::new([0; 2]) }; 16];
/// See `TEST`.
static SHOT: AtomicU64 = AtomicU64::new(0);
/// The ships that were asked for last, each by its key: see `sown_kd_stay`.
static ASKED: Lasts<1, 64> = Lasts::new();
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
    LAYERS_DIE.store(net::environment_variable(TEST, &mut text) == 1 && text[0] == b'1', Relaxed);
    LAID.iter().for_each(|own| own.set([0; 2]));
    ASKED.clear();
    [&STAY, &STAY_SUM, &ELSE, &LIVES, &LIVES_SUM, &SHOT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// See `TEST`: so many steps behind its tower the ship with the key `key` is shot, each at another moment of the tower's start. It was
/// 17 in far22-0584, 27 in srv98 and some 45 in the game above.
pub(super) const fn behind(key: u64) -> u64 {
    BEHIND + lockstep::mix(key) % SPREAD
}

/// The test: a script of the live `ship`, which this PC works out, has laid a tower out in this step.
pub(super) fn laid(ship: Address) {
    if !LAYERS_DIE.load(Relaxed) || jumps::is_their_ship(ship) || jumps::aboard(ship) != 0 {
        return;
    }
    let key = leave::key_by_all(told::runtime_of(ship));
    if let Some((key, free)) = key.zip(LAID.iter().find(|own| own.get()[0] == 0)) {
        free.set([key, gate::tick()]);
    }
}

/// Before this PC's next message, the test: X4 is asked for the end of each such ship whose time has come, and the owner tells it.
pub(super) fn shoots() {
    if !LAYERS_DIE.load(Relaxed) {
        return;
    }
    for own in &LAID {
        let [key, since] = own.get();
        if key == 0 || gate::tick() < since + behind(key) {
            continue;
        }
        own.set([0; 2]);
        let is_ours = |own: &Address| decides(local::sector_key(own.value())) == Decides::Here;
        if let Some(ship) = leave::here(key).filter(is_ours) {
            count(&SHOT);
            leave::ends(ship, SHOT_DOWN);
        }
    }
}

/// The rule stands in this session: see `SWITCH`.
pub(super) fn is_on() -> bool {
    STAYS.load(Relaxed)
}

/// The test: see `TEST`.
pub(super) fn is_tested() -> bool {
    LAYERS_DIE.load(Relaxed)
}

/// Whether a dead ship goes into the store, where X4 says `may`: not one in a dock of what is dead itself.
pub(super) const fn is_stored(may: bool, holder_is_dead: bool) -> bool {
    may && !holder_is_dead
}

/// A ship is dead, or X4 is killing it: it `is_wreck`, or a record had X4 kill it just now (`is_killed`).
pub(super) const fn is_dead(is_wreck: bool, is_killed: bool) -> bool {
    is_wreck || is_killed
}

/// The ship with the key `key` is none of the last ones `all`, and is from now on; 0, one without a key, is always new.
pub(super) fn is_first<const N: usize>(all: &Lasts<1, N>, key: u64) -> bool {
    let is_new = key == 0 || all.all().all(|[own]| own != key);
    if is_new && key != 0 {
        all.add([key]);
    }
    is_new
}

/// One ship's part of a sum: whoever has the same ships and answers has the same sum, in any order.
pub(super) fn mark(ship: u64, may: bool) -> u64 {
    lockstep::seed(DOMAIN, ship, may as u64, 0, 0, 0)
}

/// X4 asks whether `ship`, in a dock of `holder` in a sector with an owner, goes into the store there, and says `may` itself: what it
/// hears.
pub(super) fn answer(holder: Address, ship: Address, may: bool) -> bool {
    let dies = |own: Address| {
        let is_wreck = own.offset(component::CREATION_MODE).read::<u32>() == Some(WRECK);
        let key = || leave::key_by_all(told::runtime_of(own));
        is_dead(is_wreck, !is_wreck && key().is_some_and(|key| leave::stays_dead(key, gate::tick())))
    };
    let holder_is_dead = dies(holder);
    if !holder_is_dead && !dies(ship) {
        return may;
    }
    let (all, sum) = if holder_is_dead { (&STAY, &STAY_SUM) } else { (&LIVES, &LIVES_SUM) };
    let key = leave::key_by_all(told::runtime_of(ship)).unwrap_or(0);
    if is_first(&ASKED, key) {
        count(all);
        // Of one that stays X4's own answer is each PC's own, so it is no part of that sum.
        sum.fetch_add(mark(key, may && !holder_is_dead), Relaxed);
    }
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

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_kd_shot", SHOT.load(Relaxed));
}
