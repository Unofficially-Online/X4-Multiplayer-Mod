//! What the walk camera keeps. Switches set by the Lua arming on the UI thread; the scope's camera and chain on the
//! frame thread (pilot_present's scope entry and exit); counters interlocked; the status row from any thread.
use x4::{Address, AtomicI64, Cell, Flag};

use super::c_api::Detach;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The camera saw the known GetOffset patch.
    pub foreign: Flag,
    /// The scope owns all four local rows.
    pub hold_open: Flag,
    /// The address of the local position row.
    pub local: Cell<Address>,
    /// Original rows, including the fourth component of each row.
    pub before: Cell<[u8; 64]>,
    /// The exact bytes the scope installed.
    pub identity: Cell<[u8; 64]>,
    /// Successful holds and scopes that lost at least one row.
    pub holds: AtomicI64,
    /// Exits where the camera wrote a new value.
    pub hold_lost: AtomicI64,
    /// The walk camera is armed on a client of slot 2..N and asked (C's Lua arming writes it).
    pub on: Flag,
    /// What the Lua method was last asked (an identical rerun after a UI reload; C's Lua arming).
    pub asked: Flag,
    /// The seat camera is armed on a client of slot 2..N and asked (C's Lua arming writes it).
    pub seat_on: Flag,
    /// What the seat camera's Lua method was last asked (C's Lua arming).
    pub seat_asked: Flag,
    /// The image's vtables of the three known link classes (UI anchor, head, shake), or a test's (pins; tests).
    pub vtables: Cell<[Address; 3]>,
    /// The open scope's camera (frame thread).
    pub camera: Cell<Address>,
    /// X4's chain head the scope took off (frame thread).
    pub saved: Cell<Address>,
    /// What the scope put in its place: NULL, or the head link's next (frame thread).
    pub put: Cell<Address>,
    /// A scope is open (frame thread; head_own reads it).
    pub open: Flag,
    /// The 9.00 RVA of the last unknown link's vtable, 0 none (frame thread; the status row).
    pub other_vtable: Cell<u32>,
    /// Walking scopes opened (interlocked).
    pub scopes: AtomicI64,
    /// Scopes refused for a link of another class (interlocked).
    pub other: AtomicI64,
    /// Exits that found the chain changed by X4 in the scope (interlocked).
    pub lost: AtomicI64,
    /// Seated scopes with the head link first (interlocked).
    pub seat_scopes: AtomicI64,
    /// Seated scopes with the head link later on the chain: the whole chain off (interlocked).
    pub seat_whole: AtomicI64,
    /// Seated scopes with a shake on the chain: the whole chain off (interlocked).
    pub seat_shake: AtomicI64,
    /// Scopes with a chain longer than the walk's bound: the whole chain off (interlocked).
    pub long: AtomicI64,
    /// X4's link detach, or a test's; None: no ageing (pins; tests).
    pub detach: Cell<Detach>,
    /// The ageing stopped for the session after a fault in it (frame thread).
    pub age_stopped: Flag,
    /// Finished shake links taken off at an exit (interlocked).
    pub aged: AtomicI64,
    /// Faults in the ageing (interlocked).
    pub age_faults: AtomicI64,
}

/// U::TranslationCameraMovementController vtable (9.00 RVA `0x2bae460`, 634655 `0x2bae990`),
/// kept outside `State` so the C ABI layout of `pwcam_vtables` (`[Address; 3]`) is unchanged.
pub static TRANSLATION_VTABLE: Cell<Address> = Cell::new(Address::new(0));
/// Scopes whose chain held a hit jolt that came off with it (interlocked; the row's `cam_jolt`).
pub static JOLTS: AtomicI64 = AtomicI64::new(0);
/// Scopes whose effect links came off in front of a link of another class, which stayed (interlocked).
pub static EFFECTS_OFF: AtomicI64 = AtomicI64::new(0);

/// This slot's own shakes stand on the camera in the open scope (`own_shake`; frame thread).
pub static OWN_PUT: Flag = Flag::new(false);

/// The one state.
pub static STATE: State = State {
    foreign: Flag::new(false),
    hold_open: Flag::new(false),
    local: Cell::new(Address::new(0)),
    before: Cell::new([0; 64]),
    identity: Cell::new([0; 64]),
    holds: AtomicI64::new(0),
    hold_lost: AtomicI64::new(0),
    on: Flag::new(false),
    asked: Flag::new(false),
    seat_on: Flag::new(false),
    seat_asked: Flag::new(false),
    vtables: Cell::new([Address::new(0); 3]),
    camera: Cell::new(Address::new(0)),
    saved: Cell::new(Address::new(0)),
    put: Cell::new(Address::new(0)),
    open: Flag::new(false),
    other_vtable: Cell::new(0),
    scopes: AtomicI64::new(0),
    other: AtomicI64::new(0),
    lost: AtomicI64::new(0),
    seat_scopes: AtomicI64::new(0),
    seat_whole: AtomicI64::new(0),
    seat_shake: AtomicI64::new(0),
    long: AtomicI64::new(0),
    detach: Cell::new(None),
    age_stopped: Flag::new(false),
    aged: AtomicI64::new(0),
    age_faults: AtomicI64::new(0),
};
