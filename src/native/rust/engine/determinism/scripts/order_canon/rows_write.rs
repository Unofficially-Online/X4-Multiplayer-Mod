//! The pick rows of the window (ORDER_CANON_ROW) and the ORDER_CANON status row.
use core::sync::atomic::Ordering;

use x4::{Address, OwnCells, Row, gate};

use super::c_api::row_name;
use super::state::STATE;
use super::types::{PHASE_ADMITTED, RING, ROW_NAME_BYTES, RowCells, SHOWN};

/// The mode names of the status row, by mode.
const MODES: [&str; 3] = ["off", "observe", "canonical"];

/// The ring, when this tick is in the row window (C's oc_in_window).
pub fn ring_in_window() -> Option<OwnCells<RowCells, RING>> {
    let ring = STATE.ring.get()?;
    let in_window = STATE.window_to.get() != 0
        && gate::active()
        && gate::boot_phase() == PHASE_ADMITTED
        && gate::tick() >= STATE.window_from.get()
        && gate::tick() <= STATE.window_to.get();
    if in_window { Some(ring) } else { None }
}

/// One pick row (C's oc_note): claimed, cleared, filled with the first shown macros and their IDs, published.
pub fn write_note(ring: &OwnCells<RowCells, RING>, site: u32, macros: &[u64], moved: bool) {
    let index = STATE.rows.fetch_add(1, Ordering::SeqCst);
    let row = &ring.rows()[(index as u64 % RING as u64) as usize];
    row.ready.swap(-1, Ordering::SeqCst);
    row.ptr.set([0; SHOWN]);
    row.name.set([[0; ROW_NAME_BYTES]; SHOWN]);
    row.tick.set(gate::tick());
    row.site.set(site);
    row.count.set(macros.len() as u32);
    row.moved.set(u8::from(moved));
    for (i, &macro_object) in macros.iter().enumerate().take(SHOWN) {
        row.ptr.set_at(i, macro_object);
        let mut name = [0u8; ROW_NAME_BYTES];
        row_name(Address::new(macro_object as usize), &mut name);
        row.name.set_at(i, name);
    }
    row.ready.swap(index, Ordering::SeqCst);
}

/// The bytes of a zero-ended name before its zero (the whole buffer when it has none).
fn name_text(name: &[u8]) -> &[u8] {
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    &name[..end]
}

/// Row `index` of the window (C's oc_row after its first checks: the ring exists, `index` is below `count`): 0 when
/// the row is being written or does not fit.
pub fn write_row(row: &mut Row<'_>, ring: &OwnCells<RowCells, RING>, index: u64, count: i64) -> i32 {
    if count > RING as i64 && index < (count - RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return row.end();
    }
    let r = &ring.rows()[(index % RING as u64) as usize];
    if r.ready.load(Ordering::SeqCst) != index as i64 {
        return 0;
    }
    row.u64("index", index);
    row.u64("tick", r.tick.get());
    row.hex("site", r.site.get());
    row.uint("count", r.count.get());
    row.uint("moved", u32::from(r.moved.get()));
    row.key("macros");
    if !row.fits() {
        return 0;
    }
    for i in 0..SHOWN.min(r.count.get() as usize) {
        row.append_text(if i > 0 { "," } else { "" });
        let name = r.name.at(i);
        if name[0] != 0 {
            row.append_chars(name_text(&name));
        } else {
            row.append_text("?");
        }
        row.append_text("@");
        row.append_hex_u64(r.ptr.at(i));
        if !row.fits() {
            return 0;
        }
    }
    row.length()
}

/// The ORDER_CANON status row.
pub fn write_status(row: &mut Row<'_>) -> i32 {
    let mode = STATE.mode.get().0;
    row.int("installed", STATE.installed.raw());
    row.text("mode", MODES[if (0..3).contains(&mode) { mode as usize } else { 0 }]);
    row.u64("frame", gate::tick());
    row.u64("picks", STATE.picks_seen.get());
    row.u64("moved", STATE.moved.get());
    row.key("less");
    row.append_u64(STATE.less_ware.get());
    row.append_text("/");
    row.append_u64(STATE.less_macro.get());
    row.key("inverted");
    row.append_u64(STATE.inverted_ware.get());
    row.append_text("/");
    row.append_u64(STATE.inverted_macro.get());
    row.i64("rows", STATE.rows.load(Ordering::SeqCst));
    row.key("window");
    row.append_u64(STATE.window_from.get());
    row.append_text("-");
    row.append_u64(STATE.window_to.get());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.key("orgsub");
    row.append_u64(u64::from(STATE.orgsub_done.get() != 0));
    row.append_text("/");
    row.append_u64(STATE.orgsub_calls.load(Ordering::SeqCst) as u64);
    row.end()
}
