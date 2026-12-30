//! X4's search for a way between two way points of the small traffic links less before it begins (with
//! `X4MP_LANE_WAYS=2`; `X4MP_WAY_POOLS=0` leaves it to X4).
//!
//! The search (0x942a30) keeps what it has seen in two trees, each with room for 1,000 nodes on its stack. It links all
//! 2,000 of them one behind the other before it looks at anything, and most searches need a few. When the traffic
//! round a big station is laid, X4 asks for tens of thousands of ways: in 25 of 27 looks at such a job that stood a
//! second in here, it was at the linking (0x942bc0, 0x942c40; the logs of 104 games' clients, 29 Dec).
//!
//! Now `NODES` of each are linked. A search that needs more gets them from the heap, by X4's own code, as it did
//! before for the 1,001st (0x69b070, 0x5b7f00). The ways it finds are the same: nothing in it goes by a node's address.
//!
//! X4 has its traffic lock whenever it searches, so the bytes change while this thread has it. A list's new end is
//! written before its new length, and the length goes back first: in between a list is only shorter.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::mass_traffic;
use x4::facts::{Site as Fact, SiteKind};
use x4::sync::X4Lock;
use x4::{Row, image, patch};

use super::{lane_ways, v3_register};

/// Nodes of each tree that are linked at the start (X4: 1,000).
const NODES: u8 = 96;
/// The first list's nodes from the frame's base on, and a node's size.
const FIRST: [u32; 2] = [0x9d80, 0x30];
/// The second list's.
const SECOND: [u32; 2] = [0x1_5950, 0x40];

/// X4's instructions: each list's end (`mov [rbp+end], rdi`, the last node's next is none) and its length.
static FACTS: [Fact; 4] = [
    fact(0x94_2bd9, &[0x48, 0x89, 0xbd, 0xe0, 0x58, 0x01, 0x00]),
    fact(0x94_2c59, &[0x48, 0x89, 0xbd, 0x20, 0x53, 0x02, 0x00]),
    fact(0x94_2bbb, &[0x45, 0x8b, 0xc8, 0x66, 0x90]), // mov r9d, r8d (1,000); nop
    fact(0x94_2c31, &[0x41, 0xb9, 0xe8, 0x03, 0x00, 0x00]), // mov r9d, 1000
];
/// What stands there with `NODES`.
static OURS: [&[u8]; 4] = [
    &end(FIRST),
    &end(SECOND),
    &[0x6a, NODES, 0x41, 0x59, 0x90], // push; pop r9; nop
    &[0x41, 0xb9, NODES, 0x00, 0x00, 0x00],
];

/// Not tried in this session.
const UNTRIED: u32 = 0;
/// The lists are short.
const ARMED: u32 = 1;
/// X4's instructions are not the ones above: it links all.
const REFUSED: u32 = 2;
/// Which.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// Steps that found X4 at its traffic, and tried again in the next one.
static WAITED: AtomicU64 = AtomicU64::new(0);

/// The switch, this client's part of it; `v3_register::UNREAD`: not read yet.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);

/// The part is asked for: 0 is off.
pub(super) fn requested() -> bool {
    lane_ways::remembers() && v3_register::read(c"X4MP_WAY_POOLS", &MODE) != 0
}

/// An instruction that is written over as it is.
const fn fact(rva: u32, bytes: &'static [u8]) -> Fact {
    Fact::new(rva, bytes, None, 0, SiteKind::Other, 0)
}

/// `mov [rbp+at], rdi`, `at` the last linked node's next: 16 bytes into it.
const fn end([base, size]: [u32; 2]) -> [u8; 7] {
    let at = (base + (NODES as u32 - 1) * size + 0x10).to_le_bytes();
    [0x48, 0x89, 0xbd, at[0], at[1], at[2], at[3]]
}

/// The lock X4 has whenever it is at the zones' traffic.
fn traffic() -> X4Lock {
    X4Lock::at(image::address(mass_traffic::global::LOCK.rva))
}

/// Ours in the place of X4's, one after the other; false: all are X4's again.
fn shorten() -> bool {
    let swap = |i: usize| patch::cas_bytes(FACTS[i].rva, FACTS[i].original(), OURS[i]);
    let done = (0..FACTS.len()).take_while(|&i| swap(i)).count();
    if done < FACTS.len() {
        put_back(done);
    }
    done == FACTS.len()
}

/// The first `count` as X4 had them, the last one first.
fn put_back(count: usize) -> bool {
    let swap = |i: usize| patch::cas_bytes(FACTS[i].rva, OURS[i], FACTS[i].original());
    (0..count).rev().fold(true, |back, i| swap(i) && back)
}

/// Frame thread, a step begins: tried until X4 is not at its traffic.
pub(super) fn step_begin() {
    if !requested() || STATE.load(Relaxed) != UNTRIED {
        return;
    }
    if !FACTS.iter().all(|fact| image::mapped(fact.rva)) {
        STATE.store(REFUSED, Relaxed);
        return;
    }
    if !traffic().try_enter() {
        WAITED.fetch_add(1, Relaxed);
        return;
    }
    STATE.store(if shorten() { ARMED } else { REFUSED }, Relaxed);
    traffic().leave();
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    STATE.swap(UNTRIED, Relaxed) != ARMED || traffic().plain(|| put_back(FACTS.len()))
}

/// The row's fields: 1 = the lists are short.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("lw_pool", STATE.load(Relaxed));
    row.u64("lw_pool_waited", WAITED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// X4's own ends are those of 1,000 nodes, so ours are those of `NODES`.
    #[test]
    fn the_ends_are_the_last_nodes() {
        for (list, fact, ours) in [(FIRST, &FACTS[0], OURS[0]), (SECOND, &FACTS[1], OURS[1])] {
            let at = |bytes: &[u8]| u32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]);
            assert_eq!(at(fact.original()), list[0] + 999 * list[1] + 0x10);
            assert_eq!(at(ours), list[0] + (u32::from(NODES) - 1) * list[1] + 0x10);
        }
    }

    /// Ours are as long as X4's, and a pushed byte must not be a negative number.
    #[test]
    fn ours_fit() {
        assert!(FACTS.iter().zip(OURS).all(|(fact, ours)| fact.original().len() == ours.len()));
        assert!(NODES > 1 && NODES < 128);
    }
}
