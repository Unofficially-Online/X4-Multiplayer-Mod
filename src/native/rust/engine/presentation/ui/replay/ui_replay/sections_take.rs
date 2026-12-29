//! This tick's section of the queued events that fit (C's uirep_take, uirep_take_fill and uirep_take_room,
//! ui_replay/section.h).
use x4::Ordering;

use super::c_api;
use super::events_push::{is_early, queue_index};
use super::refusals_note;
use super::state::STATE;
use super::types::{EVENT_FIT, EVENT_MAX, EVENTS_MAX, Event, HEAD, VERSION, op};

/// Which take (C's UIREP_TAKE_*).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A step's section as before.
    Step,
    /// A step's section whose build parts grow into the room (the mux's last pass).
    Fill,
    /// Only the size of the section a step would take; nothing is taken (the mux's first pass).
    Room,
}

/// Drop the queue's head event.
fn drop_head() {
    STATE.queue_head.set(queue_index(STATE.queue_head.get(), 1) as u32);
    STATE.queue_count.drop_one();
}

/// A build part at its take grows into the section's room (C's uirep_part_grow): the front of `next` moves into
/// `event`, up to EVENT_MAX bytes and `room`. The bytes moved, 0 = none.
pub fn part_grow(event: &mut Event, next: &mut Event, head: usize, room: usize) -> usize {
    // `next` is the following part of the event's own batch; `room` is the longest `event` may be in the section.
    // Every part keeps its index, its batch's part count and at least one byte, so the parts and the bytes every
    // client joins stay the same; `head` is the parts' head (3, or 5 for long transfers).
    let (length, after) = (usize::from(event.length), usize::from(next.length));
    if (head != 3 && head != 5)
        || u32::from(event.op) != op::BUILD_PART
        || u32::from(next.op) != op::BUILD_PART
        || length <= head
        || after <= head + 1
        || length >= EVENT_MAX
        || room <= length
    {
        return 0;
    }
    let w = (head - 1) / 2; // seq, then index and count of w bytes each
    let number = |data: &[u8]| (0..w).fold(0usize, |n, i| n | usize::from(data[1 + i]) << (8 * i));
    if event.data[0] != next.data[0]
        || event.data[1 + w..1 + 2 * w] != next.data[1 + w..1 + 2 * w]
        || number(&next.data) != number(&event.data) + 1
    {
        return 0; // not the next part of the same batch
    }
    let moved = (EVENT_MAX - length).min(room - length).min(after - head - 1);
    event.data[length..length + moved].copy_from_slice(&next.data[head..head + moved]);
    next.data.copy_within(head + moved..after, head);
    event.length = (length + moved) as u8;
    next.length = (after - moved) as u8;
    moved
}

/// Write this tick's section into `out` (at most `out.len()` bytes, the budget): its length, 0 = nothing this tick
/// (an empty queue, this slot absent at `tick`, or no room).
pub fn take(tick: u64, out: &mut [u8]) -> u32 {
    let budget = out.len();
    take_as(tick, budget, Some(out), Mode::Step)
}

/// As take, with the build parts grown into the room (C's uirep_take_fill).
pub fn take_fill(tick: u64, out: &mut [u8]) -> u32 {
    let budget = out.len();
    take_as(tick, budget, Some(out), Mode::Fill)
}

/// The size of the section take would write within `budget`; nothing is taken (C's uirep_take_room).
pub fn take_room(tick: u64, budget: usize) -> u32 {
    take_as(tick, budget, None, Mode::Room)
}

/// The take of `mode` within `budget` bytes into `out` (None: the size only, nothing taken): its length, 0 = none.
fn take_as(tick: u64, budget: usize, mut out: Option<&mut [u8]>, mode: Mode) -> u32 {
    // a hold nobody closed goes out as it is (presentation/ui/menus/ui_bulk)
    c_api::bulk_take_check(tick);
    if STATE.queue_count.get() == 0 || is_early() {
        return 0; // early: a mod's calls wait for the window
    }
    if !c_api::own_slot_present(tick) {
        // absent (hot join): queued until the handover
        STATE.waits.fetch_add(1, Ordering::SeqCst);
        return 0;
    }
    // an event at the head that no tick has room for is given up, with a refusal row, instead of holding
    // everything behind it for good
    while STATE.queue_count.get() != 0
        && usize::from(STATE.queue.at(STATE.queue_head.get() as usize).length) > EVENT_FIT
    {
        let head = STATE.queue.at(STATE.queue_head.get() as usize);
        refusals_note::note(refusals_note::op_name(u32::from(head.op)), x4::CText::of(c"never_fits"));
        drop_head();
    }
    if STATE.queue_count.get() == 0 {
        return 0;
    }
    let part_head = if mode == Mode::Fill { c_api::build_part_head() as usize } else { 0 };
    let (mut at, mut count) = (HEAD, 0usize);
    while count < STATE.queue_count.get() as usize && count < EVENTS_MAX {
        let index = queue_index(STATE.queue_head.get(), count);
        let mut event = STATE.queue.at(index);
        let length = usize::from(event.length);
        if at + 2 + length > budget {
            break;
        }
        if mode == Mode::Fill && count + 1 < STATE.queue_count.get() as usize {
            let following = queue_index(STATE.queue_head.get(), count + 1);
            let mut next = STATE.queue.at(following);
            if part_grow(&mut event, &mut next, part_head, budget - at - 2) != 0 {
                STATE.queue.set_at(index, event);
                STATE.queue.set_at(following, next);
            }
        }
        let length = usize::from(event.length);
        if let Some(out) = out.as_deref_mut() {
            out[at] = event.op;
            out[at + 1] = event.length;
            out[at + 2..at + 2 + length].copy_from_slice(&event.data[..length]);
        }
        at += 2 + length;
        count += 1;
    }
    if count == 0 {
        STATE.waits.fetch_add(1, Ordering::SeqCst);
        return 0;
    }
    let Some(out) = out else {
        return at as u32; // its size: the events stay queued
    };
    out[0] = VERSION;
    out[1] = tick as u8;
    out[2] = (tick >> 8) as u8;
    out[3] = count as u8;
    STATE.queue_head.set(queue_index(STATE.queue_head.get(), count) as u32);
    STATE.queue_count.set(STATE.queue_count.get() - count as u32);
    STATE.taken.fetch_add(count as i64, Ordering::SeqCst);
    at as u32
}

#[cfg(test)]
mod grow_tests {
    use super::*;

    /// A long batch's part (head 5) of `n` bytes: sequence 7, index `index` of 120 parts, data from `first`.
    fn part(index: usize, n: usize, first: u8) -> Event {
        let mut event = Event { op: op::BUILD_PART as u8, length: n as u8, data: [0; EVENT_MAX] };
        event.data[..5].copy_from_slice(&[7, index as u8, (index >> 8) as u8, 120, 0]);
        for (i, b) in event.data[5..n].iter_mut().enumerate() {
            *b = first.wrapping_add(i as u8);
        }
        event
    }

    /// A part grows from the next part of its batch; the bytes joined from both stay the same.
    #[test]
    fn a_part_grows_from_the_next_part_of_its_batch_and_the_joined_bytes_stay() {
        let (mut a, mut b) = (part(0, 160, 0), part(1, 160, 155));
        let mut joined = [0u8; 310];
        joined[..155].copy_from_slice(&a.data[5..160]);
        joined[155..].copy_from_slice(&b.data[5..160]);
        // budget 236: the event may be 230 bytes; EVENT_MAX caps it at 200
        assert_eq!(part_grow(&mut a, &mut b, 5, 230), 40);
        assert_eq!((a.length, b.length), (200, 120));
        assert!(a.data[5..200].iter().chain(b.data[5..120].iter()).eq(joined.iter()));
        // the donor keeps one byte: index and count stay
        let (mut c, mut d) = (part(4, 10, 0), part(5, 8, 9));
        assert_eq!(part_grow(&mut c, &mut d, 5, 200), 2);
        assert_eq!((c.length, d.length, d.data[1], d.data[3]), (12, 6, 5, 120));
    }

    /// No room, another batch, another family or a gap between the parts: nothing moves.
    #[test]
    fn no_room_another_batch_another_family_or_a_gap_move_nothing() {
        let (mut a, mut b) = (part(0, 160, 0), part(1, 160, 0));
        assert_eq!(part_grow(&mut a, &mut b, 5, 160), 0); // today's room: today's cut
        let mut other = part(1, 160, 0);
        other.data[0] = 8; // another batch's sequence
        assert_eq!(part_grow(&mut a, &mut other, 5, 230), 0);
        let mut gap = part(2, 160, 0);
        assert_eq!(part_grow(&mut a, &mut gap, 5, 230), 0);
        let mut call = part(1, 160, 0);
        call.op = op::LUA_CALL as u8; // another family's event is never touched
        assert_eq!(part_grow(&mut a, &mut call, 5, 230), 0);
        assert_eq!((a.length, call.length), (160, 160));
        assert_eq!(part_grow(&mut a, &mut b, 0, 230), 0); // no build module: no head
    }
}
