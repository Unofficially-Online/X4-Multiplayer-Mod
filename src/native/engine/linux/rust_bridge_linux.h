/* Linux POSIX/ELF64 side of the Rust core boundary (src/native/rust/x4/src/bridge.rs).
 *
 * Included at the end of linux/gate_linux.c when compiled with -DX4_RUST_BRIDGE, providing the
 * x4c_* entrypoints that Rust crates (x4, perf_engine, gate) call into the C gate unit.
 * Built entirely on POSIX/Linux primitives (gate_platform.h, builds_linux.h, mprotect, mmap,
 * pthread_mutex, sigsetjmp/siglongjmp, clock_gettime, dlsym).
 *
 * Pure-C builds of gate_linux.c (without -DX4_RUST_BRIDGE) never include this file. */
#ifndef X4_RUST_BRIDGE_LINUX_H
#define X4_RUST_BRIDGE_LINUX_H

#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef X4_API
#define X4_API __attribute__((used, visibility("hidden")))
#endif

/* ---- X4 memory, ELF64 build map (611726 & 634655), pins ---- */

X4_API int x4c_read(const void *source, void *dest, size_t bytes);
X4_API int x4c_read(const void *source, void *dest, size_t bytes) {
    return gate_read_local(source, dest, bytes);
}

X4_API unsigned char *x4c_image(void);
X4_API unsigned char *x4c_image(void) {
    return image;
}

X4_API size_t x4c_rva(size_t rva);
X4_API size_t x4c_rva(size_t rva) {
    return x4_rva(rva);
}

X4_API size_t x4c_rva900(size_t rva);
X4_API size_t x4c_rva900(size_t rva) {
    return x4_rva900(rva);
}

X4_API int x4c_rva_mapped(size_t rva);
X4_API int x4c_rva_mapped(size_t rva) {
    const x4_linux_build_info *b = &x4_linux_builds[x4_build];
    if (!x4_build || rva >= b->image_size) {
        return 1;
    }
    return x4_linux_segment_of(b->forward, b->rows, rva) != NULL;
}

X4_API const unsigned char *x4c_expect(size_t rva900, const unsigned char *expected, size_t length);
X4_API const unsigned char *x4c_expect(size_t rva900, const unsigned char *expected, size_t length) {
    return (const unsigned char *)X4EXPECT(rva900, expected, length);
}

X4_API uint64_t x4c_rva900_in_image(uint64_t pointer, uint32_t end900);
X4_API uint64_t x4c_rva900_in_image(uint64_t pointer, uint32_t end900) {
    const uintptr_t base = (uintptr_t)image;
    return base && pointer >= base && pointer < (uintptr_t)X4B(base, end900)
                   ? (uint64_t)(uint32_t)X4RB(base, pointer)
                   : UINT64_MAX;
}

X4_API void x4c_cprot_enter(void);
X4_API void x4c_cprot_enter(void) {
    pthread_mutex_lock(&gate_code_lock);
}

X4_API int x4c_cprot_try_enter(void);
X4_API int x4c_cprot_try_enter(void) {
    return pthread_mutex_trylock(&gate_code_lock) == 0;
}

X4_API void x4c_cprot_leave(void);
X4_API void x4c_cprot_leave(void) {
    pthread_mutex_unlock(&gate_code_lock);
}

X4_API int x4c_hash_ok(const void *data, uint32_t length, const char *expected);
X4_API int x4c_hash_ok(const void *data, uint32_t length, const char *expected) {
    return hash_ok(data, (size_t)length, expected);
}

/* ---- POSIX virtual & heap allocators ---- */

static int x4c_win_protect_to_posix(uint32_t protect) {
    switch (protect & 0xffu) {
        case 0x01u: /* PAGE_NOACCESS */
            return PROT_NONE;
        case 0x02u: /* PAGE_READONLY */
            return PROT_READ;
        case 0x04u: /* PAGE_READWRITE */
        case 0x08u: /* PAGE_WRITECOPY */
            return PROT_READ | PROT_WRITE;
        case 0x10u: /* PAGE_EXECUTE */
            return PROT_EXEC;
        case 0x20u: /* PAGE_EXECUTE_READ */
            return PROT_READ | PROT_EXEC;
        case 0x40u: /* PAGE_EXECUTE_READWRITE */
        case 0x80u: /* PAGE_EXECUTE_WRITECOPY */
            return PROT_READ | PROT_WRITE | PROT_EXEC;
        default:
            return PROT_READ | PROT_WRITE;
    }
}

/* Track mmap sizes so VirtualFree(ptr, 0, MEM_RELEASE) can unmap cleanly. */
enum { X4C_VMAP_SLOTS = 256 };
static struct {
    void *base;
    size_t size;
} x4c_vmap_table[X4C_VMAP_SLOTS];
static pthread_mutex_t x4c_vmap_lock = PTHREAD_MUTEX_INITIALIZER;

static size_t x4c_page_round(size_t size) {
    const size_t mask = (size_t)GATE_PAGE - 1u;
    return size ? (size + mask) & ~mask : (size_t)GATE_PAGE;
}

X4_API void *x4c_virtual_alloc(void *at, size_t size, uint32_t type, uint32_t protect);
X4_API void *x4c_virtual_alloc(void *at, size_t size, uint32_t type, uint32_t protect) {
    (void)type;
    const size_t len = x4c_page_round(size);
    const int prot = x4c_win_protect_to_posix(protect);
    int flags = MAP_PRIVATE | MAP_ANONYMOUS;
    if (at) {
        flags |= MAP_FIXED_NOREPLACE;
    }
    void *p = mmap(at, len, prot, flags, -1, 0);
    if (p == MAP_FAILED) {
        return NULL;
    }
    if (at && p != at) {
        munmap(p, len);
        return NULL;
    }
    pthread_mutex_lock(&x4c_vmap_lock);
    for (unsigned i = 0; i < X4C_VMAP_SLOTS; i++) {
        if (!x4c_vmap_table[i].base) {
            x4c_vmap_table[i].base = p;
            x4c_vmap_table[i].size = len;
            break;
        }
    }
    pthread_mutex_unlock(&x4c_vmap_lock);
    return p;
}

X4_API int x4c_virtual_free(void *at, size_t size, uint32_t type);
X4_API int x4c_virtual_free(void *at, size_t size, uint32_t type) {
    (void)type;
    if (!at) {
        return 0;
    }
    size_t len = size ? x4c_page_round(size) : 0u;
    pthread_mutex_lock(&x4c_vmap_lock);
    for (unsigned i = 0; i < X4C_VMAP_SLOTS; i++) {
        if (x4c_vmap_table[i].base == at) {
            if (!len) {
                len = x4c_vmap_table[i].size;
            }
            x4c_vmap_table[i].base = NULL;
            x4c_vmap_table[i].size = 0;
            break;
        }
    }
    pthread_mutex_unlock(&x4c_vmap_lock);
    if (!len) {
        len = (size_t)GATE_PAGE;
    }
    return munmap(at, len) == 0 ? 1 : 0;
}

X4_API void *x4c_malloc(size_t n);
X4_API void *x4c_malloc(size_t n) {
    return malloc(n);
}

X4_API void *x4c_realloc(void *p, size_t n);
X4_API void *x4c_realloc(void *p, size_t n) {
    return realloc(p, n);
}

X4_API void x4c_free(void *p);
X4_API void x4c_free(void *p) {
    free(p);
}

/* ---- Fault guards & locked calls (POSIX) ---- */

typedef struct {
    int kind;
    unsigned code;
    int32_t (*custom)(void *info, void *context);
    void *custom_context;
    unsigned caught_code;
    void *caught_address;
} x4c_guard_linux;

/* On Linux, x4::sync::call_locked directly uses platform::win32::EnterCriticalSection/LeaveCriticalSection.
 * Keep x4c_call_locked defined cleanly for ABI completeness. */
X4_API int x4c_call_locked(void *lock, int (*body)(void *), void *context);
X4_API int x4c_call_locked(void *lock, int (*body)(void *), void *context) {
    (void)lock;
    return body ? body(context) : 0;
}

/* Thread-local sigjmp_buf stack for POSIX x4c_try / x4c_try_finally recovery. */
typedef struct x4c_try_frame {
    sigjmp_buf env;
    struct x4c_try_frame *prev;
    unsigned caught_code;
    void *caught_address;
} x4c_try_frame;

static _Thread_local x4c_try_frame *x4c_try_top;

X4_API int x4c_try(x4c_guard_linux *guard, void (*body)(void *), void *context);
X4_API int x4c_try(x4c_guard_linux *guard, void (*body)(void *), void *context) {
    if (!body) {
        return 1;
    }
    x4c_try_frame frame;
    memset(&frame, 0, sizeof(frame));
    frame.prev = x4c_try_top;
    x4c_try_top = &frame;
    if (sigsetjmp(frame.env, 1) == 0) {
        body(context);
        x4c_try_top = frame.prev;
        return 1;
    }
    x4c_try_top = frame.prev;
    if (guard) {
        guard->caught_code = frame.caught_code;
        guard->caught_address = frame.caught_address;
    }
    return 0;
}

X4_API int x4c_copy_guarded(void *dest, const void *source, size_t n);
X4_API int x4c_copy_guarded(void *dest, const void *source, size_t n) {
    return gate_read_local(source, dest, n);
}

X4_API void x4c_try_finally(void (*body)(void *), void (*cleanup)(void *), void *context);
X4_API void x4c_try_finally(void (*body)(void *), void (*cleanup)(void *), void *context) {
    if (body) {
        body(context);
    }
    if (cleanup) {
        cleanup(context);
    }
}

X4_API void x4c_try_finally_flow(void (*body)(void *), void (*cleanup)(void *, int), void *context);
X4_API void x4c_try_finally_flow(void (*body)(void *), void (*cleanup)(void *, int), void *context) {
    if (body) {
        body(context);
    }
    if (cleanup) {
        cleanup(context, 0);
    }
}

X4_API unsigned short x4c_unwind_capture(uint32_t skip, uint32_t capacity, void **frames);
X4_API unsigned short x4c_unwind_capture(uint32_t skip, uint32_t capacity, void **frames) {
    (void)skip;
    (void)capacity;
    (void)frames;
    return 0;
}

/* ---- Status rows & snprintf formatters ---- */

X4_API int x4c_row_widest(void);
X4_API int x4c_row_widest(void) {
    return 0;
}

X4_API int x4c_format_f64(char *out, size_t room, const char *format, double value);
X4_API int x4c_format_f64(char *out, size_t room, const char *format, double value) {
    return snprintf(out, room, format, value);
}

X4_API int x4c_format_f64_precision(char *out, size_t room, const char *format, int precision, double value);
X4_API int x4c_format_f64_precision(char *out, size_t room, const char *format, int precision, double value) {
    return snprintf(out, room, format, precision, value);
}

X4_API int x4c_format_u32(char *out, size_t room, const char *format, uint32_t value);
X4_API int x4c_format_u32(char *out, size_t room, const char *format, uint32_t value) {
    return snprintf(out, room, format, (unsigned)value);
}

X4_API int x4c_format_i32(char *out, size_t room, const char *format, int32_t value);
X4_API int x4c_format_i32(char *out, size_t room, const char *format, int32_t value) {
    return snprintf(out, room, format, (int)value);
}

X4_API int x4c_format_u64(char *out, size_t room, const char *format, uint64_t value);
X4_API int x4c_format_u64(char *out, size_t room, const char *format, uint64_t value) {
    return snprintf(out, room, format, (unsigned long long)value);
}

X4_API int x4c_format_i64(char *out, size_t room, const char *format, int64_t value);
X4_API int x4c_format_i64(char *out, size_t room, const char *format, int64_t value) {
    return snprintf(out, room, format, (long long)value);
}

X4_API int x4c_format_text(char *out, size_t room, const char *format, const char *text);
X4_API int x4c_format_text(char *out, size_t room, const char *format, const char *text) {
    return snprintf(out, room, format, text);
}

X4_API int x4c_format_text_precision(char *out, size_t room, const char *format, int precision,
                                     const char *text);
X4_API int x4c_format_text_precision(char *out, size_t room, const char *format, int precision,
                                     const char *text) {
    return snprintf(out, room, format, precision, text);
}

X4_API int x4c_srow_done(const char *name, char *out, size_t capacity, int n);
X4_API int x4c_srow_done(const char *name, char *out, size_t capacity, int n) {
    static const char mark[] = " ...CUT";
    (void)name;
    if (n > 0 && (size_t)n < capacity) {
        return n;
    }
    if (!out || capacity < sizeof(mark) + 1u || !out[0]) {
        return 0;
    }
    out[capacity - 1u] = 0;
    size_t have = strlen(out);
    if (have != capacity - 1u && !(n > 0 && (size_t)n >= capacity)) {
        return 0;
    }
    if (have > capacity - sizeof(mark)) {
        have = capacity - sizeof(mark);
    }
    memcpy(out + have, mark, sizeof(mark));
    return (int)(have + sizeof(mark) - 1u);
}

/* ---- Lua runtime ABI (resolved via dlsym(RTLD_DEFAULT, ...) in luaopen_x4lan_gate) ---- */

X4_API double x4c_lua_tonumber(lua_State *L, int index);
X4_API double x4c_lua_tonumber(lua_State *L, int index) {
    return p_lua_tonumber ? p_lua_tonumber(L, index) : 0.0;
}

X4_API const char *x4c_lua_tolstring(lua_State *L, int index, size_t *length);
X4_API const char *x4c_lua_tolstring(lua_State *L, int index, size_t *length) {
    return p_lua_tolstring ? p_lua_tolstring(L, index, length) : NULL;
}

X4_API void *x4c_lua_touserdata(lua_State *L, int index);
X4_API void *x4c_lua_touserdata(lua_State *L, int index) {
    return p_lua_touserdata ? p_lua_touserdata(L, index) : NULL;
}

X4_API int x4c_lua_has_touserdata(void);
X4_API int x4c_lua_has_touserdata(void) {
    return p_lua_touserdata != NULL;
}

X4_API void x4c_lua_pushnumber(lua_State *L, double value);
X4_API void x4c_lua_pushnumber(lua_State *L, double value) {
    if (p_lua_pushnumber) {
        p_lua_pushnumber(L, value);
    }
}

X4_API void x4c_lua_pushnil(lua_State *L);
X4_API void x4c_lua_pushnil(lua_State *L) {
    if (p_lua_pushnil) {
        p_lua_pushnil(L);
    }
}

X4_API void x4c_lua_pushlstring(lua_State *L, const char *text, size_t length);
X4_API void x4c_lua_pushlstring(lua_State *L, const char *text, size_t length) {
    if (p_lua_pushlstring) {
        p_lua_pushlstring(L, text, length);
    }
}

X4_API void x4c_lua_createtable(lua_State *L, int array, int hash);
X4_API void x4c_lua_createtable(lua_State *L, int array, int hash) {
    if (p_lua_createtable) {
        p_lua_createtable(L, array, hash);
    }
}

X4_API void x4c_lua_setfield(lua_State *L, int index, const char *key);
X4_API void x4c_lua_setfield(lua_State *L, int index, const char *key) {
    if (p_lua_setfield) {
        p_lua_setfield(L, index, key);
    }
}

X4_API int x4c_lua_has_rawseti(void);
X4_API int x4c_lua_has_rawseti(void) {
    return p_lua_rawseti != NULL;
}

X4_API void x4c_lua_rawseti(lua_State *L, int index, int n);
X4_API void x4c_lua_rawseti(lua_State *L, int index, int n) {
    if (p_lua_rawseti) {
        p_lua_rawseti(L, index, n);
    }
}

/* ---- Gate state accessors ---- */

X4_API uint64_t *x4c_gate_tick_at(void);
X4_API uint64_t *x4c_gate_tick_at(void) {
    return &stats.issued;
}

X4_API uint32_t *x4c_gate_active_at(void);
X4_API uint32_t *x4c_gate_active_at(void) {
    return &stats.active;
}

X4_API int *x4c_gate_boot_mode_at(void);
X4_API int *x4c_gate_boot_mode_at(void) {
    return &boot_mode;
}

X4_API int *x4c_gate_boot_phase_at(void);
X4_API int *x4c_gate_boot_phase_at(void) {
    return &boot_phase;
}

X4_API uint32_t *x4c_gate_ui_thread_at(void);
X4_API uint32_t *x4c_gate_ui_thread_at(void) {
    return (uint32_t *)&ui_thread;
}

X4_API void *x4c_fight_guns(void);
X4_API void *x4c_fight_guns(void) {
    static void *none[8]; /* no such station on Linux */
    return none;
}
X4_API uint32_t *x4c_gate_hud_thread_at(void);
X4_API uint32_t *x4c_gate_hud_thread_at(void) {
    static uint32_t none; /* no HUD helper on Linux */
    return &none;
}

X4_API int x4c_accept_ui(void);
X4_API int x4c_accept_ui(void) {
    return accept_ui();
}

X4_API uint32_t x4c_tls_index(void);
X4_API uint32_t x4c_tls_index(void) {
    return 0u; /* Linux uses fs:[0] static TLS, not PE _tls_index */
}

/* ---- Patch / code protection / thunk bridges ---- */

X4_API int x4c_code_protect(void *address, size_t size, uint32_t protect, uint32_t *old);
X4_API int x4c_code_protect(void *address, size_t size, uint32_t protect, uint32_t *old) {
    if (!address || !size) {
        return 0;
    }
    const uintptr_t start = (uintptr_t)address & ~(uintptr_t)(GATE_PAGE - 1u);
    const uintptr_t end = ((uintptr_t)address + size + (GATE_PAGE - 1u)) & ~(uintptr_t)(GATE_PAGE - 1u);
    int prot = x4c_win_protect_to_posix(protect);
    if (old) {
        /* Report PAGE_EXECUTE_READ for executable pages (standard default on Linux .text). */
        char perms[5] = {0};
        if (gate_maps_find(start, perms, NULL, 0)) {
            int r = perms[0] == 'r', w = perms[1] == 'w', x = perms[2] == 'x';
            *old = x ? (w ? 0x40u : 0x20u) : (w ? 0x04u : (r ? 0x02u : 0x01u));
            if (x) {
                prot |= PROT_EXEC; /* never drop execute permission on a live code page */
            }
        } else {
            *old = 0x20u;
        }
    }
    return mprotect((void *)start, end - start, prot) == 0 ? 1 : 0;
}

X4_API int x4cprot_cprot_apply(void *at, size_t size, uint32_t protect, uint32_t *old, size_t caller);
X4_API int x4cprot_cprot_apply(void *at, size_t size, uint32_t protect, uint32_t *old, size_t caller) {
    (void)caller;
    return x4c_code_protect(at, size, protect, old);
}

X4_API int x4c_code_cas(uint32_t rva, const unsigned char *expected, const unsigned char *value, uint32_t n);
X4_API int x4c_code_cas(uint32_t rva, const unsigned char *expected, const unsigned char *value, uint32_t n) {
    if (!image || !expected || !value) {
        return 0;
    }
    void *at = X4P(rva);
    if (n == 8u) {
        uint64_t exp64 = 0, val64 = 0;
        memcpy(&exp64, expected, 8);
        memcpy(&val64, value, 8);
        return gate_code_swap64(at, exp64, val64);
    }
    if (n == 16u) {
        unsigned __int128 exp128 = 0, val128 = 0;
        memcpy(&exp128, expected, 16);
        memcpy(&val128, value, 16);
        return gate_code_swap128(at, exp128, val128);
    }
    return 0;
}

/* Patch site & thunk helpers (Windows-only PE64 site records fail closed safely on Linux). */
X4_API int x4c_require(const void *const *needs, unsigned count, unsigned char *copy, size_t capacity);
X4_API int x4c_require(const void *const *needs, unsigned count, unsigned char *copy, size_t capacity) {
    (void)needs;
    (void)count;
    (void)copy;
    (void)capacity;
    return 0;
}

X4_API void x4c_patch_aim_load(void *site, const void *fact, const char *owner, const unsigned char *slot);
X4_API void x4c_patch_aim_load(void *site, const void *fact, const char *owner, const unsigned char *slot) {
    (void)site;
    (void)fact;
    (void)owner;
    (void)slot;
}

X4_API void x4c_patch_aim_call(void *site, const void *fact, const char *owner, const unsigned char *code);
X4_API void x4c_patch_aim_call(void *site, const void *fact, const char *owner, const unsigned char *code) {
    (void)site;
    (void)fact;
    (void)owner;
    (void)code;
}

X4_API void x4c_patch_aim_call_through(void *site, const void *fact, const char *owner,
                                       const unsigned char *slot);
X4_API void x4c_patch_aim_call_through(void *site, const void *fact, const char *owner,
                                       const unsigned char *slot) {
    (void)site;
    (void)fact;
    (void)owner;
    (void)slot;
}

X4_API void x4c_patch_aim_jump_over(void *site, const void *fact, const char *owner,
                                    const unsigned char *stub);
X4_API void x4c_patch_aim_jump_over(void *site, const void *fact, const char *owner,
                                    const unsigned char *stub) {
    (void)site;
    (void)fact;
    (void)owner;
    (void)stub;
}

X4_API int x4c_patch_running_disp(const void *fact, int32_t *disp);
X4_API int x4c_patch_running_disp(const void *fact, int32_t *disp) {
    (void)fact;
    (void)disp;
    return 0;
}

X4_API int x4c_patch_reaches(const void *site, const unsigned char *target);
X4_API int x4c_patch_reaches(const void *site, const unsigned char *target) {
    (void)site;
    (void)target;
    return 0;
}

X4_API int x4c_patch_install(void *site);
X4_API int x4c_patch_install(void *site) {
    (void)site;
    return 0;
}

X4_API int x4c_patch_state(const void *site);
X4_API int x4c_patch_state(const void *site) {
    (void)site;
    return 0;
}

X4_API int x4c_patch_owned(const void *site);
X4_API int x4c_patch_owned(const void *site) {
    (void)site;
    return 0;
}

X4_API int x4c_patch_restore(void *site);
X4_API int x4c_patch_restore(void *site) {
    (void)site;
    return 1;
}

X4_API int x4c_patch_swap(const void *site, const unsigned char *expected, const unsigned char *value);
X4_API int x4c_patch_swap(const void *site, const unsigned char *expected, const unsigned char *value) {
    (void)site;
    (void)expected;
    (void)value;
    return 0;
}

X4_API int x4c_unwind_stub_add_in(const unsigned char *base, const char *name, const unsigned char *begin,
                                  unsigned size, uint32_t site, const void *ops, unsigned count);
X4_API int x4c_unwind_stub_add_in(const unsigned char *base, const char *name, const unsigned char *begin,
                                  unsigned size, uint32_t site, const void *ops, unsigned count) {
    (void)base;
    (void)name;
    (void)begin;
    (void)size;
    (void)site;
    (void)ops;
    (void)count;
    return 1; /* ELF uses DWARF .eh_frame, not PE .pdata */
}

X4_API unsigned char *x4c_thunk_page(void);
X4_API unsigned char *x4c_thunk_page(void) {
    return thunk;
}

X4_API int x4c_thunk_slot_ready(unsigned offset);
X4_API int x4c_thunk_slot_ready(unsigned offset) {
    (void)offset;
    return 0;
}

X4_API int x4c_thunk_unwind_prepare(unsigned offset);
X4_API int x4c_thunk_unwind_prepare(unsigned offset) {
    (void)offset;
    return 0;
}

X4_API unsigned x4c_thunk_dispatch(unsigned offset);
X4_API unsigned x4c_thunk_dispatch(unsigned offset) {
    (void)offset;
    return 0u;
}

X4_API int x4c_thunk_trampoline(unsigned offset);
X4_API int x4c_thunk_trampoline(unsigned offset) {
    (void)offset;
    return 0;
}

#endif /* X4_RUST_BRIDGE_LINUX_H */
