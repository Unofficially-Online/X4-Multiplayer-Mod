//! Our numbers of player settings: a slot's block and where each region sits in it, the hooks, the stubs' room,
//! the scope kinds, and the prototypes X4 calls through the stubs.
use x4::c::Opaque;

/// Slots 1..N (pilot_inputs' PILOT_SLOTS); slots 2..N have a table.
pub const PLAYER_SLOTS: usize = 8;
/// A slot's block of the canonical player's fields (PSS_BLOCK).
pub const BLOCK: usize = 0x70;
/// Where the paint theme pointer sits in a block (PSS_AT_PAINT).
pub const AT_PAINT: usize = 0x00;
/// Where the clothing theme pointer sits in a block (PSS_AT_CLOTHING).
pub const AT_CLOTHING: usize = 0x10;
/// Where the loadout level sits in a block (PSS_AT_LEVEL).
pub const AT_LEVEL: usize = 0x20;
/// Where the two wait flags sit in a block (PSS_AT_WAITS).
pub const AT_WAITS: usize = 0x2c;
/// Where the illegal wares vector sits in a block (PSS_AT_WARES).
pub const AT_WARES: usize = 0x30;
/// Where the loop reservation flag sits in a block (PSS_AT_RESERVE).
pub const AT_RESERVE: usize = 0x60;
/// The regions a slot owns (PSS_REGIONS; the C table pss_regions describes each).
pub const REGIONS: u32 = 5;
/// The region of the illegal wares vector (PSS_R_WARES).
pub const REGION_WARES: u32 = 3;
/// The getters by faction ID whose argument is rewritten (PSS_ARGS; the C table pss_args).
pub const ARGS: u32 = 4;
/// The hook of the paint theme reader (PSS_H_PAINT).
pub const HOOK_PAINT: u32 = 0;
/// The hook of the clothing theme reader (PSS_H_CLOTHING).
pub const HOOK_CLOTHING: u32 = 1;
/// The hook of the ware illegal reader (PSS_H_ILLEGAL).
pub const HOOK_ILLEGAL: u32 = 2;
/// The hook of Object::Repaint (PSS_H_REPAINT).
pub const HOOK_REPAINT: u32 = 3;
/// The hook of Theme::GetPaintMod (PSS_H_THEME_MOD).
pub const HOOK_THEME_MOD: u32 = 4;
/// The hook of Theme::IsAvailable (PSS_H_THEME_AVAIL).
pub const HOOK_THEME_AVAIL: u32 = 5;
/// The hook of GetAvailablePaintThemes (PSS_H_AVAIL_THEMES).
pub const HOOK_AVAIL_THEMES: u32 = 6;
/// The first getter's hook (PSS_H_ARG0).
pub const HOOK_ARG0: u32 = 7;
/// Every patched entry (PSS_HOOKS).
pub const HOOKS: u32 = HOOK_ARG0 + ARGS;
/// A stub's room on the page (PSS_STUB).
pub const STUB: u32 = 0x80;
/// The offset on the page of GetAvailablePaintThemes' trampoline (PSS_AVAIL_TRAMP_AT).
pub const AVAIL_TRAMP_AT: u32 = STUB * HOOKS;
/// The trampoline's length in bytes (PSS_AVAIL_TRAMP_LEN).
pub const AVAIL_TRAMP_LEN: usize = 0x18;
/// The page of the stubs (PSS_PAGE).
pub const PAGE: usize = 0x1000;
/// The depth of nested scopes (PSS_DEPTH).
pub const DEPTH: usize = 4;
/// The longest faction ID (PSS_ID_MAX).
pub const ID_MAX: usize = 64;
/// The bytes an entry's jump replaces.
pub const ENTRY_BYTES: usize = 5;
/// A scope that applies a replayed setter of slot k (PSS_K_APPLY).
pub const KIND_APPLY: u32 = 1;
/// Client k's player information view (PSS_K_VIEW).
pub const KIND_VIEW: u32 = 2;
/// Client k's presentation (PSS_K_PRESENT).
pub const KIND_PRESENT: u32 = 3;

/// X4's paint theme reader: (object, faction) -> the theme, NULL none.
pub type PaintFn = extern "C" fn(Opaque, Opaque) -> Opaque;
/// X4's Object::Repaint: (object, faction) -> applies default paint mod.
pub type RepaintFn = extern "C" fn(Opaque, Opaque);
/// X4's Theme::GetPaintMod faction alias: (faction) -> faction to look up in theme->faction_map.
pub type ThemeFactionFn = extern "C" fn(Opaque) -> Opaque;
/// X4's Theme::IsAvailable faction choice: (theme, faction) -> 0 stock, 1 hidden/false, ptr canonical player.
pub type ThemeAvailFn = extern "C" fn(Opaque, Opaque) -> usize;
/// X4's GetAvailablePaintThemes: (UIPaintTheme*, resultlen) -> count.
pub type AvailThemesFn = extern "C" fn(Opaque, u32) -> u32;
/// The clothing reader's choice: (NPC, faction) -> 0 X4's own path, 1 the default theme, else the theme.
pub type ClothingFn = extern "C" fn(Opaque, Opaque) -> usize;
/// X4's ware illegal reader: (ware, faction, licence holder) -> 1 illegal.
pub type IllegalFn = extern "C" fn(Opaque, Opaque, Opaque) -> u64;
/// A getter's faction ID argument: the ID X4 gets -> the ID it is given.
pub type ArgumentFn = extern "C" fn(Opaque) -> Opaque;

/// A region of the canonical player a slot owns: where on U::Player, how many bytes, where in the block (pss_regions).
#[derive(Clone, Copy)]
pub struct Region {
    /// The offset on X4's player object.
    pub offset: usize,
    /// Its bytes.
    pub size: usize,
    /// Where it sits in a slot's block.
    pub at: usize,
}

impl Region {
    /// The block offset `at` lies in this region.
    pub fn holds(self, at: usize) -> bool {
        at >= self.at && at < self.at + self.size
    }
}
