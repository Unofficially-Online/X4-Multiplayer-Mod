//! The save after step T, at the frame boundary after every step (core/gate.c, main thread): the engine's checks,
//! the mpsave folder, X4's save with the raw byte and the deflate level switched for that one call, then the job
//! (C's psave_boundary).
use x4::{Row, os};

use super::state::STATE;
use super::types::{ARMED, CALL_TEXT_BYTES, WHY_BYTES};
use super::{c_api, jobs_apply, save_arm};

/// The boundary after step `completed`: the armed save when `completed` is its tick; a passed tick fails it.
pub fn boundary(completed: u64) {
    c_api::scripts_boundary(completed); // first, also on a client that cannot save (C: session/join/join/cues.h)
    let arming = &STATE.arming;
    if arming.state.get() != ARMED {
        return;
    }
    if completed != arming.tick.get() {
        if completed > arming.tick.get() {
            save_arm::fail(b"tick_passed");
        }
        return;
    }
    let frequency = os::performance_frequency();
    let t0 = os::performance_counter();
    let mut why = [0u8; WHY_BYTES];
    if c_api::checks(&mut why) == 0 {
        save_arm::fail(&why);
        return;
    }
    if c_api::mpsave_folder() == 0 {
        save_arm::fail(b"mpsave_folder");
        return;
    }
    let mut file = [0u8; CALL_TEXT_BYTES];
    let mut title = [0u8; CALL_TEXT_BYTES];
    Row::begin(&mut file).append_text("mpsave\\").append_chars(&arming.name.get());
    Row::begin(&mut title).append_text("MP save ").append_u64(completed);
    // Raw: X4's compression off for this one call; nothing else saves meanwhile.
    let raw = arming.raw.get() != 0;
    let flag = if raw { c_api::compress_flag() } else { None };
    if raw && flag.is_none() {
        STATE.raw_missing.bump();
    }
    let was = flag.map_or(0, |byte| byte.get());
    if let Some(byte) = flag {
        byte.set(0);
    }
    // Level: X4's deflate level for this one call; raw needs none.
    let site = c_api::level_begin(if flag.is_some() { 0 } else { arming.level.get() });
    let saved = c_api::save(&file, &title);
    c_api::level_end(site);
    if let Some(byte) = flag {
        byte.set(was);
    }
    let t1 = os::performance_counter();
    arming.save_us.set((t1.wrapping_sub(t0).wrapping_mul(1_000_000) / frequency).cast_unsigned());
    if saved == 0 {
        save_arm::fail(b"engine_save");
        return;
    }
    jobs_apply::start(flag.is_some(), was);
}
