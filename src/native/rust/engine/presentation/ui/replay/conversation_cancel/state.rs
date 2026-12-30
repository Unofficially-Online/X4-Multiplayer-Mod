//! What the conversation cancel keeps: its page, the entry's new bytes, why it is off (written at arming and at
//! the stop, UI thread), the tests' stand-in for the trampoline, and three interlocked counters.
use x4::patch::CodePage;
use x4::{AtomicI64, CText, Cell, Ordering};

use super::types::{CancelFn, DialogFn, KEYS, OUTCOMES, PAGE_BYTES, PATCHED, PHASES, SITES};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Our page near the entry: the stub and the trampoline; allocated once, never freed (cvc_page).
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// The entry's five bytes as ours: `jmp rel32` to the stub (cvc_patched).
    pub patched: Cell<[u8; PATCHED]>,
    /// The entry jumps to our stub (cvc_installed).
    pub installed: Cell<i32>,
    /// Why the hook is off: off, pins, page, entry, restore; "-" while on (cvc_why).
    pub why: Cell<CText>,
    /// Tests: called in place of the trampoline (cvc_original_test).
    pub original_test: Cell<Option<CancelFn>>,
    /// Cancel calls kept for another player's conversation (cvc_kept; interlocked).
    pub kept: AtomicI64,
    /// Cancel calls refused for this client's own conversation (cvc_refused; interlocked).
    pub refused: AtomicI64,
    /// Cancel calls passed to X4's code (cvc_passed; interlocked).
    pub passed: AtomicI64,
    /// Own conversation cancels queued.
    pub sent: AtomicI64,
    /// Captures at a known menu site.
    pub sites: [AtomicI64; SITES],
    /// Captures outside known sites by local phase.
    pub phases: [AtomicI64; PHASES],
    /// Per-key counts in outcome order.
    pub dialog: [AtomicI64; KEYS * OUTCOMES],
    /// Pinned X4 input entry, or the unit test's substitute.
    pub handler: Cell<Option<DialogFn>>,
    /// Tests replace the current-conversation query.
    pub current: Cell<Option<extern "C" fn() -> i32>>,
    /// The last step in which a menu change is the talk's own page coming up; 0: none was asked for (UI thread).
    pub page_until: Cell<u64>,
    /// Ends of the talk not sent for that.
    pub page_kept: AtomicI64,
    /// Successful skips at replay.
    pub applied: AtomicI64,
    /// Skips refused at replay.
    pub skipped: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    page: Cell::new(None),
    patched: Cell::new([0; PATCHED]),
    installed: Cell::new(0),
    why: Cell::new(CText::of(c"off")),
    original_test: Cell::new(None),
    kept: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    passed: AtomicI64::new(0),
    sent: AtomicI64::new(0),
    sites: [const { AtomicI64::new(0) }; SITES],
    phases: [const { AtomicI64::new(0) }; PHASES],
    dialog: [const { AtomicI64::new(0) }; KEYS * OUTCOMES],
    handler: Cell::new(None),
    current: Cell::new(None),
    page_until: Cell::new(0),
    page_kept: AtomicI64::new(0),
    applied: AtomicI64::new(0),
    skipped: AtomicI64::new(0),
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, Ordering::SeqCst);
}

/// Why the hook is off (or "-"), as C assigns a string literal to cvc_why.
pub fn set_why(why: &'static core::ffi::CStr) {
    STATE.why.set(CText::of(why));
}
