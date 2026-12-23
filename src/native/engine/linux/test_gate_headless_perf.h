/* White-box unit tests for Native Linux headless performance improvements:
 *   1. gate_parked.h: FrameTick draw skip + Mesh::UpdateDirtyMeshesFromDataExchangers VB upload
 *      skip (0x224cf87 -> mov $3, %eax) + Anark UI presentation draw skip (0xa587fa -> jmp) +
 *      VideoAssetThread::UpdateVideos skip (0x220e2bb -> nop5) + clean restoration on draw
 *      frames and lx_park_restore() (synthetic & real ELF64).
 *   2. gate_jolt_yield.h: XPhys::XJobSystem::WaitForJobs usleep(0) redirect (0xeed782) +
 *      clean restoration on lx_jolt_yield_restore() (synthetic & real ELF64).
 *   3. gate_gravidar_shadow.h: arming at stats.issued == 1 (!gravidar_frames && !gravidar_pending),
 *      lxgs_pins_window lock-free fast path, and real ELF64 3-callsite install & restore.
 *   4. gate_gravidar.h: lxg_scan_marks scanned-only sector marking for gravidar_wide.
 *   5. world_created O(1) RemovedQueue sweep (created_sweep_removed): exact bit-identical
 *      created_digest, created_retired, and created_live order vs full created_sweep.
 *   6. gravidar_wide plan caching (gwide_plan_usable) enabled on Linux once sealed. */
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
    unsigned char saved_branch[16], saved_mesh[16], saved_ui[16], saved_video[16], saved_anark_app[16],
            saved_anark_sg[16];
    memcpy(saved_branch, LX(LX_PARK_CHECK_VA), 16);
    memcpy(saved_mesh, LX(LX_PARK_MESH_CHECK_VA), 16);
    memcpy(saved_ui, LX(LX_PARK_UI_CHECK_VA), 16);
    memcpy(saved_video, LX(LX_PARK_VIDEO_CHECK_VA), 16);
    memcpy(saved_anark_app, LX(LX_PARK_ANARK_APP_VA), 16);
    memcpy(saved_anark_sg, LX(LX_PARK_ANARK_CHECK_VA), 16);

    if (!on_elf) {
        uintptr_t p1 = (uintptr_t)LX(LX_PARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p2 = (uintptr_t)LX(LX_PARK_MESH_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p3 = (uintptr_t)LX(LX_PARK_UI_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p4 = (uintptr_t)LX(LX_PARK_VIDEO_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p5 = (uintptr_t)LX(LX_PARK_ANARK_APP_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p6 = (uintptr_t)LX(LX_PARK_ANARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p1, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p2, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p3, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p4, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p5, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p6, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_PARK_CHECK_VA), lx_park_pin, sizeof(lx_park_pin));
        memcpy(LX(LX_PARK_MESH_CHECK_VA), lx_park_mesh_pin, sizeof(lx_park_mesh_pin));
        memcpy(LX(LX_PARK_UI_CHECK_VA), lx_park_ui_pin, sizeof(lx_park_ui_pin));
        memcpy(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_orig, sizeof(lx_park_ui_orig));
        memcpy(LX(LX_PARK_VIDEO_CHECK_VA), lx_park_video_pin, sizeof(lx_park_video_pin));
        memcpy(LX(LX_PARK_ANARK_APP_VA), lx_park_anark_app_pin, sizeof(lx_park_anark_app_pin));
        memcpy(LX(LX_PARK_ANARK_CHECK_VA), lx_park_anark_pin, sizeof(lx_park_anark_pin));
    }

    lx_park_armed = 0;
    lx_park_env_checked = 1;
    assert(lx_park_configure(2.0, 0) == 1); /* draw every 2nd tick (tick 1 skip, tick 2 draw) */
    assert(lx_park_step(1) == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) == 1);
    assert(memcmp(LX(LX_PARK_BRANCH_VA), lx_park_jmp, 6) == 0);
    assert(memcmp(LX(LX_PARK_MESH_CALL_VA), lx_park_mesh_noop, 5) == 0);
    assert(memcmp(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_jmp, 6) == 0);
    assert(memcmp(LX(LX_PARK_VIDEO_CALL_VA), lx_park_video_noop, 5) == 0);
    assert(memcmp(LX(LX_PARK_ANARK_CALL_VA), lx_park_anark_call_hook, 5) == 0);

    /* Draw frame restores all six sites cleanly. */
    assert(lx_park_step(2) == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_PARK_BRANCH_VA), lx_park_orig, 6) == 0);
    assert(memcmp(LX(LX_PARK_MESH_CALL_VA), lx_park_mesh_orig, 5) == 0);
    assert(memcmp(LX(LX_PARK_UI_BRANCH_VA), lx_park_ui_orig, 6) == 0);
    assert(memcmp(LX(LX_PARK_VIDEO_CALL_VA), lx_park_video_orig, 5) == 0);
    assert(memcmp(LX(LX_PARK_ANARK_CALL_VA), lx_park_anark_call_orig, 5) == 0);

    /* Next skip re-patches all six; lx_park_restore restores every byte. */
    assert(lx_park_step(3) == 1);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) == 1);
    assert(__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) == 1);
    assert(lx_park_restore() == 1);
    assert(__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) == 0);
    assert(__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_PARK_CHECK_VA), saved_branch, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_MESH_CHECK_VA), saved_mesh, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_UI_CHECK_VA), saved_ui, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_VIDEO_CHECK_VA), saved_video, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_ANARK_APP_VA), saved_anark_app, 16) == 0 || !on_elf);
    assert(memcmp(LX(LX_PARK_ANARK_CHECK_VA), saved_anark_sg, 16) == 0 || !on_elf);

    if (!on_elf) {
        uintptr_t p1 = (uintptr_t)LX(LX_PARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p2 = (uintptr_t)LX(LX_PARK_MESH_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p3 = (uintptr_t)LX(LX_PARK_UI_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p4 = (uintptr_t)LX(LX_PARK_VIDEO_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p5 = (uintptr_t)LX(LX_PARK_ANARK_APP_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        uintptr_t p6 = (uintptr_t)LX(LX_PARK_ANARK_CHECK_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p1, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p2, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p3, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p4, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p5, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        assert(mprotect((void *)p6, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_PARK_CHECK_VA), saved_branch, 16);
        memcpy(LX(LX_PARK_MESH_CHECK_VA), saved_mesh, 16);
        memcpy(LX(LX_PARK_UI_CHECK_VA), saved_ui, 16);
        memcpy(LX(LX_PARK_VIDEO_CHECK_VA), saved_video, 16);
        memcpy(LX(LX_PARK_ANARK_APP_VA), saved_anark_app, 16);
        memcpy(LX(LX_PARK_ANARK_CHECK_VA), saved_anark_sg, 16);
    }
    lx_park_armed = 0;
    lx_park_env_checked = 0;
}

static void test_headless_perf_jolt_yield(int on_elf) {
    unsigned char saved_jolt[16];
    memcpy(saved_jolt, LX(LX_JOLT_YIELD_XOR_VA), 16);

    if (!on_elf) {
        uintptr_t p = (uintptr_t)LX(LX_JOLT_YIELD_XOR_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        unsigned char *xor_at = (unsigned char *)LX(LX_JOLT_YIELD_XOR_VA);
        unsigned char *call_at = (unsigned char *)LX(LX_JOLT_YIELD_CALL_VA);
        unsigned char *jmp_at = (unsigned char *)LX(LX_JOLT_YIELD_JMP_VA);
        int32_t rel = (int32_t)((uintptr_t)LX(LX_JOLT_USLEEP_PLT_VA) - (uintptr_t)(call_at + 5));
        xor_at[0] = 0x31;
        xor_at[1] = 0xff;
        call_at[0] = 0xe8;
        memcpy(call_at + 1, &rel, 4);
        memcpy(jmp_at, lx_jolt_yield_jmp_pin, sizeof(lx_jolt_yield_jmp_pin));
    }

    lx_jolt_yield_checked = 0;
    lx_jolt_yield_ensure();
    assert(__atomic_load_n(&lx_jolt_yield_installed, __ATOMIC_SEQ_CST) == 1);
    assert(memcmp(LX(LX_JOLT_YIELD_CALL_VA), lx_jolt_yield_patch, 5) == 0);
    assert(memcmp(LX(LX_JOLT_YIELD_CALL_VA), lx_jolt_yield_orig, 5) != 0);

    assert(lx_jolt_yield_restore() == 1);
    assert(__atomic_load_n(&lx_jolt_yield_installed, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_JOLT_YIELD_CALL_VA), lx_jolt_yield_orig, 5) == 0);
    assert(memcmp(LX(LX_JOLT_YIELD_XOR_VA), saved_jolt, 16) == 0 || !on_elf);

    if (!on_elf) {
        uintptr_t p = (uintptr_t)LX(LX_JOLT_YIELD_XOR_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_JOLT_YIELD_XOR_VA), saved_jolt, 16);
    }
}

static void test_headless_perf_cache_prefetch(int on_elf) {
    unsigned char saved_cpref[24];
    memcpy(saved_cpref, LX(LX_CPREF_SITE_VA), sizeof(saved_cpref));

    if (!on_elf) {
        uintptr_t p = (uintptr_t)LX(LX_CPREF_SITE_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_CPREF_SITE_VA), lx_cpref_pin, sizeof(lx_cpref_pin));
    }

    lx_cpref_checked = 0;
    lx_cpref_ensure();
    assert(__atomic_load_n(&lx_cpref_installed, __ATOMIC_SEQ_CST) == 1);
    assert(memcmp(LX(LX_CPREF_SITE_VA), lx_cpref_patch, 6) == 0);
    assert(memcmp(LX(LX_CPREF_SITE_VA), lx_cpref_orig, 6) != 0);

    assert(lx_cpref_restore() == 1);
    assert(__atomic_load_n(&lx_cpref_installed, __ATOMIC_SEQ_CST) == 0);
    assert(memcmp(LX(LX_CPREF_SITE_VA), lx_cpref_orig, 6) == 0);
    assert(memcmp(LX(LX_CPREF_SITE_VA), saved_cpref, sizeof(saved_cpref)) == 0 || !on_elf);

    if (!on_elf) {
        uintptr_t p = (uintptr_t)LX(LX_CPREF_SITE_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, 2u * GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_CPREF_SITE_VA), saved_cpref, sizeof(saved_cpref));
    }
}

static void test_headless_perf_gscan_marks(void) {
    static unsigned char fake_worker[LXG_PRIORITY + 16];
    unsigned char marks[100];
    uint64_t fake_cursor = 95, fake_own = 42;
    memset(fake_worker, 0, sizeof(fake_worker));
    memcpy(fake_worker + LXG_PRIORITY, &fake_own, 8);

    int saved_armed = ai_sched_armed, saved_admitted = ai_sched_admitted, saved_pending = ai_sched_pending;
    unsigned saved_mask = ai_sched_mask;
    unsigned char *saved_worker = ai_sched_worker;
    uint64_t saved_sample = ai_sched_sample_tick, saved_issued = stats.issued, saved_cursor = ai_sched_cursor;
    uint64_t saved_div = ai_sched_divisor;
    volatile uint64_t *saved_slot = ai_sched_slot;

    ai_sched_armed = 1;
    ai_sched_admitted = 1;
    ai_sched_pending = 1;
    ai_sched_mask = AI_SCHED_GRAVIDAR | AI_SCHED_ORDER;
    ai_sched_worker = fake_worker;
    stats.issued = 123;
    ai_sched_sample_tick = 123;
    ai_sched_divisor = 10;
    ai_sched_cursor = fake_cursor;
    ai_sched_slot = &fake_cursor;

    assert(lxg_scan_marks(fake_worker, 100, marks) == 1);
    /* cursor=95, step(100, divisor=10)=10 -> {95..99, 0..4} plus own=42 => 11 sectors marked! */
    unsigned marked = 0;
    for (unsigned i = 0; i < 100; i++) {
        marked += marks[i];
    }
    assert(marked == 11);
    assert(marks[95] && marks[99] && marks[0] && marks[4] && marks[42]);
    assert(!marks[5] && !marks[50] && !marks[94]);

    /* Mismatched cursor falls back cleanly (returns 0 -> sort all). */
    fake_cursor = 10;
    assert(lxg_scan_marks(fake_worker, 100, marks) == 0);

    ai_sched_armed = saved_armed;
    ai_sched_admitted = saved_admitted;
    ai_sched_pending = saved_pending;
    ai_sched_mask = saved_mask;
    ai_sched_worker = saved_worker;
    ai_sched_sample_tick = saved_sample;
    stats.issued = saved_issued;
    ai_sched_divisor = saved_div;
    ai_sched_cursor = saved_cursor;
    ai_sched_slot = saved_slot;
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

static void test_headless_perf_id_cache(void) {
    lxt_id_cache_slot fake_cache[LXT_ID_CACHE_SLOTS];
    memset(fake_cache, 0, sizeof(fake_cache));
    lxt_id_cache_slot *saved_cache = lxt_id_cache;
    int saved_env = lxt_pd_cache_env;
    int saved_sealed = world_identity_sealed;
    int64_t saved_epoch = world_id_epoch;

    lxt_id_cache = fake_cache;
    lxt_pd_cache_env = 2;
    world_identity_sealed = 1;
    world_id_epoch = 77;
    const uint32_t gen = (uint32_t)world_identity_generation();

    const uint64_t rt1 = 0x123456ULL, rt2 = 0x789abcULL;
    const unsigned s1 = lxt_id_cache_set(rt1) * 2u;
    const unsigned s2 = lxt_id_cache_set(rt2) * 2u;
    fake_cache[s1].runtime = rt1;
    fake_cache[s1].id = 0xaaaa0001ULL;
    fake_cache[s1].klass = WORLD_KEY_SAVED;
    fake_cache[s1].gen = gen;
    fake_cache[s2 + 1u].runtime = rt2;
    fake_cache[s2 + 1u].id = 0xbbbb0002ULL;
    fake_cache[s2 + 1u].klass = WORLD_KEY_CREATED;
    fake_cache[s2 + 1u].gen = gen;

    unsigned k = 0;
    assert(lxt_id_cache_query(rt1, &k) == 0xaaaa0001ULL && k == WORLD_KEY_SAVED);
    assert(lxt_id_cache_query(rt2, &k) == 0xbbbb0002ULL && k == WORLD_KEY_CREATED);
    /* Stale generation for CREATED entry falls back cleanly. */
    fake_cache[s2 + 1u].gen = gen + 1u;
    assert(lxt_id_cache_query(rt2, &k) == 0u);

    lxt_id_cache = saved_cache;
    lxt_pd_cache_env = saved_env;
    world_identity_sealed = saved_sealed;
    world_id_epoch = saved_epoch;
}

static unsigned thp_ui_move_calls;
static void thp_fake_ui_move(void *self) {
    (void)self;
    assert(lx_scope_ui_active() == 1);
    ++thp_ui_move_calls;
}

static void test_headless_perf_scope_fast(int on_elf) {
    uint64_t saved_slot = 0;
    memcpy(&saved_slot, LX(LX_PRES_UI_ENTRY_VA), 8);
    if (!on_elf) {
        uintptr_t p = (uintptr_t)LX(LX_PRES_UI_ENTRY_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        uint64_t orig = (uint64_t)x4_linux_va(LX_PRES_UI_MOVE_THUNK_VA);
        memcpy(LX(LX_PRES_UI_ENTRY_VA), &orig, 8);
    }
    int saved_pres_ui = lx_pres_ui_installed;
    lx_pres_ui_installed = 0;
    lx_scope_fast_env_checked = 1;
    lx_scope_fast_on = 1;
    lx_scope_ui_installed = 0;
    lx_scope_fast_ensure();
    assert(lx_scope_ui_installed == 1 && lx_scope_ui_tracked() == 1);
    assert(lx_scope_ui_active() == 0);
    thp_ui_move_calls = 0;
    lx_scope_ui_override = thp_fake_ui_move;
    lx_scope_ui_move_hook(NULL);
    lx_scope_ui_override = NULL;
    assert(thp_ui_move_calls == 1 && lx_scope_ui_active() == 0);
    assert(lx_scope_fast_restore() == 1 && lx_scope_ui_installed == 0);
    if (on_elf) {
        uint64_t now_slot = 0;
        memcpy(&now_slot, LX(LX_PRES_UI_ENTRY_VA), 8);
        assert(now_slot == saved_slot);
        /* Verify SetAttention prologue pin matches real ELF64. */
        static const unsigned char sa_pro[15] = {0x41, 0x55, 0x41, 0x54, 0x55, 0x89, 0xf5, 0x53,
                                                 0x48, 0x89, 0xfb, 0x48, 0x83, 0xec, 0x18};
        assert(memcmp(LX(LX_VIEW_SET_ATTN_VA), sa_pro, sizeof(sa_pro)) == 0);
    } else {
        uintptr_t p = (uintptr_t)LX(LX_PRES_UI_ENTRY_VA) & ~(uintptr_t)(GATE_PAGE - 1u);
        assert(mprotect((void *)p, GATE_PAGE, PROT_READ | PROT_WRITE) == 0);
        memcpy(LX(LX_PRES_UI_ENTRY_VA), &saved_slot, 8);
    }
    lx_pres_ui_installed = saved_pres_ui;
    lx_scope_fast_env_checked = 0;
}

static void test_headless_perf_linux(void) {
    test_headless_perf_parked_bytes(0);
    test_headless_perf_jolt_yield(0);
    test_headless_perf_cache_prefetch(0);
    test_headless_perf_gscan_marks();
    test_headless_perf_created_removed_sweep();
    test_headless_perf_gwide_plans();
    test_headless_perf_id_cache();
    test_headless_perf_scope_fast(0);
    printf("headless perf synthetic PASS (parked 6-site, jolt yield, cache prefetch, gscan marks, O(1) created sweep, gwide plans, id cache, scope fast)\n");
}

static void test_headless_perf_elf(void) {
    /* Verify all 4 parked pins + Jolt yield + BuildCache prefetch + scope_fast
     * and full byte-for-byte restoration on the real Linux X4 ELF64 binary. */
    test_headless_perf_parked_bytes(1);
    test_headless_perf_jolt_yield(1);
    test_headless_perf_cache_prefetch(1);
    test_headless_perf_scope_fast(1);

    /* Verify radar_walk ('lean') + radar_warm pins, install, ownership, shadow handover, and restore. */
    {
        unsigned char orig_collect[5], orig_passive[5];
        memcpy(orig_collect, LX(LXRW_WALK_SITE_VA), 5);
        memcpy(orig_passive, LX(LXGS_PASSIVE_CREATE_CALL_VA), 5);
        uint32_t saved_active = stats.active;
        int saved_g_inst = gravidar_installed;
        stats.active = 1;
        gravidar_installed = 1;
        assert(lxrw_walk_arm(LXRW_LEAN) == 1);
        assert(lxrw_installed == 1 && lxrw_lean_pinned == 1 && lxrw_accept_pinned == 1 && lxrw_owned() == 1);
        assert(lxrw_warm_arm() == 1);
        assert(lxrw_warm_installed == 1 && lxrw_warm_own_hook == 1 && lxrw_owned() == 1);
        lxrw_warm_handover_to_shadow();
        assert(lxrw_warm_own_hook == 0 && lxrw_warm_installed == 1);
        assert(memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), orig_passive, 5) == 0);
        lxrw_restore();
        assert(lxrw_installed == 0 && lxrw_restored == 1 && lxrw_warm_installed == 0 && lxrw_warm_restored == 1);
        assert(memcmp(LX(LXRW_WALK_SITE_VA), orig_collect, 5) == 0);
        assert(memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), orig_passive, 5) == 0);
        stats.active = saved_active;
        gravidar_installed = saved_g_inst;
    }

    /* Verify path_pass pin, atomic 8-byte hook at 0x13e3898, trampoline, and byte-exact restore. */
    {
        unsigned char orig_ppass[16], orig_wait[8];
        memcpy(orig_ppass, LX(LXT_PPASS_BLOCK_VA), 16);
        memcpy(orig_wait, LX(LXT_PPAR_WAIT_BLOCK_VA), 8);
        assert(memcmp(LX(LXT_PPASS_SITE_VA), lxt_ppass_pin, sizeof(lxt_ppass_pin)) == 0);
        assert(lxt_ppar_arm_wait() == 1 && lxt_ppar_wait_installed == 1);
        assert(lxt_ppass_arm() == 1 && lxt_ppass_installed == 1);
        assert(memcmp(LX(LXT_PPASS_BLOCK_VA), orig_ppass, 8) != 0);
        assert(gate_code_swap64(LX(LXT_PPASS_BLOCK_VA), lxt_ppass_patched, lxt_ppass_original) == 1);
        lxt_ppass_installed = 0;
        lxt_ppass_restored = 1;
        assert(gate_code_swap64(LX(LXT_PPAR_WAIT_BLOCK_VA), lxt_ppar_wait_patched, lxt_ppar_wait_original) == 1);
        lxt_ppar_wait_installed = 0;
        assert(memcmp(LX(LXT_PPASS_BLOCK_VA), orig_ppass, 16) == 0);
        assert(memcmp(LX(LXT_PPAR_WAIT_BLOCK_VA), orig_wait, 8) == 0);
    }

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
    printf("headless perf ELF PASS (parked 6-site + jolt yield + cache prefetch + scope fast + radar walk/warm + path pass + gravidar shadow)\n");
}

#endif
