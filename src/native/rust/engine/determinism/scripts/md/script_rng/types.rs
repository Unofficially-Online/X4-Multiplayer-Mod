//! The script RNG's constants and records: identities, the callers' frames, ordinals, names, census rows, tallies
//! and the UI thread's caches (C's determinism/scripts/md/script_rng/types.h).
use core::ffi::c_char;

use x4::c::Opaque;
use x4::{Address, Cell};

/// Key domain of keyed scopes ("X4LSCRPT"); the source is added to it.
pub const DOMAIN: u64 = 0x5834_4c53_4352_5054;
/// The script hash every MD owner's stream starts from ("MD_CUES1").
pub const MD_SCRIPT: u64 = 0x4d44_5f43_5545_5331;
/// Deepest nesting of scopes; an entry below it fails.
pub const DEPTH_LIMIT: u32 = 256;
/// Per-tick ordinal slots (a power of two).
pub const ORDINAL_SLOTS: usize = 262_144;
/// Slots an ordinal or a name looks at before it gives up.
pub const PROBES: usize = 128;
/// Cached MD names (static cue and MD script).
pub const NAME_SLOTS: usize = 4096;
/// Census rows kept (boot phase 2 alone keys about 12,300 scopes).
pub const RING_ROWS: usize = 32_768;
/// Generator steps script_rng_steps tries before it gives up.
pub const STEP_LIMIT: u32 = 4096;
/// Cached AI context identities (a power of two; 2-way set-associative).
pub const AI_CACHE_SLOTS: usize = 16_384;
/// Ways per set in the AI identity cache.
pub const AI_CACHE_WAYS: usize = 2;
/// Sets in the 2-way AI identity cache (8192 sets * 2 ways * 48 B = 768 KB).
pub const AI_CACHE_SETS: usize = AI_CACHE_SLOTS / AI_CACHE_WAYS;
/// Ways per set in the compact script-name cache.
pub const SCRIPT_NAME_WAYS: usize = 2;
/// Sets in the 2-way script-name cache (256 sets * 2 ways = 512 entries, ~56 KB).
pub const SCRIPT_NAME_SETS: usize = 256;
/// Sentinel generation for resolved KEY_CREATED entries: valid until flush_caches().
pub const GEN_CREATED: u64 = u64::MAX;
/// Cached runtime -> saved ID answers (a power of two).
pub const SAVED_CACHE_SLOTS: usize = 4096;
/// The owner of a scope keyed by option 2 ("\x7fUNMAPPD": above every saved ID, bit 63 clear).
pub const UNMAPPED_OWNER: u64 = 0x7f55_4e4d_4150_5044;
/// The same where not every PC runs the script: numbered apart, with dice of its own (`sector_owner::no_name_yet`; "\x7fUNMAPPE").
pub const UNMAPPED_APART: u64 = 0x7f55_4e4d_4150_5045;
/// Key domain of the census join keys of unkeyed rows ("X4LSUNKY").
pub const UNKEYED_DOMAIN: u64 = 0x5834_4c53_554e_4b59;
/// Longest exec program (8-byte steps) and largest program counter a scope accepts.
pub const PROGRAM_LIMIT: u64 = 1_048_576;
/// Bytes of an AI script's name header compared by the cache.
pub const HEADER_BYTES: usize = 32;
/// Bytes of a name in identities, frames and rows.
pub const NAME_BYTES: usize = 64;
/// Bytes of the AI script name ai_script_with writes.
pub const AI_NAME_TEXT: usize = 96;
/// The cue path text buffer (C's CUE_PATH_TEXT, cue_name.h).
pub const CUE_PATH_TEXT: usize = 1024;
/// The prefix of the static cues of X4's Guidance script.
pub const GUIDANCE_PREFIX: &[u8; 9] = b"Guidance.";

/// Mode: build scopes and keys without writing the word (C's SCRIPT_RNG_OBSERVE).
pub const MODE_OBSERVE: i32 = 0;
/// Mode: write the key into the word (C's SCRIPT_RNG_KEY).
pub const MODE_KEY: i32 = 1;

/// Owner kind and mask bit: an AI script context (C's SCRIPT_RNG_AI).
pub const KIND_AI: u32 = 1;
/// Owner kind and mask bit: an MD cue (C's SCRIPT_RNG_MD).
pub const KIND_MD: u32 = 2;
/// Mask bit: key boot phase 2 too (C's SCRIPT_RNG_BOOT).
pub const MASK_BOOT: u32 = 4;

/// Entry source: an exec state's run (C's SR_EXEC).
pub const SOURCE_EXEC: u32 = 1;
/// Entry source: an interrupt range (C's SR_RANGE).
pub const SOURCE_RANGE: u32 = 2;
/// Entry source: an AI script event (C's SR_EVENT).
pub const SOURCE_EVENT: u32 = 3;
/// Entry source: a call-stack context's event (C's SR_STACK).
pub const SOURCE_STACK: u32 = 4;
/// Entry source: an MD cue's event; every source from here on is MD (C's SR_CUE).
pub const SOURCE_CUE: u32 = 5;
/// Number of entry sources, one past the last (C's SR_SOURCES).
pub const SOURCES: u32 = 9;

/// Frame state: an outermost keyed scope (C's SR_OUTER).
pub const STATE_OUTER: u32 = 1;
/// Frame state: a keyed scope inside another owner's (C's SR_CHILD).
pub const STATE_CHILD: u32 = 2;
/// Frame state: the same owner again, its stream continues (C's SR_SAME).
pub const STATE_SAME: u32 = 3;
/// Frame state: unkeyed inside a keyed owner (C's SR_NESTED_UNKEYED).
pub const STATE_NESTED_UNKEYED: u32 = 4;
/// Frame state: unkeyed outermost scope (C's SR_UNKEYED).
pub const STATE_UNKEYED: u32 = 5;

/// Reason: identified (C's SR_OK).
pub const WHY_OK: u32 = 0;
/// Reason: a read failed (C's SR_UNREADABLE).
pub const WHY_UNREADABLE: u32 = 1;
/// Reason: the owner has no portable ID (C's SR_UNMAPPED).
pub const WHY_UNMAPPED: u32 = 2;
/// Reason: the script or cue has no name (C's SR_UNNAMED).
pub const WHY_UNNAMED: u32 = 3;
/// Reason: not an object of the expected class (C's SR_FOREIGN).
pub const WHY_FOREIGN: u32 = 4;
/// Reason: the kind is masked off (C's SR_MASKED).
pub const WHY_MASKED: u32 = 5;
/// Number of reasons; also the reason of a full ordinal table (C's SR_REASONS).
pub const WHY_TABLE_FULL: u32 = 6;

/// Option 1: rows of natural (unkeyed outermost) scopes too.
pub const OPTION_NATURAL: u32 = 1;
/// Option 2: AI owners without a portable ID keyed by rank.
pub const OPTION_UNMAPPED: u32 = 2;
/// Option 4: rows of nested scopes, positions and range bounds.
pub const OPTION_TRACE: u32 = 4;

/// The world identity class of a saved ID (C's WORLD_KEY_SAVED).
pub const KEY_SAVED: u32 = 0;
/// The world identity class of a created ID (C's WORLD_KEY_CREATED).
pub const KEY_CREATED: u32 = 1;
/// The world identity class of an unmapped runtime ID (C's WORLD_KEY_NONE).
pub const KEY_NONE: u32 = 2;

/// What the hook hands over at a script entry: the source, X4's object, the range's program and bounds.
pub struct Entry {
    /// SOURCE_*.
    pub source: u32,
    /// The exec state, context or cue X4 runs.
    pub object: Address,
    /// The range's program vector (range entries).
    pub program: Address,
    /// The range's first bound.
    pub begin: u64,
    /// The range's second bound.
    pub end: u64,
    /// The range's mode.
    pub mode: u32,
}

/// Who owns a scope (C's script_rng_identity): written by the entering thread into its own frame.
#[repr(C)]
pub struct Identity {
    /// The portable owner: a saved or created ID (AI) or the cue path's key (MD); 0 unmapped.
    pub owner: Cell<u64>,
    /// The script's name hash (AI) or MD_SCRIPT.
    pub script: Cell<u64>,
    /// The exec program's length in steps (exec and range sources).
    pub program: Cell<u64>,
    /// The entry's detail: program counter, range bounds or the event's keyword and parameter.
    pub detail: Cell<u64>,
    /// The stream of (script, source, kind, program).
    pub stream: Cell<u64>,
    /// The process-local owner object: an AI context or a cue (decides nesting only, never a key input).
    pub local: Cell<usize>,
    /// KIND_AI or KIND_MD.
    pub kind: Cell<u32>,
    /// 1 when the cue is an instance of its static cue.
    pub instance: Cell<u32>,
    /// 1 when the owner is a created ID.
    pub created: Cell<u32>,
    /// The script or cue path name, NUL-ended.
    pub name: Cell<[c_char; NAME_BYTES]>,
    /// C's padding after the name (zeroed where C zeroes the frame).
    pub pad: Cell<u32>,
}
x4::cell_struct!(Identity {
    owner,
    script,
    program,
    detail,
    stream,
    local,
    kind,
    instance,
    created,
    name,
    pad
});

impl Identity {
    /// An empty identity of the owner at `local`.
    pub fn of_local(local: usize) -> Self {
        Self {
            owner: Cell::new(0),
            script: Cell::new(0),
            program: Cell::new(0),
            detail: Cell::new(0),
            stream: Cell::new(0),
            local: Cell::new(local),
            kind: Cell::new(0),
            instance: Cell::new(0),
            created: Cell::new(0),
            name: Cell::new([0; NAME_BYTES]),
            pad: Cell::new(0),
        }
    }

    /// C's memset of the identity to zero, field by field.
    pub fn clear(&self) {
        self.owner.set(0);
        self.script.set(0);
        self.program.set(0);
        self.detail.set(0);
        self.stream.set(0);
        self.local.set(0);
        self.kind.set(0);
        self.instance.set(0);
        self.created.set(0);
        self.name.set([0; NAME_BYTES]);
        self.pad.set(0);
    }
}

/// One scope (C's script_rng_frame): a record on the entering caller's stack, linked to its parent; the thread's
/// open frame is script_rng_current, which C neighbours read.
#[repr(C)]
pub struct Frame {
    /// The enclosing frame (C's `script_rng_frame *`); NULL for the outermost.
    pub parent: Cell<Opaque>,
    /// The keyed frame whose stream this one runs in, itself when keyed; NULL unkeyed outermost.
    pub owner: Cell<Opaque>,
    /// The gate's tick at entry.
    pub tick: Cell<u64>,
    /// The scope's key (keyed scopes; option 1's join key for natural rows).
    pub key: Cell<u64>,
    /// The owner scope's key for a child.
    pub parent_key: Cell<u64>,
    /// The caller's word, restored at leave.
    pub saved: Cell<u64>,
    /// The word the scope starts on.
    pub seed: Cell<u64>,
    /// The per-tick ordinal of (owner, stream, detail).
    pub ordinal: Cell<u64>,
    /// Who owns the scope.
    pub id: Identity,
    /// The entry source (SOURCE_*).
    pub source: Cell<u32>,
    /// STATE_*.
    pub state: Cell<u32>,
    /// Nesting depth, 1 for the outermost.
    pub depth: Cell<u32>,
    /// 1 when the scope wrote its key into the word.
    pub seeded: Cell<u32>,
    /// WHY_* of an unkeyed scope, or WHY_UNMAPPED of option 2.
    pub why: Cell<u32>,
    /// C's padding before exec (zeroed where C zeroes the frame).
    pub pad: Cell<u32>,
    /// The exec state of an exec or range entry (option 4).
    pub exec: Cell<usize>,
    /// The program counter at entry (option 4).
    pub pc_begin: Cell<u64>,
    /// The program counter at leave (option 4).
    pub pc_end: Cell<u64>,
    /// The range's first bound (option 4).
    pub range_begin: Cell<u64>,
    /// The range's second bound (option 4).
    pub range_end: Cell<u64>,
    /// The mission owners' slot whose scope this frame entered (players/missions/mission_owners.h).
    pub mpp_slot: Cell<u32>,
    /// C's padding at the end (zeroed where C zeroes the frame).
    pub pad_end: Cell<u32>,
}
x4::cell_struct!(Frame {
    parent,
    owner,
    tick,
    key,
    parent_key,
    saved,
    seed,
    ordinal,
    id,
    source,
    state,
    depth,
    seeded,
    why,
    pad,
    exec,
    pc_begin,
    pc_end,
    range_begin,
    range_end,
    mpp_slot,
    pad_end
});

impl Frame {
    /// C's memset of the frame to zero, field by field in C's order.
    pub fn clear(&self) {
        self.parent.set(Opaque::NULL);
        self.owner.set(Opaque::NULL);
        self.tick.set(0);
        self.key.set(0);
        self.parent_key.set(0);
        self.saved.set(0);
        self.seed.set(0);
        self.ordinal.set(0);
        self.id.clear();
        self.source.set(0);
        self.state.set(0);
        self.depth.set(0);
        self.seeded.set(0);
        self.why.set(0);
        self.pad.set(0);
        self.exec.set(0);
        self.pc_begin.set(0);
        self.pc_end.set(0);
        self.range_begin.set(0);
        self.range_end.set(0);
        self.mpp_slot.set(0);
        self.pad_end.set(0);
    }

    /// Initialize only fields read on the fast path; skip zeroing the 64-byte `name` array unless census rows
    /// or a watch observer are active. When `need_trace_zero` is set (`draw_ring`), also zero the four trace
    /// fields copied by `count_row`. Always NUL-terminates `id.name[0]`.
    #[inline]
    pub fn init_fast(&self, need_full: bool, need_trace_zero: bool) {
        if need_full {
            self.clear();
            return;
        }
        self.owner.set(Opaque::NULL);
        self.key.set(0);
        self.parent_key.set(0);
        self.ordinal.set(0);
        self.id.owner.set(0);
        self.id.script.set(0);
        self.id.program.set(0);
        self.id.detail.set(0);
        self.id.stream.set(0);
        self.id.local.set(0);
        self.id.kind.set(0);
        self.id.instance.set(0);
        self.id.created.set(0);
        self.id.name.set_at(0, 0);
        self.state.set(0);
        self.seeded.set(0);
        self.why.set(0);
        self.exec.set(0);
        self.mpp_slot.set(0);
        if need_trace_zero {
            self.pc_begin.set(0);
            self.pc_end.set(0);
            self.range_begin.set(0);
            self.range_end.set(0);
        }
    }
}

/// One per-tick ordinal slot (C's script_rng_slot); UI thread.
#[repr(C)]
pub struct OrdinalSlot {
    /// The owner counted.
    pub owner: Cell<u64>,
    /// The stream mixed with the detail.
    pub stream: Cell<u64>,
    /// Scopes of this (owner, stream) this tick.
    pub count: Cell<u32>,
    /// The table epoch the slot belongs to; another epoch is empty.
    pub epoch: Cell<u32>,
}
x4::cell_struct!(OrdinalSlot { owner, stream, count, epoch });

impl OrdinalSlot {
    /// An empty slot.
    pub const fn new() -> Self {
        Self { owner: Cell::new(0), stream: Cell::new(0), count: Cell::new(0), epoch: Cell::new(0) }
    }
}

/// One cached MD name (C's script_rng_name); UI thread.
#[repr(C)]
pub struct CueName {
    /// The static cue; 0 for an empty slot.
    pub definition: Cell<usize>,
    /// Its MD script.
    pub module: Cell<usize>,
    /// The path's key.
    pub hash: Cell<u64>,
    /// The path, NUL-ended.
    pub name: Cell<[c_char; NAME_BYTES]>,
}
x4::cell_struct!(CueName { definition, module, hash, name });

impl CueName {
    /// An empty slot.
    pub const fn new() -> Self {
        Self {
            definition: Cell::new(0),
            module: Cell::new(0),
            hash: Cell::new(0),
            name: Cell::new([0; NAME_BYTES]),
        }
    }
}

/// One census row (C's script_rng_row_t); written by the UI thread, read by the probe.
#[repr(C)]
pub struct RingRow {
    /// The scope's tick.
    pub tick: Cell<u64>,
    /// Its owner.
    pub owner: Cell<u64>,
    /// Its stream.
    pub stream: Cell<u64>,
    /// Its detail.
    pub detail: Cell<u64>,
    /// Its ordinal.
    pub ordinal: Cell<u64>,
    /// Its key.
    pub key: Cell<u64>,
    /// The owner scope's key.
    pub parent: Cell<u64>,
    /// The word it started on.
    pub seed: Cell<u64>,
    /// The word at leave.
    pub exit: Cell<u64>,
    /// The caller's word.
    pub caller: Cell<u64>,
    /// Generator steps from seed to exit; u32::MAX unknown.
    pub draws: Cell<u32>,
    /// Nesting depth.
    pub depth: Cell<u32>,
    /// Entry source.
    pub source: Cell<u8>,
    /// Frame state.
    pub state: Cell<u8>,
    /// Owner kind.
    pub kind: Cell<u8>,
    /// 1 for a cue instance.
    pub instance: Cell<u8>,
    /// 1 when seeded.
    pub seeded: Cell<u8>,
    /// Reason.
    pub why: Cell<u8>,
    /// Owner name.
    pub name: Cell<[c_char; NAME_BYTES]>,
    /// Program counter at entry (option 4).
    pub pc_begin: Cell<u64>,
    /// Program counter at leave (option 4).
    pub pc_end: Cell<u64>,
    /// Range's first bound (option 4).
    pub range_begin: Cell<u64>,
    /// Range's second bound (option 4).
    pub range_end: Cell<u64>,
}
x4::cell_struct!(RingRow {
    tick,
    owner,
    stream,
    detail,
    ordinal,
    key,
    parent,
    seed,
    exit,
    caller,
    draws,
    depth,
    source,
    state,
    kind,
    instance,
    seeded,
    why,
    name,
    pc_begin,
    pc_end,
    range_begin,
    range_end
});

impl RingRow {
    /// An empty row.
    pub const fn new() -> Self {
        Self {
            tick: Cell::new(0),
            owner: Cell::new(0),
            stream: Cell::new(0),
            detail: Cell::new(0),
            ordinal: Cell::new(0),
            key: Cell::new(0),
            parent: Cell::new(0),
            seed: Cell::new(0),
            exit: Cell::new(0),
            caller: Cell::new(0),
            draws: Cell::new(0),
            depth: Cell::new(0),
            source: Cell::new(0),
            state: Cell::new(0),
            kind: Cell::new(0),
            instance: Cell::new(0),
            seeded: Cell::new(0),
            why: Cell::new(0),
            name: Cell::new([0; NAME_BYTES]),
            pc_begin: Cell::new(0),
            pc_end: Cell::new(0),
            range_begin: Cell::new(0),
            range_end: Cell::new(0),
        }
    }
}

/// One tick's tallies (C's script_rng_tally): cell-structured so hot entries update individual
/// fields in place without 128-byte load/store copies.
#[repr(C)]
pub struct Tally {
    /// The tick tallied.
    pub tick: Cell<u64>,
    /// Known generator steps of its keyed scopes.
    pub draws: Cell<u64>,
    /// Sum of the mixed keys.
    pub keyset: Cell<u64>,
    /// Sum of the mixed (key, draws) pairs.
    pub drawset: Cell<u64>,
    /// TSC ticks spent in our scope code.
    pub self_ticks: Cell<u64>,
    /// Mixed keys of outermost AI wakes only.
    pub exec_keyset: Cell<u64>,
    /// The boot phase tallied.
    pub phase: Cell<u32>,
    /// 1 once the tally is open.
    pub open: Cell<u32>,
    /// Scopes entered.
    pub entries: Cell<u32>,
    /// Keyed outermost scopes.
    pub outer: Cell<u32>,
    /// Keyed child scopes.
    pub child: Cell<u32>,
    /// Unkeyed outermost scopes (masked kinds excluded).
    pub unkeyed: Cell<u32>,
    /// Keyed scopes whose steps were unknown.
    pub unknown: Cell<u32>,
    /// Outermost AI wakes on this step.
    pub exec_outer: Cell<u32>,
    /// Entry counts by source, including unkeyed scopes.
    pub src: Cell<[u32; SOURCES as usize]>,
    /// C's padding at the end (zeroed where C zeroes the tally).
    pub pad: Cell<u32>,
}
x4::cell_struct!(Tally {
    tick,
    draws,
    keyset,
    drawset,
    self_ticks,
    exec_keyset,
    phase,
    open,
    entries,
    outer,
    child,
    unkeyed,
    unknown,
    exec_outer,
    src,
    pad
});

impl Tally {
    /// An empty tally.
    pub const fn new() -> Self {
        Self {
            tick: Cell::new(0),
            draws: Cell::new(0),
            keyset: Cell::new(0),
            drawset: Cell::new(0),
            self_ticks: Cell::new(0),
            exec_keyset: Cell::new(0),
            phase: Cell::new(0),
            open: Cell::new(0),
            entries: Cell::new(0),
            outer: Cell::new(0),
            child: Cell::new(0),
            unkeyed: Cell::new(0),
            unknown: Cell::new(0),
            exec_outer: Cell::new(0),
            src: Cell::new([0; SOURCES as usize]),
            pad: Cell::new(0),
        }
    }

    /// Clear every field to zero (called once per tick on roll).
    pub fn clear(&self) {
        self.tick.set(0);
        self.draws.set(0);
        self.keyset.set(0);
        self.drawset.set(0);
        self.self_ticks.set(0);
        self.exec_keyset.set(0);
        self.phase.set(0);
        self.open.set(0);
        self.entries.set(0);
        self.outer.set(0);
        self.child.set(0);
        self.unkeyed.set(0);
        self.unknown.set(0);
        self.exec_outer.set(0);
        self.src.set([0; SOURCES as usize]);
        self.pad.set(0);
    }

    /// Copy every field from `other` (called once per tick on roll).
    pub fn copy_from(&self, other: &Tally) {
        self.tick.set(other.tick.get());
        self.draws.set(other.draws.get());
        self.keyset.set(other.keyset.get());
        self.drawset.set(other.drawset.get());
        self.self_ticks.set(other.self_ticks.get());
        self.exec_keyset.set(other.exec_keyset.get());
        self.phase.set(other.phase.get());
        self.open.set(other.open.get());
        self.entries.set(other.entries.get());
        self.outer.set(other.outer.get());
        self.child.set(other.child.get());
        self.unkeyed.set(other.unkeyed.get());
        self.unknown.set(other.unknown.get());
        self.exec_outer.set(other.exec_outer.get());
        self.src.set(other.src.get());
        self.pad.set(other.pad.get());
    }
}

/// Compact cached AI context identity (48 B, UI thread, never a key input).
/// Script name/hash/header live in the separate 512-entry `script_name_cache`.
#[repr(C)]
pub struct AiEntry {
    /// The context; 0 empty.
    pub context: Cell<usize>,
    /// Its entity.
    pub entity: Cell<usize>,
    /// Its script descriptor.
    pub script: Cell<usize>,
    /// The entity's runtime ID.
    pub runtime: Cell<u64>,
    /// The owner answered.
    pub owner: Cell<u64>,
    /// 0 for KEY_SAVED (permanent), GEN_CREATED for KEY_CREATED (permanent until flush),
    /// else created-table generation for KEY_NONE.
    pub generation: Cell<u64>,
}
x4::cell_struct!(AiEntry { context, entity, script, runtime, owner, generation });

const _: () = assert!(size_of::<AiEntry>() == 48);

impl AiEntry {
    /// An empty entry.
    pub const fn new() -> Self {
        Self {
            context: Cell::new(0),
            entity: Cell::new(0),
            script: Cell::new(0),
            runtime: Cell::new(0),
            owner: Cell::new(0),
            generation: Cell::new(0),
        }
    }

    /// Clear to empty.
    pub fn clear(&self) {
        self.context.set(0);
        self.entity.set(0);
        self.script.set(0);
        self.runtime.set(0);
        self.owner.set(0);
        self.generation.set(0);
    }
}

/// Cached AI script descriptor -> (hash, name) entry, validated by the 32-byte name header.
#[repr(C)]
pub struct ScriptNameEntry {
    /// The script descriptor pointer; 0 empty.
    pub script: Cell<usize>,
    /// The script's name hash.
    pub hash: Cell<u64>,
    /// The script's 32-byte name header when cached.
    pub header: Cell<[u8; HEADER_BYTES]>,
    /// The script's NUL-terminated name.
    pub name: Cell<[c_char; NAME_BYTES]>,
}
x4::cell_struct!(ScriptNameEntry { script, hash, header, name });

impl ScriptNameEntry {
    /// An empty entry.
    pub const fn new() -> Self {
        Self {
            script: Cell::new(0),
            hash: Cell::new(0),
            header: Cell::new([0; HEADER_BYTES]),
            name: Cell::new([0; NAME_BYTES]),
        }
    }

    /// Clear to empty.
    pub fn clear(&self) {
        self.script.set(0);
        self.hash.set(0);
        self.header.set([0; HEADER_BYTES]);
        self.name.set([0; NAME_BYTES]);
    }
}

/// A cached runtime -> saved ID answer (C's script_rng_saved_entry); UI thread.
#[repr(C)]
pub struct SavedEntry {
    /// The runtime ID; 0 empty.
    pub runtime: Cell<u64>,
    /// The portable key answered.
    pub saved: Cell<u64>,
    /// 0 for a saved ID, else the created table's generation + 1.
    pub generation: Cell<u64>,
}
x4::cell_struct!(SavedEntry { runtime, saved, generation });

impl SavedEntry {
    /// An empty entry.
    pub const fn new() -> Self {
        Self { runtime: Cell::new(0), saved: Cell::new(0), generation: Cell::new(0) }
    }

    /// C's memset of the entry to zero.
    pub fn clear(&self) {
        self.runtime.set(0);
        self.saved.set(0);
        self.generation.set(0);
    }
}
