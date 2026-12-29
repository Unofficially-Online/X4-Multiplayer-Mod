//! The joiner's admission: the session's body states written onto its own bodies where they differ (C's
//! join_admit_body), and a missing body's object named for the ID allocator (C's join_body_make). Main thread, no
//! physics step running.
use core::ffi::c_uint;

use x4::Address;
use x4::c::flag;
use x4::data::{jolt_body, physics_body_record};

use super::bodies_find::find_body;
use super::bodies_read::read_body;
use super::c_api::{
    Tables, object_of, reader, rid_body_add, rid_body_clear, row_missing, row_motion, row_written,
};
use super::state::STATE;
use super::types::{BODIES_MADE, BodyRecord, JOLT_SENSOR, SENSOR};

/// A body the joiner has not made yet: its object named for the ID allocator when the switch is on (counted).
pub fn apply_make(object: Address) {
    if STATE.make_on.is_set() && !object.is_null() && rid_body_add(object) != 0 {
        STATE.named.bump();
    }
}

/// A ship that docks touches others without an answer (order.dock.xml: disable_collision_response, 0xbf780): one bit
/// of the body, in no save. True when `body` had it otherwise than the session's.
pub fn apply_sensor(body: Address, own: u32, session: u32) -> bool {
    if (own ^ session) & SENSOR == 0 {
        return false;
    }
    let at = body.offset(jolt_body::proposed::FLAGS);
    let Some(flags) = reader().read::<u8>(at) else {
        return false;
    };
    at.store_plain(flags ^ JOLT_SENSOR);
    STATE.sensor.bump();
    true
}

/// Every session record `session` holds onto the joiner's body of the same object (`mine` maps portable IDs to
/// runtime IDs); counts and world rows as C's.
pub fn apply_bodies(session: Tables, mine: Tables) {
    let mut rows: c_uint = 0;
    STATE.named.set(0);
    rid_body_clear();
    for r in session.bodies() {
        let object = object_of(mine.runtime_of(r.portable));
        let found = if object.is_null() { None } else { find_body(object, r.which) };
        let Some(found) = found else {
            STATE.missing.bump();
            if r.which < BODIES_MADE {
                apply_make(object);
            }
            row_missing(&mut rows, r.portable, r.which);
            continue;
        };
        if found.motion.is_null() != (r.pad == 0) {
            STATE.shape.bump();
            row_motion(&mut rows, r.portable, r.which, flag(!found.motion.is_null()), r.pad);
            continue;
        }
        let mut own = BodyRecord::ZERO;
        if !read_body(object, r.which, r.portable, &mut own) {
            STATE.missing.bump();
            continue;
        }
        let mut changed = apply_sensor(found.body, own.flags, r.flags);
        if own.pose != r.pose {
            found.body.offset(jolt_body::proposed::POSITION).store_plain(r.pose);
            STATE.pose.bump();
            changed = true;
        }
        if !found.motion.is_null() && own.motion != r.motion {
            found.motion.store_plain(r.motion);
            STATE.motion.bump();
            changed = true;
        }
        if own.pre != r.pre || own.delta != r.delta {
            found.record.offset(physics_body_record::VELOCITIES).store_plain(r.pre);
            found.record.offset(physics_body_record::VELOCITY_DELTAS).store_plain(r.delta);
            STATE.record.bump();
            changed = true;
        }
        if changed {
            STATE.written.bump();
            row_written(
                &mut rows,
                r.portable,
                r.which,
                flag(own.pose != r.pose),
                flag(!found.motion.is_null() && own.motion != r.motion),
                flag(own.pre != r.pre || own.delta != r.delta),
                flag((own.flags ^ r.flags) & SENSOR != 0),
            );
        } else {
            STATE.equal.bump();
        }
    }
}
