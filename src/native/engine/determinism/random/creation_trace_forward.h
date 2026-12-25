/* Ship generation keeps the spawn RNG scope around exactly one call of X4's original.
 * The caller and the first four image frames above it identify the spawn site. */
#ifndef X4MP_RUST_CREATION_TRACE_FORWARD /* the C module; Rust: src/native/rust/engine */
#include "determinism/random/creation_trace_forward/c_shared.h"
typedef uintptr_t (*creation_generate_fn)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, unsigned char,
                                          uintptr_t, uintptr_t, unsigned, unsigned char, unsigned char);
typedef uintptr_t (*creation_station_generate_fn)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t,
                                                  uintptr_t, uintptr_t, uintptr_t, uintptr_t, unsigned);
typedef uintptr_t (*creation_station_loadout_fn)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t);
static void creation_spawn_open(uintptr_t state_ptr, uintptr_t caller, spawn_rng_scope *spawn) {
    DWORD spawn_error = GetLastError();
    spawn_rng_begin(state_ptr, spawn);
    SetLastError(spawn_error);
    /* The call site tells job, god and script spawns apart. */
    spawn->site = caller >= (uintptr_t)image && X4R(caller) < 0x6fa9000u ? X4R(caller) : 0;
    /* The first four image frames above the site: which of the job spawn's callers it was. */
    if (spawn->active) {
        void *frames[16];
        const USHORT n = unwind_capture(0, 16, frames, NULL);
        unsigned k = 0;
        int past = 0;
        for (USHORT f = 0; f < n && k < 4u; f++) {
            const uintptr_t addr = (uintptr_t)frames[f];
            if (addr < (uintptr_t)image || X4R(addr) >= 0x6fa9000u) {
                continue;
            }
            if (!past) {
                past = addr == caller;
                continue;
            }
            spawn->chain[k++] = (uint32_t)(X4R(addr));
        }
    }
}
static uintptr_t creation_generate_execute(creation_generate_fn original, uintptr_t caller, uintptr_t a,
                                           uintptr_t b, uintptr_t c, uintptr_t d, unsigned char e,
                                           uintptr_t f, uintptr_t g, unsigned h, unsigned char i,
                                           unsigned char j) {
    uintptr_t result = 0;
    /* native_gate_spawn_rng: g is the caller's explicit generator state. */
    spawn_rng_scope spawn;
    creation_spawn_open(g, caller, &spawn);
    __try {
        result = original(a, b, c, d, e, f, g, h, i, j);
    } __finally {
        DWORD spawn_error = GetLastError();
        spawn_rng_end(&spawn, !AbnormalTermination());
        SetLastError(spawn_error);
    }
    return result;
}
static uintptr_t creation_station_generate_execute(creation_station_generate_fn original, uintptr_t caller,
                                                   uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                                   uintptr_t e, uintptr_t f, uintptr_t g, uintptr_t h,
                                                   uintptr_t i, unsigned j) {
    uintptr_t result = 0;
    /* native_gate_spawn_rng: h (arg 8) is the caller's explicit generator state. */
    spawn_rng_scope spawn;
    creation_spawn_open(h, caller, &spawn);
    __try {
        result = original(a, b, c, d, e, f, g, h, i, j);
    } __finally {
        DWORD spawn_error = GetLastError();
        spawn_rng_end(&spawn, !AbnormalTermination());
        SetLastError(spawn_error);
    }
    return result;
}
static uintptr_t creation_station_loadout_execute(creation_station_loadout_fn original, uintptr_t caller,
                                                  uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,
                                                  uintptr_t e) {
    uintptr_t result = 0;
    /* native_gate_spawn_rng: e (arg 5) is the caller's explicit generator state. */
    spawn_rng_scope spawn;
    creation_spawn_open(e, caller, &spawn);
    __try {
        result = original(a, b, c, d, e);
    } __finally {
        DWORD spawn_error = GetLastError();
        spawn_rng_end(&spawn, !AbnormalTermination());
        SetLastError(spawn_error);
    }
    return result;
}
/* GodProductionEntry / GodStationEntry store their GodEngine* at +0x170; the explicit RNG state sits at
 * god + 8 (passed as arg 8 to StationGenerator::Generate, but not to the manager NPC created right after). */
static uintptr_t creation_god_state(uintptr_t entry) {
    if (!entry || entry > UINTPTR_MAX - 0x170u) {
        return 0;
    }
    uintptr_t god = 0;
    __try {
        memcpy(&god, (const void *)(entry + 0x170u), sizeof(god));
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        god = 0;
    }
    return god && god <= UINTPTR_MAX - 8u ? god + 8u : 0;
}
static uintptr_t creation_god_spawn_execute(creation_station_loadout_fn original, uintptr_t caller,
                                            uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e) {
    uintptr_t result = 0;
    spawn_rng_scope spawn;
    creation_spawn_open(creation_god_state(a), caller, &spawn);
    __try {
        result = original(a, b, c, d, e);
    } __finally {
        DWORD spawn_error = GetLastError();
        spawn_rng_end(&spawn, !AbnormalTermination());
        SetLastError(spawn_error);
    }
    return result;
}
static __attribute__((noinline)) uintptr_t creation_generate(uintptr_t a, uintptr_t b, uintptr_t c,
                                                             uintptr_t d, unsigned char e, uintptr_t f,
                                                             uintptr_t g, unsigned h, unsigned char i,
                                                             unsigned char j) {
    return creation_generate_execute((creation_generate_fn)(thunk + CREATION_THUNK_FIRST),
                                     (uintptr_t)__builtin_return_address(0), a, b, c, d, e, f, g, h, i, j);
}
static __attribute__((noinline)) uintptr_t creation_station_generate(uintptr_t a, uintptr_t b, uintptr_t c,
                                                                     uintptr_t d, uintptr_t e, uintptr_t f,
                                                                     uintptr_t g, uintptr_t h, uintptr_t i,
                                                                     unsigned j) {
    return creation_station_generate_execute((creation_station_generate_fn)(thunk + CREATION_THUNK_STATION),
                                             (uintptr_t)__builtin_return_address(0), a, b, c, d, e, f, g, h,
                                             i, j);
}
static __attribute__((noinline)) uintptr_t creation_station_loadout(uintptr_t a, uintptr_t b, uintptr_t c,
                                                                    uintptr_t d, uintptr_t e) {
    return creation_station_loadout_execute(
            (creation_station_loadout_fn)(thunk + CREATION_THUNK_STATION_LOADOUT),
            (uintptr_t)__builtin_return_address(0), a, b, c, d, e);
}
static __attribute__((noinline)) uintptr_t creation_god_prod_spawn(uintptr_t a, uintptr_t b, uintptr_t c,
                                                                   uintptr_t d, uintptr_t e) {
    return creation_god_spawn_execute((creation_station_loadout_fn)(thunk + CREATION_THUNK_GOD_PROD),
                                      (uintptr_t)__builtin_return_address(0), a, b, c, d, e);
}
static __attribute__((noinline)) uintptr_t creation_god_station_spawn(uintptr_t a, uintptr_t b, uintptr_t c,
                                                                      uintptr_t d, uintptr_t e) {
    return creation_god_spawn_execute((creation_station_loadout_fn)(thunk + CREATION_THUNK_GOD_STATION),
                                      (uintptr_t)__builtin_return_address(0), a, b, c, d, e);
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/random/creation_trace_forward/rust_check.h"
#endif
#else
#include "determinism/random/creation_trace_forward/rust.h"
#endif
