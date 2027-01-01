//! Tests of what every PC does to chairs and to the parts of shapes behind an opening.
extern crate std;

use core::cell::RefCell;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::{Address, Cell};

use super::Decides;
use super::attention::IN_SECTOR;
use super::doorways::Turn;
use super::poses::{
    BESIDE, CALLED_OFF, FOLD, FOLD_LEFT, LATE, NAMELESS, PATIENCE, Posed, SPEED, Waiting, add, both, by_all,
    due, had, has_bodies, is_among, is_turn, may_wait, of_part, parts, pose, where_is, word,
};

/// Words of X4's memory that stay for good.
fn block(words: &[usize]) -> Address {
    Address::new(Box::leak(words.to_vec().into_boxed_slice()).as_ptr().expose_provenance())
}

/// `words` zeros, with the values of `own` at these bytes.
fn with<const N: usize>(words: usize, own: [(usize, usize); N]) -> Address {
    let mut all = vec![0; words];
    own.into_iter().for_each(|(at, value)| all[at / 8] = value);
    block(&all)
}

/// A holder whose shape has `turns` as its parts' poses, inside another shape as X4 has it; the list of the parts.
fn holder(turns: &[usize]) -> (Address, Address) {
    let mut list = vec![0; turns.len() * 5];
    turns.iter().enumerate().for_each(|(at, &turn)| list[at * 5 + 3] = turn);
    let list = block(&list);
    let compound = with(13, [(0x18, 1), (0x50, turns.len()), (0x60, list.value())]);
    let around = with(5, [(0x18, 2), (0x20, compound.value())]);
    (with(6, [(0x10, with(2, [(8, around.value())]).value())]), list)
}

/// The record of a body of `owner` with that holder.
fn record(owner: usize, holder: Address) -> Address {
    with(8, [(0, owner), (0x20, holder.value())])
}

/// A scene with these places in its list of bodies; `frame` 0: it has none.
fn scene(bodies: &[usize], frame: usize) -> Address {
    let list = block(bodies);
    let system = with(5, [(0x10, bodies.len()), (0x20, list.value())]);
    with(9, [(0x20, system.value()), (0x40, frame)])
}

/// The body of `record`.
fn body(record: Address) -> usize {
    with(11, [(0x50, record.value())]).value()
}

/// gate33-df, step 1,923: a gun back at its place kept the speed it came with on one PC. It counts by itself, not as one that stood
/// beside its place, and a gun can be both.
#[test]
fn a_speed_left_counts_by_itself() {
    assert_eq!(had([0, SPEED, BESIDE, SPEED | BESIDE, SPEED].into_iter()), [2, 3, 0, 0, 0, 0]);
    assert_eq!(had([0, 4].into_iter()), [0; 6], "a time alone is neither");
}

/// gate42-peek, step 1,801: 20 turrets whose flag had been written down stood folded in on one PC and out on the other.
#[test]
fn a_turret_that_did_not_show_its_flag_counts_by_itself() {
    assert_eq!(had([FOLD, FOLD | SPEED, FOLD_LEFT, 4].into_iter()), [0, 1, 2, 1, 0, 0]);
}

/// crowd101-0562, step 3,754: eight guns with all joints at 0 were not said to be at rest on one PC.
#[test]
fn a_gun_at_rest_without_a_word_counts_by_itself() {
    assert_eq!(had([LATE, LATE | SPEED, LATE | FOLD, 0].into_iter()), [0, 1, 1, 0, 3, 0]);
    assert_eq!(had([CALLED_OFF, CALLED_OFF | FOLD, 0].into_iter()), [0, 0, 1, 0, 0, 2]);
}

/// docks20-pilot2, step 5,085: the chair of one ship stood at rest in the shape here and turned on the other PC. Whatever a PC
/// had, behind it both have the same, and `moved` says who had needed it.
#[test]
fn a_chair_stands_alike_on_both() {
    const TURNED: usize = 0xbf80_0000;
    let after = [0, TURNED].map(|before| {
        let (own, list) = holder(&[7, before, 9]);
        let all = scene(&[body(record(0x1000, own))], 1);
        let mut posed = Posed::default();
        pose(
            all,
            |_| Some((0xbfba5, true)),
            |_, _, _, _| list.offset(8 * 8).store_plain::<usize>(TURNED),
            &mut posed,
        );
        posed
    });
    assert_eq!((after[0].bodies, after[0].moved, after[1].bodies, after[1].moved), (1, 1, 1, 0));
    assert_eq!(after[0].shapes, after[1].shapes);
}

/// Only what is in the sector is posed. A free place of the list, a body without an object and one without a shape are passed over.
#[test]
fn only_bodies_that_are_meant_are_posed() {
    let own = |owner: usize| record(owner, holder(&[1]).0);
    let meant = [0x1000, 0x3000].map(own);
    let [other, nobodys, shapeless] = [own(0x2000), own(0), record(0x1000, Address::NULL)].map(body);
    let bodies = [body(meant[0]), 0x11, 0, other, nobodys, shapeless, body(meant[1])];
    let given = RefCell::new(Vec::new());
    let give = |record, _, _, _| given.borrow_mut().push(record);
    let key = |owner: Address| Some((owner.value() as u64, true)).filter(|&(owner, _)| owner != 0x2000);
    let mut posed = Posed::default();
    pose(scene(&bodies, 1), key, give, &mut posed);
    assert_eq!((posed.bodies, posed.moved), (2, 0));
    assert_eq!(*given.borrow(), meant);
    let mut other = Posed::default();
    pose(scene(&[bodies[6], bodies[0]], 1), key, |_, _, _, _| (), &mut other);
    assert_eq!(posed, other, "a scene has its bodies in another order on each PC");
    pose(scene(&bodies, 0), key, |_, _, _, _| panic!("a scene without a frame"), &mut other);
    pose(Address::NULL, key, |_, _, _, _| panic!("no scene"), &mut other);
    assert_eq!(posed, other);
}

/// walk52f-meet-b, steps 1,079 to 1,106: bodies of ships the looks put later stood elsewhere while the sector still flew, and one
/// number for all said so to the end of the game. Those have their own, and what is posed behind the opening is told apart.
#[test]
fn a_body_posed_before_the_looks_does_not_count_behind_them() {
    let poses = |early: usize, open: usize| {
        let mut posed = Posed::default();
        for (key, turn, is_open) in [(1, early, false), (2, open, true)] {
            let all = scene(&[body(record(0x1000, holder(&[turn]).0))], 1);
            pose(all, |_| Some((key, is_open)), |_, _, _, is| assert_eq!(is, is_open), &mut posed);
        }
        posed
    };
    let [own, early, open] = [poses(3, 4), poses(5, 4), poses(3, 5)];
    assert_eq!((own.bodies, own.early), (2, 1));
    assert!(own.shapes == early.shapes && own.early_shapes != early.early_shapes);
    assert!(own.shapes != open.shapes && own.early_shapes == open.early_shapes);
}

/// open-0565-gate-ap, 9,680: one PC posed two bodies more there, and the number of all places was unlike to the end, though all that has
/// a name stood alike. A body without one is posed and counted, and the number is as if it were not there.
#[test]
fn what_not_all_know_is_in_no_number_for_all() {
    let poses = |keys: &[u64]| {
        let mut posed = Posed::default();
        for &key in keys {
            let all = scene(&[body(record(0x1000, holder(&[key as usize + 3]).0))], 1);
            pose(all, |_| Some((key, true)), |_, _, _, _| (), &mut posed);
        }
        posed
    };
    let [own, more] = [poses(&[7]), poses(&[7, NAMELESS])];
    assert_eq!((own.bodies, own.nameless, more.bodies, more.nameless), (1, 0, 2, 1));
    assert_eq!((own.shapes, own.order), (more.shapes, more.order));
    assert_ne!(poses(&[7, 8]).shapes, own.shapes, "all know that one");
}

/// The numbers tell one part's place from another's, and how many there are, and only the second one their order; a shape without
/// parts has none.
#[test]
fn every_part_counts() {
    let number = |turns: &[usize]| parts(holder(turns).0, |_| false);
    assert_eq!(number(&[3, 5]), number(&[3, 5]));
    let [own, turned, moved] = [number(&[3, 5]), number(&[5, 3]), number(&[3, 6])];
    assert_eq!((own[0] == turned[0], own[1] == turned[1]), (true, false));
    assert!(own[0] != moved[0] && own[1] != moved[1]);
    assert_ne!(number(&[3, 0])[0], number(&[3])[0]);
    let plain = with(5, [(0x18, 0)]);
    assert_eq!(parts(with(6, [(0x10, with(2, [(8, plain.value())]).value())]), |_| false), [0; 3]);
    assert_eq!(parts(block(&[0; 6]), |_| false), [0; 3]);
}

/// What turns by itself on a ship is each PC's own until its cure is on: it stands in its own number, and the others say what is
/// otherwise beside it.
#[test]
fn what_turns_by_itself_is_told_apart() {
    let number = |ring: usize, dish: usize| {
        let (own, list) = holder(&[3, ring, dish]);
        list.offset(5 * 8).store_plain::<usize>(0x1000);
        parts(own, |part| part.value() == 0x1000)
    };
    let [own, turned, moved] = [number(5, 8), number(6, 8), number(5, 9)];
    assert_eq!((own[..2] == turned[..2], own[2] == turned[2]), (true, false));
    assert_eq!((own[0] == moved[0], own[1] == moved[1], own[2] == moved[2]), (false, false, true));
    let mut posed = [own, turned].map(|now| {
        let mut posed = Posed::default();
        posed.adds(7, [now; 2], true, false);
        posed
    });
    assert_ne!(posed[0], posed[1]);
    posed.iter_mut().for_each(|own| own.by_itself = 0);
    assert_eq!(posed[0], posed[1]);
}

/// What the `whole` is that gives `product` when it is multiplied by `own`, as far as the bits of `own` say.
fn divides(product: u64, own: u64) -> u64 {
    let zeros = own.trailing_zeros();
    let odd = own >> zeros;
    // Each round doubles how many of the lowest bits are right, and 3 are to begin with.
    let inverse = (0..5).fold(odd, |own, _| own.wrapping_mul(2_u64.wrapping_sub(odd.wrapping_mul(own))));
    (product >> zeros).wrapping_mul(inverse) << zeros >> zeros
}

/// One of three things has other parts on one PC, each time anew, and then parts in another order: both sums together name it.
#[test]
fn whose_parts_are_unlike_is_told() {
    const KEYS: [u64; 3] = [0x9_2dab, 0x8004_7e36_bdd0_113d, 0xffff_ff41_47b1_c0de];
    let sums = |odd: Option<usize>| {
        let mut posed = Posed::default();
        for time in 0..4_u64 {
            for (at, &key) in KEYS.iter().enumerate() {
                let is_it = odd == Some(at);
                let any = key ^ time ^ u64::from(is_it && time < 2) << 9;
                let order = key ^ time ^ u64::from(is_it) << 11;
                posed.adds(key, [[any, order, 0]; 2], true, false);
            }
            posed.adds(5, [[time, time, 0]; 2], true, true);
            posed.adds(NAMELESS, [[time, time, 0]; 2], true, false);
        }
        [posed.all, posed.whose]
    };
    let own = sums(None);
    assert_eq!(own, sums(None));
    for (at, key) in KEYS.into_iter().enumerate() {
        let [all, whose] = sums(Some(at));
        let apart = all.wrapping_sub(own[0]);
        assert!(apart.trailing_zeros() < 20);
        let found = divides(whose.wrapping_sub(own[1]), apart);
        assert_eq!(found, key << apart.trailing_zeros() >> apart.trailing_zeros());
    }
}

/// A test's line tells parts in another order from parts in another place, and how many there are.
#[test]
fn a_test_says_what_is_otherwise_in_a_shape() {
    let of = |turns: &[usize]| word(holder(turns).0);
    let (own, turned, moved) = (of(&[3, 5, 8]), of(&[8, 3, 5]), of(&[3, 5, 9]));
    assert_eq!(own >> 12, 3);
    assert_eq!((own >> 4, own == turned), (turned >> 4, false));
    assert_ne!(own >> 4, moved >> 4);
    assert_eq!(of(&[]) >> 12, 0);
}

/// A thing is done behind the step X4 looked in and once more later; one named twice for the same step is done once there.
#[test]
fn each_is_done_behind_its_step() {
    let list: [Cell<Waiting>; 3] = [const { Cell::new((0, 0)) }; 3];
    let used = AtomicUsize::new(0);
    [(7, 11), (7, 35), (7, 11), (5, 12)].into_iter().for_each(|own| add(&list, &used, own));
    assert_eq!(used.load(Relaxed), 3);
    let mut to = [0; 3];
    assert_eq!(due(&list, &used, 10, &mut to), 0);
    assert_eq!((due(&list, &used, 11, &mut to), to[0]), (1, 7));
    assert_eq!((used.load(Relaxed), list[0].get(), list[1].get()), (2, (7, 35), (5, 12)));
    assert_eq!([7, 5, 9].map(|own| is_among(&list, &used, own)), [true, true, false]);
    assert_eq!((due(&list, &used, 40, &mut to), to[0], to[1], used.load(Relaxed)), (2, 7, 5, 0));
    assert!(![7, 5].into_iter().any(|own| is_among(&list, &used, own)));
}

/// The bodies of a sector are posed in four steps, one behind the other: each body in one of them, whichever step is the first, and
/// some quarter of them in each.
#[test]
fn each_body_of_a_sector_has_one_turn() {
    for first in [2_516, 2_517, 2_518, 2_519] {
        let mut each = [0; 4];
        for key in 1..=4_000u64 {
            let turns: Vec<u64> = (0..4).filter(|on| is_turn(key, first + on)).collect();
            assert_eq!(turns.len(), 1, "{key}");
            each[turns[0] as usize] += 1;
        }
        assert!(each.iter().all(|&count| (850..1_150).contains(&count)), "{each:?}");
    }
}

/// near23-fly: hundreds of ships crossed into sectors without a player, and X4's whole list was walked for each of them. It is
/// only where a player is, or where this PC has somebody near.
#[test]
fn a_ship_far_from_all_players_has_no_body() {
    const FAR: i32 = IN_SECTOR - 1;
    let players = || [0x4fa79, 0x4bece].into_iter();
    assert!(!has_bodies(FAR, 0x4d3f7, players()));
    assert!(has_bodies(FAR, 0x4bece, players()));
    assert!(has_bodies(IN_SECTOR, 0x4d3f7, players()));
    assert!(!has_bodies(FAR, 0x4d3f7, [].into_iter()));
}

/// test-words-rocks40: one part of a ship's second body was otherwise on one PC in nearly each step. By the last digit of a number
/// only the first two digits of its line change, by a centimetre all may.
#[test]
fn a_part_a_hair_beside_itself_is_told_from_one_that_stands_elsewhere() {
    let place = |x: f32, y: f32, z: f32| {
        let two = |low: f32, high: f32| u64::from(low.to_bits()) | u64::from(high.to_bits()) << 32;
        [two(x, y), two(z, 0.0), two(0.0, 0.0)]
    };
    let own = of_part(place(3.0, 1.5, -7.25));
    let hair = of_part(place(f32::from_bits(3.0_f32.to_bits() + 1), 1.5, -7.25));
    let far = of_part(place(3.01, 1.5, -7.25));
    assert_ne!(own >> 8, hair >> 8);
    assert_eq!(own & 0xff, hair & 0xff);
    assert_ne!(own & 0xff, far & 0xff);
    // 3 m to the right, 1 up, 7 behind, each from the middle of its bits on
    assert_eq!(where_is(place(9.0, 5.5, -7.25)), [2 << 8 | 1, -6_i16 as u16]);
    assert_eq!(
        where_is(place(-120.0, -4.5, 812.0)),
        [(-30_i8 as u8 as u16) << 8 | 0xff, 812],
        "a big ship's"
    );
}

/// docks37-own1: player 1's big ship crossed into a sector that flew on both PCs, and hit something there before it opened. So
/// all is done there as well, by its owner as by the others; and not where one PC alone works the sector out.
#[test]
fn a_sector_that_flies_is_done_too() {
    for decides in [Decides::Here, Decides::Elsewhere] {
        assert_eq!([true, false].map(|flies| by_all(decides, || flies)), [Some(true), None]);
    }
    assert_eq!(by_all(Decides::Everyone, || panic!("nobody asks")), Some(false));
}

/// A ship with a door that still slides is posed once more 25 steps later, but not for good: somebody may walk to and fro there.
/// Later it may be so again, and one that finds no room is not put off.
#[test]
fn a_ship_is_put_off_for_a_door_only_so_long() {
    let all: [Cell<Waiting>; 2] = [const { Cell::new((0, 0)) }; 2];
    let may = |ship, tick| may_wait(&all, ship, tick);
    assert_eq!([0, 25, 75, 125, 150, 175].map(|on| may(7, 500 + on)), [true, true, true, true, false, false]);
    assert!(may(7, 500 + 2 * PATIENCE) && may(7, 500 + 3 * PATIENCE - 1) && !may(7, 500 + 3 * PATIENCE));
    assert!(may(8, 950) && !may(9, 950), "there are two places");
    assert!(may(9, 950 + 2 * PATIENCE), "whoever is long over makes room");
}

/// A ship that crossed into a sector that opens: its first step counts, and it is over when it is for both.
#[test]
fn a_ship_in_a_sector_has_the_steps_of_both() {
    let turn = |is_first, is_last, is_over| Turn { is_first, is_last, is_over };
    let [first, on, last, over] = [
        turn(true, false, false),
        turn(false, false, false),
        turn(false, true, false),
        turn(false, true, true),
    ];
    assert_eq!(both(first, over), turn(true, true, false));
    assert_eq!([both(on, over), both(over, last)], [last, last]);
    assert_eq!(both(over, over), over);
}
