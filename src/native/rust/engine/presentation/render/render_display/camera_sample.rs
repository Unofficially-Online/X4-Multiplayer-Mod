//! Camera, anchor chain and walking motion at the start of a simulation frame.
use x4::Address;

use super::state::bump;
use super::types::{Camera, Pose, SLOTS, SNAP_POSITION, WALK_SNAP};
use super::{c_api as c, pose_compute as pose, x4_needs as x};

/// Slot one and the single-player capture path both use the local foot state.
pub fn walking() -> bool {
    let own = c::capture_slot().max(1);
    if own >= 2 {
        own <= SLOTS && c::slots_armed() != 0 && c::slot_walking(own) != 0
    } else {
        c::foot_armed() != 0 && c::foot_walking() != 0
    }
}

/// Discard both histories without disturbing the last sample bytes or counters.
pub fn reset() {
    c::camera().valid.set(0);
    c::cam_last_valid.set(0);
    c::cam_motion.set(0);
    c::cam_last_motion.set(0);
    c::walk_motion.set(0);
    c::walk_last_valid.set(0);
    c::shaken.set(0);
    c::walk_shaken.set(0);
}

/// Validate the complete bank before publishing any of its identifying fields.
fn read_chain(cam: &Camera, bank: u32) -> Option<(Address, usize)> {
    let table = c::player_table(bank)?;
    let count = table.count as usize;
    let bytes = &mut cam.bytes.bytes_mut()[..count * x::ENTRY];
    if !c::read_bytes(table.entries, bytes)
        || !c::key(0).is_null()
        || c::key(1) != table.anchor
        || (0..count).any(|i| !pose::finite(&c::raw(i)))
    {
        return None;
    }
    cam.camera.set(table.camera);
    cam.table.set(table.table);
    cam.entries.set(table.entries);
    cam.anchor.set(table.anchor);
    cam.count.set(table.count);
    for i in 1..count {
        let key = c::key(i);
        let ok = !key.is_null() && c::sample_link(cam, i, x::cache(key, bank));
        cam.chain_ok.set_at(i, i32::from(ok));
    }
    Some((table.anchor, count))
}

/// Score the last prediction first, then measure the current step in the same anchor.
fn anchor_motion(cam: &Camera, anchor: Address) {
    let current = pose::decode(&c::raw(1));
    cam.anchor_pose.set(current);
    let had = c::cam_motion.get() != 0;
    let old_dp = c::cam_dp.get();
    let old_w = c::cam_w.get();
    c::cam_motion.set(0);
    if c::cam_last_valid.get() != 0 && c::cam_last_anchor.get() == anchor {
        let last = c::cam_last.get();
        if had {
            pose::error(last, old_dp, old_w, current, c::metres(true), c::radians(true));
        }
        let (dp, w) = pose::motion(last, current);
        c::cam_dp.set(dp);
        c::cam_w.set(w);
        if pose::snapped(dp, w, SNAP_POSITION) {
            bump(&c::cam_snaps);
        } else {
            c::cam_motion.set(1);
        }
    } else if c::cam_last_valid.get() != 0 {
        bump(&c::cam_resets);
    }
    c::cam_last.set(current);
    c::cam_last_anchor.set(anchor);
    c::cam_last_valid.set(1);
    c::shaken.set(c::shake_sampled());
}

/// Measure room-relative motion only across matching keys and anchors.
fn walk_motion(anchor: Address, room: Address, current: Pose, landed: bool) {
    if c::walk_last_valid.get() != 0
        && c::walk_last_anchor.get() == anchor
        && c::walk_last_key.get() == room
        && !room.is_null()
    {
        let (dp, w) = pose::motion(c::walk_last.get(), current);
        c::walk_dp.set(dp);
        c::walk_w.set(w);
        bump(&c::walk_steps);
        if pose::snapped(dp, w, WALK_SNAP) {
            bump(&c::walk_snaps);
        } else {
            c::walk_motion.set(1);
        }
    } else if c::walk_last_valid.get() != 0 {
        bump(&c::walk_resets);
    }
    if landed {
        c::drop_vertical();
    }
    c::walk_last.set(current);
    c::walk_last_key.set(room);
    c::walk_last_anchor.set(anchor);
    c::walk_last_valid.set(1);
}

/// The forward vector yields the same yaw and pitch as the displayed eye, before prediction.
fn view_angles(rotation: &[f64; 9]) -> (f64, f64) {
    let up = rotation[7].clamp(-1.0, 1.0);
    (x4::math::atan2(rotation[6], rotation[8]), x4::math::asin(up))
}

/// Both walking systems observe the same room sample and landing decision.
fn walk_sample(anchor: Address, count: usize) {
    c::walk_motion.set(0);
    let active = count >= 3 && (c::walk_on.get() != 0 || c::prediction() != 0) && walking();
    let shaken = active && c::shaken.get() != 0;
    c::walk_shaken.set(i32::from(shaken));
    let (room, current, landed) = if active {
        let mut current = pose::decode(&c::raw(2));
        if shaken {
            c::shake_off(&mut current);
        }
        c::walk_rest.set(current);
        (c::key(2), current, c::landing())
    } else {
        (Address::NULL, pose::IDENTITY, 0)
    };
    if active {
        let (yaw, pitch) = view_angles(&current.r);
        c::record_yaw(yaw);
        c::record_pitch(pitch);
        c::record_view_tick(c::issued());
    }
    if c::walk_on.get() != 0 && active {
        walk_motion(anchor, room, current, landed != 0);
    } else {
        c::walk_last_valid.set(0);
    }
    if c::prediction() != 0 {
        c::foot_sample(active, anchor, room, current, landed);
    }
}

/// Invalidate before the first guarded read and publish after the predictor has sampled.
pub fn sample(bank: u32) -> bool {
    let cam = c::camera();
    cam.valid.set(0);
    let Some((anchor, count)) = read_chain(cam, bank) else {
        return false;
    };
    anchor_motion(cam, anchor);
    walk_sample(anchor, count);
    cam.valid.set(1);
    true
}

#[cfg(test)]
mod tests {
    use super::{pose, view_angles};

    /// Rounding beyond either vertical limit still gives a finite pitch.
    #[test]
    fn walking_pitch_has_two_limits() {
        let mut r = pose::IDENTITY.r;
        assert_eq!(view_angles(&r), (0.0, 0.0));
        r[6] = 1.0;
        r[8] = 0.0;
        for side in [-1.0, 1.0] {
            r[7] = side * (1.0 + f64::EPSILON);
            let (yaw, pitch) = view_angles(&r);
            assert_eq!(yaw, core::f64::consts::FRAC_PI_2);
            assert_eq!(pitch, side * yaw);
        }
    }
}
