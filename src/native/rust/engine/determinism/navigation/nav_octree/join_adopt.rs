//! The joiner adopts the saver's order and visibility using locally resolved objects.
use x4::Address;

use super::c_api::{self as c, Array, Get};
use super::types::{Assignment, BUILT, JoinKey, NEVER, Order, REQUESTED, Record, VISIBLE};
use super::{
    apart_track, join_export, join_wait, order_compute, records_apply, snapshots_track, visibility_apply,
};

/// The global cache is read through read_local only after the mode checks.
pub fn cache() -> Option<Address> {
    if !join_export::enabled() {
        return None;
    }
    c::global_cache()
}

/// The entry can be installed only if the joiner has an object with a local identity.
fn resolved(item: Assignment, objects: Array<Address>, i: usize) -> bool {
    item.live != 0 && item.id != 0 && !objects.get(i).is_null()
}

/// A live entry may replace a record that the joiner's own load has already requested.
fn replace(key: u64, index: u64, octree: Address, counts: Array<u64>) -> Option<u64> {
    let slot = match records_apply::find(key) {
        Some(slot) => {
            if slot.get().live() {
                c::live.set(c::live.get().wrapping_sub(1));
            }
            slot
        }
        None => records_apply::insert(key)?,
    };
    let generation = c::generation.get().wrapping_add(1);
    c::generation.set(generation);
    slot.set(Record {
        state: if octree.is_null() { REQUESTED } else { BUILT },
        generation,
        due: NEVER,
        index: index.wrapping_add(1),
        opened: c::frame(),
        octree,
        ..slot.get()
    });
    c::live.set(c::live.get().wrapping_add(1));
    c::requested.set(c::requested.get().wrapping_add(1));
    counts.increment(0);
    if !octree.is_null() {
        visibility_apply::hide(octree, NEVER, key);
        counts.increment(2);
    }
    Some(generation)
}

/// Keep absent keys marked so later builds remain hidden even without a local record.
fn adopt_hidden(hidden: Array<JoinKey>, found: Array<Address>, counts: Array<u64>) {
    for i in 0..hidden.count() {
        let octree = found.get(i);
        if octree.is_null() {
            counts.increment(3);
            let item = hidden.get(i);
            if item.id != 0 {
                records_apply::mark(item.key());
            }
        } else if visibility_apply::find(octree).is_none() {
            let item = hidden.get(i);
            visibility_apply::hide(octree, item.due, item.key());
            counts.increment(2);
        }
    }
}

/// The remapped arrays and the four running counters supplied by session join.
pub struct Admission {
    /// Next and shown indices, number agreed and key hash.
    pub head: Array<u64>,
    /// All assignments still in the ring.
    pub entries: Array<Assignment>,
    /// Objects corresponding to the assignments.
    pub objects: Array<Address>,
    /// Results hidden by the saving client.
    pub hidden: Array<JoinKey>,
    /// Objects corresponding to the hidden keys.
    pub hidden_objects: Array<Address>,
    /// Records installed, requests made, results hidden and missing keys.
    pub counts: Array<u64>,
}

impl Admission {
    /// Take the cache's own locks before entering the octree lock. A miss never requests here.
    fn lookup(&self, cache: Address, get: Get, entries: Array<Address>, hidden: Array<Address>) {
        for i in 0..self.entries.count() {
            let item = self.entries.get(i);
            if item.live != 0 && !self.objects.get(i).is_null() {
                entries.set(i, c::lookup_cached(get, cache, self.objects.get(i), u32::from(item.flag)));
            }
        }
        for i in 0..self.hidden.count() {
            let object = self.hidden_objects.get(i);
            if !object.is_null() {
                let flag = u32::from(self.hidden.get(i).flag);
                hidden.set(i, c::lookup_cached(get, cache, object, flag));
            }
        }
    }

    /// Install the ring under the lock, retaining entries whose local record could not be made.
    fn install(&self, entries: Array<Address>, hidden: Array<Address>) {
        c::next_index.set(self.head.get(0));
        c::set_shown_index(self.head.get(1));
        c::agreed_total.set(self.head.get(2) & !apart_track::HEAD);
        c::keys_hash.set(self.head.get(3));
        c::local_w.set(c::shown_index());
        c::set_enumerated(1);
        c::fresh_count.set(0);
        for i in 0..self.entries.count() {
            let item = self.entries.get(i);
            let key = item.id.wrapping_mul(2) | u64::from(item.flag & 1);
            let generation = if resolved(item, self.objects, i) {
                replace(key, item.index, entries.get(i), self.counts).unwrap_or(0)
            } else {
                0
            };
            order_compute::at(item.index).set(Order {
                key,
                generation,
                assigned: item.assigned,
                agreed: item.agreed,
                shown: item.shown,
                pad: [0; 6],
            });
        }
        adopt_hidden(self.hidden, hidden, self.counts);
        if self.head.get(2) & apart_track::HEAD == 0 {
            join_wait::native(self.hidden);
        } else {
            apart_track::begin();
        }
    }

    /// Request missing live results while every successful lookup still holds its reference.
    fn request(&self, cache: Address, request: c::Request, found: Array<Address>) {
        for i in 0..self.entries.count() {
            let item = self.entries.get(i);
            if resolved(item, self.objects, i) && found.get(i).is_null() {
                c::ask(request, cache, item.id, u32::from(item.flag));
                self.counts.increment(1);
            }
        }
    }

    /// Allocate both lists even on partial failure, then release references in lookup order.
    pub fn adopt(self) -> bool {
        let Some(cache) = cache() else {
            return false;
        };
        let get = c::native_get();
        let request = c::native_request();
        let entries = Array::zeroed(self.entries.count().max(1));
        let hidden = Array::zeroed(self.hidden.count().max(1));
        let (Some(entries), Some(hidden)) = (entries, hidden) else {
            if let Some(array) = entries {
                array.free();
            }
            if let Some(array) = hidden {
                array.free();
            }
            return false;
        };
        self.lookup(cache, get, entries, hidden);
        c::locked(|| self.install(entries, hidden));
        self.request(cache, request, entries);
        release(entries, self.entries.count());
        release(hidden, self.hidden.count());
        entries.free();
        hidden.free();
        c::read_failures() == 0
    }
}

/// The cache returned one reference per non-null lookup, including duplicate results.
fn release(found: Array<Address>, count: usize) {
    for i in 0..count {
        let octree = found.get(i);
        if !octree.is_null() {
            octree.decrement_i32();
        }
    }
}

/// Make a previously absent visible record, then queue its inputs and wait key.
fn add_shown(item: JoinKey) -> bool {
    let key = item.key();
    if records_apply::find(key).is_some() {
        return false;
    }
    let Some(slot) = records_apply::insert(key) else {
        return false;
    };
    let generation = c::generation.get().wrapping_add(1);
    c::generation.set(generation);
    slot.set(Record { state: VISIBLE, generation, opened: c::frame(), ..slot.get() });
    c::add_shown();
    snapshots_track::note(item.id, u32::from(item.flag & 1));
    join_wait::queue(key);
    true
}

/// Add visible records under the lock but send only their new native requests after unlocking.
pub fn shown(cache: Address, keys: Array<JoinKey>, objects: Array<Address>) -> bool {
    let request = c::shown_request();
    let Some(ask) = Array::<u8>::zeroed(keys.count().max(1)) else {
        return false;
    };
    c::locked(|| {
        for i in 0..keys.count() {
            let item = keys.get(i);
            if item.id != 0 && !objects.get(i).is_null() && add_shown(item) {
                ask.set(i, 1);
            }
        }
        join_wait::publish();
    });
    for i in 0..keys.count() {
        if ask.get(i) != 0 {
            let item = keys.get(i);
            c::ask(request, cache, item.id, u32::from(item.flag & 1));
        }
    }
    ask.free();
    true
}
