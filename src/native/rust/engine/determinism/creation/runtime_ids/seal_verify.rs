//! The seal (first live frame, main thread, the identities complete): the saved map and the load-created
//! identities folded, the counters taken, and in set mode the free list walked.
use x4::{Address, Ordering};

use super::c_api;
use super::lists_apply::fail;
use super::map_read::{self, next_of};
use super::state::STATE;
use super::types::{BUCKETS, GENERATION_SHIFT, MODE_SET, ROUTE_COUNT};

/// The golden ratio's 64 bits: the fold's multiplier.
const FOLD_MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;
/// A saved ID's bucket: saved >> BUCKET_SHIFT.
const BUCKET_SHIFT: u32 = 15;

/// The saved map and the load-created identities, order-independent (C's rid_map_fold).
pub fn map_fold() {
    STATE.load_sum.set(0);
    STATE.map_sum.set(0);
    STATE.map_min.set(u64::MAX);
    STATE.map_max.set(0);
    STATE.load_count.set(0);
    STATE.map_generations.set(0);
    STATE.map_count.set(0);
    STATE.buckets.set([0; BUCKETS]);
    let capacity = c_api::world_identity_capacity();
    let mut i = 0;
    while c_api::world_identities_present() != 0 && i < capacity {
        let runtime = c_api::world_identity_runtime(i);
        let saved = c_api::world_identity_saved(i);
        i += 1;
        if runtime == 0 {
            continue;
        }
        let h = c_api::lockstep_mix(saved.wrapping_mul(FOLD_MULTIPLIER) ^ runtime);
        STATE.map_sum.set(STATE.map_sum.get().wrapping_add(h));
        STATE.map_count.set(STATE.map_count.get().wrapping_add(1));
        let bucket = ((saved >> BUCKET_SHIFT) % BUCKETS as u64) as usize;
        STATE.buckets.set_at(bucket, STATE.buckets.at(bucket).wrapping_add(h as u32));
        if runtime < STATE.map_min.get() {
            STATE.map_min.set(runtime);
        }
        if runtime > STATE.map_max.get() {
            STATE.map_max.set(runtime);
        }
        if runtime >> GENERATION_SHIFT != 0 {
            STATE.map_generations.set(STATE.map_generations.get().wrapping_add(1));
        }
    }
    let mut i = 0;
    while c_api::created_live_present() != 0 && i < c_api::created_live_count() {
        let mix =
            c_api::created_live_created(i).wrapping_mul(FOLD_MULTIPLIER) ^ c_api::created_live_runtime(i);
        STATE.load_sum.set(STATE.load_sum.get().wrapping_add(c_api::lockstep_mix(mix)));
        STATE.load_count.set(STATE.load_count.get().wrapping_add(1));
        i += 1;
    }
}

/// The list holds no slot below the agreed one and as many slots as the map says (C's rid_walk).
pub fn walk(map: Address) -> bool {
    let c = map_read::counts(map);
    let mut at = c.head;
    let mut seen = 0u32;
    STATE.below_base.set(0);
    while at != 0 && seen <= c.free {
        let Some(p) = map_read::slot(map, at) else {
            return fail(c"walk_slot");
        };
        if at < STATE.base.get() {
            STATE.below_base.set(STATE.below_base.get().wrapping_add(1));
        }
        at = next_of(p.load_plain::<u64>());
        seen += 1;
    }
    if seen != c.free {
        return fail(c"walk_count");
    }
    if STATE.below_base.get() != 0 { fail(c"below_base") } else { true }
}

/// The counters and the local lists now, under X4's map lock (the seal's and the boundary's reading).
pub fn take_counts(map: Address) {
    STATE.now.set(map_read::counts(map));
    STATE.next_id.set(map_read::next(map));
    for i in 0..ROUTE_COUNT {
        STATE.local_now[i].copy_from(&STATE.local[i]);
    }
}

/// The first live frame: false stops the gate (C's rid_seal).
pub fn seal() -> bool {
    if STATE.mode.get() == 0 {
        return true;
    }
    map_fold();
    let mut ok = STATE.failures.load(Ordering::SeqCst) == 0;
    let map = map_read::map();
    if !map.is_null() {
        map_read::lock(map).plain(|| {
            take_counts(map);
            if STATE.mode.get() == MODE_SET && ok {
                ok = walk(map);
            }
            if STATE.mode.get() == MODE_SET {
                super::usage::seal(STATE.now.get().head);
                let head = STATE.now.get().head;
                if super::c_api::recycle_on() == 0 || head > STATE.high.get() {
                    STATE.high.set(head);
                }
            }
        });
    } else {
        ok = fail(c"map");
    }
    if ok {
        super::map_again::spares_free();
    }
    STATE.sealed.set(1);
    ok
}
