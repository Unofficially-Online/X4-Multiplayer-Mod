//! The files a system's two request maps ask for: still under way with X4's loader, or given up by it. X4 keeps the
//! request of a file it could not read for as long as the scene lives, so a request alone is no reason to wait (C:
//! sorder_queued, sorder_next_file, sorder_read_asked).
use x4::Address;
use x4::data::asset_manager::proposed::{ENTRY_FLAGS, ENTRY_QUEUED};
use x4::data::physics_system::proposed::{MESH_REQUESTS_ROOT, REQUESTS_LOCK, SHAPE_REQUESTS_ROOT};
use x4::data::x4_tree_node::{LEFT, RIGHT};
use x4::sync::X4Lock;

use super::c_api::{Loader, created};
use super::file_find::{entry, node_value};
use super::types::{KEY_INDEX_MASK, LOOKUP_DEPTH};

/// The files asked for, each counted once (0: no such file).
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked {
    /// The key of a file the loader has not finished.
    pub under_way: u64,
    /// How many files the loader is through with.
    pub done: u64,
    /// The key of one of them.
    pub done_file: u64,
}

/// Has the loader the file of `key` still before it: marked queued and not there yet (the loader publishes a file
/// before it takes the mark away)? None when unreadable. A key the asset manager rejects is never loaded.
pub fn queued(loader: &Loader, key: u64) -> Option<bool> {
    let at = if loader.manager.is_null() { None } else { entry(Some(loader), key) };
    let Some(at) = at else { return Some(false) };
    let marked = created::<u32>(at.offset(ENTRY_FLAGS as usize))? & ENTRY_QUEUED != 0;
    Some(marked && created::<usize>(at)? == 0)
}

/// The smallest sort value above `last` (None: of all) in the map whose root is at `root`; None when unreadable,
/// Some(None) when there is none.
fn next_file(root: Address, last: Option<u32>) -> Option<Option<u32>> {
    let mut best = None;
    let mut node = Address::new(created::<usize>(root)?);
    let mut depth = 0;
    while !node.is_null() && depth < LOOKUP_DEPTH {
        let value = node_value(node)?;
        let above = last.is_none_or(|last| value > last);
        if above {
            best = Some(value);
        }
        node = Address::new(created::<usize>(node.offset(if above { LEFT } else { RIGHT }))?);
        depth += 1;
    }
    Some(best)
}

/// The files both maps ask for, read under the maps' lock; None when unreadable.
pub fn read_asked(system: Address, loader: &Loader) -> Option<Asked> {
    X4Lock::at(system.offset(REQUESTS_LOCK)).plain(|| {
        let mut asked = Asked::default();
        for root in [SHAPE_REQUESTS_ROOT, MESH_REQUESTS_ROOT] {
            let mut last = None;
            while let Some(value) = next_file(system.offset(root), last)? {
                last = Some(value);
                let key = u64::from(value >> 24) << 32 | u64::from(value & KEY_INDEX_MASK);
                if queued(loader, key)? {
                    asked.under_way = key;
                } else {
                    asked.done += 1;
                    asked.done_file = key;
                }
            }
        }
        Some(asked)
    })
}
