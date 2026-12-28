/* native_gate_portable_math: stubs, entry CAS with the other threads frozen, the
 * entry-window guard, check, restore and arm refusals on the synthetic image; with
 * X4.exe: the pins, and the CRT entries and helpers executed in a relocated copy of
 * the image before, during and after the redirection. */
static DWORD WINAPI test_pmath_spin(LPVOID unused) {
    (void)unused;
    for (;;) {
        Sleep(1);
    }
}
#ifdef X4MP_RUST_PORTABLE_MATH
#define PM_BITS_EMBEDDED
#include "determinism/float/tests/test_portable_math_bits.c"
#undef PM_BITS_EMBEDDED
#endif
#ifdef X4MP_RUST_PORTABLE_MATH
/* Feed both the raw library and the replacement the same MXCSR, including on a warm hit. */
static void test_pmath_cache_value(uint32_t bits, unsigned csr) {
    float x;
    memcpy(&x, &bits, sizeof(x));
    for (unsigned op = 0; op < 4; ++op) {
        float expected[4] = {0}, got[4] = {0};
        _mm_setcsr(csr);
        if (op == 0) {
            expected[0] = x4pm_sinf(x);
        }
        if (op == 1) {
            expected[0] = x4pm_cosf(x);
        }
        if (op == 2) {
            _mm_storeu_ps(expected, pmath_sincosf_one(x));
        }
        if (op == 3) {
            _mm_storeu_ps(expected, pmath_sincosf_two(x, -2.0f));
        }
        unsigned after = _mm_getcsr();
        for (unsigned k = 0; k < 3; ++k) {
            _mm_setcsr(k ? after : csr);
            if (op == 0) {
                got[0] = x4pmath_cached_sin(x);
            }
            if (op == 1) {
                got[0] = x4pmath_cached_cos(x);
            }
            if (op == 2) {
                _mm_storeu_ps(got, pmath_cached_one(x));
            }
            if (op == 3) {
                _mm_storeu_ps(got, pmath_cached_two(x, -2.0f));
            }
            assert(_mm_getcsr() == after && !memcmp(expected, got, sizeof(got)));
        }
    }
}

/* Opt in for an optimized test build only. Verify mode calls the reference exactly once per entry,
 * checks each proposed shortcut and returns the reference itself for all rejected inputs. */
#ifdef X4MP_PM_EXHAUSTIVE
static DWORD WINAPI test_pmath_domain(LPVOID arg) {
    unsigned lane;
    memcpy(&lane, arg, sizeof(lane));
    for (uint64_t raw = lane; raw <= UINT32_MAX; raw += 4) {
        uint32_t bits = (uint32_t)raw;
        float x;
        memcpy(&x, &bits, sizeof(x));
        _mm_setcsr(_MM_MASK_MASK);
        x4pmath_cached_sin(x);
        _mm_setcsr(_MM_MASK_MASK);
        x4pmath_cached_cos(x);
        _mm_setcsr(_MM_MASK_MASK);
        x4pmath_cached_pair(x);
    }
    return 0;
}
static void test_pmath_exhaustive(void) {
    char row[512];
    HANDLE workers[4];
    unsigned lane[4] = {0, 1, 2, 3};
    for (unsigned i = 0; i < 4; i++) {
        workers[i] = CreateThread(NULL, 0, test_pmath_domain, lane + i, 0, NULL);
        assert(workers[i]);
    }
    assert(WaitForMultipleObjects(4, workers, TRUE, INFINITE) == WAIT_OBJECT_0);
    for (unsigned i = 0; i < 4; i++) {
        CloseHandle(workers[i]);
    }
    assert(pmath_status(row, sizeof(row)) > 0);
    printf("portable math exhaustive 2^32 inputs: %s\n", row);
    fflush(stdout);
    assert(strstr(row, "trig_calls=12884901888 ") && strstr(row, "pm_fast=2 "));
    assert(strstr(row, "trig_mismatch=0") && !strstr(row, "trig_hits=0"));
}
#endif

static void test_pmath_cache(void) {
    static const uint32_t edge[] = {0,
                                    1u << 31,
                                    1,
                                    (1u << 31) | ((1u << 23) - 1),
                                    1u << 23, /* signed zeros, subnormals */
                                    1061752795,
                                    1070141403,
                                    3226013659u,
                                    (255u << 23) - 1, /* pi/4, pi/2, -pi, max */
                                    255u << 23,
                                    511u << 23,
                                    (255u << 23) | (1u << 22) | 66,
                                    (511u << 23) | 291,
                                    UINT32_MAX,
                                    UINT32_MAX / 255,
                                    0};
    const unsigned before = _mm_getcsr();
    const unsigned standard = _MM_MASK_MASK;
    const unsigned nonstandard = standard | _MM_ROUND_TOWARD_ZERO | _MM_FLUSH_ZERO_ON;
    char row[512];
    uint64_t hits = 0;
    for (unsigned trial = 4; trial; --trial) {
        unsigned mode = trial % 2 ? 1 : 2;
        const char *name = trial > 2 ? "X4MP_PM_FAST" : "X4MP_TRIG_CACHE";
        assert(SetEnvironmentVariableA(name, mode == 2 ? "2" : "1"));
        assert(pmath_write_page() && pmath_page_ok());
#ifdef X4MP_PM_EXHAUSTIVE
        if (trial == 4) {
            test_pmath_exhaustive();
        }
#endif
        unsigned replaced = 0;
        for (unsigned i = 0; i < PMATH_COUNT; i++) {
            uintptr_t target;
            memcpy(&target, pmath_page + i * PMATH_STUB + 6, sizeof(target));
            assert(target == pmath_trig_target(i, 1));
            replaced += target != (uintptr_t)pmath_sites[i].target;
        }
        assert(replaced == 4);
        for (unsigned k = 0; k < sizeof(edge) / sizeof(*edge); ++k) {
            test_pmath_cache_value(edge[k], standard);
            test_pmath_cache_value(edge[k], nonstandard);
            test_pmath_cache_value(edge[k], standard);
        }
        uint32_t x = 47;
        for (unsigned k = 0; k < 4096; ++k) {
            x = 1664525u * x + 1013904223u;
            test_pmath_cache_value(x, k & 1 ? standard | _MM_EXCEPT_INEXACT : standard);
        }
        _mm_setcsr(before);
        assert(pmath_status(row, sizeof(row)) > 0 && strstr(row, "trig_mismatch=0"));
        const char *metric = strstr(row, "trig_hits=");
        assert(metric);
        uint64_t total = strtoull(metric + strlen("trig_hits="), NULL, 10);
        assert(total > hits);
        hits = total;
        assert(mode == 2 ? strstr(row, "trig_saved=0") != NULL : !strstr(row, "trig_saved=0"));
        assert(strstr(row, trial > 2 ? "trig=0 " : "pm_fast=0 "));
        assert(SetEnvironmentVariableA(name, "0"));
    }
    assert(pmath_write_page() && pmath_page_ok());
    assert(pmath_status(row, sizeof(row)) > 0 && !strstr(row, "trig="));
    printf("portable math kernel and cache exact results and MXCSR PASS\n");
}
#endif

static void test_portable_math(void) {
#ifdef X4MP_RUST_PORTABLE_MATH
    test_portable_math_bits();
#endif
    unsigned char *saved_page = pmath_page;
    uint32_t saved_active = stats.active;
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    static const unsigned char prologue[5] = {0x48, 0x83, 0xec, 0x68, 0x90};
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        memcpy(X4P(pmath_sites[i].rva), prologue, 5);
        memcpy(pmath_original[i], prologue, 5);
    }
    pmath_page = pmath_alloc_page();
    assert(pmath_page && pmath_write_page() && pmath_page_ok());
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        assert(pmath_state(i) == 0);
    }
    /* Freeze/thaw with a live thread; then every entry is a jmp to its stub and every stub to its target. */
    HANDLE other = CreateThread(NULL, 0, test_pmath_spin, NULL, 0, NULL);
    assert(other);
    Sleep(5);
    assert(pmath_switch(1) == 1 && !pmath_frozen_count);
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        unsigned char *entry = X4P(pmath_sites[i].rva);
        int32_t rel;
        memcpy(&rel, entry + 1, 4);
        assert(pmath_state(i) == 1 && entry[0] == 0xe9 && entry + 5 + rel == pmath_page + i * PMATH_STUB);
        unsigned char *stub = pmath_page + i * PMATH_STUB;
        void *target;
        memcpy(&target, stub + 6, 8);
        assert(stub[0] == 0xff && stub[1] == 0x25 && !stub[2] && !stub[5] && target == pmath_sites[i].target);
    }
    pmath_installed = 1;
    pmath_failures = 0;
    assert(pmath_owned() && pmath_check());
    X4P(pmath_sites[3].rva + 2)[0] ^= 1;
    assert(!pmath_owned());
    X4P(pmath_sites[3].rva + 2)[0] ^= 1;
    assert(pmath_owned());
    DWORD old, ignored;
    assert(VirtualProtect(pmath_page, 0x1000, PAGE_READWRITE, &old));
    pmath_page[7 * PMATH_STUB + 9] ^= 1;
    assert(!pmath_owned() && !pmath_check() && !strcmp(pmath_stage, "site_changed"));
    pmath_page[7 * PMATH_STUB + 9] ^= 1;
    assert(VirtualProtect(pmath_page, 0x1000, PAGE_EXECUTE_READ, &ignored));
    pmath_failures = 0;
    char out[320];
    assert(pmath_status(out, sizeof(out)) > 0 && strstr(out, "installed=1 sites=29 "));
    pmath_restore();
    assert(!pmath_installed && pmath_restored && !strcmp(pmath_stage, "restored"));
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        assert(pmath_state(i) == 0 && !memcmp(X4P(pmath_sites[i].rva), prologue, 5));
    }
    /* A thread standing inside a 5-byte window blocks the switch; nothing is written. */
    unsigned rva = pmath_sites[5].rva;
    assert(VirtualProtect(X4P(rva), 16, PAGE_EXECUTE_READWRITE, &old));
    X4P(rva + 2)[0] = 0xeb;
    X4P(rva + 3)[0] = 0xfe; /* jmp $ */
    HANDLE parked = CreateThread(NULL, 0, (LPTHREAD_START_ROUTINE)(void *)(X4P(rva) + 2), NULL, 0, NULL);
    assert(parked);
    Sleep(20);
    memcpy(pmath_original[5], X4P(rva), 5);
    unsigned busy = pmath_busy;
    assert(pmath_switch(1) == 0 && pmath_busy >= busy + 200);
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        assert(pmath_state(i) == 0);
    }
    TerminateThread(parked, 0);
    WaitForSingleObject(parked, INFINITE);
    CloseHandle(parked);
    memcpy(X4P(rva), prologue, 5);
    memcpy(pmath_original[5], prologue, 5);
    VirtualProtect(X4P(rva), 16, old, &ignored);
    TerminateThread(other, 0);
    WaitForSingleObject(other, INFINITE);
    CloseHandle(other);
    /* Arm refusals: state, then the pins of the synthetic image. */
    stats.active = 1;
    stats.issued = 0;
    boot_mode = 1;
    boot_phase = 0;
    ui_thread = GetCurrentThreadId();
    assert(!pmath_arm() && !strcmp(pmath_stage, "pins") && pmath_kat_value == X4PM_KAT_EXPECTED);
    stats.issued = 1;
    assert(!pmath_arm() && !strcmp(pmath_stage, "state"));
    stats.issued = 0;
    boot_phase = 2;
    assert(!pmath_arm());
    boot_phase = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!pmath_arm());
    /* The lane adapters. */
    float s, c, s2, c2;
    x4pm_sincosf(0.5f, &s, &c);
    x4pm_sincosf(-2.0f, &s2, &c2);
    float lanes[4];
    _mm_storeu_ps(lanes, pmath_sincosf_two(0.5f, -2.0f));
    assert(!memcmp(&lanes[0], &s, 4) && !memcmp(&lanes[1], &c, 4) && !memcmp(&lanes[2], &s2, 4) &&
           !memcmp(&lanes[3], &c2, 4));
    _mm_storeu_ps(lanes, pmath_sincosf_one(-2.0f));
    assert(!memcmp(&lanes[0], &s2, 4) && !memcmp(&lanes[1], &c2, 4) && lanes[2] == 0.0f);
    double ds, dc, dl[2];
    x4pm_sincos(3.0, &ds, &dc);
    _mm_storeu_pd(dl, pmath_sincos_one(3.0));
    assert(dl[0] == ds && dl[1] == dc);
#ifdef X4MP_RUST_PORTABLE_MATH
    test_pmath_cache();
#endif
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        memset(X4P(pmath_sites[i].rva), 0, 5);
    }
    VirtualFree(pmath_page, 0, MEM_RELEASE);
    pmath_page = saved_page;
    pmath_restored = 0;
    pmath_stage = "idle";
    pmath_busy = pmath_attempts = 0;
    stats.active = saved_active;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("portable math stubs/freeze/window guard/check/restore/arm/lane tests PASS\n");
}

/* X4.exe mapped, relocated and executable, so the pinned CRT entries can be called in place. */
static unsigned char *test_pmath_map(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *m = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE,
                                    PAGE_EXECUTE_READWRITE);
    assert(m);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread(m + section.VirtualAddress, 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    IMAGE_DATA_DIRECTORY reloc = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_BASERELOC];
    uint64_t delta = (uint64_t)(uintptr_t)m - nt.OptionalHeader.ImageBase;
    unsigned applied = 0;
    for (unsigned at = 0; at + 8 <= reloc.Size;) {
        IMAGE_BASE_RELOCATION *block = (IMAGE_BASE_RELOCATION *)(m + reloc.VirtualAddress + at);
        if (block->SizeOfBlock < 8) {
            break;
        }
        WORD *entries = (WORD *)(block + 1);
        unsigned count = (block->SizeOfBlock - 8) / 2;
        for (unsigned i = 0; i < count; i++) {
            if (entries[i] >> 12 == IMAGE_REL_BASED_DIR64) {
                *(uint64_t *)(m + block->VirtualAddress + (entries[i] & 0xfff)) += delta;
                ++applied;
            }
        }
        at += block->SizeOfBlock;
    }
    assert(applied > 100000);
    return m;
}
typedef float (*test_pmath_f1)(float);
typedef float (*test_pmath_f2)(float, float);
typedef double (*test_pmath_d1)(double);
typedef double (*test_pmath_d2)(double, double);
typedef __m128 (*test_pmath_p1)(float);
typedef __m128 (*test_pmath_p2)(float, float);
typedef __m128d (*test_pmath_pd)(double);
static const float test_pmath_inputs[][2] = {{0.5f, 2.0f},   {1.25f, -0.75f}, {-3.0f, 0.3f},
                                             {100.0f, 1.5f}, {1e-3f, 7.0f},   {0.875f, 0.125f}};
#define TEST_PMATH_N (sizeof(test_pmath_inputs) / sizeof(*test_pmath_inputs))
/* Inside each domain and without overflow: the native error paths need the CRT's per-thread data. */
static void test_pmath_args(const char *name, float *x) {
    if (!strncmp(name, "asin", 4) || !strncmp(name, "acos", 4)) {
        *x = *x / 128.0f;
    }
    if (!strncmp(name, "log", 3) || !strncmp(name, "pow", 3)) {
        *x = *x < 0 ? -*x : *x;
    }
    if (!strncmp(name, "exp", 3)) {
        *x = *x / 8.0f;
    }
}
/* Every entry at every input: 4 lanes of bits (unused lanes 0). */
static void test_pmath_run(uint32_t out[PMATH_COUNT][TEST_PMATH_N][4]) {
    memset(out, 0, sizeof(uint32_t) * PMATH_COUNT * TEST_PMATH_N * 4);
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        for (unsigned k = 0; k < TEST_PMATH_N; k++) {
            void *f = X4P(pmath_sites[i].rva);
            float x = test_pmath_inputs[k][0], y = test_pmath_inputs[k][1];
            test_pmath_args(pmath_sites[i].name, &x);
            float rf;
            double rd;
            float lanes[4];
            double dl[2];
            switch (pmath_sites[i].kind) {
                case PMATH_F1:
                    rf = ((test_pmath_f1)f)(x);
                    memcpy(&out[i][k][0], &rf, 4);
                    break;
                case PMATH_F2:
                    rf = ((test_pmath_f2)f)(x, y);
                    memcpy(&out[i][k][0], &rf, 4);
                    break;
                case PMATH_D1:
                    rd = ((test_pmath_d1)f)((double)x);
                    memcpy(&out[i][k][0], &rd, 8);
                    break;
                case PMATH_D2:
                    rd = ((test_pmath_d2)f)((double)x, (double)y);
                    memcpy(&out[i][k][0], &rd, 8);
                    break;
                case PMATH_P1:
                    _mm_storeu_ps(lanes, ((test_pmath_p1)f)(x));
                    memcpy(out[i][k], lanes, 8);
                    break;
                case PMATH_P2:
                    _mm_storeu_ps(lanes, ((test_pmath_p2)f)(x, y));
                    memcpy(out[i][k], lanes, 16);
                    break;
                case PMATH_PD:
                    _mm_storeu_pd(dl, ((test_pmath_pd)f)((double)x));
                    memcpy(out[i][k], dl, 16);
                    break;
            }
        }
    }
}
static double test_pmath_value(const pmath_site *s, const uint32_t bits[4], unsigned lane) {
    float f;
    double d;
    if (s->kind == PMATH_D1 || s->kind == PMATH_D2 || s->kind == PMATH_PD) {
        memcpy(&d, bits + 2 * lane, 8);
        return d;
    }
    memcpy(&f, bits + lane, 4);
    return f;
}
static void test_portable_math_native_image(const char *path) {
    unsigned char *prior = image, *saved_page = pmath_page;
    image = test_pmath_map(path);
    pmath_page = NULL;
    assert(pmath_pins());
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        memcpy(pmath_original[i], X4P(pmath_sites[i].rva), 5);
    }
    /* The CRT keeps its SSE2 bodies here (__use_fma3_lib is 0 before CRT start-up). */
    int flag = -1;
    memcpy(&flag, X4P(PMATH_FMA3_FLAG), 4);
    assert(flag == 0);
    static uint32_t native[PMATH_COUNT][TEST_PMATH_N][4], ours[PMATH_COUNT][TEST_PMATH_N][4],
            back[PMATH_COUNT][TEST_PMATH_N][4];
    test_pmath_run(native);
    /* Native results name the functions the table claims (loose: the CRT is not the reference). */
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        for (unsigned k = 0; k < TEST_PMATH_N; k++) {
            const pmath_site *s = &pmath_sites[i];
            float fx = test_pmath_inputs[k][0];
            test_pmath_args(s->name, &fx);
            double x = fx, y = test_pmath_inputs[k][1];
            double want[4] = {0}, got;
            unsigned lanes = 1;
            const char *n = s->name;
            if (!strcmp(n, "sincosf_one") || !strcmp(n, "sincos_one")) {
                want[0] = sin(x);
                want[1] = cos(x);
                lanes = 2;
            } else if (!strcmp(n, "sincosf_two")) {
                want[0] = sin(x);
                want[1] = cos(x);
                want[2] = sin((float)y);
                want[3] = cos((float)y);
                lanes = 4;
            } else if (!strncmp(n, "sin", 3)) {
                want[0] = sin(x);
            } else if (!strncmp(n, "cos", 3)) {
                want[0] = cos(x);
            } else if (!strncmp(n, "tan", 3)) {
                want[0] = tan(x);
            } else if (!strncmp(n, "asin", 4)) {
                want[0] = asin(x);
            } else if (!strncmp(n, "acos", 4)) {
                want[0] = acos(x);
            } else if (!strncmp(n, "atan2", 5)) {
                want[0] = atan2(x, y);
            } else if (!strncmp(n, "atan", 4)) {
                want[0] = atan(x);
            } else if (!strncmp(n, "exp2", 4)) {
                want[0] = exp2(x);
            } else if (!strncmp(n, "exp", 3)) {
                want[0] = exp(x);
            } else if (!strncmp(n, "log10", 5)) {
                want[0] = log10(x);
            } else if (!strncmp(n, "log2", 4)) {
                want[0] = log2(x);
            } else if (!strncmp(n, "log", 3)) {
                want[0] = log(x);
            } else if (!strncmp(n, "pow", 3)) {
                want[0] = pow(x, y);
            } else {
                assert(!"unclassified entry");
            }
            for (unsigned lane = 0; lane < lanes; lane++) {
                got = test_pmath_value(s, native[i][k], lane);
                double tolerance = s->kind == PMATH_P1 || s->kind == PMATH_P2
                                           ? 2e-5
                                           : 1e-5 * (fabs(want[lane]) > 1 ? fabs(want[lane]) : 1);
                if (fabs(got - want[lane]) > tolerance) {
                    printf("native %s(%g,%g) lane %u = %.9g, want %.9g\n", n, x, y, lane, got, want[lane]);
                    assert(0);
                }
            }
        }
    }
    /* Redirected: every entry returns the portable library's bits. */
    pmath_page = pmath_alloc_page();
    assert(pmath_page && pmath_write_page());
    assert(pmath_switch(1) == 1);
    pmath_installed = 1;
    assert(pmath_owned() && pmath_pins());
    /* Other modules' pins over these functions (world position RNG hashes acosf, sinf and
     * 0x1750210 whole) pass while installed: hash_ok, read_local and sample_read see the
     * originals; the raw bytes are our jumps. */
    {
        static unsigned char viewed[0x2000];
        for (unsigned i = 0; i < PMATH_COUNT; i++) {
            const pmath_site *s = &pmath_sites[i];
            assert(X4P(s->rva)[0] == 0xe9 && hash_ok(X4P(s->rva), s->size, s->sha));
            assert(read_local(X4P(s->rva), viewed, s->size) && hash_ok(viewed, s->size, s->sha));
            unsigned char around[9];
            assert(sample_read(X4P(s->rva) - 2, around, 9) && !memcmp(around + 2, pmath_original[i], 5));
        }
    }
    test_pmath_run(ours);
    for (unsigned i = 0; i < PMATH_COUNT; i++) {
        for (unsigned k = 0; k < TEST_PMATH_N; k++) {
            const pmath_site *s = &pmath_sites[i];
            uint32_t want[4] = {0};
            float x = test_pmath_inputs[k][0], y = test_pmath_inputs[k][1];
            test_pmath_args(s->name, &x);
            float rf;
            double rd;
            float lanes[4];
            double dl[2];
            switch (s->kind) {
                case PMATH_F1:
                    rf = ((test_pmath_f1)s->target)(x);
                    memcpy(want, &rf, 4);
                    break;
                case PMATH_F2:
                    rf = ((test_pmath_f2)s->target)(x, y);
                    memcpy(want, &rf, 4);
                    break;
                case PMATH_D1:
                    rd = ((test_pmath_d1)s->target)((double)x);
                    memcpy(want, &rd, 8);
                    break;
                case PMATH_D2:
                    rd = ((test_pmath_d2)s->target)((double)x, (double)y);
                    memcpy(want, &rd, 8);
                    break;
                case PMATH_P1:
                    _mm_storeu_ps(lanes, ((test_pmath_p1)s->target)(x));
                    memcpy(want, lanes, 8);
                    break;
                case PMATH_P2:
                    _mm_storeu_ps(lanes, ((test_pmath_p2)s->target)(x, y));
                    memcpy(want, lanes, 16);
                    break;
                case PMATH_PD:
                    _mm_storeu_pd(dl, ((test_pmath_pd)s->target)((double)x));
                    memcpy(want, dl, 16);
                    break;
            }
            assert(!memcmp(ours[i][k], want, 16));
        }
    }
    /* Restored: the native results again, bit for bit. */
    pmath_restore();
    assert(!pmath_installed && pmath_pins() && !InterlockedCompareExchange(&pmath_any, 0, 0));
    test_pmath_run(back);
    assert(!memcmp(native, back, sizeof(native)));
    VirtualFree(pmath_page, 0, MEM_RELEASE);
    pmath_page = saved_page;
    pmath_restored = 0;
    pmath_stage = "idle";
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("portable math: 29 pinned CRT entries and helpers executed natively, redirected and restored; other modules' pins over them pass through the original-byte view");
}
