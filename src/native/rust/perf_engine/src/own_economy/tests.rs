//! Unit tests for `perf/own_economy`: switch parsing, O(1) incremental ware ledger updates,
//! canonical trade ordering, and bit-exact worker-count invariance across `1/2/4/8` workers.

use core::cmp::Ordering;

use super::ledger::{MAX_PRICE_TIER, MID_PRICE_TIER, WareEntry, WareLedger, compute_price_tier};
use super::matcher::{TradeMatch, cmp_trade_canonical, commit_matches, match_all_sharded, verify_matches};
use super::{MODE_OFF, MODE_REPLACE, MODE_VERIFY, parse_mode};

/// Verify `X4MP_OWN_ECONOMY` switch parses `0|1|2` and fails closed to `0` on unset or invalid values.
#[test]
fn switch_parses_default_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'9'), MODE_OFF);
    assert_eq!(parse_mode(2, b'1'), MODE_OFF);
}

/// Verify O(1) upsert, dock/transfer deltas, price-tier recomputation, and removal with slot recycling.
#[test]
fn ledger_o1_upsert_transfer_and_remove() {
    let mut ledger = WareLedger::<64, 128, 16>::new();

    // Empty stock => peak scarcity price tier (1000); full stock => lowest price tier (0).
    assert_eq!(compute_price_tier(0, 1000, 0, 0), MAX_PRICE_TIER);
    assert_eq!(compute_price_tier(1000, 1000, 0, 0), 0);
    assert_eq!(compute_price_tier(0, 0, 0, 0), MID_PRICE_TIER);

    assert!(ledger.upsert(101, 1, 7, 200, 1000, 0, 0).is_some());
    assert!(ledger.upsert(102, 1, 7, 900, 1000, 0, 50).is_some());
    assert!(ledger.upsert(103, 2, 11, 500, 1000, 0, 0).is_some());
    assert_eq!(ledger.len(), 3);

    let e1 = ledger.get(101, 7).expect("station 101 present");
    assert_eq!(e1.price_tier, 800);
    assert_eq!(e1.available_buy(), 800);
    assert_eq!(e1.available_sell(), 200);

    // Dock delivery adds 300 stock and releases 100 buy reservation -> stock=500, tier=500.
    assert!(ledger.apply_transfer(101, 7, 300, -100, 0));
    let e1_after = ledger.get(101, 7).expect("still present");
    assert_eq!(e1_after.stock, 500);
    assert_eq!(e1_after.reserved_buy, 0);
    assert_eq!(e1_after.price_tier, 500);

    // Per-ware collection touches only ware 7 (2 entries), not ware 11.
    let mut ware7 = [WareEntry::EMPTY; 8];
    assert_eq!(ledger.collect_ware(7, &mut ware7), 2);

    // Remove and re-insert recycles the pool slot cleanly without breaking hash probe chains.
    assert!(ledger.remove(102, 7));
    assert_eq!(ledger.len(), 2);
    assert!(ledger.get(102, 7).is_none());
    assert!(ledger.get(101, 7).is_some());
    assert!(ledger.upsert(104, 1, 7, 100, 1000, 0, 0).is_some());
    assert_eq!(ledger.len(), 3);
}

/// Populate a multi-sector, multi-ware galaxy economy fixture in scrambled insertion order.
fn populate_galaxy_ledger(reverse_insert: bool) -> WareLedger<256, 512, 32> {
    let mut ledger = WareLedger::<256, 512, 32>::new();
    let total = 160usize;
    for k in 0..total {
        let i = if reverse_insert { total - 1 - k } else { k };
        let ware_id = (i % 16) as u32 + 1;
        let station_rid = 5000 + (i as u64) * 13;
        let sector_id = (i % 5) as u32;
        let capacity = 1000u32;
        let is_seller = (i / 16) % 2 == 0;
        let stock = if is_seller { 850 + ((i % 3) as u32) * 40 } else { 50 + ((i % 4) as u32) * 30 };
        let res_buy = if is_seller { 0 } else { 20 };
        let res_sell = if is_seller { 30 } else { 0 };
        assert!(ledger.upsert(station_rid, sector_id, ware_id, stock, capacity, res_buy, res_sell).is_some());
    }
    ledger
}

/// Verify matcher output and post-commit ledger state are bit-identical across `1/2/4/8` workers and insert orders.
#[test]
fn parallel_ware_matching_bit_identical_across_1_2_4_8_workers() {
    let mut base_ledger = populate_galaxy_ledger(false);
    let mut base_matches = [TradeMatch::EMPTY; 256];
    let base_n = match_all_sharded(&base_ledger, 1, &mut base_matches);
    assert!(base_n >= 32, "expected substantial trade activity, got {base_n}");

    // Verify strict canonical sort order: `(ware_id ASC, score DESC, buyer_rid ASC, seller_rid ASC)`.
    for w in base_matches[..base_n].windows(2) {
        assert_ne!(
            cmp_trade_canonical(&w[0], &w[1]),
            Ordering::Greater,
            "canonical order violated: {:?} > {:?}",
            w[0],
            w[1]
        );
    }

    let base_committed = commit_matches(&mut base_ledger, &base_matches[..base_n]);
    assert_eq!(base_committed as usize, base_n);

    for (workers, reverse) in [(2usize, false), (4, false), (8, false), (4, true), (8, true)] {
        let mut ledger = populate_galaxy_ledger(reverse);
        let mut matches = [TradeMatch::EMPTY; 256];
        let n = match_all_sharded(&ledger, workers, &mut matches);
        assert_eq!(n, base_n, "match count diverged for workers={workers} reverse={reverse}");
        assert_eq!(
            verify_matches(&base_matches[..base_n], &matches[..n]),
            0,
            "match stream diverged for workers={workers} reverse={reverse}"
        );

        let committed = commit_matches(&mut ledger, &matches[..n]);
        assert_eq!(committed, base_committed);

        // Post-commit reservations and price tiers must match entry-for-entry across all wares.
        for ware_id in 1..=16u32 {
            let mut a = [WareEntry::EMPTY; 32];
            let mut b = [WareEntry::EMPTY; 32];
            let na = base_ledger.collect_ware(ware_id, &mut a);
            let nb = ledger.collect_ware(ware_id, &mut b);
            assert_eq!(na, nb);
            for entry in a.iter().take(na) {
                let other = ledger.get(entry.station_rid, ware_id).expect("matching entry exists");
                assert_eq!(*entry, other, "post-commit state diverged on station {}", entry.station_rid);
            }
        }
    }
}

/// Verify canonical tie-breaking on identical scores uses `(buyer_rid ASC, seller_rid ASC)`.
#[test]
fn tie_breaking_canonical_by_buyer_then_seller_rid() {
    let mut ledger = WareLedger::<32, 64, 8>::new();
    // Two identical buyers (same sector, same stock) and two identical sellers (same sector, same stock).
    assert!(ledger.upsert(200, 1, 3, 100, 1000, 0, 0).is_some());
    assert!(ledger.upsert(100, 1, 3, 100, 1000, 0, 0).is_some());
    assert!(ledger.upsert(400, 1, 3, 900, 1000, 0, 0).is_some());
    assert!(ledger.upsert(300, 1, 3, 900, 1000, 0, 0).is_some());

    let mut out = [TradeMatch::EMPTY; 8];
    let n = match_all_sharded(&ledger, 4, &mut out);
    assert_eq!(n, 2);
    // Buyer 100 matches seller 300 first; buyer 200 matches seller 400 second.
    assert_eq!(out[0].buyer_rid, 100);
    assert_eq!(out[0].seller_rid, 300);
    assert_eq!(out[1].buyer_rid, 200);
    assert_eq!(out[1].seller_rid, 400);
}

/// Verify static runtime `STATE` lifecycle: `upsert_ware`, `run_match_pass`, `fields`, and `restore`.
#[test]
fn runtime_state_and_status_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_REPLACE);
        assert_eq!(super::mode(), MODE_REPLACE);
        assert!(super::upsert_ware(10, 1, 5, 50, 1000, 0, 0).is_some());
        assert!(super::upsert_ware(20, 1, 5, 950, 1000, 0, 0).is_some());
        let mut matches = [TradeMatch::EMPTY; 4];
        assert_eq!(super::run_match_pass(4, true, &mut matches), 1);

        let mut buf = [0u8; 256];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii row");
        assert!(text.contains("oecon_mode=2"), "row={text}");
        assert!(text.contains("oecon_entries=2"), "row={text}");
        assert!(super::restore());
        assert_eq!(super::mode(), MODE_OFF);
    });
}
