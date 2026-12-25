//! The message, an event of the mission op (0x48): where the sender's ship was in one step. One shape: kind, flags, the
//! players whose ships the sender wants planned anew (bit k - 1), the step, the ship's key, the sector's key, the key of
//! the docking bay it lies in (0: none), X4's game time, then the numbers of the place, bit by bit as X4 has them.
use super::place::{Place, Three, Turn};

/// Its first byte (0x40 and 0x41 are the players' property's, factions/players_property/messages.rs).
const PLACE: u8 = 0x42;
/// The flag of a ship that is in no dock.
const FREE: u8 = 1;
/// The flag of a ship its player flies.
const FLOWN: u8 = 2;
/// The flag of a place from which every PC plans the ship's way anew.
const ANEW: u8 = 4;
/// The numbers: place, turn, speed, spin.
const NUMBERS: usize = 18;
/// Its bytes.
pub(super) const LENGTH: usize = 3 + 4 + 4 * 8 + NUMBERS * 4;

/// What one PC tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Told {
    /// Where its player's ship was
    pub(super) place: Place,
    /// in this step.
    pub(super) step: u32,
    /// Every PC plans the ship's way anew in the step the message is applied (anew.rs).
    pub(super) anew: bool,
    /// The players whose ships it wants planned anew (bit k - 1).
    pub(super) wanted: u8,
}

impl Told {
    /// The sender wants the way of player `player`'s ship planned anew. False for no player (0): this PC plays none.
    pub(super) fn asks_for(&self, player: u32) -> bool {
        (1..=u8::BITS).contains(&player) && self.wanted >> (player - 1) & 1 == 1
    }
}

/// Writes one part behind another.
struct Out {
    /// The message.
    bytes: [u8; LENGTH],
    /// Bytes written.
    used: usize,
}

impl Out {
    /// `part` comes next.
    fn put(&mut self, part: &[u8]) {
        self.bytes[self.used..][..part.len()].copy_from_slice(part);
        self.used += part.len();
    }
}

/// The message that says `told`.
pub(super) fn write(told: &Told) -> [u8; LENGTH] {
    let mut out = Out { bytes: [0; LENGTH], used: 0 };
    let place = &told.place;
    let flags = [(place.free, FREE), (place.flown, FLOWN), (told.anew, ANEW)];
    let flags = flags.iter().filter(|(is, _)| *is).fold(0, |all, (_, flag)| all | flag);
    out.put(&[PLACE, flags, told.wanted]);
    out.put(&told.step.to_le_bytes());
    out.put(&place.ship.to_le_bytes());
    out.put(&place.sector.to_le_bytes());
    out.put(&place.dock.to_le_bytes());
    out.put(&place.time.to_le_bytes());
    let turn = place.turn.iter().flatten();
    for number in place.at.iter().chain(turn).chain(&place.speed).chain(&place.spin) {
        out.put(&number.to_le_bytes());
    }
    out.bytes
}

/// Reads one part behind another.
struct In<'a>(&'a [u8]);

impl In<'_> {
    /// The next part; None at the end.
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (part, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*part)
    }

    /// The next eight bytes.
    fn long(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    /// The next three numbers.
    fn three(&mut self) -> Option<Three> {
        let mut three = [0.0; 3];
        for number in &mut three {
            *number = f32::from_le_bytes(self.take()?);
        }
        Some(three)
    }
}

/// What `data` tells; None when it is no such message in its exact shape, or no ship can be there.
pub(super) fn read(data: &[u8]) -> Option<Told> {
    let mut from = In(data);
    let [kind, flags, wanted] = from.take()?;
    if kind != PLACE || flags > FREE | FLOWN | ANEW || data.len() != LENGTH {
        return None;
    }
    let step = u32::from_le_bytes(from.take()?);
    let (ship, sector, dock) = (from.long()?, from.long()?, from.long()?);
    let time = f64::from_bits(from.long()?);
    let at = from.three()?;
    let turn: Turn = [from.three()?, from.three()?, from.three()?];
    let (speed, spin) = (from.three()?, from.three()?);
    let (free, flown) = (flags & FREE != 0, flags & FLOWN != 0);
    let place = Place { ship, sector, time, at, turn, speed, spin, free, dock, flown, planned: false };
    // a ship that is in a dock is not free
    let whole = place.is_possible() && (dock == 0 || !free);
    whole.then_some(Told { place, step, anew: flags & ANEW != 0, wanted })
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    data.first() == Some(&PLACE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship with another number everywhere.
    const SHIP: Place = Place {
        ship: 0x9_1ec1,
        sector: 0xb_aa01,
        time: 12_345.678_9,
        at: [-1.5e5, 0.1, 7.25],
        turn: [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        speed: [3.0, -4.0, 5_000.0],
        spin: [0.01, 0.02, -0.03],
        free: true,
        dock: 0,
        flown: false,
        planned: false,
    };
    /// Its message.
    const TOLD: Told = Told { place: SHIP, step: 70_001, anew: false, wanted: 0 };

    /// It comes back bit by bit, and fits an event.
    #[test]
    fn a_place_comes_back() {
        const { assert!(LENGTH <= crate::players::FACT_FIT) };
        let bytes = write(&TOLD);
        assert!(is_ours(&bytes));
        assert_eq!(read(&bytes), Some(TOLD));
        let place = Place { free: false, dock: 0xd_0cc1, flown: true, ..SHIP };
        let docked = Told { place, step: 1, anew: true, wanted: 0x81 };
        assert_eq!(read(&write(&docked)), Some(docked));
    }

    /// The first bit is player 1; a PC that plays nobody is never asked.
    #[test]
    fn it_asks_for_players() {
        let told = Told { wanted: 0b1000_0010, ..TOLD };
        let asked = core::array::from_fn::<bool, 11, _>(|player| told.asks_for(player as u32));
        let mut meant = [false; 11];
        (meant[2], meant[8]) = (true, true);
        assert_eq!(asked, meant);
    }

    /// Nothing but the exact shape is read, and no impossible place.
    #[test]
    fn a_message_has_one_shape() {
        let bytes = write(&TOLD);
        assert_eq!(read(&bytes[..LENGTH - 1]), None);
        assert_eq!(read(&[]), None);
        for (at, bad) in [(0, 0x41), (1, 8)] {
            let mut wrong = bytes;
            wrong[at] = bad;
            assert_eq!(read(&wrong), None, "byte {at}");
        }
        let nowhere = Place { at: [f32::NAN, 0.0, 0.0], ..SHIP };
        assert_eq!(read(&write(&Told { place: nowhere, ..TOLD })), None);
        let both = Place { dock: 5, ..SHIP };
        assert_eq!(read(&write(&Told { place: both, ..TOLD })), None, "free and in a dock");
    }
}
