//! Path determinism's cache entry and the six outputs of a single snapshot walk.
use x4::Address;
use x4::c::Word;

/// Maximum members remembered between walks (PATH_DET_CAPACITY).
pub const CAPACITY: usize = 131072;
/// Path determinism must have lifted the batch budget (PATH_DET_BUDGET_BIT).
pub const BUDGET_BIT: u32 = 2;
/// A key assigned to an object created since load (WORLD_KEY_CREATED).
pub const KEY_CREATED: u32 = 1;
/// No portable key (WORLD_KEY_NONE).
pub const KEY_NONE: u32 = 2;
/// Maximum time for outstanding job splices after the serial join (TSNAP_WAIT_MS).
pub const WAIT_MS: u32 = 30000;

/// A position in the previous walk, passed to path_det_saved as a path_det_member.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Member {
    /// Batch or fresh list node, for prefetch.
    pub node: Address,
    /// Navigation agent.
    pub agent: Address,
    /// Agent's owning object.
    pub object: Address,
    /// Controller, unused by this walk.
    pub controller: Address,
    /// Runtime ID of that object.
    pub runtime: u64,
    /// Portable key returned by the last lookup.
    pub saved: u64,
    /// Stamp admission, unused here.
    pub admitted: u16,
    /// World key class.
    pub klass: u16,
    /// Identity generation at lookup.
    pub generation: u32,
    /// A miss after the saved table was sealed.
    pub sealed_miss: u8,
    /// Tail padding of path_det_member.
    pub pad: [u8; 7],
}

impl Member {
    /// C's initial zeroed table entry.
    pub const EMPTY: Self = Self {
        node: Address::NULL,
        agent: Address::NULL,
        object: Address::NULL,
        controller: Address::NULL,
        runtime: 0,
        saved: 0,
        admitted: 0,
        klass: 0,
        generation: 0,
        sealed_miss: 0,
        pad: [0; 7],
    };
}

/// Caller-owned words, updated in place so a failed walk still reports its progress.
pub struct Receipt {
    /// Agents copied.
    pub agents: Word<u64>,
    /// Nonzero flags.
    pub flagged: Word<u64>,
    /// Agents not yet assigned to a batch.
    pub fresh: Word<u64>,
    /// Order-independent sum of the portable contributions.
    pub hash: Word<u64>,
    /// Agents with no portable key.
    pub unmapped: Word<u64>,
    /// Nonzero flags without a key.
    pub unmapped_flagged: Word<u64>,
}
