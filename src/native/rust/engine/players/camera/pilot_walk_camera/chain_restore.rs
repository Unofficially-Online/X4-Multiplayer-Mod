//! The scope's exit: slot 1's chain back where X4 keeps it, then the finished shakes aged out as X4's render would.
use x4::data::{camera, camera_movement_controller as link};
use x4::guard::{self, Filter};
use x4::{Address, Ordering};

use super::c_api;
use super::own_shake;
use super::state::{OWN_PUT, STATE, TRANSLATION_VTABLE};
use super::types::{AGE_LINKS_BOUND, known};

/// Windows' EXCEPTION_ACCESS_VIOLATION: what C's call through a NULL vtable entry raises inside the ageing's guard.
const ACCESS_VIOLATION: u32 = 0xc000_0005;
/// An access violation's first parameter for an instruction fetch (a call through NULL).
const EXECUTE_FAULT: usize = 8;

/// The scope ends: X4's chain back on its camera; the camera, None when X4 wrote its chain meanwhile (counted lost).
fn put_back() -> Option<Address> {
    STATE.open.set(false);
    super::offset_hold::leave();
    let camera = STATE.camera.get();
    let chain = camera.offset(camera::MOVEMENT_CONTROLLER);
    let put = STATE.put.get().value() as u64;
    let saved = STATE.saved.get().value() as u64;
    let found = chain.compare_exchange_u64(put, saved);
    if found == put || OWN_PUT.is_set() && own_off(chain, found, put, saved) {
        return Some(camera);
    }
    STATE.lost.fetch_add(1, Ordering::SeqCst);
    None
}

/// This slot's own links, from `put` on, may not stay on X4's camera, which would free them: a link X4 hung in front
/// of them meanwhile (a hit near slot 1, from the step) gets slot 1's chain behind it, true. Else X4 took one of ours
/// off: slot 1's chain goes back all the same, and ours are left to themselves.
fn own_off(chain: Address, found: u64, put: u64, saved: u64) -> bool {
    let mut link = Address::new(found as usize);
    let mut n = 0;
    while !link.is_null() && n < AGE_LINKS_BOUND {
        let next = link.offset(link::proposed::NEXT);
        if next.compare_exchange_u64(put, saved) == put {
            return true;
        }
        link = next.load_plain();
        n += 1;
    }
    chain.compare_exchange_u64(found, saved);
    own_shake::forget();
    false
}

/// CAS-restore the camera chain without running frame-thread shake ageing (safe for helper scopes).
pub fn leave_without_age() {
    if STATE.open.is_set() {
        put_back();
    }
}

/// In pres_leave: X4's chain back on the scope's camera unless X4 wrote it in the scope (then lost and left as
/// X4's), then the ageing (pwcam_leave).
pub fn leave() {
    if STATE.open.is_set()
        && let Some(camera) = put_back()
    {
        STATE.aged.fetch_add(age(camera), Ordering::SeqCst); // the render ran without the chain: its shakes' age now
    }
}

/// What the camera's render does first, for the shaking and hit-translation links: a finished one off
/// through X4's detach; how many. A fault stops the ageing for the session (pwcam_age).
pub(super) fn age(camera: Address) -> i64 {
    let shake_vtable = STATE.vtables.get()[known::SHAKE];
    let trans_vtable = TRANSLATION_VTABLE.get();
    if STATE.detach.get().is_none()
        || STATE.age_stopped.is_set()
        || (shake_vtable.is_null() && trans_vtable.is_null())
    {
        return 0;
    }
    let mut aged = 0;
    let chain = camera.offset(camera::MOVEMENT_CONTROLLER);
    let walked = guard::catch_scope(Filter::AccessViolation, |scope| {
        let mut link = Address::new(scope.read::<usize>(chain));
        let mut n = 0;
        while !link.is_null() && n < AGE_LINKS_BOUND {
            let Some(vtable) = link.read::<usize>() else {
                return;
            };
            let Some(next) = link.offset(link::proposed::NEXT).read::<usize>() else {
                return;
            };
            let vtable = Address::new(vtable);
            let is_effect = (!shake_vtable.is_null() && vtable == shake_vtable)
                || (!trans_vtable.is_null() && vtable == trans_vtable);
            if is_effect && link_finished(scope, vtable, link) {
                // Where the chain holds this link: the camera's word or a link's next.
                let mut at = chain;
                let mut m = 0;
                // C's loop reads the word afresh at each use.
                while scope.read::<usize>(at) != 0
                    && Address::new(scope.read::<usize>(at)) != link
                    && m < AGE_LINKS_BOUND
                {
                    at = Address::new(scope.read::<usize>(at)).offset(link::proposed::NEXT);
                    m += 1;
                }
                if Address::new(scope.read::<usize>(at)) != link {
                    return; // not on the chain any more
                }
                // As the render: the next link where this one was.
                at.store_plain::<usize>(c_api::detach(link).value());
                aged += 1;
                link = Address::new(scope.read::<usize>(at));
                n += 1;
                continue;
            }
            link = Address::new(next);
            n += 1;
        }
    });
    if walked.is_err() {
        STATE.age_stopped.set(true);
        STATE.age_faults.fetch_add(1, Ordering::SeqCst);
    }
    aged
}

/// The link's own answer whether it is over at the frame's time: its vtable's finished slot called on it (a plain
/// load of the entry; a NULL entry raises the access violation C's call through NULL raises).
fn link_finished(scope: &guard::Scope, vtable: Address, link: Address) -> bool {
    let entry = Address::new(scope.read::<usize>(vtable.offset(link::slot::FINISHED.offset())));
    match entry.as_c_fn::<extern "C" fn(Address) -> u8>() {
        Some(finished) => finished(link) != 0,
        None => {
            guard::raise_with(ACCESS_VIOLATION, 0, &[EXECUTE_FAULT, 0]);
            false
        }
    }
}
