//! The rows of play for the note file (C's `crash_note_write`): put aside here, and the step watch's thread writes them,
//! 250 ms later at most. `note_write` opened two files for a row and waited until each was on the disk. On a busy disk that
//! takes seconds, and whoever waits for the thread that writes stands as long: a pathing worker's row in the middle of
//! its pass held the step for 2.5 to 5 s, and at 5 s the game ended for everybody (reason 23). MEASURED: seven such
//! steps of three games, and a worker wrote a row in each. So no thread of the step opens, writes or flushes the file.
//! Written at once, by `note_write`: the lines of a crash, of a taken-over filter and of the process's end, the step
//! watch's own, and every row while no watch runs (tests, the start menu before the probe), or when there is no room.
//! Nothing reads any of them back.
use core::sync::atomic::{
    AtomicBool, AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, os, thread};

use super::note_write;

/// Bytes of rows kept until the watch's next poll.
const ROOM: usize = 1 << 16;
/// Tries for the rows before a thread gives up: whoever has them only copies them.
const TRIES: u32 = 1 << 16;
/// A writing this long is told, in microseconds,
const SLOW_US: i64 = 100_000;
/// and so many of them, with the first writing of all.
const TOLD: u32 = 32;
/// The process ends: so long for a writing that is under way, in rounds of 10 ms.
const END_ROUNDS: u32 = 100;
/// The watch's thread says that it is there: so long for the rows, in rounds of 1 ms. Without its word they are not put
/// aside at all, or lie there for ever.
const WATCH_ROUNDS: u32 = 1000;

/// The rows put aside.
struct Aside {
    /// A thread has the fields below.
    busy: AtomicBool,
    /// The rows, one behind the other.
    text: Cell<[u8; ROOM]>,
    /// Their bytes.
    length: Cell<usize>,
    /// Rows there was no room for, since the last poll: their threads wrote them.
    over: Cell<u32>,
    /// Rows whose threads could not have the fields in `TRIES`, since the last poll: they wrote them too.
    late: AtomicU32,
    /// The watch's thread, 0: none runs.
    watch: Cell<u32>,
}

/// What is being written, by whoever has `IS_WRITING`.
struct Out {
    /// The rows taken from `ASIDE`.
    text: Cell<[u8; ROOM]>,
    /// `NOTE_ASIDE` rows so far.
    told: Cell<u32>,
}

/// The one place rows of play are put aside in.
static ASIDE: Aside = Aside::new();
/// The one copy that goes to the disk.
static OUT: Out = Out { text: Cell::new([0; ROOM]), told: Cell::new(0) };
/// A thread is writing `OUT`.
static IS_WRITING: AtomicBool = AtomicBool::new(false);

impl Aside {
    /// Nothing put aside, no watch.
    const fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
            text: Cell::new([0; ROOM]),
            length: Cell::new(0),
            over: Cell::new(0),
            late: AtomicU32::new(0),
            watch: Cell::new(0),
        }
    }

    /// `body` with the rows; None: they could not be had (at the process's end a thread may have died with them).
    fn with<R>(&self, body: impl FnOnce() -> R) -> Option<R> {
        for _ in 0..TRIES {
            if !self.busy.swap(true, Acquire) {
                let result = body();
                self.busy.store(false, Release);
                return Some(result);
            }
            thread::yield_processor();
        }
        None
    }

    /// `row` of `thread` is put aside; false: the thread writes it.
    fn put(&self, row: &[u8], thread: u32) -> bool {
        let is_put = self.with(|| {
            if [0, thread].contains(&self.watch.get()) {
                return false;
            }
            let at = self.length.get();
            if row.len() > ROOM - at {
                self.over.bump();
                return false;
            }
            self.text.with_mut(|text| text[at..at + row.len()].copy_from_slice(row));
            self.length.set(at + row.len());
            true
        });
        is_put.unwrap_or_else(|| {
            self.late.fetch_add(1, Relaxed);
            false
        })
    }

    /// The rows put aside so far into `out`: their length, and how many had no room.
    fn take(&self, out: &mut [u8]) -> (usize, u32) {
        let taken = self.with(|| {
            let length = self.length.get();
            self.text.with_mut(|text| out[..length].copy_from_slice(&text[..length]));
            let over = self.over.get();
            self.length.set(0);
            self.over.set(0);
            (length, over)
        });
        taken.unwrap_or_default()
    }
}

/// A row of play.
pub fn write(row: &[u8]) {
    if !ASIDE.put(row, os::thread_id()) {
        note_write::write(row);
    }
}

/// The step watch's thread begins (true) or ends. It may wait: whoever has the rows may be off its processor.
pub fn watched(is_watched: bool) {
    let watch = if is_watched { os::thread_id() } else { 0 };
    for _ in 0..WATCH_ROUNDS {
        if ASIDE.with(|| ASIDE.watch.set(watch)).is_some() {
            return;
        }
        thread::sleep(1);
    }
}

/// The step watch's thread, at each poll: what was put aside goes into the note file. Nobody waits while it does. The
/// first time, and when the disk was slow or a thread had to write its row itself, a row says so. False: another thread
/// is at it.
pub fn write_out() -> bool {
    if IS_WRITING.swap(true, Acquire) {
        return false;
    }
    OUT.text.with_mut(|rows| {
        let (length, over) = ASIDE.take(rows);
        if length != 0 {
            let begin = os::performance_counter();
            note_write::write_play(&rows[..length]);
            let late = ASIDE.late.swap(0, Relaxed);
            tell(length, os::performance_counter() - begin, over, late);
        }
    });
    IS_WRITING.store(false, Release);
    true
}

/// The process is about to end: the rows still put aside.
pub fn write_out_at_end() {
    for _ in 0..END_ROUNDS {
        if write_out() {
            return;
        }
        thread::sleep(10);
    }
}

/// The `NOTE_ASIDE` row behind a writing of `length` bytes that took `ticks` of the performance counter.
fn tell(length: usize, ticks: i64, over: u32, late: u32) {
    let us = ticks.max(0).saturating_mul(1_000_000) / os::performance_frequency().max(1);
    let told = OUT.told.get();
    if told >= TOLD || (told != 0 && us < SLOW_US && over == 0 && late == 0) {
        return;
    }
    OUT.told.set(told + 1);
    let mut buffer = [0u8; 128];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE NOTE_ASIDE bytes=").append_u64(length as u64);
    row.append_text(" us=").append_u64(us as u64);
    row.append_text(" over=").append_uint(over);
    row.append_text(" late=").append_uint(late).append_text("\r\n");
    let length = row.len();
    if length != 0 && length < buffer.len() {
        note_write::write_play(&buffer[..length]);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::{vec, vec::Vec};

    use super::*;

    /// The watch's thread, and one of the step.
    const WATCH: u32 = 7;
    const STEP: u32 = 8;

    #[test]
    fn rows_wait_for_the_watch() {
        static ROWS: Aside = Aside::new();
        let mut out = vec![0u8; ROOM];
        assert!(!ROWS.put(b"at once", STEP), "no watch: the thread writes it");
        ROWS.watch.set(WATCH);
        assert!(!ROWS.put(b"a hang", WATCH), "the watch's own are written at once");
        assert_eq!(ROWS.take(&mut out), (0, 0));
        assert!(ROWS.put(b"one\r\n", STEP) && ROWS.put(b"two\r\n", STEP));
        assert_eq!(ROWS.take(&mut out), (10, 0));
        assert_eq!(&out[..10], b"one\r\ntwo\r\n");
        assert_eq!(ROWS.take(&mut out), (0, 0), "each goes out once");
    }

    #[test]
    fn a_row_without_room_is_its_threads_own() {
        static ROWS: Aside = Aside::new();
        ROWS.watch.set(WATCH);
        let mut out = vec![0u8; ROOM];
        assert!(ROWS.put(&[b'a'; ROOM - 3], STEP));
        assert!(!ROWS.put(b"four", STEP));
        assert!(ROWS.put(b"xyz", STEP), "a shorter one still fits");
        assert!(!ROWS.put(b"z", STEP));
        assert_eq!(ROWS.take(&mut out), (ROOM, 2));
        assert_eq!(&out[ROOM - 4..], b"axyz");
        assert!(ROWS.put(b"four", STEP));
        assert_eq!(ROWS.take(&mut out), (4, 0));
    }

    #[test]
    fn who_died_with_the_rows_holds_nobody() {
        static ROWS: Aside = Aside::new();
        ROWS.watch.set(WATCH);
        ROWS.busy.store(true, Release);
        assert!(!ROWS.put(b"row", STEP));
        assert_eq!(ROWS.late.load(Relaxed), 1, "told: its thread wrote it");
        assert_eq!(ROWS.take(&mut [0u8; 8]), (0, 0));
    }

    #[test]
    fn rows_of_many_threads_stay_whole() {
        static ROWS: Aside = Aside::new();
        ROWS.watch.set(WATCH);
        // a thread that gave up would write its row itself
        let put = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8u8)
                .map(|own| scope.spawn(move || (0..100).filter(|_| ROWS.put(&[b'0' + own; 8], STEP)).count()))
                .collect();
            threads.into_iter().map(|one| one.join().unwrap()).sum::<usize>()
        });
        let mut out = vec![0u8; ROOM];
        let (length, over) = ROWS.take(&mut out);
        assert_eq!((length, over), (put * 8, 0));
        assert!(put > 0 && out[..length].chunks(8).all(|row| row.iter().all(|&one| one == row[0])));
    }
}
