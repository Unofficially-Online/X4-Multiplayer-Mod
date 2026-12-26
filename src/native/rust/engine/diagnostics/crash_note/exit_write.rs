//! The EXIT_NOTE line at the process end (DllMain's process detach): the thread that asked, its chain, the
//! teardown flag and whose last-chance filter is set (C's crash_note_exit_text, crash_note_process_exit).
//! No EXIT_NOTE at an end means TerminateProcess or a fail-fast.
use core::ffi::c_int;

use x4::guard::{self, Handler};
use x4::{Ordering, Row, os};

use super::state::STATE;
use super::types::LABEL_BYTES;
use super::{c_api, line_write, note_aside, note_write, teardown_find};

/// The EXIT_NOTE line for this thread into `row`, the caller's own place as an exception; the row's end.
pub fn text(row: &mut Row<'_>) -> c_int {
    guard::with_exception_here(|info| {
        let ours = c_api::filter_handler();
        let now = guard::set_unhandled_filter(Some(ours));
        guard::set_unhandled_filter(now);
        let code = os::exit_code().unwrap_or(0);
        let mut label = [0u8; LABEL_BYTES];
        let length = label_write(&mut label, code, now, ours);
        line_write::text_as(core::str::from_utf8(&label[..length]).unwrap_or("EXIT_NOTE"), info, row);
        row.end()
    })
}

/// The label "EXIT_NOTE what=process_exit exit_code=<n> teardown=<0|1> filter=<who>"; its length.
fn label_write(label: &mut [u8; LABEL_BYTES], code: u32, now: Option<Handler>, ours: Handler) -> usize {
    let filter = match now {
        Some(handler) if handler == ours => "gate",
        Some(handler) if STATE.arming.previous.get() == Some(handler) => "x4",
        Some(_) => "other",
        None => "none",
    };
    let mut row = Row::begin(label);
    row.append_text("EXIT_NOTE what=process_exit exit_code=").append_uint(code);
    row.append_text(" teardown=").append_int(teardown_find::seen());
    row.append_text(" filter=").append_text(filter);
    row.len().min(LABEL_BYTES - 1)
}

/// The process ends: when armed, the rows still put aside (Rust only), then the EXIT_NOTE line into the note (C's
/// crash_note_process_exit).
pub fn process_exit() {
    if STATE.arming.armed.load(Ordering::SeqCst) == 0 {
        return;
    }
    note_aside::write_out_at_end();
    let line = STATE.buffers.line.bytes_mut();
    let length = usize::try_from(text(&mut Row::begin(line))).unwrap_or(0);
    if length != 0 {
        note_write::write(&line[..length]);
    }
}
