//! Rebuild the free list of bank zero in increasing slot order. Validate every higher bank before
//! changing a single entry. All pointers belong to the locked map or a synthetic test image.
use x4::c::Word;
use x4::{Address, CText};

use super::c_api::Report;
use super::x4_needs::*;

/// An aligned field of the map or a packed group.
fn field(base: Address, offset: usize) -> Word<u32> {
    Word::at(base.offset(offset)).expect("map field")
}

/// A bank pointer. A missing bank is a null address.
fn bank_word(map: Address, index: u32) -> Word<u64> {
    Word::at(map.offset(BANK_ARRAY + index as usize * 8)).expect("bank pointer")
}

/// The bank at this index, if allocated.
fn bank(map: Address, index: u32) -> Address {
    Address::new(bank_word(map, index).get() as usize)
}

/// The final one-based slot would overflow the handle's low bits.
fn capacity(index: u32) -> u32 {
    BANK_SLOTS - u32::from(index == BANKS - 1)
}

/// Each 32-byte group stores three entries and their shared generation and flag words.
fn entry(bank: Address, i: u32) -> (Address, u32) {
    (bank.offset((i / 3) as usize * GROUP_BYTES), i % 3)
}

/// The packed generation word and the bit shift of this entry's generation.
fn generation(group: Address, e: u32) -> (Word<u32>, u32) {
    (field(group, GROUP_GENERATIONS + (e >> 1) as usize * 4), (e & 1) * 16)
}

/// The low bit of the entry's flag nibble marks a live object.
fn used(group: Address, e: u32) -> bool {
    field(group, GROUP_FLAGS).get() & (1 << (16 + 4 * e)) != 0
}

/// Generation and one-based slot packed into an X4 handle.
fn handle(group: Address, e: u32, slot: u32) -> u64 {
    let (word, shift) = generation(group, e);
    (u64::from((word.get() >> shift) & 0xffff) << SLOT_BITS) | u64::from(slot)
}

/// The next handle the allocator will hand out, or zero for an empty or invalid list.
pub fn next(map: Address) -> u64 {
    let head = field(map, HEAD).get();
    if head == 0 || (head - 1) / BANK_SLOTS >= BANKS {
        return 0;
    }
    let base = bank(map, (head - 1) / BANK_SLOTS);
    if base.is_null() {
        return 0;
    }
    let (group, e) = entry(base, (head - 1) % BANK_SLOTS);
    handle(group, e, head)
}

/// Free slots store predecessor and successor as the low and high halves of one word.
fn link(group: Address, e: u32) -> Word<u64> {
    Word::at(group.offset(e as usize * 8)).expect("free link")
}

/// Reset one unused entry to generation `laid`, leaving both its neighbors' generation bits and every live object
/// untouched.
fn reset_entry(group: Address, e: u32, previous: u32, laid: u32) {
    let (word, shift) = generation(group, e);
    word.set((word.get() & !(0xffff << shift)) | (laid << shift));
    let flags = field(group, GROUP_FLAGS);
    flags.set(flags.get() & !(0xf << (16 + 4 * e)));
    link(group, e).set(u64::from(previous));
}

/// Fold the eight little-endian bytes of a live ID into the diagnostic digest.
fn fold(mut digest: u64, id: u64) -> u64 {
    for byte in id.to_le_bytes() {
        digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    digest
}

/// Reject live upper banks before writing anything.
fn has_live(base: Address, index: u32) -> bool {
    (0..capacity(index)).any(|i| {
        let (group, e) = entry(base, i);
        used(group, e)
    })
}

/// The caller holds both the bank and the map stable during this pass. A map without a live entry becomes what a
/// process that never used it has: there X4 makes the bank itself, and its places begin at generation zero. With one
/// more here, the two processes would number the same places differently for as long as that world runs.
fn rebuild(map: Address, first: Address, report: &mut Report) {
    let laid = if has_live(first, 0) { GENERATION } else { 0 };
    let mut digest = 0xcbf29ce484222325;
    let mut previous = 0;
    for i in 0..BANK_SLOTS {
        let (group, e) = entry(first, i);
        let slot = i + 1;
        if used(group, e) {
            report.used += 1;
            digest = fold(digest, handle(group, e, slot));
            continue;
        }
        reset_entry(group, e, previous, laid);
        if previous == 0 {
            field(map, HEAD).set(slot);
        } else {
            let (prior, index) = entry(first, previous - 1);
            let word = link(prior, index);
            word.set((word.get() & 0xffffffff) | (u64::from(slot) << 32));
        }
        previous = slot;
        report.unused += 1;
    }
    if report.unused == 0 {
        field(map, HEAD).set(0);
    }
    field(map, TAIL).set(previous);
    for b in 1..BANKS {
        let pointer = bank_word(map, b);
        if pointer.get() != 0 {
            pointer.set(0);
            report.dropped += 1;
        }
    }
    Word::<u64>::at(map.offset(INSERTS)).expect("insert counter").set(0);
    field(map, LIVE).set(report.used);
    field(map, FREE).set(report.unused);
    field(map, PEAK).set(report.used);
    field(map, MAP_GENERATION).set(0);
    report.used_digest = if report.used == 0 { 0 } else { digest };
    report.next_after = next(map);
    report.why = CText::of(c"canonical");
    report.done = 1;
}

/// Return the same diagnostic record on success and on each refusal as the C load hook expects.
pub fn canonical(map: Address) -> Report {
    let mut report = Report {
        done: 0,
        why_bank: 0,
        used: 0,
        unused: 0,
        dropped: 0,
        live_before: field(map, LIVE).get(),
        free_before: field(map, FREE).get(),
        head_before: field(map, HEAD).get(),
        tail_before: field(map, TAIL).get(),
        next_before: next(map),
        next_after: 0,
        used_digest: 0,
        why: CText::NULL,
    };
    let first = bank(map, 0);
    if first.is_null() {
        let fields = [report.live_before, report.free_before, report.head_before, report.tail_before];
        if (1..BANKS).any(|b| !bank(map, b).is_null()) {
            report.why = CText::of(c"bank_gap");
        } else if fields != [0; 4] {
            report.why = CText::of(c"fields");
        } else {
            report.why = CText::of(c"fresh");
            report.done = 1;
        }
        return report;
    }
    for b in 1..BANKS {
        let higher = bank(map, b);
        if !higher.is_null() && has_live(higher, b) {
            report.why = CText::of(c"used_above");
            report.why_bank = b;
            return report;
        }
    }
    rebuild(map, first, &mut report);
    report
}

/// Independent checks on bank capacity and the packed allocator.
#[cfg(test)]
mod tests {
    use super::*;

    /// One live entry is left intact while the two neighboring free entries are linked.
    #[test]
    fn shared_words_and_digest() {
        let mut group = [0u64; 4];
        group[1] = 71;
        group[3] = (1u64 << 52) | (43 << 16);
        let at = Address::new(group.as_mut_ptr() as usize);
        reset_entry(at, 0, 0, 0);
        reset_entry(at, 2, 1, GENERATION);
        assert!(used(at, 1));
        assert_eq!(group[1], 71);
        assert_eq!(handle(at, 1, 2), (43 << SLOT_BITS) | 2);
        assert_eq!(handle(at, 0, 1), 1);
        assert_eq!(handle(at, 2, 3), (1 << SLOT_BITS) | 3);
        assert_eq!(link(at, 2).get(), 1);
        assert_eq!(capacity(BANKS - 1), BANK_SLOTS - 1);
        assert_eq!(capacity(0), BANK_SLOTS);
        assert_eq!(fold(0xcbf29ce484222325, 1), 0x89cd31291d2aefa4);
    }
}
