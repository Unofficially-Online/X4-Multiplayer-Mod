//! Tests of the older of the two places in which a ship keeps what it can fly.
extern crate std;
use std::boxed::Box;

use x4::Address;

use super::kept::carries_over;
use super::older::more;

/// Bytes from one of the two places to the other, and how many X4 copies.
const NEXT: usize = 0x1a0;
const COPIED: usize = 0x19c;
/// In a place: when it was worked out, what pushes the ship, and whether it travels.
const TIME: usize = 0x178;
const PUSH: core::ops::Range<usize> = 0x140..0x160;
const TRAVELS: usize = 0x192;

/// X4's Move of a ship near a player at `now`, as far as its two places go (0xea77f0): the one it `writes` is worked out when that
/// is `due`, or when its mark is not the engine's. True: it was.
fn moves(agent: Address, writes: usize, now: f64, due: &mut f64, engine: u8) -> bool {
    let place = agent.offset(writes * NEXT);
    let mark = place.offset(TRAVELS);
    let is_worked_out = *due < now || mark.load_plain::<u8>() != engine;
    if is_worked_out {
        mark.store_plain::<u8>(engine);
        place.offset(TIME).store_plain::<f64>(now);
        *due = now + 1.5;
    }
    is_worked_out
}

/// What X4 does behind a step of the physics to a ship whose body moves (0xea9800), before the Move: the newer goes over, nothing
/// pushes it, and the place is of now.
fn is_told(agent: Address, writes: usize, now: f64) {
    carries_over(agent, writes);
    let place = agent.offset(writes * NEXT);
    PUSH.step_by(4).for_each(|at| place.offset(at).store_plain::<u32>(0));
    place.offset(TIME).store_plain::<f64>(now);
}

/// The steps, of twenty, in which a ship that begins to travel in the fifth is worked out in its Move. `has_body`: one that moves;
/// `is_even`: the older place is what the newer is before each Move.
fn worked_out(has_body: bool, is_even: bool) -> std::vec::Vec<usize> {
    let mut own = Box::new([0_u64; 2 * NEXT / 8]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let mut due = 100.0;
    let does = |step: &usize| {
        let (writes, now) = (step & 1, *step as f64 * 0.05);
        if has_body {
            is_told(agent, writes, now);
        }
        if is_even {
            carries_over(agent, writes);
        }
        moves(agent, writes, now, &mut due, u8::from(*step >= 5))
    };
    (1..=20).filter(does).collect()
}

/// The fault, and that it is gone: a ship whose body sleeps on one PC is worked out there in two steps, on the other in one.
#[test]
fn a_ship_that_begins_to_travel_is_worked_out_once_with_or_without_a_body_that_moves() {
    assert_eq!([worked_out(true, false), worked_out(false, false)], [std::vec![5], std::vec![5, 6]]);
    assert_eq!([worked_out(true, true), worked_out(false, true)], [std::vec![5], std::vec![5]]);
}

/// The older place says all that the newer does, and nothing beside it changes; the newer one never.
#[test]
fn the_older_place_says_what_the_newer_does() {
    let mut own = Box::new([0_u64; 3 * NEXT / 8]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let word = |at: usize| agent.offset(at).load_plain::<u32>();
    // The byte of the mark says where it is, too.
    let sign = |at: usize| at as u32 * 0x1_0001;
    let fill = |times: [f64; 2]| {
        (0..3 * NEXT).step_by(4).for_each(|at| agent.offset(at).store_plain::<u32>(sign(at)));
        for (place, time) in times.into_iter().enumerate() {
            agent.offset(place * NEXT + TIME).store_plain::<f64>(time);
        }
    };
    for (writes, times) in [(0, [1.0, 2.0]), (1, [2.0, 1.0])] {
        fill(times);
        let [to, from] = [writes * NEXT, (1 - writes) * NEXT];
        let newer = (0..NEXT).step_by(4).map(|at| word(from + at)).collect::<std::vec::Vec<_>>();
        assert_eq!(carries_over(agent, writes), Some(true));
        for (at, is) in (0..NEXT).step_by(4).zip(newer) {
            assert_eq!(word(to + at), if at < COPIED { is } else { sign(to + at) }, "{at:x}");
            assert_eq!(word(from + at), is);
        }
        assert_eq!(word(2 * NEXT), sign(2 * NEXT), "the autopilot's own");
        assert_eq!(carries_over(agent, writes), None, "it is of the same time already");
        fill([times[1], times[0]]);
        assert_eq!(carries_over(agent, writes), None, "it is the newer one itself");
        assert_eq!(word(to), sign(to));
    }
}

/// The number does not hang on the order in which the ships of a step come, and does on which ship and which step.
#[test]
fn the_number_is_of_ships_and_steps() {
    assert_eq!(more(more(0, 7, 1), 9, 1), more(more(0, 9, 1), 7, 1));
    assert_ne!(more(0, 7, 1), more(0, 7, 2));
    assert_ne!(more(0, 7, 1), more(0, 8, 1));
}
