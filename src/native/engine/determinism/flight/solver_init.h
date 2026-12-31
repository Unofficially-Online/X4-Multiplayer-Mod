/* Solver init: the simulation objects X4 builds start from zero bytes, not from what the heap held before.
 * X4's allocator does not clear and its constructors leave fields unset, so a new motion solver read heap
 * residue that differed per PC and a fighter parted by a millimetre. Each of the 2,299 pinned allocations
 * (solver_init_sites.h) goes through a stub that fills the block at the allocation, before X4 writes in it;
 * the player controller's three in-place solvers are filled at their constructor call. Stop reason 254.
 * With it, by the same switch: a towed ship's state does not depend on who asked for it last (tow_state.h), nor
 * the place of a thing that a ship picks up on who drew that ship (pickup_state.h). And a count: the questions
 * for a ship's place that end its bond to another object, by who asked (nav_set.h).
 * On in every session: native_gate_solver_init (diagnostic modes: 'measure', 'cross', 'verify').
 * History: docs/native/history/solver_init.md */

#ifndef X4MP_RUST_SOLVER_INIT /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each site's allocation call goes through a thunk of its own to the allocation stub, which calls X4's
 * allocator and then sinit_alloc_post: the block is filled when the requested size is the site's pinned size.
 * The in-place solvers' constructor calls go through the constructor stub, which fills and jumps on to the
 * constructor. Other modules' pins see the original call bytes (the original-byte view). */

/* Entry points (callers in core/gate.c).
 *   sinit_call_form, sinit_arm(mode, slot, ...)   gate.solver_init: UI thread, before the first frame
 *   sinit_alloc_post(block, site, size)           the allocation stub, on any thread that allocates
 *   sinit_pre(block, ret)                         the constructor stub of the in-place solvers
 *   sinit_check()                                 every gate tick: sites, page and 16 windows; else stop 254
 *   sinit_owned()                                 the gate's checks of every patched site
 *   sinit_overlaps, sinit_unpatch_copy            fp_patch_view: other modules' pins see X4's bytes
 *   sinit_restore()                               at the stop
 *   sinit_status, sinit_site_text, sinit_row_text gate.solver_init_status, _site, _row
 * The gate.* methods are in determinism/flight/lua/solver_init_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_solver_init        on: zeros; 'measure', 'cross', 'verify' are diagnostic modes
 *   native_gate_solver_init_fill   diagnostic: the byte of 'measure' and 'cross' (0xa5)
 *   native_gate_solver_init_cats   diagnostic: the families 'measure' and 'cross' apply to
 *   native_gate_solver_init_skip   diagnostic: the families left unpatched
 *   native_gate_solver_init_only   diagnostic: the site indices 'measure' and 'cross' apply to
 * Stop reason 254 (SINIT_STOP_REASON): a site, the page or a site's window changed.
 * Status SOLVER_INIT; rows SOLVER_INIT_SITE ('verify') and SOLVER_INIT_ROW ('measure'). */

#include "determinism/flight/solver_init/types.h"

/* ---- State ---- */

static const char *const sinit_cat_names[SINIT_CATS] = {"pathing", "movement",   "ai",      "physics",
                                                        "jpm",     "components", "solvers", "inline"};
/* Set on the UI thread at arm and restore. */
static unsigned char *sinit_page;
static int sinit_armed, sinit_restored, sinit_mode, sinit_unwind_added;
/* Bit 0: the site's allocation call is ours; bit 1: its constructor call (in place). */
static unsigned char sinit_installed[SINIT_SITES];
static unsigned char sinit_fill_byte;
/* native_gate_solver_init_fill (diagnostic): the byte of 'measure', and of 'cross' on slots 2..N. */
static unsigned char sinit_pattern = SINIT_MEASURE_FILL;
/* native_gate_solver_init_cats (diagnostic): the families 'measure' and 'cross' apply to, a bit each. */
static unsigned sinit_cat_mask = 0xffu;
/* native_gate_solver_init_skip (diagnostic): the families left unpatched. */
static unsigned sinit_skip_mask;
/* native_gate_solver_init_only (diagnostic): the site indices 'measure' and 'cross' apply to. */
static unsigned sinit_only_lo = 0, sinit_only_hi = SINIT_SITES;
/* The next window the tick check hashes (main thread). */
static unsigned sinit_check_at;
static const char *sinit_stage = "idle";
/* Interlocked counters of the allocating threads. */
static volatile LONG64 sinit_fills[SINIT_CATS], sinit_bytes, sinit_count, sinit_unknown, sinit_failures;
static volatile LONG64 sinit_allocs, sinit_other, sinit_inplace;
/* Per site: allocations of the pinned size, and of another size. */
static volatile LONG sinit_site_allocs[SINIT_SITES], sinit_site_other[SINIT_SITES];
/* Per site: the gate tick + 1 of its first other size. */
static volatile LONG64 sinit_site_first_other[SINIT_SITES];
/* The tick check's: the counts at the last tick, and the most filled between two ticks (main thread). */
static LONG64 sinit_last_count, sinit_last_bytes, sinit_peak_fills, sinit_peak_bytes;
static LONG64 sinit_first_fills;
static int sinit_ticked; /* filled before the first tick (the load) */
static RUNTIME_FUNCTION sinit_unwind_entry;
static unsigned char *sinit_test_image; /* tests only: the image the call sites are read from */
/* Tests only: where a site's constructor is (NULL: the image). */
static void *(*sinit_test_ctor)(uint32_t ctor);
/* 'measure': the first instances per site, read back one tick later. */
typedef struct {
    void *block;
    uint64_t tick;
    uint32_t site, size;
} sinit_pending_t;
static sinit_pending_t sinit_pending[SINIT_MEASURE_ROWS];
static volatile LONG sinit_pending_n;
static volatile LONG sinit_site_seen[SINIT_SITES];
static sinit_row_t sinit_rows[SINIT_MEASURE_ROWS];
static unsigned sinit_rows_n, sinit_measured;

#include "determinism/flight/solver_init/tow_state.h"
#include "determinism/flight/solver_init/pickup_state.h"
#include "determinism/flight/solver_init/nav_set.h"

/* ---- Sites ---- */

static unsigned char *sinit_image(void) {
    return sinit_test_image ? sinit_test_image : image;
}
static int sinit_on(unsigned i) {
    return !(sinit_skip_mask >> (sinit_sites[i].cat & 31u) & 1u);
}
static int sinit_find(uint32_t call) {
    unsigned lo = 0, hi = SINIT_SITES;
    while (lo < hi) {
        const unsigned mid = (lo + hi) / 2;
        if (sinit_sites[mid].call < call) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo < SINIT_SITES && sinit_sites[lo].call == call ? (int)lo : -1;
}

/* ---- The fill ---- */

/* A site's block filled with the mode's byte (the family mask and the index range pick the measure/cross
 * byte, the others zeros), counted, and the first instances queued for 'measure'. */
static void sinit_fill(unsigned i, unsigned char *block) {
    const unsigned size = sinit_sites[i].size;
    const unsigned cat = sinit_sites[i].cat < SINIT_CATS ? sinit_sites[i].cat : 0;
    if (sinit_mode == SINIT_ZERO) {
        memset(block, 0, size);
        InterlockedIncrement64(&sinit_fills[cat]);
        InterlockedExchangeAdd64(&sinit_bytes, (LONG64)size);
        InterlockedIncrement64(&sinit_count);
        return;
    }
    const int mine = (int)(sinit_cat_mask >> (sinit_sites[i].cat & 31u) & 1u) && i >= sinit_only_lo &&
                     i < sinit_only_hi;
    memset(block, mine ? sinit_fill_byte : 0, size);
    InterlockedIncrement64(&sinit_fills[cat]);
    InterlockedExchangeAdd64(&sinit_bytes, (LONG64)size);
    InterlockedIncrement64(&sinit_count);
    if (mine && sinit_mode == SINIT_MEASURE &&
        InterlockedIncrement(&sinit_site_seen[i]) <= (LONG)SINIT_MEASURE_PER_SITE) {
        const LONG k = InterlockedIncrement(&sinit_pending_n) - 1;
        if (k >= 0 && k < (LONG)SINIT_MEASURE_ROWS) {
            sinit_pending[k].block = block;
            sinit_pending[k].tick = stats.issued;
            sinit_pending[k].site = i;
            sinit_pending[k].size = size;
        }
    }
}
/* The allocation stub's C half: the block the site's allocation returned, before
 * X4 has it; returned as it came. */
static void *sinit_alloc_post(unsigned char *block, uint32_t site, size_t size) {
    if (!block || site >= SINIT_SITES) {
        return block;
    }
    if (size != sinit_sites[site].size) { /* not the pinned size: left as X4's allocator gave it */
        if (InterlockedIncrement(&sinit_site_other[site]) == 1) {
            sinit_site_first_other[site] = (LONG64)stats.issued + 1;
        }
        InterlockedIncrement64(&sinit_other);
        return block;
    }
    InterlockedIncrement(&sinit_site_allocs[site]);
    InterlockedIncrement64(&sinit_allocs);
    if (sinit_mode != SINIT_VERIFY) {
        sinit_fill(site, block);
    }
    return block;
}
/* The constructor stub's C half (the in-place controller solvers): the solver's bytes filled, the constructor to jump
 * to. A return address no in-place site has (impossible: only those calls reach the stub) is counted and goes on to the
 * solver's constructor without a fill. */
static void *sinit_pre(unsigned char *block, const unsigned char *ret) {
    const unsigned char *img = sinit_image();
    const int i = ret > img + 5 ? sinit_find((uint32_t)x4_rva900((size_t)(ret - 5 - img)))
                                : -1; /* the call site's 9.00 RVA */
    if (i < 0 || sinit_sites[i].alloc) {
        InterlockedIncrement64(&sinit_unknown);
        return sinit_test_ctor ? sinit_test_ctor(SINIT_SOLVER) : (void *)(X4P(SINIT_SOLVER));
    }
    if (block) {
        InterlockedIncrement64(&sinit_inplace);
        InterlockedIncrement(&sinit_site_allocs[i]);
        if (sinit_mode != SINIT_VERIFY) {
            sinit_fill((unsigned)i, block);
        }
    }
    return sinit_test_ctor ? sinit_test_ctor(sinit_sites[i].ctor) : (void *)(X4P(sinit_sites[i].ctor));
}

/* ---- Our code on the page ---- */

/* push rcx; push rdx; push r8; push r9; sub rsp,0x68 (16-aligned, 0x20 shadow, 4 xmm saves); movdqu [rsp+0x20..0x50],
 * xmm0..3; mov rdx,[rsp+0x88] (the return address); mov rax,sinit_pre; call rax; mov r11,rax; movdqu xmm0..3 back;
 * add rsp,0x68; pop r9; pop r8; pop rdx; pop rcx; jmp r11. */
static size_t sinit_write_stub(unsigned char *p, void *pre) {
    static const unsigned char head[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x68, 0xf3,
                                         0x0f, 0x7f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x7f, 0x4c, 0x24, 0x30,
                                         0xf3, 0x0f, 0x7f, 0x54, 0x24, 0x40, 0xf3, 0x0f, 0x7f, 0x5c, 0x24,
                                         0x50, 0x48, 0x8b, 0x94, 0x24, 0x88, 0x00, 0x00, 0x00, 0x48, 0xb8};
    static const unsigned char tail[] = {0xff, 0xd0, 0x49, 0x89, 0xc3, 0xf3, 0x0f, 0x6f, 0x44, 0x24, 0x20,
                                         0xf3, 0x0f, 0x6f, 0x4c, 0x24, 0x30, 0xf3, 0x0f, 0x6f, 0x54, 0x24,
                                         0x40, 0xf3, 0x0f, 0x6f, 0x5c, 0x24, 0x50, 0x48, 0x83, 0xc4, 0x68,
                                         0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x41, 0xff, 0xe3};
    size_t n = 0;
    memcpy(p, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &pre, 8);
    n += 8;
    memcpy(p + n, tail, sizeof(tail));
    n += sizeof(tail);
    return n;
}
/* Entered by a site's thunk (r11d = the site; [rsp] the return address after the site's allocation call):
 * sub rsp,0x38; mov rax,[rsp+0x60]; mov [rsp+0x20],rax (the fifth argument); mov [rsp+0x28],r11 (the site);
 * mov [rsp+0x30],rcx (the requested size); mov rax,allocator; call rax (rcx, rdx, r8, r9 as the site gave them);
 * mov rcx,rax; mov edx,[rsp+0x28]; mov r8,[rsp+0x30]; mov rax,sinit_alloc_post; call rax (returns the block);
 * add rsp,0x38; ret. */
#define SINIT_ALLOC_PROLOG 4u
static size_t sinit_write_alloc_stub(unsigned char *p, void *allocator, void *post) {
    static const unsigned char a[] = {0x48, 0x83, 0xec, 0x38, 0x48, 0x8b, 0x44, 0x24, 0x60,
                                      0x48, 0x89, 0x44, 0x24, 0x20, 0x4c, 0x89, 0x5c, 0x24,
                                      0x28, 0x48, 0x89, 0x4c, 0x24, 0x30, 0x48, 0xb8};
    static const unsigned char b[] = {0xff, 0xd0, 0x48, 0x89, 0xc1, 0x8b, 0x54, 0x24,
                                      0x28, 0x4c, 0x8b, 0x44, 0x24, 0x30, 0x48, 0xb8};
    static const unsigned char c[] = {0xff, 0xd0, 0x48, 0x83, 0xc4, 0x38, 0xc3};
    size_t n = 0;
    memcpy(p + n, a, sizeof(a));
    n += sizeof(a);
    memcpy(p + n, &allocator, 8);
    n += 8;
    memcpy(p + n, b, sizeof(b));
    n += sizeof(b);
    memcpy(p + n, &post, 8);
    n += 8;
    memcpy(p + n, c, sizeof(c));
    n += sizeof(c);
    return n;
}
/* UNWIND_INFO of the allocation stub: version 1, prolog 4 bytes, one code: at 4, UWOP_ALLOC_SMALL of 0x38. */
static size_t sinit_write_unwind(unsigned char *p) {
    static const unsigned char u[] = {0x01,
                                      SINIT_ALLOC_PROLOG,
                                      0x01,
                                      0x00,
                                      SINIT_ALLOC_PROLOG,
                                      (unsigned char)(((0x38u / 8u - 1u) << 4) | 2u),
                                      0x00,
                                      0x00};
    memcpy(p, u, sizeof(u));
    return sizeof(u);
}
/* A site's thunk: mov r11d, site; jmp the allocation stub; int3 to its 16 bytes. */
static void sinit_write_thunk(unsigned char *p, unsigned i,
                              const unsigned char *page) { /* page: where it runs */
    memset(p, 0xcc, SINIT_THUNK_BYTES);
    p[0] = 0x41;
    p[1] = 0xbb;
    const uint32_t s = i;
    memcpy(p + 2, &s, 4);
    const unsigned char *runs = page + SINIT_THUNKS + (size_t)i * SINIT_THUNK_BYTES;
    p[6] = 0xe9;
    const int32_t d = (int32_t)((intptr_t)(page + SINIT_ALLOC_STUB) - (intptr_t)(runs + 11));
    memcpy(p + 7, &d, 4);
}
/* The whole page as it must be: p a copy or the page, at where the page lies. */
static size_t sinit_write_page(unsigned char *p, const unsigned char *at) {
    memset(p, 0xcc, SINIT_THUNKS + (size_t)SINIT_SITES * SINIT_THUNK_BYTES);
    sinit_write_stub(p, (void *)sinit_pre);
    sinit_write_alloc_stub(p + SINIT_ALLOC_STUB, (void *)(X4B(sinit_image(), SINIT_ALLOCATOR)),
                           (void *)sinit_alloc_post);
    sinit_write_unwind(p + SINIT_UNWIND);
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        sinit_write_thunk(p + SINIT_THUNKS + i * SINIT_THUNK_BYTES, i, at);
    }
    return SINIT_THUNKS + (size_t)SINIT_SITES * SINIT_THUNK_BYTES;
}

/* ---- Call states and pins ---- */

static int32_t sinit_rel_at(uint32_t at, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4B(sinit_image(), at) + 5));
}
static int32_t sinit_rel(unsigned i, const void *target) {
    return sinit_rel_at(sinit_sites[i].call, target);
}
static unsigned char *sinit_thunk(unsigned i) {
    return sinit_page + SINIT_THUNKS + i * SINIT_THUNK_BYTES;
}
/* One call's state: 0 its original target, 1 ours, -1 anything else. The bytes as they are (read_local shows other
 * modules the original ones). */
static int sinit_one_state(uint32_t at, const void *original, const void *ours) {
    unsigned char now[5];
    int32_t d;
    memcpy(now, X4B(sinit_image(), at), 5);
    if (now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == sinit_rel_at(at, original)) {
        return 0;
    }
    return ours && d == sinit_rel_at(at, ours) ? 1 : -1;
}
/* A site's state: 0 original, 1 ours (an allocation site: its allocation call ours and its constructor call original;
 * an in-place site: its constructor call ours), -1 anything else. */
static int sinit_call_state(unsigned i) {
    if (!sinit_sites[i].alloc) {
        return sinit_one_state(sinit_sites[i].call, X4B(sinit_image(), sinit_sites[i].ctor), sinit_page);
    }
    if (sinit_sites[i].ctor &&
        sinit_one_state(sinit_sites[i].call, X4B(sinit_image(), sinit_sites[i].ctor), NULL) != 0) {
        return -1; /* inline: none */
    }
    return sinit_one_state(sinit_sites[i].alloc, X4B(sinit_image(), SINIT_ALLOCATOR),
                           sinit_page ? sinit_thunk(i) : NULL);
}
static int sinit_pin_ok(unsigned i) {
    unsigned char copy[256];
    const uint32_t at = sinit_sites[i].window, size = sinit_sites[i].wsize;
    if (size > sizeof(copy) || sinit_call_state(i) < 0) {
        return 0;
    }
    memcpy(copy, X4B(sinit_image(), at), size);
    if (sinit_sites[i].ctor) {
        const int32_t d = sinit_rel(i, X4B(sinit_image(), sinit_sites[i].ctor));
        memcpy(copy + (sinit_sites[i].call - at) + 1, &d, 4);
    }
    if (sinit_sites[i].alloc) {
        const int32_t d = sinit_rel_at(sinit_sites[i].alloc, X4B(sinit_image(), SINIT_ALLOCATOR));
        memcpy(copy + (sinit_sites[i].alloc - at) + 1, &d, 4);
    }
    return hash_ok(copy, size, sinit_sites[i].sha);
}
static int sinit_pins_ok(void) {
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if (!sinit_pin_ok(i)) {
            return 0;
        }
    }
    return 1;
}

/* ---- The page ---- */

static unsigned char *sinit_alloc_near(void) {
    const uintptr_t at = (uintptr_t)(X4P(0xa00000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance),
                                            SINIT_PAGE_BYTES, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < SINIT_SITES && reach; i++) {
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(sinit_sites[i].call) + 5);
                const intptr_t e = (intptr_t)p - (intptr_t)(X4P(sinit_sites[i].alloc) + 5);
                if (d < INT32_MIN + 0x10000 || d > INT32_MAX - 0x10000 || e < INT32_MIN + 0x10000 ||
                    e > INT32_MAX - 0x10000) {
                    reach = 0;
                }
            }
            if (reach) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int sinit_page_owned(void) {
    /* The tick check's copy (main thread). */
    static unsigned char want[SINIT_THUNKS + SINIT_SITES * SINIT_THUNK_BYTES];
    if (!sinit_page) {
        return 0;
    }
    const size_t n = sinit_write_page(want, sinit_page);
    return !memcmp(sinit_page, want, n);
}

/* ---- 'measure' ---- */

/* 'measure': the blocks of earlier ticks read back (a block freed since reads as
 * whatever is there: a diagnostic). */
static void sinit_measure_tick(void) {
    LONG n = sinit_pending_n;
    if (n > (LONG)SINIT_MEASURE_ROWS) {
        n = (LONG)SINIT_MEASURE_ROWS;
    }
    while (sinit_measured < (unsigned)n && sinit_rows_n < SINIT_MEASURE_ROWS) {
        const sinit_pending_t *p = &sinit_pending[sinit_measured];
        if (!p->block || p->tick >= stats.issued) {
            break; /* not yet one tick old (or not yet written) */
        }
        sinit_row_t *r = &sinit_rows[sinit_rows_n++];
        memset(r, 0, sizeof(*r));
        r->tick = p->tick;
        r->site = p->site;
        r->size = p->size;
        unsigned char buf[4096];
        uint32_t last_end = 0xffffffffu;
        for (uint32_t at = 0; at < p->size; at += sizeof(buf)) {
            const uint32_t len = p->size - at < sizeof(buf) ? p->size - at : (uint32_t)sizeof(buf);
            if (!read_local((unsigned char *)p->block + at, buf, len)) {
                r->unset = 0xffffffffu;
                break;
            }
            for (uint32_t k = 0; k < len; k++) {
                if (buf[k] != sinit_pattern) {
                    continue;
                }
                ++r->unset;
                const uint32_t off = at + k;
                if (off == last_end) {
                    if (r->ranges <= 8) {
                        ++r->range_len[r->ranges - 1];
                    }
                } /* the current range goes on */
                else {
                    if (r->ranges < 8) {
                        r->range_at[r->ranges] = off;
                        r->range_len[r->ranges] = 1;
                    }
                    ++r->ranges;
                }
                last_end = off + 1;
            }
        }
        ++sinit_measured;
    }
}

/* ---- Install, check, restore ---- */

static int sinit_swap_at(uint32_t at, const void *from, const void *to) {
    unsigned char e[4], v[4];
    const int32_t a = sinit_rel_at(at, from), b = sinit_rel_at(at, to);
    memcpy(e, &a, 4);
    memcpy(v, &b, 4);
    return view_cas_bytes(at + 1, e, v, 4);
}
static void sinit_restore(void) {
    pickup_restore();
    nset_restore();
    tow_restore();
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if ((sinit_installed[i] & 2u) &&
            sinit_one_state(sinit_sites[i].call, X4P(sinit_sites[i].ctor), sinit_page) == 1 &&
            sinit_swap_at(sinit_sites[i].call, sinit_page, X4P(sinit_sites[i].ctor))) {
            sinit_installed[i] &= (unsigned char)~2u;
        }
        if ((sinit_installed[i] & 1u) &&
            sinit_one_state(sinit_sites[i].alloc, X4P(SINIT_ALLOCATOR), sinit_thunk(i)) == 1 &&
            sinit_swap_at(sinit_sites[i].alloc, sinit_thunk(i), X4P(SINIT_ALLOCATOR))) {
            sinit_installed[i] &= (unsigned char)~1u;
        }
    }
    if (sinit_armed) {
        sinit_armed = 0;
        sinit_restored = 1;
    }
}
/* gate.solver_init's call forms: the mode (1 zero, 2 measure, 3 cross, 4 verify) and the diagnostic keys; or
 * no arguments (mode 0), the release line's form: zeros at the four motion-solver sites only, every other
 * family unpatched, so an overlay built from the release line keeps its behaviour with this DLL. */
static int sinit_call_form(double m, double skip_in, unsigned *skip) {
    if (m == 0.0) {
        *skip = SINIT_SOLVERS_ONLY_SKIP;
        return SINIT_ZERO;
    }
    if (!isfinite(m) || (m != SINIT_ZERO && m != SINIT_MEASURE && m != SINIT_CROSS && m != SINIT_VERIFY)) {
        return SINIT_OFF;
    }
    *skip = isfinite(skip_in) && skip_in >= 0 && skip_in <= 255 && floor(skip_in) == skip_in
                    ? (unsigned)skip_in
                    : 0u;
    return (int)m;
}
static unsigned char sinit_slot_fill(int mode, unsigned slot) {
    return mode == SINIT_MEASURE ? sinit_pattern : mode == SINIT_CROSS && slot != 1u ? sinit_pattern : 0u;
}
static int sinit_arm(int mode, unsigned slot, unsigned cats, unsigned skip, unsigned pattern) {
    if (sinit_armed) {
        return stats.active && mode == sinit_mode; /* identical rerun after a loading-UI reload */
    }
    if (mode < SINIT_ZERO || mode > SINIT_VERIFY) {
        sinit_stage = "mode";
        return 0;
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if (sinit_call_state(i) != 0) {
            sinit_stage = "site";
            return 0;
        }
    }
    if (!sinit_pins_ok()) {
        sinit_stage = "pins";
        return 0;
    }
    if (!sinit_page) {
        sinit_page = sinit_alloc_near();
    }
    if (!sinit_page) {
        sinit_stage = "memory";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(sinit_page, SINIT_PAGE_BYTES, PAGE_READWRITE, &old)) {
        sinit_stage = "page";
        return 0;
    }
    const size_t n = sinit_write_page(sinit_page, sinit_page);
    if (!VirtualProtect(sinit_page, SINIT_PAGE_BYTES, PAGE_EXECUTE_READ, &ignored)) {
        sinit_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), sinit_page, n);
    if (!sinit_unwind_added) {
        sinit_unwind_entry.BeginAddress = SINIT_ALLOC_STUB;
        sinit_unwind_entry.EndAddress =
                SINIT_ALLOC_STUB + (DWORD)sinit_write_alloc_stub((unsigned char[96]){0}, NULL, NULL);
        sinit_unwind_entry.UnwindData = SINIT_UNWIND;
        if (!RtlAddFunctionTable(&sinit_unwind_entry, 1, (DWORD64)(uintptr_t)sinit_page)) {
            sinit_stage = "unwind";
            return 0;
        }
        sinit_unwind_added = 1;
    }
    sinit_pattern = (unsigned char)(pattern >= 1u && pattern <= 255u ? pattern : SINIT_MEASURE_FILL);
    sinit_mode = mode;
    sinit_fill_byte = sinit_slot_fill(mode, slot);
    sinit_cat_mask = cats & 0xffu;
    sinit_skip_mask = skip & 0xffu;
    for (unsigned c = 0; c < SINIT_CATS; c++) {
        sinit_fills[c] = 0;
    }
    sinit_bytes = 0;
    sinit_count = 0;
    sinit_last_count = sinit_last_bytes = sinit_peak_fills = sinit_peak_bytes = 0;
    sinit_first_fills = 0;
    sinit_ticked = 0;
    sinit_allocs = sinit_other = sinit_inplace = 0;
    memset((void *)sinit_site_allocs, 0, sizeof(sinit_site_allocs));
    memset((void *)sinit_site_other, 0, sizeof(sinit_site_other));
    memset((void *)sinit_site_first_other, 0, sizeof(sinit_site_first_other));
    sinit_unknown = sinit_failures = 0;
    sinit_pending_n = 0;
    sinit_rows_n = sinit_measured = 0;
    memset((void *)sinit_site_seen, 0, sizeof(sinit_site_seen));
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if (!sinit_on(i)) {
            continue;
        }
        if (sinit_sites[i].alloc) {
            if (!sinit_swap_at(sinit_sites[i].alloc, X4P(SINIT_ALLOCATOR), sinit_thunk(i))) {
                sinit_restore();
                sinit_stage = "cas";
                return 0;
            }
            sinit_installed[i] |= 1u;
        } else {
            if (!sinit_swap_at(sinit_sites[i].call, X4P(sinit_sites[i].ctor), sinit_page)) {
                sinit_restore();
                sinit_stage = "cas";
                return 0;
            }
            sinit_installed[i] |= 2u;
        }
    }
    if (!tow_arm(slot)) {
        sinit_restore();
        sinit_stage = "tow";
        return 0;
    }
    if (!pickup_arm()) {
        sinit_restore();
        sinit_stage = "pickup";
        return 0;
    }
    if (!nset_arm(slot)) {
        sinit_restore();
        sinit_stage = "nset";
        return 0;
    }
    sinit_armed = 1;
    sinit_restored = 0;
    sinit_stage = "armed";
    return 1;
}
static int sinit_owned(void) {
    if (!sinit_armed) {
        return 1;
    }
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        if (sinit_call_state(i) != (sinit_on(i) ? 1 : 0)) {
            return 0;
        }
    }
    return sinit_page_owned() && tow_owned() && pickup_owned() && nset_owned();
}
/* Main-thread tick check; any failure stops the gate with reason 254. */
static int sinit_check(void) {
    tow_tick();
    if (SINIT_OWNED_DUE && !sinit_owned()) {
        sinit_stage = "site_changed";
        InterlockedIncrement64(&sinit_failures);
        return 0;
    }
    for (unsigned k = 0; k < SINIT_CHECK_PER_TICK; k++) {
        const unsigned i = sinit_check_at++ % SINIT_SITES;
        if (!sinit_pin_ok(i)) {
            sinit_stage = "block_changed";
            InterlockedIncrement64(&sinit_failures);
            return 0;
        }
    }
    {
        const LONG64 c = sinit_count, b = sinit_bytes;
        if (!sinit_ticked) {
            sinit_ticked = 1;
            sinit_first_fills = c;
        } else {
            if (c - sinit_last_count > sinit_peak_fills) {
                sinit_peak_fills = c - sinit_last_count;
            }
            if (b - sinit_last_bytes > sinit_peak_bytes) {
                sinit_peak_bytes = b - sinit_last_bytes;
            }
        }
        sinit_last_count = c;
        sinit_last_bytes = b;
    }
    if (sinit_mode == SINIT_MEASURE) {
        sinit_measure_tick();
    }
    return 1;
}

/* ---- Original-byte view (core/gate.c fp_patch_view) ---- */

/* The original-byte view for other modules' pins and read_local (core/gate.c fp_patch_view): our bytes are
 * the rel32 of a site's allocation call (bit 0) or of its constructor call (bit 1, in place); both lie in the
 * site's window, which ends at call+5 and is at most 255 bytes long. */
static int sinit_patched(unsigned i, unsigned k, uint32_t *at, int32_t *original) {
    if (!(sinit_installed[i] & (1u << k))) {
        return 0;
    }
    if (k == 0) {
        if (!sinit_sites[i].alloc) {
            return 0;
        }
        *at = sinit_sites[i].alloc + 1;
        *original = X4D(SINIT_ALLOCATOR, sinit_sites[i].alloc + 5u);
    } else {
        *at = sinit_sites[i].call + 1;
        *original = X4D(sinit_sites[i].ctor, sinit_sites[i].call + 5u);
    }
    return 1;
}
/* The first site whose window can reach s or later. */
static unsigned sinit_first_near(const unsigned char *s) {
    const uint32_t lo = (uint32_t)(s < X4P(5) ? 0 : X4R(s) - 5);
    unsigned a = 0, b = SINIT_SITES;
    while (a < b) {
        const unsigned m = (a + b) / 2;
        if (sinit_sites[m].call < lo) {
            a = m + 1;
        } else {
            b = m;
        }
    }
    return a;
}
static int sinit_overlaps(const void *source, size_t bytes) {
    if (!sinit_armed && !sinit_restored) {
        return 0;
    }
    const unsigned char *s = source;
    if (s + bytes <= image || s >= X4P(X4_RVA_IMAGE_END)) {
        return 0;
    }
    const uint32_t hi = (uint32_t)(X4R(s) + bytes) + 256u;
    for (unsigned i = sinit_first_near(s); i < SINIT_SITES && sinit_sites[i].call < hi; i++) {
        for (unsigned k = 0; k < 2; k++) {
            uint32_t at;
            int32_t o;
            if (!sinit_patched(i, k, &at, &o)) {
                continue;
            }
            const unsigned char *p = X4P(at);
            if (p < s + bytes && p + 4 > s) {
                return 1;
            }
        }
    }
    return nset_overlaps(s, bytes);
}
static void sinit_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!sinit_overlaps(source, bytes)) {
        return;
    }
    const unsigned char *s = source;
    const uint32_t hi = (uint32_t)(X4R(s) + bytes) + 256u;
    for (unsigned i = sinit_first_near(s); i < SINIT_SITES && sinit_sites[i].call < hi; i++) {
        for (unsigned k = 0; k < 2; k++) {
            uint32_t at;
            int32_t o;
            if (!sinit_patched(i, k, &at, &o)) {
                continue;
            }
            unsigned char orig[4];
            memcpy(orig, &o, 4);
            for (unsigned j = 0; j < 4; j++) {
                const unsigned char *p = X4P(at) + j;
                if (p >= s && p < s + bytes) {
                    ((unsigned char *)copy)[p - s] = orig[j];
                }
            }
        }
    }
    nset_unpatch_copy(s, copy, bytes);
}

/* ---- Status and rows ---- */

static const char *sinit_mode_name(int mode) {
    return mode == SINIT_MEASURE  ? "measure"
           : mode == SINIT_CROSS  ? "cross"
           : mode == SINIT_VERIFY ? "verify"
           : mode == SINIT_ZERO   ? "zero"
                                  : "off";
}
static int sinit_status(char *out, size_t cap) {
    unsigned on = 0, other = 0;
    for (unsigned i = 0; i < SINIT_SITES; i++) {
        on += sinit_installed[i] == (sinit_sites[i].alloc ? 1u : 2u);
        other += sinit_site_other[i] > 0;
    }
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", sinit_armed);
    status_text(&row, "mode", sinit_mode_name(sinit_mode));
    status_hex_digits(&row, "fill", sinit_fill_byte, 2);
    status_hex_digits(&row, "cats", sinit_cat_mask, 2);
    status_hex_digits(&row, "skip", sinit_skip_mask, 2);
    status_key(&row, "sites");
    status_append_uint(&row, on);
    status_append_text(&row, "/");
    status_append_uint(&row, SINIT_SITES);
    for (unsigned c = 0; c < SINIT_CATS && status_fits(&row); c++) {
        status_key(&row, sinit_cat_names[c]);
        status_append_i64(&row, sinit_fills[c]);
    }
    status_i64(&row, "bytes", sinit_bytes);
    status_i64(&row, "load", sinit_first_fills);
    status_key(&row, "peak_tick");
    status_append_i64(&row, sinit_peak_fills);
    status_append_text(&row, "/");
    status_append_i64(&row, sinit_peak_bytes);
    status_i64(&row, "allocated", sinit_allocs);
    status_i64(&row, "other_size", sinit_other);
    status_uint(&row, "other_sites", other);
    status_i64(&row, "inplace", sinit_inplace);
    status_i64(&row, "unknown", sinit_unknown);
    status_uint(&row, "measured", sinit_rows_n);
    status_int(&row, "restored", sinit_restored);
    status_text(&row, "stage", sinit_stage);
    status_i64(&row, "failures", sinit_failures);
    status_int(&row, "tow", tow_on);
    status_i64(&row, "tow_starts", tow_starts);
    status_i64(&row, "tow_spaces", tow_spaces);
    status_i64(&row, "tow_boxes", tow_boxes);
    status_i64(&row, "tow_differ", tow_differ);
    status_i64(&row, "tow_asked", tow_asked);
    status_i64(&row, "tow_kept", tow_kept);
    status_i64(&row, "tow_early", tow_early);
    status_i64(&row, "tow_clock", tow_clock);
    status_i64(&row, "tow_read", tow_read);
    status_i64(&row, "tow_idle", tow_idle);
    status_int(&row, "pickup", pickup_on);
    status_i64(&row, "pickup_asked", pickup_asked);
    status_i64(&row, "pickup_path", pickup_path);
    status_i64(&row, "pickup_sum", pickup_sum);
    status_i64(&row, "pickup_apart", pickup_apart);
    status_i64(&row, "pickup_apart_mm", pickup_apart_mm);
    status_i64(&row, "pickup_gone", pickup_gone);
    status_i64(&row, "pickup_failed", pickup_failed);
    status_i64(&row, "pickup_other", pickup_other);
    return status_end(&row);
}
/* A site's counts, for SOLVER_INIT_SITE rows: "" for a site nothing called yet; -1 past the last site. */
static int sinit_site_text(unsigned i, char *out, size_t cap) {
    if (i >= SINIT_SITES) {
        return -1;
    }
    if (!sinit_site_allocs[i] && !sinit_site_other[i]) {
        if (cap) {
            out[0] = 0;
        }
        return 0;
    }
    status_row row = status_begin(out, cap);
    status_hex(&row, "call", sinit_sites[i].call);
    status_hex(&row, "alloc", sinit_sites[i].alloc);
    status_hex(&row, "ctor", sinit_sites[i].ctor);
    status_text(&row, "cat", sinit_cat_names[sinit_sites[i].cat < SINIT_CATS ? sinit_sites[i].cat : 0]);
    status_hex(&row, "size", sinit_sites[i].size);
    status_int(&row, "allocated", sinit_site_allocs[i]);
    status_int(&row, "other_size", sinit_site_other[i]);
    status_i64(&row, "first_other_tick", (long long)sinit_site_first_other[i] - 1);
    return status_end(&row);
}
/* 'measure' rows: "tick=T call=RVA ctor=RVA cat=NAME size=N unset=U ranges=+off:len,..." */
static int sinit_row_text(unsigned index, char *out, size_t cap) {
    if (index >= sinit_rows_n) {
        return 0;
    }
    const sinit_row_t *r = &sinit_rows[index];
    const unsigned i = r->site;
    status_row row = status_begin(out, cap);
    status_u64(&row, "tick", r->tick);
    status_hex(&row, "call", sinit_sites[i].call);
    status_hex(&row, "ctor", sinit_sites[i].ctor);
    status_text(&row, "cat", sinit_cat_names[sinit_sites[i].cat < SINIT_CATS ? sinit_sites[i].cat : 0]);
    status_hex(&row, "size", r->size);
    status_uint(&row, "unset", r->unset);
    status_key(&row, "ranges");
    for (unsigned k = 0; k < r->ranges && k < 8 && status_fits(&row); k++) {
        status_append_text(&row, k ? "," : "");
        status_append_text(&row, "+");
        status_append_hex(&row, r->range_at[k]);
        status_append_text(&row, ":");
        status_append_hex(&row, r->range_len[k]);
    }
    if (r->ranges > 8) {
        status_append_text(&row, ",+");
        status_append_uint(&row, r->ranges - 8);
        status_word(&row, "more");
    }
    return status_end(&row);
}
#else
#include "determinism/flight/solver_init/rust.h"
#endif
