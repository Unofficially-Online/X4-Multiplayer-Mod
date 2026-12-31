//! The deal file (diagnostic: native_gate_path_deal; C: ppar_deal_write). Every N steps the pass as dealt,
//! appended to <census record prefix>deal.txt (binary): "DEAL", the step, tasks and batches, per batch its
//! kind byte and count, per task its portable key, batch, place after the cursor and cheap flag. Pathing
//! thread, after the pass; nothing of the simulation. The file is made new at the first write and appended to
//! at each later one (C held it open: the bytes are the same).
use x4::Address;
use x4::crt::CBlock;
use x4::os::File;

use super::c_api;
use super::state::{DEAL_FAILED, DEAL_NONE, DEAL_OPEN, DEAL_PATH, STATE};
use super::tables_make::{id, job, task};
use crate::perf::pipe_path::early;

/// The census record prefix's room in units (C's MAX_PATH).
const PREFIX_ROOM: usize = 260;
/// The file's name after the prefix, with its terminating 0.
const NAME: [u16; 9] = [
    b'd' as u16,
    b'e' as u16,
    b'a' as u16,
    b'l' as u16,
    b'.' as u16,
    b't' as u16,
    b'x' as u16,
    b't' as u16,
    0,
];
/// The record's head: "DEAL", the step, the tasks, the batches.
const HEAD: usize = 20;
/// One batch's bytes.
const BATCH: usize = 8;
/// One task's bytes.
const TASK: usize = 16;

/// The prefix's first unit is not 0 (C's `world_record_prefix[0]`).
fn prefix_set() -> bool {
    c_api::record_prefix().read::<u16>().is_some_and(|unit| unit != 0)
}

/// The file's path made from the census record prefix (C's memcpy of the prefix, then L"deal.txt").
fn path_made() -> [u16; DEAL_PATH] {
    let mut path = [0u16; DEAL_PATH];
    let at = (c_api::record_prefix_length() as usize).min(PREFIX_ROOM);
    let _ = c_api::record_prefix().read_slice::<u16>(&mut path[..at]);
    path[at..at + NAME.len()].copy_from_slice(&NAME);
    path
}

/// The file to write: made new the first time, appended to later; None when it cannot be (counted by the
/// caller).
fn file() -> Option<File> {
    match STATE.deal_file.get() {
        DEAL_NONE => {
            let path = path_made();
            STATE.deal_path.set(path);
            let made = File::create(&path);
            STATE.deal_file.set(if made.is_some() { DEAL_OPEN } else { DEAL_FAILED });
            made
        }
        DEAL_OPEN => File::open_append(&STATE.deal_path.get()),
        _ => None,
    }
}

/// The pass as dealt into `b` (zeroed, `HEAD + BATCH * batches + TASK * tasks` bytes).
fn fill(b: &mut [u8], tick: u64, tasks: u32, batches: u32) {
    b[..4].copy_from_slice(b"DEAL");
    b[4..12].copy_from_slice(&tick.to_le_bytes());
    b[12..16].copy_from_slice(&tasks.to_le_bytes());
    b[16..20].copy_from_slice(&batches.to_le_bytes());
    let mut p = HEAD;
    for i in 0..batches as usize {
        let j = job(i);
        let kind = u32::from(Address::new(j.batch).load_plain::<u8>());
        b[p..p + 4].copy_from_slice(&kind.to_le_bytes());
        b[p + 4..p + 8].copy_from_slice(&j.count.to_le_bytes());
        p += BATCH;
    }
    for i in 0..tasks {
        let k = task(i);
        let place = i.wrapping_sub(job(usize::from(k.batch)).first) as u16;
        b[p..p + 8].copy_from_slice(&id(i).to_le_bytes());
        b[p + 8..p + 10].copy_from_slice(&k.batch.to_le_bytes());
        b[p + 10..p + 12].copy_from_slice(&place.to_le_bytes());
        b[p + 12] = k.cheap;
        p += TASK;
    }
}

/// One more failed write.
fn failed() {
    STATE.deal_failures.bump();
}

/// Every N steps (native_gate_path_deal = N, a census record prefix set): the pass as dealt, appended to the
/// file.
pub fn deal_write() {
    let every = u64::from(STATE.deal_every.get());
    let tick = early::tick();
    if every == 0 || !tick.is_multiple_of(every) || !prefix_set() {
        return;
    }
    let Some(mut file) = file() else {
        failed();
        return;
    };
    let tasks = STATE.ntasks.get();
    let batches = STATE.pass_batches.get();
    let size = HEAD + BATCH * batches as usize + TASK * tasks as usize;
    let Some(block) = CBlock::<u8>::allocate(size) else {
        failed();
        return;
    };
    let written = block.with_mut(|b| {
        let b = &mut b[..size];
        b.fill(0);
        fill(b, tick, tasks, batches);
        file.write(b)
    });
    if !written {
        failed();
    }
    block.free();
}
