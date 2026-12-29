//! What a script changes of a ship's weapons, kept behind the running pass (X4MP_V3_SCRIPTS): a dogfight's start in the
//! pass (0xed1830) reads the ship's active weapon groups, the weapons in them, each weapon's mode, bullet and range. The
//! script actions that write these are few and rare. Each stands in one table of X4's, at the place of its Execute: the
//! entry is ours, the pass is waited for, then X4's own runs. The last five change player 1's words, not weapons.
//! Other writers do not run beside a pass: the players' commands and the events come before its release, the weapons'
//! own Move behind its join.
//!
//! One entry has a second owner: a story that stands a later player up (players/slots/pilot_teleport/story.h) takes
//! `LeaveControlPositionAction` too. Whoever came second found the other's address there and refused, and no game began.
//! So the teleport says what of its own stands in X4's place (`leave_over`), and either may come and go first.
use x4::hook::Code;
use x4::{Address, Cell, image, patch};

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
/// `LeaveControlPositionAction` among them.
const LEAVE: usize = 11;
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

/// What the teleport put in X4's place at `LEAVE`. NULL: nothing.
static OVER: Cell<Address> = Cell::new(Address::NULL);

/// What stands at action `n` without us: X4's Execute, or the teleport's.
fn own(n: usize) -> Address {
    let over = OVER.get();
    if n == LEAVE && !over.is_null() { over } else { image::address(ACTION[n].own) }
}

/// In the place of action `N`'s Execute: the pass waited for, then what stands there without us.
extern "C" fn execute<const N: usize>(action: usize, state: usize, frame: usize) -> usize {
    if N < WEAPONS {
        writers::before_weapons();
    } else {
        writers::before_scope();
    }
    own(N).as_c_fn::<Execute>().map_or(0, |own| own(action, state, frame))
}

/// Action `n`'s entry, what stands there without us, and ours.
fn places(n: usize) -> [Address; 3] {
    [image::address(ACTION[n].entry), own(n), Code::of(OURS[n]).address()]
}

/// The teleport's Execute for `LEAVE` is `over` from here on (NULL: X4's own again; frame thread, at its arm and stop).
/// True: the entry is ours and asks it. False: the entry is the teleport's to change, an arm of ours later goes over it.
fn leave_over(over: Address) -> bool {
    OVER.set(over);
    let [at, _, ours] = places(LEAVE);
    at.load_plain::<Address>() == ours
}

/// C's `x4ppath_leave_over` (core/gate/hud_thread.h).
mod to_c {
    use super::*;
    x4::c_api_function! { [] x4ppath leave_over(over: Address) -> core::ffi::c_int
    = core::ffi::c_int::from(super::leave_over(over)) }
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

/// The entries back where ours are. False: one did not go back.
pub(super) fn restore() -> bool {
    (0..ACTIONS).fold(true, |back, n| {
        let [at, own, ours] = places(n);
        (at.load_plain::<Address>() != ours || patch::swap_entry(at, ours, own)) && back
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The teleport's, in the test: it says that it was asked and with what.
    extern "C" fn story(action: usize, state: usize, frame: usize) -> usize {
        action * 100 + state * 10 + frame
    }

    /// The entry the teleport names to us is its own alone, and what it puts there is asked in X4's place with X4's
    /// arguments. (X4's own function stands in no unit test: what is asked without the teleport is the game's to show.)
    #[test]
    fn the_teleport_stands_in_x4s_place_at_one_entry() {
        assert_eq!([ACTION[LEAVE].entry, ACTION[LEAVE].own], [0x02c7_4d20, 0x0113_36b0]);
        assert_eq!(ACTION.iter().filter(|one| one.entry == ACTION[LEAVE].entry).count(), 1);
        const { assert!(LEAVE >= WEAPONS) }; // the player's words are waited for, not the weapons'
        assert!(OVER.get().is_null());
        let over = Code::of(story as Execute).address();
        OVER.set(over);
        assert_eq!(own(LEAVE), over);
        assert_eq!(execute::<LEAVE>(1, 2, 3), 123);
        OVER.set(Address::NULL);
    }
}
