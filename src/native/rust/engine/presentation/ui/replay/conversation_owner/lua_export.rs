//! Lua: gate.conversation_owner(1), gate.conversation_ends(1), gate.conversation_owner_frame() (the probe),
//! gate.conversation_owner_take(k, a), gate.conversation_owner_may(k) (the replay core, at the apply),
//! gate.conversation_owner_status(), gate.conversation_owner_state() and _restore(text) (hot join). UI thread.
use x4::lua::Lua;
use x4::{Row, float, math};

use super::types::{ANSWER_GRACE, GRACE};
use super::{c_api, owner_arm, owner_take, status_write, waiting_talks};

/// A Lua number that is a whole player slot 1..PILOT_SLOTS (C: isfinite, the range, floor).
fn whole_slot(slot: f64) -> Option<u32> {
    let is_slot = slot.is_finite()
        && slot >= 1.0
        && slot <= f64::from(c_api::player_slots())
        && math::floor(slot) == slot;
    is_slot.then(|| float::to_u32_c(slot))
}

/// gate.conversation_owner(1): 1 armed (C: lua_conversation_owner).
pub fn conversation_owner(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && owner_arm::arm();
    lua.push_flag(armed);
    1
}

/// gate.conversation_ends(1): 1 armed (C: lua_conversation_ends).
pub fn conversation_ends(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && owner_arm::ends_arm();
    lua.push_flag(armed);
    1
}

/// gate.conversation_owner_frame(): the owner, 0 nobody; -1 when a slot is not ours any more; and the player whose
/// talk waits behind another player's, 0 none (C: lua_conversation_owner_frame).
pub fn conversation_owner_frame(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() && owner_arm::check();
    if ok {
        owner_take::look_guard();
    }
    let owner = if ok { f64::from(owner_take::frame(c_api::issued())) } else { -1.0 };
    lua.push_number(owner);
    lua.push_number(if ok { f64::from(waiting_talks::other()) } else { 0.0 });
    2
}

/// gate.conversation_owner_take(k, a): 1 taken for slot k, 0 busy; a = 1 an answer's hold; a = 2 slot k's click named a
/// person this PC does not have: applied, nothing taken; 1 when every PC was told so (C: lua_conversation_owner_take).
pub fn conversation_owner_take(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    if lua.number(2) == 2.0 {
        let slot = whole_slot(slot).filter(|_| c_api::accept_ui());
        lua.push_flag(slot.is_some_and(|slot| owner_take::click(slot, c_api::issued())));
        return 1;
    }
    let grace = if lua.number(2) == 1.0 { ANSWER_GRACE } else { GRACE };
    let taken = c_api::accept_ui()
        && whole_slot(slot).is_some_and(|slot| owner_take::take_for(slot, c_api::issued(), grace));
    lua.push_flag(taken);
    1
}

/// gate.conversation_owner_may(k): 1 slot k may answer (C: lua_conversation_owner_may).
pub fn conversation_owner_may(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let may = c_api::accept_ui() && whole_slot(slot).is_some_and(owner_take::may);
    lua.push_flag(may);
    1
}

/// Apply a skip from the conversation owner's event while the owner module is armed.
pub fn conversation_skipline(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() && super::state::STATE.armed.get() != 0 && c_api::skip_line() != 0);
    1
}

/// gate.conversation_owner_status(): the CONVERSATION_OWNER row (C: lua_conversation_owner_status).
pub fn conversation_owner_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1024];
    let length = {
        let mut row = Row::begin(&mut out);
        status_write::status(&mut row);
        row.end()
    };
    lua.push_text(&out[..length.max(0) as usize]);
    1
}

/// gate.conversation_owner_state(): the hot join's text, nil when it does not fit
/// (C: lua_conversation_owner_state).
pub fn conversation_owner_state(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 64];
    let length = c_api::join_state(&mut out);
    if length > 0 {
        lua.push_text(&out[..length as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.conversation_owner_restore(text): 1 restored (C: lua_conversation_owner_restore).
pub fn conversation_owner_restore(lua: &mut Lua) -> i32 {
    let restored = c_api::accept_ui() && lua.text(1).is_some_and(c_api::join_restore);
    lua.push_flag(restored);
    1
}
