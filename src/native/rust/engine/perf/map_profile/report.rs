//! Local file writer for `perf::map_profile` (`X4MP_MAP_PROFILE_FILE=<path>`: `<path>.00`, `.01`, ...).
//!
//! Writes a tab-separated summary of VM-state totals (`I`, `J`, `C`, `G`, `N`, other), UI move timings, and
//! all sampled LuaJIT stacks sorted descending by sample count. The first `LINES` of them also go into the client's
//! debug log (`MAP_PROFILE_ROW`), which comes home from every test machine.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;
use x4::os::File;

use super::switches;
use super::table::{self, BUCKET_OPEN, BucketTotals, Entry};
use crate::diagnostics::crash_note::note_write;

/// Profiled moves between periodic file flushes.
const EVERY: u64 = 500;
/// Maximum wide-path length (`MAX_PATH`).
const PATH: usize = 260;
/// Maximum formatted line length.
const LINE: usize = 320;
/// Stacks written into the debug log at each flush, the most expensive first.
const LINES: usize = 150;
/// Flushes so far.
static FLUSHES: AtomicU64 = AtomicU64::new(0);
/// Last move count that triggered a flush.
static LAST_FLUSH: AtomicU64 = AtomicU64::new(0);
/// Number of report files written so far.
static FILES: AtomicU64 = AtomicU64::new(0);

/// Summary counts handed from `mod.rs` into the report header.
#[derive(Clone, Copy)]
pub(super) struct Summary {
    /// Active profiler mode (`1` open-map only, `2` all UI moves).
    pub(super) mode: u32,
    /// Moves profiled while a fullscreen menu was open.
    pub(super) open_moves: u64,
    /// Cumulative `UIController::Move` nanoseconds while open.
    pub(super) open_ns: u64,
    /// Moves profiled while no fullscreen menu was open.
    pub(super) closed_moves: u64,
    /// Cumulative `UIController::Move` nanoseconds while closed.
    pub(super) closed_ns: u64,
}

/// Flush periodically once `EVERY` additional profiled moves have completed.
pub(super) fn maybe_flush(summary: Summary) {
    let total_moves = summary.open_moves.saturating_add(summary.closed_moves);
    let last = LAST_FLUSH.load(Relaxed);
    if total_moves >= last.saturating_add(EVERY)
        && LAST_FLUSH.compare_exchange(last, total_moves, Relaxed, Relaxed).is_ok()
    {
        write_now(summary);
    }
}

/// Build the next wide output path (`<X4MP_MAP_PROFILE_FILE>.NN`), or `None` when unset/empty.
fn next_path() -> Option<[u16; PATH]> {
    let mut text = [0u8; PATH - 4];
    let length = switches::setting(c"X4MP_MAP_PROFILE_FILE", &mut text) as usize;
    let bytes = text.get(..length).filter(|t| !t.is_empty())?;
    let mut wide = [0u16; PATH];
    for (unit, &byte) in wide.iter_mut().zip(bytes.iter()) {
        *unit = u16::from(byte);
    }
    let n = FILES.fetch_add(1, Relaxed) % 100;
    wide[length] = u16::from(b'.');
    wide[length + 1] = u16::from(b'0') + (n / 10) as u16;
    wide[length + 2] = u16::from(b'0') + (n % 10) as u16;
    Some(wide)
}

/// Append one bucket's VM-state summary line (`open_vm` or `closed_vm`).
fn write_vm_line(file: &mut File, label: &str, totals: BucketTotals) {
    let mut buf = [0u8; LINE];
    let mut row = Row::begin(&mut buf);
    row.append_text(label)
        .u64("samples", totals.samples)
        .u64("I", totals.vm[0])
        .u64("J", totals.vm[1])
        .u64("C", totals.vm[2])
        .u64("G", totals.vm[3])
        .u64("N", totals.vm[4])
        .u64("other", totals.vm[5])
        .append_text("\n");
    let length = row.finish().min(LINE);
    let _ = file.write(&buf[..length]);
}

/// One line of the debug log.
fn log(fill: impl FnOnce(&mut Row<'_>)) {
    let mut buf = [0u8; 2 * LINE];
    let mut row = Row::begin(&mut buf);
    fill(&mut row);
    row.append_text("\r\n");
    let length = row.len();
    if length != 0 && length < buf.len() {
        note_write::write(&buf[..length]);
    }
}

/// The totals and the most expensive stacks into the debug log; the numbers run on from flush to flush.
fn write_log(summary: Summary, totals: [BucketTotals; 2], order: &[usize], read: &dyn Fn(usize) -> Entry) {
    let flush = FLUSHES.fetch_add(1, Relaxed);
    log(|row| {
        row.append_text("[X4LAN] NATIVE_GATE MAP_PROFILE flush=").append_u64(flush);
        row.u64("open_moves", summary.open_moves).u64("open_us", summary.open_ns / 1000);
        row.u64("closed_moves", summary.closed_moves).u64("closed_us", summary.closed_ns / 1000);
        row.u64("open_samples", totals[0].samples).u64("closed_samples", totals[1].samples);
        row.u64("unique", order.len() as u64).u64("dropped", table::dropped());
    });
    for &idx in order.iter().take(LINES) {
        let entry = read(idx);
        log(|row| {
            row.append_text("[X4LAN] NATIVE_GATE MAP_PROFILE_ROW flush=").append_u64(flush);
            row.append_text(if entry.bucket == BUCKET_OPEN { " open samples=" } else { " closed samples=" });
            row.append_u64(entry.samples).append_text(" stack=");
            row.append_chars(&entry.text[..usize::from(entry.len)]);
        });
    }
}

/// Write the complete sorted profile snapshot into the debug log and to the next numbered output file.
pub(super) fn write_now(summary: Summary) {
    table::snapshot(|totals, order, read| {
        write_log(summary, totals, order, read);
        let Some(mut file) = next_path().and_then(|path| File::create(&path)) else {
            return;
        };
        let mut head = [0u8; LINE];
        let mut row = Row::begin(&mut head);
        row.uint("mode", summary.mode)
            .u64("open_moves", summary.open_moves)
            .u64("open_us", summary.open_ns / 1000)
            .u64("closed_moves", summary.closed_moves)
            .u64("closed_us", summary.closed_ns / 1000)
            .u64("unique", order.len() as u64)
            .u64("dropped", table::dropped())
            .append_text("\n");
        let length = row.finish().min(LINE);
        let _ = file.write(&head[..length]);

        write_vm_line(&mut file, "# open ", totals[0]);
        write_vm_line(&mut file, "# closed ", totals[1]);

        let columns = b"bucket\tsamples\tpct10\tI\tJ\tC\tG\tN\tother\tstack\n";
        let _ = file.write(columns);

        for &idx in order {
            let entry: Entry = read(idx);
            let bucket_total = totals[usize::from(entry.bucket - 1)].samples.max(1);
            let pct10 = entry.samples.saturating_mul(1000) / bucket_total;
            let mut buf = [0u8; LINE];
            let mut row = Row::begin(&mut buf);
            row.append_text(if entry.bucket == BUCKET_OPEN { "open\t" } else { "closed\t" })
                .append_u64(entry.samples)
                .append_text("\t")
                .append_u64(pct10);
            for count in entry.vm {
                row.append_text("\t").append_u64(count);
            }
            row.append_text("\t").append_chars(&entry.text[..usize::from(entry.len)]).append_text("\n");
            let length = row.finish().min(LINE);
            let _ = file.write(&buf[..length]);
        }
    });
}
