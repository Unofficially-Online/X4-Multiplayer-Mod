//! The HIGHWAY_PLAYERS status row: calls by kind, answers, the records (live and used entries), why.
use core::sync::atomic::Ordering;

use x4::Row;

use super::c_api::{PLAYER_SLOTS, check_why, given, hand_installed, kept_out, seated_ship, why};
use super::records_find::is_live;
use super::ships_read::hangs_in_scene;
use super::state::STATE;
use super::types::RECORDS;

/// The row: live = the records that hold now, entries = the table's used entries (live or stale), of RECORDS.
pub fn write_status(row: &mut Row<'_>) -> i32 {
    let (live, entries) = STATE.lock.with_shared(|| {
        let mut live = 0u32;
        let mut entries = 0u32;
        for i in 0..RECORDS {
            let record = STATE.records.at(i);
            if !record.ship.is_null() {
                entries += 1;
                live += u32::from(is_live(&record));
            }
        }
        (live, entries)
    });
    let in_scene = (2..=PLAYER_SLOTS).filter(|&k| hangs_in_scene(seated_ship(k))).count();
    row.int("installed", STATE.installed.raw());
    row.key("calls");
    row.append_i64(STATE.calls[0].load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(STATE.calls[1].load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(STATE.calls[2].load(Ordering::SeqCst));
    row.i64("follow", STATE.follow.load(Ordering::SeqCst));
    row.i64("players", STATE.players.load(Ordering::SeqCst));
    row.i64("ids", STATE.ids.load(Ordering::SeqCst));
    row.i64("recorded", STATE.recorded.load(Ordering::SeqCst));
    row.i64("released", STATE.released.load(Ordering::SeqCst));
    row.i64("stale", STATE.stale.load(Ordering::SeqCst));
    row.i64("shared", STATE.shared.load(Ordering::SeqCst));
    row.i64("takes", STATE.takes.load(Ordering::SeqCst));
    row.i64("freed", STATE.freed.load(Ordering::SeqCst));
    row.i64("left", STATE.left.load(Ordering::SeqCst));
    row.uint("in_scene", in_scene as u32);
    row.int("hand", hand_installed());
    row.i64("kept_out", kept_out());
    row.i64("given", given());
    row.uint("live", live);
    row.key("entries");
    row.append_uint(entries);
    row.append_text("/");
    row.append_uint(RECORDS as u32);
    row.i64("table_full", STATE.full.load(Ordering::SeqCst));
    row.i64("no_highway", STATE.no_highway.load(Ordering::SeqCst));
    row.key("camera_local");
    row.append_i64(STATE.camera_local.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_hex_u64(u64::from(STATE.local_mask.load(Ordering::SeqCst) as u32));
    row.key("last_local");
    row.append_int(STATE.last_local_site.load(Ordering::SeqCst));
    for id in &STATE.last_local_ids {
        row.append_text(":");
        row.append_hex_u64(id.get());
    }
    row.append_text("@");
    row.append_i64(STATE.last_local_tick.load(Ordering::SeqCst));
    row.ctext("why", why());
    row.ctext("check", check_why());
    row.end()
}
