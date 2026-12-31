//! What player colours keeps. Configure, arm and restore on the UI thread (restore also at the session end); the
//! set written by the UI thread and read by the hooks on any thread (the count published last); counters interlocked.
use core::ffi::c_char;

use x4::{AtomicI32, AtomicI64, AtomicU8, AtomicU64, CText, Cell, Flag};

use super::c_api::{ElapsedTime, IconColour, RelationAnswer};
use super::types::{CHUNK_BYTES, CODES, ERROR_BYTES, MAX_OBJECTS, PATCH_BYTES};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The three entries are ours, or being made ours (UI thread; the hooks' own test).
    pub armed: Flag,
    /// The relation answer's entry jump is ours (UI thread).
    pub relation_installed: Flag,
    /// getElapsedTime's entry jump is ours (UI thread; hud_boxes reads it).
    pub elapsed_installed: Flag,
    /// The icon colour's entry jump is ours (UI thread).
    pub icon_installed: Flag,
    /// A failed chunk refused the HUD part for the session (UI thread).
    pub hud_refused: Flag,
    /// The relation answer's entry jump as written (UI thread at arming; the restore compares it).
    pub relation_patched: Cell<[u8; PATCH_BYTES]>,
    /// getElapsedTime's entry jump as written (UI thread at arming).
    pub elapsed_patched: Cell<[u8; PATCH_BYTES]>,
    /// The icon colour's entry jump as written (UI thread at arming).
    pub icon_patched: Cell<[u8; PATCH_BYTES]>,
    /// The set's runtime IDs, the first `count` valid (UI thread writes, hooks read).
    pub ids: [AtomicU64; MAX_OBJECTS],
    /// Each ID's colour code 1..24 (UI thread writes, hooks read).
    pub codes: [AtomicU8; MAX_OBJECTS],
    /// How many IDs are valid: 0 while the set is rewritten, the new length last (interlocked).
    pub count: AtomicI32,
    /// Red, green and blue per code in the low 24 bits, index 0 unused (UI thread at configure).
    pub rgb: Cell<[u32; CODES + 1]>,
    /// The chunk for the target system's environment and its NUL (UI thread at configure).
    pub chunk: Cell<[c_char; CHUNK_BYTES]>,
    /// The chunk's length, 0 unconfigured (UI thread; tests reset it).
    pub chunk_size: Cell<usize>,
    /// The last getElapsedTime caller's environment holds the entries (interlocked; the relation hook reads it).
    pub hud_ok: AtomicI32,
    /// Sets taken (UI thread, interlocked).
    pub sets: AtomicI64,
    /// Environments checked (UI thread, interlocked).
    pub checks: AtomicI64,
    /// Chunks run into a target system's environment (UI thread, interlocked).
    pub injected: AtomicI64,
    /// Chunks that failed (UI thread, interlocked).
    pub inject_failed: AtomicI64,
    /// Relation answers changed (UI thread, interlocked).
    pub relation_hits: AtomicI64,
    /// Relation answers left X4's because the caller's environment lacks the entries (UI thread, interlocked).
    pub relation_held: AtomicI64,
    /// Icon colours changed (any thread, interlocked).
    pub icon_hits: AtomicI64,
    /// Icon colours of the set left X4's (no relation colour matched) (any thread, interlocked).
    pub icon_kept: AtomicI64,
    /// The last refusal, "-" none (UI thread; the status row).
    pub why: Cell<CText>,
    /// The failed chunk's message, "" none (UI thread; the status row).
    pub error: Cell<[c_char; ERROR_BYTES]>,
    /// The faction text the relation hook answers (""; tests compare its address).
    pub no_faction: Cell<[c_char; 1]>,
    /// A C test's stand-in for X4's relation answer, None: the trampoline (tests).
    pub relation_original: Cell<Option<RelationAnswer>>,
    /// A C test's stand-in for X4's getElapsedTime, None: the trampoline (tests).
    pub elapsed_original: Cell<Option<ElapsedTime>>,
    /// A C test's stand-in for X4's icon colour, None: the trampoline (tests).
    pub icon_original: Cell<Option<IconColour>>,
}

/// The one state.
pub static STATE: State = State {
    armed: Flag::new(false),
    relation_installed: Flag::new(false),
    elapsed_installed: Flag::new(false),
    icon_installed: Flag::new(false),
    hud_refused: Flag::new(false),
    relation_patched: Cell::new([0; PATCH_BYTES]),
    elapsed_patched: Cell::new([0; PATCH_BYTES]),
    icon_patched: Cell::new([0; PATCH_BYTES]),
    ids: [const { AtomicU64::new(0) }; MAX_OBJECTS],
    codes: [const { AtomicU8::new(0) }; MAX_OBJECTS],
    count: AtomicI32::new(0),
    rgb: Cell::new([0; CODES + 1]),
    chunk: Cell::new([0; CHUNK_BYTES]),
    chunk_size: Cell::new(0),
    hud_ok: AtomicI32::new(0),
    sets: AtomicI64::new(0),
    checks: AtomicI64::new(0),
    injected: AtomicI64::new(0),
    inject_failed: AtomicI64::new(0),
    relation_hits: AtomicI64::new(0),
    relation_held: AtomicI64::new(0),
    icon_hits: AtomicI64::new(0),
    icon_kept: AtomicI64::new(0),
    why: Cell::new(CText::of(c"-")),
    error: Cell::new([0; ERROR_BYTES]),
    no_faction: Cell::new([0; 1]),
    relation_original: Cell::new(None),
    elapsed_original: Cell::new(None),
    icon_original: Cell::new(None),
};
