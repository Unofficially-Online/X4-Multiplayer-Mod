//! The constants and records of the input container and of the claims. No state, no function.
use x4::c::Opaque;

// ---- The input container ----

/// First byte of a multiplexed input blob.
pub const MUX_TAG: u8 = 0x4d;
/// The container's version byte.
pub const MUX_VERSION: u8 = 1;
/// Bytes of a pilot record (players/input/pilot_inputs/shared.h PILOT_RECORD_BYTES; c_api checks the value).
pub const PILOT_RECORD_BYTES: usize = 28;
/// A pilot record's version byte (PILOT_RECORD_VERSION).
pub const PILOT_RECORD_VERSION: u8 = 1;
/// The longest blob, bytes.
pub const MUX_MAX_BYTES: usize = 240;
/// Section kinds (the byte before each section's length).
pub const KIND_PILOT: u8 = 0x01;
/// Chat parts, presentation only.
pub const KIND_CHAT: u8 = 0x43;
/// The chat version.
pub const CHAT_VERSION: u8 = 1;
/// The kind hits.
pub const KIND_HITS: u8 = 0x48;
/// Hot join records.
pub const KIND_JOIN: u8 = 0x4a;
/// The join version.
pub const JOIN_VERSION: u8 = 1;
/// The periodic save report.
pub const KIND_SAVE: u8 = 0x56;
/// The save version.
pub const SAVE_VERSION: u8 = 1;
/// The save bytes.
pub const SAVE_BYTES: usize = 9;
/// The kind navmesh.
pub const KIND_NAVMESH: u8 = 0x4e;
/// The navmesh bytes.
pub const NAVMESH_BYTES: usize = 4;
/// The kind octree.
pub const KIND_OCTREE: u8 = 0x4f;
/// The octree bytes.
pub const OCTREE_BYTES: usize = 20;
/// The kind orders.
pub const KIND_ORDERS: u8 = 0x50;
/// The kind stock.
pub const KIND_STOCK: u8 = 0x53;
/// The pilot stock record's version (players/input/pilot_stock.h).
pub const STOCK_VERSION: u8 = 5;
/// The kind ui.
pub const KIND_UI: u8 = 0x55;
/// The ui version.
pub const UI_VERSION: u8 = 1;
/// Relayed UI FFI calls.
pub const KIND_FFI: u8 = 0x58;
/// The ffi version.
pub const FFI_VERSION: u8 = 1;
/// The kind hybrid.
pub const KIND_HYBRID: u8 = 0x59;
/// The hybrid version.
pub const HYBRID_VERSION: u8 = 1;
/// Protocol 3 shared ID recycling report.
pub const KIND_IDS: u8 = 0x49;
/// Version of the ID reconciliation report.
pub const IDS_VERSION: u8 = 1;
/// The map activity section kind.
pub const KIND_MAPVIEW: u8 = 0x5a;
/// The mapview version.
pub const MAPVIEW_VERSION: u8 = 1;
/// The mapview op bytes.
pub const MAPVIEW_OP_BYTES: usize = 6;
/// The mapview max bytes.
pub const MAPVIEW_MAX_BYTES: usize = 25;

/// One section of a decoded blob: where it starts and how long it is; length 0 means absent.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Section {
    /// Byte offset into the blob.
    pub at: u32,
    /// Length in bytes.
    pub len: u32,
}

impl Section {
    /// C's `pointer != NULL`.
    pub fn present(self) -> bool {
        self.len != 0
    }
}

/// The sections of one blob, by kind (C's `input_sections`, with offsets in place of pointers).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Sections {
    /// The pilot.
    pub pilot: Section,
    /// The hits.
    pub hits: Section,
    /// The orders.
    pub orders: Section,
    /// The octree.
    pub octree: Section,
    /// The stock.
    pub stock: Section,
    /// The ui.
    pub ui: Section,
    /// The ffi.
    pub ffi: Section,
    /// The hybrid.
    pub hybrid: Section,
    /// The join.
    pub join: Section,
    /// The chat.
    pub chat: Section,
    /// The navmesh.
    pub navmesh: Section,
    /// The save.
    pub save: Section,
    /// The mapview.
    pub mapview: Section,
    /// Recycling report offset and length.
    pub ids: Section,
}

/// The sections to encode, as bytes (empty: absent).
#[derive(Clone, Copy, Default, Debug)]
pub struct SectionBytes<'a> {
    /// The pilot.
    pub pilot: &'a [u8],
    /// The hits.
    pub hits: &'a [u8],
    /// The orders.
    pub orders: &'a [u8],
    /// The octree.
    pub octree: &'a [u8],
    /// The stock.
    pub stock: &'a [u8],
    /// The ui.
    pub ui: &'a [u8],
    /// The ffi.
    pub ffi: &'a [u8],
    /// The hybrid.
    pub hybrid: &'a [u8],
    /// The join.
    pub join: &'a [u8],
    /// The chat.
    pub chat: &'a [u8],
    /// The navmesh.
    pub navmesh: &'a [u8],
    /// The save.
    pub save: &'a [u8],
    /// The mapview.
    pub mapview: &'a [u8],
    /// The recycling report bytes.
    pub ids: &'a [u8],
}

// ---- Hit claims ----

/// The version of a hits section, a lot: how many hits, how many ships and parts they name and the tick of the oldest,
/// then each of these once, then the hits, which say which of them they mean and how many ticks after the oldest.
pub const LOT_VERSION: u8 = 2;
/// Bytes before a lot's targets.
pub const LOT_HEAD: usize = 4;
/// Bytes of one target of a lot.
pub const LOT_TARGET: usize = 8;
/// Bytes of one hit of a lot.
pub const LOT_CLAIM: usize = 16;
/// Ticks between the oldest and the newest hit of a lot, above `WINDOW_TICKS`.
pub const LOT_SPREAD: i32 = 31;
/// Most claims in one hits section: a whole blob on one ship.
pub const CLAIMS_MAX: usize = 14;
/// One claim of the first form, bytes; that form is only read (recorded games have it).
pub const CLAIM_BYTES: usize = 26;
/// The version of the first form.
pub const CLAIM_VERSION: u32 = 1;
/// Most claims in a section of the first form.
pub const CLAIMS_OLD_MAX: usize = 8;
/// A claim by the victim's owner.
pub const INCOMING: u32 = 1;
/// A claim by the shooter's owner.
pub const OUTGOING: u32 = 2;
/// How many ticks before the sealed tick a claim may have been observed: a burst of 150 hits goes out in them.
pub const WINDOW_TICKS: u64 = 24;
/// Ticks the staging ring covers.
pub const RING: usize = 64;
/// Most slots.
pub const SLOTS: u32 = 8;
/// Most hits in one section that are named by their shot's touch (C's `hit_native/names.h`).
pub const NAMED_MAX: usize = 32;
/// Most claims staged for one tick: what comes in at one, `SLOTS` times both.
pub const STAGED_MAX: usize = SLOTS as usize * (CLAIMS_MAX + NAMED_MAX);
/// Most consumed projectile keys kept.
pub const CONSUMED_CAP: usize = 4096;
/// One unit of a claimed point, millimetres (1/8 m).
pub const POINT_UNIT_MM: i64 = 125;
/// 10 m: prediction error plus shape extent.
pub const TOLERANCE_MM: i64 = 10000;
/// The point margin mm.
pub const POINT_MARGIN_MM: i64 = 5000;
/// Plus the lookahead: the wait of a deferred shooter claim, ticks.
pub const DEFER_TICKS: u32 = 4;
/// `HitStaged.claim.flags` only (the wire byte stays 0): a deferred shooter claim.
pub const STAGED_DEFERRED: u32 = 0x100;
/// "HITCLM1V"
pub const DOMAIN: u64 = 0x484954434c4d3156;
/// The projectile domain.
pub const PROJECTILE_DOMAIN: u64 = 0x50524f4a4b455931;

x4::c_enum! {
    /// Whose claim counts when a player hits a player.
    pub Policy: i32 {
        /// The shooter's owner decides.
        SHOOTER = 1,
        /// The victim's owner decides (the shooter's claim waits for it).
        VICTIM = 2,
        /// The first valid claim decides.
        FIRST = 3,
    }
}

x4::c_enum! {
    /// What became of a claim (an index into the counters and the result names).
    pub Verdict: u32 {
        /// Applied.
        ACCEPTED = 0,
        /// Too late to apply.
        REFUSED_LATE = 1,
        /// Observed too long before.
        REFUSED_FAR = 2,
        /// No such projectile.
        REFUSED_PROJECTILE = 3,
        /// The projectile was consumed already.
        REFUSED_CONSUMED = 4,
        /// No such target.
        REFUSED_TARGET = 5,
        /// The claimant does not own the claimed side.
        REFUSED_OWNER = 6,
        /// A ship cannot hit its own shot.
        REFUSED_SELF = 7,
        /// The point is outside the target.
        REFUSED_POINT = 8,
        /// The impact is too far from the projectile.
        REFUSED_DISTANCE = 9,
        /// The policy refuses this player-versus-player claim.
        REFUSED_PVP = 10,
        /// The native hit did not apply.
        REFUSED_APPLY = 11,
        /// Waits for the victim's own claim.
        DEFERRED = 12,
    }
}

/// How many verdicts there are.
pub const RESULTS: usize = 13;

/// One claim.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Claim {
    /// The kind.
    pub kind: u32,
    /// The flags.
    pub flags: u32,
    /// The observe16.
    pub observe16: u16,
    /// C's padding, always 0 (C zeroes whole structs).
    pub pad_after_observe: [u8; 6],
    /// The projectile.
    pub projectile: u64,
    /// The target.
    pub target: u64,
    /// Target-local point, 1/8 m.
    pub point: [i16; 3],
    /// C's tail padding, always 0.
    pub pad_after_point: [u8; 2],
}

/// A claim staged for its apply tick.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Staged {
    /// The claim.
    pub claim: Claim,
    /// The observe.
    pub observe: u64,
    /// The apply.
    pub apply: u64,
    /// The slot.
    pub slot: u32,
    /// The index.
    pub index: u32,
}

/// A simulated projectile (mm and mm per tick).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Projectile {
    /// The shooter.
    pub shooter: u64,
    /// The position.
    pub position: [i64; 3],
    /// The velocity.
    pub velocity: [i64; 3],
}

/// A simulated target (rows Q30, local axes in parent).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Target {
    /// The position.
    pub position: [i64; 3],
    /// The velocity.
    pub velocity: [i64; 3],
    /// The radius.
    pub radius: i64,
    /// The rows.
    pub rows: [i32; 9],
    /// C's tail padding (written by the callback's C or left as it was).
    pub pad_after_rows: [u8; 4],
}

/// The simulated state a claim is validated against: callbacks of hit_native (C's `hit_world`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct World {
    /// C's callback context, passed back unchanged.
    pub context: Opaque,
    /// 1: exists and not yet resolved natively.
    pub projectile: Option<extern "C" fn(Opaque, u64, &mut Projectile) -> i32>,
    /// 1: exists and operational.
    pub target: Option<extern "C" fn(Opaque, u64, &mut Target) -> i32>,
    /// Predicted slot ship identity, 0 none.
    pub slot_ship: Option<extern "C" fn(Opaque, u32) -> u64>,
    /// Native hit; 1 applied. The point is world millimetres.
    pub apply: Option<extern "C" fn(Opaque, &Staged, &[i64; 3]) -> i32>,
}

/// What one claim's resolution wrote down.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Outcome {
    /// The projectile.
    pub projectile: u64,
    /// The target.
    pub target: u64,
    /// The receipt.
    pub receipt: u64,
    /// The slot.
    pub slot: u32,
    /// The index.
    pub index: u32,
    /// The result.
    pub result: u32,
    /// C's tail padding, always 0.
    pub pad_after_result: [u8; 4],
}
