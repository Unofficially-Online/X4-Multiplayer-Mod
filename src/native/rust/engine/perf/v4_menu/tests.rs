//! The walk and its sleepers on a small tree of our own.
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering};

use x4::Address;

use super::element::{Element, flag};
use super::walk::{self, Met, Way};
use super::{CHECK, ON, asleep, parse, stands};

/// The elements of the tree: 0 the first one; below it the components 1 and 5; in 1 the element 2 and in that the
/// component 3 with the element 4; in 5 the element 6.
const COUNT: usize = 7;
/// Above, beside, below (`COUNT`: none), and whether it is a component.
const SHAPE: [(usize, usize, usize, bool); COUNT] = [
    (COUNT, COUNT, 1, true),
    (0, 5, 2, true),
    (1, COUNT, 3, false),
    (2, COUNT, 4, true),
    (3, COUNT, COUNT, false),
    (0, COUNT, 6, true),
    (5, COUNT, COUNT, false),
];
/// A node's bytes: on, placed, kind, what is worked out anew.
const NODE: [usize; 4] = [0x10, 0x11, 0x12, 0x15b];

/// The table of sleepers is one for the whole program: one test at a time.
struct Alone;
/// Somebody has it.
static TAKEN: AtomicBool = AtomicBool::new(false);
impl Alone {
    /// Wait for the table, empty.
    fn wait() -> Self {
        while TAKEN.swap(true, Ordering::Acquire) {
            core::hint::spin_loop();
        }
        asleep::forget();
        Self
    }
}
impl Drop for Alone {
    fn drop(&mut self) {
        asleep::forget();
        TAKEN.store(false, Ordering::Release);
    }
}

/// The tree, and what was asked of X4.
struct Tree {
    /// The elements' bytes.
    elements: [[u64; 16]; COUNT],
    /// Their nodes'.
    nodes: [[u64; 48]; COUNT],
    /// Where every element and its node stands (`link`).
    places: [[usize; 2]; COUNT],
    /// The component's time runs.
    runs: [Cell<bool>; COUNT],
    /// Elements in the list of those that are on, of those that came on; components sent to their first slide.
    lists: [Cell<u32>; 3],
}

impl Tree {
    /// All of it switched on by its slides, nothing walked yet.
    fn new() -> Self {
        Self {
            elements: [[0; 16]; COUNT],
            nodes: [[0; 48]; COUNT],
            places: [[0; 2]; COUNT],
            runs: [const { Cell::new(false) }; COUNT],
            lists: [const { Cell::new(0) }; 3],
        }
    }

    /// The words that hold addresses, once the tree stands still.
    fn link(&mut self) {
        for n in 0..COUNT {
            self.places[n] = [self.elements[n].as_mut_ptr() as usize, self.nodes[n].as_mut_ptr() as usize];
        }
        for (n, (above, beside, below, component)) in SHAPE.into_iter().enumerate() {
            let of = |m: usize| self.places.get(m).map_or(0, |place| place[0]);
            let [element, node] = self.places[n].map(Address::new);
            for (word, value) in [node.value(), of(above), of(beside), of(below)].into_iter().enumerate() {
                element.offset(8 + 8 * word).store_plain(value);
            }
            node.offset(NODE[0]).store_plain(0x0101_u16); // on, and with a place
            self.at(n).set_flags(flag::WANTED | if component { flag::COMPONENT } else { 0 });
        }
    }

    /// Element `n`.
    fn at(&self, n: usize) -> Element {
        Element(Address::new(self.places[n][0]))
    }

    /// Byte `which` (of `NODE`) of node `n`.
    fn node(&self, n: usize, which: usize) -> Address {
        Address::new(self.places[n][1]).offset(NODE[which])
    }

    /// X4's next step begins: the changed ones are forgotten, the lists empty.
    fn next(&self) {
        for n in 0..COUNT {
            self.at(n).set_flags(self.at(n).flags() & !flag::CHANGED);
        }
        self.lists.iter().for_each(|list| list.set(0));
    }

    /// A step's walk.
    fn walk(&self, step: u64, mode: u32) -> Met {
        self.next();
        walk::walk(self, self.at(0), Way { now: 500, step, leave: mode == ON, hide: mode == ON })
    }

    /// The first step from `from` on in which no sleeper has its turn.
    fn still(&self, from: u64) -> u64 {
        let due = |step: u64| (0..COUNT).any(|n| asleep::sleeper(self.at(n), step).is_some_and(|s| s.due));
        (from..from + 64).find(|step| !due(*step)).unwrap_or(from)
    }

    /// The components that sleep.
    fn sleepers(&self) -> [bool; 3] {
        [1, 3, 5].map(|n| asleep::sleeper(self.at(n), 0).is_some())
    }
}

impl walk::X4 for Tree {
    fn on(&self, element: Element) {
        element.set_flags(element.flags() | flag::ON | flag::CHANGED);
    }
    fn off(&self, element: Element) {
        element.set_flags(element.flags() & !flag::ON | flag::CHANGED);
        let mut below = element.below();
        while !below.is_none() {
            if below.is(flag::ON) {
                self.off(below);
            }
            below = below.beside();
        }
    }
    fn met(&self, _: Element) {
        self.lists[0].set(self.lists[0].get() + 1);
    }
    fn came(&self, _: Element) {
        self.lists[1].set(self.lists[1].get() + 1);
    }
    fn first_slide(&self, _: Element) {
        self.lists[2].set(self.lists[2].get() + 1);
    }
    fn time(&self, _: Element, now: i32) -> i32 {
        now
    }
    fn stands(&self, component: Element, _: i32) -> bool {
        (0..COUNT).find(|n| self.at(*n) == component).is_some_and(|n| !self.runs[n].get())
    }
    fn names(&self) -> [u32; 2] {
        [7, 9]
    }
}

/// The first walk brings everything on, the second finds nothing new, the third leaves both components out and still
/// counts what is on in them.
#[test]
fn what_stands_still_is_left_out() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    let first = tree.walk(0, ON);
    assert_eq!((first.visited, first.on, first.awake), (7, 7, [3, 0, 0, 0, 0, 0]));
    assert_eq!(tree.lists.each_ref().map(Cell::get), [7, 7, 4]);
    assert_eq!(tree.sleepers(), [false; 3]);
    let second = tree.walk(1, ON);
    assert_eq!((second.visited, second.left, second.awake), (7, 0, [0; 6]));
    assert_eq!(tree.lists.each_ref().map(Cell::get), [7, 0, 0]);
    assert_eq!(tree.sleepers(), [true; 3]);
    let third = tree.walk(tree.still(2), ON);
    assert_eq!((third.visited, third.left, third.on, third.untold), (1, 2, 7, 0));
    assert_eq!(tree.lists[0].get(), 1);
}

/// A change deep in one component wakes the components around it, not the one beside; they are walked, and sleep again.
#[test]
fn a_change_wakes_the_components_around_it() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    tree.walk(0, ON);
    tree.walk(1, ON);
    assert_eq!(asleep::wake_above(tree.at(4), tree.at(0), 100), 2);
    assert_eq!((tree.sleepers(), asleep::sleepers()), ([false, false, true], 1));
    let walked = tree.walk(100, ON); // a moment ago: awake still
    assert_eq!((walked.awake, tree.sleepers()), ([0, 0, 0, 0, 0, 2], [false, false, true]));
    let walked = tree.walk(tree.still(104), ON);
    assert_eq!((walked.visited, walked.left, walked.on), (5, 1, 7));
    assert_eq!(tree.sleepers(), [true; 3]);
    walk::wake_all(tree.at(0), 200);
    assert_eq!((tree.sleepers(), asleep::sleepers()), ([false; 3], 0));
}

/// A time that runs, a script and a start of its own keep a component awake; a time and a script also those around it.
#[test]
fn what_can_change_by_itself_stays_awake() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    tree.walk(0, ON);
    tree.runs[3].set(true);
    let walked = tree.walk(1, ON);
    assert_eq!((walked.awake, tree.sleepers()), ([0, 0, 2, 0, 0, 0], [false, false, true]));
    tree.runs[3].set(false);
    tree.at(2).set_flags(tree.at(2).flags() | flag::SCRIPT);
    let walked = tree.walk(tree.still(2), ON);
    assert_eq!((walked.awake, tree.sleepers()), ([0, 1, 0, 0, 0, 0], [false, true, true]));
    tree.at(2).set_flags(tree.at(2).flags() & !flag::SCRIPT);
    tree.at(1).set_flags(tree.at(1).flags() | flag::LIMITS);
    let walked = tree.walk(tree.still(2), ON);
    assert_eq!((walked.awake, tree.sleepers()), ([0, 0, 0, 1, 0, 0], [false, true, true]));
}

/// The scene leaves out a sleeper of which nothing is drawn; awake, its node is walked and worked out anew.
#[test]
fn a_sleeper_that_is_not_drawn_leaves_the_scene() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    tree.node(6, 2).store_plain(4_u8); // drawn: component 5 stays in the scene
    tree.walk(0, ON);
    tree.walk(1, ON);
    let on = |n: usize| tree.node(n, 0).load_plain::<u8>();
    assert_eq!([1, 3, 5].map(on), [0, 0, 1]);
    asleep::wake_above(tree.at(2), tree.at(0), 2);
    assert_eq!([1, 3, 5].map(on), [1, 0, 1]);
    assert_eq!([1, 3].map(|n| tree.node(n, 3).load_plain::<u8>()), [5, 0]);
    walk::wake_all(tree.at(0), 3);
    assert_eq!([1, 3, 5].map(on), [1, 1, 1]);
}

/// A sleeper's own time goes on with the one above: its place may be moved by that one's slide. Below it time stands.
#[test]
fn the_time_of_a_sleeper_goes_on() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    tree.walk(0, ON);
    tree.walk(1, ON);
    let way = Way { now: 700, step: tree.still(2), leave: true, hide: true };
    assert_eq!(walk::walk(&tree, tree.at(0), way).left, 2);
    assert_eq!([1, 2, 5, 6].map(|n| tree.at(n).time()), [700, 500, 700, 500]);
}

/// An element goes off without a word: seen and counted within one round, and at once by the checking walk.
#[test]
fn a_change_without_a_word_is_found() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    tree.walk(0, ON);
    tree.walk(1, ON);
    let hide = |on: bool| {
        let flags = tree.at(4).flags() & !flag::WANTED;
        tree.at(4).set_flags(flags | if on { flag::WANTED } else { 0 });
    };
    hide(false);
    let untold: u32 = (2..66).map(|step| tree.walk(step, ON).untold).sum();
    assert!(untold > 0 && !tree.at(4).is(flag::ON));
    tree.walk(70, CHECK);
    tree.walk(71, CHECK);
    assert_eq!(tree.sleepers(), [true; 3]);
    hide(true);
    let checked = tree.walk(72, CHECK);
    assert_eq!((checked.visited, checked.left, checked.untold), (7, 0, 2));
    assert!(tree.at(4).is(flag::ON));
}

/// An element with a start at 400 and an end at 600, as X4 takes them: on at 400 and at 600, off before and after; and
/// off for good after its end, until the time goes back.
#[test]
fn start_and_end() {
    let _alone = Alone::wait();
    let mut tree = Tree::new();
    tree.link();
    let element = tree.at(6);
    element.set_flags(flag::WANTED | flag::LIMITS | flag::START);
    for (n, word) in [7_u64, 400, 8, 1, 9, 600].into_iter().enumerate() {
        element.0.offset(0x30 + 8 * n).store_plain(word);
    }
    element.0.offset(0x2f).store_plain(3_u8);
    assert_eq!([7, 8, 9, 10].map(|name| element.value(name)), [Some(400), Some(1), Some(600), None]);
    let on = |now: i32| {
        walk::walk(&tree, tree.at(0), Way { now, step: 0, leave: false, hide: false });
        element.is(flag::ON)
    };
    assert_eq!([399, 400, 600, 601, 602, 500, 399].map(on), [false, true, true, false, false, true, false]);
}

/// X4's time of a component that begins no more and does not stand (0x1399550, in our words).
fn x4_time(play: u8, length: i32, offset: i32, now: i32) -> i32 {
    let (plays, run) = (i32::from(play & 3), offset + now);
    let time = if plays == 0 { run } else { run.min(plays * length) };
    match (play & 4 != 0, time / length % 2) {
        (true, 1) => length - time % length,
        (false, _) if plays != 0 && time == plays * length => length,
        _ => time % length,
    }
}

/// A play is at its end for good only when it is a number of plays that goes on by itself.
#[test]
fn the_end_of_a_play() {
    assert!(stands(1, 10_000, -500, 10_500) && !stands(1, 10_000, -500, 10_499));
    assert!(stands(2, 100, 0, 200) && !stands(2, 100, 0, 199));
    for play in [0, 4, 1 | 8, 1 | 0x20] {
        assert!(!stands(play, 100, 0, 1000), "{play}");
    }
    assert!(!stands(1, 0, 0, 1000));
}

/// The menus' slides play once with the bit for there and back: 339 of the 353 in X4's file. The first real game
/// (24 Dec) had all 7,700 components awake for it.
#[test]
fn what_stands_keeps_its_time_in_x4() {
    assert!(stands(1 | 4, 10_000, -500, 10_500) && !stands(1 | 4, 10_000, -500, 10_499));
    for play in [1, 2, 3, 1 | 4, 2 | 4, 3 | 4] {
        let first = (0..1000).find(|now| stands(play, 100, -7, *now)).expect("it ends");
        assert_eq!(first, 7 + 100 * i32::from(play & 3), "{play}");
        let time = x4_time(play, 100, -7, first);
        assert!(
            (first..first + 1000)
                .all(|now| stands(play, 100, -7, now) && x4_time(play, 100, -7, now) == time)
        );
        assert!((first - 99..first).any(|now| x4_time(play, 100, -7, now) != time));
    }
}

/// One digit, 1 or 2.
#[test]
fn the_switch() {
    assert_eq!((parse(0, 0), parse(1, b'0'), parse(1, b'3'), parse(2, b'2')), (0, 0, 0, 0));
    assert_eq!((parse(1, b'1'), parse(1, b'2')), (CHECK, ON));
}

/// A panel known by its word is known without its name; a new one at its place, with another text, is read again.
#[test]
fn a_panel_is_known_with_its_text() {
    let (panel, path) = (0x1_4000_1230, 0x1_5000_4560);
    assert_eq!(super::word_of(panel, path), super::word_of(panel, path));
    assert_ne!(super::word_of(panel, path), super::word_of(panel, path + 0x20));
    assert_ne!(super::word_of(panel, path), super::word_of(panel + 0x40, path));
}
