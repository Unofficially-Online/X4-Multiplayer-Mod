//! What this PC had in the last steps, by player: told values are some steps old when they come, so they are held
//! against this PC's own of the same step. Pure: it knows neither X4 nor the wire.

/// Player slots.
pub(super) const PLAYERS: usize = 8;
/// Steps kept: longer than a message is on its way, unless it was held up (`Book::is_late`).
const STEPS: usize = 64;
/// Steps between two messages about one ship.
const EACH: u64 = 15;
/// Steps after which it is told again though nothing changed: another PC's copy may have run into something by itself.
const AGAIN: u64 = 150;
/// No ship has as much of anything, and no game is as old.
const LIMIT: f64 = 1e12;

/// Hull and shields of one ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Health {
    /// The ship's key.
    pub(super) ship: u64,
    /// Points of hull.
    pub(super) hull: f64,
    /// Points of shield at `changed`; X4 works out from the two what has come back since. Both 0 for a ship without.
    pub(super) shield: f64,
    /// The game time of the shield's last change; 0 when it is full.
    pub(super) changed: f64,
}

impl Health {
    /// Whether a ship can be so.
    pub(super) fn is_possible(&self) -> bool {
        self.ship != 0
            && [self.hull, self.shield, self.changed].iter().all(|number| (0.0..LIMIT).contains(number))
    }

    /// Whether the shields are as `other`'s.
    pub(super) fn has_shields_of(&self, other: &Self) -> bool {
        (self.shield, self.changed) == (other.shield, other.changed)
    }
}

/// The book.
#[derive(Clone, Copy)]
pub(super) struct Book {
    /// Each player's ship on this PC, a ring by step.
    past: [[Option<(u64, Health)>; STEPS]; PLAYERS],
    /// What this PC told last, and in which step.
    sent: Option<(u64, Health)>,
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

    /// A new world.
    pub(super) fn clear(&mut self) {
        self.begin(0);
        self.sent = None;
        self.newest = 0;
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

    /// In step `step` player `player`'s ship is as `health` on this PC; None: there is none.
    pub(super) fn note(&mut self, player: u32, step: u64, health: Option<Health>) {
        self.newest = step;
        self.past[player as usize - 1][step as usize % STEPS] = health.map(|health| (step, health));
    }

    /// Whether a message about step `step` was held up so long that this PC no longer knows what it had then: it says
    /// nothing about now, and is thrown away on every PC. Its sender tells again.
    pub(super) fn is_late(&self, step: u64) -> bool {
        self.newest >= step + STEPS as u64
    }

    /// Whether this PC has to tell in step `step` that its player's ship is as `health`.
    pub(super) fn is_due(&self, step: u64, health: &Health) -> bool {
        self.sent.is_none_or(|(last, sent)| {
            let wait = if sent == *health { AGAIN } else { EACH };
            sent.ship != health.ship || step >= last + wait || step < last
        })
    }

    /// It has told it.
    pub(super) fn sent(&mut self, step: u64, health: Health) {
        self.sent = Some((step, health));
    }

    /// Player `player`'s PC says that the ship was as `told` in step `step`; here it is as `now`. How it has to be from
    /// now on, None when it was right: what this PC worked out since stays on top. A ship that is set has no past here:
    /// what it was before says nothing about the next message.
    pub(super) fn take(&mut self, player: u32, step: u64, told: &Health, now: &Health) -> Option<Health> {
        let past = &mut self.past[player as usize - 1];
        let then = past[step as usize % STEPS]
            .filter(|(at, then)| *at == step && then.ship == told.ship)
            .map(|(_, then)| then);
        let new = then.map_or(*told, |then| {
            let hull = if then.hull == told.hull {
                now.hull
            } else if then.hull == now.hull {
                told.hull
            } else {
                // what both PCs repaired since counts once: never more than one of them has
                (now.hull + (told.hull - then.hull)).min(now.hull.max(told.hull)).max(0.0)
            };
            Health { hull, ..if then.has_shields_of(told) { *now } else { *told } }
        });
        if new == *now {
            return None;
        }
        past.fill(None);
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship with that hull and those shields.
    fn ship(hull: f64, shield: f64, changed: f64) -> Health {
        Health { ship: 5, hull, shield, changed }
    }

    /// Told at once, then when something changed and the time has come, later when nothing did, and at once for another
    /// ship or a new player.
    #[test]
    fn a_change_is_told() {
        let mut book = Book::new();
        book.begin(0b11);
        let whole = ship(100.0, 50.0, 0.0);
        assert!(book.is_due(10, &whole));
        book.sent(10, whole);
        assert!(!book.is_due(159, &whole) && book.is_due(160, &whole));
        let hit = ship(90.0, 0.0, 7.0);
        assert!(!book.is_due(24, &hit) && book.is_due(25, &hit));
        assert!(book.is_due(11, &Health { ship: 6, ..whole }));
        book.begin(0b11);
        assert!(!book.is_due(100, &whole));
        book.begin(0b111);
        assert!(book.is_due(100, &whole));
    }

    /// The other PC's copy ran into something there alone: the next message puts it right, though nothing changed on
    /// the pilot's own PC.
    #[test]
    fn a_copy_that_was_hit_alone_is_set_back() {
        let (mut own, mut other) = (Book::new(), Book::new());
        own.begin(0b11);
        other.begin(0b11);
        let (whole, hit) = (ship(100.0, 50.0, 0.0), ship(60.0, 0.0, 7.0));
        own.sent(4121, whole);
        let told = (4122..5000).find(|&step| own.is_due(step, &whole)).unwrap();
        other.note(2, told, Some(hit));
        assert_eq!((told, other.take(2, told, &whole, &hit)), (4271, Some(whole)));
    }

    /// Apart: the other PC had a whole ship and gets the told one. Together: what both worked out stays, with the hits
    /// since that step.
    #[test]
    fn only_what_differs_is_set() {
        let mut book = Book::new();
        book.begin(0b11);
        let (whole, hit) = (ship(100.0, 50.0, 0.0), ship(60.0, 10.0, 7.0));
        book.note(2, 20, Some(whole));
        assert_eq!(book.take(2, 20, &hit, &whole), Some(hit));
        book.note(2, 20, Some(hit));
        let since = ship(55.0, 0.0, 8.0);
        assert_eq!(book.take(2, 20, &hit, &since), None);
        // the hull was another one, the shields were right
        book.note(2, 20, Some(ship(70.0, 10.0, 7.0)));
        assert_eq!(book.take(2, 20, &hit, &since), Some(ship(45.0, 0.0, 8.0)));
        // repaired there, and here too since; and less than none is none
        book.note(2, 20, Some(ship(30.0, 10.0, 7.0)));
        assert_eq!(book.take(2, 20, &hit, &ship(65.0, 10.0, 7.0)), None);
        book.note(2, 20, Some(ship(90.0, 10.0, 7.0)));
        assert_eq!(book.take(2, 20, &hit, &ship(20.0, 10.0, 7.0)), Some(ship(0.0, 10.0, 7.0)));
    }

    /// Two messages on their way at once: the second is about a step before the first one was taken in.
    #[test]
    fn a_ship_that_was_set_has_no_past() {
        let mut book = Book::new();
        book.begin(0b11);
        let (whole, hit, worse) = (ship(100.0, 50.0, 0.0), ship(60.0, 10.0, 7.0), ship(55.0, 0.0, 8.0));
        book.note(2, 20, Some(whole));
        book.note(2, 35, Some(whole));
        assert_eq!(book.take(2, 20, &hit, &whole), Some(hit));
        assert_eq!(book.take(2, 35, &worse, &hit), Some(worse));
    }

    /// Without this PC's own of that step, or for another ship in it: as told.
    #[test]
    fn what_is_not_known_is_set_as_told() {
        let mut book = Book::new();
        book.begin(0b11);
        let (whole, hit) = (ship(100.0, 50.0, 0.0), ship(60.0, 10.0, 7.0));
        assert_eq!(book.take(2, 20, &hit, &whole), Some(hit));
        book.note(2, 20, Some(Health { ship: 6, ..hit }));
        assert_eq!(book.take(2, 20, &hit, &whole), Some(hit));
        assert_eq!(book.take(2, 20, &hit, &hit), None);
        book.note(2, 20, Some(hit));
        book.begin(0b1);
        assert_eq!(book.take(2, 20, &hit, &whole), Some(hit));
    }

    /// 24 December: a message of step 1,538 came in step 1,825 and put an old shield back over newer hits. The oldest
    /// step this PC still knows is not late; in a new world nothing is.
    #[test]
    fn a_message_that_was_held_up_is_late() {
        let mut book = Book::new();
        book.begin(0b11);
        assert!(!book.is_late(20));
        let (whole, hit) = (ship(100.0, 50.0, 0.0), ship(60.0, 10.0, 7.0));
        for step in 1500..=1825 {
            book.note(2, step, Some(whole));
        }
        let oldest = 1826 - STEPS as u64;
        assert!(book.is_late(1538) && book.is_late(oldest - 1) && !book.is_late(oldest));
        assert_eq!(book.take(2, oldest, &whole, &hit), None);
        book.clear();
        assert!(!book.is_late(1538));
    }
}
