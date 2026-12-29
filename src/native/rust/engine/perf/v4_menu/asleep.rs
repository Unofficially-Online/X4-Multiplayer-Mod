//! Which components sleep: one place for each component met, found by its address.
//! One thread at a time: the one inside the UI move.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use super::element::{Element, flag};

/// The places (X4's menus have some 3,000 components); a power of two.
const PLACES: usize = 1 << 14;
/// No more than this many are taken: then the rest stays awake.
const FULL: u32 = (PLACES / 4 * 3) as u32;
/// Every sleeper is walked whole once in so many steps (updates of the menus' panel), whatever we were told.
const ROUND: u64 = 64;
/// Who was woken stays awake for so many steps: what moves in every step does not fall asleep between two moves.
const REST: u64 = 4;

/// It sleeps.
const SLEEPS: u64 = 1;
/// Its node is hidden from the scene.
const HIDDEN: u64 = 2;
/// Something of it is drawn.
const DRAWN: u64 = 4;
/// It is awake, and the word tells since when.
const WOKEN: u64 = 8;
/// Where that step stands.
const STEP_AT: u32 = 16;
/// Where its flags stand, as it had them when it fell asleep.
const FLAGS_AT: u32 = 16;
/// Where the number of its elements that are on stands.
const ON_AT: u32 = 32;

/// The components' addresses, 0 a free place.
static KEYS: [AtomicUsize; PLACES] = [const { AtomicUsize::new(0) }; PLACES];
/// What is known of them.
static WORDS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
/// Places taken.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// Components asleep.
static SLEEPERS: AtomicU32 = AtomicU32::new(0);

/// A sleeper as the walk needs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Sleeper {
    /// Its elements that are on.
    pub on: u32,
    /// Something of it is drawn.
    pub drawn: bool,
    /// Its turn to be walked whole.
    pub due: bool,
}

/// The place of a component, or the free one where it belongs.
fn place(key: usize) -> usize {
    let mut at = (key >> 3).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - PLACES.trailing_zeros());
    loop {
        let here = KEYS[at].load(Relaxed);
        if here == key || here == 0 {
            return at;
        }
        at = (at + 1) % PLACES;
    }
}

/// The component sleeps, and is still what it was when it fell asleep.
pub(super) fn sleeper(component: Element, step: u64) -> Option<Sleeper> {
    let at = place(component.0.value());
    let word = if KEYS[at].load(Relaxed) == 0 { 0 } else { WORDS[at].load(Relaxed) };
    let same = (word >> FLAGS_AT) as u16 == component.flags();
    (word & SLEEPS != 0 && same).then(|| Sleeper {
        on: (word >> ON_AT) as u32,
        drawn: word & DRAWN != 0,
        due: (step + at as u64).is_multiple_of(ROUND),
    })
}

/// The component falls asleep; with `hide` the scene leaves it out too. False: no place.
pub(super) fn sleep(component: Element, on: u32, drawn: bool, hide: bool) -> bool {
    let at = place(component.0.value());
    if KEYS[at].load(Relaxed) == 0 {
        if TAKEN.load(Relaxed) >= FULL {
            return false;
        }
        KEYS[at].store(component.0.value(), Relaxed);
        WORDS[at].store(0, Relaxed);
        TAKEN.fetch_add(1, Relaxed);
    }
    let old = WORDS[at].load(Relaxed);
    SLEEPERS.fetch_add(u32::from(old & SLEEPS == 0), Relaxed);
    let hidden = hide && !drawn && (old & HIDDEN != 0 || component.hide());
    let word = SLEEPS
        | if hidden { HIDDEN } else { 0 }
        | if drawn { DRAWN } else { 0 }
        | u64::from(component.flags()) << FLAGS_AT
        | u64::from(on) << ON_AT;
    WORDS[at].store(word, Relaxed);
    if old & HIDDEN != 0 && !hidden {
        component.show();
    }
    true
}

/// The component was not woken in the last `REST` steps.
pub(super) fn rested(component: Element, step: u64) -> bool {
    let word = WORDS[place(component.0.value())].load(Relaxed);
    // A free place has the word 0. A step before that one: another session.
    word & WOKEN == 0 || !(word >> STEP_AT..(word >> STEP_AT) + REST).contains(&step)
}

/// The component is awake from step `step` on; true when it slept.
pub(super) fn wake(component: Element, step: u64) -> bool {
    let at = place(component.0.value());
    if KEYS[at].load(Relaxed) == 0 {
        return false;
    }
    let old = WORDS[at].swap(WOKEN | step << STEP_AT, Relaxed);
    if old & HIDDEN != 0 {
        component.show();
    }
    if old & SLEEPS != 0 {
        SLEEPERS.fetch_sub(1, Relaxed);
    }
    old & SLEEPS != 0
}

/// Every component from `element` up to `root` (left out itself) is awake; the number that slept.
pub(super) fn wake_above(element: Element, root: Element, step: u64) -> u32 {
    let (mut at, mut woken) = (element, 0);
    // X4's trees are some ten deep; an element outside the tree ends at its own top.
    for _ in 0..64 {
        if at.is_none() || at == root {
            break;
        }
        if at.is(flag::COMPONENT) {
            woken += u32::from(wake(at, step));
        }
        at = at.above();
    }
    woken
}

/// Components asleep.
pub(super) fn sleepers() -> u32 {
    SLEEPERS.load(Relaxed)
}

/// Nobody is known any more (nobody may sleep now but in a panel that is gone).
pub(super) fn forget() {
    for (key, word) in KEYS.iter().zip(&WORDS) {
        key.store(0, Relaxed);
        word.store(0, Relaxed);
    }
    TAKEN.store(0, Relaxed);
    SLEEPERS.store(0, Relaxed);
}
