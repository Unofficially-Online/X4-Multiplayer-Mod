//! Trees of made-up parts, walked X4's way and along the lists: the same parts at work are called in the same order,
//! also when one of them changes the tree or sets another to work in the middle of the walk.
extern crate std;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::vec::Vec;
use std::{boxed::Box, vec};

use super::part::{self, Below, Move};
use super::{doors, list, mode_of, quiet};
use x4::Address;

/// The words of a part.
const WORDS: usize = 0x300 / 8;
/// Its parent.
const PARENT: usize = 0x70 / 8;
/// Its controller.
const CONTROLLER: usize = 0x200 / 8;
/// Its two bodies.
const BODIES: usize = 0x260 / 8;
/// Its block of animations.
const ANIMATIONS: usize = 0x208 / 8;
/// The words of a timeline, the place of its flags.
const TIMELINE: [usize; 2] = [0x90 / 8, 0x88 / 8];
/// The two rows of parts below it, X4's order.
const SIDE: [usize; 2] = [0xa8 / 8, 0xa0 / 8];
/// The slots of a class's table: is it of a class, the Move, does it keep a walkable mesh, does it move its arms, the
/// speed of its animations.
const SLOTS: [usize; 5] = [573, 674, 0x1c08 / 8, 827, 843];

/// `xor al, al`; `ret`, with room behind it: the table's reader looks at more.
static NO: [u8; 80] = {
    let mut code = [0xcc; 80];
    code[0] = 0x32;
    code[1] = 0xc0;
    code[2] = 0xc3;
    code
};
/// `ret 0`: the update of a controller that does nothing.
static NOTHING: [u8; 8] = [0xc2, 0, 0, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc];
/// `nop`; `ret`: one that does something. Nobody calls it here, and an empty function of ours would be one that does
/// nothing (`ret` alone).
static SOMETHING: [u8; 8] = [0x90, 0xc3, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc];

/// What a part does when it is first called in a step: another part goes to a new parent, or none; another part gets a
/// controller. Once only: a live walk calls a part again that hangs itself on at the end of its row, for ever.
#[derive(Clone, Copy)]
enum Act {
    /// The part, its new parent and side.
    To(usize, Option<(usize, usize)>),
    /// The part.
    Works(usize),
    /// The part has nothing to do from now on: nobody is told.
    Rests(usize),
    /// The part gets animations, or one of those it has gets or loses something to start.
    Turns(usize),
}

std::thread_local! {
    /// The parts at work in the order they were called.
    static LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// All calls.
    static CALLS: Cell<usize> = const { Cell::new(0) };
    /// The walk goes along the lists.
    static LISTS: Cell<bool> = const { Cell::new(false) };
    /// What the parts of this step do, by number.
    static ACTS: RefCell<HashMap<usize, Vec<Act>>> = RefCell::new(HashMap::new());
    /// The parts of the tree by number less one.
    static TREE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// The lists are one table: one test at a time.
static ALONE: Mutex<()> = Mutex::new(());

/// The word `i` of `part`.
fn get(part: usize, i: usize) -> usize {
    Address::new(part + 8 * i).load_plain::<usize>()
}

/// It is `value` now.
fn set(part: usize, i: usize, value: usize) {
    Address::new(part + 8 * i).store_plain::<usize>(value);
}

/// Memory that stays.
fn kept<const N: usize>(words: [usize; N]) -> usize {
    Box::leak(Box::new(words)).as_ptr() as usize
}

/// A class that is no space.
extern "C" fn is_class(_part: usize, _class: i32) -> u8 {
    0
}

/// What X4's Move of any part does here: work if there is some, then the parts below.
fn moves(part: usize, works: bool) {
    CALLS.set(CALLS.get() + 1);
    if works {
        let number = get(part, 1);
        LOG.with_borrow_mut(|log| log.push(number));
        for act in ACTS.with_borrow_mut(|acts| acts.remove(&number)).unwrap_or_default() {
            done(act);
        }
    }
    if LISTS.get() {
        return list::walked(Address::new(part));
    }
    for side in 0..2 {
        for (part, _) in Below::of(Address::new(part), side, 0).into_iter().flatten() {
            part::moved(part);
        }
    }
}

/// Whether `part` has work, asked of itself: nothing that was found out before counts.
fn works(part: usize) -> bool {
    let block = get(part, ANIMATIONS);
    get(part, CONTROLLER) == world().1[1] || block != 0 && get(get(block, 0), TIMELINE[1]) & 4 != 0
}

/// Positional's.
extern "C" fn plain(part: usize) {
    moves(part, works(part));
}

/// Destructible's: with bodies to carry along.
extern "C" fn solid(part: usize) {
    moves(part, works(part) || get(part, BODIES) != 0);
}

/// Component's.
extern "C" fn bare(part: usize) {
    moves(part, false);
}

/// Another class's: always at work.
extern "C" fn other(part: usize) {
    moves(part, true);
}

/// The speed of nearly all animations.
extern "C" fn one(_part: usize, _time: f64) -> f32 {
    1.0
}

/// The four classes' tables and the two controllers, idle and at work.
fn world() -> &'static ([usize; 4], [usize; 2]) {
    static WORLD: OnceLock<([usize; 4], [usize; 2])> = OnceLock::new();
    WORLD.get_or_init(|| {
        part::moves_are([plain, solid, bare]);
        let table = |own: Move| {
            let mut slots = vec![0usize; 1100];
            let (is, no) = (is_class as *const () as usize, NO.as_ptr() as usize);
            for (slot, at) in SLOTS.into_iter().zip([is, own as usize, no, no, one as *const () as usize]) {
                slots[slot] = at;
            }
            slots.leak().as_ptr() as usize
        };
        let controller = |update: usize| {
            let mut slots = [0; 64];
            slots[0x108 / 8] = update;
            kept([kept(slots), 0])
        };
        let own: [Move; 4] = [plain, solid, bare, other];
        (own.map(table), [controller(NOTHING.as_ptr() as usize), controller(SOMETHING.as_ptr() as usize)])
    })
}

/// `part` hangs on `parent` from now on, at the end of a bucket of `side`.
fn hang(part: usize, parent: usize, side: usize) {
    let mut held = get(parent, SIDE[side]);
    if held == 0 {
        let buckets = kept([0usize; 12]); // three of four words
        held = kept([0, buckets, buckets + 3 * 0x20, 0, 0]);
        set(parent, SIDE[side], held);
    }
    let bucket = get(held, 1) + get(part, 1) % 3 * 0x20;
    let mut parts: Vec<usize> = (get(bucket, 0)..get(bucket, 1)).step_by(8).map(|at| get(at, 0)).collect();
    parts.push(part);
    let parts = parts.leak().as_ptr_range();
    set(bucket, 0, parts.start as usize);
    set(bucket, 1, parts.end as usize);
    set(held, 4, get(held, 4) + 1);
    set(part, PARENT, parent);
}

/// `part` hangs nowhere: its place is empty, those behind it stay where they are.
fn unhang(part: usize) {
    let parent = get(part, PARENT);
    for held in
        SIDE.map(|side| if parent == 0 { 0 } else { get(parent, side) }).into_iter().filter(|h| *h != 0)
    {
        for bucket in (get(held, 1)..get(held, 2)).step_by(0x20) {
            for at in (get(bucket, 0)..get(bucket, 1)).step_by(8).filter(|at| get(*at, 0) == part) {
                set(at, 0, 0);
                set(held, 4, get(held, 4) - 1);
            }
        }
    }
    set(part, PARENT, 0);
}

/// `act`, through our doors.
fn done(act: Act) {
    let part = |n: usize| TREE.with_borrow(|tree| tree[n]);
    match act {
        Act::To(n, to) => {
            let mut above = to.map(|(parent, _)| part(parent)); // not below itself
            while above.is_some_and(|at| at != 0 && at != part(n)) {
                above = above.map(|at| get(at, PARENT));
            }
            if above != Some(part(n)) {
                doors::moving(part(n), || {
                    unhang(part(n));
                    if let Some((parent, side)) = to {
                        hang(part(n), part(parent), side);
                    }
                    0
                });
            }
        }
        Act::Rests(n) => set(part(n), CONTROLLER, world().1[0]),
        Act::Turns(n) if get(part(n), ANIMATIONS) == 0 => {
            doors::made(part(n), || {
                set(part(n), ANIMATIONS, animated(4));
                0
            });
        }
        Act::Turns(n) => {
            let line = get(get(part(n), ANIMATIONS), 0);
            set(line, TIMELINE[1], get(line, TIMELINE[1]) ^ 4);
            doors::turned(part(n), || 0);
        }
        Act::Works(n) => {
            doors::working(part(n), || {
                set(part(n), CONTROLLER, world().1[1]);
                0
            });
        }
    }
}

/// A block of three timelines, the first with `flags`.
fn animated(flags: usize) -> usize {
    let lines = kept([0usize; 3 * TIMELINE[0]]);
    set(lines, TIMELINE[1], flags);
    let mut block = [0usize; 32];
    block[0] = lines;
    block[1] = lines + 3 * 8 * TIMELINE[0];
    aligned(block)
}

/// Memory that stays, at a multiple of 16 bytes.
fn aligned(words: [usize; 32]) -> usize {
    #[repr(align(16))]
    struct Aligned([usize; 32]);
    Box::leak(Box::new(Aligned(words))).0.as_ptr() as usize
}

/// Numbers by chance, the same for the same seed.
struct Dice(u64);

impl Dice {
    /// One below `n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

/// A tree of `n` parts, seven in ten of them at rest; the first is the owner.
fn grown(dice: &mut Dice, n: usize) -> Vec<usize> {
    let (classes, controllers) = world();
    let mut tree = Vec::new();
    for i in 0..n {
        let part = kept([0; WORDS]);
        let class = if i == 0 { 0 } else { [0, 0, 0, 1, 1, 2, 3][dice.below(7)] };
        set(part, 0, classes[class]);
        set(part, 1, i + 1);
        if class != 2 {
            set(part, CONTROLLER, [0, controllers[0], controllers[0], controllers[1]][dice.below(4)]);
        }
        if class < 2 && dice.below(3) == 0 {
            set(part, ANIMATIONS, animated([0, 0, 0, 4][dice.below(4)]));
        }
        if class == 1 && dice.below(4) == 0 {
            set(part, BODIES, 1);
            set(part, BODIES + 1, 1);
        }
        if i != 0 {
            hang(part, tree[dice.below(i.min(12))], dice.below(2));
        }
        tree.push(part);
    }
    tree
}

/// What the parts do in the steps to come.
fn plans(dice: &mut Dice, steps: usize, parts: usize) -> Vec<HashMap<usize, Vec<Act>>> {
    let mut one = |step: usize| {
        let mut acts: HashMap<usize, Vec<Act>> = HashMap::new();
        for _ in 0..if step % 6 == 0 { dice.below(4) } else { 0 } {
            let (by, what) = (1 + dice.below(parts), 1 + dice.below(parts - 1));
            let act = match dice.below(8) {
                0 | 1 => Act::To(what, Some((dice.below(parts), dice.below(2)))),
                2 => Act::To(what, None),
                3 => Act::Rests(what),
                4 | 5 => Act::Turns(what),
                _ => Act::Works(what),
            };
            acts.entry(by).or_default().push(act);
        }
        acts
    };
    (0..steps).map(&mut one).collect()
}

/// The calls of the parts at work, step by step, and all calls: X4's way or along the lists.
fn walked(seed: u64, lists: bool) -> (Vec<Vec<usize>>, usize) {
    let mut dice = Dice(seed);
    let parts = 20 + dice.below(60);
    let tree = grown(&mut dice, parts);
    let (owner, plans) = (tree[0], plans(&mut dice, 24, parts));
    TREE.set(tree);
    LISTS.set(lists);
    CALLS.set(0);
    let mut logs = Vec::new();
    for (step, acts) in plans.into_iter().enumerate() {
        ACTS.set(acts);
        list::step_begin(seed * 100 + step as u64, list::SPOT);
        part::moved(Address::new(owner));
        logs.push(LOG.take());
        if lists {
            list::compared(Address::new(owner));
        }
    }
    ACTS.take();
    list::forget();
    quiet::forget();
    (logs, CALLS.get())
}

/// The same parts at work in the same order, with fewer calls; and no list is ever wrong. Without the quiet animations
/// parts with animations are called that do nothing: they are not in the log, only among the calls.
#[test]
fn the_same_parts_work_in_the_same_order() {
    let _alone = ALONE.lock();
    for on in [false, true] {
        quiet::set(on, one as *const () as usize);
        let mut calls = [0; 2];
        for seed in 1..400 {
            let ((x4, all), (ours, fewer)) = (walked(seed, false), walked(seed, true));
            for (step, (x4, ours)) in x4.iter().zip(&ours).enumerate() {
                assert_eq!(x4, ours, "quiet {on}, seed {seed}, step {step}");
            }
            calls = [calls[0] + all, calls[1] + fewer];
        }
        assert!(!list::wrong());
        assert!(calls[1] * 10 < calls[0] * 9, "quiet {on}: {calls:?}");
    }
}

/// A list that says something else than the tree is found out: a change that came through no door of ours.
#[test]
fn a_change_without_a_word_is_seen() {
    let _alone = ALONE.lock();
    let tree = grown(&mut Dice(7), 40);
    let owner = Address::new(tree[0]);
    LISTS.set(true);
    ACTS.take();
    list::step_begin(0, list::SPOT);
    list::compared(owner);
    assert!(!list::wrong());
    let late = kept([0; WORDS]);
    set(late, 0, world().0[3]);
    set(late, 1, 41);
    hang(late, tree[0], 1);
    list::compared(owner);
    assert!(list::wrong());
    list::forget();
    list::right_again();
    LOG.take();
}

/// A part whose animations have nothing to start is at rest until X4 says that they have; without the switch it is not.
#[test]
fn quiet_animations_are_rest() {
    let _alone = ALONE.lock();
    let (own, part) = (one as *const () as usize, kept([0; WORDS]));
    let at = Address::new(part);
    set(part, 0, world().0[0]);
    set(part, ANIMATIONS, animated(0));
    let line = get(get(part, ANIMATIONS), 0) + 8 * TIMELINE[0];
    list::step_begin(1, u64::MAX);
    quiet::set(false, own);
    assert_eq!((part::still(at), quiet::passes(at)), (false, (false, false)));
    quiet::set(true, own);
    assert_eq!((part::still(at), quiet::passes(at)), (true, (true, false)));
    set(line, TIMELINE[1], 4);
    assert!(part::still(at)); // nobody has said so
    doors::turned(part, || 0);
    assert_eq!((part::still(at), quiet::passes(at)), (false, (false, false)));
    // what is held against X4's state says that it was wrong
    set(line, TIMELINE[1], 0);
    list::step_begin(1, 1);
    assert!(!list::wrong() && part::still(at) && list::wrong());
    list::right_again();
    quiet::forget();
}

/// A class with a speed of its own keeps it, one with arms is X4's close to a player; neither is ever at rest.
#[test]
fn speed_and_arms_stay() {
    extern "C" fn fast(_part: usize, time: f64) -> f32 {
        2.0 * time as f32
    }
    let _alone = ALONE.lock();
    let own = one as *const () as usize;
    quiet::set(true, own);
    list::step_begin(1, u64::MAX);
    let part = |arms: usize, speed: usize| {
        let (part, table) = (kept([0; WORDS]), vec![0usize; 1100].leak().as_ptr() as usize);
        for slot in 0..1100 {
            set(table, slot, get(world().0[0], slot));
        }
        set(table, SLOTS[3], arms);
        set(table, SLOTS[4], speed);
        set(part, 0, table);
        set(part, ANIMATIONS, animated(0));
        set(get(part, ANIMATIONS), 0x48 / 8, 1);
        part
    };
    let quick = Address::new(part(NO.as_ptr() as usize, fast as *const () as usize));
    assert_eq!((part::still(quick), quiet::passes(quick)), (false, (true, true)));
    quiet::rate(quick, 3.0);
    assert_eq!(Address::new(get(quick.value(), ANIMATIONS) + 0x78).load_plain::<f32>(), 6.0);
    let armed = Address::new(part(NOTHING.as_ptr() as usize, own));
    for (near, passes) in [(8, true), (9, false)] {
        armed.offset(0x1ec).store_plain::<i32>(near);
        assert_eq!((part::still(armed), quiet::passes(armed)), (false, (passes, false)));
    }
    quiet::forget();
}

/// What a controller's update has given something to start is looked through right behind it, in X4's order: the
/// timelines, the pictures' sets that have something, the lights' sets that have something, their second row first.
#[test]
fn what_begins_in_the_update_is_looked_through() {
    std::thread_local!(static LOOKED: RefCell<Vec<(usize, f64)>> = const { RefCell::new(Vec::new()) });
    extern "C" fn line(at: usize, time: f64) {
        LOOKED.with_borrow_mut(|log| log.push((at, time)));
    }
    extern "C" fn entry(at: usize, time: f64) {
        LOOKED.with_borrow_mut(|log| log.push((at + 1, time)));
    }
    let _alone = ALONE.lock();
    quiet::looks_are([line, entry]);
    list::step_begin(1, u64::MAX);
    let row = |entries: usize, words: usize| {
        let at = vec![0usize; entries * words].leak().as_ptr() as usize;
        [at, at + 8 * entries * words]
    };
    let put = |at: usize, [first, end]: [usize; 2]| {
        set(at, 0, first);
        set(at, 1, end);
    };
    let (part, block) = (kept([0; WORDS]), animated(4));
    set(part, 0, world().0[0]);
    let (pictures, lights, entries, second, first) =
        (row(2, 4), row(1, 8), row(2, 5), row(1, 18), row(1, 18));
    put(block + 0x18, pictures);
    put(block + 0x30, lights);
    put(pictures[0], row(1, 5)); // the first set has nothing: X4 passes it over
    put(pictures[0] + 0x20, entries);
    set(pictures[0] + 0x20, 3, 4);
    put(lights[0], first);
    put(lights[0] + 0x18, second);
    set(lights[0], 6, 4);
    let lines = get(block, 0);
    let right = [lines, lines + 0x90, lines + 0x120, entries[0] + 1, entries[0] + 0x29, second[0], first[0]];
    for on in [false, true] {
        quiet::set(on, one as *const () as usize);
        set(part, ANIMATIONS, 0);
        assert!(!quiet::behind(Address::new(part), 2.5) && LOOKED.take().is_empty());
        doors::made(part, || {
            set(part, ANIMATIONS, block);
            0
        });
        assert!(!quiet::behind(Address::new(part), 2.5));
        assert_eq!(LOOKED.take(), right.map(|at| (at, 2.5)));
    }
    quiet::forget();
}

/// Where a part hangs keeps its five numbers in two words.
#[test]
fn a_place_is_kept_whole() {
    for (on, side, index) in [(u32::MAX, 0, 0), (7, 1, u32::MAX), (0, 1, 12)] {
        let place = part::Place { on, side, bucket: 0x7fff_fff0, buckets: u32::MAX, index };
        assert_eq!(part::Place::unpacked(place.packed()), place);
    }
}

/// Unset, 0 and anything unknown are off.
#[test]
fn the_switch() {
    assert_eq!([mode_of(b""), mode_of(b"0"), mode_of(b"1"), mode_of(b"2"), mode_of(b"11")], [0, 0, 1, 2, 0]);
}
