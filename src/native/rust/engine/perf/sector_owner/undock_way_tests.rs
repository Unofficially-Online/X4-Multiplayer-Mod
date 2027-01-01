//! Tests of the lines about what steers a ship out of its dock.
use x4::Address;
use x4::data::undock_path_behaviour;

use super::undock_way::{points_of, told, words};

/// X4's class of a way out of a dock, and of the plain way out, as in its file of 9.00.
const WAY_OUT: u32 = undock_path_behaviour::global::VTABLE.rva as u32;
const PLAIN: u32 = 0x2c4_df30;
/// What a behaviour of a way out has, in words of four bytes.
const SIZE: usize = 0xd8 / 4;

/// One that is on the station's way 3 with the number 1,777, 0.25 of it behind it.
fn way_out() -> [u32; SIZE] {
    let mut own = [0; SIZE];
    own[0x10 / 4] = 0x0101;
    (own[0x18 / 4], own[0x1c / 4]) = (0x77, 0x1);
    (own[0x20 / 4], own[0x24 / 4]) = (3, 1_777);
    (own[0x28 / 4], own[0x2c / 4]) = (0.125f32.to_bits(), 1.0f32.to_bits());
    (own[0x90 / 4], own[0x30 / 4]) = (0.25f32.to_bits(), 40.0f32.to_bits());
    own[0x34 / 4] = 1;
    own[0xd0 / 4] = 1;
    own
}

fn of(own: &[u32; SIZE], class: u32) -> [u64; 8] {
    words(Address::new(own.as_ptr() as usize), (class, false), [0x000c_0002, 0], |runtime| runtime + 1)
}

/// All that decides when the ship gets away is in the line.
#[test]
fn a_line_has_the_way_the_number_and_how_far_the_ship_is() {
    let line = of(&way_out(), WAY_OUT);
    assert_eq!(line[0], 0x0101 << 32 | u64::from(WAY_OUT));
    assert_eq!(line[1], 0x000c_0002);
    assert_eq!(line[2], 1_777 << 32 | 3);
    assert_eq!(line[3], u64::from(1.0f32.to_bits()) << 32 | u64::from(0.125f32.to_bits()));
    assert_eq!(line[4], u64::from(40.0f32.to_bits()) << 32 | u64::from(0.25f32.to_bits()));
    assert_eq!(line[5] as u32, 0x101);
    assert_eq!(line[7], 0x1_0000_0078);
}

/// Each of X4's numbers is in one of the line's, and in no other: a reader sees which one is otherwise.
#[test]
fn each_part_changes_a_number_of_its_own() {
    let before = of(&way_out(), WAY_OUT);
    for (at, place) in [
        (0x10, 0),
        (0x18, 7),
        (0x24, 2),
        (0x28, 3),
        (0x34, 5),
        (0x40, 6),
        (0x50, 5),
        (0x84, 5),
        (0x90, 4),
        (0xa4, 6),
        (0xc8, 6),
        (0xd0, 5),
    ] {
        let mut own = way_out();
        own[at / 4] = if own[at / 4] == 0 { 1.5f32.to_bits() } else { 0 };
        let after = of(&own, WAY_OUT);
        let others: [bool; 8] = core::array::from_fn(|n| after[n] != before[n]);
        assert_eq!(others, core::array::from_fn(|n| n == place), "at {at:#x}");
    }
}

/// Of any other kind there is its class and its flags; a model that has none says so.
#[test]
fn another_kind_has_its_class_alone() {
    let line = of(&way_out(), PLAIN);
    assert_eq!(line, [0x0101 << 32 | u64::from(PLAIN), 0x000c_0002, 0, 0, 0, 0, 0, 0]);
    let none = words(Address::NULL, (0, true), [0, 5], |_| panic!("nobody is asked"));
    assert_eq!(none, [0, 5 << 32, 0, 0, 0, 0, 0, 0]);
}

/// A way's points are counted, and the first says what it is for.
#[test]
fn the_points_of_a_way_are_counted() {
    let mut points = [0u32; 2 * 0x90 / 4];
    points[0x60 / 4] = 0xc;
    let begin = points.as_ptr() as usize;
    let of = |list: [usize; 2]| points_of(Address::new(list.as_ptr() as usize));
    assert_eq!(of([begin, begin + 2 * 0x90]), 0x000c_0002);
    assert_eq!(of([begin, begin]), 0);
    assert_eq!(of([0, 0]), 0);
}

/// An autopilot without a flight model says so, and what it waits for all the same; of a model that does not steer nothing is read
/// behind its points.
#[test]
fn every_autopilot_says_what_it_does_and_waits_for() {
    let mut agent = [0u64; 0xf80 / 8];
    (agent[0xf30 / 8], agent[0xf58 / 8]) = (1 << 24, 2);
    (agent[0xf70 / 8], agent[0xf78 / 8]) = (3 << 32, 1 << 16);
    let mut model = [0u64; 0xb0 / 8];
    (model[0x68 / 8], model[0xa8 / 8]) = (1, 0x01_01);
    let [agent, model] = [agent.as_ptr() as usize, model.as_ptr() as usize].map(Address::new);
    let does = [1 << 24, 2, 3 << 32, 1 << 16];
    let line = |model, class, steers| told(agent, model, (class, steers), [0x000c_0001, 2]);
    let [first, second, third, fourth] = does;
    let points = 2 << 32 | 0x000c_0001;
    assert_eq!(line(Address::NULL, 0, false), [0, points, first, second, third, fourth, 0, 0]);
    assert_eq!(line(model, PLAIN, false), [PLAIN.into(), points, first, second, third, fourth, 1, 0]);
    assert_eq!(line(model, WAY_OUT, true), [WAY_OUT.into(), points, first, second, third, fourth, 1, 0x101]);
}
