//! What X4 says while a script puts somebody somewhere, and where those are who were sent off.
use super::persons::Person;
use super::sent::{ends, from, leaves, stands, stood, tells, while_put};
use super::struck::Told;

/// THE FAULT, docks17-foot, step 2,202: a script every PC runs put a pilot into the seat of his ship. X4 said that he had left the
/// station on the one PC where he had walked out there, and only its scripts heard it. Who enters and who leaves meanwhile is
/// the sector's to tell, and nothing else is, nor anything after it.
#[test]
fn who_leaves_during_a_put() {
    let sector = |keyword: u32| tells(|| Some(keyword)).map(|(_, sector)| sector);
    assert_eq!(sector(0x4b2), None);
    let mut meanwhile = [None; 4];
    let is_put = while_put(Some(7), || {
        meanwhile = [sector(0x4b1), sector(0x4b2), sector(0x52d), tells(|| None).map(|(_, own)| own)];
        1_usize
    });
    assert_eq!((is_put, meanwhile), (1, [Some(7), Some(7), None, None]));
    assert_eq!(sector(0x4b2), None);
    while_put(None, || assert_eq!(sector(0x4b2), None)); // everybody's sector, or a script of one PC
    while_put(Some(7), || {
        while_put(Some(8), || assert_eq!(sector(0x4b1), Some(8)));
        assert_eq!(sector(0x4b1), Some(7)); // one put within the other
    });
}

/// THE FAULT, docks17-foot, steps 2,043 to 2,060: a pilot who was sent off was still in his cockpit on one PC and out in the dock
/// on the other. Until something is told of him he counts as where he was sent off from, on both.
#[test]
fn who_is_sent_off_counts_as_where_they_were() {
    let [pilot, other, cockpit, dock]: [u64; 4] = [0x11efd, 0x11eff, 0x11efc, 0x8ccaf];
    let leaves =
        |who: u64, parent: u64| leaves(who, 7, || Some(Person { parent, ..Person::NONE }), |_| false);
    assert_eq!(from(pilot, 7), None);
    leaves(pilot, cockpit);
    leaves(pilot, dock); // sent on: here he is elsewhere by now, on the other PC he is not
    leaves(other, 0); // in nothing
    assert_eq!([from(pilot, 7), from(pilot, 8), from(other, 7)], [Some(cockpit), None, None]);
    stands(pilot);
    assert_eq!(from(pilot, 7), None);
    leaves(pilot, dock);
    leaves(other, dock);
    ends(8);
    assert_eq!([from(pilot, 7), from(other, 7)], [Some(dock); 2]);
    ends(7);
    assert_eq!([from(pilot, 7), from(other, 7)], [None; 2]);
}

/// THE FAULT, stays2-0562, steps 823 to 860: the figure of player 2 was sent off before its sector's owner had told of anybody.
/// It was at the end of its way on one PC and elsewhere on the other, and a script asked both where it was. Until something is
/// told it counts as where it stood, as somebody who does not walk.
#[test]
fn who_is_sent_off_stands_where_they_stood() {
    let [figure, room]: [u64; 2] = [0x1d_48f6, 0xf_d3c5];
    let first = Person { state: 7, parent: room, place: [-2.94, -1.85, -5.07], turn: [16_000, 0] };
    let leaves = |now: Person| leaves(figure, 11, || Some(now), |_| false);
    assert!(stood(figure, 11).is_none());
    leaves(first);
    leaves(Person { place: [-1.48, -1.93, -2.03], ..first }); // sent on: each PC has them elsewhere by now
    let is_there = |own: Person| (own.state, own.parent, own.place, own.turn);
    assert_eq!(stood(figure, 11).map(is_there), Some((0, room, first.place, first.turn)));
    assert!(stood(figure, 12).is_none());
    stands(figure);
    assert!(stood(figure, 11).is_none());
}
