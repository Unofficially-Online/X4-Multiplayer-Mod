//! Tests of what makes a ship push back again.
use x4::Address;
use x4::data::jolt_body::proposed::FLAGS;

use super::solid::{feels_only, of_keys, pushes};

/// A body with these `flags`; what `work` does with it, and its flags and the bytes beside them behind that.
fn with<R>(flags: u8, work: impl FnOnce(Address) -> R) -> (R, [u8; 3]) {
    let mut own = [0_u64; 16];
    let body = Address::new(own.as_mut_ptr().expose_provenance());
    body.offset(FLAGS - 1).store_plain::<[u8; 3]>([2, flags, 7]);
    let is = work(body);
    (is, body.offset(FLAGS - 1).load_plain::<[u8; 3]>())
}

/// 16-meet-resync: a drone whose start was ended flies through everything on its old owner's PC. It does so no longer, and what else
/// the byte and those beside it say stays.
#[test]
fn who_only_feels_pushes_again() {
    let after = with(0x09, |body| {
        assert!(feels_only(body));
        pushes(body);
        feels_only(body)
    });
    assert_eq!(after, (false, [2, 0x08, 7]));
}

/// Who pushes already does so behind it: on the other PCs nothing changes.
#[test]
fn who_pushes_goes_on() {
    for flags in [0x00, 0x08, 0xfe] {
        assert_eq!(with(flags, feels_only), (false, [2, flags, 7]));
        assert_eq!(with(flags, pushes), ((), [2, flags, 7]));
    }
}

/// What a look sees of it: nothing where all push, the same in whatever order the ships come, and another number for another ship.
#[test]
fn a_look_sees_who_does_not_push() {
    let of = |keys: &[u64]| of_keys(keys.iter().copied());
    assert_eq!(of(&[]), 0);
    assert_eq!(of(&[0x10ad, 0x52ab]), of(&[0x52ab, 0x10ad]));
    assert!(of(&[0x10ad]) != 0 && of(&[0x10ad]) != of(&[0x52ab]) && of(&[0x10ad]) != of(&[0x10ad, 0x52ab]));
}
