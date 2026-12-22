//! What the C unit sees of death while C code still reads it (tools/dev/rust_shell.py), and the calls into
//! the C neighbours (registry, pilot_death, world identities, core/seed.h). The vtable entry's
//! compare-and-swap and X4's listener pin stay C.
use core::ffi::c_void;

use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::data::{
    linear_deceleration_controller, movement_controller_interface, ship, ship_extra_large, ship_large,
    ship_medium,
};
use x4::{Address, Row};

use super::state::STATE;
use super::types::{ACTOR_CAPACITY, DeathFn, EVENTS, EventCells};
use super::{listener_run, lua_export, pose_record, seed_mix, slots_install, status_write};

/// The address X4 calls through slot 8 of the ship vtables: the C shell's `death_listener` (gate.c compares
/// the entry with `(void *)death_listener`, so it is that one address in every use).
pub fn listener_hook() -> Address {
    listener_hook_c()
}

/// The address X4 calls through the wreck controller's pose entry: the C shell's `wreck_clock_pose`.
pub fn pose_hook() -> Address {
    pose_hook_c()
}

/// The vtable entry at 9.00 RVA `entry` from `expected` to `value` (kept C's death_swap_at).
pub fn swap_at(entry: u32, expected: Address, value: Address) -> bool {
    swap_at_c(entry, expected, value) != 0
}

/// X4's kill listener holds the pinned bytes (C's hash_ok in death_install: 180 bytes).
pub fn listener_pinned() -> bool {
    listener_pinned_c() != 0
}

/// The component in actor slot `slot` (0-based), NULL when empty (registry's actor_components).
pub fn actor_component(slot: u32) -> Address {
    actor_component_c(slot)
}

/// The runtime ID actor slot `slot` (0-based) was filled with (registry's actor_ids).
pub fn actor_id(slot: u32) -> u64 {
    actor_id_c(slot)
}

/// A slot ship's kill: its method and killer noted for the death lines (pilot_death; read only).
pub fn cause_note(this: Opaque, source: Opaque, reason: u32, killer: Opaque) {
    cause_note_c(this, source, reason, killer);
}

/// The portable key of the object with runtime ID `runtime` (0 for none; its class into `klass`).
pub fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// The session seed of one fixture kill (core/seed.h's actor_seed with stream 0 and detail 0).
pub fn actor_seed(domain: u64, tick: u64, actor: u32, call: u64) -> u64 {
    actor_seed_c(domain, tick, actor, call)
}

/// The gate runs a played session (C's gate_play_mode: the fixture's records are not kept).
pub fn play_mode() -> c_int {
    play_mode_c()
}

/// X4's main thread (C's main_thread).
pub fn main_thread() -> u32 {
    main_thread_c()
}

/// The status row into `out` (cleared first; built only when `ui`) passed through C's srow_done, as the Lua
/// method does.
pub fn status_done(out: &mut [u8], ui: bool, build: impl FnOnce(&mut Row<'_>) -> c_int) -> c_int {
    out[0] = 0;
    let answer = if ui {
        let mut row = Row::begin(out);
        build(&mut row)
    } else {
        0
    };
    srow_done_c(out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// C's death_execute with a test's listener, record and word.
#[allow(clippy::too_many_arguments)]
fn execute_c(
    original: Option<DeathFn>,
    event: *mut EventCells,
    rng: *mut u64,
    this: Opaque,
    source: Opaque,
    time: f64,
    reason: c_uint,
    killer: Opaque,
) {
    let event = x4::c::refer(event.cast_const()).expect("death_execute: record");
    let original = original.expect("death_execute: original");
    listener_run::execute(original, event, Word::from_c(rng), this, source, time, reason, killer);
}

x4::c_api! {
    module "determinism/random/death" prefix x4death;
    state {
        death_calls: u64 = STATE.calls;
        death_failures: u64 = STATE.failures;
        death_dropped: u64 = STATE.dropped;
        death_installed: c_int = STATE.installed;
        death_restored: c_int = STATE.restored;
        death_seeded: c_int = STATE.seeded;
        death_owned_slots: c_uint = STATE.owned_slots;
        death_all: Volatile<c_long> = STATE.all;
    }
    functions {
        fn death_listener(this: Opaque, source: Opaque, time: f64, reason: c_uint, killer: Opaque) =
            listener_run::listener(this, source, time, reason, killer);
        fn death_execute(original: Option<extern "C" fn(Opaque, Opaque, f64, c_uint, Opaque)>,
            e: *mut EventCells, rng: *mut u64, this: Opaque, source: Opaque, time: f64, reason: c_uint,
            killer: Opaque) =
            execute_c(original, e, rng, this, source, time, reason, killer);
        fn death_swap(expected: *mut c_void, value: *mut c_void) -> c_int =
            x4::c::flag(slots_install::small_swap(Address::new(expected as usize), Address::new(value as usize)));
        fn death_install_slots() -> c_int = x4::c::flag(slots_install::install_slots());
        fn death_install(seed: c_int) -> c_int = x4::c::flag(slots_install::install(seed));
        fn death_restore() = slots_install::restore();
        fn death_all_arm() -> c_int = x4::c::flag(slots_install::all_arm());
        fn death_all_owned() -> c_int = x4::c::flag(slots_install::all_owned());
        fn death_all_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::all_status_write);
        fn death_all_seed(tick: u64, key: u64, reason: c_uint) -> u64 = seed_mix::all_seed(tick, key, reason);
        fn death_all_row(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            status_write::all_row_write(index, &mut Row::begin_c(out, capacity));
        fn wreck_clock_row(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            status_write::wreck_row_write(index, &mut Row::begin_c(out, capacity));
        fn wreck_clock_pose(this: Opaque, out: Opaque, time: f64, flag: u64) -> u64 =
            pose_record::pose(this, out, time, flag);
        fn wreck_clock_arm(first: u64, last: u64) -> c_int = x4::c::flag(pose_record::arm(first, last));
    }
    lua {
        lua_death = lua_export::death;
        lua_death_clear = lua_export::death_clear;
        lua_death_all = lua_export::death_all;
        lua_wreck_clock = lua_export::wreck_clock;
        lua_wreck_clock_row = lua_export::wreck_clock_row;
        lua_death_all_row = lua_export::death_all_row;
        lua_death_all_status = lua_export::death_all_status;
    }
    imports {
        fn listener_hook_c() -> Address = "(unsigned char *)(void *)death_listener";
        fn pose_hook_c() -> Address = "(unsigned char *)(void *)wreck_clock_pose";
        fn swap_at_c(entry: c_uint, expected: Address, value: Address) -> c_int =
            "death_swap_at(entry, expected, value)";
        fn listener_pinned_c() -> c_int =
            "hash_ok(X4P(DEATH_LISTENER), 180, \"acf5deebe3cd68de95084938ccf71d601f4c5f1d1f18b2ecf4826ee85d43a99e\")";
        fn actor_component_c(slot: c_uint) -> Address = "actor_components[slot]";
        fn actor_id_c(slot: c_uint) -> u64 = "actor_ids[slot]";
        fn cause_note_c(this: Opaque, source: Opaque, reason: c_uint, killer: Opaque) =
            "pdeath_cause_note(this, source, reason, killer)";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 =
            "world_identity_key(runtime, klass)";
        fn actor_seed_c(domain: u64, tick: u64, actor: c_uint, call: u64) -> u64 =
            "actor_seed(domain, tick, actor, 0, call, 0)";
        fn play_mode_c() -> c_int = "gate_play_mode";
        fn main_thread_c() -> u32 = "main_thread";
        fn srow_done_c(out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(\"death_all_status\", out, capacity, answer)";
    }
    constants {
        DEATH_ENTRY = ship::proposed::site::VTABLE_KILL_LISTENER_SLOT.rva;
        DEATH_XL_ENTRY = ship_extra_large::proposed::site::XL_VTABLE_KILL_LISTENER_SLOT.rva;
        DEATH_M_ENTRY =
            ship_medium::global::VTABLE.rva + ship::slot::VTABLE_KILL_LISTENER_OFFSET.offset() as u32;
        DEATH_L_ENTRY =
            ship_large::global::VTABLE.rva + ship::slot::VTABLE_KILL_LISTENER_OFFSET.offset() as u32;
        DEATH_LISTENER = ship::proposed::function::ON_KILL_EVENT.rva;
        WRECK_CLOCK_SLOT = linear_deceleration_controller::global::VTABLE.rva
            + movement_controller_interface::slot::POSE.offset() as u32;
        WRECK_CLOCK_POSE =
            linear_deceleration_controller::proposed::function::POSE_AT_TIME_DECELERATING_E27580.rva;
        DEATH_EVENTS = EVENTS;
        ACTOR_CAPACITY = ACTOR_CAPACITY;
    }
    layouts {
        type death_event = EventCells { tick: tick, call: call, time: time, before: before, after: after,
            actor: actor, reason: reason };
    }
    c_includes {
        "determinism/random/death/c_kept.h";
    }
}
