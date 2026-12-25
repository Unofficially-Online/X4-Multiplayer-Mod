//! The camera's view blocks, one owner a thread. X4's `Camera::vfunc4` answers "how does this camera see the space of
//! that component" from a tree inside the camera and, for a component asked the first time in a step, puts a node in it,
//! without a lock. Beside the walk of the player's camera the UI helper asks the same camera (a gun's aim dot): two
//! nodes put in at once pointed at each other and the walk looked for ever (step 988 of the guns' game ft7).
//!
//! The rule: X4's tree belongs to the MoveWorker. A question of the UI helper about the player's camera is answered from
//! the helper's own blocks, made by X4's own function, which writes nothing but the block it is given; they live for
//! one UI move. The other cameras (map, monitors) are the UI's alone while it runs and keep X4's way.
//!
//! What proves it: after every walk with a UI move beside it X4's tree is counted (`pcv_trees`, `pcv_broken`), and
//! `X4MP_TEST_VIEW_OVERLAP` makes both threads ask for the same missing component at the same moment: `1` as it was,
//! both in X4's tree, which must break it; `2` with the helper's own blocks, which must not.
use core::hint::spin_loop;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::hook::Code;
use x4::{Address, Row, gate, image, os, patch};

use super::super::switches;
use super::cameras;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// Camera::vfunc4: camera, component; the block.
type Ask = extern "C" fn(usize, usize) -> usize;
/// What makes a block: camera, block, component, a matrix; the block.
type Make = extern "C" fn(usize, usize, usize, *const [f32; 16]) -> usize;

/// Slot 4 in the tables of the two camera classes that have X4's plain function.
const ENTRIES: [u32; 2] = [0x2bae0d8, 0x2bae1c0];
/// Camera::vfunc4.
const ASK: u32 = 0x983e40;
/// Its maker.
const MAKE: u32 = 0x983a00;
/// The matrix X4's function hands to the maker.
static IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// A block's size in words.
const WORDS: usize = 0xd10 / 8;
/// Components one UI move asks about; more take the oldest one's place (`pcv_full`, must be 0).
const SLOTS: usize = 64;

/// The tree's head in a camera: parent-less node whose `left` slot is the root.
const HEAD: usize = 0x8e0;
/// Its root.
const ROOT: usize = 0x8e8;
/// Its number of nodes.
const COUNT: usize = 0x908;
/// A node's parent, children and key.
const NODE: [usize; 4] = [0, 0x8, 0x10, 0x20];
/// More nodes than a camera ever has in one step.
const MAX_NODES: usize = 4096;

/// A block as X4 lays it out.
#[repr(C, align(64))]
struct Block([AtomicU64; WORDS]);

/// A block and whose it is.
struct Slot {
    /// The component.
    key: AtomicUsize,
    /// The camera.
    camera: AtomicUsize,
    /// What X4 made.
    block: Block,
}

/// One thread's blocks.
struct Store {
    /// Blocks made since the last `clear`.
    made: AtomicUsize,
    /// Where they are.
    slots: [Slot; SLOTS],
}

impl Store {
    /// Empty.
    const fn new() -> Self {
        Self {
            made: AtomicUsize::new(0),
            slots: [const {
                Slot {
                    key: AtomicUsize::new(0),
                    camera: AtomicUsize::new(0),
                    block: Block([const { AtomicU64::new(0) }; WORDS]),
                }
            }; SLOTS],
        }
    }

    /// Forget all of them (their owner, or while it stands still).
    fn clear(&self) {
        self.made.store(0, Relaxed);
    }

    /// The block of `key` for `camera`, made by `make` the first time; whether it was made.
    fn block(&self, camera: usize, key: usize, make: impl FnOnce(usize)) -> (usize, bool) {
        let made = self.made.load(Relaxed);
        let known = self.slots[..made.min(SLOTS)]
            .iter()
            .find(|slot| slot.key.load(Relaxed) == key && slot.camera.load(Relaxed) == camera);
        if let Some(slot) = known {
            return (slot.block.0.as_ptr() as usize, false);
        }
        if made >= SLOTS {
            FULL.fetch_add(1, Relaxed);
        }
        let slot = &self.slots[made % SLOTS];
        slot.camera.store(0, Relaxed); // not found while X4 fills it
        self.made.store(made + 1, Relaxed);
        let at = slot.block.0.as_ptr() as usize;
        make(at);
        slot.key.store(key, Relaxed);
        slot.camera.store(camera, Relaxed);
        (at, true)
    }
}

/// The UI helper's blocks.
static HELPER: Store = Store::new();
/// The MoveWorker's for the rest of a step whose tree the test has broken.
static SPARE: Store = Store::new();

/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The MoveWorker is inside X4's function while a UI move is out.
static INSIDE: AtomicBool = AtomicBool::new(false);

/// Questions answered from the helper's blocks.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Blocks made for it.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Of them, made while the MoveWorker was inside X4's function: each one would have met it in the tree.
static MET: AtomicU64 = AtomicU64::new(0);
/// Blocks that took another's place.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Questions about the player's camera from a third thread while the walk runs.
static STRAY: AtomicU64 = AtomicU64::new(0);
/// The picture window's helper while it draws the player's camera, or 0.
static WINDOW: AtomicU32 = AtomicU32::new(0);
/// Questions about that camera from another thread meanwhile: the base's own way, without this station.
static BASE_STRAY: AtomicU64 = AtomicU64::new(0);
/// Trees counted after a walk with a UI move beside it.
static TREES: AtomicU64 = AtomicU64::new(0);
/// Of them (and of the test's), broken ones.
static BROKEN: AtomicU64 = AtomicU64::new(0);
/// The first broken one's step.
static BROKEN_AT: AtomicU64 = AtomicU64::new(0);

/// Our function.
fn ours() -> Address {
    Code::of::<Ask>(ask).address()
}

/// Frame thread, before a UI move leaves it: both table entries ours (tried once a game), or the move stays.
pub(crate) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        STATE.store(if take() { 1 } else { 2 }, Relaxed);
    }
    STATE.load(Relaxed) == 1
}

/// Both entries, or neither.
fn take() -> bool {
    if !(ENTRIES.into_iter().all(image::mapped) && image::mapped(ASK) && image::mapped(MAKE)) {
        return false;
    }
    let [first, second] = ENTRIES.map(image::address);
    let x4 = image::address(ASK);
    if !patch::swap_entry(first, x4, ours()) {
        return false;
    }
    let both = patch::swap_entry(second, x4, ours());
    if !both {
        patch::swap_entry(first, ours(), x4);
    }
    both
}

/// X4's entries back; false when one is not ours any more.
pub(super) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1
        || ENTRIES
            .into_iter()
            .fold(true, |ok, at| patch::swap_entry(image::address(at), ours(), image::address(ASK)) && ok)
}

/// The UI helper has changed the camera: its blocks are old.
pub(super) fn fresh() {
    HELPER.clear();
}

/// The UI helper begins a UI move, in the step's own context.
pub(crate) fn begin() {
    fresh();
    overlap::helper();
}

/// `draw` is the picture window's helper drawing the player's camera, with the MoveWorker in the slots before it.
pub(super) fn window<R>(draw: impl FnOnce() -> R) -> R {
    WINDOW.store(os::thread_id(), Relaxed);
    let drawn = draw();
    WINDOW.store(0, Relaxed);
    drawn
}

/// X4's own function.
fn x4_ask(camera: usize, key: usize) -> usize {
    image::address(ASK).as_c_fn::<Ask>().map_or(0, |ask| ask(camera, key))
}

/// X4's maker into `block`.
fn make(camera: usize, block: usize, key: usize) {
    if let Some(make) = image::address(MAKE).as_c_fn::<Make>() {
        make(camera, block, key, &raw const IDENTITY);
    }
}

/// Every question about a camera.
extern "C" fn ask(camera: usize, key: usize) -> usize {
    if ui_thread::on_helper() {
        return if overlap::old_way() || !cameras::is_players(Address::new(camera)) {
            x4_ask(camera, key)
        } else {
            helpers(camera, key)
        };
    }
    if !cameras::walking() {
        let window = WINDOW.load(Relaxed);
        if window != 0 && window != os::thread_id() && cameras::is_players(Address::new(camera)) {
            BASE_STRAY.fetch_add(1, Relaxed);
        }
        return x4_ask(camera, key);
    }
    if !ui_thread::on_move_thread() {
        STRAY.fetch_add(u64::from(cameras::is_players(Address::new(camera))), Relaxed);
        return x4_ask(camera, key);
    }
    if overlap::on() && cameras::is_players(Address::new(camera)) {
        return overlap::walks(camera, key);
    }
    inside(camera, key)
}

/// The MoveWorker's question, seen by the helper's `MET`.
fn inside(camera: usize, key: usize) -> usize {
    INSIDE.store(true, Release);
    let block = x4_ask(camera, key);
    INSIDE.store(false, Release);
    block
}

/// The helper's question about the player's camera.
fn helpers(camera: usize, key: usize) -> usize {
    let mut met = false;
    let (block, made) = HELPER.block(camera, key, |block| {
        met = INSIDE.load(Acquire);
        make(camera, block, key);
        met |= INSIDE.load(Acquire);
    });
    OWN.fetch_add(1, Relaxed);
    MADE.fetch_add(u64::from(made), Relaxed);
    MET.fetch_add(u64::from(met), Relaxed);
    block
}

/// `camera`'s tree is whole: every node hangs on its parent, the keys rise, their number is X4's.
fn whole(camera: Address) -> bool {
    let word = |at: Address| at.load_plain::<usize>();
    let head = camera.offset(HEAD).value();
    let [parent, left, right, key] = NODE;
    let (mut seen, mut last) = (0, None);
    // In order, by the parent links (no memory of our own; a loop ends at the bound).
    let (mut at, mut from) = (word(camera.offset(ROOT)), head);
    if at == 0 {
        return word(camera.offset(COUNT)) == 0;
    }
    for _ in 0..MAX_NODES {
        let node = Address::new(at);
        let (up, low, high) = (word(node.offset(parent)), word(node.offset(left)), word(node.offset(right)));
        let down = from == up;
        if down && low != 0 {
            (at, from) = (low, at);
            continue;
        }
        if !down && from != low && from != high {
            return false;
        }
        if down || from == low {
            let this = word(node.offset(key));
            if last.is_some_and(|last| last >= this) {
                return false;
            }
            last = Some(this);
            seen += 1;
            if high != 0 {
                (at, from) = (high, at);
                continue;
            }
        }
        if up == head {
            return seen == word(camera.offset(COUNT));
        }
        (at, from) = (up, at);
    }
    false
}

/// `key` has a node in `camera`'s tree (which is whole).
fn has(camera: Address, key: usize) -> bool {
    let mut at = camera.offset(ROOT).load_plain::<usize>();
    for _ in 0..MAX_NODES {
        if at == 0 {
            return false;
        }
        let node = Address::new(at);
        let this = node.offset(NODE[3]).load_plain::<usize>();
        if this == key {
            return true;
        }
        at = node.offset(if this < key { NODE[2] } else { NODE[1] }).load_plain::<usize>();
    }
    false
}

/// Count a broken tree.
fn broken() {
    if BROKEN.fetch_add(1, Relaxed) == 0 {
        BROKEN_AT.store(gate::tick(), Relaxed);
    }
}

/// The walk has ended and the helper has been waited for (MoveWorker): X4's tree.
pub(super) fn walked(camera: Address) {
    if overlap::spoiled() {
        return; // counted when it happened
    }
    TREES.fetch_add(1, Relaxed);
    if !whole(camera) {
        broken();
    }
}

/// The forced overlap (a test's switch, 0 by default).
mod overlap {
    use super::*;

    /// Not read yet.
    const UNREAD: u32 = u32::MAX;
    /// As it was: both threads in X4's tree.
    const OLD: u32 = 1;
    /// With the helper's own blocks.
    const CURED: u32 = 2;
    /// Meetings in one step.
    const MEETINGS: u32 = 4;
    /// How long one thread waits for the other, nanoseconds; then the step goes on without a meeting.
    const PATIENCE_NS: u64 = 3_000_000;

    /// The switch's value.
    static MODE: AtomicU32 = AtomicU32::new(UNREAD);
    /// The helper is at the meeting place.
    static THERE: AtomicBool = AtomicBool::new(false);
    /// The number of the last component offered, taken, and done with by the helper.
    static OFFERED: AtomicU64 = AtomicU64::new(0);
    /// See `OFFERED`.
    static TAKEN: AtomicU64 = AtomicU64::new(0);
    /// See `OFFERED`.
    static DONE: AtomicU64 = AtomicU64::new(0);
    /// The number both threads may start with.
    static START: AtomicU64 = AtomicU64::new(0);
    /// The step whose walk has waited for the helper to come.
    static FIRST: AtomicU64 = AtomicU64::new(0);
    /// What is offered: camera and component.
    static WHAT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
    /// The step whose tree is broken.
    static SPOILED: AtomicU64 = AtomicU64::new(0);
    /// Both threads asked for the same missing component at once.
    static MEETS: AtomicU64 = AtomicU64::new(0);

    /// The switch, read once.
    fn mode() -> u32 {
        let known = MODE.load(Relaxed);
        if known != UNREAD {
            return known;
        }
        let mut text = [0; 4];
        let length = switches::setting(c"X4MP_TEST_VIEW_OVERLAP", &mut text);
        let read = match (length, text[0]) {
            (1, b'1') => OLD,
            (1, b'2') => CURED,
            _ => 0,
        };
        MODE.store(read, Relaxed);
        read
    }

    /// The test runs.
    pub(super) fn on() -> bool {
        mode() != 0
    }

    /// The helper asks X4's tree, as before the cure.
    pub(super) fn old_way() -> bool {
        mode() == OLD
    }

    /// This step's tree is broken: nobody asks it any more (X4 empties it before the next step).
    pub(super) fn spoiled() -> bool {
        on() && SPOILED.load(Relaxed) == gate::tick()
    }

    /// Wait for `done`; false: patience ended.
    fn until(done: impl Fn() -> bool) -> bool {
        let start = os::now_ns();
        while !done() {
            if os::now_ns().saturating_sub(start) > PATIENCE_NS {
                return false;
            }
            spin_loop();
        }
        true
    }

    /// The walk's question about the player's camera.
    pub(super) fn walks(camera: usize, key: usize) -> usize {
        let at = Address::new(camera);
        if spoiled() {
            return SPARE.block(camera, key, |block| make(camera, block, key)).0;
        }
        if has(at, key) {
            return x4_ask(camera, key);
        }
        // The helper wakes later than the walk's first question: that one waits for it.
        if !THERE.load(Acquire) && FIRST.swap(gate::tick(), Relaxed) != gate::tick() {
            until(|| THERE.load(Acquire));
        }
        if !THERE.load(Acquire) {
            return x4_ask(camera, key);
        }
        WHAT[0].store(camera, Relaxed);
        WHAT[1].store(key, Relaxed);
        let number = OFFERED.load(Relaxed) + 1;
        OFFERED.store(number, Release);
        if !until(|| TAKEN.load(Acquire) == number || !THERE.load(Acquire)) || TAKEN.load(Acquire) != number {
            return x4_ask(camera, key);
        }
        START.store(number, Release);
        // The helper hears of it a little later: this thread waits 0 to 15 turns, another number each time.
        for _ in 0..number % 16 {
            spin_loop();
        }
        let block = x4_ask(camera, key);
        // No patience here: the helper is inside X4's function or done.
        while DONE.load(Acquire) != number {
            spin_loop();
        }
        MEETS.fetch_add(1, Relaxed);
        if !whole(at) {
            broken();
            SPOILED.store(gate::tick(), Relaxed);
            SPARE.clear();
        }
        block
    }

    /// The helper, before its UI move beside a walk: ask for what the walk is about to ask for.
    pub(super) fn helper() {
        if !on() || !cameras::walking() {
            return;
        }
        let mut last = OFFERED.load(Acquire);
        THERE.store(true, Release);
        for _ in 0..MEETINGS {
            if !until(|| OFFERED.load(Acquire) != last) {
                break;
            }
            last = OFFERED.load(Acquire);
            let (camera, key) = (WHAT[0].load(Relaxed), WHAT[1].load(Relaxed));
            TAKEN.store(last, Release);
            while START.load(Acquire) != last && cameras::walking() {
                spin_loop();
            }
            if START.load(Acquire) == last {
                ask(camera, key);
            }
            DONE.store(last, Release);
        }
        THERE.store(false, Release);
    }

    /// The test's fields.
    pub(super) fn fields(row: &mut Row<'_>) {
        if on() {
            row.uint("pcv_test", mode());
            row.u64("pcv_test_meets", MEETS.load(Relaxed));
        }
    }
}

/// The cure's fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("pcv_state", STATE.load(Relaxed));
    for (name, value) in [
        ("pcv_own", &OWN),
        ("pcv_made", &MADE),
        ("pcv_met", &MET),
        ("pcv_full", &FULL),
        ("pcv_stray", &STRAY),
        ("pcv_base_stray", &BASE_STRAY),
        ("pcv_trees", &TREES),
        ("pcv_broken", &BROKEN),
        ("pcv_broken_at", &BROKEN_AT),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    overlap::fields(row);
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec;
    use std::vec::Vec;

    use super::*;

    /// A camera's words from the tree's head on, and nodes.
    fn camera(root: usize, count: usize) -> Vec<usize> {
        let mut words = vec![0; COUNT / 8 + 1];
        words[ROOT / 8] = root;
        words[COUNT / 8] = count;
        words
    }

    /// Link three nodes: keys 10, 20, 30, 20 on top.
    fn three(nodes: &mut [[usize; 6]; 3], head: usize) {
        let at = nodes.each_ref().map(|node| node.as_ptr() as usize);
        nodes[0] = [at[1], 0, 0, 0, 10, 0];
        nodes[1] = [head, at[0], at[2], 0, 20, 0];
        nodes[2] = [at[1], 0, 0, 0, 30, 0];
    }

    #[test]
    fn a_whole_tree_and_broken_ones() {
        let mut nodes = [[0usize; 6]; 3];
        let mut words = camera(nodes[1].as_ptr() as usize, 3);
        let at = Address::new(words.as_ptr() as usize);
        three(&mut nodes, at.offset(HEAD).value());
        assert!(whole(at));
        assert!(has(at, 10) && has(at, 30) && !has(at, 25));
        words[COUNT / 8] = 4; // one was lost
        assert!(!whole(at));
        words[COUNT / 8] = 3;
        let first = nodes[0].as_ptr() as usize;
        nodes[2][1] = first; // two parents
        assert!(!whole(at));
        three(&mut nodes, at.offset(HEAD).value());
        nodes[0][1] = nodes[1].as_ptr() as usize; // a loop
        assert!(!whole(at));
        words[ROOT / 8] = 0;
        assert!(!whole(at));
        words[COUNT / 8] = 0;
        assert!(whole(at));
    }

    #[test]
    fn a_block_is_made_once() {
        static STORE: Store = Store::new();
        let (first, made) = STORE.block(1, 7, |_| ());
        assert!(made && first % 64 == 0);
        assert_eq!(STORE.block(1, 7, |_| panic!()), (first, false));
        assert!(STORE.block(2, 7, |_| ()).1 && STORE.block(1, 8, |_| ()).1);
        STORE.clear();
        assert_eq!(STORE.block(1, 7, |_| ()), (first, true));
    }
}
