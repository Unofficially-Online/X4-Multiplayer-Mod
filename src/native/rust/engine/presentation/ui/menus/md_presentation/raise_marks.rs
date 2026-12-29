//! A script's Lua event reaches the Lua of every PC, and the Lua of every PC answers. So that one of them can: two
//! events of ours stand around it in X4's own queue, "X4LAN.For<slot><slot>" before and "X4LAN.Done" behind it. The
//! Lua side (tools/dev/native_gate_mod_answers_core.lua) reads them where the queue is handed out. The first slot is
//! the player whose cue or whose event the script runs in, 0 when it is nobody's; the second the player whose notebook
//! the script writes to. The event itself runs as it is.
use core::ffi::CStr;
use core::sync::atomic::Ordering;

use x4::guard::{self, Filter};
use x4::{CText, gate};

use super::c_api;
use super::state::STATE;
use super::types::PLAYER_SLOTS;

/// The slots and nobody.
const SLOTS: usize = PLAYER_SLOTS as usize + 1;
/// A mark's length with its end.
const LENGTH: usize = 12;
/// The marks before the event, by the asked player's slot and by the slot the script writes to.
static FOR: [[[u8; LENGTH]; SLOTS]; SLOTS] = names();

/// `X4LAN.For` and two digits.
const fn names() -> [[[u8; LENGTH]; SLOTS]; SLOTS] {
    let mut all = [[*b"X4LAN.For00\0"; SLOTS]; SLOTS];
    let mut i = 0;
    while i < SLOTS * SLOTS {
        let (asked, writes) = (i / SLOTS, i % SLOTS);
        all[asked][writes][9] = b'0' + asked as u8;
        all[asked][writes][10] = b'0' + writes as u8;
        i += 1;
    }
    all
}

/// The mark behind it.
const DONE: &CStr = c"X4LAN.Done";

/// gate.md_raise_marks(on): only while the module is armed; whether the marks are on now.
pub fn set(on: bool) -> bool {
    STATE.marks_on.set(on && STATE.armed.get() != 0);
    STATE.marks_on.get()
}

/// The player this frame's event is for: the cue's owner, else the open scope's slot, else 0. And whose
/// `player.entity` its script writes to: a frame may be shown for a player while no scope is open, then player 1's.
fn asked() -> (usize, usize) {
    let known = |slot: u32| if slot <= PLAYER_SLOTS { slot as usize } else { 0 };
    let (owner, scope) = (known(c_api::show_slot()), known(c_api::scope_slot()));
    (if owner != 0 { owner } else { scope }, scope.max(1))
}

/// One mark into the queue; a fault ends the marks (the events go on as X4 makes them).
fn mark(name: &'static CStr) {
    if let Some(test) = STATE.mark_test.get() {
        test(CText::of(name));
        return;
    }
    if guard::catch(Filter::AccessViolation, || c_api::raise(name)).is_err() {
        STATE.marks_on.set(false);
        STATE.why.set(CText::of(c"marks_fault"));
    }
}

/// X4's own action between the marks.
pub fn around(action: impl FnOnce()) {
    if !(STATE.marks_on.get() && STATE.armed.get() != 0 && gate::active() && gate::on_frame_thread()) {
        action();
        return;
    }
    let (slot, writes) = asked();
    if let Ok(name) = CStr::from_bytes_with_nul(&FOR[slot][writes]) {
        mark(name);
    }
    action();
    mark(DONE);
    STATE.marked.fetch_add(1, Ordering::SeqCst);
}
