//! xs_detail (C's rc_xs_target, rc_xs_external, rc_xs_distance): ShipExtraSmall::vfunc876 asks the local camera
//! whether a ship is its soft target, whether the view is external and how far the ship is; once the view points are
//! latched every player's answer counts: a ship is the target when it is any slot's soft target, the view is external
//! when any slot's is, and the distance is the smallest to a player's view (in a stock session the slots' ships in
//! external view, else the latched view points) in the ship's Sector. Before the first latch, X4's own answers. X4's
//! simulation threads; objects live in the native caller (plain loads, as C; no guard).
use core::ffi::{c_char, c_int, c_uint};

use x4::c::Opaque;
use x4::data::component;
use x4::{Address, Ordering};

use super::super::c_api::{
    call_xs_distance, call_xs_external, call_xs_player, call_xs_target, pick_rows_ticks, pilot_count,
    pilot_ship, stub_count, vpl_external_view, vpl_slot_count, vpl_soft_target, world_portable,
};
use super::super::pick_rows_log::{Extra, note};
use super::super::state::STATE;
use super::super::transform_get::thread_time;
use super::super::types::{STANDINS, XS_DISTANCE_CALL, XS_EXTERNAL_CALL, XS_TARGET_CALL, object};
use super::points_distance_find::{distance_squared, object_sector};

/// The policy row's site of an XS distance answer.
const XS_DISTANCE_SITE: u32 = 0x10a;
/// The answer without a view in the ship's Sector (squared metres; C's 3.0e38f).
const NO_VIEW: f32 = 3.0e38;
/// Below this squared distance an answer counts as near (counters and rows only).
const NEAR: f32 = 4.0e6;

/// The players' slot count (the test's stand-in, else pilot_stock_view's vpl_slot_count).
fn slot_count() -> c_uint {
    match STATE.vpl_count.get() {
        Some(count) => count(),
        None => vpl_slot_count(),
    }
}

/// Slot `k`'s soft target, a portable id (the test's stand-in, else vpl_soft_target).
fn soft_target(k: c_uint) -> u64 {
    match STATE.vpl_target.get() {
        Some(target) => target(k),
        None => vpl_soft_target(k),
    }
}

/// Whether slot `k` is in external view (the test's stand-in, else vpl_external_view).
fn external_view(k: c_uint) -> bool {
    let external: c_int = match STATE.vpl_external.get() {
        Some(external) => external(k),
        None => vpl_external_view(k),
    };
    external != 0
}

/// Slot `k`'s ship (the test's stand-in, else the resolved pilot slot's object; C's rc_vpl_ship_native).
fn slot_ship(k: c_uint) -> Address {
    match STATE.vpl_ship.get() {
        Some(ship) => Address::new(ship(k).value()),
        None if k >= 1 && k <= pilot_count() => pilot_ship(k - 1),
        None => Address::NULL,
    }
}

/// The ship into `out` when it is some slot's soft target, else NULL (stub 35; X4's getter outside a stock session or
/// before the first latch). Returns `out`.
pub fn target(ship: Address, out: Address) -> Address {
    stub_count(XS_TARGET_CALL);
    let slots = slot_count();
    if slots == 0 || STATE.shape_count.load(Ordering::SeqCst) < 0 {
        return call_xs_target(ship, out);
    }
    out.store_plain::<usize>(0);
    let runtime =
        if ship.is_null() { 0 } else { ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>() };
    let portable = if runtime != 0 { world_portable(runtime) } else { 0 };
    let mut k = 1;
    while portable != 0 && k <= slots {
        let soft = soft_target(k);
        if soft > 1 && soft == portable {
            out.store_plain::<usize>(ship.value());
            STATE.xs_targets.fetch_add(1, Ordering::SeqCst);
            break;
        }
        k += 1;
    }
    out
}

/// Whether the view is external (stub 20): 1 when any slot's is, and for every ship without slots; X4's own answer
/// (as it gives it) before the first latch.
pub fn external() -> c_char {
    stub_count(XS_EXTERNAL_CALL);
    if STATE.shape_count.load(Ordering::SeqCst) < 0 {
        return call_xs_external();
    }
    let slots = slot_count();
    if slots == 0 {
        return 1;
    }
    c_char::from((1..=slots).any(external_view))
}

/// The ship's smallest squared distance to a player's view in its Sector (stub 21; 3.0e38 without one; X4's before
/// the first latch). In a stock session the slots' ships in external view, else the latched view points.
pub fn distance(ship: Address) -> f32 {
    stub_count(XS_DISTANCE_CALL);
    let count = STATE.shape_count.load(Ordering::SeqCst);
    if count < 0 {
        return call_xs_distance(ship);
    }
    let sector = object_sector(ship);
    let now = thread_time();
    let mut best = -1.0f32;
    let slots = slot_count();
    let latched = u32::try_from(count).unwrap_or(0);
    let candidates = if slots != 0 { slots } else { latched };
    let bound = if slots != 0 { slots } else { STANDINS as u32 };
    let mut i = 0;
    while !sector.is_null() && i < candidates && i < bound {
        let point = if slots != 0 {
            let ship_k = if external_view(i + 1) { slot_ship(i + 1) } else { Address::NULL };
            if ship_k.is_null() || object_sector(ship_k).value() != sector.value() {
                i += 1;
                continue;
            }
            ship_k
        } else {
            let point = STATE.shape_points.at(i as usize).value();
            if point == 0 || STATE.shape_sectors.at(i as usize).value() != sector.value() {
                i += 1;
                continue;
            }
            Address::new(point)
        };
        let d = distance_squared(point, ship, now, sector);
        if best < 0.0 || d < best {
            best = d;
        }
        i += 1;
    }
    if best < 0.0 {
        best = NO_VIEW;
    }
    let counter = if best < NEAR { &STATE.xs_near } else { &STATE.xs_far };
    counter.fetch_add(1, Ordering::SeqCst);
    if pick_rows_ticks() != 0 && !ship.is_null() {
        note(XS_DISTANCE_SITE, ship, object::R12, i32::from(best < NEAR), Extra::Position([best, 0.0, 0.0]));
    }
    best
}

/// The ship's squared distance to the nearest player (stubs 99 and 100, `call`): X4 asks it of its own player and of
/// the ship he steers from elsewhere, in the picture's copies of the places, which each PC's own camera writes. With
/// player 1 in the outside view his PC answered "far" for the drones beside his ship and made their bodies anew, and
/// the other PC kept them (24 Dec 2026). Here: the nearest latched view point in the ship's Sector, both where the
/// simulation has them (3.0e38 without one). X4's own answer before the first latch.
pub fn player_distance(call: u32, from: Opaque, ship: Address, space: Opaque, flag: c_uint) -> f32 {
    stub_count(call);
    let count = STATE.shape_count.load(Ordering::SeqCst);
    if count < 0 {
        return call_xs_player(call, from, ship, space, flag);
    }
    let sector = object_sector(ship);
    let now = thread_time();
    let mut best = -1.0f32;
    let points = usize::try_from(count).unwrap_or(0).min(STANDINS);
    for i in 0..if sector.is_null() { 0 } else { points } {
        let point = STATE.shape_points.at(i).value();
        if point == 0 || STATE.shape_sectors.at(i).value() != sector.value() {
            continue;
        }
        let d = distance_squared(Address::new(point), ship, now, sector);
        if best < 0.0 || d < best {
            best = d;
        }
    }
    if best < 0.0 {
        best = NO_VIEW;
    }
    if best < NEAR {
        STATE.xs_players.fetch_add(1, Ordering::SeqCst);
    }
    best
}
