//! The traffic_pass value as appended to the region camera and join rows.
use x4::data::mass_traffic_object::proposed::{ON, RESTART};
use x4::{Row, float};

use super::c_api as c;
use super::types::{EVENTS, OFF, VIEW};

/// Show this pass before the renderer for each pair of counters.
fn pair(row: &mut Row<'_>, name: &str, count: extern "C" fn(u32) -> i64) {
    row.append_text(name).append_u64(count(1) as u64);
    row.append_text("/").append_u64(count(0) as u64);
}

/// The pass counters are displayed unsigned and the rebuild counters signed.
fn pass(row: &mut Row<'_>) {
    row.append_text(if c::mode.get() == VIEW { "view" } else { "observe" });
    row.append_text(",zones:").append_u64(c::zones.get() as u64);
    row.append_text(",calls:").append_u64(c::calls.get() as u64);
    pair(row, ",late:", c::late);
    pair(row, ",early:", c::early);
    pair(row, ",place:", c::placed);
    row.append_text("/").append_u64(c::place_skipped.get() as u64);
    row.append_text(",turned:").append_i64(c::turned_righted.get());
    row.append_text("/").append_i64(c::turned_kept.get());
    row.append_text("/").append_i64(c::turned_left.get());
    row.append_text("/").append_i64(c::turned_full.get());
    row.append_text("/").append_i64(float::to_i64_c(c::turned_metres.get()));
    row.append_text("@").append_i64(c::turned_step.get());
    pair(row, ",filter:", c::filtered);
    row.append_text("/").append_u64(c::filter_skipped.get() as u64);
    row.append_text(",draw_skip:").append_u64(c::draw_skipped.get() as u64);
    row.append_text(",relative:").append_u64(c::relative.get() as u64);
    row.append_text(",grown:").append_u64(c::grown.get() as u64);
    row.append_text(",near:").append_u64(c::near_count.get() as u64);
    row.append_text("/").append_u64(c::near_apart.get() as u64);
    row.append_text(",rebuild:").append_i64(c::rebuild_tick.get());
    row.append_text("/").append_i64(c::rebuilt.get());
    row.append_text("/").append_i64(c::rebuild_networks.get());
    row.append_text(",render:").append_i64(c::render_calls());
    row.append_text("/").append_i64(c::render_held());
    row.append_text("/").append_i64(c::render_full());
    row.append_text(",still:").append_i64(i64::from(c::still.get()));
    row.append_text("/").append_i64(c::render_kept());
    row.append_text("/").append_i64(c::render_met());
    row.append_text(",own:").append_i64(c::render_own());
    row.append_text("/").append_i64(c::render_refused());
}

/// The quiet window and the network states exchanged during the join.
fn active(row: &mut Row<'_>) {
    row.append_text(",quiet:").append_u64(c::quiet_from());
    row.append_text("-").append_u64(c::quiet_to());
    row.append_text("/").append_i64(c::quiet_checks.get());
    row.append_text("/").append_i64(c::quiet_offs.get());
    row.append_text("/").append_u64(c::quiet_holds());
    row.append_text(",active:").append_uint(c::note_count.get());
    row.append_text("/").append_uint(c::received_count.get());
    row.append_text("/").append_i64(c::switched.get());
    row.append_text("/").append_i64(c::extra.get());
    row.append_text("/").append_i64(c::mismatch.get());
    row.append_text("/").append_i64(c::built.get());
    row.append_text("/").append_i64(c::unbuilt.get());
    row.append_text("/").append_i64(c::tries.get());
    row.append_text("/").append_i64(c::active_wait_ms.get());
}

/// Sample the current flags in restart/on order, then append the watch's recorded events.
fn watch(row: &mut Row<'_>) {
    row.append_text(",watch:").append_i64(c::checks.get());
    row.append_text("/").append_i64(c::ready_count.get());
    row.append_text("/").append_i64(c::passes.get());
    row.append_text("/").append_i64(c::nopoint.get());
    row.append_text(":");
    let mut index = 0;
    while index < c::watch_len.get() {
        let marked = c::watched_object(index).offset(RESTART).read::<u8>().unwrap_or(9);
        let on = c::watched_object(index).offset(ON).read::<u8>().unwrap_or(9);
        if index != 0 {
            row.append_text(".");
        }
        row.append_uint(u32::from(marked)).append_uint(u32::from(on));
        index += 1;
    }
    for k in 0..c::event_count().min(EVENTS) {
        let event = c::event(k);
        row.append_text(if k == 0 { ",ev=" } else { ";" });
        row.append_u64(event.tick);
        row.append_text(".").append_uint(u32::from(event.stage));
        row.append_text(".").append_uint(u32::from(event.on));
        row.append_text(".").append_uint(u32::from(event.marked));
        row.append_text(".").append_uint(u32::from(event.ready));
        row.append_text(".").append_uint(event.thread % 1000);
    }
}

/// The C caller uses the buffer directly, including a truncated row.
pub fn write(row: &mut Row<'_>) {
    if c::mode.get() == OFF {
        row.append_text("off");
        return;
    }
    pass(row);
    active(row);
    if !c::watched().is_null() {
        watch(row);
    }
}
