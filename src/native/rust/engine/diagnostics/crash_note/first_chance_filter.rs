//! The vectored handler, called before any frame handler; it handles nothing (C's crash_note_first_chance).
//! After a teardown: any exception kind, CRASH_NOTE_AFTER lines. Before: access violations only, with a
//! budget per place: X4's image, outside it, the gate's module.
use x4::guard::ExceptionInfo;
use x4::{Address, Ordering, image, os};

use super::c_api::{self, VPL_IMAGE_SPAN};
use super::note_write;
use super::state::STATE;
use super::teardown_find;
use super::types::{
    ACCESS_VIOLATION, AFTER, CONTINUE_SEARCH, DEBUG_STRING, DEBUG_STRING_WIDE, FIRST, GATE, GUARD_PAGE,
    THREAD_NAME,
};

/// A debugger's notices (thread names, debug strings) and stack growth are no line after a teardown.
fn after_kind(code: u32) -> bool {
    code != THREAD_NAME && code != DEBUG_STRING && code != DEBUG_STRING_WIDE && code != GUARD_PAGE
}

/// The handler on one exception: a line when a budget allows; it always answers EXCEPTION_CONTINUE_SEARCH.
pub fn run(info: Option<&ExceptionInfo>) -> i32 {
    if STATE.walking.load(Ordering::SeqCst) == os::thread_id().cast_signed() {
        return CONTINUE_SEARCH; // a fault of our own guarded chain walk (line_write::step_guarded)
    }
    let record = info.filter(|info| info.has_record());
    if record.is_some_and(|info| {
        let address = info.address().value();
        c_api::guarded_fault(info.code())
            || x4::guard::owns_fault(address)
            || x4::guard_small::owns_fault(address)
    }) {
        return CONTINUE_SEARCH;
    }
    let base = c_api::image_base();
    let armed = || STATE.arming.armed.load(Ordering::SeqCst) != 0;
    if let Some(info) = record
        && after_kind(info.code())
        && !base.is_null()
        && armed()
        && teardown_find::seen() != 0
    {
        after_write(info);
        return CONTINUE_SEARCH;
    }
    let Some(info) = record else {
        return CONTINUE_SEARCH;
    };
    if info.code() != ACCESS_VIOLATION || !armed() || base.is_null() {
        return CONTINUE_SEARCH;
    }
    let quiet = STATE.quiet.load(Ordering::SeqCst);
    if quiet != 0 && quiet as u32 == os::thread_id() {
        return CONTINUE_SEARCH;
    }
    first_write(info, base);
    CONTINUE_SEARCH
}

/// A line after a teardown: not the quiet thread's, and at most AFTER of them (C's CRASH_FIRST_CHANCE_AFTER).
fn after_write(info: &ExceptionInfo) {
    let quiet = STATE.quiet.load(Ordering::SeqCst);
    if quiet != 0 && quiet as u32 == os::thread_id() {
        return;
    }
    let used = STATE.counts.after.fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u32;
    if used <= AFTER {
        note_write::line("CRASH_FIRST_CHANCE_AFTER", info, STATE.buffers.after_line.bytes_mut());
    }
}

/// An access violation's line, from the budget of its place: X4's image, the gate's own module, or outside.
fn first_write(info: &ExceptionInfo, base: Address) {
    let at = info.address();
    let inside = at >= base && image::rva900_of(at) < VPL_IMAGE_SPAN;
    let own = !inside && in_own_module(at);
    if own {
        let used = STATE.counts.gate.fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u32;
        if used > GATE {
            return;
        }
    } else {
        let counter = if inside { &STATE.counts.first } else { &STATE.counts.outside };
        let used = counter.fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u32;
        if used > FIRST {
            return;
        }
    }
    let label = if inside {
        "CRASH_FIRST_CHANCE"
    } else if own {
        "CRASH_FIRST_CHANCE_GATE"
    } else {
        "CRASH_FIRST_CHANCE_OUTSIDE"
    };
    note_write::line(label, info, STATE.buffers.first_line.bytes_mut());
}

/// The address lies in the module this handler's code is in (the gate's own).
fn in_own_module(at: Address) -> bool {
    let Some(mine) = os::module_of(c_api::first_chance_address()) else {
        return false;
    };
    let Some(theirs) = os::module_of(at) else {
        return false;
    };
    mine == theirs
}
