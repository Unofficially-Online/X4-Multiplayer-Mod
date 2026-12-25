//! A camera with no space above it: X4 answers "not on screen" instead of reading address 0.
//!
//! Every place on the screen that the interface asks for (target boxes, icons, messages, the flight marker: 0x97af10;
//! the aim marker: 0x97b8f0) starts at the component this PC's camera hangs on and climbs its published parents to the
//! space above it, a zone or a sector. When the climb ends without one, X4 goes on with nothing: 0x97b5d0 asks for the
//! place of nothing in the camera's component and reads address 0. X4 has a way out, "not on screen", for a camera
//! whose component is not in the universe, but it goes by that component's mark, and a player on foot, whom we take off
//! the tree of parents, keeps the mark (`pilot_foot_body`). Reported from a session: player 2 on foot, 9,000 steps
//! in.
//!
//! The cure stands where the climb has ended with nothing, so a climb that finds its space does not come here. The
//! answer is X4's "not on screen", by the function's own end. The position is 0: most callers read it whatever the
//! answer is, and X4's own way out leaves there what lay on the stack. Only the picture asks here; nothing of the
//! simulation is written, and what is read goes into the status row only: what the camera hung on, and whether its live
//! parents still lead to a space (then the published ones were not whole).
//!
//! The third place (0x983b82) is where the camera's block of a picture is made. It carries the last picture's zone over
//! into the space above the camera (0x983a00), and with none above it reads address 0 too: in the very step in which
//! the camera moved, for the target boxes' rectangles (0x97a6e0). It now goes X4's own way for a camera that holds no
//! zone yet. This runs in every picture, on any thread: two instructions more.
//!
//! A cure, so no switch: in from a session's first step to its end. Code that is not X4's stays as it is
//! (`sg_state` 2).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{camera, component, thread_state, universe};
use x4::guard::{self, Filter};
use x4::hook::Code;
use x4::patch::{self, Answer, CodePage, Entry, StubBytes};
use x4::{Address, Cell, Row, gate, image, tls};

mod view_player;

/// One of X4's two climbs.
struct Climb {
    /// X4's code round it, the same in both builds: the entry, where the arguments are kept, the 16 bytes with `site`,
    /// the function's end.
    code: [(u32, [u8; 16]); 4],
    /// Behind the climb that found nothing: rbx is 0, no reference is held. Five bytes, never run into from elsewhere.
    site: u32,
    /// The camera into rcx, the place of the answer's position into rdx.
    load: [u8; 6],
    /// Ours.
    ours: Ours,
}

/// The camera, the position.
type Ours = extern "C" fn(usize, usize);
/// Our stubs.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 256;
/// The most bytes of one.
const ROOM: usize = 192;
/// `xor eax, eax`: not on screen.
const NOT_ON_SCREEN: [u8; 2] = [0x31, 0xc0];

/// The place of a thing on the screen, and the aim marker's.
const CLIMBS: [Climb; 2] = [
    Climb {
        code: [
            (0x97_af10, *b"\x48\x8b\xc4\x48\x89\x58\x10\x48\x89\x70\x18\x48\x89\x78\x20\x55"),
            (0x97_af4d, *b"\x4d\x8b\xe9\x49\x8b\xf8\x4c\x8b\xe2\x4c\x8b\xf1\x33\xf6\x89\xb5"),
            (0x97_b0b0, *b"\xbf\x44\x8d\x43\x02\x48\x8b\xc6\x48\x89\x74\x24\x38\x48\x8b\xde"),
            (0x97_b58d, *b"\x4c\x8d\x9c\x24\x00\x02\x00\x00\x49\x8b\x5b\x38\x49\x8b\x73\x40"),
        ],
        site: 0x97_b0b5,
        load: [0x49, 0x8b, 0xce, 0x49, 0x8b, 0xd4], // mov rcx, r14; mov rdx, r12
        ours: thing,
    },
    Climb {
        code: [
            (0x97_b8f0, *b"\x48\x89\x5c\x24\x10\x48\x89\x6c\x24\x18\x48\x89\x74\x24\x20\x57"),
            (0x97_b90c, *b"\x45\x8b\xf1\x4d\x8b\xf8\x4c\x8b\xe2\x48\x8b\xe9\x33\xff\x89\x7c"),
            (0x97_b990, *b"\x02\x48\x89\x7c\x24\x38\x48\x8b\xdf\x41\xbd\x03\x00\x00\x00\x44"),
            (0x97_ba18, *b"\x4c\x8d\x5c\x24\x40\x49\x8b\x5b\x38\x49\x8b\x6b\x40\x49\x8b\x73"),
        ],
        site: 0x97_b991,
        load: [0x48, 0x8b, 0xcd, 0x49, 0x8b, 0xd4], // mov rcx, rbp; mov rdx, r12
        ours: aim,
    },
];

/// X4's code round the carrying over of the last zone, the same in both builds: the entry, up to the test, the 16 bytes
/// with it, its end.
const CARRY: [(u32, [u8; 16]); 4] = [
    (0x98_3a00, *b"\x48\x8b\xc4\x48\x89\x58\x08\x48\x89\x70\x10\x48\x89\x78\x18\x4c"),
    (0x98_3b70, *b"\x44\x0f\x29\x4d\xa0\x44\x0f\x29\x45\xb0\x44\x0f\x29\x55\xc0\x4d"),
    (0x98_3b80, *b"\x85\xc9\x0f\x84\xa5\x00\x00\x00\x49\x3b\xd9\x0f\x84\x9c\x00\x00"),
    (0x98_3c20, *b"\x24\x60\x45\x0f\xc6\xc0\xea\x44\x0f\x59\x44\x24\x70\x0f\x10\xae"),
];
/// `je` past it when the camera holds no zone, one whole instruction; r9 is that zone, rbx the space above the camera.
const HELD: u32 = 0x98_3b82;
/// Behind it.
const WITH: u32 = 0x98_3b88;
/// Where it goes.
const WITHOUT: u32 = 0x98_3c2d;
/// The sites: `CLIMBS`, then `HELD`.
const SITES: usize = CLIMBS.len() + 1;

/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// Climbs that found nothing, by `CLIMBS`; then zones not carried over into nothing.
static ENDED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// The steps with one; the first and the last of them.
static STEPS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// What the camera hung on in the first and in the last of them, by `HUNG_NAMES`.
static HUNG: [[AtomicU64; HUNG_NAMES.len()]; 2] =
    [const { [const { AtomicU64::new(0) }; HUNG_NAMES.len()] }; 2];
/// `HUNG`'s fields in the row: is it the player's camera; the component's runtime ID and its mark "in the universe";
/// how many parents were published above it, and the last one's runtime ID; its live parents lead to a space.
const HUNG_NAMES: [&str; 6] = ["own", "id", "marked", "parents", "last", "live"];
/// More parents than any component has.
const DEPTH: u64 = 64;
/// A view bank of a camera.
const CAMERA_BANK: usize = 0x2b0;

/// Climb from `from` by `above` until `space`: the last one stood on, how many parents were climbed, and whether it is
/// one.
fn climb(
    from: Address,
    above: impl Fn(Address) -> Address,
    space: impl Fn(Address) -> bool,
) -> (Address, u64, bool) {
    let (mut at, mut parents) = (from, 0);
    loop {
        if at.is_null() || space(at) {
            return (at, parents, !at.is_null());
        }
        let next = above(at);
        if next.is_null() || parents == DEPTH {
            return (at, parents, false);
        }
        at = next;
        parents += 1;
    }
}

/// The index of the view this thread reads, as X4 takes it.
fn view() -> usize {
    let latest = tls::block_load::<u32>(thread_state::VIEW_SELECTOR).unwrap_or(0) != 0;
    let index = if latest {
        &component::global::VIEW_CACHE_LATEST_INDEX
    } else {
        &component::global::VIEW_CACHE_INDEX
    };
    image::load_value::<u32>(index) as usize & 1
}

/// `at` is a zone or a sector, by its own word for it.
fn is_space(at: Address) -> bool {
    let space = component::proposed::CLASS_SPACE as i32;
    at.component().is_some_and(|component| component.is_class_live(space) == Some(true))
}

/// What `camera` hangs on, in the order of `HUNG_NAMES`.
fn hung(camera: Address) -> [u64; HUNG_NAMES.len()] {
    let view = view();
    let on = camera.offset(camera::VIEW_BANKS + view * CAMERA_BANK).load_plain::<Address>();
    if on.is_null() {
        return [0; HUNG_NAMES.len()];
    }
    let id = |at: Address| at.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let published = component::VIEW_CACHE + view * component::VIEW_CACHE_STRIDE;
    let (last, parents, _) = climb(on, |at| at.offset(published).load_plain::<Address>(), is_space);
    let (_, _, live) = climb(on, |at| at.offset(component::PARENT.offset).load_plain::<Address>(), is_space);
    let universe = image::load_value::<Address>(&universe::global::INSTANCE);
    let own = !universe.is_null()
        && universe.offset(universe::proposed::PLAYER_CAMERA).load_plain::<Address>() == camera;
    let marked = on.offset(component::IN_UNIVERSE.offset).load_plain::<u8>();
    [u64::from(own), id(on), u64::from(marked), parents, id(last), u64::from(live)]
}

/// A climb found nothing in step `step`: once a step it is kept what the camera hung on.
fn keep(step: u64, hung: impl FnOnce() -> [u64; HUNG_NAMES.len()]) {
    let [steps, first, last] = &STEPS;
    if last.swap(step, Relaxed) == step && steps.load(Relaxed) != 0 {
        return;
    }
    let nth = steps.fetch_add(1, Relaxed);
    if nth == 0 {
        first.store(step, Relaxed);
    }
    let now = hung();
    for kept in HUNG.iter().skip(usize::from(nth != 0)) {
        for (to, value) in kept.iter().zip(now) {
            to.store(value, Relaxed);
        }
    }
}

/// Climb `which` found nothing above `camera`: the position is 0.
fn nothing(which: usize, camera: usize, position: usize) {
    Address::new(position).store_plain::<[u32; 4]>([0; 4]);
    ENDED[which].fetch_add(1, Relaxed);
    keep(gate::tick(), || {
        guard::catch(Filter::Any, || hung(Address::new(camera))).unwrap_or([0; HUNG_NAMES.len()])
    });
}

/// Of 0x97af10.
extern "C" fn thing(camera: usize, position: usize) {
    nothing(0, camera, position);
}

/// Of 0x97b8f0.
extern "C" fn aim(camera: usize, position: usize) {
    nothing(1, camera, position);
}

/// Site `i` and X4's bytes there.
fn site(i: usize) -> (u32, &'static [u8]) {
    let (at, (start, code), len) = match CLIMBS.get(i) {
        Some(climb) => (climb.site, &climb.code[2], 5),
        None => (HELD, &CARRY[2], (WITH - HELD) as usize),
    };
    (at, &code[(at - start) as usize..][..len])
}

/// The jump from site `i` to its stub, and what is left of X4's instruction as `nop`.
fn jump(page: Page, i: usize) -> Option<[u8; 6]> {
    let rel = patch::rel32(image::address(site(i).0), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let [op, a, b, c, d] = patch::jump_bytes(rel);
    Some([op, a, b, c, d, 0x90])
}

/// A climb's stub: ours called, then X4's own end with "not on screen".
fn stub(climb: &Climb) -> Option<StubBytes<ROOM>> {
    let end = image::address(climb.code[3].0);
    StubBytes::saving(
        &climb.load,
        Code::of::<Ours>(climb.ours),
        Answer::None,
        Entry::Body,
        &NOT_ON_SCREEN,
        end,
    )
}

/// `HELD`'s stub: X4's `je`, then the same for no space above the camera, counted at `count`. No register changes.
fn held(count: usize, with: usize, without: usize) -> [u8; 51] {
    let mut stub = *b"\x74\x15\
        \x48\x85\xdb\x75\x1e\
        \x50\x48\xb8........\xf0\x48\xff\x00\x58\
        \xff\x25\0\0\0\0........\
        \xff\x25\0\0\0\0........";
    // je L; test rbx, rbx; jne W; push rax; mov rax, count; lock inc [rax]; pop rax; L: jmp without; W: jmp with
    for (at, value) in [(10, count), (29, without), (43, with)] {
        stub[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    stub
}

/// The page with the stubs, when X4's code is the code we know.
fn prepare() -> Option<Page> {
    let known = CLIMBS.iter().flat_map(|climb| &climb.code).chain(&CARRY).all(|(at, code)| {
        image::mapped(*at) && image::address(*at).read::<[u8; 16]>().as_ref() == Some(code)
    });
    if !known {
        return None;
    }
    let page = Page::near(&x4::data::player_controller::proposed::function::GET_TRANSFORM, |page| {
        (0..SITES).all(|i| jump(page, i).is_some())
    })?;
    let count = core::ptr::from_ref(&ENDED[CLIMBS.len()]) as usize;
    let held = held(count, image::address(WITH).value(), image::address(WITHOUT).value());
    let written =
        page.write(|writer| {
            CLIMBS.iter().enumerate().all(|(i, climb)| {
                stub(climb).is_some_and(|stub| writer.copy(i as u32 * STRIDE, stub.bytes()))
            }) && writer.copy(CLIMBS.len() as u32 * STRIDE, &held)
        });
    written.then_some(page)
}

/// All sites, X4's bytes for ours or back; false: at least one was neither. Each is one write inside 16 bytes, and no
/// thread stands in one: without the cure nobody comes back from a climb's, and `HELD` is one instruction.
fn swap(page: Page, on: bool) -> bool {
    let base = Address::new(image::base() as usize);
    (0..SITES).fold(true, |ok, i| {
        jump(page, i).is_some_and(|ours| {
            let (at, x4) = site(i);
            let ours = &ours[..x4.len()];
            let (from, to) = if on { (x4, ours) } else { (ours, x4) };
            patch::swap_block(base, at, from, to)
        }) && ok
    })
}

/// A step begins (frame thread): the cure is in from the first one.
pub(crate) fn step_begin() {
    view_player::step_begin();
    if STATE.load(Relaxed) != 0 {
        return;
    }
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let all = page.is_some_and(|page| swap(page, true));
    if let (false, Some(page)) = (all, page) {
        swap(page, false); // those that were taken
    }
    STATE.store(if all { 1 } else { 2 }, Relaxed);
}

/// X4's bytes back (the gate's stop).
pub(crate) fn restore() -> bool {
    let view = view_player::restore();
    (STATE.swap(0, Relaxed) != 1 || PAGE.get().is_some_and(|page| swap(page, false))) && view
}

/// Fields of the `PERF_ENGINE` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    view_player::fields(row);
    row.uint("sg_state", STATE.load(Relaxed));
    row.key("sg_ended")
        .append_u64(ENDED[0].load(Relaxed))
        .append_text("/")
        .append_u64(ENDED[1].load(Relaxed))
        .append_text("/")
        .append_u64(ENDED[2].load(Relaxed));
    if STEPS[0].load(Relaxed) == 0 {
        return;
    }
    for (name, n) in ["sg_steps", "sg_first", "sg_last"].into_iter().zip(&STEPS) {
        row.u64(name, n.load(Relaxed));
    }
    for (name, i) in HUNG_NAMES.into_iter().zip(0..) {
        row.key_join("sg_", name).append_u64(HUNG[0][i].load(Relaxed));
        row.append_text("/").append_u64(HUNG[1][i].load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A climb ends at the space, with the last parent when there is none above, and in a ring.
    #[test]
    fn a_climb_ends() {
        // the parents of 1, 2, 3; 9 is a space
        let on = |parents: [usize; 3], from: usize| {
            let (at, n, found) = climb(
                Address::new(from),
                |at| Address::new(parents.get(at.value() - 1).copied().unwrap_or(0)),
                |at| at.value() == 9,
            );
            (at.value(), n, found)
        };
        assert_eq!(on([2, 3, 9], 1), (9, 3, true));
        assert_eq!(on([2, 3, 9], 9), (9, 0, true));
        assert_eq!(on([2, 0, 9], 1), (2, 1, false)); // a chain that is not whole
        assert_eq!(on([0, 3, 9], 1), (1, 0, false)); // a player off the tree
        assert_eq!(on([2, 1, 9], 1), (1, DEPTH, false));
        assert_eq!(on([2, 3, 9], 0), (0, 0, false));
    }

    /// Each site lies whole in its 16 bytes, which one write covers, and starts with the bytes that make rbx 0.
    #[test]
    fn a_site_is_one_write() {
        for climb in &CLIMBS {
            let (start, code) = &climb.code[2];
            assert_eq!(start % 16, 0);
            assert!(climb.site >= *start && climb.site + 5 <= start + 16);
            assert_eq!(code[(climb.site - start) as usize], 0x48);
            assert!(climb.code[3].0 > climb.site && climb.code[3].0 - climb.code[0].0 < 0x800);
        }
        // X4's `je`, whole, to where the stub goes
        let (at, x4) = site(CLIMBS.len());
        assert_eq!((at % 16 + 6 <= 16, x4), (true, &[0x0f, 0x84, 0xa5, 0, 0, 0][..]));
        assert_eq!(WITH + 0xa5, WITHOUT);
        assert!((0..SITES).all(|i| (5..=6).contains(&site(i).1.len())));
    }

    /// The stub of `HELD` jumps to its own two ends.
    #[test]
    fn a_held_zone_has_two_ways() {
        let stub = held(0x1111, 0x2222, 0x3333);
        let end = |at: usize| {
            assert_eq!(stub[at..at + 6], [0xff, 0x25, 0, 0, 0, 0]);
            usize::from_le_bytes(core::array::from_fn(|i| stub[at + 6 + i]))
        };
        assert_eq!((stub[0], end(2 + usize::from(stub[1]))), (0x74, 0x3333));
        assert_eq!((stub[5], end(7 + usize::from(stub[6]))), (0x75, 0x2222));
        assert_eq!(stub[7..10], [0x50, 0x48, 0xb8]);
        assert_eq!(stub[10..18], 0x1111u64.to_le_bytes());
        assert_eq!(stub[18..23], [0xf0, 0x48, 0xff, 0x00, 0x58]); // and on to 0x3333
    }

    /// Each step is kept once, the first and the last one stay.
    #[test]
    fn a_step_is_kept_once() {
        for step in [7, 7, 8, 9, 9] {
            keep(step, || [step; HUNG_NAMES.len()]);
        }
        assert_eq!(STEPS.each_ref().map(|n| n.load(Relaxed)), [3, 7, 9]);
        assert_eq!(HUNG.each_ref().map(|kept| kept[1].load(Relaxed)), [7, 9]);
    }
}
