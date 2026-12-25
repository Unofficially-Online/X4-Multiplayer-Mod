//! Constants and X4's function types for the foot bodies.
use x4::c::{c_int, void};

/// The last slot number: slots 1..N, players 2..N have bodies (pilot_inputs' PILOT_SLOTS, compared with C at start).
pub const LAST_SLOT: u32 = 8;

/// Ticks everyone sits before the bodies come back (PFBODY_SETTLE; ours).
pub const SETTLE_TICKS: u64 = 24;

/// Our stub's offset on pilot_slots' near page, after the foot update's at 0xa0 (PFBODY_KILL_STUB; ours).
pub const KILL_STUB_OFFSET: u32 = 0xc0;

/// Byte offset of `Player::ChangeParent` (`0x702f40`) in `U::Player`'s vtable (slot 624).
pub const PARENT_SLOT_OFFSET: u32 = 0x1380;

/// The size of pilot_slots' near page (pilot_stock_view's PVIEW_PAGE, compared with C at start).
pub const PAGE_BYTES: usize = 0x1000;

/// X4's call of spare_on_kill at the kill site is 6 bytes, our call of the stub 5 (the rest of the site follows).
pub const CALL_BYTES: usize = 5;

/// The stand-in camera's size: X4's camera allocation (camera::SIZE).
pub const CAMERA_BYTES: usize = 0x920;

/// X4's connect by filter: (component, filter, target, NULL) (pfbody_connect_fn).
pub type ConnectFn = extern "C" fn(*mut void, *const void, *mut void, *mut void);

/// X4's 'in the universe' setter down a component's children: (component, flag) (pfbody_mark_fn).
pub type MarkFn = extern "C" fn(*mut void, u8);

/// An event delivered inside the body guard: (player, context) (C's pfbody_delivery_fn).
pub type DeliveryFn = extern "C" fn(*mut void, *mut void);

/// X4's SetAttention: (component, flag) (pfbody_attention_fn).
pub type AttentionFn = extern "C" fn(*mut void, c_int);

/// X4's first-person controller rebase (slot 34): (controller, old parent, new parent) (pfbody_rebase_fn).
pub type RebaseFn = extern "C" fn(*mut void, *mut void, *mut void);

/// X4's first-person controller step (slot 33): (controller, game time).
pub type StepFn = extern "C" fn(*mut void, f64);

/// X4's room handler of an entity (transport_to_room_at_offset, its entity vtable slot): (self, target, time, room, extra,
/// a, b) (pfbody_room_fn).
pub type RoomFn = extern "C" fn(*mut void, *mut void, f64, *mut void, *mut void, u8, u8);

/// X4's `Player::ChangeParent` (`U::Player` vtable `+0x1380`, `0x702f40`): `(self, old_parent, old_conn, new_parent, new_conn, flag)`.
pub type ParentChangeFn = extern "C" fn(*mut void, *mut void, *mut void, *mut void, *mut void, u8);

/// X4's active camera setter (`0x97df60`): sets `Universe+0x3c8` and notifies the UI.
pub type SetCameraFn = extern "C" fn(*mut void);

/// The bit of slot `k` in a slot mask (bit k-1).
pub const fn slot_bit(k: u32) -> u32 {
    1u32 << (k - 1)
}
