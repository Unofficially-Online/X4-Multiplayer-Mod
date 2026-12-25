//! Package records shared with the join's C tables and checked by the shell.

/// An ACCT record: the account a container trades on where it is not the default.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcctRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The account (2 or more).
    pub account: u64,
}

/// A KIDS record: an object's child of one class bucket, in order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KidsRecord {
    /// The parent's portable key.
    pub parent: u64,
    /// The child's portable key.
    pub child: u64,
    /// The class bucket (below 128).
    pub bucket: u32,
    /// The child's place in the bucket, from 0.
    pub index: u32,
}

/// A DOOR record: a container whose dock doors are not set up, or whose doors' map is empty.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DoorRecord {
    /// The container's portable key.
    pub portable: u64,
    /// 1 .. 3.
    pub flags: u64,
}

/// Five station bounds followed by six more words.
pub const BNDS_WORDS: usize = 5 * 9 + 6;

/// A DKEY record: a key of a container's dock door map.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DkeyRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The key.
    pub key: u64,
}

/// A DRON record: a container's pending drone modes and user transport mode.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DronRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The pending drone modes.
    pub pending: [u32; 3],
    /// The user transport mode.
    pub user: u32,
}

/// A REFP record: a container's price entry whose buy or sell price has hundredths.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RefpRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The ware.
    pub ware: u64,
    /// The buy price in hundredths.
    pub buy: i64,
    /// The sell price in hundredths.
    pub sell: i64,
    /// Which entry (0 or 1).
    pub which: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An SPWN record: an object spawned from a region's field and where it came from.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpwnRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The region's portable key.
    pub region: u64,
    /// The sector's portable key (an area's only).
    pub sector: u64,
    /// The field (a field's only).
    pub field: u32,
    /// The area (an area's only).
    pub area: u32,
    /// 1 a field, 2 an area.
    pub flags: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// A BNDS record: a station's five bounding structs and the six floats after them.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BndsRecord {
    /// The station's portable key.
    pub portable: u64,
    /// The words.
    pub word: [u32; BNDS_WORDS],
    /// 0 (C's pad).
    pub pad: u32,
}

/// An FOBJ record: one object of a region field's spawned-object list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FobjRecord {
    /// The region's portable key.
    pub region: u64,
    /// The object's portable key (0 exactly when unmapped).
    pub object: u64,
    /// The field.
    pub field: u32,
    /// The object's place.
    pub index: u32,
    /// The record's flags (1: unmapped).
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// A PMOD record: a processing module's next update time and the time of its last state.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PmodRecord {
    /// The module's portable key.
    pub portable: u64,
    /// The next update's bits.
    pub next: u64,
    /// The last state's time bits.
    pub since: u64,
}

/// A NEED record: a container's resource needs head (which 0) or one of its maps' entries.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NeedRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The ware.
    pub ware: u64,
    /// The amount (0 in a head).
    pub amount: i32,
    /// 0 head, 1 or 2 a map.
    pub which: u8,
    /// A head's flags (three bits); 0 in an entry.
    pub flags: u8,
    /// 0 (C's pad).
    pub pad: u16,
}

/// An SHGR record: a shield recharge group a container keeps for a docked ship.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShgrRecord {
    /// The container's portable key.
    pub container: u64,
    /// The ship's portable key.
    pub ship: u64,
    /// The group's key.
    pub key: u32,
    /// 0 or 1 (C's pad).
    pub pad: u32,
    /// The value.
    pub value: f64,
    /// The changed time.
    pub changed: f64,
}

// ShgrWait lives in the module's records.rs: the shell writes its C typedef from there.
pub use super::super::records::ShgrWait;

/// Words saved per ship.
pub const SHPW_WORDS: usize = 6;

/// An SHPW record: the words of a ship that a load leaves at their defaults.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShpwRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// The words.
    pub word: [u64; SHPW_WORDS],
}

/// Packed controller fields in one LDC record.
pub const LDC_STATE: usize = 113;
/// Linear deceleration, and a towed ship.
pub const LDC_SLOWING: u8 = 0;
/// Linear velocity.
pub const LDC_STEADY: u8 = 1;
/// Linear acceleration.
pub const LDC_ACCEL: u8 = 2;

/// A BUPD record: a build object's last build update time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BupdRecord {
    /// The build object's portable key.
    pub portable: u64,
    /// The last update's bits.
    pub last: u64,
}

/// An LDC record: the movement controller of an object that flies by a formula.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LdcRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The controller's fields of its kind, from the front; the rest 0.
    pub state: [u8; LDC_STATE],
    /// Which of X4's controllers (LDC_SLOWING ..).
    pub kind: u8,
    /// 0 (C's pad).
    pub pad: [u8; 6],
}
