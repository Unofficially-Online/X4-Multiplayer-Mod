//! The outline and the fill that mark a target. X4's menus set them and take them off at once, without a lock: each time
//! an entry goes into two lists of the object, or out of them, and what it held is freed. The draw of that object goes
//! through both lists. In X4 the UI's move is over before the picture begins. Beside each other a target changed at the
//! wrong moment hands the draw something that is gone (READ in X4's code 26 Dec; no crash is known from it).
//!
//! `X4MP_PIPE_OUTLINE`: `1` (default) = the UI helper waits for the walk's end where X4 is going to change the lists.
//! `0` = as before, it only counts. `2` and `3` put a load on it for a test: an outline that was set is taken off and set
//! again over and over, by `2` as before for as long as the camera is walked, by `3` behind the cure.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::super::switches;
use super::cameras;

/// X4's six functions, in the order of their doors.
pub(super) const DOORS: usize = 6;
/// An outline set, a fill set; the two that take them off stand `OFF` behind.
const SETS: usize = 2;
/// See `SETS`.
const OFF: usize = 2;
/// A mark's "it is on": what is on is not set again, what is off is not taken off.
const ON: usize = 0x60;
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// As before.
const COUNT: u32 = 0;
/// The cure.
const CURE: u32 = 1;
/// As before, under the test's load.
const LOAD: u32 = 2;
/// The cure, under the test's load.
const CURE_LOAD: u32 = 3;
/// Rounds of the load behind the cure; as before at most `MOST` (the walk's end comes first).
const ROUNDS: u32 = 200;
/// See `ROUNDS`.
const MOST: u32 = 100_000;

/// The switch.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The helper came to one of the six.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Of them: X4 was going to change the lists.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Of these: while the camera was walked.
static MET: AtomicU64 = AtomicU64::new(0);
/// Of these: X4 changed them beside the walk (with the cure: 0).
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Rounds of the test's load.
static LOADED: AtomicU64 = AtomicU64::new(0);

/// The switch's value; anything unknown is the cure.
fn parse(text: &[u8]) -> u32 {
    match text {
        b"0" => COUNT,
        b"2" => LOAD,
        b"3" => CURE_LOAD,
        _ => CURE,
    }
}

/// The switch, from the environment on first use.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let length = switches::setting(c"X4MP_PIPE_OUTLINE", &mut text) as usize;
    let read = parse(text.get(..length).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// Whether X4's function `door` is going to touch the object's lists, `on` being the mark's flag.
fn changes(door: usize, on: bool) -> bool {
    if door < SETS { !on } else { on }
}

/// The UI helper at `door` with `mark`: `wait` ends with the walk, `x4` is X4's own function behind a door.
pub(super) fn go(door: usize, mark: usize, wait: impl Fn(), x4: impl Fn(usize) -> usize) -> usize {
    let mode = mode();
    ASKED.fetch_add(1, Relaxed);
    let on = Address::new(mark).offset(ON).read::<u8>().is_none_or(|on| on != 0);
    if !changes(door, on) {
        return x4(door);
    }
    CHANGED.fetch_add(1, Relaxed);
    MET.fetch_add(u64::from(cameras::walking()), Relaxed);
    let cured = matches!(mode, CURE | CURE_LOAD);
    if cured {
        wait();
    }
    BESIDE.fetch_add(u64::from(cameras::walking()), Relaxed);
    let answer = x4(door);
    if matches!(mode, LOAD | CURE_LOAD) && door < SETS {
        load(door, cured, &x4);
    }
    answer
}

/// The test's load: the mark just set is taken off and set again.
fn load(door: usize, cured: bool, x4: &impl Fn(usize) -> usize) {
    let more = |done| if cured { done < ROUNDS } else { done < MOST && cameras::walking() };
    let mut done = 0;
    while more(done) {
        x4(door + OFF);
        x4(door);
        done += 1;
    }
    LOADED.fetch_add(u64::from(done), Relaxed);
}

/// The doors' fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("pcs_mark", mode());
    for (name, value) in [
        ("pcs_mark_asked", &ASKED),
        ("pcs_mark_changed", &CHANGED),
        ("pcs_mark_met", &MET),
        ("pcs_mark_beside", &BESIDE),
        ("pcs_mark_rounds", &LOADED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the three other values turn the cure off or put the load on.
    #[test]
    fn the_cure_is_the_default() {
        assert_eq!(
            [b"".as_slice(), b"1", b"0", b"2", b"3", b"7", b"00"].map(parse),
            [CURE, CURE, COUNT, LOAD, CURE_LOAD, CURE, CURE]
        );
    }

    /// A mark already on is not set, one that is off is not taken off: nobody waits for that. X4 is always called, once.
    #[test]
    fn only_a_change_waits() {
        use core::cell::Cell;
        MODE.store(CURE, Relaxed);
        let mut mark = [0_u8; 0x68];
        for on in [0, 1] {
            mark[ON] = on;
            for door in 0..DOORS {
                let (waited, called) = (Cell::new(0), Cell::new([0; DOORS]));
                let x4 = |door: usize| {
                    let mut all = called.get();
                    all[door] += 1;
                    called.set(all);
                    7
                };
                assert_eq!(go(door, mark.as_ptr().addr(), || waited.set(waited.get() + 1), x4), 7);
                assert_eq!(waited.get(), u32::from((door < SETS) == (on == 0)), "door {door}, on {on}");
                let mut once = [0; DOORS];
                once[door] = 1;
                assert_eq!(called.get(), once);
            }
        }
    }

    /// The load behind the cure takes off what was set, by the function of the same kind.
    #[test]
    fn the_load_pairs_set_with_off() {
        use core::cell::Cell;
        for door in 0..SETS {
            let calls = Cell::new(0);
            load(door, true, &|called| {
                assert_eq!(called, if calls.get() % 2 == 0 { door + OFF } else { door });
                calls.set(calls.get() + 1);
                0
            });
            assert_eq!(calls.get(), 2 * ROUNDS);
        }
    }
}
