//! Tests of the resting clip people near a player begin anew.
use core::mem::{offset_of, size_of};

use super::clips::{Kind, RESTS};

/// X4 takes the name as a number, and the name itself in the shape its own short names have.
#[test]
fn the_resting_clip_is_named_as_x4_names_it() {
    let name = &RESTS.name[..RESTS.length as usize];
    let number = name.iter().fold(0x811c_9dc5_u64, |all, &own| all.wrapping_mul(0x100_0193) ^ u64::from(own));
    assert_eq!((name, RESTS.number, RESTS.room), (&b"idle"[..], number, 15));
    assert!(RESTS.name[4..].iter().all(|&own| own == 0));
    assert_eq!([offset_of!(Kind, name), offset_of!(Kind, length), offset_of!(Kind, room)], [8, 24, 32]);
    assert_eq!(size_of::<Kind>(), 40);
}
