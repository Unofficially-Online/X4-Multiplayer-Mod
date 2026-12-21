//! The slots' pass: X4's own routine for every offer of slot k or of nobody, inside slot k's scope, once a second
//! (C: ofd_owner, ofd_discover_all, ofd_pass).
use x4::{Address, CText, os};

use super::c_api;
use super::entry_install::intact;
use super::offer_listed::dispatch;
use super::types::{FLAG, OFFERS_MAX, PERIOD, PHASE, PILOT_SLOTS};

/// Whose offer this is (lua_mpp_owner's rule: the slot of its cue or nearest claimed ancestor), 0 nobody's or an
/// unreadable ID; a test may answer in its place.
pub(super) fn owner(entry: Address) -> u32 {
    let mut id: u64 = 0;
    if !c_api::read_local(entry, &mut id) || id == 0 {
        return 0;
    }
    if c_api::owner_test_set() {
        return c_api::owner_test(id);
    }
    if c_api::owners_counted() { c_api::slot_of_cue(id) } else { 0 }
}

/// X4's own routine for every offer the list exports would ask about that is slot `k`'s or nobody's, for X4's
/// player of now (slot k's); false when the manager's list could not be read.
fn discover_all(manager: Address, k: u32) -> bool {
    if manager.is_null() {
        return false;
    }
    let offers = manager.offset(c_api::offers_at() as usize);
    let (mut begin, mut end) = (Address::NULL, Address::NULL);
    if !c_api::read_local(offers, &mut begin)
        || !c_api::read_local(offers.offset(8), &mut end)
        || begin.is_null()
        || end.value() < begin.value()
    {
        return false;
    }
    let size = c_api::offer_size() as usize;
    let n = (end.value() - begin.value()) / size;
    if n > OFFERS_MAX {
        return false;
    }
    c_api::pass_thread_set(os::thread_id());
    c_api::depth_add(1);
    for i in 0..n {
        let entry = begin.offset(i * size);
        let mut flag: u8 = 0;
        if !c_api::read_local(entry.offset(FLAG), &mut flag) || flag != 0 {
            continue; // the list exports skip such an entry
        }
        let owner = owner(entry);
        if owner != 0 && owner != k {
            continue;
        }
        if dispatch(entry) != 0 {
            c_api::count_listed();
        }
    }
    c_api::depth_add(-1);
    true
}

/// The slots' pass at its phase, no scope open: slot 1 as X4's own player, slot k inside its scope. An entry
/// somebody else rewrote stops the pass ("lost"): the menus would change the memory again.
pub fn pass(tick: u64) {
    if !c_api::installed()
        || !c_api::missions_armed()
        || tick % PERIOD != PHASE
        || c_api::scope_or_frame_open()
        || !c_api::on_frame_thread()
    {
        return;
    }
    let manager = c_api::manager();
    if manager.is_null() {
        return;
    }
    if !intact() {
        c_api::why_set(CText::of(c"lost"));
        return;
    }
    for k in 1..=PILOT_SLOTS {
        if k >= 2 && c_api::slot_player(k).is_null() {
            continue;
        }
        if k >= 2 && !c_api::scope_enter(k) {
            c_api::count_refused();
            continue;
        }
        if discover_all(manager, k) {
            c_api::count_pass();
        }
        if k >= 2 {
            c_api::scope_leave(k);
        }
    }
}
