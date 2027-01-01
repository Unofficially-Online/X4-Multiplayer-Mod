//! A MENU OVER A SHIP IN TRAVEL: WHETHER ITS PLAYER'S HANDS STAY ON THE CONTROLS SAYS THAT PLAYER'S OWN PC (row 519).
//! A menu of player 2 to 8 leaves their hands on the controls while their ship travels, so the ship flies on as player 1's does
//! (the menu hold, players/input/pilot_stock/c_kept_space.h). Whether it travels each PC asked its own copy of the ship, in the
//! step of the press.
//! MEASURED (row 519, a game of players on three PCs, 0.29.9.3, the logs of two of them): player 2 opened the map in 3,430, their
//! ship on a highway in a sector of their own PC's. The server left their hands on the controls, their own PC took them off, and
//! the step check parted the game in that step, by this alone. Both PCs had counted the same start and end of the player's travel,
//! the end some 450 steps before. INFERENCE: what was left is the travel drive of the ship, still on in the server's copy.
//! In a sector one PC works out for all, every other PC has such a copy, and a rule that asks it in the step of a press parts.
//!
//! So that player's own PC answers as it writes the press into the record of its step, and every PC does what the record says,
//! in every sector and with sharing off as well. It asks its own ship and its own player's autopilot; a press of the travel key that
//! is on its way still counts as done. No step is waited for. The flight control and the option 'Maintain Speed in Menus', which
//! every PC asks beside it, come out of the records.
//!
//! In `PERF_NEXT`. The same on every PC: `sown_mh_done`, menus of player 2 to 8 opened and closed, above 0 this stands;
//! `sown_mh_kept`, those that left the hands where they were; `sown_mh_sum`, made of when, whose, and what became of it. Each PC's
//! own: `sown_mh_other`, those in which the copy here would have said otherwise: above 0 on one PC THIS WAS NEEDED; and
//! `sown_mh_last`, the step of the last one. On the player's own PC it may count as well, for it answers some steps ahead.
//! `X4MP_MENU_ONE=0`, the red game: every PC asks its own copy again, and all is counted the same.
//! Not covered: why the drive's state stays on in a copy, and what else asks it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep, net};

use super::events::count;
use crate::players::slots::pilot_slots;

/// `0`: each PC asks its own copy of the ship.
const SWITCH: &CStr = c"X4MP_MENU_ONE";
/// Of `SUM`.
const MENU: u64 = 0x4d45_4e55_5f4f_4e45;

/// See the head.
static DONE: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static OTHER: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
/// This PC's player pressed the travel key last in this step, plus one (0: never),
static PRESSED: AtomicU64 = AtomicU64::new(0);
/// to begin to travel.
static IS_START: AtomicBool = AtomicBool::new(false);
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    [&DONE, &KEPT, &SUM, &OTHER, &LAST, &PRESSED].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_OFF.store(text.get(..length) == Some(b"0"), Relaxed);
}

/// Whether the hands stay on the controls, by the ship that flies on its `autopilot` (a runtime ID; 0 and None: none does), by the
/// press of the travel key that is on its way (None: none is) and by whether the ship travels now.
pub(super) fn keeps(autopilot: Option<u64>, pressed: Option<bool>, travels: bool) -> bool {
    autopilot.is_none_or(|ship| ship == 0) && pressed.unwrap_or(travels)
}

/// The press of the travel key that is on its way in the step `now`, when a press is done `delay` steps later and the last one came
/// in the step `pressed` less one (0: never): whether it `starts`. None: none is.
pub(super) fn on_its_way(pressed: u64, starts: bool, now: u64, delay: u64) -> Option<bool> {
    let step = pressed.checked_sub(1)?;
    (now <= step.saturating_add(delay)).then_some(starts)
}

/// This PC's player presses the travel key, to begin or to end it: into the record of this step.
pub(crate) fn pressed(starts: bool) {
    IS_START.store(starts, Relaxed);
    PRESSED.store(gate::tick().saturating_add(1), Relaxed);
}

/// On the own PC of the player in `slot`, as it writes a menu into their record: the ship `travels` here, and a press is done
/// `delay` steps later.
fn answers(slot: u32, travels: bool, delay: u32) -> bool {
    let autopilot = pilot_slots::pilot_words(slot).map(|(ship, _)| ship);
    let press = on_its_way(PRESSED.load(Relaxed), IS_START.load(Relaxed), gate::tick(), delay.into());
    keeps(autopilot, press, travels)
}

/// Every PC in the same step: a menu of the player in `slot` was opened or closed as the record `said`; whether their hands were
/// `held` where they were, and whether this PC's `own` copy of the ship says so.
fn done(slot: u32, said: u32, held: bool, own: bool) {
    let tick = gate::tick();
    count(&DONE);
    KEPT.fetch_add(held.into(), Relaxed);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ MENU, tick, slot.into(), said.into(), held.into(), 0);
    SUM.store(sum, Relaxed);
    if held != own {
        count(&OTHER);
        LAST.store(tick, Relaxed);
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mh_done", DONE.load(Relaxed)).u64("sown_mh_kept", KEPT.load(Relaxed));
    row.hex_u64("sown_mh_sum", SUM.load(Relaxed));
    row.u64("sown_mh_other", OTHER.load(Relaxed)).u64("sown_mh_last", LAST.load(Relaxed));
}

/// What players/input/pilot_stock/c_kept_space.h asks and tells, and presentation/ui/replay/ui_replay/travel.h.
mod to_c {
    x4::c_api_function! { [] x4sown menu_one() -> u32 = u32::from(!super::IS_OFF.load(super::Relaxed)) }
    x4::c_api_function! { [] x4sown menu_keeps(slot: u32, travels: u32, delay: u32) -> u32 =
    super::answers(slot, travels != 0, delay).into() }
    x4::c_api_function! { [] x4sown menu_pressed(on: u32) = super::pressed(on != 0) }
    x4::c_api_function! { [] x4sown menu_done(slot: u32, said: u32, held: u32, own: u32) =
    super::done(slot, said, held != 0, own != 0) }
}
