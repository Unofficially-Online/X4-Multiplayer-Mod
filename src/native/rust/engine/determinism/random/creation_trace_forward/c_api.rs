//! C entry and imports for the ship generator, its spawn scope and the stack walk.
use x4::Address;
use x4::c::{Opaque, c_int, c_uint};

use super::types::{
    CHAIN_FRAMES, THUNK_FIRST, THUNK_GOD_PROD, THUNK_GOD_STATION, THUNK_STATION, THUNK_STATION_LOADOUT,
};
use super::{forward_run, scoped_run};

// ---- The entries X4 calls (x4/thunk_emit.h takes their addresses under the C names: c_kept_hook.h) ----

x4::return_address_hook!(x4ctf_creation_generate, forward_run::generate, 10);
x4::return_address_hook!(x4ctf_creation_station_generate, forward_run::station_generate, 10);
x4::return_address_hook!(x4ctf_creation_station_loadout, forward_run::station_loadout, 5);
x4::return_address_hook!(x4ctf_creation_god_prod_spawn, forward_run::god_prod_spawn, 5);
x4::return_address_hook!(x4ctf_creation_god_station_spawn, forward_run::god_station_spawn, 5);

// ---- The C neighbours ----

/// Opens the spawn RNG scope on X4's generator state `state` into `scope` (spawn_rng_begin fills it).
pub fn spawn_begin(state: usize, scope: *mut SpawnScope) {
    spawn_begin_c(state, scope);
}

/// The spawn RNG scope keys this Generate (its `active`).
pub fn spawn_active(scope: *mut SpawnScope) -> bool {
    spawn_active_c(scope) != 0
}

/// The call site's 9.00 RVA into the spawn scope (its `site`; 0 outside the image).
pub fn spawn_site_set(scope: *mut SpawnScope, site: u64) {
    spawn_site_set_c(scope, site);
}

/// Image frame `k` above the call site into the spawn scope (its `chain[k]`).
pub fn spawn_chain_set(scope: *mut SpawnScope, k: u32, rva: u32) {
    spawn_chain_set_c(scope, k, rva);
}

/// Closes the spawn RNG scope, `normal` 0 when X4's original unwound (spawn_rng_end).
pub fn spawn_end(scope: *mut SpawnScope, normal: c_int) {
    spawn_end_c(scope, normal);
}

/// The bytes of C's spawn_rng_scope.
pub fn spawn_scope_bytes() -> usize {
    spawn_scope_bytes_c()
}

/// The return addresses of this thread's stack, innermost first (the gate's walk, x4/unwind.h); how many.
pub fn unwind_capture(frames: &mut [Opaque; CHAIN_FRAMES]) -> u16 {
    unwind_capture_c(frames.as_mut_ptr())
}

/// The code at byte `offset` of the thunk page (a creation slot: X4's moved entry bytes and the jump back).
pub fn thunk_slot(offset: u32) -> Address {
    thunk_slot_c(offset)
}

/// The image's base (C's `(uintptr_t)image`).
pub fn image_base() -> usize {
    image_base_c()
}

/// The 9.00 RVA of `address` in this image (C's X4R; meaningful only inside the image).
pub fn rva_of(address: usize) -> usize {
    rva_of_c(address)
}

x4::c_api! {
    module "determinism/random/creation_trace_forward" prefix x4ctf;
    functions {
        fn creation_generate_execute(
            original: Option<
                extern "C" fn(usize, usize, usize, usize, u8, usize, usize, c_uint, u8, u8) -> usize>,
            caller: usize, a: usize, b: usize, c: usize, d: usize, e: u8, f: usize, g: usize, h: c_uint,
            i: u8, j: u8) -> usize =
            scoped_run::generate(original.expect("creation_generate_execute: original"), caller, a, b, c, d,
                e, f, g, h, i, j);
        fn creation_station_generate_execute(
            original: Option<
                extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, c_uint) -> usize>,
            caller: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize,
            i: usize, j: c_uint) -> usize =
            scoped_run::station_generate(original.expect("creation_station_generate_execute: original"),
                caller, a, b, c, d, e, f, g, h, i, j);
        fn creation_station_loadout_execute(
            original: Option<extern "C" fn(usize, usize, usize, usize, usize) -> usize>,
            caller: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize =
            scoped_run::station_loadout(original.expect("creation_station_loadout_execute: original"),
                caller, a, b, c, d, e);
        fn creation_god_spawn_execute(
            original: Option<extern "C" fn(usize, usize, usize, usize, usize) -> usize>,
            caller: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize =
            scoped_run::god_spawn(original.expect("creation_god_spawn_execute: original"),
                caller, a, b, c, d, e);
    }
    imports {
        fn spawn_begin_c(state: usize, scope: *mut SpawnScope) = "spawn_rng_begin(state, scope)";
        fn spawn_active_c(scope: *mut SpawnScope) -> c_int = "scope->active != 0";
        fn spawn_site_set_c(scope: *mut SpawnScope, site: u64) = "scope->site = site";
        fn spawn_chain_set_c(scope: *mut SpawnScope, k: c_uint, rva: u32) = "scope->chain[k] = rva";
        fn spawn_end_c(scope: *mut SpawnScope, normal: c_int) = "spawn_rng_end(scope, normal)";
        fn spawn_scope_bytes_c() -> usize = "sizeof(spawn_rng_scope)";
        fn unwind_capture_c(frames: *mut Opaque) -> u16 = "unwind_capture(0, 16, frames, NULL)";
        fn thunk_slot_c(offset: c_uint) -> Address = "thunk + offset";
        fn image_base_c() -> usize = "(uintptr_t)image";
        fn rva_of_c(address: usize) -> usize = "X4R(address)";
    }
    constants {
        CREATION_THUNK_FIRST = THUNK_FIRST;
        CREATION_THUNK_STATION = THUNK_STATION;
        CREATION_THUNK_STATION_LOADOUT = THUNK_STATION_LOADOUT;
        CREATION_THUNK_GOD_PROD = THUNK_GOD_PROD;
        CREATION_THUNK_GOD_STATION = THUNK_GOD_STATION;
    }
    c_includes {
        "determinism/random/creation_trace_forward/c_shared.h";
        "determinism/random/creation_trace_forward/c_kept_hook.h";
    }
    opaque {
        type spawn_rng_scope = SpawnScope;
    }
}
