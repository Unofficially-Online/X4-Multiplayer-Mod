//! A zone in a mission's way, held by the script's record on every PC and by the guidance of one.
extern crate std;
use std::{boxed::Box, string::String, vec, vec::Vec};

use x4::{Address, Row};

use super::asked::{entry, stays};
use super::own::Own;
use super::{read, whose};

/// Inside the record's copy, the way's search and the record's end, where the zone's own function is called.
const COPIES: u32 = 0x0114_3ab1;
/// See `COPIES`.
const CLEARS: u32 = 0x0114_4591;
/// The step's own calls above all of them.
const STEP: [u32; 2] = [0x0112_2090, 0x009f_e08c];

fn is_own(calls: &[u32]) -> bool {
    whose::is_own(&[calls, &STEP].concat())
}

#[test]
fn the_guidance_and_the_map_are_this_pcs_own() {
    // the guidance's update copies the script's record, and lets the old way go
    assert!(is_own(&[COPIES, 0x0113_cc2b]));
    assert!(is_own(&[0x0113_ced4]));
    // a script asks for it
    assert!(is_own(&[COPIES, 0x0113_fb9d, 0x0120_df13]));
    // a mission more: the list of missions moves, the script's record first, the guidance's second
    assert!(!is_own(&[COPIES, 0x0115_50da, 0x0115_4720]));
    assert!(is_own(&[COPIES, 0x0115_50ee, 0x0115_4720]));
    // a mission ends
    assert!(is_own(&[CLEARS, 0x0115_8914, 0x0113_c834]));
    assert!(!is_own(&[CLEARS, 0x0115_8954, 0x0113_c834]));
    // the map draws an offer that every PC has in its own list, too
    assert!(is_own(&[COPIES, 0x00e8_045b, 0x00e7_13a8, 0x00e4_bc6b, 0x00dc_79d5]));
    assert!(!is_own(&[COPIES, 0x00e8_045b, 0x0115_48f2]));
}

#[test]
fn scripts_and_orders_are_everybodys() {
    // a script makes a mission; X4 empties the record it reads into
    assert!(!is_own(&[COPIES, 0x0115_8bc0, 0x0112_d183]));
    assert!(!is_own(&[CLEARS, 0x0114_404b, 0x0112_5d34]));
    assert!(is_own(&[CLEARS, 0x0114_404b, 0x0113_b98a]));
    // an order's place, and a script's own word
    assert!(!is_own(&[0x0107_625f, 0x0107_65ad]));
    assert!(!is_own(&[0x00cc_9be9]));
    assert!(!is_own(&[]));
}

#[test]
fn only_records_and_the_map_are_looked_at_closely() {
    assert!(whose::is_record(COPIES) && whose::is_record(CLEARS) && whose::is_record(0x00e4_a9ef));
    // a flight's places, an order's, a ship that enters a zone
    assert!(![0x00ea_33c5, 0x00ee_7ce1, 0x0107_625f, 0x006d_2a23].into_iter().any(whose::is_record));
}

#[test]
fn what_was_held_here_is_let_go_here() {
    let own = Own::new();
    assert!(own.add(7) && own.add(9) && own.add(7));
    assert!(own.take(7) && own.has(7) && own.take(9) && !own.has(9));
    // the third was held before the session: X4's list has it
    assert!(!own.take(9));
    let mut left = Vec::new();
    assert!(own.add(7));
    own.empty(|id| left.push(id));
    assert_eq!(left, [7, 7]);
    assert!(!own.take(7));
}

#[test]
fn a_course_from_the_save_stays_held_on_every_pc() {
    let own = Own::new();
    assert!(own.is_from_save(true) && !own.is_from_save(false));
    // a hold found no room: X4's list of this PC has it, and gets the letting go
    (0..).take_while(|id| own.add(*id)).for_each(drop);
    assert!(!own.is_from_save(true));
    own.empty(drop);
    assert!(own.is_from_save(true));
}

#[test]
fn what_finds_no_room_goes_to_x4_and_comes_back_from_there() {
    let own = Own::new();
    let count = (1..).take_while(|id| own.add(*id)).count() as u64;
    assert!(own.add(1) && !own.take(count + 1));
    assert!(own.take(count) && own.add(count + 1) && own.take(count + 1));
    let mut out = [0; 80];
    let mut row = Row::begin(&mut out);
    own.fields(&mut row);
    let length = row.len();
    let text = String::from_utf8(out[..length].to_vec()).expect("text");
    assert!(text.contains("zh_own_now=255") && text.contains("zh_own_full=1"), "{text}");
}

/// X4's list with three zones, 20 at the root: the number, the count and the time of each.
struct List(Vec<Box<[u64; 8]>>);

impl List {
    fn new(zones: [(u64, i32, f64); 3]) -> Self {
        let mut nodes = vec![Box::new([0; 8]); 4];
        for (node, (id, count, time)) in nodes[1..].iter_mut().zip(zones) {
            (node[4], node[5], node[6]) = (id, u64::from(count.cast_unsigned()), time.to_bits());
        }
        let at = |n: usize| nodes[n].as_ptr() as usize as u64;
        let (root, lower, higher) = (at(1), at(2), at(3));
        nodes[0][1] = root;
        (nodes[1][1], nodes[1][2]) = (lower, higher);
        Self(nodes)
    }

    fn head(&self) -> Address {
        Address::new(self.0[0].as_ptr() as usize)
    }
}

#[test]
fn an_empty_zone_stays_by_its_count_or_for_a_second() {
    let list = List::new([(20, 0, 50.0), (10, 2, 3.0), (30, 0, 99.5)]);
    let stay = |id, speed| entry(list.head(), id).map(|held| stays(held, 100.0, speed));
    assert_eq!(stay(20, 1.0), Some(false));
    assert_eq!(stay(10, 1.0), Some(true));
    assert_eq!(stay(30, 1.0), Some(true));
    assert_eq!(stay(20, 60.0), Some(true)); // the clock runs so fast
    assert_eq!(stay(15, 1.0), None);
    assert_eq!(entry(List::new([(20, 0, 0.0); 3]).head(), 0), None);
}

#[test]
fn one_is_the_cure_and_two_only_looks() {
    assert_eq!([&b""[..], b"0", b"1", b"2", b"12"].map(read), [0, 0, 1, 2, 0]);
}
