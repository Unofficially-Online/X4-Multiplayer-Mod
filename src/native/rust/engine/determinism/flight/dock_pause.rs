//! X4MP_DOCK_PAUSE (default `1`, `stations`): a ship that found no way to its dock keeps X4's pause before it looks
//! for one again.
//!
//! A ship on its way into a dock asks the calculator for a way round what is between (`spline_phase`): is the straight
//! way free, and if not, up to three searches, for its size, a half and a third of it. With each ask X4 sets the time
//! of the next one, 1 to 1.5 s later, but keeps to it only while the ship HAS a way. 'The straight way is free' and
//! 'there is none' leave the same empty list, so a ship without a way asks again at every second step, and the step
//! waits for its searches: one ship took 8 ms of every step for 97,200 steps of a player's game.
//!
//! Here the pause counts for such a ship too. Until it is over, an ask still tries the straight way, but its searches
//! give up at once (`search_begins`), which is the answer they gave last time. X4's random numbers stay as they are.
//!
//! Nothing of ours lives from one step to the next, so a join and a Resync have nothing to forget or to carry. That a
//! ship is in such a pause stands in X4's own time of the next ask, below zero then: X4 reads it only while the ship
//! has a way, writes it with each ask, and a joiner gets it with the ship (`join_world`). What a job is to do and what
//! came of it stands in four bytes of the job that X4 leaves unused.
//!
//! A pause ends with its time, a free straight way or another target. 0: X4's own.
//! History: docs/native/history/dock_pause.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::{Opaque, put, refer};
use x4::data::{
    component, flight_control_model, navigation_agent, steering_flight_control_model as steering,
};
use x4::lua::Lua;
use x4::{Address, os};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_DOCK_PAUSE";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// Where a job keeps the way it found: its first point and the end behind the last.
const JOB_WAY: usize = 0x30;
/// The end of that way.
const JOB_WAY_END: usize = 0x38;
/// Not 0 once the calculator is through with the job.
const JOB_DONE: usize = 0x58;
/// The job's last four bytes: X4 neither writes nor reads them (its maker 0xe851f0 ends at `JOB_DONE`).
const JOB_MARK: usize = 0x5c;

/// The mark of a job that looks for a way as X4's does.
const LOOKS: u32 = 0;
/// The mark of a job whose searches give up at once: its ship is in a pause.
const PAUSED: u32 = 0x5041_5553;
/// The mark of a job that found no way.
const NO_WAY: u32 = 0x4e4f_5741;

/// Room for the row.
const STATUS_BYTES: usize = 512;

/// The switch, read once a session.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The thread whose dock job runs now; 0: none does.
static SEARCHER: AtomicU32 = AtomicU32::new(0);
/// That job's searches so far.
static SEARCHES: AtomicU32 = AtomicU32::new(0);
/// That job's searches give up at once.
static GIVES_UP: AtomicBool = AtomicBool::new(false);

/// Asks for a way to a dock.
static ASKS: AtomicI64 = AtomicI64::new(0);
/// Asks inside a pause.
static KEPT: AtomicI64 = AtomicI64::new(0);
/// Asks that looked again behind a pause.
static AGAIN: AtomicI64 = AtomicI64::new(0);
/// Jobs that searched in full and found no way.
static NONE: AtomicI64 = AtomicI64::new(0);
/// Searches that gave up at once.
static CUT: AtomicI64 = AtomicI64::new(0);
/// The number of the last ship that found no way.
static LAST_SHIP: AtomicU64 = AtomicU64::new(0);
/// The number of what it wants to dock at.
static LAST_TARGET: AtomicU64 = AtomicU64::new(0);

/// The switch.
fn is_on() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = u32::from(text.get(..length) == Some(b"1"));
    SWITCHED.store(value, Relaxed);
    value != 0
}

/// A session arms (UI thread, before its first step): the counts begin at 0.
pub(crate) fn forget() {
    SWITCHED.store(UNREAD, Relaxed);
    for count in [&ASKS, &KEPT, &AGAIN, &NONE, &CUT] {
        count.store(0, Relaxed);
    }
    LAST_SHIP.store(0, Relaxed);
    LAST_TARGET.store(0, Relaxed);
}

/// What a ship's flight step finds (C keeps it for the step's length as four words).
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct Before {
    /// The job that is under way (null: none).
    job: Address,
    /// X4's time of the next ask, below zero in a pause without a way.
    next: f64,
    /// The number of what the ship flies to.
    target: u64,
    /// The job is done and found no way.
    is_without: bool,
}

const _: () = assert!(size_of::<Before>() == 32);

/// The two calls of the flight step's entry while that is C (determinism/flight/flight.h).
mod to_c {
    use super::{Address, Before, Opaque, put, refer};
    x4::c_api_function! { [] x4dockp before(model: Opaque, kept: *mut Before) -> i32 = {
        let found = super::before(Address::new(model.value()));
        if let Some(before) = found {
            put(kept, before);
        }
        i32::from(found.is_some())
    } }
    x4::c_api_function! { [] x4dockp after(model: Opaque, kept: *mut Before, time: f64) = {
        super::after(Address::new(model.value()), refer(kept).expect("dock_pause: the step's words"), time)
    } }
}

/// Before X4's flight step of a ship (a pathing thread, an admitted step); None with the switch off.
pub(crate) fn before(model: Address) -> Option<Before> {
    is_on().then(|| look(model))
}

/// What stands in the ship's flight model.
fn look(model: Address) -> Before {
    let job = model.offset(steering::PATH_JOB).load_plain::<Address>();
    Before {
        job,
        next: model.offset(steering::DOCK_NEXT_CHECK).load_plain::<f64>(),
        target: model.offset(steering::TARGET_ID).load_plain::<u64>(),
        is_without: !job.is_null()
            && job.offset(JOB_DONE).load_plain::<u32>() != 0
            && job.offset(JOB_MARK).load_plain::<u32>() == NO_WAY,
    }
}

/// Behind X4's flight step at `time`: the ship has asked (the calculator is held until the pass is over), or it has
/// read an answer.
pub(crate) fn after(model: Address, before: &Before, time: f64) {
    let job = model.offset(steering::PATH_JOB).load_plain::<Address>();
    let next = model.offset(steering::DOCK_NEXT_CHECK);
    if before.job.is_null() && !job.is_null() {
        let is_paused = before.next < 0.0
            && time < -before.next
            && before.target == model.offset(steering::TARGET_ID).load_plain::<u64>();
        ASKS.fetch_add(1, Relaxed);
        if is_paused {
            KEPT.fetch_add(1, Relaxed);
            next.store_plain::<f64>(-before.next); // X4 has just begun a new pause: the old one goes on
        } else if before.next < 0.0 {
            AGAIN.fetch_add(1, Relaxed);
        }
        job.offset(JOB_MARK).store_plain::<u32>(if is_paused { PAUSED } else { LOOKS });
    } else if before.is_without && job.is_null() {
        next.store_plain::<f64>(-before.next.abs());
        LAST_TARGET.store(before.target, Relaxed);
        LAST_SHIP.store(ship_of(model), Relaxed);
    }
}

/// The number of the ship a flight model steers; 0: none.
fn ship_of(model: Address) -> u64 {
    let number = || {
        let agent = model.offset(flight_control_model::proposed::AGENT).read::<Address>()?;
        let ship = agent.offset(navigation_agent::COMPONENT).read::<Address>()?;
        ship.offset(component::RUNTIME_ID.offset).read::<u64>()
    };
    number().unwrap_or(0)
}

/// The calculator begins a dock job (its thread, the phase open).
pub(crate) fn job_begins(job: Address) {
    if is_on() {
        SEARCHES.store(0, Relaxed);
        GIVES_UP.store(job.offset(JOB_MARK).load_plain::<u32>() == PAUSED, Relaxed);
        SEARCHER.store(os::thread_id(), Relaxed);
    }
}

/// The job is through, and X4 has not told the ship yet: what came of it.
pub(crate) fn job_ends(job: Address) {
    if SEARCHER.swap(0, Relaxed) == 0 {
        return;
    }
    let [way, end] = [JOB_WAY, JOB_WAY_END].map(|at| job.offset(at).load_plain::<Address>());
    let is_without = SEARCHES.load(Relaxed) != 0 && way == end;
    if is_without && !GIVES_UP.load(Relaxed) {
        NONE.fetch_add(1, Relaxed);
    }
    job.offset(JOB_MARK).store_plain::<u32>(if is_without { NO_WAY } else { LOOKS });
}

/// A search of X4's nav graph begins on this thread: is it one of a ship in a pause, that gives up at once?
pub(crate) fn search_begins() -> bool {
    if SEARCHER.load(Relaxed) != os::thread_id() {
        return false;
    }
    SEARCHES.fetch_add(1, Relaxed);
    let gives_up = GIVES_UP.load(Relaxed);
    if gives_up {
        CUT.fetch_add(1, Relaxed);
    }
    gives_up
}

/// `gate.created_identities_status(4)`: `dp_on` 1 the pause counts; the asks, those inside a pause, those behind one,
/// the looks that found no way, the searches spared; the last ship without a way and its target.
pub(crate) fn lua_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_text(c"dock_pause_status", &mut out, |row| {
        row.uint("dp_on", u32::from(is_on()));
        row.i64("dp_asks", ASKS.load(Relaxed));
        row.i64("dp_kept", KEPT.load(Relaxed));
        row.i64("dp_again", AGAIN.load(Relaxed));
        row.i64("dp_none", NONE.load(Relaxed));
        row.i64("dp_cut", CUT.load(Relaxed));
        row.u64("dp_ship", LAST_SHIP.load(Relaxed));
        row.u64("dp_target", LAST_TARGET.load(Relaxed));
        row.end()
    });
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model and a job of X4's, as far as this module reads them.
    struct Ship {
        /// The flight model.
        model: [u64; 0x74],
        /// Its job.
        job: [u64; 12],
    }

    impl Ship {
        /// Nothing asked yet.
        fn new() -> Ship {
            Ship { model: [0; 0x74], job: [0; 12] }
        }
        /// The flight model.
        fn model(&self) -> Address {
            Address::new(self.model.as_ptr() as usize)
        }
        /// The job.
        fn job(&self) -> Address {
            Address::new(self.job.as_ptr() as usize)
        }
        /// X4's time of the next ask.
        fn next(&self) -> f64 {
            self.model().offset(steering::DOCK_NEXT_CHECK).load_plain::<f64>()
        }
        /// X4's flight step at `time`: it asks (`pause`: its new one) or reads the answer.
        fn step(&mut self, time: f64, asks: Option<f64>) -> u32 {
            let before = look(self.model());
            let job = if asks.is_some() { self.job() } else { Address::NULL };
            self.model().offset(steering::PATH_JOB).store_plain::<Address>(job);
            if let Some(pause) = asks {
                self.job = [0; 12];
                self.job().offset(JOB_MARK).store_plain::<u32>(0xdead_beef);
                self.model().offset(steering::DOCK_NEXT_CHECK).store_plain::<f64>(time + pause);
            }
            after(self.model(), &before, time);
            self.job().offset(JOB_MARK).load_plain::<u32>()
        }
        /// The calculator's work: `mark` came of it.
        fn worked(&mut self, mark: u32) {
            self.job().offset(JOB_MARK).store_plain::<u32>(mark);
            self.job().offset(JOB_DONE).store_plain::<u32>(1);
        }
    }

    /// Asks inside the pause change nothing at its end; the first one behind it looks in full.
    #[test]
    fn a_ship_without_a_way_keeps_its_first_pause() {
        let mut ship = Ship::new();
        assert_eq!(ship.step(10.0, Some(1.25)), LOOKS);
        ship.worked(NO_WAY);
        ship.step(10.1, None);
        assert_eq!(ship.next(), -11.25);
        for time in [10.2, 10.6, 11.2] {
            assert_eq!(ship.step(time, Some(1.5)), PAUSED);
            assert_eq!(ship.next(), 11.25);
            ship.worked(NO_WAY);
            ship.step(time + 0.03, None);
            assert_eq!(ship.next(), -11.25);
        }
        assert_eq!(ship.step(11.25, Some(1.0)), LOOKS);
        assert_eq!(ship.next(), 12.25);
    }

    /// What ends a pause early.
    #[test]
    fn a_free_way_and_another_target_end_the_pause() {
        let mut ship = Ship::new();
        ship.step(10.0, Some(1.0));
        ship.worked(NO_WAY);
        ship.step(10.1, None);
        assert_eq!(ship.step(10.2, Some(1.0)), PAUSED);
        ship.worked(LOOKS); // the straight way was free
        ship.step(10.3, None);
        assert_eq!(ship.next(), 11.0);
        assert_eq!(ship.step(10.4, Some(1.0)), LOOKS);
        ship.worked(NO_WAY);
        ship.step(10.5, None);
        assert_eq!(ship.next(), -11.4);
        let before = look(ship.model());
        ship.model().offset(steering::TARGET_ID).store_plain::<u64>(7);
        ship.model().offset(steering::PATH_JOB).store_plain::<Address>(ship.job());
        ship.model().offset(steering::DOCK_NEXT_CHECK).store_plain::<f64>(11.6);
        after(ship.model(), &before, 10.6);
        assert_eq!(ship.job().offset(JOB_MARK).load_plain::<u32>(), LOOKS);
        assert_eq!(ship.next(), 11.6);
    }

    /// The calculator's side: what came of a job, and which searches give up at once.
    #[test]
    fn a_job_tells_no_way_from_a_free_one() {
        SWITCHED.store(1, Relaxed);
        let ship = Ship::new();
        let job = ship.job();
        let mark = || job.offset(JOB_MARK).load_plain::<u32>();
        job_begins(job);
        job_ends(job);
        assert_eq!(mark(), LOOKS); // no search: the straight way was free
        job_begins(job);
        assert!(!search_begins());
        job_ends(job);
        assert_eq!(mark(), NO_WAY);
        job.offset(JOB_MARK).store_plain::<u32>(PAUSED);
        job_begins(job);
        assert!(search_begins() && search_begins());
        job_ends(job);
        assert_eq!(mark(), NO_WAY);
        assert!(!search_begins()); // no dock job runs
        job_begins(job);
        assert!(!search_begins());
        job.offset(JOB_WAY_END).store_plain::<u64>(16);
        job_ends(job);
        assert_eq!(mark(), LOOKS); // a way was found
        SWITCHED.store(UNREAD, Relaxed);
    }
}
