//! The keyed Move: X4's Move of an NPC, a SignalLeak or a Player runs with the thread's word set from tick,
//! portable ID and class, and the caller's word put back after (C's mrng_run, mrng_npc, mrng_leak, mrng_player).
use x4::c::{Opaque, Word};
use x4::guard::{self, Flow};
use x4::{Address, Component, Ordering, gate};

use super::c_api::{self, MoveFn};
use super::rows_log::move_row_log;
use super::sites::MOVE_SITES;
use super::state::{FALLBACK, STATE};
use super::types::{DOMAIN, PLAYER, RUNTIME_MASK, RUNTIME_TAG, UNKNOWN_DRAWS};
use crate::perf::fight_move::later::{Kind, later};
use crate::perf::sector_owner::greetings;

/// The kind of an NPC's Move.
const NPC: u32 = 0;
/// The kind of a SignalLeak's Move.
const LEAK: u32 = 1;

/// The Move X4 calls for a kind: the test's stand-in, else X4's own.
fn original_of(site: u32) -> MoveFn {
    let moves = &STATE.moves;
    moves.original_override.get().unwrap_or_else(|| MOVE_SITES[site as usize].target.as_c_fn())
}

/// X4's Move of an NPC, through the swapped vtable entry: the people of the foot lane first, then keyed.
pub extern "C" fn npc_move(object: Opaque) {
    if later(Kind::Npc, object.value(), 0) {
        return;
    }
    c_api::people_refresh();
    scope_run(NPC, original_of(NPC), c_api::rng_word(), object);
}

/// X4's Move of a SignalLeak, through the swapped vtable entry.
pub extern "C" fn leak_move(object: Opaque) {
    if later(Kind::Leak, object.value(), 0) {
        return;
    }
    scope_run(LEAK, original_of(LEAK), c_api::rng_word(), object);
}

/// A Player's Move in an admitted frame (players/player_timer.h); `fallback` keys a player without a portable ID.
pub fn player_move(original: MoveFn, object: Opaque, fallback: u64) {
    FALLBACK.set(fallback);
    guard::finally(|| scope_run(PLAYER, original, c_api::rng_word(), object), || FALLBACK.set(0));
}

/// One Move: X4's with the object's own word for this tick (C's mrng_run).
pub fn scope_run(site: u32, original: MoveFn, rng: Option<Word<u64>>, object: Opaque) {
    let moves = &STATE.moves;
    moves.calls[site as usize].fetch_add(1, Ordering::SeqCst);
    let Some(rng) = rng else {
        return original(object);
    };
    if moves.active.load(Ordering::SeqCst) == 0
        || !gate::active()
        || gate::boot_phase() != 3
        || gate::tick() == 0
    {
        return original(object);
    }
    if !gate::on_frame_thread() {
        moves.foreign.fetch_add(1, Ordering::SeqCst);
        return original(object);
    }
    if moves.tick.get() != gate::tick() {
        moves.tick.set(gate::tick());
        moves.ordinal.set([0; 3]);
    }
    let mut runtime = 0;
    let mut id = 0;
    let mut ordinal = 0;
    let mut klass = 0;
    if let Some(found) = c_api::component_of(object).and_then(Component::runtime_id)
        && found != 0
    {
        runtime = found;
        id = c_api::world_identity_key(runtime, &mut klass);
    }
    if id == 0 && FALLBACK.get() != 0 {
        id = FALLBACK.get();
    }
    if id == 0 {
        moves.ordinal.bump_at(site as usize);
        ordinal = moves.ordinal.at(site as usize);
        moves.unkeyed.fetch_add(1, Ordering::SeqCst);
    }
    let saved = rng.get();
    let seed =
        c_api::lockstep_seed(DOMAIN, gate::tick(), id, u64::from(site), u64::from(ordinal), u64::from(klass));
    rng.set(seed);
    // An NPC or a player: its body's clock is the simulation's inside this Move.
    let body = site != LEAK;
    // A body without a portable ID: its runtime key.
    let alt = if runtime != 0 { RUNTIME_TAG | (runtime & RUNTIME_MASK) } else { 0 };
    let outer_self = c_api::body_object();
    let outer_site = c_api::body_site();
    let outer_alt = c_api::body_alt();
    if body {
        c_api::set_body_npc(if id != 0 { id } else { alt });
        c_api::set_body_alt(alt);
        c_api::set_inside(1);
        c_api::set_body_object(object);
        c_api::set_body_site(site);
    }
    guard::finally_flow(
        || {
            if site == NPC {
                greetings::moves(Address::new(object.value()), seed, || original(object));
            } else {
                original(object);
            }
            Flow::Done(())
        },
        |abnormal| {
            if body {
                c_api::set_inside(0);
                c_api::set_body_object(outer_self);
                c_api::set_body_site(outer_site);
                c_api::set_body_alt(outer_alt);
            }
            let exit = rng.get();
            rng.set(saved);
            let draws = c_api::steps(seed, exit);
            if draws == UNKNOWN_DRAWS {
                moves.unknown.fetch_add(1, Ordering::SeqCst);
            } else if draws != 0 {
                moves.drew[site as usize].fetch_add(1, Ordering::SeqCst);
                moves.draws[site as usize].fetch_add(i64::from(draws), Ordering::SeqCst);
            }
            if draws != 0 && moves.ring.get().is_some() && moves.rows_on.load(Ordering::SeqCst) != 0 {
                move_row_log(object, id, draws, site);
            }
            if abnormal {
                moves.failures.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
}
