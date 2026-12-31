/* Exercise a mapped image with synthetic game objects and stand-ins for both callbacks.
 * Check argument and register preservation, wraparound, bounded output and restoration. */
extern void test_dring_call(void *victim, void *source, float factor, double time, void *hull_hit,
                            void *shield_hit, uint64_t r15, const double *xmm67, void *target);
extern char test_dring_after[];
/* rcx, rdx, xmm2, xmm3 = the first four; then hull_hit, shield_hit (the call's 5th/6th), r15, &{xmm6,
 * xmm7}, the target */
__asm__(".text\n.p2align 4\n.globl test_dring_call\ntest_dring_call:\n"
        " pushq %r15\n subq $0x60,%rsp\n movdqu %xmm6,0x30(%rsp)\n movdqu %xmm7,0x40(%rsp)\n"
        " movq 0x90(%rsp),%rax\n movq %rax,0x20(%rsp)\n movq 0x98(%rsp),%rax\n movq %rax,0x28(%rsp)\n"
        " movq 0xa0(%rsp),%r15\n movq 0xa8(%rsp),%rax\n movsd (%rax),%xmm6\n movsd 8(%rax),%xmm7\n"
        " movq 0xb0(%rsp),%rax\n call *%rax\n"
        ".globl test_dring_after\ntest_dring_after:\n"
        " movdqu 0x30(%rsp),%xmm6\n movdqu 0x40(%rsp),%xmm7\n addq $0x60,%rsp\n popq %r15\n ret\n");
static unsigned test_dring_calls;
static void *test_dring_seen[6];
static float test_dring_factor;
static double test_dring_time;
/* X4's ApplyDamage stood in: the hull loses `time` (the test's amount), a shielded victim's shield
 * one point and its changed time becomes `time`; both flags set. */
static void test_dring_native(void *victim, void *source, float factor, double time, void *hull_hit,
                              void *shield_hit) {
    ++test_dring_calls;
    test_dring_seen[0] = victim;
    test_dring_seen[1] = source;
    test_dring_factor = factor;
    test_dring_seen[4] = hull_hit;
    test_dring_seen[5] = shield_hit;
    test_dring_time = time;
    unsigned char *v = victim;
    double hull;
    memcpy(&hull, v + 0x280, 8);
    hull -= time;
    memcpy(v + 0x280, &hull, 8);
    unsigned char *group;
    memcpy(&group, v + 0x290, 8);
    if (group) {
        double s;
        memcpy(&s, group + 0x68, 8);
        s -= 1;
        memcpy(group + 0x68, &s, 8);
        memcpy(group + 0x70, &time, 8);
    }
    if (hull_hit) {
        *(unsigned char *)hull_hit = 1;
    }
    if (shield_hit) {
        *(unsigned char *)shield_hit = 1;
    }
}
/* X4's Kill stood in (the kill ring's call through the trampoline is checked by its bytes) */
static unsigned test_kring_calls;
static void *test_kring_seen[2];
static int test_kring_reason;
static double test_kring_time;
static void test_kring_native(void *victim, int reason, void *killer, double time) {
    ++test_kring_calls;
    test_kring_seen[0] = victim;
    test_kring_seen[1] = killer;
    test_kring_reason = reason;
    test_kring_time = time;
}
static void *test_kring_frames[4];
static USHORT test_kring_capture(void **frames, unsigned max) {
    unsigned n = 0;
    for (; n < 4 && n < max; n++) {
        frames[n] = test_kring_frames[n];
    }
    return (USHORT)n;
}
static unsigned test_dring_rows(const char *text, const char *prefix) {
    unsigned n = 0;
    const size_t k = strlen(prefix);
    for (const char *p = text; p && *p;) {
        if (!strncmp(p, prefix, k)) {
            ++n;
        }
        p = strchr(p, '\n');
        if (p) {
            ++p;
        }
    }
    return n;
}

static void test_dring_refusals(const char *file) {
    stats.active = 0;
    ui_thread = GetCurrentThreadId();
    assert(!dring_arm(file) && !strcmp(dring_stage, "state"));
    stats.active = 1;
    assert(!dring_arm(NULL) && !strcmp(dring_stage, "path"));
    for (unsigned i = 0; i < DRING_SITES;
         i++) {   /* fail closed: any site that is not X4's call keeps the whole ring off */
        X4P(dring_sites[i].site)[2] ^= 0x10;
        assert(!dring_arm(file) && !strcmp(dring_stage, "pins") && pin_failed_rva == dring_sites[i].site &&
               !dring_any);
        X4P(dring_sites[i].site)[2] ^= 0x10;
    }
    X4P(KRING_NATIVE)[1] ^= 0x10;
    assert(!dring_arm(file) && !strcmp(dring_stage, "pins") && pin_failed_rva == KRING_NATIVE && !dring_any);
    X4P(KRING_NATIVE)[1] ^= 0x10;
    dring_native = test_dring_native;
    assert(dring_arm(file) && dring_installed && dring_intact && dring_arm(file) &&
           !strcmp(dring_stage, "armed"));
    assert(GetFileAttributesA(file) == INVALID_FILE_ATTRIBUTES);   /* the stale dump is gone at the arm */
}

static void test_dring_sites(unsigned char first[][5], const unsigned char *kfirst) {
    for (unsigned i = 0; i < DRING_SITES; i++) {
        unsigned char *at = X4P(dring_sites[i].site), view[5];
        int32_t d;
        memcpy(&d, at + 1, 4);
        assert(at[0] == 0xe8 && at + 5 + d == dring_page && memcmp(at, first[i], 5));
        assert(read_local(at, view, 5) && !memcmp(view, first[i], 5));   /* the pins read X4's bytes */
        assert(dring_overlaps(at + 4, 1) && !dring_overlaps(at + 5, 1) && !dring_overlaps(at - 1, 1));
        assert(dring_return[i] == at + 5);
    }
    /* Kill's entry: a jmp to the page's stub, the stub to the hook, the trampoline X4's first
     * instruction and back */
    {
        unsigned char *at = X4P(KRING_NATIVE), view[5];
        int32_t d;
        memcpy(&d, at + 1, 4);
        void *target;
        assert(at[0] == 0xe9 && at + 5 + d == dring_page + KRING_STUB && read_local(at, view, 5) &&
               !memcmp(view, kfirst, 5));
        assert(dring_overlaps(at, 1) && dring_overlaps(at + 4, 1) && !dring_overlaps(at + 5, 1));
        assert(dring_page[KRING_STUB] == 0xff && dring_page[KRING_STUB + 1] == 0x25);
        memcpy(&target, dring_page + KRING_STUB + 6, 8);
        assert(target == (void *)dring_kill_hook);
        const unsigned char *t = dring_page + KRING_TRAMPOLINE;
        assert(!memcmp(t, kring_head, KRING_HEAD) && t[5] == 0xff && t[6] == 0x25);
        memcpy(&target, t + 11, 8);
        assert(target == (void *)(at + 5));
    }
}

static void test_dring_objects(unsigned char *victim, unsigned char *group, unsigned char *bare,
                               unsigned char *sensor, unsigned char *owner) {
    static uint64_t tls[0x340 / 8];
    memset(victim, 0, 0x300);
    memset(group, 0, 0x100);
    memset(bare, 0, 0x300);
    memset(sensor, 0, 0x300);
    {
        uint64_t id = 0x5e121;
        memcpy(victim + 8, &id, 8);
        id = 0x7777;
        memcpy(bare + 8, &id, 8);
    }
    {
        double h = 1900, s = 500;
        memcpy(victim + 0x280, &h, 8);
        memcpy(bare + 0x280, &h, 8);
        memcpy(group + 0x68, &s, 8);
        const uint64_t figures[5] = {0x28, 0, 0, 0x40, 0x48}, changed = 0x70;
        memcpy(group + 0x28, figures, sizeof(figures));
        memcpy(group + 0x70, &changed, 8);
        void *g = group;
        memcpy(victim + 0x290, &g, 8);
    }
    {
        void *vt = X4P(0x2b19700);
        memcpy(sensor, &vt, 8);
        uint64_t id = 0xabc;
        memcpy(sensor + 8, &id, 8);
        void *o = owner;
        memcpy(sensor + 0x120, &o, 8);
        memcpy(owner, &vt, 8);
        id = 0xdef;
        memcpy(owner + 8, &id, 8);
        for (unsigned j = 0; j < DRING_FIELDS; j++) {
            uint64_t f = 0x100 + j;
            memcpy(sensor + dring_area_offsets[j], &f, 8);
        }
    }
    {
        double now = 12.5, prev = 12.25;
        memcpy(&tls[0x300 / 8], &now, 8);
        memcpy(&tls[0x328 / 8], &prev, 8);
        dring_test_tls = tls;
    }
}

static unsigned test_dring_area(unsigned char *victim, unsigned char *sensor, unsigned char *source) {
    unsigned char hit[2] = {0, 0};
    const double xmm[2] = {0.75, 1.5};
    memcpy(source, &(void *){X4P(0x2b19700)}, 8);
    memset(source + 8, 0x11, 40);
    stats.issued = 1935;
    /* through the site's stub and the asm entry, as the area handler's call makes it (its return
     * address taken for 0x87cd20's) */
    unsigned area = 0;
    while (dring_sites[area].kind != DRING_AREA) {
        ++area;
    }
    const unsigned char *kept = dring_return[area];
    dring_return[area] = (const unsigned char *)test_dring_after;
    test_dring_call(victim, source, 0.375f, 6.5, &hit[0], &hit[1], (uint64_t)(uintptr_t)sensor,
                    xmm, dring_page);
    dring_return[area] = kept;
    assert(test_dring_calls == 1 && test_dring_seen[0] == victim && test_dring_seen[1] == source &&
           test_dring_factor == 0.375f && test_dring_seen[4] == &hit[0] &&
           test_dring_seen[5] == &hit[1] && test_dring_time == 6.5 && hit[0] && hit[1]); /* unchanged, once */
    assert(dring_claimed == 1 && dring_area_claimed == 1 && dring_kept_kind[DRING_AREA] == 1);
    {
        const dring_entry *e = &dring_ring[0];
        double h0, h1;
        memcpy(&h0, &e->hull[0], 8);
        memcpy(&h1, &e->hull[1], 8);
        assert(e->seq == 1 && e->tick == 1935 && e->victim == 0x5e121 && e->kind == DRING_AREA &&
               e->site == 0x87cd20u && h0 == 1900 && h1 == 1893.5 && e->shielded == 3 && e->factor == 0x3ec00000u);
        assert(e->figures[0] == 0x28 && e->figures[1] == 0x40 && e->figures[2] == 0x48 && !e->figures[3]);
        assert(e->changed[0] == 0x70 && e->source_vt == 0x2b19700u &&
               e->strength[0] == 0x1111111111111111u && e->strength[4] == e->strength[0]);
        const dring_area *a = &dring_areas[0];
        double x6, x7, now;
        memcpy(&x6, &a->x6, 8);
        memcpy(&x7, &a->x7, 8);
        memcpy(&now, &a->now, 8);
        assert(a->seq == 1 && x6 == 0.75 && x7 == 1.5 && now == 12.5 && a->sensor_id == 0xabc &&
               a->owner_id == 0xdef && a->sensor_vt == 0x2b19700u && a->owner_vt == 0x2b19700u &&
               a->fields[0] == 0x100 && a->fields[DRING_FIELDS - 1] == 0x100 + DRING_FIELDS - 1);
    }
    return area;
}

static unsigned test_dring_collision(unsigned char *victim, unsigned char *bare, unsigned char *source) {
    /* a direct call from another site (the collision event's): a ring entry, no area entry; no shield
     * group */
    unsigned coll = 0;
    while (dring_sites[coll].kind != DRING_COLLISION) {
        ++coll;
    }
    dring_hook(bare, source, 1, 2.0, NULL, NULL, NULL, dring_return[coll]);
    assert(test_dring_calls == 2 && dring_claimed == 2 && dring_area_claimed == 1 &&
           dring_ring[1].kind == DRING_COLLISION && dring_ring[1].shielded == 0);
    /* nothing changed: no entry (X4 still called once) */
    {
        double t = 0;
        dring_hook(bare, source, 1, t, NULL, NULL, NULL, dring_return[coll]);
        assert(test_dring_calls == 3 && dring_claimed == 2);
    }
    /* not live: X4 called, nothing kept */
    InterlockedExchange(&dring_live, 0);
    dring_hook(victim, source, 1, 1.0, NULL, NULL, NULL, dring_return[coll]);
    InterlockedExchange(&dring_live, 1);
    assert(test_dring_calls == 4 && dring_claimed == 2);
    return coll;
}

static LONG64 test_dring_removals(unsigned char *victim, unsigned char *bare) {
    /* a kill through the entry's stub: one row (victim, reason, killer, hull, game time, the in-image
     * frames), X4's Kill once, its arguments unchanged; not live: X4's Kill, no row */
    kring_native = test_kring_native;
    kring_capture_test = test_kring_capture;
    test_kring_frames[0] = (void *)test_kring_capture;
    test_kring_frames[1] = X4P(0x8be8c0u);
    test_kring_frames[2] = X4P(0x834c95u);
    test_kring_frames[3] = NULL;
    stats.issued = 307;
    ((kring_fn)(void *)(dring_page + KRING_STUB))(victim, 7, bare, 3.25);
    assert(test_kring_calls == 1 && test_kring_seen[0] == victim && test_kring_seen[1] == bare &&
           test_kring_reason == 7 && test_kring_time == 3.25 && kring_claimed == 1);
    {
        const kring_entry *k = &kring_ring[0];
        double h, t;
        memcpy(&h, &k->hull, 8);
        memcpy(&t, &k->time, 8);
        assert(k->seq == 1 && k->tick == 307 && k->victim == 0x5e121 && k->killer == 0x7777 &&
               k->reason == 7 && t == 3.25 && k->thread == GetCurrentThreadId());
        assert(k->frames[0] == 0x8be8c0u && k->frames[1] == 0x834c95u && k->frames[2] == 0 &&
               k->caller == 0); /* the test's own frames left out */
        char row[512];
        assert(kring_entry_text(k, 1, row, sizeof(row)) > 0 && strstr(row, "K seq=1 tick=307 ") &&
               strstr(row, " reason=7 killer=r7777 krt=7777 ") && strstr(row, " rt=5e121 ") &&
               strstr(row, " frames=8be8c0,834c95,0,0,0,0\n"));
        (void)h;
    }
    dring_kill_hook(victim, 13, NULL, 1.0);
    assert(test_kring_calls == 2 && kring_claimed == 2 && kring_ring[1].killer == 0 &&
           kring_ring[1].reason == 13);
    {
        char row[512];
        assert(kring_entry_text(&kring_ring[1], 2, row, sizeof(row)) > 0 &&
               strstr(row, " reason=13 killer=- "));
    }
    InterlockedExchange(&dring_live, 0);
    dring_kill_hook(victim, 1, NULL, 1.0);
    InterlockedExchange(&dring_live, 1);
    assert(test_kring_calls == 3 && kring_claimed == 2);
    for (unsigned i = 0; i < 2u * KRING_ENTRIES; i++) {
        dring_kill_hook(i & 1 ? victim : bare, 0xd, NULL, 0.5);
    }
    /* a missile that meets something: a row among all kills, and one in the missiles' own ring */
    {
        static unsigned char missile[0x300];
        const uint64_t id = 0x9999;
        memcpy(missile, &(void *){X4P(X4_RVA_MISSILE_VTABLE)}, 8);
        memcpy(missile + 8, &id, 8);
        assert(mring_claimed == 0);
        dring_kill_hook(missile, 17, bare, 0.5);
        assert(mring_claimed == 1 && mring_ring[0].seq == 1 && mring_ring[0].tick == 307 &&
               mring_ring[0].victim == 0x9999 && mring_ring[0].killer == 0x7777 && mring_ring[0].reason == 17);
    }
    const LONG64 kills = kring_claimed;
    assert(kills == 3 + 2 * (LONG64)KRING_ENTRIES && test_kring_calls == 4 + 2 * KRING_ENTRIES);
    return kills;
}

static void test_dring_report(const char *file, LONG64 claimed, LONG64 areas, LONG64 kills) {
    {
        FILE *f = fopen(file, "rb");
        assert(f);
        static char text[DRING_FILE_MAX + 1];
        const size_t got = fread(text, 1, DRING_FILE_MAX, f);
        fclose(f);
        text[got] = 0;
        assert(got > 0 && got < DRING_FILE_MAX); /* under the report's per-file budget at full rings */
        char head[200];
        snprintf(head, sizeof(head),
                 "DAMAGE_RING_1 tick=%llu entries=%lld kept=%u areas=%lld kept_areas=%u kills=%lld "
                 "kept_kills=%u\n",
                 (unsigned long long)stats.issued, (long long)claimed, DRING_ENTRIES, (long long)areas,
                 DRING_AREAS, (long long)kills, KRING_ENTRIES);
        assert(!strncmp(text, head, strlen(head)));
#ifndef X4MP_RUST_HIT_NATIVE
        /* the shots: the oldest kept first, the target's published speed in front of its flight state's */
        const char *shot = strstr(text, "\nS ");
        assert(test_dring_rows(text, "S 9") == HITN_SHOTS_KEPT && shot && !strncmp(shot, "\nS 9000003 ", 11) &&
               strstr(shot, " 00000001,00000002,00000003 00000004,00000005,00000006/00000007,00000008,00000009\nS 9000004 "));
#endif
#ifndef X4MP_RUST_REGION_CAMERA
        /* the places scripts asked about: the newest first, X4's answer only where it was another one */
        assert(test_dring_rows(text, "P ") == 2 &&
               strstr(text, "\nP 71 3 0000000000000009 move.generic r7 r8 40a00000,00000000,00000000 "
                            "447a0000,41700000,00000000 c1100000,00000000,00000000\n"
                            "P 70 0 0000000000000000 - r7 r8 40a00000,00000000,00000000 40a00000,00000000,00000000 =\n"));
#endif
        assert(test_dring_rows(text, "D seq=") == DRING_ENTRIES &&
               test_dring_rows(text, "A seq=") == DRING_AREAS &&
               test_dring_rows(text, "K seq=") == KRING_ENTRIES &&
               strstr(text, "\nM 307 r9999 reason=17 met=r7777 ") && strstr(text, "\nEND rows=") &&
               strstr(text, "cut=0\n"));
        char want[64];
        snprintf(want, sizeof(want), "\nD seq=%lld tick=", (long long)(claimed - DRING_ENTRIES + 1));
        assert(strstr(text, want)); /* the oldest kept */
        snprintf(want, sizeof(want), "\nK seq=%lld tick=", (long long)kills);
        assert(strstr(text, want));
        snprintf(want, sizeof(want), "\nD seq=%lld tick=", (long long)(claimed - DRING_ENTRIES));
        assert(!strstr(text, want));
        snprintf(want, sizeof(want), "\nA seq=%lld tick=", (long long)areas);
        assert(strstr(text, want));
        assert(strstr(text, " kind=area site=87cd20 ") && strstr(text, " kind=collision site=519f7c ") &&
               strstr(text, " rt=5e121 "));
        assert(strstr(text, " sensor=2b19700:") && strstr(text, " owner=2b19700:") &&
               strstr(text, " fields=100,101,"));
        const char *d = strstr(text, "\nD seq=");
        assert(d && strchr(d + 1, '\n') - (d + 1) < 300); /* a ring row's width */
    }
    remove(file);
}

static void test_dring_wrap(const char *file, LONG64 kills, unsigned char *victim, unsigned char *bare,
                            unsigned char *source, unsigned char *sensor, unsigned area, unsigned coll) {
    /* the wrap: three rings' worth, the oldest overwritten, the dump oldest first, bounded */
    for (unsigned i = 0; i < 3u * DRING_ENTRIES; i++) {
        stats.issued = 2000 + i / 7;
        dring_hook(i % 5 ? bare : victim, source, 1, 0.001, NULL, NULL,
                   (const uint64_t[3]){(uint64_t)(uintptr_t)sensor, 0, 0}, dring_return[i % 3 ? coll : area]);
    }
    const LONG64 claimed = dring_claimed, areas = dring_area_claimed;
    assert(claimed == 2 + 3 * (LONG64)DRING_ENTRIES && areas > (LONG64)DRING_AREAS);
    unsigned rows = 0, torn = 0, shots = 0, places = 0;
#ifndef X4MP_RUST_HIT_NATIVE
    /* and more shots than are kept, each row as wide as one gets */
    for (unsigned i = 0; i < HITN_SHOTS_KEPT; i++) {
        hitn_shots_kept[i] = (hitn_shot_kept){9000000u + i, UINT64_MAX, UINT64_MAX, UINT64_MAX,
                                              {1, 2, 3},    {{4, 5, 6}, {7, 8, 9}}};
    }
    hitn_shots_seen = HITN_SHOTS_KEPT + 3u;
    shots = HITN_SHOTS_KEPT;
#endif
#ifndef X4MP_RUST_REGION_CAMERA
    const LONG64 places_seen = rc_places_seen;
    rc_places_kept[0] = (rc_place_kept){70, 0, 7, 8, 0, {5, 0, 0}, {5, 0, 0}, {5, 0, 0}, "-"};
    rc_places_kept[1] = (rc_place_kept){71, 9, 7, 8, 3, {5, 0, 0}, {-9, 0, 0}, {1000, 15, 0}, "move.generic"};
    rc_places_seen = 2;
    places = 2;
#endif
    assert(dring_write(NULL, 7, &rows, &torn) && torn == 0 &&
           rows == DRING_ENTRIES + DRING_AREAS + KRING_ENTRIES + 1 + shots + places);
    char status[1024];
    assert(dring_status(status, sizeof(status)) > 0 &&
           strstr(status, "installed=1 intact=1 stage=armed sites=13 ") && strstr(status, ",area:") &&
           strstr(status, " kills="));
    char out[256];
    assert(dring_dump(out, sizeof(out)) && strstr(out, "ok=1 ") && dring_dumps == 1);
#ifndef X4MP_RUST_HIT_NATIVE
    hitn_shots_seen = 0;
#endif
#ifndef X4MP_RUST_REGION_CAMERA
    rc_places_seen = places_seen;
#endif
    test_dring_report(file, claimed, areas, kills);
}

static void test_dring_restore(unsigned char first[][5], const unsigned char *kfirst) {
    /* a foreign change of a site: counted once, no stop; the restore leaves it and puts back none
     * until it is ours again */
    X4P(dring_sites[4].site)[3] ^= 1;
    dring_check();
    dring_check();
    assert(!dring_intact && dring_failures == 1 && !strcmp(dring_stage, "site_changed"));
    dring_restore();
    assert(dring_installed && !strcmp(dring_stage, "restore_foreign"));
    X4P(dring_sites[4].site)[3] ^= 1;
    dring_restore();
    assert(!dring_installed && dring_restored && !dring_any && !dring_overlaps(X4P(dring_sites[0].site), 5));
    for (unsigned i = 0; i < DRING_SITES; i++) {
        assert(!memcmp(X4P(dring_sites[i].site), first[i], 5));
    }
    assert(!memcmp(X4P(KRING_NATIVE), kfirst, 5) &&
           !dring_overlaps(X4P(KRING_NATIVE), 5)); /* Kill's entry is X4's again */
    kring_native = NULL;
    kring_capture_test = NULL;
    kring_claimed = 0;
    memset(kring_ring, 0, sizeof(kring_ring));
    mring_claimed = 0;
    memset(mring_ring, 0, sizeof(mring_ring));
    VirtualFree(dring_page, 0, MEM_RELEASE);
    dring_page = NULL;
    dring_native = NULL;
    dring_test_tls = NULL;
    dring_restored = 0;
    dring_failures = 0;
    dring_dumps = 0;
    dring_stage = "off";
    dring_claimed = dring_area_claimed = dring_calls = dring_unread = 0;
    for (unsigned k = 0; k < DRING_KINDS; k++) {
        dring_kept_kind[k] = 0;
    }
    dring_path[0] = 0;
    memset(dring_ring, 0, sizeof(dring_ring));
    memset(dring_areas, 0, sizeof(dring_areas));
}

static void test_damage_ring_native_image(const char *path) {
    unsigned char *prior = image;
    const DWORD saved_ui = ui_thread;
    const uint32_t saved_active = stats.active;
    const uint64_t saved_issued = stats.issued;
    image = test_pmath_map(path);
    unsigned char first[DRING_SITES][5], kfirst[5];
    memcpy(kfirst, X4P(KRING_NATIVE), 5);
    assert(!memcmp(kfirst, kring_head, KRING_HEAD)); /* both images: Kill's first instruction */
    for (unsigned i = 0; i < DRING_SITES; i++) {
        memcpy(first[i], X4P(dring_sites[i].site), 5);
        assert(dring_site_native(i));
    } /* both images: X4's calls */
    char tmp[MAX_PATH];
    DWORD n = GetTempPathA(sizeof(tmp), tmp);
    assert(n > 0 && n < sizeof(tmp) - 48);
    char file[MAX_PATH];
    snprintf(file, sizeof(file), "%sx4lan-damage-ring-test-%lu.txt", tmp,
             (unsigned long)GetCurrentProcessId());
    FILE *stale = fopen(file, "wb");
    assert(stale);
    fputs("an earlier game's dump\n", stale);
    fclose(stale);
    test_dring_refusals(file);
    test_dring_sites(first, kfirst);
    /* the victim: hull 1900, a shield group of 500 */
    static unsigned char victim[0x300], group[0x100], bare[0x300], sensor[0x300], owner[0x40];
    test_dring_objects(victim, group, bare, sensor, owner);
    unsigned char source[48];
    const unsigned area = test_dring_area(victim, sensor, source);
    const unsigned coll = test_dring_collision(victim, bare, source);
    const LONG64 kills = test_dring_removals(victim, bare);
    test_dring_wrap(file, kills, victim, bare, source, sensor, area, coll);
    test_dring_restore(first, kfirst);
    stats.active = saved_active;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("damage ring on X4.exe: 13 call sites + Kill's entry pinned, the stub and entry, X4 once, "
         "the area inputs, kill rows, wrap, dump, tamper, restore PASS");
}
