//! Island order's own numbers (each a C macro of island_order/types.h, compared with C in c_api.rs's constants; the
//! constraint layout from the facts).
use x4::data::jolt_contact_constraint::proposed::{MAX_POINTS, POINT_SIZE, SIZE};
use x4::data::jolt_contact_constraint_manager::proposed::CONSTRAINTS;

/// One contact constraint's bytes in the manager's array (IORDER_STRIDE).
pub const STRIDE: usize = SIZE as usize;
/// The manager's constraint array pointer (IORDER_ARRAY).
pub const ARRAY: usize = CONSTRAINTS;
/// The most points a constraint holds (IORDER_POINTS).
pub const POINTS: u32 = MAX_POINTS;
/// One point's bytes (IORDER_POINT).
pub const POINT: usize = POINT_SIZE as usize;
/// The stub page's size (IORDER_STUB_SIZE).
pub const STUB_SIZE: usize = 0x1000;
/// The gate's stop reason on an unreadable constraint, a changed site or pin, or a trace failure
/// (IORDER_STOP_REASON).
pub const STOP_REASON: u32 = 215;
/// The bytes of a point the key hashes (its first 24).
pub const POINT_HASHED: usize = 24;
/// The bytes of the constraint's head the key hashes (normal, friction, inverse masses, inertia scales).
pub const HEAD_HASHED: usize = 0x20;
/// The bytes the stub's int3 fill covers before the jump is written.
pub const STUB_FILL: u32 = 64;
/// `call rel32`'s opcode.
pub const CALL_OPCODE: u8 = 0xe8;
/// `call rel32`'s length.
pub const CALL_BYTES: usize = 5;
/// `jmp [rip+0]`: the stub's first six bytes, the target's eight follow.
pub const JUMP: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// The most bytes a pinned block may have (C's static copy of 0x80).
pub const PIN_COPY: usize = 0x80;
/// `which` of a body keyed by its owner's first record.
pub const WHICH_FIRST: u8 = 0;
/// `which` of a body keyed by its owner's second record.
pub const WHICH_SECOND: u8 = 1;
/// `which` of a body keyed by where it stands, its owner's first record;
pub const WHICH_PLACE: u8 = 2;
/// its second one, whose body stands at the same place;
pub const WHICH_PLACE_SECOND: u8 = 3;
/// a body that is no owner's record.
pub const WHICH_PLACE_ALONE: u8 = 4;
