//! Where a ship is, and what sets one PC's copy right when its pilot's PC says it is elsewhere. Pure arithmetic.
use x4::math::{fabsf, sqrtf};

/// Three numbers of X4's: a place in metres, a direction, a speed.
pub(super) type Three = [f32; 3];
/// The ship's own axes seen from the sector, one a row, as X4 keeps them.
pub(super) type Turn = [Three; 3];

/// Metres, metres a second: nearer than this is the same.
const SAME: f32 = 0.5;
/// The same for each number of a turn: about half a degree.
const SAME_TURN: f32 = 0.01;
/// Steps a ship on a planned way may be late or early on another PC. Its autopilot goes on a step later there, and it
/// flies the same way that much behind: nobody sees it, and a set makes X4 plan the way anew.
const LATE: f32 = 2.0;
/// Metres more, for the slow ones.
const BESIDE: f32 = 2.0;
/// Seconds a ship on a planned way may be ahead or behind on that way: a set makes X4 plan anew, and a fresh plan flies
/// ahead of the pilot's older one again at once, so the copy would jump back and forth.
const AHEAD: f32 = 1.0;
/// Metres: that many at most.
const AHEAD_MOST: f32 = 200.0;
/// Metres beside the way for each metre ahead or behind on it: a ship that turns a quarter radian in that second.
const BEND: f32 = 0.125;
/// Metres a second: slower than this a ship on a planned way must point the same way too. Where it points when it goes
/// off decides when it is round and fast.
const SLOW: f32 = 10.0;
/// Metres: farther apart than this a copy is not moved by the difference but put where the ship is.
const FAR: f32 = 1_000.0;
/// Seconds a told place is carried on at its speed, at most.
const LONGEST: f64 = 2.0;
/// Steps a ship is flown on (`Place::flown_on`), at most: about two seconds.
const STEPS_MOST: u64 = 64;
/// Of those the first ones, in which it goes on flying faster, or slower, from step to step: nobody brakes for ever.
const GAIN_STEPS: u64 = 20;
/// No place in a sector is farther out, no speed higher.
const MOST: f32 = 1.0e8;

/// Where a ship is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    /// The ship, by the key every PC knows it by,
    pub(super) ship: u64,
    /// and its sector.
    pub(super) sector: u64,
    /// X4's game time.
    pub(super) time: f64,
    /// Where in the sector.
    pub(super) at: Three,
    /// How it is turned.
    pub(super) turn: Turn,
    /// How fast it flies
    pub(super) speed: Three,
    /// and turns.
    pub(super) spin: Three,
    /// It flies free in space: it is in no dock.
    pub(super) free: bool,
    /// The docking bay it lies in, by the key every PC knows it by; 0: none, or one without a key.
    pub(super) dock: u64,
    /// It is the player's own ship, they at its helm or aboard. False: they are in another player's, or on a station.
    pub(super) flown: bool,
    /// X4 flies it on a way it planned: autopilot, or no player's hands. Of this PC's own places only, not told.
    pub(super) planned: bool,
}

/// `a + b * by`.
fn plus(a: Three, b: Three, by: f32) -> Three {
    core::array::from_fn(|i| a[i] + b[i] * by)
}

/// `a - b`.
fn minus(a: Three, b: Three) -> Three {
    plus(a, b, -1.0)
}

/// The two multiplied: the part of one along the other.
pub(super) fn dot(a: Three, b: Three) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How long it is.
fn length(a: Three) -> f32 {
    sqrtf(dot(a, a))
}

/// `a`, one long; None when it has no length.
fn unit(a: Three) -> Option<Three> {
    let long = length(a);
    (long.is_finite() && long > 1.0e-6).then(|| a.map(|part| part / long))
}

/// The third axis to two.
fn cross(a: Three, b: Three) -> Three {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `first`, then `then`.
fn turned(first: Turn, then: Turn) -> Turn {
    first.map(|row| plus(plus(then[0].map(|part| part * row[0]), then[1], row[1]), then[2], row[2]))
}

/// The turn that undoes it.
fn back(turn: Turn) -> Turn {
    core::array::from_fn(|i| core::array::from_fn(|j| turn[j][i]))
}

/// Three straight axes again after rounding; None when it is no turn.
fn straight(turn: Turn) -> Option<Turn> {
    let ahead = unit(turn[2])?;
    let right = unit(cross(turn[1], ahead))?;
    Some([right, cross(ahead, right), ahead])
}

/// The turn about the axis `half` by twice the angle whose tangent is its length: for a small one half the angle, along
/// the axis. By plain arithmetic, no sine: every PC gets the same bits. As X4 turns a ship on by its spin (0xd8a680).
fn small_turn(half: Three) -> Turn {
    let whole = 1.0 / sqrtf(1.0 + dot(half, half));
    let ([x, y, z], w) = (half.map(|part| part * whole), whole);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

impl Place {
    /// Every number can be one of X4's, and the turn is one.
    pub(super) fn is_possible(&self) -> bool {
        let numbers = [self.at, self.speed, self.spin];
        let known = numbers.iter().flatten().all(|&part| part.is_finite() && fabsf(part) <= MOST);
        let turns = straight(self.turn).is_some_and(|own| is_same_turn(own, self.turn, SAME_TURN));
        known && turns && self.time.is_finite() && self.ship != 0 && self.sector != 0
    }

    /// The same ship `steps` steps of `step` seconds later, `STEPS_MOST` at most, when it flies and turns on as it does now,
    /// as a ship is flown round a curve: its speed turns with it. In each step it flies `gain` metres a second faster than in
    /// the one before, slower when that is below 0, until it stands. None: its numbers are none.
    pub(super) fn flown_on(&self, steps: u64, step: f32, gain: f32) -> Option<Self> {
        let turn = small_turn(self.spin.map(|part| part * step * 0.5));
        let mut new = *self;
        let mut fast = length(self.speed);
        for nth in 0..steps.min(STEPS_MOST) {
            [new.speed, ..] = turned([new.speed; 3], turn);
            // Who stands has no way to go faster on.
            if fast > 0.0 && gain != 0.0 && nth < GAIN_STEPS {
                let next = (fast + gain).max(0.0);
                // in between it flew as fast as in the middle of the two
                new.at = plus(new.at, new.speed, step * (fast + next) * 0.5 / fast);
                new.speed = new.speed.map(|part| part * (next / fast));
                fast = next;
            } else {
                new.at = plus(new.at, new.speed, step);
            }
            new.turn = turned(new.turn, turn);
        }
        new.turn = straight(new.turn)?;
        new.is_possible().then_some(new)
    }

    /// The same ship in the same place, but for what nobody sees.
    fn is_same(&self, other: &Self) -> bool {
        self.sector == other.sector
            && self.is_near(other, SAME)
            && length(minus(self.speed, other.speed)) <= SAME
            && is_same_turn(self.turn, other.turn, SAME_TURN)
    }

    /// At most `metres` from the other one's place; both in one sector.
    fn is_near(&self, other: &Self, metres: f32) -> bool {
        length(minus(self.at, other.at)) <= metres
    }

    /// The other one is ahead of this one or behind it on the way it flies, by a second's way at most, and at most
    /// `beside` metres off that way, or a little more in a bend.
    fn is_ahead_or_behind(&self, other: &Self, beside: f32) -> bool {
        let Some(way) = unit(self.speed) else { return false };
        let off = minus(other.at, self.at);
        let along = fabsf(dot(off, way));
        let aside = length(plus(off, way, -dot(off, way)));
        along <= (length(self.speed) * AHEAD).min(AHEAD_MOST) && aside <= beside + along * BEND
    }

    /// The ship was told to be here; this PC had it at `then` in the same step and has it at `now`: on its way, a few
    /// steps of `step` seconds late or early at most (`Right`), or up to a second on the same way (`Ahead`). None: not on
    /// its way.
    fn on_its_way(&self, then: &Self, now: &Self, step: f32) -> Option<Answer> {
        let (late, speed) = (LATE * step, length(self.speed));
        let far = BESIDE + late * speed;
        if self.sector == then.sector {
            let turn = SAME_TURN + late * length(self.spin);
            if speed < SLOW && !is_same_turn(self.turn, then.turn, turn) {
                return None;
            }
            let ahead = self.is_ahead_or_behind(then, far).then_some(Answer::Ahead);
            return if self.is_near(then, far) { Some(Answer::Right) } else { ahead };
        }
        // one of the two had crossed already, the other has since
        let there = self.sector == now.sector && self.later(now.time).is_near(now, far);
        there.then_some(Answer::Right)
    }

    /// Where it is at the game time `time` when it flies on as it does.
    pub(super) fn later(&self, time: f64) -> Self {
        let mut later = *self;
        later.at = plus(self.at, self.speed, since(self.time, time));
        later.time = time;
        later
    }
}

/// Whether two turns are the same, but for `most` in each number.
fn is_same_turn(a: Turn, b: Turn, most: f32) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| fabsf(a - b) <= most)
}

/// Seconds between two game times.
fn since(from: f64, to: f64) -> f32 {
    let time = to - from;
    if time > 0.0 { time.min(LONGEST) as f32 } else { 0.0 }
}

/// What became of a place that was set, by where the ship is one step later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Landing {
    /// The ship flew on from the new place, not from the old one.
    pub(super) stood: bool,
    /// Metres from where it should be.
    pub(super) off: f32,
}

/// The ship was put to `meant` when it was at `before`, and is at `got` a step later.
pub(super) fn landing(meant: &Place, before: &Place, got: &Place) -> Landing {
    let off = |from: &Place| length(minus(got.at, from.later(got.time).at));
    let here = got.sector == meant.sector;
    Landing { stood: here && (before.sector != got.sector || off(meant) < off(before)), off: off(meant) }
}

/// What a told place means for this PC's copy of the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    /// The copy was there, or lies in the same dock but for the dock's own place, or flies the same planned way a
    /// moment behind or ahead: leave it alone.
    Right,
    /// It flies the same planned way, but up to a second ahead or behind: leave it alone, a set would not bring it
    /// nearer. Only a fresh plan on every PC does (anew.rs).
    Ahead,
    /// The copy has to be here now.
    Set(Place),
}

/// The ship was at `told`; this PC had it at `then` in the same step and has it at `now`. `step`: a step's seconds.
/// A copy in the same sector and near is moved by the difference alone: what both PCs worked out since then stays, so a
/// pilot who turned or braked meanwhile is where they are. Else the copy goes where the ship must be by now.
/// `anew`: every PC plans the ship's way anew now, so the copy has to begin where the ship is.
pub(super) fn answer(told: &Place, then: &Place, now: &Place, step: f32, anew: bool) -> Answer {
    if told.ship == then.ship && told.is_same(then) {
        return Answer::Right;
    }
    let one = told.ship == then.ship && told.ship == now.ship;
    let is_left = one && now.planned && told.free && !anew;
    if let Some(way) = told.on_its_way(then, now, step).filter(|_| is_left) {
        return way;
    }
    let near = one && told.sector == then.sector && told.sector == now.sector && told.is_near(then, FAR);
    if near && !told.free {
        return Answer::Right;
    }
    let mut new = told.later(now.time);
    if near {
        let faster = minus(told.speed, then.speed);
        let moved = plus(minus(told.at, then.at), faster, since(told.time, now.time));
        new.at = plus(now.at, moved, 1.0);
        new.speed = plus(now.speed, faster, 1.0);
        new.spin = plus(now.spin, minus(told.spin, then.spin), 1.0);
        let turn = turned(now.turn, turned(back(then.turn), told.turn));
        new.turn = straight(turn).unwrap_or(told.turn);
    }
    Answer::Set(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No turn at all.
    const STRAIGHT: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    /// A step's seconds.
    const STEP: f32 = 1.0 / 60.0;
    /// Nose to the side: a quarter turn about the ship's own up.
    const SIDE: Turn = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    /// Nose up.
    const UP: Turn = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];

    /// A ship of player 2's that flies ahead at 100 m/s.
    fn ship(time: f64, at: Three) -> Place {
        Place {
            ship: 7,
            sector: 9,
            time,
            at,
            turn: STRAIGHT,
            speed: [0.0, 0.0, 100.0],
            spin: [0.0; 3],
            free: true,
            dock: 0,
            flown: true,
            planned: false,
        }
    }

    /// The new place of an answer that has one.
    fn set(answer: Answer) -> Place {
        match answer {
            Answer::Set(place) => place,
            left => panic!("the copy is not right: {left:?}"),
        }
    }

    /// What the message means while nobody plans anew.
    fn answer(told: &Place, then: &Place, now: &Place, step: f32) -> Answer {
        super::answer(told, then, now, step, false)
    }

    /// A ship that turns to its right flies on round that curve and points along it; one that does not turn flies straight,
    /// and one that is told in no step stays as it is.
    #[test]
    fn a_ship_flies_on_round_its_curve() {
        let own = ship(10.0, [1.0, 2.0, 3.0]);
        let straight = own.flown_on(30, STEP, 0.0).expect("a place");
        assert!(way(straight.at, [1.0, 2.0, 53.0]) < 0.01 && straight.turn == STRAIGHT);
        assert_eq!(own.flown_on(0, STEP, 0.0), Some(own));
        // a quarter turn in a second about its own up, right handed: from ahead to its right, on a circle of 64 m
        let quarter = core::f32::consts::FRAC_PI_2;
        let turning = Place { spin: [0.0, quarter, 0.0], ..own };
        let new = turning.flown_on(60, STEP, 0.0).expect("a place");
        let round = 100.0 / quarter;
        assert!(way(new.at, [1.0 + round, 2.0, 3.0 + round]) < 1.5, "{:?}", new.at);
        assert!(way(new.speed, [100.0, 0.0, 0.0]) < 0.1 && way(new.turn[2], [1.0, 0.0, 0.0]) < 0.001);
        assert!(way(new.turn[0], [0.0, 0.0, -1.0]) < 0.001 && way(new.turn[1], [0.0, 1.0, 0.0]) < 0.001);
        // not for ever, and no number is no place
        assert_eq!(turning.flown_on(STEPS_MOST, STEP, 0.0), turning.flown_on(9_999, STEP, 0.0));
        assert_eq!(Place { speed: [f32::NAN, 0.0, 0.0], ..own }.flown_on(1, STEP, 0.0), None);
    }

    /// One that brakes is not as far as one that flies on as fast, one that speeds up is farther; who has stopped stays, and
    /// who stands does not set out. In a curve the way is the same, only slower.
    #[test]
    fn a_ship_that_brakes_flies_on_braking() {
        // 100 m/s, 5 less in each step of a tenth of a second: 0.1 * (97.5 + 92.5 + ...) in ten steps
        let own = ship(10.0, [0.0; 3]);
        let slower = own.flown_on(10, 0.1, -5.0).expect("a place");
        assert!(way(slower.at, [0.0, 0.0, 75.0]) < 0.01 && way(slower.speed, [0.0, 0.0, 50.0]) < 0.01);
        let faster = own.flown_on(10, 0.1, 5.0).expect("a place");
        assert!(way(faster.at, [0.0, 0.0, 125.0]) < 0.01 && way(faster.speed, [0.0, 0.0, 150.0]) < 0.01);
        // never backwards
        let stops = own.flown_on(15, 0.1, -30.0).expect("a place");
        assert!(stops.speed == [0.0; 3] && way(stops.at, [0.0, 0.0, 17.0]) < 0.01, "{:?}", stops.at);
        assert_eq!(own.flown_on(60, 0.1, -30.0).map(|own| own.at), Some(stops.at));
        let stands = Place { speed: [0.0; 3], ..own };
        assert_eq!(stands.flown_on(30, 0.1, 5.0), Some(stands));
        // no faster behind the last step of it
        let long = own.flown_on(STEPS_MOST, 0.1, 5.0).expect("a place");
        assert!(way(long.speed, [0.0, 0.0, 100.0 + 5.0 * GAIN_STEPS as f32]) < 0.01);
        let turning = Place { spin: [0.0, 1.0, 0.0], ..own };
        let [even, slow] = [0.0, -5.0].map(|gain| turning.flown_on(10, 0.1, gain).expect("a place"));
        assert!(way(even.speed.map(|part| part * 0.5), slow.speed) < 0.01 && even.turn == slow.turn);
    }

    /// Metres between two.
    fn way(from: Three, to: Three) -> f32 {
        length(minus(to, from))
    }

    /// The new place stood when the ship flew on from there; X4 kept the old one when it flew on from that.
    #[test]
    fn a_set_place_stands_or_not() {
        let before = ship(10.0, [0.0; 3]);
        let meant = ship(10.0, [2.0, 0.0, 0.0]);
        let step = 1.0 / 32.0;
        let stood = landing(&meant, &before, &meant.later(10.0 + step));
        assert!(stood.stood && stood.off < 0.01);
        let lost = landing(&meant, &before, &before.later(10.0 + step));
        assert!(!lost.stood && lost.off > 1.99);
        let away = Place { sector: 8, ..before };
        assert!(landing(&meant, &away, &meant.later(10.0 + step)).stood);
        assert!(!landing(&meant, &away, &away.later(10.0 + step)).stood);
    }

    /// Together both PCs work out the same: nothing may ever be written, however the ship flew on since.
    #[test]
    fn a_right_copy_is_left_alone() {
        let told = ship(10.0, [5.0, 6.0, 7.0]);
        let mut now = ship(10.25, [900.0, 6.0, 7.0]);
        now.turn = SIDE;
        assert_eq!(answer(&told, &told, &now, STEP), Answer::Right);
        let mut then = told;
        then.at[0] += 0.4;
        assert_eq!(answer(&told, &then, &now, STEP), Answer::Right);
    }

    /// The copy keeps what it flew since then, and gets the difference: place, speed and turn.
    #[test]
    fn a_near_copy_moves_by_the_difference() {
        let told = ship(10.0, [0.0, 0.0, 0.0]);
        let mut then = ship(10.0, [20.0, 0.0, -30.0]);
        then.speed = [0.0, 0.0, 90.0];
        let mut now = then;
        (now.time, now.at) = (10.5, [20.0, 40.0, 0.0]);
        let new = set(answer(&told, &then, &now, STEP));
        // 30 m behind, and 10 m/s too slow for half a second
        assert_eq!(new.at, [0.0, 40.0, 35.0]);
        assert_eq!(new.speed, [0.0, 0.0, 100.0]);
        assert_eq!(new.time, 10.5);
    }

    /// Seen from the sector, the copy turns by what it was wrong, after what it turned itself since.
    #[test]
    fn a_near_copy_turns_by_the_difference() {
        let mut told = ship(10.0, [0.0; 3]);
        told.turn = SIDE;
        let then = ship(10.0, [0.0; 3]);
        let mut now = then;
        assert!(is_same_turn(set(answer(&told, &then, &now, STEP)).turn, SIDE, SAME_TURN));
        now.turn = UP;
        let new = set(answer(&told, &then, &now, STEP)).turn;
        assert!(is_same_turn(new, turned(UP, SIDE), SAME_TURN));
        assert!(is_same_turn(turned(new, back(new)), STRAIGHT, SAME_TURN));
    }

    /// On autopilot the copy flies the same way a step behind: at 2,400 m/s that is 40 m, and it is left alone. By
    /// hand, or farther off, it is set.
    #[test]
    fn a_planned_way_is_left_alone() {
        let speed = [0.0, 0.0, 2_400.0];
        let fast = |time, ahead| Place { speed, planned: true, ..ship(time, [0.0, 0.0, ahead]) };
        let told = Place { planned: false, ..fast(10.0, 40.0) };
        let (then, now) = (fast(10.0, 0.0), fast(10.15, 360.0));
        assert_eq!(answer(&told, &then, &now, STEP), Answer::Right);
        let by_hand = Place { planned: false, ..now };
        assert!(matches!(answer(&told, &then, &by_hand, STEP), Answer::Set(_)));
        let far = Place { at: [90.0, 0.0, 40.0], ..then };
        assert!(matches!(answer(&told, &far, &now, STEP), Answer::Set(_)));
        assert_eq!(answer(&told, &far, &now, STEP * 6.0), Answer::Right, "SETA's steps are longer");
        // at rest two metres count
        let rest = |east| Place { speed: [0.0; 3], planned: true, ..ship(10.0, [east, 0.0, 0.0]) };
        assert_eq!(answer(&rest(0.0), &rest(1.9), &rest(1.9), STEP), Answer::Right);
        assert!(matches!(answer(&rest(0.0), &rest(2.1), &rest(2.1), STEP), Answer::Set(_)));
    }

    /// A copy that flies the same way 75 m ahead at 100 m/s is left alone: a set would plan its way anew, and it would
    /// be ahead again 8 steps later. Beside its way, more than a second ahead, or by hand it is set.
    #[test]
    fn a_copy_ahead_on_the_same_way_is_left_alone() {
        let speed = [70.0, 0.0, 70.0];
        let fly = |at| Place { speed, planned: true, ..ship(10.0, at) };
        let told = Place { planned: false, ..fly([0.0; 3]) };
        let is_left = |at| answer(&told, &fly(at), &fly(at), STEP) == Answer::Ahead;
        assert!(is_left([53.0, 0.0, 53.0]) && is_left([-53.0, 0.0, -53.0]), "75 m ahead, 75 m behind");
        assert!(is_left([60.0, 0.0, 46.0]), "10 m beside, in a bend");
        assert!(!is_left([53.0, 20.0, 53.0]), "20 m above its way");
        assert!(!is_left([75.0, 0.0, 75.0]), "106 m ahead: more than a second");
        assert!(!is_left([0.0, 20.0, 0.0]) && !is_left([20.0, 0.0, -20.0]), "beside it");
        let by_hand = Place { planned: false, ..fly([53.0, 0.0, 53.0]) };
        assert!(matches!(answer(&told, &by_hand, &by_hand, STEP), Answer::Set(_)));
        // 200 m at most, however fast
        let fast = |ahead| Place { speed: [0.0, 0.0, 900.0], planned: true, ..ship(10.0, [0.0, 0.0, ahead]) };
        assert_eq!(answer(&fast(0.0), &fast(195.0), &fast(195.0), STEP), Answer::Ahead);
        assert!(matches!(answer(&fast(0.0), &fast(205.0), &fast(205.0), STEP), Answer::Set(_)));
        // a step late is no other plan
        assert_eq!(answer(&fast(0.0), &fast(15.0), &fast(15.0), STEP), Answer::Right);
    }

    /// When every PC plans the way anew, the copy begins where the ship is, however little it was off.
    #[test]
    fn a_fresh_plan_begins_where_the_ship_is() {
        let fly = |ahead| Place { planned: true, ..ship(10.0, [0.0, 0.0, ahead]) };
        let told = Place { planned: false, ..fly(0.0) };
        for off in [1.0, 75.0] {
            let now = Place { time: 10.25, ..fly(off + 25.0) };
            let new = super::answer(&told, &fly(off), &now, STEP, true);
            assert_eq!(set(new).at, [0.0, 0.0, 25.0], "{off} m ahead");
        }
        assert_eq!(super::answer(&told, &fly(0.2), &fly(0.2), STEP, true), Answer::Right);
    }

    /// A slow ship on a planned way must point the same way too, but for two steps' turn. A fast one need not.
    #[test]
    fn a_slow_ship_points_the_same_way() {
        let fly =
            |speed, turn| Place { speed: [0.0, 0.0, speed], turn, planned: true, ..ship(10.0, [0.0; 3]) };
        let (ahead, side) = (fly(9.0, STRAIGHT), fly(9.0, SIDE));
        assert!(matches!(answer(&ahead, &side, &side, STEP), Answer::Set(_)));
        let side = fly(11.0, SIDE);
        assert_eq!(answer(&fly(11.0, STRAIGHT), &side, &side, STEP), Answer::Right);
        // two hundredths beside its course: a step's way for a ship that turns once around in five seconds
        let bit = 0.02;
        let round = fly(0.0, [[1.0, 0.0, -bit], [0.0, 1.0, 0.0], [bit, 0.0, 1.0]]);
        let turning = Place { spin: [0.0, 1.25, 0.0], ..fly(0.0, STRAIGHT) };
        assert_eq!(answer(&turning, &round, &round, STEP), Answer::Right);
        assert!(matches!(answer(&fly(0.0, STRAIGHT), &round, &round, STEP), Answer::Set(_)));
    }

    /// Told in the step in which the pilot's PC had crossed into the next sector and this one had not: it has since.
    #[test]
    fn a_planned_way_leads_through_a_gate() {
        let told = ship(10.0, [0.0; 3]);
        let then = Place { sector: 8, planned: true, ..ship(10.0, [5_000.0, 0.0, 0.0]) };
        let now = Place { planned: true, ..ship(10.15, [0.0, 0.0, 13.0]) };
        assert_eq!(answer(&told, &then, &now, STEP), Answer::Right);
        let late = Place { sector: 8, ..now };
        assert_eq!(set(answer(&told, &then, &late, STEP)).sector, 9);
        let elsewhere = Place { at: [90.0, 0.0, 0.0], ..now };
        assert!(matches!(answer(&told, &then, &elsewhere, STEP), Answer::Set(_)));
    }

    /// In another sector, or kilometres away, the copy goes where the ship must be by now.
    #[test]
    fn a_far_copy_goes_where_the_ship_is() {
        let told = ship(10.0, [1_000.0, 0.0, 0.0]);
        let mut then = told;
        then.sector = 8;
        let mut now = then;
        now.time = 10.5;
        let new = set(answer(&told, &then, &now, STEP));
        assert_eq!((new.sector, new.at), (9, [1_000.0, 0.0, 50.0]));
        let mut lost = told;
        lost.at[1] = 5_000.0;
        now = lost;
        now.time = 10.5;
        assert_eq!(set(answer(&told, &lost, &now, STEP)).at, [1_000.0, 0.0, 50.0]);
        // it crossed on this PC since, but the pilot's PC says another sector: the pilot's PC is right
        let mut crossed = told;
        crossed.sector = 8;
        crossed.time = 10.5;
        let mut slower = told;
        slower.at[0] -= 20.0;
        assert_eq!(set(answer(&told, &slower, &crossed, STEP)).sector, 9);
    }

    /// A ship in a dock is X4's to place: it is only brought to the right station.
    #[test]
    fn a_docked_ship_is_only_brought_near() {
        let told = Place { free: false, ..ship(10.0, [0.0; 3]) };
        let near = ship(10.0, [300.0, 0.0, 0.0]);
        assert_eq!(answer(&told, &near, &near, STEP), Answer::Right);
        let far = ship(10.0, [9_000.0, 0.0, 0.0]);
        assert_eq!(set(answer(&told, &far, &far, STEP)).at, [0.0; 3]);
    }

    /// A place that is hours old is not carried on for hours, and time does not run back.
    #[test]
    fn a_place_is_carried_on_for_two_seconds() {
        let told = ship(10.0, [0.0; 3]);
        assert_eq!(told.later(5_000.0).at, [0.0, 0.0, 200.0]);
        assert_eq!(told.later(9.0).at, [0.0; 3]);
    }

    /// What no ship of X4's can be is refused.
    #[test]
    fn only_a_possible_place_is_taken() {
        let good = ship(1.0, [1.0; 3]);
        assert!(good.is_possible());
        let mut bad = [good; 6];
        bad[0].at[1] = f32::NAN;
        bad[1].speed[2] = f32::INFINITY;
        bad[2].turn = [[0.0; 3]; 3];
        bad[3].turn = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        bad[4].ship = 0;
        bad[5].time = f64::NAN;
        for (i, bad) in bad.iter().enumerate() {
            assert!(!bad.is_possible(), "{i}");
        }
    }
}
