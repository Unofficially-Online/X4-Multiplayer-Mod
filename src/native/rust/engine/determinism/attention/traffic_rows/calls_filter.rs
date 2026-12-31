//! Route the renderer's writes according to which side of the pass should place traffic.
use x4::Address;

use super::c_api as c;
use super::targets_settle;
use super::views_apply::{ours, skip};
use super::x4_needs;
use crate::determinism::attention::traffic_tells;
use crate::perf::sector_owner::{craft, pictures};

/// Count every call, but only record the ship and position when the placement will run.
pub fn place(call: u32, ship: Address, position: Address, pose: Address, parent: Address) {
    c::count_call(call);
    let own = ours();
    if skip(own) {
        c::count_place_skipped();
        return;
    }
    c::note_place(u32::from(own));
    if c::rows() != 0 && !ship.is_null() && !position.is_null() {
        c::position_row(ship, position, i32::from(own));
    }
    if own {
        targets_settle::keep(ship, position, pose);
    }
    c::place(call, ship, position, pose, parent);
}

/// Keep collision filters on the same side as the placement.
pub fn filter(traffic: Address, ship: Address, now: f64, start: f64, end: f64, lane: Address) -> Address {
    c::count_call(c::FILTER);
    let own = ours();
    if skip(own) {
        c::count_filter_skipped();
        return Address::NULL;
    }
    c::note_filter(u32::from(own));
    c::filter(traffic, ship, now, start, end, lane)
}

/// Is a player near this zone, and is it awake? The simulation asks the zone itself, as X4's zone movement does, and never
/// the picture's two copies: after a late join one of the joiner's still held its load's level, and the joiner made a
/// station's ships one step later than the others.
/// Where the pass asks and goes on with the zone, that gets a random word of its own (`pictures`).
/// Behind the pass's question X4 takes away the traffic that is over: who is in it hears it first (`traffic_tells`).
pub fn near(zone: Address, copy: i8, sim: bool, call: u32) -> i8 {
    let is_pass = call == c::NEAR + 1;
    if is_pass && craft::is_quiet(zone) {
        c::count_call(call);
        traffic_tells::look(zone, true);
        return 0; // X4 switches it off then, if it is on
    }
    let is_near = asked(zone, copy, sim, call);
    if is_pass && is_near != 0 {
        pictures::begins(zone);
    }
    is_near
}

/// See `near`.
fn asked(zone: Address, copy: i8, sim: bool, call: u32) -> i8 {
    c::count_call(call);
    if !sim || zone.is_null() {
        return c::near(zone, copy, call);
    }
    c::count_near();
    if x4_needs::level_copy_apart(zone) {
        c::count_near_apart();
    }
    let is_near = c::near(zone, 0, call);
    if call == c::NEAR + 1 {
        traffic_tells::look(zone, is_near == 0);
    }
    is_near
}

/// Only the original render pass draws instances.
pub fn draw(args: [u64; 8]) {
    c::count_call(c::DRAW);
    if ours() {
        c::count_draw_skipped();
    } else {
        c::draw(args);
    }
}
