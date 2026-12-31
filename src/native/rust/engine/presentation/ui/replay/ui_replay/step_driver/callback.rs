//! The probe's step function in its own Lua registry. The HUD already resolves these Lua APIs
//! as a complete set. Its reload hold, state-head check and generation sentinel apply here too.
use x4::c::{Opaque, lua_State};
use x4::{Address, CText, Global};

use crate::presentation::ui::hud_boxes::c_api as api;
use crate::presentation::ui::hud_boxes::types::{LUA_TFUNCTION, REGISTRY, STATE_HEAD};

/// Only the UI thread accesses the kept state, under the UI reload hold.
static STATE: Global<Opaque> = Global::new(Opaque::NULL);
/// A late __gc from a replaced state must not invalidate a newer one.
static GENERATION: Global<u64> = Global::new(0);
/// The protected invocation completed without a Lua error.
static SUCCESS: Global<bool> = Global::new(false);
/// Private registry key, separate from the HUD and the sentinel.
const STEP: CText = CText::of(c"x4lan.probe.step");

/// Stop using the callback without touching a potentially closed state.
pub(super) fn clear() {
    STATE.set(Opaque::NULL);
}

/// The userdata's __gc, including lua_close.
extern "C" fn forget(raw: *mut lua_State) -> i32 {
    crate::perf::map_profile::on_state_close(raw);
    let mark = api::lua_touserdata(Opaque::of_value(raw as usize), 1);
    if !mark.is_null() && mark.load_plain::<u64>() == GENERATION.get() {
        clear();
    }
    0
}

/// Called from gate.step_driver while Lua owns the stack. Publish the state only after the registry
/// holds both the sentinel and the callback. All allocating calls are inside the Lua caller's pcall.
pub(super) fn bind(raw: *mut lua_State) -> bool {
    // Reuse the complete-or-empty tables even when the optional HUD was never armed.
    if api::ui_held() == 0
        || (api::lua_api_ready() == 0 && api::colours_lua_api() == 0)
        || (api::boxes_api_ready() == 0 && api::boxes_lua_api() == 0)
    {
        return false;
    }
    let state = Opaque::of_value(raw as usize);
    if state.is_null() || api::lua_type(state, 2) != LUA_TFUNCTION {
        return false;
    }
    if state != STATE.get() {
        clear();
        let generation = GENERATION.get().wrapping_add(1);
        let mark = api::lua_newuserdata(state, size_of::<u64>());
        if mark.is_null() {
            return false;
        }
        mark.store_plain(generation);
        api::lua_createtable(state, 0, 1);
        api::lua_pushcclosure(state, Some(forget), 0);
        api::lua_setfield(state, -2, CText::of(c"__gc"));
        if api::lua_setmetatable(state, -2) == 0 {
            return false;
        }
        api::lua_setfield(state, REGISTRY, CText::of(c"x4lan.probe.sentinel"));
        GENERATION.set(generation);
    }
    api::lua_pushvalue(state, 2);
    api::lua_setfield(state, REGISTRY, STEP);
    STATE.set(state);
    true
}

/// Inside lua_cpcall so even a failed registry lookup cannot escape across the UI hook.
extern "C" fn invoke(raw: *mut lua_State) -> i32 {
    let state = Opaque::of_value(raw as usize);
    api::lua_getfield(state, REGISTRY, STEP);
    if api::lua_type(state, -1) == LUA_TFUNCTION && api::lua_pcall(state, 0, 0, 0) == 0 {
        SUCCESS.set(true);
    }
    0
}

/// Live bound UI `lua_State *` when the hold and sentinel are valid, else `None`.
pub(super) fn live_state() -> Option<*mut lua_State> {
    available().then(|| STATE.get().value() as *mut lua_State)
}

/// Require a live main state with the hold still installed.
pub(super) fn available() -> bool {
    let state = STATE.get();
    !state.is_null()
        && api::ui_held() != 0
        && api::lua_api_ready() != 0
        && api::boxes_api_ready() != 0
        && Address::new(state.value()).read_into(&mut [0; STATE_HEAD])
}

/// Call exactly once and put back the stack even when the protected call left an error message.
pub(super) fn run() -> bool {
    if !available() {
        return false;
    }
    let state = STATE.get();
    SUCCESS.set(false);
    let top = api::lua_gettop(state);
    let ok = api::lua_cpcall(state, Some(invoke), Address::NULL) == 0;
    if STATE.get() == state {
        api::lua_settop(state, top);
    }
    ok && SUCCESS.get()
}
