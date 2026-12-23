//! A capture's rows hashed into the four roots, and the roots' end (C: session/world_hash/roots.h): each row's
//! four domains into per-row SHA-256 digests, the digests with their saved keys into the roots in chunks.
use x4::c::Opaque;
use x4::data::universe_id;
use x4::{Address, Cell, Row, image, os};

use super::super::world_nav::RAW_BYTES;
use super::banks_read;
use super::c_api::{FindFn, find_call, note_call, sink_call};
use super::captures_compute::shield_time;
use super::index_build::{build_publish, rebuild};
use super::items_read::{changed_set, item_at, item_set};
use super::objects_find::view_anchor_read;
use super::objects_read::record;
use super::rows_skip;
use super::state::{STATE, stage};
use super::texts_write::{text_bytes, text_write};
use super::types::{
    AGGREGATE_BYTES, BankPhase, DOMAINS, Data, FLAG_HEALTH, FLAG_MOTION, Item, TIMING_BYTES,
};

/// Bytes one row adds to a domain's aggregate: the saved key and the digest.
const AGGREGATE_ROW: usize = 8 + 32;
/// The find's mode for a component.
const FIND_MODE: u32 = 4;
/// Bytes of the common prefix of the timing domain's input, before the fields the row keeps.
const TIMING_COMMON: u32 = 16;

/// One part of a capture: rows [next, end) hashed at `tick`.
struct Part {
    /// The tick of the part.
    tick: u64,
    /// X4's object map.
    map: Address,
    /// The open capture's find.
    find: FindFn,
    /// The next watch to fill.
    watch: u32,
    /// The next watch's saved key (0: none left), looked up once per watch (rows_skip's lean paths).
    watch_saved: u64,
    /// Bytes used in each domain's aggregate.
    used: usize,
    /// Per domain: the saved key and digest of each row since the last chunk went into the root.
    aggregate: [[u8; AGGREGATE_BYTES]; DOMAINS],
    /// Reusable scratch copy of the current row's previous navigation bytes (copied only when non-empty).
    prev_nav: [u8; RAW_BYTES],
}

/// Read `phase` from X4 into the cell, keeping what was read even when a check fails.
fn banks_into(cell: &Cell<BankPhase>) -> bool {
    let mut phase = cell.get();
    let ok = banks_read::read(&mut phase);
    cell.set(phase);
    ok
}

/// Lowercase hex text of a digest, 0 ended (C: hex32).
fn hex_text(raw: &[u8; 32]) -> [u8; 65] {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = [0u8; 65];
    for (i, &b) in raw.iter().enumerate() {
        text[2 * i] = DIGITS[usize::from(b >> 4)];
        text[2 * i + 1] = DIGITS[usize::from(b & 15)];
    }
    text
}

impl Part {
    /// The saved key of watch `watch`, 0 past the last.
    fn watch_key(watch: u32) -> u64 {
        if watch < STATE.watch_count.get() { STATE.watches.at(watch as usize).saved } else { 0 }
    }

    /// Whether this row is the next watched key's (the lean paths ask the kept key, not a copy of the watch).
    fn watched(&self, item: &Item) -> bool {
        self.watch < STATE.watch_count.get() && self.watch_saved == item.saved
    }

    /// The watch of this row, when the next watched key is this row's: its inputs kept as hashed (the used bytes;
    /// the rest zero, as a fresh buffer leaves them).
    fn watch_note(&mut self, item: &Item, data: &[Data; DOMAINS], object: Address) {
        if !self.watched(item) {
            return;
        }
        let mut watch = STATE.watches.at(self.watch as usize);
        if watch.saved != item.saved {
            return;
        }
        watch.runtime = item.runtime;
        watch.object = Opaque::of_value(object.value());
        for (kept, read) in watch.data.iter_mut().zip(data) {
            let used = read.length as usize;
            *kept = Data::EMPTY;
            kept.data[..used].copy_from_slice(&read.data[..used]);
            kept.length = read.length;
        }
        STATE.watches.set_at(self.watch as usize, watch);
        self.watch += 1;
        self.watch_saved = Part::watch_key(self.watch);
    }

    /// Hash the row's domains into its digests and the aggregates; false when a stream fails.
    fn digests_make(&mut self, item: &mut Item, data: &[Data; DOMAINS]) -> bool {
        let Some(row) = STATE.sha.row.get() else {
            return false;
        };
        let saved_bytes = item.saved.to_le_bytes();
        let used = self.used;
        // Absent objects and dead zones have identical 16-byte tails across all four domains.
        if item.flags == 0
            && data[0].length == 16
            && data[1].length == 16
            && data[2].length == 16
            && data[3].length == 16
            && data[0].data[..16] == data[1].data[..16]
            && data[0].data[..16] == data[2].data[..16]
            && data[0].data[..16] == data[3].data[..16]
        {
            let mut digest = [0u8; 32];
            if !row.digest(&data[0].data[..16], &mut digest) {
                return false;
            }
            for (hash, aggregate) in item.hash.iter_mut().zip(self.aggregate.iter_mut()) {
                *hash = digest;
                aggregate[used..used + 8].copy_from_slice(&saved_bytes);
                aggregate[used + 8..used + AGGREGATE_ROW].copy_from_slice(&digest);
            }
            return true;
        }
        // Non-destructible, non-positional objects share the exact same 16-byte tail in health (1) and motion (2).
        let share_health_motion = (item.flags & (FLAG_HEALTH | FLAG_MOTION)) == 0
            && data[1].length == 16
            && data[2].length == 16
            && data[1].data[..16] == data[2].data[..16];
        for (d, (domain, aggregate)) in data.iter().zip(self.aggregate.iter_mut()).enumerate() {
            if d == 2 && share_health_motion {
                item.hash[2] = item.hash[1];
            } else if !row.digest(&domain.data[..domain.length as usize], &mut item.hash[d]) {
                return false;
            }
            aggregate[used..used + 8].copy_from_slice(&saved_bytes);
            aggregate[used + 8..used + AGGREGATE_ROW].copy_from_slice(&item.hash[d]);
        }
        true
    }

    /// Whether the row's digests or navigation bytes differ from its previous values.
    fn changed(&self, item: &Item, prev_hash: &[[u8; 32]; DOMAINS], prev_nav_len: u8, scans: u64) -> bool {
        let raw = (item.nav_raw_length as usize).min(RAW_BYTES);
        scans == 0
            || *prev_hash != item.hash
            || prev_nav_len != item.nav_raw_length
            || (raw != 0 && self.prev_nav[..raw] != item.nav_raw[..raw])
    }

    /// A row known gone (rows_skip, FAST): its kept digests into the aggregates, as its read would put them.
    fn row_kept(&mut self, item: &Item) {
        STATE.census.failure_id.set(item.saved);
        for (hash, aggregate) in item.hash.iter().zip(self.aggregate.iter_mut()) {
            aggregate[self.used..self.used + 8].copy_from_slice(&item.saved.to_le_bytes());
            aggregate[self.used + 8..self.used + AGGREGATE_ROW].copy_from_slice(hash);
        }
        self.used += AGGREGATE_ROW;
    }

    /// Read, hash and note row `i` held in `item` through the part's input buffers `data`, resetting only their
    /// lengths (only used bytes are ever hashed).
    #[allow(clippy::too_many_arguments)]
    fn row_hash(
        &mut self,
        item: &mut Item,
        i: u32,
        data: &mut [Data; DOMAINS],
        saved_count: u32,
        scans: u64,
        marks: Option<&mut [u64]>,
        changed_list: Option<&mut [u32]>,
    ) -> bool {
        let timed = rows_skip::SKIP.timing.get() && i.is_multiple_of(rows_skip::SAMPLE);
        let t0 = if timed { os::performance_counter() } else { 0 };
        let prev_hash = item.hash;
        let prev_nav_len = item.nav_raw_length;
        if prev_nav_len != 0 {
            let n = (prev_nav_len as usize).min(RAW_BYTES);
            self.prev_nav[..n].copy_from_slice(&item.nav_raw[..n]);
        }
        STATE.census.failure_id.set(item.saved);
        for domain in data.iter_mut() {
            domain.length = 0;
        }
        // runtime 0: a joiner's row of a gone object
        rows_skip::SKIP.find.set(rows_skip::FIND_OTHER);
        let object = if item.runtime != 0 {
            find_call(self.find, self.map, item.runtime, FIND_MODE)
        } else {
            Address::NULL
        };
        let t1 = if timed { os::performance_counter() } else { 0 };
        if !self.row_read(item, data, object) {
            return false;
        }
        let t2 = if timed { os::performance_counter() } else { 0 };
        if !self.digests_make(item, data) {
            return false;
        }
        if timed {
            rows_skip::sample_add(t1 - t0, t2 - t1, os::performance_counter() - t2);
        }
        self.row_end(item, &prev_hash, prev_nav_len, i, saved_count, scans, marks, changed_list)
    }

    /// The row's read into `data` and its kept timing fields; the watch filled when it is this row's.
    fn row_read(&mut self, item: &mut Item, data: &mut [Data; DOMAINS], object: Address) -> bool {
        if !record(item, data, object) {
            return false;
        }
        note_call(STATE.hooks.member_note.get(), self.tick, item, object);
        let timing = &data[3];
        if timing.length < TIMING_COMMON || timing.length - TIMING_COMMON > TIMING_BYTES as u32 {
            stage(c"timing_schema");
            return false;
        }
        item.timing_length = (timing.length - TIMING_COMMON) as u8;
        let kept = item.timing_length as usize;
        item.timing[..kept].copy_from_slice(&timing.data[..kept]);
        // the exact canonical bytes of this scan, never a later reread
        self.watch_note(item, data, object);
        true
    }

    /// After the row's digests: the navigation index, the aggregate's room, the changed list and the cut's mark.
    #[allow(clippy::too_many_arguments)]
    fn row_end(
        &mut self,
        item: &Item,
        prev_hash: &[[u8; 32]; DOMAINS],
        prev_nav_len: u8,
        i: u32,
        saved_count: u32,
        scans: u64,
        marks: Option<&mut [u64]>,
        changed_list: Option<&mut [u32]>,
    ) -> bool {
        let nav = &STATE.nav;
        if nav.build_ok.get() != 0 && item.nav_raw_length as usize == RAW_BYTES {
            nav.build.get().expect("world_nav_build").set_at(nav.build_count.get() as usize, i);
            nav.build_count.set(nav.build_count.get() + 1);
        }
        self.used += AGGREGATE_ROW;
        if self.changed(item, prev_hash, prev_nav_len, scans) {
            let census = &STATE.census;
            let at = census.changes.get();
            match changed_list {
                Some(list) if (at as usize) < list.len() => list[at as usize] = i,
                _ => changed_set(at, i),
            }
            census.changes.set(at + 1);
        }
        if rows_skip::SKIP.part.get() == rows_skip::VERIFY {
            let was_gone = match marks.as_deref() {
                Some(marks) => {
                    i < saved_count
                        && rows_skip::would_skip(i, saved_count, item.runtime, marks[i as usize], scans)
                }
                None => rows_skip::known_gone(i, item),
            };
            if was_gone {
                rows_skip::verify(item, prev_hash);
            }
        }
        if i < saved_count {
            match marks {
                Some(marks) => rows_skip::note_in(marks, i, item),
                None => rows_skip::note(i, item),
            }
        }
        true
    }

    /// Process one row `i` in place: skip when known gone under FAST, else hash, note and feed roots when full.
    #[allow(clippy::too_many_arguments)]
    fn row_step(
        &mut self,
        item: &mut Item,
        i: u32,
        data: &mut [Data; DOMAINS],
        fast: bool,
        end: u32,
        saved_count: u32,
        scans: u64,
        marks: Option<&mut [u64]>,
        changed_list: Option<&mut [u32]>,
    ) -> bool {
        let gone_fast = fast
            && !self.watched(item)
            && match marks.as_deref() {
                Some(marks) => {
                    i < saved_count
                        && rows_skip::would_skip(i, saved_count, item.runtime, marks[i as usize], scans)
                }
                None => rows_skip::known_gone(i, item),
            };
        if gone_fast {
            self.row_kept(item);
            rows_skip::SKIP.skipped.set(rows_skip::SKIP.skipped.get() + 1);
        } else if !self.row_hash(item, i, data, saved_count, scans, marks, changed_list) {
            return false;
        }
        if (self.used == AGGREGATE_BYTES || i + 1 == end) && !self.roots_feed() {
            return false;
        }
        true
    }

    /// The aggregates into the roots; false when a root fails.
    fn roots_feed(&mut self) -> bool {
        for (root, aggregate) in STATE.sha.roots.get().into_iter().zip(&self.aggregate) {
            let Some(root) = root else {
                return false;
            };
            if !root.update(&aggregate[..self.used]) {
                return false;
            }
        }
        self.used = 0;
        true
    }
}

/// Discard an open capture: its roots start empty again. The rows keep the hashes of the parts already read, which
/// only the next capture's changed count sees (C: world_capture_discard).
pub fn discard() {
    if STATE.capture.is_open.get() == 0 {
        return;
    }
    let mut scratch = [0u8; 32];
    for root in STATE.sha.roots.get().into_iter().flatten() {
        root.finish(&mut scratch);
    }
    STATE.capture.is_open.set(0);
}

/// Rows [next, end) at `tick`. A part that is not the last checks the bank phase after itself; the last part's is
/// close's (C: world_capture_run).
pub fn run(tick: u64, end: u32) -> bool {
    let capture = &STATE.capture;
    let find = capture.find.get();
    let total = capture.total.get();
    stage(c"capture_order");
    if capture.is_open.get() == 0 || end < capture.next.get() || end > total || tick < capture.last_tick.get()
    {
        return false;
    }
    if tick != capture.last_tick.get() {
        // a later part: the shield clock of its own tick
        if !shield_time() {
            return false;
        }
        capture.last_tick.set(tick);
    }
    stage(c"initialization");
    let map = image::load_global(&universe_id::global::MAP);
    if map.is_null() {
        return false;
    }
    view_anchor_read();
    stage(c"bank_phase_before");
    if !banks_into(&capture.banks_before) {
        return false;
    }
    let mut part = Part {
        tick,
        map,
        find,
        watch: capture.watch.get(),
        watch_saved: Part::watch_key(capture.watch.get()),
        used: 0,
        aggregate: [[0; AGGREGATE_BYTES]; DOMAINS],
        prev_nav: [0; RAW_BYTES],
    };
    let fast = rows_skip::SKIP.part.get() == rows_skip::FAST;
    let start = capture.next.get();
    let saved_count = STATE.census.count.get();
    let created_count = STATE.census.created_count.get();
    let scans = STATE.census.scans.get();
    let use_slices = STATE.hooks.member_note.get().is_none();
    let mut data = [Data::EMPTY; DOMAINS];
    let saved_end = end.min(saved_count);
    if start < saved_end {
        if use_slices && let Some(items) = STATE.tables.items.get() {
            let marks_table = if rows_skip::SKIP.setting.get() != rows_skip::OFF {
                rows_skip::marks_ready(saved_count)
            } else {
                None
            };
            let changed_table = STATE.tables.changed.get();
            let ok = items.with_rows_mut(saved_end as usize, |items| {
                let mut run_saved = |changed_slice: Option<&mut [u32]>| -> bool {
                    let mut changed_slice = changed_slice;
                    if let Some(marks_table) = marks_table {
                        marks_table.with_rows_mut(saved_count as usize, |marks| {
                            for i in start..saved_end {
                                if !part.row_step(
                                    &mut items[i as usize],
                                    i,
                                    &mut data,
                                    fast,
                                    end,
                                    saved_count,
                                    scans,
                                    Some(marks),
                                    changed_slice.as_deref_mut(),
                                ) {
                                    return false;
                                }
                            }
                            true
                        })
                    } else {
                        for i in start..saved_end {
                            if !part.row_step(
                                &mut items[i as usize],
                                i,
                                &mut data,
                                fast,
                                end,
                                saved_count,
                                scans,
                                None,
                                changed_slice.as_deref_mut(),
                            ) {
                                return false;
                            }
                        }
                        true
                    }
                };
                match changed_table {
                    Some(table) => table.with_rows_mut(total as usize, |changed| run_saved(Some(changed))),
                    None => run_saved(None),
                }
            });
            if !ok {
                return false;
            }
        } else {
            for i in start..saved_end {
                let mut item = item_at(i);
                let ok = part.row_step(&mut item, i, &mut data, fast, end, saved_count, scans, None, None);
                item_set(i, item);
                if !ok {
                    return false;
                }
            }
        }
    }
    let created_start = start.max(saved_count);
    if created_start < end {
        if use_slices
            && created_count != 0
            && let Some(created) = STATE.tables.created.get()
        {
            let created_len = (end - saved_count) as usize;
            let ok = created.with_rows_mut(created_len, |rows| {
                for i in created_start..end {
                    if !part.row_step(
                        &mut rows[(i - saved_count) as usize],
                        i,
                        &mut data,
                        false,
                        end,
                        saved_count,
                        scans,
                        None,
                        None,
                    ) {
                        return false;
                    }
                }
                true
            });
            if !ok {
                return false;
            }
        } else {
            for i in created_start..end {
                let mut item = item_at(i);
                let ok = part.row_step(&mut item, i, &mut data, false, end, saved_count, scans, None, None);
                item_set(i, item);
                if !ok {
                    return false;
                }
            }
        }
    }
    capture.watch.set(part.watch);
    capture.next.set(end);
    if end < total {
        stage(c"bank_phase_after");
        if !banks_into(&capture.banks_after) || capture.banks_before.get() != capture.banks_after.get() {
            return false;
        }
    }
    true
}

/// The state and summary texts of the published capture (C: the snprintf calls of world_capture_close).
fn texts_write(tick: u64, total: u32, roots: &[[u8; 65]; DOMAINS]) {
    let schema = STATE.census.schema.get();
    let mut created = [0u8; 32];
    if STATE.tables.created.get().is_some() {
        Row::begin(&mut created).append_text(" created=").append_uint(STATE.census.created_count.get());
    }
    text_write(&STATE.tables.state_text, |row| {
        row.append_text("WORLD_IMPORTED_").append_uint(schema).append_text(":").append_u64(tick);
        row.append_text(":").append_uint(total);
        for root in roots {
            row.append_text(":").append_chars(root);
        }
    });
    let state = text_bytes(&STATE.tables.state_text);
    let census = &STATE.census;
    text_write(&STATE.tables.summary, |row| {
        row.append_text("tick=").append_u64(tick).append_text(" objects=").append_uint(total);
        row.append_text(" present=").append_uint(census.alive.get());
        row.append_text(" changed=").append_uint(census.changes.get());
        row.append_text(" unknown_class=").append_uint(census.class_unknown.get());
        row.append_text(" unknown_motion=").append_uint(census.motion_unknown.get());
        row.append_text(" unknown_references=").append_uint(census.parent_unknown.get());
        row.append_chars(&created).append_text(" state=").append_chars(&state);
    });
}

/// Finish the capture's roots and publish it at `tick` (C: world_capture_close).
pub fn close(tick: u64) -> bool {
    let capture = &STATE.capture;
    let census = &STATE.census;
    let total = capture.total.get();
    let schema = census.schema.get();
    stage(c"capture_order");
    if capture.is_open.get() == 0 || capture.next.get() != total {
        return false;
    }
    capture.is_open.set(0);
    if capture.watch.get() != STATE.watch_count.get() {
        census.failure_id.set(STATE.watches.at(capture.watch.get() as usize).saved);
        stage(c"watch_identity_missing");
        return false;
    }
    stage(c"bank_phase_after");
    if !banks_into(&capture.banks_after) || capture.banks_before.get() != capture.banks_after.get() {
        return false;
    }
    let mut roots = [[0u8; 65]; DOMAINS];
    for (root, text) in STATE.sha.roots.get().into_iter().zip(roots.iter_mut()) {
        let mut raw = [0u8; 32];
        if !root.is_some_and(|root| root.finish(&mut raw)) {
            return false;
        }
        *text = hex_text(&raw);
    }
    census.tick.set(tick);
    census.scans.set(census.scans.get() + 1);
    census.failure_id.set(0);
    stage(c"complete");
    let statics = &STATE.statics;
    if statics.now.get() != 0 && statics.sink.get().is_some() && statics.used.get() != 0 {
        sink_call(statics.sink.get(), statics.buffer.get(), statics.used.get());
    }
    statics.now.set(0);
    statics.used.set(0);
    if schema == 2 {
        if STATE.nav.build_ok.get() != 0 && capture.next.get() == total {
            build_publish();
        } else if !rebuild(total) {
            return false;
        }
    }
    texts_write(tick, total, &roots);
    true
}
