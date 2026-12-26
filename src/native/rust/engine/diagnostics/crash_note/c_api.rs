//! What the C unit sees of the crash note (core/gate.c's arming and process end, the watches and modules that
//! write to the note, the tests), and what the module asks of C: the gate's thread and teardown, the pilot's
//! stage, the player-gone guard and the C names of the two handlers, whose addresses Windows holds.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::guard::{ExceptionInfo, Handler, Vectored};
use x4::{Address, CText, Row};

use super::state::STATE;
use super::teardown_find;
use super::types::*;
use super::{crash_filter, exit_write, first_chance_filter, line_write, lua_export, note_arm, note_aside};

/// The 9.00 image's span from its base (virtual_players' VPL_IMAGE_SPAN).
pub const VPL_IMAGE_SPAN: usize = x4::image::IMAGE_SPAN as usize;

/// Windows' EXCEPTION_POINTERS as the handlers get it (read through ExceptionInfo).
#[repr(C)]
pub struct ExceptionPointers {
    /// The EXCEPTION_RECORD.
    pub record: *mut c_void,
    /// The CONTEXT.
    pub context: *mut c_void,
}

x4::c_api! {
    module "diagnostics/crash_note" prefix x4cnote;
    state {
        crash_note_path: [[u16; 260]; 2] = STATE.path;
        crash_note_previous: Option<Handler> = STATE.arming.previous;
        crash_note_armed: Volatile<c_long> = STATE.arming.armed;
        crash_note_entered: Volatile<c_long> = STATE.arming.entered;
        crash_note_first_count: Volatile<c_long> = STATE.counts.first;
        crash_note_outside_count: Volatile<c_long> = STATE.counts.outside;
        crash_note_gate_count: Volatile<c_long> = STATE.counts.gate;
        crash_note_after_count: Volatile<c_long> = STATE.counts.after;
        crash_note_vectored: Option<Vectored> = STATE.arming.vectored;
        crash_note_quiet: Volatile<c_long> = STATE.quiet;
        crash_note_teardown: Volatile<c_long> = STATE.teardown.seen;
        crash_note_left: Volatile<c_long> = STATE.teardown.left;
    }
    functions {
        fn crash_note_text(info: *const ExceptionPointers, out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            line_write::text_as("CRASH", &ExceptionInfo::from_c(info).expect("info"), &mut row);
            row.end()
        };
        fn crash_note_exit_text(out: *mut c_char, capacity: usize) -> c_int =
            exit_write::text(&mut Row::begin_c(out, capacity));
        fn crash_note_write(text: *const c_char, length: c_int) =
            note_aside::write(refer_slice(text.cast::<u8>(), usize::try_from(length).unwrap_or(0)));
        fn crash_note_write_out() = note_aside::write_out_at_end();
        fn crash_note_teardown_seen() -> c_int = teardown_find::seen();
        fn crash_note_process_exit() = exit_write::process_exit();
        fn crash_note_arm(note: *const c_char, log: *const c_char) -> c_int =
            note_arm::arm(CText::from_c(note), CText::from_c(log));
        fn crash_note_disarm() = note_arm::disarm();
        fn crash_note_filter(info: *mut ExceptionPointers) -> c_long =
            crash_filter::run(ExceptionInfo::from_c(info).as_ref());
        fn crash_note_first_chance(info: *mut ExceptionPointers) -> c_long =
            first_chance_filter::run(ExceptionInfo::from_c(info).as_ref());
    }
    lua {
        lua_crash_note = lua_export::crash_note;
    }
    imports {
        fn gate_pin_c() -> c_int = "gate_pin_module()";
        fn guarded_fault_c(code: u32) -> c_int = "crash_note_guarded(code)";
        fn gate_active_c() -> c_int = "(int)InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0)";
        fn main_thread_c() -> u32 = "main_thread";
        fn world_going_c() -> c_int = "mt_world_going()";
        fn pilot_stage_c() -> CText = "pilot_stage";
        fn pgone_install_c() = "pgone_install()";
        fn filter_handler_c() -> Option<Handler> = "crash_note_filter";
        fn first_chance_handler_c() -> Option<Handler> = "crash_note_first_chance";
        fn first_chance_address_c() -> usize = "(uintptr_t)crash_note_first_chance";
    }
    constants {
        CRASH_NOTE_CHAIN = CHAIN;
        CRASH_NOTE_FIRST = FIRST;
        CRASH_NOTE_GATE = GATE;
        CRASH_NOTE_AFTER = AFTER;
        MAX_PATH = PATH_UNITS;
        VPL_IMAGE_SPAN = VPL_IMAGE_SPAN;
        EXCEPTION_ACCESS_VIOLATION = ACCESS_VIOLATION;
        EXCEPTION_GUARD_PAGE = GUARD_PAGE;
        EXCEPTION_CONTINUE_SEARCH = CONTINUE_SEARCH;
    }
    layouts {
        type EXCEPTION_POINTERS = ExceptionPointers { ExceptionRecord: record, ContextRecord: context };
    }
}

const _: () = assert!(PATH_UNITS == 260);

/// Keep this gate copy loaded for the life of the process-wide exception handlers.
pub fn pin_module() -> bool {
    gate_pin_c() != 0
}

/// Count a guarded read fault separately on the thread performing the copy.
pub fn guarded_fault(code: u32) -> bool {
    guarded_fault_c(code) != 0
}

/// The image the gate verified (C's `image`).
pub fn image_base() -> Address {
    Address::new(x4::image::base() as usize)
}

/// A session runs (C's InterlockedCompareExchange of stats.active).
pub fn gate_active() -> bool {
    gate_active_c() != 0
}

/// X4's main thread, the gate's (C's main_thread).
pub fn main_thread() -> u32 {
    main_thread_c()
}

/// A world teardown is under way (the mass traffic module's mt_world_going).
pub fn world_going() -> bool {
    world_going_c() != 0
}

/// The pilot's stop stage text (C's pilot_stage; NULL prints as "(null)").
pub fn pilot_stage() -> CText {
    pilot_stage_c()
}

/// The player-gone guard installed (C's pgone_install).
pub fn pgone_install() {
    pgone_install_c();
}

/// Our last-chance filter as Windows holds it: C's crash_note_filter itself, so the tests' comparisons hold.
pub fn filter_handler() -> Handler {
    filter_handler_c().expect("crash_note_filter")
}

/// Our vectored handler as Windows holds it: the C name crash_note_first_chance.
pub fn first_chance_handler() -> Handler {
    first_chance_handler_c().expect("crash_note_first_chance")
}

/// An address inside the gate's own module: the handler's code (C's crash_note_first_chance).
pub fn first_chance_address() -> Address {
    Address::new(first_chance_address_c())
}
