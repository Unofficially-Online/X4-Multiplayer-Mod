//! X4's registry of live objects by runtime ID (its AutoIDMap): the lookup the gate's modules make.
use core::ffi::c_void;

use crate::address::Address;
use crate::call::{self, RegistryFind};
use crate::generated::Component;
use crate::generated::{component_registry, universe_id, universe_id_map};
use crate::image;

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

/// The object with runtime ID `id` in the registry (the guarded map, then Find in component mode).
pub fn find(id: u64) -> Option<Component> {
    find_in(map()?, id, FIND_MODE_COMPONENT)
}

/// A bucket's flags: four bits a slot, from bit 16 on.
const SLOT_FLAGS_FIRST_BIT: u32 = 16;
/// The bits of one slot.
const SLOT_FLAGS_WIDTH: u32 = 4;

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
        let empty = [0, 0, 0, flags([5, 5, 5])];
        each_in_block(Address::new(empty.as_ptr() as usize), 3, &mut |_| panic!("an empty slot"));
    }
}
