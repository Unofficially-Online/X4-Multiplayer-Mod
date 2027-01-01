//! A sector that goes on for its turn too. A turn of `turns` needs the sector to stand still for a second or two: that
//! harms nobody far from every player, but not where one is. It stands still so that there is a moment in which it is
//! the same on every PC, for the scripts that look into it. With what was told (`told`) a script sees the same on every
//! PC at any time, as long as it asks for nothing else than `COVERED`. So such a turn is a pass over the sector while it
//! goes on, as before a hand-over (`loose`), with the events since the last turn: when every PC has it, its events are
//! told, and until the next one everybody sees the sector as it says.
//! A sector stands still for its turn as before when a script waits for that, because it asked for something else; when
//! it is handed over; and once in `X4MP_SECTOR_FLOW` turns, for the checks that need it (`turns`, `held`). Unset, 0 and
//! 1: every turn stands still. The switch is the host's: it says on every PC which looks are answered at once.
//! BESIDE A PLAYER every turn goes on, whatever that switch says, unless a script waits for the sector (`goes_beside`). A turn that
//! began while nobody was there does not end when a player flies in, and the sector stood still around them until it was done.
//! MEASURED (owntug6-0570): PC 2 had the sector 98fcb since 717 and had begun its turn when its own player came in at 2,186; until
//! 2,259 neither the ship beside them nor the player's docking, autopilot or SETA had a step. `sown_fl_beside`: such turns,
//! `sown_fl_beside_not` those that stood all the same for a script; `sown_tu_stood_in`: steps in which a sector with a player in it
//! stood still for a turn (`turns`), and the goal is 0. Each PC's own numbers. `X4MP_SECTOR_BESIDE=0`: as before. Who comes from
//! elsewhere, by a far jump, has the turn go on from then on (`turns::flows_from_now`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::class_id;
use x4::data::script_property_number::proposed as property;
use x4::{Address, Row, net};

use super::pilot;
use super::plan::{self, NAMED_MAX};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_FLOW";
/// 0: a turn beside a player stands still like any other.
const BESIDE: &CStr = c"X4MP_SECTOR_BESIDE";
/// `pieces::MORE` of such a turn's piece.
pub(super) const GOES_ON: u64 = 2;

/// What a script can ask of a ship or a station and gets the same answer to on every PC between two turns: where it is
/// and how it flies (`told`), and the sector it is in, which changes by a record alone. The other properties that ask
/// X4 for a place take one it keeps for the picture (`Component::GetWorldTransform`).
const COVERED: [u32; 12] = [
    property::BBOX_DISTANCE_TO,
    property::CLUSTER,
    property::DISTANCE_TO,
    property::POSITION,
    property::RELATIVE_POSITION,
    property::RELATIVE_ROTATION,
    property::RELATIVE_SPEED,
    property::RELATIVE_VELOCITY,
    property::ROTATION,
    property::SECTOR,
    property::SPEED,
    property::VELOCITY,
];

/// The sector has no such turn now,
const NONE: u32 = 0;
/// it is to be read for one,
const DUE: u32 = 1;
/// and it is read, or its piece is on its way.
const UNDER_WAY: u32 = 2;

/// The turns that need no stop, of the sectors this PC decides for, by their place in the plan.
pub(super) struct Flows<const N: usize> {
    /// NONE, DUE or UNDER_WAY.
    stage: [AtomicU32; N],
    /// Those since the sector stood still last.
    turns: [AtomicU32; N],
    /// The how manieth call of all it waits for since,
    called: [AtomicU64; N],
    /// and how many there were.
    calls: AtomicU64,
}

impl<const N: usize> Flows<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            stage: [const { AtomicU32::new(NONE) }; N],
            turns: [const { AtomicU32::new(0) }; N],
            called: [const { AtomicU64::new(0) }; N],
            calls: AtomicU64::new(0),
        }
    }

    /// The next turn of the sector at `place` needs no stop: one in `round` does.
    pub(super) fn go_on(&self, place: usize, round: u32) -> bool {
        self.turns[place].load(Relaxed) + 1 < round
    }

    /// Its turn is next, unless it has one.
    pub(super) fn call(&self, place: usize) {
        if self.stage[place].load(Relaxed) == NONE {
            self.stage[place].store(DUE, Relaxed);
            self.called[place].store(self.calls.fetch_add(1, Relaxed), Relaxed);
        }
    }

    /// Of those that wait to be read the one with the least has waited longest.
    pub(super) fn called(&self, place: usize) -> u64 {
        self.called[place].load(Relaxed)
    }

    /// It waits to be read.
    pub(super) fn is_due(&self, place: usize) -> bool {
        self.stage[place].load(Relaxed) == DUE
    }

    /// It is read, or its piece is on its way: it does not stand still before every PC has that.
    pub(super) fn is_under_way(&self, place: usize) -> bool {
        self.stage[place].load(Relaxed) == UNDER_WAY
    }

    /// It is read from now on.
    pub(super) fn begin(&self, place: usize) {
        self.stage[place].store(UNDER_WAY, Relaxed);
    }

    /// Every PC has it.
    pub(super) fn end(&self, place: usize) {
        self.stage[place].store(NONE, Relaxed);
        self.turns[place].fetch_add(1, Relaxed);
    }

    /// It is not read any longer, or not at all: the sector stands still, or is another PC's now.
    pub(super) fn leave(&self, place: usize) {
        self.stage[place].store(NONE, Relaxed);
        self.turns[place].store(0, Relaxed);
    }
}

/// This PC's.
pub(super) static FLOWS: Flows<NAMED_MAX> = Flows::new();
/// One turn in so many needs a stop; 0 and 1: every one.
static ROUND: AtomicU32 = AtomicU32::new(0);

/// Such turns, of every owner: the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// The bytes of this PC's,
static BYTES: AtomicU64 = AtomicU64::new(0);
/// and of the longest.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Turns that stood still because a script waited for that.
static WANTED: AtomicU64 = AtomicU64::new(0);
/// Looks of conditions that did not have to wait: the same on every PC.
static ANSWERED: AtomicU64 = AtomicU64::new(0);
/// Turns of sectors a player is in, by the rule `near`: none stands still. Then those of them a script waited for all the
/// same: it goes on waiting, so a mission may stand.
static PLAYED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// See `goes_beside`: it is so,
static GOES_BESIDE: AtomicBool = AtomicBool::new(true);
/// and the turns that went on for it, and those that stood still for a script.
static BESIDES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Objects of the others' pieces that are not here, or otherwise.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The most microseconds the end of one took.
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let round = text.get(..length).and_then(plan::number).and_then(|round| u32::try_from(round).ok());
    ROUND.store(round.unwrap_or(0), Relaxed);
    (0..NAMED_MAX).for_each(|place| FLOWS.leave(place));
    GOES_BESIDE.store(net::environment_variable(BESIDE, &mut text) == 0 || text[0] != b'0', Relaxed);
    BESIDES.iter().for_each(|own| own.store(0, Relaxed));
}

/// The next turn of a sector needs no stop, for this PC's own player may fly into it before one is over (`is_beside`); a script that
/// `waits` for a stop gets it all the same.
pub(super) fn goes_beside(is_beside: bool, waits: impl FnOnce() -> bool) -> bool {
    if !is_beside || !GOES_BESIDE.load(Relaxed) {
        return false;
    }
    let waits = waits();
    BESIDES[usize::from(waits)].fetch_add(1, Relaxed);
    !waits
}

/// The next turn of the sector at `place` needs no stop. `waits`: a script waits for one.
pub(super) fn go_on(place: usize, waits: impl FnOnce() -> bool) -> bool {
    if !FLOWS.go_on(place, ROUND.load(Relaxed)) {
        return false;
    }
    let waits = waits();
    if waits {
        WANTED.fetch_add(1, Relaxed);
    }
    !waits
}

/// The sector of a turn has a player in it, and goes on; a script `waits` for it.
pub(super) fn count_played(waits: bool) {
    PLAYED[0].fetch_add(1, Relaxed);
    PLAYED[1].fetch_add(waits.into(), Relaxed);
}

/// `number` is a property every PC answers alike at any time.
pub(super) fn covers(number: u32) -> bool {
    COVERED.contains(&number)
}

/// A condition asks for the property `number` of the object at `object`: it needs not wait for the sector's next stop.
pub(super) fn answers(object: Address, number: u32) -> bool {
    let is_station = || object.component().and_then(|own| own.is_class(class_id::proposed::STATION as i32));
    let at_once =
        ROUND.load(Relaxed) > 1 && covers(number) && (pilot::is_ship(object) || is_station() == Some(true));
    if at_once {
        ANSWERED.fetch_add(1, Relaxed);
    }
    at_once
}

/// This PC's piece has this many bytes.
pub(super) fn sent(bytes: u64) {
    BYTES.fetch_add(bytes, Relaxed);
    LONGEST.fetch_max(bytes, Relaxed);
}

/// Every PC in the same step: such a turn is done; it took `us` here, and `missing` of its objects were not here or
/// otherwise.
pub(super) fn count_done(us: u64, missing: u64) {
    DONE.fetch_add(1, Relaxed);
    US.fetch_max(us, Relaxed);
    MISSING.fetch_add(missing, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_fl_round", ROUND.load(Relaxed));
    row.u64("sown_fl_done", DONE.load(Relaxed));
    row.u64("sown_fl_bytes", BYTES.load(Relaxed));
    row.u64("sown_fl_longest", LONGEST.load(Relaxed));
    row.u64("sown_fl_wanted", WANTED.load(Relaxed));
    row.u64("sown_fl_answered", ANSWERED.load(Relaxed));
    row.u64("sown_fl_missing", MISSING.load(Relaxed));
    row.u64("sown_fl_us_max", US.load(Relaxed));
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_fl_played", PLAYED[0].load(Relaxed));
    row.u64("sown_fl_asks", PLAYED[1].load(Relaxed));
}

/// The part of the `PERF_NOW` row: `PERF_LAST` has no room left for a long game.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_fl_beside", BESIDES[0].load(Relaxed));
    row.u64("sown_fl_beside_not", BESIDES[1].load(Relaxed));
}
