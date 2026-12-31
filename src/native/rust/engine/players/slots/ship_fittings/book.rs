//! What this PC's copy of each player's ship was fitted with when it last looked, by player: what is told is some
//! steps old when it comes, so it is held against this PC's own of the same step. Pure: it knows neither X4 nor the
//! wire.

/// Player slots.
pub(super) const PLAYERS: usize = 8;
/// What is told of a ship, each by itself: its parts and software, its crew, its missiles and drones.
pub(super) const SETS: usize = 3;
/// Steps between two looks at one ship; every PC looks in the same steps.
const EACH: u64 = 32;
/// Looks kept: longer than the longest message is on its way, unless it was held up (`Book::is_late`).
const LOOKS: usize = 16;
/// A message about a step so long ago says nothing (`Book::is_late`).
const LATE: u64 = EACH * LOOKS as u64;
/// Steps a part is on its way, at most, and some to spare.
const WAY: u64 = 64;
/// Steps after which it is told again though nothing changed: another PC's copy may still lose what it had.
const AGAIN: u64 = 30 * EACH;

/// The step and the mark of a ship's set on this PC, a ring by look.
type Past = [Option<(u64, u64)>; LOOKS];

/// The `parts` still to tell of what a ship had `age` steps ago can wait a step more: with one in each step behind that they
/// come before they are late.
pub(super) const fn can_wait(age: u64, parts: usize) -> bool {
    age + parts as u64 + WAY < LATE
}

/// The book.
#[derive(Clone, Copy)]
pub(super) struct Book {
    /// What each player's ship had here when this PC looked, by set.
    past: [[Past; SETS]; PLAYERS],
    /// What this PC told last, by set: the step, the mark.
    sent: [Option<(u64, u64)>; SETS],
    /// The players in the game, bit k - 1.
    there: u8,
    /// The step noted last.
    newest: u64,
}

impl Book {
    /// Nothing is known.
    pub(super) const fn new() -> Self {
        Self { past: [[[None; LOOKS]; SETS]; PLAYERS], sent: [None; SETS], there: 0, newest: 0 }
    }

    /// The players in the game this step (bit k - 1). Somebody new: this PC tells its own again.
    pub(super) fn begin(&mut self, there: u8) {
        if there & !self.there != 0 {
            self.sent = [None; SETS];
        }
        self.there = there;
        for at in (0..PLAYERS).filter(|at| there >> at & 1 == 0) {
            self.past[at] = [[None; LOOKS]; SETS];
        }
    }

    /// Whether every PC looks at player `player`'s ship in step `step`: not at all of them in one.
    pub(super) fn is_look(player: u32, step: u64) -> bool {
        step % EACH == u64::from(player - 1) * (EACH / PLAYERS as u64)
    }

    /// In step `step` set `which` of player `player`'s ship has `mark` on this PC; None: there is no ship.
    pub(super) fn note(&mut self, player: u32, which: usize, step: u64, mark: Option<u64>) {
        self.newest = step;
        let at = (step / EACH) as usize % LOOKS;
        self.past[player as usize - 1][which][at] = mark.map(|mark| (step, mark));
    }

    /// Whether a message about step `step` was held up so long that this PC no longer knows what it had then: it says
    /// nothing about now, and is thrown away on every PC. Its sender tells again.
    pub(super) fn is_late(&self, step: u64) -> bool {
        self.newest >= step + LATE
    }

    /// Whether this PC has to tell in step `step` that set `which` of its player's ship has `mark`.
    pub(super) fn is_due(&self, which: usize, step: u64, mark: u64) -> bool {
        self.sent[which].is_none_or(|(last, told)| told != mark || step.wrapping_sub(last) >= AGAIN)
    }

    /// It tells it.
    pub(super) fn sent(&mut self, which: usize, step: u64, mark: u64) {
        self.sent[which] = Some((step, mark));
    }

    /// Player `player`'s PC says that set `which` of its ship had `mark` in step `step`: whether it has to be set here.
    /// Not when this PC had the same then. What was before a ship is set says nothing about the next message.
    pub(super) fn take(&mut self, player: u32, which: usize, step: u64, mark: u64) -> bool {
        let past = &mut self.past[player as usize - 1][which];
        if past[(step / EACH) as usize % LOOKS] == Some((step, mark)) {
            return false;
        }
        past.fill(None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ship once in 32 steps, no two in the same.
    #[test]
    fn looks_are_spread() {
        for step in 640..672 {
            assert!((1..=PLAYERS as u32).filter(|&player| Book::is_look(player, step)).count() <= 1);
        }
        let looks = |player| (0..32).filter(|&step| Book::is_look(player, step)).count();
        assert!((1..=PLAYERS as u32).all(|player| looks(player) == 1));
    }

    /// Told at once, then what changed only, all of it for a new player, and again after a while.
    #[test]
    fn a_change_is_told() {
        let mut book = Book::new();
        book.begin(0b11);
        assert!(book.is_due(1, 32, 5));
        book.sent(1, 32, 5);
        assert!(!book.is_due(1, 64, 5) && book.is_due(1, 64, 6) && book.is_due(0, 64, 5));
        assert!(!book.is_due(1, 32 + AGAIN - 1, 5) && book.is_due(1, 32 + AGAIN, 5));
        book.begin(0b111);
        assert!(book.is_due(1, 64, 5));
    }

    /// Whoever waits as long as it can, and tells a part a step then, is not late, a full set of each kind neither.
    #[test]
    fn what_waits_comes_in_time() {
        for parts in [1, 45, 147, 3 * 147] {
            let waited = (0..).find(|&age| !can_wait(age, parts)).unwrap();
            assert!(waited + parts as u64 + WAY <= LATE.max(parts as u64 + WAY), "{parts}");
        }
        assert!(can_wait(400, 45) && !can_wait(404, 45));
    }

    /// Together both PCs had the same in that step: nothing is set, whatever happened since. Apart, or without
    /// knowing: set. Each set is by itself.
    #[test]
    fn only_what_differs_is_set() {
        let mut book = Book::new();
        book.begin(0b11);
        book.note(2, 0, 36, Some(5));
        book.note(2, 0, 68, Some(6));
        book.note(2, 1, 68, Some(6));
        assert!(!book.take(2, 0, 36, 5) && !book.take(2, 0, 68, 6));
        assert!(book.take(2, 0, 68, 5));
        // a ship that was set has no past
        assert!(book.take(2, 0, 36, 5) && !book.take(2, 1, 68, 6));
        book.note(2, 0, 100, Some(7));
        assert!(book.take(2, 0, 100 + EACH * LOOKS as u64, 7));
        // a message that was held up says nothing about now
        assert!(!book.is_late(100));
        book.note(2, 0, 100 + EACH * LOOKS as u64, Some(8));
        assert!(book.is_late(100) && !book.is_late(100 + EACH));
        book.note(2, 0, 100, None);
        assert!(book.take(2, 0, 100, 7));
        book.note(2, 0, 100, Some(7));
        book.begin(0b1);
        assert!(book.take(2, 0, 100, 7));
    }
}
