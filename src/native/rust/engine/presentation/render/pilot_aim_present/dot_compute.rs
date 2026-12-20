//! The aim dot's place for the dot's draw (X4's 81d700 at its call 0x81bc2e): X4's, then carried from the
//! simulated gun's frame into the drawn gun's (frame thread, inside render_rng's slot).
use x4::math::sqrt;
use x4::{Address, c::Opaque};

use super::c_api::{self, dot};
use super::state::STATE;

/// Row `row` (0 offset, 1..3 the axes) of a frame.
fn row(m: &[f32; 16], row: usize) -> [f32; 3] {
    [m[4 * row], m[4 * row + 1], m[4 * row + 2]]
}

/// After X4's dot place into `out`: the point moved onto the drawn gun when armed and on the frame thread in the
/// slot; true when moved (paimp_dot's part after X4's call; c_api.rs makes the call).
pub fn carry(gun: Address, out: &mut [f32; 3], space: Opaque) -> bool {
    if !STATE.armed.is_set()
        || gun.is_null()
        || space.is_null()
        || !c_api::stock_has_transform()
        || !c_api::has_gtr()
        || !crate::presentation::render::render_rng::on_slot_thread()
    {
        return false;
    }
    let mut now = 0.0f64;
    if !c_api::fire_now(&mut now) {
        STATE.dots_refused.set(STATE.dots_refused.get().wrapping_add(1));
        return false;
    }
    let sim = c_api::gtr(gun, now, space);
    let drawn = c_api::transform(gun, space);
    let d = [out[0] - sim[0], out[1] - sim[1], out[2] - sim[2]];
    let local = [dot(&d, &row(&sim, 1)), dot(&d, &row(&sim, 2)), dot(&d, &row(&sim, 3))];
    let mut at = [0.0f32; 3];
    for (i, value) in at.iter_mut().enumerate() {
        *value = local[0] * drawn[4 + i] + local[1] * drawn[8 + i] + local[2] * drawn[12 + i] + drawn[i];
    }
    if !at[0].is_finite() || !at[1].is_finite() || !at[2].is_finite() {
        STATE.dots_refused.set(STATE.dots_refused.get().wrapping_add(1));
        return false;
    }
    let m = [
        f64::from(at[0]) - f64::from(out[0]),
        f64::from(at[1]) - f64::from(out[1]),
        f64::from(at[2]) - f64::from(out[2]),
    ];
    let moved = sqrt(m[0] * m[0] + m[1] * m[1] + m[2] * m[2]);
    *out = at;
    STATE.dots.set(STATE.dots.get().wrapping_add(1));
    STATE.dot_sum.set(STATE.dot_sum.get() + moved);
    if moved > STATE.dot_max.get() {
        STATE.dot_max.set(moved);
    }
    true
}
