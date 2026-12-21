//! The stamping order: the admitted members as items, sorted by class then key by an LSD radix sort, reused
//! while the walk is unchanged (C: path_det_elapsed_us, path_det_item_order, path_det_sort_items,
//! path_det_collect).
use x4::Address;

use super::batches_read::{Walked, walk};
use super::c_api;
use super::state::{STATE, TABLES};
use super::types::{Class, Item};

/// Byte passes of the radix sort: the key's eight bytes, then the class.
const PASSES: usize = 9;
/// Values of one byte.
const BYTE_VALUES: usize = 256;

/// Microseconds between two performance-counter readings (0 when the clock went back or has no frequency).
pub fn elapsed_us(from: i64, to: i64) -> u64 {
    let f = x4::os::performance_frequency();
    if f != 0 && to >= from { (to.wrapping_sub(from).wrapping_mul(1_000_000) / f) as u64 } else { 0 }
}

/// The reference order (tests, through qsort): by class, then key.
pub fn item_order(p: &Item, q: &Item) -> i32 {
    if p.klass != q.klass {
        return if p.klass < q.klass { -1 } else { 1 };
    }
    if p.id < q.id { -1 } else { i32::from(p.id > q.id) }
}

/// Sort the first `n` items by class, then key (stable; passes whose bytes are all equal are skipped).
pub fn sort_items(items: &mut [Item], n: usize) {
    TABLES.counts.with_mut(|counts| {
        let counts: &mut [[u32; BYTE_VALUES]] = counts;
        for row in counts.iter_mut() {
            row.fill(0);
        }
        for item in &items[..n] {
            let id = item.id;
            counts[0][(id & 0xff) as usize] += 1;
            counts[1][((id >> 8) & 0xff) as usize] += 1;
            counts[2][((id >> 16) & 0xff) as usize] += 1;
            counts[3][((id >> 24) & 0xff) as usize] += 1;
            counts[4][((id >> 32) & 0xff) as usize] += 1;
            counts[5][((id >> 40) & 0xff) as usize] += 1;
            counts[6][((id >> 48) & 0xff) as usize] += 1;
            counts[7][((id >> 56) & 0xff) as usize] += 1;
            counts[8][(item.klass.value() & 0xff) as usize] += 1;
        }
        TABLES.sort_tmp.with_mut(|tmp| {
            let mut in_items = true;
            for (pass, row) in counts.iter().enumerate().take(PASSES) {
                let used = row.iter().filter(|&&c| c != 0).count();
                if used <= 1 {
                    continue; // every item has the same byte here: the pass would keep the order
                }
                let mut at = [0u32; BYTE_VALUES];
                let mut sum = 0u32;
                for v in 0..BYTE_VALUES {
                    at[v] = sum;
                    sum = sum.wrapping_add(row[v]);
                }
                let (from, to): (&mut [Item], &mut [Item]) =
                    if in_items { (&mut *items, &mut *tmp) } else { (&mut *tmp, &mut *items) };
                if pass < 8 {
                    let shift = 8 * pass;
                    for item in &from[..n] {
                        let v = ((item.id >> shift) & 0xff) as usize;
                        let pos = at[v] as usize;
                        at[v] = (pos + 1) as u32;
                        to[pos] = *item;
                    }
                } else {
                    for item in &from[..n] {
                        let v = (item.klass.value() & 0xff) as usize;
                        let pos = at[v] as usize;
                        at[v] = (pos + 1) as u32;
                        to[pos] = *item;
                    }
                }
                in_items = !in_items;
            }
            if !in_items {
                items[..n].copy_from_slice(&tmp[..n]);
            }
        });
    });
}

/// The stamping order of this walk: rebuilt and sorted only when the walk differs from the previous one.
/// 0: the walk failed; 1: done; 2: a duplicate key (fails the frame).
pub fn collect(manager: Address, nav_vtable: Address, count: &mut u32, skipped: &mut u64) -> i32 {
    let mut walked = Walked::default();
    *count = 0;
    STATE.timings.sort_us.set(0);
    let ok = walk(manager, nav_vtable, &mut walked);
    *skipped = walked.skipped;
    if !ok {
        STATE.order.valid.set(false);
        return 0;
    }
    // Runtime IDs are process-local; order by the portable saved ID.
    STATE.keys.unmapped.set(STATE.keys.unmapped.get().wrapping_add(walked.unmapped));
    STATE.keys.created.set(STATE.keys.created.get().wrapping_add(walked.created));
    if walked.same && STATE.order.valid.is_set() {
        *count = STATE.order.count.get();
        STATE.order.reuses.bump();
        return 1;
    }
    let sort_start = x4::os::performance_counter();
    let mut n = 0usize;
    for k in 0..STATE.walk.members.get() as usize {
        let e = TABLES.seq.at(k);
        if e.admitted == 0 {
            continue;
        }
        let item = if u32::from(e.klass) == c_api::KEY_CREATED {
            Item { id: e.saved, controller: e.controller, klass: Class::CREATED, pad: [0; 4] }
        } else {
            let id = if e.saved != 0 { e.saved } else { (1u64 << 63) | e.runtime };
            Item {
                id,
                controller: e.controller,
                klass: if id >> 63 != 0 { Class::LOCAL } else { Class::SAVED },
                pad: [0; 4],
            }
        };
        TABLES.items.set_at(n, item);
        n += 1;
    }
    TABLES.items.with_mut(|items| sort_items(items, n));
    STATE.order.valid.set(false);
    STATE.order.count.set(n as u32);
    *count = n as u32;
    STATE.order.rebuilds.bump();
    for i in 1..n {
        let (a, b) = (TABLES.items.at(i), TABLES.items.at(i - 1));
        if a.id == b.id && a.klass == b.klass {
            STATE.walk.valid.set(false);
            return 2;
        }
    }
    let sort_end = x4::os::performance_counter();
    STATE.timings.sort_us.set(elapsed_us(sort_start, sort_end));
    STATE.order.valid.set(true);
    1
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{Class, Item, item_order, sort_items};

    /// Unrolled 9-pass LSD radix sort matches reference `item_order` across all classes and full 64-bit IDs.
    #[test]
    fn sort_items_matches_reference_order() {
        let mut items = [Item::ZERO; 128];
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        for (i, slot) in items.iter_mut().enumerate() {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let klass = match i % 3 {
                0 => Class::SAVED,
                1 => Class::CREATED,
                _ => Class::LOCAL,
            };
            *slot = Item { id: s, controller: Address::new(0x1000 + i * 8), klass, pad: [0; 4] };
        }
        let mut expected = items;
        expected.sort_by(|a, b| match item_order(a, b) {
            x if x < 0 => core::cmp::Ordering::Less,
            x if x > 0 => core::cmp::Ordering::Greater,
            _ => core::cmp::Ordering::Equal,
        });
        let n = items.len();
        sort_items(&mut items, n);
        assert!(items == expected);
    }
}
