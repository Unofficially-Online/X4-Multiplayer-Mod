//! The Lua methods gate.seta, gate.seta_status and gate.seta_state.
use x4::float::{to_i32_c, to_u32_c};
use x4::lua::Lua;
use x4::{Ordering, data, image, math};

use super::c_api;
use super::c_api::PILOT_SLOTS;
use super::session_arm;
use super::state::STATE;
use super::status_write;
use super::types::Rule;

/// gate.seta(rule[, skip]): rule 1 all, 2 majority, 3 host, 4 off; skip: the present slots that never vote
/// (bit k-1); 1 armed, else 0 (lua_seta).
pub fn seta(lua: &mut Lua) -> i32 {
    let rule = lua.number(1);
    let skip = lua.number(2);
    let armed = (1.0..=4.0).contains(&rule)
        && math::floor(rule) == rule
        && skip >= 0.0
        && skip < f64::from(1u32 << PILOT_SLOTS)
        && math::floor(skip) == skip
        && c_api::accept_ui() != 0
        && session_arm::arm(Rule(to_i32_c(rule)), to_u32_c(skip));
    lua.push_flag(armed);
    1
}

/// gate.seta_status(): the SETA row, nil when it does not fit (lua_seta_status).
pub fn seta_status(lua: &mut Lua) -> i32 {
    let mut text = [0u8; 1024];
    lua.push_status_row(c"seta_status", &mut text, |row| {
        status_write::status(row);
        row.end()
    });
    1
}

/// gate.seta_state(): sixteen values in the order pushed below, nil unarmed (lua_seta_state).
/// Read in the frame: the main thread's boundary wrote them with the MoveWorker joined.
pub fn seta_state(lua: &mut Lua) -> i32 {
    if c_api::armed() == 0 {
        lua.push_nil();
        return 1;
    }
    let game = image::read_global::<f64>(&data::timer::global::GAME_TIME).unwrap_or(0.0);
    let boundary = &STATE.boundary;
    lua.push_number(boundary.speed.get());
    lua.push_number(f64::from(boundary.engaged.get()));
    lua.push_number(f64::from(boundary.present_mask.get()));
    lua.push_number(f64::from(boundary.request_mask.get()));
    lua.push_number(f64::from(boundary.veto.get()));
    lua.push_number(f64::from(STATE.last_slot.load(Ordering::SeqCst)));
    lua.push_number(f64::from(STATE.last_reason.load(Ordering::SeqCst)));
    lua.push_number(STATE.last_tick.load(Ordering::SeqCst) as f64);
    lua.push_number(game);
    lua.push_number(boundary.game_fast_seconds.get());
    lua.push_number(f64::from(STATE.rule.get().value()));
    lua.push_number(f64::from(STATE.cause.get().value()));
    lua.push_number(f64::from(STATE.cause_mask.get()));
    lua.push_number(STATE.cause_tick.get() as f64);
    lua.push_number(STATE.calls.refused.load(Ordering::SeqCst) as f64);
    lua.push_number(f64::from(STATE.skip.get()));
    16
}
