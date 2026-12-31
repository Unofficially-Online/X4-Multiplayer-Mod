//! The faction family's limits, records and the layouts of X4's argument structs (C's ui_faction/types.h).
use x4::{Address, CText, Cell};

use super::c_api::{REPLAY_EVENT_FIT, REPLAY_REF};

/// A part's head: sequence, index, count (UIFAC_PART_HEAD).
pub const PART_HEAD: u32 = 3;
/// A part's payload: what the replay's queue takes of an event, less the head (UIFAC_PART_DATA).
pub const PART_DATA: u32 = REPLAY_EVENT_FIT - PART_HEAD;
/// Parts of one record at most (UIFAC_PARTS_MAX).
pub const PARTS_MAX: u32 = 24;
/// A record's bytes at most (UIFAC_RECORD_MAX).
pub const RECORD_MAX: usize = (PARTS_MAX * PART_DATA) as usize;
/// A string's bytes at most; 0xff tags NULL (UIFAC_STRING_MAX).
pub const STRING_MAX: u32 = 254;
/// The length byte of a NULL string (UIFAC_STR_NULL).
pub const STR_NULL: u32 = 0xff;
/// An array's entries at most (UIFAC_ARRAY_MAX).
pub const ARRAY_MAX: u64 = 255;
/// A claim's C arguments at most (UIFAC_ARGS).
pub const ARGS: usize = 6;
/// Floats of X4's UIPosRot, a place in a sector (UIFAC_PLACE).
pub const PLACE: usize = 6;
/// Seconds of the game a pad is held for (UIFAC_PAD_HOLD).
pub const PAD_HOLD: f64 = 40.0;
/// Steps after the last word until X4's page is heard about the same pad again (UIFAC_PAD_AGAIN): 17 s at 30 steps a
/// second, 25 s at 20, always before the hold is over.
pub const PAD_AGAIN: u64 = 500;
/// The reason X4's faction page declares war with (UIFAC_WAR_REASON).
pub const WAR_REASON: &[u8] = b"wardeclaration";
/// The step it declares war with (UIFAC_WAR_STEP).
pub const WAR_STEP: f32 = -0.32;
/// The company of the session's host, by its ID (UIFAC_HOSTS).
pub const HOSTS: &[u8] = b"player";
/// What the IDs of the other players' companies begin with (UIFAC_POOL).
pub const POOL: &[u8] = b"x4lan_player";
/// Our token prefix standing in for a rule ID not created yet (UIFAC_TOKEN).
pub const TOKEN: u32 = 0x7f00_0000;
/// The bits of the token prefix (UIFAC_TOKEN_MASK).
pub const TOKEN_MASK: u32 = 0xff00_0000;
/// Token mappings kept (UIFAC_TOKENS).
pub const TOKENS: usize = 256;
/// Refusal rows kept (UIFAC_RING).
pub const RING: u32 = 32;
/// Steps of a manager's in-order walk at most (UIFAC_TREE_MAX).
pub const TREE_MAX: u32 = 8192;
/// Depth of a rule tree at most (UIFAC_DEPTH_MAX).
pub const DEPTH_MAX: u32 = 96;
/// The decode arena: four records' worth (uifac_arena).
pub const ARENA_BYTES: usize = 4 * RECORD_MAX;
/// Bytes below the guard's frame where its shared routine saved xmm0..3, 16 each (our ui_guard's layout).
pub const XMM_SAVE_BELOW_FRAME: usize = 0x40;
/// Windows' EXCEPTION_ACCESS_VIOLATION: what C's call through a NULL entry raises.
pub const ACCESS_VIOLATION: u32 = 0xc000_0005;
/// Our hash seed, "UIFACT11".
pub const HASH_SEED: u64 = 0x5549_4641_4354_3131;
/// A component reference's bytes on the wire (the replay's UIREP_REF).
pub const REF_BYTES: usize = REPLAY_REF as usize;

/// No rule kind (UIFAC_K_NONE).
pub const KIND_NONE: u8 = 0;
/// Blacklists (UIFAC_K_BLACKLIST).
pub const KIND_BLACKLIST: u8 = 1;
/// Fight rules (UIFAC_K_FIGHT).
pub const KIND_FIGHT: u8 = 2;
/// Trade rules (UIFAC_K_TRADE).
pub const KIND_TRADE: u8 = 3;
/// Rule kinds, the none included (UIFAC_KINDS).
pub const KINDS: usize = 4;
/// Each kind's letter in the receipt (uifac_kind_letter).
pub const KIND_LETTER: [u8; KINDS] = [b'-', b'b', b'f', b't'];

/// X4's function returns nothing (UIFAC_RET_VOID).
pub const RET_VOID: u8 = 0;
/// X4's function returns a bool in al (UIFAC_RET_BOOL).
pub const RET_BOOL: u8 = 1;
/// X4's function returns a rule ID (UIFAC_RET_ID).
pub const RET_ID: u8 = 2;
/// The run checks the record, the Lua half makes the call (UIFAC_RET_LUA).
pub const RET_LUA: u8 = 3;
/// The menu is answered nothing (UIFAC_PRED_VOID).
pub const PRED_VOID: u8 = 0;
/// The menu is answered true (UIFAC_PRED_TRUE).
pub const PRED_TRUE: u8 = 1;
/// The menu is answered a token (UIFAC_PRED_TOKEN).
pub const PRED_TOKEN: u8 = 2;

/// A slot's reassembly is idle (UIFAC_RX_IDLE).
pub const RX_IDLE: u8 = 0;
/// A slot's record is coming in parts (UIFAC_RX_PARTS).
pub const RX_PARTS: u8 = 1;
/// A slot's record is whole and checked (UIFAC_RX_READY).
pub const RX_READY: u8 = 2;

/// One claimed UI entry: X4's function by name, its argument spec, its return, the menu's answer.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Claim {
    /// X4's FFI name.
    pub name: CText,
    /// One letter per C argument (types.h lists them).
    pub spec: CText,
    /// RET_VOID, RET_BOOL or RET_ID.
    pub ret: u8,
    /// PRED_VOID, PRED_TRUE or PRED_TOKEN.
    pub pred: u8,
    /// KIND_NONE or the rule kind.
    pub kind: u8,
    /// 1: a setting of the player entity.
    pub entity: u8,
    /// The argument index of the subject component, -1 none.
    pub subject: i8,
    /// C's padding.
    pub pad: [u8; 3],
}

impl Claim {
    /// A table row.
    pub const fn new(
        name: &'static core::ffi::CStr,
        spec: &'static core::ffi::CStr,
        ret: u8,
        pred: u8,
        kind: u8,
        entity: u8,
        subject: i8,
    ) -> Self {
        Self { name: CText::of(name), spec: CText::of(spec), ret, pred, kind, entity, subject, pad: [0; 3] }
    }

    /// The spec's letters.
    pub fn spec(&self) -> &'static [u8] {
        self.spec.bytes().expect("uifac_claim.spec")
    }
}

/// One pinned range (C's uifac_pin).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pin {
    /// 9.00 RVA.
    pub rva: u32,
    /// Bytes hashed.
    pub size: u32,
    /// SHA-256 as 64 hex digits.
    pub sha: CText,
}

/// A capture refusal row (C's uifac_refusal).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Refusal {
    /// stats.issued at the refusal.
    pub tick: u64,
    /// The claim's name.
    pub what: CText,
    /// Why.
    pub why: CText,
}

impl Refusal {
    /// An empty row.
    pub const EMPTY: Self = Self { tick: 0, what: CText::NULL, why: CText::NULL };
}

/// A token's X4 ID (C's uifac_mapping).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mapping {
    /// The token the menu was answered.
    pub token: u32,
    /// X4's rule ID (0: the create did not run).
    pub id: i32,
    /// The rule kind.
    pub kind: u8,
    /// C's padding.
    pub pad: [u8; 3],
}

impl Mapping {
    /// An empty row.
    pub const EMPTY: Self = Self { token: 0, id: 0, kind: 0, pad: [0; 3] };
}

/// One slot's record as it reassembles (C's uifac_rx); C tests write its fields.
#[repr(C)]
pub struct Rx {
    /// RX_IDLE, RX_PARTS or RX_READY.
    pub state: Cell<u8>,
    /// The record's sequence byte.
    pub seq: Cell<u8>,
    /// Its part count.
    pub count: Cell<u8>,
    /// The next part index expected.
    pub next: Cell<u8>,
    /// Bytes so far.
    pub length: Cell<u32>,
    /// The claim index (set when whole).
    pub claim: Cell<u32>,
    /// The subject's reference in the record, -1 none.
    pub subject_at: Cell<i32>,
    /// The record's token (creates).
    pub token: Cell<u32>,
    /// The record.
    pub buf: Cell<[u8; RECORD_MAX]>,
}
x4::cell_struct!(Rx { state, seq, count, next, length, claim, subject_at, token, buf });

impl Rx {
    /// An idle slot.
    pub const fn new() -> Self {
        Self {
            state: Cell::new(RX_IDLE),
            seq: Cell::new(0),
            count: Cell::new(0),
            next: Cell::new(0),
            length: Cell::new(0),
            claim: Cell::new(0),
            subject_at: Cell::new(0),
            token: Cell::new(0),
            buf: Cell::new([0; RECORD_MAX]),
        }
    }
}

/// X4's BlacklistInfo2 as the menus declare it (C's uifac_blacklist, 72 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Blacklist {
    /// The rule ID.
    pub id: u32,
    /// C's padding.
    pub pad0: [u8; 4],
    /// The type string.
    pub kind: Address,
    /// The name string.
    pub name: Address,
    /// The macro list is a whitelist.
    pub use_macro_whitelist: u8,
    /// C's padding.
    pub pad1: [u8; 3],
    /// Macros in the list.
    pub macro_count: u32,
    /// The macro strings.
    pub macros: Address,
    /// The faction list is a whitelist.
    pub use_faction_whitelist: u8,
    /// C's padding.
    pub pad2: [u8; 3],
    /// Factions in the list.
    pub faction_count: u32,
    /// The faction strings.
    pub factions: Address,
    /// The relation string (may be NULL).
    pub relation: Address,
    /// Hazardous regions.
    pub hazardous: u8,
    /// C's padding.
    pub pad3: [u8; 7],
}
x4::plain_struct!(Blacklist {
    id,
    pad0,
    kind,
    name,
    use_macro_whitelist,
    pad1,
    macro_count,
    macros,
    use_faction_whitelist,
    pad2,
    faction_count,
    factions,
    relation,
    hazardous,
    pad3
});

/// X4's fight rule faction setting (C's uifac_fsetting, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FactionSetting {
    /// The faction ID string.
    pub faction: Address,
    /// The civilian setting (may be NULL).
    pub civilian: Address,
    /// The military setting (may be NULL).
    pub military: Address,
}
x4::plain_struct!(FactionSetting { faction, civilian, military });

/// X4's FightRuleInfo (C's uifac_fightrule, 32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FightRule {
    /// The rule ID.
    pub id: i32,
    /// C's padding.
    pub pad0: [u8; 4],
    /// The name string.
    pub name: Address,
    /// Settings in the list.
    pub faction_count: u32,
    /// C's padding.
    pub pad1: [u8; 4],
    /// The FactionSetting list.
    pub factions: Address,
}
x4::plain_struct!(FightRule { id, pad0, name, faction_count, pad1, factions });

/// X4's TradeRuleInfo (C's uifac_traderule, 40 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TradeRule {
    /// The rule ID.
    pub id: u32,
    /// C's padding.
    pub pad0: [u8; 4],
    /// The name string.
    pub name: Address,
    /// Factions in the list.
    pub faction_count: u32,
    /// C's padding.
    pub pad1: [u8; 4],
    /// The faction strings.
    pub factions: Address,
    /// The list is a whitelist.
    pub is_whitelist: u8,
    /// C's padding.
    pub pad2: [u8; 7],
}
x4::plain_struct!(TradeRule { id, pad0, name, faction_count, pad1, factions, is_whitelist, pad2 });

/// X4's UILogo (C's uifac_logo, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Logo {
    /// The file string (may be NULL).
    pub file: Address,
    /// The icon string (may be NULL).
    pub icon: Address,
    /// A personal logo.
    pub is_personal: u8,
    /// C's padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(Logo { file, icon, is_personal, pad });

/// X4's SupplyOverride (C's uifac_supply, 16 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Supply {
    /// The macro string (may be NULL).
    pub macro_name: Address,
    /// The amount.
    pub amount: i32,
    /// C's padding.
    pub pad: [u8; 4],
}
x4::plain_struct!(Supply { macro_name, amount, pad });

/// X4's WeaponSystemInfo (C's uifac_weapon, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Weapon {
    /// The weapon system's ID.
    pub id: Address,
    /// Its name: the menu leaves it out, X4 does not read it.
    pub name: Address,
    /// Whether it may be used.
    pub is_active: u8,
    /// C's padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(Weapon { id, name, is_active, pad });
