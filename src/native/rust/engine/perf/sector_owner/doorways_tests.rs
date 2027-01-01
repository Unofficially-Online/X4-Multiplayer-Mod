//! Tests of the doors that open for whoever stands at them, with a thing, its parts and those who wait of our own.
extern crate std;
use std::boxed::Box;

use x4::Address;

use super::doorways::{
    Around, Do, Turn, arrived, arrives, goes_nowhere, has_mark, has_wish, is_awaited, is_of_one, is_open,
    levels, mark_at, mover, waited_for, waits, what, word,
};
use super::fences::{BEGINS, END, FIRST, NEXT, NOW, UNIT};

/// Bytes of one of what moves a thing's parts, and the byte that says it is made.
const MOVER: usize = 0x90;
const IS_MADE: usize = 0x88;
/// The class of a unit.
const CLASS: Address = Address::new(0x1_4000);

/// Where `own` is.
fn at<T>(own: &mut [T]) -> Address {
    Address::new(own.as_mut_ptr() as usize)
}

/// Room for a thing of `N` words, all 0.
fn room<const N: usize>() -> Address {
    at(Box::leak(Box::new([0u64; N])))
}

/// A thing with three movers: one that is made, one that is not, and one whose unit is of another class. With the first one.
fn thing() -> (Address, Address) {
    let (thing, all, movers) = (room::<0x42>(), room::<2>(), room::<{ 3 * MOVER / 8 }>());
    thing.offset(0x208).store_plain::<Address>(all);
    all.store_plain::<usize>(movers.value());
    all.offset(8).store_plain::<usize>(movers.value() + 3 * MOVER);
    for (which, class, is_made) in [(0, CLASS, 1), (1, CLASS, 0), (2, Address::new(8), 1)] {
        let (its, unit) = (movers.offset(which * MOVER), room::<16>());
        unit.store_plain::<Address>(class);
        its.offset(UNIT).store_plain::<Address>(unit);
        its.offset(IS_MADE).store_plain::<u8>(is_made);
    }
    (thing, movers)
}

/// X4's four numbers of what a door does.
#[test]
fn a_door_that_opens_counts_as_open() {
    assert_eq!([1, 2, 3, 4, 0].map(is_open), [true, true, false, false, false]);
}

/// Only what is made and has a unit of the known class is found, and nothing behind the last one.
#[test]
fn what_moves_a_part_by_its_number() {
    let (thing, movers) = thing();
    let unit = movers.offset(UNIT).load_plain::<Address>();
    assert_eq!(mover(thing, 0, CLASS), Some([movers, unit]));
    assert_eq!([1, 2, 3, usize::MAX].map(|at| mover(thing, at, CLASS)), [None; 4]);
    assert_eq!(mover(room::<0x42>(), 0, CLASS), None); // nobody was near it
}

/// Who waits is known by what it does at the end, and names a part, which has the number of what moves it.
#[test]
fn who_waits_names_the_part() {
    let (ends, others) = (Address::new(0x2_0000), Address::new(0x3_0000));
    let (waiter, class, part) = (room::<6>(), room::<570>(), room::<0x20>());
    waiter.store_plain::<Address>(class);
    class.offset(569 * 8).store_plain::<Address>(ends);
    assert!(waits(waiter, ends) && !waits(waiter, others));
    assert_eq!(waited_for(waiter), None);
    waiter.offset(0x20).store_plain::<Address>(part);
    part.offset(0xe2).store_plain::<u16>(7);
    assert_eq!(waited_for(waiter), None); // nothing moves it
    part.offset(0xe8).store_plain::<u32>(1 << 9);
    assert_eq!(waited_for(waiter), Some(7));
}

/// The first two digits are of when it began, the last two of what it does now and next.
#[test]
fn the_word_of_the_log() {
    let (thing, movers) = thing();
    let its = mover(thing, 0, CLASS).unwrap_or([Address::NULL; 2]);
    let before = word(its);
    movers.offset(BEGINS).store_plain::<f64>(118.35);
    let later = word(its);
    assert_eq!((later & 0xff, later >> 8 == before >> 8), (before & 0xff, false));
    let (now, next) = (room::<1>(), room::<1>());
    now.store_plain::<u64>(0x98b9_3687);
    its[1].offset(NOW).store_plain::<Address>(now);
    let open = word(its);
    assert_eq!((open >> 8, open & 0xff == later & 0xff), (later >> 8, false));
    next.store_plain::<u64>(0x4961_a8d5);
    its[1].offset(NEXT).store_plain::<Address>(next);
    assert_ne!(word(its) & 0xff, open & 0xff);
}

/// Only a door on its way has somewhere to arrive.
#[test]
fn a_door_arrives_once() {
    assert_eq!([0, 1, 2, 3, 4].map(arrived), [0, 2, 2, 4, 4]);
    let door = room::<13>();
    [0x0c, 0x10, 0x14, 0x18, 0x1c].map(|at| door.offset(at).store_plain::<u32>(3));
    arrives(door, 4);
    let has = [0x0c, 0x10, 0x14, 0x18, 0x1c].map(|at| door.offset(at).load_plain::<u32>());
    assert_eq!(has, [3, 4, 0, 0, 3]);
    assert_eq!([0x58, 0x60].map(|at| door.offset(at).load_plain::<f64>()), [-1.0; 2]);
}

/// What a door is to do next is lost with its arrival only where X4 does not look at it again.
#[test]
fn a_wish_is_lost_where_nobody_looks() {
    let has = |then: u32, left_out: u8| {
        let door = room::<13>();
        door.offset(0x14).store_plain(then);
        door.offset(0x1c).store_plain(left_out);
        has_wish(door)
    };
    assert_eq!([has(4, 1), has(0x23, 1), has(4, 0), has(0, 1)], [true, true, false, false]);
}

/// A part stays as it is while no next state is set for it.
#[test]
fn what_has_no_next_state_goes_nowhere() {
    let unit = room::<16>();
    assert!(goes_nowhere(unit));
    unit.offset(NEXT).store_plain::<Address>(Address::new(0x200));
    assert!(!goes_nowhere(unit), "its next state comes by itself");
}

/// Who waits for a motion that has not begun yet stands in the unit's own list.
#[test]
fn a_motion_that_is_to_begin_is_awaited() {
    let ends = Address::new(0x2_0000);
    let (unit, list, class) = (room::<16>(), room::<2>(), room::<570>());
    assert!(!is_awaited(unit, ends));
    let [other, waiter] = [room::<6>(), room::<6>()];
    other.store_plain::<Address>(room::<570>());
    waiter.store_plain::<Address>(class);
    class.offset(569 * 8).store_plain::<Address>(ends);
    list.store_plain::<Address>(other);
    list.offset(8).store_plain::<Address>(waiter);
    unit.offset(FIRST).store_plain::<Address>(list);
    unit.offset(END).store_plain::<usize>(list.value() + 8);
    assert!(!is_awaited(unit, ends)); // he waits for something else
    unit.offset(END).store_plain::<usize>(list.value() + 16);
    assert!(is_awaited(unit, ends));
}

/// The mark is read where X4's instruction reads it, and looked for in a list that stands in place or elsewhere.
#[test]
fn a_door_that_shuts_a_way_has_a_mark() {
    let code = room::<4>();
    code.store_plain::<[u8; 6]>([0x8b, 0x05, 0x0a, 0, 0, 0]);
    code.offset(16).store_plain::<u32>(77);
    assert_eq!(mark_at(code), Some(77));
    code.store_plain::<u8>(0x8a);
    assert_eq!(mark_at(code), None);
    let (waiter, part, place, list) = (room::<6>(), room::<0x30>(), room::<0x30>(), room::<4>());
    assert_eq!(has_mark(waiter, 77), None);
    waiter.offset(0x20).store_plain::<Address>(part);
    part.offset(0x170).store_plain::<Address>(place);
    let marks = place.offset(0x100);
    marks.offset(0x10).store_plain::<u64>(4);
    assert_eq!(has_mark(waiter, 77), Some(false));
    marks.offset(4).store_plain::<u32>(77);
    marks.offset(0x18).store_plain::<u64>(2);
    assert_eq!((has_mark(waiter, 77), has_mark(waiter, 78)), (Some(true), Some(false)));
    marks.store_plain::<Address>(list);
    marks.offset(0x10).store_plain::<u64>(8);
    list.offset(12).store_plain::<u32>(78);
    marks.offset(0x18).store_plain::<u64>(4);
    assert_eq!((has_mark(waiter, 77), has_mark(waiter, 78)), (Some(false), Some(true)));
}

/// THE FAULT: a door that somebody opened behind the first of the steps was at the end of its motion at once in each of the others,
/// before a player's eyes. Now X4 looks who stands there in the first, and from then on such a door slides as X4 has it, but where
/// the people are each PC's own; and only a ship waits for it in the end.
#[test]
fn a_door_slides_behind_the_first_step() {
    let turn = |is_first, is_last, is_over| Turn { is_first, is_last, is_over };
    let all = [turn(true, false, false), Turn::default(), turn(false, true, false), turn(false, true, true)];
    let of = |is_alike, is_in_ship| all.map(|own| what(own, false, is_alike, is_in_ship));
    assert_eq!(of(true, true), [Do::Looks, Do::Slides, Do::Slides, Do::Waits]);
    assert_eq!(of(true, false), [Do::Looks, Do::Slides, Do::Slides, Do::Slides], "a station's");
    for is_in_ship in [false, true] {
        assert_eq!(of(false, is_in_ship), [Do::Looks, Do::Ends, Do::Ends, Do::Ends]);
    }
}

/// Row 577: a destroyer posed for doors alone that one PC has in a list is in no number there, for the other PC does not pose it
/// then. With a door at a player's own place in it the doors are in the numbers of both.
#[test]
fn what_one_pc_poses_for_its_own_doors_is_known() {
    let (around, beside) = (Around::new(), Around::new());
    [&around, &beside].into_iter().for_each(|all| assert!(!all.goes_on(4964)));
    beside.sees_to([7, 8].into_iter()); // a corridor, and the destroyer it is in
    around.sees_to([8, 9].into_iter()); // another ship's bay, and that destroyer, where it is docked
    assert_eq!([7, 8, 9].map(|own| is_of_one(&around, &beside, own)), [true, false, false]);
    assert_eq!([levels(9, 9), levels(8, 7), levels(-1, 300)], [0x909, 0x807, 0xff]);
}

/// THE FAULT (found by share-audit): X4's look only sends an event, and the motion begins a step later. It was to be ended in the
/// step of the look, where nothing moved yet, and then slid on one PC. Now every PC ends what moves there in each of the three steps
/// behind it, whoever waits, and what is around such a door is in the numbers in the last of them alone.
#[test]
fn what_the_look_began_is_over_behind_it() {
    let first = Turn { is_first: true, ..Turn::default() };
    for (is_alike, is_in_ship) in [(true, true), (true, false), (false, true)] {
        assert_eq!(what(first, true, is_alike, is_in_ship), Do::Looks, "X4 looks anew");
        assert_eq!(what(Turn::default(), true, is_alike, is_in_ship), Do::Puts);
    }
    let all = Around::new();
    let of = |own| (all.has(own), all.has_later(own));
    assert!(!all.goes_on(500));
    all.sees_to([7, 8].into_iter()); // a bay, and the ship it is in
    assert_eq!([7, 8, 9].map(of), [(true, true), (true, true), (false, false)]);
    assert!(all.goes_on(502));
    all.sees_to([8].into_iter()); // another one there
    assert_eq!(
        [503, 504].map(|tick| (all.goes_on(tick), of(7), of(8))),
        [(true, (true, false), (true, true)), (true, (false, false), (true, true))]
    );
    assert_eq!((all.goes_on(505), of(8)), (true, (true, false)));
    assert!(!all.goes_on(506) && !all.has(8));
}
