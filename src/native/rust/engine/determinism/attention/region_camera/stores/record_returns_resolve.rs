//! The stub of a field's record return (C's rc_fs_return, rc_fs_holds; stub 66 at 0xedca2f: X4's 0xeed700(store,
//! field, object, cluster)). A record goes back where it came from: first the store whose cell with content holds
//! the object (X4's store would take it into an entry it holds without content, the record lost), then X4's
//! order: the store X4 named when it keeps the cluster, then every extra store keeping it. Store levels and their
//! keys are int32; the cell test is 0xeed700's in f32 exactly as C (SIM-FLOAT: it picks the store).
//! In a session whose sectors have owners the record that came back is shown to `perf/sector_owner/strewn`, which keeps the
//! object's name for it.
use x4::c::Opaque;
use x4::data::{component, region_entry, region_entry_field, region_record_node, region_store_level};
use x4::{Address, Ordering};

use super::super::c_api::{call_target, stub_count};
use super::super::fill::field_objects_apply;
use super::super::fill::tree_nodes_find::next;
use super::super::state::{FsReturnFn, STATE};
use super::super::transform_get::{thread_time, transform_in};
use super::super::types::{FS_RETURN_CALL, STANDINS};
use super::field_stores_find::{entries, holder, levels, store_of};
use crate::perf::sector_owner::strewn;

/// An address as C's `void *`.
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// The cluster's runtime ID (guarded read; 0 when unreadable, C's id as read_local left it).
fn cluster_id(cluster: Address) -> u64 {
    let mut bytes = [0u8; 8];
    let _ = cluster.offset(component::RUNTIME_ID.offset).read_into(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// A store's entry of level `chunk` whose cell holds `pos` (the holder's axes; Chebyshev distance under half a
/// cell, y then z); the first such one.
fn entry_at(store: Address, chunk: i32, pos: [f32; 3]) -> Option<Address> {
    for level in levels(store) {
        let key = level.offset(region_store_level::proposed::SIZE).load_plain::<i32>();
        if key != chunk {
            continue;
        }
        let step = key as f32 * 2000.0f32;
        let half = key as f32 * 1000.0f32;
        for e in entries(level) {
            let xyz =
                [e.load_plain::<i32>(), e.offset(4).load_plain::<i32>(), e.offset(8).load_plain::<i32>()];
            let mut d = (pos[0] - xyz[0] as f32 * step).abs();
            let dy = (pos[1] - xyz[1] as f32 * step).abs();
            let dz = (pos[2] - xyz[2] as f32 * step).abs();
            if dy > d {
                d = dy;
            }
            if dz > d {
                d = dz;
            }
            if d < half {
                return Some(e);
            }
        }
    }
    None
}

/// That entry has content (C's rc_fs_holds).
pub fn holds(store: Address, chunk: i32, pos: [f32; 3]) -> bool {
    entry_at(store, chunk, pos)
        .is_some_and(|e| !e.offset(region_entry::proposed::ZONE).load_plain::<Address>().is_null())
}

/// What X4 says from now on of what it has put back into the cell of `store` that holds `pos` in the level `chunk`, for
/// `field`. None: that cell does not know the field, and the record is lost.
pub(crate) fn back_in(store: Address, field: Address, chunk: i32, pos: [f32; 3]) -> Option<Address> {
    last_record(entry_at(store, chunk, pos)?, field)
}

/// The last record `entry` has of `field`: X4 puts one that comes back at the end.
fn last_record(entry: Address, field: Address) -> Option<Address> {
    let header = entry.offset(region_entry::proposed::FIELDS_HEADER);
    let first = entry.offset(region_entry::proposed::FIELDS_LEFTMOST).load_plain::<Address>();
    let word = |node: Address, at: usize| node.offset(at).load_plain::<Address>();
    // Never `next` of the header: its own parent is none, and X4 has no node before the first (a unit test ended there).
    let node_of = |node: Address| Some(node).filter(|&node| node != header);
    let own = core::iter::successors(node_of(first), |&node| node_of(next(node)))
        .find(|&node| word(node, region_entry_field::proposed::KEY) == field)?;
    let list = word(own, region_entry_field::proposed::LIST);
    let last = word(list, size_of::<usize>());
    (last != list).then(|| last.offset(region_record_node::proposed::RECORD))
}

/// X4 has put the record of `object` back into `store`, which has the cell it lies in.
fn came_back(store: Address, field: Address, object: Address, cluster: Address) {
    if !field.is_null() && !object.is_null() {
        let pos = transform_in(object, thread_time(), cluster).m;
        strewn::came_back(store, field, object, field_objects_apply::level(field), [pos[0], pos[1], pos[2]]);
    }
}

/// The store whose cell with content holds the object, given the record when found (Some: its answer, counted
/// when not X4's; None: no such store, or it refused and X4's order follows).
fn holding_store(
    native: FsReturnFn,
    field: Address,
    object: Address,
    cluster: Address,
    id: u64,
) -> Option<i8> {
    let pos = transform_in(object, thread_time(), cluster).m;
    let chunk = field_objects_apply::level(field);
    let mut s = 0;
    while chunk > 0 && s < STANDINS {
        let store = store_of(s as u32);
        let kept = !store.is_null() && (s == 0 || !STATE.fs_owner.at(s).is_null()) && holder(store) == id;
        if kept && holds(store, chunk, [pos[0], pos[1], pos[2]]) {
            let r = native(opaque(store), opaque(field), opaque(object), opaque(cluster));
            if r == 0 {
                return None;
            }
            came_back(store, field, object, cluster);
            if s != 0 {
                STATE.fs_returns.fetch_add(1, Ordering::SeqCst);
            }
            return Some(r);
        }
        s += 1;
    }
    None
}

/// The stub (C's rc_fs_return): counted; X4's call alone without field stores or a cluster.
pub fn record_return(store: Address, field: Address, object: Address, cluster: Address) -> i8 {
    stub_count(FS_RETURN_CALL);
    let native: FsReturnFn = STATE
        .fs_return_test
        .get()
        .unwrap_or_else(|| call_target(FS_RETURN_CALL).as_c_fn().expect("rc_calls[RC_FS_RETURN_CALL]"));
    let call = |to: Address| native(opaque(to), opaque(field), opaque(object), opaque(cluster));
    if STATE.field_stores.get() == 0 || cluster.is_null() {
        return call(store);
    }
    let id = cluster_id(cluster);
    if !field.is_null()
        && !object.is_null()
        && id != 0
        && let Some(r) = holding_store(native, field, object, cluster, id)
    {
        return r;
    }
    if id == 0 || holder(store) == id {
        let r = call(store);
        if r != 0 {
            came_back(store, field, object, cluster);
            return r;
        }
    }
    for s in 1..STANDINS {
        let other = STATE.fs_store.at(s);
        if !other.is_null() && !STATE.fs_owner.at(s).is_null() && holder(other) == id && call(other) != 0 {
            came_back(other, field, object, cluster);
            STATE.fs_returns.fetch_add(1, Ordering::SeqCst);
            return 1;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::last_record;

    /// Where `words` lie.
    fn at(words: &[u64]) -> u64 {
        words.as_ptr().expose_provenance() as u64
    }

    /// A cell with one field: X4 puts a record that comes back at the end of the field's list, and that one is read. An empty
    /// list has none, and neither has a field the cell does not know.
    #[test]
    fn the_last_record_is_the_one_that_came_back() {
        let (mut entry, mut node) = ([0_u64; 8], [0_u64; 7]);
        let (mut list, first, last) = ([0_u64; 2], [0_u64; 20], [0_u64; 20]);
        let field = 0x5000_u64;
        let header = at(&entry) + 0x10;
        entry[3] = at(&node); // the header's left is the root
        entry[6] = at(&node); // and this the leftmost one
        node[0] = header;
        node[4] = field;
        node[5] = at(&list);
        list = [at(&first), at(&last)];
        let read = |field: u64| last_record(Address::new(at(&entry) as usize), Address::new(field as usize));
        assert_eq!(read(field).map(Address::value), Some(at(&last) as usize + 0x10));
        assert!(read(0x6000).is_none());
        list = [at(&list); 2];
        assert!(list[0] == node[5] && read(field).is_none());
    }
}
