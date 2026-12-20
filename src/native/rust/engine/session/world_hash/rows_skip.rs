//! Cut 2 of the spread census read (X4MP_SPREAD_SKIP, default FAST/1; `=0` turns it off): a saved row whose object X4's find no longer
//! knew at the row's last read is not looked up again in a spread part, and its four digests stand. X4 never gives a
//! runtime ID out twice, so such a row reads absent again, with the same digests. The parts of the cut also skip the
//! per-row zeroing of the four 1 KB input buffers (only the used bytes are ever hashed) and look up the next watch's
//! key once per watch instead of copying the watch at every row. 'verify' reads every row as before, also the rows
//! the cut would skip, and counts each of those that did not read absent with the same digests (mismatch).
//! 'alternate' switches off / fast in blocks of 30 parts, control first, the order flipped in each cycle: the
//! WORLD_HASH_SPREAD row then carries both modes' part times (and sampled row times) from one game.
use x4::{Cell, Row, RunTable, os};

use super::state::STATE;
use super::types::{DOMAINS, Item};

/// The setting: every part reads every row as before.
pub const OFF: u32 = 0;
/// The setting: rows known gone are not read.
pub const FAST: u32 = 1;
/// The setting: every row read; the rows the cut would skip compared.
pub const VERIFY: u32 = 2;
/// The setting: OFF and FAST in blocks of parts.
pub const ALTERNATE: u32 = 3;
/// Parts of one block of the alternate setting.
pub const BLOCK: u64 = 30;
/// Rows of which one is timed in a part (its find, read and digests).
pub const SAMPLE: u32 = 16;

/// The live find gave an object.
pub const FIND_OBJECT: u8 = 0;
/// X4's own find gave none: the object is gone for good.
pub const FIND_NULL: u8 = 1;
/// The live find gave none for another reason (dead, the camera anchor's), or no find ran.
pub const FIND_OTHER: u8 = 2;

/// Counters of one part mode (OFF, FAST, VERIFY).
#[derive(Clone, Copy)]
pub struct Times {
    /// Parts read.
    pub parts: u64,
    /// Rows of those parts.
    pub rows: u64,
    /// Their time in microseconds.
    pub us: u64,
    /// Rows timed (one in SAMPLE).
    pub sampled: u64,
    /// The timed rows' find, in performance counter ticks.
    pub find: u64,
    /// The timed rows' read (record, timing, watch).
    pub read: u64,
    /// The timed rows' digests.
    pub digest: u64,
}

impl Times {
    /// All zero.
    pub const ZERO: Times = Times { parts: 0, rows: 0, us: 0, sampled: 0, find: 0, read: 0, digest: 0 };
}

/// The cut's state (UI thread, at a step boundary, like the census).
pub struct Skip {
    /// The mode of the part being read: OFF outside spread parts.
    pub part: Cell<u32>,
    /// The setting of the last spread part.
    pub setting: Cell<u32>,
    /// A spread part with the setting on is being read: one row in SAMPLE is timed.
    pub timing: Cell<bool>,
    /// Why the live find's last call gave what it gave (FIND_*).
    pub find: Cell<u8>,
    /// Per saved row: the runtime ID its last read found gone (FIND_NULL), else 0.
    marks: Cell<Option<RunTable<u64>>>,
    /// Rows `marks` holds.
    marks_rows: Cell<u32>,
    /// Rows marked now.
    pub marked: Cell<u64>,
    /// Rows not read (FAST).
    pub skipped: Cell<u64>,
    /// Rows read that FAST would have skipped (VERIFY).
    pub compared: Cell<u64>,
    /// Of those, rows that did not read absent with the same digests.
    pub mismatch: Cell<u64>,
    /// Per part mode (OFF, FAST, VERIFY): parts, rows and times while the setting is not OFF.
    pub times: Cell<[Times; 3]>,
}

/// The one cut state.
pub static SKIP: Skip = Skip {
    part: Cell::new(OFF),
    setting: Cell::new(OFF),
    timing: Cell::new(false),
    find: Cell::new(FIND_OTHER),
    marks: Cell::new(None),
    marks_rows: Cell::new(0),
    marked: Cell::new(0),
    skipped: Cell::new(0),
    compared: Cell::new(0),
    mismatch: Cell::new(0),
    times: Cell::new([Times::ZERO; 3]),
};

/// The setting from its text: fast or 1, verify or 2, alternate or 3; anything else is OFF.
pub fn parse(text: &[u8]) -> u32 {
    match text {
        b"fast" | b"1" => FAST,
        b"verify" | b"2" => VERIFY,
        b"alternate" | b"3" => ALTERNATE,
        _ => OFF,
    }
}

/// Resolve the `X4MP_SPREAD_SKIP` environment buffer (`n == 0` unset defaults to `FAST`; `"0"` or invalid text -> `OFF`).
pub fn resolve(n: usize, text: &[u8]) -> u32 {
    if n == 0 {
        FAST
    } else if n >= text.len() {
        OFF
    } else {
        parse(&text[..n])
    }
}

/// The setting from the environment key X4MP_SPREAD_SKIP (unset: FAST; `"0"` or invalid: OFF).
pub fn setting() -> u32 {
    let mut text = [0u8; 16];
    let n = crate::perf::switches::setting(c"X4MP_SPREAD_SKIP", &mut text) as usize;
    resolve(n, &text)
}

/// The mode of the part at `tick` of the cycle opened at `first`, `cycles` published before: ALTERNATE reads OFF in
/// the even blocks of BLOCK parts and FAST in the odd ones, flipped in every other cycle.
pub fn part_mode(setting: u32, tick: u64, first: u64, cycles: u64) -> u32 {
    if setting != ALTERNATE {
        return setting;
    }
    if (tick.wrapping_sub(first) / BLOCK).wrapping_add(cycles).is_multiple_of(2) { OFF } else { FAST }
}

/// The marks table for `rows` saved rows: kept while the count stands, else a new zeroed one.
fn marks_for(rows: u32) -> Option<RunTable<u64>> {
    if rows == 0 {
        return None;
    }
    if SKIP.marks_rows.get() == rows
        && let Some(table) = SKIP.marks.get()
    {
        return Some(table);
    }
    if let Some(old) = SKIP.marks.get() {
        SKIP.marks.set(None);
        let _ = old.release();
    }
    SKIP.marked.set(0);
    let table = RunTable::<u64>::allocate(rows as usize);
    SKIP.marks.set(table);
    SKIP.marks_rows.set(if table.is_some() { rows } else { 0 });
    table
}

/// The decision on its own: row `index` of `saved` rows, its runtime ID and its mark, after `scans` captures.
pub fn would_skip(index: u32, saved: u32, runtime: u64, mark: u64, scans: u64) -> bool {
    index < saved && runtime != 0 && mark == runtime && scans != 0
}

/// Whether FAST or VERIFY treats row `index` (held in `item`) as gone: marked at its last read, its runtime ID
/// the same, and a capture published since (the first capture counts every row as changed).
pub fn known_gone(index: u32, item: &Item) -> bool {
    let rows = STATE.census.count.get();
    if SKIP.part.get() == OFF || index >= rows || SKIP.marks_rows.get() != rows {
        return false;
    }
    let Some(marks) = SKIP.marks.get() else { return false };
    would_skip(index, rows, item.runtime, marks.at(index as usize), STATE.census.scans.get())
}

/// After row `index` was read (any capture, any part mode, once a spread part saw the setting on): mark it when
/// X4's find gave no object, clear a mark else. With the setting OFF nothing is kept.
pub fn note(index: u32, item: &Item) {
    let rows = STATE.census.count.get();
    if SKIP.setting.get() == OFF || index >= rows {
        return;
    }
    let gone = SKIP.find.get() == FIND_NULL && item.runtime != 0;
    if !gone && SKIP.marks_rows.get() != rows {
        return;
    }
    let Some(marks) = marks_for(rows) else { return };
    let old = marks.at(index as usize);
    let new = if gone { item.runtime } else { 0 };
    if old != new {
        marks.set_at(index as usize, new);
        SKIP.marked.set(if new != 0 { SKIP.marked.get() + 1 } else { SKIP.marked.get().saturating_sub(1) });
    }
}

/// The existing marks table when its length matches `rows` (no allocation, no per-row room lookups).
pub fn marks_ready(rows: u32) -> Option<RunTable<u64>> {
    (rows != 0 && SKIP.marks_rows.get() == rows).then(|| SKIP.marks.get()).flatten()
}

/// Update `marks[index]` directly after row `index` was read (hoisted-slice fast path of `note`).
pub fn note_in(marks: &mut [u64], index: u32, item: &Item) {
    let gone = SKIP.find.get() == FIND_NULL && item.runtime != 0;
    let old = marks[index as usize];
    let new = if gone { item.runtime } else { 0 };
    if old != new {
        marks[index as usize] = new;
        SKIP.marked.set(if new != 0 { SKIP.marked.get() + 1 } else { SKIP.marked.get().saturating_sub(1) });
    }
}

/// VERIFY: row `index` was read although the cut would have skipped it; `previous_hash` is its digests before.
pub fn verify(item: &Item, previous_hash: &[[u8; 32]; DOMAINS]) {
    SKIP.compared.set(SKIP.compared.get() + 1);
    if SKIP.find.get() != FIND_NULL || item.hash != *previous_hash || item.flags != 0 || item.r#type != 0 {
        SKIP.mismatch.set(SKIP.mismatch.get() + 1);
    }
}

/// Add one timed row's find, read and digest ticks to the part mode's counters.
pub fn sample_add(find: i64, read: i64, digest: i64) {
    let mut times = SKIP.times.get();
    let t = &mut times[SKIP.part.get().min(2) as usize];
    t.sampled += 1;
    t.find = t.find.wrapping_add(find.max(0) as u64);
    t.read = t.read.wrapping_add(read.max(0) as u64);
    t.digest = t.digest.wrapping_add(digest.max(0) as u64);
    SKIP.times.set(times);
}

/// Add a part read in `mode` of `rows` rows and `us` microseconds to its counters (only while the setting is on).
pub fn part_add(mode: u32, rows: u64, us: u64) {
    if SKIP.setting.get() == OFF {
        return;
    }
    let mut times = SKIP.times.get();
    let t = &mut times[mode.min(2) as usize];
    t.parts += 1;
    t.rows += rows;
    t.us += us;
    SKIP.times.set(times);
}

/// Microseconds of `ticks` performance counter ticks.
fn ticks_us(ticks: u64, frequency: i64) -> u64 {
    if frequency > 0 { ticks.wrapping_mul(1_000_000) / frequency as u64 } else { 0 }
}

/// The WORLD_HASH_SPREAD row's tail while the setting is not OFF: the setting, the cut's counts, and per part mode
/// parts/rows/us and the sampled rows' count/find/read/digest microseconds.
pub fn status(row: &mut Row<'_>) {
    let setting = SKIP.setting.get();
    if setting == OFF && SKIP.skipped.get() == 0 && SKIP.compared.get() == 0 {
        return;
    }
    row.append_text(" skip=").append_uint(setting);
    row.append_text(" skipped=").append_u64(SKIP.skipped.get());
    row.append_text(" compared=").append_u64(SKIP.compared.get());
    row.append_text(" mismatch=").append_u64(SKIP.mismatch.get());
    row.append_text(" marked=").append_u64(SKIP.marked.get());
    let frequency = os::performance_frequency();
    for (name, t) in [" off=", " fast=", " verify="].into_iter().zip(SKIP.times.get()) {
        row.append_text(name).append_u64(t.parts).append_text("/").append_u64(t.rows).append_text("/");
        row.append_u64(t.us).append_text("/").append_u64(t.sampled).append_text("/");
        row.append_u64(ticks_us(t.find, frequency)).append_text("/").append_u64(ticks_us(t.read, frequency));
        row.append_text("/").append_u64(ticks_us(t.digest, frequency));
    }
}

/// The setting's texts and their modes, plus unset defaulting to FAST (`1`).
#[test]
fn settings_parse() {
    assert_eq!(parse(b"fast"), FAST);
    assert_eq!(parse(b"1"), FAST);
    assert_eq!(parse(b"verify"), VERIFY);
    assert_eq!(parse(b"alternate"), ALTERNATE);
    assert_eq!(parse(b"0"), OFF);
    assert_eq!(parse(b"off"), OFF);
    assert_eq!(parse(b""), OFF);
    assert_eq!(parse(b"FAST"), OFF);
    assert_eq!(resolve(0, &[0u8; 16]), FAST);
    assert_eq!(resolve(1, b"0\0\0\0"), OFF);
    assert_eq!(resolve(1, b"1\0\0\0"), FAST);
    assert_eq!(resolve(6, b"verify\0\0"), VERIFY);
    assert_eq!(resolve(16, &[b'1'; 16]), OFF);
}

/// ALTERNATE starts with a control block, switches every BLOCK parts, and flips its order each cycle, so each row
/// range is read in both modes; the other settings are their own mode at every part.
#[test]
fn alternate_blocks_start_with_control() {
    assert_eq!(part_mode(ALTERNATE, 2, 2, 0), OFF);
    assert_eq!(part_mode(ALTERNATE, 2 + BLOCK - 1, 2, 0), OFF);
    assert_eq!(part_mode(ALTERNATE, 2 + BLOCK, 2, 0), FAST);
    assert_eq!(part_mode(ALTERNATE, 2 + 2 * BLOCK, 2, 0), OFF);
    assert_eq!(part_mode(ALTERNATE, 2, 2, 1), FAST);
    assert_eq!(part_mode(ALTERNATE, 2 + BLOCK, 2, 1), OFF);
    let (mut off, mut fast) = (0, 0);
    for cycle in 0..2 {
        for tick in 901..1801 {
            match part_mode(ALTERNATE, tick, 901, cycle) {
                OFF => off += 1,
                _ => fast += 1,
            }
        }
    }
    assert_eq!((off, fast), (900, 900));
    for setting in [OFF, FAST, VERIFY] {
        assert_eq!(part_mode(setting, 1234, 901, 3), setting);
    }
}

/// Only a saved row whose mark is its own runtime ID, after the first capture, is skipped: never a created row, a
/// joiner's gone row (runtime 0), a row whose mark belongs to another object, or any row before a capture.
#[test]
fn only_marked_saved_rows_after_a_capture_skip() {
    assert!(would_skip(5, 10, 77, 77, 1));
    assert!(!would_skip(10, 10, 77, 77, 1));
    assert!(!would_skip(5, 10, 0, 0, 1));
    assert!(!would_skip(5, 10, 77, 78, 1));
    assert!(!would_skip(5, 10, 77, 0, 1));
    assert!(!would_skip(5, 10, 77, 77, 0));
}
