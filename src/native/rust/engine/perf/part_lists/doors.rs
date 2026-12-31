//! Where X4 changes what a list was made from. A part that comes to a parent or leaves it goes through one function of
//! X4's, nowhere else. A part at rest begins to work when it gets a movement controller, a block of animations or its
//! second body: one function each, and three make the block. (What gets a wreck's trail for its block is a new child of
//! the zone's: no list holds it.) A part that comes to rest stays on its lists until they are made anew: it is
//! called for nothing, as X4 does.
//!
//! Animations that begin or cease to have something for the step (`quiet`) are told by X4 itself: whoever gives a
//! timeline another stage calls a function of the part's, from one place alone.
//!
//! The controller's function has a door of ours already (`pipe_hud::view_switch`); it tells us. Every door is a
//! registered site: other modules hash some of these functions and read X4's bytes.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, image};

use super::{list, part, quiet};
use crate::perf::parent_door;
use crate::perf::pipe_hud::{self, view_switch};

/// The widest of them: a function with six whole-number arguments.
type Function = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;
/// `mov [rsp+0x10], rbx`.
const SAVE: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x10];
/// `push rdi`; `sub rsp, 0x40`.
const PUSH: &[u8] = &[0x40, 0x57, 0x48, 0x83, 0xec, 0x40];
/// The doors (`Component::ChangeParent` is shared via `perf::parent_door`).
const DOORS: usize = 5;
/// X4's functions and their first whole instructions, none with a reference in it. They go in between two steps, with
/// every other thread held; two begin with two instructions: the walk and the frame thread's work call those, and the
/// menus' helper, which is waited for.
static ENTRIES: [facts::Site; DOORS] = [
    entry(0x51_bb90, PUSH), // Destructible: the two bodies made
    entry(0x75_4770, SAVE), // the block of animations, three makers
    entry(0x75_8480, SAVE),
    entry(0x75_a9d0, SAVE),
    // the end of a timeline's change of stage: `jmp` to the part's function, when the timeline's flags are others now
    facts::Site::new(0x116_5ba3, &[0xe9, 0x48, 0x08, 0x5f, 0xff], None, TURNED, SiteKind::RipRef, 1),
];
/// The makers of the block of animations.
const MAKERS: core::ops::RangeInclusive<usize> = 1..=3;
/// Another stage in one of the part's timelines.
const STAGE: usize = 4;
/// The part's function for it.
const TURNED: u32 = 0x75_63f0;

/// A door's fact.
const fn entry(rva: u32, head: &'static [u8]) -> facts::Site {
    facts::Site::new(rva, head, None, 0, SiteKind::Entry, 0)
}

/// The doors in X4's code.
static SITES: [Site; DOORS] = [const { Site::new() }; DOORS];
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);

/// Ours.
fn ours() -> [Code; DOORS] {
    [
        Code::of::<Function>(door::<0>),
        Code::of::<Function>(door::<1>),
        Code::of::<Function>(door::<2>),
        Code::of::<Function>(door::<3>),
        Code::of::<Function>(door::<4>),
    ]
}

/// The jumps from X4's entries to the page: all of them reach it.
fn aim(page: Page) -> bool {
    (0..DOORS).all(|i| {
        let to = page.address_at(i as u32 * STRIDE);
        if i == STAGE {
            let to = to.and_then(|to| Code::from_c(to.as_c().cast()));
            SITES[i].aim_jump_over(&ENTRIES[i], c"part_lists", to);
        } else {
            SITES[i].aim_entry(&ENTRIES[i], c"part_lists", to);
        }
        SITES[i].aimed()
    })
}

/// The page with a jump to ours and a trampoline for each door.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|entry| image::mapped(entry.rva)) {
        return None;
    }
    let page = Page::near(&component::function::CONNECT_TO, aim)?;
    let written = page.write(|writer| {
        ours().into_iter().zip(&ENTRIES).enumerate().all(|(i, (code, entry))| {
            let (start, head) = (i as u32 * STRIDE, entry.original());
            writer.jump(start, code)
                && if i == STAGE {
                    writer.jump_back(start + BACK, image::address(TURNED))
                } else {
                    writer.trampoline(start + BACK, head, image::address(entry.rva).offset(head.len()))
                }
        })
    });
    written.then_some(page)
}

/// All doors ours, or all X4's again; false: at least one was somebody else's (or missing), the others are done.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = SITES.iter().fold(true, |ok, site| {
        let done = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        done && ok
    });
    frozen.thaw();
    ok
}

/// Frame thread, between two steps: all doors ours (tried once a game).
pub(super) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        pipe_hud::join_now(); // the menus' helper may stand in one of the heads
        let page = PAGE.get().or_else(prepare);
        PAGE.set(page);
        let all = page.is_some() && parent_door::ensure() && view_switch::ensure() && swap(true);
        if !all {
            swap(false); // those that were taken
        }
        STATE.store(if all { 1 } else { 2 }, Relaxed);
    }
    STATE.load(Relaxed) == 1
}

/// X4's heads back.
pub(super) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || swap(false)
}

/// 0 not tried, 1 ours, 2 refused.
pub(super) fn state() -> u32 {
    STATE.load(Relaxed)
}

/// Door `I`.
extern "C" fn door<const I: usize>(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let x4 = PAGE
        .get()
        .and_then(|page| page.address_at(I as u32 * STRIDE + BACK))
        .and_then(|at| at.as_c_fn::<Function>());
    let own = || x4.map_or(0, |x4| x4(a, b, c, d, e, f));
    match I {
        STAGE => turned(a, own),
        _ if MAKERS.contains(&I) => made(a, own),
        _ => working(a, own),
    }
}

/// X4 gives `part` another parent, or none, by `change`: the lists above it are wrong from now on, those above its new
/// place too.
pub(super) fn moving(part: usize, change: impl FnOnce() -> usize) -> usize {
    if !list::any() {
        return change();
    }
    let part = Address::new(part);
    let old = list::parent(part);
    list::mark(old);
    let answer = change();
    list::mark(old); // a list made of it while X4 changed it
    list::mark(list::parent(part));
    answer
}

/// X4 may set `part` to work by `change`: if it was at rest and is no longer, the lists above it are wrong.
pub(super) fn working(part: usize, change: impl FnOnce() -> usize) -> usize {
    if !list::any() {
        return change();
    }
    let part = Address::new(part);
    let still = part::still(part);
    let answer = change();
    if still && !part::still(part) {
        list::mark(list::parent(part));
    }
    answer
}

/// X4 may give `part` its block of animations, or fill it, by `change`. What was found out about the block in the
/// middle of that, or before somebody else puts his own flags into it, is not kept.
pub(super) fn made(part: usize, change: impl FnOnce() -> usize) -> usize {
    let answer = working(part, || {
        let answer = change();
        quiet::changed(Address::new(part));
        answer
    });
    quiet::changed(Address::new(part));
    answer
}

/// One of the timelines of `part` begins or ceases to have something for the step, by `change`: the flag itself is
/// written already.
pub(super) fn turned(part: usize, change: impl FnOnce() -> usize) -> usize {
    let answer = change();
    let part = Address::new(part);
    quiet::changed(part);
    if list::any() && !part::still(part) {
        list::mark(list::parent(part));
        quiet::changed(part);
    }
    answer
}
