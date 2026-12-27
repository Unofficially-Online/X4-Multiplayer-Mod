//! What head own keeps. Arming, restore, the sweep and the status on the frame thread; the two hooks run on any
//! thread X4 makes or drops a head on; counters interlocked.
use x4::patch::CodePage;
use x4::{AtomicI64, CText, Cell, Flag};

use super::c_api::{MakeHead, Unlink, WordTest};
use super::teleport_view::SITES;
use super::types::{MODE_OFF, PAGE_BYTES, PATCH_BYTES};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The head maker's entry jump as written (frame thread at arming; the per-tick check compares it).
    pub make_patched: Cell<[u8; PATCH_BYTES]>,
    /// The head drop's entry jump as written (frame thread at arming).
    pub drop_patched: Cell<[u8; PATCH_BYTES]>,
    /// Our near page with the two stubs and the trampoline, None before the first arming (frame thread).
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// The camera reset call as installed, for verification and restoration.
    pub judge_patched: Cell<[u8; 7]>,
    /// The camera reset site belongs to this module.
    pub judge_installed: Flag,
    /// The camera reset site's last refusal, or "-" for none.
    pub judge_why: Cell<CText>,
    /// The teleport's sites as installed (the handler's and the stand-up's resets, slot 114's two camera
    /// loads), to verify and restore.
    pub tele_patched: Cell<[[u8; 7]; SITES]>,
    /// X4's seven bytes at every site before the patch.
    pub tele_saved: Cell<[[u8; 7]; SITES]>,
    /// Every teleport site belongs to this module.
    pub tele_installed: Flag,
    /// The teleport sites were tried since the arming (at the first tick).
    pub tele_tried: Flag,
    /// The setting keeps X4's teleport resets (gate.head_own's mode + TELE_OFF).
    pub tele_off: Flag,
    /// The teleport handler's site's last refusal, or "-" for none.
    pub tele_why: Cell<CText>,
    /// The speed blur call as installed, for verification and restoration.
    pub blur_patched: Cell<[u8; 5]>,
    /// The speed blur site belongs to this module.
    pub blur_installed: Flag,
    /// The speed blur site's last refusal, or "-" for none.
    pub blur_why: Cell<CText>,
    /// Both entry jumps are ours (frame thread).
    pub installed: Flag,
    /// MODE_OFF, MODE_ON or MODE_OBSERVE (frame thread; the hooks read it).
    pub mode: Cell<i32>,
    /// The last refusal at arming, "-" none (frame thread; the status row).
    pub why: Cell<CText>,
    /// Heads X4 asked to make (interlocked).
    pub asked: AtomicI64,
    /// Heads let through to X4's maker (interlocked).
    pub made: AtomicI64,
    /// Heads for another client's player not made (observe: would not be) (interlocked).
    pub skipped: AtomicI64,
    /// At a controller's end, its own head dropped (interlocked).
    pub dropped: AtomicI64,
    /// At a controller's end, another player's head kept (observe: would be) (interlocked).
    pub kept: AtomicI64,
    /// Drops by X4's own rule, the first head off (interlocked).
    pub plain: AtomicI64,
    /// Status reads that found another slot's head on the camera (interlocked).
    pub foreign: AtomicI64,
    /// Heads of other slots swept off by the sweep of every frame (interlocked).
    pub swept: AtomicI64,
    /// Sweeps that looked at the camera: 0 in a game is a sweep that does not run (interlocked).
    pub sweeps: AtomicI64,
    /// The longest chain looked at: by a sweep, at a head's drop or for the status row (interlocked).
    pub links: AtomicI64,
    /// Walks that ended before the chain did: 0, or a head may have stayed unseen (interlocked).
    pub cut: AtomicI64,
    /// Heads without a living controller taken off or, behind the walk camera, parted from it (interlocked).
    pub dead: AtomicI64,
    /// Poses X4 asked of a head (interlocked).
    pub posed: AtomicI64,
    /// Of them, heads whose controller was gone: X4 would have read through it (interlocked).
    pub gone: AtomicI64,
    /// Heads whose draws were taken back from the thread's word (interlocked).
    pub dice: AtomicI64,
    /// X4's head maker: the trampoline, set at arming (tests: theirs).
    pub make_original: Cell<Option<MakeHead>>,
    /// Tests' word in place of the thread's.
    pub word_test: Cell<Option<WordTest>>,
    /// X4's camera unlink, set at arming (tests: theirs).
    pub unlink: Cell<Option<Unlink>>,
    /// The cockpit head class's vtable address, 0 before arming (tests: theirs).
    pub head_vtable: Cell<usize>,
    /// The PlayerController class's vtable address, 0 before arming: not compared then (tests: theirs).
    pub controller_vtable: Cell<usize>,
    /// A C test's own slot for this client, 0: the capture slot's (tests).
    pub own_test: Cell<u32>,
    /// The teleport's kept resets up to the last frame (teleport_view::own_view's mark).
    pub tele_seen: Cell<i64>,
    /// Slots 2..N: the cockpit-view presses queued after this client's own player's kept reset (interlocked).
    pub own_views: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    make_patched: Cell::new([0; PATCH_BYTES]),
    drop_patched: Cell::new([0; PATCH_BYTES]),
    page: Cell::new(None),
    judge_patched: Cell::new([0; 7]),
    judge_installed: Flag::new(false),
    judge_why: Cell::new(CText::of(c"-")),
    tele_patched: Cell::new([[0; 7]; SITES]),
    tele_saved: Cell::new([[0; 7]; SITES]),
    tele_installed: Flag::new(false),
    tele_tried: Flag::new(false),
    tele_off: Flag::new(false),
    tele_why: Cell::new(CText::of(c"-")),
    blur_patched: Cell::new([0; 5]),
    blur_installed: Flag::new(false),
    blur_why: Cell::new(CText::of(c"-")),
    installed: Flag::new(false),
    mode: Cell::new(MODE_OFF),
    why: Cell::new(CText::of(c"-")),
    asked: AtomicI64::new(0),
    made: AtomicI64::new(0),
    skipped: AtomicI64::new(0),
    dropped: AtomicI64::new(0),
    kept: AtomicI64::new(0),
    plain: AtomicI64::new(0),
    foreign: AtomicI64::new(0),
    swept: AtomicI64::new(0),
    sweeps: AtomicI64::new(0),
    links: AtomicI64::new(0),
    cut: AtomicI64::new(0),
    dead: AtomicI64::new(0),
    posed: AtomicI64::new(0),
    gone: AtomicI64::new(0),
    dice: AtomicI64::new(0),
    make_original: Cell::new(None),
    word_test: Cell::new(None),
    unlink: Cell::new(None),
    head_vtable: Cell::new(0),
    controller_vtable: Cell::new(0),
    own_test: Cell::new(0),
    tele_seen: Cell::new(0),
    own_views: AtomicI64::new(0),
};
