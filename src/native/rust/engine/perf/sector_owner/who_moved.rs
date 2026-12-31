//! WHO MOVES SOMEBODY A SCRIPT HAS JUST PUT SOMEWHERE, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (canopy427-0587, kit 0587, both logs), row 427: a sector got its owner in 883. Our own script put the figure that
//! stands for player 1 aboard a ship in 884 and once more, elsewhere, in 890. In 899 a script heard on PC 2, not the owner's, the
//! place of 884, to the last bit, and put it anew there alone; on PC 1 the figure stood where it was put. In 2,935 the sector opened,
//! PC 2 took the figure into the crowd and began a script more, and the games parted. `put_stays` is to stop what does that, by the
//! INFERENCE that a record of a turn read before the put did it. It had nothing to put back there (`sown_ps_put_stays` 0, and
//! `_gone` and `_over` 0, on both PCs). It was a click's piece (`put_stays` says how that was found, from the numbers of two
//! games, and stands around these, too). No line of the log had said which record had moved whom, and the next one is to.
//!
//! So whoever was put somewhere in the last `LATELY` steps is looked at at a few places of a step (`Seen`), and when they stand
//! otherwise than at the place before, without another put, there is a line `n`: the key, the step, and four letters each for
//! where that was seen (from 1 on) with 2 if they stood still before and 1 if they do now, for how they stood, for how they
//! stand, and for what they were in; behind them the key of what they are in.
//! `sown_wm_lines`: how many lines, each PC's own; `sown_wm_full`: people there was no room for, goal 0. Both 0 without check=true.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::attention::{parent_of, runtime_of};
use super::events::count;
use super::put_stays::{Pose, are_apart};
use super::{asks, guided, leave, persons};

/// The letter of the lines.
const LETTER: u8 = b'n';
/// So long after a put somebody is looked at, in steps.
const LATELY: f64 = 150.0;
/// So many people are.
const ROOM: usize = 256;

/// Where in a step it was seen that somebody was moved: whatever moved them did it since the place before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seen {
    /// Behind X4's step and its scripts,
    Step = 1,
    /// before a record of a turn or a click's piece is written down,
    Record,
    /// behind that,
    Written,
    /// behind the owner's words about people,
    Word,
    /// or behind all this PC does after a step.
    After,
}

/// Somebody as they stood: their runtime ID, the step they were put in, what they were in, and their place there; None: they do
/// not stand still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stood {
    pub(super) runtime: u64,
    pub(super) put: f64,
    pub(super) parent: u64,
    pub(super) pose: Option<Pose>,
}

/// Nobody.
pub(super) const NOBODY: Stood = Stood { runtime: 0, put: 0.0, parent: 0, pose: None };
/// Those that are looked at.
static ALL: [Cell<Stood>; ROOM] = [const { Cell::new(NOBODY) }; ROOM];

/// See the head.
static LINES: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LINES, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
    ALL.iter().for_each(|own| own.set(NOBODY));
}

/// Each PC's own.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_wm_lines", LINES.load(Relaxed)).u64("sown_wm_full", FULL.load(Relaxed));
}

/// Whoever a script has put somewhere lately is looked at, at this place of a step.
pub(super) fn look(at: Seen) {
    if !asks::wanted() {
        return;
    }
    let from = gate::tick() as f64 - LATELY;
    for (runtime, put) in persons::put_lately().filter(|own| own.1 >= from) {
        let Some(person) = registry::find(runtime).map(Address::of) else { continue };
        let pose = persons::still(person).map(|at| at.load_plain::<Pose>());
        let now = Stood { runtime, put, parent: parent_of(person).map_or(0, runtime_of), pose };
        match kept(&ALL, now, from) {
            Some(was) if is_moved(&was, &now) => tell(at, &was, &now),
            Some(_) => {}
            None => count(&FULL),
        }
    }
}

/// What `list` had of whom is `now` so, which it keeps instead: nobody of one who is new. None: there is no room, for all others
/// were put somewhere since the step `from`.
pub(super) fn kept(list: &[Cell<Stood>], now: Stood, from: f64) -> Option<Stood> {
    let own = list.iter().find(|own| own.get().runtime == now.runtime);
    let place = own.or_else(|| list.iter().find(|own| own.get().runtime == 0 || own.get().put < from))?;
    let was = place.get();
    place.set(now);
    Some(if was.runtime == now.runtime { was } else { NOBODY })
}

/// Something has moved whom a script put there: it is the same put, and they stand otherwise. One who does not stand still is
/// moved all the time, and counts as they begin and as they end.
pub(super) fn is_moved(was: &Stood, now: &Stood) -> bool {
    let is_otherwise = match (&was.pose, &now.pose) {
        (Some(one), Some(other)) => are_apart(one, other),
        (one, other) => one.is_some() != other.is_some(),
    };
    was.runtime == now.runtime && was.put == now.put && (is_otherwise || was.parent != now.parent)
}

/// 16 bits of how somebody stands; 0: not still.
pub(super) fn word(pose: Option<&Pose>) -> u64 {
    let places = |pose: &Pose| {
        let all = pose.iter().enumerate().filter(|(at, _)| at % 4 != 3);
        all.fold(1, |sum, (_, &own)| lockstep::mix(sum ^ u64::from(own))) & 0xffff | 1
    };
    pose.map_or(0, places)
}

/// The line of whom something moved.
fn tell(at: Seen, was: &Stood, now: &Stood) {
    let key = |runtime: u64| leave::key_by_all(runtime).unwrap_or(0);
    let how = (at as u64) << 8 | u64::from(was.pose.is_some()) << 1 | u64::from(now.pose.is_some());
    let parts = guided::packed([how, word(was.pose.as_ref()), word(now.pose.as_ref()), key(was.parent)]);
    asks::of_ship(LETTER, key(now.runtime), gate::tick() as u32, parts, key(now.parent));
    count(&LINES);
}
