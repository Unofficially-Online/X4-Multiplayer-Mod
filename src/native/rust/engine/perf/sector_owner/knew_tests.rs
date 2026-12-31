//! Whom the radars of a sector knew, from the owner to two PCs with other runtime IDs.
extern crate std;
use std::{boxed::Box, collections::BTreeMap, vec, vec::Vec};

use x4::{Address, Cell, lockstep};

use super::knew::{
    Bits, Here, Kept, LOOKS_WITHIN, Record, THINGS, Things, Told, each_radar, fill, heard_of, known, pack,
    split, waits_on,
};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// The bits of the things with these numbers.
fn bits(numbers: &[usize]) -> Bits {
    let mut own: Bits = [0; THINGS / 64];
    numbers.iter().for_each(|&number| own[number / 64] |= 1 << (number % 64));
    own
}

/// Each radar and whom it knows, as a PC puts them in.
type Heard = Vec<(u64, Vec<u64>)>;

/// What a PC with these runtime IDs of the keys makes of the record `told` of the sector at place 3; None: it lacks one before it.
fn heard(pc: &Told<THINGS>, told: &[u8], runtimes: &BTreeMap<u64, u64>) -> Option<Heard> {
    let Record { first, things, radars, words } = split(told).unwrap();
    let here = pc.more(3, first, things, |key| runtimes.get(&key).copied().unwrap_or(0))?;
    let mut all = vec![];
    each_radar(radars, words, |key, bits| {
        let is_here = |own: &&Here| own.runtime != Here::NOT_YET;
        all.push((key, known(here, bits).filter(is_here).map(|own| own.runtime).collect()));
    });
    Some(all)
}

/// THE FAULT: behind an opening every radar knew nobody, so each of a battle's 700 pilots was told of each enemy again, in one
/// step. Now both PCs know whom the owner's radars knew, each by its own runtime IDs in X4's order. What one PC lacks is missing
/// in its lists alone, and nothing else.
#[test]
fn both_know_whom_the_owner_knew() {
    let keys: Vec<u64> = (0..130).map(|number| 0x9000 + number).collect();
    // The second record tells of the last thirty things alone, and its radars know some of the first ones, too.
    let records = [
        (0, 100, vec![(0x9001, vec![0, 5, 64, 99]), (0x9002, vec![0, 5, 64, 99]), (0x9003, vec![7])]),
        (100, 130, vec![(0x9004, vec![5, 128]), (0x9005, vec![0, 129])]),
    ];
    let one: BTreeMap<u64, u64> = keys.iter().map(|&key| (key, key * 2)).collect();
    let mut other: BTreeMap<u64, u64> = keys.iter().map(|&key| (key, 0x2_0000 - key)).collect();
    other.remove(&0x9005);
    for runtimes in [&one, &other] {
        let pc = Box::new(Told::<THINGS>::new());
        for (first, all, radars) in &records {
            let mut room = vec![0u8; 1 << 14];
            let known = radars.iter().map(|(key, numbers)| (*key, bits(numbers)));
            let bytes = pack(&mut room, *first, keys[..*all].iter().copied(), known).unwrap();
            assert_eq!(bytes, 8 + (all - first) * 8 + radars.len() * (1 + all.div_ceil(64)) * 8);
            let own = |number: &usize| runtimes.get(&keys[*number]).copied();
            let expected: Heard = radars
                .iter()
                .map(|(key, numbers)| {
                    let mut all: Vec<u64> = numbers.iter().filter_map(own).collect();
                    all.sort_unstable();
                    (*key, all)
                })
                .collect();
            assert_eq!(heard(&pc, &room[..bytes], runtimes), Some(expected));
        }
    }
}

/// Who has not heard the record before does not guess: that hand-over's radars begin anew. The next hand-over's first is whole.
#[test]
fn a_record_without_the_one_before() {
    let own: BTreeMap<u64, u64> = [(1, 10), (2, 20)].into();
    let pc = Box::new(Told::<THINGS>::new());
    let mut room = [0u8; 256];
    let mut tell = |first: usize| {
        let bytes = pack(&mut room, first, [1, 2].into_iter(), [(8, bits(&[0, 1]))].into_iter()).unwrap();
        heard(&pc, &room[..bytes], &own)
    };
    assert_eq!(tell(1), None);
    assert_eq!(tell(0), Some(vec![(8, vec![10, 20])]));
    assert_eq!(tell(1), None, "two were told, this one stands behind one");
}

/// Two radars side by side say the same: the second one is nothing but its key, which packs to little.
#[test]
fn what_is_the_same_is_nothing() {
    let mut room = [0xffu8; 256];
    let bytes =
        pack(&mut room, 0, [1, 2, 3].into_iter(), [(8, bits(&[0, 2])), (9, bits(&[0, 2]))].into_iter())
            .unwrap();
    assert_eq!(room[bytes - 8..bytes], [0; 8]);
    assert_eq!(room[bytes - 24..bytes - 16], 5u64.to_le_bytes());
    assert_eq!(
        pack(&mut room, 0, [].into_iter(), [].into_iter()),
        Some(0),
        "nobody knows anybody: nothing is told"
    );
    assert_eq!(pack(&mut room[..40], 0, [1, 2, 3].into_iter(), [(8, bits(&[0]))].into_iter()), None);
}

/// A record that is cut short, or speaks of more things than there are places, is none.
#[test]
fn a_record_that_is_cut_short_is_none() {
    let mut room = [0u8; 256];
    let bytes = pack(&mut room, 0, [1, 2].into_iter(), [(8, bits(&[1]))].into_iter()).unwrap();
    assert!(split(&room[..bytes]).is_some());
    assert!(
        (0..bytes).filter(|&cut| split(&room[..cut]).is_some()).eq([24]),
        "only with no radar at all is it whole"
    );
    let many = [1, THINGS as u32].map(u32::to_le_bytes).concat();
    assert!(split(&many).is_none());
}

/// A thing gets one number, by its runtime ID; one without a key none, and is not asked for again. What finds no room is left out.
#[test]
fn a_thing_has_one_number() {
    let things = Box::new(Things::<2, 8>::new());
    let mut asked = 0;
    let mut add = |runtime: u64, key: Option<u64>| {
        things.add(runtime, || {
            asked += 1;
            key
        })
    };
    assert!(add(70, Some(7)) && add(70, Some(7)) && !add(71, None));
    add(71, None);
    assert!(add(72, Some(5)) && !add(73, Some(6)));
    assert_eq!(asked, 4);
    assert_eq!([70, 71, 72, 73, 74].map(|own| things.number(own)), [Some(0), None, Some(1), None, None]);
    assert!(things.keys().eq([7, 5]));
    things.clear();
    assert_eq!((things.number(70), things.keys().len()), (None, 0));
}

/// What was told last counts. When a sector opens its room is everybody's again, and the others' lists stay what they were. The
/// room goes by what was told: a PC that lacks things has room for no more radars than the others.
#[test]
fn a_sector_that_opened_leaves_its_room() {
    let kept = Box::new(Kept::<4, 10>::new());
    let list = |place: usize, key: u64| of(&kept, place, key, &BTreeMap::new());
    let keep = |own: (usize, u64), all: &[Here]| kept.keep(own, all.len(), all.iter());
    assert!(keep((1, 8), &things(&[(1, 31), (2, 32), (3, 33)])));
    assert!(keep((2, 8), &things(&[(0, 34), (0, 35), (4, 36), (5, 37)])), "two of four are not here");
    assert!(keep((1, 9), &things(&[(6, 38), (7, 39)])));
    assert!(!keep((2, 9), &things(&[(8, 40), (9, 41)])), "ten have room, though two places are empty");
    let two = Some((vec![4, 5], sum_of(&[36, 37]), 0));
    assert_eq!((list(1, 8), list(2, 8)), (Some((vec![1, 2, 3], sum_of(&[31, 32, 33]), 0)), two.clone()));
    assert_eq!((list(3, 8), list(2, 9)), (None, None));
    kept.end(1);
    assert_eq!((list(1, 8), list(1, 9), list(2, 8)), (None, None, two));
    assert_eq!(kept.used(), [1, 4]);
    let late: BTreeMap<u64, u64> = [(34, 3)].into();
    let three = Some((vec![3, 4, 5], sum_of(&[34, 36, 37]), 1));
    assert_eq!(of(&kept, 2, 8, &late), three, "who is not here moves up with the others");
    assert!(keep((2, 8), &things(&[(9, 42)])));
    assert_eq!(list(2, 8), Some((vec![9], sum_of(&[42]), 0)));
    kept.end(2);
    assert_eq!(kept.used(), [0, 0]);
}

/// Things with these runtime IDs and keys.
fn things(all: &[(u64, u64)]) -> Vec<Here> {
    all.iter().enumerate().map(|(number, &(runtime, key))| Here { runtime, key, number }).collect()
}

/// The number made of the things with these keys.
fn sum_of(keys: &[u64]) -> u64 {
    keys.iter().fold(0, |sum, &key| sum.wrapping_add(lockstep::mix(key)))
}

/// What `kept` puts into the radar of `key` at `place` on a PC with these runtime IDs of the keys, its number, and how many came late.
fn of(
    kept: &Kept<4, 10>,
    place: usize,
    key: u64,
    runtimes: &BTreeMap<u64, u64>,
) -> Option<(Vec<u64>, u64, usize)> {
    let own = kept.of(place, key, |key| runtimes.get(&key).copied().unwrap_or(Here::NOT_YET));
    own.map(|(all, sum, late)| (all.iter().map(Cell::get).collect(), sum, late))
}

/// THE FAULT: a turn made five things a few steps after the owner had told whom his radars knew, so on the two others these were
/// dropped, and their radars found 137 more new at the first look than the owner's. Now each comes into the list as soon as it is
/// there, where X4 looks for it, and the PCs are alike from then on, one that never comes aside.
#[test]
fn what_comes_later_than_it_was_told_of() {
    let kept = Box::new(Kept::<4, 10>::new());
    // By runtime ID as `Told` has them: 21, 24 and 25 are not here yet.
    let told = things(&[(0, 21), (0, 24), (0, 25), (10, 22), (30, 23)]);
    assert!(kept.keep((1, 8), told.len(), told.iter()));
    let mut here = BTreeMap::new();
    assert_eq!(of(&kept, 1, 8, &here), Some((vec![10, 30], sum_of(&[22, 23]), 0)));
    here.extend([(24, 20)]);
    assert_eq!(of(&kept, 1, 8, &here), Some((vec![10, 20, 30], sum_of(&[22, 23, 24]), 1)));
    here.extend([(21, 40)]);
    assert_eq!(of(&kept, 1, 8, &here), Some((vec![10, 20, 30, 40], sum_of(&[21, 22, 23, 24]), 1)));
    assert_eq!(of(&kept, 1, 8, &here).map(|own| own.2), Some(0), "each comes once");
    here.extend([(25, 5)]);
    assert_eq!(of(&kept, 1, 8, &here), Some((vec![5, 10, 20, 30, 40], sum_of(&[21, 22, 23, 24, 25]), 1)));
}

/// THE FAULT: slots run from 1 to 8 and the table had 8 places, from 0 on, so the whole record of player 8's sectors was dropped on
/// every PC.
#[test]
fn every_player_has_a_place() {
    for slot in 1..=PLAYERS_MAX as u32 {
        assert!(heard_of(slot).is_some(), "player {slot}");
    }
    assert!(heard_of(PLAYERS_MAX as u32 + 1).is_none());
}

/// X4's list has room for two more: they go there, and X4 itself makes room for the third.
#[test]
fn a_full_list_grows_by_x4() {
    let mut memory = [0u64; 8];
    let first = memory.as_mut_ptr() as usize;
    let mut list = [first, first, first + 2 * 8];
    let mut grown = vec![];
    let own = Address::new(list.as_mut_ptr() as usize);
    fill(own, [11, 12, 13, 14].into_iter(), |list, end, own| {
        grown.push((end.value() - first, own.load_plain::<u64>()));
        end.store_plain::<u64>(own.load_plain::<u64>());
        list.store_plain::<[usize; 3]>([first, end.value() + 8, first + 8 * 8]);
    });
    assert_eq!(grown, [(16, 13)]);
    assert_eq!((list, &memory[..4]), ([first, first + 32, first + 64], &[11, 12, 13, 14][..]));
}

/// THE SIGN: one ship that X4's scan does not find behind an opening is named once, on the PC where that is so. Who looks
/// in time, or has no radar any longer, is not.
#[test]
fn who_does_not_look_is_told_of_once() {
    let told = |looks_at: u64| {
        let steps = (0..500).map(|step| waits_on(Some(step >= looks_at), step));
        steps.take_while(Option::is_some).filter(|own| *own == Some(true)).count()
    };
    assert_eq!([told(11), told(LOOKS_WITHIN), told(LOOKS_WITHIN + 1), told(445)], [0, 0, 1, 1]);
    assert_eq!(waits_on(None, LOOKS_WITHIN), None);
}
