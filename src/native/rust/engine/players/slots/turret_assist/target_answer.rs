//! The rule at X4's mode-13 call (any thread the ship's update runs on): X4's answer, or slot k's soft target for
//! a turret of the ship slot k's player is seated in.
use x4::c::{Opaque, Word};
use x4::data::{component, player};
use x4::{Address, registry};

use super::c_api;
use super::state::{STATE, count};
use super::types::{DEPTH, SLOTS_U32};

/// The object with this runtime ID: a test's lookup, else X4's find in the map; NULL for 0 or none (tast_find).
fn find(id: u64) -> Opaque {
    if let Some(test) = STATE.find_test.get() {
        return if id != 0 { test(id) } else { Opaque::NULL };
    }
    if id == 0 {
        return Opaque::NULL;
    }
    match registry::map() {
        Some(map) => c_api::registry_find(map, id, registry::FIND_MODE_COMPONENT),
        None => Opaque::NULL,
    }
}

/// The slot 2..N whose seat's ship holds the turret (itself or up to DEPTH parents up), 0 none (tast_slot_of).
fn slot_of(turret: Address) -> u32 {
    if turret.is_null() {
        return 0;
    }
    let Some(mut p) = turret.offset(component::PARENT.offset).read::<Address>() else {
        return 0;
    };
    let mut depth = 1;
    while !p.is_null() && depth <= DEPTH {
        let seated = (2..=SLOTS_U32).find(|&k| {
            !c_api::slot_player(k).is_null()
                && c_api::slot_seated(k) != 0
                && c_api::slot_ship(k) == p
                && c_api::ship_given(k, p) == 0
        });
        if let Some(k) = seated {
            return k;
        }
        match p.offset(component::PARENT.offset).read::<Address>() {
            Some(up) if up != p => p = up,
            _ => break,
        }
        depth += 1;
    }
    0
}

/// After X4's answer: count the call; for slot k's turret put slot k's soft target in `out` (tast_rule's rest).
pub fn answer(out: Option<Word<usize>>, turret: Address) {
    count(&STATE.calls);
    let Some(out) = out.filter(|_| STATE.installed.get() != 0) else {
        return;
    };
    let k = slot_of(turret);
    if k == 0 {
        return;
    }
    let soft = c_api::slot_player(k).offset(player::proposed::SOFT_TARGET).read::<u64>();
    let target = match soft {
        Some(id) if id != 0 => find(id),
        _ => Opaque::NULL,
    };
    if target.is_null() {
        count(&STATE.none);
    }
    if target.value() != out.get() {
        count(&STATE.changed);
    }
    out.set(target.value());
    count(&STATE.answered[k as usize]);
}
