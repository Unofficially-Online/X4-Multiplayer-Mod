//! The CONVERSATION_OWNER row: bots parse it, its keys and their order stay. It ends with the cancel's part
//! (conversation_cancel's state), the ends and the hold.
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;

/// armed= why= owner= since= left_idle= manager= taken= .. leave_failed= screen= dialogs= menus= menu_vtable=
/// cancel= ends= grace= again= (cvo_status).
pub fn status(row: &mut Row) {
    let mut state: c_int = -1;
    let mut current: c_int = 0;
    if let Some(reader) = STATE.state_reader.get() {
        reader(&mut state, &mut current);
    }
    let count = |counter: &x4::AtomicI64| counter.load(Ordering::SeqCst);
    row.int("armed", STATE.armed.get());
    row.ctext("why", STATE.why.get());
    row.uint("owner", STATE.owner.get());
    row.u64("since", STATE.owner_tick.get());
    row.int("left_idle", STATE.owner_left_idle.get());
    row.key("manager");
    row.append_int(state);
    row.append_text(".");
    row.append_int(current);
    row.i64("taken", count(&STATE.taken));
    row.i64("busy", count(&STATE.busy));
    row.i64("released", count(&STATE.released));
    row.i64("expired", count(&STATE.expired));
    row.i64("refused", count(&STATE.refused));
    row.i64("dispatches", count(&STATE.dispatches));
    row.i64("scoped", count(&STATE.scoped));
    row.i64("inside", count(&STATE.inside));
    row.i64("unscoped", count(&STATE.unscoped));
    row.i64("leave_failed", count(&STATE.leave_failed));
    row.key("screen");
    row.append_int(STATE.dialog_installed.get());
    row.append_text(":");
    row.append_text(if STATE.menu_installed.get() != 0 { "menu" } else { "menu_absent" });
    row.key("dialogs");
    row.append_i64(count(&STATE.dialogs_shown));
    row.append_text("/");
    row.append_i64(count(&STATE.dialogs_hidden));
    row.key("menus");
    row.append_i64(count(&STATE.menus_shown));
    row.append_text("/");
    row.append_i64(count(&STATE.menus_hidden));
    row.hex_u64("menu_vtable", STATE.menu_vtable_rva.get() as u64);
    row.key("cancel");
    row.append_int(c_api::cancel_installed());
    row.append_text("/");
    row.append_i64(c_api::cancel_kept());
    row.append_text("/");
    row.append_i64(c_api::cancel_refused());
    row.append_text("/");
    row.append_i64(c_api::cancel_passed());
    row.append_text("/");
    row.append_i64(c_api::cancel_sent());
    row.append_text(":");
    row.append_ctext(c_api::cancel_why());
    row.key("ends");
    row.append_int(STATE.ends_on.get());
    row.append_text("/");
    row.append_uint(STATE.ended.get());
    row.append_text("/");
    row.append_u64(STATE.ended_tick.get());
    row.append_text("/");
    row.append_i64(count(&STATE.ended_dispatches));
    row.uint("grace", STATE.owner_grace.get());
    row.i64("again", count(&STATE.again));
    if row.fits() {
        row.write_part(c_api::cancel_part);
    }
    row.i64("md", count(&STATE.md_taken));
    row.append_text("/");
    if STATE.start_installed.get() != 0 {
        row.append_i64(count(&STATE.md_queued));
    } else {
        row.append_text("-");
    }
    super::waiting_talks::status(row);
    mode_status(row);
    end_status(row);
}

/// Report both setup calls together and the optional turn independently.
fn mode_status(row: &mut Row) {
    if c_api::mode_installed() != 0 {
        row.int("mode", c_api::mode_last()).append_text("/").append_uint(c_api::mode_owner());
        for value in [c_api::mode_calls(), c_api::mode_scoped(), c_api::mode_inside(), c_api::mode_unscoped()]
        {
            row.append_text("/").append_i64(value);
        }
    } else {
        row.text("mode", "-");
    }
    if c_api::turn_installed() != 0 {
        row.i64("turn", c_api::turn_ours()).append_text("/").append_i64(c_api::turn_x4());
        row.append_text("/").append_i64(c_api::turn_failed());
        row.append_text(" ").append_fixed(f64::from(c_api::turn_last(0)), 2);
        row.append_text(",").append_fixed(f64::from(c_api::turn_last(1)), 2);
    } else {
        row.text("turn", "-");
    }
}

/// Include all four end counters only when both call sites were installed.
fn end_status(row: &mut Row) {
    if c_api::end_installed() != 0 {
        row.i64("end", c_api::end_calls());
        for count in [c_api::end_scoped(), c_api::end_inside(), c_api::end_unscoped()] {
            row.append_text("/").append_i64(count);
        }
    } else {
        row.text("end", "-");
    }
    row.i64("look", c_api::look_stale()).append_text("/").append_uint(c_api::look_slot());
    row.i64("camera", c_api::kind_camera());
}
