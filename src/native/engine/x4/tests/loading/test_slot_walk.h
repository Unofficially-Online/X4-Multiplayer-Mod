/* native_gate_slot_walk: the equipment walk of a built module runs on a keyed word (module
 * key, else its station's key with the macro id, else the macro id; the group kind, the tick,
 * an ordinal), the thread's word put back; planted thread words give the same draws; the
 * stub, both sites' CAS, ownership, restore; the pinned build. The groups by name: test_slot_walk_names.h. */
static uint64_t test_slotw_tls[0x70];
static uint64_t *test_slotw_word(void) {
    return &test_slotw_tls[0x318 / 8];
}
static int test_slotw_ui;
static int test_slotw_lua(void) {
    return test_slotw_ui;
}
static uint64_t test_slotw_seen[8];
static unsigned test_slotw_draws;
static uint64_t test_slotw_args[15];
/* A stand-in walk: draws test_slotw_draws PCG steps from the word as X4 does inline, keeps
 * the first eight, pushes one element per draw into the caller's vector (5th argument) and
 * keeps its arguments. */
static void test_slotw_walk(uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5, uint64_t a6,
                            uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12,
                            uint64_t a13, uint64_t a14, uint64_t a15) {
    uint64_t args[15] = {a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15};
    memcpy(test_slotw_args, args, sizeof(args));
    uint64_t *w = test_slotw_word();
    for (unsigned i = 0; i < test_slotw_draws; i++) {
        uint64_t x = *w * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        x = (x >> 30) | (x << 34);
        *w = x;
        if (i < 8) {
            test_slotw_seen[i] = x;
        }
        if (a5) {
            uint64_t *v = (uint64_t *)(uintptr_t)a5;
            v[1] += 8;
        }
    }
}
typedef struct {
    void *vt;
    uint64_t runtime;
    unsigned char pad[0x50];
    void *macro;
    unsigned char pad2[8];
    void *parent;
} test_slotw_component;
static void test_slotw_macro(unsigned char *macro, const char *id) {
    memset(macro, 0, 0x40);
    uint64_t size = strlen(id), capacity = 15;
    assert(size < 16);
    memcpy(macro + 0x20, id, size);
    memcpy(macro + 0x30, &size, 8);
    memcpy(macro + 0x38, &capacity, 8);
}
#include "x4/tests/loading/test_slot_walk_names.h"
/* X4's bytes at the two places of the walk's groups, or zeros. */
static void test_slotw_plain_places(int there) {
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        const slotw_name_place *p = &slotw_name_places[i];
        static const unsigned char none[8];
        memcpy(X4P(p->site), there ? p->native : none, 8);
        memcpy(X4P(p->back), there ? p->behind : none, 3);
    }
}
static void test_slotw_sites(void) {
    /* The four places' CAS, ownership, restore on the plain image. */
    unsigned char *saved_page = slotw.page;
    slotw.page = slotw_alloc_page();
    assert(slotw.page);
    for (unsigned i = 0; i < 2; i++) {
        unsigned site = i ? SLOTW_SITE_B : SLOTW_SITE_A;
        X4P(site)[0] = 0xe8;
        int32_t d = slotw_rel(site, X4P(SLOTW_TARGET));
        memcpy(X4P(site) + 1, &d, 4);
    }
    assert(slotw_state() < 0);
    test_slotw_plain_places(1);
    assert(slotw_state() == 0);
    DWORD old, ignored;
    assert(VirtualProtect(slotw.page, 0x1000, PAGE_READWRITE, &old));
    slotw_write_stub(slotw.page);
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        slotw_name_write(slotw_name_stub(i), i);
    }
    assert(VirtualProtect(slotw.page, 0x1000, PAGE_EXECUTE_READ, &ignored));
    for (unsigned i = 0; i < SLOTW_PLACES; i++) {
        assert(slotw_put(i, 1) && slotw_place_state(i) == 1);
        assert(slotw_state() == (i + 1 == SLOTW_PLACES ? 1 : -1));
    }
    slotw.installed = 1;
    assert(slotw_owned());
    X4P(SLOTW_SITE_B + 2)[0] ^= 1;
    assert(slotw_state() < 0 && !slotw_owned());
    X4P(SLOTW_SITE_B + 2)[0] ^= 1;
    X4P(slotw_name_places[1].site + 2)[0] ^= 1;
    assert(slotw_state() < 0 && !slotw_owned());
    X4P(slotw_name_places[1].site + 2)[0] ^= 1;
    X4P(slotw_name_places[0].back)[0] ^= 1;
    assert(slotw_state() < 0 && !slotw_owned());
    X4P(slotw_name_places[0].back)[0] ^= 1;
    assert(slotw_owned());
    char out_status[512];
    assert(slotw_status(out_status, sizeof(out_status)) > 0 &&
           strstr(out_status, "installed=1 calls=9 keyed=1 created=0 parent=7 unkeyed=1 threads=0 ui=1 ") &&
           strstr(out_status, " named=0 moved=0 unnamed=0 numbers=0000000000000000 rows="));
    slotw_restore();
    assert(!slotw.installed && slotw.restored && slotw_state() == 0);
    memset(X4P(SLOTW_SITE_A), 0, 5);
    memset(X4P(SLOTW_SITE_B), 0, 5);
    test_slotw_plain_places(0);
    VirtualFree(slotw.page, 0, MEM_RELEASE);
    slotw.page = saved_page;
}
static void test_slotw_checks(void) {
    /* Rows. */
    char row[320];
    assert(slotw_row_text(0, row, sizeof(row)) > 0 && strstr(row, "tick=11175 kind=1 owner=parent ") &&
           strstr(row, " ordinal=0 macro=storage_l_01 draws=5 made=5 "));
    assert(slotw_row_text(1, row, sizeof(row)) > 0 && strstr(row, " ordinal=0 ") && strstr(row, " made=0 "));
    assert(slotw_row_text(4, row, sizeof(row)) > 0 && strstr(row, " ui=1 ") && strstr(row, " ordinal=0 "));
    assert(slotw_row_text(5, row, sizeof(row)) > 0 && strstr(row, " ui=0 ") && strstr(row, " ordinal=0 "));
    assert(slotw_row_text(7, row, sizeof(row)) > 0 && strstr(row, "owner=saved key=0000000000043cda "));
    assert(slotw_row_text(8, row, sizeof(row)) > 0 && strstr(row, "owner=none ") &&
           !slotw_row_text(9, row, sizeof(row)));
    slotw.word_fn = NULL;
    /* The stub: jmp [rip]; slotw_entry. */
    unsigned char stub[SLOTW_STUB];
    slotw_write_stub(stub);
    assert(stub[0] == 0xff && stub[1] == 0x25 && !stub[2] && *(void **)(stub + 6) == (void *)slotw_entry &&
           stub[14] == 0xcc);
    /* Arming refusals on the zero image. */
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    slotw.installed = 0;
    world_identity_installed = 0;
    assert(!slotw_arm() && !strcmp(slotw.stage, "needs"));
    world_identity_installed = 1;
    assert(!slotw_arm() && !strcmp(slotw.stage, "pins") && !slotw.installed);
    stats.issued = 1;
    assert(!slotw_arm());
    stats.issued = 0;
    boot_phase = 2;
    assert(!slotw_arm());
    boot_phase = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!slotw_arm());
    ui_thread = GetCurrentThreadId();
}
static void test_slotw_other(test_slotw_component *module, test_slotw_component *orphan) {
    uint64_t key, want;
    /* A module with its own saved key; one with no key anywhere (the macro id alone). */
    module->runtime = 0x5a002;
    slotw.ordinal_tick = UINT64_MAX;
    stats.issued = 200;
    *test_slotw_word() = 1;
    slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0);
    key = lockstep_seed(SLOTW_DOMAIN, 200, 0x43cda, 2, 0, SLOTW_OWNER_SAVED);
    want = key * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    want = (want >> 30) | (want << 34);
    assert(test_slotw_seen[0] == want && slotw.keyed == 1 && *test_slotw_word() == 1);
    slotw_entry((uint64_t)(uintptr_t)orphan, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0);
    key = lockstep_seed(SLOTW_DOMAIN, 200, lockstep_mix(SLOTW_UNKEYED ^ slotw_fnv("storage_m_02")), 2, 0,
                        SLOTW_OWNER_NONE);
    want = key * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    want = (want >> 30) | (want << 34);
    assert(test_slotw_seen[0] == want && slotw.unkeyed == 1 && slotw.calls == 9 && !slotw.failures);
}
static void test_slotw_query(test_slotw_component *module, uint64_t owner) {
    /* A UI query of the same module in the same tick: its own stream, ordinal 0, the sums untouched,
     * the word put back: the next simulation walk takes the stream it would have taken without the
     * query (a shared owner: ordinal 0). */
    {
        int64_t keyset = slotw.keyset, drawset = slotw.drawset;
        test_slotw_ui = 1;
        *test_slotw_word() = 0x31;
        slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0);
        uint64_t ui_key = lockstep_seed(SLOTW_DOMAIN, 11176, owner, 1, 0, SLOTW_OWNER_PARENT | SLOTW_UI_MARK);
        uint64_t ui_want = ui_key * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        ui_want = (ui_want >> 30) | (ui_want << 34);
        assert(test_slotw_seen[0] == ui_want && *test_slotw_word() == 0x31 && slotw.ui == 1 &&
               slotw.keyset == keyset && slotw.drawset == drawset);
        test_slotw_ui = 0;
        slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0);
        uint64_t second = lockstep_seed(SLOTW_DOMAIN, 11176, owner, 1, 0, SLOTW_OWNER_PARENT);
        uint64_t second_want = second * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        second_want = (second_want >> 30) | (second_want << 34);
        assert(test_slotw_seen[0] == second_want);
    }
}
static void test_slotw_sequences(test_slotw_component *module, uint64_t *out) {
    /* A module made this frame (no key): its station's key with the macro id; the thread's word
     * is put back. X4 gives the station first and the module eighth: the module is the owner. */
    stats.issued = 11175;
    test_slotw_draws = 5;
    *test_slotw_word() = 0x1111;
    slotw_entry((uint64_t)(uintptr_t)module->parent, 2, 3, 4, (uint64_t)(uintptr_t)out, 6, 7,
                (uint64_t)(uintptr_t)module, 1, 10, 11, 12, 13, 14, 15);
    for (unsigned i = 0; i < 15; i++) {
        assert(test_slotw_args[i] == (i == 0   ? (uint64_t)(uintptr_t)module->parent
                                      : i == 7 ? (uint64_t)(uintptr_t)module
                                      : i == 4 ? (uint64_t)(uintptr_t)out
                                      : i == 8 ? 1
                                               : i + 1));
    }
    uint64_t owner = lockstep_mix(SLOTW_PARENTED ^ lockstep_mix(0x56574 ^ slotw_fnv("storage_l_01")));
    uint64_t key = lockstep_seed(SLOTW_DOMAIN, 11175, owner, 1, 0, SLOTW_OWNER_PARENT);
    uint64_t want = key * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    want = (want >> 30) | (want << 34);
    assert(*test_slotw_word() == 0x1111 && test_slotw_seen[0] == want && slotw.parent == 1 &&
           slotw.draws == 5 && slotw.made == 5 && out[1] == 0x1028);
    uint64_t first[5];
    memcpy(first, test_slotw_seen, sizeof(first));
    /* Planted thread words (another count of earlier draws on the frame's word, another thread):
     * the same draws; a second walk of a shared owner (no key of its own) in the same tick walks
     * as ordinal 0 again: the same stream, whatever order X4 walks such modules in. */
    *test_slotw_word() = 0xdeadbeef;
    slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0);
    assert(*test_slotw_word() == 0xdeadbeef && !memcmp(first, test_slotw_seen, sizeof(first)));
    stats.issued = 11176;
    *test_slotw_word() = 0x7777;
    slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0);
    uint64_t again[5];
    memcpy(again, test_slotw_seen, sizeof(again));
    stats.issued = 11176;
    slotw.ordinal_tick = UINT64_MAX;
    *test_slotw_word() = 0x12345;
    slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0);
    assert(!memcmp(again, test_slotw_seen, sizeof(again)) && *test_slotw_word() == 0x12345);
    test_slotw_query(module, owner);
    /* The other group kind is another stream. */
    slotw.ordinal_tick = UINT64_MAX;
    slotw_entry((uint64_t)(uintptr_t)module, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0);
    assert(memcmp(again, test_slotw_seen, sizeof(again)));
}
/* X4's pick of 5 of a group's 6 mounts from a walk's draws: each draw takes r % (free mounts) of the
 * free list, which then loses it; the mask of the taken mounts. */
static unsigned test_slotw_mounts(const uint64_t *draws) {
    unsigned char free_list[6] = {0, 1, 2, 3, 4, 5};
    unsigned n = 6, mask = 0;
    for (unsigned i = 0; i < 5; i++) {
        unsigned at = (unsigned)(draws[i] % n);
        mask |= 1u << free_list[at];
        free_list[at] = free_list[--n];
    }
    return mask;
}
/* Two modules of one macro made in the same frame (no keys yet), on one keyed station or on none,
 * each with a group of 6 mounts for 5 parts: two PCs walk them in the other order on other frame
 * words, and each module gets the same 5 mounts on both. */
static void test_slotw_order(test_slotw_component *station) {
    static unsigned char macro[0x40];
    static test_slotw_component one, two;
    test_slotw_macro(macro, "prod_gen_01");
    /* Off the books: no rows, and the counters the later status test reads are put back. */
    int rows = slotw.rows_on;
    LONG64 calls = slotw.calls, keyed = slotw.keyed, created = slotw.created, parent = slotw.parent,
           unkeyed = slotw.unkeyed, threads = slotw.threads, ui = slotw.ui, draws = slotw.draws,
           keyset = slotw.keyset, drawset = slotw.drawset, made = slotw.made;
    slotw.rows_on = 0;
    test_slotw_draws = 5;
    for (unsigned parented = 0; parented < 2; parented++) {
        unsigned mounts[2][2];
        for (unsigned pc = 0; pc < 2; pc++) {
            memset(&one, 0, sizeof(one));
            memset(&two, 0, sizeof(two));
            one.runtime = 0x9101;
            two.runtime = 0x9102;
            one.macro = two.macro = macro;
            one.parent = two.parent = parented ? station : NULL;
            slotw.ordinal_tick = UINT64_MAX;
            stats.issued = 300;
            *test_slotw_word() = pc ? 0xabcdef12345ULL : 0x77;
            test_slotw_component *order[2] = {pc ? &two : &one, pc ? &one : &two};
            for (unsigned i = 0; i < 2; i++) {
                slotw_entry((uint64_t)(uintptr_t)order[i], 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0);
                mounts[pc][order[i] == &two] = test_slotw_mounts(test_slotw_seen);
            }
            assert(*test_slotw_word() == (pc ? 0xabcdef12345ULL : 0x77));
        }
        assert(mounts[0][0] == mounts[1][0] && mounts[0][1] == mounts[1][1]);
    }
    assert(!slotw.failures && slotw.calls == calls + 8 && slotw.parent == parent + 4 &&
           slotw.unkeyed == unkeyed + 4);
    slotw.rows_on = rows;
    slotw.calls = calls;
    slotw.keyed = keyed;
    slotw.created = created;
    slotw.parent = parent;
    slotw.unkeyed = unkeyed;
    slotw.threads = threads;
    slotw.ui = ui;
    slotw.draws = draws;
    slotw.keyset = keyset;
    slotw.drawset = drawset;
    slotw.made = made;
}
static void test_slotw_start(void) {
    slotw.native = test_slotw_walk;
    slotw.word_fn = test_slotw_word;
    slotw.lua_fn = test_slotw_lua;
    test_slotw_ui = 0;
    slotw.ui = 0;
    slotw.rows_on = 1;
    slotw.row_seq = 0;
    slotw.calls = slotw.keyed = slotw.created = slotw.parent = slotw.unkeyed = slotw.threads =
            slotw.failures = 0;
    slotw.draws = slotw.keyset = slotw.drawset = slotw.made = 0;
    slotw.ordinal_tick = UINT64_MAX;
    ui_thread = GetCurrentThreadId();
}
static void test_slot_walk(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_ids = world_identity_installed;
    world_identity_entry *prior = world_identities;
    unsigned prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x5a001, 0x56574) && world_identity_record(0x5a002, 0x43cda));
    static unsigned char macro_a[0x40], macro_b[0x40];
    test_slotw_macro(macro_a, "storage_l_01");
    test_slotw_macro(macro_b, "storage_m_02");
    static test_slotw_component station, module, orphan;
    memset(&station, 0, sizeof(station));
    memset(&module, 0, sizeof(module));
    memset(&orphan, 0, sizeof(orphan));
    station.runtime = 0x5a001;
    module.runtime = 0x9001;
    module.macro = macro_a;
    module.parent = &station;
    orphan.runtime = 0x9002;
    orphan.macro = macro_b;
    uint64_t out[3] = {0x1000, 0x1000, 0x2000};
    test_slotw_start();
    test_slotw_sequences(&module, out);
    test_slotw_other(&module, &orphan);
    test_slotw_order(&station);
    test_slotw_by_name();
    test_slotw_checks();
    test_slotw_sites();
    slotw.native = NULL;
    slotw.lua_fn = NULL;
    slotw.ui = 0;
    slotw.rows_on = 0;
    slotw.row_seq = 0;
    slotw.restored = 0;
    slotw.stage = "idle";
    slotw.calls = slotw.keyed = slotw.created = slotw.parent = slotw.unkeyed = slotw.threads =
            slotw.failures = 0;
    slotw.draws = slotw.keyset = slotw.drawset = slotw.made = 0;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    world_identity_installed = saved_ids;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("slot walk keyed word/planted words/owners/walk order/groups by name/rows/stubs/arm/sites "
           "tests PASS\n");
}
/* The pinned build (9.00 or a mapped build): both calls of 0x4fae20 with the group kind in
 * the 9th argument (the stack slot +0x40) and the module in rcx (r12), the walk's TLS word
 * reads (slot0+0x318, the inline PCG at the count and both index draws), and every pin. */
static void test_slot_walk_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt));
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
    unsigned char *saved_page = slotw.page;
    slotw.page = NULL;
    assert(slotw_state() == 0 && slotw_pins());
    assert(!memcmp(X4P(SLOTW_SITE_A - 0x1f), "\xc7\x44\x24\x40\x01\x00\x00\x00", 8) &&
           !memcmp(X4P(SLOTW_SITE_A - 3), "\x49\x8b\xcc", 3));
    assert(!memcmp(X4P(SLOTW_SITE_B - 0x1f), "\xc7\x44\x24\x40\x02\x00\x00\x00", 8) &&
           !memcmp(X4P(SLOTW_SITE_B - 3), "\x49\x8b\xcc", 3));
    assert(!memcmp(X4P(0x4fb5ea), "\xb8\x18\x03\x00\x00", 5) &&
           !memcmp(X4P(0x4fb610), "\x49\xb9\x2d\x7f\x95\x4c\x2d\xf4\x51\x58", 10));
    X4P(SLOTW_SITE_A - 0x8)[0] ^= 1;
    assert(!slotw_pins());
    X4P(SLOTW_SITE_A - 0x8)[0] ^= 1;
    X4P(SLOTW_SITE_B + 0x8)[0] ^= 1;
    assert(!slotw_pins());
    X4P(SLOTW_SITE_B + 0x8)[0] ^= 1;
    X4P(SLOTW_TARGET + 0x40)[0] ^= 1;
    assert(!slotw_pins());
    X4P(SLOTW_TARGET + 0x40)[0] ^= 1;
    X4P(SLOTW_DRAWS + 0x200)[0] ^= 1;
    assert(!slotw_pins());
    X4P(SLOTW_DRAWS + 0x200)[0] ^= 1;
    assert(slotw_pins());
    /* The walk's groups: r13 the tree's header ([r15+0x50]), r14 and [rbp-0x28] the group, at both places. */
    assert(!memcmp(X4P(slotw_name_places[0].site - 4), "\x4d\x8d\x6f\x50", 4) &&
           !memcmp(X4P(slotw_name_places[1].site - 4), "\x4d\x8d\x6f\x50", 4) &&
           !memcmp(X4P(slotw_name_places[1].back - 7), "\x4c\x8b\xf1\x48\x89\x4d\xd8", 7));
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        X4P(slotw_name_places[i].site)[0] ^= 1;
        assert(slotw_state() < 0);
        X4P(slotw_name_places[i].site)[0] ^= 1;
    }
    assert(slotw_state() == 0);
    slotw.page = saved_page;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("slot walk call sites, group kinds, group places, TLS draws and pins verified");
}
