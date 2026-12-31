#include "x4/id_maps/banks.h"

/* determinism/creation/id_maps.h: two X4 "processes" with different pasts (one played four rounds of allocations and
 * frees in several banks, one fresh) give the same IDs after idm_canon, for the same "load" and the same
 * play; used slots stay with their generations; a used slot above bank 0 refuses with nothing changed;
 * the site on the 9.00 image. The map model is X4's (AssignNewID 0x34dde0 / 0x47d050, EnsureFreeSlots
 * 0x47d1c0, Remove 0x47ac00) as read in the binary. */
typedef struct {
    __attribute__((aligned(16))) unsigned char m[0x98];
    unsigned char *banks[IDM_BANKS];
} tidm_map;
static unsigned char *tidm_entry(unsigned char *map, uint32_t slot, unsigned *e) {
    unsigned char *bank = idm_bank(map, (slot - 1u) >> 15);
    assert(bank);
    return idm_group(bank, (slot - 1u) & 0x7fffu, e);
}
static uint64_t *tidm_link(unsigned char *map, uint32_t slot) {
    unsigned e;
    unsigned char *g = tidm_entry(map, slot, &e);
    return (uint64_t *)(g + e * 8u);
}
static uint32_t *tidm_u32(unsigned char *map, unsigned off) {
    return (uint32_t *)(map + off);
}
/* EnsureFreeSlots: below 0x2000 free, the next empty bank (fresh, zeroed) linked at the tail. */
static void tidm_ensure(unsigned char *map) {
    while (*tidm_u32(map, IDM_F_FREE) < 0x2000u) {
        unsigned b = 0;
        while (b < IDM_BANKS && idm_bank(map, b)) {
            ++b;
        }
        assert(b < IDM_BANKS);
        unsigned char *bank = calloc(1, IDM_BANK_BYTES);
        assert(bank);
        memcpy(map + IDM_F_BANKS + b * 8u, &bank, 8);
        const uint32_t first = b * IDM_BANK_SLOTS + 1u, n = idm_bank_slots(b);
        uint32_t prev = *tidm_u32(map, IDM_F_TAIL);
        if (prev) {
            uint64_t *p = tidm_link(map, prev);
            *p = (*p & 0xffffffffULL) | ((uint64_t)first << 32);
        } else {
            *tidm_u32(map, IDM_F_HEAD) = first;
        }
        for (uint32_t s = first; s < first + n; s++) {
            *tidm_link(map, s) = prev | ((uint64_t)(s + 1u < first + n ? s + 1u : 0u) << 32);
            prev = s;
        }
        *tidm_u32(map, IDM_F_TAIL) = prev;
        *tidm_u32(map, IDM_F_FREE) += n;
    }
}
static uint64_t tidm_assign(unsigned char *map, void *object) {
    tidm_ensure(map);
    const uint32_t slot = *tidm_u32(map, IDM_F_HEAD);
    assert(slot);
    unsigned e;
    unsigned char *g = tidm_entry(map, slot, &e);
    const uint32_t next = (uint32_t)(*(uint64_t *)(g + e * 8u) >> 32);
    *tidm_u32(map, IDM_F_HEAD) = next;
    if (next) {
        uint64_t *n = tidm_link(map, next);
        *n &= 0xffffffff00000000ULL;
    } else {
        *tidm_u32(map, IDM_F_TAIL) = 0;
    }
    *(uint64_t *)(g + e * 8u) = (uint64_t)(uintptr_t)object;
    *(uint32_t *)(g + 0x1c) |= 1u << (16u + 4u * e);
    ++*tidm_u32(map, IDM_F_LIVE);
    --*tidm_u32(map, IDM_F_FREE);
    ++*(uint64_t *)(map + IDM_F_INSERTS);
    if (*tidm_u32(map, IDM_F_PEAK) < *tidm_u32(map, IDM_F_LIVE)) {
        *tidm_u32(map, IDM_F_PEAK) = *tidm_u32(map, IDM_F_LIVE);
    }
    return ((uint64_t)idm_generation(idm_bank(map, (slot - 1u) >> 15), (slot - 1u) & 0x7fffu) << 18) | slot;
}
static int tidm_remove(unsigned char *map, uint64_t id) {
    const uint32_t slot = (uint32_t)id & 0x3ffffu;
    if (!slot || !idm_bank(map, (slot - 1u) >> 15)) {
        return 0;
    }
    unsigned e;
    unsigned char *g = tidm_entry(map, slot, &e);
    if (!((*(uint32_t *)(g + 0x1c) >> (16u + 4u * e)) & 1u) ||
        idm_generation(idm_bank(map, (slot - 1u) >> 15), (slot - 1u) & 0x7fffu) != ((id >> 18) & 0xffffu)) {
        return 0;
    }
    *(uint32_t *)(g + 0x1c) &= ~(0xfu << (16u + 4u * e));
    uint32_t *gen = (uint32_t *)(g + 0x18u + (e >> 1) * 4u);
    const unsigned sh = (e & 1u) * 16u;
    const uint32_t ng = (((*gen >> sh) & 0xffffu) + 1u) & 0xffffu;
    *gen = (*gen & ~(0xffffu << sh)) | (ng << sh);
    const uint32_t tail = *tidm_u32(map, IDM_F_TAIL);
    *(uint64_t *)(g + e * 8u) = tail;
    if (tail) {
        uint64_t *t = tidm_link(map, tail);
        *t = (*t & 0xffffffffULL) | ((uint64_t)slot << 32);
    } else {
        *tidm_u32(map, IDM_F_HEAD) = slot;
    }
    *tidm_u32(map, IDM_F_TAIL) = slot;
    --*tidm_u32(map, IDM_F_LIVE);
    ++*tidm_u32(map, IDM_F_FREE);
    if (*tidm_u32(map, IDM_F_GENERATION) < ng) {
        *tidm_u32(map, IDM_F_GENERATION) = ng;
    }
    return 1;
}
/* A small xorshift: the "pasts" and the "play" are fixed sequences. */
static uint64_t tidm_rng(uint64_t *s) {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    return *s;
}
/* A world: n objects made, then play: steps of a make and some frees in an order this seed fixes. ids out
 * (n_out). */
static void tidm_world(unsigned char *map, uint64_t seed, unsigned made, unsigned steps, uint64_t *ids,
                       unsigned *count) {
    static uint64_t live[200000];
    unsigned n = 0;
    for (unsigned i = 0; i < made; i++) {
        live[n++] = tidm_assign(map, (void *)(uintptr_t)(0x1000u + i));
    }
    for (unsigned s = 0; s < steps; s++) {
        const uint64_t id = tidm_assign(map, (void *)(uintptr_t)(0x900000u + s));
        live[n++] = id;
        if (ids) {
            ids[(*count)++] = id;
        }
        if (n > 1 && (tidm_rng(&seed) & 3u) == 0) {
            const unsigned k = (unsigned)(tidm_rng(&seed) % n);
            assert(tidm_remove(map, live[k]));
            live[k] = live[--n];
        }
    }
    if (!ids) {
        for (unsigned i = 0; i < n; i++) {
            assert(tidm_remove(map, live[i]));
        }
    }
    /* the teardown */
}
static void tidm_free_banks(unsigned char *map) {
    for (unsigned b = 0; b < IDM_BANKS; b++) {
        free(idm_bank(map, b));
        void *none = NULL;
        memcpy(map + IDM_F_BANKS + b * 8u, &none, 8);
    }
}
static uint64_t test_idm_reset_args[4];
static void test_idm_reset_stub(uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    test_idm_reset_args[0] = a;
    test_idm_reset_args[1] = b;
    test_idm_reset_args[2] = c;
    test_idm_reset_args[3] = d;
}
static void tidm_same_world(unsigned char *ma, unsigned char *mb, unsigned char *mc, unsigned char *md,
                            uint64_t keep_c) {
    /* The same "load" and the same play on both: every ID equal (into bank 2, with frees coming back). */
    static uint64_t ia[60000], ib[60000];
    unsigned na = 0, nb = 0;
    tidm_world(ma, 4242, 30000, 50000, ia, &na);
    tidm_world(mb, 4242, 30000, 50000, ib, &nb);
    assert(na == nb && !memcmp(ia, ib, na * 8u) && idm_bank(ma, 2) && idm_next(ma) == idm_next(mb));
    /* And on a process that has never used the map: started again for a Resync while the others kept running. */
    static tidm_map n;
    memset(&n, 0, sizeof(n));
    idm_result_t r;
    assert(idm_canon(n.m, &r) && r.done && !strcmp(r.why, "fresh"));
    nb = 0;
    tidm_world(n.m, 4242, 30000, 50000, ib, &nb);
    assert(na == nb && !memcmp(ia, ib, na * 8u) && idm_next(ma) == idm_next(n.m));
    tidm_free_banks(n.m);
    na = nb = 0;
    tidm_world(mc, 99, 5000, 8000, ia, &na);
    tidm_world(md, 99, 5000, 8000, ib, &nb);
    assert(na == nb && !memcmp(ia, ib, na * 8u));
    /* The kept object is X4's: found at its ID, removed by X4 as ever. */
    assert(tidm_remove(mc, keep_c) && !tidm_remove(mc, keep_c));
}

static void tidm_refusals(void) {
    idm_result_t r;
    /* Refused, nothing changed: a used slot above bank 0. */
    static tidm_map e;
    memset(&e, 0, sizeof(e));
    unsigned char *me = e.m;
    for (unsigned i = 0; i < IDM_BANK_SLOTS + 10u; i++) {
        tidm_assign(me, (void *)(uintptr_t)(i + 1u));
    }
    unsigned char before[0x98];
    memcpy(before, me, sizeof(before));
    assert(!idm_canon(me, &r) && !strcmp(r.why, "used_above") && r.why_bank == 1 &&
           !memcmp(before, me, sizeof(before)));
    /* Fields that do not fit an empty table refuse. */
    static tidm_map f;
    memset(&f, 0, sizeof(f));
    *tidm_u32(f.m, IDM_F_LIVE) = 3;
    assert(!idm_canon(f.m, &r) && !strcmp(r.why, "fields"));
    tidm_free_banks(me);
}

static void tidm_load_hook(void) {
    /* Through the hook: X4's reset first, then (armed, once) the canon; unarmed, nothing. */
    static tidm_map g, h;
    memset(&g, 0, sizeof(g));
    memset(&h, 0, sizeof(h));
    unsigned char *mg = g.m, *mh = h.m;
    InitializeCriticalSection((CRITICAL_SECTION *)(mg + 0x10));
    InitializeCriticalSection((CRITICAL_SECTION *)(mh + 0x10));
    tidm_assign(mh, (void *)(uintptr_t)0x77);
    tidm_world(mg, 1, 100, 100, NULL, NULL);
    tidm_world(mh, 2, 100, 100, NULL, NULL);
    idm_map_test[0] = mg;
    idm_map_test[1] = mh;
    idm_original = test_idm_reset_stub;
    idm_loads = idm_resets = idm_refusals = 0;
    idm_world_reset(1, 2, 3, 4);
    assert(idm_loads == 1 && !idm_resets && idm_next(mg) != ((1ULL << 18) | 1u) &&
           test_idm_reset_args[0] == 1 && test_idm_reset_args[3] == 4);
    InterlockedExchange(&idm_armed, 1);
    idm_world_reset(1, 2, 3, 4);
    assert(idm_loads == 2 && idm_resets == 2 && !idm_armed && idm_next(mh) == ((1ULL << 18) | 2u));
    /* The orders' map is that of an X4 that has just begun, and gives the same numbers from now on. */
    static tidm_map n;
    memset(&n, 0, sizeof(n));
    assert(!memcmp(mg + IDM_F_INSERTS, n.m + IDM_F_INSERTS, IDM_F_BANKS + IDM_BANKS * 8u - IDM_F_INSERTS) &&
           !strcmp(idm_result[0].why, "as_new") && !idm_result[0].next_after);
    for (unsigned i = 1; i <= 100; i++) {
        assert(tidm_assign(mg, (void *)(uintptr_t)0x77) == i && tidm_assign(n.m, (void *)(uintptr_t)0x77) == i);
    }
    tidm_free_banks(n.m);
    idm_map_test[0] = idm_map_test[1] = NULL;
    idm_original = NULL;
    DeleteCriticalSection((CRITICAL_SECTION *)(mg + 0x10));
    DeleteCriticalSection((CRITICAL_SECTION *)(mh + 0x10));
    tidm_free_banks(mg);
    tidm_free_banks(mh);
}

/* A world left two things in bank 0 and two in the last bank, the one of perf/sector_owner/numbers (among
 * them a number nobody has and an object that has another number by now). The next world begins with the same
 * numbers as on a PC where nothing was left, and the ends of the old things take none of them. Of the accounts
 * the one in bank 0 keeps its number. */
static void tidm_outlived(void) {
    static tidm_map g, h;
    memset(&g, 0, sizeof(g));
    memset(&h, 0, sizeof(h));
    unsigned char *mg = g.m, *mh = h.m;
    InitializeCriticalSection((CRITICAL_SECTION *)(mg + 0x10));
    InitializeCriticalSection((CRITICAL_SECTION *)(mh + 0x10));
    uint64_t left[4][2] = {{0x11, 0}, {0x22, 0}, {0x33, 0}, {0x44, 0}}, account[2] = {0x55, 0};
    left[0][1] = tidm_assign(mg, left[0]);
    left[1][1] = tidm_assign(mg, left[1]) + 1u; /* it has another one by now */
    account[1] = tidm_assign(mh, account);
    unsigned char *own = calloc(1, IDM_BANK_BYTES);
    assert(own);
    memcpy(mg + IDM_F_BANKS + 7u * 8u, &own, 8);
    for (unsigned i = 0; i < 2; i++) { /* slots 1 and 2 of bank 7, generation 1; the second is nobody's */
        *(uint64_t *)(own + i * 8u) = i ? 0 : (uint64_t)(uintptr_t)left[2];
        *(uint32_t *)(own + 0x18) |= 1u << (16u * i);
        *(uint32_t *)(own + 0x1c) |= 1u << (16u + 4u * i);
    }
    left[2][1] = (1ULL << 18) | (7u * IDM_BANK_SLOTS + 1u);
    const uint64_t other = left[1][1];
    idm_map_test[0] = mg;
    idm_map_test[1] = mh;
    idm_original = test_idm_reset_stub;
    idm_loads = idm_resets = idm_refusals = 0;
    InterlockedExchange(&idm_armed, 1);
    idm_world_reset(1, 2, 3, 4);
    assert(idm_resets == 2 && !idm_refusals && idm_result[0].done && !idm_result[0].used &&
           idm_result[0].dropped == 1 && !idm_next(mg) && !idm_bank(mg, 0));
    assert(idm_outlived[0].numbers == 4 && idm_outlived[0].objects == 2 &&
           idm_outlived[0].vtable == (uint32_t)(0x11u - (uint64_t)(uintptr_t)image));
    assert(!left[0][1] && left[1][1] == other && !left[2][1]);
    assert(account[1] == 1 && !idm_outlived[1].numbers && idm_next(mh) == ((1ULL << 18) | 2u));
    char out[1024];
    assert(idm_status(out, sizeof(out)) && strstr(out, " orders_outlived=4/2/") &&
           strstr(out, " accounts_outlived=0/0/0"));
    idm_map_test[0] = idm_map_test[1] = NULL;
    idm_original = NULL;
    DeleteCriticalSection((CRITICAL_SECTION *)(mg + 0x10));
    DeleteCriticalSection((CRITICAL_SECTION *)(mh + 0x10));
    free(own);
    tidm_free_banks(mg);
    tidm_free_banks(mh);
}

static void tidm_verify_links(unsigned char *ma) {
    /* Bank 0 linked as EnsureFreeSlots links it: slot s to s-1 and s+1, unused, generation 0 as X4 makes a bank. */
    for (uint32_t s = 1; s <= IDM_BANK_SLOTS; s++) {
        assert(*tidm_link(ma, s) ==
               ((uint64_t)(s - 1u) | ((uint64_t)(s < IDM_BANK_SLOTS ? s + 1u : 0u) << 32)));
        assert(!idm_used(idm_bank(ma, 0), s - 1u) && !idm_generation(idm_bank(ma, 0), s - 1u));
    }
}

static unsigned tidm_histories(unsigned char *ma, unsigned char *mb) {
    /* Process A: four rounds of a busy world (into bank 3), each torn down. Process B: one small round. */
    for (unsigned round = 0; round < 4; round++) {
        tidm_world(ma, 0x9e3779b97f4a7c15ULL + round, 40000u + round * 9000u, 30000u, NULL, NULL);
    }
    tidm_world(mb, 77, 500, 300, NULL, NULL);
    unsigned banks_a = 0;
    for (unsigned k = 0; k < IDM_BANKS; k++) {
        banks_a += idm_bank(ma, k) != NULL;
    }
    assert(banks_a >= 3 && !idm_bank(mb, 1) && idm_next(ma) != idm_next(mb) && !*tidm_u32(ma, IDM_F_LIVE));
    return banks_a;
}
static void test_id_maps(void) {
    static tidm_map a, b;
    memset(&a, 0, sizeof(a));
    memset(&b, 0, sizeof(b));
    unsigned char *ma = a.m, *mb = b.m;
    idm_result_t r;
    /* As GameClient::Init left it: nothing to do. */
    assert(idm_canon(ma, &r) && r.done && !strcmp(r.why, "fresh") && !idm_next(ma));
    const unsigned banks_a = tidm_histories(ma, mb);
    /* One object of each process's life, made first in both (slot 1 when fresh) and alive across the
     * rounds: X4's own. */
    static tidm_map c, d;
    memset(&c, 0, sizeof(c));
    memset(&d, 0, sizeof(d));
    unsigned char *mc = c.m, *md = d.m;
    const uint64_t keep_c = tidm_assign(mc, (void *)(uintptr_t)0x77),
                   keep_d = tidm_assign(md, (void *)(uintptr_t)0x77);
    assert(keep_c == 1 && keep_d == 1);
    for (unsigned round = 0; round < 3; round++) {
        tidm_world(mc, 0x1234 + round, 20000, 20000, NULL, NULL);
    }
    tidm_world(md, 5, 10, 10, NULL, NULL);
    assert(idm_next(mc) != idm_next(md));
    /* The canon: the same state from any past. */
    assert(idm_canon(ma, &r) && r.done && !strcmp(r.why, "canonical") && !r.used &&
           r.unused == IDM_BANK_SLOTS && r.dropped == banks_a - 1u && r.next_after == 1u);
    assert(*tidm_u32(ma, IDM_F_HEAD) == 1 && *tidm_u32(ma, IDM_F_TAIL) == IDM_BANK_SLOTS &&
           *tidm_u32(ma, IDM_F_FREE) == IDM_BANK_SLOTS && !*tidm_u32(ma, IDM_F_LIVE) &&
           !*tidm_u32(ma, IDM_F_GENERATION) && !*(uint64_t *)(ma + IDM_F_INSERTS) && !idm_bank(ma, 1));
    assert(idm_canon(mb, &r) && r.done && !r.dropped && r.next_after == 1u);
    assert(idm_canon(mc, &r) && r.used == 1 && r.unused == IDM_BANK_SLOTS - 1u &&
           r.next_after == ((1ULL << 18) | 2u) && r.used_digest);
    const uint64_t digest_c = r.used_digest;
    assert(idm_canon(md, &r) && r.used == 1 && r.next_after == ((1ULL << 18) | 2u) &&
           r.used_digest == digest_c);
    tidm_verify_links(ma);
    tidm_same_world(ma, mb, mc, md, keep_c);
    tidm_refusals();
    /* The status names both maps. */
    {
        char out[1024];
        idm_map_test[0] = ma;
        idm_map_test[1] = mc;
        assert(idm_status(out, sizeof(out)) && strstr(out, "orders=") && strstr(out, "accounts="));
        idm_map_test[0] = idm_map_test[1] = NULL;
    }
    tidm_load_hook();
    tidm_outlived();
    tidm_free_banks(ma);
    tidm_free_banks(mb);
    tidm_free_banks(mc);
    tidm_free_banks(md);
    puts("id maps: two processes with different pasts hand out the same "
         "IDs after the canon, one that never used the map too, used slots kept, refusals, the hook once "
         "per arming PASS");
}
static void tidm_check_instructions(void) {
    /* GameClient::Init stores each map at its global (mov [rip+d32],rax with the vtable lea before it, as
     * decompiled). The AssignNewIDs read their map's global: 0x34dde0 (orders) and 0x474450
     * (accounts): mov rbx/rsi,[rip+d32]. */
    static const uint32_t assign[IDM_MAPS] = {0x34dde0u, 0x474450u};
    for (unsigned k = 0; k < IDM_MAPS; k++) {
        int found = 0;
        for (unsigned i = 0; i < 0x40 && !found; i++) {
            const unsigned char *p = X4P(assign[k] + i);
            if ((p[0] == 0x48 || p[0] == 0x4c) && p[1] == 0x8b && (p[2] & 0xc7) == 0x05) {
                int32_t d;
                memcpy(&d, p + 3, 4);
                found = X4REL(assign[k] + i + 7u, d) == idm_map_rva[k];
            }
        }
        assert(found);
    }
    /* EnsureFreeSlots: the 0x2000 threshold and the 0x55560-byte bank; Remove: the 18-bit slot mask. */
    {
        int threshold = 0, bank = 0;
        for (unsigned i = 0; i < 0x100; i++) {
            if (!memcmp(X4P(0x47d1c0u + i), "\x00\x20\x00\x00", 4)) {
                threshold = 1;
            }
            if (!memcmp(X4P(0x47d1c0u + i), "\x60\x55\x05\x00", 4)) {
                bank = 1;
            }
        }
        assert(threshold && bank);
    }
    {
        int mask = 0;
        for (unsigned i = 0; i < 0x80; i++) {
            if (!memcmp(X4P(0x47ac00u + i), "\xff\xff\x03\x00", 4)) {
                mask = 1;
            }
        }
        assert(mask);
    }
}

/* The 9.00 image: GameClass::Load's world reset call as the module expects it, the two maps' vtables made
 * by GameClient::Init (RTTI: AutoIDMap<OrderIDBase> / <AccountClass>), the layout's code: AssignNewID,
 * EnsureFreeSlots, Remove. */
static void test_id_maps_image(const char *path) {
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
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    unsigned char *prior_page = idm_page;
    idm_page = NULL;
    assert(idm_site_state() == 0 && ((uintptr_t)(X4P(IDM_LOAD_CALL) + 1 - image) & 15u) <= 12u);
    /* The call follows the appStateFlags hook and is GameClass::Load's first world reset; the next is the
     * allocation. */
    assert(!memcmp(X4P(IDM_LOAD_CALL) + 5, "\xc7\x44\x24\x20\x10\x00\x00\x00\xb9\x18\x00\x00\x00\xe8", 14));
    /* The vtables: slot 0 is each map's destructor, the RTTI locator in front names the class. */
    static const uint32_t dtor[IDM_MAPS] = {0x1231710u, 0x1231890u}, col[IDM_MAPS] = {0x2d5ff70u, 0};
    for (unsigned k = 0; k < IDM_MAPS; k++) {
        uint64_t v;
        memcpy(&v, X4P(idm_vtable_rva[k]), 8);
        assert(x4_rva900((size_t)(v - nt.OptionalHeader.ImageBase)) == dtor[k]);
        if (col[k]) {
            memcpy(&v, X4P(idm_vtable_rva[k]) - 8, 8);
            assert(x4_rva900((size_t)(v - nt.OptionalHeader.ImageBase)) == col[k]);
        }
    }
    tidm_check_instructions();
    puts("id maps: GameClass::Load's world reset call, the two maps' "
         "vtables and globals, the map code's constants verified");
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    idm_page = prior_page;
}
