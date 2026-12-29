//! An object's place relative to its parent, changed by a script only behind the running pass (X4MP_V3_SCRIPTS). The
//! pass reads two things of every link of a chain live: the word of its movement controller (which class it is, whose),
//! and through it the place. A new parent waits already (writers.rs), a flight controller made or removed too. Three of
//! X4's functions change that word or the place behind it with none of these: a ship that leaves its dock gets an
//! UndockMovementController while it still hangs there, its flight controller may hand its agent on, an object picked
//! up or put away gets a fixed place or none.
//! 1. The controller set (the objects' virtual function 829): both its calls of X4's setter are ours. The setter's entry
//!    is not: the picture's doors have it (pipe_hud/view_switch.rs). 38 classes (zones, bays, highways) have the setter
//!    itself at 829 and pass our calls by; no script is known to do that while a ship hangs there. The door tells us
//!    of them (`at_the_door`), so that they wait and are counted too while the picture's part is on.
//! 2. The place set (653): a new fixed controller, the old one freed, or the new place written into the one that stands.
//! 3. The controller taken away and freed (the end of an object, one put into a ship's own store).
//!
//! Only the step's thread waits: the UI helper goes through these for things in menus, and the picture waits for it.
//! People, bullets and effects go on: no ship's pass reads one.
//! Rows: pipe_places (changes that came to the guard), pipe_places_free (let on), pipe_places_door (seen by the door
//! alone), the last cause in pipe_wait_by.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, positional};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Frozen, Site, Stub};
use x4::thread::{self, CONTROL};
use x4::{Address, Cell, gate, image};

use super::writers;
use crate::determinism::navigation::path_transforms;

/// SetMovementController(object, controller, the old one freed).
type SetController = extern "C" fn(usize, usize, usize) -> usize;
/// SetLocalTransform(object, place, time): the time in xmm2, all its 8 bytes go on as they came.
type SetPlace = extern "C" fn(usize, usize, f64) -> usize;
/// DropMovementController(object, also while it leaves the universe).
type DropController = extern "C" fn(usize, usize) -> usize;

/// X4's setter of the controller.
const SETTER: u32 = 0x0074_5e00;
/// Its calls in the two functions 829: a ship's and every other object's, a part's of an object.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x006c_d8b9, &[], None, SETTER, SiteKind::Call, 0),
    facts::Site::new(0x0051_b719, &[], None, SETTER, SiteKind::Call, 0),
];
/// The other two functions' entries: `mov rax, rsp`, `mov [rax+8], rbx`; `push rbx`, `sub rsp, 0x20`.
static ENTRIES: [facts::Site; 2] = [
    facts::Site::new(0x0074_6980, &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08], None, 0, SiteKind::Entry, 0),
    facts::Site::new(0x0074_60d0, &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20], None, 0, SiteKind::Entry, 0),
];
/// Jumps to ours and the ways back into X4's.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The way back's place in it.
const BACK: u32 = 32;
/// Tries to find no other thread inside a head.
const ATTEMPTS: u32 = 50;

/// The two calls in X4's code.
static CALL_SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their jumps to ours (kept across sessions).
static STUBS: [Cell<Option<Stub<4096>>>; 2] = [const { Cell::new(None) }; 2];
/// The two entries in X4's code.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Changes of objects no pass reads, while the scripts' pass was due.
static FREE: AtomicU64 = AtomicU64::new(0);
/// Controllers set past our calls, seen by the picture's door.
static DOOR: AtomicU64 = AtomicU64::new(0);
/// The step's thread is in X4's setter through one of our calls.
static INSIDE: AtomicBool = AtomicBool::new(false);

/// Which of the three.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The controller set.
    Controller,
    /// The place set.
    Place,
    /// The controller taken away.
    Gone,
}

/// The object's controller.
fn controller(object: Address) -> Address {
    object.offset(positional::MOVEMENT_CONTROLLER).load_plain()
}

/// A pass may read `object`'s place: it hangs somewhere or flies, and is neither light nor a person.
fn may_be_read(object: Address) -> bool {
    let hangs = !object.offset(component::PARENT.offset).load_plain::<Address>().is_null()
        || path_transforms::has_agent_controller(object);
    hangs
        && !writers::light(object.load_plain::<usize>())
        && path_transforms::is_class(object, class_id::proposed::ENTITY) != Some(true)
}

/// The scripts run beside the pass and this is their thread.
fn asks() -> bool {
    super::beside_scripts() && gate::on_frame_thread() && !writers::in_the_pass()
}

/// The picture's door at the setter's entry, before X4's own (any thread but the UI helper): what came past our calls.
pub(crate) fn at_the_door(object: usize) {
    if asks() && !INSIDE.load(Relaxed) {
        DOOR.fetch_add(1, Relaxed);
        before(Way::Controller, object);
    }
}

/// Before X4's own write: the pass waited for.
fn before(way: Way, object: usize) {
    if !asks() {
        return;
    }
    let object = Address::new(object);
    if way == Way::Gone && controller(object).is_null() {
        return; // nothing there: X4 writes nothing
    }
    if !may_be_read(object) {
        FREE.fetch_add(1, Relaxed);
        return;
    }
    writers::before_place();
}

/// In X4's place, the controller set.
extern "C" fn set_controller(object: usize, new: usize, frees: usize) -> usize {
    before(Way::Controller, object);
    let own = image::address(SETTER).as_c_fn::<SetController>();
    let ours = asks();
    if ours {
        INSIDE.store(true, Relaxed);
    }
    let answer = own.map_or(0, |own| own(object, new, frees));
    if ours {
        INSIDE.store(false, Relaxed);
    }
    answer
}

/// In X4's place, the place set.
extern "C" fn set_place(object: usize, place: usize, time: f64) -> usize {
    before(Way::Place, object);
    back(0).and_then(|at| at.as_c_fn::<SetPlace>()).map_or(0, |own| own(object, place, time))
}

/// In X4's place, the controller taken away.
extern "C" fn drop_controller(object: usize, always: usize) -> usize {
    before(Way::Gone, object);
    back(1).and_then(|at| at.as_c_fn::<DropController>()).map_or(0, |own| own(object, always))
}

/// The way back into X4's function `i`.
fn back(i: u32) -> Option<Address> {
    PAGE.get().and_then(|page| page.address_at(i * STRIDE + BACK))
}

/// The page with a jump to ours and a way back for each entry.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|entry| image::mapped(entry.rva)) {
        return None;
    }
    let page = Page::near(&ENTRIES[0], |page| {
        (0..2).all(|i| {
            SITES[i].aim_entry(&ENTRIES[i], c"pipe_path", page.address_at(i as u32 * STRIDE));
            SITES[i].aimed()
        })
    })?;
    let ours = [Code::of::<SetPlace>(set_place), Code::of::<DropController>(drop_controller)];
    let written = page.write(|writer| {
        ours.into_iter().zip(&ENTRIES).enumerate().all(|(i, (code, entry))| {
            let (start, head) = (i as u32 * STRIDE, entry.original());
            writer.jump(start, code)
                && writer.trampoline(start + BACK, head, image::address(entry.rva).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// `rip` stands behind the first instruction of a head: resumed there after the swap, it would run our jump's middle.
fn inside_head(rip: u64) -> bool {
    ENTRIES.iter().any(|entry| {
        let at = image::address(entry.rva).value() as u64;
        rip > at && rip < at + entry.original().len() as u64
    })
}

/// Every other thread stopped and none of them inside a head; None after `ATTEMPTS` tries.
fn freeze_clear() -> Option<Frozen> {
    for _ in 0..ATTEMPTS {
        let frozen = patch::freeze()?;
        if frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| !inside_head(c.rip()))) {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// The entries ours, or X4's again.
fn swap(on: bool) -> bool {
    if SITES.iter().all(|site| site.installed() == on) {
        return true;
    }
    let Some(frozen) = freeze_clear() else { return false };
    let done = SITES.iter().fold(true, |done, site| {
        let one = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        one && done
    });
    frozen.thaw();
    done
}

/// Call `n` of the setter goes to ours.
fn take_call(n: usize) -> bool {
    let (site, fact) = (&CALL_SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"pipe_path", None);
    let code = Code::of::<SetController>(set_controller);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"pipe_path", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// At the arm of the scripts beside the pass. False: refused; `restore` puts back what was taken.
pub(super) fn arm() -> bool {
    FREE.store(0, Relaxed);
    DOOR.store(0, Relaxed);
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    page.is_some() && swap(true) && take_call(0) && take_call(1)
}

/// At the stop: X4's own again. False: someone else changed one.
pub(super) fn restore() -> bool {
    let calls = CALL_SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back);
    swap(false) && calls
}

/// Not installed, or still ours (the tick check).
pub(super) fn owned() -> bool {
    CALL_SITES.iter().chain(&SITES).all(|site| !site.installed() || site.owned())
}

/// The counts of those let on, and of those the door alone saw.
pub(super) fn counts() -> [&'static AtomicU64; 2] {
    [&FREE, &DOOR]
}
