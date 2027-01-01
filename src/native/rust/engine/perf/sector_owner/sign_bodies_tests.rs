//! Whether a sign beside a highway is to have a body.
use super::sign_bodies::{Asked, Says, who_says};

/// One that is there for one player's eyes and has no key gets none. One that every PC has, one that has a body already, one with a
/// key and whatever is no sign go by X4's answer: X4 asks the same when it takes the body away.
#[test]
fn a_sign_of_one_pc_gets_no_body() {
    let own = Asked { is_sign: true, is_for_looks: true, has_key: false, bodies: [0, 0] };
    assert_eq!(who_says(own), Says::No);
    assert_eq!(who_says(Asked { bodies: [7, 0], ..own }), Says::X4);
    assert_eq!(who_says(Asked { bodies: [0, 7], ..own }), Says::X4);
    assert_eq!(who_says(Asked { has_key: true, ..own }), Says::Keyed);
    assert_eq!(who_says(Asked { is_for_looks: false, has_key: true, ..own }), Says::X4);
    assert_eq!(who_says(Asked { is_for_looks: false, ..own }), Says::X4);
    assert_eq!(who_says(Asked { is_sign: false, ..own }), Says::Other);
}
