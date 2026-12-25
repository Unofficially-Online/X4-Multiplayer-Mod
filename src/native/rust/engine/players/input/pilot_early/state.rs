//! What pilot early keeps (C's pearly_* statics under their C names in c_api.rs: the tests read and set
//! them). Owner: the pilot pass on the frame thread; gate.pilot_early before the start.
use x4::{CText, Cell};

use super::types::{LedgerRow, ROWS};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Each tick's ledger, by tick % ROWS (pearly_rows).
    pub rows: Cell<[LedgerRow; ROWS]>,
    /// The ledger's running FNV-1a 64 (pearly_state).
    pub state: Cell<u64>,
    /// Stock sections staged (pearly_staged).
    pub staged: Cell<u64>,
    /// UI sections staged (pearly_ui).
    pub ui: Cell<u64>,
    /// Records whose ledger matched ours (pearly_checked).
    pub checked: Cell<u64>,
    /// Records without a ledger to check (pearly_unchecked).
    pub unchecked: Cell<u64>,
    /// Sections applied in the step they arrived in (pearly_same_step).
    pub same_step: Cell<u64>,
    /// Steps held for want of the proposal's tick (pearly_helds).
    pub helds: Cell<u64>,
    /// ABORT records taken at a step's start (pearly_gones).
    pub gones: Cell<u64>,
    /// The last refusal's name ("-" none; pearly_why).
    pub why: Cell<CText>,
}

/// The one instance.
pub static STATE: State = State {
    rows: Cell::new([LedgerRow::ZERO; ROWS]),
    state: Cell::new(0),
    staged: Cell::new(0),
    ui: Cell::new(0),
    checked: Cell::new(0),
    unchecked: Cell::new(0),
    same_step: Cell::new(0),
    helds: Cell::new(0),
    gones: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
};
