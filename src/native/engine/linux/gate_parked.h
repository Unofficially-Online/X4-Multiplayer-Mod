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

static int lx_park_env_checked;
static int lx_park_armed;
static int lx_park_pins_checked;
static int lx_park_mesh_pin_checked;
static int lx_park_ui_pin_checked;
static int lx_park_video_pin_checked;
static volatile LONG lx_park_patched;
static volatile LONG lx_park_mesh_patched;
static volatile LONG lx_park_ui_patched;
static volatile LONG lx_park_video_patched;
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
    char out[256];
    int n = snprintf(out, sizeof(out),
                     "stage=%s stride=%u patched=%ld skipped=%llu drawn=%llu failures=%lld why=%s "
                     "mesh_patched=%ld ui_patched=%ld video_patched=%ld",
                     lx_park_stage, lx_park_stride,
                     (long)__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST),
                     (unsigned long long)lx_park_skipped, (unsigned long long)lx_park_drawn,
                     (long long)__atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST),
                     lx_park_why,
                     (long)__atomic_load_n(&lx_park_mesh_patched, __ATOMIC_SEQ_CST),
                     (long)__atomic_load_n(&lx_park_ui_patched, __ATOMIC_SEQ_CST),
                     (long)__atomic_load_n(&lx_park_video_patched, __ATOMIC_SEQ_CST));
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

#endif
