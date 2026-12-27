//! What HUD weapons keeps: the hook (the UI thread at arming, the main thread at the check and the stop; kept C
//! writes the page, the sites' bytes and installed), X4's two tests, the tests' seams, and the readers' counters
//! (the UI thread, atomic as C's Interlocked).
use core::ffi::c_int;
use core::sync::atomic::AtomicI64;

use x4::{Address, CText, Cell};

use super::c_api::{Functions, ShipTest};
use super::types::{SITES, SLOT_COUNTERS, TESTS};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Arming succeeded once.
    pub armed: Cell<c_int>,
    /// The nine sites call our trampolines (kept C's install and restore write it).
    pub installed: Cell<c_int>,
    /// Why arming failed, or "armed" ("-" before).
    pub why: Cell<CText>,
    /// Why the tick check failed ("-" while it did not).
    pub check_why: Cell<CText>,
    /// The near page with the three trampolines (kept C allocates it once and keeps it).
    pub page: Cell<Address>,
    /// Each site's call of our trampoline (kept C's install writes them).
    pub patched: Cell<[[u8; 5]; SITES]>,
    /// X4's two tests and its refill (the pins fill them), or a test's.
    pub functions: Cell<Functions>,
    /// Tests: the occupied ship in place of the universe's player and its walk.
    pub ship_test: Cell<Option<ShipTest>>,
    /// Tests: any thread asks.
    pub thread_any: Cell<c_int>,
    /// Calls of the two tests.
    pub asks: AtomicI64,
    /// X4 answered yes.
    pub yes: AtomicI64,
    /// The weapon carries X4's player controller: X4's own answer stands.
    pub own: AtomicI64,
    /// Answered yes by the group rule, primary and secondary.
    pub answered: [AtomicI64; TESTS],
    /// The weapon is not in the ship's active group (or its ID is unreadable).
    pub unlisted: AtomicI64,
    /// No occupied ship found.
    pub no_ship: AtomicI64,
    /// Asked on another thread than the UI's.
    pub elsewhere: AtomicI64,
    /// Answered yes per capturing slot (0: out of range).
    pub slots: [AtomicI64; SLOT_COUNTERS],
    /// The panel's questions about the reload: none of them filled a clip.
    pub refills: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    armed: Cell::new(0),
    installed: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
    check_why: Cell::new(CText::of(c"-")),
    page: Cell::new(Address::new(0)),
    patched: Cell::new([[0; 5]; SITES]),
    functions: Cell::new(Functions::NONE),
    ship_test: Cell::new(None),
    thread_any: Cell::new(0),
    asks: AtomicI64::new(0),
    yes: AtomicI64::new(0),
    own: AtomicI64::new(0),
    answered: [const { AtomicI64::new(0) }; TESTS],
    unlisted: AtomicI64::new(0),
    no_ship: AtomicI64::new(0),
    elsewhere: AtomicI64::new(0),
    slots: [const { AtomicI64::new(0) }; SLOT_COUNTERS],
    refills: AtomicI64::new(0),
};
