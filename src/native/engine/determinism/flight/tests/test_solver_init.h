/* Solver init tests (determinism/flight/solver_init.h).
 * Synthetic: the site table is sorted, found by call, each allocation call inside its window. A fake image
 * runs a site as X4 does, through the site's thunk and the allocation stub to a stand-in allocator: it gets
 * all five arguments, the block comes back filled with the mode's byte ('verify': not at all) before X4's
 * inline store, and the constructor gets the block. Another requested size is left alone (other_size). An
 * in-place solver call goes through the constructor stub with its registers and return address; it is filled.
 * Also the family mask, measure rows, both kinds of site state, the original-byte view and the page check.
 * Native image (X4.exe mapped): every site holds its original calls and pinned window, also patched. X4's
 * constructor leaves 24,126 bytes unset over two fills; through the C halves the solvers are byte-equal. */
#include "determinism/flight/tests/test_tow_state.h"
#include "determinism/flight/tests/test_pickup_state.h"
#include "determinism/flight/tests/test_nav_set.h"
static unsigned char *tsi_block;
static uint64_t tsi_args[4];
static unsigned tsi_calls;
__attribute__((used)) float tsi_xmm_seen[4];
__attribute__((used)) uint64_t tsi_ret_seen;
typedef void *(*tsi_site_fn)(void *, uint64_t, uint64_t, uint64_t);
/* the constructor stand-in: rcx, rdx, r8, r9 as integers */
__attribute__((used)) void *tsi_ctor_body(void *self, uint64_t b, uint64_t c, uint64_t d) {
    ++tsi_calls;
    tsi_block = self;
    tsi_args[0] = (uint64_t)(uintptr_t)self;
    tsi_args[1] = b;
    tsi_args[2] = c;
    tsi_args[3] = d;
    return (unsigned char *)self + 8;
}
/* reads xmm0..xmm3 and its return address first (a float argument is in xmm0..xmm3 of the call; the return
 * address shows the stack the constructor got is the call's), then hands on to the body */
__attribute__((naked)) static void tsi_ctor(void) {
    __asm__("movss %xmm0,tsi_xmm_seen(%rip); movss %xmm1,tsi_xmm_seen+4(%rip); movss %xmm2,tsi_xmm_seen+8(%rip); "
            "movss %xmm3,tsi_xmm_seen+12(%rip); movq (%rsp),%rax; movq %rax,tsi_ret_seen(%rip); jmp tsi_ctor_body");
}
static void *tsi_test_ctor(uint32_t ctor) {
    (void)ctor;
    return (void *)tsi_ctor;
}
typedef void *(*tsi_float_fn)(void *, float, float, float);
/* the allocator stand-in: X4's five arguments (size, three pointers, the alignment on the stack) */
static unsigned char *tsi_alloc_block;
static uint64_t tsi_alloc_args[5];
static unsigned tsi_allocs;
static void *tsi_alloc(size_t n, uint64_t a, uint64_t b, uint64_t c, uint32_t align) {
    ++tsi_allocs;
    tsi_alloc_args[0] = n;
    tsi_alloc_args[1] = a;
    tsi_alloc_args[2] = b;
    tsi_alloc_args[3] = c;
    tsi_alloc_args[4] = align;
    return tsi_alloc_block;
}
typedef void *(*tsi_entry_fn)(size_t, uint64_t, uint64_t, uint64_t, uint32_t);
static void tsi_jump(unsigned char *at, void *to) {
    at[0] = 0x48;
    at[1] = 0xb8;
    memcpy(at + 2, &to, 8);
    at[10] = 0xff;
    at[11] = 0xe0;
} /* mov rax,to; jmp rax */
static void test_solver_init(void) {
    test_tow_state();
    test_pickup_state();
    test_nav_set();
    for (unsigned i = 1; i < SINIT_SITES; i++) {
        assert(sinit_sites[i - 1].call < sinit_sites[i].call);
    }
    unsigned inplace = 0, inline_sites = 0;
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        assert(sinit_find(sinit_sites[i].call) == (int)i &&
               sinit_sites[i].window + sinit_sites[i].wsize == sinit_sites[i].call + 5u);
        assert(sinit_sites[i].size >= 0x10 && sinit_sites[i].cat < SINIT_CATS);
        if (!sinit_sites[i].alloc) {
            ++inplace;
            assert(sinit_sites[i].ctor == SINIT_SOLVER);
            continue;
        }
        if (!sinit_sites[i].ctor) {
            ++inline_sites;
            assert(sinit_sites[i].cat == 7 && sinit_sites[i].alloc == sinit_sites[i].call);
            continue;
        } /* built inline */
        assert(sinit_sites[i].cat != 7 && sinit_sites[i].alloc >= sinit_sites[i].window &&
               sinit_sites[i].alloc + 5u <= sinit_sites[i].call);
    }
    assert(inplace == 3 && inline_sites > 1500);
    {
        const int k = sinit_find(0x517009u);
        assert(k >= 0 && sinit_sites[k].size == 0xc0 && !sinit_sites[k].ctor);
    } /* the kill path's controller */
    assert(sinit_find(sinit_sites[0].call - 1) < 0 && sinit_find(0) < 0);
    {
        unsigned solvers = 0;
        for (unsigned i = 0; i < SINIT_SITES; i++) {
            solvers += sinit_sites[i].ctor == SINIT_SOLVER && sinit_sites[i].size == SINIT_SOLVER_BYTES;
        }
        assert(solvers == 4);
    }
    /* a fake image: the allocator stand-in at X4's allocator, the constructor stand-in at the solver's
     * constructor; at the Agent solver's site its allocation call, 'mov rcx, rax', an inline store, nops, the
     * constructor call and an epilogue; an entry before it gives the frame X4's code has (the fifth argument
     * at [rsp+0x20] at the allocation) */
    /* the image and the stub page 48 MB into it in one reservation made here, so the page never depends on
     * what earlier tests left in the address space */
    unsigned char *const span =
            VirtualAlloc(NULL, 0x3000000u + SINIT_PAGE_BYTES, MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(span);
    unsigned char *fake = VirtualAlloc(span, 0x2000000u, MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(fake == span);
    unsigned char *saved_image = image, *saved_page = sinit_page;
    image = fake;
    sinit_test_image = fake;
    sinit_test_ctor = tsi_test_ctor;
    tsi_jump(fake + SINIT_ALLOCATOR, (void *)tsi_alloc);
    tsi_jump(fake + SINIT_SOLVER, (void *)tsi_ctor);
    const int s = sinit_find(0xe9603cu);
    assert(s >= 0 && sinit_sites[s].size == SINIT_SOLVER_BYTES && sinit_sites[s].alloc == 0xe96023u);
    const uint32_t alloc = sinit_sites[s].alloc, call = sinit_sites[s].call;
    sinit_page = VirtualAlloc(fake + 0x3000000u, SINIT_PAGE_BYTES, MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(sinit_page);
    sinit_write_page(sinit_page, sinit_page);
    assert(sinit_page_owned());
    {
        const unsigned char *t = sinit_thunk((unsigned)s);
        uint32_t k;
        int32_t d;
        memcpy(&k, t + 2, 4);
        memcpy(&d, t + 7, 4);
        assert(t[0] == 0x41 && t[1] == 0xbb && k == (uint32_t)s && t[6] == 0xe9 &&
               t + 11 + d == sinit_page + SINIT_ALLOC_STUB);
    }
    {
        unsigned char *e = fake + 0x100;
        static const unsigned char head[] = {0x48, 0x83, 0xec, 0x38, 0x48, 0x8b, 0x44, 0x24,
                                             0x60, 0x48, 0x89, 0x44, 0x24, 0x20, 0xe9};
        memcpy(e, head, sizeof(head));
        const int32_t j = (int32_t)((intptr_t)(fake + alloc) - (intptr_t)(e + sizeof(head) + 4));
        memcpy(e + sizeof(head), &j, 4);
        fake[alloc] = 0xe8;
        const int32_t a = sinit_rel_at(alloc, sinit_thunk((unsigned)s));
        memcpy(fake + alloc + 1, &a, 4);
        memset(fake + alloc + 5, 0x90, call - (alloc + 5));
        static const unsigned char body[] = {
                0x48, 0x89, 0xc1, 0xc7, 0x40,
                0x08, 0x78, 0x56, 0x34, 0x12}; /* mov rcx,rax; mov dword [rax+8],0x12345678 */
        assert(call - (alloc + 5) >= sizeof(body));
        memcpy(fake + alloc + 5, body, sizeof(body));
        fake[call] = 0xe8;
        const int32_t c = sinit_rel((unsigned)s, fake + SINIT_SOLVER);
        memcpy(fake + call + 1, &c, 4); /* the original call */
        static const unsigned char tail[] = {0x48, 0x83, 0xc4, 0x38, 0xc3};
        memcpy(fake + call + 5, tail, sizeof(tail));
    }
    sinit_installed[s] = 1;
    assert(sinit_call_state((unsigned)s) == 1);
    unsigned char *block = _aligned_malloc(SINIT_SOLVER_BYTES + 64, 64),
                  *other = _aligned_malloc(SINIT_SOLVER_BYTES + 64, 64);
    assert(block && other);
    tsi_alloc_block = block;
    /* the whole site, as X4 runs it: every mode and slot */
    for (int mode = SINIT_ZERO; mode <= SINIT_VERIFY; mode++) {
        for (unsigned slot = 1; slot <= 2; slot++) {
            sinit_mode = mode;
            sinit_fill_byte = sinit_slot_fill(mode, slot);
            sinit_pending_n = 0;
            memset((void *)sinit_site_seen, 0, sizeof(sinit_site_seen));
            const int fills = mode != SINIT_VERIFY;
            const unsigned char want = !fills                                                     ? 0x3c
                                       : mode == SINIT_ZERO || (mode == SINIT_CROSS && slot == 1) ? 0
                                                                                                  : 0xa5;
            memset(block, 0x3c, SINIT_SOLVER_BYTES + 64);
            tsi_calls = 0;
            tsi_allocs = 0;
            tsi_ret_seen = 0;
            const LONG allocs = sinit_site_allocs[s];
            const LONG64 before = sinit_fills[sinit_sites[s].cat];
            void *r = ((tsi_entry_fn)(void *)(fake + 0x100))(SINIT_SOLVER_BYTES, 0x111, 0x222, 0x333, 0x10);
            assert(tsi_allocs == 1 && tsi_alloc_args[0] == SINIT_SOLVER_BYTES && tsi_alloc_args[1] == 0x111 &&
                   tsi_alloc_args[2] == 0x222 && tsi_alloc_args[3] == 0x333 &&
                   tsi_alloc_args[4] == 0x10); /* the allocator's arguments, the fifth on the stack */
            assert(tsi_calls == 1 && tsi_block == block && r == block + 8);
            assert(tsi_ret_seen ==
                   (uint64_t)(uintptr_t)(fake + call + 5)); /* the constructor call as it is */
            {
                uint32_t inline_store;
                memcpy(&inline_store, block + 8, 4);
                assert(inline_store == 0x12345678u);
            } /* X4's store after the fill */
            for (size_t i = 0; i < SINIT_SOLVER_BYTES; i++) {
                if (i < 8 || i >= 12) {
                    assert(block[i] == want);
                }
            }
            assert(block[SINIT_SOLVER_BYTES] == 0x3c &&
                   block[SINIT_SOLVER_BYTES + 63] == 0x3c); /* the fill ends with the site's size */
            assert(sinit_site_allocs[s] == allocs + 1 && sinit_fills[sinit_sites[s].cat] == before + fills);
            assert(sinit_pending_n == (mode == SINIT_MEASURE ? 1 : 0));
        }
    }
    /* another requested size: left as the allocator gave it, counted with its first tick */
    sinit_mode = SINIT_ZERO;
    sinit_fill_byte = 0;
    {
        const LONG o = sinit_site_other[s];
        const uint64_t t = stats.issued;
        stats.issued = 77;
        memset(block, 0x3c, SINIT_SOLVER_BYTES);
        ((tsi_entry_fn)(void *)(fake + 0x100))(0x100, 0, 0, 0, 0x10);
        assert(tsi_alloc_args[0] == 0x100 && block[0] == 0x3c && block[0xff] == 0x3c &&
               sinit_site_other[s] == o + 1 && sinit_site_first_other[s] == 78);
        char text[256];
        assert(sinit_site_text((unsigned)s, text, sizeof(text)) > 0 &&
               strstr(text, "call=e9603c alloc=e96023 ") && strstr(text, " first_other_tick=77"));
        unsigned idle = 0;
        while (idle < SINIT_SITES &&
               (idle == (unsigned)s || sinit_site_allocs[idle] || sinit_site_other[idle])) {
            ++idle;
        }
        assert(idle < SINIT_SITES && sinit_site_text(idle, text, sizeof(text)) == 0 && !text[0] &&
               sinit_site_text(SINIT_SITES, text, sizeof(text)) == -1);
        stats.issued = t;
    }
    assert(sinit_alloc_post(NULL, (uint32_t)s, SINIT_SOLVER_BYTES) == NULL); /* a failed allocation passes */
    /* the family mask: 'cross' and 'measure' apply to the families in it, the others
     * get zeros (and no measure row) */
    assert(sinit_sites[s].cat == 6); /* the motion solvers' own family */
    for (int mode = SINIT_MEASURE; mode <= SINIT_CROSS; mode++) {
        sinit_mode = mode;
        sinit_fill_byte = sinit_slot_fill(mode, 2);
        sinit_pending_n = 0;
        memset((void *)sinit_site_seen, 0, sizeof(sinit_site_seen));
        sinit_cat_mask = 0x3fu;
        memset(block, 0x3c, SINIT_SOLVER_BYTES);
        ((tsi_entry_fn)(void *)(fake + 0x100))(SINIT_SOLVER_BYTES, 0, 0, 0, 0x10);
        for (size_t i = 12; i < SINIT_SOLVER_BYTES; i++) {
            assert(block[i] == 0);
        }
        assert(sinit_pending_n == 0);
        sinit_cat_mask = 0x40u;
        memset(block, 0x3c, SINIT_SOLVER_BYTES);
        ((tsi_entry_fn)(void *)(fake + 0x100))(SINIT_SOLVER_BYTES, 0, 0, 0, 0x10);
        for (size_t i = 12; i < SINIT_SOLVER_BYTES; i++) {
            assert(block[i] == 0xa5);
        }
        assert(sinit_pending_n == (mode == SINIT_MEASURE ? 1 : 0));
    }
    sinit_cat_mask = 0xffu;
    sinit_pattern = 0xffu;
    assert(sinit_slot_fill(SINIT_CROSS, 2) == 0xff && sinit_slot_fill(SINIT_CROSS, 1) == 0 &&
           sinit_slot_fill(SINIT_MEASURE, 1) == 0xff);
    sinit_pattern = SINIT_MEASURE_FILL; /* the second pattern (native_gate_solver_init_fill) */
    /* an in-place controller solver: its constructor call through the constructor stub (float and integer
     * arguments, its own return address), filled and counted in place */
    sinit_mode = SINIT_ZERO;
    sinit_fill_byte = 0;
    const int p = sinit_find(0xd837a5u);
    assert(p >= 0 && !sinit_sites[p].alloc);
    const uint32_t pc = sinit_sites[p].call;
    {
        const int32_t d = sinit_rel((unsigned)p, sinit_page);
        fake[pc] = 0xe8;
        memcpy(fake + pc + 1, &d, 4);
        fake[pc + 5] = 0xc3;
    }
    sinit_installed[p] = 2;
    assert(sinit_call_state((unsigned)p) == 1);
    for (int k = 0; k < 2; k++) {
        const LONG64 n = sinit_inplace;
        memset(other, 0x3c, SINIT_SOLVER_BYTES + 64);
        memset(tsi_xmm_seen, 0, sizeof(tsi_xmm_seen));
        if (!k) {
            void *r = ((tsi_float_fn)(void *)(fake + pc))(other, 1.5f, -2.25f, 4.0f);
            assert(r == other + 8 && tsi_xmm_seen[1] == 1.5f && tsi_xmm_seen[2] == -2.25f &&
                   tsi_xmm_seen[3] == 4.0f);
        } /* xmm1..3 */
        else {
            void *r = ((tsi_site_fn)(void *)(fake + pc))(other, 0xaaa, 0xbbb, 0xccc);
            assert(r == other + 8 && tsi_args[1] == 0xaaa && tsi_args[2] == 0xbbb && tsi_args[3] == 0xccc);
        }
        assert(tsi_ret_seen == (uint64_t)(uintptr_t)(fake + pc + 5) && sinit_inplace == n + 1);
        assert(other[0] == 0 && other[SINIT_SOLVER_BYTES - 1] == 0 && other[SINIT_SOLVER_BYTES] == 0x3c);
    }
    /* a return address no in-place site has (an allocation site's call, an address
     * inside a call): counted, no fill */
    {
        const LONG64 u = sinit_unknown;
        memset(block, 0x3c, 64);
        void *c = sinit_pre(block, fake + call + 5);
        void *c2 = sinit_pre(block, fake + pc + 4);
        assert(c == (void *)tsi_ctor && c2 == c && sinit_unknown == u + 2 && block[0] == 0x3c);
    }
    /* 'measure': a block read back one tick later, the bytes nothing wrote */
    sinit_mode = SINIT_MEASURE;
    sinit_fill_byte = 0xa5;
    sinit_pending_n = 0;
    sinit_rows_n = sinit_measured = 0;
    memset((void *)sinit_site_seen, 0, sizeof(sinit_site_seen));
    {
        const uint64_t t = stats.issued;
        stats.issued = 40;
        sinit_alloc_post(block, (uint32_t)s, SINIT_SOLVER_BYTES);
        memset(block, 0, 0x100);
        block[0x40] = 0xa5;
        block[0x41] = 0xa5;
        block[0x300] = 0;
        sinit_measure_tick();
        assert(sinit_rows_n == 0); /* the same tick: not yet */
        stats.issued = 41;
        sinit_measure_tick();
        assert(sinit_rows_n == 1);
        assert(sinit_rows[0].unset == SINIT_SOLVER_BYTES - 0x100 + 2 - 1 &&
               sinit_rows[0].range_at[0] == 0x40 && sinit_rows[0].range_len[0] == 2);
        char text[512];
        assert(sinit_row_text(0, text, sizeof(text)) && strstr(text, "call=e9603c ") &&
               strstr(text, "ranges=+40:2,"));
        stats.issued = t;
    }
    /* site states: an allocation site (its allocation call ours, its constructor
     * call original) and an in-place one */
    {
        const int32_t d = sinit_rel_at(alloc, fake + SINIT_ALLOCATOR);
        memcpy(fake + alloc + 1, &d, 4);
    }
    assert(sinit_call_state((unsigned)s) == 0);
    {
        const int32_t d = sinit_rel_at(alloc, sinit_thunk((unsigned)s));
        memcpy(fake + alloc + 1, &d, 4);
    }
    assert(sinit_call_state((unsigned)s) == 1);
    {
        const int32_t d = sinit_rel((unsigned)s, sinit_page);
        memcpy(fake + call + 1, &d, 4);
    }
    assert(sinit_call_state((unsigned)s) == -1); /* its constructor call must stay X4's */
    {
        const int32_t d = sinit_rel((unsigned)s, fake + SINIT_SOLVER);
        memcpy(fake + call + 1, &d, 4);
    }
    fake[alloc] = 0xe9;
    assert(sinit_call_state((unsigned)s) == -1);
    fake[alloc] = 0xe8;
    assert(sinit_call_state((unsigned)s) == 1);
    {
        const int32_t d = sinit_rel((unsigned)p, fake + SINIT_SOLVER);
        memcpy(fake + pc + 1, &d, 4);
    }
    assert(sinit_call_state((unsigned)p) == 0);
    {
        const int32_t d = sinit_rel((unsigned)p, sinit_page);
        memcpy(fake + pc + 1, &d, 4);
    }
    /* the original-byte view: the allocation's rel32 of an allocation site, the
     * constructor's of an in-place one */
    sinit_armed = 1;
    assert(sinit_overlaps(fake + alloc - 3, 8) && !sinit_overlaps(fake + call - 3, 16) &&
           !sinit_overlaps(fake + alloc + 5, call + 5 - (alloc + 5)));
    assert(sinit_overlaps(fake + pc - 3, 16) && !sinit_overlaps(fake + pc + 5, 8));
    {
        unsigned char copy[64];
        const uint32_t from = alloc - 3, n = call + 8 - from;
        assert(n <= sizeof(copy));
        memcpy(copy, fake + from, n);
        sinit_unpatch_copy(fake + from, copy, n);
        int32_t d, e;
        memcpy(&d, copy + (call + 1 - from), 4);
        memcpy(&e, copy + (alloc + 1 - from), 4);
        assert(d == (int32_t)(sinit_sites[s].ctor - (call + 5u)) &&
               e == (int32_t)(SINIT_ALLOCATOR - (alloc + 5u)) && copy[alloc + 5 - from] == 0x48);
    }
    {
        unsigned char copy[16];
        memcpy(copy, fake + pc - 3, 16);
        sinit_unpatch_copy(fake + pc - 3, copy, 16);
        int32_t d;
        memcpy(&d, copy + 4, 4);
        assert(copy[3] == 0xe8 && d == (int32_t)(sinit_sites[p].ctor - (pc + 5u)));
    }
    /* an inline-built site (no constructor call): its allocation call ours is the whole state; filled at the
     * allocation; the skip mask leaves a family unpatched */
    {
        unsigned q = 0;
        while (sinit_sites[q].ctor) {
            ++q;
        }
        const uint32_t qa = sinit_sites[q].alloc;
        fake[qa] = 0xe8;
        {
            const int32_t d = sinit_rel_at(qa, fake + SINIT_ALLOCATOR);
            memcpy(fake + qa + 1, &d, 4);
        }
        assert(sinit_call_state(q) == 0);
        {
            const int32_t d = sinit_rel_at(qa, sinit_thunk(q));
            memcpy(fake + qa + 1, &d, 4);
        }
        assert(sinit_call_state(q) == 1);
        sinit_mode = SINIT_ZERO;
        sinit_fill_byte = 0;
        memset(other, 0x3c, sinit_sites[q].size + 8);
        assert(sinit_alloc_post(other, q, sinit_sites[q].size) == other && other[0] == 0 &&
               other[sinit_sites[q].size - 1] == 0 && other[sinit_sites[q].size] == 0x3c);
        assert(sinit_on(q));
        sinit_skip_mask = 0x80u;
        assert(!sinit_on(q) && sinit_on((unsigned)s));
        sinit_skip_mask = 0;
    }
    /* gate.solver_init's call forms: rk22's (no arguments: tonumber 0) arms zeros at the four
     * motion-solver sites only, the Agent's allocation and the controller's three in-place
     * constructions; this branch's passes the mode */
    {
        unsigned skip = 7, on = 0, inplace = 0;
        assert(sinit_call_form(0.0, 0.0, &skip) == SINIT_ZERO && skip == SINIT_SOLVERS_ONLY_SKIP);
        sinit_skip_mask = skip;
        for (unsigned i = 0; i < SINIT_SITES; i++) {
            if (sinit_on(i)) {
                ++on;
                assert(sinit_sites[i].cat == 6u && sinit_sites[i].size == SINIT_SOLVER_BYTES);
                inplace += sinit_sites[i].alloc == 0;
            }
        }
        assert(on == 4 && inplace == 3);
        sinit_skip_mask = 0;
        {
            const uint32_t rk22[4] = {0xe9603cu, 0xd837a5u, 0xd83d22u, 0xd84026u};
            for (unsigned k = 0; k < 4; k++) {
                unsigned i = 0;
                while (i < SINIT_SITES && sinit_sites[i].call != rk22[k]) {
                    ++i;
                }
                assert(i < SINIT_SITES && !((SINIT_SOLVERS_ONLY_SKIP >> sinit_sites[i].cat) & 1u));
            }
        }
        assert(sinit_call_form(1.0, 0.0, &skip) == SINIT_ZERO && skip == 0);
        assert(sinit_call_form(3.0, 128.0, &skip) == SINIT_CROSS && skip == 128);
        assert(sinit_call_form(4.0, -1.0, &skip) == SINIT_VERIFY && skip == 0);
        assert(sinit_call_form(5.0, 0.0, &skip) == SINIT_OFF &&
               sinit_call_form(1.5, 0.0, &skip) == SINIT_OFF &&
               sinit_call_form(NAN, 0.0, &skip) == SINIT_OFF);
    }
    /* the page check: one thunk byte changed */
    {
        DWORD o;
        unsigned char *t = sinit_thunk(7);
        const unsigned char b = t[2];
        assert(VirtualProtect(sinit_page, SINIT_PAGE_BYTES, PAGE_EXECUTE_READWRITE, &o));
        t[2] ^= 1;
        assert(!sinit_page_owned());
        t[2] = b;
        assert(sinit_page_owned());
    }
    sinit_installed[s] = 0;
    sinit_installed[p] = 0;
    sinit_armed = 0;
    sinit_mode = SINIT_OFF;
    sinit_fill_byte = 0;
    sinit_page = saved_page;
    image = saved_image;
    sinit_test_image = NULL;
    sinit_test_ctor = NULL;
    _aligned_free(block);
    _aligned_free(other);
    VirtualFree(span, 0, MEM_RELEASE); /* the image and the page */
    printf("solver init: %u sites sorted and found, their allocations inside their windows; a site run as X4 runs it (its "
           "allocation through its thunk and the allocation stub, the allocator's five arguments kept) gets its block back "
           "filled (zero, measure, cross by slot; verify none) before X4's own inline store, which stays; another size is "
           "left alone; an in-place solver through the constructor stub keeps rcx..r9, xmm1..3 and its own stack and is "
           "filled; the family mask, rk22's call form (the four solver sites only), measure rows, both kinds of site state, the original-byte view and the page check "
           "verified\n",
           SINIT_SITES);
}
typedef void *(*tsi_ctor_fn)(void *, void *, void *, void *);
static size_t tsi_unset_of(uint32_t ctor, size_t size, void *arg) {
    unsigned char *a = _aligned_malloc(size, 64), *b = _aligned_malloc(size, 64);
    assert(a && b);
    memset(a, 0xab, size);
    memset(b, 0x5c, size);
    ((tsi_ctor_fn)(void *)(X4P(ctor)))(a, arg, arg, arg);
    ((tsi_ctor_fn)(void *)(X4P(ctor)))(b, arg, arg, arg);
    size_t unset = 0;
    for (size_t i = 0; i < size; i++) {
        unset += a[i] == 0xab && b[i] == 0x5c;
    }
    _aligned_free(a);
    _aligned_free(b);
    return unset;
}
static void test_solver_init_native_image(const char *path) {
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
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        assert(sinit_call_state(i) == 0); /* both calls: the allocator's and the constructor's */
    }
    assert(sinit_pins_ok());
    DWORD old;
    assert(VirtualProtect(image, nt.OptionalHeader.SizeOfImage, PAGE_EXECUTE_READWRITE, &old));
    test_tow_state_native();
    test_pickup_state_native();
    test_nav_set_native();
    /* The vector constructor iterator 0x174f6dc calls each element's constructor through the CFG dispatch pointer
     * 0x1bc2480 (the file holds its default, a jmp rax in the image, at the preferred base): relocated to this mapping. */
    {
        uint64_t v;
        memcpy(&v, X4P(0x1bc2480u), 8);
        const uint64_t base = nt.OptionalHeader.ImageBase;
        assert(v >= base && v < base + nt.OptionalHeader.SizeOfImage);
        v = (uint64_t)(uintptr_t)(image + (v - base));
        memcpy(X4P(0x1bc2480u), &v, 8);
    }
    unsigned char *arg = VirtualAlloc(NULL, 0x20000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(arg);
    /* As shipped: the solver keeps 24,126 bytes of its old contents (the Agent's 279 and the others' counts come from
     * the offline audit, .local/audit: their constructors need X4's allocator and TLS, which this mapping lacks). */
    const size_t solver = tsi_unset_of(SINIT_SOLVER, SINIT_SOLVER_BYTES, arg);
    assert(solver == 24126u);
    /* Through the C halves (the Agent's solver allocation, then X4's constructor; a controller's in-place solver): from two
     * fills, the same bytes but the self-pointers. */
    const uint32_t calls[2] = {0xe9603cu, 0xd837a5u};
    sinit_mode = SINIT_ZERO;
    sinit_fill_byte = 0;
    for (unsigned k = 0; k < 2; k++) {
        const int i = sinit_find(calls[k]);
        assert(i >= 0);
        const size_t size = sinit_sites[i].size;
        unsigned char *a = _aligned_malloc(size, 64), *b = _aligned_malloc(size, 64);
        assert(a && b);
        memset(a, 0xab, size);
        memset(b, 0x5c, size);
        void *ctor = X4P(sinit_sites[i].ctor);
        if (sinit_sites[i].alloc) {
            assert(sinit_alloc_post(a, (uint32_t)i, size) == a &&
                   sinit_alloc_post(b, (uint32_t)i, size) == b);
        } else {
            assert(sinit_pre(a, X4P(calls[k]) + 5) == ctor && sinit_pre(b, X4P(calls[k]) + 5) == ctor);
        }
        ((tsi_ctor_fn)ctor)(a, arg, arg, arg);
        ((tsi_ctor_fn)ctor)(b, arg, arg, arg);
        size_t differ = 0;
        for (size_t j = 0; j + 8 <= size; j += 8) {
            uint64_t x, y;
            memcpy(&x, a + j, 8);
            memcpy(&y, b + j, 8);
            if (x != y &&
                !(x - (uintptr_t)a == y - (uintptr_t)b && x >= (uintptr_t)a && x < (uintptr_t)a + size)) {
                ++differ;
            }
        }
        assert(!differ);
        _aligned_free(a);
        _aligned_free(b);
    }
    sinit_mode = SINIT_OFF;
    /* the pins over the patched sites (allocation calls to their thunks, the in-place constructor calls to the page): the
     * windows still match (the original rel32 restored in the copy) */
    unsigned char *page = sinit_page;
    sinit_page = sinit_alloc_near();
    assert(sinit_page);
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if (sinit_sites[i].alloc) {
            const int32_t e = sinit_rel_at(sinit_sites[i].alloc, sinit_thunk(i));
            memcpy(X4P(sinit_sites[i].alloc) + 1, &e, 4);
        } else {
            const int32_t d = sinit_rel(i, sinit_page);
            memcpy(X4P(sinit_sites[i].call) + 1, &d, 4);
        }
        assert(sinit_call_state(i) == 1);
    }
    assert(sinit_pins_ok());
    VirtualFree(sinit_page, 0, MEM_RELEASE);
    sinit_page = page;
    VirtualFree(arg, 0, MEM_RELEASE);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image solver init: %u sites hold their allocation and constructor calls and windows (also "
           "patched); X4's solver constructor leaves %zu bytes unset; through the C halves both sites' solvers come out "
           "byte-equal from two fills\n",
           SINIT_SITES, solver);
}
