//! gate.path_transforms, gate.path_transforms_status, gate.path_transforms_dock_rows,
//! gate.path_transforms_rows_all and gate.path_transforms_row (the probe calls them on the UI thread).
use x4::float::{floor, to_u64_c};
use x4::lua::Lua;
use x4::{Ordering, Row};

use super::c_api;
use super::sites_arm::{arm, dock_rows_arm, window_all_arm, window_set};
use super::state::STATE;
use super::status_write::{row_find, row_text_write, status_write};
use super::types::Mode;

/// The largest integer a Lua number holds exactly, plus one (2^53).
const EXACT_LIMIT: f64 = 9007199254740992.0;

/// The mode a Lua text names (C's strcmp, which stops at a NUL), OFF when none.
fn mode_named(text: Option<&[u8]>) -> Mode {
    let name = text.map(|bytes| bytes.split(|&byte| byte == 0).next().unwrap_or(bytes));
    match name {
        Some(b"sim") => Mode::SIM,
        Some(b"observe") => Mode::OBSERVE,
        Some(b"all") => Mode::ALL,
        Some(b"all+outside") => Mode::ALL_OUTSIDE,
        _ => Mode::OFF,
    }
}

/// gate.path_transforms(mode, from, to): 'sim', 'observe' or 'all'; from and to, when given, the row window.
/// 1 armed.
pub fn path_transforms(lua: &mut Lua) -> i32 {
    let mode = mode_named(lua.text(1));
    let from = lua.number(2);
    let to = lua.number(3);
    let mut window = true;
    if from.is_finite() && to.is_finite() && to > 0.0 {
        window = from >= 1.0
            && to >= from
            && to < EXACT_LIMIT
            && floor(from) == from
            && floor(to) == to
            && window_set(to_u64_c(from), to_u64_c(to));
    }
    lua.push_flag(mode != Mode::OFF && window && arm(mode));
    1
}

/// gate.path_transforms_status(): the module's status row, or nil.
pub fn path_transforms_status(lua: &mut Lua) -> i32 {
    // 768 was cut at the widest with 'all+outside' and its two counts.
    let mut out = [0u8; 1536];
    lua.push_status_row(c"path_transforms_status", &mut out, |row| {
        if c_api::accept_ui() { status_write(row) } else { 0 }
    });
    1
}

/// gate.path_transforms_dock_rows(): the dock rows' option, before gate.path_transforms.
pub fn path_transforms_dock_rows(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() && dock_rows_arm());
    1
}

/// gate.path_transforms_rows_all(): the window's 'all' option, before gate.path_transforms.
pub fn path_transforms_rows_all(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() && window_all_arm());
    1
}

/// gate.path_transforms_row(index): the PATH_TRANSFORMS row of that index, or nil; index -1: how many there are.
pub fn path_transforms_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 1024];
    if index == -1.0 && c_api::accept_ui() {
        lua.push_number(STATE.counts.rows.load(Ordering::SeqCst) as f64);
        return 1;
    }
    let mut n = 0;
    if c_api::accept_ui()
        && index.is_finite()
        && index >= 0.0
        && floor(index) == index
        && let Some(slot) = row_find(to_u64_c(index))
    {
        let mut row = Row::begin(&mut out);
        n = row_text_write(to_u64_c(index), slot, &mut row);
    }
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}
