//! Around each upkeep call (nav.h's wrapper and nav_player.h): the deadline inits and a sample on entry; on leaving,
//! each refresh counted by how soon its new deadline falls (now, within a second, later) and the state rows.
use x4::data::{navigation_controller, navigation_probe};
use x4::{Address, Ordering, gate};

use super::deadlines_set::{set_params, set_probe};
use super::state::STATE;
use super::states_log::{log_fixture, log_watched};
use super::types::{Counts, MID_LIMIT_S, SampleCells};
use crate::perf::sector_owner::older;

/// The frame counts back to zero when the tick changed (C's nav_cadence_roll).
fn roll() {
    if STATE.tick.get() == gate::tick() {
        return;
    }
    STATE.tick.set(gate::tick());
    STATE.frame.set([Counts::ZERO; 2]);
}

/// Both blocks' enables and deadlines into `c`; false when any is unreadable (C's nav_cadence_read). The probe's
/// are 0 when the controller has no probe block.
pub fn read_sample(controller: Address, c: &SampleCells) -> bool {
    c.probe_on.set(0);
    c.probe.set(0.0);
    let Some(on) = controller.offset(navigation_controller::PARAMS_ENABLED).read::<u8>() else {
        return false;
    };
    let Some(params) = controller.offset(navigation_controller::PARAMS_DUE).read::<f64>() else {
        return false;
    };
    c.params.set(params);
    let Some(probe) = controller.offset(navigation_controller::PROBE).read::<usize>() else {
        return false;
    };
    c.params_on.set(on);
    if probe != 0 {
        let probe = Address::new(probe);
        let Some(on) = probe.offset(navigation_probe::ENABLED).read::<u8>() else {
            return false;
        };
        let Some(due) = probe.offset(navigation_probe::DUE).read::<f64>() else {
            return false;
        };
        c.probe.set(due);
        c.probe_on.set(on);
    }
    true
}

/// Before an upkeep call at frame time `time`: the deadline inits, then the sample (C's nav_cadence_enter).
pub fn enter(controller: Address, time: f64, c: &SampleCells) {
    c.valid.set(0);
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return;
    }
    older::takes_newer(controller);
    if STATE.probe.armed.get() != 0 {
        set_probe(controller, time);
    }
    if STATE.params.armed.get() != 0 {
        set_params(controller, time);
    }
    c.time.set(time);
    if !read_sample(controller, c) {
        STATE.unreadable.set(STATE.unreadable.get() + 1);
        return;
    }
    c.valid.set(1);
}

/// One refresh of `block` (0 params, 1 probes) in group `k`, by how soon its new deadline `after` falls after the
/// frame's `time` (C's nav_cadence_class).
fn count_refresh(k: usize, block: usize, time: f64, after: f64) {
    let interval = after - time;
    let bump = |counts: &mut Counts| {
        counts.refresh[block] += 1;
        if interval <= 0.0 {
            counts.now[block] += 1;
        } else if interval < MID_LIMIT_S {
            counts.mid[block] += 1;
        } else {
            counts.slow[block] += 1;
        }
    };
    STATE.frame.with_mut(|frame| bump(&mut frame[k]));
    STATE.total.with_mut(|total| bump(&mut total[k]));
    if interval <= 0.0 {
        if STATE.first_now.get() == 0 {
            STATE.first_now.set(gate::tick());
        }
    } else if interval < MID_LIMIT_S && STATE.first_mid.get() == 0 {
        STATE.first_mid.set(gate::tick());
    }
}

/// After an upkeep call: the call counted in its group (`other` 0 fixture, else other), each refresh classed,
/// then the fixture actor's or the watched ship's state row (C's nav_cadence_leave).
pub fn leave(controller: Address, c: &SampleCells, other: u32, actor: u32) {
    if c.valid.get() == 0 {
        return;
    }
    let a = SampleCells::new();
    let k = usize::from(other != 0);
    roll();
    STATE.frame.with_mut(|frame| frame[k].calls += 1);
    STATE.total.with_mut(|total| total[k].calls += 1);
    if !read_sample(controller, &a) {
        STATE.unreadable.set(STATE.unreadable.get() + 1);
        return;
    }
    // A refresh rewrites its deadline; this frame's time is the base of the new one.
    if c.params_on.get() != 0 && a.params.get() != c.params.get() {
        count_refresh(k, 0, c.time.get(), a.params.get());
        older::worked_out(controller);
    }
    if c.probe_on.get() != 0 && a.probe_on.get() != 0 && a.probe.get() != c.probe.get() {
        count_refresh(k, 1, c.time.get(), a.probe.get());
    }
    if other == 0 {
        log_fixture(controller, &a, actor);
    } else {
        log_watched(controller, &a);
    }
}
