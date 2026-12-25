//! The agent map (open addressing, agent -> task, each slot stamped with the pass's epoch) and the union-find
//! of the groups (C: ppar_find, ppar_union, ppar_slot_of, ppar_map_put, ppar_map_get). Pathing thread.
use x4::Address;

use super::state::STATE;
use super::types::Slot;

/// Golden-ratio 64-bit multiplicative constant for fast pointer hashing into power-of-two map sizes.
const FIB_HASH: u64 = 0x9e37_79b9_7f4a_7c15;

/// The root of `x`'s set with path halving using a hoisted `parent_base` pointer.
#[inline]
pub fn find_at(parent_base: Address, mut x: u32) -> u32 {
    loop {
        let p = parent_base.offset(x as usize * size_of::<u32>()).load_plain::<u32>();
        if p == x {
            return x;
        }
        let gp = parent_base.offset(p as usize * size_of::<u32>()).load_plain::<u32>();
        parent_base.offset(x as usize * size_of::<u32>()).store_plain::<u32>(gp);
        x = gp;
    }
}

/// The sets of `a` and `b` joined using a hoisted `parent_base` pointer; smaller root wins (deterministic).
#[inline]
pub fn union_at(parent_base: Address, a: u32, b: u32) {
    let a = find_at(parent_base, a);
    let b = find_at(parent_base, b);
    if a == b {
        return;
    }
    if a < b {
        parent_base.offset(b as usize * size_of::<u32>()).store_plain::<u32>(a);
    } else {
        parent_base.offset(a as usize * size_of::<u32>()).store_plain::<u32>(b);
    }
}

/// The root of `x`'s set, the path halved on the way.
pub fn find(x: u32) -> u32 {
    find_at(Address::new(STATE.tables.parent.get() as usize), x)
}

/// The sets of `a` and `b` joined; the smaller index is the root (deterministic).
pub fn union(a: u32, b: u32) {
    union_at(Address::new(STATE.tables.parent.get() as usize), a, b);
}

/// The agent's first slot using a hoisted `mask` (fast 2-op Fibonacci hash of 16-byte-aligned pointer).
#[inline(always)]
pub fn slot_of_masked(agent: usize, mask: u32) -> u32 {
    (((agent as u64).wrapping_mul(FIB_HASH) >> 32) as u32) & mask
}

/// Slot `s`'s record in the map.
#[inline]
pub fn slot_at(s: u32) -> Address {
    Address::new(STATE.tables.map.get() as usize).offset(s as usize * size_of::<Slot>())
}

/// Insert `(agent, task)` starting at precomputed `first_slot` with hoisted `map_base`, `mask`, `epoch`.
#[inline]
pub fn map_put_at(map_base: Address, mask: u32, epoch: u32, first_slot: u32, agent: usize, task: u32) {
    let mut s = first_slot;
    for _ in 0..=mask {
        let at = map_base.offset(s as usize * size_of::<Slot>());
        let slot = at.load_plain::<Slot>();
        if slot.epoch != epoch {
            at.store_plain(Slot { agent, task, epoch });
            return;
        }
        if slot.agent == agent {
            return;
        }
        s = (s + 1) & mask;
    }
}

/// Lookup `agent` starting at precomputed `first_slot` with hoisted `map_base`, `mask`, `epoch`.
#[inline]
pub fn map_get_at(map_base: Address, mask: u32, epoch: u32, first_slot: u32, agent: usize) -> Option<u32> {
    let mut s = first_slot;
    for _ in 0..=mask {
        let slot = map_base.offset(s as usize * size_of::<Slot>()).load_plain::<Slot>();
        if slot.epoch != epoch {
            return None;
        }
        if slot.agent == agent {
            return Some(slot.task);
        }
        s = (s + 1) & mask;
    }
    None
}

/// The last pass's map while the next pass lays out its tasks (until `map_open`), for any thread of the key stage.
pub(crate) struct MapView {
    /// The table.
    base: Address,
    /// Its size less 1.
    mask: u32,
    /// Its epoch.
    epoch: u32,
}

impl MapView {
    /// The map as it is.
    pub(crate) fn capture() -> Self {
        Self {
            base: Address::new(STATE.tables.map.get() as usize),
            mask: STATE.map_mask.get(),
            epoch: STATE.map_epoch.get(),
        }
    }

    /// The agent's first slot asked for.
    #[inline]
    pub(crate) fn prefetch(&self, agent: usize) {
        x4::mem::prefetch(self.base.offset(slot_of_masked(agent, self.mask) as usize * size_of::<Slot>()));
    }

    /// The agent's task in it.
    #[inline]
    pub(crate) fn get(&self, agent: usize) -> Option<u32> {
        map_get_at(self.base, self.mask, self.epoch, slot_of_masked(agent, self.mask), agent)
    }
}

/// The agent's task in this pass's map, or None.
pub fn map_get(agent: usize) -> Option<u32> {
    let mask = STATE.map_mask.get();
    let epoch = STATE.map_epoch.get();
    let map_base = Address::new(STATE.tables.map.get() as usize);
    map_get_at(map_base, mask, epoch, slot_of_masked(agent, mask), agent)
}
