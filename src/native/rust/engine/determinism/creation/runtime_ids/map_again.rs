//! Reuse the ID table after a return to the menu. The caller holds the registry lock. The stop gives the menu every
//! free slot below the common base; the next session's start rebuilds the first bank from the base up.
use x4::c::Opaque;
use x4::data::{id_registry::proposed as layout, memory, universe_id_map_bucket};
use x4::{Address, CText, image};

use super::map_read::{self, next_of, prev_of};
use super::state::STATE;
use super::types::{BLOCK_COUNT, BLOCK_LAST, MODE_SET};

/// At the stop: every free slot below the base in front of the session's list, lowest first, its generation kept;
/// once a session. Each return starts with the whole range again, not with what the return before left of it. None
/// of them is on a list: the arm cut them off, and Remove takes a low slot off again as long as a session runs.
pub fn give_low(map: Address) -> bool {
    let base = STATE.base.get();
    if STATE.again_on.get() == 0 || STATE.mode.get() != MODE_SET || base < 2 || STATE.low_given.get() != 0 {
        return false;
    }
    let head = map_read::field(map, layout::HEAD);
    let Some(next) = (head >= base).then(|| map_read::slot(map, head)).flatten() else {
        return false;
    };
    if prev_of(next.load_plain()) != 0 || map_read::slot(map, base - 1).is_none() {
        return false;
    }
    let mut given = 0u32;
    let mut last = 0u32;
    for slot in (1..base).filter(|&slot| !map_read::slot_used(map, slot)) {
        map_read::slot(map, slot).expect("a slot of the first bank").store_plain(u64::from(last));
        match map_read::slot(map, last) {
            Some(before) => link_next(before, slot),
            None => map_read::set_field(map, layout::HEAD, slot),
        }
        last = slot;
        given += 1;
    }
    let Some(end) = map_read::slot(map, last) else {
        return false;
    };
    link_next(end, head);
    next.store_plain((u64::from(next_of(next.load_plain())) << 32) | u64::from(last));
    map_read::set_field(map, layout::FREE, map_read::field(map, layout::FREE).wrapping_add(given));
    STATE.low_given.set(given);
    true
}

/// Set the next slot in a link word.
fn link_next(word: Address, next: u32) {
    word.store_plain(u64::from(prev_of(word.load_plain())) | (u64::from(next) << 32));
}

/// How many slots below the base stand in front of the list: the room the menu had left at this start.
pub fn low_room(map: Address, base: u32) -> u32 {
    let mut at = map_read::field(map, layout::HEAD);
    let mut room = 0;
    while at != 0 && at < base && room < base {
        room += 1;
        at = map_read::slot(map, at).map_or(0, |word| next_of(word.load_plain()));
    }
    room
}

/// Each bucket has three used bits, at intervals of four in the high half.
fn live_count(flags: u32) -> u32 {
    ((flags >> universe_id_map_bucket::proposed::FLAGS_FIRST_BIT) & 0x111).count_ones()
}

/// A bank the last session left, for a list of this one; null: none (C's rid_spare_take).
pub fn spare_take() -> Address {
    for spare in &STATE.spare {
        let bank = spare.get();
        if !bank.is_null() {
            spare.set(Address::NULL);
            STATE.spare_back.set(STATE.spare_back.get() + 1);
            return bank;
        }
    }
    Address::NULL
}

/// At the seal the banks nobody took go back to X4's heap: the map has not named them since the arm, before the load
/// (C's rid_spares_free).
pub fn spares_free() {
    loop {
        let bank = spare_take();
        if bank.is_null() {
            return;
        }
        let free = STATE.free_native.get().unwrap_or_else(|| {
            image::address(memory::proposed::rva::FREE).as_c_fn::<extern "C" fn(Opaque)>().expect("free")
        });
        free(Opaque::of_value(bank.value()));
    }
}

/// The next session's start: the slots from the base up unused and in order again; below it nothing is written, the
/// menu lives there. Refused when the menu's list ran past the base and a slot up there is used: it may be the menu's.
/// Every later bank is checked before anything is written, then detached and kept as a spare. C's rid_again.
pub fn rebuild(map: Address, base: u32) -> bool {
    let menu = map_read::field(map, layout::HEAD);
    let past = menu == 0 || menu > base;
    if STATE.again_foreign.get() != 0 {
        STATE.floor_heads.set(u64::from(menu) << 32);
        STATE.again_foreign.set(if past { 3 } else { 2 });
    }
    let floored = STATE.again_foreign.get() == 3;
    STATE.stage.set(CText::of(c"again_head"));
    if base == 0 || (past && !floored) || map_read::slot(map, base).is_none() {
        return false;
    }
    STATE.stage.set(CText::of(c"again_used"));
    STATE.again_used.set(0);
    STATE.again_blocks.set(0);
    let mut used = 0u32;
    for slot in base..=BLOCK_LAST {
        used += u32::from(map_read::slot_used(map, slot));
    }
    let bank = |b: u32| map.offset(layout::BANKS + b as usize * 8);
    for b in 1..BLOCK_COUNT {
        let start = bank(b).load_plain::<Address>();
        if start.is_null() {
            continue;
        }
        STATE.again_blocks.set(STATE.again_blocks.get() + 1);
        for k in 0..layout::UNIVERSE_ID_BLOCK_BYTES / layout::GROUP_SIZE {
            let flags = start.offset((k * layout::GROUP_SIZE) as usize + layout::GROUP_FLAGS);
            used += live_count(flags.load_plain());
        }
    }
    STATE.again_used.set(used);
    if used != 0 && (STATE.again_evict.get() == 0 || floored) {
        // Past the base: never evicted.
        if floored {
            STATE.stage.set(CText::of(c"again_foreign_used"));
        }
        return false;
    }
    if STATE.again_foreign.get() != 0 {
        STATE.floor_heads.set(STATE.floor_heads.get() | u64::from(base));
    }
    if used != 0 {
        for slot in base..=BLOCK_LAST {
            if map_read::slot_used(map, slot) {
                let (bucket, index) = map_read::bucket(map, slot).expect("the validated first bank");
                let flags = bucket.offset(layout::GROUP_FLAGS);
                let shift = universe_id_map_bucket::proposed::FLAGS_FIRST_BIT + 4 * index;
                flags.store_plain(flags.load_plain::<u32>() & !(15 << shift));
            }
        }
        let live = map_read::field(map, layout::LIVE);
        map_read::set_field(map, layout::LIVE, live.wrapping_sub(used));
        STATE.again_evicted.set(used);
        STATE.stage.set(CText::of(c"again_evicted"));
    }
    for b in 1..BLOCK_COUNT {
        let spare = &STATE.spare[b as usize];
        if spare.get().is_null() {
            spare.set(bank(b).load_plain());
        }
        bank(b).store_plain(Address::new(0));
    }
    for slot in base..=BLOCK_LAST {
        let (bucket, index) = map_read::bucket(map, slot).expect("the validated first bank");
        let prev = if slot == base { 0 } else { slot - 1 };
        let next = if slot == BLOCK_LAST { 0 } else { slot + 1 };
        bucket.offset(index as usize * 8).store_plain(u64::from(prev) | (u64::from(next) << 32));
        let generation = bucket.offset(layout::GROUP_GENERATIONS + (index >> 1) as usize * 4);
        generation.store_plain(generation.load_plain::<u32>() & !(0xffff << ((index & 1) * 16)));
    }
    map_read::set_field(map, layout::HEAD, base);
    map_read::set_field(map, layout::TAIL, BLOCK_LAST);
    map_read::set_field(map, layout::FREE, BLOCK_LAST - base + 1);
    true
}

/// Mask unused entries before counting the occupied slots in a bucket.
#[test]
fn count_only_live_entries() {
    assert_eq!(live_count(0xffff_ffff), 3);
    assert_eq!(live_count(0xeeee_ffff), 0);
    assert_eq!(live_count(0x0101_0000), 2);
}
