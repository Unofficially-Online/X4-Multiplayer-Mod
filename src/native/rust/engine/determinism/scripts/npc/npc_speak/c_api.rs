//! What the C unit sees of the NPC speech family while C code still reads it (tools/dev/rust_shell.py): the
//! speaker table, each observer's rows and counters under their C names, the observers, entries, installs and
//! routes, speech time's arm, the Lua methods. The ready and deadline stubs, their unwind entries and 16-byte patches stay C
//! (npc_speak/c_kept_ready.h, c_kept_deadline.h); the two return-address entries are named in c_kept_hook.h.
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint, flag};
use crate::win_ffi::{c_long, c_ulong};
use x4::{Address, Row};

use super::enqueue_install::{enqueue_enter, enqueue_install, enqueue_restore, enqueue_swap};
use super::enqueue_observe::{EnqueueCall, enqueue_observe};
use super::finish_install::{finish_enter, finish_install, finish_restore, finish_swap};
use super::finish_observe::finish_observe;
use super::speak_data_read::speak_state_read;
use super::speak_enter::speak_enter;
use super::speak_install::{speak_install, speak_restore, speak_swap};
use super::speak_observe::speak_observe;
use super::speakers_find::speaker_find;
use super::state::STATE;
use super::types::{
    DEADLINE_LIMIT, DeadlineSample, ENQUEUE_LIMIT, ENQUEUE_LINES, EnqueueFn, EnqueueSample, FINISH_LIMIT,
    FinishSample, READY_LIMIT, ReadySample, SPEAK_LIMIT, SPEAKERS, SPEECH_TIME_RING, SpeakSample, SpeakState,
    Speaker, SpeechTimeRow,
};
use super::{deadline_route, lua_export, ready_observe, speech_time_arm, time_status_write};

/// C's NPC_SPEAK_LIMIT by its C name (an array length).
const NPC_SPEAK_LIMIT: usize = SPEAK_LIMIT;
/// C's NPC_SPEAKERS by its C name (an array length).
const NPC_SPEAKERS: usize = SPEAKERS;
/// C's NPC_ENQUEUE_LIMIT by its C name (an array length).
const NPC_ENQUEUE_LIMIT: usize = ENQUEUE_LIMIT;
/// C's NPC_FINISH_LIMIT by its C name (an array length).
const NPC_FINISH_LIMIT: usize = FINISH_LIMIT;
/// C's NPC_READY_LIMIT by its C name (an array length).
const NPC_READY_LIMIT: usize = READY_LIMIT;
/// C's NPC_DEADLINE_LIMIT by its C name (an array length).
const NPC_DEADLINE_LIMIT: usize = DEADLINE_LIMIT;

/// The thread's X4 RNG word, null without a thread state (C's interrupt_rng()).
pub fn interrupt_rng() -> Address {
    Address::new(interrupt_rng_c().addr())
}

/// C's `*rng` (the observers check `rng` first).
pub fn rng_word(rng: Address) -> u64 {
    Word::<u64>::at(rng).expect("npc rng word").get()
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The speaker entry's address as C sees it, or NULL (C's npc_speaker_find).
fn speaker_pointer(object: Opaque, entity: u64, create: c_int) -> *mut Speaker {
    match speaker_find(object, entity, create != 0) {
        Some(i) => STATE.speakers.as_ptr().cast_mut().wrapping_add(i),
        None => core::ptr::null_mut(),
    }
}

/// npc_speak_read through C's pointer: the fields read before a failure are written, the rest kept.
fn speak_read_c(object: Opaque, out: *mut SpeakState) -> c_int {
    let word = Word::from_c(out).expect("npc_speak_read state");
    let mut state = word.get();
    let ok = speak_state_read(object, &mut state);
    word.set(state);
    flag(ok)
}

/// The speech request entry's body (C's npc_enqueue_run): X4's eight arguments.
#[allow(clippy::too_many_arguments)]
fn enqueue_run_c(
    object: Opaque,
    vector: Opaque,
    priority: c_int,
    interrupt: u8,
    recipient: Opaque,
    source: Opaque,
    flags: c_uint,
    text: Opaque,
) -> u8 {
    enqueue_enter(&EnqueueCall { object, vector, priority, interrupt, recipient, source, flags, text })
}

/// npc_enqueue_observe for the tests: the observer with their `original` and RNG word.
#[allow(clippy::too_many_arguments)]
fn enqueue_observe_c(
    original: EnqueueFn,
    object: Opaque,
    vector: Opaque,
    priority: c_int,
    interrupt: u8,
    recipient: Opaque,
    source: Opaque,
    flags: c_uint,
    text: Opaque,
    rng: *mut u64,
) -> u8 {
    let call = EnqueueCall { object, vector, priority, interrupt, recipient, source, flags, text };
    enqueue_observe(original, &call, Address::new(rng.addr()))
}

/// SpeakNextLine's body behind the entry npc_speak_run: the speak data and X4's return address `back`.
pub extern "C" fn speak_run_body(object: Opaque, back: Address) {
    speak_enter(object, back);
}
// SpeakNextLine's entry (C's npc_speak_run) the thunk pair dispatches to: one argument, the return address handed on.
x4::return_address_hook!(x4npcs_npc_speak_run, speak_run_body, 1);

/// OnSpeakFinished's body behind the entry npc_finish_run: the speak data, the interrupted flag and X4's return
/// address `back`.
pub extern "C" fn finish_run_body(object: Opaque, interrupted: u8, back: Address) {
    finish_enter(object, interrupted, back);
}
// OnSpeakFinished's entry (C's npc_finish_run) the thunk pair dispatches to: two arguments, the return address.
x4::return_address_hook!(x4npcs_npc_finish_run, finish_run_body, 2);

x4::c_api! {
    module "determinism/scripts/npc/npc_speak" prefix x4npcs;
    state {
        npc_speakers: [Speaker; NPC_SPEAKERS] = STATE.speakers;
        npc_request_serial: u64 = STATE.request_serial;
        npc_speaks: [SpeakSample; NPC_SPEAK_LIMIT] = STATE.speak.samples;
        npc_speak_count: c_uint = STATE.speak.count;
        npc_speak_calls: u64 = STATE.speak.calls;
        npc_speak_original_word: u64 = STATE.speak.original_word;
        npc_speak_patched_word: u64 = STATE.speak.patched_word;
        npc_speak_seen: Volatile<i64> = STATE.speak.seen;
        npc_speak_foreign_thread: Volatile<i64> = STATE.speak.foreign_thread;
        npc_speak_unowned: Volatile<i64> = STATE.speak.unowned;
        npc_speak_installed: c_int = STATE.speak.installed;
        npc_speak_restored: c_int = STATE.speak.restored;
        npc_enqueues: [EnqueueSample; NPC_ENQUEUE_LIMIT] = STATE.enqueue.samples;
        npc_enqueue_count: c_uint = STATE.enqueue.count;
        npc_enqueue_calls: u64 = STATE.enqueue.calls;
        npc_enqueue_original_word: u64 = STATE.enqueue.original_word;
        npc_enqueue_patched_word: u64 = STATE.enqueue.patched_word;
        npc_enqueue_installed: c_int = STATE.enqueue.installed;
        npc_enqueue_restored: c_int = STATE.enqueue.restored;
        npc_finishes: [FinishSample; NPC_FINISH_LIMIT] = STATE.finish.samples;
        npc_finish_count: c_uint = STATE.finish.count;
        npc_finish_calls: u64 = STATE.finish.calls;
        npc_finish_original_word: u64 = STATE.finish.original_word;
        npc_finish_patched_word: u64 = STATE.finish.patched_word;
        npc_finish_seen: Volatile<i64> = STATE.finish.seen;
        npc_finish_unowned: Volatile<i64> = STATE.finish.unowned;
        npc_finish_foreign_thread: Volatile<i64> = STATE.finish.foreign_thread;
        npc_finish_installed: c_int = STATE.finish.installed;
        npc_finish_restored: c_int = STATE.finish.restored;
        npc_ready_samples: [ReadySample; NPC_READY_LIMIT] = STATE.ready.samples;
        npc_ready_count: c_uint = STATE.ready.count;
        npc_ready_calls: u64 = STATE.ready.calls;
        npc_ready_foreign: u64 = STATE.ready.foreign;
        npc_ready_seen: Volatile<i64> = STATE.ready.seen;
        npc_ready_foreign_thread: Volatile<i64> = STATE.ready.foreign_thread;
        npc_deadlines: [DeadlineSample; NPC_DEADLINE_LIMIT] = STATE.deadline.samples;
        npc_deadline_count: c_uint = STATE.deadline.count;
        npc_deadline_calls: u64 = STATE.deadline.calls;
        npc_deadline_foreign: u64 = STATE.deadline.foreign;
        npc_deadline_seen: Volatile<i64> = STATE.deadline.seen;
        npc_deadline_foreign_thread: Volatile<i64> = STATE.deadline.foreign_thread;
        speech_time_rows: [SpeechTimeRow; SPEECH_TIME_RING] = STATE.deadline.time_rows;
        speech_time_armed: Volatile<c_long> = STATE.deadline.time_armed;
        speech_time_published: Volatile<i64> = STATE.deadline.time_published;
        speech_time_routed: Volatile<i64> = STATE.deadline.time_routed;
        speech_time_flagged: Volatile<i64> = STATE.deadline.time_flagged;
        speech_time_unportable: Volatile<i64> = STATE.deadline.time_unportable;
        speech_time_foreign_thread: Volatile<i64> = STATE.deadline.time_foreign_thread;
        speech_time_failures: Volatile<i64> = STATE.deadline.time_failures;
    }
    functions {
        fn npc_speaker_find(object: Opaque, entity: u64, create: c_int) -> *mut Speaker =
            speaker_pointer(object, entity, create);
        fn npc_speak_read(object: Opaque, out: *mut SpeakState) -> c_int = speak_read_c(object, out);
        fn npc_speak_observe(original: Option<extern "C" fn(Opaque)>, object: Opaque, rng: *mut u64, caller: u64) =
            speak_observe(original.expect("npc_speak_observe original"), object, Address::new(rng.addr()), caller);
        fn npc_speak_swap(expected: u64, value: u64) -> c_int = flag(speak_swap(expected, value));
        fn npc_speak_restore() -> c_int = flag(speak_restore());
        fn npc_speak_install() -> c_int = flag(speak_install());
        fn npc_enqueue_observe(
            original: Option<extern "C" fn(Opaque, Opaque, c_int, u8, Opaque, Opaque, c_uint, Opaque) -> u8>,
            object: Opaque, vector: Opaque, priority: c_int, interrupt: u8,
            recipient: Opaque, source: Opaque, flags: c_uint, text: Opaque, rng: *mut u64
        ) -> u8 = enqueue_observe_c(
            original.expect("npc_enqueue_observe original"), object, vector, priority, interrupt, recipient, source, flags, text, rng
        );
        #[hook] fn npc_enqueue_run(
            object: Opaque, vector: Opaque, priority: c_int, interrupt: u8, recipient: Opaque, source: Opaque,
            flags: c_uint, text: Opaque
        ) -> u8 = enqueue_run_c(object, vector, priority, interrupt, recipient, source, flags, text);
        fn npc_enqueue_swap(expected: u64, value: u64) -> c_int = flag(enqueue_swap(expected, value));
        fn npc_enqueue_restore() -> c_int = flag(enqueue_restore());
        fn npc_enqueue_install() -> c_int = flag(enqueue_install());
        fn npc_finish_observe(
            original: Option<extern "C" fn(Opaque, u8)>, object: Opaque, interrupted: u8, rng: *mut u64,
            caller: u64
        ) = finish_observe(
            original.expect("npc_finish_observe original"), object, interrupted, Address::new(rng.addr()), caller
        );
        fn npc_finish_swap(expected: u64, value: u64) -> c_int = flag(finish_swap(expected, value));
        fn npc_finish_restore() -> c_int = flag(finish_restore());
        fn npc_finish_install() -> c_int = flag(finish_install());
        #[hook] fn npc_ready_observe(object: Opaque, actual: f64) = ready_observe::ready_observe(object, actual);
        #[hook] fn npc_deadline_route(object: Opaque, audio: Opaque) -> c_int =
            flag(deadline_route::deadline_route(object, audio));
        fn speech_time_arm() -> c_int = flag(speech_time_arm::speech_time_arm());
        fn speech_time_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, time_status_write::status_write);
        fn speech_time_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            // C answers 0 before it touches `out` when there is no such row.
            let published = time_status_write::published_read();
            if index as i64 >= published {
                0
            } else {
                x4::c::row(out, capacity, |row: &mut Row<'_>| time_status_write::row_write(index, published, row))
            }
        };
    }
    lua {
        lua_npc_speak = lua_export::npc_speak;
        lua_npc_speak_clear = lua_export::npc_speak_clear;
        lua_npc_enqueue = lua_export::npc_enqueue;
        lua_npc_enqueue_clear = lua_export::npc_enqueue_clear;
        lua_npc_finish = lua_export::npc_finish;
        lua_npc_finish_clear = lua_export::npc_finish_clear;
        lua_npc_ready = lua_export::npc_ready;
        lua_npc_ready_clear = lua_export::npc_ready_clear;
        lua_npc_deadline = lua_export::npc_deadline;
        lua_npc_deadline_clear = lua_export::npc_deadline_clear;
        lua_speech_time = lua_export::speech_time;
        lua_speech_time_status = lua_export::speech_time_status;
        lua_speech_time_row = lua_export::speech_time_row;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn stats_issued() -> u64 = "stats.issued";
        fn interrupt_failure() = "(void)InterlockedIncrement64(&interrupt_failures)";
        fn interrupt_rng_c() -> *mut u64 = "interrupt_rng()";
        fn world_identity_lookup(entity: u64) -> u64 = "world_identity_lookup(entity)";
        fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_identity_installed() -> c_int = "world_identity_installed";
        fn npc_action_ordinal() -> u64 = "npc_current ? npc_current->state.ordinal : 0";
        fn npc_exec_ordinal() -> u64 = "npc_exec_current ? npc_exec_current->ordinal : 0";
        fn npc_speech_owned() -> c_int = "npc_speech_owner != NULL";
        fn npc_speech_owner_ordinal() -> u64 = "npc_speech_owner->state.ordinal";
        fn spl_queue_note(object: Opaque) = "spl_queue_note(object)";
        fn deadline_installed() -> c_int = "npc_deadline_installed";
        fn boot_mode() -> c_int = "boot_mode != 0";
        fn deadline_patch(observers: c_int) -> c_int = "npc_deadline_patch(observers)";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        NPC_SPEAK_LIMIT = SPEAK_LIMIT;
        NPC_SPEAKERS = SPEAKERS;
        NPC_ENQUEUE_LIMIT = ENQUEUE_LIMIT;
        NPC_ENQUEUE_LINES = ENQUEUE_LINES;
        NPC_FINISH_LIMIT = FINISH_LIMIT;
        NPC_READY_LIMIT = READY_LIMIT;
        NPC_DEADLINE_LIMIT = DEADLINE_LIMIT;
        SPEECH_TIME_RING = SPEECH_TIME_RING;
    }
    layouts {
        type npc_speaker = Speaker {
            object: object, entity: entity, request_serial: request_serial, enqueue: enqueue, origin: origin,
            active_enqueue: active_enqueue, active_origin: active_origin, active_start: active_start,
            active_serial: active_serial, active_start_event: active_start_event, ready_serial: ready_serial,
            ready_start_event: ready_start_event, ready_duration: ready_duration, active_page: active_page,
            active_line: active_line, active_valid: active_valid, ready_count: ready_count
        };
        type npc_speak_state = SpeakState {
            state: state, handle: handle, page: page, line: line, duration: duration, start: start
        };
        type npc_speak_sample = SpeakSample {
            tick: tick, ordinal: ordinal, action: action, exec: exec, saved: saved, entity: entity, caller: caller,
            clock: clock, before: before, after: after, enqueue: enqueue, origin: origin, a: a, b: b
        };
        type npc_enqueue_sample = EnqueueSample {
            tick: tick, ordinal: ordinal, action: action, exec: exec, saved: saved, recipients: recipients,
            before: before, after: after, priority: priority, interrupt: interrupt, flags: flags, count: count,
            result: result, lines: lines
        };
        type npc_finish_sample = FinishSample {
            tick: tick, ordinal: ordinal, enqueue: enqueue, origin: origin, saved: saved, caller: caller,
            clock: clock, before: before, after: after, interrupted: interrupted, audio: audio, flags: flags,
            state: state
        };
        type npc_ready_sample = ReadySample {
            tick: tick, ordinal: ordinal, enqueue: enqueue, origin: origin, saved: saved, start_event: start_event,
            generation: generation, duration: duration, estimate: estimate, start: start, clock: clock, page: page,
            line: line, repeat: repeat
        };
        type npc_deadline_sample = DeadlineSample {
            tick: tick, ordinal: ordinal, enqueue: enqueue, origin: origin, saved: saved, start: start,
            duration: duration, clock: clock, page: page, line: line, early: early
        };
        type speech_time_row_t = SpeechTimeRow {
            tick: tick, key: key, duration: duration, start: start, clock: clock, page: page, line: line,
            klass: klass, early: early
        };
    }
    c_includes {
        "determinism/scripts/npc/npc_speak/c_kept_hook.h";
    }
}
