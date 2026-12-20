//! The record's version and limits, the entry flags, the stock UI's UILoadout layouts X4's converter reads and
//! writes, the decoded plan's entry and X4's function table (C's uicons_fns, tests put stand-ins in it).
use x4::data::{build_task, construction_entry, construction_sequence};
use x4::{Address, CText};

/// The record's version (ours): 2 is written, 1 is still read.
pub const PLAN_VERSION: u32 = 2;
/// The record's version 1 (still read: a record in flight at an upgrade).
pub const PLAN_V1: u32 = 1;
/// At most this many entries in a plan (ours).
pub const ENTRIES_MAX: usize = 200;
/// No entry: a predecessor index that is none (ours).
pub const NONE: u32 = 0xffff;
/// The fingerprint of no planned sequence ("NOPLAN01", ours).
pub const BASE_NONE: u64 = 0x4e4f_504c_414e_3031;
/// The fingerprint's FNV basis ("UICUCONS", ours).
pub const FNV_BASIS: u64 = 0x5549_4355_434f_4e53;
/// An entry flag in the record: fixed (ours).
pub const F_FIXED: u8 = 1;
/// An entry flag in the record: X4's second flag byte (ours).
pub const F_FLAG: u8 = 2;
/// An entry flag in the record: a bookmark (ours).
pub const F_BOOKMARK: u8 = 4;
/// An entry flag in the record: a loadout follows (ours).
pub const F_LOADOUT: u8 = 8;
/// The record's longest string (ui_build's UIBUILD_STRING_MAX).
pub const STRING_MAX: usize = 255;
/// The record's longest array (ui_build's UIBUILD_ARRAY_MAX).
pub const ARRAY_MAX: usize = 255;
/// The apply's arena for loadouts and their arrays, in bytes (C's uicons_arena).
pub const ARENA_BYTES: usize = 0x10000;
/// A scripted plan's longest text, NUL included (C's static text[2048]).
pub const SPEC_BYTES: usize = 2048;
/// The fields of a scripted plan's row.
pub const SPEC_FIELDS: usize = 7;
/// Room for ui_build's record writer (C's uibuild_writer on the stack; c_api checks its size).
pub const WRITER_BYTES: usize = 4096;
/// The words of an entry's transform (position, three rotation rows).
pub const TRANSFORM_WORDS: usize = 16;
/// The plot's size and centre words.
pub const PLOT_WORDS: usize = 6;
/// The loadout's nine lists (weapons, turrets, shields, engines, turret groups, shield groups, ammo, units,
/// software), in the order of X4's counts.
pub const LISTS: usize = 9;
/// A sequence entry's bytes in X4's layout.
pub const ENTRY_BYTES: usize = construction_entry::proposed::SIZE as usize;
/// A sequence's bytes in X4's layout.
pub const SEQUENCE_BYTES: usize = construction_sequence::proposed::SIZE as usize;
/// A BuildTask's bytes as X4's commit allocates them.
pub const TASK_BYTES: usize = build_task::proposed::SIZE as usize;
/// An MSVC std::string's size field (the C library's layout, not X4's).
pub const STRING_SIZE: usize = 0x10;
/// An MSVC std::string's capacity field.
pub const STRING_CAPACITY: usize = 0x18;
/// From this capacity on an MSVC std::string's text is behind a pointer.
pub const STRING_INLINE_CAPACITY: u64 = 16;

/// A name read from X4: the text and its NUL.
pub type Name = [u8; STRING_MAX + 1];

/// The stock UI's UILoadout macro entry (C's uicons_macro1), 32 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Macro1 {
    /// The macro's name (C text).
    pub macro_name: Address,
    /// The slot's type (C text).
    pub kind: Address,
    /// The slot.
    pub slot: usize,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(Macro1 { macro_name, kind, slot, optional, pad });

/// The stock UI's UILoadout group entry (C's uicons_group1), 32 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Group1 {
    /// The macro's name (C text).
    pub macro_name: Address,
    /// The group's path (C text).
    pub path: Address,
    /// The group (C text).
    pub group: Address,
    /// How many.
    pub count: u32,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 3],
}
x4::plain_struct!(Group1 { macro_name, path, group, count, optional, pad });

/// The stock UI's ammo entry (ui_build's uibuild_ammo), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Ammo {
    /// The macro's name (C text).
    pub macro_name: Address,
    /// How many.
    pub amount: u32,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 3],
}
x4::plain_struct!(Ammo { macro_name, amount, optional, pad });

/// One list of a UILoadout: its array and count (C's `T *x; uint32_t nx;`), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct List {
    /// The array (C's pointer).
    pub at: Address,
    /// Its entries.
    pub count: u32,
    /// C's padding.
    pub pad: [u8; 4],
}
x4::plain_struct!(List { at, count, pad });

/// A UILoadout's thruster (ui_build's uibuild_vmacro), 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VirtualMacro {
    /// The macro's name (C text).
    pub macro_name: Address,
    /// Optional.
    pub optional: u8,
    /// C's padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(VirtualMacro { macro_name, optional, pad });

/// The stock UI's UILoadout version 1 (C's uicons_loadout1), 160 bytes: nine lists, the thruster.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Loadout1 {
    /// The lists in LISTS' order.
    pub lists: [List; LISTS],
    /// The thruster.
    pub thruster: VirtualMacro,
}
x4::plain_struct!(Loadout1 { lists, thruster });
const _: () = assert!(size_of::<Loadout1>() == 160 && core::mem::offset_of!(Loadout1, thruster) == 144);

/// The counts of a UILoadout's lists (C's uicons_counts1), in LISTS' order.
pub type Counts1 = [u32; LISTS];

/// One entry of the decoded plan (C's uicons_entry): the record's fields and what the apply resolved.
#[derive(Clone, Copy)]
pub struct Entry {
    /// The construction ID (0: new, every client draws it).
    pub id: u64,
    /// The macro's name (the reader's text).
    pub macro_name: CText,
    /// The connection's name, NULL none.
    pub connection: CText,
    /// The predecessor's connection's name, NULL none.
    pub predecessor_connection: CText,
    /// The predecessor's index, NONE none.
    pub predecessor: u32,
    /// The transform's words.
    pub transform: [u32; TRANSFORM_WORDS],
    /// The record's F_* flags.
    pub flags: u8,
    /// The loadout in the arena, NULL none.
    pub loadout: Address,
    /// The macro found by name at the apply.
    pub macro_at: Address,
    /// The connection found by name, NULL none.
    pub connection_at: Address,
    /// The predecessor's connection found by name, NULL none.
    pub predecessor_connection_at: Address,
}

impl Entry {
    /// C's memset to 0.
    pub const EMPTY: Self = Self {
        id: 0,
        macro_name: CText::NULL,
        connection: CText::NULL,
        predecessor_connection: CText::NULL,
        predecessor: 0,
        transform: [0; TRANSFORM_WORDS],
        flags: 0,
        loadout: Address::NULL,
        macro_at: Address::NULL,
        connection_at: Address::NULL,
        predecessor_connection_at: Address::NULL,
    };
}

/// X4's functions this module calls (C's uicons_fns): bound at arming, stand-ins in the tests. A pointer argument
/// is an Address (C's pointer as a value).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Functions {
    /// Holomap ID -> U::HoloMap or NULL.
    pub holomap: Option<extern "C" fn(u64) -> Address>,
    /// MacroDB find: (db, {name, length}*, 0) -> U::Macro or NULL.
    pub find_macro: Option<extern "C" fn(Address, Address, u64) -> Address>,
    /// GetConstructionMapItemLoadoutCounts2(counts*, holomap, index, 0, 0).
    pub counts: Option<extern "C" fn(Address, u64, usize, u64, u64)>,
    /// GetConstructionMapItemLoadout2(loadout*, holomap, index, 0, 0).
    pub loadout: Option<extern "C" fn(Address, u64, usize, u64, u64)>,
    /// An upgrade plan is empty.
    pub upgrade_empty: Option<extern "C" fn(Address) -> u8>,
    /// Construct an empty upgrade plan.
    pub upgrade_init: Option<extern "C" fn(Address) -> Address>,
    /// Destroy an upgrade plan.
    pub upgrade_free: Option<extern "C" fn(Address)>,
    /// Fill an upgrade plan from a macro and a UILoadout.
    pub upgrade_from: Option<extern "C" fn(Address, Address, Address)>,
    /// The container's build context: (container, out*) -> out* or NULL.
    pub build_context: Option<extern "C" fn(Address, Address) -> Address>,
    /// SMem::Allocate(size, 0, 0, 0, alignment).
    pub allocate: Option<extern "C" fn(usize, u64, u64, u64, u32) -> Address>,
    /// U::BuildTask's constructor: (task, container*, parent*, faction, sequence, bookmark, 0) -> task.
    pub build_task: Option<extern "C" fn(Address, Address, Address, Address, Address, u32, u64) -> Address>,
}
