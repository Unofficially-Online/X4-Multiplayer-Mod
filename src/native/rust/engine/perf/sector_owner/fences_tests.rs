//! How a unit gets into a state and who waited goes, with a unit, a motion and a tree of doors of our own.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;
use x4::data::{animation_timeline, container, positional};

use super::fences::{
    Asks, BEGINS, COUNT, END, FIRST, IN_PLACE, LASTS, LOOKED, NEXT, NOW, ROOM, STAGES, STATES, When, all_go,
    each_door, goes_nowhere, is_over, named_at, parts_with, some_go, stands, state, state_of, who_asks,
    with_it,
};

/// Where `own` is.
fn at<T>(own: &mut [T]) -> Address {
    Address::new(own.as_mut_ptr() as usize)
}

/// X4's numbers of the names, as they stand in it (9.00, MEASURED).
#[test]
fn the_names_have_the_numbers_of_x4() {
    assert_eq!(state(b""), 0x811c_9dc5);
    assert_eq!(state(b"dockingbay_fence_open"), 0xf41e_1960_6ad4_67c9);
    assert_eq!(state(b"dockingbay_fence_closed"), 0x6d18_2a35_72ed_1d79);
    assert_eq!(state(b"dockingbay_idle"), 0x7c57_09c5_9d86_afd5);
    assert_eq!(state(b"dockingbay_open"), 0x98b9_3687_280d_1327);
    assert_eq!(state(b"dockingbay_closed"), 0x4961_a8d5_e430_f973);
    assert_eq!(state(b"cockpit_open"), 0x81ac_d31d_c6f6_36fb);
    assert_eq!(state(b"cockpit_closed"), 0xa2a8_9eb6_22c1_a86f);
}

/// The place stands so many bytes behind the instruction; another instruction names nothing.
#[test]
fn an_instruction_names_a_place() {
    let mut code = [0x48u8, 0x8d, 0x15, 0x10, 0, 0, 0, 0];
    let own = at(&mut code);
    assert_eq!(named_at(own).map(Address::value), Some(own.value() + 7 + 16));
    code[3..7].copy_from_slice(&(-9i32).to_le_bytes());
    assert_eq!(named_at(at(&mut code)).map(Address::value), Some(own.value() - 2));
    code[2] = 0x0d;
    assert_eq!(named_at(at(&mut code)), None);
}

/// A state is found by its number, and a unit without states has none.
#[test]
fn a_state_by_its_number() {
    let (mut unit, mut states) = ([0u64; 16], [[7u64, 0], [9, 0]]);
    let own = at(&mut unit);
    assert_eq!(state_of(own, 7), None);
    let mut places = [at(&mut states[0]), Address::NULL, at(&mut states[1])];
    let first = at(&mut places);
    let mut all = [first.value(), first.value() + 3 * 8];
    own.offset(STATES).store_plain::<Address>(at(&mut all));
    assert_eq!(state_of(own, 9), Some(places[2]));
    assert_eq!(state_of(own, 7), Some(places[0]));
    assert_eq!(state_of(own, 8), None);
}

/// THE FAULT: an open cockpit goes on to itself. Put into another state it opened again.
#[test]
fn a_part_put_into_a_state_goes_on_to_nothing_from_before() {
    let (mut unit, mut open, mut shut) = ([0u64; 16], [1u64], [2u64]);
    let (own, open, shut) = (at(&mut unit), at(&mut open), at(&mut shut));
    own.offset(NOW).store_plain::<Address>(open);
    own.offset(NEXT).store_plain::<Address>(open);
    assert!(goes_nowhere(own, shut));
    own.offset(NOW).store_plain::<Address>(shut);
    assert!(stands(own, shut), "nothing is left that opens it");
    assert!(!goes_nowhere(own, shut));
    own.offset(NEXT).store_plain::<Address>(shut); // it was on its way there
    assert!(!goes_nowhere(own, shut));
    assert!(stands(own, shut));
}

/// THE FAULT: a launch tube's leaves have no mark of a door. Each part that has the state is found, whatever its mark, with what
/// moves it; one without that state is not, and none on a thing whose parts X4 has not made here.
#[test]
fn every_part_with_a_state() {
    const CLASS: Address = Address::new(0x2c8_0090);
    const SIZE: usize = animation_timeline::proposed::SIZE as usize / 8;
    let (mut open, mut shut, mut turns) = ([7u64, 0], [9u64, 0], [5u64, 0]);
    let mut doors = [at(&mut open), at(&mut shut)];
    let mut dish = [at(&mut turns)];
    let [mut doors, mut dish] =
        [(at(&mut doors), 2), (at(&mut dish), 1)].map(|(first, many)| [first, first.offset(many * 8)]);
    let mut units = [[0u64; 16]; 3];
    let mut sequences = [[0u64; SIZE]; 3];
    for (which, (unit, sequence)) in units.iter_mut().zip(&mut sequences).enumerate() {
        let unit = at(unit);
        unit.store_plain::<Address>(CLASS);
        unit.offset(STATES).store_plain::<Address>(if which == 1 { at(&mut dish) } else { at(&mut doors) });
        at(sequence).offset(animation_timeline::proposed::CONTROL_UNIT).store_plain::<Address>(unit);
    }
    let first = at(&mut sequences);
    let mut all = [first, first.offset(size_of_val(&sequences))];
    let mut tube = std::vec![0u64; positional::ANIMATIONS / 8 + 1];
    let own = at(&mut tube);
    assert_eq!(parts_with(own, CLASS, 9).count(), 0, "none is made here");
    own.offset(positional::ANIMATIONS).store_plain::<Address>(at(&mut all));
    let found: Vec<_> = parts_with(own, CLASS, 9).collect();
    let shuts = at(&mut shut);
    let part = |which: usize| [first.offset(which * SIZE * 8), at(&mut units[which]), shuts];
    assert_eq!(found, [0, 2].map(part));
    assert_eq!(parts_with(own, CLASS, 5).count(), 1);
    assert_eq!(parts_with(own, CLASS, 6).count(), 0);
    assert_eq!(parts_with(own, Address::new(0x100), 9).count(), 0, "units of another class");
    // THE FAULT: of a hatch with two leaves the first one alone was settled. The other goes with it, and a dish does not.
    let with = |which: usize, all_have| {
        let first = first.offset(which * SIZE * 8);
        with_it(own, CLASS, first, all_have).map(|[sequence, _]| sequence).collect::<Vec<_>>()
    };
    assert_eq!(with(0, Some(9)), [first.offset(2 * SIZE * 8)]);
    assert_eq!(with(2, Some(9)), [first]);
    assert!(with(1, Some(5)).is_empty(), "it is alone");
    assert!(with(0, None).is_empty(), "nothing is known of the others");
}

/// It stands in a state only when it goes to no other by itself.
#[test]
fn a_unit_stands() {
    let mut unit = [0u64; 16];
    let (own, state) = (at(&mut unit), Address::new(0x100));
    assert!(!stands(own, state));
    own.offset(NOW).store_plain::<Address>(state);
    assert!(stands(own, state));
    own.offset(NEXT).store_plain::<Address>(Address::new(0x200));
    assert!(!stands(own, state));
}

/// Everybody who waits goes once, and the list is empty when the last one does.
#[test]
fn everybody_who_waits_goes() {
    let (mut unit, mut waiters) = ([0u64; 16], [11usize, 12, 13]);
    let own = at(&mut unit);
    assert_eq!(all_go(own, |_| unreachable!()), 0);
    let first = at(&mut waiters);
    own.offset(FIRST).store_plain::<Address>(first);
    own.offset(END).store_plain::<Address>(first.offset(3 * 8));
    let mut gone = Vec::new();
    assert_eq!(all_go(own, |waiter| gone.push(waiter.value())), 3);
    assert_eq!(gone, [13, 12, 11]);
    assert_eq!(own.offset(END).load_plain::<Address>(), first);
}

/// Only those who are meant go, each once and off the list by then, and whoever stays keeps his place in the order.
#[test]
fn some_who_wait_go_and_the_others_stay() {
    let (mut unit, mut waiters) = ([0u64; 16], [11usize, 12, 0, 13, 14]);
    let own = at(&mut unit);
    assert_eq!(some_go(own, |_| true, |_| unreachable!()), 0);
    let first = at(&mut waiters);
    own.offset(FIRST).store_plain::<Address>(first);
    own.offset(END).store_plain::<Address>(first.offset(5 * 8));
    let mut gone = Vec::new();
    let go =
        |waiter: Address| gone.push((waiter.value(), own.offset(END).load_plain::<usize>() - first.value()));
    assert_eq!(some_go(own, |waiter| waiter.value() % 2 == 1, go), 2);
    assert_eq!(gone, [(13, 32), (11, 24)]);
    let left = [0, 8, 16].map(|at| first.offset(at).load_plain::<usize>());
    assert_eq!((left, own.offset(END).load_plain::<Address>()), ([12, 0, 14], first.offset(3 * 8)));
}

/// A motion of two stages, in its place or elsewhere, that began at 100 and lasts 6 seconds.
fn motion(is_in_place: bool) -> (Box<[u64; 24]>, Box<[[u64; 24]; 2]>, Box<[Address; 2]>) {
    let (mut own, mut stages) = (Box::new([0u64; 24]), Box::new([[0u64; 24]; 2]));
    let mut places = Box::new([at(&mut stages[0]), at(&mut stages[1])]);
    for (stage, lasts) in stages.iter_mut().zip([4.0f32, 2.0]) {
        at(stage).offset(LASTS).store_plain::<f32>(lasts);
    }
    let sequence = at(&mut own[..]);
    sequence.offset(BEGINS).store_plain::<f64>(100.0);
    sequence.offset(COUNT).store_plain::<u64>(2);
    sequence.offset(LOOKED).store_plain::<f64>(101.0);
    if is_in_place {
        sequence.offset(ROOM).store_plain::<u64>(IN_PLACE);
        sequence.offset(STAGES).store_plain::<[Address; 2]>(*places);
    } else {
        sequence.offset(ROOM).store_plain::<u64>(8);
        sequence.offset(STAGES).store_plain::<Address>(at(&mut places[..]));
    }
    (own, stages, places)
}

/// One under way is over at once, on every PC with the same beginning; one that is over is left as it is.
#[test]
fn a_motion_is_over() {
    for is_in_place in [true, false] {
        let (mut own, _stages, _places) = motion(is_in_place);
        let sequence = at(&mut own[..]);
        let times =
            || (sequence.offset(BEGINS).load_plain::<f64>(), sequence.offset(LOOKED).load_plain::<f64>());
        is_over(sequence, 106.0);
        assert_eq!(times(), (100.0, 101.0), "it ended at 106");
        is_over(sequence, 105.9);
        assert_eq!(times(), (105.9 - 6.0 - 1.0, -1.0));
        is_over(sequence, 105.9);
        assert_eq!(times(), (105.9 - 6.0 - 1.0, -1.0));
    }
}

/// Every door of a container once, in the order of the tree; none before X4 has set them up.
#[test]
fn every_door_of_a_container() {
    let mut container = std::vec![0u64; 0xa00 / 8];
    let mut nodes = Box::new([[0u64; 8]; 3]);
    let own = at(&mut container);
    let all = own.offset(container::DOCK_DOORS);
    let places: Vec<Address> = nodes.iter_mut().map(|node| at(node)).collect();
    // The middle one is the root: it has the first one on its left and the last one on its right.
    all.offset(8).store_plain::<Address>(places[1]);
    all.offset(0x20).store_plain::<Address>(places[0]);
    all.offset(0x28).store_plain::<u64>(3);
    places[1].store_plain::<Address>(all);
    places[1].offset(8).store_plain::<Address>(places[0]);
    places[1].offset(0x10).store_plain::<Address>(places[2]);
    places[0].store_plain::<Address>(places[1]);
    places[2].store_plain::<Address>(places[1]);
    let found = || {
        let mut found = Vec::new();
        each_door(own, |node| found.push(node));
        found
    };
    assert!(found().is_empty());
    own.offset(container::DOCK_DOORS_READY).store_plain::<u8>(1);
    assert_eq!(found(), places);
}

/// Whether every PC asks at a border never hangs on what moved, or on a part that is there, on this PC alone.
#[test]
fn at_a_border_every_pc_asks_or_none() {
    for is_walked in [false, true] {
        for is_open in [false, is_walked] {
            let asks = |when, has_moved| who_asks(when, is_walked, is_open, has_moved);
            assert_eq!(asks(When::Crosses, false), asks(When::Crosses, true));
            assert_eq!(asks(When::Before, false), Asks::Nobody);
            assert_eq!(asks(When::Before, true), Asks::Here);
        }
    }
    assert_eq!(who_asks(When::Crosses, true, false, false), Asks::Everybody);
    assert_eq!(who_asks(When::Crosses, false, false, true), Asks::Nobody);
}

/// In the step of an opening nobody waits any more, so for what stands open every PC asks: also the one on which nothing moved.
#[test]
fn in_the_step_of_an_opening_every_pc_asks_for_what_stands_open() {
    for has_moved in [false, true] {
        assert_eq!(who_asks(When::Opens, true, true, has_moved), Asks::Everybody);
    }
    for is_walked in [false, true] {
        assert_eq!(who_asks(When::Opens, is_walked, false, false), Asks::Nobody);
        assert_eq!(who_asks(When::Opens, is_walked, false, true), Asks::Here); // counted: `sown_fc_alone`
    }
}

/// While a resync hands all sectors over nobody asks; at a border every PC does as ever.
#[test]
fn while_a_resync_hurries_nobody_asks() {
    for when in [When::Before, When::Opens] {
        assert_eq!(when.or_hurries(false), when);
        for has_moved in [false, true] {
            assert_eq!(who_asks(when.or_hurries(true), true, true, has_moved), Asks::Nobody);
        }
    }
    assert_eq!(When::Crosses.or_hurries(true), When::Crosses);
}
