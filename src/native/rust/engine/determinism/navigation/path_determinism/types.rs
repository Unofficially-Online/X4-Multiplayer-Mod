//! The walk's records: the stamping order's items and the previous walk's members (C: path_det_item,
//! path_det_member), their classes, the switches' bits and the budget words.
use x4::Address;

/// The most controllers a walk takes (and the size of every table).
pub const CAPACITY: usize = 131072;
/// Mask bit: the walk refreshes every batched controller.
pub const REFRESH_BIT: u32 = 1;
/// Mask bit: the pass's clock budget is lifted.
pub const BUDGET_BIT: u32 = 2;
/// Our lifted pass budget: 1e9 seconds, as the double's bits.
pub const BUDGET_LIFTED: u64 = 1e9f64.to_bits();
/// The pass budget X4 sets (0.001 s), as the double's bits.
pub const BUDGET_NATIVE: u64 = x4::data::pathing_manager::proposed::PASS_BUDGET_DEFAULT_SECONDS.to_bits();

x4::c_enum! {
    /// An item's key class: the stamping order sorts by it first.
    pub Class: u32 {
        /// A saved (imported) ID.
        SAVED = 0,
        /// A created ID (portable keys on).
        CREATED = 1,
        /// No portable key: the flagged runtime ID (not comparable across clients).
        LOCAL = 2,
    }
}

/// One controller of the stamping order (C's path_det_item).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Item {
    /// The portable key (or the flagged runtime ID).
    pub id: u64,
    /// The navigation controller.
    pub controller: Address,
    /// The key's class.
    pub klass: Class,
    /// C's tail padding.
    pub pad: [u8; 4],
}

impl Item {
    /// All zero (C's static initial value).
    pub const ZERO: Item = Item { id: 0, controller: Address::NULL, klass: Class::SAVED, pad: [0; 4] };

    /// The item of an admitted member: its key `saved` of the world-key class `key_class` (0: none), its runtime ID.
    #[inline]
    pub fn of(saved: u64, key_class: u32, runtime: u64, controller: Address) -> Item {
        if key_class == super::c_api::KEY_CREATED {
            return Item { id: saved, controller, klass: Class::CREATED, pad: [0; 4] };
        }
        let id = if saved != 0 { saved } else { (1u64 << 63) | runtime };
        Item { id, controller, klass: if id >> 63 != 0 { Class::LOCAL } else { Class::SAVED }, pad: [0; 4] }
    }

    /// Keyed on this client only: left out of the hashes.
    #[inline]
    pub fn is_local(&self) -> bool {
        self.klass == Class::LOCAL
    }
}

/// One member of the previous walk, in traversal order: the saved-ID cache (C's path_det_member).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Member {
    /// The batch list node.
    pub node: Address,
    /// The pathing agent.
    pub agent: Address,
    /// The ship.
    pub object: Address,
    /// The ship's controller.
    pub controller: Address,
    /// The ship's runtime ID.
    pub runtime: u64,
    /// The portable key found (0 none).
    pub saved: u64,
    /// 1 when the member is a stamped controller.
    pub admitted: u16,
    /// The key's world-key class (WORLD_KEY_*).
    pub klass: u16,
    /// The identity tables' generation of the key.
    pub generation: u32,
    /// The saved table had no key for runtime, asked after its seal.
    pub sealed_miss: u8,
    /// C's tail padding.
    pub pad: [u8; 7],
}

impl Member {
    /// All zero (C's static initial value).
    pub const ZERO: Member = Member {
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
