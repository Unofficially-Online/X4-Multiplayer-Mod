//! The lists of one step: for each zone asked about, the boxes X4's own search gathers, and whose the first ones are.
//!
//! X4 fills a list itself: its search is asked for a place far outside, with a direction and for nobody, and leaves
//! its list with us. So the boxes and their order are X4's: first everything with a body of its own in the zone's
//! neighbours and in the zone, then what stands still, then the places kept for somebody. The numbers of the first
//! ones come from X4's own walk over the children. A list that holds a kept place is not used.
//!
//! A list ends with its step, and when the number of the zone's children has changed. What only moved or turned within
//! the step stays in it as it was. Only scripts make lists, and scripts run alike on every client: so do the lists.
use core::sync::atomic::AtomicU64;

use x4::{Address, Cell, Global};

use super::asked::Question;
use super::boxes::{BYTES, Block};
use super::sites::X4;
use super::{add, asked};

/// Lists of one step.
const MOST: usize = 64;
/// Numbers of all of them together.
const NUMBERS: usize = 16_384;
/// A component's number.
const NUMBER: usize = 0x8;
/// Its children: a block; 0: none.
const CHILDREN: usize = 0xa8;
/// How many a block holds.
const COUNT_OF: usize = 0x20;
/// A zone's connections to its neighbours.
const CONNECTIONS: usize = 0xc0;
/// A zone's boxes that never move: the list X4 made once, and the longer one some zones have, which X4 takes unless it
/// is asked for the shorter one.
pub(super) const STILL: [usize; 2] = [0x3a0, 0x3a8];
/// How many places are kept for somebody in a zone.
const KEPT: usize = 0x3d8;
/// The table's place for "is of this class or one below".
pub(super) const IS_A: usize = 0x11e0;
/// The table's place for "is of this very class".
const IS_EXACTLY: usize = 0x11e8;
/// The class of the zones whose own things X4 leaves out.
const LEFT_OUT: u32 = 0x33;
/// The kind of connection X4 looks for neighbours through.
const NEIGHBOURS: u32 = 6;
/// A ship.
const SHIP: u32 = 0x62;

/// What makes two questions ask for the same list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    /// The zone, its number, the time.
    zone: [u64; 3],
    /// How the boxes are made, and which of the still ones and kept places count.
    flags: [u8; 4],
}

/// One list.
#[derive(Clone, Copy)]
pub(super) struct List {
    /// What it was made for.
    key: Key,
    /// The zone's children then.
    children: u32,
    /// X4's vector: ours to give back; 0: none.
    vector: usize,
    /// The first boxes: things with a number, from `first` on in `NUMBER_OF`.
    pub(super) own: usize,
    /// The first number.
    first: usize,
    /// Questions about it are X4's.
    left: bool,
}

impl List {
    /// Nothing.
    const EMPTY: Self = Self {
        key: Key { zone: [0; 3], flags: [0; 4] },
        children: 0,
        vector: 0,
        own: 0,
        first: 0,
        left: true,
    };

    /// How many boxes.
    pub(super) fn boxes(&self) -> usize {
        length(self.vector)
    }

    /// Box `i`.
    pub(super) fn at(&self, i: usize) -> Block {
        Address::new(self.vector).load_plain::<Address>().offset(i * BYTES).load_plain()
    }
}

/// The step's lists.
static LISTS: Cell<[List; MOST]> = Cell::new([List::EMPTY; MOST]);
/// How many.
static USED: Cell<usize> = Cell::new(0);
/// The numbers of the things in them.
static NUMBER_OF: Cell<[u64; NUMBERS]> = Cell::new([0; NUMBERS]);
/// How many.
static NUMBERED: Cell<usize> = Cell::new(0);
/// The vector X4's walk fills; it keeps its room.
static WALKED: Global<[usize; 3]> = Global::new([0; 3]);
/// Where X4's walk over the neighbours stands.
static WALK: Global<[usize; 5]> = Global::new([0; 5]);
/// Where the ship goes at whose dock another one stands.
static DOCK: Global<[usize; 2]> = Global::new([0; 2]);
/// The place far outside, and a direction.
static FAR: Global<[f32; 4]> = Global::new([1e15, 1e15, 1e15, 0.0]);
/// Up.
static UP: Global<[f32; 4]> = Global::new([0.0, 1.0, 0.0, 0.0]);
/// Where X4 puts the answer nobody asked for.
static NOWHERE: Global<[f32; 4]> = Global::new([0.0; 4]);
/// What X4 is handed as "a list": none yet, and nothing to add.
static HANDED: Global<[usize; 2]> = Global::new([0; 2]);

/// Lists made, things and boxes in them, those with a kept place (or not as X4 made them), questions without room.
pub(super) static MADE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// `MADE`: lists.
const LISTS_MADE: usize = 0;
/// `MADE`: things.
const THINGS: usize = 1;
/// `MADE`: boxes.
const BOXES: usize = 2;
/// `MADE`: left to X4.
const HELD: usize = 3;
/// `MADE`: no room.
const FULL: usize = 4;

/// How many boxes the vector at `vector` holds (0: no vector).
fn length(vector: usize) -> usize {
    if vector == 0 {
        return 0;
    }
    let [first, end] = Address::new(vector).load_plain::<[usize; 2]>();
    end.wrapping_sub(first) / BYTES
}

/// A word of a component.
pub(super) fn word(component: usize, at: usize) -> usize {
    Address::new(component).offset(at).load_plain()
}

/// X4's answer at `place` of the component's table for `class`.
pub(super) fn is(component: usize, place: usize, class: u32) -> bool {
    let answers = Address::new(word(component, 0)).offset(place).load_plain::<Address>();
    answers.as_c_fn::<extern "C" fn(usize, u32) -> u8>().is_some_and(|ask| ask(component, class) != 0)
}

/// How many children the zone has now.
fn children(zone: usize) -> u32 {
    match word(zone, CHILDREN) {
        0 => 0,
        block => Address::new(block).offset(COUNT_OF).load_plain(),
    }
}

/// How many places are kept in the zone.
pub(super) fn kept(zone: usize) -> usize {
    word(zone, KEPT)
}

/// What `question` needs a list for.
fn key_of(question: &Question) -> Key {
    let flag = |at: usize| u8::from(question.flag(at));
    Key {
        zone: [question.zone as u64, word(question.zone, NUMBER) as u64, question.more[asked::TIME]],
        flags: [flag(asked::WIDER), flag(asked::JOINED), flag(asked::SHORTER), flag(asked::KEPT)],
    }
}

/// X4's list of what stands still in the zone: the longer one where there is one, unless the `shorter` is asked for; 0: none.
pub(super) fn still(zone: usize, shorter: bool) -> usize {
    match (shorter, word(zone, STILL[1])) {
        (false, longer) if longer != 0 => longer,
        _ => word(zone, STILL[0]),
    }
}

/// Every neighbour of the zone, in X4's order.
pub(super) fn neighbours(x4: &X4, zone: usize, mut each: impl FnMut(usize)) {
    let connections = word(zone, CONNECTIONS);
    if connections != 0 {
        let walk = WALK.as_ptr() as usize;
        (x4.first)(walk, connections, NEIGHBOURS, 1);
        while WALK.at(0) != 0 {
            let connection = word(WALK.at(1), 0x20);
            let neighbour = if connection == 0 { 0 } else { word(connection, 0x18) };
            if neighbour != 0 {
                each(neighbour);
            }
            (x4.next)(walk);
        }
    }
}

/// Thing `i` of the last `walk`.
pub(super) fn walked(i: usize) -> usize {
    Address::new(WALKED.at(0)).offset(i * size_of::<usize>()).load_plain()
}

/// The things X4 puts first, in its order, into `WALKED`; how many.
pub(super) fn walk(x4: &X4, zone: usize) -> usize {
    let [begin, _, room] = WALKED.get();
    WALKED.set([begin, begin, room]);
    let inside = |space: usize| {
        let block = word(space, CHILDREN);
        if !is(space, IS_EXACTLY, LEFT_OUT) && block != 0 {
            (x4.children)(block, WALKED.as_ptr() as usize, x4.filters[0], x4.filters[1], 0);
        }
    };
    neighbours(x4, zone, inside);
    inside(zone);
    let [begin, end, _] = WALKED.get();
    (end - begin) / size_of::<usize>()
}

/// A list's boxes back to X4.
fn give_back(x4: &X4, vector: usize) {
    if vector != 0 {
        (x4.empty)(vector);
        (x4.free)(vector);
    }
}

/// A new list for `question`, made by X4.
fn make(x4: &X4, question: &Question, key: Key) -> List {
    let mut list = List { key, children: children(question.zone), ..List::EMPTY };
    let own = walk(x4, question.zone);
    let first = NUMBERED.get();
    if first + own > NUMBERS {
        add(&MADE[FULL], 1);
        return list;
    }
    let begin = Address::new(WALKED.at(0));
    for i in 0..own {
        let thing = begin.offset(i * size_of::<usize>()).load_plain::<usize>();
        NUMBER_OF.set_at(first + i, word(thing, NUMBER) as u64);
    }
    HANDED.set([0; 2]);
    let mut nobody = Question {
        zone: question.zone,
        out: NOWHERE.as_ptr() as usize,
        listed: HANDED.as_ptr() as usize,
        from: FAR.as_ptr() as usize,
        more: question.more,
    };
    nobody.more[asked::ASKER] = 0;
    nobody.more[asked::OWN_PLACE] = 0;
    nobody.more[asked::DIRECTION] = UP.as_ptr() as u64;
    nobody.put(x4.search);
    list.vector = HANDED.at(0);
    let still = still(question.zone, key.flags[2] != 0);
    let boxes = list.boxes();
    add(&MADE[LISTS_MADE], 1);
    add(&MADE[THINGS], own as u64);
    add(&MADE[BOXES], boxes as u64);
    if list.vector == 0 || boxes != own + length(still) {
        add(&MADE[HELD], 1);
        give_back(x4, list.vector);
        list.vector = 0;
        return list;
    }
    NUMBERED.set(first + own);
    List { own, first, left: false, ..list }
}

/// The list for `question`, and whether it was made just now; `None`: this one is X4's.
pub(super) fn of(x4: &X4, question: &Question) -> Option<(List, bool)> {
    let key = key_of(question);
    let used = USED.get();
    let known = (0..used).find(|&i| LISTS.at(i).key == key);
    if let Some(i) = known {
        let list = LISTS.at(i);
        if list.children == children(question.zone) {
            return (!list.left).then_some((list, false));
        }
        give_back(x4, list.vector);
        LISTS.set_at(i, List::EMPTY);
    } else if used == MOST {
        add(&MADE[FULL], 1);
        return None;
    }
    let list = make(x4, question, key);
    let at = known.unwrap_or(used);
    LISTS.set_at(at, list);
    USED.set(used.max(at + 1));
    (!list.left).then_some((list, true))
}

/// The ship at whose dock the ship `asker` stands; 0: none, or it is no ship.
pub(super) fn dock_of(x4: &X4, asker: usize) -> usize {
    if is(asker, IS_A, SHIP) {
        Address::new((x4.docked)(asker, DOCK.as_ptr() as usize)).load_plain::<usize>()
    } else {
        0
    }
}

/// Where the asker's own box stands in `list`, and that of the ship at whose dock it is, as X4 looks for them.
pub(super) fn outsiders(x4: &X4, list: &List, asker: usize) -> [Option<usize>; 2] {
    if asker == 0 {
        return [None; 2];
    }
    let place = |thing: usize| {
        let number = word(thing, NUMBER) as u64;
        (0..list.own).find(|&i| NUMBER_OF.at(list.first + i) == number)
    };
    let dock = dock_of(x4, asker);
    let own = place(asker);
    [own, if dock == 0 { None } else { place(dock).filter(|&i| Some(i) != own) }]
}

/// The step's lists are over: their boxes back to X4.
pub(super) fn forget(x4: &X4) {
    for i in 0..USED.get() {
        give_back(x4, LISTS.at(i).vector);
        LISTS.set_at(i, List::EMPTY);
    }
    USED.set(0);
    NUMBERED.set(0);
}
