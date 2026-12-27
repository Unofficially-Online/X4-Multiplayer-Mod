//! Place trees and shown scripts: inside a place tree a static cue nobody owns that fires is claimed "once" for the
//! tree's slot; a claim an approach tree makes marks its script as shown to that slot while the claim stands.
use x4::Address;
use x4::data::cue;

use super::claims_set;
use super::owners_find::{self, owner_of};
use super::place_resolve::{cue_script, cue_state, static_id, story_step};
use super::state::{STATE, count};
use super::types::{SHOWN, SLOT_ONCE, SLOTS_U32, ShownRec, TREE_WATCH};

/// Mark this cue's script as shown to `slot` while the claim of `id` stands; a full list drops the oldest
/// (mpp_shown_add).
fn shown_add(cue_at: Address, id: u64, slot: u32) {
    let script = cue_script(cue_at);
    if script == 0 || !(1..=SLOTS_U32).contains(&slot) {
        return;
    }
    let count_now = STATE.shown_count.get() as usize;
    let mut i = (0..count_now).find(|&i| STATE.shown.at(i).script == script).unwrap_or(count_now);
    if i == count_now {
        if count_now == SHOWN {
            for j in 0..SHOWN - 1 {
                STATE.shown.set_at(j, STATE.shown.at(j + 1));
            }
            i = SHOWN - 1;
        } else {
            STATE.shown_count.bump();
        }
    }
    let mut record: ShownRec = STATE.shown.at(i);
    record.script = script;
    record.id = id;
    record.slot = slot;
    STATE.shown.set_at(i, record);
}

/// The slot a frame of this cue's script shows for, 0 none; a record whose claim went goes with it (mpp_shown_of).
pub fn shown_of(cue_at: Address) -> u32 {
    let script = if STATE.shown_count.get() != 0 { cue_script(cue_at) } else { 0 };
    if script == 0 {
        return 0;
    }
    let count_now = STATE.shown_count.get() as usize;
    let Some(i) = (0..count_now).find(|&i| STATE.shown.at(i).script == script) else {
        return 0;
    };
    let record = STATE.shown.at(i);
    if owner_of(record.id) == record.slot {
        return record.slot;
    }
    for j in i..count_now - 1 {
        STATE.shown.set_at(j, STATE.shown.at(j + 1));
    }
    STATE.shown_count.drop_one();
    0
}

/// A frame of the open tree begins: a static cue nobody owns that waits is watched; true when watched
/// (mpp_tree_enter_watch).
pub fn enter_watch(cue_at: Address) -> bool {
    if STATE.tree_slot.get() == 0 || cue_state(cue_at) != cue::proposed::STATE_WAITING {
        return false;
    }
    let id = static_id(cue_at);
    if id == 0 || owners_find::slot_of(cue_at) != 0 {
        return false;
    }
    let top = STATE.tree_top.get() as usize;
    if top >= TREE_WATCH {
        count(&STATE.counts.tree_full);
        return false;
    }
    let mut watch = STATE.tree_watch.at(top);
    watch.cue = cue_at.value();
    watch.id = id;
    watch.slot = STATE.tree_slot.get();
    watch.shown = STATE.tree_first.get();
    STATE.tree_watch.set_at(top, watch);
    STATE.tree_top.bump();
    count(&STATE.counts.tree_watched);
    true
}

/// ...and ends: fired and still nobody's, it is the tree's slot's until it waits again; a story's step (STORY_STEP)
/// gives that slot the whole story (mpp_tree_leave_watch).
pub fn leave_watch() {
    if STATE.tree_top.get() == 0 {
        return;
    }
    STATE.tree_top.drop_one();
    let watch = STATE.tree_watch.at(STATE.tree_top.get() as usize);
    let cue_at = Address::new(watch.cue);
    let after = cue_state(cue_at);
    if (after != cue::proposed::STATE_ACTIVE && after != cue::proposed::STATE_COMPLETE)
        || static_id(cue_at) != watch.id
        || owners_find::slot_of(cue_at) != 0
    {
        return;
    }
    if story_step(cue_at) {
        if claims_set::claim_story(watch.slot, cue_at) {
            count(&STATE.counts.story_claimed);
        }
        return;
    }
    if !claims_set::claim_id(watch.slot | SLOT_ONCE, watch.id) {
        return;
    }
    count(&STATE.counts.tree_claims);
    if watch.shown != 0 {
        shown_add(cue_at, watch.id, watch.slot);
    }
}
