/* The observed calls publish the sequence number last. A reader discards a slot
 * if that number changes during the copy. No allocation or lock on the capture path. */
#include "core/own_trim.h"
#define DRING_NATIVE 0x51f7f0u      /* U::Destructible::ApplyDamage */
#define DRING_SITES 13u
#define DRING_ENTRIES 4096u /* power of two: every kind's hull/shield change (~270 bytes a row dumped) */
/* power of two: the area damage path's entries with their inputs (~560 bytes a row) */
#define DRING_AREAS 1024u
/* the dump stays under the desync report's per-file budget (report.DESYNC_FILE_MAX) */
#define DRING_FILE_MAX (2u << 20)
#define DRING_FIELDS 16u
#define DRING_PAGE 0x1000u
#define DRING_STRENGTHS 5u /* a FixedDamageSource's doubles at +8: both, shield, hull, bare hull, most */
#define DRING_GROUP 0x28u  /* a shield group's block read at once: +0x28 the rate ... +0x70 changed */
#define DRING_GROUP_WORDS 10u
#define KRING_NATIVE 0x3e51b0u /* U::Component::Kill (9.00; the hotfix through the build map) */
#define KRING_HEAD 5u /* mov [rsp+8],rbx: moved to the trampoline as it is (no rip-relative operand) */
#define KRING_ENTRIES 512u /* power of two (~260 bytes a row dumped) */
#define KRING_FRAMES 6u
#define MRING_ENTRIES 512u /* power of two (~130 bytes a row dumped): missiles alone, so thousands of steps back */
#define KRING_STUB 0x40u /* page offsets: the entry's jmp lands at +0x40 (jmp [rip] -> dring_kill_hook) */
#define KRING_TRAMPOLINE 0x60u /* X4's first instruction, then jmp [rip] -> the entry + 5 */
#define DRING_POINTS (DRING_SITES + 1u) /* the 13 call sites and Kill's entry */
static const unsigned char kring_head[KRING_HEAD] = {0x48, 0x89, 0x5c, 0x24, 0x08};
enum {
    DRING_DEFENSIBLE = 1,
    DRING_DESTRUCTIBLE,
    DRING_COLLISION,
    DRING_ATTACK,
    DRING_APPLY2,
    DRING_AREA,
    DRING_HIT,
    DRING_FIELD,
    DRING_KINDS
};
static const char *const dring_kind_names[DRING_KINDS] = {
        "?", "defensible", "destructible", "collision", "attack", "apply2", "area", "hit", "field"};
/* The callers (9.00 RVAs): Defensible slots 943 (two) and 944, Destructible slot 30, Destructible
 * slot 539 (the collision event's damage), 0x5209c0 (the script's apply_attackstrength), 0x520cc0,
 * the AreaDamageSensor handler 0x87c380, ApplyHit 0xd528f0 (bullets), FixedDamageSource 0xee1a50
 * (region damage fields). */
static const struct {
    uint32_t site;
    uint8_t kind;
} dring_sites[DRING_SITES] = {
        {0x4f5f89u, DRING_DEFENSIBLE},   {0x4f6092u, DRING_DEFENSIBLE}, {0x4f6574u, DRING_DEFENSIBLE},
        {0x517fd3u, DRING_DESTRUCTIBLE}, {0x519f7cu, DRING_COLLISION},  {0x520b51u, DRING_ATTACK},
        {0x520c50u, DRING_ATTACK},       {0x520e29u, DRING_APPLY2},     {0x520f3bu, DRING_APPLY2},
        {0x87cd20u, DRING_AREA},         {0xd52fd5u, DRING_HIT},        {0xd53004u, DRING_HIT},
        {0xee1f51u, DRING_FIELD}};
static const unsigned dring_area_offsets[DRING_FIELDS] = {0xa8,  0xc0,  0x128, 0x138, 0x140, 0x148,
                                                          0x150, 0x160, 0x168, 0x170, 0x178, 0x188,
                                                          0x190, 0x1b0, 0x1f8, 0x230};
typedef struct {
    volatile LONG64 seq;
    uint64_t tick, victim, factor, time, hull[2], shield[2], changed[2];
    uint64_t strength[DRING_STRENGTHS]; /* the source's words, whatever it is */
    uint64_t figures[4];                /* the shield before the blow: rate, most, delay, factor */
    uint32_t source_vt;
    uint32_t site, thread;
    uint8_t kind, shielded;
} dring_entry;
typedef struct {
    volatile LONG64 seq;
    uint64_t tick, victim, time, hull[2], shield[2], x6, x7, now, prev, sensor_id, owner_id,
            fields[DRING_FIELDS];
    uint32_t sensor_vt, owner_vt, thread;
} dring_area;
static dring_entry dring_ring[DRING_ENTRIES];
static dring_area dring_areas[DRING_AREAS];
static volatile LONG64 dring_claimed, dring_area_claimed, dring_calls, dring_unread,
        dring_kept_kind[DRING_KINDS];
typedef void (*dring_fn)(void *, void *, float, double, void *, void *); /* the third: the damage's factor, xmm2 */
static dring_fn dring_native; /* X4's ApplyDamage (tests: a stand-in) */
static unsigned char *dring_page; /* near the image: the stub (+0) and its target word (+8) */
static unsigned char dring_original[DRING_POINTS][5], dring_patched[DRING_POINTS][5];
static uint32_t dring_point(unsigned i) {
    return i < DRING_SITES ? dring_sites[i].site : KRING_NATIVE;
}
typedef struct {
    volatile LONG64 seq;
    uint64_t tick, victim, killer, time, hull, now;
    uint32_t victim_vt, killer_vt, thread, caller, frames[KRING_FRAMES];
    int32_t reason;
} kring_entry;
static kring_entry kring_ring[KRING_ENTRIES];
static volatile LONG64 kring_claimed;
/* How each missile ended: its row once more, in a ring of its own. Bullets fill the one of all kills within some 100
 * steps, and a missile that bursts on one PC alone parts the game much later: 281 steps in join85-three (0585), by a gun
 * that still had it to shoot at on the other PCs. The killer is what it met; the caller tells its look ahead (0x606940),
 * a touch (0x6065f0) and its time being up (0x606450) apart. */
static kring_entry mring_ring[MRING_ENTRIES];
static volatile LONG64 mring_claimed;
typedef void (*kring_fn)(void *, int, void *, double);
static kring_fn kring_native; /* tests: X4's Kill stood in (NULL: the trampoline) */
static USHORT (*kring_capture_test)(void **, unsigned);
static const unsigned char *dring_return[DRING_SITES]; /* each site + 5: the return address dring_hook sees */
static volatile LONG dring_any; /* the sites hold our rel32 (the view's fast test) */
static volatile LONG dring_live; /* entries are kept */
static int dring_installed, dring_intact, dring_restored;
static unsigned dring_busy;
static uint64_t dring_failures, dring_dumps;
static const char *dring_stage = "off";
static WCHAR dring_path[MAX_PATH];
static uint64_t *dring_test_tls; /* tests only: the thread's game time block (NULL: the real one) */
/* ---- The original-byte view (other modules' pins read X4's bytes) ---- */
static int dring_overlaps(const void *source, size_t bytes) {
    if (!*(volatile LONG *)&dring_any || !image || !source || !bytes) {
        return 0;
    }
    const unsigned char *p = source;
    for (unsigned i = 0; i < DRING_POINTS; i++) {
        const unsigned char *at = X4P(dring_point(i));
        if (p < at + 5 && p + bytes > at) {
            return 1;
        }
    }
    return 0;
}
static void dring_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!*(volatile LONG *)&dring_any || !image || !source || !bytes) {
        return;
    }
    const unsigned char *p = source;
    for (unsigned i = 0; i < DRING_POINTS; i++) {
        const unsigned char *at = X4P(dring_point(i));
        if (!(p < at + 5 && p + bytes > at)) {
            continue;
        }
        const size_t lo = at < p ? (size_t)(p - at) : 0,
                     hi = at + 5 > p + bytes ? (size_t)(p + bytes - at) : 5;
        unsigned char *c = (unsigned char *)copy + (at + lo - p);
        if (!memcmp(c, dring_patched[i] + lo, hi - lo)) {
            memcpy(c, dring_original[i] + lo, hi - lo);
        }
    }
}
/* ---- The capture ---- */
static int dring_read(const void *source, void *dest, size_t bytes) {
    if (sample_read(source, dest, bytes)) {
        return 1;
    }
    memset(dest, 0, bytes);
    InterlockedIncrement64(&dring_unread);
    return 0;
}
static const unsigned char *dring_tls(void) {
    if (dring_test_tls) {
        return (const unsigned char *)dring_test_tls;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    void *block = NULL;
    if (!slots || !sample_read(slots, &block, 8)) {
        return NULL;
    }
    return block;
}
static unsigned dring_site_of(const unsigned char *ret) {
    for (unsigned i = 0; i < DRING_SITES; i++) {
        if (dring_return[i] == ret) {
            return i + 1;
        }
    }
    return 0;
}
/* hull, shield value, shield changed time (bits); shielded: a shield group is there; its figures */
typedef struct {
    uint64_t hull, shield, changed, figures[4];
    uint8_t shielded;
} dring_state;
static void dring_health(const unsigned char *victim, dring_state *state) {
    const unsigned char *group = NULL;
    uint64_t block[DRING_GROUP_WORDS] = {0};
    dring_read(victim + 0x280, &state->hull, 8);
    state->shielded = sample_read(victim + 0x290, &group, 8) && group;
    if (state->shielded) {
        dring_read(group + DRING_GROUP, block, sizeof(block));
    }
    state->figures[0] = block[0];
    memcpy(state->figures + 1, block + 3, 24); /* +0x40, +0x48, +0x50 */
    state->shield = block[8];
    state->changed = block[9];
}
static uint32_t dring_rva(uintptr_t vt) {
    return vt >= (uintptr_t)image && vt < (uintptr_t)(X4P(0x6fa9000)) ? (uint32_t)(X4R(vt)) : 0xffffffffu;
}
/* One changed health into the ring: `at` the tick, the victim's ID, the factor and the time. */
static void dring_keep(const void *source, const dring_state *was, const dring_state *is,
                       const uint64_t at[4], unsigned site, uint32_t thread) {
    const LONG64 n = InterlockedIncrement64(&dring_claimed);
    dring_entry *e = &dring_ring[(uint64_t)(n - 1) & (DRING_ENTRIES - 1u)];
    uintptr_t vt = 0;
    InterlockedExchange64(&e->seq, 0);
    e->tick = at[0];
    e->victim = at[1];
    e->factor = at[2];
    e->time = at[3];
    e->site = site ? dring_sites[site - 1].site : 0;
    e->thread = thread;
    e->kind = site ? dring_sites[site - 1].kind : 0;
    e->shielded = (uint8_t)(was->shielded | is->shielded << 1);
    e->source_vt = source && sample_read(source, &vt, 8) && vt ? dring_rva(vt) : 0;
    e->hull[0] = was->hull;
    e->hull[1] = is->hull;
    e->shield[0] = was->shield;
    e->shield[1] = is->shield;
    e->changed[0] = was->changed;
    e->changed[1] = is->changed;
    memcpy(e->figures, was->figures, sizeof(e->figures));
    memset(e->strength, 0, sizeof(e->strength));
    if (e->source_vt) {
        dring_read((const unsigned char *)source + 8, e->strength, sizeof(e->strength));
    }
    InterlockedExchange64(&e->seq, n);
}
static void dring_object(const unsigned char *o, uint32_t *vt, uint64_t *id) {
    uintptr_t v = 0;
    *vt = 0;
    *id = 0;
    if (!o) {
        return;
    }
    if (dring_read(o, &v, 8)) {
        *vt = v ? dring_rva(v) : 0;
    }
    dring_read(o + 8, id, 8);
}

static void dring_capture_area(const uint64_t *regs, uint64_t tick, uint64_t id, uint64_t tb, uint32_t thread,
                               const uint64_t *hull, const uint64_t *shield, uint64_t now, uint64_t prev) {
    const LONG64 n = InterlockedIncrement64(&dring_area_claimed);
    dring_area *a = &dring_areas[(uint64_t)(n - 1) & (DRING_AREAS - 1u)];
    InterlockedExchange64(&a->seq, 0);
    a->tick = tick;
    a->victim = id;
    a->time = tb;
    a->thread = thread;
    memcpy(a->hull, hull, 16);
    memcpy(a->shield, shield, 16);
    a->x6 = regs[1];
    a->x7 = regs[2];
    a->now = now;
    a->prev = prev;
    const unsigned char *sensor = (const unsigned char *)(uintptr_t)regs[0], *owner = NULL;
    dring_object(sensor, &a->sensor_vt, &a->sensor_id);
    if (sensor) {
        dring_read(sensor + 0x120, &owner, 8);
    }
    dring_object(owner, &a->owner_vt, &a->owner_id);
    for (unsigned j = 0; j < DRING_FIELDS; j++) {
        if (sensor) {
            dring_read(sensor + dring_area_offsets[j], &a->fields[j], 8);
        } else {
            a->fields[j] = 0;
        }
    }
    InterlockedExchange64(&a->seq, n);
}

/* regs: the caller's r15, xmm6 (low 8 bytes), xmm7 (low 8 bytes), as dring_entry kept them; ret: the
 * site + 5. */
static void dring_hook(void *victim, void *source, float factor, double time, void *hull_hit,
                       void *shield_hit, const uint64_t *regs, const unsigned char *ret) {
    if (!InterlockedCompareExchange(&dring_live, 0, 0) || !victim) {
        dring_native(victim, source, factor, time, hull_hit, shield_hit);
        return;
    }
    InterlockedIncrement64(&dring_calls);
    const unsigned site = dring_site_of(ret);
    const unsigned kind_of = site ? dring_sites[site - 1].kind : 0;
    const unsigned char *v = (const unsigned char *)victim;
    dring_state was, is;
    uint64_t tb;
    dring_health(v, &was);
    uint64_t now = 0, prev = 0;
    if (kind_of == DRING_AREA) {
        const unsigned char *tls = dring_tls();
        if (tls) {
            dring_read(tls + 0x300, &now, 8);
            dring_read(tls + 0x328, &prev, 8);
        }
    }
    dring_native(victim, source, factor, time, hull_hit, shield_hit);
    dring_health(v, &is);
    if (was.hull == is.hull && was.shield == is.shield && was.changed == is.changed &&
        was.shielded == is.shielded) {
        return;
    }
    uint64_t id = 0;
    uint32_t bits;
    dring_read(v + 8, &id, 8);
    memcpy(&tb, &time, 8);
    memcpy(&bits, &factor, 4);
    const uint32_t thread = GetCurrentThreadId();
    const uint64_t tick = stats.issued;
    InterlockedIncrement64(&dring_kept_kind[kind_of < DRING_KINDS ? kind_of : 0]);
    dring_keep(source, &was, &is, (const uint64_t[4]){tick, id, bits, tb}, site, thread);
    if (kind_of != DRING_AREA || !regs) {
        return;
    }
    dring_capture_area(regs, tick, id, tb, thread, (const uint64_t[2]){was.hull, is.hull},
                       (const uint64_t[2]){was.shield, is.shield}, now, prev);
}
/* The sites' common entry (the stub's jmp lands here; [rsp] = the site + 5, the 5th and 6th arguments
 * at rsp+0x28/+0x30): a 0x68 frame (rsp 16-aligned at the call), r15/xmm6/xmm7 kept at
 * +0x48/+0x50/+0x58, the stack arguments copied to the call's own slots, &kept and the return address
 * as the 7th and 8th; rcx, rdx, xmm2 and xmm3 (the four register arguments) untouched. Unwind
 * information (.seh_proc) lets a stack walk or an exception pass through to X4's caller. */
static void *const dring_hook_ref __attribute__((used)) = (void *)dring_hook;
__asm__(".text\n.p2align 4\n.def dring_call_entry; .scl 3; .type 32; .endef\n"
        ".seh_proc dring_call_entry\ndring_call_entry:\n"
        " subq $0x68,%rsp\n .seh_stackalloc 0x68\n .seh_endprologue\n"
        " movq %r15,0x48(%rsp)\n movsd %xmm6,0x50(%rsp)\n movsd %xmm7,0x58(%rsp)\n"
        " movq 0x90(%rsp),%rax\n movq %rax,0x20(%rsp)\n movq 0x98(%rsp),%rax\n movq %rax,0x28(%rsp)\n"
        " leaq 0x48(%rsp),%rax\n movq %rax,0x30(%rsp)\n movq 0x68(%rsp),%rax\n movq %rax,0x38(%rsp)\n"
        " call *dring_hook_ref(%rip)\n"
        " addq $0x68,%rsp\n ret\n.seh_endproc\n");
extern char dring_call_entry[];
/* Kill's entry (the stub jumps here with X4's caller's return address on the stack): one row, then
 * X4's Kill unchanged. */
static uint32_t kring_rva(const void *p) {
    const uintptr_t a = (uintptr_t)p;
    return image && a >= (uintptr_t)image && a < (uintptr_t)X4P(0x6fa9000u) ? (uint32_t)X4R(a) : 0u;
}
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_leave_death(const void *victim, int32_t reason, const void *killer, double time);
#endif
static __attribute__((noinline)) void dring_kill_hook(void *victim, int reason, void *killer, double time) {
    if (InterlockedCompareExchange(&dring_live, 0, 0) && victim) {
        const LONG64 n = InterlockedIncrement64(&kring_claimed);
        kring_entry *k = &kring_ring[(uint64_t)(n - 1) & (KRING_ENTRIES - 1u)];
        InterlockedExchange64(&k->seq, 0);
        k->tick = stats.issued;
        k->thread = GetCurrentThreadId();
        k->reason = reason;
        memcpy(&k->time, &time, 8);
        dring_object(victim, &k->victim_vt, &k->victim);
        dring_object(killer, &k->killer_vt, &k->killer);
        dring_read((const unsigned char *)victim + 0x280, &k->hull, 8);
        k->now = 0;
        {
            const unsigned char *tls = dring_tls();
            if (tls) {
                dring_read(tls + 0x300, &k->now, 8);
            }
        }
        k->caller = kring_rva(__builtin_return_address(0));
        void *frames[KRING_FRAMES + 8];
        const USHORT got = x4_own_trim() & OWN_TRIM_KILLS
                                   ? 0 /* the row keeps its direct caller */
                           : kring_capture_test
                                   ? kring_capture_test(frames, KRING_FRAMES + 8)
                                   : RtlCaptureStackBackTrace(0, KRING_FRAMES + 8, frames, NULL);
        unsigned kept = 0;
        for (unsigned i = 0; i < got && kept < KRING_FRAMES; i++) {
            const uint32_t r = kring_rva(frames[i]);
            if (r) {
                k->frames[kept++] = r;
            }
        }
        while (kept < KRING_FRAMES) {
            k->frames[kept++] = 0;
        }
        if (k->victim_vt == X4_RVA_MISSILE_VTABLE) {
            const LONG64 m = InterlockedIncrement64(&mring_claimed);
            kring_entry *own = &mring_ring[(uint64_t)(m - 1) & (MRING_ENTRIES - 1u)];
            InterlockedExchange64(&own->seq, 0);
            memcpy((unsigned char *)own + sizeof(own->seq), (const unsigned char *)k + sizeof(k->seq),
                   sizeof(*own) - sizeof(own->seq));
            InterlockedExchange64(&own->seq, m);
        }
        InterlockedExchange64(&k->seq, n);
    }
#ifdef X4_RUST_BRIDGE
    if (x4sown_leave_death(victim, reason, killer, time)) { /* perf/sector_owner: every PC posts it at the next carry */
        return;
    }
#endif
    (kring_native ? kring_native : (kring_fn)(void *)(dring_page + KRING_TRAMPOLINE))(victim, reason, killer,
                                                                                      time);
}
