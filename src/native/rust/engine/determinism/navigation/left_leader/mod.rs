//! X4MP_LEFT_LEADER (default `2`, `stations`): an escort whose leader leaves its space is put back into that space from
//! the simulation.
//!
//! A ship that flies with another one holds its place relative to that one (its reference). When the reference goes to
//! another sector, takes a highway or leaves the world, X4 turns the follower's place and speed back into the space it
//! stays in: the reference's place in that space, put behind its own. By then X4 has taken the reference into its new
//! space, so it asks the copy that it publishes for the picture, where the reference still hangs in the old one. That
//! copy is each PC's own (a step more or less old, by its pictures and saves): the followers of one leader fly on from
//! two places.
//!
//! Here the simulation answers: before X4 carries out the orders that wait behind a pass, the newest place and speed of
//! every ship on its list of leavers is kept (`kept`), and that is handed out (`answer`). Who left without an agent (a
//! station, a wreck) keeps X4's answer, counted.
//!
//! 0: X4's own; 1: X4's own, and ours counted beside it; 2: ours. The same value on every client. A client that cannot
//! put it in ends the session (`stations::refused`).
//!
//! The call itself (0xe94cc2) is `path_transforms`' (its site 30, let_go), which hands it to `answer`: a helper of an
//! early path pass needs X4's answer there without a drawn place.
//! History: docs/native/history/left_leader.md
mod answer;
mod kept;

pub(super) use answer::left_place;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::{Address, Row, gate};

use super::path_transforms;
use crate::perf::switches;
use crate::perf::v3_register::wake::{order_calls, order_calls_ours};

/// The switch.
const SWITCH: &CStr = c"X4MP_LEFT_LEADER";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's answer, the simulation's counted.
const COUNT: u32 = 1;
/// The simulation's answer.
const ON: u32 = 2;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNT,
        b"2" => ON,
        _ => 0,
    }
}

/// The switch.
fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// It needs X4's calls of the waiting orders (`v3_register` holds them).
pub(crate) fn wanted() -> bool {
    mode() != 0
}

/// A session runs, in a step or between two (a save and a join carry the waiting orders out there): the simulation
/// answers. Everywhere else X4 does.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0
}

/// A step begins (frame thread, no pathing pass runs): X4's calls are ours before the first leader can leave, and still
/// ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if wanted() => {
            kept::forget();
            answer::forget();
            ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
        }
        1 if !path_transforms::is_on() || !order_calls_ours() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the place of X4's answer, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    mode() == ON && ARMED.load(Relaxed) == 2
}

/// X4's call comes to `answer::left_place` from `path_transforms`, which holds it, and its calls of the waiting orders
/// come by `kept`; or false.
fn arm() -> bool {
    order_calls() && path_transforms::is_on()
}

/// X4's call is answered here.
fn armed() -> bool {
    ARMED.load(Relaxed) == 1
}

/// X4 is about to carry out the orders that wait (`v3_register::wake`; frame thread, no pass runs, the banks have not
/// changed places).
pub(crate) fn orders_start(manager: Address) {
    if armed() && in_step() {
        kept::keep(manager);
    }
}

/// They are carried out, and the followers of who left are put back.
pub(crate) fn orders_done() {
    kept::let_go();
}

/// At the gate's stop. The call goes back with `path_transforms`' others.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    true
}

/// The status row's fields: `ll_armed` 1 ours, 2 refused; then `answer`'s and `kept`'s.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !wanted() {
        return;
    }
    row.uint("ll_mode", mode()).uint("ll_armed", ARMED.load(Relaxed));
    answer::fields(row);
    kept::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its three values, and nothing for any other text.
    #[test]
    fn the_switch_has_three_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"22"].map(read), [0, 0, COUNT, ON, 0, 0]);
    }
}
