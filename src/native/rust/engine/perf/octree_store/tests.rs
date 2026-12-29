//! What the store promises: one shape is worked out once, X4 gets an octree of its own with the same content, and X4's
//! code sees a builder it could have made itself.
extern crate std;
use core::sync::atomic::Ordering::Relaxed;
use std::cell::Cell;

use x4::Address;
use x4::crt::CBlock;

use super::shapes::{Asked, Key, ROOM, Shapes, Taken, Ticket};
use super::sleep;
use super::tree::{Tree, X4Side, work_out};

std::thread_local! {
    /// Blocks the stand-in for X4's memory has given and not got back, on this test's thread.
    static LIVE: Cell<i64> = const { Cell::new(0) };
    /// Octrees made by `make` there.
    static MADE: Cell<usize> = const { Cell::new(0) };
}

/// X4's geometry as the part loop reads it: the mesh's handle at +0x30, the name at +0x78.
fn geometry(mesh: u64, name: [u8; 8]) -> [u64; 20] {
    let mut own = [0; 20];
    own[6] = mesh;
    own[15] = u64::from_le_bytes(name);
    own[17] = 8;
    own[18] = 15;
    own
}

/// X4's entry of a part.
fn entry(geometry: &[u64; 20], x: f32) -> [u64; 10] {
    let mut own = [7; 10]; // the unused word too: it must not count
    own[0] = geometry.as_ptr() as u64;
    own[2] = u64::from(x.to_bits());
    own
}

/// The key of `entries` in bounds that begin with `first`.
fn key(entries: &[[u64; 10]], first: u64, flag: u32) -> Key {
    let bounds = [first, 1, 2, 3, 4, 5];
    Key::read(entries.as_ptr() as usize, entries.len() as u32, bounds.as_ptr() as usize, flag).expect("a key")
}

/// Memory as X4's SMem gives it.
extern "C" fn allocate(size: usize, _: u64, _: u64, _: u64, _: u32) -> usize {
    LIVE.set(LIVE.get() + 1);
    CBlock::<u8>::allocate(size).expect("memory").as_ptr() as usize
}

/// Memory as X4's vectors take it: a large block begins with its own address.
extern "C" fn room(size: usize) -> usize {
    if size < 0x1000 {
        return allocate(size, 0, 0, 0, 0);
    }
    let block = allocate(size + 0x27, 0, 0, 0, 0);
    let at = (block + 0x27) & !0x1f;
    Address::new(at - 8).store_plain(block);
    at
}

/// X4's free.
extern "C" fn free(block: usize) {
    LIVE.set(LIVE.get() - 1);
    CBlock::<u8>::from_c(block as *mut u8).expect("a block").free();
}

/// NavOctreeBuilder's stand-in: calls the builder as X4 does, then makes an octree of all it finds in it.
extern "C" fn make(builder: usize) -> usize {
    type Slot = extern "C" fn(usize, usize) -> usize;
    let word = |at: usize| Address::new(builder + at).load_plain::<usize>();
    let call = |slot: usize| Address::new(slot).as_c_fn::<Slot>().expect("a slot");
    let slot = |table: usize, i: usize| call(Address::new(table + i * 8).load_plain::<usize>());
    slot(word(0), 1)(builder, 0);
    assert_eq!(Address::new(word(0) + 16).load_plain::<usize>(), 77, "slot 2 is X4's own");
    // X4 asks these two for every eight cells it has done (0x10944c0); its own table says yes to both.
    assert_eq!(slot(word(0), 3)(builder, 1) & 0xff, 1, "eight full cells become one");
    assert_eq!(slot(word(0), 4)(builder, 1) & 0xff, 1, "eight empty cells go");
    assert_eq!(Address::new(builder + 0x18).load_plain::<f32>().to_bits(), 6.25f32.to_bits());
    // X4's warning names the object.
    let object = word(0x10);
    assert_eq!(Address::new(object + 8).load_plain::<u64>(), 0);
    let part = object + 0x30;
    let named = slot(Address::new(part).load_plain::<usize>(), 4)(part, 0);
    assert_eq!(Address::new(named + 0x10).load_plain::<u64>(), 6);
    let mut text = [0u64; 4];
    let out = text.as_mut_ptr() as usize;
    let table = Address::new(object).load_plain::<usize>();
    assert_eq!(slot(table, 0x12f0 / 8)(object, out), out);
    assert_eq!(text[3], 15);
    // A cell a word of each part, enough parts of them to need a large block, and what the builder leaves behind.
    let mut cells = [0u32; 3 * 500];
    let parts = (word(0x188)..word(0x190)).step_by(0x50).enumerate();
    for (i, at) in parts {
        let geometry = Address::new(at).load_plain::<usize>();
        cells[i * 3] = Address::new(geometry + 0x30).load_plain::<u32>();
        cells[i * 3 + 1] = Address::new(at + 0x10).load_plain::<u32>();
        cells[i * 3 + 2] = Address::new(builder + 0x180).load_plain::<u32>();
        assert_eq!(Address::new(geometry + 0x78 + 0x10).load_plain::<u64>(), 6);
    }
    Address::new(builder + 0x80).store_plain(allocate(64, 0, 0, 0, 0));
    let level = room(0x1200);
    Address::new(builder + 0x90 + 24).store_plain([level, level + 12, level + 0x1200]);
    MADE.set(MADE.get() + 1);
    octree(&cells, Address::new(builder + 0x20).load_plain::<u64>())
}

/// An octree as X4 makes it, with what it leaves unset set to anything.
fn octree(cells: &[u32], origin: u64) -> usize {
    let own = allocate(0x50, 0, 0, 0, 0);
    let begin = room(cells.len() * 4);
    for (i, cell) in cells.iter().enumerate() {
        Address::new(begin + i * 4).store_plain(*cell);
    }
    let end = (begin + cells.len() * 4) as u64;
    let unset = 0xabcd_0000_0000_0000 | LIVE.get() as u64;
    Address::new(own).store_plain([
        unset,
        unset,
        origin,
        9,
        0xffff_ffff_0000_0400,
        begin as u64,
        end,
        end,
        !0xff | 3,
        unset,
    ]);
    own
}

/// X4's side for the tests.
fn side() -> X4Side {
    X4Side { make, fill: 77, allocate, room, free }
}

/// Give X4's octree back as X4 does.
fn drop_octree(octree: usize) {
    let [begin, _, end] = Address::new(octree + 0x28).load_plain::<[usize; 3]>();
    free(if end - begin >= 0x1000 { Address::new(begin - 8).load_plain::<usize>() } else { begin });
    free(octree);
}

/// The input decides: the mesh, the name, the place, the bounds, the flag; not where the parts lie.
#[test]
fn a_shape_is_its_input() {
    static SHAPES: Shapes = Shapes::new();
    let (hull, same_hull) = (geometry(5, *b"hull____"), geometry(5, *b"hull____"));
    let other = [geometry(6, *b"hull____"), geometry(5, *b"wing____")];
    let own = |entries: &[[u64; 10]], first, flag| SHAPES.ask(key(entries, first, flag));
    assert_eq!(own(&[entry(&hull, 1.0)], 0, 0), Asked::New);
    let mut again = entry(&same_hull, 1.0);
    again[1] = 8;
    assert_eq!(own(&[again], 0, 0), Asked::Known);
    assert_eq!(own(&[entry(&hull, 2.0)], 0, 0), Asked::New);
    assert_eq!(own(&[entry(&hull, 1.0)], 1, 0), Asked::New);
    assert_eq!(own(&[entry(&hull, 1.0)], 0, 1), Asked::New);
    assert_eq!(own(&[entry(&other[0], 1.0)], 0, 0), Asked::New);
    assert_eq!(own(&[entry(&other[1], 1.0)], 0, 0), Asked::New);
    assert_eq!(own(&[entry(&hull, 1.0), entry(&hull, 1.0)], 0, 0), Asked::New);
    SHAPES.clear();
    assert_eq!(own(&[entry(&hull, 1.0)], 0, 0), Asked::New);
    SHAPES.clear();
}

/// No parts, or a geometry that is gone: no key, and X4 works the octree out.
#[test]
fn what_cannot_be_read_has_no_key() {
    let bounds = [0u64; 6];
    assert!(Key::read(0, 0, bounds.as_ptr() as usize, 0).is_none());
    let gone = [[0u64; 10]];
    assert!(Key::read(gone.as_ptr() as usize, 1, bounds.as_ptr() as usize, 0).is_none());
}

/// A helper works a shape out with X4's code; every object of that shape gets an octree of its own with X4's content, and
/// all memory goes back where it came from.
#[test]
fn one_shape_is_worked_out_once() {
    static SHAPES: Shapes = Shapes::new();
    let hull = geometry(5, *b"hull____");
    let entries: [[u64; 10]; 400] = core::array::from_fn(|i| entry(&hull, i as f32));
    assert_eq!(SHAPES.ask(key(&entries, 42, 1)), Asked::New);
    let own = key(&entries, 42, 1);
    let ticket = SHAPES.find(&own).expect("a ticket");
    let (begun, its) = SHAPES.begin_next().expect("work");
    assert_eq!(begun, ticket);
    assert!(SHAPES.begin_next().is_none());
    assert_eq!(SHAPES.take(ticket, |_| unreachable!()), Taken::Wait);
    let (live, made) = (LIVE.get(), MADE.get());
    SHAPES.finish(ticket, work_out(&side(), &its));
    assert_eq!((LIVE.get(), MADE.get()), (live, made + 1));
    assert_eq!(SHAPES.bytes(), 6000);
    let mut octrees = [0; 3];
    for octree in &mut octrees {
        let Taken::Copy(own) = SHAPES.take(ticket, |tree| tree.for_x4(&side())) else {
            panic!("no copy");
        };
        *octree = own;
        let head = Address::new(own).load_plain::<[u64; 10]>();
        assert_eq!((head[0], head[2], head[3], head[4], head[8]), (0, 42, 9, 0x400, 3));
        assert_eq!(head[6] - head[5], 6000);
        let cell = Address::new(head[5] as usize + 12 * 399).load_plain::<[u32; 3]>();
        assert_eq!(cell, [5, 399f32.to_bits(), 1]);
    }
    assert!(octrees[0] != octrees[1] && octrees[1] != octrees[2]);
    octrees.into_iter().for_each(drop_octree);
    assert_eq!((LIVE.get(), MADE.get()), (live, made + 1));
    its.free();
    own.free();
    SHAPES.clear();
    assert_eq!(SHAPES.bytes(), 0);
}

/// X4's own call comes first: it works the shape out, no helper begins it, the next object gets a copy. When it could not
/// use the ticket's parts, the shape is forgotten.
#[test]
fn x4_may_be_first() {
    static SHAPES: Shapes = Shapes::new();
    let hull = geometry(5, *b"hull____");
    let own = key(&[entry(&hull, 1.0)], 0, 0);
    SHAPES.ask(key(&[entry(&hull, 1.0)], 0, 0));
    let ticket = SHAPES.find(&own).expect("a ticket");
    assert_eq!(SHAPES.take(ticket, |_| unreachable!()), Taken::Yours);
    assert!(SHAPES.begin_next().is_none());
    SHAPES.finish(ticket, None);
    assert_eq!(SHAPES.find(&own), None);
    SHAPES.ask(own);
    let ticket = SHAPES.begin_next().map(|(ticket, key)| {
        key.free();
        ticket
    });
    let made = octree(&[1, 2, 3], 4);
    SHAPES.finish(ticket.expect("work"), Tree::of_x4(made));
    let same = octree(&[1, 2, 3], 4);
    let apart = octree(&[1, 2, 4], 4);
    for (octree, is) in [(same, true), (apart, false)] {
        let own = Tree::of_x4(octree).expect("an octree");
        assert_eq!(SHAPES.look(ticket.expect("work"), |tree| tree.is(&own)), Some(is));
        own.free();
    }
    [made, same, apart].into_iter().for_each(drop_octree);
    SHAPES.clear();
}

/// A session ends while a helper works: what it brings then goes nowhere.
#[test]
fn a_late_helper_finds_no_slot() {
    static SHAPES: Shapes = Shapes::new();
    let hull = geometry(5, *b"hull____");
    SHAPES.ask(key(&[entry(&hull, 1.0)], 0, 0));
    let (ticket, its) = SHAPES.begin_next().expect("work");
    SHAPES.clear();
    let made = octree(&[1, 2, 3], 4);
    SHAPES.finish(ticket, Tree::of_x4(made));
    drop_octree(made);
    its.free();
    assert_eq!(SHAPES.bytes(), 0);
    assert_eq!(SHAPES.take(ticket, |_| unreachable!()), Taken::Yours);
    assert_eq!(SHAPES.look(Ticket(0), |_| ()), None);
}

/// The session's end gives every octree back and ends the threads; nothing starts them again before the next session,
/// which has threads of its own.
#[test]
fn the_end_leaves_nothing() {
    assert_eq!(super::mode(), super::ON); // with nothing set
    let gone = || (0..500).any(|_| super::RUNNING.load(Relaxed) == 0 || (x4::thread::sleep(10), false).1);
    let hull = geometry(5, *b"hull____");
    let entries = [entry(&hull, 1.0)];
    let bounds = [0u64; 6];
    for _ in 0..2 {
        super::clear();
        assert!(super::helpers());
        // No thread hears of the shape, so none calls X4's code.
        super::SHAPES.ask(key(&entries, 0, 0));
        let (ticket, its) = super::SHAPES.begin_next().expect("work");
        let made = octree(&[1, 2, 3], 4);
        super::SHAPES.finish(ticket, Tree::of_x4(made));
        drop_octree(made);
        its.free();
        assert_eq!(super::SHAPES.bytes(), 12);
        super::end();
        assert_eq!(super::SHAPES.bytes(), 0);
        assert!(gone(), "the threads stay");
        super::offer(entries.as_ptr() as usize, 1, bounds.as_ptr() as usize, 0);
        assert_eq!(super::RUNNING.load(Relaxed), 0);
        assert_eq!(super::take(ticket), 0);
    }
    super::MODE.store(super::UNREAD, Relaxed);
}

/// Full of unfinished shapes nothing is added; a finished one makes room, the one not asked for the longest first.
#[test]
fn room_is_made_by_the_oldest() {
    static SHAPES: Shapes = Shapes::new();
    let hull = geometry(5, *b"hull____");
    let nth = |i: usize| key(&[entry(&hull, i as f32)], 0, 0);
    for i in 0..ROOM {
        assert_eq!(SHAPES.ask(nth(i)), Asked::New);
    }
    assert_eq!(SHAPES.ask(nth(ROOM)), Asked::Full);
    let made = octree(&[1, 2, 3], 4);
    for _ in 0..2 {
        let (ticket, its) = SHAPES.begin_next().expect("work");
        its.free();
        SHAPES.finish(ticket, Tree::of_x4(made));
    }
    drop_octree(made);
    assert_eq!(SHAPES.ask(nth(0)), Asked::Known);
    assert_eq!(SHAPES.ask(nth(ROOM)), Asked::New);
    let found = [0, 1, ROOM].map(|i| {
        let own = nth(i);
        let found = SHAPES.find(&own).is_some();
        own.free();
        found
    });
    assert_eq!(found, [true, false, true]);
    SHAPES.clear();
}

/// X4's loop calls our check, which sleeps only while the file is not there.
#[test]
fn x4_sleeps_only_for_a_file() {
    let code = [0xb9, 1, 0, 0, 0, 0xff, 0x15, 0xca, 0xb3, 0xb2, 0, 0x48, 0x85, 0xdb, 0x75, 0x45];
    let at = Address::new(0x1_4109_6343); // x4_build_table: not an RVA
    let sleep = sleep::target(&code, at).expect("X4's code");
    assert_eq!(sleep.value(), 0x1_41bc_1718); // x4_build_table: not an RVA
    let mut other = code;
    other[13] = 0xc0;
    assert!(sleep::target(&other, at).is_none());
    let page = Address::new(0x1_3fff_0000); // x4_build_table: not an RVA
    let own = sleep::check(page, sleep).expect("in reach");
    assert_eq!(own[..8], [0x48, 0x85, 0xdb, 0x74, 1, 0xc3, 0xff, 0x25]);
    let far = i32::from_le_bytes([own[8], own[9], own[10], own[11]]) as isize;
    assert_eq!((page.value() + 12).wrapping_add_signed(far), sleep.value());
    let from = at.offset(5);
    let call = sleep::call(from, page).expect("in reach");
    // The call ends where X4's own does: a thread that sleeps in it returns there, whoever's bytes stand here then.
    let far = i32::from_le_bytes([call[2], call[3], call[4], call[5]]) as isize;
    assert_eq!((call[0], call[1], (from.value() + 6).wrapping_add_signed(far)), (0x48, 0xe8, page.value()));
    assert!(sleep::check(Address::new(0x7ff0_0000_0000), sleep).is_none()); // x4_build_table: not an RVA
}
