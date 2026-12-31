//! The gate boundary (MoveWorker and passes joined): the ID the next allocation would get, the one thing clients
//! must share, folded into the digest; the rows closed; guidance local's frames and the head's block checked.
use x4::Ordering;

use super::lists_apply::{fail, fail_c};
use super::map_read;
use super::seal_verify::take_counts;
use super::state::STATE;
use super::types::MODE_SET;
use super::{c_api, removes_log, rows_log};

/// One boundary at `tick`: false stops the gate (C's rid_frame).
pub fn frame(tick: u64) -> bool {
    if STATE.mode.get() == 0 {
        return true;
    }
    let map = map_read::map();
    if map.is_null() {
        return fail(c"map");
    }
    map_read::lock(map).plain(|| {
        if STATE.mode.get() == MODE_SET {
            super::usage::close(tick);
            if c_api::recycle_frame(map, tick) == 0 {
                fail_c(c_api::recycle_stage());
            }
            super::level::frame(map, tick);
        }
        take_counts(map);
        let head = STATE.now.get().head;
        if head > STATE.high.get() {
            STATE.high.set(head);
        }
    });
    let digest = c_api::lockstep_mix(c_api::lockstep_mix(STATE.digest.get() ^ tick) ^ STATE.next_id.get());
    STATE.digest.set(digest);
    STATE.frames_done.set(STATE.frames_done.get().wrapping_add(1));
    rows_log::row_close(tick, STATE.next_id.get());
    removes_log::frame(tick.wrapping_add(1));
    if c_api::guidance_frame() == 0 {
        fail_c(c_api::guidance_stage());
    }
    let head = STATE.high.get();
    if STATE.mode.get() == MODE_SET && head != 0 && head > STATE.limit.get() {
        fail(c"ids_exhausted");
    }
    STATE.failures.load(Ordering::SeqCst) == 0
}
