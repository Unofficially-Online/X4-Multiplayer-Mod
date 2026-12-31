//! Tempzone order's limits, modes, row kinds and the shapes C shares (types.h): the noted request, the row,
//! the pending and record entries.
use core::ffi::c_void;

/// Noted requests a pass keeps (TZ_CANDIDATES); more are counted, and the pass is not granted.
pub const CANDIDATES: usize = 256;
/// Rows the ring keeps (TZ_RING).
pub const RING: usize = 4096;
/// Zones other code made that the pending table keeps (TZ_PENDING).
pub const PENDING: usize = 1024;
/// Ticks a pending zone stays without becoming active (TZ_PENDING_TICKS).
pub const PENDING_TICKS: u64 = 600;
/// The record's slots (TZ_RECORD_CAP).
pub const RECORD_CAP: usize = 4096;
/// The zones the record holds at most (TZ_RECORD_LIMIT: three quarters of its slots, so probes stay short).
pub const RECORD_LIMIT: u32 = (RECORD_CAP * 3 / 4) as u32;
/// Image return addresses kept of the first unsynced request (TZ_UNSYNCED_FRAMES).
pub const UNSYNCED_FRAMES: usize = 10;
/// The stop reason (TZ_STOP_REASON).
pub const STOP_REASON: u32 = 144;

/// The component flag the stock lookup and active test skip (TZ_DESTROYED).
pub const DESTROYED: u32 = 0x20000;
/// IsClass: a zone (TZ_CLASS_ZONE).
pub const CLASS_ZONE: u32 = x4::data::zone::CLASS_ZONE;
/// IsClass: the zone kind the stock lookup skips (TZ_CLASS_SKIPPED).
pub const CLASS_SKIPPED: u32 = 0x33;
/// IsClass: a sector (TZ_CLASS_SECTOR; AddZone connects a zone to its sector).
pub const CLASS_SECTOR: u32 = 0x58;
/// A view bank's stride in a component (the four banks after VIEW_BANK_FLAGS).
pub const VIEW_BANK_STRIDE: usize = 0x80;
/// A view bank's flag: the component left the view.
pub const VIEW_REMOVED: u32 = 0x40000;
/// A view bank's flag: active in the view.
pub const VIEW_ACTIVE: u32 = 0x10000;
/// The reference count word (+0x40) and the reference state word (+0x44) a slot store takes.
pub const REF_COUNT: usize = 0x40;
/// See REF_COUNT.
pub const REF_STATE: usize = 0x44;

/// world_identity_key's classes (WORLD_KEY_SAVED, _CREATED, _NONE); NONE + 1 marks a runtime ID in a row.
pub const WORLD_KEY_SAVED: u32 = 0;
/// See WORLD_KEY_SAVED.
pub const WORLD_KEY_CREATED: u32 = 1;
/// See WORLD_KEY_SAVED.
pub const WORLD_KEY_NONE: u32 = 2;

/// The module's mode (TZ_OFF, TZ_ORDER, TZ_OBSERVE).
pub const MODE_OFF: i32 = 0;
/// See MODE_OFF.
pub const MODE_ORDER: i32 = 1;
/// See MODE_OFF.
pub const MODE_OBSERVE: i32 = 2;

/// TEMPZONE_ROW kind= (TZ_ROW_*), from 1.
pub const ROW_GRANT: u8 = 1;
/// See ROW_GRANT.
pub const ROW_WAIT: u8 = 2;
/// See ROW_GRANT.
pub const ROW_CREATE: u8 = 3;
/// See ROW_GRANT.
pub const ROW_OTHER: u8 = 4;
/// See ROW_GRANT.
pub const ROW_COVERED: u8 = 5;
/// See ROW_GRANT.
pub const ROW_UNSYNCED: u8 = 6;
/// See ROW_GRANT.
pub const ROW_TIMEOUT: u8 = 7;

/// A noted request: the sector, its runtime ID, the position's bits, the site (C's tz_candidate_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Candidate {
    /// The sector object asked of.
    pub sector: *mut c_void,
    /// Its runtime ID (0: unreadable).
    pub runtime: u64,
    /// The position's bits (0xff bytes: unreadable).
    pub position: [u32; 4],
    /// The request's return site (9.00 RVA).
    pub site: u32,
}

impl Candidate {
    /// An empty slot (C's memset to 0).
    pub const EMPTY: Candidate =
        Candidate { sector: core::ptr::null_mut(), runtime: 0, position: [0; 4], site: 0 };
}

/// A TEMPZONE_ROW (C's tz_row_t); klass WORLD_KEY_NONE + 1: sector is a runtime ID, keyed when printed.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZoneRow {
    /// The tick (stats.issued).
    pub tick: u64,
    /// The sector's key or runtime ID (see klass).
    pub sector: u64,
    /// The zone's runtime ID.
    pub zone: u64,
    /// The digest of the requests a grant chose from.
    pub set: u64,
    /// The position's bits (x, y, z).
    pub position: [u32; 3],
    /// The request's return site.
    pub site: u32,
    /// The requests counted.
    pub n: u32,
    /// The random draws the grant made.
    pub draws: u32,
    /// The kind (ROW_*).
    pub kind: u8,
    /// The asking thread's class.
    pub thread: u8,
    /// The sector key's class.
    pub klass: u8,
    /// 1: the zone active in the published view.
    pub active: u8,
}

impl ZoneRow {
    /// An empty row (C's memset to 0).
    pub const EMPTY: ZoneRow = ZoneRow {
        tick: 0,
        sector: 0,
        zone: 0,
        set: 0,
        position: [0; 3],
        site: 0,
        n: 0,
        draws: 0,
        kind: 0,
        thread: 0,
        klass: 0,
        active: 0,
    };
}

/// A zone other code made, not active yet (C's tz_pending_t).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Pending {
    /// The sector's runtime ID.
    pub sector: u64,
    /// The tick it entered.
    pub tick: u64,
    /// The position's bits.
    pub position: [u32; 3],
    /// The zone (0: a free entry), held with a reference.
    pub zone: i64,
}

impl Pending {
    /// A free entry (C's memset to 0).
    pub const EMPTY: Pending = Pending { sector: 0, tick: 0, position: [0; 3], zone: 0 };
}

/// A zone of the record: the sector's runtime ID, the cell centre's bits, the zone (C's tz_record_t).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Record {
    /// The sector's runtime ID.
    pub sector: u64,
    /// The cell centre's bits.
    pub position: [u32; 3],
    /// 1: a sweep found its sector with an owner while it was here.
    pub owned: u32,
    /// The zone (0: a free slot), held with a reference.
    pub zone: i64,
}

impl Record {
    /// A free slot (C's memset to 0).
    pub const EMPTY: Record = Record { sector: 0, position: [0; 3], owned: 0, zone: 0 };
}

/// C's tz_find_fn: FUN_140785db0(sector, &zone, position, create).
pub type FindFn = Option<extern "C" fn(*mut c_void, *mut i64, *const c_void, u8) -> *mut i64>;
/// C's tz_release_fn: release the reference in *ref.
pub type ReleaseFn = Option<extern "C" fn(*mut i64)>;
/// C's tz_zone_at_fn and tz_create_fn: (sector, &zone, position or transform).
pub type ZoneFn = Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64>;
/// The record's park override: 1 synced, 0 not, 2 timeout.
pub type SyncedFn = Option<extern "C" fn() -> i32>;
