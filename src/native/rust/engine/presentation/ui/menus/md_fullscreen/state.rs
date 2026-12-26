//! What MD full screen keeps: X4's functions and the image (arming), the scene table and the action's mark (the
//! frame thread), what is installed (kept C writes it), the RNG word held across the presentation's end, and the
//! status row's counters (atomic, as C's Interlocked).
use core::ffi::c_int;
use core::sync::atomic::AtomicI64;

use x4::{Address, CText, Cell};

use super::c_api::Functions;
use super::types::{KEY_ID, SCENES, Scene};

/// The action's mark: the cutscenes listed before X4's action ran (pointer and ID). The frame thread.
#[repr(C)]
pub struct Mark {
    /// The listed cutscenes.
    pub cutscene: Cell<[Address; SCENES]>,
    /// Their IDs.
    pub id: Cell<[i32; SCENES]>,
    /// How many are noted.
    pub count: Cell<u32>,
    /// 1 inside an action (a nested action takes no mark).
    pub depth: Cell<u32>,
    /// The list was read whole.
    pub valid: Cell<u32>,
}

impl Mark {
    /// No mark.
    pub const fn new() -> Self {
        Self {
            cutscene: Cell::new([Address::NULL; SCENES]),
            id: Cell::new([0; SCENES]),
            count: Cell::new(0),
            depth: Cell::new(0),
            valid: Cell::new(0),
        }
    }

    /// Every field back to zero (C's memset of mfs_mark).
    pub fn clear(&self) {
        self.cutscene.set([Address::NULL; SCENES]);
        self.id.set([0; SCENES]);
        self.count.set(0);
        self.depth.set(0);
        self.valid.set(0);
    }
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions this module calls: set at arming on the frame thread; tests set their own.
    pub functions: Cell<Functions>,
    /// The image the manager and the vtables are read in: set at arming; tests set their own.
    pub base: Cell<Address>,
    /// The scenes, one entry per full-screen cutscene with its owner.
    pub scenes: [Scene; SCENES],
    /// The action's mark.
    pub mark: Mark,
    /// Armed for this session.
    pub armed: Cell<c_int>,
    /// The pins: 0 not checked yet, 1 held, -1 failed.
    pub pins_checked: Cell<c_int>,
    /// The install ran once (kept C).
    pub install_tried: Cell<c_int>,
    /// The presentation's call jumps to our stub (kept C).
    pub enter_installed: Cell<c_int>,
    /// The end's first instruction jumps to our stub (kept C).
    pub leave_installed: Cell<c_int>,
    /// The end's last instruction jumps to our stub (kept C).
    pub done_installed: Cell<c_int>,
    /// The listener's camera call goes to our stub (kept C).
    pub listener_installed: Cell<c_int>,
    /// deactivate_cinematic_camera's raise goes to our stub (kept C).
    pub raise_installed: Cell<c_int>,
    /// The presentation call site's patched bytes (kept C).
    pub enter_patched: Cell<[u8; 5]>,
    /// The end's first site's patched bytes (kept C).
    pub leave_patched: Cell<[u8; 5]>,
    /// The end's last site's patched bytes (kept C).
    pub done_patched: Cell<[u8; 7]>,
    /// The listener site's patched bytes (kept C).
    pub listener_patched: Cell<[u8; 5]>,
    /// The raise site's patched bytes (kept C).
    pub raise_patched: Cell<[u8; 5]>,
    /// Why arming or the install failed ("-" when it did not).
    pub why: Cell<CText>,
    /// The key object every hide entry names: its +8 the ID the activity tree orders by.
    pub key: Cell<[u64; 2]>,
    /// The RNG word is held between the end's two stubs (the frame thread).
    pub end_held: Cell<c_int>,
    /// The held RNG word.
    pub end_word: Cell<u64>,
    /// Where the RNG word lives (pilot_present's answer), NULL none.
    pub end_rng: Cell<Address>,
    /// Inside the apply of another slot's key: its UI event is not this client's (the frame thread).
    pub key_foreign_now: Cell<c_int>,
    /// Tests: the pin check arming uses (None: the module's own, C's initial mfs_pins).
    pub pin: Cell<Option<extern "C" fn() -> c_int>>,
    /// Full-screen cutscenes an action added.
    pub seen: AtomicI64,
    /// Of those, with an owner.
    pub owned: AtomicI64,
    /// Another slot's scenes hidden here.
    pub hidden: AtomicI64,
    /// The owner's scenes shown here.
    pub shown: AtomicI64,
    /// Cameras hidden.
    pub cameras: AtomicI64,
    /// The presentation's calls for another slot's scene.
    pub passes: AtomicI64,
    /// Ends jumped over.
    pub skipped: AtomicI64,
    /// Ends run with the RNG word held.
    pub held: AtomicI64,
    /// Listener calls that kept this client's camera.
    pub listener_local: AtomicI64,
    /// The RNG word moved inside X4's code and was put back.
    pub rng_moved: AtomicI64,
    /// Entries whose cutscene the manager dropped without its end.
    pub gone: AtomicI64,
    /// Scenes everybody's because the table was full.
    pub full: AtomicI64,
    /// Cameras hidden without a place in their entry, which was full.
    pub camera_full: AtomicI64,
    /// Cameras hidden at an address hidden before: a later shot's.
    pub camera_again: AtomicI64,
    /// Scene keys recorded in the stock record.
    pub key_recorded: AtomicI64,
    /// Scene keys applied.
    pub key_applied: AtomicI64,
    /// Of those, another slot's.
    pub key_foreign: AtomicI64,
    /// Keys no scene of this client took.
    pub key_unpresented: AtomicI64,
    /// Keys with the window unfocused.
    pub key_unfocused: AtomicI64,
    /// Keys dropped (a dead slot without a seat, or not capturing).
    pub key_dropped: AtomicI64,
    /// Other slots' scenes masked from a stop.
    pub key_masked: AtomicI64,
    /// UI events not raised for another slot's key.
    pub key_raises: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    functions: Cell::new(Functions::NONE),
    base: Cell::new(Address::NULL),
    scenes: [const { Scene::new() }; SCENES],
    mark: Mark::new(),
    armed: Cell::new(0),
    pins_checked: Cell::new(0),
    install_tried: Cell::new(0),
    enter_installed: Cell::new(0),
    leave_installed: Cell::new(0),
    done_installed: Cell::new(0),
    listener_installed: Cell::new(0),
    raise_installed: Cell::new(0),
    enter_patched: Cell::new([0; 5]),
    leave_patched: Cell::new([0; 5]),
    done_patched: Cell::new([0; 7]),
    listener_patched: Cell::new([0; 5]),
    raise_patched: Cell::new([0; 5]),
    why: Cell::new(CText::of(c"-")),
    key: Cell::new([0, KEY_ID as u64]),
    end_held: Cell::new(0),
    end_word: Cell::new(0),
    end_rng: Cell::new(Address::NULL),
    key_foreign_now: Cell::new(0),
    pin: Cell::new(None),
    seen: AtomicI64::new(0),
    owned: AtomicI64::new(0),
    hidden: AtomicI64::new(0),
    shown: AtomicI64::new(0),
    cameras: AtomicI64::new(0),
    passes: AtomicI64::new(0),
    skipped: AtomicI64::new(0),
    held: AtomicI64::new(0),
    listener_local: AtomicI64::new(0),
    rng_moved: AtomicI64::new(0),
    gone: AtomicI64::new(0),
    full: AtomicI64::new(0),
    camera_full: AtomicI64::new(0),
    camera_again: AtomicI64::new(0),
    key_recorded: AtomicI64::new(0),
    key_applied: AtomicI64::new(0),
    key_foreign: AtomicI64::new(0),
    key_unpresented: AtomicI64::new(0),
    key_unfocused: AtomicI64::new(0),
    key_dropped: AtomicI64::new(0),
    key_masked: AtomicI64::new(0),
    key_raises: AtomicI64::new(0),
};
