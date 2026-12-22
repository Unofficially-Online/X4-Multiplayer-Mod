//! What the C unit sees of ship sound while C code still reads it (tools/dev/rust_shell.py): the state under its C
//! names (the tests set the seam and read the counters; core/gate.c and the join read installed), the wrapper X4
//! calls, the run the tests drive, the arm, check, owned list and restore, and the neighbours: script_rng_hooks
//! (the slot swap), seed_core (lockstep_seed), actor_all (the thread's word and its step count).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, Word, flag, row};
use crate::win_ffi::c_long;
use x4::data::ship;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{MODE_OBSERVE, MODE_OFF, MODE_SPLIT, SEED_DOMAIN, SLOT_OFFSET, VTABLE_COUNT};
use super::{hook_arm, hook_verify, lua_export, pins_verify, slots_restore, sound_apply, status_write};

/// X4's start of a ship's sounds (ship, list, data, flag) (C: ss_fn).
pub type SoundFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, usize) -> usize;

/// The start's arguments as X4 passed them.
#[derive(Clone, Copy)]
pub struct Arguments {
    /// The ship.
    pub object: Address,
    /// The sound list.
    pub list: Address,
    /// The start's data.
    pub data: Address,
    /// The start's flag.
    pub flag: usize,
}

/// X4's start (or the test's) with these arguments.
pub fn call_sound(start: SoundFn, call: Arguments) -> usize {
    start(call.object.as_c().cast(), call.list.as_c().cast(), call.data.as_c().cast(), call.flag)
}

/// X4's own start in the running image (C: `(ss_fn)(X4P(SS_TARGET))`).
pub fn start_own_sounds() -> SoundFn {
    ship::proposed::function::START_OWN_SOUNDS.as_c_fn()
}

/// The thread's simulation word (actor_all's TLS word); None without one.
pub fn thread_word() -> Option<Word<u64>> {
    Word::from_c(actor_all_tls_rng_c())
}

/// The private word of the call numbered `counter` in our domain (seed_core's lockstep_seed).
pub fn lockstep_seed(domain: u64, counter: u64) -> u64 {
    lockstep_seed_c(domain, counter, 0, 0, 0, 0)
}

/// actor_all's count of X4 draws from `from` to `to` (u32::MAX: beyond its window).
pub fn actor_all_steps(from: u64, to: u64) -> u32 {
    actor_all_steps_c(from, to)
}

/// X4's start's body is the pinned one.
pub fn body_pin_ok() -> bool {
    body_pin_ok_c() != 0
}

/// The wrapper's address as every slot swap uses it (C: `(void *)ss_wrapper`).
pub fn wrapper_address() -> usize {
    wrapper_address_c()
}

/// The slot at `rva`: X4's start -> the wrapper, by compare-and-swap.
pub fn swap_in(rva: u32) -> bool {
    swap_in_c(rva) != 0
}

/// The slot at `rva`: the wrapper -> X4's start, by compare-and-swap.
pub fn swap_back(rva: u32) -> bool {
    swap_back_c(rva) != 0
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

x4::c_api! {
    module "presentation/ui/ship_sound" prefix x4ss;
    state {
        ss_mode: c_int = STATE.mode;
        ss_installed: c_int = STATE.installed;
        ss_restored: c_int = STATE.restored;
        ss_swapped: [u8; 7] = STATE.swapped;
        ss_active: Volatile<c_long> = STATE.active;
        ss_calls: Volatile<i64> = STATE.calls;
        ss_drew: Volatile<i64> = STATE.drew;
        ss_draws: Volatile<i64> = STATE.draws;
        ss_unknown: Volatile<i64> = STATE.unknown;
        ss_foreign: Volatile<i64> = STATE.foreign;
        ss_counter: Volatile<i64> = STATE.counter;
        ss_failures: Volatile<i64> = STATE.failures;
        ss_tick: u64 = STATE.tick;
        ss_frame_calls: u64 = STATE.frame_calls;
        ss_frame_drew: u64 = STATE.frame_drew;
        ss_frame_draws: u64 = STATE.frame_draws;
        ss_original_override: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, usize) -> usize> =
            STATE.original_override;
        ss_stage: CText = STATE.stage;
    }
    functions {
        fn ss_pins() -> c_int = flag(pins_verify::pins());
        fn ss_run(original: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, usize) -> usize>, rng: *mut u64, object: *mut c_void, list: *mut c_void, data: *mut c_void, flag_value: usize) -> usize =
            sound_apply::run(original.expect("ss_run original"), Word::from_c(rng), Arguments {
                object: Address::new(object as usize),
                list: Address::new(list as usize),
                data: Address::new(data as usize),
                flag: flag_value,
            });
        #[hook] fn ss_wrapper(object: *mut c_void, list: *mut c_void, data: *mut c_void, flag_value: usize) -> usize =
            sound_apply::wrapper(Arguments {
                object: Address::new(object as usize),
                list: Address::new(list as usize),
                data: Address::new(data as usize),
                flag: flag_value,
            });
        fn ss_owned() -> c_int = flag(hook_verify::owned());
        fn ss_arm(mode: c_int) -> c_int = flag(hook_arm::arm(mode));
        fn ss_check() -> c_int = flag(hook_verify::check());
        fn ss_restore() = slots_restore::restore();
        fn ss_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_ship_sound_rng = lua_export::ship_sound_rng;
        lua_ship_sound_rng_status = lua_export::ship_sound_rng_status;
    }
    imports {
        fn actor_all_tls_rng_c() -> *mut u64 = "actor_all_tls_rng()";
        fn lockstep_seed_c(domain: u64, counter: u64, a: u64, b: u64, c: u64, d: u64) -> u64 =
            "lockstep_seed(domain, counter, a, b, c, d)";
        fn actor_all_steps_c(from: u64, to: u64) -> u32 = "actor_all_steps(from, to)";
        fn body_pin_ok_c() -> c_int = "hash_ok(X4P(SS_TARGET), SS_BODY, SS_BODY_SHA)";
        fn wrapper_address_c() -> usize = "(uintptr_t)(void *)ss_wrapper";
        fn swap_in_c(rva: c_uint) -> c_int = "script_rng_slot_swap(rva, X4P(SS_TARGET), (void *)ss_wrapper)";
        fn swap_back_c(rva: c_uint) -> c_int = "script_rng_slot_swap(rva, (void *)ss_wrapper, X4P(SS_TARGET))";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        SS_OFF = MODE_OFF;
        SS_SPLIT = MODE_SPLIT;
        SS_OBSERVE = MODE_OBSERVE;
        SS_VTABLES = VTABLE_COUNT;
        SS_SLOT = SLOT_OFFSET;
        SS_TARGET = ship::proposed::function::START_OWN_SOUNDS.rva;
        SS_DOMAIN = SEED_DOMAIN;
    }
}
