//! WHAT STEERS A SHIP OUT OF ITS DOCK, beside each line of `undocked`, under its switch and in the log of a test alone. Nothing is
//! done about it.
//! MEASURED, two games (row 471). loop3k-places-0594: a miner was let go in 12,614 on all three PCs, and at 50 m/s it was 3.000 m
//! ahead on PC 3, whose player was one zone away. seated-0595t: a ship was let go in 15,044 on both, stood alike in 15,045, had its
//! first speed in 15,046 on PC 1 and in 15,047 on PC 2, and its first two speeds there were those of PC 1 a step before, to four
//! digits. X4's motion solver goes three, three and two of its steps of 0.02 s in its first three updates, so PC 2's began a step
//! later (CALCULATED): in the update before, the autopilot did not fly the ship there at all. On PC 1 more published places were
//! asked for of that ship, as for one that is drawn.
//! When a ship gets away is up to what its steering model has at work then, X4's `UndockPathBehaviour` (READING, 0xed4320, 0xed2fb0).
//! Until it has a number in the line of ships on that way of the station it flies to where the way begins. There it turns until it
//! looks along the way, to five degrees, and only then it flies to the way's end. The model's line `Q` has of all that only that
//! something is at work.
//!
//! So a line `v` and the ship's key says what is at work, once the ship has an autopilot that steers: `s`, the steps as in `undocked`,
//! one number of all that follows, and eight numbers, of two in one the first is the low half:
//! - its class, as in X4's file of 9.00; from the 32nd bit on X4's two flags of it, and from the 48th 1 where it is the one the model
//!   falls back to. 0: the model has none,
//! - the points of the way the autopilot flies, how many and from the 16th bit on what the first is for; the same of those it flies
//!   next. And of an `UndockPathBehaviour` alone:
//! - which of the station's ways, - and the ship's number there, all bits set without one,
//! - how far on the way it begins, - and where it ends,
//! - how far it is, - and the space between two ships there,
//! - flags: 1 it flies to where the way begins, 256 it looks along it, - and a number of how the station's part lies,
//! - a number of where it flies to, - and one of how it is to look,
//! - the key of the station's part.
//! AND WHY AN UPDATE DOES NOT FLY THE SHIP (READING, 0xe8f250): it does nothing without a flight model; it takes the next points and
//! the next target only in a full update; and without a target the model does nothing. So a line `z` for every autopilot, its `s`
//! as above; then, in the place of the sum, X4's two published words of the ship, the first is the low half; and eight numbers:
//! - the class of the flight model, 0: it has none, - the points, as above,
//! - four of eight bytes each of what the autopilot does and waits for, as X4 has them, from 0xf30, 0xf58, 0xf70 and 0xf78 on (among
//!   them 0xf33: its target is to be set, and 0xf7a: it waits for another space). The last has 0xf79, too, that a player flies it:
//!   it is not the same on two PCs for the ship a player is in,
//! - of the model the number of points it was given and what it has reached, 0x68 on, - and of one that steers 0xa8 on: 1 it uses
//!   the solver.
use x4::data::{
    flight_point, navigation_agent, navigation_controller, positional,
    steering_flight_control_model as steering, undock_path_behaviour,
};
use x4::{Address, image};

use super::asks::{self, NAMED};
use super::{chased, leave, undocked};

/// The letter of the lines,
const LETTER: u8 = b'v';
/// and of those of every autopilot.
const TOLD: u8 = b'z';
/// In an autopilot: see the head.
const DOES_NOW: [usize; 4] = [0xf30, 0xf58, 0xf70, 0xf78];
/// In every flight model: its points; and in one that steers: whether it uses the solver.
const POINTS: usize = 0x68;
const SOLVES: usize = 0xa8;
/// X4's two published words of an object (`target_asks`).
const PUBLISHED: [usize; 2] = [0x11c, 0x19c];
/// In whatever steers a ship: X4's two flags of it.
const FLAGS: usize = undock_path_behaviour::proposed::STATE;
/// In an `UndockPathBehaviour`: which way of the station's part, and the ship's number there;
const WAY: [usize; 2] = [0x20, 0x24];
/// how far on the way it begins, and where it ends;
const ENDS: [usize; 2] = [0x28, 0x2c];
/// how far it is, and the space between two ships;
const FAR: [usize; 2] = [0x90, 0x30];
/// it flies to where the way begins, and it looks along it;
const DOES: [usize; 2] = [0x34, 0xd0];
/// where it flies to, how the station's part lies, and how the ship is to look.
const TO: usize = 0x40;
const LIES: usize = 0x50;
const LOOKS: usize = 0xa0;
/// In a point of a way: what it is for (`c_api::dock_asked`).
const IS_FOR: usize = 0x60;

/// The autopilot of the live `ship`, with a flight model or without (`Pilot::any` has none without). None: it has none.
fn agent_of(ship: Address) -> Option<Address> {
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let class = image::address(navigation_controller::global::VTABLE.rva);
    if controller.is_null() || controller.load_plain::<Address>() != class {
        return None;
    }
    let agent = controller.offset(navigation_controller::AGENT).load_plain::<Address>();
    let is_its =
        !agent.is_null() && agent.offset(navigation_agent::COMPONENT).load_plain::<Address>() == ship;
    is_its.then_some(agent)
}

/// The lines of the live `ship` with the key `key`, `steps` steps since it was let go.
pub(super) fn tell(key: u64, steps: u64, ship: Address) {
    let Some(agent) = agent_of(ship) else { return };
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    let points = chased::LISTS.map(|at| points_of(agent.offset(at)));
    let class = class_of(model);
    let steers = class == steering::global::VTABLE.rva as u32;
    let [low, high] = PUBLISHED.map(|at| u64::from(ship.offset(at).load_plain::<u32>()));
    let every = told(agent, model, (class, steers), points);
    asks::of_words(TOLD, key, steps as u32, low | high << 32, every, NAMED);
    if !steers {
        return;
    }
    let [own, other] = [steering::BEHAVIOUR, steering::BEHAVIOUR_FALLBACK]
        .map(|at| model.offset(at).load_plain::<Address>());
    let is_other = own.is_null();
    let own = if is_other { other } else { own };
    let words =
        words(own, (class_of(own), is_other), points, |runtime| leave::key_by_all(runtime).unwrap_or(0));
    asks::of_words(LETTER, key, steps as u32, undocked::short_of(&words), words, NAMED);
}

/// The class of `own`, as in X4's file of 9.00; 0: there is none.
fn class_of(own: Address) -> u32 {
    if own.is_null() { 0 } else { image::rva900_of(own.load_plain::<Address>()) as u32 }
}

/// The eight numbers of a line of every autopilot: see the head. `model`, null: it has none, is of the class `class`, and it `steers`.
pub(super) fn told(
    agent: Address,
    model: Address,
    (class, steers): (u32, bool),
    [flown, next]: [u32; 2],
) -> [u64; NAMED] {
    let of = |own: Address, at: usize| own.offset(at).load_plain::<u64>();
    let [first, second, third, fourth] = DOES_NOW.map(|at| of(agent, at));
    [
        class.into(),
        u64::from(flown) | u64::from(next) << 32,
        first,
        second,
        third,
        fourth,
        if model.is_null() { 0 } else { of(model, POINTS) },
        if steers { of(model, SOLVES) } else { 0 },
    ]
}

/// How many points the list `list` {begin, end} of a way has, and from the 16th bit on what the first is for.
pub(super) fn points_of(list: Address) -> u32 {
    let [begin, end] = list.load_plain::<[usize; 2]>();
    let count = end.saturating_sub(begin) / flight_point::proposed::SIZE as usize;
    if begin == 0 || count == 0 {
        return 0;
    }
    let first = Address::new(begin).offset(IS_FOR).load_plain::<u32>();
    count.min(0xffff) as u32 | first << 16
}

/// The eight numbers of a line: see the head. `own` steers the ship, null: nothing does; it is of the class `class`, and `is_other`:
/// the one the model falls back to. `key_of` gives the key of a runtime ID.
pub(super) fn words(
    own: Address,
    (class, is_other): (u32, bool),
    [flown, next]: [u32; 2],
    key_of: impl Fn(u64) -> u64,
) -> [u64; NAMED] {
    let two = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
    let mut words = [0; NAMED];
    words[1] = two(flown, next);
    if own.is_null() {
        return words;
    }
    let flags = u32::from(own.offset(FLAGS).load_plain::<u16>());
    words[0] = two(class, flags | u32::from(is_other) << 16);
    if class != undock_path_behaviour::global::VTABLE.rva as u32 {
        return words;
    }
    let pair = |[low, high]: [usize; 2]| {
        let half = |at: usize| own.offset(at).load_plain::<u32>();
        two(half(low), half(high))
    };
    let [begins, looks] = DOES.map(|at| u32::from(own.offset(at).load_plain::<u8>() != 0));
    let to = undocked::short_of_threes(&own.offset(TO).load_plain::<[f32; 4]>());
    let lies = undocked::short_of_threes(&own.offset(LIES).load_plain::<[f32; 16]>());
    let along = undocked::short_of_threes(&own.offset(LOOKS).load_plain::<[f32; 12]>());
    let part = own.offset(undock_path_behaviour::TARGET_ID).load_plain::<u64>();
    words[2..].copy_from_slice(&[
        pair(WAY),
        pair(ENDS),
        pair(FAR),
        two(begins | looks << 8, lies),
        two(to, along),
        key_of(part),
    ]);
    words
}
