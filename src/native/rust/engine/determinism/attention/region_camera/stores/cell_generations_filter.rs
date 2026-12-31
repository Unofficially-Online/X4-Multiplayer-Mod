//! The stub of the store pass's cell generation (C's rc_fs_generate, stub 64 at 0xeeb350: X4's 0xee7290(entry,
//! &centre, &list, sector, &regions, size, flag)). quiet_cells answers first where it may: an entry X4's call would
//! leave as it is is not given to X4 ('skip'; 'check': given and compared). A cell without a zone that another
//! store owns in the pass's table is skipped (answer 0); a cell this store's call gave a zone is claimed for it.
//! What X4 has just filled a cell with is shown to `perf/sector_owner/spun` (record_times_apply).
//! Region thread; plain loads of X4's entry, as C.
use x4::c::Opaque;
use x4::data::{region_cell, region_entry};
use x4::{Address, Ordering};

use super::super::c_api::{call_target, quiet_generate, quiet_skip, stub_count};
use super::super::state::{FsGenerateFn, STATE};
use super::super::types::FS_GENERATE_CALL;
use super::record_times_apply::filled;
use super::region_readers_apply::reader_yield;
use super::store_cells_count::{owner, slot};
use crate::perf::sector_owner::cell_rows;

/// X4's generation call's arguments after the entry (the pointers as X4 passed them, the size, the flag).
pub struct Generation {
    /// &centre.
    pub centre: Opaque,
    /// &list.
    pub list: Opaque,
    /// The sector.
    pub sector: Opaque,
    /// &regions.
    pub regions: Opaque,
    /// The store level's size.
    pub size: u32,
    /// X4's flag.
    pub flag: u8,
}

/// X4's call (the test's stand-in first) on `entry` with `g`.
fn generate_x4(native: FsGenerateFn, entry: Opaque, g: &Generation) -> u64 {
    native(entry, g.centre, g.list, g.sector, g.regions, g.size, g.flag)
}

/// quiet_cells' answer for `entry` into `r` (1: answered, X4 not called), the pass's reader registration given.
fn quiet_answer(native: FsGenerateFn, entry: Opaque, g: &Generation, r: &mut u64) -> bool {
    let reader = STATE.fs_reader_held.get();
    quiet_generate(Some(native), reader, entry, g.centre, g.list, g.sector, g.regions, g.size, g.flag, r) != 0
}

/// The entry's zone is set (a volatile read: the cell has content).
fn has_zone(entry: Address) -> bool {
    !entry.offset(region_entry::proposed::ZONE).load_plain::<Address>().is_null()
}

/// The stub (C's rc_fs_generate): counted; the readers' yield; X4's answer, or 0 for a cell another store owns.
pub fn generate(entry: Opaque, g: &Generation) -> u64 {
    stub_count(FS_GENERATE_CALL);
    cell_rows::begins();
    reader_yield();
    let native: FsGenerateFn = STATE
        .fs_generate_test
        .get()
        .unwrap_or_else(|| call_target(FS_GENERATE_CALL).as_c_fn().expect("rc_calls[RC_FS_GENERATE_CALL]"));
    if STATE.field_stores.get() == 0 || STATE.fs_cells.get().is_null() || entry.is_null() {
        return generate_x4(native, entry, g);
    }
    let e = Address::new(entry.value());
    let holder = STATE.fs_cluster_id.get();
    let mut r = 0u64;
    let quiet = quiet_skip() != 0 && quiet_answer(native, entry, g, &mut r);
    if quiet && e.offset(region_cell::proposed::FIELD_COUNT).load_plain::<u64>() == 0 {
        return 0;
    }
    if !has_zone(e) {
        let c = slot(holder, g.size, e, false);
        if !c.is_null() {
            let o = owner(c).load_plain::<i32>();
            if o >= 0 && o != STATE.fs_current.get() {
                STATE.fs_skips.fetch_add(1, Ordering::SeqCst);
                return 0;
            }
        }
    }
    // C reads quiet_cells' mode again here (Lua may have changed it).
    if !quiet && (quiet_skip() != 0 || !quiet_answer(native, entry, g, &mut r)) {
        r = generate_x4(native, entry, g);
    }
    if has_zone(e) {
        if !quiet {
            filled(e);
        }
        let c = slot(holder, g.size, e, true);
        if !c.is_null() && owner(c).load_plain::<i32>() < 0 {
            owner(c).store_plain(STATE.fs_current.get());
        }
    }
    r
}
