//! Attribute a plot mission created outside a slot scope to the slot whose action started it.
//! SIMULATION-AFFECTING: only the replayed action and the issued tick decide which active mission changes.
use x4::{Address, AtomicI64, Cell, Ordering, Row};

use super::active_apply::{active_foreign, active_keep, is_course, mission_owner, mission_present};
use super::c_api;
use super::state::{STATE, count};
use super::types::{ACTOR_WINDOW, EMPTY_GONE, GONE_KEEP, GoneRec, SLOTS_U32};

/// Frame-thread attribution and removal history, read by status and the parity tests.
#[repr(C)]
pub struct Changes {
    /// Last slot to perform an eligible action.
    pub actor: Cell<u32>,
    /// Step at which that action applied.
    pub step: Cell<u64>,
    /// Eligible actions.
    pub noted: AtomicI64,
    /// New missions accepted by an idle slot one.
    pub kept: AtomicI64,
    /// Changes declined by slot one.
    pub refused: AtomicI64,
    /// New missions directed to an actor.
    pub given: AtomicI64,
    /// Missions removed in a script frame.
    pub removed: AtomicI64,
    /// Last two removals, in a ring.
    pub gone: Cell<[GoneRec; GONE_KEEP]>,
}

impl Changes {
    /// All counters and the pending action start empty.
    pub const fn new() -> Self {
        Self {
            actor: Cell::new(0),
            step: Cell::new(0),
            noted: AtomicI64::new(0),
            kept: AtomicI64::new(0),
            refused: AtomicI64::new(0),
            given: AtomicI64::new(0),
            removed: AtomicI64::new(0),
            gone: Cell::new([EMPTY_GONE; GONE_KEEP]),
        }
    }

    /// Reset the pending action and counters when arming, keeping the diagnostic removal history.
    pub fn reset(&self) {
        self.actor.set(0);
        self.step.set(0);
        for counter in [&self.noted, &self.kept, &self.given, &self.refused] {
            counter.store(0, Ordering::SeqCst);
        }
    }
}

/// Only research actions can give a later unowned mission to the acting slot.
pub fn note(slot: u32, kind: Option<&[u8]>) -> bool {
    if !(1..=SLOTS_U32).contains(&slot) || !matches!(kind, Some(b"research" | b"research_cancel")) {
        return false;
    }
    let c = &STATE.changes;
    c.actor.set(slot);
    c.step.set(c_api::issued());
    count(&c.noted);
    true
}

/// A replayed action is eligible through the end of the window and never before its step.
fn eligible(actor: u32, step: u64, now: u64) -> u32 {
    if now >= step && now - step <= ACTOR_WINDOW { actor } else { 0 }
}

/// Which slot receives the new mission, or zero if slot one should keep its existing one.
fn recipient(actor: u32, held: u64) -> u32 {
    if actor == 0 && held == 0 { 1 } else { actor }
}

/// What slot one keeps after its script frame. A course or owned mission never consumes the action.
pub fn keep(manager: Address, was: u64, now: u64) -> u64 {
    if now == was || now == 0 || is_course(now) || mission_owner(now) != 0 {
        return active_keep(manager, 1, was, now);
    }
    let c = &STATE.changes;
    let actor = eligible(c.actor.get(), c.step.get(), c_api::issued());
    c.actor.set(0);
    let valid = was != 0 && mission_present(manager, was) && !active_foreign(1, was) && !is_course(was);
    let held = if valid { was } else { 0 };
    let slot = recipient(actor, held);
    if slot == 1 {
        count(if actor != 0 { &c.given } else { &c.kept });
        return now;
    }
    if slot != 0 {
        STATE.active.set_at(slot as usize, now);
        STATE.course.set_at(slot as usize, 0);
        count(&c.given);
    }
    count(&c.refused);
    held
}

/// Remember which frame removed the active mission, for diagnosis only.
pub fn gone(id: u64) {
    let c = &STATE.changes;
    let index = c.removed.load(Ordering::SeqCst) as usize % GONE_KEEP;
    let mut rec = GoneRec { tick: c_api::issued(), id, ..EMPTY_GONE };
    let name = if c_api::frame_present() != 0 { c_api::frame_name().bytes() } else { None };
    let name = name.filter(|s| !s.is_empty()).unwrap_or(b"-");
    let n = name.len().min(rec.frame.len() - 1);
    rec.frame[..n].copy_from_slice(&name[..n]);
    c.gone.set_at(index, rec);
    count(&c.removed);
}

/// The attribution counters and the two most recent removals, oldest first.
pub fn status(row: &mut Row<'_>) {
    let c = &STATE.changes;
    row.i64("newactive", c.kept.load(Ordering::SeqCst));
    for counter in [&c.refused, &c.given, &c.noted] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
    row.i64("coursemsg", STATE.counts.course_unheard.load(Ordering::SeqCst))
        .append_text("/")
        .append_i64(STATE.counts.course_ended.load(Ordering::SeqCst))
        .append_text("/")
        .append_i64(STATE.counts.course_kept.load(Ordering::SeqCst))
        .append_text("/")
        .append_i64(STATE.counts.order_back.load(Ordering::SeqCst))
        .append_text("/")
        .append_i64(STATE.counts.order_left.load(Ordering::SeqCst));
    let n = c.removed.load(Ordering::SeqCst);
    row.i64("gone_by", n);
    for i in (n - GONE_KEEP as i64).max(0)..n {
        let rec = c.gone.at(i as usize % GONE_KEEP);
        let len = rec.frame.iter().position(|&b| b == 0).unwrap_or(rec.frame.len());
        row.append_text("/").append_u64(rec.tick).append_text(":").append_hex_u64(rec.id);
        row.append_text(":").append_chars(&rec.frame[..len]);
    }
}

/// Actor window and default assignment, independent of machine-local presentation.
#[cfg(test)]
mod tests {
    use super::*;

    /// The upper endpoint is inclusive. A missing or expired action only fills an empty slot.
    #[test]
    fn acting_slot_and_expiry() {
        assert_eq!(eligible(2, 100, 99), 0);
        assert_eq!(eligible(2, 100, 100 + ACTOR_WINDOW), 2);
        assert_eq!(eligible(2, 100, 101 + ACTOR_WINDOW), 0);
        assert_eq!(recipient(0, 0), 1);
        assert_eq!(recipient(0, 42), 0);
        assert_eq!(recipient(1, 42), 1);
        assert_eq!(recipient(SLOTS_U32, 42), SLOTS_U32);
    }
}
