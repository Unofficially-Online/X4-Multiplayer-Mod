//! What is told of a ship's ties, who is remembered, and ties of ours as X4 walks them.
extern crate std;
use std::vec;
use std::vec::Vec;

use x4::Address;
use x4::data::component;

use super::takers::{
    Has, How, MOST, Named, Pairs, Ships, covers, drones_at, lay, may_go, most_of, set_most, tied_to, walk,
};

/// A record says all a ship has, each thing once and how.
#[test]
fn a_record_says_what_a_ship_has() {
    let mut own = Has::NOTHING;
    assert!(own.add(0xabc, How::Claims) && own.add(0xdef, How::Tows) && own.add(0xabc, How::Claims));
    assert!(own.add(0, How::Cuts));
    let numbers = own.numbers(77, 5_178);
    assert_eq!(numbers, [77, 0xabc, 0xdef, 0, 0, 0b0110, 0, 5_178]);
    assert_eq!(Has::of(&numbers), (77, own));
    assert!(own.has(0xabc, How::Claims) && !own.has(0xabc, How::Tows) && !own.has(0, How::Claims));
    assert_eq!((own.first(How::Tows), own.first(How::Cuts)), (Some(0xdef), None));
    // The same thing claimed and on the rope is two ties, and there is room for so many.
    assert!(own.add(0xdef, How::Claims) && own.add(9, How::Cuts) && !own.add(10, How::Claims));
    assert_eq!(Has::of(&own.numbers(1, 2)).1, own);
    assert_eq!(Has::of(&Has::NOTHING.numbers(1, 2)).1, Has::NOTHING);
    assert_eq!(MOST, 4);
}

/// A step begins on X4's main thread, where the line of records keeps nothing; and it has places left for what can not wait.
/// Who is not told then stands as one nobody knows of, so that the next look tells it, whatever it has.
#[test]
fn what_can_not_go_is_told_later() {
    assert!(may_go(true, 4_096) && may_go(true, 257));
    assert!(!may_go(false, 4_096) && !may_go(true, 256) && !may_go(true, 0));
    let sent = Ships::<Option<Has>, 2>::new();
    let mut own = Has::NOTHING;
    assert!(own.add(0xabc, How::Claims));
    assert!(sent.put(7, may_go(false, 4_096).then_some(own)));
    assert_eq!(
        (sent.of(7), sent.at(0)),
        (Some(None), Some(7)),
        "it is looked at again, and is not what was told"
    );
    assert!(sent.put(7, may_go(true, 4_096).then_some(own)));
    assert_eq!(sent.of(7), Some(Some(own)));
}

/// The beginning of a step tells no record: `records::tell` would refuse it there, always.
#[test]
fn no_look_at_the_beginning_of_a_step() {
    let begin = include_str!("../mod.rs");
    assert!(!begin.contains("takers::"), "takers::look belongs where the message is made");
    assert!(include_str!("records.rs").contains("    takers::look();"));
}

/// The scrap goes with the rest, however much there is; none of a ware, or some of no ware, is none.
#[test]
fn a_record_says_the_scrap() {
    let mut own = Has::NOTHING.with((0xfeed_beef_0bad_cafe, u32::MAX));
    assert!(own.add(0xabc, How::Cuts) && own.add(0xabc, How::Claims));
    assert_eq!(Has::of(&own.numbers(7, 9)), (7, own));
    assert_eq!((own.scrap(), own.first(How::Cuts)), ((0xfeed_beef_0bad_cafe, u32::MAX), Some(0xabc)));
    assert_ne!(own, own.with((0, 0)));
    assert!([(0, 5), (5, 0), (0, 0)].iter().all(|&none| Has::NOTHING.with(none) == Has::NOTHING));
}

/// THE FAULT: a rock every PC had made held another number of its ware on each when it was mined away, and X4's script throws for
/// Kha'ak by that number. The told one is put where X4 keeps it, and the other wares stay as they are.
#[test]
fn a_list_of_wares_holds_what_is_told() {
    let mut own = [0_u64; 6];
    let from = own.as_ptr().expose_provenance();
    let words = |at: usize, ware: u64, much: u32| {
        let word = ware ^ (from + at * 16) as u64;
        [word, u64::from(word as u32 & 0x7fff_ffff ^ much)]
    };
    let [few, many] = [words(0, 0x1_4000_1000, 25), words(1, 0x1_4000_2000, 300)];
    own = [few[0], few[1], many[0], many[1], 2, 2];
    let list = Address::new(from);
    assert!(!set_most(list, 300) && set_most(list, 0x6977));
    assert_eq!(most_of(list), (Address::new(0x1_4000_2000), 0x6977));
    assert_eq!(list.load_plain::<[u64; 2]>(), few);
    assert!(set_most(list, 0));
    assert_eq!(most_of(list), (Address::NULL, 0));
    assert!(!set_most(list, 7), "there is no ware to put it to");
}

/// A list as X4 keeps it, in itself or elsewhere: the ware of which there is most, the first of two that are alike.
#[test]
fn the_most_of_a_list_of_wares() {
    let at = |list: &[u64]| core::ptr::from_ref(list).cast::<u64>().expose_provenance() as u64;
    let fill = |list: &mut [u64], wares: &[(u64, u32)]| {
        let from = at(list);
        for (i, &(ware, much)) in wares.iter().enumerate() {
            let word = ware ^ (from + i as u64 * 16);
            list[i * 2] = word;
            list[i * 2 + 1] = 0xdddd_0000_0000_0000 | u64::from(word as u32 & 0x7fff_ffff ^ much);
        }
    };
    let most = |list: &[u64]| {
        let (ware, much) = most_of(Address::new(at(list) as usize));
        (ware.value(), much)
    };
    let mut own = [0u64; 6];
    [own[4], own[5]] = [2, 0];
    assert_eq!(most(&own), (0, 0));
    fill(&mut own, &[(0x1_4000_1000, 25), (0x1_4000_2000, 300)]);
    own[5] = 1;
    assert_eq!(most(&own), (0x1_4000_1000, 25));
    own[5] = 2;
    assert_eq!(most(&own), (0x1_4000_2000, 300));
    let mut far = [0u64; 6];
    fill(&mut far, &[(0x1_4000_1000, 0), (0x1_4000_2000, 7), (0x1_4000_3000, 7)]);
    assert_eq!(most(&[at(&far), 0, 0, 0, 3, 3]), (0x1_4000_2000, 7));
    assert_eq!(most(&[0, 0, 0, 0, 3, 3]), (0, 0));
}

/// A ship is known until it is taken out, whatever comes before or behind it.
#[test]
fn ships_come_and_go() {
    let all = Ships::<u32, 3>::new();
    assert_eq!((all.of(1), all.at(0)), (None, None));
    assert!(all.put(1, 10) && all.put(2, 20) && all.put(3, 30) && !all.put(4, 40));
    assert!(all.put(2, 21));
    assert_eq!((all.of(1), all.of(2), all.of(3), all.of(4)), (Some(10), Some(21), Some(30), None));
    all.remove(1);
    all.remove(4);
    assert_eq!((all.of(1), all.of(2), all.of(3), all.all().count()), (None, Some(21), Some(30), 2));
    assert!(all.put(4, 40));
    // Counted on from the first behind the last.
    let round: Vec<_> = (3..6).filter_map(|at| all.at(at)).collect();
    assert_eq!(round, [3, 2, 4]);
}

/// Pairs are there once, and leave by either half.
#[test]
fn pairs_leave_by_either_half() {
    let all = Pairs::<3>::new();
    assert!(all.add((5, 1)) && all.add((5, 1)) && all.add((5, 2)) && all.add((6, 1)) && !all.add((7, 7)));
    all.remove(|(_, ship)| ship == 2);
    assert_eq!(all.all().collect::<Vec<_>>(), [(5, 1), (6, 1)]);
    all.remove(|(thing, _)| thing == 5);
    assert!(all.all().eq([(6, 1)]) && all.add((7, 7)));
}

/// Who is named stands in the order of the keys, whoever was found first, so every PC says the same.
#[test]
fn the_named_stand_in_one_order() {
    let named = |keys: &[(u64, usize)]| {
        let mut own = Named::NOBODY;
        assert!(keys.iter().all(|&(key, at)| own.add(key, at)));
        own
    };
    let own = named(&[(3, 30), (1, 10), (2, 20), (1, 10)]);
    assert_eq!(own.places().collect::<Vec<_>>(), [10, 20, 30]);
    assert!(own == named(&[(2, 20), (3, 30), (1, 10)]) && own != named(&[(1, 10), (2, 20)]));
    let mut one = Named::NOBODY;
    assert!(!one.has_other(7) && one.add(7, 0x70));
    assert!(!one.has_other(7) && one.has_other(8));
    let mut many = Named::NOBODY;
    assert!((1..=16).all(|key| many.add(key, 0)) && !many.add(17, 0) && many.add(16, 0));
}

/// Ties of ours lead where they shall, in one list; in every other X4 finds nothing, as in a thing without any.
#[test]
fn our_ties_are_walked_as_x4s() {
    let ends =
        |at: usize, list: usize| walk(Address::new(at), list).map(|(to, _)| to.value()).collect::<Vec<_>>();
    let three = lay(4, [0x100, 0x200, 0x300].into_iter());
    assert_eq!(ends(three, 4), [0x100, 0x200, 0x300]);
    assert!([1, 2, 3, 5, 0x12].iter().all(|&list| ends(three, list).is_empty()));
    let nobody = lay(2, core::iter::empty());
    assert!(ends(nobody, 2).is_empty() && ends(nobody, 0x13).is_empty() && ends(0, 2).is_empty());
    // X4 looks at the number of all of them first.
    let all = |at: usize| Address::new(at).offset(0x18).load_plain::<u32>();
    assert_eq!((all(three), all(nobody)), (3, 0));
    let one = lay(0x12, [0x400].into_iter());
    assert_eq!((ends(one, 0x12), ends(three, 4).len()), (vec![0x400], 3));
    // The dock a ship was promised is the first tie in its list.
    let first = |ties: usize, list: usize| {
        let mut ship = [0usize; 32];
        ship[component::CONNECTIONS / 8] = ties;
        tied_to(Address::new(ship.as_ptr().expose_provenance()), list)
    };
    assert_eq!((first(three, 4), first(three, 2)), (Some(Address::new(0x100)), None));
    assert_eq!((first(nobody, 2), first(0, 4)), (None, None));
}

/// Two claimants are laid by their keys on the PC whose X4 has both, too: its order is another one.
#[test]
fn only_one_answer_is_taken_as_x4_has_it() {
    let named = |keys: &[u64]| {
        let mut own = Named::NOBODY;
        assert!(keys.iter().all(|&key| own.add(key, key as usize * 0x10)));
        own
    };
    assert!(named(&[]).is_as_x4_says(&named(&[])) && named(&[7]).is_as_x4_says(&named(&[7])));
    assert!(!named(&[7]).is_as_x4_says(&named(&[])) && !named(&[7]).is_as_x4_says(&named(&[8])));
    let two = named(&[9, 7]);
    assert!(!two.is_as_x4_says(&two));
    assert_eq!(two.places().collect::<Vec<_>>(), [0x70, 0x90]);
}

/// Four questions of X4's go by what is told.
#[test]
fn four_questions_are_covered() {
    assert!([0x526, 0x47e, 0x12f, 0x511].into_iter().all(covers));
    assert!(![0x0, 0x91, 0x8b, 0x364].into_iter().any(covers));
}

/// The part that cuts a wreck up has its drones in a list like a ship's store has: what it has is at home for everybody else, and a
/// part without any has an empty one.
#[test]
fn a_part_that_cuts_has_its_drones_in_a_list() {
    let kind: u64 = 0x1000;
    let drones = [0, 0, 0, 0, kind, 24];
    let drones = drones.as_ptr().expose_provenance() as u64;
    let seen = |root: u64| {
        let mut part = vec![0u64; 0x240 / 8];
        part[0x208 / 8] = root;
        let mut seen = vec![];
        drones_at(Address::new(part.as_ptr().expose_provenance()), |own, many| seen.push((own.value(), many)));
        seen
    };
    assert_eq!(seen(drones), [(kind as usize, 24)]);
    assert!(seen(0).is_empty());
}
