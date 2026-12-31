//! Whether a part's animations have anything for a step (`X4MP_QUIET_ANIMS=1`, only with `X4MP_PART_LISTS`).
//!
//! X4 looks through a part's block of animations in every step: some twelve thousand timelines in a busy place. Only a
//! timeline with something to start or stop in one of its stages (an effect, a sound) has the bit X4 asks for there,
//! and only behind that bit is there any work; the pictures and places of an animation are worked out by whoever asks
//! for them. Nineteen blocks in twenty have no such timeline. The bit changes when a timeline gets another stage, and
//! X4 tells the part (`doors`); the timelines themselves are made with the block. So what was found out about a block
//! holds until one of the doors is gone through.
//!
//! Behind the timelines X4 does two things more for a part with a block: it keeps the speed of its animations (one and
//! the same function for nearly all classes, which says 1: the block has that from its making), and close to a player
//! it moves its arms.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU64, AtomicUsize,
    Ordering::{Relaxed, SeqCst},
};

use x4::{Address, Row, image};

use super::{list, part};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_QUIET_ANIMS";
/// X4 has to look through the block: a timeline has something to start or stop.
const LOUD: usize = 1;
/// The part has arms.
const ARMS: usize = 2;
/// Its class has a speed of its own.
const SPEED: usize = 4;
/// The bits below a block's address in a place.
const BITS: usize = 0xf;
/// Blocks that are remembered; two at one place take turns.
const PLACES: usize = 1 << 15;
/// The timelines, the sets of the pictures' timelines, the sets of the lights' and effects': where the block keeps the
/// row, the bytes of one entry, its flags.
const ROWS: [[usize; 3]; 3] = [[0, 0x90, 0x88], [0x18, 0x20, 0x18], [0x30, 0x40, 0x30]];
/// X4's bit in the flags: something to start or stop.
const STARTS: u8 = 4;
/// The arms in a block.
const RIG: usize = 0x48;
/// The speed in a block.
const RATE: usize = 0x78;
/// Whether a class moves its arms, in its table.
const REACHES: usize = 827 * 8;
/// The speed of its animations, in its table.
const RATE_OF: usize = 843 * 8;
/// The one that says 1.
const ONE: u32 = 0x15_38d0;
/// X4 moves arms above this attention.
const CLOSE: i32 = 8;

/// X4's look through one timeline, and through one entry of the pictures' sets: it, the game time.
type Look = extern "C" fn(usize, f64);
/// The two.
const LOOKS: [u32; 2] = [0x116_5660, 0x116_b0c0];
/// The bytes of an entry of the pictures' sets.
const ENTRY: usize = 0x28;
/// Where they stand in this image.
static LOOKS_AT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// The speed of a part's animations at a game time.
type Rate = extern "C" fn(usize, f64) -> f32;

/// The switch.
static ON: AtomicBool = AtomicBool::new(false);
/// Where `ONE` stands in this image.
static ONE_AT: AtomicUsize = AtomicUsize::new(0);
/// By block: its address and what was found out.
static KNOWN: [AtomicUsize; PLACES] = [const { AtomicUsize::new(0) }; PLACES];
/// Doors gone through.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// Blocks X4 was let look through behind the controller's update, which had given them something to start.
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// Blocks looked at: nothing to start or stop, something.
static LOOKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Once, before the walk asks.
pub(super) fn prepare() {
    if ONE_AT.load(Relaxed) == 0 {
        let mut text = [0u8; 4];
        let used = switches::setting(SWITCH, &mut text) as usize;
        ON.store(text.get(..used) == Some(b"1"), Relaxed);
        ONE_AT.store(image::address(ONE).value(), Relaxed);
        for (at, rva) in LOOKS_AT.iter().zip(LOOKS) {
            at.store(image::address(rva).value(), Relaxed);
        }
    }
}

/// A test's looks.
#[cfg(test)]
pub(super) fn looks_are(looks: [Look; 2]) {
    for (at, own) in LOOKS_AT.iter().zip(looks) {
        at.store(own as usize, Relaxed);
    }
}

/// A test's switch and speed.
#[cfg(test)]
pub(super) fn set(on: bool, one: usize) {
    ON.store(on, Relaxed);
    ONE_AT.store(one, Relaxed);
}

/// The entries of `size` bytes in the row at `row`.
fn entries(row: usize, size: usize) -> impl Iterator<Item = usize> {
    let [first, end] = Address::new(row).load_plain::<[usize; 2]>();
    (first..end).step_by(size)
}

/// Whether the flags of `entry` have X4's bit.
fn starts(entry: usize, flags: usize) -> bool {
    Address::new(entry + flags).load_plain::<u8>() & STARTS != 0
}

/// What X4 finds in `block` of `part`.
fn look(part: Address, block: usize) -> usize {
    let table = Address::new(part::word(part));
    let loud = ROWS.iter().any(|&[row, size, flags]| entries(block + row, size).any(|at| starts(at, flags)));
    let arms =
        part::word(Address::new(block + RIG)) != 0 && !part::says_no(part::word(table.offset(REACHES)));
    let speed = part::word(table.offset(RATE_OF)) != ONE_AT.load(Relaxed);
    [(loud, LOUD), (arms, ARMS), (speed, SPEED)]
        .iter()
        .fold(0, |all, (is, bit)| if *is { all | bit } else { all })
}

/// The place of `block`.
#[inline]
fn place(block: usize) -> usize {
    (block >> 4).wrapping_mul(0x9e_3779) >> 5 & (PLACES - 1) // x4_build_table: not an RVA
}

/// What is known of `block` of `part`, looked at once.
#[inline]
fn known(part: Address, block: usize) -> usize {
    let i = place(block);
    let now = KNOWN[i].load(Relaxed);
    if now & !BITS == block {
        return if list::spot(i) { checked(part, block, now & BITS) } else { now & BITS };
    }
    asked(part, block, i)
}

/// Looked at, and kept unless a door was gone through meanwhile.
#[cold]
fn asked(part: Address, block: usize, i: usize) -> usize {
    let turn = TURNS.load(SeqCst);
    let found = look(part, block);
    LOOKED[usize::from(found & LOUD != 0)].fetch_add(1, Relaxed);
    if block & BITS == 0 {
        KNOWN[i].store(block | found, SeqCst);
        if TURNS.load(SeqCst) != turn {
            KNOWN[i].store(0, SeqCst);
        }
    }
    found
}

/// Looked at once more: something else than was `kept` is a mistake. Not so for a block without a timeline: a wreck's
/// trail gets one past our doors, and what stood at its address before may still be known.
#[cold]
fn checked(part: Address, block: usize, kept: usize) -> usize {
    let turn = TURNS.load(SeqCst);
    let found = look(part, block);
    let empty = ROWS.iter().all(|&[row, size, _]| entries(block + row, size).next().is_none());
    if empty {
        changed(part);
    } else if TURNS.load(SeqCst) == turn {
        list::checked(found == kept);
    }
    found
}

/// Whether X4's look through the animations of `part` does nothing, whatever the attention.
pub(super) fn still(part: Address) -> bool {
    let block = part::animations(part);
    block == 0 || ON.load(Relaxed) && known(part, block) == 0
}

/// Whether it does nothing now but keep the speed; and whether there is one to keep.
#[inline]
pub(super) fn passes(part: Address) -> (bool, bool) {
    let block = part::animations(part);
    if block == 0 {
        return (true, false);
    }
    if !ON.load(Relaxed) {
        return (false, false);
    }
    let known = known(part, block);
    (known & LOUD == 0 && (known & ARMS == 0 || part::attention(part) <= CLOSE), known & SPEED != 0)
}

/// Behind the update of the controller of `part`, which may have given it animations or one of them another stage: X4
/// comes to them now, so what has something to start is looked through here, at the game time `time`. Whether there is
/// a speed to keep.
pub(super) fn behind(part: Address, time: f64) -> bool {
    let block = part::animations(part);
    if block == 0 {
        return false;
    }
    let known = if ON.load(Relaxed) { known(part, block) } else { look(part, block) };
    if known & LOUD != 0 {
        BEHIND.fetch_add(1, Relaxed);
        looked(block, time);
    }
    if known & ARMS != 0 && part::attention(part) > CLOSE {
        list::late();
    }
    known & SPEED != 0
}

/// X4's look through `block`, in its order.
fn looked(block: usize, time: f64) {
    let [line, entry] = [&LOOKS_AT[0], &LOOKS_AT[1]].map(|at| {
        let look = Address::new(at.load(Relaxed)).as_c_fn::<Look>();
        move |at: usize| {
            if let Some(look) = look {
                look(at, time);
            }
        }
    });
    let [[lines, size, _], [pictures, picture, flags], [lights, light, lit]] = ROWS;
    entries(block + lines, size).for_each(&line);
    for set in entries(block + pictures, picture).filter(|set| starts(*set, flags)) {
        entries(set, ENTRY).for_each(&entry);
    }
    for set in entries(block + lights, light).filter(|set| starts(*set, lit)) {
        entries(set + 0x18, size).chain(entries(set, size)).for_each(&line);
    }
}

/// The speed of the animations of `part` is kept, as X4 does it at the game time `time`.
pub(super) fn rate(part: Address, time: f64) {
    let (table, block) = (Address::new(part::word(part)), part::animations(part));
    let rate = Address::new(part::word(table.offset(RATE_OF))).as_c_fn::<Rate>();
    if let Some(rate) = rate.filter(|_| block != 0) {
        let rate = rate(part.value(), time);
        Address::new(part::animations(part) + RATE).store_plain::<f32>(rate);
    }
}

/// `part` has another block, or something changed in it: it is looked at anew.
pub(super) fn changed(part: Address) {
    TURNS.fetch_add(1, SeqCst);
    let block = part::animations(part);
    if block != 0 {
        KNOWN[place(block)].store(0, SeqCst);
    }
}

/// Nothing is known any more.
pub(super) fn forget() {
    TURNS.fetch_add(1, SeqCst);
    for place in &KNOWN {
        if place.load(Relaxed) != 0 {
            place.store(0, SeqCst);
        }
    }
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    if ON.load(Relaxed) {
        row.u64("pl_quiet", LOOKED[0].load(Relaxed)).append_text("/").append_u64(LOOKED[1].load(Relaxed));
        row.u64("pl_turns", TURNS.load(Relaxed));
    }
    row.u64("pl_behind", BEHIND.load(Relaxed));
}
