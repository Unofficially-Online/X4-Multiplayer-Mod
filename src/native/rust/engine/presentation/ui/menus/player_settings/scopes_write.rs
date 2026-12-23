//! The swap's entry on the UI thread: X4's canonical player's fields take slot k's values (and its cover faction)
//! for the length of a scope: an apply, client k's view, client k's presentation.
use x4::{Address, CText, os};

use super::c_api;
use super::scopes_restore::close;
use super::state::{STATE, bump};
use super::types::{AT_PAINT, DEPTH, KIND_APPLY, KIND_PRESENT, KIND_VIEW, PLAYER_SLOTS, REGIONS};
use super::world_read::{live, load_pointer};

/// Slot `slot` (2..N) has a table in use (pss_slot_ready).
pub fn slot_ready(slot: u32) -> bool {
    let k = slot as usize;
    (2..=PLAYER_SLOTS).contains(&k) && STATE.slots[k].used.get() != 0 && STATE.slots[k].filled.get() != 0
}

/// Some(slot k's paint theme pointer, possibly NULL) when player_settings is armed and slot k is ready,
/// else None (pss_slot_paint_theme).
pub fn slot_paint_theme(slot: u32) -> Option<Address> {
    if STATE.armed.get() == 0 || !slot_ready(slot) {
        return None;
    }
    Some(load_pointer(live(slot as usize, AT_PAINT)))
}

/// Enter a scope of `kind` for `slot`: true entered; false refused and counted (another slot's scope is open, an
/// apply inside anything, or nothing to hold) (pss_swap_enter).
pub fn enter(slot: u32, kind: u32, cover: bool) -> bool {
    let swap = &STATE.swap;
    let depth = swap.depth.get() as usize;
    let player = if depth != 0 { swap.player.get() } else { c_api::player() };
    if STATE.armed.get() == 0
        || player.is_null()
        || !slot_ready(slot)
        || depth >= DEPTH
        || os::thread_id() != c_api::ui_thread()
        || (depth != 0
            && (swap.slot.get() != slot || kind == KIND_APPLY || u32::from(swap.kind.at(0)) == KIND_APPLY))
    {
        bump(&STATE.counters.swap_refused);
        return false;
    }
    if depth == 0 {
        let values = c_api::slot_values(slot as usize);
        for region in (0..REGIONS).map(c_api::region) {
            let field = player.offset(region.offset);
            c_api::copy(c_api::saved_at(region.at), field, region.size);
            c_api::copy(field, values.offset(region.at), region.size);
        }
        swap.player.set(player);
        swap.slot.set(slot);
    }
    let mut covered = 0u8;
    if cover && swap.cover_on.get() == 0 {
        let cover_at = player.offset(x4::data::entity::COVER);
        swap.saved_cover.set(load_pointer(cover_at));
        let faction = Address::new(STATE.slots[slot as usize].faction.get().value());
        swap.cover_faction.set(faction);
        cover_at.store_plain(faction);
        swap.cover_on.set(1);
        covered = 1;
    }
    swap.kind.set_at(depth, kind as u8);
    swap.covered.set_at(depth, covered);
    swap.depth.set(depth as u32 + 1);
    bump(&STATE.counters.swaps[kind as usize]);
    true
}

/// The presentation scope's part (players/slots/pilot_present.h pres_enter / pres_leave) (pss_present_hook).
pub fn present_hook(enter_scope: bool) {
    let swap = &STATE.swap;
    if enter_scope {
        let slot = c_api::presented_slot();
        if swap.present_on.get() == 0 && slot_ready(slot) {
            swap.present_on.set(u32::from(enter(slot, KIND_PRESENT, false)));
        }
    } else if swap.present_on.get() != 0 {
        swap.present_on.set(0);
        if !close(KIND_PRESENT, false) {
            STATE.why.set(CText::of(c"player_settings_present"));
            c_api::async_fail(CText::of(c"player_settings_present"));
        }
    }
}

/// The faction family's apply of a replayed setter of slot `slot` (pss_apply_enter).
pub fn apply_enter(slot: u32) -> bool {
    enter(slot, KIND_APPLY, true)
}

/// The apply's end: committed values go into the slot's table (pss_apply_leave).
pub fn apply_leave(commit: bool) -> bool {
    close(KIND_APPLY, commit)
}

/// Client k's player information view opens (pss_view_enter).
pub fn view_enter(slot: u32) -> bool {
    STATE.armed.get() != 0 && slot_ready(slot) && enter(slot, KIND_VIEW, true)
}

/// Client k's player information view closes (pss_view_leave).
pub fn view_leave() -> bool {
    close(KIND_VIEW, false)
}
