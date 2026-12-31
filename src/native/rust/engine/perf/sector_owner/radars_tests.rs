//! What a radar knows after it began anew, with two of our own.
extern crate std;
use std::{vec, vec::Vec};

use x4::Address;
use x4::data::active_gravidar_unit as active;

use super::radars::{EVENT, KIND, RAISES, WHOSE, begins, came, never, sees, take_out};

/// Bytes of a radar that looks around, as words.
const UNIT: usize = 0xc8 / 8;

/// The three words at `at` of a radar.
fn three(unit: &[u64; UNIT], at: usize) -> [u64; 3] {
    [0, 1, 2].map(|word| unit[at / 8 + word])
}

/// Two PCs whose radars saw others, at other times, know the same after it: nobody, and when to look first. The memory of
/// the lists stays X4's.
#[test]
fn two_that_saw_others_begin_alike() {
    let seen = [11u64, 12, 13, 14];
    let from = seen.as_ptr() as u64;
    let list = |count: u64| [from, from + 8 * count, from + 32];
    let after = |sees: u64, came: u64, things: u64, last: f64| {
        let mut second = list(things);
        let mut unit = [0u64; UNIT];
        unit[active::CONTACTS / 8..][..3].copy_from_slice(&list(sees));
        unit[active::ADDED_CONTACTS / 8..][..3].copy_from_slice(&list(came));
        unit[active::LAST_SCAN_TIME / 8..][..3]
            .copy_from_slice(&[last, last + 0.7, last - 3.0].map(f64::to_bits));
        unit[active::SECOND_CONTACTS / 8] = second.as_mut_ptr() as u64;
        assert_eq!(begins(Address::new(unit.as_mut_ptr() as usize), 9, 4701.5), sees);
        unit[active::SECOND_CONTACTS / 8] = 0;
        (unit, second)
    };
    let (here, there) = (after(4, 1, 2, 4700.0), after(2, 0, 3, 4699.5));
    assert_eq!(here, there);
    let (unit, second) = here;
    let empty = list(0);
    assert_eq!([three(&unit, active::CONTACTS), three(&unit, active::ADDED_CONTACTS), second], [empty; 3]);
    let times = three(&unit, active::LAST_SCAN_TIME).map(f64::from_bits);
    assert_eq!(times, [never(9), 4701.5, -1.0], "X4 tells a pilot of the first look, whomever it finds");
}

/// THE FAULT: a new autopilot's list is of the time -1, and X4 left it empty as long as the radar's last look was of -1, too, while
/// it made that of an autopilot which had flown before out of what the radar was told. Now it makes each of them, also one
/// made between the hand-over and the opening; and a radar that begins anew still has not looked.
#[test]
fn every_list_is_made_out_of_what_a_radar_is_told() {
    let makes = |list: f64, look: f64| (look - list).abs() >= 1e-7; // X4's own question
    let lists = [-1.0, 0.0, 4700.0, never(1041)];
    assert!(!makes(lists[0], -1.0) && makes(lists[2], -1.0));
    assert!(lists.into_iter().all(|list| makes(list, never(1117))));
    let mut unit = [0u64; UNIT];
    let own = Address::new(unit.as_mut_ptr() as usize);
    begins(own, 1117, 1.0);
    assert!(!came(own, |_| ()));
}

/// A radar's list is read in its order, up to its end; after it began anew it sees nobody.
#[test]
fn whom_a_radar_sees() {
    let seen = [11u64, 12, 13, 14];
    let from = seen.as_ptr() as u64;
    let (mut second, mut unit) = ([from; 3], [0u64; UNIT]);
    unit[active::CONTACTS / 8..][..3].copy_from_slice(&[from, from + 24, from + 32]);
    unit[active::ADDED_CONTACTS / 8..][..3].copy_from_slice(&[from; 3]);
    unit[active::SECOND_CONTACTS / 8] = second.as_mut_ptr() as u64;
    let own = Address::new(unit.as_mut_ptr() as usize);
    let all = || {
        let mut all = std::vec::Vec::new();
        sees(own, |other| all.push(other));
        all
    };
    assert_eq!(all(), [11, 12, 13]);
    assert_eq!((begins(own, 9, 1.0), all().len()), (3, 0));
}

/// THE FAULT: a look X4 had done before a crossing, and had not told yet, was heard behind it by one PC's pilot. Those of the ships
/// that crossed leave X4's list, whether first, last or side by side; what is no event, and everybody else's, stays in its order.
#[test]
fn a_look_from_before_leaves_the_list() {
    const WORDS: usize = 0x40 / 8;
    let run = |entries: &[(u32, u64)], crossed: &[u64]| {
        let mut all: Vec<[u64; WORDS]> = vec![[0; WORDS]; entries.len() + 1]; // the last one is the list's end
        let first = all.as_mut_ptr() as usize;
        let at = |i: usize| (first + i * WORDS * 8) as u64;
        let end = entries.len();
        for i in 0..=end {
            all[i][0] = at(if i == end { 0 } else { i + 1 });
            all[i][1] = at(if i == 0 { end } else { i - 1 });
            if let Some(&(kind, whose)) = entries.get(i) {
                all[i][KIND / 8] = kind.into();
                all[i][WHOSE / 8] = whose;
                all[i][EVENT / 8] = 0x1000 + i as u64;
            }
        }
        let mut list = [at(end), end as u64];
        let mut freed = vec![];
        let own = Address::new(list.as_mut_ptr() as usize);
        let gone = take_out(
            own,
            |whose, _| crossed.contains(&whose),
            |entry, event| freed.push((((entry.value() - first) / (WORDS * 8)), event.value() - 0x1000)),
        );
        assert!(freed.iter().all(|(entry, event)| entry == event));
        assert_eq!((gone, list[1]), (freed.len() as u64, (end - freed.len()) as u64));
        let walk = |way: usize| {
            let mut found = vec![];
            let mut now = all[end][way];
            while now != at(end) {
                let i = (now as usize - first) / (WORDS * 8);
                found.push(entries[i].1);
                now = all[i][way];
            }
            found
        };
        let (there, mut back) = (walk(0), walk(1));
        back.reverse();
        assert_eq!(there, back);
        there
    };
    let looks = [5, 7, 7, 8, 9, 5].map(|whose| (RAISES, whose));
    assert_eq!(run(&looks, &[7]), [5, 8, 9, 5]);
    assert_eq!(run(&looks, &[5, 9]), [7, 7, 8]);
    assert_eq!(run(&looks, &[5, 7, 8, 9]), Vec::<u64>::new());
    assert_eq!(run(&looks, &[6]), [5, 7, 7, 8, 9, 5]);
    assert_eq!(run(&[(1, 5), (RAISES, 5)], &[5]), [5], "a listener is no event");
    assert_eq!(run(&[], &[5]), Vec::<u64>::new());
}
