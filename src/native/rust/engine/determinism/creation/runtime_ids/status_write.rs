//! The status rows: RUNTIME_IDS, RUNTIME_IDS_MAP, RUNTIME_IDS_CALLER, RUNTIME_IDS_ROW, RUNTIME_IDS_REMOVE.
use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{
    BUCKETS, Caller, FRAMES, MODE_OBSERVE, MODE_SET, REMOVE_RING, ROUTE_UI, ROUTE_VIEW, ROW_ENDS, ROW_RING,
};

/// The RUNTIME_IDS row (C's rid_status).
pub fn status(row: &mut Row<'_>) {
    let mode = STATE.mode.get();
    row.text(
        "mode",
        if mode == MODE_SET {
            "set"
        } else if mode == MODE_OBSERVE {
            "observe"
        } else {
            "off"
        },
    );
    row.uint("base", STATE.base.get());
    row.int("installed", STATE.installed.get());
    row.int("restored", STATE.restored.get());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.u64("frame", STATE.frames_done.get());
    row.uint("head_before", STATE.head_before.get());
    row.uint("cut", STATE.cut.get());
    row.uint("skipped", STATE.skipped.get());
    row.hex64("next", STATE.next_id.get());
    let ui = &STATE.local_now[ROUTE_UI as usize];
    let view = &STATE.local_now[ROUTE_VIEW as usize];
    let now = STATE.now.get();
    let allocs = if mode != 0 {
        now.inserts
            .wrapping_sub(STATE.before.get().inserts)
            .wrapping_sub(ui.allocs.get())
            .wrapping_sub(view.allocs.get())
            .wrapping_sub(c_api::join_list().allocs.get())
    } else {
        0
    };
    row.u64("allocs", allocs);
    row.uint("head", now.head);
    row.uint("tail", now.tail);
    row.uint("free", now.free);
    row.uint("live", now.live);
    row.u64("inserts", now.inserts);
    row.uint("generation", now.generation);
    row.i64("dropped", STATE.dropped.load(Ordering::SeqCst));
    row.hex64("digest", STATE.digest.get());
    row.key("map");
    row.append_uint(STATE.map_count.get());
    row.append_text(",");
    row.append_hex64(STATE.map_sum.get());
    row.append_text(",");
    row.append_hex_u64(if STATE.map_count.get() != 0 { STATE.map_min.get() } else { 0 });
    row.append_text(",");
    row.append_hex_u64(STATE.map_max.get());
    row.append_text(",gen:");
    row.append_uint(STATE.map_generations.get());
    row.key("load");
    row.append_uint(STATE.load_count.get());
    row.append_text(",");
    row.append_hex64(STATE.load_sum.get());
    row.uint("below_base", STATE.below_base.get());
    row.uint("callers", STATE.caller_count.get());
    row.i64("caller_overflow", STATE.caller_overflow.load(Ordering::SeqCst));
    row.key("local");
    row.append_int(STATE.local_on.load(Ordering::SeqCst));
    row.append_text(",ui:");
    row.append_u64(ui.allocs.get());
    row.append_text("/");
    row.append_u64(ui.frees.get());
    row.append_text("/");
    row.append_uint(ui.free.get());
    row.append_text(",view:");
    row.append_u64(view.allocs.get());
    row.append_text("/");
    row.append_u64(view.frees.get());
    row.append_text("/");
    row.append_uint(view.free.get());
    row.uint("limit", if mode == MODE_SET { STATE.limit.get() } else { 0 });
    row.u64("frees", STATE.free_total.get());
    row.key("fepoch");
    row.append_u64(STATE.free_epoch.get());
    row.append_text(":");
    row.append_uint(STATE.free_last.get());
    row.hex64("fdigest", STATE.free_digest.get());
    row.uint("high", if mode == MODE_SET { STATE.high.get() } else { 0 });
    row.key("recycle");
    if c_api::recycle_on() == 0 {
        row.append_text("off");
    } else {
        row.append_uint(c_api::recycle_round());
        row.append_text(if c_api::recycle_sending() != 0 {
            ":s:"
        } else if c_api::recycle_decided() != 0 {
            ":d:"
        } else {
            ":i:"
        });
        row.append_u64(c_api::recycle_released());
        row.append_text(":");
        row.append_uint(c_api::recycle_pending());
        row.append_text(":");
        row.append_u64(c_api::recycle_kept());
        row.append_text(":");
        row.append_u64(c_api::recycle_failed());
    }
    super::ui_locks::status(row);
    row.key("again").append_int(STATE.again_on.get());
    row.append_text("/low:").append_uint(STATE.low_given.get());
    row.append_text("/used:").append_uint(STATE.again_used.get());
    row.append_text("/kept:").append_uint(STATE.again_blocks.get());
    row.append_text("/evicted:").append_uint(STATE.again_evicted.get());
    row.append_text("/back:").append_uint(STATE.spare_back.get());
    if STATE.again_foreign.get() != 0 {
        // Path 1 head, 2 floor (0: not looked yet); the free-list head before -> after.
        let heads = STATE.floor_heads.get();
        row.append_text("/foreign:").append_int(STATE.again_foreign.get() - 1);
        row.append_text(":").append_uint((heads >> 32) as u32);
        row.append_text("->").append_uint(heads as u32);
    }
    row.append_text("/room:").append_uint(STATE.low_room.get());
    row.key("caller_late");
    row.append_uint(STATE.caller_late_count.get());
    row.append_text("/");
    row.append_u64(STATE.caller_late_replaced.get());
}

/// The RUNTIME_IDS_MAP row; the caller begins it only once sealed (C's rid_map_row).
pub fn map_row(row: &mut Row<'_>) {
    row.uint("count", STATE.map_count.get());
    row.hex64("sum", STATE.map_sum.get());
    row.key("buckets");
    let mut i = 0;
    while row.fits() && i < BUCKETS {
        row.append_text(if i != 0 { "," } else { "" });
        row.append_hex_digits(STATE.buckets.at(i), 8);
        i += 1;
    }
}

/// The index-th used caller entry: row 0 copies the table under one shared lock and the pass's later rows come
/// from the copy; any other order reads the live table (C's rid_caller_row's lookup).
pub fn caller_find(index: u32) -> Option<(Caller, bool)> {
    if index == 0 {
        let n = STATE.callers_lock.with_shared(|| {
            let mut n = 0;
            for entry in &STATE.callers {
                if entry.count.get() != 0 {
                    STATE.caller_snap[n].copy_from(entry);
                    n += 1;
                }
            }
            STATE.caller_snap_late.set(n as u32);
            for entry in &STATE.callers_late {
                if entry.count.get() != 0 {
                    STATE.caller_snap[n].copy_from(entry);
                    n += 1;
                }
            }
            n
        });
        STATE.caller_snap_count.set(n as u32);
        STATE.caller_snap_next.set(0);
    }
    if index == STATE.caller_snap_next.get() {
        if index < STATE.caller_snap_count.get() {
            let copy = Caller::new();
            copy.copy_from(&STATE.caller_snap[index as usize]);
            STATE.caller_snap_next.set(index + 1);
            return Some((copy, index >= STATE.caller_snap_late.get()));
        }
        STATE.caller_snap_next.set(u32::MAX);
        return None;
    }
    STATE.caller_snap_next.set(u32::MAX);
    STATE.callers_lock.with_shared(|| {
        let mut seen = 0u32;
        let main = STATE.callers.iter().map(|c| (c, false));
        let late = STATE.callers_late.iter().map(|c| (c, true));
        for (entry, late) in main.chain(late) {
            if entry.count.get() != 0 {
                let this = seen;
                seen += 1;
                if this == index {
                    let copy = Caller::new();
                    copy.copy_from(entry);
                    return Some((copy, late));
                }
            }
        }
        None
    })
}

/// A caller's fields: phase, thread, route and count, frames, cue and key (C's rid_caller_fields).
pub fn caller_fields(row: &mut Row<'_>, found: &Caller, late: bool) {
    const THREADS: [&str; 3] = ["moveworker", "main", "other"];
    const PHASES: [&str; 2] = ["load", "play"];
    const ROUTES: [&str; 3] = ["shared", "ui", "view"];
    row.text("phase", PHASES[(found.phase.get() & 1) as usize]);
    let thread = found.thread.get() as usize;
    row.text("thread", if thread < 3 { THREADS[thread] } else { "?" });
    let route = found.route.get() as usize;
    row.text("route", if route < ROUTES.len() { ROUTES[route] } else { "?" });
    row.u64("count", found.count.get());
    row.key("frames");
    let frames = found.frames.get();
    let mut i = 0;
    while row.fits() && i < FRAMES {
        if i != 0 {
            row.append_text(",");
        }
        row.append_hex(frames[i]);
        i += 1;
    }
    let cue = found.cue.get();
    if row.fits() && cue[0] != 0 {
        let length = cue.iter().position(|&c| c == 0).unwrap_or(cue.len());
        let name = cue.map(|c| c as u8);
        row.chars("cue", &name[..length]);
    }
    if row.fits() && STATE.rows_on.get() != 0 {
        row.hex_digits("key", found.hash.get() as u32, 8);
    }
    if late {
        row.int("late", 1);
    }
}

/// The RUNTIME_IDS_ROW row of `index` on a row already begun (C's rid_row: the row is begun before the index
/// check, then 0).
pub fn tick_row(index: u64, row: &mut Row<'_>) -> i32 {
    let count = STATE.rows.load(Ordering::SeqCst);
    if index as i64 >= count {
        return 0;
    }
    if count > ROW_RING as i64 && index < (count - ROW_RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return row.end();
    }
    let r = &STATE.row_ring[(index % ROW_RING as u64) as usize];
    row.u64("index", index);
    row.u64("tick", r.tick.get());
    row.hex64("next", r.next.get());
    row.uint("count", r.count.get());
    row.hex("first", r.first.get());
    row.hex("last", r.last.get());
    row.key("threads");
    row.append_uint(r.threads.at(0));
    row.append_text("/");
    row.append_uint(r.threads.at(1));
    row.append_text("/");
    row.append_uint(r.threads.at(2));
    row.hex64("seq", r.seq.get());
    row.hex64("sum", r.sum.get());
    row.key("keys");
    let mut i = 0;
    while row.fits() && i < r.keys.get() as usize {
        row.append_text(if i != 0 { "," } else { "" });
        row.append_hex_digits(r.key.at(i), 8);
        row.append_text(":");
        row.append_uint(r.key_count.at(i));
        i += 1;
    }
    if row.fits() && r.other.get() != 0 {
        let count = r.count.get();
        let ends = count.min(ROW_ENDS as u32);
        row.uint("keys_other", r.other.get());
        row.key("head");
        let mut i = 0;
        while row.fits() && i < ends {
            row.append_text(if i != 0 { "," } else { "" });
            row.append_hex_digits(r.head.at(i as usize), 8);
            i += 1;
        }
        row.key("tail");
        let mut i = 0;
        while row.fits() && i < ends {
            row.append_text(if i != 0 { "," } else { "" });
            row.append_hex_digits(
                r.tail.at((count.wrapping_sub(ends).wrapping_add(i) as usize) % ROW_ENDS),
                8,
            );
            i += 1;
        }
    }
    row.end()
}

/// The RUNTIME_IDS_REMOVE row of `index` on a row already begun (C's rid_remove_row, begun before the index check).
pub fn remove_row(index: u64, row: &mut Row<'_>) -> i32 {
    const THREADS: [&str; 3] = ["ui", "main", "other"];
    let count = STATE.remove_rows.load(Ordering::SeqCst);
    if index as i64 >= count {
        return 0;
    }
    if count > REMOVE_RING as i64 && index < (count - REMOVE_RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return row.end();
    }
    let r = &STATE.remove_ring[(index % REMOVE_RING as u64) as usize];
    row.u64("index", index);
    row.u64("tick", r.tick.get());
    row.hex64("saved", r.saved.get());
    row.uint("seq", r.seq.get());
    let thread = r.thread.get() as usize;
    row.text("thread", THREADS[if thread < 3 { thread } else { 2 }]);
    row.key("frames");
    let frames = r.frames.get();
    let mut i = 0;
    while row.fits() && i < FRAMES {
        row.append_text(if i != 0 { "," } else { "" });
        row.append_hex(frames[i]);
        i += 1;
    }
    row.end()
}
