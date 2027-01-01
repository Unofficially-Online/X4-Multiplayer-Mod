//! The world created module's records, limits and the ID's layout (C's world_created/types.h).
use x4::Cell;

/// Bit 63: an ID made here (C's CREATED_BIT).
pub const CREATED_BIT: u64 = 0x8000_0000_0000_0000;
/// The parent of an object whose parent cannot be named (C's CREATED_ORPHAN).
pub const ORPHAN: u64 = 1;
/// Where the tick starts inside an ID (C's CREATED_TICK_SHIFT).
pub const TICK_SHIFT: u32 = 40;
/// The last tick an ID can carry (C's CREATED_TICK_LIMIT).
pub const TICK_LIMIT: u64 = 0x7f_ffff;
/// The step in the ID of what has its ID from the place it is made out of (`live_find::by_place`), and of what hangs on it: no
/// step of a session, for each PC makes it in one of its own.
pub const PLACE_TICK: u64 = TICK_LIMIT;
/// The hash bits of an ID (C's CREATED_HASH_MASK).
pub const HASH_MASK: u64 = 0xff_ffff_ffff;
/// Notes a frame's list holds at first and grows by, and the new Components one frame may keep (C's CREATED_PENDING).
pub const PENDING: usize = 262_144;
/// Notes a frame's list grows to at most: the address range reserved for it (C's CREATED_NOTES).
pub const NOTES: usize = 1 << 24;
/// Live identities at most (C's CREATED_LIVE).
pub const LIVE: usize = 524_288;
/// Slots of each live index, twice the live table (C's CREATED_INDEX).
pub const INDEX: usize = LIVE * 2;
/// Slots of each per-frame map (C's CREATED_BATCH_MAP).
pub const BATCH_MAP: usize = PENDING * 2;
/// Rows the ring keeps (C's CREATED_LOG).
pub const LOG: usize = 65_536;
/// Salts tried before a collision stops the gate (C's CREATED_SALTS).
pub const SALTS: u32 = 16;
/// The seed domain, the text "X4LCREAT" (C's CREATED_DOMAIN).
pub const DOMAIN: u64 = 0x5834_4c43_5245_4154;
/// Entries of the class cache (C's CREATED_CLASS_CACHE).
pub const CLASS_CACHE: usize = 1024;
/// The stop reason of a failure (C's CREATED_STOP_REASON).
pub const STOP_REASON: u32 = 96;
/// The load's notes at most (C's CREATED_LOAD_NOTES).
pub const LOAD_NOTES: usize = 1 << 23;
/// The load's chosen notes at most: the resolve's batch arrays hold this many (C's CREATED_LOAD_MAX).
pub const LOAD_MAX: u64 = PENDING as u64;
/// Threads the seal tells apart (C's CREATED_LOAD_THREADS).
pub const LOAD_THREADS: usize = 16;
/// Notes the load stacks diagnostic keeps (C's CREATED_LOAD_STACKS).
pub const LOAD_STACKS: usize = 65_536;
/// Frames of one load stack (C's CREATED_LOAD_FRAMES).
pub const LOAD_FRAMES: usize = 28;
/// The live objects the sweep looks up at once (C's CREATED_SWEEP_BATCH).
pub const SWEEP_BATCH: usize = 16;
/// The universe ID map's find mode every lookup here passes (C's literal 4).
pub const FIND_MODE: u32 = 4;
/// The class word of a Component (C's world_class_has(words, 22)).
pub const COMPONENT_CLASS: u32 = 22;
/// The thunk page's offset of AssignNewID's slot (C's CREATED_THUNK).
pub const CREATED_SLOT_OFFSET: u32 = 448;
/// The slot's dispatch jump, where X4's entry jumps (C's `thunk + CREATED_THUNK + 32`).
pub const DISPATCH_OFFSET: usize = 32;
/// The first eight bytes of AssignNewID as X4 ships them (C's `native` in created_arm).
pub const ENTRY_WORD: [u8; 8] = [0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x74];
/// The jump opcode the patched entry word starts with (`e9 rel32`).
pub const JUMP_OPCODE: u8 = 0xe9;
/// The length of the jump the displacement counts from.
pub const JUMP_LENGTH: usize = 5;
/// The FNV-1a offset basis (the macro hash and the digest start here).
pub const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// The FNV-1a prime.
pub const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// The per-frame maps' key scramble (C's 0x9e3779b97f4a7c15).
pub const MAP_SCRAMBLE: u64 = 0x9e37_79b9_7f4a_7c15;
/// A macro name's bytes at most, the NUL included (C's `char name[96]`).
pub const MACRO_NAME: usize = 96;
/// A short string's capacity: from 16 on an MSVC string holds a pointer (C's `capacity >= 16`).
pub const SHORT_STRING: u64 = 16;

/// The thread a creation came from (C's CREATED_MOVEWORKER).
pub const THREAD_MOVEWORKER: u32 = 0;
/// The main thread (C's CREATED_MAIN).
pub const THREAD_MAIN: u32 = 1;
/// Any other thread (C's CREATED_OTHER).
pub const THREAD_OTHER: u32 = 2;

/// A Component (C's CREATED_KIND_COMPONENT).
pub const KIND_COMPONENT: u32 = 1;
/// A Component of an excluded class (C's CREATED_KIND_EXCLUDED).
pub const KIND_EXCLUDED: u32 = 2;
/// Anything else (C's CREATED_KIND_OTHER).
pub const KIND_OTHER: u32 = 3;

/// A row of an assignment (C's CREATED_ROW_ASSIGN).
pub const ROW_ASSIGN: u32 = 1;
/// A row of a retired identity (C's CREATED_ROW_RETIRE).
pub const ROW_RETIRE: u32 = 2;
/// A row of a creation off the MoveWorker (C's CREATED_ROW_FOREIGN).
pub const ROW_FOREIGN: u32 = 3;

/// A macro was named (C's created_macro answer 1).
pub const MACRO_NAMED: i32 = 1;
/// The object has no macro (answer 0).
pub const MACRO_NONE: i32 = 0;
/// The macro could not be read (answer -1).
pub const MACRO_UNREADABLE: i32 = -1;
/// The hash of no macro.
pub const MACRO_HASH_NONE: u64 = 0;
/// The hash of an unreadable macro.
pub const MACRO_HASH_UNREADABLE: u64 = 1;

/// One note of a creation (C's created_note_t), written field by field (the load's notes lock-free).
#[repr(C)]
pub struct Note {
    /// The object's runtime ID; the load's writer stores it last (0: not finished).
    pub runtime: Cell<u64>,
    /// THREAD_* for a frame's note, the thread ID for a load note.
    pub thread: Cell<u32>,
    /// The seal's mark: the note's thread position + 1.
    pub reserved: Cell<u32>,
}
x4::cell_struct!(Note { runtime, thread, reserved });

/// One live identity (C's created_live_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Live {
    /// The object's runtime ID.
    pub runtime: u64,
    /// Its created ID.
    pub created: u64,
    /// The tick it was assigned in.
    pub tick: u32,
    /// 1 once a world capture took its row.
    pub captured: u32,
}
x4::plain_struct!(Live { runtime, created, tick, captured });

/// A creation this frame may name (C's created_candidate_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Candidate {
    /// The object's runtime ID.
    pub runtime: u64,
    /// The parent's runtime ID (0 none, u64::MAX unreadable).
    pub parent_runtime: u64,
    /// The ID it got.
    pub created: u64,
    /// The macro's hash.
    pub r#macro: u64,
    /// The name hash of the parent connection it hangs on (0 none).
    pub slot: u64,
    /// The object's address (for its row).
    pub object: usize,
    /// The vtable's RVA (C's CREATED_TYPE_OF).
    pub r#type: u32,
    /// 1 once named.
    pub assigned: u32,
}
x4::plain_struct!(Candidate { runtime, parent_runtime, created, r#macro, slot, object, r#type, assigned });

/// A slot of a per-frame map, valid for one stamp (C's created_slot_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MapSlot {
    /// The key.
    pub key: u64,
    /// The value (a candidate's position or an ordinal count).
    pub value: u32,
    /// The frame's stamp the slot belongs to.
    pub stamp: u32,
}
x4::plain_struct!(MapSlot { key, value, stamp });

/// One row of the ring (C's created_row_t), written whole.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RowRecord {
    /// The ID (0 for a foreign row).
    pub id: u64,
    /// The parent's ID.
    pub parent: u64,
    /// The runtime ID of what got the ID, its generation too (0 in any other row).
    pub number: u64,
    /// ROW_*.
    pub kind: u32,
    /// The tick.
    pub tick: u32,
    /// The vtable's RVA.
    pub r#type: u32,
    /// The ordinal.
    pub ordinal: u32,
    /// THREAD_*.
    pub thread: u32,
    /// The macro's name ("?" unreadable, empty none).
    pub r#macro: [u8; MACRO_NAME],
    /// The struct's tail padding, zero.
    pub pad: [u8; 4],
}
x4::plain_struct!(RowRecord { id, parent, number, kind, tick, r#type, ordinal, thread, r#macro, pad });

/// A class cache entry (C's created_class_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClassEntry {
    /// The vtable (0: empty).
    pub vtable: usize,
    /// KIND_*.
    pub kind: u32,
    /// The struct's tail padding.
    pub pad: [u8; 4],
}
x4::plain_struct!(ClassEntry { vtable, kind, pad });

impl ClassEntry {
    /// An empty entry.
    pub const EMPTY: ClassEntry = ClassEntry { vtable: 0, kind: 0, pad: [0; 4] };
}

/// One load note's call stack (C's created_load_stack_t), written field by field, the runtime ID last.
#[repr(C)]
pub struct LoadStack {
    /// The note's runtime ID (0: not finished).
    pub runtime: Cell<u64>,
    /// Frames captured.
    pub n: Cell<u32>,
    /// The thread ID.
    pub thread: Cell<u32>,
    /// The frames' addresses.
    pub frame: Cell<[u64; LOAD_FRAMES]>,
}
x4::cell_struct!(LoadStack { runtime, n, thread, frame });

/// Created objects occupy the same rows as saved objects in the census.
pub use crate::session::world_hash::Item as CaptureItem;
