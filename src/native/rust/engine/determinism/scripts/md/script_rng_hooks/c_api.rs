//! What the C unit sees of Script RNG hooks while C code still calls them (tools/dev/rust_shell.py): the join mute
//! for session/join/join.h; the scope run for md/script_rng_md.h and the tests; the two hooks X4 calls through the
//! swapped vtable entries; the entry swap other modules use; arming, the tick check, restore, status. Every
//! script_rng_* variable the hooks read or write is the script RNG's (imports).
use crate::win_ffi::c_long;
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint, flag};
use x4::{Address, CText, image};

use super::events_hook::{cue_event, stack_event};
use super::events_run::event_run;
use super::mute_check::cue_muted;
use super::slots_swap::{slot_swap, slots_owned, slots_unswap};
use super::state::STATE;
use super::types::*;
use super::{hooks_arm, hooks_restore, pins_verify, status_write};

/// Open the script RNG's scope of `source` on `handler` in `frame` (C's script_rng_enter with no program range and
/// mode 0): whether it was entered.
pub fn scope_enter(frame: &FrameSpace, source: u32, handler: Opaque, rng: Address) -> c_int {
    scope_enter_c(Opaque::of_value(frame.0.as_ptr() as usize), source, handler, rng)
}

/// Close the scope `frame` holds (C's script_rng_leave): `abnormal` when the handler left by an exception.
pub fn scope_leave(frame: &FrameSpace, scoped: c_int, rng: Address, abnormal: bool) {
    scope_leave_c(Opaque::of_value(frame.0.as_ptr() as usize), scoped, rng, flag(abnormal));
}

/// X4's cue script event handler (C's SCRIPT_RNG_CUE_HANDLER as a function).
pub fn cue_handler() -> EventFn {
    image::address(CUE_HANDLER).as_c_fn::<EventFn>().expect("cue script event handler")
}

/// X4's call stack script event handler (C's SCRIPT_RNG_STACK_HANDLER as a function).
pub fn stack_handler() -> EventFn {
    image::address(STACK_HANDLER).as_c_fn::<EventFn>().expect("call stack script event handler")
}

x4::c_api! {
    module "determinism/scripts/md/script_rng_hooks" prefix x4srh;
    state {
        script_rng_mute_keyword: Volatile<c_long> = STATE.mute_keyword;
        script_rng_muted: Volatile<i64> = STATE.muted;
    }
    functions {
        fn script_rng_event_run(source: c_uint, original: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> usize>,
                                rng: *mut u64, handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize =
            event_run(source, original.expect("script_rng_event_run original"), Address::new(rng as usize), handler,
                      a, b, c);
        fn script_rng_cue_muted(handler: Opaque) -> c_int = flag(cue_muted(handler));
        #[hook] fn script_rng_cue_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize =
            cue_event(handler, a, b, c);
        #[hook] fn script_rng_stack_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize =
            stack_event(handler, a, b, c);
        fn script_rng_slot_swap(rva: c_uint, expected: Opaque, value: Opaque) -> c_int =
            flag(slot_swap(rva, Address::new(expected.value()), Address::new(value.value())));
        fn script_rng_owned() -> c_int = flag(slots_owned());
        fn script_rng_pinned(mask: c_uint) -> c_int = flag(pins_verify::pins_verify(mask));
        fn script_rng_unswap() -> c_int = flag(slots_unswap());
        fn script_rng_arm(mode: c_int, mask: c_uint, rows: c_int, options: c_uint) -> c_int =
            flag(hooks_arm::arm(mode, mask, rows, options));
        fn script_rng_restore() = hooks_restore::restore();
        fn script_rng_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
    }
    imports {
        fn scope_enter_c(frame: Opaque, source: c_uint, handler: Opaque, rng: Address) -> c_int =
            "script_rng_enter((script_rng_frame *)frame, source, handler, NULL, 0, 0, 0, (uint64_t *)rng)";
        fn scope_leave_c(frame: Opaque, scoped: c_int, rng: Address, abnormal: c_int) =
            "script_rng_leave((script_rng_frame *)frame, scoped, (uint64_t *)rng, abnormal)";
        fn interrupt_rng() -> Address = "(unsigned char *)interrupt_rng()";
        fn cue_event_address() -> Address = "(unsigned char *)(void *)script_rng_cue_event";
        fn stack_event_address() -> Address = "(unsigned char *)(void *)script_rng_stack_event";
        fn stats_active() -> c_int = "stats.active";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_options() -> u64 = "boot_options";
        fn interrupt_installed() -> c_int = "interrupt_installed";
        fn interrupt_event_installed() -> c_int = "interrupt_event_installed";
        fn nested_action_installed() -> c_int = "nested_action_installed";
        fn world_identity_installed() -> c_int = "world_identity_installed";
        fn ai_seeded() -> c_int = "ai_seeded";
        fn interrupt_seeded() -> c_int = "interrupt_seeded";
        fn npc_layout_pinned() -> c_int = "npc_layout_pinned()";
        fn npc_exec_installed() -> c_int = "npc_exec_installed";
        fn npc_exec_install() -> c_int = "npc_exec_install()";
        fn npc_exec_restore() = "npc_exec_restore()";
        fn script_rng_armed() -> c_int = "script_rng_armed";
        fn set_script_rng_armed(on: c_int) = "(void)(script_rng_armed = on)";
        fn script_rng_active() -> c_int = "script_rng_active";
        fn script_rng_activate(on: c_int) = "(void)InterlockedExchange(&script_rng_active, on)";
        fn script_rng_mode() -> c_int = "script_rng_mode";
        fn set_script_rng_mode(mode: c_int) = "(void)(script_rng_mode = mode)";
        fn script_rng_mask() -> c_uint = "script_rng_mask";
        fn set_script_rng_mask(mask: c_uint) = "(void)(script_rng_mask = mask)";
        fn script_rng_rows() -> c_int = "script_rng_rows";
        fn set_script_rng_rows(rows: c_int) = "(void)(script_rng_rows = rows)";
        fn script_rng_options() -> c_uint = "script_rng_options";
        fn set_script_rng_options(options: c_uint) = "(void)(script_rng_options = options)";
        fn script_rng_exec_owned() -> c_int = "script_rng_exec_owned";
        fn set_script_rng_exec_owned(owned: c_int) = "(void)(script_rng_exec_owned = owned)";
        fn script_rng_restored() -> c_int = "script_rng_restored";
        fn set_script_rng_restored(restored: c_int) = "(void)(script_rng_restored = restored)";
        fn cue_installed() -> c_int = "script_rng_cue_installed";
        fn set_cue_installed(on: c_int) = "(void)(script_rng_cue_installed = on)";
        fn stack_installed() -> c_int = "script_rng_stack_installed";
        fn set_stack_installed(on: c_int) = "(void)(script_rng_stack_installed = on)";
        fn script_rng_cache_flush() = "script_rng_cache_flush()";
        fn script_rng_clock_start() = "script_rng_clock_start()";
        fn cursor() -> i64 = "InterlockedCompareExchange64(&script_rng_cursor, 0, 0)";
        fn source_count(source: c_uint) -> i64 = "script_rng_sources[source]";
        fn why_count(why: c_uint) -> i64 = "script_rng_why[why]";
        fn outer() -> i64 = "script_rng_outer";
        fn child() -> i64 = "script_rng_child";
        fn same() -> i64 = "script_rng_same";
        fn nested_unkeyed() -> i64 = "script_rng_nested_unkeyed";
        fn unkeyed() -> i64 = "script_rng_unkeyed";
        fn table_full() -> i64 = "script_rng_table_full";
        fn threads() -> i64 = "script_rng_threads";
        fn depth_max() -> c_uint = "script_rng_depth_max";
        fn name_count() -> c_uint = "script_rng_name_count";
        fn restores() -> i64 = "script_rng_restores";
        fn failures() -> i64 = "script_rng_failures";
        fn draws() -> u64 = "script_rng_draws";
        fn load_asked() -> c_int = "script_rng_load.deaf != NULL";
        fn load_deaf(cue: Opaque) -> c_int = "script_rng_load.deaf ? script_rng_load.deaf(cue) : 0";
        fn load_heard() = "(void)(script_rng_load.deaf = NULL, script_rng_load.made = 0)";
        fn load_unheard() = "(void)InterlockedIncrement64(&script_rng_load.unheard)";
        fn made_now() -> c_int = "script_rng_made_now()";
        fn made_unheard() = "(void)InterlockedIncrement64(&script_rng_load.made_unheard)";
        fn draws_unknown() -> i64 = "script_rng_draws_unknown";
        fn self_ticks() -> u64 = "script_rng_self";
        fn microseconds(ticks: u64) -> u64 = "script_rng_us(ticks)";
        fn ai_hits() -> i64 = "script_rng_ai_hits";
        fn ai_misses() -> i64 = "script_rng_ai_misses";
        fn world_identity_sealed() -> c_int = "world_identity_sealed";
        fn created() -> i64 = "script_rng_created";
        fn unmapped_keyed() -> i64 = "script_rng_unmapped_keyed";
        fn unkeyed_rows() -> i64 = "script_rng_unkeyed_rows";
        fn cue_path_refusals() -> i64 = "InterlockedCompareExchange64(&cue_path_refusals, 0, 0)";
        fn cue_path_refusal() -> CText = "cue_path_refusal";
        fn wake_digest() -> u64 = "script_rng_wake_digest";
        fn wake_steps() -> u64 = "script_rng_wake_steps";
        fn ai_digest() -> u64 = "script_rng_ai_digest";
        fn ai_steps() -> u64 = "script_rng_ai_steps";
        fn wake_tick() -> u64 = "script_rng_wake_last.tick";
        fn wake_source(i: c_uint) -> c_uint = "script_rng_wake_last.src[i]";
        fn ai_tick() -> u64 = "script_rng_ai_last.tick";
        fn ai_outer() -> c_uint = "script_rng_ai_last.exec_outer";
        fn ai_keyset() -> u64 = "script_rng_ai_last.exec_keyset";
        fn tally_tick(last: c_int) -> u64 = "(last ? &script_rng_last : &script_rng_now)->tick";
        fn tally_entries(last: c_int) -> c_uint = "(last ? &script_rng_last : &script_rng_now)->entries";
        fn tally_outer(last: c_int) -> c_uint = "(last ? &script_rng_last : &script_rng_now)->outer";
        fn tally_child(last: c_int) -> c_uint = "(last ? &script_rng_last : &script_rng_now)->child";
        fn tally_unkeyed(last: c_int) -> c_uint = "(last ? &script_rng_last : &script_rng_now)->unkeyed";
        fn tally_draws(last: c_int) -> u64 = "(last ? &script_rng_last : &script_rng_now)->draws";
        fn tally_unknown(last: c_int) -> c_uint = "(last ? &script_rng_last : &script_rng_now)->unknown";
        fn tally_keyset(last: c_int) -> u64 = "(last ? &script_rng_last : &script_rng_now)->keyset";
        fn tally_drawset(last: c_int) -> u64 = "(last ? &script_rng_last : &script_rng_now)->drawset";
        fn tally_self(last: c_int) -> u64 = "(last ? &script_rng_last : &script_rng_now)->self";
    }
    constants {
        SCRIPT_RNG_CUE_SLOT = CUE_SLOT;
        SCRIPT_RNG_CUE_HANDLER = CUE_HANDLER;
        SCRIPT_RNG_STACK_SLOT = STACK_SLOT;
        SCRIPT_RNG_STACK_HANDLER = STACK_HANDLER;
        SCRIPT_RNG_FRAME_BYTES = FRAME_BYTES;
        SR_EXEC = SOURCE_EXEC;
        SR_RANGE = SOURCE_RANGE;
        SR_EVENT = SOURCE_EVENT;
        SR_STACK = SOURCE_STACK;
        SR_CUE = SOURCE_CUE;
        SR_TIMED = SOURCE_TIMED;
        SR_WAIT = SOURCE_WAIT;
        SR_RAISE = SOURCE_RAISE;
        SR_UNREADABLE = WHY_UNREADABLE;
        SR_UNMAPPED = WHY_UNMAPPED;
        SR_UNNAMED = WHY_UNNAMED;
        SR_FOREIGN = WHY_FOREIGN;
        SR_MASKED = WHY_MASKED;
        SCRIPT_RNG_KEY = MODE_KEY;
        SCRIPT_RNG_OBSERVE = MODE_OBSERVE;
        SCRIPT_RNG_AI = MASK_AI;
        SCRIPT_RNG_MD = MASK_MD;
        SCRIPT_RNG_OPT_NATURAL = OPTION_NATURAL;
        SCRIPT_RNG_OPT_UNMAPPED = OPTION_UNMAPPED;
        SCRIPT_RNG_OPT_TRACE = OPTION_TRACE;
        SCRIPT_RNG_OPTIONS = OPTIONS;
        SCRIPT_RNG_RING = RING_ROWS;
    }
    c_includes {
        "determinism/scripts/md/script_rng_hooks/c_shared_load.h";
    }
}
