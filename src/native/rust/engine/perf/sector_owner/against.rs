//! A PLAYER'S SHIP THAT IS FLOWN AGAINST ANOTHER THING comes into a piece as its ZONE sees it.
//! X4 flies a player's ship by hand that is within 10 m of a large object in that object's frame: the controller keeps which one it
//! is, where that is and how it moves, and its own numbers for the ship, now and a step ago, are seen from there (READING,
//! 0xd9a410 picks it anew in each step, 0xd9b3a0 turns the numbers over). A piece tells those numbers (`level`), and told neither
//! the object nor its frame.
//! MEASURED (sr19-ride, 0519, four players, 1,748) what came of it: player 2 flew by hand past the ring of a super highway and onto
//! it. On their own PC the ship came out straight along the highway. The three others took the numbers for ones of the zone,
//! and it came out a quarter turn aside. X4 lays the highway's frame where a player's ship is, so it was laid otherwise there from
//! that step on, and in 1,865 and 1,929 another ship on it was 0.09 mm elsewhere. The logs of 0519 on that machine name twelve
//! crossings of players' ships: this is the only one that was unlike, and the only one with such an object. That the other
//! ship's 0.09 mm come of the frame is INFERENCE.
//! The late join had the same fault and takes the object along (pilot_join_modules/frames.h). Here it is not wanted: the ship
//! leaves that object behind when it changes its space, and X4 would find it anew behind a meeting.
//! So: `Seen` turns the numbers over before they are told, as X4 does. That is a matter of the controller's own numbers alone, done
//! on one PC, and all take what comes out. And before the state of the piece goes in every PC lets go of what the ship is
//! flown against there (`lets_go`, X4's own call): on the PC that told it the new numbers would else be taken for ones of
//! that object. X4 tells its scripts when a ship is let go by a change of its space; that was one PC's alone, and is
//! nobody's now.
//! `sown_hc_held`: ships that came into a piece so, the same on every PC; those this PC had to let go; and those it still held
//! behind that (goal 0).
//! Not covered: what the ship's agent stands on while X4's autopilot flies it; X4 flies nothing against an object then.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::player_controller;
use x4::{Address, Row};

use super::events::count;
use super::level;
use super::stepped::{AGAINST, FRAME, POSE};

/// Four numbers as X4 keeps a place or an axis; the fourth says nothing.
pub(super) type Four = [f32; 4];

/// The bytes of one,
const FOUR: usize = size_of::<Four>();
/// The speed and the spin that go with `POSE`,
const MOTION: usize = 0x160;
/// and the same a step ago: speed and spin first, then the place and the axes.
const MOTION_BEFORE: usize = 0x220;
/// See `MOTION_BEFORE`.
const POSE_BEFORE: usize = 0x240;

/// Ships that came into a piece as their zone sees them,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those let go here,
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// and those that were held still.
static HELD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &LET_GO, &HELD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Where a thing is, how it is turned and how it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Way {
    /// Its place,
    pub(super) at: Four,
    /// its three axes,
    pub(super) axes: [Four; 3],
    /// its speed
    pub(super) speed: Four,
    /// and its spin.
    pub(super) spin: Four,
}

impl Way {
    /// `own`, an arm or an axis or a speed seen from here, along the axes this is seen in.
    fn along(&self, own: Four) -> Four {
        let [x, y, z, _] = own;
        let [right, up, ahead] = self.axes;
        let part = |i: usize| z * ahead[i] + x * right[i] + y * up[i];
        [part(0), part(1), part(2), 0.0]
    }

    /// `pose`, a place and three axes seen from here, as this is seen.
    fn pose(&self, [at, axes @ ..]: [Four; 4]) -> [Four; 4] {
        let [right, up, ahead] = axes.map(|own| self.along(own));
        [sum(self.along(at), self.at), right, up, ahead]
    }

    /// `motion`, a speed and a spin seen from here, of what is at `arm` (`along`) from here.
    fn motion(&self, [speed, spin]: [Four; 2], arm: Four) -> [Four; 2] {
        let turns = sum(sum(self.along(speed), self.speed), cross(self.spin, arm));
        [turns, sum(self.along(spin), self.spin)]
    }
}

/// `a` and `b`.
fn sum(a: Four, b: Four) -> Four {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], 0.0]
}

/// How fast a spin of `spin` moves what is at `arm`.
fn cross(spin: Four, arm: Four) -> Four {
    let part = |i: usize, j: usize| arm[j] * spin[i] - arm[i] * spin[j];
    [part(1, 2), part(2, 0), part(0, 1), 0.0]
}

/// A controller's own numbers for its ship, now and a step ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Seen {
    /// Place and axes,
    pub(super) pose: [Four; 4],
    /// speed and spin,
    pub(super) motion: [Four; 2],
    /// and both a step ago.
    pub(super) before: ([Four; 4], [Four; 2]),
}

impl Seen {
    /// These, seen from `frame`, as they are seen from where that is. As X4 has it, the speed a step ago is that of the
    /// place where the ship is now.
    pub(super) fn turned(&self, frame: &Way) -> Self {
        let arm = frame.along(self.pose[0]);
        let (pose, motion) = self.before;
        Self {
            pose: frame.pose(self.pose),
            motion: frame.motion(self.motion, arm),
            before: (frame.pose(pose), frame.motion(motion, arm)),
        }
    }

    /// The word at `offset` of the controller, when it is one of these.
    pub(super) fn word(&self, offset: usize) -> Option<u64> {
        let (pose, motion) = &self.before;
        let rows: [(usize, &[Four]); 4] =
            [(POSE, &self.pose), (MOTION, &self.motion), (MOTION_BEFORE, motion), (POSE_BEFORE, pose)];
        rows.into_iter().find_map(|(from, own)| {
            let into = offset.checked_sub(from)?;
            let [x, y, z, w] = own.get(into / FOUR)?.map(|number| u64::from(number.to_bits()));
            Some(if into % FOUR == 0 { x | y << 32 } else { z | w << 32 })
        })
    }
}

/// What the ship of the controller at `hands` is flown against, null: nothing.
fn held_by(hands: Address) -> Address {
    hands.offset(AGAINST).load_plain::<Address>()
}

/// The numbers of the controller at `hands` as its ship's zone sees them, None: they are so already.
pub(super) fn from_zone(hands: Address) -> Option<Seen> {
    if held_by(hands).is_null() {
        return None;
    }
    let four = |at: usize| hands.offset(at).load_plain::<Four>();
    let pose = |from: usize| -> [Four; 4] { core::array::from_fn(|row| four(from + FOUR * row)) };
    let motion = |from: usize| [four(from), four(from + FOUR)];
    let from = FRAME.start * size_of::<u64>();
    let [at, axes @ ..] = pose(from);
    let [speed, spin] = motion(from + 4 * FOUR);
    let seen =
        Seen { pose: pose(POSE), motion: motion(MOTION), before: (pose(POSE_BEFORE), motion(MOTION_BEFORE)) };
    Some(seen.turned(&Way { at, axes, speed, spin }))
}

/// Every PC, in the step in which a ship comes in that was told so.
pub(super) fn came() {
    count(&TOLD);
}

/// Every PC, before the state of its piece goes into the live `ship` of a player: it is flown against nothing from now on.
pub(super) fn lets_go(ship: Address) {
    let Some(hands) = level::hands_of(ship).filter(|&own| !held_by(own).is_null()) else { return };
    count(&LET_GO);
    let against = player_controller::proposed::function::FLY_AGAINST;
    against.as_c_fn::<extern "C" fn(Address, Address)>()(hands, Address::NULL);
    if !held_by(hands).is_null() {
        count(&HELD);
    }
}

/// The part of the `PERF_HANDS` row, see above.
pub(super) fn fields(row: &mut Row<'_>) {
    row.key("sown_hc_held").append_u64(TOLD.load(Relaxed));
    row.append_text("/").append_u64(LET_GO.load(Relaxed));
    row.append_text("/").append_u64(HELD.load(Relaxed));
}
