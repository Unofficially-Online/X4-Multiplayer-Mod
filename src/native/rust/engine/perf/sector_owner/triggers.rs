//! A SHOT PRESSED WHILE X4 DOES NOTHING WITH THE PLAYER'S SECTOR IS KEPT (row 448). The guns of a player's ship have a trigger that
//! is written before each step, as the player holds it then (players/slots/pilot_fire), and they look at it in the Move of their
//! sector. Where that Move is left out nobody looks. Who still held the button behind that had the shots later, and who had let go
//! had none (READING, share-audit). A sector's Move is left out
//! - on its owner's PC, where the sector stands still for a turn (`turns`): up to 65 steps were MEASURED behind a far jump
//!   (arms554own-0595w13-on), and a turn whose last part has gone when somebody comes in still stands until its record is here;
//! - on every PC, in three steps of four, where it flies behind a hand-over and not all PCs have the word yet that somebody
//!   came in (`full_pace`): 15 steps were MEASURED (crew463b-0595w11, 7,100).
//! So a trigger that was written for such a step is written for the next one as well, whatever the player holds then, until the
//! sector has had its Move. What was pressed gives the shots of one step, as the shortest press gives elsewhere, and never more.
//!
//! WHO KEEPS IT. In the second case every PC leaves the same steps out, so all keep the same. In the first the owner alone works
//! the ship out, and no other PC has its guns shoot: he alone keeps it. In the step in which the sector is handed over or opens,
//! and from which on others work the ship out as well, nobody has any (`handed`).
//! It is given up when the player flies another ship, leaves the controls, dies, goes into travel mode, or has waited for
//! `PATIENCE` steps. What charges the long scan is no shot.
//!
//! Each PC's own: `sown_tg_left`, steps written for a player whose sector had no Move then; `sown_tg_kept`, steps in which a trigger
//! was written that the player no longer held; `sown_tg_given`, presses that were kept so and had their step: above 0 this has
//! done something; `sown_tg_late`, those given up for `PATIENCE`. `X4MP_TRIGGERS_KEPT=0`, the same on every PC: none is kept.
//! Not covered: the one step of the crossing itself, in which the ship changes its zone; and the steps a PC makes up for in a
//! sector that flies (`missed`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, net};

use super::events::count;
use super::{Decides, decides, flies, requested};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// The switch.
const SWITCH: &CStr = c"X4MP_TRIGGERS_KEPT";
/// The two triggers, as players/slots/pilot_fire has them in a number, and that the second one charges the long scan now.
const PRIMARY: u8 = 1;
const SECONDARY: u8 = 2;
const SCANNING: u8 = 4;
/// So many steps a press waits at most: two seconds.
const PATIENCE: u64 = 60;

/// What is pressed is kept.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// For each player's slot the sector whose Move was left out while that player was in it, by its key, and the last such step.
static LEFT_OUT: [[AtomicU64; 2]; PLAYERS_MAX + 1] =
    [const { [const { AtomicU64::new(0) }; 2] }; PLAYERS_MAX + 1];
/// What was written for each slot last.
static WRITTEN: [Cell<Written>; PLAYERS_MAX + 1] = [const { Cell::new(Written::NONE) }; PLAYERS_MAX + 1];
/// See the head.
static LEFT: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static GIVEN: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);

/// The triggers as they were written for a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Written {
    /// The step.
    pub tick: u64,
    /// The ship, by its place.
    pub ship: usize,
    /// What was written, `PRIMARY`, `SECONDARY` and `SCANNING`.
    pub triggers: u8,
    /// Of these the ones the player did not hold in that step any more.
    pub kept: u8,
    /// The step since which something waits; 0: nothing does.
    pub since: u64,
}

impl Written {
    /// Nothing was.
    pub(super) const NONE: Self = Self { tick: 0, ship: 0, triggers: 0, kept: 0, since: 0 };
}

/// What is written for step `tick`, in which the player holds `held` in the ship at `ship`, behind what was written `before`.
/// `left_out`: the sector had no Move in the step before this one.
pub(super) const fn next(before: Written, tick: u64, ship: usize, held: u8, left_out: bool) -> Written {
    let waits = left_out && before.tick + 1 == tick && before.ship == ship;
    let shots = if before.triggers & SCANNING != 0 { PRIMARY } else { PRIMARY | SECONDARY };
    let waiting = if waits { before.triggers & shots } else { 0 };
    let since = match (waiting, before.since) {
        (0, _) => 0,
        (_, 0) => before.tick,
        (_, since) => since,
    };
    if waiting != 0 && tick - since > PATIENCE {
        return Written { tick, ship, triggers: held, kept: 0, since: 0 };
    }
    Written { tick, ship, triggers: held | waiting, kept: waiting & !held, since }
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    LEFT_OUT.iter().flatten().chain([&LEFT, &KEPT, &GIVEN, &LATE]).for_each(|own| own.store(0, Relaxed));
    WRITTEN.iter().for_each(|own| own.set(Written::NONE));
}

/// The Move of the sector `key` with the runtime ID `runtime` is left out in this step. `for_turn`: it stands for its owner's turn,
/// on this PC alone; else every PC leaves it out that works it out.
pub(crate) fn left_out(key: u64, runtime: u64, for_turn: bool) {
    if !requested() || !view_points::is_player_sector_rid(runtime) {
        return;
    }
    if !for_turn && decides(key) == Decides::Elsewhere && !flies::is_so(key) {
        return;
    }
    for own in view_points::slots_in(runtime).filter_map(|slot| LEFT_OUT.get(slot as usize)) {
        own[0].store(key, Relaxed);
        own[1].store(gate::tick(), Relaxed);
    }
}

/// Every PC: the sector `key` is handed over in this step, or opens.
pub(super) fn handed(key: u64) {
    LEFT_OUT.iter().filter(|own| own[0].load(Relaxed) == key).for_each(|own| own[1].store(0, Relaxed));
}

/// Before step `tick` the player `slot` holds `held` in the ship at `ship`: what is written for the guns. `shoots`: it can shoot now.
pub(crate) fn written(slot: u32, tick: u64, ship: usize, held: u8, shoots: bool) -> u8 {
    let place = slot as usize;
    let Some((own, left)) = WRITTEN.get(place).zip(LEFT_OUT.get(place)).filter(|_| requested()) else {
        return held;
    };
    let is_left_out = tick > 1 && left[1].load(Relaxed) + 1 == tick;
    LEFT.fetch_add(is_left_out.into(), Relaxed);
    let before = own.get();
    let now = next(before, tick, ship, held, is_left_out && shoots && IS_ON.load(Relaxed));
    own.set(now);
    if now.kept != 0 {
        count(&KEPT);
    } else if before.kept != 0 && before.tick + 1 == tick && before.ship == ship && shoots {
        count(if is_left_out { &LATE } else { &GIVEN });
    }
    now.triggers
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_tg_left", LEFT.load(Relaxed)).u64("sown_tg_kept", KEPT.load(Relaxed));
    row.u64("sown_tg_given", GIVEN.load(Relaxed)).u64("sown_tg_late", LATE.load(Relaxed));
}
