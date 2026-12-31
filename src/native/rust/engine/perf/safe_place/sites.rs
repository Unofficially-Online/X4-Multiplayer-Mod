//! The two places of this module in X4, entered through a page of ours: the start of a script's evaluation of a safe
//! place (it marks the questions scripts ask) and the start of the zone's search. And X4's functions the lists use.
//! All first bytes but the free's are the same on 9.00 and 634655.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, gate, image, mem};

use super::asked::{self, Question};
use super::now;

/// A zone's search for a safe place: the zone, where the answer goes, a list handed in (0: X4 makes one), the place
/// asked for; on the stack `Question::more`.
#[rustfmt::skip]
pub(super) type Search = extern "C" fn(
    usize, usize, usize, usize, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64,
) -> usize;
/// A script's evaluation of a safe place: its description, where the answer goes, the script, the space; on the stack
/// the space the place is told in, where to note what was asked (0: nowhere), a size.
type Evaluate = extern "C" fn(usize, usize, usize, usize, usize, usize, u64) -> usize;

/// The two entries: evaluation, search.
const ENTRIES: [u32; 2] = [0xc72380, 0x835b80];
/// X4's functions the lists use: a space's children into a vector; the first and the next neighbour of a zone; the
/// ship at whose dock a ship stands; a list's boxes given back; memory given back.
const HELPERS: [u32; 6] = [0x3383e0, 0x867af0, 0x674e00, 0x7fefa0, 0x47a760, 0x14dbee0];
/// The first 16 bytes of the entries and helpers, SHA-256.
const PINS: [(u32, &CStr); 8] = [
    (ENTRIES[0], c"4a3bb4d0fcd1051a2b71ec0cb5f277437e0099abd8982087ed5aac717e293f50"),
    (ENTRIES[1], c"983533c0799b4ca747101ebc49a67b431234ef13970c9945570e130ba8750485"),
    (HELPERS[0], c"f26e24ae6d9ed4142cfe0c5964b6a9ffd36c0e16035663bc5038c134d6061a6a"),
    (HELPERS[1], c"d0a3edfdc825e20e839d6afa89327f4cd0a43ed7fee93a70525ab1da5da41dff"),
    (HELPERS[2], c"0ba675ebc8dd4572bf8879b730c0ce4f8bf1018c83408620a1936e0a8fdb4292"),
    (HELPERS[3], c"82d98868b68577d2dfe9998c93c299332922ee016c00dab02f366daaec1e090a"),
    (HELPERS[4], c"c15854b6d5fb21aa6ececcea7eb694c1f68cd29dfd9eff17f8daccfac87a98fe"),
    (HELPERS[5], c"a28d5cca41291164e4fca53de2d466ab0801ba82a659bb563944e4b3dd851e85"),
];
/// X4's filter "has a body of its own", and the object that names it as the place where a walk goes no deeper.
const FILTERS: [u32; 2] = [0x2f5b5f8, 0x2f59ca8];
/// Stolen bytes of each entry: the stack kept in a register and one store into the caller's room.
const STOLEN: usize = 7;

/// Two jumps to us, then two trampolines.
type Page = CodePage<4096>;
/// From one to the next on the page.
const STRIDE: u32 = 64;

/// X4's functions, ready to call.
#[derive(Clone, Copy)]
pub(super) struct X4 {
    /// The search itself.
    pub(super) search: Search,
    /// Children of a block that a filter takes, behind what the vector holds: the block, the vector, the filter,
    /// where to go no deeper, 0.
    pub(super) children: extern "C" fn(usize, usize, usize, usize, u8),
    /// The first neighbour: where the walk stands (40 bytes), a zone's connections, the kind, which ones.
    pub(super) first: extern "C" fn(usize, usize, u32, u8) -> usize,
    /// The next one.
    pub(super) next: extern "C" fn(usize) -> usize,
    /// The ship at whose dock a ship stands: the ship, where it goes; answers that place.
    pub(super) docked: extern "C" fn(usize, usize) -> usize,
    /// A list's boxes given back.
    pub(super) empty: extern "C" fn(usize),
    /// Memory given back.
    pub(super) free: extern "C" fn(usize),
    /// `FILTERS`.
    pub(super) filters: [usize; 2],
}

/// X4's functions and the entries' two states.
#[derive(Clone, Copy)]
struct Hooks {
    /// X4's functions.
    x4: X4,
    /// X4's own evaluation.
    evaluate: Evaluate,
    /// X4's bytes.
    original: [[u8; STOLEN]; 2],
    /// The jumps to the page.
    jumps: [[u8; STOLEN]; 2],
}

/// Made once.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// A bit for each entry that is ours.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Refused installations: after the first one nothing is tried again.
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// A script's evaluation runs on the frame thread.
static SCRIPT: AtomicU32 = AtomicU32::new(0);

/// The entries that are ours: 3 is both.
pub(super) fn installed() -> u32 {
    INSTALLED.load(Relaxed)
}

/// Refusals.
pub(super) fn refused() -> u32 {
    REFUSED.load(Relaxed)
}

/// X4's functions once the page is made.
pub(super) fn x4() -> Option<X4> {
    HOOKS.get().map(|hooks| hooks.x4)
}

/// In the place of X4's evaluation: the same, marked.
extern "C" fn evaluate(
    what: usize,
    out: usize,
    script: usize,
    space: usize,
    told_in: usize,
    noted: usize,
    size: u64,
) -> usize {
    let own = HOOKS.get().expect("safe_place page").evaluate;
    if now() == 0 || !gate::on_frame_thread() {
        return own(what, out, script, space, told_in, noted, size);
    }
    let before = SCRIPT.swap(1, Relaxed);
    let answer = own(what, out, script, space, told_in, noted, size);
    SCRIPT.store(before, Relaxed);
    answer
}

/// In the place of X4's search.
#[allow(clippy::too_many_arguments)]
#[rustfmt::skip]
extern "C" fn search(
    zone: usize, out: usize, listed: usize, from: usize, a5: u64, a6: u64, a7: u64, a8: u64, a9: u64, a10: u64,
    a11: u64, a12: u64, a13: u64, a14: u64, a15: u64, a16: u64, a17: u64, a18: u64, a19: u64, a20: u64, a21: u64,
) -> usize {
    let x4 = HOOKS.get().expect("safe_place page").x4;
    let more = [a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21];
    let question = Question { zone, out, listed, from, more };
    if now() == 0 || !gate::on_frame_thread() || SCRIPT.load(Relaxed) == 0 {
        question.put(x4.search)
    } else {
        asked::answer(&x4, &question)
    }
}

/// The jump from `entry` to entry `i` of `page`, filled up with breakpoints.
fn jump_to(entry: Address, page: Page, i: usize) -> Option<[u8; STOLEN]> {
    let distance = patch::rel32(entry, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(distance).ok()?;
    let mut jump = [0xcc; STOLEN];
    jump[..5].copy_from_slice(&patch::jump_bytes(distance));
    Some(jump)
}

/// The page made, X4's functions checked by their first bytes and its filters by what they hold.
fn prepare() -> Option<Hooks> {
    let known = |&(rva, digest): &(u32, &CStr)| {
        image::mapped(rva)
            && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
    };
    let filters = FILTERS.map(|rva| image::address(rva).value());
    if !PINS.iter().all(known)
        || !FILTERS.iter().all(|&rva| image::mapped(rva))
        || Address::new(filters[1]).read::<usize>() != Some(filters[0])
    {
        return None;
    }
    let entries = ENTRIES.map(image::address);
    let original = [entries[0].read::<[u8; STOLEN]>()?, entries[1].read::<[u8; STOLEN]>()?];
    let page = Page::near(&POST_EVENT, |page| (0..2).all(|i| jump_to(entries[i], page, i).is_some()))?;
    let codes = [Code::of(evaluate as Evaluate), Code::of(search as Search)];
    let back = |i: usize| (2 + i as u32) * STRIDE;
    let written = page.write(|w| {
        w.fill_int3(0, 4 * STRIDE)
            && (0..2).all(|i| {
                w.jump(i as u32 * STRIDE, codes[i])
                    && w.trampoline(back(i), &original[i], entries[i].offset(STOLEN))
            })
    });
    let [children, first, next, docked, empty, free] = HELPERS.map(image::address);
    let hooks = Hooks {
        x4: X4 {
            search: page.address_at(back(1))?.as_c_fn()?,
            children: children.as_c_fn()?,
            first: first.as_c_fn()?,
            next: next.as_c_fn()?,
            docked: docked.as_c_fn()?,
            empty: empty.as_c_fn()?,
            free: free.as_c_fn()?,
            filters,
        },
        evaluate: page.address_at(back(0))?.as_c_fn()?,
        original,
        jumps: [jump_to(entries[0], page, 0)?, jump_to(entries[1], page, 1)?],
    };
    written.then_some(hooks)
}

/// The jumps in or out, X4's other threads held; true when both are as asked.
fn exchange(hooks: &Hooks, install: bool) -> bool {
    patch::freeze().is_some_and(|frozen| {
        let base = Address::new(image::base() as usize);
        for (i, &entry) in ENTRIES.iter().enumerate() {
            let ours = installed() >> i & 1 != 0;
            let (old, new) = if install {
                (&hooks.original[i], &hooks.jumps[i])
            } else {
                (&hooks.jumps[i], &hooks.original[i])
            };
            if ours != install && patch::swap_block(base, entry, old, new) {
                INSTALLED.fetch_xor(1 << i, Relaxed);
            }
        }
        frozen.thaw();
        installed() == if install { 3 } else { 0 }
    })
}

/// The jumps in (frame thread, between two steps); false when X4 is not as known: then nothing of ours runs.
pub(super) fn install() -> bool {
    if installed() == 3 {
        return true;
    }
    if refused() != 0 {
        return false;
    }
    if HOOKS.get().is_none() {
        HOOKS.set(prepare());
    }
    let done = HOOKS.get().is_some_and(|hooks| exchange(&hooks, true));
    if !done {
        REFUSED.fetch_add(1, Relaxed);
        remove();
    }
    done
}

/// X4's bytes back.
pub(super) fn remove() -> bool {
    installed() == 0 || HOOKS.get().is_some_and(|hooks| exchange(&hooks, false))
}

const _: () = assert!(STOLEN < STRIDE as usize);

#[cfg(test)]
mod tests {
    use super::*;

    /// What X4's evaluation was given.
    static GIVEN: Cell<[usize; 7]> = Cell::new([0; 7]);
    /// What X4's search was given.
    static ASKED: Cell<[u64; 21]> = Cell::new([0; 21]);

    /// In the place of X4's evaluation.
    extern "C" fn x4s_evaluation(
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
        g: u64,
    ) -> usize {
        GIVEN.set([a, b, c, d, e, f, g as usize]);
        8
    }

    /// In the place of X4's search.
    #[rustfmt::skip]
    extern "C" fn x4s_search(
        a: usize, b: usize, c: usize, d: usize, e: u64, f: u64, g: u64, h: u64, i: u64, j: u64, k: u64, l: u64,
        m: u64, n: u64, o: u64, p: u64, q: u64, r: u64, s: u64, t: u64, u: u64,
    ) -> usize {
        ASKED.set([a as u64, b as u64, c as u64, d as u64, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u]);
        22
    }

    extern "C" fn children(_: usize, _: usize, _: usize, _: usize, _: u8) {}
    extern "C" fn first(_: usize, _: usize, _: u32, _: u8) -> usize {
        0
    }
    extern "C" fn one(_: usize) -> usize {
        0
    }
    extern "C" fn two(_: usize, _: usize) -> usize {
        0
    }
    extern "C" fn nothing(_: usize) {}

    /// X4's evaluation has three arguments on the stack, its search 17: X4 gets every one of them as it was. Without
    /// the evaluation's three X4 read whatever stood there, and both X4s of a game ended in their first step.
    #[test]
    fn every_argument_reaches_x4() {
        HOOKS.set(Some(Hooks {
            x4: X4 {
                search: x4s_search,
                children,
                first,
                next: one,
                docked: two,
                empty: nothing,
                free: nothing,
                filters: [0; 2],
            },
            evaluate: x4s_evaluation,
            original: [[0; STOLEN]; 2],
            jumps: [[0; STOLEN]; 2],
        }));
        let evaluation: Evaluate = evaluate;
        assert_eq!(evaluation(1, 2, 3, 4, 5, 6, 7), 8);
        assert_eq!(GIVEN.get(), [1, 2, 3, 4, 5, 6, 7]);
        let asked: Search = search;
        assert_eq!(asked(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21), 22);
        assert_eq!(ASKED.get(), core::array::from_fn(|i| i as u64 + 1));
        HOOKS.set(None);
    }
}
