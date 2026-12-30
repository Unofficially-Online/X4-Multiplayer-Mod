//! A local map confirmation before it enters the replay queue. These IDs never go on the wire.
use super::types::RECORDS_MAX;

/// One payment for the yard at index zero and one SellPlayerShip per quoted hull.
#[derive(Clone, Copy)]
pub(super) struct Quote {
    /// The payment's record and one for each hull, 0 without a sale.
    records: usize,
    /// The yard, then the hulls: a matched hull is 0, a yard of 0 makes the whole sale invalid.
    ids: [u64; RECORDS_MAX],
}

impl Quote {
    /// No pending sale.
    pub(super) const EMPTY: Self = Self { records: 0, ids: [0; RECORDS_MAX] };

    /// The local UI passes native 64-bit IDs, without converting them to floating point.
    pub(super) fn read(selection: &[u8]) -> Result<Self, &'static core::ffi::CStr> {
        if selection.len() > RECORDS_MAX * 8 {
            return Err(c"sale_limit");
        }
        if selection.len() < 16 || !selection.len().is_multiple_of(8) {
            return Err(c"incomplete_sale");
        }
        let mut quote = Self::EMPTY;
        for bytes in selection.chunks_exact(8) {
            let id = u64::from_ne_bytes(bytes.try_into().expect("a full ID"));
            if id == 0 || quote.ids[..quote.records].contains(&id) {
                return Err(c"incomplete_sale");
            }
            quote.ids[quote.records] = id;
            quote.records += 1;
        }
        Ok(quote)
    }

    /// A quote is pending until the open batch is flushed or discarded.
    pub(super) fn pending(&self) -> bool {
        self.records != 0
    }

    /// Match each hull once, in any order. An extra hull invalidates even a complete prefix.
    pub(super) fn take(&mut self, ship: u64, yard: u64) -> bool {
        if ship != 0
            && yard != 0
            && self.ids[0] == yard
            && let Some(id) = self.ids[1..self.records].iter_mut().find(|id| **id == ship)
        {
            *id = 0;
            return true;
        }
        self.ids[0] = 0;
        false
    }

    /// Ordinary batches are unaffected. A sale must contain the payment and every quoted record.
    pub(super) fn ready(&self, records: u32) -> bool {
        !self.pending() || (self.ids[0] != 0 && self.records == records as usize)
    }
}
