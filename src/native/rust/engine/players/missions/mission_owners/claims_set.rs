//! Claims of a cue for a slot: replayed accepts, a continued game's claims up a tree, the frame rule's own
//! claims; a full table loses the claims of cues that are gone (the same on every PC: the cues are the
//! simulation's).
use x4::Address;
use x4::data::cue;

use super::c_api::{self, sample_u64};
use super::owners_find;
use super::state::{STATE, count};
use super::types::{DEPTH, OWNERS, OWNERS_KEPT, OWNERS_SWEEP, SLOT_MASK, SLOT_ONCE, SLOTS_U32};

/// Count the claims with SLOT_ONCE again (mpp_once_recount).
pub fn recount_once() {
    let n = STATE.count.get() as usize;
    let once = (0..n).filter(|&i| STATE.owners.at(i).slot & SLOT_ONCE != 0).count();
    STATE.once_count.set(once as u32);
}

/// A full table: the claims of cues that are gone leave it, the others keep their order; only with the engine's
/// map at hand. How many left (mpp_prune).
fn prune() -> u32 {
    if c_api::replay_find_set() == 0 {
        return 0;
    }
    let count_before = STATE.count.get();
    let mut kept = 0usize;
    for i in 0..count_before as usize {
        let claim = STATE.owners.at(i);
        if !c_api::mission_cue(claim.cue).is_null() {
            STATE.owners.set_at(kept, claim);
            kept += 1;
        }
    }
    let gone = count_before - kept as u32;
    STATE.count.set(kept as u32);
    recount_once();
    STATE.counts.pruned.fetch_add(i64::from(gone), x4::Ordering::SeqCst);
    gone
}

/// Slot k owns this cue from now on (a later claim takes it over); k may carry SLOT_ONCE. False when the table is
/// full (mpp_claim_id).
pub fn claim_id(k: u32, cue_id: u64) -> bool {
    let n = STATE.count.get() as usize;
    if let Some(i) = (0..n).find(|&i| STATE.owners.at(i).cue == cue_id) {
        let mut claim = STATE.owners.at(i);
        if claim.slot & SLOT_ONCE != 0 {
            STATE.once_count.drop_one();
        }
        if k & SLOT_ONCE != 0 {
            STATE.once_count.bump();
        }
        claim.slot = k;
        STATE.owners.set_at(i, claim);
        count(&STATE.counts.claims);
        return true;
    }
    // A search walks every row, so what a big page left behind goes again. By the count alone: a friend who joined has
    // the same rows and does it at the same claim.
    if n >= OWNERS_SWEEP && n.is_multiple_of(64) {
        prune();
    }
    if STATE.count.get() as usize >= OWNERS {
        count(&STATE.counts.full);
        return false;
    }
    let at = STATE.count.get() as usize;
    let mut claim = STATE.owners.at(at);
    claim.cue = cue_id;
    claim.slot = k;
    STATE.owners.set_at(at, claim);
    STATE.count.bump();
    STATE.counts.most.fetch_max(i64::from(STATE.count.get()), x4::Ordering::SeqCst);
    count(&STATE.counts.claims);
    if k & SLOT_ONCE != 0 {
        STATE.once_count.bump();
    }
    true
}

/// Room for a part a script makes in a frame of its owner. A mod's page makes many hundreds at once (player
/// 2's settings page: over 512, 27 Dec): they never take the table's last places, so a mission taken in that
/// moment still finds one (mpp_room_for_made).
pub fn room_for_made() -> bool {
    let room = || (STATE.count.get() as usize) < OWNERS - OWNERS_KEPT;
    if STATE.generating.get() != 0 || room() || (prune() != 0 && room()) {
        return true;
    }
    count(&STATE.counts.full);
    false
}

/// A replayed accept: slot k claims the offer cue with this runtime ID (k may carry SLOT_ONCE); false when the cue is
/// gone here or the table is full (mpp_claim).
pub fn claim(k: u32, cue_id: u64) -> bool {
    if c_api::armed() == 0 || !(1..=SLOTS_U32).contains(&(k & !SLOT_ONCE)) {
        return false;
    }
    if c_api::mission_cue(cue_id).is_null() {
        count(&STATE.counts.claim_gone);
        return false;
    }
    claim_id(k, cue_id)
}

/// The cue with this runtime ID, null when it is gone (mpp_cue_of).
fn cue_of(cue_id: u64) -> Address {
    match STATE.claim_cue.get() {
        Some(test_cue) => test_cue(cue_id),
        None => c_api::mission_cue(cue_id),
    }
}

/// The cue this one lies under, null for a script's own first cues (mpp_parent_of).
fn parent_of(cue_at: Address) -> Address {
    match sample_u64(cue_at.offset(cue::PARENT)) {
        Some(parent) if parent != 0 && owners_find::is_cue_at(Address::new(parent as usize)) => {
            Address::new(parent as usize)
        }
        _ => Address::NULL,
    }
}

/// The first cue of the script above this one, itself when it is one (mpp_story_root).
fn root_of(cue_at: Address) -> Address {
    let mut at = cue_at;
    for _ in 0..DEPTH {
        let parent = parent_of(at);
        if parent.is_null() {
            return at;
        }
        at = parent;
    }
    Address::NULL
}

/// A stock story is slot k's from now on, whole, as if it had accepted its offer: the first cue above this
/// step is claimed for good (mpp_claim_story).
pub fn claim_story(k: u32, step: Address) -> bool {
    // The claims "once" of single steps below it go, and so do those of the slot that held the story
    // (STORY_PASS): the nearest owner would win. Another slot's own claim below it stays.
    let held = owners_find::slot_of(step);
    let root = root_of(step);
    let id = if root.is_null() { 0 } else { sample_u64(root.offset(cue::ID)).unwrap_or(0) };
    if id == 0 || !claim_id(k, id) {
        return false;
    }
    let mut kept = 0usize;
    for i in 0..STATE.count.get() as usize {
        let claim = STATE.owners.at(i);
        let goes =
            claim.cue != id && (claim.slot & SLOT_ONCE != 0 || (held != 0 && claim.slot & SLOT_MASK == held));
        let below = if goes { cue_of(claim.cue) } else { Address::NULL };
        if below.is_null() || root_of(below) != root {
            STATE.owners.set_at(kept, claim);
            kept += 1;
        }
    }
    STATE.count.set(kept as u32);
    recount_once();
    true
}

/// The claim of the cue `up` parents above this one (a continued game's claim of a generated mission's root,
/// which Lua cannot name) (mpp_claim_up).
pub fn claim_up(k: u32, cue_id: u64, up: u32) -> bool {
    if c_api::armed() == 0 || !(1..=SLOTS_U32).contains(&k) || up >= DEPTH {
        return false;
    }
    let mut at = cue_of(cue_id);
    let mut i = 0;
    while !at.is_null() && i < up {
        at = parent_of(at);
        i += 1;
    }
    let id = if at.is_null() { None } else { sample_u64(at.offset(cue::ID)) };
    match id {
        Some(id) if id != 0 => claim_id(k, id),
        _ => {
            count(&STATE.counts.claim_gone);
            false
        }
    }
}
