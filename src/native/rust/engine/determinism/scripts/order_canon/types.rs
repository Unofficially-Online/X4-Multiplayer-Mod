//! Order canon's limits, modes and records (C: determinism/scripts/order_canon/types.h).
use x4::data::{equipment_candidate, value};
use x4::{AtomicI64, Cell};

/// Rows of the pick window kept in the ring.
pub const RING: usize = 8192;
/// Macros named in a pick row.
pub const SHOWN: usize = 4;
/// Candidates compared at most (loadout_order's LL_NODES).
pub const NODES: usize = 64;
/// Bytes of a macro ID buffer, its zero included (loadout_order's LL_NAME).
pub const NAME_BYTES: usize = 96;
/// Bytes of a macro ID in a row, its zero included (loadout_order's LL_ROW_NAME).
pub const ROW_NAME_BYTES: usize = 40;
/// Ticks a row window spans at most.
pub const WINDOW_TICKS: u64 = 600;
/// Bytes of one candidate entry of the pick's list.
pub const CANDIDATE_BYTES: usize = equipment_candidate::SIZE as usize;
/// The script value type of a ware (C's OC_TYPE_WARE).
pub const TYPE_WARE: i32 = value::SCRIPT_VALUE_TYPE_WARE as i32;
/// The script value type of a faction (C's OC_TYPE_FACTION; same +0x10 std::string ID layout as ware).
pub const TYPE_FACTION: i32 = 0x49;
/// The script value type of a macro (C's OC_TYPE_MACRO).
pub const TYPE_MACRO: i32 = value::SCRIPT_VALUE_TYPE_MACRO as i32;
/// The boot phase in which the session's frames are admitted.
pub const PHASE_ADMITTED: i32 = 3;
/// Database IDs named in one census row.
pub const IDS_PER_ROW: usize = 32;
/// Census rows kept.
pub const CENSUS_RING: usize = 8192;
/// Entries of one database map walked at most.
pub const CENSUS_ENTRIES: usize = 200_000;
/// The last tick the census's second sample may name.
pub const CENSUS_TICK_LIMIT: u64 = 18_000;

x4::c_enum! {
    /// What the module does (native_gate_order_canon); C's oc_mode.
    pub Mode: i32 {
        /// Not armed.
        OFF = 0,
        /// Picks and comparisons are counted and rowed; X4's order stays.
        OBSERVE = 1,
        /// The default: candidates and table values in ID order.
        CANONICAL = 2,
    }
}

/// The eight register and stack arguments of a pick X4 makes through the stub, passed on unchanged.
pub type Args = [x4::Address; 8];

/// One row of the pick window (C's oc_row_t): written by the picking thread, published by `ready` = its index.
#[repr(C)]
pub struct RowCells {
    /// The row's index when complete, -1 while being written.
    pub ready: AtomicI64,
    /// The gate tick it was written in.
    pub tick: Cell<u64>,
    /// The first candidates' macro addresses.
    pub ptr: Cell<[u64; SHOWN]>,
    /// The pick site (the call's RVA).
    pub site: Cell<u32>,
    /// Candidates compared.
    pub count: Cell<u32>,
    /// The first candidates' macro IDs, zero-ended.
    pub name: Cell<[[u8; ROW_NAME_BYTES]; SHOWN]>,
    /// 1 when the ID order differs from X4's.
    pub moved: Cell<u8>,
}

x4::cell_struct!(RowCells { ready, tick, ptr, site, count, name, moved });

const _: () = assert!(size_of::<RowCells>() == 224);

/// One census row (C's ao_row_t): up to IDS_PER_ROW database IDs in address order.
#[repr(C)]
pub struct CensusRowCells {
    /// The IDs' low 32 bits.
    pub ids: Cell<[u32; IDS_PER_ROW]>,
    /// The address of the row's first object (0 for an empty map).
    pub at: Cell<u64>,
    /// Entries of the whole map.
    pub total: Cell<u32>,
    /// The row's part of the map.
    pub part: Cell<u32>,
    /// IDs in this row.
    pub count: Cell<u32>,
    /// 0 at arming, 1 at the tick.
    pub when: Cell<u8>,
    /// 0 macros, 1 wares.
    pub kind: Cell<u8>,
    /// 1 when the walk broke off.
    pub partial: Cell<u8>,
}

x4::cell_struct!(CensusRowCells { ids, at, total, part, count, when, kind, partial });

const _: () = assert!(size_of::<CensusRowCells>() == 152);

/// One database entry of a walk (C's ao_entry_t): the object's address and its ID's low 32 bits.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    /// The object (the node's value).
    pub address: u64,
    /// The ID's low 32 bits (the node's key).
    pub id: u32,
    /// C's padding (never written by a walk).
    pub pad: u32,
}

x4::plain_struct!(Entry { address, id, pad });

const _: () = assert!(size_of::<Entry>() == 16);
