//! The collision file cache's lookup of a key, searched as X4's lookup searches its map, under the cache's own
//! lock; and the asset manager's entry of a key (C: sorder_lookup, sorder_cached, sorder_entry).
use x4::Address;
use x4::data::asset_key::proposed::{INDEX, TYPE_ID};
use x4::data::asset_manager::proposed::{ENTRY_SIZE, LAST_TYPE, TABLE_STRIDE, TABLES};
use x4::data::collision_file::proposed::REFERENCES;
use x4::data::collision_file_cache::proposed::LOCK;
use x4::data::x4_map::proposed::ROOT;
use x4::data::x4_tree_node::{KEY, LEFT, RIGHT, VALUE};
use x4::sync::X4Lock;

use super::c_api::{Loader, created, increment_i32};
use super::types::{KEY_INDEX_MASK, LOOKUP_DEPTH};

/// A key's sort value in the cache maps: its type byte above its 24-bit index.
fn sort_value(type_id: u8, low: u32) -> u32 {
    (u32::from(type_id) << 24).wrapping_add(low & KEY_INDEX_MASK)
}

/// A node's key as its sort value; None when unreadable.
pub fn node_value(node: Address) -> Option<u32> {
    let low = created::<u32>(node.offset(KEY + INDEX))?;
    let type_id = created::<u8>(node.offset(KEY + TYPE_ID))?;
    Some(sort_value(type_id, low))
}

/// Is the file of `key` in the cache map at `map` (searched as X4 does, under the cache's lock)? 1, 0, -1 unreadable;
/// with `hold` one more reference on the found file, as the builder takes, so the collector keeps it.
pub fn lookup(cache: Address, map: usize, key: u64, hold: bool) -> i32 {
    let want = sort_value(((key >> 32) & 0xff) as u8, key as u32);
    X4Lock::at(cache.offset(LOCK)).plain(|| {
        let head = cache.offset(map);
        let mut best = head;
        let mut found = 0;
        let mut node = created::<usize>(head.offset(ROOT)).map(Address::new);
        if node.is_none() {
            found = -1;
        }
        let mut depth = 0;
        while found >= 0 && depth < LOOKUP_DEPTH {
            let Some(here) = node.filter(|n| !n.is_null()) else { break };
            let Some(value) = node_value(here) else {
                found = -1;
                break;
            };
            let next = if value < want { here.offset(RIGHT) } else { here.offset(LEFT) };
            if value >= want {
                best = here;
            }
            node = created::<usize>(next).map(Address::new);
            if node.is_none() {
                found = -1;
            }
            depth += 1;
        }
        if found >= 0 && best != head {
            found = match node_value(best) {
                None => -1,
                Some(value) => i32::from(want >= value),
            };
        }
        if found > 0 && hold {
            found = hold_file(best);
        }
        found
    })
}

/// One more reference on the found node's file (the builder's interlocked increment); 1, or -1 when the file or
/// its count is unreadable or the count is 0.
fn hold_file(best: Address) -> i32 {
    let file = created::<usize>(best.offset(VALUE)).map(Address::new);
    let Some(file) = file.filter(|f| !f.is_null()) else {
        return -1;
    };
    match created::<u32>(file.offset(REFERENCES)) {
        Some(count) if count != 0 => {
            increment_i32(file.offset(REFERENCES));
            1
        }
        _ => -1,
    }
}

/// Is the file of `key` cached (no reference taken; C's sorder_cached)?
pub fn cached(cache: Address, map: usize, key: u64) -> i32 {
    lookup(cache, map, key, false)
}

/// The asset manager's entry of `key`, or None for a key X4's GetAssetIntern rejects (a type out of range, or an
/// index past the type's table) or an unreadable table (C's sorder_entry).
pub fn entry(loader: Option<&Loader>, key: u64) -> Option<Address> {
    let type_id = (key >> 32) as u8;
    let index = key & u64::from(KEY_INDEX_MASK);
    if type_id.wrapping_sub(1) > LAST_TYPE as u8 - 1 {
        return None;
    }
    let loader = loader.expect("sorder_entry loader");
    let limit = created::<u64>(loader.limits.offset(8 * usize::from(type_id)))?;
    if index >= limit {
        return None;
    }
    let table = (usize::from(type_id) + TABLES) * TABLE_STRIDE as usize;
    let entries = created::<usize>(loader.manager.offset(table)).map(Address::new)?;
    if entries.is_null() {
        return None;
    }
    Some(entries.offset((index * u64::from(ENTRY_SIZE)) as usize))
}
