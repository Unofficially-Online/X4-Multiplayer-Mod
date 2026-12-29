//! A late joiner's list may hold a sector the session's radar does not go round.
use x4::Address;
use x4::data::gravidar;

use super::c_api as c;
use super::cursor_read::list;
use super::keys_resolve::{PlanError, plan};
use super::state::table;
use super::types::CAPACITY;
use super::x4_needs::{list_lock, ready_lock};

/// Mark what this list has beside the session's keys. None when the list cannot be read or lacks one of them.
fn mark(worker: Address, n: usize, session: impl Fn(usize) -> u64) -> Option<u32> {
    let (bounds, count) = list(worker, CAPACITY)?;
    // Two sectors with one key are sorted, too: what is left out needs no key of its own.
    if matches!(plan(Address::new(bounds[0]), count), Err(PlanError::Unreadable)) {
        return None;
    }
    let (mut at, mut left) = (0, 0);
    for new in 0..count {
        let entry = table(&c::perm).at(new) as usize;
        if at < n && session(at) == table(&c::keys).at(entry) {
            at += 1;
        } else {
            table(&c::left_out).set_at(entry, 1);
            left += 1;
        }
    }
    (at == n).then_some(left)
}

/// X4 builds the list at a load and never again, so a sector made in the running game (the empty one behind a
/// presentation) is in the joiner's list and not in the session's: a longer round, in which every place is another
/// sector's. `session` is the session's round as `n` keys in its order; what this list has beside them is left out
/// of every pass. False when the two cannot be made alike: then nothing is left out.
pub fn leave_out(n: usize, session: impl Fn(usize) -> u64) -> bool {
    let clear = || table(&c::left_out).with_mut(|marks| marks.fill(0));
    c::left.set(0);
    clear();
    let worker = c::worker();
    if n == 0 || worker.is_null() {
        return n == 0;
    }
    let left = ready_lock(worker).plain(|| {
        let idle = worker.offset(gravidar::IDLE).load_plain::<u8>() == 1 && c::permuted.get() == 0;
        if idle { list_lock(worker).plain(|| mark(worker, n, &session)) } else { None }
    });
    match left {
        Some(left) => c::left.set(left),
        None => clear(),
    }
    left.is_some()
}
