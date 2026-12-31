//! The kinds of things a slot's ship picks up, and the C prototypes of X4's handlers and sound start.
use core::ffi::{c_int, c_uint, c_void};

/// U::NavBeacon (pilot_collect's PKUP_NAV).
pub const KIND_NAV: u32 = 0;
/// U::ResourceProbe.
pub const KIND_PROBE: u32 = 1;
/// U::Satellite.
pub const KIND_SAT: u32 = 2;
/// U::Ship and its sizes: only a deployable ship (the laser towers).
pub const KIND_TOWER: u32 = 3;
/// U::CollectableWares.
pub const KIND_WARES: u32 = 4;
/// U::CollectableBlueprints and U::CollectableData: what is in them goes to a player, not into a hold.
pub const KIND_LEARN: u32 = 5;
/// How many kinds (PKUP_KINDS).
pub const KINDS: usize = 6;
/// How many parents up a toucher is followed to its ship (ours).
pub const DEPTH: u32 = 8;
/// The deployable diagnosis's mask values (X4's three tests that fail).
pub const DIAG_VALUES: usize = 8;

/// X4's slot 539 touch handler (C's pkup_touch_fn): the object, the other side, the time, the toucher, eight more.
pub type TouchFn =
    extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, u64, u64, u64, u64, u64, u64, u64, u64);
/// In place of the slot scope's entry (tests' pkup_enter_test).
pub type EnterTestFn = extern "C" fn(c_uint) -> c_int;
/// In place of the slot scope's end (tests' pkup_leave_test).
pub type LeaveTestFn = extern "C" fn(c_uint);
/// X4's owner getter (component vtable slot 708): the object's true owner faction.
pub type OwnerFn = extern "C" fn(*const c_void) -> *mut c_void;

/// The arguments of a touch after the toucher, passed on as they came.
#[derive(Clone, Copy)]
pub struct TouchRest(pub [u64; 8]);
