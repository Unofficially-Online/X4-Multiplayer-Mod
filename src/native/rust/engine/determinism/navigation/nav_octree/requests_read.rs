//! Measurements shared by the builder and joins.
use x4::Address;
use x4::data::{nav_octree_cache, x4_pooled_tree, x4_tree_node};

use super::types::NOCT_RECORDS;
use super::{c_api, records_apply};

/// Measure a counter interval in microseconds using the caller's frequency.
pub fn micros(from: i64, to: i64, frequency: i64) -> u64 {
    if frequency == 0 || to < from {
        return 0;
    }
    (to.wrapping_sub(from).wrapping_mul(1_000_000) / frequency) as u64
}

/// Read the two request set sizes through the gate's guarded reader, in flag order.
pub fn pending(cache: Address) -> Option<i64> {
    if cache.is_null() {
        return None;
    }
    let normal = c_api::count(cache.offset(nav_octree_cache::REQUESTS_COUNT))?;
    let flagged = c_api::count(cache.offset(nav_octree_cache::REQUESTS_FLAG1_COUNT))?;
    Some(normal.wrapping_add(flagged) as i64)
}

/// Read a link with the same guarded word reader as the request count.
fn link(at: Address) -> Option<Address> {
    c_api::count(at).map(|value| Address::new(value as usize))
}

/// An unreadable left link ends a descent, but a failed parent climb rejects the set.
pub fn successor(node: Address) -> Option<Address> {
    let mut next = link(node.offset(x4_tree_node::RIGHT))?;
    if !next.is_null() {
        while let Some(left) = link(next.offset(x4_tree_node::LEFT)) {
            if left.is_null() {
                break;
            }
            next = left;
        }
        return Some(next);
    }
    let mut child = node;
    for _ in 0..=128 {
        let parent = link(child.offset(x4_tree_node::PARENT))?;
        if parent.is_null() {
            return None;
        }
        if link(parent.offset(x4_tree_node::LEFT))? == child {
            return Some(parent);
        }
        child = parent;
    }
    None
}

/// Record the request, then queue a snapshot of the earlier native work.
fn note(id: u64, flag: u32) {
    records_apply::request(id, flag);
    super::snapshots_track::note(id, flag);
}

/// Leave already noted requests in place if a later node cannot be read.
fn visit(set: Address, flag: u32) -> Option<()> {
    let count = c_api::count(set.offset(x4_pooled_tree::COUNT))?;
    let mut node = link(set.offset(x4_pooled_tree::FIRST))?;
    if count > NOCT_RECORDS as u64 {
        return None;
    }
    for _ in 0..count {
        if node.is_null() || node == set {
            return None;
        }
        note(c_api::count(node.offset(x4_tree_node::KEY))?, flag);
        node = successor(node)?;
    }
    Some(())
}

/// Take the sets lock inside the octree lock. Check the held request only after releasing it.
pub fn enumerate(cache: Address) -> bool {
    let lock = cache.offset(nav_octree_cache::REQUESTS_LOCK);
    let ok = x4::sync::X4Lock::at(lock).plain(|| {
        visit(cache.offset(nav_octree_cache::REQUESTS), 0).is_some()
            && visit(cache.offset(nav_octree_cache::REQUESTS_FLAG1), 1).is_some()
    });
    if !ok {
        c_api::fail(c"request_sets");
        return false;
    }
    if c_api::held() != 0 {
        let key = c_api::held_id().wrapping_mul(2).wrapping_add(u64::from(c_api::held_flag()));
        if records_apply::find(key).is_none() {
            note(c_api::held_id(), c_api::held_flag());
        }
    }
    true
}
