//! The player's combat-music check: it draws from a private counter's word, never the simulation's; a check
//! the gate's own player has no pick for yet is left out (this client's music). X4 makes it in the middle of whatever
//! script hit something of the player's, and only on a PC whose music is not combat music yet: no look of that script's.
use x4::c::Opaque;
use x4::data::{music_system, player};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, image, os};

use super::c_api;
use super::state::STATE;
use super::types::{CombatFn, which};
use super::words_set::{word_enter, word_leave};
use crate::perf::sector_owner;

/// The music modes (4 and 5) whose combat check reads the player's last pick without a check.
const UNCHECKED_MODES: core::ops::RangeInclusive<i32> = 4..=5;

/// In music mode 4 or 5 the player has no combat pick yet (C's prng_combat_unpicked; tests: their seam).
fn unpicked_verify(player_object: Opaque) -> bool {
    if let Some(test) = STATE.unpicked_test.get() {
        return test(player_object) != 0;
    }
    if player_object.is_null() {
        return false;
    }
    let Some(state) = image::read_global::<u64>(&music_system::global::STATE).filter(|&state| state != 0)
    else {
        return false;
    };
    let Some(mode) = Address::new(state as usize).read::<i32>() else {
        return false;
    };
    if !UNCHECKED_MODES.contains(&mode) {
        return false;
    }
    Address::new(player_object.value())
        .offset(player::proposed::COMBAT_MUSIC_PICK)
        .read::<u64>()
        .is_some_and(|pick| pick == 0)
}

/// The combat check for `player_object` (C's prng_combat).
pub fn combat_apply(player_object: Opaque) {
    let original: CombatFn = match STATE.combat_original_test.get() {
        Some(test) => test,
        None => c_api::combat_trampoline(),
    };
    if unpicked_verify(player_object) {
        STATE.unpicked.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let check = || sector_owner::beside_scripts(|| original(player_object));
    let mut saved = 0;
    let mut seed = 0;
    let word =
        if STATE.swap.get() & 2 != 0 { word_enter(which::COMBAT, &mut saved, &mut seed) } else { None };
    let Some(word) = word else {
        check();
        return;
    };
    guard::finally_flow(
        || {
            check();
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            word_leave(which::COMBAT, word, saved, seed);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
}
