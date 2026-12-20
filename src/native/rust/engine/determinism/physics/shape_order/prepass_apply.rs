//! The pre-pass of a step repeated until no request waits, so every request made before a step is applied in that
//! step on every client ('wait' and 'sync'); the session's first step also syncs every body to its owner's pose
//! (C: sorder_pending, sorder_scene_first, sorder_prepass_with).
use x4::Address;
use x4::c::Opaque;
use x4::data::physics_scene::proposed::{SYNC_BODIES, SYSTEM};
use x4::data::physics_system::proposed::{
    MESH_REQUESTS_COUNT, MESH_REQUESTS_ROOT, SHAPE_REQUESTS_COUNT, SHAPE_REQUESTS_ROOT,
};
use x4::os::{performance_counter, performance_frequency};

use super::c_api::{self, created};
use super::state::STATE;
use super::types::{MICROS, SCENES, SPIN_PASSES, WAIT};
use super::{fail, live};

/// Requests still waiting for a file in the system's two maps: 1 some, 0 none, -1 unreadable; `count` gets their
/// number when readable (C's sorder_pending).
pub fn pending(system: Address, count: &mut u64) -> i32 {
    let root_shape = created::<usize>(system.offset(SHAPE_REQUESTS_ROOT));
    let root_mesh = root_shape.and_then(|_| created::<usize>(system.offset(MESH_REQUESTS_ROOT)));
    let count_shape = root_mesh.and_then(|_| created::<u64>(system.offset(SHAPE_REQUESTS_COUNT)));
    let count_mesh = count_shape.and_then(|_| created::<u64>(system.offset(MESH_REQUESTS_COUNT)));
    let (Some(root_shape), Some(root_mesh), Some(count_shape), Some(count_mesh)) =
        (root_shape, root_mesh, count_shape, count_mesh)
    else {
        return -1;
    };
    *count = count_shape.wrapping_add(count_mesh);
    i32::from(root_shape != 0 || root_mesh != 0)
}

/// The session's first admitted step: the scene's write-back syncs every body to its owner; not a hot joiner's
/// first step (its present clients made theirs at their own first tick). True when set now (sorder_scene_first).
pub fn sync_first(scene: Address) -> bool {
    let scenes = &STATE.scenes;
    let issued = c_api::stats_issued();
    if !scenes.sync_tick_set.is_set() {
        scenes.sync_tick_set.set(true);
        scenes.sync_tick.set(issued);
    }
    if issued != scenes.sync_tick.get() || c_api::join_tick_base() != 0 {
        return false;
    }
    let count = scenes.count.get() as usize;
    if scenes.seen.load()[..count].iter().any(|seen| seen.value() == scene.value()) {
        return false;
    }
    if count >= SCENES {
        return false;
    }
    scenes.seen.set_at(count, Opaque::of_value(scene.value()));
    scenes.count.set(count as u32 + 1);
    scene.offset(SYNC_BODIES).store_plain::<u8>(1);
    scenes.syncs.bump();
    true
}

/// After X4's pre-pass (`original`, called first and again for every repeat): repeat it while requests wait,
/// up to `timeout_ms`, unless downgraded to async `PLACE` in a solo bubble (C's sorder_prepass_with).
pub fn repeat_prepass(mut original: impl FnMut(), scene: Address, timeout_ms: u32) {
    original();
    if super::active_mode() < WAIT || !live() {
        return;
    }
    if !scene.is_null() {
        sync_first(scene);
    }
    let system = created::<usize>(scene.offset(SYSTEM)).map(Address::new);
    let Some(system) = system.filter(|s| !s.is_null()) else {
        fail(c"scene");
        return;
    };
    let mut count = 0u64;
    let mut waiting = pending(system, &mut count);
    if waiting < 0 {
        fail(c"request_maps");
        return;
    }
    if waiting == 0 {
        return;
    }
    let start = performance_counter();
    let frequency = performance_frequency();
    let (mut passes, mut us) = (0u64, 0u64);
    STATE.counts.last_pending.set(count);
    while waiting > 0 {
        let now = performance_counter();
        us = if frequency != 0 { ((now - start) * MICROS / frequency) as u64 } else { 0 };
        if us > u64::from(timeout_ms) * 1000 {
            fail(c"load_timeout");
            break;
        }
        x4::thread::sleep(if passes < SPIN_PASSES { 0 } else { 1 });
        original();
        passes += 1;
        waiting = pending(system, &mut count);
    }
    if waiting < 0 {
        fail(c"request_maps");
    }
    count_wait(passes, us);
}

/// One wait counted with its passes and time.
fn count_wait(passes: u64, us: u64) {
    let counts = &STATE.counts;
    counts.waits.bump();
    counts.wait_passes.set(counts.wait_passes.get().wrapping_add(passes));
    counts.wait_us.set(counts.wait_us.get().wrapping_add(us));
    if us > counts.wait_max_us.get() {
        counts.wait_max_us.set(us);
    }
}
