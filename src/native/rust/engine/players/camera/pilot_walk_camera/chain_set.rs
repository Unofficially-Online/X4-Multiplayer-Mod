//! The scope's entry: a walking slot's camera without slot 1's chain, a seated slot's without the head link.
use x4::data::{camera, camera_movement_controller as link};
use x4::{Address, Ordering, image};

use super::c_api;
use super::state::{EFFECTS_OFF, JOLTS, OWN_PUT, STATE};
use super::types::Chain;
use super::{chain_read, own_shake};

/// The 9.00 RVA of an unknown link's vtable for the status, 0 when NULL or below the image (C's
/// `other && image && other >= image ? X4R(other) : 0`).
fn image_rva_of(vtable: Address) -> u32 {
    let base = image::base() as usize;
    if !vtable.is_null() && base != 0 && vtable.value() >= base { image::rva900_of(vtable) as u32 } else { 0 }
}

/// `chain_start` with this slot's `own` shakes: on foot (`walk`) they alone move its eye, not where slot 1's camera
/// stands; in the seat X4 asks no chain.
fn own_start(camera: Address, chain: Address, head: Address, own: Address, walk: bool) -> bool {
    let started = chain_start(camera, chain, head, own);
    if started {
        OWN_PUT.set(true);
        super::offset_hold::enter(camera, walk);
    }
    started
}

/// The camera's `chain` starts at `put` in place of `head` until the scope's exit; false when X4 wrote it meanwhile.
fn chain_start(camera: Address, chain: Address, head: Address, put: Address) -> bool {
    if chain.compare_exchange_u64(head.value() as u64, put.value() as u64) != head.value() as u64 {
        return false;
    }
    STATE.camera.set(camera);
    STATE.saved.set(head);
    STATE.put.set(put);
    STATE.open.set(true);
    true
}

/// In pres_enter, with the eye's pose in place: takes slot 1's chain off `camera` (or starts it after the head
/// link) when this slot walks or sits; `slot_walking` reads the slot's flag where C does (pwcam_enter).
pub fn enter(camera: Address, slot_walking: impl FnOnce() -> bool) {
    STATE.open.set(false);
    OWN_PUT.set(false);
    let walk = STATE.on.is_set() && slot_walking() && !c_api::eye_walk_fpc().is_null();
    let seat = !walk && STATE.seat_on.is_set() && c_api::eye_seat_mode() != 0;
    if camera.is_null() || c_api::eye_published() == 0 || !(walk || seat) {
        return;
    }
    let chain = camera.offset(camera::MOVEMENT_CONTROLLER);
    let head = Address::new(chain.load_plain::<usize>());
    let own = if walk || own_shake::seat::may_stand(camera) { own_shake::head() } else { Address::NULL };
    if head.is_null() {
        if !own.is_null() {
            own_start(camera, chain, head, own, walk);
        }
        return; // nothing to take off
    }
    let (shake, longer) = match chain_read::seated_chain(head) {
        Chain::Seated { shake, jolt, longer } => {
            JOLTS.fetch_add(i64::from(jolt), Ordering::SeqCst);
            (shake, longer)
        }
        Chain::Other { vtable, behind_effects } => {
            STATE.other.fetch_add(1, Ordering::SeqCst);
            STATE.other_vtable.set(image_rva_of(vtable));
            // The other link (slot 1's zoom, a cutscene) stays as before; slot 1's shakes in front of it do not.
            if behind_effects.is_some_and(|put| chain_start(camera, chain, head, put)) {
                EFFECTS_OFF.fetch_add(1, Ordering::SeqCst);
            }
            return;
        }
    };
    // A shake or a long chain on a seated chain: the whole chain off.
    let whole = shake || longer;
    let at = if seat && !whole { chain_read::head_at(head) } else { 0 };
    if at < 0 && own.is_null() {
        return; // seated without a head link or a shake: no head movement to keep off the UI
    }
    let mut put = Address::new(0);
    if seat && !whole && at == 0 {
        // The head first: the chain from its next link.
        match head.offset(link::proposed::NEXT).read::<usize>() {
            Some(next) => put = Address::new(next),
            None => return,
        }
    }
    if !own.is_null() {
        if !own_start(camera, chain, head, own, walk) {
            return;
        }
    } else if !chain_start(camera, chain, head, put) {
        return;
    } else if put.is_null() {
        super::offset_hold::enter(camera, false);
    }
    let counter = if longer {
        &STATE.long
    } else if !seat {
        &STATE.scopes
    } else if shake {
        &STATE.seat_shake
    } else if at != 0 {
        &STATE.seat_whole
    } else {
        &STATE.seat_scopes
    };
    counter.fetch_add(1, Ordering::SeqCst);
}
