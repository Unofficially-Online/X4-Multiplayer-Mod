//! The BODY record and its sizes.

/// Bytes of the motion properties' head a record carries (C's JOIN_BODY_MOTION_BYTES); the process-local indices
/// after them are not carried.
pub const MOTION_BYTES: usize = 92;
/// Bodies an object holds: its physics records (`which` 0, 1 and 2; 2 is the field of a dock that finds ships beside it).
pub const BODIES_PER_OBJECT: u32 = 3;
/// The first two: X4 makes them together, and their numbers have a route of their own.
pub const BODIES_MADE: u32 = 2;

/// In a record's flags, whose fourth byte X4 leaves alone: the body is a sensor, its touches push nobody.
pub const SENSOR: u32 = 1 << 24;
/// Jolt's sensor bit in a body's own flag byte.
pub const JOLT_SENSOR: u8 = 1;

/// One destructible's physics body as the saver read it (C's join_body_rec, a package record).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct BodyRecord {
    /// The object's portable ID.
    pub portable: u64,
    /// The record: 0, 1 or 2.
    pub which: u32,
    /// The record's three flag bytes from its dynamic byte on, and SENSOR.
    pub flags: u32,
    /// The Jolt body's first 32 bytes: position and rotation, four lanes each.
    pub pose: [u32; 8],
    /// The motion properties' first MOTION_BYTES bytes, 23 words (zero for a static body).
    pub motion: [u32; 23],
    /// 1 for a moving body (the motion properties were read), 0 for a static one.
    pub pad: u32,
    /// The record's linear and angular velocity as the write-back last stored them.
    pub pre: [u32; 8],
    /// The record's velocity deltas.
    pub delta: [u32; 8],
}
x4::plain_struct!(BodyRecord { portable, which, flags, pose, motion, pad, pre, delta });

impl BodyRecord {
    /// A record of zeros (C's memset).
    pub const ZERO: Self = Self {
        portable: 0,
        which: 0,
        flags: 0,
        pose: [0; 8],
        motion: [0; 23],
        pad: 0,
        pre: [0; 8],
        delta: [0; 8],
    };
}
