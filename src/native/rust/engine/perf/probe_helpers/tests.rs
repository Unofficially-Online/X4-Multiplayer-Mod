//! What the module promises: the same events in the same order as X4's own body makes them, with the same
//! numbers, whoever works them out and when; an event that ends takes its scan with it.
extern crate std;
use core::sync::atomic::{
    AtomicBool,
    Ordering::{Acquire, Relaxed, Release},
};
use std::boxed::Box;
use std::cell::RefCell;
use std::vec::Vec;

use x4::crt::CBlock;
use x4::{Address, Cell};

use super::parts::{EVENT_PART, Parts};
use super::scans::{Asked, Scans};

std::thread_local! {
    /// The events posted on this test's thread: for whom, the event, when.
    static POSTED: RefCell<Vec<(usize, usize, f64)>> = const { RefCell::new(Vec::new()) };
    /// Added to every overlap on this thread: a scan that depends on more than its input.
    static ASIDE: Cell<f32> = const { Cell::new(0.0) };
    /// This thread stays in its first scan until the flag is true, and says so with the other one.
    static STAYS: Cell<Option<&'static [AtomicBool; 2]>> = const { Cell::new(None) };
}

/// The place X4 looks from.
static PLACE: u64 = 7;
/// The least region, as X4 has it.
static LEAST: f32 = 1.0e-4;
/// The event's table.
static TABLE: [u64; 6] = [0; 6];
/// A body of X4's: only what names something.
static BODY: Cell<[u8; 0x10d]> = Cell::new([0; 0x10d]);
/// A boundary's table: the volume at +0xa8.
static BOUNDARY: Cell<[usize; 0xb0 / 8]> = Cell::new([0; 0xb0 / 8]);

/// A boundary's volume: the float behind its table.
extern "C" fn volume(boundary: usize) -> f32 {
    Address::new(boundary + 8).load_plain::<f32>()
}

/// The stand-in for the work: of the reach, the boundary and the place.
extern "C" fn overlap(reach: usize, boundary: usize, place: usize) -> f32 {
    assert_eq!(place, (&raw const PLACE) as usize);
    if let Some([there, go]) = STAYS.with(Cell::get) {
        there.store(true, Release);
        while !go.load(Acquire) {
            std::thread::yield_now();
        }
    }
    let reach = Address::new(reach).load_plain::<f32>();
    reach * Address::new(boundary + 8).load_plain::<f32>() / 3.0 + ASIDE.with(Cell::get)
}

/// Memory as X4's SMem gives it, with what was in it.
extern "C" fn allocate(size: usize, _: u64, _: u64, _: u64, alignment: u32) -> usize {
    assert_eq!((size, alignment), (0x28, 0x10));
    let block = CBlock::<u8>::allocate(size).expect("memory");
    block.with_mut(|bytes| bytes.fill(0xee));
    block.as_ptr() as usize
}

/// X4's post.
extern "C" fn post(probe: usize, event: usize, time: f64) {
    POSTED.with(|posted| posted.borrow_mut().push((probe, event, time)));
}

/// What a scan's object names: the region's ID, the boundary, the reach (a float), and the probe at +0xc0.
struct Object {
    /// The object.
    words: Box<[u64; 26]>,
    /// The boundary: its table, its volume.
    _boundary: Box<[u64; 2]>,
}

impl Object {
    /// A scan of region `id`, which is `size` large, for `probe`, which reaches `reach`.
    fn new(id: u64, size: f32, reach: f32, probe: u64) -> Self {
        let mut table = [0usize; 0xb0 / 8];
        table[0xa8 / 8] = volume as *const () as usize;
        BOUNDARY.set(table);
        let boundary = Box::new([BOUNDARY.as_ptr() as u64, u64::from(size.to_bits())]);
        let mut words = Box::new([0u64; 26]);
        words[0] = id;
        words[1] = boundary.as_ptr() as u64;
        words[2] = u64::from(reach.to_bits());
        words[24] = probe;
        Self { words, _boundary: boundary }
    }

    /// Its address.
    fn at(&self) -> Address {
        Address::new(self.words.as_ptr() as usize)
    }
}

/// A thread's X4 block: the test's own.
struct Block(Box<[u64; 512]>);

impl Block {
    /// One that says a game time and dice of its own.
    fn new() -> Self {
        Self(Box::new([0x4040_4040_4040_4040; 512]))
    }

    /// Its address.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
}

/// The instruction at `at` of the body names `what`.
fn name(body: &mut [u8; 0x10d], at: usize, instruction: &[u8], what: usize) {
    let end = at + instruction.len() + 4;
    let far = what.wrapping_sub(BODY.as_ptr() as usize + end) as isize;
    body[at..at + instruction.len()].copy_from_slice(instruction);
    body[end - 4..end].copy_from_slice(&i32::try_from(far).expect("near").to_le_bytes());
}

/// X4's side, read out of a body that names the stand-ins. One body for all tests: they write the same.
fn parts() -> Parts {
    let mut body = [0xcc; 0x10d];
    name(&mut body, 0x28, &[0x0f, 0x2f, 0x0d], (&raw const LEAST) as usize);
    name(&mut body, 0x42, &[0x4c, 0x8d, 0x05], (&raw const PLACE) as usize);
    name(&mut body, 0x5c, &[0xe8], overlap as *const () as usize);
    name(&mut body, 0x9f, &[0xe8], allocate as *const () as usize);
    name(&mut body, 0xc8, &[0x48, 0x8d, 0x05], (&raw const TABLE) as usize);
    name(&mut body, 0xed, &[0xe8], post as *const () as usize);
    BODY.set(body);
    Parts::of_body(Address::new(BODY.as_ptr() as usize)).expect("a body")
}

/// The events posted on this thread since the last look.
fn posted() -> Vec<(usize, usize, f64)> {
    POSTED.with(|posted| core::mem::take(&mut *posted.borrow_mut()))
}

/// An event as the probe reads it: table, count of users, region, number.
fn event(at: usize) -> (usize, u32, u64, f32) {
    let event = Address::new(at);
    (
        event.load_plain::<usize>(),
        event.offset(8).load_plain::<u32>(),
        event.offset(0x18).load_plain::<u64>(),
        event.offset(EVENT_PART).load_plain::<f32>(),
    )
}

/// The number X4's own body would give `size` and `reach`.
fn x4s(size: f32, reach: f32) -> f32 {
    reach * size / 3.0 / size
}

#[test]
fn another_body_is_refused() {
    let other = [0x90u8; 0x10d];
    assert!(Parts::of_body(Address::new(other.as_ptr() as usize)).is_none());
}

#[test]
fn events_stand_where_they_always_stood_and_get_x4s_numbers() {
    let (parts, block, scans) = (parts(), Block::new(), Scans::<4>::new());
    let objects = [(11, 5.0, 0.3), (12, 9.0, 0.7), (13, 0.7, 1.9)]
        .map(|(id, size, reach)| (id, size, reach, Object::new(id, size, reach, 100 + id)));
    for (i, (.., object)) in objects.iter().enumerate() {
        assert_eq!(scans.ask(&parts, object.at(), 5, false), Asked::Place(i));
    }
    let events = posted();
    assert_eq!(scans.under_way(), 3);
    for ((probe, at, time), (id, ..)) in events.iter().zip(&objects) {
        assert_eq!(
            (*probe as u64, time.to_bits()),
            (100 + id, 0),
            "in the order of the requests, due at once"
        );
        assert_eq!(event(*at), ((&raw const TABLE) as usize, 0, *id, 0.0));
        assert_eq!(Address::new(at + 0x10).load_plain::<u64>(), 0, "the post fills in whose it is");
    }
    // the job threads come in another order, and to one of them not at all
    scans.ahead(&parts, 2, block.at());
    scans.ahead(&parts, 0, block.at());
    scans.ahead(&parts, 0, block.at());
    scans.ahead(&parts, 77, block.at());
    for ((_, at, _), (id, size, reach, _)) in events.iter().zip(&objects) {
        scans.read(&parts, Address::new(*at), block.at(), false);
        let (_, users, region, part) = event(*at);
        assert_eq!((users, region, part.to_bits()), (0, *id, x4s(*size, *reach).to_bits()));
    }
    let counts = &scans.counts;
    let seen = [&counts.asked, &counts.ahead, &counts.here, &counts.dropped, &counts.failed];
    assert_eq!(seen.map(|count| count.load(Relaxed)), [3, 2, 1, 0, 0]);
    assert_eq!(scans.under_way(), 0);
    assert!(
        block.0.iter().all(|&word| word == 0x4040_4040_4040_4040),
        "the thread's own time and dice are back"
    );
}

#[test]
fn a_region_too_small_gets_no_event() {
    let (parts, scans) = (parts(), Scans::<4>::new());
    for (size, asked) in [(0.5e-4, Asked::Nothing), (f32::NAN, Asked::Nothing), (-1.0e-4, Asked::Place(0))] {
        let object = Object::new(1, size, 1.0, 2);
        assert_eq!(scans.ask(&parts, object.at(), 0, false), asked);
        assert_eq!(posted().len(), usize::from(asked != Asked::Nothing));
    }
    assert_eq!((scans.counts.small.load(Relaxed), scans.under_way()), (2, 1));
}

#[test]
fn no_place_no_event() {
    let (parts, block, scans) = (parts(), Block::new(), Scans::<2>::new());
    let object = Object::new(1, 2.0, 1.0, 2);
    let asked = [(); 3].map(|()| scans.ask(&parts, object.at(), 0, false));
    assert_eq!(asked, [Asked::Place(0), Asked::Place(1), Asked::Full]);
    assert_eq!((posted().len(), scans.counts.full.load(Relaxed)), (2, 1), "the third runs as before");
    scans.finish_all(&parts, block.at(), false);
    assert_eq!((scans.under_way(), scans.counts.here.load(Relaxed)), (0, 2));
    assert_eq!(scans.ask(&parts, object.at(), 0, false), Asked::Place(0));
}

#[test]
fn an_event_that_ends_takes_its_scan_with_it() {
    let (parts, block, scans) = (parts(), Block::new(), Scans::<4>::new());
    let object = Object::new(1, 2.0, 1.0, 2);
    for _ in 0..2 {
        scans.ask(&parts, object.at(), 0, false);
    }
    let events = posted();
    scans.ahead(&parts, 1, block.at());
    for (i, (_, at, _)) in events.iter().enumerate() {
        scans.end(Address::new(*at));
        assert_eq!(event(*at).3, 0.0, "nothing is written into it any more");
        assert_eq!(scans.counts.dropped.load(Relaxed), i as u64 + 1);
        scans.end(Address::new(*at)); // not one of ours now
    }
    scans.ahead(&parts, 0, block.at()); // the job comes late
    scans.finish_all(&parts, block.at(), false);
    let counts = &scans.counts;
    assert_eq!([&counts.ahead, &counts.here, &counts.dropped].map(|count| count.load(Relaxed)), [1, 0, 2]);
    assert_eq!(scans.under_way(), 0);
}

#[test]
fn the_comparison_sees_another_answer_and_keeps_the_asking_threads() {
    let (parts, block, scans) = (parts(), Block::new(), Scans::<4>::new());
    let object = Object::new(1, 2.0, 1.0, 2);
    for aside in [0.0, 0.5] {
        scans.ask(&parts, object.at(), 0, true);
        let (_, at, _) = posted()[0];
        ASIDE.with(|own| own.set(aside));
        scans.ahead(&parts, 0, block.at());
        ASIDE.with(|own| own.set(0.0));
        scans.read(&parts, Address::new(at), block.at(), true);
        assert_eq!(event(at).3.to_bits(), x4s(2.0, 1.0).to_bits());
    }
    assert_eq!((scans.counts.compared.load(Relaxed), scans.counts.apart.load(Relaxed)), (2, 1));
}

#[test]
fn a_job_thread_that_does_not_come_back_costs_time_only() {
    static FLAGS: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
    let (parts, block, scans) = (parts(), Block::new(), Scans::<4>::new());
    let object = Object::new(1, 2.0, 1.0, 2);
    scans.ask(&parts, object.at(), 0, false);
    let (_, at, _) = posted()[0];
    std::thread::scope(|scope| {
        let (parts, scans) = (&parts, &scans);
        scope.spawn(move || {
            STAYS.with(|stays| stays.set(Some(&FLAGS)));
            scans.ahead(parts, 0, Block::new().at());
        });
        while !FLAGS[0].load(Acquire) {
            std::thread::yield_now();
        }
        scans.read(parts, Address::new(at), block.at(), false);
        assert_eq!(event(at).3.to_bits(), x4s(2.0, 1.0).to_bits());
        assert_eq!((scans.counts.lost.load(Relaxed), scans.under_way()), (1, 0));
        FLAGS[1].store(true, Release); // and comes back after all
    });
    assert_eq!(scans.ask(&parts, object.at(), 0, false), Asked::Place(1), "its place is used no more");
    scans.finish_all(&parts, block.at(), false);
    assert_eq!((scans.under_way(), scans.counts.failed.load(Relaxed)), (0, 0));
}

#[test]
fn many_job_threads_give_the_same_as_none() {
    let (parts, scans) = (parts(), Scans::<256>::new());
    let block = Block::new();
    let objects: Vec<_> =
        (0..256u16).map(|i| Object::new(u64::from(i), 1.0 + f32::from(i), 0.37, 9)).collect();
    for object in &objects {
        scans.ask(&parts, object.at(), 0, false);
    }
    let events = posted();
    std::thread::scope(|scope| {
        for worker in 0..4 {
            let (parts, scans) = (&parts, &scans);
            scope.spawn(move || {
                let block = Block::new();
                for i in 0..256 {
                    scans.ahead(parts, (i * 7 + worker * 31) % 256, block.at());
                }
            });
        }
        for (i, (_, at, _)) in (0..256u16).zip(&events) {
            scans.read(&parts, Address::new(*at), block.at(), false);
            assert_eq!(event(*at).3.to_bits(), x4s(1.0 + f32::from(i), 0.37).to_bits());
        }
    });
    let counts = &scans.counts;
    assert_eq!(counts.ahead.load(Relaxed) + counts.here.load(Relaxed), 256, "each once");
    assert_eq!((scans.under_way(), counts.failed.load(Relaxed)), (0, 0));
}
