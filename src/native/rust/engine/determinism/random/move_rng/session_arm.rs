//! Arming before the first admitted frame: the two Move entries, the Move rows, the clock's three answer entries
//! and its rows (C's mrng_arm, mrng_rows_arm, bclk_arm).
use x4::hook::Code;
use x4::{CText, Ordering, OwnTable, gate};

use super::c_api::{self, ActiveAnswer, Answer, MoveFn};
use super::entries_restore::moves_unswap;
use super::pins_verify::{answer_pins_verify, move_pins_verify};
use super::sites::{ANSWER_SITES, MOVE_SITES, answer_entry, move_entry};
use super::state::STATE;
use super::types::{CharacterBody, Entry, Pending};
use super::{answers_filter, scope_set};

/// Our wrapper for a kind's Move entry (C's mrng_wrapper): 0 the NPC's, else the SignalLeak's.
pub fn move_wrapper(site: usize) -> Code {
    if site != 0 { Code::of::<MoveFn>(scope_set::leak_move) } else { Code::of::<MoveFn>(scope_set::npc_move) }
}

/// Our wrapper for an answer entry (C's bclk_wrapper): 0 active, 1 remaining, else elapsed.
pub fn answer_wrapper(i: usize) -> Code {
    match i {
        0 => Code::of::<ActiveAnswer>(answers_filter::active_answer),
        1 => Code::of::<Answer>(answers_filter::remaining_answer),
        _ => Code::of::<Answer>(answers_filter::elapsed_answer),
    }
}

/// Swap our Moves in, before the first admitted frame on the simulation thread; an identical rerun answers the
/// session's state (C's mrng_arm).
pub fn moves_arm() -> bool {
    let moves = &STATE.moves;
    if moves.installed.get() != 0 {
        return gate::active();
    }
    if !gate::active()
        || (gate::boot_mode() != 0 && gate::boot_phase() != 0)
        || gate::tick() != 0
        || !gate::on_frame_thread()
    {
        return false;
    }
    if !move_pins_verify() {
        moves.stage.set(CText::of(c"pins"));
        return false;
    }
    for i in 0..moves.calls.len() {
        moves.calls[i].store(0, Ordering::Relaxed);
    }
    for i in 0..moves.drew.len() {
        moves.drew[i].store(0, Ordering::Relaxed);
    }
    for i in 0..moves.draws.len() {
        moves.draws[i].store(0, Ordering::Relaxed);
    }
    moves.unkeyed.store(0, Ordering::Relaxed);
    moves.foreign.store(0, Ordering::Relaxed);
    moves.unknown.store(0, Ordering::Relaxed);
    moves.failures.store(0, Ordering::Relaxed);
    moves.tick.set(u64::MAX);
    moves.active.swap(1, Ordering::SeqCst);
    moves.installed.set(1);
    for (i, site) in MOVE_SITES.iter().enumerate() {
        if !c_api::slot_swap(move_entry(site), site.target.entry(), move_wrapper(i).address()) {
            moves.active.swap(0, Ordering::SeqCst);
            moves_unswap();
            moves.installed.set(0);
            moves.stage.set(CText::of(c"slot"));
            return false;
        }
        moves.swapped.set_at(i, 1);
    }
    moves.restored.set(0);
    moves.stage.set(CText::of(c"armed"));
    true
}

/// The Move rows: the ring once, then on (C's mrng_rows_arm).
pub fn move_rows_arm() -> bool {
    let moves = &STATE.moves;
    if moves.installed.get() == 0 {
        return false;
    }
    if moves.ring.get().is_none() {
        moves.ring.set(OwnTable::allocate());
        crate::diagnostics::mem_count::buffer(&moves.ring);
    }
    if moves.ring.get().is_none() {
        return false;
    }
    moves.rows_on.swap(1, Ordering::SeqCst);
    true
}

/// The clock's three entries (before the first tick; the Moves armed), then `rows` the ring, `clock` the
/// simulation's answers; either may be asked first, the entries are swapped once (C's bclk_arm).
pub fn clock_arm(rows: bool, clock_on: bool) -> bool {
    let clock = &STATE.clock;
    if STATE.moves.installed.get() == 0 {
        return false;
    }
    if clock.installed.get() == 0 {
        if gate::tick() != 0 || !answer_pins_verify() {
            return false;
        }
        for (i, site) in ANSWER_SITES.iter().enumerate() {
            if !c_api::slot_swap(answer_entry(site), site.target.entry(), answer_wrapper(i).address()) {
                return false;
            }
        }
        clock.installed.set(1);
        clock.entries.fill(Entry::ZERO);
        clock.chars.fill(CharacterBody::ZERO);
        for counter in [
            &clock.plays,
            &clock.noted,
            &clock.answers,
            &clock.outside,
            &clock.ambiguous,
            &clock.observed,
            &clock.refined,
            &clock.runtime_plays,
            &clock.rekeyed,
            &clock.carried_taken,
        ] {
            counter.store(0, Ordering::Relaxed);
        }
        clock.carried_left.set(0);
        clock.pending.fill(Pending::ZERO);
        clock.pending_taken.store(0, Ordering::Relaxed);
        clock.pending_expired.store(0, Ordering::Relaxed);
        super::load_clock::reset();
    }
    if rows {
        if clock.ring.get().is_none() {
            clock.ring.set(OwnTable::allocate());
            crate::diagnostics::mem_count::buffer(&clock.ring);
        }
        if clock.ring.get().is_none() {
            return false;
        }
        clock.rows_on.swap(1, Ordering::SeqCst);
    }
    if clock_on {
        clock.clock_on.swap(1, Ordering::SeqCst);
    }
    true
}
