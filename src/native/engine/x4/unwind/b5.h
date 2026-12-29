/* One set of permanent records and counters. The tests and the engine use these same C addresses. */
#include <stddef.h>

typedef void (*unwind_b5_added)(const unwind_entry_t *, const unwind_op_t *, unsigned, int);
typedef struct {
    SRWLOCK *lock;
    unwind_entry_t *entries;
    volatile LONG *count;
    unwind_arena_t *arenas;
    const char **why;
    unwind_b5_added *hook;
    volatile LONG *epoch, *mode;
    volatile LONG64 *captures, *faults, *hits, *misses, *learned, *verified, *failures;
    volatile LONG *clock_state;
    LARGE_INTEGER *first_counter;
    uint64_t *first_cycles;
    volatile LONG64 *cycles;
    volatile LONG *image_state;
    const RUNTIME_FUNCTION **table;
    unsigned *table_count;
    DWORD64 *image_base, *image_span;
    volatile LONG *own_state;
    DWORD64 *own_base, *own_span;
    unwind_audit_region_t *regions;
    unsigned *region_count;
} unwind_b5_state;
static const unwind_b5_state unwind_runtime = {
        &unwind_lock,         unwind_entries,        &unwind_entry_count,   unwind_arenas,
        &unwind_why,          &unwind_added_hook,    &unwind_fast_epoch,    &unwind_fast_mode,
        &unwind_captures,     &unwind_faults,        &unwind_fast_hits,     &unwind_fast_misses,
        &unwind_fast_learned, &unwind_fast_verified, &unwind_fast_failures, &unwind_clock_state,
        &unwind_clock_qpc0,   &unwind_clock_tsc0,    &unwind_walk_tsc,      &unwind_x4_state,
        &unwind_x4_table,     &unwind_x4_count,      &unwind_x4_base,       &unwind_x4_span,
        &unwind_own_state,    &unwind_own_base,      &unwind_own_span,      unwind_audit_regions,
        &unwind_audit_count,
};

_Static_assert(sizeof(unwind_b5_state) == 29 * sizeof(void *), "runtime ABI");
_Static_assert(sizeof(unwind_entry_t) == 104 && offsetof(unwind_entry_t, crossed) == 80, "entry ABI");
_Static_assert(sizeof(unwind_fast_t) == 112 && offsetof(unwind_fast_t, memo) == 72, "recipe ABI");
_Static_assert(sizeof(unwind_arena_t) == 16 && sizeof(unwind_audit_region_t) == 24, "arena and audit ABI");
_Static_assert(UNWIND_ARENAS == 64 && UNWIND_ARENA == 65536 && UNWIND_ENTRIES == 1024, "arena bounds");
_Static_assert(UNWIND_DEPTH == 128 && UNWIND_FAST_PROBES == 4 && UNWIND_FAST_CODE == 32, "walk bounds");
_Static_assert(sizeof(IMAGE_DOS_HEADER) == 64 && sizeof(IMAGE_NT_HEADERS64) == 264, "image probes");
_Static_assert(sizeof(KNONVOLATILE_CONTEXT_POINTERS) == 256 && sizeof(CONTEXT) == 1232, "walk ABI");

int unwind_headers_match(const unsigned char *base);
int unwind_has_dos(const unsigned char *base);
void x4b5_prepare_image(const unwind_b5_state *state);
unwind_entry_t *x4b5_publish(const unwind_b5_state *state, const unsigned char *base, const char *name,
                             const unsigned char *begin, unsigned size, uint32_t site, const unwind_op_t *ops,
                             unsigned count, const unsigned char *info, unsigned info_size, uint32_t root,
                             int table);
void x4b5_page_free(const unwind_b5_state *state, const unsigned char *page, size_t size);
USHORT x4b5_capture(ULONG skip, ULONG capacity, void **frames, PULONG hash, const unwind_b5_state *state);
int unwind_region_at(size_t p, size_t *base, size_t *size, DWORD *state, DWORD *kind, DWORD *protect);
void x4b5_save_region(const unwind_b5_state *state, unsigned i, size_t base, size_t size, DWORD protect);
int64_t unwind_counter(void);
int64_t unwind_frequency(void);

static void unwind_x4_prepare(void) {
    x4b5_prepare_image(&unwind_runtime);
}
static unwind_entry_t *unwind_publish(const unsigned char *base, const char *name, const unsigned char *begin,
                                      unsigned size, uint32_t site, const unwind_op_t *ops, unsigned count,
                                      const unsigned char *info, unsigned info_size, uint32_t root,
                                      int table) {
    return x4b5_publish(&unwind_runtime, base, name, begin, size, site, ops, count, info, info_size, root,
                        table);
}
static unwind_entry_t *unwind_stub_add(const char *name, const unsigned char *begin, unsigned size,
                                       uint32_t site, const unwind_op_t *ops, unsigned count) {
    return unwind_stub_add_in(image, name, begin, size, site, ops, count);
}
__attribute__((unused)) static void unwind_page_free(const unsigned char *page, size_t size) {
    x4b5_page_free(&unwind_runtime, page, size);
}
/* No intermediate frame between the caller and the noinline Rust capture, even in a debug build. */
static inline __attribute__((always_inline)) USHORT unwind_capture(ULONG skip, ULONG capacity, void **frames,
                                                                   PULONG hash) {
    return x4b5_capture(skip, capacity, frames, hash, &unwind_runtime);
}
static void unwind_save_region(unsigned i, size_t base, size_t size, DWORD protect) {
    x4b5_save_region(&unwind_runtime, i, base, size, protect);
}
static unsigned char *unwind_row_buffer(int audit) {
    static unsigned char entry_row[1024], audit_row[1024];
    return audit ? audit_row : entry_row;
}
