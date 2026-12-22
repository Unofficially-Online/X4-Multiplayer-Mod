//! The freeze table belongs to portable_math. The gate and tests share all FP state with the worker visit.
use core::ffi::c_void;

use x4::c::{c_char, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;
use x4::data::thread;
use x4::thread::Handle;
use x4::{Address, CText, Row, float};

use super::{control_set, environment_arm, environment_restore, hook_install, lua_export, status_write};

/// A handle from the shared freeze table, valid only until thaw.
pub fn frozen_thread(index: u32) -> Option<Handle> {
    Handle::from_raw(frozen_thread_c(index))
}

x4::c_api! {
    module "determinism/float/fp_env" prefix x4fpenv;
    functions {
        fn fpenv_getcsr() -> c_uint = float::mxcsr();
        fn fpenv_setcsr(c: c_uint) = float::set_mxcsr(c);
        fn fpenv_fixed(csr: c_uint) -> c_uint = control_set::fixed(csr);
        fn fpenv_count_value(csr: c_uint) = control_set::count(csr);
        fn fpenv_thread_start() = hook_install::start();
        fn fpenv_pins() -> c_int = flag(hook_install::pins());
        fn fpenv_hook_state() -> c_int = hook_install::state();
        fn fpenv_arm(mode: c_int) -> c_int = flag(environment_arm::arm(mode));
        fn fpenv_tick(tick: u64) -> c_int = flag(environment_arm::tick(tick));
        fn fpenv_owned() -> c_int = flag(hook_install::owned());
        fn fpenv_restore_threads() -> c_uint = environment_restore::threads();
        fn fpenv_restore() = environment_restore::restore();
        fn fpenv_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_fp_env = lua_export::arm;
        lua_fp_env_status = lua_export::status;
    }
    imports {
        fn hook() -> Address = "(unsigned char *)fpenv_thread_start";
        fn stage() -> CText = "fpenv_stage";
        fn set_stage(stage: CText) = "fpenv_stage = stage";
        fn freeze() -> c_int = "pmath_freeze()";
        fn thaw() = "pmath_thaw()";
        fn visit(write: c_int, record: c_int) -> c_uint = "fpenv_visit(write, record)";
        fn frozen_count() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
        fn frozen_id(i: c_uint) -> c_ulong = "pmath_frozen_ids[i]";
        fn record_id(i: c_uint) -> c_ulong = "fpenv_records[i].id";
        fn before(i: c_uint) -> c_uint = "fpenv_records[i].before";
        fn value(i: c_uint) -> c_uint = "fpenv_values[i]";
        fn occurrences(i: c_uint) -> c_uint = "fpenv_counts[i]";
        fn count_more(i: c_uint) = "++fpenv_counts[i]";
        fn set_value(i: c_uint, value: c_uint) = "fpenv_values[i] = value";
        fn count_first() = "fpenv_counts[fpenv_value_kinds++] = 1";
        fn reset_failures() = "fpenv_failures = 0";
        fn count_failure() = "InterlockedIncrement64(&fpenv_failures)";
        fn count_start() = "InterlockedIncrement64(&fpenv_started)";
        fn count_repair() = "InterlockedIncrement64(&fpenv_repairs_ui)";
        fn add_repairs(changed: c_uint) = "InterlockedAdd64(&fpenv_repairs_worker, changed)";
        fn count_sample() = "InterlockedIncrement64(&fpenv_samples)";
        fn sampled() -> i64 = "InterlockedCompareExchange64(&fpenv_samples, 0, 0)";
        fn failures() -> i64 = "fpenv_failures";
        fn started() -> i64 = "fpenv_started";
        fn ui_repairs() -> i64 = "fpenv_repairs_ui";
        fn worker_repairs() -> i64 = "fpenv_repairs_worker";
        fn samples() -> i64 = "fpenv_samples";
    }
    c_vars {
        MODE: c_int = "fpenv_mode";
        INSTALLED: c_int = "fpenv_installed";
        RESTORED: c_int = "fpenv_restored";
        UI_BEFORE: c_uint = "fpenv_ui_before";
        THREADS: c_uint = "fpenv_threads";
        SET_AT_ARM: c_uint = "fpenv_set_at_arm";
        MISMATCHES: c_uint = "fpenv_mismatch_at_arm";
        RECORDS: c_uint = "fpenv_record_count";
        LAST_SAMPLE: u64 = "fpenv_last_sample";
        KINDS: c_uint = "fpenv_value_kinds";
    }
    constants {
        FPENV_HOOK_PTR = thread::global::START_HOOK_POINTER.rva;
        FPENV_HOOK_FN = thread::proposed::function::START_HOOK.rva;
        FPENV_TARGET = control_set::TARGET;
        FPENV_CONTROL = control_set::CONTROL;
        FPENV_SAMPLE_TICKS = environment_arm::SAMPLE_TICKS;
        FPENV_OFF = environment_arm::OFF;
        FPENV_DEFAULT = environment_arm::DEFAULT;
        FPENV_OBSERVE = environment_arm::OBSERVE;
    }
    c_includes {
        "determinism/float/fp_env/c_kept.h";
    }
}
