//! A look that we refused: whether X4 would write a line, and that nothing else of the look changes.
extern crate std;

use std::boxed::Box;

use x4::Address;

use super::quiet_looks::{Reports, hush};

/// Two properties on the way, the second one next, an answer that goes to 0x99, not done, and `reports` in the byte behind that.
fn words(reports: u64) -> [u64; 7] {
    [0x11, 2, 1, 0x44, 0x55, 0x99, 0x7766_5544_3322_0000 | reports << 8]
}

/// A look with that byte, and what `hush` made of both.
fn hushed(reports: u64) -> (Reports, [u64; 7]) {
    let way = Address::new(Box::leak(Box::new(words(reports))).as_ptr() as usize);
    (hush(way), way.load_plain::<[u64; 7]>())
}

/// THE FAULT: X4 wrote four lines for each look of a condition that was only put off.
#[test]
fn x4_writes_no_line_for_a_look_we_refused() {
    assert_eq!(hushed(1), (Reports::NoMore, words(0)));
}

/// A look with `?` says nothing anyway.
#[test]
fn a_look_that_says_nothing_is_let_be() {
    assert_eq!(hushed(0), (Reports::Never, words(0)));
}

/// Another X4 may have something else there.
#[test]
fn a_byte_we_do_not_know_is_let_be() {
    assert_eq!(hushed(2), (Reports::Odd, words(2)));
    assert_eq!(hushed(0xff), (Reports::Odd, words(0xff)));
}
