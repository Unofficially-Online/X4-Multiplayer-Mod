//! What a step of a physics scene goes to, and how many bodies it walks over: `by_sector`'s clocks inside X4's scene
//! step (0xba600), under the same switch (`X4MP_BY_SECTOR=1`, each PC's own).
//!
//! X4 steps one scene for each sector a player is in, one behind the other. Such a step takes in the collision files
//! that have come, walks over all bodies to give the library their speeds and shapes, lets the library move them, tells
//! the sensors and the collisions, and walks over all bodies again to put the ships where they are now (READING). At
//! the beginning of each walk X4 asks for the list of all bodies: these two calls and the library's lead here, read the
//! clock and do what X4's do. The second list is asked for by our own order of the bodies in most sessions (C,
//! x4/physics/write_back.h): then the first two calls are ours, the walk back is counted in `by_told_us`, and `by_calls`
//! is 3. With one of those two not X4's either (`physics_trace` takes the library's) the whole step is counted as
//! `by_files_us`, and `by_calls` is 2. MEASURED: nothing yet.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{physics_scene, physics_system};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, os};

use super::{by_sector, local};

/// X4's list of all bodies: the library's system, where the list goes.
type ListFn = extern "C" fn(usize, usize);
/// Where that stands.
const LIST: Function = physics_system::proposed::function::GET_BODIES_B4540;
/// The library's step: its system, the time, how many steps in it, its memory, its threads; what went wrong.
type MoveFn = extern "C" fn(usize, f32, i32, usize, usize) -> u32;
/// Where that stands.
const MOVE: Function = physics_system::function::UPDATE;

/// The calls in the scene step, as they come: the first list, the library, the second list.
static CALLS: [facts::Site; 3] = [
    facts::Site::new(0xb_a6d0, &[], None, LIST.rva, SiteKind::Call, 0),
    physics_scene::site::STEP_UPDATE_CALL_SITE, // `physics_trace`'s, in a session that asked for it: then not ours
    physics_scene::site::STEP_WRITE_BACK_BODIES_CALL,
];
/// Our patches of them.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// What they call: `listed` and `moved`.
static STUBS: Cell<Option<[Stub<4096>; 2]>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// All three are ours.
const OURS: u32 = 1;
/// One of the first two could not be taken.
const REFUSED: u32 = 2;
/// The first two are ours.
const TWO: u32 = 3;
/// X4S, OURS, REFUSED or TWO.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The parts of a scene step, as they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The collision files, up to the first list,
    Files,
    /// the bodies told to the library,
    Walk,
    /// the library,
    Library,
    /// the sensors and the collisions (with `TWO` all that is left),
    Told,
    /// and the bodies put back.
    Back,
}

/// Nanoseconds by `Part`, over all scenes and steps.
static SPENT: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// Bodies, over all scenes and steps,
static BODIES: AtomicU64 = AtomicU64::new(0);
/// and those of them that did not rest.
static AWAKE: AtomicU64 = AtomicU64::new(0);
/// Where the library keeps how many bodies of its system do not rest (READING: its step looks there whether there is
/// anything to do).
const AWAKE_COUNT: usize = 0x110;
/// The part that runs, and since when. None: no scene step runs.
static RUNS: Cell<Option<(u64, Part)>> = Cell::new(None);

/// The part that begins with a list of all bodies asked for in `part`: the walk to the library, then the one back.
pub(super) const fn listed_in(part: Part) -> Part {
    match part {
        Part::Files => Part::Walk,
        _ => Part::Back,
    }
}

/// The part that ran is over, and `next` tells what follows it; nothing without a scene step on the frame thread.
fn turn(next: impl FnOnce(Part) -> Option<Part>) {
    if !gate::on_frame_thread() {
        return;
    }
    if let Some((since, part)) = RUNS.get() {
        let now = os::now_ns();
        SPENT[part as usize].fetch_add(now.saturating_sub(since), Relaxed);
        RUNS.set(next(part).map(|next| (now, next)));
    }
}

/// In the place of X4's two calls for the list of all bodies.
extern "C" fn listed(system: usize, list: usize) {
    turn(|part| Some(listed_in(part)));
    if let Some(run) = image::address(LIST.rva).as_c_fn::<ListFn>() {
        run(system, list);
    }
}

/// In the place of its call of the library.
extern "C" fn moved(system: usize, time: f32, steps: i32, memory: usize, threads: usize) -> u32 {
    turn(|_| Some(Part::Library));
    let wrong = image::address(MOVE.rva)
        .as_c_fn::<MoveFn>()
        .map_or(0, |run| run(system, time, steps, memory, threads));
    turn(|_| Some(Part::Told));
    wrong
}

/// The calls lead here, all three or the first two: what `STATE` says of it.
fn install() -> u32 {
    if !image::mapped(LIST.rva)
        || !image::mapped(MOVE.rva)
        || !CALLS.iter().all(|call| image::mapped(call.rva))
    {
        return REFUSED;
    }
    let near = |code| Stub::near(&CALLS[0], code, |code: Code| SITES.iter().all(|site| site.reaches(code)));
    let aim = |codes: Option<[Code; 2]>| {
        for (i, (site, call)) in SITES.iter().zip(&CALLS).enumerate() {
            site.aim_call(call, c"by_scene", codes.map(|codes| codes[i % 2]));
        }
    };
    aim(None);
    let ways = || Some([near(Code::of::<ListFn>(listed))?, near(Code::of::<MoveFn>(moved))?]);
    let Some(stubs) = STUBS.get().or_else(ways) else { return REFUSED };
    STUBS.set(Some(stubs));
    aim(Some(stubs.map(Stub::code)));
    match Set::all_or_none(&SITES).install() {
        true => OURS,
        false if Set::all_or_none(&SITES[..2]).install() => TWO,
        false => REFUSED,
    }
}

/// Frame thread, a step begins: the calls are ours from the first one on, if it counts.
pub(crate) fn step_begin() {
    RUNS.set(None); // X4 may have thrown out of one
    if by_sector::is_on() && STATE.load(Relaxed) == X4S {
        STATE.store(install(), Relaxed);
    }
}

/// X4's calls back, at the gate's stop.
pub(crate) fn restore() -> bool {
    RUNS.set(None);
    match STATE.swap(X4S, Relaxed) {
        OURS => Set::all_or_none(&SITES).restore(),
        TWO => Set::all_or_none(&SITES[..2]).restore(),
        _ => true,
    }
}

/// Another session begins.
pub(super) fn forget() {
    SPENT.iter().chain([&BODIES, &AWAKE]).for_each(|number| number.store(0, Relaxed));
}

/// The save's key of the sector that the scene at `scene` is of: where its anchor lies; 0: none.
pub(super) fn sector(scene: usize) -> u64 {
    let anchor = Address::new(scene).offset(physics_scene::proposed::ANCHOR).read::<usize>();
    anchor.filter(|&own| own != 0).map_or(0, local::sector_key)
}

/// A scene's step begins,
pub(super) fn begins() {
    RUNS.set(Some((os::now_ns(), Part::Files)));
}

/// and that of the scene at `scene` is over: how many bodies it has.
pub(super) fn ends(scene: usize) -> u64 {
    turn(|_| None);
    let system = Address::new(scene).offset(physics_scene::proposed::SYSTEM).read::<Address>();
    let Some(system) = system.filter(|own| !own.is_null()) else { return 0 };
    let [bodies, awake] = [physics_system::BODY_COUNT, AWAKE_COUNT]
        .map(|at| system.offset(at).read::<u32>().map_or(0, u64::from));
    BODIES.fetch_add(bodies, Relaxed);
    AWAKE.fetch_add(awake, Relaxed);
    bodies
}

/// This file's counters, behind `by_sector`'s: each PC's own, sums over all steps, in microseconds.
pub(crate) fn fields(row: &mut Row<'_>) {
    let us = |part: Part| SPENT[part as usize].load(Relaxed) / 1_000;
    row.uint("by_calls", STATE.load(Relaxed));
    row.u64("by_bodies", BODIES.load(Relaxed)).u64("by_awake", AWAKE.load(Relaxed));
    row.u64("by_files_us", us(Part::Files)).u64("by_walk_us", us(Part::Walk));
    row.u64("by_library_us", us(Part::Library))
        .u64("by_told_us", us(Part::Told))
        .u64("by_back_us", us(Part::Back));
}
