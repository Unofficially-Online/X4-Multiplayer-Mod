//! Tests of the look at the ships of a sector that was handed over and is not open yet.
extern crate std;
use std::{vec, vec::Vec};

use x4::Cell;

use super::equal::{
    Do, GROUPS, MOST, MOST_FLYING, Made, THING, ZONE, are_named, at_once, begins_anew, compare, group_of,
    groups, helps, is_aged, is_elsewhere, is_first, is_impatient, is_mark, is_new, is_of_things, is_unread,
    lays, mark_in_flight, mark_of, next, next_beside, next_of_each, numbers, only_drifts, picked, readings,
    step_of, unlike, write,
};
use super::{adrift, pieces, records};

/// The number `sum` of the ship or the group `of`.
fn made(of: u64, sum: u32) -> Made {
    Made { of, sum, parts: u64::from(sum) << 1 }
}

/// What two PCs have otherwise.
fn apart(own: &[Made], its: &[Made]) -> Vec<(u64, u64)> {
    let mut found = Vec::new();
    compare(own.iter().copied(), its.iter().copied(), |of, parts| found.push((of, parts)));
    found
}

/// Every PC puts a ship into the same group, and a sector has as many as its ships' objects take steps, at most a word's bits.
#[test]
fn ships_have_their_group() {
    assert_eq!([0, 1, 128, 129, 6_000, 22_437].map(groups), [1, 1, 1, 2, 47, GROUPS]);
    assert_eq!(group_of(77, 0), 0);
    let mut of_group = vec![0; 24];
    (0..2_400).for_each(|key| of_group[group_of(0x8000_0000_0000 + key, 24) as usize] += 1);
    assert!(of_group.iter().all(|&ships| (50..160).contains(&ships)), "{of_group:?}");
}

/// THE FAULT, turns309-0584: a look had no word for where a player's suit was. Where things are is the second part, and what one PC
/// has alone is nowhere on the other.
#[test]
fn a_ship_that_is_elsewhere_says_so() {
    assert_eq!([0, 0b01 << 2, 0b10 << 2, 0b11 << 2].map(is_elsewhere), [false, true, true, true]);
    assert!(![0b11, 0b11 << 4, u64::MAX].iter().any(|&parts| is_elsewhere(parts)));
}

/// A step in play has two readings, and up to eight while many sectors stand for somebody who joins.
#[test]
fn many_are_read_faster() {
    assert_eq!([0, 1, 3, 4, 12, 24, 64].map(|own| at_once(own, false)), [2, 2, 2, 3, 5, 8, 8]);
    assert_eq!([1, 4, 64].map(|own| at_once(own, true)), [10, 11, 14], "somebody waits to come into one");
}

/// Every PC knows from the marks alone whether all have the same: nobody is waited for who does not play, and who has another
/// mark than the owner tells his list.
#[test]
fn all_marks_are_the_same() {
    let marks = |own: [u64; 4]| {
        let mut all = [0; 8];
        all[..4].copy_from_slice(&own);
        all
    };
    assert_eq!(unlike(&marks([7, 7, 7, 0]), 0b0111, 2), Some(0));
    assert_eq!(unlike(&marks([7, 0, 7, 0]), 0b0111, 1), None, "the second has not told");
    assert_eq!(unlike(&marks([7, 0, 7, 0]), 0b0101, 1), Some(0), "he has left");
    assert_eq!(unlike(&marks([7, 0, 7, 7]), 0b1111, 2), None, "the owner has not told");
    assert_eq!(unlike(&marks([7, 9, 7, 9]), 0b1111, 1), Some(0b1010));
    assert_eq!(unlike(&marks([7, 9, 7, 9]), 0b1111, 2), Some(0b0101), "the owner's is what counts");
}

/// A mark waits for no piece; a list does, one without any numbers, too.
#[test]
fn a_mark_is_no_list() {
    let mut numbers = [0; records::NUMBERS];
    assert!(!is_mark(&numbers));
    numbers[pieces::MORE] = 1;
    assert!(is_mark(&numbers) && pieces::is_held(records::EQUAL, &numbers));
}

/// What the others tell of a sector goes as soon as every PC has its piece, whatever else waits; of one sector in its order.
#[test]
fn what_waits_for_its_piece_holds_up_its_own_sector_only() {
    let told = |sector: u64, piece: u64| {
        let mut numbers = [0; records::NUMBERS];
        [numbers[0], numbers[pieces::KEY]] = [piece, sector];
        numbers
    };
    let all = [told(7, 1), told(7, 2), told(8, 3), told(7, 4)];
    let next = |held: &[u64]| next_beside(all.iter().copied(), |own| held.contains(&own[0]));
    assert_eq!(next(&[1, 2, 3, 4]), Some(0));
    assert_eq!(next(&[2, 4]), None, "the first of its sector is on its way");
    assert_eq!(next(&[2, 3]), Some(2));
    assert_eq!(next(&[]), None);
}

/// The mark is another one when a number, what it is of or its parts are, and one for nothing is a mark, too.
#[test]
fn a_mark_is_of_the_whole_list() {
    let all = [made(1, 10), made(3, 30)];
    let of = |all: &[Made]| mark_of(all.iter().copied());
    assert_eq!(of(&all), of(&all));
    let others = [
        [made(1, 10), made(3, 31)],
        [made(1, 10), made(4, 30)],
        [all[1], all[0]],
        [all[0], Made { parts: 0, ..all[1] }],
    ];
    assert!(others.iter().all(|other| of(other) != of(&all)));
    assert!(of(&[]) != 0 && of(&all[..1]) != of(&all));
}

/// A list comes out as it went in, and one that is cut short has the whole numbers before the cut.
#[test]
fn a_list_goes_to_another_pc() {
    let all = [made(5, 7), made(u64::MAX, u32::MAX)];
    let mut room = [0; 41];
    assert_eq!(write(&mut room, all.into_iter()), Some(40));
    assert_eq!(numbers(&room[..40]).collect::<Vec<_>>(), all);
    assert_eq!(numbers(&room[..39]).collect::<Vec<_>>(), all[..1]);
    assert_eq!(write(&mut room[..39], all.into_iter()), None);
    assert_eq!(numbers(&[]).count(), 0);
}

/// What only one PC has is otherwise in all parts, wherever it stands; what one could not read is not otherwise.
#[test]
fn lists_are_compared() {
    let own = [made(1, 10), made(3, 30), made(5, 50), made(7, 0)];
    assert_eq!(apart(&own, &own), []);
    assert_eq!(apart(&own, &[made(1, 10), made(3, 31), made(5, 50), made(7, 70)]), [(3, 60 ^ 62)]);
    let its = [made(0, 1), made(1, 10), made(5, 50), made(7, 70), made(9, 90)];
    assert_eq!(apart(&own, &its), [(0, u64::MAX), (3, u64::MAX), (9, u64::MAX)]);
    assert_eq!(apart(&[], &own[..1]), [(1, u64::MAX)]);
    assert_eq!(apart(&own[..1], &[]), [(1, u64::MAX)]);
    let [zone, thing] = [(2, ZONE), (4, THING)].map(|(of, parts)| Made { of, sum: 1, parts });
    assert_eq!(apart(&[own[0], zone], &[own[0], thing]), [(2, ZONE), (4, THING)]);
    assert_eq!(apart(&[own[0], zone], &[own[0], zone]), []);
}

/// On a battlefield a look goes through as many things as there is room for, and each PC through the same groups: the owner
/// names them.
#[test]
fn a_look_has_room_for_its_things() {
    let ships = (0..3).map(|of| made(of, 900));
    let things = |each: u64| (0..64).map(move |of| Made { of: 64 + of, sum: 1, parts: each });
    let picks = |apart: u64, each: u64| picked(apart, ships.clone().chain(things(each)));
    assert_eq!(picks(0, 10), 0, "only ships are otherwise");
    assert_eq!(picks(1 << 63 | 0b101, 10), 1 << 63 | 0b101);
    assert_eq!(picks(u64::MAX, 200), 0b1_1111, "1,000 of 12,800");
    assert_eq!(picks(u64::MAX << 40, 200), 0b1_1111 << 40);
    assert_eq!(picks(0b110, 5_000), 0b010, "one in any case");
    // where each ship has a number of its own it stands among those of the things
    let with_ships = things(10).chain([Made { of: 0x6_1185, sum: 7, parts: 1 << 40 }]);
    assert_eq!(picked(1 << 5 | 1 << 6, with_ships), 1 << 5 | 1 << 6);
    assert_eq!([3, 63, 64, 127, 128, 0x6_1185].map(is_of_things), [false, false, true, true, false, false]);
}

/// A look at all has named what one PC alone has: the whole turn comes at once, as behind a closer look. Behind that turn it comes once
/// more for what may come with it. Where nothing helps any longer the sector does not open on the names alone, for the record of
/// a thing may be on its way: the closer look some steps later goes through its group, as it always did.
#[test]
fn what_is_named_needs_no_closer_look() {
    assert!(are_named(12, false, [false, false]), "no turn yet");
    assert!(are_named(12, false, [true, true]), "one of them comes with another turn");
    assert!(!are_named(12, false, [false, true]), "nothing helps: a closer look first");
    assert!(!are_named(12, true, [true, false]), "another PC has more than could be named");
    assert!(!are_named(0, false, [false, false]));
    let next = |told, round, ships| next([0b10, told], round, true, [ships, 12, 0], [false, true, round > 1]);
    assert_eq!(next(0, 1, 0), Do::Nothing, "not all have told");
    assert_eq!([next(0b10, 1, 0), next(0b10, 2, 3)], [Do::Whole; 2]);
}

/// The owner waits for all, looks closer, puts what is otherwise, or has the sector told whole once, and opens it in the end.
#[test]
fn the_owner_goes_on() {
    let all = [0b110, 0b110];
    let none = [false; 3];
    // it had its turn, and nothing may have another one
    let had = [true, false, true];
    assert_eq!(next([0b110, 0b010], 1, false, [3, 0, 0], none), Do::Nothing);
    assert_eq!(
        next([0b010, 0b110], 1, false, [0; 3], none),
        Do::Open(true),
        "one who left is not waited for"
    );
    assert_eq!(next(all, 1, false, [1, 0, 0], none), Do::Closer);
    assert_eq!(next(all, 3, false, [1, 0, 0], had), Do::Closer);
    assert_eq!(next(all, 1, true, [0; 3], none), Do::Open(true));
    assert_eq!([1, MOST].map(|apart| next(all, 1, true, [apart, 0, 0], none)), [Do::Put; 2]);
    assert_eq!([none, had].map(|how| next(all, 2, true, [1, 0, 0], how)), [Do::Whole, Do::Put]);
    assert_eq!(
        [none, had].map(|how| next(all, 2, true, [MOST + 1, 0, 0], how)),
        [Do::Whole, Do::Open(false)]
    );
    assert_eq!([1, MOST + 1].map(|apart| next(all, 4, true, [apart, 0, 0], none)), [Do::Open(false); 2]);
    // a zone only one PC has: no ship to put, a whole turn tells it
    assert_eq!([[0, 1, 0], [3, 1, 0]].map(|apart| next(all, 1, true, apart, none)), [Do::Whole; 2]);
    assert_eq!(
        [[0, 1, 0], [3, 1, 0]].map(|apart| next(all, 2, true, apart, had)),
        [Do::Open(false), Do::Put]
    );
    // a thing one PC alone has, that ends behind its second look: another turn though it had one, but not without end
    assert_eq!(
        [2, 3].map(|round| next(all, round, true, [0, 1, 0], [false, false, true])),
        [Do::Whole, Do::Open(false)]
    );
}

/// A ship that was not put before is put in a later round, too, and the sector has its turn more behind that. THE FAULT: hl20-loop,
/// 7,548: another ship than the three of the first round was otherwise behind their put, in what is ordered and done there alone. The
/// turn more took 172 steps and does not tell that, and the sector opened with it.
#[test]
fn who_was_not_put_before_is_put() {
    // none had its turn yet
    let by = |round: u32, apart: [usize; 3]| next([0b110, 0b110], round, true, apart, [false; 3]);
    assert_eq!([by(2, [1, 0, 1]), by(2, [1, 0, 0])], [Do::Put, Do::Whole]);
    assert_eq!(by(2, [MOST + 1, 0, 1]), Do::Whole, "more than are put one by one");
    assert_eq!(by(3, [1, 0, 0]), Do::Whole, "the turn more comes behind the second put");
    // one that was put before needs the turn, another one a put: the third round is the last one the turn can come in
    assert_eq!([2, 3].map(|round| by(round, [2, 0, 1])), [Do::Put, Do::Whole]);
    assert_eq!([3, 4].map(|round| by(round, [2, 0, 2])), [Do::Put, Do::Open(false)]);
    // what one PC alone has can show itself behind two puts
    assert_eq!([3, 4].map(|round| by(round, [1, 1, 1])), [Do::Whole, Do::Open(false)]);

    let anew = [0x83aa0, 0x83bc7, 0x92117].map(Cell::new);
    let [people, flight] = [0xc0_0000_0000, 0x1000];
    assert!(helps(&anew, 0x9b9cd, people) && helps(&anew, 0x9b9cd, flight));
    assert!(helps(&anew, 0x83bc7, people) && !helps(&anew, 0x83bc7, flight));
    assert!(!helps(&anew, 0x83bc7, people | flight));
    assert!(helps(&[], 0x83bc7, flight));
}

/// In a sector that flies whatever is otherwise is put, in more rounds, and it has a whole turn for what one PC has alone only.
#[test]
fn in_flight_all_is_put() {
    let by = |round: u32, [apart, lone]: [usize; 2], is_whole: bool| {
        next([0b110, 0b110], round, true, [apart, lone, 0], [is_whole, true, is_whole])
    };
    assert_eq!([1, 2, 7].map(|round| by(round, [MOST_FLYING + 1, 0], false)), [Do::Put; 3]);
    assert_eq!(by(8, [1, 0], false), Do::Open(false));
    assert_eq!([false, true].map(|is_whole| by(2, [5, 1], is_whole)), [Do::Whole, Do::Put]);
    assert_eq!([false, true].map(|is_whole| by(2, [0, 1], is_whole)), [Do::Whole, Do::Open(false)]);
    assert_eq!(by(3, [0; 2], false), Do::Open(true));
}

/// Who puts ships into a sector that flies waits for the look behind them as long as for the first; nobody has to wait longer
/// for one that stands.
#[test]
fn a_round_in_flight_gives_new_patience() {
    // jump-88-fly: handed over in step 1,851, the second round put ships at 2,780, and at 3,080 the third look was not in yet
    let [handed_over, put, now] = [1_851, 2_780, 3_080];
    assert!(is_impatient(now, handed_over, true));
    assert!(!is_impatient(now, begins_anew(put, handed_over, true), true));
    assert!(is_impatient(put + 1_201, begins_anew(put, handed_over, true), true));
    assert_eq!(begins_anew(put, handed_over, false), handed_over);
    assert_eq!([400, 401].map(|steps| is_impatient(steps, 0, false)), [false, true]);
}

/// A closer look reads each ship in one of its steps, whatever other ships there are, and spreads them over all steps.
#[test]
fn a_ship_is_read_in_the_step_of_its_key() {
    for of in [1, 2, 9] {
        let mut read = vec![0u32; of as usize];
        (1..=900u64).for_each(|key| read[step_of(key, of) as usize] += 1);
        assert!(read.iter().all(|&count| count > 900 / of / 2 && count < 900 * 2 / of + 1), "{read:?}");
    }
}

/// A look at all of a sector that flies has each ship's own number in one of its readings: so a ship nobody has put is found
/// otherwise without a closer look, too.
#[test]
fn every_look_in_flight_has_each_ship_by_itself() {
    let all = readings(3_000, 400);
    assert_eq!(all, 83);
    let mut read = vec![0u32; all as usize];
    (1..=900u64).for_each(|key| read[step_of(key, all) as usize] += 1);
    assert_eq!(read.iter().sum::<u32>(), 900);
    let [by_its_way, put] = [0x86a07, 0x92dab];
    let odd = apart(&[made(by_its_way, 7), made(put, 8)], &[made(by_its_way, 9), made(put, 8)]);
    assert_eq!(odd.iter().map(|own| own.0).collect::<Vec<_>>(), [by_its_way]);
    assert_eq!(next_of_each([2, 2], 2, [odd.len(), 0], [false; 2]), Do::Put);
}

/// The readings of a look in flight have about the same to do, whether a sector has many small ships or a few big ones: ten of them
/// are a step's, and that is to stay under 15 ms.
#[test]
fn a_reading_in_flight_has_as_much_to_do_in_every_sector() {
    for [objects, ships] in [[2_250, 701], [2_250, 10], [12_000, 40], [400, 380]] {
        let all = readings(objects, ships);
        let own = (objects * 13 + ships * 110) / all;
        assert!((900..=1_000).contains(&own), "{objects} in {ships}: {all} readings of {own} us");
    }
    assert_eq!(
        [readings(0, 0), readings(7, 1), readings(u32::MAX, u32::MAX)],
        [1, 1, u32::MAX.div_ceil(1_000)]
    );
}

/// Who came in behind the list of a look is read once: not if the list has the ship, and not again for a second player in it.
#[test]
fn who_came_behind_the_list_is_read_once() {
    let listed = [(0x92dab, 7), (0xbfba5, 8)].map(Cell::new);
    let came = [0u64; 8].map(Cell::new);
    let is_read = |key: u64| {
        let own = is_new(&listed, &came, key);
        if own {
            came.iter().find(|own| own.get() == 0).expect("room for every player").set(key);
        }
        own
    };
    assert_eq!([0x92dab, 0x103591, 0x103591, 0xbfba5, 0x1].map(is_read), [false, true, false, false, true]);
    assert_eq!(came.iter().filter(|own| own.get() != 0).count(), 2);
    assert!(is_new(&[], &[], 0x92dab), "a list of no ships has none");
}

/// A ship that is otherwise still behind the first puts is laid into its dock anew, and there is a round left to see it alike.
#[test]
fn who_stays_otherwise_is_laid_anew() {
    assert_eq!([1, 2, 3].map(|round| lays(round, false)), [false, true, true]);
    assert_eq!([1, 3, 4, 7].map(|round| lays(round, true)), [false, false, true, true]);
    let all = [0b110, 0b110];
    assert_eq!(
        next_of_each(all, 5, [1, 0], [false; 2]),
        Do::Put,
        "a round is left behind the first that lays"
    );
    let lain = [const { Cell::new(0) }; 2];
    assert_eq!([7, 7, 9, 7, 9, 11].map(|key| is_first(&lain, key)), [true, false, true, false, false, false]);
}

/// In a sector that flies one look says which ships to put: nobody looks closer but for other things, and the marks open it.
#[test]
fn one_look_is_a_round_in_flight() {
    let all = [0b110, 0b110];
    assert_eq!(next_of_each([0b110, 0b010], 1, [3, 0], [true; 2]), Do::Nothing, "one has not told his list");
    assert_eq!([1, 7].map(|round| next_of_each(all, round, [3, 0], [false; 2])), [Do::Put; 2]);
    assert_eq!(next_of_each(all, 8, [3, 0], [false; 2]), Do::Open(false));
    assert_eq!([[0, 1], [3, 1]].map(|apart| next_of_each(all, 1, apart, [false; 2])), [Do::Closer; 2]);
    assert_eq!(
        next_of_each(all, 1, [0; 2], [false; 2]),
        Do::Nothing,
        "a mark is still to come, and opens it"
    );
    assert_eq!(
        next_of_each(all, 1, [0; 2], [true, false]),
        Do::Open(true),
        "what one could not read is not otherwise"
    );
    assert_eq!(next_of_each([0, 0], 1, [0; 2], [true, false]), Do::Open(true), "the others have left");
}

/// What drifts is in every look now, and holds a sector no longer than when it was in two: with a ship that is otherwise it goes
/// on, alone it is over behind its rounds and opens it like one that is alike, and what one PC alone has is looked at closely.
#[test]
fn what_drifts_holds_a_sector_for_its_rounds_alone() {
    const SECTOR: u64 = 0x128ed4;
    let all = [0b10, 0b10];
    let mut held = 0;
    let rounds = [(); 8].map(|()| {
        let own = next_of_each(all, 1 + held, [1, 0], [false, held >= adrift::ROUNDS]);
        held += u32::from(own == Do::Put);
        own
    });
    assert_eq!(
        rounds[..3],
        [Do::Put, Do::Put, Do::Open(true)],
        "nothing but that is otherwise in every round"
    );
    assert_eq!(next_of_each(all, 7, [2, 0], [false; 2]), Do::Put, "a ship is, too");
    assert_eq!(next_of_each(all, 8, [2, 0], [false; 2]), Do::Open(false), "and that is said");
    assert_eq!(next_of_each(all, 3, [1, 1], [false, true]), Do::Closer);
    assert_eq!(
        next_of_each([0b110, 0b010], 3, [1, 0], [false, true]),
        Do::Nothing,
        "one has not told his list"
    );
    let odd = [SECTOR, 0x12bc9f].map(Cell::new);
    assert_eq!([0, 1, 2].map(|count| only_drifts(&odd, count, SECTOR)), [false, true, false]);
    assert!(!only_drifts(&odd[1..], 1, SECTOR), "a ship alone holds it for all its rounds");
    let guns = [!0x92dabu64].map(Cell::new);
    assert!(!only_drifts(&guns, 1, SECTOR), "and so do the guns of a station");
}

/// The last mark of a look at a sector that flies comes long after its last reading: it opens nothing, all look anew. Where
/// that goes on it opens all the same, before its owner's patience ends.
#[test]
fn an_old_look_opens_nothing() {
    // loop3-0552f: read in 2,177, and the last mark came in 2,618; the oldest of 20 others was 21 steps old with its readings
    assert!(is_aged(2_618 - 2_177, 0) && !is_aged(21, 0));
    assert_eq!([60, 61].map(|steps| is_aged(steps, 0)), [false, true]);
    assert_eq!([120, 121].map(|steps| is_aged(steps, 1)), [false, true]);
    // Marks that are always 290 steps on their way: the fourth look opens it, before its owner's patience is over.
    let looks = (0..).take_while(|&before| is_aged(290, before)).count() as u64;
    assert_eq!(looks, 3);
    assert!(!is_impatient((looks + 1) * 290, 0, true));
    assert!(is_aged(u64::MAX, u32::MAX) && !is_aged(0, u32::MAX));
}

/// The mark of a look in flight says when its last reading was: the same numbers of another step are another mark.
#[test]
fn a_mark_in_flight_has_its_step() {
    let mark = mark_of([made(5, 7), made(9, 3)].into_iter());
    assert_eq!(mark_in_flight(mark, 2_177), mark_in_flight(mark, 2_177));
    assert_ne!(mark_in_flight(mark, 2_177), mark_in_flight(mark, 2_178));
    assert_ne!(mark_in_flight(mark, 2_177), mark_in_flight(mark + 1, 2_177));
    assert!((0..1_000).all(|ready| mark_in_flight(mark, ready) != 0));
}

/// Two PCs with the same mark find the same players unread, whatever the lists were that they made it from: the mark is made of the
/// numbers they are asked of. s3-0553h-12-ring3: 171350 and 17139f came in behind the last reading.
#[test]
fn who_came_behind_a_look_is_unread() {
    let read = [made(0x95714, 7), made(0x9188f, 3)];
    let own = read.map(Cell::new);
    assert_eq!([0x171350, 0x17139f, 0x95714].map(|key| is_unread(&own, key)), [true, true, false]);
    let with_one = [read[0], read[1], made(0x171350, 5)];
    assert_ne!(mark_of(read.into_iter()), mark_of(with_one.into_iter()), "one PC read them, another did not");
    assert!(!is_unread(&with_one.map(Cell::new), 0x171350));
    assert!(is_unread(&[], 0x171350));
}
