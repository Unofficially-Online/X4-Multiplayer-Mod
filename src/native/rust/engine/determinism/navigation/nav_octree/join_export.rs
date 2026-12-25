//! The saver transfers the active assignment ring and visibility in its own table order.
use super::c_api::{self as c, Array, Output};
use super::types::{AGREED, Assignment, JoinKey, NOCT_RECORDS, VISIBLE};
use super::{apart_track, order_compute, records_apply};

/// Admission transfers are defined only for an armed cache in agreed mode.
pub fn enabled() -> bool {
    c::installed() != 0 && c::lock_ready() != 0 && c::mode() == AGREED
}

/// Preserve the assignment even when its record no longer matches the saved generation.
fn assignment(index: u64) -> Assignment {
    let order = order_compute::at(index).get();
    let live = records_apply::find(order.key).is_some_and(|slot| {
        let item = slot.get();
        item.generation == order.generation && item.live()
    });
    Assignment {
        index,
        id: order.key >> 1,
        assigned: order.assigned,
        flag: (order.key & 1) as u8,
        agreed: order.agreed,
        shown: order.shown,
        live: u8::from(live),
        pad: [0; 4],
    }
}

/// Write the header and both arrays while locked, transferring ownership to session join. With the players apart
/// only that is told: the joiner shows its own octrees as they are finished, too.
pub fn export(head: Array<u64>, entries: Output<Assignment>, hidden: Output<JoinKey>) -> bool {
    entries.clear_pointer();
    hidden.clear_pointer();
    hidden.set_count(0);
    entries.set_count(0);
    if !enabled() {
        return false;
    }
    c::enter();
    let n = c::next_index.get().wrapping_sub(c::shown_index()) as usize;
    let assignments = Array::zeroed(n);
    let held = if apart_track::on() { 0 } else { c::hidden_count.get() };
    let keys = Array::zeroed(held as usize);
    let (Some(assignments), Some(keys)) = (assignments, keys) else {
        c::leave();
        if let Some(array) = assignments {
            array.free();
        }
        if let Some(array) = keys {
            array.free();
        }
        return false;
    };
    head.set(0, c::next_index.get());
    head.set(1, c::shown_index());
    head.set(2, c::agreed_total.get() | if apart_track::on() { apart_track::HEAD } else { 0 });
    head.set(3, c::keys_hash.get());
    for i in 0..n {
        assignments.set(i, assignment(c::shown_index().wrapping_add(i as u64)));
    }
    for i in 0..keys.count() {
        let item = c::entry(&c::hidden, i).get();
        keys.set(i, JoinKey::new(item.key, item.due));
    }
    entries.set_count(n as u32);
    hidden.set_count(held);
    entries.give(assignments);
    hidden.give(keys);
    c::leave();
    true
}

/// Count first so the transfer owns precisely the visible records, in table order.
fn visible() -> Option<(Array<JoinKey>, u32)> {
    let count = (0..NOCT_RECORDS).filter(|&i| c::entry(&c::records, i).get().state == VISIBLE).count();
    let shown = Array::zeroed(count)?;
    let mut written = 0;
    for i in 0..NOCT_RECORDS {
        if written == count {
            break;
        }
        let item = c::entry(&c::records, i).get();
        if item.state == VISIBLE {
            shown.set(written, JoinKey::new(item.key, 0));
            written += 1;
        }
    }
    Some((shown, written as u32))
}

/// Publish this second export only after releasing the octree lock. None with the players apart.
pub fn export_shown(output: Output<JoinKey>) -> bool {
    output.clear_pointer();
    output.set_count(0);
    if !enabled() || apart_track::on() {
        return false;
    }
    let Some((rows, count)) = c::locked(visible) else {
        return false;
    };
    output.give(rows);
    output.set_count(count);
    true
}
