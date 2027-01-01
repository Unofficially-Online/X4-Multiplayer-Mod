//! Rocks X4 makes where a player looks on, and the store of rocks nobody looks at.
extern crate std;

use std::vec;

use x4::{Address, Cell};

use super::numbers::by_key;
use super::strewn::{
    Looks, Rolled, Store, has_just_opened, holds, looks, nodes_word, notes, opens, owed, owes, spelled,
    still, was, word_of,
};
use crate::determinism::creation::world_created::is_by_place;

/// What a cell says of a rock: where it lies, how it lies, that it turns, since when, how much is in it, its colour and size.
fn known() -> [f32; 32] {
    core::array::from_fn(|at| if at < 16 { at as f32 * 0.25 } else { 40.0 - at as f32 })
}

/// The name of the rock `known` says, of the field 3 of a region.
fn name(known: &[f32; 32]) -> u64 {
    Rolled::at(Address::new(known.as_ptr().expose_provenance())).name(0x4_321, 3)
}

/// THE FAULT: two PCs made one rock a step or two apart, each when its own view came near, and it had two names. The name comes
/// from what the cell rolled. Where the rock lies is said from a zone that each PC may have found for itself, and since when it
/// turns is said by the step the PC filled the cell in: both leave the name as it is.
#[test]
fn one_rock_has_one_name_whenever_and_wherever_a_pc_found_it() {
    let rock = known();
    let differs = |at: usize| {
        let mut other = rock;
        other[at] += 1.0;
        name(&other) != name(&rock)
    };
    assert!(is_by_place(name(&rock)));
    assert!(
        [0, 1, 2, 16, 17, 18, 24, 25, 26, 30].iter().all(|&at| !differs(at)),
        "place, drift, since when, how much"
    );
    assert!([4, 5, 6, 8, 9, 10, 12, 13, 14, 31].iter().all(|&at| differs(at)), "how it lies, and its size");
    let of = |region, nth| Rolled::at(Address::new(rock.as_ptr().expose_provenance())).name(region, nth);
    assert!(of(0x4_321, 3) == name(&rock) && of(0x4_321, 2) != name(&rock) && of(0x4_322, 3) != name(&rock));
    assert_ne!(word_of(name(&rock)), word_of(name(&rock) + 1));
}

/// A field that turns none of its rocks says the same of all of them: they get no name, or only the first would be made. One that
/// turns them about a single axis is no such field.
#[test]
fn a_rock_nobody_turned_has_no_name() {
    let is_straight =
        |rock: &[f32; 32]| Rolled::at(Address::new(rock.as_ptr().expose_provenance())).is_straight();
    let mut rock = known();
    assert!(!is_straight(&rock));
    for (from, row) in [(4, [1.0, 0.0, 0.0]), (8, [0.0, 1.0, 0.0]), (12, [0.0, 0.0, 1.0])] {
        rock[from..from + 3].copy_from_slice(&row);
    }
    assert!(is_straight(&rock));
    (rock[4], rock[6], rock[12], rock[14]) = (0.6, 0.8, -0.8, 0.6);
    assert!(!is_straight(&rock));
}

/// A rock that went back into its cell has turned since: the cell says another one, and it keeps its name. Once it is made
/// nobody remembers it any more.
#[test]
fn a_rock_that_comes_back_is_the_same_one() {
    let mut turned = known();
    turned[4] = -0.5;
    let (now, before) = (name(&turned), name(&known()));
    assert_eq!(was(now), now, "one nobody knows is a new one");
    notes(now, before);
    assert_eq!(was(before), before);
    assert_eq!((was(now), was(now)), (before, now));
}

/// Rocks have each PC's own numbers for a while where a sector has just opened, and nowhere else.
#[test]
fn a_sector_that_has_opened_settles_first() {
    assert!(!has_just_opened(0x7_001));
    opens(0x7_001);
    assert!(has_just_opened(0x7_001) && !has_just_opened(0x7_002));
    // And its rocks get no places a miner shoots at in that step, in which the old ones end.
    assert!(holds(0x7_001) && !holds(0x7_002));
}

/// THE FAULT (row 147): a rock a record had brought got its crystal in the next step of the twentieth, and the look before that
/// found the crystal on its owner's PC alone. Behind such a record every step looks, where a sector has an owner; in the others
/// all PCs still hang theirs in one step.
#[test]
fn a_rock_that_was_brought_has_its_crystal_soon() {
    assert_eq!([7_040, 7_060].map(|tick| looks(tick, 0)), [Looks::AtAll; 2]);
    assert_eq!([7_041, 7_059].map(|tick| looks(tick, 0)), [Looks::AtNone; 2]);
    assert_eq!(
        [7_048, 7_060, 7_066, 7_067].map(|tick| looks(tick, 7_067)),
        [Looks::AtOwned, Looks::AtAll, Looks::AtOwned, Looks::AtNone]
    );
}

/// THE FAULT: X4 gives a rock without a body no crystal, or gives up on it as soon as nobody looks on, so one PC had crystals
/// the other never got. A rock is noted until it is done with, however long that takes, and the others keep their order.
#[test]
fn a_rock_is_owed_its_crystal_until_it_has_one() {
    let seen = || {
        let mut all = vec![];
        owed(|own| {
            all.push(own);
            false
        });
        all
    };
    [(1, 11), (2, 22), (3, 33)].into_iter().for_each(owes);
    assert_eq!(seen(), [(1, 11), (2, 22), (3, 33)]);
    owed(|(runtime, _)| runtime == 2);
    assert_eq!(seen(), [(1, 11), (3, 33)]);
    owed(|_| true);
    assert!(seen().is_empty());
}

/// Behind an opening the rocks without a crystal are looked at until each has one or is done with; what rests keeps its order.
#[test]
fn rocks_without_a_crystal_are_looked_at_again() {
    let all = [(1, 11), (2, 22), (3, 33), (4, 44)].map(Cell::new);
    let many = still(&all, |(runtime, _)| runtime == 1 || runtime == 3);
    assert_eq!(all[..many].iter().map(Cell::get).collect::<vec::Vec<_>>(), [(2, 22), (4, 44)]);
    assert_eq!(still(&all[..many], |(_, name)| name == 22), 1);
    assert_eq!(all[0].get(), (4, 44));
    assert_eq!(still(&all[..1], |_| true), 0);
    assert_eq!(still(&all[..0], |_| false), 0);
}

/// The words of a store that holds `many`: the root, the first and how many stand where X4 has them.
fn store_of(many: u64) -> [u64; 8] {
    [0, 0x111, 0x222, 0, 0x333, many, 0, 0]
}

/// THE FAULT: a rock one PC alone had laid into the store came out of it again in a sector all PCs work out, and the others made
/// a new one. While a rock is made X4 finds the store empty, and what lay there lies there behind it, for X4's own emptying.
#[test]
fn nothing_comes_out_of_the_store_and_nothing_is_lost() {
    let mut words = store_of(16);
    let at = Address::new(words.as_mut_ptr().expose_provenance());
    let store = Store(at);
    let word = |nth: usize| at.offset(nth * 8).load_plain::<u64>();
    assert_eq!(store.holds(), 16);
    let seen = store.shut(|| [word(0), word(1), word(2), word(4), store.holds()]);
    assert_eq!(seen, [0, 0, 0x222, at.value() as u64, 0], "no root, and the first of all is the end");
    assert_eq!([0, 1, 2, 3, 4, 5].map(word), [0, 0x111, 0x222, 0, 0x333, 16]);
}

/// THE FAULT: wrecks the game began with lay in one PC's store, and their owner told them in vain. The one that is wanted comes out
/// first: it changes places with the first of its kind that X4 would give, and nothing else in the store is touched.
#[test]
fn what_is_wanted_comes_out_of_the_store_first() {
    // Above, before, behind, colour, kind, thing: 20 at the root, 10 and 20 below it, and 20 and 30 below that one.
    let mut store = [0_u64; 8];
    let mut own = [[0_u64; 6]; 5];
    let store_at = store.as_mut_ptr().expose_provenance() as u64;
    let begins = own.as_mut_ptr().expose_provenance() as u64;
    let at = |nth: u64| begins + nth * 48;
    for (nth, words) in [
        [store_at, at(1), at(2), 0, 20, 0x2_001],
        [at(0), 0, 0, 0, 10, 0x1_001],
        [at(0), at(3), at(4), 0, 20, 0x2_003],
        [at(2), 0, 0, 0, 20, 0x2_002],
        [at(2), 0, 0, 0, 30, 0x3_001],
    ]
    .into_iter()
    .enumerate()
    {
        Address::new(at(nth as u64) as usize).store_plain::<[u64; 6]>(words);
    }
    let is_at = Address::new(store_at as usize);
    is_at.offset(8).store_plain::<u64>(at(0));
    let store = Store(is_at);
    let of_kind = |kind| store.of_kind(kind).map(|own| own.load_plain::<u64>()).collect::<std::vec::Vec<_>>();
    assert_eq!([10, 20, 30].map(of_kind), [vec![0x1_001], vec![0x2_001, 0x2_002, 0x2_003], vec![0x3_001]]);
    assert!([5, 15, 40].map(of_kind).iter().all(std::vec::Vec::is_empty), "none of these kinds");

    let is_given = |thing: Address| thing.value() != 0x2_001; // the first one lies in the world again
    assert!(store.puts_first(Address::new(0x2_003), 20, is_given));
    assert_eq!(of_kind(20), [0x2_001, 0x2_003, 0x2_002]);
    assert!(store.puts_first(Address::new(0x2_003), 20, is_given), "it is the first already");
    assert!(!store.puts_first(Address::new(0x2_001), 20, is_given), "X4 would not give this one");
    assert!(!store.puts_first(Address::new(0x3_001), 20, is_given), "it is of another kind");
    assert_eq!(of_kind(20), [0x2_001, 0x2_003, 0x2_002]);
    assert_eq!([10, 30].map(of_kind), [[0x1_001], [0x3_001]]);
}

/// THE FAULT: how many places a miner shoots at a rock gets came from the word X4 rolled with at that moment, and each PC comes near
/// in a step of its own. It comes from the rock's key alone, and is none of the other words of that rock.
#[test]
fn a_rock_has_the_same_places_to_shoot_at_whenever_a_pc_comes_near() {
    let key = name(&known());
    assert_eq!(nodes_word(key), nodes_word(key));
    assert!(
        nodes_word(key) != nodes_word(key + 1) && nodes_word(key) != word_of(key) && nodes_word(key) != 0
    );
}

/// THE FAULT: X4 looks for the spots of those places with a word made of the rock's name code, which came from each PC's own counter.
/// It is made of the rock's key, whatever stood there, and what stood there is told; a code of another length is let alone.
#[test]
fn a_rock_two_pcs_made_has_one_name_code() {
    const CODE: usize = 0x328;
    let rock = |code: &[u8; 8], length: usize| {
        let own = vec![0u64; 0x400 / 8];
        let at = Address::new(own.as_ptr().expose_provenance());
        at.offset(CODE).store_plain(*code);
        at.offset(CODE + 0x10).store_plain([length, 0xf]);
        (own, at)
    };
    let key = name(&known());
    let [(_one, first), (_two, second), (_three, long)] =
        [rock(b"ABC-123\0", 7), rock(b"XYZ-987\0", 7), rock(b"ABC-1234", 8)];
    assert_eq!(spelled(first, key), Some(*b"ABC-123\0"));
    assert_eq!(spelled(second, key), Some(*b"XYZ-987\0"));
    let code = |at: Address| at.offset(CODE).load_plain::<[u8; 8]>();
    assert_eq!([code(first), code(second)], [by_key(key); 2]);
    assert_eq!((spelled(long, key), code(long)), (None, *b"ABC-1234"));
}
