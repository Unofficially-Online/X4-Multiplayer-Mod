//! Cache zone permutations only while the sealed identity table and the group's runtime IDs agree.
use x4::Cell;
use x4::c::CVar;

use super::c_api as c;
use super::keys_order::key_of;
use super::state::{add, table};
use super::types::{NONE, PLANS, POOL, PRIME, Plan, SAVED};

/// Parallel flag per plan: 1 if any zone in the plan is not `SAVED`, allowing generation bumps to skip
/// re-scanning all-saved sectors without altering `Plan`'s C ABI layout.
static PLAN_UNSAVED: Cell<[u8; PLANS]> = Cell::new([0; PLANS]);

/// Keep the pool contents. Clearing the descriptors makes every previous allocation unreachable.
pub fn flush() {
    c::clear_plans();
    PLAN_UNSAVED.with_mut(|u| u.fill(0));
    c::plan_used.set(0);
    add(&c::plan_flushes, 1);
}

/// Refresh the table identity before looking at any record's cache entry.
pub fn usable() -> bool {
    if c::plan_on.get() == 0 || c::sealed() == 0 {
        return false;
    }
    let epoch = c::epoch();
    let count = c::identity_count();
    let table = c::identities();
    if epoch == 0 {
        return false;
    }
    if epoch != c::plan_epoch.get() || count != c::plan_count.get() || table != c::plan_table() {
        flush();
        c::plan_epoch.set(epoch);
        c::plan_count.set(count);
        c::set_plan_table(table);
    }
    c::plan_generation.set(if c::portable() != 0 { c::generation().wrapping_add(1) } else { 0 });
    true
}

/// Copy one range between distinct static tables without putting a whole table on the stack.
fn copy<T: Copy, const N: usize, const M: usize>(
    to: &'static CVar<[T; N]>,
    dest: usize,
    from: &'static CVar<[T; M]>,
    src: usize,
    count: usize,
) {
    table(to).with_mut(|out| {
        table(from).with_mut(|input| out[dest..dest + count].copy_from_slice(&input[src..src + count]));
    });
}

/// Runtime IDs must match exactly. Revalidate unsaved keys in order up to the first difference.
fn matches(index: usize, plan: Plan, count: usize) -> bool {
    let start = plan.first as usize;
    if plan.n as usize != count {
        return false;
    }
    let same_rids = table(&c::plan_runtime).with_mut(|saved| {
        table(&c::now_runtime).with_mut(|now| saved[start..start + count] == now[..count])
    });
    if !same_rids {
        return false;
    }
    if plan.generation != c::plan_generation.get() && PLAN_UNSAVED.at(index) != 0 {
        for i in 0..count {
            let class = table(&c::plan_class).at(start + i);
            if u32::from(class) != SAVED {
                let (key, current) = key_of(table(&c::now_runtime).at(i));
                add(&c::plan_asks, 1);
                if key != table(&c::plan_key).at(start + i) || current != u32::from(class) {
                    return false;
                }
            }
        }
    }
    true
}

/// Return the saved move count on a hit. On a miss invalidate the length before recomputing.
pub fn reuse(index: usize, first: usize, count: usize) -> Option<u32> {
    let plans = table(&c::plans);
    let plan = plans.at(index);
    if !matches(index, plan, count) {
        plans.with_mut(|all| all[index].n = 0);
        add(&c::plan_misses, 1);
        return None;
    }
    if plan.generation != c::plan_generation.get() {
        plans.with_mut(|all| all[index].generation = c::plan_generation.get());
    }
    let start = plan.first as usize;
    copy(&c::perm, first, &c::plan_perm, start, count);
    let mut hash = c::order_hash.get();
    table(&c::perm).with_mut(|perm| {
        table(&c::plan_class).with_mut(|classes| {
            table(&c::plan_key).with_mut(|keys| {
                for &slot in &perm[first..first + count] {
                    let old = start + slot as usize;
                    let cls = classes[old];
                    if u32::from(cls) != NONE {
                        let word = (u64::from(cls) << 62) ^ keys[old];
                        hash = (hash ^ word).wrapping_mul(PRIME);
                    }
                }
            });
        });
    });
    c::order_hash.set(hash);
    add(&c::unmapped, u64::from(plan.unnamed));
    add(&c::unnamed_now, u64::from(plan.unnamed));
    add(&c::plan_hits, 1);
    Some(plan.moved)
}

/// Allocate only when the old range is too short. Publish the new length after all other fields.
pub fn save(index: usize, first: usize, count: usize, moved: u32, unnamed: u32) {
    let plans = table(&c::plans);
    if (plans.at(index).cap as usize) < count {
        if c::plan_used.get() as usize + count > POOL {
            flush();
        }
        plans.with_mut(|all| {
            all[index].first = c::plan_used.get();
            all[index].cap = count as u32;
        });
        c::plan_used.set(c::plan_used.get() + count as u32);
    }
    let start = plans.at(index).first as usize;
    copy(&c::plan_runtime, start, &c::now_runtime, 0, count);
    copy(&c::plan_key, start, &c::keys, 0, count);
    copy(&c::plan_class, start, &c::classes, 0, count);
    copy(&c::plan_perm, start, &c::perm, first, count);
    let has_unsaved = table(&c::classes).with_mut(|cls| cls[..count].iter().any(|&v| u32::from(v) != SAVED));
    PLAN_UNSAVED.set_at(index, u8::from(has_unsaved));
    plans.with_mut(|all| {
        let plan = &mut all[index];
        plan.moved = moved;
        plan.unnamed = unnamed;
        plan.generation = c::plan_generation.get();
        plan.n = count as u32;
    });
}
