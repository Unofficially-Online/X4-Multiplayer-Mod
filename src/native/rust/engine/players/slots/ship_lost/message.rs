//! The two messages, events of the mission op (0x48).

/// The first byte of "my ship is lost" (0x40 to 0x42 are the players' property's and places').
const LOST: u8 = 0x43;
/// The first byte of "my spacesuit ends".
const SUIT: u8 = 0x44;
/// Bytes of the longer one: kind, X4's kill method, the ship's key, the killer's key.
const LENGTH: usize = 2 + 8 + 8;
/// Bytes of the shorter one: kind, X4's kill method, the step.
const SUIT_LENGTH: usize = 2 + 4;
/// X4's kill methods are fewer than this (pilot_death's history has the table).
const METHODS: u32 = 64;

/// What a player's PC tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Message {
    /// The ship with key `ship` is lost to the object with key `killer` (0: nobody), by X4's `method`.
    Lost {
        /// The ship's key.
        ship: u64,
        /// The killer's key.
        killer: u64,
        /// How.
        method: u32,
    },
    /// The spacesuit ends in step `due`, by X4's `method`.
    Suit {
        /// The step.
        due: u32,
        /// How.
        method: u32,
    },
}

/// `method` when X4 can have it, else 0, unknown.
fn known(method: u32) -> u8 {
    if method < METHODS { method as u8 } else { 0 }
}

impl Message {
    /// Its bytes and how many they are.
    pub(super) fn bytes(self) -> ([u8; LENGTH], usize) {
        let mut bytes = [0; LENGTH];
        match self {
            Self::Lost { ship, killer, method } => {
                bytes[..2].copy_from_slice(&[LOST, known(method)]);
                bytes[2..10].copy_from_slice(&ship.to_le_bytes());
                bytes[10..].copy_from_slice(&killer.to_le_bytes());
                (bytes, LENGTH)
            }
            Self::Suit { due, method } => {
                bytes[..2].copy_from_slice(&[SUIT, known(method)]);
                bytes[2..SUIT_LENGTH].copy_from_slice(&due.to_le_bytes());
                (bytes, SUIT_LENGTH)
            }
        }
    }

    /// The message in `data`; None when it is none in its exact shape.
    pub(super) fn read(data: &[u8]) -> Option<Self> {
        let (&[kind, method], rest) = data.split_first_chunk()?;
        let method = u32::from(method);
        if method >= METHODS {
            return None;
        }
        if kind == SUIT {
            return Some(Self::Suit { due: u32::from_le_bytes(rest.try_into().ok()?), method });
        }
        let (ship, killer) = rest.split_first_chunk()?;
        let (ship, killer) = (u64::from_le_bytes(*ship), u64::from_le_bytes(killer.try_into().ok()?));
        (kind == LOST && ship != 0).then_some(Self::Lost { ship, killer, method })
    }
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    matches!(data.first(), Some(&(LOST | SUIT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both come back; a byte more or less, a ship without a key and an impossible method do not.
    #[test]
    fn a_message_comes_back() {
        let lost = Message::Lost { ship: 0x8000_0123_4567_89ab, killer: 7, method: 8 };
        let suit = Message::Suit { due: 70_015, method: 15 };
        for message in [lost, suit] {
            let (bytes, length) = message.bytes();
            let mut longer = [0; LENGTH + 1];
            longer[..length].copy_from_slice(&bytes[..length]);
            assert!(is_ours(&bytes));
            assert_eq!(Message::read(&bytes[..length]), Some(message));
            assert_eq!(Message::read(&bytes[..length - 1]), None);
            assert_eq!(Message::read(&longer[..=length]), None);
        }
        assert_eq!(Message::read(&Message::Lost { ship: 0, killer: 7, method: 8 }.bytes().0), None);
        let (bytes, length) = Message::Suit { due: 1, method: 900 }.bytes();
        assert_eq!(Message::read(&bytes[..length]), Some(Message::Suit { due: 1, method: 0 }));
        assert_eq!(Message::read(&[SUIT, 200, 0, 0, 0, 0]), None);
        assert_eq!(Message::read(&[]), None);
        assert!(!is_ours(&[0x42]) && !is_ours(&[]));
    }
}
