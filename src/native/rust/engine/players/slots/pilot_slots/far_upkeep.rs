//! The upkeep of a ship flown by hand that X4 does not move on this PC. X4 calls a controller's upkeep (its vtable
//! entry 33) from the object pass, once a step; it turns the pilot's throttle setting into the engines' throttle, and
//! the hand step (update.rs) flies with that. With dynamic sector loading (`X4MP_SPLIT_ATTENTION=2`) this PC's object
//! pass has no ship of a player who is elsewhere: the hand step ran without the upkeep, the throttle stood still, and
//! so did the ship (or it flew on for ever) while its pilot flew. So the hand step runs the upkeep first when X4 did
//! not in this step, where the pilot's own PC has it too: after the inputs, before the hand step.
//!
//! Only while the pilot flies by hand: on autopilot X4's path pass flies the ship, on every PC. What the upkeep takes
//! from the thread's random word is given back: on the pilot's PC it draws under the ship's own key.
//! `X4MP_FAR_UPKEEP=0` leaves it out (for tests).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, os, perf_hooks, tls};

use super::c_api;
use super::types::PLAYER_SLOTS;
use crate::determinism::navigation::nav_player;
use crate::perf::switches;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// The switch.
const SWITCH: &CStr = c"X4MP_FAR_UPKEEP";
/// The boot phase of a session's own frames.
const ADMITTED: i32 = 3;
/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// One entry a slot, by its number (0 is nobody's).
const SLOTS: usize = PLAYER_SLOTS as usize + 1;

/// The switch as it was at the first look: 0 off, 1 on.
static SETTING: AtomicU32 = AtomicU32::new(UNREAD);
/// The step in which each slot's upkeep ran last (X4's own calls for slot 1: nav_player tells).
static LAST: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
/// Upkeeps run here, by slot.
static RUNS: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
/// Of these, the ones that drew from the thread's random word.
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// The time in them, ns.
static TIME: AtomicU64 = AtomicU64::new(0);

/// The setting in the switch's value: only `0` is off.
fn parse(length: u32, first: u8) -> u32 {
    u32::from(length != 1 || first != b'0')
}

/// Dynamic sector loading is on, and the switch is not off.
fn is_on() -> bool {
    if perf_hooks::satt_mode() != SECTOR_LOADING {
        return false;
    }
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value != 0
}

/// Slot `k`'s upkeep runs in this step.
pub(super) fn ran(k: u32) {
    if let Some(last) = LAST.get(k as usize) {
        last.store(c_api::issued(), Relaxed);
    }
}

/// Slot `k`'s upkeep ran in step `step`, by X4 or here; for slot 1 also when nobody can tell.
fn has_run(k: u32, step: u64) -> bool {
    LAST.get(k as usize).is_none_or(|last| last.load(Relaxed) == step)
        || k == 1 && nav_player::last_upkeep().is_none_or(|last| last == step)
}

/// Right before slot `k`'s hand step at the game time `now`, in its scope (slot 1: outside every scope): the upkeep of
/// its `controller`, when X4 did not run it in this step and the pilot flies by hand.
pub(super) fn run_missing(k: u32, controller: Address, now: f64) {
    if controller.is_null()
        || !is_on()
        || !gate::active()
        || gate::boot_phase() != ADMITTED
        || has_run(k, c_api::issued())
        || !nav_player::is_by_hand(controller)
    {
        return;
    }
    let word = tls::random_word();
    let start = os::now_ns();
    c_api::fn_upkeep_call(controller.as_c().cast(), now);
    TIME.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    if let Some(word) = word.filter(|&word| tls::random_word() != Some(word)) {
        tls::set_random_word(word);
        DRAWN.fetch_add(1, Relaxed);
    }
    if let Some(runs) = RUNS.get(k as usize) {
        runs.fetch_add(1, Relaxed);
    }
    if k > 1 {
        c_api::record_upkeep_add(c_api::slot_record(k).cast_const());
    }
    ran(k);
}

/// The status row's field: upkeeps run here for slot 1, for all the others, those that drew, the time in them (us).
pub(super) fn field(row: &mut Row<'_>) {
    let [own, others @ ..] = &RUNS[1..] else { return };
    let others: u64 = others.iter().map(|runs| runs.load(Relaxed)).sum();
    row.append_text(" far_upkeep=").append_u64(own.load(Relaxed)).append_text("/").append_u64(others);
    row.append_text("/").append_u64(DRAWN.load(Relaxed));
    row.append_text("/").append_u64(TIME.load(Relaxed) / 1_000);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset and anything but 0 is on.
    #[test]
    fn only_a_nought_is_off() {
        assert_eq!([parse(0, 0), parse(1, b'1'), parse(1, b'0'), parse(2, b'0')], [1, 1, 0, 1]);
    }
}
