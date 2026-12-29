//! X4's next question behind its copy of a ship's contacts (the dodge list's refresh `0xeaf660`): is the neighbour in
//! the ship's cluster? It climbs this PC's drawing copy for that, not the live parents. So a neighbour that has just
//! gone to another cluster can stand in the list on the PC that has not drawn it since. This counts the neighbours,
//! and the ships themselves, whose two ways up end at unlike clusters, and sums them up: alike on two PCs whose
//! drawing copies said the same. It only reads what X4 reads next.
use core::ffi::c_int;

use x4::data::{class_id, component};
use x4::{Address, AtomicI64, AtomicU64, Ordering, Row};

/// A way up is never longer.
const DEPTH: usize = 64;

/// How many.
static COUNT: AtomicI64 = AtomicI64::new(0);
/// A sum over every (ship, neighbour) of them, whatever their order.
static SUM: AtomicU64 = AtomicU64::new(0);

/// The parent of `at` that the field at `field` names.
fn parent(at: Address, field: usize) -> Address {
    at.offset(field).load_plain::<Address>()
}

/// Up from `object` both fields name the same things.
fn one_way(object: Address, drawn: usize) -> bool {
    let mut at = object;
    for _ in 0..DEPTH {
        let live = parent(at, component::PARENT.offset);
        if parent(at, drawn) != live {
            return false;
        }
        if live.is_null() {
            break;
        }
        at = live;
    }
    true
}

/// The cluster above `object` by the parents that `field` names; null: none.
fn cluster(object: Address, field: usize) -> Address {
    let mut at = parent(object, field);
    for _ in 0..DEPTH {
        let Some(it) = at.component() else { break };
        if it.is_class(class_id::proposed::CLUSTER as c_int) == Some(true) {
            return at;
        }
        at = parent(at, field);
    }
    Address::NULL
}

/// Counts `object` as `pair` when the drawing copy (`bank`: calls_resolve::view_bank) has it in another cluster.
pub fn look(object: Address, bank: usize, pair: u64) {
    let drawn = component::VIEW_CACHE + bank;
    if one_way(object, drawn) || cluster(object, drawn) == cluster(object, component::PARENT.offset) {
        return;
    }
    COUNT.fetch_add(1, Ordering::Relaxed);
    SUM.fetch_add(pair, Ordering::Relaxed);
}

/// dodge_drawn= how many/their sum.
pub fn status_write(row: &mut Row<'_>) {
    row.key("dodge_drawn");
    row.append_i64(COUNT.load(Ordering::SeqCst)).append_text("/").append_hex64(SUM.load(Ordering::SeqCst));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of a thing up to its drawing copy's parent.
    const WORDS: usize = component::VIEW_CACHE / 8 + 1;

    /// Two things, the second one's parents the first: alike in both fields, then the drawn one behind.
    #[test]
    fn a_way_is_one_only_when_both_fields_name_the_same() {
        let field = component::VIEW_CACHE;
        let (top, mut low) = ([0u64; WORDS], [0u64; WORDS]);
        let at = |it: &[u64; WORDS]| Address::new(it.as_ptr() as usize);
        assert!(one_way(at(&low), field));
        low[component::PARENT.offset / 8] = at(&top).value() as u64;
        assert!(!one_way(at(&low), field));
        low[field / 8] = at(&top).value() as u64;
        assert!(one_way(at(&low), field));
    }
}
