//! Pure `core` unit tests for `perf/affinity_pages` (topologies, process-mask fail-closed, 2 MB large pages).

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use super::large_pages::{LARGE_PAGE_BYTES, LargePageBudget, RegionRequest, SMALL_PAGE_BYTES, align_up};
use super::topology::{CoreInfo, CpuTopology, MAX_LOGICAL_CPUS, TopologyKind};
use super::{
    init_from_host, left_alone, mode, mode_of, pin_bg_thread, pin_lane_with, pin_pres_thread, pin_sim_thread,
    pin_sim_worker_thread, pinned_bg_count, pinned_note, pinned_pres_count, pinned_sim_count,
    pinned_worker_count, pins_back, restore, sim_worker_core_count,
};

/// Build a 16-core / 32-thread dual-CCD AMD Ryzen 7950X topology (8 physical cores per CCD, 2 SMT threads/core).
fn make_ryzen_7950x() -> CpuTopology {
    let mut topo = CpuTopology::new();
    for phys in 0u8..16 {
        let l3 = if phys < 8 { 0 } else { 1 };
        for smt in 0u8..2 {
            assert!(topo.push(CoreInfo {
                logical_id: phys * 2 + smt,
                physical_core: phys,
                l3_group: l3,
                efficiency_class: 0,
            }));
        }
    }
    topo
}

/// Build an Intel 8P+8E hybrid topology (8 HT P-cores = logical 0..16, 8 E-cores = logical 16..24).
fn make_intel_8p8e() -> CpuTopology {
    let mut topo = CpuTopology::new();
    for p in 0u8..8 {
        for smt in 0u8..2 {
            assert!(topo.push(CoreInfo {
                logical_id: p * 2 + smt,
                physical_core: p,
                l3_group: 0,
                efficiency_class: 1,
            }));
        }
    }
    for e in 0u8..8 {
        assert!(topo.push(CoreInfo {
            logical_id: 16 + e,
            physical_core: 8 + e,
            l3_group: 0,
            efficiency_class: 0,
        }));
    }
    topo
}

/// Build a homogeneous 8-core / 16-thread single-CCD topology (e.g. 7800X3D).
fn make_homogeneous_8c() -> CpuTopology {
    let mut topo = CpuTopology::new();
    for phys in 0u8..8 {
        for smt in 0u8..2 {
            assert!(topo.push(CoreInfo {
                logical_id: phys * 2 + smt,
                physical_core: phys,
                l3_group: 0,
                efficiency_class: 0,
            }));
        }
    }
    topo
}

/// 16-core/32-thread dual-CCD 7950X keeps MoveWorker + sim on CCD 0, spares MoveWorker's SMT sibling, isolates UI on CCD 1.
#[test]
fn dual_ccd_7950x_isolates_sim_and_presentation() {
    let topo = make_ryzen_7950x();
    let full_mask: u64 = 0xffff_ffff;
    let ccd0_mask: u64 = 0x0000_ffff;
    let ccd1_mask: u64 = 0xffff_0000;

    assert_eq!(topo.classify(full_mask), TopologyKind::MultiCcd);
    let plan = topo.plan(full_mask);
    assert!(plan.is_assigned());
    assert!(plan.is_subset_of(full_mask));

    // MoveWorker is one single logical CPU on CCD 0.
    assert_eq!(plan.move_worker_mask.count_ones(), 1);
    assert_eq!(plan.move_worker_mask & !ccd0_mask, 0);

    // MoveWorker's SMT sibling is spared from sim workers (and all other roles).
    let move_id = plan.move_worker_mask.trailing_zeros() as u8;
    let move_sibling = topo.smt_siblings_of(move_id);
    assert_ne!(move_sibling, 0);
    assert_eq!(plan.sim_workers_mask & move_sibling, 0);
    assert_eq!(plan.sim_workers_mask & plan.move_worker_mask, 0);

    // Sim workers stay strictly inside CCD 0 (7 remaining physical cores).
    assert_eq!(plan.sim_workers_mask & !ccd0_mask, 0);
    assert_eq!(plan.sim_workers_mask.count_ones(), 7);

    // Presentation and background are isolated strictly on CCD 1, disjoint from CCD 0 and each other.
    assert_eq!(plan.presentation_mask & !ccd1_mask, 0);
    assert_eq!(plan.background_mask & !ccd1_mask, 0);
    assert_eq!(plan.presentation_mask & plan.background_mask, 0);
    assert_eq!(plan.presentation_mask.count_ones(), 4);
    assert_eq!(plan.background_mask.count_ones(), 4);
}

/// Intel 8P+8E (13700K) pins MoveWorker + sim to P-cores 0..6, Presentation to dedicated P-core 7 (both HT siblings),
/// and background housekeeping to E-cores — never pinning Presentation to an E-core.
#[test]
fn intel_8p8e_hybrid_pins_sim_to_p_cores_and_ui_to_e_cores() {
    let topo = make_intel_8p8e();
    let full_mask: u64 = (1u64 << 24) - 1;
    let p_mask: u64 = 0x00_ffff;
    let e_mask: u64 = 0xff_0000;

    assert_eq!(topo.classify(full_mask), TopologyKind::Hybrid);
    let plan = topo.plan(full_mask);
    assert!(plan.is_assigned());
    assert!(plan.is_subset_of(full_mask));

    // MoveWorker + 6 sim workers occupy 1 logical thread per physical P-core (P0..P6); core 0 included in sim_lane_mask.
    assert_eq!(plan.move_worker_mask, 1u64 << 0);
    assert_eq!(plan.sim_workers_mask & !p_mask, 0);
    assert_eq!(plan.sim_workers_mask & topo.smt_siblings_of(0), 0);
    assert_eq!(plan.sim_workers_mask.count_ones(), 6);
    assert_eq!(plan.sim_lane_mask(), 0x1555);
    assert_eq!(plan.sim_lane_mask() & e_mask, 0);

    // Presentation gets dedicated P-core 7 (both SMT siblings: CPUs 14 & 15), completely disjoint from sim and E-cores.
    assert_eq!(plan.presentation_mask, (1u64 << 14) | (1u64 << 15));
    assert_eq!(plan.presentation_mask & !p_mask, 0);
    assert_eq!(plan.presentation_mask & plan.sim_lane_mask(), 0);

    // Background housekeeping runs strictly on all 8 E-cores.
    assert_eq!(plan.background_mask, e_mask);
    assert_eq!(plan.presentation_mask & plan.background_mask, 0);

    // When process_mask removes all E-cores, hybrid degrades to homogeneous spare P-cores without leaking bits.
    let p_only = topo.plan(p_mask);
    assert_eq!(topo.classify(p_mask), TopologyKind::Homogeneous);
    assert!(p_only.is_assigned());
    assert!(p_only.is_subset_of(p_mask));
    assert_eq!(p_only.presentation_mask & p_only.move_worker_mask, 0);
    assert_eq!(p_only.presentation_mask & p_only.sim_workers_mask, 0);
    assert_eq!(p_only.presentation_mask, (1u64 << 14) | (1u64 << 15));
}

/// Homogeneous 8-core (5800X/9700X/7800X3D) keeps core 0 in sim_lane_mask and gives both SMT siblings of core 7 to Presentation.
#[test]
fn homogeneous_8c_dedicates_move_and_presentation_cores() {
    let topo = make_homogeneous_8c();
    let full_mask: u64 = 0xffff;
    assert_eq!(topo.classify(full_mask), TopologyKind::Homogeneous);

    let plan = topo.plan(full_mask);
    assert!(plan.is_assigned());
    assert!(plan.is_subset_of(full_mask));
    assert_eq!(plan.move_worker_mask, 1u64 << 0);
    assert_eq!(plan.sim_workers_mask & topo.smt_siblings_of(0), 0);
    assert_eq!(plan.sim_workers_mask.count_ones(), 6);
    assert_eq!(plan.sim_lane_mask(), 0x1555);
    assert_eq!(plan.presentation_mask, (1u64 << 14) | (1u64 << 15));
    assert_eq!(plan.presentation_mask & plan.sim_lane_mask(), 0);
    // Zero SMT overlap between Presentation and any simulation core.
    for bit_idx in 0..16u8 {
        if (plan.sim_lane_mask() & (1u64 << bit_idx)) != 0 {
            assert_eq!(plan.presentation_mask & topo.smt_siblings_of(bit_idx), 0);
        }
    }
    assert_eq!(plan.background_mask, 1u64 << 15);
}

/// A topology of `groups` L3 caches with `cores` cores each, two processors a core with `smt`.
fn make_groups(groups: u8, cores: u8, smt: bool) -> CpuTopology {
    let mut topo = CpuTopology::new();
    let threads = if smt { 2 } else { 1 };
    for core in 0..groups * cores {
        for thread in 0..threads {
            assert!(topo.push(CoreInfo {
                logical_id: core * threads + thread,
                physical_core: core,
                l3_group: core / cores,
                efficiency_class: 0,
            }));
        }
    }
    topo
}

/// A rented server that names a cache of its own for every processor (EPYC, 24 Dec 2026): its first cache is one
/// processor, and the plan for several caches put `MoveWorker` and every helper on it.
#[test]
fn hidden_caches_do_not_make_one_processor_the_simulation_lane() {
    // A game's 7 processors: as on one CCD of 7 cores, wherever they lie.
    for shift in [0u32, 7, 21, 57] {
        let topo = make_groups(64, 1, false);
        let mask = 0x7fu64 << shift;
        assert_eq!(topo.classify(mask), TopologyKind::Hidden);
        let plan = topo.plan(mask);
        assert!(plan.is_assigned() && plan.is_subset_of(mask));
        assert_eq!(plan.move_worker_mask, 1u64 << shift);
        assert_eq!(plan.sim_workers_mask, 0x3eu64 << shift);
        assert_eq!(plan.presentation_mask, 0x40u64 << shift);
    }
    // All 64: 46 for the simulation, 16 for background, 2 for the pictures, nothing twice.
    let plan = make_groups(64, 1, false).plan(u64::MAX);
    assert_eq!(plan.move_worker_mask, 1);
    assert_eq!(plan.sim_workers_mask, (1u64 << 46) - 2);
    assert_eq!(plan.background_mask, ((1u64 << 16) - 1) << 46);
    assert_eq!(plan.presentation_mask, 3u64 << 62);
    assert_eq!(plan.all_mask(), u64::MAX);
    // Two processors a core: still one core a cache; `MoveWorker`'s sibling stays free.
    let plan = make_groups(8, 1, true).plan(0xffff);
    assert_eq!(make_groups(8, 1, true).classify(0xffff), TopologyKind::Hidden);
    assert_eq!((plan.sim_lane_mask(), plan.presentation_mask), (0x1555, 0xc000));
    // Two processors, two caches: one for `MoveWorker`, one for all else, as before.
    let plan = make_groups(2, 1, false).plan(3);
    assert_eq!((plan.move_worker_mask, plan.sim_workers_mask, plan.presentation_mask), (1, 2, 2));
}

/// Real caches of eight cores: the plan is what it was, and more than 16 of them are told apart.
#[test]
fn caches_of_eight_cores_keep_their_plan() {
    for groups in [2u8, 4, 8] {
        let topo = make_groups(groups, 8, false);
        let mask = if groups == 8 { u64::MAX } else { (1u64 << (8 * u32::from(groups))) - 1 };
        assert_eq!(topo.classify(mask), TopologyKind::MultiCcd);
        let plan = topo.plan(mask);
        assert_eq!((plan.move_worker_mask, plan.sim_workers_mask), (1, 0xfe));
        assert_eq!(plan.presentation_mask, if groups == 2 { 0x0f00 } else { 0xff00 });
    }
    assert_eq!(super::MAX_L3_GROUPS, MAX_LOGICAL_CPUS);
}

/// Groups of three cores (Ryzen 5 1600 to 3600, Threadripper 1920X): one alone is too small for `MoveWorker` and its
/// helpers. Groups of four keep their plan.
#[test]
fn small_groups_are_joined_for_the_simulation() {
    // 2 x 3 cores, two processors a core: as on one CCD of 6 cores.
    let plan = make_groups(2, 3, true).plan(0xfff);
    assert_eq!(make_groups(2, 3, true).classify(0xfff), TopologyKind::MultiCcd);
    assert_eq!((plan.sim_lane_mask(), plan.presentation_mask), (0x155, 0xc00));
    // 4 x 3: two groups for the simulation, one for the pictures, one for background.
    let plan = make_groups(4, 3, false).plan(0xfff);
    assert_eq!((plan.move_worker_mask, plan.sim_workers_mask), (1, 0x3e));
    assert_eq!((plan.presentation_mask, plan.background_mask), (0x1c0, 0xe00));
    // 2 x 4 cores: the first group, as before.
    let plan = make_groups(2, 4, false).plan(0xff);
    assert_eq!((plan.move_worker_mask, plan.sim_workers_mask), (1, 0xe));
    assert_eq!((plan.presentation_mask, plan.background_mask), (0x30, 0xc0));
}

/// Restricted process mask (`0xff00`) and empty mask (`0`) fail closed without assigning any disallowed logical CPU.
#[test]
fn restricted_process_mask_fails_closed() {
    let restricted: u64 = 0xff00;
    for topo in [make_ryzen_7950x(), make_intel_8p8e(), make_homogeneous_8c()] {
        let plan = topo.plan(restricted);
        assert!(plan.is_assigned());
        assert!(plan.is_subset_of(restricted));
        assert_eq!(plan.all_mask() & !restricted, 0);
        assert_eq!(plan.move_worker_mask.count_ones(), 1);
        let move_id = plan.move_worker_mask.trailing_zeros() as u8;
        assert_eq!(plan.sim_workers_mask & topo.smt_siblings_of(move_id), 0);

        let empty = topo.plan(0);
        assert_eq!(empty.all_mask(), 0);
        assert!(!empty.is_assigned());
    }
}

/// 2 MB large-page rounding, budget exhaustion, privilege-unavailable fallback, and runtime downgrade accounting.
#[test]
fn large_page_rounding_and_fallback_accounting() {
    assert_eq!(align_up(0, LARGE_PAGE_BYTES), Some(0));
    assert_eq!(align_up(1, LARGE_PAGE_BYTES), Some(LARGE_PAGE_BYTES));
    assert_eq!(align_up(LARGE_PAGE_BYTES, LARGE_PAGE_BYTES), Some(LARGE_PAGE_BYTES));
    assert_eq!(align_up(LARGE_PAGE_BYTES + 1, LARGE_PAGE_BYTES), Some(2 * LARGE_PAGE_BYTES));
    assert_eq!(align_up(1, 0), None);
    assert_eq!(align_up(1, 3000), None);

    // Budget of 6 MB (3 large pages) with SeLockMemoryPrivilege available.
    let mut budget = LargePageBudget::new(true, 6 * 1024 * 1024);
    let a1 = budget.plan(RegionRequest {
        name: "sim_store",
        base_bytes: 3 * 1024 * 1024 + 128,
        prefer_large_pages: true,
    });
    assert!(a1.used_large_pages);
    assert_eq!(a1.rounded_bytes, 4 * 1024 * 1024);
    assert_eq!(a1.large_page_count, 2);

    // Second request fits the remaining 2 MB.
    let a2 =
        budget.plan(RegionRequest { name: "search_index", base_bytes: 512 * 1024, prefer_large_pages: true });
    assert!(a2.used_large_pages);
    assert_eq!(a2.rounded_bytes, LARGE_PAGE_BYTES);
    assert_eq!(a2.large_page_count, 1);
    assert_eq!(budget.remaining_large_bytes(), 0);

    // Third request exceeds remaining budget -> graceful 4 KB fallback.
    let a3 = budget.plan(RegionRequest { name: "extra_arena", base_bytes: 5000, prefer_large_pages: true });
    assert!(!a3.used_large_pages);
    assert_eq!(a3.large_page_count, 0);
    assert_eq!(a3.rounded_bytes, 2 * SMALL_PAGE_BYTES);
    assert_eq!(budget.lp_requested(), 3);
    assert_eq!(budget.lp_granted(), 2);
    assert_eq!(budget.lp_fallback(), 1);

    // Runtime VirtualAlloc failure downgrades a2 cleanly and refunds 2 MB to the budget.
    let downgraded = budget.record_runtime_fallback(a2);
    assert!(!downgraded.used_large_pages);
    assert_eq!(downgraded.large_page_count, 0);
    assert_eq!(downgraded.rounded_bytes, 512 * 1024);
    assert_eq!(budget.remaining_large_bytes(), LARGE_PAGE_BYTES);
    assert_eq!(budget.lp_granted(), 1);
    assert_eq!(budget.lp_fallback(), 2);

    // Without SeLockMemoryPrivilege, every large-page request falls back immediately to 4 KB pages.
    let mut no_priv = LargePageBudget::new(false, 64 * 1024 * 1024);
    let f1 = no_priv.plan(RegionRequest { name: "sim_store", base_bytes: 100_000, prefer_large_pages: true });
    assert!(!f1.used_large_pages);
    assert_eq!(f1.large_page_count, 0);
    assert_eq!(f1.rounded_bytes, 102_400);
    assert_eq!(no_priv.lp_requested(), 1);
    assert_eq!(no_priv.lp_granted(), 0);
    assert_eq!(no_priv.lp_fallback(), 1);
}

/// Switch parser defaults to 0 (off on stable), accepts `0..=2`, rejects malformed strings, and restore succeeds.
#[test]
fn switch_parsing_and_restore() {
    assert_eq!(mode_of(0, 0, 2, 0), 0);
    assert_eq!(mode_of(1, b'0', 2, 0), 0);
    assert_eq!(mode_of(1, b'1', 2, 0), 1);
    assert_eq!(mode_of(1, b'2', 2, 0), 2);
    assert_eq!(mode_of(1, b'3', 2, 0), 0);
    assert_eq!(mode_of(2, b'2', 2, 0), 0);
    assert!(restore());
}

/// Encode one synthetic `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` cache record (56 bytes).
fn encode_cache_record(relation: u32, level: u8, mask: u64, group: u16) -> [u8; 56] {
    let mut rec = [0u8; 56];
    rec[0..4].copy_from_slice(&relation.to_le_bytes());
    rec[4..8].copy_from_slice(&56u32.to_le_bytes());
    rec[8] = level;
    rec[40..48].copy_from_slice(&mask.to_le_bytes());
    rec[48..50].copy_from_slice(&group.to_le_bytes());
    rec
}

/// Host L3 cache parser filters RelationCache Level 3 group 0, deduplicates, and feeds `from_l3_masks`.
#[test]
fn host_l3_query_parsing_and_topology_building() {
    let mut buf = [0u8; 56 * 6];
    // Non-cache relation (RelationProcessorCore = 0): ignored.
    buf[0..56].copy_from_slice(&encode_cache_record(0, 3, 0x00ff, 0));
    // L2 cache (Level = 2): ignored.
    buf[56..112].copy_from_slice(&encode_cache_record(2, 2, 0x0003, 0));
    // CCD 0 L3 cache (group 0): kept.
    buf[112..168].copy_from_slice(&encode_cache_record(2, 3, 0x0000_ffff, 0));
    // Duplicate CCD 0 L3 cache: deduplicated.
    buf[168..224].copy_from_slice(&encode_cache_record(2, 3, 0x0000_ffff, 0));
    // Group 1 L3 cache: ignored (group 0 only).
    buf[224..280].copy_from_slice(&encode_cache_record(2, 3, 0x00ff_0000, 1));
    // CCD 1 L3 cache (group 0): kept.
    buf[280..336].copy_from_slice(&encode_cache_record(2, 3, 0xffff_0000, 0));

    let mut masks = [0u64; 8];
    let n = x4::thread::parse_l3_cache_masks(&buf, &mut masks);
    assert_eq!(n, 2);
    assert_eq!(masks[0], 0x0000_ffff);
    assert_eq!(masks[1], 0xffff_0000);

    // Truncated / empty buffers fail closed with 0 masks.
    assert_eq!(x4::thread::parse_l3_cache_masks(&[], &mut masks), 0);
    assert_eq!(x4::thread::parse_l3_cache_masks(&buf[..12], &mut masks), 0);

    // Dual-CCD host masks classify as MultiCcd and isolate sim vs presentation across CCDs.
    let topo = CpuTopology::from_l3_masks(32, &masks[..n]);
    assert_eq!(topo.classify(0xffff_ffff), TopologyKind::MultiCcd);
    let plan = topo.plan(0xffff_ffff);
    assert!(plan.is_assigned());
    assert_eq!(plan.move_worker_mask & !0x0000_ffff, 0);
    assert_eq!(plan.sim_workers_mask & !0x0000_ffff, 0);
    assert_eq!(plan.presentation_mask & !0xffff_0000, 0);
    assert_eq!(plan.sim_workers_mask & plan.presentation_mask, 0);

    // Empty L3 fallback builds a homogeneous topology cleanly.
    let fallback = CpuTopology::from_l3_masks(8, &[]);
    assert_eq!(fallback.classify(0xff), TopologyKind::Homogeneous);
    let fb_plan = fallback.plan(0xff);
    assert!(fb_plan.is_assigned());
    assert_eq!(fb_plan.sim_workers_mask & fb_plan.presentation_mask, 0);
}

/// The kind nobody has timed and the one that is faster without the pins are left alone, and only while nobody set the switch.
#[test]
fn a_pc_with_unlike_cores_or_one_cache_is_left_alone_unless_the_switch_is_set() {
    for kind in [TopologyKind::Hybrid, TopologyKind::Homogeneous] {
        assert!(left_alone(kind, true) && !left_alone(kind, false));
    }
    for kind in [TopologyKind::MultiCcd, TopologyKind::Hidden] {
        assert!(!left_alone(kind, true) && !left_alone(kind, false));
    }
}

/// `X4MP_CORE_ISOLATION` defaults ON (`2`) on experimental, pins cleanly inside `GetProcessAffinityMask`, and fails closed when mode=0.
#[test]
fn pin_threads_off_by_default_and_bounded_to_process_mask() {
    let plan = init_from_host();
    let proc_mask = x4::os::process_affinity_mask(x4::os::current_process()).map(|(p, _)| p as u64);
    if x4::thread::logical_processor_count() > 0 && mode() != 0 {
        assert!(plan.is_assigned());
        if let Some(mask) = proc_mask {
            assert!(plan.is_subset_of(mask));
            assert_eq!(plan.all_mask() & !mask, 0);
        }
        assert!(sim_worker_core_count() >= 1);
    }
    // Zero affinity mask must always fail closed.
    assert!(!x4::thread::set_current_thread_affinity(0));

    // Experimental default (`X4MP_CORE_ISOLATION=2`) pins all 4 lanes cleanly when logical CPUs exist.
    if x4::thread::logical_processor_count() > 0 && mode() != 0 {
        assert!(pin_sim_thread());
        assert!(pin_sim_worker_thread());
        assert!(pin_pres_thread());
        assert!(pin_bg_thread());
        assert!(pinned_sim_count() >= 1);
        assert!(pinned_worker_count() >= 1);
        assert!(pinned_pres_count() >= 1);
        assert!(pinned_bg_count() >= 1);
        // Restore test thread affinity back to full process mask so sibling test threads are unaffected.
        if let Some(mask) = proc_mask {
            let _ = x4::thread::set_current_thread_affinity(mask);
        }
    }

    // Verify lane-pinning helper gates on mode >= 1 and nonzero mask, updating counters only on success.
    let counter = AtomicU64::new(0);
    assert!(!pin_lane_with(0, 0xff, &counter, |_| true));
    assert!(!pin_lane_with(1, 0, &counter, |_| true));
    assert!(!pin_lane_with(1, 0xff, &counter, |_| false));
    assert_eq!(counter.load(Relaxed), 0);
    assert!(pin_lane_with(1, 0x0f, &counter, |m| m == 0x0f));
    assert!(pin_lane_with(2, 0xf0, &counter, |m| m == 0xf0));
    assert_eq!(counter.load(Relaxed), 2);
}

/// A pinned thread is remembered once and served once at the stop; a full table forgets, a thread that ended is not
/// counted.
#[test]
fn every_pinned_thread_gets_its_processors_back_once() {
    let table = [const { AtomicU32::new(0) }; 3];
    for id in [7, 9, 7, 11, 13] {
        pinned_note(&table, id);
    }
    let mut served = [0u32; 4];
    let mut n = 0;
    let back = pins_back(&table, |id| {
        served[n] = id;
        n += 1;
        id != 9
    });
    assert_eq!((back, n, served), (2, 3, [7, 9, 11, 0]));
    assert_eq!(pins_back(&table, |_| true), 0);
}

/// The running thread itself: pinned to one processor, then all of them again by its ID.
#[test]
fn a_thread_is_served_by_its_id() {
    let Some((all, _)) = x4::os::process_affinity_mask(x4::os::current_process()) else { return };
    let one = 1u64 << all.trailing_zeros();
    if cfg!(windows) && x4::thread::set_current_thread_affinity(one) {
        assert!(x4::thread::set_thread_affinity(x4::os::thread_id(), all as u64));
        assert!(!x4::thread::set_thread_affinity(x4::os::thread_id(), 0));
    }
}

/// Win10/VBS uniform-EfficiencyClass hybrid fallback detects i7-13620H (6P+4E) & 13700K (8P+8E) strictly
/// via SMT asymmetry, and 3-tier Meteor Lake (2P+4E+2LP-E) prefers E-cores over LP-E for Presentation.
#[test]
fn hybrid_win10_smt_fallback_and_meteor_lake_3tier_placement() {
    // Intel i7-13620H (6P HT + 4E non-HT) reporting uniform EfficiencyClass == 0 (Windows 10 / VBS / Proton).
    let mut win10_13620h = [x4::thread::ProcessorCoreRecord::default(); 10];
    for p in 0u8..6 {
        win10_13620h[p as usize] = x4::thread::ProcessorCoreRecord {
            mask: (1u64 << (p * 2)) | (1u64 << (p * 2 + 1)),
            efficiency_class: 0,
        };
    }
    for e in 0u8..4 {
        win10_13620h[6 + e as usize] =
            x4::thread::ProcessorCoreRecord { mask: 1u64 << (12 + e), efficiency_class: 0 };
    }
    let topo = CpuTopology::from_host_topology(16, &[0xffff], &win10_13620h);
    assert_eq!(topo.classify(0xffff), TopologyKind::Hybrid);
    let plan = topo.plan(0xffff);
    assert_eq!(plan.move_worker_mask, 1u64 << 0);
    assert_eq!(plan.sim_workers_mask, 0x0154); // P1..P4 primaries only (4 cores, zero E-cores!)
    assert_eq!(plan.sim_lane_mask(), 0x0155);
    assert_eq!(plan.presentation_mask, 0x0c00); // P5 pair (CPUs 10, 11)
    assert_eq!(plan.background_mask, 0xf000); // E0..E3 (CPUs 12..15)
    assert_eq!(plan.sim_lane_mask() & plan.background_mask, 0);

    // 3-tier Intel Meteor Lake (2P HT eff=2, 4E eff=1, 2LP-E eff=0): sim on P0..P1, Pres on E, BG on LP-E.
    let mut ml = [x4::thread::ProcessorCoreRecord::default(); 8];
    ml[0] = x4::thread::ProcessorCoreRecord { mask: 0b0011, efficiency_class: 2 };
    ml[1] = x4::thread::ProcessorCoreRecord { mask: 0b1100, efficiency_class: 2 };
    for e in 0u8..4 {
        ml[2 + e as usize] = x4::thread::ProcessorCoreRecord { mask: 1u64 << (4 + e), efficiency_class: 1 };
    }
    for lpe in 0u8..2 {
        ml[6 + lpe as usize] =
            x4::thread::ProcessorCoreRecord { mask: 1u64 << (8 + lpe), efficiency_class: 0 };
    }
    let ml_topo = CpuTopology::from_host_topology(10, &[0x03ff], &ml);
    assert_eq!(ml_topo.classify(0x03ff), TopologyKind::Hybrid);
    let ml_plan = ml_topo.plan(0x03ff);
    assert_eq!(ml_plan.sim_lane_mask(), 0b0101); // P0 + P1 primaries
    assert_eq!(ml_plan.presentation_mask, 0x00f0); // 4 E-cores (CPUs 4..7)
    assert_eq!(ml_plan.background_mask, 0x0300); // 2 LP-E cores (CPUs 8..9)
}

/// Encode one synthetic `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` `RelationProcessorCore` record (48 bytes).
fn encode_core_record(relation: u32, efficiency_class: u8, mask: u64, group: u16) -> [u8; 48] {
    let mut rec = [0u8; 48];
    rec[0..4].copy_from_slice(&relation.to_le_bytes());
    rec[4..8].copy_from_slice(&48u32.to_le_bytes());
    rec[8] = u8::from(mask.count_ones() > 1);
    rec[9] = efficiency_class;
    rec[30..32].copy_from_slice(&1u16.to_le_bytes());
    rec[32..40].copy_from_slice(&mask.to_le_bytes());
    rec[40..42].copy_from_slice(&group.to_le_bytes());
    rec
}

/// Host `RelationProcessorCore` parser decodes Intel 13700K (8P+8E) and 13620H (6P+4E) `EfficiencyClass` + SMT masks.
#[test]
fn relation_processor_core_parsing_detects_hybrid_13700k_and_single_ccx_smt() {
    // Synthetic Intel i7-13700K: 8 HT P-cores (EfficiencyClass=1, CPUs 0..15) + 8 E-cores (EfficiencyClass=0, CPUs 16..23).
    let mut buf = [0u8; 48 * 18];
    let mut off = 0usize;
    // Non-core record ignored.
    buf[off..off + 48].copy_from_slice(&encode_core_record(2, 1, 0x00ff, 0));
    off += 48;
    // Group 1 core record ignored.
    buf[off..off + 48].copy_from_slice(&encode_core_record(0, 1, 0x0003, 1));
    off += 48;
    for p in 0u8..8 {
        let mask = (1u64 << (p * 2)) | (1u64 << (p * 2 + 1));
        buf[off..off + 48].copy_from_slice(&encode_core_record(0, 1, mask, 0));
        off += 48;
    }
    for e in 0u8..8 {
        let mask = 1u64 << (16 + e);
        buf[off..off + 48].copy_from_slice(&encode_core_record(0, 0, mask, 0));
        off += 48;
    }

    let mut records = [x4::thread::ProcessorCoreRecord::default(); 32];
    let n = x4::thread::parse_processor_core_records(&buf[..off], &mut records);
    assert_eq!(n, 16);

    let full_mask: u64 = (1u64 << 24) - 1;
    let topo = CpuTopology::from_host_topology(24, &[full_mask], &records[..n]);
    assert_eq!(topo.classify(full_mask), TopologyKind::Hybrid);
    let plan = topo.plan(full_mask);
    assert_eq!(plan.sim_lane_mask(), 0x1555);
    assert_eq!(plan.presentation_mask, 0xc000);
    assert_eq!(plan.background_mask, 0xff_0000);

    // Arrow Lake Core Ultra (8P non-HT + 16E): top 2 P-cores dedicated to Presentation, 6 P-cores for sim, 16 E-cores for bg.
    let mut ultra_records = [x4::thread::ProcessorCoreRecord::default(); 24];
    for p in 0u8..8 {
        ultra_records[p as usize] = x4::thread::ProcessorCoreRecord { mask: 1u64 << p, efficiency_class: 1 };
    }
    for e in 0u8..16 {
        ultra_records[8 + e as usize] =
            x4::thread::ProcessorCoreRecord { mask: 1u64 << (8 + e), efficiency_class: 0 };
    }
    let ultra = CpuTopology::from_host_topology(24, &[full_mask], &ultra_records);
    assert_eq!(ultra.classify(full_mask), TopologyKind::Hybrid);
    let uplan = ultra.plan(full_mask);
    assert_eq!(uplan.sim_lane_mask(), 0x003f);
    assert_eq!(uplan.presentation_mask, 0x00c0);
    assert_eq!(uplan.background_mask, 0xff_ff00);

    // Live host query sanity check: non-overlapping valid masks on this machine.
    let mut host_cores = [x4::thread::ProcessorCoreRecord::default(); 64];
    let host_n = x4::thread::query_processor_cores(&mut host_cores);
    let mut union = 0u64;
    for rec in &host_cores[..host_n] {
        assert_ne!(rec.mask, 0);
        assert_eq!(union & rec.mask, 0);
        union |= rec.mask;
    }

    // Intel i7-13620H (6P HT CPUs 0..11 + 4E CPUs 12..15): sim on P0..P4, Presentation on P5 (10,11), bg on E0..E3.
    let mut r13620h = [x4::thread::ProcessorCoreRecord::default(); 10];
    for p in 0u8..6 {
        r13620h[p as usize] = x4::thread::ProcessorCoreRecord {
            mask: (1u64 << (p * 2)) | (1u64 << (p * 2 + 1)),
            efficiency_class: 1,
        };
    }
    for e in 0u8..4 {
        r13620h[6 + e as usize] =
            x4::thread::ProcessorCoreRecord { mask: 1u64 << (12 + e), efficiency_class: 0 };
    }
    let topo_13620h = CpuTopology::from_host_topology(16, &[0xffff], &r13620h);
    assert_eq!(topo_13620h.classify(0xffff), TopologyKind::Hybrid);
    let p_13620h = topo_13620h.plan(0xffff);
    assert_eq!(p_13620h.sim_lane_mask(), 0x0155);
    assert_eq!(p_13620h.presentation_mask, 0x0c00);
    assert_eq!(p_13620h.background_mask, 0xf000);

    // Ryzen 5 8400F (6c/12t single-CCX): sim on cores 0..4 primaries (0x0155), Presentation on core 5 pair (0x0c00).
    let mut r8400f = [x4::thread::ProcessorCoreRecord::default(); 6];
    for c in 0u8..6 {
        r8400f[c as usize] = x4::thread::ProcessorCoreRecord {
            mask: (1u64 << (c * 2)) | (1u64 << (c * 2 + 1)),
            efficiency_class: 0,
        };
    }
    let topo_8400f = CpuTopology::from_host_topology(12, &[0x0fff], &r8400f);
    assert_eq!(topo_8400f.classify(0x0fff), TopologyKind::Homogeneous);
    let p_8400f = topo_8400f.plan(0x0fff);
    assert_eq!(p_8400f.sim_lane_mask(), 0x0155);
    assert_eq!(p_8400f.presentation_mask, 0x0c00);
    assert_eq!(p_8400f.presentation_mask & p_8400f.sim_lane_mask(), 0);
}

/// Feed parsed AMD Dual-CCD masks (e.g. Ryzen 7950X3D) into CpuTopology::from_l3_masks.
#[test]
fn linux_cpu_list_parsing_and_multi_ccd_topology() {
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0-7\n"), 0x00ff);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0-7,16-23\n"), 0x00ff_00ff);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"8-15,24-31\n"), 0xff00_ff00);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0,2,5"), (1 << 0) | (1 << 2) | (1 << 5));
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0-63\n"), u64::MAX);
    // Group-0 clamp: CPUs >= 64 are ignored without overflow; out-of-range-only returns 0.
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0-3,64-71\n"), 0x000f);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"64-71\n"), 0);
    // Empty and malformed strings fail closed to 0.
    assert_eq!(x4::thread::parse_linux_cpu_list(b""), 0);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"   \n"), 0);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"7-3\n"), 0);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0-a\n"), 0);
    assert_eq!(x4::thread::parse_linux_cpu_list(b"0,,2\n"), 0);

    // Feed parsed AMD Dual-CCD masks (e.g. Ryzen 7950X3D) into CpuTopology::from_l3_masks.
    let ccd0 = x4::thread::parse_linux_cpu_list(b"0-7,16-23\n");
    let ccd1 = x4::thread::parse_linux_cpu_list(b"8-15,24-31\n");
    let topo = CpuTopology::from_l3_masks(32, &[ccd0, ccd1]);
    assert_eq!(topo.classify(0xffff_ffff), TopologyKind::MultiCcd);
    let plan = topo.plan(0xffff_ffff);
    assert!(plan.is_assigned());
    assert_eq!(plan.move_worker_mask & !ccd0, 0);
    assert_eq!(plan.sim_workers_mask & !ccd0, 0);
    assert_eq!(plan.presentation_mask & !ccd1, 0);
    assert_eq!(plan.sim_workers_mask & plan.presentation_mask, 0);
}

/// `X4MP_HELPER_POOL` bit 4 (`plan_few_cores`) widens `<= 8`-CPU masks without narrowing any role mask.
#[test]
fn plan_few_cores_widens_masks_and_never_narrows_job_threads() {
    // 4C/8T homogeneous: old SIM_MASK was 2 cores; wide gives 7 logical CPUs (all except core 0).
    let mut topo_4c8t = CpuTopology::new();
    for phys in 0u8..4 {
        for smt in 0u8..2 {
            assert!(topo_4c8t.push(CoreInfo {
                logical_id: phys * 2 + smt,
                physical_core: phys,
                l3_group: 0,
                efficiency_class: 0,
            }));
        }
    }
    let mask8 = 0xffu64;
    let old8 = topo_4c8t.plan(mask8);
    let wide8 = topo_4c8t.plan_few_cores(mask8);
    assert!(wide8.is_subset_of(mask8));
    assert_eq!(old8.sim_workers_mask.count_ones(), 2);
    assert_eq!(wide8.sim_workers_mask.count_ones(), 7);
    assert_eq!(old8.sim_workers_mask & !wide8.sim_workers_mask, 0);
    assert_eq!(old8.presentation_mask & !wide8.presentation_mask, 0);
    assert_eq!(old8.background_mask & !wide8.background_mask, 0);
    assert_eq!(wide8.sim_lane_mask(), mask8);

    // 7T hidden (e.g. rented 9950X masked to 7 CPUs): old SIM_MASK was 5; wide gives 6 CPUs.
    let mut topo_7t = CpuTopology::new();
    for id in 0u8..7 {
        assert!(topo_7t.push(CoreInfo {
            logical_id: id,
            physical_core: id,
            l3_group: id,
            efficiency_class: 0,
        }));
    }
    let mask7 = 0x7fu64;
    let old7 = topo_7t.plan(mask7);
    let wide7 = topo_7t.plan_few_cores(mask7);
    assert!(wide7.is_subset_of(mask7));
    assert_eq!(old7.sim_workers_mask.count_ones(), 5);
    assert_eq!(wide7.sim_workers_mask.count_ones(), 6);
    assert_eq!(old7.sim_workers_mask & !wide7.sim_workers_mask, 0);
    assert_eq!(old7.presentation_mask & !wide7.presentation_mask, 0);
    assert_eq!(old7.background_mask & !wide7.background_mask, 0);

    // 4C/4T: wide gives all 4 logical CPUs to every helper mask.
    let mask4 = 0x0fu64;
    let old4 = topo_7t.plan(mask4);
    let wide4 = topo_7t.plan_few_cores(mask4);
    assert_eq!(wide4.sim_workers_mask, mask4);
    assert_eq!(wide4.presentation_mask, mask4);
    assert_eq!(wide4.background_mask, mask4);
    assert_eq!(old4.sim_workers_mask & !wide4.sim_workers_mask, 0);

    // 16T (> 8 logical CPUs): plan_few_cores leaves the 16T plan completely untouched.
    let topo_16 = make_homogeneous_8c();
    assert_eq!(topo_16.plan_few_cores(0xffff), topo_16.plan(0xffff));
}
