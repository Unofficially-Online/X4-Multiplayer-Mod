//! One body's record: the pose, the motion properties' head, the record's velocities and deltas (C's
//! join_body_read).
use x4::Address;
use x4::data::{jolt_body, physics_body_record};

use super::bodies_find::find_body;
use super::c_api::reader;
use super::types::{BodyRecord, JOLT_SENSOR, SENSOR};

/// Body `which` of `object` into `out` (zeroed first): false when it is not found or a read fails (then `out` is
/// partly written, as C's; a field whose read failed stays zero).
pub fn read_body(object: Address, which: u32, portable: u64, out: &mut BodyRecord) -> bool {
    let Some(found) = find_body(object, which) else {
        return false;
    };
    *out = BodyRecord::ZERO;
    out.portable = portable;
    out.which = which;
    let read = reader();
    let Some(flags) = read.read::<u32>(found.record.offset(physics_body_record::proposed::DYNAMIC.offset))
    else {
        return false;
    };
    let Some(kind) = read.read::<u8>(found.body.offset(jolt_body::proposed::FLAGS)) else {
        return false;
    };
    out.flags = (flags & (SENSOR - 1)) | if kind & JOLT_SENSOR == 0 { 0 } else { SENSOR };
    let Some(pose) = read.read::<[u32; 8]>(found.body.offset(jolt_body::proposed::POSITION)) else {
        return false;
    };
    out.pose = pose;
    let Some(pre) = read.read::<[u32; 8]>(found.record.offset(physics_body_record::VELOCITIES)) else {
        return false;
    };
    out.pre = pre;
    let Some(delta) = read.read::<[u32; 8]>(found.record.offset(physics_body_record::VELOCITY_DELTAS)) else {
        return false;
    };
    out.delta = delta;
    if !found.motion.is_null() {
        let Some(motion) = read.read::<[u32; 23]>(found.motion) else {
            return false;
        };
        out.motion = motion;
    }
    out.pad = u32::from(!found.motion.is_null());
    true
}
