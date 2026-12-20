//! Double-buffered ware-to-trade-offer posting lists (`TradeIndex`) with zero heap allocation.
//! Answers `FindTradeOffer` in `O(matches_for_ware)` instead of scanning every offer in the universe.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

/// Sentinel index terminating a ware posting list.
const EMPTY: u32 = u32::MAX;

/// One station buy or sell trade offer indexed by `(ware_id, is_buy)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TradeOffer {
    /// Unique runtime ID of the trade offer (canonical ascending tie-breaker).
    pub offer_rid: u64,
    /// Runtime ID of the station owning this offer.
    pub station_rid: u64,
    /// Sector identifier containing the station.
    pub sector_id: u32,
    /// Dense ware identifier (`0..MAX_WARES`).
    pub ware_id: u16,
    /// Offer side: `0` = sell offer (lowest price wins), `1` = buy offer (highest price wins).
    pub is_buy: u8,
    /// Available ware quantity.
    pub amount: u32,
    /// Unit price in credits.
    pub price_credits: u32,
}

impl TradeOffer {
    /// Zeroed placeholder trade offer for static array initialization.
    pub(crate) const EMPTY: Self = Self {
        offer_rid: 0,
        station_rid: 0,
        sector_id: 0,
        ware_id: 0,
        is_buy: 0,
        amount: 0,
        price_credits: 0,
    };
}

/// One static posting-list bank (`Bank[0]` or `Bank[1]`).
struct TradeBank<const MAX_OFFERS: usize, const MAX_WARES: usize> {
    /// Dense offer table `[0..count)`.
    offers: Cell<[TradeOffer; MAX_OFFERS]>,
    /// Intrusive next-index chain for `(ware_id, side)` posting lists.
    next: Cell<[u32; MAX_OFFERS]>,
    /// Posting-list heads for sell offers (`is_buy == 0`), indexed by `ware_id`.
    head_sell: Cell<[u32; MAX_WARES]>,
    /// Posting-list heads for buy offers (`is_buy != 0`), indexed by `ware_id`.
    head_buy: Cell<[u32; MAX_WARES]>,
    /// Number of valid offers currently stored in this bank.
    count: Cell<usize>,
    /// Set when an insert exceeded `MAX_OFFERS` or `ware_id >= MAX_WARES`.
    overflowed: Cell<bool>,
}

impl<const MAX_OFFERS: usize, const MAX_WARES: usize> TradeBank<MAX_OFFERS, MAX_WARES> {
    /// Create an empty trade bank at compile time.
    const fn new() -> Self {
        Self {
            offers: Cell::new([TradeOffer::EMPTY; MAX_OFFERS]),
            next: Cell::new([EMPTY; MAX_OFFERS]),
            head_sell: Cell::new([EMPTY; MAX_WARES]),
            head_buy: Cell::new([EMPTY; MAX_WARES]),
            count: Cell::new(0),
            overflowed: Cell::new(false),
        }
    }

    /// Clear posting-list heads and counts before rebuilding this bank.
    fn clear(&self) {
        self.head_sell.fill(EMPTY);
        self.head_buy.fill(EMPTY);
        self.count.set(0);
        self.overflowed.set(false);
    }

    /// Insert one offer into its `(ware_id, is_buy)` posting list; returns `false` on overflow.
    fn insert(&self, offer: TradeOffer) -> bool {
        let idx = self.count.get();
        let ware = usize::from(offer.ware_id);
        if idx >= MAX_OFFERS || ware >= MAX_WARES {
            self.overflowed.set(true);
            return false;
        }
        let heads = if offer.is_buy != 0 { &self.head_buy } else { &self.head_sell };
        let prev = heads.at(ware);
        self.offers.set_at(idx, offer);
        self.next.set_at(idx, prev);
        heads.set_at(ware, idx as u32);
        self.count.set(idx + 1);
        true
    }
}

/// Double-buffered ware-to-offer posting lists: frozen `Bank[N-1]` for reads, `Bank[N]` for writes.
pub(crate) struct TradeIndex<const MAX_OFFERS: usize, const MAX_WARES: usize> {
    /// Two static posting-list banks swapped atomically at the step barrier.
    banks: [TradeBank<MAX_OFFERS, MAX_WARES>; 2],
    /// Active frozen read bank (`0` or `1`).
    read_bank: AtomicU32,
    /// Monotonic flip generation counter.
    generation: AtomicU64,
}

impl<const MAX_OFFERS: usize, const MAX_WARES: usize> TradeIndex<MAX_OFFERS, MAX_WARES> {
    /// Create an empty double-buffered trade index at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            banks: [TradeBank::new(), TradeBank::new()],
            read_bank: AtomicU32::new(0),
            generation: AtomicU64::new(0),
        }
    }

    /// Return the frozen read bank reference (`Bank[N-1]`).
    fn read_ref(&self) -> &TradeBank<MAX_OFFERS, MAX_WARES> {
        &self.banks[(self.read_bank.load(Acquire) & 1) as usize]
    }

    /// Return the writable step-barrier bank reference (`Bank[N]`).
    fn write_ref(&self) -> &TradeBank<MAX_OFFERS, MAX_WARES> {
        &self.banks[((self.read_bank.load(Acquire) ^ 1) & 1) as usize]
    }

    /// Clear the write bank (`Bank[N]`) before inserting a step's offers.
    pub(crate) fn begin_write(&self) {
        self.write_ref().clear();
    }

    /// Insert one trade offer into the write bank (`Bank[N]`).
    pub(crate) fn insert_write(&self, offer: TradeOffer) -> bool {
        self.write_ref().insert(offer)
    }

    /// Rebuild the write bank (`Bank[N]`) from `offers`; returns the number of indexed offers.
    pub(crate) fn rebuild_write_bank(&self, offers: &[TradeOffer]) -> usize {
        let bank = self.write_ref();
        bank.clear();
        let mut inserted = 0;
        for &offer in offers {
            if bank.insert(offer) {
                inserted += 1;
            }
        }
        inserted
    }

    /// Publish the rebuilt write bank as the frozen read bank and return the new generation.
    pub(crate) fn flip(&self) -> u64 {
        let next_read = (self.read_bank.load(Relaxed) ^ 1) & 1;
        self.read_bank.store(next_read, Release);
        self.generation.fetch_add(1, Release).wrapping_add(1)
    }

    /// Current published generation counter.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Acquire)
    }

    /// Number of trade offers stored in the frozen read bank.
    pub(crate) fn read_count(&self) -> usize {
        self.read_ref().count.get()
    }

    /// Return `true` if the frozen read bank overflowed `MAX_OFFERS` or `MAX_WARES`.
    pub(crate) fn read_overflowed(&self) -> bool {
        self.read_ref().overflowed.get()
    }

    /// Find top matching offers for `(ware_id, is_buy)` sorted by best price with `offer_rid` tie-break.
    pub(crate) fn find_best_offers(
        &self,
        ware_id: u16,
        is_buy: u8,
        min_amount: u32,
        max_results: usize,
        out: &mut [TradeOffer],
    ) -> usize {
        let limit = max_results.min(out.len());
        let ware = usize::from(ware_id);
        if limit == 0 || ware >= MAX_WARES {
            return 0;
        }
        let bank = self.read_ref();
        let buy = is_buy != 0;
        let mut idx = if buy { bank.head_buy.at(ware) } else { bank.head_sell.at(ware) };
        let mut found = 0usize;
        while idx != EMPTY {
            let offer = bank.offers.at(idx as usize);
            if offer.amount >= min_amount {
                insert_ranked(&mut out[..limit], &mut found, offer, buy);
            }
            idx = bank.next.at(idx as usize);
        }
        found
    }

    /// Find the single best offer for `(ware_id, is_buy)` matching `min_amount` and optional `sector_filter`.
    pub(crate) fn find_best_offer(
        &self,
        ware_id: u16,
        is_buy: u8,
        min_amount: u32,
        sector_filter: Option<u32>,
    ) -> Option<TradeOffer> {
        let ware = usize::from(ware_id);
        if ware >= MAX_WARES {
            return None;
        }
        let bank = self.read_ref();
        let buy = is_buy != 0;
        let mut idx = if buy { bank.head_buy.at(ware) } else { bank.head_sell.at(ware) };
        let mut best: Option<TradeOffer> = None;
        while idx != EMPTY {
            let offer = bank.offers.at(idx as usize);
            let sector_ok = match sector_filter {
                Some(sec) => offer.sector_id == sec,
                None => true,
            };
            if sector_ok
                && offer.amount >= min_amount
                && match best {
                    None => true,
                    Some(ref cur) => is_better_offer(&offer, cur, buy),
                }
            {
                best = Some(offer);
            }
            idx = bank.next.at(idx as usize);
        }
        best
    }
}

/// Canonical total order: highest price for buy, lowest price for sell, ascending `offer_rid` on ties.
pub(crate) fn is_better_offer(a: &TradeOffer, b: &TradeOffer, is_buy: bool) -> bool {
    if a.price_credits != b.price_credits {
        if is_buy { a.price_credits > b.price_credits } else { a.price_credits < b.price_credits }
    } else {
        a.offer_rid < b.offer_rid
    }
}

/// Insert `offer` into bounded canonically-sorted slice `out[..*found]`.
fn insert_ranked(out: &mut [TradeOffer], found: &mut usize, offer: TradeOffer, is_buy: bool) {
    let cap = out.len();
    if *found < cap {
        let pos = out[..*found].partition_point(|existing| is_better_offer(existing, &offer, is_buy));
        out.copy_within(pos..*found, pos + 1);
        out[pos] = offer;
        *found += 1;
    } else if is_better_offer(&offer, &out[cap - 1], is_buy) {
        let pos = out.partition_point(|existing| is_better_offer(existing, &offer, is_buy));
        out.copy_within(pos..cap - 1, pos + 1);
        out[pos] = offer;
    }
}
