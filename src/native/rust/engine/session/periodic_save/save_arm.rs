//! The arming (gate.save_arm, the UI thread): the save's tick, the older save it drops, the save folder and the
//! switches; a refusal names its reason in the arming's `why` (C's psave_fail, psave_arm_at, psave_arm).
use x4::{CText, Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{ARMED, FAILED, FOLDER_ROOM, IDLE, NAME_BYTES, PATH_UNITS, TICK_MOST, WHY_BYTES};
use super::volume_read;

/// The arming failed: its state, its reason (as C's snprintf "%s") and the failure count (C's psave_fail).
pub fn fail(why: &[u8]) {
    let arming = &STATE.arming;
    arming.state.set(FAILED);
    Row::begin(arming.why.bytes_mut()).append_chars(why);
    STATE.failures.fetch_add(1, Ordering::SeqCst);
}

/// The arming itself: the save after step `tick` into `folder` (the profile's save folder, wide, read up to its 0
/// or MAX_PATH - 1 units), dropping save `drop` when it is older (C's psave_arm_at).
pub fn arm_at(tick: u64, drop: u64, folder: &[u16], worker_tls: usize) {
    clear();
    let arming = &STATE.arming;
    arming.tick.set(tick);
    arming.drop.set(if drop < tick { drop } else { 0 });
    arming.mw_tls.set(worker_tls);
    Row::begin(arming.name.bytes_mut()).append_text("s").append_u64(tick);
    folder_copy(folder);
    arming.state.set(ARMED);
}

/// C's memset of the arming: every field 0.
fn clear() {
    let arming = &STATE.arming;
    arming.state.set(IDLE);
    arming.raw.set(0);
    arming.level.set(0);
    arming.gzip.set(0);
    arming.tick.set(0);
    arming.drop.set(0);
    arming.save_us.set(0);
    arming.mw_tls.set(0);
    arming.folder.set([0; PATH_UNITS]);
    arming.name.set([0; NAME_BYTES]);
    arming.why.set([0; WHY_BYTES]);
}

/// C's wcsncpy of the folder into the cleared arming (MAX_PATH - 1 units at most), then its backslash when it
/// ends in neither separator and has room (wcscat).
fn folder_copy(folder: &[u16]) {
    STATE.arming.folder.with_mut(|own| {
        let n = folder.iter().take(PATH_UNITS - 1).position(|&unit| unit == 0).unwrap_or(PATH_UNITS - 1);
        own[..n].copy_from_slice(&folder[..n]);
        if n != 0 && n < PATH_UNITS - 1 && own[n - 1] != u16::from(b'\\') && own[n - 1] != u16::from(b'/') {
            own[n] = u16::from(b'\\');
            own[n + 1] = 0;
        }
    });
}

/// gate.save_arm's arming (C's psave_arm): 1 when armed (a failed memory baseline arms too, as failed), 0 when
/// refused (gate off, not the UI thread, armed, booting, tick not 2+ ahead or past 32 bits, no folder).
pub fn arm(tick: u64, folder: CText, drop: u64, raw: i32, level: i32) -> i32 {
    if c_api::gate_active() == 0
        || c_api::accept_ui() == 0
        || STATE.arming.state.get() == ARMED
        || c_api::booting() != 0
        || tick <= c_api::issued().wrapping_add(1)
        || tick > TICK_MOST
    {
        return 0;
    }
    c_api::scripts_due(tick); // the scripts' work of the save, also where the save itself fails
    let mut wide = [0u16; PATH_UNITS];
    if folder.is_null() || c_api::join_wide(folder, &mut wide, PATH_UNITS - FOLDER_ROOM) == 0 {
        return 0;
    }
    arm_at(tick, drop, &wide, c_api::join_tls_block());
    let arming = &STATE.arming;
    arming.raw.set(i32::from(raw != 0));
    arming.level.set(if (1..=9).contains(&level) { level } else { 0 });
    if raw == 2 {
        // gzip off the step where the folder's volume suits it, else the level
        arming.gzip.set(volume_read::gzip_volume(&wide));
        if arming.gzip.get() == 0 {
            arming.raw.set(0);
            STATE.gzip_level.bump();
        }
    }
    // the pins' file is read here, on the UI thread; the boundary answers from it
    let _ = c_api::join_pins_pristine();
    if c_api::join_pins_baseline() == 0 {
        fail(b"memory");
    }
    1
}
