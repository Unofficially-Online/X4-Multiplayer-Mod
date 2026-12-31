//! The creation hook attaches the result to a request and decides whether lookups may see it.
use x4::Address;
use x4::c::Word;

use super::types::{BUILT, NEVER, NOOP, REQUESTED, Record, VISIBLE};
use super::{builds_track, c_api as c, content_hash, models_track, records_apply, visibility_apply};

/// A later completed request can take ownership of a stale result from a previous generation.
fn stale(key: u64, octree: Address, record: Option<Word<Record>>) {
    c::add_stale();
    if let Some(slot) = record {
        let mut item = slot.get();
        if item.state == VISIBLE {
            visibility_apply::show(octree, key);
            return;
        }
        if matches!(item.state, BUILT | NOOP) {
            item.octree = octree;
            slot.set(item);
            visibility_apply::hide(octree, item.due, key);
            return;
        }
    }
    visibility_apply::hide(octree, NEVER, key);
}

/// Record content before the invalidation check, including for builds the cache has already dropped.
fn attach(octree: Address, content: u64, cells: u64) {
    let ctx = c::context.get();
    let key = ctx.key;
    c::context.modify(|ctx| ctx.built = 1);
    models_track::made(key, content, cells);
    let record = records_apply::find(key);
    if let Some(slot) = record {
        slot.set(Record { content, cells, snapshot: c::tls_snapshot() as u8, ..slot.get() });
    }
    if visibility_apply::invalidated(key >> 1, ctx.serial)
        || (ctx.has != 0 && record.is_none_or(|slot| slot.get().generation != ctx.generation))
    {
        stale(key, octree, record);
        return;
    }
    if let Some(slot) = record {
        let item = slot.get();
        if item.state != VISIBLE {
            slot.set(Record { state: BUILT, octree, ..item });
            visibility_apply::hide(octree, item.due, key);
            return;
        }
    } else if records_apply::marked(key) {
        visibility_apply::hide(octree, NEVER, key);
        c::add_marked_hide();
        return;
    }
    visibility_apply::show(octree, key);
    if record.is_none() {
        c::add_unrecorded();
    }
}

/// X4 looked for the octree of the model `root`: it works it out now, or the request shows the one there, whose content
/// the row names as well.
pub fn looked(root: u64, octree: Address) {
    let key = c::context.get().key;
    c::locked(|| {
        if octree.is_null() {
            models_track::begin(key, root);
        } else if let Some((content, cells)) = models_track::known(key, root)
            && let Some(slot) = records_apply::find(key)
            && slot.get().state == REQUESTED
        {
            slot.set(Record { content, cells, ..slot.get() });
        }
    });
}

/// Hash the native result outside the lock. A missing result or an unrelated build needs no tracking. NULL for X4 when
/// the request was dropped meanwhile; the octree stays allocated, for the store of shapes may hold it.
pub fn created(octree: Address) -> Address {
    if builds_track::build_dropped() {
        return Address::NULL; // without parts
    }
    if octree.is_null() || c::context.get().valid == 0 || c::lock_ready() == 0 {
        return octree;
    }
    let mut cells = 0;
    let content = content_hash::digest(octree, |value| cells = value);
    c::locked(|| {
        if visibility_apply::unwanted(c::context.get().key) {
            builds_track::drop_build();
            return Address::NULL;
        }
        attach(octree, content, cells);
        octree
    })
}
