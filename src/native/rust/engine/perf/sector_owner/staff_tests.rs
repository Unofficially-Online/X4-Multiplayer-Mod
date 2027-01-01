//! Who is aboard and who works there, from X4's lists as they lie in memory.
extern crate std;

use x4::Address;

use super::staff::Staff;

/// Somebody aboard: the macro, the seed, the work with the skills, when they arrive.
type Person = [u64; 4];
/// Three of a crew.
const CREW: [Person; 3] = [
    [0x7000, 0x51, 0x0403_0000_0002, 0],
    [0x7000, 0x52, 0x0101_0000_0001, 0],
    [0x7100, 0x53, 0x0202_0000_0001, 0],
];

/// The numbers of a ship with this key and crew.
fn of_crew(key: u64, crew: &[Person]) -> Staff {
    let first = crew.as_ptr().expose_provenance();
    let list = [first, first + size_of_val(crew)];
    let mut all = Staff::default();
    all.add_crew(key, Address::new(list.as_ptr().expose_provenance()));
    all
}

/// A race as X4 keeps it: the hash of its name, a word, and there the race begins.
#[repr(C)]
struct Race([u64; 3]);

impl Race {
    /// Where it is.
    fn at(&self) -> u64 {
        (core::ptr::from_ref(self).expose_provenance() + 0x10) as u64
    }
}

/// The numbers of a station with these workers. X4's list has them there itself, or somewhere else.
fn of_workers(all: &[(&Race, u64)], is_inside: bool) -> Staff {
    let mut records = std::vec![0u64; 6 * all.len()];
    for (record, (race, many)) in records.chunks_exact_mut(6).zip(all) {
        // what X4 keeps beside the number is no worker
        record[..3].copy_from_slice(&[race.at(), 0xabcd_0000_0000 << 16 | many, 0x9999]);
    }
    let mut list = [records.as_ptr().expose_provenance() as u64, 0, 0, 0, 0, 0, 4, all.len() as u64];
    if is_inside {
        list[..6].copy_from_slice(&records);
        list[6] = 1;
    }
    let mut own = Staff::default();
    own.add_workers(0x77, Address::new(list.as_ptr().expose_provenance()));
    own
}

#[test]
fn a_crew_is_the_same_only_with_the_same_people_in_the_same_order() {
    let own = of_crew(0x99, &CREW);
    assert_eq!((own.crewmen, own.coming, own.posts, own.labourers), (3, 0, 0, 0));
    assert_eq!(own, of_crew(0x99, &CREW));
    let [a, b, c] = CREW;
    assert_ne!(own.crew, of_crew(0x99, &[b, a, c]).crew);
    assert_ne!(own.crew, of_crew(0x99, &[a, b]).crew);
    assert_ne!(own.crew, of_crew(0x98, &CREW).crew);
    // One lesson that one PC lost.
    assert_ne!(own.crew, of_crew(0x99, &[a, b, [c[0], c[1], c[2] + (1 << 32), 0]]).crew);
    // The macro's address is each PC's own.
    assert_eq!(own, of_crew(0x99, &[[0x1234, a[1], a[2], 0], b, c]));
}

#[test]
fn who_is_on_the_way_is_a_number_of_its_own() {
    let [a, b, c] = CREW;
    let own = of_crew(0x99, &CREW);
    let at = |when: f64| of_crew(0x99, &[a, b, [c[0], c[1], c[2] | 0x800, when.to_bits()]]);
    assert_eq!((at(350.5).crew, at(350.5).crewmen), (own.crew, own.crewmen));
    assert_ne!(at(350.5).coming, 0);
    assert_ne!(at(350.5).coming, at(350.75).coming);
    // An order is to take them elsewhere: that is in the orders.
    assert_eq!(of_crew(0x99, &[a, b, [c[0], c[1], c[2] | 0x8000, 0]]), own);
}

#[test]
fn a_list_that_is_none_has_nobody() {
    let mut all = Staff::default();
    all.add_crew(1, Address::NULL);
    let first = CREW.as_ptr().expose_provenance();
    let wild = [first, first + (1 << 30)];
    all.add_crew(1, Address::new(wild.as_ptr().expose_provenance()));
    let turned = [first, first - 0x20];
    all.add_crew(1, Address::new(turned.as_ptr().expose_provenance()));
    all.add_workers(1, Address::NULL);
    assert_eq!((all.crewmen, all.coming, all.labour, all.labourers), (0, 0, 0, 0));
}

#[test]
fn who_is_at_a_post_counts_by_the_post_and_the_skills() {
    let own = |post, work| {
        let mut all = Staff::default();
        all.add_post(0x99, post, work);
        all.posts
    };
    assert_eq!(own(1, 0x0403_0000_0002), own(1, 0x5500_0403_0000_0802));
    assert_ne!(own(1, 0x0403_0000_0002), own(2, 0x0403_0000_0002));
    assert_ne!(own(1, 0x0403_0000_0002), own(1, 0x0404_0000_0002));
}

#[test]
fn workers_count_by_the_race_wherever_x4_keeps_them() {
    let races = [Race([0x811c, 0, 0]), Race([0x9dc5, 0, 0])];
    let [a, b] = &races;
    let own = of_workers(&[(a, 1_200), (b, 300)], false);
    assert_eq!(own.labourers, 1_500);
    // Another PC has the races at other addresses, so in another order.
    let there = [Race([0x9dc5, 0, 0]), Race([0x811c, 0, 0])];
    assert_eq!(own, of_workers(&[(&there[0], 300), (&there[1], 1_200)], false));
    // As many together, but of other races.
    let turned = of_workers(&[(a, 300), (b, 1_200)], false);
    assert_eq!(turned.labourers, own.labourers);
    assert_ne!(turned.labour, own.labour);
    // One race is in the list itself. One nobody is left of is none.
    assert_eq!(of_workers(&[(a, 1_200)], true), of_workers(&[(a, 1_200), (b, 0)], false));
}
