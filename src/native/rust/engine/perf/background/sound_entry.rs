//! X4's sound update (VBI slot 9) on client 1, whose table entry is ours while a station asks for it: the UI helper
//! (perf/pipe_hud) ends before the update, `X4MP_PIPE_SOUND` (perf/pipe_sound) keeps the update for slot 10. Beside the
//! picture window the update may run: the camera's chain of controllers, which it walks for every voice, is behind
//! `perf::camera_guard` then. Clients 2 and up join the window in pilot_present's own entry.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::sfx_base::proposed::{function::MOVE, global::VBI_MOVE_ENTRY};
use x4::hook::Code;
use x4::{Address, image, os, patch};

use crate::determinism::attention::view_points::c_api::local_slot;
use crate::perf::{pipe_hud, pipe_line, pipe_sound};

/// X4's XSfx::Base::Move.
type Move = extern "C" fn(Opaque);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// The entry is ours.
const OURS: u32 = 1;
/// The entry was not X4's: no UI move goes to its helper.
const REFUSED: u32 = 2;
/// Whose the entry is.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// X4's sound updates that went through our entry, ns.
static UPDATE_NS: AtomicU64 = AtomicU64::new(0);

/// The table entry.
fn entry() -> Address {
    image::address(VBI_MOVE_ENTRY.rva)
}

/// Our function as an address.
fn ours() -> Address {
    Code::of::<Move>(sound_move).address()
}

/// X4's sound update once the picture and the UI helper (perf/pipe_hud) have ended.
extern "C" fn sound_move(base: Opaque) {
    if pipe_sound::keep(base) {
        return;
    }
    pipe_hud::sound::before();
    if pipe_line::out::sound() {
        return;
    }
    let start = os::now_ns();
    if let Some(original) = image::address(MOVE.rva).as_c_fn::<Move>() {
        original(base);
    }
    let took = os::now_ns().saturating_sub(start);
    UPDATE_NS.fetch_add(took, Relaxed);
    pipe_sound::stayed(took);
}

/// MoveWorker, before a UI move goes to its helper: this step's sound update waits for it.
pub(crate) fn joins() -> bool {
    if local_slot() >= 2 {
        return true;
    }
    if STATE.load(Relaxed) == UNTRIED {
        let mapped = image::mapped(VBI_MOVE_ENTRY.rva) && image::mapped(MOVE.rva);
        let taken = mapped && patch::swap_entry(entry(), image::address(MOVE.rva), ours());
        STATE.store(if taken { OURS } else { REFUSED }, Relaxed);
    }
    STATE.load(Relaxed) == OURS
}

/// X4's entry back; false when it is not ours any more.
pub(crate) fn restore() -> bool {
    STATE.swap(UNTRIED, Relaxed) != OURS || patch::swap_entry(entry(), ours(), image::address(MOVE.rva))
}

/// The window's field.
pub(super) fn update_ns() -> u64 {
    UPDATE_NS.load(Relaxed)
}
