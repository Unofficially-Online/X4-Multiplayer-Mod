//! The HUD_WEAPONS_STATUS row: installed, why, the check, the counters, the answers per slot.
use core::sync::atomic::Ordering;

use x4::Row;

use super::state::STATE;
use super::types::PLAYER_SLOTS;

/// installed= why= check= asks= yes= own= answered= unlisted= no_ship= elsewhere= slots= refills= (C: hudw_status).
pub fn status(row: &mut Row) {
    row.int("installed", STATE.installed.get());
    row.ctext("why", STATE.why.get());
    row.ctext("check", STATE.check_why.get());
    row.i64("asks", STATE.asks.load(Ordering::SeqCst));
    row.i64("yes", STATE.yes.load(Ordering::SeqCst));
    row.i64("own", STATE.own.load(Ordering::SeqCst));
    row.key("answered");
    row.append_i64(STATE.answered[0].load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(STATE.answered[1].load(Ordering::SeqCst));
    row.i64("unlisted", STATE.unlisted.load(Ordering::SeqCst));
    row.i64("no_ship", STATE.no_ship.load(Ordering::SeqCst));
    row.i64("elsewhere", STATE.elsewhere.load(Ordering::SeqCst));
    row.key("slots");
    let mut slot = 1;
    while row.fits() && slot <= PLAYER_SLOTS {
        row.append_text(if slot > 1 { "/" } else { "" });
        row.append_i64(STATE.slots[slot as usize].load(Ordering::SeqCst));
        slot += 1;
    }
    row.i64("refills", STATE.refills.load(Ordering::SeqCst));
}
