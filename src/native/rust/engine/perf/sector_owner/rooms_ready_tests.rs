//! Tests of when all PCs hear that people can walk in a room.
use x4::data::component;

use super::attention_tests::{is_a_room, thing};
use super::rooms_ready::{ANEW_BIT, FRESH, Fate, LAPSES, Name, Rooms, Said, Whose, whose_by};

const BOTH: u32 = 0b11;
const ROOM: Name = Name { key: 0x8004_c45d_ff7e_d31e, again: false };

/// What becomes of the rooms in step `tick`, the first four, by their keys.
fn ends<const N: usize>(rooms: &Rooms<N>, tick: u64, there: u32, whose: Whose) -> [Option<(u64, Fate)>; 4] {
    let (mut all, mut count) = ([None; 4], 0);
    rooms.settle(
        |own| own.fate(tick, there, whose),
        |own, fate| {
            all[count] = Some((own.name.key, fate));
            count += 1;
        },
    );
    all
}

/// THE FAULT: X4 had the plan of a room in 1,245 on PC 1 and in 1,268 on PC 2, and the scripts heard of it there and then on each.
/// Now they hear of it when both have told that they have it.
#[test]
fn all_hear_it_when_the_last_one_has_it() {
    let rooms = Rooms::<4>::new();
    assert!(rooms.hears(1, ROOM, 1_246, 1_262));
    assert_eq!(ends(&rooms, 1_262, BOTH, Whose::Everybodys), [None; 4]);
    assert!(rooms.hears(2, ROOM, 1_269, 1_285));
    assert_eq!(ends(&rooms, 1_285, BOTH, Whose::Everybodys)[0], Some((ROOM.key, Fate::Heard)));
    assert_eq!(ends(&rooms, 1_286, BOTH, Whose::Everybodys), [None; 4]);
}

/// Who leaves is waited for no longer; a third one is.
#[test]
fn only_those_who_play_are_waited_for() {
    let rooms = Rooms::<4>::new();
    assert!(rooms.hears(1, ROOM, 10, 20) && rooms.hears(2, ROOM, 11, 21));
    assert_eq!(ends(&rooms, 21, 0b111, Whose::Everybodys), [None; 4]);
    assert_eq!(ends(&rooms, 22, BOTH, Whose::Everybodys)[0], Some((ROOM.key, Fate::Heard)));
}

/// A plan that was made once more is another word: X4 says of each which it is, and scripts wait for the one or the other.
#[test]
fn a_plan_made_once_more_is_another_word() {
    let rooms = Rooms::<4>::new();
    let again = Name { again: true, ..ROOM };
    assert!(rooms.hears(1, ROOM, 10, 20) && rooms.hears(2, again, 11, 21));
    assert_eq!(ends(&rooms, 21, BOTH, Whose::Everybodys), [None; 4]);
}

/// THE FAULT OF ROW 204: PC 1 had a room's plan already and made it anew, PC 2 made its first one. X4 said the one on PC 1 and the
/// other on PC 2, and each PC's scripts heard their own. Now nobody hears either; what both make anew behind it, both hear.
#[test]
fn a_plan_only_one_pc_made_anew_is_heard_by_nobody() {
    let rooms = Rooms::<4>::new();
    let again = Name { again: true, ..ROOM };
    assert!(rooms.hears(1, again, 3_617, 3_633) && rooms.hears(2, ROOM, 3_623, 3_639));
    assert_eq!(ends(&rooms, 3_639, BOTH, Whose::Everybodys), [None; 4]);
    assert!(rooms.hears(1, again, 3_665, 3_681) && rooms.hears(2, again, 3_669, 3_685));
    assert_eq!(ends(&rooms, 3_685, BOTH, Whose::Everybodys)[0], Some((ROOM.key, Fate::Heard)));
    assert_eq!(ends(&rooms, 3_639 + LAPSES, BOTH, Whose::Everybodys)[0], Some((ROOM.key, Fate::Lapsed)));
}

/// The log names the PCs that had a word nobody heard, and whether it was that of a plan made anew.
#[test]
fn a_word_names_the_pcs_that_had_it() {
    let said = |again, steps| Said { name: Name { again, ..ROOM }, since: 20, steps };
    assert_eq!(said(false, [10, 0, 12, 0, 0, 0, 0, 0]).who(), 0b101);
    assert_eq!(said(true, [0, 11, 0, 0, 0, 0, 0, 13]).who(), ANEW_BIT + 0b1000_0010);
}

/// The others make the plans of an owner's rooms when his sector is handed over, long after he did: nobody hears of those again.
#[test]
fn who_comes_late_is_not_heard() {
    let rooms = Rooms::<4>::new();
    assert!(rooms.hears(2, ROOM, 1_226, 1_240));
    assert_eq!(ends(&rooms, 1_239 + LAPSES, BOTH, Whose::Everybodys), [None; 4]);
    assert_eq!(ends(&rooms, 1_240 + LAPSES, BOTH, Whose::Everybodys)[0], Some((ROOM.key, Fate::Lapsed)));
}

/// The sector gets an owner while a word waits: the owner tells it, if he has it and it is new. A room that is gone is nobody's.
#[test]
fn an_owner_tells_what_he_has() {
    let of = |tick: u64, whose: Whose| {
        let rooms = Rooms::<4>::new();
        assert!(rooms.hears(2, ROOM, 90, 100));
        ends(&rooms, tick, BOTH, whose)[0].map(|(_, fate)| fate)
    };
    assert_eq!(of(100, Whose::Owners(2)), Some(Fate::Told(2)));
    assert_eq!(of(101 + FRESH, Whose::Owners(2)), Some(Fate::Lapsed));
    assert_eq!(of(100, Whose::Owners(1)), Some(Fate::Lapsed));
    assert_eq!(of(100, Whose::Gone), Some(Fate::Lapsed));
}

/// THE FAULT: the brig of a ship was taken out on both PCs in one step, and PC 2, whose player was near, still had it, in no world.
/// So the word all had told of it was heard there alone. A ship between two sectors is in none of them, and its rooms are heard of.
#[test]
fn a_room_taken_out_is_gone_where_x4_keeps_it() {
    let room = thing(is_a_room, 9, &[]);
    let mark = room.offset(component::IN_UNIVERSE.offset);
    let of = |is_in_world: bool| {
        mark.store_plain::<u8>(is_in_world.into());
        let rooms = Rooms::<4>::new();
        assert!(rooms.hears(1, ROOM, 7_535, 7_542) && rooms.hears(2, ROOM, 7_535, 7_542));
        ends(&rooms, 7_542, BOTH, whose_by(room, || 0))[0].map(|(_, fate)| fate)
    };
    assert_eq!(of(true), Some(Fate::Heard));
    assert_eq!(of(false), Some(Fate::Lapsed));
}

/// X4 may say it twice on one PC before the others have it once: the last word counts. A full list takes no more rooms.
#[test]
fn the_last_word_of_a_pc_counts() {
    let rooms = Rooms::<1>::new();
    assert!(rooms.hears(1, ROOM, 10, 20) && rooms.hears(1, ROOM, 40, 50));
    assert!(!rooms.hears(1, Name { key: 7, ..ROOM }, 41, 51));
    assert!(rooms.hears(2, ROOM, 30, 60));
    let mut steps = (0, 0);
    rooms.settle(|own| own.fate(60, BOTH, Whose::Everybodys), |own, _| steps = own.between());
    assert_eq!(steps, (30, 40));
}
