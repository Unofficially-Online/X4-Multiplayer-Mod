//! The OWNER_PRESENTATION row (by= lists each action's skips in the table's order) and the MD_MENU_STATE_ARMED row
//! (with the site's first two bytes).
use core::sync::atomic::Ordering;

use x4::Row;

use super::c_api;
use super::state::STATE;
use super::types::ACTIONS;

/// armed= installed= ran= skipped= menu= help= why= by= (C: mdp_status).
pub fn status(row: &mut Row) {
    let installed = STATE.installed.get().iter().filter(|installed| **installed != 0).count() as u32;
    let skipped: i64 = STATE.skips.iter().map(|skips| skips.load(Ordering::SeqCst)).sum();
    row.int("armed", STATE.armed.get());
    row.key("installed");
    row.append_uint(installed);
    row.append_text("/");
    row.append_uint(ACTIONS as u32);
    row.i64("ran", STATE.runs.load(Ordering::SeqCst));
    row.i64("skipped", skipped);
    row.key("menu");
    row.append_int(STATE.menu_on.get());
    row.append_text(":");
    row.append_i64(STATE.menu_kept.load(Ordering::SeqCst));
    row.append_text(":");
    row.append_i64(STATE.menu_cancelled.load(Ordering::SeqCst));
    row.key("help");
    row.append_int(STATE.help_on.get());
    row.append_text(":");
    row.append_i64(STATE.help_held.load(Ordering::SeqCst));
    row.ctext("why", STATE.why.get());
    row.key("by");
    let mut i = 0;
    while row.fits() && i < ACTIONS {
        row.append_text(if i != 0 { "/" } else { "" });
        row.append_i64(STATE.skips[i].load(Ordering::SeqCst));
        i += 1;
    }
    row.i64("talk", STATE.menu_talk_held.load(Ordering::SeqCst));
    row.key("signals");
    row.append_int(c_api::signal_installed());
    row.append_text("/");
    row.append_i64(c_api::signal_noted());
    row.append_text("/");
    row.append_i64(c_api::signal_shown());
    row.i64("notify", STATE.notify_held.load(Ordering::SeqCst));
    row.key("marks");
    row.append_int(i32::from(STATE.marks_on.get()));
    row.append_text(":");
    row.append_i64(STATE.marked.load(Ordering::SeqCst));
}

/// armed= site= why= (C: mdm_status; the site's bytes 0 before the gate's start finds the image).
pub fn menu_state_status(row: &mut Row) {
    row.int("armed", STATE.menu_state_armed.get());
    row.key("site");
    row.append_hex_digits(c_api::site_byte(0), 2);
    row.append_hex_digits(c_api::site_byte(1), 2);
    row.ctext("why", STATE.menu_state_why.get());
}
