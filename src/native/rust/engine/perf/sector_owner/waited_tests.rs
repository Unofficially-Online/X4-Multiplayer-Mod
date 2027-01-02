//! How long a word waited at most.
extern crate std;

use std::string::String;

use x4::Row;

use super::waited::Waited;

/// The fields `of` writes.
fn shown(of: &Waited) -> String {
    let mut out = [0u8; 128];
    let mut row = Row::begin(&mut out);
    of.show(&mut row);
    let length = row.len();
    String::from_utf8_lossy(&out[..length]).trim().into()
}

/// The longest wait stays with what it was, and the long ones are counted, those shorter than it too.
#[test]
fn the_longest_wait_stands() {
    let own = Waited::new();
    assert_eq!(shown(&own), "sown_hp_waited=0:0:0:0 sown_hp_waited_long=0");
    own.add(100, 101, 0x4b0, 9);
    own.add(7_940, 8_600, 0x4a7, 2_000);
    own.add(8_243, 8_612, 0x580, 3);
    own.add(9_000, 9_001, 0x4b0, 1);
    own.add(9_005, 9_001, 0x4b0, 1);
    assert_eq!(shown(&own), "sown_hp_waited=660:4a7:2000:7940 sown_hp_waited_long=2");
}
