//! The canonical order shared by both sites: the raw candidates into the work entries in saved-ID order (a
//! repeated pointer keeps its first place), the keys' order-free set hash, the native sequence hash and the moved
//! count. UI thread only.
use core::cmp::Ordering;

use x4::Address;
use x4::c::Reader;
use x4::data::component;
use x4::script_cuts;

use super::c_api::{self, Lookup};
use super::state::{STATE, fail};
use super::types::{Entry, INSERTION_MAX, Measure, NATIVE_SEED, UNMAPPED_WEIGHT, world_key};

/// Saved keys first, then created, then none; keyed entries by key, unmapped entries by ascending runtime ID
/// (null/zero last), equal keys in X4's relative order (C's find_order_entry_less).
fn entry_less(a: &Entry, b: &Entry) -> bool {
    if a.klass != b.klass {
        return a.klass < b.klass;
    }
    if a.klass != world_key::NONE && a.saved != b.saved {
        return a.saved < b.saved;
    }
    if a.klass == world_key::NONE && a.runtime != b.runtime {
        if a.runtime == 0 {
            return false;
        }
        if b.runtime == 0 {
            return true;
        }
        return a.runtime < b.runtime;
    }
    a.index < b.index
}

/// Total-order comparator over `entry_less` (unique `index` breaks all ties).
#[inline]
fn entry_cmp(a: &Entry, b: &Entry) -> Ordering {
    if entry_less(a, b) {
        Ordering::Less
    } else if entry_less(b, a) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// 1 the first time `pointer` is seen in this call (claiming its slot), 0 for a repeat or a full table (C's
/// find_order_first).
fn first_seen(pointer: usize, mask: u32) -> bool {
    let at = (c_api::lockstep_mix(pointer as u64) & u64::from(mask)) as u32;
    let stamp = STATE.work.stamp.get();
    for n in 0..=mask {
        let i = (at.wrapping_add(n) & mask) as usize;
        let mut slot = STATE.work.seen.at(i);
        if slot.stamp != stamp {
            slot.stamp = stamp;
            slot.pointer = pointer;
            STATE.work.seen.set_at(i, slot);
            return true;
        }
        if slot.pointer == pointer {
            return false;
        }
    }
    false
}

/// The smallest 2^k - 1 whose 2^k covers twice the candidates (C's mask loop, starting at 1).
fn table_mask(raw: u32) -> u32 {
    let mut mask: u32 = 1;
    while mask < raw.wrapping_mul(2) {
        mask <<= 1;
    }
    mask - 1
}

/// The next call's stamp; a wrap to 0 clears the table and starts at 1.
fn next_stamp() {
    let stamp = STATE.work.stamp.get().wrapping_add(1);
    STATE.work.stamp.set(stamp);
    if stamp == 0 {
        STATE.work.seen.with_mut(|seen| seen.iter_mut().for_each(|s| *s = super::types::Seen::ZERO));
        STATE.work.stamp.set(1);
    }
}

/// The kept entries into canonical order: by insertion up to 32, else inlined unstable sort
/// (strict total order via unique `index`, identical permutation to `qsort`).
fn order_entries(count: u32) {
    if count <= 1 {
        return;
    }
    STATE.work.entries.with_mut(|entries| {
        let entries = &mut entries[..count as usize];
        if count <= INSERTION_MAX {
            for i in 1..entries.len() {
                let v = entries[i];
                let mut j = i;
                while j > 0 && entry_less(&v, &entries[j - 1]) {
                    entries[j] = entries[j - 1];
                    j -= 1;
                }
                entries[j] = v;
            }
        } else {
            entries.sort_unstable_by(entry_cmp);
        }
    });
}

/// Moved entries, or None (counted as a collision) when two keyed neighbours share a kind and a key.
fn count_moved(count: u32) -> Option<u32> {
    let mut moved = 0u32;
    for i in 0..count as usize {
        let e = STATE.work.entries.at(i);
        if e.index as usize != i {
            moved += 1;
        }
        if i > 0 {
            let before = STATE.work.entries.at(i - 1);
            if e.klass != world_key::NONE && e.klass == before.klass && e.saved == before.saved {
                fail(&STATE.counters.collisions);
                return None;
            }
        }
    }
    Some(moved)
}

/// The raw candidates [0, raw) measured into the work entries in canonical order; None on a failure (counted:
/// an unreadable component, two components with one key). C's find_order_measure.
pub fn measure(raw: u32, reader: Reader, lookup: Lookup) -> Option<Measure> {
    let mut m = Measure { native: NATIVE_SEED, ..Measure::default() };
    if raw == 0 {
        return Some(m);
    }
    if raw == 1 && script_cuts::taken(script_cuts::ORDER) {
        let p = STATE.work.raw.at(0);
        let mut runtime = 0u64;
        let mut saved = 0u64;
        let mut klass = world_key::NONE;
        if p != 0 {
            match reader.read::<u64>(Address::new(p).offset(component::RUNTIME_ID.offset)) {
                Some(id) => runtime = id,
                None => {
                    fail(&STATE.counters.unreadable);
                    return None;
                }
            }
        }
        if p != 0 && runtime != 0 {
            saved = lookup.key(runtime, &mut klass);
        }
        if saved == 0 || klass > world_key::NONE {
            klass = world_key::NONE;
        }
        STATE.work.entries.set_at(0, Entry { saved, runtime, pointer: p, index: 0, klass });
        if saved == 0 {
            m.unmapped = 1;
            m.set = UNMAPPED_WEIGHT;
        } else {
            m.set = c_api::lockstep_mix(saved);
            m.created = u32::from(klass == world_key::CREATED);
        }
        m.native = c_api::lockstep_mix(m.native ^ saved);
        m.count = 1;
        return Some(m);
    }
    let mask = table_mask(raw);
    next_stamp();
    for i in 0..raw as usize {
        let p = STATE.work.raw.at(i);
        if !first_seen(p, mask) {
            m.duplicates += 1;
            continue;
        }
        let mut runtime = 0u64;
        let mut saved = 0u64;
        let mut klass = world_key::NONE;
        if p != 0 {
            match reader.read::<u64>(Address::new(p).offset(component::RUNTIME_ID.offset)) {
                Some(id) => runtime = id,
                None => {
                    fail(&STATE.counters.unreadable);
                    return None;
                }
            }
        }
        if p != 0 && runtime != 0 {
            saved = lookup.key(runtime, &mut klass);
        }
        if saved == 0 || klass > world_key::NONE {
            klass = world_key::NONE;
        }
        STATE
            .work
            .entries
            .set_at(m.count as usize, Entry { saved, runtime, pointer: p, index: m.count, klass });
        if saved == 0 {
            m.unmapped += 1;
        } else {
            m.set = m.set.wrapping_add(c_api::lockstep_mix(saved));
            m.created += u32::from(klass == world_key::CREATED);
        }
        m.native = c_api::lockstep_mix(m.native ^ saved);
        m.count += 1;
    }
    m.set = m.set.wrapping_add(u64::from(m.unmapped).wrapping_mul(UNMAPPED_WEIGHT));
    order_entries(m.count);
    m.moved = count_moved(m.count)?;
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inlined unstable sort produces the exact same canonical permutation as insertion sort for >32 entries.
    #[test]
    fn sort_unstable_matches_insertion_order_over_32_entries() {
        let mut a = [Entry::ZERO; 64];
        for (i, slot) in a.iter_mut().enumerate() {
            let klass = (i % 3) as u32;
            let saved = if klass == world_key::NONE { 0 } else { ((i as u64 * 17) % 13) + 1 };
            let runtime = if klass == world_key::NONE { ((i as u64 * 7) % 5) * 10 } else { i as u64 + 100 };
            *slot = Entry { saved, runtime, pointer: 0x1000 + i * 8, index: i as u32, klass };
        }
        let mut b = a;
        a.sort_unstable_by(entry_cmp);
        for i in 1..b.len() {
            let v = b[i];
            let mut j = i;
            while j > 0 && entry_less(&v, &b[j - 1]) {
                b[j] = b[j - 1];
                j -= 1;
            }
            b[j] = v;
        }
        for i in 0..a.len() {
            assert_eq!(a[i].index, b[i].index);
            assert_eq!(a[i].pointer, b[i].pointer);
        }
    }
}
