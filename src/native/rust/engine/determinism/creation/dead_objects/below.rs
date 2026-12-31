//! What died in an object: its children, and theirs.
use x4::Address;
use x4::data::{child_table::proposed as children, component, vector};

use super::DEAD_MARK;

/// So far down a tree goes at most.
const DEPTH: u32 = 32;
/// The most bytes of one list of children.
const LIST: usize = 0x10_0000;

/// `body` with each child of `object`.
fn each_child(object: Address, mut body: impl FnMut(Address)) {
    let range = |at: Address| {
        let [begin, end] = [at, at.offset(vector::END)].map(|word| word.read::<usize>().unwrap_or(0));
        if end >= begin && end - begin <= LIST { begin..end } else { 0..0 }
    };
    let Some(lists) = object.offset(component::CHILDREN).read::<Address>().filter(|at| !at.is_null()) else {
        return;
    };
    for list in range(lists.offset(children::BUCKETS)).step_by(children::BUCKET_SIZE as usize) {
        for place in range(Address::new(list)).step_by(size_of::<Address>()) {
            if let Some(child) = Address::new(place).read::<Address>().filter(|at| !at.is_null()) {
                body(child);
            }
        }
    }
}

/// `body` with all below `object` that died with it, the ones further up first. What a class spares (bullets, effects)
/// hangs in another list.
pub(super) fn each_dead_below(object: Address, body: &mut impl FnMut(Address)) {
    dead_below(object, body, 0);
}

/// See `each_dead_below`.
fn dead_below(object: Address, body: &mut impl FnMut(Address), depth: u32) {
    if depth == DEPTH {
        return;
    }
    each_child(object, |child| {
        if child.offset(component::LIFECYCLE).read::<u8>() == Some(DEAD_MARK) {
            body(child);
            dead_below(child, body, depth + 1);
        }
    });
}
