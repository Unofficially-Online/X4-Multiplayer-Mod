/* native_gate_order_canon: candidates in id order at the picks, the table comparator by id for wares and macros, native for
 * the rest, both modes, rows, the comparator stub run for real, arming refusals, site CAS/check/restore, the pinned build.
 * native_gate_address_order: the walk, address order, rows, arm/tick sampling. */
static unsigned test_oc_calls;
static uint64_t test_oc_first;
static uint64_t test_oc_pick(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    (void)b;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    (void)g;
    (void)h;
    ++test_oc_calls;
    const unsigned char *begin = *(unsigned char **)a;
    test_oc_first = *(const uint64_t *)(begin + 8);
    return 42;
}
__asm__(".text\n"
        "test_oc_enter:\n push %rbx\n push %rdi\n push %r12\n mov %rdx,%rbx\n mov %r8,%rdi\n jmp *%rcx\n"
        "test_oc_back:\n movzx %al,%eax\n pop %r12\n pop %rdi\n pop %rbx\n ret\n"
        "test_oc_prod1_enter:\n"
        " push %rbx\n push %rbp\n push %rsi\n push %rdi\n push %r12\n"
        " mov 0x50(%rsp),%r12\n"
        " movsd (%r12),%xmm0\n movsd 8(%r12),%xmm1\n"
        " mov %rcx,%rsi\n mov %r9,%rbx\n mov %rdx,%r8\n xor %ecx,%ecx\n"
        " mov $0x1122334455667788,%rax\n mov $0x2233445566778899,%rdx\n"
        " mov $0x33445566778899aa,%r9\n mov $0x445566778899aabb,%r10\n mov $0x5566778899aabbcc,%r11\n"
        " jmp *%rsi\n"
        "test_oc_prod1_back:\n"
        " mov %rax,0x10(%r12)\n mov %rdx,0x18(%r12)\n mov %r8,0x20(%r12)\n"
        " mov %r9,0x28(%r12)\n mov %r10,0x30(%r12)\n mov %r11,0x38(%r12)\n"
        " movsd %xmm1,0x40(%r12)\n"
        " movzx %cl,%eax\n"
        " pop %r12\n pop %rdi\n pop %rsi\n pop %rbp\n pop %rbx\n ret\n"
        "test_oc_prod2_enter:\n"
        " push %rbx\n push %rbp\n push %rsi\n push %rdi\n push %r12\n"
        " mov 0x50(%rsp),%r12\n"
        " movsd (%r12),%xmm0\n movsd 8(%r12),%xmm1\n"
        " mov %rcx,%rsi\n mov %rdx,%r10\n mov %r8,%rbx\n xor %r8d,%r8d\n"
        " mov $0x1122334455667788,%rcx\n mov $0x2233445566778899,%rdx\n"
        " mov $0x33445566778899aa,%r9\n mov $0x5566778899aabbcc,%r11\n"
        " jmp *%rsi\n"
        "test_oc_prod2_back:\n"
        " mov %rcx,0x10(%r12)\n mov %rdx,0x18(%r12)\n mov %r9,0x20(%r12)\n"
        " mov %r10,0x28(%r12)\n mov %r11,0x30(%r12)\n movsd %xmm1,0x40(%r12)\n"
        " movzx %al,%eax\n"
        " pop %r12\n pop %rdi\n pop %rsi\n pop %rbp\n pop %rbx\n ret\n"
        "test_oc_orgsub_enter:\n"
        " push %rbx\n push %rbp\n push %rsi\n push %rdi\n push %r12\n"
        " mov %rcx,%rsi\n"
        " lea 0x19(%rdx),%rbp\n"
        " mov %r8,%r12\n"
        " mov $0x1122334455667788,%rcx\n mov $0x2233445566778899,%rdx\n"
        " mov $0x33445566778899aa,%r8\n mov $0x445566778899aabb,%r9\n"
        " mov $0x5566778899aabbcc,%r10\n mov $0x66778899aabbccdd,%r11\n"
        " jmp *%rsi\n"
        "test_oc_orgsub_back:\n"
        " mov %rbx,0x00(%r12)\n mov %rax,0x08(%r12)\n"
        " mov %rcx,0x10(%r12)\n mov %rdx,0x18(%r12)\n"
        " mov %r8,0x20(%r12)\n mov %r9,0x28(%r12)\n"
        " mov %r10,0x30(%r12)\n mov %r11,0x38(%r12)\n"
        " pop %r12\n pop %rdi\n pop %rsi\n pop %rbp\n pop %rbx\n ret\n");
extern uint64_t test_oc_enter(const void *stub, const void *a, const void *b);
extern char test_oc_back[];
extern uint64_t test_oc_prod1_enter(const void *stub, const void *vec, const void *unused, const void *mod_b,
                                    void *ctx);
extern char test_oc_prod1_back[];
extern uint64_t test_oc_prod2_enter(const void *stub, const void *vec, const void *rbx_end, const void *unused,
                                    void *ctx);
extern char test_oc_prod2_back[];
extern void test_oc_orgsub_enter(const void *stub, void *hdr, void *out);
extern char test_oc_orgsub_back[];
typedef struct {
    unsigned char pad[0x10];
    char sso[16];
    uint64_t size, cap;
} tll_ware;
static void test_order_canon(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 187;
    ui_thread = GetCurrentThreadId();
    oc_row_t *saved_ring = oc_ring;
    oc_ring = VirtualAlloc(NULL, sizeof(oc_row_t) * OC_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(oc_ring);
    oc_rows = 0;
    oc_from = 150;
    oc_to = 200;
    oc_failures = 0;
    oc_picks_seen = oc_moved = oc_less_ware = oc_less_macro = oc_inverted_ware = oc_inverted_macro = 0;
    tll_macro_set(0, "ship_gen_xs_repairdrone_empty_01_a_macro");
    tll_macro_set(1, "ship_gen_xs_cargodrone_empty_01_a_macro");
    tll_macro_set(2, "zz_short");
    /* Candidates in address order repair, cargo, short. 'observe' leaves them and says id order differs. */
    unsigned char candidates[3][0x28];
    memset(candidates, 0, sizeof(candidates));
    for (unsigned i = 0; i < 3; i++) {
        *(const void **)(candidates[i] + 8) = &tll_macros[i];
        candidates[i][0x20] = (unsigned char)(i + 1);
    }
    unsigned char *range[3] = {candidates[0], candidates[0] + 3 * 0x28, NULL};
    oc_native = test_oc_pick;
    test_oc_calls = 0;
    oc_mode = OC_OBSERVE;
    assert(oc_pick(0x5065fe, range, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 && test_oc_calls == 1 &&
           test_oc_first == (uint64_t)(uintptr_t)&tll_macros[0]);
    assert(candidates[0][0x20] == 1 && oc_moved == 1 && oc_rows == 1);
    char out[512];
    assert(oc_row(0, out, sizeof(out)) > 0);
    assert(strstr(out,
                  "tick=187 site=5065fe count=3 moved=1 macros=ship_gen_xs_repairdrone_empty_01_a_macr@") &&
           strstr(out, ",zz_short@"));
    /* 'canonical': sorted whole before the call. */
    oc_mode = OC_CANONICAL;
    assert(oc_pick(0x506638, range, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 &&
           test_oc_first == (uint64_t)(uintptr_t)&tll_macros[1]);
    assert(candidates[0][0x20] == 2 && candidates[1][0x20] == 1 && candidates[2][0x20] == 3 &&
           oc_moved == 2 && oc_rows == 2 && !oc_failures);
    /* Already in order: not moved. One candidate: nothing to do, no row. */
    assert(oc_pick(0x506638, range, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 && oc_moved == 2 &&
           oc_rows == 3);
    assert(oc_row(2, out, sizeof(out)) > 0 && strstr(out, " moved=0 "));
    unsigned char *one[3] = {candidates[0], candidates[0] + 0x28, NULL};
    assert(oc_pick(0x506638, one, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 && oc_rows == 3);
    /* A candidate without an id stops 'canonical', and the pick still runs. */
    *(const void **)(candidates[1] + 8) = NULL;
    assert(oc_pick(0x506638, range, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 && oc_failures == 1 &&
           !strcmp(oc_stage, "name"));
    oc_failures = 0;
    oc_stage = "idle";
    /* Outside the window: counted, no row. */
    *(const void **)(candidates[0] + 8) = &tll_macros[0];
    *(const void **)(candidates[1] + 8) = &tll_macros[1];
    *(const void **)(candidates[2] + 8) = &tll_macros[2];
    stats.issued = 201;
    oc_mode = OC_OBSERVE;
    LONG64 before = oc_rows;
    uint64_t seen = oc_moved;
    assert(oc_pick(0x506638, range, NULL, NULL, NULL, NULL, NULL, NULL, NULL) == 42 && oc_rows == before &&
           oc_moved == seen + 1);
    stats.issued = 187;
    /* The comparator: wares by the id at +0x10, macros by +0x20, ties and everything else by value. */
    static tll_ware ware_low, ware_high;
    memset(&ware_low, 0, sizeof(ware_low));
    memset(&ware_high, 0, sizeof(ware_high));
    /* ware_low has the lower address only if the statics are laid out so: use the pointers as they are. */
    memcpy(ware_low.sso, "zinc", 4);
    ware_low.size = 4;
    ware_low.cap = 15;
    memcpy(ware_high.sso, "alpha", 5);
    ware_high.size = 5;
    ware_high.cap = 15;
    tll_ware *wa = &ware_low, *wb = &ware_high;
    struct {
        int type, pad;
        uint64_t value;
    } a = {OC_TYPE_WARE, 0, (uint64_t)(uintptr_t)wa}, b = {OC_TYPE_WARE, 0, (uint64_t)(uintptr_t)wb};
    int raw = (uintptr_t)wa < (uintptr_t)wb;
    oc_mode = OC_OBSERVE;
    oc_less_ware = oc_inverted_ware = oc_inverted_macro = 0;
    assert((int)oc_less((unsigned char *)&a, (unsigned char *)&b) == raw && oc_less_ware == 1);
    assert(oc_inverted_ware == (raw ? 1u : 0u) && !oc_inverted_macro);
    oc_mode = OC_CANONICAL;
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 0); /* zinc after alpha */
    assert(oc_less((unsigned char *)&b, (unsigned char *)&a) == 1);
    assert(oc_less((unsigned char *)&a, (unsigned char *)&a) == 0);
    a.type = b.type = OC_TYPE_MACRO;
    a.value = (uint64_t)(uintptr_t)&tll_macros[0];
    b.value = (uint64_t)(uintptr_t)&tll_macros[1];
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 0 &&
           oc_less((unsigned char *)&b, (unsigned char *)&a) == 1); /* repair after cargo */
    /* Faction (type 0x49) shares ware's +0x10 std::string ID layout. */
    a.type = b.type = OC_TYPE_FACTION;
    a.value = (uint64_t)(uintptr_t)wa;
    b.value = (uint64_t)(uintptr_t)wb;
    oc_mode = OC_OBSERVE;
    assert((int)oc_less((unsigned char *)&a, (unsigned char *)&b) == raw);
    oc_mode = OC_CANONICAL;
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 0 &&
           oc_less((unsigned char *)&b, (unsigned char *)&a) == 1);
    assert(oc_less((unsigned char *)&a, (unsigned char *)&a) == 0);
    a.type = b.type = 0xa;
    a.value = 7;
    b.value = 9;
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 1 &&
           oc_less((unsigned char *)&b, (unsigned char *)&a) == 0);
    /* No id (or a null value): as native, without touching the pointer. */
    a.type = b.type = OC_TYPE_WARE;
    a.value = 0;
    b.value = (uint64_t)(uintptr_t)wb;
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 1 &&
           oc_less((unsigned char *)&b, (unsigned char *)&a) == 0);
    /* The same id on two objects: as native. */
    tll_ware twin = ware_high;
    a.value = (uint64_t)(uintptr_t)&twin;
    b.value = (uint64_t)(uintptr_t)wb;
    assert((int)oc_less((unsigned char *)&a, (unsigned char *)&b) == ((uintptr_t)&twin < (uintptr_t)wb));
    /* A prefix sorts first. */
    tll_ware shorter;
    memset(&shorter, 0, sizeof(shorter));
    memcpy(shorter.sso, "alp", 3);
    shorter.size = 3;
    shorter.cap = 15;
    a.value = (uint64_t)(uintptr_t)&shorter;
    assert(oc_less((unsigned char *)&a, (unsigned char *)&b) == 1 &&
           oc_less((unsigned char *)&b, (unsigned char *)&a) == 0);
    /* The comparator's stub, run for real: values in rbx and rdi, the answer in al at the exit. */
    unsigned char *page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(page);
    oc_write_less_stub(page, test_oc_back);
    DWORD old, ignored;
    assert(VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &old));
    FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
    a.value = (uint64_t)(uintptr_t)wa;
    b.value = (uint64_t)(uintptr_t)wb;
    assert(test_oc_enter(page, &b, &a) == 1 && test_oc_enter(page, &a, &b) == 0);
    /* PatchUniverse local std::set<U::Component*> canonicalisation by ascending Component::runtime_id. */
    {
        struct {
            uint64_t vtable, rid;
        } comps[3] = {{0, 300}, {0, 100}, {0, 200}};
        unsigned char nodes[3][0x28];
        unsigned char hdr[0x30];
        memset(nodes, 0, sizeof(nodes));
        memset(hdr, 0, sizeof(hdr));
        /* Build valid balanced RB-tree in pointer order: root = nodes[1](100), left = nodes[0](300), right = nodes[2](200). */
        *(void **)(nodes[0] + 0x00) = nodes[1];
        *(void **)(nodes[0] + 0x20) = &comps[0];
        *(void **)(nodes[1] + 0x00) = hdr;
        *(void **)(nodes[1] + 0x08) = nodes[0];
        *(void **)(nodes[1] + 0x10) = nodes[2];
        *(void **)(nodes[1] + 0x20) = &comps[1];
        *(void **)(nodes[2] + 0x00) = nodes[1];
        *(void **)(nodes[2] + 0x20) = &comps[2];
        *(void **)(hdr + 0x08) = nodes[1];
        *(void **)(hdr + 0x20) = nodes[0];
        *(uint64_t *)(hdr + 0x28) = 3;
        oc_mode = OC_CANONICAL;
        oc_patch_canon_set(hdr);
        /* Relinked right-leaning chain: nodes[1](100) -> nodes[2](200) -> nodes[0](300). */
        assert(*(void **)(hdr + 0x08) == nodes[1] && *(void **)(hdr + 0x20) == nodes[1]);
        assert(*(void **)(nodes[1] + 0x00) == hdr && *(void **)(nodes[1] + 0x08) == NULL &&
               *(void **)(nodes[1] + 0x10) == nodes[2]);
        assert(*(void **)(nodes[2] + 0x00) == nodes[1] && *(void **)(nodes[2] + 0x08) == NULL &&
               *(void **)(nodes[2] + 0x10) == nodes[0]);
        assert(*(void **)(nodes[0] + 0x00) == nodes[2] && *(void **)(nodes[0] + 0x08) == NULL &&
               *(void **)(nodes[0] + 0x10) == NULL);
    }
    /* UpdateProduction equal-time tie-breaker stubs (Site 1 -> cl, Site 2 -> al) run for real. */
    {
        struct {
            uint64_t vtable, id;
        } mods[2] = {{0, 0x77001}, {0, 0x77002}};
        /* Give lower-address mods[0] a higher runtime id (and in canonical mode, higher portable key)
         * than mods[1], inverting raw pointer order. */
        mods[0].id = 0x900020;
        mods[1].id = 0x900010;
        struct {
            const void *mod;
            double time;
        } vec[1] = {{&mods[0], 100.0}};
        struct {
            const void *mod;
            double time;
        } popped[1] = {{&mods[1], 100.0}};
        struct {
            double t0, t1;
            uint64_t r0, r1, r2, r3, r4, r5;
            double xmm1_after;
        } ctx;
        assert(VirtualProtect(page, 0x1000, PAGE_READWRITE, &old));
        oc_prod_write_stub(page + 0x100, test_oc_prod1_back, 0);
        oc_prod_write_stub(page + 0x200, test_oc_prod2_back, 1);
        assert(VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &ignored));
        FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
        oc_mode = OC_CANONICAL;
        /* Fast path: t0 > t1 -> 1; t0 < t1 -> 0; NaN -> 0. */
        memset(&ctx, 0, sizeof(ctx));
        ctx.t0 = 200.0;
        ctx.t1 = 100.0;
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[1], &ctx) == 1);
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 1);
        ctx.t0 = 50.0;
        ctx.t1 = 100.0;
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[1], &ctx) == 0);
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 0);
        ctx.t0 = __builtin_nan("");
        ctx.t1 = 100.0;
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[1], &ctx) == 0);
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 0);
        /* Equal-time tie path: mods[0] has lower addr than mods[1] but higher id -> canonical returns 1. */
        memset(&ctx, 0, sizeof(ctx));
        ctx.t0 = 100.0;
        ctx.t1 = 100.0;
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[1], &ctx) == 1);
        assert(ctx.r0 == 0x1122334455667788ull && ctx.r1 == 0x2233445566778899ull &&
               ctx.r2 == (uint64_t)(uintptr_t)vec && ctx.r3 == 0x33445566778899aaull &&
               ctx.r4 == 0x445566778899aabbull && ctx.r5 == 0x5566778899aabbccull &&
               ctx.xmm1_after == 100.0);
        memset(&ctx, 0, sizeof(ctx));
        ctx.t0 = 100.0;
        ctx.t1 = 100.0;
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 1);
        assert(ctx.r0 == 0x1122334455667788ull && ctx.r1 == 0x2233445566778899ull &&
               ctx.r2 == 0x33445566778899aaull && ctx.r3 == (uint64_t)(uintptr_t)vec &&
               ctx.r4 == 0x5566778899aabbccull && ctx.xmm1_after == 100.0);
        /* Reverse direction: mods[1] vs mods[0] -> 0; observe mode falls back to pointer order (0). */
        vec[0].mod = &mods[1];
        popped[0].mod = &mods[0];
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[0], &ctx) == 0);
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 0);
        vec[0].mod = &mods[0];
        popped[0].mod = &mods[1];
        oc_mode = OC_OBSERVE;
        assert(test_oc_prod1_enter(page + 0x100, vec, NULL, &mods[1], &ctx) == 0);
        assert(test_oc_prod2_enter(page + 0x200, vec, popped + 1, NULL, &ctx) == 0);
        oc_mode = OC_CANONICAL;
    }
    /* JobEngine::OrganiseSubordinates RB-tree canonicalization stub & hash/string tie-breaker. */
    {
        typedef struct {
            uint64_t vtable;
            uint64_t id_hash;
            union {
                char sso[16];
                const char *ptr;
            } str;
            uint64_t size;
            uint64_t cap;
        } test_oc_job_t;
        typedef struct {
            void *parent, *left, *right;
            uint64_t color;
            void *job;
            uint32_t missing, pad;
        } test_oc_node_t;
        typedef struct {
            void *parent, *root, *right;
            uint64_t pad18;
            void *first;
            uint64_t count;
            uint64_t pad30;
            void *slabs;
        } test_oc_hdr_t;
        static const char heap_b[] = "boron_carrier_escort_l_flagship";
        static const char heap_a[] = "boron_aaa_long_colliding_job_id";
        test_oc_job_t jobs[5];
        memset(jobs, 0, sizeof(jobs));
        /* jobs[0]..jobs[4] placed in non-canonical order with both distinct hashes and a 3-way hash tie
         * spanning SSO (<16) and heap (>=16) MSVC std::string layouts. */
        jobs[0].id_hash = 0x9000ULL;
        memcpy(jobs[0].str.sso, "zeta", 4);
        jobs[0].size = 4;
        jobs[0].cap = 15;
        jobs[1].id_hash = 0x2000ULL;
        jobs[1].str.ptr = heap_b;
        jobs[1].size = sizeof(heap_b) - 1;
        jobs[1].cap = 47;
        jobs[2].id_hash = 0x2000ULL;
        memcpy(jobs[2].str.sso, "boron_mid", 9);
        jobs[2].size = 9;
        jobs[2].cap = 15;
        jobs[3].id_hash = 0x2000ULL;
        jobs[3].str.ptr = heap_a;
        jobs[3].size = sizeof(heap_a) - 1;
        jobs[3].cap = 47;
        jobs[4].id_hash = 0x1000ULL;
        memcpy(jobs[4].str.sso, "first", 5);
        jobs[4].size = 5;
        jobs[4].cap = 15;
        /* Build a balanced 6-node RB-tree (5 jobs + 1 NULL job) in arbitrary pointer order:
         * in-order before canon: nodes[0](9000), nodes[1](2000,heap_b), nodes[5](NULL),
         *                        nodes[2](2000,sso "boron_mid"), nodes[3](2000,heap_a), nodes[4](1000). */
        test_oc_hdr_t hdr;
        test_oc_node_t nodes[6];
        memset(&hdr, 0, sizeof(hdr));
        memset(nodes, 0, sizeof(nodes));
        for (unsigned i = 0; i < 5; i++) {
            nodes[i].job = &jobs[i];
            nodes[i].missing = i + 1;
        }
        nodes[5].job = NULL;
        nodes[5].missing = 99;
        /* Tree structure: root = nodes[2]; left = nodes[1] (L=nodes[0], R=nodes[5]); right = nodes[3] (R=nodes[4]). */
        hdr.root = &nodes[2];
        hdr.first = &nodes[0];
        hdr.count = 6;
        hdr.slabs = (void *)0xdeadbeefULL;
        nodes[2].parent = &hdr;
        nodes[2].left = &nodes[1];
        nodes[2].right = &nodes[3];
        nodes[1].parent = &nodes[2];
        nodes[1].left = &nodes[0];
        nodes[1].right = &nodes[5];
        nodes[0].parent = &nodes[1];
        nodes[5].parent = &nodes[1];
        nodes[3].parent = &nodes[2];
        nodes[3].right = &nodes[4];
        nodes[4].parent = &nodes[3];
        /* Observe mode leaves tree untouched. */
        oc_mode = OC_OBSERVE;
        oc_orgsub_canon_map(&hdr);
        assert(hdr.first == &nodes[0] && hdr.root == &nodes[2]);
        /* Canonical mode through the real emitted machine-code stub! */
        assert(VirtualProtect(page, 0x1000, PAGE_READWRITE, &old));
        oc_orgsub_write_stub(page + OC_STUB_ORGSUB, test_oc_orgsub_back);
        assert(VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &ignored));
        FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
        uint64_t regs[8];
        memset(regs, 0, sizeof(regs));
        oc_mode = OC_CANONICAL;
        test_oc_orgsub_enter(page + OC_STUB_ORGSUB, &hdr, regs);
        /* Verify reloaded rbx = hdr.first, rax = &hdr, preserved volatile regs, and intact slab pointer. */
        assert(regs[0] == (uint64_t)(uintptr_t)&nodes[4] && regs[1] == (uint64_t)(uintptr_t)&hdr);
        assert(regs[2] == 0x1122334455667788ULL && regs[3] == 0x2233445566778899ULL &&
               regs[4] == 0x33445566778899aaULL && regs[5] == 0x445566778899aabbULL &&
               regs[6] == 0x5566778899aabbccULL && regs[7] == 0x66778899aabbccddULL);
        assert(hdr.slabs == (void *)0xdeadbeefULL && hdr.count == 6);
        /* Expected sorted order:
         * 0: nodes[4] (0x1000)
         * 1: nodes[3] (0x2000, "boron_aaa_long_colliding_job_id")
         * 2: nodes[1] (0x2000, "boron_carrier_escort_l_flagship")
         * 3: nodes[2] (0x2000, "boron_mid")
         * 4: nodes[0] (0x9000, "zeta")
         * 5: nodes[5] (NULL job) */
        test_oc_node_t *want[6] = {&nodes[4], &nodes[3], &nodes[1], &nodes[2], &nodes[0], &nodes[5]};
        /* Walk with X4's exact successor algorithm to confirm termination at &hdr. */
        unsigned char *cur = (unsigned char *)hdr.first;
        for (unsigned i = 0; i < 6; i++) {
            assert(cur == (unsigned char *)want[i]);
            assert(((test_oc_node_t *)cur)->left == NULL);
            unsigned char *right = (unsigned char *)((test_oc_node_t *)cur)->right;
            if (right) {
                cur = right;
            } else {
                unsigned char *child = cur;
                unsigned char *parent = (unsigned char *)((test_oc_node_t *)child)->parent;
                while (*(unsigned char **)(parent + 0x08) != child) {
                    child = parent;
                    parent = *(unsigned char **)child;
                }
                cur = parent;
            }
        }
        assert(cur == (unsigned char *)&hdr);
    }
    VirtualFree(page, 0, MEM_RELEASE);
    assert(oc_status(out, sizeof(out)) > 0 && strstr(out, "mode=canonical frame=187 ") &&
           strstr(out, " window=150-200 ") && strstr(out, " orgsub="));
    /* Arming refusals (mode and window first, then the zero image). */
    oc_installed = 0;
    oc_mode = OC_OFF;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    oc_stage = "idle";
    assert(!oc_arm(7) && !strcmp(oc_stage, "mode"));
    assert(!oc_window(0, 10) && !oc_window(10, 5) && !oc_window(1, 700) && oc_window(150, 200) &&
           oc_from == 150);
    assert(!oc_arm(OC_OBSERVE) && !strcmp(oc_stage, "pins") && !oc_installed);
    /* Site CAS, ownership and restore on the plain image. */
    unsigned char *saved_page = oc_page;
    oc_page = oc_alloc_page();
    assert(oc_page);
    for (unsigned i = 0; i < OC_PICKS; i++) {
        X4P(oc_picks[i].site)[0] = 0xe8;
        int32_t d = oc_pick_rel(i, X4P(OC_TARGET));
        memcpy(X4P(oc_picks[i].site) + 1, &d, 4);
        assert(oc_pick_state(i) == 0);
    }
    memcpy(X4P(OC_LESS_SITE), oc_less_orig, OC_LESS_SIZE);
    assert(oc_less_state() == 0);
    assert(VirtualProtect(oc_page, 0x1000, PAGE_READWRITE, &old));
    oc_write_code();
    assert(VirtualProtect(oc_page, 0x1000, PAGE_EXECUTE_READ, &ignored));
    for (unsigned i = 0; i < OC_PICKS; i++) {
        assert(oc_pick_cas(i, oc_pick_rel(i, X4P(OC_TARGET)), oc_pick_rel(i, oc_page + OC_STUB_PICK)) &&
               oc_pick_state(i) == 1);
        oc_done |= 1u << i;
    }
    unsigned char patch[5] = {0xe9};
    int32_t rel = oc_less_rel();
    memcpy(patch + 1, &rel, 4);
    assert(view_cas_bytes(OC_LESS_SITE, oc_less_orig, patch, 5) && oc_less_state() == 1);
    oc_done |= 1u << OC_PICKS;
    oc_installed = 1;
    oc_mode = OC_CANONICAL;
    assert(oc_owned());
    X4P(oc_picks[1].site + 2)[0] ^= 1;
    assert(oc_pick_state(1) < 0 && !oc_owned());
    X4P(oc_picks[1].site + 2)[0] ^= 1;
    assert(oc_owned());
    X4P(OC_LESS_SITE + 2)[0] ^= 1;
    assert(oc_less_state() < 0 && !oc_owned());
    X4P(OC_LESS_SITE + 2)[0] ^= 1;
    assert(oc_owned());
    X4P(OC_LESS_SITE + 6)[0] ^= 1;
    assert(oc_less_state() < 0);
    X4P(OC_LESS_SITE + 6)[0] ^= 1;
    oc_restore();
    assert(!oc_installed && oc_restored && !oc_done && oc_mode == OC_OFF);
    for (unsigned i = 0; i < OC_PICKS; i++) {
        assert(oc_pick_state(i) == 0);
        memset(X4P(oc_picks[i].site), 0, 5);
    }
    assert(oc_less_state() == 0);
    memset(X4P(OC_LESS_SITE), 0, OC_LESS_SIZE);
    VirtualFree(oc_page, 0, MEM_RELEASE);
    oc_page = saved_page;
    oc_native = NULL;
    oc_restored = 0;
    oc_stage = "idle";
    oc_from = oc_to = 0;
    VirtualFree(oc_ring, 0, MEM_RELEASE);
    oc_ring = saved_ring;
    oc_rows = 0;
    oc_failures = 0;
    /* Address order: a map of three, ids listed by the objects' addresses, not by the tree. */
    static unsigned char objects[3][16];
    tll_map map;
    tll_node na, nb, nc;
    tll_map3(&map, &na, &nb, &nc);
    na.key = (const void *)(uintptr_t)0xaaaa;
    nb.key = (const void *)(uintptr_t)0xbbbb;
    nc.key = (const void *)(uintptr_t)0xcccc;
    /* The tree in id order a,b,c; the objects in address order c,a,b. */
    *(uint64_t *)&na.a28 = (uint64_t)(uintptr_t)&objects[1];
    *(uint64_t *)&nb.a28 = (uint64_t)(uintptr_t)&objects[2];
    *(uint64_t *)&nc.a28 = (uint64_t)(uintptr_t)&objects[0];
    ao_entry_t entries[8];
    int partial = 1;
    assert(ao_walk((const unsigned char *)&map, entries, 8, &partial) == 3 && !partial);
    assert(entries[0].id == 0xaaaa && entries[1].id == 0xbbbb && entries[2].id == 0xcccc);
    size_t got = ao_walk((const unsigned char *)&map, entries, 2, &partial);
    assert(got == 2 && partial);
    ao_row_t *saved_ao = ao_ring;
    ao_ring = VirtualAlloc(NULL, sizeof(ao_row_t) * AO_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(ao_ring);
    ao_rows = 0;
    ao_sample_map(1, 0, (const unsigned char *)&map);
    assert(ao_rows == 1 && ao_totals[1][0] == 3 && ao_row(0, out, sizeof(out)) > 0);
    assert(strstr(out, "when=tick kind=macro total=3 part=0 partial=0 at=") &&
           strstr(out, " ids=0000cccc,0000aaaa,0000bbbb"));
    /* Many ids: split over rows; an empty map still says so. */
    ao_entry_t *lots = malloc(sizeof(ao_entry_t) * 70);
    assert(lots);
    for (unsigned i = 0; i < 70; i++) {
        lots[i].address = i;
        lots[i].id = i;
    }
    ao_rows = 0;
    ao_emit(0, 1, lots, 70, 0);
    assert(ao_rows == 3 && ao_row(2, out, sizeof(out)) > 0 &&
           strstr(out, "when=arm kind=ware total=70 part=2 partial=0 at=40 ids=00000040,"));
    free(lots);
    ao_rows = 0;
    ao_emit(0, 0, NULL, 0, 0);
    assert(ao_rows == 1 && ao_row(0, out, sizeof(out)) > 0 && strstr(out, "total=0 part=0"));
    /* Arming: a tick in range, before the first frame; the sample at the tick once. */
    ao_armed = 0;
    ao_stage = "idle";
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    assert(!ao_arm(0) && !strcmp(ao_stage, "tick") && !ao_arm(18001));
    assert(ao_arm(150) && ao_armed && ao_tick == 150 && ao_arm(150) && !ao_arm(151));
    boot_phase = 3;
    stats.issued = 149;
    ao_on_tick();
    assert(!ao_sampled);
    /* Another thread does not sample; the drain's thread does, once. */
    stats.issued = 150;
    ui_thread = GetCurrentThreadId() + 1;
    ao_on_tick();
    assert(!ao_sampled);
    ui_thread = GetCurrentThreadId();
    ao_on_tick();
    assert(ao_sampled && !strcmp(ao_stage, "sampled"));
    ao_stage = "again";
    ao_on_tick();
    assert(!strcmp(ao_stage, "again"));
    ao_stage = "sampled";
    assert(ao_status(out, sizeof(out)) > 0 && strstr(out, "armed=1 frame=150 tick=150 sampled=1 "));
    ao_armed = 0;
    ao_sampled = 0;
    ao_stage = "idle";
    ao_tick = 0;
    ao_rows = 0;
    memset(ao_totals, 0, sizeof(ao_totals));
    VirtualFree(ao_ring, 0, MEM_RELEASE);
    ao_ring = saved_ao;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("order canon picks/comparator/rows/stub/arm/site and address order tests PASS\n");
}
static void test_order_canon_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    unsigned char *saved_page = oc_page;
    oc_page = NULL;
    assert(oc_pins());
    assert(oc_prod_site_state(0) == 0 && oc_prod_site_state(1) == 0);
    assert(oc_patch_site_state() == 0);
    assert(oc_orgsub_site_state() == 0);
    /* U::Job base constructor (0xf26950) writes FNV-1a id_hash to [r14+8] and std::string id at [r14+0x10]. */
    assert(!memcmp(X4P(0xf269c7), "\x49\x89\x46\x08\x49\x8d\x4e\x10", 8));
    /* The comparator's dispatch: types 0x47, 0x49 and 0x50 reach the unsigned compare; its epilogue reads al only. */
    {
        static const int types[3] = {OC_TYPE_WARE, OC_TYPE_FACTION, OC_TYPE_MACRO};
        for (unsigned i = 0; i < 3; i++) {
            unsigned char k = X4P(0xccab14 + types[i])[0];
            assert(x4_rva900(*(uint32_t *)(X4P(0xccaad8) + 4u * k)) == OC_LESS_SITE);
        }
    }
    assert(!memcmp(X4P(OC_LESS_BACK), "\x48\x8b\x5c\x24\x60\x48\x8b\x74\x24\x68\x48\x83\xc4\x50\x5f\xc3",
                   16));
    /* A ware script value becomes the ware (FindTradeOffer collects type 0x47 as wares), a macro value comes from the macro database. */
    assert(!memcmp(X4P(0xb8f4b8), "\x83\xf9\x47\x75", 4));
    /* The ware id at +0x10, the databases at their globals (GetWareData 0x281457, macro lookup 0xa2f119). */
    assert(!memcmp(X4P(0x3cf3d2), "\x48\x83\xc2\x10\x48\x83\x7a\x18\x10", 9));
    assert(X4P(0x281457)[0] == 0x48 && X4REL(0x28145eu, *(int32_t *)(X4P(0x28145a))) == AO_WARE_DB &&
           !memcmp(X4P(0x28145e), "\x48\x83\xc2\x10", 4));
    assert(!memcmp(X4P(0xa2f119), "\x4c\x8d\x59\x40", 4) && !memcmp(X4P(0xa2f1a3), "\x48\x8b\x51\x28", 4));
    /* The macro database global is what a macro lookup is called with (0x429da6, 0x429dc7). */
    assert(X4REL(0x429dadu, *(int32_t *)(X4P(0x429da9))) == AO_MACRO_DB && X4P(0x429dc7)[0] == 0xe8 &&
           X4REL(0x429dccu, *(int32_t *)(X4P(0x429dc8))) == 0xa2f050u);
    /* The candidates' source: GetEquipmentWares sorts by address (0x436ab7) and 0x4bd9d0 calls it. */
    assert(X4P(0x436ab7)[0] == 0xe8 && X4REL(0x436abcu, *(int32_t *)(X4P(0x436ab8))) == 0x316f60u &&
           X4P(0x4bda25)[0] == 0xe8 && X4REL(0x4bda2au, *(int32_t *)(X4P(0x4bda26))) == 0x4354e0u);
    X4P(oc_picks[3].site - 4)[0] ^= 1;
    assert(!oc_pins());
    X4P(oc_picks[3].site - 4)[0] ^= 1;
    assert(oc_pins());
    X4P(OC_LESS_SITE + 1)[0] ^= 1;
    assert(!oc_pins());
    X4P(OC_LESS_SITE + 1)[0] ^= 1;
    assert(oc_pins());
    oc_page = saved_page;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("order canon pick sites, comparator dispatch, ware id and databases verified");
}
