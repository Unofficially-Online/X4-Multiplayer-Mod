//! Tests of what tells whose body goes with a record.
use super::given_back::{Whose, whose};

/// A record's own body has its number and leads back to it; anything else at that place is somebody else's.
#[test]
fn a_record_with_an_old_number_does_not_own_what_stands_there() {
    assert_eq!(whose(0x4500_0123, Some((0x4500_0123, true))), Whose::Its);
    // The place was given again: another number, and another record.
    assert_eq!(whose(0x4500_0123, Some((0x4600_0123, false))), Whose::Anothers);
    // Two records with one number.
    assert_eq!(whose(0x4500_0123, Some((0x4500_0123, false))), Whose::Anothers);
    // The record has two numbers, and the body has the other one.
    assert_eq!(whose(0x4500_0123, Some((0x4600_0123, true))), Whose::Anothers);
    assert_eq!(whose(0x4500_0123, None), Whose::Nobodys);
}
