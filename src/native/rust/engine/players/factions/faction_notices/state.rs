//! What faction notices keeps: install state (frame thread, at arming and the stop), the status counters (any
//! thread, interlocked) and the C tests' stand-ins. The per-thread records of the questions and the sites' tables
//! stay C data (c_shared.h): a thread-local array, tables the tests read.
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::c_api::{OwnerTestFn, PostTestFn, ToldTestFn};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Every site is ours (frame thread).
    pub installed: Flag,
    /// An own company's attacked objects are its player's notices (native_gate_company_attacked; at arming).
    pub attacked_on: Flag,
    /// The posts' pins: 0 not checked, 1 hold, -1 one does not (checked once).
    pub pins_checked: Cell<i32>,
    /// Our page with one stub per site, null before the first arming (kept at the stop).
    pub page: Cell<Address>,
    /// The last step of arming or why it failed ("off", "armed", "restored", ...).
    pub stage: Cell<CText>,
    /// Questions recorded (interlocked).
    pub asked: AtomicI64,
    /// Posts reached (interlocked).
    pub posted: AtomicI64,
    /// Posts moved to another player (interlocked).
    pub moved: AtomicI64,
    /// Immediate posts forwarded to the scripts nobody owns first (interlocked).
    pub forwarded: AtomicI64,
    /// Immediate posts on a slot's player without its scope (interlocked).
    pub unscoped: AtomicI64,
    /// Questions answered yes for a slot's own company (interlocked).
    pub company_answers: AtomicI64,
    /// Posts about player 1's ship inside another slot's scope, left as X4's (interlocked).
    pub crossed: AtomicI64,
    /// Posts off the frame thread that a question had claimed (interlocked).
    pub away: AtomicI64,
    /// Notices of an attacked object moved to its own company's player (interlocked).
    pub attacked: AtomicI64,
    /// Questions about an attacked object of a slot's company off the frame thread, left as X4's (interlocked; goal 0).
    pub aside: AtomicI64,
    /// A C test's owner of an object, None: ui_trade's.
    pub owner_test: Cell<Option<OwnerTestFn>>,
    /// A C test's PostEvent, None: X4's.
    pub post_test: Cell<Option<PostTestFn>>,
    /// A C test's scope-and-forward step, None: pilot_slots' scope and the shared listeners' forward.
    pub told_test: Cell<Option<ToldTestFn>>,
}

/// The one state.
pub static STATE: State = State {
    installed: Flag::new(false),
    attacked_on: Flag::new(false),
    pins_checked: Cell::new(0),
    page: Cell::new(Address::NULL),
    stage: Cell::new(CText::of(c"off")),
    asked: AtomicI64::new(0),
    posted: AtomicI64::new(0),
    moved: AtomicI64::new(0),
    forwarded: AtomicI64::new(0),
    unscoped: AtomicI64::new(0),
    company_answers: AtomicI64::new(0),
    crossed: AtomicI64::new(0),
    away: AtomicI64::new(0),
    attacked: AtomicI64::new(0),
    aside: AtomicI64::new(0),
    owner_test: Cell::new(None),
    post_test: Cell::new(None),
    told_test: Cell::new(None),
};
