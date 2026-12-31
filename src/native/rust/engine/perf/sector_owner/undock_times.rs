//! EVERY TIME X4 KEEPS FOR A SHIP THAT LEAVES ITS DOCK, beside each line of `undocked`, under its switch and in the log of a test
//! alone. Nothing is done about it.
//! MEASURED (loop3-0562-newborn, 6,679 and 6,743): the frigate's two flights were one flight 0.06 s apart, and a step is 0.05 s
//! (share-docks). Either a time that is each PC's own goes into its first steps, or it set off a step later with a first push of
//! another size, for that gives the same 0.06 s (CALCULATED).
//!
//! So a line `Z` and the ship's key names each eight bytes that are a time within `NEAR` seconds of now, of the ship, of what moves
//! it, its autopilot, its steering model and its engines, and the time of each influence and event of it. Nobody has to know which
//! of X4's words are times. Behind each name: how far from now, in milliseconds, and `NOW` more, so that 60 less is 0.06 s before.
//! The name: whose it is (`SHIP` and those behind it) and, in the last four digits, where, or the kind of influence or event.
//! Two numbers of four bytes can look like such a time. Those do so on every PC.
use x4::data::{
    continuous_profile, engine, envelope_profile, influence_list, movement_controller, navigation_agent,
    navigation_controller, object, positional, steering_flight_control_model as steering,
    undock_movement_controller,
};
use x4::{Address, image};

use super::launch_over::LASTS;
use super::onward::Pilot;
use super::spaces::each;
use super::{asks, books, fences, pending, steered, thrust};

/// The letter of the lines.
const LETTER: u8 = b'Z';
/// Seconds a time may be away from now.
const NEAR: f64 = 30.0;
/// What stands for now.
pub(super) const NOW: u64 = 0x8000;
/// A ship: up to what it has left for its travel, and since when (`thrust`);
const SHIP: (u64, usize) = (1, 0xc48 / 8);
/// X4's controller of a ship that flies by its autopilot, all of it (0x6e0160);
const CONTROLLER: (u64, usize) = (2, 0xf0 / 8);
/// the one that takes a ship out of its dock: when it began;
const LEAVES: u64 = 3;
/// the autopilot;
const AGENT: (u64, usize) = (4, navigation_agent::proposed::PADDING / 8);
/// its steering model;
const MODEL: (u64, usize) = (5, steering::proposed::SIZE as usize / 8);
/// influences on the ship, and when X4 looks at them next;
const INFLUENCES: u64 = 6;
/// the events it waits for;
const EVENTS: u64 = 7;
/// and its engines, one behind the other: up to whether one boosts.
const ENGINES: (u64, usize) = (0x10, 0x348 / 8);
const _: () = assert!(engine::TRAVEL_RAMP_TIME < 8 * ENGINES.1);

/// How far `time` is from `now`, in milliseconds, and `NOW` more. None: it is no time near it.
pub(super) fn from_now(time: f64, now: f64) -> Option<u64> {
    let away = time - now;
    (time >= 1.0 && away.abs() <= NEAR).then(|| (away * 1000.0 + NOW as f64 + 0.5) as u64)
}

/// `back` gets the name and the time of each of the `(whose, words)` that is one near `now`; `at` gives where a word is.
pub(super) fn of_words(
    (whose, words): (u64, usize),
    now: f64,
    at: impl Fn(usize) -> Address,
    back: &mut dyn FnMut(u64, u64),
) {
    for n in 0..words {
        if let Some(time) = from_now(at(8 * n).load_plain::<f64>(), now) {
            back(whose << 16 | 8 * n as u64, time);
        }
    }
}

/// The line of the live `ship` with the key `key` and these `engines`, behind a step.
pub(super) fn tell(key: u64, ship: Address, engines: [u64; thrust::ENGINES]) {
    let now = fences::now();
    asks::of_things(LETTER, key, |back| {
        moves(ship, now, back);
        influences(ship.offset(object::INFLUENCES).load_plain::<Address>(), now, back);
        pending::events(ship, |event, due| {
            if let Some(time) = from_now(due, now) {
                back(EVENTS << 16 | books::kind_of(event) as u64 & 0xffff, time);
            }
        });
        of_words(SHIP, now, |at| ship.offset(at), back);
        for (n, own) in (0..).zip(thrust::live(engines)) {
            of_words((ENGINES.0 + n, ENGINES.1), now, |at| own.offset(at), back);
        }
    });
}

/// The times of what moves the live `ship`.
fn moves(ship: Address, now: f64, back: &mut dyn FnMut(u64, u64)) {
    let own = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if own.is_null() {
        return;
    }
    let kind = own.load_plain::<Address>();
    if kind == image::address(undock_movement_controller::global::VTABLE.rva) {
        let began = own.offset(movement_controller::START_TIME).load_plain::<f64>();
        if let Some(time) = from_now(began, now) {
            back(LEAVES << 16 | movement_controller::START_TIME as u64, time);
        }
    }
    if kind == image::address(navigation_controller::global::VTABLE.rva) {
        of_words(CONTROLLER, now, |at| own.offset(at), back);
    }
    let Some((pilot, _)) = Pilot::any(ship) else { return };
    let agent = pilot.agent;
    let which = usize::from(pilot.bank() != agent.offset(navigation_agent::STATE_BANKS));
    of_words(AGENT, now, |at| agent.offset(steered::turned(at, which)), back);
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    if model.load_plain::<Address>() == image::address(steering::global::VTABLE.rva) {
        of_words(MODEL, now, |at| model.offset(at), back);
    }
}

/// The times of the influences in `list`; null: there never was one.
fn influences(list: Address, now: f64, back: &mut dyn FnMut(u64, u64)) {
    if list.is_null() {
        return;
    }
    let kinds = [
        (envelope_profile::proposed::global::VTABLE.rva, envelope_profile::proposed::START),
        (continuous_profile::proposed::global::VTABLE.rva, continuous_profile::proposed::START),
    ];
    let next = list.offset(influence_list::NEXT_SWEEP).load_plain::<f64>();
    if let Some(time) = from_now(next, now) {
        back(INFLUENCES << 16 | 0xffff, time);
    }
    each(list, |kind, influence| {
        if influence == 0 {
            return;
        }
        let lasts = Address::new(influence as usize).offset(LASTS).load_plain::<Address>();
        if lasts.is_null() {
            return;
        }
        let class = lasts.load_plain::<Address>();
        let began = kinds.iter().find(|&&(rva, _)| class == image::address(rva));
        let began = began.map(|&(_, at)| lasts.offset(at).load_plain::<f64>());
        if let Some(time) = began.and_then(|time| from_now(time, now)) {
            back(INFLUENCES << 16 | kind & 0xfff, time);
        }
    });
}
