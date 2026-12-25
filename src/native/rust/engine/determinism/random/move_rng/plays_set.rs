//! Plays: inside a body's Move a play is that body's note; outside, in the simulation's scope, it waits for the
//! first ask about its character and motion inside a Move (C's bclk_pending_add, bclk_adopt, bclk_played).
use x4::c::Opaque;
use x4::{Ordering, gate};

use super::c_api;
use super::clock_compute::{now_read, x4_answer};
use super::notes_find::{carried_end, entry_find, motion_key};
use super::rows_log::clock_row_log;
use super::state::STATE;
use super::types::{Entry, PENDING, PENDING_TICKS, Pending, RUNTIME_MASK, RUNTIME_TAG, ask};

/// The waiting play `p` is too old for this tick.
fn expired(p: &Pending) -> bool {
    gate::tick() > p.tick.wrapping_add(PENDING_TICKS)
}

/// Put a play outside every Move on the waiting list (drops expired ones; a full list loses its oldest).
fn pending_add(character: u64, motion: u64, start: f64, whole: f64) {
    let clock = &STATE.clock;
    let mut slot: Option<usize> = None;
    let mut oldest: Option<usize> = None;
    for i in 0..PENDING {
        let mut p = clock.pending.at(i);
        if p.used != 0 && expired(&p) {
            p.used = 0;
            clock.pending.set_at(i, p);
            clock.pending_expired.fetch_add(1, Ordering::SeqCst);
        }
        if p.used == 0 {
            if slot.is_none() {
                slot = Some(i);
            }
        } else if oldest.is_none_or(|o| p.tick < clock.pending.at(o).tick) {
            oldest = Some(i);
        }
    }
    let at = match slot {
        Some(at) => at,
        None => {
            clock.pending_expired.fetch_add(1, Ordering::SeqCst);
            oldest.expect("a full list has an oldest")
        }
    };
    clock.pending.set_at(
        at,
        Pending {
            character: motion_key(character),
            motion: motion_key(motion),
            used: 1,
            pad: 0,
            tick: gate::tick(),
            start,
            whole,
        },
    );
}

/// An ask inside a body's Move: the oldest waiting play of that character and motion becomes this body's note.
pub fn play_adopt(character: u64, motion: u64) {
    let clock = &STATE.clock;
    let npc = c_api::body_npc();
    if c_api::inside() == 0
        || npc == 0
        || !gate::on_frame_thread()
        || clock.clock_on.load(Ordering::SeqCst) == 0
    {
        return;
    }
    let c = motion_key(character);
    let m = motion_key(motion);
    let mut found: Option<usize> = None;
    for i in 0..PENDING {
        let p = clock.pending.at(i);
        if p.used == 0 || p.character != c || p.motion != m {
            continue;
        }
        if expired(&p) {
            clock.pending.set_at(i, Pending { used: 0, ..p });
            clock.pending_expired.fetch_add(1, Ordering::SeqCst);
            continue;
        }
        if found.is_none_or(|f| p.tick < clock.pending.at(f).tick) {
            found = Some(i);
        }
    }
    let Some(f) = found else {
        return;
    };
    let play = clock.pending.at(f);
    carried_end(npc);
    let at = entry_find(npc, m, true).expect("made");
    let e = clock.entries.at(at);
    clock.entries.set_at(
        at,
        Entry { start: play.start, whole: play.whole, over_tick: 0, observed: 0, seen: 0.0, ..e },
    );
    if play.whole > 0.0 {
        clock.noted.fetch_add(1, Ordering::SeqCst);
    }
    clock.pending.set_at(f, Pending { used: 0, ..play });
    clock.pending_taken.fetch_add(1, Ordering::SeqCst);
}

/// character_play, after X4's play answered: `started` the play has a control; `sim` it ran in the simulation's
/// own scope (C's bclk_played).
pub fn play_set(object: Opaque, character: u64, motion: u64, started: bool, sim: bool) {
    let clock = &STATE.clock;
    if clock.clock_on.load(Ordering::SeqCst) == 0 || !gate::on_frame_thread() {
        return;
    }
    if c_api::inside() == 0 {
        if !sim {
            return;
        }
        clock.plays.fetch_add(1, Ordering::SeqCst);
        clock.outside.fetch_add(1, Ordering::SeqCst);
        let mut now = 0.0;
        let mut whole = -1.0;
        if started && now_read(&mut now) {
            let remaining = x4_answer(ask::REMAINING, object, character, motion);
            let elapsed = x4_answer(ask::ELAPSED, object, character, motion);
            if remaining > 0.0 && elapsed >= 0.0 && remaining.is_finite() && elapsed.is_finite() {
                whole = remaining + elapsed;
            }
        }
        // whole -1: a play without a control, X4's answers (as inside).
        pending_add(character, motion, now, whole);
        return;
    }
    let npc = c_api::body_npc();
    if npc == 0 {
        return;
    }
    clock.plays.fetch_add(1, Ordering::SeqCst);
    if (npc & !RUNTIME_MASK) == RUNTIME_TAG {
        clock.runtime_plays.fetch_add(1, Ordering::SeqCst);
    }
    carried_end(npc);
    let at = entry_find(npc, motion_key(motion), true).expect("made");
    let e = clock.entries.at(at);
    clock.entries.set_at(at, Entry { whole: -1.0, over_tick: 0, observed: 0, ..e });
    let mut now = 0.0;
    if !started || !now_read(&mut now) {
        return;
    }
    let remaining = x4_answer(ask::REMAINING, object, character, motion);
    let elapsed = x4_answer(ask::ELAPSED, object, character, motion);
    // Rows: X4's answers at the play.
    clock_row_log(npc, ask::PLAY_REMAINING, motion, remaining.to_bits());
    clock_row_log(npc, ask::PLAY_ELAPSED, motion, elapsed.to_bits());
    if !(remaining > 0.0) || !(elapsed >= 0.0) || !remaining.is_finite() || !elapsed.is_finite() {
        // No control yet: X4's answers.
        return;
    }
    let e = clock.entries.at(at);
    clock.entries.set_at(at, Entry { start: now, whole: remaining + elapsed, ..e });
    clock.noted.fetch_add(1, Ordering::SeqCst);
}
