//! Fixed places of a step on the frame thread, for work that runs beside the menus and the drawing: right behind X4's
//! world update (frame slot 3, the game client's Move: the view bank is written, X4's own save is done) and right before
//! X4's job engine (slot 11), which makes ships. In between X4 moves nothing of the world.
//! No code of X4 changes: the two entries of its tables are ours while a user is armed (`arm`, before the first step).
//! Between them, behind the probe's step and ahead of X4's own menus (`behind_step`), the players' commands are carried
//! out and no scope is open; a step without a probe's step of its own does not come there. On a later player's PC the
//! scope of that player's picture stands open around the whole UI move, the probe's step with it: it is closed for the
//! users and opened again behind them, as the UI move's hand-over to its helper does (pilot_present's pres_ui_lend).
//! At every place the users come in the order of `User`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{game_client, job_engine};
use x4::hook::Code;
use x4::{Address, Cell, Row, guard, image, os, patch};

use super::{pipe_path, traffic_early};
use crate::determinism::flight::spline_phase::beside;
use crate::players::slots::pilot_present::c_api as present;

/// Who uses the two places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum User {
    /// The next step's path pass (perf/pipe_path/early).
    Paths = 0,
    /// X4's traffic pass (perf/traffic_early).
    Traffic = 1,
    /// The routes ships asked for (determinism/flight/spline_phase/beside).
    Routes = 2,
}
/// How many.
const USERS: usize = 3;

/// A user's work behind the world update and before the job engine.
type Work = [fn(); 2];
/// X4's Move of a frame slot.
type SlotMove = extern "C" fn(usize) -> usize;
/// A frame slot's Move in its table.
const SLOT_MOVE: usize = 8;

/// The armed users' work.
static ARMED: Cell<[Option<Work>; USERS]> = Cell::new([None; USERS]);
/// The picture's scope closed for the users, how often; the time that took; it did not open again (the player's ship
/// went in this very step: the UI move goes on without it, as at any step whose scope does not open).
static CLOSED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Behind the probe's step, ahead of X4's own menus (MoveWorker, outside the UI's scope): what the users begin there.
pub(crate) fn behind_step() {
    let begin = || {
        pipe_path::early::behind_step();
        traffic_early::behind_step();
        beside::behind_step(); // (reads nothing of a player's: an open scope is no hindrance)
    };
    let wanted = pipe_path::early::wanted() || traffic_early::wanted();
    outside_picture(wanted && present::is_open(), || present::scope_leave(), begin, present::scope_enter);
}

/// `work`, between `leave` and `enter` when a scope is open that must not be for it.
fn outside_picture(open: bool, leave: impl FnOnce(), work: impl FnOnce(), enter: impl FnOnce() -> bool) {
    if !open {
        return work();
    }
    let start = os::now_ns();
    leave();
    let mut own = os::now_ns().saturating_sub(start);
    guard::finally(work, || {
        let start = os::now_ns();
        CLOSED[2].fetch_add(u64::from(!enter()), Relaxed);
        own += os::now_ns().saturating_sub(start);
        CLOSED[0].fetch_add(1, Relaxed);
        CLOSED[1].fetch_add(own, Relaxed);
    });
}

/// The PATH_PARALLEL row's part: sw_scope= times the picture's scope was closed for the users / its time in ns / times
/// it did not open again.
pub(crate) fn fields(row: &mut Row<'_>) {
    let [times, ns, stayed] = [0, 1, 2].map(|n| CLOSED[n].load(Relaxed));
    row.u64("sw_scope", times).append_text("/").append_u64(ns).append_text("/").append_u64(stayed);
}

/// The two entries of X4's tables: GameClient's Move (slot 3) and the job engine's (slot 11), with X4's functions.
fn entries() -> [(Address, Address, Code); 2] {
    let entry = |vtable: u32| image::address(vtable).offset(SLOT_MOVE);
    [
        (
            entry(game_client::global::VTABLE.rva),
            image::address(game_client::proposed::function::FRAME_MOVE_AND_MODULE_SWITCH.rva),
            Code::of::<SlotMove>(client_move),
        ),
        (
            entry(job_engine::global::VTABLE.rva),
            image::address(job_engine::proposed::function::MOVE.rva),
            Code::of::<SlotMove>(engine_move),
        ),
    ]
}

/// Both entries ours (or X4's again). False: one of them held something else; what was changed is put back.
fn swap(on: bool) -> bool {
    let turn = |(entry, own, code): (Address, Address, Code), on: bool| {
        let (from, to) = if on { (own, code.address()) } else { (code.address(), own) };
        entry.load_plain::<Address>() == to || patch::swap_entry(entry, from, to)
    };
    let [first, second] = entries();
    if !turn(first, on) {
        return false;
    }
    turn(second, on) || {
        let _ = turn(first, !on);
        false
    }
}

/// `user`'s work at both places from now on (frame thread, nothing admitted yet). False: the entries are not X4's.
pub(crate) fn arm(user: User, behind_world: fn(), before_jobs: fn()) -> bool {
    if !swap(true) {
        return false;
    }
    let mut armed = ARMED.get();
    armed[user as usize] = Some([behind_world, before_jobs]);
    ARMED.set(armed);
    true
}

/// `user` is gone (its work is waited for); the last one gives the entries back to X4.
pub(crate) fn restore(user: User) -> bool {
    let mut armed = ARMED.get();
    let was = armed[user as usize].take().is_some();
    ARMED.set(armed);
    !was || armed.iter().any(Option::is_some) || swap(false)
}

/// Both entries are ours (the tick check of an armed user).
pub(crate) fn owned() -> bool {
    entries().iter().all(|(entry, _, code)| entry.load_plain::<Address>() == code.address())
}

/// Every armed user's work at one of the two places.
fn work(place: usize) {
    for user in ARMED.get().into_iter().flatten() {
        user[place]();
    }
}

/// In X4's place, frame slot 3: X4's own Move of the game, then the users.
extern "C" fn client_move(client: usize) -> usize {
    let [(_, own, _), _] = entries();
    let answer = own.as_c_fn::<SlotMove>().map_or(0, |own| own(client));
    work(0);
    answer
}

/// In X4's place, frame slot 11: the users, then X4's job engine.
extern "C" fn engine_move(engine: usize) -> usize {
    work(1);
    let [_, (_, own, _)] = entries();
    own.as_c_fn::<SlotMove>().map_or(0, |own| own(engine))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the picture's scope open the work stands between its end and its next start, and counts; without one the
    /// work alone runs.
    #[test]
    fn the_work_stands_outside_an_open_picture() {
        let order = Cell::new(0u32);
        let step = |n: u32| order.set(order.get() * 10 + n);
        let before = CLOSED[0].load(Relaxed);
        let answers = |opens: bool| {
            move || {
                step(3);
                opens
            }
        };
        outside_picture(false, || step(1), || step(2), answers(true));
        assert_eq!((order.get(), CLOSED[0].load(Relaxed) - before), (2, 0));
        order.set(0);
        let stayed = CLOSED[2].load(Relaxed);
        outside_picture(true, || step(1), || step(2), answers(false));
        assert_eq!((order.get(), CLOSED[0].load(Relaxed) - before), (123, 1));
        assert_eq!(CLOSED[2].load(Relaxed) - stayed, 1);
    }
}
