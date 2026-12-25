/* Gate, part: reads of X4 memory: the guarded copy, read_local, sample_read (both through the
 * original-byte view), hex_words. */
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
/* Vectored-handler guarded copies in x4::guard (zero SEH frame / volatile indirect call overhead). */
int x4_guard_copy(uint8_t *dest, const unsigned char *source, size_t bytes);
int x4_guard_sample_copy(uint8_t *dest, const unsigned char *source, size_t bytes);
#endif
/* The copy goes through an opaque pointer: clang's __try covers faults only inside calls (also used by rust_bridge.h). */
static __attribute__((noinline)) void sample_copy(void *dest, const void *source, size_t bytes) {
    memcpy(dest, source, bytes);
}
static void (*volatile sample_copy_fn)(void *, const void *, size_t) = sample_copy;
/* A read of X4 memory that fails on a fault, seen as X4's original bytes. native_gate_fast_reads (on by
 * default): small reads by a guarded copy, not a system call; reads= then counts only the large ones. */
#ifndef X4MP_RUST_GATE /* C's text; Rust: the shell's #define (#[c_define], core/gate c_api.rs) */
#define READ_LOCAL_FAST_MAX 4096u
#endif
/* read_local's guarded copy, C in both builds (Rust has no __try; the Rust read_local asks it): an access
 * violation or a guard page fails it. */
static __attribute__((unused)) int read_copy_guarded(uint8_t *dest, const unsigned char *source,
                                                     size_t bytes) {
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    return x4_guard_copy(dest, source, bytes);
#else
    int ok = 1;
    ++crash_note_guard_depth;
    __try {
        sample_copy_fn(dest, source, bytes);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION || GetExceptionCode() == EXCEPTION_GUARD_PAGE
                        ? EXCEPTION_EXECUTE_HANDLER
                        : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    --crash_note_guard_depth;
    return ok;
#endif
}
/* The sampler catches access violations only. A guard page continues the exception search. */
static int sample_copy_guarded(uint8_t *dest, const unsigned char *source, size_t bytes) {
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    return x4_guard_sample_copy(dest, source, bytes);
#else
    int ok = 1;
    ++crash_note_guard_depth;
    __try {
        sample_copy_fn(dest, source, bytes);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    --crash_note_guard_depth;
    return ok;
#endif
}
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (memory_read, words_encode) */
#ifdef X4_RUST_BRIDGE
/* A small read outside the image's code by plain loads (x4::guard_small; X4MP_PIPE_CHECKS, owned_turns.h): 1 read,
 * 0 a byte faulted, -1 not one for this way. */
int x4_guard_direct(void *dest, const void *source, size_t n);
#else
#define x4_guard_direct(dest, source, n) (-1)
#endif
static int read_local(const void *source, void *dest, size_t bytes) {
    const int direct = x4_guard_direct(dest, source, bytes);
    if (direct >= 0) {
        return direct;
    }
    if (read_local_fast && bytes <= READ_LOCAL_FAST_MAX) {
        if (!source || !read_copy_guarded(dest, source, bytes)) {
            return 0;
        }
        fp_patch_view(source, dest, bytes);
        return 1;
    }
    ++*(volatile uint64_t *)&read_local_calls;
    SIZE_T got = 0;
    if (!source || !ReadProcessMemory(GetCurrentProcess(), source, dest, bytes, &got) || got != bytes) {
        return 0;
    }
    fp_patch_view(source, dest, bytes);
    return 1;
}
/* The probe's per-tick samplers (gate.actor, gate.body, shield state): always a guarded copy. */
static int sample_read(const void *source, void *dest, size_t bytes) {
    const int direct = x4_guard_direct(dest, source, bytes);
    if (direct >= 0) {
        return direct;
    }
    if (!source || !sample_copy_guarded(dest, source, bytes)) {
        return 0;
    }
    fp_patch_view(source, dest, bytes);
    return 1;
}
/* count words as %08x each (lowercase), without a snprintf call per word; 0 when out is too small. */
static int hex_words(char *out, size_t capacity, const uint32_t *words, unsigned count) {
    static const char digits[] = "0123456789abcdef";
    if (capacity < (size_t)count * 8u + 1u) {
        if (capacity) {
            out[0] = 0;
        }
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        for (unsigned j = 0; j < 8; j++) {
            out[i * 8u + j] = digits[(words[i] >> (28u - 4u * j)) & 15u];
        }
    }
    out[count * 8u] = 0;
    return (int)(count * 8u);
}
#endif
