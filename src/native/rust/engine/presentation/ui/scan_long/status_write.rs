//! The status row (SCAN_LONG, SCAN_LONG_ARMED) and the look row of this client's own charge (the UI replay's
//! scripted op 'lrs_look').
use core::sync::atomic::Ordering;

use x4::Row;
use x4::data::player;

use super::c_api;
use super::charge_compute::{delay, power_at};
use super::charge_sound;
use super::finds;
use super::mode_read::mode_on;
use super::state::STATE;
use super::types::{FULL_SECONDS, NO_START_ABOVE, PLAYER_SLOTS, SLOT_TEXT_BYTES, SLOTS_TEXT_BYTES};

/// What client k's player sees of its own charge at `now`: charging, the power shown, the power a release
/// captured now would decide (C: scl_look; the row's length as snprintf counts it).
pub fn look(row: &mut Row<'_>, k: u32, now: f64) {
    if !c_api::armed() || !(1..=PLAYER_SLOTS).contains(&k) {
        row.word("lrs");
        row.int("armed", c_api::armed_value());
        return;
    }
    let slot = STATE.slots.at((k - 1) as usize);
    let mut decided = 0.0f32;
    let running = slot.charging != 0 && slot.start > NO_START_ABOVE;
    if running {
        decided = power_at(now - slot.start, slot.duration, FULL_SECONDS + delay()).0;
    }
    let shown = if k == 1 {
        let p1 = c_api::slot_player(1);
        if p1.is_null() { 0.0 } else { p1.offset(player::SCAN_PROGRESS).load_plain::<f32>() }
    } else {
        decided
    };
    row.word("lrs");
    row.int("charging", i32::from(slot.charging));
    row.fixed("shown", f64::from(shown), 4);
    row.fixed("decided", f64::from(decided), 4);
    row.fixed("t", if running { now - slot.start } else { -1.0 }, 3);
    row.fixed("duration", f64::from(slot.duration), 3);
    row.fixed("window", FULL_SECONDS + delay(), 3);
    let player_object = c_api::slot_player(k);
    row.int("voice", i32::from(!player_object.is_null() && charge_sound::voice(player_object) != 0));
}

/// Each slot's "k:<mode><held><charging>", comma-separated, into `text` (C's slots text of scl_status).
fn slots_text(text: &mut [u8; SLOTS_TEXT_BYTES]) {
    let count = PLAYER_SLOTS.min(c_api::slot_count());
    if count == 0 {
        text[0] = b'-';
        return;
    }
    let mut part = Row::begin(text);
    for i in 0..count {
        if part.len() + SLOT_TEXT_BYTES > SLOTS_TEXT_BYTES {
            break;
        }
        let slot = STATE.slots.at(i as usize);
        part.append_text(if i == 0 { "" } else { "," });
        part.append_uint(i + 1);
        part.append_text(":");
        part.append_int(i32::from(mode_on(i + 1)));
        part.append_int(i32::from(slot.held));
        part.append_int(i32::from(slot.charging));
    }
}

/// The status row (C: scl_status).
pub fn status(row: &mut Row<'_>) {
    let mut text = [0u8; SLOTS_TEXT_BYTES];
    slots_text(&mut text);
    let ring = &STATE.ring;
    row.int("armed", c_api::armed_value());
    row.chars("slots", &text);
    row.u64("starts", STATE.starts.get());
    row.u64("sends", STATE.sends.get());
    row.u64("lost", STATE.lost.get());
    row.u64("cancelled", STATE.cancelled.get());
    row.u64("refused", STATE.refused.get());
    row.u64("no_resource", STATE.no_resource.get());
    row.key("last");
    row.append_u64(STATE.last_tick.get());
    row.append_text("/");
    row.append_fixed(f64::from(STATE.last_power.get()), 4);
    row.ctext("why", STATE.why.get());
    row.fixed("delay", delay(), 3);
    row.i64("presented", STATE.saved.presented.load(Ordering::SeqCst));
    row.key("ring");
    row.append_i64(ring.frames.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(ring.moved.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(ring.still.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(ring.back.load(Ordering::SeqCst));
    row.append_text("|");
    row.append_i64(ring.step_moved.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(ring.step_still.load(Ordering::SeqCst));
    finds::fields(row);
    row.key("sound"); // started / with a voice / stopped / no sound known; '-': X4's code is not the one read
    if c_api::sound_set() {
        row.append_u64(STATE.sound_starts.get());
        for count in [&STATE.sound_voices, &STATE.sound_stops, &STATE.sound_none] {
            row.append_text("/");
            row.append_u64(count.get());
        }
    } else {
        row.append_text("-");
    }
}
