//! Keep the generator state and last error across normal return and unwind.
use x4::c::{c_uint, flag};
use x4::guard::{Flow, finally_flow};
use x4::image::IMAGE_SPAN;
use x4::os::{last_error, set_last_error};

use super::c_api::{self, SpawnScope};
use super::types::{
    CHAIN_FRAMES, CHAIN_KEPT, GenerateFn, SPAWN_SCOPE_WORDS, StationGenerateFn, StationLoadoutFn,
};

/// Room for C's spawn_rng_scope (the neighbour's record; spawn_rng_begin fills all of it).
#[repr(C, align(16))]
struct SpawnRoom([u64; SPAWN_SCOPE_WORDS]);

impl SpawnRoom {
    /// The room as C's `spawn_rng_scope *`.
    fn scope(&mut self) -> *mut SpawnScope {
        debug_assert!(c_api::spawn_scope_bytes() <= size_of::<Self>(), "spawn_rng_scope outgrew its room");
        (&raw mut self.0).cast::<SpawnScope>()
    }
}

/// The 9.00 RVA of `address` when it lies in X4's image (C's `a >= image && X4R(a) < 0x6fa9000`), else None.
fn image_rva(address: usize) -> Option<u32> {
    if address < c_api::image_base() {
        return None;
    }
    let rva = c_api::rva_of(address);
    (rva < IMAGE_SPAN as usize).then_some(rva as u32)
}

/// The first CHAIN_KEPT image frames above the call site `caller` into the spawn scope: which of the job
/// spawn's callers it was. Frames outside the image (ours) are passed over.
fn chain_note(scope: *mut SpawnScope, caller: usize) {
    let mut frames = [x4::c::Opaque::NULL; CHAIN_FRAMES];
    let n = usize::from(c_api::unwind_capture(&mut frames)).min(CHAIN_FRAMES);
    let mut kept: c_uint = 0;
    let mut past = false;
    for frame in &frames[..n] {
        if kept >= CHAIN_KEPT {
            break;
        }
        let address = frame.value();
        let Some(rva) = image_rva(address) else {
            continue;
        };
        if !past {
            past = address == caller;
            continue;
        }
        c_api::spawn_chain_set(scope, kept, rva);
        kept += 1;
    }
}

/// Open the spawn RNG scope for `state_ptr` / `caller`, preserving `GetLastError`.
fn open_scope(state_ptr: usize, caller: usize, spawn: *mut SpawnScope) {
    let error = last_error();
    c_api::spawn_begin(state_ptr, spawn);
    set_last_error(error);
    // The call site tells job, god and script spawns apart.
    c_api::spawn_site_set(spawn, image_rva(caller).map_or(0, u64::from));
    if c_api::spawn_active(spawn) {
        chain_note(spawn, caller);
    }
}

/// Run `body` inside an open spawn RNG scope, closing on both normal return and SEH unwind.
fn run_scoped(state_ptr: usize, caller: usize, body: impl FnOnce() -> usize) -> usize {
    let mut room = SpawnRoom([0; SPAWN_SCOPE_WORDS]);
    let spawn = room.scope();
    open_scope(state_ptr, caller, spawn);
    finally_flow(
        || Flow::Done(body()),
        |abnormal| {
            let error = last_error();
            c_api::spawn_end(spawn, flag(!abnormal));
            set_last_error(error);
        },
    )
}

/// Call the original once with the explicit generator state inside the spawn scope.
#[allow(clippy::too_many_arguments)]
pub fn generate(
    original: GenerateFn,
    caller: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: u8,
    f: usize,
    g: usize,
    h: c_uint,
    i: u8,
    j: u8,
) -> usize {
    // native_gate_spawn_rng: g is the caller's explicit generator state.
    run_scoped(g, caller, || original(a, b, c, d, e, f, g, h, i, j))
}

/// Call `StationGenerator::Generate` with its 8th argument (`h`) keying the thread's RNG word.
#[allow(clippy::too_many_arguments)]
pub fn station_generate(
    original: StationGenerateFn,
    caller: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: c_uint,
) -> usize {
    // native_gate_spawn_rng: h (arg 8) is the caller's explicit generator state.
    run_scoped(h, caller, || original(a, b, c, d, e, f, g, h, i, j))
}

/// Call `StationGenerator::ApplyLoadout` with its 5th argument (`e`) keying the thread's RNG word.
pub fn station_loadout(
    original: StationLoadoutFn,
    caller: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
) -> usize {
    // native_gate_spawn_rng: e (arg 5) is the caller's explicit generator state.
    run_scoped(e, caller, || original(a, b, c, d, e))
}

/// Read `*(usize *)(entry + 0x170)` safely and return `god + 8` (the GodEngine explicit RNG state), or 0.
fn god_state(entry: usize) -> usize {
    if entry == 0 {
        return 0;
    }
    let Some(slot) = entry.checked_add(0x170) else {
        return 0;
    };
    let mut bytes = [0u8; size_of::<usize>()];
    if !x4::guard::copy(&mut bytes, slot as *const u8) {
        return 0;
    }
    let god = usize::from_le_bytes(bytes);
    if god == 0 { 0 } else { god.checked_add(8).unwrap_or(0) }
}

/// Call `GodProductionEntry::Spawn` or `GodStationEntry::Spawn` keyed from `*(this + 0x170) + 8`.
pub fn god_spawn(
    original: StationLoadoutFn,
    caller: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
) -> usize {
    // native_gate_spawn_rng: station manager NPCs created after StationGenerator::Generate draw from TLS+0x318.
    run_scoped(god_state(a), caller, || original(a, b, c, d, e))
}
