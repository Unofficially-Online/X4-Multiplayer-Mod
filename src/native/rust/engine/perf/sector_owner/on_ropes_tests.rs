use super::on_ropes::{Load, Loads};
use super::told::Flight;

/// The load `runtime` in the sector `sector`, at rest in the middle of a zone.
const fn load(runtime: u64, sector: u64) -> Load {
    let flight = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 9, duty: 0, dock: 0 };
    Load { runtime, sector, flight, mover: None }
}

/// A thing that is taken in tow again is in the list once, as it was the last time.
#[test]
fn a_load_is_known_once() {
    let all = Loads::<2>::new();
    assert!(all.of(7).is_none());
    assert!(all.add(load(7, 100)) && all.add(load(8, 100)) && all.add(load(7, 200)));
    assert_eq!(all.of(7).map(|own| own.sector), Some(200));
    assert!(!all.add(load(9, 100)), "there is room for two");
    assert!(all.of(8).is_some() && all.of(9).is_none());
}

/// Those of a sector go together, and what stays is found as before.
#[test]
fn the_loads_of_a_sector_go_with_it() {
    let all = Loads::<4>::new();
    for (runtime, sector) in [(1, 100), (2, 200), (3, 100), (4, 200)] {
        assert!(all.add(load(runtime, sector)));
    }
    all.stay(|own| own.sector != 100);
    assert_eq!([1, 2, 3, 4].map(|own| all.of(own).is_some()), [false, true, false, true]);
    assert!(all.add(load(5, 300)) && all.add(load(6, 300)) && !all.add(load(7, 300)));
}
