/* UI guard, part kept in C in both builds: our code near X4's image (the shared routine, each entry's
 * trampoline and stub, the region they live in; in the Rust build also its writing). The region's size
 * follows uiguard_count, which the tests swap, and its search is anchored at X4B(pnat_base): the core's
 * CodePage has neither (CORE-REQUESTS.md, ui-a). */

/* ---- Our code: the shared routine, trampolines, stubs ---- */

/* push rcx,rdx,r8,r9,r10; sub rsp,0x60; xmm0..3 to [rsp+0x20..]; rcx = r10 (index), rdx = the saved block;
 * call decide; restore; nonzero: rax = xmm0 = uiguard_ret, ret; zero: jmp [uiguard_tramp + r10*8]. rsp is
 * 16-aligned at the call. */
static unsigned uiguard_write_shared(unsigned char *p) {
    static const unsigned char save[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x48, 0x83, 0xec,
                                         0x60, 0xf3, 0x0f, 0x7f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x7f, 0x4c,
                                         0x24, 0x30, 0xf3, 0x0f, 0x7f, 0x54, 0x24, 0x40, 0xf3, 0x0f, 0x7f,
                                         0x5c, 0x24, 0x50, 0x4c, 0x89, 0xd1, 0x48, 0x8d, 0x54, 0x24, 0x60};
    static const unsigned char restore[] = {
            0xff, 0xd0, 0x41, 0x89, 0xc3, 0xf3, 0x0f, 0x6f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x6f, 0x4c, 0x24,
            0x30, 0xf3, 0x0f, 0x6f, 0x54, 0x24, 0x40, 0xf3, 0x0f, 0x6f, 0x5c, 0x24, 0x50, 0x48, 0x83, 0xc4,
            0x60, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x45, 0x85, 0xdb, 0x75, 0x0e, 0x49, 0xbb};
    static const unsigned char jump[] = {0x43, 0xff, 0x24, 0xd3};
    static const unsigned char refuse[] = {0x48, 0x8b, 0x00, 0x66, 0x48, 0x0f, 0x6e, 0xc0, 0xc3};
    unsigned n = 0;
    void *table = uiguard_tramp, *ret = (void *)&uiguard_ret;
    memcpy(p + n, save, sizeof(save));
    n += sizeof(save);
    n += pview_mov_rax(p + n, (void *)uiguard_decide);
    memcpy(p + n, restore, sizeof(restore));
    n += sizeof(restore);
    memcpy(p + n, &table, 8);
    n += 8;
    memcpy(p + n, jump, sizeof(jump));
    n += sizeof(jump);
    n += pview_mov_rax(p + n, ret);
    memcpy(p + n, refuse, sizeof(refuse));
    n += sizeof(refuse);
    return n;
}
static unsigned char *uiguard_stride(unsigned i) {
    return uiguard_region + UIGUARD_SHARED + UIGUARD_STRIDE * i;
}
/* The shared routine's unwind entry (x4/unwind.h): every guarded function's first byte jumps to its stub and
 * on to it, so the function's caller's return address is on top; rcx, rdx, r8, r9, r10 pushed, then sub
 * rsp,0x60. */
static int uiguard_unwind(unsigned shared) {
    static const unwind_op_t ops[6] = {UNWIND_PUSH(1, UW_RCX), UNWIND_PUSH(2, UW_RDX),
                                       UNWIND_PUSH(4, UW_R8),  UNWIND_PUSH(6, UW_R9),
                                       UNWIND_PUSH(8, UW_R10), UNWIND_ALLOC(12, 0x60)};
    return unwind_stub_add("ui_guard shared", uiguard_region, shared, 0, ops, 6) != NULL;
}
/* The trampoline (the prefix, moved) and the stub of entry i. 0: a displacement does not reach from the
 * copy. */
static int uiguard_write_entry(unsigned i, unsigned char *p) {
    const uiguard_entry *e = &uiguard_tab[i];
    memset(p, 0xcc, UIGUARD_STRIDE);
    if (e->tail) {
        pview_abs_jump(p, X4B(pnat_base, e->tail));
    } else {
        memcpy(p, UIGUARD_BYTES(e), e->prefix);
        for (unsigned r = 0; r < 2; r++) {
            if (!e->rip[r]) {
                continue;
            }
            if (e->rip[r] + 4u > e->prefix) {
                return 0;
            }
            int32_t old = 0;
            memcpy(&old, p + e->rip[r], 4);
            int64_t moved =
                    (int64_t)old + ((int64_t)(intptr_t)(X4B(pnat_base, e->rva)) - (int64_t)(intptr_t)p);
            if (moved < INT32_MIN || moved > INT32_MAX) {
                return 0;
            }
            int32_t value = (int32_t)moved;
            memcpy(p + e->rip[r], &value, 4);
        }
        pview_abs_jump(p + e->prefix, X4B(pnat_base, e->rva) + e->prefix);
        if (e->jcc_len) { /* the branch goes to an absolute jump to its target, behind the jump back */
            unsigned target = e->prefix + 14u;
            if (e->jcc_at + e->jcc_len > e->prefix || (e->jcc_len != 2 && e->jcc_len != 6)) {
                return 0;
            }
            if (e->jcc_len == 2) {
                p[e->jcc_at + 1] = (unsigned char)(int8_t)(target - (e->jcc_at + 2u));
            } else {
                int32_t rel = (int32_t)(target - (e->jcc_at + 6u));
                memcpy(p + e->jcc_at + 2, &rel, 4);
            }
            pview_abs_jump(p + target, X4B(pnat_base, e->jcc_target));
        }
    }
    unsigned char *stub = p + UIGUARD_STUB;
    uint32_t index = i;
    int32_t rel = (int32_t)((intptr_t)uiguard_region - (intptr_t)(stub + 11));
    stub[0] = 0x41;
    stub[1] = 0xba;
    memcpy(stub + 2, &index, 4);
    stub[6] = 0xe9;
    memcpy(stub + 7, &rel, 4);
    return 1;
}
static size_t uiguard_size_for(unsigned count) {
    return (UIGUARD_SHARED + (size_t)count * UIGUARD_STRIDE + 0xfffu) & ~(size_t)0xfffu;
}
/* Near the image: every entry reaches its stub with a rel32 jump. */
static unsigned char *uiguard_alloc(size_t size) {
    unsigned lo = 0xffffffffu, hi = 0;
    for (unsigned i = 0; i < uiguard_count; i++) {
        if (uiguard_tab[i].rva < lo) {
            lo = uiguard_tab[i].rva;
        }
        if (uiguard_tab[i].rva > hi) {
            hi = uiguard_tab[i].rva;
        }
    }
    if (!uiguard_count) {
        return NULL;
    }
    uintptr_t at = (uintptr_t)(X4B(pnat_base, 0x800000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), size,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t a = (intptr_t)p - (intptr_t)(X4B(pnat_base, lo)),
                     b = (intptr_t)(p + size) - (intptr_t)(X4B(pnat_base, hi));
            if (a > INT32_MIN + 0x10000 && a < INT32_MAX - 0x10000 && b > INT32_MIN + 0x10000 &&
                b < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}

#if defined(X4MP_RUST_UI_GUARD) || defined(X4_RUST_BRIDGE) /* every bridge build compiles the imports */
/* The Rust build's install, its region part (install.h's uiguard_install between the bytes check and the
 * swaps, up to the unwind entry): the region made once, filled with `fill`, written, made executable, its
 * unwind entry. 1; 0 refused; -1 the unwind entry refused (the Rust sets the stage "unwind"). */
static int uiguard_region_write(unsigned char fill) {
    size_t size = uiguard_size_for(uiguard_count);
    if (!uiguard_region) {
        if (!(uiguard_region = uiguard_alloc(size))) {
            return 0;
        }
        uiguard_region_size = size;
    }
    DWORD old, ignored;
    if (!VirtualProtect(uiguard_region, uiguard_region_size, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(uiguard_region, fill, uiguard_region_size);
    unsigned shared = uiguard_write_shared(uiguard_region);
    int ok = shared <= UIGUARD_SHARED;
    for (unsigned i = 0; ok && i < uiguard_count; i++) {
        ok = uiguard_write_entry(i, uiguard_stride(i));
    }
    if (!VirtualProtect(uiguard_region, uiguard_region_size, PAGE_EXECUTE_READ, &ignored) || !ok) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), uiguard_region, uiguard_region_size);
    return uiguard_unwind(shared) ? 1 : -1;
}
#endif
#ifdef X4MP_RUST_UI_GUARD
/* The entry's group is armed (entries.h's, over the Rust uiguard_groups): the claiming neighbours ask
 * (ui_compslot, pilot_foot_guard); the Rust asks entries_filter.rs. */
static int uiguard_selected(const uiguard_entry *e) {
    return (uiguard_groups >> e->group) & 1u;
}
#endif

/* ---- X4's Lua in the wait before the first step ---- */

/* While a world loads X4's MoveWorker is inside the load, and FrameTick, called with its loading flag, runs the interface and
 * its Lua itself, on the main thread: 1. The MoveWorker read the loading mark before its round over the places (0xef4400), so
 * behind the load that round goes on and runs the Lua once more, in the finished world: 2, told from the load's and the
 * scripts' own calls by the caller, which is not in X4's image. Then no Lua runs before the first pass, which ends the wait.
 * Phase 1, the load asked for and not begun, is 0: LoadGame is called in it. Phase 3 may begin while that round still runs. */
static int uiguard_in_load(uint64_t caller) {
    if (!boot_mode) {
        return 0;
    }
    if (GetCurrentThreadId() == main_thread) {
        return boot_phase < 3;
    }
    return boot_phase >= 2 && caller - (uint64_t)(uintptr_t)pnat_base >= x4_builds[x4_build].image_size ? 2 : 0;
}
static int (*uiguard_wait_asks)(uint64_t caller) = uiguard_in_load; /* tests swap it */
