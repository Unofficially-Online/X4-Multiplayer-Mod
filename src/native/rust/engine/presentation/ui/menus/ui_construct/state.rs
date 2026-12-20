//! What UI construct keeps: X4's function table, the buffers X4's converter and commit read and write (their
//! addresses go to X4 only through c_api.rs), the decoded plan, the construction ID counter's window.
use core::ffi::c_int;

use x4::{Address, Cell};

use super::plan_v2::{CLASS_EMPTY, Class, LOADOUT_CLASSES, LOADOUT_KEYS};
use super::types::{
    ARENA_BYTES, ARRAY_MAX, Ammo, ENTRIES_MAX, ENTRY_BYTES, Entry, Functions, Group1, Macro1, PLOT_WORDS,
    SEQUENCE_BYTES, SPEC_BYTES, WRITER_BYTES,
};

/// Bytes X4 reads or writes through their address, 16-byte aligned as C's `__attribute__((aligned(16)))`.
#[repr(C, align(16))]
pub struct Block<const N: usize>(pub Cell<[u8; N]>);

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions (C's uicons_fn): bound at arming on the UI thread; tests put stand-ins.
    pub functions: Cell<Functions>,
    /// The capture's macro arrays (weapons, turrets, shields, engines), handed to X4's converter: UI thread.
    pub capture_macros: Cell<[[Macro1; ARRAY_MAX]; 4]>,
    /// The capture's group arrays (turret groups, shield groups): UI thread.
    pub capture_groups: Cell<[[Group1; ARRAY_MAX]; 2]>,
    /// The capture's ammo and unit arrays: UI thread.
    pub capture_ammo: Cell<[[Ammo; ARRAY_MAX]; 2]>,
    /// The capture's software array (one text pointer each): UI thread.
    pub capture_software: Cell<[Address; ARRAY_MAX]>,
    /// The apply's arena: loadouts and their arrays for X4's converter (frame thread).
    pub arena: Block<ARENA_BYTES>,
    /// The arena's bytes in use (frame thread).
    pub arena_used: Cell<u32>,
    /// The decoded plan's base fingerprint (frame thread).
    pub plan_base: Cell<u64>,
    /// The decoded plan's plot words.
    pub plan_plot: Cell<[u32; PLOT_WORDS]>,
    /// The decoded plan's current bookmark.
    pub plan_bookmark: Cell<u32>,
    /// The decoded plan's sequence flag.
    pub plan_sequence_flag: Cell<u8>,
    /// The decoded plan's entries (the record's count, at most ENTRIES_MAX when it decoded).
    pub plan_count: Cell<u32>,
    /// The decoded plan's entries.
    pub plan_entries: Cell<[Entry; ENTRIES_MAX]>,
    /// The source sequence's entries in X4's layout, handed to X4's commit (frame thread).
    pub source: Block<{ ENTRY_BYTES * ENTRIES_MAX }>,
    /// The source entries' addresses: the sequence's entry vector.
    pub source_entries: Cell<[Address; ENTRIES_MAX]>,
    /// The bookmarked entries' indexes: the sequence's bookmark vector.
    pub source_bookmarks: Cell<[u64; ENTRIES_MAX]>,
    /// The source sequence in X4's layout.
    pub sequence: Block<SEQUENCE_BYTES>,
    /// A scripted plan's text, split in place (C's static text in uicons_spec_out): UI thread.
    pub spec_text: Block<SPEC_BYTES>,
    /// ui_build's record writer for a scripted plan (C's stack writer): UI thread.
    pub script_writer: Block<WRITER_BYTES>,
    /// A version 2 record's distinct loadouts being written (C's uicons_v2_out): UI thread.
    pub loadout_classes: Cell<[Class; LOADOUT_CLASSES]>,
    /// Their keys' bytes.
    pub loadout_keys: Cell<[u8; LOADOUT_KEYS]>,
    /// The construction ID counter's window is open (UI thread, at a UI move and the probe's frame).
    pub ids_window: Cell<c_int>,
    /// The counter's canonical value at the window's start.
    pub ids_canonical: Cell<u64>,
}

/// The module's state.
pub static STATE: State = State {
    functions: Cell::new(Functions {
        holomap: None,
        find_macro: None,
        counts: None,
        loadout: None,
        upgrade_empty: None,
        upgrade_init: None,
        upgrade_free: None,
        upgrade_from: None,
        build_context: None,
        allocate: None,
        build_task: None,
    }),
    capture_macros: Cell::new([[MACRO_EMPTY; ARRAY_MAX]; 4]),
    capture_groups: Cell::new([[GROUP_EMPTY; ARRAY_MAX]; 2]),
    capture_ammo: Cell::new([[AMMO_EMPTY; ARRAY_MAX]; 2]),
    capture_software: Cell::new([Address::NULL; ARRAY_MAX]),
    arena: Block(Cell::new([0; ARENA_BYTES])),
    arena_used: Cell::new(0),
    plan_base: Cell::new(0),
    plan_plot: Cell::new([0; PLOT_WORDS]),
    plan_bookmark: Cell::new(0),
    plan_sequence_flag: Cell::new(0),
    plan_count: Cell::new(0),
    plan_entries: Cell::new([Entry::EMPTY; ENTRIES_MAX]),
    source: Block(Cell::new([0; ENTRY_BYTES * ENTRIES_MAX])),
    source_entries: Cell::new([Address::NULL; ENTRIES_MAX]),
    source_bookmarks: Cell::new([0; ENTRIES_MAX]),
    sequence: Block(Cell::new([0; SEQUENCE_BYTES])),
    spec_text: Block(Cell::new([0; SPEC_BYTES])),
    script_writer: Block(Cell::new([0; WRITER_BYTES])),
    loadout_classes: Cell::new([CLASS_EMPTY; LOADOUT_CLASSES]),
    loadout_keys: Cell::new([0; LOADOUT_KEYS]),
    ids_window: Cell::new(0),
    ids_canonical: Cell::new(0),
};

/// A zeroed macro entry.
pub const MACRO_EMPTY: Macro1 =
    Macro1 { macro_name: Address::NULL, kind: Address::NULL, slot: 0, optional: 0, pad: [0; 7] };
/// A zeroed group entry.
pub const GROUP_EMPTY: Group1 = Group1 {
    macro_name: Address::NULL,
    path: Address::NULL,
    group: Address::NULL,
    count: 0,
    optional: 0,
    pad: [0; 3],
};
/// A zeroed ammo entry.
pub const AMMO_EMPTY: Ammo = Ammo { macro_name: Address::NULL, amount: 0, optional: 0, pad: [0; 3] };
