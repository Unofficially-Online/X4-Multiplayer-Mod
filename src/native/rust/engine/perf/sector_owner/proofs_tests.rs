//! Tests of the line of sectors two PCs look at before they are handed over.
extern crate std;
use std::vec::Vec;

use super::awaited::LOOKS;
use super::proofs::{EACH, LISTED, Line, Look, Work};

/// The sector `key` with so many objects.
fn look(key: u64, objects: u32) -> Look {
    Look { key, owner: 2, asked: 1, name: key + 100, objects, is_quick: false }
}

/// What a step does of `line`: the sectors by their keys, and the work.
fn step<const N: usize>(line: &Line<N>) -> Vec<(u64, Work)> {
    let (mut done, mut spent) = (Vec::new(), 0);
    let budget = line.budget();
    while spent < budget
        && let Some((look, work, cost)) = line.next(budget)
    {
        spent += cost;
        done.push((look.key, work));
    }
    done
}

/// Every object of a large sector is read once, no step has more than its share, and the next sector begins in the step this
/// one ends in.
#[test]
fn a_large_sector_goes_over_some_steps() {
    let line = Line::<4>::new();
    let objects = 22_437;
    assert!(line.add(look(7, objects)) && line.add(look(8, 100)));
    let steps: Vec<_> = core::iter::from_fn(|| Some(step(&line)).filter(|step| !step.is_empty())).collect();
    let of = objects.div_ceil(EACH);
    let work: Vec<_> = steps.iter().flatten().filter(|(key, _)| *key == 7).map(|&(_, work)| work).collect();
    let lists = objects / LISTED + 1;
    let listed: Vec<_> = (0..lists).map(|at| Work::List { first: at == 0, last: at + 1 == lists }).collect();
    assert_eq!(work[..lists as usize], listed);
    let read: Vec<_> = (0..of).map(|part| Work::Read { part, of }).collect();
    assert_eq!(work[lists as usize..work.len() - 1], read);
    assert_eq!(work.last(), Some(&Work::End));
    assert!(steps.iter().all(|step| step.iter().filter(|(key, _)| *key == 7).count() <= 3));
    assert!(steps.len() <= 60, "{}", steps.len());
    let small = [Work::List { first: true, last: true }, Work::Read { part: 0, of: 1 }, Work::End];
    assert_eq!(steps.last().unwrap().iter().filter(|(key, _)| *key == 8).count(), small.len());
    assert_eq!(line.next(EACH), None);
}

/// Two PCs that note the same do the same in every step, also when a sector is told once more or is handed over meanwhile:
/// that one begins anew, and those behind it go on.
#[test]
fn every_pc_does_the_same() {
    let lines = [Line::<4>::new(), Line::<4>::new()];
    let mut seen = [Vec::new(), Vec::new()];
    for (line, seen) in lines.iter().zip(&mut seen) {
        assert!(line.add(look(1, 5_000)) && line.add(look(2, 900)));
        for at in 0..40 {
            match at {
                3 => assert!(line.add(look(1, 5_001)), "told once more: it goes to the end"),
                5 => line.keep(|look| look.key != 2),
                6 => assert!(line.add(look(3, 0))),
                _ => {}
            }
            seen.push(step(line));
        }
    }
    assert_eq!(seen[0], seen[1]);
    let of_first: Vec<_> = seen[0].iter().flatten().filter(|(key, _)| *key == 1).map(|own| own.1).collect();
    assert_eq!(of_first.iter().filter(|&&work| work == Work::End).count(), 1);
    assert_eq!(of_first.iter().filter(|work| matches!(work, Work::List { first: true, .. })).count(), 2);
    assert!(seen[0].iter().flatten().any(|&own| own == (3, Work::End)), "one with nothing in it ends, too");
    assert!(seen[0].last().unwrap().is_empty());
}

/// THE WAIT (s73-busy: 28 steps a proof, for a player who stood there): a sector somebody waits for is through in some steps,
/// also behind another one, and the steps are as before when it is.
#[test]
fn a_sector_somebody_waits_for_is_read_quickly() {
    let line = Line::<3>::new();
    assert!(line.add(look(1, 5_000)) && line.add(Look { is_quick: true, ..look(2, 19_000) }));
    assert_eq!(line.budget(), LOOKS);
    let steps: Vec<_> = core::iter::from_fn(|| Some(step(&line)).filter(|step| !step.is_empty())).collect();
    assert!(steps.len() <= 16, "{}", steps.len());
    assert!(line.add(look(3, 5_000)));
    assert_eq!(line.budget(), EACH);
}

/// There is room for so many; when all sectors go at one time a step does more, and all are through in some steps.
#[test]
fn many_sectors_go_faster() {
    let line = Line::<3>::new();
    assert!((1..=3).all(|key| line.add(look(key, 40_000))));
    assert!(!line.add(look(4, 1)) && line.add(look(3, 40_000)), "no room for a fourth one");
    assert_eq!(line.budget(), 120_000 / 64);
    let steps = core::iter::from_fn(|| Some(step(&line)).filter(|step| !step.is_empty())).count();
    assert!((100..200).contains(&steps), "{steps}");
    assert_eq!(line.budget(), EACH);
}
