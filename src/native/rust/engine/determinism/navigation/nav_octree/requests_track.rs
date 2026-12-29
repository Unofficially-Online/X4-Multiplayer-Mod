//! Observe requests before the cache and invalidations afterwards. Hidden lookups behave like misses.
use x4::Address;
use x4::data::{component, nav_octree_cache};

use super::types::{BUILT, FOUND, HIDDEN, INVALIDATED, Invalidation, MISS, NOCT_INVALS};
use super::{builds_track, c_api as c, lookups_count, records_apply, snapshots_track, visibility_apply};
use crate::determinism::navigation::nav_local_hold;

/// Track a request whenever either the visibility or the snapshot path needs it.
fn enabled() -> bool {
    c::installed() != 0 && c::lock_ready() != 0 && (records_apply::deadline() || c::snapshot() != 0)
}

/// Open both records before passing the request to X4. X4 is not asked for the octree its builder thread is
/// working on, or keeps because X4 refused the build: it would build it once more from nothing.
pub fn request(id: u64, flag: u32, original: impl FnOnce()) {
    let building = enabled()
        && c::locked(|| {
            let building = records_apply::deadline() && {
                records_apply::request(id, flag);
                id != 0 && builds_track::building() == id.wrapping_mul(2) | u64::from(flag & 1)
            };
            if building && c::deferred() != 0 {
                c::add_ask_held();
            }
            snapshots_track::note(id, flag);
            building
        });
    if !building {
        original();
    }
}

/// Keep an invalidation serial for an outstanding build or a record that was discarded.
fn discard(id: u64, site: u32) {
    if !records_apply::bloom_maybe(id) {
        c::add_invalidation();
        return;
    }
    if c::snapshot() != 0 && c::snap_count() != 0 {
        snapshots_track::invalidate(id);
    }
    if !records_apply::deadline() {
        c::add_invalidation();
        return;
    }
    let mut kept = c::held() != 0 && c::held_id() == id;
    builds_track::invalidate(id);
    if c::record_count.get() != 0 {
        for flag in 0..2 {
            let key = id.wrapping_mul(2) | u64::from(flag);
            if let Some(slot) = records_apply::find(key) {
                lookups_count::note(id, site, flag, 0, INVALIDATED);
                c::erase_record(slot);
                kept = true;
            }
        }
    }
    c::add_invalidation();
    if kept {
        let serial = c::advance_serial();
        let index = c::inval_count() as usize % NOCT_INVALS;
        c::entry(&c::invalidations_ring, index).set(Invalidation { id, serial });
        c::add_inval_count();
    }
}

/// The native invalidation has already run. Ignore a failed ID read or an object without an ID.
pub fn invalidated(site: u32, object: Address) {
    if !enabled() || object.is_null() {
        return;
    }
    if let Some(id) = c::count(object.offset(component::RUNTIME_ID.offset))
        && id != 0
    {
        c::locked(|| discard(id, site));
    }
}

/// Count only hidden results or live requests, using the low flag bit for the lookup key. The second answer:
/// this is the finished octree of a live record, which X4 would only build again.
fn hidden(id: u64, site: u32, octree: Address, flag: u32, ask: bool) -> (bool, bool) {
    let hidden = !octree.is_null() && visibility_apply::find(octree).is_some();
    if hidden {
        c::add_hide();
    }
    let record = if id != 0 { records_apply::find(id.wrapping_mul(2) | u64::from(flag)) } else { None };
    if hidden || record.is_some_and(|r| r.get().live()) {
        let result = if hidden {
            HIDDEN
        } else if octree.is_null() {
            MISS
        } else {
            FOUND
        };
        lookups_count::note(id, site, flag, u32::from(ask), result);
    }
    let finished = record.is_some_and(|r| r.get().state == BUILT && r.get().octree == octree);
    (hidden, hidden && finished)
}

/// The ask flag X4 may act on. A missing octree is asked for by the simulation only: what this PC's own HUD, camera or
/// picture asks for would take a place in the list every PC shares, on this PC alone. The display reads what is there.
/// The step of an agreed click runs inside X4's UI move on every PC: its asks are taken away too, on all PCs alike.
pub fn asks(ask: u32) -> u32 {
    let mask = nav_octree_cache::proposed::LOOKUP_ASK_BYTE;
    if ask & mask == 0 || !records_apply::deadline() || !nav_local_hold::own_phase() {
        return ask;
    }
    c::locked(|| c::add_view_ask());
    ask & !mask
}

/// Return a hidden reference and clear the caller's output before asking the cache again. A finished octree is
/// not asked for: every lookup until its due tick would build it again while the requests behind it wait.
pub fn filter(
    site: u32,
    octree: Address,
    object: Address,
    flag: u32,
    ask: u32,
    clear: impl FnOnce(),
    rerequest: impl FnOnce(u64, u32),
) {
    let mut id = 0;
    if !object.is_null() {
        c::read_count(object.offset(component::RUNTIME_ID.offset), &mut id);
    }
    let mask = nav_octree_cache::proposed::LOOKUP_ASK_BYTE;
    let ask = ask & mask != 0;
    let (hidden, finished) = c::locked(|| hidden(id, site, octree, flag & 1, ask));
    if !hidden {
        return;
    }
    octree.decrement_i32();
    clear();
    if ask && id != 0 && !finished {
        c::locked(|| c::add_rerequest());
        request(id, flag & mask, || rerequest(id, flag & mask));
    }
}
