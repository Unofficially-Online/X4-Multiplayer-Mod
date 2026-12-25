//! The hook in HoloMap's vtable slot 915: X4's preparation on a step frame, nothing on a frame drawn between two
//! steps. A step frame is the first preparation of that holo map at a new gate tick (the midstep replays slot 10
//! with the tick one lower, render-only frames keep it), or the first after FLOOR_MS.
use core::sync::atomic::Ordering::Relaxed;

use x4::c::Opaque;
use x4::{Address, gate, image, os};

use super::state::{Kind, STATE};
use super::types::{
    DEFAULT_HUD_STRIDE, DEFAULT_MAP_STRIDE, FLOOR_MS, HEAVY_DRAW_ALWAYS_US, HEAVY_DRAW_WITH_SLOW_STEP_US,
    HEAVY_MAP_STRIDE, MAP_STRIDE_AUTO, MAP_STRIDE_LEGACY, MAX_HUD_STRIDE, MAX_STEP_SAMPLE_US, MODE_ALL,
    MODE_OFF, SLOW_STEP_US,
};
use super::x4_needs::{BEHAVIOR, CAMERA_CONTROLLER, MAP_CONTROLLER_VT, PREPARE};
use crate::perf::v3_faction_picture;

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

/// Parse `X4MP_HOLO_MAP_STRIDE`: unset or `"auto"` -> adaptive (`MAP_STRIDE_AUTO`), `"0"` -> legacy `map_kept`,
/// `"1".."16"` -> fixed map step stride; malformed text falls back to adaptive (`MAP_STRIDE_AUTO`).
pub fn parse_map_stride(raw: &[u8]) -> u64 {
    let trimmed = raw.trim_ascii();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(b"auto") {
        return MAP_STRIDE_AUTO;
    }
    let mut value = 0u64;
    for &b in trimmed {
        if !b.is_ascii_digit() {
            return MAP_STRIDE_AUTO;
        }
        value = value.saturating_mul(10).saturating_add(u64::from(b - b'0'));
    }
    if value <= MAX_HUD_STRIDE { value } else { MAP_STRIDE_AUTO }
}

/// Compute the effective map holo-map stride for this call, or `None` for legacy `map_kept` (never skip).
/// Pure and client-local: never inspects or mutates simulation state.
pub fn effective_map_stride(cfg: u64, mode: u32, step_us: u64, last_draw_us: u64) -> Option<u64> {
    if cfg == MAP_STRIDE_LEGACY {
        return if mode == MODE_ALL { Some(1) } else { None };
    }
    if cfg == MAP_STRIDE_AUTO {
        let heavy = (step_us > SLOW_STEP_US && last_draw_us >= HEAVY_DRAW_WITH_SLOW_STEP_US)
            || last_draw_us >= HEAVY_DRAW_ALWAYS_US;
        return Some(if heavy { HEAVY_MAP_STRIDE } else { DEFAULT_MAP_STRIDE });
    }
    Some(cfg.clamp(1, MAX_HUD_STRIDE))
}

/// Smooth a newly measured step duration `sample_us` into the previous EWMA `prev_us`.
fn smooth_step_us(prev_us: u64, sample_us: u64) -> u64 {
    if sample_us == 0 || sample_us > MAX_STEP_SAMPLE_US {
        return prev_us;
    }
    if prev_us == 0 { sample_us } else { (prev_us.saturating_mul(3).saturating_add(sample_us)) / 4 }
}

/// Update client-local step-interval EWMA when `tick` advances and return the current smoothed step duration (us).
fn observe_step_us(tick: u64, now: i64, per_us: u64) -> u64 {
    let prev_tick = STATE.last_step_tick.load(Relaxed);
    let prev_us = STATE.step_us.load(Relaxed);
    if tick == prev_tick {
        return prev_us;
    }
    let prev_qpc = STATE.last_step_qpc.load(Relaxed);
    STATE.last_step_tick.store(tick, Relaxed);
    STATE.last_step_qpc.store(now, Relaxed);
    if prev_tick == 0 || tick < prev_tick || prev_qpc == 0 {
        return prev_us;
    }
    let dt_ticks = tick.wrapping_sub(prev_tick);
    let dt_qpc = now.wrapping_sub(prev_qpc);
    if dt_ticks == 0 || dt_qpc <= 0 {
        return prev_us;
    }
    let sample_us = (dt_qpc as u64) / per_us.max(1) / dt_ticks;
    let next = smooth_step_us(prev_us, sample_us);
    STATE.step_us.store(next, Relaxed);
    next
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

/// The hook: skip in-between frames, HUD stride frames, and adaptive map stride frames, else run X4's preparation.
pub extern "C" fn prepare(holomap: Opaque, camera: Opaque) {
    let original = PREPARE.as_c_fn::<Prepare>();
    let mode = STATE.mode.load(Relaxed);
    let kind = kind_of(holomap);
    if mode == MODE_OFF || !gate::active() || gate::boot_phase() != 3 || holomap.is_null() || camera.is_null()
    {
        run(original, holomap, camera, kind, None, false, 1);
        return;
    }
    let tick = gate::tick();
    let now = os::performance_counter();
    let per_ms = STATE.per_ms.load(Relaxed);
    let per_us = (per_ms / 1000).max(1) as u64;
    let step_us = observe_step_us(tick, now, per_us);
    let is_map = map_camera(camera);
    let stride = if is_map {
        let cfg = STATE.map_stride_cfg.load(Relaxed);
        let last_draw_us = STATE.last_map_draw_us.load(Relaxed);
        match effective_map_stride(cfg, mode, step_us, last_draw_us) {
            Some(s) => {
                STATE.map_stride_now.store(s, Relaxed);
                s
            }
            None => {
                STATE.map_stride_now.store(0, Relaxed);
                STATE.map_kept.fetch_add(1, Relaxed);
                run(original, holomap, camera, kind, Some(now), true, per_us);
                return;
            }
        }
    } else {
        STATE.hud_stride.load(Relaxed).max(1)
    };
    let Some(map) = map_of(holomap) else {
        STATE.untracked.fetch_add(1, Relaxed);
        run(original, holomap, camera, kind, Some(now), is_map, per_us);
        return;
    };
    let floor = per_ms.saturating_mul(FLOOR_MS);
    let seen = map.qpc.load(Relaxed);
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
    run(original, holomap, camera, kind, Some(now), is_map, per_us);
}

/// X4's preparation, counted and timed under its behaviour kind (reusing `begin` when already sampled). On a helper that
/// draws for a player with an own company the scene is only noted (`X4MP_V3_FACTION_PICTURE`): slot 10 draws it.
fn run(
    original: Prepare,
    holomap: Opaque,
    camera: Opaque,
    kind: Option<&'static Kind>,
    begin: Option<i64>,
    is_map: bool,
    per_us: u64,
) {
    if v3_faction_picture::maps::note(holomap, camera) {
        return;
    }
    let timed = kind.is_some() || is_map;
    let start = if timed { begin.unwrap_or_else(os::performance_counter) } else { 0 };
    v3_faction_picture::map_scene(|| original(holomap, camera));
    if timed {
        let elapsed_qpc = os::performance_counter().wrapping_sub(start) as u64;
        if is_map {
            STATE.last_map_draw_us.store(elapsed_qpc / per_us.max(1), Relaxed);
        }
        if let Some(kind) = kind {
            kind.drawn.fetch_add(1, Relaxed);
            kind.ticks.fetch_add(elapsed_qpc, Relaxed);
        }
    }
}

/// X4's preparation of a scene that was due on the helper, on the frame thread in slot 10.
pub(crate) fn draw_scene(holomap: Opaque, camera: Opaque) {
    let per_us = (STATE.per_ms.load(Relaxed) / 1000).max(1) as u64;
    run(PREPARE.as_c_fn::<Prepare>(), holomap, camera, kind_of(holomap), None, map_camera(camera), per_us);
}

/// `holomap` was due but not drawn: it is due again at its next preparation, as one never seen (its address may be
/// another scene's by then).
pub(crate) fn forget_scene(holomap: Opaque) {
    let at = holomap.value() as u64;
    if let Some(map) = STATE.maps.iter().find(|map| at != 0 && map.at.load(Relaxed) == at) {
        map.qpc.store(0, Relaxed);
    }
}

/// Forget every tracked holo map (a closed menu's address may be reused): at the install and the restore.
pub fn forget() {
    for map in &STATE.maps {
        map.at.store(0, Relaxed);
        map.tick.store(0, Relaxed);
        map.qpc.store(0, Relaxed);
    }
    STATE.last_map_draw_us.store(0, Relaxed);
    STATE.last_step_tick.store(0, Relaxed);
    STATE.last_step_qpc.store(0, Relaxed);
    STATE.step_us.store(0, Relaxed);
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
    fn parse_map_stride_auto_legacy_and_explicit() {
        assert_eq!(parse_map_stride(b""), MAP_STRIDE_AUTO);
        assert_eq!(parse_map_stride(b"auto"), MAP_STRIDE_AUTO);
        assert_eq!(parse_map_stride(b"AUTO"), MAP_STRIDE_AUTO);
        assert_eq!(parse_map_stride(b"0"), MAP_STRIDE_LEGACY);
        assert_eq!(parse_map_stride(b"1"), 1);
        assert_eq!(parse_map_stride(b"2"), 2);
        assert_eq!(parse_map_stride(b"3"), 3);
        assert_eq!(parse_map_stride(b"16"), 16);
        assert_eq!(parse_map_stride(b"17"), MAP_STRIDE_AUTO);
        assert_eq!(parse_map_stride(b"bad"), MAP_STRIDE_AUTO);
    }

    #[test]
    fn effective_map_stride_adapts_under_load_and_recovers() {
        // Legacy opt-out (0): mode 1 keeps every map draw (None), mode 2 uses step-only (Some(1)).
        assert_eq!(effective_map_stride(MAP_STRIDE_LEGACY, 1, 16_667, 2_000), None);
        assert_eq!(effective_map_stride(MAP_STRIDE_LEGACY, MODE_ALL, 16_667, 2_000), Some(1));

        // Explicit numeric override works identically in mode 1 and mode 2.
        assert_eq!(effective_map_stride(2, 1, 25_000, 5_000), Some(2));
        assert_eq!(effective_map_stride(4, MODE_ALL, 16_667, 500), Some(4));

        // Adaptive default: stride 2 (30 Hz @ 60 Hz) under normal load (even in mode 1!).
        assert_eq!(effective_map_stride(MAP_STRIDE_AUTO, 1, 16_667, 1_100), Some(DEFAULT_MAP_STRIDE));
        // Escalates to stride 3 (20 Hz floor) when sim drops below 55 Hz with >= 1 ms map draw.
        assert_eq!(effective_map_stride(MAP_STRIDE_AUTO, 1, 19_000, 1_100), Some(HEAVY_MAP_STRIDE));
        // Does NOT escalate when map draw is trivial (< 1 ms) even if sim dipped.
        assert_eq!(effective_map_stride(MAP_STRIDE_AUTO, 1, 19_000, 400), Some(DEFAULT_MAP_STRIDE));
        // Escalates immediately for heavy >= 3 ms map draws (e.g., Threadripper galaxy map).
        assert_eq!(effective_map_stride(MAP_STRIDE_AUTO, 1, 16_667, 3_200), Some(HEAVY_MAP_STRIDE));
        // Recovers cleanly to stride 2 once step rate returns >= 55 Hz and draw cost drops.
        assert_eq!(effective_map_stride(MAP_STRIDE_AUTO, 1, 16_667, 1_100), Some(DEFAULT_MAP_STRIDE));

        // EWMA step-interval smoother ignores pause/loading outliers (> 250 ms).
        assert_eq!(smooth_step_us(0, 16_667), 16_667);
        assert_eq!(smooth_step_us(16_667, 500_000), 16_667);
        assert_eq!(smooth_step_us(16_667, 20_667), 17_667);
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
        // Stride 1 (X4MP_HOLO_HUD_STRIDE=1 or X4MP_HOLO_MAP_STRIDE=1): skip same tick only.
        assert_eq!(decide(1000, 10, 10, 1, 10_000, floor), Decision::Skip);
        assert_eq!(decide(1000, 10, 11, 1, 26_000, floor), Decision::Draw);
    }

    /// A scene left out in its due step is drawn at its next preparation.
    #[test]
    fn a_forgotten_scene_is_due_again() {
        let scene = Opaque::of_value(0x7777_0000);
        let map = map_of(scene).expect("room");
        map.tick.store(10, Relaxed);
        map.qpc.store(1000, Relaxed);
        assert_eq!(decide(map.qpc.load(Relaxed), 10, 11, 2, 1001, 50_000), Decision::Skip);
        forget_scene(scene);
        assert_eq!(decide(map.qpc.load(Relaxed), 10, 11, 2, 1001, 50_000), Decision::Draw);
        map.at.store(0, Relaxed);
    }

    #[test]
    fn status_row_includes_map_stride_and_fits() {
        let mut buf = [0u8; 384];
        let mut row = x4::Row::begin(&mut buf);
        super::super::status_write::status(&mut row);
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii");
        assert!(text.contains("stride="), "row={text}");
        assert!(text.contains("mstride="), "row={text}");
    }
}
