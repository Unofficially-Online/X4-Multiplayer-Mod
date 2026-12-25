//! What MD media keeps: X4's functions and the image (arming), the picture table and the start count (the frame
//! thread), what is installed (kept C writes it), and the status row's counters (atomic, as C's Interlocked).
use core::ffi::c_int;
use core::sync::atomic::AtomicI64;

use x4::{Address, CText, Cell};

use super::c_api::Functions;
use super::types::{PICTURES, Picture, UI_ENTRIES};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions this module calls: set at arming; tests set their own.
    pub functions: Cell<Functions>,
    /// The image the managers are read in, or a test region.
    pub base: Cell<Address>,
    /// The picture table, one entry per started notification.
    pub pictures: [Picture; PICTURES],
    /// Started notifications, in the simulation's order: the same on every client.
    pub seq: Cell<u32>,
    /// The notification the action that runs now has made.
    pub made: Cell<Address>,
    /// Armed for this session.
    pub armed: Cell<c_int>,
    /// The action's vtable slot holds our hook (kept C).
    pub slot_installed: Cell<c_int>,
    /// The constructor's call goes to our stub (kept C).
    pub site_installed: Cell<c_int>,
    /// The install ran once (kept C).
    pub install_tried: Cell<c_int>,
    /// The pins: 0 not checked yet, 1 held, -1 failed.
    pub pins_checked: Cell<c_int>,
    /// Each UI entry jumps to our hook (kept C).
    pub ui_installed: Cell<[c_int; UI_ENTRIES]>,
    /// Each UI entry's patched bytes (kept C).
    pub ui_patched: Cell<[[u8; 6]; UI_ENTRIES]>,
    /// The constructor call site's patched bytes (kept C).
    pub site_patched: Cell<[u8; 5]>,
    /// The conversation's add site's patched bytes (kept C).
    pub conv_patched: Cell<[u8; 5]>,
    /// The conversation's Move is the pinned one.
    pub conv_pinned: Cell<c_int>,
    /// The conversation's add goes to our stub (kept C).
    pub conv_installed: Cell<c_int>,
    /// Why arming or the install failed ("-" when it did not).
    pub why: Cell<CText>,
    /// Tests: the pin check arming uses (None: the module's own, C's initial mdv_pins).
    pub pin: Cell<Option<extern "C" fn() -> c_int>>,
    /// PlayCutsceneAction executes seen.
    pub actions: AtomicI64,
    /// Pictures started.
    pub started: AtomicI64,
    /// Pictures ended by a newer one.
    pub replaced: AtomicI64,
    /// Pictures started beside a running one of ours with the same key.
    pub same_key: AtomicI64,
    /// The same beside one that is not ours: this client's own menu's, or a full-screen one.
    pub same_key_menu: AtomicI64,
    /// Starts that failed.
    pub failed: AtomicI64,
    /// Notifications with a question.
    pub interactive: AtomicI64,
    /// Starts refused: the table was full.
    pub full: AtomicI64,
    /// Notifications removed at their timeout.
    pub timeouts: AtomicI64,
    /// Entries whose notification was gone.
    pub gone: AtomicI64,
    /// The UI's StartCutscene answered with ours.
    pub ui_starts: AtomicI64,
    /// The UI's StartCutscene answered nothing (ours ran out).
    pub ui_none: AtomicI64,
    /// The UI's StopCutscene kept ours.
    pub ui_stops: AtomicI64,
    /// The UI's ReleaseNotification kept ours.
    pub ui_releases: AtomicI64,
    /// The UI's priority hid another player's.
    pub ui_hidden: AtomicI64,
    /// The UI's displayed ID cleared.
    pub ui_shown: AtomicI64,
    /// Starts to the hidden render target.
    pub hidden_starts: AtomicI64,
    /// The manager's current notification cutscene refilled.
    pub refills: AtomicI64,
    /// Temporarily select the caller's own notification when requesting speech.
    pub line_on: Cell<c_int>,
    /// Speech requests that borrowed a different picture.
    pub line_swaps: AtomicI64,
    /// Speech requests that already had the right picture.
    pub line_kept: AtomicI64,
    /// Unowned pictures directed to the current player scope.
    pub present_scope: AtomicI64,
    /// World story pictures directed to player one.
    pub present_world: AtomicI64,
    /// Fleet calls directed to the last ordering slot.
    pub present_cmd: AtomicI64,
    /// Unscoped hails from pilots with no ordering player.
    pub present_ai: AtomicI64,
    /// Answers applied.
    pub answers: AtomicI64,
    /// Answers whose notification or question was gone.
    pub answers_gone: AtomicI64,
    /// Answers posted while a secondary player's scope was open.
    pub answers_scoped: AtomicI64,
    /// Calls refused before posting, leaving the question available.
    pub answers_refused: AtomicI64,
    /// A different player submitted an answer to a scoped question.
    pub answers_foreign: AtomicI64,
    /// Conversation adds seen.
    pub conv_adds: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    functions: Cell::new(Functions::NONE),
    base: Cell::new(Address::NULL),
    pictures: [const { Picture::new() }; PICTURES],
    seq: Cell::new(0),
    made: Cell::new(Address::NULL),
    armed: Cell::new(0),
    slot_installed: Cell::new(0),
    site_installed: Cell::new(0),
    install_tried: Cell::new(0),
    pins_checked: Cell::new(0),
    ui_installed: Cell::new([0; UI_ENTRIES]),
    ui_patched: Cell::new([[0; 6]; UI_ENTRIES]),
    site_patched: Cell::new([0; 5]),
    conv_patched: Cell::new([0; 5]),
    conv_pinned: Cell::new(0),
    conv_installed: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
    pin: Cell::new(None),
    actions: AtomicI64::new(0),
    started: AtomicI64::new(0),
    replaced: AtomicI64::new(0),
    same_key: AtomicI64::new(0),
    same_key_menu: AtomicI64::new(0),
    failed: AtomicI64::new(0),
    interactive: AtomicI64::new(0),
    full: AtomicI64::new(0),
    timeouts: AtomicI64::new(0),
    gone: AtomicI64::new(0),
    ui_starts: AtomicI64::new(0),
    ui_none: AtomicI64::new(0),
    ui_stops: AtomicI64::new(0),
    ui_releases: AtomicI64::new(0),
    ui_hidden: AtomicI64::new(0),
    ui_shown: AtomicI64::new(0),
    hidden_starts: AtomicI64::new(0),
    refills: AtomicI64::new(0),
    line_on: Cell::new(0),
    line_swaps: AtomicI64::new(0),
    line_kept: AtomicI64::new(0),
    present_scope: AtomicI64::new(0),
    present_world: AtomicI64::new(0),
    present_cmd: AtomicI64::new(0),
    present_ai: AtomicI64::new(0),
    answers: AtomicI64::new(0),
    answers_gone: AtomicI64::new(0),
    answers_scoped: AtomicI64::new(0),
    answers_refused: AtomicI64::new(0),
    answers_foreign: AtomicI64::new(0),
    conv_adds: AtomicI64::new(0),
};
