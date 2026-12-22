/* White-box unit tests for Native Linux headless performance improvements:
 *   1. gate_parked.h: FrameTick draw skip + Mesh::UpdateDirtyMeshesFromDataExchangers VB upload
 *      skip (0x224cf87 -> mov $3, %eax) + Anark UI presentation draw skip (0xa587fa -> jmp) +
 *      clean restoration on draw frames and lx_park_restore() (synthetic & real ELF64).
 *   2. gate_gravidar_shadow.h: arming at stats.issued == 1 (!gravidar_frames && !gravidar_pending),
 *      lxgs_pins_window lock-free fast path, and real ELF64 3-callsite install & restore.
 *   3. world_created O(1) RemovedQueue sweep (created_sweep_removed): exact bit-identical
 *      created_digest, created_retired, and created_live order vs full created_sweep.
 *   4. gravidar_wide plan caching (gwide_plan_usable) enabled on Linux once sealed. */
#ifndef X4MP_LINUX_TEST_GATE_HEADLESS_PERF_H
#define X4MP_LINUX_TEST_GATE_HEADLESS_PERF_H

static unsigned char thp_objs[8][64];
static uint64_t thp_present_mask;

static unsigned char *thp_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; i < 8; i++) {
        uint64_t id = 0;
        memcpy(&id, thp_objs[i] + 8, 8);
        if (id == runtime && (thp_present_mask & (1ULL << i))) {
            return thp_objs[i];
        }
    }
    return NULL;
}

static void test_headless_perf_parked_bytes(int on_elf) {
    unsigned char saved_branch[16], saved_mesh[16], saved_ui[16];
    memcpy(saved_branch, LX(LX_PARK_CHECK_VA), 16);
    memcpy(saved_mesh, LX(LX_PARK_MESH_CHECK_VA), 16);
    memcpy(saved_ui, LX(LX_PARK_UI_CHECK_VA), 16);

    if (!on_elf) {
        uintptr_t p1 = (uintptr_t)LX(LX_PARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p2 = (uintptr_t)LX(LX_PARK_MESH_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p3 = (uintptr_t)LX(LX_PARK_UI_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p1, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p2, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p3, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_PARK_CHECK_VA), lx_park_pin, sizeof(lx_park_pin));
        memcpy(LX(LX_PARK_MESH_CHECK_VA), lx_park_mesh_pin, sizeof(lx_park_mesh_pin));
        memcpy(LX(LX_PARK_UI_CHECK_VA), lx_park_ui_pin, sizeof(lx_park_ui_pin));
        memcpy(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_orig, sizeof(lx_park_ui_orig));
    }

    lx_park_armed = 0;
    lx_park_env_checked = 1;
    assert(lx_park_configure(2.0, 0) == 1); /* draw every 2nd tick (tick 1 skip, tick 2 draw) */
    assert(lx_park_step(1) == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 1);
    assert(memcmp(LX(LX_PARK_BRANCH_VA), lx_park_jmp, 6) == 0);
    assert(memcmp(LX(LX_PARK_MESH_CALL_VA), lx_park_mesh_noop, 5) == 0);
    assert(memcmp(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_jmp, 6) == 0);

    /* Draw frame restores all three sites cleanly. */
    assert(lx_park_step(2) == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_PARK_BRANCH_VA), lx_park_orig, 6) == 0);
    assert(memcmp(LX(LX_PARK_MESH_CALL_VA), lx_park_mesh_orig, 5) == 0);
    assert(memcmp(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_orig, 6) == 0);

    /* Next skip re-patches all three; lx_park_restore restores every byte. */
    assert(lx_park_step(3) == 1);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 1);
    assert(lx_park_restore() == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_PARK_CHECK_VA), saved_branch, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_MESH_CHECK_VA), saved_mesh, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_UI_CHECK_VA), saved_ui, 16) == 0 || !on_elf);

    if (!on_elf) {
        uintptr_t p1 = (uintptr_t)LX(LX_PARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p2 = (uintptr_t)LX(LX_PARK_MESH_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p3 = (uintptr_t)LX(LX_PARK_UI_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p1, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p2, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p3, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_PARK_CHECK_VA), saved_branch, 16);
        memcpy(LX(LX_PARK_MESH_CHECK_VA), saved_mesh, 16);
        memcpy(LX(LX_PARK_UI_CHECK_VA), saved_ui, 16);
    }
    lx_park_armed = 0;
    lx_park_env_checked = 0;
}

static void test_headless_perf_created_removed_sweep(void) {
    assert(created_allocate(0));
    /* Build 8 synthetic live entries, retire indices {1, 4, 6} via full sweep, then repeat via
     * O(1) created_sweep_removed (fed out-of-order + with duplicates + live decoy) and assert
     * exact bit-identical digest, retired count, and remaining live array order. */
    uint64_t full_digest = 0, fast_digest = 0;
    uint64_t full_order[8], fast_order[8];
    unsigned full_live = 0, fast_live = 0;

    for (int mode = 0; mode < 2; mode++) {
        memset(created_by_runtime, 0, sizeof(*created_by_runtime) * CREATED_INDEX);
        memset(created_by_id, 0, sizeof(*created_by_id) * CREATED_INDEX);
        created_live_count = 0;
        created_retired = 0;
        created_digest = 0xcbf29ce484222325ULL;
        thp_present_mask = 0xffULL;
        for (unsigned i = 0; i < 8; i++) {
            memset(thp_objs[i], 0, sizeof(thp_objs[i]));
            uint64_t rt = 10000ULL + i;
            uint64_t cid = CREATED_BIT | (1ULL << CREATED_TICK_SHIFT) | (0x100ULL + i);
            memcpy(thp_objs[i] + 8, &rt, 8);
            assert(created_live_add(rt, cid, 1));
        }
        /* Kill indices 1, 4, 6. */
        thp_present_mask &= ~((1ULL << 1) | (1ULL << 4) | (1ULL << 6));
        if (mode == 0) {
            created_sweep(5, thp_find, (void *)1);
            full_digest = created_digest;
            full_live = created_live_count;
            assert(created_retired == 3);
            for (unsigned i = 0; i < full_live; i++) {
                full_order[i] = created_live[i].created;
            }
        } else {
            created_removed_arm();
            created_removed_set_hook(1);
            /* Feed removals in scrambled order + duplicate + still-alive decoy + unknown ID. */
            created_note_remove(10006ULL);
            created_note_remove(10001ULL);
            created_note_remove(10002ULL); /* still alive decoy */
            created_note_remove(99999ULL); /* unknown ID */
            created_note_remove(10004ULL);
            created_note_remove(10006ULL); /* duplicate */
            unsigned bank = 0, cnt = 0;
            int ov = 0;
            created_drain_removed(&bank, &cnt, &ov);
            assert(!ov && cnt == 6);
            created_sweep_removed(5, thp_find, (void *)1, bank, cnt);
            fast_digest = created_digest;
            fast_live = created_live_count;
            assert(created_retired == 3);
            for (unsigned i = 0; i < fast_live; i++) {
                fast_order[i] = created_live[i].created;
            }
            created_removed_disarm();
            created_removed_set_hook(0);
        }
    }
    assert(full_live == 5 && fast_live == 5);
    assert(full_digest == fast_digest);
    assert(memcmp(full_order, fast_order, sizeof(uint64_t) * 5) == 0);
}

static void test_headless_perf_gwide_plans(void) {
    int saved_sealed = world_identity_sealed;
    int64_t saved_epoch = world_id_epoch;
    world_identity_sealed = 0;
    world_id_epoch = 0;
    assert(gwide_plan_usable() == 0);
    world_identity_sealed = 1;
    world_id_epoch = 1;
    assert(gwide_plan_usable() == 1);
    world_identity_sealed = saved_sealed;
    world_id_epoch = saved_epoch;
}

static void test_headless_perf_linux(void) {
    test_headless_perf_parked_bytes(0);
    test_headless_perf_created_removed_sweep();
    test_headless_perf_gwide_plans();
    printf("headless perf synthetic PASS (parked mesh+ui, O(1) created sweep, gwide plans)\n");
}

static void test_headless_perf_elf(void) {
    /* Verify all 3 parked pins (FrameTick, Mesh::UpdateDirtyMeshesFromDataExchangers, Anark UI draw)
     * and full byte-for-byte restoration on the real Linux X4 ELF64 binary. */
    test_headless_perf_parked_bytes(1);

    /* Verify gravidar shadow overlap arms at stats.issued == 1 (!gravidar_frames && !gravidar_pending)
     * and cleanly patches & restores all 3 call5 sites on the real Linux X4 ELF64 binary. */
    unsigned char orig_ref[5], orig_act[5], orig_pas[5];
    memcpy(orig_ref, LX(LXGS_REFRESH_CALL_VA), 5);
    memcpy(orig_act, LX(LXGS_ACTIVE_CREATE_CALL_VA), 5);
    memcpy(orig_pas, LX(LXGS_PASSIVE_CREATE_CALL_VA), 5);

    int saved_g_inst = gravidar_installed;
    uint32_t saved_active = stats.active;
    uint64_t saved_issued = stats.issued;
    uint64_t saved_frames = gravidar_frames;
    int saved_pending = gravidar_pending;

    gravidar_installed = 1;
    stats.active = 1;
    stats.issued = 1; /* Tick 1 inside lxg_before_release (previously rejected by !stats.issued bug!) */
    gravidar_frames = 0;
    gravidar_pending = 0;
    __atomic_store_n(&gravidar_overlap_mode, GRAVIDAR_OVERLAP_OFF, __ATOMIC_SEQ_CST);

    assert(lxg_overlap_arm("shadow", 6) == 1);
    assert(lxgs_installed == 1 && lxg_shadow_owned() == 1);
    assert(__atomic_load_n(&gravidar_overlap_mode, __ATOMIC_ACQUIRE) == GRAVIDAR_OVERLAP_SHADOW);
    /* Verify lxgs_pins_window reset & increment. */
    lxg_shadow_window_open();
    assert(__atomic_load_n(&lxgs_pins_window, __ATOMIC_ACQUIRE) == 0);
    assert(lxgs_pin(42, (void *)0x1234) == 1);
    assert(__atomic_load_n(&lxgs_pins_window, __ATOMIC_ACQUIRE) == 1);
    lxg_shadow_window_close();

    lxg_shadow_restore();
    assert(lxgs_restored == 1 && lxgs_installed == 0);
    assert(memcmp(LX(LXGS_REFRESH_CALL_VA), orig_ref, 5) == 0);
    assert(memcmp(LX(LXGS_ACTIVE_CREATE_CALL_VA), orig_act, 5) == 0);
    assert(memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), orig_pas, 5) == 0);

    __atomic_store_n(&gravidar_overlap_mode, GRAVIDAR_OVERLAP_OFF, __ATOMIC_SEQ_CST);
    gravidar_installed = saved_g_inst;
    stats.active = saved_active;
    stats.issued = saved_issued;
    gravidar_frames = saved_frames;
    gravidar_pending = saved_pending;
    printf("headless perf ELF PASS (parked 3-site pins + gravidar shadow tick-1 arm & 3-site restore)\n");
}

#endif
