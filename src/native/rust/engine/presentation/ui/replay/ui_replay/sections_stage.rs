//! Staging a slot's section from the wire, on every client: one apply tick, still ahead of every pass (C's
//! uirep_stage, ui_replay/section.h).
use x4::{CText, Ordering};

use super::c_api::{self, Why};
use super::sections_verify;
use super::state::STATE;
use super::types::{PILOT_SLOTS, RING, SECTION_MAX, Staged};

/// Stage `bytes`, slot `slot`'s section received at tick `now`: true when staged (or the same bytes were already),
/// else `why`.
pub fn stage(slot: u32, bytes: &[u8], now: u64, why: Why) -> bool {
    let refuse = |reason: &'static core::ffi::CStr| {
        why.set(CText::of(reason));
        false
    };
    if slot < 1 || slot as usize > PILOT_SLOTS || (c_api::slot_mask() >> (slot - 1)) & 1 == 0 {
        return refuse(c"ui_slot");
    }
    let Some(capture16) = sections_verify::section_ok(slot, bytes, why) else {
        return false;
    };
    let back = u64::from(now.wrapping_sub(u64::from(capture16)) as u16);
    if back > now {
        return refuse(c"ui_tick");
    }
    let capture = now - back;
    let apply = capture + u64::from(c_api::pilot_delay());
    let row = slot as usize - 1;
    let same = |entry: &Staged| entry.length as usize == bytes.len() && entry.bytes[..bytes.len()] == *bytes;
    if c_api::pilot_early() && capture != 0 && apply == now {
        // players/input/pilot_early staged it at the step's start: the same bytes, or refused
        let done = STATE.ring.at2(row, (apply % RING as u64) as usize);
        if (done.tick == apply && same(&done)) || c_api::split_dropped(now) {
            return true; // a held stop dropped the step's pass: its section goes with it
        }
        return refuse(c"ui_early");
    }
    if capture == 0 || capture < c_api::capture_start() || apply <= now || apply >= now + RING as u64 {
        return refuse(c"ui_late");
    }
    if !c_api::slot_present(slot, capture) {
        // a stand-in row carries none (hot join)
        return refuse(c"ui_absent");
    }
    let at = (apply % RING as u64) as usize;
    let entry = STATE.ring.at2(row, at);
    if entry.present != 0 && entry.tick == apply {
        if same(&entry) {
            return true;
        }
        return refuse(c"ui_conflict");
    }
    if entry.present != 0 && entry.tick > now {
        return refuse(c"ui_ring");
    }
    let mut staged = Staged::EMPTY;
    staged.tick = apply;
    staged.length = bytes.len() as u32;
    staged.bytes[..bytes.len()].copy_from_slice(bytes);
    staged.present = 1;
    STATE.ring.set_at2(row, at, staged);
    STATE.staged_count.fetch_add(1, Ordering::SeqCst);
    debug_assert!(bytes.len() <= SECTION_MAX);
    true
}
