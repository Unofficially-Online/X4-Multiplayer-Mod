//! The world reads of the UI move that do not go through Lua (mode 2), three places in all:
//! - the target messages (`PUMP`, X4's own first part of the UI move): run by the main thread in `publish`, skipped by
//!   the helper;
//! - the world transforms of the elements a scene is anchored to (`ANCHOR`): asked ahead by walking the same list the
//!   scene pass walks;
//! - the camera the scenes follow: X4 keeps it behind one pointer only the scene pass reads. That pointer names an
//!   object of ours that answers from the copy on the helper and asks X4's camera everywhere else.
use core::sync::atomic::{
    AtomicBool, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{component, universe};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub, swap_entry};
use x4::{Address, Cell, image};

use super::wall;

/// The UI controller's move: its first part, the target messages, called with their owner.
static PUMP: Fact = Fact::new(0xb3_bb2d, &[], None, 0xae_9880, SiteKind::Call, 0);
/// The scene pass: the world transform of an anchor's element.
static ANCHOR: Fact = Fact::new(0xb3_6930, &[], None, 0x3d_de10, SiteKind::Call, 0);
/// X4's load of the pointer to the camera the scenes follow (`mov rcx,[rip+d]`).
const CAMERA: (u32, [u8; 3]) = (0xb2_bb26, [0x48, 0x8b, 0x0d]);
/// Where that pointer lies, found by `install`.
static CAMERA_AT: AtomicUsize = AtomicUsize::new(0);

/// The universe's player entity and that entity's first parent.
const PLAYER: [usize; 2] = [0x3c8, 0x778];
/// Parents looked at.
const DEPTH: usize = 32;
/// The class of a room.
const ROOM: i32 = 0x57;

/// UI controller: the scenes' owner.
const SCENES: usize = 0x10;
/// UI controller: the target messages' owner.
const TARGETS: usize = 0x18;
/// Scenes' owner: its list of scenes (first, end).
const LIST: usize = 0x2e0;
/// A scene: its anchors (first, end), 0x38 bytes each, the element at +0x28.
const ANCHORS: usize = 0xe8;
/// A scene: it is anchored, and follows its anchors now (two bytes, both not 0).
const ANCHORED: usize = 0x100;
/// Bytes of one anchor.
const ANCHOR_BYTES: usize = 0x38;
/// An anchor's element.
const ELEMENT: usize = 0x28;
/// Scenes and anchors looked at, against a list being something else.
const MANY: usize = 4096;

/// The target messages' part.
type Pump = extern "C" fn(Address);
/// Element, its 4x4 transform to fill, the space, a flag.
type Transform = extern "C" fn(Address, Address, Address, u32);
/// The camera: a float.
type AskFloat = extern "C" fn(Address) -> f32;
/// The camera: three floats of the view (flag: which one).
type AskView = extern "C" fn(Address, u32) -> Address;

/// Our two call sites.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The jumps to our functions; kept across sessions.
static STUBS: [Cell<Option<Stub<4096>>>; 2] = [const { Cell::new(None) }; 2];
/// The main thread ran the target messages for the next UI move.
static PUMPED: AtomicBool = AtomicBool::new(false);

/// Anchored elements answered ahead at most.
const ELEMENTS: usize = 256;
/// Element (0 none) and its transform.
static MATRICES: [Cell<(usize, [u64; 8])>; ELEMENTS] = [const { Cell::new((0, [0; 8])) }; ELEMENTS];
/// Elements answered ahead now.
static KNOWN: AtomicUsize = AtomicUsize::new(0);

/// X4's camera behind ours, 0 none.
static BEHIND: AtomicUsize = AtomicUsize::new(0);
/// Its floats (slots 0, 1 and 4) as bits.
static FLOATS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Its views: slot 2 then slot 3, each for flag 0 and 1; three floats and room.
static VIEWS: [Cell<[u64; 2]>; 4] = [const { Cell::new([0; 2]) }; 4];

/// Anchors and cameras answered from the copy on the helper.
pub(super) static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Anchors the helper had to wait for.
pub(super) static UNKNOWN: AtomicU64 = AtomicU64::new(0);

/// The helper runs a job and the world is not lent to it.
fn apart() -> bool {
    wall::on_helper() && !wall::lent()
}

// ---- The target messages ----

/// X4's call of its target messages inside the UI move.
extern "C" fn pump(owner: Address) {
    if wall::on_helper() && PUMPED.swap(false, Acquire) {
        return;
    }
    wall::need();
    if let Some(run) = image::address(PUMP.target).as_c_fn::<Pump>() {
        run(owner);
    }
    super::pumped();
}

// ---- The anchors ----

/// X4's transform of `element`.
fn transform(element: Address, out: Address, space: Address, flag: u32) {
    if let Some(run) = image::address(ANCHOR.target).as_c_fn::<Transform>() {
        run(element, out, space, flag);
    }
}

/// X4's scene pass asks where an anchor's element is.
extern "C" fn anchor(element: Address, out: Address, space: Address, flag: u32) {
    if apart() {
        let known = MATRICES[..KNOWN.load(Acquire)].iter().find(|place| place.get().0 == element.value());
        if let Some(place) = known {
            GIVEN.fetch_add(1, Relaxed);
            return out.store_plain(place.get().1);
        }
        UNKNOWN.fetch_add(1, Relaxed);
        wall::need();
    }
    transform(element, out, space, flag);
}

/// The range of a list whose first and end pointers lie at `at`.
fn list(at: Address, bytes: usize) -> impl Iterator<Item = Address> {
    let [first, end] = at.load_plain::<[usize; 2]>();
    let count = (end.wrapping_sub(first) / bytes).min(MANY);
    (0..if first == 0 { 0 } else { count }).map(move |i| Address::new(first + i * bytes))
}

/// The player's entity's first parent, NULL without a player.
pub(super) fn player_parent() -> Address {
    let mut at = image::address(universe::global::INSTANCE.rva).load_plain::<Address>();
    for offset in PLAYER {
        if at.is_null() {
            break;
        }
        at = at.offset(offset).load_plain::<Address>();
    }
    at
}

/// `first` and its parents.
pub(super) fn parents(first: Address) -> impl Iterator<Item = Address> {
    // the successor is asked for before the parent is handed out: nothing may be read behind the last one
    let alive = |at: Address| Some(at).filter(|at| !at.is_null());
    let next = move |at: &Address| alive(at.offset(component::PARENT.offset).load_plain::<Address>());
    core::iter::successors(alive(first), next).take(DEPTH)
}

/// The global X4's 7-byte instruction at `load` (REX, opcode, ModRM as given) refers to.
pub(super) fn global((load, code): (u32, [u8; 3])) -> Option<Address> {
    let at = image::address(load);
    if at.read::<[u8; 3]>()? != code {
        return None;
    }
    let distance = at.offset(3).read::<i32>()?;
    Some(Address::new(at.offset(7).value().wrapping_add_signed(distance as isize)))
}

/// The 4x4 unit transform X4 starts from.
const UNIT: [u64; 8] = {
    let one = 0x3f80_0000u64;
    [0, 0, one, 0, one << 32, 0, 0, one]
};

/// Main thread: the transforms of every element the scenes are anchored to, in X4's own space for them.
fn ask_anchors(controller: Address) {
    let mut known = 0;
    // as the scene pass finds it: the room the player is in
    let space = parents(player_parent())
        .find(|at| at.component().and_then(|c| c.is_class_live(ROOM)).unwrap_or(false))
        .unwrap_or(Address::NULL);
    let scenes = controller.offset(SCENES).load_plain::<Address>();
    if !scenes.is_null() {
        for scene in list(scenes.offset(LIST), 8).map(|place| place.load_plain::<Address>()) {
            if scene.offset(ANCHORED).load_plain::<[u8; 2]>().contains(&0) {
                continue;
            }
            for anchor in list(scene.offset(ANCHORS), ANCHOR_BYTES) {
                let element = anchor.offset(ELEMENT).load_plain::<Address>();
                if element.is_null() || known == ELEMENTS {
                    continue;
                }
                let mut matrix = UNIT;
                transform(element, Address::new(matrix.as_mut_ptr() as usize), space, 0);
                MATRICES[known].set((element.value(), matrix));
                known += 1;
            }
        }
    }
    KNOWN.store(known, Release);
}

// ---- The camera ----

/// Function `slot` of X4's camera.
fn behind<F: x4::facts::CFn>(slot: usize) -> Option<(Address, F)> {
    let camera = Address::new(BEHIND.load(Acquire));
    if camera.is_null() {
        return None;
    }
    let function = camera.load_plain::<Address>().offset(8 * slot).load_plain::<Address>();
    Some((camera, function.as_c_fn::<F>()?))
}

/// A float of X4's camera (`slot`), kept at `place`.
fn float(slot: usize, place: usize) -> f32 {
    if apart() {
        GIVEN.fetch_add(1, Relaxed);
        return f32::from_bits(FLOATS[place].load(Relaxed) as u32);
    }
    behind::<AskFloat>(slot).map_or(0.0, |(camera, ask)| ask(camera))
}

/// A view of X4's camera (`slot` 2 or 3), kept for both flags.
fn view(slot: usize, flag: u32) -> Address {
    let kept = &VIEWS[2 * (slot - 2) + usize::from(flag & 0xff != 0)];
    if !apart()
        && let Some((camera, ask)) = behind::<AskView>(slot)
    {
        return ask(camera, flag);
    }
    Address::new(core::ptr::from_ref(kept) as usize)
}

/// Slot 0.
extern "C" fn float_0(_: Address) -> f32 {
    float(0, 0)
}
/// Slot 1.
extern "C" fn float_1(_: Address) -> f32 {
    float(1, 1)
}
/// Slot 2.
extern "C" fn view_2(_: Address, flag: u32) -> Address {
    view(2, flag)
}
/// Slot 3.
extern "C" fn view_3(_: Address, flag: u32) -> Address {
    view(3, flag)
}
/// Slot 4.
extern "C" fn float_4(_: Address) -> f32 {
    float(4, 2)
}

/// Our camera's function table, filled by `install`.
static TABLE: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];
/// Our camera: the pointer to its table.
static OURS: AtomicUsize = AtomicUsize::new(0);

/// Our camera's address.
fn ours() -> Address {
    Address::new(core::ptr::from_ref(&OURS) as usize)
}

/// Main thread: our camera in front of X4's, and what X4's says now.
fn ask_camera() {
    let place = Address::new(CAMERA_AT.load(Acquire));
    let now = place.load_plain::<Address>();
    if now != ours() {
        BEHIND.store(now.value(), Release);
        if !now.is_null() {
            place.store_plain(ours());
        }
    }
    for (kept, slot) in FLOATS.iter().zip([0, 1, 4]) {
        if let Some((camera, ask)) = behind::<AskFloat>(slot) {
            kept.store(u64::from(ask(camera).to_bits()), Relaxed);
        }
    }
    for (i, kept) in VIEWS.iter().enumerate() {
        if let Some((camera, ask)) = behind::<AskView>(2 + i / 2) {
            let at = ask(camera, (i % 2) as u32);
            if !at.is_null() {
                kept.set([at.load_plain::<u64>(), u64::from(at.offset(8).load_plain::<u32>())]);
            }
        }
    }
}

// ---- All of it ----

/// Main thread, before a job for `controller` (X4's UI controller as its move gets it) starts.
pub(super) fn publish(controller: Address) {
    if !SITES.iter().all(Site::installed) {
        return;
    }
    if let Some(run) = image::address(PUMP.target).as_c_fn::<Pump>() {
        run(controller.offset(TARGETS).load_plain::<Address>());
    }
    PUMPED.store(true, Release);
    ask_anchors(controller);
    ask_camera();
}

/// Point one call at ours.
fn take(i: usize, fact: &'static Fact, hook: Code) -> bool {
    take_call(&SITES[i], &STUBS[i], fact, hook)
}

/// Point X4's call `fact` at `hook` through a jump of ours.
pub(super) fn take_call(
    site: &Site,
    kept: &Cell<Option<Stub<4096>>>,
    fact: &'static Fact,
    hook: Code,
) -> bool {
    site.aim_call(fact, c"pipe_copy_scene", None);
    let stub = kept.get().or_else(|| Stub::near(fact, hook, |code| site.reaches(code)));
    let Some(stub) = stub else { return false };
    kept.set(Some(stub));
    site.aim_call(fact, c"pipe_copy_scene", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// Verify: X4's call of the target messages alone, so that the answers are made behind them, as `publish` does.
pub(super) fn watch() -> bool {
    take(0, &PUMP, Code::of(pump as Pump))
}

/// Both calls ours, our camera ready.
pub(super) fn install() -> bool {
    let Some(camera) = global(CAMERA) else { return false };
    CAMERA_AT.store(camera.value(), Release);
    let table = [
        Code::of(float_0 as AskFloat),
        Code::of(float_1 as AskFloat),
        Code::of(view_2 as AskView),
        Code::of(view_3 as AskView),
        Code::of(float_4 as AskFloat),
    ];
    for (place, code) in TABLE.iter().zip(table) {
        place.store(code.address().value(), Relaxed);
    }
    OURS.store(core::ptr::from_ref(&TABLE) as usize, Release);
    take(0, &PUMP, Code::of(pump as Pump)) && take(1, &ANCHOR, Code::of(anchor as Transform)) || {
        restore();
        false
    }
}

/// X4's calls and camera back.
pub(super) fn restore() -> bool {
    let place = Address::new(CAMERA_AT.load(Acquire));
    let behind = Address::new(BEHIND.load(Acquire));
    if !place.is_null() && !behind.is_null() && place.load_plain::<Address>() == ours() {
        let _ = swap_entry(place, ours(), behind);
    }
    SITES.iter().fold(true, |ok, site| ok & (!site.installed() || site.restore()))
}
