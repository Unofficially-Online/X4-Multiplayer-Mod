//! Research owner's own numbers: the kinds of a slot's faction, the three uses, the stub page's layout, the ten
//! sites (from the facts), the list limits and the receipt's hash.
use x4::data::{player, production_module as module};

/// Checked production cancellation type getter, vtable entry after the destructor.
pub const CANCEL_GETTER: u32 = x4::data::production_cancelled_event::proposed::rva::TYPE_GETTER;
/// Number of cancellation snapshots in the status row.
pub const CANCEL_KEEP: usize = 4;
/// Return addresses from the running image per snapshot.
pub const CANCEL_FRAMES: usize = 8;
/// The release probe accepts relative addresses below 128 MiB.
pub const IMAGE_LIMIT: usize = 128 * 1024 * 1024;

/// A cancellation as observed just before PostEvent consumes the pending owner.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CancelRecord {
    /// Issued lockstep tick.
    pub tick: u64,
    /// Active player scope.
    pub scope: u32,
    /// Currently exchanged library.
    pub open: u32,
    /// Answer of the last owner query.
    pub pending: u32,
    /// Frame thread (u) or other thread (o).
    pub thread: u8,
    /// Return addresses relative to the current build, padded with zeros.
    pub frames: [u32; CANCEL_FRAMES],
}

/// Unused history slot.
pub const EMPTY_CANCEL: CancelRecord =
    CancelRecord { tick: 0, scope: 0, open: 0, pending: 0, thread: 0, frames: [0; CANCEL_FRAMES] };

/// A slot's faction not known yet (RSCH_UNKNOWN).
pub const KIND_UNKNOWN: u8 = 0;
/// A slot with its own faction (RSCH_OWN).
pub const KIND_OWN: u8 = 1;
/// A slot of X4's player faction, the shared library (RSCH_SHARED).
pub const KIND_SHARED: u8 = 2;

/// The use that posts a production event (RSCH_USE_POST).
pub const USE_POST: u32 = 0;
/// The use that asks whether an item is known (RSCH_USE_KNOWS).
pub const USE_KNOWS: u32 = 1;
/// The use that adds a finished research (RSCH_USE_ADD).
pub const USE_ADD: u32 = 2;
/// How many uses there are, each with a stub after the owner question's (RSCH_USES).
pub const USES: u32 = 3;

/// The last slot (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const LAST_SLOT: u32 = 8;
/// The kinds table's length (C's `rsch_kind[PILOT_SLOTS + 1]`).
pub const KIND_SLOTS: usize = 9;
/// Bytes of one stub on our page: the owner question's first, then one per use (RSCH_STUB).
pub const STUB_BYTES: u32 = 32;
/// Our near page's size (C's VirtualAlloc of 0x1000).
pub const PAGE_BYTES: usize = 0x1000;
/// The page's stubs must stay this far inside a rel32's reach of the regions.
pub const REACH_MARGIN: i64 = 0x100_0000;
/// The sites in X4's code, each an owner question and the call after it (RSCH_SITES).
pub const SITE_COUNT: usize = 5;
/// The library notices (RSCH_NOTICES).
pub const NOTICE_COUNT: u32 = 5;
/// Our limit on a list's entries (RSCH_ENTRIES_MAX).
pub const ENTRIES_MAX: usize = 16384;
/// A ware's ID text as sw_ware_id_cap writes it (C's `char id[48]`, `rsch_last_ware[48]`).
pub const WARE_ID_BYTES: usize = 48;
/// The receipt hash's start (FNV-1a 64 offset basis).
pub const HASH_BASIS: u64 = 1_469_598_103_934_665_603;
/// The receipt hash's multiplier (FNV-1a 64 prime).
pub const HASH_PRIME: u64 = 1_099_511_628_211;
/// The separator hashed after each ware ID (',').
pub const HASH_SEPARATOR: u64 = 0x2c;
/// Bytes of the owner question's call (`call [rax+slot*8]`).
pub const OWNER_CALL_BYTES: usize = 6;
/// Bytes of a use's call (`call rel32`).
pub const USE_CALL_BYTES: usize = 5;
/// The library's bytes (the blueprints' vector, then the research's).
pub const LIBRARY_BYTES: usize = player::proposed::LIBRARY_SIZE as usize;
/// The library type 'researchables' (RSCH_KNOWN_TYPE; asked of X4's name lookup at arm).
pub const KNOWN_TYPE: u32 = player::proposed::KNOWN_RESEARCHABLES;
/// One known list's bytes, {begin, end, capacity} (RSCH_KNOWN_VECTOR).
pub const KNOWN_LIST_BYTES: usize = player::proposed::KNOWN_LIST_SIZE as usize;
/// The researchables list in a player (RSCH_KNOWN_AT): (type + 0x499) * 0x18 = 0x7170, before the library.
pub const KNOWN_AT: usize =
    ((player::proposed::KNOWN_FIRST + KNOWN_TYPE) * player::proposed::KNOWN_LIST_SIZE) as usize;
/// Where the known read's compared bytes start, after its one call (RSCH_KNOWN_READ_TAIL).
pub const KNOWN_READ_TAIL: u32 = 0x1a;
/// How many bytes are compared (RSCH_KNOWN_READ_TAIL_SIZE; the table rsch_known_read_tail in c_shared.h).
pub const KNOWN_READ_TAIL_BYTES: usize = 31;
/// The company's influence in a player (RSCH_INFLUENCE_AT).
pub const INFLUENCE_AT: usize = player::proposed::INFLUENCE as usize;
/// Its bytes, an int (RSCH_INFLUENCE_SIZE).
pub const INFLUENCE_BYTES: usize = 4;
/// The company's diplomacy agents in a player (RSCH_AGENTS_AT).
pub const AGENTS_AT: usize = player::proposed::DIPLOMACY_AGENTS as usize;
/// Their vector's bytes, {begin, end, capacity} (RSCH_AGENTS_SIZE).
pub const AGENTS_BYTES: usize = 24;
/// Where the influence read's compared bytes start (RSCH_INFLUENCE_READ_TAIL).
pub const INFLUENCE_READ_TAIL: u32 = 0x23;
/// How many bytes are compared (RSCH_INFLUENCE_READ_TAIL_SIZE; the table in c_shared.h).
pub const INFLUENCE_READ_TAIL_BYTES: usize = 7;
/// Where the agents read's compared bytes start (RSCH_AGENTS_READ_TAIL).
pub const AGENTS_READ_TAIL: u32 = 0x1c;
/// How many bytes are compared (RSCH_AGENTS_READ_TAIL_SIZE; the table in c_shared.h).
pub const AGENTS_READ_TAIL_BYTES: usize = 17;

/// One site: the owner question's call, the call after it, that call's target and which use it is.
#[derive(Clone, Copy)]
pub struct SitePair {
    /// 9.00 RVA of the owner question's 6-byte call.
    pub owner: u32,
    /// 9.00 RVA of the 5-byte call that takes the universe's player.
    pub using: u32,
    /// 9.00 RVA that call reaches.
    pub target: u32,
    /// Which use's stub it gets (USE_*).
    pub kind: u32,
}

/// The ten sites, as C's rsch_sites: production started, item known, research finished, production finished,
/// production cancelled.
pub const SITES: [SitePair; SITE_COUNT] = [
    SitePair {
        owner: module::proposed::site::PRODUCTION_STARTED_OWNER_CALL.rva,
        using: module::site::PRODUCTION_STARTED_PLAYER_CALL.rva,
        target: module::site::PRODUCTION_STARTED_PLAYER_CALL.target,
        kind: USE_POST,
    },
    SitePair {
        owner: module::proposed::site::ITEM_KNOWN_OWNER_CALL.rva,
        using: module::proposed::site::ITEM_KNOWN_PLAYER_CALL.rva,
        target: module::proposed::site::ITEM_KNOWN_PLAYER_CALL.target,
        kind: USE_KNOWS,
    },
    SitePair {
        owner: module::proposed::site::RESEARCH_FINISHED_OWNER_CALL.rva,
        using: module::proposed::site::RESEARCH_FINISHED_PLAYER_CALL.rva,
        target: module::proposed::site::RESEARCH_FINISHED_PLAYER_CALL.target,
        kind: USE_ADD,
    },
    SitePair {
        owner: module::proposed::site::PRODUCTION_FINISHED_OWNER_CALL.rva,
        using: module::site::PRODUCTION_FINISHED_PLAYER_CALL.rva,
        target: module::site::PRODUCTION_FINISHED_PLAYER_CALL.target,
        kind: USE_POST,
    },
    SitePair {
        owner: module::proposed::site::PRODUCTION_CANCELLED_OWNER_CALL.rva,
        using: module::site::PRODUCTION_CANCELLED_PLAYER_CALL.rva,
        target: module::site::PRODUCTION_CANCELLED_PLAYER_CALL.target,
        kind: USE_POST,
    },
];
