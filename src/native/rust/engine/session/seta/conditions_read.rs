//! X4's conditions for SETA: asked for a voter in its frame, for an adapter's start and for MD's availability test.
use x4::guard::{self, Filter};
use x4::{Address, Ordering, data, image};

use super::c_api;
use super::own_tell;
use super::state::STATE;
use super::types::Rule;

/// X4's conditions for a player: its reason, 0 none, -1 a fault; the notification the UI displays held at none
/// for the call, because reason 6 reads this client's UI (seta_conditions).
pub fn conditions(player: Address) -> i32 {
    let mut notes = Address::new(0);
    let mut shown: u32 = 0;
    let mut masked = false;
    let displayed_id = data::notification_manager::proposed::DISPLAYED_ID.offset;
    if STATE.conditions_test.get().is_none()
        && let Some(manager) = image::read_global::<Address>(&data::notification_manager::global::INSTANCE)
    {
        notes = manager;
        if !notes.is_null()
            && let Some(id) = notes.offset(displayed_id).read::<u32>()
        {
            shown = id;
            if shown != 0 {
                notes.offset(displayed_id).store_plain::<u32>(0);
                masked = true;
            }
        }
    }
    let reason = guard::catch(Filter::AccessViolation, || c_api::conditions_call(player)).unwrap_or(-1);
    if masked {
        notes.offset(displayed_id).store_plain::<u32>(shown);
    }
    if reason < 0 {
        STATE.calls.conditions_faults.fetch_add(1, Ordering::SeqCst);
    }
    reason
}

/// md/modes.xml's own test before it sets SETA: the adapter's start for slots 2..N (seta_may_start).
pub fn may_start(player: Address) -> bool {
    if c_api::armed() == 0 || player.is_null() {
        return false;
    }
    if STATE.rule.get() == Rule::OFF {
        // the host switched SETA off
        STATE.calls.refused.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    let reason = conditions(player);
    // sector loading on: the player's own PC judged the world around it before it sent the start (own_tell)
    if reason != 0 && !(own_tell::is_loading() && own_tell::is_of_world(reason)) {
        STATE.calls.refused.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    true
}

/// MD's player.timewarp.available, asked as the frame asks the conditions; a fault is "not available", the rule
/// off is reason 1 (seta_md_available).
pub fn md_available(player: Address) -> i32 {
    STATE.calls.md_asks.fetch_add(1, Ordering::SeqCst);
    if STATE.rule.get() == Rule::OFF {
        // the host switched SETA off: "no SETA"
        STATE.calls.refused.fetch_add(1, Ordering::SeqCst);
        return 1;
    }
    let reason = conditions(player);
    if own_tell::is_loading() && own_tell::is_of_world(reason) {
        return 0; // judged by the player's own PC (own_tell)
    }
    if reason < 0 { 1 } else { reason }
}
