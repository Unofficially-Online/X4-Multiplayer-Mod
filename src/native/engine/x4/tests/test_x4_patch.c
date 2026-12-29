/* Core feature B4 in the gate's own test build (build_native_gate.py --test --rust): Rust patch sites, sets,
 * our pages and stubs, hook code and thunk slots, used as a module uses them, on the C patch library.
 * Each Rust site is aimed from a Rust fact; a C twin aimed from the same fact holds the same record. Installs
 * write those bytes, join the one list of installed sites, refuse what C refuses, and the stand-in code then
 * calls the Rust hooks. Owned memory only: a stand-in image, no X4. */
#include "core/gate.c"
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>
#include <stddef.h>

/* ---- The Rust side (src/native/rust/x4/src/patch/selftest.rs) ---- */

extern const uint32_t x4_patch_site_layout[15];
extern const uint32_t x4_site_layout[9];
int x4_patch_selftest_call_hook(void);
int x4_patch_selftest_prepare(void);
void x4_patch_selftest_aim(int targets);
void *x4_patch_selftest_site(int which);
const void *x4_patch_selftest_fact(int which);
const char *x4_patch_selftest_owner(void);
const void *x4_patch_selftest_target(int which, int second);
int x4_patch_selftest_op(int which, int op);
int x4_patch_selftest_set(int in_order, int op, uint32_t first, uint32_t count);
uint32_t x4_patch_selftest_calls(void);
void *x4_patch_selftest_object(void);
const void *x4_patch_selftest_code_of(void);
unsigned char *x4_patch_selftest_near(uint32_t refuse, uint32_t *shown, unsigned char **first_refused);
size_t x4_patch_selftest_thunk(uint32_t offset, int what);

/* The sites (selftest.rs's indices) and what is done to them. */
enum {
    XP_CALL,
    XP_THROUGH,
    XP_LOAD,
    XP_WRONG,
    XP_SET0,
    XP_SET1,
    XP_SET2,
    XP_REGISTERS,
    XP_SITES
};
enum {
    XP_INSTALL,
    XP_STATE,
    XP_OWNED,
    XP_RESTORE,
    XP_INSTALLED,
    XP_AIMED,
    XP_REWRITE
};
enum {
    XP_SET_INSTALL,
    XP_SET_OWNED,
    XP_SET_SLICE,
    XP_SET_RESTORE
};
enum {
    XP_ALL_OR_NONE,
    XP_IN_ORDER
};
enum {
    XP_THUNK_READY,
    XP_THUNK_UNWIND,
    XP_THUNK_CODE,
    XP_THUNK_DISPATCH,
    XP_THUNK_ORIGINAL,
    XP_THUNK_PAGE
};

/* ---- The stand-in image: our code at the RVAs selftest.rs's facts name ---- */

#define XP_IMAGE_SIZE 0x10000u
#define XP_CALLER 0x1000u /* sub rsp,28h; call 0x1100 (the site, +4); add rsp,28h; ret */
#define XP_CALLEE 0x1100u /* mov eax,1; ret */
#define XP_THROUGH_FN 0x1200u /* sub rsp,28h; mov rax,rcx; call [rax+15f8h] (the site, +7); ... */
#define XP_LOADER 0x1300u /* mov rax,[rip -> 0x2000] (the site); ret */
#define XP_GLOBAL 0x2000u
#define XP_SET_CALLER 0x1400u /* three more callers of 0x1100, 0x100 apart */
#define XP_PAIR_ENTRY 0x1700u /* mov [rsp+8],rbx; mov eax,5; ret: a function a pair recipe copies */
#define XP_REGISTERS_FN 0x1800u /* sub rsp,28h; mov ecx,3; mov edx,4; call 0x1100 (the site, +0xe); ... */
#define XP_VIRTUAL 0x15f8u /* the slot the call-through calls */
#define XP_LOADED 0x123456789abcull /* what the rewritten load reads from our word (selftest.rs LOADED) */

static unsigned char test_xp_object[XP_VIRTUAL + 8];
static x4_patch_site test_xp_twin[XP_SITES];

static int test_xp_object_original(void *object) {
    assert(object == test_xp_object);
    return 2;
}
static void test_xp_poke(unsigned rva, const void *bytes, size_t n) {
    memcpy(X4P(rva), bytes, n);
    FlushInstructionCache(GetCurrentProcess(), X4P(rva), n);
}
static void test_xp_caller(unsigned rva) {
    const unsigned char head[5] = {0x48, 0x83, 0xec, 0x28, 0xe8}, tail[5] = {0x48, 0x83, 0xc4, 0x28, 0xc3};
    const int32_t rel = (int32_t)(XP_CALLEE - (rva + 9u));
    test_xp_poke(rva, head, 5);
    test_xp_poke(rva + 5, &rel, 4);
    test_xp_poke(rva + 9, tail, 5);
}
static void test_xp_image(void) {
    image = VirtualAlloc(NULL, XP_IMAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(image);
    test_xp_caller(XP_CALLER);
    for (unsigned i = 0; i < 3; i++) {
        test_xp_caller(XP_SET_CALLER + i * 0x100u);
    }
    const unsigned char callee[6] = {0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3};
    test_xp_poke(XP_CALLEE, callee, sizeof(callee));
    const unsigned char through[18] = {0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xc8, 0xff, 0x90,
                                       0xf8, 0x15, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3};
    test_xp_poke(XP_THROUGH_FN, through, sizeof(through));
    const unsigned char load[3] = {0x48, 0x8b, 0x05}, ret = 0xc3;
    const int32_t rel = (int32_t)(XP_GLOBAL - (XP_LOADER + 7u));
    const uint64_t global = 0x1111;
    test_xp_poke(XP_LOADER, load, 3);
    test_xp_poke(XP_LOADER + 3, &rel, 4);
    test_xp_poke(XP_LOADER + 7, &ret, 1);
    test_xp_poke(XP_GLOBAL, &global, 8);
    const unsigned char registers[24] = {0x48, 0x83, 0xec, 0x28, 0xb9, 0x03, 0x00, 0x00,
                                         0x00, 0xba, 0x04, 0x00, 0x00, 0x00, 0xe8, 0x00,
                                         0x00, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3};
    const int32_t to_callee = (int32_t)(XP_CALLEE - (XP_REGISTERS_FN + 0x13u));
    test_xp_poke(XP_REGISTERS_FN, registers, sizeof(registers));
    test_xp_poke(XP_REGISTERS_FN + 0xf, &to_callee, 4);
    const unsigned char pair[11] = {0x48, 0x89, 0x5c, 0x24, 0x08, 0xb8, 0x05, 0x00, 0x00, 0x00, 0xc3};
    test_xp_poke(XP_PAIR_ENTRY, pair, sizeof(pair));
    void *original = (void *)test_xp_object_original;
    memcpy(test_xp_object + XP_VIRTUAL, &original, 8);
}
static int test_xp_call(unsigned rva) {
    return ((int (*)(void))(void *)X4P(rva))();
}
static int test_xp_call_object(void) {
    return ((int (*)(void *))(void *)X4P(XP_THROUGH_FN))(test_xp_object);
}
static uint64_t test_xp_load(void) {
    return ((uint64_t (*)(void))(void *)X4P(XP_LOADER))();
}

/* ---- Helpers ---- */

static x4_patch_site *test_xp_site(int which) {
    return (x4_patch_site *)x4_patch_selftest_site(which);
}
/* How often the site is in the list of installed sites. */
static unsigned test_xp_listed(int which) {
    unsigned n = 0;
    for (const x4_patch_site *listed = x4_patches_installed; listed; listed = listed->next) {
        n += listed == test_xp_site(which);
    }
    return n;
}
static int test_xp_op(int which, int op) {
    return x4_patch_selftest_op(which, op);
}
/* The C twin aimed as the Rust site: the same fact, owner and target. */
static void test_xp_aim_twin(int which, int targets, int second) {
    x4_patch_site *twin = &test_xp_twin[which];
    const x4_site *fact = (const x4_site *)x4_patch_selftest_fact(which);
    const char *owner = x4_patch_selftest_owner();
    const unsigned char *target =
            targets ? (const unsigned char *)x4_patch_selftest_target(which, second) : NULL;
    if (which == XP_THROUGH || which == XP_WRONG) {
        x4_patch_aim_call_through(twin, fact, owner, target);
    } else if (which == XP_LOAD) {
        x4_patch_aim_load(twin, fact, owner, target);
    } else {
        x4_patch_aim_call(twin, fact, owner, target);
    }
}
/* The Rust record and its twin are the same up to the installed state
 * (padding and the list link excluded). */
static int test_xp_same(int which) {
    return !memcmp(test_xp_site(which), &test_xp_twin[which], offsetof(x4_patch_site, installed)) &&
           !memcmp(test_xp_site(which)->original, test_xp_twin[which].original, 2 * X4_PATCH_BYTES);
}

/* ---- Tests ---- */

static void test_xp_layouts(void) {
    const uint32_t site[15] = {sizeof(x4_patch_site),
                               _Alignof(x4_patch_site),
                               offsetof(x4_patch_site, site),
                               offsetof(x4_patch_site, owner),
                               offsetof(x4_patch_site, base),
                               offsetof(x4_patch_site, at),
                               offsetof(x4_patch_site, length),
                               offsetof(x4_patch_site, skip),
                               offsetof(x4_patch_site, write),
                               offsetof(x4_patch_site, memory),
                               offsetof(x4_patch_site, aimed),
                               offsetof(x4_patch_site, installed),
                               offsetof(x4_patch_site, original),
                               offsetof(x4_patch_site, ours),
                               offsetof(x4_patch_site, next)};
    const uint32_t fact[9] = {
            sizeof(x4_site),           _Alignof(x4_site),           offsetof(x4_site, rva),
            offsetof(x4_site, length), offsetof(x4_site, original), offsetof(x4_site, within),
            offsetof(x4_site, target), offsetof(x4_site, kind),     offsetof(x4_site, modrm)};
    for (unsigned i = 0; i < 15; i++) {
        assert(x4_patch_site_layout[i] == site[i]);
    }
    for (unsigned i = 0; i < 9; i++) {
        assert(x4_site_layout[i] == fact[i]);
    }
    assert(x4_patch_selftest_thunk(0, XP_THUNK_PAGE) == THUNK_PAGE_SIZE);
    printf("x4 patch: x4_patch_site (%u bytes) and x4_site (%u bytes) have the same layout in Rust PASS\n",
           (unsigned)sizeof(x4_patch_site), (unsigned)sizeof(x4_site));
}

/* Aimed from the same facts at the same targets, a Rust site and its C twin hold the same record. */
static void test_xp_aims(void) {
    assert(x4_patch_selftest_prepare());
    for (int targets = 0; targets <= 1; targets++) {
        x4_patch_selftest_aim(targets);
        for (int which = 0; which < XP_SITES; which++) {
            test_xp_aim_twin(which, targets, 0);
            assert(test_xp_same(which));
            assert(test_xp_op(which, XP_AIMED) == (targets && which != XP_WRONG));
            assert(test_xp_op(which, XP_STATE) == (which == XP_WRONG ? X4_PATCH_FOREIGN : X4_PATCH_X4));
            assert(x4_patch_state(test_xp_site(which)) == test_xp_op(which, XP_STATE));
            if (targets && which != XP_WRONG) {
                assert(x4_patch_reaches(test_xp_site(which), x4_patch_selftest_target(which, 0)));
                assert(x4_patch_reaches(test_xp_site(which), x4_patch_selftest_target(which, 1)));
            }
        }
    }
    assert(test_xp_site(XP_WRONG)->length == 0 && !test_xp_site(XP_WRONG)->aimed);
    printf("x4 patch: Rust and C aim the same records from the same facts (load, call, call-through, a "
           "fact of the wrong kind) PASS\n");
}

/* Our page, the stubs and Code::of. */
static void test_xp_pages(void) {
    assert(x4_patch_selftest_code_of() == (const void *)x4_patch_selftest_call_hook);
    const unsigned char *stub = x4_patch_selftest_target(XP_CALL, 0);
    const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *target;
    memcpy(&target, stub + 6, 8);
    assert(!memcmp(stub, jump, 6) && target == (void *)x4_patch_selftest_call_hook);
    MEMORY_BASIC_INFORMATION memory;
    assert(VirtualQuery(stub, &memory, sizeof(memory)) && memory.Protect == PAGE_EXECUTE_READ);
    uint64_t word;
    memcpy(&word, x4_patch_selftest_target(XP_LOAD, 0), 8);
    assert(word == XP_LOADED);
    assert(VirtualQuery(x4_patch_selftest_target(XP_LOAD, 0), &memory, sizeof(memory)) &&
           memory.Protect == PAGE_READWRITE);
    uint32_t shown = 0;
    unsigned char *refused = NULL;
    unsigned char *page = x4_patch_selftest_near(2, &shown, &refused);
    assert(page && shown == 3 && refused && refused != page);
    assert(x4_patch_reaches(test_xp_site(XP_CALL), page));
    assert(VirtualQuery(refused, &memory, sizeof(memory)) && memory.State == MEM_FREE);
    printf("x4 patch: own pages near the code (refused ones released), stubs jump to Rust, Code::of = the "
           "function PASS\n");
}

/* Installs write the twin's bytes, join the one list, and the stand-in code calls the Rust hooks. */
static void test_xp_installs(void) {
    x4_patch_selftest_aim(1);
    const int sites[3] = {XP_CALL, XP_THROUGH, XP_LOAD};
    assert(test_xp_call(XP_CALLER) == 1 && test_xp_call_object() == 2 && test_xp_load() == 0x1111);
    for (unsigned i = 0; i < 3; i++) {
        const int which = sites[i];
        const x4_patch_site *site = test_xp_site(which);
        test_xp_aim_twin(which, 1, 0);
        assert(test_xp_op(which, XP_INSTALL) == 1);
        assert(!memcmp(X4P(site->at), test_xp_twin[which].ours, site->length));
        assert(x4_patch_state(site) == X4_PATCH_OURS && test_xp_op(which, XP_STATE) == X4_PATCH_OURS);
        assert(test_xp_op(which, XP_OWNED) == 1 && x4_patch_owned(site) &&
               test_xp_op(which, XP_INSTALLED) == 1);
        assert(test_xp_listed(which) == 1);
    }
    const uint32_t calls = x4_patch_selftest_calls();
    assert(test_xp_call(XP_CALLER) == 7 && x4_patch_selftest_calls() == calls + 1);
    assert(test_xp_call_object() == 9 && x4_patch_selftest_object() == test_xp_object);
    assert(test_xp_load() == XP_LOADED);
    /* One list: a fingerprint over the code reads X4's bytes where Rust's sites are. */
    unsigned char view[0x400];
    assert(x4_patch_read_original(image, XP_CALLER, sizeof(view), view));
    assert(!memcmp(view + 4, test_xp_twin[XP_CALL].original, 5));
    assert(!memcmp(view + (XP_THROUGH_FN + 7 - XP_CALLER), test_xp_twin[XP_THROUGH].original, 6));
    assert(!memcmp(view + (XP_LOADER - XP_CALLER), test_xp_twin[XP_LOAD].original, 7));
    /* The gate's pin view (core/gate/view.h, under hash_ok) reads the same list: a module's start check over
     * bytes another module patched through the library sees X4's bytes (15 Dec: the background stage's call at
     * 0x9fe29d made pilot foot's pin refuse the start on both clients). Whole range, a range starting inside a
     * site, and the pin hash itself. */
    unsigned char gate_view[0x400];
    char want[65];
    assert(fp_patch_overlaps(X4P(XP_CALLER), sizeof(gate_view)));
    memcpy(gate_view, X4P(XP_CALLER), sizeof(gate_view));
    assert(memcmp(gate_view, view, sizeof(view)));
    fp_patch_view(X4P(XP_CALLER), gate_view, sizeof(gate_view));
    assert(!memcmp(gate_view, view, sizeof(view)));
    assert(fp_patch_overlaps(X4P(XP_CALLER + 6), 0x20));
    memcpy(gate_view, X4P(XP_CALLER + 6), 0x20);
    fp_patch_view(X4P(XP_CALLER + 6), gate_view, 0x20);
    assert(!memcmp(gate_view, view + 6, 0x20));
    assert(digest_hex(view, sizeof(view), want) && hash_ok(X4P(XP_CALLER), (ULONG)sizeof(view), want));
    /* The library's own state still reads its sites in place: ours, not the view's X4 bytes. */
    assert(x4_patch_state(test_xp_site(XP_CALL)) == X4_PATCH_OURS && !x4_patch_reading_in_place);
    /* The C twin installed where the Rust site was writes the same bytes. */
    unsigned char rust_bytes[5];
    memcpy(rust_bytes, X4P(XP_CALLER + 4), 5);
    assert(test_xp_op(XP_CALL, XP_RESTORE) == 1 && x4_patch_install(&test_xp_twin[XP_CALL]));
    assert(!memcmp(X4P(XP_CALLER + 4), rust_bytes, 5) && x4_patch_restore(&test_xp_twin[XP_CALL]));
    assert(test_xp_op(XP_CALL, XP_INSTALL) == 1);
    /* A register thunk as a call's target: it sets X4's rax from rcx and rdx (2 * 3 + 4). */
    assert(test_xp_call(XP_REGISTERS_FN) == 1 && test_xp_op(XP_REGISTERS, XP_INSTALL) == 1);
    assert(test_xp_call(XP_REGISTERS_FN) == 10 && test_xp_op(XP_REGISTERS, XP_RESTORE) == 1);
    assert(test_xp_call(XP_REGISTERS_FN) == 1);
    printf("x4 patch: Rust installs write C's bytes into the one list; X4's code calls the Rust hooks (call, "
           "call-through, load, a register thunk) PASS\n");
}

/* What C refuses, Rust refuses, with nothing written. */
static void test_xp_refusals(void) {
    const unsigned char junk[5] = {0xe8, 0x11, 0x22, 0x33, 0x44};
    unsigned char ours[5];
    memcpy(ours, X4P(XP_CALLER + 4), 5);
    assert(test_xp_op(XP_CALL, XP_INSTALL) == 0 && test_xp_listed(XP_CALL) == 1); /* ours already */
    assert(test_xp_op(XP_WRONG, XP_INSTALL) == 0 && !test_xp_listed(XP_WRONG)); /* the fact did not fit */
    test_xp_poke(XP_CALLER + 4, junk, 5); /* someone else's bytes */
    assert(test_xp_op(XP_CALL, XP_STATE) == X4_PATCH_FOREIGN && test_xp_op(XP_CALL, XP_OWNED) == 0);
    assert(test_xp_op(XP_CALL, XP_RESTORE) == 0 && test_xp_op(XP_CALL, XP_INSTALLED) == 1);
    assert(test_xp_listed(XP_CALL) == 1 && !memcmp(X4P(XP_CALLER + 4), junk, 5));
    assert(test_xp_op(XP_CALL, XP_REWRITE) == 0 && !memcmp(X4P(XP_CALLER + 4), junk, 5));
    test_xp_poke(XP_CALLER + 4, ours, 5);
    const int sites[3] = {XP_CALL, XP_THROUGH, XP_LOAD};
    for (unsigned i = 0; i < 3; i++) {
        assert(test_xp_op(sites[i], XP_RESTORE) == 1 && test_xp_op(sites[i], XP_INSTALLED) == 0);
        assert(!test_xp_listed(sites[i]) && test_xp_op(sites[i], XP_STATE) == X4_PATCH_X4);
        assert(test_xp_op(sites[i], XP_RESTORE) == 1 && !test_xp_listed(sites[i])); /* X4's already */
    }
    assert(x4_patches_installed == NULL);
    assert(test_xp_call(XP_CALLER) == 1 && test_xp_call_object() == 2 && test_xp_load() == 0x1111);
    unsigned char x4_bytes[5];
    memcpy(x4_bytes, X4P(XP_CALLER + 4), 5);
    test_xp_poke(XP_CALLER + 4, junk, 5);
    assert(test_xp_op(XP_CALL, XP_INSTALL) == 0 && !memcmp(X4P(XP_CALLER + 4), junk, 5) &&
           !test_xp_listed(XP_CALL));
    test_xp_poke(XP_CALLER + 4, x4_bytes, 5);
    x4_patch_selftest_aim(0); /* not aimed at a target: refused */
    assert(test_xp_op(XP_CALL, XP_INSTALL) == 0 && test_xp_op(XP_CALL, XP_STATE) == X4_PATCH_X4);
    x4_patch_selftest_aim(1);
    assert(test_xp_op(XP_CALL, XP_REWRITE) == 0); /* not installed */
    printf("x4 patch: Rust refuses as C (ours already, a wrong fact, foreign bytes, not aimed, "
           "not installed); "
           "restore puts X4's bytes back and leaves the list PASS\n");
}

/* An installed site rewritten to a new target: the twin's bytes, still owned, still listed once. */
static void test_xp_rewrites(void) {
    x4_patch_selftest_aim(1);
    assert(test_xp_op(XP_CALL, XP_INSTALL) == 1 && test_xp_call(XP_CALLER) == 7);
    test_xp_aim_twin(XP_CALL, 1, 1);
    assert(test_xp_op(XP_CALL, XP_REWRITE) == 1);
    assert(!memcmp(X4P(XP_CALLER + 4), test_xp_twin[XP_CALL].ours, 5));
    assert(!memcmp(test_xp_site(XP_CALL)->ours, test_xp_twin[XP_CALL].ours, 5));
    assert(test_xp_op(XP_CALL, XP_OWNED) == 1 && test_xp_listed(XP_CALL) == 1 &&
           test_xp_call(XP_CALLER) == 8);
    assert(test_xp_op(XP_THROUGH, XP_INSTALL) == 1 && test_xp_op(XP_THROUGH, XP_REWRITE) == 1);
    assert(test_xp_call_object() == 10 && test_xp_op(XP_THROUGH, XP_OWNED) == 1);
    uint64_t second;
    memcpy(&second, x4_patch_selftest_target(XP_LOAD, 1), 8);
    assert(test_xp_op(XP_LOAD, XP_INSTALL) == 1 && test_xp_op(XP_LOAD, XP_REWRITE) == 1);
    assert(test_xp_load() == second && test_xp_op(XP_LOAD, XP_OWNED) == 1);
    const int sites[3] = {XP_CALL, XP_THROUGH, XP_LOAD};
    for (unsigned i = 0; i < 3; i++) {
        assert(test_xp_op(sites[i], XP_RESTORE) == 1 && test_xp_op(sites[i], XP_STATE) == X4_PATCH_X4);
    }
    assert(test_xp_call(XP_CALLER) == 1 && test_xp_call_object() == 2 && test_xp_load() == 0x1111);
    printf("x4 patch: rewrites move installed sites to new targets in place "
           "(call, call-through, load) PASS\n");
}

/* Sets: in order keeps what went in, all or none takes it back; owned, slices, restore past a failure. */
static void test_xp_sets(void) {
    x4_patch_selftest_aim(1);
    const unsigned char junk[5] = {0xe8, 0x11, 0x22, 0x33, 0x44};
    unsigned char x4_bytes[5], ours[5];
    const unsigned second = XP_SET_CALLER + 0x100u + 4u, third = XP_SET_CALLER + 0x200u + 4u;
    memcpy(x4_bytes, X4P(second), 5);
    test_xp_poke(second, junk, 5);
    assert(x4_patch_selftest_set(XP_IN_ORDER, XP_SET_INSTALL, 0, 0) == 0);
    assert(test_xp_op(XP_SET0, XP_INSTALLED) == 1 && test_xp_op(XP_SET1, XP_INSTALLED) == 0);
    assert(test_xp_op(XP_SET2, XP_INSTALLED) == 0 && test_xp_op(XP_SET2, XP_STATE) == X4_PATCH_X4);
    assert(x4_patch_selftest_set(XP_IN_ORDER, XP_SET_OWNED, 0, 0) == 0);
    assert(x4_patch_selftest_set(XP_IN_ORDER, XP_SET_RESTORE, 0, 0) == 1);
    assert(test_xp_op(XP_SET0, XP_INSTALLED) == 0 && test_xp_op(XP_SET0, XP_STATE) == X4_PATCH_X4);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_INSTALL, 0, 0) == 0);
    assert(test_xp_op(XP_SET0, XP_INSTALLED) == 0 && test_xp_op(XP_SET0, XP_STATE) == X4_PATCH_X4);
    assert(!test_xp_listed(XP_SET0) && test_xp_op(XP_SET2, XP_STATE) == X4_PATCH_X4);
    assert(!memcmp(X4P(second), junk, 5) && x4_patches_installed == NULL);
    test_xp_poke(second, x4_bytes, 5);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_INSTALL, 0, 0) == 1);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_OWNED, 0, 0) == 1);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_SLICE, 1, 2) == 1);
    for (unsigned i = 0; i < 3; i++) {
        assert(test_xp_call(XP_SET_CALLER + i * 0x100u) == 7 && test_xp_listed(XP_SET0 + (int)i) == 1);
    }
    memcpy(ours, X4P(third), 5);
    test_xp_poke(third, junk, 5);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_OWNED, 0, 0) == 0);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_SLICE, 0, 2) == 1);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_SLICE, 2, 1) == 0);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_SLICE, 1, 9) == 0);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_SLICE, 3, 4) == 1);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_RESTORE, 0, 0) == 0);
    assert(test_xp_op(XP_SET0, XP_INSTALLED) == 0 && test_xp_op(XP_SET1, XP_INSTALLED) == 0);
    assert(test_xp_op(XP_SET2, XP_INSTALLED) == 1 && test_xp_listed(XP_SET2) == 1);
    test_xp_poke(third, ours, 5);
    assert(x4_patch_selftest_set(XP_ALL_OR_NONE, XP_SET_RESTORE, 0, 0) == 1);
    assert(x4_patches_installed == NULL && test_xp_op(XP_SET2, XP_STATE) == X4_PATCH_X4);
    printf("x4 patch: sets in order and all or none; owned, owned slices, "
           "restore past a changed site PASS\n");
}

/* The gate's thunk page through x4::thunk::Slot; a recipe whose target is a Rust function. */
static void test_xp_thunks(void) {
    assert(!thunk);
    assert(!x4_patch_selftest_thunk(576, XP_THUNK_CODE) && !x4_patch_selftest_thunk(576, XP_THUNK_READY));
    assert(!x4_patch_selftest_thunk(576, XP_THUNK_DISPATCH) &&
           !x4_patch_selftest_thunk(576, XP_THUNK_ORIGINAL));
    thunk = make_thunk();
    assert(thunk);
    assert(x4_patch_selftest_thunk(576, XP_THUNK_READY) == 1 && thunk_slot_ready(576));
    assert(x4_patch_selftest_thunk(576, XP_THUNK_CODE) == (size_t)(thunk + 576));
    assert(x4_patch_selftest_thunk(576, XP_THUNK_DISPATCH) == (size_t)(thunk + 576 + 32));
    assert(x4_patch_selftest_thunk(576, XP_THUNK_ORIGINAL) == (size_t)(thunk + 576));
    assert(x4_patch_selftest_thunk(0, XP_THUNK_CODE) == (size_t)thunk); /* a jump slot */
    assert(!x4_patch_selftest_thunk(0, XP_THUNK_DISPATCH) && !x4_patch_selftest_thunk(0, XP_THUNK_ORIGINAL));
    assert(!x4_patch_selftest_thunk(320, XP_THUNK_DISPATCH)); /* a trampoline */
    assert(x4_patch_selftest_thunk(320, XP_THUNK_ORIGINAL) == (size_t)(thunk + 320));
    assert(!x4_patch_selftest_thunk(40, XP_THUNK_READY) && !x4_patch_selftest_thunk(40, XP_THUNK_ORIGINAL));
    assert(!x4_patch_selftest_thunk(0, XP_THUNK_UNWIND)); /* no unwind recipe */
    assert(x4_patch_selftest_thunk(576, XP_THUNK_UNWIND) == 1 && thunk_unwind_prepare(576));
    DWORD64 base = 0;
    assert(RtlLookupFunctionEntry((DWORD64)(uintptr_t)(thunk + 580), &base, NULL) && base == (DWORD64)thunk);
    /* A recipe names a Rust hook by its C name: the jump and a pair's dispatch reach it. */
    unsigned char *page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(page);
    const thunk_recipe jump = {0, 16, THUNK_JUMP, 0, 0, 0, (void *)x4_patch_selftest_call_hook, {0}};
    const thunk_recipe pair = {64,
                               64,
                               THUNK_PAIR,
                               XP_PAIR_ENTRY,
                               5,
                               32,
                               (void *)x4_patch_selftest_call_hook,
                               {0x48, 0x89, 0x5c, 0x24, 0x08}};
    assert(thunk_emit_slot_at(page, &jump, NULL) && thunk_emit_slot_at(page + 64, &pair, X4P(XP_PAIR_ENTRY)));
    FlushInstructionCache(GetCurrentProcess(), page, 4096);
    const uint32_t calls = x4_patch_selftest_calls();
    assert(((int (*)(void))(void *)page)() == 7 && x4_patch_selftest_calls() == calls + 1);
    assert(((int (*)(void))(void *)(page + 64))() == 5); /* X4's function through the copied prologue */
    assert(((int (*)(void))(void *)(page + 96))() == 7 && x4_patch_selftest_calls() == calls + 2);
    printf("x4 patch: thunk slots (ready, unwind, code, dispatch, original) and recipes with a Rust target "
           "PASS\n");
}

#include "x4/tests/test_b5.h"

/* A rip-relative instruction jumped over (X4_SITE_RIP_REF, the C library alone): mov qword [rip+d32],42 at
 * XP_RIP_FN (11 bytes, its displacement at offset 3, followed by its immediate) stores into XP_RIP_WORD; the
 * stub skips it. X4's bytes carry the running displacement, not the fact's 9.00 one. */
#define XP_RIP_FN 0x1900u /* mov qword [rip -> 0x2010],42 (the site); ret */
#define XP_RIP_STUB 0x1a00u /* jmp back to XP_RIP_FN + 11 */
#define XP_RIP_WORD 0x2010u
static void test_xp_jump_over(void) {
    const unsigned char nine[11] = {0x48, 0xc7, 0x05, 0x44, 0x33, 0x22, 0x11, 0x2a, 0x00, 0x00, 0x00};
    const x4_site fact = {XP_RIP_FN, 11u, nine, NULL, XP_RIP_WORD, X4_SITE_RIP_REF, 3u};
    int32_t d = 0;
    assert(x4_patch_running_disp(&fact, &d) && d == (int32_t)(XP_RIP_WORD - (XP_RIP_FN + 11u)));
    unsigned char code[12];
    memcpy(code, nine, 11);
    memcpy(code + 3, &d, 4);
    code[11] = 0xc3;
    test_xp_poke(XP_RIP_FN, code, sizeof(code));
    const int32_t back = (int32_t)((XP_RIP_FN + 11u) - (XP_RIP_STUB + 5u));
    const unsigned char jmp = 0xe9;
    test_xp_poke(XP_RIP_STUB, &jmp, 1);
    test_xp_poke(XP_RIP_STUB + 1, &back, 4);
    uint64_t *word = (uint64_t *)(void *)X4P(XP_RIP_WORD);
    *word = 0;
    test_xp_call(XP_RIP_FN); /* X4's instruction runs (its rax: whatever it held) */
    assert(*word == 42);
    /* Facts that are no such site: another kind, a displacement past the end, no bytes. */
    const x4_site other = {XP_RIP_FN, 11u, nine, NULL, XP_RIP_WORD, X4_SITE_CALL, 3u},
                  past = {XP_RIP_FN, 11u, nine, NULL, XP_RIP_WORD, X4_SITE_RIP_REF, 8u},
                  bare = {XP_RIP_FN, 0u, NULL, NULL, XP_RIP_WORD, X4_SITE_RIP_REF, 3u};
    assert(!x4_patch_running_disp(&other, &d) && !x4_patch_running_disp(&past, &d) &&
           !x4_patch_running_disp(&bare, &d));
    x4_patch_site site, refused;
    memset(&site, 0, sizeof(site));
    memset(&refused, 0, sizeof(refused));
    x4_patch_aim_jump_over(&refused, &past, "xp_rip", X4P(XP_RIP_STUB));
    assert(!refused.length && !refused.aimed && !x4_patch_install(&refused));
    /* A stub beyond the jump's rel32: X4's bytes only, not aimed. */
    const unsigned char *beyond = (const unsigned char *)((uintptr_t)X4P(XP_RIP_FN) + 0x90000000ull);
    x4_patch_aim_jump_over(&site, &fact, "xp_rip", beyond);
    assert(site.length == 11 && !site.aimed && !memcmp(site.original, code, 11));
    assert(x4_patch_state(&site) == X4_PATCH_X4 && !x4_patch_install(&site));
    x4_patch_aim_jump_over(&site, &fact, "xp_rip", X4P(XP_RIP_STUB));
    const int32_t to_stub = (int32_t)(XP_RIP_STUB - (XP_RIP_FN + 5u));
    unsigned char ours[11];
    ours[0] = 0xe9;
    memcpy(ours + 1, &to_stub, 4);
    memset(ours + 5, 0xcc, 6);
    assert(site.aimed && !memcmp(site.ours, ours, 11) && !memcmp(site.original, code, 11));
    assert(x4_patch_install(&site) && !memcmp(X4P(XP_RIP_FN), ours, 11) &&
           x4_patch_state(&site) == X4_PATCH_OURS && x4_patch_owned(&site));
    unsigned char view[16];
    assert(x4_patch_read_original(image, XP_RIP_FN, 11, view) && !memcmp(view, code, 11));
    *word = 0;
    test_xp_call(XP_RIP_FN);
    assert(*word == 0); /* jumped over */
    assert(x4_patch_restore(&site) && !memcmp(X4P(XP_RIP_FN), code, 12) && !site.installed);
    test_xp_call(XP_RIP_FN);
    assert(*word == 42);
    printf("x4 patch: a rip-relative instruction (displacement inside, immediate after) jumped over "
           "to a stub; X4's bytes carry the running displacement; wrong facts and far stubs refused PASS\n");
}
/* A function that another build has compiled otherwise holds our call at another distance from its start (the
 * save's 9f1a2b: 0xc5b bytes in 9.00, 0x121e in GOG's X4). X4's bytes are read there in every build, and
 * someone else's bytes are refused there. */
static void test_xp_moved_inside(void) {
    static const unsigned char ours[5] = {0xe8, 1, 2, 3, 4};
    static unsigned char was[0x15b4], view[0x15b4];
    const unsigned build = x4_build;
    unsigned char *const saved = image, *const room = VirtualAlloc(NULL, 0x1000000u, MEM_RESERVE, PAGE_NOACCESS);
    unsigned moved = 0;
    assert(room);
    for (unsigned i = 0; i < sizeof(was); i++) {
        was[i] = (unsigned char)(i * 7u + (i >> 8));
    }
    image = pnat_base = room;
    for (x4_build = 0; x4_build < X4_BUILDS; x4_build++) {
        const size_t start = x4_rva(0x9f0dd0u), at = x4_rva(0x9f1a2bu) - start;
        x4_patch_site site;
        memset(&site, 0, sizeof(site));
        site.owner = "xp_moved";
        site.at = 0x9f1a2bu;
        site.length = sizeof(ours);
        site.aimed = 1;
        assert(at + sizeof(ours) <= sizeof(was));
        assert(VirtualAlloc(room + (start & ~(size_t)0xfffu), 0x3000, MEM_COMMIT, PAGE_READWRITE));
        memcpy(room + start, was, sizeof(was));
        memcpy(site.original, was + at, sizeof(ours));
        memcpy(site.ours, ours, sizeof(ours));
        memcpy(room + start + at, ours, sizeof(ours));
        x4_patch_assume_installed(&site);
        assert(x4_patch_read_original(room, 0x9f0dd0u, sizeof(view), view) && !memcmp(view, was, sizeof(was)));
        room[start + at + 1] ^= 0x55u;
        assert(!x4_patch_read_original(room, 0x9f0dd0u, sizeof(view), view));
        x4_patch_forget(&site);
        moved += at != 0xc5bu;
    }
    assert(moved == 1); /* GOG's alone */
    x4_build = build;
    image = pnat_base = saved;
    assert(VirtualFree(room, 0, MEM_RELEASE));
    printf("x4 patch: X4's bytes of a function read back where our call lies in each build PASS\n");
}

int main(void) {
    test_b5();
    test_xp_image();
    test_xp_layouts();
    test_xp_aims();
    test_xp_pages();
    test_xp_installs();
    test_xp_refusals();
    test_xp_rewrites();
    test_xp_sets();
    test_xp_thunks();
    test_xp_jump_over();
    test_xp_moved_inside();
    printf("x4 patch (B4) tests PASS\n");
    return 0;
}
