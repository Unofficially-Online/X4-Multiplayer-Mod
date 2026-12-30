//! The PILOT_DEATH_STATUS row's fields (C: pdeath_status; also in pilot_stock's row; keys and order fixed):
//! the death's life, each slot's death record, the suited entry, the fade, the seat's menu, MD's events and
//! their deliveries, X4's notices, pilot collect's part, the due events and the shared listeners, the ship
//! computer's and the places' parts, the scan, the dock poll, the zone, slot 1's vehicle, the airlock, the
//! suit kit and the suit's launch. As the C: each piece only while the row still fits, the length or 0 at the
//! end.
use core::ffi::{c_char, c_int};

use x4::Row;

use super::types::SCAN_POSTS;
use super::{c_api, suit_state, wreck};

/// pdeath_status over a C buffer of `capacity` bytes (C's `char *out, size_t capacity`).
pub fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status(&mut row)
}

/// A part another function writes at the row's end (C's `const int more = f(out + n, capacity - n)`): false
/// when it answered 0 (the C's `return 0`).
fn part(row: &mut Row<'_>, write: impl FnOnce(*mut c_char, usize) -> c_int) -> bool {
    let mut more = 0;
    row.write_part(|rest| {
        more = write(rest.as_mut_ptr().cast(), rest.len());
        more
    });
    more != 0
}

/// The life: stage, why, the dead slots' mask, the delay, the suit, the guard, X4's game overs, the seats'
/// ends.
fn life(row: &mut Row<'_>) {
    row.append_text(" death=").append_ctext(c_api::stage());
    row.append_text(" death_why=").append_ctext(c_api::why());
    row.append_text(" dead=").append_hex(c_api::dead());
    row.append_text(" delay=").append_uint(c_api::delay());
    row.append_text(" suit=").append_int(c_api::suit());
    row.append_text(" guard=").append_int(c_api::guard_installed());
    row.append_text(" game_overs=").append_i64(c_api::game_overs());
    row.append_text(" seats=").append_uint(c_api::released()).append_text("/").append_uint(c_api::retired());
}

/// Slot k's death record: state, deaths, respawns, the death's tick, then in a suit, lost, out.
fn slot(k: u32, row: &mut Row<'_>) {
    row.append_text(" d").append_uint(k).append_text("=").append_uint(c_api::slot_state(k));
    row.append_text("/").append_uint(c_api::slot_deaths(k));
    row.append_text("/").append_uint(c_api::slot_respawns(k));
    row.append_text("/").append_u64(c_api::slot_dead_tick(k));
    row.append_text(if c_api::slot_in_suit(k) != 0 { "/suit" } else { "" });
    row.append_text(if c_api::slot_lost(k) != 0 { "/lost" } else { "" });
    row.append_text(match c_api::slot_out(k) {
        1 => "/out1",
        2 => "/out2",
        _ => "",
    });
}

/// "/a/b/..." for each count.
fn counts(row: &mut Row<'_>, values: &[i64]) {
    for &value in values {
        row.append_text("/").append_i64(value);
    }
}

/// The suited entry, the fade, the seat's menu and its conversation.
fn entry(row: &mut Row<'_>) {
    row.append_text(" taken=").append_u64(c_api::taken_in());
    row.append_text(" enter=").append_int(c_api::enter_installed());
    counts(
        row,
        &[
            c_api::enters(),
            c_api::enters_else(),
            c_api::aboards(),
            c_api::enters_x4(),
            c_api::board_no_home(),
            c_api::enters_unscoped(),
            c_api::board_others(),
        ],
    );
}

/// The screen fade's counters.
fn fade(row: &mut Row<'_>) {
    row.append_text(" fade=").append_int(c_api::fade_installed());
    counts(row, &[c_api::fades_shown(), c_api::fades_kept()]);
}

/// The seat's menu and its conversation rule.
fn menu(row: &mut Row<'_>) {
    row.append_text(" menu=").append_int(c_api::menu_installed());
    counts(row, &[c_api::menus_shown(), c_api::menus_kept()]);
    row.append_text(" seatconv=").append_int(c_api::menu_conv());
    counts(row, &[c_api::menu_conv_kept(), c_api::menu_conv_cancelled()]);
}

/// MD's events, their deliveries, the kill and leak notices, the notices installed and told; "seen=" ends it.
fn events(row: &mut Row<'_>) {
    row.append_text(" events=").append_int(c_api::events_on());
    row.append_text("/").append_i64(c_api::events_posted()).append_text("/").append_int(c_api::events_more());
    row.append_text("/").append_i64(c_api::events_unscoped());
    row.append_text(" deliver=").append_i64(c_api::delivered_scoped());
    counts(row, &[c_api::delivered_plain(), c_api::delivered_inside(), c_api::delivered_unseated()]);
    row.append_text(" kill=").append_int(c_api::kill_installed());
    row.append_text("/").append_i64(c_api::kill_told());
    row.append_text(" leak=").append_int(c_api::leak_installed());
    row.append_text("/").append_i64(c_api::leak_told());
    row.append_text(" did=").append_int(c_api::did_installed());
    row.append_text("/").append_int(c_api::did_sites()).append_text("/").append_i64(c_api::did_told());
    row.append_text(" seen=");
}

/// The due events and the shared listeners.
fn due(row: &mut Row<'_>) {
    row.append_text(" due=").append_int(c_api::due_installed());
    row.append_text("/").append_i64(c_api::due_batched()).append_text("/").append_ctext(c_api::due_why());
    row.append_text(" shared=").append_int(c_api::forward_on());
    counts(
        row,
        &[c_api::forward_events(), c_api::forward_calls(), c_api::forward_owned(), c_api::forward_over()],
    );
}

/// The scan and its posts, the dock poll, the zone.
fn scan_poll_zone(row: &mut Row<'_>, piece: u32) {
    match piece {
        0 => {
            row.append_text(" scan=").append_int(c_api::scan_installed());
            counts(row, &[c_api::scans_scoped(), c_api::scans_plain()]);
            row.append_text(" scanposts=").append_int(c_api::scan_posts_installed());
            row.append_text("/").append_uint(SCAN_POSTS);
            row.append_text("/").append_i64(c_api::scan_posts_forwarded());
            super::scan::probe_row(row);
            super::scan_view::status(row);
        }
        1 => {
            row.append_text(" poll=").append_int(c_api::poll_on());
            counts(row, &[c_api::polls(), c_api::poll_entered()]);
        }
        _ => {
            row.append_text(" zone=").append_int(c_api::zone_installed());
            counts(row, &[c_api::zone_own(), c_api::zone_none()]);
        }
    }
}

/// Slot 1's vehicle (adopted, suits left, in a suit, on foot into a ship), 2..N's airlock (suit, home, dock
/// keys, suit weapons, faults), the stays (deaths lived on, homes gone while out) and suit kit (lists, launchers).
fn vehicle_airlock_kit(row: &mut Row<'_>, piece: u32) {
    match piece {
        0 => {
            row.append_text(" vehicle=").append_u64(c_api::adopts());
            row.append_text("/").append_u64(c_api::lefts());
            row.append_text("/").append_int(c_api::in_suit());
            row.append_text("/").append_u64(c_api::vehicle_aboards());
        }
        1 => {
            row.append_text(" airlock=").append_u64(c_api::outs());
            row.append_text("/").append_u64(c_api::homes());
            row.append_text("/")
                .append_u64(c_api::far())
                .append_text("/")
                .append_u64(suit_state::STATE.weapons.get());
            row.append_text("/").append_uint(suit_state::STATE.equip_faults.get());
        }
        2 => {
            let slots = 1..=c_api::slot_count();
            let stays = slots.clone().fold(0u32, |n, k| n.wrapping_add(c_api::slot_stays(k)));
            let gone = slots.fold(0u32, |n, k| n.wrapping_add(c_api::slot_homes_gone(k)));
            row.append_text(" stay=").append_uint(stays);
            row.append_text("/").append_uint(gone);
        }
        _ => {
            row.append_text(" suitkit=").append_u64(suit_state::STATE.lists.get());
            row.append_text("/").append_u64(suit_state::STATE.launchers.get());
            row.append_text("/").append_uint(suit_state::STATE.suit_faults.get());
        }
    }
}

/// The suits started as X4's eject starts them, skipped, why, the last velocity ("%.3f" each, C's snprintf).
fn launch(row: &mut Row<'_>) {
    row.append_text(" launch=").append_u64(suit_state::STATE.launches.get());
    row.append_text("/").append_u64(suit_state::STATE.launch_skips.get());
    row.append_text("/").append_ctext(suit_state::STATE.launch_why.get()).append_text("/");
    row.format_f64(c"%.3f", f64::from(suit_state::STATE.launch_velocity.at(0)));
    row.append_text(",").format_f64(c"%.3f", f64::from(suit_state::STATE.launch_velocity.at(1)));
    row.append_text(",").format_f64(c"%.3f", f64::from(suit_state::STATE.launch_velocity.at(2)));
}

/// The eject's later steps given, suit hatches opened, ships without one.
fn exit(row: &mut Row<'_>) {
    let exits = suit_state::STATE.exit.get().counts;
    row.append_text(" exit=").append_u64(exits[0]);
    for count in &exits[1..] {
        row.append_text("/").append_u64(*count);
    }
}

/// The whole row (C's pdeath_status): its length, or 0 when it did not fit or a part answered 0.
pub fn status(row: &mut Row<'_>) -> c_int {
    life(row);
    for k in 1..=c_api::slot_count() {
        if !row.fits() {
            break;
        }
        slot(k, row);
    }
    if row.fits() {
        let losses = (1..=c_api::slot_count()).fold(0u32, |sum, k| sum.wrapping_add(c_api::slot_losses(k)));
        row.append_text(" losses=").append_uint(losses);
        wreck::status(row);
    }
    let pieces: [fn(&mut Row<'_>); 4] = [entry, fade, menu, events];
    for piece in pieces {
        if row.fits() {
            piece(row);
        }
    }
    if row.fits() {
        row.write_part(|rest| c_api::did_seen(rest.as_mut_ptr().cast(), rest.len()));
    }
    if row.fits() && !part(row, |out, capacity| c_api::collect_status(out, capacity)) {
        return 0;
    }
    if row.fits() {
        due(row);
    }
    if row.fits() && !part(row, |out, capacity| c_api::computer_status(out, capacity)) {
        return 0;
    }
    if row.fits() && !part(row, |out, capacity| c_api::place_status(out, capacity)) {
        return 0;
    }
    for piece in 0..3 {
        if row.fits() {
            scan_poll_zone(row, piece);
        }
    }
    for piece in 0..4 {
        if row.fits() {
            vehicle_airlock_kit(row, piece);
        }
    }
    if row.fits() {
        launch(row);
    }
    if row.fits() {
        exit(row);
    }
    row.end()
}
