//! The trade door's own parts, without X4.
use x4::Address;

use super::deal::{
    AT_START, NOT_BOOKED, Source, Terms, Trade, WRECK, is_under_way, sector_in, sum, told_time,
};
use super::pairs::{MADE, Pairs, name_of};
use super::{
    ANSWERS, ANSWERS_AT, BUYER_AT, BY_DRONES, Count, KINDS, Look, NAMES, QUESTIONS, Question, RENEWS, apart,
    halves, how_told, is_docked, marks_of, seen, sites, source_of,
};
use crate::perf::sector_owner::dock_lets_go;
use crate::perf::sector_owner::key_aboard;
use crate::perf::sector_owner::passing::names_at;

/// A trade is found by its name and by its number; one that is over is found by neither, and the others still are.
#[test]
fn a_trade_has_a_name_and_a_number() {
    let pairs = Pairs::<4>::new();
    for i in 1..=3 {
        assert!(pairs.add(MADE | i, 100 + i, |_| true));
    }
    assert_eq!((pairs.number(MADE | 2), pairs.name(103)), (Some(102), Some(MADE | 3)));
    pairs.remove(101);
    assert_eq!((pairs.count(), pairs.number(MADE | 1), pairs.name(101)), (2, None, None));
    assert_eq!((pairs.number(MADE | 3), pairs.name(102)), (Some(103), Some(MADE | 2)));
    pairs.clear();
    assert_eq!((pairs.count(), pairs.name(102)), (0, None));
}

/// X4's log has what was mined under the owner's time; a time that can not be is now.
#[test]
fn what_was_mined_has_its_owners_time() {
    for at in [4678.62, 4678.92, 4618.92] {
        assert_eq!(told_time(at, 4678.92), at);
    }
    for at in [4678.95, 4600.0, 0.0, f64::NAN, f64::INFINITY] {
        assert_eq!(told_time(at, 4678.92), 4678.92);
    }
}

/// Deals whose goods drones carry are ended in the same order on every PC, whatever order X4 keeps their drones in, and each once.
#[test]
fn deals_with_drones_have_one_order() {
    let mut rooms = [[[0; 2]; 3]; 2];
    let all = [[[9, 1], [4, 2], [7, 3], [4, 2]], [[7, 3], [4, 2], [9, 1], [9, 1]]];
    let ends = [0, 1].map(|pc| super::freights::in_order(all[pc].into_iter(), &mut rooms[pc]));
    assert_eq!((ends, rooms[0]), ([(3, 0); 2], [[4, 2], [7, 3], [9, 1]]));
    assert_eq!(rooms[0], rooms[1]);
    let more = (1..=5).map(|own| [own, own]);
    assert_eq!(super::freights::in_order(more, &mut rooms[0]), (3, 2));
}

/// What a ship took aboard is told by its ship and its ware, with how much went in and when, and keeps its order among all
/// that is about the same ship.
#[test]
fn a_load_is_told_by_its_ship() {
    let numbers = super::stowed::numbers(7, 9, 487, 4678.62);
    assert_eq!(numbers, [7, 9, 487, 4678.62f64.to_bits(), 0, 0, 0, 0]);
    assert_eq!(names_at(super::STOWED), Some(0b1));
    assert!((KINDS[0]..=KINDS[1]).contains(&super::STOWED));
}

/// What a refit gave back goes by the same kind of record, and says that its owner has not put it in either: then the yard's goods are
/// moved by the record, where a load its ship had at once is not.
#[test]
fn what_a_refit_gives_back_is_put_in_by_all() {
    let [load, back] =
        [super::stowed::numbers(7, 9, 1871, 1810.3), super::refits::numbers(7, 9, 1871, 1810.3)];
    assert_eq!(back[..4], load[..4]);
    assert!(super::refits::is_its(&back) && !super::refits::is_its(&load));
    assert_eq!(super::holders(super::STOWED, &back), [7, 0, 0, 0]);
    assert_eq!(super::holders(super::STOWED, &load), [0; 4]);
}

/// A field says itself which sector it is of, and what is no sector is none.
#[test]
fn a_field_has_its_sector() {
    let table = 0x7000usize;
    let [sector, other] = [[table; 2], [table + 8; 2]];
    let at = |own: &[usize]| Address::new(own.as_ptr().expose_provenance());
    let mut field = [0usize; 20];
    assert_eq!(sector_in(at(&field), Address::new(table)), None);
    field[7] = at(&other).value();
    assert_eq!(sector_in(at(&field), Address::new(table)), None);
    field[7] = at(&sector).value();
    assert_eq!(sector_in(at(&field), Address::new(table)), Some(at(&sector)));
}

/// A deal is under way when a side has its number in its list, wherever it stands there.
#[test]
fn a_side_lists_its_deals() {
    let at = |own: &[u64]| Address::new(own.as_ptr().expose_provenance());
    let list = [71u64, 72, 73];
    let mut side = [0u64; 0x970 / 8 + 1];
    assert!(!is_under_way(at(&side), 71), "no list");
    let first = at(&list).value() as u64;
    side[0x968 / 8..].copy_from_slice(&[first, first + 16]);
    assert_eq!([71, 72, 73, 0].map(|number| is_under_way(at(&side), number)), [true, true, false, false]);
}

/// A number X4 gives again belongs to the new trade alone.
#[test]
fn a_number_given_again_has_one_name() {
    let pairs = Pairs::<4>::new();
    assert!(pairs.add(MADE | 1, 7, |_| true) && pairs.add(MADE | 2, 7, |_| true));
    assert_eq!((pairs.count(), pairs.number(MADE | 1), pairs.name(7)), (1, None, Some(MADE | 2)));
}

/// Without room the trades that are over make some; when none is, the new one is refused and nothing is lost.
#[test]
fn trades_that_are_over_make_room() {
    let pairs = Pairs::<4>::new();
    for i in 1..=4 {
        assert!(pairs.add(MADE | i, i, |_| true));
    }
    assert!(!pairs.add(MADE | 5, 5, |_| true));
    assert_eq!((pairs.count(), pairs.name(1)), (4, Some(MADE | 1)));
    assert!(pairs.add(MADE | 5, 5, |number| number != 2 && number != 3));
    let kept = [1, 2, 3, 4, 5].map(|number| pairs.name(number).is_some());
    assert_eq!(kept, [true, false, false, true, true]);
}

/// Two PCs that make a trade with the same number of their own give it two names, and no name is a number.
#[test]
fn a_name_says_who_made_it() {
    let [one, two] = [1, 2].map(|slot| name_of(slot, 7, 0x5_0004_0001).expect("a name"));
    assert_ne!(name_of(1, 8, 0x5_0004_0001), Some(one), "somebody else had the slot in another round");
    assert_ne!(one, two);
    assert!([one, two].iter().all(|name| name & MADE != 0 && name & 0xff_ffff_ffff == 0x5_0004_0001));
    assert_eq!((name_of(1, 0, 1 << 40), name_of(0x80, 0, 1)), (None, None));
}

/// Two halves of a number stay what they were.
#[test]
fn halves_come_apart() {
    for both in [[0, 0], [1, u32::MAX], [u32::MAX, 1]] {
        assert_eq!(apart(halves(both[0], both[1])), both);
    }
}

/// A transfer's record has the marks of a wreck that is sold, whether offers are made anew, and whether drones do it, and none of
/// them says another.
#[test]
fn a_sold_wreck_is_told_with_its_marks() {
    assert_eq!((AT_START & (RENEWS | BY_DRONES), RENEWS & BY_DRONES), (0, 0));
    for (renews, flies) in [(false, false), (true, false), (false, true), (true, true)] {
        let how = how_told(WRECK | NOT_BOOKED, renews, flies);
        assert_eq!((how & AT_START, how & RENEWS != 0, how & BY_DRONES != 0), (WRECK, renews, flies));
        assert_eq!(how_told(NOT_BOOKED, renews, flies) & AT_START, 0);
    }
}

/// What X4 comes to in a transfer (0x40c072 to 0x40c275), written down from its code: `big` says of each of the two whether it is
/// an L or XL ship, `hears` what the answer to a question is. Also what the last answer says to us.
fn x4_comes_to(big: [bool; 2], hears: impl Fn(Question) -> bool) -> [Look; 2] {
    let asks = |question| (hears(question), seen(hears(question), question));
    if big == [false; 2] {
        let (is_docked, look) = asks(Question::Only);
        return [if is_docked { Look::Docked } else { Look::Neither }, look];
    }
    let (is_docked, look) = asks(Question::First);
    if is_docked || big == [true; 2] {
        return [if is_docked { Look::Docked } else { Look::Drones }, look];
    }
    let (can_fly, look) = asks(Question::Second);
    [if can_fly { Look::Drones } else { Look::Neither }, look]
}

/// THE FAULT: a deal X4 does by drones began everywhere as if the two were docked. What the owner's PC saw behind X4's questions,
/// and that every PC hears answers now by which X4 comes to the same, for each pair of ships.
#[test]
fn drones_are_sent_where_the_owner_sends_them() {
    let pairs = [[false, false], [false, true], [true, false], [true, true]];
    let all = [[false, false], [false, true], [true, true]];
    for (big, [stands, flies]) in pairs.iter().flat_map(|&big| all.map(|own| (big, own))) {
        let owner = |question| if question == Question::Second { flies } else { stands };
        let [came_to, look] = x4_comes_to(big, owner);
        if came_to == Look::Neither {
            continue; // X4 says no then, and nothing is told
        }
        assert_eq!(look, came_to, "{big:?} {stands} {flies}");
        let told = if look == Look::Drones { Look::Drones } else { Look::Docked }; // as `go_start` has it
        assert_eq!(x4_comes_to(big, |question| is_docked(told, question))[0], came_to, "{big:?}");
    }
}

/// THE FAULT: we stood at the first two places in X4's code, which are not its first and second question. Each place has its
/// question beside it, and `sites` stands there in the same order.
#[test]
fn each_question_has_its_place() {
    let places = [(0x40_c11b, Question::Only), (0x40_c1fb, Question::First), (0x40_c256, Question::Second)];
    assert_eq!(QUESTIONS, places);
    assert_eq!([0, 1, 2].map(|number| sites::CALLS[number].0), places.map(|(place, _)| place));
}

/// The amount is hidden behind a part of the ware's word, and nothing beside it changes when it is written.
#[test]
fn an_amount_is_written_as_x4_hides_it() {
    let mut words = [0x1111_2222_3333_4444u64; 15];
    words[5] = 0xfedc_ba98_f654_3210;
    let before = words;
    let trade = Trade::at(Address::new(words.as_mut_ptr().expose_provenance()));
    for amount in [0, 129, 225, i32::MAX as u32] {
        trade.set_amount(amount);
        assert_eq!(trade.amount(), amount);
    }
    trade.set_amount(129);
    for (at, (now, was)) in words.iter().zip(before).enumerate() {
        let expected = if at == 8 { was >> 32 << 32 | (0x7654_3210 ^ 129) } else { was };
        assert_eq!(*now, expected, "{at}");
    }
}

/// A station's list holds its trades' numbers, never their addresses: one X4 no longer knows is left out, the order of
/// the others does not matter, and whether the station sells or buys does.
#[test]
fn offers_are_found_by_their_numbers() {
    let offer = |parties: [u64; 2], price: u64| Terms {
        parties,
        ware: 5,
        price,
        amount: 10,
        desired: 20,
        marks: 0,
        source: Source::Production,
    };
    let of = |numbers: &[u64], parties: [u64; 2]| {
        let ends = numbers.as_ptr_range();
        let list = [ends.start as usize, ends.end as usize, ends.end as usize];
        sum(Address::new(list.as_ptr() as usize), |number| (number != 0x4db4).then(|| offer(parties, number)))
    };
    let sells = of(&[0x8_4db5, 0x4db4, 7], [9, 0]);
    assert_eq!((sells.0, sells), (2, of(&[7, 0x8_4db5], [9, 0])));
    assert_ne!(sells, of(&[7, 0x8_4db5], [0, 9]));
    assert_ne!(sells, of(&[7, 0x8_4db6], [9, 0]));
    assert_eq!(sum(Address::NULL, |_| Some(offer([9, 0], 1))), (0, 0));
}

/// Where a ware comes from travels with the marks and changes none of them, nor X4's yes and no beside them.
#[test]
fn the_source_travels_with_the_marks() {
    let beside = ((1 << ANSWERS) - 1) << ANSWERS_AT | 1 << BUYER_AT;
    for (source, told) in [
        (Source::Unsaid, Source::Unsaid),
        (Source::Production, Source::Production),
        (Source::Other, Source::Unsaid),
    ] {
        let terms =
            Terms { parties: [1, 0], ware: 2, price: 3, amount: 4, desired: 5, marks: u32::MAX, source };
        let marks = marks_of(&terms);
        assert_eq!((marks & beside, marks as u32), (0, u32::MAX));
        assert_eq!((source_of(marks), source_of(marks | beside)), (told, told));
    }
}

/// The row's names, by hand: a counter in the wrong place would say another thing.
#[test]
fn the_row_names_its_counters() {
    assert_eq!(KINDS, [1, 31]);
    assert_eq!(NAMES[Count::Strangers as usize], "sown_td_strangers");
    assert_eq!(NAMES[Count::Drones as usize], "sown_td_drones");
    assert_eq!(NAMES[Count::Lost as usize], "sown_td_lost");
}

/// X4's teleport is taken over behind the undock key alone: the map's, the scripts' and the suit's stay X4's.
#[test]
fn only_the_key_takes_the_way_aboard_over() {
    let ours = || sites::CALLS.iter().filter(|call| call.1 == key_aboard::GO);
    assert_eq!(ours().count(), 1);
    assert!(ours().all(|call| call.0 == 0x71_b609));
}

/// A dock lets go in its step and as it ceases to be active, both times the ship's distance asks for the dock's place it is
/// ours, and it is counted where its ship is gone. The other callers of these three stay X4's.
#[test]
fn a_dock_that_waits_for_its_ship_is_asked_at_five_places() {
    let of = |called: u32| sites::CALLS.iter().filter(move |own| own.1 == called).map(|own| own.0);
    assert!(of(dock_lets_go::GIVE).eq([0x53_4595, 0x53_48e3]));
    assert!(of(dock_lets_go::PLACE).eq([0x54_436f, 0x54_44a7]));
    assert!(of(dock_lets_go::READY).eq([0x53_451c]));
}
