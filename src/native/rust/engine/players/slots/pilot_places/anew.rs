//! One way for all PCs: when another PC's copy of a player's ship had to be set, or flies the same way ahead of its
//! pilot's PC, that PC asks for it in its next message, and the pilot's PC answers in its own: every PC, the pilot's
//! too, plans the way of that ship anew in the step this answer is applied. Two fresh plans from one place are the same
//! way; a fresh one beside the pilot's older one is not, and the copy would have to be set again and again. Pure.

/// Steps between two fresh plans of a ship, at first.
const PAUSE: u64 = 60;
/// Each one soon after the last doubles that, up to this many: a minute. A ship that is wrong after every fresh plan is
/// not made right by more of them.
const PAUSE_MOST: u64 = 1_920;
/// Steps without a fresh plan after which the pause is the first one again.
const CALM: u64 = 600;
/// Steps: longer than a message is on its way. Who asks earlier after a fresh plan compared places from before it.
const ON_ITS_WAY: u64 = 20;

/// What this PC asks for, and what it is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Anew {
    /// The players whose ships this PC wants planned anew (bit k - 1).
    wanted: u8,
    /// Another PC wants it for this PC's own player's ship.
    asked: bool,
    /// The step in which this PC last told a fresh plan.
    last: Option<u64>,
    /// Steps to the next one.
    pause: u64,
}

impl Anew {
    /// Nobody asks.
    pub(super) const fn new() -> Self {
        Self { wanted: 0, asked: false, last: None, pause: PAUSE }
    }

    /// This PC's copy of player `player`'s ship flies another plan than its pilot's PC.
    pub(super) fn want(&mut self, player: u32) {
        self.wanted |= 1 << (player - 1);
    }

    /// The way of player `player`'s ship is planned anew now: what this PC wanted for it is from a place of before.
    pub(super) fn answered(&mut self, player: u32) {
        self.wanted &= !(1 << (player - 1));
    }

    /// The players whose ships this PC wants planned anew (bit k - 1).
    pub(super) fn wanted(&self) -> u8 {
        self.wanted
    }

    /// The players in the game (bit k - 1): nobody asks for one who left.
    pub(super) fn keep(&mut self, there: u8) {
        self.wanted &= there;
    }

    /// Another PC's message of step `step` asks for this PC's player's ship.
    pub(super) fn ask(&mut self, step: u64) {
        let before = self.last.is_some_and(|last| step >= last && step < last + ON_ITS_WAY);
        self.asked |= !before;
    }

    /// Whether this PC's message of step `step` has to tell a fresh plan; `planned`: its player's ship flies a planned
    /// way. By hand there is no plan, and nobody waits for one any more.
    pub(super) fn is_due(&mut self, step: u64, planned: bool) -> bool {
        self.asked &= planned;
        self.asked && self.last.is_none_or(|last| step < last || step >= last + self.pause)
    }

    /// This PC's message of step `step` is on its way, with all it wants; `anew`: it told a fresh plan.
    pub(super) fn sent(&mut self, step: u64, anew: bool) {
        self.wanted = 0;
        if anew {
            let soon = self.last.is_some_and(|last| step >= last && step < last + self.pause + CALM);
            self.pause = if soon { (self.pause * 2).min(PAUSE_MOST) } else { PAUSE };
            self.last = Some(step);
            self.asked = false;
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// One PC asks once in one message; the pilot's PC tells one fresh plan.
    #[test]
    fn one_question_has_one_answer() {
        let (mut other, mut pilot) = (Anew::new(), Anew::new());
        assert!(!pilot.is_due(100, true));
        other.want(2);
        other.want(2);
        assert_eq!(other.wanted(), 0b10);
        other.sent(100, false);
        assert_eq!(other.wanted(), 0);
        pilot.ask(100);
        assert!(pilot.is_due(106, true));
        pilot.sent(106, true);
        assert!(!pilot.is_due(400, true));
        // what was still to be asked when the answer came is from a place of before
        other.want(2);
        other.want(3);
        other.answered(2);
        assert_eq!(other.wanted(), 0b100);
    }

    /// Who asks while the answer is on its way compared places from before it; later it counts.
    #[test]
    fn a_question_from_before_the_answer_is_old() {
        let mut pilot = Anew::new();
        pilot.ask(100);
        pilot.sent(106, true);
        pilot.ask(115);
        assert!(!pilot.is_due(300, true));
        pilot.ask(130);
        assert!(!pilot.is_due(131, true), "not so soon");
        assert!(pilot.is_due(166, true));
        assert!(pilot.is_due(3, true), "another session counts from the start");
    }

    /// A ship that is wrong after every fresh plan gets them ever more seldom, until it was right for a while.
    #[test]
    fn plans_that_do_not_help_get_seldom() {
        let mut pilot = Anew::new();
        let mut told = Vec::new();
        for step in 0..12_000 {
            pilot.ask(step);
            if pilot.is_due(step, true) {
                pilot.sent(step, true);
                told.push(step);
            }
        }
        let pauses: Vec<u64> = told.windows(2).map(|two| two[1] - two[0]).collect();
        assert_eq!(pauses, [60, 120, 240, 480, 960, 1_920, 1_920, 1_920, 1_920, 1_920]);
        pilot.ask(20_000);
        assert!(pilot.is_due(20_000, true));
        pilot.sent(20_000, true);
        pilot.ask(20_060);
        assert!(pilot.is_due(20_060, true), "the first pause again");
    }

    /// By hand there is no plan: the question is forgotten. Nobody asks for a player who left.
    #[test]
    fn no_plan_by_hand() {
        let mut pilot = Anew::new();
        pilot.ask(100);
        assert!(!pilot.is_due(101, false));
        assert!(!pilot.is_due(102, true));
        pilot.want(3);
        pilot.want(1);
        pilot.keep(0b011);
        assert_eq!(pilot.wanted(), 0b001);
    }
}
