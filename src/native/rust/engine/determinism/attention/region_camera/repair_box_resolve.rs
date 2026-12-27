//! Where on its ship a part to be mended is (C's rc_repair_box, stub 103 in place of 0x3dde10 at 0x8987a0). When a
//! repair begins, the drones' behaviour (0x8985b0) keeps one box for each part, in the ship's frame, and the drones'
//! lanes later end at a point sought inside it. The part's place came from the picture's copy, the one 0x3dde10 of the
//! mass traffic without a rule of ours. Here: the same answer as calls 75..90, from the simulation's transforms.
use x4::data::component;
use x4::{Address, Ordering};

use super::c_api::{call_native_traffic_rel, pick_rows_ticks, policy, world_key};
use super::pick_rows_log::{Extra, note};
use super::state::STATE;
use super::traffic_camera_resolve::traffic_relative;
use super::transform_get::PosRot;
use super::types::{call, object};
use super::world_watch::world_gone;

/// The policy row of X4's place.
const X4_ROW: u32 = 0x123;
/// The policy row of ours.
const OUR_ROW: u32 = 0x124;
/// X4's answer counts as another place from here on, squared metres (1 cm).
pub(super) const APART: f32 = 1.0e-4;

/// The part's portable key and the twelve floats of a place (no fourth column) as one word (C's rc_place_hash).
pub(super) fn hash(key: u64, place: &[f32; 16]) -> u64 {
    let mut h = key ^ 0xcbf2_9ce4_8422_2325;
    for (i, value) in place.iter().enumerate() {
        if i & 3 != 3 {
            h = (h ^ u64::from(value.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// 0x3dde10(part, out, ship, flag) for a repair's box. Counts how often X4's answer was elsewhere and sums both (any
/// order of the calls): X4's sum may differ between two PCs, ours must not.
pub fn repair_box(part: Address, out: Address, ship: Address, flag: u8) -> Address {
    if policy() == 0 || world_gone() || part.is_null() || out.is_null() || ship.is_null() || part == ship {
        return traffic_relative(call::REPAIR_BOX, part, out, ship, flag);
    }
    let mut x4 = PosRot { m: out.load_plain::<[f32; 16]>() };
    call_native_traffic_rel(call::REPAIR_BOX, part, Address::new(x4.m.as_mut_ptr() as usize), ship, flag);
    let answer = traffic_relative(call::REPAIR_BOX, part, out, ship, flag);
    let ours = out.load_plain::<[f32; 16]>();
    let runtime = part.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let key = if runtime != 0 { world_key(runtime, &mut 0) } else { 0 };
    let d = [x4.m[0] - ours[0], x4.m[1] - ours[1], x4.m[2] - ours[2]];
    STATE.repair_boxes.fetch_add(1, Ordering::SeqCst);
    let near = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= APART;
    if !near {
        STATE.repair_apart.fetch_add(1, Ordering::SeqCst);
    }
    STATE.repair_x4.fetch_add(hash(key, &x4.m) as i64, Ordering::SeqCst);
    STATE.repair_ours.fetch_add(hash(key, &ours) as i64, Ordering::SeqCst);
    if pick_rows_ticks() != 0 {
        note(X4_ROW, part, object::R12, 0, Extra::Position([x4.m[0], x4.m[1], x4.m[2]]));
        note(OUR_ROW, part, object::R12, 0, Extra::Position([ours[0], ours[1], ours[2]]));
    }
    answer
}
