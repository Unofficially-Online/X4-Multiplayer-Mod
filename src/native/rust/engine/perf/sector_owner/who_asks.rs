//! OF TWO BODIES THE SAME ONE SAYS ON EVERY PC WHETHER THEY TOUCH (row 535).
//! READING: of two bodies that are awake the physics asks one alone, the one that comes first in its list of those that are
//! (0x149f0d4, 0x149f0fd; for fast ones 0x13d8644), and that list is in each PC's own order. X4's answers are not always the same
//! from both sides (0xc6fa0): a ship lets everything that flies touch it (filter 5); one on its way out of a yard and a drone of a
//! swarm let no ship (filter 6; a drone is of group 9 there, a ship of 8), one of the mass traffic neither (9), and a missile
//! nothing but missiles (16). So such a pair touches on the PC where the ship came first, and passes through where the other did.
//! MEASURED (yard535-0595w8-4, both logs): a small ship on its way out of a wharf (filter 6) and one that was out (5), both words
//! alike on both PCs, stood the other way round in the two lists in 5,085, touched in 5,086 on PC 2 alone, and the game parted.
//!
//! So where the two answers are not the same, and both can move, every PC goes by the same one:
//! - A NO COUNTS, whoever comes first in the list. X4 gives these filters so that nobody bumps into who has them (READING),
//!   and X4 alone lets such a pair pass nearly always: MEASURED by share-audit, order535-0595w10-red1, where X4's order stood,
//!   355,279 of 375,798 looks. Until 0595w11 the older one was asked here too, and so nearly all of these might touch: in step
//!   on every PC, but not as X4 flies them.
//! - A MISSILE'S NO DOES NOT: there the older one in the game is asked, by the order the two bodies of a contact are put in
//!   (determinism/physics/contact_orient), mostly what it flies at, and the missile bursts.
//! WHAT IS OTHERWISE THAN IN X4: of the first kind X4 lets a few touch, and here none does.
//! A RAY IS NO BODY, AND X4 ANSWERS FOR IT. Its rays and its other questions to the physics come through the same entry, both ways
//! round, with a word of their own that is in no body (0xbbb00), and both must say yes. Until 0595w16 such a word was taken for
//! a body's: what lies beside it was read for its age, by which the other one was nearly always the older, and where the ray is
//! of a missile's group (a bullet's, a missile's, a gun's line of fire) its own no was overruled (READING). MEASURED
//! (r60on-dayB-0595w13-1): of 1,403,780 looks that did not say the same 1,403,488 were answered as X4 does, 28 and 76 on the
//! two PCs were turned to a yes. X4 gives a body the place of its thing as a number of 25 bits, and a ray -1.
//! NOT COVERED: a missile and another body, both without an owner, which have no order but the PC's own. And a game without
//! owners of sectors: there the lists are alike, as every body wakes in the same step on every PC; behind a late join that is
//! not known.
//!
//! `sown_tq_ours`: 1, X4's question is ours: 'I stand'. `sown_tq_asked`: times the two answers were not the same, and of
//! these `sown_tq_touched`: times the two may touch now, and `sown_tq_passed`: times they pass. `sown_tq_passes`: times X4
//! would have let them touch, and they pass; `sown_tq_meets`: times it would have let them pass, and they may touch. Two
//! bodies of one thing never touch and are not counted. `sown_tq_nobodys`: a missile and another body, both without an owner. `sown_tq_last`: the key
//! of the last body asked instead. All of them each PC's own: how often a pair is looked at goes by the PC's own tree, and it is
//! looked at before anybody knows how near the two are.
//! `X4MP_TOUCH_ORDER=0`, the same on every PC: X4's order, and the numbers say what it is.
//! A PC on which X4's entry is not as we know it does not begin such a session (`stations::unprepared`, asked before the load): it
//! would play in X4's order and say nothing. In a game that runs nothing is ended for it: there `sown_tq_ours` is 0.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::collision_group_filter::proposed::{self, MAY_MEET};
use x4::data::jolt_body::proposed::{COLLISION_GROUP, MOTION_TYPE};
use x4::hook::Code;
use x4::{Address, Row, image, net, patch};

use super::events::count;
use crate::determinism::physics::contact_orient;

/// Whether two bodies may touch: the filter of the one that is asked, its own word, the other's word.
type AskFn = extern "C" fn(Address, Address, Address) -> bool;
/// The switch.
const SWITCH: &CStr = c"X4MP_TOUCH_ORDER";
/// In a body's word, behind its filter: the group it is of.
const GROUP: usize = 8;
/// Behind it: whose body it is. X4 lets no two of one thing touch.
const WHOSE: usize = 0xc;
/// There: a ray's, or another question to the physics, and no body's.
const NO_BODY: u32 = u32::MAX;
/// The group of missiles.
const MISSILES: u32 = 7;
/// So many groups there are.
const GROUPS: u32 = 0x13;
/// A body that cannot move: it is in no list, so the other one is always asked.
const STANDS: u8 = 0;

/// X4's entry is ours: 'I stand'.
static IS_OURS: AtomicBool = AtomicBool::new(false);
/// The switch is not off.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The numbers of the head.
static ASKED: AtomicU64 = AtomicU64::new(0);
static PASSES: AtomicU64 = AtomicU64::new(0);
static MEETS: AtomicU64 = AtomicU64::new(0);
static TOUCHED: AtomicU64 = AtomicU64::new(0);
static PASSED: AtomicU64 = AtomicU64::new(0);
static NOBODYS: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);

/// A body's place in the order: what its number is, the number, which of its owner's bodies it is.
pub(super) type Rank = (u32, u64, u8);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&ASKED, &TOUCHED, &PASSED, &PASSES, &MEETS, &NOBODYS, &LAST]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// X4's entry is ours from the first step on in which sectors may have owners.
pub(crate) fn step_begin() {
    if super::requested() && !IS_OURS.load(Relaxed) && image::mapped(proposed::site::CAN_TOUCH_SLOT.rva) {
        IS_OURS.store(patch::swap_entry(entry(), x4s(), code()), Relaxed);
    }
}

/// Before a session with owners begins: X4's entry is X4's own, or ours from the last one, so it can be taken.
pub(crate) fn prepared() -> bool {
    let stands = || entry().read::<Address>();
    image::mapped(proposed::site::CAN_TOUCH_SLOT.rva)
        && stands().is_some_and(|own| own == x4s() || own == code())
}

/// It is X4's again.
pub(crate) fn restore() -> bool {
    !IS_OURS.swap(false, Relaxed) || patch::swap_entry(entry(), code(), x4s())
}

/// Where it stands.
fn entry() -> Address {
    image::address(proposed::site::CAN_TOUCH_SLOT.rva)
}

/// What X4 has there.
fn x4s() -> Address {
    image::address(proposed::site::CAN_TOUCH.rva)
}

/// What we have.
fn code() -> Address {
    Code::of::<AskFn>(asks).address()
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_tq_ours", IS_OURS.load(Relaxed).into()).u64("sown_tq_asked", ASKED.load(Relaxed));
    row.u64("sown_tq_touched", TOUCHED.load(Relaxed)).u64("sown_tq_passed", PASSED.load(Relaxed));
    row.u64("sown_tq_passes", PASSES.load(Relaxed)).u64("sown_tq_meets", MEETS.load(Relaxed));
    row.u64("sown_tq_nobodys", NOBODYS.load(Relaxed)).hex_u64("sown_tq_last", LAST.load(Relaxed));
}

/// See `AskFn`; on any of the physics' threads.
extern "C" fn asks(filter: Address, one: Address, other: Address) -> bool {
    let Some(x4s) = x4s().as_c_fn::<AskFn>() else { return false };
    let Some(is_turned) = is_turned(filter, one, other, contact_orient::rank_body) else {
        return x4s(filter, one, other);
    };
    let may_touch = if is_turned && IS_ON.load(Relaxed) {
        x4s(other.load_plain::<Address>(), other, one)
    } else {
        x4s(filter, one, other)
    };
    count(if may_touch { &TOUCHED } else { &PASSED });
    may_touch
}

/// X4 asks the body with the word `one` and this `filter`: is the one with the word `other` to be asked instead? None: both say
/// the same, or X4 never asks the other one. See the head.
pub(super) fn is_turned(
    filter: Address,
    one: Address,
    other: Address,
    rank: impl Fn(Address) -> Rank,
) -> Option<bool> {
    let back = other.load_plain::<Address>();
    let [own, its] = [one, other].map(|word| word.offset(WHOSE).load_plain::<u32>());
    if back.is_null() || own == its || own == NO_BODY || its == NO_BODY {
        return None;
    }
    let touches = lets(filter, other);
    if touches == lets(back, one) {
        return None;
    }
    let bodies = [one, other].map(|word| Address::new(word.value() - COLLISION_GROUP));
    if bodies.iter().any(|body| body.offset(MOTION_TYPE).load_plain::<u8>() == STANDS) {
        return None;
    }
    count(&ASKED);
    let says_no = if touches { other } else { one };
    let is_missile = says_no.offset(GROUP).load_plain::<u32>() == MISSILES;
    let [first, second] = bodies.map(rank);
    if is_missile && [first.0, second.0] == [contact_orient::RANK_BODY_ID; 2] {
        count(&NOBODYS);
        return Some(false);
    }
    let is_turned = if is_missile { second < first } else { touches };
    if is_turned {
        count(if touches { &PASSES } else { &MEETS });
        LAST.store(second.1, Relaxed);
    }
    Some(is_turned)
}

/// Whether the body with this `filter` lets the one with this `word` touch it, before the list of pairs is asked.
fn lets(filter: Address, word: Address) -> bool {
    let group = word.offset(GROUP).load_plain::<u32>();
    group < GROUPS && filter.offset(MAY_MEET).load_plain::<u32>() >> group & 1 != 0
}
