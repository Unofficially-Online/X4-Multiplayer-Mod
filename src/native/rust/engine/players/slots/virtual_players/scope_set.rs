//! Slot k's scope (tests only): while it is open the live SIM regions hold slot k's state and its store the
//! canonical (slot 1) state. Only the MoveWorker opens one, never nested, never inside d95180 (reentry flag 0);
//! leaving gives back exactly the canonical bytes it took.
use core::ffi::c_uint;
use crate::win_ffi::c_ulong;

use x4::data::player_controller;
use x4::{Address, image};

use super::c_api;
use super::regions_read::{gather, sim_hash};
use super::regions_write::exchange;
use super::state::STATE;
use super::types::{SLOTS_MAX, class};

/// The class mask of the SIM regions.
const SIM: u32 = 1 << class::SIM;

/// d95180's reentry flag reads 0 (vpl_reentry_clear): false when it is set or unreadable.
pub fn reentry_clear(base_at: Address) -> bool {
    c_api::sample_byte(image::address_in(base_at, player_controller::global::UPDATE_REENTRY.rva)) == Some(0)
}

/// The calling thread's id through the replaceable getter (C calls vpl_thread_fn unchecked).
fn thread() -> c_ulong {
    STATE.thread_fn.get().expect("vpl_thread_fn")()
}

/// Slot `slot`'s store bytes swapped with the live SIM regions (vpl_exchange on vpl_stores[slot]); -1 refused.
/// The store's length is only ever set by `store_init` (at most the data's size).
fn store_exchange(base_at: Address, player: Address, slot: usize) -> i32 {
    STATE.stores.with_mut(|stores| {
        let store = &mut stores[slot];
        let length = store.length as usize;
        exchange(base_at, player, SIM, &mut store.data[..length])
    })
}

/// A slot's store starts as a copy of the live SIM block (vpl_store_init; the stock reset path of a newly bound
/// controller then rewrites it inside its own scope): false for slot 1, past the last or while a scope is open.
pub fn store_init(slot: c_uint, base_at: Address, player: Address) -> bool {
    if slot < 2 || slot as usize > SLOTS_MAX || STATE.scope_slot.get() != 0 {
        return false;
    }
    let slot = slot as usize;
    let n = STATE.stores.with_mut(|stores| gather(base_at, player, SIM, &mut stores[slot].data));
    if n < 0 {
        return false;
    }
    STATE.stores.with_mut(|stores| {
        stores[slot].length = n as u32;
        stores[slot].valid = 1;
    });
    true
}

/// Slot `slot`'s scope opened on the worker thread (vpl_enter): false (counted refused) when one is open, the slot
/// has no store, there is no player, another thread asks, X4 is inside d95180 or the swap fails.
pub fn enter(slot: c_uint, base_at: Address, player: Address, worker: c_ulong) -> bool {
    let refused = STATE.scope_slot.get() != 0
        || slot < 2
        || slot as usize > SLOTS_MAX
        || STATE.stores.with_mut(|stores| stores[slot as usize].valid) == 0
        || player.is_null()
        || thread() != worker
        || !reentry_clear(base_at);
    if refused {
        STATE.scope_refused.bump();
        return false;
    }
    let hash = sim_hash(base_at, player);
    if hash.is_none() || store_exchange(base_at, player, slot as usize) < 0 {
        STATE.scope_refused.bump();
        return false;
    }
    STATE.scope_slot.set(slot);
    STATE.scope_thread.set(worker);
    STATE.scope_hash.set(hash.unwrap_or(0));
    STATE.scope_player.set(player);
    STATE.scope_opened.bump();
    true
}

/// The open scope closed by its thread (vpl_leave), the canonical bytes back; false (refused) when none is open,
/// the thread or reentry flag is wrong, the swap fails, or the canonical bytes changed (then closed all the same).
pub fn leave(base_at: Address) -> bool {
    let slot = STATE.scope_slot.get();
    if slot == 0 || thread() != STATE.scope_thread.get() || !reentry_clear(base_at) {
        STATE.scope_refused.bump();
        return false;
    }
    if store_exchange(base_at, STATE.scope_player.get(), slot as usize) < 0 {
        STATE.scope_refused.bump();
        return false;
    }
    STATE.scope_slot.set(0);
    let hash = sim_hash(base_at, STATE.scope_player.get());
    STATE.scope_player.set(Address::NULL);
    if hash != Some(STATE.scope_hash.get()) {
        STATE.scope_refused.bump();
        return false;
    }
    true
}
