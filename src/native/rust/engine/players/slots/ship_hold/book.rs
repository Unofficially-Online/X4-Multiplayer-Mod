//! The wares of one ship, and what this PC had in the last steps, by player: told wares are some steps old when they come,
//! so they are held against this PC's own of the same step. Pure: it knows neither X4 nor the wire.
use x4::lockstep;

/// Player slots.
pub(super) const PLAYERS: usize = 8;
/// Different wares in one ship, at most.
pub(super) const WARES: usize = 96;
/// Steps kept: longer than a message is on its way, unless it was held up (`Book::is_late`).
const STEPS: usize = 64;
/// Steps between two messages about one ship.
const EACH: u64 = 15;
/// Steps after which it is told again though nothing changed: another PC's copy may still end a trade of its own.
const AGAIN: u64 = 600;

/// The wares in one ship's hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hold {
    /// The ship's key.
    pub(super) ship: u64,
    /// Each ware's key and how much there is, `count` of them, by their keys.
    wares: [(u32, u32); WARES],
    /// How many.
    count: usize,
}

impl Hold {
    /// An empty one.
    pub(super) const fn new(ship: u64) -> Self {
        Self { ship, wares: [(0, 0); WARES], count: 0 }
    }

    /// The wares.
    pub(super) fn wares(&self) -> &[(u32, u32)] {
        &self.wares[..self.count]
    }

    /// `amount` more of `ware`; None: more wares than there is room for, or more than a number holds.
    pub(super) fn add(&mut self, ware: u32, amount: u32) -> Option<()> {
        if amount == 0 {
            return Some(());
        }
        match self.wares().binary_search_by_key(&ware, |held| held.0) {
            Ok(at) => self.wares[at].1 = self.wares[at].1.checked_add(amount)?,
            Err(at) => {
                if self.count == WARES {
                    return None;
                }
                self.wares.copy_within(at..self.count, at + 1);
                self.wares[at] = (ware, amount);
                self.count += 1;
            }
        }
        Some(())
    }

    /// How much there is of `ware`.
    pub(super) fn amount(&self, ware: u32) -> u32 {
        self.wares().binary_search_by_key(&ware, |held| held.0).map_or(0, |at| self.wares[at].1)
    }

    /// `each` ware this one has more or less of than `told`: its key, how much there is, how much there should be. What is too
    /// much comes first, so that there is room for what is missing.
    pub(super) fn apart(&self, told: &Self, mut each: impl FnMut(u32, u32, u32)) {
        for &(ware, there) in self.wares() {
            let wanted = told.amount(ware);
            if wanted < there {
                each(ware, there, wanted);
            }
        }
        for &(ware, wanted) in told.wares() {
            let there = self.amount(ware);
            if there < wanted {
                each(ware, there, wanted);
            }
        }
    }

    /// Ship and wares as one number.
    fn mark(&self) -> u64 {
        self.wares().iter().fold(lockstep::mix(self.ship), |mark, &(ware, amount)| {
            lockstep::mix(mark ^ (u64::from(ware) << 32 | u64::from(amount)))
        })
    }
}

/// The book.
#[derive(Clone, Copy)]
pub(super) struct Book {
    /// Each player's ship and its wares on this PC as one number, a ring by step.
    past: [[Option<(u64, u64)>; STEPS]; PLAYERS],
    /// What this PC told last, in which step, of which ship.
    sent: Option<(u64, u64, u64)>,
    /// The players in the game, bit k - 1.
    there: u8,
    /// The step noted last.
    newest: u64,
}

impl Book {
    /// Nothing is known.
    pub(super) const fn new() -> Self {
        Self { past: [[None; STEPS]; PLAYERS], sent: None, there: 0, newest: 0 }
    }

    /// The players in the game this step (bit k - 1). Somebody new: this PC tells its own again.
    pub(super) fn begin(&mut self, there: u8) {
        if there & !self.there != 0 {
            self.sent = None;
        }
        self.there = there;
        for at in (0..PLAYERS).filter(|at| there >> at & 1 == 0) {
            self.past[at].fill(None);
        }
    }

    /// In step `step` player `player`'s ship has `hold` on this PC; None: there is none.
    pub(super) fn note(&mut self, player: u32, step: u64, hold: Option<&Hold>) {
        self.newest = step;
        self.past[player as usize - 1][step as usize % STEPS] = hold.map(|hold| (step, hold.mark()));
    }

    /// Whether a message about step `step` was held up so long that this PC no longer knows what it had then: it says
    /// nothing about now, and is thrown away on every PC. Its sender tells again.
    pub(super) fn is_late(&self, step: u64) -> bool {
        self.newest >= step + STEPS as u64
    }

    /// Whether this PC has to tell in step `step` that its player's ship has `hold`.
    pub(super) fn is_due(&self, step: u64, hold: &Hold) -> bool {
        self.sent.is_none_or(|(last, mark, ship)| {
            let since = step.wrapping_sub(last);
            ship != hold.ship || since >= AGAIN || since >= EACH && mark != hold.mark()
        })
    }

    /// It has told it.
    pub(super) fn sent(&mut self, step: u64, hold: &Hold) {
        self.sent = Some((step, hold.mark(), hold.ship));
    }

    /// Player `player`'s PC says that its ship had `told` in step `step`. Whether it has to be set here: not when this PC had
    /// the same in that step. What was before a ship is set says nothing about the next message.
    pub(super) fn take(&mut self, player: u32, step: u64, told: &Hold) -> bool {
        let past = &mut self.past[player as usize - 1];
        if past[step as usize % STEPS] == Some((step, told.mark())) {
            return false;
        }
        past.fill(None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ship 5 with these wares.
    fn hold(wares: &[(u32, u32)]) -> Hold {
        let mut hold = Hold::new(5);
        for &(ware, amount) in wares {
            hold.add(ware, amount).unwrap();
        }
        hold
    }

    /// The same wares are the same hold in whatever order and pieces they come; there is an end to the room and to a number.
    #[test]
    fn wares_add_up() {
        let one = hold(&[(7, 10), (3, 1), (7, 5), (9, 0)]);
        assert_eq!(one, hold(&[(3, 1), (7, 15)]));
        assert_eq!((one.amount(7), one.amount(9), one.wares().len()), (15, 0, 2));
        let mut full = hold(&[]);
        for ware in 0..WARES as u32 {
            full.add(ware, 1).unwrap();
        }
        assert_eq!((full.add(5, 1), full.add(1000, 1), full.add(6, u32::MAX)), (Some(()), None, None));
    }

    /// The host's copy of 24 December: 40 energy cells that the ship no longer has, and none of the 10 claytronics it bought.
    /// A full hold is emptied before anything goes in.
    #[test]
    fn what_is_too_much_goes_first() {
        let (told, there) = (hold(&[(1, 10), (4, 7)]), hold(&[(2, 40), (4, 7)]));
        let mut steps = [(0, 0, 0); 2];
        let mut count = 0;
        there.apart(&told, |ware, there, wanted| {
            steps[count] = (ware, there, wanted);
            count += 1;
        });
        assert_eq!((steps, count), ([(2, 40, 0), (1, 0, 10)], 2));
        there.apart(&there, |ware, _, _| panic!("{ware} is the same"));
    }

    /// Told at once, then when something changed and the time has come, at once for another ship or a new player, and again
    /// after a while.
    #[test]
    fn a_change_is_told() {
        let mut book = Book::new();
        book.begin(0b11);
        let (before, after) = (hold(&[(1, 5)]), hold(&[(1, 6)]));
        assert!(book.is_due(10, &before));
        book.sent(10, &before);
        assert!(!book.is_due(609, &before) && book.is_due(610, &before));
        assert!(!book.is_due(24, &after) && book.is_due(25, &after));
        assert!(book.is_due(11, &Hold { ship: 6, ..before }));
        book.begin(0b111);
        assert!(book.is_due(11, &before));
    }

    /// Together both PCs had the same in that step: nothing is set, whatever happened since. Apart, or with another ship, or
    /// without knowing: set.
    #[test]
    fn only_what_differs_is_set() {
        let mut book = Book::new();
        book.begin(0b11);
        let (before, after) = (hold(&[(1, 5)]), hold(&[(1, 6)]));
        book.note(2, 20, Some(&before));
        book.note(2, 21, Some(&after));
        assert!(!book.take(2, 20, &before) && !book.take(2, 21, &after));
        assert!(book.take(2, 21, &before));
        // a ship that was set has no past
        assert!(book.take(2, 20, &before));
        book.note(2, 20, Some(&before));
        assert!(book.take(2, 20, &Hold { ship: 6, ..before }));
        book.note(2, 20, Some(&before));
        assert!(book.take(2, 20 + STEPS as u64, &before));
        // a message that was held up says nothing about now
        assert!(!book.is_late(20));
        book.note(2, 20 + STEPS as u64, Some(&after));
        assert!(book.is_late(20) && !book.is_late(21));
        book.note(2, 20, Some(&before));
        book.begin(0b1);
        assert!(book.take(2, 20, &before));
    }
}
