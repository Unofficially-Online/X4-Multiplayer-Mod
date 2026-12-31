//! How long each client holds the dead in a test.
use super::{number, of_client};

/// "0/600": the second client's and every further one's; no number is 0.
#[test]
fn a_value_for_each_client() {
    assert_eq!([1, 2, 3].map(|slot| of_client(b"0/600", slot)), [0, 600, 600]);
    assert_eq!([of_client(b"", 1), of_client(b"x/5", 1), of_client(b"20", 4)], [0, 0, 20]);
    assert_eq!([number(b"1"), number(b""), number(b"-1"), number(b"123456")], [Some(1), None, None, None]);
}
