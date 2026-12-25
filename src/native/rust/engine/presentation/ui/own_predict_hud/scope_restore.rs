//! The display scope's leave: the poses, the follow and render_ahead's targets back, in reverse order.
use x4::Flag;

use super::c_api;
use super::scope_apply::take_pres_ui_entered;
use super::state::STATE;

/// Set while `gate.own_predict_hud(0)` invokes `ophud_leave()` mid-UI-move so it does not trigger `window::ui_exit()`.
static IN_LUA_LEAVE: Flag = Flag::new(false);

/// RAII guard clearing `IN_LUA_LEAVE` when `lua_leave()` returns.
struct LuaLeaveGuard;

impl Drop for LuaLeaveGuard {
    /// Clear `IN_LUA_LEAVE` when the nested Lua `own_predict_hud(0)` leave finishes.
    fn drop(&mut self) {
        IN_LUA_LEAVE.set(false);
    }
}

/// Clear any stale `IN_LUA_LEAVE` at a fresh `pres_ui_move` entry (defends against an SEH fault mid-Lua-leave).
pub(super) fn reset_lua_leave() {
    IN_LUA_LEAVE.set(false);
}

/// Run a Lua `gate.own_predict_hud(0)` leave without firing Client 2's `window::ui_exit()`.
pub(crate) fn lua_leave(leave_fn: impl FnOnce()) {
    IN_LUA_LEAVE.set(true);
    let _guard = LuaLeaveGuard;
    leave_fn();
}

/// Close the HUD display scope when open without emitting `window::ui_exit()`.
pub(super) fn leave_scope() {
    if !STATE.open.is_set() {
        return;
    }
    if c_api::more_leave_set() != 0 {
        c_api::more_leave();
    }
    c_api::follow_leave(STATE.followed.get());
    c_api::present_leave(STATE.presented.get());
    STATE.open.set(false);
    STATE.followed.set(0);
    STATE.presented.set(0);
    // X4MP_PICTURE_WINDOW=3..=6: the display scopes' owner back (scope_apply::enter_as took it).
    crate::perf::background::window::ui_scope_give();
}

/// True when an outer `pres_ui_move` leave should notify `window::ui_exit()` (never during Lua `own_predict_hud(0)`).
fn should_notify_ui_exit() -> bool {
    !IN_LUA_LEAVE.is_set() && take_pres_ui_entered()
}

/// Close the scope when open (C: ophud_leave), and notify `window::ui_exit()` on Client 2's outer `pres_ui_move` exit.
pub fn leave() {
    leave_scope();
    if should_notify_ui_exit() {
        crate::perf::step_breakdown::end_ui();
        crate::perf::background::window::ui_exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nested Lua `own_predict_hud(0)` leaves must not fire `window::ui_exit()` before `pres_ui_move` exits.
    #[test]
    fn lua_leave_suppresses_outer_ui_exit_until_pres_ui_move_exits() {
        use core::sync::atomic::{AtomicBool, Ordering};
        static INNER_FIRED: AtomicBool = AtomicBool::new(false);

        super::super::scope_apply::mark_pres_ui_entered_for_test();
        lua_leave(|| {
            INNER_FIRED.store(should_notify_ui_exit(), Ordering::Relaxed);
        });
        assert!(!INNER_FIRED.load(Ordering::Relaxed));
        assert!(should_notify_ui_exit());
        assert!(!should_notify_ui_exit());
    }
}
