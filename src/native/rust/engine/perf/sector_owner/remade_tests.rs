//! A thing that is made anew between the telling and the opening.
extern crate std;
use std::{boxed::Box, collections::BTreeMap, vec, vec::Vec};

use x4::Cell;

use super::knew::{Here, Kept};
use super::remade::Things;

/// The lists of the radars `keys` of the sector at place 1, by runtime IDs.
fn lists(kept: &Kept<4, 16>, keys: &[u64], runtimes: &BTreeMap<u64, u64>) -> Vec<Vec<u64>> {
    let list = |&key: &u64| {
        let (all, ..) = kept.of(1, key, |key| runtimes.get(&key).copied().unwrap_or(0)).unwrap();
        all.iter().map(Cell::get).collect()
    };
    keys.iter().map(list).collect()
}

/// What a sector's opening does before its radars get their lists. The things that had another ID.
fn renew(things: &Things<8>, kept: &Kept<4, 16>, runtimes: &BTreeMap<u64, u64>) -> Vec<(u64, usize)> {
    let mut all = vec![];
    let runtime_of = |key| runtimes.get(&key).copied().unwrap_or(0);
    things.renew(1, runtime_of, |key, old, new| all.push((key, kept.renew(1, old, new))));
    all
}

/// THE FAULT: a rock was told of, went back into its field on one PC and came out again with its key and another runtime ID. The
/// lists went by the old one, so there the rock was news to every radar that had long known it.
#[test]
fn a_rock_that_was_made_anew_is_known_still() {
    let (things, kept) = (Box::new(Things::<8>::new()), Box::new(Kept::<4, 16>::new()));
    let mut here: BTreeMap<u64, u64> = [(71, 10), (72, 20), (73, 30), (74, 40)].into();
    let told = |keys: &[u64]| -> Vec<Here> {
        let all = keys.iter().enumerate();
        let mut all: Vec<Here> =
            all.map(|(number, key)| Here { runtime: here[key], key: *key, number }).collect();
        all.sort_unstable();
        all
    };
    let (one, two, other) = (told(&[71, 72, 73]), told(&[72, 74]), told(&[71]));
    assert!(kept.keep((1, 8), 3, one.iter()) && kept.keep((1, 9), 2, two.iter()));
    assert!(kept.keep((2, 8), 1, other.iter()), "another sector");
    assert_eq!(things.add(1, here.iter().map(|(&key, &own)| (key, own))), 0);

    assert!(renew(&things, &kept, &here).is_empty(), "nothing was made anew");
    here.insert(72, 90);
    assert_eq!(renew(&things, &kept, &here), [(72, 2)]);
    assert_eq!(lists(&kept, &[8, 9], &here), [vec![10, 30, 90], vec![40, 90]], "where X4 looks for it");
    assert!(renew(&things, &kept, &here).is_empty(), "once");
    here.insert(72, 5);
    assert_eq!(renew(&things, &kept, &here), [(72, 2)], "and once more, when the sector opens");
    assert_eq!(lists(&kept, &[8, 9], &here), [vec![5, 10, 30], vec![5, 40]]);
    here.insert(71, 50);
    assert_eq!(renew(&things, &kept, &here), [(71, 1)], "the lists of another sector stay");
    let (all, ..) = kept.of(2, 8, |_| 0).unwrap();
    assert!(all.iter().map(Cell::get).eq([10]));
}

/// One that is not here keeps its place in the lists, and gets its new ID when it is here again. One that was not here when it
/// was told of stands in no list by an ID: `Kept::of` puts it there.
#[test]
fn one_that_is_not_here() {
    let (things, kept) = (Box::new(Things::<8>::new()), Box::new(Kept::<4, 16>::new()));
    let told = [(0, 71), (20, 72)].map(|(runtime, key)| Here { runtime, key, number: 0 });
    assert!(kept.keep((1, 8), 2, told.iter()));
    assert_eq!(things.add(1, told.iter().map(|own| (own.key, own.runtime))), 0);
    let mut here = BTreeMap::new();
    assert_eq!((renew(&things, &kept, &here), lists(&kept, &[8], &here)), (vec![], vec![vec![20]]));
    here.extend([(71, 40), (72, 30)]);
    assert_eq!(renew(&things, &kept, &here), [(72, 1)]);
    assert_eq!(lists(&kept, &[8], &here), [[30, 40]]);
    here.insert(71, 25);
    assert_eq!(renew(&things, &kept, &here), [(71, 1)], "by now it is in the list");
    assert_eq!(lists(&kept, &[8], &here), [[25, 30]]);
}

/// A sector that opens leaves its room, and says what is not there any longer. What finds no room is counted.
#[test]
fn a_sector_that_opens() {
    let things = Box::new(Things::<4>::new());
    assert_eq!(things.add(1, [(71, 10), (72, 20)].into_iter()), 0);
    assert_eq!(things.add(2, [(73, 30), (74, 40), (75, 50)].into_iter()), 1);
    let mut gone = vec![];
    things.end(1, |key| if key == 72 { 0 } else { key }, |key| gone.push(key));
    assert_eq!(gone, [72]);
    assert_eq!(things.add(3, [(76, 60), (77, 70), (78, 80)].into_iter()), 1, "two places are free again");
    let mut new = vec![];
    things.renew(2, |key| key, |key, old, new_one| new.push((key, old, new_one)));
    assert_eq!(new, [(73, 30, 73), (74, 40, 74)], "the other sector's have stayed");
}
