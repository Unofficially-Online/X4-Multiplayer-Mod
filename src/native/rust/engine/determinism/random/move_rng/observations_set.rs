//! Animations without a noted play: the first ask in a body's Move takes a note from X4's answers; a later ask
//! whose elapsed X4 moved forward sets the start again (C's bclk_observe).
use x4::c::Opaque;
use x4::{Ordering, gate};

use super::c_api;
use super::clock_compute::{now_read, x4_answer};
use super::notes_find::{entry_find, motion_key, note_find};
use super::state::STATE;
use super::types::{ENTRIES, Entry, ask};

/// How far a brought note's length may lie from X4's (the load rule rounds to 1/4096 second).
const CARRY_SLACK: f64 = 1.0 / 2048.0;

/// A joiner's first ask about a clip: X4 numbers clips anew at every load, so the note the join brought stands under
/// the session's number. The body's brought note that still runs and is as long as X4 says this clip is moves to
/// the asked number; without one of that length the body's last clip of the session does if it still runs (an
/// interrupted clip's note stays beside it; the save can hold the clip before the session's, even one already
/// over). A brought note that ran at the step before still counts: it ends in this one, here as in the session.
/// True when one was taken (C's bclk_carry).
fn carried_take(object: Opaque, character: u64, motion: u64, now: f64) -> bool {
    let clock = &STATE.clock;
    if clock.carried_left.get() == 0 {
        return false;
    }
    let (npc, alt, key) = (c_api::body_npc(), c_api::body_alt(), motion_key(motion));
    let asked = note_find(npc, key);
    let note = asked.map(|at| clock.entries.at(at));
    if let Some(e) = note
        && e.carried == 0
        && !(e.over_tick != 0 && gate::tick() > e.over_tick)
    {
        // This PC's own note runs.
        return false;
    }
    let elapsed = x4_answer(ask::ELAPSED, object, character, motion);
    let left = x4_answer(ask::REMAINING, object, character, motion);
    // -1: over, or not known.
    let length = if elapsed >= 0.0 && left > 0.0 { elapsed + left } else { -1.0 };
    let before = now - c_api::step_dt();
    clock.carried_left.set(0);
    let mut found = None;
    // The body's brought note with the latest start: its slot, its start, whether it still runs.
    let mut last: Option<(usize, f64, bool)> = None;
    let mut own = false;
    for at in 0..ENTRIES {
        let c = clock.entries.at(at);
        if c.used == 0 {
            continue;
        }
        let person = c.id == npc || (alt != 0 && c.id == alt);
        let time = if c.carried != 0 { before } else { now };
        let runs = c.over_tick == 0 && c.whole > 0.0 && time < c.start + c.whole;
        if c.carried == 0 {
            own |= person && runs;
            continue;
        }
        if person && last.is_none_or(|(_, start, _)| c.start > start) {
            last = Some((at, c.start, runs));
        }
        if !runs {
            continue;
        }
        clock.carried_left.set(1);
        if person && (c.whole - length).abs() <= CARRY_SLACK && (found.is_none() || asked == Some(at)) {
            found = Some(at);
        }
    }
    if found.is_none()
        && !own
        && note.is_none_or(|e| e.carried != 0)
        && let Some((at, _, true)) = last
    {
        found = Some(at);
    }
    let Some(from) = found else {
        return false;
    };
    let copy = clock.entries.at(from);
    clock.entries.set_at(from, Entry { used: 0, ..copy });
    let at = entry_find(npc, key, true).expect("made");
    clock.entries.set_at(at, Entry { id: npc, motion: key, used: 1, carried: 0, ..copy });
    clock.carried_taken.fetch_add(1, Ordering::SeqCst);
    true
}

/// Observe X4's answers about `motion` for the body whose Move runs.
pub fn observation_set(object: Opaque, character: u64, motion: u64) {
    let clock = &STATE.clock;
    let mut now = 0.0;
    let npc = c_api::body_npc();
    if clock.observe_on.load(Ordering::SeqCst) == 0
        || clock.clock_on.load(Ordering::SeqCst) == 0
        || c_api::inside() == 0
        || npc == 0
        || !gate::on_frame_thread()
        || !now_read(&mut now)
    {
        return;
    }
    super::load_clock::first(now);
    if carried_take(object, character, motion, now) {
        return;
    }
    let found = note_find(npc, motion_key(motion));
    if let Some(at) = found
        && clock.entries.at(at).observed == 0
    {
        // A noted play (running, spent or without a control yet): as before.
        return;
    }
    let elapsed = x4_answer(ask::ELAPSED, object, character, motion);
    if !(elapsed >= 0.0) || !elapsed.is_finite() {
        return;
    }
    if let Some(at) = found {
        let e = clock.entries.at(at);
        if e.whole > 0.0 {
            let spent = e.over_tick != 0 && gate::tick() > e.over_tick;
            if !spent && elapsed > e.seen {
                // Running, and X4 stepped it forward: exact.
                clock.entries.set_at(at, Entry { start: now - elapsed, seen: elapsed, ..e });
                clock.refined.fetch_add(1, Ordering::SeqCst);
            }
            // Spent: over until a play notes it.
            return;
        }
    }
    let remaining = x4_answer(ask::REMAINING, object, character, motion);
    if !(remaining > 0.0) || !remaining.is_finite() {
        return;
    }
    if gate::tick() == 0 && clock.load_mode.load(Ordering::SeqCst) == 2 {
        clock.load_boot.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let mut start = now - elapsed;
    let mut whole = elapsed + remaining;
    let mut seen = elapsed;
    if let Some((base, duration)) = super::load_clock::note(npc, motion_key(motion), now, start, whole) {
        start = base;
        whole = duration;
        seen = f64::INFINITY;
    }
    let at = match found {
        Some(at) => at,
        None => entry_find(c_api::body_npc(), motion_key(motion), true).expect("made"),
    };
    let e = clock.entries.at(at);
    clock.entries.set_at(at, Entry { start, whole, seen, observed: 1, over_tick: 0, ..e });
    clock.observed.fetch_add(1, Ordering::SeqCst);
}
