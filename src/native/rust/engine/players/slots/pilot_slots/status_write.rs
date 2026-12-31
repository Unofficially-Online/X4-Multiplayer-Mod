//! The slots' part of the stock piloting's status row (C: pslot_status): the slots' life, the routes, the
//! seats' options, each slot's last resolve, each seated slot's counters and stored bank, the update and
//! lookup sites, the HUD's deliveries, the failed leaves, room attention's part, the getters called outside
//! or while drawing.
use x4::{CText, Row};

use super::types::{HUD_RECENT, PLAYER_SLOTS, VT_SLOTS};
use super::{c_api, far_upkeep, scope_store, wrapped_calls};

/// The FNV-1a 32 of slot k's first store (0 without one), as C hashes `first[0..first_length]`.
fn first_hash(k: u32) -> u32 {
    let length = c_api::slot_first_length(k);
    if length == 0 {
        return 0;
    }
    (0..length)
        .fold(2_166_136_261u32, |h, i| (h ^ u32::from(c_api::slot_first_byte(k, i))).wrapping_mul(16_777_619))
}

/// `text`, or `instead` for C's NULL.
fn or(text: CText, instead: &str, row: &mut Row<'_>) {
    if text.is_null() {
        row.append_text(instead);
    } else {
        row.append_ctext(text);
    }
}

/// The life, the routes and the seats' options.
fn life(row: &mut Row<'_>) {
    row.append_text(" slots=").append_ctext(c_api::stage());
    row.append_text(" slots_why=").append_ctext(c_api::why());
    row.append_text(" slots_mask=").append_hex(c_api::mask());
    row.append_text(" hook=").append_int(c_api::hook_installed());
    row.append_text(" updates=")
        .append_i64(c_api::updates())
        .append_text("/")
        .append_i64(c_api::hook_calls());
    row.append_text(" routes=").append_i64(c_api::route_hits(0));
    row.append_text("/").append_i64(c_api::route_hits(1)).append_text("/").append_i64(c_api::route_hits(2));
    row.append_text(" canonical_gone=").append_i64(c_api::canonical_gone());
    row.append_text(" seat_live=").append_int(c_api::seat_live_pose());
    row.append_text(":")
        .append_i64(c_api::seat_live_seats())
        .append_text(":")
        .append_i64(c_api::seat_live_cleared());
    row.append_text(" first_stores=").append_int(c_api::first_stores());
    row.append_text(":").append_i64(c_api::first_absent()).append_text(":").append_i64(c_api::take_flags());
    row.append_text(" post=").append_int(c_api::post_on());
    for count in [c_api::post_swaps(), c_api::post_same(), c_api::post_taken(), c_api::post_unreadable()] {
        row.append_text(":").append_i64(count);
    }
    row.append_text(":").append_i64(c_api::post_lost());
    row.append_text(" seat_vector=").append_int(c_api::vector_on());
    row.append_text(":").append_i64(c_api::vector_restored());
    row.append_text(" bare=").append_i64(c_api::pilot_bare());
    row.append_text(" start_posts=").append_i64(c_api::start_posts());
    row.append_text(" start_throttles=").append_i64(c_api::start_throttles());
    row.append_text(" made=").append_i64(c_api::slots_made());
    row.append_text(" seat_settle=").append_int(c_api::seat_settle());
    for count in [c_api::settled(), c_api::settle_restamped(), c_api::settle_left()] {
        row.append_text("/").append_i64(count);
    }
    row.append_text(" late_lost=").append_i64(c_api::late_lost());
    row.append_text(" p1_held=").append_int(c_api::factory_refs_before());
    row.append_text("/").append_int(c_api::factory_refs_after());
    row.append_text("/").append_u64(c_api::factory_refs_unlike());
}

/// Each slot's last resolve ("-" resolved, else where it stopped), then what a bare hull lacked.
fn resolves(row: &mut Row<'_>) {
    for i in 0..c_api::slot_count().min(PLAYER_SLOTS) {
        row.append_text(if i == 0 { " resolve=" } else { "," }).append_uint(i + 1).append_text(":");
        or(c_api::resolve_why(i), "?", row);
        if c_api::resolve_bare(i) != 0 {
            row.append_text("/");
            or(c_api::resolve_bare_why(i), "?", row);
        }
    }
}

/// Each slot 2..N of the mask: seated, the authority byte, in a room, its counters, the parts, its first
/// store's hash; then its smoothed throttle's bits and its stored input bank's hash (diagnostics).
fn slot(k: u32, row: &mut Row<'_>) {
    row.append_text(" s").append_uint(k).append_text("=").append_int(c_api::slot_seated(k));
    row.append_text("/").append_uint(c_api::slot_authority(k));
    row.append_text("/").append_int(i32::from(c_api::slot_roomless(k) == 0));
    for count in [
        c_api::slot_scopes(k),
        c_api::slot_updates(k),
        c_api::slot_upkeep(k),
        c_api::slot_environment(k),
        c_api::slot_owner(k),
        c_api::slot_replays(k),
        c_api::slot_refused(k),
    ] {
        row.append_text("/").append_i64(count);
    }
    row.append_text("/").append_hex(c_api::slot_auth_parts(k));
    row.append_text("/").append_hex_digits(first_hash(k), 8);
    row.append_text(" u")
        .append_uint(k)
        .append_text("=")
        .append_hex_digits(c_api::slot_throttle(k).to_bits(), 8);
    row.append_text("/").append_hex_digits(scope_store::bank_fnv(c_api::slot_record(k).cast_const()), 8);
    if c_api::pq_checks(k) != 0 || c_api::pq_state(k) != 0 {
        row.append_text(" pq").append_uint(k).append_text("=").append_hex(c_api::pq_state(k));
        row.append_text("/").append_hex(c_api::pq_miss(k)).append_text("/").append_i64(c_api::pq_checks(k));
    }
}

/// The update and lookup sites, the take flag, the HUD's events, the controller ends, the docking and contact
/// calls.
fn sites(row: &mut Row<'_>) {
    row.append_text(" upd=").append_hex64(c_api::hook_now()).append_text("/").append_hex64(c_api::pass_now());
    row.append_text("/").append_u64(c_api::pass_tick());
    row.append_text(" lookup=")
        .append_int(c_api::lookup_installed())
        .append_text("/")
        .append_i64(c_api::lookup_empty());
    row.append_text(" takeflag=").append_int(c_api::flag_installed());
    row.append_text(" hud=").append_int(c_api::hud_installed());
    for count in [c_api::hud_seen(), c_api::hud_kept(), c_api::hud_delivered(), c_api::hud_faults()] {
        row.append_text("/").append_i64(count);
    }
    row.append_text(" ctl_end=").append_int(c_api::ctl_end_installed());
    row.append_text("/")
        .append_i64(c_api::ctl_ends_scoped())
        .append_text("/")
        .append_i64(c_api::ctl_ends_plain());
    row.append_text(" dockq=")
        .append_i64(c_api::dockq_scoped())
        .append_text("/")
        .append_i64(c_api::dockq_plain());
    row.append_text(" contact=")
        .append_i64(c_api::contact_scoped())
        .append_text("/")
        .append_i64(c_api::contact_plain());
    row.append_text(" ctl_inside=").append_i64(c_api::ctl_ends_inside());
}

/// The HUD's last deliveries, newest first, after the own slot's last edge (-1 none).
fn hud_last(row: &mut Row<'_>) {
    row.append_text(" hud_last=").append_int(c_api::hud_state());
    let count = c_api::hud_recent_count();
    for i in 0..HUD_RECENT.min(count) {
        let at = (count.wrapping_sub(1).wrapping_sub(i)) % HUD_RECENT;
        row.append_text(",").append_uint(c_api::hud_recent_which(at)).append_text("@");
        row.append_u64(c_api::hud_recent_tick(at));
    }
}

/// Failed leaves / the last check / its slot / the parent's ID and the seat's; seats that kept P_k's parent;
/// leaves of a player without a seat.
fn leaves(row: &mut Row<'_>) {
    row.append_text(" leave=").append_i64(c_api::leave_fails()).append_text("/");
    or(c_api::leave_last(), "-", row);
    row.append_text("/").append_uint(c_api::leave_slot());
    row.append_text("/")
        .append_hex_u64(c_api::leave_parent_id())
        .append_text("/")
        .append_hex_u64(c_api::leave_at_id());
    row.append_text(" unseat_kept=").append_i64(c_api::unseat_kept());
    row.append_text(" leave_seatless=").append_i64(c_api::leave_seatless());
}

/// One getters' list (" getters_out=i:n,..."; " getters_render=" when `render`), the slots called only.
fn getters(row: &mut Row<'_>, key: &str, render: bool) {
    let mut first = true;
    for i in 0..VT_SLOTS {
        let n = if render { c_api::getter_render(i) } else { c_api::getter_out(i) };
        if n == 0 {
            continue;
        }
        row.append_text(if first { key } else { "," }).append_uint(i).append_text(":").append_i64(n);
        first = false;
    }
}

/// The whole part into `row` (C's text, piece for piece; the caller's status_end answers 0 when it is cut).
pub fn status(row: &mut Row<'_>) {
    life(row);
    resolves(row);
    for k in 2..=PLAYER_SLOTS {
        if c_api::mask() >> (k - 1) & 1 != 0 {
            slot(k, row);
        }
    }
    far_upkeep::field(row);
    sites(row);
    hud_last(row);
    leaves(row);
    row.write_part(|rest| {
        let mut part = Row::begin(rest);
        wrapped_calls::present_text(&mut part);
        let count = part.end();
        if count == 0 && !rest.is_empty() {
            rest[0] = 0;
        }
        count
    });
    row.write_part(c_api::room_attention_part);
    getters(row, " getters_out=", false);
    getters(row, " getters_render=", true);
}
