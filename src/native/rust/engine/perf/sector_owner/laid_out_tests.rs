//! The empty list of parameters a laser tower's order is given, and that every kind of thing goes through the general door.
use super::doings::{ACTS, Place, site_of};
use super::laid_out::{Boxes, MAKERS, Nothing, SORTS, sort_of};

/// X4 goes through a map from its first to the map itself, and looks for a name from its root, which is not there.
#[test]
fn a_list_of_nothing_begins_and_ends_with_itself() {
    let mut own = Nothing::new();
    let at = own.at().value() as u64;
    assert_eq!(at % 16, 0);
    for (i, &word) in own.0.iter().enumerate() {
        assert_eq!(word, if i == Nothing::FIRST { at } else { 0 }, "{i}");
    }
}

#[test]
fn everything_a_ship_lays_out_is_told_with_its_kind() {
    let site = site_of(0x7cb);
    for number in 0x7cb..0x7cb + MAKERS.len() as u32 {
        let act = ACTS.iter().find(|act| act.number == number).expect("an action of the table");
        assert_eq!(act.places, [Place::Asked(0x38), Place::Asked(0x48), Place::Asked(0x58)]);
        assert!(site.is_some() && site_of(number) == site, "{number:x}");
        assert!(sort_of(number).is_some(), "the owner says which: {number:x}");
    }
    assert_eq!(SORTS.map(|(_, sort)| sort).iter().fold(0, |all, sort| all | sort), 0x1f, "a bit each");
    assert_eq!(ACTS.iter().filter(|act| sort_of(act.number).is_some()).count(), SORTS.len());
}

/// X4 puts the box of the object behind the last one, where the end is not that of the room, on a border of 16 bytes.
#[test]
fn a_list_of_boxes_is_empty_and_has_room_for_the_ship() {
    let mut own = Boxes::new();
    let [list, object] = own.of(0x1234);
    assert_eq!([list, object], [own.list.as_ptr().addr(), 0x1234]);
    let [first, end, room, _] = own.list;
    assert_eq!([first % 16, end - first], [0, 0]);
    assert!(room - end >= 0x70 && room <= list + size_of::<Boxes>() && first > list);
}
