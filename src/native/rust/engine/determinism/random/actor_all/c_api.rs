//! What the C unit sees of actor all while C code still reads it (tools/dev/rust_shell.py).
use x4::c::{LargeInteger, Opaque, Volatile, Word, c_char, c_int, c_uint, void as c_void};
use crate::win_ffi::c_long;
use x4::data::navigation_agent;
use x4::{Address, Row};

use super::types::{self, ORDINALS, PROBES, ROW_RING, SHARDS, STEP_CAP, ScopeRow, Shard, field, path};
use super::{
    frames_count, identity_find, lua_export, ordinals_count, session_arm, state::STATE, status_write,
    steps_count, updates_set,
};

/// World identity's class "none".
pub fn world_key_none() -> u32 {
    world_key_none_c()
}

/// World identity's class "created".
pub fn world_key_created() -> u32 {
    world_key_created_c()
}

/// The neighbour's identity key of a runtime ID (world_identity.h); writes the class.
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// World identities are installed.
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// The session seed of one draw (core/seed_core.h).
pub fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, actor, stream, ordinal, detail)
}

/// The session mixer (core/seed_core.h).
pub fn lockstep_mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The agent RNG module is installed (determinism/navigation/agent.h).
pub fn agent_installed() -> bool {
    agent_installed_c() != 0
}

/// The agent RNG module is seeded.
pub fn agent_seeded() -> bool {
    agent_seeded_c() != 0
}

/// The ship RNG module is installed (determinism/random/ship.h).
pub fn ship_installed() -> bool {
    ship_installed_c() != 0
}

/// The ship RNG module is seeded.
pub fn ship_seeded() -> bool {
    ship_seeded_c() != 0
}

/// path_parallel's lean mode (0 off, 1 hints, 2 hints checked).
pub fn lean_mode() -> c_int {
    lean_mode_c()
}

/// Count a lean hint that the check found wrong (path_parallel's counter).
pub fn lean_hint_bad_bump() {
    lean_hint_bad_bump_c();
}

/// This thread's open agent scopes (C-shared thread-local).
pub fn agent_depth() -> u32 {
    agent_depth_c()
}

/// Set this thread's open agent scopes.
pub fn set_agent_depth(depth: u32) {
    set_agent_depth_c(depth);
}

/// The agent the next update's hint is for (C-shared thread-local).
pub fn hint_agent() -> Opaque {
    hint_agent_c()
}

/// The hint's portable ID.
pub fn hint_id() -> u64 {
    hint_id_c()
}

/// The hint's class.
pub fn hint_klass() -> u32 {
    hint_klass_c()
}

x4::c_api! {
    module "determinism/random/actor_all" prefix x4aall;
    state {
        actor_all_shards: [Shard; 64] = STATE.shards;
        actor_all_armed: Volatile<c_long> = STATE.armed;
        actor_all_failures: Volatile<i64> = STATE.failures;
        actor_all_ship_depth: c_uint = STATE.ship_depth;
        actor_all_total: [[u64; 11]; 5] = STATE.total;
        actor_all_frame_delta: [[u64; 11]; 5] = STATE.frame_delta;
        actor_all_frame_tick: u64 = STATE.frame_tick;
        actor_all_frames: u64 = STATE.frames;
        actor_all_table_full: u64 = STATE.table_full;
        actor_all_epoch_tick: u64 = STATE.epoch_tick;
        actor_all_tsc0: u64 = STATE.tsc0;
        actor_all_qpc0: LargeInteger = STATE.qpc0;
        actor_all_ring: [ScopeRow; 16384] = STATE.ring;
        actor_all_rows: Volatile<i64> = STATE.rows;
        actor_all_rows_armed: Volatile<c_long> = STATE.rows_armed;
        actor_all_domains: [u64; 5] = STATE.domains;
    }
    functions {
        fn actor_all_ship_execute(original: Option<extern "C" fn(Opaque)>, actor: Opaque, rng: *mut u64) =
            updates_set::ship_execute(original.expect("ship Move"), actor, Word::from_c(rng));
        fn actor_all_agent_execute(
            original: Option<extern "C" fn(Opaque, Opaque, f32, f64, u8)>,
            actor: Opaque,
            commands: Opaque,
            dt: f32,
            time: f64,
            cheap: u8,
            rng: *mut u64
        ) = updates_set::agent_execute(original.expect("agent update"), actor, commands, dt, time, cheap, Word::from_c(rng));
        fn actor_all_flight_execute(
            original: Option<extern "C" fn(Opaque, Opaque, f32, f64, u8, u8)>,
            actor: Opaque,
            slot: Opaque,
            dt: f32,
            time: f64,
            cheap: u8,
            player: u8,
            rng: *mut u64
        ) = updates_set::flight_execute(
            original.expect("steering update"), actor, slot, dt, time, cheap, player, Word::from_c(rng));
        fn actor_all_nav_execute(original: Option<extern "C" fn(Opaque, f64)>, actor: Opaque, time: f64, rng: *mut u64) =
            updates_set::nav_execute(original.expect("navigation upkeep"), actor, time, Word::from_c(rng));
        fn actor_all_weapon_execute(original: Option<extern "C" fn(Opaque)>, actor: Opaque, rng: *mut u64) =
            updates_set::weapon_execute(original.expect("weapon Move"), actor, Word::from_c(rng));
        fn actor_all_on() -> c_int = x4::c::flag(frames_count::armed());
        fn actor_all_frame(tick: u64) = frames_count::frame_count(tick);
        fn actor_all_steps(from: u64, to: u64) -> u32 = steps_count::steps_count(from, to);
        fn actor_all_tls_rng() -> *mut u64 = x4::tls::random_word_address().as_c().cast::<u64>();
        fn actor_all_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int = x4::c::flag(
            // C: NULL source -> 0; a NULL dest with bytes > 0 faults inside the __try copy -> 0.
            !source.is_null()
                && (bytes == 0 || !dest.is_null())
                && identity_find::guarded_read(Address::new(source as usize), x4::c::slice_mut(dest.cast::<u8>(), bytes)));
        fn actor_all_identity(object: *const u8, klass: *mut c_uint) -> u64 = {
            // C writes *klass first, unchecked: a NULL klass faults before any read.
            assert!(!klass.is_null(), "klass");
            let mut found = 0u32;
            let id = identity_find::identity_find(Address::new(object as usize), &mut found);
            x4::c::put(klass, found);
            id
        };
        fn actor_all_ordinal(path: c_uint, id: u64) -> u64 = ordinals_count::ordinal_count(path as usize, id);
        fn actor_all_ns(ticks: u64, calls: u64) -> u64 = status_write::cost_ns(ticks, calls);
        fn actor_all_arm() -> c_int = x4::c::flag(session_arm::arm());
        fn actor_all_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::row_write(index, &mut row)
        };
        fn actor_all_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
    }
    lua {
        lua_actor_rng_all = lua_export::actor_rng_all;
        lua_actor_rng_rows = lua_export::actor_rng_rows;
        lua_actor_rng_row = lua_export::actor_rng_row;
        lua_actor_rng_all_status = lua_export::actor_rng_all_status;
    }
    imports {
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none_c() -> c_uint = "WORLD_KEY_NONE";
        fn world_key_created_c() -> c_uint = "WORLD_KEY_CREATED";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn lockstep_seed_c(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn agent_installed_c() -> c_int = "agent_installed";
        fn agent_seeded_c() -> c_int = "agent_seeded";
        fn ship_installed_c() -> c_int = "ship_installed";
        fn ship_seeded_c() -> c_int = "ship_seeded";
        fn lean_mode_c() -> c_int = "lean_mode";
        fn lean_hint_bad_bump_c() = "(void)InterlockedIncrement64(&lean_hint_bad)";
        fn agent_depth_c() -> c_uint = "actor_all_agent_depth";
        fn set_agent_depth_c(depth: c_uint) = "(void)(actor_all_agent_depth = depth)";
        fn hint_agent_c() -> Opaque = "(void *)actor_all_hint_agent";
        fn hint_id_c() -> u64 = "actor_all_hint_id";
        fn hint_klass_c() -> c_uint = "actor_all_hint_klass";
    }
    constants {
        ACTOR_ALL_SHARDS = SHARDS;
        ACTOR_ALL_ORDINALS = ORDINALS;
        ACTOR_ALL_PROBES = PROBES;
        ACTOR_ALL_STEP_CAP = STEP_CAP;
        ACTOR_ALL_TIMED_MASK = types::TIMED_MASK;
        ACTOR_ALL_ROW_RING = ROW_RING;
        ACTOR_ALL_AGENT_OBJECT = navigation_agent::COMPONENT;
        ACTOR_ALL_SHIP = path::SHIP;
        ACTOR_ALL_AGENT = path::AGENT;
        ACTOR_ALL_FLIGHT = path::FLIGHT;
        ACTOR_ALL_NAV = path::NAV;
        ACTOR_ALL_WEAPON = path::WEAPON;
        ACTOR_ALL_PATHS = path::PATHS;
        AA_KEYED = field::KEYED;
        AA_NESTED = field::NESTED;
        AA_UNMAPPED = field::UNMAPPED;
        AA_CREATED = field::CREATED;
        AA_DRAWN = field::DRAWN;
        AA_DRAWS = field::DRAWS;
        AA_UNKNOWN = field::UNKNOWN;
        AA_KEYSET = field::KEYSET;
        AA_DRAWSET = field::DRAWSET;
        AA_TIMED = field::TIMED;
        AA_TICKS = field::TICKS;
        AA_FIELDS = field::FIELDS;
    }
    layouts {
        type actor_all_shard = Shard { v: v };
        type actor_all_slot = types::Slot { id: id, path: path, count: count, epoch: epoch };
        type actor_all_row_t = ScopeRow { tick: tick, id: id, path: path, draws: draws };
    }
}
