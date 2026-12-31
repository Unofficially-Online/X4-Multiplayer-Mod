//! That two PCs with the same jobs have the same numbers wherever the jobs lie, and that one job apart is seen and named.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::all_jobs::{Jobs, jobs, mains};

/// Words of a node: up, left, right at +0, +8, +0x10, the job's state at +0x570.
const NODE: usize = 0x578 / 8;

/// A PC with these jobs, as a tree in which each has the next one on its right.
struct Pc {
    /// The tree's own words: the header at +0x10, the first at +0x30, how many at +0x38.
    db: Box<[u64; 8]>,
    /// The jobs' nodes.
    _nodes: Vec<Box<[u64; NODE]>>,
    /// Their states: the random word, the ships that are out at +0x18 and those that wait at +0x30, first and end.
    states: Vec<Box<[u64; 8]>>,
}

/// Where `own` lies.
fn at<const N: usize>(own: &[u64; N]) -> u64 {
    core::ptr::from_ref(own).expose_provenance() as u64
}

impl Pc {
    /// With a random word, ships that are out and ships that wait for each job. Their addresses are not looked at.
    fn new(own: &[[u64; 3]]) -> Self {
        let states: Vec<Box<[u64; 8]>> = own
            .iter()
            .map(|&[word, out, wait]| Box::new([word, 0, 0, 8, 8 + out * 8, 0, 8, 8 + wait * 8]))
            .collect();
        let mut nodes: Vec<Box<[u64; NODE]>> = own.iter().map(|_| Box::new([0; NODE])).collect();
        let mut db = Box::new([0; 8]);
        let header = at(&db) + 0x10;
        let places: Vec<u64> = nodes.iter().map(|node| at(node)).collect();
        for (i, node) in nodes.iter_mut().enumerate() {
            node[0] = if i == 0 { header } else { places[i - 1] };
            node[2] = places.get(i + 1).copied().unwrap_or(0);
            node[0x570 / 8] = at(&states[i]);
        }
        // The header's left is the root, and the first in order is the root here.
        (db[3], db[6], db[7]) = (places[0], places[0], own.len() as u64);
        Self { db, _nodes: nodes, states }
    }

    /// Its numbers.
    fn jobs(&self) -> Jobs {
        jobs(Address::new(at(&self.db) as usize))
    }
}

/// 200 jobs, all a little different.
fn all() -> Vec<[u64; 3]> {
    (0..200).map(|i| [0x1234 + i * 7, i % 5, i % 3]).collect()
}

/// The same jobs at other addresses: the same numbers, and all are counted.
#[test]
fn the_same_jobs_are_the_same() {
    let [one, other] = [Pc::new(&all()), Pc::new(&all())].map(|pc| pc.jobs());
    assert_eq!((one.counts, one.sum, one.parts), (other.counts, other.sum, other.parts));
    assert_eq!(one.counts, [200, all().iter().map(|job| job[1]).sum(), all().iter().map(|job| job[2]).sum()]);
}

/// The random word of job 137 turned once more, or a ship more out, or one less waiting: the sum parts, and one row and one
/// column, which are the job's.
#[test]
fn a_job_apart_is_named() {
    let same = Pc::new(&all()).jobs();
    for (which, by) in [(0, 1), (1, 1), (2, u64::MAX)] {
        let mut own = all();
        own[137][which] = own[137][which].wrapping_add(by);
        let other = Pc::new(&own).jobs();
        assert!(same.sum != other.sum);
        let apart = [0, 1].map(|side| {
            let pairs = same.parts[side].iter().zip(&other.parts[side]).enumerate();
            pairs.filter(|(_, (a, b))| *a & 0xfff != *b & 0xfff).map(|(i, _)| i).collect::<Vec<_>>()
        });
        assert_eq!(apart, [[137 / 64], [137 % 64]]);
    }
}

/// Ship 5 counts for the sector 70 on one PC and for 71, or for none, on the other: the number parts, and who has none is
/// counted. In which order the ships stand on the list is nothing, and one without a job is left out.
#[test]
fn a_ship_that_counts_for_another_sector_shows() {
    let number = |ships: &[u64], fifth: u64| {
        let mut pc = Pc::new(&[[7, 0, 0]]);
        let ends = ships.as_ptr_range();
        pc.states[0][3] = ends.start.expose_provenance() as u64;
        pc.states[0][4] = ends.end.expose_provenance() as u64;
        let noted = |ship: u64| (ship != 9).then_some([ship, if ship == 5 { fifth } else { 60 + ship }]);
        mains(Address::new(at(&pc.db) as usize), noted)
    };
    let same = number(&[4, 5, 6], 70);
    assert_eq!((same[1], number(&[6, 9, 4, 5], 70)), (0, same));
    assert_ne!(number(&[4, 5, 6], 71)[0], same[0]);
    assert_eq!(number(&[4, 5, 6], 0)[1], 1);
}
