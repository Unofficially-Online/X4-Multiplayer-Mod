//! The batch format's numbers, a received batch, a refusal and X4's functions as C lays them out (ui_build/types.h).
use core::ffi::{c_char, c_uint, c_void};

use x4::{Address, CText};

/// A part's head: sequence, index, count (UIBUILD_PART_HEAD).
pub const PART_HEAD: usize = 3;
/// The bytes an event of the replay's queue carries (ui_replay's UIREP_EVENT_FIT).
pub const EVENT_FIT: usize = 160;
/// The largest event of the replay's queue (ui_replay's UIREP_EVENT_MAX).
pub const EVENT_MAX: usize = 200;
/// A part's batch bytes (UIBUILD_PART_DATA).
pub const PART_DATA: usize = EVENT_FIT - PART_HEAD;
/// The most parts of one batch (UIBUILD_PARTS_MAX).
pub const PARTS_MAX: usize = 48;
/// The largest batch (UIBUILD_BATCH_MAX).
pub const BATCH_MAX: usize = PARTS_MAX * PART_DATA;
/// The batch format's version (UIBUILD_VERSION).
pub const VERSION: u8 = 1;
/// A batch's head: version, record count (UIBUILD_HEAD).
pub const HEAD: usize = 2;
/// The most records of one batch (UIBUILD_RECORDS_MAX).
pub const RECORDS_MAX: usize = 32;
/// The most string literals of one batch (UIBUILD_STRINGS_MAX).
pub const STRINGS_MAX: usize = 250;
/// The refusals' ring (UIBUILD_RING).
pub const RING: usize = 32;
/// The highest Lua record ID (UIBUILD_LUA_MAX).
pub const LUA_MAX: u32 = 4;
/// The longest faction ID of a slot (UIBUILD_FACTION_ID).
pub const FACTION_ID: usize = 48;
/// A slot's faction ID with its terminating zero (UIBUILD_FACTION_ID_BYTES).
pub const FACTION_ID_BYTES: usize = FACTION_ID + 1;
/// The record reader's arena: four batches (UIBUILD_ARENA_BYTES).
pub const ARENA_BYTES: usize = BATCH_CAP * 4;
/// The storage shared with the C gate. The short protocol keeps its original limits.
pub const BATCH_CAP: usize = 0x80000;
/// Space for every possible record in a batch.
pub const RECORDS_CAP: usize = 255;
/// Space for literal string positions.
pub const STRINGS_CAP: usize = 16384;
/// The claims of ui_build/c_shared.h (UIBUILD_CLAIMS).
pub const CLAIMS: usize = 40;
/// The player slots (pilot_inputs' PILOT_SLOTS).
pub const SLOTS: usize = 8;
/// The UI guard's table size (ui_guard's UIGUARD_MAX).
pub const GUARD_MAX: usize = 320;
/// The replay's queue size (ui_replay's UIREP_QUEUE).
pub const QUEUE: u32 = crate::presentation::ui::replay::ui_replay::QUEUE_CAPACITY;
/// The replay op of a batch part (ui_replay's UIBUILD_OP_PART).
pub const OP_PART: u32 = 0x50;
/// The build family's bit (ui_replay's UIREP_FAMILY_BUILD).
pub const FAMILY_BUILD: u32 = 4096;
/// The assets family's bit (ui_replay's UIREP_FAMILY_ASSETS).
pub const FAMILY_ASSETS: u32 = 8192;
/// The two families this module claims for (UIBUILD_FAMILIES).
pub const FAMILIES: u32 = FAMILY_BUILD | FAMILY_ASSETS;
/// The seed of a batch's hash and the frame receipt's fold: "UIBUILD1".
pub const HASH_SEED: u64 = 0x5549_4255_4944_4231;

/// A slot's received batch: nothing (UIBUILD_RX_IDLE).
pub const RX_IDLE: u8 = 0;
/// Parts arriving (UIBUILD_RX_PARTS).
pub const RX_PARTS: u8 = 1;
/// Whole and checked, records to run (UIBUILD_RX_READY).
pub const RX_READY: u8 = 2;
/// A Lua record out to the Lua core (UIBUILD_RX_LUA).
pub const RX_LUA: u8 = 3;

/// Where a claimed function is (tests: stand-ins).
pub type EntryFn = extern "C" fn(c_uint) -> *mut c_void;
/// GetBuildPlotSize / GetBuildPlotCenterOffset: (hidden Coord3D pointer, station) -> the hidden pointer.
pub type CoordFn = extern "C" fn(*mut c_void, u64) -> *mut c_void;
/// X4's claimed function through the guard's trampoline, with twelve integer arguments (C's uibuild_tramp_fn).
pub type TrampFn = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> u64;

/// X4's functions this family calls (C's uibuild_fns).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fns {
    /// Where a claimed function is; None: the guard table's entry in X4.
    pub entry: Option<EntryFn>,
    /// GetBuildPlotSize.
    pub plot_size: Option<CoordFn>,
    /// GetBuildPlotCenterOffset.
    pub plot_center: Option<CoordFn>,
}

impl Fns {
    /// None bound (C's static storage).
    pub const EMPTY: Fns = Fns { entry: None, plot_size: None, plot_center: None };
}

/// A refusal in the ring: its tick, what was refused and why (C's uibuild_refusal).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Refusal {
    /// The tick it happened at.
    pub tick: u64,
    /// The claim or "batch".
    pub what: CText,
    /// Why.
    pub why: CText,
}

impl Refusal {
    /// An empty entry (C's static storage).
    pub const EMPTY: Refusal =
        Refusal { tick: 0, what: CText::from_c(core::ptr::null()), why: CText::from_c(core::ptr::null()) };
}

/// A slot's received batch (C's uibuild_rx): its state, parts, the records' answers, strings, hash.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rx {
    /// RX_IDLE, RX_PARTS, RX_READY or RX_LUA.
    pub state: u8,
    /// The batch's sequence.
    pub seq: u8,
    /// Its part count.
    pub count: u8,
    /// The next part expected.
    pub next: u8,
    /// Bytes received.
    pub length: c_uint,
    /// The batch.
    pub buf: [u8; BATCH_MAX],
    /// The next record's place.
    pub at: c_uint,
    /// The next record's index.
    pub record: c_uint,
    /// The batch's record count.
    pub records: c_uint,
    /// Each record's answer.
    pub results: [u64; RECORDS_MAX],
    /// Each record's outcome: 1 ran, 2 skipped, 3 a Lua record that failed.
    pub ran: [u8; RECORDS_MAX],
    /// String literals read so far.
    pub strings: c_uint,
    /// Each literal's place in the pool.
    pub string_at: [c_uint; STRINGS_MAX],
    /// The literals.
    pub pool: [c_char; BATCH_MAX],
    /// The pool's bytes used.
    pub pool_length: c_uint,
    /// The batch's hash and every answer folded in.
    pub hash: u64,
}

impl Rx {
    /// Nothing received (C's memset to 0).
    pub const EMPTY: Rx = Rx {
        state: RX_IDLE,
        seq: 0,
        count: 0,
        next: 0,
        length: 0,
        buf: [0; BATCH_MAX],
        at: 0,
        record: 0,
        records: 0,
        results: [0; RECORDS_MAX],
        ran: [0; RECORDS_MAX],
        strings: 0,
        string_at: [0; STRINGS_MAX],
        pool: [0; BATCH_MAX],
        pool_length: 0,
        hash: 0,
    };
}

/// The reader's arena, 16-aligned as C's `__attribute__((aligned(16)))`.
#[repr(C, align(16))]
pub struct Arena(pub x4::Cell<[u8; ARENA_BYTES]>);

/// The hidden struct's room, 16-aligned as C's `__attribute__((aligned(16)))`.
#[repr(C, align(16))]
pub struct Hidden(pub x4::Cell<[u8; HIDDEN_BYTES]>);

/// A record's head: kind, id, flags, length in two bytes (UIBUILD_RECORD_HEAD).
pub const RECORD_HEAD: usize = 5;
/// The longest string literal (UIBUILD_STRING_MAX).
pub const STRING_MAX: usize = 255;
/// The longest array of a call (UIBUILD_ARRAY_MAX).
pub const ARRAY_MAX: u32 = 255;
/// A string argument's tag: a new literal follows (UIBUILD_STR_NEW).
pub const STR_NEW: u32 = 0xff;
/// A string argument's tag: NULL (UIBUILD_STR_NULL).
pub const STR_NULL: u32 = 0xfe;
/// A component argument's tag: zero (UIBUILD_REF_ZERO).
pub const REF_ZERO: u32 = 0;
/// A component argument's tag: a runtime ID with its portable check (UIBUILD_REF_ID).
pub const REF_ID: u32 = 1;
/// A component argument's tag: an earlier record's answer by its index (UIBUILD_REF_RESULT).
pub const REF_RESULT: u32 = 2;
/// A record's kind: a claimed call ('N').
pub const KIND_CALL: u8 = b'N';
/// A record's kind: a Lua record ('L').
pub const KIND_LUA: u8 = b'L';
/// A record's kind: a native HoloMap build-plot move ('P').
pub const KIND_PLOT: u8 = b'P';
/// The bytes of BuildPlotPlacementMapBehavior's plot box (+0x1100..+0x112f, UIBUILD_PLOT_BOX_BYTES).
pub const PLOT_BOX_BYTES: usize = 48;
/// The bytes of BuildPlotPlacementMapBehavior's sector-relative transform (+0x1140..+0x117f, UIBUILD_PLOT_XFORM_BYTES).
pub const PLOT_XFORM_BYTES: usize = 64;
/// A call record's flag: runs only if the record before answered nonzero (UIBUILD_FLAG_AFTER).
pub const FLAG_AFTER: u32 = 1;
/// A Lua record's flag: made inside a construction scope (UIBUILD_FLAG_SCOPED).
pub const FLAG_SCOPED: u32 = 2;
/// A resize of a plot ('N'): its two sizes are what the plot shall reach, not what is added (plot_size.rs).
pub const FLAG_REACH: u32 = 4;
/// A claim's answer: nothing (UIBUILD_RET_VOID).
pub const RET_VOID: u8 = 0;
/// A claim's answer: a bool in the low byte (UIBUILD_RET_BOOL).
pub const RET_BOOL: u8 = 1;
/// A claim's answer: 64 bits (UIBUILD_RET_U64).
pub const RET_U64: u8 = 2;
/// A claim's answer: a reason text, empty = ok (UIBUILD_RET_REASON).
pub const RET_REASON: u8 = 3;
/// A claim's answer: a struct whose first 8 bytes are the reason text (UIBUILD_RET_STRUCT_REASON).
pub const RET_STRUCT_REASON: u8 = 4;
/// A claim's slots: always the player's inventory (UIBUILD_SLOTS_INVENTORY).
pub const SLOTS_INVENTORY: u8 = 1;
/// A claim's slots: inventory when its argument `arg` says so (UIBUILD_SLOTS_INVENTORY_ARG).
pub const SLOTS_INVENTORY_ARG: u8 = 2;
/// A claim's slots: AddBuildTask6's additionalinfo carries a non-empty paintmod ware ID (UIBUILD_SLOTS_TASK6_PAINT).
pub const SLOTS_TASK6_PAINT: u8 = 3;
/// U::Player default paint theme pointer offset (UIBUILD_PLAYER_PAINT).
pub const PLAYER_PAINT: usize = 0x6bb8;
/// The menu's answer at the capture: true (UIBUILD_PRED_TRUE).
pub const PRED_TRUE: u8 = 1;
/// The menu's answer at the capture: X4's own with the check-only flag set (UIBUILD_PRED_CHECK).
pub const PRED_CHECK: u8 = 2;
/// The menu's answer at the capture: a predicted build task token (UIBUILD_PRED_TOKEN).
pub const PRED_TOKEN: u8 = 3;
/// The menu's answer at the capture: 0; a later 'B' of the batch binds to it (UIBUILD_PRED_BIND).
pub const PRED_BIND: u8 = 4;
/// A predicted build task token's top bits: | batch sequence << 8 | record (UIBUILD_TOKEN).
pub const TOKEN: u64 = 0x5842_554c_4400_0000;
/// The arguments of a claimed call (UIBUILD_ARGS).
pub const ARGS: usize = 12;
/// The hidden struct's room a call returns by pointer (the decode's 'h': C's function-local `hidden[64]`).
pub const HIDDEN_BYTES: usize = 64;
/// The bytes of a component reference (ui_replay's UIREP_REF).
pub const REF_BYTES: usize = 12;

/// A weapon's setting in the stock UI's loadout (C's uibuild_wsetting), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WeaponSetting {
    /// The ammo macro's name (C text or NULL).
    pub ammo: Address,
    /// The weapon mode's name.
    pub mode: Address,
}
x4::plain_struct!(WeaponSetting { ammo, mode });

/// An equipment entry of the stock UI's loadout (C's uibuild_macro2), 48 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Macro2 {
    /// The macro's name.
    pub macro_name: Address,
    /// The upgrade type's name.
    pub kind: Address,
    /// The slot.
    pub slot: usize,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 7],
    /// The weapon's setting.
    pub setting: WeaponSetting,
}
x4::plain_struct!(Macro2 { macro_name, kind, slot, optional, pad, setting });

/// A group entry of the stock UI's loadout (C's uibuild_group2), 48 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Group2 {
    /// The macro's name.
    pub macro_name: Address,
    /// The group's path.
    pub path: Address,
    /// The group's name.
    pub group: Address,
    /// How many.
    pub count: u32,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 3],
    /// The weapons' setting.
    pub setting: WeaponSetting,
}
x4::plain_struct!(Group2 { macro_name, path, group, count, optional, pad, setting });

/// An ammo or unit entry (C's uibuild_ammo), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ammo {
    /// The macro's name.
    pub macro_name: Address,
    /// How many.
    pub amount: u32,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 3],
}
x4::plain_struct!(Ammo { macro_name, amount, optional, pad });

/// A software entry (C's uibuild_software), 8 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Software {
    /// The ware's name.
    pub ware: Address,
}
x4::plain_struct!(Software { ware });

/// The thruster (C's uibuild_vmacro), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VirtualMacro {
    /// The macro's name.
    pub macro_name: Address,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(VirtualMacro { macro_name, optional, pad });

/// A crew entry of the loadout (C's uibuild_crewdata), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CrewData {
    /// The role's name.
    pub role: Address,
    /// How many.
    pub count: u32,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 3],
}
x4::plain_struct!(CrewData { role, count, optional, pad });

/// One list of the loadout: its array and count (C's `T *x; uint32_t nx;`), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct List {
    /// The array.
    pub at: Address,
    /// Its count.
    pub count: u32,
    /// C's padding.
    pub pad: u32,
}
x4::plain_struct!(List { at, count, pad });

/// The stock UI's loadout (C's uibuild_loadout2, the ffi.cdef's UILoadout2), 184 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Loadout2 {
    /// Weapons, turrets, shields, engines (Macro2 lists).
    pub equipment: [List; 4],
    /// Turret groups, shield groups (Group2 lists).
    pub groups: [List; 2],
    /// Ammo, units (Ammo lists).
    pub stock: [List; 2],
    /// Software.
    pub software: List,
    /// The thruster.
    pub thruster: VirtualMacro,
    /// The crew's count.
    pub crew_count: u32,
    /// C's padding.
    pub pad: u32,
    /// The crew.
    pub crew: Address,
    /// Has crew experience.
    pub has_crew_experience: u8,
    /// C's padding.
    pub pad_end: [u8; 7],
}
x4::plain_struct!(Loadout2 {
    equipment,
    groups,
    stock,
    software,
    thruster,
    crew_count,
    pad,
    crew,
    has_crew_experience,
    pad_end
});

/// A crew transfer entry of a build task (C's uibuild_xfer2), 32 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Transfer2 {
    /// The role's name.
    pub role: Address,
    /// The person's seed.
    pub seed: u64,
    /// How many.
    pub amount: u32,
    /// C's padding.
    pub pad: u32,
    /// The price.
    pub price: i64,
}
x4::plain_struct!(Transfer2 { role, seed, amount, pad, price });

/// A blacklist or fight rule of a build task (C's uibuild_typeid), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TypeId {
    /// The ID.
    pub id: i32,
    /// C's padding.
    pub pad: u32,
    /// The type's name.
    pub kind: Address,
}
x4::plain_struct!(TypeId { id, pad, kind });

/// A build task's crew transfers (C's uibuild_xferinfo2): removed, added, transferred (Transfer2 lists), 48 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TransferInfo2 {
    /// Removed, added, transferred.
    pub lists: [List; 3],
}
x4::plain_struct!(TransferInfo2 { lists });

/// A build task's rules (C's uibuild_task6info): blacklists, fight rules (TypeId lists) and the paint, 40 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Task6Info {
    /// Blacklists, fight rules.
    pub lists: [List; 2],
    /// The paint's name.
    pub paint: Address,
}
x4::plain_struct!(Task6Info { lists, paint });

/// A person of a crew call (C's uibuild_actor), 24 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Actor {
    /// The entity's runtime ID.
    pub entity: u64,
    /// The controllable the person is on.
    pub person_controllable: u64,
    /// The person's seed.
    pub seed: u64,
}
x4::plain_struct!(Actor { entity, person_controllable, seed });

/// A crew transfer entry (C's uibuild_xfer), 24 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Transfer {
    /// The role's name.
    pub role: Address,
    /// The person's seed.
    pub seed: u64,
    /// How many.
    pub amount: u32,
    /// C's padding.
    pub pad: u32,
}
x4::plain_struct!(Transfer { role, seed, amount, pad });
