//! Diagnostic rows (native_gate_view_rows, off by default): one row each time an object's level changes, with
//! who asked; and a table of every evaluation's caller. Compare two clients' rows to find a level that differs.
use x4::data::component;
use x4::own_trim::{self, WALKS};
use x4::{Component, Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::*;

/// A return address that is absent.
const NO_FRAME: u32 = u32::MAX;
/// Frames the trigger search looks at: 24 above SetAttention, then the chain.
const TRIGGER_STACK: usize = 24 + ROW_CHAIN;
/// The seen table's hash: Fibonacci hashing of the object's address (ours).
const SEEN_MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;
/// Bits the hash keeps: 64 - 46 = 18 (the table's size).
const SEEN_SHIFT: u32 = 46;

/// Who asked for this evaluation: the first X4 return address above SetAttention; with `chain`, also the next
/// return addresses above it (NO_FRAME where absent). Stack windows: same arithmetic as C.
pub fn trigger_read(mut chain: Option<&mut [u32]>) -> u32 {
    let mut frames = [0u32; TRIGGER_STACK];
    let found = x4::stack::capture_rvas(1, &mut frames);
    let mut trigger = NO_FRAME;
    let mut filled = 0;
    if let Some(chain) = chain.as_deref_mut() {
        chain.fill(NO_FRAME);
    }
    for &rva in &frames[..found] {
        if component::range::SET_ATTENTION.holds(rva) {
            continue;
        }
        if trigger == NO_FRAME {
            trigger = rva;
            if chain.is_none() {
                break;
            }
            continue;
        }
        match chain.as_deref_mut() {
            Some(chain) if filled < chain.len() => {
                chain[filled] = rva;
                filled += 1;
            }
            _ => break,
        }
    }
    trigger
}

/// Frames of the short walk: the gate's own between the evaluation and SetAttention, SetAttention's, and the next two.
const NEAR_STACK: usize = 14;

/// The first two of `frames` outside SetAttention, innermost first; None when the window ends before the second.
fn first_two(frames: &[u32]) -> Option<(u32, u32)> {
    let mut outside = frames.iter().copied().filter(|&rva| !component::range::SET_ATTENTION.holds(rva));
    Some((outside.next()?, outside.next()?))
}

/// The trigger and its own caller (`trigger_read`'s answer and the first of its chain) from one short walk; the long
/// one when the short one does not reach them (X4MP_OWN_TRIM part 2).
pub fn asker_read() -> (u32, u32) {
    let mut near = [0u32; NEAR_STACK];
    let found = x4::stack::capture_rvas(1, &mut near);
    if let Some(asker) = first_two(&near[..found]) {
        return asker;
    }
    own_trim::left(WALKS);
    let mut chain = [0u32; 1];
    (trigger_read(Some(&mut chain)), chain[0])
}

/// The trigger alone (C's view_row_trigger).
pub fn trigger_get() -> u32 {
    trigger_read(None)
}

/// A row when the object's level (and in 'observe' its camera level) differs from its last evaluation.
pub fn row_log(object: Option<Component>, level: i32, camera: i32) {
    if x4::gate::loading() {
        return; // loading evaluations are not compared
    }
    if !STATE.rows.started.is_set() {
        STATE.rows.seen.fill(SeenObject::EMPTY);
        STATE.rows.started.set(true);
    }
    let Some(at) = seen_find(object) else {
        STATE.rows.full.bump();
        return;
    };
    let seen = STATE.rows.seen.at(at);
    if seen.object == object && seen.level == level && seen.camera == camera {
        return;
    }
    STATE.rows.seen.set_at(at, SeenObject { object, level, camera });
    let mut row = ChangeRow::EMPTY;
    row.tick = x4::gate::tick();
    row.level = level;
    row.camera = camera;
    row.vtable = NO_FRAME;
    row.trigger = trigger_read(Some(&mut row.chain));
    let mut klass = c_api::world_key_none();
    if let Some(vtable) = object.and_then(|object| object.vtable_rva()) {
        row.vtable = vtable;
    }
    if let Some(runtime) = object.and_then(Component::runtime_id).filter(|&runtime| runtime != 0) {
        row.key = c_api::world_identity_key(runtime, &mut klass);
    }
    row.klass = klass as u8;
    let index = STATE.rows.count.fetch_add(1, Ordering::SeqCst);
    STATE.rows.ring.set_at((index as u64 % ROWS_KEPT as u64) as usize, row);
}

/// The object's entry in the seen table (its own or the free one where it goes); None when the table is full.
fn seen_find(object: Option<Component>) -> Option<usize> {
    let identity = super::attention_compute::address_of(object).value() as u64;
    let start = (identity.wrapping_mul(SEEN_MULTIPLIER) >> SEEN_SHIFT) as usize & (OBJECTS_REMEMBERED - 1);
    probe(start, |at| {
        let seen = STATE.rows.seen.at(at).object;
        seen.is_none() || seen == object
    })
}

/// A full or clustered table must not turn every diagnostic row into a scan of the whole table.
fn probe(mut at: usize, mut accepts: impl FnMut(usize) -> bool) -> Option<usize> {
    for _ in 0..1024 {
        if accepts(at) {
            return Some(at);
        }
        at = (at + 1) & (OBJECTS_REMEMBERED - 1);
    }
    None
}

/// Row `index` as text (gate.view_points_row); false when there is none yet.
pub fn row_text_write(index: u64, row: &mut Row<'_>) -> bool {
    let count = STATE.rows.count.load(Ordering::SeqCst);
    if index as i64 >= count {
        return false;
    }
    if count > ROWS_KEPT as i64 && index < (count - ROWS_KEPT as i64) as u64 {
        row.append_text("index=").append_u64(index).append_text(" evicted=1");
        return true;
    }
    let change = STATE.rows.ring.at((index % ROWS_KEPT as u64) as usize);
    row.append_text("index=")
        .append_u64(index)
        .append_text(" tick=")
        .append_u64(change.tick)
        .append_text(" key=")
        .append_hex64(change.key)
        .append_text(" klass=")
        .append_uint(u32::from(change.klass))
        .append_text(" vtable=")
        .append_hex_digits(change.vtable, 8)
        .append_text(" level=")
        .append_int(change.level)
        .append_text(" camera=")
        .append_int(change.camera)
        .append_text(" trigger=")
        .append_hex_digits(change.trigger, 8)
        .append_text(" chain=")
        .append_hex_digits(change.chain[0], 8)
        .append_text(",")
        .append_hex_digits(change.chain[1], 8)
        .append_text(",")
        .append_hex_digits(change.chain[2], 8)
        .append_text(",")
        .append_hex_digits(change.chain[3], 8);
    for &link in &change.chain[4..] {
        row.append_text(",").append_hex_digits(link, 8);
    }
    true
}

/// Counts one evaluation by its trigger and the trigger's own caller (kept sorted; past the table: other).
pub fn callers_count(trigger: u32, caller: u32) {
    let count = STATE.rows.caller_count.get() as usize;
    let mut at = 0;
    while at < count {
        let pair = STATE.rows.callers.at(at);
        if !(pair.trigger < trigger || (pair.trigger == trigger && pair.caller < caller)) {
            break;
        }
        at += 1;
    }
    if at < count {
        let pair = STATE.rows.callers.at(at);
        if pair.trigger == trigger && pair.caller == caller {
            STATE.rows.callers.set_at(at, CallerPair { count: pair.count.wrapping_add(1), ..pair });
            return;
        }
    }
    if count == CALLER_PAIRS {
        STATE.rows.caller_other.bump();
        return;
    }
    for later in (at + 1..=count).rev() {
        STATE.rows.callers.set_at(later, STATE.rows.callers.at(later - 1));
    }
    STATE.rows.callers.set_at(at, CallerPair { trigger, caller, count: 1 });
    STATE.rows.caller_count.bump();
}

/// Counts this evaluation's caller pair (not while loading).
pub fn caller_log() {
    if x4::gate::loading() {
        return; // loading evaluations are not compared
    }
    let mut chain = [0u32; 4];
    let trigger = trigger_read(Some(&mut chain));
    if own_trim::compares(WALKS) {
        own_trim::compared(WALKS, asker_read() == (trigger, chain[0]));
    }
    callers_count(trigger, chain[0]);
}

/// The callers table as text, at least "-"; it stops before a pair that would not fit.
pub fn callers_text_write(out: &mut [u8]) {
    let capacity = out.len();
    let mut written = 0;
    out[0] = b'-';
    out[1] = 0;
    for at in 0..STATE.rows.caller_count.get() as usize {
        let pair = STATE.rows.callers.at(at);
        let mut item = [0u8; 48];
        let mut row = Row::begin(&mut item);
        if written != 0 {
            row.append_text(",");
        }
        row.append_hex(pair.trigger)
            .append_text("/")
            .append_hex(pair.caller)
            .append_text(":")
            .append_u64(pair.count);
        let length = row.finish();
        if length == 0 || written + length + 1 > capacity {
            break;
        }
        let copied = length.min(item.len() - 1);
        out[written..written + copied].copy_from_slice(&item[..copied]);
        out[written + copied] = 0;
        written += length;
    }
}

/// gate.view_points_rows(): turns the rows on (after arming, on the frame thread).
pub fn rows_arm() -> bool {
    if !STATE.installed.is_set() || !x4::gate::on_frame_thread() {
        return false;
    }
    if !STATE.rows_armed.is_set() {
        STATE.rows.seen.fill(SeenObject::EMPTY);
        STATE.rows.count.store(0, Ordering::SeqCst);
        STATE.rows.full.set(0);
        STATE.rows.started.set(false);
        STATE.rows.caller_count.set(0);
        STATE.rows.caller_other.set(0);
        STATE.rows_armed.set(true);
    }
    true
}

#[cfg(test)]
mod asker_tests {
    use super::{component, first_two};

    /// SetAttention's own frames do not count, wherever they are; a window that ends too early has no answer.
    #[test]
    fn the_first_two_frames_outside_set_attention() {
        let own = component::function::SET_ATTENTION.rva;
        assert_eq!(first_two(&[own, 0x10, own + 1, 0x20, 0x30]), Some((0x10, 0x20)));
        assert_eq!(first_two(&[0x10, 0x20]), Some((0x10, 0x20)));
        assert_eq!((first_two(&[]), first_two(&[own, 0x10]), first_two(&[own, own])), (None, None, None));
    }
}

#[cfg(test)]
mod probe_tests {
    use super::{OBJECTS_REMEMBERED, probe};

    /// Check wraparound on the last allowed probe and reject a match one slot later.
    #[test]
    fn last_probe_wraps_and_the_next_slot_is_not_read() {
        assert_eq!(probe(OBJECTS_REMEMBERED - 1, |i| i == 1022), Some(1022));
        let mut reads = 0;
        let found = probe(OBJECTS_REMEMBERED - 1, |i| {
            reads += 1;
            i == 1023
        });
        assert_eq!((found, reads), (None, 1024));
    }
}
