//! `X4MP_GATE_SOUND` (unset: on; 0: as before, for a test): a ship that waits at a gate is heard to pass it once.
//!
//! X4 takes a ship through a gate in one pass (`0x5ce690`): it posts the crossing, flashes the player's cockpit and
//! starts the gate's sound at the ship. While the ship is still there it makes the pass anew in every step, for X4
//! reckons that the ship is gone in the next one. A crossing out of a sector that one PC works out waits until every PC
//! has its record (`perf/sector_owner/leave.rs`): a player's ship at the end of a highway made 13 to 31 passes at one
//! gate (a game of 31 Dec), and each starts the sound. Now a PC starts it for the first pass alone, and the flash in the
//! cockpits of players 2 to 8 too (`pilot_transit`). A pass less than 2 s of game time behind the ship's last one is that
//! one again, so a wait of any length is heard once. The pass, its events and the gate's own effect stay X4's. Only this
//! PC's sound and picture: no byte of the simulation is written, and its random word stands behind a sound as it stood
//! before it.
//! In the `LOCAL_AUDIO` row, each PC's own: `gate_sound=<the switch>/<passes>/<heard>/<kept silent>/<the longest run of
//! passes of one ship>` and `gate_sound_own=<passes of the ship this PC's player is in>/<heard>`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, gate};

use super::{dispatch, sites};
use crate::perf::switches;

/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_GATE_SOUND";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off.
const OFF: u8 = 2;
/// A pass less than so many seconds of game time behind the ship's last one is that one again.
const AGAIN: f64 = 2.0;
/// So many ships are remembered at once; one more is heard at every pass, as X4 has it.
const SHIPS: usize = 16;

/// The last pass of a ship.
#[derive(Clone, Copy)]
struct Pass {
    /// The ship's runtime ID.
    ship: u64,
    /// When, in game time.
    time: f64,
    /// Which one in a row it was, from 1.
    nth: u64,
}

/// A free place.
const NOBODY: Pass = Pass { ship: 0, time: 0.0, nth: 0 };

/// The ships that passed a gate just now.
struct Passes {
    /// For `last`: X4 makes a pass on more than one thread.
    lock: SrwLock,
    /// Their last passes.
    last: Cell<[Pass; SHIPS]>,
}

impl Passes {
    /// None yet.
    const fn new() -> Self {
        Self { lock: SrwLock::new(), last: Cell::new([NOBODY; SHIPS]) }
    }

    /// `ship` (not 0) passes at `now`: which pass in a row this is, from 1; None: no place to remember it.
    fn nth(&self, ship: u64, now: f64) -> Option<u64> {
        self.lock.with_exclusive(|| {
            let mut last = self.last.get();
            for pass in &mut last {
                // One that lies ahead is of a game before a save was loaded.
                if !(0.0..AGAIN).contains(&(now - pass.time)) {
                    *pass = NOBODY;
                }
            }
            let known = last.iter().position(|pass| pass.ship == ship);
            let place = known.or_else(|| last.iter().position(|pass| pass.ship == NOBODY.ship));
            let nth = place.map(|at| {
                let nth = last[at].nth + 1;
                last[at] = Pass { ship, time: now, nth };
                nth
            });
            self.last.set(last);
            nth
        })
    }

    /// Nobody has passed.
    fn forget(&self) {
        self.lock.with_exclusive(|| self.last.set([NOBODY; SHIPS]));
    }
}

/// The switch as it was when first asked.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// The passes of other ships whose sound was asked for.
static SOUNDS: Passes = Passes::new();
/// Those of the ship this PC's player is in, which has its place however many others pass beside it.
static OWN_SOUNDS: Passes = Passes::new();
/// The passes of this PC's own player's ship whose flash was asked for: in one pass it comes before the sound.
static FLASHES: Passes = Passes::new();
/// Sounds started.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Sounds of a further pass, not started.
static SILENT: AtomicU64 = AtomicU64::new(0);
/// The most passes one ship made in a row.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Passes of the ship this PC's player is in.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Those of them that were heard.
static OWN_HEARD: AtomicU64 = AtomicU64::new(0);

/// The setting in the switch's value; on, unless it is 0.
fn parse(length: u32, first: u8) -> u8 {
    if (length, first) == (1, b'0') { OFF } else { ON }
}

/// Whether it is on.
fn on() -> bool {
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// Whether the `nth` pass in a row is the one to hear and see; one nobody could count is, as X4 has it.
fn is_first(nth: Option<u64>) -> bool {
    nth.is_none_or(|nth| nth == 1)
}

/// The ship with this sound `emitter` passes a gate: whether its sound starts. Counted with the switch off too.
pub(super) fn is_heard(emitter: usize) -> bool {
    if !gate::active() || emitter <= component::SOUND_EMITTER {
        return true;
    }
    let ship = Address::new(emitter - component::SOUND_EMITTER);
    let name = ship.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|name| *name != 0);
    let is_own = dispatch::is_ancestor(dispatch::own_player(), ship.value());
    let passes = if is_own { &OWN_SOUNDS } else { &SOUNDS };
    let nth = name.zip(dispatch::read_tls_game_time()).and_then(|(name, now)| passes.nth(name, now));
    let is_heard = is_first(nth) || !on();
    LONGEST.fetch_max(nth.unwrap_or(1), Relaxed);
    (if is_heard { &HEARD } else { &SILENT }).fetch_add(1, Relaxed);
    OWN.fetch_add(u64::from(is_own), Relaxed);
    OWN_HEARD.fetch_add(u64::from(is_own && is_heard), Relaxed);
    is_heard
}

/// This PC's own player's `ship` (its runtime ID, not 0) passes a gate: whether its cockpit flashes. Yes, as X4 has it,
/// where the sound's place in X4 is not ours.
pub(crate) fn is_flashed(ship: u64) -> bool {
    if !gate::active() || !sites::stands(sites::IDX_GATE_PASS_SOUND) || !on() {
        return true;
    }
    is_first(dispatch::read_tls_game_time().and_then(|now| FLASHES.nth(ship, now)))
}

/// A new session: nobody has passed, and it counts from 0.
pub(super) fn reset() {
    SOUNDS.forget();
    OWN_SOUNDS.forget();
    FLASHES.forget();
    for counter in [&HEARD, &SILENT, &LONGEST, &OWN, &OWN_HEARD] {
        counter.store(0, Relaxed);
    }
}

/// The row's part.
pub(super) fn status(row: &mut Row<'_>) {
    let (heard, silent) = (HEARD.load(Relaxed), SILENT.load(Relaxed));
    row.key("gate_sound");
    row.append_uint(u32::from(on()));
    for count in [heard + silent, heard, silent, LONGEST.load(Relaxed)] {
        row.append_text("/");
        row.append_u64(count);
    }
    row.key("gate_sound_own");
    row.append_u64(OWN.load(Relaxed));
    row.append_text("/");
    row.append_u64(OWN_HEARD.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship's runtime ID.
    const SHIP: u64 = 0x1234;

    /// How many of `count` passes of `SHIP`, `step` seconds apart from `start` on, are heard.
    fn heard(passes: &Passes, start: f64, step: f64, count: u32) -> usize {
        (0..count).filter(|n| is_first(passes.nth(SHIP, start + step * f64::from(*n)))).count()
    }

    /// Only 0 switches it off.
    #[test]
    fn it_is_on_unless_the_switch_is_0() {
        assert_eq!(parse(0, 0), ON);
        assert_eq!(parse(1, b'1'), ON);
        assert_eq!(parse(1, b'0'), OFF);
    }

    /// However many steps a second, and however long the wait.
    #[test]
    fn a_ship_that_waits_is_heard_once_at_any_pace() {
        // the 31 passes of 31 Dec; 120 and 20 steps a second; fast time; a wait much longer than the window
        for (step, count) in [(0.035, 31), (1.0 / 120.0, 120), (0.05, 20), (0.5, 31), (0.05, 2_000)] {
            assert_eq!(heard(&Passes::new(), 9_398.4, step, count), 1, "{count} passes, {step} s apart");
        }
    }

    /// A passage ends 2 s behind its last pass.
    #[test]
    fn the_next_gate_is_heard_again() {
        let passes = Passes::new();
        assert_eq!(heard(&passes, 100.0, 0.035, 31), 1);
        assert_eq!(passes.nth(SHIP, 101.1), Some(32));
        assert_eq!(passes.nth(SHIP, 103.2), Some(1), "2 s later it is another passage");
        assert_eq!(passes.nth(SHIP, 106.2), Some(1));
    }

    /// Each ship has its own passage.
    #[test]
    fn two_ships_at_one_gate_are_heard_once_each() {
        let passes = Passes::new();
        let first =
            (0..20).map(|n| passes.nth(SHIP + n % 2, 50.0 + 0.035 * n as f64)).filter(|nth| is_first(*nth));
        assert_eq!(first.count(), 2);
    }

    /// No place: heard, and nobody is forgotten for it.
    #[test]
    fn a_ship_too_many_sounds_as_x4_has_it_until_a_place_is_free() {
        let passes = Passes::new();
        for ship in 1..=SHIPS as u64 {
            assert_eq!(passes.nth(ship, 10.0), Some(1));
        }
        assert_eq!(passes.nth(SHIP, 10.1), None);
        assert!(is_first(passes.nth(SHIP, 10.2)));
        assert_eq!(passes.nth(1, 10.2), Some(2), "those there are still known");
        assert_eq!(passes.nth(SHIP, 12.1), Some(1));
        assert_eq!(passes.nth(SHIP, 12.2), Some(2));
    }

    /// Time that goes back, and a new session.
    #[test]
    fn a_save_from_before_forgets_what_came_after_it() {
        let passes = Passes::new();
        assert_eq!(passes.nth(SHIP, 1_000.0), Some(1));
        assert_eq!(passes.nth(SHIP + 1, 900.0), Some(1));
        assert_eq!(passes.nth(SHIP, 1_000.5), Some(1));
        passes.forget();
        assert_eq!(passes.nth(SHIP, 1_000.6), Some(1));
    }

    /// Nothing is kept silent by a time that cannot be compared.
    #[test]
    fn a_time_that_is_none_is_heard_every_time() {
        let passes = Passes::new();
        assert!((0..3).all(|_| is_first(passes.nth(SHIP, f64::NAN))));
    }
}
