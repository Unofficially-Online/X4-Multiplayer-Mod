//! What pilot helm keeps. Armed on the UI thread before the first tick; seats, sit-downs, stand-ups and flushes on
//! the frame thread in or after slot scopes; the status row from any thread.
use x4::{AtomicI64, CText, Cell, Flag};

use super::c_api::Functions;
use super::c_api::PLAYER_SLOTS;
use super::types::{DIGEST_DOMAIN, HelmSlot};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions the module calls (set at arming from the image; C tests set fakes).
    pub functions: Cell<Functions>,
    /// Per slot (index = slot number, 0 unused, 1 only its `first`): counters and the signals due at the flush.
    pub slots: [HelmSlot; PLAYER_SLOTS + 1],
    /// Pins checked: 0 not yet, 1 matched, -1 failed (set by the arming; C tests reset it).
    pub pins_checked: Cell<i32>,
    /// A joiner's rebuilt seat: set by pilot_join around it (no chair post, no signal).
    pub hold: Flag,
    /// FNV-1a over every signal posted (tick, slot, NPC id, kind); reset at arming.
    pub digest: Cell<u64>,
    /// Sector loading on: clicks carried out as the clicking player's PC told them.
    pub told: AtomicI64,
    /// Of these, the ones where this PC's own world had the seat otherwise.
    pub apart: AtomicI64,
    /// "off", "live" or "failed" (the status row; C tests set NULL).
    pub stage: Cell<CText>,
    /// The first failure's reason, "-" none (the status row; C tests set NULL).
    pub why: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    functions: Cell::new(Functions::NONE),
    slots: [const { HelmSlot::new() }; PLAYER_SLOTS + 1],
    pins_checked: Cell::new(0),
    hold: Flag::new(false),
    digest: Cell::new(DIGEST_DOMAIN),
    told: AtomicI64::new(0),
    apart: AtomicI64::new(0),
    stage: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
};
