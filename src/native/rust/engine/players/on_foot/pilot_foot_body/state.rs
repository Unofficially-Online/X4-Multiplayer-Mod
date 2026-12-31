//! What the foot bodies keep. Armed on the UI thread before the first tick; passes, parks and connects on the
//! frame thread; the kill query on any thread X4 kills on (counters interlocked); the status row from any thread.
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::types::{
    AttentionFn, CAMERA_BYTES, ConnectFn, LAST_SLOT, MarkFn, ParentChangeFn, RebaseFn, SetCameraFn,
};
use x4::data::component;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The stand-in camera a body holds during X4's connect: zero, owned by nobody (16-aligned as in C).
    pub no_camera: Cell<[u8; CAMERA_BYTES]>,
    /// X4 calls made with a body held and its stand-in camera.
    pub held: AtomicI64,
    /// X4's connect by filter (set at arming; C tests set a fake).
    pub connect: Cell<Option<ConnectFn>>,
    /// The player slot's connection filter object (set at arming; C tests set their own).
    pub filter: Cell<Address>,
    /// Armed (UI thread at arming; neighbours read it).
    pub armed: Flag,
    /// Failed: stop reason 185 (any pass; pilot_join and tests read it).
    pub failed: Flag,
    /// Pins: 0 not checked, 1 matched, -1 failed.
    pub pins_checked: Cell<i32>,
    /// Bit k-1: P_k is a child of its seat's room now (frame thread; pilot_join writes it at a resume).
    pub mask: Cell<u32>,
    /// "off", "armed", "connected", "live", "parked", "released", "failed", ...
    pub stage: Cell<CText>,
    /// The first failure's reason, "-" none.
    pub why: Cell<CText>,
    /// Connects into a seat's room.
    pub connects: AtomicI64,
    /// Disconnects from a seat's room.
    pub disconnects: AtomicI64,
    /// Live passes checked.
    pub checks: AtomicI64,
    /// Parks begun.
    pub parks: AtomicI64,
    /// Parks ended.
    pub unparks: AtomicI64,
    /// Every body off the tree while anyone is off its seat (pilot_join writes it).
    pub parked: Flag,
    /// The tick since when everyone sits, while parked (pilot_join writes it).
    pub seated_since: Cell<u64>,
    /// Per slot: since when its seat is a body seat again without its body, a respawn (pilot_join clears it).
    pub back: Cell<[u64; LAST_SLOT as usize + 1]>,
    /// Bodies back after a respawn.
    pub returns: AtomicI64,
    /// Seats without a cockpit room at the take.
    pub roomless: AtomicI64,
    /// X4's kill took a body off its room.
    pub kill_off: AtomicI64,
    /// X4's kill spared a slot's player.
    pub kill_spared: AtomicI64,
    /// A body taken off before its seat ended (the kill guard could not).
    pub kill_late: AtomicI64,
    /// X4's bytes at the kill site: the call of spare_on_kill, then test al,al (kill_install, kill_verify).
    pub kill_bytes: Cell<[u8; 8]>,
    /// Our bytes at the kill site: a call to the stub (kill_install writes it).
    pub kill_patched: Cell<[u8; 5]>,
    /// The kill site holds our call (kill_install / kill_restore).
    pub kill_installed: Flag,
    /// X4's `Player::ChangeParent` (`0x702f40`, or a test's fake).
    pub parent_native: Cell<Option<ParentChangeFn>>,
    /// X4's `SetActiveCamera` (`0x97df60`, or a test's fake).
    pub set_camera: Cell<Option<SetCameraFn>>,
    /// `U::Player` vtable `+0x1380` holds `pfbody_parent_change`.
    pub parent_installed: Flag,
    /// `Player::ChangeParent` calls on `P_2..P_N` guarded with `pfbody_no_camera`.
    pub camera_guarded: AtomicI64,
    /// Fallback `Universe+0x3c8/+0x3d0` camera restores after a slot player's parent change.
    pub camera_reverted: AtomicI64,
    /// Caller's canonical 9.00 RVA (or raw address if outside image) of the first guarded `Player::ChangeParent`.
    pub camera_caller: AtomicI64,
    /// Count of failed `pfbody_parent_install(1)` attempts (first failure writes a crash-note row).
    pub camera_install_fails: AtomicI64,
    /// X4's 'in the universe' setter (set at arming; C tests set a fake).
    pub mark: Cell<Option<MarkFn>>,
    /// Marks set by us.
    pub marks: AtomicI64,
    /// Marks taken off at a seat's end.
    pub unmarks: AtomicI64,
    /// X4's SetAttention entry as it stands (set at arming; C tests set a fake).
    pub attention: Cell<Option<AttentionFn>>,
    /// The last park's attention: in the tree, parked, after X4's routine.
    pub park_levels: Cell<[i32; 3]>,
    /// X4's attention routine runs after a park.
    pub park_attentions: AtomicI64,
    /// X4 Moves run in their slot's scope.
    pub moves_scoped: AtomicI64,
    /// Parked slots' Moves after slot 1's.
    pub moves_parked: AtomicI64,
    /// Moves left unscoped (a scope that could not open).
    pub moves_plain: AtomicI64,
    /// X4's controller rebase (set when pinned at the room install; C tests set a fake).
    pub rebase: Cell<Option<RebaseFn>>,
    /// The room handler's wrapper installed.
    pub room_installed: Flag,
    /// The attention of the last driven player (X4's driver wants 5 or more); -1 none.
    pub drive_attention: Cell<i32>,
    /// Controller steps driven.
    pub drives: AtomicI64,
    /// Controller steps skipped.
    pub drive_skips: AtomicI64,
    /// Room changes held.
    pub rooms_held: AtomicI64,
    /// Room changes passed to X4's handler.
    pub rooms_passed: AtomicI64,
    /// Room changes made by the upward pointer.
    pub rooms_moved: AtomicI64,
    /// Walks home to the seat's room.
    pub rooms_home: AtomicI64,
    /// A transporter's changes that X4's player at the controls stayed out of.
    pub rooms_sat: AtomicI64,
    /// The runtime ID of the room the last event for a slot's player named.
    pub room_asked: Cell<u64>,
    /// Room notices posted for MD.
    pub room_notices: AtomicI64,
}

/// KillRecursive's first call as X4 has it: the call of spare_on_kill, then test al,al (the site fact's bytes).
const KILL_SITE_BYTES: [u8; 8] =
    site_bytes(component::proposed::site::KILL_RECURSIVE_CALL_SPARE_ON_KILL.original());

/// The first 8 bytes of a site fact's bytes, as an array a static can hold.
const fn site_bytes(bytes: &[u8]) -> [u8; 8] {
    let mut out = [0; 8];
    let mut i = 0;
    while i < 8 {
        out[i] = bytes[i];
        i += 1;
    }
    out
}

/// The one state.
pub static STATE: State = State {
    no_camera: Cell::new([0; CAMERA_BYTES]),
    held: AtomicI64::new(0),
    connect: Cell::new(None),
    filter: Cell::new(Address::NULL),
    armed: Flag::new(false),
    failed: Flag::new(false),
    pins_checked: Cell::new(0),
    mask: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
    connects: AtomicI64::new(0),
    disconnects: AtomicI64::new(0),
    checks: AtomicI64::new(0),
    parks: AtomicI64::new(0),
    unparks: AtomicI64::new(0),
    parked: Flag::new(false),
    seated_since: Cell::new(0),
    back: Cell::new([0; LAST_SLOT as usize + 1]),
    returns: AtomicI64::new(0),
    roomless: AtomicI64::new(0),
    kill_off: AtomicI64::new(0),
    kill_spared: AtomicI64::new(0),
    kill_late: AtomicI64::new(0),
    kill_bytes: Cell::new(KILL_SITE_BYTES),
    kill_patched: Cell::new([0; 5]),
    kill_installed: Flag::new(false),
    parent_native: Cell::new(None),
    set_camera: Cell::new(None),
    parent_installed: Flag::new(false),
    camera_guarded: AtomicI64::new(0),
    camera_reverted: AtomicI64::new(0),
    camera_caller: AtomicI64::new(0),
    camera_install_fails: AtomicI64::new(0),
    mark: Cell::new(None),
    marks: AtomicI64::new(0),
    unmarks: AtomicI64::new(0),
    attention: Cell::new(None),
    park_levels: Cell::new([-1; 3]),
    park_attentions: AtomicI64::new(0),
    moves_scoped: AtomicI64::new(0),
    moves_parked: AtomicI64::new(0),
    moves_plain: AtomicI64::new(0),
    rebase: Cell::new(None),
    room_installed: Flag::new(false),
    drive_attention: Cell::new(-1),
    drives: AtomicI64::new(0),
    drive_skips: AtomicI64::new(0),
    rooms_held: AtomicI64::new(0),
    rooms_passed: AtomicI64::new(0),
    rooms_moved: AtomicI64::new(0),
    rooms_home: AtomicI64::new(0),
    rooms_sat: AtomicI64::new(0),
    room_asked: Cell::new(0),
    room_notices: AtomicI64::new(0),
};
