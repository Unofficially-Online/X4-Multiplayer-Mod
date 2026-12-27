//! Identify the frame the camera refill used before deciding whether a turn may be written.
use x4::Address;

use super::types::{Bank, FULL, HUNG, Matrix, NONE, Pose, TOLERANCE, YAW};
use super::{c_api, frames_compute as frames};

/// The entry to turn and the start and end frames for that turn.
pub struct Model {
    /// The mode used by the last matching branch.
    pub kind: i32,
    /// Index of the entry in the original bank.
    pub index: u32,
    /// The original pose at that index.
    pub pose: Pose,
    /// Rotation used by the refill.
    pub from: Matrix,
    /// Rotation to show during the draw.
    pub to: Matrix,
    /// Whether a hung camera follows the whole rotation.
    pub whole: bool,
}

/// The simulated pose and the two relevant original entries from the refill.
struct Base {
    /// Original entry immediately below the zone when present.
    ship: Pose,
    /// Original entry of the focus zone.
    zone: Pose,
    /// Reference pose recovered from the refill or taken from the published block.
    source: Pose,
    /// The inverse of the original ship entry was available.
    refill: bool,
}

/// A ship immediately below the zone can supply a more recent pose than its published block.
fn base(original: &Bank, z: u32, ship: Address, zone: Pose, simulated: Pose) -> Base {
    let mut pose = Base { ship: zone, zone, source: simulated, refill: false };
    if c_api::lag_on() != 0 && z >= 2 && c_api::key(original, z - 1) == ship {
        pose.ship = c_api::pose(&c_api::entry(original, z - 1));
        if let Some(inverse) = c_api::inverse(&pose.ship) {
            pose.source = c_api::compose(&inverse, &zone);
            pose.refill = true;
            c_api::bump_refill();
        }
    }
    pose
}

/// The camera in the ship or in the map, `pose` at `index`, can be X4's own, with a remembered preference on
/// ambiguous frames.
fn hung(
    base: &Base,
    index: u32,
    pose: Pose,
    offset: &Pose,
    drawn: &Pose,
    headings: Option<(Matrix, Matrix)>,
    residual: &mut f64,
) -> Option<Model> {
    let full = frames::difference(&c_api::multiply(&offset.r, &base.source.r), &pose.r);
    let yaw =
        headings.map_or(1e30, |(from, _)| frames::difference(&c_api::multiply(&offset.r, &from), &pose.r));
    *residual = residual.min(full).min(yaw);
    let (fits_full, fits_yaw) = (full <= TOLERANCE, yaw <= TOLERANCE);
    if !fits_full && !fits_yaw {
        return None;
    }
    if fits_full != fits_yaw {
        c_api::set_whole(i32::from(fits_full));
    }
    let whole = fits_full && (!fits_yaw || c_api::whole() != 0);
    let (from, to) = if whole { (base.source.r, drawn.r) } else { headings.expect("matching yaw") };
    Some(Model { kind: HUNG, index, pose, from, to, whole })
}

/// A zone model uses yaw first and then the entire rotation if yaw does not fit.
fn zone_model(
    base: &Base,
    z: u32,
    offset: &Pose,
    from: Matrix,
    to: Matrix,
    kind: i32,
    residual: &mut f64,
) -> Option<Model> {
    let error = frames::difference(&c_api::multiply(&offset.r, &from), &base.zone.r);
    if error < *residual {
        *residual = error;
    }
    (error <= TOLERANCE).then_some(Model { kind, index: z, pose: base.zone, from, to, whole: false })
}

/// A yaw unrelated to the ship is diagnostic only, even when it closely fits a vertical turn.
fn miss(headings: Option<(Matrix, Matrix)>, offset: &Pose, zone: &Pose) {
    if let Some((_, drawn)) = headings
        && let Some(inverse) = c_api::inverse(offset)
        && let Some(yaw) = frames::yaw_frame(&c_api::multiply(&inverse.r, &zone.r))
    {
        let angle = frames::angle(&yaw, &drawn);
        c_api::bump_other();
        if angle > c_api::other_max() {
            c_api::set_other_max(angle);
        }
    }
    c_api::bump_miss();
}

/// Count the chosen model, then compare its refill instant with the published ship pose.
fn measure(model: &Model, base: &Base, simulated: &Pose) {
    match model.kind {
        HUNG => {
            c_api::bump_hung();
            c_api::add_hung_whole(u32::from(model.whole));
        }
        YAW => c_api::bump_yaw(),
        _ => c_api::bump_full_model(),
    }
    if !base.refill {
        return;
    }
    let lag = if model.kind == FULL || model.whole {
        frames::angle(&base.source.r, &simulated.r)
    } else if let Some(yaw) = frames::heading(&simulated.r) {
        frames::angle(&model.from, &yaw)
    } else {
        -1.0
    };
    if lag > 1e-6 {
        c_api::bump_lag();
        if lag > c_api::lag_max() {
            c_api::set_lag_max(lag);
        }
    }
}

/// Match a hung, yaw or full model and retain the smallest residual even when none fits.
pub fn resolve(
    original: &Bank,
    z: u32,
    ship: Address,
    offset: &Pose,
    zone: Pose,
    simulated: Pose,
    drawn: &Pose,
) -> Option<Model> {
    let base = base(original, z, ship, zone, simulated);
    let headings = frames::heading(&base.source.r).and_then(|a| frames::heading(&drawn.r).map(|b| (a, b)));
    let mut residual = 1e30;
    let mut model = None;
    if base.refill {
        model = hung(&base, z - 1, base.ship, offset, drawn, headings, &mut residual);
        // A map hung in its cockpit with the turn of the ship before it (a respawn out of a suit) turns the
        // camera with it: only the camera in the map, entry 1, is X4's then.
        if model.is_none() && z > 2 {
            let map = c_api::pose(&c_api::entry(original, 1));
            model = hung(&base, 1, map, offset, drawn, headings, &mut residual);
            if model.is_some() {
                c_api::bump_map_turned();
            }
        }
    }
    if let Some((from, to)) = headings {
        if model.is_none() {
            model = zone_model(&base, z, offset, from, to, YAW, &mut residual);
        }
    } else {
        c_api::bump_level();
    }
    if model.is_none() {
        model = zone_model(&base, z, offset, base.source.r, drawn.r, FULL, &mut residual);
    }
    c_api::set_model(model.as_ref().map_or(NONE, |m| m.kind));
    c_api::set_residual_last(residual);
    if residual < 1e29 && residual > c_api::residual_max() {
        c_api::set_residual_max(residual);
    }
    let Some(model) = model else {
        miss(headings, offset, &zone);
        return None;
    };
    measure(&model, &base, &simulated);
    Some(model)
}
