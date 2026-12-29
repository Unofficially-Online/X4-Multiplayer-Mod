//! Slot 1's active mission in the simulation: every outermost MD and AI frame outside every slot scope runs on slot
//! 1's simulation value; X4's own value between the frames is client 1's display; a Guidance frame is this
//! client's own course. Frame thread.
use x4::Address;
use x4::data::mission_manager;

use super::active_apply::{
    active_keep, active_move, active_put, course_keep, course_look, cue_of_module, display, is_course,
    manager_now, mission_present,
};
use super::c_api::{self, FRAME_KIND_MD, sample_into};
use super::state::{STATE, count};
use super::types::{FRAME_A1, GUIDANCE_PREFIX, SLOTS_U32};

/// This client's own player: slot k on client k, slot 1 on client 1 and without a slot (mpp_local_slot).
pub fn local_slot() -> u32 {
    if let Some(test) = STATE.local_slot_test.get() {
        return test();
    }
    let slot = c_api::stats_slot();
    if (2..=SLOTS_U32).contains(&slot) { slot } else { 1 }
}

/// The MD frame of now is the Guidance script's (mpp_frame_is_guidance).
pub(super) fn frame_is_guidance() -> bool {
    c_api::frame_present() != 0
        && c_api::frame_kind() == FRAME_KIND_MD
        && c_api::frame_name().bytes().is_some_and(|name| name.starts_with(GUIDANCE_PREFIX))
}

/// Pure decision: whether an MD frame belongs to X4's local `Guidance` script (either via `script_rng_current`
/// or via the cue's module name when entered from `MDScheduler_Update` kind 2 before `ExecState_Run`).
pub(crate) fn is_guidance_frame(md: bool, frame_named_guidance: bool, cue_in_guidance: bool) -> bool {
    md && (frame_named_guidance || cue_in_guidance)
}

/// Pure decision: whether leaving a `Guidance` frame requires a local HUD mission/hint refresh so `monitors.lua`
/// and the `!` objective marker match `displayed` (e.g. when `activate="previous"` picked a foreign mission or
/// the course vanished without X4 changing `active`).
pub(crate) fn needs_guidance_hud_refresh(
    was_guidance: bool,
    put: u64,
    now: u64,
    displayed_after: u64,
    put_still_present: bool,
) -> bool {
    if !was_guidance {
        return false;
    }
    if now != put { displayed_after != now } else { put != 0 && !put_still_present }
}

/// An MD (md) or AI frame begins outside every scope: slot 1's simulation value, or for a Guidance frame
/// (named by `script_rng_current`, or by `cue_at` when entered from the MD scheduler's delayed-actions hook)
/// the local player's display. FRAME_A1 when a1_leave is owed (mpp_a1_enter_cue).
pub fn a1_enter_cue(md: bool, cue_at: Address) -> u32 {
    if c_api::armed() == 0
        || STATE.a1_open.get() != 0
        || c_api::scope_slot() != 0
        || STATE.active_open.get() != 0
        || c_api::presentation_open() != 0
        || c_api::slot_frame_thread() == 0
    {
        return 0;
    }
    let Some((m, now)) = manager_now() else {
        return 0;
    };
    // Learnt at the first frame; a change between the frames is a replayed call's.
    if STATE.a1_known.get() == 0 {
        STATE.a1_left.set(now);
        STATE.active.set_at(1, now);
        STATE.a1_known.set(1);
        if is_course(now) {
            STATE.active.set_at(1, 0);
            count(&STATE.counts.active_courses);
            if let Some(course) = super::active_set::local_course(1, local_slot(), now) {
                STATE.course.set_at(1, course);
                STATE.course_base.set_at(1, 0);
            }
        }
    } else if now != STATE.a1_left.get() {
        STATE.active.set_at(1, active_keep(m, 1, STATE.active.at(1), now));
        count(&STATE.counts.a1_outside);
    }
    let guidance = is_guidance_frame(
        md,
        md && frame_is_guidance(),
        md && !cue_at.is_null() && cue_of_module(cue_at, b"Guidance"),
    );
    STATE.a1_guidance.set(i32::from(guidance));
    let want = if guidance { display(m, local_slot()) } else { STATE.active.at(1) };
    if want != now {
        active_put(m, want);
        count(&STATE.counts.a1_swaps);
        STATE.a1_put.set(want);
        sample_into(m.offset(mission_manager::ACTIVE_ID), &STATE.a1_put);
    } else {
        STATE.a1_put.set(now);
    }
    STATE.a1_open.set(1);
    if !guidance {
        course_look(m, 1);
    }
    count(&STATE.counts.a1_frames);
    FRAME_A1
}

/// Outermost frame without a cue pointer (mpp_a1_enter).
pub fn a1_enter(md: bool) -> u32 {
    a1_enter_cue(md, Address::NULL)
}

/// ...and ends: what the frame changed is slot 1's simulation value, or for a Guidance frame the local player's
/// course; X4's value is client 1's display again (on another client: the simulation's) (mpp_a1_leave).
pub fn a1_leave() {
    if STATE.a1_open.get() == 0 {
        return;
    }
    STATE.a1_open.set(0);
    let Some((m, now)) = manager_now() else {
        return;
    };
    let local = local_slot();
    let put = STATE.a1_put.get();
    let was_guidance = STATE.a1_guidance.get() != 0;
    let mut refresh_hud = false;
    if now != put {
        if was_guidance {
            course_keep(m, local, now);
            let displayed = display(m, local);
            refresh_hud = needs_guidance_hud_refresh(true, put, now, displayed, true);
        } else {
            if now == 0 && put != 0 && !mission_present(m, put) {
                super::actor_apply::gone(put);
            }
            active_move(m, 1, super::actor_apply::keep(m, STATE.active.at(1), now));
            count(&STATE.counts.a1_moved);
        }
    } else if was_guidance && put != 0 && !mission_present(m, put) {
        course_keep(m, local, 0);
        refresh_hud = needs_guidance_hud_refresh(true, put, now, 0, false);
    }
    let out = if local == 1 { display(m, 1) } else { STATE.active.at(1) };
    if out != now {
        active_put(m, out);
        STATE.a1_left.set(out);
        sample_into(m.offset(mission_manager::ACTIVE_ID), &STATE.a1_left);
    } else {
        STATE.a1_left.set(now);
    }
    if refresh_hud {
        if let Some(test) = STATE.hud_refresh_test.get() {
            test();
        } else {
            c_api::guidance_hud_refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_guidance_frame, needs_guidance_hud_refresh};

    #[test]
    fn delayed_guidance_cue_is_recognized_without_script_rng_frame_name() {
        // MDScheduler_Update kind 2 (NearComponent's 3s delay) enters before ExecState_Run sets script_rng_current.
        assert!(is_guidance_frame(true, false, true));
        assert!(is_guidance_frame(true, true, false));
        assert!(!is_guidance_frame(true, false, false));
        assert!(!is_guidance_frame(false, true, true));
    }

    #[test]
    fn hud_refresh_triggers_when_guidance_ends_and_displayed_differs_from_x4_pick() {
        // X4's activate="previous" picked P1's mission (0x52) on P2, course_keep refused it and cleared to 0.
        assert!(needs_guidance_hud_refresh(true, 0x84, 0x52, 0, false));
        // X4 cleared active to 0 while P2 has its own underlying mission (0x53): refresh to restore 0x53.
        assert!(needs_guidance_hud_refresh(true, 0x84, 0, 0x53, false));
        // X4 cleared active to 0 and P2 has no other mission (displayed == 0 == now): X4 already posted events.
        assert!(!needs_guidance_hud_refresh(true, 0x84, 0, 0, false));
        // Course vanished from vector without X4 changing active: must refresh HUD.
        assert!(needs_guidance_hud_refresh(true, 0x84, 0x84, 0, false));
        // Course still active and unchanged (normal NearComponent poll before arrival): no refresh.
        assert!(!needs_guidance_hud_refresh(true, 0x84, 0x84, 0x84, true));
        // Non-guidance frames never trigger guidance HUD refresh.
        assert!(!needs_guidance_hud_refresh(false, 0x84, 0x52, 0, false));
    }
}
