//! What the C unit sees of the periodic save (core/gate.c's boundary, the tests, the kept C part), and what the
//! module asks of C: the gate's counters and the UI thread's acceptance, join's folder text, pins, TLS block and
//! save level, the area jobs' window, hex32, and the kept C part (periodic_save/c_kept.h: the
//! engine's checks and save and a job's file work; types.h's mpsave folder macro).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::CText;
use x4::c::*;
use x4::data::game_class;

use super::state::STATE;
use super::types::*;
use super::{
    engine_check, flag_read, jobs_find, lua_export, quit_save, result_write, save_apply, save_arm,
    volume_read,
};
use crate::session::save_question;

x4::c_api! {
    module "session/periodic_save" prefix x4psave;
    state {
        psave: Arming = STATE.arming;
        psave_jobs: [Job; 9] = STATE.jobs;
        psave_job_seq: c_uint = STATE.job_seq;
        psave_saves: Volatile<c_long> = STATE.saves;
        psave_failures: Volatile<c_long> = STATE.failures;
        psave_raw_missing: c_uint = STATE.raw_missing;
        psave_jobs_inline: c_uint = STATE.jobs_inline;
        psave_level_missing: c_uint = STATE.level_missing;
        psave_level_saves: c_uint = STATE.level_saves;
        psave_gzip_saves: Volatile<c_long> = STATE.gzip_saves;
        psave_gzip_failed: Volatile<c_long> = STATE.gzip_failed;
        psave_gzip_level: c_uint = STATE.gzip_level;
        psave_gzip_us_last: Volatile<i64> = STATE.gzip_us_last;
        psave_gzip_volume_test: c_int = STATE.gzip_volume_test;
        psave_hold_test: *mut c_void = STATE.hold_test;
        psave_flag_test: *mut u8 = STATE.flag_test;
        psave_checks: Option<extern "C" fn(*mut c_char, usize) -> c_int> = STATE.checks;
        psave_save: Option<extern "C" fn(*const c_char, *const c_char) -> c_int> = STATE.save;
    }
    functions {
        fn psave_job_state(j: *mut Job) -> c_int = jobs_find::state(refer(j).expect("j"));
        fn psave_job_of(tick: u64) -> *mut Job = job_pointer(jobs_find::job_of(tick));
        fn psave_arm_at(tick: u64, drop: u64, folder: *const u16, worker_tls: usize) =
            save_arm::arm_at(tick, drop, refer_slice(folder, PATH_UNITS - 1), worker_tls);
        fn psave_arm(tick: u64, folder: *const c_char, drop: u64, raw: c_int, level: c_int) -> c_int =
            save_arm::arm(tick, CText::from_c(folder), drop, raw, level);
        fn psave_boundary(completed: u64) = save_apply::boundary(completed);
        fn psave_quit(held: c_int, completed: u64) -> c_int = quit_save::quit(held != 0, completed);
        fn psave_file(tick: u64, out: *mut c_char, capacity: usize) -> usize =
            result_write::file(tick, &mut x4::Row::begin_c(out, capacity));
        fn psave_result(tick: u64, out: *mut c_char, capacity: usize) -> usize =
            result_write::result(tick, &mut x4::Row::begin_c(out, capacity));
        fn psave_gzip_volume(folder: *const u16) -> c_int =
            volume_read::gzip_volume(refer_slice(folder, PATH_UNITS));
        fn psave_compress_flag() -> *mut u8 = flag_read::compress_flag().as_c();
        fn psave_checks_native(why: *mut c_char, capacity: usize) -> c_int =
            engine_check::checks(slice_mut(why.cast::<u8>(), capacity));
        fn psave_save_native(file: *const c_char, title: *const c_char) -> c_int =
            save_with_tls_c(file, title);
    }
    lua {
        lua_save_arm = lua_export::save_arm;
        lua_save_file = lua_export::save_file;
        lua_save_result = lua_export::save_result;
    }
    imports {
        fn gate_active() -> c_int = "stats.active";
        fn accept_ui() -> c_int = "accept_ui()";
        fn booting() -> c_int = "(boot_mode && boot_phase < 3)";
        fn issued() -> u64 = "stats.issued";
        fn join_wide_c(folder: CText, wide: *mut u16, capacity: usize) -> c_int = "join_wide(folder, wide, capacity)";
        fn join_tls_block() -> usize = "(uintptr_t)join_tls_block()";
        fn join_pins_pristine() -> c_int = "join_pins_pristine()";
        fn join_pins_baseline() -> c_int = "join_pins_baseline()";
        fn join_pins_check_c(why: *mut c_char, capacity: usize) -> c_int = "join_pins_check(why, capacity)";
        fn save_with_tls_c(file: *const c_char, title: *const c_char) -> c_int =
            "join_save_with_tls(file, title, psave.mw_tls)";
        fn scripts_due(tick: u64) = "join_scripts_due(tick)";
        fn scripts_boundary(completed: u64) = "join_scripts_boundary(completed)";
        fn mpsave_folder_c(dir: *mut u16) -> c_int = "PSAVE_MPSAVE_FOLDER(dir, psave.folder)";
        fn level_begin_c(level: c_int) -> Opaque = "save_level_begin(level, &psave_level_saves, &psave_level_missing)";
        fn level_end_c(site: Opaque) = "save_level_end(site)";
        fn job_run_c(index: usize) = "psave_job_run(&psave_jobs[index])";
        fn hex32_c(raw: *const u8, out: *mut c_char) = "hex32(raw, out)";
        fn area_save_at(tick: u64, now: u64) = "areaj_save_at(tick, now)";
        fn area_answer(tick: u64, timeout_ms: c_uint) -> c_int = "areaj_answer(tick, timeout_ms)";
        fn note_c(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
    }
    constants {
        PSAVE_IDLE = IDLE;
        PSAVE_ARMED = ARMED;
        PSAVE_DONE = DONE;
        PSAVE_FAILED = FAILED;
        PSAVE_SAVED = SAVED;
        PSAVE_HASHING = HASHING;
        PSAVE_QUIT_NONE = QUIT_NONE;
        PSAVE_QUIT_WRITTEN = QUIT_WRITTEN;
        PSAVE_QUIT_CANCELLED = QUIT_CANCELLED;
        PSAVE_QUIT_UNFINISHED = QUIT_UNFINISHED;
        PSAVE_JOBS = JOBS;
        MAX_PATH = PATH_UNITS;
        PSAVE_GZIP_FREE = GZIP_FREE;
        THREAD_PRIORITY_BELOW_NORMAL = BELOW_NORMAL;
    }
    layouts {
        type psave_state = Arming { state: state, raw: raw, level: level, gzip: gzip, tick: tick, drop: drop,
            save_us: save_us, mw_tls: mw_tls, folder: folder, name: name, why: why };
        type psave_job = Job { state: state, first_gz: first_gz, written_raw: written_raw, gzip: gzip, seq: seq,
            tick: tick, drop: drop, bytes: bytes, save_us: save_us, gzip_us: gzip_us, folder: folder, name: name,
            why: why, sha: sha, thread: thread };
    }
    c_includes {
        "session/periodic_save/c_kept.h";
    }
}

const _: () = assert!(JOBS + 1 == 9);

/// psave_job_of's answer: the job's address in the state, NULL for none.
fn job_pointer(found: Option<usize>) -> *mut Job {
    match found {
        Some(index) => core::ptr::from_ref(&STATE.jobs[index]).cast_mut(),
        None => core::ptr::null_mut(),
    }
}

/// join_wide over our buffer: `utf8` to UTF-16 in at most `capacity` units with its 0 (1 converted).
pub fn join_wide(utf8: CText, wide: &mut [u16], capacity: usize) -> c_int {
    join_wide_c(utf8, wide.as_mut_ptr(), capacity)
}

/// The engine's checks: psave_checks, the native one until a test puts its own (set at first use); 1 go on.
pub fn checks(why: &mut [u8]) -> c_int {
    let checks = STATE.checks.get().or_else(|| {
        STATE.checks.set(Some(c_functions::psave_checks_native));
        STATE.checks.get()
    });
    checks.expect("psave_checks")(why.as_mut_ptr().cast::<c_char>(), why.len())
}

/// X4's save of `file` with `title`: psave_save, the native one until a test puts its own; 1 saved.
pub fn save(file: &[u8], title: &[u8]) -> c_int {
    let save = STATE.save.get().or_else(|| {
        STATE.save.set(Some(c_functions::psave_save_native));
        STATE.save.get()
    });
    save.expect("psave_save")(file.as_ptr().cast::<c_char>(), title.as_ptr().cast::<c_char>())
}

/// X4's compresssaves byte (or the tests' own); None when the save's read of it is not where it should be.
pub fn compress_flag() -> Option<Word<u8>> {
    Word::at(flag_read::compress_flag())
}

/// The save folder's mpsave folder made or there (types.h's PSAVE_MPSAVE_FOLDER over a MAX_PATH buffer): 1.
pub fn mpsave_folder() -> c_int {
    let mut dir = [0u16; PATH_UNITS];
    mpsave_folder_c(dir.as_mut_ptr())
}

/// join's save_level_begin with our counts: the written level site to hand back, or a null site.
pub fn level_begin(level: c_int) -> Opaque {
    level_begin_c(level)
}

/// join's save_level_end: X4's own level back at `site` (nothing for a null site).
pub fn level_end(site: Opaque) {
    level_end_c(site);
}

/// The kept C job run of job `index` (its hash, the older save's drop, its state).
pub fn job_run(index: usize) {
    job_run_c(index);
}

/// One whole row into the crash note (crash_note_write; the quit's save row).
pub fn crash_note(line: &[u8]) {
    note_c(line.as_ptr().cast::<c_char>(), c_int::try_from(line.len()).unwrap_or(c_int::MAX));
}

/// hex32: the hash in hex into our 65 bytes.
pub fn hex32(raw: &[u8; SHA_BYTES], out: &mut [u8; HEX_BYTES]) {
    hex32_c(raw.as_ptr(), out.as_mut_ptr().cast::<c_char>());
}

/// join's pins checked before the engine's save, the reason in `why` (join_pins_check); 1 when they hold.
pub fn join_pins_check(why: &mut [u8]) -> c_int {
    join_pins_check_c(why.as_mut_ptr().cast::<c_char>(), why.len())
}

/// X4's IsSavingPossible(game, online 0) as C calls it (GameClass's own answer: 1 yes, else a reason code), without the
/// message on this PC's monitor: every PC answers alike (session/save_question).
pub fn is_saving_possible() -> u32 {
    let possible = game_class::proposed::function::IS_SAVING_POSSIBLE.as_c_fn::<PossibleCall>();
    let game = x4::image::address(game_class::global::INSTANCE.rva);
    let shown = save_question::hold();
    let answer = possible(game.as_c().cast::<c_void>(), 0) as u32;
    save_question::back(shown);
    answer
}

/// IsSavingPossible's prototype (session/join's join_possible_fn).
type PossibleCall = extern "C" fn(*mut c_void, c_char) -> c_int;
