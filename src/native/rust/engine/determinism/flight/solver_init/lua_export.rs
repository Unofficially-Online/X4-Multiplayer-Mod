//! Lua: gate.solver_init, gate.solver_init_site, gate.solver_init_row and gate.solver_init_status (C's
//! lua/solver_init_lua.h). The probe (tools/dev/native_gate_probe.lua) calls them on the UI thread.
use x4::float::{floor, to_u32_c};
use x4::lua::Lua;
use x4::{Row, gate};

use super::c_api::{session_slot, status_done};
use super::sites_install::{arm, call_form};
use super::state::STATE;
use super::status_write::{row_text, site_text, status};
use super::types::{MEASURE_FILL, OFF, SITES};

/// `value` when it is a whole number in 1..=255, else `default` (C's checks of `cats` and `fill`).
fn byte_or(value: f64, default: f64) -> f64 {
    let whole = value.is_finite() && (1.0..=255.0).contains(&value) && floor(value) == value;
    if whole { value } else { default }
}

/// A whole number not below 0 (C's `isfinite(x) && x >= 0 && floor(x) == x`).
fn is_index(value: f64) -> bool {
    value.is_finite() && value >= 0.0 && floor(value) == value
}

/// `n` bytes of `out` pushed, or nil when `n` is below `least`.
fn push_answer(lua: &mut Lua, out: &[u8], n: i32, least: i32) {
    if n >= least {
        lua.push_text(&out[..usize::try_from(n).unwrap_or(0).min(out.len())]);
    } else {
        lua.push_nil();
    }
}

/// gate.solver_init(mode, cats, only_from, only_to, skip, fill): before the first frame; mode 1 zero, 2
/// measure, 3 cross, 4 verify, or no arguments (the release line's form). The rest are diagnostic. 1 armed.
pub fn solver_init(lua: &mut Lua) -> i32 {
    let (m, skip) = call_form(lua.number(1), lua.number(5));
    let skip = skip.unwrap_or(0);
    let cats = byte_or(lua.number(2), 255.0);
    let fill = byte_or(lua.number(6), f64::from(MEASURE_FILL));
    // A diagnostic: the site indices 'measure' and 'cross' apply to.
    let (lo, hi) = (lua.number(3), lua.number(4));
    let a = &STATE.arming;
    let range = lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo && hi <= SITES as f64;
    if !a.armed.is_set() && range {
        a.only_lo.set(to_u32_c(lo));
        a.only_hi.set(to_u32_c(hi));
    }
    lua.push_flag(m != OFF && arm(m, session_slot(), to_u32_c(cats), skip, to_u32_c(fill)));
    1
}

/// gate.solver_init_site(index): a site's counts ("" none yet), nil past the last site.
pub fn solver_init_site(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 256];
    let mut n = -1;
    if gate::accept_frame_thread() && is_index(index) {
        n = site_text(to_u32_c(index), &mut out);
    }
    push_answer(lua, &out, n, 0);
    1
}

/// gate.solver_init_row(index): the SOLVER_INIT_ROW of that index ('measure'), or nil.
pub fn solver_init_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 512];
    let mut n = 0;
    if gate::accept_frame_thread() && is_index(index) {
        n = row_text(to_u32_c(index), &mut out);
    }
    push_answer(lua, &out, n, 1);
    1
}

/// gate.solver_init_status(): the SOLVER_INIT row, or nil.
pub fn solver_init_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1024];
    let n = if gate::accept_frame_thread() {
        let mut row = Row::begin(&mut out);
        status(&mut row);
        row.end()
    } else {
        0
    };
    let n = status_done(&mut out, n);
    push_answer(lua, &out, n, 1);
    1
}
