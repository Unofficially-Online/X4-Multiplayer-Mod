//! Stations beside a highway, without X4: made-up places and addresses.
extern crate std;

use std::vec::Vec;

use super::*;

/// Three stations of two places, as a PC whose memory has them at `at` lists them; X4's sort: by place, then address.
fn listed(at: [usize; 3]) -> Vec<Beside> {
    let mut list: Vec<Beside> =
        [0.5, 0.25, 0.5].iter().zip(at).map(|(&place, station)| Beside { place, pad: 0, station }).collect();
    list.sort_by(|one, next| one.place.total_cmp(&next.place).then(one.station.cmp(&next.station)));
    list
}

/// Which of the three stations (1, 2, 3) lies at `station`.
fn rank_in(at: [usize; 3]) -> impl Fn(usize) -> Rank {
    move |station| [at.iter().position(|&it| it == station).map_or(0, |n| n as u64 + 1), 0]
}

/// The stations in the order the sign maker gets them, and what was seen.
fn parted(at: [usize; 3], ours: bool) -> (Vec<u64>, Seen) {
    let mut list = listed(at);
    let seen = part(&mut list, ours, 77, Seen::default(), rank_in(at));
    (list.iter().map(|it| rank_in(at)(it.station)[0]).collect(), seen)
}

/// Two PCs with the stations elsewhere in memory: X4 lists them otherwise, we alike.
#[test]
fn the_order_does_not_hang_on_the_memory() {
    let [here, there] = [[0x1000, 0x2000, 0x3000], [0x3000, 0x2000, 0x1000]];
    let [(x4_here, _), (x4_there, seen)] = [here, there].map(|at| parted(at, false));
    assert_eq!((x4_here, x4_there), (std::vec![2, 1, 3], std::vec![2, 3, 1]));
    assert_eq!(seen.sum, seen.x4, "switched off, X4's order goes on");
    let [(ours_here, a), (ours_there, b)] = [here, there].map(|at| parted(at, true));
    assert_eq!((&ours_here[..], &ours_there[..]), (&[2, 1, 3][..], &[2, 1, 3][..]));
    assert_eq!((a.sum, a.roads, a.stations, a.ties, a.last), (b.sum, 1, 3, 1, [77, 1, 3]));
    assert_eq!((b.roads, b.stations, b.ties, b.last), (1, 3, 1, [77, 1, 3]));
    assert_eq!((a.turned, b.turned), (0, 1));
    assert_ne!(a.x4, b.x4, "without us the two would have parted");
}

/// The test's help makes one PC's memory that of the other, and leaves other places alone.
#[test]
fn a_test_turns_the_memory_round() {
    let [here, there] = [[0x1000, 0x2000, 0x3000], [0x3000, 0x2000, 0x1000]];
    let mut list = listed(here);
    turn(&mut list);
    let names = |at, list: &[Beside]| list.iter().map(|it| rank_in(at)(it.station)[0]).collect::<Vec<u64>>();
    assert_eq!(names(here, &list), names(there, &listed(there)));
}

/// No two stations at one place: nothing is moved, whatever the memory; no station at all: nothing is counted.
#[test]
fn other_places_stay_as_they_are() {
    let places = [0.125, 0.25, 0.5];
    let mut list = places.map(|place| Beside { place, pad: 0, station: (place * 8192.0) as usize });
    let before = list;
    let seen = part(&mut list, true, 5, Seen::default(), |station| [u64::MAX - station as u64, 0]);
    assert_eq!(list, before);
    assert_eq!((seen.roads, seen.stations, seen.ties, seen.turned, seen.last), (1, 3, 0, 0, [0; 3]));
    assert_eq!(seen.sum, seen.x4);
    assert_eq!(part(&mut [], true, 5, seen, |_| [0; 2]), seen);
}

/// What X4 lists: 16 bytes, the station behind the place.
#[test]
fn a_station_is_listed_as_x4_does() {
    assert_eq!(size_of::<Beside>(), 16);
    assert_eq!(core::mem::offset_of!(Beside, station), 8);
}
