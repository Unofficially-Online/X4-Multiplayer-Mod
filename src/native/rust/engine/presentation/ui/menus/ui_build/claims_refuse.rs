//! The slot rules of a claimed call (C's uibuild_inventory_claim, uibuild_slot_refusal, uibuild_other_ship): at the
//! capture a refused call never enters a batch; at the apply every client skips the same record for the same rule.
use core::ffi::CStr;

use x4::{Address, CText};

use super::c_api::{self, Claim};
use super::state::STATE;
use super::types::{ARGS, SLOTS_INVENTORY, SLOTS_INVENTORY_ARG, SLOTS_TASK6_PAINT, Task6Info};

/// True when AddBuildTask6's additionalinfo carries a non-empty paintmod ware ID (uibuild_task6_has_paint).
pub fn task6_has_paint(argument: u64) -> bool {
    if argument == 0 {
        return false;
    }
    let Some(info) = Address::new(argument as usize).read::<Task6Info>() else {
        return false;
    };
    if info.paint.is_null() {
        return false;
    }
    let mut first = [0u8; 1];
    info.paint.read_into(&mut first) && first[0] != 0
}

/// `claim` with argument `argument` takes from or gives to the player's inventory (a paint mod or a build task
/// carrying a paint mod).
pub fn inventory_claim(claim: &Claim, argument: u64) -> bool {
    claim.slots == SLOTS_INVENTORY
        || (claim.slots == SLOTS_INVENTORY_ARG && argument & 0xff != 0)
        || (claim.slots == SLOTS_TASK6_PAINT && task6_has_paint(argument))
}

/// `claim` is refused for slot `slot` with argument `argument`: true, its why into `why` (written only then).
pub fn slot_refusal(claim: &Claim, slot: u32, argument: u64, why: &mut CText) -> bool {
    // factions mode, slots 2+: only the construction claims, and only with the trade family's faction scope
    if slot >= 2 && STATE.factions.get() != 0 && !(c_api::claim_scoped(claim) && c_api::trade_wanted() != 0) {
        *why = CText::of(c"factions");
        return true;
    }
    // an inventory claim of slots 2+ needs the slot's own scope (mission_owners armed)
    if slot >= 2 && inventory_claim(claim, argument) && c_api::own_armed() == 0 {
        *why = CText::of(c"inventory");
        return true;
    }
    false
}

/// Why a call about a lost ship ('U', the first argument: `number`) is not slot `slot`'s, None when it is: built or given
/// up since the click, or of another company's fleet. The same on every client (uibuild_unit_refused).
pub fn unit_refused(claim: &Claim, number: u64, slot: u32) -> Option<&'static CStr> {
    if claim.spec.bytes().expect("uibuild_claim spec").first() != Some(&b'U') {
        return None;
    }
    let company = c_api::unit_company(number);
    let own = if STATE.factions.get() != 0 && slot >= 2 {
        c_api::slot_faction(slot)
    } else {
        c_api::player_faction()
    };
    if company.is_null() {
        Some(c"gone")
    } else if company != own {
        Some(c"owner")
    } else {
        None
    }
}

// Coop crew claims (c_shared.h's crew names): refused only on a ship another player holds a post on now
// (uirep_ship_held_other); factions mode: also on another player's ship.
/// A component argument (I, i) of `claim` in `a` is another player's ship as slot `slot` sees it (ui_replay's
/// uirep_other_slot_ship): never this player's to rename, crew, sell, store, upgrade or mod.
pub fn other_ship(claim: &Claim, a: &[u64; ARGS], slot: u32) -> bool {
    let spec = claim.spec.bytes().expect("uibuild_claim spec");
    let crew = c_api::claim_crew(claim);
    spec.iter().take(ARGS).zip(a).any(|(&letter, &argument)| {
        if !matches!(letter, b'I' | b'i') || argument == 0 {
            return false;
        }
        let other = c_api::other_slot_ship(argument, slot) != 0;
        if crew {
            c_api::ship_held_other(argument, slot) != 0 || (STATE.factions.get() != 0 && other)
        } else {
            other
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task6_has_paint_rejects_null_info_pointer() {
        assert!(!task6_has_paint(0));
    }

    #[test]
    fn inventory_claim_distinguishes_slot_rules() {
        let base = Claim {
            name: CText::of(c"AddBuildTask6"),
            family: 0,
            spec: CText::of(c"IizLuTbzX"),
            ret: 0,
            pred: 0,
            slots: SLOTS_TASK6_PAINT,
            arg: 8,
            after: CText::NULL,
        };
        assert!(!inventory_claim(&base, 0));
        let always = Claim { slots: SLOTS_INVENTORY, ..base };
        assert!(inventory_claim(&always, 0));
        let by_arg = Claim { slots: SLOTS_INVENTORY_ARG, arg: 2, ..base };
        assert!(!inventory_claim(&by_arg, 0));
        assert!(inventory_claim(&by_arg, 1));
    }
}
