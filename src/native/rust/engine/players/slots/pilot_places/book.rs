//! What every PC knows of the players' ships: the place each player's PC told last, and where this PC had each ship
//! in the last steps. A told place is some steps old when it comes, so it is held against this PC's own of the same
//! step.
use super::anew::Anew;
use super::berth::Berth;
use super::drift::Drift;
use super::place::{Answer, Landing, Place, answer, landing};

/// Player slots.
pub(super) const PLAYERS: usize = 8;
/// Steps kept: longer than a message is on its way, unless it was held up.
const STEPS: usize = 64;
/// Steps between two messages of a player who stays in one ship and one sector.
const EACH: u64 = 15;

/// This PC's own places of one player's ship, a ring by step.
type Past = [Option<(u64, Place)>; STEPS];

/// A told place, taken in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Taken {
    /// This PC works that ship out itself, or nobody flies it, or it does not know where it had it then: a joiner in
    /// its first steps, or a ship that was set since. The next message tells.
    Nothing,
    /// This PC's copy was right.
    Right,
    /// It flies the same way ahead or behind: another plan.
    Ahead,
    /// It has to be here now.
    Set(Place),
}

/// The book.
#[derive(Clone, Copy)]
pub(super) struct Book {
    /// What each player's PC told last. The same on every PC in the same step, but for a joiner's first steps.
    told: [Option<Place>; PLAYERS],
    /// Where this PC had each player's ship.
    past: [Past; PLAYERS],
    /// The last place this PC gave each player's ship and where it was before, until a step later shows what became
    /// of it.
    given: [Option<(Place, Place)>; PLAYERS],
    /// What this PC told last, and in which step.
    sent: Option<(u64, Place)>,
    /// The players in the game, bit k - 1.
    there: u8,
    /// The step noted last.
    newest: u64,
    /// Whose ship has been elsewhere here, and for how long.
    pub(super) drift: Drift,
    /// Whose way has to be planned anew.
    pub(super) anew: Anew,
    /// Whose copy has to be put into a dock.
    pub(super) berth: Berth,
}

impl Book {
    /// Nothing is known.
    pub(super) const fn new() -> Self {
        Self {
            told: [None; PLAYERS],
            past: [[None; STEPS]; PLAYERS],
            given: [None; PLAYERS],
            sent: None,
            there: 0,
            newest: 0,
            drift: Drift::new(),
            anew: Anew::new(),
            berth: Berth::new(),
        }
    }

    /// A new world.
    pub(super) fn clear(&mut self) {
        self.begin(0);
        self.sent = None;
        self.newest = 0;
        self.anew = Anew::new();
        self.berth = Berth::new();
    }

    /// The players in the game this step (bit k - 1): whoever is not there has no place, and whoever is new knows none,
    /// so this PC tells its own again at once.
    pub(super) fn begin(&mut self, there: u8) {
        if there & !self.there != 0 {
            self.sent = None;
        }
        self.there = there;
        self.anew.keep(there);
        for at in (0..PLAYERS).filter(|at| there >> at & 1 == 0) {
            self.told[at] = None;
            self.past[at].fill(None);
            self.given[at] = None;
            self.drift.forget(at);
        }
    }

    /// The place player `player` told last.
    pub(super) fn told(&self, player: u32) -> Option<&Place> {
        self.told.get((player as usize).checked_sub(1)?)?.as_ref()
    }

    /// In step `step` this PC has the ship of player `player` at `place`; None: nowhere. What became of it when it was
    /// set in the step before.
    pub(super) fn note(&mut self, player: u32, step: u64, mut place: Option<Place>) -> Option<Landing> {
        self.newest = step;
        let at = player as usize - 1;
        let mut became = None;
        if let Some((meant, before)) = self.given[at].take() {
            // The step of the set itself is not noted: X4 has not flown the ship on from there yet.
            if place.is_some_and(|got| got.time <= meant.time) {
                self.given[at] = Some((meant, before));
                place = None;
            } else {
                became = place.map(|got| landing(&meant, &before, &got));
            }
        }
        self.past[at][step as usize % STEPS] = place.map(|place| (step, place));
        became
    }

    /// Whether this PC has to tell where its player's ship is, `place`, in step `step`: the time has come, or it is
    /// another ship or sector, or it left or entered a dock.
    pub(super) fn is_due(&self, step: u64, place: &Place) -> bool {
        let what = |place: &Place| (place.ship, place.sector, place.free, place.dock, place.flown);
        self.sent.is_none_or(|(last, sent)| step >= last + EACH || step < last || what(&sent) != what(place))
    }

    /// It is told. A message that found no room is not: the next step tells its own place.
    pub(super) fn sent(&mut self, step: u64, place: Place) {
        self.sent = Some((step, place));
    }

    /// Player `from`'s PC, `me` is this one's player, tells that its ship was at `place` in step `step`, `long` seconds
    /// long, and whether every PC plans its way anew now (`anew`); this PC has that ship at `now`, None: it has no such
    /// ship.
    pub(super) fn take(
        &mut self,
        (me, from): (u32, u32),
        (step, long): (u64, f32),
        (place, anew): (Place, bool),
        now: Option<&Place>,
    ) -> Taken {
        let at = from as usize - 1;
        self.told[at] = Some(place);
        // held up on its way: where the ship was then is not where it is
        let is_late = self.newest >= step + STEPS as u64;
        let then = self.past[at][step as usize % STEPS].filter(|&(noted, _)| noted == step);
        let Some(now) = now.filter(|_| from != me && place.flown) else { return Taken::Nothing };
        match then.map(|(_, then)| answer(&place, &then, now, long, anew)) {
            // The fresh plan has to begin where the ship is, whatever this PC had in that step.
            None if anew && place.free && !is_late => Taken::Set(place.later(now.time)),
            None => Taken::Nothing,
            Some(Answer::Right) => Taken::Right,
            Some(Answer::Ahead) => Taken::Ahead,
            Some(Answer::Set(new)) => Taken::Set(new),
        }
    }

    /// This PC's copy of player `player`'s ship, which is at `place`, flies another plan than its pilot's PC. Every PC
    /// has to plan it anew, the pilot's too: only for a ship in the sector of this PC's own player, `me`, who sees it.
    pub(super) fn wants_anew(&mut self, me: u32, player: u32, place: &Place) {
        if self.told(me).is_some_and(|own| own.sector == place.sector) {
            self.anew.want(player);
        }
    }

    /// This PC's copy of player `player`'s ship was set to `meant` from `before`: where it was in the steps up to now
    /// says nothing any more.
    pub(super) fn was_set(&mut self, player: u32, meant: Place, before: Place) {
        self.was_put(player);
        self.given[player as usize - 1] = Some((meant, before));
    }

    /// This PC's copy of player `player`'s ship was put into a dock, or every PC's anew: where it was before says nothing
    /// any more.
    pub(super) fn was_put(&mut self, player: u32) {
        self.past[player as usize - 1] = [None; STEPS];
    }

    /// Where this PC had the ship of player `player` in the step noted last.
    pub(super) fn newest_of(&self, player: u32) -> Option<Place> {
        let past = self.past.get((player as usize).checked_sub(1)?)?;
        past[self.newest as usize % STEPS].filter(|(step, _)| *step == self.newest).map(|(_, place)| place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step and its seconds.
    fn at(step: u64) -> (u64, f32) {
        (step, 1.0 / 60.0)
    }

    /// Player 2's ship, `east` metres to the right.
    fn ship(step: u64, east: f32) -> Place {
        Place {
            ship: 7,
            sector: 9,
            time: step as f64 / 60.0,
            at: [east, 0.0, 0.0],
            turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            speed: [0.0; 3],
            spin: [0.0; 3],
            free: true,
            dock: 0,
            flown: true,
            planned: false,
        }
    }

    /// The other PCs set the ship right, its own PC never moves it, and all of them know the same told place.
    #[test]
    fn the_pilots_pc_is_right() {
        let told = ship(100, 0.0);
        let mut books = [const { Book::new() }; 3];
        for (me, book) in (1..).zip(&mut books) {
            let wrong = if me == 2 { 0.0 } else { 300.0 };
            book.note(2, 100, Some(ship(100, wrong)));
            let now = ship(106, wrong);
            let taken = book.take((me, 2), at(100), (told, false), Some(&now));
            assert_eq!(book.told(2), Some(&told));
            if me == 2 {
                assert_eq!(taken, Taken::Nothing);
            } else {
                assert!(matches!(taken, Taken::Set(new) if new.at == [0.0; 3]));
            }
        }
        assert_eq!(books[0].told(1), None);
        assert_eq!((books[0].told(0), books[0].told(9)), (None, None));
    }

    /// Where every PC plans the way anew the copy is set, also when this PC does not know where it had it then: it was
    /// set a moment ago. A copy in a dock is X4's.
    #[test]
    fn a_fresh_plan_needs_no_place_of_before() {
        let mut book = Book::new();
        let now = ship(106, 75.0);
        let mut take = |place, anew| book.take((1, 2), at(100), (place, anew), Some(&now));
        assert_eq!(take(ship(100, 0.0), false), Taken::Nothing);
        assert!(matches!(take(ship(100, 0.0), true), Taken::Set(new) if new.at == [0.0; 3]));
        assert_eq!(take(Place { free: false, ..ship(100, 0.0) }, true), Taken::Nothing);
        let own = book.take((2, 2), at(100), (ship(100, 0.0), true), Some(&now));
        assert_eq!(own, Taken::Nothing, "its own PC");
        book.note(2, 100 + STEPS as u64, Some(now));
        let late = book.take((1, 2), at(100), (ship(100, 0.0), true), Some(&now));
        assert_eq!(late, Taken::Nothing, "held up on its way");
    }

    /// Nobody's own ship plans its way anew for a copy that nobody sees.
    #[test]
    fn only_a_ship_in_the_same_sector_is_asked_for() {
        let mut book = Book::new();
        let place = ship(100, 0.0);
        book.wants_anew(1, 2, &place);
        assert_eq!(book.anew.wanted(), 0, "nothing told of player 1 yet");
        book.take((1, 1), at(100), (Place { sector: 8, ..place }, false), None);
        book.wants_anew(1, 2, &place);
        assert_eq!(book.anew.wanted(), 0, "in another sector");
        book.take((1, 1), at(115), (place, false), None);
        book.wants_anew(1, 2, &place);
        assert_eq!(book.anew.wanted(), 0b10);
    }

    /// While the players are together the copy is right in the step it is told of, and stays as it is.
    #[test]
    fn a_right_copy_is_not_set() {
        let mut book = Book::new();
        book.note(2, 100, Some(ship(100, 0.0)));
        assert_eq!(book.take((1, 2), at(100), (ship(100, 0.0), false), Some(&ship(106, 50.0))), Taken::Right);
    }

    /// A message from before the ship was set, or from before this PC joined, sets nothing twice.
    #[test]
    fn nothing_is_set_twice() {
        let mut book = Book::new();
        let wrong = |step| Some(ship(step, 300.0));
        for step in 100..=106 {
            book.note(2, step, wrong(step));
        }
        let taken = book.take((1, 2), at(100), (ship(100, 0.0), false), wrong(106).as_ref());
        assert!(matches!(taken, Taken::Set(_)));
        book.was_set(2, ship(106, 0.0), ship(106, 300.0));
        assert_eq!(
            book.take((1, 2), at(104), (ship(104, 0.0), false), Some(&ship(108, 0.0))),
            Taken::Nothing
        );
        // a step of the same place in the ring, one round before
        book.note(2, 200, wrong(200));
        let round = at(200 + STEPS as u64);
        assert_eq!(book.take((1, 2), round, (ship(264, 0.0), false), wrong(270).as_ref()), Taken::Nothing);
    }

    /// The step after a set shows what became of it, once; the step of the set itself is not noted.
    #[test]
    fn a_set_place_is_looked_at_a_step_later() {
        let mut book = Book::new();
        for (east, stood) in [(0.0, true), (300.0, false)] {
            book.was_set(2, ship(106, 0.0), ship(106, 300.0));
            assert_eq!(book.note(2, 106, Some(ship(106, 0.0))), None);
            let taken = book.take((1, 2), at(106), (ship(106, 0.0), false), Some(&ship(108, 0.0)));
            assert_eq!(taken, Taken::Nothing);
            let became = book.note(2, 107, Some(ship(107, east))).expect("a step later");
            assert_eq!((became.stood, became.off), (stood, east));
            assert_eq!(book.note(2, 108, Some(ship(108, east))), None);
        }
        book.was_set(2, ship(106, 0.0), ship(106, 300.0));
        assert_eq!(book.note(2, 107, None), None, "the ship is gone");
        assert_eq!(book.note(2, 108, Some(ship(108, 0.0))), None);
    }

    /// A ship the player is only aboard, or the station they walk on, is told but not moved: its own pilot's PC tells.
    #[test]
    fn only_the_pilot_moves_a_ship() {
        let mut book = Book::new();
        book.note(2, 100, Some(ship(100, 300.0)));
        let aboard = Place { flown: false, ..ship(100, 0.0) };
        assert_eq!(book.take((1, 2), at(100), (aboard, false), Some(&ship(106, 300.0))), Taken::Nothing);
        assert_eq!(book.told(2), Some(&aboard));
    }

    /// The next player in a slot starts without the last one's place.
    #[test]
    fn who_left_has_no_place() {
        let mut book = Book::new();
        for player in 1..=2 {
            book.note(player, 100, Some(ship(100, 300.0)));
            book.take((1, player), at(100), (ship(100, 0.0), false), None);
        }
        book.begin(0b01);
        assert!(book.told(1).is_some() && book.told(2).is_none());
        let taken = book.take((1, 2), at(100), (ship(100, 0.0), false), Some(&ship(106, 300.0)));
        assert_eq!(taken, Taken::Nothing);
        book.clear();
        assert_eq!(book.told(1), None);
    }

    /// Every 15 steps, and at once at another sector, ship or dock; again in the next step when there was no room.
    #[test]
    fn a_change_is_told_at_once() {
        let mut book = Book::new();
        let place = ship(100, 0.0);
        assert!(book.is_due(100, &place));
        assert!(book.is_due(101, &place));
        book.sent(101, place);
        assert!(!book.is_due(102, &place));
        assert!(!book.is_due(115, &ship(115, 900.0)));
        assert!(book.is_due(116, &place));
        let changed = [
            Place { sector: 8, ..place },
            Place { ship: 8, ..place },
            Place { free: false, ..place },
            Place { flown: false, ..place },
        ];
        assert!(changed.iter().all(|place| book.is_due(102, place)));
        assert!(book.is_due(3, &place), "another session counts from the start");
    }

    /// Who comes into the game is told where the others are at once; who leaves changes nothing.
    #[test]
    fn a_new_player_is_told_at_once() {
        let mut book = Book::new();
        let place = ship(100, 0.0);
        book.begin(0b011);
        book.sent(100, place);
        book.begin(0b011);
        assert!(!book.is_due(101, &place));
        book.begin(0b111);
        assert!(book.is_due(101, &place));
        book.sent(101, place);
        book.begin(0b011);
        assert!(!book.is_due(102, &place));
    }
}
