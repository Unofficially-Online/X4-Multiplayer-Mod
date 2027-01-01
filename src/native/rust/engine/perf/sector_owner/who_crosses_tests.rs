//! What a full log says of a ship that crosses, and of who is aboard.
extern crate std;

use x4::Row;

use super::people_list::{Stands, write};
use super::who_crosses::{CROSSES, Crossed, WORD, head};

/// The row names the ship, its sector and its numbers, and of everybody aboard what they are in, whether they have a body or not.
#[test]
fn a_ship_that_crosses_has_a_row_with_its_people() {
    let mut out = [0u8; 512];
    let mut row = Row::begin(&mut out);
    let own = Crossed {
        at: 1_309,
        ship: 0x3ff8c,
        sector: 0x98fcb,
        lists: 4,
        sum: 0xab,
        all: 2,
        words: 1,
        ..Crossed::default()
    };
    head(&mut row, &own, 0);
    let pilot =
        Stands { key: 0x92dce, parent: 0x3ff90, place: 0xcd, turn: 0x12, state: CROSSES, ..Stands::NONE };
    write(&mut row, pilot);
    write(&mut row, Stands { key: 0x92dcf, state: CROSSES | WORD, ..pilot });
    let length = row.len();
    let text = std::string::String::from_utf8(out[..length].to_vec()).unwrap();
    assert!(text.trim_start().starts_with("sector=98fcb crosses=3ff8c at=1309 lists=4 sum="), "{text}");
    assert!(text.contains(" all=2 words=1 lost=0 "), "{text}");
    assert!(text.ends_with(" *92dce:3ff90/cd.12/40/-/- *92dcf:3ff90/cd.12/c0/-/-"), "{text}");
}
