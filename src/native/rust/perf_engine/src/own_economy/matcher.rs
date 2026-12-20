//! Deterministic parallel per-ware order matcher for `perf/own_economy`.
//! Partitions work strictly by `ware_id` across `1/2/4/8` workers and commits matches in canonical
//! `(ware_id ASC, score DESC, buyer_rid ASC, seller_rid ASC)` order with 100% bit-identical results.

use core::cmp::Ordering;

use super::ledger::{WareEntry, WareLedger};

/// Integer multiplier applied to `(buyer_price_tier - seller_price_tier)` when scoring candidate trades.
pub(crate) const SCORE_SCALE: i64 = 100;
/// Deterministic cross-sector distance penalty subtracted when `buyer_sector != seller_sector`.
pub(crate) const CROSS_SECTOR_PENALTY: i64 = 500;
/// Maximum per-ware entries buffered on the stack during single-ware matching.
pub(crate) const MAX_ENTRIES_PER_WARE: usize = 64;
/// Maximum candidate pairs evaluated per ware during deterministic matching.
pub(crate) const MAX_CANDIDATES_PER_WARE: usize = 512;

/// One matched buyer/seller trade order produced for a single ware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TradeMatch {
    /// Ware type identifier.
    pub(crate) ware_id: u32,
    /// Buying station runtime ID.
    pub(crate) buyer_rid: u64,
    /// Selling station runtime ID.
    pub(crate) seller_rid: u64,
    /// Buyer containing sector ID.
    pub(crate) buyer_sector: u32,
    /// Seller containing sector ID.
    pub(crate) seller_sector: u32,
    /// Matched integer trade volume.
    pub(crate) volume: u32,
    /// Canonical deterministic trade score (higher is better).
    pub(crate) score: i64,
}

impl TradeMatch {
    /// Empty zero-initialized trade match record.
    pub(crate) const EMPTY: Self = Self {
        ware_id: 0,
        buyer_rid: 0,
        seller_rid: 0,
        buyer_sector: 0,
        seller_sector: 0,
        volume: 0,
        score: 0,
    };
}

/// Candidate pair prior to greedy volume allocation inside one ware partition.
#[derive(Clone, Copy)]
struct Candidate {
    /// Index of buyer inside the sorted per-ware entry array.
    buyer_idx: u16,
    /// Index of seller inside the sorted per-ware entry array.
    seller_idx: u16,
    /// Ware ID (constant within a ware partition, kept for canonical comparator reuse).
    ware_id: u32,
    /// Buyer runtime ID.
    buyer_rid: u64,
    /// Seller runtime ID.
    seller_rid: u64,
    /// Deterministic integer trade score.
    score: i64,
}

impl Candidate {
    /// Empty placeholder candidate.
    const EMPTY: Self =
        Self { buyer_idx: 0, seller_idx: 0, ware_id: 0, buyer_rid: 0, seller_rid: 0, score: 0 };
}

/// Canonical total order over trade matches: `(ware_id ASC, score DESC, buyer_rid ASC, seller_rid ASC)`.
#[inline]
pub(crate) fn cmp_trade_canonical(a: &TradeMatch, b: &TradeMatch) -> Ordering {
    a.ware_id
        .cmp(&b.ware_id)
        .then_with(|| b.score.cmp(&a.score))
        .then_with(|| a.buyer_rid.cmp(&b.buyer_rid))
        .then_with(|| a.seller_rid.cmp(&b.seller_rid))
}

/// Canonical total order over candidates: `(ware_id ASC, score DESC, buyer_rid ASC, seller_rid ASC)`.
#[inline]
fn cmp_candidate_canonical(a: &Candidate, b: &Candidate) -> Ordering {
    a.ware_id
        .cmp(&b.ware_id)
        .then_with(|| b.score.cmp(&a.score))
        .then_with(|| a.buyer_rid.cmp(&b.buyer_rid))
        .then_with(|| a.seller_rid.cmp(&b.seller_rid))
}

/// Deterministic integer score for a `(buyer, seller)` pair (`<= 0` means unprofitable).
#[inline]
pub(crate) const fn score_pair(buyer: &WareEntry, seller: &WareEntry) -> i64 {
    let spread = (buyer.price_tier as i64) - (seller.price_tier as i64);
    let penalty = if buyer.sector_id == seller.sector_id { 0 } else { CROSS_SECTOR_PENALTY };
    spread * SCORE_SCALE - penalty
}

/// Sort `entries` by ascending `station_rid` using in-place heapsort (zero allocation, `O(N log N)`).
fn sort_entries_by_rid(entries: &mut [WareEntry]) {
    let n = entries.len();
    if n < 2 {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_entries(entries, start, n);
    }
    for end in (1..n).rev() {
        entries.swap(0, end);
        sift_down_entries(entries, 0, end);
    }
}

/// Restore max-heap property by `station_rid` on `entries[0..end]`.
fn sift_down_entries(entries: &mut [WareEntry], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if entries[largest].station_rid < entries[left].station_rid {
            largest = left;
        }
        let right = left + 1;
        if right < end && entries[largest].station_rid < entries[right].station_rid {
            largest = right;
        }
        if largest == root {
            break;
        }
        entries.swap(root, largest);
        root = largest;
    }
}

/// Sort `candidates` into canonical order using in-place heapsort (zero allocation).
fn sort_candidates(candidates: &mut [Candidate]) {
    let n = candidates.len();
    if n < 2 {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_candidates(candidates, start, n);
    }
    for end in (1..n).rev() {
        candidates.swap(0, end);
        sift_down_candidates(candidates, 0, end);
    }
}

/// Restore max-heap property by `cmp_candidate_canonical` on `candidates[0..end]`.
fn sift_down_candidates(candidates: &mut [Candidate], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_candidate_canonical(&candidates[largest], &candidates[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_candidate_canonical(&candidates[largest], &candidates[right]) == Ordering::Less
        {
            largest = right;
        }
        if largest == root {
            break;
        }
        candidates.swap(root, largest);
        root = largest;
    }
}

/// Sort `matches` into canonical `(ware_id ASC, score DESC, buyer_rid ASC, seller_rid ASC)` order in place.
pub(crate) fn sort_matches_canonical(matches: &mut [TradeMatch]) {
    let n = matches.len();
    if n < 2 {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_matches(matches, start, n);
    }
    for end in (1..n).rev() {
        matches.swap(0, end);
        sift_down_matches(matches, 0, end);
    }
}

/// Restore max-heap property by `cmp_trade_canonical` on `matches[0..end]`.
fn sift_down_matches(matches: &mut [TradeMatch], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_trade_canonical(&matches[largest], &matches[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_trade_canonical(&matches[largest], &matches[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        matches.swap(root, largest);
        root = largest;
    }
}

/// Match all profitable buyer/seller pairs for a single `ware_id` in canonical deterministic order.
pub(crate) fn match_single_ware<const CAP: usize, const HASH_CAP: usize, const WARES: usize>(
    ledger: &WareLedger<CAP, HASH_CAP, WARES>,
    ware_id: u32,
    out: &mut [TradeMatch],
) -> usize {
    let mut entries = [WareEntry::EMPTY; MAX_ENTRIES_PER_WARE];
    let n = ledger.collect_ware(ware_id, &mut entries);
    if n < 2 {
        return 0;
    }
    sort_entries_by_rid(&mut entries[..n]);

    let mut rem_buy = [0u32; MAX_ENTRIES_PER_WARE];
    let mut rem_sell = [0u32; MAX_ENTRIES_PER_WARE];
    for i in 0..n {
        rem_buy[i] = entries[i].available_buy();
        rem_sell[i] = entries[i].available_sell();
    }

    let mut candidates = [Candidate::EMPTY; MAX_CANDIDATES_PER_WARE];
    let mut cand_len = 0usize;
    for b in 0..n {
        if rem_buy[b] == 0 {
            continue;
        }
        for s in 0..n {
            if b == s || rem_sell[s] == 0 {
                continue;
            }
            let score = score_pair(&entries[b], &entries[s]);
            if score <= 0 {
                continue;
            }
            if cand_len < MAX_CANDIDATES_PER_WARE {
                candidates[cand_len] = Candidate {
                    buyer_idx: b as u16,
                    seller_idx: s as u16,
                    ware_id,
                    buyer_rid: entries[b].station_rid,
                    seller_rid: entries[s].station_rid,
                    score,
                };
                cand_len += 1;
            }
        }
    }

    sort_candidates(&mut candidates[..cand_len]);

    let mut written = 0usize;
    for cand in candidates.iter().take(cand_len) {
        if written >= out.len() {
            break;
        }
        let b = cand.buyer_idx as usize;
        let s = cand.seller_idx as usize;
        let vol = rem_buy[b].min(rem_sell[s]);
        if vol == 0 {
            continue;
        }
        rem_buy[b] -= vol;
        rem_sell[s] -= vol;
        out[written] = TradeMatch {
            ware_id,
            buyer_rid: entries[b].station_rid,
            seller_rid: entries[s].station_rid,
            buyer_sector: entries[b].sector_id,
            seller_sector: entries[s].sector_id,
            volume: vol,
            score: cand.score,
        };
        written += 1;
    }

    written
}

/// Run worker `worker_idx`'s disjoint ware partition (`ware_index % worker_count == worker_idx`).
pub(crate) fn match_worker_partition<const CAP: usize, const HASH_CAP: usize, const WARES: usize>(
    ledger: &WareLedger<CAP, HASH_CAP, WARES>,
    active_wares: &[u32],
    worker_idx: usize,
    worker_count: usize,
    out: &mut [TradeMatch],
) -> usize {
    let workers = worker_count.max(1);
    let mut written = 0usize;
    for (pos, &ware_id) in active_wares.iter().enumerate() {
        if pos % workers != worker_idx {
            continue;
        }
        if written >= out.len() {
            break;
        }
        let added = match_single_ware(ledger, ware_id, &mut out[written..]);
        written += added;
    }
    written
}

/// Execute deterministic `worker_count`-partitioned matching (`1/2/4/8`) and merge in canonical order.
/// Guarantees bit-identical match streams across all worker counts.
pub(crate) fn match_all_sharded<const CAP: usize, const HASH_CAP: usize, const WARES: usize>(
    ledger: &WareLedger<CAP, HASH_CAP, WARES>,
    worker_count: usize,
    out: &mut [TradeMatch],
) -> usize {
    let mut active_wares = [0u32; WARES];
    let ware_n = ledger.collect_active_wares(&mut active_wares);
    if ware_n == 0 || out.is_empty() {
        return 0;
    }
    let workers = worker_count.clamp(1, 8);
    let mut total = 0usize;
    for w in 0..workers {
        if total >= out.len() {
            break;
        }
        let added = match_worker_partition(ledger, &active_wares[..ware_n], w, workers, &mut out[total..]);
        total += added;
    }
    sort_matches_canonical(&mut out[..total]);
    total
}

/// Commit canonical sorted `matches` back into `ledger` by updating buyer/seller reservations in O(1) each.
pub(crate) fn commit_matches<const CAP: usize, const HASH_CAP: usize, const WARES: usize>(
    ledger: &mut WareLedger<CAP, HASH_CAP, WARES>,
    matches: &[TradeMatch],
) -> u32 {
    let mut committed = 0u32;
    for m in matches {
        let vol = i64::from(m.volume);
        let ok_b = ledger.apply_transfer(m.buyer_rid, m.ware_id, 0, vol, 0);
        let ok_s = ledger.apply_transfer(m.seller_rid, m.ware_id, 0, 0, vol);
        if ok_b && ok_s {
            committed = committed.saturating_add(1);
        }
    }
    committed
}

/// Compare two canonical trade match streams (`mode=1` shadow verify), returning exact mismatch count.
pub(crate) fn verify_matches(expected: &[TradeMatch], actual: &[TradeMatch]) -> u32 {
    let common = expected.len().min(actual.len());
    let mut mismatches = expected.len().abs_diff(actual.len());
    for i in 0..common {
        if expected[i] != actual[i] {
            mismatches = mismatches.saturating_add(1);
        }
    }
    mismatches.min(u32::MAX as usize) as u32
}
