//! Arming before the first tick (gate.company_accounts(1)) and the restore at the session's end (pilot_native's
//! restore chain).
use x4::{CText, Ordering};

use super::sites_install::{install, uninstall};
use super::state::STATE;
use super::{c_api, delivery, refund, yards};

/// The counters cleared, the page and the sites in; true armed (cacc_arm).
pub fn arm() -> bool {
    if STATE.armed.is_set() {
        return true;
    }
    if c_api::pnat_base().is_null() {
        STATE.why.set(CText::of(c"no_image"));
        return false;
    }
    // C's `cacc_company = cacc_same = cacc_asked = 0`: the stores right to left.
    STATE.asked.store(0, Ordering::SeqCst);
    STATE.same.store(0, Ordering::SeqCst);
    STATE.company.store(0, Ordering::SeqCst);
    if !install() {
        return false;
    }
    if !refund::take() {
        uninstall();
        STATE.why.set(CText::of(c"refund"));
        return false;
    }
    if !yards::take() {
        uninstall();
        refund::give_back();
        STATE.why.set(CText::of(c"yards"));
        return false;
    }
    if !delivery::take() {
        uninstall();
        refund::give_back();
        yards::give_back();
        STATE.why.set(CText::of(c"delivery"));
        return false;
    }
    STATE.armed.set(true);
    STATE.why.set(CText::of(c"-"));
    true
}

/// X4's bytes back; stays armed when a site was refused (cacc_restore).
pub fn restore() {
    if !STATE.armed.is_set() {
        return;
    }
    uninstall();
    if !(refund::give_back() & yards::give_back() & delivery::give_back()) {
        STATE.why.set(CText::of(c"restore_refused"));
    }
    if !STATE.installed.is_set() {
        STATE.armed.set(false);
    }
}
