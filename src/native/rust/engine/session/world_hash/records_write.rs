//! The census record files (native_gate_world_record): after each published capture but the first, the rows of
//! the objects whose hashes changed go to `<prefix><k>.txt`; a full record writes every object. The rows and the
//! file are made on a writer thread (C: session/world_hash/record.h).
use x4::crt::CBlock;
use x4::os::{self, File};
use x4::thread::{WAIT_FOREVER, WAIT_SIGNALLED};
use x4::{Address, CText, Ordering, Row};

use super::items_read::{changed_at, fault_at, item_at};
use super::state::STATE;
use super::texts_write::text_bytes;
use super::types::{
    FLAG_MOTION, FLAG_PRESENT, Item, PATH_UNITS, RECORD_KEEP_MAX, RECORD_ROW, RECORD_ROWS_MAX,
};

/// Bytes of the record's header line at most.
const HEAD_BYTES: usize = 1024;
/// Bytes of one k-file row: saved key, type, controller and a newline.
const KIND_ROW: usize = 35;
/// Units of a path the arm leaves free after the prefix: two digits and ".txt".
const PATH_FREE: usize = 8;
/// Lowercase hex digits.
const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// Set the record's stage text.
fn stage(text: &'static core::ffi::CStr) {
    STATE.record.stage.set(CText::of(text));
}

/// `digits` lowercase hex digits of `value` at the start of `out`.
fn hex_write(out: &mut [u8], value: u64, digits: usize) {
    for (i, to) in out[..digits].iter_mut().enumerate() {
        *to = DIGITS[((value >> (4 * (digits - 1 - i))) & 15) as usize];
    }
}

/// One object's row (RECORD_ROW bytes, newline included): saved key, type, flags, parent and the first 8 bytes of
/// each domain hash followed by the raw health fields (C: world_record_row).
pub fn row_write(item: &Item, out: &mut [u8]) {
    hex_write(out, item.saved, 16);
    out[16] = b' ';
    hex_write(&mut out[17..], u64::from(item.r#type), 8);
    out[25] = b' ';
    hex_write(&mut out[26..], u64::from(item.flags), 8);
    out[34] = b' ';
    hex_write(&mut out[35..], item.parent, 16);
    let mut at = 51;
    for hash in &item.hash {
        out[at] = b' ';
        at += 1;
        for &b in &hash[..8] {
            out[at] = DIGITS[usize::from(b >> 4)];
            out[at + 1] = DIGITS[usize::from(b & 15)];
            at += 2;
        }
    }
    for (mask, value) in [(1, item.raw_hull), (2, item.raw_shield), (2, item.raw_shield_changed)] {
        out[at] = b' ';
        at += 1;
        if item.raw & mask != 0 {
            hex_write(&mut out[at..], value, 16);
        } else {
            out[at..at + 16].fill(b'-');
        }
        at += 16;
    }
    out[at] = b'\n';
}

/// Missing shield words occupy the same columns as captured values.
#[test]
fn record_two_has_fixed_width_even_without_shields() {
    let mut item = Item::row(1, 1);
    item.raw = 1;
    item.raw_hull = 0xface;
    let mut out = [0; RECORD_ROW];
    row_write(&item, &mut out);
    assert_eq!(&out[119..], b" 000000000000face ---------------- ----------------\n");
    item.raw = 3;
    row_write(&item, &mut out);
    assert_eq!(&out[119..], b" 000000000000face 0000000000000000 0000000000000000\n");
}

/// The table rows of the last capture's record, `most` at most: its `changes` changed ones, which rise. When there are more, the
/// objects that are there come first: a big save has some 600,000 keys of objects long gone, and a second capture lists
/// them all as changed (MEASURED, q69-first, step 3,600: 583,928 changed rows, the file held 131,072 of absent objects and
/// named none of those that differed). Behind them, ahead of those that are gone, all others of the `total` rows that are there,
/// though they have not changed. MEASURED (row 579, live-w14-m, step 3,600, sectors with owners): one thing lay still on PC 1 since
/// step 1 and was gone on PC 2. It was among 14,553 such on PC 1, so in no file, and on PC 2 behind 130,734 others that were gone;
/// both files were the same line for line. Now it is a row of one file alone.
fn kept(
    [changes, total, most]: [u32; 3],
    at: impl Fn(u32) -> u32 + Copy,
    is_there: impl Fn(u32) -> bool + Copy,
) -> impl Iterator<Item = u32> {
    let cut = changes > most;
    let first = (0..changes).map(at).filter(move |&row| !cut || is_there(row));
    let still = move |&row: &u32| is_there(row) && !is_in(changes, at, row);
    let others = (0..if cut { total } else { 0 }).filter(still);
    let rest = (0..changes).map(at).filter(move |&row| cut && !is_there(row));
    first.chain(others).chain(rest).take(most as usize)
}

/// `row` is one of the `count` rows `at` gives, which rise.
fn is_in(count: u32, at: impl Fn(u32) -> u32, row: u32) -> bool {
    let (mut from, mut to) = (0, count);
    while from < to {
        let middle = from + (to - from) / 2;
        match at(middle).cmp(&row) {
            core::cmp::Ordering::Equal => return true,
            core::cmp::Ordering::Less => from = middle + 1,
            core::cmp::Ordering::Greater => to = middle,
        }
    }
    false
}

/// The rows of the last capture's table.
fn total() -> u32 {
    STATE.census.count.get().wrapping_add(STATE.census.created_count.get())
}

/// Table row `index` is an object that is there.
fn is_there(index: u32) -> bool {
    item_at(index).flags & FLAG_PRESENT != 0
}

/// With room for all the order stays and nothing is added; without, the objects that are there come first, then those that are
/// there and have not changed, and none twice.
#[test]
fn a_record_without_room_keeps_what_is_there() {
    let rows = |changes, most| {
        let mut out = [0; 6];
        let mut count = 0;
        // Of 20 rows those from 10 on have changed, the odd ones are there.
        for (to, row) in out.iter_mut().zip(kept([changes, 20, most], |i| 10 + i, |row| row % 2 == 1)) {
            *to = row;
            count += 1;
        }
        (count, out)
    };
    assert_eq!(rows(5, 5), (5, [10, 11, 12, 13, 14, 0]));
    assert_eq!(rows(6, 4), (4, [11, 13, 15, 1, 0, 0]));
    assert_eq!(rows(6, 2), (2, [11, 13, 0, 0, 0, 0]));
    assert_eq!(rows(0, 4), (0, [0; 6]));
    let all = kept([10, 20, 9], |i| 10 + i, |row| row == 3 || row == 14);
    assert!(all.eq([14, 3, 10, 11, 12, 13, 15, 16, 17]), "what is gone fills the room that is left");
}

/// The header line into `out`: tick, objects, changed rows, rows kept and the state text; snprintf's count.
fn head_write(out: &mut [u8], total: u32, rows: u32) -> i32 {
    let state = text_bytes(&STATE.tables.state_text);
    let mut row = Row::begin(out);
    row.append_text("WORLD_RECORD_2 tick=").append_u64(STATE.census.tick.get());
    row.append_text(" objects=").append_uint(total);
    row.append_text(" changed=").append_uint(STATE.census.changes.get());
    row.append_text(" rows=").append_uint(rows);
    row.append_text(" state=").append_chars(&state).append_text("\n");
    row.length()
}

/// The record of the last published capture as one text (the tests' view; the writer makes the same bytes): its
/// length, 0 when it does not fit; `rows` the rows written (C: world_record_text).
pub fn text_write(out: &mut [u8], rows: Option<&mut u32>) -> usize {
    // A NULL `rows` faults only after a text that fits, where C's store faults.
    let total = total();
    let changes = STATE.census.changes.get();
    let n = if changes < RECORD_ROWS_MAX { changes } else { RECORD_ROWS_MAX };
    let head = head_write(out, total, n);
    if head <= 0 || head as usize + n as usize * RECORD_ROW > out.len() {
        return 0;
    }
    let head = head as usize;
    for (i, index) in kept([changes, total, RECORD_ROWS_MAX], changed_at, is_there).enumerate() {
        let at = head + i * RECORD_ROW;
        row_write(&item_at(index), &mut out[at..at + RECORD_ROW]);
    }
    match rows {
        Some(rows) => *rows = n,
        None => fault_at(true, 0),
    }
    head + n as usize * RECORD_ROW
}

/// Arm the files: the path prefix (UTF-8, up to its first 0) and how many to keep (C: world_record_arm).
pub fn arm(prefix: &[u8], keep: u32) -> bool {
    let text = &prefix[..prefix.iter().position(|&b| b == 0).unwrap_or(prefix.len())];
    if text.is_empty() || !(1..=RECORD_KEEP_MAX).contains(&keep) {
        return false;
    }
    let record = &STATE.record;
    let mut wide = record.prefix.load();
    match os::utf8_to_utf16(text, &mut wide[..PATH_UNITS - PATH_FREE]) {
        Some(units) if units > 1 => {
            record.prefix.store(wide);
            record.prefix_length.set(units as u32 - 1);
            record.keep.set(keep);
            stage(c"armed");
            true
        }
        _ => {
            wide[0] = 0;
            record.prefix.store(wide);
            false
        }
    }
}

/// A full record's k file: one row per object with a movement class, "saved type ctl" (ctl: the controller's
/// vtable RVA, 0 none), for the controllers the census cannot name.
fn kinds_write(path: &[u16], total: u32) -> bool {
    let n = (0..total).filter(|&i| item_at(i).flags & FLAG_MOTION != 0).count();
    let Some(buffer) = CBlock::<u8>::allocate(n * KIND_ROW + 1) else {
        return false;
    };
    let mut at = 0;
    buffer.with_mut(|room| {
        for i in 0..total {
            let item = item_at(i);
            if item.flags & FLAG_MOTION == 0 {
                continue;
            }
            hex_write(&mut room[at..], item.saved, 16);
            room[at + 16] = b' ';
            hex_write(&mut room[at + 17..], u64::from(item.r#type), 8);
            room[at + 25] = b' ';
            hex_write(&mut room[at + 26..], u64::from(item.ctl), 8);
            room[at + 34] = b'\n';
            at += KIND_ROW;
        }
    });
    let ok = File::create(path).is_some_and(|mut file| buffer.with(|room| file.write(&room[..at])));
    buffer.free();
    ok
}

/// The writer's work: the rows into the buffer, the buffer into the file, the k file of a full record; the
/// result into the job's ok word.
fn job_run() {
    let job = &STATE.record.job;
    let rows = job.rows.get();
    let full = job.full.get() != 0;
    let head = job.head.get();
    let buffer = job.buffer.get().expect("world_record_job");
    buffer.with_mut(|room| {
        let mut row = [0u8; RECORD_ROW];
        let changes = if full { 0 } else { STATE.census.changes.get() };
        let all = 0..if full { rows } else { 0 };
        for (i, index) in all.chain(kept([changes, total(), rows], changed_at, is_there)).enumerate() {
            row_write(&item_at(index), &mut row);
            let at = head + i * RECORD_ROW;
            room[at..at + RECORD_ROW].copy_from_slice(&row);
        }
    });
    let length = job.length.get();
    let mut ok =
        File::create(&job.path.get()).is_some_and(|mut file| buffer.with(|room| file.write(&room[..length])));
    if ok && full {
        ok = kinds_write(&job.kpath.get(), rows);
    }
    job.ok.store(i32::from(ok), Ordering::SeqCst);
}

/// The writer thread's entry (C: world_record_worker).
extern "system" fn worker(_unused: Address) -> u32 {
    job_run();
    0
}

/// The record handed over before is done: its file's result into the counters, its buffer freed; `wait` false:
/// only if it is done (C: world_record_settle).
fn settle(wait: bool) {
    let record = &STATE.record;
    let Some(thread) = record.thread.get() else {
        return;
    };
    if thread.wait(if wait { WAIT_FOREVER } else { 0 }) != WAIT_SIGNALLED {
        return;
    }
    thread.close();
    record.thread.set(None);
    if record.job.ok.load(Ordering::SeqCst) != 0 {
        stage(c"written");
    } else {
        record.failures.set(record.failures.get() + 1);
        stage(c"file");
    }
    if let Some(buffer) = record.job.buffer.get() {
        buffer.free();
    }
    record.job.buffer.set(None);
}

/// Wait for an unfinished record (C: world_record_join).
pub fn join() {
    settle(true);
}

/// Microseconds between two performance counter readings (0 without a frequency).
fn elapsed_us(start: i64, stop: i64) -> u64 {
    let frequency = os::performance_frequency();
    if frequency != 0 { (stop.wrapping_sub(start).wrapping_mul(1_000_000) / frequency) as u64 } else { 0 }
}

/// The file names of the job: `<prefix>f.txt` and its k file for a full record, else `<prefix><slot>.txt`.
fn paths_set(full: bool, slot: u32) {
    let record = &STATE.record;
    let prefix = record.prefix.get();
    let mut at = record.prefix_length.get() as usize;
    let mut path = record.job.path.get();
    path[..at].copy_from_slice(&prefix[..at]);
    if full {
        path[at] = u16::from(b'f');
        at += 1;
    } else {
        if slot >= 10 {
            path[at] = u16::from(b'1');
            at += 1;
        }
        path[at] = u16::from(b'0') + (slot % 10) as u16;
        at += 1;
    }
    for c in b".txt" {
        path[at] = u16::from(*c);
        at += 1;
    }
    path[at] = 0;
    record.job.path.set(path);
    if full {
        let mut kpath = path;
        kpath[at - 5] = u16::from(b'k');
        record.job.kpath.set(kpath);
    }
}

/// Hand the capture published at `tick` to the writer (not the first capture: its rows are every object), the file
/// of this capture's slot (C: world_record_write).
pub fn write(tick: u64) -> bool {
    let record = &STATE.record;
    let census = &STATE.census;
    if record.keep.get() == 0 || record.prefix.at(0) == 0 {
        stage(c"not_armed");
        return false;
    }
    let full = record.full_next.load(Ordering::SeqCst) != 0;
    if census.scans.get() == 0
        || census.failures.get() != 0
        || STATE.capture.is_open.get() != 0
        || census.tick.get() != tick
        || (census.scans.get() < 2 && !full)
    {
        stage(c"no_capture");
        return false;
    }
    join();
    if full {
        record.full_next.store(0, Ordering::SeqCst);
    }
    let start = os::performance_counter();
    let total = census.count.get().wrapping_add(census.created_count.get());
    let n = if full {
        total
    } else if census.changes.get() < RECORD_ROWS_MAX {
        census.changes.get()
    } else {
        RECORD_ROWS_MAX
    };
    let buffer = CBlock::<u8>::allocate(HEAD_BYTES + n as usize * RECORD_ROW);
    let mut head_text = [0u8; HEAD_BYTES];
    let head = if buffer.is_some() { head_write(&mut head_text, total, n) } else { 0 };
    let Some(buffer) = buffer.filter(|_| head > 0 && (head as usize) < HEAD_BYTES) else {
        if let Some(buffer) = buffer {
            buffer.free();
        }
        stage(c"memory");
        record.failures.set(record.failures.get() + 1);
        return false;
    };
    let head = head as usize;
    buffer.with_mut(|room| room[..=head].copy_from_slice(&head_text[..=head]));
    let slot = (census.scans.get().wrapping_sub(2) % u64::from(record.keep.get())) as u32;
    paths_set(full, slot);
    let job = &record.job;
    job.buffer.set(Some(buffer));
    job.head.set(head);
    job.rows.set(n);
    job.full.set(i32::from(full));
    let length = head + n as usize * RECORD_ROW;
    job.length.set(length);
    job.ok.store(0, Ordering::SeqCst);
    if full {
        record.full_writes.set(record.full_writes.get() + 1);
    }
    let started = crate::diagnostics::mem_count::start(0, worker, Address::NULL, 0);
    record.thread.set(started);
    if started.is_none() {
        job_run();
    }
    record.writes.set(record.writes.get() + 1);
    record.last_rows.set(u64::from(n));
    record.last_bytes.set(length as u64);
    stage(c"queued");
    if started.is_none() {
        if job.ok.load(Ordering::SeqCst) != 0 {
            stage(c"written");
        } else {
            record.writes.set(record.writes.get() - 1);
            record.failures.set(record.failures.get() + 1);
            stage(c"file");
        }
        buffer.free();
        job.buffer.set(None);
    }
    record.last_us.set(elapsed_us(start, os::performance_counter()));
    if record.last_us.get() > record.max_us.get() {
        record.max_us.set(record.last_us.get());
    }
    started.is_some() || record.stage.get().bytes().is_some_and(|text| text.first() == Some(&b'w'))
}

/// The first full census is only available before the second capture opens.
fn first_ready(scans: u64, open: bool) -> bool {
    scans == 1 && !open
}

/// Write the first complete census once it has closed.
#[test]
fn only_the_closed_first_census_is_eligible() {
    assert!(!first_ready(0, false));
    assert!(first_ready(1, false));
    assert!(!first_ready(1, true));
    assert!(!first_ready(2, false));
}

/// Request a full first capture for an early split. Clear the request on failure.
pub fn first_whole() -> bool {
    if !first_ready(STATE.census.scans.get(), STATE.capture.is_open.get() != 0) {
        stage(c"not_first");
        return false;
    }
    STATE.record.full_next.store(1, Ordering::SeqCst);
    let ok = write(STATE.census.tick.get());
    if !ok {
        STATE.record.full_next.store(0, Ordering::SeqCst);
    }
    ok
}

/// The record files' status row into `out`: settles a finished record first (C: world_record_status); snprintf's
/// count.
pub fn status(out: &mut [u8]) -> i32 {
    settle(false);
    let record = &STATE.record;
    let mut row = Row::begin(out);
    row.append_text("keep=").append_uint(record.keep.get());
    row.append_text(" writes=").append_u64(record.writes.get());
    row.append_text(" failures=").append_u64(record.failures.get());
    row.append_text(" rows=").append_u64(record.last_rows.get());
    row.append_text(" bytes=").append_u64(record.last_bytes.get());
    row.append_text(" us=").append_u64(record.last_us.get());
    row.append_text(" max_us=").append_u64(record.max_us.get());
    row.append_text(" stage=").append_ctext(record.stage.get());
    row.append_text(" full=").append_u64(record.full_writes.get());
    row.append_text(":").append_int(record.full_next.load(Ordering::SeqCst));
    row.length()
}
