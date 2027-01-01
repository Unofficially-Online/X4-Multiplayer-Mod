//! Tests of when the cells of rock fields are filled anew, and near whom nothing is put.
extern crate std;
use std::vec::Vec;

use x4::Address;
use x4::data::region_store;

use super::cells_anew::{
    Lives, Opened, change, forget, is_early, is_everyones, is_filled, lays, notes, word_of,
};

/// The views of the players 1 and 2, bit slot - 1.
const BOTH: u32 = 0b11;

/// THE FAULT: the cells of a store lie by the way its view came, also when it was emptied, so each PC had them in another order and
/// X4 gave the zones in them each other's numbers. X4 lays them anew itself once it is told that they have no places yet; no
/// other word of the store is touched.
#[test]
fn a_store_that_begins_empty_is_laid_by_x4_itself() {
    let mut store = [u64::MAX; 0x90 / 8];
    lays(Address::new(store.as_mut_ptr() as usize));
    let bytes: Vec<u8> = store.iter().flat_map(|own| own.to_le_bytes()).collect();
    let touched: Vec<_> = (0..bytes.len()).filter(|&at| bytes[at] != u8::MAX).collect();
    assert_eq!(touched, [region_store::proposed::GRID_LAID]);
    assert_eq!(bytes[touched[0]], 0);
}

/// Two players meet and part: each change is one, and says who is new. The first pass of a session is none.
#[test]
fn a_view_that_begins_or_ceases_to_count_is_a_change() {
    assert_eq!(change(u64::MAX, BOTH), None);
    assert_eq!(change(0b10, 0b10), None);
    assert_eq!(change(0b10, BOTH), Some(0b01));
    assert_eq!(change(BOTH.into(), 0b10), Some(0));
    assert_eq!(change(0b100, BOTH), Some(BOTH));
    // As long as nobody's view is left out all bits are set: the first look at the players is a change, and nobody is new.
    assert_eq!(change(u32::MAX.into(), BOTH), Some(0));
}

/// Counted are the cells of the views all PCs have, not those of a player only one PC draws, nor of one who is new to the others.
#[test]
fn only_the_cells_of_views_all_pcs_have_are_counted() {
    let of = |now, new| [1, 2, 3].map(|slot| is_everyones(slot, now, new));
    assert_eq!(of(0b010, None), [false, true, false]);
    assert_eq!(of(BOTH, Some(0b01)), [false, true, false]);
    assert_eq!(of(BOTH, Some(0)), [true, true, false]);
}

/// Who has just come into a cluster has not all rocks: X4 fills the cells near that view as on any arrival.
#[test]
fn a_view_has_its_rocks_some_steps_behind_its_coming() {
    let stays = Lives { cluster: 3, since: 0 }.now(7, false, 1_000);
    assert_eq!(stays, Lives { cluster: 7, since: 1_000 });
    let later = stays.now(7, false, 1_020);
    assert_eq!(later, stays);
    assert!(!later.has_rocks(false, false, 1_020) && !later.has_rocks(false, true, 1_039));
    assert!(later.has_rocks(false, false, 1_040) && later.has_rocks(false, true, 5_000));
    assert_eq!(later.now(8, false, 5_000), Lives { cluster: 8, since: 5_000 });
}

/// The first look at a view in a session: it is there for long, as on the PCs that have played on. A late joiner's first pass
/// may come with an opening, and the others leave out the rocks near all of them.
#[test]
fn a_view_seen_for_the_first_time_has_not_just_come() {
    let first = Lives::default().now(7, false, 1_000);
    assert_eq!(first, Lives { cluster: 7, since: 0 });
    let host = Lives { cluster: 7, since: 200 }.now(7, false, 1_000);
    assert!(first.has_rocks(false, false, 1_000) && host.has_rocks(false, false, 1_000));
    assert_eq!(first.now(8, false, 1_004), Lives { cluster: 8, since: 1_004 });
}

/// A view that begins to count has its rocks on the PC of its player alone. From the next pass on it is as any other.
#[test]
fn a_new_view_has_its_rocks_on_its_own_pc() {
    let new = Lives { cluster: 3, since: 2_970 }.now(7, true, 2_978);
    assert_eq!(new, Lives { cluster: 7, since: 0 });
    assert!(new.has_rocks(true, true, 2_978) && !new.has_rocks(true, false, 2_978));
    let next = new.now(7, false, 2_982);
    assert!(next.has_rocks(false, false, 2_982) && next == new);
}

/// From an opening on no rock is made there until the pass comes, and never longer than a few steps. Other sectors wait for
/// nothing.
#[test]
fn no_rock_is_made_between_an_opening_and_the_pass() {
    forget();
    assert!(!is_early(|| panic!("nobody asks where the rock lies"), 3_622));
    notes(Opened { sector: 5, cluster: 9, from: 3_624 });
    let waits = |sector: u64, tick: u64| is_early(|| sector, tick);
    assert!(waits(5, 3_622) && waits(5, 3_624) && waits(5, 3_628));
    assert!(!waits(6, 3_624) && !waits(0, 3_624) && !waits(5, 3_629));
    // It opens once more: the later step counts.
    notes(Opened { sector: 5, cluster: 9, from: 4_000 });
    assert!(waits(5, 4_004) && !waits(5, 4_005));
    // The pass for another sector does not count the cells of this one: its own is still to come.
    assert!(is_filled(6) && !is_filled(5));
    forget();
    assert!(!waits(5, 4_000) && is_filled(5));
}

/// The number of a record hangs on the place, the axes, the drift and the turn, and not on the word X4 leaves behind the place.
#[test]
fn a_record_is_known_by_where_its_rock_lies() {
    let own: [u32; 24] = core::array::from_fn(|at| at as u32 + 1);
    let other = |at: usize| {
        let mut words = own;
        words[at] ^= 1;
        word_of(&words)
    };
    assert_eq!(other(3), word_of(&own));
    assert!((0..own.len()).filter(|&at| at != 3).all(|at| other(at) != word_of(&own)));
}
