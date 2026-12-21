//! Open the phase on shutdown and restore both entries if the gate still owns them.
use x4::{CText, Ordering};

use super::c_api;
use super::entry_install::switch_entries;
use super::site_verify::entries_state;
use super::state::STATE;

/// Restore X4's entries; the stage says what stopped it ("restore_foreign", "restore_busy").
pub fn restore() {
    if c_api::phase_on() != 0 {
        c_api::set_phase_on(false);
        if let Some(event) = STATE.phase.event.get() {
            event.set();
        }
    } // a held calculator runs on
    STATE.delay_ms.store(0, Ordering::SeqCst);
    if !STATE.installed.is_set() {
        return;
    }
    let w = &STATE.watch;
    if entries_state() != 1 {
        w.stage.set(CText::of(c"restore_foreign"));
        return;
    }
    if switch_entries(false) {
        STATE.installed.set(false);
        STATE.restored.set(true);
        if w.failures.load(Ordering::SeqCst) == 0 {
            w.stage.set(CText::of(c"restored"));
        }
    } else {
        w.stage.set(CText::of(c"restore_busy"));
    }
}
