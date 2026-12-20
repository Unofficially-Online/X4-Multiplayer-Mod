//! Unit tests for `perf/search_index`: canonical spatial radius queries, safe-position clearance,
//! and trade posting-list ranking with deterministic tie-breaking.
use super::live_hooks::{
    GlobalPathQuery, GravidarCountQuery, HookAnswer, LiveSearchHub, PathHop, SafePosQuery, SectorEdge,
    SectorGraph, TradeOfferQuery, safe_pos_matches,
};
use super::spatial::{DEFAULT_CELL_SIZE, SpatialEntity, SpatialIndex};
use super::trade::{TradeIndex, TradeOffer, is_better_offer};
use super::{parse_mode, verify_spatial, verify_trade};

/// Deterministic xorshift64* PRNG for repeatable test datasets without external crates.
fn next_u64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

/// Map a deterministic random `u64` into `[lo, hi]`.
fn rand_f64(state: &mut u64, lo: f64, hi: f64) -> f64 {
    let unit = (next_u64(state) >> 11) as f64 / ((1u64 << 53) as f64);
    lo + unit * (hi - lo)
}

/// Brute-force O(N) radius scan sorted in ascending `rid` order for oracle comparison.
fn brute_force_radius(
    entities: &[SpatialEntity],
    sector_id: u32,
    center: [f64; 3],
    radius: f64,
    mask: u32,
    out: &mut [u64],
) -> (usize, u32) {
    let r2 = radius * radius;
    let mut all = [0u64; 256];
    let mut count = 0usize;
    for e in entities {
        if e.sector_id != sector_id || (mask != 0 && (e.mask & mask) == 0) {
            continue;
        }
        let dx = e.pos[0] - center[0];
        let dy = e.pos[1] - center[1];
        let dz = e.pos[2] - center[2];
        if dx * dx + dy * dy + dz * dz <= r2 {
            all[count] = e.rid;
            count += 1;
        }
    }
    all[..count].sort_unstable();
    let copy_n = count.min(out.len());
    out[..copy_n].copy_from_slice(&all[..copy_n]);
    (copy_n, count as u32)
}

/// Spatial radius queries and contact counts match brute force 100% canonically across 200 entities.
#[test]
fn spatial_radius_matches_brute_force_canonically() {
    let index = SpatialIndex::<256, 64>::new(DEFAULT_CELL_SIZE);
    let mut rng = 0x71a2_b3c4_d5e6_f708u64;
    let mut entities = [SpatialEntity::EMPTY; 200];

    for (i, slot) in entities.iter_mut().enumerate() {
        // Scramble RIDs non-monotonically so canonical ascending sort is genuinely exercised.
        let rid = ((i as u64).wrapping_mul(131) ^ 0x55aa) + 10;
        let sector_id = (i as u32 % 4) + 1;
        let mask = 1u32 << (i as u32 % 4);
        *slot = SpatialEntity {
            rid,
            sector_id,
            mask,
            pos: [
                rand_f64(&mut rng, -20_000.0, 20_000.0),
                rand_f64(&mut rng, -5_000.0, 5_000.0),
                rand_f64(&mut rng, -20_000.0, 20_000.0),
            ],
            radius: rand_f64(&mut rng, 10.0, 300.0),
        };
    }

    assert_eq!(index.rebuild_write_bank(&entities), 200);
    assert_eq!(index.read_count(), 0);
    assert_eq!(index.flip(), 1);
    assert_eq!(index.read_count(), 200);

    for q in 0..50u32 {
        let sector_id = (q % 4) + 1;
        let center = [
            rand_f64(&mut rng, -18_000.0, 18_000.0),
            rand_f64(&mut rng, -4_000.0, 4_000.0),
            rand_f64(&mut rng, -18_000.0, 18_000.0),
        ];
        let radius = rand_f64(&mut rng, 500.0, 14_000.0);
        let mask = if q % 3 == 0 { 0 } else { 1u32 << (q % 4) };

        let mut got = [0u64; 256];
        let mut expected = [0u64; 256];
        let got_n = index.find_in_radius(sector_id, center, radius, mask, &mut got);
        let (exp_n, exp_count) =
            brute_force_radius(&entities, sector_id, center, radius, mask, &mut expected);
        assert_eq!(got_n, exp_n);
        assert!(verify_spatial(&expected[..exp_n], &got[..got_n]));
        assert_eq!(index.count_contacts(sector_id, center, radius, mask), exp_count);

        // Also verify canonical truncation when the output buffer is smaller than the match count.
        let mut got_small = [0u64; 4];
        let mut exp_small = [0u64; 4];
        let got_sn = index.find_in_radius(sector_id, center, radius, mask, &mut got_small);
        let (exp_sn, _) = brute_force_radius(&entities, sector_id, center, radius, mask, &mut exp_small);
        assert_eq!(got_sn, exp_sn);
        assert_eq!(&got_small[..got_sn], &exp_small[..exp_sn]);
    }
}

/// `find_safe_pos` moves clear of overlapping obstacles deterministically and preserves clear origins.
#[test]
fn safe_pos_respects_clearance() {
    let index = SpatialIndex::<64, 64>::new(2048.0);
    let origin = [1000.0, 0.0, 1000.0];
    let obstacles = [
        SpatialEntity { rid: 1, sector_id: 1, mask: 1, pos: [1000.0, 0.0, 1000.0], radius: 300.0 },
        SpatialEntity { rid: 2, sector_id: 1, mask: 1, pos: [1450.0, 0.0, 1000.0], radius: 220.0 },
        SpatialEntity { rid: 3, sector_id: 1, mask: 1, pos: [550.0, 0.0, 1000.0], radius: 220.0 },
        SpatialEntity { rid: 4, sector_id: 1, mask: 1, pos: [1000.0, 0.0, 1450.0], radius: 220.0 },
        SpatialEntity { rid: 5, sector_id: 2, mask: 1, pos: [1000.0, 0.0, 1000.0], radius: 500.0 },
    ];
    assert_eq!(index.rebuild_write_bank(&obstacles), obstacles.len());
    index.flip();

    let clearance = 250.0;
    let max_radius = 4000.0;
    let safe1 = index.find_safe_pos(1, origin, clearance, max_radius);
    let safe2 = index.find_safe_pos(1, origin, clearance, max_radius);
    assert_eq!(safe1, safe2);
    assert_ne!(safe1, origin);

    let move_dx = safe1[0] - origin[0];
    let move_dy = safe1[1] - origin[1];
    let move_dz = safe1[2] - origin[2];
    assert!(move_dx * move_dx + move_dy * move_dy + move_dz * move_dz <= max_radius * max_radius + 1e-6);

    for obs in &obstacles {
        if obs.sector_id != 1 {
            continue;
        }
        let dx = safe1[0] - obs.pos[0];
        let dy = safe1[1] - obs.pos[1];
        let dz = safe1[2] - obs.pos[2];
        let min_sep = clearance + obs.radius;
        assert!(dx * dx + dy * dy + dz * dz >= min_sep * min_sep - 1e-6);
    }

    // Sector 3 has no obstacles, so origin is returned untouched.
    assert_eq!(index.find_safe_pos(3, origin, clearance, max_radius), origin);
}

/// Trade posting lists match brute-force canonical sorting identically across both sides and ties.
#[test]
fn trade_index_matches_brute_force_with_tie_breaks() {
    let index = TradeIndex::<256, 16>::new();
    let mut rng = 0x1234_5678_9abc_def1u64;
    let mut offers = [TradeOffer::EMPTY; 200];

    for (i, slot) in offers.iter_mut().enumerate() {
        // Deliberately narrow price band (8 distinct prices) to force frequent equal-price tie breaks.
        let offer_rid = ((i as u64).wrapping_mul(97) ^ 0x3c3c) + 1;
        let ware_id = (i % 16) as u16;
        let is_buy = ((next_u64(&mut rng) >> 8) & 1) as u8;
        let price_credits = 100 + ((next_u64(&mut rng) % 8) as u32) * 25;
        let amount = 10 + (next_u64(&mut rng) % 500) as u32;
        *slot = TradeOffer {
            offer_rid,
            station_rid: 5000 + (i as u64 % 32),
            sector_id: (i as u32 % 6) + 1,
            ware_id,
            is_buy,
            amount,
            price_credits,
        };
    }

    assert_eq!(index.rebuild_write_bank(&offers), 200);
    assert_eq!(index.flip(), 1);
    assert_eq!(index.read_count(), 200);

    for ware_id in 0..16u16 {
        for is_buy in [0u8, 1u8] {
            for min_amount in [0u32, 150u32] {
                let buy = is_buy != 0;
                let mut oracle = [TradeOffer::EMPTY; 200];
                let mut oracle_n = 0usize;
                for &offer in &offers {
                    if offer.ware_id == ware_id && offer.is_buy == is_buy && offer.amount >= min_amount {
                        oracle[oracle_n] = offer;
                        oracle_n += 1;
                    }
                }
                oracle[..oracle_n].sort_unstable_by(|a, b| {
                    if is_better_offer(a, b, buy) {
                        core::cmp::Ordering::Less
                    } else if is_better_offer(b, a, buy) {
                        core::cmp::Ordering::Greater
                    } else {
                        core::cmp::Ordering::Equal
                    }
                });

                for max_results in [3usize, 8usize, 32usize] {
                    let mut got = [TradeOffer::EMPTY; 32];
                    let got_n = index.find_best_offers(ware_id, is_buy, min_amount, max_results, &mut got);
                    let exp_n = oracle_n.min(max_results);
                    assert_eq!(got_n, exp_n);
                    assert!(verify_trade(&oracle[..exp_n], &got[..got_n]));
                }
            }
        }
    }

    assert_eq!(parse_mode(0, 0), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'9'), 0);
}

/// Brute-force O(V*E) Bellman-Ford reference shortest path breaking ties by `(cost, hops, first_hop_sector_id)`.
fn brute_force_global_path_hop(edges: &[SectorEdge], from_sector: u32, to_sector: u32) -> Option<PathHop> {
    if from_sector == to_sector {
        return Some(PathHop { next_sector: from_sector, total_cost: 0, hops: 0 });
    }
    let mut nodes = [0u32; 64];
    let mut n = 0usize;
    for e in edges {
        for sec in [e.from_sector, e.to_sector] {
            if !nodes[..n].contains(&sec) {
                nodes[n] = sec;
                n += 1;
            }
        }
    }
    nodes[..n].sort_unstable();
    let src = nodes[..n].iter().position(|&s| s == from_sector)?;
    let dst = nodes[..n].iter().position(|&s| s == to_sector)?;

    let mut best = [(u32::MAX, u16::MAX, u32::MAX); 64];
    best[src] = (0, 0, from_sector);
    for _ in 0..n {
        let mut changed = false;
        for e in edges {
            let Some(u) = nodes[..n].iter().position(|&s| s == e.from_sector) else {
                continue;
            };
            let Some(v) = nodes[..n].iter().position(|&s| s == e.to_sector) else {
                continue;
            };
            if best[u].0 == u32::MAX {
                continue;
            }
            let cand_cost = best[u].0.saturating_add(e.cost.max(1));
            let cand_hops = best[u].1.saturating_add(1);
            let cand_first = if u == src { e.to_sector } else { best[u].2 };
            let cand = (cand_cost, cand_hops, cand_first);
            if cand < best[v] {
                best[v] = cand;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if best[dst].0 == u32::MAX {
        None
    } else {
        Some(PathHop { next_sector: best[dst].2, total_cost: best[dst].0, hops: best[dst].1 })
    }
}

/// Brute-force O(N) trade offer oracle matching `(ware_id, is_buy, min_amount, sector_filter)`.
fn brute_force_best_trade(offers: &[TradeOffer], req: TradeOfferQuery) -> Option<TradeOffer> {
    let buy = req.is_buy != 0;
    let mut best: Option<TradeOffer> = None;
    for &offer in offers {
        if offer.ware_id != req.ware_id || offer.is_buy != req.is_buy || offer.amount < req.min_amount {
            continue;
        }
        if let Some(sec) = req.sector_filter
            && offer.sector_id != sec
        {
            continue;
        }
        if match best {
            None => true,
            Some(ref cur) => is_better_offer(&offer, cur, buy),
        } {
            best = Some(offer);
        }
    }
    best
}

/// Brute-force clearance test over all entities in `sector_id`.
fn brute_force_is_clear(entities: &[SpatialEntity], sector_id: u32, pos: [f64; 3], clearance: f64) -> bool {
    for e in entities {
        if e.sector_id != sector_id {
            continue;
        }
        let dx = pos[0] - e.pos[0];
        let dy = pos[1] - e.pos[1];
        let dz = pos[2] - e.pos[2];
        let needed = clearance + e.radius.max(0.0);
        if dx * dx + dy * dy + dz * dz < needed * needed - 1e-6 {
            return false;
        }
    }
    true
}

/// `SectorGraph` shortest next-hop matches Bellman-Ford reference on weighted and tied diamond graphs.
#[test]
fn sector_graph_matches_brute_force_with_canonical_tie_break() {
    let graph = SectorGraph::<32, 64>::new();
    // Scrambled insertion order with equal-cost diamond paths: 10 -> {50, 20, 30} -> 90.
    let edges = [
        SectorEdge { from_sector: 10, to_sector: 50, cost: 2 },
        SectorEdge { from_sector: 50, to_sector: 90, cost: 2 },
        SectorEdge { from_sector: 10, to_sector: 30, cost: 2 },
        SectorEdge { from_sector: 30, to_sector: 90, cost: 2 },
        SectorEdge { from_sector: 10, to_sector: 20, cost: 2 },
        SectorEdge { from_sector: 20, to_sector: 90, cost: 2 },
        // Longer 3-hop path of same cost 4: 10 -> 15 -> 16 -> 90 must lose on hop count (3 > 2).
        SectorEdge { from_sector: 10, to_sector: 15, cost: 1 },
        SectorEdge { from_sector: 15, to_sector: 16, cost: 1 },
        SectorEdge { from_sector: 16, to_sector: 90, cost: 2 },
        // Reverse & cross links + isolated component 200 <-> 201.
        SectorEdge { from_sector: 90, to_sector: 30, cost: 1 },
        SectorEdge { from_sector: 30, to_sector: 10, cost: 3 },
        SectorEdge { from_sector: 200, to_sector: 201, cost: 1 },
        SectorEdge { from_sector: 201, to_sector: 200, cost: 1 },
    ];
    assert_eq!(graph.rebuild_write_bank(&edges), edges.len());
    assert_eq!(graph.flip(), 1);
    assert_eq!(graph.read_sector_count(), 9);
    assert_eq!(graph.read_edge_count(), edges.len());

    // Canonical tie-break picks next_sector 20 over 30 and 50 (all cost 4, 2 hops).
    assert_eq!(graph.shortest_next_hop(10, 90), Some(PathHop { next_sector: 20, total_cost: 4, hops: 2 }));

    let sectors = [10, 15, 16, 20, 30, 50, 90, 200, 201, 999];
    for &src in &sectors {
        for &dst in &sectors {
            assert_eq!(
                graph.shortest_next_hop(src, dst),
                brute_force_global_path_hop(&edges, src, dst),
                "mismatch for path {src} -> {dst}"
            );
        }
    }
}

/// Unified `LiveSearchHub` verifies all 4 queries in mode 1 and serves directly without native calls in mode 2.
#[test]
fn live_hooks_verify_and_active_dispatch_all_four_queries() {
    let hub = LiveSearchHub::<128, 64, 128, 16, 32, 64>::new(2048.0);
    let entities = [
        SpatialEntity { rid: 11, sector_id: 1, mask: 0b01, pos: [100.0, 0.0, 100.0], radius: 200.0 },
        SpatialEntity { rid: 22, sector_id: 1, mask: 0b10, pos: [600.0, 0.0, 100.0], radius: 150.0 },
        SpatialEntity { rid: 33, sector_id: 1, mask: 0b11, pos: [1200.0, 0.0, 100.0], radius: 100.0 },
        SpatialEntity { rid: 44, sector_id: 2, mask: 0b11, pos: [100.0, 0.0, 100.0], radius: 100.0 },
    ];
    let offers = [
        TradeOffer {
            offer_rid: 50,
            station_rid: 1001,
            sector_id: 1,
            ware_id: 3,
            is_buy: 0,
            amount: 100,
            price_credits: 400,
        },
        TradeOffer {
            offer_rid: 20,
            station_rid: 1002,
            sector_id: 2,
            ware_id: 3,
            is_buy: 0,
            amount: 200,
            price_credits: 400,
        },
        TradeOffer {
            offer_rid: 80,
            station_rid: 1003,
            sector_id: 1,
            ware_id: 3,
            is_buy: 1,
            amount: 50,
            price_credits: 600,
        },
    ];
    let edges = [
        SectorEdge { from_sector: 1, to_sector: 4, cost: 1 },
        SectorEdge { from_sector: 4, to_sector: 7, cost: 1 },
        SectorEdge { from_sector: 1, to_sector: 2, cost: 1 },
        SectorEdge { from_sector: 2, to_sector: 7, cost: 1 },
    ];

    // Before publish, mode 2 must fail closed to PassThrough.
    let sp_req =
        SafePosQuery { sector_id: 1, origin: [100.0, 0.0, 100.0], clearance: 150.0, max_radius: 2000.0 };
    assert_eq!(hub.query_safe_pos(2, sp_req, || [0.0; 3]), HookAnswer::PassThrough);

    hub.spatial.rebuild_write_bank(&entities);
    hub.spatial.flip();
    hub.trade.rebuild_write_bank(&offers);
    hub.trade.flip();
    hub.graph.rebuild_write_bank(&edges);
    hub.graph.flip();

    // Mode 0 (off) passes through without invoking native closure.
    let mut native_called = false;
    let grav_req =
        GravidarCountQuery { sector_id: 1, center: [100.0, 0.0, 100.0], radius: 800.0, mask: 0b01 };
    assert_eq!(
        hub.query_gravidar_count(0, grav_req, || {
            native_called = true;
            0
        }),
        HookAnswer::PassThrough
    );
    assert!(!native_called);

    // Mode 1 (verify): all 4 queries match their brute-force reference implementations.
    let expected_sp =
        hub.spatial.find_safe_pos(sp_req.sector_id, sp_req.origin, sp_req.clearance, sp_req.max_radius);
    assert!(brute_force_is_clear(&entities, sp_req.sector_id, expected_sp, sp_req.clearance));
    assert!(safe_pos_matches(expected_sp, expected_sp));
    assert_eq!(
        hub.query_safe_pos(1, sp_req, || expected_sp),
        HookAnswer::Verified { indexed: expected_sp, matched: true }
    );

    let mut dummy_rids = [0u64; 16];
    let (_, expected_grav) = brute_force_radius(
        &entities,
        grav_req.sector_id,
        grav_req.center,
        grav_req.radius,
        grav_req.mask,
        &mut dummy_rids,
    );
    assert_eq!(
        hub.query_gravidar_count(1, grav_req, || expected_grav),
        HookAnswer::Verified { indexed: expected_grav, matched: true }
    );

    let tr_req = TradeOfferQuery { ware_id: 3, is_buy: 0, min_amount: 50, sector_filter: None };
    let expected_tr = brute_force_best_trade(&offers, tr_req);
    assert_eq!(expected_tr.map(|o| o.offer_rid), Some(20));
    assert_eq!(
        hub.query_trade_offer(1, tr_req, || expected_tr),
        HookAnswer::Verified { indexed: expected_tr, matched: true }
    );

    let tr_sec_req = TradeOfferQuery { ware_id: 3, is_buy: 0, min_amount: 50, sector_filter: Some(1) };
    let expected_tr_sec = brute_force_best_trade(&offers, tr_sec_req);
    assert_eq!(expected_tr_sec.map(|o| o.offer_rid), Some(50));
    assert_eq!(
        hub.query_trade_offer(1, tr_sec_req, || expected_tr_sec),
        HookAnswer::Verified { indexed: expected_tr_sec, matched: true }
    );

    let path_req = GlobalPathQuery { from_sector: 1, to_sector: 7 };
    let expected_path = brute_force_global_path_hop(&edges, 1, 7);
    assert_eq!(expected_path, Some(PathHop { next_sector: 2, total_cost: 2, hops: 2 }));
    assert_eq!(
        hub.query_global_path_hop(1, path_req, || expected_path),
        HookAnswer::Verified { indexed: expected_path, matched: true }
    );

    let snap_v = hub.stats.snapshot();
    assert_eq!(snap_v.v_checked, 5);
    assert_eq!(snap_v.v_diffs, 0);

    // Mode 2 (active): serves all 4 queries directly in O(1)/O(k) without calling native_fn.
    let mut native_calls = 0u32;
    assert_eq!(
        hub.query_safe_pos(2, sp_req, || {
            native_calls += 1;
            [0.0; 3]
        }),
        HookAnswer::Active(expected_sp)
    );
    assert_eq!(
        hub.query_gravidar_count(2, grav_req, || {
            native_calls += 1;
            999
        }),
        HookAnswer::Active(expected_grav)
    );
    assert_eq!(
        hub.query_trade_offer(2, tr_req, || {
            native_calls += 1;
            None
        }),
        HookAnswer::Active(expected_tr)
    );
    assert_eq!(
        hub.query_global_path_hop(2, path_req, || {
            native_calls += 1;
            None
        }),
        HookAnswer::Active(expected_path)
    );
    assert_eq!(native_calls, 0);

    let snap_a = hub.stats.snapshot();
    assert_eq!(snap_a.active_hits, 4);

    // Verify mismatch increments si_v_diffs and fails active mode closed to PassThrough.
    assert_eq!(
        hub.query_gravidar_count(1, grav_req, || expected_grav + 1),
        HookAnswer::Verified { indexed: expected_grav, matched: false }
    );
    assert_eq!(hub.stats.snapshot().v_diffs, 1);
    assert_eq!(hub.query_gravidar_count(2, grav_req, || expected_grav), HookAnswer::PassThrough);
}
