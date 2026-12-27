//! How a question ends that a filter kept out. X4's SetAttention(object, 1) asks for the object's level (our hook)
//! and stops when the object has that level, but only behind a second comparison: is the object active at this
//! level? Slot 689 answers with what the nearest ship or zone above stored when its own level was last set, slot
//! 688 works it out now. Where the two differ, X4 tells the object anew as if its level had changed: a landing pad
//! then takes its bodies down and makes them again, with a new shared number.
//! A question objects_filter kept out came from one PC's camera or menus, so that PC alone did all this: the map
//! was shut beside a pad whose zone had gone far away, and the players' worlds parted in that step. The filters'
//! answer 'keep your level' was only half of one. Here X4's second call is ours too, and for a kept question it
//! gets slot 689's answer again: the two agree and SetAttention ends, as if nobody had asked. Every other question
//! gets X4's own answer; the next one the simulation asks tells the object, in the same step on every PC.
use core::sync::atomic::{AtomicU32, AtomicU64};

use x4::c::c_int;
use x4::data::{component, sector};
use x4::facts::Slot;
use x4::{Address, Component, Ordering, Row, ThreadLocal, call};

use super::c_api;
use super::types::*;

/// X4's answer to "is it active at this level?" (slots 688 and 689): the object, the level, whose parents are asked
/// (0: the simulation's, 1: the picture's). X4 compares the low byte.
type ActiveRule = extern "C" fn(Component, c_int, c_int) -> u8;

/// The object of this thread's kept question, until its SetAttention ends (null: none).
static KEPT: ThreadLocal<Address> = ThreadLocal::new(Address::NULL);
/// Kept questions that ended here.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Those of them X4 would have told the object anew for.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// The last such object: the step.
static LAST_TICK: AtomicU64 = AtomicU64::new(0);
/// The last such object: its runtime ID.
static LAST_ID: AtomicU64 = AtomicU64::new(0);
/// The last such object: its level.
static LAST_LEVEL: AtomicU32 = AtomicU32::new(0);

/// A new question on this thread: none is kept yet.
pub fn question_start() {
    KEPT.set(Address::NULL);
}

/// A filter answers this thread's question with the level the object has; gives that level back.
pub fn question_kept(object: Option<Component>, level: c_int) -> c_int {
    KEPT.set(object.map_or(Address::NULL, Address::of));
    level
}

/// X4's call of slot 688 from SetAttention, redirected here (C's view_active_answer). Any thread.
pub fn active_hook(object: Option<Component>, level: c_int, picture: c_int) -> u8 {
    let object = object.expect("the object X4 passed");
    let now = answer_live(object, component::slot::ACTIVE_AT, level, picture);
    if KEPT.get() != Address::of(object) {
        return now;
    }
    KEPT.set(Address::NULL);
    let stored = answer_live(object, component::slot::STORED_ACTIVE, level, picture);
    ENDED.fetch_add(1, Ordering::Relaxed);
    if stored != now {
        UNLIKE.fetch_add(1, Ordering::Relaxed);
        LAST_TICK.store(x4::gate::tick(), Ordering::Relaxed);
        LAST_ID.store(object.runtime_id().unwrap_or(0), Ordering::Relaxed);
        LAST_LEVEL.store(level as u32, Ordering::Relaxed);
    }
    stored
}

/// The object's own answer, called as X4's SetAttention calls it.
fn answer_live(object: Component, slot: Slot, level: c_int, picture: c_int) -> u8 {
    let rule = call::vtable_entry_of_live::<ActiveRule>(object.ptr().cast(), slot);
    rule(object, level, picture)
}

/// At arming: the counters start from zero.
pub fn counts_reset() {
    for counter in [&ENDED, &UNLIKE, &LAST_TICK, &LAST_ID] {
        counter.store(0, Ordering::Relaxed);
    }
    LAST_LEVEL.store(0, Ordering::Relaxed);
}

/// Appends kept_ends=ended/unlike[@step:object:level] (this PC's own: its camera asked) and owed=.
pub fn status_write(row: &mut Row<'_>) {
    let mark = row.mark();
    row.u64("kept_ends", ENDED.load(Ordering::Relaxed));
    row.append_text("/").append_u64(UNLIKE.load(Ordering::Relaxed));
    if UNLIKE.load(Ordering::Relaxed) != 0 {
        row.append_text("@").append_u64(LAST_TICK.load(Ordering::Relaxed));
        row.append_text(":").append_hex_u64(LAST_ID.load(Ordering::Relaxed));
        row.append_text(":").append_uint(LAST_LEVEL.load(Ordering::Relaxed));
    }
    row.keep_whole_or_clear(mark, 0);
    owed_write(row);
}

/// Appends owed=slot:count:object:level:stored:now,..: around each player, up to the sector, the objects X4 would
/// tell anew at the next question, and the innermost of them. The same on every PC, or their worlds have parted.
fn owed_write(row: &mut Row<'_>) {
    let mark = row.mark();
    row.key("owed");
    let mut any = false;
    for slot in 1..=c_api::PILOT_SLOTS {
        let (count, first) = owed_find(c_api::slot_parent(slot));
        let Some(first) = first else { continue };
        if any {
            row.append_text(",");
        }
        any = true;
        row.append_uint(slot).append_text(":").append_uint(count);
        row.append_text(":").append_hex_u64(first.id);
        row.append_text(":").append_int(first.level);
        row.append_text(":").append_uint(u32::from(first.stored));
        row.append_text(":").append_uint(u32::from(first.now));
    }
    if !any {
        row.append_text("-");
    }
    row.keep_whole_or_clear(mark, 0);
}

/// An object whose two answers differ.
struct Owed {
    /// Its runtime ID.
    id: u64,
    /// Its level.
    level: c_int,
    /// Slot 689's answer.
    stored: u8,
    /// Slot 688's answer.
    now: u8,
}

/// From `place` up to its sector: how many objects' two answers differ, and the innermost one.
fn owed_find(place: Option<Component>) -> (u32, Option<Owed>) {
    let mut count = 0;
    let mut first = None;
    let mut link = place;
    for _ in 0..CHAIN_DEPTH {
        let Some(object) = link else { break };
        if object.is_class(sector::CLASS_ID) != Some(false) {
            break;
        }
        if object.in_universe().is_some_and(|inside| inside != 0)
            && let Some(level) = object.attention()
            && let Some(stored) = answer_guarded(object, component::slot::STORED_ACTIVE, level)
            && let Some(now) = answer_guarded(object, component::slot::ACTIVE_AT, level)
            && stored != now
        {
            count += 1;
            first = first.or(Some(Owed { id: object.runtime_id().unwrap_or(0), level, stored, now }));
        }
        link = object.parent();
    }
    (count, first)
}

/// The object's answer for its simulation parents, its function read with the guard; None: unreadable.
fn answer_guarded(object: Component, slot: Slot, level: c_int) -> Option<u8> {
    let rule = call::vtable_entry::<ActiveRule>(object, slot)?;
    Some(rule(object, level, 0))
}
