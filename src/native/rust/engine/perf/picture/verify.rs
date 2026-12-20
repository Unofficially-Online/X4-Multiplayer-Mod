//! Compare helper output to the display module on the simulation thread, after the pool join.
use crate::presentation::render::render_ahead::picture_read;

use super::geometry::{self, Prepared, Raw, Sample};
use super::packets::Packet;

/// Include signed zero. The direction is derived independently from the serial norm and pose.
fn same(camera: &Raw, object: Option<&Raw>, result: Option<Prepared>) -> bool {
    let Some((axes, position, range)) = picture_read::reference(camera, object) else {
        return false;
    };
    let Some(result) = result else { return false };
    let direction = if range == 0.0 { [0.0; 3] } else { position.map(|x| x / range) };
    result.axes.map(f64::to_bits) == axes.map(f64::to_bits)
        && result.position.map(f64::to_bits) == position.map(f64::to_bits)
        && result.direction.map(f64::to_bits) == direction.map(f64::to_bits)
        && result.range.to_bits() == range.to_bits()
}

/// A failure rejects the whole packet, including any previously cached rows.
pub(super) fn matches(bank: &Packet) -> bool {
    let camera = bank.camera.get();
    same(&camera, None, bank.view.get())
        && (0..bank.count.get()).all(|i| same(&camera, Some(&bank.objects.at(i).pose), bank.scene.at(i)))
}

/// The native fixture uses only value arithmetic. No running session, bank address or GPU is needed.
pub(crate) fn selftest() -> bool {
    let mut raw = [0.0; 16];
    if geometry::camera(&raw).is_some() {
        return false;
    }
    raw[4] = 1.0;
    raw[9] = 1.0;
    raw[14] = 1.0;
    let sample = Sample { id: 1, pose: raw };
    let mut changed = sample;
    changed.pose[0] = -0.0;
    let different = Sample { id: 2, pose: raw };
    if !sample.unchanged(sample) || sample.unchanged(changed) || sample.unchanged(different) {
        return false;
    }
    let mut seed = 41u32;
    for i in 0..128 {
        let mut object = raw;
        object[4] = 0.0;
        object[5] = 1.0;
        object[8] = -1.0;
        object[9] = 0.0;
        if i != 0 {
            for value in &mut object[..3] {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *value = (seed >> 8) as f32 / 128.0 - 65536.0;
            }
        }
        let Some(view) = geometry::camera(&raw) else { return false };
        if !same(&raw, None, Some(view)) || !same(&raw, Some(&object), geometry::project(&object, &view)) {
            return false;
        }
        raw = object;
    }
    raw[0] = f32::NAN;
    geometry::camera(&raw).is_none()
        && super::packets::selftest()
        && super::wait::selftest()
        && picture_read::selftest()
        && crate::presentation::render::render_rng::early::selftest()
        && super::tripwire::selftest()
        && crate::presentation::render::render_display::ring_selftest()
}
