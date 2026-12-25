//! The message, an event of the mission op (0x48): hull and shields of the sender's ship in one step. One shape: kind, the
//! step, the ship's key, then the numbers, bit by bit as X4 has them.
use super::book::Health;

/// Its first byte (0x40 to 0x44 are the players' property's, places' and lost ships').
const HEALTH: u8 = 0x45;
/// Its bytes.
pub(super) const LENGTH: usize = 1 + 4 + 8 + 3 * 8;

/// The message that says: in step `step` the sender's ship was as `health`.
pub(super) fn write(health: &Health, step: u32) -> [u8; LENGTH] {
    let mut bytes = [HEALTH; LENGTH];
    bytes[1..5].copy_from_slice(&step.to_le_bytes());
    let words = [health.ship, health.hull.to_bits(), health.shield.to_bits(), health.changed.to_bits()];
    for (part, word) in bytes[5..].chunks_exact_mut(8).zip(words) {
        part.copy_from_slice(&word.to_le_bytes());
    }
    bytes
}

/// What `data` says and of which step; None when it is no such message in its exact shape, or no ship can be so.
pub(super) fn read(data: &[u8]) -> Option<(Health, u32)> {
    let (&[kind], rest) = data.split_first_chunk()?;
    let (step, rest) = rest.split_first_chunk()?;
    if kind != HEALTH || data.len() != LENGTH {
        return None;
    }
    let mut words = [0u64; 4];
    for (word, part) in words.iter_mut().zip(rest.chunks_exact(8)) {
        *word = u64::from_le_bytes(part.try_into().ok()?);
    }
    let [ship, hull, shield, changed] = words;
    let [hull, shield, changed] = [hull, shield, changed].map(f64::from_bits);
    let health = Health { ship, hull, shield, changed };
    health.is_possible().then_some((health, u32::from_le_bytes(*step)))
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    data.first() == Some(&HEALTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It comes back bit by bit; a byte more or less, no ship, less than no hull and no number at all do not.
    #[test]
    fn a_message_comes_back() {
        let health = Health { ship: 0x8000_0123_4567_89ab, hull: 1234.5, shield: 0.1, changed: 1.0e6 / 3.0 };
        let bytes = write(&health, 70_000);
        assert!(is_ours(&bytes));
        assert_eq!(read(&bytes), Some((health, 70_000)));
        assert_eq!(read(&bytes[..LENGTH - 1]), None);
        let mut longer = [0; LENGTH + 1];
        longer[..LENGTH].copy_from_slice(&bytes);
        assert_eq!(read(&longer), None);
        for wrong in [
            Health { ship: 0, ..health },
            Health { hull: -1.0, ..health },
            Health { shield: f64::NAN, ..health },
            Health { changed: f64::INFINITY, ..health },
            Health { hull: 1e13, ..health },
        ] {
            assert_eq!(read(&write(&wrong, 7)), None);
        }
        assert!(!is_ours(&[0x44]) && !is_ours(&[]));
    }
}
