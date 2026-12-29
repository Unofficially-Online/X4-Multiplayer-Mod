//! The Lua methods gate.own_predict, _feel, _frame, _status and the HUD's _hud_arm, _hud, _hud_open, _hud_status
//! (UI thread; presentation/render/own_predict/own_predict_lua.h). The work stays in the kept C parts and in
//! own_predict_hud, reached by imports.
use core::ffi::{c_char, c_int};

use x4::float::{to_i32_c, to_u32_c, to_u64_c};
use x4::lua::Lua;
use x4::{CText, math};

use super::c_api;
use super::frames_compute;
use super::rules_set::feel;
use super::state::STATE;
use super::types::{HORIZON_MAX, MODE_OBSERVE, MODE_OFF, MODE_PRESENT, MODE_SWAP, TAU_MAX_MS};

/// The per-tick row's buffer (`char out[2048]`).
const FRAME_BYTES: usize = 2048;
/// The status row's buffer (`char out[16384]`).
const STATUS_BYTES: usize = 16384;
/// The HUD status row's buffer (`char out[512]`).
const HUD_STATUS_BYTES: usize = 512;
/// The first tick number a double no longer holds exactly (2^53, the C's 9007199254740992.0).
const TICK_LIMIT: f64 = 9_007_199_254_740_992.0;

/// Pushes the C text `why` (C's pushlstring with strlen: a NULL text faults there, here the expect).
fn push_why(lua: &mut Lua, why: CText) {
    lua.push_text(why.bytes().expect("why"));
}

/// Whether `x` is a whole number (C's `isfinite(x) && floor(x) == x`).
fn is_whole(x: f64) -> bool {
    x.is_finite() && math::floor(x) == x
}

/// gate.own_predict(mode, others, tau_ms, horizon_cap): arms the prediction; 1, or 0 and why (lua_own_predict).
pub fn own_predict(lua: &mut Lua) -> i32 {
    let mode = lua.text_c(1);
    let mut why = CText::of(c"ui");
    let others = lua.number(2);
    let tau = lua.number(3);
    let cap = lua.number(4);
    let kind = if !mode.is_null() && mode.is(c"observe") {
        MODE_OBSERVE
    } else if !mode.is_null() && mode.is(c"present") {
        MODE_PRESENT
    } else if !mode.is_null() && mode.is(c"swap") {
        MODE_SWAP
    } else {
        MODE_OFF
    };
    let mut ok = 0;
    if kind == MODE_OFF {
        why = CText::of(c"mode");
    } else if !(others.is_finite()
        && (others == 0.0 || others == 1.0)
        && is_whole(tau)
        && tau >= 0.0
        && tau <= f64::from(TAU_MAX_MS)
        && is_whole(cap)
        && cap >= 1.0
        && cap <= f64::from(HORIZON_MAX))
    {
        why = CText::of(c"range");
    } else if c_api::accept_ui() != 0 {
        ok = c_api::arm_joined(kind, to_i32_c(others), to_u32_c(tau), to_u32_c(cap), &mut why);
    }
    lua.push_number(f64::from(ok));
    if ok != 0 {
        return 1;
    }
    push_why(lua, why);
    2
}

/// Set the five binary prediction rules and select the spacesuit prediction mode.
pub fn own_predict_feel(lua: &mut Lua) -> i32 {
    let mut v = [0.0f64; 5];
    let mut ok = c_api::accept_ui() != 0;
    for (i, value) in v.iter_mut().enumerate() {
        *value = lua.number(i as i32 + 1);
        ok = ok && (*value == 0.0 || *value == 1.0);
    }
    let [stop, turns, zones, smooth, ramp] = v.map(to_i32_c);
    let suit = lua.number(6);
    let taken = ok
        && (suit == 0.0 || suit == 1.0 || suit == 2.0)
        && feel(stop, turns, zones, smooth, ramp)
        && super::suit_models::set(to_i32_c(suit));
    lua.push_flag(taken);
    1
}

/// gate.own_predict_frame(tick[, 0]): one step; the per-tick row, or nil and a reason (lua_own_predict_frame). With 0
/// the row is not made (nobody writes it at this step): 1.
pub fn own_predict_frame(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let mut out = [0u8; FRAME_BYTES];
    let mut why = CText::of(c"ui");
    let mut n: c_int = 0;
    if c_api::accept_ui() != 0
        && c_api::stats_active() != 0
        && c_api::boot_phase() == 3
        && is_whole(tick)
        && (1.0..TICK_LIMIT).contains(&tick)
        && frames_compute::frame(to_u64_c(tick), &mut why)
    {
        if lua.text(2).is_some_and(|rowless| rowless == b"0") {
            lua.push_flag(true);
            return 1;
        }
        n = c_api::row_into(out.as_mut_ptr().cast::<c_char>(), FRAME_BYTES);
    }
    if n != 0 {
        lua.push_text(&out[..usize::try_from(n).expect("opred_row length")]);
        return 1;
    }
    if why.is(c"-") {
        why = CText::of(c"row");
    }
    lua.push_nil();
    push_why(lua, why);
    2
}

/// gate.own_predict_status(): the OWN_PREDICT_STATUS row as srow_done keeps it, nil when none
/// (lua_own_predict_status).
pub fn own_predict_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = if c_api::accept_ui() != 0 && STATE.arming.armed.get() != 0 {
        c_api::status_into(pointer, STATUS_BYTES)
    } else {
        0
    };
    let n = c_api::srow_done(CText::of(c"own_predict_status"), pointer, STATUS_BYTES, answer);
    if n != 0 {
        lua.push_text(&out[..usize::try_from(n).expect("srow_done length")]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.own_predict_hud_arm(): the HUD on the displayed camera; 1, or 0 and why (lua_own_predict_hud_arm).
pub fn own_predict_hud_arm(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0 && c_api::hud_arm() != 0;
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    push_why(lua, c_api::hud_why());
    2
}

/// Decide the `fpres_view_mark` update for `gate.own_predict_hud(on)`:
/// - `on == 0.0` inside a UI move without an open `fpres` scope clears `view_slot` to `0` so the probe frame
///   runs canonical on Slot 1 (symmetric with `pilot_present_pause` -> `fpres_leave` on Slot 2+).
/// - `on == 1.0` inside a UI move without an open `fpres` scope and not paused by `pilot_present_pause`
///   restores `view_slot` to `slot`.
/// - `on == 2.0` (diagnostic scope inside `frame()`), outside UI move, or inside an open `fpres` scope
///   leaves `view_slot` untouched.
fn hud_view_mark(on: f64, in_ui: bool, fpres_open: bool, pres_paused: bool, slot: u32) -> Option<u32> {
    if !in_ui || fpres_open {
        return None;
    }
    if on == 0.0 {
        Some(0)
    } else if on == 1.0 && !pres_paused {
        Some(slot)
    } else {
        None
    }
}

/// gate.own_predict_hud(0|1|2): (1) the displayed poses in place after the probe's frame, (2) a diagnostic scope
/// of its own, (0) the scope closed (lua_own_predict_hud).
pub fn own_predict_hud(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let mut ok = 0;
    if c_api::accept_ui() != 0 && (on == 1.0 || on == 2.0) {
        ok = c_api::hud_enter_as(c_int::from(on == 2.0));
        if let Some(slot) = hud_view_mark(
            on,
            c_api::hud_in_ui() != 0,
            c_api::fpres_open() != 0,
            c_api::pres_paused() != 0,
            c_api::stats_slot(),
        ) {
            c_api::fpres_view_mark(slot);
        }
    } else if c_api::accept_ui() != 0 && on == 0.0 {
        if c_api::hud_open() != 0 {
            crate::presentation::ui::own_predict_hud::lua_leave(|| c_api::hud_leave());
        } else {
            c_api::hud_unbalanced_count();
        }
        if let Some(slot) = hud_view_mark(
            on,
            c_api::hud_in_ui() != 0,
            c_api::fpres_open() != 0,
            c_api::pres_paused() != 0,
            c_api::stats_slot(),
        ) {
            c_api::fpres_view_mark(slot);
        }
        ok = 1;
    }
    lua.push_number(f64::from(ok));
    1
}

/// gate.own_predict_hud_open(): diagnostic, 1 inside the display scope (lua_own_predict_hud_open).
pub fn own_predict_hud_open(lua: &mut Lua) -> i32 {
    lua.push_number(f64::from(c_api::hud_open()));
    1
}

/// gate.own_predict_hud_status(): the HUD's status row, empty when none (lua_own_predict_hud_status).
pub fn own_predict_hud_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; HUD_STATUS_BYTES];
    let n = c_api::hud_status(out.as_mut_ptr().cast::<c_char>(), HUD_STATUS_BYTES);
    lua.push_text(&out[..usize::try_from(n).unwrap_or(0)]);
    1
}

#[cfg(test)]
mod tests {
    use super::hud_view_mark;

    /// `gate.own_predict_hud(0)/(1)` clears and restores `fpres_view_slot` on Slot 1 without disturbing
    /// `fpres_open` scopes, paused Slot 2+ presentation scopes, diagnostic `(2)` scopes, or calls outside UI move.
    #[test]
    fn hud_view_mark_clears_and_restores_symmetrically() {
        // Slot 1 inside ophud_ui_move: (0) clears to 0, (1) restores to 1, (2) diagnostic leaves untouched.
        assert_eq!(hud_view_mark(0.0, true, false, false, 1), Some(0));
        assert_eq!(hud_view_mark(1.0, true, false, false, 1), Some(1));
        assert_eq!(hud_view_mark(2.0, true, false, false, 1), None);

        // Slot 2 after pilot_present_pause (pres_paused = true): (0) safe clear, (1) defers to pilot_present_resume.
        assert_eq!(hud_view_mark(0.0, true, false, true, 2), Some(0));
        assert_eq!(hud_view_mark(1.0, true, false, true, 2), None);

        // Slot 2 fallback frame without pres_enter (pres_paused = false, fpres_open = false): symmetric clear/restore.
        assert_eq!(hud_view_mark(0.0, true, false, false, 2), Some(0));
        assert_eq!(hud_view_mark(1.0, true, false, false, 2), Some(2));

        // Open fpres scope (fpres_open = true): never touched.
        assert_eq!(hud_view_mark(0.0, true, true, false, 2), None);
        assert_eq!(hud_view_mark(1.0, true, true, false, 2), None);

        // Outside UI move (in_ui = false): never touched.
        assert_eq!(hud_view_mark(0.0, false, false, false, 1), None);
        assert_eq!(hud_view_mark(1.0, false, false, false, 1), None);
    }
}
