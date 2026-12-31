//! X4's aim cone (0x7e8883..0x7e8a15) and its dot product, restated with exact roots: the cosine between the
//! directions from the slot's ship to the aimed point and to the target's aim point nearest the gun.
use x4::Address;
use x4::math::sqrtf;

use super::c_api;
use super::ship_place_resolve;
use super::state::{STATE, count_loud};
use super::types::{EPSILON, SLOTS};

/// X4's order of a dot product: x + (y + z) (paim_dot).
pub fn dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    a[0] * b[0] + (a[1] * b[1] + a[2] * b[2])
}

/// `values` added to a sum that depends on their order (FNV-1a over their bits).
fn sum(before: u64, values: &[f32]) -> u64 {
    values.iter().fold(before, |sum, value| (sum ^ u64::from(value.to_bits())).wrapping_mul(0x0100_0000_01b3))
}

/// The cone test of point `q` for `target` and `gun` in frame `space` (paim_cone): Some(cosine) when the inputs
/// were readable (the cosine clamped to [-1, 1], a NaN to -1), None (counted) otherwise.
/// Uses the slot's deterministic ship transform rather than the player entity P_k, whose FirstPersonController base
/// follows the local camera on L/XL bridges and docking/standing transitions.
pub fn cone_cosine(slot: u32, q: &[f32; 3], target: Address, gun: Address, space: Address) -> Option<f32> {
    let ship =
        if slot >= 1 && (slot as usize) <= SLOTS { c_api::slot_object(slot - 1) } else { Address::NULL };
    let point = if ship.is_null() || !c_api::point_set() || !c_api::transform_set() {
        Address::NULL
    } else {
        c_api::aim_point(target, gun)
    };
    if point.is_null() {
        count_loud(&STATE.counts.cone_unread);
        return None;
    }
    let t = ship_place_resolve::frame(slot, ship, target, space);
    let at = c_api::apply_at(&t, point);
    let o = ship_place_resolve::frame(slot, ship, ship, space);
    let mut a = [0.0f32; 3];
    let mut b = [0.0f32; 3];
    for i in 0..3 {
        a[i] = q[i] - o[i];
        b[i] = at[i] - o[i];
    }
    if STATE.quiet.get() == 0 {
        STATE.last_origin.set([o[0], o[1], o[2]]);
        STATE.last_at.set(at);
        let spot = point.read::<[f32; 3]>().unwrap_or([f32::NAN; 3]);
        let [ship_sum, target_sum, spot_sum] = STATE.cone_parts.get();
        STATE.cone_parts.set([sum(ship_sum, &o), sum(target_sum, &t), sum(spot_sum, &spot)]);
    }
    // Exact roots where X4 uses rsqrtss, which differs between processors.
    let na = 1.0f32 / sqrtf(dot(&a, &a) + EPSILON);
    let nb = 1.0f32 / sqrtf(dot(&b, &b) + EPSILON);
    for i in 0..3 {
        a[i] *= na;
        b[i] *= nb;
    }
    let mut c = dot(&a, &b);
    c = if c > 1.0 { 1.0 } else { c };
    c = if c > -1.0 { c } else { -1.0 };
    if STATE.quiet.get() == 0 {
        STATE.last_cosine.set(c);
    }
    Some(c)
}

/// C's paim_cone: the cosine into `cosine` when computed; true when it is above the config's cone.
pub fn cone(
    slot: u32,
    q: &[f32; 3],
    target: Address,
    gun: Address,
    space: Address,
    cone: f32,
    cosine: &mut f32,
) -> bool {
    match cone_cosine(slot, q, target, gun, space) {
        Some(c) => {
            *cosine = c;
            c > cone
        }
        None => false,
    }
}
