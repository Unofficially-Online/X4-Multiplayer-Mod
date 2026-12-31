//! The set's bounds, the near page's layout, X4's relation answer record and LuaJIT's debug record.
use core::ffi::{c_char, c_int};

use x4::{CText, Cell};

/// At most this many objects in this client's set (PCOL_MAX).
pub const MAX_OBJECTS: usize = 64;
/// The colour codes: 1..12 a player's colour for its own objects, 13..24 its tint for the fleet (PCOL_CODES).
pub const CODES: usize = 24;
/// The target system's status for code c is this plus c (config.relationColor[7 + c]) (PCOL_STATUS_BASE).
pub const STATUS_BASE: c_int = 6;
/// The chunk's room, its NUL included (PCOL_CHUNK_MAX).
pub const CHUNK_BYTES: usize = 8192;
/// The near page's size (pilot_stock_view's PVIEW_PAGE: the pages pslot_alloc_page hands out).
pub const PAGE_BYTES: usize = 4096;
/// Where the relation answer's stub sits on the page (PCOL_REL4_STUB).
pub const RELATION_STUB: u32 = 0;
/// Where the relation answer's trampoline sits (PCOL_REL4_TRAMPOLINE).
pub const RELATION_TRAMPOLINE: u32 = 32;
/// Where getElapsedTime's stub sits (PCOL_ELAPSED_STUB).
pub const ELAPSED_STUB: u32 = 64;
/// Where getElapsedTime's trampoline sits (PCOL_ELAPSED_TRAMPOLINE).
pub const ELAPSED_TRAMPOLINE: u32 = 96;
/// Where the icon colour's stub sits (PCOL_MAP_STUB).
pub const ICON_STUB: u32 = 128;
/// Where the icon colour's trampoline sits (PCOL_MAP_TRAMPOLINE).
pub const ICON_TRAMPOLINE: u32 = 160;
/// The bytes of the page the session fills with int3 before writing (PCOL_PAGE_USED).
pub const PAGE_USED: u32 = 192;
/// The relation answer's first instructions moved onto its trampoline (PCOL_REL4_HEAD).
pub const RELATION_HEAD: usize = 6;
/// getElapsedTime's first instruction moved onto its trampoline (PCOL_ELAPSED_HEAD).
pub const ELAPSED_HEAD: usize = 5;
/// The icon colour's first instructions moved onto its trampoline (PCOL_MAP_HEAD).
pub const ICON_HEAD: usize = 5;
/// The length of the entry's `jmp rel32`.
pub const PATCH_BYTES: usize = 5;
/// The bytes of a 16-byte block: a patch must sit inside one (the compare-and-swap's unit).
pub const BLOCK_BYTES: u32 = 16;
/// lua_type's answer for a number (PCOL_LUA_TNUMBER).
pub const LUA_TNUMBER: c_int = 3;
/// lua_type's answer for a table (PCOL_LUA_TTABLE).
pub const LUA_TTABLE: c_int = 5;
/// The error text's room (`char pcol_error[96]`).
pub const ERROR_BYTES: usize = 96;
/// The most bytes of Lua's error message kept in the error text.
pub const ERROR_KEPT: usize = 80;

/// X4's relation answer (RelationDetails2, pcol_relation): the status the hook rewrites and its faction text.
#[repr(C)]
pub struct Relation {
    /// The relation status (0..6 X4's; 6 + code ours).
    pub status: Cell<c_int>,
    /// The relation value.
    pub value: Cell<c_int>,
    /// The LED value.
    pub led: Cell<c_int>,
    /// Whether the value is boosted.
    pub boosted: Cell<u8>,
    /// The faction's id text (ours: "").
    pub faction: Cell<CText>,
}

x4::cell_struct!(Relation { status, value, led, boosted, faction });

/// LuaJIT's lua_Debug (Lua 5.1's public part, LUA_IDSIZE 60, LuaJIT's i_ci, room to spare) (pcol_debug).
#[repr(C)]
pub struct LuaDebug {
    /// The hook event.
    pub event: c_int,
    /// The function's name.
    pub name: CText,
    /// What the name is.
    pub namewhat: CText,
    /// What the function is.
    pub what: CText,
    /// Its source.
    pub source: CText,
    /// The current line.
    pub currentline: c_int,
    /// Its upvalues.
    pub nups: c_int,
    /// Where it is defined.
    pub linedefined: c_int,
    /// Where its definition ends.
    pub lastlinedefined: c_int,
    /// The short source text.
    pub short_src: [c_char; 60],
    /// LuaJIT's call info index.
    pub i_ci: c_int,
    /// Room to spare.
    pub spare: [u8; 64],
}

impl LuaDebug {
    /// A zeroed record (C's memset 0).
    pub const fn zeroed() -> Self {
        Self {
            event: 0,
            name: CText::NULL,
            namewhat: CText::NULL,
            what: CText::NULL,
            source: CText::NULL,
            currentline: 0,
            nups: 0,
            linedefined: 0,
            lastlinedefined: 0,
            short_src: [0; 60],
            i_ci: 0,
            spare: [0; 64],
        }
    }
}
