//! X4MP_RAY_TIES (default `1`, `stations`): of two things a ray meets equally near, every PC takes the same one.
//!
//! X4 hands every hit of a ray to a collector that keeps the nearest, and of two equally near the FIRST it is handed.
//! Which comes first follows from the order in which this PC made its bodies, and that order is nobody else's. Two
//! things lie equally near when one stands exactly in the other, and whenever the ray begins inside both: a miner with
//! its nose in the rock. So one gun found its target free and the same gun on the next PC found something in the way.
//!
//! Here equal hits have an order of their own: while a gun looks along its barrel or at its target, the target first and
//! then what belongs to it; then by the thing's portable number, by its runtime number, by the side that was met. It
//! holds for everybody who asks for the nearest thing on a ray (guns, bullets, missiles, bombs, ships, people on foot,
//! scripts), and for the list of all hits a bullet asks for that goes through things.
//!
//! 0: X4's own, only counted; 1: ours. The same value on every client. A client that cannot put it in ends the session
//! (`stations::refused`). Not together with X4MP_HIT_THROUGH, which takes the same entry of X4's.
//! History: docs/native/history/ray_ties.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component::{PARENT, RUNTIME_ID};
use x4::data::physics::proposed::function::CAST_RAY_CLOSEST;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::tls::ThreadLocal;
use x4::{Address, Cell, Row, gate, image};

use super::contact_orient::c_api::owner_key;
use crate::perf::fight_guns::cast_trace;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_RAY_TIES";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch not set: nothing of this is put in.
const UNSET: u32 = 2;

/// The collector of the nearest hit takes a hit (collector, hit).
const NEAREST: u32 = 0x000b_54d0;
/// Its place in the collector's table.
const NEAREST_ENTRY: u32 = 0x02a2_b340;
/// The nearest thing on a ray.
const CAST: u32 = CAST_RAY_CLOSEST.rva;
/// All things on a ray, by nearness.
const CAST_ALL: u32 = 0x000b_c750;

/// Calls of X4's we take, what they call and where our page has the way to our answer: the gun's look along its barrel,
/// its second look at the target, the bullet that goes through things.
const CALLS: [(u32, u32, u32); 3] =
    [(0x0081_7b09, CAST, GUN_WAY), (0x0081_7bde, CAST, GUN_WAY), (0x00d4_f766, CAST_ALL, BULLET_WAY)];
/// Before the gun's calls: `mov [rsp+0x30], rdi; mov [rsp+0x28], rdi; mov [rsp+0x20], rbx`, rdi = 0: X4 gives nothing as
/// the sixth and the seventh word.
const GUN_BEFORE: [u8; 15] =
    [0x48, 0x89, 0x7c, 0x24, 0x30, 0x48, 0x89, 0x7c, 0x24, 0x28, 0x48, 0x89, 0x5c, 0x24, 0x20];
/// The target is in rsi: `mov r8, rsi` for the rule behind the first look, `cmp [rbp-0x28], rsi` behind the second.
const TARGET_IN_RSI: [(u32, &[u8]); 2] =
    [(0x0081_7b1c, &[0x4c, 0x8b, 0xc6]), (0x0081_7be3, &[0x48, 0x39, 0x75, 0xd8])];

/// Our page: `GIVE_TARGET` and the jump to `gun_cast`.
const GUN_WAY: u32 = 0;
/// Our page: the jump to `bullet_cast`.
const BULLET_WAY: u32 = 64;
/// `mov [rsp+0x30], rsi`: the target as the sixth word.
const GIVE_TARGET: [u8; 5] = [0x48, 0x89, 0x74, 0x24, 0x30];
/// A page near X4's code, in reach of its calls.
type Page = CodePage<4096>;

/// A collector: its result.
const KEPT: usize = 0x30;
/// A hit: how near.
const HIT_NEARNESS: usize = 4;
/// A result: the side that was met (three floats).
const SIDE: usize = 0x10;
/// A result: how near; below 0: nothing yet.
const NEARNESS: usize = 0x20;
/// A result: the thing.
const THING: usize = 0x28;
/// A result: the thing's part.
const PART: usize = 0x30;
/// A result's size.
const RESULT: usize = 0x38;

/// The list of all hits is a tree: a node's left one.
const LEFT: usize = 0;
/// A node's parent.
const UP: usize = 8;
/// A node's right one.
const RIGHT: usize = 0x10;
/// 1 in the tree's head.
const IS_HEAD: usize = 0x19;
/// A node's nearness.
const NODE_NEARNESS: usize = 0x20;
/// A node's result.
const NODE_RESULT: usize = 0x30;
/// The most hits of one nearness that are put in order together.
const MOST: usize = 32;
/// The most parents a thing has.
const DEEPEST: usize = 64;

/// X4's collector.
type Nearest = extern "C" fn(Address, Address);
/// A word we only hand on.
type W = usize;
/// X4's two casts: four words in registers and eleven on the stack.
type Cast = extern "C" fn(W, Address, W, W, W, W, W, W, W, W, W, W, W, W, W) -> W;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// Our page, kept for the process's life.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Which of `CALLS` are ours now (bits).
static TAKEN: Cell<u32> = Cell::new(0);
/// What this thread's gun aims at while it looks.
static AIM: ThreadLocal<usize> = ThreadLocal::new(0);

/// Looks of guns. Alike on every PC.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// The sum of what they met. Alike on every PC.
static MET: AtomicU64 = AtomicU64::new(0);
/// The equal hits by what became of them.
static TIES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// All equal hits.
const SEEN: usize = 0;
/// Those where ours is not X4's first.
const TURNED: usize = 1;
/// Those the target decided.
const AIMED: usize = 2;
/// Those nothing decided.
const OPEN: usize = 3;
/// Those only the runtime numbers decided: neither thing has a portable key.
const BARE: usize = 4;
/// The equal hits by who looked.
static WHO: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// A gun, along its barrel or at its target.
const GUN: usize = 0;
/// Whoever else asks for the nearest thing.
const OTHER: usize = 1;
/// A bullet that goes through things.
const LIST: usize = 2;

/// The switch: 0, 1, or `UNSET` (no build of ours: the native Linux X4).
fn requested() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// The switch's value for its text.
fn read(text: &[u8]) -> u32 {
    match text {
        b"0" => 0,
        b"1" => 1,
        _ => UNSET,
    }
}

// ---- the order ----

/// A hit's place among those equally near; the smallest is taken.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    /// 0 the gun's target, 1 a thing of the target's, 2 any other.
    target: u8,
    /// 0 a portable number, 1 a runtime number, 2 none.
    kind: u8,
    /// The number of that kind.
    number: u64,
    /// The side that was met (the floats' bits): two hits on one thing.
    side: [u32; 3],
}

/// How `thing` stands to the gun's target `aim`: X4's own rule calls the way clear for the target and all below it.
fn stands(thing: Address, aim: Address) -> u8 {
    if aim.is_null() || thing.is_null() {
        return 2;
    }
    let mut at = thing;
    for step in 0..DEEPEST {
        if at == aim {
            return u8::from(step != 0);
        }
        at = at.offset(PARENT.offset).read::<Address>().unwrap_or(Address::NULL);
        if at.is_null() {
            break;
        }
    }
    2
}

/// The number of a thing and its kind; `key`: a runtime number's portable one, 0 when it has none.
fn number(thing: Address, key: fn(u64) -> u64) -> (u8, u64) {
    let runtime =
        if thing.is_null() { 0 } else { thing.offset(RUNTIME_ID.offset).read::<u64>().unwrap_or(0) };
    if runtime == 0 {
        return (2, 0);
    }
    match key(runtime) {
        0 => (1, runtime),
        portable => (0, portable),
    }
}

/// The rank of what stands in `result`.
fn rank(result: Address, aim: Address, key: fn(u64) -> u64) -> Rank {
    let thing = result.offset(THING).load_plain::<Address>();
    let (kind, number) = number(thing, key);
    Rank { target: stands(thing, aim), kind, number, side: result.offset(SIDE).load_plain() }
}

/// Notes a decision between two equal hits, `old` X4's and `new` the later one; true: the later one is taken.
fn decide(who: usize, old: (Rank, Address), new: (Rank, Address)) -> bool {
    WHO[who].fetch_add(1, Relaxed);
    let is_turned = new.0 < old.0;
    let part = |result: Address| result.offset(PART).load_plain::<usize>();
    TIES[SEEN].fetch_add(1, Relaxed);
    TIES[TURNED].fetch_add(is_turned.into(), Relaxed);
    TIES[AIMED].fetch_add((new.0.target != old.0.target).into(), Relaxed);
    // one thing, met on one side, in two of its parts
    TIES[OPEN].fetch_add((new.0 == old.0 && part(new.1) != part(old.1)).into(), Relaxed);
    let is_bare = new.0.target == old.0.target && (new.0.kind, old.0.kind) == (1, 1);
    TIES[BARE].fetch_add((is_bare && new.0.number != old.0.number).into(), Relaxed);
    is_turned
}

// ---- the nearest hit ----

/// A result of our own, aligned as X4's.
#[repr(C, align(16))]
struct Block([u8; 0x40]);

/// The collector is handed a hit; `x4` is X4's own way to take it.
fn take(
    collector: Address,
    hit: Address,
    aim: Address,
    is_on: bool,
    x4: impl Fn(Address, Address),
    key: fn(u64) -> u64,
) {
    let slot = collector.offset(KEPT);
    let kept = slot.load_plain::<Address>();
    if kept.offset(NEARNESS).load_plain::<f32>() != hit.offset(HIT_NEARNESS).load_plain::<f32>() {
        return x4(collector, hit);
    }
    // X4's own code works the hit out, in a result of our own
    let mut block = Block([0; 0x40]);
    let own = Address::new((&raw mut block) as usize);
    own.offset(NEARNESS).store_plain(-1.0_f32);
    slot.store_plain(own);
    x4(collector, hit);
    slot.store_plain(kept);
    let who = if aim.is_null() { OTHER } else { GUN };
    if decide(who, (rank(kept, aim, key), kept), (rank(own, aim, key), own)) && is_on {
        kept.store_plain(own.load_plain::<[u8; RESULT]>());
    }
}

/// The key a thing has on every PC, by its number on this one; 0 = it has none.
fn key_of(runtime: u64) -> u64 {
    owner_key(runtime)
}

/// X4's entry, on every thread that asks for the nearest thing on a ray.
extern "C" fn nearest(collector: Address, hit: Address) {
    let Some(x4) = image::address(NEAREST).as_c_fn::<Nearest>() else { return };
    let aim = Address::new(AIM.get());
    take(collector, hit, aim, requested() == 1, |collector, hit| x4(collector, hit), key_of);
}

/// A gun looks along its barrel, or at its target (`target`, from our page; X4 itself gives 0 there).
#[allow(clippy::too_many_arguments)]
extern "C" fn gun_cast(
    scene: W,
    result: Address,
    from: W,
    ray: W,
    frame: W,
    target: W,
    g: W,
    h: W,
    i: W,
    j: W,
    k: W,
    l: W,
    m: W,
    n: W,
    o: W,
) -> W {
    let Some(x4) = image::address(CAST).as_c_fn::<Cast>() else { return 0 };
    AIM.set(target);
    let answer = x4(scene, result, from, ray, frame, 0, g, h, i, j, k, l, m, n, o);
    AIM.set(0);
    let places = [scene, frame, from, ray].map(Address::new);
    cast_trace::note(places, Address::new(target), result);
    let near = result.offset(NEARNESS).load_plain::<f32>();
    let met = if near < 0.0 { (3, 0) } else { number(result.offset(THING).load_plain(), key_of) };
    LOOKS.fetch_add(1, Relaxed);
    MET.fetch_add(look_sum(gate::tick(), met, near.to_bits()), Relaxed);
    answer
}

/// One look's part of the sum, which does not hang on the order of the looks.
fn look_sum(step: u64, met: (u8, u64), near: u32) -> u64 {
    let mut sum = step ^ met.1.rotate_left(17) ^ u64::from(near).rotate_left(40) ^ u64::from(met.0);
    for _ in 0..2 {
        sum = (sum ^ sum >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    }
    sum ^ sum >> 31
}

// ---- all hits ----

/// The bullet that goes through things asks for all of them (`list`: its tree's head).
#[allow(clippy::too_many_arguments)]
extern "C" fn bullet_cast(
    scene: W,
    list: Address,
    from: W,
    ray: W,
    frame: W,
    f: W,
    g: W,
    h: W,
    i: W,
    j: W,
    k: W,
    l: W,
    m: W,
    n: W,
    o: W,
) -> W {
    let Some(x4) = image::address(CAST_ALL).as_c_fn::<Cast>() else { return 0 };
    let answer = x4(scene, list, from, ray, frame, f, g, h, i, j, k, l, m, n, o);
    order(list.load_plain(), requested() == 1, key_of);
    answer
}

/// Whether `node` is the tree's head: no hit, the end of every way.
fn is_head(node: Address) -> bool {
    node.offset(IS_HEAD).load_plain::<u8>() != 0
}

/// The node behind `node`; the head behind the last.
fn next(node: Address) -> Address {
    let mut at = node.offset(RIGHT).load_plain::<Address>();
    if !is_head(at) {
        loop {
            let left = at.offset(LEFT).load_plain::<Address>();
            if is_head(left) {
                return at;
            }
            at = left;
        }
    }
    let mut below = node;
    at = node.offset(UP).load_plain();
    while !is_head(at) && at.offset(RIGHT).load_plain::<Address>() == below {
        below = at;
        at = at.offset(UP).load_plain();
    }
    at
}

/// Puts the hits of one nearness in order: the nodes stay, their results change places.
fn order(head: Address, is_on: bool, key: fn(u64) -> u64) {
    let nearness = |node: Address| node.offset(NODE_NEARNESS).load_plain::<f32>();
    let mut node = head.offset(LEFT).load_plain::<Address>();
    while !is_head(node) {
        let (near, mut count) = (nearness(node), 0);
        let mut equal = [Address::NULL; MOST];
        // the first one unasked: a nearness that is no number equals nothing, not even itself
        loop {
            equal[count] = node.offset(NODE_RESULT);
            count += 1;
            node = next(node);
            if is_head(node) || nearness(node) != near || count == MOST {
                break;
            }
        }
        let equal = &equal[..count];
        for (i, &here) in equal.iter().enumerate() {
            for &later in &equal[i + 1..] {
                let ranks = [here, later].map(|result| (rank(result, Address::NULL, key), result));
                if decide(LIST, ranks[0], ranks[1]) && is_on {
                    let first = here.load_plain::<[u8; RESULT]>();
                    here.store_plain(later.load_plain::<[u8; RESULT]>());
                    later.store_plain(first);
                }
            }
        }
    }
}

// ---- in and out ----

/// A step begins (frame thread): everything is ours before its first gun looks, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if requested() != UNSET => {
            let is_taken = arm();
            if !is_taken {
                let _ = give_back();
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !is_ours() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take X4's looks, or lost them: the others go on with ours.
pub(crate) fn refused() -> bool {
    requested() == 1 && ARMED.load(Relaxed) == 2
}

/// Our collector.
fn ours() -> Address {
    Code::of::<Nearest>(nearest).address()
}

/// The bytes of call `c`: X4's and ours.
fn bytes(page: Page, c: usize) -> Option<[[u8; 5]; 2]> {
    let (site, x4s, way) = CALLS[c];
    let call = |to: Address| {
        let far = patch::rel32(image::address(site), to);
        i32::try_from(far).ok().map(|_| patch::call_bytes(far))
    };
    Some([call(image::address(x4s))?, call(page.address_at(way)?)?])
}

/// Our page near X4's code, written once.
fn page() -> Option<Page> {
    if PAGE.get().is_none() {
        let page = Page::near(CAST_RAY_CLOSEST, |page| (0..CALLS.len()).all(|c| bytes(page, c).is_some()))?;
        let is_written = page.write(|to| {
            to.fill_int3(0, 4096)
                && to.copy(GUN_WAY, &GIVE_TARGET)
                && to.jump(GUN_WAY + GIVE_TARGET.len() as u32, Code::of::<Cast>(gun_cast))
                && to.jump(BULLET_WAY, Code::of::<Cast>(bullet_cast))
        });
        PAGE.set(is_written.then_some(page));
    }
    PAGE.get()
}

/// The code around the gun's two looks is the one we know.
fn is_known() -> bool {
    let before = |site: u32| image::bytes_are(site - GUN_BEFORE.len() as u32, &GUN_BEFORE);
    before(CALLS[0].0)
        && before(CALLS[1].0)
        && TARGET_IN_RSI.iter().all(|(at, code)| image::bytes_are(*at, code))
}

/// All of it ours, or false.
fn arm() -> bool {
    let Some(page) = page().filter(|_| is_known()) else { return false };
    calls(page, true) && patch::swap_entry(image::address(NEAREST_ENTRY), image::address(NEAREST), ours())
}

/// All of it still stands as we wrote it.
fn is_ours() -> bool {
    image::address(NEAREST_ENTRY).load_plain::<Address>() == ours()
        && PAGE.get().is_some_and(|page| {
            (0..CALLS.len()).all(|c| bytes(page, c).is_some_and(|b| image::bytes_are(CALLS[c].0, &b[1])))
        })
}

/// The three calls ours (`on`), or X4's again; the second lies across two blocks, so nobody runs meanwhile.
fn calls(page: Page, on: bool) -> bool {
    let Some(held) = patch::freeze() else { return false };
    let mut is_done = true;
    for (c, (site, ..)) in CALLS.iter().enumerate() {
        if (TAKEN.get() & 1 << c != 0) == on {
            continue;
        }
        let is_swapped = bytes(page, c).is_some_and(|[x4s, ours]| {
            let (from, to) = if on { (x4s, ours) } else { (ours, x4s) };
            patch::cas_bytes(*site, &from, &to)
        });
        if is_swapped {
            TAKEN.set(TAKEN.get() ^ 1 << c);
        }
        is_done &= is_swapped;
    }
    held.thaw();
    is_done
}

/// X4's calls and entry back; false: one was somebody else's.
fn give_back() -> bool {
    let entry = image::address(NEAREST_ENTRY);
    let is_back =
        entry.load_plain::<Address>() != ours() || patch::swap_entry(entry, ours(), image::address(NEAREST));
    let has_calls = TAKEN.get() == 0 || PAGE.get().is_some_and(|page| calls(page, false));
    is_back && has_calls
}

/// At the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    let is_back = ARMED.swap(0, Relaxed) == 0 || give_back();
    for count in [&LOOKS, &MET].into_iter().chain(&TIES).chain(&WHO) {
        count.store(0, Relaxed);
    }
    is_back
}

/// The status row's fields. `rt_armed` 1 ours, 2 refused; `rt_on` 1 our order, 0 X4's own. Alike on every PC: the looks
/// of guns and the sum of what they met (`rt_looks`, `rt_met`). A PC's own, for X4 hands hits over in its own order:
/// `rt_ties` = equal hits : of them ours is not X4's first : the target decided : nothing decided : only the runtime
/// numbers decided; `rt_who` = the equal hits of guns : of all others : in the lists of bullets that go through things.
pub(crate) fn fields(row: &mut Row<'_>) {
    if requested() == UNSET {
        return;
    }
    row.uint("rt_armed", ARMED.load(Relaxed)).uint("rt_on", requested());
    row.u64("rt_looks", LOOKS.load(Relaxed));
    row.key("rt_met").append_hex64(MET.load(Relaxed));
    row.u64("rt_ties", TIES[SEEN].load(Relaxed));
    for count in &TIES[TURNED..] {
        row.append_text(":").append_u64(count.load(Relaxed));
    }
    row.u64("rt_who", WHO[GUN].load(Relaxed));
    for count in &WHO[OTHER..] {
        row.append_text(":").append_u64(count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::boxed::Box;
    use std::vec::Vec;

    use super::*;

    /// Memory of X4's, 16-aligned, that stays where it is.
    fn piece() -> Address {
        Address::new(Box::leak(Box::new([0u128; 16])).as_ptr() as usize)
    }

    /// A thing with this runtime number, below `parent`.
    fn thing(runtime: u64, parent: Address) -> Address {
        let thing = piece();
        thing.offset(RUNTIME_ID.offset).store_plain(runtime);
        thing.offset(PARENT.offset).store_plain(parent);
        thing
    }

    /// The portable number: the runtime numbers of two PCs differ by 1,000; things from 900 on have none.
    fn key(runtime: u64) -> u64 {
        if runtime % 1000 < 900 { 500 - runtime % 1000 } else { 0 }
    }

    /// A hit as the tests' X4 has it: how near, and in place of the shape's number the result's thing and side.
    fn hit(near: f32, thing: Address, side: f32) -> Address {
        let hit = piece();
        hit.offset(HIT_NEARNESS).store_plain(near);
        hit.offset(0x10).store_plain(thing);
        hit.offset(0x20).store_plain(side);
        hit
    }

    fn store(result: Address, hit: Address) {
        result.offset(NEARNESS).store_plain(hit.offset(HIT_NEARNESS).load_plain::<f32>());
        result.offset(THING).store_plain(hit.offset(0x10).load_plain::<Address>());
        result.offset(SIDE).store_plain(hit.offset(0x20).load_plain::<f32>());
    }

    /// X4's 0xb54d0: the first of the nearest.
    fn x4(collector: Address, hit: Address) {
        let result = collector.offset(KEPT).load_plain::<Address>();
        let kept = result.offset(NEARNESS).load_plain::<f32>();
        if kept < 0.0 || hit.offset(HIT_NEARNESS).load_plain::<f32>() < kept {
            store(result, hit);
        }
    }

    /// What a ray keeps that is handed `hits` in this order: the thing and the side.
    fn cast(hits: &[Address], aim: Address, is_on: bool) -> (Address, f32) {
        let (collector, result) = (piece(), piece());
        result.offset(NEARNESS).store_plain(-1.0_f32);
        collector.offset(KEPT).store_plain(result);
        for &hit in hits {
            take(collector, hit, aim, is_on, x4, key);
            assert_eq!(collector.offset(KEPT).load_plain::<Address>(), result);
        }
        (result.offset(THING).load_plain(), result.offset(SIDE).load_plain())
    }

    /// Every order of `hits`.
    fn orders(hits: &[Address]) -> Vec<Vec<Address>> {
        if hits.len() < 2 {
            return Vec::from([hits.to_vec()]);
        }
        let mut all = Vec::new();
        for i in 0..hits.len() {
            let mut rest = hits.to_vec();
            let first = rest.remove(i);
            all.extend(orders(&rest).into_iter().map(|mut order| {
                order.insert(0, first);
                order
            }));
        }
        all
    }

    #[test]
    fn the_switch_has_two_values() {
        assert_eq!([&b"0"[..], b"1", b"", b"2", b"11"].map(read), [0, 1, UNSET, UNSET, UNSET]);
    }

    /// Two stations in one place, something nearer to come and something behind: in every order the same one is kept.
    /// With the switch off it is X4's first: two PCs differ.
    #[test]
    fn twins_are_one_and_the_same_on_every_pc() {
        let far = hit(0.9, thing(3, Address::NULL), 1.0);
        let twins = [1, 2].map(|n| thing(n, Address::NULL));
        let [a, b] = twins.map(|twin| hit(0.785_698, twin, 1.0));
        let (without, with) = (Address::NULL, twins[0]);
        for hits in orders(&[a, b, far]) {
            assert_eq!(cast(&hits, without, true).0, twins[1], "the smaller portable number");
            assert_eq!(cast(&hits, with, true).0, twins[0], "the gun's target");
        }
        assert_ne!(cast(&[a, b, far], without, false).0, cast(&[b, a, far], without, false).0);
        // the other PC's runtime numbers are others
        let here = [1001, 1002].map(|n| thing(n, Address::NULL));
        let hits = here.map(|twin| hit(0.785_698, twin, 1.0));
        assert_eq!(cast(&hits, without, true).0, here[1]);
    }

    /// The muzzle inside the ship's own hull and in the rock: the rock is what the gun aims at.
    #[test]
    fn a_part_of_the_target_is_the_target() {
        let (station, hull) = (thing(7, Address::NULL), thing(499, Address::NULL));
        let module = thing(8, thing(9, station));
        let hits = [hit(0.0, hull, 1.0), hit(0.0, module, 1.0)];
        for hits in orders(&hits) {
            assert_eq!(cast(&hits, station, true).0, module);
            assert_eq!(cast(&hits, Address::NULL, true).0, hull);
        }
        let both = orders(&[hits[0], hits[1], hit(0.0, station, 1.0)]);
        assert!(both.iter().all(|hits| cast(hits, station, true).0 == station), "itself before its parts");
    }

    /// A thing without a portable number comes behind those with one; one thing met on two sides is met on one.
    #[test]
    fn everything_has_its_place() {
        let (nameless, named) = (thing(950, Address::NULL), thing(5, Address::NULL));
        for hits in orders(&[hit(0.5, nameless, 1.0), hit(0.5, named, 2.0), hit(0.5, named, 1.0)]) {
            assert_eq!(cast(&hits, Address::NULL, true), (named, 1.0));
        }
        // nearer is nearer, whoever it is
        for hits in orders(&[hit(0.4, nameless, 1.0), hit(0.5, named, 2.0)]) {
            assert_eq!(cast(&hits, named, true).0, nameless);
        }
    }

    /// A tree of X4's with `hits` as they came: a node's children by nearness, an equal one to the right.
    fn tree(hits: &[Address]) -> Address {
        let head = piece();
        let link = |node: Address, place: usize, to: Address| node.offset(place).store_plain(to);
        [LEFT, UP, RIGHT].map(|place| link(head, place, head));
        head.offset(IS_HEAD).store_plain(1u8);
        for &hit in hits {
            let node = piece();
            let near = hit.offset(HIT_NEARNESS).load_plain::<f32>();
            node.offset(NODE_NEARNESS).store_plain(near);
            store(node.offset(NODE_RESULT), hit);
            let (mut up, mut at, mut is_left) = (head, head.offset(UP).load_plain::<Address>(), true);
            while !is_head(at) {
                up = at;
                is_left = near < at.offset(NODE_NEARNESS).load_plain::<f32>();
                at = at.offset(if is_left { LEFT } else { RIGHT }).load_plain();
            }
            [(LEFT, head), (UP, up), (RIGHT, head)].map(|(place, to)| link(node, place, to));
            if up == head {
                [LEFT, UP, RIGHT].map(|place| link(head, place, node));
            } else {
                link(up, if is_left { LEFT } else { RIGHT }, node);
                if is_left && head.offset(LEFT).load_plain::<Address>() == up {
                    link(head, LEFT, node);
                }
            }
        }
        head
    }

    fn walk(head: Address) -> Vec<(f32, Address)> {
        let mut all = Vec::new();
        let mut node = head.offset(LEFT).load_plain::<Address>();
        while !is_head(node) {
            let result = node.offset(NODE_RESULT);
            assert_eq!(
                node.offset(NODE_NEARNESS).load_plain::<f32>(),
                result.offset(NEARNESS).load_plain::<f32>()
            );
            all.push((result.offset(NEARNESS).load_plain(), result.offset(THING).load_plain()));
            node = next(node);
        }
        all
    }

    /// The bullet that goes through things meets them in one order, however they came.
    #[test]
    fn a_list_of_hits_has_one_order() {
        let things = [1, 2, 3, 4, 5].map(|n| thing(n, Address::NULL));
        let near = [0.5, 0.2, 0.5, 0.5, 0.7];
        let hits = [0, 1, 2, 3, 4].map(|i| hit(near[i], things[i], 1.0));
        let wanted =
            [(0.2, things[1]), (0.5, things[3]), (0.5, things[2]), (0.5, things[0]), (0.7, things[4])];
        let mut others = 0;
        for hits in orders(&hits) {
            let head = tree(&hits);
            others += usize::from(walk(head) != wanted);
            order(head, false, key);
            assert_eq!(walk(head).len(), 5);
            order(head, true, key);
            assert_eq!(walk(head), wanted);
        }
        assert_eq!(others, 100, "X4's own order was another one in five of six");
        order(tree(&[]), true, key);
    }

    /// A nearness that is no number equals nothing, not even itself: the way through the tree still ends.
    #[test]
    fn a_nearness_that_is_no_number_is_passed() {
        let things = [1, 2, 3].map(|n| thing(n, Address::NULL));
        for hits in orders(&[(f32::NAN, 0), (0.5, 1), (0.5, 2)].map(|(near, i)| hit(near, things[i], 1.0))) {
            let head = tree(&hits);
            order(head, true, key);
            let mut node = head.offset(LEFT).load_plain::<Address>();
            let mut met = 0;
            while !is_head(node) {
                met += 1;
                node = next(node);
            }
            assert_eq!(met, 3);
        }
        order(tree(&[hit(f32::NAN, things[0], 1.0)]), true, key);
    }

    /// Two things without a portable key: only their runtime numbers are left to decide, and the row says so.
    #[test]
    fn runtime_numbers_alone_are_counted() {
        let bare = || TIES[BARE].load(Relaxed);
        let ranked = |kind, number| (Rank { target: 2, kind, number, side: [0; 3] }, piece());
        let before = bare();
        assert!(decide(OTHER, ranked(1, 8), ranked(1, 7)));
        assert!(bare() > before);
    }

    /// The second look's call lies across two blocks of 16 bytes: why nobody may run while it is written.
    #[test]
    fn the_second_call_needs_a_standstill() {
        let blocks = CALLS.map(|(site, ..)| site / 16 != (site + 4) / 16);
        assert_eq!(blocks, [false, true, false]);
    }

    /// The sum of the looks hangs on what was met, not on who looked first.
    #[test]
    fn the_sum_knows_what_was_met() {
        let (one, two) = (look_sum(7, (0, 11), 1), look_sum(7, (0, 12), 1));
        assert_ne!(one, two);
        assert_ne!(one, look_sum(8, (0, 11), 1));
        assert_ne!(one, look_sum(7, (0, 11), 2));
        assert_eq!(one.wrapping_add(two), two.wrapping_add(one));
    }
}
