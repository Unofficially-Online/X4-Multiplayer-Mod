/* Linux Parked Host (presentation/render/parked twin): skip X4::FrameTick's draw/present pass,
 * Mesh::UpdateDirtyMeshesFromDataExchangers VertexBuffer uploads, and Anark UI presentation draw
 * on a headless/parked server while keeping 100% bit-identical simulation.
 *
 * Linux X4 9.00 (611726 BuildID 77cf7ac0..., 634655 BuildID 74509410... via LX()):
 *   1. X4::FrameTick (611726: 0x2024fc0, segment +0x100):
 *        0x2025162: cmp byte ptr [rbx+0x200], 0  (1st test: RenderFrameData_Reset, buffer flip - KEPT!)
 *        0x2025208: cmp byte ptr [rbx+0x200], 0  (2nd test: draw + render + present)
 *        0x202520f: 0f 84 1b 02 00 00   je  0x2025430  -> e9 1c 02 00 00 90 (jmp 0x2025430 ; nop)
 *   2. Mesh::UpdateDirtyMeshesFromDataExchangers (611726: 0x224ceb0, segment +0x100):
 *        0x224cf87: e8 f4 f1 ff ff      call 0x224c180 -> b8 03 00 00 00   (mov $3, %eax)
 *      Skips VertexBuffer creation/updates (return code 3 = empty/no-op) so parked servers do not
 *      exhaust Vulkan staging buffers or spam "[Mesh::UpdateMeshFromDataExchanger] ... failed to
 *      create/update all VertexBuffers!" every frame; still clears mesh->dirty (+0x3d) & drains queue.
 *      Opt out via X4MP_LINUX_PARKED_MESH=0.
 *   3. Anark UI presentation draw (611726: 0xa587e0, segment +0, called from 0xa2b5a2 after Anark
 *      Update / Lua execution at 0xa2b55a):
 *        0xa587fa:  0f 84 9a 00 00 00   je  0xa5889a   -> e9 9b 00 00 00 90 (jmp 0xa5889a ; nop)
 *      Skips purely visual UI presentation draw-list building (~3 ms/tick on Movement worker) while
 *      keeping Lua / native_gate_probe.lua execution intact. Opt out via X4MP_LINUX_PARKED_UI=0.
 *   4. VideoAssetThread::UpdateVideos (611726: 0x220e2bb, segment +0x100, calling 0x220c4b0 in same segment):
 *        0x220e2bb: e8 f0 e1 ff ff      call 0x220c4b0 -> 90 90 90 90 90 (nop)
 *      Skips software video decoding on the VideoAsset thread (~11% of a CPU core contending with
 *      Pathing+Gravidar+JobThreads) while keeping thread shutdown and semaphore wakeups intact.
 *      Opt out via X4MP_LINUX_PARKED_VIDEO=0.
 *
 * Armed via Lua gate.parked(stride) (0 = skip all pictures after admission, 1..3600 = draw 1 per N steps),
 * or fallback env X4MP_LINUX_PARKED=<stride>.
 * Fail-closed: verifies exact pins before patching; restores all patched bytes on draw frames and finish(). */
#ifndef X4MP_LINUX_GATE_PARKED_H
#define X4MP_LINUX_GATE_PARKED_H

#define LX_PARK_CHECK_VA      0x2025208u
#define LX_PARK_BRANCH_VA     0x202520fu
#define LX_PARK_MESH_CHECK_VA 0x224cf81u
#define LX_PARK_MESH_CALL_VA  0x224cf87u
#define LX_PARK_UI_CHECK_VA    0xa587eeu
#define LX_PARK_UI_BRANCH_VA   0xa587fau
#define LX_PARK_VIDEO_CHECK_VA 0x220e2b8u
#define LX_PARK_VIDEO_CALL_VA  0x220e2bbu
/* 5. Anark::Application::Update (611726: 0x23333b0, segment +0x100) +
 *    Anark::Presentation::Update scene-graph traversal (611726: 0x2339015 -> 0x2331e10):
 *    - Per-presentation filter at 0x23333b0: when parked, only updates the Anark Presentation
 *      whose Lua script engine (+0x38 -> +0x8) matches lx_probe_lua_state (ego_detailmonitor /
 *      native_gate_probe.lua), skipping all 15 visual HUD/cockpit/crosshair/targetmonitor/radar
 *      presentations. Opt out: X4MP_LINUX_PARKED_ANARK=0.
 *    - Scene-graph script-node cache at 0x2339015 (call 0x2331e10 -> near trampoline): when parked
 *      and ego_detailmonitor has zero dirty scene-graph mutations, repopulates only the active
 *      Lua-scripted nodes (flags & 0x30) verified via 0x2331400 (IsInTimeRange) instead of walking
 *      thousands of purely visual widgets every frame. Any dirty node or range change falls back
 *      immediately to X4's full 0x2331e10 walk. Opt out: X4MP_LINUX_PARKED_ANARK_SG=0. */
#define LX_PARK_ANARK_APP_VA     0x23333b0u
#define LX_PARK_ANARK_CHECK_VA   0x2339010u
#define LX_PARK_ANARK_CALL_VA    0x2339015u
#define LX_PARK_ANARK_SG_FN_VA   0x2331e10u
#define LX_PARK_ANARK_INRANGE_VA 0x2331400u
#define LX_PARK_SG_STUB_OFF      0x20u
#define LX_PARK_SG_MAX           512u
#define LX_PARK_STRIDE_MAX     3600u
#define LX_PARK_STOP_REASON   245u

static const unsigned char lx_park_pin[13] = {
    0x80, 0xbb, 0x00, 0x02, 0x00, 0x00, 0x00, /* cmp byte ptr [rbx+0x200], 0 */
    0x0f, 0x84, 0x1b, 0x02, 0x00, 0x00        /* je  0x2025430 */
};
static const unsigned char lx_park_orig[6] = {0x0f, 0x84, 0x1b, 0x02, 0x00, 0x00};
static const unsigned char lx_park_jmp[6]  = {0xe9, 0x1c, 0x02, 0x00, 0x00, 0x90};

static const unsigned char lx_park_mesh_pin[16] = {
    0x48, 0x89, 0xde,             /* mov  %rbx, %rsi */
    0x48, 0x89, 0xef,             /* mov  %rbp, %rdi */
    0xe8, 0xf4, 0xf1, 0xff, 0xff, /* call 0x224c180  */
    0x85, 0xc0,                   /* test %eax, %eax */
    0x75, 0x04,                   /* jne  0x224cf94  */
    0xc6                          /* movb $0x1, 0x3c(%rbp) */
};
static const unsigned char lx_park_mesh_orig[5] = {0xe8, 0xf4, 0xf1, 0xff, 0xff};
static const unsigned char lx_park_mesh_noop[5] = {0xb8, 0x03, 0x00, 0x00, 0x00};

static const unsigned char lx_park_ui_pin[16] = {
    0x48, 0x8b, 0x47, 0x38,       /* mov  0x38(%rdi), %rax */
    0x48, 0x8b, 0x5f, 0x28,       /* mov  0x28(%rdi), %rbx */
    0x48, 0xc1, 0xe0, 0x03,       /* shl  $0x3, %rax       */
    0x0f, 0x84, 0x9a, 0x00        /* je   0xa5889a (head)  */
};
static const unsigned char lx_park_ui_orig[6] = {0x0f, 0x84, 0x9a, 0x00, 0x00, 0x00};
static const unsigned char lx_park_ui_jmp[6]  = {0xe9, 0x9b, 0x00, 0x00, 0x00, 0x90};

static const unsigned char lx_park_video_pin[16] = {
    0x48, 0x89, 0xdf,             /* mov  %rbx, %rdi */
    0xe8, 0xf0, 0xe1, 0xff, 0xff, /* call 0x220c4b0 (VideoAsset::UpdateVideos, same segment) */
    0x48, 0x89, 0xef,             /* mov  %rbp, %rdi */
    0xe8, 0x88, 0xd5, 0x82, 0xff  /* call 0x1a3b850 (same segment) */
};
static const unsigned char lx_park_video_orig[5] = {0xe8, 0xf0, 0xe1, 0xff, 0xff};
static const unsigned char lx_park_video_noop[5] = {0x90, 0x90, 0x90, 0x90, 0x90};

static const unsigned char lx_park_anark_app_pin[16] = {
    0x41, 0x54,                   /* push %r12 */
    0x55,                         /* push %rbp */
    0x53,                         /* push %rbx */
    0x48, 0x8b, 0x47, 0x30,       /* mov  0x30(%rdi), %rax */
    0x48, 0x8b, 0x5f, 0x20,       /* mov  0x20(%rdi), %rbx */
    0x48, 0xc1, 0xe0, 0x03        /* shl  $0x3, %rax */
};
static const unsigned char lx_park_anark_pin[14] = {
    0x48, 0x89, 0xef,             /* mov  %rbp, %rdi */
    0x89, 0xc6,                   /* mov  %eax, %esi */
    0xe8, 0xf6, 0x8d, 0xff, 0xff, /* call 0x2331e10 (same segment) */
    0x48, 0x8b, 0x6b, 0x40        /* mov  0x40(%rbx), %rbp */
};
static const unsigned char lx_park_anark_call_orig[5] = {0xe8, 0xf6, 0x8d, 0xff, 0xff};
static unsigned char lx_park_anark_call_hook[5];
static int lx_park_anark_call_hook_ready;

static int lx_park_env_checked;
static int lx_park_armed;
static int lx_park_pins_checked;
static int lx_park_mesh_pin_checked;
static int lx_park_ui_pin_checked;
static int lx_park_video_pin_checked;
static int lx_park_anark_pin_checked;
static int lx_park_anark_app_pin_checked;
static volatile LONG lx_park_patched;
static volatile LONG lx_park_mesh_patched;
static volatile LONG lx_park_ui_patched;
static volatile LONG lx_park_video_patched;
static volatile LONG lx_park_anark_patched;
static volatile LONG lx_park_anark_app_patched;
static unsigned char *lx_park_anark_page;
static uint64_t lx_park_anark_app_orig, lx_park_anark_app_patch;
static uint64_t lx_park_anark_kept, lx_park_anark_skipped;
static void *lx_park_sg_in_probe, *lx_park_sg_pres, *lx_park_sg_root;
static size_t lx_park_sg_dirty_before, lx_park_sg_scripts_cnt, lx_park_sg_last_total;
static int lx_park_sg_valid;
static void *lx_park_sg_scripts[LX_PARK_SG_MAX];
static uint64_t lx_park_sg_fast, lx_park_sg_full, lx_park_sg_dirty_skips, lx_park_sg_edge_skips,
        lx_park_sg_range_skips;
static volatile LONG64 lx_park_failures;
static unsigned lx_park_stride;
static uint64_t lx_park_skipped;
static uint64_t lx_park_drawn;
static const char *lx_park_stage = "off";
static const char *lx_park_why = "-";

static int lx_park_fail(const char *why) {
    lx_park_why = why;
    lx_park_stage = "failed";
    __atomic_fetch_add(&lx_park_failures, 1, __ATOMIC_SEQ_CST);
    return 0;
}

static int lx_park_flag_enabled(const char *name) {
    const char *env = getenv(name);
    if (!env || !env[0]) {
        return 1;
    }
    return !(env[0] == '0' && env[1] == '\0') && strcmp(env, "off") != 0 && strcmp(env, "false") != 0;
}

static int lx_park_write_site(uintptr_t va, const unsigned char *want, const unsigned char *put, size_t len) {
    unsigned char *site = (unsigned char *)LX(va);
    if (!site) {
        return 0;
    }
    pthread_mutex_lock(&gate_code_lock);
    int ok = 0;
    if (memcmp(site, want, len) == 0) {
        uintptr_t page = (uintptr_t)site & ~(uintptr_t)(GATE_PAGE - 1u);
        size_t span = ((uintptr_t)site + len - page > GATE_PAGE) ? (2u * GATE_PAGE) : GATE_PAGE;
        if (mprotect((void *)page, span, PROT_READ | PROT_WRITE | PROT_EXEC) == 0) {
            memcpy(site, put, len);
            __builtin___clear_cache((char *)site, (char *)site + len);
            ok = mprotect((void *)page, span, PROT_READ | PROT_EXEC) == 0;
        }
    }
    pthread_mutex_unlock(&gate_code_lock);
    return ok;
}

static int lx_park_write_bytes(const unsigned char want[6], const unsigned char put[6]) {
    return lx_park_write_site(LX_PARK_BRANCH_VA, want, put, 6);
}

typedef void (*lx_park_pres_upd_fn)(void *, int);
typedef void (*lx_park_sg_fn)(void *, int);
typedef unsigned char (*lx_park_sg_inrange_fn)(void *, void *, int);
typedef void *(*lx_park_get_tl_fn)(void *);
typedef int (*lx_park_child_time_fn)(void *, void *, int);

static int lx_park_sg_node_active(void *sg, void *tl_mgr, unsigned char *n, int root_time) {
    unsigned char *chain[32];
    unsigned depth = 0;
    for (unsigned char *p = n; p && depth < 32u; p = *(unsigned char **)(p + 0x10u)) {
        chain[depth++] = p;
    }
    if (depth == 0 || depth >= 32u) {
        return 0;
    }
    const lx_park_sg_inrange_fn inrange = (lx_park_sg_inrange_fn)(void *)LX(LX_PARK_ANARK_INRANGE_VA);
    int cur_time = root_time;
    for (unsigned d = depth; d-- > 0;) {
        unsigned char *cur = chain[d];
        if (!(cur[0x2du] & 0x20u)) {
            return 0;
        }
        if (!inrange(sg, cur, cur_time)) {
            return 0;
        }
        if (d > 0 && (cur[0x2cu] & 0x01u) && tl_mgr) {
            void **tvt = *(void ***)tl_mgr;
            cur_time = ((lx_park_child_time_fn)tvt[0x58u / 8u])(tl_mgr, cur, root_time);
        }
    }
    return 1;
}

static int lx_park_sg_list_has_script(const unsigned char *r12, size_t data_off, size_t cnt_off) {
    const size_t cnt = *(const size_t *)(r12 + cnt_off);
    if (!cnt) {
        return 0;
    }
    void *const *nodes = *(void *const **)(r12 + data_off);
    if (!nodes) {
        return 1;
    }
    for (size_t i = 0; i < cnt; i++) {
        const unsigned char *n = (const unsigned char *)nodes[i];
        if (!n) {
            continue;
        }
        uint16_t fl = 0;
        memcpy(&fl, n + 0x2cu, 2);
        if (fl & 0x30u) {
            return 1;
        }
    }
    return 0;
}

static void lx_park_anark_sg_update(void *sg, int time) {
    const lx_park_sg_fn native = (lx_park_sg_fn)(void *)LX(LX_PARK_ANARK_SG_FN_VA);
    unsigned char *s = (unsigned char *)sg;
    unsigned char *pres = s ? *(unsigned char **)(s + 8u) : NULL;
    const int in_probe = pres && pres == (unsigned char *)lx_park_sg_in_probe &&
                         stats.active && boot_phase == 3 &&
                         __atomic_load_n(&lx_park_patched, __ATOMIC_ACQUIRE) != 0;
    if (!in_probe) {
        lx_park_sg_valid = 0;
        native(sg, time);
        return;
    }
    unsigned char *r12 = pres + 0x48u;
    void *root = *(void **)(s + 0x10u);
    if (lx_park_sg_dirty_before != 0) {
        ++lx_park_sg_dirty_skips;
    } else if (lx_park_sg_valid && lx_park_sg_pres == pres && lx_park_sg_root == root &&
               lx_park_sg_scripts_cnt > 0 && *(size_t *)(r12 + 0x68u) >= lx_park_sg_scripts_cnt) {
        void **pvt = *(void ***)pres;
        void *tl_mgr = ((lx_park_get_tl_fn)pvt[0x50u / 8u])(pres);
        int all_ok = 1;
        for (size_t i = 0; i < lx_park_sg_scripts_cnt; i++) {
            unsigned char *n = (unsigned char *)lx_park_sg_scripts[i];
            if (!n || !lx_park_sg_node_active(sg, tl_mgr, n, time)) {
                all_ok = 0;
                break;
            }
        }
        if (all_ok) {
            void **dst = *(void ***)(r12 + 0x60u);
            if (dst) {
                memcpy(dst, lx_park_sg_scripts, lx_park_sg_scripts_cnt * sizeof(void *));
                *(size_t *)(r12 + 0x70u) = lx_park_sg_scripts_cnt;
                ++lx_park_sg_fast;
                return;
            }
        } else {
            ++lx_park_sg_range_skips;
        }
    }
    lx_park_sg_valid = 0;
    native(sg, time);
    ++lx_park_sg_full;
    void *const *nodes = *(void *const **)(r12 + 0x60u);
    const size_t cnt = *(const size_t *)(r12 + 0x70u);
    lx_park_sg_last_total = cnt;
    size_t sc = 0;
    int overflow = 0;
    if (nodes) {
        for (size_t i = 0; i < cnt; i++) {
            const unsigned char *n = (const unsigned char *)nodes[i];
            if (!n) {
                continue;
            }
            uint16_t fl = 0;
            memcpy(&fl, n + 0x2cu, 2);
            if (fl & 0x30u) {
                if (sc < LX_PARK_SG_MAX) {
                    lx_park_sg_scripts[sc++] = nodes[i];
                } else {
                    overflow = 1;
                }
            }
        }
    }
    lx_park_sg_scripts_cnt = sc;
    const int script_edges = lx_park_sg_list_has_script(r12, 0xa0u, 0xb0u) ||
                             lx_park_sg_list_has_script(r12, 0xe0u, 0xf0u) ||
                             lx_park_sg_list_has_script(r12, 0x120u, 0x130u) ||
                             lx_park_sg_list_has_script(r12, 0x160u, 0x170u);
    if (script_edges) {
        ++lx_park_sg_edge_skips;
    } else if (!overflow && sc > 0 && root) {
        lx_park_sg_pres = pres;
        lx_park_sg_root = root;
        lx_park_sg_valid = 1;
    }
}

static void lx_park_anark_app_update(void *app, int paused) {
    unsigned char *a = (unsigned char *)app;
    if (!a) {
        return;
    }
    const int filter = stats.active && boot_phase == 3 &&
                       __atomic_load_n(&lx_park_patched, __ATOMIC_ACQUIRE) != 0 &&
                       lx_probe_lua_state != NULL;
    if (filter) {
        size_t cnt = *(const size_t *)(a + 0x30u);
        void *const *arr = *(void *const *const *)(a + 0x20u);
        void *probe_pres = NULL;
        for (size_t i = 0; i < cnt; i++) {
            unsigned char *p = (unsigned char *)arr[i];
            if (!p) {
                continue;
            }
            unsigned char *sm = *(unsigned char **)(p + 0x38u);
            if (sm && *(void **)(sm + 8u) == lx_probe_lua_state) {
                probe_pres = p;
                break;
            }
        }
        if (probe_pres) {
            lx_park_sg_in_probe = probe_pres;
            lx_park_sg_dirty_before = *(const size_t *)((const unsigned char *)probe_pres + 0x48u + 0x30u);
            void **vt = *(void ***)probe_pres;
            ((lx_park_pres_upd_fn)vt[2])(probe_pres, paused);
            lx_park_sg_in_probe = NULL;
            ++lx_park_anark_kept;
            if (cnt > 1u) {
                lx_park_anark_skipped += (cnt - 1u);
            }
            return;
        }
    }
    lx_park_sg_in_probe = NULL;
    lx_park_sg_valid = 0;
    for (size_t i = 0;; i++) {
        size_t cnt = *(const size_t *)(a + 0x30u);
        if (i >= cnt) {
            break;
        }
        void *const *arr = *(void *const *const *)(a + 0x20u);
        void *p = arr[i];
        void **vt = *(void ***)p;
        ((lx_park_pres_upd_fn)vt[2])(p, paused);
    }
}

static void lx_park_aux_apply(int skip) {
    if (lx_park_mesh_pin_checked == 0) {
        unsigned char *check = (unsigned char *)LX(LX_PARK_MESH_CHECK_VA);
        lx_park_mesh_pin_checked =
                (lx_park_flag_enabled("X4MP_LINUX_PARKED_MESH") && check &&
                 memcmp(check, lx_park_mesh_pin, sizeof(lx_park_mesh_pin)) == 0)
                        ? 1
                        : -1;
    }
    if (lx_park_ui_pin_checked == 0) {
        unsigned char *check = (unsigned char *)LX(LX_PARK_UI_CHECK_VA);
        lx_park_ui_pin_checked =
                (lx_park_flag_enabled("X4MP_LINUX_PARKED_UI") && check &&
                 memcmp(check, lx_park_ui_pin, sizeof(lx_park_ui_pin)) == 0)
                        ? 1
                        : -1;
    }
    if (lx_park_video_pin_checked == 0) {
        unsigned char *check = (unsigned char *)LX(LX_PARK_VIDEO_CHECK_VA);
        lx_park_video_pin_checked =
                (lx_park_flag_enabled("X4MP_LINUX_PARKED_VIDEO") && check &&
                 memcmp(check, lx_park_video_pin, sizeof(lx_park_video_pin)) == 0)
                        ? 1
                        : -1;
    }
    if (lx_park_anark_pin_checked == 0) {
        unsigned char *c1 = (unsigned char *)LX(LX_PARK_ANARK_CHECK_VA);
        lx_park_anark_pin_checked =
                (lx_park_flag_enabled("X4MP_LINUX_PARKED_ANARK_SG") && c1 &&
                 memcmp(c1, lx_park_anark_pin, sizeof(lx_park_anark_pin)) == 0)
                        ? 1
                        : -1;
    }
    if (lx_park_anark_app_pin_checked == 0) {
        unsigned char *c0 = (unsigned char *)LX(LX_PARK_ANARK_APP_VA);
        lx_park_anark_app_pin_checked =
                (lx_park_flag_enabled("X4MP_LINUX_PARKED_ANARK") && c0 &&
                 memcmp(c0, lx_park_anark_app_pin, sizeof(lx_park_anark_app_pin)) == 0)
                        ? 1
                        : -1;
    }
    if (lx_park_mesh_pin_checked == 1) {
        if (skip && __atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) == 0) {
            if (lx_park_write_site(LX_PARK_MESH_CALL_VA, lx_park_mesh_orig, lx_park_mesh_noop, 5)) {
                __atomic_store_n(&lx_park_mesh_patched, 1, __ATOMIC_SEQ_CST);
            }
        } else if (!skip && __atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) != 0) {
            if (lx_park_write_site(LX_PARK_MESH_CALL_VA, lx_park_mesh_noop, lx_park_mesh_orig, 5)) {
                __atomic_store_n(&lx_park_mesh_patched, 0, __ATOMIC_SEQ_CST);
            }
        }
    }
    if (lx_park_ui_pin_checked == 1) {
        if (skip && __atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) == 0) {
            if (lx_park_write_site(LX_PARK_UI_BRANCH_VA, lx_park_ui_orig, lx_park_ui_jmp, 6)) {
                __atomic_store_n(&lx_park_ui_patched, 1, __ATOMIC_SEQ_CST);
            }
        } else if (!skip && __atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) != 0) {
            if (lx_park_write_site(LX_PARK_UI_BRANCH_VA, lx_park_ui_jmp, lx_park_ui_orig, 6)) {
                __atomic_store_n(&lx_park_ui_patched, 0, __ATOMIC_SEQ_CST);
            }
        }
    }
    if (lx_park_video_pin_checked == 1) {
        if (skip && __atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) == 0) {
            if (lx_park_write_site(LX_PARK_VIDEO_CALL_VA, lx_park_video_orig, lx_park_video_noop, 5)) {
                __atomic_store_n(&lx_park_video_patched, 1, __ATOMIC_SEQ_CST);
            }
        } else if (!skip && __atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) != 0) {
            if (lx_park_write_site(LX_PARK_VIDEO_CALL_VA, lx_park_video_noop, lx_park_video_orig, 5)) {
                __atomic_store_n(&lx_park_video_patched, 0, __ATOMIC_SEQ_CST);
            }
        }
    }
    if (skip && (lx_park_anark_app_pin_checked == 1 || lx_park_anark_pin_checked == 1) && !lx_park_anark_page) {
        unsigned char *p = gate_near_page(LX(LX_PARK_ANARK_APP_VA));
        if (p) {
            memset(p, 0xcc, GATE_PAGE);
            lxw_jump_write(p, (void *)lx_park_anark_app_update);
            lxw_jump_write(p + LX_PARK_SG_STUB_OFF, (void *)lx_park_anark_sg_update);
            if (mprotect(p, GATE_PAGE, PROT_READ | PROT_EXEC) == 0) {
                lx_park_anark_page = p;
            } else {
                munmap(p, GATE_PAGE);
            }
        }
    }
    if (lx_park_anark_pin_checked == 1) {
        if (skip && __atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) == 0 && lx_park_anark_page) {
            unsigned char *site = (unsigned char *)LX(LX_PARK_ANARK_CALL_VA);
            intptr_t dist = (intptr_t)(lx_park_anark_page + LX_PARK_SG_STUB_OFF) - (intptr_t)(site + 5);
            if (dist >= INT32_MIN && dist <= INT32_MAX) {
                int32_t rel = (int32_t)dist;
                lx_park_anark_call_hook[0] = 0xe8;
                memcpy(lx_park_anark_call_hook + 1, &rel, 4);
                lx_park_anark_call_hook_ready = 1;
                if (lx_park_write_site(LX_PARK_ANARK_CALL_VA, lx_park_anark_call_orig, lx_park_anark_call_hook, 5)) {
                    __atomic_store_n(&lx_park_anark_patched, 1, __ATOMIC_SEQ_CST);
                }
            }
        } else if (!skip && __atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) != 0 &&
                   lx_park_anark_call_hook_ready) {
            lx_park_sg_valid = 0;
            if (lx_park_write_site(LX_PARK_ANARK_CALL_VA, lx_park_anark_call_hook, lx_park_anark_call_orig, 5)) {
                __atomic_store_n(&lx_park_anark_patched, 0, __ATOMIC_SEQ_CST);
            }
        }
    }
    if (lx_park_anark_app_pin_checked == 1) {
        if (skip && __atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) == 0 && lx_park_anark_page) {
            unsigned char *entry = (unsigned char *)LX(LX_PARK_ANARK_APP_VA);
            intptr_t dist = (intptr_t)lx_park_anark_page - (intptr_t)(entry + 5);
            if (dist >= INT32_MIN && dist <= INT32_MAX) {
                memcpy(&lx_park_anark_app_orig, entry, 8);
                unsigned char pb[8] = {0xe9, 0, 0, 0, 0, 0x90, 0x90, 0x90};
                int32_t rel = (int32_t)dist;
                memcpy(pb + 1, &rel, 4);
                memcpy(&lx_park_anark_app_patch, pb, 8);
                if (gate_code_swap64(entry, lx_park_anark_app_orig, lx_park_anark_app_patch)) {
                    __atomic_store_n(&lx_park_anark_app_patched, 1, __ATOMIC_SEQ_CST);
                }
            }
        } else if (!skip && __atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) != 0) {
            if (gate_code_swap64(LX(LX_PARK_ANARK_APP_VA), lx_park_anark_app_patch, lx_park_anark_app_orig)) {
                __atomic_store_n(&lx_park_anark_app_patched, 0, __ATOMIC_SEQ_CST);
            }
        }
    }
}

static int lx_park_configure(double stride, int started) {
    if (!isfinite(stride) || floor(stride) != stride || stride < 0.0 || stride > (double)LX_PARK_STRIDE_MAX) {
        return 0;
    }
    unsigned u = (unsigned)stride;
    if (started) {
        return lx_park_armed && lx_park_stride == u;
    }
    lx_park_stride = u;
    lx_park_armed = 1;
    lx_park_pins_checked = 0;
    lx_park_mesh_pin_checked = 0;
    lx_park_ui_pin_checked = 0;
    lx_park_video_pin_checked = 0;
    lx_park_anark_pin_checked = 0;
    lx_park_anark_app_pin_checked = 0;
    lx_park_stage = "armed";
    lx_park_why = "-";
    lx_park_skipped = 0;
    lx_park_drawn = 0;
    __atomic_store_n(&lx_park_failures, 0, __ATOMIC_SEQ_CST);
    return 1;
}

static void lx_park_env_once(void) {
    if (lx_park_env_checked || lx_park_armed) {
        return;
    }
    lx_park_env_checked = 1;
    const char *env = getenv("X4MP_LINUX_PARKED");
    if (!env || !env[0]) {
        return;
    }
    char *end = NULL;
    unsigned long val = strtoul(env, &end, 10);
    if (!end || *end != '\0' || val > (unsigned long)LX_PARK_STRIDE_MAX) {
        return;
    }
    (void)lx_park_configure((double)val, 0);
}

static int lx_park_step(uint64_t tick) {
    lx_park_env_once();
    if (!lx_park_armed) {
        return 1;
    }
    if (__atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST) != 0) {
        return 0;
    }
    if (lx_park_pins_checked == 0) {
        unsigned char *check = (unsigned char *)LX(LX_PARK_CHECK_VA);
        lx_park_pins_checked = (check && memcmp(check, lx_park_pin, sizeof(lx_park_pin)) == 0) ? 1 : -1;
    }
    if (lx_park_pins_checked != 1) {
        return lx_park_fail("pins");
    }
    int draw = (lx_park_stride != 0 && (tick % (uint64_t)lx_park_stride) == 0);
    if (draw) {
        if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) != 0) {
            if (!lx_park_write_bytes(lx_park_jmp, lx_park_orig)) {
                return lx_park_fail("site_lost");
            }
            __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            unsigned char *site = (unsigned char *)LX(LX_PARK_BRANCH_VA);
            if (!site || memcmp(site, lx_park_orig, 6) != 0) {
                return lx_park_fail("site_foreign");
            }
        }
        lx_park_aux_apply(0);
        ++lx_park_drawn;
    } else {
        if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0) {
            __atomic_store_n(&lx_park_patched, 1, __ATOMIC_SEQ_CST);
            if (!lx_park_write_bytes(lx_park_orig, lx_park_jmp)) {
                __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
                return lx_park_fail("site_foreign");
            }
        } else {
            unsigned char *site = (unsigned char *)LX(LX_PARK_BRANCH_VA);
            if (!site || memcmp(site, lx_park_jmp, 6) != 0) {
                return lx_park_fail("site_lost");
            }
        }
        lx_park_aux_apply(1);
        ++lx_park_skipped;
    }
    lx_park_stage = "active";
    return 1;
}

static int lx_park_check(void) {
    return !lx_park_armed || __atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST) == 0;
}

static int lx_park_restore(void) {
    int ok = 1;
    if (__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_site(LX_PARK_MESH_CALL_VA, lx_park_mesh_noop, lx_park_mesh_orig, 5)) {
            __atomic_store_n(&lx_park_mesh_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_site(LX_PARK_UI_BRANCH_VA, lx_park_ui_jmp, lx_park_ui_orig, 6)) {
            __atomic_store_n(&lx_park_ui_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_site(LX_PARK_VIDEO_CALL_VA, lx_park_video_noop, lx_park_video_orig, 5)) {
            __atomic_store_n(&lx_park_video_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST) != 0 && lx_park_anark_call_hook_ready) {
        lx_park_sg_valid = 0;
        if (lx_park_write_site(LX_PARK_ANARK_CALL_VA, lx_park_anark_call_hook, lx_park_anark_call_orig, 5)) {
            __atomic_store_n(&lx_park_anark_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST) != 0) {
        if (gate_code_swap64(LX(LX_PARK_ANARK_APP_VA), lx_park_anark_app_patch, lx_park_anark_app_orig)) {
            __atomic_store_n(&lx_park_anark_app_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_bytes(lx_park_jmp, lx_park_orig)) {
            __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    if (!ok) {
        (void)lx_park_fail("restore");
        return 0;
    }
    return 1;
}

static int lua_parked(lua_State *L) {
    double stride = p_lua_tonumber(L, 1);
    int started = installed || stats.active || stats.issued != 0;
    p_lua_pushnumber(L, lx_park_configure(stride, started) ? 1.0 : 0.0);
    return 1;
}

static int lua_parked_status(lua_State *L) {
    char out[384];
    int n = snprintf(out, sizeof(out),
                     "stage=%s stride=%u patched=%ld skipped=%llu drawn=%llu failures=%lld why=%s "
                     "mesh_patched=%ld ui_patched=%ld video_patched=%ld "
                     "anark_sg=%ld/%llu/%llu/%zu/%zu/%llu/%llu/%llu anark_app=%ld/%llu/%llu",
                     lx_park_stage, lx_park_stride,
                     (long)__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST),
                     (unsigned long long)lx_park_skipped, (unsigned long long)lx_park_drawn,
                     (long long)__atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST),
                     lx_park_why,
                     (long)__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST),
                     (long)__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST),
                     (long)__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST),
                     (long)__atomic_load_n(&lx_park_anark_patched, __ATOMIC_SEQ_CST),
                     (unsigned long long)lx_park_sg_fast, (unsigned long long)lx_park_sg_full,
                     lx_park_sg_last_total, lx_park_sg_scripts_cnt,
                     (unsigned long long)lx_park_sg_dirty_skips,
                     (unsigned long long)lx_park_sg_edge_skips,
                     (unsigned long long)lx_park_sg_range_skips,
                     (long)__atomic_load_n(&lx_park_anark_app_patched, __ATOMIC_SEQ_CST),
                     (unsigned long long)lx_park_anark_kept,
                     (unsigned long long)lx_park_anark_skipped);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

#endif
