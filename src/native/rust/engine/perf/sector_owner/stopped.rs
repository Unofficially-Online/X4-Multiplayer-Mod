//! NO SCRIPT OF A SHIP OR STATION RUNS BEHIND THE END OF A SESSION that shared sectors out. X4 stays in the world until it
//! goes back to its start menu, paused, and steps it on without us: each sector's level is X4's own again from one step
//! to the next, and all the scripts that ran on another PC until now begin anew here, with what this PC has. One of them
//! could go round for ever: X4 has a brake between two scripts, none inside one. MEASURED (test-meets-0538, 28 Dec 2026):
//! the first step behind the end never ended, its thread stood in one script (`orders.base`, between its label `loop` and
//! the jump back there) in every look, and the launcher closed that X4 45 s later and started another. So a Resync took
//! that player minutes; six X4s of kits 0530 to 0538 stood like that. Which order it was is not known.
//! THE SAME WHERE THE PLAYER CLOSES X4'S WINDOW and the gate finds that in its wait for a step (`closes_find`): X4 steps the world once
//! more before it takes the close. This was left out there until 1 January 2027, for X4 ends anyway. MEASURED (close2-02993a-w, the
//! second PC): in both looks X4's thread for the world was in its director of scripts, in one script's questions, at a full
//! processor, and its main thread waited for that thread without an end; it stood for 150 s, until it was ended. The owner's had
//! stood so for more than five minutes an hour before, with the same last row in its note. The other player's X4 in that test took the
//! close itself, before the gate saw it: then all of ours stays in to its last step, and it ended in 7 s. Most closes are like that,
//! or no script is due that goes round: two others the gate had seen came to their end.
//!
//! Nobody sees what a ship does then, and the world is thrown away. So X4's one call of its script director leads here
//! once the session is over, and does nothing. The start menu puts X4's code back as a whole (gate.unhook,
//! session/image_restore.h). Should X4 go on in that process with another world, its game's time is another one: the call
//! is X4's again from its first step on.
//!
//! The first time gets a line in the note file: SCRIPTS_REST what=behind_the_end.
use core::sync::atomic::{
    AtomicBool,
    Ordering::{AcqRel, Relaxed},
};

use x4::data::ai_director::function::MOVE;
use x4::data::thread_state;
use x4::data::universe::proposed::site::FRAME_UPDATE_AI_MOVE_CALL_SITE;
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, gate, image, tls};

use crate::diagnostics::crash_note::note_aside;

/// X4's `AIDirector::Move(director)`: every script that is due runs.
type MoveFn = extern "C" fn(usize);

/// The world behind an end goes on for so many seconds of its game's time at most: the pause is taken back when X4 leaves.
const WHILE: f64 = 120.0;

/// X4's one call of it.
static CALL: Site = Site::new();
/// It leads to `rests`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// The game's time in the first step behind the end; none before that step.
static SINCE: Cell<Option<f64>> = Cell::new(None);
/// The first time was told.
static TOLD: AtomicBool = AtomicBool::new(false);

/// `now` is a time of the world that stood at `since` when its session ended.
pub(super) fn same_world(since: f64, now: f64) -> bool {
    (since..=since + WHILE).contains(&now)
}

/// In the place of X4's call.
extern "C" fn rests(director: usize) {
    let now = tls::block_load::<f64>(thread_state::GAME_TIME).unwrap_or(0.0);
    let since = SINCE.get().unwrap_or(now);
    if same_world(since, now) {
        SINCE.set(Some(since));
        if !TOLD.swap(true, AcqRel) {
            note_aside::write(b"[X4LAN] NATIVE_GATE SCRIPTS_REST what=behind_the_end\r\n");
        }
        return;
    }
    CALL.restore();
    if let Some(run) = image::address(MOVE.rva).as_c_fn::<MoveFn>() {
        run(director);
    }
}

/// The call leads to `rests`. What an earlier session of this copy left is given back first, whether the start menu has
/// put X4's code back since or not.
fn install() -> bool {
    // A site that was never aimed has no bytes to compare, and its `restore` says no.
    if CALL.installed() && !CALL.restore() {
        return false;
    }
    if !image::mapped(MOVE.rva) || !image::mapped(FRAME_UPDATE_AI_MOVE_CALL_SITE.rva) {
        return false;
    }
    let aim = |code| CALL.aim_call(&FRAME_UPDATE_AI_MOVE_CALL_SITE, c"sector_owner_stopped", code);
    aim(None);
    let near =
        || Stub::near(&FRAME_UPDATE_AI_MOVE_CALL_SITE, Code::of(rests as MoveFn), |code| CALL.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    CALL.install()
}

/// The session is over and all else of X4's is X4's again: its scripts rest from here on, if its world still stands.
pub(crate) fn behind_the_end() {
    if super::requested() && gate::boot_phase() == 3 && super::world_stands() {
        SINCE.set(None);
        TOLD.store(false, Relaxed);
        install();
    }
}

/// The image test (`test_shared_image.h`, a private copy of X4's image): in, X4's again, in a second time, X4's again.
/// 0 when all holds, else the number of the first thing that did not.
pub(super) fn image_test() -> u32 {
    let is_in = || install() && CALL.owned();
    let is_out = || CALL.restore() && !CALL.owned();
    let steps: [&dyn Fn() -> bool; 4] = [&is_in, &is_out, &is_in, &is_out];
    let failed = steps.iter().position(|holds| !holds());
    if failed.is_some() {
        CALL.restore();
    }
    failed.map_or(0, |step| step as u32 + 1)
}
