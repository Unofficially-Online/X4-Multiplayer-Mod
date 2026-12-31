//! Tests of the rule that shares the sectors out.
extern crate std;

use std::vec;
use std::vec::Vec;

use super::plan::{FROM_DEFAULT, NAMED_MAX, Named, Plan};
use super::share::{Place, share};

/// Clusters in a row, 10 apart, the `i`-th with key 100 + i and one sector for each number in `objects[i]`, whose keys
/// go on from 1.
fn row(objects: &[&[u64]]) -> Vec<Place> {
    let mut places = Vec::new();
    for (i, sectors) in objects.iter().enumerate() {
        for &objects in *sectors {
            let key = places.len() as u64 + 1;
            places.push(Place { key, cluster: 100 + i as u64, at: [10.0 * i as f32, 0.0, 0.0], objects });
        }
    }
    places
}

/// The owners as told, None when nothing was shared.
fn owners(mut places: Vec<Place>, players: &[(u32, u64)]) -> Option<Vec<(u64, u32)>> {
    let mut told = Vec::new();
    share(&mut places, players, |key, slot| told.push((key, slot))).map(|()| told)
}

/// Each player has its own cluster whole; the others go to the nearer one while the two have as much.
#[test]
fn neighbours_go_together() {
    let places = row(&[&[1, 1], &[2], &[2], &[2], &[2], &[2]]);
    let told = owners(places, &[(1, 1), (2, 7)]).expect("shared");
    assert_eq!(told, [(1, 1), (2, 1), (3, 1), (4, 1), (5, 2), (6, 2), (7, 2)]);
}

/// Who has more objects waits: one full cluster stands against many empty ones.
#[test]
fn the_work_is_shared_not_the_count() {
    let places = row(&[&[100], &[1], &[1], &[1], &[1]]);
    let told = owners(places, &[(1, 1), (2, 5)]).expect("shared");
    assert_eq!(told, [(1, 1), (2, 2), (3, 2), (4, 2), (5, 2)]);
}

/// Neither the order X4 lists the sectors in nor that of the players says anything: every PC comes to the same.
#[test]
fn every_order_gives_the_same() {
    let places = row(&[&[3], &[1, 4], &[1], &[5], &[9, 2], &[6], &[5]]);
    let players = [(1, 2), (2, 7), (3, 5)];
    let told = owners(places.clone(), &players).expect("shared");
    assert_eq!(told.len(), places.len());
    let mut turned = players;
    for turn in 0..places.len() {
        let mut other = places.clone();
        other.rotate_left(turn);
        other.reverse();
        turned.rotate_left(1);
        assert_eq!(owners(other, &turned).as_ref(), Some(&told));
    }
}

/// Two players in one cluster: nobody owns it, and both take their share from there.
#[test]
fn a_shared_cluster_is_nobodys() {
    let places = row(&[&[5, 5], &[1], &[1]]);
    assert_eq!(owners(places, &[(1, 1), (2, 2)]).expect("shared"), [(3, 1), (4, 2)]);
}

/// A player in no known sector, or more clusters than there is room for: nothing is shared, and nothing told.
#[test]
fn what_is_not_known_is_not_shared() {
    assert_eq!(owners(row(&[&[1], &[1]]), &[(1, 1), (2, 9)]), None);
    let many: Vec<&[u64]> = vec![&[1]; NAMED_MAX + 1];
    assert_eq!(owners(row(&many), &[(1, 1)]), None);
}

/// The switch's word for the rule: it waits until it is filled, once; another plan has another sum.
#[test]
fn the_plan_waits_for_the_rule() {
    let plan = Plan::new();
    plan.take(b"all@900").expect("the rule");
    assert!(plan.waits());
    assert_eq!((plan.count(), plan.from(), plan.owner_of(5, |_| false)), (0, 900, 0));
    let named = |key, slot| Named { key, slot, ..Named::default() };
    assert!(!plan.fill(&[named(1, 1); NAMED_MAX + 1]) && plan.waits());
    assert!(plan.fill(&[named(5, 2), named(6, 1)]) && !plan.waits());
    assert_eq!((plan.owner_of(5, |_| false), plan.owner_of(6, |_| false)), (2, 1));
    let sum = plan.sum();
    assert!(plan.fill(&[named(5, 1), named(6, 2)]));
    assert_ne!(plan.sum(), sum);
    plan.take(b"5:2,6:1").expect("a list");
    assert!(!plan.waits());
    assert_eq!(plan.from(), FROM_DEFAULT);
    assert!(plan.take(b"all,5:2").is_none());
}
