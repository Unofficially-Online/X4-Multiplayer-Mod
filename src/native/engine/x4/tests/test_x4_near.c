/* Core feature B4b in the gate's own test build (build_native_gate.py --test --rust): the Rust near-page
 * code (x4::patch: CodePage and its write sessions, the saving stub, unwind entries, swap_block, write_code
 * and the rel32 bytes) against the C modules' own functions (psnd_stub, pview_abs_jump, pres_warn_stub,
 * pview_cas, unwind_stub_add_in): the same bytes at the same places, the same refusals, the stubs run, a
 * fault caught through a stub's unwind entry, and C and Rust swapping one block at once without a lost
 * update. Owned memory only: a stand-in image and our own pages, no X4. */
#include "core/gate.c"
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>
#include <stddef.h>

/* ---- The Rust side (src/native/rust/x4/src/patch/near_selftest.rs) ---- */

unsigned x4_near_selftest_stub(unsigned char *out, unsigned room, const unsigned char *load,
                               unsigned load_size, const void *call, int answer, int at_entry,
                               const unsigned char *tail, unsigned tail_size, const unsigned char *resume);
unsigned x4_near_selftest_stub_jump(int tight, const unsigned char *load, unsigned load_size,
                                    const void *call, int at_entry, const unsigned char *tail,
                                    unsigned tail_size, const unsigned char *resume,
                                    const unsigned char *after, unsigned char *out, int *refused);
int x4_near_selftest_write(unsigned char *page, int op, uint32_t offset, uint32_t length,
                           const unsigned char *bytes, unsigned char *target);
size_t x4_near_selftest_page(unsigned char *page, int op, uint32_t offset, uint32_t length,
                             const unsigned char *bytes, const void *target);
unsigned char *x4_near_selftest_near(uint32_t refuse, uint32_t *shown, unsigned char **first_refused);
int x4_near_selftest_swap(unsigned char *base, uint32_t rva, const unsigned char *expected,
                          uint32_t expected_size, const unsigned char *value, uint32_t value_size);
uint64_t x4_near_selftest_swap_count(unsigned char *base, uint32_t rva, uint32_t count);
int x4_near_selftest_write_code(unsigned char *at, const unsigned char *bytes, uint32_t size);
int64_t x4_near_selftest_rel32(const unsigned char *site, const unsigned char *to);
int x4_near_selftest_bytes(int kind, int64_t rel, unsigned char *out, uint32_t size);
uint32_t x4_near_selftest_ops(int at_entry, unwind_op_t *out);
int x4_near_selftest_unwind(unsigned char *base, unsigned char *begin, uint32_t size, uint32_t site, int ops);
int x4_near_selftest_image(unsigned char *base, uint32_t rva, int op, unsigned char *bytes, uint32_t size);
uint64_t x4_near_selftest_word(unsigned char *at, int op, uint64_t value);
const void *x4_near_selftest_rule(uint32_t *calls);
uint64_t x4_near_selftest_guarded(unsigned char *stub, uint64_t first, uint64_t second);
const void *x4_near_selftest_shim(uint32_t *queries);
uint32_t x4_near_selftest_walk_here(uint64_t stop, int *rsp_ok);
int x4_near_selftest_fault(const void *code, uint64_t *out);
int x4_near_selftest_leave(void *section);
int32_t x4_near_selftest_decrement(LONG *at);
int x4_near_selftest_cas(unsigned char *at, const unsigned char *expected, const unsigned char *value,
                         unsigned char *found);
uint32_t x4_near_selftest_protect(unsigned char *at, size_t size, uint32_t protect);
int x4_near_selftest_cas_bytes(uint32_t rva900, const unsigned char *expected, uint32_t n,
                               const unsigned char *value, uint32_t m);
int x4_near_selftest_swap_code(unsigned char *at, uint32_t size, uint64_t expected, uint64_t value);

enum {
    XN_FILL,
    XN_COPY,
    XN_JUMP,
    XN_JUMP_BACK,
    XN_TRAMPOLINE,
    XN_COUNT,
    XN_BODY_REFUSES,
    XN_STOP_SESSION,
    XN_RESTORING_REFUSES,
    XN_RESTORING
};
enum {
    XN_ADDRESS_AT,
    XN_HOLDS,
    XN_HOLDS_JUMP
};

#define XN_IMAGE_SIZE 0x10000u
#define XN_PAGE 0x1000u /* PVIEW_PAGE */
#define XN_SITE 0x1004u /* near_selftest.rs SITE: the page search's anchor */
#define XN_RESUME 0x1009u
#define XN_BLOCK 0x3000u
#define XN_RX_BLOCK 0x4000u /* a page of the stand-in made execute-read */
#define XN_COUNTER 0x5004u /* the contention test's counter (block 0x5000) */
#define XN_WRITE 0x6000u /* write_code's execute-read page */
#define XN_THREADS 4u
#define XN_INCREMENTS 10000u

static DWORD test_xn_protection(const void *at) {
    MEMORY_BASIC_INFORMATION info;
    assert(VirtualQuery(at, &info, sizeof(info)) == sizeof(info));
    return info.Protect;
}
/* A refused body leaves the page writable: code_protect raised C's PAGE_READWRITE to RWX on a code page. */
static int test_xn_writable(const void *at) {
    const DWORD p = test_xn_protection(at);
    return p == PAGE_READWRITE || p == PAGE_EXECUTE_READWRITE;
}
static unsigned char *test_xn_rx_page(size_t size) {
    unsigned char *p = VirtualAlloc(NULL, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    DWORD old;
    assert(p && VirtualProtect(p, size, PAGE_EXECUTE_READ, &old));
    return p;
}
static void test_xn_image(void) {
    image = VirtualAlloc(NULL, XN_IMAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(image);
    pnat_base = image;
    for (unsigned i = 0; i < XN_IMAGE_SIZE; i++) {
        image[i] = (unsigned char)(i * 7u + 3u);
    }
}

/* ---- The saving stub: byte for byte psnd_stub over a matrix, refusals untouched ---- */

static void test_xn_stubs(void) {
    static const unsigned load_sizes[] = {0, 3, 16, 17}, tail_sizes[] = {0, 5, 7, 16, 17};
    unsigned char load[20], tail[20];
    for (unsigned i = 0; i < sizeof(load); i++) {
        load[i] = (unsigned char)(0x10 + i);
        tail[i] = (unsigned char)(0x80 + i);
    }
    const void *rule = x4_near_selftest_rule(NULL);
    const unsigned char *resume = image + XN_RESUME;
    unsigned cases = 0, refused = 0;
    for (unsigned l = 0; l < sizeof(load_sizes) / sizeof(*load_sizes); l++) {
        for (unsigned t = 0; t < sizeof(tail_sizes) / sizeof(*tail_sizes); t++) {
            const unsigned need = 144u + load_sizes[l] + tail_sizes[t];
            const unsigned rooms[] = {PSND_STUB_ROOM, need, need - 1u, 0};
            for (int answer = -1; answer <= 4; answer++) {
                for (int at_entry = 0; at_entry <= 1; at_entry++) {
                    for (unsigned r = 0; r < sizeof(rooms) / sizeof(*rooms); r++) {
                        unsigned char c[0x100], rs[0x100];
                        memset(c, 0xaa, sizeof(c));
                        memset(rs, 0xaa, sizeof(rs));
                        const unsigned nc = psnd_stub(c, rooms[r], load, load_sizes[l], rule, answer,
                                                      at_entry, tail, tail_sizes[t], resume);
                        const unsigned nr =
                                x4_near_selftest_stub(rs, rooms[r], load, load_sizes[l], rule, answer,
                                                      at_entry, tail, tail_sizes[t], resume);
                        assert(nc == nr && !memcmp(c, rs, sizeof(c)));
                        cases++;
                        refused += !nr;
                    }
                }
            }
        }
    }
    printf("x4 near: saving stub = psnd_stub over %u cases (%u refused, buffer untouched) PASS\n", cases,
           refused);
}
static void test_xn_stub_forms(void) {
    unsigned char load[16], tail[16];
    for (unsigned i = 0; i < sizeof(load); i++) {
        load[i] = (unsigned char)(0x10 + i);
        tail[i] = (unsigned char)(0x80 + i);
    }
    const void *rule = x4_near_selftest_rule(NULL);
    const unsigned char *resume = image + XN_RESUME;
    /* One stub spelled out (whatever implements psnd_stub): no load, no tail, no answer, in a body. */
    unsigned char out[PSND_STUB_ROOM];
    static const unsigned char head[19] = {0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41,
                                           0x53, 0x9c, 0x48, 0x81, 0xec, 0x80, 0x00, 0x00, 0x00};
    const unsigned n = x4_near_selftest_stub(out, sizeof(out), NULL, 0, rule, 0, 0, NULL, 0, resume);
    assert(n == 136u && !memcmp(out, head, sizeof(head)) && out[55] == 0x48 && out[56] == 0xb8 &&
           !memcmp(out + 57, &rule, 8) && out[65] == 0xff && out[66] == 0xd0 && out[122] == 0xff &&
           out[123] == 0x25 && !memcmp(out + 128, &resume, 8));
    /* StubBytes: the saving stub, then a second exit (pres_play_stub's form); refused when it does not fit */
    const unsigned char *after = image + 0x1100u;
    for (int tight = 0; tight <= 1; tight++) {
        for (unsigned s = 0; s < 3; s++) {
            const unsigned size = s == 0 ? 0u : s == 1 ? 7u : 16u, room = tight ? 0xb0u : PSND_STUB_ROOM;
            unsigned char c[PSND_STUB_ROOM], rs[PSND_STUB_ROOM];
            int jump_refused = -1;
            unsigned nc = psnd_stub(c, room, load, size, rule, PSND_OUT_RAX, 0, tail, size, resume);
            const int c_refused = nc && nc + 14u > room;
            if (nc && !c_refused) {
                nc += pview_abs_jump(c + nc, after);
            }
            const unsigned nr = x4_near_selftest_stub_jump(tight, load, size, rule, 0, tail, size, resume,
                                                           after, rs, &jump_refused);
            assert(nc == nr && !memcmp(c, rs, nr) && jump_refused == c_refused);
            assert(!tight || s != 2 || jump_refused == 1); /* 176 bytes fill 0xb0: no room for the jump */
        }
    }
    printf("x4 near: one stub spelled out; StubBytes::then_jump = pres_play_stub's second exit PASS\n");
}

/* ---- The write session at fixed offsets of a near page ---- */

static void test_xn_snapshot_equal(const unsigned char *page, const unsigned char *snapshot) {
    assert(!memcmp(page, snapshot, XN_PAGE));
}
/* The near page, the counter's data page after it, our code a jump reaches, what the page must hold. */
static unsigned char *xn_page, *xn_counter, *xn_hook, xn_want[XN_PAGE];
static const unsigned char xn_stolen[5] = {0x48, 0x83, 0xec, 0x28, 0x90};

static void test_xn_sessions(void) {
    /* pres_stop_install's session: int3 over 0x40 and a jump to our code; then its trampoline. */
    assert(x4_near_selftest_write(xn_page, XN_STOP_SESSION, 0x40, 0, NULL, xn_hook));
    memset(xn_want + 0x40, 0xcc, 0x40);
    assert(pview_abs_jump(xn_want + 0x40, xn_hook) == 14);
    test_xn_snapshot_equal(xn_page, xn_want);
    assert(test_xn_protection(xn_page) == PAGE_EXECUTE_READ);
    assert(x4_near_selftest_write(xn_page, XN_TRAMPOLINE, 0x54, 5, xn_stolen, image + XN_RESUME));
    memcpy(xn_want + 0x54, xn_stolen, 5);
    pview_abs_jump(xn_want + 0x59, image + XN_RESUME);
    test_xn_snapshot_equal(xn_page, xn_want);
    /* psnd_site_install's session: int3 over the room, the stub copied. */
    unsigned char stub[PSND_STUB_ROOM];
    const unsigned n =
            psnd_stub(stub, sizeof(stub), NULL, 0, xn_hook, PSND_OUT_RAX, 0, NULL, 0, image + XN_RESUME);
    assert(n && x4_near_selftest_write(xn_page, XN_FILL, 0x100, PSND_STUB_ROOM, NULL, NULL) &&
           x4_near_selftest_write(xn_page, XN_COPY, 0x100, n, stub, NULL));
    memset(xn_want + 0x100, 0xcc, PSND_STUB_ROOM);
    memcpy(xn_want + 0x100, stub, n);
    test_xn_snapshot_equal(xn_page, xn_want);
    assert(x4_near_selftest_write(xn_page, XN_JUMP_BACK, 0x200, 0, NULL, image + XN_RESUME));
    pview_abs_jump(xn_want + 0x200, image + XN_RESUME);
    assert(x4_near_selftest_write(xn_page, XN_JUMP, 0x210, 0, NULL, xn_hook));
    pview_abs_jump(xn_want + 0x210, xn_hook);
    test_xn_snapshot_equal(xn_page, xn_want);
}
/* pres_warn_stub's counter: the same bytes as C writes there, and it counts when run. */
static void test_xn_counter_stub(void) {
    unsigned char snapshot[XN_PAGE];
    DWORD old;
    assert(x4_near_selftest_write(xn_page, XN_COUNT, 0x300, 0, NULL, xn_counter));
    memcpy(snapshot, xn_page, XN_PAGE);
    assert(VirtualProtect(xn_page, XN_PAGE, PAGE_READWRITE, &old));
    assert(pres_warn_stub(xn_page + 0x300, (volatile LONG64 *)(void *)xn_counter));
    assert(VirtualProtect(xn_page, XN_PAGE, PAGE_EXECUTE_READ, &old));
    test_xn_snapshot_equal(xn_page, snapshot);
    assert(xn_page[0x300] == 0xf0 && xn_page[0x303] == 0x05 && xn_page[0x308] == 0xc3);
    memcpy(xn_want, xn_page, XN_PAGE);
    x4_near_selftest_word(xn_counter, 1, 0);
    ((void (*)(void))(void *)(xn_page + 0x300))();
    ((void (*)(void))(void *)(xn_page + 0x300))();
    assert(x4_near_selftest_word(xn_counter, 0, 0) == 2 && *(volatile LONG64 *)(void *)xn_counter == 2);
    assert(x4_near_selftest_word(xn_counter, 1, 7) == 7 && *(volatile LONG64 *)(void *)xn_counter == 7);
}
static void test_xn_page_reads(void) {
    assert(x4_near_selftest_page(xn_page, XN_ADDRESS_AT, 0x40, 0, NULL, NULL) == (size_t)(xn_page + 0x40));
    assert(!x4_near_selftest_page(xn_page, XN_ADDRESS_AT, XN_PAGE, 0, NULL, NULL));
    assert(x4_near_selftest_page(xn_page, XN_HOLDS, 0x54, 5, xn_stolen, NULL));
    assert(!x4_near_selftest_page(xn_page, XN_HOLDS, 0x55, 5, xn_stolen, NULL));
    assert(!x4_near_selftest_page(xn_page, XN_HOLDS, XN_PAGE - 4u, 5, xn_stolen, NULL));
    assert(x4_near_selftest_page(xn_page, XN_HOLDS_JUMP, 0x40, 0, NULL, xn_hook) &&
           x4_near_selftest_page(xn_page, XN_HOLDS_JUMP, 0x210, 0, NULL, xn_hook));
    assert(!x4_near_selftest_page(xn_page, XN_HOLDS_JUMP, 0x200, 0, NULL, xn_hook));
}
/* Refusals (the declared deviation: C would write past the page; nothing is written here). */
static void test_xn_refusals(void) {
    DWORD old;
    const unsigned char five[5] = {1, 2, 3, 4, 5};
    struct {
        int op;
        uint32_t offset, length;
        const unsigned char *bytes;
        unsigned char *target;
    } refusals[] = {
            {XN_FILL, XN_PAGE, 1, NULL, NULL},
            {XN_FILL, 0xfc0, 0x41, NULL, NULL},
            {XN_FILL, 0xffffffffu, 2, NULL, NULL},
            {XN_COPY, XN_PAGE - 4u, 5, five, NULL},
            {XN_JUMP, XN_PAGE - 13u, 0, NULL, xn_hook},
            {XN_JUMP_BACK, XN_PAGE - 13u, 0, NULL, image + XN_RESUME},
            {XN_TRAMPOLINE, XN_PAGE - 18u, 5, five, image + XN_RESUME},
            {XN_COUNT, XN_PAGE - 8u, 0, NULL, xn_counter},
            {XN_STOP_SESSION, XN_PAGE - 0x3fu, 0, NULL, xn_hook},
    };
    for (unsigned i = 0; i < sizeof(refusals) / sizeof(*refusals); i++) {
        assert(!x4_near_selftest_write(xn_page, refusals[i].op, refusals[i].offset, refusals[i].length,
                                       refusals[i].bytes, refusals[i].target));
        test_xn_snapshot_equal(xn_page, xn_want);
        assert(test_xn_writable(xn_page)); /* a refusing body: the page left writable, as C */
        /* code_protect counts the refused session as a writer that still holds the page (C's refused sessions
         * do the same): a later session leaves it writable. */
        assert(x4_near_selftest_write(xn_page, XN_COPY, 0, 0, NULL, NULL) && test_xn_writable(xn_page));
    }
    /* The counter out of a rel32's reach: refused as pres_warn_stub refuses. */
    unsigned char *const distant = xn_page + 0x80001000ull;
    assert(!x4_near_selftest_write(xn_page, XN_COUNT, 0x300, 0, NULL, distant));
    test_xn_snapshot_equal(xn_page, xn_want);
    assert(x4_near_selftest_write(xn_page, XN_COPY, 0, 0, NULL, NULL));
    assert(VirtualProtect(xn_page, XN_PAGE, PAGE_READWRITE, &old));
    assert(!pres_warn_stub(xn_page + 0x300, (volatile LONG64 *)(void *)distant));
    assert(VirtualProtect(xn_page, XN_PAGE, PAGE_EXECUTE_READ, &old));
    test_xn_snapshot_equal(xn_page, xn_want);
    /* A body that refuses: false, the page left writable (pres_warn_install when its stub refuses). */
    assert(!x4_near_selftest_write(xn_page, XN_BODY_REFUSES, 0x400, 4, NULL, NULL));
    assert(test_xn_writable(xn_page) && xn_page[0x400] == 0xcc);
    printf("x4 near: %u out-of-page refusals write nothing; a refusing body leaves the page writable PASS\n",
           (unsigned)(sizeof(refusals) / sizeof(*refusals)) + 1u);
    /* region_camera's session (rc_write_stubs): a refusing body puts the page's old protection back; a passing
     * one ends execute-read as every session. A fresh page: no refused session of ours holds it. */
    unsigned char *const fresh = test_xn_rx_page(XN_PAGE);
    assert(!x4_near_selftest_write(fresh, XN_RESTORING_REFUSES, 0x400, 4, NULL, NULL));
    assert(test_xn_protection(fresh) == PAGE_EXECUTE_READ && fresh[0x400] == 0xcc && fresh[0x404] == 0);
    assert(x4_near_selftest_write(fresh, XN_RESTORING, 0x500, 8, NULL, NULL));
    assert(test_xn_protection(fresh) == PAGE_EXECUTE_READ && fresh[0x507] == 0xcc && fresh[0x508] == 0);
    printf("x4 near: a restoring session's refusing body puts the old protection back PASS\n");
}
static void test_xn_writes(void) {
    DWORD old;
    xn_page = test_xn_rx_page(2u * XN_PAGE);
    xn_counter = xn_page + XN_PAGE;
    xn_hook = (unsigned char *)(uintptr_t)x4_near_selftest_rule(NULL);
    assert(VirtualProtect(xn_counter, XN_PAGE, PAGE_READWRITE, &old)); /* the counter's data page */
    memcpy(xn_want, xn_page, XN_PAGE);
    test_xn_sessions();
    test_xn_counter_stub();
    test_xn_page_reads();
    printf("x4 near: write sessions (int3, copy, jumps, trampoline, counter) = the C modules' bytes; "
           "the counter runs; reads PASS\n");
    test_xn_refusals();
    VirtualFree(xn_page, 0, MEM_RELEASE);
}

/* ---- The page search ---- */

static void test_xn_near(void) {
    uint32_t shown = 0;
    unsigned char *first = NULL;
    unsigned char *page = x4_near_selftest_near(2, &shown, &first);
    assert(page && shown == 3 && first && first != page);
    const intptr_t d = (intptr_t)page - (intptr_t)(image + XN_SITE + 5u);
    assert(d > INT32_MIN && d < INT32_MAX && ((uintptr_t)page & 0xffffu) == 0);
    assert(test_xn_protection(page) == PAGE_READWRITE);
    VirtualFree(page, 0, MEM_RELEASE);
    printf("x4 near: CodePage::near (refused pages released, reach checked by the module) PASS\n");
}

/* ---- The block swap: pview_cas's answers and bytes; C and Rust on one block at once ---- */

static void test_xn_swap_pair(uint32_t offset, uint32_t n, int damage) {
    /* The same swap at the same place of two blocks: C's on XN_BLOCK, Rust's on XN_BLOCK + 0x20. */
    unsigned char expected[16], value[16];
    const uint32_t c_rva = XN_BLOCK + offset, r_rva = XN_BLOCK + 0x20u + offset;
    memcpy(image + XN_BLOCK + 0x20u, image + XN_BLOCK, 16);
    memcpy(expected, image + XN_BLOCK + (offset & 15u), n > 16 ? 16 : n);
    for (unsigned i = 0; i < 16; i++) {
        value[i] = (unsigned char)(0xe0 + i);
    }
    if (damage) {
        expected[0] ^= 1;
    }
    const int c = pview_cas(c_rva, expected, value, n);
    const int r = x4_near_selftest_swap(image, r_rva, expected, n, value, n);
    assert(c == r && !memcmp(image + XN_BLOCK, image + XN_BLOCK + 0x20u, 16));
}
static uint32_t test_xn_counter(void) {
    uint32_t v;
    memcpy(&v, image + XN_COUNTER, 4);
    return v;
}
static DWORD WINAPI test_xn_c_swapper(LPVOID arg) {
    (void)arg;
    for (unsigned done = 0; done < XN_INCREMENTS;) {
        uint32_t current, next;
        memcpy(&current, image + XN_COUNTER, 4);
        next = current + 1u;
        done += (unsigned)pview_cas(XN_COUNTER, (const unsigned char *)&current, (const unsigned char *)&next,
                                    4);
    }
    return 0;
}
static DWORD WINAPI test_xn_rust_swapper(LPVOID arg) {
    (void)arg;
    x4_near_selftest_swap_count(image, XN_COUNTER, XN_INCREMENTS);
    return 0;
}
/* A call whose place in its 16-byte block is another one in the running build (the save's 9f1a2b ends a
 * block in 9.00 and lies across two in GOG's X4): both sides swap it where it is, there and back, and
 * nothing beside it. */
static void test_xn_moved_block(void) {
    const unsigned build = x4_build;
    unsigned char *const saved = image, *room = VirtualAlloc(NULL, 0x1000000u, MEM_RESERVE, PAGE_NOACCESS);
    unsigned across = 0;
    assert(room);
    image = pnat_base = room;
    for (x4_build = 0; x4_build < X4_BUILDS; x4_build++) {
        const size_t rva = x4_rva(0x9f1a2bu);
        const unsigned char ours[5] = {0xe8, 1, 2, 3, 4};
        unsigned char was[48], now[48];
        assert(VirtualAlloc(room + (rva & ~(size_t)0xfffu), 0x2000, MEM_COMMIT, PAGE_READWRITE));
        for (unsigned i = 0; i < 48; i++) {
            was[i] = (unsigned char)(0x30 + i);
        }
        memcpy(room + rva - 16, was, 48);
        memcpy(now, was, 48);
        memcpy(now + 16, ours, 5);
        assert(x4_near_selftest_cas_bytes(0x9f1a2bu, was + 16, 5, ours, 5) == 1 &&
               !memcmp(room + rva - 16, now, 48));
        assert(x4_code_compare_and_swap(0x9f1a2bu, ours, was + 16, 5) && !memcmp(room + rva - 16, was, 48));
        const int one = (rva & 15u) + 5u <= 16u; /* the swap of one block refuses the call across two */
        across += !one;
        assert(x4_near_selftest_swap(room, 0x9f1a2bu, was + 16, 5, ours, 5) == one &&
               pview_cas(0x9f1a2bu, one ? ours : was + 16, one ? was + 16 : ours, 5) == one &&
               !memcmp(room + rva - 16, was, 48));
    }
    assert(across == 1);
    x4_build = build;
    image = pnat_base = saved;
    assert(VirtualFree(room, 0, MEM_RELEASE));
}
static void test_xn_swaps(void) {
    test_xn_moved_block();
    test_xn_swap_pair(3, 5, 0); /* inside the block */
    test_xn_swap_pair(11, 5, 0); /* to the block's last byte */
    test_xn_swap_pair(13, 5, 0); /* past the block: refused */
    test_xn_swap_pair(3, 5, 1); /* not X4's bytes: refused */
    test_xn_swap_pair(0, 16, 0); /* the whole block */
    test_xn_swap_pair(0, 0, 0); /* n = 0 at the block's start: C's wrapping check refuses */
    test_xn_swap_pair(4, 0, 0); /* n = 0 inside: a swap of nothing succeeds */
    test_xn_swap_pair(1, 16, 0); /* longer than the rest of the block: refused */
    const unsigned char a[2] = {image[XN_BLOCK], image[XN_BLOCK + 1]}, b[3] = {1, 2, 3};
    assert(!x4_near_selftest_swap(image, XN_BLOCK, a, 2, b, 3)); /* unequal lengths: refused (C has one n) */
    /* An execute-read block: written, its protection back. */
    DWORD old;
    assert(VirtualProtect(image + XN_RX_BLOCK, 0x1000, PAGE_EXECUTE_READ, &old));
    unsigned char x4[5], ours[5] = {0xe9, 1, 2, 3, 4};
    memcpy(x4, image + XN_RX_BLOCK + 2, 5);
    assert(x4_near_selftest_swap(image, XN_RX_BLOCK + 2, x4, 5, ours, 5) &&
           !memcmp(image + XN_RX_BLOCK + 2, ours, 5));
    assert(test_xn_protection(image + XN_RX_BLOCK) == PAGE_EXECUTE_READ);
    assert(pview_cas(XN_RX_BLOCK + 2, ours, x4, 5) && !memcmp(image + XN_RX_BLOCK + 2, x4, 5));
    assert(test_xn_protection(image + XN_RX_BLOCK) == PAGE_EXECUTE_READ);
    /* patch::cas_bytes = x4_code_compare_and_swap: across two blocks, back again, stale refused, unequal
     * lengths refused. */
    {
        unsigned char was[20], ours20[20];
        memcpy(was, image + XN_BLOCK + 6, 20);
        for (unsigned i = 0; i < 20; i++) {
            ours20[i] = (unsigned char)(0xa0 + i);
        }
        assert(x4_near_selftest_cas_bytes(XN_BLOCK + 6, was, 20, ours20, 20) == 1 &&
               !memcmp(image + XN_BLOCK + 6, ours20, 20));
        assert(x4_near_selftest_cas_bytes(XN_BLOCK + 6, was, 20, ours20, 20) == 0); /* stale */
        assert(x4_code_compare_and_swap(XN_BLOCK + 6, ours20, was, 20) &&
               !memcmp(image + XN_BLOCK + 6, was, 20));
        assert(x4_near_selftest_cas_bytes(XN_BLOCK + 6, was, 20, ours20, 19) == 0 &&
               !memcmp(image + XN_BLOCK + 6, was, 20));
    }
    /* C's pview_cas and Rust's swap_block counting on one block from four threads: no update lost. */
    unsigned char block[16];
    memset(image + XN_COUNTER, 0, 4);
    memcpy(block, image + (XN_COUNTER & ~15u), 16);
    HANDLE threads[XN_THREADS];
    for (unsigned i = 0; i < XN_THREADS; i++) {
        threads[i] = CreateThread(NULL, 0, i & 1u ? test_xn_rust_swapper : test_xn_c_swapper, NULL, 0, NULL);
        assert(threads[i]);
    }
    assert(WaitForMultipleObjects(XN_THREADS, threads, TRUE, INFINITE) == WAIT_OBJECT_0);
    for (unsigned i = 0; i < XN_THREADS; i++) {
        CloseHandle(threads[i]);
    }
    assert(test_xn_counter() == XN_THREADS * XN_INCREMENTS);
    memcpy(block + (XN_COUNTER & 15u), image + XN_COUNTER, 4);
    assert(!memcmp(block, image + (XN_COUNTER & ~15u), 16)); /* the rest of the block untouched */
    printf("x4 near: swap_block = pview_cas (8 cases, unequal lengths refused, protection back); "
           "C and Rust on one block from %u threads: %u increments, none lost PASS\n",
           XN_THREADS, test_xn_counter());
}

/* ---- The plain write, the rel32 bytes, the image reads ---- */

static void test_xn_plain(void) {
    DWORD old;
    assert(VirtualProtect(image + XN_WRITE, 0x1000, PAGE_EXECUTE_READ, &old));
    const unsigned char call[5] = {0xe8, 0x10, 0x20, 0x30, 0x40};
    assert(x4_near_selftest_write_code(image + XN_WRITE + 3, call, 5) &&
           !memcmp(image + XN_WRITE + 3, call, 5));
    assert(test_xn_protection(image + XN_WRITE) == PAGE_EXECUTE_READ);
    assert(x4_near_selftest_image(image, XN_WRITE + 3, 0, (unsigned char *)call, 5));
    assert(!x4_near_selftest_image(image, XN_WRITE + 4, 0, (unsigned char *)call, 5));
    unsigned char got[5];
    assert(x4_near_selftest_image(image, XN_WRITE + 3, 1, got, 5) && !memcmp(got, call, 5));
    /* rel32 and the bytes of a call, a jump and a whole site (C's arithmetic and casts). */
    assert(x4_near_selftest_rel32(image + 0x1000, image + 0x1100) == 0xfb);
    assert(x4_near_selftest_rel32(image + 0x1100, image + 0x1000) == -0x105);
    assert(x4_near_selftest_rel32(image, image + 0x100000005ll) == 0x100000000ll);
    unsigned char out[8];
    const int64_t rels[] = {0xfb, -0x105, 0x100000010ll, INT32_MIN, INT32_MAX};
    for (unsigned i = 0; i < sizeof(rels) / sizeof(*rels); i++) {
        const int32_t rel = (int32_t)rels[i];
        assert(x4_near_selftest_bytes(0, rels[i], out, 5) && out[0] == 0xe8 && !memcmp(out + 1, &rel, 4));
        assert(x4_near_selftest_bytes(1, rels[i], out, 5) && out[0] == 0xe9 && !memcmp(out + 1, &rel, 4));
        memset(out, 0, sizeof(out));
        assert(x4_near_selftest_bytes(2, rels[i], out, 7) && out[0] == 0xe9 && !memcmp(out + 1, &rel, 4) &&
               out[5] == 0x90 && out[6] == 0x90 && out[7] == 0);
    }
    memset(out, 0x55, sizeof(out));
    assert(!x4_near_selftest_bytes(2, 1, out, 4) && out[0] == 0x55); /* shorter than a jump: refused */
    printf("x4 near: write_code (protection back), rel32, call/jump bytes, write_jump, image bytes PASS\n");
}

/* ---- Unwind entries; a stub run, and a fault caught through it ---- */

static void test_xn_unwind(void) {
    for (int at_entry = 0; at_entry <= 1; at_entry++) {
        const unwind_op_t c[9] = {
                UNWIND_PUSH(1, UW_RAX),  UNWIND_PUSH(2, UW_RCX), UNWIND_PUSH(3, UW_RDX),
                UNWIND_PUSH(5, UW_R8),   UNWIND_PUSH(7, UW_R9),  UNWIND_PUSH(9, UW_R10),
                UNWIND_PUSH(11, UW_R11), UNWIND_ALLOC(12, 8),    UNWIND_ALLOC(19, at_entry ? 0x88u : 0x80u)};
        unwind_op_t r[9];
        assert(x4_near_selftest_ops(at_entry, r) == sizeof(unwind_op_t) && !memcmp(c, r, sizeof(c)));
    }
    uint32_t calls = 0, now = 0;
    unsigned char *const page = test_xn_rx_page(XN_PAGE);
    const void *rule = x4_near_selftest_rule(&calls);
    const unsigned char ret = 0xc3, mov_rcx_rdx[3] = {0x48, 0x89, 0xd1}, mov_rax_r9[3] = {0x4c, 0x89, 0xc8};
    unsigned char stub[PSND_STUB_ROOM];
    /* Called as a function (a function's start: frame 0x88): the answer into the saved rax. */
    unsigned n =
            x4_near_selftest_stub(stub, sizeof(stub), NULL, 0, rule, PSND_OUT_RAX, 1, NULL, 0, page + 0x800);
    assert(n && x4_near_selftest_write(page, XN_COPY, 0, n, stub, NULL) &&
           x4_near_selftest_write(page, XN_COPY, 0x800, 1, &ret, NULL));
    assert(x4_near_selftest_unwind(image, page, n, 0, 1));
    /* The C twin of the same stub registered by unwind_stub_add_in itself: the same unwind codes. */
    const unwind_op_t ops[9] = {UNWIND_PUSH(1, UW_RAX),  UNWIND_PUSH(2, UW_RCX), UNWIND_PUSH(3, UW_RDX),
                                UNWIND_PUSH(5, UW_R8),   UNWIND_PUSH(7, UW_R9),  UNWIND_PUSH(9, UW_R10),
                                UNWIND_PUSH(11, UW_R11), UNWIND_ALLOC(12, 8),    UNWIND_ALLOC(19, 0x88u)};
    assert(x4_near_selftest_write(page, XN_COPY, 0x400, n, stub, NULL));
    assert(unwind_stub_add_in(image, "x4_near_c", page + 0x400, n, 0, ops, 9));
    DWORD64 rbase = 0, cbase = 0;
    PRUNTIME_FUNCTION rf = RtlLookupFunctionEntry((DWORD64)(uintptr_t)(page + 5), &rbase, NULL),
                      cf = RtlLookupFunctionEntry((DWORD64)(uintptr_t)(page + 0x405), &cbase, NULL);
    assert(rf && cf && rbase + rf->BeginAddress == (DWORD64)(uintptr_t)page &&
           cbase + cf->BeginAddress == (DWORD64)(uintptr_t)(page + 0x400));
    const unsigned char *ri = (const unsigned char *)(uintptr_t)(rbase + rf->UnwindData),
                        *ci = (const unsigned char *)(uintptr_t)(cbase + cf->UnwindData);
    assert(ri[2] && !memcmp(ri, ci, 4u + 2u * ri[2]));
    x4_near_selftest_rule(&calls);
    assert(((uint64_t (*)(uint64_t, uint64_t))(void *)page)(5, 7) == 22);
    x4_near_selftest_rule(&now);
    assert(now == calls + 1);
    /* X4's argument loads (mov rcx, rdx); the answer into the saved r9, read back by the tail (mov rax,r9) */
    n = x4_near_selftest_stub(stub, sizeof(stub), mov_rcx_rdx, 3, rule, PSND_OUT_R9, 1, mov_rax_r9, 3,
                              page + 0x800);
    assert(n && x4_near_selftest_write(page, XN_COPY, 0x200, n, stub, NULL));
    assert(x4_near_selftest_unwind(image, page + 0x200, n, 0, 1));
    assert(((uint64_t (*)(uint64_t, uint64_t))(void *)(page + 0x200))(5, 7) == 28);
    /* A fault in the rule, caught by a guard outside the stub: the unwind passes the stub's entry. */
    x4_near_selftest_rule(&calls);
    assert(x4_near_selftest_guarded(page, 0xdead, 0) == UINT64_MAX);
    assert(x4_near_selftest_guarded(page, 1, 2) == 5);
    x4_near_selftest_rule(&now);
    assert(now == calls + 2);
    /* A frameless trampoline's entry (pview_unwind's form: no ops). */
    assert(x4_near_selftest_unwind(image, page + 0x600, 0x40, 0, 0));
    assert(!x4_near_selftest_unwind(image, page + 0x700, 0, 0, 0)); /* refused by C: an empty range */
    printf("x4 near: unwind ops = psnd_unwind's; add_unwind = unwind_stub_add_in's codes; saving stubs run "
           "(saved rax, saved r9, loads, tail); a fault caught through a stub PASS\n");
}

/* ---- The virtual-call shim, frame walks, fault registers, X4 locks, the interlocked decrement ---- */

#define XN_SHIM_FN 0x7000u /* sub rsp,28h; mov rax,[rcx]; call [rax+1408h] (the site, +7); add rsp,28h; ret */
#define XN_SHIM_SITE 0x7007u
#define XN_SHIM_SLOT 641u /* 0x1408 / 8: the kill guard's slot */

static void *test_xn_vtable[XN_SHIM_SLOT + 1];
static struct {
    void **vtable;
    uint32_t answer; /* the shim's query answers this */
} test_xn_object = {test_xn_vtable, 0};

static int test_xn_virtual(void *object, int x) {
    assert(object == &test_xn_object);
    return x + 1;
}
static unsigned char test_xn_call_object(int x) {
    return ((unsigned char (*)(void *, int))(void *)(image + XN_SHIM_FN))(&test_xn_object, x);
}
static void test_xn_shim(void) {
    static const unsigned char code[18] = {0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x01, 0xff, 0x90,
                                           0x08, 0x14, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3};
    memcpy(image + XN_SHIM_FN, code, sizeof(code));
    FlushInstructionCache(GetCurrentProcess(), image + XN_SHIM_FN, sizeof(code));
    test_xn_vtable[XN_SHIM_SLOT] = (void *)test_xn_virtual;
    assert(test_xn_call_object(0x41) == 0x42); /* X4's own call */
    /* The kill guard's install: a jump to the shim on a near page, the site's first 5 bytes a call of it. */
    uint32_t shown = 0, before = 0, after = 0;
    unsigned char *first = NULL, *page = x4_near_selftest_near(0, &shown, &first);
    unsigned char *const shim = (unsigned char *)(uintptr_t)x4_near_selftest_shim(&before);
    assert(page && x4_near_selftest_write(page, XN_JUMP, 0xc0, 0, NULL, shim));
    unsigned char call[5];
    const int64_t rel = x4_near_selftest_rel32(image + XN_SHIM_SITE, page + 0xc0);
    assert(rel > INT32_MIN && rel < INT32_MAX && x4_near_selftest_bytes(0, rel, call, 5));
    assert(x4_near_selftest_swap(image, XN_SHIM_SITE, code + 7, 5, call, 5));
    assert(image[XN_SHIM_SITE + 5] == 0x00); /* X4's 6th byte stays: the shim's return skips it */
    test_xn_object.answer = 0;
    assert(test_xn_call_object(0x41) == 0x42); /* 0: X4's virtual, rcx and rdx as X4 had them */
    test_xn_object.answer = 7;
    assert(test_xn_call_object(0x41) == 1); /* nonzero: al = 1 here */
    x4_near_selftest_shim(&after);
    assert(after == before + 2);
    assert(x4_near_selftest_swap(image, XN_SHIM_SITE, call, 5, code + 7, 5));
    assert(test_xn_call_object(0x41) == 0x42);
    x4_near_selftest_shim(&after);
    assert(after == before + 2);
    printf("x4 near: virtual_call_shim (6-byte call [rax+slot] -> 5-byte call through the near page): "
           "0 makes X4's call, nonzero answers 1, the return skips the 6th byte PASS\n");
}

/* Loads rcx, rdx, r8, r9 with known values and faults (a read of address 0x10) at offset 28. */
__attribute__((naked)) static void test_xn_faulty(void) {
    __asm__ volatile("movq $0x1111, %rcx\n\tmovq $0x2222, %rdx\n\tmovq $0x3333, %r8\n\tmovq $0x4444, %r9\n\t"
                     "movq 0x10, %rax\n\tretq\n\t");
}
static __attribute__((noinline)) unsigned test_xn_walker(int *rsp_ok) {
    volatile unsigned steps =
            x4_near_selftest_walk_here((uint64_t)(uintptr_t)__builtin_return_address(0), rsp_ok);
    return steps; /* not a tail call: this frame stays on the walk */
}
static void test_xn_walks(void) {
    int rsp_ok = 0;
    assert(test_xn_walker(&rsp_ok) == 2 && rsp_ok);
    uint64_t seen[8] = {0};
    assert(x4_near_selftest_fault((const void *)test_xn_faulty, seen));
    assert(seen[0] == 0x1111 && seen[1] == 0x2222 && seen[2] == 0x3333 && seen[3] == 0x4444);
    assert(seen[4] == (uint64_t)(uintptr_t)test_xn_faulty + 28u);
    assert(seen[6] && seen[6] != seen[4] && seen[7] == seen[5] + 8u); /* a leaf: the return address at rsp */
    CRITICAL_SECTION section;
    InitializeCriticalSection(&section);
    EnterCriticalSection(&section);
    assert(x4_near_selftest_leave(&section) && section.RecursionCount == 0);
    assert(!x4_near_selftest_leave(&section));
    DeleteCriticalSection(&section);
    LONG references = 5;
    assert(x4_near_selftest_decrement(&references) == 4 && references == 4);
    references = 0;
    assert(x4_near_selftest_decrement(&references) == -1 && references == -1);
    printf("x4 near: FrameWalk::here, fault registers (rcx..r9) and a walk from the fault, "
           "X4Lock::leave_if_owned, decrement_i32 PASS\n");
}

/* The bare block CAS and the protection calls a module composes as its C does (the C modules' own CASes). */
#define XN_CAS_BLOCK 0x8000u
static void test_xn_cas(void) {
    unsigned char *const block = image + XN_CAS_BLOCK, expected[16], value[16], found[16];
    memcpy(expected, block, 16);
    for (unsigned i = 0; i < 16; i++) {
        value[i] = (unsigned char)(0xa0 + i);
    }
    const uint32_t old = x4_near_selftest_protect(block, 16, PAGE_EXECUTE_READWRITE);
    assert(old != UINT32_MAX);
    assert(x4_near_selftest_cas(block, expected, value, found) == 1 && !memcmp(found, expected, 16) &&
           !memcmp(block, value, 16));
    assert(x4_near_selftest_cas(block, expected, value, found) == 0 && !memcmp(found, value, 16)); /* stale */
    assert(x4_near_selftest_cas(block + 1, value, expected, found) == -1 && !memcmp(block, value, 16));
    /* C's own CAS on the same block sees Rust's bytes. */
    unsigned __int128 c_expected, c_value;
    memcpy(&c_expected, value, 16);
    memcpy(&c_value, expected, 16);
    assert(__sync_val_compare_and_swap((unsigned __int128 *)block, c_expected, c_value) == c_expected);
    assert(!memcmp(block, expected, 16));
    assert(x4_near_selftest_protect(block, 16, old) == PAGE_EXECUTE_READWRITE);
    assert(x4_near_selftest_protect(NULL, 16, PAGE_EXECUTE_READ) == UINT32_MAX); /* refused */
    printf("x4 near: cas_block (swapped, stale, misaligned refused), protect_code, flush_code PASS\n");
}

/* The C modules' own code-word swaps, spelled out: pilot_foot's pfoot_look_swap and runtime_ids' rid_swap (8
 * bytes), cutscene_ready's cr_swap (2), swarm_seed's swseed_swap (1). */
static int test_xn_c_swap_code(unsigned char *at, uint32_t size, uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(at, size, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = 0;
    if (size == 8) {
        actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)at, (LONG64)value,
                                                        (LONG64)expected);
    } else if (size == 4) {
        actual = (uint32_t)InterlockedCompareExchange((volatile LONG *)at, (LONG)value, (LONG)expected);
    } else if (size == 2) {
        actual = (uint16_t)InterlockedCompareExchange16((volatile SHORT *)at, (SHORT)value, (SHORT)expected);
    } else {
        actual =
                (unsigned char)_InterlockedCompareExchange8((volatile char *)at, (char)value, (char)expected);
    }
    VirtualProtect(at, size, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, size);
    return actual == expected;
}
static void test_xn_swap_code(void) {
    /* patch::swap_code = the C sequences: same answers, same bytes, the page's RX protection back, at every
     * alignment and width; a stale expectation changes nothing; an unmapped or NULL word is refused. */
    static const uint32_t sizes[] = {8, 4, 2, 1};
    unsigned char *page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    DWORD old = 0;
    assert(page);
    for (unsigned i = 0; i < 64; i++) {
        page[i] = (unsigned char)(0x40 + i);
    }
    assert(VirtualProtect(page, 4096, PAGE_EXECUTE_READ, &old));
    unsigned cases = 0;
    for (unsigned k = 0; k < 4; k++) {
        const uint32_t size = sizes[k];
        const uint64_t mask = size == 8 ? UINT64_MAX : (1ull << (8 * size)) - 1;
        for (unsigned off = 0; off < 16; off++) {
            unsigned char *const rust = page + off, *const c = page + 32 + off;
            uint64_t r0 = 0, c0 = 0;
            memcpy(&r0, rust, size);
            memcpy(&c0, c, size);
            const uint64_t pr = (r0 ^ 0xe9e9e9e9e9ull) & mask, pc = (c0 ^ 0xe9e9e9e9e9ull) & mask;
            uint64_t now_r = 0, now_c = 0;
            assert(x4_near_selftest_swap_code(rust, size, r0, pr) == 1 &&
                   test_xn_c_swap_code(c, size, c0, pc) == 1);
            memcpy(&now_r, rust, size);
            memcpy(&now_c, c, size);
            assert(now_r == pr && now_c == pc);
            assert(test_xn_protection(rust) == PAGE_EXECUTE_READ &&
                   test_xn_protection(c) == PAGE_EXECUTE_READ);
            assert(x4_near_selftest_swap_code(rust, size, r0, 0) == 0 &&
                   test_xn_c_swap_code(c, size, c0, 0) == 0);
            memcpy(&now_r, rust, size);
            memcpy(&now_c, c, size);
            assert(now_r == pr && now_c == pc); /* stale: unchanged */
            assert(x4_near_selftest_swap_code(rust, size, pr, r0) == 1 &&
                   test_xn_c_swap_code(c, size, pc, c0) == 1);
            memcpy(&now_r, rust, size);
            memcpy(&now_c, c, size);
            assert(now_r == r0 && now_c == c0);
            cases += 3;
        }
        assert(x4_near_selftest_swap_code(NULL, size, 0, 1) == 0 &&
               test_xn_c_swap_code(NULL, size, 0, 1) == 0);
    }
    assert(x4_near_selftest_swap_code(page, 3, 0, 1) == -1);
    assert(VirtualFree(page, 0, MEM_RELEASE));
    unsigned char *gone = VirtualAlloc(NULL, 4096, MEM_RESERVE, PAGE_NOACCESS); /* reserved, not committed */
    assert(gone && x4_near_selftest_swap_code(gone + 8, 8, 0, 1) == 0 &&
           test_xn_c_swap_code(gone + 8, 8, 0, 1) == 0);
    assert(VirtualFree(gone, 0, MEM_RELEASE));
    printf("x4 near: swap_code = the C modules' VirtualProtect + interlocked compare-and-swap (8, 4, 2, 1 "
           "bytes) + flush "
           "over %u cases (16 alignments, stale, unmapped, NULL) PASS\n",
           cases);
}

#include "x4/tests/test_x4_near_calls.h"
#include "x4/tests/test_x4_near_regions.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    test_xn_image();
    test_xn_stubs();
    test_xn_stub_forms();
    test_xn_writes();
    test_xn_near();
    test_xn_swaps();
    test_xn_plain();
    test_xn_unwind();
    test_xn_shim();
    test_xn_walks();
    test_xn_cas();
    test_xn_swap_code();
    test_xn_calls();
    test_xn_regions();
    printf("x4 near (B4b) tests PASS\n");
    return 0;
}
