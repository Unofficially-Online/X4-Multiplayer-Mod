//! The arrow at the crosshair that shows a walking player the way. X4's UI asks the player's room for it (`0x774f50`);
//! the draw of that room throws the way away and lays a new one when its target changes or moves (`0x775e70`, the only
//! writer). In X4 the UI's move is over before the picture begins. Beside each other the arrow read a way whose pieces
//! were gone: X4 ended for a player on foot (25 Dec).
//!
//! `X4MP_PIPE_WAY`: `1` (default) = where a way hangs the UI helper waits for the walk's end, then X4 answers; where none
//! hangs the helper gets X4's answer for "none" at once, without X4's function, so it never meets a half-made one. `0` =
//! as before, it only counts. `2` and `3` put a load on it for a test: the way is laid anew in every picture and read
//! over and over, by `2` as before for as long as the room is drawn, by `3` behind the cure.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::super::switches;
use super::cameras;

/// The way on foot, in its room (0: none).
const WAY: usize = 0x318;
/// What it was laid to; X4 lays it anew when this is not the target.
const TARGET: usize = 0x320;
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
/// Readings a step under the load, behind the cure; as before at most `MOST` (the walk's end comes first).
const READS: u32 = 200;
/// See `READS`.
const MOST: u32 = 100_000;

/// The switch.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The helper asked for the way.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Of them: none hung there, answered here.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Of them: asked while the camera was walked, and a way hung there before or after the answer.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Readings of X4's during which the way was exchanged (with the cure: 0).
static TORN: AtomicU64 = AtomicU64::new(0);
/// Readings of the test's load.
static LOADED: AtomicU64 = AtomicU64::new(0);

/// X4's answer has room here: a matrix and more.
#[repr(C, align(16))]
struct Answer([u64; 32]);

/// The switch's value; anything unknown is the cure.
fn parse(text: &[u8]) -> u32 {
    match text {
        b"0" => COUNT,
        b"2" => LOAD,
        b"3" => CURE_LOAD,
        _ => CURE,
    }
}

/// The way is not read while it is laid anew, or a test wants just that.
pub(super) fn has_door() -> bool {
    mode() != COUNT
}

/// The switch, from the environment on first use.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let length = switches::setting(c"X4MP_PIPE_WAY", &mut text) as usize;
    let read = parse(text.get(..length).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// The way that hangs in `room` now; 0 for none.
fn way(room: Address) -> usize {
    room.offset(WAY).read().unwrap_or(0)
}

/// One answer of X4's; counts a way exchanged under it.
fn read(room: Address, answer: impl FnOnce() -> usize) -> usize {
    let first = way(room);
    let answer = answer();
    TORN.fetch_add(u64::from(way(room) != first), Relaxed);
    answer
}

/// The UI helper asks for the way in `room`: `out` takes it, `wait` ends with the walk (false: before it; then there is
/// none in this picture, the walk may be laying it), `x4` is X4's own function.
pub(super) fn ask(
    room: usize,
    out: usize,
    wait: impl Fn() -> bool,
    x4: impl Fn(usize, usize) -> usize,
) -> usize {
    let (at, mode) = (Address::new(room), mode());
    let (before, walked) = (way(at), cameras::walking());
    ASKED.fetch_add(1, Relaxed);
    let cured = matches!(mode, CURE | CURE_LOAD);
    if cured {
        if before == 0 {
            NONE.fetch_add(1, Relaxed);
            return 0;
        }
        if !wait() {
            return 0;
        }
    }
    let answer = read(at, || x4(room, out));
    BESIDE.fetch_add(u64::from(walked && (before != 0 || way(at) != 0)), Relaxed);
    if matches!(mode, LOAD | CURE_LOAD) && way(at) != 0 {
        load(at, cured, &x4);
    }
    answer
}

/// The test's load: the way is laid anew by the next picture, and read again and again now.
fn load(room: Address, cured: bool, x4: &impl Fn(usize, usize) -> usize) {
    let mut scratch = Answer([0; 32]);
    let out = scratch.0.as_mut_ptr().addr();
    if !room.offset(TARGET).write(0_usize) {
        return;
    }
    let more = |done| if cured { done < READS } else { done < MOST && cameras::walking() };
    let mut done = 0;
    while more(done) {
        read(room, || x4(room.value(), out));
        done += 1;
    }
    LOADED.fetch_add(u64::from(done), Relaxed);
}

/// The door's fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("pcs_way", mode());
    for (name, value) in [
        ("pcs_way_asked", &ASKED),
        ("pcs_way_none", &NONE),
        ("pcs_way_beside", &BESIDE),
        ("pcs_way_torn", &TORN),
        ("pcs_way_reads", &LOADED),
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

    /// Without a way the helper has its answer and X4's function is not called; with one it waits first, and when the
    /// walk does not end X4's function is not called either.
    #[test]
    fn nobody_reads_a_way_that_is_not_there() {
        use core::cell::Cell;
        MODE.store(CURE, Relaxed);
        let mut room = [0_u64; 0x70];
        let (waited, asked, ends) = (Cell::new(0), Cell::new(0), Cell::new(true));
        let mut go = |room: &mut [u64; 0x70]| {
            ask(
                room.as_mut_ptr().addr(),
                0,
                || {
                    waited.set(waited.get() + 1);
                    ends.get()
                },
                |_, _| {
                    asked.set(asked.get() + waited.get());
                    1
                },
            )
        };
        assert_eq!((go(&mut room), waited.get(), asked.get()), (0, 0, 0));
        room[WAY / 8] = 0x1000;
        assert_eq!((go(&mut room), waited.get(), asked.get()), (1, 1, 1));
        ends.set(false);
        assert_eq!((go(&mut room), waited.get(), asked.get()), (0, 2, 1));
        assert_eq!(TORN.load(Relaxed), 0);
    }
}
