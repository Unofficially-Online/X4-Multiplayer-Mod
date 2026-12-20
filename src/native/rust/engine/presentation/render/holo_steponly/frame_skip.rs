//! The hook in HoloMap's vtable slot 915: X4's preparation on a step frame, nothing on a frame drawn between two
//! steps. A step frame is the first preparation of that holo map at a new gate tick (the midstep replays slot 10
//! with the tick one lower, render-only frames keep it), or the first after FLOOR_MS.
use core::sync::atomic::Ordering::Relaxed;

use x4::c::Opaque;
use x4::{Address, gate, image, os};

use super::state::{Kind, STATE};
use super::types::{DEFAULT_HUD_STRIDE, FLOOR_MS, MAX_HUD_STRIDE, MODE_ALL, MODE_OFF};
use super::x4_needs::{BEHAVIOR, CAMERA_CONTROLLER, MAP_CONTROLLER_VT, PREPARE};

/// Decision for one tracked holo-map preparation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    /// Run X4's preparation normally (first draw or stride elapsed).
    Draw,
    /// Run X4's preparation because `FLOOR_MS` elapsed since the last draw.
    Floor,
    /// Skip X4's preparation and reuse the existing offscreen render target.
    Skip,
}

/// Parse `X4MP_HOLO_HUD_STRIDE` (`1` = midstep-only, `2` = default every 2nd step, `3` = every 3rd step, ...).
pub fn parse_stride(raw: &[u8]) -> u64 {
    if raw.is_empty() {
        return DEFAULT_HUD_STRIDE;
    }
    let mut value = 0u64;
    for &b in raw {
        if !b.is_ascii_digit() {
            return DEFAULT_HUD_STRIDE;
        }
        value = value.saturating_mul(10).saturating_add(u64::from(b - b'0'));
    }
    if (1..=MAX_HUD_STRIDE).contains(&value) { value } else { DEFAULT_HUD_STRIDE }
}

/// Decide whether to draw, force-draw via floor, or skip a tracked holo map.
#[inline]
fn decide(seen: i64, last_tick: u64, tick: u64, stride: u64, now: i64, floor: i64) -> Decision {
    if seen == 0 {
        return Decision::Draw;
    }
    if tick.wrapping_sub(last_tick) < stride {
        if now.wrapping_sub(seen) < floor { Decision::Skip } else { Decision::Floor }
    } else {
        Decision::Draw
    }
}

/// X4's preparation: (holomap, camera).
pub type Prepare = extern "C" fn(Opaque, Opaque);

/// The 9.00 RVA of the vtable of the object at `object` (0: null or unreadable).
fn vt_of(object: usize) -> u32 {
    if object == 0 {
        return 0;
    }
    match Address::new(object).read::<usize>() {
        Some(vt) if vt != 0 => image::r(vt as *const u8),
        _ => 0,
    }
}

/// The camera belongs to a map menu (its movement controller is a HoloMapCameraMovementController).
fn map_camera(camera: Opaque) -> bool {
    let controller = Address::new(camera.value()).offset(CAMERA_CONTROLLER).read::<usize>().unwrap_or(0);
    vt_of(controller) == MAP_CONTROLLER_VT
}

/// The counters of the holo map's behaviour kind (the first free entry claims it; None when all are taken).
fn kind_of(holomap: Opaque) -> Option<&'static Kind> {
    let behavior = Address::new(holomap.value()).offset(BEHAVIOR).read::<usize>().unwrap_or(0);
    let vt = vt_of(behavior);
    for kind in &STATE.kinds {
        let now = kind.vt.load(Relaxed);
        if now == vt {
            return Some(kind);
        }
        if now == 0 && kind.vt.compare_exchange(0, vt, Relaxed, Relaxed).is_ok() {
            return Some(kind);
        }
    }
    None
}

/// The table entry of `holomap` (claimed if new; None when the table is full).
fn map_of(holomap: Opaque) -> Option<&'static super::state::Map> {
    let at = holomap.value() as u64;
    let mut free = None;
    for map in &STATE.maps {
        let now = map.at.load(Relaxed);
        if now == at {
            return Some(map);
        }
        if now == 0 && free.is_none() {
            free = Some(map);
        }
    }
    let map = free?;
    map.at.compare_exchange(0, at, Relaxed, Relaxed).ok().map(|_| map)
}

/// The hook: skip in-between frames and HUD stride frames, else run X4's preparation, timed.
pub extern "C" fn prepare(holomap: Opaque, camera: Opaque) {
    let original = PREPARE.as_c_fn::<Prepare>();
    let mode = STATE.mode.load(Relaxed);
    let kind = kind_of(holomap);
    if mode == MODE_OFF || !gate::active() || gate::boot_phase() != 3 || holomap.is_null() || camera.is_null()
    {
        run(original, holomap, camera, kind, None);
        return;
    }
    let is_map = map_camera(camera);
    if mode != MODE_ALL && is_map {
        STATE.map_kept.fetch_add(1, Relaxed);
        run(original, holomap, camera, kind, None);
        return;
    }
    let Some(map) = map_of(holomap) else {
        STATE.untracked.fetch_add(1, Relaxed);
        run(original, holomap, camera, kind, None);
        return;
    };
    let tick = gate::tick();
    let now = os::performance_counter();
    let floor = STATE.per_ms.load(Relaxed).saturating_mul(FLOOR_MS);
    let seen = map.qpc.load(Relaxed);
    let stride = if is_map { 1 } else { STATE.hud_stride.load(Relaxed).max(1) };
    match decide(seen, map.tick.load(Relaxed), tick, stride, now, floor) {
        Decision::Skip => {
            if let Some(kind) = kind {
                kind.skipped.fetch_add(1, Relaxed);
            }
            return;
        }
        Decision::Floor => {
            STATE.floor.fetch_add(1, Relaxed);
        }
        Decision::Draw => {}
    }
    map.tick.store(tick, Relaxed);
    map.qpc.store(now, Relaxed);
    run(original, holomap, camera, kind, Some(now));
}

/// X4's preparation, counted and timed under its behaviour kind (reusing `begin` when already sampled).
fn run(original: Prepare, holomap: Opaque, camera: Opaque, kind: Option<&'static Kind>, begin: Option<i64>) {
    let start = if kind.is_some() { begin.unwrap_or_else(os::performance_counter) } else { 0 };
    original(holomap, camera);
    if let Some(kind) = kind {
        kind.drawn.fetch_add(1, Relaxed);
        kind.ticks.fetch_add(os::performance_counter().wrapping_sub(start) as u64, Relaxed);
    }
}

/// Forget every tracked holo map (a closed menu's address may be reused): at the install and the restore.
pub fn forget() {
    for map in &STATE.maps {
        map.at.store(0, Relaxed);
        map.tick.store(0, Relaxed);
        map.qpc.store(0, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stride_defaults_and_clamps() {
        assert_eq!(parse_stride(b""), 2);
        assert_eq!(parse_stride(b"1"), 1);
        assert_eq!(parse_stride(b"2"), 2);
        assert_eq!(parse_stride(b"3"), 3);
        assert_eq!(parse_stride(b"16"), 16);
        assert_eq!(parse_stride(b"0"), 2);
        assert_eq!(parse_stride(b"17"), 2);
        assert_eq!(parse_stride(b"abc"), 2);
    }

    #[test]
    fn hud_stride_and_floor_decisions() {
        let floor = 50_000;
        // First draw always runs so render targets initialize.
        assert_eq!(decide(0, 0, 0, 2, 1000, floor), Decision::Draw);
        // Stride 2 HUD: skip same tick and tick+1 while under floor, draw at tick+2.
        assert_eq!(decide(1000, 10, 10, 2, 10_000, floor), Decision::Skip);
        assert_eq!(decide(1000, 10, 11, 2, 26_000, floor), Decision::Skip);
        assert_eq!(decide(1000, 10, 12, 2, 42_000, floor), Decision::Draw);
        // Floor guarantees >= 20 Hz even when steps stall or dip.
        assert_eq!(decide(1000, 10, 11, 2, 51_000, floor), Decision::Floor);
        // Stride 1 (fullscreen map or X4MP_HOLO_HUD_STRIDE=1): skip same tick only.
        assert_eq!(decide(1000, 10, 10, 1, 10_000, floor), Decision::Skip);
        assert_eq!(decide(1000, 10, 11, 1, 26_000, floor), Decision::Draw);
    }
}
