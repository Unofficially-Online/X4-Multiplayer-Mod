//! Pilot eye: client k sees slot k's cockpit from slot k's own seat, or from its own walk.
//!
//! In pilot_present's scope X4's player is slot 1's: its pose is slot 1's seat and head in slot 1's room. In the
//! scope only, the player's live pose and its published poses (both view banks) become slot k's seat or walk, and
//! the HUD's anchor scene rests; every pointer goes back at the scope's exit.
//!
//! Once per tick, outside any scope, `seat_find::update` finds what to present: slot k's seat from X4's seat
//! anchor (stage 'seat'), or slot k's own first-person pose while it walks (stage 'walk'); the D pose (slot k's
//! seat after the inverse of slot 1's) only for the tests. At the scope's entry the canonical player's movement
//! controller gets a copy of its vtable whose pose slot answers that pose (live, `pose_live`), and both view banks'
//! published pose entries point to blocks holding it (`scope_enter`). The HUD's anchor scene publishes the
//! identity, as at rest (`anchor_rest`). At the exit every pointer goes back; one the engine replaced stays
//! (counted lost, `scope_leave`). In that scene hangs a second holder, which X4 lays by player 1's seat: `holder_rest`.
//!
//! Turn on: part of native_gate_pilot_present (on by default); no switch of its own. Presentation only, this
//! client only. Kept C (c_shared.h, both builds): the stock vtable's pointer `peye_fpc_stock` (a `void **`).
//! History: docs/native/history/pilot_eye.md.
mod anchor_rest;
pub mod c_api;
pub mod holder_rest;
pub(in crate::players::camera) mod pose_compose;
mod pose_live;
mod scope_enter;
mod scope_leave;
mod seat_find;
mod state;
mod status_write;
mod types;

use x4::data::component;
use x4::{Address, Ordering, os};

use state::{HELPER_ANCHOR_BLOCK, HELPER_BLOCK, HELPER_CTL, HELPER_TID, STATE, ZERO_PADDED};
use types::{Block, MOVEMENT, Pose, VIEW_BLOCK};

/// Saved single-bank published pose pointers owned by a vtable-free presentation helper scope.
pub(crate) struct HelperEyeGuard {
    /// Address of `p1`'s published `VIEW_CACHE[bank] + VIEW_BLOCK` when swapped, else `Address::NULL`.
    eye_slot: Address,
    /// Original pose block pointer saved from `eye_slot`.
    eye_saved: u64,
    /// Helper pose block pointer written into `eye_slot`.
    eye_written: u64,
    /// Address of `anchor_scene`'s published `VIEW_CACHE[bank] + VIEW_BLOCK` when swapped, else `Address::NULL`.
    anchor_slot: Address,
    /// Original pose block pointer saved from `anchor_slot`.
    anchor_saved: u64,
    /// Helper resting anchor block pointer written into `anchor_slot`.
    anchor_written: u64,
    /// The HUD's inner holders laid to rest in this bank.
    holders: holder_rest::Both,
    /// Whether `HELPER_TID` / `HELPER_CTL` were published and must be cleared on leave.
    active: bool,
}

impl HelperEyeGuard {
    /// Empty inactive guard returned when `pilot_eye` does not match this slot/tick.
    const EMPTY: Self = Self {
        eye_slot: Address::NULL,
        eye_saved: 0,
        eye_written: 0,
        anchor_slot: Address::NULL,
        anchor_saved: 0,
        anchor_written: 0,
        holders: holder_rest::NONE,
        active: false,
    };

    /// Clear `HELPER_TID`/`HELPER_CTL` and CAS-restore the single published bank's eye and anchor blocks.
    pub(crate) fn leave(self) {
        if self.active {
            HELPER_TID.store(0, Ordering::Release);
            HELPER_CTL.store(0, Ordering::Release);
        }
        holder_rest::back(self.holders);
        if !self.anchor_slot.is_null()
            && self.anchor_slot.compare_exchange_u64(self.anchor_written, self.anchor_saved)
                != self.anchor_written
        {
            STATE.lost.fetch_add(1, Ordering::SeqCst);
        }
        if !self.eye_slot.is_null()
            && self.eye_slot.compare_exchange_u64(self.eye_written, self.eye_saved) != self.eye_written
        {
            STATE.lost.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Enter a vtable-free single-bank helper-thread `pilot_eye` scope (never mutates `p1->movement_controller`).
pub(crate) fn helper_enter(
    p1: Address,
    bank: u32,
    ship: Address,
    at: Address,
    room1: Address,
    camera: Address,
) -> HelperEyeGuard {
    if p1.is_null() || bank > 1 || !scope_enter::scope_matches_parts(bank, ship, at, room1) {
        return HelperEyeGuard::EMPTY;
    }
    let Some(ctl) = p1.offset(MOVEMENT).read::<Address>().filter(|c| !c.is_null()) else {
        return HelperEyeGuard::EMPTY;
    };
    let Some(vt) = ctl.read::<Address>() else {
        return HelperEyeGuard::EMPTY;
    };
    if vt != c_api::stock() {
        return HelperEyeGuard::EMPTY;
    }
    let bank_off = bank as usize * component::VIEW_CACHE_STRIDE;
    let eye_slot = p1.offset(component::VIEW_CACHE + bank_off + VIEW_BLOCK);
    let Some(eye_saved) = eye_slot.read::<u64>() else {
        return HelperEyeGuard::EMPTY;
    };
    let pose = scope_enter::published_pose(Address::new(eye_saved as usize));
    let walker = STATE.walk_fpc.get();
    let mut now = 0.0f64;
    let helper_block_addr = Address::new(HELPER_BLOCK.as_ptr() as usize);
    let mut padded_eye = ZERO_PADDED;
    if !walker.is_null() && c_api::time_now(&mut now) {
        let mut local = Block([0.0; 16]);
        c_api::fpc_pose_call(walker, c_api::block_out(&mut local), now, 1);
        padded_eye.0[..16].copy_from_slice(&local.0);
    } else {
        padded_eye.0[..16].copy_from_slice(&pose_compose::apply(&pose));
    }
    HELPER_BLOCK.set(padded_eye);
    let eye_written = helper_block_addr.value() as u64;
    if eye_slot.compare_exchange_u64(eye_saved, eye_written) != eye_saved {
        return HelperEyeGuard::EMPTY;
    }
    let mut guard = HelperEyeGuard {
        eye_slot,
        eye_saved,
        eye_written,
        anchor_slot: Address::NULL,
        anchor_saved: 0,
        anchor_written: 0,
        holders: holder_rest::NONE,
        active: true,
    };
    let held = STATE.seat_mode.is_set() || !walker.is_null();
    if held
        && !camera.is_null()
        && let Some(scene) = anchor_rest::scene_of(p1, camera)
    {
        guard.holders = holder_rest::rest(scene, camera, bank, &holder_rest::HELPER_BLOCKS).0;
        let anchor_slot = scene.offset(component::VIEW_CACHE + bank_off + VIEW_BLOCK);
        if let Some(anchor_saved) = anchor_slot.read::<u64>()
            && anchor_saved != 0
            && let Some(anchor_pose) = Address::new(anchor_saved as usize).read::<Pose>()
        {
            let mut rest = anchor_rest::rest_of(camera);
            for i in 0..4 {
                rest[4 * i + 3] = anchor_pose[4 * i + 3];
            }
            let mut padded_anchor = ZERO_PADDED;
            padded_anchor.0[..16].copy_from_slice(&rest);
            HELPER_ANCHOR_BLOCK.set(padded_anchor);
            let anchor_written = HELPER_ANCHOR_BLOCK.as_ptr() as usize as u64;
            if anchor_slot.compare_exchange_u64(anchor_saved, anchor_written) == anchor_saved {
                guard.anchor_slot = anchor_slot;
                guard.anchor_saved = anchor_saved;
                guard.anchor_written = anchor_written;
                STATE.anchor_scopes.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    HELPER_CTL.store(ctl.value(), Ordering::Release);
    HELPER_TID.store(os::thread_id(), Ordering::Release);
    STATE.scopes.fetch_add(1, Ordering::SeqCst);
    guard
}

/// Dispatch the `0xd81ec0` `FirstPersonController::GetPose` entry hook for the active Client-2 helper thread.
pub(crate) fn try_helper_pose(
    original: extern "C" fn(usize, usize, f64, u8),
    this: usize,
    out: usize,
    time: f64,
    overwrite: u8,
) -> bool {
    pose_live::try_helper_pose(original, this, out, time, overwrite)
}
