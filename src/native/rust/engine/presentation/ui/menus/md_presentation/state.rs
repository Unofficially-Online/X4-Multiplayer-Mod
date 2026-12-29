//! What MD presentation keeps: X4's replaced functions, the slots installed, the rules' switches (frame thread, at
//! arming and the stop), the counters (frame thread, atomic as C's Interlocked), the menu state's arming.
use core::ffi::c_int;
use core::sync::atomic::AtomicI64;

use x4::{CText, Cell};

use super::c_api::ActionFn;
use super::signals::Pending;
use super::types::ACTIONS;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's stock execute of each action (filled at arming).
    pub original: Cell<[Option<ActionFn>; ACTIONS]>,
    /// Each action's slot holds our wrapper.
    pub installed: Cell<[c_int; ACTIONS]>,
    /// The owner rule is armed.
    pub armed: Cell<c_int>,
    /// Why arming or the restore failed ("-" when it did not).
    pub why: Cell<CText>,
    /// open_menu's conversation rule is on (its pins held).
    pub menu_on: Cell<c_int>,
    /// The help rule is on.
    pub help_on: Cell<c_int>,
    /// Actions run.
    pub runs: AtomicI64,
    /// Actions skipped, per row.
    pub skips: [AtomicI64; ACTIONS],
    /// open_menu skipped: another slot's conversation kept.
    pub menu_kept: AtomicI64,
    /// open_menu's conversation cancelled here, the menu shown on its owner's client.
    pub menu_cancelled: AtomicI64,
    /// Menus held back outside the conversation owner's client.
    pub menu_talk_held: AtomicI64,
    /// Help of a frame nobody owns held on this client.
    pub help_held: AtomicI64,
    /// Lower-left notifications held on this client by the unowned notification filter.
    pub notify_held: AtomicI64,
    /// Short-lived presentation targets for delayed script signals.
    pub signals: Pending,
    /// Our marks stand around a script's Lua event.
    pub marks_on: Cell<bool>,
    /// Events marked.
    pub marked: AtomicI64,
    /// The test's stand-in for X4's raise of a mark.
    pub mark_test: Cell<Option<extern "C" fn(CText)>>,
    /// The menu state's site answers "no full-screen menu".
    pub menu_state_armed: Cell<c_int>,
    /// Why arming the menu state or its restore failed ("-" when it did not).
    pub menu_state_why: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    original: Cell::new([None; ACTIONS]),
    installed: Cell::new([0; ACTIONS]),
    armed: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
    menu_on: Cell::new(0),
    help_on: Cell::new(0),
    runs: AtomicI64::new(0),
    skips: [const { AtomicI64::new(0) }; ACTIONS],
    menu_kept: AtomicI64::new(0),
    menu_cancelled: AtomicI64::new(0),
    menu_talk_held: AtomicI64::new(0),
    help_held: AtomicI64::new(0),
    notify_held: AtomicI64::new(0),
    signals: Pending::new(),
    marks_on: Cell::new(false),
    marked: AtomicI64::new(0),
    mark_test: Cell::new(None),
    menu_state_armed: Cell::new(0),
    menu_state_why: Cell::new(CText::of(c"-")),
};
