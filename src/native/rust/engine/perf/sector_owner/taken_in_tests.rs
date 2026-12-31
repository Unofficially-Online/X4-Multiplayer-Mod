//! Tests of what is told of somebody who comes aboard.
use super::taken_in::as_role;

/// Whoever comes aboard gets the role the script names, and keeps the skills and all other marks.
#[test]
fn a_role_takes_the_place_of_the_old_one() {
    let all = 0x7f00;
    let skills = 0x0302_0104_u64 << 32;
    assert_eq!(as_role(skills | 0x8_0211, 0x400, all), skills | 0x8_0411);
    assert_eq!(as_role(skills | 0x11, 0x100, all), skills | 0x111, "who had none gets one");
}

/// Something that is no role changes nothing: X4 writes a line in its log and goes on.
#[test]
fn what_is_no_role_changes_nothing() {
    assert_eq!(as_role(0x5_0211, 0x1_0000, 0x7f00), 0x5_0211);
    assert_eq!(as_role(0x5_0211, 0, 0x7f00), 0x5_0211);
}
