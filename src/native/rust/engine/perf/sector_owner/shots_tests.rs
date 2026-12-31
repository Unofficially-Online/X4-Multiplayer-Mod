//! Shots that are over when their sector is handed over.
extern crate std;
use core::ops::Range;
use std::vec;

use x4::Address;
use x4::data::component_lifecycle::proposed::DEAD;
use x4::data::{bullet, component};

use super::shots::{Marks, Says, end, stands, sum};

/// Seconds of a step.
const STEP: f64 = 0.05;

/// X4's own two questions (READING): whether the shot looks along its way, and how often what bursts by the clock has burst
/// up to `now`.
fn acts(shot: &[u64], now: f64) -> (bool, bool) {
    let time = |at: usize| f64::from_bits(shot[at / 8]);
    (now >= time(bullet::NEXT_TEST_TIME), now > time(bullet::LAST_DAMAGE_TIME) + 0.1)
}

/// A shot looks along its way in each step, and in the first one behind a hand-over along all the steps its sector stood.
/// One that is over does not, however long the sector stood, and its own clock, by which it ends, is as before.
#[test]
fn a_shot_that_is_over_meets_nothing() {
    for (step, stood) in [(1_000u32, 44u32), (1_000, 1_800), (72_000, 1)] {
        let now = f64::from(step) * STEP;
        let mut shot = vec![0u64; bullet::SOURCE_WEAPON / 8 + 1];
        shot[bullet::START_TIME / 8] = (now - STEP).to_bits();
        shot[bullet::LAST_TEST_TIME / 8] = now.to_bits();
        shot[bullet::NEXT_TEST_TIME / 8] = now.to_bits();
        shot[bullet::LAST_DAMAGE_TIME / 8] = (-1.0f64).to_bits();
        let later = f64::from(step + stood) * STEP;
        assert_eq!(acts(&shot, later), (true, true));
        let before = shot.clone();
        end(Address::new(shot.as_mut_ptr() as usize), now);
        assert_eq!(acts(&shot, now + STEP), (false, false));
        assert_eq!(acts(&shot, later), (false, false));
        assert_eq!(shot[bullet::START_TIME / 8], before[bullet::START_TIME / 8]);
        assert_eq!(shot[bullet::HITS / 8], before[bullet::HITS / 8]);
    }
}

/// A shot that began at `began`.
fn shot_of(began: f64) -> vec::Vec<u64> {
    let mut shot = vec![0u64; bullet::SOURCE_WEAPON / 8 + 1];
    shot[bullet::START_TIME / 8] = began.to_bits();
    shot[bullet::NEXT_TEST_TIME / 8] = (began + STEP).to_bits();
    shot
}

/// What was in the air in a sector when its shots were over is over at its next move, once; what was shot behind that moment,
/// or elsewhere, is not, and one that is new does not even ask where it is.
#[test]
fn a_shot_asks_when_it_moves() {
    let marks = Marks::new();
    let at = |shot: &mut vec::Vec<u64>| Address::new(shot.as_mut_ptr() as usize);
    let mut old = shot_of(10.0);
    assert_eq!(marks.says(at(&mut old), || panic!("nothing is over yet")), Says::Nothing);
    marks.note(7, 12.0);
    assert_eq!(marks.says(at(&mut old), || Some(8)), Says::Nothing, "another sector");
    assert_eq!(marks.says(at(&mut old), || None), Says::Nothing, "in no sector");
    let mut last = shot_of(12.0);
    assert_eq!(marks.says(at(&mut last), || Some(7)), Says::Over(12.0), "shot in that very step");
    let mut new = shot_of(12.0 + STEP);
    assert_eq!(marks.says(at(&mut new), || panic!("it is new")), Says::Nothing);
    assert_eq!(marks.says(at(&mut old), || Some(7)), Says::Over(12.0));
    end(at(&mut old), 12.0);
    marks.note(7, 13.0);
    assert_eq!(marks.says(at(&mut old), || panic!("it was told")), Says::Nothing);
    assert_eq!(marks.says(at(&mut new), || Some(7)), Says::Over(13.0), "a later look at the same sector");
}

/// The place of the sector that was longest ago is given away, and no other.
#[test]
fn the_oldest_mark_makes_room() {
    let marks = Marks::new();
    (0..64u32).for_each(|own| marks.note(own as usize + 1, f64::from(own)));
    marks.note(1, 64.0); // the first one again: the second is the oldest now
    marks.note(100, 65.0);
    let mut shot = shot_of(-1.0);
    let own = Address::new(shot.as_mut_ptr() as usize);
    let since = |sector: usize| marks.says(own, || Some(sector));
    assert_eq!(
        [since(1), since(2), since(3), since(100)],
        [Says::Over(64.0), Says::Nothing, Says::Over(2.0), Says::Over(65.0)]
    );
}

/// A shot of the gun `gun` that began at `began`.
fn shot_by(gun: u64, began: f64) -> vec::Vec<u64> {
    let mut shot = shot_of(began);
    shot[bullet::SOURCE_WEAPON / 8] = gun;
    shot
}

/// Guns at these addresses, each with a runtime ID.
fn guns(at: Range<usize>) -> impl Iterator<Item = (usize, u64)> + Clone {
    at.map(|own| (own, own as u64 + 5_000))
}

/// What a player shot since the hand-over flies on through a later look, and what others shot does not; when the player's
/// ship is put its shots until then are over. What was in the air at the hand-over is over for both.
#[test]
fn a_players_shots_fly_on_through_the_later_looks() {
    let marks = Marks::new();
    let says = |gun: u64, began: f64, sector: usize| {
        let mut shot = shot_by(gun, began);
        marks.says(Address::new(shot.as_mut_ptr() as usize), || Some(sector))
    };
    marks.note(7, 10.0); // the hand-over
    marks.begins(7);
    assert!(marks.note_guns(7, guns(100..102), 10.0));
    assert_eq!([says(100, 9.0, 7), says(55, 9.0, 7)], [Says::PlayersOver(10.0), Says::Over(10.0)]);
    marks.note(7, 12.0); // a look behind a put of others
    assert_eq!([says(100, 11.0, 7), says(101, 11.0, 7)], [Says::FliesOn; 2]);
    assert_eq!([says(100, 10.0, 7), says(55, 11.0, 7)], [Says::PlayersOver(10.0), Says::Over(12.0)]);
    assert!(marks.note_guns(7, guns(100..102), 14.0)); // the player's ship is put, and all look
    marks.note(7, 14.0);
    assert_eq!([says(100, 13.0, 7), says(100, 14.0 + STEP, 7)], [Says::PlayersOver(14.0), Says::Nothing]);
    marks.note(8, 20.0); // another sector, whose hand-over did not see that ship
    assert_eq!([says(100, 15.0, 8), says(0, 15.0, 8)], [Says::Over(20.0); 2]);
    marks.note(7, 30.0);
    marks.begins(7); // the next hand-over, and the player is gone
    assert_eq!(says(100, 25.0, 7), Says::Over(30.0));
}

/// A ship with more guns than there is room for has none noted, not some of them; the room is there again when a sector
/// begins anew.
#[test]
fn guns_without_room_are_like_all_others() {
    let marks = Marks::new();
    marks.note(7, 10.0);
    assert!(marks.note_guns(7, guns(1..501), 10.0) && !marks.note_guns(7, guns(501..601), 10.0));
    marks.note(7, 12.0);
    let says = |gun: u64| {
        let mut shot = shot_by(gun, 11.0);
        marks.says(Address::new(shot.as_mut_ptr() as usize), || Some(7))
    };
    assert_eq!([says(500), says(501)], [Says::FliesOn, Says::Over(12.0)]);
    marks.begins(7);
    assert!(marks.note_guns(7, guns(501..601), 10.0));
    assert_eq!([says(500), says(501)], [Says::Over(12.0), Says::FliesOn]);
}

/// A gun that is not there any more when a look begins is forgotten: what another one at its address shot is over like all
/// else. The other guns of the sector, and those elsewhere, stay.
#[test]
fn a_dead_gun_leaves_no_place_to_another() {
    let marks = Marks::new();
    let says = |gun: u64, sector: usize| {
        let mut shot = shot_by(gun, 11.0);
        marks.says(Address::new(shot.as_mut_ptr() as usize), || Some(sector))
    };
    marks.note(7, 10.0);
    marks.note(8, 10.0);
    assert!(marks.note_guns(7, guns(100..102), 10.0) && marks.note_guns(8, guns(200..201), 10.0));
    let is_there = |gun: usize, runtime: u64| (gun, runtime) == (101, 5_101);
    marks.keep_guns(7, is_there);
    marks.note(7, 12.0);
    marks.note(8, 12.0);
    assert_eq!([says(100, 7), says(101, 7), says(200, 8)], [Says::Over(12.0), Says::FliesOn, Says::FliesOn]);
}

/// A killed gun is gone from the moment it has no parent any more, although X4 still finds it for somebody who holds it, as it
/// is where nobody does. Until then, and alive without a parent, it stands.
#[test]
fn a_dead_gun_that_is_still_held_is_gone() {
    let marks = Marks::new();
    let mut gun = [0u64; component::LIFECYCLE / 8 + 1];
    let at = Address::new(gun.as_mut_ptr() as usize);
    let is = |lifecycle: u32, parent: usize| {
        at.offset(component::LIFECYCLE).store_plain::<u8>(lifecycle as u8);
        at.offset(component::PARENT.offset).store_plain::<usize>(parent);
    };
    let spared_behind_a_look = |found: Option<Address>| {
        marks.begins(7);
        marks.note(7, 10.0);
        assert!(marks.note_guns(7, [(at.value(), 5_100)].into_iter(), 10.0));
        marks.keep_guns(7, |own, _| stands(own, found));
        marks.note(7, 12.0);
        let mut shot = shot_by(at.value() as u64, 11.0);
        marks.says(Address::new(shot.as_mut_ptr() as usize), || Some(7)) == Says::FliesOn
    };
    for (lifecycle, parent, spared) in [(0, 9, true), (0, 0, true), (DEAD, 9, true), (DEAD, 0, false)] {
        is(lifecycle, parent);
        assert_eq!(spared_behind_a_look(Some(at)), spared, "{lifecycle} {parent}");
    }
    assert!(!spared_behind_a_look(None), "nobody holds it");
    is(0, 9);
    assert!(!spared_behind_a_look(Some(at.offset(8))), "another one has its number");
}

/// The number all PCs compare is another one when a sector or a step is.
#[test]
fn the_sum_tells_which_and_when() {
    let one = sum(0, 7, 100);
    assert!(one != sum(0, 8, 100) && one != sum(0, 7, 101));
    assert_eq!(sum(one, 8, 100), sum(sum(0, 8, 100), 7, 100), "in no order within a step");
}
