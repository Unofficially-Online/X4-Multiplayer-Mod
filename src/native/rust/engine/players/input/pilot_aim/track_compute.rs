//! The track: the record's point is applied pilot_delay ticks later, but the player aimed at the world as drawn,
//! with ships drawn ahead by the predictions. For a manual aim near the slot's target the capturing client turns
//! the point about the ship by the rotation that takes the target's drawn direction into its direction at the
//! apply tick. Only the record changes: the replay is the same on every client.
// C's `!(x > y)` tests keep a NaN on the refusing side, as X4's compiled code does.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
use x4::Address;
use x4::c::Opaque;
use x4::math::sqrtf;

use super::assist_resolve::slot_target;
use super::c_api;
use super::cone_compute::dot;
use super::config_read::config;
use super::state::{STATE, count};
use super::types::{SLOTS, TrackState};

/// `v` turned by the rotation that takes the direction of `a` into the direction of `b` (both nonzero);
/// `v` itself when they are (anti)parallel or more than a right angle apart (paim_turn_by).
pub fn turn_by(a: &[f32; 3], b: &[f32; 3], v: &[f32; 3]) -> [f32; 3] {
    let na = 1.0f32 / sqrtf(dot(a, a));
    let nb = 1.0f32 / sqrtf(dot(b, b));
    let mut x = [0.0f32; 3];
    let mut y = [0.0f32; 3];
    for i in 0..3 {
        x[i] = a[i] * na;
        y[i] = b[i] * nb;
    }
    // sin * axis
    let k = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    let s2 = dot(&k, &k);
    let c = dot(&x, &y);
    if !(s2 > 1e-14f32) || !(c > 0.0f32) {
        return *v;
    }
    let kv = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    let f = (1.0f32 - c) / s2;
    let kd = dot(&k, v);
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        // Rodrigues: v cos + (k x v) + k (k.v)(1 - cos)/sin^2
        out[i] = v[i] * c + kv[i] + k[i] * kd * f;
    }
    out
}

/// The display lead (ticks) of a slot's ship on this client: the own-ship prediction's h_eff, 0 without it
/// (paim_drawn_ahead).
fn drawn_ahead(slot: u32, own: bool) -> f64 {
    if !c_api::prediction_present()
        || slot < 1
        || slot as usize > SLOTS
        || (!own && !c_api::prediction_others())
    {
        return 0.0;
    }
    let h = c_api::prediction_lead(slot - 1);
    if c_api::prediction_enabled(slot - 1) && h.is_finite() && h > 0.0 { h } else { 0.0 }
}

/// The slot whose ship this is, or 0 (paim_slot_of_ship).
fn slot_of_ship(object: Address) -> u32 {
    let mut s = 0;
    while s < c_api::slot_count() && (s as usize) < SLOTS {
        if !object.is_null() && c_api::slot_object(s) == object && c_api::ship_given(s + 1, object) == 0 {
            return s + 1;
        }
        s += 1;
    }
    0
}

/// The track of one manual aim point of `slot` (ship frame), turned in place; counted in tracked, track_far,
/// track_fresh (paim_track).
pub fn track(slot: u32, aim: &mut [f32; 3]) {
    let ship = if slot >= 1 && slot as usize <= SLOTS { c_api::slot_object(slot - 1) } else { Address::NULL };
    let target = slot_target(slot);
    let player = c_api::slot_player(slot);
    let zone = if ship.is_null()
        || target.is_null()
        || player.is_null()
        || !c_api::zone_set()
        || !c_api::transform_set()
    {
        Address::NULL
    } else {
        c_api::zone_of(player)
    };
    if zone.is_null() {
        let mut last = STATE.track_last.get();
        last.tick = 0;
        STATE.track_last.set(last);
        return;
    }
    let s = c_api::frame_of(ship, zone);
    let o = c_api::frame_of(target, zone);
    let opaque = |at: Address| Opaque::of_value(at.value());
    let now = TrackState {
        tick: c_api::issued(),
        slot,
        pad: 0,
        target: opaque(target),
        zone: opaque(zone),
        ship: opaque(ship),
        own: [s[0], s[1], s[2]],
        at: [o[0], o[1], o[2]],
    };
    let last = STATE.track_last.get();
    STATE.track_last.set(TrackState { pad: last.pad, ..now });
    if last.tick == 0
        || last.tick.wrapping_add(1) != now.tick
        || last.slot != slot
        || last.target != now.target
        || last.zone != now.zone
        || last.ship != now.ship
    {
        count(&STATE.counts.track_fresh);
        return;
    }
    let d = f64::from(c_api::pilot_delay());
    let own = drawn_ahead(slot, true);
    let target_slot = slot_of_ship(target);
    let other =
        if target_slot != 0 { drawn_ahead(target_slot, false) } else { c_api::drawn_steps_of(target) };
    let mut drawn = [0.0f32; 3];
    let mut then = [0.0f32; 3];
    for i in 0..3 {
        let ds = now.own[i] - last.own[i];
        let dt = now.at[i] - last.at[i];
        // The target as drawn, from the ship as drawn; then both at the apply tick (f64, narrowed as C does).
        drawn[i] = (f64::from(now.at[i]) + other * f64::from(dt)
            - (f64::from(now.own[i]) + own * f64::from(ds))) as f32;
        then[i] =
            (f64::from(now.at[i]) + d * f64::from(dt) - (f64::from(now.own[i]) + d * f64::from(ds))) as f32;
    }
    let w = c_api::apply(&s, aim);
    // The point from the ship, zone axes.
    let v = [w[0] - s[0], w[1] - s[1], w[2] - s[2]];
    if !(dot(&drawn, &drawn) > 1.0f32) || !(dot(&then, &then) > 1.0f32) || !(dot(&v, &v) > 1.0f32) {
        return;
    }
    let Some((cone, _)) = config() else {
        return;
    };
    let nv = 1.0f32 / sqrtf(dot(&v, &v));
    let nd = 1.0f32 / sqrtf(dot(&drawn, &drawn));
    let a = [v[0] * nv, v[1] * nv, v[2] * nv];
    let b = [drawn[0] * nd, drawn[1] * nd, drawn[2] * nd];
    if !(dot(&a, &b) > cone) {
        count(&STATE.counts.track_far);
        return;
    }
    let r = turn_by(&drawn, &then, &v);
    // Back into the ship's frame: its axes are orthonormal, so the transpose.
    let x = r[0] * s[4] + r[1] * s[5] + r[2] * s[6];
    let y = r[0] * s[8] + r[1] * s[9] + r[2] * s[10];
    let z = r[0] * s[12] + r[1] * s[13] + r[2] * s[14];
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return;
    }
    *aim = [x, y, z];
    count(&STATE.counts.tracked);
}
