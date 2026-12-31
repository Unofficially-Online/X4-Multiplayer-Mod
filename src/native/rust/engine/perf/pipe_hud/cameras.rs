//! `X4MP_PIPE_HUD=3`: X4's UI move runs beside the walk of the player's camera, the longest part of slot 10. Slot 6 keeps
//! the move; X4's camera loop reaches the player's camera, whose render entry is ours: the move starts on the helper, X4's
//! walk runs here, the helper is waited for, then the HUD's boxes and X4's UI render (held back by our second entry)
//! follow. The picture shows this step's UI, as X4's order does.
//! - All of it is inside slot 10's scopes, so the helper sees what the walk sees on every client: clients 2 and up share
//!   the open presentation scope (`pres_ui_share`), nothing is swapped while two threads look.
//! - The sound slot has run, or its update follows the UI move on the helper or the walk here (`pipe_sound`); nothing of
//!   the simulation runs beside the two.
//! - The picture window (perf/background/window.rs), which draws slot 10 on a pool helper after the UI move, stays shut in
//!   such a step (`waits`): its picture begins with X4's UI render, so it only ever followed the UI move.
//! - The other cameras (map, target monitor), which the UI makes, changes and drops, are drawn after it has ended.
//! - X4's render of a camera takes ended effects (a shake) off the chain the UI's visibility test follows: in a step with
//!   such an effect the UI move runs here, ahead of the walk.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{camera, camera_movement_controller as link, ui_controller, universe};
use x4::hook::Code;
use x4::{Address, Global, Row, gate, guard, image, os, patch};

use super::{choice, view_blocks};
use crate::perf::pipe_sound;
use crate::presentation::render::parked::rest;
use crate::presentation::ui::hud_boxes;
use crate::presentation::ui::replay::ui_replay::ui_thread;
use crate::presentation::ui::ui_frames::c_api::extra_read;

/// A camera's render and the UI handler's render, as X4 calls them.
type Render = extern "C" fn(Opaque) -> usize;
/// The third entry of a render handler's table.
const RENDER_SLOT: usize = 2;
/// From the UI handler's Move (0xce bytes) to its Render, the next function.
const MOVE_TO_RENDER: usize = 0xd0;
/// More links than a camera ever has: a chain this long is not one.
const MAX_LINKS: usize = 64;

/// The UI move slot 6 kept.
#[derive(Clone, Copy)]
struct Due {
    /// X4's UI controller.
    object: Address,
    /// The step it belongs to.
    tick: u64,
}

/// Set at slot 6, taken in the same step's slot 10 (MoveWorker).
static DUE: Global<Option<Due>> = Global::new(None);
/// The UI handler whose render waits for the move.
static OWED: Global<Option<Opaque>> = Global::new(None);
/// The last step whose slot 10 drew the player's camera.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// The player's camera is walked with this step's UI move beside it, or is about to be.
static WALKING: AtomicBool = AtomicBool::new(false);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);

/// UI moves that ran beside the camera's walk.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// The walks' time beside them, nanoseconds.
static WALK_NS: AtomicU64 = AtomicU64::new(0);
/// Steps kept serial because an effect of the camera ended.
static EFFECT: AtomicU64 = AtomicU64::new(0);
/// Steps whose picture never came: their UI move was left out.
static UNDRAWN: AtomicU64 = AtomicU64::new(0);

/// Our two entries: where, X4's function, ours.
fn entries() -> [(Address, Address, Address); 2] {
    [
        (
            image::address(camera::proposed::global::VTABLE_RENDER_ENTRY.rva),
            image::address(camera::proposed::function::RENDER.rva),
            Code::of::<Render>(camera_render).address(),
        ),
        (
            image::address(ui_controller::global::VBI_HANDLER_VTABLE.rva)
                .offset(RENDER_SLOT * size_of::<Address>()),
            image::address(ui_controller::function::MOVE.rva).offset(MOVE_TO_RENDER),
            Code::of::<Render>(ui_render).address(),
        ),
    ]
}

/// Both entries ours, or neither.
fn take() -> bool {
    let mapped = image::mapped(camera::proposed::global::VTABLE_RENDER_ENTRY.rva)
        && image::mapped(camera::proposed::function::RENDER.rva)
        && image::mapped(ui_controller::global::VBI_HANDLER_VTABLE.rva)
        && image::mapped(ui_controller::function::MOVE.rva);
    if !mapped {
        return false;
    }
    let [first, second] = entries();
    if !patch::swap_entry(first.0, first.1, first.2) {
        return false;
    }
    let both = patch::swap_entry(second.0, second.1, second.2);
    if !both {
        patch::swap_entry(first.0, first.2, first.1);
    }
    both
}

/// `value` in Camera's render entry is ours, and we hold the entry now.
pub(crate) fn holds(value: usize) -> bool {
    STATE.load(Relaxed) == 1 && entries()[0].2.value() == value
}

/// X4's entries back; false when one is not ours any more.
pub(super) fn restore() -> bool {
    DUE.set(None);
    OWED.set(None);
    STATE.swap(0, Relaxed) != 1
        || entries().into_iter().fold(true, |ok, (at, x4, ours)| patch::swap_entry(at, ours, x4) && ok)
}

/// Both entries are asked for once a session.
pub(crate) fn ensure() {
    if STATE.load(Relaxed) == 0 {
        STATE.store(if take() { 1 } else { 2 }, Relaxed);
    }
}

/// Slot 6 on the MoveWorker: this step's UI move waits for the player's camera. The step before drew it.
pub(crate) fn keep(object: Address) -> bool {
    if super::mode() < super::CAMERA {
        return false;
    }
    ensure();
    UNDRAWN.fetch_add(u64::from(DUE.get().is_some()), Relaxed);
    OWED.set(None);
    let tick = gate::tick();
    let drawn = !rest::blind()
        && STATE.load(Relaxed) == 1
        && SEEN.load(Relaxed) + 1 == tick
        && (super::mode() == super::CAMERA || choice::camera(tick));
    DUE.set(drawn.then_some(Due { object, tick }));
    if drawn {
        pipe_sound::prepare();
    }
    drawn
}

/// A UI move is kept for this step's slot 10: no other thread may draw the step's picture.
pub(crate) fn waits() -> bool {
    DUE.get().is_some_and(|due| due.tick == gate::tick())
}

/// A UI move is out and the MoveWorker walks the player's camera (any thread).
pub(super) fn walking() -> bool {
    WALKING.load(Acquire)
}

/// The walk has ended, or stands still because the MoveWorker waits for the helper.
pub(crate) fn walk_stands() {
    WALKING.store(false, Release);
}

/// X4's UI render: after the move, which waits for the camera. Not on a server's step without a picture.
extern "C" fn ui_render(handler: Opaque) -> usize {
    if rest::blind() {
        return 0;
    }
    if ui_thread::on_move_thread() && extra_read() == 0 && waits() {
        OWED.set(Some(handler));
        return 0;
    }
    x4_render(1, handler)
}

/// X4's own render behind entry `which`.
fn x4_render(which: usize, object: Opaque) -> usize {
    let Some(render) = entries()[which].1.as_c_fn::<Render>() else { return 0 };
    if which == 1 { crate::perf::ui_render_fast::time_ui_render(|| render(object)) } else { render(object) }
}

/// X4's render of a camera; the player's camera takes this step's UI move along. Not on a server's step without a picture.
extern "C" fn camera_render(object: Opaque) -> usize {
    if rest::blind() {
        rest::walked_not();
        return 0;
    }
    let at = Address::new(object.value());
    if extra_read() != 0 || !is_players(at) {
        return x4_render(0, object);
    }
    let tick = gate::tick();
    SEEN.store(tick, Relaxed); // also from the window's helper
    if !ui_thread::on_move_thread() {
        return choice::WALK.time(|| view_blocks::window(|| x4_render(0, object)));
    }
    let due = DUE.get().filter(|due| due.tick == tick);
    DUE.set(None);
    let Some(due) = due else { return choice::WALK.time(|| x4_render(0, object)) };
    let ends = effect_ends(at);
    EFFECT.fetch_add(u64::from(ends), Relaxed);
    pipe_sound::listen();
    pipe_sound::place(choice::UI.get(), choice::WALK.get());
    WALKING.store(true, Release); // the helper reads it from its first instruction on
    let beside = ui_thread::beside_camera(due.object, !ends && !pipe_sound::alone());
    if !beside {
        walk_stands();
    }
    let voices = pipe_sound::look();
    let start = os::now_ns();
    let answer = guard::finally(
        || x4_render(0, object),
        || {
            let walked = os::now_ns().saturating_sub(start);
            if beside {
                pipe_sound::after_walk(); // it asks the emitters for their places: no view changes before its end
            }
            walk_stands();
            choice::WALK.took(walked);
            if beside {
                BESIDE.fetch_add(1, Relaxed);
                WALK_NS.fetch_add(walked, Relaxed);
                ui_thread::drain_if_pending();
            }
            pipe_sound::settle(voices);
        },
    );
    if beside {
        view_blocks::walked(at);
    }
    hud_boxes::frame();
    if let Some(handler) = OWED.get() {
        OWED.set(None);
        x4_render(1, handler);
    }
    answer
}

/// The universe's player camera.
pub(super) fn is_players(object: Address) -> bool {
    image::read_global::<Address>(&universe::global::INSTANCE)
        .filter(|universe| !universe.is_null())
        .and_then(|universe| universe.offset(universe::proposed::PLAYER_CAMERA).read::<Address>())
        == Some(object)
}

/// X4's walk will take an effect off this camera's chain (its own test, which only reads); true for a chain we cannot
/// follow.
fn effect_ends(object: Address) -> bool {
    let mut at = object.offset(camera::MOVEMENT_CONTROLLER).read::<Address>();
    for _ in 0..MAX_LINKS {
        let Some(this) = at else { return true };
        if this.is_null() {
            return false;
        }
        let test = this
            .read::<Address>()
            .and_then(|table| table.offset(link::slot::FINISHED.offset()).read::<Address>())
            .and_then(Address::as_c_fn::<Render>);
        if test.is_none_or(|test| test(Opaque::of_value(this.value())) & 0xff != 0) {
            return true;
        }
        at = this.offset(link::proposed::NEXT).read::<Address>();
    }
    true
}

/// The variant's fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("phud_cam_state", STATE.load(Relaxed));
    for (name, value) in [
        ("phud_cam", &BESIDE),
        ("phud_cam_walk_ns", &WALK_NS),
        ("phud_cam_effect", &EFFECT),
        ("phud_cam_undrawn", &UNDRAWN),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
