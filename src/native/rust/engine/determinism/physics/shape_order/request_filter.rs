//! The builder's file lookups in 'sync': a missing file is loaded through the engine's own synchronous load, with
//! a bounded wait, before the original runs; the original then finds it and builds in place (C:
//! sorder_sync_frame, sorder_request_with, sorder_native_loader).
use x4::Address;
use x4::Ordering;
use x4::data::asset_handle::global::INVALID_TYPE;
use x4::data::asset_handle::proposed::global::INVALID_INDEX;
use x4::data::asset_key::global::NULL_TYPE;
use x4::data::asset_key::proposed::global::NULL_INDEX;
use x4::data::asset_manager::proposed::LOADING;
use x4::data::collision_description::proposed::ALTERNATE_KEY;
use x4::image::address;
use x4::os::{performance_counter, performance_frequency};
use x4::sync::X4Lock;
use x4::thread::{WAIT_SIGNALLED, WAIT_TIMED_OUT};

use super::c_api::{self, Loader, created, queue_load};
use super::file_count::count_file;
use super::file_find::{cached, entry};
use super::state::STATE;
use super::types::{BOOT_ADMITTED, BOOT_FRAMES, KEY_INDEX_MASK, MICROS, SYNC, WAIT_FAILED};
use super::{fail, ready};

/// A synchronous load may run now: admitted frames, and the snapshot's boot frames once X4's own loading is over;
/// while the asset manager's loading flag is set X4 loads synchronously itself (counted) (C's sorder_sync_frame).
pub fn sync_frame(loader: Option<&Loader>) -> bool {
    if !ready() {
        return false;
    }
    let phase = c_api::boot_phase();
    if phase == BOOT_ADMITTED {
        return true;
    }
    if c_api::boot_mode() == 0 || phase != BOOT_FRAMES {
        return false;
    }
    let loader = loader.expect("sorder_loader");
    if loader.manager.is_null() {
        return false;
    }
    let Some(loading) = created::<u8>(loader.manager.offset(LOADING)) else {
        return false; // the original's own path
    };
    if loading != 0 {
        STATE.counts.boot_native.bump();
        return false;
    }
    true
}

/// A key's type byte and its index word.
fn split(key: u64) -> (u8, u32) {
    ((key >> 32) as u8, key as u32)
}

/// The key `(mark, low)` is the key of `(gen, index)` (type byte equal, 24-bit index equal).
fn same_key(mark: u8, low: u32, type_id: u8, index: u32) -> bool {
    mark == type_id && (low ^ index) & KEY_INDEX_MASK == 0
}

/// Before the builder's original lookup of the key at `desc + key_at` in the cache map `map`: in 'sync' frames a
/// missing file is loaded now (downgraded to async 'place' when strictly solo under `satt_mode == 2`); the caller
/// then runs the original (C's sorder_request_with).
pub fn load_missing(
    loader: Option<&Loader>,
    cache: Address,
    desc: Address,
    key_at: usize,
    map: usize,
    timeout_ms: u32,
) {
    if super::active_mode() != SYNC || cache.is_null() || desc.is_null() || !sync_frame(loader) {
        return;
    }
    let Some(mut key) = read_key(desc, key_at) else {
        fail(c"request");
        return;
    };
    STATE.counts.requests.bump();
    let (null_gen, null_index, skip_gen, skip_index) = key.1;
    let (mut mark, mut low) = split(key.0);
    if same_key(mark, low, null_gen, null_index) {
        // the original's second key, which it loads itself
        let Some(alternate) = created::<u64>(desc.offset(ALTERNATE_KEY)) else {
            fail(c"request");
            return;
        };
        key.0 = alternate;
        (mark, low) = split(alternate);
        STATE.counts.alt_keys.bump();
    }
    if same_key(mark, low, skip_gen, skip_index) {
        STATE.counts.passed.bump();
        return;
    }
    load_key(loader, cache, map, key.0, timeout_ms);
}

/// The description's key and the null and invalid keys' type bytes and index words; None when any is unreadable.
fn read_key(desc: Address, key_at: usize) -> Option<(u64, (u8, u32, u8, u32))> {
    let key = created::<u64>(desc.offset(key_at))?;
    let null_gen = created::<u8>(address(NULL_TYPE.rva))?;
    let null_index = created::<u32>(address(NULL_INDEX.rva))?;
    let skip_gen = created::<u8>(address(INVALID_TYPE.rva))?;
    let skip_index = created::<u32>(address(INVALID_INDEX.rva))?;
    Some((key, (null_gen, null_index, skip_gen, skip_index)))
}

/// The key looked up: cached (counted), rejected, resident, or loaded through the engine's synchronous load.
fn load_key(loader: Option<&Loader>, cache: Address, map: usize, key: u64, timeout_ms: u32) {
    let found = cached(cache, map, key);
    if found < 0 {
        fail(c"cache");
        return;
    }
    if found != 0 {
        STATE.counts.cached_hits.bump();
        count_file(cache, map, key, false);
        return;
    }
    let loader = loader.expect("sorder_loader");
    let at = if loader.manager.is_null() { None } else { entry(Some(loader), key) };
    let Some(at) = at else {
        STATE.counts.invalid.bump(); // the original's own path (it logs the key)
        return;
    };
    let Some(asset) = created::<usize>(at) else {
        fail(c"asset_entry");
        return;
    };
    if asset != 0 {
        STATE.counts.resident.bump(); // loaded, not in the cache: nothing to wait for
        return;
    }
    let start = performance_counter();
    let frequency = performance_frequency();
    if let Some(direct) = loader.direct {
        c_api::direct_load(loader, direct, key);
        STATE.counts.direct.bump();
    } else {
        let Some(done) = loader.done.filter(|_| !loader.lock.is_null()) else {
            fail(c"loader");
            return;
        };
        let waited = X4Lock::at(loader.lock).plain(|| {
            let mut waited = WAIT_FAILED;
            STATE.hang.waiting.swap(key as i64, Ordering::SeqCst); // the step watch names it (hang text)
            if queue_load(loader, key) != 0 {
                waited = done.wait(timeout_ms);
            }
            STATE.hang.waiting.swap(0, Ordering::SeqCst);
            waited
        });
        if waited != WAIT_SIGNALLED {
            fail(if waited == WAIT_TIMED_OUT { c"sync_timeout" } else { c"sync_queue" });
            return;
        }
    }
    let now = performance_counter();
    let us = if frequency != 0 { ((now - start) * MICROS / frequency) as u64 } else { 0 };
    count_load(cache, map, key, us);
}

/// A finished synchronous load: its time counted, the file looked up again and counted.
fn count_load(cache: Address, map: usize, key: u64, us: u64) {
    let counts = &STATE.counts;
    counts.load_us.set(counts.load_us.get().wrapping_add(us));
    if us > counts.load_max_us.get() {
        counts.load_max_us.set(us);
    }
    let found = cached(cache, map, key);
    if found < 0 {
        fail(c"cache");
    } else if found != 0 {
        counts.loads.bump();
        if c_api::boot_phase() != BOOT_ADMITTED {
            counts.boot_loads.bump();
        }
        count_file(cache, map, key, true);
    } else {
        counts.unloaded.bump();
    }
}
