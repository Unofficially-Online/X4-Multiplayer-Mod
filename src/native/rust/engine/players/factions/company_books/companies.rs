//! Whose company is which, as last seen in a step: outside every player's own view, in which X4's names of the companies
//! are exchanged.
use x4::data::faction;
use x4::{Address, Cell};

use crate::players::factions::faction_present::slot_faction;

/// The players of a session, at most.
pub(super) const PLAYERS: usize = 8;
/// Player 1's company's name in X4, and in a game of one company everybody's.
const FIRST: &[u8] = b"player";
/// The others': this and the number of the player it was made for.
const OTHERS: &[u8] = b"x4lan_player";

/// The number of player k's company at k - 1, 0 for none: 1, or the number in its name. A company keeps its name through
/// saves, whoever plays it.
static NUMBERS: Cell<[u8; PLAYERS]> = Cell::new([0; PLAYERS]);

/// The company of each player as X4 knows it, with them.
static COMPANIES: Cell<[Address; PLAYERS]> = Cell::new([Address::NULL; PLAYERS]);

/// The number in a company's name, 0 when it is no player's.
fn number_in(name: &[u8]) -> u8 {
    match name.strip_prefix(OTHERS) {
        _ if name == FIRST => 1,
        Some(&[digit @ b'2'..=b'8']) => digit - b'0',
        _ => 0,
    }
}

/// The number of `company`.
fn number_of(company: Address) -> u8 {
    let mut name = [0; OTHERS.len() + 1];
    let size = company.offset(faction::proposed::NAME_SIZE).read::<u64>().unwrap_or(0) as usize;
    let is_read = !company.is_null() && company.offset(faction::proposed::ID).read_into(&mut name);
    if is_read { name.get(..size).map_or(0, number_in) } else { 0 }
}

/// Once a step.
pub(super) fn refresh() {
    for player in 1..=PLAYERS {
        let company = slot_faction(player as u32);
        NUMBERS.set_at(player - 1, number_of(company));
        COMPANIES.set_at(player - 1, company);
    }
}

/// A new world: nothing is known.
pub(super) fn forget() {
    NUMBERS.fill(0);
    COMPANIES.fill(Address::NULL);
}

/// The number of player `player`'s company, 0 when it is not known.
pub(super) fn of(player: u32) -> u8 {
    if (1..=PLAYERS as u32).contains(&player) { NUMBERS.at(player as usize - 1) } else { 0 }
}

/// The number of X4's `company` in a game of more than one, else 0: right inside a player's own view too, in which its name
/// is exchanged.
pub(super) fn number_of_known(company: Address) -> u8 {
    let known = (0..PLAYERS).find(|&i| !company.is_null() && COMPANIES.at(i) == company);
    known.filter(|_| are_several()).map_or(0, |i| NUMBERS.at(i))
}

/// Whether the players have more than one company.
pub(super) fn are_several() -> bool {
    differ(NUMBERS.get())
}

/// Whether two of `numbers` are companies, and not the same.
fn differ(numbers: [u8; PLAYERS]) -> bool {
    let mut known = numbers.into_iter().filter(|&number| number != 0);
    known.next().is_some_and(|first| known.any(|number| number != first))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A company's number is the one in its name, not its player's.
    #[test]
    fn a_company_has_its_names_number() {
        assert_eq!(number_in(b"player"), 1);
        assert_eq!((2..=8).map(|n| number_in(&[OTHERS, &[b'0' + n]].concat())).sum::<u8>(), 35);
        for other in
            [&b"argon"[..], b"x4lan_player", b"x4lan_player1", b"x4lan_player9", b"x4lan_player22", b""]
        {
            assert_eq!(number_in(other), 0);
        }
    }

    /// Two players of one company are one company; an empty place is none.
    #[test]
    fn one_company_is_not_several() {
        assert!(!differ([0; 8]));
        assert!(!differ([1, 1, 0, 0, 1, 0, 0, 0]));
        assert!(!differ([0, 2, 2, 0, 0, 0, 0, 0]));
        assert!(differ([1, 0, 0, 0, 0, 0, 0, 4]));
        assert!(differ([1, 1, 3, 0, 0, 0, 0, 0]));
    }
}
