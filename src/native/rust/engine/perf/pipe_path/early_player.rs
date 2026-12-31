//! X4MP_PATH_EARLY: what the next step's pass is told of player 1's ship. X4 has one player, whose inputs and flight
//! words stand at fixed places. While a later client's picture and menus are made, that client's player stands there
//! (pilot_present's scope); a pass that runs beside them would steer player 1's ship, and whoever keeps a distance to
//! it, by another player's stick, on that client alone. So the frame thread asks X4 once, before the release and outside
//! every scope, and the threads of the pass get that answer instead of what stands there:
//! - the pose, the velocity and the acceleration of player 1's ship (its PlayerController's slots 6, 7 and 10): X4 only
//!   looks at the words to choose between the Agent's answer and the controller's own; the choice is kept, both answers
//!   are the ones pilot_slots has for the later players;
//! - the autopilot's cruise speed and whether it rolls level (its behaviour's slots 17 and 5, pilot_travel's rule).
//!
//! The later players' ships need nothing: their choice stands in their own tables, their inputs in their records, and
//! only a scope of the simulation changes those (it waits for the pass, writers.rs).
//!
//! X4's traffic pass beside the menus (perf/traffic_early) gets the same answer for the pose, taken at its own start.
//!
//! Slot 6 is asked in perf/pose_guard's hook. For 7 and 10 the two entries of X4's PlayerController table are ours while
//! the switch is on; no code of X4 changes.
//!
//! PATH_PARALLEL row: pe_told the answers given for the three questions, pe_told_cruise for the two; pe_told_other
//! those of all of them given while another player's words stood there: each would have been a wrong one.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{player, player_controller, player_input};
use x4::hook::Code;
use x4::{Address, Row, image, math, patch};

use super::early;
use crate::perf::{pipe_hud, pose_guard, traffic_early};
use crate::players::slots::pilot_slots;

/// A PlayerController's answer: controller, out, time (third, float register), whether out is set or added to.
pub(crate) type Answer = extern "C" fn(usize, *mut u32, f64, usize);

/// Which of the three questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Ask {
    /// Slot 6.
    Pose = 0,
    /// Slot 7.
    Velocity = 1,
    /// Slot 10.
    Acceleration = 2,
}

/// An input below this is none (X4's own bound).
const NEAR_ZERO: f32 = 0.0001;

/// X4's PlayerController of its one player at the release (0: none, nobody asks).
static CONTROLLER: AtomicUsize = AtomicUsize::new(0);
/// Its Agent flies the ship.
static AGENT_FLIES: AtomicBool = AtomicBool::new(false);
/// Its autopilot rolls level.
static LEVEL: AtomicBool = AtomicBool::new(false);
/// Its forward input, or the throttle without one (bits).
static AHEAD: AtomicU32 = AtomicU32::new(0);
/// The words the choice was made from (autopilot, flight control, highway).
static WORDS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Answers: the three questions, the two of the autopilot, those given while the words were another player's.
static TOLD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The two entries of X4's table: the place, X4's function, ours.
fn entries() -> [(Address, Address, Code); 2] {
    let entry =
        |slot: x4::facts::Slot| image::address(player_controller::global::VTABLE.rva).offset(slot.offset());
    [
        (
            entry(player_controller::slot::VELOCITY),
            player_controller::proposed::function::GET_VELOCITY.entry(),
            Code::of::<Answer>(velocity),
        ),
        (
            entry(player_controller::slot::ACCELERATION),
            player_controller::proposed::function::GET_ACCELERATION.entry(),
            Code::of::<Answer>(acceleration),
        ),
    ]
}

/// Both entries ours or X4's again. False: one held something else; what was changed is put back.
fn swap(on: bool) -> bool {
    let turn = |(entry, own, code): (Address, Address, Code), on: bool| {
        let (from, to) = if on { (own, code.address()) } else { (code.address(), own) };
        entry.load_plain::<Address>() == to || patch::swap_entry(entry, from, to)
    };
    let [first, second] = entries();
    if !turn(first, on) {
        return false;
    }
    turn(second, on) || {
        let _ = turn(first, !on);
        false
    }
}

/// The station is armed (nothing admitted yet).
pub(super) fn arm() -> bool {
    CONTROLLER.store(0, Relaxed);
    for counter in &TOLD {
        counter.store(0, Relaxed);
    }
    swap(true)
}

/// X4's entries back.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Both entries are ours (the tick check).
pub(super) fn owned() -> bool {
    entries().iter().all(|(entry, _, code)| entry.load_plain::<Address>() == code.address())
}

/// What the choice is made from, as it stands there now.
fn words() -> [u64; 2] {
    let byte = |of| u64::from(image::load_value::<u8>(of));
    [
        image::load_value::<u64>(&player::global::AUTOPILOT_SHIP_ID),
        byte(&player_controller::global::INPUT_FLIGHT_CONTROL) | byte(&player::global::ON_HIGHWAY) << 8,
    ]
}

/// The speed asked for: the forward input, or the throttle where there is none.
fn ahead(forward: f32, throttle: f32) -> f32 {
    if math::fabsf(forward) < NEAR_ZERO { throttle } else { forward }
}

/// Before the release (frame thread): X4's answers for its own player's ship. False: a player's scope is open, so the
/// words are not that player's; nothing taken.
pub(crate) fn take() -> bool {
    pipe_hud::join_now(); // a UI move on the helper may hold the picture's scope
    let Some((controller, agent_flies, level)) = pilot_slots::canonical_answers() else { return false };
    AGENT_FLIES.store(agent_flies, Relaxed);
    LEVEL.store(level, Relaxed);
    let input = |of| image::load_value::<f32>(of);
    let wanted =
        ahead(input(&player_input::global::LINEAR_Z), input(&player_input::global::THROTTLE_DESIRED));
    AHEAD.store(wanted.to_bits(), Relaxed);
    WORDS.iter().zip(words()).for_each(|(kept, word)| kept.store(word, Relaxed));
    CONTROLLER.store(controller.value(), Release);
    true
}

/// One answer given to a thread of the pass.
fn told(which: usize) {
    TOLD[which].fetch_add(1, Relaxed);
    let moved = WORDS.iter().zip(words()).any(|(kept, word)| kept.load(Relaxed) != word);
    TOLD[2].fetch_add(u64::from(moved), Relaxed);
}

/// The function that answers `ask` for `controller` to a thread of an early pass that is out (the paths', the
/// traffic's); None: X4's own does (any other thread, any other controller).
pub(crate) fn answer(ask: Ask, controller: usize) -> Option<Answer> {
    if !(early::out() || traffic_early::out()) || controller == 0 || controller != CONTROLLER.load(Acquire) {
        return None;
    }
    if !early::works_for() && !traffic_early::works_for() {
        return None;
    }
    let to = if AGENT_FLIES.load(Relaxed) {
        pilot_slots::c_api::fn_agent(ask as u32)
    } else {
        pilot_slots::c_api::fn_player(ask as u32)
    };
    let to = to.as_c_fn::<Answer>()?;
    told(0);
    Some(to)
}

/// For the autopilot of player 1's ship, to a thread of the early pass that is out: the speed asked for (a part of the
/// Agent's top speed) and whether the ship rolls level; None: X4's words hold.
pub(crate) fn cruise() -> Option<(f32, bool)> {
    if !early::out() || !early::works_for() {
        return None;
    }
    told(1);
    Some((f32::from_bits(AHEAD.load(Relaxed)), LEVEL.load(Relaxed)))
}

/// In X4's table, slot 7.
extern "C" fn velocity(controller: usize, out: *mut u32, time: f64, flag: usize) {
    asked(Ask::Velocity, controller, out, time, flag);
}

/// In X4's table, slot 10.
extern "C" fn acceleration(controller: usize, out: *mut u32, time: f64, flag: usize) {
    asked(Ask::Acceleration, controller, out, time, flag);
}

/// The kept answer for a thread of the pass, X4's own for everybody else.
fn asked(ask: Ask, controller: usize, out: *mut u32, time: f64, flag: usize) {
    let own = || {
        let [(_, velocity, _), (_, acceleration, _)] = entries();
        let entry = if ask == Ask::Velocity { velocity } else { acceleration };
        entry.as_c_fn::<Answer>()
    };
    match answer(ask, controller) {
        Some(kept) if ask == Ask::Velocity => pose_guard::kept_speed(kept, controller, out, time, flag),
        Some(kept) => kept(controller, out, time, flag),
        None => own().expect("X4's own answer")(controller, out, time, flag),
    }
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    for (key, value) in ["pe_told", "pe_told_cruise", "pe_told_other"].into_iter().zip(&TOLD) {
        row.u64(key, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The forward input counts while it is one, else the throttle, as X4's cruise speed has it.
    #[test]
    fn the_throttle_counts_without_a_forward_input() {
        assert_eq!((ahead(0.5, 1.0), ahead(-1.0, 0.25)), (0.5, -1.0));
        assert_eq!((ahead(0.0, 0.25), ahead(0.000_05, 0.25), ahead(-0.000_05, -0.1)), (0.25, 0.25, -0.1));
    }

    /// With no pass out nobody is told anything: X4's own answers hold.
    #[test]
    fn nobody_is_told_without_a_pass() {
        assert!(answer(Ask::Pose, 0x1000).is_none() && cruise().is_none());
    }
}
