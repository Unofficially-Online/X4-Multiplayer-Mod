//! What the C unit sees of input feedback while C code still reads it (tools/dev/rust_shell.py): the state under
//! its C names (kept C's install writes the page, the jump and the counters; the tests set the seams), the call
//! the kept worker entry makes, the pins, the restore, the rows and the status (speech_local reads them), and the
//! neighbours: pilot_stock and ui_replay (whose input), speech_local (the speaker, catch-up), actor_all (the word).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, Word, flag};
use crate::win_ffi::c_long;
use x4::data::input_feedback_manager;
use x4::{Address, CText, Row, image};

use super::state::STATE;
use super::types::{ENTRY_CALL_COUNT, FeedbackRow, HEAD_SIZE, ROWS, TEST_COUNT, TRAMPOLINE};
use super::worker_apply::{Arguments, dispatch};
use super::{hook_restore, owner_find, pins_verify, rows_write, status_write};

/// X4's feedback worker (manager, line, text option, voice option, data, value) (C: ifb_worker_fn).
pub type WorkerFn = extern "C" fn(*mut c_void, c_int, c_int, c_int, *mut c_void, f32);
/// A test's slot of the call (C: ifb_owner_test).
pub type OwnerTest = extern "C" fn() -> c_uint;
/// A test's simulation word (C: ifb_word_test).
pub type WordTest = extern "C" fn() -> *mut u64;

/// The trampoline on this module's page as X4's worker (C calls `ifb_page + IFB_TRAMPOLINE` unchecked).
pub fn trampoline() -> WorkerFn {
    STATE.page.get().offset(TRAMPOLINE).as_c_fn::<WorkerFn>().expect("ifb_page trampoline")
}

/// X4's worker (or the test's) with these arguments.
pub fn call_worker(worker: WorkerFn, call: Arguments) {
    worker(call.manager.as_c().cast(), call.line, call.text, call.voice, call.data.as_c().cast(), call.value);
}

/// The 9.00 RVA of an address inside the image; 0 outside it or without an image (C: ifb_row's site test).
pub fn image_rva(at: usize) -> u32 {
    let base = image::base() as usize;
    if base != 0 && at >= base && at < image::address(image::IMAGE_SPAN).value() {
        image::rva900(at - base) as u32
    } else {
        0
    }
}

/// The thread's simulation word: the test's seam, else actor_all's TLS word; None without one.
pub fn thread_word() -> Option<Word<u64>> {
    match STATE.word_test.get() {
        Some(test) => Word::from_c(test()),
        None => Word::from_c(actor_all_tls_rng_c()),
    }
}

/// The slot whose replay scope is open (pilot_stock's pstk_scope_slot; 0 none).
pub fn scope_slot() -> u32 {
    scope_slot_c()
}

/// A presentation is open (view_points' pres_open, an interlocked read).
pub fn presentation_open() -> bool {
    presentation_open_c() != 0
}

/// The UI replay replays player 1's UI (ui_replay's uirep_replaying, an interlocked read).
pub fn ui_replaying() -> bool {
    ui_replaying_c() != 0
}

/// The stock replay phase runs (pilot_stock's pstk_replay_phase, an interlocked read).
pub fn stock_replaying() -> bool {
    stock_replaying_c() != 0
}

/// This client's own slot (C: stats.slot; 0 before one).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// This client catches up after a join (speech_local's spl_catching_up, a pointer tests replace).
pub fn catching_up() -> bool {
    catching_up_c() != 0
}

/// The speaker speech_local gives a voice line (spl_input_owner).
pub fn input_owner() -> u32 {
    input_owner_c()
}

/// Set the speaker speech_local gives a voice line.
pub fn set_input_owner(owner: u32) {
    set_input_owner_c(owner);
}

/// X4's entry bytes back by the CAS.
pub fn entry_restore() -> bool {
    entry_restore_c() != 0
}

/// The entry still holds our jump (a plain read, as C's memcmp).
pub fn entry_holds_jump() -> bool {
    entry_holds_jump_c() != 0
}

/// The bytes read equal the worker's pinned head (ifb_head).
pub fn head_matches(bytes: &[u8; HEAD_SIZE]) -> bool {
    head_matches_c(bytes.as_ptr()) != 0
}

/// The bytes read equal test `test`'s pinned bytes (ifb_tests).
pub fn test_matches(test: u32, bytes: &[u8]) -> bool {
    test_matches_c(test, bytes.as_ptr()) != 0
}

/// Test `test`'s 9.00 RVA.
pub fn test_rva(test: u32) -> u32 {
    test_rva_c(test)
}

/// Test `test`'s length in bytes.
pub fn test_length(test: u32) -> u32 {
    test_length_c(test)
}

/// Entry `entry`'s call of the worker (9.00 RVA).
pub fn entry_call(entry: u32) -> u32 {
    entry_call_c(entry)
}

/// The rows into C's buffer.
fn rows_text(out: *mut c_char, capacity: usize) -> c_int {
    rows_write::rows_text(x4::ffi::slice_mut(out.cast::<u8>(), capacity))
}

/// The feedback= part continuing C's row.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

x4::c_api! {
    module "presentation/ui/input_feedback" prefix x4ifb;
    state {
        ifb_page: Address = STATE.page;
        ifb_patched: [u8; 5] = STATE.patched;
        ifb_installed: c_int = STATE.installed;
        ifb_why: CText = STATE.why;
        ifb_original_test: Option<extern "C" fn(*mut c_void, c_int, c_int, c_int, *mut c_void, f32)> =
            STATE.original_test;
        ifb_owner_test: Option<extern "C" fn() -> c_uint> = STATE.owner_test;
        ifb_word_test: Option<extern "C" fn() -> *mut u64> = STATE.word_test;
        ifb_own: Volatile<i64> = STATE.own;
        ifb_held: Volatile<i64> = STATE.held;
        ifb_passed: Volatile<i64> = STATE.passed;
        ifb_voiced: Volatile<i64> = STATE.voiced;
        ifb_drew: Volatile<i64> = STATE.drew;
        ifb_rows: [FeedbackRow; 64] = STATE.rows;
        ifb_rows_written: Volatile<i64> = STATE.rows_written;
        ifb_rows_read: i64 = STATE.rows_read;
    }
    functions {
        fn ifb_pins_at(base: *const u8) -> c_int = flag(pins_verify::pins_at(Address::new(base as usize)));
        fn ifb_owner() -> c_uint = owner_find::owner();
        fn ifb_rows_text(out: *mut c_char, capacity: usize) -> c_int = rows_text(out, capacity);
        fn ifb_dispatch(site: usize, caller: usize, manager: *mut c_void, line: c_int, text: c_int, voice: c_int, data: *mut c_void, value: f32) =
            dispatch(site, caller, Arguments {
                manager: Address::new(manager as usize),
                line,
                text,
                voice,
                data: Address::new(data as usize),
                value,
            });
        fn ifb_restore() = hook_restore::restore();
        fn ifb_intact() -> c_int = flag(hook_restore::intact());
        fn ifb_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    imports {
        fn actor_all_tls_rng_c() -> *mut u64 = "actor_all_tls_rng()";
        fn scope_slot_c() -> c_uint = "pstk_scope_slot";
        fn presentation_open_c() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn ui_replaying_c() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn stock_replaying_c() -> c_long = "InterlockedCompareExchange(&pstk_replay_phase, 0, 0)";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn catching_up_c() -> c_int = "spl_catching_up()";
        fn input_owner_c() -> c_uint = "spl_input_owner";
        fn set_input_owner_c(owner: c_uint) = "(void)(spl_input_owner = owner)";
        fn entry_restore_c() -> c_int = "view_cas_bytes(IFB_WORKER, ifb_patched, ifb_head, 5)";
        fn entry_holds_jump_c() -> c_int = "!memcmp(X4P(IFB_WORKER), ifb_patched, 5)";
        fn head_matches_c(bytes: *const u8) -> c_int = "!memcmp(bytes, ifb_head, IFB_HEAD_SIZE)";
        fn test_matches_c(test: c_uint, bytes: *const u8) -> c_int =
            "!memcmp(bytes, ifb_tests[test].bytes, ifb_tests[test].n)";
        fn test_rva_c(test: c_uint) -> c_uint = "ifb_tests[test].rva";
        fn test_length_c(test: c_uint) -> c_uint = "ifb_tests[test].n";
        fn entry_call_c(entry: c_uint) -> c_uint = "ifb_entry_calls[entry]";
    }
    constants {
        IFB_HEAD_SIZE = HEAD_SIZE;
        IFB_ROWS = ROWS;
        IFB_TRAMPOLINE = TRAMPOLINE;
        IFB_TEST_COUNT = TEST_COUNT;
        IFB_ENTRY_CALL_COUNT = ENTRY_CALL_COUNT;
        IFB_WORKER = input_feedback_manager::proposed::function::WORKER.rva;
        IFB_STATE = input_feedback_manager::proposed::STATE;
    }
    layouts {
        type ifb_row_t = FeedbackRow {
            tick: tick,
            site: site,
            caller: caller,
            line: line,
            owner: owner,
            kind: kind,
            text: text,
            voice: voice,
            state: state,
            drew: drew,
        };
    }
    c_includes {
        "presentation/ui/input_feedback/c_kept.h";
    }
}
