/* Linux Component::BuildCache child-flags prefetch (100% simulation-identical).
 *
 * Linux twin of presentation/render/cache_prefetch (idea B01):
 * U::Component::BuildCache (611726: 0x18b2930, segment delta +256 on 634655 via LX()) walks
 * every component's children vector on Movement worker every tick and tests each child's
 * cache flags (+0x1e0). In live VPS profiling, 0x18b2b10 (`or 0x1e0(%rdi), %edx`) is the
 * #1 single hottest instruction on Movement worker (~8.5% of Mov CPU, ~3.4 ms/tick) due to
 * a cache miss per child.
 *
 * Exact Linux 9.00 loop body at 0x18b2b0a:
 *   18b2b0a: 48 8b 3b                mov    (%rbx), %rdi       ; child = *it
 *   18b2b0d: 44 89 e2                mov    %r12d, %edx        ; flags
 *   18b2b10: 0b 97 e0 01 00 00       or     0x1e0(%rdi), %edx  ; flags |= child->cache_flags
 *   18b2b16: 89 94 24 80 00 00 00    mov    %edx, 0x80(%rsp)
 *
 * We replace the 6 bytes at 0x18b2b0a (`48 8b 3b 44 89 e2`) with `e9 <rel32> 90` jumping to
 * a 35-byte near-page stub that issues `prefetcht0 0x1e0(%rax)` for the child K=4 slots ahead
 * (strictly bounded by `%rbx + 32 < %r13`, NULL-checked), executes the two original 3-byte
 * instructions, and jumps back to 0x18b2b10. %rax is dead at 0x18b2b0a and flags are
 * unconditionally overwritten by `or` at 0x18b2b10. Zero stack touch, zero simulation change.
 * Opt out via X4MP_LINUX_CACHE_PREFETCH=0. Restored cleanly on finish(). */
#ifndef X4MP_LINUX_GATE_CACHE_PREFETCH_H
#define X4MP_LINUX_GATE_CACHE_PREFETCH_H

#define LX_CPREF_SITE_VA   0x18b2b0au
#define LX_CPREF_RESUME_VA 0x18b2b10u

static const unsigned char lx_cpref_pin[19] = {
    0x48, 0x8b, 0x3b,                         /* mov (%rbx), %rdi */
    0x44, 0x89, 0xe2,                         /* mov %r12d, %edx */
    0x0b, 0x97, 0xe0, 0x01, 0x00, 0x00,       /* or  0x1e0(%rdi), %edx */
    0x89, 0x94, 0x24, 0x80, 0x00, 0x00, 0x00  /* mov %edx, 0x80(%rsp) */
};
static const unsigned char lx_cpref_orig[6] = {0x48, 0x8b, 0x3b, 0x44, 0x89, 0xe2};

static unsigned char *lx_cpref_page;
static unsigned char lx_cpref_patch[6];
static volatile LONG lx_cpref_installed;
static int lx_cpref_checked;

static int lx_cpref_enabled(void) {
    const char *env = getenv("X4MP_LINUX_CACHE_PREFETCH");
    if (!env || !env[0]) {
        return 1;
    }
    return !(env[0] == '0' && env[1] == '\0') && strcmp(env, "off") != 0 && strcmp(env, "false") != 0;
}

static void lx_cpref_ensure(void) {
    if (lx_cpref_checked) {
        return;
    }
    lx_cpref_checked = 1;
    if (!lx_cpref_enabled()) {
        return;
    }
    unsigned char *site = (unsigned char *)LX(LX_CPREF_SITE_VA);
    unsigned char *resume = (unsigned char *)LX(LX_CPREF_RESUME_VA);
    if (!site || !resume) {
        return;
    }
    if (memcmp(site, lx_cpref_pin, sizeof(lx_cpref_pin)) != 0) {
        return;
    }
    if (!lx_cpref_page) {
        lx_cpref_page = gate_near_page(site);
        if (!lx_cpref_page) {
            return;
        }
        /* 35-byte inline stub: prefetch child K=4 ahead (rbx + 32 < r13), then original 6B + jmp back. */
        static const unsigned char stub_head[30] = {
            0x48, 0x8d, 0x43, 0x20,             /* lea 0x20(%rbx), %rax */
            0x4c, 0x39, 0xe8,                   /* cmp %r13, %rax */
            0x73, 0x0f,                         /* jae +15 (-> +24) */
            0x48, 0x8b, 0x00,                   /* mov (%rax), %rax */
            0x48, 0x85, 0xc0,                   /* test %rax, %rax */
            0x74, 0x07,                         /* jz  +7  (-> +24) */
            0x0f, 0x18, 0x88, 0xe0, 0x01, 0x00, 0x00, /* prefetcht0 0x1e0(%rax) */
            0x48, 0x8b, 0x3b,                   /* mov (%rbx), %rdi */
            0x44, 0x89, 0xe2                    /* mov %r12d, %edx */
        };
        intptr_t back = (intptr_t)resume - (intptr_t)(lx_cpref_page + 35);
        if (back < INT32_MIN || back > INT32_MAX) {
            munmap(lx_cpref_page, GATE_PAGE);
            lx_cpref_page = NULL;
            return;
        }
        memset(lx_cpref_page, 0xcc, GATE_PAGE);
        memcpy(lx_cpref_page, stub_head, sizeof(stub_head));
        lx_cpref_page[30] = 0xe9;
        int32_t back32 = (int32_t)back;
        memcpy(lx_cpref_page + 31, &back32, 4);
        if (mprotect(lx_cpref_page, GATE_PAGE, PROT_READ | PROT_EXEC) != 0) {
            munmap(lx_cpref_page, GATE_PAGE);
            lx_cpref_page = NULL;
            return;
        }
    }
    intptr_t dist = (intptr_t)lx_cpref_page - (intptr_t)(site + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return;
    }
    lx_cpref_patch[0] = 0xe9;
    int32_t rel = (int32_t)dist;
    memcpy(lx_cpref_patch + 1, &rel, 4);
    lx_cpref_patch[5] = 0x90;
    if (lx_park_write_site(LX_CPREF_SITE_VA, lx_cpref_orig, lx_cpref_patch, 6)) {
        __atomic_store_n(&lx_cpref_installed, 1, __ATOMIC_SEQ_CST);
    }
}

static int lx_cpref_restore(void) {
    int ok = 1;
    if (__atomic_load_n(&lx_cpref_installed, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_site(LX_CPREF_SITE_VA, lx_cpref_patch, lx_cpref_orig, 6)) {
            __atomic_store_n(&lx_cpref_installed, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    lx_cpref_checked = 0;
    return ok;
}

#endif
