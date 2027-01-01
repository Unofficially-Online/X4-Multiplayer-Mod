//! Somebody on a chair is where that stands when nobody has turned it.
extern crate std;

use std::{vec, vec::Vec};

use x4::data::{movement_controller, positional};
use x4::{Address, os};

use super::persons::{Person, has_turned};
use super::seated::{for_all, in_pose, mark, within};

/// Bytes of a page.
const PAGE: usize = 0x1000;

/// A page of memory, and behind it one that nobody may read.
struct LastPage(Address);

impl LastPage {
    fn new() -> Self {
        let both = os::reserve(Address::NULL, 2 * PAGE).expect("two pages");
        assert!(os::commit(both, PAGE));
        Self(both)
    }

    /// The last `bytes` of it: what moves somebody, whose kind `is_class` says.
    fn mover(&self, bytes: usize, is_class: extern "C" fn(Address, i32) -> u8) -> (Address, Vec<usize>) {
        let mut table = vec![0; movement_controller::slot::IS_CLASS.0 as usize + 1];
        *table.last_mut().expect("an entry") = is_class as usize;
        let mover = self.0.offset(PAGE - bytes);
        mover.store_plain::<usize>(table.as_ptr().expose_provenance());
        (mover, table)
    }
}

impl Drop for LastPage {
    fn drop(&mut self) {
        assert!(os::release(self.0.as_c()));
    }
}

/// Where somebody is for all who is moved by `mover`.
fn moved_by(mover: Address) -> Person {
    let mut person = vec![0; positional::MOVEMENT_CONTROLLER / size_of::<usize>() + 1];
    *person.last_mut().expect("a word") = mover.value();
    for_all(Address::new(person.as_ptr().expose_provenance()), IN_ROOM)
}

/// THE FAULT (0595u, a player's game, step 11,382): X4 ended here. What moved the person was of another kind, which is shorter,
/// and it was the last thing of its memory. Without the cure this test program ends, too.
#[test]
fn nothing_is_read_behind_what_moves_somebody_otherwise() {
    extern "C" fn walks(_: Address, _: i32) -> u8 {
        0
    }
    let page = LastPage::new();
    let (mover, _table) = page.mover(0x80, walks);
    assert_eq!(moved_by(mover), IN_ROOM);
}

/// Who is held to a thing, but to no place on it, is where they are.
#[test]
fn held_to_a_thing_without_a_place() {
    extern "C" fn is_held(_: Address, class: i32) -> u8 {
        u8::from(class == 0x12)
    }
    let page = LastPage::new();
    let (mover, _table) = page.mover(0x90, is_held);
    assert_eq!(moved_by(mover), IN_ROOM);
}

/// At this point, turned so: the cosine and the sine.
fn at(point: [f32; 3], [cosine, sine]: [f32; 2]) -> [f32; 16] {
    let [x, y, z] = point;
    [x, y, z, 0.0, cosine, 0.0, sine, 0.0, 0.0, 1.0, 0.0, 0.0, -sine, 0.0, cosine, 0.0]
}

/// Somebody in the room 7, nowhere yet.
const IN_ROOM: Person = Person { state: 0, parent: 7, place: [0.0; 3], turn: [0; 2] };
/// An eighth of a turn.
const EIGHTH: [f32; 2] = [core::f32::consts::FRAC_1_SQRT_2, core::f32::consts::FRAC_1_SQRT_2];

/// Where they are who sit 3 cm in front of the middle of a chair that `stands` so, on a desk an eighth of a turn round.
fn sits(stands: [f32; 2]) -> Person {
    let on_chair = within(&at([0.0, 0.5, 0.03], [1.0, 0.0]), &at([0.0; 3], stands));
    in_pose(IN_ROOM, &within(&on_chair, &at([1.87, 0.0, 4.0], EIGHTH))).expect("a place")
}

/// THE FAULT (walk162-0591, step 3,471): beside player 1 the chair had been turned by half a turn. The two PCs had the person
/// some centimetres apart and looking opposite ways, and the scripts of each heard its own.
#[test]
fn a_chair_that_was_turned_puts_them_elsewhere() {
    let (rests, turned) = (sits([1.0, 0.0]), sits([-1.0, 0.0]));
    assert_eq!(rests.turn[0], -turned.turn[0], "the first number has the other sign");
    assert!((rests.turn[0] - 23_169).abs() < 3, "0.7071, as the log had it");
    assert!((rests.place[0] - turned.place[0]).abs() > 0.03);
    assert!(has_turned(Some(turned), rests));
    assert_ne!(mark(3_471, 1, rests), mark(3_471, 1, turned));
}

/// THE CURE: by the chair at rest both have the same, and what else is known of them stays.
#[test]
fn at_rest_all_have_the_same() {
    let one = in_pose(Person { state: 1, ..IN_ROOM }, &at([1.0, 2.0, 3.0], EIGHTH)).expect("a place");
    assert_eq!((one.state, one.parent, one.place), (1, 7, [1.0, 2.0, 3.0]));
    assert!(!has_turned(Some(sits([1.0, 0.0])), sits([1.0, 0.0])));
    assert_eq!(mark(3_471, 1, sits([1.0, 0.0])), mark(3_471, 1, sits([1.0, 0.0])));
}

/// The number tells the step, who and which way; the order does not count.
#[test]
fn the_number_tells_who_and_where() {
    let own = sits([1.0, 0.0]);
    assert_ne!(mark(1, 1, own), mark(2, 1, own));
    assert_ne!(mark(1, 1, own), mark(1, 2, own));
    assert_ne!(mark(1, 1, own), mark(1, 1, Person { turn: [0, 1], ..own }));
}

/// What X4 has no number for is no place. The fourth number of each row says nothing.
#[test]
fn no_number_is_no_place() {
    let mut pose = at([1.0, 2.0, 3.0], [1.0, 0.0]);
    pose[3] = f32::NAN;
    assert!(in_pose(IN_ROOM, &pose).is_some());
    pose[4] = f32::NAN;
    assert!(in_pose(IN_ROOM, &pose).is_none());
}
