//! Write and restore the player's camera bank around a single draw.
use x4::Address;

use super::c_api::{MotionOut, Table};
use super::state::{bump, largest};
use super::types::{BANK_BYTES, Pose};
use super::{banks_read, c_api as c, chain_compute as chain, pose_compute as pose, x4_needs as x};

/// Confirm the bank identity and every occupied byte before writing anything.
fn validate() -> Option<Table> {
    let camera = c::camera();
    let table = c::player_table(c::selected_bank.get())?;
    if table.camera != camera.camera.get()
        || table.table != camera.table.get()
        || table.entries != camera.entries.get()
        || table.anchor != camera.anchor.get()
        || table.count != camera.count.get()
    {
        return None;
    }
    let mut now = [0; BANK_BYTES];
    let live = &mut now[..table.count as usize * x::ENTRY];
    (c::read_bytes(table.entries, live) && c::unchanged(live)).then_some(table)
}

/// Motion relative to the first member, before the walk or a displaced parent.
fn anchor(enabled: bool, s: f64, out: &MotionOut) -> Option<Pose> {
    let shaken = c::shaken.get() != 0;
    if !enabled || !(c::cam_motion.get() != 0 || shaken) || s == 0.0 {
        return Some(pose::IDENTITY);
    }
    let start = c::camera().anchor_pose.get();
    let mut next = start;
    if shaken {
        c::shake_row(&mut next, s);
    } else {
        next = pose::advance(start, c::cam_dp.get(), c::cam_w.get(), s);
    }
    c::shake_drawn(&mut next);
    let delta = pose::compose(next, pose::inverse(start)?);
    if shaken {
        let (dp, turn) = pose::motion(start, next);
        out.record_moved(pose::norm(dp), pose::norm(turn));
    } else {
        out.record(s);
    }
    Some(delta)
}

/// Use the leading foot prediction even at offset zero, otherwise advance the recorded step.
fn walking(enabled: bool, s: f64, count: usize, out: &MotionOut) -> Option<Option<Pose>> {
    let foot = if enabled && count >= 3 { c::foot_pose() } else { None };
    let shaken = enabled && c::shaken.get() != 0 && c::walk_shaken.get() != 0;
    let moves = c::walk_motion.get() != 0;
    if foot.is_none() && !(enabled && (moves || shaken) && s != 0.0 && count >= 3) {
        return Some(None);
    }
    let start = pose::decode(&c::raw(2));
    let inverse = pose::inverse(start)?;
    let (next, dp, turn) = if foot.is_some() || shaken {
        let rest = c::walk_rest.get();
        let mut next = match foot {
            Some(predicted) => predicted,
            None if moves => pose::advance(rest, c::walk_dp.get(), c::walk_w.get(), s),
            None => rest,
        };
        if shaken {
            c::shake_on(&mut next, s);
        }
        let (dp, turn) = pose::motion(start, next);
        (next, dp, turn)
    } else {
        let target = pose::advance(start, c::walk_dp.get(), c::walk_w.get(), s);
        (target, c::walk_dp.get().map(|v| s * v), c::walk_w.get().map(|v| s * v))
    };
    let delta = pose::compose(next, inverse);
    let metres = pose::norm(dp);
    let radians = pose::norm(turn);
    largest(&c::walk_m_max, metres);
    out.include(metres, radians);
    Some(Some(delta))
}

/// Save the eye on render frames only and note existing view blocks on step frames.
fn begin(camera: Address) {
    if c::render_frame.get() == 0 && c::word(camera.offset(x::BLOCKS)).is_some_and(|v| v != 0) {
        bump(&c::cam_cached);
    }
    c::cam_open_count.set(0);
    c::eye_open.set(0);
    if c::render_frame.get() != 0 && c::save_eye(camera) {
        c::eye_open.set(1);
    }
}

/// Prepare all saved and presented rows without changing the engine's bank.
fn prepare(count: usize, first: usize, anchor: Pose, walk: Option<Pose>, delta: Pose) {
    let carried = chain::carry(count, first, delta);
    for i in 0..count {
        let mut raw = c::raw(i);
        let source = pose::decode(&raw);
        let transform = if i == 1 && (first >= 1 || walk.is_some()) {
            anchor
        } else if i >= 2 && i <= first {
            walk.unwrap_or(anchor)
        } else {
            delta
        };
        let shown = match &carried {
            Some(above) if i == 0 || i > first => above[i],
            _ => pose::compose(transform, source),
        };
        c::save_camera(i, raw);
        pose::encode(shown, &mut raw);
        c::write_camera(i, raw);
    }
}

/// Distinguish a stale sample from an intact camera that needs no change.
fn present(s: f64, enabled: bool, out: &MotionOut) -> Option<bool> {
    let table = validate()?;
    let count = table.count as usize;
    let local = anchor(enabled, s, out)?;
    let walk = walking(enabled, s, count, out)?;
    let upper = walk.unwrap_or(local);
    let (first, delta) = chain::first(count, local, upper);
    if first == 0 && pose::is_identity(local) && pose::is_identity(upper) {
        bump(&c::cam_identity);
        return Some(false);
    }
    if walk.is_some() {
        bump(&c::walk_frames);
    }
    begin(table.camera);
    prepare(count, first, local, walk, delta);
    c::mark_camera(&table);
    for i in 0..count {
        c::publish_camera(table.entries, i);
    }
    c::cam_open_count.set(count as u32);
    bump(&c::cam_written_n);
    Some(true)
}

/// A missing sample is ordinary. A changed table or singular transform counts as stale.
pub fn apply(s: f64, enabled: bool, out: &MotionOut) -> bool {
    if c::camera().valid.get() == 0 {
        return false;
    }
    present(s, enabled, out).unwrap_or_else(|| {
        bump(&c::cam_stale);
        false
    })
}

/// Restore only a bank that still contains every byte we installed.
pub fn leave() {
    if c::cam_open_count.get() == 0 {
        return;
    }
    if banks_read::kept(c::camera_mark()) {
        for i in 0..c::cam_open_count.get() as usize {
            c::restore_camera(c::camera().entries.get(), i);
        }
        bump(&c::cam_restored);
        if c::eye_open.get() != 0 {
            c::restore_eye(c::camera().camera.get());
            bump(&c::eye_restored);
        }
    } else {
        bump(&c::foreign);
    }
    c::cam_open_count.set(0);
    c::eye_open.set(0);
}
