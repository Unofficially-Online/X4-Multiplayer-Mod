//! What a script changes of a ship's weapons, kept behind the running pass (X4MP_V3_SCRIPTS): a dogfight's start in the
//! pass (0xed1830) reads the ship's active weapon groups, the weapons in them, each weapon's mode, bullet and range. The
//! script actions that write these are few and rare. Each stands in one table of X4's, at the place of its Execute: the
//! entry is ours, the pass is waited for, then X4's own runs. The last five change player 1's words, not weapons.
//! Other writers do not run beside a pass: the players' commands and the events come before its release, the weapons'
//! own Move behind its join.
use x4::hook::Code;
use x4::{Address, image, patch};

use super::writers;

/// An action's Execute: X4's place in its table (the entry's own RVA) and X4's function.
struct Action {
    /// The entry.
    entry: u32,
    /// X4's Execute.
    own: u32,
}
/// How many.
const ACTIONS: usize = 15;
/// How many of them change weapons.
const WEAPONS: usize = 10;
/// The actions.
const ACTION: [Action; ACTIONS] = [
    Action { entry: 0x02c0_d8e0, own: 0x00bc_8020 }, // ActivateWeaponGroupAction
    Action { entry: 0x02c0_d868, own: 0x00bc_8200 }, // ResetWeaponGroupsAction
    Action { entry: 0x02c0_d890, own: 0x00bc_8330 }, // WeaponGroupAction (into a group, out of it)
    Action { entry: 0x02c0_d6d8, own: 0x00bc_8660 }, // RemoveWeaponFromAllWeaponGroupsAction
    Action { entry: 0x02c0_a838, own: 0x00c2_33f0 }, // SetWeaponModeAction
    Action { entry: 0x02c0_a860, own: 0x00c2_3bd0 }, // SetWeaponAmmoAction
    Action { entry: 0x02c0_aa70, own: 0x00c2_aca0 }, // AddEquipmentModsAction
    Action { entry: 0x02c0_a6a0, own: 0x00c2_4700 }, // SetTurretsArmedAction
    Action { entry: 0x02c0_aa48, own: 0x00c2_a830 }, // ApplyLoadoutAction
    Action { entry: 0x02c0_d688, own: 0x00bc_8bd0 }, // DepleteAmmoAction
    Action { entry: 0x02c0_b468, own: 0x00c0_9070 }, // SetPlayerActivityAction
    Action { entry: 0x02c7_4d20, own: 0x0113_36b0 }, // LeaveControlPositionAction
    Action { entry: 0x02c7_4cf8, own: 0x0113_37b0 }, // DockPlayerShipAtAction
    Action { entry: 0x02c7_4dc0, own: 0x0113_2900 }, // InputLockAction
    Action { entry: 0x02c7_4e10, own: 0x0113_4810 }, // ForcePlayerSpeedAction
];
/// Execute(action, the script's state, its frame).
type Execute = extern "C" fn(usize, usize, usize) -> usize;
/// Ours, in the actions' order.
const OURS: [Execute; ACTIONS] = [
    execute::<0>,
    execute::<1>,
    execute::<2>,
    execute::<3>,
    execute::<4>,
    execute::<5>,
    execute::<6>,
    execute::<7>,
    execute::<8>,
    execute::<9>,
    execute::<10>,
    execute::<11>,
    execute::<12>,
    execute::<13>,
    execute::<14>,
];

/// In the place of action `N`'s Execute: the pass waited for, then X4's own.
extern "C" fn execute<const N: usize>(action: usize, state: usize, frame: usize) -> usize {
    if N < WEAPONS {
        writers::before_weapons();
    } else {
        writers::before_scope();
    }
    image::address(ACTION[N].own).as_c_fn::<Execute>().map_or(0, |own| own(action, state, frame))
}

/// Action `n`'s entry, X4's function and ours.
fn places(n: usize) -> [Address; 3] {
    [image::address(ACTION[n].entry), image::address(ACTION[n].own), Code::of(OURS[n]).address()]
}

/// All are ours (frame thread, at the arm). False: one held something else; `restore` puts the rest back.
pub(super) fn arm() -> bool {
    (0..ACTIONS).all(|n| {
        let [at, own, ours] = places(n);
        at.load_plain::<Address>() == ours || patch::swap_entry(at, own, ours)
    })
}

/// All still are ours (the tick check).
pub(super) fn owned() -> bool {
    (0..ACTIONS).all(|n| {
        let [at, _, ours] = places(n);
        at.load_plain::<Address>() == ours
    })
}

/// X4's entries back where ours are. False: one did not go back.
pub(super) fn restore() -> bool {
    (0..ACTIONS).fold(true, |back, n| {
        let [at, own, ours] = places(n);
        (at.load_plain::<Address>() != ours || patch::swap_entry(at, ours, own)) && back
    })
}
