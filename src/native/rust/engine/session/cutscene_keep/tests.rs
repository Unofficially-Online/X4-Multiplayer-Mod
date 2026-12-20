//! Unit tests for `session/cutscene_keep`: pin/jump geometry, fail-closed null refusal, and status formatting.
use x4::{Address, CText, Row};

use super::keep_install::install_at;
use super::keep_restore::{restore, stop_due};
use super::pins_check::pins;
use super::state::STATE;
use super::status_write::status;
use super::types::{AFTER_RVA, ORIGINAL, PATCHED, SITE_RVA, TARGET_RVA};
use super::word_swap::swap;

/// Verify the patched `jmp rel32` encoding targets `TARGET_RVA` and preserves X4's upper three bytes.
#[test]
fn patched_jump_targets_destructor_continuation() {
    let bytes = PATCHED.to_le_bytes();
    assert_eq!(bytes[0], 0xe9);
    let disp = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    assert_eq!((SITE_RVA + 5).wrapping_add_signed(disp), TARGET_RVA);
    assert_eq!(AFTER_RVA + 5, TARGET_RVA);
    assert_eq!(bytes[5..8], ORIGINAL.to_le_bytes()[5..8]);
}

/// Verify null base/site pointers fail closed without arming or patching.
#[test]
fn null_base_and_site_fail_closed() {
    assert!(!pins(Address::NULL));
    assert!(!swap(Address::NULL, ORIGINAL, PATCHED));

    let prev_armed = STATE.armed.get();
    let prev_patched = STATE.patched.get();
    let prev_why = STATE.why.get();
    STATE.armed.set(0);
    STATE.patched.set(0);
    STATE.why.set(CText::of(c"-"));

    assert!(!install_at(Address::NULL));
    assert_eq!(STATE.armed.get(), 0);
    assert_eq!(STATE.patched.get(), 0);
    assert_eq!(stop_due(), 0);
    restore();

    STATE.armed.set(prev_armed);
    STATE.patched.set(prev_patched);
    STATE.why.set(prev_why);
}

/// Verify status formatting matches C's `"cutscene_keep=armed:patched why=<why>"` contract.
#[test]
fn status_formats_expected_row() {
    let prev_armed = STATE.armed.get();
    let prev_patched = STATE.patched.get();
    let prev_why = STATE.why.get();
    STATE.armed.set(1);
    STATE.patched.set(1);
    STATE.why.set(CText::of(c"-"));

    let mut buf = [0u8; 64];
    let mut row = Row::begin(&mut buf);
    status(&mut row);
    let len = row.finish();
    assert_eq!(&buf[..len], b"cutscene_keep=1:1 why=-");

    STATE.armed.set(prev_armed);
    STATE.patched.set(prev_patched);
    STATE.why.set(prev_why);
}
