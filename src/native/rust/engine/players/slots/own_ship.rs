//! Each player's own ship: the one they fly, or have left last, until somebody else flies it. It stays theirs while they
//! walk about the station it is docked at: that is where they trade. The same on every PC, as who flies what is.
use x4::{Cell, Component, registry};

use super::ship_lost::world as ships;

/// Player slots.
const PLAYERS: usize = 8;

/// The runtime ID of each player's own ship; 0: none known.
static OWN: Cell<[u64; PLAYERS]> = Cell::new([0; PLAYERS]);

/// `own` after player `player` was seen to fly the ship `flown`: it is theirs and nobody else's.
fn taken(mut own: [u64; PLAYERS], player: u32, flown: u64) -> [u64; PLAYERS] {
    for ship in own.iter_mut().filter(|ship| **ship == flown) {
        *ship = 0;
    }
    own[player as usize - 1] = flown;
    own
}

/// Once a step, before anybody asks: who flies what now. `there`: the players in the game (bit k - 1).
pub(super) fn step(there: u8) {
    for player in 1..=PLAYERS as u32 {
        if there >> (player - 1) & 1 == 0 {
            OWN.set_at(player as usize - 1, 0);
        } else if let Some((_, flown)) = ships::ship_of(player)
            && OWN.at(player as usize - 1) != flown
        {
            OWN.set(taken(OWN.get(), player, flown));
        }
    }
}

/// Player `player`'s own ship; None: they have none here.
pub(super) fn of(player: u32) -> Option<Component> {
    let at = (player as usize).checked_sub(1).filter(|&at| at < PLAYERS)?;
    Some(OWN.at(at)).filter(|&ship| ship != 0).and_then(registry::find)
}

/// The player whose own ship has this runtime ID; 0: nobody's.
pub(in crate::players) fn whose(runtime: u64) -> u32 {
    let owner = OWN.get().iter().position(|&ship| ship == runtime && ship != 0);
    owner.map_or(0, |at| at as u32 + 1)
}

/// A new world: nobody has flown anything.
pub(super) fn forget() {
    OWN.set([0; PLAYERS]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player keeps the ship they left until they, or somebody else, fly another one.
    #[test]
    fn a_ship_has_one_player() {
        let own = taken(taken([0; PLAYERS], 1, 50), 2, 60);
        assert_eq!(own[..3], [50, 60, 0]);
        assert_eq!(taken(own, 1, 70)[..3], [70, 60, 0]);
        // player 3 takes the ship player 2 has left
        assert_eq!(taken(own, 3, 60)[..3], [50, 0, 60]);
        assert_eq!(taken(own, 2, 60), own);
    }
}
