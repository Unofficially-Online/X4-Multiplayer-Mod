//! HOW A FAR SHIP IS ON ITS WAY, for the log of a test (check=true): of the first `SHIPS` far ships of a sector that is handed
//! over in flight a line each, `+` and its key, as they were told, behind each of their full updates from there on, and when all
//! are level (`missed`). A look says only that a ship's flight is otherwise at the end, not where it began.
//! The owner writes them in the steps they are of, the other PCs as they fly the missed steps, so the same line stands in another
//! step of their log: A READER GOES BY THE FIRST NUMBER, the step whose end the line is of. The first line of a ship that is
//! otherwise says it: the first one of all, the ship was told or put wrongly; a step only one PC has, they do not agree whose turn
//! it was; else that update came out otherwise.
//! Behind that number: one number of what both banks have of the last full update (`kept`), the one that is read
//! first; then eight numbers: x and y of the place, z and the speed ahead, the time of the last full update, how far on its leg
//! the ship is and how much of its speed it may fly, the turn that is left and the length of the leg, when the leg began, x and y
//! of where, and X4's marks of the leg. Of two in one number the first is the low half.
use x4::data::{linear_flight_control_model as linear, navigation_agent, pathing_state};
use x4::{Address, Cell, lockstep};

use super::onward::{BY_TURNS, Pilot};
use super::{asks, leave};

/// So many ships of a sector have a line.
pub(super) const SHIPS: usize = 16;
/// The owner goes on with them for so many steps, when no hand-over ends it.
const LATEST: u64 = 120;
/// In the far ships' flight model: where the leg began,
const FROM: usize = 0x70;
/// how far on it the ship is, one: at its end, and
const ON: usize = 0x90;
/// X4's marks of it: it has begun, there is no such, it turned as far as it has to.
const MARKS: usize = 0x94;
/// The turn that is left,
const TURNS: usize = 0x98;
/// how much of its speed the ship may fly while it turns,
const MAY: usize = 0x9c;
/// the length of the leg,
const LENGTH: usize = 0xa8;
/// and four marks of where it goes.
const GOES: usize = linear::SET_STATE_PENDING - 1;
/// In a bank: the speed ahead.
const AHEAD: usize = 0x48;

/// Ships whose lines go on, each with the time of its last full update.
pub(super) struct Followed([Cell<(u64, u64)>; SHIPS]);

impl Followed {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; SHIPS])
    }

    /// From now on ship `at` is the one with `key`, and had its last full update at `time`.
    pub(super) fn set(&self, at: usize, key: u64, time: u64) {
        self.0[at].set((key, time));
    }

    /// From now on none.
    pub(super) fn ends(&self) {
        self.0.iter().for_each(|own| own.set((0, 0)));
    }

    /// Their keys.
    pub(super) fn keys(&self) -> impl Iterator<Item = u64> {
        self.0.iter().map(|own| own.get().0).filter(|&key| key != 0)
    }

    /// The last full update of the ship with `key` was at `time`: it is one of them, and that is new.
    pub(super) fn is_new(&self, key: u64, time: u64) -> bool {
        let own = self.0.iter().find(|own| own.get().0 == key).filter(|own| key != 0 && own.get().1 != time);
        own.inspect(|own| own.set((key, time))).is_some()
    }
}

/// Those of a sector another PC has till now, and those of this PC's own.
static FOLLOWED: [Followed; 2] = [const { Followed::new() }; 2];
/// The step this PC read its own in.
static SINCE: Cell<u64> = Cell::new(0);

/// Another session begins.
pub(super) fn forget() {
    FOLLOWED.iter().for_each(Followed::ends);
}

/// The flight model of `agent`.
fn model_of(agent: Address) -> Address {
    agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>()
}

/// The time of the last full update of `agent`.
fn time_of(agent: Address) -> u64 {
    model_of(agent).offset(linear::proposed::LAST_STEP).load_plain::<u64>()
}

/// The line of the ship with `key` as it is behind step `step`; `bank` is the one that is read then.
fn tell(step: u64, key: u64, agent: Address, bank: Address) {
    let words = words(bank, model_of(agent));
    asks::of_words(b'+', key, step as u32, kept(agent, bank), words, asks::NAMED);
}

/// The first of `ships`, in the order of their keys, each with its autopilot and the bank of it that is read, are as they were
/// told, behind step `step`: of this PC's own sector, which it reads now (`is_own`), or of one it is about to fly on.
pub(super) fn begin(step: u64, is_own: bool, ships: impl Iterator<Item = (u64, Address, Address)>) {
    if !asks::wanted() {
        return;
    }
    let followed = &FOLLOWED[usize::from(is_own)];
    followed.ends();
    if is_own {
        SINCE.set(step);
    }
    for (at, (key, agent, bank)) in ships.take(SHIPS).enumerate() {
        followed.set(at, key, time_of(agent));
        tell(step, key, agent, bank);
    }
}

/// Behind step `step`, on every PC: which of this PC's own had a full update in it.
pub(super) fn after(step: u64) {
    if !asks::wanted() || step.wrapping_sub(SINCE.get()) > LATEST {
        return;
    }
    let own = &FOLLOWED[1];
    for key in own.keys() {
        let pilot = leave::here(key).and_then(Pilot::any).filter(|&(_, is_far)| is_far);
        if let Some((pilot, _)) = pilot.filter(|(pilot, _)| own.is_new(key, time_of(pilot.agent))) {
            tell(step, key, pilot.agent, pilot.bank());
        }
    }
}

/// The ship with `key` was flown on by the full update of step `step`, from bank `read` into the other.
pub(super) fn turned(step: u64, key: u64, agent: Address, read: Address) {
    if asks::wanted() && FOLLOWED[0].is_new(key, time_of(agent)) {
        tell(step, key, agent, other(agent, read));
    }
}

/// All `ships` of a sector are level behind step `step`, this PC's own (`is_own`) or not.
pub(super) fn end(step: u64, is_own: bool, ships: impl Iterator<Item = (u64, Address, Address)>) {
    if asks::wanted() {
        ships.take(SHIPS).for_each(|(key, agent, bank)| tell(step, key, agent, bank));
    }
    FOLLOWED[usize::from(is_own)].ends();
}

/// The other bank of `agent` than `bank`.
fn other(agent: Address, bank: Address) -> Address {
    let first = agent.offset(navigation_agent::STATE_BANKS);
    if bank == first { first.offset(pathing_state::BANK_SIZE as usize) } else { first }
}

/// See the head: the eight numbers of the ship with this `bank` and flight `model`.
pub(super) fn words(bank: Address, model: Address) -> [u64; asks::NAMED] {
    let two = |low: Address, high: Address| {
        u64::from(low.load_plain::<u32>()) | u64::from(high.load_plain::<u32>()) << 32
    };
    let of = |low: usize, high: usize| two(model.offset(low), model.offset(high));
    let time = |at: usize| model.offset(at).load_plain::<u64>();
    [
        two(bank, bank.offset(4)),
        two(bank.offset(8), bank.offset(AHEAD)),
        time(linear::proposed::LAST_STEP),
        of(ON, MAY),
        of(TURNS, LENGTH),
        time(linear::proposed::LEG_START),
        of(FROM, FROM + 4),
        of(GOES, MARKS),
    ]
}

/// One number of what the two banks of `agent` have of its last full update: first `bank`, then the other. Of each row X4 has
/// room for four and a turn tells three.
pub(super) fn kept(agent: Address, bank: Address) -> u64 {
    let told = || BY_TURNS.step_by(size_of::<u32>()).filter(|at| at % 16 != 12);
    let both = [bank, other(agent, bank)].into_iter().flat_map(|bank| told().map(move |at| bank.offset(at)));
    both.fold(0, |sum, at| lockstep::mix(sum ^ u64::from(at.load_plain::<u32>())))
}
