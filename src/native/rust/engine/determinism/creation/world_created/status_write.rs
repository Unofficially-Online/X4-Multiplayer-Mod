//! The CREATED status row and the CREATED_ROW rows (C's world_created/rows.h).
use x4::{Address, Ordering, Row, image};

use super::c_api;
use super::state::STATE;
use super::types::{LOAD_STACKS, LOG, ROW_ASSIGN, ROW_RETIRE};

/// The CREATED status row's fields, in C's order (C's created_status).
pub fn status(row: &mut Row<'_>) {
    let cursor = STATE.row_cursor.load(Ordering::SeqCst);
    row.int("armed", STATE.armed.load(Ordering::Relaxed));
    row.int("installed", STATE.installed.get());
    row.int("recording", STATE.recording.load(Ordering::Relaxed));
    row.int("restored", STATE.restored.get());
    row.u64("resolved_tick", STATE.last_tick.get());
    row.u64("frames", STATE.frames.get());
    row.i64("calls", STATE.calls.load(Ordering::Relaxed));
    row.i64("noted", STATE.noted.load(Ordering::Relaxed));
    row.u64("assigned", STATE.assigned.get());
    row.uint("last", STATE.last_assigned.get());
    row.uint("live", STATE.live_count.get());
    row.uint("peak", STATE.peak.get());
    row.u64("retired", STATE.retired.get());
    row.u64("transient", STATE.transient.get());
    row.u64("other", STATE.other.get());
    row.u64("excluded", STATE.excluded.get());
    row.u64("foreign_main", STATE.foreign_main.get());
    row.u64("foreign_other", STATE.foreign_other.get());
    row.u64("orphans", STATE.orphans.get());
    row.u64("macro_unknown", STATE.macro_unknown.get());
    row.u64("connected", STATE.connected.get());
    row.u64("rehash", STATE.rehash.get());
    row.u64("imported", STATE.imported.get());
    row.u64("duplicate", STATE.duplicate.get());
    row.i64("unreadable", STATE.unreadable.load(Ordering::Relaxed));
    row.i64("overflow", STATE.pending_overflow.load(Ordering::Relaxed));
    row.uint("most", STATE.most.get());
    row.u64("most_tick", STATE.most_tick.get());
    row.uint("grown", STATE.grown.get());
    row.hex64("digest", STATE.digest.get());
    row.int("rows_armed", STATE.rows_armed.load(Ordering::Relaxed));
    row.i64("rows", cursor);
    row.i64("row_overwritten", if cursor > LOG as i64 { cursor - LOG as i64 } else { 0 });
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", c_api::failures());
    row.int("portable", c_api::portable_created());
    row.i64("generation", c_api::generation());
    row.int("load", STATE.load_armed.load(Ordering::Relaxed));
    row.i64("load_noted", STATE.load_noted.load(Ordering::Relaxed));
    row.i64("load_overflow", STATE.load_overflow.load(Ordering::Relaxed));
    row.u64("load_candidates", STATE.load_candidates.get());
    row.uint("load_threads", STATE.load_threads.get());
    row.u64("load_foreign", STATE.load_foreign.get());
    row.u64("load_assigned", STATE.load_assigned.get());
    row.int("load_skipped", STATE.load_skipped.get());
    row.u64("load_unkeyed", STATE.load_unkeyed.get());
    row.append_text(" load_unkeyed_by=");
    let by = STATE.load_unkeyed_by.get();
    if by[0].1 == 0 {
        row.append_text("-");
    }
    for (i, &(class, objects)) in by.iter().enumerate().take_while(|(_, by)| by.1 != 0) {
        row.append_text(if i == 0 { "" } else { "," })
            .append_hex(class)
            .append_text(":")
            .append_uint(objects);
    }
}

/// The thread names of a foreign row.
const THREADS: [&str; 3] = ["moveworker", "main", "other"];

/// The cursor when row `index` (absolute) can be written: the ring exists and the index was written (C's
/// created_row_text answering 0 before status_begin otherwise).
pub fn row_ready(index: u64) -> Option<i64> {
    let cursor = STATE.row_cursor.load(Ordering::SeqCst);
    STATE.ring.get()?;
    // C compares (LONG64)index >= cursor.
    ((index as i64) < cursor).then_some(cursor)
}

/// Row `index`'s fields at `cursor` (from row_ready): evicted, or its record (C's created_row_text).
pub fn row_fields(index: u64, cursor: i64, row: &mut Row<'_>) {
    let ring = STATE.ring.get().expect("created_ring");
    if cursor > LOG as i64 && index < (cursor - LOG as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return;
    }
    let r = ring.at((index % LOG as u64) as usize);
    let name_len = r.r#macro.iter().position(|&c| c == 0).unwrap_or(r.r#macro.len());
    let name: &[u8] = if r.r#macro[0] != 0 { &r.r#macro[..name_len] } else { b"-" };
    row.u64("index", index);
    if r.kind == ROW_ASSIGN {
        row.text("kind", "assign");
        row.uint("tick", r.tick);
        row.hex64("id", r.id);
        row.hex64("parent", r.parent);
        row.hex("type", r.r#type);
        row.uint("ordinal", r.ordinal);
        row.chars("macro", name);
        row.hex64("number", r.number);
    } else if r.kind == ROW_RETIRE {
        row.text("kind", "retire");
        row.uint("tick", r.tick);
        row.hex64("id", r.id);
    } else {
        row.text("kind", "foreign");
        row.uint("tick", r.tick);
        row.text("thread", THREADS[if r.thread < 3 { r.thread as usize } else { 2 }]);
        row.hex("type", r.r#type);
        row.chars("macro", name);
    }
}

/// The image's frames below this 9.00 RVA print as RVAs, the rest as `@` addresses (C's 0x8000000u).
const IMAGE_FRAME_LIMIT: usize = 0x800_0000;
/// The summary line's buffer (C's `char head[200]`).
const HEAD_BYTES: usize = 200;
/// A stack line's buffer (C's `char line[1024]`).
const LINE_BYTES: usize = 1024;
/// The room a stack line keeps for one more frame (C's `sizeof(line) - 40`).
const FRAME_ROOM: usize = 40;

/// Write the load stacks to the sink: the summary, then one line per recorded note (with the ring, only the notes
/// of objects the load created), the frames as image RVAs or `@` addresses (C's created_load_stacks_flush).
pub fn load_stacks_flush() {
    let (Some(stacks), Some(sink)) = (STATE.load_stack.get(), STATE.stack_sink.get()) else {
        return;
    };
    let min = STATE.load_stack_min.get();
    let chosen = STATE.load_chosen.get();
    {
        let mut head = [0u8; HEAD_BYTES];
        let mut row = Row::begin(&mut head);
        row.append_text("[X4LAN] NATIVE_GATE CREATED_LOAD_STACK_SUMMARY min=")
            .append_u64(min)
            .append_text(" noted=")
            .append_int(STATE.load_stack_n.load(Ordering::SeqCst))
            .append_text(" chosen=")
            .append_uint(chosen)
            .append_text("\r\n");
        let n = row.length();
        if n > 0 {
            c_api::sink_write(sink, &head[..(n as usize).min(HEAD_BYTES)]);
        }
    }
    let count = STATE.load_stack_n.load(Ordering::SeqCst).min(LOAD_STACKS as i32);
    let base = image::address(0).value();
    let load = STATE.load.get();
    for i in 0..count.max(0) {
        let s = &stacks.rows()[i as usize];
        let runtime = s.runtime.get();
        if min == 1 {
            // The ring: only the notes of objects the load created.
            let notes = load.as_ref().map_or(&[][..], |load| load.rows());
            if !(0..chosen as usize).any(|k| notes[k].runtime.get() == runtime) {
                continue;
            }
        }
        let mut line = [0u8; LINE_BYTES];
        let mut row = Row::begin(&mut line);
        row.append_text("[X4LAN] NATIVE_GATE CREATED_LOAD_STACK index=")
            .append_int(i)
            .append_text(" of=")
            .append_int(STATE.load_stack_n.load(Ordering::SeqCst))
            .append_text(" runtime=")
            .append_hex_u64(runtime)
            .append_text(" thread=")
            .append_uint(s.thread.get())
            .append_text(" frames=");
        let frames = s.frame.get();
        let mut k = 0;
        while k < s.n.get() as usize && row.length() > 0 && (row.length() as usize) < LINE_BYTES - FRAME_ROOM
        {
            let a = frames[k] as usize;
            let rva = image::rva900_of(Address::new(a));
            let in_image = base != 0 && a >= base && rva < IMAGE_FRAME_LIMIT;
            row.append_text(if k != 0 { "," } else { "" });
            if in_image {
                row.append_hex_u64(rva as u64);
            } else {
                row.append_text("@").append_hex_u64(a as u64);
            }
            k += 1;
        }
        let at = row.length();
        if at > 0 && (at as usize) < LINE_BYTES - 2 {
            row.append_text("\r\n");
            c_api::sink_write(sink, &line[..at as usize + 2]);
        }
    }
}
