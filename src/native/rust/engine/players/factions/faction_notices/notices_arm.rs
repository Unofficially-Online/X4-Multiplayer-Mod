//! Arming at the session's start (frame thread, before the first tick; needs the shared listeners' forward) and
//! the restore at the stop (every site back; the page stays, so a call already past a site returns).
use x4::{CText, Ordering};

use super::c_api;
use super::sites_install::{page, swap, write_stubs};
use super::sites_verify::{pins, state, stubs_intact};
use super::state::STATE;

/// gate.faction_notices(1, attacked): true armed, else false and the stage says why (fnot_arm).
pub fn arm(attacked: bool) -> bool {
    if STATE.installed.is_set() {
        return true;
    }
    STATE.attacked_on.set(attacked);
    if c_api::pnat_base().is_null() || c_api::forward_on() == 0 {
        STATE.stage.set(CText::of(c"forward"));
        return false;
    }
    if !pins() || state() != 0 {
        STATE.stage.set(CText::of(c"pins"));
        return false;
    }
    let Some(page) = page() else {
        STATE.stage.set(CText::of(c"page"));
        return false;
    };
    if !write_stubs(page) || !stubs_intact() {
        STATE.stage.set(CText::of(c"page"));
        return false;
    }
    for counter in [
        &STATE.asked,
        &STATE.posted,
        &STATE.moved,
        &STATE.forwarded,
        &STATE.unscoped,
        &STATE.company_answers,
        &STATE.crossed,
        &STATE.away,
        &STATE.attacked,
        &STATE.aside,
    ] {
        counter.store(0, Ordering::SeqCst);
    }
    if !swap(true) {
        STATE.stage.set(CText::of(c"sites"));
        return false;
    }
    STATE.installed.set(true);
    STATE.stage.set(CText::of(c"armed"));
    true
}

/// At the stop: every site back when all are ours (a foreign value is left) (fnot_restore).
pub fn restore() {
    if !STATE.installed.is_set() {
        return;
    }
    if state() == 1 && swap(false) {
        STATE.installed.set(false);
        STATE.stage.set(CText::of(c"restored"));
    }
}
