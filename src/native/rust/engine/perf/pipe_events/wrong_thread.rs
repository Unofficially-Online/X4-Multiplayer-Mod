//! X4MP_PIPE_EVENTS_ASSERT=1: a direct call of an event or listener entry from a thread that is neither the
//! MoveWorker nor inside a scope is counted; the first ones are written with the thread and its call stack.
use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, image, os};

use super::sites::Site;
use crate::diagnostics::crash_note::note_write;

/// Lines written.
const LINES: u64 = 32;
/// Stack frames in a line.
const FRAMES: usize = 10;

/// Wrong-thread calls per site.
static CALLS: [AtomicU64; Site::COUNT] = [const { AtomicU64::new(0) }; Site::COUNT];
/// Wrong-thread touches told by `assert_main`.
static NAMED: AtomicU64 = AtomicU64::new(0);
/// Lines written or refused.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

/// The run has begun: loading and boot use X4's own job threads.
fn playing() -> bool {
    gate::active() && gate::tick() != 0 && !gate::loading()
}

/// One line: where, which thread, the callers as 9.00 RVAs.
fn report(name: &str) {
    if WRITTEN.fetch_add(1, Relaxed) >= LINES {
        return;
    }
    let mut frames = [ptr::null_mut::<c_void>(); FRAMES];
    let count = os::capture_rtl(2, &mut frames);
    let mut buffer = [0u8; 384];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE PIPE_EV_DIRECT site=").append_text(name);
    row.append_text(" tid=").append_uint(os::thread_id());
    row.append_text(" tick=").append_u64(gate::tick()).append_text(" frames=");
    for (i, &frame) in frames[..count].iter().enumerate() {
        row.append_text(if i != 0 { "," } else { "" });
        if image::contains(frame.cast_const().cast()) {
            row.append_hex(image::rva900_of(Address::new(frame as usize)) as u32);
        } else {
            row.append_text("-");
        }
    }
    row.append_text("\r\n");
    let length = row.len();
    if length != 0 && length < buffer.len() {
        note_write::write(&buffer[..length]);
    }
}

/// A hooked entry was reached outside every scope.
pub(super) fn site(site: Site) {
    if super::on_main() || !playing() {
        return;
    }
    CALLS[site as usize].fetch_add(1, Relaxed);
    report(site.name());
}

/// For a lane's own structures: the caller is the MoveWorker. Tells (counted, the first ones written) and answers
/// false on any other thread.
#[allow(dead_code)] // the audit of the frozen copy
pub(crate) fn assert_main(name: &'static str) -> bool {
    if super::on_main() {
        return true;
    }
    if super::asserting() && playing() {
        NAMED.fetch_add(1, Relaxed);
        report(name);
    }
    false
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pev_wrong_named", NAMED.load(Relaxed));
    for site in Site::ALL {
        let n = CALLS[site as usize].load(Relaxed);
        if n != 0 {
            row.key_join("pev_wrong_", site.name()).append_u64(n);
        }
    }
}
