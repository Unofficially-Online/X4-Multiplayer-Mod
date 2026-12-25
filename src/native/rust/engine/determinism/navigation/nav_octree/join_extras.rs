//! What the joiner's own load asked for and the session has no record of.
//!
//! The session has thrown the octree away, or never had it; shown here, it would be found where the session misses it.
//! The admission notes those records. The first join has them worked out with the others it waits for, without letting
//! their parts choose a model's octree, then takes their octrees, parts and records out, and every model's octree no
//! record names (models_leave).
use x4::Address;
use x4::c::Word;
use x4::data::nav_octree_cache;

use super::c_api::{self as c, Array, Take};
use super::types::{AGREED, FREE, NOCT_JOIN_WAITS, NOCT_LEAVE_COUNTS, NOCT_RECORDS, Record, VISIBLE};
use super::{apart_track, join_wait, models_leave, records_apply, snapshots_track, visibility_apply};

/// Whether the key is one of them. Under the lock.
pub fn noted(key: u64) -> bool {
    (0..c::extra_count.get() as usize).any(|i| c::entry(&c::extras, i).get() == key)
}

/// Note one, and wait for it like for the joiner's other requests if the session holds it hidden.
fn add(slot: Word<Record>) {
    let record = slot.get();
    if record.live() {
        join_wait::queue(record.key);
        slot.set(Record { state: VISIBLE, octree: Address::NULL, ..record });
        c::live.set(c::live.get().wrapping_sub(1));
    }
    let at = c::extra_count.get();
    c::entry(&c::extras, at as usize).set(record.key);
    c::extra_count.set(at + 1);
}

/// The joiner, after the adoption. `named`: the keys the session has a record of. How many are not among them; `first`:
/// one of these.
pub fn note(named: Array<u64>, first: Word<u64>) -> u32 {
    first.set(0);
    if c::installed() == 0 || c::lock_ready() == 0 || c::mode() != AGREED || apart_track::on() {
        return 0;
    }
    c::locked(|| {
        c::extra_count.set(0);
        for i in 0..NOCT_RECORDS {
            let slot = c::entry(&c::records, i);
            let record = slot.get();
            if record.state == FREE || (0..named.count()).any(|k| named.get(k) == record.key) {
                continue;
            }
            if c::extra_count.get() as usize == NOCT_JOIN_WAITS {
                break;
            }
            if first.get() == 0 {
                first.set(record.key);
            }
            add(slot);
        }
        join_wait::publish();
        c::set_sweep(1);
        c::extra_count.get()
    })
}

/// Its record and parts go, and nothing stays hidden for it. Under the lock.
fn forget(key: u64) {
    if let Some(slot) = records_apply::find(key) {
        c::erase_record(slot);
    }
    snapshots_track::drop_key(key);
    visibility_apply::show(Address::NULL, key);
}

/// The joiner's first join, behind its wait: they are worked out now.
pub fn take_out(take: Take, cache: Address, counts: Array<u64>) -> bool {
    for i in 0..c::extra_count.get() as usize {
        let key = c::entry(&c::extras, i).get();
        c::locked(|| forget(key));
        let own =
            if key & 1 == 0 { nav_octree_cache::BY_OBJECT } else { nav_octree_cache::BY_OBJECT_FLAG1 };
        c::take_out(take, cache, cache.offset(own), key >> 1);
    }
    c::extra_count.set(0);
    models_leave::leave(take, cache, true, counts)
}

/// The same with X4's own function; the counts stay for the join's row.
pub fn take_out_here(cache: Address) {
    if let Some(counts) = Array::zeroed(NOCT_LEAVE_COUNTS) {
        take_out(c::native_take(), cache, counts);
        for i in 0..counts.count() {
            c::entry(&c::swept, i).set(counts.get(i));
        }
        counts.free();
    }
}
