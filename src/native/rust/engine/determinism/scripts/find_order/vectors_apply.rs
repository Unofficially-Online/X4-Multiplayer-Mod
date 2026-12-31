//! The component finds (find_ship, find_station ...): their candidate vector measured and, in mode sort, rewritten
//! in canonical order before X4's store reads it. UI thread (the kept C hook calls in, then tail-jumps to the store).
use x4::c::Reader;
use x4::data::find_component_action;
use x4::guard::{self, Filter};
use x4::{Address, image};

use super::c_api::{self, Lookup};
use super::calls_filter::filter_call;
use super::calls_log::log_call;
use super::order_compute::measure;
use super::state::{STATE, count, fail};
use super::types::{CALL_BYTES, Entry, MAX, mode, site};
use crate::perf::sector_owner::looks;

/// Bytes of one vector word.
const WORD_BYTES: usize = 8;

/// The vector's three words (begin, end, capacity end) in one read; None when unreadable or not a vector of
/// aligned words.
fn read_head(vector: Address, reader: Reader) -> Option<[usize; 3]> {
    if vector.is_null() {
        return None;
    }
    let head = reader.read::<[usize; 3]>(vector)?;
    if head[1] < head[0] || head[2] < head[1] || (head[1] - head[0]) & 7 != 0 || head[0] & 7 != 0 {
        return None;
    }
    Some(head)
}

/// The kept candidates written over the vector's start and its end moved to their count; false when a write
/// faulted (C's __try block).
fn write_vector(vector: Address, begin: usize, kept: u32) -> bool {
    guard::catch(Filter::Any, || {
        let out = Address::new(begin);
        for i in 0..kept as usize {
            out.offset(i * WORD_BYTES).store_plain::<usize>(STATE.work.entries.at(i).pointer);
        }
        vector.offset(WORD_BYTES).store_plain::<usize>(begin + kept as usize * WORD_BYTES);
    })
    .is_ok()
}

/// The work entries [0, count) without those `out` says yes to, in their order; how many stay.
fn leave_out(count: u32, out: impl Fn(&Entry) -> bool) -> u32 {
    let mut kept = 0;
    for i in 0..count as usize {
        let entry = STATE.work.entries.at(i);
        if entry.pointer == 0 || !out(&entry) {
            STATE.work.entries.set_at(kept as usize, entry);
            kept += 1;
        }
    }
    kept
}

/// Canonicalizes (sort) or measures (observe) one candidate vector; `back` is the hook's return address, `reader`
/// reads foreign memory, `lookup` maps a runtime ID to its portable key and kind. C's find_order_process.
pub fn apply_vector(back: usize, vector: Address, reader: Reader, lookup: Lookup) {
    count(&STATE.counters.calls);
    let expected = image::address(find_component_action::site::STORE_CALL.rva).offset(CALL_BYTES);
    if !filter_call(back, expected) {
        return;
    }
    let Some(head) = read_head(vector, reader) else {
        fail(&STATE.counters.unreadable);
        return;
    };
    let raw = ((head[1] - head[0]) / WORD_BYTES) as u64;
    if raw > MAX as u64 {
        fail(&STATE.counters.oversize);
        return;
    }
    if raw != 0 && !c_api::read_words(reader, Address::new(head[0]), raw as usize) {
        fail(&STATE.counters.unreadable);
        return;
    }
    let Some(mut m) = measure(raw as u32, reader, lookup) else {
        return;
    };
    let is_sorted = STATE.install.mode.get() == mode::SORT;
    let found = m.count;
    if is_sorted && looks::is_for_everyone() {
        m.count =
            leave_out(found, |own| looks::leaves_out(Address::new(own.pointer), own.runtime, own.saved));
    }
    looks::found((0..m.count as usize).map(|i| STATE.work.entries.at(i).pointer));
    if is_sorted
        && (m.moved != 0 || m.duplicates != 0 || m.count != found)
        && !write_vector(vector, head[0], m.count)
    {
        fail(&STATE.counters.unreadable);
        return;
    }
    log_call(raw as u32, &m, site::COMPONENT);
}

#[cfg(test)]
mod tests {
    use super::{Entry, STATE, leave_out};

    /// What is left out goes, the others keep their order; an empty place is no object and stays.
    #[test]
    fn the_others_keep_their_order() {
        let runtimes = [11u64, 12, 0, 13, 14, 15];
        for (i, &runtime) in runtimes.iter().enumerate() {
            let pointer = runtime as usize * 0x100;
            STATE.work.entries.set_at(i, Entry { saved: 0, runtime, pointer, index: i as u32, klass: 0 });
        }
        let kept = leave_out(6, |own| [0, 11, 14].contains(&own.runtime));
        let left: [u64; 4] = core::array::from_fn(|i| STATE.work.entries.at(i).runtime);
        assert_eq!((kept, left), (4, [12, 0, 13, 15]));
        assert_eq!(leave_out(kept, |_| false), 4);
    }
}
