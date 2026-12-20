//! Pure `core` unit tests for `perf/affinity_pages` (topologies, process-mask fail-closed, 2 MB large pages).

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::large_pages::{LARGE_PAGE_BYTES, LargePageBudget, RegionRequest, SMALL_PAGE_BYTES, align_up};
use super::topology::{CoreInfo, CpuTopology, TopologyKind};
use super::{
    init_from_host, mode_of, pin_lane_with, pin_pres_thread, pin_sim_thread, pinned_pres_count,
    pinned_sim_count, restore,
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

/// Intel 8P+8E pins MoveWorker + sim workers to P-cores (1 thread/core) and Presentation + background to E-cores.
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

    // MoveWorker + 7 sim workers occupy 1 logical thread per physical P-core; MoveWorker's HT sibling is spared.
    assert_eq!(plan.move_worker_mask, 1u64 << 0);
    assert_eq!(plan.sim_workers_mask & !p_mask, 0);
    assert_eq!(plan.sim_workers_mask & topo.smt_siblings_of(0), 0);
    assert_eq!(plan.sim_workers_mask.count_ones(), 7);

    // Presentation + background stay strictly on E-cores.
    assert_eq!(plan.presentation_mask & !e_mask, 0);
    assert_eq!(plan.background_mask & !e_mask, 0);
    assert_eq!(plan.presentation_mask & plan.background_mask, 0);

    // When process_mask removes all E-cores, hybrid degrades to homogeneous spare P-cores without leaking bits.
    let p_only = topo.plan(p_mask);
    assert_eq!(topo.classify(p_mask), TopologyKind::Homogeneous);
    assert!(p_only.is_assigned());
    assert!(p_only.is_subset_of(p_mask));
    assert_eq!(p_only.presentation_mask & p_only.move_worker_mask, 0);
    assert_eq!(p_only.presentation_mask & p_only.sim_workers_mask, 0);
}

/// Homogeneous 8-core pins MoveWorker to core 0 (sparing its SMT sibling), sim to cores 1..6, Presentation to core 7.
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
    assert_eq!(plan.presentation_mask, 1u64 << 14);
    assert_eq!(plan.presentation_mask & plan.sim_workers_mask, 0);
    assert_eq!(plan.background_mask, 1u64 << 15);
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

/// Switch parser defaults to 2 (active), disables on `'0'`, accepts `0..=2`, rejects malformed strings, and restore succeeds.
#[test]
fn switch_parsing_and_restore() {
    assert_eq!(mode_of(0, 0, 2, 2), 2);
    assert_eq!(mode_of(1, b'0', 2, 2), 0);
    assert_eq!(mode_of(1, b'1', 2, 2), 1);
    assert_eq!(mode_of(1, b'2', 2, 2), 2);
    assert_eq!(mode_of(1, b'3', 2, 2), 0);
    assert_eq!(mode_of(2, b'2', 2, 2), 0);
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

/// `X4MP_CORE_ISOLATION` defaults to active (`2`), stays strictly inside `GetProcessAffinityMask`, and `pin_lane_with` tracks active pins.
#[test]
fn pin_threads_active_by_default_and_bounded_to_process_mask() {
    let plan = init_from_host();
    let proc_mask = x4::os::process_affinity_mask(x4::os::current_process()).map(|(p, _)| p as u64);
    if x4::thread::logical_processor_count() > 0 {
        assert!(plan.is_assigned());
        if let Some(mask) = proc_mask {
            assert!(plan.is_subset_of(mask));
            assert_eq!(plan.all_mask() & !mask, 0);
        }
    }
    // Zero affinity mask must always fail closed.
    assert!(!x4::thread::set_current_thread_affinity(0));

    // With X4MP_CORE_ISOLATION unset (default 2), pinning activates within the host process affinity mask.
    if x4::thread::logical_processor_count() > 0 {
        assert!(pin_sim_thread());
        assert!(pin_pres_thread());
        assert!(pinned_sim_count() >= 1);
        assert!(pinned_pres_count() >= 1);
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

/// Linux sysfs `shared_cpu_list` parser decodes single CPUs, ranges, Dual-CCD lists, and rejects invalid syntax.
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
