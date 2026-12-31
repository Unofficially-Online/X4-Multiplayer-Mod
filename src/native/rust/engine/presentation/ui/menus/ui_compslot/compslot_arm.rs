//! Arming: claims the UI guard's five entries this module decides, checks the pins of X4's code it calls, and
//! clears the counters (gate.ui_compslot, after the replay and the guard's table, before the first tick).
use x4::facts::Function;
use x4::{Address, CText, Ordering, data, image, mem};

use super::c_api::{self, DetailsFn, MessageFn, PanelInfoFn};
use super::state::{STATE, clear};
use super::types::{MODE_PASS, NO_INDEX};

/// The guard entry of kind FFI (`ffi`) or Lua with this name, NO_INDEX none (C's search loop over uiguard_tab).
fn guard_entry(ffi: bool, name: CText) -> u32 {
    let mut i = 0;
    while i < c_api::guard_count() && i < c_api::guard_max() {
        if c_api::guard_entry_is(i, i32::from(ffi), name) != 0 {
            return i;
        }
        i += 1;
    }
    NO_INDEX
}

/// X4's function at its RVA in the image at `base` matches its pin (C's hash_ok(X4B(pnat_base, rva), size, sha)).
fn pinned(base: Address, function: &Function) -> bool {
    mem::hash_ok_at(image::address_in(base, function.rva).as_c(), function.size, function.sha())
}

/// gate.ui_compslot(): 1 armed, else the replay's refusal (0) with its reason (uics_arm).
pub fn arm() -> i32 {
    if STATE.arming.armed.is_set() {
        return 1;
    }
    if c_api::replay_armed() == 0 {
        return c_api::replay_refuse(CText::of(c"compslot_needs_replay"));
    }
    let export_index = guard_entry(true, CText::of(c"PerformCompSlotPlayerAction"));
    STATE.arming.export_index.set(export_index);
    if export_index == NO_INDEX {
        return c_api::replay_refuse(CText::of(c"compslot_guard_entry"));
    }
    if c_api::claim_export(export_index) == 0 {
        STATE.arming.export_index.set(NO_INDEX);
        return c_api::replay_refuse(c_api::guard_claim_why());
    }
    // The target system's instant action: with its two functions pinned; else the guard keeps refusing it.
    STATE.arming.action_index.set(NO_INDEX);
    let base = c_api::image_base();
    if !base.is_null()
        && pinned(base, &data::ui_message::proposed::pin::BY_ID)
        && pinned(base, &data::lua::proposed::function::GET_MESSAGE_DETAILS3)
    {
        STATE.functions.message.set(c_api::code::<MessageFn>(image::address_in(
            base,
            data::ui_message::proposed::pin::BY_ID.rva,
        )));
        STATE.functions.details.set(c_api::code::<DetailsFn>(image::address_in(
            base,
            data::lua::proposed::function::GET_MESSAGE_DETAILS3.rva,
        )));
        let action_index = guard_entry(false, CText::of(c"PerformAction"));
        STATE.arming.action_index.set(action_index);
        if action_index != NO_INDEX && c_api::claim_action(action_index) == 0 {
            STATE.arming.action_index.set(NO_INDEX);
        }
    }
    // The transporter menu's way out.
    let transport_index = guard_entry(true, CText::of(c"TransportPlayerToTarget"));
    STATE.arming.transport_index.set(transport_index);
    if transport_index != NO_INDEX && c_api::claim_transport(transport_index) == 0 {
        STATE.arming.transport_index.set(NO_INDEX);
    }
    clear(&STATE.counts.menus);
    clear(&STATE.counts.transports);
    clear(&STATE.counts.scans);
    clear(&STATE.counts.crate_stale);
    clear(&STATE.counts.crate_applied);
    clear(&STATE.counts.consoles);
    // "Go to Ship".
    let teleport_index = guard_entry(true, CText::of(c"TeleportPlayerTo"));
    STATE.arming.teleport_index.set(teleport_index);
    if teleport_index != NO_INDEX && c_api::claim_teleport(teleport_index) == 0 {
        STATE.arming.teleport_index.set(NO_INDEX);
    }
    for counter in [
        &STATE.counts.goto_captured,
        &STATE.counts.goto_refused,
        &STATE.counts.goto_applied,
        &STATE.counts.goto_stale,
        &STATE.counts.goto_suits,
    ] {
        clear(counter);
    }
    // A station's control panel: the question's Yes, with the execute and the query pinned.
    STATE.arming.hack_index.set(NO_INDEX);
    let base = c_api::image_base();
    let hack_pinned = !base.is_null()
        && pinned(base, &data::hack_panel_action::proposed::function::EXECUTE)
        && pinned(base, &data::lua::proposed::pin::GET_CONTROL_PANEL_INFO_WHOLE);
    STATE.arming.hack_pinned.set(hack_pinned);
    STATE.functions.panel_info.set(if hack_pinned {
        c_api::code::<PanelInfoFn>(image::address_in(
            c_api::image_base(),
            data::lua::proposed::pin::GET_CONTROL_PANEL_INFO_WHOLE.rva,
        ))
    } else {
        None
    });
    if hack_pinned {
        STATE.arming.hack_index.set(guard_entry(true, CText::of(c"StartControlPanelHack")));
    }
    let hack_index = STATE.arming.hack_index.get();
    if hack_index != NO_INDEX && c_api::claim_hack(hack_index) == 0 {
        STATE.arming.hack_index.set(NO_INDEX);
    }
    for counter in [
        &STATE.counts.hack_menus,
        &STATE.counts.hack_refused,
        &STATE.counts.hack_captured,
        &STATE.counts.hack_applied,
        &STATE.counts.hack_stale,
        &STATE.counts.bomb_applied,
        &STATE.counts.bomb_stale,
        &STATE.counts.switch_applied,
        &STATE.counts.switch_stale,
        &STATE.counts.switch_refused,
    ] {
        clear(counter);
    }
    // Slot 1's seat at the apply.
    let base = c_api::image_base();
    STATE.arming.seat_pinned.set(
        !base.is_null()
            && pinned(base, &data::control_position_action::proposed::pin::IS_POSSIBLE_WHOLE)
            && pinned(base, &data::control_position_action::proposed::function::EXECUTE),
    );
    clear(&STATE.counts.seat_forced);
    clear(&STATE.counts.seat_plain);
    STATE.shadow.action.set(Address::NULL);
    c_api::parts_arm();
    for counter in [
        &STATE.counts.captured,
        &STATE.counts.refused,
        &STATE.counts.applied,
        &STATE.counts.stale,
        &STATE.counts.passed,
        &STATE.counts.peeks,
        &STATE.counts.faults,
    ] {
        clear(counter);
    }
    STATE.call.last.set(0);
    c_api::chair_arm(STATE.arming.seat_pinned.raw());
    STATE.hint_slot.set(0);
    clear(&STATE.counts.seat_clicks);
    clear(&STATE.counts.seat_whys);
    clear(&STATE.counts.seat_picks);
    clear(&STATE.counts.instant);
    STATE.talk.set(0);
    c_api::go_clear();
    clear(&STATE.counts.talks);
    clear(&STATE.counts.talks_taken);
    STATE.call.mode.swap(MODE_PASS, Ordering::SeqCst);
    STATE.arming.on.set(true);
    STATE.arming.armed.set(true);
    1
}
