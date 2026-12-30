//! The open batch out as parts through the replay's queue, all of them or none (C's uibuild_flush), and the close
//! before another family's event (uibuild_before_push). Nothing ran anywhere when a batch is dropped.
use core::sync::atomic::Ordering::SeqCst;

use x4::CText;

use super::c_api;
use super::refusal_note::{note, open_reset};
use super::state::STATE;
use super::types::{BATCH_MAX, EVENT_MAX, HEAD, OP_PART, PART_DATA, PART_HEAD, PARTS_MAX, VERSION};

/// The open batch goes out: true when every part was pushed; false when there was nothing, a flush runs already,
/// or the batch was dropped (too long, no room in the queue, a part refused).
pub fn flush() -> bool {
    if STATE.open_records.get() == 0 || STATE.flushing.get() != 0 {
        return false;
    }
    if !STATE.open_sale.get().ready(STATE.open_records.get()) {
        note(CText::of(c"SellPlayerShip"), CText::of(c"incomplete_sale"));
        STATE.dropped.fetch_add(1, SeqCst);
        open_reset();
        STATE.seq.set(STATE.seq.get().wrapping_add(1));
        return false;
    }
    let length = STATE.open_length.get() as usize;
    let total = HEAD + length;
    let parts = total.div_ceil(PART_DATA);
    let records = STATE.open_records.get() as u8;
    STATE.batch.with_mut(|batch| {
        batch[0] = VERSION;
        batch[1] = records;
        STATE.open.with_mut(|open| batch[HEAD..total].copy_from_slice(&open[..length]));
    });
    let why = if parts > PARTS_MAX || total > BATCH_MAX {
        Some(c"too_long")
    } else if (c_api::queue_room() as usize) < parts {
        Some(c"queue_full")
    } else {
        None
    };
    if let Some(why) = why {
        note(CText::of(c"batch"), CText::of(why));
        STATE.dropped.fetch_add(1, SeqCst);
        open_reset();
        STATE.seq.set(STATE.seq.get().wrapping_add(1));
        return false;
    }
    STATE.flushing.set(1);
    let pushed = parts_push(parts, total);
    STATE.flushing.set(0);
    if pushed != parts {
        note(CText::of(c"batch"), CText::of(if pushed != 0 { c"torn" } else { c"refused" }));
        STATE.dropped.fetch_add(1, SeqCst);
    } else {
        STATE.batches_out.fetch_add(1, SeqCst);
        STATE.parts_out.fetch_add(parts as i64, SeqCst);
    }
    open_reset();
    STATE.seq.set(STATE.seq.get().wrapping_add(1));
    pushed == parts
}

/// The batch's `parts` parts of `total` bytes into the queue, in order, until one is refused: the parts pushed.
fn parts_push(parts: usize, total: usize) -> usize {
    let mut pushed = 0;
    for index in 0..parts {
        let mut part = [0u8; EVENT_MAX];
        let at = index * PART_DATA;
        let n = (total - at).min(PART_DATA);
        part[0] = STATE.seq.get();
        part[1] = index as u8;
        part[2] = parts as u8;
        STATE.batch.with_mut(|batch| part[PART_HEAD..PART_HEAD + n].copy_from_slice(&batch[at..at + n]));
        if c_api::push_part(&part[..PART_HEAD + n]) == 0 {
            break;
        }
        pushed += 1;
    }
    pushed
}

/// The head of this module's parts: seq, index and count, one byte each (the short format; long transfers are
/// refused at arming here). The replay's take grows a part into a section's room by it (C's uibuild_part_head).
pub fn part_head() -> u32 {
    PART_HEAD as u32
}

/// Before the replay queues event `op`: an event of another family closes the open batch first (call order across
/// families).
pub fn before_push(op: u32) {
    if op != OP_PART && STATE.open_records.get() != 0 && STATE.flushing.get() == 0 {
        flush();
    }
}
