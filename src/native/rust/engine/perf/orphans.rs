//! The universe's PARENTLESS components (std::set at universe +0x280): X4 puts a component there when it loses its
//! parent and something still holds it, and takes it out when it gets a parent or is freed. Every step
//! `UniverseClass::FlushOrphanCacheData` 0x8e7c90 builds the view cache of each one by itself, after the galaxy's: in
//! players' games of 22 and 23 Dec 40 to 2,000 of them, 0.6 ms a step at none, 6.3 ms from 1,600.
//!
//! `orph_*` in the BACKGROUND row says what they are, so that the reports can: how many, how many of them X4 has work
//! for, their holds, and the classes with the most (`orph_top`: the vtable's 9.00 RVA, count, of them dying or dead).
//!
//! `first_pass`: only a step's first outer build (the galaxy's) has subtrees worth `bank_writer`'s jobs. The builds
//! after it run X4's own body without the writer's bookkeeping; one step in `SAMPLE` is timed for `orph_ns`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, universe};
use x4::{Address, Cell, Row, gate, image, os};

use super::ab::{self, Change};
use super::step_breakdown;

/// The set's header in the universe record; its first node and its count follow (MSVC-free layout as FlushOrphan reads
/// it: node {parent, left, right, _, key}).
const SET: usize = 0x280;
/// The leftmost node (the header itself: empty).
const SET_FIRST: usize = 0x2a0;
/// The number of nodes.
const SET_COUNT: usize = 0x2a8;
/// A node's parent link.
const NODE_PARENT: usize = 0x0;
/// A node's left child.
const NODE_LEFT: usize = 0x8;
/// A node's right child.
const NODE_RIGHT: usize = 0x10;
/// A node's component.
const NODE_KEY: usize = 0x20;
/// Component: specifications below (`BuildCache`'s gate).
const SPECS_BELOW: usize = 0x1e8;
/// More than this is no set: the walk ends.
const WALK_MAX: u64 = 1 << 17;
/// Classes told apart.
const KINDS: usize = 24;
/// Classes named in the row.
const NAMED: usize = 8;
/// One step in this many has its orphan builds timed.
const SAMPLE: u64 = 16;

/// The step whose galaxy build has run.
static BUILT: Cell<u64> = Cell::new(0);
/// Orphan builds that ran X4's body directly.
static DIRECT: AtomicU64 = AtomicU64::new(0);
/// Their time in the sampled steps, in raw QPC ticks.
static SAMPLED_TICKS: AtomicU64 = AtomicU64::new(0);
/// The orphan builds of the sampled steps.
static SAMPLED: AtomicU64 = AtomicU64::new(0);

/// One class of the census.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Kind {
    /// The class's vtable.
    vtable: usize,
    /// Components of it.
    count: u32,
    /// Of them dying or dead.
    ended: u32,
}

/// Add one component of `vtable` to the table; false when the table is full.
fn tally(kinds: &mut [Kind; KINDS], vtable: usize, ended: bool) -> bool {
    let Some(kind) = kinds.iter_mut().find(|k| k.count == 0 || k.vtable == vtable) else { return false };
    kind.vtable = vtable;
    kind.count += 1;
    kind.ended += u32::from(ended);
    true
}

/// The node after `node` in key order; the header when `node` is the last.
pub(super) fn next(node: usize) -> usize {
    let link = |at: usize, offset: usize| Address::new(at + offset).load_plain::<usize>();
    let mut at = link(node, NODE_RIGHT);
    if at != 0 {
        while link(at, NODE_LEFT) != 0 {
            at = link(at, NODE_LEFT);
        }
        return at;
    }
    let mut child = node;
    at = link(child, NODE_PARENT);
    while link(at, NODE_LEFT) != child {
        child = at;
        at = link(child, NODE_PARENT);
    }
    at
}

/// The outer builds of step `tick` before this one: true for the first (the galaxy's). Frame thread.
pub(super) fn first_pass(tick: u64) -> bool {
    let first = BUILT.get() != tick;
    BUILT.set(tick);
    first || !ab::on(Change::Orphans)
}

/// One orphan's build by X4's own body.
pub(super) fn direct(tick: u64, call: impl FnOnce() -> u64) -> u64 {
    DIRECT.fetch_add(1, Relaxed);
    if !tick.is_multiple_of(SAMPLE) {
        return call();
    }
    let start = os::performance_counter() as u64;
    let result = call();
    let spent = (os::performance_counter() as u64).wrapping_sub(start);
    SAMPLED_TICKS.fetch_add(spent, Relaxed);
    SAMPLED.fetch_add(1, Relaxed);
    step_breakdown::record_bcache_qpc(spent.saturating_mul(SAMPLE));
    result
}

/// `orph_*` of the BACKGROUND row (frame thread, between steps).
pub(super) fn fields(row: &mut Row<'_>) {
    // no step built yet: nothing to say, and no universe to ask (the row's unit tests)
    if cfg!(test) || BUILT.get() == 0 {
        return;
    }
    let universe = image::load_global(&universe::global::INSTANCE);
    if universe.is_null() || !gate::active() || gate::loading() {
        return;
    }
    let count = universe.offset(SET_COUNT).load_plain::<u64>();
    row.u64("orph_n", count);
    row.u64("orph_direct", DIRECT.load(Relaxed));
    row.u64("orph_sampled", SAMPLED.load(Relaxed));
    row.u64("orph_ns", step_breakdown::qpc_to_ns(SAMPLED_TICKS.load(Relaxed), step_breakdown::qpc_freq()));
    if count == 0 || count > WALK_MAX {
        return;
    }
    let (mut kinds, mut other) = ([Kind::default(); KINDS], 0u64);
    let (mut work, mut held, mut holds) = (0u64, 0u64, 0u64);
    let header = universe.value() + SET;
    let mut node = universe.offset(SET_FIRST).load_plain::<usize>();
    for _ in 0..count {
        if node == header || node == 0 {
            break;
        }
        let at = Address::new(Address::new(node + NODE_KEY).load_plain::<usize>());
        let pending = at.offset(component::PENDING_CACHE_FLAGS).load_plain::<u32>();
        work += u64::from(pending != 0 || at.offset(SPECS_BELOW).load_plain::<i32>() != 0);
        let hold = at.offset(component::HOLD_COUNT).load_plain::<i32>();
        held += u64::from(hold > 0);
        holds += u64::try_from(hold).unwrap_or(0);
        let ended = at.offset(component::LIFECYCLE).load_plain::<u8>() != 0;
        other += u64::from(!tally(&mut kinds, at.load_plain::<usize>(), ended));
        node = next(node);
    }
    row.u64("orph_work", work);
    row.u64("orph_held", held);
    row.u64("orph_holds", holds);
    kinds.sort_unstable_by_key(|k| core::cmp::Reverse(k.count));
    row.key("orph_top");
    for (i, kind) in kinds.iter().take(NAMED).take_while(|k| k.count != 0).enumerate() {
        row.append_text(if i == 0 { "" } else { "," });
        row.append_hex_u64(image::rva900_of(Address::new(kind.vtable)) as u64);
        row.append_text(":").append_uint(kind.count).append_text(":").append_uint(kind.ended);
    }
    let rest = kinds.iter().skip(NAMED).map(|k| u64::from(k.count)).sum::<u64>() + other;
    row.u64("orph_rest", rest);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// Classes are counted apart, a full table says so.
    #[test]
    fn a_census_by_class() {
        let mut kinds = [Kind::default(); KINDS];
        assert!(
            tally(&mut kinds, 0x10, false) && tally(&mut kinds, 0x20, true) && tally(&mut kinds, 0x10, true)
        );
        assert_eq!(kinds[0], Kind { vtable: 0x10, count: 2, ended: 1 });
        assert_eq!(kinds[1], Kind { vtable: 0x20, count: 1, ended: 1 });
        for i in 2..KINDS {
            assert!(tally(&mut kinds, 0x100 + i, false));
        }
        assert!(!tally(&mut kinds, 0x9999, false) && tally(&mut kinds, 0x20, false));
    }

    /// The walk takes the nodes in key order and ends at the header.
    #[test]
    fn the_walk_is_in_order() {
        // header, then nodes 1..=5 as a tree: 4 over (2 over 1, 3) and 5; words: parent, left, right, _, key
        let mut words = [[0usize; 5]; 6];
        let at = |w: &[[usize; 5]; 6], i: usize| w[i].as_ptr() as usize;
        let links = [(0, 4, 0), (2, 0, 0), (4, 1, 3), (2, 0, 0), (0, 2, 5), (4, 0, 0)];
        let bases: [usize; 6] = core::array::from_fn(|i| at(&words, i));
        for (i, (parent, left, right)) in links.into_iter().enumerate() {
            let link = |k: usize| if k == 0 { 0 } else { bases[k] };
            words[i] = [if i == 4 { bases[0] } else { link(parent) }, link(left), link(right), 0, i];
        }
        let (mut node, mut seen) = (bases[1], Vec::new());
        while node != bases[0] {
            seen.push(bases.iter().position(|b| *b == node).unwrap());
            node = next(node);
        }
        assert_eq!(seen, [1, 2, 3, 4, 5]);
    }

    /// Only the first outer build of a step goes to the writer.
    #[test]
    fn one_writer_pass_a_step() {
        BUILT.set(0);
        assert_eq!((first_pass(7), first_pass(7), first_pass(7), first_pass(8)), (true, false, false, true));
    }
}
