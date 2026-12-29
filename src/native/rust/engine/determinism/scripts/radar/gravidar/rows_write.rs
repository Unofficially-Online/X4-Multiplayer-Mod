//! The status rows: GRAVIDAR_KEY, GRAVIDAR_OVERLAP and the contact watch's rows (C's gravidar_key_status,
//! gravidar_overlap_status, gravidar_watch_row_text, gravidar_watch_set_text, gravidar_watch_status).
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{WATCH_RING, overlap};

/// The GRAVIDAR_KEY row: the switches, the frames and the keyed applies' counters.
pub fn key_status(row: &mut Row<'_>) -> c_int {
    let thread = &STATE.thread;
    let keys = &STATE.keys;
    row.int("armed", thread.key_all.load(Ordering::Relaxed))
        .int("time_sync", thread.time_sync.load(Ordering::Relaxed))
        .int("installed", STATE.unit_installed.get())
        .u64("frames", STATE.frames.get())
        .i64("keyed", keys.keyed.load(Ordering::Relaxed))
        .i64("unkeyed", keys.unkeyed.load(Ordering::Relaxed))
        .u64("time_syncs", thread.time_syncs.get())
        .u64("time_stale", thread.time_stale.get())
        .i64("time_failures", thread.time_failures.load(Ordering::Relaxed))
        .u64("boot_skipped", STATE.boot.skipped.get())
        .u64("boot_resets", STATE.boot.resets.get())
        .u64("boot_drains", STATE.boot.drains.get())
        .i64("failures", keys.failures.load(Ordering::Relaxed))
        .i64("created", keys.created.load(Ordering::Relaxed))
        .u64("time_again", thread.time_again.get())
        .int("again_armed", thread.again_armed.get())
        .u64("again_zeroed", thread.again_zeroed.get())
        .u64("again_busy", thread.again_busy.get())
        .u64("again_clock_ms", thread.again_clock_ms.get())
        .u64("early_clamped", thread.early_clamped.get())
        .u64("threads_ahead", thread.threads_ahead.get())
        .u64("threads_lead_ms", thread.threads_lead_ms.get())
        .u64("again_queue_dropped", thread.again_queue_dropped.get());
    row.end()
}

/// The name a mode has in the row.
fn mode_name(mode: i32) -> &'static str {
    match mode {
        overlap::PASS => "pass",
        overlap::EARLY => "early",
        overlap::BEFORE => "before",
        overlap::AFTER => "after",
        overlap::SHADOW => "shadow",
        _ => "off",
    }
}

/// The GRAVIDAR_OVERLAP row: the mode and the joins' waits, then the shadow's tail ('shadow'), the scan's and
/// that of a wait that went on, written by their own functions at the row's end; 0 when a part does not fit or
/// fails.
pub fn overlap_status(row: &mut Row<'_>) -> c_int {
    let state = &STATE.overlap;
    let mode = state.mode.load(Ordering::SeqCst);
    row.int("armed", mode)
        .text("mode", mode_name(mode))
        .int("pending", state.pending.get())
        .u64("kicks", state.kicks.get())
        .u64("joins", state.joins.get())
        .u64("wait_us", state.wait_us.get())
        .u64("sum_wait_us", state.sum_wait_us.get())
        .u64("idle", state.idle.get());
    if !row.fits() {
        return 0;
    }
    if mode == overlap::SHADOW {
        let mut written = 0;
        row.write_part(|out| {
            written = c_api::shadow_status(out);
            written
        });
        if written == 0 {
            return 0;
        }
    }
    let mut scanned = 0;
    row.write_part(|out| {
        scanned = c_api::scan_status(out);
        scanned
    });
    if scanned < 0 {
        return 0;
    }
    let mut worked = 0;
    row.write_part(|out| {
        worked = c_api::work_status(out);
        worked
    });
    if worked < 0 {
        return 0;
    }
    if state.first.load(Ordering::Relaxed) != 0 {
        row.text("first", "1");
    }
    row.end()
}

/// Rows written so far, and the first index still kept (older rows are evicted).
fn ring_window() -> (i64, i64) {
    let cursor = STATE.watch.cursor.load(Ordering::SeqCst);
    let ring = WATCH_RING as i64;
    (cursor, if cursor > ring { cursor - ring } else { 0 })
}

/// Watch row `index`: its tick, unit, ordinal and the eight sets' counts; an evicted row says so; 0 for a row
/// not written yet.
pub fn watch_row_text(index: u64, row: &mut Row<'_>) -> c_int {
    let (cursor, first_kept) = ring_window();
    if index as i64 >= cursor {
        return 0;
    }
    if cursor > WATCH_RING as i64 && index < first_kept as u64 {
        row.u64("index", index).text("evicted", "1");
        return row.end();
    }
    let at = (index % WATCH_RING as u64) as usize;
    STATE.watch.ring.with_mut(|ring| {
        let r = &ring[at];
        row.u64("index", index)
            .u64("tick", r.tick)
            .hex64("unit", r.unit)
            .u64("ord", r.ordinal)
            .uint("ok", r.ok)
            .key("counts");
        for (k, set) in r.sets.iter().enumerate() {
            if k != 0 {
                row.append_text("/");
            }
            row.append_uint(set.count);
        }
    });
    row.end()
}

/// Watch row `index`'s set `set` as s:/c:/u: keys (u: runtime IDs, local to this client); 0 for a set past 7,
/// a row not written yet or evicted.
pub fn watch_set_text(index: u64, set: u32, row: &mut Row<'_>) -> c_int {
    const KINDS: [u8; 3] = [b's', b'c', b'u'];
    let (cursor, first_kept) = ring_window();
    if set > 7 || index as i64 >= cursor || (cursor > WATCH_RING as i64 && index < first_kept as u64) {
        return 0;
    }
    let at = (index % WATCH_RING as u64) as usize;
    STATE.watch.ring.with_mut(|ring| {
        let s = &ring[at].sets[set as usize];
        row.u64("index", index)
            .uint("set", set)
            .uint("present", s.present)
            .uint("count", s.count)
            .key("keys");
        for i in 0..s.count as usize {
            row.append_text(if i != 0 { "," } else { "" });
            row.append_char(KINDS[if s.klass[i] < 3 { s.klass[i] as usize } else { 2 }]);
            row.append_text(":");
            row.append_hex64(s.ids[i]);
        }
    });
    row.end()
}

/// The watch's own row: IDs watched, rows written and evicted, failed reads, unmapped contacts.
pub fn watch_status(row: &mut Row<'_>) -> c_int {
    let watch = &STATE.watch;
    let rows = watch.cursor.load(Ordering::Relaxed);
    let ring = WATCH_RING as i64;
    row.int("watched", watch.count.load(Ordering::Relaxed))
        .i64("rows", rows)
        .i64(
            "evicted",
            if watch.cursor.load(Ordering::Relaxed) > ring {
                watch.cursor.load(Ordering::Relaxed) - ring
            } else {
                0
            },
        )
        .i64("failures", watch.failures.load(Ordering::Relaxed))
        .i64("unmapped", watch.unmapped.load(Ordering::Relaxed));
    row.end()
}
