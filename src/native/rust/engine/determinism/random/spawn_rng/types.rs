//! Spawn RNG's constants and records (C: determinism/random/spawn_rng/types.h).
use x4::Address;

/// The thunk slot Generate's entry jumps to (C's SPAWN_RNG_THUNK).
pub const THUNK_SLOT: u32 = 3072;
/// StationGenerator::Generate 9.00 RVA (C's SPAWN_RNG_STATION_ENTRY; 0xc88940 on 634655).
pub const STATION_ENTRY_RVA: u32 = 0xc8_8820;
/// StationGenerator::Generate thunk slot (C's SPAWN_RNG_STATION_THUNK).
pub const STATION_THUNK_SLOT: u32 = 3136;
/// StationGenerator::ApplyLoadout 9.00 RVA (C's SPAWN_RNG_STATION_LOADOUT_ENTRY; 0xc86980 on 634655).
pub const STATION_LOADOUT_ENTRY_RVA: u32 = 0xc8_6860;
/// StationGenerator::ApplyLoadout thunk slot (C's SPAWN_RNG_STATION_LOADOUT_THUNK).
pub const STATION_LOADOUT_THUNK_SLOT: u32 = 3200;
/// GodProductionEntry::Spawn 9.00 RVA (C's SPAWN_RNG_GOD_PROD_ENTRY; 0x5e2a00 on 634655).
pub const GOD_PROD_ENTRY_RVA: u32 = 0x5e_28e0;
/// GodProductionEntry::Spawn thunk slot (C's SPAWN_RNG_GOD_PROD_THUNK).
pub const GOD_PROD_THUNK_SLOT: u32 = 3264;
/// GodStationEntry::Spawn 9.00 RVA (C's SPAWN_RNG_GOD_STATION_ENTRY; 0x5e4df0 on 634655).
pub const GOD_STATION_ENTRY_RVA: u32 = 0x5e_4cd0;
/// GodStationEntry::Spawn thunk slot (C's SPAWN_RNG_GOD_STATION_THUNK).
pub const GOD_STATION_THUNK_SLOT: u32 = 3392;
/// The thunk slot U::ResourceArea::ResourceArea's entry jumps to (C's SPAWN_RNG_RESAREA_THUNK).
pub const RESAREA_THUNK_SLOT: u32 = 3456;
/// The 16-byte THUNK_JUMP slot the MakeRealShip call sites call (C's SPAWN_RNG_MT_THUNK).
pub const MT_THUNK_SLOT: u32 = 3584;
/// Per-(step, zone) ordinal hash table slots for MakeRealShip (power of two; C's SPAWN_RNG_MT_ORD_SLOTS).
pub const MT_ORD_SLOTS: usize = 256;
/// The opcode of `jmp rel32` written over Generate's entry.
pub const JMP_REL32: u8 = 0xe9;
/// The opcode of `call rel32` patched at the two MakeRealShip call sites.
pub const CALL_REL32: u8 = 0xe8;
/// The key's seed domain, the ASCII text "X4LSPWN1" (C's SPAWN_RNG_DOMAIN).
pub const DOMAIN: u64 = 0x5834_4c53_5057_4e31;
/// The resource-area yield key's seed domain, the ASCII text "X4LSRAR1" (C's SPAWN_RNG_RESAREA_DOMAIN).
pub const RESAREA_DOMAIN: u64 = 0x5834_4c53_5241_5231;
/// The mass-traffic MakeRealShip key's seed domain, ASCII "X4LSMT01" (C's SPAWN_RNG_MT_DOMAIN).
pub const MT_DOMAIN: u64 = 0x5834_4c53_4d54_3031;
/// Byte offset of U::Zone* inside U::MassTrafficNetwork (rcx + 0x100).
pub const MT_NET_ZONE_OFF: usize = 0x100;
/// Byte offset of runtime_id inside U::Zone (zone + 0x08).
pub const MT_ZONE_RID_OFF: usize = 0x08;
/// Byte offset of max_yield inside U::ResourceAreaDefinition (rdx + 0x30).
pub const RESAREA_DEF_MAX_YIELD_OFF: usize = 0x30;
/// Byte offset of runtime_id inside U::Sector (r8 + 0x08).
pub const SECTOR_RID_OFF: usize = 0x08;
/// Byte offset of resource_areas.begin inside U::Sector (r8 + 0x3f8).
pub const SECTOR_AREAS_BEGIN_OFF: usize = 0x3f8;
/// Byte offset of resource_areas.end inside U::Sector (r8 + 0x400).
pub const SECTOR_AREAS_END_OFF: usize = 0x400;
/// Rows kept (C's SPAWN_RNG_RING).
pub const RING: usize = 1024;
/// Mode 'observe': the same keys and rows, no write (C's SPAWN_RNG_OBSERVE).
pub const OBSERVE: i32 = 0;
/// Mode 'key': the thread's word set from the explicit state (C's SPAWN_RNG_KEY).
pub const KEY: i32 = 1;
/// The admitted boot phase (C's `boot_phase < 3` counts boot calls).
pub const PHASE_ADMITTED: i32 = 3;
/// script_rng_steps' answer when the steps are not known (C's UINT32_MAX).
pub const UNKNOWN_DRAWS: u32 = u32::MAX;

/// One Generate call's scope, a local of the C wrapper (C's spawn_rng_scope).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Scope {
    /// The thread's random word (C's `uint64_t *`).
    pub word: Address,
    /// The caller's word before the call.
    pub saved: u64,
    /// The explicit generator state's word.
    pub state: u64,
    /// The key derived from it.
    pub key: u64,
    /// The thread's word at the entry (the key in 'key' mode).
    pub entry: u64,
    /// The gate's tick.
    pub tick: u64,
    /// The boot phase.
    pub phase: u32,
    /// 1 on the UI thread.
    pub ui: u32,
    /// 1 while the scope is open.
    pub active: u32,
    /// C's padding before `site`.
    pub pad: u32,
    /// Generate's return RVA (the wrapper writes it).
    pub site: u64,
    /// The image frames above the site (the wrapper writes them).
    pub chain: [u32; 4],
    /// The explicit state's address.
    pub at: usize,
}
x4::plain_struct!(Scope { word, saved, state, key, entry, tick, phase, ui, active, pad, site, chain, at });

impl Scope {
    /// C's memset(s, 0, sizeof *s).
    pub const ZERO: Self = Self {
        word: Address::NULL,
        saved: 0,
        state: 0,
        key: 0,
        entry: 0,
        tick: 0,
        phase: 0,
        ui: 0,
        active: 0,
        pad: 0,
        site: 0,
        chain: [0; 4],
        at: 0,
    };
}

/// One closed scope in the ring (C's spawn_rng_row_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallRow {
    /// The gate's tick.
    pub tick: u64,
    /// The explicit state's word.
    pub state: u64,
    /// Its key.
    pub key: u64,
    /// The caller's word before the call.
    pub caller: u64,
    /// The thread's word at the entry.
    pub entry: u64,
    /// The thread's word at the exit.
    pub exit: u64,
    /// Generator steps from entry to exit (UNKNOWN_DRAWS when not known).
    pub draws: u32,
    /// The boot phase.
    pub phase: u32,
    /// 1 on the UI thread.
    pub ui: u32,
    /// 1 when Generate returned, 0 when it unwound.
    pub normal: u32,
    /// The mode.
    pub mode: u32,
    /// C's padding before `site`.
    pub pad: u32,
    /// Generate's return RVA.
    pub site: u64,
    /// The image frames above the site.
    pub chain: [u32; 4],
    /// The explicit state's address.
    pub at: usize,
}
x4::plain_struct!(CallRow {
    tick,
    state,
    key,
    caller,
    entry,
    exit,
    draws,
    phase,
    ui,
    normal,
    mode,
    pad,
    site,
    chain,
    at
});

impl CallRow {
    /// An empty row.
    pub const ZERO: Self = Self {
        tick: 0,
        state: 0,
        key: 0,
        caller: 0,
        entry: 0,
        exit: 0,
        draws: 0,
        phase: 0,
        ui: 0,
        normal: 0,
        mode: 0,
        pad: 0,
        site: 0,
        chain: [0; 4],
        at: 0,
    };
}
