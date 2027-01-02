//! Publish valid view points with their sectors and clusters on the frame thread.
//! Readers see zero while the latch is written and see the count after a full barrier.
use core::sync::atomic::fence;

use x4::c::Opaque;
use x4::data::{class_id, component, universe};
use x4::{Address, Ordering};

use super::super::ancestors_find::ancestor;
use super::super::c_api::{view_count, view_id, view_latched, view_point_object};
use super::super::state::STATE;
use super::super::types::{PLAYER_IN_UNIVERSE, STANDINS};
use crate::perf::shape_aboard;

/// The player object's ship-level ancestor class the latch falls back to (no fact names 0x49).
const CLASS_PLAYER_SHIP: u32 = 0x49;

/// Latch the view points for the next frame (count 0 first, the points, a barrier, then the count).
pub fn latch() {
    STATE.shape_count.swap(0, Ordering::SeqCst);
    super::super::c_api::lift_latch(super::super::transform_get::thread_time());
    shape_aboard::latch();
    let mut n: i32 = 0;
    let mut i: u32 = 0;
    while view_latched() != 0 && i < view_count() && (i as usize) < STANDINS {
        let point = view_point_object(i);
        let live = !point.is_null()
            && matches!(point.offset(component::RUNTIME_ID.offset).read::<u64>(), Some(id) if id == view_id(i));
        if live {
            put(n as usize, point);
            n += 1;
        }
        i += 1;
    }
    if n == 0
        && let Some(ship) = player_ship()
    {
        put(0, ship);
        n = 1;
    }
    fence(Ordering::SeqCst); // C's MemoryBarrier before the count
    STATE.shape_count.swap(n, Ordering::SeqCst);
}

/// Point `n` with its Sector and Cluster.
fn put(n: usize, point: Address) {
    STATE.shape_points.set_at(n, Opaque::of_value(point.value()));
    STATE.shape_sectors.set_at(n, Opaque::of_value(ancestor(point, component::CLASS_SECTOR).value()));
    STATE.shape_clusters.set_at(n, Opaque::of_value(ancestor(point, class_id::proposed::CLUSTER).value()));
}

/// The player object's class-0x49 ancestor, else the player object; None without a player or a readable parent
/// word (g_Universe by a plain load as C's; the player and its parent by guarded reads).
fn player_ship() -> Option<Address> {
    let universe = x4::image::load_global(&universe::global::INSTANCE);
    let player = if universe.is_null() {
        Address::NULL
    } else {
        Address::new(universe.offset(PLAYER_IN_UNIVERSE).read::<usize>().unwrap_or(0))
    };
    if player.is_null() {
        return None;
    }
    let parent = Address::new(player.offset(component::PARENT.offset).read::<usize>()?);
    let ship = if parent.is_null() { Address::NULL } else { ancestor(parent, CLASS_PLAYER_SHIP) };
    Some(if ship.is_null() { player } else { ship })
}
