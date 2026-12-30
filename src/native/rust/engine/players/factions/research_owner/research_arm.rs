//! Arming before the first tick (after the stock slots armed) and the restore at the session's end.
use x4::CText;

use super::c_api;
use super::libraries_apply::close;
use super::lists_kept;
use super::sites_install::{install, uninstall};
use super::sites_verify::notices_check;
use super::state::STATE;
use super::types::KNOWN_TYPE;

/// gate.research_per_faction(1): the sites, the notices' check; true armed (rsch_arm).
pub fn arm() -> bool {
    if STATE.armed.is_set() {
        return true;
    }
    let base = c_api::pnat_base();
    if base.is_null() {
        STATE.why.set(CText::of(c"no_image"));
        return false;
    }
    if !install() {
        return false;
    }
    lists_kept::drop_all();
    STATE.notices_ok.set(notices_check(c_api::pnat_base()));
    STATE.armed.set(true);
    STATE.why.set(CText::of(c"-"));
    true
}

/// gate.research_known(1) (native_gate_research_known): after `arm`, before the first tick (no scope open); the
/// known read's bytes and the type X4 gives 'researchables' checked; true armed (rsch_known_arm).
pub fn known_arm() -> bool {
    if STATE.known.is_set() {
        return true;
    }
    let why = if !STATE.armed.is_set() {
        c"library_off"
    } else if STATE.open.get() != 0 {
        c"open"
    } else if !c_api::known_read_holds() {
        c"pins"
    } else if c_api::researchables_type() != KNOWN_TYPE {
        c"type"
    } else {
        STATE.known.set(true);
        c"-"
    };
    STATE.known_why.set(CText::of(why));
    STATE.known.is_set()
}

/// gate.research_diplomacy(1) (native_gate_diplomacy_company): after `arm`, before the first tick (no scope open); the
/// two readers' bytes checked; true armed (rsch_diplomacy_arm).
pub fn diplomacy_arm() -> bool {
    if STATE.diplomacy.is_set() {
        return true;
    }
    let why = if !STATE.armed.is_set() {
        c"library_off"
    } else if STATE.open.get() != 0 {
        c"open"
    } else if !c_api::diplomacy_reads_hold() {
        c"pins"
    } else {
        STATE.diplomacy.set(true);
        c"-"
    };
    STATE.diplomacy_why.set(CText::of(why));
    STATE.diplomacy.is_set()
}

/// The session's end (uirep_restore): a library still exchanged goes back, then the calls (rsch_restore).
pub fn restore() {
    if STATE.open.get() != 0 {
        close(STATE.open.get());
    }
    lists_kept::drop_all();
    STATE.known.set(false);
    STATE.known_why.set(CText::of(c"off"));
    STATE.diplomacy.set(false);
    STATE.diplomacy_why.set(CText::of(c"off"));
    STATE.pending.set(0);
    if STATE.armed.is_set() && uninstall() {
        STATE.armed.set(false);
    }
}
