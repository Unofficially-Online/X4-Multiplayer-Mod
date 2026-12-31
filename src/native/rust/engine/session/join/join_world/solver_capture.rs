//! SOLVER, PCSV and BULLET (session/join/join_world/solver.h): an Agent's or a PlayerController's motion solver
//! block with its pointers made relative and this process's addresses marked, the ship's PlayerController, and the
//! census of the bullets in flight walked through X4's component registry. Every X4 read goes through the join's
//! reader. Kept C, reached by import: the scratch records (join_watch reads join_solver_scratch by name; a SOLVER
//! record is ~100 KB, never on the Rust stack), the memory query and replaceable callbacks (join_mapped /
//! join_mapped_low and set join_low_heap), the dormant count, the test registry and its block
//! size, and every counter and capacity.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Address;
use x4::c::*;
use x4::{image, os};

use super::agent_state::{AGENT_SOLVER, CONTROLLER, PSLOT_VTABLE, SPLINE_VTABLE};
use super::c_api::{self, Tables};
use super::records::*;
use super::route_capture;
use super::shapes_flight::STEER_VTABLE;

/// A solver qword that was an address of the session's own memory (C's JOIN_SOLVER_HEAP, version 12).
pub const SOLVER_HEAP: u64 = 0x8000_0000_0000_0007;
/// SOLVER: an active (steering or spline) model's solver (C's JOIN_SOLVER_ACTIVE).
pub const SOLVER_ACTIVE: u32 = 1;
/// The dormant (linear model) solvers one capture takes at most (C's JOIN_SOLVER_DORMANT).
pub const SOLVER_DORMANT: u32 = 256;
/// A PlayerController's own motion solver block (C's JOIN_PCSV_AT).
pub const PCSV_AT: usize = 0x3b0;
/// BULLET: a zone without a portable ID, keyed by its runtime ID (C's JOIN_BULLET_ZONE_RUNTIME).
pub const BULLET_ZONE_RUNTIME: u64 = 1 << 63;
/// U::Bullet's vtable (C's JOIN_BULLET_VTABLE).
pub const BULLET_VTABLE: u32 = x4::data::bullet::global::VTABLE.rva;
/// A bullet's shooter (C's JOIN_BULLET_SHOOTER).
pub const BULLET_SHOOTER: usize = 0x2a0;
/// A bullet's linear movement controller's vtable: its 0xb0 bytes are read, of another kind the first 0x60 (C's
/// JOIN_BULLET_LINEAR).
pub const BULLET_LINEAR: u32 = x4::data::linear_velocity_controller::global::VTABLE.rva;
/// The controller of a shot that stands still (C's JOIN_BULLET_STATIC).
pub const BULLET_STATIC: u32 = x4::data::static_movement_controller::global::VTABLE.rva;
/// A beam's: the length that grows, around the beam's own controller (C's JOIN_BULLET_SCALE).
pub const BULLET_SCALE: u32 = 0x2c3_f258;
/// The beam's own: it turns the beam over its life (C's JOIN_BULLET_SWEEP).
pub const BULLET_SWEEP: u32 = 0x2ab_0ea0;
/// The controller another stands around (C's JOIN_BULLET_INNER).
pub const BULLET_INNER: usize = 0x80;
/// The bytes read of a static or beam movement controller.
const MOTION_SHORT: usize = 0x60;
/// U::Macro's vtable; its name an MSVC string (C's JOIN_MACRO_VTABLE).
pub const MACRO_VTABLE: u32 = x4::data::r#macro::global::VTABLE.rva;
/// A component's macro.
const COMPONENT_MACRO: usize = 0x60;
/// The macro's name: the MSVC string's inline bytes, or its pointer from capacity 16 on.
const MACRO_NAME: usize = 0x20;
/// The name's length.
const MACRO_LENGTH: usize = 0x30;
/// The name's capacity.
const MACRO_CAPACITY: usize = 0x38;
/// A component's parent (C's JOIN_PARENT).
pub const PARENT: usize = 0x70;
/// X4's component registry (C's JOIN_REGISTRY).
pub const REGISTRY: u32 = x4::data::universe_id::global::MAP.rva;
/// The registry's 32 block pointers (C's JOIN_REGISTRY_BLOCKS).
pub const REGISTRY_BLOCKS: usize = 0x58;
/// The slots of one registry block.
const BLOCK_SLOTS: u32 = 1 << 20;
/// One registry bucket: three object pointers and a flags word.
const BUCKET: usize = 32;
/// The bucket's flags word: a nibble per slot from bit 16 (5 in it: live).
const BUCKET_FLAGS: usize = 0x1c;
/// The end of the image's span the solver's and a bullet's image pointers lie below (C's JOIN_FLIGHT_IMAGE).
pub const FLIGHT_IMAGE: u32 = image::IMAGE_SPAN;

/// The map's answer for a place it does not know (C's X4_NO_RVA).
const NO_PLACE: u64 = 0xffff_fff0;

/// The little-endian qword of `bytes` at `at`.
fn qword(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default())
}

/// The little-endian dword of `bytes` at `at`.
fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default())
}

/// The count of `data`'s qwords into itself made offsets, into the image 9.00 RVAs (C's join_relative): X4 of another
/// shop lays the same table at another place, so the sender's own RVA is one of its own only. Listed as
/// (offset / 8) << 1 | image when asked: cap + 1 when they do not fit, cap + 2 at a place the map does not know (the rest
/// raw). Without a list an unknown place is `NO_PLACE`. Only the qwords at the places `words` are looked at, in that order.
fn relative(
    data: &mut [u8],
    words: impl Iterator<Item = usize>,
    self_at: u64,
    mut list: Option<&mut [u32]>,
    cap: u32,
) -> u32 {
    let n = data.len() as u64;
    let base = image::base() as u64;
    let end = image::p(FLIGHT_IMAGE) as u64;
    let mut count = 0u32;
    for at in words.map(|word| word * 8) {
        let mut q = qword(data, at) as u64;
        let in_image = if q >= self_at && q < self_at.wrapping_add(n) {
            q -= self_at;
            0
        } else if q >= base && q < end {
            q = image::rva900_of(Address::new(q as usize)) as u64;
            if q == NO_PLACE && list.is_some() {
                return cap + 2;
            }
            1
        } else {
            continue;
        };
        if let Some(list) = list.as_deref_mut() {
            if count == cap {
                return cap + 1;
            }
            list[count as usize] = (((at / 8) as u32) << 1) | in_image;
        }
        count += 1;
        data[at..at + 8].copy_from_slice(&q.to_le_bytes());
    }
    count
}

/// The qwords of a solver are looked through in blocks of so many bytes, a bit for each qword.
const BLOCK: usize = 8 * u64::BITS as usize;
/// The end of a process's own half of the address space.
const USER_END: u64 = 0x8000_0000_0000;

/// A bit for each qword of `block` that can be an address: above 0 and in the process's own half, where X4's image and every heap
/// lie. Most of a solver are zeros and double floats, which are neither, and a reading has 12,780 qwords for each ship.
fn addresses(block: &[u8]) -> u64 {
    let is_one = |own: &[u8]| (qword(own, 0) as u64).wrapping_sub(1) < USER_END - 1;
    (0..).zip(block.chunks_exact(8)).fold(0, |bits, (i, own)| bits | u64::from(is_one(own)) << i)
}

/// The places of the bits that are set in `blocks`, the first ones first.
fn places(blocks: impl Iterator<Item = u64>) -> impl Iterator<Item = usize> {
    let rest = |bits: &u64| Some(bits & bits.wrapping_sub(1));
    (0..).step_by(u64::BITS as usize).zip(blocks).flat_map(move |(first, bits)| {
        let each = core::iter::successors(Some(bits), rest).take_while(|&bits| bits != 0);
        each.map(move |bits| first + bits.trailing_zeros() as usize)
    })
}

/// SOLVER's order: by portable ID (C's join_solver_cmp).
pub fn solver_order(a: &SolverRecord, b: &SolverRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// C's JOIN_HEAPISH: an address of the 64-bit user space, 8-aligned, above 4 GiB.
fn heapish(q: u64) -> bool {
    (0x1_0000_0000..0x8000_0000_0000).contains(&q) && q & 7 == 0
}

/// A low qword that can be a heap block's address: 8-aligned, 64 KiB .. 4 GiB, not 64 KiB-aligned (a block lies
/// behind its segment's or heap's header) and not packed flags (every byte 0 or 1) (C's join_low_heapish).
fn low_heapish(q: u64) -> bool {
    if !(0x1_0000..0x1_0000_0000).contains(&q) || q & 7 != 0 || q & 0xffff == 0 {
        return false;
    }
    q.to_le_bytes().iter().any(|&b| b > 1)
}

/// Since the start: lists of roots that were there in a solver, and are told by nobody (`is_in`),
static LISTS: AtomicU64 = AtomicU64::new(0);
/// those that begin with something that is no address of ours. Must stay 0: nothing but a list stands there.
static ODD: AtomicU64 = AtomicU64::new(0);
/// Two small numbers side by side that are told, though this process has memory at the address they look like.
static PAIRS: AtomicU64 = AtomicU64::new(0);
/// Words that stand in no list and in no path, and are told by nobody, for this process has memory at the address they look like:
/// a number that is taken for one keeps its ship unlike, and a put does not write it. And where the last one stood.
static STRAYS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Words of `NUMBERS` that look like an address where this process has memory. They are told as the numbers they are; before they
/// were told by nobody, as `STRAYS` are, on this PC alone.
static AS_NUMBERS: AtomicU64 = AtomicU64::new(0);

/// `AS_NUMBERS`: each PC's own.
pub fn solver_numbers() -> u64 {
    AS_NUMBERS.load(Relaxed)
}

/// `LISTS`, `ODD` and `PAIRS`: each PC's own.
pub fn solver_counts() -> [u64; 3] {
    [&LISTS, &ODD, &PAIRS].map(|count| count.load(Relaxed))
}

/// Every axis a solver has, in groups: where the first of a group stands, how many there are, and how far apart. All are of
/// one class and have two lists each (`LISTS_IN`). X4 builds motions of three axes at +0x6a00, +0xb800 and +0x12cd0 and of one axis
/// at +0x3e0, +0x42e8, +0x105e0 and +0x17ad0; each has a controller that works them out and one that switches, the first six one or
/// two groups of three axes more. READING, by what builds the solver (0xd47ac0) and by what frees its lists (0xd83a40), which name
/// the same places.
const AXES_AT: [(usize, usize, usize); 21] = [
    (0x3e0 + 0x40, 1, 0x4f0),
    (0x3e0 + 0x750, 1, 0x4f0),
    (0x3e0 + 0x17f8, 3, 0x4f0),
    (0x3e0 + 0x2c70, 3, 0x4f0),
    (0x42e8 + 0x40, 1, 0x4f0),
    (0x42e8 + 0x750, 1, 0x4f0),
    (0x42e8 + 0x15a8, 3, 0x4f0),
    (0x6a00 + 0x50, 3, 0x4f0),
    (0x6a00 + 0x14d0, 3, 0x4f0),
    (0x6a00 + 0x38f0, 3, 0x708),
    (0xb800 + 0x50, 3, 0x4f0),
    (0xb800 + 0x14d0, 3, 0x4f0),
    (0xb800 + 0x38f0, 3, 0x708),
    (0x105e0 + 0x40, 1, 0x4f0),
    (0x105e0 + 0x750, 1, 0x4f0),
    (0x105e0 + 0x1580, 3, 0x4f0),
    (0x12cd0 + 0x50, 3, 0x4f0),
    (0x12cd0 + 0x14d0, 3, 0x4f0),
    (0x12cd0 + 0x38f0, 3, 0x708),
    (0x17ad0 + 0x40, 1, 0x4f0),
    (0x17ad0 + 0x750, 1, 0x4f0),
];
/// The two lists of an axis.
const LISTS_IN: [usize; 2] = [0x2f8, 0x4a8];
/// A bit for each word of a solver with which a list begins: 94 of them.
const BEGINS: [u64; BLOCKS] = begins(1);
/// The same for all three words of such a list, {begin, end, capacity}.
const LISTED: [u64; BLOCKS] = begins(3);
/// The blocks of a solver.
const BLOCKS: usize = SOLVER_BYTES.div_ceil(BLOCK);

/// A bit for each of the first `most` words of the lists of `AXES_AT`.
const fn begins(most: usize) -> [u64; BLOCKS] {
    let mut all = [0; BLOCKS];
    let mut n = 0;
    while n < 3 * LISTS_IN.len() * AXES_AT.len() {
        let (first, count, apart) = AXES_AT[n / 6];
        let axis = n % 6 / 2;
        if axis < count {
            let mut word = (first + axis * apart + LISTS_IN[n % 2]) / 8;
            let end = word + most;
            while word < end {
                all[word / 64] |= 1 << (word % 64);
                word += 1;
            }
        }
        n += 1;
    }
    all
}

/// The word `word` of a solver is of one of its lists in `lists`, `BEGINS` or `LISTED`.
/// X4 looks for the roots of a curve and keeps those it found so far there. It empties the list before each search and nobody
/// else reads it, so it is no state (READING, 0xaf0e0). But the list stays where it is once it had an entry: on one PC it was
/// there and on another it was not, and the two solvers could never have the same sum. MEASURED: the same ships were unlike in
/// nothing but their solver at every opening of their sector, in nine games. So all three words are marked, whatever they are.
/// First only the 26 lists of the controllers that switch were known. MEASURED (test-meets-0518, world 4): both meetings opened
/// loud after eight rounds for four ships and for two, each time for nothing but their solver, which was otherwise on the two PCs
/// in the step of the put itself, behind a write of the same bytes: 36 puts of six ships. READING: the lists of the other axes do
/// that, and a list the owner had not was written over one that was there. `sown_su_odd` stays 0 if nothing but lists stands there.
fn is_in(lists: &[u64; BLOCKS], word: usize) -> bool {
    lists.get(word / 64).is_some_and(|bits| bits >> (word % 64) & 1 == 1)
}

/// The path a ship's first controller made of the curves X4's model flies, a list.
const PATH: usize = 0x3e0 + 0x1390;
/// Where that model has the curve it flies, an address, and behind it that of the next one.
const CURVE: usize = 0x3e0 + 0x1370;
/// What the controller knows of the path, a list.
const KNOWN: usize = 0x3e0 + 0x13c8;

/// The word at `at` is of the path. It is state while the model flies a curve, and nobody tells it: such a ship that has one here
/// alone is unlike.
fn is_of_a_path(at: usize) -> bool {
    (PATH..PATH + 24).contains(&at)
}

/// The words of a solver that are each PC's own and marked, whatever they are: those of `LISTED`, and what the first controller keeps
/// of the curve the ship flew along last. That stays in the solver when the ship flies straight on or steers by itself, and where
/// the model's curve was is then no curve any more: an address of something else, or of nothing.
/// MEASURED (s5-0562-18-far-resync, 0562): a ship whose model flew no curve was unlike in its solver alone in every look from 7,514 on
/// and behind three puts, each time with the same two sums, until its sector opened loud in 8,300. READING: a mark says that this
/// process has memory at the address, so one PC tells a mark and the other an old number, or none; and a mark is not written, so no
/// put can make them alike. That it was one of these words in that ship is an INFERENCE: no row named the word then. Now the row of
/// a crossing does (` curve=`, own_snap_solver_row).
/// X4 writes both addresses and makes path and list anew when its model begins a curve, reads the addresses and the list in that step
/// alone, and the path as long as the model flies (READING, 0xeb7230, 0x119cce0). So the path is state for the `kind` that does.
const fn own_words(flies_a_curve: bool) -> [u64; BLOCKS] {
    let mut all = LISTED;
    let own = [CURVE, CURVE + 8, KNOWN, KNOWN + 8, KNOWN + 16, PATH, PATH + 8, PATH + 16];
    let mut n = if flies_a_curve { 5 } else { own.len() };
    while n > 0 {
        n -= 1;
        all[own[n] / BLOCK] |= 1 << (own[n] / 8 % 64);
    }
    all
}
/// See `own_words`: of a ship whose model flies no curve, and of one whose model does.
const OWN: [[u64; BLOCKS]; 2] = [own_words(false), own_words(true)];

/// The motions of a solver, and the spans of each in which X4 keeps numbers and nothing else, but for the lists: those of one axis,
/// those of three, and what the first six controllers have besides. What lies between is a class, or a pointer of the motion to
/// itself. READING, by what builds the solver (0xd47ac0) and its parts (0xd49070, 0xd48150, 0xe51330, 0xe546c0): an axis (0x4f0 bytes)
/// has no address but its two lists, the rest are double numbers, counts and flags. The C twin's test steps X4's own solver and
/// finds no address in any of them (test_own_solver.h).
const NUMBERS_IN: [(&[usize], &[(usize, usize)]); 3] = [
    (&[0x3e0, 0x42e8, 0x105e0, 0x17ad0], &[(0x10, 0x710), (0x718, 0x12c0), (0x12c8, 0x1370)]),
    (
        &[0x6a00, 0xb800, 0x12cd0],
        &[
            (0x10, 0x1480),
            (0x1488, 0x36c8),
            (0x36d0, 0x3848),
            (0x38c0, 0x3fc0),
            (0x3fc8, 0x46c8),
            (0x46d0, 0x4dd0),
        ],
    ),
    (&[0x1b98, 0x3010, 0x5850, 0x11b20], &[(0, 0x1008)]),
];
/// A bit for each word of `NUMBERS_IN` that is in no list. It is told as the number it is, whatever it looks like.
/// MEASURED (lays84-ways, 0592): two ships were unlike in their solver alone behind six puts, and their sector opened loud. The row
/// of the crossing had one word marked on one PC that was not on the other: +0x14be8, +0x146f0. Of 227 logs of that day 11 had such
/// words, one or two each, all of them in these spans.
/// INFERENCE: a speed or a turn that dies away gets smaller than a double number can be in full, and is then so few bits that it
/// reads like an address. Where one PC has memory at that address and the other has none, one told a mark and the other the number,
/// and a mark is not written, so no put could make them alike.
const NUMBERS: [u64; BLOCKS] = numbers();

const fn numbers() -> [u64; BLOCKS] {
    let mut all = [0; BLOCKS];
    let mut kind = 0;
    while kind < NUMBERS_IN.len() {
        let (motions, spans) = NUMBERS_IN[kind];
        let mut n = 0;
        while n < motions.len() * spans.len() {
            let (motion, (from, to)) = (motions[n / spans.len()], spans[n % spans.len()]);
            let mut word = (motion + from) / 8;
            while word < (motion + to) / 8 {
                all[word / 64] |= 1 << (word % 64);
                word += 1;
            }
            n += 1;
        }
        kind += 1;
    }
    let mut block = 0;
    while block < BLOCKS {
        all[block] &= !LISTED[block];
        block += 1;
    }
    all
}

/// X4 keeps a number in the word `word` of a solver: no class, no address.
pub fn is_a_number(word: usize) -> bool {
    is_in(&NUMBERS, word)
}

/// Takes the words of `NUMBERS` out of `found`, `addresses` of all blocks of `data`: so many looked like an address that `is_ours`.
fn leave_numbers(data: &[u8], found: &mut [u64; BLOCKS], mut is_ours: impl FnMut(u64) -> bool) -> u64 {
    let looks = |word: &usize| {
        let q = qword(data, word * 8) as u64;
        !(heapish(q) && number(q)) && is_ours(q)
    };
    let here = places(found.iter().zip(&NUMBERS).map(|(found, numbers)| found & numbers));
    let met = here.filter(looks).count() as u64;
    found.iter_mut().zip(&NUMBERS).for_each(|(found, numbers)| *found &= !numbers);
    met
}

/// Solvers with the address of a curve, and those where this process has no memory there any more: they were told as a number.
static CURVES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// `CURVES`: each PC's own.
pub fn solver_curves() -> [u64; 2] {
    [&CURVES[0], &CURVES[1]].map(|own| own.load(Relaxed))
}

/// `STRAYS`: each PC's own.
pub fn solver_strays() -> [u64; 2] {
    [&STRAYS[0], &STRAYS[1]].map(|own| own.load(Relaxed))
}

/// Two small numbers (each below 64 Ki: a pair of turn counters) or packed flags (every byte 0 or 1) that read as
/// an address above 4 GiB: (0, 1) is 0x100000000, and memory may lie there. Such a word outside the lists is the
/// ship's state and rides as it is; marked, the joiner kept its own counters (C's join_solver_number).
fn number(q: u64) -> bool {
    (q & 0xffff_0000 == 0 && q >> 48 == 0) || q & 0xfefe_fefe_fefe_fefe == 0
}

/// A solver block into `r` (C's join_solver_fill): own / image pointers relative and listed, own addresses
/// SOLVER_HEAP (Wine: below 4 GiB too); SOLVER_OVERFLOW, bytes raw past the list; SOLVER_UNKNOWN at a place of X4 the map
/// does not know. What stands where X4 keeps numbers (`NUMBERS`) rides as it is. False: unreadable.
pub fn solver_fill(r: &mut SolverRecord, solver: Address) -> bool {
    let reader = c_api::reader();
    if !reader.read_into(solver, &mut r.data) {
        return false;
    }
    let self_at = solver.value() as u64;
    let mut found = [0; BLOCKS];
    found.iter_mut().zip(r.data.chunks(BLOCK)).for_each(|(to, block)| *to = addresses(block));
    c_api::mapped_reset();
    let low = low_heap_on() != 0;
    let is_ours = |q| (heapish(q) && c_api::mapped(q)) || (low && low_heapish(q) && c_api::mapped_low(q));
    AS_NUMBERS.fetch_add(leave_numbers(&r.data, &mut found, is_ours), Relaxed);
    let words = places(found.iter().copied());
    let count = relative(&mut r.data, words, self_at, Some(&mut r.pointer[..]), SOLVER_POINTERS as u32);
    if count as usize > SOLVER_POINTERS {
        if count as usize > SOLVER_POINTERS + 1 {
            r.flags |= SOLVER_UNKNOWN;
            c_api::count_solver_unknown();
        } else {
            r.flags |= SOLVER_OVERFLOW;
        }
        r.pointer.fill(0);
        // the raw bytes again; C does not ask whether they came
        let _ = reader.read_into(solver, &mut r.data);
        return true;
    }
    r.pointers = count;
    let own = &OWN[usize::from(r.kind == SPLINE_VTABLE)];
    let met = mark(&mut r.data, &found, &r.pointer[..count as usize], own, is_ours);
    LISTS.fetch_add(met.lists, Relaxed);
    ODD.fetch_add(met.odd, Relaxed);
    PAIRS.fetch_add(met.pairs, Relaxed);
    CURVES[0].fetch_add(met.curves, Relaxed);
    CURVES[1].fetch_add(met.gone, Relaxed);
    if met.strays != 0 {
        STRAYS[0].fetch_add(met.strays, Relaxed);
        STRAYS[1].store(met.stray_at, Relaxed);
    }
    (0..met.ours).for_each(|_| c_api::count_solver_mapped());
    true
}

/// What `mark` met in one solver: see `LISTS`, `ODD`, `PAIRS`, `STRAYS` and `CURVES`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Met {
    /// Lists that were there,
    lists: u64,
    /// and those that begin with something else.
    odd: u64,
    /// Two small numbers that look like an address of ours.
    pairs: u64,
    /// Words in no list and no path that do,
    strays: u64,
    /// and where the last one stood.
    stray_at: u64,
    /// 1: it has the address of a curve,
    curves: u64,
    /// and 1: this process has no memory there.
    gone: u64,
    /// Marked words that were addresses of this process.
    ours: u32,
}

/// Every word of a solver that `is_ours`, an address of this process, and every one of `own`, a set of `OWN`, becomes `SOLVER_HEAP`.
/// `found`: `addresses` of all its blocks as they were read; `told`: what `relative` listed, offsets and RVAs by now and no addresses.
fn mark(
    data: &mut [u8],
    found: &[u64; BLOCKS],
    told: &[u32],
    own: &[u64; BLOCKS],
    mut is_ours: impl FnMut(u64) -> bool,
) -> Met {
    let mut met = Met::default();
    let mut told = told.iter().map(|&own| (own >> 1) as usize).peekable();
    for word in places(found.iter().zip(own).map(|(found, own)| found | own)) {
        while told.next_if(|&own| own < word).is_some() {}
        if told.next_if_eq(&word).is_some() {
            continue;
        }
        let at = word * 8;
        let q = qword(data, at) as u64;
        let (is_own, is_listed) = (is_ours(q), is_in(own, word));
        if q != 0 && is_in(&BEGINS, word) {
            met.lists += u64::from(is_own);
            met.odd += u64::from(!is_own);
        }
        if q != 0 && at == CURVE {
            met.curves += 1;
            met.gone += u64::from(!is_own);
        }
        if !is_listed && heapish(q) && number(q) {
            met.pairs += u64::from(is_own);
        } else if is_own || is_listed {
            data[at..at + 8].copy_from_slice(&SOLVER_HEAP.to_le_bytes());
            if !is_listed && !is_of_a_path(at) {
                met.strays += 1;
                met.stray_at = at as u64;
            }
            met.ours += u32::from(is_own);
        }
    }
    met
}

/// C's scratch SOLVER record, borrowed: all but the block set to zero, which `solver_fill` reads whole or fails.
fn solver_scratch() -> &'static mut SolverRecord {
    let r = &mut slice_mut(c_api::solver_scratch(), 1)[0];
    (r.portable, r.flags, r.kind, r.pointers, r.reserved) = (0, 0, 0, 0, 0);
    r.pointer.fill(0);
    r
}

/// The Agent's solver at T into SOLVER (none: nothing); a dormant one (a linear model's) only up to the cap. False
/// with C's note (C's join_capture_solver).
pub fn capture_solver(
    t: Tables,
    agent: Address,
    runtime: u64,
    portable: u64,
    kind: u32,
    cap: &mut u32,
) -> bool {
    let Some(solver) = c_api::reader().read::<usize>(agent.offset(AGENT_SOLVER)) else {
        return c_api::note_solver(portable, c"agent");
    };
    if solver == 0 {
        return true;
    }
    let active = kind == STEER_VTABLE || kind == SPLINE_VTABLE;
    if !active && c_api::solver_dormant() >= SOLVER_DORMANT {
        c_api::count_solver_over();
        return true;
    }
    let r = solver_scratch();
    r.portable = portable;
    r.kind = kind;
    r.flags = if active { SOLVER_ACTIVE } else { 0 };
    if !solver_fill(r, Address::new(solver)) {
        return c_api::note_solver(portable, c"data");
    }
    if !t.push_solver(cap, r) {
        return c_api::note_text(c"memory");
    }
    if active {
        c_api::t1x_add(runtime, portable);
    } else {
        c_api::solver_dormant_add();
    }
    true
}

/// PCSV: a PlayerController's own motion solver into the table by the ship's portable ID (C's join_capture_pcsv).
pub fn capture_pcsv(t: Tables, controller: Address, portable: u64) -> bool {
    let r = solver_scratch();
    r.portable = portable;
    r.kind = PSLOT_VTABLE;
    if !solver_fill(r, controller.offset(PCSV_AT)) {
        return c_api::note_pcsv_data(portable);
    }
    t.push_pcsv(r) || c_api::note_text(c"memory")
}

/// The ship's PlayerController (X4's or a slot's vtable copy), NULL for any other controller (C's
/// join_pcsv_controller).
pub fn pcsv_controller(object: Address) -> Address {
    let reader = c_api::reader();
    if object.is_null() {
        return Address::NULL;
    }
    let Some(controller) = reader.read::<usize>(object.offset(CONTROLLER)).filter(|&c| c != 0) else {
        return Address::NULL;
    };
    let Some(vtable) = reader.read::<usize>(Address::new(controller)) else {
        return Address::NULL;
    };
    if c_api::canonical_vtable(vtable) == image::address(PSLOT_VTABLE).value() {
        Address::new(controller)
    } else {
        Address::NULL
    }
}

/// A bullet's macro name into `out` (BULLET_MACRO bytes; on a refused name all zero, else only the name's bytes
/// written): false when it cannot be read or holds a byte outside 33..126 (C's join_bullet_macro).
pub fn bullet_macro(bullet: Address, out: &mut [u8]) -> bool {
    let reader = c_api::reader();
    let Some(name) = reader.read::<usize>(bullet.offset(COMPONENT_MACRO)).filter(|&m| m != 0) else {
        return false;
    };
    let name = Address::new(name);
    if reader.read::<usize>(name) != Some(image::address(MACRO_VTABLE).value()) {
        return false;
    }
    let length = reader.read::<u64>(name.offset(MACRO_LENGTH)).unwrap_or(0);
    if length == 0 || length >= BULLET_MACRO as u64 {
        return false;
    }
    let capacity = reader.read::<u64>(name.offset(MACRO_CAPACITY)).unwrap_or(0);
    if capacity < length {
        return false;
    }
    let mut data = name.offset(MACRO_NAME);
    if capacity >= 16 {
        match reader.read::<usize>(data) {
            Some(d) if d != 0 => data = Address::new(d),
            _ => return false,
        }
    }
    let length = length as usize;
    let name_bytes = &mut out[..length];
    if !reader.read_into(data, name_bytes) || name_bytes.iter().any(|&b| !(33..=126).contains(&b)) {
        out[..BULLET_MACRO].fill(0);
        return false;
    }
    true
}

/// A growing shot's motion behind its first 0x60 bytes: from +0x90 the length's start, value, growth and end, below
/// them the controller inside. A beam's own one at its own offsets (+0x60 the sweep's start, +0x80 the wobble, the
/// sweep's angle and its life), and the flag; of a shot that stands still (a railgun's) the place and turn, three
/// floats of each vector.
fn beam(motion: Address, out: &mut [u8; BULLET_MOTION]) -> u32 {
    let reader = c_api::reader();
    for (from, to) in [(0x60, 0x90), (0x98, 0x98), (0xa8, 0xa0), (0xb8, 0xa8)] {
        if !reader.read_into(motion.offset(from), &mut out[to..to + 8]) {
            return 0;
        }
    }
    let inner = reader.read::<usize>(motion.offset(BULLET_INNER)).unwrap_or(0);
    if inner == 0 {
        return 0;
    }
    let inner = Address::new(inner);
    let vtable = reader.read::<usize>(inner);
    if vtable == Some(image::address(BULLET_STATIC).value()) {
        for (i, vector) in out[0x60..0x90].chunks_exact_mut(12).enumerate() {
            reader.read_into(inner.offset(0x10 + 16 * i), vector);
        }
    }
    if vtable != Some(image::address(BULLET_SWEEP).value()) {
        return 0;
    }
    if !reader.read_into(inner.offset(0x60), &mut out[0x60..0x68])
        || !reader.read_into(inner.offset(0x80), &mut out[0x80..0x8c])
    {
        return 0;
    }
    BULLET_BEAM
}

/// One bullet into BULLET (C's join_capture_bullet); the unreadable counted in bullet_fault, not failing the save.
/// zone: its parent's key; position: its registry slot (ID order, as on every client); index: set after the sort.
fn capture_bullet(t: Tables, child: Address, slot: u32, cap: &mut u32) {
    let reader = c_api::reader();
    let at = c_api::bullet_scratch();
    slice_mut(at.cast::<u8>(), core::mem::size_of::<BulletRecord>()).fill(0);
    let r = &mut slice_mut(at, 1)[0];
    if !reader.read_into(child, &mut r.bullet) {
        c_api::count_bullet_fault();
        return;
    }
    let parent = qword(&r.bullet, PARENT);
    let zone = if parent != 0 { reader.read::<u64>(Address::new(parent).offset(8)).unwrap_or(0) } else { 0 };
    if zone == 0 {
        c_api::count_bullet_fault();
        return;
    }
    r.zone = c_api::portable_key(zone);
    if r.zone == 0 {
        r.zone = zone | BULLET_ZONE_RUNTIME;
        c_api::count_bullet_unkeyed();
    }
    r.position = slot;
    let shooter = qword(&r.bullet, BULLET_SHOOTER);
    if shooter != 0 {
        if let Some(id) = reader.read::<u64>(Address::new(shooter.wrapping_add(8))) {
            r.shooter = route_capture::route_portable(id, &mut r.flags, 0);
        }
    } else {
        r.flags |= BULLET_NO_SHOOTER;
    }
    if !bullet_macro(child, slice_mut(r.macro_name.as_mut_ptr().cast::<u8>(), BULLET_MACRO)) {
        r.flags |= BULLET_NO_MACRO;
    }
    let motion = qword(&r.bullet, CONTROLLER);
    let base = image::base() as usize;
    let vtable = if motion != 0 { reader.read::<usize>(Address::new(motion)) } else { None };
    match vtable {
        Some(v) if v >= base && v < image::p(FLIGHT_IMAGE) as usize => {
            let bytes = if v == image::address(BULLET_LINEAR).value() { BULLET_MOTION } else { MOTION_SHORT };
            r.motion_kind = image::rva900_of(Address::new(v)) as u32;
            if reader.read_into(Address::new(motion), &mut r.motion[..bytes]) {
                relative(&mut r.motion[..bytes], 0..bytes / 8, motion as u64, None, 0);
                if r.motion_kind == BULLET_SCALE {
                    r.flags |= beam(Address::new(motion), &mut r.motion);
                }
            } else {
                r.motion.fill(0);
            }
        }
        _ => r.flags |= BULLET_NO_MOTION,
    }
    let words = 0..r.bullet.len() / 8;
    relative(&mut r.bullet, words, child.value() as u64, None, 0);
    if !t.push_bullet(cap, r) {
        c_api::count_bullet_fault();
    }
}

/// Every live U::Bullet of X4's component registry (a test's when set): bullets are in no zone's children. By slot,
/// so in runtime ID order, the same on every client (C's join_capture_bullets).
pub fn capture_bullets(t: Tables, cap: &mut u32) {
    let reader = c_api::reader();
    let mut registry = c_api::bullet_registry();
    if registry == 0 {
        registry = reader.read::<usize>(image::address(REGISTRY)).unwrap_or(0);
        if registry == 0 {
            c_api::count_bullet_fault();
            return;
        }
    }
    let slots = c_api::bullet_block_slots();
    let bullet_vtable = image::address(BULLET_VTABLE).value();
    for b in 0..32u32 {
        let at = Address::new(registry.wrapping_add(REGISTRY_BLOCKS + 8 * b as usize));
        let Some(block) = reader.read::<usize>(at) else {
            c_api::count_bullet_fault();
            return;
        };
        if block == 0 {
            continue;
        }
        c_api::count_bullet_blocks();
        let buckets = slots.wrapping_add(2) / 3;
        for k in 0..buckets {
            let mut bucket = [0u8; BUCKET];
            if !reader.read_into(Address::new(block.wrapping_add(k as usize * BUCKET)), &mut bucket) {
                c_api::count_bullet_fault();
                break;
            }
            let flags = dword(&bucket, BUCKET_FLAGS);
            for e in 0..3u32 {
                if k * 3 + e >= slots {
                    break;
                }
                let nibble = flags >> (16 + 4 * e) & 15;
                if nibble & 5 != 5 {
                    continue;
                }
                let object = qword(&bucket, 8 * e as usize);
                if object == 0 {
                    continue;
                }
                c_api::count_bullet_live();
                let Some(vtable) = reader.read::<usize>(Address::new(object)) else {
                    c_api::count_bullet_fault();
                    continue;
                };
                if vtable == bullet_vtable {
                    capture_bullet(t, Address::new(object), b * BLOCK_SLOTS + k * 3 + e, cap);
                }
            }
        }
    }
}

/// Windows committed pages.
pub const COMMITTED: u32 = 0x1000;
/// A private allocation, excluding image and mapped file views.
pub const PRIVATE: u32 = 0x20000;
/// Pages without read access.
pub const NO_ACCESS: u32 = 1;
/// A read would trip a guard page.
pub const GUARD: u32 = 0x100;

/// Cache the Wine export check once and preserve explicit settings supplied by the C tests.
pub fn low_heap_on() -> c_int {
    if c_api::low_heap.get() < 0 {
        let module = (*b"ntdll.dll\0").map(u16::from);
        c_api::low_heap.set(flag(os::export(&module, c"wine_get_version").is_some()));
    }
    c_api::low_heap.get()
}

/// The normal and private lookups cache separate half-open regions until the next solver capture.
pub fn mapped(q: u64, private: bool) -> bool {
    let (lo, hi) = if private {
        (&c_api::private_lo, &c_api::private_hi)
    } else {
        (&c_api::mapped_lo, &c_api::mapped_hi)
    };
    if q >= lo.get() && q < hi.get() {
        return true;
    }
    let (mut base, mut size, mut state, mut kind, mut protect) = (0, 0, 0, 0, 0);
    if c_api::query_region_c(q, &mut base, &mut size, &mut state, &mut kind, &mut protect) == 0
        || state != COMMITTED
        || (private && kind != PRIVATE)
        || protect == 0
        || protect & (NO_ACCESS | GUARD) != 0
    {
        return false;
    }
    lo.set(base as u64);
    hi.set(lo.get().wrapping_add(size as u64));
    true
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// Which word of a list stands at `at`, asked list by list.
    fn list_word(at: usize) -> Option<usize> {
        (0..3).find(|&behind| {
            AXES_AT.iter().any(|&(first, count, apart)| {
                (0..count)
                    .any(|axis| LISTS_IN.iter().any(|list| first + axis * apart + list + behind * 8 == at))
            })
        })
    }

    /// `mark` word by word, as it was before most words were left out unseen.
    fn mark_each(data: &mut [u8], told: &[u32], flies: bool, mut is_ours: impl FnMut(u64) -> bool) -> Met {
        let mut met = Met::default();
        let mut k = 0;
        for at in (0..data.len() / 8).map(|word| word * 8) {
            if told.get(k).is_some_and(|own| (own >> 1) as usize * 8 == at) {
                k += 1;
                continue;
            }
            let q = qword(data, at) as u64;
            let (is_own, list) = (is_ours(q), list_word(at));
            let is_known = [CURVE, CURVE + 8, KNOWN, KNOWN + 8, KNOWN + 16].contains(&at);
            let is_left = list.is_some() || is_known || !flies && is_of_a_path(at);
            if at == CURVE && q != 0 {
                met.curves += 1;
                met.gone += u64::from(!is_own);
            }
            if list == Some(0) && q != 0 {
                *(if is_own { &mut met.lists } else { &mut met.odd }) += 1;
            }
            if !is_left && heapish(q) && number(q) {
                met.pairs += u64::from(is_own);
            } else if is_own || is_left {
                data[at..at + 8].copy_from_slice(&SOLVER_HEAP.to_le_bytes());
                if !is_left && !is_of_a_path(at) {
                    met.strays += 1;
                    met.stray_at = at as u64;
                }
                met.ours += u32::from(is_own);
            }
        }
        met
    }

    /// A solver as full of odd words as can be, by `seed`: zeros, floats, addresses of both kinds, pairs of small numbers,
    /// flags, and what stands at the ends of the ranges.
    fn solver(seed: u64) -> Vec<u8> {
        let mut state = seed;
        let mut next = move || {
            state = state.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
            state ^ state >> 29
        };
        let ends = [1, 7, 8, 0xffff, 0x1_0000, 0x1_0008, 0xffff_fff8, 0x1_0000_0000, 0x1_0000_0008];
        let more = [USER_END - 8, USER_END - 1, USER_END, USER_END + 8, u64::MAX, 1 << 63, SOLVER_HEAP];
        let all = [ends.as_slice(), more.as_slice()].concat();
        let words = (0..SOLVER_BYTES / 8).flat_map(|_| {
            let own = next();
            let word = match own >> 60 {
                0..=5 => 0,
                6..=8 => f64::to_bits((own & 0xffff) as f64 / 7.0),
                9 => own & 0x7fff_ffff_fff8,
                10 => own & 0xffff_fff8,
                11 => (own & 0xffff) << 32 | own >> 16 & 0xffff,
                12 => own & 0x0101_0101_0101_0101,
                13 => all[own as usize % all.len()],
                _ => own,
            };
            word.to_le_bytes()
        });
        words.collect()
    }

    fn found(data: &[u8]) -> [u64; BLOCKS] {
        let mut found = [0; BLOCKS];
        found.iter_mut().zip(data.chunks(BLOCK)).for_each(|(to, block)| *to = addresses(block));
        found
    }

    #[test]
    fn the_words_of_the_lists_are_those_x4_has() {
        for word in 0..SOLVER_BYTES / 8 {
            assert_eq!(is_in(&LISTED, word), list_word(word * 8).is_some(), "{word:#x}");
            assert_eq!(is_in(&BEGINS, word), list_word(word * 8) == Some(0), "{word:#x}");
        }
        assert_eq!(BEGINS.iter().map(|bits| bits.count_ones()).sum::<u32>(), 94);
        assert_eq!(LISTED.iter().map(|bits| bits.count_ones()).sum::<u32>(), 3 * 94);
    }

    /// X4 keeps a number at `at`: in one of its motions or beside them, but where a class, a motion's pointer to itself or a list
    /// stands. As X4's constructors lay them out, asked place by place.
    fn stands_a_number(at: usize) -> bool {
        let is_in = |from: usize, bytes: usize, others: &[usize]| {
            (from..from + bytes).contains(&at) && !others.iter().any(|other| from + other == at)
        };
        let three = [0x6a00, 0xb800, 0x12cd0];
        let more = [0x3e0 + 0x17f8, 0x3e0 + 0x2c70, 0x42e8 + 0x15a8, 0x105e0 + 0x1580];
        let is_one = [0x3e0, 0x42e8, 0x105e0, 0x17ad0].iter().any(|&own| is_in(own, 0x1370, &[0, 8, 0x710, 0x12c0]))
            || three.iter().any(|&own| is_in(own, 0x3848, &[0, 8, 0x1480, 0x36c8]))
            // three axes by themselves, a class before each
            || three.iter().any(|&own| is_in(own + 0x38b8, 3 * 0x708, &[0, 0x708, 2 * 0x708]))
            || more.iter().any(|&axis| is_in(axis - 0x40, 0x1008, &[]));
        is_one && list_word(at).is_none()
    }

    #[test]
    fn the_numbers_are_where_x4_keeps_them() {
        for word in 0..SOLVER_BYTES / 8 {
            assert_eq!(is_a_number(word), stands_a_number(word * 8), "{word:#x}");
            assert!(!is_a_number(word) || !is_in(&OWN[0], word), "{word:#x} is each PC's own");
        }
        assert!(NUMBERS.iter().map(|bits| bits.count_ones()).sum::<u32>() > 11_000);
    }

    /// Two PCs have the same ship, and one of X4's numbers in its solver looks like an address: there one of them has memory, the
    /// other has none. Both tell the number, and the one counts it; in no number's place it is a mark there.
    #[test]
    fn a_number_that_looks_like_an_address_is_told_as_it_is() {
        const LOOKS: u64 = 0x1f2_3456_7008;
        let told = |at: usize, has_memory: bool| {
            let mut data: Vec<u8> =
                (0..SOLVER_BYTES / 8).flat_map(|word| f64::from(word as u32).to_le_bytes()).collect();
            data[at..at + 8].copy_from_slice(&LOOKS.to_le_bytes());
            let mut found = found(&data);
            let is_ours = |q: u64| has_memory && q == LOOKS;
            let numbers = leave_numbers(&data, &mut found, is_ours);
            let met = mark(&mut data, &found, &[], &OWN[0], is_ours);
            (qword(&data, at) as u64, numbers, met.strays, data)
        };
        for at in [0x14be8, 0x146f0, 0x150b8, 0x150e0, 0x150e8, 0x16488, 0x16490, 0x8990] {
            let (here, there) = (told(at, true), told(at, false));
            assert_eq!((here.0, here.1, here.2), (LOOKS, 1, 0), "{at:#x}");
            assert_eq!((there.0, there.1, there.2), (LOOKS, 0, 0), "{at:#x}");
            assert!(here.3 == there.3);
        }
        let (here, there) = (told(0x2c0, true), told(0x2c0, false));
        assert_eq!((here.0, here.1, here.2, there.0), (SOLVER_HEAP, 0, 1, LOOKS));
        // two small numbers side by side are told in any place, and were
        let mut pair = found(&[0; SOLVER_BYTES]);
        let data: Vec<u8> = (0..SOLVER_BYTES / 8).flat_map(|_| (3_u64 << 32).to_le_bytes()).collect();
        assert_eq!(leave_numbers(&data, &mut pair, |_| true), 0);
        pair = found(&data);
        assert_eq!(leave_numbers(&data, &mut pair, |_| true), 0);
        assert!(places(pair.into_iter()).all(|word| !is_a_number(word)));
    }

    #[test]
    fn a_word_that_is_left_out_is_no_address() {
        for seed in 1..20 {
            let data = solver(seed);
            let here: Vec<usize> = places(found(&data).into_iter()).collect();
            let all = (0..SOLVER_BYTES / 8).filter(|word| {
                let q = qword(&data, word * 8) as u64;
                q != 0 && q < USER_END
            });
            assert_eq!(here, all.collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_solver_is_marked_as_word_by_word() {
        let mut seen = [0; 6];
        for seed in 1..60 {
            let data = solver(seed);
            // Every ninth word that can be an address is one of its own places, which `relative` made an offset, 0 too.
            let (mut told, mut own) = (Vec::new(), data);
            let before = found(&own);
            for (n, word) in places(before.into_iter()).enumerate().filter(|(n, _)| n % 9 == 4) {
                told.push((word as u32) << 1 | (n as u32 & 1));
                let offset = if n % 2 == 0 { 0 } else { word as u64 * 8 };
                own[word * 8..word * 8 + 8].copy_from_slice(&offset.to_le_bytes());
            }
            assert!(told.len() > 100);
            for low in [false, true] {
                let is_ours = |q: u64| (heapish(q) || low && low_heapish(q)) && q >> 4 & 3 != 0;
                let (mut new, mut old) = (own.clone(), own.clone());
                let flies = seed % 3 == 0;
                let met = mark(&mut new, &before, &told, &OWN[usize::from(flies)], is_ours);
                assert_eq!(met, mark_each(&mut old, &told, flies, is_ours));
                assert!(new == old, "seed {seed}");
                let kinds = [met.lists, met.odd, met.pairs, met.strays, 50 * met.curves, 50 * met.gone];
                seen.iter_mut().zip(kinds).for_each(|(all, own)| *all += own);
            }
        }
        assert!(seen.iter().all(|&all| all > 100), "{seen:?}");
    }

    /// The solvers of one ship on two PCs that flew it along a curve at other times, or on one of them alone: what is told of both.
    fn told_of_two(flies: bool) -> [Vec<u8>; 2] {
        // memory of the one process, and an address where it has none any more
        const HERE: u64 = 0x1f2_3456_7000;
        const GONE: u64 = 0x1f2_9999_0010;
        let same: Vec<u8> = (0..SOLVER_BYTES / 8).flat_map(|word| f64::from(word as u32).to_le_bytes()).collect();
        let path = [HERE, HERE + 0x250, HERE + 0x250];
        let words = [
            [(CURVE, [HERE, 0, 0]), (PATH, path), (KNOWN, path)],
            [(CURVE, [GONE, 0, 0]), (PATH, [0; 3]), (KNOWN, [0; 3])],
        ];
        words.map(|own| {
            let mut data = same.clone();
            for (at, words) in own {
                for (n, word) in words.into_iter().enumerate().take(if at == CURVE { 2 } else { 3 }) {
                    data[at + n * 8..at + n * 8 + 8].copy_from_slice(&word.to_le_bytes());
                }
            }
            let before = found(&data);
            let is_ours = |q: u64| heapish(q) && q >> 16 == HERE >> 16;
            let met = mark(&mut data, &before, &[], &OWN[usize::from(flies)], is_ours);
            assert_eq!([met.strays, met.curves], [0, 1]);
            data
        })
    }

    #[test]
    fn a_curve_a_ship_flew_along_once_is_told_by_nobody() {
        let [here, there] = told_of_two(false);
        assert!(here == there);
    }

    #[test]
    fn the_path_of_a_ship_that_flies_along_a_curve_is_told_as_there_or_not() {
        let [mut here, there] = told_of_two(true);
        assert!(here != there);
        here[PATH..PATH + 24].fill(0);
        assert!(here == there);
    }
}
