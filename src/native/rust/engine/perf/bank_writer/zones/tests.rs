//! A made-up zone written by our port of X4's body and, its twin, by the station: the same writes, the same ends.
extern crate std;
use std::sync::Mutex;
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::super::walk::{self, Resolved, SNAP_MAX, SnapEntry, Walk};
use super::super::{ARENA_N, BUDGET_USED, COUNT, HEAVY_COUNT, PASS, SNAPS_N, x4_needs as n};
use super::{ANIMATED, COUNTERS, EXPECTED_AT, KEPT_N, MODE, ON, TAKEN_N, VERIFY};
use core::sync::atomic::Ordering::Relaxed;

/// Bytes of a made-up component.
const SIZE: usize = 0x220;
/// Bytes of a made-up specification list (entries inline).
const LIST: usize = 0x90;
/// The game time of the pass.
const NOW: f64 = 100.0;
/// The class every third child is of.
const CLASS: u32 = 7;
/// X4's transform functions, by address only.
const BASE_FN: usize = 0x1001;
/// Positional's.
const POSITIONAL_FN: usize = 0x1002;

/// The writes since the last look: (component, flags).
static WRITES: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());

/// X4's PropagateCacheFlags, written down.
extern "C" fn propagate(component: usize, _bank: u32, flags: usize) {
    WRITES.lock().unwrap().push((component, Address::new(flags).load_plain::<u32>()));
}

/// IsClass of a zone or an ordinary object.
extern "C" fn no_class(_component: usize, _class: u32) -> u8 {
    0
}

/// IsClass of an object of `CLASS`.
extern "C" fn of_class(_component: usize, class: u32) -> u8 {
    u8::from(class == CLASS)
}

/// A write of the made-up memory.
fn set<T: x4::mem::Plain>(at: usize, value: T) {
    Address::new(at).store_plain::<T>(value);
}

/// A read of it.
fn get<T: x4::mem::Plain>(at: usize) -> T {
    Address::new(at).load_plain::<T>()
}

/// A sector, its zone, the zone's children and theirs, with X4's stacks as they are when the zone's body begins.
struct World {
    /// The components: 0 the sector, 1 the zone, then the children, then theirs.
    parts: Vec<u64>,
    /// The specification lists, one a component.
    lists: Vec<u64>,
    /// The zone's and the children's view vectors.
    vectors: Vec<Vec<usize>>,
    /// The virtual tables.
    _tables: Vec<Vec<usize>>,
    /// X4's globals: the four depths, the flag words, the two stacks.
    globals: Vec<u64>,
}

impl World {
    /// Component `i`.
    fn part(&self, i: usize) -> usize {
        self.parts.as_ptr() as usize + i * SIZE
    }

    /// The list of component `i`.
    fn list(&self, i: usize) -> usize {
        self.lists.as_ptr() as usize + i * LIST
    }

    /// Component `i` gets a list of `entries` (flags, class, interval, last), counted up its parents.
    fn specify(&self, i: usize, entries: &[(u32, u32, f64, f64)]) {
        let list = self.list(i);
        for (k, &(flags, class, interval, last)) in entries.iter().enumerate() {
            let e = list + k * n::ENTRY_SIZE;
            set::<u32>(e + n::ENTRY_FLAGS, flags);
            set::<u32>(e + n::ENTRY_CLASS, class);
            set::<f64>(e + n::ENTRY_INTERVAL, interval);
            set::<f64>(e + n::ENTRY_LAST, last);
        }
        set::<u64>(list + n::LIST_CAPACITY, 4);
        set::<u64>(list + n::LIST_COUNT, entries.len() as u64);
        set::<usize>(self.part(i) + n::SPEC_LIST, list);
        let mut at = self.part(i);
        while at != 0 {
            set::<i32>(at + n::SPECS_BELOW, get::<i32>(at + n::SPECS_BELOW) + entries.len() as i32);
            at = get::<usize>(at + n::PARENT);
        }
    }

    /// `children` children of the zone with two each.
    fn new(children: usize) -> Self {
        let count = 2 + children * 3;
        let mut tables = vec![vec![0usize; 660]; 3];
        for (i, table) in tables.iter_mut().enumerate() {
            table[n::IS_CLASS_SLOT] =
                if i == 1 { of_class as *const () as usize } else { no_class as *const () as usize };
            // table 2's transform is not known to be safe: such a ship is kept for the frame thread
            table[n::LOCAL_TRANSFORM_SLOT] = [BASE_FN, POSITIONAL_FN, 0x1003][i];
        }
        let mut world = Self {
            parts: vec![0; count * SIZE / 8],
            lists: vec![0; count * LIST / 8],
            vectors: Vec::new(),
            _tables: tables,
            globals: vec![0; 256],
        };
        let table = |i: usize| world._tables[i].as_ptr() as usize;
        for i in 0..count {
            set::<usize>(world.part(i), table(0));
        }
        set::<usize>(world.part(1) + n::PARENT, world.part(0));
        world.vectors.push((0..children).map(|c| world.part(2 + c)).collect());
        for c in 0..children {
            let child = world.part(2 + c);
            let of = if c % 11 == 5 { 2 } else { usize::from(c % 3 == 0) };
            set::<usize>(child, world._tables[of].as_ptr() as usize);
            set::<usize>(child + n::PARENT, world.part(1));
            set::<usize>(child + n::VIEW_CACHE, world.part(1));
            set::<u32>(child + n::VIEW_CACHE + n::VIEW_DIRTY, 0x18);
            set::<u32>(child + n::PENDING_FLAGS, if c % 4 == 1 { 0x3 } else { 0 });
            let own: Vec<usize> = (0..2).map(|g| world.part(2 + children + c * 2 + g)).collect();
            for &grandchild in &own {
                set::<usize>(grandchild + n::PARENT, child);
                set::<u32>(grandchild + n::PENDING_FLAGS, 0x8);
            }
            world.vectors.push(own);
        }
        for (i, vector) in world.vectors.iter().enumerate() {
            let at = world.part(1 + i) + n::VIEW_CHILDREN;
            let range = vector.as_ptr_range();
            set::<usize>(at, range.start as usize);
            set::<usize>(at + 8, range.end as usize);
        }
        // the sector: one repeating entry that ends at the class, one that is not due
        world.specify(0, &[(0x8, CLASS, 0.5, 99.0), (0x40, n::CLASS_NEVER_TRUNCATES, 9.0, 99.0)]);
        // the zone: a one-shot of kind 0 and a repeating one
        world.specify(1, &[(0x10, n::CLASS_NEVER_TRUNCATES, -0.25, 1.0), (0x1, CLASS, 1.0, 99.0)]);
        // children with entries of their own, one of them a single one-shot (its list is emptied)
        world.specify(4, &[(0x2, n::CLASS_NEVER_TRUNCATES, 0.0, 0.0)]);
        world.specify(9, &[(0x4, n::CLASS_NEVER_TRUNCATES, -0.25, 0.0)]);
        // a former parent, a former child, an animation: written in place
        set::<usize>(world.part(5) + n::VIEW_CACHE, world.part(0));
        set::<u32>(world.part(5) + n::VIEW_CACHE + n::VIEW_DIRTY, 0x19);
        set::<u32>(world.part(7) + n::VIEW_CACHE + n::VIEW_DIRTY, 0x1a);
        set::<u32>(world.part(7) + n::PENDING_FLAGS, 0x2);
        set::<u32>(world.part(8) + n::VIEW_CACHE + n::VIEW_DIRTY, 0x40_0018);
        set::<u32>(world.part(8) + n::PENDING_FLAGS, 0x20);
        // X4's stacks inside the sector's child loop
        let g = world.globals.as_ptr() as usize;
        set::<u64>(g + 8, 2); // entries on the stack
        set::<u64>(g + 16, 1); // lists
        set::<u32>(g + 28, 0xffff); // all flags
        set::<usize>(g + 64, world.list(0));
        world
    }

    /// The addresses the writer works with.
    fn resolved(&self) -> Resolved {
        let g = self.globals.as_ptr() as usize;
        let mut res = Resolved::EMPTY;
        res.propagate_cache_flags = propagate as *const () as usize;
        res.trunc_stack_depth = g;
        res.spec_entry_total = g + 8;
        res.spec_stack_depth = g + 16;
        res.cache_flags_none = g + 24;
        res.cache_flags_all = g + 28;
        res.spec_stack = g + 64;
        res.trunc_stack = g + 1024;
        res.component_local_transform = BASE_FN;
        res.positional_local_transform = POSITIONAL_FN;
        res
    }

    /// The writes since the last look, by component, and every component's own words and entries.
    fn outcome(&self) -> (Vec<(usize, u32)>, Vec<(i32, u32, bool, Vec<u64>)>) {
        let mut writes: Vec<(usize, u32)> = core::mem::take(&mut *WRITES.lock().unwrap());
        for (component, _) in &mut writes {
            *component = (*component - self.part(0)) / SIZE;
        }
        let ends = (0..self.parts.len() * 8 / SIZE)
            .map(|i| {
                let c = self.part(i);
                let list = self.list(i);
                let entries = get::<u64>(list + n::LIST_COUNT) as usize * n::ENTRY_SIZE / 8;
                (
                    get::<i32>(c + n::SPECS_BELOW),
                    get::<u32>(c + n::PENDING_FLAGS),
                    get::<usize>(c + n::SPEC_LIST) != 0,
                    (0..entries).map(|k| get::<u64>(list + k * 8)).collect(),
                )
            })
            .collect();
        (writes, ends)
    }
}

/// The tables of a pass, empty.
fn open(mode: u32) {
    PASS.set((0, NOW));
    for cell in [&COUNT, &HEAVY_COUNT] {
        cell.set(0);
    }
    ARENA_N.set(0);
    SNAPS_N.set(0);
    BUDGET_USED.set(0);
    TAKEN_N.set(0);
    KEPT_N.store(0, Relaxed);
    MODE.set(mode);
}

/// One test: the tables are the pass's own, so nothing else may use them at the same time.
#[test]
fn a_taken_zone_ends_as_x4s_body_leaves_it() {
    // X4's body, by our port of it, with the stacks' entries as a deferral finds them
    let plain = World::new(40);
    let res = plain.resolved();
    let mut snap = [SnapEntry::EMPTY; SNAP_MAX];
    let (k, total, truncated) = res.from_globals(NOW, &mut snap).unwrap();
    let mut port = Walk::for_pass(0, NOW, &res);
    port.run_job(plain.part(1), 0, 0, 0, k, total, truncated, |j| snap[j]);
    walk::apply_queued();
    let (mut expected, ends) = plain.outcome();
    assert!(expected.len() > 100, "{}", expected.len());

    expected.sort_unstable();
    // the station, its jobs run last first; the animated child in place, then by a job
    for mode in [ON, ANIMATED] {
        let taken = World::new(40);
        let res = taken.resolved();
        open(mode);
        let here = || COUNTERS.here.iter().map(|n| n.load(Relaxed)).collect::<Vec<_>>();
        let (before, kept) = (here(), COUNTERS.kept.load(Relaxed));
        assert!(super::take(taken.part(1), &res));
        let in_place: Vec<usize> =
            WRITES.lock().unwrap().iter().map(|w| (w.0 - taken.part(0)) / SIZE).collect();
        assert_eq!(
            in_place,
            [5, 7, 8][..if mode == ON { 3 } else { 2 }],
            "in X4's order, on the frame thread"
        );
        let mut jobs = Walk::for_pass(0, NOW, &res);
        for job in (0..COUNT.get()).rev() {
            super::super::run(&mut jobs, job);
        }
        let early = WRITES.lock().unwrap().len();
        super::end(&res);
        assert!(!super::taken());
        walk::apply_queued();
        let (mut found, found_ends) = taken.outcome();
        assert!(found.len() > early, "the kept ships are written after the jobs");
        assert_eq!(
            here().iter().zip(&before).map(|(a, b)| a - b).collect::<Vec<_>>(),
            [1, 1, u64::from(mode == ON)]
        );
        assert_eq!(
            COUNTERS.kept.load(Relaxed) - kept,
            3,
            "children 5, 16, 27 and 38, but 5 is written in place"
        );
        found.sort_unstable();
        assert_eq!(expected, found);
        assert_eq!(ends, found_ends);
    }

    // verify: X4's stacks as its own body fills them, then as they are not
    let verified = World::new(40);
    let res = verified.resolved();
    open(VERIFY);
    let (checked, wrong) = (COUNTERS.checked.load(Relaxed), COUNTERS.wrong.load(Relaxed));
    assert!(!super::take(verified.part(1), &res));
    assert!(EXPECTED_AT.get().is_some());
    let g = verified.globals.as_ptr() as usize;
    set::<u64>(g + 8, 4);
    set::<u64>(g + 16, 2);
    set::<usize>(g + 72, verified.list(1));
    let (k, total, truncated) = res.from_globals(NOW, &mut snap).unwrap();
    super::check(&snap[..k], total, truncated);
    assert_eq!((COUNTERS.checked.load(Relaxed) - checked, COUNTERS.wrong.load(Relaxed) - wrong), (1, 0));
    assert!(!super::take(verified.part(1), &res)); // the zone's list is on the stack twice now: not what it expects
    super::check(&snap[..k], total, truncated);
    assert_eq!(COUNTERS.wrong.load(Relaxed) - wrong, 1);

    // a small zone stays X4's; a shut gate is no body at all
    let small = World::new(4 + 1);
    open(ON);
    assert!(!super::take(small.part(1), &small.resolved()));
    set::<u64>(small.globals.as_ptr() as usize, 2);
    set::<i32>(small.part(1) + n::SPECS_BELOW, 0);
    assert!(super::take(small.part(1), &small.resolved()));
    assert_eq!(COUNT.get(), 0);
    open(0);
}
