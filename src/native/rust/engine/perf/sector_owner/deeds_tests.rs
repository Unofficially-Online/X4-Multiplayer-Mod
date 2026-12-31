//! What owned scripts do that nobody tells is counted.
use super::deeds::is_counted;

/// Only the actions of the list are, whatever number is asked for.
#[test]
fn only_what_nobody_tells_is_counted() {
    assert!([0x849, 0x67e, 0x6ae, 0x9ca].iter().all(|&number| is_counted(number)));
    assert!(!is_counted(0x941), "set_value is a script's own");
    assert!(![0, 0xfff, 0x1000, u32::MAX].iter().any(|&number| is_counted(number)));
}
