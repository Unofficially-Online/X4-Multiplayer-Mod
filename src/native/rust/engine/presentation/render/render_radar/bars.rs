//! Compare the radar's requested camera with the one used for the displayed bank.
//! The original call, memory protection, diagnostics and late-call lifetime stay in C.
use core::sync::atomic::{AtomicI32, Ordering};

use x4::math::{acos, sqrt};
use x4::{Address, CText};

use super::types::{Bank, OFF, Pose, RawPose, Vector};
use super::{c_api, frames_compute, pins_verify, x4_needs as fact};

/// Record the error without changing the answer.
const OBSERVE: i32 = 1;
/// Return the displayed bank's pose after measuring the error.
const DRAWN: i32 = 2;
/// Requested mode kept across pending startup and restore while `rrbars.mode` stays the live hook mode.
static ARMED_MODE: AtomicI32 = AtomicI32::new(OFF);

/// Accept the same strings as the Lua switch, including the boolean alias.
pub fn mode(text: &[u8]) -> i32 {
    match text {
        b"observe" => OBSERVE,
        b"drawn" | b"true" => DRAWN,
        _ => OFF,
    }
}

/// Before startup defer installation until the radar pins pass.
pub fn arm(request: i32, started: bool) -> bool {
    if !matches!(request, OBSERVE | DRAWN) {
        return false;
    }
    if started {
        if c_api::bars_armed() == 0 {
            return false;
        }
        let live = c_api::bars_mode();
        return live == request || (live == OFF && ARMED_MODE.load(Ordering::Acquire) == request);
    }
    ARMED_MODE.store(request, Ordering::Release);
    c_api::bars_enable();
    c_api::bars_pending(request);
    c_api::bars_stage(CText::of(c"pending"));
    true
}

/// A site which has changed since installation disables only this correction.
pub fn check() -> bool {
    if c_api::bars_armed() == 0 {
        return true;
    }
    let pending = c_api::bars_pending(0);
    if pending != 0 && c_api::bars_installed() == 0 {
        return c_api::bars_install(pending) != 0;
    }
    if c_api::bars_installed() != 0 && c_api::bars_intact() != 0 && c_api::bars_changed() != 0 {
        c_api::bars_lost();
        c_api::bars_off();
        return c_api::bars_fail(CText::of(c"site_changed")) != 0;
    }
    true
}

/// Disable new work before checking ownership and restoring the original call.
pub fn restore() {
    c_api::bars_pending(0);
    if c_api::bars_installed() == 0 {
        return;
    }
    c_api::bars_off();
    if c_api::bars_remove() == 0 {
        c_api::bars_stage(CText::of(c"restore_foreign"));
        c_api::bars_lost();
        return;
    }
    c_api::bars_removed();
    c_api::bars_restored();
    c_api::bars_stage(CText::of(c"restored"));
}

/// Direction of the map origin in the camera's local axes, except at the origin.
fn direction(pose: &Pose) -> Option<Vector> {
    let [x, y, z] = pose.t;
    let mut v = [0.0; 3];
    let mut n = 0.0;
    for (value, row) in v.iter_mut().zip(pose.r.chunks_exact(3)) {
        *value = -(x * row[0] + y * row[1] + z * row[2]);
        n += *value * *value;
    }
    if n > 1e-12 {
        let scale = sqrt(n);
        Some(v.map(|value| value / scale))
    } else {
        None
    }
}

/// Angular drift of the radar centre in radians. A degenerate view contributes zero.
fn drift(asked: &Pose, drawn: &Pose) -> f64 {
    let (Some(a), Some(b)) = (direction(asked), direction(drawn)) else {
        return 0.0;
    };
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    acos(dot.clamp(-1.0, 1.0))
}

/// Use the first non-root entry keyed by this map in the published bank.
fn bank_pose(camera: Address, map: Address) -> Option<RawPose> {
    let bank = c_api::bank_index(fact::global(fact::BANK))?;
    if bank > 1 {
        return None;
    }
    let table = c_api::table_of(camera, bank)?;
    let mut bytes = [0; size_of::<Bank>()];
    if !c_api::read_table(&table, &mut bytes) {
        return None;
    }
    let index = (1..table.count).find(|&i| c_api::key(&bytes, i) == map)?;
    Some(c_api::entry(&bytes, index))
}

/// The radar layer marks only cameras which it turned during the current draw.
fn turn(camera: Address) -> f64 {
    let mut i = 0;
    while c_api::open() != 0 && i < c_api::camera_count() {
        if c_api::held_camera(i) == camera {
            return c_api::d_last();
        }
        i += 1;
    }
    0.0
}

/// Match the controller and behavior before touching diagnostics for the HUD radar.
/// Other holomaps and incomplete or nonfinite poses retain the original answer.
pub fn adjust(camera: Address, map: Address, asked: &RawPose, mode: i32) -> Option<RawPose> {
    c_api::bars_call();
    let controller = c_api::pointer(camera.offset(fact::CONTROLLER))?;
    if pins_verify::vtable(controller) != fact::CONTROLLER_VT
        || c_api::pointer(controller.offset(fact::MAP))? != map
    {
        return None;
    }
    let behavior = c_api::pointer(map.offset(fact::BEHAVIOR))?;
    if pins_verify::vtable(behavior) != fact::BEHAVIOR_VT {
        return None;
    }
    c_api::bars_radar();
    let entry = bank_pose(camera, map)?;
    c_api::bars_match();
    if !c_api::finite(&entry) || !c_api::finite(asked) {
        c_api::bars_unfinite();
        return None;
    }
    let a = c_api::pose(asked);
    let b = c_api::pose(&entry);
    let rotation = frames_compute::angle(&a.r, &b.r);
    let view = drift(&a, &b);
    let delta = core::array::from_fn(|i| a.t[i] - b.t[i]);
    c_api::bars_record(rotation, view, c_api::norm(&delta), turn(camera));
    if mode == DRAWN {
        c_api::bars_replace();
        return Some(entry);
    }
    None
}

/// Mode selection and camera geometry for radar bars.
#[cfg(test)]
mod tests {
    use super::*;

    /// Observation keeps the original pose unless drawing is explicitly requested.
    #[test]
    fn only_explicit_drawn_modes_write() {
        assert_eq!(mode(b"observe"), OBSERVE);
        assert_eq!(mode(b"drawn"), DRAWN);
        assert_eq!(mode(b"true"), DRAWN);
        assert_eq!(mode(b"rotate"), OFF);
        assert_eq!(mode(b"drawn\0"), OFF);
    }

    /// Perpendicular camera offsets produce a quarter turn. Coincident views have no drift.
    #[test]
    fn measure_the_map_origin_in_camera_axes() {
        let a = Pose { r: [1., 0., 0., 0., 1., 0., 0., 0., 1.], t: [4., 0., 0.] };
        let b = Pose { t: [0., 3., 0.], ..a };
        assert!((drift(&a, &b) - core::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(drift(&a, &Pose::default()), 0.0);
        assert_eq!(drift(&a, &a), 0.0);
    }
}
