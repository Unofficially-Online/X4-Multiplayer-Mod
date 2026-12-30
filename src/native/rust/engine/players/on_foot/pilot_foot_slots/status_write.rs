//! The foot slots' part of the stock status row and the chair's part (tools parse their keys), written as C's
//! status builder calls wrote them.
use x4::guard::{self, Filter};
use x4::{Address, Row};

use super::c_api;
use super::state::{STATE, chair, n, slot};
use super::types::{FIRST_SLOT, LAST_SLOT};
use super::{base, read_object, read_pointer};

/// The chair's part: " chair=<stage>/<posted>/<untagged>/<skipped>/<digest> chair_why=<why>", then per slot in the
/// mask " chair<k>=<posted>/<untagged>/<skipped>/<instant>/<config>" while the row fits (pchair_status).
pub fn chair_status(row: &mut Row<'_>) -> i32 {
    let (mut posted, mut untagged, mut skipped) = (0i64, 0i64, 0i64);
    for k in FIRST_SLOT..=LAST_SLOT {
        posted = posted.wrapping_add(n(&chair(k).posted));
        untagged = untagged.wrapping_add(n(&chair(k).untagged));
        skipped = skipped.wrapping_add(n(&chair(k).skipped));
    }
    row.key("chair").append_ctext(STATE.chair_stage.get()).append_text("/");
    row.append_i64(posted).append_text("/").append_i64(untagged).append_text("/").append_i64(skipped);
    row.append_text("/").append_hex64(STATE.chair_digest.get());
    row.ctext("chair_why", STATE.chair_why.get());
    for k in FIRST_SLOT..=LAST_SLOT {
        if !row.fits() {
            break;
        }
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            continue;
        }
        // seats and sit-downs that posted, found no tagged record, were held; instant posts; the last config
        let seat = chair(k);
        row.key_indexed("chair", k).append_i64(n(&seat.posted)).append_text("/");
        row.append_i64(n(&seat.untagged)).append_text("/").append_i64(n(&seat.skipped)).append_text("/");
        row.append_i64(n(&seat.instant)).append_text("/").append_hex(seat.config.get() as u32);
    }
    row.end()
}

/// The docked seats' part: the mask, takes after an undocking, docked sit-downs and get-ups; reseats; the posts; per
/// docked seat its ship's controller (vtable RVA), X4's own dock answer and the one-time check (pfslot_status_docks).
fn docks(row: &mut Row<'_>) {
    let mut docked = 0u32;
    for k in FIRST_SLOT..=LAST_SLOT {
        if c_api::slot_seated(k) != 0 && c_api::slot_docked(k) != 0 {
            docked |= 1 << (k - 1);
        }
    }
    row.key("docked").append_hex(docked).append_text("/").append_i64(n(&STATE.dock_takes)).append_text("/");
    row.append_i64(n(&STATE.dock_sits)).append_text("/").append_i64(n(&STATE.dock_getups));
    row.i64("dock_inside", n(&STATE.dock_inside));
    row.key("reseat").append_i64(n(&STATE.reseats)).append_text("/").append_i64(n(&STATE.foreign));
    row.i64("carrier_seat", n(&STATE.carrier_seats));
    row.i64("docked_seats", c_api::docked_seats());
    row.i64("dock_left", n(&STATE.dock_leftovers));
    row.i64("giveback", n(&STATE.giveback_drops));
    let mut posts = 0u32;
    for k in FIRST_SLOT..=LAST_SLOT {
        if c_api::slot_seated(k) != 0 && c_api::slot_at_post(k) != 0 {
            posts |= 1 << (k - 1);
        }
    }
    if row.fits() {
        row.key("posts").append_hex(posts).append_text("/").append_i64(n(&STATE.post_sits)).append_text("/");
        row.append_i64(n(&STATE.post_getups));
        row.i64("aboard", n(&STATE.aboard_sits));
    }
    for k in FIRST_SLOT..=LAST_SLOT {
        if !row.fits() {
            break;
        }
        let ship = c_api::slot_ship(k);
        if c_api::slot_seated(k) == 0 || c_api::slot_docked(k) == 0 || ship.is_null() || base().is_null() {
            continue;
        }
        let vtable = read_object(ship.offset(x4::data::positional::MOVEMENT_CONTROLLER))
            .and_then(read_pointer)
            .unwrap_or(Address::NULL);
        let mut dock = Address::NULL;
        let mut fault = false;
        if c_api::poll_on() != 0 {
            fault = guard::catch(Filter::AccessViolation, || c_api::docked_answer(ship, &mut dock)).is_err();
        }
        row.key_indexed("dock", k);
        let rva = if vtable.is_null() { 0 } else { c_api::rva_at_base(vtable) };
        row.append_hex_u64(rva).append_text("/");
        row.append_int(if fault { -1 } else { i32::from(!dock.is_null()) }).append_text("/");
        row.append_int(c_api::slot_dock_checked(k));
    }
}

/// The fields foot_slots= to walk_keys= (pfslot_status_foot_slots).
fn foot_slots(row: &mut Row<'_>) {
    row.ctext("foot_slots", STATE.stage.get());
    row.ctext("foot_slots_why", c_api::why());
    row.key("foot_slots_hook").append_int(STATE.hook_installed.raw()).append_text("/");
    row.append_i64(n(&STATE.hook_calls)).append_text("/").append_i64(n(&STATE.late));
    row.i64("claimed", n(&STATE.getups_claimed));
    row.i64("dying_skips", n(&STATE.dying_skips));
    row.i64("early", n(&STATE.early));
    row.key("stand_seed").append_i64(n(&STATE.seeded)).append_text("/").append_i64(n(&STATE.unseeded));
    row.append_text("/").append_i64(n(&STATE.settled)).append_text("/").append_int(STATE.settle_on.raw());
    row.append_text("/").append_int(STATE.seed_on.raw());
    row.i64("seat_clicks", n(&STATE.seat_clicks));
    row.i64("walk_keys", n(&STATE.walk_keys));
}

/// One slot's counters " fs<k>=walking/getups/kept/stood/sat/ignored/updates/placed/unplaced/lost", and while it
/// walks the last receipt's halves " fw<k>=<bank>/<pose>".
fn walker(row: &mut Row<'_>, k: u32) {
    let walk = slot(k);
    row.key_indexed("fs", k).append_int(walk.walking.get());
    for counter in [
        &walk.getups,
        &walk.kept,
        &walk.stood,
        &walk.sat,
        &walk.ignored,
        &walk.updates,
        &walk.placed,
        &walk.unplaced,
        &walk.lost,
    ] {
        row.append_text("/").append_i64(n(counter));
    }
    if walk.walking.get() != 0 && row.fits() {
        row.key_indexed("fw", k).append_hex64(walk.frame_bank.get()).append_text("/");
        row.append_hex64(walk.frame_pose.get());
    }
}

/// The foot slots' part of the stock status row, with the chair's and the helm's parts (pfslot_status): 0 when a part
/// does not fit.
pub fn status(row: &mut Row<'_>) -> i32 {
    foot_slots(row);
    if !row.fits() {
        return 0;
    }
    docks(row);
    for k in FIRST_SLOT..=LAST_SLOT {
        if !row.fits() {
            break;
        }
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            continue;
        }
        walker(row, k);
    }
    if STATE.chair_armed.is_set() && row.fits() {
        let mut more = 0;
        row.write_part(|room| {
            more = chair_status(&mut Row::continue_at(room));
            more
        });
        if more == 0 {
            return 0;
        }
    }
    if c_api::helm_armed() != 0 && row.fits() {
        let mut more = 0;
        row.write_part(|room| {
            more = c_api::helm_status(room);
            more
        });
        if more == 0 {
            return 0;
        }
    }
    row.end()
}
