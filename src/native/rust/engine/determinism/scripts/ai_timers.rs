//! The scripts' timers, summed the same way on every client: who waits, and until when.
//!
//! A script that waits stands in X4's tree of timers (AIDirector) with its deadline. A timer that is lost or moved on
//! one client changes nothing that is compared until it ends there and not here, which can be minutes later. This
//! reads the tree in turns, a few timers a step, the whole of it once in `TURNS` steps, and puts a sum of owner and
//! deadline into the status row. It only reads: nothing of the simulation depends on it, and no difference ends a game.
//!
//! Which timers a turn reads follows from the step's number and the game time alone, so clients whose timers are equal
//! have equal sums. The row holds the last `CYCLES` whole readings, so that no reading falls between two rows, and
//! nothing before there are as many: a joiner's sums are then those of the others. A step that does not follow the one
//! before it (a new session, a resync) begins anew.
//! Row (PATH_STAMP): timers_sum the readings in one number, timers_last each of them, the newest first,
//! timers_n the timers of the newest, timers_unkeyed those of it whose owner has no name that all clients know (not in the sum),
//! timers_most the most of it in one step, timers_bad the turns that met something unreadable, timers_ns the time of all.
//! The whole list goes beside the log at a desync (diagnostics/desync_timers.h).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_director, ai_script_context, component, timer};
use x4::lockstep::mix;
use x4::{Address, Cell, Row, image, os};

use crate::determinism::attention::view_points::c_api::{world_identity_key, world_key_none};

/// Steps in which the whole tree is read once.
const TURNS: u64 = 240;
/// How far ahead the turns before the last one reach, seconds; the last one reads everything behind that.
const REACH: f64 = 60.0;
/// The most timers of one step; a turn with more leaves the rest out, the same ones on every client.
const MOST: u64 = 2048;
/// Readings kept.
const CYCLES: usize = 4;
/// The tree in the director.
const TREE: usize = 0x1c0;
/// The tree's first node, the root.
const ROOT: usize = 0x08;
/// A tree deeper than this is not one.
const DEPTH: usize = 64;

/// A node: its parent, the earlier ones, the later ones, its colour, its deadline, its script.
type Node = [u64; 6];
/// The earlier ones.
const EARLIER: usize = 1;
/// The later (or equal) ones.
const LATER: usize = 2;
/// The deadline's bits.
const DUE: usize = 4;
/// The script.
const SCRIPT: usize = 5;

/// One reading: its sum, its timers, those with an unnamed owner, the most of one step.
type Reading = [u64; 4];

/// What has been read, on the frame thread only.
#[derive(Clone, Copy)]
struct Readings {
    /// The step before this one.
    step: u64,
    /// This reading began with its first turn.
    whole: bool,
    /// Deadlines before this one have been read.
    edge: f64,
    /// This reading's sum, timers, unnamed owners and most timers of one step.
    now: Reading,
    /// The last whole ones, the newest first.
    last: [Reading; CYCLES],
    /// How many of them there are.
    count: usize,
}

impl Readings {
    /// Nothing read.
    const NONE: Self =
        Self { step: 0, whole: false, edge: 0.0, now: [0; 4], last: [[0; 4]; CYCLES], count: 0 };

    /// Step `step` at the game time `time`: the deadlines [from, to) it reads, None while no reading is whole.
    fn turn(&mut self, step: u64, time: f64) -> Option<(f64, f64)> {
        if step != self.step.wrapping_add(1) {
            *self = Self::NONE;
        }
        self.step = step;
        let turn = step % TURNS;
        if turn == 0 {
            (self.whole, self.edge, self.now) = (true, f64::NEG_INFINITY, [0; 4]);
        }
        if !self.whole {
            return None;
        }
        let from = self.edge;
        self.edge = if turn + 1 == TURNS { f64::INFINITY } else { time + ahead(turn) };
        Some((from, self.edge))
    }

    /// A timer of this reading.
    fn add(&mut self, owner: u64, due: u64) {
        self.now[1] += 1;
        if owner == 0 {
            self.now[2] += 1;
        } else {
            self.now[0] = self.now[0].wrapping_add(mix(owner ^ mix(due)));
        }
    }

    /// The step is over.
    fn end(&mut self) {
        if self.whole && self.step % TURNS + 1 == TURNS {
            self.last.rotate_right(1);
            self.last[0] = self.now;
            self.count = (self.count + 1).min(CYCLES);
        }
    }

    /// The kept readings in one number, once there are enough.
    fn sum(&self) -> Option<u64> {
        (self.count == CYCLES).then(|| self.last.iter().fold(0, |sum, reading| mix(sum ^ reading[0])))
    }
}

/// How far ahead turn `turn` reads, seconds: short turns first, because most timers end soon.
fn ahead(turn: u64) -> f64 {
    let part = (turn + 1) as f64 / TURNS as f64;
    REACH * part * part
}

/// The nodes under `root` with a deadline in [from, to), in order, at most `MOST`; false: something was unreadable.
fn walk(root: usize, from: f64, to: f64, mut each: impl FnMut(u64, usize)) -> bool {
    let mut open = [[0u64; 3]; DEPTH];
    let (mut depth, mut at, mut read) = (0, root, 0);
    loop {
        while at != 0 {
            let Some(node) = Address::new(at).read::<Node>() else { return false };
            if f64::from_bits(node[DUE]) < from {
                at = node[LATER] as usize;
                continue;
            }
            let Some(place) = open.get_mut(depth) else { return false };
            *place = [node[DUE], node[SCRIPT], node[LATER]];
            depth += 1;
            at = node[EARLIER] as usize;
        }
        if depth == 0 || read == MOST {
            return true;
        }
        depth -= 1;
        let [due, script, later] = open[depth];
        if f64::from_bits(due) >= to {
            return true;
        }
        each(due, script as usize);
        read += 1;
        at = later as usize;
    }
}

/// The name all clients know of the script's owner; 0 none.
fn owner(script: usize) -> u64 {
    let name = || {
        let entity = Address::new(script).offset(ai_script_context::ENTITY).read::<Address>()?;
        if entity.is_null() {
            return None;
        }
        let runtime = entity.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0)?;
        let mut kind = 0;
        let key = world_identity_key(runtime, &mut kind);
        (kind != world_key_none()).then_some(key)
    };
    name().unwrap_or(0)
}

/// The readings.
static READINGS: Cell<Readings> = Cell::new(Readings::NONE);
/// Turns that met something unreadable.
static BAD: AtomicU64 = AtomicU64::new(0);
/// The time of all turns, ns.
static NS: AtomicU64 = AtomicU64::new(0);

/// A gated step begins (frame thread, before any script of the step runs). The same step again changes nothing.
pub(crate) fn step_begin(step: u64) {
    let mut readings = READINGS.get();
    if step == readings.step {
        return;
    }
    let start = os::now_ns();
    let time = image::load_value::<f64>(&timer::global::GAME_TIME);
    if step == 1 {
        BAD.store(0, Relaxed);
        NS.store(0, Relaxed);
    }
    if let Some((from, to)) = readings.turn(step, time) {
        let director = image::load_global(&ai_director::global::INSTANCE);
        let root = if director.is_null() { None } else { director.offset(TREE + ROOT).read::<usize>() };
        let before = readings.now[1];
        let good =
            root.is_some_and(|root| walk(root, from, to, |due, script| readings.add(owner(script), due)));
        BAD.fetch_add(u64::from(!good), Relaxed);
        readings.now[3] = readings.now[3].max(readings.now[1] - before);
    }
    readings.end();
    READINGS.set(readings);
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// The row's fields, once there are enough whole readings.
pub(crate) fn fields(row: &mut Row<'_>) {
    let readings = READINGS.get();
    let Some(sum) = readings.sum() else { return };
    let mark = row.mark();
    row.hex64("timers_sum", sum).hex64("timers_last", readings.last[0][0]);
    for reading in &readings.last[1..] {
        row.append_text("/").append_hex64(reading[0]);
    }
    let [_, timers, unkeyed, most] = readings.last[0];
    row.u64("timers_n", timers).u64("timers_unkeyed", unkeyed).u64("timers_most", most);
    row.u64("timers_bad", BAD.load(Relaxed)).u64("timers_ns", NS.load(Relaxed));
    row.keep_whole_or_clear(mark, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree of seven timers that end at 1, 2, 2, 3, 4, 5 and 6 s; the script's word is its place in that order.
    fn tree(nodes: &mut [Node; 7]) -> usize {
        let at: [u64; 7] = core::array::from_fn(|i| (&raw const nodes[i]) as u64);
        let ends = [1.0f64, 2.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        for (i, node) in nodes.iter_mut().enumerate() {
            *node = [0, 0, 0, 0, ends[i].to_bits(), i as u64];
        }
        for (parent, earlier, later) in [(3, 1, 5), (1, 0, 2), (5, 4, 6)] {
            nodes[parent][EARLIER] = at[earlier];
            nodes[parent][LATER] = at[later];
        }
        at[3] as usize
    }

    /// The scripts of [from, to) in the walk's order, as digits.
    fn read(root: usize, from: f64, to: f64) -> u64 {
        let mut digits = 0;
        assert!(walk(root, from, to, |_, script| digits = digits * 10 + script as u64 + 1));
        digits
    }

    /// The walk gives the deadlines from the first one on and before the last one, equal ones all, in order.
    #[test]
    fn a_turn_reads_its_own_deadlines() {
        let mut nodes = [[0; 6]; 7];
        let root = tree(&mut nodes);
        assert_eq!(read(root, f64::NEG_INFINITY, f64::INFINITY), 1_234_567);
        assert_eq!(read(root, 2.0, 5.0), 2345);
        assert_eq!(read(root, 2.5, 2.9), 0);
        assert_eq!(read(root, 6.0, f64::INFINITY), 7);
        assert_eq!(read(0, 0.0, 9.0), 0);
        assert!(!walk(8, 0.0, 9.0, |_, _| {}), "an address nobody can read");
    }

    /// `cycles` whole readings of `timers` (owner, seconds) from step `first` on, 30 steps a second.
    fn played(first: u64, cycles: u64, timers: &[(u64, f64)]) -> Readings {
        let mut readings = Readings::NONE;
        for step in first..(cycles + 1) * TURNS {
            if let Some((from, to)) = readings.turn(step, step as f64 / 30.0) {
                for &(owner, due) in timers {
                    if due >= from && due < to {
                        readings.add(owner, due.to_bits());
                    }
                }
            }
            readings.end();
        }
        readings
    }

    /// Every timer is read once in a reading, near or far; a lost, moved or exchanged one changes the sum, their order
    /// does not, and one without a name is only counted.
    #[test]
    fn a_lost_or_moved_timer_shows() {
        let timers = [(11, 50.0), (12, 61.5), (13, 90.0), (14, 4000.0)];
        let whole = played(1, 4, &timers);
        assert_eq!(whole.last.map(|reading| reading[1]), [4; CYCLES]);
        let sum = whole.sum().expect("four readings");
        let other = |timers: &[(u64, f64)]| played(1, 4, timers).sum().expect("four readings");
        assert_eq!(other(&[timers[2], timers[0], timers[3], timers[1]]), sum);
        assert_ne!(other(&timers[1..]), sum);
        assert_ne!(other(&[timers[0], (12, 62.0), timers[2], timers[3]]), sum);
        assert_ne!(other(&[(12, 50.0), (11, 61.5), timers[2], timers[3]]), sum);
        let unnamed = played(1, 4, &[timers[0], timers[1], timers[2], timers[3], (0, 55.0)]);
        assert_eq!((unnamed.sum(), unnamed.last[0][1], unnamed.last[0][2]), (Some(sum), 5, 1));
    }

    /// A joiner's sums are the others' once it has as many whole readings; before that it says nothing.
    #[test]
    fn a_joiner_says_the_same_or_nothing() {
        let timers = [(11, 500.0), (12, 61.5), (13, 90.0)];
        assert_eq!(played(700, 5, &timers).sum(), None);
        assert_eq!(played(700, 6, &timers).sum(), played(1, 6, &timers).sum());
        assert!(played(700, 6, &timers).sum().is_some());
    }

    /// A step that does not follow the one before begins anew: no sum of two sessions.
    #[test]
    fn a_new_session_begins_anew() {
        let mut readings = played(1, 4, &[(11, 50.0)]);
        assert!(readings.sum().is_some());
        assert_eq!(readings.turn(1, 0.1), None);
        assert_eq!(readings.sum(), None);
    }
}
