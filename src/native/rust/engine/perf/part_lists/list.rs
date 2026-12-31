//! By ship, station or part: the parts below it that X4's walk has to call, in X4's order.
//!
//! A list holds the topmost working parts: what hangs below one of them is that part's own business (it has a list of
//! its own when its Move comes to Positional's). A list is right until a part comes, goes or starts to work below its
//! owner; whoever does that marks it (`doors`), before and after X4's change. The mark is looked at behind every part
//! that was called: from there on the rest is walked as X4 does it, live, from the very place the list had come to.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
};

use x4::data::component;
use x4::{Address, Cell, Row, os};

use super::part::{self, Below, Place};

/// Owners that can have a list.
const OWNERS: usize = 1 << 15;
/// Places looked at for one of them.
const TRIES: usize = 16;
/// With more owners than this all lists are given up and made again.
const FULL: u32 = 1 << 14;
/// A list made anew less than this many steps ago and marked again is not made again yet: X4's walk goes on.
const CALM: u64 = 4;
/// The part is on the list's owner itself (`Place::on`).
const OWNER: u32 = u32::MAX;
/// Parts in parts in parts: what is deeper is left to X4's walk.
const DEEPEST: u32 = 24;
/// Of the lists that are used one in this many is held against the tree in each step.
pub(super) const SPOT: u64 = 1024;
/// The parents a change is passed on to.
const ABOVE: usize = 64;

/// A growing row of entries of `N` words.
struct Rows<const N: usize> {
    /// The first; 0: no room yet.
    at: Cell<usize>,
    /// Entries there is room for.
    room: Cell<usize>,
    /// Entries.
    used: Cell<usize>,
}

impl<const N: usize> Rows<N> {
    /// The bytes of one.
    const SIZE: usize = N * size_of::<u64>();

    /// None.
    const fn new() -> Self {
        Self { at: Cell::new(0), room: Cell::new(0), used: Cell::new(0) }
    }

    /// The entry at `i`.
    #[inline(always)]
    fn get(&self, i: usize) -> [u64; N] {
        Address::new(self.at.get()).offset(i * Self::SIZE).load_plain::<[u64; N]>()
    }

    /// One more; false: no memory.
    fn push(&self, row: [u64; N]) -> bool {
        let used = self.used.get();
        if used == self.room.get() {
            let room = (2 * used).max(16);
            let old = Address::new(self.at.get());
            let bytes = room * Self::SIZE;
            let new = if old.is_null() { os::heap_alloc(bytes) } else { os::heap_realloc(old, bytes) };
            let Some(new) = new else { return false };
            self.at.set(new.value());
            self.room.set(room);
        }
        Address::new(self.at.get()).offset(used * Self::SIZE).store_plain(row);
        self.used.set(used + 1);
        true
    }

    /// The memory back.
    fn free(&self) {
        let at = Address::new(self.at.get());
        for field in [&self.at, &self.room, &self.used] {
            field.set(0);
        }
        if !at.is_null() {
            os::heap_free(at);
        }
    }
}

/// One owner's list. Its thread alone writes it (the one that moves the owner); only `changed` is everybody's.
struct List {
    /// A part came, went or started to work since it was made.
    changed: AtomicU32,
    /// The owner's number: another object may stand where it stood.
    id: AtomicU64,
    /// The step in which it was made.
    made: Cell<u64>,
    /// The parts it leaves out.
    left: Cell<u64>,
    /// Walks along it, the parts they called and those they left out, all together.
    walks: [Cell<u64>; 3],
    /// The parts to call.
    parts: Rows<1>,
    /// Where each of them hangs.
    places: Rows<2>,
    /// The parts at rest above them: the part, where it hangs.
    nodes: Rows<3>,
}

impl List {
    /// None yet.
    const fn new() -> Self {
        Self {
            changed: AtomicU32::new(0),
            id: AtomicU64::new(0),
            made: Cell::new(0),
            left: Cell::new(0),
            walks: [const { Cell::new(0) }; 3],
            parts: Rows::new(),
            places: Rows::new(),
            nodes: Rows::new(),
        }
    }

    /// The parts below `part`, node `on`; false: no memory.
    fn below(&self, part: Address, on: u32, deep: u32) -> bool {
        (0..2).filter_map(|side| Below::of(part, side, on)).flatten().all(|(child, place)| {
            let at = place.packed();
            if deep == DEEPEST || !part::still(child) {
                return self.parts.push([child.value() as u64]) && self.places.push(at);
            }
            self.left.set(self.left.get() + 1);
            if part::bare(child) {
                return true;
            }
            let (node, parts) = (self.nodes.used.get(), self.parts.used.get());
            let read = self.nodes.push([child.value() as u64, at[0], at[1]])
                && self.below(child, node as u32, deep + 1);
            if self.parts.used.get() == parts {
                self.nodes.used.set(node); // nothing below it works
            }
            read
        })
    }

    /// Made from the tree as it is now; false: no memory (it stays marked).
    fn make(&self, owner: Address) -> bool {
        self.parts.used.set(0);
        self.places.used.set(0);
        self.nodes.used.set(0);
        self.left.set(0);
        self.id.store(number(owner), Relaxed);
        self.changed.swap(0, SeqCst); // before the tree is read: a change from here on marks it again
        let made = self.below(owner, OWNER, 0);
        if !made {
            self.changed.store(1, Relaxed);
        }
        made
    }

    /// The rest of X4's walk behind entry `i`, live: what is on the same side behind it, the other side, then the
    /// same one node further up.
    fn rest(&self, owner: Address, i: usize) {
        let mut place = Place::unpacked(self.places.get(i));
        loop {
            let (parent, above) = if place.on == OWNER {
                (owner, None)
            } else {
                let [part, on, at] = self.nodes.get(place.on as usize);
                (Address::new(part as usize), Some(Place::unpacked([on, at])))
            };
            for (part, _) in Below::behind(parent, place).into_iter().flatten() {
                part::moved(part);
            }
            if place.side == 0 {
                for (part, _) in Below::of(parent, 1, OWNER).into_iter().flatten() {
                    part::moved(part);
                }
            }
            match above {
                Some(above) => place = above,
                None => return,
            }
        }
    }

    /// One more walk along it.
    #[inline]
    fn walk(&self) {
        for (sum, more) in self.walks.iter().zip([1, self.parts.used.get() as u64, self.left.get()]) {
            sum.set(sum.get() + more);
        }
    }

    /// Where entry `i` hangs: the part (0: the owner), then the place on it.
    fn hangs(&self, i: usize) -> (u64, Place) {
        let place = Place::unpacked(self.places.get(i));
        let on = if place.on == OWNER { 0 } else { self.nodes.get(place.on as usize)[0] };
        (on, Place { on: OWNER, ..place })
    }

    /// Whether entry `i` hangs below `part`, however deep.
    fn under(&self, i: usize, part: u64) -> bool {
        let mut on = Place::unpacked(self.places.get(i)).on;
        while on != OWNER {
            let [node, at, more] = self.nodes.get(on as usize);
            if node == part {
                return true;
            }
            on = Place::unpacked([at, more]).on;
        }
        false
    }

    /// Whether the list says what `now`, made this moment, says. A part that has come to rest since stays on the list
    /// (it is called for nothing): in its place `now` has what works below it.
    fn agrees(&self, now: &Self) -> bool {
        let end = now.parts.used.get();
        let mut at = 0;
        for i in 0..self.parts.used.get() {
            let [part] = self.parts.get(i);
            let there = Address::new(part as usize);
            if at < end && now.parts.get(at) == [part] {
                if self.hangs(i) != now.hangs(at) {
                    return false;
                }
                at += 1;
            } else if part::real(there) && part::still(there) {
                while at < end && now.under(at, part) {
                    at += 1;
                }
            } else {
                return false;
            }
        }
        at == end
    }
}

/// The owners, by address.
static KEYS: [AtomicUsize; OWNERS] = [const { AtomicUsize::new(0) }; OWNERS];
/// Their lists.
static LISTS: [List; OWNERS] = [const { List::new() }; OWNERS];
/// How many there are.
static COUNT: AtomicU32 = AtomicU32::new(0);
/// The list a used one is held against, and whether somebody has it.
static FRESH: List = List::new();
/// See `FRESH`.
static TAKEN: AtomicBool = AtomicBool::new(false);
/// The step.
static STEP: AtomicU64 = AtomicU64::new(0);
/// One in this many is held against X4's state in a step (`SPOT`; all of them where X4 walks).
static EVERY: AtomicU64 = AtomicU64::new(SPOT);
/// Lists made; walks X4's way (no place, no memory, marked too often); walks that ended live after a mark; marks.
static MADE: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Lists held against the tree, and those that said something else (wanted 0).
static CHECKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Parts that got their arms in their controller's update: moved one step later than with X4 (wanted 0).
static LATE: AtomicU64 = AtomicU64::new(0);

/// The number of the object at `part`.
#[inline(always)]
fn number(part: Address) -> u64 {
    part.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The places to look for `owner`.
#[inline]
fn places(owner: usize) -> impl Iterator<Item = usize> {
    let first = (owner >> 4).wrapping_mul(0x9e_3779) >> 5; // x4_build_table: not an RVA
    (first..first + TRIES).map(|i| i & (OWNERS - 1))
}

/// The place of `owner`, None: it has no list.
#[inline]
fn find(owner: usize) -> Option<usize> {
    for i in places(owner) {
        match KEYS[i].load(Acquire) {
            0 => return None,
            key if key == owner => return Some(i),
            _ => {}
        }
    }
    None
}

/// The place of `owner`, a new one if need be; None: no room near it.
fn claim(owner: usize) -> Option<usize> {
    find(owner).or_else(|| {
        places(owner).find(|&i| {
            let taken = KEYS[i].compare_exchange(0, owner, SeqCst, Acquire);
            if taken.is_ok() {
                COUNT.fetch_add(1, Relaxed);
                LISTS[i].id.store(0, Relaxed);
            }
            taken.map_or_else(|key| key == owner, |_| true)
        })
    })
}

/// X4's walk over the parts of `owner`.
fn live(owner: Address) {
    MADE[1].fetch_add(1, Relaxed);
    for side in 0..2 {
        for (part, _) in Below::of(owner, side, OWNER).into_iter().flatten() {
            part::moved(part);
        }
    }
}

/// The list of `owner`, right as of now; None: X4's walk has to do.
fn list_of(owner: Address) -> Option<(usize, &'static List)> {
    let i = claim(owner.value())?;
    let (list, step) = (&LISTS[i], STEP.load(Relaxed));
    let (id, known) = (number(owner), list.id.load(Relaxed));
    if id == 0 {
        return None;
    }
    if known != id || list.changed.load(Relaxed) != 0 {
        if known == id && step.wrapping_sub(list.made.get()) < CALM {
            return None;
        }
        list.made.set(step);
        MADE[0].fetch_add(1, Relaxed);
        if !list.make(owner) {
            return None;
        }
    }
    Some((i, list))
}

/// Everything below `owner` moves as in X4's walk, the parts at rest left out.
pub(super) fn walked(owner: Address) {
    if part::bare(owner) {
        return;
    }
    let Some((i, list)) = list_of(owner) else { return live(owner) };
    if spot(i) && !held_against(list, owner) {
        return live(owner);
    }
    list.walk();
    for n in 0..list.parts.used.get() {
        let [part] = list.parts.get(n);
        part::moved(Address::new(part as usize));
        if list.changed.load(Acquire) != 0 {
            MADE[2].fetch_add(1, Relaxed);
            return list.rest(owner, n);
        }
    }
}

/// `list` is held against the tree of `owner` as it is now; false: it is wrong.
fn held_against(list: &List, owner: Address) -> bool {
    if TAKEN.swap(true, Acquire) {
        return true;
    }
    let right = !FRESH.make(owner) || list.changed.load(Acquire) != 0 || {
        CHECKED[0].fetch_add(1, Relaxed);
        list.agrees(&FRESH)
    };
    TAKEN.store(false, Release);
    if !right {
        CHECKED[1].fetch_add(1, Relaxed);
        list.changed.store(1, Relaxed);
    }
    right
}

/// X4 walks, and the list of `owner` is only held against the tree.
pub(super) fn compared(owner: Address) {
    if !part::bare(owner)
        && let Some((_, list)) = list_of(owner)
    {
        list.walk();
        held_against(list, owner);
    }
}

/// Whether what stands at place `i` is held against X4's state in this step.
#[inline]
pub(super) fn spot(i: usize) -> bool {
    let every = EVERY.load(Relaxed);
    i as u64 % every == STEP.load(Relaxed) % every
}

/// Something was held against X4's state.
pub(super) fn checked(right: bool) {
    CHECKED[0].fetch_add(1, Relaxed);
    CHECKED[1].fetch_add(u64::from(!right), Relaxed);
}

/// Whether a list was wrong: then none is used any more.
pub(super) fn wrong() -> bool {
    CHECKED[1].load(Relaxed) != 0
}

/// A test has made one wrong.
#[cfg(test)]
pub(super) fn right_again() {
    CHECKED[1].store(0, Relaxed);
}

/// Whether there are lists at all.
#[inline]
pub(super) fn any() -> bool {
    COUNT.load(Relaxed) != 0
}

/// What `part` hangs on.
pub(super) fn parent(part: Address) -> Address {
    part.offset(component::PARENT.offset).read().unwrap_or(Address::NULL)
}

/// The lists of `part` and of all above it are marked, up to the first space.
pub(super) fn mark(part: Address) {
    let (mut at, mut marked) = (part, 0);
    for _ in 0..ABOVE {
        if !part::real(at) || part::space(at) {
            break;
        }
        if let Some(i) = find(at.value()) {
            LISTS[i].changed.store(1, SeqCst);
            marked = 1;
        }
        at = parent(at);
    }
    MADE[3].fetch_add(marked, Relaxed);
}

/// A part close to a player has arms behind its controller's update and had none before it: X4 would have moved them
/// in this step already.
pub(super) fn late() {
    LATE.fetch_add(1, Relaxed);
}

/// A step begins, no walk runs: too many owners (most of them gone) are given up; one in `every` is checked.
pub(super) fn step_begin(step: u64, every: u64) {
    STEP.store(step, Relaxed);
    EVERY.store(every, Relaxed);
    if COUNT.load(Relaxed) > FULL {
        forget();
    }
}

/// All lists given up. No walk runs.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    for (key, list) in KEYS.iter().zip(&LISTS) {
        if key.swap(0, Relaxed) != 0 {
            list.parts.free();
            list.places.free();
            list.nodes.free();
        }
    }
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    let mut sums = [0u64; 3];
    for list in &LISTS {
        for (sum, more) in sums.iter_mut().zip(&list.walks) {
            *sum += more.get();
        }
    }
    row.uint("pl_lists", COUNT.load(Relaxed));
    for (name, sum) in ["pl_walks", "pl_called", "pl_left"].into_iter().zip(sums) {
        row.u64(name, sum);
    }
    for (name, number) in ["pl_made", "pl_live", "pl_rest", "pl_marks"].into_iter().zip(&MADE) {
        row.u64(name, number.load(Relaxed));
    }
    for (name, number) in ["pl_checked", "pl_wrong"].into_iter().zip(&CHECKED) {
        row.u64(name, number.load(Relaxed));
    }
    row.u64("pl_late", LATE.load(Relaxed));
}
