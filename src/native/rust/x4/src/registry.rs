//! X4's registry of live objects by runtime ID (its AutoIDMap): the lookup the gate's modules make.
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use crate::address::Address;
use crate::call::{self, RegistryFind};
use crate::generated::Component;
use crate::generated::{component, component_lifecycle, component_registry, universe_id, universe_id_map};
use crate::{gate, image};

/// The registry's own lookup mode the gate's C passes as Find's third argument.
pub const FIND_MODE_COMPONENT: u32 = universe_id_map::proposed::FIND_COMPONENT_FLAG;

/// The registry's map read through the guard (C's `read_local(X4P(MAP), &map, 8)`); None when unreadable or NULL.
pub fn map() -> Option<Address> {
    image::read_global::<Address>(&universe_id::global::MAP).filter(|map| !map.is_null())
}

/// The registry's map by a plain load, as X4's own code reads it (C's `*(unsigned char **)X4P(MAP)`); NULL before
/// X4 made it.
pub fn map_loaded() -> Address {
    image::load_global(&universe_id::global::MAP)
}

/// X4's Find(map, id, mode): the object with that runtime ID, None when there is none (no guard: as C's plain call).
pub fn find_in(map: Address, id: u64, mode: u32) -> Option<Component> {
    let find: RegistryFind = call::function(&universe_id_map::function::FIND);
    Component::from_ptr(find(map.as_c().cast::<c_void>(), id, mode).cast::<u8>())
}

/// The object with runtime ID `id` in the registry (the guarded map, then Find in component mode). Not a dead one that we keep
/// for X4's scripts (`is_kept_dead`).
pub fn find(id: u64) -> Option<Component> {
    find_kept_too(id).filter(|&own| !is_kept_dead(id, Address::of(own)))
}

/// See `find`; the dead that we keep, too, as X4's own code finds them.
pub fn find_kept_too(id: u64) -> Option<Component> {
    find_in(map()?, id, FIND_MODE_COMPONENT)
}

/// So many can be kept at one time.
pub const KEPT_MAX: usize = 4_096;
/// The runtime IDs of those we keep for X4's scripts beyond their death; 0: a free place.
static KEPT: [AtomicU64; KEPT_MAX] = [const { AtomicU64::new(0) }; KEPT_MAX];
/// The step from which each of them is hidden once it is dead.
static HIDDEN_FROM: [AtomicU64; KEPT_MAX] = [const { AtomicU64::new(0) }; KEPT_MAX];
/// How many there are.
static KEPT_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The places from this one on are free, and nobody looks there: a look costs what is kept, not what there is room for.
static KEPT_TOP: AtomicUsize = AtomicUsize::new(0);

/// The place of the one with the runtime ID `id`; 0: a free one below `KEPT_TOP`.
fn place_of(id: u64) -> Option<usize> {
    KEPT.iter().take(KEPT_TOP.load(Relaxed)).position(|own| own.load(Relaxed) == id)
}

/// A place nobody has.
fn free_place() -> Option<usize> {
    place_of(0).or_else(|| Some(KEPT_TOP.load(Relaxed)).filter(|&top| top < KEPT_MAX))
}

/// `find` hides the one with the runtime ID `id` once it is dead, from step `hidden_from` on (`is_kept_dead`). The caller holds a
/// reference to it. False: no room. Said again it goes by the later step. One thread at a time.
pub fn keeps(id: u64, hidden_from: u64) -> bool {
    let own = Some(id).filter(|&id| id != 0).and_then(place_of);
    let Some(place) = own.or_else(free_place).filter(|_| id != 0) else { return false };
    HIDDEN_FROM[place].store(hidden_from, Relaxed);
    if own.is_none() {
        KEPT[place].store(id, Relaxed);
        KEPT_TOP.fetch_max(place + 1, Relaxed);
        KEPT_COUNT.fetch_add(1, Relaxed);
    }
    true
}

/// The end of `keeps`.
pub fn keeps_no_more(id: u64) {
    if let Some(place) = Some(id).filter(|&id| id != 0).and_then(place_of) {
        KEPT[place].store(0, Relaxed);
        if KEPT_COUNT.fetch_sub(1, Relaxed) == 1 {
            KEPT_TOP.store(0, Relaxed);
        }
    }
}

/// See `keeps`.
pub fn is_kept(id: u64) -> bool {
    KEPT_COUNT.load(Relaxed) != 0 && id != 0 && place_of(id).is_some()
}

/// `object`, with the runtime ID `id`, is dead and kept, and its step has come: the same step on every PC, whoever else holds it.
pub fn is_kept_dead(id: u64, object: Address) -> bool {
    KEPT_COUNT.load(Relaxed) != 0
        && id != 0
        && is_dead(object)
        && place_of(id).is_some_and(|place| gate::tick() >= HIDDEN_FROM[place].load(Relaxed))
}

/// X4 has ended `object`.
pub fn is_dead(object: Address) -> bool {
    object.offset(component::LIFECYCLE).read::<u8>().map(u32::from)
        == Some(component_lifecycle::proposed::DEAD)
}

/// A bucket's flags: four bits a slot, from bit 16 on.
const SLOT_FLAGS_FIRST_BIT: u32 = 16;
/// The bits of one slot.
const SLOT_FLAGS_WIDTH: u32 = 4;

/// The live object in `map` whose runtime ID has `number` as its low bits. X4 keeps some of its lists by these alone.
pub fn numbered(map: Address, number: u32) -> Option<Component> {
    use universe_id_map::proposed::{BLOCK_COUNT, BLOCK_SHIFT, BLOCK_SLOT_MASK};
    let slot = number.checked_sub(1).filter(|slot| slot >> BLOCK_SHIFT < BLOCK_COUNT)?;
    let block = map.offset(component_registry::BLOCKS + size_of::<u64>() * (slot >> BLOCK_SHIFT) as usize);
    let block = block.read::<Address>().filter(|block| !block.is_null())?;
    in_slot(block, (slot & BLOCK_SLOT_MASK) as usize)
}

/// The live object in this slot of a block.
fn in_slot(block: Address, slot: usize) -> Option<Component> {
    use component_registry::proposed::{BUCKET_FLAGS, BUCKET_SIZE, SLOT_LIVE};
    let in_bucket = universe_id_map::proposed::ENTRIES_PER_BUCKET as usize;
    let bucket = block.offset(slot / in_bucket * BUCKET_SIZE as usize);
    let place = slot % in_bucket;
    let flags = bucket.offset(BUCKET_FLAGS).read::<u32>()?;
    let live = flags >> (SLOT_FLAGS_FIRST_BIT + SLOT_FLAGS_WIDTH * place as u32) & SLOT_LIVE == SLOT_LIVE;
    let object = bucket.offset(size_of::<u64>() * place).read::<Address>().filter(|_| live)?;
    object.component()
}

/// Every live object of `map` in the registry's own order. A block that cannot be read is passed over.
pub fn each_live(map: Address, mut see: impl FnMut(Component)) {
    for block in 0..universe_id_map::proposed::BLOCK_COUNT as usize {
        let block = map.offset(component_registry::BLOCKS + size_of::<u64>() * block).read::<Address>();
        if let Some(block) = block.filter(|block| !block.is_null()) {
            each_in_block(block, 1 << component_registry::proposed::BLOCK_SLOTS_SHIFT, &mut see);
        }
    }
}

/// The live objects of a block of `slots` slots, three in a bucket: as far as it can be read.
fn each_in_block(block: Address, slots: usize, see: &mut impl FnMut(Component)) {
    use component_registry::proposed::{BUCKET_FLAGS, BUCKET_SIZE, SLOT_LIVE};
    /// A bucket as words.
    const WORDS: usize = BUCKET_SIZE as usize / size_of::<u64>();
    let in_bucket = universe_id_map::proposed::ENTRIES_PER_BUCKET as usize;
    for first in (0..slots).step_by(in_bucket) {
        let at = block.offset(first / in_bucket * BUCKET_SIZE as usize);
        let Some(bucket) = at.read::<[u64; WORDS]>() else { return };
        let flags = (bucket[BUCKET_FLAGS / size_of::<u64>()] >> (BUCKET_FLAGS % size_of::<u64>() * 8)) as u32;
        for (slot, &word) in bucket.iter().enumerate().take(in_bucket.min(slots - first)) {
            let live =
                flags >> (SLOT_FLAGS_FIRST_BIT + SLOT_FLAGS_WIDTH * slot as u32) & SLOT_LIVE == SLOT_LIVE;
            if live && let Some(object) = Address::new(word as usize).component() {
                see(object);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whom we keep is found until it is dead and its step has come; nobody else is touched by it.
    #[test]
    fn who_is_kept_is_hidden_when_it_is_dead() {
        #[repr(align(8))]
        struct Object([u8; component::LIFECYCLE + 1]);
        let mut object = Object([0; component::LIFECYCLE + 1]);
        let at = Address::new(object.0.as_mut_ptr() as usize);
        let is_hidden = || [0x71, 0x72, 0].map(|id| is_kept_dead(id, at));
        assert!(keeps(0x71, 0) && keeps(0x71, 0) && !keeps(0, 0));
        assert_eq!([0x71, 0x72, 0].map(is_kept), [true, false, false]);
        assert_eq!(is_hidden(), [false; 3]); // it lives
        at.offset(component::LIFECYCLE).store_plain(component_lifecycle::proposed::DEAD as u8);
        assert_eq!(is_hidden(), [true, false, false]);
        assert!(keeps(0x71, u64::MAX));
        assert_eq!(is_hidden(), [false; 3]); // its step is still to come
        keeps_no_more(0x72);
        keeps_no_more(0x71);
        assert!(!is_kept(0x71));
        assert_eq!(is_hidden(), [false; 3]);
    }

    /// Live slots are seen in order; a free one, an empty one and what lies behind the last slot are not.
    #[test]
    fn the_live_slots_of_a_block() {
        let flags = |slots: [u64; 3]| (slots[0] | slots[1] << 4 | slots[2] << 8) << 48;
        // four slots: three in the first bucket, one in the second
        let block = [0x100, 0x200, 0x300, flags([5, 4, 7]), 0x400, 0x500, 0, flags([5, 5, 5])];
        let mut seen = [0usize; 4];
        let mut count = 0;
        each_in_block(Address::new(block.as_ptr() as usize), 4, &mut |object: Component| {
            seen[count] = Address::of(object).value();
            count += 1;
        });
        assert_eq!((count, seen), (3, [0x100, 0x300, 0x400, 0]));
        let one =
            |slot| in_slot(Address::new(block.as_ptr() as usize), slot).map(|own| Address::of(own).value());
        assert_eq!([0, 1, 2, 3].map(one), [Some(0x100), None, Some(0x300), Some(0x400)]);
        let empty = [0, 0, 0, flags([5, 5, 5])];
        each_in_block(Address::new(empty.as_ptr() as usize), 3, &mut |_| panic!("an empty slot"));
    }
}
