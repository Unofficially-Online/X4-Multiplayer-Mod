//! The arming (gate.crash_note, the UI thread): the note's and the log's paths, our last-chance filter and
//! vectored handler; a re-arm after a UI reload puts the gate's filter back (C's crash_note_arm).
use core::ffi::c_int;

use x4::guard::{self, Handler};
use x4::{CText, Ordering, Row, os};

use super::state::STATE;
use super::types::{PATH_UNITS, REPLACED_BYTES};
use super::{c_api, note_write, teardown_find};

/// Arm with the UTF-8 paths of the note and the optional log: 1, or 0 for a bad note path.
pub fn arm(note: CText, log: CText) -> c_int {
    let Some(note) = note.bytes().filter(|text| !text.is_empty()) else {
        return 0;
    };
    let mut wide = [0u16; PATH_UNITS];
    let Some(units) = os::utf8_to_utf16(note, &mut wide) else {
        return 0;
    };
    path_set(0, &wide[..units]);
    STATE.path.set_at2(1, 0, 0);
    if let Some(log) = log.bytes().filter(|text| !text.is_empty()) {
        match os::utf8_to_utf16(log, &mut wide) {
            Some(units) => path_set(1, &wide[..units]),
            None => STATE.path.set_at2(1, 0, 0),
        }
    }
    if !c_api::pin_module() {
        return 0;
    }
    let ours = c_api::filter_handler();
    let arming = &STATE.arming;
    if arming.armed.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        let previous = guard::set_unhandled_filter(Some(ours));
        if previous != Some(ours) {
            arming.previous.set(previous); // a UI reload arms again: keep X4's
        }
        if arming.vectored.get().is_none() {
            arming.vectored.set(guard::add_vectored(true, c_api::first_chance_handler()));
        }
    } else {
        // a UI reload: the gate's filter back if another took its place, that one kept as the previous
        let previous = guard::set_unhandled_filter(Some(ours));
        if previous != Some(ours) {
            replaced_write(previous);
            if previous.is_some() {
                arming.previous.set(previous);
            }
        }
    }
    1
}

/// Disarm this gate copy during an in-place AGAIN unhook: clear `armed`, remove our vectored handler,
/// and restore the previous top-level filter if ours is still active.
pub fn disarm() {
    let arming = &STATE.arming;
    let was_armed = arming.armed.swap(0, Ordering::SeqCst) != 0;
    if let Some(vectored) = arming.vectored.get() {
        arming.vectored.set(None);
        let _ = guard::remove_vectored(vectored);
    }
    if was_armed {
        let ours = c_api::filter_handler();
        let now = guard::set_unhandled_filter(arming.previous.get());
        if now != Some(ours) {
            guard::set_unhandled_filter(now);
        }
    }
}

/// Path `index` (0 the note, 1 the log) set to `units` (UTF-16 with its 0).
fn path_set(index: usize, units: &[u16]) {
    for (unit, &value) in units.iter().enumerate() {
        STATE.path.set_at2(index, unit, value);
    }
}

/// The CRASH_FILTER line: another filter had taken the gate's place; who it was, a teardown seen or not.
fn replaced_write(previous: Option<Handler>) {
    let mut line = [0u8; REPLACED_BYTES];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE CRASH_FILTER tick=").append_u64(x4::gate::tick());
    row.append_text(" replaced_by=");
    row.append_text(if previous == STATE.arming.previous.get() {
        "x4"
    } else if previous.is_some() {
        "other"
    } else {
        "none"
    });
    row.append_text(" teardown=").append_int(teardown_find::seen()).append_text("\r\n");
    let length = row.len();
    if length > 0 && length < REPLACED_BYTES {
        note_write::write(&line[..length]);
    }
}
