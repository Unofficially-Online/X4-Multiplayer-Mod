/* Exercise all ten generator arguments and the native exception path through the real hook. */
#include <windows.h>
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>
static unsigned char *image, *thunk;
#include "x4/builds.h"
/* With the module in Rust, its calls into C reach the stand-ins below (x4/rust_imports.h after them). */
#define X4_RUST_OWN_IMPORTS_CREATION_TRACE_FORWARD
/* native_gate_spawn_rng stays off here too (determinism/random/tests/test_spawn_rng.h runs it). */
typedef struct {
    int active;
    uint64_t site;
    uint32_t chain[4];
} spawn_rng_scope;
static unsigned begins, ends, originals;
static int throw_original;
static uintptr_t expected_state = 7;
static int spawn_rng_begin(uintptr_t state, spawn_rng_scope *s) {
    assert(state == expected_state && ++begins == 1);
    s->active = 0;
    SetLastError(1);
    return 0;
}
static void spawn_rng_end(spawn_rng_scope *s, int normal) {
    assert(!s->active && normal == !throw_original && ++ends == 1);
    SetLastError(2);
}
/* the gate's walk (x4/unwind.h); spawn RNG stays off here, so the chain is never asked */
static USHORT unwind_capture(ULONG skip, ULONG capacity, void **frames, PULONG hash) {
    return RtlCaptureStackBackTrace(skip + 1, capacity, frames, hash);
}
#include "determinism/random/creation_trace_forward.h"
static DWORD native_exception_flags;
static unsigned native_exception_baseline;
static __attribute__((noinline)) void native_throw(void) {
    const ULONG_PTR data[] = {0x123456789abcdef0ULL, 0x778899aabbccddeeULL, 0x5678};
    RaiseException(0xe04d5041, 0, 3, data);
}
#ifdef X4MP_RUST_CREATION_TRACE_FORWARD
#include "x4/rust_imports.h"
#endif
#define ORIGINAL __attribute__((noinline))
static ORIGINAL uintptr_t original_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                            unsigned char e, uintptr_t f, uintptr_t g, unsigned h,
                                            unsigned char i, unsigned char j) {
    assert(GetLastError() == 0x12345678 && ++originals == 1);
    assert(a == 1 && b == 2 && c == 3 && d == 4 && e == 5 && f == 6 && g == 7 && h == 8 && i == 9 && j == 10);
    SetLastError(0x55667788);
    if (throw_original) {
        native_throw();
    }
    return 0xabcdef1234567890ULL;
}
static ORIGINAL uintptr_t original_station_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                                    uintptr_t e, uintptr_t f, uintptr_t g, uintptr_t h,
                                                    uintptr_t i, unsigned j) {
    assert(GetLastError() == 0x12345678 && ++originals == 1);
    assert(a == 1 && b == 2 && c == 3 && d == 4 && e == 5 && f == 6 && g == 8 && h == 7 && i == 9 && j == 10);
    SetLastError(0x55667788);
    if (throw_original) {
        native_throw();
    }
    return 0x123456789abcdef0ULL;
}
static ORIGINAL uintptr_t original_station_loadout(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                                   uintptr_t e) {
    assert(GetLastError() == 0x12345678 && ++originals == 1);
    assert(a == 1 && b == 2 && c == 3 && d == 4 && e == 7);
    SetLastError(0x55667788);
    if (throw_original) {
        native_throw();
    }
    return 0xfedcba9876543210ULL;
}
static unsigned char test_god_entry[0x180];
static uintptr_t test_god_expected_a;
static ORIGINAL uintptr_t original_god_spawn(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                             uintptr_t e) {
    assert(GetLastError() == 0x12345678 && ++originals == 1);
    assert(a == test_god_expected_a && b == 2 && c == 3 && d == 4 && e == 5);
    SetLastError(0x55667788);
    if (throw_original) {
        native_throw();
    }
    return 0x554433221100ffeeULL;
}
static void jump(unsigned char *out, void *target) {
    const unsigned char op[] = {0xff, 0x25, 0, 0, 0, 0};
    memcpy(out, op, 6);
    memcpy(out + 6, &target, 8);
}
static int exception_matches(EXCEPTION_POINTERS *p) {
    const EXCEPTION_RECORD *r = p->ExceptionRecord;
    assert(r->ExceptionCode == 0xe04d5041 && r->NumberParameters == 3);
    /* Windows may add software-origin flags. Compare with the direct native
     * throw instead of assuming RaiseException exposes its input flags. */
    if (!native_exception_baseline) {
        native_exception_baseline = 1;
        native_exception_flags = r->ExceptionFlags;
    } else {
        assert(r->ExceptionFlags == native_exception_flags);
    }
    assert(r->ExceptionInformation[0] == 0x123456789abcdef0ULL &&
           r->ExceptionInformation[1] == 0x778899aabbccddeeULL && r->ExceptionInformation[2] == 0x5678);
    return EXCEPTION_EXECUTE_HANDLER;
}
int main(void) {
    thunk = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    image = VirtualAlloc(NULL, 0xa00000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(thunk && image);
    jump(thunk + 3072, (void *)original_generate);
    jump(thunk + 3136, (void *)original_station_generate);
    jump(thunk + 3200, (void *)original_station_loadout);
    jump(thunk + 3264, (void *)original_god_spawn);
    jump(thunk + 3392, (void *)original_god_spawn);
    DWORD old;
    assert(VirtualProtect(thunk, 4096, PAGE_EXECUTE_READ, &old) &&
           VirtualProtect(image, 0xa00000, PAGE_EXECUTE_READ, &old));
    assert(FlushInstructionCache(GetCurrentProcess(), thunk, 4096) &&
           FlushInstructionCache(GetCurrentProcess(), image, 0xa00000));
    unsigned baseline_caught = 0;
    __try {
        native_throw();
    } __except (exception_matches(GetExceptionInformation())) {
        baseline_caught = 1;
    }
    assert(baseline_caught);
    SetLastError(0x12345678);
    assert(creation_generate(1, 2, 3, 4, 5, 6, 7, 8, 9, 10) == 0xabcdef1234567890ULL);
    assert(GetLastError() == 0x55667788 && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = 0;
    throw_original = 1;
    int caught = 0;
    SetLastError(0x12345678);
    __try {
        creation_generate(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
    } __except (exception_matches(GetExceptionInformation())) {
        caught = 1;
    }
    assert(caught && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = throw_original = 0;
    SetLastError(0x12345678);
    assert(creation_station_generate(1, 2, 3, 4, 5, 6, 8, 7, 9, 10) == 0x123456789abcdef0ULL);
    assert(GetLastError() == 0x55667788 && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = 0;
    throw_original = 1;
    caught = 0;
    SetLastError(0x12345678);
    __try {
        creation_station_generate(1, 2, 3, 4, 5, 6, 8, 7, 9, 10);
    } __except (exception_matches(GetExceptionInformation())) {
        caught = 1;
    }
    assert(caught && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = throw_original = 0;
    SetLastError(0x12345678);
    assert(creation_station_loadout(1, 2, 3, 4, 7) == 0xfedcba9876543210ULL);
    assert(GetLastError() == 0x55667788 && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = 0;
    throw_original = 1;
    caught = 0;
    SetLastError(0x12345678);
    __try {
        creation_station_loadout(1, 2, 3, 4, 7);
    } __except (exception_matches(GetExceptionInformation())) {
        caught = 1;
    }
    assert(caught && begins == 1 && originals == 1 && ends == 1);
    /* GodProductionEntry::Spawn & GodStationEntry::Spawn: state = *(this + 0x170) + 8. */
    memset(test_god_entry, 0, sizeof(test_god_entry));
    *(uintptr_t *)(test_god_entry + 0x170) = 0x10000u;
    test_god_expected_a = (uintptr_t)test_god_entry;
    expected_state = 0x10008u;
    begins = originals = ends = throw_original = 0;
    SetLastError(0x12345678);
    assert(creation_god_prod_spawn(test_god_expected_a, 2, 3, 4, 5) == 0x554433221100ffeeULL);
    assert(GetLastError() == 0x55667788 && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = 0;
    throw_original = 1;
    caught = 0;
    SetLastError(0x12345678);
    __try {
        creation_god_prod_spawn(test_god_expected_a, 2, 3, 4, 5);
    } __except (exception_matches(GetExceptionInformation())) {
        caught = 1;
    }
    assert(caught && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = throw_original = 0;
    SetLastError(0x12345678);
    assert(creation_god_station_spawn(test_god_expected_a, 2, 3, 4, 5) == 0x554433221100ffeeULL);
    assert(GetLastError() == 0x55667788 && begins == 1 && originals == 1 && ends == 1);
    begins = originals = ends = 0;
    throw_original = 1;
    caught = 0;
    SetLastError(0x12345678);
    __try {
        creation_god_station_spawn(test_god_expected_a, 2, 3, 4, 5);
    } __except (exception_matches(GetExceptionInformation())) {
        caught = 1;
    }
    assert(caught && begins == 1 && originals == 1 && ends == 1);
    assert(VirtualFree(image, 0, MEM_RELEASE) && VirtualFree(thunk, 0, MEM_RELEASE));
    puts("ship generator forwards ten arguments, preserves last error and unwinds once PASS");
    return 0;
}
