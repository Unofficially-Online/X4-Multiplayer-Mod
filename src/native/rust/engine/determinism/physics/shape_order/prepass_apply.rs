//! The pre-pass of a step repeated until X4's loader is through with every file a request waits for, so every
//! request made before a step is applied in that step on every client ('wait' and 'sync'); the session's first step
//! also syncs every body to its owner's pose (C: sorder_pending, sorder_scene_first, sorder_prepass_with).
use x4::c::Opaque;
use x4::data::physics_scene::proposed::{SYNC_BODIES, SYSTEM};
use x4::data::physics_system::proposed::{
    MESH_REQUESTS_COUNT, MESH_REQUESTS_ROOT, SHAPE_REQUESTS_COUNT, SHAPE_REQUESTS_ROOT,
};
use x4::os::{performance_counter, performance_frequency};
use x4::{Address, Ordering};

use super::c_api::{self, Loader, created};
use super::requests_read::{Asked, queued, read_asked};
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

/// After X4's pre-pass (`original`, called first and again for every repeat): repeat it while X4's loader has a file
/// that a request waits for, unless downgraded to async `PLACE` in a solo bubble. The loader's marks are read before
/// a pass, so that pass applies every file finished by then; what is still asked for after it X4 could not read, on
/// every client alike, and the parts stay without it as X4 leaves them. A file that takes longer than `timeout_ms`
/// is counted and named, and the step goes on without it (C's sorder_prepass_with).
pub fn repeat_prepass(mut original: impl FnMut(), loader: &Loader, scene: Address, timeout_ms: u32) {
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
    let counts = &STATE.counts;
    let behind = behind(loader);
    let mut count = 0u64;
    let mut waiting = pending(system, &mut count);
    let mut wait = Wait::default();
    let mut settled = false; // the loader had nothing before it, and a pass has run since
    while waiting > 0 {
        let Some(asked) = read_asked(system, loader) else {
            waiting = -1;
            break;
        };
        if asked.under_way == 0 {
            if settled {
                count_given_up(&asked);
                break;
            }
        } else if behind {
            break;
        } else if !wait.go_on(asked.under_way, count, timeout_ms) {
            counts.late.bump();
            counts.late_file.set(asked.under_way);
            counts.behind_file.set(asked.under_way);
            break;
        }
        settled = asked.under_way == 0;
        original();
        wait.passes += 1;
        waiting = pending(system, &mut count);
    }
    if waiting < 0 {
        fail(c"request_maps");
    }
    wait.end();
}

/// The files a pre-pass leaves because X4 could not read them (the row keeps the most).
fn count_given_up(asked: &Asked) {
    let counts = &STATE.counts;
    if asked.done > counts.given_up.get() {
        counts.given_up.set(asked.done);
        counts.given_up_file.set(asked.done_file);
    }
}

/// The file that outlasted a time limit is still with the loader: no step waits before it is through (then it is
/// forgotten, and the same file asked for once more is waited for again).
fn behind(loader: &Loader) -> bool {
    let file = &STATE.counts.behind_file;
    if file.get() != 0 && queued(loader, file.get()) != Some(true) {
        file.set(0);
    }
    file.get() != 0
}

/// The wait of one pre-pass for X4's loader.
#[derive(Default)]
struct Wait {
    /// The performance counter when it began (None: nothing was under way).
    start: Option<i64>,
    /// Pre-passes repeated.
    passes: u64,
    /// Microseconds waited.
    us: u64,
}

impl Wait {
    /// A short sleep for the file of `key` (the step watch names it), begun with `count` requests waiting; false
    /// after `timeout_ms`.
    fn go_on(&mut self, key: u64, count: u64, timeout_ms: u32) -> bool {
        let now = performance_counter();
        let frequency = performance_frequency();
        let start = *self.start.get_or_insert_with(|| {
            STATE.counts.last_pending.set(count);
            now
        });
        self.us = if frequency != 0 { ((now - start) * MICROS / frequency) as u64 } else { 0 };
        if self.us > u64::from(timeout_ms) * 1000 {
            return false;
        }
        STATE.hang.waiting.swap(key as i64, Ordering::SeqCst);
        x4::thread::sleep(if self.passes < SPIN_PASSES { 0 } else { 1 });
        true
    }

    /// Counted with its passes and time, if there was one.
    fn end(&self) {
        if self.start.is_none() {
            return;
        }
        STATE.hang.waiting.swap(0, Ordering::SeqCst);
        let counts = &STATE.counts;
        counts.waits.bump();
        counts.wait_passes.set(counts.wait_passes.get().wrapping_add(self.passes));
        counts.wait_us.set(counts.wait_us.get().wrapping_add(self.us));
        if self.us > counts.wait_max_us.get() {
            counts.wait_max_us.set(self.us);
        }
    }
}
