/* x4/unwind.h: walks from inside a stub's handler, run for real on a synthetic image (its own .pdata, registered as
 * X4's is by the loader) and stub pages near it; the stub entries' frames against X4's own unwind at the site on the native
 * image (test_unwind_stub_calls, used by every module test that registers a stub). */
/* own: an rbp frame (push rbp; mov rbp,rsp) this many bytes below the site's rsp */
#define TEST_UNWIND_RBP 0x80000000u
static unsigned
        test_unwind_pushed; /* nonvolatile registers the stub pushes itself (not compared: the synthetic stack holds no copy) */
static void *test_unwind_frames[64];
static USHORT test_unwind_got, test_unwind_old_got;
static void *test_unwind_old[64];
static __attribute__((noinline)) void test_unwind_handler(void) {
    test_unwind_got = unwind_capture(0, 64, test_unwind_frames, NULL);
    test_unwind_old_got = RtlCaptureStackBackTrace(0, 64, test_unwind_old, NULL);
}
static __attribute__((noinline)) void test_unwind_driver(void (*fn)(void)) {
    fn();
    __asm__ volatile("");
}
/* Whether a walk holds a return address into test_unwind_driver. */
static int test_unwind_reached(void *const *frames, USHORT got) {
    for (USHORT i = 0; i < got; i++) {
        DWORD64 base = 0;
        PRUNTIME_FUNCTION f = RtlLookupFunctionEntry((DWORD64)(uintptr_t)frames[i], &base, NULL);
        if (f && base + f->BeginAddress == (DWORD64)(uintptr_t)test_unwind_driver) {
            return 1;
        }
    }
    return 0;
}
/* Two walks through the same functions: equal frames, but for a return address into the same function from another of
 * its calls (the test calls the driver from several places). */
static int test_unwind_alike(void *const *a, void *const *b, USHORT got) {
    for (USHORT i = 0; i < got; i++) {
        if (a[i] != b[i]) {
            DWORD64 base_a = 0, base_b = 0;
            PRUNTIME_FUNCTION fa = RtlLookupFunctionEntry((DWORD64)(uintptr_t)a[i], &base_a, NULL),
                              fb = RtlLookupFunctionEntry((DWORD64)(uintptr_t)b[i], &base_b, NULL);
            if (!fa || fa != fb || base_a != base_b) {
                return 0;
            }
        }
    }
    return 1;
}
static int test_unwind_holds(void *const *frames, USHORT got, const unsigned char *lo,
                             const unsigned char *hi) {
    for (USHORT i = 0; i < got; i++) {
        if ((const unsigned char *)frames[i] >= lo && (const unsigned char *)frames[i] < hi) {
            return 1;
        }
    }
    return 0;
}
static unsigned test_unwind_put(unsigned char *p, unsigned n, const void *bytes, unsigned size) {
    memcpy(p + n, bytes, size);
    return n + size;
}
static unsigned test_unwind_jmp_rip(unsigned char *p, unsigned n, const void *to) {
    p[n++] = 0xff;
    p[n++] = 0x25;
    memset(p + n, 0, 4);
    n += 4;
    memcpy(p + n, &to, 8);
    return n + 8;
}
static unsigned test_unwind_call_handler(unsigned char *p, unsigned n) {
    void *h = (void *)test_unwind_handler;
    p[n++] = 0x48;
    p[n++] = 0xb8;
    memcpy(p + n, &h, 8);
    n += 8;
    p[n++] = 0xff;
    p[n++] = 0xd0;
    p[n++] = 0x90; /* as every jumped-to stub that goes on with add rsp, pop or jmp (x4/unwind.h, Wine) */
    return n;
}
/* Unwinding from ret (a call's return address in a registered stub) with the stub's rsp there (r0 - own) equals unwinding from
 * X4's own site (image+site, rsp r0) with its function's entry (site != 0), or returning to a caller's return address (site 0):
 * the same rip, rsp and frame register, from one synthetic stack. */
static void test_unwind_same(const unsigned char *ret, uint32_t site, unsigned own) {
    static __declspec(align(16)) uint64_t stack[0x4000];
    for (unsigned i = 0; i < sizeof(stack) / 8; i++) {
        stack[i] = 0x5100000000000000ull + i;
    }
    const DWORD64 r0 = (DWORD64)(uintptr_t)&stack[0x2000];
    CONTEXT a, b;
    memset(&a, 0, sizeof(a));
    a.Rbx = 0x1111;
    a.Rbp = 0x2222;
    a.Rsi = 0x3333;
    a.Rdi = 0x4444;
    a.R12 = 0x5555;
    a.R13 = 0x6666;
    a.R14 = 0x7777;
    a.R15 = 0x8888;
    a.Rsp = r0;
    b = a;
    b.Rsp = r0 - own;
    b.Rip = (DWORD64)(uintptr_t)ret;
    if (site &&
        (own &
         TEST_UNWIND_RBP)) { /* push rbp; mov rbp,rsp that far below the site's rsp, rsp anywhere under it */
        const unsigned below = own & 0xffffu;
        b.Rbp = r0 - below;
        stack[0x2000 - below / 8] = a.Rbp;
        b.Rsp = b.Rbp - 0x400;
    }
    DWORD64 base = 0;
    PRUNTIME_FUNCTION f = RtlLookupFunctionEntry(b.Rip, &base, NULL);
    assert(f && unwind_entry_of(f));
    PVOID data = NULL;
    DWORD64 frame = 0;
    if (site) {
        const unsigned char *in = unwind_entry_of(f)->image;
        const RUNTIME_FUNCTION *x = unwind_image_function(in, (uint32_t)x4_rva(site));
        assert(x); /* site: a 9.00 RVA */
        a.Rip = (DWORD64)(uintptr_t)(X4B(in, site));
        /* the site's own bytes are the jump to the stub now, which the unwinder reads as a tail call: nops there for the
         * unwind (mid-body, as X4's code at the site is) */
        unsigned char saved[16], *at = (unsigned char *)(uintptr_t)(X4B(in, site));
        memcpy(saved, at, 16);
        memset(at, 0x90, 16);
        RtlVirtualUnwind(UNW_FLAG_NHANDLER, (DWORD64)(uintptr_t)in, a.Rip, (PRUNTIME_FUNCTION)(uintptr_t)x,
                         &a, &data, &frame, NULL);
        memcpy(at, saved, 16);
    } else {
        stack[0x2000 - 1] = 0x5a5a5a5a5a5ull;
        a.Rip = stack[0x2000 - 1];
        a.Rsp = r0; /* the caller's call pushed its return address at r0-8 */
        b.Rsp = r0 - 8 - own;
    }
    RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, b.Rip, f, &b, &data, &frame, NULL);
    const DWORD64 *ra[8] = {&a.Rbx, &a.Rbp, &a.Rsi, &a.Rdi, &a.R12, &a.R13, &a.R14, &a.R15},
                  *rb[8] = {&b.Rbx, &b.Rbp, &b.Rsi, &b.Rdi, &b.R12, &b.R13, &b.R14, &b.R15};
    static const unsigned regs[8] = {UW_RBX, UW_RBP, UW_RSI, UW_RDI, UW_R12, UW_R13, UW_R14, UW_R15};
    int same = 1;
    for (unsigned k = 0; k < 8; k++) {
        if (!(test_unwind_pushed & (1u << regs[k])) && *ra[k] != *rb[k]) {
            same = 0;
        }
    }
    if (a.Rip != b.Rip || a.Rsp != b.Rsp || !same) {
        printf("unwind: stub return %p site %#x own %#x: rip %llx/%llx rsp %llx/%llx rbp %llx/%llx\n",
               (void *)ret, site, own, (unsigned long long)a.Rip, (unsigned long long)b.Rip,
               (unsigned long long)(a.Rsp - r0), (unsigned long long)(b.Rsp - r0), (unsigned long long)a.Rbp,
               (unsigned long long)b.Rbp);
        assert(0);
    }
}
/* Every call in [stub, stub+size) to target (mov rax,imm64 + call rax; mov r11,imm64 + call r11; call [rip+d] whose slot holds
 * target; call rel32), each with its return address in a registered entry and that entry's frame the same as X4's at site
 * (own: the stub's stack below the site's rsp, or below the return address of a called stub). The number found. */
static unsigned test_unwind_stub_calls(const unsigned char *stub, unsigned size, const void *target,
                                       uint32_t site, unsigned own) {
    unsigned found = 0;
    for (unsigned i = 0; i + 5 <= size; i++) {
        const unsigned char *p = stub + i;
        unsigned ret = 0;
        uint64_t imm;
        int32_t rel;
        if (i + 12 <= size && p[0] == 0x48 && p[1] == 0xb8 && p[10] == 0xff && p[11] == 0xd0) {
            memcpy(&imm, p + 2, 8);
            if (imm == (uint64_t)(uintptr_t)target) {
                ret = i + 12;
            }
        } else if (i + 13 <= size && p[0] == 0x49 && p[1] == 0xbb && p[10] == 0x41 && p[11] == 0xff &&
                   p[12] == 0xd3) {
            memcpy(&imm, p + 2, 8);
            if (imm == (uint64_t)(uintptr_t)target) {
                ret = i + 13;
            }
        } else if (i + 6 <= size && p[0] == 0xff && p[1] == 0x15) {
            memcpy(&rel, p + 2, 4);
            const unsigned char *slot = p + 6 + rel;
            if (slot >= stub && slot + 8 <= stub + size + 0x100) {
                memcpy(&imm, slot, 8);
                if (imm == (uint64_t)(uintptr_t)target) {
                    ret = i + 6;
                }
            }
        } else if (p[0] == 0xe8) {
            memcpy(&rel, p + 1, 4);
            if (p + 5 + rel == (const unsigned char *)target) {
                ret = i + 5;
            }
        }
        if (!ret) {
            continue;
        }
        test_unwind_same(stub + ret, site, own);
        found++;
    }
    return found;
}
/* unwind_added_hook: every entry any test adds. Its ops against the stub's own bytes (each op the instruction ending at its
 * offset: push reg, pushfq / push imm8 / sub rsp / lea rsp for an allocation, mov rbp,rsp for the frame), then every call
 * past them to a function of ours (mov rax,imm64 + call rax; mov r11,imm64 + call r11; call [rip+d]; call rel32) unwound
 * against X4's frame at the site. Names and counts for the summary. */
#define TEST_UNWIND_NAMES 64u
static struct {
    const char *name;
    unsigned entries, calls, frameless;
} test_unwind_seen[TEST_UNWIND_NAMES];
static unsigned test_unwind_seen_count;
static int test_unwind_ours(const void *target) {
    DWORD64 base = 0;
    PRUNTIME_FUNCTION f = RtlLookupFunctionEntry((DWORD64)(uintptr_t)target, &base, NULL);
    return f && !unwind_entry_of(f) && base + f->BeginAddress == (DWORD64)(uintptr_t)target;
}
static int test_unwind_op_bytes(const unsigned char *end, const unwind_op_t *o, unsigned at) {
    if (o->op == UNWIND_OP_PUSH) {
        const unsigned r = o->value;
        return r < 8 ? at >= 1 && end[-1] == 0x50 + r
                     : at >= 2 && end[-2] == 0x41 && end[-1] == 0x50 + (r - 8);
    }
    if (o->op == UNWIND_OP_FRAME) {
        return at >= 3 && end[-3] == 0x48 &&
               ((end[-2] == 0x89 && end[-1] == 0xe5) || (end[-2] == 0x8b && end[-1] == 0xec)) &&
               o->value == UW_RBP;
    }
    const unsigned v = o->value;
    int32_t imm = 0;
    if (v == 8 && at >= 1 && end[-1] == 0x9c) {
        return 1; /* pushfq */
    }
    if (v == 8 && at >= 2 && end[-2] == 0x6a) {
        return 1; /* push imm8 */
    }
    if (at >= 4 && end[-4] == 0x48 && end[-3] == 0x83 && end[-2] == 0xec && end[-1] == v) {
        return 1; /* sub rsp,imm8 */
    }
    if (at >= 7 && end[-7] == 0x48 && end[-6] == 0x81 && end[-5] == 0xec) {
        memcpy(&imm, end - 4, 4);
        return (unsigned)imm == v;
    } /* sub rsp,imm32 */
    if (at >= 5 && end[-5] == 0x48 && end[-4] == 0x8d && end[-3] == 0x64 && end[-2] == 0x24) {
        return (int8_t)end[-1] == -(int)v; /* lea rsp,[rsp-d8] */
    }
    return 0;
}
static void test_unwind_check_added(const unwind_entry_t *e, const unwind_op_t *ops, unsigned count,
                                    int framed) {
    unsigned below = 0, prolog = 0, frame_below = 0, pushed = 0;
    int has_frame = 0;
    for (unsigned j = 0; j < count; j++) {
        if (!test_unwind_op_bytes(e->begin + ops[j].at, &ops[j], ops[j].at)) {
            printf("unwind: %s op %u at +%u is not its instruction\n", e->name, j, ops[j].at);
            assert(0);
        }
        if (ops[j].at > prolog) {
            prolog = ops[j].at;
        }
        if (ops[j].op == UNWIND_OP_PUSH) {
            below += 8;
            if (ops[j].value != UW_RBP || !(j + 1 < count && ops[j + 1].op == UNWIND_OP_FRAME)) {
                pushed |= 1u << ops[j].value;
            }
        } else if (ops[j].op == UNWIND_OP_ALLOC) {
            below += ops[j].value;
        } else {
            has_frame = 1;
            frame_below = below;
        }
    }
    unsigned k = 0;
    while (k < test_unwind_seen_count && strcmp(test_unwind_seen[k].name, e->name)) {
        k++;
    }
    if (k == test_unwind_seen_count) {
        assert(k < TEST_UNWIND_NAMES);
        test_unwind_seen[k].name = e->name;
        test_unwind_seen_count++;
    }
    test_unwind_seen[k].entries++;
    if (e->site && !framed) {
        test_unwind_seen[k].frameless++;
        return;
    } /* a synthetic region: no X4 frame to compare with */
    const unsigned char *p = e->begin;
    for (unsigned i = prolog; i + 2 <= e->size; i++) {
        unsigned ret = 0;
        uint64_t imm;
        int32_t rel;
        const void *target = NULL;
        if (i >= 10 && p[i] == 0xff && p[i + 1] == 0xd0 && p[i - 10] == 0x48 && p[i - 9] == 0xb8) {
            memcpy(&imm, p + i - 8, 8);
            target = (void *)(uintptr_t)imm;
            ret = i + 2;
        } else if (i >= 10 && i + 3 <= e->size && p[i] == 0x41 && p[i + 1] == 0xff && p[i + 2] == 0xd3 &&
                   p[i - 10] == 0x49 && p[i - 9] == 0xbb) {
            memcpy(&imm, p + i - 8, 8);
            target = (void *)(uintptr_t)imm;
            ret = i + 3;
        } else if (i + 6 <= e->size && p[i] == 0xff && p[i + 1] == 0x15) {
            memcpy(&rel, p + i + 2, 4);
            if (read_local(p + i + 6 + rel, &imm, 8)) {
                target = (void *)(uintptr_t)imm;
            }
            ret = i + 6;
        } else if (i + 5 <= e->size && p[i] == 0xe8) {
            memcpy(&rel, p + i + 1, 4);
            target = p + i + 5 + rel;
            ret = i + 5;
        }
        if (!ret || !target || !test_unwind_ours(target)) {
            continue;
        }
        if (has_frame && !e->site) {
            continue; /* a called stub with its own frame register: its rsp at the call is the frame's (the synthetic T) */
        }
        test_unwind_pushed = pushed;
        test_unwind_same(p + ret, e->site, has_frame ? TEST_UNWIND_RBP | frame_below : below);
        test_unwind_pushed = 0;
        test_unwind_seen[k].calls++;
    }
}
static void test_unwind_summary(void) {
    printf("unwind entries added by the tests:");
    for (unsigned k = 0; k < test_unwind_seen_count; k++) {
        printf(" %s=%u/%u%s", test_unwind_seen[k].name, test_unwind_seen[k].entries,
               test_unwind_seen[k].calls, test_unwind_seen[k].frameless ? "(synthetic)" : "");
    }
    printf("\n");
}
__attribute__((unused)) static int test_unwind_checked(const char *name) {
    for (unsigned k = 0; k < test_unwind_seen_count; k++) {
        if (!strcmp(test_unwind_seen[k].name, name)) {
            return (int)test_unwind_seen[k].calls;
        }
    }
    return -1;
}
/* The synthetic image: F (push rdi; sub rsp,0x30; jmp S1 | back: add rsp,0x30; pop rdi; ret), F2 whose body jumps to a
 * chained fragment (mov [rsp+0x40],rbx; jmp S2 | back: mov rbx,[rsp+0x40]; jmp F2's epilogue), G (sub rsp,0x28; call T;
 * add rsp,0x28; ret), with .pdata as a compiler writes it; the stubs on a page near it. */
/* unwind_table_find answers as RtlLookupFunctionEntry over a real table (this program's own): every function's first and
 * last byte, the bytes between two functions (none), and a walk of this stack through either lookup. */
static __attribute__((noinline)) unsigned test_unwind_lookup_walk(int own) {
    CONTEXT c;
    RtlCaptureContext(&c);
    unsigned n = 0;
    for (; n < 64; n++) {
        DWORD64 base = 0;
        PRUNTIME_FUNCTION f = own ? unwind_lookup(c.Rip, &base) : RtlLookupFunctionEntry(c.Rip, &base, NULL);
        if (!f) {
            break;
        }
        PVOID data = NULL;
        DWORD64 establisher = 0;
        RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, c.Rip, f, &c, &data, &establisher, NULL);
        if (!c.Rip) {
            break;
        }
    }
    return n;
}
static void test_unwind_lookup(void) {
    const unsigned char *self = (const unsigned char *)GetModuleHandleW(NULL);
    const IMAGE_NT_HEADERS64 *nt =
            (const IMAGE_NT_HEADERS64 *)(self + ((const IMAGE_DOS_HEADER *)self)->e_lfanew);
    const IMAGE_DATA_DIRECTORY *d = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
    const RUNTIME_FUNCTION *t = (const RUNTIME_FUNCTION *)(self + d->VirtualAddress);
    const unsigned count = d->Size / sizeof(RUNTIME_FUNCTION);
    assert(count > 100);
    unsigned checked = 0, gaps = 0;
    for (unsigned i = 0; i < count; i++) {
        const uint32_t probes[3] = {t[i].BeginAddress, t[i].EndAddress - 1u, t[i].EndAddress};
        for (unsigned k = 0; k < 3; k++) {
            DWORD64 base = 0;
            const PRUNTIME_FUNCTION want =
                    RtlLookupFunctionEntry((DWORD64)(uintptr_t)(self + probes[k]), &base, NULL);
            const RUNTIME_FUNCTION *got = unwind_table_find(t, count, probes[k]);
            assert(got == want);
            if (!got) {
                ++gaps;
            }
            ++checked;
        }
    }
    assert(!unwind_table_find(t, count, 0) && !unwind_table_find(t, 0, t[0].BeginAddress));
    /* unwind_lookup: a test's image has no X4 table, so every pc goes through ntdll, and the walk is the same either way */
    assert(test_unwind_lookup_walk(1) == test_unwind_lookup_walk(0) && unwind_x4_state == 2);
    printf("unwind table lookup: %u pcs over %u functions (%u between functions), as RtlLookupFunctionEntry PASS\n",
           checked, count, gaps);
}
static void test_unwind(void) {
    test_unwind_lookup();
    const LONG prior_fast = unwind_fast_mode;
    InterlockedExchange(&unwind_fast_mode, 2); /* every walk below also in full, compared */
    assert(!unwind_fast_failures);
    unsigned char *prior = image;
    const uint32_t prior_rva = unwind_pdata_rva, prior_size = unwind_pdata_size;
    /* the image and its stub page 1 MB past it in one reservation made here, so the page never depends on what earlier
     * tests left in the address space */
    unsigned char *const span = VirtualAlloc(NULL, 0x130000, MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(span);
    unsigned char *fake = VirtualAlloc(span, 0x20000, MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(fake == span);
    memset(fake, 0xcc, 0x8000);
    unsigned n;
    int32_t rel;
    /* F at 0x1000 */
    n = 0x1000;
    {
        static const unsigned char head[5] = {0x57, 0x48, 0x83, 0xec, 0x30};
        n = test_unwind_put(fake, n, head, 5);
    }
    fake[n] = 0xe9;
    n += 5; /* 0x1005: jmp S1 (set below) */
    {
        static const unsigned char tail[6] = {0x48, 0x83, 0xc4, 0x30, 0x5f, 0xc3};
        test_unwind_put(fake, 0x1040, tail, 6);
    }
    /* F2 at 0x1100: push rdi; sub rsp,0x30; jmp 0x1200 | 0x1140: add rsp,0x30; pop rdi; ret */
    n = 0x1100;
    {
        static const unsigned char head[5] = {0x57, 0x48, 0x83, 0xec, 0x30};
        n = test_unwind_put(fake, n, head, 5);
    }
    fake[n] = 0xe9;
    rel = 0x1200 - (int32_t)(n + 5);
    memcpy(fake + n + 1, &rel, 4);
    {
        static const unsigned char tail[6] = {0x48, 0x83, 0xc4, 0x30, 0x5f, 0xc3};
        test_unwind_put(fake, 0x1140, tail, 6);
    }
    /* the fragment at 0x1200: mov [rsp+0x40],rbx; jmp S2 (0x1205) | 0x1240: mov rbx,[rsp+0x40]; jmp 0x1140 */
    {
        static const unsigned char head[5] = {0x48, 0x89, 0x5c, 0x24, 0x40};
        test_unwind_put(fake, 0x1200, head, 5);
    }
    fake[0x1205] = 0xe9;
    {
        static const unsigned char tail[5] = {0x48, 0x8b, 0x5c, 0x24, 0x40};
        test_unwind_put(fake, 0x1240, tail, 5);
        fake[0x1245] = 0xe9;
        rel = 0x1140 - 0x124a;
        memcpy(fake + 0x1246, &rel, 4);
    }
    /* G at 0x1300: sub rsp,0x28; call T (set below); add rsp,0x28; ret */
    {
        static const unsigned char head[4] = {0x48, 0x83, 0xec, 0x28};
        test_unwind_put(fake, 0x1300, head, 4);
        fake[0x1304] = 0xe8;
        static const unsigned char tail[5] = {0x48, 0x83, 0xc4, 0x28, 0xc3};
        test_unwind_put(fake, 0x1309, tail, 5);
    }
    /* unwind information: F and F2 (v1, prolog 5: ALLOC 0x30 at 5, PUSH rdi at 1); the fragment chained to F2 (prolog 5: SAVE rbx
     * [rsp+0x40] at 5); G (prolog 4: ALLOC 0x28) */
    static const unsigned char uf[8] = {0x01, 0x05, 0x02, 0x00, 0x05, 0x52, 0x01, 0x70};
    memcpy(fake + 0x9000, uf, 8);
    static const unsigned char ug[8] = {0x01, 0x04, 0x01, 0x00, 0x04, 0x42, 0x00, 0x00};
    memcpy(fake + 0x9020, ug, 8);
    {
        const unsigned char ux[8] = {
                0x01 | (UNW_FLAG_CHAININFO << 3), 0x05, 0x02, 0x00, 0x05, 0x34, 0x08, 0x00};
        memcpy(fake + 0x9040, ux, 8);
        const RUNTIME_FUNCTION parent = {0x1100, 0x1180, 0x9000};
        memcpy(fake + 0x9048, &parent, sizeof(parent));
    }
    RUNTIME_FUNCTION *table = (RUNTIME_FUNCTION *)(fake + 0x8000);
    table[0] = (RUNTIME_FUNCTION){0x1000, 0x1080, 0x9000};
    table[1] = (RUNTIME_FUNCTION){0x1100, 0x1180, 0x9000};
    table[2] = (RUNTIME_FUNCTION){0x1200, 0x1280, 0x9040};
    table[3] = (RUNTIME_FUNCTION){0x1300, 0x1320, 0x9020};
    image = fake;
    unwind_pdata_rva = 0x8000;
    unwind_pdata_size = 4 * sizeof(RUNTIME_FUNCTION);
    assert(RtlAddFunctionTable(table, 4, (DWORD64)(uintptr_t)fake));
    /* the frame codes X4's unwinder applies: in F's body all of them, in its prologue those before the offset, in the
     * fragment its own then its parent's whole */
    {
        unsigned char codes[64];
        unsigned slots = 0, frame = 9;
        uint32_t root = 0;
        assert(unwind_frame_codes(fake, 0x1005, codes, 32, &slots, &frame, &root) && slots == 2 && !frame &&
               root == 0x1000);
        assert(codes[0] == 0 && codes[1] == 0x52 && codes[2] == 0 && codes[3] == 0x70);
        assert(unwind_frame_codes(fake, 0x1001, codes, 32, &slots, &frame, &root) && slots == 1 &&
               codes[1] == 0x70); /* after the push only */
        assert(unwind_frame_codes(fake, 0x1205, codes, 32, &slots, &frame, &root) && slots == 4 &&
               root == 0x1100);
        assert(codes[1] == 0x34 && codes[2] == 0x08 && codes[5] == 0x52 && codes[7] == 0x70);
        assert(!unwind_frame_codes(fake, 0x5000, codes, 32, &slots, &frame, &root));
    }
    /* the stub page near the image */
    unsigned char *page = VirtualAlloc(fake + 0x120000, 0x1000, MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(page);
    memset(page, 0xcc, 0x1000);
    /* S1 at 0x000 (from F's 0x1005, F's frame as it is): mov rax,handler; call rax; jmp [rip] -> F's 0x1040 */
    n = test_unwind_call_handler(page, 0);
    const unsigned s1_ret = n;
    n = test_unwind_jmp_rip(page, n, fake + 0x1040);
    const unsigned s1_size = n;
    rel = (int32_t)((intptr_t)page - (intptr_t)(fake + 0x100a));
    memcpy(fake + 0x1006, &rel, 4);
    /* S2 at 0x100 (from the fragment's 0x1205): push rbx; sub rsp,0x28; call; add rsp,0x28; pop rbx; jmp [rip] -> 0x1240 */
    {
        unsigned char *s = page + 0x100;
        static const unsigned char head[5] = {0x53, 0x48, 0x83, 0xec, 0x28};
        n = test_unwind_put(s, 0, head, 5);
        n = test_unwind_call_handler(s, n);
        static const unsigned char tail[5] = {0x48, 0x83, 0xc4, 0x28, 0x5b};
        n = test_unwind_put(s, n, tail, 5);
        n = test_unwind_jmp_rip(s, n, fake + 0x1240);
        rel = (int32_t)((intptr_t)s - (intptr_t)(fake + 0x120a));
        memcpy(fake + 0x1206, &rel, 4);
    }
    const unsigned s2_size = n;
    /* T at 0x200 (called by G): push rbp; mov rbp,rsp; and rsp,-16; sub rsp,0x20; call; mov rsp,rbp; pop rbp; ret */
    {
        unsigned char *t = page + 0x200;
        static const unsigned char head[12] = {0x55, 0x48, 0x89, 0xe5, 0x48, 0x83,
                                               0xe4, 0xf0, 0x48, 0x83, 0xec, 0x20};
        n = test_unwind_put(t, 0, head, 12);
        n = test_unwind_call_handler(t, n);
        static const unsigned char tail[5] = {0x48, 0x89, 0xec, 0x5d, 0xc3};
        n = test_unwind_put(t, n, tail, 5);
        rel = (int32_t)((intptr_t)t - (intptr_t)(fake + 0x1309));
        memcpy(fake + 0x1305, &rel, 4);
    }
    const unsigned t_size = n;
    FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
    FlushInstructionCache(GetCurrentProcess(), fake, 0x2000);
    /* Without entries: both walks stop at the stub (the old one in every case, ours where nothing describes the page). */
    unwind_captures = 0;
    test_unwind_driver((void (*)(void))(fake + 0x1000));
    assert(!test_unwind_reached(test_unwind_frames, test_unwind_got) &&
           test_unwind_holds(test_unwind_frames, test_unwind_got, page, page + 0x10));
    assert(!test_unwind_reached(test_unwind_old, test_unwind_old_got));
    /* With them: S1 a copy of F's frame (no own frame), S2 its own push and allocation over the fragment's and F2's, T its own
     * frame register; each walk reaches the driver; RtlCaptureStackBackTrace still stops at the page. */
    static const unwind_op_t s2_ops[] = {UNWIND_PUSH(1, UW_RBX), UNWIND_ALLOC(5, 0x28)},
                             t_ops[] = {UNWIND_PUSH(1, UW_RBP), UNWIND_FRAME(4, UW_RBP, 0)};
    unwind_entry_t *e1 = unwind_stub_add("test S1", page, s1_size, 0x1005, NULL, 0),
                   *e2 = unwind_stub_add("test S2", page + 0x100, s2_size, 0x1205, s2_ops, 2),
                   *e3 = unwind_stub_add("test T", page + 0x200, t_size, 0, t_ops, 2);
    assert(e1 && e2 && e3 && e1->function == 0x1000 && e2->function == 0x1100 && !e3->function);
    assert(unwind_stub_add("test S1", page, s1_size, 0x1005, NULL, 0) ==
           e1); /* the same again: the same entry */
    assert(e1->info[0] == 2 && e1->info[2] == 2 && e2->info[1] == 5 && e2->info[2] == 2 + 5 &&
           e3->info[3] == UW_RBP); /* S2: the fragment's save in its far form */
    test_unwind_driver((void (*)(void))(fake + 0x1000));
    assert(test_unwind_reached(test_unwind_frames, test_unwind_got) && e1->crossed == 1 && !e1->odd);
    const int old_blind = !test_unwind_reached(test_unwind_old, test_unwind_old_got);
    test_unwind_driver((void (*)(void))(fake + 0x1100));
    assert(test_unwind_reached(test_unwind_frames, test_unwind_got) && e2->crossed == 1 && !e2->odd);
    test_unwind_driver((void (*)(void))(fake + 0x1300));
    assert(test_unwind_reached(test_unwind_frames, test_unwind_got) && e3->crossed == 1 && !e3->odd);
    assert(test_unwind_holds(test_unwind_frames, test_unwind_got, fake + 0x1300,
                             fake + 0x1320)); /* G's frame on the way */
    /* the frames themselves against the image's at the sites, at every call */
    assert(test_unwind_stub_calls(page, s1_size, (void *)test_unwind_handler, 0x1005, 0) == 1);
    test_unwind_pushed = 1u << UW_RBX;
    assert(test_unwind_stub_calls(page + 0x100, s2_size, (void *)test_unwind_handler, 0x1205, 0x30) == 1);
    test_unwind_pushed = 0;
    (void)s1_ret;
    /* The kept unwinds: the same walks again take the stubs' and this program's frames by recipe (F and G, a test's
     * table, stay with the full unwind), give the same frames and the same counts, every walk compared with the full one.
     * T has a frame register: its recipe holds while rbp is as far from rsp as it was. */
    {
        void *first[64];
        const LONG64 hits = unwind_fast_hits, verified = unwind_fast_verified, learned = unwind_fast_learned;
        assert(learned > 0 && unwind_fast_mode == 2);
        test_unwind_driver((void (*)(void))(fake + 0x1000));
        const USHORT got = test_unwind_got;
        memcpy(first, test_unwind_frames, sizeof(first));
        test_unwind_driver((void (*)(void))(fake + 0x1000));
        assert(got && test_unwind_got == got && test_unwind_alike(first, test_unwind_frames, got) &&
               test_unwind_reached(test_unwind_frames, test_unwind_got));
        assert(unwind_fast_hits > hits + 4 && unwind_fast_verified == verified + 2 && !unwind_fast_failures &&
               e1->crossed == 3 && !e1->odd);
        test_unwind_driver((void (*)(void))(fake + 0x1300));
        assert(test_unwind_reached(test_unwind_frames, test_unwind_got) && e3->crossed == 2 && !e3->odd &&
               !unwind_fast_failures);
        unsigned stub_recipes = 0, guarded = 0;
        unwind_fast_t *s1 = NULL;
        for (unsigned i = 0; i < UNWIND_FAST_SLOTS; i++) {
            unwind_fast_t *r = &unwind_fast[i];
            if (!r->rip || r->epoch != unwind_fast_epoch) {
                continue;
            }
            assert(!(r->seq & 1) && r->d >= 8 &&
                   !memcmp(r->code, (const void *)(uintptr_t)r->rip, UNWIND_FAST_CODE));
            if (r->e) {
                ++stub_recipes;
            }
            if (r->e == e1) {
                s1 = r;
            }
            if (r->e == e3) {
                assert(r->guard == 1);
                ++guarded;
            } /* rbp */
            assert(!(r->rip >= (uintptr_t)fake &&
                     r->rip < (uintptr_t)fake + 0x8000)); /* no recipe for a foreign table's code */
        }
        assert(stub_recipes >= 2 && guarded == 1 && s1 && s1->guard == 0xff && s1->d == 0x30 + 8 + 8 &&
               s1->mask == 1u << 3); /* F's frame: rdi back from its push */
        /* A recipe that is wrong (as a changed frame would make it): the comparison gives the full walk's frames, counts it
         * and turns the recipes off. */
        s1->d += 16;
        test_unwind_driver((void (*)(void))(fake + 0x1000));
        assert(unwind_fast_failures == 1 && unwind_fast_mode == 0 && test_unwind_got == got &&
               test_unwind_alike(first, test_unwind_frames, got));
        const LONG64 off_hits = unwind_fast_hits;
        test_unwind_driver((void (*)(void))(fake + 0x1000)); /* off: the full unwind only */
        assert(unwind_fast_hits == off_hits && test_unwind_got == got &&
               test_unwind_alike(first, test_unwind_frames, got));
        {
            char out[512];
            assert(unwind_status(out, sizeof(out)) > 0 && strstr(out, " fast=0 hits=") &&
                   strstr(out, " fast_failures=1 walk_us="));
        }
        s1->d -= 16;
        InterlockedExchange64(&unwind_fast_failures, 0);
        InterlockedExchange(&unwind_fast_mode, 2);
        e1->crossed = 1;
        e3->crossed = 1;
        e1->odd = 0;
        e3->odd = 0; /* as the rows below expect them (the wrong recipe's return was no call's) */
    }
    /* T: called, its rsp at the call unknown to the walk (and rsp,-16): the frame register gives it; check it by the call. */
    /* Refusals: a frame register on both sides, an op out of order, a site without a function. */
    {
        static const unwind_op_t bad[] = {UNWIND_ALLOC(5, 0x28), UNWIND_PUSH(1, UW_RBX)};
        assert(!unwind_stub_add("bad", page + 0x300, 0x20, 0, bad, 2) && !strcmp(unwind_why, "own_codes"));
        assert(!unwind_stub_add("bad", page + 0x300, 0x20, 0x5000, NULL, 0) &&
               !strcmp(unwind_why, "frame_codes"));
    }
    {
        char out[512];
        assert(unwind_status(out, sizeof(out)) > 0 && strstr(out, "entries=") && strstr(out, " odd=0 "));
        assert(unwind_row((unsigned)(e2 - unwind_entries), out, sizeof(out)) > 0 &&
               strstr(out, "name=test S2 added=1 ") &&
               strstr(out, "site=0x1205 function=0x1100 crossed=1 odd=0 info=02050700"));
    }
    /* the audit sees the page and its entries */
    assert(unwind_audit_scan() > 0);
    {
        char out[2048], want_cover[16];
        unsigned row = 0, r = 0;
        while (r < unwind_audit_count && unwind_audit_regions[r].base != page) {
            row += (unsigned)(unwind_audit_regions[r++].size / 256u);
        }
        assert(r < unwind_audit_count && unwind_audit_regions[r].size == 0x1000 &&
               unwind_audit_row(row, out, sizeof(out)) > 0);
        memset(want_cover, "0123456789abcdefghijklmnopqrstuvwxyz"[(e1 - unwind_entries) % 36], 8);
        want_cover[8] = 0;
        const char *c = strstr(out, " cover=");
        assert(strstr(out, " at=0 bytes=48b8") && c && !strncmp(c + 7, want_cover, 8));
    }
    {
        const LONG epoch = unwind_fast_epoch;
        unwind_page_free(page, 0x1000);
        assert(!e1->added && !e2->added && !e3->added);
        assert(unwind_fast_epoch == epoch + 3);
    } /* a new generation with every entry gone: no recipe of the freed page is used again */
    {
        DWORD64 b = 0;
        assert(!RtlLookupFunctionEntry((DWORD64)(uintptr_t)page, &b, NULL));
    }
    /* Records used again for stubs far above their old room take a room above them: from the old one their range would
     * hide the stub registered between the two (Wine's lookup ends at the first range that holds the address). */
    {
        enum { AGAIN = 8, APART = 0x40 };
        void (*const hook)(const unwind_entry_t *, const unwind_op_t *, unsigned, int) = unwind_added_hook;
        unwind_added_hook = NULL; /* these pages hold no stub's code to compare with */
        uintptr_t top = 0;
        for (unsigned i = 0; i < AGAIN; i++) {
            const unwind_entry_t *low = unwind_stub_add("test low", page + APART * i, APART, 0, NULL, 0);
            assert(low && low->info);
            top = (uintptr_t)low->info > top ? (uintptr_t)low->info : top;
        }
        unwind_page_free(page, 0x1000);
        unsigned char *between = NULL, *high = NULL;
        for (uintptr_t at = (top & ~(uintptr_t)0xffff) + 0x100000; !high && at < top + 0x10000000; at += 0x10000) {
            unsigned char *got = VirtualAlloc((void *)at, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
            if (got && !between) {
                between = got;
            } else {
                high = got;
            }
        }
        assert(between && high && between > (unsigned char *)top && high > between);
        for (unsigned i = 0; i < AGAIN; i++) {
            const unwind_entry_t *again = unwind_stub_add("test high", high + APART * i, APART, 0, NULL, 0);
            assert(again && again->info >= again->begin && again->base == (uintptr_t)again->begin);
        }
        assert(unwind_stub_add("test between", between, APART, 0, NULL, 0));
        unwind_page_free(high, 0x1000);
        unwind_page_free(between, 0x1000);
        VirtualFree(high, 0, MEM_RELEASE);
        VirtualFree(between, 0, MEM_RELEASE);
        unwind_added_hook = hook;
    }
    assert(RtlDeleteFunctionTable(table));
    VirtualFree(span, 0, MEM_RELEASE); /* the image and the page */
    image = prior;
    unwind_pdata_rva = prior_rva;
    unwind_pdata_size = prior_size;
    unwind_why = "-";
    assert(!unwind_fast_failures);
    InterlockedExchange(&unwind_fast_mode, prior_fast);
    printf("unwind: walks through jumped-to and called stubs reach their caller with entries, stop at the page without; "
           "RtlCaptureStackBackTrace %s at the page; frame codes flattened over a chain; refusals; kept unwinds (the same frames and counts, a frame register's guard, a wrong recipe caught, a new generation per entry) PASS\n",
           old_blind ? "stops" : "DOES NOT STOP");
}
