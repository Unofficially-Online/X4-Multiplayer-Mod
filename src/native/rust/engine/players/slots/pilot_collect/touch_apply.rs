//! The touch wrappers (pkup_touch): X4's slot 539 handler of a thing runs in the scope of the slot whose ship
//! touched it, and as it came otherwise; the deployables' touches are counted by X4's own tests that fail.
use x4::{Address, Ordering, image};

use super::c_api;
use super::state::STATE;
use super::types::{KIND_LEARN, KIND_TOWER, TouchFn, TouchRest};
use super::{take_check, toucher_find};

/// The handler a touch of `kind` runs: the tests' stand-in, else X4's own at the kind's target.
fn handler(kind: u32) -> TouchFn {
    if let Some(test) = STATE.tests.touch.get() {
        return test;
    }
    image::address_in(c_api::image_base(), c_api::kind_target(kind))
        .as_c_fn::<TouchFn>()
        .expect("pkup_kinds target")
}

/// Open slot k's scope (the tests' stand-in or pilot_slots'); its answer.
fn scope_enter(k: u32) -> bool {
    match STATE.tests.enter.get() {
        Some(test) => test(k) != 0,
        None => c_api::slot_enter(k) != 0,
    }
}

/// Close slot k's scope (pilot_slots' answer is not asked).
fn scope_leave(k: u32) {
    match STATE.tests.leave.get() {
        Some(test) => test(k),
        None => {
            let _ = c_api::slot_leave(k);
        }
    }
}

/// Slot k's company becomes the player's for a touch of `kind` in its scope: X4 gives a blueprint to a ship of the player's
/// company only. False: it need not (one company for all), or it is no such kind; nothing is to be closed then.
fn company_enter(kind: u32, k: u32) -> bool {
    kind == KIND_LEARN && STATE.tests.enter.get().is_none() && c_api::company_enter(k) != 0
}

/// A deployable's touch is diagnosed: X4's handler, the module on, the thing touched itself, outside every scope.
fn diagnosed(kind: u32, object: Address, other: Address, toucher: Address) -> bool {
    kind < KIND_TOWER
        && STATE.tests.touch.get().is_none()
        && c_api::on()
        && object == other
        && !toucher.is_null()
        && c_api::scope_slot() == 0
}

/// Count a diagnosed touch under the mask of X4's tests that fail (row 0 player 1's ship, row 1 a slot's).
fn note_fails(row: usize, object: Address, toucher: Address, player: Address) {
    let mask = take_check::fails(object, toucher, player) & 7;
    STATE.counts.diag[row][mask as usize].fetch_add(1, Ordering::SeqCst);
}

/// A touch of `kind`: X4's handler, in slot k's scope when slot k's ship is the toucher.
pub fn touch(kind: u32, object: Address, other: Address, time: f64, toucher: Address, rest: TouchRest) {
    let original = handler(kind);
    let k = toucher_find::slot_of(kind, object, other, toucher);
    let diag = diagnosed(kind, object, other, toucher);
    let mut entered = false;
    if k != 0 {
        entered = scope_enter(k);
        if entered {
            STATE.counts.scoped[kind as usize].fetch_add(1, Ordering::SeqCst);
        } else {
            STATE.counts.refused.fetch_add(1, Ordering::SeqCst);
        }
        if entered && diag {
            note_fails(1, object, toucher, c_api::slot_player(k));
        }
    } else if diag {
        let player1 = c_api::player1();
        if !player1.is_null() && c_api::occupied_set() && c_api::occupied_of(player1) == toucher {
            note_fails(0, object, toucher, player1);
        }
    }
    let has_company = entered && company_enter(kind, k);
    let [a5, a6, a7, a8, a9, a10, a11, a12] = rest.0;
    original(
        object.as_c().cast(),
        other.as_c().cast(),
        time,
        toucher.as_c().cast(),
        a5,
        a6,
        a7,
        a8,
        a9,
        a10,
        a11,
        a12,
    );
    if has_company {
        c_api::company_leave(k);
    }
    if entered {
        scope_leave(k);
    }
}
