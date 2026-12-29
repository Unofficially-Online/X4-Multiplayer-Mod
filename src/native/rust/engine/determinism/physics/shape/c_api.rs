//! What the C unit sees of shape while C code still reads it (gate.c, the thunk recipe, the join's shape
//! hold, creation_rng, the tests), the hook X4 calls through thunk slot 384, and what the module asks of its
//! C neighbours.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::too_many_arguments)]
use x4::Address;
use x4::c::*;
use x4::data::body;

use super::state::STATE;
use super::types::*;
use super::{dock_bind, entry_patch, lifetimes_observe, lua_export, roles_resolve, update_key};

/// C's SHAPE_RECORDS by its C name (an array length).
const SHAPE_RECORDS: usize = RECORDS;
/// C's SHAPE_EXTRA_ROLES by its C name (an array length).
const SHAPE_EXTRA_ROLES: usize = EXTRA_ROLES;
/// C's SHAPE_LIFETIMES by its C name (an array length).
const SHAPE_LIFETIMES: usize = LIFETIMES;

/// The component in actor slot `slot` (0-based), NULL when empty (registry's actor_components).
pub fn actor_component(slot: u32) -> Address {
    actor_component_c(slot)
}

/// The runtime ID actor slot `slot` (0-based) was filled with (registry's actor_ids).
pub fn actor_id(slot: u32) -> u64 {
    actor_id_c(slot)
}

/// Actor `actor` (1-based) is a dock of the docking fixture (registry).
pub fn actor_is_dock(actor: u32) -> bool {
    actor_is_dock_c(actor) != 0
}

/// Actor `actor` (1-based) is a fixture ship (registry).
pub fn actor_is_ship(actor: u32) -> bool {
    actor_is_ship_c(actor) != 0
}

/// The session seed of one keyed update (core/seed.h's actor_seed: stream = the record, detail 0).
pub fn actor_seed(domain: u64, tick: u64, actor: u32, which: u32, calls: u64) -> u64 {
    actor_seed_c(domain, tick, actor, which, calls)
}

/// The game time of one gate step (core/tick.h).
pub fn step_dt() -> f64 {
    step_dt_c()
}

/// The gate runs a played session (C's gate_play_mode: no lifetime rows).
pub fn play_mode() -> bool {
    play_mode_c() != 0
}

/// The session is the two-player pair the docking fixture needs (core/wire's wire_pair).
pub fn wire_pair() -> bool {
    wire_pair_c() != 0
}

/// C's shape_execute with a test's update, sample and word.
fn execute_c(
    original: Option<extern "C" fn(Opaque, u8)>,
    s: *mut Sample,
    actor: c_uint,
    which: c_uint,
    rng: *mut u64,
    record: Opaque,
    holder: Address,
    time: f64,
    flag: u8,
) {
    let sample = refer(s.cast::<SampleCells>().cast_const()).expect("shape_execute: sample");
    update_key::execute(
        original.expect("shape_execute: original"),
        sample,
        actor,
        which,
        Word::from_c(rng),
        record,
        holder,
        time,
        flag,
    );
}

/// C's shape_extra_role: 1 and `*which` set when the record has a role.
fn extra_role_c(dock: c_uint, record: Address, which: *mut c_uint) -> c_int {
    match roles_resolve::extra_role(dock, record) {
        Some(found) => {
            if let Some(out) = Word::from_c(which) {
                out.set(found);
            }
            1
        }
        None => 0,
    }
}

/// C's shape_lifetime_observe: the new row in the ring, NULL for none.
fn lifetime_observe_c(actor: c_uint, which: c_uint, record: Opaque, holder: Opaque) -> *mut Lifetime {
    let row = lifetimes_observe::lifetime_observe(
        actor,
        which,
        Address::new(record.value()),
        Address::new(holder.value()),
    );
    match row {
        Some(i) => STATE.lifetimes.as_ptr().cast::<Lifetime>().wrapping_add(i),
        None => core::ptr::null_mut(),
    }
}

x4::c_api! {
    module "determinism/physics/shape" prefix x4shape;
    state {
        shape_samples: [[Sample; SHAPE_RECORDS]; ACTOR_CAPACITY] = STATE.samples;
        shape_initialized: [[HolderKey; SHAPE_RECORDS]; ACTOR_CAPACITY] = STATE.initialized;
        shape_extra: [[ExtraIdentity; SHAPE_EXTRA_ROLES]; 2] = STATE.extra;
        shape_extra_registered: c_uint = STATE.extra_registered;
        shape_extra_replaced: c_uint = STATE.extra_replaced;
        shape_dock_objects: [*mut u8; 2] = STATE.dock_objects;
        shape_dock_anchors: [*mut u8; 2] = STATE.dock_anchors;
        shape_dock_ids: [u64; 2] = STATE.dock_ids;
        shape_dock_anchor_ids: [u64; 2] = STATE.dock_anchor_ids;
        shape_docking: c_int = STATE.docking;
        shape_dock_full: c_int = STATE.dock_full;
        shape_dock_registered: c_uint = STATE.dock_registered;
        shape_installed: c_int = STATE.installed;
        shape_restored: c_int = STATE.restored;
        shape_seeded: c_int = STATE.seeded;
        shape_initial: c_int = STATE.initial;
        shape_inits: c_uint = STATE.inits;
        shape_original_word: u64 = STATE.original_word;
        shape_patched_word: u64 = STATE.patched_word;
        shape_calls: u64 = STATE.calls;
        shape_failures: u64 = STATE.failures;
        shape_forced_refreshes: u64 = STATE.forced_refreshes;
        shape_identities: [[Identity; SHAPE_RECORDS]; ACTOR_CAPACITY] = STATE.identities;
        shape_lifetimes: [Lifetime; SHAPE_LIFETIMES] = STATE.lifetimes;
        shape_lifetime_count: c_uint = STATE.lifetime_count;
        shape_lifetime_dropped: u64 = STATE.lifetime_dropped;
        shape_lifetime_calls: u64 = STATE.lifetime_calls;
    }
    functions {
        #[hook] fn shape_move(record: Opaque, flag: u8) = update_key::move_apply(record, flag);
        fn shape_execute(original: Option<extern "C" fn(Opaque, u8)>, s: *mut Sample, actor: c_uint,
            which: c_uint, rng: *mut u64, record: Opaque, holder: Address, time: f64, flag: u8) =
            execute_c(original, s, actor, which, rng, record, holder, time, flag);
        fn shape_swap(expected: u64, value: u64) -> c_int = flag(entry_patch::swap(expected, value));
        fn shape_install(seed: c_int, initial: c_int, docking: c_int, full: c_int) -> c_int =
            flag(entry_patch::install(seed, initial, docking, full));
        fn shape_restore() = entry_patch::restore();
        fn shape_bind_dock(slot: c_uint, anchor: Address, object: Address) -> c_int =
            flag(dock_bind::dock_bind(slot, anchor, object));
        fn shape_extra_role(dock: c_uint, record: Address, which: *mut c_uint) -> c_int =
            extra_role_c(dock, record, which);
        fn shape_lifetime_observe(actor: c_uint, which: c_uint, record: Opaque, holder: Opaque)
            -> *mut Lifetime = lifetime_observe_c(actor, which, record, holder);
    }
    lua {
        lua_shape = lua_export::shape;
        lua_register_dock_collider = lua_export::register_dock_collider;
        lua_shape_lifetime = lua_export::shape_lifetime;
        lua_shape_lifetime_clear = lua_export::shape_lifetime_clear;
    }
    imports {
        fn actor_component_c(slot: c_uint) -> Address = "actor_components[slot]";
        fn actor_id_c(slot: c_uint) -> u64 = "actor_ids[slot]";
        fn actor_is_dock_c(actor: c_uint) -> c_int = "actor_is_dock(actor)";
        fn actor_is_ship_c(actor: c_uint) -> c_int = "actor_is_ship(actor)";
        fn actor_seed_c(domain: u64, tick: u64, actor: c_uint, which: c_uint, calls: u64) -> u64 =
            "actor_seed(domain, tick, actor, which, calls, 0)";
        fn step_dt_c() -> f64 = "gate_step_dt()";
        fn play_mode_c() -> c_int = "gate_play_mode";
        fn wire_pair_c() -> c_int = "wire_pair()";
        // The alignment in determinism/attention/region_camera/shape.h, for perf/shape_due.rs.
        fn align_count_c() -> i64 = "rc_shape_count";
        fn align_first_c(key: u64) -> c_int = "rc_shape_key_first(key)";
        fn align_key_c(runtime: u64, owner: Address, holder: Address) -> u64 =
            "({ unsigned rc_class; const uint64_t rc_key = runtime ? world_identity_key(runtime, &rc_class) : 0; rc_key ? rc_shape_record_key(rc_key, owner, holder) : 0; })";
        fn align_known_c(key: u64) -> c_int =
            "({ unsigned rc_at = (unsigned)(lockstep_mix(key) & (RC_SHAPE_KEYS - 1u)), rc_left = RC_SHAPE_KEYS / 2u; while (rc_left && rc_shape_keys[rc_at] && (uint64_t)rc_shape_keys[rc_at] != key) { rc_at = (rc_at + 1u) & (RC_SHAPE_KEYS - 1u); rc_left--; } rc_left && (uint64_t)rc_shape_keys[rc_at] == key; })";
        fn align_lift_c(owner: Address, runtime: u64) -> c_int =
            "pflift_shape_count && pflift_shape_match(owner, runtime)";
    }
    constants {
        SHAPE_ENTRY = body::proposed::pin::UPDATE_SHAPE_HEAD.rva;
        SHAPE_EXTRA_ROLES = EXTRA_ROLES;
        SHAPE_RECORDS = RECORDS;
        SHAPE_LIFETIMES = LIFETIMES;
    }
    layouts {
        type shape_sample = Sample {
            tick: tick, calls: calls, total_calls: total_calls, time: time, due_before: due_before,
            due_after: due_after, native_due_after: native_due_after, rng_before: rng_before,
            rng_after: rng_after, init_total: init_total, last_init: last_init, flag: flag,
            initialized: initialized, forced: forced
        };
        type shape_holder_key = HolderKey { holder: holder, id: id };
        type shape_extra_identity = ExtraIdentity { record: record, body_id: body_id, replaced: replaced };
        type shape_identity = Identity {
            record: record, holder: holder, body_id: body_id, present: present, holder_id: holder_id
        };
        type shape_lifetime = Lifetime {
            tick: tick, ordinal: ordinal, due_before: due_before, actor: actor, which: which, seen: seen,
            initialized: initialized, before: before, after: after
        };
    }
}
