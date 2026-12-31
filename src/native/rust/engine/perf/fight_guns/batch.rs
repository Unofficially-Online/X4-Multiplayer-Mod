//! The objects of one kind (guns, bullets) of one step: listed by the walk on any thread, sorted by their key, then
//! worked in two parts (parallel, serial). One Batch a kind; everything it keeps is per object, never per worker.
//! The key is the session's own name of an object. Its runtime ID is not: a client that joined later can have it under
//! another one, so that ID only says what is the same object here, and which of two equal keys was made first.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::component;
use x4::tls::{self, ThreadLocal};
use x4::{Address, Cell, Row, gate, guard, os, registry};

use super::{escape, pool};
use crate::determinism::random::move_rng::c_api::world_identity_key;
use crate::perf::sector_owner::local::stays_in_walk;

/// Objects a step can hold (more run X4's Move in the walk, counted: never seen).
pub(super) const CAP: usize = 16384;
/// Ran to its end on a worker.
pub(super) const QUIET: u32 = 1;
/// From this bit on (eight of them): why an object is due in part 2 (index + 1).
const REASON: u32 = 8;
/// Reasons a kind can have.
pub(super) const REASONS: usize = 14;
/// The registry's find mode Weapon::Move uses for a target.
pub(super) const FIND_MODE: u32 = 4;

/// Part 1 of a step: on workers. Part 2: the main thread, in the order of the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Part {
    /// Not at work.
    None = 0,
    /// Every participant.
    Parallel = 1,
    /// The main thread.
    Serial = 2,
}

/// A listed object. The fields' order is the order of the list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Item {
    /// The session's name of it, equal on every client (0: it has none; these come first, in the order they were made).
    pub(super) key: u64,
    /// This client's name of it.
    runtime: u64,
    /// Its address.
    pub(super) object: usize,
    /// How many of the same key come before it.
    nth: u32,
}

/// Nothing.
const NO_ITEM: Item = Item { key: 0, runtime: 0, object: 0, nth: 0 };

/// The step's order: by key, and equal keys numbered.
fn arrange(items: &mut [Item]) {
    items.sort_unstable();
    for i in 1..items.len() {
        items[i].nth = if items[i].key == items[i - 1].key { items[i - 1].nth + 1 } else { 0 };
    }
}

/// One kind's step.
pub(super) struct Batch {
    /// 1 while the walk runs and objects list themselves.
    listing: AtomicU32,
    /// Objects listed.
    listed: AtomicU32,
    /// Three quarters of last step's objects.
    most: AtomicU32,
    /// The objects.
    items: Cell<[Item; CAP]>,
    /// An object's key, any thread of the walk (0: it has none).
    key: fn(Address) -> u64,
    /// What part 1 did with each.
    state: Cell<[u32; CAP]>,
    /// The part at work (Part).
    part: AtomicU32,
    /// This thread's object: list index + 1.
    mine: ThreadLocal<u32>,
    /// Seed domain.
    domain: u64,
    /// Steps, objects, quiet ones, gone before part 2, past CAP.
    counts: [AtomicU64; 5],
    /// Without a key. They stay in the list, so that every gun is worked in the same place, whoever runs the walk.
    unnamed: AtomicU64,
    /// Behind another one of the same key.
    alike: AtomicU64,
    /// Due objects per reason.
    why: [AtomicU64; REASONS],
    /// Sum over (step, key, state): equal whatever the worker count. A client that joined later is behind the others by
    /// one amount, and that stays the same while they work alike.
    digest: AtomicU64,
    /// Time in the sort, part 1, part 2 (ns).
    ns: [AtomicU64; 3],
    /// Of part 2, the due objects' share (ns).
    due_ns: AtomicU64,
}

/// One kind's side of `work`: its objects, part 1 for a range of them, part 2 for one.
#[derive(Clone, Copy)]
pub(super) struct Side {
    /// The step's objects.
    pub(super) batch: &'static Batch,
    /// Part 1.
    pub(super) jobs: pool::Body,
    /// Main thread, between the two.
    pub(super) joined: fn(),
    /// Part 1 left nothing of an object with this state for part 2.
    pub(super) over: fn(u32) -> bool,
    /// What of a state counts in the digest: the part that is the same on every client.
    pub(super) told: fn(u32) -> u32,
    /// Part 2 (true: it was quiet).
    pub(super) finish: fn(usize) -> bool,
}

/// The kinds of the open pass, and how many objects of the first come before those of the second.
static SIDES: Cell<[Option<Side>; 2]> = Cell::new([None; 2]);
/// See SIDES.
static FIRST: Cell<usize> = Cell::new(0);

/// Part 1 of both kinds as one row of jobs.
fn jobs_of_both(k: usize, first: usize, end: usize) {
    let (split, sides) = (FIRST.get(), SIDES.get());
    if let Some(side) = sides[0]
        && first < split
    {
        (side.jobs)(k, first, end.min(split));
    }
    if let Some(side) = sides[1]
        && end > split
    {
        (side.jobs)(k, first.max(split) - split, end - split);
    }
}

/// Main thread, the walk over: part 1 of these kinds on every worker, joined; then part 2 of the first, then of the
/// second. Neither kind's part 1 reads what the other's writes (a bullet asks its gun for its macro and its mods). The
/// time of a shared part 1 counts for the first kind.
pub(super) fn work(sides: [Option<Side>; 2], helpers: u32) {
    let counts = sides.map(|side| side.map_or(0, |side| side.batch.close()));
    let total = counts[0] + counts[1];
    if total == 0 {
        return;
    }
    SIDES.set(sides);
    FIRST.set(counts[0]);
    let part = |part: Part| {
        for side in sides.iter().flatten() {
            side.batch.part.store(part as u32, Release);
        }
    };
    let word = tls::random_word().unwrap_or(0);
    guard::finally(
        || {
            let start = os::now_ns();
            part(Part::Parallel);
            pool::run(total as u32, helpers, jobs_of_both);
            part(Part::None);
            if let Some(side) = sides[usize::from(counts[0] == 0)] {
                side.batch.ns[1].fetch_add(pool::since(start), Relaxed);
            }
            for (side, count) in sides.iter().zip(counts) {
                if let Some(side) = side {
                    (side.joined)();
                    side.batch.second(count, side);
                }
            }
        },
        || {
            part(Part::None);
            for side in sides.iter().flatten() {
                side.batch.mine.set(0);
            }
            tls::set_random_word(word);
        },
    );
}

/// splitmix64's finish.
pub(super) const fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The random word of the `nth` object with this key in step `tick`.
const fn seed(domain: u64, key: u64, nth: u32, tick: u64) -> u64 {
    let object = mix(key ^ domain).wrapping_add((nth as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
    mix(object.wrapping_add(tick.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
}

/// An object's runtime ID.
pub(super) fn runtime(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain()
}

/// The session's own key of an object, saved or created; 0: it has none. Any thread.
pub(super) fn portable(object: Address) -> u64 {
    world_identity_key(runtime(object), &mut 0)
}

impl Batch {
    /// Nothing listed.
    pub(super) const fn new(domain: u64, key: fn(Address) -> u64) -> Self {
        Self {
            listing: AtomicU32::new(0),
            listed: AtomicU32::new(0),
            most: AtomicU32::new(u32::MAX),
            items: Cell::new([NO_ITEM; CAP]),
            key,
            state: Cell::new([0; CAP]),
            part: AtomicU32::new(0),
            mine: ThreadLocal::new(0),
            domain,
            counts: [const { AtomicU64::new(0) }; 5],
            unnamed: AtomicU64::new(0),
            alike: AtomicU64::new(0),
            why: [const { AtomicU64::new(0) }; REASONS],
            digest: AtomicU64::new(0),
            ns: [const { AtomicU64::new(0) }; 3],
            due_ns: AtomicU64::new(0),
        }
    }

    /// The walk starts: objects list themselves.
    pub(super) fn open(&self) {
        self.listed.store(0, Relaxed);
        self.listing.store(1, Release);
    }

    /// The walk goes on, and what is not kept out of the list is listed.
    pub(super) fn is_open(&self) -> bool {
        self.listing.load(Relaxed) != 0
    }

    /// An object's Move was called, on any thread: listed (true: nothing more to do now), or X4's as ever.
    pub(super) fn list(&self, object: Opaque) -> bool {
        if self.listing.load(Acquire) == 0 || stays_in_walk() {
            return false;
        }
        let at = Address::new(object.value());
        let i = self.listed.fetch_add(1, Relaxed) as usize;
        if i >= CAP {
            self.counts[4].fetch_add(1, Relaxed);
            return false;
        }
        let key = (self.key)(at);
        self.unnamed.fetch_add(u64::from(key == 0), Relaxed);
        self.items.set_at(i, Item { key, runtime: runtime(at), object: at.value(), nth: 0 });
        if i as u32 == self.most.load(Relaxed) && gate::on_frame_thread() {
            super::soon();
        }
        true
    }

    /// The step's objects, how many.
    pub(super) fn listed(&self) -> usize {
        (self.listed.load(Acquire) as usize).min(CAP)
    }

    /// Object `i`.
    pub(super) fn item(&self, i: usize) -> Item {
        self.items.at(i)
    }

    /// The same object twice in a step (its second Move is due, never beside its first).
    pub(super) fn twice(&self, i: usize) -> bool {
        i != 0 && self.items.at(i - 1).runtime == self.items.at(i).runtime
    }

    /// This thread's object, when it is at work in `part`.
    #[inline]
    pub(super) fn mine(&self, part: Part) -> Option<usize> {
        if self.part.load(Relaxed) != part as u32 {
            return None;
        }
        (self.mine.get() as usize).checked_sub(1)
    }

    /// What part 1 did with object `i`.
    pub(super) fn state(&self, i: usize) -> u32 {
        self.state.at(i)
    }

    /// Add to it (the one thread that has `i`).
    pub(super) fn note(&self, i: usize, bits: u32) {
        self.state.set_at(i, self.state.at(i) | bits);
    }

    /// Due in part 2 for reason `why`.
    pub(super) fn due(&self, i: usize, why: usize) {
        self.note(i, (why as u32 + 1) << REASON);
    }

    /// Part 1, inside X4's Move: due for reason `why`, and out of that Move.
    pub(super) fn abandon(&self, i: usize, why: usize) {
        self.due(i, why);
        escape::escape();
    }

    /// `body` as object `i`, with its own random word.
    pub(super) fn turn(&self, i: usize, body: impl FnOnce()) {
        self.mine.set(i as u32 + 1);
        let Item { key, nth, .. } = self.items.at(i);
        tls::set_random_word(seed(self.domain, key, nth, gate::tick()));
        body();
        self.mine.set(0);
    }

    /// Main thread, the walk over: no more listing; how many objects, now in the order of their keys.
    fn close(&self) -> usize {
        if self.listing.swap(0, Acquire) == 0 {
            return 0;
        }
        let count = self.listed();
        self.most.store(if count < 64 { u32::MAX } else { count as u32 / 4 * 3 }, Relaxed);
        let start = os::now_ns();
        self.items.with_mut(|items| arrange(&mut items[..count]));
        self.ns[0].fetch_add(pool::since(start), Relaxed);
        count
    }

    /// Part 2 for all: one by one in the order of the keys, skipping what is gone from the world.
    fn second(&self, count: usize, side: &Side) {
        if count == 0 {
            return;
        }
        let start = os::now_ns();
        self.part.store(Part::Serial as u32, Release);
        self.serial(count, side);
        self.part.store(Part::None as u32, Release);
        self.ns[2].fetch_add(pool::since(start), Relaxed);
        self.counts[0].fetch_add(1, Relaxed);
        self.counts[1].fetch_add(count as u64, Relaxed);
    }

    /// Part 2.
    fn serial(&self, count: usize, side: &Side) {
        let mut digest = self.digest.load(Relaxed);
        for i in 0..count {
            let (Item { key, runtime, object, nth }, state) = (self.items.at(i), self.state.at(i));
            let told = u64::from((side.told)(state));
            digest = digest.wrapping_add(mix(seed(self.domain, key, nth, gate::tick()) ^ told));
            self.alike.fetch_add(u64::from(nth != 0), Relaxed);
            if (side.over)(state) {
                self.counts[2].fetch_add(1, Relaxed);
                continue;
            }
            let here =
                registry::map().and_then(|map| registry::find_in(map, runtime, FIND_MODE)).map(Address::of);
            if here != Some(Address::new(object)) {
                self.counts[3].fetch_add(1, Relaxed);
                continue;
            }
            if let Some(why) = self.why.get(((state >> REASON & 0xff) as usize).wrapping_sub(1)) {
                why.fetch_add(1, Relaxed);
                let start = os::now_ns();
                (side.finish)(i);
                self.due_ns.fetch_add(pool::since(start), Relaxed);
                continue;
            }
            self.counts[2].fetch_add(u64::from((side.finish)(i)), Relaxed);
        }
        self.digest.store(digest, Relaxed);
    }

    /// Start object `i` afresh in part 1.
    pub(super) fn clear(&self, i: usize) {
        self.state.set_at(i, 0);
    }

    /// The counters under these names: steps, objects, quiet, gone, full; the reasons; digest; sort, parallel,
    /// serial ns, the due ones' ns; without a key, alike.
    pub(super) fn fields(&self, row: &mut Row<'_>, names: [&str; 12], reasons: &[&str]) {
        for (name, count) in names.iter().zip(&self.counts) {
            row.u64(name, count.load(Relaxed));
        }
        for (name, count) in reasons.iter().zip(&self.why) {
            row.u64(name, count.load(Relaxed));
        }
        row.u64(names[5], self.digest.load(Relaxed));
        for (name, ns) in names[6..9].iter().zip(&self.ns) {
            row.u64(name, ns.load(Relaxed));
        }
        row.u64(names[9], self.due_ns.load(Relaxed));
        row.u64(names[10], self.unnamed.load(Relaxed));
        row.u64(names[11], self.alike.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keyed word differs by object, step and kind, and is a function of them alone.
    #[test]
    fn seeds() {
        assert_eq!(seed(1, 5, 0, 9), seed(1, 5, 0, 9));
        assert_ne!(seed(1, 5, 0, 9), seed(1, 5, 0, 10));
        assert_ne!(seed(1, 5, 0, 9), seed(1, 6, 0, 9));
        assert_ne!(seed(1, 5, 0, 9), seed(2, 5, 0, 9));
        assert_ne!(seed(1, 5, 0, 9), seed(1, 5, 1, 9));
    }

    /// Each object (its place in the lists below) and its random word, in the order of part 2.
    fn order(mut items: [Item; 5]) -> [(usize, u64); 5] {
        arrange(&mut items);
        items.map(|item| (item.object, seed(1, item.key, item.nth, 9)))
    }

    /// A client that joined later has other runtime IDs: the same order and the same words all the same. With the
    /// runtime ID as the key (the rule until 24 Dec) both part.
    #[test]
    fn a_late_joiner_works_alike() {
        // Keys; the last two are bullets of one gun and one time.
        const KEYS: [u64; 5] = [0x8004, 0x31, 0x8002, 0x77, 0x77];
        let list = |ids: [u64; 5], keys: [u64; 5]| {
            core::array::from_fn(|i| Item { key: keys[i], runtime: ids[i], object: i, nth: 0 })
        };
        let (host, joiner) = ([10, 11, 12, 13, 14], [900, 14, 11, 700, 701]);
        assert_eq!(order(list(host, KEYS)), order(list(joiner, KEYS)));
        assert_ne!(order(list(host, host)), order(list(joiner, joiner)));
        let words = order(list(host, KEYS)).map(|(_, word)| word);
        assert!((1..5).all(|i| !words[..i].contains(&words[i])));
    }

    /// Nothing is listed outside a walk.
    #[test]
    fn lists_only_in_the_walk() {
        static BATCH: Batch = Batch::new(1, |_| 1);
        assert!(!BATCH.list(Opaque::of_value(0)));
        assert_eq!(BATCH.mine(Part::Parallel), None);
    }
}
