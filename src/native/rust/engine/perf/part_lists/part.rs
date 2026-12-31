//! One part in X4's walk: whether its Move does anything, and the parts that hang on it in X4's order.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, positional};
use x4::{Address, image, tls};

use super::quiet;
use crate::perf::m2_bypasses::dispatch;

/// X4's Move of a part.
pub(super) type Move = extern "C" fn(usize);
/// X4's question whether a part is of a class.
type IsClass = extern "C" fn(usize, i32) -> u8;
/// A movement controller's update: the controller, the game time.
pub(super) type Update = extern "C" fn(usize, f64);

/// The three Moves that do nothing of their own for a part at rest: Positional's, Destructible's, Component's.
const MOVES: [u32; 3] = [positional::function::MOVE.rva, 0x51_6910, 0x3e_4f40];
/// Where they stand in this image (0: not asked yet).
static MOVES_AT: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
/// The class of galaxies, clusters, sectors, zones and highways: what hangs on them comes and goes all the time.
const SPACE: i32 = 0x76;
/// The two bodies of a Destructible: its Move carries the second one along with the first.
const BODIES: usize = 0x260;
/// A controller's update in its table.
const UPDATE: usize = 0x108;
/// X4 asks a controller from this attention on.
const NEAR: i32 = 5;
/// This thread's game time, and whether it is ready, in X4's block of thread variables.
const TIME: [usize; 2] = [0x300, 0x10];

/// A class's Move is Positional's.
const PLAIN: u64 = 1;
/// It is Destructible's.
const SOLID: u64 = 2;
/// It is Component's.
const BARE: u64 = 4;
/// The class is one of `SPACE`.
const IN_SPACE: u64 = 8;
/// The place of a cache is written.
const KNOWN: u64 = 0x80;
/// The bits below a table's address in a cache's place.
const BITS: u32 = 8;
/// What was found out about a class, by its virtual table.
static CLASSES: [AtomicU64; 512] = [const { AtomicU64::new(0) }; 512];
/// Whether a controller's update is an empty function, by the controller's virtual table.
static CONTROLLERS: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];

/// The word at `at`.
#[inline(always)]
pub(super) fn word(at: Address) -> usize {
    at.load_plain::<usize>()
}

/// What `find` says about the table at `table`, asked once and kept in `cache`.
#[inline]
fn known(cache: &[AtomicU64], table: usize, find: impl FnOnce() -> u64) -> u64 {
    let place = &cache[(table >> 3).wrapping_mul(0x9e_3779) >> 7 & (cache.len() - 1)]; // x4_build_table: not an RVA
    let (now, key) = (place.load(Relaxed), (table as u64) << BITS | KNOWN);
    if now & !(KNOWN - 1) == key {
        return now & (KNOWN - 1);
    }
    let found = find();
    place.store(key | found, Relaxed);
    found
}

/// What is known of the class of `part`.
#[inline]
fn class(part: Address) -> u64 {
    let table = word(part);
    known(&CLASSES, table, || {
        let entry = |at: usize| Address::new(word(Address::new(table).offset(at)));
        let own = entry(component::slot::MOVE.offset()).value();
        let at = MOVES_AT.iter().position(|a| a.load(Relaxed) == own);
        let is = entry(component::slot::IS_CLASS.offset()).as_c_fn::<IsClass>();
        let space = is.is_some_and(|is| is(part.value(), SPACE) != 0);
        at.map_or(0, |i| 1 << i) | if space { IN_SPACE } else { 0 }
    })
}

/// Once, before the walk asks: where X4's three Moves stand.
pub(super) fn prepare() {
    for (at, rva) in MOVES_AT.iter().zip(MOVES) {
        at.store(image::address(rva).value(), Relaxed);
    }
}

/// The three Moves of a test's parts.
#[cfg(test)]
pub(super) fn moves_are(moves: [Move; 3]) {
    for (at, own) in MOVES_AT.iter().zip(moves) {
        at.store(own as usize, Relaxed);
    }
}

/// Whether an object of X4's stands at `part` (a change goes up from parent to parent, also past one that is ending).
pub(super) fn real(part: Address) -> bool {
    let table = part.read::<Address>();
    table.is_some_and(|table| cfg!(test) && !table.is_null() || image::contains(table.as_c()))
}

/// Whether `part` is a zone, a sector or another space.
#[inline]
pub(super) fn space(part: Address) -> bool {
    class(part) & IN_SPACE != 0
}

/// Whether the update of `controller` does nothing: there is none, or its function returns at once.
#[inline]
fn idle(controller: usize) -> bool {
    controller == 0 || {
        let table = word(Address::new(controller));
        known(&CONTROLLERS, table, || {
            let code = Address::new(word(Address::new(table).offset(UPDATE))).load_plain::<[u8; 3]>();
            u64::from(code[0] == 0xc3 || code == [0xc2, 0, 0])
        }) != 0
    }
}

/// Whether X4's Move of `part` does nothing but go on to the parts below it, now and until one of the things the
/// doors watch (`doors`) happens to it.
pub(super) fn still(part: Address) -> bool {
    let class = class(part);
    if class & BARE != 0 {
        return true;
    }
    class & (PLAIN | SOLID) != 0
        && class & IN_SPACE == 0
        && quiet::still(part)
        && idle(word(part.offset(positional::MOVEMENT_CONTROLLER)))
        && (class & SOLID == 0 || part.offset(BODIES).load_plain::<[usize; 2]>().contains(&0))
        && dispatch::no_walk_mesh(part)
}

/// The block of animations of `part`, 0: none.
#[inline]
pub(super) fn animations(part: Address) -> usize {
    word(part.offset(positional::ANIMATIONS))
}

/// How near the players are.
#[inline]
pub(super) fn attention(part: Address) -> i32 {
    part.offset(component::ATTENTION.offset).load_plain::<i32>()
}

/// Whether the function at `code` says no at once: `xor al, al`; `ret`.
pub(super) fn says_no(code: usize) -> bool {
    Address::new(code).load_plain::<[u8; 3]>() == [0x32, 0xc0, 0xc3]
}

/// What X4 asks of the movement controller of `part` in this step; None: nothing (there is none, it is far from every
/// player, or its update does nothing).
#[inline]
pub(super) fn mover(part: Address) -> Option<(Update, usize)> {
    let controller = word(part.offset(positional::MOVEMENT_CONTROLLER));
    if attention(part) < NEAR || idle(controller) {
        return None;
    }
    let update = Address::new(word(Address::new(word(Address::new(controller))).offset(UPDATE)));
    update.as_c_fn::<Update>().map(|update| (update, controller))
}

/// This thread's game time; None: it is not ready.
#[inline]
pub(super) fn time() -> Option<f64> {
    let block = tls::x4_block();
    let ready = !block.is_null() && block.offset(TIME[1]).load_plain::<u8>() != 0;
    ready.then(|| block.offset(TIME[0]).load_plain::<f64>())
}

/// X4's Move of `part`, as the walk calls it.
#[inline]
pub(super) fn moved(part: Address) {
    let own = Address::new(word(Address::new(word(part)).offset(component::slot::MOVE.offset())));
    if let Some(own) = own.as_c_fn::<Move>() {
        own(part.value());
    }
}

// ---- The parts below a part ----

/// Where a part keeps those below it, in the order of X4's walk.
const BELOW: [usize; 2] = [component::CHILDREN, component::ATTACHMENTS];
/// One of the two: the first of its buckets, then their end.
const FIRST: usize = 0x8;
/// One of the two: how many parts it holds.
const HELD: usize = 0x20;
/// A bucket: the first of its parts, the end.
const BUCKET: usize = 0x20;

/// Where a part hangs: on which node of a list (`list::OWNER`: on the list's owner), in which of the two, in which
/// bucket of how many, at which index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Place {
    /// The node of the part it hangs on.
    pub(super) on: u32,
    /// The place in `BELOW`.
    pub(super) side: u32,
    /// The bucket.
    pub(super) bucket: u32,
    /// The buckets there were.
    pub(super) buckets: u32,
    /// The index in the bucket.
    pub(super) index: u32,
}

impl Place {
    /// In two words.
    pub(super) fn packed(self) -> [u64; 2] {
        [
            u64::from(self.on) << 32 | u64::from(self.index),
            u64::from(self.side) << 63 | u64::from(self.bucket) << 32 | u64::from(self.buckets),
        ]
    }

    /// From two words.
    pub(super) fn unpacked([on, at]: [u64; 2]) -> Self {
        Self {
            on: (on >> 32) as u32,
            index: on as u32,
            side: (at >> 63) as u32,
            bucket: (at >> 32) as u32 & 0x7fff_ffff,
            buckets: at as u32,
        }
    }
}

/// A walk over one of the two, X4's: the buckets it had at the start, each looked at again before every part.
pub(super) struct Below {
    /// The first bucket.
    first: Address,
    /// The next place.
    at: Place,
}

impl Below {
    /// Those of `part` on `side` from the first one on; None: there are none.
    #[inline]
    pub(super) fn of(part: Address, side: u32, on: u32) -> Option<Self> {
        let held = word(part.offset(BELOW[side as usize]));
        if held == 0 || Address::new(held).offset(HELD).load_plain::<u32>() == 0 {
            return None;
        }
        let [first, end] = Address::new(held).offset(FIRST).load_plain::<[usize; 2]>();
        let buckets = (end.wrapping_sub(first) / BUCKET) as u32;
        Some(Self { first: Address::new(first), at: Place { on, side, bucket: 0, buckets, index: 0 } })
    }

    /// Those behind `place` on the same side of `part`.
    pub(super) fn behind(part: Address, place: Place) -> Option<Self> {
        let held = word(part.offset(BELOW[place.side as usize]));
        (held != 0).then(|| Self {
            first: Address::new(word(Address::new(held).offset(FIRST))),
            at: Place { index: place.index + 1, ..place },
        })
    }
}

impl Iterator for Below {
    type Item = (Address, Place);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.at.bucket < self.at.buckets {
            let bucket = self.first.offset(self.at.bucket as usize * BUCKET);
            let [first, end] = bucket.load_plain::<[usize; 2]>();
            if self.at.index as usize >= end.wrapping_sub(first) / size_of::<usize>() {
                self.at = Place { bucket: self.at.bucket + 1, index: 0, ..self.at };
                continue;
            }
            let place = self.at;
            self.at.index += 1;
            let part = word(Address::new(first).offset(place.index as usize * size_of::<usize>()));
            if part != 0 {
                return Some((Address::new(part), place));
            }
        }
        None
    }
}

/// Whether nothing hangs on `part`.
#[inline]
pub(super) fn bare(part: Address) -> bool {
    BELOW.iter().all(|side| {
        let held = word(part.offset(*side));
        held == 0 || Address::new(held).offset(HELD).load_plain::<u32>() == 0
    })
}
