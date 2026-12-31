//! The rule both stubs ask (sbody_near), on the simulation thread X4 asks on: is a latched view point other than
//! view point 1 the ship itself or within 250 km of it, measured with X4's own call, sum and constant. It reads
//! the latched view points without their lock: the latch runs while the simulation is parked.
//! Where the PCs share the sectors out by the rule `near` view point 1 is each PC's own player and not the same on all, so it is
//! asked as the others are; and X4's own second test, by its player, is not asked at all (`stubs_write`). On a super highway
//! only those count who fly on it: the PCs have a ship in a sector at different places (perf/sector_owner/highways). And in a
//! sector only those who are in it, for a view into another one may be a view on that player's PC alone (perf/sector_owner/rides).
use x4::c::Word;
use x4::data::component;
use x4::{Address, Ordering};

use super::c_api::{self, VIEW_MAX, VIEW_PLAYERS};
use super::state::STATE;
use crate::perf::sector_owner::{self, rides};

/// Yes when a view point 2..N (any, where the PCs share the sectors) is `ship` or within range of it; no when off, not in 'players' mode, without
/// GetTransformRelativeTo, or when the thread has no game time. FLOAT: the distance is C's f32 sum in C's order.
pub fn ship_near(ship: Address) -> bool {
    STATE.asks.fetch_add(1, Ordering::SeqCst);
    if !STATE.installed.is_set()
        || ship.is_null()
        || c_api::view_mode() != VIEW_PLAYERS
        || c_api::view_active() == 0
        || !c_api::transform_known()
    {
        return false;
    }
    let count = c_api::view_count().min(VIEW_MAX);
    let is_shared = sector_owner::is_near();
    let place = if is_shared { rides::whereabouts(ship) } else { None };
    let mut is_beyond = false;
    let mut now: Option<Word<f64>> = None;
    for index in u32::from(!is_shared)..count {
        let point = c_api::view_point(index);
        if point.is_null()
            || point.offset(component::RUNTIME_ID.offset).read::<u64>() != Some(c_api::view_id(index))
        {
            continue;
        }
        if point == ship {
            STATE.own_ship.fetch_add(1, Ordering::SeqCst);
            STATE.near.fetch_add(1, Ordering::SeqCst);
            return true;
        }
        if now.is_none() {
            now = c_api::game_time();
            if now.is_none() {
                STATE.no_time.fetch_add(1, Ordering::SeqCst);
                return false;
            }
        }
        if within_range(point, ship, now.expect("game time word")) {
            if is_shared && rides::whereabouts(point) != place {
                is_beyond = true;
                continue;
            }
            STATE.near.fetch_add(1, Ordering::SeqCst);
            return true;
        }
    }
    if is_shared {
        rides::refused(is_beyond);
    }
    false
}

/// `point` is within X4's range of `ship` (slot 876's PosRot start, X4's call, C's f32 sum, `!(d > range)`).
fn within_range(point: Address, ship: Address, now: Word<f64>) -> bool {
    let mut m = [0.0f32; 16];
    m[4..].copy_from_slice(&c_api::rotation_rows());
    c_api::transform_relative(point, &mut m, now.get(), ship);
    let x = m[0] * m[0];
    let y = m[1] * m[1];
    let z = m[2] * m[2];
    let d = x + (y + z);
    let beyond = d > c_api::range_squared();
    !beyond
}
