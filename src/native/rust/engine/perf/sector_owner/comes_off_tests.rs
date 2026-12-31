extern crate std;

use x4::Cell;

use super::comes_off::{Rider, only_in, pair};

/// Somebody on a highway, at `at`.
fn rider(road: u64, ship: u64, at: u32) -> Cell<Rider> {
    Cell::new(Rider { road, ship, at: [at; 4] })
}

/// Who flies on is not told, who came on and who came off are, with the place of the look they were in; from one highway to another
/// is both.
#[test]
fn only_who_comes_on_or_off_is_told() {
    let last = [rider(1, 10, 5), rider(1, 11, 5), rider(2, 12, 5)];
    let now = [rider(2, 12, 6), rider(1, 10, 6), rider(2, 11, 6), rider(1, 13, 6)];
    let told = |these: &[Cell<Rider>], those: &[Cell<Rider>]| -> std::vec::Vec<_> {
        only_in(these, those).map(|own| (own.road, own.ship, own.at[0])).collect()
    };
    assert_eq!(told(&now, &last), [(2, 11, 6), (1, 13, 6)]);
    assert_eq!(told(&last, &now), [(1, 11, 5)]);
    assert!(told(&last, &last).is_empty());
}

/// The first number stands in front, and a sign in the second does not reach it.
#[test]
fn two_numbers_go_into_one() {
    assert_eq!(pair(1.5_f32.to_bits(), (-2.0_f32).to_bits()), 0x3fc0_0000_c000_0000);
}
