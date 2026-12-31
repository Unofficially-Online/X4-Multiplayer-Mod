//! A click in the UI may change the player's view (cockpit, external, target, floating): X4 moves the camera and empties
//! its view blocks at once. Beside the walk of that camera the UI helper waits at the door of X4's four functions until
//! the walk has ended (or stands still: the MoveWorker waits for the helper), then it goes on; every other caller passes.
//!
//! The same door stands before three more clicks that write what the walk reads, or may write it:
//! - the import of the colour table (colour-blind option and its strength, a colour profile, "restore defaults" of the
//!   accessibility page): it empties and refills a tree in which the texts of the world look their colours up;
//! - the two Lua calls with which the encyclopedia, the player's page and the custom start build and destroy whole X4
//!   objects for a picture of them: too much code to know what it shares.
//!
//! And before the four that change X4's tree of objects: an object connected to a parent, taken from it, given a place
//! relative to it, that place taken away. A menu, a map or a target element that opens or closes does all four from the
//! UI, without a lock (MEASURED 24 Dec: the child lists, the place and the flags of the same objects the walk goes
//! through). A list that grows moves; the walk would go on in the old one. In a step without such a change nobody waits.
//! The lock the UI holds at that moment is its own, the walk never takes it, so the wait ends (MEASURED).
//!
//! And before one that only reads: the way on foot, which the walk may throw away meanwhile (`foot_way`). And before the
//! six that change the lists of an object's outlines and fills (`outlines`).
//!
//! Every door is a registered site: other modules hash some of these functions, one in every step, and read X4's bytes.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::camera;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Cell, Row, image, os, thread};

use super::{cameras, foot_way, outlines, view_blocks};
use crate::perf::part_lists;
use crate::perf::pipe_path::place_writes;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// The widest of them: a function with six whole-number arguments.
type Switch = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;
/// `mov [rsp+8], rcx`.
const HOME: &[u8] = &[0x48, 0x89, 0x4c, 0x24, 0x08];
/// `mov [rsp+0x10], rbx`.
const SAVE: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x10];
/// `mov [rsp+8], rbx`.
const KEEP: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x08];
/// `mov [rsp+0x18], rbx`.
const LATE: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x18];
/// `mov [rsp+0x20], rsi`.
const SOURCE: &[u8] = &[0x48, 0x89, 0x74, 0x24, 0x20];
/// `mov [rsp+0x20], rbx`.
const LAST: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x20];
/// `mov rax, rsp`; `mov [rax+0x20], r9b`.
const FRAME: &[u8] = &[0x48, 0x8b, 0xc4, 0x44, 0x88, 0x48, 0x20];
/// `mov [rsp+0x18], rbp`.
const BASE: &[u8] = &[0x48, 0x89, 0x6c, 0x24, 0x18];
/// The doors.
const DOORS: usize = MARKS + outlines::DOORS;
/// X4's function and its first whole instructions, five bytes or more, none with a reference in it. One instruction, where
/// other threads may call: none can then stand behind the first one, inside our jump, while the doors go in.
static ENTRIES: [facts::Site; DOORS] = [
    entry(0x9f9fe0, HOME),   // cockpit view
    entry(0x9fa3f0, SAVE),   // external view
    entry(0x9faad0, SAVE),   // target view
    entry(0x9fb120, HOME),   // floating view
    entry(0x1236030, FRAME), // the colour table's import
    entry(0x2c0360, KEEP),   // Lua: CreateObjectInPresentationCluster
    entry(0x2c0e40, KEEP),   // Lua: DestroyPresentationCluster
    entry(0x3d6e50, SAVE),   // Component::ConnectTo
    entry(0x3d8240, BASE),   // an object taken from its parent
    entry(0x745e00, KEEP),   // its place relative to the parent set
    entry(0x744fc0, SAVE),   // an object ended: that place taken away, then the parent
    entry(0x774f50, LATE),   // the way on foot, read for the arrow at the crosshair
    entry(0x5e8f60, SOURCE), // an outline set
    entry(0x5e9320, SOURCE), // a fill set
    entry(0x5e9050, SAVE),   // an outline taken off
    entry(0x5e9410, SAVE),   // a fill taken off
    entry(0x5e9200, LAST),   // the outlines of a monitor that goes on or off
    entry(0x5e95d0, LAST),   // its fills
];
/// The first of them change the view.
const VIEWS: usize = 4;
/// From this one on they change the tree of objects.
const TREE: usize = 7;
/// A place relative to the parent set: a movement controller (`part_lists` wants to know; the scripts' guard beside the path
/// pass asks here too).
const PLACE: usize = 9;
/// This one reads the way on foot.
const WAY: usize = 11;
/// From this one on they change an object's outlines and fills.
const MARKS: usize = 12;

/// A door's fact.
const fn entry(rva: u32, head: &'static [u8]) -> facts::Site {
    facts::Site::new(rva, head, None, 0, SiteKind::Entry, 0)
}

/// The doors in X4's code.
static SITES: [Site; DOORS] = [const { Site::new() }; DOORS];
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// Doors the UI helper went through.
static SWITCHES: AtomicU64 = AtomicU64::new(0);
/// Of them, those that change the tree of objects.
static TREES: AtomicU64 = AtomicU64::new(0);
/// Of them all, those that waited for the walk, and how long.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// See `WAITED`, nanoseconds.
static WAITED_NS: AtomicU64 = AtomicU64::new(0);
/// Of them, those whose patience ended before the walk (must stay 0): the walk waited for something of the helper's.
static GAVE_UP: AtomicU64 = AtomicU64::new(0);
/// A walk takes 2 to 5 ms, one that lays a long way on foot anew a hundred and more (MEASURED 28 Dec); two seconds are a
/// deadlock.
const PATIENCE_NS: u64 = 2_000_000_000;

/// Ours.
fn ours() -> [Code; DOORS] {
    [
        Code::of::<Switch>(switch::<0>),
        Code::of::<Switch>(switch::<1>),
        Code::of::<Switch>(switch::<2>),
        Code::of::<Switch>(switch::<3>),
        Code::of::<Switch>(switch::<4>),
        Code::of::<Switch>(switch::<5>),
        Code::of::<Switch>(switch::<6>),
        Code::of::<Switch>(switch::<7>),
        Code::of::<Switch>(switch::<8>),
        Code::of::<Switch>(switch::<9>),
        Code::of::<Switch>(switch::<10>),
        Code::of::<Switch>(switch::<WAY>),
        Code::of::<Switch>(switch::<MARKS>),
        Code::of::<Switch>(switch::<{ MARKS + 1 }>),
        Code::of::<Switch>(switch::<{ MARKS + 2 }>),
        Code::of::<Switch>(switch::<{ MARKS + 3 }>),
        Code::of::<Switch>(switch::<{ MARKS + 4 }>),
        Code::of::<Switch>(switch::<{ MARKS + 5 }>),
    ]
}

/// The jumps from X4's entries to the page: all of them reach it.
fn aim(page: Page) -> bool {
    (0..DOORS).all(|i| {
        SITES[i].aim_entry(&ENTRIES[i], c"pipe_hud", page.address_at(i as u32 * STRIDE));
        SITES[i].aimed()
    })
}

/// The page with a jump to ours and a trampoline for each door.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|entry| image::mapped(entry.rva)) {
        return None;
    }
    let page = Page::near(&camera::proposed::function::RENDER, aim)?;
    let written = page.write(|writer| {
        ours().into_iter().zip(&ENTRIES).enumerate().all(|(i, (code, entry))| {
            let (start, head) = (i as u32 * STRIDE, entry.original());
            writer.jump(start, code)
                && writer.trampoline(start + BACK, head, image::address(entry.rva).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// All doors ours, or all X4's again; false: at least one was somebody else's (or missing), the others are done.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = SITES.iter().fold(true, |ok, site| {
        let done = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        done && ok
    });
    frozen.thaw();
    ok
}

/// Frame thread, before a UI move leaves it: all doors ours (tried once a game), or the move stays.
pub(crate) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        let page = PAGE.get().or_else(prepare);
        PAGE.set(page);
        let all = page.is_some() && swap(true);
        if !all {
            swap(false); // those that were taken
        }
        STATE.store(if all { 1 } else { 2 }, Release);
    }
    STATE.load(Relaxed) == 1
}

/// X4's heads back.
pub(super) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || swap(false)
}

/// The UI helper waits for the walk's end; false: its patience ended first, the walk still runs.
fn wait() -> bool {
    if !cameras::walking() {
        return true;
    }
    let start = os::now_ns();
    let mut waited = 0;
    while cameras::walking() && waited < PATIENCE_NS {
        thread::yield_processor();
        waited = os::now_ns().saturating_sub(start);
    }
    WAITED.fetch_add(1, Relaxed);
    WAITED_NS.fetch_add(waited, Relaxed);
    let ended = waited < PATIENCE_NS;
    GAVE_UP.fetch_add(u64::from(!ended), Relaxed);
    ended
}

/// X4's own function behind a door.
fn original(door: usize) -> Option<Switch> {
    PAGE.get()
        .and_then(|page| page.address_at(door as u32 * STRIDE + BACK))
        .and_then(|at| at.as_c_fn::<Switch>())
}

/// Door `I`.
extern "C" fn switch<const I: usize>(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let helper = ui_thread::on_helper();
    let x4 = original(I);
    if helper && I == WAY {
        return foot_way::ask(a, b, wait, |room, out| x4.map_or(0, |x4| x4(room, out, c, d, e, f)));
    }
    if helper && let Some(door) = I.checked_sub(MARKS) {
        let x4 = |door| original(MARKS + door).map_or(0, |x4| x4(a, b, c, d, e, f));
        return outlines::go(door, a, || _ = wait(), x4);
    }
    if I == PLACE && !helper {
        place_writes::at_the_door(a);
    }
    if helper {
        SWITCHES.fetch_add(1, Relaxed);
        TREES.fetch_add(u64::from(I >= TREE), Relaxed);
        wait();
    }
    let own = || x4.map_or(0, |x4| x4(a, b, c, d, e, f));
    let answer = if I == PLACE { part_lists::controller_set(a, own) } else { own() };
    if helper && I < VIEWS {
        view_blocks::fresh();
    }
    answer
}

/// The doors' fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("pcs_state", STATE.load(Acquire));
    for (name, value) in [
        ("pcs_switches", &SWITCHES),
        ("pcs_tree", &TREES),
        ("pcs_waited", &WAITED),
        ("pcs_wait_ns", &WAITED_NS),
        ("pcs_gave_up", &GAVE_UP),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    foot_way::fields(row);
    outlines::fields(row);
}
