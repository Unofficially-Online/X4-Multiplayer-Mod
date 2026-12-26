//! What the C unit sees of Move RNG while C code still reads it (tools/dev/rust_shell.py).
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::data::character_base_class;
use x4::ffi::put;
use x4::{Address, Component, Row};

use super::load_clock;
use super::state::STATE;
use super::types::{
    AMBIGUOUS, CHARS, CLOCK_ROWS, CharacterBody, DOMAIN, ENTRIES, Entry, KINDS, MOVE_ROWS, PENDING,
    PENDING_TICKS, PLAYER, Pending, RUNTIME_MASK, RUNTIME_TAG, SITES,
};
use super::{
    answers_filter, characters_get, clock_compute, entries_restore, lua_export, notes_find, observations_set,
    plays_set, scope_set, session_arm, sites, status_write,
};

/// X4's Move of one object (C's mrng_fn), as a vtable entry and player_timer call it.
pub type MoveFn = extern "C" fn(Opaque);
/// X4's remaining or elapsed answer of the character class (object, character, motion).
pub type Answer = extern "C" fn(Opaque, u64, u64) -> f64;
/// X4's whole length of a motion (the class, the motion).
pub type LengthAnswer = extern "C" fn(Opaque, u64) -> f64;
/// X4's 'is the animation still active' answer (object, character, motion, queued).
pub type ActiveAnswer = extern "C" fn(Opaque, u64, u64, u8) -> u8;
/// Tests only: the simulation's time.
pub type NowOverride = extern "C" fn() -> f64;
/// Tests only: X4's answer `which` (1 remaining, 2 elapsed, 5 whole length).
pub type AnswerOverride = extern "C" fn(c_uint, Opaque, u64, u64) -> f64;

/// The X4 object a C `void *` names (None for NULL).
pub fn component_of(object: Opaque) -> Option<Component> {
    Address::new(object.value()).component()
}

/// The neighbour's identity key of a runtime ID (world_identity.h); writes the class.
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// The session seed of one draw (core/seed_core.h).
pub fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, actor, stream, ordinal, detail)
}

/// The session mixer (core/seed_core.h).
pub fn lockstep_mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// Generator steps from one word to another, UINT32_MAX above the cap (actor_all_steps).
pub fn steps(from: u64, to: u64) -> u32 {
    actor_all_steps_c(from, to)
}

/// The calling thread's X4 random word (actor_all_tls_rng); None without an X4 block.
pub fn rng_word() -> Option<Word<u64>> {
    Word::from_c(actor_all_tls_rng_c())
}

/// Swap the vtable entry at `rva` from `expected` to `value` (the scripts lane's script_rng_slot_swap).
pub fn slot_swap(rva: u32, expected: Address, value: Address) -> bool {
    slot_swap_c(rva, expected, value) != 0
}

/// The foot lane's people before each NPC's Move (pilot_foot_people's pfppl_refresh).
pub fn people_refresh() {
    people_refresh_c();
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The body whose Move runs on this thread (C's thread-local bclk_npc).
pub fn body_npc() -> u64 {
    body_npc_c()
}

/// Set the body whose Move runs on this thread.
pub fn set_body_npc(npc: u64) {
    set_body_npc_c(npc);
}

/// The game time of the step that runs now (core/tick.h: gate_step_dt).
pub fn step_dt() -> f64 {
    step_dt_c()
}

/// That body's runtime key (C's bclk_alt; 0: none).
pub fn body_alt() -> u64 {
    body_alt_c()
}

/// Set that body's runtime key.
pub fn set_body_alt(alt: u64) {
    set_body_alt_c(alt);
}

/// 1 while a body's Move runs on this thread (C's bclk_inside).
pub fn inside() -> i32 {
    inside_c()
}

/// Set whether a body's Move runs on this thread.
pub fn set_inside(inside: i32) {
    set_inside_c(inside);
}

/// The object whose Move runs (C's bclk_self: character_play's near rule).
pub fn body_object() -> Opaque {
    body_object_c()
}

/// Set the object whose Move runs.
pub fn set_body_object(object: Opaque) {
    set_body_object_c(object);
}

/// Its kind (C's bclk_site: 0 an NPC, MRNG_PLAYER a player).
pub fn body_site() -> u32 {
    body_site_c()
}

/// Set its kind.
pub fn set_body_site(site: u32) {
    set_body_site_c(site);
}

x4::c_api! {
    module "determinism/random/move_rng" prefix x4mrng;
    state {
        mrng_active: Volatile<c_long> = STATE.moves.active;
        mrng_calls: [Volatile<i64>; 3] = STATE.moves.calls;
        mrng_drew: [Volatile<i64>; 3] = STATE.moves.drew;
        mrng_draws: [Volatile<i64>; 3] = STATE.moves.draws;
        mrng_unkeyed: Volatile<i64> = STATE.moves.unkeyed;
        mrng_foreign: Volatile<i64> = STATE.moves.foreign;
        mrng_unknown: Volatile<i64> = STATE.moves.unknown;
        mrng_failures: Volatile<i64> = STATE.moves.failures;
        mrng_installed: c_int = STATE.moves.installed;
        mrng_stage: *const c_char = STATE.moves.stage;
        mrng_tick: u64 = STATE.moves.tick;
        bclk_entries: [Entry; 4096] = STATE.clock.entries;
        bclk_chars: [CharacterBody; 4096] = STATE.clock.chars;
        bclk_pending: [Pending; 64] = STATE.clock.pending;
        bclk_clock_on: Volatile<c_long> = STATE.clock.clock_on;
        bclk_observe_on: Volatile<c_long> = STATE.clock.observe_on;
        bclk_plays: Volatile<i64> = STATE.clock.plays;
        bclk_noted: Volatile<i64> = STATE.clock.noted;
        bclk_answers: Volatile<i64> = STATE.clock.answers;
        bclk_outside: Volatile<i64> = STATE.clock.outside;
        bclk_ambiguous: Volatile<i64> = STATE.clock.ambiguous;
        bclk_observed: Volatile<i64> = STATE.clock.observed;
        bclk_refined: Volatile<i64> = STATE.clock.refined;
        bclk_runtime_plays: Volatile<i64> = STATE.clock.runtime_plays;
        bclk_rekeyed: Volatile<i64> = STATE.clock.rekeyed;
        bclk_carried_left: c_int = STATE.clock.carried_left;
        bclk_carried_taken: Volatile<i64> = STATE.clock.carried_taken;
        bclk_pending_taken: Volatile<i64> = STATE.clock.pending_taken;
        bclk_pending_expired: Volatile<i64> = STATE.clock.pending_expired;
        bclk_installed: c_int = STATE.clock.installed;
        bclk_load_mode: Volatile<c_long> = STATE.clock.load_mode;
        bclk_load_t0: f64 = STATE.clock.load_t0;
        bclk_load_t0_set: c_int = STATE.clock.load_t0_set;
        bclk_load_notes: Volatile<i64> = STATE.clock.load_notes;
        bclk_load_applied: Volatile<i64> = STATE.clock.load_applied;
        bclk_load_boot: Volatile<i64> = STATE.clock.load_boot;
        bclk_load_digest: u64 = STATE.clock.load_digest;
        bclk_load_x4_digest: u64 = STATE.clock.load_x4_digest;
        bclk_now_override: Option<extern "C" fn() -> f64> = STATE.clock.now_override;
        bclk_x4_override: Option<extern "C" fn(c_uint, Opaque, u64, u64) -> f64> = STATE.clock.x4_override;
    }
    functions {
        fn mrng_arm() -> c_int = x4::c::flag(session_arm::moves_arm());
        fn mrng_rows_arm() -> c_int = x4::c::flag(session_arm::move_rows_arm());
        fn mrng_run(site: c_uint, original: Option<extern "C" fn(Opaque)>, rng: *mut u64, object: Opaque) =
            scope_set::scope_run(site, original.expect("original"), Word::from_c(rng), object);
        fn mrng_player(original: Option<extern "C" fn(Opaque)>, object: Opaque, fallback: u64) =
            scope_set::player_move(original.expect("original"), object, fallback);
        fn mrng_restore() = entries_restore::moves_restore();
        fn mrng_status(out: *mut c_char, capacity: usize) -> c_int = x4::c::row(out, capacity, status_write::status_write);
        fn mrng_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::move_row_write(index, &mut row)
        };
        fn bclk_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::clock_row_write(index, &mut row)
        };
        fn bclk_load_arm(mode: c_int) -> c_int = x4::c::flag(load_clock::arm(mode));
        fn bclk_load_reset() = load_clock::reset();
        fn bclk_arm(rows: c_int, clock: c_int) -> c_int = x4::c::flag(session_arm::clock_arm(rows != 0, clock != 0));
        fn bclk_played(object: Opaque, character: u64, motion: u64, started: c_int, sim: c_int) =
            plays_set::play_set(object, character, motion, started != 0, sim != 0);
        fn bclk_clock(motion: u64, elapsed: *mut f64, whole: *mut f64) -> c_int = {
            match clock_compute::clock_answer(motion) {
                Some((answer_elapsed, answer_whole)) => {
                    put(elapsed, answer_elapsed);
                    put(whole, answer_whole);
                    1
                }
                None => 0,
            }
        };
        fn bclk_entry(id: u64, motion: u32, make: c_int) -> *mut Entry = {
            match notes_find::entry_find(id, motion, make != 0) {
                Some(at) => STATE.clock.entries.as_ptr().cast::<Entry>().wrapping_add(at),
                None => core::ptr::null_mut(),
            }
        };
        fn bclk_motion_key(motion: u64) -> u32 = notes_find::motion_key(motion);
        fn bclk_observe(object: Opaque, character: u64, motion: u64) =
            observations_set::observation_set(object, character, motion);
        fn bclk_adopt(character: u64, motion: u64) = plays_set::play_adopt(character, motion);
        fn bclk_asked(character: u64) = answers_filter::ask_note(character);
        fn bclk_char_npc(character: u64) -> u64 = characters_get::character_body_get(character);
        fn bclk_play_npc(character: u64, sim: c_int, outside: *mut c_int) -> u64 = {
            let mut found_outside = 0;
            let npc = characters_get::play_body_get(character, sim != 0, &mut found_outside);
            put(outside, found_outside);
            npc
        };
    }
    lua {
        lua_move_rng = lua_export::move_rng;
        lua_move_rng_rows = lua_export::move_rng_rows;
        lua_move_rng_row = lua_export::move_rng_row;
        lua_body_clock_rows = lua_export::body_clock_rows;
        lua_body_clock = lua_export::body_clock;
        lua_body_clock_observe = lua_export::body_clock_observe;
        lua_body_clock_load = lua_export::body_clock_load;
        lua_body_clock_row = lua_export::body_clock_row;
        lua_move_rng_status = lua_export::move_rng_status;
    }
    imports {
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn lockstep_seed_c(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn actor_all_steps_c(from: u64, to: u64) -> u32 = "actor_all_steps(from, to)";
        fn actor_all_tls_rng_c() -> *mut u64 = "actor_all_tls_rng()";
        fn slot_swap_c(rva: c_uint, expected: Address, value: Address) -> c_int =
            "script_rng_slot_swap(rva, expected, value)";
        fn people_refresh_c() = "pfppl_refresh()";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn step_dt_c() -> f64 = "gate_step_dt()";
        fn body_npc_c() -> u64 = "bclk_npc";
        fn set_body_npc_c(npc: u64) = "(void)(bclk_npc = npc)";
        fn body_alt_c() -> u64 = "bclk_alt";
        fn set_body_alt_c(alt: u64) = "(void)(bclk_alt = alt)";
        fn inside_c() -> c_int = "bclk_inside";
        fn set_inside_c(inside: c_int) = "(void)(bclk_inside = inside)";
        fn body_object_c() -> Opaque = "bclk_self";
        fn set_body_object_c(object: Opaque) = "(void)(bclk_self = object)";
        fn body_site_c() -> c_uint = "bclk_site";
        fn set_body_site_c(site: c_uint) = "(void)(bclk_site = site)";
    }
    constants {
        MRNG_ROWS = MOVE_ROWS;
        MRNG_SLOT = sites::MOVE_SLOT_OFFSET;
        MRNG_DOMAIN = DOMAIN;
        MRNG_HEAD = sites::MOVE_HEAD_BYTES;
        MRNG_SITES = SITES;
        MRNG_KINDS = KINDS;
        MRNG_PLAYER = PLAYER;
        BCLK_RUNTIME_TAG = RUNTIME_TAG;
        BCLK_RUNTIME_MASK = RUNTIME_MASK;
        BCLK_VTABLE = character_base_class::global::VTABLE.rva;
        BCLK_ROWS = CLOCK_ROWS;
        BCLK_ENTRIES = ENTRIES;
        BCLK_CHARS = CHARS;
        BCLK_AMBIGUOUS = AMBIGUOUS;
        BCLK_PENDING = PENDING;
        BCLK_PENDING_TICKS = PENDING_TICKS;
    }
    layouts {
        type bclk_entry_t = Entry {
            id: id, over_tick: over_tick, motion: motion, used: used, start: start, whole: whole,
            observed: observed, carried: carried, seen: seen
        };
        type bclk_char_t = CharacterBody { character: character, used: used, npc: npc };
        type bclk_pending_t = Pending {
            character: character, motion: motion, used: used, tick: tick, start: start, whole: whole
        };
    }
}
