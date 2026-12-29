//! Observe an idle worker and, at boot, reset or hold it under its ready lock.
use x4::Address;
use x4::data::gravidar;

use super::c_api as c;
use super::types::{ENTRIES, Mode, STRIDE, Sample, Unavailable};
use super::worker_bind::frame_ok;
use super::x4_needs::ready_lock;

/// Both vector bounds in a single guarded read, then the count of complete slots.
pub fn list(worker: Address, limit: usize) -> Option<([usize; 2], usize)> {
    let bounds @ [begin, end] = worker.offset(gravidar::SECTOR_LIST).read::<[usize; 2]>()?;
    let bytes = end.checked_sub(begin)?;
    let count = bytes / STRIDE;
    if !bytes.is_multiple_of(STRIDE) || (begin == 0 && end != 0) || count > limit {
        return None;
    }
    Some((bounds, count))
}

/// The places of the round: a late joiner's list may hold sectors the session's radar does not go round.
pub fn round(count: usize) -> u64 {
    count.saturating_sub(c::left.get() as usize) as u64
}

/// Read the frame, cursor, list and enable word in that order before accepting a cursor.
fn observe(worker: Address) -> Option<Sample> {
    if !frame_ok() {
        return None;
    }
    let cursor = c::slot().read::<u64>()?;
    let (_, count) = list(worker, ENTRIES)?;
    let enabled = worker.offset(gravidar::ENABLED).read::<u32>()?;
    (cursor <= ENTRIES as u64).then_some(Sample { cursor, count: round(count), enabled, prior: 0 })
}

/// A hold makes a disabled worker busy only after the cursor has been checked and cleared.
pub fn sample(mode: Mode) -> Result<Sample, Unavailable> {
    let worker = c::worker();
    ready_lock(worker).plain(|| {
        let ready = worker.offset(gravidar::IDLE);
        if ready.load_plain::<u8>() != 1 {
            return Err(Unavailable::Busy);
        }
        let mut now = observe(worker).ok_or(Unavailable::Unreadable)?;
        let disabled = now.enabled == 0;
        let clear =
            mode == Mode::Zero || (disabled && matches!(mode, Mode::ZeroDisabled | Mode::HoldDisabled));
        if now.cursor != 0 && clear {
            now.prior = now.cursor;
            c::slot().store_plain(0u64);
            now.cursor = 0;
        }
        if mode == Mode::HoldDisabled && disabled {
            ready.store_plain(0u8);
        }
        Ok(now)
    })
}

/// How many times the pass advances the cursor, using the current turn divisor.
pub fn step(count: u64) -> u64 {
    (count / c::divisor.get()).max(1)
}

/// An out-of-range starting cursor wraps on the first step just like the last sector.
pub fn advance(mut cursor: u64, count: u64) -> u64 {
    for _ in 0..step(count) {
        let next = cursor.wrapping_add(1);
        cursor = if next < count { next } else { 0 };
    }
    cursor
}
