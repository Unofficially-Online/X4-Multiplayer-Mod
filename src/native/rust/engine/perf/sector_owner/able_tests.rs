//! What a far ship works out while its sector's ships are told and not level.
use x4::Address;

use super::able::{is_spared, worked_out};

/// While no sector is in that state nothing is asked of a ship: this one is none.
#[test]
fn a_ship_is_left_alone_while_no_sector_is_behind() {
    worked_out(Address::new(8));
    worked_out(Address::NULL);
    assert!(![8, 0].map(Address::new).into_iter().any(is_spared));
}
