//! The rest of X4's region thread (`region_rests`).
use x4::Address;
use x4::data::region_manager::STORE_PASS_ARMED;

use super::region_rests::{self, HAS_REGIONS, REST_FRAMES};

/// The words of X4's manager: whether a pass may run, whether it has regions, and the frames it still rests.
fn after(armed: i32, has_regions: u8, frames: i32) -> (bool, i32, i32) {
    let mut words = [0_u64; 0x40];
    let manager = Address::new(words.as_mut_ptr() as usize);
    let (arms, rests) = (manager.offset(STORE_PASS_ARMED), manager.offset(REST_FRAMES));
    arms.store_plain::<i32>(armed);
    rests.store_plain::<i32>(frames);
    manager.offset(HAS_REGIONS).store_plain::<u8>(has_regions);
    let begins = region_rests::begins(manager);
    (begins, arms.load_plain::<i32>(), rests.load_plain::<i32>())
}

/// A pass that is due begins, whether a region is new or not; without any region it does not.
#[test]
fn a_new_region_holds_no_pass_up() {
    assert_eq!(after(1, 1, 0), (true, 1, 0));
    assert_eq!(after(0, 1, 2), (true, 1, 0));
    assert_eq!(after(0, 1, 1), (true, 1, 0));
    assert_eq!(after(0, 0, 2), (false, 0, 2));
    assert_eq!(after(0, 0, 0), (false, 0, 0));
}
