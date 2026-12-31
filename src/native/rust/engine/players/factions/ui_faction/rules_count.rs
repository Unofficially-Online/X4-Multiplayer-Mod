//! A rule manager's counter and size, and how many of its rules each slot's faction owns (the receipt).
use x4::Address;
use x4::data;

use super::c_api::PLAYER_SLOTS;
use super::rules_find::{manager, pointer_at};
use super::types::{DEPTH_MAX, TREE_MAX};

/// Slots of the receipt.
const SLOTS: usize = PLAYER_SLOTS as usize;

/// What one manager's walk found (uifac_walk's out values).
pub struct Walk {
    /// Rules each slot's faction owns.
    pub counts: [u32; SLOTS],
    /// The manager's ID counter.
    pub counter: i32,
    /// The manager's rule count.
    pub size: u64,
}

/// Walks a kind's rules in order as X4's lister does; None when any step cannot be read (uifac_walk).
/// `walk` holds what was read up to the failure, as C's out values do.
pub fn count(kind: u32, factions: &[Address; SLOTS], walk: &mut Walk) -> bool {
    walk.counts = [0; SLOTS];
    walk.counter = 0;
    walk.size = 0;
    let Some(m) = manager(kind) else { return false };
    let Some(counter) = m.offset(data::rule_manager::proposed::ID_COUNTER.offset).read::<i32>() else {
        return false;
    };
    walk.counter = counter;
    let Some(size) = m.offset(data::rule_manager::proposed::RULE_COUNT.offset).read::<u64>() else {
        return false;
    };
    walk.size = size;
    let Some(mut node) = pointer_at(m.offset(data::rule_manager::proposed::TREE_LEFTMOST.offset)) else {
        return false;
    };
    let header = m.offset(data::rule_manager::proposed::TREE_HEADER);
    let mut steps = 0u32;
    while !node.is_null() && node != header {
        if steps > TREE_MAX || u64::from(steps) > walk.size {
            return false;
        }
        let Some(value) = pointer_at(node.offset(data::x4_tree_node::VALUE)) else { return false };
        let mut owner = Address::NULL;
        if !value.is_null() {
            let Some(read) = pointer_at(value.offset(data::rule::proposed::OWNER.offset)) else {
                return false;
            };
            owner = read;
        }
        for (s, faction) in factions.iter().enumerate() {
            if !faction.is_null() && owner == *faction {
                walk.counts[s] += 1;
            }
        }
        let Some(next) = successor(node) else { return false };
        node = next;
        steps += 1;
    }
    true
}

/// The next node in key order, bounded even if the links form a cycle.
pub fn successor(node: Address) -> Option<Address> {
    let mut next = pointer_at(node.offset(data::x4_tree_node::RIGHT))?;
    if !next.is_null() {
        for _ in 0..=DEPTH_MAX {
            let left = pointer_at(next.offset(data::x4_tree_node::LEFT))?;
            if left.is_null() {
                return Some(next);
            }
            next = left;
        }
    } else {
        let mut child = node;
        for _ in 0..=DEPTH_MAX {
            let parent = pointer_at(child.offset(data::x4_tree_node::PARENT))?;
            if parent.is_null() {
                return None;
            }
            if pointer_at(parent.offset(data::x4_tree_node::LEFT))? == child {
                return Some(parent);
            }
            child = parent;
        }
    }
    None
}

/// The receipt includes both enabled and explicitly set flags, in manager key order.
pub struct Notifications {
    /// Number of notification types encountered.
    pub count: u32,
    /// Types whose enabled flag is nonzero.
    pub enabled: u32,
    /// FNV-1a over the ordered keys and flag pairs.
    pub hash: u32,
}

impl Notifications {
    /// The FNV-1a offset basis is also the receipt for an empty tree.
    fn empty() -> Self {
        Self { count: 0, enabled: 0, hash: 2166136261 }
    }

    /// Fold one notification's four key bytes, then its two flag bytes.
    fn add(&mut self, key: [u8; 4], flags: [u8; 2]) {
        for byte in key.into_iter().chain(flags) {
            self.hash = (self.hash ^ u32::from(byte)).wrapping_mul(16777619);
        }
        self.count += 1;
        self.enabled += u32::from(flags[0] != 0);
    }
}

/// A missing manager before game start is distinct from a failed read or a broken tree.
pub fn notifications() -> Result<Option<Notifications>, ()> {
    let base = super::c_api::image_base();
    let global = x4::image::address_in(base, super::x4_needs::NOTIFICATION_MANAGER);
    let m = pointer_at(global).ok_or(())?;
    if m.is_null() {
        return Ok(None);
    }
    let size = m.offset(data::rule_manager::proposed::RULE_COUNT.offset).read::<u64>().ok_or(())?;
    let mut node = pointer_at(m.offset(data::rule_manager::proposed::TREE_LEFTMOST.offset)).ok_or(())?;
    let header = m.offset(data::rule_manager::proposed::TREE_HEADER);
    let mut result = Notifications::empty();
    while !node.is_null() && node != header {
        if result.count > TREE_MAX || u64::from(result.count) >= size {
            return Err(());
        }
        let key = node.offset(data::x4_tree_node::KEY).read::<[u8; 4]>().ok_or(())?;
        let flags = pointer_at(node.offset(super::x4_needs::FLAGS)).ok_or(())?;
        if flags.is_null() {
            return Err(());
        }
        result.add(key, flags.read::<[u8; 2]>().ok_or(())?);
        node = successor(node).ok_or(())?;
    }
    if u64::from(result.count) == size { Ok(Some(result)) } else { Err(()) }
}

#[cfg(test)]
/// Cross-check the synthetic tree used by the C test.
mod tests {
    use super::*;

    #[test]
    /// The C receipt for the same three keys and flags.
    fn notification_receipt_covers_the_key_and_both_flags() {
        let mut result = Notifications::empty();
        result.add(4096u32.to_le_bytes(), [1, 0]);
        result.add(8192u32.to_le_bytes(), [0, 1]);
        result.add(12288u32.to_le_bytes(), [1, 1]);
        assert_eq!((result.count, result.enabled, result.hash), (3, 2, 0x3ed126b9));
    }
}
