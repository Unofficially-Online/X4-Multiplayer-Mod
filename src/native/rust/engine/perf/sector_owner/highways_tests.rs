//! Tests of what every PC has on a super highway.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::highways::{body_steps, gather, holds, keep_first, level, show};

/// The highway has one of two levels and never the cluster's; a thing on it has the highway's from X4, and a player's ship is never
/// less than next to one.
#[test]
fn a_highway_is_seen_or_far_away() {
    let of = |is_highway, is_seen, is_players| level(is_highway, is_seen, is_players).level;
    assert_eq!([of(true, true, false), of(true, false, false)], [7, 2]);
    assert_eq!([of(false, true, true), of(false, false, true)], [9, 9]);
    assert_eq!([of(false, true, false), of(false, false, false)], [0, 0]);
    assert!(level(true, false, false).is_highway && !level(false, true, true).is_highway);
}

/// Somebody on a highway of another cluster is no viewer of this one, whatever level this cluster has here; whoever is next to
/// it or on it is.
#[test]
fn the_level_of_the_cluster_does_not_count() {
    let of = |is_highway, is_seen| level(is_highway, is_seen, false);
    let with = |is_highway, is_seen| [0, 1, 2, 3, 6, 7, 8].map(|seen| of(is_highway, is_seen).with(seen));
    assert_eq!(with(true, false), [2, 2, 2, 2, 6, 7, 8]);
    assert_eq!(with(true, true), [7, 7, 7, 7, 7, 7, 8]);
    // A ship there has the level of the highway from X4.
    assert_eq!(with(false, false), [0, 1, 2, 3, 6, 7, 8]);
    assert_eq!(level(false, false, true).with(7), 9);
}

/// A ship that is to have a body keeps one that is in its highway's scene, and else gets one there; any other loses what it has.
#[test]
fn a_body_is_in_the_scene_of_its_highway() {
    assert_eq!(
        [None, Some(true), Some(false)].map(|own| body_steps(true, own)),
        [[false, true], [false; 2], [true; 2]]
    );
    assert_eq!(
        [None, Some(true), Some(false)].map(|own| body_steps(false, own)),
        [[false; 2], [true, false], [true, false]]
    );
}

/// By another rule never; by a join until nobody owns anything, and at least until the look behind the one that found it.
#[test]
fn a_join_ends_it_when_all_is_the_same_everywhere() {
    assert!(!holds(false, true, false, false));
    assert!(holds(true, false, false, true), "the first look of a session");
    assert!(holds(true, true, true, true), "a sector is another PC's still");
    assert!(holds(true, false, true, false), "the views count from the next step on");
    assert!(!holds(true, false, true, true));
}

/// The same clusters give the same list, in whatever order the players are asked.
#[test]
fn clusters_are_a_set() {
    let (mut one, mut other) = ([7; 32], [0; 32]);
    assert!(gather(&mut one, [30, 10, 0, 30, 20].into_iter()));
    assert!(gather(&mut other, [20, 30, 10].into_iter()));
    assert_eq!(one, other);
    assert_eq!(one[28..], [0, 10, 20, 30]);
    assert!(gather(&mut one, core::iter::empty()));
    assert_eq!(one, [0; 32]);
    assert!(gather(&mut one, 1..=32) && !gather(&mut other, 1..=33));
}

/// Of two players in one cluster the first one named counts, on every PC, whoever plays there.
#[test]
fn the_first_player_of_a_cluster_counts() {
    let mut all = [(0, 0); 32];
    for (cluster, sector) in [(20, 201), (10, 101), (20, 202), (10, 102)] {
        keep_first(&mut all, cluster, sector);
    }
    assert_eq!(all[..3], [(20, 201), (10, 101), (0, 0)]);
    (30..100).for_each(|cluster| keep_first(&mut all, cluster, cluster * 10));
    assert_eq!((all[1], all[31]), ((10, 101), (59, 590)), "without room nothing is lost of what is there");
}

/// X4 reads its world's word 0x230 for the player, none with 0, and then the player's word 0x70 for the sector.
#[test]
fn x4_finds_the_sector_or_nobody() {
    let world = [const { AtomicUsize::new(0) }; 0x230 / 8 + 1];
    let player = || world[0x230 / 8].load(Relaxed);
    assert_eq!(player(), 0);
    show(&world, 0x7000);
    assert_eq!(player(), world.as_ptr() as usize);
    assert_eq!(world[0x70 / 8].load(Relaxed), 0x7000);
    show(&world, 0);
    assert_eq!((player(), world[0x70 / 8].load(Relaxed)), (0, 0));
}
