//! Undo the permutation only after the pass ends and the list still matches the one published.
use x4::data::gravidar;
use x4::{Address, os, thread};

use super::c_api as c;
use super::order_apply::{place, set_end, snapshot};
use super::state::{add, stage, table};
use super::types::STRIDE;
use super::x4_needs::{list_lock, ready_lock};

/// Require the original bounds, translated priority and every published sector before moving any slot.
fn restore_locked(worker: Address) -> Option<()> {
    let bounds = worker.offset(gravidar::SECTOR_LIST).read::<[usize; 2]>()?;
    let saved = table(&c::order_bounds);
    let priority = worker.offset(gravidar::PLAYER_SECTOR_INDEX);
    if bounds[0] != saved.at(0)
        || bounds[1] != saved.at(1)
        || priority.read::<u64>()? != c::priority_portable.get()
    {
        return None;
    }
    let begin = Address::new(bounds[0]);
    let count = c::order_count.get() as usize;
    let sectors = table(&c::order_sectors);
    if (0..count).any(|i| begin.offset(i * STRIDE).load_plain::<usize>() != sectors.at(i)) {
        return None;
    }
    snapshot(begin, count);
    for index in 0..count {
        place(begin, index, table(&c::perm).at(index) as usize);
    }
    priority.store_plain(c::priority_native.get());
    if c::left.get() != 0 {
        set_end(worker, bounds[0] + count * STRIDE);
    }
    c::permuted.set(0);
    add(&c::order_restores, 1);
    Some(())
}

/// True means restored or already native, false means busy. A changed vector is a hard failure.
fn restore_order(worker: Address) -> Result<bool, ()> {
    if c::permuted.get() == 0 {
        return Ok(true);
    }
    let result = ready_lock(worker).plain(|| {
        if worker.offset(gravidar::IDLE).load_plain::<u8>() != 1 {
            return Ok(false);
        }
        list_lock(worker).plain(|| restore_locked(worker)).map(|()| true).ok_or(())
    });
    if result.is_err() {
        stage(c"order_changed", false);
    }
    result
}

/// Before the next publish the worker must be idle and back in its native order.
pub fn settle() -> bool {
    if c::armed() == 0 || c::permuted.get() == 0 {
        return true;
    }
    match restore_order(c::worker()) {
        Ok(true) => true,
        Ok(false) => stage(c"order_busy", false),
        Err(()) => false,
    }
}

/// At stop release a held worker, wait at most five seconds for restoration, then forget the frame.
pub fn restore() {
    if c::armed() == 0 || c::restored.get() != 0 {
        return;
    }
    let worker = c::worker();
    if !worker.is_null() && c::held.get() != 0 {
        ready_lock(worker).plain(|| {
            let ready = worker.offset(gravidar::IDLE);
            if ready.load_plain::<u8>() == 0 {
                ready.store_plain(1u8);
            }
            c::held.set(0);
        });
    }
    let started = os::tick_count64();
    while !worker.is_null() && c::permuted.get() != 0 {
        if restore_order(worker).is_err() || os::tick_count64().wrapping_sub(started) >= 5000 {
            break;
        }
        thread::sleep(1);
    }
    c::set_slot(Address::NULL);
    c::schedule_entry.set(0);
    c::restored.set(i32::from(c::permuted.get() == 0));
}
