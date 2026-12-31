//! The package's world records as the joiner's read checks them (C's records.h, field for field; c_api `layouts`
//! checks every size and offset against C): HEALTH .. AGENT of versions 2-6 and the version 13 sections.
//! The tables hold them as C wrote them; the Rust parts only read them.

/// The keys tables a KEYS record may name: 1 .. KEYS_TABLES - 1 (C's JOIN_KEYS_TABLES).
pub const KEYS_TABLES: u32 = 6;

/// The first keys table whose records name an actor (C's JOIN_KEYS_ATTENTION_ACTOR); the tables below it name none.
pub const KEYS_ATTENTION_ACTOR: u32 = 4;

/// The bytes of a FLIGHT record's linear model state (C's JOIN_FLIGHT_STATE).
pub const FLIGHT_STATE: usize = 204;

/// The Agent input words of an AGENT record (C's JOIN_AGENT_VALUES).
pub const AGENT_VALUES: usize = 18;
/// The limits of its making in an AGENT record (C's JOIN_AGENT_MADE).
pub const AGENT_MADE: usize = 10;

/// The Agent flag bytes of an AGENT record (C's JOIN_AGENT_FLAGS).
pub const AGENT_FLAGS: usize = 12;

/// The vectors of a DOCK record (C's JOIN_DOCK_VECTORS).
pub const DOCK_VECTORS: usize = 14;

/// The live publication bits a LIVEF record may set or clear (C's JOIN_LIVEF_BITS: the transform's static bit).
pub const LIVEF_BITS: u32 = 0x20;

/// The bytes of an LDC record's controller state (C's JOIN_LDC_STATE).
pub const LDC_STATE: usize = 0x71;
/// The last kind of controller an LDC record can hold (C's JOIN_LDC_ACCEL).
pub const LDC_ACCEL: u8 = 2;

/// The vectors per bank a NAVT record holds beyond NAV's (C's JOIN_NAVT_VECTORS).
pub const NAVT_VECTORS: usize = 5;

/// The times an AGTT record holds (C's JOIN_AGTT_FIELDS).
pub const AGTT_FIELDS: usize = 3;
/// The flag bytes of an AGTT record (C's JOIN_AGTT_FLAGS).
pub const AGTT_FLAGS: usize = 12;
/// The flag bytes an AGTT record uses; the rest are 0 (C's JOIN_AGTT_WAY).
pub const AGTT_WAY: usize = 5;

/// The bytes of an AGCB record's command and probe block (C's JOIN_AGCB_BYTES).
pub const AGCB_BYTES: usize = 0x400;

/// The Gravidar bound roles (C's JOIN_GRAVB_ROLES: read buffer, write buffer, base).
pub const GRAVB_ROLES: u32 = 3;

/// The bytes of an IKV record's joint state (C's JOIN_IKV_STATE).
pub const IKV_STATE: usize = 24;

/// The joint groups an IKV record may name (C's JOIN_IKV_GROUPS).
pub const IKV_GROUPS: u16 = 16;
/// ATTK: a gun's barrel numbers are below this (C's JOIN_GUN_BARRELS).
pub const GUN_BARRELS: u64 = 64;

/// The joints per group an IKV record may name (C's JOIN_IKV_JOINTS).
pub const IKV_JOINTS: u16 = 64;

/// The words of a SHPW record (C's JOIN_SHPW_WORDS).
pub const SHPW_WORDS: usize = 6;

/// The bytes of an NPCA record's activation stamps (C's JOIN_NPCA_BYTES).
pub const NPCA_BYTES: usize = 48;

/// The words of a BNDS record: five bounding structs of nine and six after them (C's JOIN_BNDS_WORDS).
pub const BNDS_WORDS: usize = 5 * 9 + 6;

/// The bytes of an OMGS record's controller (C's JOIN_OMGS_BYTES: JOIN_OMGS_SIZE 0x2248 less JOIN_OMGS_FROM 0x10).
pub const OMGS_BYTES: usize = 0x2248 - 0x10;

/// The bytes of a RESV record's box (C's JOIN_RESV_BOX_BYTES).
pub const RESV_BOX_BYTES: usize = 0x70;

/// The bytes of an UNDK record's behaviour state (C's JOIN_UNDK_BYTES).
pub const UNDK_BYTES: usize = 0xc8;

/// The stage keys an ANIS record holds (C's JOIN_ANIS_KEYS).
pub const ANIS_KEYS: usize = 8;

/// A DEFR record's flags for a trade's arrival (C's JOIN_DEFR_TRADE).
pub const DEFR_TRADE: u32 = 1;

/// A DEFR record's flags for a unit's return (C's JOIN_DEFR_UNIT).
pub const DEFR_UNIT: u32 = 2;

/// A HEALTH record: a destructible's hull and its shield group's value and changed time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HealthRecord {
    /// The destructible's portable key.
    pub portable: u64,
    /// The hull's bits.
    pub hull: u64,
    /// The shield group's value bits.
    pub value: u64,
    /// The shield group's changed time bits.
    pub changed: u64,
    /// The hull's maximum bits.
    pub maximum: u64,
    /// JOIN_HEALTH_* bits.
    pub flags: u32,
    /// The shield group's count.
    pub count: u32,
}

/// A POSE record: a pure-transform controller's pose lanes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PoseRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The controller's kind.
    pub kind: u32,
    /// The pose's form.
    pub form: u32,
    /// The pose lanes' bits.
    pub xyz: [u32; 12],
}

/// A SHIELD record: a shield group's other census fields.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShieldRecord {
    /// The shield group's portable key.
    pub portable: u64,
    /// The recharge delay's bits.
    pub delay: u64,
    /// The recharge rate's bits.
    pub rate: u32,
    /// The factor's bits.
    pub factor: u32,
    /// The modifiers' bits.
    pub mods: [u32; 3],
    /// JOIN_SHIELD_* bits.
    pub flags: u32,
}

/// One pathing state bank of a NAV or PBNK record (C's join_nav_bank).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavBank {
    /// Six vectors' bits.
    pub xyz: [u32; 18],
    /// Two references' portable keys.
    pub refs: [u64; 2],
    /// The ETA's bits.
    pub eta: u64,
    /// The pending reference's portable key.
    pub pending_ref: u64,
    /// The pending count.
    pub pending_count: u64,
    /// The bank's mode.
    pub mode: u32,
    /// Whether it arrived.
    pub arrived: u8,
    /// Whether it notified.
    pub notified: u8,
    /// Its layer.
    pub layer: u8,
    /// The pending state.
    pub pending_state: u8,
}

/// A NAV record: a navigation controller's dues and cursor, and both pathing state banks by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The refresh due's bits.
    pub refresh: u64,
    /// The parameters' due bits.
    pub params_due: u64,
    /// The probe's due bits.
    pub probe_due: u64,
    /// The relation.
    pub relation: u32,
    /// Whether the parameters' due is on.
    pub params_on: u8,
    /// Whether the probe's due is on.
    pub probe_on: u8,
    /// The record's flags.
    pub flags: u8,
    /// 0 (C's pad).
    pub pad: u8,
    /// The two banks by role.
    pub bank: [NavBank; 2],
}

/// An ATTN record: a present object's attention level and an Object's attention due.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AttnRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The due's bits.
    pub due: u64,
    /// The attention level.
    pub level: u32,
    /// JOIN_ATTN_* bits.
    pub flags: u32,
}

/// A KEYS record: one key of the gate's first-call tables.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeyRecord {
    /// The key.
    pub key: u64,
    /// The table (JOIN_KEYS_*).
    pub table: u32,
    /// The actor of an actor table, else 0.
    pub actor: u32,
}

/// A REGION record: a hazard region's damage field timers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RegionRecord {
    /// The region's portable key.
    pub region: u64,
    /// The last time's bits.
    pub last: u64,
    /// The due's bits.
    pub due: u64,
    /// The field.
    pub field: u32,
    /// 0 (C's flags).
    pub flags: u32,
}

/// A FLIGHT record: a navigation Agent's flight control model.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FlightRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The model's kind.
    pub kind: u32,
    /// JOIN_FLIGHT_* bits.
    pub flags: u32,
    /// The SPLINE segments it names.
    pub segments: u32,
    /// The SPLINE pairs it names.
    pub pairs: u32,
    /// A linear model's state.
    pub state: [u8; FLIGHT_STATE],
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// A DOCK record: a dock or undock controller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DockRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The controller's kind.
    pub kind: u32,
    /// The record's flags.
    pub flags: u32,
    /// A time's bits.
    pub time: u64,
    /// The animation.
    pub animation: u32,
    /// The options.
    pub option: [u8; 2],
    /// 0 (C's reserved).
    pub reserved: u16,
    /// The vectors' bits.
    pub xyz: [u32; DOCK_VECTORS * 3],
}

/// An AGENT record: the Agent inputs that the linear step and the Agent update read.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AgentRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The input words.
    pub value: [u32; AGENT_VALUES],
    /// The flag bytes.
    pub flag: [u8; AGENT_FLAGS],
    /// The waypoints.
    pub waypoints: u16,
    /// The pending count.
    pub pending: u16,
    /// The members.
    pub members: u16,
    /// The formation.
    pub formation: u16,
    /// The Agent's updates since it waits for a transition (the last flag): above 10 X4 gives up.
    pub waited: u32,
    /// Its limits when X4 made it (how far it looks for obstacles, how it turns in a dogfight).
    pub made: [u32; AGENT_MADE],
}

/// A VIEWF record: a component's view flags and attention the session had in flight.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewfRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The two flag words.
    pub flags: [u32; 2],
    /// The two attention words.
    pub attention: [u32; 2],
}

/// A VIEWP record: the settled published pose of a component whose cached parent is a zone.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewpRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The pose's bytes.
    pub pose: [u8; 0x40],
}

/// A VIEWM record (optional): a component's published motion (view block +0x50..+0x6f), the current view's and
/// the other's.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewmRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The motion's bytes: [0] the current view's, [1] the other's.
    pub motion: [[u8; 0x20]; 2],
}

/// An ADAPT record (optional, JOIN_SEC_ADAPT = 105): live protocol-5 adaptive window + dynamic tick-rate state at T.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AdaptRecord {
    /// Active adaptive schedule entry start tick.
    pub entry_start: u64,
    /// Next non-quiet proposal tick after T.
    pub cursor: u64,
    /// Active dynamic tick-rate epoch at T (0 if none).
    pub tick_rate_epoch: u64,
    /// Active dynamic tick-rate entry start tick at T.
    pub tick_rate_start: u64,
    /// Protocol version: 5 (adaptive) or 4 (fixed).
    pub protocol_version: u32,
    /// Adaptive window ceiling (kmax).
    pub kmax: u32,
    /// Adaptive schedule epoch at T.
    pub epoch: u32,
    /// Active window k = lag - 1 at T.
    pub k: u32,
    /// Active lag at T.
    pub lag: u32,
    /// Active pilot delay at T.
    pub pilot_delay: u32,
    /// Protocol-5 dropped slots mask at T.
    pub dropped_mask: u32,
    /// 1 if pilot delay follows lag.
    pub follows: u32,
    /// Active tick_hz at T.
    pub tick_hz: u32,
    /// Flags: bit0=adaptive, bit1=trate_armed, bit2=trate_pending, bit3=forward.
    pub flags: u32,
}

/// A SHOOT record: a weapon's shoot controller and shot state.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShootRecord {
    /// The weapon's portable key.
    pub portable: u64,
    /// The last shot's bits.
    pub lastshot: u64,
    /// The controller's words.
    pub ctl: [u64; 5],
    /// The aim's bytes.
    pub aim: [u8; 0x20],
    /// The controller's class (0: no controller).
    pub ctl_vt: u32,
    /// The weapon's flags, 0 or 1 each.
    pub wflags: [u8; 3],
    /// The controller's flags, 0 or 1 each.
    pub cflags: [u8; 2],
    /// 1 when the weapon has a controller.
    pub has_ctl: u8,
    /// 0 (C's pad).
    pub pad: [u8; 2],
    /// The controller's aim cone (0 without a controller).
    pub tol: u32,
}

/// An ATTK record: a destructible's attack throttle times at full precision, a ship's evasion (kind 1), or
/// what a gun's controller chose (kinds 2 and 3), or a shooter in a player's list (kind 4).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AttkRecord {
    /// The destructible's portable key.
    pub portable: u64,
    /// The attacker's portable key; kind 2: the target the gun chose last (0 none); kind 4: the player whose list it is.
    pub attacker: u64,
    /// The three times' bits (not all 0); kind 1: the evasion's time, its value, 0; kind 3: the aim point's four
    /// floats, 0; kind 4: until when the shooter does not count again, 0, 0; kind 5: the barrel of the gun's last shot,
    /// its next barrel, 1 once it has said that it aims and 2 while its joints turn back.
    pub times: [u64; 3],
    /// The method.
    pub method: u32,
    /// The kind: 0 attack times, 1 (C's JOIN_ATTK_EVASION) a ship's evasion, 2 (JOIN_ATTK_TARGET) a gun's chosen
    /// target, 3 (JOIN_ATTK_AIM) a gun's aim point, 4 (JOIN_ATTK_NOTICED) a shooter in a player's list, 5
    /// (JOIN_ATTK_BARREL) a gun's barrels.
    pub pad: u32,
}

/// A LIVEF record: the live publication bits to set and to clear.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LivefRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The bits to set.
    pub set: u32,
    /// The bits to clear.
    pub clear: u32,
}

/// A SPEC record: a view cache specification entry.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpecRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The entry's kind.
    pub kind: u32,
    /// The entry's flags.
    pub flags: u32,
    /// The entry's class.
    pub klass: u32,
    /// The truncation.
    pub trunc: u32,
    /// The interval's bits.
    pub interval: u64,
    /// The last time's bits.
    pub last: u64,
}

/// A NAVC record: a navigation controller's cached transform and velocity.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavcRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The cache's bytes.
    pub cache: [u8; 0x60],
}

/// A JOBS record: a job's state word, by the hash of its ID and its place in the tree.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JobsRecord {
    /// The FNV-1a hash of the job's ID.
    pub hash: u64,
    /// The state's word.
    pub value: u64,
    /// The job's place in the tree.
    pub index: u32,
    /// The active ships.
    pub active: u16,
    /// The waiting ships.
    pub waiting: u16,
}

/// A BODY record: a destructible's physics body.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BodyRecord {
    /// The destructible's portable key.
    pub portable: u64,
    /// Which body (0, 1 or 2).
    pub which: u32,
    /// The body's flags.
    pub flags: u32,
    /// The pose's bits.
    pub pose: [u32; 8],
    /// The motion's bits.
    pub motion: [u32; 23],
    /// 1 when the body moves, else 0.
    pub pad: u32,
    /// The previous pose's bits.
    pub pre: [u32; 8],
    /// The delta's bits.
    pub delta: [u32; 8],
}

/// A BUPD record: a build object's last build update time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BupdRecord {
    /// The build object's portable key.
    pub portable: u64,
    /// The last update's bits.
    pub last: u64,
}

/// An LDC record: the movement controller of an object that flies by a formula.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LdcRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The controller's fields of its kind, from the front; the rest 0.
    pub state: [u8; LDC_STATE],
    /// Which of X4's controllers (C's JOIN_LDC_SLOWING ..).
    pub kind: u8,
    /// 0 (C's pad).
    pub pad: [u8; 6],
}

/// A NAVT record: the vectors of each pathing state bank beyond NAV's six.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavtRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The vectors' bits by role.
    pub xyz: [[u32; NAVT_VECTORS * 3]; 2],
}

/// An NMESH record: one word of the nav mesh receipt.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NmeshRecord {
    /// The word.
    pub v: u64,
}

/// An AGTT record: an Agent's times the loader resets, and how a script told it to fly.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AgttRecord {
    /// The Agent's portable key (the AGENT record's at the same place).
    pub portable: u64,
    /// The times' bits.
    pub v: [u64; AGTT_FIELDS],
    /// The kind of flight behaviour it falls back to.
    pub fly: u32,
    /// How a script told it to fly: flight assist, the final position wanted, a roll or loop under way; the rest 0.
    pub flag: [u8; AGTT_FLAGS],
}

/// An AGCB record: a pilot slot ship's Agent's command and probe block.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AgcbRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The block's bytes.
    pub block: [u8; AGCB_BYTES],
}

/// A PBNK record: a pilot slot ship's Agent's two pathing state banks by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PbnkRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The record's flags (six bits).
    pub flags: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The two banks by role.
    pub bank: [NavBank; 2],
    /// NAVT's vectors by role.
    pub tail: [[u32; NAVT_VECTORS * 3]; 2],
}

/// A PEND record: a component's pending view cache flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PendRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The flags (not 0).
    pub word: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// A GRAVB record: the Gravidar's mapped bounds of one role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravbRecord {
    /// The unit's portable key.
    pub portable: u64,
    /// The role.
    pub role: u32,
    /// The sector, x, y and r words.
    pub v: [u32; 3],
}

/// A VIEWL record: an object's live view and player view flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewlRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The live view flag (0 or 1).
    pub live: u8,
    /// The player view flag (0 or 1).
    pub player: u8,
    /// 0 (C's pad).
    pub pad: [u8; 6],
}

/// An IKV record: the state of one skeleton IK joint.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IkvRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The joint's group.
    pub group: u16,
    /// The joint.
    pub joint: u16,
    /// 0 (C's pad).
    pub pad: u32,
    /// The joint's state.
    pub state: [u8; IKV_STATE],
}

/// An RCNT record: the reference count of a ship or docking bay the session created.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RcntRecord {
    /// The object's portable key (a created object's: its top bit set).
    pub portable: u64,
    /// The count (not 0).
    pub count: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An ECOS record: an economy object's next and last economy run.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EcosRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The next run.
    pub next: f64,
    /// The last run.
    pub last: f64,
}

/// An SHPW record: the words of a ship that a load leaves at their defaults.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShpwRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// The words.
    pub word: [u64; SHPW_WORDS],
}

/// A TRDN record: a container's next trade offer update.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TrdnRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The next update.
    pub next: f64,
}

/// An NPCA record: an active NPC's activation.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NpcaRecord {
    /// The NPC's portable key.
    pub portable: u64,
    /// The activation's flags (1 .. 3).
    pub flags: u32,
    /// The animation's index.
    pub index: u32,
    /// The activation's stamps.
    pub stamps: [u8; NPCA_BYTES],
}

/// A JOBG record: a job's own generator word.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JobgRecord {
    /// The FNV-1a hash of the job's ID.
    pub hash: u64,
    /// The generator word.
    pub word: u64,
}

/// A CODE record: X4's object code counter and the game's code seed.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CodeRecord {
    /// The code counter.
    pub counter: u32,
    /// The code seed.
    pub seed: u32,
}

/// An ENGR record: an engine's boost ramp and travel ramp.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EngrRecord {
    /// The engine's portable key.
    pub portable: u64,
    /// The boost ramp's time.
    pub ramp_time: f64,
    /// The boost ramp's word.
    pub ramp_word: u64,
    /// The travel ramp's time.
    pub travel_time: f64,
    /// The travel ramp's factor.
    pub travel_factor: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An SHGR record: a shield recharge group a container keeps for a docked ship.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShgrRecord {
    /// The container's portable key.
    pub container: u64,
    /// The ship's portable key.
    pub ship: u64,
    /// The group's key.
    pub key: u32,
    /// 0 or 1 (C's pad).
    pub pad: u32,
    /// The value.
    pub value: f64,
    /// The changed time.
    pub changed: f64,
}

/// A BNDS record: a station's five bounding structs and the six floats after them.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BndsRecord {
    /// The station's portable key.
    pub portable: u64,
    /// The words.
    pub word: [u32; BNDS_WORDS],
    /// 0 (C's pad).
    pub pad: u32,
}

/// An OMGS record: one of a steering ship's two omega-switched controllers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OmgsRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// Which controller (0 or 1).
    pub which: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The controller's bytes.
    pub data: [u8; OMGS_BYTES],
}

/// A RESV record: one of a zone's space reservations.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ResvRecord {
    /// The zone's portable key.
    pub zone: u64,
    /// The owner's portable key.
    pub owner: u64,
    /// The reservation's place.
    pub index: u64,
    /// The box's bytes.
    pub space: [u8; RESV_BOX_BYTES],
    /// The expiry.
    pub expiry: f64,
}

/// A CONN record: an NPC's connection with a partner.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ConnRecord {
    /// The owner's portable key.
    pub owner: u64,
    /// The connection's ID.
    pub id: u64,
    /// The partner's owner's portable key.
    pub peer_owner: u64,
    /// The partner's connection ID.
    pub peer_id: u64,
}

/// A WARP record: a pending warp event of a keyed source.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WarpRecord {
    /// The source's portable key.
    pub portable: u64,
    /// The due time's bits.
    pub time: u64,
    /// The event's place.
    pub index: u32,
    /// 0 (C's flags).
    pub flags: u32,
    /// The destination transform's bytes.
    pub xform: [u8; 0x40],
}

/// An ARES record: an Agent's result banks by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AresRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// Each bank's runtime ID as a portable key.
    pub refs: [u64; 2],
    /// JOIN_ARES_* bits.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The banks' bytes (their first word 0: no ID left in a bank).
    pub bank: [[u8; 0x60]; 2],
}

/// An LSTN record: one listener of an event source for one event type.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LstnRecord {
    /// The source's portable key.
    pub source: u64,
    /// The listener's owner's portable key.
    pub owner: u64,
    /// The listener's script.
    pub script: u64,
    /// The event type (C's `type`).
    pub event_type: u32,
    /// The listener's place.
    pub index: u32,
    /// The listener's kind (0 .. 3).
    pub kind: u32,
    /// The listener's flags (one bit).
    pub flags: u32,
}

/// An UNDK record: a steering model's active undock behaviour.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UndkRecord {
    /// The model's portable key.
    pub portable: u64,
    /// The behaviour's runtime ID as a portable key.
    pub refs: u64,
    /// The record's flags (five bits).
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The behaviour's bytes (bytes 8 .. 16, its ID, 0).
    pub state: [u8; UNDK_BYTES],
}

/// An SRCS record: one source of a keyed script context's own list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SrcsRecord {
    /// The context's owner's portable key.
    pub owner: u64,
    /// The context's script.
    pub script: u64,
    /// The source's portable key (0 exactly when unmapped).
    pub source: u64,
    /// The source's kind (1 .. 3).
    pub kind: u32,
    /// The source's place.
    pub index: u32,
    /// The record's flags (1: unmapped).
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// An FOBJ record: one object of a region field's spawned-object list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FobjRecord {
    /// The region's portable key.
    pub region: u64,
    /// The object's portable key (0 exactly when unmapped).
    pub object: u64,
    /// The field.
    pub field: u32,
    /// The object's place.
    pub index: u32,
    /// The record's flags (1: unmapped).
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// An ANIS record: a part animation sequence of an object.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AnisRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The part.
    pub part: u32,
    /// The stages (at most 64).
    pub stages: u16,
    /// The sequence's flags.
    pub flags: u8,
    /// The pending byte.
    pub pending: u8,
    /// The first index (u32::MAX without a stage).
    pub first: u32,
    /// The signature.
    pub sig: u32,
    /// The start's bits.
    pub start: u64,
    /// The word at +0x70 (0 or 1).
    pub w70: u64,
    /// The word at +0x78.
    pub w78: u64,
    /// The word at +0x80.
    pub w80: u64,
    /// The keys of the first stages.
    pub keys: [u64; ANIS_KEYS],
    /// The unit's state.
    pub state: u64,
    /// The unit's next.
    pub next: u64,
}

/// An ANIL record: a listener waiting in a sequence's unit.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AnilRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The part.
    pub part: u32,
    /// The listener's place.
    pub place: u16,
    /// The listener's flag.
    pub flag: u8,
    /// 0 (C's reserved).
    pub reserved: u8,
    /// The listener's class.
    pub cls: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The target's portable key.
    pub target: u64,
}

/// A ZREF record: a temporary zone's reference count and time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZrefRecord {
    /// The zone's portable key.
    pub zone: u64,
    /// The count.
    pub count: i32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The time.
    pub time: f64,
}

/// An SREF record: a script position or rotation the join save's ref writers were given.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SrefRecord {
    /// 1 rotation, 2 position.
    pub kind: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The value's bytes (a position's from 16 on 0).
    pub value: [u8; 48],
}

/// A PMOD record: a processing module's next update time and the time of its last state.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PmodRecord {
    /// The module's portable key.
    pub portable: u64,
    /// The next update's bits.
    pub next: u64,
    /// The last state's time bits.
    pub since: u64,
}

/// A NEED record: a container's resource needs head (which 0) or one of its maps' entries.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NeedRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The ware.
    pub ware: u64,
    /// The amount (0 in a head).
    pub amount: i32,
    /// 0 head, 1 or 2 a map.
    pub which: u8,
    /// A head's flags (three bits); 0 in an entry.
    pub flags: u8,
    /// 0 (C's pad).
    pub pad: u16,
}

/// An ACCT record: the account a container trades on where it is not the default.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcctRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The account (2 or more).
    pub account: u64,
}

/// A KIDS record: an object's child of one class bucket, in order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KidsRecord {
    /// The parent's portable key.
    pub parent: u64,
    /// The child's portable key.
    pub child: u64,
    /// The class bucket (below 128).
    pub bucket: u32,
    /// The child's place in the bucket, from 0.
    pub index: u32,
}

/// A DOOR record: a container whose dock doors are not set up, or whose doors' map is empty.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DoorRecord {
    /// The container's portable key.
    pub portable: u64,
    /// 1 .. 3.
    pub flags: u64,
}

/// A DRON record: a container's pending drone modes and user transport mode.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DronRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The pending drone modes.
    pub pending: [u32; 3],
    /// The user transport mode.
    pub user: u32,
}

/// A REFP record: a container's price entry whose buy or sell price has hundredths.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RefpRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The ware.
    pub ware: u64,
    /// The buy price in hundredths.
    pub buy: i64,
    /// The sell price in hundredths.
    pub sell: i64,
    /// Which entry (0 or 1).
    pub which: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An SPWN record: an object spawned from a region's field and where it came from.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpwnRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The region's portable key.
    pub region: u64,
    /// The sector's portable key (an area's only).
    pub sector: u64,
    /// The field (a field's only).
    pub field: u32,
    /// The area (an area's only).
    pub area: u32,
    /// 1 a field, 2 an area.
    pub flags: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// A DKEY record: a key of a container's dock door map.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DkeyRecord {
    /// The container's portable key.
    pub portable: u64,
    /// The key.
    pub key: u64,
}

/// A DEFR record: a post on the deferred event list, in list order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DefrRecord {
    /// The event's object's portable key.
    pub portable: u64,
    /// The event's class (its vtable's RVA).
    pub cls: u32,
    /// The post's place.
    pub index: u32,
    /// The time's bits.
    pub time: u64,
    /// The stamp (0 in a unit's return).
    pub stamp: u64,
    /// The unit's word (0 in a trade's arrival).
    pub word: u64,
    /// The seller's portable key.
    pub seller: u64,
    /// The buyer's portable key.
    pub buyer: u64,
    /// The partner's portable key.
    pub partner: u64,
    /// The amount.
    pub amount: u32,
    /// DEFR_TRADE or DEFR_UNIT.
    pub flags: u32,
}

/// A BCLK record: a note of the gate's body clock, in slot order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BclkRecord {
    /// The body's ID.
    pub id: u64,
    /// The tick it ran over at.
    pub over_tick: u64,
    /// The motion.
    pub motion: u32,
    /// The slot (the top bit: an observed note).
    pub slot: u32,
    /// The start.
    pub start: u64,
    /// The whole.
    pub whole: u64,
}

/// A TURT record: a weapon's next weapon-mode update time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurtRecord {
    /// The weapon's portable key.
    pub portable: u64,
    /// The next update.
    pub next: f64,
}

/// An SMOV record: a static movement controller of a drifting wreck's part.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SmovRecord {
    /// The part's portable key.
    pub portable: u64,
    /// The transform's bytes.
    pub xf: [u8; 64],
}

/// A BAYF record: a docking bay's flag where it is not 1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BayfRecord {
    /// The bay's portable key.
    pub portable: u64,
    /// The flag (a byte).
    pub flag: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// EVQT flag: a source without a portable ID, named by its runtime ID (C's JOIN_EVQT_RUNTIME).
pub const EVQT_RUNTIME: u32 = 2;

/// EVQT flag: a second record of an NPC created or a turret folded event, naming its NPC or turret (C's
/// JOIN_EVQT_PAYLOAD).
pub const EVQT_PAYLOAD: u32 = 4;

/// An EVQT record: one event waiting in its source at T (sorted by portable, class, time, place).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EvqtRecord {
    /// The source's portable key (with RUNTIME its runtime ID; with PAYLOAD the NPC's or turret's).
    pub portable: u64,
    /// The event's class: its vtable's 9.00 RVA.
    pub cls: u32,
    /// The class's type ID (C's type).
    pub event_type: u32,
    /// Its place among the source's events.
    pub index: u32,
    /// EVQT_RUNTIME, EVQT_PAYLOAD and the unmapped flag.
    pub flags: u32,
    /// The event's time, as its bits.
    pub time: u64,
}
