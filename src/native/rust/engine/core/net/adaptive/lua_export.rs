//! The Lua surface (UI thread, the probe): gate.lookahead_adaptive(kmax), gate.adaptive_forward(on),
//! gate.adaptive_status(), gate.adaptive_plan(), and protocol 5's fields in gate.poll() (the keys are an
//! interface). The shipped gate builds with the pilot modules, so the plan's delay is the pilot module's now.
use x4::lua::Lua;
use x4::{Row, float, math};

use super::c_api::{issued_tick, pilot_delay, protocol5_on, source_set, source_tick, window_k};
use super::protocol_arm::{arm, arm_forward};
use super::schedule_resolve::{entry, is_quiet, lag_of};
use super::state::STATE;
use super::status_write::write_status;
use super::types::KMAX_MAX;

/// Bytes of the status method's buffer.
const STATUS_BYTES: usize = 768;

/// gate.first_wait(ms) is only accepted before the session starts.
pub fn first_wait(lua: &mut Lua) -> i32 {
    let ms = lua.number(1);
    let ok = !super::c_api::started() && (1000.0..=900000.0).contains(&ms) && float::floor(ms) == ms;
    if ok {
        super::c_api::set_first_timeout_ms(float::to_u32_c(ms));
    }
    lua.push_flag(ok);
    1
}

/// gate.lookahead_adaptive(kmax) (C's lua_lookahead_adaptive): 1 when protocol 5 is armed with 1..=KMAX_MAX.
pub fn lookahead_adaptive(lua: &mut Lua) -> i32 {
    let k = lua.number(1);
    let ok = math::isfinite(k)
        && float::floor(k) == k
        && (1.0..=f64::from(KMAX_MAX)).contains(&k)
        && Lua::has_set_index()
        && arm(float::to_u32_c(k));
    lua.push_flag(ok);
    1
}

/// gate.adaptive_forward(on) (C's lua_adaptive_forward): 1 when set (on = 0 or 1 exactly; 2: forwarding with
/// peer-to-peer paths, paths_punch.rs).
pub fn adaptive_forward(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let valid = on == 0.0 || on == 1.0 || on == 2.0;
    lua.push_flag(valid && arm_forward(on != 0.0) && super::paths_punch::arm(on == 2.0));
    1
}

/// gate.adaptive_status() (C's lua_adaptive_status): the status row, or nil when it does not fit 768 bytes.
pub fn adaptive_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let n = {
        let mut row = Row::begin(&mut out);
        write_status(&mut row, STATUS_BYTES)
    };
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.adaptive_plan() (C's lua_adaptive_plan): nil before the plan, else the pilot delay armed now (or the plan's
/// while it does not follow), the lag and the entries held.
pub fn adaptive_plan(lua: &mut Lua) -> i32 {
    let epoch = STATE.epoch.get();
    if !protocol5_on() || epoch == 0 {
        lua.push_nil();
        return 1;
    }
    let follows = STATE.follows.get() != 0;
    lua.push_number(f64::from(if follows { pilot_delay() } else { STATE.entries.at(0).pilot }));
    lua.push_number(f64::from(if follows { entry(epoch - 1).lag } else { STATE.entries.at(0).lag }));
    lua.push_number(f64::from(STATE.epoch.get()));
    3
}

/// gate.poll()'s protocol 5 fields on the table at -2 (C's adapt_push): adaptive, lookahead, inputs_tick (once
/// sourced), and with a plan quiet, lag (not quiet only), pilot_delay (the newest entry's when it follows), dropped.
pub fn push_poll_fields(lua: &mut Lua) {
    lua.push_number(f64::from(STATE.epoch.get()));
    lua.set_field(-2, c"adaptive");
    lua.push_number(f64::from(window_k()));
    lua.set_field(-2, c"lookahead");
    if source_set() != 0 {
        lua.push_number(source_tick() as f64);
        lua.set_field(-2, c"inputs_tick");
    }
    let epoch = STATE.epoch.get();
    if epoch == 0 {
        return;
    }
    let quiet = is_quiet(issued_tick());
    lua.push_number(f64::from(u8::from(quiet)));
    lua.set_field(-2, c"quiet");
    if !quiet {
        lua.push_number(f64::from(lag_of(issued_tick())));
        lua.set_field(-2, c"lag");
    }
    let follows = STATE.follows.get() != 0;
    lua.push_number(f64::from(if follows { entry(epoch - 1).pilot } else { STATE.entries.at(0).pilot }));
    lua.set_field(-2, c"pilot_delay");
    lua.push_number(f64::from(STATE.dropped_mask.get()));
    lua.set_field(-2, c"dropped");
}
