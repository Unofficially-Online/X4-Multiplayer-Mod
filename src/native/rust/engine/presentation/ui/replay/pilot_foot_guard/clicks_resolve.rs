//! A successful click is one recorded key. A refusal can belong to us or to the guard's reporting path.
use x4::c::Word;

use super::c_api;

/// Check the live capture phase afresh for each of the two recording paths.
fn capturing() -> bool {
    c_api::live() != 0 && c_api::capturing() != 0
}

/// Record in the seated player's scope and count only a key the stock recorder accepted.
fn record() -> bool {
    if capturing() && c_api::slot() == 1 && c_api::first_seated() != 0 && c_api::record_key() != 0 {
        c_api::count_first();
        return true;
    }
    if capturing() && c_api::slot() >= 2 && c_api::slot_ready(c_api::slot()) != 0 && c_api::record_key() != 0
    {
        c_api::count_other();
        return true;
    }
    false
}

/// Return true when we handled the call, with the menu's answer in the caller's word.
pub fn handle(index: u32, answer: Word<u64>) -> bool {
    answer.set(0);
    if c_api::foot_armed() == 0 || index != c_api::entry() {
        return false;
    }
    // Sector loading on: this PC's conversation keeps the player seated, as it keeps the key.
    if capturing() && c_api::talk_keeps() != 0 {
        return true;
    }
    if record() {
        answer.set(1);
        return true;
    }
    c_api::count_refusal();
    index >= c_api::count() || c_api::selected(index) == 0
}
