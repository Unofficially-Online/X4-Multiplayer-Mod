//! Scope entry (pilot_present's pres_enter, frame thread): the canonical player's controller wears the vtable copy
//! (live) and both view banks' published pose entries point to our blocks (published), or neither.
use x4::{Address, Ordering};

use super::c_api::{self, Slot};
use super::pose_compose::{apply, identity};
use super::state::STATE;
use super::types::{MOVEMENT, Pose, VIEW_BLOCK};

/// The pose a bank's published entry holds now: X4's block, or the identity for NULL (C's memcpy).
pub(super) fn published_pose(published: Address) -> Pose {
    if published.is_null() { identity() } else { published.load_plain::<Pose>() }
}

/// Our block for `bank`: a walking slot's own pose at X4's time now, else the published pose with D applied.
fn block_fill(bank: u32, pose: &Pose) {
    let walker = STATE.walk_fpc.get();
    let mut now = 0.0f64;
    if !walker.is_null() && c_api::time_now(&mut now) {
        c_api::fpc_pose_into_block(walker, bank, now);
    } else {
        STATE.block.set_at(bank as usize, apply(pose));
    }
}

/// Whether this scope presents this tick's pose: on, the copy built, a bank, the same ship and room. Slot 1's room is
/// asked only for D, which is made of both seats: slot k's own seat is the same wherever slot 1 went in this tick.
pub(super) fn scope_matches_parts(bank: u32, ship: Address, at: Address, room1: Address) -> bool {
    let key = STATE.key.get();
    if !STATE.on.is_set() || !STATE.vt_ready.is_set() || bank > 1 || key[2] != ship {
        return false;
    }
    let walker = STATE.walk_fpc.get();
    if !walker.is_null() {
        if c_api::walking_fpc() != walker {
            STATE.walk_stale.fetch_add(1, Ordering::SeqCst);
            return false;
        }
        if key[1] != room1 || key[3] != at {
            STATE.walk_rooms.fetch_add(1, Ordering::SeqCst);
        }
        return true;
    }
    (STATE.seat_mode.is_set() || key[1] == room1) && key[3] == at
}

/// Enter `pilot_eye` for a single published `bank` using pre-captured `(ship, at, room1)` addresses.
pub fn enter_parts(p1: Address, view: Address, bank: u32, ship: Address, at: Address, room1: Address) {
    STATE.live.set(false);
    STATE.published.set(false);
    if !scope_matches_parts(bank, ship, at, room1) {
        return;
    }
    controller_swap(p1);
    // Both poses or neither: the camera (live) and the HUD's anchor (published) must agree.
    if !STATE.live.is_set() {
        return;
    }
    let at_block = view.offset(VIEW_BLOCK);
    let published = at_block.load_plain::<Address>();
    block_fill(bank, &published_pose(published));
    STATE.block_at.set(at_block);
    STATE.block_saved.set(published);
    STATE.bank.set(bank);
    at_block.store_plain(c_api::block_address(bank));
    STATE.published.set(true);
    STATE.scopes.fetch_add(1, Ordering::SeqCst);
}

/// The canonical player's controller takes the copy when it wears the stock vtable; another class is counted
/// (the middle of peye_enter).
fn controller_swap(p1: Address) {
    let Some(ctl) = p1.offset(MOVEMENT).read::<Address>().filter(|ctl| !ctl.is_null()) else {
        return;
    };
    let Some(vt) = ctl.read::<Address>() else {
        return;
    };
    let copy = c_api::vt_copy();
    if vt == c_api::stock() {
        STATE.ctl.set(ctl);
        let before = ctl.compare_exchange_u64(vt.value() as u64, copy.value() as u64);
        if before == vt.value() as u64 {
            STATE.live.set(true);
        }
    } else if vt != copy {
        STATE.other.fetch_add(1, Ordering::SeqCst);
        STATE.other_vtable.set(c_api::rva_of(vt));
    }
}

/// In pres_enter, after the identity: both poses of the canonical player p1 (view = its cache entry of this bank;
/// a walker's own pose in its room now, none for a walker that stopped since the update) (peye_enter).
pub fn enter(p1: Address, view: Address, bank: u32, s: Slot, room1: Address) {
    enter_parts(p1, view, bank, s.ship(), s.at(), room1);
}

/// In pres_enter, right after `enter`: the published pose of the OTHER view bank, which the frame thread's readers
/// use between two swaps (the HUD's camera rotation); its pointer goes back at the exit (peye_enter_main).
pub fn enter_main(view: Address, bank: u32) {
    STATE.main_published.set(false);
    if crate::perf::pres_hooks::active_for_client2()
        || !STATE.published.is_set()
        || view.is_null()
        || bank > 1
        || bank == STATE.bank.get()
    {
        return;
    }
    let at = view.offset(VIEW_BLOCK);
    let published = at.load_plain::<Address>();
    block_fill(bank, &published_pose(published));
    STATE.main_at.set(at);
    STATE.main_saved.set(published);
    STATE.main_bank.set(bank);
    at.store_plain(c_api::block_address(bank));
    STATE.main_published.set(true);
    STATE.main_scopes.fetch_add(1, Ordering::SeqCst);
}
