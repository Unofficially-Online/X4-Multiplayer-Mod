//! The two messages, events of the mission op (0x48): the wares in the hold of the sender's ship in one step, in as many parts
//! as they need, and a trade of that ship that is over.
use super::book::{Hold, PLAYERS, WARES};
use super::deals::Deal;
use crate::players::FACT_FIT;

/// The first byte of the hold's (0x40 to 0x45 are the players' property's, places', lost ships' and the hull's).
const HOLD: u8 = 0x46;
/// The first byte of the trade's.
const DEAL: u8 = 0x47;
/// Bytes of a part before its wares: kind, which part, how many, the step, the ship's key.
const HEAD: usize = 3 + 4 + 8;
/// Bytes of a ware: its key and how much.
const WARE: usize = 8;
/// Wares in one part, at most.
const EACH: usize = (FACT_FIT - HEAD) / WARE;
/// The longest part.
const LENGTH: usize = HEAD + EACH * WARE;
/// Parts of the fullest hold.
const PARTS: usize = WARES.div_ceil(EACH);
/// Bytes of a trade: kind, 1 when the ship sells, the ship's key, the other's, the ware's, how much.
const TRADE: usize = 2 + 8 + 8 + 4 + 4;

/// Bytes read one after the other.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    /// The next `N`; None: there are fewer.
    fn next<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (&bytes, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(bytes)
    }

    /// The next four as a number.
    fn word(&mut self) -> Option<u32> {
        self.next().map(u32::from_le_bytes)
    }

    /// The next eight as a number.
    fn long(&mut self) -> Option<u64> {
        self.next().map(u64::from_le_bytes)
    }
}

/// The parts that say: in step `step` the sender's ship had `hold`. `push` takes one after the other; false: it did not
/// take them all.
pub(super) fn write(hold: &Hold, step: u32, push: impl Fn(&[u8]) -> bool) -> bool {
    let parts = hold.wares().len().div_ceil(EACH).max(1);
    (0..parts).all(|part| {
        let mut bytes = [0; LENGTH];
        [bytes[0], bytes[1], bytes[2]] = [HOLD, part as u8, parts as u8];
        bytes[3..7].copy_from_slice(&step.to_le_bytes());
        bytes[7..HEAD].copy_from_slice(&hold.ship.to_le_bytes());
        let wares = hold.wares().iter().skip(part * EACH).take(EACH);
        let length = HEAD + wares.len() * WARE;
        for ((ware, amount), to) in wares.zip(bytes[HEAD..].chunks_exact_mut(WARE)) {
            to[..4].copy_from_slice(&ware.to_le_bytes());
            to[4..].copy_from_slice(&amount.to_le_bytes());
        }
        push(&bytes[..length])
    })
}

/// The message that says: the sender's ship is done with `deal`.
pub(super) fn write_deal(deal: &Deal) -> [u8; TRADE] {
    let mut bytes = [0; TRADE];
    (bytes[0], bytes[1]) = (DEAL, u8::from(deal.sells));
    bytes[2..10].copy_from_slice(&deal.ship.to_le_bytes());
    bytes[10..18].copy_from_slice(&deal.other.to_le_bytes());
    bytes[18..22].copy_from_slice(&deal.ware.to_le_bytes());
    bytes[22..].copy_from_slice(&deal.amount.to_le_bytes());
    bytes
}

/// The trade in `data`; None when it is no such message in its exact shape.
pub(super) fn read_deal(data: &[u8]) -> Option<Deal> {
    let mut from = Reader(data);
    let [kind, sells] = from.next()?;
    let deal = Deal {
        ship: from.long()?,
        other: from.long()?,
        ware: from.word()?,
        amount: from.word()?,
        sells: sells == 1,
    };
    let whole = kind == DEAL && sells <= 1 && from.0.is_empty();
    Some(deal).filter(|deal| whole && deal.ship != 0 && deal.other != 0 && deal.ware != 0)
}

/// One part of a hold.
#[derive(Clone, Copy)]
struct Part<'a> {
    /// Which of how many.
    place: [u8; 2],
    /// The step it is of.
    step: u32,
    /// The ship's key.
    ship: u64,
    /// Its wares, as bytes.
    wares: &'a [u8],
}

/// The part in `data`; None when it is no such message in its exact shape.
fn part(data: &[u8]) -> Option<Part<'_>> {
    let mut from = Reader(data);
    let [kind, at, parts] = from.next()?;
    let part = Part { place: [at, parts], step: from.word()?, ship: from.long()?, wares: from.0 };
    let wares = part.wares.len() / WARE;
    // every part but the last is full, and only an empty hold has an empty one
    let full = wares == EACH || at + 1 == parts && (wares > 0 || parts == 1);
    let whole = kind == HOLD
        && at < parts
        && usize::from(parts) <= PARTS
        && part.wares.len().is_multiple_of(WARE)
        && wares <= EACH
        && full
        && part.ship != 0;
    Some(part).filter(|_| whole)
}

/// Whether `data` is one of ours in its exact shape.
pub(super) fn is_whole(data: &[u8]) -> bool {
    part(data).is_some() || read_deal(data).is_some()
}

/// Holds in the making, by player: their parts come one after the other in one step.
#[derive(Clone, Copy)]
pub(super) struct Parts([Option<(Hold, u32, u8)>; PLAYERS]);

impl Parts {
    /// None has begun.
    pub(super) const fn new() -> Self {
        Self([None; PLAYERS])
    }

    /// One more part from player `player`: the hold and its step when it was the last one. Err: it is no part of a hold.
    pub(super) fn take(&mut self, player: u32, data: &[u8]) -> Result<Option<(Hold, u32)>, ()> {
        let Part { place: [at, parts], step, ship, wares } = part(data).ok_or(())?;
        let making = &mut self.0[player as usize - 1];
        if at == 0 {
            *making = Some((Hold::new(ship), step, 0));
        }
        let begun = making.take().filter(|(hold, of, next)| (hold.ship, *of, *next) == (ship, step, at));
        // a part whose first one never came: the next message brings all of them
        let Some((mut hold, ..)) = begun else { return Ok(None) };
        let mut from = Reader(wares);
        while let Some((ware, amount)) = from.word().zip(from.word()) {
            hold.add(ware, amount).ok_or(())?;
        }
        if at + 1 == parts {
            return Ok(Some((hold, step)));
        }
        *making = Some((hold, step, at + 1));
        Ok(None)
    }
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    matches!(data.first(), Some(&(HOLD | DEAL)))
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::*;

    /// The wares of a full part.
    const FULL: u32 = EACH as u32;

    /// Ship 77 with `count` wares.
    fn hold(count: u32) -> Hold {
        let mut hold = Hold::new(77);
        for ware in 1..=count {
            hold.add(ware * 1000, ware).unwrap();
        }
        hold
    }

    /// Nothing, one part, just one part, and the most there can be come back whole, with the last part and not before.
    #[test]
    fn a_hold_comes_back() {
        for (count, parts) in [(0, 1), (1, 1), (FULL, 1), (FULL + 1, 2), (WARES as u32, PARTS)] {
            let (hold, taken, sent) = (hold(count), Cell::new(Parts::new()), Cell::new(0));
            assert!(write(&hold, 9000, |bytes| {
                assert!(is_ours(bytes) && is_whole(bytes) && bytes.len() <= FACT_FIT);
                sent.set(sent.get() + 1);
                let mut all = taken.get();
                let whole = all.take(2, bytes);
                taken.set(all);
                assert_eq!(whole, Ok((sent.get() == parts).then_some((hold, 9000))));
                true
            }));
            assert_eq!(sent.get(), parts);
        }
        assert!(!write(&hold(FULL + 1), 1, |bytes| bytes[1] == 0));
    }

    /// A part without the one before it, or of another step, makes no hold; other shapes are none of ours.
    #[test]
    fn only_whole_messages_count() {
        let last = Cell::new([0; LENGTH]);
        let keep = |bytes: &[u8]| {
            let mut whole = [0; LENGTH];
            whole[..bytes.len()].copy_from_slice(bytes);
            last.set(whole);
            true
        };
        write(&hold(FULL + 1), 7, keep);
        let last = &last.get()[..HEAD + WARE];
        let mut parts = Parts::new();
        assert_eq!(parts.take(2, last), Ok(None));
        write(&hold(FULL + 1), 8, |bytes| bytes[1] == 0 && parts_take(bytes));
        assert_eq!(parts.take(2, last), Ok(None));
        for wrong in [&last[..last.len() - 1], &last[..HEAD], &[HOLD], &[0x45; HEAD], &[]] {
            assert!(!is_whole(wrong));
        }
        assert!(!is_ours(&[0x45]) && !is_ours(&[]));
    }

    /// Any part is taken by itself.
    fn parts_take(bytes: &[u8]) -> bool {
        Parts::new().take(2, bytes).is_ok()
    }

    /// A trade comes back; a byte less, neither buying nor selling, and nobody to trade with do not.
    #[test]
    fn a_trade_comes_back() {
        let deal = Deal { ship: 1 << 63 | 5, other: 9, ware: 0xffff_fff0, amount: 0, sells: true };
        let bytes = write_deal(&deal);
        assert!(is_ours(&bytes) && is_whole(&bytes));
        assert_eq!(read_deal(&bytes), Some(deal));
        assert_eq!(read_deal(&bytes[..TRADE - 1]), None);
        let mut wrong = bytes;
        wrong[1] = 2;
        assert_eq!(read_deal(&wrong), None);
        assert_eq!(read_deal(&write_deal(&Deal { other: 0, ..deal })), None);
    }
}
