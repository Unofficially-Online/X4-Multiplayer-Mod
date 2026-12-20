//! What the pilot eye keeps. X4's functions and the vtable copy: set at pilot_present's arming (frame thread);
//! this tick's pose and the scope's blocks and saved pointers: the frame thread; counters interlocked; the status
//! fragment from any thread. The float blocks come first: 16-byte aligned, as X4's SSE code reads them.
use core::sync::atomic::{AtomicU32, AtomicUsize};

use x4::c::Opaque;
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::c_api::{PoseFn, SeatFn, TargetOf, seat_target_default};
use super::types::{Pose, VT_LENGTH};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// This tick's D: slot k's seat after the inverse of slot 1's; the identity when off (frame thread).
    pub delta: Cell<Pose>,
    /// The scope's published pose per view bank (X4 reads them through the banks' entries in the scope).
    pub block: Cell<[Pose; 2]>,
    /// Slot 1 on foot or the product's own seat: the presented pose is slot k's seat itself (frame thread).
    pub seat_pose: Cell<Pose>,
    /// The HUD's anchor scene's published pose per bank in the scope: the identity with X4's w lanes.
    pub anchor_block: Cell<[Pose; 2]>,
    /// X4's seat anchor (component, out PosRot, relative to, &control position) -> found; or a test's.
    pub seat: Cell<SeatFn>,
    /// X4's first-person controller pose (this, out PosRot, time, overwrite); or a test's.
    pub fpc_pose: Cell<PoseFn>,
    /// The vtable copy: the column object, then the slots, the pose slot ours (built once, frame thread).
    pub vt: Cell<[Opaque; VT_LENGTH]>,
    /// The seat's own target lookup (peye_seat_target), or a test's; None: none asked.
    pub target_of: Cell<TargetOf>,
    /// The pilot eye is on this tick (peye_update's answer).
    pub on: Flag,
    /// The vtable copy is built.
    pub vt_ready: Flag,
    /// The controller wears the copy in the open scope.
    pub live: Flag,
    /// This bank's published entry points to our block in the open scope.
    pub published: Flag,
    /// The presented pose is slot k's seat itself (slot 1 on foot, or the product's own seat).
    pub seat_mode: Flag,
    /// Slot k on foot: its first-person controller, whose pose is presented; NULL otherwise.
    pub walk_fpc: Cell<Address>,
    /// The bank of the open scope's published entry.
    pub bank: Cell<u32>,
    /// What the last update found ("off", "seat", "walk", "on", "same", "skip:<why>", "off:functions").
    pub stage: Cell<CText>,
    /// 1: slot k's own seat, always (the product); 0 keeps the D pose (only the tests).
    pub own_seat: Flag,
    /// Ship 1, room 1, ship k, room k of this tick's pose.
    pub key: Cell<[Address; 4]>,
    /// The open scope's controller.
    pub ctl: Cell<Address>,
    /// The published entry this bank had before the scope.
    pub block_saved: Cell<Address>,
    /// Where this bank's published entry is (the canonical player's view cache).
    pub block_at: Cell<Address>,
    /// The other bank's published entry before the scope (peye_enter_main).
    pub main_saved: Cell<Address>,
    /// Where the other bank's published entry is.
    pub main_at: Cell<Address>,
    /// The other bank's number.
    pub main_bank: Cell<u32>,
    /// The other bank's entry points to our block in the open scope.
    pub main_published: Flag,
    /// Scopes that covered the frame thread's bank too (interlocked).
    pub main_scopes: AtomicI64,
    /// Updates (interlocked).
    pub updates: AtomicI64,
    /// Scopes with the poses published (interlocked).
    pub scopes: AtomicI64,
    /// Live poses answered (interlocked).
    pub poses: AtomicI64,
    /// Pointers the engine replaced in a scope: left as the engine's (interlocked).
    pub lost: AtomicI64,
    /// Scopes refused for a controller of another class (interlocked).
    pub other: AtomicI64,
    /// The 9.00 RVA of the last other controller's vtable.
    pub other_vtable: Cell<u32>,
    /// Seats taken from the seat's own target (an L or XL ship's bridge; interlocked).
    pub target_seats: AtomicI64,
    /// Walking scopes after a room move (interlocked).
    pub walk_rooms: AtomicI64,
    /// Scopes refused for a walker that stopped since the update (interlocked).
    pub walk_stale: AtomicI64,
    /// Where each bank's anchor scene entry is (the open scope).
    pub anchor_at: Cell<[Address; 2]>,
    /// Each bank's anchor scene entry before the scope.
    pub anchor_saved: Cell<[Address; 2]>,
    /// Bit per bank: the anchor scene's entry points to our block.
    pub anchor_published: Cell<u32>,
    /// Scopes with the HUD's anchor scene at rest (interlocked).
    pub anchor_scopes: AtomicI64,
}

/// No pointer: a vtable copy's empty slot.
const NO_SLOT: Opaque = Opaque::of_value(0);
/// The pose block's zero (C's static zero).
const ZERO: Pose = [0.0; 16];

/// The one state.
pub static STATE: State = State {
    delta: Cell::new(ZERO),
    block: Cell::new([ZERO; 2]),
    seat_pose: Cell::new(ZERO),
    anchor_block: Cell::new([ZERO; 2]),
    seat: Cell::new(None),
    fpc_pose: Cell::new(None),
    vt: Cell::new([NO_SLOT; VT_LENGTH]),
    target_of: Cell::new(seat_target_default()),
    on: Flag::new(false),
    vt_ready: Flag::new(false),
    live: Flag::new(false),
    published: Flag::new(false),
    seat_mode: Flag::new(false),
    walk_fpc: Cell::new(Address::NULL),
    bank: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    own_seat: Flag::new(true),
    key: Cell::new([Address::NULL; 4]),
    ctl: Cell::new(Address::NULL),
    block_saved: Cell::new(Address::NULL),
    block_at: Cell::new(Address::NULL),
    main_saved: Cell::new(Address::NULL),
    main_at: Cell::new(Address::NULL),
    main_bank: Cell::new(0),
    main_published: Flag::new(false),
    main_scopes: AtomicI64::new(0),
    updates: AtomicI64::new(0),
    scopes: AtomicI64::new(0),
    poses: AtomicI64::new(0),
    lost: AtomicI64::new(0),
    other: AtomicI64::new(0),
    other_vtable: Cell::new(0),
    target_seats: AtomicI64::new(0),
    walk_rooms: AtomicI64::new(0),
    walk_stale: AtomicI64::new(0),
    anchor_at: Cell::new([Address::NULL; 2]),
    anchor_saved: Cell::new([Address::NULL; 2]),
    anchor_published: Cell::new(0),
    anchor_scopes: AtomicI64::new(0),
};

/// Padded 16-byte-aligned 96-byte pose block (64-byte PosRot + 32-byte scale guard) for helper/active scopes.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct PaddedBlock(pub [f32; 24]);

/// Default padded block with zero pose and unit trailing scale guard (`1.0f`).
pub const ZERO_PADDED: PaddedBlock = PaddedBlock([
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0,
    1.0, 1.0, 1.0,
]);

/// Presentation helper thread ID holding an active vtable-free `pilot_eye` scope (`0` = none).
pub static HELPER_TID: AtomicU32 = AtomicU32::new(0);
/// Canonical player's `FirstPersonController` address matched by the `0xd81ec0` helper hook (`0` = none).
pub static HELPER_CTL: AtomicUsize = AtomicUsize::new(0);
/// Dedicated 96-byte padded published eye pose block owned exclusively by the presentation helper scope.
pub static HELPER_BLOCK: Cell<PaddedBlock> = Cell::new(ZERO_PADDED);
/// Dedicated 96-byte padded resting HUD anchor block owned exclusively by the presentation helper scope.
pub static HELPER_ANCHOR_BLOCK: Cell<PaddedBlock> = Cell::new(ZERO_PADDED);
/// Dedicated 96-byte padded per-bank resting anchor blocks isolated from `STATE.fpc_pose` when `pres_hooks` is active.
pub static SAFE_ANCHOR_BLOCKS: [Cell<PaddedBlock>; 2] = [Cell::new(ZERO_PADDED), Cell::new(ZERO_PADDED)];
