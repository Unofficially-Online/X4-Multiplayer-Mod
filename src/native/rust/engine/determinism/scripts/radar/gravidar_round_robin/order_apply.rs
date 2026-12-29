//! Publish the native result, then put whole sector records into a portable order for the pass.
use core::ffi::c_void;

use x4::Address;
use x4::data::{gravidar, std_vector};

use super::c_api as c;
use super::cursor_read::{list, round};
use super::keys_resolve::{PlanError, plan};
use super::state::{add, hash_word, stage, table};
use super::types::{BASIS, CAPACITY, ORDER, STRIDE};
use super::x4_needs::{list_lock, ready_lock};

/// Snapshot the live list only when nonempty. Both directions reuse this C-owned work area.
pub fn snapshot(begin: Address, count: usize) {
    if count != 0 {
        c::snapshot(begin, count * STRIDE);
    }
}

/// Copy one saved record into its destination, including the bytes following the sector pointer.
pub fn place(begin: Address, from: usize, to: usize) {
    c::place(begin.offset(to * STRIDE), from);
}

/// Where X4's vector ends.
pub fn set_end(worker: Address, end: usize) {
    worker.offset(gravidar::SECTOR_LIST).offset(std_vector::proposed::END).store_plain(end);
}

/// Save the original vector and its priority along with the identities actually written to the list. For the pass
/// a late joiner's list ends before the entries that are left out.
fn apply_locked(worker: Address) -> Result<(), PlanError> {
    let (bounds, count) = list(worker, CAPACITY).ok_or(PlanError::Unreadable)?;
    let priority = worker.offset(gravidar::PLAYER_SECTOR_INDEX);
    let native = priority.read::<u64>().ok_or(PlanError::Unreadable)?;
    let begin = Address::new(bounds[0]);
    plan(begin, count)?;
    let mut portable = native;
    let mut moved = 0;
    let mut hash = BASIS;
    let perm = table(&c::perm);
    let keys = table(&c::keys);
    let kept = round(count) as usize;
    snapshot(begin, count);
    for new in 0..count {
        let old = perm.at(new) as usize;
        place(begin, old, new);
        table(&c::order_sectors).set_at(new, begin.offset(new * STRIDE).load_plain::<usize>());
        moved += u64::from(old != new);
        if native < count as u64 && old as u64 == native {
            portable = new as u64;
        }
        if new < kept {
            hash = hash_word(hash, keys.at(old));
        }
    }
    let mut end = bounds[1];
    if c::left.get() != 0 {
        end = bounds[0] + kept * STRIDE;
        set_end(worker, end);
        add(&c::left_passes, 1);
    }
    priority.store_plain(portable);
    table(&c::order_bounds).set_at(0, bounds[0]);
    table(&c::order_bounds).set_at(1, end);
    c::order_count.set(count as u32);
    c::priority_native.set(native);
    c::priority_portable.set(portable);
    add(&c::order_moved, moved);
    let key = if portable < kept as u64 { keys.at(perm.at(portable as usize) as usize) } else { u64::MAX };
    c::order_hash.set(hash_word(hash, key));
    c::permuted.set(1);
    add(&c::orders, 1);
    Ok(())
}

/// A refused plan leaves the native order alone. The ready lock is also released on unwind.
pub fn publish_with(native: extern "C" fn(*mut c_void, u8), worker: *mut c_void, reset: u8) -> bool {
    if c::schedule_mask.get() & ORDER == 0
        || c::armed() == 0
        || c::restored.get() != 0
        || c::permuted.get() != 0
    {
        native(worker, reset);
        return c::permuted.get() == 0;
    }
    let at = Address::new(worker as usize);
    ready_lock(at).with(|| {
        native(worker, reset);
        match list_lock(at).plain(|| apply_locked(at)) {
            Ok(()) => true,
            Err(PlanError::Collision) => stage(c"order_collision", false),
            Err(_) if c::order_unmapped.get() != 0 => stage(c"order_unmapped", false),
            Err(_) => stage(c"order_read", false),
        }
    })
}

/// MoveWorker's publish entry counts failed attempts even when the native publish ran.
pub fn publish(worker: *mut c_void, reset: u8) {
    if !publish_with(gravidar::function::PUBLISH_RESULTS.as_c_fn(), worker, reset) {
        c::failure();
    }
}
