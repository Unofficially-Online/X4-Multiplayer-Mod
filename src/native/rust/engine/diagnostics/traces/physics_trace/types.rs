//! Layouts checked against the C records shared by both threads.

/// Maximum last tick for detailed rows.
pub const ROW_TICKS: u32 = 1_000_000;
/// Maximum last tick for child rows.
pub const CHILD_TICKS: u32 = 3600;
/// Identity without a portable key.
pub const NONE: u32 = 2;
/// Identity assigned at a creation boundary.
pub const CREATED: u32 = 1;
/// Step row selector.
pub const STEP: u32 = 0;
/// Body row selector.
pub const BODY: u32 = 1;
/// Contact row selector.
pub const CONTACT: u32 = 2;
/// Child row selector.
pub const CHILD: u32 = 3;
/// Entries in the step ring.
pub const STEP_RING: u64 = 8192;
/// Entries in the body ring.
pub const BODY_RING: u64 = 65536;
/// Entries in the contact ring.
pub const CONTACT_RING: u64 = 65536;
/// Entries in the child ring.
pub const CHILD_RING: u64 = 131072;
/// Pose and velocity words per body.
pub const WORDS: usize = 13;

/// Body identity, resolved on a copy when reading rows.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Identity {
    /// Runtime identity for resolution at the tick boundary.
    pub runtime: u64,
    /// Portable identity or zero.
    pub key: u64,
    /// Identity class.
    pub klass: u8,
    /// Main, second, other or unreadable record.
    pub which: u8,
}

/// One completed update of a scene.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Step {
    /// Simulation tick.
    pub tick: u64,
    /// Body manager digest.
    pub manager: u64,
    /// Body identity digest.
    pub ids: u64,
    /// Active index or its scene digest.
    pub active: u64,
    /// Body flags or their scene digest.
    pub flags: u64,
    /// Shape digest.
    pub shape: u64,
    /// Mass digest.
    pub mass: u64,
    /// State before the step.
    pub pre: u64,
    /// State after the step.
    pub post: u64,
    /// Created body identity digest.
    pub cids: u64,
    /// Created shape digest.
    pub cshape: u64,
    /// Created mass digest.
    pub cmass: u64,
    /// Created state digest before the step.
    pub cpre: u64,
    /// Created state digest after the step.
    pub cpost: u64,
    /// Unordered contact digest.
    pub cset: u64,
    /// Ordered contact digest.
    pub corder: u64,
    /// Contact digest with a created side.
    pub ccset: u64,
    /// Manager slot count.
    pub size: u64,
    /// One-based step within the tick.
    pub step: u32,
    /// Original update return value.
    pub result: u32,
    /// Readable bodies.
    pub bodies: u32,
    /// Bodies with portable keys.
    pub keyed: u32,
    /// Bodies with created keys.
    pub created: u32,
    /// Bodies without portable keys.
    pub local: u32,
    /// Invalid list entries.
    pub missing: u32,
    /// Contacts in this step.
    pub contacts: u32,
    /// Contacts with a keyed side.
    pub ckeyed: u32,
    /// Contacts with a created side.
    pub ccreated: u32,
    /// Contacts with no keyed side.
    pub clocal: u32,
    /// Contacts on other threads.
    pub cforeign: u32,
    /// Contacts in reverse identity order.
    pub flips: u32,
    /// Contacts with a sensor.
    pub sensors: u32,
    /// Manager body count.
    pub num: u32,
    /// Physics scene number.
    pub scene: u8,
    /// Determinism flag.
    pub det: u8,
}

/// Paired snapshots of a keyed body.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BodyRow {
    /// Simulation tick.
    pub tick: u64,
    /// Shape digest.
    pub shape: u64,
    /// Mass digest.
    pub mass: u64,
    /// Body identity information.
    pub id: Identity,
    /// One-based step within the tick.
    pub step: u32,
    /// Engine body identifier.
    pub body_id: u32,
    /// Active index or its scene digest.
    pub active: u32,
    /// Compound child count.
    pub children: u32,
    /// State before the step.
    pub pre: [u32; WORDS],
    /// State after the step.
    pub post: [u32; WORDS],
    /// Collision layer.
    pub layer: u16,
    /// Physics scene number.
    pub scene: u8,
    /// Motion class.
    pub motion: u8,
    /// Body flags or their scene digest.
    pub flags: u8,
}

/// A manifold with both sides in original order.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Contact {
    /// Simulation tick.
    pub tick: u64,
    /// Contact point digest.
    pub points: u64,
    /// Body identity information.
    pub id: [Identity; 2],
    /// One-based step within the tick.
    pub step: u32,
    /// Contact number in callback order.
    pub ord: u32,
    /// Engine body identifier.
    pub body_id: [u32; 2],
    /// Subshape IDs.
    pub sub: [u32; 2],
    /// Manifold origin.
    pub base: [u32; 3],
    /// Contact normal.
    pub normal: [u32; 3],
    /// Penetration depth bits.
    pub depth: u32,
    /// Element count.
    pub count: u32,
    /// Settings after the original callback.
    pub settings: [u32; 7],
    /// Motion class.
    pub motion: [u8; 2],
    /// First contact flag.
    pub added: u8,
    /// Reverse identity order.
    pub flip: u8,
    /// Sensor byte.
    pub sensor: u8,
}

/// One child of a compound shape.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Child {
    /// Simulation tick.
    pub tick: u64,
    /// Part runtime identity.
    pub part: u64,
    /// Body identity information.
    pub id: Identity,
    /// One-based step within the tick.
    pub step: u32,
    /// Zero-based child index.
    pub index: u32,
    /// Element count.
    pub count: u32,
    /// Child class RVA.
    pub klass: u32,
    /// Local pose words.
    pub pose: [u32; 6],
    /// Child user data.
    pub user: u32,
    /// Physics scene number.
    pub scene: u8,
    /// Shape type.
    pub kind: u8,
    /// Shape subtype.
    pub subtype: u8,
    /// Child header read succeeded.
    pub readable: u8,
}

/// Maximum bodies accepted in one update.
pub const BODIES: u32 = 65536;
/// Child buffer capacity.
pub const CHILDREN: u32 = 1024;
/// Maximum contact points per side.
pub const POINTS: usize = 64;
/// Additional scenes follow the three native scenes and the unknown slot.
pub const EXTRA: u32 = 15;

/// Body snapshot used by both sides of the original update call.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Body {
    /// Live body after the list ID check.
    pub body: x4::Address,
    /// Portable identity when available.
    pub id: Identity,
    /// Geometry and child order.
    pub shape: u64,
    /// Mass properties.
    pub mass: u64,
    /// Body slot with its sequence bits.
    pub body_id: u32,
    /// Active body index or the invalid sentinel.
    pub active: u32,
    /// Number of compound children.
    pub children: u32,
    /// Raw pose and velocities.
    pub words: [u32; WORDS],
    /// Object layer.
    pub layer: u16,
    /// Motion class.
    pub motion: u8,
    /// Body flags, including invalidation.
    pub flags: u8,
}
