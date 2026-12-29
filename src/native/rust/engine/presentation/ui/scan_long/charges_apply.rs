//! One slot's charge at its replay of the tick (slot 1 canonical, slot k inside its scope): the charge
//! started on the recorded press in the mode, cancelled when the mode is left, its power stepped, and the
//! scan sent with the power decided at the release's capture time.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // C's `!(x > y)` keeps a NaN on the refusing side
use x4::data::player;
use x4::{Address, CText};

use super::c_api;
use super::charge_compute::{delay, duration, duration_global, power_at, start_global};
use super::charge_sound;
use super::finds;
use super::mode_read::{in_scan_mode, may_start};
use super::state::STATE;
use super::types::{FULL_SECONDS, NO_START, NO_START_ABOVE, PLAYER_SLOTS, Slot};

/// Slot `k`'s step at `now` (game seconds); answers 1 as C (C: scl_frame_slot).
pub fn frame_slot(k: u32, now: f64) -> i32 {
    if !c_api::armed() || !(1..=PLAYER_SLOTS).contains(&k) {
        return 1;
    }
    let i = (k - 1) as usize;
    let player_object = c_api::slot_player(k);
    let mut slot = STATE.slots.at(i);
    if player_object.is_null() {
        slot.charging = 0;
        slot.held = 0;
        STATE.slots.set_at(i, slot);
        return 1;
    }
    let held = c_api::secondary_held_now(k);
    let mode = in_scan_mode(player_object);
    let pressed = held && slot.held == 0;
    let released = !held && slot.held != 0;
    slot.held = u8::from(held);
    STATE.slots.set_at(i, slot);
    if slot.charging == 0 {
        if pressed && mode {
            charge_start(k, slot, player_object, now);
        }
        return 1;
    }
    if !mode {
        charge_cancel(k, slot, player_object);
        return 1;
    }
    charge_step(k, slot, player_object, now, released);
    1
}

/// The press in the mode: the charge starts when the player has the resource and X4's test and the draw allow
/// it.
fn charge_start(k: u32, mut slot: Slot, player_object: Address, now: f64) {
    let resource = player_object.offset(player::LRS_RESOURCE).read::<usize>();
    if resource.is_none_or(|resource| resource == 0) {
        STATE.no_resource.set(STATE.no_resource.get() + 1);
        return;
    }
    if !may_start(player_object) {
        STATE.refused.set(STATE.refused.get() + 1);
        return;
    }
    let drawn = duration(k, c_api::issued());
    if !(drawn > 0.0) {
        STATE.refused.set(STATE.refused.get() + 1);
        STATE.why.set(CText::of(c"duration"));
        return;
    }
    let start = now - delay(); // the press's capture time: the input delay before now
    slot.charging = 1;
    slot.start = start;
    slot.duration = drawn;
    STATE.slots.set_at((k - 1) as usize, slot);
    player_object.offset(player::LRS_CHARGING).store_plain::<u8>(1);
    if k == 1 {
        start_global().store_plain::<f64>(start);
        duration_global().store_plain::<f32>(drawn);
    }
    STATE.starts.set(STATE.starts.get() + 1);
    STATE.last_tick.set(c_api::issued());
    charge_sound::begin(k, player_object);
}

/// The mode left while charging: the charge is gone, nothing is sent.
fn charge_cancel(k: u32, mut slot: Slot, player_object: Address) {
    slot.charging = 0;
    STATE.slots.set_at((k - 1) as usize, slot);
    player_object.offset(player::LRS_CHARGING).store_plain::<u8>(0);
    player_object.offset(player::SCAN_PROGRESS).store_plain::<f32>(0.0);
    if k == 1 {
        start_global().store_plain::<f64>(NO_START);
    }
    STATE.cancelled.set(STATE.cancelled.get() + 1);
    charge_sound::end(k, player_object);
}

/// A running charge stepped: the power a release now decides (at its capture time), shown for slots 2..N,
/// X4's start kept so its own update reads full for slot 1; on the release the scan is sent with that power.
fn charge_step(k: u32, mut slot: Slot, player_object: Address, now: f64, released: bool) {
    let i = (k - 1) as usize;
    let delay_seconds = delay();
    let window = FULL_SECONDS + delay_seconds;
    let mut power = 0.0f32;
    if slot.start > NO_START_ABOVE {
        let (decided, lost) = power_at(now - delay_seconds - slot.start, slot.duration, window);
        power = decided;
        if lost {
            slot.start = NO_START;
            STATE.slots.set_at(i, slot);
            STATE.lost.set(STATE.lost.get() + 1);
        }
    }
    if k >= 2 {
        // slot 1's own update draws from the two globals
        player_object.offset(player::SCAN_PROGRESS).store_plain::<f32>(power);
    } else if slot.start > NO_START_ABOVE {
        // X4's update loses the charge FULL_SECONDS after its time; while the wider window lasts, the global
        // start moves along so X4 reads full as long as a release would decide full.
        let mut shown_start = slot.start;
        let t = now - slot.start;
        let duration = f64::from(slot.duration);
        if t > duration + FULL_SECONDS * 0.5 && t <= duration + window {
            shown_start = now - duration - FULL_SECONDS * 0.25;
        }
        start_global().store_plain::<f64>(shown_start);
    }
    if released {
        // the decided power (slot 1: not X4's last frame's)
        player_object.offset(player::SCAN_PROGRESS).store_plain::<f32>(power);
        STATE.last_power.set(player_object.offset(player::SCAN_PROGRESS).load_plain::<f32>());
        slot.charging = 0;
        STATE.slots.set_at(i, slot);
        STATE.sends.set(STATE.sends.get() + 1);
        STATE.last_tick.set(c_api::issued());
        finds::send_of(k, || c_api::send(player_object)); // clears the charging byte itself
    }
}
