//! field_fill's frame (C's rc_fill_view_points, rc_fill_frame_tls, rc_fill_frame): once per frame on the UI thread
//! (frame.h, step slot 6) the active store's entries are copied under the store's lock, then each live cell is
//! refreshed and, where X4 would place objects, its entries' records within reach of the points become field
//! objects (fill/field_objects_apply.rs). The points: view point 1 in its zone's axes, or with 'views' every latched
//! view point whose zone takes them, per cell those of the cell's cluster in the cell's axes. X4's thread random word
//! is the tick's for the walk and the caller's again after. Locks: the entry's, then (inside) the field's.
use x4::c::Opaque;
use x4::data::{class_id, region_manager, thread_state};
use x4::sync::X4Lock;
use x4::{Address, Ordering, image, lockstep, tls};

use super::super::ancestors_find::ancestor;
use super::super::c_api::{view_count, view_sector, view_zone};
use super::super::fill::field_fill_calls::FillCalls;
use super::super::fill::field_objects_apply::{field, slot};
use super::super::fill::tree_nodes_find::next;
use super::super::fill::view_points_get::{view_point, zone_takes};
use super::super::state::STATE;
use super::super::transform_get::transform_in;
use super::super::types::{FILL_DOMAIN, FILL_ENTRIES, STANDINS};
use super::ZONE;

/// The store's CRITICAL_SECTION.
const STORE_LOCK: usize = 0x68;
/// The store's active list: begin, end.
const STORE_BEGIN: usize = 0x40;
/// The active list's end.
const STORE_END: usize = 0x48;
/// An entry's CRITICAL_SECTION.
const ENTRY_LOCK: usize = 0x8f0;
/// An entry's cell.
const ENTRY_CELL: usize = 0x8e0;
/// An entry's tree header.
const ENTRY_HEADER: usize = 0x10;
/// The tree's leftmost node.
const ENTRY_LEFTMOST: usize = 0x30;
/// A cell's flags; FLAG_SKIP: X4 skips the cell.
const CELL_FLAGS: usize = 0x1e4;
/// The cell flag X4 skips a cell for.
const FLAG_SKIP: u32 = 0x20000;
/// A cell's attention, int32.
const CELL_ATTENTION: usize = 0x1ec;
/// The cell's vtable entry (byte offset; slot 688) asked whether it places objects at its attention.
const CELL_PLACES: u32 = 0x1580;

/// `extern "C" fn(cell, attention, 0) -> char`.
type PlacesFn = extern "C" fn(Opaque, i32, i32) -> i8;

/// The address as C's `void *`.
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// The word at `at` as an address.
fn word(at: Address) -> Address {
    Address::new(at.load_plain::<usize>())
}

/// 'views': the latched view points (index 0 = `viewpoint`) whose zone takes field objects, with their clusters.
fn view_points(
    viewpoint: Address,
    points: &mut [Address; STANDINS],
    clusters: &mut [Address; STANDINS],
) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < view_count() && (i as usize) < STANDINS {
        let p = if i != 0 { view_point(i) } else { viewpoint };
        i += 1;
        if p.is_null() || !zone_takes(ancestor(p, ZONE)) {
            continue;
        }
        points[n] = p;
        clusters[n] = ancestor(p, class_id::proposed::CLUSTER);
        n += 1;
    }
    n
}

/// The cell takes objects now (its vtable entry at its attention).
fn cell_places(cell: Address) -> bool {
    let places = slot(cell, CELL_PLACES).as_c_fn::<PlacesFn>().expect("the cell's vtable entry");
    places(opaque(cell), cell.offset(CELL_ATTENTION).load_plain::<i32>(), 0) != 0
}

/// Every record of the entry's tree (leftmost to the header) for `at` in `zone`'s axes.
fn walk(c: &FillCalls, entry: Address, cell: Address, zone: Address, at: &[[f32; 3]], now: f64) {
    let header = entry.offset(ENTRY_HEADER);
    let mut node = word(entry.offset(ENTRY_LEFTMOST));
    while node != header {
        field(c, cell, node, zone, at, now);
        node = next(node);
    }
}

/// One frame's fill on X4 thread block `tls`; false only when the store holds more entries than the copy (C's 0).
pub fn frame_tls(viewpoint: Address, tick: u64, tls: Address) -> bool {
    let zone = Address::new(view_zone().value());
    if tls.is_null() || zone.is_null() || view_sector().is_null() {
        return true;
    }
    let own = zone_takes(zone);
    let views = STATE.fill_views.get() != 0;
    let mut vps = [Address::NULL; STANDINS];
    let mut vclusters = [Address::NULL; STANDINS];
    let nvps = if views { view_points(viewpoint, &mut vps, &mut vclusters) } else { 0 };
    let insert = if views { nvps != 0 } else { own };
    let manager = word(image::address(region_manager::global::INSTANCE.rva));
    if manager.is_null() {
        return true;
    }
    let store = manager.offset(region_manager::STORE);
    let count = X4Lock::at(store.offset(STORE_LOCK)).plain(|| {
        let begin = word(store.offset(STORE_BEGIN));
        let end = word(store.offset(STORE_END));
        let count = (end.value().cast_signed().wrapping_sub(begin.value().cast_signed()) / 8).cast_unsigned();
        if count <= FILL_ENTRIES && count != 0 {
            for i in 0..count {
                STATE.fill_copy.set_at(i, begin.offset(i * 8).load_plain::<usize>());
            }
        }
        count
    });
    if count > FILL_ENTRIES {
        return false;
    }
    let c = FillCalls::now();
    let now = tls.offset(thread_state::GAME_TIME).load_plain::<f64>();
    let mut at = [[0.0f32; 3]; STANDINS];
    let mut points = 0;
    if !views {
        let m = transform_in(viewpoint, now, zone).m;
        if own {
            at[0] = [m[0], m[1], m[2]];
            points = 1;
        }
    }
    STATE.fill_points.set(if views { nvps as u32 } else { points as u32 });
    let rng = tls.offset(thread_state::RNG_STATE);
    let saved = rng.load_plain::<u64>();
    rng.store_plain(lockstep::seed(FILL_DOMAIN, tick, 0, 0, 0, 0));
    for i in 0..count {
        let entry = Address::new(STATE.fill_copy.at(i));
        X4Lock::at(entry.offset(ENTRY_LOCK)).plain(|| {
            let cell = word(entry.offset(ENTRY_CELL));
            if cell.is_null() || cell.offset(CELL_FLAGS).load_plain::<u32>() & FLAG_SKIP != 0 {
                return;
            }
            super::super::fill::resource_areas_compute::clear_yield_armed();
            c.refresh.expect("rc_fill_calls().refresh")(opaque(entry));
            super::super::fill::resource_areas_compute::clear_yield_armed();
            STATE.fill_cells.fetch_add(1, Ordering::SeqCst);
            if !insert || !cell_places(cell) {
                return;
            }
            if !views {
                walk(&c, entry, cell, zone, &at[..points], now);
                return;
            }
            // the view points of the cell's cluster, in the cell's axes
            let cluster = ancestor(cell, class_id::proposed::CLUSTER);
            points = 0;
            for (p, p_cluster) in vps.iter().zip(&vclusters).take(nvps) {
                if cluster.is_null() || *p_cluster != cluster {
                    continue;
                }
                let m = transform_in(*p, now, cell).m;
                at[points] = [m[0], m[1], m[2]];
                points += 1;
            }
            if points != 0 {
                walk(&c, entry, cell, cell, &at[..points], now);
            }
        });
    }
    rng.store_plain(saved);
    STATE.fill_frames.fetch_add(1, Ordering::SeqCst);
    true
}

/// One frame's fill on this thread's X4 block (C's rc_fill_frame).
pub fn frame(viewpoint: Address, tick: u64) -> bool {
    frame_tls(viewpoint, tick, tls::x4_block())
}
