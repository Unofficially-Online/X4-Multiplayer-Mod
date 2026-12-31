//! The scenes= value of the REGION_CAMERA row and the VIEW_SCENE_ASK rows (C's view_scenes/status.h and
//! vsc_ask_text).
use core::sync::atomic::Ordering;

use x4::data::{component, physics_scene};
use x4::{Address, Row};

use super::state::STATE;
use super::types::*;

/// The runtime ID of a held scene's anchor zone, 0 when unreadable.
fn anchor_id(entry: &Entry) -> u64 {
    let scene = entry.scene.get();
    if scene.is_null() {
        return 0;
    }
    match scene.offset(physics_scene::proposed::ANCHOR).read::<Address>() {
        Some(zone) if !zone.is_null() => zone.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0),
        _ => 0,
    }
}

/// The view point (1-based) holding an entry, 0 when it serves no sector.
fn holder(entry: &Entry) -> u32 {
    if entry.sector.get().is_null() { 0 } else { entry.view.get().wrapping_add(1) }
}

/// The scenes= value; slots: and anchors: show the first three entries only (C's vsc_status, one snprintf).
pub fn status_write(row: &mut Row<'_>) {
    let mut anchors = [0u64; ENTRIES];
    for (k, entry) in STATE.entries.iter().enumerate() {
        anchors[k] = anchor_id(entry);
    }
    let entries = &STATE.entries;
    row.append_int(STATE.active.load(Ordering::Relaxed));
    row.append_text(",slots:").append_uint(holder(&entries[0]));
    row.append_text("/").append_uint(holder(&entries[1]));
    row.append_text("/").append_uint(holder(&entries[2]));
    row.append_text(",anchors:").append_hex_u64(anchors[0]);
    row.append_text("/").append_hex_u64(anchors[1]);
    row.append_text("/").append_hex_u64(anchors[2]);
    row.append_text(",steps:").append_u64(STATE.steps.get());
    row.append_text(",moves:").append_u64(STATE.moves.get());
    row.append_text(",rebases:").append_u64(STATE.rebases.get());
    row.append_text(",assigns:").append_u64(STATE.assigns.get());
    row.append_text(",releases:").append_u64(STATE.releases.get());
    row.append_text(",early:").append_u64(STATE.early.get());
    row.append_text(",blocked:").append_u64(STATE.blocked_ticks.get());
    row.append_text("/").append_uint(STATE.blocked_now.get());
    row.append_text(",follows:").append_u64(STATE.follows.get());
    row.append_text(",pre:").append_u64(STATE.pre.get());
    row.append_text("/").append_u64(super::c_api::view_refresh_holds());
    row.append_text(",a:").append_uint(holder(&STATE.a));
    row.append_text("/").append_u64(STATE.pins.get());
    row.append_text("/").append_u64(STATE.unpins.get());
    row.append_text("/").append_u64(STATE.lazy.get());
    row.append_text("/").append_u64(STATE.keeps.get());
    row.append_text("/").append_u64(STATE.anchor_skips.get());
    row.append_text(",anchor:").append_text(if STATE.anchor_latch.is_set() { "latch" } else { "native" });
    row.append_text("/").append_u64(STATE.anchor_camera.get());
    row.append_text("/").append_u64(STATE.anchor_home.get());
    row.append_text(",pin:").append_u64(STATE.pins_latch.get());
    row.append_text("/").append_u64(STATE.pins_ask.get());
    row.append_text("/").append_u64(STATE.anchor_ask.get());
    row.append_text(",fpc:").append_i64(STATE.fpc_moved.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.fpc_inner.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.fpc_none.load(Ordering::Relaxed));
    row.append_text(",lazyb:").append_u64(STATE.lazy_b.get());
    row.append_text("/").append_u64(STATE.lazy_none.get());
    row.append_text(",scoped:").append_u64(STATE.scoped_home.get());
    row.append_text("/").append_u64(STATE.scoped_other.get());
    row.append_text(",table_camera:").append_u64(STATE.table_camera.get());
    row.append_text("/").append_u64(STATE.table_camera_tick.get());
    row.append_text(",arrival:").append_u64(STATE.arrivals.get());
    row.append_text("/").append_u64(STATE.arrival_made.get());
    row.append_text(",akeep:").append_i64(i64::from(STATE.a_keep_on.raw()));
    row.append_text("/").append_u64(STATE.a_keeps.get());
    let made = entries.iter().filter(|entry| !entry.scene.get().is_null()).count();
    row.append_text(",made:").append_uint(made as u32);
    row.append_text("/").append_u64(STATE.grown.get());
    row.append_text("/").append_u64(STATE.returns.get());
    row.append_text("/").append_u64(STATE.synced.get());
}

/// A row's cue up to its terminator.
fn cue_of(row: &Ask) -> &[u8] {
    let end = row.cue.iter().position(|&byte| byte == 0).unwrap_or(CUE_BYTES);
    &row.cue[..end]
}

/// The ask rows not read yet as lines, for gate.mpp_notice_rows: the bytes written (C's vsc_ask_text).
pub fn asks_write(out: &mut [u8]) -> usize {
    let mut n = 0usize;
    if let Some(first) = out.first_mut() {
        *first = 0;
    }
    while STATE.ask_read.get() < STATE.ask_count.get() && n + 360 < out.len() {
        let r = STATE.asks.at(STATE.ask_read.get() as usize);
        STATE.ask_read.bump();
        let mut row = Row::begin(&mut out[n..]);
        row.word("VIEW_SCENE_ASK");
        row.u64("tick", r.tick);
        row.uint("slot", r.scope);
        row.text("kind", if r.home != 0 { "home" } else { "other" });
        row.ctext("x4", r.native);
        row.hex_u64("zone", r.zone);
        row.hex_u64("sector", r.sector);
        row.hex_u64("own_sector", r.own);
        row.chars("cue", cue_of(&r));
        row.key("chain");
        for (i, &rva) in r.rva.iter().enumerate().take(r.frames as usize) {
            if i != 0 {
                row.append_text(",");
            }
            row.append_hex(rva);
        }
        row.append_text(if r.frames != 0 { "" } else { "-" });
        row.append_text("\n");
        n += row.length() as usize;
    }
    n
}
