#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: SOLVER, PCSV and BULLET (version 10). Included by session/join/join_world.h only. */

/* ---- SOLVER and BULLET (version 10) ---- */

/* the C twin's only */
/* SOLVER: the Agent's motion solver, a flat block of JPM controllers with a fixed-step clock, which the save
 * does not hold. The record is the whole block with its pointers made relative; the joiner gets a solver from
 * X4's own prepare call when it has none, and overwrites it. BULLET: every live bullet, compared at the
 * admission. */
#define JOIN_SOLVER_PREPARE 0xe95fb0u
#define JOIN_ZONE_VTABLE 0x2b66080u /* U::Zone */
#define JOIN_BULLET_VTABLE 0x2c42ac8u /* U::Bullet */
#define JOIN_BULLET_SHOOTER 0x2a0u
/* its linear movement controller (0xb0 bytes; of a static or beam one the first 0x60 are read) */
#define JOIN_BULLET_LINEAR 0x2c3f7c0u
#define JOIN_BULLET_SCALE 0x2c3f258u /* of a beam: the length that grows, around the beam's own controller */
#define JOIN_BULLET_SWEEP 0x2ab0ea0u /* the beam's own: it turns the beam over its life */
/* the C twin's only */
#define JOIN_CHILDREN 0xf0u /* a component's children vector {begin, end} of view 0 */
#define JOIN_VIEW_STRIDE 0x80u
/* the radar worker's mapped bounds buffer the update compares with (JOIN_GRAVB) */
#define JOIN_GRAVB_READ 0x38f5260u
#define JOIN_GRAVB_WRITE 0x2f4b99cu /* and the one it writes */
#define JOIN_VIEW_INDEX 0x38f4eb4u /* g_ComponentViewCacheIndex: the view the main thread reads */
/* the C twin's only */
#define JOIN_CHILDREN_MAX 4000000u
/* U::Macro; its name is an MSVC string (determinism/scripts/radar/gravidar_round_robin.h) */
#define JOIN_MACRO_VTABLE 0x2ba5430u
#define JOIN_PARENT 0x70u /* a component's parent (the census's parent field, session/world_hash.h) */
/* in Rust: session/join/join_world/state.rs */
static uint32_t join_solver_dormant;
static join_solver_rec join_solver_scratch;
static join_bullet_rec join_bullet_scratch;
/* in Rust: session/join/join_world/solver_capture.rs */
/* Every qword of data that points into [self, self+n) as its offset, into the image as its 9.00 RVA: X4
 * of another shop lays the same table at another place, so the sender's own RVA is one of its own only.
 * list: their (offset/8)<<1 | image, in offset order. Returns the count, cap+1 when they do not fit,
 * cap+2 at a place the map does not know (the data past that point stays raw). Without a list: only
 * normalized, an unknown place as X4_NO_RVA. words: a bit for each qword that is to be looked at
 * (join_solver_addresses); NULL: all. */
static uint32_t join_relative(unsigned char *data, size_t n, uintptr_t self, uint32_t *list, uint32_t cap,
                              const uint64_t *words) {
    uint32_t count = 0;
    for (size_t at = 0; at + 8u <= n; at += 8) {
        if (words) {
            const uint64_t left = words[at / 512u] >> (at / 8u % 64u);
            if (!left) {
                at |= 504u; /* none in the rest of its block */
                continue;
            }
            at += 8u * (size_t)__builtin_ctzll(left);
        }
        uint64_t q;
        memcpy(&q, data + at, 8);
        uint32_t in_image = 0;
        if (q >= self && q < self + n) {
            q -= self;
        } else if (q >= (uintptr_t)image && q < (uintptr_t)X4P(JOIN_FLIGHT_IMAGE)) {
            q = X4R(q);
            in_image = 1;
            if (list && q == X4_NO_RVA) {
                return cap + 2u;
            }
        } else {
            continue;
        }
        if (list) {
            if (count == cap) {
                return cap + 1u;
            }
            list[count] = (uint32_t)(at / 8u) << 1 | in_image;
        }
        ++count;
        memcpy(data + at, &q, 8);
    }
    return count;
}
static int join_solver_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_solver_rec *)a)->portable, y = ((const join_solver_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* in Rust: session/join/join_world/shapes_census.rs */
static int join_bullet_cmp(const void *a, const void *b) {
    const join_bullet_rec *x = a, *y = b;
    if (x->zone != y->zone) {
        return x->zone < y->zone ? -1 : 1;
    }
    return x->position < y->position ? -1 : x->position > y->position;
}
/* in Rust: session/join/join_world/shapes_census.rs */
/* SOLVER by portable ID; known flags, its pointer list in offset order with each value in range, the rest of
 * the list 0. */
static int join_solver_shape(const join_solver_rec *s, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        const join_solver_rec *r = &s[i];
        if (!r->portable || (i && r->portable <= s[i - 1].portable) || (r->flags & ~7u) || r->reserved ||
            r->pointers > JOIN_SOLVER_POINTERS ||
            ((r->flags & (JOIN_SOLVER_OVERFLOW | JOIN_SOLVER_UNKNOWN)) && r->pointers)) {
            return 0;
        }
        for (uint32_t k = 0; k < JOIN_SOLVER_POINTERS; k++) {
            const uint32_t e = r->pointer[k];
            if (k >= r->pointers) {
                if (e) {
                    return 0;
                }
                continue;
            }
            const uint32_t at = (e >> 1) * 8u;
            uint64_t q;
            if (at + 8u > JOIN_SOLVER_BYTES || (k && (e >> 1) <= (r->pointer[k - 1] >> 1))) {
                return 0;
            }
            memcpy(&q, r->data + at, 8);
            if (q >= ((e & 1u) ? (uint64_t)JOIN_FLIGHT_IMAGE : (uint64_t)JOIN_SOLVER_BYTES)) {
                return 0;
            }
        }
    }
    return 1;
}
/* in Rust: session/join/join_world/shapes_census.rs */
/* BULLET by (zone, position), index counting each zone's bullets; known flags; a shooter only without its
 * bit; a macro name of printable characters, 0 behind it, none with its bit. */
static int join_bullet_shape(const join_bullet_rec *s, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        const join_bullet_rec *r = &s[i];
        const int same = i && r->zone == s[i - 1].zone;
        size_t length = 0;
        if (!r->zone || (i && join_bullet_cmp(&s[i - 1], r) >= 0) ||
            r->index != (same ? s[i - 1].index + 1u : 0u) || (r->flags & ~15u) ||
            ((r->flags & JOIN_BULLET_NO_SHOOTER) && r->shooter) ||
            ((r->flags & JOIN_BULLET_NO_MOTION) && r->motion_kind) ||
            ((r->flags & JOIN_BULLET_BEAM) && r->motion_kind != JOIN_BULLET_SCALE)) {
            return 0;
        }
        while (length < JOIN_BULLET_MACRO && r->macro[length]) {
            if (r->macro[length] < 33 || r->macro[length] > 126) {
                return 0;
            }
            ++length;
        }
        if (length == JOIN_BULLET_MACRO || !length != !!(r->flags & JOIN_BULLET_NO_MACRO)) {
            return 0;
        }
        for (size_t k = length; k < JOIN_BULLET_MACRO; k++) {
            if (r->macro[k]) {
                return 0;
            }
        }
    }
    return 1;
}
/* Version 12: a solver qword that is an address of the session's own memory means nothing in another process.
 * The saver marks it JOIN_SOLVER_HEAP and the joiner keeps its own value there. A qword that only looks like
 * an address is not mapped and rides as it is. */
#define JOIN_SOLVER_HEAP 0x8000000000000007ull
/* the C twin's only */
#define JOIN_HEAPISH(q) ((q) >= 0x100000000ull && (q) < 0x800000000000ull && !((q) & 7u))
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_mapped_lo, join_mapped_hi; /* the last committed region found (one solver's capture) */
static int join_mapped_os(uint64_t q) {
    if (q >= join_mapped_lo && q < join_mapped_hi) {
#ifdef JW_PLANT_R6CACHE
        return 0;
#else
        return 1;
#endif
    }
    MEMORY_BASIC_INFORMATION m;
    if (!VirtualQuery((const void *)(uintptr_t)q, &m, sizeof(m)) || m.State != MEM_COMMIT || !m.Protect ||
        (m.Protect & (PAGE_NOACCESS | PAGE_GUARD))) {
        return 0;
    }
    join_mapped_lo = (uintptr_t)m.BaseAddress;
    join_mapped_hi = join_mapped_lo + m.RegionSize;
    return 1;
}
static int (*join_mapped)(uint64_t) = join_mapped_os;
/* Under Wine the process's heap lies below 4 GiB too, so a Wine saver also marks a low qword that can be a
 * block's address in committed private memory of this process (not an image or a file view). A Windows saver
 * keeps the old rule: a float over a zero high word is a value there. join_low_heap: -1 not asked yet. */
static int join_low_heap = -1;
static int join_low_heap_on(void) {
    if (join_low_heap < 0) {
        HMODULE nt = GetModuleHandleW(L"ntdll.dll");
        join_low_heap = nt && GetProcAddress(nt, "wine_get_version") ? 1 : 0;
    }
#ifdef JW_PLANT_R6WINE
    return !join_low_heap;
#else
    return join_low_heap;
#endif
}
static uint64_t join_private_lo,
        join_private_hi; /* the last committed private region found below 4 GiB (one solver's capture) */
static int join_mapped_private_os(uint64_t q) {
    if (q >= join_private_lo && q < join_private_hi) {
        return 1;
    }
    MEMORY_BASIC_INFORMATION m;
    if (!VirtualQuery((const void *)(uintptr_t)q, &m, sizeof(m)) || m.State != MEM_COMMIT ||
        m.Type != MEM_PRIVATE || !m.Protect || (m.Protect & (PAGE_NOACCESS | PAGE_GUARD))) {
        return 0;
    }
#ifdef JW_PLANT_R6PRIVATE
    return 0;
#endif
    join_private_lo = (uintptr_t)m.BaseAddress;
    join_private_hi = join_private_lo + m.RegionSize;
    return 1;
}
static int (*join_mapped_low)(uint64_t) = join_mapped_private_os;
/* in Rust: session/join/join_world/solver_capture.rs */
/* A low qword that can be a heap block's address: 8-aligned, 64 KiB .. 4 GiB, not 64 KiB-aligned (a block
 * lies behind its segment's or heap's header) and not packed flags (every byte 0 or 1). */
static int join_low_heapish(uint64_t q) {
    if (q < 0x10000u || q >= 0x100000000ull || (q & 7u) || !(q & 0xffffu)) {
        return 0;
    }
    for (uint64_t v = q; v; v >>= 8) {
        if ((v & 0xffu) > 1u) {
            return 1;
        }
    }
    return 0;
}
/* The solver block's addresses of other memory: the lists {begin, end, capacity} of its axes, two an axis. X4 builds
 * motions of three axes at +0x6a00, +0xb800 and +0x12cd0 and of one axis at +0x3e0, +0x42e8, +0x105e0 and +0x17ad0, and
 * more axes in the first six: 94 lists (the Rust twin says by what they are known). X4 keeps the roots of a curve there,
 * and empties the list before each search: no state, and each PC's own, there or not. So all their words are marked,
 * whatever they are. A bit for each of these words. */
#define JOIN_SOLVER_BLOCKS ((JOIN_SOLVER_BYTES + 511u) / 512u)
static void join_solver_listed(uint64_t words[JOIN_SOLVER_BLOCKS]) {
    static const struct {
        uint32_t axis, axes, apart;
    } first[21] = {{0x420u, 1u, 0x4f0u},   {0xb30u, 1u, 0x4f0u},   {0x1bd8u, 3u, 0x4f0u},  {0x3050u, 3u, 0x4f0u},
                   {0x4328u, 1u, 0x4f0u},  {0x4a38u, 1u, 0x4f0u},  {0x5890u, 3u, 0x4f0u},  {0x6a50u, 3u, 0x4f0u},
                   {0x7ed0u, 3u, 0x4f0u},  {0xa2f0u, 3u, 0x708u},  {0xb850u, 3u, 0x4f0u},  {0xccd0u, 3u, 0x4f0u},
                   {0xf0f0u, 3u, 0x708u},  {0x10620u, 1u, 0x4f0u}, {0x10d30u, 1u, 0x4f0u}, {0x11b60u, 3u, 0x4f0u},
                   {0x12d20u, 3u, 0x4f0u}, {0x141a0u, 3u, 0x4f0u}, {0x165c0u, 3u, 0x708u}, {0x17b10u, 1u, 0x4f0u},
                   {0x18220u, 1u, 0x4f0u}};
    for (unsigned k = 0; k < 21u; k++) {
        for (unsigned axis = 0; axis < first[k].axes; axis++) {
            for (unsigned n = 0; n < 6u; n++) { /* {begin, end, capacity} of both */
                const uint32_t word =
                        (first[k].axis + axis * first[k].apart + 0x2f8u + n / 3u * 0x1b0u) / 8u + n % 3u;
                words[word / 64u] |= 1ull << (word % 64u);
            }
        }
    }
}
/* What the first controller keeps of the curve a ship flew along last: where X4's model has that curve and the next one, two
 * addresses; the path it made of them, a list; and what it knows of that path, another. Why they are no state, and when the path
 * is one: the Rust twin. A bit for each of these words, those of the path only where the model, `kind`, flies no curve. */
#define JOIN_SOLVER_CURVE 0x1750u
#define JOIN_SOLVER_PATH 0x1770u
#define JOIN_SOLVER_KNOWN 0x17a8u
static void join_solver_curved(uint64_t words[JOIN_SOLVER_BLOCKS], uint32_t kind) {
    static const uint32_t own[8] = {JOIN_SOLVER_CURVE,      JOIN_SOLVER_CURVE + 8u, JOIN_SOLVER_KNOWN,
                                    JOIN_SOLVER_KNOWN + 8u, JOIN_SOLVER_KNOWN + 16u, JOIN_SOLVER_PATH,
                                    JOIN_SOLVER_PATH + 8u,  JOIN_SOLVER_PATH + 16u};
    for (unsigned n = 0; n < (kind == JOIN_SPLINE_VTABLE ? 5u : 8u); n++) {
        words[own[n] / 512u] |= 1ull << (own[n] / 8u % 64u);
    }
}
static void join_solver_span(uint64_t words[JOIN_SOLVER_BLOCKS], uint32_t from, uint32_t to) {
    for (; from < to; from += 8u) {
        words[from / 512u] |= 1ull << (from / 8u % 64u);
    }
}
/* The places where X4 keeps numbers and nothing else: its motions, but for their classes, their pointers to themselves and the
 * lists. What stands there is told as the number it is, whatever it looks like. Why, and how it is known: the Rust twin. A bit
 * for each of these words. */
static const uint64_t *join_solver_numbers(void) {
    static const uint32_t one[4] = {0x3e0u, 0x42e8u, 0x105e0u, 0x17ad0u}, three[3] = {0x6a00u, 0xb800u, 0x12cd0u},
                          more[4] = {0x1b98u, 0x3010u, 0x5850u, 0x11b20u},
                          of_one[3][2] = {{0x10u, 0x710u}, {0x718u, 0x12c0u}, {0x12c8u, 0x1370u}},
                          of_three[6][2] = {{0x10u, 0x1480u},   {0x1488u, 0x36c8u}, {0x36d0u, 0x3848u},
                                            {0x38c0u, 0x3fc0u}, {0x3fc8u, 0x46c8u}, {0x46d0u, 0x4dd0u}};
    static uint64_t words[JOIN_SOLVER_BLOCKS];
    static int is_made;
    if (!is_made) {
        uint64_t listed[JOIN_SOLVER_BLOCKS] = {0};
        for (unsigned n = 0; n < 12u; n++) {
            join_solver_span(words, one[n / 3u] + of_one[n % 3u][0], one[n / 3u] + of_one[n % 3u][1]);
        }
        for (unsigned n = 0; n < 18u; n++) {
            join_solver_span(words, three[n / 6u] + of_three[n % 6u][0], three[n / 6u] + of_three[n % 6u][1]);
        }
        for (unsigned n = 0; n < 4u; n++) {
            join_solver_span(words, more[n], more[n] + 0x1008u);
        }
        join_solver_listed(listed);
        for (unsigned block = 0; block < JOIN_SOLVER_BLOCKS; block++) {
            words[block] &= ~listed[block];
        }
        is_made = 1;
    }
    return words;
}
/* Since the start, as the Rust twin counts them: words in no list that are marked, and where the last one stood; solvers with the
 * address of a curve, and those where this process has no memory there any more; numbers that look like an address of ours. */
static struct {
    uint64_t strays, stray_at, curves, gone, numbers;
} join_solver_met;
static void join_solver_meet(uint32_t at, uint64_t q, int own, int is_listed) {
    if (own && !is_listed && at - JOIN_SOLVER_PATH >= 24u) {
        join_solver_met.strays++;
        join_solver_met.stray_at = at;
    }
    if (at == JOIN_SOLVER_CURVE && q) {
        join_solver_met.curves++;
        join_solver_met.gone += !own;
    }
}
/* A bit for each qword of a solver that can be an address: above 0 and in the process's own half, where X4's image
 * and every heap lie. Most of a solver are zeros and double floats, which are neither. Each of its 12,780 qwords was
 * asked for its place in the 94 lists before. */
static void join_solver_addresses(const unsigned char *data, uint64_t words[JOIN_SOLVER_BLOCKS]) {
    for (size_t at = 0; at + 8u <= JOIN_SOLVER_BYTES; at += 8) {
        uint64_t q;
        memcpy(&q, data + at, 8);
        words[at / 512u] |= (uint64_t)(q - 1u < 0x7fffffffffffull) << (at / 8u % 64u);
    }
}
/* Two small numbers (each below 64 Ki: a pair of turn counters) or packed flags (every byte 0 or 1) that read
 * as an address above 4 GiB: (0, 1) is 0x100000000, and memory may lie there. Such a word outside the lists is
 * the ship's state and rides as it is; marked, the joiner kept its own counters. */
static int join_solver_number(uint64_t q) {
    return (!(q & 0xffff0000u) && !(q >> 48)) || !(q & 0xfefefefefefefefeull);
}
/* This process has memory at q; below 4 GiB only where `low`. */
static int join_solver_ours(uint64_t q, int low) {
    return (JOIN_HEAPISH(q) && join_mapped(q)) || (low && join_low_heapish(q) && join_mapped_low(q));
}
/* No number (join_solver_numbers) stays in `words`; those that would have been marked are counted. */
static void join_solver_leave_numbers(const unsigned char *data, uint64_t words[JOIN_SOLVER_BLOCKS], int low) {
    const uint64_t *const numbers = join_solver_numbers();
    for (unsigned block = 0; block < JOIN_SOLVER_BLOCKS; block++) {
        for (uint64_t left = words[block] & numbers[block]; left; left &= left - 1u) {
            uint64_t q;
            memcpy(&q, data + 512u * block + 8u * (unsigned)__builtin_ctzll(left), 8);
            join_solver_met.numbers += !(JOIN_HEAPISH(q) && join_solver_number(q)) && join_solver_ours(q, low);
        }
        words[block] &= ~numbers[block];
    }
}
/* A solver block's bytes into r: its pointers into itself or the image made relative and listed, every
 * address of this process's memory marked JOIN_SOLVER_HEAP (version 12; below 4 GiB too under Wine);
 * JOIN_SOLVER_OVERFLOW and the bytes raw when the list does not fit, JOIN_SOLVER_UNKNOWN when it names
 * a place of X4 the map does not know. solver_mapped counts the addresses, not the empty words of the
 * axis lists and of the curve, which are marked, too; r->kind is the ship's model. What stands where X4 keeps
 * numbers (join_solver_numbers) rides as it is. 0: unreadable. */
static int join_solver_fill(join_solver_rec *r, const unsigned char *solver) {
    if (!join_read(solver, r->data, JOIN_SOLVER_BYTES)) {
        return 0;
    }
    uint64_t words[JOIN_SOLVER_BLOCKS] = {0}, listed[JOIN_SOLVER_BLOCKS] = {0};
    join_solver_addresses(r->data, words);
    join_mapped_lo = join_mapped_hi = join_private_lo = join_private_hi = 0;
    const int low = join_low_heap_on();
    join_solver_leave_numbers(r->data, words, low);
    const uint32_t count = join_relative(r->data, JOIN_SOLVER_BYTES, (uintptr_t)solver, r->pointer,
                                         JOIN_SOLVER_POINTERS, words);
    if (count > JOIN_SOLVER_POINTERS) {
        const int unknown = count > JOIN_SOLVER_POINTERS + 1u;
        r->flags |= unknown ? JOIN_SOLVER_UNKNOWN : JOIN_SOLVER_OVERFLOW;
        join_cap.solver_unknown += (uint32_t)unknown;
        memset(r->pointer, 0, sizeof(r->pointer));
        join_read(solver, r->data, JOIN_SOLVER_BYTES);
    } else {
        r->pointers = count;
        join_solver_listed(listed);
        join_solver_curved(listed, r->kind);
        for (uint32_t k = 0; k < count; k++) { /* an offset or an RVA now, not an address */
            const uint32_t word = r->pointer[k] >> 1;
            words[word / 64u] &= ~(1ull << (word % 64u));
            listed[word / 64u] &= ~(1ull << (word % 64u));
        }
        for (unsigned block = 0; block < JOIN_SOLVER_BLOCKS; block++) {
            for (uint64_t left = words[block] | listed[block]; left; left &= left - 1u) {
                const unsigned bit = (unsigned)__builtin_ctzll(left), at = 512u * block + 8u * bit;
                const int is_listed = (int)(listed[block] >> bit & 1u);
                uint64_t q;
                memcpy(&q, r->data + at, 8);
                if (JOIN_HEAPISH(q) && join_solver_number(q) && !is_listed) {
                    continue;
                }
                const int own = join_solver_ours(q, low);
                join_solver_meet(at, q, own, is_listed);
                if (own || is_listed) {
                    q = JOIN_SOLVER_HEAP;
                    memcpy(r->data + at, &q, 8);
                    join_cap.solver_mapped += own != 0;
                }
            }
        }
    }
    return 1;
}
/* The Agent's solver at T into SOLVER (none: nothing). A dormant one (a linear model's) only up to the cap. 0
 * with join_fault. */
static int join_capture_solver(join_tables *t, const unsigned char *agent, uint64_t runtime,
                               uint64_t portable, uint32_t kind, uint32_t *cap) {
    unsigned char *solver = NULL;
    if (!join_read(agent + JOIN_AGENT_SOLVER, &solver, 8)) {
        return join_note("solver,id=%llx,check=agent", (unsigned long long)portable);
    }
    if (!solver) {
        return 1;
    }
    const int active = kind == JOIN_STEER_VTABLE || kind == JOIN_SPLINE_VTABLE;
    if (!active && join_solver_dormant >= JOIN_SOLVER_DORMANT) {
        ++join_cap.solver_over;
        return 1;
    }
    join_solver_rec *r = &join_solver_scratch;
    memset(r, 0, offsetof(join_solver_rec, data)); /* the block is read whole, or not at all */
    r->portable = portable;
    r->kind = kind;
    r->flags = active ? JOIN_SOLVER_ACTIVE : 0u;
    if (!join_solver_fill(r, solver)) {
        return join_note("solver,id=%llx,check=data", (unsigned long long)portable);
    }
    if (!JOIN_PUSH(t->solver, t->nsolver, *cap, *r)) {
        return join_note("memory");
    }
    if (active) {
        join_t1x_add(runtime, portable);
    } else {
        ++join_solver_dormant;
    }
    return 1;
}

/* ---- PCSV: the PlayerControllers' motion solvers ---- */

/* PCSV (native_gate_join_pcsv): a PlayerController steps its own motion solver, the same JPM block an Agent
 * keeps, and the save does not hold it. Captured as SOLVER keeps an Agent's, by the ship's portable ID; with
 * the switch the admission writes it into the joiner's controller of the same ship. Status
 * pcsv=on:written:equal:missing:shape. */
#define JOIN_PCSV_AT 0x3b0u
/* in Rust: session/join/join_world/state.rs */
static int join_pcsv_on;
static uint32_t join_pcsv_capn;
static uint64_t join_pcsv_written, join_pcsv_equal, join_pcsv_missing, join_pcsv_shape;
/* in Rust: session/join/join_world/solver_capture.rs */
static int join_capture_pcsv(join_tables *t, const unsigned char *controller, uint64_t portable) {
    join_solver_rec *r = &join_solver_scratch;
    memset(r, 0, sizeof(*r));
    r->portable = portable;
    r->kind = PSLOT_VTABLE;
    if (!join_solver_fill(r, controller + JOIN_PCSV_AT)) {
        return join_note("pcsv,id=%llx,check=data", (unsigned long long)portable);
    }
    return JOIN_PUSH(t->pcsv, t->npcsv, join_pcsv_capn, *r) ? 1 : join_note("memory");
}
/* The ship's PlayerController (X4's or a slot's vtable copy), NULL for any other controller. */
static unsigned char *join_pcsv_controller(const unsigned char *object) {
    unsigned char *controller = NULL;
    uintptr_t vt = 0;
    if (!object || !join_read(object + JOIN_CONTROLLER, &controller, 8) || !controller ||
        !join_read(controller, &vt, 8)) {
        return NULL;
    }
    return pslot_canonical_vtable(vt) == (uintptr_t)X4P(PSLOT_VTABLE) ? controller : NULL;
}

/* ---- The BULLET capture ---- */

/* A bullet's macro name into out (0 filled); 0: not readable. */
static int join_bullet_macro(const unsigned char *bullet, char *out) {
    unsigned char *macro = NULL;
    uintptr_t vtable = 0;
    uint64_t length = 0, capacity = 0;
    const unsigned char *data;
    if (!join_read(bullet + 0x60, &macro, 8) || !macro || !join_read(macro, &vtable, 8) ||
        vtable != (uintptr_t)X4P(JOIN_MACRO_VTABLE) || !join_read(macro + 0x30, &length, 8) || !length ||
        length >= JOIN_BULLET_MACRO || !join_read(macro + 0x38, &capacity, 8) || capacity < length) {
        return 0;
    }
    data = macro + 0x20;
    if (capacity >= 16 && (!join_read(data, &data, 8) || !data)) {
        return 0;
    }
    if (!join_read(data, out, (size_t)length)) {
        memset(out, 0, JOIN_BULLET_MACRO);
        return 0;
    }
    for (uint64_t i = 0; i < length; i++) {
        if (out[i] < 33 || out[i] > 126) {
            memset(out, 0, JOIN_BULLET_MACRO);
            return 0;
        }
    }
    return 1;
}
/* A growing shot's motion behind its first 0x60 bytes: at last the length's start, value, growth and end,
 * before them the controller inside. A beam's own one at its own offsets (+0x60 the sweep's start, +0x80 the
 * wobble, the sweep's angle and its life), and the flag; of a shot that stands still (a railgun's) the place
 * and turn (x4/join/shot_growth.h). */
static uint32_t join_bullet_beam(const unsigned char *motion, unsigned char *out) {
    unsigned char *inner = NULL;
    uintptr_t vtable = 0;
    if (!join_read(motion + 0x60, out + 0x90, 8) || !join_read(motion + 0x98, out + 0x98, 8) ||
        !join_read(motion + 0xa8, out + 0xa0, 8) || !join_read(motion + 0xb8, out + 0xa8, 8) ||
        !join_read(motion + JOIN_BULLET_INNER, &inner, 8) || !inner || !join_read(inner, &vtable, 8)) {
        return 0;
    }
    shot_place_read(inner, vtable, out);
    if (vtable != (uintptr_t)X4P(JOIN_BULLET_SWEEP) || !join_read(inner + 0x60, out + 0x60, 8) ||
        !join_read(inner + 0x80, out + 0x80, 12)) {
        return 0;
    }
    return JOIN_BULLET_BEAM;
}
/* One bullet into BULLET; what cannot be read is counted in world_cap's last field and does not fail the
 * save. zone: its parent's key as BULLET names it; position: its registry slot (ID order, the same on every
 * client); index: set after the sort. */
static void join_capture_bullet(join_tables *t, unsigned char *child, uint32_t slot, uint32_t *cap) {
    unsigned char *motion = NULL, *parent = NULL;
    uintptr_t vtable = 0, shooter = 0;
    uint64_t id = 0, zone = 0;
    unsigned klass;
    join_bullet_rec *r = &join_bullet_scratch;
    memset(r, 0, sizeof(*r));
    if (!join_read(child, r->bullet, JOIN_BULLET_BYTES)) {
        ++join_cap.bullet_fault;
        return;
    }
    memcpy(&parent, r->bullet + JOIN_PARENT, 8);
    if (!parent || !join_read(parent + 8, &zone, 8) || !zone) {
        ++join_cap.bullet_fault;
        return;
    }
    r->zone = join_key(zone, &klass);
    if (!r->zone) {
        r->zone = zone | JOIN_BULLET_ZONE_RUNTIME;
        ++join_cap.bullet_unkeyed;
    }
    r->position = slot;
    memcpy(&shooter, r->bullet + JOIN_BULLET_SHOOTER, 8);
    if (shooter && join_read((void *)(shooter + 8u), &id, 8)) {
        r->shooter = join_route_portable(id, &r->flags, 0);
    } else if (!shooter) {
        r->flags |= JOIN_BULLET_NO_SHOOTER;
    }
    if (!join_bullet_macro(child, r->macro)) {
        r->flags |= JOIN_BULLET_NO_MACRO;
    }
    memcpy(&motion, r->bullet + JOIN_CONTROLLER, 8);
    if (!motion || !join_read(motion, &vtable, 8) || vtable < (uintptr_t)image ||
        vtable >= (uintptr_t)X4P(JOIN_FLIGHT_IMAGE)) {
        r->flags |= JOIN_BULLET_NO_MOTION;
    } else {
        const size_t bytes = vtable == (uintptr_t)X4P(JOIN_BULLET_LINEAR) ? JOIN_BULLET_MOTION : 0x60u;
        r->motion_kind = (uint32_t)(X4R(vtable));
        if (join_read(motion, r->motion, bytes)) {
            (void)join_relative(r->motion, bytes, (uintptr_t)motion, NULL, 0, NULL);
            if (r->motion_kind == JOIN_BULLET_SCALE) {
                r->flags |= join_bullet_beam(motion, r->motion);
            }
        } else {
            memset(r->motion, 0, sizeof(r->motion));
        }
    }
    (void)join_relative(r->bullet, JOIN_BULLET_BYTES, (uintptr_t)child, NULL, 0, NULL);
    if (!JOIN_PUSH(t->bullet, t->nbullet, *cap, *r)) {
        ++join_cap.bullet_fault;
    }
}
/* Every live U::Bullet of X4's component registry, since bullets are in no zone's children vector. The walk
 * is by slot, so the order is the runtime IDs', the same on every client. */
#define JOIN_REGISTRY 0x6cf1500u
#define JOIN_REGISTRY_BLOCKS 0x58u
/* in Rust: session/join/join_world/state.rs */
static unsigned char *join_bullet_registry; /* tests: a synthetic registry; NULL: the engine's */
static uint32_t join_bullet_block_slots = 1u << 20; /* tests shrink it */
/* in Rust: session/join/join_world/solver_capture.rs */
static void join_capture_bullets(join_tables *t, uint32_t *cap) {
    unsigned char *reg = join_bullet_registry;
    if (!reg && (!join_read(X4P(JOIN_REGISTRY), &reg, 8) || !reg)) {
        ++join_cap.bullet_fault;
        return;
    }
    for (uint32_t b = 0; b < 32u; b++) {
        unsigned char *block = NULL;
        if (!join_read(reg + JOIN_REGISTRY_BLOCKS + 8u * b, &block, 8)) {
            ++join_cap.bullet_fault;
            return;
        }
        if (!block) {
            continue;
        }
        ++join_cap.bullet_blocks;
        const uint32_t buckets = (join_bullet_block_slots + 2u) / 3u;
        for (uint32_t k = 0; k < buckets; k++) {
            unsigned char bucket[32];
            uint32_t flags;
            if (!join_read(block + (size_t)k * 32u, bucket, 32)) {
                ++join_cap.bullet_fault;
                break;
            }
            memcpy(&flags, bucket + 0x1c, 4);
            for (uint32_t e = 0; e < 3u && k * 3u + e < join_bullet_block_slots; e++) {
                const uint32_t nibble = flags >> (16u + 4u * e) & 15u;
                unsigned char *object;
                uintptr_t vtable = 0;
                if ((nibble & 5u) != 5u) {
                    continue;
                }
                memcpy(&object, bucket + 8u * e, 8);
                if (!object) {
                    continue;
                }
                ++join_cap.bullet_live;
                if (!join_read(object, &vtable, 8)) {
                    ++join_cap.bullet_fault;
                    continue;
                }
                if (vtable == (uintptr_t)X4P(JOIN_BULLET_VTABLE)) {
                    join_capture_bullet(t, object, b * (1u << 20) + k * 3u + e, cap);
                }
            }
        }
    }
}
#endif
