//! The wrapper's body: on the Agent branch X4's upkeep is bracketed by nav_cadence as nav does; manual calls pass
//! straight through (C: nav_player_run).
use x4::c::{Opaque, Word};
use x4::{Address, Ordering};

use super::branch_resolve::branch_of;
use super::c_api::{self, UpkeepFn};
use super::rows_write::row;
use super::state::{STATE, stage};
use super::types::{BOOT_PHASE_ADMITTED, Branch, CadenceSample};

/// Count the call in this frame's and the session's counters.
fn admitted_count() {
    let tick = c_api::stats_issued();
    if STATE.tick.get() != tick {
        STATE.tick.set(tick);
        STATE.frame_admitted.set(0);
    }
    let counts = &STATE.counts;
    counts.admitted.set(counts.admitted.get().wrapping_add(1));
    STATE.frame_admitted.set(STATE.frame_admitted.get().wrapping_add(1));
}

/// The last admitted frame in which X4 ran its own player's upkeep; None while our hook is not on it.
pub(crate) fn last_upkeep() -> Option<u64> {
    STATE.installed.is_set().then(|| STATE.tick.get())
}

/// Run X4's upkeep `original` of the player controller `object` at `time`; `rng` is the calling thread's word
/// (None when unreadable).
pub fn run(original: UpkeepFn, object: Opaque, time: f64, rng: Option<Word<u64>>) {
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    if c_api::stats_active() == 0
        || c_api::boot_phase() != BOOT_PHASE_ADMITTED
        || x4::os::thread_id() != c_api::ui_thread()
    {
        original(object, time);
        return;
    }
    admitted_count();
    let controller = Address::new(object.value());
    let Some(branch) = branch_of(controller) else {
        stage(c"unreadable");
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        original(object, time);
        return;
    };
    let counts = &STATE.counts;
    if branch == Branch::Manual {
        counts.manual.set(counts.manual.get().wrapping_add(1));
        original(object, time);
        return;
    }
    if branch == Branch::Parked {
        counts.parked.set(counts.parked.get().wrapping_add(1));
    }
    if c_api::actor_all_ship_depth() != 0 {
        counts.scoped.set(counts.scoped.get().wrapping_add(1));
    } else {
        counts.unscoped.set(counts.unscoped.get().wrapping_add(1));
    }
    let before = rng.map_or(0, |word| word.get());
    let mut cadence = CadenceSample::default();
    c_api::nav_cadence_enter(controller, time, &mut cadence);
    original(object, time);
    if rng.is_some_and(|word| word.get() != before) {
        counts.drawn.set(counts.drawn.get().wrapping_add(1));
    }
    c_api::nav_cadence_leave(controller, &cadence);
    if cadence.valid != 0 {
        row(controller);
    }
}
