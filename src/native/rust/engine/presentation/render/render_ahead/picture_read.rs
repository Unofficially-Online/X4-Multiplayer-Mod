//! Capture the already published camera bank before the next Move mutates the scene.
//! No dependency on interpolation, the display motion history, or the extra-frame clock.
use x4::Address;

use super::types::Pose;
use super::{c_api, x4_needs as engine};

/// Axes, eye-relative position and distance computed by the serial display code.
type Reference = ([f64; 9], [f64; 3], f64);

/// Only the reader retains the addresses. Revalidate them before accepting the capture.
#[derive(Default, PartialEq)]
struct Table {
    /// The bank's camera.
    camera: Address,
    /// Its view table.
    table: Address,
    /// The table's entries.
    entries: Address,
    /// Their number.
    count: u64,
    /// The anchor entry.
    anchor: Address,
}

/// The camera and all accepted poses are in this zone's coordinate system.
pub(crate) struct Scene {
    /// The camera's pose.
    pub camera: [f32; 16],
    /// The zone's runtime ID.
    pub zone: u64,
    /// Poses left out (outside the zone or without an identity).
    pub outside: usize,
}

/// Read the camera table with the same capacity and inline-storage checks as slot 10.
fn table(bank: u32) -> Option<Table> {
    let mut t = Table::default();
    let ok =
        c_api::picture_table(bank, &mut t.camera, &mut t.table, &mut t.entries, &mut t.count, &mut t.anchor);
    (ok != 0
        && t.entries.read::<Address>()?.is_null()
        && t.entries.offset(engine::ENTRY).read::<Address>()? == t.anchor)
        .then_some(t)
}

/// Read the entire matrix in one guarded operation. Do not ask for a live fallback.
fn pose(at: Address) -> Option<[f32; 16]> {
    let mut raw = [0.0; 16];
    (!at.is_null() && at.read_slice(&mut raw) && c_api::finite(&raw)).then_some(raw)
}

/// Select a zone at a known entry and preserve its ordinal for the second read.
fn camera(t: &Table) -> Option<(Address, Address, [f32; 16])> {
    for i in 1..t.count as usize {
        let entry = t.entries.offset(i * engine::ENTRY);
        let zone = entry.read::<Address>()?;
        if !zone.is_null() && c_api::vtable(zone) == engine::ZONE {
            return Some((entry, zone, pose(entry.offset(engine::POSE))?));
        }
    }
    None
}

/// Reject reversed, truncated and unbounded vectors before touching their elements.
fn extent(first: usize, end: usize, limit: usize) -> Option<usize> {
    let bytes = end.checked_sub(first)?;
    let width = size_of::<Address>();
    let count = bytes / width;
    (bytes.is_multiple_of(width) && count <= limit && (count == 0 || first != 0)).then_some(count)
}

/// A direct child must name this same parent and own an aligned cached pose.
fn child(object: Address, zone: Address, bank: u32) -> Option<(u64, [f32; 16])> {
    if object.is_null() {
        return None;
    }
    let view = c_api::view(object, bank);
    let block = engine::block_slot(view).read::<Address>()?;
    if !block.value().is_multiple_of(16) || view.read::<Address>()? != zone {
        return None;
    }
    let id = object.offset(engine::ID).read::<u64>()?;
    (id != 0).then_some((id, pose(block)?))
}

/// The picture stage's read (perf/picture): `with_frames` (X4MP_PICTURE_WITH_FRAMES=1) allows running with
/// extra frames on; slot 10 draws the preceding bank while render-only frames after it draw the current one.
pub(crate) fn published_for(with_frames: bool) -> Option<u32> {
    if !allowed(c_api::picture_extra(), with_frames) {
        return None;
    }
    engine::view_index().read::<u32>().filter(|&b| b <= 1)
}

/// Without extra frames always; with them (`extra`: the gate's frame cap) only by the switch.
fn allowed(extra: u32, with_frames: bool) -> bool {
    extra == 0 || with_frames
}

/// The move worker owns this read bank until the pre-swap join. No address goes into the HUD data.
pub(crate) fn capture(bank: u32, limit: usize, mut put: impl FnMut(u64, [f32; 16])) -> Option<Scene> {
    let before = table(bank)?;
    let (entry, zone, camera) = camera(&before)?;
    let id = zone.offset(engine::ID).read::<u64>()?;
    let vector = c_api::view(zone, bank).offset(engine::CHILDREN);
    let mut bounds = [0usize; 2];
    if !vector.read_slice(&mut bounds) {
        return None;
    }
    let n = extent(bounds[0], bounds[1], limit)?;
    let mut outside = 0;
    for i in 0..n {
        let at = Address::new(bounds[0]).offset(i * size_of::<Address>());
        if let Some((key, raw)) = child(at.read()?, zone, bank) {
            put(key, raw);
        } else {
            outside += 1;
        }
    }
    let mut after = [0usize; 2];
    (vector.read_slice(&mut after)
        && bounds == after
        && entry.read::<Address>()? == zone
        && zone.offset(engine::ID).read::<u64>()? == id
        && engine::view_index().read::<u32>()? == bank
        && table(bank)? == before)
        .then_some(Scene { camera, zone: id, outside })
}

/// The boundary checks do not read any game memory.
pub(crate) fn selftest() -> bool {
    let width = size_of::<Address>();
    extent(0, 0, 3) == Some(0)
        && extent(width, 4 * width, 3) == Some(3)
        && extent(width, 5 * width, 3).is_none()
        && extent(width, width - 1, 3).is_none()
        && extent(width, 2 * width + 1, 3).is_none()
        && extent(0, width, 3).is_none()
        && allowed(0, false)
        && allowed(0, true)
        && !allowed(240, false)
        && allowed(240, true)
}

/// Independent serial oracle using the display module's existing inverse and composition.
/// The helper never calls this or any other gate callback.
pub(crate) fn reference(camera: &[f32; 16], item: Option<&[f32; 16]>) -> Option<Reference> {
    let mut source = Pose::default();
    let mut view = Pose::default();
    c_api::pose_from(camera.as_ptr(), &mut source);
    if c_api::picture_inverse(&source, &mut view) == 0 {
        return None;
    }
    let mut out = view;
    if let Some(raw) = item {
        c_api::pose_from(raw.as_ptr(), &mut source);
        c_api::picture_compose(&source, &view, &mut out);
    }
    Some((out.r, out.t, c_api::norm(&out.t)))
}
