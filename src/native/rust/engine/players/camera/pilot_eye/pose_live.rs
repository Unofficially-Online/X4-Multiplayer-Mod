//! The live pose: X4's own answer, then D, only for the presented controller in the scope (the copied vtable's
//! pose slot; X4 calls it on the frame and render threads).
use x4::{Address, Ordering, os};

use super::c_api;
use super::pose_compose::{apply, compose};
use super::state::{HELPER_CTL, HELPER_TID, STATE};
use super::types::Block;

/// X4's pose call for `this`: ours in the open frame-thread scope for the presented controller, else X4's own
/// unchanged (peye_pose).
pub fn pose(this: Address, out: Address, time: f64, overwrite: u8) {
    if time.is_nan()
        || time < 0.0
        || this != STATE.ctl.get()
        || !STATE.live.is_set()
        || c_api::present_open() == 0
    {
        c_api::fpc_pose_call(this, out, time, overwrite);
        return;
    }
    let mut local = Block([0.0; 16]);
    let walker = STATE.walk_fpc.get();
    if !walker.is_null() {
        c_api::fpc_pose_call(walker, c_api::block_out(&mut local), time, 1); // slot k on foot: its own pose
    } else {
        c_api::fpc_pose_call(this, c_api::block_out(&mut local), time, 1);
        local.0 = apply(&local.0);
    }
    if overwrite != 0 {
        out.store_plain(local.0);
    } else {
        let mine = out.load_plain::<[f32; 16]>();
        out.store_plain(compose(&mine, &local.0));
    }
    STATE.poses.fetch_add(1, Ordering::SeqCst);
}

/// Serve Client 2's live eye pose from the `0xd81ec0` entry hook on the active helper thread (zero vtable swap).
pub fn try_helper_pose(
    original: extern "C" fn(usize, usize, f64, u8),
    this: usize,
    out: usize,
    time: f64,
    overwrite: u8,
) -> bool {
    let helper = HELPER_TID.load(Ordering::Acquire);
    if helper == 0 || helper != os::thread_id() && !crate::perf::pipe_walk::helping() {
        return false;
    }
    if time.is_nan() || time < 0.0 || this == 0 || this != HELPER_CTL.load(Ordering::Acquire) || out == 0 {
        return false;
    }
    let mut local = Block([0.0; 16]);
    let local_out = c_api::block_out(&mut local).value();
    let walker = STATE.walk_fpc.get();
    if !walker.is_null() {
        original(walker.value(), local_out, time, 1);
    } else {
        original(this, local_out, time, 1);
        local.0 = apply(&local.0);
    }
    let out_addr = Address::new(out);
    if overwrite != 0 {
        out_addr.store_plain(local.0);
    } else {
        let mine = out_addr.load_plain::<[f32; 16]>();
        out_addr.store_plain(compose(&mine, &local.0));
    }
    STATE.poses.fetch_add(1, Ordering::SeqCst);
    true
}
