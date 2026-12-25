//! Which copies have to be put into a dock. A player's ship lies in a docking bay on its pilot's PC; the copy here is free:
//! it flew in by itself and was set right on its way, or X4 gave it no leave here. Asked for at once, and again after a
//! while when X4 says no (another ship lies there on this PC). Once a copy has been in a dock since its pilot's ship went
//! into one, it is left alone: it may be on its way out already, a moment before its pilot's. Pure.
use super::book::PLAYERS;
use super::place::Place;

/// Steps after which X4 is asked again when it said no.
const AGAIN: u64 = 150;

/// One player's ship.
#[derive(Clone, Copy)]
struct Ship {
    /// The ship its pilot flew into the dock, by its key; 0: none. They may leave the seat, it lies there still.
    flown: u64,
    /// This PC's copy has been in a dock since then.
    lay: bool,
    /// The step in which X4 is asked again, at the earliest.
    next: u64,
}

/// Every player's ship.
#[derive(Clone, Copy)]
pub(super) struct Berth([Ship; PLAYERS]);

impl Ship {
    /// It lies in no dock.
    const NONE: Self = Self { flown: 0, lay: false, next: 0 };
}

impl Berth {
    /// Nothing is known.
    pub(super) const fn new() -> Self {
        Self([Ship::NONE; PLAYERS])
    }

    /// Player `player` told in step `step` that their ship was at `told`; here it is at `now`. The docking bay it has to
    /// be put into now.
    pub(super) fn wants(&mut self, player: u32, step: u64, told: &Place, now: &Place) -> Option<u64> {
        let ship = &mut self.0[player as usize - 1];
        if told.dock == 0 || (ship.flown != told.ship && ship.flown != 0) {
            *ship = Ship::NONE;
        }
        if told.dock == 0 {
            return None;
        }
        if told.flown {
            ship.flown = told.ship;
        }
        ship.lay |= now.dock != 0;
        let beside = ship.flown == told.ship && now.free && told.sector == now.sector;
        (beside && !ship.lay && step >= ship.next).then_some(told.dock)
    }

    /// X4 was asked in step `step`, and did it or not.
    pub(super) fn asked(&mut self, player: u32, step: u64, done: bool) {
        let ship = &mut self.0[player as usize - 1];
        (ship.lay, ship.next) = (done, step + AGAIN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship free in space.
    const FREE: Place = Place {
        ship: 7,
        sector: 9,
        time: 1.0,
        at: [0.0; 3],
        turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        speed: [0.0; 3],
        spin: [0.0; 3],
        free: true,
        dock: 0,
        flown: true,
        planned: false,
    };
    /// The same in bay 5.
    const DOCKED: Place = Place { free: false, dock: 5, ..FREE };

    /// The pilot's ship lands, the copy does not: it is put into the bay once, also when its pilot leaves a moment later.
    #[test]
    fn a_copy_that_missed_the_dock_is_put_in() {
        let mut berth = Berth::new();
        assert_eq!(berth.wants(2, 7000, &FREE, &FREE), None);
        assert_eq!(berth.wants(2, 7213, &DOCKED, &FREE), Some(5));
        berth.asked(2, 7213, true);
        // on its way out here already, not yet on its pilot's PC
        assert_eq!(berth.wants(2, 9000, &DOCKED, &FREE), None);
        assert_eq!(berth.wants(2, 9015, &FREE, &FREE), None);
        assert_eq!(berth.wants(2, 9900, &DOCKED, &FREE), Some(5), "the next landing");
    }

    /// A copy that docked by itself is left alone, in whatever bay.
    #[test]
    fn a_copy_that_docked_is_left_alone() {
        let mut berth = Berth::new();
        assert_eq!(berth.wants(2, 7213, &DOCKED, &Place { dock: 6, ..DOCKED }), None);
        assert_eq!(berth.wants(2, 7228, &DOCKED, &FREE), None);
    }

    /// X4 said no: asked again after a while, also when the pilot has left the seat. Not from another sector, nor for a
    /// ship its player never flew there, nor without a bay.
    #[test]
    fn a_full_bay_is_asked_for_again() {
        let mut berth = Berth::new();
        let left = Place { flown: false, ..DOCKED };
        assert_eq!(berth.wants(2, 7198, &left, &FREE), None, "never flown there");
        assert_eq!(berth.wants(2, 7213, &DOCKED, &FREE), Some(5));
        berth.asked(2, 7213, false);
        assert_eq!(berth.wants(2, 7213 + AGAIN - 1, &DOCKED, &FREE), None);
        assert_eq!(berth.wants(2, 7213 + AGAIN, &DOCKED, &Place { sector: 8, ..FREE }), None);
        assert_eq!(berth.wants(2, 7213 + AGAIN, &left, &FREE), Some(5));
        assert_eq!(berth.wants(2, 7213 + AGAIN, &Place { ship: 8, ..left }, &FREE), None, "another ship");
        assert_eq!(berth.wants(2, 7213 + AGAIN, &Place { dock: 0, ..DOCKED }, &FREE), None);
    }
}
