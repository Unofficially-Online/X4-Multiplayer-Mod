//! Set mode: the agreed head. Under X4's map lock the free list is checked (a fresh run from the head to the end
//! of block 0, then exactly the slots freed so far) and moved to the agreed slot, cut after block 0.
use x4::Address;
use x4::CText;
use x4::data::id_registry;

use super::map_read::{self, next_of, prev_of};
use super::state::STATE;
use super::types::{BLOCK_COUNT, BLOCK_LAST};

/// The link word's high half: the next slot.
const NEXT_MASK: u64 = 0xffff_ffff_0000_0000;
/// The link word's low half: the previous slot.
const PREV_MASK: u64 = 0xffff_ffff;

/// Whether any bank past block 0 is present in the map (block 1+ or the reserved local/join blocks).
fn any_later_bank(map: Address) -> bool {
    (1..BLOCK_COUNT)
        .any(|b| !map.offset(id_registry::proposed::BANKS + b as usize * 8).load_plain::<Address>().is_null())
}

/// Verify block 0 is a virgin single-bank free list: `head..=BLOCK_LAST` fresh at generation 0, then `freed`
/// unused slots. On failure sets `STATE.stage` and returns `None` without modifying the map.
fn check_virgin(map: Address, base: u32) -> Option<u32> {
    let c = map_read::counts(map);
    let last = BLOCK_LAST;
    STATE.stage.set(CText::of(c"head_past_base"));
    if c.head == 0 || c.head > base {
        return None;
    }
    STATE.stage.set(CText::of(c"block_layout"));
    if map.offset(id_registry::proposed::BANKS).load_plain::<Address>().is_null() || any_later_bank(map) {
        return None;
    }
    STATE.stage.set(CText::of(c"free_count"));
    if c.free < last - c.head + 1 {
        return None;
    }
    let freed = c.free - (last - c.head + 1);
    // The fresh run: every slot unused, generation 0, linked to its neighbours.
    STATE.stage.set(CText::of(c"fresh_run"));
    for slot in c.head..=last {
        let p = map_read::slot(map, slot)?;
        if map_read::slot_used(map, slot) || map_read::slot_generation(map, slot) != 0 {
            return None;
        }
        let v = p.load_plain::<u64>();
        let (prev, next) = (prev_of(v), next_of(v));
        if prev != (if slot == c.head { 0 } else { slot - 1 }) {
            return None;
        }
        let next_wrong = if slot < last {
            next != slot + 1
        } else if freed != 0 {
            next == 0
        } else {
            next != 0
        };
        if next_wrong {
            return None;
        }
    }
    // Behind it: exactly the slots freed so far.
    STATE.stage.set(CText::of(c"freed_run"));
    if if freed != 0 { c.tail == last } else { c.tail != last } {
        return None;
    }
    let mut at = next_of(map_read::slot(map, last).expect("the last slot of block 0").load_plain::<u64>());
    let mut seen = 0u32;
    while at != 0 && seen <= freed {
        let p = map_read::slot(map, at)?;
        if map_read::slot_used(map, at) {
            return None;
        }
        if next_of(p.load_plain::<u64>()) == 0 && at != c.tail {
            return None;
        }
        at = next_of(p.load_plain::<u64>());
        seen += 1;
    }
    if seen != freed {
        return None;
    }
    Some(freed)
}

/// Move the head to `base` (C's rid_apply); false with the stage set: nothing changed.
pub fn apply(map: Address, base: u32) -> bool {
    let menu = map_read::field(map, id_registry::proposed::HEAD);
    STATE.low_room.set(super::map_again::low_room(map, base));
    let freed = match check_virgin(map, base) {
        Some(ok) => ok,
        None => {
            if STATE.again_on.get() == 0
                || map.offset(id_registry::proposed::BANKS).load_plain::<Address>().is_null()
                || !super::map_again::rebuild(map, base)
            {
                return false;
            }
            let Some(ok) = check_virgin(map, base) else {
                return false;
            };
            ok
        }
    };
    let last = BLOCK_LAST;
    let first = map_read::slot(map, base).expect("the agreed head's slot");
    let end = map_read::slot(map, last).expect("the last slot of block 0");
    first.store_plain::<u64>(first.load_plain::<u64>() & NEXT_MASK); // no previous slot
    end.store_plain::<u64>(end.load_plain::<u64>() & PREV_MASK); // no next slot
    map_read::set_field(map, id_registry::proposed::HEAD, base);
    map_read::set_field(map, id_registry::proposed::TAIL, last);
    map_read::set_field(map, id_registry::proposed::FREE, last - base + 1);
    // Where the menu's list stood; the base when it stood past it.
    let before = if menu == 0 { base } else { menu.min(base) };
    STATE.head_before.set(before);
    STATE.cut.set(freed);
    STATE.skipped.set(base - before);
    STATE.stage.set(CText::of(c"set"));
    true
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec;
    use std::vec::Vec;

    use x4::data::universe_id_map_bucket;

    use super::*;
    use crate::determinism::creation::runtime_ids::types::{DEFAULT_BASE, LOCAL_UI_BLOCK, LOCAL_VIEW_BLOCK};

    /// An in-memory ID map with a freshly linked block 0 for unit tests.
    struct FakeMap {
        /// Map header (counters and 32 bank pointers).
        header: Vec<u8>,
        /// Block 0 bucket storage.
        block0: Vec<u8>,
        /// Optional detached banks kept alive for the test's lifetime.
        extras: Vec<Vec<u8>>,
    }

    impl FakeMap {
        /// Allocate a map with block 0 linked `1..=BLOCK_LAST` at generation 0.
        fn new() -> Self {
            let m = Self {
                header: vec![0u8; 0x1000],
                block0: vec![0u8; id_registry::proposed::UNIVERSE_ID_BLOCK_BYTES as usize],
                extras: Vec::new(),
            };
            let map = m.addr();
            let b0 = Address::new(m.block0.as_ptr() as usize);
            map.offset(id_registry::proposed::BANKS).store_plain(b0);
            for slot in 1..=BLOCK_LAST {
                let prev = if slot == 1 { 0 } else { slot - 1 };
                let next = if slot == BLOCK_LAST { 0 } else { slot + 1 };
                map_read::slot(map, slot)
                    .expect("block 0 slot")
                    .store_plain(u64::from(prev) | (u64::from(next) << 32));
            }
            map_read::set_field(map, id_registry::proposed::HEAD, 1);
            map_read::set_field(map, id_registry::proposed::TAIL, BLOCK_LAST);
            map_read::set_field(map, id_registry::proposed::FREE, BLOCK_LAST);
            m
        }

        /// Address of the map header.
        fn addr(&self) -> Address {
            Address::new(self.header.as_ptr() as usize)
        }

        /// Attach a zeroed bank at `bank_index` (`1..BLOCK_COUNT`).
        fn attach_bank(&mut self, bank_index: u32) {
            let buf = vec![0u8; id_registry::proposed::UNIVERSE_ID_BLOCK_BYTES as usize];
            let ptr = Address::new(buf.as_ptr() as usize);
            self.addr().offset(id_registry::proposed::BANKS + bank_index as usize * 8).store_plain(ptr);
            self.extras.push(buf);
        }

        /// Set a slot's generation in block 0.
        fn set_generation(&self, slot: u32, generation: u32) {
            let (bucket, index) = map_read::bucket(self.addr(), slot).expect("block 0 bucket");
            let word = bucket.offset(id_registry::proposed::GROUP_GENERATIONS + (index >> 1) as usize * 4);
            let shift = (index & 1) * 16;
            word.store_plain(
                (word.load_plain::<u32>() & !(0xffff << shift)) | ((generation & 0xffff) << shift),
            );
        }

        /// Mark a slot used or unused in block 0.
        fn set_used(&self, slot: u32, used: bool) {
            let (bucket, index) = map_read::bucket(self.addr(), slot).expect("block 0 bucket");
            let flags = bucket.offset(id_registry::proposed::GROUP_FLAGS);
            let shift = universe_id_map_bucket::proposed::FLAGS_FIRST_BIT + 4 * index;
            let v = flags.load_plain::<u32>();
            flags.store_plain(if used { v | (1 << shift) } else { v & !(15 << shift) });
        }
    }

    /// Reset `STATE` reuse fields between sub-cases.
    fn reset_state() {
        STATE.again_on.set(0);
        STATE.again_evict.set(0);
        STATE.again_evicted.set(0);
        STATE.again_foreign.set(0);
        STATE.again_used.set(0);
        STATE.again_blocks.set(0);
        for spare in &STATE.spare {
            spare.set(Address::NULL); // a test map's own memory
        }
        STATE.spare_back.set(0);
        STATE.floor_heads.set(0);
        STATE.low_given.set(0);
        STATE.low_room.set(0);
        STATE.head_before.set(0);
        STATE.cut.set(0);
        STATE.skipped.set(0);
        STATE.stage.set(CText::of(c"idle"));
    }

    /// Read the current `STATE.stage` as a Rust `&str`.
    fn stage_str() -> &'static str {
        core::str::from_utf8(STATE.stage.get().bytes().expect("stage cstr")).expect("utf8 stage")
    }

    /// Prepare a map matching a live report: session 1 stayed inside block 0 (`SECOND_BANK == NULL`),
    /// `give_low` returned the low range, menu advanced `HEAD` to `head` (`<= base`), and
    /// `free < BLOCK_LAST - head + 1` with prior session slots at generation 1 and a gap at `base - 1`.
    fn make_rdx2x_map(head: u32, base: u32, session1_end: u32) -> FakeMap {
        let m = FakeMap::new();
        let map = m.addr();
        // Low slots 1..head were used by menu; head starts the free list.
        map_read::slot(map, head).expect("head").store_plain(u64::from(head + 1) << 32);
        // Simulate give_low stitching (base - 1) -> session1_end across session 1's consumed slots.
        map_read::slot(map, base - 1)
            .expect("base - 1")
            .store_plain(u64::from(base - 2) | (u64::from(session1_end) << 32));
        map_read::slot(map, session1_end)
            .expect("session1_end")
            .store_plain(u64::from(base - 1) | (u64::from(session1_end + 1) << 32));
        // Slots base..session1_end were allocated and freed during session 1 (generation 1, dropped off tail).
        for slot in base..session1_end {
            m.set_generation(slot, 1);
            map_read::slot(map, slot).expect("session1 slot").store_plain(0);
        }
        let free = (base - head) + (BLOCK_LAST - session1_end + 1);
        assert!(free < BLOCK_LAST - head + 1);
        map_read::set_field(map, id_registry::proposed::HEAD, head);
        map_read::set_field(map, id_registry::proposed::TAIL, BLOCK_LAST);
        map_read::set_field(map, id_registry::proposed::FREE, free);
        m
    }

    /// Regression for a live report: in-place resync when session 1 stayed inside block 0 (`SECOND_BANK == NULL`).
    #[test]
    fn again_rebuilds_non_virgin_block_zero_without_second_bank() {
        let base = DEFAULT_BASE;
        let head = 5112u32;

        // 1) Exact reported state: SECOND_BANK == NULL, head = 5112 <= base, free < BLOCK_LAST - head + 1.
        reset_state();
        let m = make_rdx2x_map(head, base, base + 4096);
        let map = m.addr();
        assert!(map.offset(id_registry::proposed::SECOND_BANK).load_plain::<Address>().is_null());

        // With again_on = 0, virgin refusal still fires at free_count.
        assert!(!apply(map, base));
        assert_eq!(stage_str(), "free_count");

        // With again_on = 1 and again_foreign = 0, rebuild runs and apply succeeds cleanly.
        STATE.again_on.set(1);
        STATE.again_foreign.set(0);
        assert!(apply(map, base));
        assert_eq!(stage_str(), "set");
        assert_eq!(STATE.head_before.get(), head);
        assert_eq!(STATE.cut.get(), 0);
        assert_eq!(STATE.skipped.get(), base - head);
        let c = map_read::counts(map);
        assert_eq!(c.head, base);
        assert_eq!(c.tail, BLOCK_LAST);
        assert_eq!(c.free, BLOCK_LAST - base + 1);
        assert_eq!(map_read::slot_generation(map, base), 0);
        assert_eq!(map_read::slot_generation(map, base + 4095), 0);

        // 2) Same reported state with again_foreign = 1 (mode 6): takes head path (again_foreign == 2) and succeeds.
        reset_state();
        let m = make_rdx2x_map(head, base, base + 4096);
        STATE.again_on.set(1);
        STATE.again_foreign.set(1);
        assert!(apply(m.addr(), base));
        assert_eq!(stage_str(), "set");
        assert_eq!(STATE.again_foreign.get(), 2);
        assert_eq!(STATE.floor_heads.get(), (u64::from(head) << 32) | u64::from(base));

        // 3) Block 0 with free >= BLOCK_LAST - head + 1, SECOND_BANK == NULL, but stale generation > 0 (fresh_run).
        reset_state();
        let m = FakeMap::new();
        let map = m.addr();
        map_read::slot(map, head).expect("head").store_plain(u64::from(head + 1) << 32);
        map_read::set_field(map, id_registry::proposed::HEAD, head);
        map_read::set_field(map, id_registry::proposed::FREE, BLOCK_LAST - head + 1);
        m.set_generation(base + 17, 2);
        assert!(!apply(map, base));
        assert_eq!(stage_str(), "fresh_run");
        STATE.again_on.set(1);
        assert!(apply(map, base));
        assert_eq!(stage_str(), "set");
        assert_eq!(map_read::slot_generation(map, base + 17), 0);

        // 4) Live leaked slot in block 0 above head: refused without evict, evicted with again_evict = 1.
        reset_state();
        let m = make_rdx2x_map(head, base, base + 4096);
        let map = m.addr();
        m.set_used(base + 5, true);
        map_read::set_field(map, id_registry::proposed::LIVE, 10);
        STATE.again_on.set(1);
        assert!(!apply(map, base));
        assert_eq!(stage_str(), "again_used");
        assert_eq!(STATE.again_used.get(), 1);
        assert_eq!(STATE.again_evicted.get(), 0);
        STATE.again_evict.set(1);
        assert!(apply(map, base));
        assert_eq!(stage_str(), "set");
        assert_eq!(STATE.again_evicted.get(), 1);
        assert!(!map_read::slot_used(map, base + 5));
        assert_eq!(map_read::field(map, id_registry::proposed::LIVE), 9);

        // 5) Reserved local banks (30/31) left over from session 1 with SECOND_BANK == NULL: detached cleanly.
        reset_state();
        let mut m = FakeMap::new();
        m.attach_bank(LOCAL_VIEW_BLOCK);
        m.attach_bank(LOCAL_UI_BLOCK);
        let map = m.addr();
        assert!(!apply(map, base));
        assert_eq!(stage_str(), "block_layout");
        STATE.again_on.set(1);
        assert!(apply(map, base));
        assert_eq!(stage_str(), "set");
        assert_eq!(STATE.again_blocks.get(), 2);
        let (first, second) = (super::super::map_again::spare_take(), super::super::map_again::spare_take());
        assert!(!first.is_null() && !second.is_null() && first != second);
        assert!(super::super::map_again::spare_take().is_null());
        assert_eq!(STATE.spare_back.get(), 2);
        assert!(
            map.offset(id_registry::proposed::BANKS + LOCAL_VIEW_BLOCK as usize * 8)
                .load_plain::<Address>()
                .is_null()
        );
        assert!(
            map.offset(id_registry::proposed::BANKS + LOCAL_UI_BLOCK as usize * 8)
                .load_plain::<Address>()
                .is_null()
        );

        reset_state();
    }

    /// The list begins further on, and the one it begins with has none in front of it. A used one, or too short a list, and
    /// nothing changes.
    #[test]
    fn numbers_are_passed_over() {
        use crate::determinism::creation::runtime_ids::level::pass;

        let m = FakeMap::new();
        let state = || {
            [id_registry::proposed::HEAD, id_registry::proposed::TAIL, id_registry::proposed::FREE]
                .map(|field| map_read::field(m.addr(), field))
        };
        assert!(pass(m.addr(), 256));
        assert_eq!(state(), [257, BLOCK_LAST, BLOCK_LAST - 256]);
        let word = map_read::slot(m.addr(), 257).expect("block 0 slot").load_plain::<u64>();
        assert_eq!((prev_of(word), next_of(word)), (0, 258));
        m.set_used(300, true);
        assert!(!pass(m.addr(), 256));
        m.set_used(300, false);
        map_read::set_field(m.addr(), id_registry::proposed::FREE, 256);
        assert!(!pass(m.addr(), 1));
        assert_eq!(state(), [257, BLOCK_LAST, 256]);
    }
}
