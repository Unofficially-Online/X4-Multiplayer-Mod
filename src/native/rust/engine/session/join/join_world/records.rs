//! The package's world records the shape checks read (C's session/join/join/records.h, field for field; c_api
//! `layouts` checks every size and offset against C). The net lane's session/join/join keeps its own mirror: a
//! module reaches another only through C names, so the types are written twice and checked twice.
use x4::Address;
use x4::c::{Opaque, c_char, c_int, c_uint, uintptr_t, void};

/// PATH: a batch vector's record (C's JOIN_PATH_KIND_MANAGER).
pub const PATH_KIND_MANAGER: u32 = 0;
/// PATH: a batch's record (C's JOIN_PATH_KIND_BATCH).
pub const PATH_KIND_BATCH: u32 = 1;
/// PATH: a batch member's record (C's JOIN_PATH_KIND_MEMBER).
pub const PATH_KIND_MEMBER: u32 = 2;
/// PATH: a new Agent's record (C's JOIN_PATH_KIND_PENDING).
pub const PATH_KIND_PENDING: u32 = 3;
/// PATH: a member without a portable ID (C's JOIN_PATH_LOCAL).
pub const PATH_LOCAL: u32 = 1;

/// The bytes of a FLIGHT record's linear model state (C's JOIN_FLIGHT_STATE).
pub const FLIGHT_STATE: usize = 204;
/// The SPLINE segments a FLIGHT record may name (C's JOIN_FLIGHT_SEGMENTS).
pub const FLIGHT_SEGMENTS: u32 = 64;
/// The SPLINE pairs a FLIGHT record may name (C's JOIN_FLIGHT_PAIRS).
pub const FLIGHT_PAIRS: u32 = 128;
/// The bytes of a SPLINE record's data (C's JOIN_FLIGHT_SEGMENT).
pub const FLIGHT_SEGMENT: usize = 0xa0;
/// The parameter pairs one SPLINE pair record holds (C's JOIN_FLIGHT_PAIRS_PER).
pub const FLIGHT_PAIRS_PER: u32 = 20;
/// FLIGHT: a model other than the linear one (C's JOIN_FLIGHT_OTHER).
pub const FLIGHT_OTHER: u32 = 1;
/// FLIGHT: a model whose state is not carried (C's JOIN_FLIGHT_UNCARRIED).
pub const FLIGHT_UNCARRIED: u32 = 4;

/// The input words of an AGENT record (C's JOIN_AGENT_VALUES).
pub const AGENT_VALUES: usize = 18;
/// The limits of its making in an AGENT record (C's JOIN_AGENT_MADE).
pub const AGENT_MADE: usize = 10;
/// The flag bytes of an AGENT record (C's JOIN_AGENT_FLAGS).
pub const AGENT_FLAGS: usize = 12;
/// The flag bytes an AGENT record uses; the rest are 0 (C's JOIN_AGENT_FLAG_COUNT, flight_1.h).
pub const AGENT_FLAG_COUNT: usize = 10;

/// The references of a ROUTE record (C's JOIN_ROUTE_REFS).
pub const ROUTE_REFS: usize = 5;
/// The carried bytes of a ROUTE record (C's JOIN_ROUTE_DATA).
pub const ROUTE_DATA: usize = 168;
/// The waypoints per vector a ROUTE head may count (C's JOIN_ROUTE_POINTS).
pub const ROUTE_POINTS: u32 = 256;
/// ROUTE: an Agent's head record (C's JOIN_ROUTE_HEAD).
pub const ROUTE_HEAD: u32 = 0;
/// ROUTE: a waypoint record (C's JOIN_ROUTE_POINT).
pub const ROUTE_POINT: u32 = 1;
/// ROUTE: the unmapped reference bits (C's JOIN_ROUTE_UNMAPPED).
pub const ROUTE_UNMAPPED: u32 = 0x1f;
/// ROUTE: a point with a sub-point (C's JOIN_ROUTE_SUB).
pub const ROUTE_SUB: u32 = 0x20;
/// ROUTE: a point's connection flag (C's JOIN_ROUTE_CONN).
pub const ROUTE_CONN: u32 = 0x40;
/// ROUTE: a sub-point's connection flag (C's JOIN_ROUTE_SUB_CONN).
pub const ROUTE_SUB_CONN: u32 = 0x80;
/// ROUTE: an Agent whose points are not carried (C's JOIN_ROUTE_OTHER).
pub const ROUTE_OTHER: u32 = 0x100;
/// ROUTE: an Agent with a linear model (C's JOIN_ROUTE_LINEAR).
pub const ROUTE_LINEAR: u32 = 0x200;
/// ROUTE: a head carrying the forced reference at data[16..24] (C's JOIN_ROUTE_FORCED).
pub const ROUTE_FORCED: u32 = 0x400;
/// ROUTE: the flags bit of an unmapped forced reference (C's JOIN_ROUTE_FORCE_BIT).
pub const ROUTE_FORCE_BIT: u32 = 11;
/// ROUTE: the forced reference had no portable ID (C's JOIN_ROUTE_FORCE_UNMAPPED).
pub const ROUTE_FORCE_UNMAPPED: u32 = 1 << ROUTE_FORCE_BIT;
/// ROUTE: where a head's data holds the forced reference (C's JOIN_ROUTE_FORCE_AT).
pub const ROUTE_FORCE_AT: usize = 16;
/// Package flag: AGCB's probe banks in read/write order with portable targets (C's JOIN_FLAG_PROBE_ROLES,
/// native_gate_join_probe_roles).
pub const FLAG_PROBE_ROLES: u32 = 2;
/// Package flag: ANIT payloads mark a verified first fence tick (C's JOIN_FLAG_FENCE_TICKS).
pub const FLAG_FENCE_TICKS: u32 = 4;
/// Package flag: ANIT storage payloads name their ship and storage by 1-based IDS positions (C's
/// JOIN_FLAG_STORAGE_TICKS).
pub const FLAG_STORAGE_TICKS: u32 = 8;

/// The flight parameter slots of a PARAM record (C's JOIN_PARAM_ROLES).
pub const PARAM_ROLES: usize = 3;
/// The bytes of one PARAM slot block (C's JOIN_PARAM_SLOT).
pub const PARAM_SLOT: usize = 0x180;
/// The vectors of a DOCK record (C's JOIN_DOCK_VECTORS).
pub const DOCK_VECTORS: usize = 14;

/// The carried model bytes of a STEER record (C's JOIN_STEER_MODEL).
pub const STEER_MODEL: usize = 592;
/// The carried bytes of one STEER behaviour (C's JOIN_STEER_STATE).
pub const STEER_STATE: usize = 96;
/// STEER: behaviour 0's class is not carried (C's JOIN_STEER_UNCARRIED0; behaviour 1's is the next bit).
pub const STEER_UNCARRIED0: u32 = 4;
/// STEER: the path's points are not carried (C's JOIN_STEER_POINTS).
pub const STEER_POINTS: u32 = 16;

/// The bytes of a SOLVER record's block (C's JOIN_SOLVER_BYTES).
pub const SOLVER_BYTES: usize = 0x18f60;
/// The pointer list of a SOLVER record (C's JOIN_SOLVER_POINTERS).
pub const SOLVER_POINTERS: usize = 256;
/// SOLVER: the pointer list overflowed (C's JOIN_SOLVER_OVERFLOW).
pub const SOLVER_OVERFLOW: u32 = 2;
/// SOLVER: it names a place of X4 the saver's map does not know (C's JOIN_SOLVER_UNKNOWN).
pub const SOLVER_UNKNOWN: u32 = 4;
/// The bytes of a BULLET record's bullet (C's JOIN_BULLET_BYTES).
pub const BULLET_BYTES: usize = 0x330;
/// The bytes of a BULLET record's motion (C's JOIN_BULLET_MOTION).
pub const BULLET_MOTION: usize = 0xb0;
/// The bytes of a BULLET record's macro name (C's JOIN_BULLET_MACRO).
pub const BULLET_MACRO: usize = 64;
/// BULLET: no shooter (C's JOIN_BULLET_NO_SHOOTER).
pub const BULLET_NO_SHOOTER: u32 = 1;
/// BULLET: no macro name (C's JOIN_BULLET_NO_MACRO).
pub const BULLET_NO_MACRO: u32 = 2;
/// BULLET: no motion (C's JOIN_BULLET_NO_MOTION).
pub const BULLET_NO_MOTION: u32 = 4;
/// BULLET: the motion holds the beam's own controller's words (C's JOIN_BULLET_BEAM).
pub const BULLET_BEAM: u32 = 8;

/// The bytes of a GRAV record's unit (C's JOIN_GRAV_BYTES).
pub const GRAV_BYTES: usize = 0xc8;
/// The contact lists of a GRAV record (C's JOIN_GRAV_LISTS).
pub const GRAV_LISTS: usize = 4;
/// GRAV: an active unit (C's JOIN_GRAV_ACTIVE).
pub const GRAV_ACTIVE: u32 = 1;
/// GRAV: a unit whose contacts are not carried (C's JOIN_GRAV_UNCARRIED).
pub const GRAV_UNCARRIED: u32 = 2;
/// GRAVC: a contact without a portable ID (C's JOIN_GRAVC_UNMAPPED).
pub const GRAVC_UNMAPPED: u32 = 1;
/// GRAVS: a sector's record (C's JOIN_GRAVS_SECTOR).
pub const GRAVS_SECTOR: u32 = 2;
/// GRAVS: the round-robin cursor (C's JOIN_GRAVS_CURSOR).
pub const GRAVS_CURSOR: u32 = 3;
/// GRAVS: behind the cursor, the key of one sector of its round (C's JOIN_GRAVS_LISTED).
pub const GRAVS_LISTED: u32 = 4;
/// GRAVS: a source without a portable ID (C's JOIN_GRAVS_UNMAPPED).
pub const GRAVS_UNMAPPED: u32 = 1;
/// GRAVS: a sector the factor pass saw (C's JOIN_GRAVS_SEEN).
pub const GRAVS_SEEN: u32 = 2;

/// The bytes of a SPLM record's model (C's JOIN_SPLM_BYTES).
pub const SPLM_BYTES: usize = 0x4c0;
/// The entries per deque a SPLM record may count (C's JOIN_SPLM_ENTRIES).
pub const SPLM_ENTRIES: u32 = 64;
/// SPLM: the model holds requests (C's JOIN_SPLM_REQUESTS).
pub const SPLM_REQUESTS: u32 = 1;
/// SPLM: the model is not carried (C's JOIN_SPLM_UNCARRIED).
pub const SPLM_UNCARRIED: u32 = 2;
/// SPLME: the entry owns a spline (C's JOIN_SPLME_SPLINE).
pub const SPLME_SPLINE: u32 = 1;
/// GRAVN: a zone group without neighbours (C's JOIN_GRAVN_NONE).
pub const GRAVN_NONE: u32 = 4;
/// GRAVP: the record holds a pose (C's JOIN_GRAVP_PRESENT).
pub const GRAVP_PRESENT: u32 = 1;
/// GRAVQ: a source without a portable ID (C's JOIN_GRAVQ_UNMAPPED).
pub const GRAVQ_UNMAPPED: u32 = 1;

/// The bytes of a JOBE record's cursor (C's JOIN_JOBE_CURSOR).
pub const JOBE_CURSOR: usize = 112;
/// EVQT: a source without any ID (C's JOIN_EVQT_UNMAPPED).
pub const EVQT_UNMAPPED: u32 = 1;
/// EVQT: a source by its runtime ID (C's JOIN_EVQT_RUNTIME).
pub const EVQT_RUNTIME: u32 = 2;
/// EVQT: the second record of an NPC created or a turret folded event (C's JOIN_EVQT_PAYLOAD).
pub const EVQT_PAYLOAD: u32 = 4;
/// The children a VIEWK record may count (C's JOIN_VIEWK_CHILDREN).
pub const VIEWK_CHILDREN: u32 = 65536;
/// VIEWK: a child without a portable ID (C's JOIN_VIEWK_UNMAPPED).
pub const VIEWK_UNMAPPED: u32 = 1;
/// VIEWK: the children could not be read (C's JOIN_VIEWK_UNREAD).
pub const VIEWK_UNREAD: u32 = 2;
/// VIEWK: the view flags that are pending (C's JOIN_VIEWK_PENDING).
pub const VIEWK_PENDING: u32 = 7;
/// The most VIEWK records one capture writes (C's JOIN_VIEWK_MAX).
pub const VIEWK_MAX: u32 = 400_000;
/// LIVEF: the transform publication's static bit (C's JOIN_LIVEF_BITS).
pub const LIVEF_BITS: u32 = 0x20;
/// The bytes of a NAVC record's cache (C's `cache[0x60]`).
pub const NAVC_BYTES: usize = 0x60;
/// The bytes of an IKV record's joint state: value, time, rate, target (C's JOIN_IKV_STATE).
pub const IKV_STATE: usize = 24;
/// The most groups of one skeleton (C's JOIN_IKV_GROUPS) ...
pub const IKV_GROUPS: usize = 16;
/// ... and joints of one group (C's JOIN_IKV_JOINTS).
pub const IKV_JOINTS: usize = 64;
/// The stage keys an ANIS record keeps (C's JOIN_ANIS_KEYS).
pub const ANIS_KEYS: usize = 8;
/// The bytes of an NPCA record's activation stamps (C's JOIN_NPCA_BYTES).
pub const NPCA_BYTES: usize = 48;
/// GRAVD: the ship has no cached parent (C's JOIN_GRAVD_NONE).
pub const GRAVD_NONE: u32 = 1;
/// GRAVD: the parent has no portable ID (C's JOIN_GRAVD_UNMAPPED).
pub const GRAVD_UNMAPPED: u32 = 2;
/// GRAVB: the mapped bounds maps by role: read buffer, write buffer, base (C's JOIN_GRAVB_ROLES).
pub const GRAVB_ROLES: usize = 3;
/// VIEWF: the component was in flight (the second attention word's bit; C's JOIN_VIEWF_INFLIGHT).
pub const VIEWF_INFLIGHT: u32 = 0x8000_0000;
/// VIEWF: published attention below this keeps the session's view (C's JOIN_VIEWF_KEEP).
pub const VIEWF_KEEP: u32 = 3;
/// The access points a HWCF highway may hold (C's JOIN_HWCF_MAX).
pub const HWCF_MAX: u16 = 256;

/// HEALTH: the record names a shield group (C's JOIN_HEALTH_SHIELD).
pub const HEALTH_SHIELD: u32 = 1;
/// HEALTH: the group read as completely recharged (C's JOIN_HEALTH_FULL).
pub const HEALTH_FULL: u32 = 2;
/// SHIELD: the group has modifiers (C's JOIN_SHIELD_MODS_PRESENT).
pub const SHIELD_MODS_PRESENT: u32 = 1;

/// A HEALTH record: a destructible's hull and its shield group's value and changed time.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HealthRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The hull (the double's bits).
    pub hull: u64,
    /// The shield group's value (the double's bits).
    pub value: u64,
    /// The shield group's changed time (the double's bits).
    pub changed: u64,
    /// The shield group's maximum (the double's bits).
    pub maximum: u64,
    /// HEALTH_* bits.
    pub flags: u32,
    /// The shield group's shield count.
    pub count: u32,
}

/// A POSE record: a pure-transform controller's pose lanes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PoseRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The controller's vtable RVA.
    pub kind: u32,
    /// The pose form (1, 2 or 3).
    pub form: u32,
    /// Four vectors of three floats (the bits).
    pub xyz: [u32; 12],
}

/// A SHIELD record: a shield group's census fields beyond value and changed time.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ShieldRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The recharge delay (the double's bits).
    pub delay: u64,
    /// The recharge rate (the float's bits).
    pub rate: u32,
    /// The recharge factor (the float's bits).
    pub factor: u32,
    /// The modifiers' three factors (the floats' bits; 1.0 each without modifiers).
    pub mods: [u32; 3],
    /// SHIELD_MODS_PRESENT.
    pub flags: u32,
}

/// One pathing state bank of a NAV record, by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavBank {
    /// Six vectors' x, y and z lanes (the floats' bits).
    pub xyz: [u32; 18],
    /// The bank's two references by portable key.
    pub refs: [u64; 2],
    /// The arrival time's bits.
    pub eta: u64,
    /// The pending entry's reference by portable key.
    pub pending_ref: u64,
    /// The pending entry's count.
    pub pending_count: u64,
    /// The bank's mode word.
    pub mode: u32,
    /// The arrived byte.
    pub arrived: u8,
    /// The notified byte.
    pub notified: u8,
    /// The layer byte.
    pub layer: u8,
    /// What the pending entry resolved to (world_nav's NULL, SAVED or UNKNOWN).
    pub pending_state: u8,
}

/// A NAV record: a navigation controller's dues and cursor, and both pathing state banks by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The refresh due's bits.
    pub refresh: u64,
    /// The parameter due's bits.
    pub params_due: u64,
    /// The probe due's bits (0 while the probe is off).
    pub probe_due: u64,
    /// The cursor as a relation: 0 on the read bank, 1 on the write bank, 2 past both.
    pub relation: u32,
    /// The parameter switch byte.
    pub params_on: u8,
    /// The probe switch byte.
    pub probe_on: u8,
    /// Per role: a reference without a portable key (bits 0, 1) or an unknown pending entry (bit 2).
    pub flags: u8,
    /// 0 (C's pad).
    pub pad: u8,
    /// The read bank, then the write bank.
    pub bank: [NavBank; 2],
}

impl NavRecord {
    /// All zero (C's memset).
    pub const ZERO: NavRecord = NavRecord {
        portable: 0,
        refresh: 0,
        params_due: 0,
        probe_due: 0,
        relation: 0,
        params_on: 0,
        probe_on: 0,
        flags: 0,
        pad: 0,
        bank: [NavBank::ZERO; 2],
    };
}

impl NavBank {
    /// All zero (C's memset).
    pub const ZERO: NavBank = NavBank {
        xyz: [0; 18],
        refs: [0; 2],
        eta: 0,
        pending_ref: 0,
        pending_count: 0,
        mode: 0,
        arrived: 0,
        notified: 0,
        layer: 0,
        pending_state: 0,
    };
}

/// The vectors of each bank a NAVT record carries beyond NAV's six (C's JOIN_NAVT_VECTORS).
pub const NAVT_VECTORS: usize = 5;

/// A NAVT record: the banks' vectors NAV leaves out, x, y and z lanes by role.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavtRecord {
    /// The object's portable key.
    pub portable: u64,
    /// Per role, five vectors' x, y and z lanes (the floats' bits).
    pub xyz: [[u32; NAVT_VECTORS * 3]; 2],
}

/// An ATTN record: an object's attention level and due.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AttnRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The attention due's bits.
    pub due: u64,
    /// The attention level.
    pub level: u32,
    /// JOIN_ATTN_* bits.
    pub flags: u32,
}

/// A KEYS record: one key of a gate module's first-call table.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeyRecord {
    /// The key.
    pub key: u64,
    /// KEYS_* of the table.
    pub table: u32,
    /// The actor (1-based) of the per-actor tables, else 0.
    pub actor: u32,
}

/// KEYS: attention's all-objects table (C's JOIN_KEYS_ATTENTION_ALL).
pub const KEYS_ATTENTION_ALL: u32 = 1;
/// KEYS: the navigation probe table (C's JOIN_KEYS_NAV_PROBE).
pub const KEYS_NAV_PROBE: u32 = 2;
/// KEYS: the navigation parameter table (C's JOIN_KEYS_NAV_PARAMS).
pub const KEYS_NAV_PARAMS: u32 = 3;
/// KEYS: an actor's attention start (C's JOIN_KEYS_ATTENTION_ACTOR).
pub const KEYS_ATTENTION_ACTOR: u32 = 4;
/// KEYS: an actor's navigation start (C's JOIN_KEYS_NAV_ACTOR).
pub const KEYS_NAV_ACTOR: u32 = 5;

/// A REGION record: one damage field's pass times.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RegionRecord {
    /// The region's portable key.
    pub region: u64,
    /// The last pass time's bits.
    pub last: u64,
    /// The next pass time's bits.
    pub due: u64,
    /// The field's index in the region's field list.
    pub field: u32,
    /// 0.
    pub flags: u32,
}

/// The pointers tying a ship to its controller and pathing agent (C's world_nav_links, session/world_nav).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavLinks {
    /// The ship.
    pub object: usize,
    /// The ship's vtable.
    pub object_vtable: usize,
    /// The ship's movement controller.
    pub controller: usize,
    /// The controller's vtable.
    pub vtable: usize,
    /// The controller's owner.
    pub owner: usize,
    /// The agent's state banks.
    pub slots: usize,
    /// The agent's second bank pair.
    pub params: usize,
    /// The pathing agent.
    pub agent: usize,
    /// The agent's probe block.
    pub commands: usize,
    /// The agent's pending entries.
    pub pending: usize,
    /// The agent's owner.
    pub agent_owner: usize,
    /// The ship's runtime ID.
    pub runtime: u64,
    /// The ship's attention level.
    pub attention: u32,
    /// X4's selector of the bank read this step.
    pub read: u32,
    /// X4's selector of the bank written this step.
    pub write: u32,
    /// C's tail padding.
    pub pad: [u8; 4],
}

/// The bytes of one pathing state bank (C's WORLD_NAV_BANK_BYTES).
pub const NAV_BANK_BYTES: usize = 0x1a0;
/// A pending entry that resolved to nothing known (C's WORLD_NAV_UNKNOWN).
pub const NAV_UNKNOWN: u8 = 2;

/// One ship's navigation state as world_nav reads it (C's world_nav_snapshot).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavSnapshot {
    /// The links the state was read through.
    pub links: NavLinks,
    /// The controller's refresh block and parameter block.
    pub nav: [u8; 21],
    /// The agent's two pathing banks.
    pub banks: [[u8; NAV_BANK_BYTES]; 2],
    /// C's padding before `pending`.
    pub pad: [u8; 3],
    /// The two pending entries: a runtime ID and a count each.
    pub pending: [[u64; 2]; 2],
    /// The pending entries resolved to portable keys.
    pub saved: [u64; 2],
    /// Each bank's two references resolved to portable keys.
    pub bank_saved: [[u64; 2]; 2],
    /// What each pending entry resolved to.
    pub states: [u8; 2],
    /// C's tail padding.
    pub tail: [u8; 6],
}

impl NavSnapshot {
    /// All zero (world_nav_take's memset).
    pub const ZERO: NavSnapshot = NavSnapshot {
        links: NavLinks {
            object: 0,
            object_vtable: 0,
            controller: 0,
            vtable: 0,
            owner: 0,
            slots: 0,
            params: 0,
            agent: 0,
            commands: 0,
            pending: 0,
            agent_owner: 0,
            runtime: 0,
            attention: 0,
            read: 0,
            write: 0,
            pad: [0; 4],
        },
        nav: [0; 21],
        banks: [[0; NAV_BANK_BYTES]; 2],
        pad: [0; 3],
        pending: [[0; 2]; 2],
        saved: [0; 2],
        bank_saved: [[0; 2]; 2],
        states: [0; 2],
        tail: [0; 6],
    };
}

/// A PATH record: one entry of the pathing manager's batches.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PathRecord {
    /// A member's owner's portable key (0 for the other kinds and for local members).
    pub portable: u64,
    /// PATH_KIND_*.
    pub kind: u32,
    /// The batch vector (0 or 1).
    pub vector: u32,
    /// A vector's batch count, else the batch's index.
    pub batch: u32,
    /// A member's place, a batch's cursor.
    pub position: u32,
    /// A vector's round-robin index, a batch's member count.
    pub value: u32,
    /// A batch's flag byte, a member's PATH_LOCAL.
    pub flags: u32,
}

/// A FLIGHT record: a navigation Agent's flight control model.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FlightRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The model's kind (its vtable's RVA, or 1 for none).
    pub kind: u32,
    /// FLIGHT_* bits.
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

/// A SPLINE record: one Bezier segment or one block of parameter pairs.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SplineRecord {
    /// The owner's portable key.
    pub portable: u64,
    /// 0 a segment, 1 pairs (SPLMSEG: list * 2 + those).
    pub part: u32,
    /// Its index (SPLMSEG: the entry << 16 | the index).
    pub index: u32,
    /// The bytes.
    pub data: [u8; FLIGHT_SEGMENT],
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
    /// The pending waypoints.
    pub pending: u16,
    /// The group's members.
    pub members: u16,
    /// 1 with a formation.
    pub formation: u16,
    /// The Agent's updates since it waits for a transition (the last flag): above 10 X4 gives up.
    pub waited: u32,
    /// Its limits when X4 made it (how far it looks for obstacles, how it turns in a dogfight).
    pub made: [u32; AGENT_MADE],
}

impl AgentRecord {
    /// All zero (C's memset).
    pub const ZERO: AgentRecord = AgentRecord {
        portable: 0,
        value: [0; AGENT_VALUES],
        flag: [0; AGENT_FLAGS],
        waypoints: 0,
        pending: 0,
        members: 0,
        formation: 0,
        waited: 0,
        made: [0; AGENT_MADE],
    };
}

/// A ROUTE record: an Agent's head or one of its waypoints.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RouteRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// ROUTE_HEAD or ROUTE_POINT.
    pub kind: u32,
    /// The waypoint vector (0 applied, 1 pending, 2 STEERPT).
    pub list: u16,
    /// The waypoint's index.
    pub index: u16,
    /// ROUTE_* bits; the low ones mark references without a portable ID.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The references as portable IDs (C's ref).
    pub refs: [u64; ROUTE_REFS],
    /// The carried bytes (a head: its two counts first).
    pub data: [u8; ROUTE_DATA],
}

/// A PARAM record: an Agent's three flight parameter slots.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParamRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// Bit k: slot k's ID had no portable ID.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The slot blocks by role.
    pub slot: [[u8; PARAM_SLOT]; PARAM_ROLES],
}

/// A DOCK record: a dock or undock movement controller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DockRecord {
    /// The controller's portable key.
    pub portable: u64,
    /// The controller's vtable RVA.
    pub kind: u32,
    /// 0.
    pub flags: u32,
    /// The movement's time bits.
    pub time: u64,
    /// The animation.
    pub animation: u32,
    /// The two option bytes (0 or 1).
    pub option: [u8; 2],
    /// 0 (C's reserved).
    pub reserved: u16,
    /// The vectors' x, y, z bits.
    pub xyz: [u32; DOCK_VECTORS * 3],
}

/// A STEER record: a steering flight control model and its two behaviours.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SteerRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The unmapped ID bits and STEER_* bits.
    pub flags: u32,
    /// The model's vtable RVA.
    pub kind: u32,
    /// The two IDs as portable IDs (C's ref).
    pub refs: [u64; 2],
    /// The behaviours' vtable RVAs (0 none).
    pub behaviour: [u32; 2],
    /// The path's points.
    pub points: u16,
    /// The avoidance cache's contacts (counted only).
    pub contacts: u16,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The model's carried bytes.
    pub model: [u8; STEER_MODEL],
    /// Each behaviour's carried bytes.
    pub state: [[u8; STEER_STATE]; 2],
}

/// The carried bytes of an UNDK record (C's JOIN_UNDK_BYTES).
pub const UNDK_BYTES: usize = 0xc8;

/// An UNDK record: a steering model's active undock behaviour, its runtime ID and image pointers made portable.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UndkRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The behaviour's runtime ID as a portable ID (C's ref).
    pub reference: u64,
    /// Bit 0 marks an unmapped ID. Bits 1..4 describe the two embedded pointers. Bit 5 selects docking.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The behaviour's bytes from +0x10 (its ID 0, its image pointers as RVAs).
    pub state: [u8; UNDK_BYTES],
}

/// A SOLVER record: an Agent's motion solver, its pointers made relative.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SolverRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// SOLVER_* bits.
    pub flags: u32,
    /// The solver's kind.
    pub kind: u32,
    /// The pointer list's length.
    pub pointers: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// (offset / 8) << 1 | image, in offset order.
    pub pointer: [u32; SOLVER_POINTERS],
    /// The block.
    pub data: [u8; SOLVER_BYTES],
}

/// A BULLET record: one projectile in flight at T.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BulletRecord {
    /// The zone's portable key (or its runtime ID with the top bit).
    pub zone: u64,
    /// The shooter's portable key.
    pub shooter: u64,
    /// Its place in the zone.
    pub position: u32,
    /// The zone's count of bullets before it.
    pub index: u32,
    /// BULLET_* bits.
    pub flags: u32,
    /// The motion controller's kind.
    pub motion_kind: u32,
    /// The macro's name (C's macro).
    pub macro_name: [c_char; BULLET_MACRO],
    /// The bullet's bytes.
    pub bullet: [u8; BULLET_BYTES],
    /// The motion's bytes.
    pub motion: [u8; BULLET_MOTION],
}

/// A GRAV record: one Gravidar unit.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravRecord {
    /// The owner's portable key.
    pub portable: u64,
    /// The unit's vtable RVA.
    pub kind: u32,
    /// GRAV_* bits.
    pub flags: u32,
    /// The GRAVC records of each contact list.
    pub count: [u32; GRAV_LISTS],
    /// The unit's bytes.
    pub unit: [u8; GRAV_BYTES],
}

/// A GRAVC record: one contact of a unit's list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravcRecord {
    /// The unit's owner's portable key.
    pub portable: u64,
    /// The list.
    pub list: u32,
    /// Its place in the list.
    pub index: u32,
    /// The contact's portable key (a dead one's runtime ID).
    pub contact: u64,
    /// GRAVC_* bits.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// A GRAVS record: an active source, a sector's deadline or the cursor.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravsRecord {
    /// The source's or sector's portable key.
    pub portable: u64,
    /// A sector's deadline bits, the cursor's place.
    pub value: u64,
    /// GRAVS kind (pending, current, sector, cursor).
    pub kind: u32,
    /// Its place (the cursor: the list's length).
    pub index: u32,
    /// GRAVS_* bits.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// A SPLM record: one spline flight control model.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SplmRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// SPLM_* bits.
    pub flags: u32,
    /// Each deque's entries.
    pub entries: [u32; 2],
    /// The request count.
    pub requests: u32,
    /// Each embedded spline's segments.
    pub segments: [u32; 2],
    /// Each embedded spline's pairs.
    pub pairs: [u32; 2],
    /// 0 (C's reserved).
    pub reserved: [u32; 2],
    /// The model's bytes.
    pub model: [u8; SPLM_BYTES],
}

/// A SPLME record: one deque entry and the spline it owns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SplmeRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// The deque.
    pub list: u32,
    /// Its place.
    pub index: u32,
    /// SPLME_* bits.
    pub flags: u32,
    /// The spline's segments.
    pub segments: u32,
    /// The spline's pairs.
    pub pairs: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The entry's bytes (its vtable 0).
    pub entry: [u8; 0x50],
    /// The spline's bytes.
    pub spline: [u8; 0x50],
}

/// A GRAVN record: one neighbour of a Gravidar zone group.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravnRecord {
    /// The sector's portable key.
    pub sector: u64,
    /// The zone's portable key.
    pub zone: u64,
    /// The neighbour's portable key (0 with GRAVN_NONE).
    pub neighbour: u64,
    /// GRAVN_* bits.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// A GRAVP record: a published view cache pose.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravpRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The view (0 or 1).
    pub rel: u32,
    /// GRAVP_* bits.
    pub flags: u32,
    /// The pose's bytes.
    pub pose: [u8; 0x40],
}

/// A GRAVQ record: one post of the worker's private command list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravqRecord {
    /// The source's portable key.
    pub portable: u64,
    /// Its place in the list.
    pub index: u32,
    /// The event's kind.
    pub kind: u32,
    /// GRAVQ_* bits.
    pub flags: u32,
    /// The event's word.
    pub event: u32,
    /// The post's time bits.
    pub time: u64,
    /// The post's two words.
    pub q: [u64; 2],
}

/// A JOBE record: the job engine's schedule at T.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JobeRecord {
    /// The last pass's time bits.
    pub last: u64,
    /// JOBE bits.
    pub flags: u32,
    /// The cursor's length.
    pub len: u32,
    /// The cursor's printable characters, 0 behind them.
    pub cursor: [c_char; JOBE_CURSOR],
}

/// An EVQT record: one event waiting in its source at T.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EvqtRecord {
    /// The source's portable key (with EVQT_RUNTIME its runtime ID; with EVQT_PAYLOAD the NPC's or turret's).
    pub portable: u64,
    /// The event's class: its vtable's 9.00 RVA.
    pub cls: u32,
    /// The class's type ID (C's type).
    pub event_type: u32,
    /// Its place among the source's events.
    pub index: u32,
    /// EVQT_* bits.
    pub flags: u32,
    /// The event's time bits.
    pub time: u64,
}

/// The type-19 listeners one inspection keeps (C's JOIN_ANIT_LIMIT).
pub const ANIT_LIMIT: usize = 8;

/// One inspected type-19 listener (C's join_anit_listener, native_gate_join_storage_ticks).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnitListener {
    /// The state key it waits for (0: an unknown class).
    pub key: u64,
    /// A fence's or storage listener's ship, portable.
    pub target: u64,
    /// A storage listener's storage, portable.
    pub storage: u64,
    /// A storage or retrieval listener's bay, portable.
    pub bay: u64,
    /// The ship's runtime ID as read.
    pub ship_id: u64,
    /// The storage's runtime ID as read.
    pub storage_id: u64,
    /// Its vtable's 9.00 RVA.
    pub cls: u32,
    /// Bits 1 target, 2 storage, 4 bay: unread, or a runtime ID without a portable key.
    pub missing: u32,
}

/// A source's type-19 listeners in order and a bay's state (C's join_anit_list).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnitList {
    /// The listeners, `count` of them.
    pub item: [AnitListener; ANIT_LIMIT],
    /// The listeners read.
    pub count: u32,
    /// 1: the list was cut or unread.
    pub partial: u32,
    /// A bay's state (+0x368), else 0.
    pub bay_state: u32,
}

/// The joiner's runtime IDs a restored storage or retrieval listener names (C's join_anit_refs).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnitRefs {
    /// The ship (0 for a retrieval).
    pub ship: u64,
    /// The storage (0 for a retrieval).
    pub storage: u64,
    /// The bay.
    pub bay: u64,
}

/// A GRAVD record: a ship's cached parent in one view.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravdRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// The parent's portable key (0 with a flag).
    pub parent: u64,
    /// The view (0 or 1).
    pub rel: u32,
    /// GRAVD bits (none or unmapped).
    pub flags: u32,
}

/// A GRAVB record: one sector's mapped bounds in one of the Gravidar's maps.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GravbRecord {
    /// The sector's portable key.
    pub portable: u64,
    /// The map's role (read buffer, write buffer, base).
    pub role: u32,
    /// x, y, r (the bits of three floats).
    pub v: [u32; 3],
}

/// A VIEWL record: an object's live view and player view flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewlRecord {
    /// The object's portable key.
    pub portable: u64,
    /// In the live view (0 or 1).
    pub live: u8,
    /// In the player view (0 or 1).
    pub player: u8,
    /// 0 (C's pad).
    pub pad: [u8; 6],
}

/// A VIEWK record: a component's pending view flags and its children count.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewkRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The view (0 or 1).
    pub rel: u32,
    /// VIEWK_* bits.
    pub flags: u32,
    /// The pending view flags.
    pub vflags: u32,
    /// Its VIEWKC records.
    pub count: u32,
}

/// A VIEWKC record: one published child.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewkcRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The child's portable key (0 unmapped).
    pub child: u64,
    /// The view (0 or 1).
    pub rel: u32,
    /// Its place.
    pub index: u32,
}

/// A VIEWF record: a component's view flag words and published attention, both views.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewfRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The two views' flag words.
    pub flags: [u32; 2],
    /// The two views' published attention (VIEWF_INFLIGHT in the second: in flight).
    pub attention: [u32; 2],
}

/// A VIEWP record: a zone-held component's settled published pose.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewpRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The pose's bytes.
    pub pose: [u8; 0x40],
}

/// A VIEWM record: a component's published motion (view block +0x50..+0x6f), the current view's and the other's.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewmRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The motion's bytes: [0] the current view's, [1] the other's.
    pub motion: [[u8; 0x20]; 2],
}

/// A SPEC record: one view cache specification entry.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpecRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The entry's kind.
    pub kind: u32,
    /// Its flags.
    pub flags: u32,
    /// Its class.
    pub klass: u32,
    /// Its cut.
    pub trunc: u32,
    /// Its interval (the bits of a double).
    pub interval: u64,
    /// Its last run's game time (the bits of a double).
    pub last: u64,
}

/// A SHOOT record: a weapon's shoot controller and shot state.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ShootRecord {
    /// The weapon's portable key.
    pub portable: u64,
    /// Its last shot time (the bits of a double).
    pub lastshot: u64,
    /// The controller's five words.
    pub ctl: [u64; 5],
    /// The controller's aim block.
    pub aim: [u8; 0x20],
    /// The controller's class (0: none of the classes).
    pub ctl_vt: u32,
    /// The weapon's three flags (0 or 1).
    pub wflags: [u8; 3],
    /// The controller's flag bits.
    pub cflags: [u8; 2],
    /// 1 when the controller was read.
    pub has_ctl: u8,
    /// 0 (C's pad).
    pub pad: [u8; 2],
    /// The controller's aim cone (the bits of a float).
    pub tol: u32,
}

/// An ATTK record: a destructible's attack times at full precision, a ship's evasion (ATTK_EVASION), or what a gun's
/// controller chose (ATTK_TARGET, ATTK_AIM), a shooter in a player's list (ATTK_NOTICED), or a gun's barrels
/// (ATTK_BARREL).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AttkRecord {
    /// The destructible's portable key.
    pub portable: u64,
    /// Its attacker's portable key (0 none); the target a gun chose; the player whose list holds the shooter.
    pub attacker: u64,
    /// attacktime, shipattacktime, intentionalattacktime (the bits of doubles); an evasion's time and value; a gun's
    /// aim point; until when a shooter does not count again; the barrel of a gun's last shot, its next barrel, 1 once it
    /// has said that it aims and 2 while its joints turn back.
    pub times: [u64; 3],
    /// Its attack method.
    pub method: u32,
    /// The kind: 0 attack times, ATTK_EVASION a ship's evasion, ATTK_TARGET and ATTK_AIM a gun's choice,
    /// ATTK_NOTICED a shooter in a player's list, ATTK_BARREL a gun's barrels.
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

/// A NAVC record: a navigation controller's cached transform and velocity.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NavcRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The cache's bytes.
    pub cache: [u8; NAVC_BYTES],
}

/// An IKV record: one IK joint's state.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IkvRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The joint's group.
    pub group: u16,
    /// Its place in the group.
    pub joint: u16,
    /// 0 (C's pad).
    pub pad: u32,
    /// Its value, time, rate and target.
    pub state: [u8; IKV_STATE],
}

/// An ANIS record: a made part animation sequence with its unit.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnisRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The sequence's place in the object's array.
    pub part: u32,
    /// Its queue's stages.
    pub stages: u16,
    /// Its flag byte.
    pub flags: u8,
    /// The listeners waiting in its unit (at most 255).
    pub pending: u8,
    /// The first stage's index in the template (u32::MAX: none).
    pub first: u32,
    /// The signature of every stage's key.
    pub sig: u32,
    /// Its start time (the bits of a double).
    pub start: u64,
    /// Its word at +0x70 as a bool.
    pub w70: u64,
    /// Its word at +0x78.
    pub w78: u64,
    /// Its word at +0x80.
    pub w80: u64,
    /// The first stages' keys.
    pub keys: [u64; ANIS_KEYS],
    /// The unit's state's key.
    pub state: u64,
    /// The unit's next state's key.
    pub next: u64,
}

/// An ANIL record: a listener waiting in a sequence's unit.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnilRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The sequence's place.
    pub part: u32,
    /// The listener's place in the unit's list.
    pub place: u16,
    /// The listener's flag byte.
    pub flag: u8,
    /// 0.
    pub reserved: u8,
    /// The listener's class RVA (0: none).
    pub cls: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// Its target's portable key (0: none).
    pub target: u64,
}

/// A HWCF record: one access point of a highway.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HwcfRecord {
    /// The highway's portable key.
    pub portable: u64,
    /// The point's place.
    pub index: u16,
    /// The highway's points (0: a highway with none, one record).
    pub count: u16,
    /// The fraction's bits.
    pub frac: u32,
}

/// One carried range of a steering model or behaviour (C's join_steer_range).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SteerRange {
    /// Its offset.
    pub at: u16,
    /// Its bytes.
    pub len: u16,
    /// 1: 16-byte groups whose x, y, z lanes are carried.
    pub vectors: u8,
}

/// A behaviour class and the ranges its constructor writes (C's join_steer_class).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SteerClass {
    /// The class's vtable RVA.
    pub vtable: u32,
    /// The ranges used.
    pub n: u32,
    /// The ranges.
    pub r: [SteerRange; 6],
}

/// The Agent times an AGTT record carries (C's JOIN_AGTT_FIELDS).
pub const AGTT_FIELDS: usize = 3;
/// The flag bytes of an AGTT record (C's JOIN_AGTT_FLAGS).
pub const AGTT_FLAGS: usize = 12;
/// The flag bytes an AGTT record uses; the rest are 0 (C's JOIN_AGTT_WAY).
pub const AGTT_WAY: usize = 5;
/// The bytes of an Agent's command and probe block (C's JOIN_AGCB_BYTES).
pub const AGCB_BYTES: usize = 0x400;
/// The bytes of one Agent result bank (C's JOIN_ARES_BANK).
pub const ARES_BANK: usize = 0x60;

/// An AGTT record: per AGENT record, the Agent's times its load resets, and how a script told it to fly.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AgttRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// Its load time, its last travel mode decision and the last one it posted (0: unread).
    pub v: [u64; AGTT_FIELDS],
    /// The kind of flight behaviour it falls back to.
    pub fly: u32,
    /// How a script told it to fly: flight assist, the final position wanted, a roll or loop under way; the rest 0.
    pub flag: [u8; AGTT_FLAGS],
}

/// An AGCB record: a pilot slot ship's Agent command and probe block, raw.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AgcbRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// The block's bytes.
    pub block: [u8; AGCB_BYTES],
}

/// A PBNK record: a pilot slot ship's Agent's two pathing state banks by role, NAV's and NAVT's fields.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PbnkRecord {
    /// The ship's portable key.
    pub portable: u64,
    /// Its flags.
    pub flags: u32,
    /// 0 (C's pad).
    pub pad: u32,
    /// The banks by role (NAV's fields).
    pub bank: [NavBank; 2],
    /// The banks' further vectors by role (NAVT's).
    pub tail: [[u32; NAVT_VECTORS * 3]; 2],
}

/// A PEND record: a component's nonzero pending view cache flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PendRecord {
    /// The component's portable key.
    pub portable: u64,
    /// The flags word.
    pub word: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An ARES record: an Agent's result banks by role, a bank's runtime ID as a portable ID.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AresRecord {
    /// The Agent's portable key.
    pub portable: u64,
    /// Each role's bank's runtime ID as a portable ID (C's ref).
    pub refs: [u64; 2],
    /// Bit k: role k's ID has no portable ID.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
    /// The banks' bytes by role, their first 8 (the runtime ID) zero.
    pub bank: [[u8; ARES_BANK]; 2],
}

/// An RCNT record: the reference count of an object the session created.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RcntRecord {
    /// The object's portable key.
    pub portable: u64,
    /// Its reference count.
    pub count: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An ECOS record: an economy object's next and last economy run.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct EcosRecord {
    /// The object's portable key.
    pub portable: u64,
    /// Its next economy run.
    pub next: f64,
    /// Its last one.
    pub last: f64,
}

/// A TRDN record: a container's next trade offer update.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TrdnRecord {
    /// The container's portable key.
    pub portable: u64,
    /// Its next trade offer update.
    pub next: f64,
}

/// An NPCA record: an active NPC's activation.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NpcaRecord {
    /// The NPC's portable key.
    pub portable: u64,
    /// 1 active, 2 it has an animation state.
    pub flags: u32,
    /// The animation state's index (its low 32 bits).
    pub index: u32,
    /// The activation's stamps.
    pub stamps: [u8; NPCA_BYTES],
}

/// The CODE record: X4's object code counter and the game's code seed (at most one record).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CodeRecord {
    /// The counter, at most 2^24.
    pub counter: u32,
    /// The seed's low 24 bits.
    pub seed: u32,
}

/// An ENGR record: an engine's boost ramp and travel ramp.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct EngrRecord {
    /// The engine's portable key.
    pub portable: u64,
    /// The time its boost factor was last integrated.
    pub ramp_time: f64,
    /// The boost ramp's word.
    pub ramp_word: u64,
    /// The time its travel factor was last integrated.
    pub travel_time: f64,
    /// The travel factor's bits.
    pub travel_factor: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// A TURT record: a weapon's next weapon-mode update.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TurtRecord {
    /// The weapon's portable key.
    pub portable: u64,
    /// Its next weapon-mode update.
    pub next: f64,
}

/// A BAYF record: a docking bay's flag where it is not 1.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BayfRecord {
    /// The bay's portable key.
    pub portable: u64,
    /// Its flag.
    pub flag: u32,
    /// 0 (C's pad).
    pub pad: u32,
}

/// An SMOV record: a wreck part's or an engine's static movement controller transform.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SmovRecord {
    /// The object's portable key.
    pub portable: u64,
    /// The controller's transform.
    pub xf: [u8; 64],
}

/// A CONN record: an NPC connection with its partner, both by owner and ID.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ConnRecord {
    /// The owner's portable key.
    pub owner: u64,
    /// The connection's ID.
    pub id: u64,
    /// The partner's owner's portable key.
    pub peer_owner: u64,
    /// The partner's ID.
    pub peer_id: u64,
}

/// The bytes of a warp destination transform (C's join_warp_rec xform).
pub const WARP_XFORM_BYTES: usize = 0x40;

/// A WARP record: a pending warp event of a source, by its place among the source's warps.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WarpRecord {
    /// The source's portable key.
    pub portable: u64,
    /// The event's due time.
    pub time: u64,
    /// The place among the source's warps.
    pub index: u32,
    /// 0 (C's flags).
    pub flags: u32,
    /// The destination transform.
    pub xform: [u8; WARP_XFORM_BYTES],
}

/// The bytes of a RESV record's box (C's JOIN_RESV_BOX_BYTES).
pub const RESV_BOX_BYTES: usize = 0x70;

/// A RESV record: one space reservation of a zone.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ResvRecord {
    /// The zone's portable key.
    pub zone: u64,
    /// The owner's portable key.
    pub owner: u64,
    /// The reservation's index.
    pub index: u64,
    /// The box's bytes (C's box).
    pub space: [u8; RESV_BOX_BYTES],
    /// The expiry.
    pub expiry: f64,
}

/// A ZREF record: one zone's entry in the zone reference table.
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

/// An OMGS record's first byte in the controller (C's JOIN_OMGS_FROM).
pub const OMGS_FROM: usize = 0x10;
/// The controller's size (C's JOIN_OMGS_SIZE).
pub const OMGS_SIZE: usize = 0x2248;
/// The bytes of an OMGS record's controller (C's JOIN_OMGS_BYTES).
pub const OMGS_BYTES: usize = OMGS_SIZE - OMGS_FROM;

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
    /// The controller's bytes from OMGS_FROM.
    pub data: [u8; OMGS_BYTES],
}

/// An LSTN record: one listener of a source's listener vector of one event type, by kind, owner and script.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LstnRecord {
    /// The source's portable key.
    pub source: u64,
    /// The listener's owner (a portable key, a vtable RVA for an unknown listener, 0 without one).
    pub owner: u64,
    /// The listener's script hash (0 without one).
    pub script: u64,
    /// The event type of the vector (C's type); LSTN_WAITING for a cue's list of waiting cues.
    pub event: u32,
    /// The listener's slot in the vector.
    pub index: u32,
    /// 1 an AIScriptContext, 2 an AICallStackContext, 3 a component, 4 a cue, 0 anything else.
    pub kind: u32,
    /// LSTN_UNMAPPED without kind or owner.
    pub flags: u32,
}

/// An SRCS record: one keyed source of a keyed script context, in the context's own order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SrcsRecord {
    /// The context's owner (a portable key).
    pub owner: u64,
    /// The context's script hash.
    pub script: u64,
    /// The source's portable key.
    pub source: u64,
    /// The context's kind (join_lstn_key's).
    pub kind: u32,
    /// The source's place in the context's list (keyed sources counted).
    pub index: u32,
    /// SRCS_UNMAPPED when the saver could not key the source.
    pub flags: u32,
    /// 0 (C's reserved).
    pub reserved: u32,
}

/// SRCS's set of listener pointers (C's join_srcs_set, open addressing on the C heap, shared with tests).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SrcsSet {
    /// The slots (C's uintptr_t *, NULL before the first add).
    pub slot: usize,
    /// The slots' count.
    pub cap: u32,
    /// The pointers held.
    pub n: u32,
}

/// A note of the gate's body clock (C's bclk_entry_t, determinism/random/move_rng; its table stays C).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BclkEntry {
    /// The person's ID (0: none).
    pub id: u64,
    /// The tick the animation ended (0: running).
    pub over_tick: u64,
    /// The animation.
    pub motion: u32,
    /// 1 when the slot holds a note.
    pub used: u32,
    /// The animation's start.
    pub start: f64,
    /// The animation's whole length.
    pub whole: f64,
    /// 1 when the note came from X4's answers.
    pub observed: u32,
    /// 1 for a note a join brought that no ask has taken yet.
    pub carried: u32,
    /// The last time seen.
    pub seen: f64,
}

impl BclkEntry {
    /// An empty slot (C's memset 0).
    pub const ZERO: Self = Self {
        id: 0,
        over_tick: 0,
        motion: 0,
        used: 0,
        start: 0.0,
        whole: 0.0,
        observed: 0,
        carried: 0,
        seen: 0.0,
    };
}

/// A BCLK record: one body clock note with its slot (the observed mark in the slot word).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BclkRecord {
    /// The person's ID.
    pub id: u64,
    /// The tick the animation ended (0: running).
    pub over_tick: u64,
    /// The animation.
    pub motion: u32,
    /// The slot, BCLK_OBSERVED when observed.
    pub slot: u32,
    /// The start's bits.
    pub start: u64,
    /// The whole length's bits.
    pub whole: u64,
}

/// A DEFR record: one post on the deferred event list at T, in list order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DefrRecord {
    /// The listener's portable key.
    pub portable: u64,
    /// The event's class RVA.
    pub cls: u32,
    /// The post's place in the list.
    pub index: u32,
    /// The due time's bits.
    pub time: u64,
    /// The arrival's stamp.
    pub stamp: u64,
    /// The return's unit word.
    pub word: u64,
    /// The trade's seller (a portable key).
    pub seller: u64,
    /// The trade's buyer (a portable key).
    pub buyer: u64,
    /// The trade's partner (a portable key).
    pub partner: u64,
    /// The arrival's amount.
    pub amount: u32,
    /// DEFR_TRADE or DEFR_UNIT.
    pub flags: u32,
}

// ---- the state records C declared without a name (join_world/types.h names them) ----

/// A level fix at level 7 or more the admission kept (C's join_attn_high_id; admit/attention.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AttnHighId {
    /// The object's portable key.
    pub portable: u64,
    /// The joiner's level.
    pub from: u32,
    /// The session's level.
    pub to: u32,
}

/// A VIEWF histogram line: a view, the joiner's and session's words, how often (C's join_viewf_hist_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewfHist {
    /// The view's relation.
    pub rel: u32,
    /// The joiner's word.
    pub have: u32,
    /// The session's word.
    pub want: u32,
    /// How often.
    pub n: u64,
}

/// The T+1 probe's linear models and counts (C's join_t1_state; agent.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct T1Probe {
    /// The listed models (a C-heap list; NULL when none).
    pub items: *mut super::agent_state::T1Item,
    /// Entries in `items`.
    pub n: u32,
    /// `items`' capacity.
    pub cap: u32,
    /// The models listed at T.
    pub listed: u32,
    /// Armed until the probe after T+1 ran.
    pub armed: c_int,
    /// The step T the probe was armed at.
    pub tick: u64,
    /// Models read again after T+1.
    pub probed: u64,
    /// Of them: a full update in that step.
    pub stepped: u64,
    /// Of them: a leg started in that step.
    pub newleg: u64,
    /// Of them: a SetState since its leg started.
    pub pending: u64,
    /// Of them: another target than at T.
    pub retarget: u64,
    /// Models gone at T+1.
    pub missing: u64,
}

/// The steering / spline Agents the T+1 probe lists at most (C's JOIN_T1X).
pub const T1X: usize = 32;
/// One T+1 row's bytes (C's sizeof join_t1x.rows[0]).
pub const T1X_ROW: usize = 300;

/// The T+1 probe's steering and spline Agents and their rows (C's join_t1x_rows; agent.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct T1Rows {
    /// The Agents' runtime IDs.
    pub runtime: [u64; T1X],
    /// The Agents' portable keys.
    pub portable: [u64; T1X],
    /// Agents listed.
    pub n: c_uint,
    /// Rows written.
    pub nrows: c_uint,
    /// The rows (gate.join_t1_row), each a C string.
    pub rows: [[c_char; T1X_ROW]; T1X],
}

/// X4's Junction calls HWCF uses: set by the pins at the first admission or by a test (C's join_hwcf_calls).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HwcfCalls {
    /// The Junction's constructor (self, fraction, highway).
    pub ctor: Option<extern "C" fn(Opaque, f32, Opaque) -> Opaque>,
    /// The Junction vector's insert (vector, at, &fraction, &highway).
    pub insert: Option<extern "C" fn(Opaque, Opaque, *const f32, *const *mut void) -> Opaque>,
    /// The Junction's destructor (self, flags).
    pub dtor: Option<extern "C" fn(Opaque, c_uint) -> Opaque>,
    /// 1 once set.
    pub pinned: c_int,
}

/// X4's allocator SMOV builds a movement with: set by the pin or by a test (C's join_smov_calls).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SmovCalls {
    /// The allocator (size, three words, alignment).
    pub alloc: Option<extern "C" fn(usize, uintptr_t, uintptr_t, uintptr_t, c_uint) -> Opaque>,
    /// 1 once set.
    pub pinned: c_int,
}

/// One OMGS mask: a controller range the capture zeroes (C's join_omgs_mask_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OmgsMask {
    /// The range's offset in the controller.
    pub at: u16,
    /// Its length.
    pub len: u16,
}

/// BUPD's class test of one vtable, once a capture (C's join_bupd_seen_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BupdSeen {
    /// The vtable.
    pub vtable: usize,
    /// 1 when its class is a build update.
    pub bupd: c_int,
}

/// A SHOOT record whose controller the joiner lacked at the admission (C's join_shoot_late_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShootLate {
    /// The weapon's runtime ID.
    pub runtime: u64,
    /// The controller's vtable (an image offset).
    pub ctl_vt: u32,
}

/// An extra created object, its highest extra ancestor and the first parent outside that set.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Extra {
    /// Local identity.
    pub runtime: u64,
    /// Key absent from the package.
    pub portable: u64,
    /// Runtime ID at the top of the extra subtree.
    pub root: u64,
    /// Local component.
    pub object: Address,
    /// Parent of the root.
    pub attach: Address,
    /// Class address, zero when the object is unavailable.
    pub vtable: usize,
}

x4::plain_struct!(Extra { runtime, portable, root, object, attach, vtable });

/// A run of extra objects after sorting by root and runtime ID.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExtraGroup {
    /// Root runtime ID.
    pub root: u64,
    /// Number of entries in the run.
    pub n: u32,
    /// Start of the run.
    pub at: u32,
}

x4::plain_struct!(ExtraGroup { root, n, at });

/// A pending shield group indexed by runtime IDs, in C's join_shgr_wait.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ShgrWait {
    /// Runtime ID of the container.
    pub container: u64,
    /// Runtime ID of the docked child.
    pub child: u64,
    /// The second group key.
    pub key: u32,
    /// Reserved, always zero.
    pub pad: u32,
    /// Shield value to restore.
    pub value: f64,
    /// Time of the last change.
    pub changed: f64,
}

/// A pending pathing agent in the placement plan (C's join_path_node, admit/path.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PathNode {
    /// Portable key of the agent's owner.
    pub key: u64,
    /// Address of the ring node.
    pub node: usize,
    /// Original position in the pending list.
    pub order: u32,
    /// One if assigned to a package record.
    pub used: u8,
    /// C tail padding, cleared by calloc.
    pub pad: [u8; 3],
}

x4::plain_struct!(PathNode { key, node, order, used, pad });
