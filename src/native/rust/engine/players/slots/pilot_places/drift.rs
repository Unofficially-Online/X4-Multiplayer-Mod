//! For how long another player's ship is elsewhere on this PC than its pilot's PC says, and when this PC's player has
//! to hear of it: once, after twenty seconds, and again only when it was right in between. Pure.
use super::book::PLAYERS;

/// Metres: a copy farther away than this is elsewhere. Nearer, the two still see each other.
const FAR: u32 = 1_000;
/// Steps it is elsewhere before the player hears of it: twenty seconds. A jump gate and a dock take less.
const LONG: u64 = 600;

/// What a told place says about this PC's copy of the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Seen {
    /// It was right, or is set right.
    Right,
    /// It is that many metres away, in the same sector.
    Off(u32),
    /// It is in another sector, or this PC has no such ship.
    Away,
    /// The player flies no ship of their own now: there is nothing to compare.
    Nothing,
}

/// One player's ship.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ship {
    /// Where it was last.
    seen: Seen,
    /// The step since when it is elsewhere.
    since: Option<u64>,
    /// The player heard of it, and it was not right since.
    said: bool,
}

/// Every player's ship.
#[derive(Clone, Copy)]
pub(super) struct Drift([Ship; PLAYERS]);

impl Drift {
    /// Nothing is elsewhere.
    pub(super) const fn new() -> Self {
        Self([Ship { seen: Seen::Nothing, since: None, said: false }; PLAYERS])
    }

    /// The player in slot `at` + 1 left, or a new world begins.
    pub(super) fn forget(&mut self, at: usize) {
        self.0[at] = Self::new().0[at];
    }

    /// Player `player`'s PC told a place of step `step`, and this PC's copy is `seen`. True when this PC's player has
    /// to hear of it now.
    pub(super) fn see(&mut self, player: u32, step: u64, seen: Seen) -> bool {
        let ship = &mut self.0[player as usize - 1];
        ship.seen = seen;
        match seen {
            Seen::Right => {
                ship.since = None;
                ship.said = false;
            }
            Seen::Nothing => ship.since = None,
            Seen::Off(metres) if metres <= FAR => ship.since = None,
            Seen::Off(_) | Seen::Away => {
                let since = *ship.since.get_or_insert(step);
                if !ship.said && step >= since + LONG {
                    ship.said = true;
                    return true;
                }
            }
        }
        false
    }

    /// The players whose ships are not where they are told, and how far away: None is another sector, or no ship.
    pub(super) fn wrong(&self) -> impl Iterator<Item = (u32, Option<u32>)> + '_ {
        (1..).zip(&self.0).filter_map(|(player, ship)| match ship.seen {
            Seen::Right | Seen::Nothing => None,
            Seen::Off(metres) => Some((player, Some(metres))),
            Seen::Away => Some((player, None)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Player 2's ship is `seen` every 15 steps from `from` on, for `steps`: the steps in which the player hears of it.
    fn heard(drift: &mut Drift, from: u64, steps: u64, seen: Seen) -> [Option<u64>; 3] {
        let mut lines = [None; 3];
        let told = (from..=from + steps).step_by(15).filter(|&step| drift.see(2, step, seen));
        for (line, step) in lines.iter_mut().zip(told) {
            *line = Some(step);
        }
        lines
    }

    /// Twenty seconds elsewhere is one line, however long it lasts; the other players' ships have none.
    #[test]
    fn one_line_after_twenty_seconds() {
        for seen in [Seen::Off(FAR + 1), Seen::Away] {
            let mut drift = Drift::new();
            assert_eq!(heard(&mut drift, 100, 60_000, seen), [Some(700), None, None]);
            assert!(!drift.see(3, 70_000, seen));
        }
    }

    /// A short way off, a jump that takes eighteen seconds, and a ship that is right say nothing.
    #[test]
    fn short_or_near_is_silent() {
        let mut drift = Drift::new();
        assert_eq!(heard(&mut drift, 0, 6_000, Seen::Off(FAR)), [None; 3]);
        for round in 0..5 {
            assert_eq!(heard(&mut drift, 6_000 + round * 1_000, 540, Seen::Away), [None; 3]);
            assert!(!drift.see(2, 6_600 + round * 1_000, Seen::Right));
        }
    }

    /// Only a ship that was right in between is a new line: not one that came nearer, nor one its pilot left for a walk.
    #[test]
    fn right_again_makes_a_new_line() {
        let mut drift = Drift::new();
        assert_eq!(heard(&mut drift, 0, 900, Seen::Away), [Some(600), None, None]);
        assert!(!drift.see(2, 1_000, Seen::Off(3)) && !drift.see(2, 1_015, Seen::Nothing));
        assert_eq!(heard(&mut drift, 1_100, 3_000, Seen::Away), [None; 3]);
        assert!(!drift.see(2, 5_000, Seen::Right));
        assert_eq!(heard(&mut drift, 5_015, 900, Seen::Away), [Some(5_615), None, None]);
    }

    /// The status row names every ship that is off, and a player who left has none.
    #[test]
    fn the_wrong_ones_are_named() {
        let mut drift = Drift::new();
        drift.see(1, 10, Seen::Right);
        drift.see(2, 10, Seen::Off(12));
        drift.see(8, 10, Seen::Away);
        assert!(drift.wrong().eq([(2, Some(12)), (8, None)]));
        drift.forget(7);
        assert!(drift.wrong().eq([(2, Some(12))]));
    }
}
