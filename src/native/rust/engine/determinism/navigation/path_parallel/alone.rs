//! X4's update of one autopilot by itself: between two steps, on the frame thread, while no pass runs. It is called as a
//! pass calls it (groups_run.rs): with the words a path helper's thread has, and with a list of its own for what the ship
//! has to say, which goes to X4's queue behind it. X4 asks its manager for the time as well, so that says the update's
//! for so long; and its random word is made of the step's number, so a step that is flown later gets the number it had.
//! Nothing a pass keeps is touched: not its walk, its keys, the turns of the far ships or its counters. Whose turn it was in
//! a pass that has gone by its caller asks (`Pass::is_turn_of`).
//! IT IS NO LOOK. The work between two steps runs inside the UI's own phase of a frame, and what X4 is asked for in there
//! passes for a look of this PC's menus: a step of a far ship's flight is held then (`nav_local_hold`), so that no preview
//! takes the begin of its way. MEASURED in 0514 to 0516, 17 worlds of 15 games: every full update of a far ship that was
//! made up for was held so, 105 to 1,125 in a world. It stayed where it was told to be, and all else took it for flown.
//! So whoever flies ships on says it (`as_steps`), and such a step is let through (`lets_step`).
//! The same hold keeps back X4's refresh of a ship's controller, by which a ship that is flown on hears what its bank has to
//! say (`onward::Pilot::tells`): that it arrived, or comes to a point, or changes its zone. READING of X4: the refresh posts
//! those events and marks in the bank that it did. One that was held left the mark out, so the ship was to arrive once more
//! later, on this PC alone. It is let through, too (`lets_refresh`).
use core::cell::Cell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{pathing_batch, pathing_list_node, pathing_manager};
use x4::{Address, gate, guard};

use super::groups_run::{ThreadContext, agent_update};
use super::keyed_turns::{keyed_cheap_fast, period};
use super::lists_walk::{BATCH_MEMBERS, NODE_NEXT};
use super::tables_make::tls_here;
use super::types::{List, Node};
use super::update_replay::{move_list, with_queue};
use crate::perf::pipe_path::early;

/// X4 keeps two lists of batches, this far from each other,
const LISTS_APART: usize = 0x18;
/// and so far lies a batch from the next one.
const BATCH: usize = 0x20;

/// What a pass gives all it updates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pass {
    /// The step's number while it ran,
    pub(crate) number: u64,
    /// the number the far ships' turns went by, the next step's for a pass that is released early,
    pub(crate) turn: u64,
    /// one turn of theirs in so many steps, 0: they did not go by the ships' keys, and nobody knows whose it was,
    pub(crate) every: u64,
    /// how long that step was, in seconds,
    pub(crate) dt: f32,
    /// and the game time.
    pub(crate) time: f64,
}

impl Pass {
    /// The far ship with `key` had its full update in it. One without a key has one in every step.
    pub(crate) fn is_turn_of(&self, key: u64) -> bool {
        self.every != 0 && keyed_cheap_fast(key, 1, self.every, self.turn % self.every) == 0
    }
}

/// Of the pass that is released now: `Pass::turn` and `Pass::every`.
pub(crate) fn turns_now() -> [u64; 2] {
    [early::tick(), period().into()]
}

/// The number of the step that is flown now, 0: the one the game is in.
static FLOWN: AtomicU64 = AtomicU64::new(0);

/// The step's number for the random word of an autopilot's update.
pub(crate) fn step() -> u64 {
    match FLOWN.load(Relaxed) {
        0 => gate::tick(),
        flown => flown,
    }
}

/// The frame thread flies ships on through steps that have gone by (`as_steps`).
static FLIES_ON: AtomicBool = AtomicBool::new(false);
/// Steps of far ships' flights that were let through for it, in a phase of this PC's own,
static STEPS_LET: AtomicU64 = AtomicU64::new(0);
/// and refreshes of controllers.
static REFRESHES_LET: AtomicU64 = AtomicU64::new(0);
/// Octrees they looked for and this PC had none of (`lacks_octree`).
static OCTREES_LACKED: AtomicU64 = AtomicU64::new(0);

/// `run`, on the frame thread, flies ships on through steps that have gone by: see the head.
pub(crate) fn as_steps(run: impl FnOnce()) {
    FLIES_ON.store(true, Relaxed);
    guard::finally(run, || FLIES_ON.store(false, Relaxed));
}

/// X4 steps a far ship's flight on this thread, in a phase of this PC's own: it is one that is flown on, and no look.
pub(crate) fn lets_step() -> bool {
    lets(&STEPS_LET)
}

/// The same of X4's refresh of a ship's controller.
pub(crate) fn lets_refresh() -> bool {
    lets(&REFRESHES_LET)
}

/// X4 looked for an octree in a phase of this PC's own, found none, and its ask for one was taken away (`nav_octree`). A ship
/// that is flown on flies those steps without one, and on its owner's PC X4 had asked: here that is counted.
fn lacks_octree() {
    lets(&OCTREES_LACKED);
}

/// Whether this thread flies ships on now; if so it is counted.
fn lets(count: &AtomicU64) -> bool {
    let is_so = FLIES_ON.load(Relaxed) && gate::on_frame_thread();
    count.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// How many steps were let through, how many refreshes, and how many octrees were not there.
pub(crate) fn were_let() -> [u64; 3] {
    [&STEPS_LET, &REFRESHES_LET, &OCTREES_LACKED].map(|own| own.load(Relaxed))
}

/// Another session begins.
pub(crate) fn forget() {
    [&STEPS_LET, &REFRESHES_LET, &OCTREES_LACKED].iter().for_each(|own| own.store(0, Relaxed));
}

/// `each` gets every autopilot X4 updates in full in every step, in the order of its lists: between two steps.
pub(crate) fn near_ones(manager: Address, mut each: impl FnMut(Address)) {
    let word = |at: Address| at.load_plain::<Address>();
    for list in [0, LISTS_APART] {
        let [mut batch, end] = [pathing_manager::BATCHES, pathing_manager::BATCHES_END]
            .map(|at| word(manager.offset(at + list)));
        while batch.value() < end.value() {
            let is_near = batch.load_plain::<u8>() == 0;
            let sentinel = word(batch.offset(pathing_batch::proposed::SENTINEL));
            let members = batch.offset(BATCH_MEMBERS).load_plain::<u64>();
            let mut left = if is_near && !sentinel.is_null() { members } else { 0 };
            let mut node = if left != 0 { word(sentinel.offset(NODE_NEXT)) } else { sentinel };
            while left != 0 && node != sentinel && !node.is_null() {
                each(word(node.offset(pathing_list_node::proposed::AGENT)));
                node = word(node.offset(NODE_NEXT));
                left -= 1;
            }
            batch = batch.offset(BATCH);
        }
    }
}

/// X4 flies the ship of `agent` on by one step, that of `pass`, from the bank that is read into the one that is
/// written; or it carries a far one over whose turn it is not (`is_full`). How many things the ship had to say; None: there
/// is no update to call here, and nothing was done.
pub(crate) fn update(manager: Address, agent: Address, pass: Pass, is_full: bool) -> Option<u64> {
    let own = agent_update()?;
    let tls = Some(tls_here()).filter(|block| !block.is_null())?;
    let end = Cell::new(Node { next: 0, prev: 0, value: [0; 0x30] });
    let head = end.as_ptr() as usize;
    end.set(Node { next: head, prev: head, value: [0; 0x30] });
    let said = Cell::new(List { head, size: 0 });
    let clock = manager.offset(pathing_manager::PASS_TIME);
    let (words, before) = (ThreadContext::save(tls), clock.load_plain::<f64>());
    guard::finally(
        || {
            ThreadContext::clear(tls);
            clock.store_plain::<f64>(pass.time);
            FLOWN.store(pass.number, Relaxed);
            own(agent.value() as *mut c_void, said.as_ptr().cast(), pass.dt, pass.time, (!is_full).into());
        },
        || {
            FLOWN.store(0, Relaxed);
            clock.store_plain::<f64>(before);
            words.restore(tls);
        },
    );
    let count = said.get().size;
    if count != 0 {
        with_queue(|queue| move_list(Address::new(said.as_ptr() as usize), queue));
    }
    Some(count)
}

/// What C calls (determinism/random/actor_all.h, nav_octree/hooks.h, and two tests).
mod to_c {
    x4::c_api_function! { [] x4ppar flown_step() -> u64 = super::FLOWN.load(super::Relaxed) }
    x4::c_api_function! { [] x4ppar flies_on(on: i32) = super::FLIES_ON.store(on != 0, super::Relaxed) }
    x4::c_api_function! { [] x4ppar lacks_octree() = super::lacks_octree() }
    x4::c_api_function! { [] x4ppar octrees_lacked() -> u64 = super::OCTREES_LACKED.load(super::Relaxed) }
}
