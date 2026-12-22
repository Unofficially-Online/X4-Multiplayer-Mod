//! What the C unit sees of MD resume RNG while C code still reads it (tools/dev/rust_shell.py).
use x4::Address;
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::data::md_cue;

use super::state::STATE;
use super::types::{
    DOMAIN, DrawRow, EvaluateFn, Identity, KIND_MD, PROBES, REASON_OK, REASON_UNNAMED, REASON_UNREADABLE,
    RING, Slot, TABLE,
};
use super::{delays_apply, lua_export, status_write};

/// C's lockstep_mix.
pub fn mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// C's lockstep_seed.
pub fn lockstep_seed(domain: u64, tick: u64, owner: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, owner, stream, ordinal, detail)
}

/// Generator steps from one word to another; UNKNOWN_STEPS when not known (C's script_rng_steps).
pub fn rng_steps(from: u64, to: u64) -> u32 {
    script_rng_steps_c(from, to)
}

/// Cue identity's name and key of the cue in `id.local` (C's script_rng_md): REASON_OK, REASON_UNNAMED, ...
pub fn script_rng_md(id: &mut Identity) -> u32 {
    script_rng_md_c(id)
}

/// The kept C part's arming before the load (C's md_resume_arm).
pub fn arm() -> bool {
    arm_c() != 0
}

/// Cue paths the cue name reader refused so far (C's cue_path_refusals, cue_name.h).
pub fn cue_refusals() -> i64 {
    cue_refusals_c()
}

/// The last refused cue path's reason (C's cue_path_refusal, cue_name.h).
pub fn cue_refusal() -> *const c_char {
    cue_refusal_c()
}

/// X4's call through thunk slot MD_RESUME_THUNK (C's md_resume_delay): X4's evaluator, the thread's RNG word.
fn delay_enter(cue: Opaque, slot: u64, back: Address) -> f64 {
    let original =
        md_cue::proposed::function::EVALUATE_DELAY.entry().as_c_fn::<EvaluateFn>().expect("delay evaluator");
    delays_apply::delay_apply(back.value(), original, Word::from_c(interrupt_rng_c()), cue, slot)
}

x4::c_api! {
    module "determinism/scripts/md/md_resume_rng" prefix x4mdres;
    state {
        md_resume_active: Volatile<c_long> = STATE.active;
        md_resume_armed: c_int = STATE.armed;
        md_resume_installed: c_int = STATE.installed;
        md_resume_restored: c_int = STATE.restored;
        md_resume_original_rel: i32 = STATE.original_rel;
        md_resume_patched_rel: i32 = STATE.patched_rel;
        md_resume_slots: [Slot; 4096] = STATE.slots;
        md_resume_ring: [DrawRow; 1024] = STATE.ring;
        md_resume_slots_tick: u64 = STATE.slots_tick;
        md_resume_draws: u64 = STATE.draws;
        md_resume_keyset: u64 = STATE.keyset;
        md_resume_drawset: u64 = STATE.drawset;
        md_resume_delayset: u64 = STATE.delayset;
        md_resume_calls: Volatile<i64> = STATE.calls;
        md_resume_keyed: Volatile<i64> = STATE.keyed;
        md_resume_passed: Volatile<i64> = STATE.passed;
        md_resume_unnamed: Volatile<i64> = STATE.unnamed;
        md_resume_threads: Volatile<i64> = STATE.threads;
        md_resume_foreign: Volatile<i64> = STATE.foreign;
        md_resume_table_full: Volatile<i64> = STATE.table_full;
        md_resume_draws_unknown: Volatile<i64> = STATE.draws_unknown;
        md_resume_cursor: Volatile<i64> = STATE.cursor;
        md_resume_failures: Volatile<i64> = STATE.failures;
    }
    functions {
        fn md_resume_run(
            back: usize,
            original: Option<extern "C" fn(Opaque, u64) -> f64>,
            rng: *mut u64,
            cue: Opaque,
            slot: u64
        ) -> f64 = {
            let original = original.expect("delay evaluator");
            delays_apply::delay_apply(back, original, Word::from_c(rng), cue, slot)
        };
        #[return_address] fn md_resume_delay(cue: Opaque, slot: u64, ret: Address) -> f64 = delay_enter(cue, slot, ret);
        fn md_resume_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
        fn md_resume_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            // C answers 0 before it touches `out` when there is no such row.
            let cursor = status_write::cursor_read();
            if index as i64 >= cursor {
                0
            } else {
                x4::c::row(out, capacity, |row| status_write::row_write(index, cursor, row))
            }
        };
    }
    lua {
        lua_md_resume_rng = lua_export::md_resume_rng;
        lua_md_resume_rng_status = lua_export::md_resume_rng_status;
        lua_md_resume_rng_row = lua_export::md_resume_rng_row;
    }
    imports {
        fn script_rng_md_c(id: &mut Identity) -> c_uint = "script_rng_md(id)";
        fn lockstep_seed_c(domain: u64, tick: u64, owner: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, owner, stream, ordinal, detail)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn script_rng_steps_c(from: u64, to: u64) -> u32 = "script_rng_steps(from, to)";
        fn arm_c() -> c_int = "md_resume_arm()";
        fn interrupt_rng_c() -> *mut u64 = "interrupt_rng()";
        fn cue_refusals_c() -> i64 = "InterlockedCompareExchange64(&cue_path_refusals, 0, 0)";
        fn cue_refusal_c() -> *const c_char = "cue_path_refusal";
    }
    constants {
        MD_RESUME_DOMAIN = DOMAIN;
        MD_RESUME_TABLE = TABLE;
        MD_RESUME_PROBES = PROBES;
        MD_RESUME_RING = RING;
        SCRIPT_RNG_MD = KIND_MD;
        SR_OK = REASON_OK;
        SR_UNREADABLE = REASON_UNREADABLE;
        SR_UNNAMED = REASON_UNNAMED;
    }
    layouts {
        type md_resume_slot_t = Slot {
            tick: tick, owner: owner, slot: slot, activation: activation, count: count, used: used
        };
        type md_resume_row_t = DrawRow {
            tick: tick, owner: owner, slot: slot, activation: activation, ordinal: ordinal, key: key,
            natural: natural, exit: exit, delay: delay, draws: draws, unnamed: unnamed, thread: thread,
            name: name
        };
        type script_rng_identity = Identity {
            owner: owner, script: script, program: program, detail: detail, stream: stream, local: local,
            kind: kind, instance: instance, created: created, name: name
        };
    }
    c_includes {
        "determinism/scripts/md/md_resume_rng/c_kept.h";
    }
}
