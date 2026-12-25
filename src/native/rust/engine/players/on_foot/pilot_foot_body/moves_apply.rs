//! X4's per-frame Move of a slot's player (the dock it asked for, the autopilot's upkeep, timers) runs in that
//! slot's scope, also while its body is parked; player_timer calls these around X4's Moves (frame thread).
use x4::{Address, CText, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{LAST_SLOT, slot_bit};

/// Sector loading's mode that is on.
const SECTOR_LOADING: u32 = 2;

/// Before X4's Move of `object`: slot k's scope opened when it is P_k (answers k), else 0 (pfbody_move_enter).
pub fn enter(object: Address) -> u32 {
    let mut k = 2;
    while !object.is_null() && k <= LAST_SLOT {
        if c_api::slot_player(k) == object {
            if c_api::slot_seated(k) == 0 || c_api::scope_slot() == k {
                return 0;
            }
            if c_api::slot_enter(k) == 0 {
                STATE.moves_plain.fetch_add(1, Ordering::SeqCst);
                return 0;
            }
            STATE.moves_scoped.fetch_add(1, Ordering::SeqCst);
            return k;
        }
        k += 1;
    }
    0
}

/// After it: slot k's scope closed (pfbody_move_leave).
pub fn leave(k: u32) {
    if c_api::slot_leave(k) == 0 {
        c_api::slot_async(CText::of(c"move_leave"));
    }
}

/// The seated slots whose body is not in the tree, each handed to `put` to run in its scope, at most `capacity`;
/// answers how many: behind X4's own player's Move. With sector loading on X4 reaches that one only where player 1 is,
/// so there they run at the slots' updates (no `object`), and only on the PCs whose world the slot is in, as a body in
/// the tree (pfbody_move_parked).
pub fn parked(object: Address, capacity: u32, mut put: impl FnMut(u32, Address)) -> u32 {
    let mut n = 0;
    let apart = x4::perf_hooks::satt_mode() == SECTOR_LOADING;
    let due = if apart { object.is_null() } else { !object.is_null() && object == c_api::slot_p1() };
    if !due || c_api::scope_slot() != 0 {
        return 0;
    }
    let mut k = 2;
    while k <= LAST_SLOT && n < capacity {
        let skip = c_api::slot_mask() & slot_bit(k) == 0
            || c_api::slot_seated(k) == 0
            || c_api::slot_player(k).is_null()
            || STATE.mask.get() & slot_bit(k) != 0
            || c_api::slot_ship_dying(k) != 0
            || (apart && c_api::view_index(k) < 0);
        if !skip {
            if c_api::slot_can_enter(k) == 0 {
                STATE.moves_plain.fetch_add(1, Ordering::SeqCst);
            } else {
                put(n, c_api::slot_player(k));
                n += 1;
                STATE.moves_parked.fetch_add(1, Ordering::SeqCst);
            }
        }
        k += 1;
    }
    n
}
