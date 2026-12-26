//! The last-chance filter: one CRASH line, then X4's own filter (C's crash_note_filter).
use x4::Ordering;
use x4::guard::ExceptionInfo;

use super::state::STATE;
use super::types::CONTINUE_SEARCH;
use super::{note_aside, note_write};

/// One CRASH line when armed (once) and behind it the rows still put aside (Rust only; Windows ends the process without
/// its end being called), then X4's own filter with the same exception: its answer, or search on.
pub fn run(info: Option<&ExceptionInfo>) -> i32 {
    let arming = &STATE.arming;
    if arming.armed.load(Ordering::SeqCst) != 0 && arming.entered.swap(1, Ordering::SeqCst) == 0 {
        let line = STATE.buffers.line.bytes_mut();
        note_write::line("CRASH", info.expect("info"), line);
        note_aside::write_out();
    }
    match arming.previous.get() {
        Some(previous) => previous.call(info),
        None => CONTINUE_SEARCH,
    }
}
