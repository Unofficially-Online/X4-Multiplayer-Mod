//! The stores' passes (C's rc_fs_pass, rc_fs_unload, rc_fs_new, rc_fs_unload_all, rc_fs_stop). RegionManager::Run's
//! pass of X4's store (stub 62 at 0xef325e: X4's 0xeea8a0(manager + 0x60)) runs, then the relist, then one pass of
//! each further latched view point's store (made on first need: 0x1000 bytes, X4's constructor 0xeea060), each with
//! its view point as the region 'sim' answer; a view point gone unloads its store (X4's 0xeeb530). Region thread,
//! MoveWorker parked. At the stop the extra stores are unloaded, unless the world went: X4 frees its stores with
//! the world then, and unloading one would reset entries whose zones went too (X4's own fatal check).
use x4::c::Opaque;
use x4::data::region_store;
use x4::{Address, Ordering, image, os};

use super::super::c_api::{call_target, quiet_pass_new, stub_count};
use super::super::fill::view_points_get::view_point;
use super::super::slots_locate::manager_camera;
use super::super::state::{FsNewFn, FsStoreFn, STATE};
use super::super::types::{FS_RUN_CALL, FS_STORE_BYTES, STANDINS};
use super::super::world_watch::{standin, world_gone};
use super::active_lists_write::relist;
use super::field_stores_find::store_of;
use super::region_readers_apply::{read, reader_yield};
use super::store_cells_count::table;
use crate::perf::sector_owner::{cells, cells_anew};

/// An address as C's `void *`.
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// Everything out of `store` (C's rc_fs_empty; X4's 0xeeb530 or the test's).
fn empty(store: Address) {
    let x4_unload: FsStoreFn = STATE.fs_unload_test.get().unwrap_or_else(|| {
        image::address(region_store::proposed::function::UNLOAD.rva).as_c_fn().expect("region_store.unload")
    });
    x4_unload(opaque(store));
    STATE.fs_unloads.fetch_add(1, Ordering::SeqCst);
}

/// View point `i`'s store unloaded when it holds content (C's rc_fs_unload).
fn unload(i: usize) {
    if i != 0 && i < STANDINS && !STATE.fs_store.at(i).is_null() && !STATE.fs_owner.at(i).is_null() {
        empty(STATE.fs_store.at(i));
        STATE.fs_owner.set_at(i, Opaque::NULL);
    }
}

/// X4's store and those of the further view points, null for one not in use (C's rc_fs_stores).
fn stores() -> impl Iterator<Item = Address> {
    (0..STANDINS).map(|i| {
        let is_empty = i != 0 && STATE.fs_owner.at(i).is_null();
        if is_empty { Address::NULL } else { store_of(i as u32) }
    })
}

/// A new extra store (C's rc_fs_new): its memory, X4's constructor (or the test's) on it; NULL without memory.
fn new_store() -> Address {
    let Some(p) = os::alloc(FS_STORE_BYTES) else {
        STATE.fs_failed.fetch_add(1, Ordering::SeqCst);
        return Address::NULL;
    };
    let construct: FsNewFn = STATE.fs_new_test.get().unwrap_or_else(|| {
        image::address(region_store::proposed::function::CONSTRUCT.rva)
            .as_c_fn()
            .expect("region_store.construct")
    });
    construct(opaque(p));
    STATE.fs_made.fetch_add(1, Ordering::SeqCst);
    p
}

/// The pass stub (C's rc_fs_pass): X4's pass alone without field stores, the region 'sim' or a stand-in; else
/// one reader registration, the cells' table, X4's store, the relist, then each view point's store.
pub fn pass(store: Opaque) {
    stub_count(FS_RUN_CALL);
    let native: FsStoreFn = STATE
        .fs_pass_test
        .get()
        .unwrap_or_else(|| call_target(FS_RUN_CALL).as_c_fn().expect("rc_calls[RC_FS_RUN_CALL]"));
    STATE.fs_current.set(0);
    STATE.fs_cluster_id.set(0);
    quiet_pass_new();
    if STATE.field_stores.get() == 0 || STATE.rsim.get() == 0 || standin(manager_camera()).is_null() {
        native(store);
        return;
    }
    let reader = STATE.fs_reader.get();
    if reader != 0 {
        read(1);
    }
    cells_anew::before(stores(), empty);
    table();
    cells_anew::begins(0, Address::new(store.value()));
    native(store);
    relist();
    for i in 1..STANDINS {
        let p = view_point(i as u32);
        reader_yield();
        if p.is_null() {
            unload(i);
            continue;
        }
        if STATE.fs_store.at(i).is_null() {
            STATE.fs_store.set_at(i, new_store());
            if STATE.fs_store.at(i).is_null() {
                continue;
            }
        }
        STATE.fs_owner.set_at(i, opaque(p));
        STATE.fs_current.set(i as i32);
        STATE.fs_cluster_id.set(0);
        STATE.rsim_view.set(p);
        quiet_pass_new();
        cells_anew::begins(i, STATE.fs_store.at(i));
        native(opaque(STATE.fs_store.at(i)));
        STATE.rsim_view.set(Address::NULL);
        STATE.fs_current.set(0);
        STATE.fs_passes.fetch_add(1, Ordering::SeqCst);
    }
    STATE.fs_cluster_id.set(0);
    if reader != 0 {
        read(0);
        STATE.fs_reader_passes.fetch_add(1, Ordering::SeqCst);
    }
    cells::in_order(stores());
    cells_anew::behind();
}

/// At the stop, passes idle (C's rc_fs_unload_all): every extra store unloaded, its entries out of the list.
pub fn unload_all() {
    for i in 1..STANDINS {
        unload(i);
    }
}

/// The stop's end of the field stores (C's rc_fs_stop): unloaded, or left to X4's teardown once the world went
/// (counted: abandoned); the switches off.
pub fn stop() {
    if !world_gone() {
        unload_all();
    } else {
        STATE.fs_abandoned.fetch_add(1, Ordering::SeqCst);
    }
    STATE.field_stores.set(0);
    STATE.fs_reader.set(0);
}
