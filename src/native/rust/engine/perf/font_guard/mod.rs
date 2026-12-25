//! X4's font table, one thread at a time once a UI move may leave the frame thread. The table is a tree by font name
//! and size; the look-up (0xf93460) loads a font it does not know and puts it in, without a lock, because X4 asks from
//! one thread only. With `X4MP_PIPE_HUD` the UI helper measures its texts (`GetTextHeight`, `GetTextLines`) while the
//! frame thread draws the texts of the world: two fonts put in at once, or one put in under a look-up, can close the
//! tree to a ring, as the camera's view blocks did in ft7. Behind the same lock: X4's list of the texts it has already
//! warned about (0xf90e70), a growing array both sides may write.
//!
//! Every thread takes the lock, at every look-up: a picture's helper may already be in one when a UI move is sent, so
//! "only while a move is out" would let the two meet. Its holder may come back in. It is a leaf: X4's font code posts no
//! event, asks no pose, never comes to the doors of the view (`pipe_hud`), and waits for one thread only, the one that
//! reads files, which asks for no font. So nobody waits for the lock with something its holder needs.
//!
//! Fails closed: an entry that is not X4's keeps the UI move on the frame thread.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, image, os};

use crate::presentation::ui::replay::ui_replay::ui_thread;

/// The look-up: table, name, unused, size, two settings, the texture's name; the font. Whole numbers all.
type LookUp = extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> usize;
/// The warning: text, what it says.
type Warn = extern "C" fn(usize, usize);

/// X4's functions.
const SITES: [u32; 2] = [0xf93460, 0xf90e70];
/// Their first 16 bytes, the same in both builds (no reference in them).
const HEADS: [[u8; 16]; 2] = [
    [0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c, 0x24, 0x18, 0x56, 0x57, 0x41, 0x56, 0x48, 0x83],
    [0x40, 0x56, 0x57, 0x41, 0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0x79, 0x18, 0x10, 0x48, 0x8b],
];
/// Our jump in place of the first five bytes: one register saved, or three pushed.
type Head = [u8; 5];
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;

/// The table's root and number of fonts; a node's children.
const ROOT: usize = 0x8;
/// See `ROOT`.
const COUNT: usize = 0x28;
/// See `ROOT`.
const CHILDREN: [usize; 2] = [0x8, 0x10];
/// Deeper than a tree of all fonts can be.
const DEPTH: usize = 64;

/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// One thread in X4's font code.
static LOCK: SrwLock = SrwLock::new();
/// Which one (0: none).
static HELD_BY: AtomicU32 = AtomicU32::new(0);
/// Look-ups and warnings under the lock.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Of them, the UI helper's.
static HELPER: AtomicU64 = AtomicU64::new(0);
/// Of them, those that found another thread inside: each one a meeting in X4's tree without the lock.
static MET: AtomicU64 = AtomicU64::new(0);
/// How long they waited, nanoseconds.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Fonts put in under the lock.
static LOADED: AtomicU64 = AtomicU64::new(0);
/// Trees that were not whole after that (must stay 0).
static BROKEN: AtomicU64 = AtomicU64::new(0);

/// Run `body` as the only thread in it; the holder passes.
fn alone<R>(body: impl FnOnce() -> R) -> R {
    let me = os::thread_id();
    if HELD_BY.load(Relaxed) == me {
        return body();
    }
    ASKS.fetch_add(1, Relaxed);
    let met = HELD_BY.load(Relaxed) != 0;
    let start = if met { os::now_ns() } else { 0 };
    LOCK.with_exclusive(|| {
        if met {
            MET.fetch_add(1, Relaxed);
            WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        }
        HELD_BY.store(me, Relaxed);
        let result = body();
        HELD_BY.store(0, Relaxed);
        result
    })
}

/// The fonts in the table by its own count.
fn fonts(table: usize) -> u64 {
    Address::new(table).offset(COUNT).read::<u64>().unwrap_or(0)
}

/// The nodes under `at` by its `children`; none when they are more than `most`, lie too deep (a ring) or cannot be read.
fn nodes(at: usize, depth: usize, most: u64, children: &impl Fn(usize) -> Option<[usize; 2]>) -> Option<u64> {
    if at == 0 {
        return Some(0);
    }
    let below = depth.checked_sub(1)?;
    let mut found = 1;
    for child in children(at)? {
        found += nodes(child, below, most, children)?;
        if found > most {
            return None;
        }
    }
    Some(found)
}

/// As many fonts hang in the tree as it says.
fn whole(table: usize) -> bool {
    let word = |at: usize, offset: usize| Address::new(at).offset(offset).read::<usize>();
    let children = |at| Some([word(at, CHILDREN[0])?, word(at, CHILDREN[1])?]);
    let most = fonts(table);
    word(table, ROOT).and_then(|root| nodes(root, DEPTH, most, &children)) == Some(most)
}

/// X4's function `i`, past our jump.
fn x4_code(i: usize) -> Option<Address> {
    PAGE.get()?.address_at(i as u32 * STRIDE + BACK)
}

/// The look-up's entry.
extern "C" fn look_up(
    table: usize,
    name: usize,
    unused: usize,
    size: usize,
    a: usize,
    b: usize,
    texture: usize,
) -> usize {
    let x4 = x4_code(0).and_then(|at| at.as_c_fn::<LookUp>()).expect("font_guard page");
    HELPER.fetch_add(u64::from(ui_thread::on_helper()), Relaxed);
    alone(|| {
        let before = fonts(table);
        let font = x4(table, name, unused, size, a, b, texture);
        if fonts(table) != before {
            LOADED.fetch_add(1, Relaxed);
            BROKEN.fetch_add(u64::from(!whole(table)), Relaxed);
        }
        font
    })
}

/// The warning's entry.
extern "C" fn warn(text: usize, message: usize) {
    let x4 = x4_code(1).and_then(|at| at.as_c_fn::<Warn>()).expect("font_guard page");
    alone(|| x4(text, message));
}

/// X4's five bytes at entry `i`.
fn original(i: usize) -> Head {
    core::array::from_fn(|at| HEADS[i][at])
}

/// The jump from entry `i` to the page.
fn jump(page: Page, i: usize) -> Option<Head> {
    let rel = patch::rel32(image::address(SITES[i]), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    Some(patch::jump_bytes(rel))
}

/// The page with two jumps to ours and two trampolines.
fn prepare() -> Option<Page> {
    let x4s =
        |i: usize| image::mapped(SITES[i]) && image::address(SITES[i]).read::<[u8; 16]>() == Some(HEADS[i]);
    if !(0..SITES.len()).all(x4s) {
        return None;
    }
    let page = Page::near(&x4::data::player_controller::proposed::function::GET_TRANSFORM, |page| {
        (0..SITES.len()).all(|i| jump(page, i).is_some())
    })?;
    let ours = [Code::of::<LookUp>(look_up), Code::of::<Warn>(warn)];
    let written = page.write(|writer| {
        ours.into_iter().enumerate().all(|(i, code)| {
            let start = i as u32 * STRIDE;
            let head = original(i);
            writer.jump(start, code)
                && writer.trampoline(start + BACK, &head, image::address(SITES[i]).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// Swap both heads, X4's for ours or back; false: at least one was neither.
fn swap(page: Page, on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let base = Address::new(image::base() as usize);
    let ok = (0..SITES.len()).fold(true, |ok, i| {
        jump(page, i).is_some_and(|ours| {
            let x4 = original(i);
            let (from, to) = if on { (&x4, &ours) } else { (&ours, &x4) };
            patch::swap_block(base, SITES[i], from, to)
        }) && ok
    });
    frozen.thaw();
    ok
}

/// Frame thread, before a UI move leaves it: both entries ours (tried once a game), or the move stays.
pub(crate) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        let page = PAGE.get().or_else(prepare);
        PAGE.set(page);
        let both = page.is_some_and(|page| swap(page, true));
        if let (false, Some(page)) = (both, page) {
            swap(page, false); // the one that was taken
        }
        STATE.store(if both { 1 } else { 2 }, Release);
    }
    STATE.load(Relaxed) == 1
}

/// X4's heads back (the gate's stop).
pub(crate) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || PAGE.get().is_some_and(|page| swap(page, false))
}

/// Fields of the `PERF_ENGINE` row, once tried.
pub(crate) fn fields(row: &mut Row<'_>) {
    let state = STATE.load(Acquire);
    if state == 0 {
        return;
    }
    row.uint("fg_state", state);
    for (name, value) in [
        ("fg_asks", &ASKS),
        ("fg_helper", &HELPER),
        ("fg_met", &MET),
        ("fg_wait_ns", &WAIT_NS),
        ("fg_loaded", &LOADED),
        ("fg_broken", &BROKEN),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicBool;

    /// Two threads that look a font up at the same moment, each coming back in while it holds the lock, are never both
    /// inside; without the lock this test sees them meet.
    #[test]
    fn one_thread_at_a_time() {
        extern crate std;
        static INSIDE: AtomicU32 = AtomicU32::new(0);
        static MOST: AtomicU32 = AtomicU32::new(0);
        static GO: AtomicBool = AtomicBool::new(false);
        let ask = || {
            while !GO.load(Acquire) {
                core::hint::spin_loop();
            }
            for _ in 0..2_000 {
                alone(|| {
                    MOST.fetch_max(INSIDE.fetch_add(1, Relaxed) + 1, Relaxed);
                    alone(core::hint::spin_loop);
                    INSIDE.fetch_sub(1, Relaxed);
                });
            }
        };
        std::thread::scope(|scope| {
            scope.spawn(ask);
            scope.spawn(ask);
            GO.store(true, Release);
        });
        assert_eq!((MOST.load(Relaxed), HELD_BY.load(Relaxed)), (1, 0));
    }

    /// A whole tree counts all its nodes; one too many, a ring (as the camera's in ft7) and a node that cannot be read
    /// give none, and the count ends.
    #[test]
    fn a_ring_is_seen() {
        let count = |tree: [[usize; 2]; 3], most| {
            nodes(1, DEPTH, most, &|at| tree.get(at - 1).copied().filter(|node| node[0] != usize::MAX))
        };
        assert_eq!(count([[2, 3], [0, 0], [0, 0]], 3), Some(3));
        assert_eq!(count([[2, 3], [0, 0], [0, 0]], 2), None);
        assert_eq!(count([[2, 3], [0, 0], [1, 0]], u64::MAX), None);
        assert_eq!(count([[2, 0], [usize::MAX, 0], [0, 0]], 3), None);
        assert_eq!(nodes(0, DEPTH, 0, &|_| None), Some(0));
    }
}
