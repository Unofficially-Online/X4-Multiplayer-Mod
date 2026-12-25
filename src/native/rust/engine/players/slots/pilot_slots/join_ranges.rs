//! The runtime IDs the steps that build P_k took, for a joiner to replay (players/slots/pilot_join.h).
//! With native_gate_runtime_ids in set mode a step takes its IDs off the front of the shared list, on one thread and
//! the same on every client. Freed slots come back to that front (runtime_ids/recycle.h), so the next slot need not be
//! one more. The front is read before the step, and the head after it says how many went.
use x4::data::{id_registry, universe_id, universe_id_map};
use x4::sync::X4Lock;
use x4::{Address, Cell};

use super::c_api;
use super::types::{PLAYER_SLOTS, STEPS, TOOK_MAX};

/// The front of the shared list as the step found it: one more than a step may take, so that the head after it is in it.
static FRONT: Cell<[u64; TOOK_MAX + 1]> = Cell::new([0; TOOK_MAX + 1]);
/// How many of them there were.
static KNOWN: Cell<u32> = Cell::new(0);

/// The IDs of the first slots of the shared list, as many as `ids` has room for, read under the registry's own lock; how
/// many. 0 without the set mode or before X4 made the map (C's pjoin_front).
fn front(ids: &mut [u64]) -> u32 {
    let map = c_api::set_mode_map();
    if map.is_null() {
        return 0;
    }
    X4Lock::at(map.offset(id_registry::proposed::LOCK)).plain(|| {
        let mut slot = map.offset(id_registry::proposed::HEAD).load_plain::<u32>();
        let mut count = 0;
        for id in ids {
            if slot == 0 {
                break;
            }
            let generation = c_api::id_slot_generation(map, slot) & universe_id_map::GENERATION_MASK;
            *id = u64::from(generation) << universe_id::proposed::GENERATION_SHIFT | u64::from(slot);
            count += 1;
            slot = next(c_api::id_slot_link(map, slot));
        }
        count
    })
}

/// The slot behind the one whose link word is at `link`; 0 none.
fn next(link: Address) -> u32 {
    if link.is_null() { 0 } else { (link.load_plain::<u64>() >> 32) as u32 }
}

/// Before (`after` false) and after slot k's step: what it took, kept for the join package (C's pjoin_mark). A step that
/// took more than TOOK_MAX has none here: the joiner refuses a player without IDs by name.
pub fn mark(k: u32, step: u32, after: bool) {
    if !(2..=PLAYER_SLOTS).contains(&k) || step >= STEPS {
        return;
    }
    c_api::took_set(k, step, 0, 0);
    if !after {
        KNOWN.set(FRONT.with_mut(front));
        return;
    }
    let mut head = [0; 1];
    if front(&mut head) == 0 {
        return;
    }
    let Some(taken) = (0..KNOWN.get()).find(|&at| FRONT.at(at as usize) == head[0]) else { return };
    c_api::took_set(k, step, 0, u64::from(taken));
    (0..taken).for_each(|at| c_api::took_set(k, step, at + 1, FRONT.at(at as usize)));
}
