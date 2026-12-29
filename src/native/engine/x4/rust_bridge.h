/* The C side of the Rust boundary (docs/NATIVE-RUST.md): thin external wrappers around the gate's one
 * implementation of each policy the Rust core needs. Included at the end of core/gate.c, only with
 * -DX4_RUST_BRIDGE, so the C-only DLL is unchanged. Rust declares these in src/native/rust/x4/src/bridge.rs;
 * keep both lists in step. */
#ifndef X4_RUST_BRIDGE_H
#define X4_RUST_BRIDGE_H

#ifndef X4_API
#define X4_API __attribute__((used))
#endif

/* ---- X4 memory, the build map, pins ---- */

X4_API int x4c_read(const void *source, void *dest, size_t bytes);
X4_API int x4c_read(const void *source, void *dest, size_t bytes) {
    return read_local(source, dest, bytes);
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

/* Whether the running build's table maps a 9.00 RVA (x4::image::mapped): x4_rva answers an unmapped RVA with
 * itself. 9.00, the PE headers and past the image map to themselves; no counter moves. */
X4_API int x4c_rva_mapped(size_t rva);
X4_API int x4c_rva_mapped(size_t rva) {
    const x4_build_info *b = &x4_builds[x4_build];
    if (!x4_build || rva < 0x1000u || rva >= x4_builds[0].image_size) {
        return 1;
    }
    unsigned lo = 0, hi = b->rows;
    while (lo < hi) {
        const unsigned mid = (lo + hi) / 2;
        if (b->forward[mid].end <= rva) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo < b->rows && b->forward[lo].start <= rva;
}

/* image && image <= pointer < X4B(image, end900) ? (uint32_t)X4RB(image, pointer) : UINT64_MAX, in one call
 * (x4::image::rva900_in: a hot path's vtable RVA, as event_rng_rva computes it inline). */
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

/* The page-protection lock (x4/code_protect.h) around the Rust thread freezer (patch::freeze), taken as
   pmath_freeze takes it. */
X4_API void x4c_cprot_enter(void);
X4_API void x4c_cprot_enter(void) {
    cprot_enter();
}
/* The lock for a look at one thread, if it is free now (x4::thread::HaltLock). */
X4_API int x4c_cprot_try_enter(void);
X4_API int x4c_cprot_try_enter(void) {
    return cprot_try_enter();
}
X4_API void x4c_cprot_leave(void);
X4_API void x4c_cprot_leave(void) {
    cprot_leave();
}

X4_API int x4c_hash_ok(const void *data, uint32_t length, const char *expected);
X4_API int x4c_hash_ok(const void *data, uint32_t length, const char *expected) {
    return hash_ok(data, (ULONG)length, expected);
}

/* ---- The Rust core's allocations, counted as every C module's (mem_count's wrappers, memory_status) ---- */

X4_API void *x4c_virtual_alloc(void *at, size_t size, unsigned long type, unsigned long protect);
X4_API void *x4c_virtual_alloc(void *at, size_t size, unsigned long type, unsigned long protect) {
    return memc_virtual_alloc(at, size, type, protect);
}

X4_API int x4c_virtual_free(void *at, size_t size, unsigned long type);
X4_API int x4c_virtual_free(void *at, size_t size, unsigned long type) {
    return memc_virtual_free(at, size, type);
}

X4_API void *x4c_malloc(size_t n);
X4_API void *x4c_malloc(size_t n) {
    return memc_malloc(n);
}

X4_API void *x4c_realloc(void *p, size_t n);
X4_API void *x4c_realloc(void *p, size_t n) {
    return memc_realloc(p, n);
}

X4_API void x4c_free(void *p);
X4_API void x4c_free(void *p) {
    memc_free(p);
}

/* ---- SEH the Rust side cannot write: a lock left on every exit, an unwind included ---- */

X4_API int x4c_call_locked(CRITICAL_SECTION *lock, int (*body)(void *), void *context);
X4_API int x4c_call_locked(CRITICAL_SECTION *lock, int (*body)(void *), void *context) {
    int result = 0;
    EnterCriticalSection(lock);
    __try {
        result = body(context);
    } __finally {
        LeaveCriticalSection(lock);
    }
    return result;
}

/* ---- Fault guards the Rust side cannot write: a C __try around a Rust body (x4::guard) ---- */

/* Which exceptions a guard takes, and what it saw. kind: 0 access violation, 1 access violation or guard
 * page, 2 any, 3 one code, 4 the Rust filter `custom` (EXCEPTION_EXECUTE_HANDLER or
 * EXCEPTION_CONTINUE_SEARCH). */
typedef struct {
    int kind;
    unsigned code;
    LONG (*custom)(EXCEPTION_POINTERS *info, void *context);
    void *custom_context;
    unsigned caught_code;
    void *caught_address;
} x4c_guard;
static LONG x4c_guard_filter(EXCEPTION_POINTERS *info, x4c_guard *guard) {
    const DWORD code = info->ExceptionRecord->ExceptionCode;
    LONG verdict;
    switch (guard->kind) {
        case 0:
            verdict = code == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                         : EXCEPTION_CONTINUE_SEARCH;
            break;
        case 1:
            verdict = code == EXCEPTION_ACCESS_VIOLATION || code == EXCEPTION_GUARD_PAGE
                              ? EXCEPTION_EXECUTE_HANDLER
                              : EXCEPTION_CONTINUE_SEARCH;
            break;
        case 2:
            verdict = EXCEPTION_EXECUTE_HANDLER;
            break;
        case 3:
            verdict = code == guard->code ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH;
            break;
        default:
            verdict = guard->custom ? guard->custom(info, guard->custom_context) : EXCEPTION_CONTINUE_SEARCH;
            break;
    }
    if (verdict == EXCEPTION_EXECUTE_HANDLER) {
        guard->caught_code = code;
        guard->caught_address = info->ExceptionRecord->ExceptionAddress;
    }
    return verdict;
}

/* body(context) inside __try; 1 when it returned, 0 when the guard's filter took an exception out of it. */
X4_API int x4c_try(x4c_guard *guard, void (*body)(void *), void *context);
X4_API int x4c_try(x4c_guard *guard, void (*body)(void *), void *context) {
    __try {
        body(context);
    } __except (x4c_guard_filter(GetExceptionInformation(), guard)) {
        return 0;
    }
    return 1;
}

/* C's `__try { copy(dest, source, n); } __except (access violation)` in one call, no body callback: the
 * plain guarded copy of the hot paths (x4::guard::catch_copy), through sample_read's opaque copy (a direct
 * memcpy is a builtin clang assumes cannot fault, so its __try would not cover it). 1 copied, 0 when an
 * access violation took it. */
X4_API int x4c_copy_guarded(void *dest, const void *source, size_t n);
X4_API int x4c_copy_guarded(void *dest, const void *source, size_t n) {
    __try {
        sample_copy_fn(dest, source, n); /* opaque: the compiler takes memcpy for a call that cannot fault */
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return 0;
    }
    return 1;
}

/* body(context) inside __try; cleanup(context) in __finally: also when an exception unwinds through. */
X4_API void x4c_try_finally(void (*body)(void *), void (*cleanup)(void *), void *context);
X4_API void x4c_try_finally(void (*body)(void *), void (*cleanup)(void *), void *context) {
    __try {
        body(context);
    } __finally {
        cleanup(context);
    }
}

/* body(context) inside __try; cleanup(context, AbnormalTermination()) in __finally. */
X4_API void x4c_try_finally_flow(void (*body)(void *), void (*cleanup)(void *, int), void *context);
X4_API void x4c_try_finally_flow(void (*body)(void *), void (*cleanup)(void *, int), void *context) {
    __try {
        body(context);
    } __finally {
        cleanup(context, AbnormalTermination() ? 1 : 0);
    }
}

/* ---- The gate's stack walk (through its stub pages), skip counted from the Rust caller ---- */

X4_API __attribute__((noinline)) unsigned short x4c_unwind_capture(uint32_t skip, uint32_t capacity,
                                                                   void **frames);
X4_API __attribute__((noinline)) unsigned short x4c_unwind_capture(uint32_t skip, uint32_t capacity,
                                                                   void **frames) {
    volatile USHORT got = unwind_capture(skip + 1u, capacity, frames, NULL); /* +1: this wrapper's frame */
    return got;
}

/* ---- Status rows: the test program's widest mode (test_wide_snprintf.h) ---- */

X4_API int x4c_row_widest(void);
X4_API int x4c_row_widest(void) {
#ifdef TEST_WIDE_SNPRINTF_H
    return test_wide;
#else
    return 0;
#endif
}

/* ---- Status rows: one value through this unit's snprintf (the test program's: the widest-value one) ---- */

X4_API int x4c_format_f64(char *out, size_t room, const char *format, double value);
X4_API int x4c_format_f64(char *out, size_t room, const char *format, double value) {
    return snprintf(out, room, format, value);
}

X4_API int x4c_format_f64_precision(char *out, size_t room, const char *format, int precision, double value);
X4_API int x4c_format_f64_precision(char *out, size_t room, const char *format, int precision, double value) {
    return snprintf(out, room, format, precision, value);
}

X4_API int x4c_format_u32(char *out, size_t room, const char *format, unsigned value);
X4_API int x4c_format_u32(char *out, size_t room, const char *format, unsigned value) {
    return snprintf(out, room, format, value);
}

X4_API int x4c_format_i32(char *out, size_t room, const char *format, int value);
X4_API int x4c_format_i32(char *out, size_t room, const char *format, int value) {
    return snprintf(out, room, format, value);
}

X4_API int x4c_format_u64(char *out, size_t room, const char *format, unsigned long long value);
X4_API int x4c_format_u64(char *out, size_t room, const char *format, unsigned long long value) {
    return snprintf(out, room, format, value);
}

X4_API int x4c_format_i64(char *out, size_t room, const char *format, long long value);
X4_API int x4c_format_i64(char *out, size_t room, const char *format, long long value) {
    return snprintf(out, room, format, value);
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

/* A Lua status method's answer: a row that fits, or a cut one marked and counted
 * (diagnostics/status_row.h). */
X4_API int x4c_srow_done(const char *name, char *out, size_t capacity, int n);
X4_API int x4c_srow_done(const char *name, char *out, size_t capacity, int n) {
    return srow_done(name, out, capacity, n);
}

/* ---- X4's Lua runtime: the functions luaopen_x4lan_gate resolved (core/gate_lua_abi.h) ---- */

X4_API double x4c_lua_tonumber(lua_State *L, int index);
X4_API double x4c_lua_tonumber(lua_State *L, int index) {
    return p_lua_tonumber(L, index);
}

X4_API const char *x4c_lua_tolstring(lua_State *L, int index, size_t *length);
X4_API const char *x4c_lua_tolstring(lua_State *L, int index, size_t *length) {
    return p_lua_tolstring(L, index, length);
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
    p_lua_pushnumber(L, value);
}

X4_API void x4c_lua_pushnil(lua_State *L);
X4_API void x4c_lua_pushnil(lua_State *L) {
    p_lua_pushnil(L);
}

X4_API void x4c_lua_pushlstring(lua_State *L, const char *text, size_t length);
X4_API void x4c_lua_pushlstring(lua_State *L, const char *text, size_t length) {
    p_lua_pushlstring(L, text, length);
}

X4_API void x4c_lua_createtable(lua_State *L, int array, int hash);
X4_API void x4c_lua_createtable(lua_State *L, int array, int hash) {
    p_lua_createtable(L, array, hash);
}

X4_API void x4c_lua_setfield(lua_State *L, int index, const char *key);
X4_API void x4c_lua_setfield(lua_State *L, int index, const char *key) {
    p_lua_setfield(L, index, key);
}

X4_API int x4c_lua_has_rawseti(void);
X4_API int x4c_lua_has_rawseti(void) {
    return p_lua_rawseti != NULL;
}

X4_API void x4c_lua_rawseti(lua_State *L, int index, int n);
X4_API void x4c_lua_rawseti(lua_State *L, int index, int n) {
    p_lua_rawseti(L, index, n);
}

/* ---- Pins: a module's needs list (x4/function.h) ---- */

X4_API int x4c_require(const x4_function *const *needs, unsigned count, unsigned char *copy, size_t capacity);
X4_API int x4c_require(const x4_function *const *needs, unsigned count, unsigned char *copy,
                       size_t capacity) {
    return x4_require(needs, count, copy, capacity);
}

/* ---- The gate's state ---- */

/* The gate's own variables by address: Rust (x4::bridge, x4::c::CVar) asks each once and reads in place. */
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
    return (uint32_t *)&ui_thread_move;
}

/* The HUD helper's ID while X4's UI move runs on it, 0 without such a job (core/gate/hud_thread.h). */
/* The hooks' side of X4MP_FIGHT_GUNS (core/gate/fight_guns.h). */
X4_API void *x4c_fight_guns(void);
X4_API void *x4c_fight_guns(void) {
#ifndef X4MP_RUST_HIT_NATIVE
    fight_guns.claims = hitn_claims;
#endif
    return &fight_guns;
}

X4_API uint32_t *x4c_gate_hud_thread_at(void);
X4_API uint32_t *x4c_gate_hud_thread_at(void) {
    return (uint32_t *)&hud_thread;
}

X4_API int x4c_accept_ui(void);
X4_API int x4c_accept_ui(void) {
    return accept_ui();
}

/* The gate's static TLS (its _Thread_local variables): the module's TLS index and this thread's block. A
 * c_vars entry marked #[thread] gives Rust its variable's offset in the block (x4::c::CThreadVar). */
extern unsigned long _tls_index;
X4_API uint32_t x4c_tls_index(void);
X4_API uint32_t x4c_tls_index(void) {
    return (uint32_t)_tls_index;
}

X4_API unsigned char *x4c_tls_block(void);
X4_API unsigned char *x4c_tls_block(void) {
    /* TEB + 0x58: ThreadLocalStoragePointer */
    return (*(unsigned char ***)((unsigned char *)NtCurrentTeb() + 0x58))[_tls_index];
}

/* The hot-path self-test's variables (x4/tests/test_x4_rust.c): what module c_vars entries reach in place. */
static uint64_t x4c_test_word;
static _Thread_local uint64_t x4c_test_thread_word;
X4_API uint64_t *x4_test_hot_c_test_word_at(void);
X4_API uint64_t *x4_test_hot_c_test_word_at(void) {
    return &x4c_test_word;
}

X4_API size_t x4_test_hot_c_test_thread_word_at(void);
X4_API size_t x4_test_hot_c_test_thread_word_at(void) {
    return (size_t)((unsigned char *)&x4c_test_thread_word - x4c_tls_block());
}

/* A module-owned per-thread record array (c_vars #[thread_own]): more than a TLS slot's 8 bytes. */
typedef struct {
    uint64_t object;
    uint32_t company, seq;
} x4c_test_record;
static _Thread_local x4c_test_record x4c_test_records[19];
X4_API size_t x4_test_hot_c_test_records_at(void);
X4_API size_t x4_test_hot_c_test_records_at(void) {
    return (size_t)((unsigned char *)&x4c_test_records - x4c_tls_block());
}

static SRWLOCK x4c_test_lock = SRWLOCK_INIT;
X4_API SRWLOCK *x4_test_hot_c_test_lock_at(void);
X4_API SRWLOCK *x4_test_hot_c_test_lock_at(void) {
    return &x4c_test_lock;
}

#endif

/* ---- Patch sites (B4) ---- */
/* x4::patch and x4::thunk (src/native/rust/x4/src/patch.rs, thunk.rs) on the C library itself: x4/patch.h's
 * functions on a Rust site's record (C's x4_patch_site, layout compared by x4/tests/test_x4_patch.c), the one
 * code_protect, and the thunk page's checks. So C and Rust aim, write, check and list patch sites one way. */
#ifndef X4_RUST_BRIDGE_PATCH_H
#define X4_RUST_BRIDGE_PATCH_H

X4_API int x4c_code_cas(unsigned rva, const unsigned char *expected, const unsigned char *value, unsigned n);
X4_API int x4c_code_cas(unsigned rva, const unsigned char *expected, const unsigned char *value, unsigned n) {
    return x4_code_compare_and_swap(rva, expected, value, n);
}

X4_API void x4c_patch_aim_load(x4_patch_site *site, const x4_site *fact, const char *owner,
                               const unsigned char *slot);
X4_API void x4c_patch_aim_load(x4_patch_site *site, const x4_site *fact, const char *owner,
                               const unsigned char *slot) {
    x4_patch_aim_load(site, fact, owner, slot);
}

X4_API void x4c_patch_aim_call(x4_patch_site *site, const x4_site *fact, const char *owner,
                               const unsigned char *code);
X4_API void x4c_patch_aim_call(x4_patch_site *site, const x4_site *fact, const char *owner,
                               const unsigned char *code) {
    x4_patch_aim_call(site, fact, owner, code);
}

X4_API void x4c_patch_aim_call_through(x4_patch_site *site, const x4_site *fact, const char *owner,
                                       const unsigned char *slot);
X4_API void x4c_patch_aim_call_through(x4_patch_site *site, const x4_site *fact, const char *owner,
                                       const unsigned char *slot) {
    x4_patch_aim_call_through(site, fact, owner, slot);
}

X4_API void x4c_patch_aim_jump_over(x4_patch_site *site, const x4_site *fact, const char *owner,
                                    const unsigned char *stub);
X4_API void x4c_patch_aim_jump_over(x4_patch_site *site, const x4_site *fact, const char *owner,
                                    const unsigned char *stub) {
    x4_patch_aim_jump_over(site, fact, owner, stub);
}

X4_API int x4c_patch_running_disp(const x4_site *fact, int32_t *disp);
X4_API int x4c_patch_running_disp(const x4_site *fact, int32_t *disp) {
    return x4_patch_running_disp(fact, disp);
}

X4_API int x4c_patch_reaches(const x4_patch_site *site, const unsigned char *target);
X4_API int x4c_patch_reaches(const x4_patch_site *site, const unsigned char *target) {
    return x4_patch_reaches(site, target);
}

X4_API int x4c_patch_install(x4_patch_site *site);
X4_API int x4c_patch_install(x4_patch_site *site) {
    return x4_patch_install(site);
}

X4_API int x4c_patch_state(const x4_patch_site *site);
X4_API int x4c_patch_state(const x4_patch_site *site) {
    return x4_patch_state(site);
}

X4_API int x4c_patch_owned(const x4_patch_site *site);
X4_API int x4c_patch_owned(const x4_patch_site *site) {
    return x4_patch_owned(site);
}

X4_API int x4c_patch_restore(x4_patch_site *site);
X4_API int x4c_patch_restore(x4_patch_site *site) {
    return x4_patch_restore(site);
}

/* A rewrite's write (x4::patch::Site::rewrite_*): an installed site from ours to new bytes,
 * install's own way. */
X4_API int x4c_patch_swap(const x4_patch_site *site, const unsigned char *expected,
                          const unsigned char *value);
X4_API int x4c_patch_swap(const x4_patch_site *site, const unsigned char *expected,
                          const unsigned char *value) {
    return x4_patch_swap(site, expected, value);
}

X4_API BOOL x4c_code_protect(LPVOID address, SIZE_T size, DWORD protect, PDWORD old);
X4_API BOOL x4c_code_protect(LPVOID address, SIZE_T size, DWORD protect, PDWORD old) {
    return code_protect(address, size, protect, old);
}

/* An unwind entry of our code on a near page (x4::patch::add_unwind, core B4b); 1 registered. */
X4_API int x4c_unwind_stub_add_in(const unsigned char *base, const char *name, const unsigned char *begin,
                                  unsigned size, uint32_t site, const unwind_op_t *ops, unsigned count);
X4_API int x4c_unwind_stub_add_in(const unsigned char *base, const char *name, const unsigned char *begin,
                                  unsigned size, uint32_t site, const unwind_op_t *ops, unsigned count) {
    return unwind_stub_add_in(base, name, begin, size, site, ops, count) != NULL;
}

/* The thunk page (x4::thunk::Slot). */

X4_API unsigned char *x4c_thunk_page(void);
X4_API unsigned char *x4c_thunk_page(void) {
    return thunk;
}

X4_API int x4c_thunk_slot_ready(unsigned offset);
X4_API int x4c_thunk_slot_ready(unsigned offset) {
    return thunk_slot_ready(offset);
}

X4_API int x4c_thunk_unwind_prepare(unsigned offset);
X4_API int x4c_thunk_unwind_prepare(unsigned offset) {
    return thunk_unwind_prepare(offset);
}

/* A pair's dispatch offset in its slot; 0 for any other kind or no recipe. */
X4_API unsigned x4c_thunk_dispatch(unsigned offset);
X4_API unsigned x4c_thunk_dispatch(unsigned offset) {
    const thunk_recipe *r = thunk_recipe_at(offset);
    return r && (r->kind == THUNK_PAIR || r->kind == THUNK_UNWIND_PAIR) ? r->dispatch : 0u;
}

/* 1 when the slot starts with X4's copied prologue and a jump back (a trampoline or a pair). */
X4_API int x4c_thunk_trampoline(unsigned offset);
X4_API int x4c_thunk_trampoline(unsigned offset) {
    const thunk_recipe *r = thunk_recipe_at(offset);
    return r && (r->kind == THUNK_TRAMPOLINE || r->kind == THUNK_PAIR || r->kind == THUNK_UNWIND_TRAMPOLINE ||
                 r->kind == THUNK_UNWIND_PAIR);
}

#endif
