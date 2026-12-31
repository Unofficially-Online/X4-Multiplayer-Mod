//! New root instances follow their slot: X4's two calls that make root instances go through the constructor's
//! hook. A frame's cue is the static cue while it makes an instance, so the frame rule never sees the instance
//! being made: the constructor does.
use x4::Address;
use x4::data::cue;

use super::c_api;
use super::claims_set;
use super::leak_latch;
use super::owners_find::{owner_of, slot_of};
use super::shown_latch;
use super::state::{STATE, count};
use super::types::SLOTS_U32;

/// MD::Cue_CreateInstance's prototype (this, the static cue, the parent instance) -> the instance.
pub type CreateFn = extern "C" fn(Address, Address, Address) -> Address;

/// A root instance was made: while slot k's own work runs in its scope (its offers' generation, or a frame of a
/// cue it owns further up the MD stack), the new instance is slot k's (mpp_created_root).
pub fn created_root(made: Address) {
    let scope = c_api::scope_slot();
    if c_api::armed() == 0 || made.is_null() || !x4::gate::on_frame_thread() {
        return;
    }
    if let Some(slot) = take_expected() {
        if slot_of(made) == 0
            && let Some(id) = made.offset(cue::ID).read::<u64>()
            && id != 0
            && owner_of(id) == 0
            && claims_set::claim_id(slot, id)
        {
            count(&STATE.counts.expect_claimed);
        }
        return;
    }
    leak_latch::opened(made);
    // Slot 1's own work: a frame of a cue slot 1 owns, outside every scope.
    let k = if scope != 0 {
        scope
    } else if (STATE.notices_on.get() != 0 || STATE.gen1_depth.get() != 0) && STATE.depth1.get() != 0 {
        1
    } else {
        shown_latch::made(made);
        0
    };
    if !(1..=SLOTS_U32).contains(&k) || (k >= 2 && !(STATE.generating.get() == k || STATE.depth.get() != 0)) {
        return;
    }
    count(&STATE.counts.created);
    if slot_of(made) == k {
        return; // already slot k's through its parents (an instantiating sub-cue of an owned tree)
    }
    let Some(id) = made.offset(cue::ID).read::<u64>() else {
        return;
    };
    if id != 0 && owner_of(id) == 0 && claims_set::room_for_made() && claims_set::claim_id(k, id) {
        count(&STATE.counts.generated);
        if STATE.notice_depth.get() != 0 && STATE.notice_open.get() == k {
            count(&STATE.counts.notice_claims);
        }
        if k == 1 && STATE.gen1_depth.get() != 0 {
            count(&STATE.counts.gen1_claims);
        }
    }
}

/// The constructor's hook: X4's constructor, then a root instance (no parent) is checked for its slot
/// (mpp_create_hook).
pub extern "C" fn create_hook(this: Address, model: Address, parent: Address) -> Address {
    let made = cue::function::CREATE_INSTANCE.as_c_fn::<CreateFn>()(this, model, parent);
    if parent.is_null() {
        created_root(made);
    }
    made
}

/// Reserve a place before replay so even a synchronous world event sees its caller.
pub fn expect_push(k: u32, call: Option<&[u8]>) -> u64 {
    if c_api::armed() == 0 || !(1..=SLOTS_U32).contains(&k) || call != Some(b"CreateBoardingOperation") {
        return 0;
    }
    let next = STATE.expect_count.get();
    if next >= 8 {
        count(&STATE.counts.expect_dropped);
        return 0;
    }
    let token = STATE.expect_seq.get().wrapping_add(1);
    STATE.expect_seq.set(token);
    STATE.expect_slots.set_at(next as usize, k);
    STATE.expect_tokens.set_at(next as usize, token);
    STATE.expect_count.set(next + 1);
    count(&STATE.counts.expect_pushed);
    token
}

/// Removing a cancelled call must preserve the relative order of the other callers.
fn remove_entry(slots: &mut [u32], tokens: &mut [u64], i: usize) -> u32 {
    let slot = slots[i];
    slots.copy_within(i + 1.., i);
    tokens.copy_within(i + 1.., i);
    slot
}

/// Update both arrays together on the frame thread.
fn remove_expected(i: usize) -> u32 {
    let mut slots = STATE.expect_slots.load();
    let mut tokens = STATE.expect_tokens.load();
    let n = STATE.expect_count.get();
    let owner = remove_entry(&mut slots[..n as usize], &mut tokens[..n as usize], i);
    STATE.expect_slots.store(slots);
    STATE.expect_tokens.store(tokens);
    STATE.expect_count.set(n - 1);
    owner
}

/// A failed create can only withdraw its own request if the event has not already taken it.
pub fn expect_cancel(token: u64) {
    if token == 0 {
        return;
    }
    let pending = STATE.expect_count.get() as usize;
    if let Some(i) = (0..pending).find(|&i| STATE.expect_tokens.at(i) == token) {
        remove_expected(i);
        count(&STATE.counts.expect_dropped);
    }
}

/// Only the static mission creation cue can consume an expectation.
fn take_expected() -> Option<u32> {
    if STATE.expect_count.get() == 0
        || c_api::frame_present() == 0
        || c_api::frame_kind() != c_api::FRAME_KIND_MD
        || !c_api::frame_name().is(c"Boarding.OperationCreated")
    {
        return None;
    }
    Some(remove_expected(0))
}

#[cfg(test)]
mod tests {
    use super::remove_entry;

    /// A cancelled call in the middle leaves the older and newer calls in FIFO order.
    #[test]
    fn cancel_only_the_pending_create() {
        let mut slots = [2, 3, 8];
        let mut tokens = [4, 6, 7];
        assert_eq!(remove_entry(&mut slots, &mut tokens, 1), 3);
        assert_eq!(&tokens[..2], &[4, 7]);
        assert_eq!(remove_entry(&mut slots[..2], &mut tokens[..2], 0), 2);
        assert_eq!(slots[0], 8);
        assert_eq!(tokens[0], 7);
    }
}
