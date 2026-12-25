/* players/on_foot/foot_figure.h: whose body the wrappers leave out, and the crosshair's casts passing this client's own figure
 * (synthetic; the entry, the call sites and their argument stores are checked on X4.exe and live). */
static unsigned test_ffig_calls, test_ffig_bodies;
static void *test_ffig_last;
static void test_ffig_body(void *body, void *view, unsigned char a, float b, uint64_t c, uint64_t d,
                           uint64_t e, uint64_t f) {
    (void)view;
    (void)a;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    assert(b == 2.5f);
    ++test_ffig_bodies;
    test_ffig_last = body;
}
/* The NPC routine: its body's queueing (through the wrapper, as the patched call site does), then the rest. */
static float test_ffig_share; /* the fourth argument X4's routine got */
static void test_ffig_native(void *self, void *view, unsigned char a, float b, uint32_t c, void *d) {
    test_ffig_share = b;
    (void)c;
    (void)d;
    ffig_body(self, view, a, 2.5f, 1, 2, 3, 4);
    ++test_ffig_calls;
}
/* The crosshair's stubs, run for real: a function on an executable test page sets a11 ([rsp+0x50]) to 1 and stores reg at
 * [rsp+0x48] as X4's site does, by jumping to the stub, which comes back after the store; the function returns what is at
 * [rsp+0x48] then, with a11 in its top byte. */
typedef uint64_t (*test_ffig_site_fn)(uint64_t value);
static unsigned char test_ffig_own[0x80];
static unsigned char *test_ffig_lookup(uint64_t id) {
    return id == 0x162824 ? test_ffig_own : NULL;
}
static test_ffig_site_fn test_ffig_site(unsigned char *page, const unsigned char store[5]) {
    const unsigned reg = (store[2] >> 3) & 7u, ext = (store[0] & 4u) ? 1u : 0u;
    unsigned n = 0;
    unsigned char *f = page, *stub = page + 0x200;
    if (ext) {
        f[n++] = 0x41;
    }
    f[n++] = (unsigned char)(0x50u + reg); /* push reg */
    f[n++] = (unsigned char)(0x48u | ext);
    f[n++] = 0x89;
    f[n++] = (unsigned char)(0xc8u | reg); /* mov reg,rcx */
    f[n++] = 0x48;
    f[n++] = 0x83;
    f[n++] = 0xec;
    f[n++] = 0x60; /* sub rsp,0x60 */
    f[n++] = 0xc6;
    f[n++] = 0x44;
    f[n++] = 0x24;
    f[n++] = 0x50;
    f[n++] = 0x01; /* mov byte [rsp+0x50],1 (X4's a11) */
    n += pview_abs_jump(f + n, stub); /* X4's store site: to the stub */
    unsigned char *back = f + n;
    f[n++] = 0x48;
    f[n++] = 0x8b;
    f[n++] = 0x44;
    f[n++] = 0x24;
    f[n++] = 0x48; /* mov rax,[rsp+0x48] */
    f[n++] = 0x44;
    f[n++] = 0x0f;
    f[n++] = 0xb6;
    f[n++] = 0x4c;
    f[n++] = 0x24;
    f[n++] = 0x50; /* movzx r9d,byte [rsp+0x50] */
    f[n++] = 0x49;
    f[n++] = 0xc1;
    f[n++] = 0xe1;
    f[n++] = 0x38; /* shl r9,56 */
    f[n++] = 0x4c;
    f[n++] = 0x09;
    f[n++] = 0xc8; /* or rax,r9 */
    f[n++] = 0x48;
    f[n++] = 0x83;
    f[n++] = 0xc4;
    f[n++] = 0x60; /* add rsp,0x60 */
    if (ext) {
        f[n++] = 0x41;
    }
    f[n++] = (unsigned char)(0x58u + reg); /* pop reg */
    f[n++] = 0xc3;
    assert(ffig_stub_write(stub, store, back) == 108u && 108u <= FFIG_PICK_STUB);
    FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
    return (test_ffig_site_fn)(void *)f;
}
// clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
static void test_foot_figure_picks(void) {
    const LONG64 was=ffig_own_id;
    unsigned char *page=VirtualAlloc(NULL,0x1000,MEM_COMMIT|MEM_RESERVE,PAGE_EXECUTE_READWRITE);assert(page);
    static const unsigned char stores[4][5]={{0x4c,0x89,0x7c,0x24,0x48},{0x48,0x89,0x74,0x24,0x48},{0x48,0x89,0x5c,0x24,0x48},{0x48,0x89,0x7c,0x24,0x48}};
    for(unsigned i=0;i<4;i++) assert(ffig_store_form(0x71820au,stores[i]) && ffig_store_form(0x7194e6u,stores[i]));
    // clang-format on
    assert(!ffig_store_form(0x7190bcu, stores[0])); /* across a 16-byte block (the call at 0x7190bf) */
    {
        unsigned char other[5] = {0x48, 0x89, 0x5c, 0x24, 0x30};
        assert(!ffig_store_form(0x71820au, other));
    } /* a7, the include: never */
    ffig_lookup = test_ffig_lookup;
    ffig_pick_named = ffig_pick_kept = ffig_pick_refreshes = 0;
    unsigned char *vt = X4P(FFIG_NPC_VTABLE);
    uint64_t id = 0x162824;
    memcpy(test_ffig_own, &vt, 8);
    memcpy(test_ffig_own + 8, &id, 8);
    /* the cell: the own figure while it is a live NPC with the own ID, refreshed only while the stubs are in */
    InterlockedExchange64(&ffig_own_id, 0x162824);
    ffig_picks_installed = 0;
    ffig_pick_cell = NULL;
    ffig_pick_refresh();
    assert(!ffig_pick_cell && !ffig_pick_refreshes);
    ffig_picks_installed = 1;
    ffig_pick_refresh();
    assert(ffig_pick_cell == test_ffig_own && ffig_pick_refreshes == 1);
    memset(test_ffig_own, 0, 8);
    ffig_pick_refresh();
    assert(!ffig_pick_cell);
    memcpy(test_ffig_own, &vt, 8);
    InterlockedExchange64(&ffig_own_id, 0);
    ffig_pick_refresh();
    assert(!ffig_pick_cell);
    InterlockedExchange64(&ffig_own_id, 0x162824);
    ffig_pick_refresh();
    assert(ffig_pick_cell == test_ffig_own);
    for (unsigned i = 0; i < 4; i++) {
        test_ffig_site_fn site = test_ffig_site(page, stores[i]);
        const LONG64 named = ffig_pick_named, kept = ffig_pick_kept;
        const uint64_t flag = (uint64_t)1 << 56;
        assert(site(0) == (uint64_t)(uintptr_t)test_ffig_own &&
               ffig_pick_named == named + 1); /* X4 excluded nothing: the own figure, a11 0 */
        assert(site(0x1234500) == (0x1234500 | flag) &&
               ffig_pick_kept == kept + 1); /* X4 excluded something: as X4 */
        ffig_pick_cell = NULL;
        assert(site(0) == flag && ffig_pick_named == named + 1);
        ffig_pick_cell = test_ffig_own; /* no figure: as X4 */
    }
    {
        char row[160];
        assert(ffig_status(row, sizeof(row)) && strstr(row, "/162824/0/4/4/4/1"));
    }
    ffig_picks_installed = 0;
    ffig_pick_cell = NULL;
    ffig_lookup = NULL;
    InterlockedExchange64(&ffig_own_id, was);
    ffig_pick_named = ffig_pick_kept = ffig_pick_refreshes = 0;
    memset(test_ffig_own, 0, sizeof(test_ffig_own));
    assert(VirtualFree(page, 0, MEM_RELEASE));
}
static void test_foot_figure(void) {
    static unsigned char own[32], other[32];
    ffig_draw_fn saved = ffig_native;
    ffig_body_fn saved_body = ffig_body_native;
    const LONG64 was = ffig_own_id;
    ffig_native = test_ffig_native;
    ffig_body_native = test_ffig_body;
    test_ffig_calls = test_ffig_bodies = 0;
    ffig_skips = 0;
    {
        uint64_t id = 0x162824;
        memcpy(own + 8, &id, 8);
        id = 0x16281b;
        memcpy(other + 8, &id, 8);
    }
    InterlockedExchange64(&ffig_own_id, 0);
    ffig_draw(own, NULL, 0, 0, 0, NULL);
    ffig_draw(other, NULL, 0, 0, 0, NULL);
    assert(test_ffig_calls == 2 && test_ffig_bodies == 2 &&
           !ffig_skips); /* no own figure: every body is queued */
    InterlockedExchange64(&ffig_own_id, 0x162824);
    ffig_draw(own, NULL, 0, 0.625f, 0, NULL);
    assert(test_ffig_share == 0.625f && test_ffig_calls == 3 && test_ffig_bodies == 2 && ffig_skips == 1 &&
           !ffig_hiding); /* its routine ran, its body was not queued */
    ffig_draw(other, NULL, 0, 0, 0, NULL);
    assert(test_ffig_calls == 4 && test_ffig_bodies == 3 && test_ffig_last == other && ffig_skips == 1);
    ffig_draw(NULL, NULL, 0, 0, 0, NULL);
    assert(test_ffig_calls == 5 && test_ffig_bodies == 4);
    {
        char row[96];
        assert(ffig_status(row, sizeof(row)) && strstr(row, "/162824/1"));
    }
    ffig_native = saved;
    ffig_body_native = saved_body;
    InterlockedExchange64(&ffig_own_id, was);
    ffig_skips = 0;
    test_foot_figure_picks();
    puts("foot figure: this client's own figure's body is not queued for drawing, the rest of its routine runs; the crosshair's "
         "exclude stores name it (the stubs run: X4 excluded nothing -> the own figure with a11 cleared, X4's exclude kept, no figure -> as X4; "
         "the cell refreshed from a live NPC with the own ID only) PASS");
}
static unsigned char *test_pmath_map(const char *path); /* determinism/float/tests/test_portable_math.h */
/* A live patch that refuses at one site (and, stuck, every patch after it: the roll-back too). */
static unsigned test_ffig_cas_fail;
static int test_ffig_cas_stuck, test_ffig_cas_failed;
static int test_ffig_cas(unsigned rva, const unsigned char *expected, const unsigned char *value,
                         unsigned n) {
    if (test_ffig_cas_failed && test_ffig_cas_stuck) {
        return 0;
    }
    if (rva == test_ffig_cas_fail) {
        test_ffig_cas_failed = 1;
        return 0;
    }
    return pview_cas(rva, expected, value, n);
}
/* On X4.exe: the four casts, their exclude stores (a10, one 16-byte block each, after a11's) and the body filter's compare. */
static void test_foot_figure_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    assert(ffig_pick_pinned());
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        const unsigned call = ffig_pick_sites[i].call, at = ffig_pick_sites[i].store;
        int32_t d;
        memcpy(&d, X4P(call) + 1, 4);
        assert(X4P(call)[0] == 0xe8 && X4REL(call + 5u, d) == 0xbc4d0u && ffig_store_form(at, X4P(at)) &&
               at < call && call - at < 0x40u);
    }
    /* a10 (the exclude) after a11 (its flag) at each: hover r15/r15b, retry r15/1, click rsi/1, click retry rsi/r12b */
    assert(!memcmp(X4P(0x71820a), "\x4c\x89\x7c\x24\x48", 5) &&
           !memcmp(X4P(0x718205), "\x44\x88\x7c\x24\x50", 5));
    assert(!memcmp(X4P(0x7187f7), "\x4c\x89\x7c\x24\x48", 5) &&
           !memcmp(X4P(0x7187f2), "\xc6\x44\x24\x50\x01", 5));
    assert(!memcmp(X4P(0x719098), "\x48\x89\x74\x24\x48", 5) &&
           !memcmp(X4P(0x719093), "\xc6\x44\x24\x50\x01", 5));
    assert(!memcmp(X4P(0x7194e6), "\x48\x89\x74\x24\x48", 5) &&
           !memcmp(X4P(0x7194e1), "\x44\x88\x64\x24\x50", 5));
    /* ...and a7 (the include) is not touched: the hover's ride in rbx */
    assert(!memcmp(X4P(0x718214), "\x48\x89\x5c\x24\x30", 5));
    assert(((0x7190bfu + 4u) & ~15u) !=
           (0x7190bfu & ~15u)); /* why the stores: the click's call crosses a 16-byte block */
    /* the body filter: the ignore at +0x28 compared with the body's component, its ancestors with +0x30 set (0xbbc3b..) */
    assert(!memcmp(X4P(0xbbc3b), "\x48\x8b\x4e\x28\x48\x85\xc9\x74\x3c\x80\x7e\x30\x00", 13));
    X4P(0x71820a)[0] ^= 1;
    assert(!ffig_pick_pinned() && !strcmp(ffig_why, "pick_pin") && ffig_why_rva == 0x718231u);
    X4P(0x71820a)[0] ^= 1;
    /* The install on the mapped image: the four stores become jumps to their stubs; all of them or none, never silently. */
    {
        unsigned char *saved_base = pnat_base, *saved_slots = pslot_page, before[FFIG_PICK_SITES][5],
                      vtable_before[8];
        const LONG64 saved_own = ffig_own_id;
        pnat_base = image;
        pslot_page = NULL;
        ffig_page = NULL;
        ffig_why = "-";
        ffig_why_rva = 0;
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            memcpy(before[i], X4P(ffig_pick_sites[i].store), 5);
        }
        memcpy(vtable_before, X4P(FFIG_NPC_VTABLE) + FFIG_DRAW_SLOT * 8u, 8);
        assert(ffig_picks_install() && ffig_picks_installed && !strcmp(ffig_why, "-"));
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            const unsigned at = ffig_pick_sites[i].store;
            int32_t d;
            memcpy(&d, X4P(at) + 1, 4);
            assert(X4P(at)[0] == 0xe9 && X4P(at) + 5 + d == ffig_page + FFIG_PICK_STUB * i &&
                   !memcmp(ffig_page + FFIG_PICK_STUB * i, before[i], 5));
        }
        assert(ffig_picks_uninstall() && !ffig_picks_installed);
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            assert(!memcmp(X4P(ffig_pick_sites[i].store), before[i], 5));
        }
        /* the third site refused: the two before it rolled back, the reason and the site named */
        ffig_cas = test_ffig_cas;
        test_ffig_cas_fail = 0x719098u;
        test_ffig_cas_failed = test_ffig_cas_stuck = 0;
        assert(!ffig_picks_install() && !ffig_picks_installed && !strcmp(ffig_why, "pick_cas") &&
               ffig_why_rva == 0x719098u && !ffig_pick_cell);
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            assert(!memcmp(X4P(ffig_pick_sites[i].store), before[i], 5));
        }
        {
            char row[200];
            assert(ffig_status(row, sizeof(row)) && strstr(row, " why=pick_cas@719098"));
        }
        /* ...its roll-back refused too: named apart (the two sites stay patched; put back here by hand) */
        test_ffig_cas_failed = 0;
        test_ffig_cas_stuck = 1;
        assert(!ffig_picks_install() && !strcmp(ffig_why, "pick_cas_unrolled") && ffig_why_rva == 0x719098u);
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            memcpy(X4P(ffig_pick_sites[i].store), before[i], 5);
        }
        /* the arming: the body left out and the picks passed, both or neither (a refused pick install takes the body back) */
        test_ffig_cas_failed = test_ffig_cas_stuck = 0;
        assert(!ffig_own(0x162824) && !ffig_installed && !ffig_picks_installed && !ffig_own_id &&
               !strcmp(ffig_why, "pick_cas"));
        assert(!memcmp(X4P(FFIG_NPC_VTABLE) + FFIG_DRAW_SLOT * 8u, vtable_before, 8));
        {
            int32_t d;
            memcpy(&d, X4P(FFIG_BODY_SITE) + 1, 4);
            assert(X4P(FFIG_BODY_SITE)[0] == 0xe8 && X4REL(FFIG_BODY_SITE + 5u, d) == FFIG_BODY);
        }
        ffig_cas = NULL;
        assert(ffig_own(0x162824) && ffig_installed && ffig_picks_installed && ffig_own_id == 0x162824 &&
               !strcmp(ffig_why, "-"));
        {
            char row[200];
            assert(ffig_status(row, sizeof(row)) && strstr(row, "figure=2/162824/") &&
                   strstr(row, " why=-@0"));
        }
        ffig_restore();
        assert(!ffig_installed && !ffig_picks_installed && !ffig_own_id &&
               !memcmp(X4P(FFIG_NPC_VTABLE) + FFIG_DRAW_SLOT * 8u, vtable_before, 8));
        for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
            assert(!memcmp(X4P(ffig_pick_sites[i].store), before[i], 5));
        }
        assert(VirtualFree(ffig_page, 0, MEM_RELEASE) && VirtualFree(pslot_page, 0, MEM_RELEASE));
        ffig_page = NULL;
        pslot_page = saved_slots;
        pnat_base = saved_base;
        ffig_own_id = saved_own;
        ffig_why = "-";
        ffig_why_rva = 0;
    }
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("foot figure on X4.exe: the pick's four casts of 0xbc4d0, their exclude stores (a10 after a11; a7 untouched) and the body filter's compare pinned; "
         "the install on the mapped image (stores to stubs and back), a refused patch rolled back and named (pick_cas@719098, "
         "pick_cas_unrolled), the arming refused with it and the body taken back, armed and restored");
}
