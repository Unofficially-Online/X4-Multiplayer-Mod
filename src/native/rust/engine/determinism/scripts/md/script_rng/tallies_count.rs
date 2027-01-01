//! Per-tick ordinals, tallies and census rows (C's md/script_rng/tallies.h).
use core::sync::atomic::Ordering;

use x4::gate;
use x4::lockstep::mix;

use super::keys_compute::steps;
use super::owners_resolve::fill_ai_name;
use super::state::STATE;
use super::types::*;
use crate::perf::sector_owner::dice;

/// The per-tick ordinal of (owner, stream, detail): 1 for the first scope this tick; 0 when the bounded table is
/// exhausted. A slot of an older epoch is empty, so a new tick clears the table with one increment.
pub fn count_ordinal(owner: u64, stream: u64, detail: u64) -> u64 {
    let stream = mix(stream ^ mix(detail));
    let first = (mix(owner ^ mix(stream)) & (ORDINAL_SLOTS as u64 - 1)) as usize;
    let epoch = STATE.epoch.get();
    for n in 0..PROBES {
        let slot = &STATE.slots[(first + n) & (ORDINAL_SLOTS - 1)];
        if slot.epoch.get() != epoch {
            slot.epoch.set(epoch);
            slot.owner.set(owner);
            slot.stream.set(stream);
            slot.count.set(1);
            return 1;
        }
        if slot.owner.get() == owner && slot.stream.get() == stream {
            slot.count.set(slot.count.get().wrapping_add(1));
            return u64::from(slot.count.get());
        }
    }
    0
}

/// Extend both wake histories for a completed step. Empty steps leave both digests intact.
fn wake_keys(t: &Tally, wakes: u64, ai: u64) -> (u64, u64) {
    if t.entries.get() == 0 {
        return (wakes, ai);
    }
    let tick = t.tick.get();
    let mut h = mix(tick ^ (u64::from(t.phase.get()) << 56));
    for i in SOURCE_EXEC..SOURCES {
        h = mix(h ^ ((u64::from(t.src.at(i as usize)) << 8) | u64::from(i)));
    }
    let exec_outer = t.exec_outer.get();
    let ai =
        if exec_outer != 0 { mix(ai ^ mix(tick ^ t.exec_keyset.get()) ^ u64::from(exec_outer)) } else { ai };
    (mix(wakes ^ mix(h ^ t.keyset.get())), ai)
}

/// Remember the last step that contributed to each digest.
pub fn wake_fold(t: &Tally) {
    if t.entries.get() == 0 {
        return;
    }
    let (wakes, ai) = wake_keys(t, STATE.wake_digest.get(), STATE.ai_digest.get());
    STATE.wake_digest.set(wakes);
    STATE.wake_steps.set(STATE.wake_steps.get().wrapping_add(1));
    STATE.wake_last.copy_from(t);
    if t.exec_outer.get() != 0 {
        STATE.ai_digest.set(ai);
        STATE.ai_steps.set(STATE.ai_steps.get().wrapping_add(1));
        STATE.ai_last.copy_from(t);
    }
}

/// Detect a wake that moved one step even when its final count matches.
#[test]
fn a_shifted_ai_wake_changes_both_digests_after_counts_reconverge() {
    let history = |at| {
        let mut digests = (0, 0);
        for tick in 100..=110 {
            let t = Tally::new();
            t.tick.set(tick);
            t.phase.set(3);
            t.entries.set(2);
            t.src.set_at(6, 2);
            t.keyset.set(mix(tick * 7));
            if tick == at {
                t.entries.set(3);
                t.src.set_at(SOURCE_EXEC as usize, 1);
                t.exec_outer.set(1);
                t.exec_keyset.set(mix(0x6197_6b06));
                t.keyset.set(t.keyset.get().wrapping_add(t.exec_keyset.get()));
            }
            digests = wake_keys(&t, digests.0, digests.1);
        }
        digests
    };
    let a = history(105);
    let b = history(106);
    assert_eq!(a, history(105));
    assert_ne!(a.0, b.0);
    assert_ne!(a.1, b.1);
    assert_eq!(a, wake_keys(&Tally::new(), a.0, a.1));
}

/// Open the tally of `tick` (and of the boot phase) unless it is open: the old one becomes the last, the ordinal
/// table a new epoch (a wrapped epoch clears it).
pub fn count_tick(tick: u64) {
    count_tick_phase(tick, gate::boot_phase() as u32);
}

/// `count_tick` with the boot phase already read by the caller.
#[inline]
pub fn count_tick_phase(tick: u64, phase: u32) {
    if STATE.now.open.get() != 0 && STATE.now.tick.get() == tick && STATE.now.phase.get() == phase {
        return;
    }
    if STATE.now.open.get() != 0 {
        wake_fold(&STATE.now);
        STATE.last.copy_from(&STATE.now);
    }
    STATE.now.clear();
    STATE.now.tick.set(tick);
    STATE.now.phase.set(phase);
    STATE.now.open.set(1);
    STATE.epoch.set(STATE.epoch.get().wrapping_add(1));
    if STATE.epoch.get() == 0 {
        for slot in &STATE.slots {
            slot.owner.set(0);
            slot.stream.set(0);
            slot.count.set(0);
            slot.epoch.set(0);
        }
        STATE.epoch.set(1);
    }
}

/// Write one census row of frame `f` at the next cursor (frame-thread writer).
pub fn count_row(f: &Frame, exit: u64, draws: u32) {
    let index = STATE.cursor.load(Ordering::Relaxed);
    STATE.cursor.store(index.wrapping_add(1), Ordering::Release);
    let row = &STATE.ring[(index as u64 % RING_ROWS as u64) as usize];
    row.tick.set(f.tick.get());
    row.owner.set(f.id.owner.get());
    row.stream.set(f.id.stream.get());
    row.detail.set(f.id.detail.get());
    row.ordinal.set(f.ordinal.get());
    row.key.set(f.key.get());
    row.parent.set(f.parent_key.get());
    row.seed.set(f.seed.get());
    row.exit.set(exit);
    row.caller.set(f.saved.get());
    row.draws.set(draws);
    row.depth.set(f.depth.get());
    row.source.set(f.source.get() as u8);
    row.state.set(f.state.get() as u8);
    row.kind.set(f.id.kind.get() as u8);
    row.instance.set(f.id.instance.get() as u8);
    row.seeded.set(f.seeded.get() as u8);
    row.why.set(f.why.get() as u8);
    row.name.set(f.id.name.get());
    row.pc_begin.set(f.pc_begin.get());
    row.pc_end.set(f.pc_end.get());
    row.range_begin.set(f.range_begin.get());
    row.range_end.set(f.range_end.get());
}

/// The desync ring keeps the AI entries that consumed random words: outer runs, and a script's interrupt handlers
/// wherever they ran, inside their own script's run too: a handler that only one PC runs is what most unlike draws
/// behind a late join came from.
pub fn draw_entry(draws: u32, source: u32, state: u32, kind: u32) -> bool {
    draws != 0
        && kind == KIND_AI
        && ((source == SOURCE_EXEC && state == STATE_OUTER)
            || (source == SOURCE_RANGE && matches!(state, STATE_OUTER | STATE_CHILD | STATE_SAME)))
}

/// Include only outer AI runs and interrupt handlers which consumed at least one draw.
#[test]
fn draw_ring_keeps_outer_runs_and_handlers_that_drew() {
    assert!(draw_entry(11, SOURCE_EXEC, STATE_OUTER, KIND_AI));
    assert!(!draw_entry(0, SOURCE_EXEC, STATE_OUTER, KIND_AI));
    assert!(!draw_entry(5, SOURCE_EXEC, STATE_CHILD, KIND_AI));
    assert!(!draw_entry(5, SOURCE_EVENT, STATE_OUTER, KIND_AI));
    assert!(!draw_entry(5, SOURCE_EXEC, STATE_OUTER, KIND_MD));
    assert!(draw_entry(2, SOURCE_RANGE, STATE_OUTER, KIND_AI));
    assert!(draw_entry(2, SOURCE_RANGE, STATE_CHILD, KIND_AI));
    assert!(!draw_entry(0, SOURCE_RANGE, STATE_OUTER, KIND_AI));
    assert!(draw_entry(2, SOURCE_RANGE, STATE_SAME, KIND_AI));
    assert!(!draw_entry(2, SOURCE_RANGE, STATE_NESTED_UNKEYED, KIND_AI));
    assert!(!draw_entry(2, SOURCE_RANGE, STATE_OUTER, KIND_MD));
}

/// How often X4 drew in the scope `f`, whose word is `exit` at its end. None are counted where the word is laid anew behind
/// every action (`dice`): no steps lead from its first word to its last one, and all `STEP_LIMIT` would be tried in vain.
pub fn draws_of(f: &Frame, exit: u64) -> u32 {
    if dice::are_laid() { 0 } else { steps(f.seed.get(), exit) }
}

/// What the desync ring's row of the scope `f` says of its draws, `draws` of which were counted; None: it gets none. Where the
/// word is laid anew behind every action it has the scripts every PC runs, and their handlers without a draw, too (`dice`).
pub fn ring_draws(f: &Frame, draws: u32) -> Option<u32> {
    let (source, state, kind) = (f.source.get(), f.state.get(), f.id.kind.get());
    if !dice::are_laid() {
        return draw_entry(draws, source, state, kind).then_some(draws);
    }
    let drew = dice::drawn_in(f.depth.get())?;
    let counts = if source == SOURCE_RANGE { drew.max(1) } else { drew };
    if !draw_entry(counts, source, state, kind) {
        return None;
    }
    dice::note_row(f.id.owner.get(), f.id.detail.get());
    Some(drew)
}

/// Tally a keyed scope that owned its stream: its kind, its draws and its key; a row when rows are on.
pub fn count_keyed(f: &Frame, exit: u64) {
    let draws = draws_of(f, exit);
    let state = f.state.get();
    if state == STATE_OUTER {
        STATE.now.outer.bump();
    } else {
        STATE.now.child.bump();
    }
    if draws == u32::MAX {
        STATE.now.unknown.bump();
        STATE.draws_unknown.bump();
    } else {
        let d = u64::from(draws);
        STATE.now.draws.set(STATE.now.draws.get().wrapping_add(d));
        STATE.draws.set(STATE.draws.get().wrapping_add(d));
    }
    let key = f.key.get();
    let mixed_key = mix(key);
    STATE.now.keyset.set(STATE.now.keyset.get().wrapping_add(mixed_key));
    let source = f.source.get();
    if source == SOURCE_EXEC && state == STATE_OUTER {
        STATE.now.exec_outer.bump();
        STATE.now.exec_keyset.set(STATE.now.exec_keyset.get().wrapping_add(mixed_key));
    }
    STATE.now.drawset.set(
        STATE.now.drawset.get().wrapping_add(mix(key ^ u64::from(draws).wrapping_mul(0x9e37_79b9_7f4a_7c15))),
    );
    let kept = if STATE.draw_ring.get() != 0 { ring_draws(f, draws) } else { None };
    if STATE.rows.get() != 0 || kept.is_some() {
        if f.id.kind.get() == KIND_AI && f.id.name.at(0) == 0 {
            fill_ai_name(&f.id);
        }
        count_row(f, exit, kept.unwrap_or(draws));
    }
}

/// Option 1: an outermost unkeyed scope ran on the natural word; its row is census evidence only, outside every
/// tally.
pub fn count_unkeyed(f: &Frame, exit: u64) {
    if STATE.rows.get() == 0 {
        return;
    }
    STATE.unkeyed_rows.bump();
    count_row(f, exit, draws_of(f, exit));
}
