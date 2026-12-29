/* Hot join (session/join/join.h): the package byte for byte against native_gate_join.py (golden), its hash
 * and shape refusals, capture from a synthetic AI director, context list and MD scheduler with the engine's
 * layouts (the corrected ones after J1 build 177: the global context list, cues keyed by creator lists and
 * sub-cue slots; after j1-7: static cues by their script and name path), the joiner's restore into a
 * differently loaded synthetic world (other addresses, list orders, tree order, vectors, heap, counter), the
 * refusal diagnostics, the identity mapping, the stand-in proposal rule, and the pins and layouts on the X4
 * 9.00 image. No engine code runs: the tree's insert and erase are a plain binary search tree with the
 * engine's node layout. */
/* version 13 (JOBE .. BAYF; 12: SPLM .. GRAVQ); TURT, SMOV and BAYF, sections 100..102, empty */
#define TJ_GOLDEN "8cd42c1fd2604bc46a651df06572763b096f667f98013a873a923586e7b1646c"
static uint64_t tj_bits(double v) {
    uint64_t b;
    memcpy(&b, &v, 8);
    return b;
}
static uint32_t tj_f32(float v) {
    uint32_t b;
    memcpy(&b, &v, 4);
    return b;
}
/* ---- a synthetic AI director ---- */
static unsigned char tj_dir[0x300], tj_sched[0x100];
static uint32_t tj_seq;
static uintptr_t tj_ctx_head, tj_ctx_tail; /* AI::g_AIScriptContextList's head and tail */
static const uintptr_t tj_ctx_vt = 0x7a7a7a7a, tj_cue_vt = 0x7b7b7b7b;
typedef struct {
    unsigned char b[0x200];
} tj_ctx_t;
typedef struct {
    unsigned char b[0x40];
} tj_entity_t;
typedef struct {
    unsigned char b[0x2a0];
} tj_cue_t;
static uint64_t tj_key_of(uint64_t runtime, unsigned *klass) {
    *klass = runtime >= 0x9000 ? WORLD_KEY_CREATED : WORLD_KEY_SAVED;
    return runtime + 0x100000;
}
static unsigned tj_mesh_erased;
static unsigned char *tj_mesh_set[4];
static uint64_t tj_mesh_id[4];
static int tj_mesh_erase(unsigned char *set, uint64_t id) {
    tj_mesh_set[tj_mesh_erased & 3u] = set;
    tj_mesh_id[tj_mesh_erased++ & 3u] = id;
    return 1;
}
#include "x4/tests/navigation/test_room_mesh.h"
#include "x4/tests/loading/string_table.h"
/* X4's pool of asteroids: its emptying. */
static unsigned tj_pool_calls;
static void tj_pool_empty(void) {
    ++tj_pool_calls;
    memset(join_pool_test + JOIN_POOL_COUNT, 0, 8);
}
static uint64_t tj_script_of(uintptr_t ctx) {
    uintptr_t s;
    memcpy(&s, (void *)(ctx + JOIN_CTX_SCRIPT), 8);
    uint64_t h;
    memcpy(&h, (void *)(s + 0x10), 8);
    return h;
}
/* An MSVC std::string as X4 holds a static cue's name (+0xc8) and an MD script's (+0x18): the text inline
 * while the capacity is below 16, else behind the pointer at +0 (heap = 1: that form even for a short text,
 * as after a shrink). */
static void tj_string(uintptr_t at, const char *text, int heap) {
    uint64_t size = strlen(text), cap = size < 16 && !heap ? 15 : size < 16 ? 16 : size;
    memset((void *)at, 0, 32);
    if (cap < 16) {
        memcpy((void *)at, text, size);
    } else {
        uintptr_t p = (uintptr_t)text;
        memcpy((void *)at, &p, 8);
    }
    memcpy((void *)(at + 16), &size, 8);
    memcpy((void *)(at + 24), &cap, 8);
}
static uint64_t tj_fnv(const char *text) {
    uint64_t h = 14695981039346656037ULL;
    for (; *text; text++) {
        h = (h ^ (unsigned char)*text) * 1099511628211ULL;
    }
    return h;
}
static uintptr_t tj_get(uintptr_t p, unsigned off) {
    uintptr_t v;
    memcpy(&v, (void *)(p + off), 8);
    return v;
}
static void tj_set(uintptr_t p, unsigned off, uintptr_t v) {
    memcpy((void *)(p + off), &v, 8);
}
static void *tj_insert(void *tree, void **out, const double *key, const uintptr_t *ctx) {
    uintptr_t h = (uintptr_t)tree, node = tj_get(h, 0x10);
    if (node) {
        tj_set(h, 0x10, tj_get(node, 0x10));
    } else {
        node = (uintptr_t)calloc(1, 0x30);
    }
    memset((void *)node, 0, 0x30);
    memcpy((void *)(node + 0x20), key, 8);
    tj_set(node, 0x28, *ctx);
    uintptr_t cur = tj_get(h, 8), parent = h;
    int right = 0;
    while (cur) {
        parent = cur;
        double k;
        memcpy(&k, (void *)(cur + 0x20), 8);
        right = k <= *key;
        cur = tj_get(cur, right ? 0x10 : 8);
    }
    tj_set(node, 0, parent);
    if (parent == h) {
        tj_set(h, 8, node);
        tj_set(h, 0x20, node);
    } else {
        tj_set(parent, right ? 0x10 : 8, node);
        if (!right && tj_get(h, 0x20) == parent) {
            tj_set(h, 0x20, node);
        }
    }
    tj_set(h, 0x28, tj_get(h, 0x28) + 1);
    *out = (void *)node;
    return out;
}
static void tj_transplant(uintptr_t h, uintptr_t u, uintptr_t v) {
    uintptr_t p = tj_get(u, 0);
    if (p == h) {
        tj_set(h, 8, v);
    } else if (tj_get(p, 8) == u) {
        tj_set(p, 8, v);
    } else {
        tj_set(p, 0x10, v);
    }
    if (v) {
        tj_set(v, 0, p);
    }
}
static void *tj_erase(void *tree, void **out, void *nodep) {
    uintptr_t h = (uintptr_t)tree, z = (uintptr_t)nodep, next = join_tree_next(z, h);
    if (!tj_get(z, 8)) {
        tj_transplant(h, z, tj_get(z, 0x10));
    } else if (!tj_get(z, 0x10)) {
        tj_transplant(h, z, tj_get(z, 8));
    } else {
        uintptr_t y = tj_get(z, 0x10);
        while (tj_get(y, 8)) {
            y = tj_get(y, 8);
        }
        if (tj_get(y, 0) != z) {
            tj_transplant(h, y, tj_get(y, 0x10));
            tj_set(y, 0x10, tj_get(z, 0x10));
            tj_set(tj_get(y, 0x10), 0, y);
        }
        tj_transplant(h, z, y);
        tj_set(y, 8, tj_get(z, 8));
        tj_set(tj_get(y, 8), 0, y);
    }
    if (tj_get(h, 0x20) == z) {
        tj_set(h, 0x20, next);
    }
    memset((void *)z, 0, 0x30);
    tj_set(z, 0x10, tj_get(h, 0x10));
    tj_set(h, 0x10, z);
    tj_set(h, 0x28, tj_get(h, 0x28) - 1);
    *out = (void *)next;
    return out;
}
/* X4's wake request: the end of the list the index names; one that never had a place gets it here. */
static void tj_wake_request(unsigned char *director, uintptr_t ctx) {
    static uintptr_t grown[2][4];
    uint32_t index;
    memcpy(&index, director + JOIN_DIR_VEC_INDEX, 4);
    const uintptr_t vec = (uintptr_t)(director + JOIN_DIR_VEC + index * 0x18u);
    if ((int64_t)tj_get(ctx, JOIN_CTX_VEC + index * 8u) != -1) {
        return;
    }
    const uintptr_t old = tj_get(vec, 0), begin = old ? old : (uintptr_t)grown[index];
    const uint64_t at = old ? (tj_get(vec, 8) - old) / 8 : 0;
    assert(index < 2 && at < 4);
    tj_set(begin, (unsigned)(at * 8), ctx);
    tj_set(vec, 0, begin);
    tj_set(vec, 8, begin + (at + 1) * 8);
    tj_set(ctx, JOIN_CTX_VEC + index * 8u, at);
}
static join_engine tj_engine(void) {
    join_engine e;
    memset(&e, 0, sizeof(e));
    join_wake_request = tj_wake_request;
    e.director = tj_dir;
    e.scheduler = tj_sched;
    e.md_seq = &tj_seq;
    e.ctx_vtable = tj_ctx_vt;
    e.cue_vtable = tj_cue_vt;
    e.ctx_head = (uintptr_t)&tj_ctx_head;
    e.ctx_tail = (uintptr_t)&tj_ctx_tail;
    e.insert = tj_insert;
    e.erase = tj_erase;
    return e;
}
/* A world. AI: 6 contexts (one without a script) on the global list (the session's in order 0..5, the joiner's in reverse),
 * scripts, entities. MD, by role (the joiner keeps every cue at another address):
 *   script 'TJ_Script': static A 'a' (sub-cue F, nameless), static B 'b' instantiating (sub-cues C 'c', D nameless,
 *   E 'e' instantiating; the loader makes no nameless cue, they test the slot fallback);
 *   B created the roots I1, I2 (B's +0x1a8 = [I1, I2] on both, as the save writes it and the import rebuilds it);
 *   I1's sub-cues [C1, -, -], I2's [C2, D2, E2]; the nested E2 created the root J (its +0x1a8: the session's [J], the
 *   joiner's [empty, J]: the index counts the non-empty entries, as the save writes them). */
enum {
    TJ_A,
    TJ_B,
    TJ_C,
    TJ_D,
    TJ_E,
    TJ_F,
    TJ_I1,
    TJ_I2,
    TJ_C1,
    TJ_C2,
    TJ_D2,
    TJ_E2,
    TJ_J,
    TJ_CUES
};
typedef struct {
    tj_ctx_t ctx[6];
    tj_entity_t ent[6];
    unsigned char script[3][0x60], mdscript[0x40];
    uintptr_t decoy[2];
    uintptr_t vec[2][4];
    tj_cue_t cue[TJ_CUES];
    unsigned slot[TJ_CUES];
    uintptr_t kids[4][3], created[2][2];
    unsigned char heap[10][24];
    int joiner;
} tj_world;
static uintptr_t tj_cue(const tj_world *w, unsigned role) {
    return (uintptr_t)&w->cue[w->slot[role]];
}
static void tj_vector(uintptr_t at, const uintptr_t *items, unsigned n) {
    tj_set(at, 0, (uintptr_t)items);
    tj_set(at, 8, (uintptr_t)(items + n));
}
/* The context list in the world's order, with its links both ways. */
static void tj_link(tj_world *w) {
    uintptr_t prev = 0;
    tj_ctx_head = 0;
    for (int k = 0; k < 6; k++) {
        uintptr_t c = (uintptr_t)&w->ctx[w->joiner ? 5 - k : k];
        tj_set(c, JOIN_CTX_PREV, prev);
        tj_set(c, JOIN_CTX_NEXT, 0);
        if (prev) {
            tj_set(prev, JOIN_CTX_NEXT, c);
        } else {
            tj_ctx_head = c;
        }
        prev = c;
    }
    tj_ctx_tail = prev;
}
static void tj_world_build(tj_world *w, int joiner) {
    memset(w, 0, sizeof(*w));
    w->joiner = joiner;
    uint64_t names[3] = {0x5ca1, 0x5cb2, 0x5cc3};
    for (int s = 0; s < 3; s++) {
        memcpy(w->script[s] + 0x10, &names[s], 8);
        uint32_t version = s + 1;
        memcpy(w->script[s] + 0x58, &version, 4);
    }
    for (int i = 0; i < 6; i++) {
        uintptr_t c = (uintptr_t)&w->ctx[i];
        tj_set(c, 0, tj_ctx_vt);
        tj_set(c, 8, 1);
        uint64_t runtime = i < 5 ? 0x1000 + i : 0x9001;
        memcpy(w->ent[i].b + 8, &runtime, 8);
        tj_set(c, JOIN_CTX_ENTITY, (uintptr_t)&w->ent[i]);
        if (i != 2) {
            tj_set(c, JOIN_CTX_SCRIPT, (uintptr_t)w->script[i % 3]);
        }
        double none = -1.0;
        memcpy(w->ctx[i].b + JOIN_CTX_DUE, &none, 8);
        tj_set(c, JOIN_CTX_NODE, (uintptr_t)(tj_dir + JOIN_DIR_TREE));
        int64_t m1 = -1;
        memcpy(w->ctx[i].b + JOIN_CTX_VEC, &m1, 8);
        memcpy(w->ctx[i].b + JOIN_CTX_VEC + 8, &m1, 8);
    }
    w->decoy[0] = (uintptr_t)&w->ctx[0];
    w->decoy[1] = (uintptr_t)&w->ctx[1];
    for (unsigned r = 0; r < TJ_CUES; r++) {
        w->slot[r] = joiner ? TJ_CUES - 1 - r : r;
    }
    static const char *const cue_names[TJ_F + 1] = {"a", "b", "c", "", "e", ""};
    tj_string((uintptr_t)w->mdscript + JOIN_SCRIPT_NAME, "TJ_Script",
              joiner); /* the joiner's strings in the pointer form */
    for (unsigned r = 0; r < TJ_CUES; r++) {
        uintptr_t c = tj_cue(w, r);
        uint32_t state = r == TJ_A || r == TJ_D2 ? 1 : 2;
        double act = 10.0 + r;
        tj_set(c, 0, tj_cue_vt);
        memcpy((void *)(c + JOIN_CUE_STATE), &state, 4);
        memcpy((void *)(c + JOIN_CUE_ACTIVATION), &act, 8);
        if (r <= TJ_F) {
            tj_set(c, JOIN_CUE_DEF, c);
            tj_string(c + JOIN_CUE_NAME, cue_names[r], joiner);
            tj_set(c, JOIN_CUE_SCRIPT, (uintptr_t)w->mdscript);
        }
    }
    uintptr_t A = tj_cue(w, TJ_A), B = tj_cue(w, TJ_B), I1 = tj_cue(w, TJ_I1), I2 = tj_cue(w, TJ_I2),
              E2 = tj_cue(w, TJ_E2), J = tj_cue(w, TJ_J);
    tj_set(tj_cue(w, TJ_C), JOIN_CUE_PARENT, B);
    tj_set(tj_cue(w, TJ_D), JOIN_CUE_PARENT, B);
    tj_set(tj_cue(w, TJ_E), JOIN_CUE_PARENT, B);
    tj_set(tj_cue(w, TJ_F), JOIN_CUE_PARENT, A);
    w->kids[0][0] = tj_cue(w, TJ_C);
    w->kids[0][1] = tj_cue(w, TJ_D);
    w->kids[0][2] = tj_cue(w, TJ_E);
    tj_vector(B + JOIN_CUE_CHILDREN, w->kids[0], 3);
    w->kids[1][0] = tj_cue(w, TJ_F);
    tj_vector(A + JOIN_CUE_CHILDREN, w->kids[1], 1);
    static const unsigned defs[][2] = {{TJ_I1, TJ_B}, {TJ_I2, TJ_B}, {TJ_C1, TJ_C}, {TJ_C2, TJ_C},
                                       {TJ_D2, TJ_D}, {TJ_E2, TJ_E}, {TJ_J, TJ_E}};
    for (unsigned i = 0; i < sizeof(defs) / sizeof(*defs); i++) {
        tj_set(tj_cue(w, defs[i][0]), JOIN_CUE_DEF, tj_cue(w, defs[i][1]));
    }
    static const unsigned roots[][2] = {{TJ_I1, TJ_I1}, {TJ_I2, TJ_I2}, {TJ_C1, TJ_I1}, {TJ_C2, TJ_I2},
                                        {TJ_D2, TJ_I2}, {TJ_E2, TJ_I2}, {TJ_J, TJ_J}};
    for (unsigned i = 0; i < sizeof(roots) / sizeof(*roots); i++) {
        tj_set(tj_cue(w, roots[i][0]), JOIN_CUE_ROOT, tj_cue(w, roots[i][1]));
    }
    tj_set(tj_cue(w, TJ_C1), JOIN_CUE_PARENT, I1);
    tj_set(tj_cue(w, TJ_C2), JOIN_CUE_PARENT, I2);
    tj_set(tj_cue(w, TJ_D2), JOIN_CUE_PARENT, I2);
    tj_set(E2, JOIN_CUE_PARENT, I2);
    tj_set(J, JOIN_CUE_PARENT, I2);
    w->kids[2][0] = tj_cue(w, TJ_C1);
    tj_vector(I1 + JOIN_CUE_CHILDREN, w->kids[2], 3);
    w->kids[3][0] = tj_cue(w, TJ_C2);
    w->kids[3][1] = tj_cue(w, TJ_D2);
    w->kids[3][2] = E2;
    tj_vector(I2 + JOIN_CUE_CHILDREN, w->kids[3], 3);
    tj_set(I1, JOIN_CUE_CREATOR, B);
    tj_set(I2, JOIN_CUE_CREATOR, B);
    tj_set(J, JOIN_CUE_CREATOR, E2);
    w->created[0][0] = I1;
    w->created[0][1] = I2;
    tj_vector(B + JOIN_CUE_INSTANCES, w->created[0], 2);
    if (joiner) {
        w->created[1][1] = J;
        tj_vector(E2 + JOIN_CUE_INSTANCES, w->created[1], 2);
    } else {
        w->created[1][0] = J;
        tj_vector(E2 + JOIN_CUE_INSTANCES, w->created[1], 1);
    }
}
static void tj_heap_entry(tj_world *w, int i, double time, uint32_t seq, uint32_t kind, uintptr_t cue) {
    memcpy(w->heap[i], &time, 8);
    memcpy(w->heap[i] + 8, &seq, 4);
    memcpy(w->heap[i] + 12, &kind, 4);
    memcpy(w->heap[i] + 16, &cue, 8);
}
static void tj_install(tj_world *w, unsigned heap_entries) {
    memset(tj_dir, 0, sizeof(tj_dir));
    memset(tj_sched, 0, sizeof(tj_sched));
    tj_link(w);
    /* +0x148 is not the context list (a vector of flagged contexts): a decoy the capture must not read. */
    tj_set((uintptr_t)tj_dir, 0x148, (uintptr_t)w->decoy);
    tj_set((uintptr_t)tj_dir, 0x150, (uintptr_t)(w->decoy + 2));
    tj_set((uintptr_t)(tj_dir + JOIN_DIR_TREE), JOIN_TREE_FIRST, (uintptr_t)(tj_dir + JOIN_DIR_TREE));
    tj_set((uintptr_t)tj_sched, JOIN_MD_HEAP, (uintptr_t)w->heap);
    tj_set((uintptr_t)tj_sched, JOIN_MD_HEAP + 8, (uintptr_t)(w->heap[0] + 24 * heap_entries));
    for (int v = 0; v < 2; v++) {
        tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + v * 0x18, (uintptr_t)w->vec[v]);
        tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + v * 0x18 + 8, (uintptr_t)(w->vec[v] + 4));
    }
}
static void tj_wake(tj_world *w, int i, double due, uint32_t reason) {
    void *node = NULL;
    uintptr_t ctx = (uintptr_t)&w->ctx[i];
    tj_insert(tj_dir + JOIN_DIR_TREE, &node, &due, &ctx);
    tj_set(ctx, JOIN_CTX_NODE, (uintptr_t)node);
    memcpy(w->ctx[i].b + JOIN_CTX_DUE, &due, 8);
    memcpy(w->ctx[i].b + JOIN_CTX_REASON, &reason, 4);
}
static void tj_tree_order(int *out, unsigned *count, const tj_world *w, double *dues) {
    uintptr_t h = (uintptr_t)(tj_dir + JOIN_DIR_TREE), n = tj_get(h, JOIN_TREE_FIRST);
    *count = 0;
    while (n && n != h) {
        uintptr_t c = tj_get(n, JOIN_NODE_CTX);
        for (int i = 0; i < 6; i++) {
            if (c == (uintptr_t)&w->ctx[i]) {
                out[*count] = i;
            }
        }
        memcpy(&dues[*count], (void *)(n + JOIN_NODE_KEY), 8);
        ++*count;
        n = join_tree_next(n, h);
    }
}
static double tj_fmt_seen;
static unsigned tj_fmt_digits;
static void *tj_fmt_native(void *out, double v, unsigned precision) {
    tj_fmt_seen = v;
    tj_fmt_digits = precision;
    return out;
}
static double tj_precise_native(const char *s, uint64_t a2, uint64_t a3, uint64_t a4, double otherwise) {
    (void)a2;
    (void)a3;
    (void)a4;
    return s && *s >= '0' && *s <= '9' ? 1.5 : otherwise; /* X4's: the caller's default for a text that is no number */
}
/* LDC: the controllers that fly by a formula, each with its own fields, and no other kind. */
static void test_join_towed(void) {
    static unsigned char object[JOIN_CONTROLLER + 8], controller[0xd0];
    static const uint32_t kinds[5] = {JOIN_LDC_VTABLE, JOIN_TOW_VTABLE, JOIN_BULLET_LINEAR, JOIN_ACCEL_VTABLE,
                                      JOIN_NAV_VTABLE};
    static const unsigned char named[4] = {JOIN_LDC_SLOWING, JOIN_LDC_SLOWING, JOIN_LDC_STEADY, JOIN_LDC_ACCEL};
    static const unsigned vectors[8] = {0x20, 0x30, 0x40, 0x50, 0x80, 0x90, 0xa0, 0xb0};
    unsigned char state[JOIN_LDC_STATE], kind, *const at = controller;
    for (unsigned i = 0; i < sizeof(controller); i++) {
        controller[i] = (unsigned char)(i * 7u + 3u);
    }
    memcpy(object + JOIN_CONTROLLER, &at, 8);
    for (unsigned k = 0; k < 5; k++) {
        void *const vtable = X4P(kinds[k]);
        memcpy(controller, &vtable, 8);
        kind = 0xff;
        assert(join_ldc_controller(object, &kind) == (k < 4 ? controller : NULL) && kind == (k < 4 ? named[k] : 0xff));
    }
    /* pose +0x20, clock +0x60, velocity and spin +0x80, +0xa0, +0xa8: the fields X4 flies a load on from */
    assert(join_ldc_read(controller, JOIN_LDC_SLOWING, state) && !memcmp(state, controller + 0x20, 0x40) &&
           !memcmp(state + 0x40, controller + 0x60, 8) && !memcmp(state + 0x48, controller + 0x80, 0x20) &&
           !memcmp(state + 0x68, controller + 0xa0, 8) && state[0x70] == controller[0xa8]);
    /* a steady one: three floats of its pose, velocity and spin and the clock, nothing at +0xa0 (X4's virtual base);
     * an accelerating one: two vectors more */
    for (unsigned k = 0; k < 2; k++) {
        const unsigned n = k ? 8u : 6u;
        memset(state, 0x5a, sizeof(state));
        assert(join_ldc_read(controller, k ? JOIN_LDC_ACCEL : JOIN_LDC_STEADY, state));
        assert(!memcmp(state + 0x30, controller + 0x60, 8));
        for (unsigned v = 0; v < n; v++) {
            assert(!memcmp(state + 12u * v + (v < 4 ? 0u : 8u), controller + vectors[v], 12));
        }
        for (unsigned b = 12u * n + 8u; b < sizeof(state); b++) {
            assert(state[b] == 0x5a);
        }
    }
}
#include "x4/tests/join/test_picked_up.h"
#include "x4/tests/join/test_turret_turns.h"
#include "x4/tests/join/test_fuses.h"
#include "x4/tests/join/test_next_clip.h"
#include "x4/tests/join/test_part_rows.h"
#include "x4/tests/join/test_scenes.h"
#include "x4/tests/join/test_stay.h"
#include "x4/tests/join/test_rock_cells.h"
#include "x4/tests/join/test_every_word.h"
#include "x4/tests/join/test_apart.h"
#ifndef JOIN_OWN_PLATFORM
static float tj_fmtf_seen;
static void *tj_fmtf_native(void *out, float v, unsigned precision) {
    tj_fmtf_seen = v;
    tj_fmt_digits = precision;
    return out;
}
/* X4's float calls as they stand in a save, 0x135fba among them, where an infinite place ended two players' X4s: each one
 * really made, in a stand-in image, through the jump table to the hook, which tells it by its return address. */
static void test_join_precise_calls(void) {
    enum { CODE = 0x1300000, ALL = CODE + 0x1000 };
    unsigned char *const image_was = image, *const thunk_was = thunk;
    void *(*const writes)(void *, float, unsigned) = join_fmtf_next;
    unsigned char *const fake = VirtualAlloc(NULL, ALL, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(fake);
    image = fake;
    thunk = fake + CODE;
    join_fmtf_next = tj_fmtf_native;
    /* jmp [rip]: the hook's address behind it */
    unsigned char jump[14] = {0xff, 0x25};
    void *const hook = (void *)join_fmt_hook;
    memcpy(jump + 6, &hook, 8);
    memcpy(thunk + JOIN_FMT_THUNK, jump, sizeof(jump));
    for (unsigned i = 0; i < JOIN_FMTF_SITES; i++) {
        /* sub rsp, 0x28; the call; add rsp, 0x28; ret */
        unsigned char code[14] = {0x48, 0x83, 0xec, 0x28, 0xe8, 0, 0, 0, 0, 0x48, 0x83, 0xc4, 0x28, 0xc3};
        const int32_t rel = (int32_t)(X4P(JOIN_FMTF_ENTRY) - (X4P(join_fmtf_sites[i]) + 5));
        memcpy(code + 5, &rel, 4);
        memcpy(X4P(join_fmtf_sites[i]) - 4, code, sizeof(code));
    }
    assert(join_precise_take(join_fmtf_sites, (unsigned)JOIN_FMTF_SITES, JOIN_FMTF_ENTRY, JOIN_FMT_THUNK,
                             join_fmtf_original, join_fmtf_patched, join_fmtf_taken, 1) == JOIN_FMTF_SITES);
    char out[32];
    for (unsigned i = 0; i < JOIN_FMTF_SITES; i++) {
        void *(*call)(void *, float, unsigned);
        unsigned char *const at = X4P(join_fmtf_sites[i]) - 4;
        memcpy(&call, &at, sizeof(call));
        for (unsigned saver = 0; saver < 2; saver++) {
            const float none[3] = {-INFINITY, NAN, INFINITY};
            join_fmt_thread = saver ? GetCurrentThreadId() : 0;
            for (unsigned k = 0; k < 3; k++) {
                const LONG64 nones = join_fmt_none;
                tj_fmtf_seen = 7.0f;
                assert(call(out, none[k], 3u) == out && tj_fmtf_seen == 0.0f && tj_fmt_digits == 3u);
                assert(join_fmt_none == nones + 1 && join_fmt_none_call == (LONG)X4R(at + 9));
            }
            const LONG64 nones = join_fmt_none;
            assert(call(out, 3.7e32f, 3u) == out && tj_fmtf_seen == 3.7e32f);
            assert(call(out, -25.8f, 3u) == out && tj_fmtf_seen == -25.8f && tj_fmt_digits == (saver ? 15u : 3u));
            assert(join_fmt_none == nones);
        }
    }
    join_fmt_thread = 0;
    /* a save leaves the session's hook in; without one, and at the session's end, X4's own calls come back */
    join_fmt_stands = 1;
    join_fmt_leave();
    for (unsigned i = 0; i < JOIN_FMTF_SITES; i++) {
        assert(join_fmtf_taken[i] && !memcmp(X4P(join_fmtf_sites[i]) + 1, &join_fmtf_patched[i], 4));
    }
    join_fmt_restore();
    assert(!join_fmt_stands);
    for (unsigned i = 0; i < JOIN_FMTF_SITES; i++) {
        assert(!join_fmtf_taken[i] && !memcmp(X4P(join_fmtf_sites[i]) + 1, &join_fmtf_original[i], 4));
    }
    join_fmtf_next = writes;
    image = image_was;
    thunk = thunk_was;
    assert(VirtualFree(fake, 0, MEM_RELEASE));
    printf("hot join precise save: X4's %u float calls through the hook, one that is none written as 0 PASS\n",
           (unsigned)JOIN_FMTF_SITES);
}
#endif
static void test_join_precise(void) {
    char d[32];
    unsigned n = 0;
    int e = 0;
    assert(join_precise_digits("25.849666666666664", d, &n, &e) && n == 17 && e == 2 &&
           !memcmp(d, "25849666666666664", 17));
    assert(join_precise_digits("1.2345678901234567e-05", d, &n, &e) && n == 17 && e == -4);
    assert(join_precise_digits("-0.00012300000000000001", d, &n, &e) && n == 17 && e == -3);
    assert(join_precise_digits("25.8497", d, &n, &e) && n == 6 && e == 2);
    assert(!join_precise_digits("0", d, &n, &e) && !join_precise_digits("abc", d, &n, &e) &&
           !join_precise_digits("1.2.3", d, &n, &e));
    const double v = 25.849666666666664;
    char b[64];
    snprintf(b, sizeof(b), "%.17g", v);
    assert(join_precise_digits(b, d, &n, &e) && join_precise_names(v, d, n, e));
    assert(!join_precise_names(nextafter(v, 0.0), d, n, e));
    assert(join_fmt_precision(0.5) == 16u && join_fmt_precision(25.8) == 15u &&
           join_fmt_precision(1234.5) == 13u && join_fmt_precision(1e20) == 0u);
    /* a number that is none is written as 0 and counted, any other one as it is, with the join save's digits */
    void *(*writes)(void *, double, unsigned) = join_fmt_next;
    const LONG64 nones = join_fmt_none;
    join_fmt_next = tj_fmt_native;
    for (unsigned saver = 0; saver < 2; saver++) {
        const double none[3] = {INFINITY, -INFINITY, NAN};
        join_fmt_thread = saver ? GetCurrentThreadId() : 0;
        for (unsigned i = 0; i < 3; i++) {
            tj_fmt_seen = 7.0;
            assert(join_fmt_hook(d, none[i], 3u) == d && tj_fmt_seen == 0.0 && tj_fmt_digits == 3u);
        }
        assert(join_fmt_hook(d, 25.8, 3u) == d && tj_fmt_seen == 25.8 && tj_fmt_digits == (saver ? 15u : 3u));
        assert(join_fmt_hook(d, 1e300, 3u) == d && tj_fmt_seen == 1e300);
    }
    join_fmt_thread = 0;
    join_fmt_next = writes;
    assert(join_fmt_none == nones + 6);
#ifndef JOIN_OWN_PLATFORM
    /* without the hook every one of X4's calls is open, and a save says so */
    assert(join_fmt_open(0) == JOIN_FMT_SITES + JOIN_FMTF_SITES);
    test_join_precise_calls();
#endif
    /* the parse: a long string back to the very double, a short one left to the native parser */
    const join_parse_fn saved = join_parse_next;
    join_parse_next = tj_precise_native;
    join_parse_on = 1;
    assert(join_parse_hook(b, 0, 0, 0, -1.0) == v && join_parse_hook("25.8497", 0, 0, 0, -1.0) == 1.5);
    /* a word, nothing, inf: the caller's own default comes back, not what our frame held */
    assert(join_parse_hook("start:2", 0, 0, 0, 0.0) == 0.0 && join_parse_hook("inf", 0, 0, 0, -7.25) == -7.25 &&
           join_parse_hook(NULL, 0, 0, 0, 3.5) == 3.5);
    join_parse_on = 0;
    assert(join_parse_hook(b, 0, 0, 0, -1.0) == 1.5 && join_parse_hook("nan", 0, 0, 0, 42.0) == 42.0);
    join_parse_next = saved;
    printf("hot join precise save: 17-digit names, exponents, the parse of long strings only, the default of a text that is no number, the precision argument, a number that is none PASS\n");
}
/* The join world's carried ranges are X4 facts: a facts table's rows as join_steer_range (n at most 16). */
static const join_steer_range *tj_steer_ranges(const x4_lane_range *in, unsigned n, join_steer_range *out) {
    assert(n <= 16u);
    for (unsigned i = 0; i < n; i++) {
        out[i] = (join_steer_range){(uint16_t)in[i].offset, (uint16_t)in[i].size, in[i].vectors};
    }
    return out;
}

/* What a server's reader sees of a package's ATTK: rows of the kinds it knows alone. Their number. */
static uint32_t test_join_golden_attk(const join_buf *b) {
    uint32_t rows = 0;
    for (size_t at = 96; at + 48 <= b->size - 32;) {
        uint32_t kind, n;
        uint64_t bytes;
        memcpy(&kind, b->data + at, 4);
        memcpy(&n, b->data + at + 4, 4);
        memcpy(&bytes, b->data + at + 8, 8);
        assert(kind <= JOIN_SEC_ADAPT);
        for (uint32_t i = 0; kind == JOIN_SEC_ATTK && i < n; i++) {
            join_attk_rec r;
            memcpy(&r, b->data + at + 48 + i * sizeof(r), sizeof(r));
            assert(r.pad <= JOIN_ATTK_LOAD);
            ++rows;
        }
        at += 48 + (size_t)bytes;
    }
    return rows;
}
/* The guns' heat goes in the text part and comes back to its place between the other rows; one gun twice is
 * refused. */
static void test_join_golden_heat(const join_tables *t) {
    for (unsigned twice = 0; twice < 2u; twice++) {
        join_attk_rec rows[4] = {{.portable = 1, .pad = JOIN_ATTK_HEAT, .times = {1, JOIN_GUN_NEVER, 7}},
                                 {.portable = 2, .pad = JOIN_ATTK_LOAD, .times = {0, 0, 1ull << 33}},
                                 {.portable = 2, .pad = JOIN_ATTK_HEAT, .times = {2, JOIN_GUN_NEVER, 8}},
                                 {.portable = 3, .pad = JOIN_ATTK_LOAD, .times = {0, 0, 1ull << 33}}};
        join_tables f = *t, fr;
        join_buf fb = {0};
        const char *fw;
        rows[2].portable -= twice;
        f.attk = rows;
        f.nattk = 4;
        assert(join_package_build(&f, &fb) && test_join_golden_attk(&fb) == 2);
        const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
        if (twice) {
            assert(!ok && !strcmp(fw, "attk_shape"));
        } else {
            assert(ok && fr.nattk == 4 && !memcmp(fr.attk, rows, sizeof(rows)) && fr.lua_len == t->lua_len);
        }
        join_tables_free(&fr);
        free(fb.data);
    }
}
static void test_join_golden(void) {
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.gate.tick = 600;
    t.gate.game = tj_bits(27.0);
    t.gate.real = tj_bits(120.0);
    t.gate.wire_version = 3;
    t.gate.clients = 3;
    t.gate.lookahead = 2;
    t.gate.tick_hz = 30;
    t.gate.slot = 1;
    t.gate.md_seq = 4242;
    t.gate.rid_next = 0x7f0001;
    t.gate.created_generation = 5;
    t.gate.created_live = 1;
    t.gate.identities = 2;
    t.gate.ctx_count = 2;
    t.gate.wake_count = 1;
    t.gate.vec_index = 1;
    t.gate.vec0 = 1;
    t.gate.md_count = 2;
    t.gate.md_void = 1;
    memset(t.gate.digest, 'c', 64);
    t.gate.save_us = 1500000;
    t.gate.capture_us = 2500;
    for (int i = 0; i < 12; i++) {
        t.gate.fixture[i] = i == 7 ? SNAPSHOT_VIEW_DRIFT : SNAPSHOT_VIEW_NAV; /* j1-9: actor 8 a wreck */
    }
    for (int i = 0; i < 32; i++) {
        t.save_sha[i] = (unsigned char)i;
    }
    t.save_bytes = 123456;
    join_id_rec ids[2] = {{0x1001, 0x2001, 0, 0}, {0x1002, (1ULL << 63) | 0x55, 1, 0}};
    join_ctx_rec ctx[2] = {{0x2001, 0xaaaa, 0, 3}, {(1ULL << 63) | 0x55, 0xbbbb, 1, 1}};
    join_wake_rec wake[1] = {{0x2001, 0xaaaa, tj_bits(27.5), 0, 3, 2, 0}};
    join_vec_rec vec[1] = {{(1ULL << 63) | 0x55, 0xbbbb, 1, 1, 0, 0, 4, 0}};
    join_md_rec md[2] = {{0xcccc, 0, tj_bits(28.0), tj_bits(20.0), 17, 2, 0, 2},
                         {0xdddd, 0x1234, tj_bits(27.75), tj_bits(-1.0), 18, 1, 0, 1}};
    static char modules[] = "ai_wait_rng=superseded\nworld_identities=serialized\n",
                lua[] = "identity=1|ready|00112233\n";
    t.lua = lua;
    t.lua_len = strlen(lua);
    t.nlua = 1;
    t.ids = ids;
    t.nids = 2;
    t.ctx = ctx;
    t.nctx = 2;
    t.wake = wake;
    t.nwake = 1;
    t.vec = vec;
    t.nvec = 1;
    t.md = md;
    t.nmd = 2;
    t.modules = modules;
    t.modules_len = strlen(modules);
    t.nmodules = 2;
    /* The world side table (j1-11's shapes): a ship's recharging shield, a build storage cargo bay's empty
     * group with the loading clock as changed time, a turret's pose lanes. */
    join_health_rec health[2] = {{0x2001, tj_bits(3100.0), tj_bits(1150.0), tj_bits(26.41633),
                                  tj_bits(1955.0), JOIN_HEALTH_SHIELD, 1},
                                 {0x2003, tj_bits(2500.0), 0, tj_bits(7.083), 0, JOIN_HEALTH_SHIELD, 0}};
    join_pose_rec pose[1] = {{0x2004, 0x2a35000, 1, {0}}};
    for (unsigned i = 0; i < 12; i++) {
        pose[0].xyz[i] = 0x3f800000u + i;
    }
    t.health = health;
    t.nhealth = 2;
    t.pose = pose;
    t.npose = 1;
    /* Version 3 (j1-12's shapes, test_native_gate_join.py golden_v3): the ship's and the cargo bay's shield
     * parameters, the ship's navigation controller (cursor on the write bank, a stale parameter due, both
     * banks, a pending transition count, a reference to the cargo bay), both objects' attention (the ship an
     * Object with its due), two first-call keys. */
    join_shield_rec shield[2] = {
            {0x2001, tj_bits(15.0), tj_f32(1.0f), tj_f32(120.0f), {0x3f800000u, 0x3f800000u, 0x3f800000u}, 0},
            {0x2003, 0, 0, 0, {0x3f800000u, 0x3f800000u, 0x3f800000u}, 0}};
    join_nav_rec nav[1];
    memset(nav, 0, sizeof(nav));
    nav[0].portable = 0x2001;
    nav[0].refresh = tj_bits(26.98);
    nav[0].params_due = tj_bits(9.075415789763133);
    nav[0].probe_due = tj_bits(27.5);
    nav[0].relation = 1;
    nav[0].params_on = 1;
    for (unsigned i = 0; i < 18; i++) {
        nav[0].bank[0].xyz[i] = 0x40000000u + i;
        nav[0].bank[1].xyz[i] = 0x40800000u + i;
    }
    nav[0].bank[0].ref[0] = 0x2003;
    nav[0].bank[0].eta = tj_bits(-1.0);
    nav[0].bank[0].pending_count = 1;
    nav[0].bank[0].mode = 1;
    nav[0].bank[0].layer = 2;
    nav[0].bank[1].eta = tj_bits(-1.0);
    nav[0].bank[1].pending_ref = 0x2003;
    nav[0].bank[1].pending_count = 2;
    nav[0].bank[1].mode = 1;
    nav[0].bank[1].layer = 2;
    nav[0].bank[1].pending_state = 1;
    join_attn_rec attn[2] = {{0x2001, tj_bits(28.1), 5, JOIN_ATTN_DUE}, {0x2003, 0, 3, 0}};
    join_key_rec keys[2] = {{0x2001, JOIN_KEYS_ATTENTION_ALL, 0}, {0x2001, JOIN_KEYS_ATTENTION_ACTOR, 1}};
    t.shield = shield;
    t.nshield = 2;
    t.nav = nav;
    t.nnav = 1;
    t.attn = attn;
    t.nattn = 2;
    t.keys = keys;
    t.nkeys = 2;
    /* Version 4 (j1-14's shapes, test_native_gate_join.py golden_v4): two batch vectors (two batches
     * round-robin at 1, one empty batch), a flagged batch of the ship and the cargo bay with its cursor on
     * the cargo bay, a batch whose member's owner has no portable ID, the turret's Agent on the new-agent
     * list; a hazard region's two damage fields. */
    join_path_rec path[9] = {{0, JOIN_PATH_KIND_MANAGER, 0, 2, 0, 1, 0},
                             {0, JOIN_PATH_KIND_MANAGER, 1, 1, 0, 0, 0},
                             {0, JOIN_PATH_KIND_BATCH, 0, 0, 1, 2, 1},
                             {0, JOIN_PATH_KIND_BATCH, 0, 1, 0, 1, 0},
                             {0, JOIN_PATH_KIND_BATCH, 1, 0, 0, 0, 0},
                             {0x2001, JOIN_PATH_KIND_MEMBER, 0, 0, 0, 0, 0},
                             {0x2003, JOIN_PATH_KIND_MEMBER, 0, 0, 1, 0, 0},
                             {0, JOIN_PATH_KIND_MEMBER, 0, 1, 0, 0, JOIN_PATH_LOCAL},
                             {0x2004, JOIN_PATH_KIND_PENDING, 0, 0, 0, 0, 0}};
    join_region_rec region[2] = {{0x2005, tj_bits(27.316333333333866), tj_bits(28.4), 0, 0},
                                 {0x2005, tj_bits(20.383), tj_bits(21.5), 2, 0}};
    assert(join_path_shape(path, 9) && join_path_shape(path, 8) && !join_path_shape(path, 7) &&
           !join_path_shape(path + 1, 8)); /* without the new agent: still whole */
    t.path = path;
    t.npath = 9;
    t.region = region;
    t.nregion = 2;
    /* Version 5 (j1-15's shapes, test_native_gate_join.py golden_v5): the ship's linear flight control model
     * with one Bezier segment and two parameter pairs, the turret's steering model (kind only). */
    join_flight_rec flight[2];
    memset(flight, 0, sizeof(flight));
    flight[0].portable = 0x2001;
    flight[0].kind = JOIN_FLIGHT_LINEAR;
    flight[0].segments = 1;
    flight[0].pairs = 2;
    for (unsigned i = 0; i < JOIN_FLIGHT_STATE; i++) {
        flight[0].state[i] = (unsigned char)(i * 7 + 1);
    }
    flight[1].portable = 0x2004;
    flight[1].kind = 0x2c4e9c8;
    flight[1].flags = JOIN_FLIGHT_OTHER;
    join_spline_rec spline[2];
    memset(spline, 0, sizeof(spline));
    spline[0].portable = 0x2001;
    for (unsigned i = 0; i < JOIN_FLIGHT_SEGMENT; i++) {
        spline[0].data[i] = (i >= 0x10 && i < 0x18) ? 0 : (unsigned char)(i + 3);
    }
    spline[1].portable = 0x2001;
    spline[1].part = 1;
    for (unsigned i = 0; i < 16; i++) {
        spline[1].data[i] = (unsigned char)(0x80 + i);
    }
    assert(join_flight_shape(flight, 2, spline, 2) && !join_flight_shape(flight, 2, spline, 1) &&
           !join_flight_shape(flight + 1, 1, spline, 2));
    t.flight = flight;
    t.nflight = 2;
    t.spline = spline;
    t.nspline = 2;
    /* Version 6 (j1-20's shapes, test_native_gate_join.py golden_v6): the ship's Agent (18 values 1.0 ..
     * 18.0, the limits of its making 19.0 .. 24.0, the formation speed mode +0x4d2 and the re-target flag +0xf33
     * set, one waypoint, a group of three it leads), the turret's (following a formation). */
    join_agent_rec agent[2];
    memset(agent, 0, sizeof(agent));
    agent[0].portable = 0x2001;
    for (unsigned i = 0; i < JOIN_AGENT_VALUES; i++) {
        agent[0].value[i] = tj_f32(1.0f + (float)i);
    }
    for (unsigned i = 0; i < JOIN_AGENT_MADE; i++) {
        agent[0].made[i] = tj_f32(19.0f + (float)i);
    }
    agent[0].flag[2] = 1;
    agent[0].flag[4] = 1;
    agent[0].waypoints = 1;
    agent[0].members = 3;
    agent[1].portable = 0x2004;
    agent[1].formation = 1;
    assert(join_agent_shape(flight, 2, agent, 2) && !join_agent_shape(flight, 2, agent, 1) &&
           !join_agent_shape(flight + 1, 1, agent, 1));
    t.agent = agent;
    t.nagent = 2;
    /* Version 7 (j1-21's shapes, test_native_gate_join.py golden_v7): the ship's ROUTE head (its linear
     * model's word the cargo bay, +0xef8 the hazard region, the bytes +0xf5c, +0xf74, +0xf75 set, +0xf70 7)
     * and its one waypoint (the cargo bay, a sub-point on the hazard region), the turret's head (+0xf48
     * without a portable ID). */
    join_route_rec route[3];
    memset(route, 0, sizeof(route));
    route[0].portable = 0x2001;
    route[0].kind = JOIN_ROUTE_HEAD;
    route[0].flags = JOIN_ROUTE_LINEAR;
    route[0].ref[0] = 0x2003;
    route[0].ref[1] = 0x2005;
    {
        const uint16_t n[2] = {1, 0};
        const unsigned char bytes[6] = {1, 0, 1, 1, 0, 0};
        const uint32_t f70 = 7;
        memcpy(route[0].data, n, 4);
        memcpy(route[0].data + 4, bytes, 6);
        memcpy(route[0].data + 12, &f70, 4);
    }
    route[1].portable = 0x2001;
    route[1].kind = JOIN_ROUTE_POINT;
    route[1].flags = JOIN_ROUTE_SUB;
    route[1].ref[0] = 0x2003;
    route[1].ref[1] = 0x2005;
    for (unsigned i = 0; i < 0x68; i++) {
        route[1].data[i] = (unsigned char)(i * 5 + 2);
    }
    route[1].data[0x48 + 0xf] = 0;
    for (unsigned i = 0; i < 0x40; i++) {
        route[1].data[0x68 + i] = (unsigned char)(0x40 + i);
    }
    route[2].portable = 0x2004;
    route[2].kind = JOIN_ROUTE_HEAD;
    route[2].flags = 1u << 3;
    assert(join_route_shape(agent, 2, route, 3) && !join_route_shape(agent, 2, route, 2) &&
           !join_route_shape(agent + 1, 1, route, 3) && join_route_shape(agent + 1, 1, route + 2, 1));
    { /* native_gate_join_forced_ref: data[16..23] only on a forced head with a mapped key, every head alike */
        join_route_rec ext[3];
        memcpy(ext, route, sizeof(ext));
        ext[0].data[JOIN_ROUTE_FORCE_AT] = 1;
        assert(!join_route_shape(agent, 2, ext, 3));
        ext[0].flags |= JOIN_ROUTE_FORCED;
        assert(!join_route_shape(agent, 2, ext, 3));
        ext[2].flags |= JOIN_ROUTE_FORCED;
        assert(join_route_shape(agent, 2, ext, 3));
        ext[0].flags |= JOIN_ROUTE_FORCE_UNMAPPED;
        assert(!join_route_shape(agent, 2, ext, 3));
        ext[0].data[JOIN_ROUTE_FORCE_AT] = 0;
        assert(join_route_shape(agent, 2, ext, 3));
        ext[0].data[24] = 1;
        assert(!join_route_shape(agent, 2, ext, 3));
    }
    t.route = route;
    t.nroute = 3;
    /* Version 8 (j1-22's shapes, test_native_gate_join.py golden_v8): the ship's PARAM (its read slot's
     * object bytes i*3+1, refresh time 27.9, an ID without a portable ID; its own copy's turn rates 0.5,
     * 0.25, 0.125, the ID the cargo bay, time 28.05, the mode byte +0x190), the turret's (all 0); the
     * weapon's dock controller (start 13.950000000001, animation 3, the first option, lanes 1.0 + k ulp). */
    static join_param_rec param[2];
    memset(param, 0, sizeof(param));
    param[0].portable = 0x2001;
    param[0].flags = 1;
    param[1].portable = 0x2004;
    for (unsigned i = 0; i < JOIN_PARAM_OBJECT; i++) {
        param[0].slot[0][i] = (unsigned char)(i * 3 + 1);
    }
    {
        uint64_t time = tj_bits(27.9), id = 0x2003, own = tj_bits(28.05);
        const float turn[3] = {0.5f, 0.25f, 0.125f};
        memcpy(param[0].slot[0] + JOIN_PARAMB_TIME, &time, 8);
        memcpy(param[0].slot[2] + JOIN_PARAM_TURN, turn, 12);
        memcpy(param[0].slot[2] + JOIN_PARAMB_ID, &id, 8);
        memcpy(param[0].slot[2] + JOIN_PARAMB_TIME, &own, 8);
        param[0].slot[2][JOIN_PARAMB_TAIL + 0x10] = 1;
    }
    assert(join_param_shape(agent, 2, param, 2) && !join_param_shape(agent, 2, param, 1) &&
           !join_param_shape(agent + 1, 1, param, 1));
    t.param = param;
    t.nparam = 2;
    join_dock_rec dock[1];
    memset(dock, 0, sizeof(dock));
    dock[0].portable = 0x2002;
    dock[0].kind = DOCK_CONTROLLER_VTABLE;
    dock[0].time = tj_bits(13.950000000001);
    dock[0].animation = 3;
    dock[0].option[0] = 1;
    for (unsigned k = 0; k < JOIN_DOCK_VECTORS * 3; k++) {
        dock[0].xyz[k] = 0x3f800000u + k;
    }
    assert(join_dock_shape(dock, 1));
    t.dock = dock;
    t.ndock = 1;
    /* Version 9 (j1-25's shapes, test_native_gate_join.py golden_v9): the turret's steering model (its
     * carried bytes i*11+3, the target the ship, the second ID without a portable ID, a path job pending,
     * three contacts), a chase behaviour (its carried bytes i*5+1) and the generic default (7, 8, 9), one
     * path point (ROUTE's golden point, list 2). */
    static join_steer_rec steer[1];
    memset(steer, 0, sizeof(steer));
    steer[0].portable = 0x2004;
    steer[0].flags = 2u | JOIN_STEER_JOB;
    steer[0].kind = JOIN_STEER_VTABLE;
    steer[0].ref[0] = 0x2001;
    steer[0].behaviour[0] = 0x2c4e840u;
    steer[0].behaviour[1] = 0x2c4edc0u;
    steer[0].points = 1;
    steer[0].contacts = 3;
    join_steer_range model_r[16], chase_r[16];
    tj_steer_ranges(x4_steering_flight_control_model_step_state, JOIN_STEER_NRANGES, model_r);
    tj_steer_ranges(x4_chase_behaviour_constructor_fields, X4_CHASE_BEHAVIOUR_CONSTRUCTOR_FIELDS, chase_r);
    assert(join_steer_bytes(model_r, JOIN_STEER_NRANGES) == 569 &&
           join_steer_bytes(chase_r, X4_CHASE_BEHAVIOUR_CONSTRUCTOR_FIELDS) == 94);
    assert(join_steer_class_of(steer[0].behaviour[0]) == 2); /* Chase */
    assert(join_steer_class_of(steer[0].behaviour[1]) == 0); /* Generic */
    for (unsigned i = 0; i < 569; i++) {
        steer[0].model[i] = (unsigned char)(i * 11 + 3);
    }
    for (unsigned i = 0; i < 94; i++) {
        steer[0].state[0][i] = (unsigned char)(i * 5 + 1);
    }
    for (unsigned i = 0; i < 3; i++) {
        steer[0].state[1][i] = (unsigned char)(i + 7);
    }
    join_route_rec steerpt[1];
    steerpt[0] = route[1];
    steerpt[0].portable = 0x2004;
    steerpt[0].list = JOIN_STEER_LIST;
    assert(join_steer_shape(flight, 2, steer, 1, steerpt, 1) &&
           !join_steer_shape(flight, 2, steer, 1, steerpt, 0) &&
           !join_steer_shape(flight, 1, steer, 1, steerpt, 1) &&
           !join_steer_shape(flight, 2, steer, 1, route + 1, 1));
    steer[0].state[1][3] = 1;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1));
    steer[0].state[1][3] = 0; /* past the generic class's bytes */
    steer[0].model[569] = 1;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1));
    steer[0].model[569] = 0;
    steer[0].ref[1] = 0x2003;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1));
    steer[0].ref[1] = 0; /* beside its unmapped bit */
    steer[0].behaviour[1] = JOIN_DOCKP_VTABLE;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1)); /* an unknown class not flagged */
    steer[0].flags |= JOIN_STEER_UNCARRIED1;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1)); /* flagged, its state not 0 */
    steer[0].behaviour[1] = 0x2c4edc0u;
    steer[0].flags &= ~JOIN_STEER_UNCARRIED1;
    steer[0].flags |= JOIN_STEER_POINTS;
    assert(!join_steer_shape(flight, 2, steer, 1, steerpt, 1) &&
           join_steer_shape(flight, 2, steer, 1, steerpt, 0));
    steer[0].flags &= ~JOIN_STEER_POINTS;
    t.steer = steer;
    t.nsteer = 1;
    t.steerpt = steerpt;
    t.nsteerpt = 1;
    /* Version 10 (j1-27's shapes, test_native_gate_join.py golden_v10): the turret's motion solver (bytes
     * i*7+1, a pointer into itself at +0x16a0 and a vtable at +0x6a00), two bullets in the cargo bay's zone:
     * a linear one with its shooter, macro and bytes, and one with nothing readable. */
    static join_solver_rec solver[1];
    memset(solver, 0, sizeof(solver));
    solver[0].portable = 0x2004;
    solver[0].flags = JOIN_SOLVER_ACTIVE;
    solver[0].kind = JOIN_STEER_VTABLE;
    solver[0].pointers = 2;
    for (unsigned i = 0; i < JOIN_SOLVER_BYTES; i++) {
        solver[0].data[i] = (unsigned char)(i * 7 + 1);
    }
    solver[0].pointer[0] = (0x16a0u / 8u) << 1;
    solver[0].pointer[1] = (0x6a00u / 8u) << 1 | 1u;
    {
        uint64_t q = 0x3e8;
        memcpy(solver[0].data + 0x16a0, &q, 8);
        q = 0x2c1f0f8;
        memcpy(solver[0].data + 0x6a00, &q, 8);
    }
    static join_bullet_rec bullet[2];
    memset(bullet, 0, sizeof(bullet));
    bullet[0].zone = 0x2003;
    bullet[0].shooter = 0x2004;
    bullet[0].position = 3;
    bullet[0].motion_kind = 0x2c3f7c0u;
    strcpy(bullet[0].macro, "bullet_ter_s_gatling_01_mk1_macro");
    for (unsigned i = 0; i < JOIN_BULLET_BYTES; i++) {
        bullet[0].bullet[i] = (unsigned char)(i * 3 + 5);
    }
    for (unsigned i = 0; i < JOIN_BULLET_MOTION; i++) {
        bullet[0].motion[i] = (unsigned char)(i * 9 + 2);
    }
    bullet[1].zone = 0x2003;
    bullet[1].position = 7;
    bullet[1].index = 1;
    bullet[1].flags = JOIN_BULLET_NO_SHOOTER | JOIN_BULLET_NO_MACRO | JOIN_BULLET_NO_MOTION;
    assert(join_solver_shape(solver, 1) && join_bullet_shape(bullet, 2));
    solver[0].reserved = 1;
    assert(!join_solver_shape(solver, 1));
    solver[0].reserved = 0;
    solver[0].flags |= 8u;
    assert(!join_solver_shape(solver, 1));
    solver[0].flags = JOIN_SOLVER_ACTIVE;
    solver[0].pointer[2] = 1u;
    assert(!join_solver_shape(solver, 1));
    solver[0].pointer[2] = 0; /* past the count */
    {
        uint32_t e = solver[0].pointer[0];
        solver[0].pointer[0] = solver[0].pointer[1];
        solver[0].pointer[1] = e;
        assert(!join_solver_shape(solver, 1));
        solver[0].pointer[1] = solver[0].pointer[0];
        solver[0].pointer[0] = e;
    } /* out of offset order */
    {
        uint64_t q = JOIN_SOLVER_BYTES;
        memcpy(solver[0].data + 0x16a0, &q, 8);
        assert(!join_solver_shape(solver, 1));
        q = 0x3e8;
        memcpy(solver[0].data + 0x16a0, &q, 8);
    } /* out of the object */
    solver[0].flags |= JOIN_SOLVER_OVERFLOW;
    assert(!join_solver_shape(solver, 1));
    solver[0].flags = JOIN_SOLVER_ACTIVE | JOIN_SOLVER_UNKNOWN;
    assert(!join_solver_shape(solver, 1));
    solver[0].flags = JOIN_SOLVER_ACTIVE; /* overflow beside a list */
    bullet[1].index = 2;
    assert(!join_bullet_shape(bullet, 2));
    bullet[1].index = 1;
    bullet[1].position = 3;
    assert(!join_bullet_shape(bullet, 2));
    bullet[1].position = 7;
    bullet[1].shooter = 1;
    assert(!join_bullet_shape(bullet, 2));
    bullet[1].shooter = 0;
    bullet[0].macro[40] = 1;
    assert(!join_bullet_shape(bullet, 2));
    bullet[0].macro[40] = 0;
    bullet[1].macro[0] = 'x';
    assert(!join_bullet_shape(bullet, 2));
    bullet[1].macro[0] = 0; /* a name with its bit */
    t.solver = solver;
    t.nsolver = 1;
    t.bullet = bullet;
    t.nbullet = 2;
    /* Version 11 (j1-32's shapes, test_native_gate_join.py golden_v11): an active unit owned by the turret
     * with two primary contacts (the ship, one without a portable ID) and one second contact (the cargo bay),
     * a passive unit of the module, the active sources (the cargo bay pending, an unmapped current one) and a
     * field sector seen by the deadlines module. */
    static join_grav_rec grav[2];
    static join_gravc_rec gravc[3];
    static join_gravs_rec gravs[4];
    memset(grav, 0, sizeof(grav));
    memset(gravc, 0, sizeof(gravc));
    memset(gravs, 0, sizeof(gravs));
    grav[0].portable = 0x2004;
    grav[0].kind = JOIN_GRAV_ACTIVE_VT;
    grav[0].flags = JOIN_GRAV_ACTIVE;
    grav[0].count[0] = 2;
    grav[0].count[1] = 1;
    for (unsigned i = 0x40; i < JOIN_GRAV_BYTES; i++) {
        if (i < 0x68 || i >= 0xa8) {
            grav[0].unit[i] = (unsigned char)(i * 5 + 3);
        }
    }
    grav[1].portable = 0x2005;
    grav[1].kind = JOIN_GRAV_PASSIVE_VT;
    for (unsigned i = 0x40; i < 0x68; i++) {
        grav[1].unit[i] = (unsigned char)(i * 11 + 1);
    }
    gravc[0] = (join_gravc_rec){0x2004, 0, 0, 0x2001, 0, 0};
    gravc[1] = (join_gravc_rec){0x2004, 0, 1, 0, JOIN_GRAVC_UNMAPPED, 0};
    gravc[2] = (join_gravc_rec){0x2004, 1, 0, 0x2003, 0, 0};
    gravs[0] = (join_gravs_rec){0x2003, 0, JOIN_GRAVS_PENDING, 0, 0, 0};
    gravs[1] = (join_gravs_rec){0, 0, JOIN_GRAVS_CURRENT, 0, JOIN_GRAVS_UNMAPPED, 0};
    gravs[2] = (join_gravs_rec){0x2006, 0x4029000000000000ull, JOIN_GRAVS_SECTOR, 7, JOIN_GRAVS_SEEN, 0};
    gravs[3] = (join_gravs_rec){0, 3, JOIN_GRAVS_CURSOR, 40, 0, 0};
    assert(join_grav_shape(grav, 2, gravc, 3, gravs, 4) && join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    gravs[3].value = 40;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 4));
    gravs[3].value = 3; /* a cursor past the list */
    gravs[3].portable = 1;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 4));
    gravs[3].portable = 0;
    {
        join_gravs_rec two[5];
        memcpy(two, gravs, sizeof(gravs));
        two[4] = gravs[3];
        assert(!join_grav_shape(grav, 2, gravc, 3, two, 5));
    } /* twice */
    {   /* behind the cursor the sectors of its round, by key, counted from 0; an empty entry's key may stand twice */
        join_gravs_rec round[8];
        memcpy(round, gravs, sizeof(gravs));
        round[4] = (join_gravs_rec){0x2006, 0, JOIN_GRAVS_LISTED, 0, 0, 0};
        round[5] = (join_gravs_rec){0x8000000000000001ull, 0, JOIN_GRAVS_LISTED, 1, 0, 0};
        round[6] = round[7] = (join_gravs_rec){UINT64_MAX, 0, JOIN_GRAVS_LISTED, 2, 0, 0};
        round[7].index = 3;
        assert(join_grav_shape(grav, 2, gravc, 3, round, 8) && join_grav_shape(grav, 2, gravc, 3, round, 5));
        round[7].index = 4;
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 8)); /* one missing */
        round[7] = gravs[3];
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 8)); /* a second cursor behind them */
        round[7] = gravs[2];
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 8)); /* a field sector behind them */
        round[7] = round[6];
        round[7].index = 3;
        round[7].portable = 0x2007;
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 8)); /* out of order */
        round[4].flags = JOIN_GRAVS_UNMAPPED;
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 5));
        round[4].flags = 0;
        round[4].portable = 0;
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 5));
        round[3] = (join_gravs_rec){0x2006, 0, JOIN_GRAVS_LISTED, 0, 0, 0}; /* without a cursor */
        assert(!join_grav_shape(grav, 2, gravc, 3, round, 4));
    }
    gravc[1].flags = 0;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    gravc[1].flags = JOIN_GRAVC_UNMAPPED; /* a contact 0 without its flag */
    gravc[1].flags = JOIN_GRAVC_DEAD;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3)); /* a dead contact without its ID */
    gravc[1].contact = 0xdead;
    assert(join_grav_shape(grav, 2, gravc, 3, gravs, 3)); /* a dead contact: its runtime ID */
    gravc[1].flags = JOIN_GRAVC_DEAD | JOIN_GRAVC_UNMAPPED;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3)); /* both flags */
    gravc[1].flags = 4;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    gravc[1].contact = 0;
    gravc[1].flags = JOIN_GRAVC_UNMAPPED;
    assert(!join_grav_shape(grav, 2, gravc, 2, gravs, 3)); /* a counted contact missing */
    grav[1].count[0] = 1;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    grav[1].count[0] = 0; /* contacts on a passive unit */
    grav[1].portable = 0x2004;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    grav[1].portable = 0x2005; /* one owner twice */
    gravs[0].flags = JOIN_GRAVS_SEEN;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    gravs[0].flags = 0; /* SEEN on a source */
    gravs[2].index = 0;
    gravs[2].kind = JOIN_GRAVS_PENDING;
    assert(!join_grav_shape(grav, 2, gravc, 3, gravs, 3));
    gravs[2].index = 7;
    gravs[2].kind = JOIN_GRAVS_SECTOR;
    t.grav = grav;
    t.ngrav = 2;
    t.gravc = gravc;
    t.ngravc = 3;
    t.gravs = gravs;
    t.ngravs = 4;
    /* Version 12 (test_native_gate_join.py golden_v12): the turret's spline model with one route entry owning
     * a spline of one segment and one pair, one segment and two pairs in its first embedded spline; one
     * sector's zone neighbours (two zones each other's, one none); the published view poses of two radar
     * objects (the first in both views, its other view without a pose). */
    static join_splm_rec splm[1];
    static join_splme_rec splme[1];
    static join_spline_rec splmseg[4];
    static join_gravn_rec gravn[3];
    static join_gravp_rec gravp[3];
    memset(gravp, 0, sizeof(gravp));
    gravp[0].portable = 0x2003;
    gravp[0].flags = JOIN_GRAVP_PRESENT;
    for (unsigned i = 0; i < 0x40; i++) {
        gravp[0].pose[i] = (unsigned char)(i * 17 + 3);
    }
    gravp[1].portable = 0x2003;
    gravp[1].rel = 1;
    gravp[2].portable = 0x2006;
    gravp[2].flags = JOIN_GRAVP_PRESENT;
    for (unsigned i = 0; i < 0x40; i++) {
        gravp[2].pose[i] = (unsigned char)(i * 19 + 5);
    }
    assert(join_gravp_shape(gravp, 3));
    {
        join_gravp_rec bad[3];
        memcpy(bad, gravp, sizeof(bad));
        bad[1].pose[5] = 1;
        assert(!join_gravp_shape(bad, 3)); /* a pose without PRESENT */
        memcpy(bad, gravp, sizeof(bad));
        bad[1].rel = 2;
        assert(!join_gravp_shape(bad, 3)); /* a third view */
        memcpy(bad, gravp, sizeof(bad));
        bad[0] = gravp[1];
        bad[1] = gravp[0];
        assert(!join_gravp_shape(bad, 3)); /* out of order */
        memcpy(bad, gravp, sizeof(bad));
        bad[2].flags = 2;
        assert(!join_gravp_shape(bad, 3));
    }
    static join_gravq_rec gravq[3];
    memset(gravq, 0,
           sizeof(gravq)); /* the radar worker's pending posts: a has_scanned post, an unmapped source, another kind */
    gravq[0] = (join_gravq_rec){0x2003, 0, 3, 0, JOIN_GRAVQ_EVENT_VT, 0x403c400000000000ull, {0, 0}};
    gravq[1] = (join_gravq_rec){0,     1, 3, JOIN_GRAVQ_UNMAPPED, JOIN_GRAVQ_EVENT_VT, 0x403c400000000000ull,
                                {0, 0}};
    gravq[2] = (join_gravq_rec){0x2006, 2, 1, JOIN_GRAVQ_OTHER, 0, 0, {0x55, 0}};
    assert(join_gravq_shape(gravq, 3));
    {
        join_gravq_rec bad[3];
        memcpy(bad, gravq, sizeof(bad));
        bad[1].index = 2;
        assert(!join_gravq_shape(bad, 3));
        memcpy(bad, gravq, sizeof(bad));
        bad[1].portable = 0x2004;
        assert(!join_gravq_shape(bad, 3));
        memcpy(bad, gravq, sizeof(bad));
        bad[2].flags = 4;
        assert(!join_gravq_shape(bad, 3));
    }
    static join_jobe_rec jobe[1];
    memset(jobe, 0, sizeof(jobe)); /* the job engine's schedule: last run 23.25, cursor xenon_miner_1 */
    jobe[0].last = 0x4037400000000000ull;
    jobe[0].flags = JOIN_JOBE_ENABLED | JOIN_JOBE_RUNNING;
    jobe[0].len = 13;
    memcpy(jobe[0].cursor, "xenon_miner_1", 13);
    assert(join_jobe_shape(jobe, 1) && join_jobe_shape(jobe, 0));
    static join_evqt_rec evqt[3];
    memset(evqt, 0,
           sizeof(evqt)); /* three pending events: two of one source, one of a source without a key */
    {
        double t = 40.0;
        evqt[0] = (join_evqt_rec){0, 0x2ac1710u, 0x20du, 0, JOIN_EVQT_UNMAPPED, 0};
        memcpy(&evqt[0].time, &t, 8);
        t = 31.5;
        evqt[1] = (join_evqt_rec){0x2001, 0x2ac17b8u, 0x215u, 1, 0, 0};
        memcpy(&evqt[1].time, &t, 8);
        t = 30.25;
        evqt[2] = (join_evqt_rec){0x2001, 0x2baf650u, 0x20fu, 0, 0, 0};
        memcpy(&evqt[2].time, &t, 8);
    }
    assert(join_evqt_shape(evqt, 3) && join_evqt_shape(evqt, 0));
    static join_gravd_rec gravd[2];
    gravd[0] = (join_gravd_rec){0x2001, 0x2003, 0, 0};
    gravd[1] = (join_gravd_rec){0x2001, 0, 1, JOIN_GRAVD_NONE};
    assert(join_gravd_shape(gravd, 2));
    {
        join_gravd_rec bad[2] = {gravd[1], gravd[0]};
        assert(!join_gravd_shape(bad, 2));
        bad[0] = gravd[0];
        bad[1] = gravd[1];
        bad[1].flags = 0;
        assert(!join_gravd_shape(bad, 2));
    }
    static join_viewk_rec viewk[2];
    static join_viewkc_rec viewkc[2];
    viewk[0] = (join_viewk_rec){0x2002, 0, 0, 0x10042u, 1};
    viewk[1] = (join_viewk_rec){0x2002, 1, JOIN_VIEWK_UNMAPPED, 0x10042u, 1};
    viewkc[0] = (join_viewkc_rec){0x2002, 0x2003, 0, 0};
    viewkc[1] = (join_viewkc_rec){0x2002, 0, 1, 0};
    assert(join_viewk_shape(viewk, 2, viewkc, 2) && join_viewk_shape(viewk, 0, viewkc, 0) &&
           !join_viewk_shape(viewk, 2, viewkc, 1));
    {
        join_viewk_rec bad[2] = {viewk[1], viewk[0]};
        assert(!join_viewk_shape(bad, 2, viewkc, 2));
        bad[0] = viewk[0];
        bad[1] = viewk[1];
        bad[1].flags = 0;
        assert(!join_viewk_shape(bad, 2, viewkc, 2));
        bad[1] = viewk[1];
        bad[0].flags = JOIN_VIEWK_UNREAD;
        assert(!join_viewk_shape(bad, 2, viewkc, 2));
    }
    {
        join_viewkc_rec bad[2] = {viewkc[1], viewkc[0]};
        assert(!join_viewk_shape(viewk, 2, bad, 2));
    }
    static join_viewf_rec viewf[2];
    viewf[0] = (join_viewf_rec){0x2001, {0x10058u, 0x10058u}, {1u, 1u}};
    viewf[1] = (join_viewf_rec){0x2002, {0x10042u, 0x10042u}, {6u, 6u}};
    static join_viewp_rec viewp[1];
    viewp[0].portable = 0x2001;
    for (unsigned k = 0; k < 64u; k++) {
        viewp[0].pose[k] = (unsigned char)k;
    }
    static join_shoot_rec shoot[1];
    memset(shoot, 0, sizeof(shoot));
    shoot[0].portable = 0x2001;
    shoot[0].lastshot = 0x4039d983c465091eull;
    shoot[0].ctl[0] = 0x403c2ed916872ba4ull;
    shoot[0].ctl[1] = 0x403c26508dfea31bull;
    shoot[0].ctl[2] = 0x3f9eb851e0000000ull;
    shoot[0].ctl[3] = 0x403c2ed916872ba4ull;
    shoot[0].ctl[4] = 0x403bf31d5acb6fe5ull;
    for (unsigned k = 0; k < 32u; k++) {
        shoot[0].aim[k] = (unsigned char)k;
    }
    shoot[0].ctl_vt = 0x2b7fcc0u;
    shoot[0].tol = 0x3db2b8c2u;
    shoot[0].wflags[0] = shoot[0].wflags[1] = shoot[0].wflags[2] = 1;
    shoot[0].cflags[0] = 1;
    shoot[0].has_ctl = 1;
    static join_attk_rec attk[1];
    memset(attk, 0, sizeof(attk));
    attk[0].portable = 0x2001;
    attk[0].attacker = 0x2002;
    attk[0].times[0] = attk[0].times[1] = 0x403b5987f5df8f7bull;
    attk[0].method = 7u;
    static join_livef_rec livef[1];
    livef[0] = (join_livef_rec){0x2001, 0u, 0x20u};
    static join_spec_rec spec[2];
    spec[0] = (join_spec_rec){0x2001, 3u, 0x4fu, 2u, 0u, 0x3fc5555555555555ull, 0x403c26508dfea31bull};
    spec[1] = (join_spec_rec){0x2001, 7u, 0x7fu, 0u, 0u, 0u, 0x403c2ed916872b02ull};
    static join_navc_rec navc[1];
    navc[0].portable = 0x2001;
    for (unsigned k = 0; k < 96u; k++) {
        navc[0].cache[k] = (unsigned char)k;
    }
    static join_jobs_rec jobs[1];
    jobs[0] = (join_jobs_rec){0xcbf29ce484222325ull, 3u, 524u, 0u, 0u};
    static join_gone_rec gone[2] = {{0x6a0adull}, {0x8000000000001234ull}};
    static join_body_rec body[1];
    body[0].portable = 0x2001;
    body[0].which = 0;
    body[0].flags = 3;
    body[0].pad = 1;
    for (unsigned i = 0; i < 8; i++) {
        body[0].pose[i] = 0x3f800000u + i;
        body[0].pre[i] = 0x1000u + i;
        body[0].delta[i] = 0x2000u + i;
    }
    for (unsigned i = 0; i < 23; i++) {
        body[0].motion[i] = 0x40000000u + i;
    }
    static join_bupd_rec bupd[2] = {{0x2001, 0x401c54fdf3b645a2ull}, {0x2003, 0x403c2ed916872ba4ull}};
    static join_ldc_rec ldc[1];
    ldc[0].portable = 0x2001;
    for (unsigned i = 0; i < JOIN_LDC_STATE; i++) {
        ldc[0].state[i] = (unsigned char)i;
    }
    static join_nmesh_rec nmesh[4] = {{0xa5ec412f2588ab8dull}, {16}, {0x1234}, {0x5678}};
    static join_noct_rec noct[4] = {{3, 1, 0, 0x67a818fdb1644740ull, 0, 0, JOIN_NOCT_HEAD, 0, 0},
                                    {1, 0x2001, 12, 1, 2, 1, JOIN_NOCT_ENTRY, 0, 0},
                                    {2, 0x2003, 12, 0, 2, 0, JOIN_NOCT_ENTRY, 1, 0},
                                    {0xffffffffffffffffull, 0x2001, 0, 0, 2, 1, JOIN_NOCT_HIDDEN, 0, 0}};
    static join_navt_rec navt[1];
    navt[0].portable = 0x2001;
    for (unsigned i = 0; i < 2 * JOIN_NAVT_VECTORS * 3; i++) {
        navt[0].xyz[i / 15][i % 15] = 0x3f800000u + i;
    }
    {
        join_evqt_rec bad[3] = {evqt[1], evqt[0], evqt[2]};
        assert(!join_evqt_shape(bad, 3));
        memcpy(bad, evqt, sizeof(bad));
        bad[0].flags = 0;
        assert(!join_evqt_shape(bad, 3));
        memcpy(bad, evqt, sizeof(bad));
        bad[1].flags = 8;
        assert(!join_evqt_shape(bad, 3));
    }
    {
        join_jobe_rec bad = jobe[0];
        bad.cursor[5] = ' ';
        assert(!join_jobe_shape(&bad, 1));
        bad = jobe[0];
        bad.len = 12;
        assert(!join_jobe_shape(&bad, 1));
        bad = jobe[0];
        bad.flags = 8;
        assert(!join_jobe_shape(&bad, 1));
        join_jobe_rec two[2] = {jobe[0], jobe[0]};
        assert(!join_jobe_shape(two, 2));
    }
    memset(splm, 0, sizeof(splm));
    memset(splme, 0, sizeof(splme));
    memset(splmseg, 0, sizeof(splmseg));
    splm[0].portable = 0x2004;
    splm[0].entries[0] = 1;
    splm[0].segments[0] = 1;
    splm[0].pairs[0] = 2;
    for (unsigned i = 0; i < JOIN_SPLM_BYTES; i++) {
        splm[0].model[i] = (unsigned char)(i * 13 + 7);
    }
    splme[0].portable = 0x2004;
    splme[0].flags = JOIN_SPLME_SPLINE;
    splme[0].segments = 1;
    splme[0].pairs = 1;
    for (unsigned i = 8; i < 0x50; i++) {
        splme[0].entry[i] = (unsigned char)(i * 3 + 1);
    }
    for (unsigned i = 8; i < 0x10; i++) {
        splme[0].spline[i] = (unsigned char)(i * 5 + 2);
    }
    for (unsigned i = 0x40; i < 0x50; i++) {
        splme[0].spline[i] = (unsigned char)(i * 5 + 2);
    }
    splmseg[0].portable = 0x2004;
    splmseg[0].part = 0;
    for (unsigned i = 0; i < 0xa0; i++) {
        splmseg[0].data[i] = (i >= 0x10 && i < 0x18) ? 0 : (unsigned char)(i * 7 + 1);
    }
    splmseg[1].portable = 0x2004;
    splmseg[1].part = 1;
    for (unsigned i = 0; i < 16; i++) {
        splmseg[1].data[i] = (unsigned char)(i + 1);
    }
    splmseg[2].portable = 0x2004;
    splmseg[2].part = 4;
    for (unsigned i = 0; i < 0xa0; i++) {
        splmseg[2].data[i] = (i >= 0x10 && i < 0x18) ? 0 : (unsigned char)(i * 9 + 4);
    }
    splmseg[3].portable = 0x2004;
    splmseg[3].part = 5;
    memset(splmseg[3].data, 0x11, 8);
    gravn[0] = (join_gravn_rec){0x2006, 0x2003, 0x2005, 0, 0};
    gravn[1] = (join_gravn_rec){0x2006, 0x2005, 0x2003, 0, 0};
    gravn[2] = (join_gravn_rec){0x2006, 0x2007, 0, JOIN_GRAVN_NONE, 0};
    assert(join_splm_shape(splm, 1, splme, 1, splmseg, 4) && join_gravn_shape(gravn, 3));
    assert(!join_splm_shape(splm, 1, splme, 0, splmseg, 4) &&
           !join_splm_shape(splm, 1, splme, 1, splmseg, 3));
    splmseg[1].data[16] = 1;
    assert(!join_splm_shape(splm, 1, splme, 1, splmseg, 4));
    splmseg[1].data[16] = 0; /* a third pair past the count */
    splme[0].entry[0] = 1;
    assert(!join_splm_shape(splm, 1, splme, 1, splmseg, 4));
    splme[0].entry[0] = 0; /* a pointer left in the entry */
    gravn[2].flags = 0;
    assert(!join_gravn_shape(gravn, 3));
    gravn[2].flags = JOIN_GRAVN_NONE;
    {
        join_gravn_rec swap[3] = {gravn[1], gravn[0], gravn[2]};
        assert(!join_gravn_shape(swap, 3));
    }
    t.splm = splm;
    t.nsplm = 1;
    t.splme = splme;
    t.nsplme = 1;
    t.splmseg = splmseg;
    t.nsplmseg = 4;
    t.gravn = gravn;
    t.ngravn = 3;
    t.gravp = gravp;
    t.ngravp = 3;
    t.gravq = gravq;
    t.ngravq = 3;
    t.jobe = jobe;
    t.njobe = 1;
    t.evqt = evqt;
    t.nevqt = 3;
    t.gravd = gravd;
    t.ngravd = 2;
    t.viewk = viewk;
    t.nviewk = 2;
    t.viewkc = viewkc;
    t.nviewkc = 2;
    t.viewf = viewf;
    t.nviewf = 2;
    t.viewp = viewp;
    t.nviewp = 1;
    t.shoot = shoot;
    t.nshoot = 1;
    t.attk = attk;
    t.nattk = 1;
    t.livef = livef;
    t.nlivef = 1;
    t.spec = spec;
    t.nspec = 2;
    t.navc = navc;
    t.nnavc = 1;
    t.jobs = jobs;
    t.njobs = 1;
    t.gone = gone;
    t.ngone = 2;
    t.body = body;
    t.nbody = 1;
    t.bupd = bupd;
    t.nbupd = 2;
    t.ldc = ldc;
    t.nldc = 1;
    t.navt = navt;
    t.nnavt = 1;
    t.nmesh = nmesh;
    t.nnmesh = 4;
    t.noct = noct;
    t.nnoct = 4;
    static join_agtt_rec agtt[2] = {{0x2001, {0x401c54fdf3b645a2ull, 0, 0x4028a1f671529a3eull}},
                                    {0x2004, {0xbff0000000000000ull, 0, 0}}};
    t.agtt = agtt;
    t.nagtt = 2;
    static join_agcb_rec agcb[1];
    agcb[0].portable = 0x2001;
    for (unsigned i = 0; i < JOIN_AGCB_BYTES; i++) {
        agcb[0].block[i] = (unsigned char)i;
    }
    t.agcb = agcb;
    t.nagcb = 1;
    static join_pbnk_rec pbnk[1];
    pbnk[0].portable = 0x2001;
    for (unsigned role = 0; role < 2; role++) {
        join_nav_bank *b = &pbnk[0].bank[role];
        for (unsigned i = 0; i < 18; i++) {
            b->xyz[i] = 0x3f800000u + i;
        }
        b->ref[0] = 0x2003;
        b->ref[1] = 0;
        b->eta = 0x4000000000000000ull;
        b->pending_ref = 0;
        b->pending_count = 1;
        b->mode = 3;
        b->arrived = 1;
        b->notified = 0;
        b->layer = 2;
        b->pending_state = 1;
    }
    for (unsigned i = 0; i < 30; i++) {
        pbnk[0].tail[i / 15][i % 15] = 0x40000000u + i;
    }
    t.pbnk = pbnk;
    t.npbnk = 1;
    static join_pend_rec pend[2] = {{0x2001, 0x19u, 0}, {0x2004, 0x8u, 0}};
    t.pend = pend;
    t.npend = 2;
    static join_gravb_rec gravb[2] = {{0x16, 0, {0x454b1b00u, 0x4638f638u, 0x48a34182u}},
                                      {0x16, 2, {0x454b1b00u, 0x4638f638u, 0x48970c82u}}};
    t.gravb = gravb;
    t.ngravb = 2;
    static join_viewl_rec viewl[2] = {{0x2001, 1, 1, {0}}, {0x2004, 1, 0, {0}}};
    t.viewl = viewl;
    t.nviewl = 2;
    static join_ikv_rec ikv[2];
    memset(ikv, 0, sizeof(ikv));
    ikv[0].portable = ikv[1].portable = 0x2001;
    ikv[1].joint = 1;
    for (unsigned k = 0; k < JOIN_IKV_STATE; k++) {
        ikv[0].state[k] = (unsigned char)(k + 1);
    }
    t.ikv = ikv;
    t.nikv = 2;
    static join_rcnt_rec rcnt[1] = {{0x8000000000002001ull, 31, 0}};
    t.rcnt = rcnt;
    t.nrcnt = 1;
    static join_ecos_rec ecos[1] = {{0x2001ull, 612.5, 70.25}};
    t.ecos = ecos;
    t.necos = 1;
    static join_shpw_rec shpw[1] = {{0x2001ull, {1, 2, 3, 4, 5, 6}}};
    t.shpw = shpw;
    t.nshpw = 1;
    static join_trdn_rec trdn[1] = {{0x2001ull, 88.5}};
    t.trdn = trdn;
    t.ntrdn = 1;
    static join_npca_rec npca[1];
    npca[0].portable = 0x2001ull;
    npca[0].flags = 3u;
    npca[0].index = 12u;
    for (unsigned k = 0; k < JOIN_NPCA_BYTES; k++) {
        npca[0].stamps[k] = (unsigned char)k;
    }
    t.npca = npca;
    t.nnpca = 1;
    static join_jobg_rec jobg[1] = {{0x2001ull, 0x1234ull}};
    t.jobg = jobg;
    t.njobg = 1;
    static join_code_rec code[1] = {{77u, 0x123456u}};
    t.code = code;
    t.ncode = 1;
    static join_engr_rec engr[1] = {{0x2001ull, 37.25, 0x13f800000ull, 36.5, 0x410c0000u, 0}};
    t.engr = engr;
    t.nengr = 1;
    static join_shgr_rec shgr[1] = {{0x2001ull, 0x2002ull, 7u, 0u, 888.0, 7.25}};
    t.shgr = shgr;
    t.nshgr = 1;
    static join_bnds_rec bnds[1] = {{0x2001ull,
                                     {0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, 16,
                                      17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33,
                                      34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50},
                                     0u}};
    t.bnds = bnds;
    t.nbnds = 1;
    static join_omgs_rec omgs[1];
    omgs[0].portable = 0x2001ull;
    omgs[0].which = 0;
    omgs[0].pad = 0;
    for (unsigned i = 0; i < JOIN_OMGS_BYTES; i++) {
        omgs[0].data[i] = (unsigned char)i;
    }
    t.omgs = omgs;
    t.nomgs = 1;
    static join_resv_rec resv[1];
    resv[0].zone = 0x2001ull;
    resv[0].owner = 0x2002ull;
    resv[0].index = 3u;
    resv[0].expiry = 12.5;
    for (unsigned i = 0; i < JOIN_RESV_BOX_BYTES; i++) {
        resv[0].box[i] = (unsigned char)i;
    }
    t.resv = resv;
    t.nresv = 1;
    static join_solver_rec pcsv[1];
    memset(pcsv, 0, sizeof(pcsv));
    pcsv[0].portable = 0x2001ull;
    pcsv[0].kind = PSLOT_VTABLE;
    pcsv[0].pointers = 1;
    pcsv[0].pointer[0] = (0x18u / 8u) << 1;
    pcsv[0].data[0x18] = 0x40;
    t.pcsv = pcsv;
    t.npcsv = 1;
    static join_conn_rec conn[1];
    conn[0].owner = 0x2001ull;
    conn[0].id = 0x163e5cull;
    conn[0].peer_owner = 0x2002ull;
    conn[0].peer_id = 0x163e5dull;
    t.conn = conn;
    t.nconn = 1;
    static join_warp_rec warp[1];
    warp[0].portable = 0x2001ull;
    warp[0].time = 0x405b0bb645a1c9c6ull;
    warp[0].index = 0;
    warp[0].flags = 0;
    for (unsigned k = 0; k < 0x40; k++) {
        warp[0].xform[k] = (unsigned char)(0x80 + k);
    }
    t.warp = warp;
    t.nwarp = 1;
    static join_ares_rec ares[1];
    memset(ares, 0, sizeof(ares));
    ares[0].portable = 0x2001ull;
    ares[0].ref[0] = 0x2002ull;
    for (unsigned k = 8; k < 0x60; k++) {
        ares[0].bank[0][k] = (unsigned char)k;
        ares[0].bank[1][k] = (unsigned char)(0x60 + k);
    }
    t.ares = ares;
    t.nares = 1;
    static join_lstn_rec lstn[1];
    memset(lstn, 0, sizeof(lstn));
    lstn[0].source = 0x2001ull;
    lstn[0].owner = 0x2002ull;
    lstn[0].script = 0x7d7d6d0full;
    lstn[0].type = 306;
    lstn[0].kind = 2;
    t.lstn = lstn;
    t.nlstn = 1;
    static join_undk_rec undk[1];
    memset(undk, 0, sizeof(undk));
    undk[0].portable = 0x2001ull;
    undk[0].ref = 0x2002ull;
    for (unsigned k = 0; k < JOIN_UNDK_BYTES; k++) {
        undk[0].state[k] = (unsigned char)(0x10 + k);
    }
    memset(undk[0].state + 8, 0, 8);
    t.undk = undk;
    t.nundk = 1;
    static join_srcs_rec srcs[1];
    memset(srcs, 0, sizeof(srcs));
    srcs[0].owner = 0x2001ull;
    srcs[0].script = 0x7d7d6d0full;
    srcs[0].source = 0x2002ull;
    srcs[0].kind = 1;
    t.srcs = srcs;
    t.nsrcs = 1;
    static join_fobj_rec fobj[1];
    memset(fobj, 0, sizeof(fobj));
    fobj[0].region = 0x2001ull;
    fobj[0].object = 0x2002ull;
    fobj[0].field = 42;
    t.fobj = fobj;
    t.nfobj = 1;
    static join_cuei_rec cuei[1];
    memset(cuei, 0, sizeof(cuei));
    cuei[0].runtime = 0x162569ull;
    cuei[0].ordinal = 690475u;
    t.cuei = cuei;
    t.ncuei = 1;
    static join_anis_rec anis[1];
    memset(anis, 0, sizeof(anis));
    anis[0].portable = 0x2001ull;
    anis[0].part = 3;
    anis[0].stages = 1;
    anis[0].flags = 1;
    anis[0].first = 2;
    anis[0].sig = 0x12345678u;
    anis[0].start = 0x40857c0000000000ull;
    anis[0].w78 = anis[0].w80 = 0xbff0000000000000ull;
    anis[0].keys[0] = anis[0].state = 0x1111ull;
    anis[0].next = 0x2222ull;
    t.anis = anis;
    t.nanis = 1;
    static join_anil_rec anil[1];
    memset(anil, 0, sizeof(anil));
    anil[0].portable = 0x2001ull;
    anil[0].part = 3;
    anil[0].flag = 1;
    anil[0].cls = 0x2c78290u;
    anil[0].target = 0x2003ull;
    t.anil = anil;
    t.nanil = 1;
    static join_zref_rec zref[2];
    memset(zref, 0, sizeof(zref));
    zref[0].zone = 0x2001ull;
    zref[0].count = 3;
    zref[0].time = 41.5;
    zref[1].zone = 0x2004ull;
    zref[1].time = 7.25;
    t.zref = zref;
    t.nzref = 2;
    static join_sref_rec sref[2];
    memset(sref, 0, sizeof(sref));
    sref[0].kind = 1;
    sref[1].kind = 2;
    for (unsigned i = 0; i < 48u; i++) {
        sref[0].value[i] = (unsigned char)i;
    }
    for (unsigned i = 0; i < 16u; i++) {
        sref[1].value[i] = (unsigned char)(0x80u + i);
    }
    t.sref = sref;
    t.nsref = 2;
    static join_pmod_rec pmod[2];
    memset(pmod, 0, sizeof(pmod));
    pmod[0].portable = 0x2002ull;
    pmod[0].next = 0x406a400000000000ull;
    pmod[0].since = 0x4067c00000000000ull;
    pmod[1].portable = 0x2005ull;
    pmod[1].next = 0x4069000000000000ull;
    t.pmod = pmod;
    t.npmod = 2;
    static join_need_rec need[3];
    memset(need, 0, sizeof(need));
    need[0].portable = 0x2003ull;
    need[0].ware = 0x2b764d8ull;
    need[0].flags = 3;
    need[1].portable = 0x2003ull;
    need[1].ware = 0x1111ull;
    need[1].amount = -25;
    need[1].which = 1;
    need[2].portable = 0x2003ull;
    need[2].ware = 0x2222ull;
    need[2].amount = 7;
    need[2].which = 1;
    t.need = need;
    t.nneed = 3;
    static join_acct_rec acct[2];
    memset(acct, 0, sizeof(acct));
    acct[0].portable = 0x2002ull;
    acct[0].account = 0x124ull;
    acct[1].portable = 0x2004ull;
    acct[1].account = 0xb0ull;
    t.acct = acct;
    t.nacct = 2;
    static join_kids_rec kids[2];
    memset(kids, 0, sizeof(kids));
    kids[0].parent = kids[1].parent = 0x2002ull;
    kids[0].bucket = kids[1].bucket = 5;
    kids[0].child = 0x8000000000000011ull;
    kids[1].child = 0x8000000000000012ull;
    kids[1].index = 1;
    t.kids = kids;
    t.nkids = 2;
    static join_door_rec door[2];
    door[0].portable = 0x2002ull;
    door[0].flags = 1;
    door[1].portable = 0x2005ull;
    door[1].flags = 3;
    t.door = door;
    t.ndoor = 2;
    static join_dron_rec dron[2];
    memset(dron, 0, sizeof(dron));
    dron[0].portable = 0x2002ull;
    dron[0].pending[0] = 0x12;
    dron[0].pending[1] = 0x12;
    dron[0].pending[2] = 0x12;
    dron[0].user = 0x12;
    dron[1].portable = 0x2006ull;
    dron[1].pending[2] = 0x11;
    dron[1].user = 0x10;
    t.dron = dron;
    t.ndron = 2;
    static join_refp_rec refp[2];
    memset(refp, 0, sizeof(refp));
    refp[0].portable = 0x2002ull;
    refp[0].ware = 0x1111ull;
    refp[0].buy = 518;
    refp[0].which = 1;
    refp[1].portable = 0x2002ull;
    refp[1].ware = 0x2222ull;
    refp[1].buy = 95;
    refp[1].which = 1;
    t.refp = refp;
    t.nrefp = 2;
    static join_spwn_rec spwn[1];
    memset(spwn, 0, sizeof(spwn));
    spwn[0].portable = 0x2002ull;
    spwn[0].region = 0x3001ull;
    spwn[0].sector = 0x4001ull;
    spwn[0].field = 3;
    spwn[0].area = 21;
    spwn[0].flags = 3;
    t.spwn = spwn;
    t.nspwn = 1;
    static join_dkey_rec dkey[2];
    memset(dkey, 0, sizeof(dkey));
    dkey[0].portable = 0x2002ull;
    dkey[0].key = 0x3001ull;
    dkey[1].portable = 0x2002ull;
    dkey[1].key = 0x3002ull;
    t.dkey = dkey;
    t.ndkey = 2;
    static join_defr_rec defr[2];
    memset(defr, 0, sizeof(defr));
    defr[0].portable = 0x2002ull;
    defr[0].cls = JOIN_DEFR_ARRIVED;
    defr[0].index = 0;
    defr[0].time = 0x406a1fb0cf87d87full;
    defr[0].stamp = 0x406961d2f1a9fab1ull;
    defr[0].seller = 0x2002ull;
    defr[0].buyer = 0x2005ull;
    defr[0].partner = 0x2002ull;
    defr[0].amount = 500;
    defr[0].flags = JOIN_DEFR_TRADE;
    defr[1].portable = 0x2005ull;
    defr[1].cls = JOIN_DEFR_RETURN;
    defr[1].index = 1;
    defr[1].time = 0x406a22e402bb0bb2ull;
    defr[1].word = 0x20db55294400ull;
    defr[1].flags = JOIN_DEFR_UNIT;
    t.defr = defr;
    t.ndefr = 2;
    static join_bclk_rec bclk[2] = {
            {0x2001ull, 0, 0xee000001u, 17u | 0x80000000u, 0x4069800000000000ull,
             0x4011800000000000ull}, /* an observed note */
            {0x2005ull, 6100u, 0x07000002u, 900u, 0x4069700000000000ull, 0xbff0000000000000ull}};
    t.bclk = bclk;
    t.nbclk = 2;
    static join_hwcf_rec hwcf[3] = {
            {0x2001ull, 0, 2, 0x3f2f68c8u}, {0x2001ull, 1, 2, 0x3f800000u}, {0x2005ull, 0, 0, 0u}};
    t.hwcf = hwcf;
    t.nhwcf = 3;
    join_buf b = {0};
    assert(!join_package_build(&t, &b));
    free(b.data);
    memset(&b, 0, sizeof(b)); /* a version 1 table: no package of this build */
    t.version = JOIN_PACKAGE_VERSION;
    assert(join_package_build(&t, &b));
    unsigned char sha[32];
    char hex[65];
    lockstep_sha256(b.data, b.size, sha);
    hex32(sha, hex);
    if (strcmp(hex, TJ_GOLDEN)) {
        printf("join golden %s\n", hex);
        assert(0);
    }
    { /* the fixture actors' flight sample generations ride the GATE record's former padding */
        join_tables f = t;
        f.gate.flight[3] = 2;
        f.gate.flight[11] = 1;
        join_buf fb = {0};
        assert(join_package_build(&f, &fb));
        join_tables fr;
        const char *fw;
        assert(join_package_parse(fb.data, fb.size, &fr, &fw) && fr.gate.flight[3] == 2 &&
               fr.gate.flight[11] == 1 && !fr.gate.flight[0]);
        join_tables_free(&fr);
        free(fb.data);
    }
    /* RRCS (recycling of the runtime IDs, optional): a package with the saver's state carries it byte
     * for byte, one more section; without it the package is the golden one above */
    {
        static const unsigned char state[] = "RRC1 and the saver's state, any length";
        join_tables f = t;
        f.rrcs = NULL;
        f.nrrcs = 0;
        assert(join_rrcs_pack(&f, state, sizeof(state)) && f.nrrcs == (8u + sizeof(state) + 15u) / 16u);
        join_buf fb = {0};
        assert(join_package_build(&f, &fb) && fb.size == b.size + 48u + (size_t)f.nrrcs * 16u);
        join_tables fr;
        const char *fw;
        size_t n = 0;
        assert(join_package_parse(fb.data, fb.size, &fr, &fw) && !strcmp(fw, "ok") && fr.nrrcs == f.nrrcs);
        const unsigned char *back = join_rrcs_bytes(&fr, &n);
        assert(back && n == sizeof(state) && !memcmp(back, state, n));
        fr.rrcs[f.nrrcs - 1].b[15] ^= 1;
        assert(!join_rrcs_bytes(&fr, &n));
        fr.rrcs[f.nrrcs - 1].b[15] ^= 1; /* padding not zero */
        uint64_t longer = sizeof(state) + 16u;
        memcpy(fr.rrcs, &longer, 8);
        assert(!join_rrcs_bytes(&fr, &n)); /* more than its records hold */
        join_tables_free(&fr);
        /* a record's byte changed (its section hash and the trailer resealed): the bytes differ, the
         * shape check refuses the padding */
        fb.data[fb.size - 32 - 1] ^= 1;
        lockstep_sha256(fb.data + fb.size - 32 - (size_t)f.nrrcs * 16u, (size_t)f.nrrcs * 16u,
                        fb.data + fb.size - 32 - (size_t)f.nrrcs * 16u - 32);
        lockstep_sha256(fb.data, fb.size - 32, fb.data + fb.size - 32);
        assert(!join_package_parse(fb.data, fb.size, &fr, &fw) && !strcmp(fw, "rrcs_shape"));
        join_tables_free(&fr);
        free(fb.data);
        free(f.rrcs);
    }
    /* ATTK's other kinds beside the same object's attack times, byte for byte. A ship's evasion: two of a kind
     * for one ship, a kind nobody knows and a row without its time are refused. A gun's chosen target (none is a
     * choice too) with a time or a method, and an aim point with an attacker or a third time, are refused. */
    {
        static join_attk_rec two[2];
        two[0] = attk[0];
        memset(&two[1], 0, sizeof(two[1]));
        two[1].portable = two[0].portable;
        two[1].times[0] = 0x4093484000000000ull;
        two[1].times[1] = 0x40a80000u;
        two[1].pad = JOIN_ATTK_EVASION;
        for (unsigned bad = 0; bad < 4u; bad++) {
            join_tables f = t;
            join_attk_rec rows[2] = {two[0], two[1]};
            if (bad == 1u) {
                rows[0] = two[1];
            } else if (bad == 2u) {
                rows[1].pad = 5u;
            } else if (bad == 3u) {
                rows[1].times[0] = 0;
            }
            f.attk = rows;
            f.nattk = 2;
            join_buf fb = {0};
            join_tables fr;
            const char *fw;
            assert(join_package_build(&f, &fb) && fb.size == b.size + sizeof(join_attk_rec));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(bad ? !ok && !strcmp(fw, "attk_shape")
                       : ok && fr.nattk == 2 && !memcmp(fr.attk, rows, sizeof(rows)));
            join_tables_free(&fr);
            free(fb.data);
        }
        for (unsigned kind = 0; kind < 8u; kind++) {
            const int refused = kind == 2u || kind == 3u || kind == 6u || kind == 7u;
            join_tables f = t;
            join_attk_rec rows[2] = {two[0], {0}};
            rows[1].portable = two[0].portable;
            rows[1].pad = kind < 4u ? JOIN_ATTK_TARGET : JOIN_ATTK_AIM;
            rows[1].attacker = kind == 1u || kind == 7u ? 0x2002u : 0;
            rows[1].method = kind == 3u;
            rows[1].times[0] = kind == 2u || kind == 5u ? 0x3f8000003f000000ull : 0;
            rows[1].times[2] = kind == 6u;
            f.attk = rows;
            f.nattk = 2;
            join_buf fb = {0};
            join_tables fr;
            const char *fw;
            assert(join_package_build(&f, &fb));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(refused ? !ok && !strcmp(fw, "attk_shape")
                           : ok && fr.nattk == 2 && !memcmp(fr.attk, rows, sizeof(rows)));
            join_tables_free(&fr);
            free(fb.data);
        }
        /* a shooter in two players' lists: one row each; refused: out of order, one twice, without its player,
         * without a time, with a method */
        for (unsigned bad = 0; bad < 6u; bad++) {
            join_tables f = t;
            join_attk_rec rows[3] = {two[0], {0}, {0}};
            for (unsigned k = 1; k < 3u; k++) {
                rows[k].portable = two[0].portable;
                rows[k].pad = JOIN_ATTK_NOTICED;
                rows[k].attacker = 0x2000u + k;
                rows[k].times[0] = 0x4093484000000000ull;
            }
            if (bad == 1u || bad == 2u) {
                rows[1].attacker += bad == 1u ? 2u : 1u;
            } else if (bad == 3u) {
                rows[1].attacker = 0;
            } else if (bad == 4u) {
                rows[2].times[0] = 0;
            } else if (bad == 5u) {
                rows[2].method = 1;
            }
            f.attk = rows;
            f.nattk = 3;
            join_buf fb = {0};
            join_tables fr;
            const char *fw;
            assert(join_package_build(&f, &fb));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(bad ? !ok && !strcmp(fw, "attk_shape")
                       : ok && fr.nattk == 3 && !memcmp(fr.attk, rows, sizeof(rows)));
            join_tables_free(&fr);
            free(fb.data);
        }
        /* a ship missiles fly at; refused: a byte that is none, a row that says nothing, another ship named */
        for (unsigned bad = 0; bad < 4u; bad++) {
            join_tables f = t;
            join_attk_rec row = {.portable = 0x51, .pad = JOIN_ATTK_MISSILES, .times = {2, 1, 0}};
            if (bad == 1u) {
                row.times[1] = 2;
            } else if (bad == 2u) {
                row.times[0] = row.times[1] = 0;
            } else if (bad == 3u) {
                row.attacker = 0x52;
            }
            f.attk = &row;
            f.nattk = 1;
            join_buf fb = {0};
            join_tables fr;
            const char *fw;
            assert(join_package_build(&f, &fb));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(bad ? !ok && !strcmp(fw, "attk_shape") : ok && fr.nattk == 1 && !memcmp(fr.attk, &row, sizeof(row)));
            join_tables_free(&fr);
            free(fb.data);
        }
        /* how hot a gun is; refused: somebody else named, a method, a bit nobody knows */
        for (unsigned bad = 0; bad < 4u; bad++) {
            join_attk_rec row = {.portable = 1, .pad = JOIN_ATTK_HEAT, .times = {1, JOIN_GUN_NEVER, 0}};
            join_tables f = t, fr;
            join_buf fb = {0};
            const char *fw;
            row.attacker = bad == 1u;
            row.method = bad == 2u;
            row.times[2] = bad == 3u ? 1ull << 33 : JOIN_GUN_HEAT_BITS;
            f.attk = &row;
            f.nattk = 1;
            assert(join_package_build(&f, &fb));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(bad ? !ok && !strcmp(fw, "attk_shape")
                       : ok && fr.nattk == 1 && !memcmp(fr.attk, &row, sizeof(row)));
            join_tables_free(&fr);
            free(fb.data);
        }
        test_join_golden_heat(&t);
        /* what a gun's next shot waits for, with a controller and without; refused: somebody else named, a mark nobody
         * knows, an aim or a charge without a controller */
        for (unsigned bad = 0; bad < 5u; bad++) {
            join_tables f = t;
            join_attk_rec rows[2] = {{.portable = 0x41, .pad = JOIN_ATTK_LOAD, .method = JOIN_GUN_LOAD_CTL,
                                      .times = {0x4093484000000000ull, 0xbff0000000000000ull, 0x33f400000ull}},
                                     {.portable = 0x42, .pad = JOIN_ATTK_LOAD, .times = {0, 0, 0x200000000ull}}};
            if (bad == 1u) {
                rows[0].attacker = 0x43;
            } else if (bad == 2u) {
                rows[0].method = 4u;
            } else if (bad == 3u) {
                rows[1].times[2] |= 1u;
            } else if (bad == 4u) {
                rows[1].method = JOIN_GUN_LOAD_CHARGED;
            }
            f.attk = rows;
            f.nattk = 2;
            join_buf fb = {0};
            join_tables fr;
            const char *fw;
            assert(join_package_build(&f, &fb));
            const int ok = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(bad ? !ok && !strcmp(fw, "attk_shape")
                       : ok && fr.nattk == 2 && !memcmp(fr.attk, rows, sizeof(rows)));
            join_tables_free(&fr);
            free(fb.data);
        }
    }
    /* VIEWM (the published motion, optional): two records ride one more section byte for byte; unsorted ones
     * are refused */
    {
        static join_viewm_rec vm[2];
        memset(vm, 0, sizeof(vm));
        vm[0].portable = 0x31;
        vm[1].portable = 0x33;
        for (unsigned k = 0; k < 0x20u; k++) {
            vm[0].motion[0][k] = (unsigned char)(k + 1);
            vm[1].motion[1][k] = (unsigned char)(0x40 + k);
        }
        join_tables f = t;
        f.viewm = vm;
        f.nviewm = 2;
        join_buf fb = {0};
        assert(join_package_build(&f, &fb) && fb.size == b.size + 48u + 2u * sizeof(join_viewm_rec));
        join_tables fr;
        const char *fw;
        assert(join_package_parse(fb.data, fb.size, &fr, &fw) && !strcmp(fw, "ok") && fr.nviewm == 2 &&
               !memcmp(fr.viewm, vm, sizeof(vm)));
        join_tables_free(&fr);
        free(fb.data);
        vm[1].portable = 0x31;
        fb = (join_buf){0};
        assert(join_package_build(&f, &fb));
        assert(!join_package_parse(fb.data, fb.size, &fr, &fw) && !strcmp(fw, "viewm_shape"));
        join_tables_free(&fr);
        free(fb.data);
    }
    { /* PLANS: whole; then the same entry twice, no number, an entry beyond the last, a task of a station's own */
        static const join_plan_rec kept[2] = {{0x31, 0, 0, 0, 2, {1.5f, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1}},
                                              {0x31, 0, 0, 1, 2, {-2.5f, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1}}};
        join_plan_rec plan[2];
        join_tables f = t;
        f.plans = plan;
        f.nplans = 2;
        for (unsigned bad = 0; bad < 5u; bad++) {
            join_tables fr;
            const char *fw;
            join_buf fb = {0};
            memcpy(plan, kept, sizeof(plan));
            if (bad == 1u) {
                plan[1].entry = 0;
            } else if (bad == 2u) {
                plan[1].place[5] = NAN;
            } else if (bad == 3u) {
                plan[1].entry = 2;
            } else if (bad == 4u) {
                plan[1].task = 1;
            }
            assert(join_package_build(&f, &fb) && fb.size == b.size + strlen(JOIN_TEXT_PLANS) + 2u + 4u * sizeof(join_plan_rec));
            const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(read == !bad && !strcmp(fw, bad ? "plans_shape" : "ok"));
            assert(bad || (fr.nplans == 2 && !memcmp(fr.plans, kept, sizeof(kept))));
            /* the line is out of the text again: the probe's Lua gets what its own providers wrote */
            assert(fr.nlua == t.nlua && fr.lua_len == t.lua_len && !memcmp(fr.lua, t.lua ? t.lua : "", t.lua_len));
            join_tables_free(&fr);
            free(fb.data);
        }
    }
    { /* SPOKEN: whole; then a speaker twice, none, a line beyond the last, a time that is none, a strange byte */
        const uint64_t at = join_bits(65732.5), length = join_bits(2.28), due = join_bits(912.05);
        const join_spoken_rec kept[2] = {{0x31, at, length, due, 4, 0, 1, 0x010001u},
                                         {0x32, at, length, 0, 2, 1, 3, 0}};
        join_spoken_rec spoken[2];
        join_tables f = t;
        f.spoken = spoken;
        f.nspoken = 2;
        for (unsigned bad = 0; bad < 8u; bad++) {
            join_tables fr;
            const char *fw;
            join_buf fb = {0};
            memcpy(spoken, kept, sizeof(spoken));
            if (bad == 1u) {
                spoken[1].portable = 0x31;
            } else if (bad == 2u) {
                spoken[0].portable = 0;
            } else if (bad == 3u) {
                spoken[1].index = 3;
            } else if (bad == 4u) {
                spoken[1].start = join_bits(NAN);
            } else if (bad == 5u) {
                spoken[1].event = 2;
            } else if (bad == 6u) {
                spoken[1].state = 0;
            } else if (bad == 7u) {
                spoken[1].due = join_bits(-1.0);
            }
            assert(join_package_build(&f, &fb) &&
                   fb.size == b.size + strlen(JOIN_TEXT_SPOKEN) + 2u + 4u * sizeof(join_spoken_rec));
            const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(read == !bad && !strcmp(fw, bad ? "spoken_shape" : "ok"));
            assert(bad || (fr.nspoken == 2 && !memcmp(fr.spoken, kept, sizeof(kept))));
            assert(fr.nlua == t.nlua && fr.lua_len == t.lua_len && !memcmp(fr.lua, t.lua ? t.lua : "", t.lua_len));
            join_tables_free(&fr);
            free(fb.data);
        }
    }
    { /* SPEAKERS: whole; then a place twice, one behind the last, a next place that is none */
        const join_speaker_rec kept[3] = {{0x31, 0, 2, SPL_KIND_CONV, 0, 1, 0},
                                          {0, 5, 0, SPL_KIND_VOICE, 1, 0, 0},
                                          {0, JOIN_SPEAKERS_MAX, 7, 0, 0, 0, 0}};
        join_speaker_rec speakers[3];
        join_tables f = t;
        f.speakers = speakers;
        f.nspeakers = 3;
        for (unsigned bad = 0; bad < 4u; bad++) {
            join_tables fr;
            const char *fw;
            join_buf fb = {0};
            memcpy(speakers, kept, sizeof(speakers));
            if (bad == 1u) {
                speakers[1].at = 0;
            } else if (bad == 2u) {
                speakers[2].at = JOIN_SPEAKERS_MAX + 1u;
            } else if (bad == 3u) {
                speakers[2].owner = JOIN_SPEAKERS_MAX;
            }
            assert(join_package_build(&f, &fb));
            const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
            assert(read == !bad && !strcmp(fw, bad ? "speakers_shape" : "ok"));
            assert(bad || (fr.nspeakers == 3 && !memcmp(fr.speakers, kept, sizeof(kept))));
            assert(fr.nlua == t.nlua && fr.lua_len == t.lua_len && !memcmp(fr.lua, t.lua ? t.lua : "", t.lua_len));
            join_tables_free(&fr);
            free(fb.data);
        }
    }
    test_join_golden_pickups(&t, b.size);
    test_join_golden_turns(&t, b.size);
    test_join_golden_fuses(&t, b.size);
    test_join_golden_clips(&t, b.size);
    test_join_golden_rows(&t, b.size);
    test_join_golden_scenes(&t, b.size);
    test_join_golden_cells(&t, b.size);
    { /* a record in the text part: taken out from between two providers' lines; cut short, no hex, empty, twice: refused */
        static const struct {
            const char *text, *left;
            uint32_t lines, count;
        } said[] = {{"a=1\nrec=0a0b0c0d10203040\nb=2\n", "a=1\nb=2\n", 3, 2},
                    {"a=1\nrecs=0a0b0c0d\n", "a=1\nrecs=0a0b0c0d\n", 2, 0},
                    {"rec=0a0b0c0d10\n", NULL, 1, 0},
                    {"rec=0A0b0c0d\n", NULL, 1, 0},
                    {"rec=\n", NULL, 1, 0},
                    {"rec=0a0b0c0d\nrec=0a0b0c0d\n", NULL, 2, 0}};
        static const unsigned char want[8] = {0x0a, 0x0b, 0x0c, 0x0d, 0x10, 0x20, 0x30, 0x40};
        for (unsigned i = 0; i < sizeof(said) / sizeof(said[0]); i++) {
            join_tables one;
            void *got = NULL;
            uint32_t n = 0;
            memset(&one, 0, sizeof(one));
            one.lua_len = strlen(said[i].text);
            one.nlua = said[i].lines;
            one.lua = malloc(one.lua_len);
            assert(one.lua);
            memcpy(one.lua, said[i].text, one.lua_len);
            assert(join_text_take(&one, "rec", 4, &got, &n) == (said[i].left != NULL));
            if (said[i].left) {
                assert(n == said[i].count && !memcmp(got ? got : want, want, 4u * n) &&
                       one.nlua == said[i].lines - (n != 0) && one.lua_len == strlen(said[i].left) &&
                       !memcmp(one.lua, said[i].left, one.lua_len));
            }
            free(got);
            join_tables_free(&one);
        }
    }
    join_tables r;
    const char *why;
    assert(join_package_parse(b.data, b.size, &r, &why) && !strcmp(why, "ok"));
    assert(r.nflight == 2 && r.nspline == 2 && !memcmp(r.flight, flight, sizeof(flight)) &&
           !memcmp(r.spline, spline, sizeof(spline)));
    assert(r.nagent == 2 && !memcmp(r.agent, agent, sizeof(agent)) && r.nroute == 3 &&
           !memcmp(r.route, route, sizeof(route)));
    assert(r.nparam == 2 && !memcmp(r.param, param, sizeof(param)) && r.ndock == 1 &&
           !memcmp(r.dock, dock, sizeof(dock)));
    assert(r.nsteer == 1 && !memcmp(r.steer, steer, sizeof(steer)) && r.nsteerpt == 1 &&
           !memcmp(r.steerpt, steerpt, sizeof(steerpt)));
    assert(r.nsolver == 1 && !memcmp(r.solver, solver, sizeof(solver)) && r.nbullet == 2 &&
           !memcmp(r.bullet, bullet, sizeof(bullet)));
    assert(r.ngrav == 2 && !memcmp(r.grav, grav, sizeof(grav)) && r.ngravc == 3 &&
           !memcmp(r.gravc, gravc, sizeof(gravc)) && r.ngravs == 4 && !memcmp(r.gravs, gravs, sizeof(gravs)));
    assert(r.nsplm == 1 && !memcmp(r.splm, splm, sizeof(splm)) && r.nsplme == 1 &&
           !memcmp(r.splme, splme, sizeof(splme)) && r.nsplmseg == 4 &&
           !memcmp(r.splmseg, splmseg, sizeof(splmseg)) && r.ngravn == 3 &&
           !memcmp(r.gravn, gravn, sizeof(gravn)) && r.ngravp == 3 &&
           !memcmp(r.gravp, gravp, sizeof(gravp)) && r.ngravq == 3 &&
           !memcmp(r.gravq, gravq, sizeof(gravq)) && r.njobe == 1 && !memcmp(r.jobe, jobe, sizeof(jobe)) &&
           r.nevqt == 3 && !memcmp(r.evqt, evqt, sizeof(evqt)) && r.ngravd == 2 &&
           !memcmp(r.gravd, gravd, sizeof(gravd)) && r.nviewk == 2 &&
           !memcmp(r.viewk, viewk, sizeof(viewk)) && r.nviewkc == 2 &&
           !memcmp(r.viewkc, viewkc, sizeof(viewkc)) && r.nviewf == 2 &&
           !memcmp(r.viewf, viewf, sizeof(viewf)) && r.nviewp == 1 &&
           !memcmp(r.viewp, viewp, sizeof(viewp)) && r.nshoot == 1 &&
           !memcmp(r.shoot, shoot, sizeof(shoot)) && r.nattk == 1 && !memcmp(r.attk, attk, sizeof(attk)) &&
           r.nlivef == 1 && !memcmp(r.livef, livef, sizeof(livef)) && r.nspec == 2 &&
           !memcmp(r.spec, spec, sizeof(spec)) && r.nnavc == 1 && !memcmp(r.navc, navc, sizeof(navc)) &&
           r.njobs == 1 && !memcmp(r.jobs, jobs, sizeof(jobs)) && r.ngone == 2 &&
           !memcmp(r.gone, gone, sizeof(gone)) && r.nbody == 1 && !memcmp(r.body, body, sizeof(body)) &&
           r.nbupd == 2 && !memcmp(r.bupd, bupd, sizeof(bupd)) && r.nldc == 1 &&
           !memcmp(r.ldc, ldc, sizeof(ldc)) && r.nnavt == 1 && !memcmp(r.navt, navt, sizeof(navt)) &&
           r.nnmesh == 4 && !memcmp(r.nmesh, nmesh, sizeof(nmesh)) && r.nnoct == 4 &&
           !memcmp(r.noct, noct, sizeof(noct)) && r.nagtt == 2 && !memcmp(r.agtt, agtt, sizeof(agtt)) &&
           r.nagcb == 1 && !memcmp(r.agcb, agcb, sizeof(agcb)) && r.npbnk == 1 &&
           !memcmp(r.pbnk, pbnk, sizeof(pbnk)) && r.npend == 2 && !memcmp(r.pend, pend, sizeof(pend)) &&
           r.ngravb == 2 && !memcmp(r.gravb, gravb, sizeof(gravb)) && r.nviewl == 2 &&
           !memcmp(r.viewl, viewl, sizeof(viewl)) && r.nikv == 2 && !memcmp(r.ikv, ikv, sizeof(ikv)) &&
           r.nrcnt == 1 && !memcmp(r.rcnt, rcnt, sizeof(rcnt)) && r.necos == 1 &&
           !memcmp(r.ecos, ecos, sizeof(ecos)) && r.nshpw == 1 && !memcmp(r.shpw, shpw, sizeof(shpw)) &&
           r.ntrdn == 1 && !memcmp(r.trdn, trdn, sizeof(trdn)) && r.nnpca == 1 &&
           !memcmp(r.npca, npca, sizeof(npca)) && r.njobg == 1 && !memcmp(r.jobg, jobg, sizeof(jobg)) &&
           r.ncode == 1 && !memcmp(r.code, code, sizeof(code)) && r.nengr == 1 &&
           !memcmp(r.engr, engr, sizeof(engr)) && r.nshgr == 1 && !memcmp(r.shgr, shgr, sizeof(shgr)) &&
           r.nbnds == 1 && !memcmp(r.bnds, bnds, sizeof(bnds)) && r.nomgs == 1 &&
           !memcmp(r.omgs, omgs, sizeof(omgs)) && r.nresv == 1 && !memcmp(r.resv, resv, sizeof(resv)) &&
           r.npcsv == 1 && !memcmp(r.pcsv, pcsv, sizeof(pcsv)) && r.nconn == 1 &&
           !memcmp(r.conn, conn, sizeof(conn)) && r.nwarp == 1 && !memcmp(r.warp, warp, sizeof(warp)) &&
           r.nares == 1 && !memcmp(r.ares, ares, sizeof(ares)) && r.nlstn == 1 &&
           !memcmp(r.lstn, lstn, sizeof(lstn)) && r.nundk == 1 && !memcmp(r.undk, undk, sizeof(undk)) &&
           r.nsrcs == 1 && !memcmp(r.srcs, srcs, sizeof(srcs)) && r.nfobj == 1 &&
           !memcmp(r.fobj, fobj, sizeof(fobj)) && r.ncuei == 1 && !memcmp(r.cuei, cuei, sizeof(cuei)) &&
           r.nanis == 1 && !memcmp(r.anis, anis, sizeof(anis)) && r.nanil == 1 &&
           !memcmp(r.anil, anil, sizeof(anil)) && r.nzref == 2 && !memcmp(r.zref, zref, sizeof(zref)) &&
           r.nsref == 2 && !memcmp(r.sref, sref, sizeof(sref)) && r.npmod == 2 &&
           !memcmp(r.pmod, pmod, sizeof(pmod)) && r.nneed == 3 && !memcmp(r.need, need, sizeof(need)) &&
           r.nacct == 2 && !memcmp(r.acct, acct, sizeof(acct)) && r.nkids == 2 &&
           !memcmp(r.kids, kids, sizeof(kids)) && r.ndoor == 2 && !memcmp(r.door, door, sizeof(door)) &&
           r.ndron == 2 && !memcmp(r.dron, dron, sizeof(dron)) && r.nrefp == 2 &&
           !memcmp(r.refp, refp, sizeof(refp)) && r.nspwn == 1 && !memcmp(r.spwn, spwn, sizeof(spwn)) &&
           r.ndkey == 2 && !memcmp(r.dkey, dkey, sizeof(dkey)) && r.ndefr == 2 &&
           !memcmp(r.defr, defr, sizeof(defr)) && r.nbclk == 2 && !memcmp(r.bclk, bclk, sizeof(bclk)) &&
           r.nhwcf == 3 && !memcmp(r.hwcf, hwcf, sizeof(hwcf)));
    assert(r.version == 13 && r.nhealth == 2 && r.npose == 1 && !memcmp(r.health, health, sizeof(health)) &&
           !memcmp(r.pose, pose, sizeof(pose)));
    assert(r.npath == 9 && r.nregion == 2 && !memcmp(r.path, path, sizeof(path)) &&
           !memcmp(r.region, region, sizeof(region)));
    assert(r.nshield == 2 && r.nnav == 1 && r.nattn == 2 && r.nkeys == 2 &&
           !memcmp(r.shield, shield, sizeof(shield)) && !memcmp(r.nav, nav, sizeof(nav)) &&
           !memcmp(r.attn, attn, sizeof(attn)) && !memcmp(r.keys, keys, sizeof(keys)));
    assert(r.nids == 2 && r.nctx == 2 && r.nwake == 1 && r.nvec == 1 && r.nmd == 2 && r.nmodules == 2 &&
           r.nlua == 1 && !memcmp(r.lua, lua, r.lua_len) && r.gate.md_seq == 4242 && r.save_bytes == 123456 &&
           !memcmp(r.gate.portable, t.gate.portable, 16) && r.md[1].root == 0x1234 &&
           !memcmp(r.modules, modules, r.modules_len) && !memcmp(r.gate.fixture, t.gate.fixture, 12));
    join_tables_free(&r);
    /* Refusals: the trailer, a section's payload (resealed trailer), the gate's echo of the header, the
     * magic. */
    unsigned char *copy = malloc(b.size);
    memcpy(copy, b.data, b.size);
    copy[b.size - 1] ^= 1;
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "package_sha"));
    join_tables_free(&r);
    size_t ids_payload = 96 + 48 + 256 + 48;
    memcpy(copy, b.data, b.size);
    copy[ids_payload] ^= 1;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_sha"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[16] ^= 1;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "gate_header"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[0] = 'Y';
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "package_magic"));
    join_tables_free(&r);
    /* A view past the last one (the GATE hash and the trailer resealed); a changed view: the portable digest.
     */
    size_t fixture_at = 96 + 48 + offsetof(join_gate_rec, fixture) + 7;
    memcpy(copy, b.data, b.size);
    copy[fixture_at] = SNAPSHOT_VIEWS;
    lockstep_sha256(copy + 96 + 48, 256, copy + 96 + 16);
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "gate_fixture"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[fixture_at] = SNAPSHOT_VIEW_NAV;
    lockstep_sha256(copy + 96 + 48, 256, copy + 96 + 16);
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
    join_tables_free(&r);
    /* A changed record of a portable section with its own hash and the trailer resealed: the portable digest
     * refuses. */
    memcpy(copy, b.data, b.size);
    size_t wake_payload = 96 + 48 + 256 + 48 + 2 * 24 + 48; /* header, GATE, IDS (2 records), the WAKE head */
    copy[wake_payload + 16] ^= 1;
    lockstep_sha256(copy + wake_payload, 40, copy + wake_payload - 32);
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
    join_tables_free(&r);
    /* The world side table: a changed record (its section hash and the trailer resealed) changes the portable
     * digest; records out of portable order refuse; a version 1 header may not carry the world sections. */
    /* the HEALTH payload: before POSE (head + 1 record), SHIELD (2), NAV (1), ATTN (2), KEYS (2), PATH (9),
     * REGION (2), the trailer */
    const size_t v13_tail =
                         48 + sizeof(join_jobe_rec) + 48 /* TURT, empty */ + 48 /* SMOV, empty */ +
                         48 /* BAYF, empty */ + 48 + 3 * sizeof(join_evqt_rec) + 48 +
                         2 * sizeof(join_gravd_rec) + 48 + 2 * sizeof(join_viewk_rec) + 48 +
                         2 * sizeof(join_viewkc_rec) + 48 + 2 * sizeof(join_viewf_rec) + 48 +
                         sizeof(join_viewp_rec) + 48 + sizeof(join_shoot_rec) + 48 + sizeof(join_attk_rec) +
                         48 + sizeof(join_livef_rec) + 48 + 2 * sizeof(join_spec_rec) + 48 +
                         sizeof(join_navc_rec) + 48 + sizeof(join_jobs_rec) + 48 + 2 * sizeof(join_gone_rec) +
                         48 + sizeof(join_body_rec) + 48 + 2 * sizeof(join_bupd_rec) + 48 +
                         sizeof(join_ldc_rec) + 48 + sizeof(join_navt_rec) + 48 + 4 * sizeof(join_nmesh_rec) +
                         48 + 4 * sizeof(join_noct_rec) + 48 + 2 * sizeof(join_agtt_rec) + 48 +
                         sizeof(join_agcb_rec) + 48 + sizeof(join_pbnk_rec) + 48 + 2 * sizeof(join_pend_rec) +
                         48 + 2 * sizeof(join_gravb_rec) + 48 + 2 * sizeof(join_viewl_rec) + 48 +
                         2 * sizeof(join_ikv_rec) + 48 + sizeof(join_rcnt_rec) + 48 + sizeof(join_ecos_rec) +
                         48 + sizeof(join_shpw_rec) + 48 + sizeof(join_trdn_rec) + 48 +
                         sizeof(join_npca_rec) + 48 + sizeof(join_jobg_rec) + 48 + sizeof(join_code_rec) +
                         48 + sizeof(join_engr_rec) + 48 + sizeof(join_shgr_rec) + 48 +
                         sizeof(join_bnds_rec) + 48 + sizeof(join_omgs_rec) + 48 + sizeof(join_resv_rec) +
                         48 + sizeof(join_solver_rec) + 48 + sizeof(join_conn_rec) + 48 +
                         sizeof(join_warp_rec) + 48 + sizeof(join_ares_rec) + 48 + sizeof(join_lstn_rec) +
                         48 + sizeof(join_undk_rec) + 48 + sizeof(join_srcs_rec) + 48 +
                         sizeof(join_fobj_rec) + 48 + sizeof(join_cuei_rec) + 48 + sizeof(join_anis_rec) +
                         48 + sizeof(join_anil_rec) + 48 + 2 * sizeof(join_zref_rec) + 48 +
                         2 * sizeof(join_sref_rec) + 48 + 2 * sizeof(join_pmod_rec) + 48 +
                         3 * sizeof(join_need_rec) + 48 + 2 * sizeof(join_acct_rec) + 48 +
                         2 * sizeof(join_kids_rec) + 48 + 2 * sizeof(join_door_rec) + 48 +
                         2 * sizeof(join_dron_rec) + 48 + 2 * sizeof(join_refp_rec) + 48 +
                         sizeof(join_spwn_rec) + 48 + 2 * sizeof(join_dkey_rec) + 48 +
                         2 * sizeof(join_defr_rec) + 48 + 2 * sizeof(join_bclk_rec) + 48 +
                         3 * sizeof(join_hwcf_rec),
                 v12_tail = (48 + sizeof(join_splm_rec)) + (48 + sizeof(join_splme_rec)) +
                            (48 + 4 * sizeof(join_spline_rec)) + (48 + 3 * sizeof(join_gravn_rec)) +
                            (48 + 3 * sizeof(join_gravp_rec)) + (48 + 3 * sizeof(join_gravq_rec)) + v13_tail,
                 v11_tail = (48 + 2 * sizeof(join_grav_rec)) + (48 + 3 * sizeof(join_gravc_rec)) +
                            (48 + 4 * sizeof(join_gravs_rec)) + v12_tail,
                 v10_tail = (48 + sizeof(join_solver_rec)) + (48 + 2 * sizeof(join_bullet_rec)) + v11_tail,
                 v9_tail = (48 + 832) + (48 + 232) + v10_tail,
                 v8_tail = (48 + 2 * 1168) + (48 + 200) + v9_tail, v7_tail = 48 + 3 * 232 + v8_tail,
                 v6_tail = 48 + 2 * 128 + v7_tail, v5_tail = (48 + 2 * 232) + (48 + 2 * 176) + v6_tail,
                 v4_tail = (48 + 9 * 32) + (48 + 2 * 32);
    size_t health_payload = b.size - 32 - v5_tail - v4_tail - (48 + 64) - (48 + 2 * 40) - (48 + 280) -
                            (48 + 2 * 24) - (48 + 2 * 16) - 2 * 48;
    memcpy(copy, b.data, b.size);
    copy[health_payload + 48 + 24] ^= 1;
    lockstep_sha256(copy + health_payload, 2 * 48, copy + health_payload - 32);
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    memcpy(copy + health_payload, b.data + health_payload + 48, 48);
    memcpy(copy + health_payload + 48, b.data + health_payload, 48);
    lockstep_sha256(copy + health_payload, 2 * 48, copy + health_payload - 32);
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "world_order"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 1;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 2;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 2 header with SHIELD..KEYS */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 3;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 3 header with PATH, REGION */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 4;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 4 header with FLIGHT, SPLINE */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 5;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 5 header with AGENT */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 6;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 6 header with ROUTE */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 7;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 7 header with PARAM, DOCK */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 8;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 8 header with STEER, STEERPT */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 9;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 9 header with SOLVER, BULLET */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 10;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 10 header with GRAV, GRAVC, GRAVS */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 12;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 12 header with JOBE */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    memcpy(copy, b.data, b.size);
    copy[8] = 11;
    lockstep_sha256(copy, b.size - 32, copy + b.size - 32); /* a version 11 header with SPLM..GRAVQ */
    assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "section_head"));
    join_tables_free(&r);
    /* Version 3: a changed NAV record changes the portable digest; KEYS out of (table, key) order and an
     * actor key without its actor refuse (section hash and trailer resealed). */
    {
        size_t keys_payload = b.size - 32 - v5_tail - v4_tail - 2 * 16,
               nav_payload = keys_payload - 48 - (48 + 2 * 24) - 280;
        memcpy(copy, b.data, b.size);
        copy[nav_payload + 32] ^= 1;
        lockstep_sha256(copy + nav_payload, 280, copy + nav_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + keys_payload, b.data + keys_payload + 16, 16);
        memcpy(copy + keys_payload + 16, b.data + keys_payload, 16);
        lockstep_sha256(copy + keys_payload, 32, copy + keys_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "world_order"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memset(copy + keys_payload + 16 + 12, 0, 4);
        lockstep_sha256(copy + keys_payload, 32, copy + keys_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "keys_shape"));
        join_tables_free(&r);
    }
    { /* Version 4: a changed PATH record changes the portable digest; a member out of place refuses (path_shape); REGION out of
       * (region, field) order refuses (world_order); a flagged REGION record refuses (region_shape). Hashes resealed. */
        size_t region_payload = b.size - 32 - v5_tail - 2 * 32,
               path_payload = region_payload - 48 - 9 * 32; /* v5_tail holds AGENT's */
        memcpy(copy, b.data, b.size);
        copy[path_payload + 2 * 32 + 20] ^= 1; /* the flagged batch's cursor index */
        lockstep_sha256(copy + path_payload, 9 * 32, copy + path_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + path_payload + 5 * 32, b.data + path_payload + 6 * 32, 32);
        memcpy(copy + path_payload + 6 * 32, b.data + path_payload + 5 * 32, 32);
        lockstep_sha256(copy + path_payload, 9 * 32, copy + path_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "path_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + region_payload, b.data + region_payload + 32, 32);
        memcpy(copy + region_payload + 32, b.data + region_payload, 32);
        lockstep_sha256(copy + region_payload, 2 * 32, copy + region_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "world_order"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[region_payload + 28] = 1;
        lockstep_sha256(copy + region_payload, 2 * 32, copy + region_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "region_shape"));
        join_tables_free(&r);
    }
    { /* Version 5: a changed FLIGHT state byte changes the portable digest; a SPLINE segment with its vtable bytes set, or out of
       * (portable, part, index) order, refuses (flight_shape). Hashes resealed. */
        size_t spline_payload = b.size - 32 - v6_tail - 2 * 176,
               flight_payload = spline_payload - 48 - 2 * 232;
        memcpy(copy, b.data, b.size);
        copy[flight_payload + 24 + 0x88 - 0x68 + 0x40] ^= 1; /* the linear model's last step time */
        lockstep_sha256(copy + flight_payload, 2 * 232, copy + flight_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[spline_payload + 16 + JOIN_FLIGHT_BEZIER_AT] = 1;
        lockstep_sha256(copy + spline_payload, 2 * 176, copy + spline_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "flight_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + spline_payload, b.data + spline_payload + 176, 176);
        memcpy(copy + spline_payload + 176, b.data + spline_payload, 176);
        lockstep_sha256(copy + spline_payload, 2 * 176, copy + spline_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "flight_shape"));
        join_tables_free(&r);
    }
    { /* Version 6: a changed AGENT value changes the portable digest; AGENT out of FLIGHT's order, an unused flag byte set
       * or a formation past 1 refuses (agent_shape). Hashes resealed. */
        size_t agent_payload = b.size - 32 - v7_tail - 2 * 128;
        memcpy(copy, b.data, b.size);
        copy[agent_payload + 8 + 7 * 4] ^= 1; /* the ship's speed limit +0x364 */
        lockstep_sha256(copy + agent_payload, 2 * 128, copy + agent_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + agent_payload, b.data + agent_payload + 128, 128);
        memcpy(copy + agent_payload + 128, b.data + agent_payload, 128);
        lockstep_sha256(copy + agent_payload, 2 * 128, copy + agent_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "agent_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[agent_payload + offsetof(join_agent_rec, flag) + JOIN_AGENT_FLAG_COUNT] = 1;
        lockstep_sha256(copy + agent_payload, 2 * 128, copy + agent_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "agent_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[agent_payload + 128 + offsetof(join_agent_rec, formation)] = 2;
        lockstep_sha256(copy + agent_payload, 2 * 128, copy + agent_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "agent_shape"));
        join_tables_free(&r);
    }
    { /* Version 7: a changed ROUTE point (its removal time) changes the portable digest; heads out of AGENT's order, the padding
       * byte +0x7f set, the point's index past its length or a reference with its unmapped bit refuses (route_shape). */
        size_t route_payload = b.size - 32 - v8_tail - 3 * 232;
        memcpy(copy, b.data, b.size);
        copy[route_payload + 232 + 64 + 0x58] ^= 1;
        lockstep_sha256(copy + route_payload, 3 * 232, copy + route_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + route_payload, b.data + route_payload + 2 * 232, 232);
        memcpy(copy + route_payload + 232, b.data + route_payload, 232);
        memcpy(copy + route_payload + 2 * 232, b.data + route_payload + 232, 232);
        lockstep_sha256(copy + route_payload, 3 * 232, copy + route_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "route_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[route_payload + 232 + 64 + 0x48 + 0xf] = 1;
        lockstep_sha256(copy + route_payload, 3 * 232, copy + route_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "route_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[route_payload + 232 + offsetof(join_route_rec, index)] = 1;
        lockstep_sha256(copy + route_payload, 3 * 232, copy + route_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "route_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[route_payload + 232 + offsetof(join_route_rec, flags)] |= 1u;
        lockstep_sha256(copy + route_payload, 3 * 232, copy + route_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "route_shape"));
        join_tables_free(&r);
    }
    { /* Version 8: a changed PARAM byte (the own copy's turn rate) or DOCK lane changes the portable digest; PARAM out of AGENT's
       * order, a block's pad set or an ID beside its unmapped bit, DOCK of another controller or an undock record with a dock's
       * vectors refuses (param_shape, dock_shape). Hashes resealed. */
        size_t dock_payload = b.size - 32 - v9_tail - 200, param_payload = dock_payload - 48 - 2 * 1168;
        memcpy(copy, b.data, b.size);
        copy[param_payload + 16 + 2 * JOIN_PARAM_SLOT + JOIN_PARAM_TURN] ^= 1;
        lockstep_sha256(copy + param_payload, 2 * 1168, copy + param_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        memcpy(copy + param_payload, b.data + param_payload + 1168, 1168);
        memcpy(copy + param_payload + 1168, b.data + param_payload, 1168);
        lockstep_sha256(copy + param_payload, 2 * 1168, copy + param_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "param_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[param_payload + 16 + JOIN_PARAMB_PAD] = 1;
        lockstep_sha256(copy + param_payload, 2 * 1168, copy + param_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "param_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[param_payload + 16 + JOIN_PARAMB_ID] = 5; /* the read slot's ID beside its unmapped bit */
        lockstep_sha256(copy + param_payload, 2 * 1168, copy + param_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "param_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[dock_payload + 32 + 4 * 5] ^= 1;
        lockstep_sha256(copy + dock_payload, 200, copy + dock_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        {
            uint32_t other = 0x2c51158u;
            memcpy(copy + dock_payload + 8, &other, 4);
        }
        lockstep_sha256(copy + dock_payload, 200, copy + dock_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "dock_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        {
            uint32_t undock = UNDOCK_CONTROLLER_VTABLE;
            memcpy(copy + dock_payload + 8, &undock, 4);
        }
        lockstep_sha256(copy + dock_payload, 200, copy + dock_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "dock_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[dock_payload + 28] = 2;
        lockstep_sha256(copy + dock_payload, 200, copy + dock_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "dock_shape"));
        join_tables_free(&r);
    }
    { /* Version 9: a changed STEER byte (a model byte) or STEERPT point changes the portable digest; STEER's unused flag bits or a
       * point of another list refuses (steer_shape). Hashes resealed. */
        size_t steerpt_payload = b.size - 32 - v10_tail - 232, steer_payload = steerpt_payload - 48 - 832;
        memcpy(copy, b.data, b.size);
        copy[steer_payload + 48 + 100] ^= 1;
        lockstep_sha256(copy + steer_payload, 832, copy + steer_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[steerpt_payload + 64 + 0x30] ^= 1;
        lockstep_sha256(copy + steerpt_payload, 232, copy + steerpt_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[steer_payload + 8] |= 64;
        lockstep_sha256(copy + steer_payload, 832, copy + steer_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "steer_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[steerpt_payload + 12] = 1; /* the point's list */
        lockstep_sha256(copy + steerpt_payload, 232, copy + steerpt_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "steer_shape"));
        join_tables_free(&r);
    }
    {
        join_tables v1;
        memset(&v1, 0, sizeof(v1));
        v1.version = 1;
        assert(join_version_refused(&v1, JOIN_STRICT) && !join_version_refused(&v1, JOIN_REPORT));
        v1.version = 2;
        assert(join_version_refused(&v1, JOIN_STRICT) && !join_version_refused(&v1, JOIN_REPORT));
        v1.version = 3;
        assert(join_version_refused(&v1, JOIN_STRICT) && !join_version_refused(&v1, JOIN_REPORT) &&
               !strcmp(join_version_name(3), "package_v3"));
        v1.version = 4;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(4), "package_v4"));
        v1.version = 5;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(5), "package_v5"));
        v1.version = 6;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(6), "package_v6"));
        v1.version = 7;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(7), "package_v7"));
        v1.version = 8;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(8), "package_v8"));
        v1.version = 9;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(9), "package_v9"));
        v1.version = 10;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(10), "package_v10"));
        v1.version = 11;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(11), "package_v11"));
        v1.version = 12;
        assert(join_version_refused(&v1, JOIN_STRICT) && !strcmp(join_version_name(12), "package_v12"));
        v1.version = 13;
        assert(!join_version_refused(&v1, JOIN_STRICT));
    }
    { /* Version 10: SOLVER's bytes and BULLET stay out of the portable digest, SOLVER's model kind is in it; a pointer outside the object
       * refuses (solver_shape), a macro with a byte behind its end (bullet_shape). Hashes resealed. */
        size_t bullet_payload = b.size - 32 - v11_tail - 2 * sizeof(join_bullet_rec),
               solver_payload = bullet_payload - 48 - sizeof(join_solver_rec);
        memcpy(copy, b.data, b.size);
        copy[solver_payload + offsetof(join_solver_rec, data) + 0x20] ^= 1;
        lockstep_sha256(copy + solver_payload, sizeof(join_solver_rec), copy + solver_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(join_package_parse(copy, b.size, &r, &why));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[bullet_payload + offsetof(join_bullet_rec, bullet) + 0x20] ^= 1;
        lockstep_sha256(copy + bullet_payload, 2 * sizeof(join_bullet_rec), copy + bullet_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(join_package_parse(copy, b.size, &r, &why));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[solver_payload + offsetof(join_solver_rec, kind)] ^= 1;
        lockstep_sha256(copy + solver_payload, sizeof(join_solver_rec), copy + solver_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "portable_digest"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[solver_payload + offsetof(join_solver_rec, data) + 0x16a0 + 7] = 1;
        lockstep_sha256(copy + solver_payload, sizeof(join_solver_rec), copy + solver_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "solver_shape"));
        join_tables_free(&r);
        memcpy(copy, b.data, b.size);
        copy[bullet_payload + offsetof(join_bullet_rec, macro) + 60] = 1;
        lockstep_sha256(copy + bullet_payload, 2 * sizeof(join_bullet_rec), copy + bullet_payload - 32);
        lockstep_sha256(copy, b.size - 32, copy + b.size - 32);
        assert(!join_package_parse(copy, b.size, &r, &why) && !strcmp(why, "bullet_shape"));
        join_tables_free(&r);
    }
    free(copy);
    free(b.data);
    puts("hot join package: golden bytes shared with native_gate_join.py, hash, shape and portable digest refusals PASS");
}
/* The session's MD heap: every role once, a cancelled entry; 9 entries. */
static void tj_session_heap(tj_world *w) {
    tj_heap_entry(w, 0, 8.0, 40, 1, tj_cue(w, TJ_A));
    tj_heap_entry(w, 1, 9.5, 41, 2, tj_cue(w, TJ_I1));
    tj_heap_entry(w, 2, 9.5, 39, 2, tj_cue(w, TJ_I2));
    tj_heap_entry(w, 3, 8.5, 44, 0, 0);
    tj_heap_entry(w, 4, 12.0, 43, 1, tj_cue(w, TJ_C2));
    tj_heap_entry(w, 5, 12.5, 45, 1, tj_cue(w, TJ_D2));
    tj_heap_entry(w, 6, 13.0, 46, 1, tj_cue(w, TJ_J));
    tj_heap_entry(w, 7, 14.0, 47, 1, tj_cue(w, TJ_F));
    tj_heap_entry(w, 8, 12.0, 42, 1, tj_cue(w, TJ_C1));
}
/* The list of the scripts' timers beside the log at a desync (diagnostics/desync_timers.h): `script` first, which has a
 * deadline and no node, then one row a timer in the tree's order; without the gate nothing is written and the row
 * says why. */
static void test_join_timer_list(uintptr_t script) {
    char folder[MAX_PATH], path[MAX_PATH], out[256], line[160];
    assert(GetTempPathA(sizeof(folder), folder) && GetTempFileNameA(folder, "x4t", 0, path));
    join_engine (*const engine)(void) = join_engine_get;
    const int active = stats.active;
    join_engine_get = tj_engine;
    stats.active = 1;
    const double none = -1.0, missed = 4.5;
    memcpy((void *)(script + JOIN_CTX_DUE), &none, 8);
    tj_set(script, JOIN_CTX_NODE, (uintptr_t)(tj_dir + JOIN_DIR_TREE));
    assert(drows_timers(path, out, sizeof(out)) && strstr(out, "rows=4 ") && strstr(out, " lost=0"));
    memcpy((void *)(script + JOIN_CTX_DUE), &missed, 8);
    assert(drows_timers(path, out, sizeof(out)) && strstr(out, "ok=1 rows=5 evicted=0 cut=0") &&
           strstr(out, " lost=1"));
    memcpy((void *)(script + JOIN_CTX_DUE), &none, 8);
    FILE *file = fopen(path, "rb");
    assert(file && fgets(line, sizeof(line), file) && !strncmp(line, "TIMER_RING_1 tick=", 18));
    unsigned rows = 0;
    double before = 0;
    while (fgets(line, sizeof(line), file) && !strncmp(line, "ROW ", 4)) {
        unsigned long long owner = 0, due = 0;
        unsigned name = 0, reason = 0, flags = 0;
        assert(sscanf(line, "ROW %llx %x %llx %u %u", &owner, &name, &due, &reason, &flags) == 5 && owner);
        if (++rows == 1) {
            assert((flags & DROWS_TIMER_LOST) && join_double(due) == missed);
        } else {
            assert(!(flags & DROWS_TIMER_LOST) && join_double(due) >= before);
            before = join_double(due);
        }
    }
    assert(rows == 5 && before == 7.25 && !strncmp(line, "END rows=5 ", 11));
    fclose(file);
    stats.active = 0;
    assert(!drows_timers(path, out, sizeof(out)) && !strcmp(out, "refused=state"));
    stats.active = active;
    join_engine_get = engine;
    DeleteFileA(path);
}
static void test_join_capture_restore(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    uint64_t (*script)(uintptr_t) = join_script;
    join_key = tj_key_of;
    join_script = tj_script_of;
    static tj_world session, joiner;
    tj_world_build(&session, 0);
    tj_world_build(&joiner, 1);
    /* The session: wakes 1@5.5, 3@5.5 (a tie, 1 first), 0@7.25, 4@6; vector 0 = [4, hole, 0], vector 1 = [3];
     * index 1. */
    tj_install(&session, 9);
    tj_wake(&session, 1, 5.5, 2);
    tj_wake(&session, 3, 5.5, 2);
    tj_wake(&session, 0, 7.25, 1);
    tj_wake(&session, 4, 6.0, 2);
    session.vec[0][0] = (uintptr_t)&session.ctx[4];
    session.vec[0][2] = (uintptr_t)&session.ctx[0];
    session.vec[1][0] = (uintptr_t)&session.ctx[3];
    session.vec[0][3] = 0;
    uint32_t mask = 4;
    memcpy(session.ctx[4].b + JOIN_CTX_MASK, &mask, 4);
    mask = 1;
    memcpy(session.ctx[0].b + JOIN_CTX_MASK, &mask, 4);
    mask = 2;
    memcpy(session.ctx[3].b + JOIN_CTX_MASK, &mask, 4);
    uint32_t index = 1;
    memcpy(tj_dir + JOIN_DIR_VEC_INDEX, &index, 4);
    tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + 8, (uintptr_t)(session.vec[0] + 3));
    tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + 0x18 + 8, (uintptr_t)(session.vec[1] + 1));
    tj_session_heap(&session);
    tj_seq = 48;
    join_engine e = tj_engine();
    join_tables t;
    memset(&t, 0, sizeof(t));
    assert(join_capture_tables(&e, &t));
    /* Every context of the list (not the 2 of the director's +0x148). */
    assert(t.nctx == 6 && t.nwake == 4 && t.nvec == 3 && t.nmd == 8 && t.gate.md_void == 1 &&
           t.gate.md_seq == 48 && t.gate.vec_index == 1 && t.gate.vec0 == 2 && t.gate.vec1 == 1);
    assert(t.wake[0].owner == 0x101001 && t.wake[1].owner == 0x101003 && join_double(t.wake[3].due) == 7.25 &&
           t.wake[2].owner == 0x101004);
    test_join_timer_list((uintptr_t)&session.ctx[5]);
    assert(t.vec[0].owner == 0x101004 && t.vec[0].position == 0 && t.vec[1].owner == 0x101000 &&
           t.vec[1].position == 1 && t.vec[1].mask == 1 && t.vec[2].vector == 1);
    /* Cue keys (capture order A, I1, I2, C2, D2, J, F, C1): statics by their script and name path (the
     * nameless F by its slot under A); an instance by its static cue's path; the roots I1/I2 by their index
     * in B's created list; the nested C1/C2 by their root and slot; D2 in the same root, another slot; J by
     * its creator E2's key and its index in E2's list. */
    const join_md_rec *m = t.md;
    const uint64_t ka = tj_fnv("TJ_Script.a"), kb = tj_fnv("TJ_Script.b"), kc = tj_fnv("TJ_Script.b.c"),
                   kd = tj_fnv("TJ_Script.b.#1"), ke = tj_fnv("TJ_Script.b.e"), kf = tj_fnv("TJ_Script.a.#0");
    assert(m[0].name == ka && !m[0].root && !m[0].ordinal && m[0].state == 1 && m[1].state == 2);
    assert(m[1].name == kb && m[1].root == (lockstep_mix(kb ^ lockstep_mix(1)) | 1u) && !m[1].ordinal);
    assert(m[2].name == kb && m[2].root == (lockstep_mix(kb ^ lockstep_mix(2)) | 1u) && !m[2].ordinal);
    assert(m[3].name == kc && m[3].root == m[2].root && m[3].ordinal && m[7].name == kc &&
           m[7].root == m[1].root && m[7].ordinal == m[3].ordinal);
    assert(m[4].name == kd && m[4].root == m[2].root && m[4].ordinal && m[4].ordinal != m[3].ordinal);
    assert(m[5].name == ke && m[5].root && m[5].root != m[1].root && m[5].root != m[2].root && !m[5].ordinal);
    assert(m[6].name == kf && !m[6].root && !m[6].ordinal);
    /* The two contexts of entity 5 (runtime 0x9001 -> created) and context 2 (no script) keep distinct keys.
     */
    assert(t.ctx[5].klass == WORLD_KEY_CREATED && t.gate.ambiguous == 0);
    /* The joiner loaded the same world differently: every cue and context at another address, the context
     * list in another order, other wakes and order, other vectors, other heap times, seqs and order. */
    tj_install(&joiner, 8);
    tj_wake(&joiner, 3, 3.0, 2);
    tj_wake(&joiner, 1, 4.0, 2);
    tj_wake(&joiner, 2, 9.0, 1);
    joiner.vec[0][0] = (uintptr_t)&joiner.ctx[0];
    joiner.vec[0][1] = (uintptr_t)&joiner.ctx[4];
    joiner.vec[1][0] = (uintptr_t)&joiner.ctx[3];
    tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + 8, (uintptr_t)(joiner.vec[0] + 2));
    tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + 0x18 + 8, (uintptr_t)(joiner.vec[1] + 1));
    int64_t pos = 0;
    memcpy(joiner.ctx[0].b + JOIN_CTX_VEC, &pos, 8);
    pos = 1;
    memcpy(joiner.ctx[4].b + JOIN_CTX_VEC, &pos, 8);
    pos = 0;
    memcpy(joiner.ctx[3].b + JOIN_CTX_VEC + 8, &pos, 8);
    static const unsigned jroles[8] = {TJ_I2, TJ_C2, TJ_I1, TJ_A, TJ_J, TJ_D2, TJ_F, TJ_C1};
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    tj_seq = 9;
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    assert(join_admit_ai(&e));
    assert(!join_rx.ctx_missing && !join_rx.ctx_extra && join_rx.wake_erased == 3 &&
           join_rx.wake_applied == 4 && !join_rx.wake_missing && join_rx.vec_applied == 3);
    int order[8];
    double dues[8];
    unsigned count;
    tj_tree_order(order, &count, &joiner, dues);
    assert(count == 4 && order[0] == 1 && order[1] == 3 && order[2] == 4 && order[3] == 0 && dues[0] == 5.5 &&
           dues[1] == 5.5 && dues[2] == 6.0 && dues[3] == 7.25);
    double due;
    memcpy(&due, joiner.ctx[2].b + JOIN_CTX_DUE, 8);
    assert(due == -1.0 &&
           tj_get((uintptr_t)&joiner.ctx[2], JOIN_CTX_NODE) == (uintptr_t)(tj_dir + JOIN_DIR_TREE));
    memcpy(&due, joiner.ctx[0].b + JOIN_CTX_DUE, 8);
    assert(due == 7.25);
    assert(joiner.vec[0][0] == (uintptr_t)&joiner.ctx[4] && joiner.vec[0][1] == (uintptr_t)&joiner.ctx[0] &&
           joiner.vec[1][0] == (uintptr_t)&joiner.ctx[3]);
    memcpy(&pos, joiner.ctx[0].b + JOIN_CTX_VEC, 8);
    assert(pos == 1);
    memcpy(&mask, joiner.ctx[4].b + JOIN_CTX_MASK, 4);
    assert(mask == 4);
    memcpy(&index, tj_dir + JOIN_DIR_VEC_INDEX, 4);
    assert(index == 1);
    { /* X4's load queued into its first list only, the second never had a place: the session's context gets one */
        const int64_t none = -1;
        for (unsigned at = 0; at < 0x18; at += 8) {
            tj_set((uintptr_t)tj_dir, JOIN_DIR_VEC + 0x18 + at, 0);
        }
        memcpy(joiner.ctx[3].b + JOIN_CTX_VEC + 8, &none, 8);
        assert(join_admit_ai(&e) && join_rx.vec_applied == 6 && !join_rx.vec_missing);
        const uintptr_t at = tj_get((uintptr_t)tj_dir, JOIN_DIR_VEC + 0x18);
        assert(at && tj_get((uintptr_t)tj_dir, JOIN_DIR_VEC + 0x18 + 8) == at + 8 &&
               tj_get(at, 0) == (uintptr_t)&joiner.ctx[3]);
        assert(tj_get((uintptr_t)tj_dir, JOIN_DIR_VEC + 8) == (uintptr_t)(joiner.vec[0] + 2) &&
               joiner.vec[0][0] == (uintptr_t)&joiner.ctx[4]);
        memcpy(&index, tj_dir + JOIN_DIR_VEC_INDEX, 4);
        memcpy(&mask, joiner.ctx[3].b + JOIN_CTX_MASK, 4);
        assert(index == 1 && mask == 2);
    }
    assert(join_admit_md(&e) && join_rx.md_applied == 8 && !join_rx.md_missing && !join_rx.md_extra &&
           !join_rx.md_ambiguous && tj_seq == 48);
    /* The heap in the session's (time, seq) order with the joiner's own cues. */
    static const unsigned want_roles[8] = {TJ_A, TJ_I2, TJ_I1, TJ_C1, TJ_C2, TJ_D2, TJ_J, TJ_F};
    static const double want_times[8] = {8.0, 9.5, 9.5, 12.0, 12.0, 12.5, 13.0, 14.0};
    static const uint32_t want_seqs[8] = {40, 39, 41, 42, 43, 45, 46, 47};
    for (int i = 0; i < 8; i++) {
        double time;
        uint32_t seq;
        uintptr_t c;
        memcpy(&time, joiner.heap[i], 8);
        memcpy(&seq, joiner.heap[i] + 8, 4);
        memcpy(&c, joiner.heap[i] + 16, 8);
        assert(time == want_times[i] && seq == want_seqs[i] && c == tj_cue(&joiner, want_roles[i]));
    }
    /* Strict refusals: a context the session never had; a heap entry it never had. */
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    uint64_t other = 0x1777;
    memcpy(joiner.ent[5].b + 8, &other, 8);
    assert(!join_admit_ai(&e) && join_rx.ctx_missing == 1 && join_rx.ctx_extra == 1 &&
           !strcmp(join_rx.detail, "contexts_differ"));
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_ai(&e) && join_rx.ctx_missing == 1 && join_rx.wake_applied == 4);
    { /* a waiting script the joiner cannot find: refused by name, also where a missing wake is only counted */
        join_vec_rec lost = t.vec[2];
        lost.owner ^= 1;
        memset(&join_rx, 0, sizeof(join_rx));
        join_rx.t = t;
        join_rx.t.vec = &lost;
        join_rx.t.nvec = 1;
        join_rx.mode = JOIN_REPORT;
        assert(!join_admit_ai(&e) && join_rx.vec_missing == 1 && !strcmp(join_rx.detail, "waiting_scripts:1"));
    }
    uint32_t state = 1;
    memcpy((void *)(tj_cue(&joiner, TJ_C2) + JOIN_CUE_STATE), &state, 4);
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    assert(!join_admit_md(&e) && join_rx.md_missing == 1 && join_rx.md_extra == 1 &&
           !strcmp(join_rx.detail, "md_heap_differs"));
    /* A root created after the save on the joiner only (B's list [I1, X, I2]): I2's index moves, so do its
     * tree's keys. */
    state = 2;
    memcpy((void *)(tj_cue(&joiner, TJ_C2) + JOIN_CUE_STATE), &state, 4);
    uintptr_t grown[3] = {tj_cue(&joiner, TJ_I1), tj_cue(&joiner, TJ_C), tj_cue(&joiner, TJ_I2)};
    tj_vector(tj_cue(&joiner, TJ_B) + JOIN_CUE_INSTANCES, grown, 3);
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_md(&e) && join_rx.md_applied == 4 && join_rx.md_missing == 4 &&
           join_rx.md_extra == 4); /* I2, C2, D2, J */
    join_tables_free(&t);
    memset(&join_rx, 0, sizeof(join_rx));
    for (int i = 0; i < 64; i++) {
        uintptr_t f = tj_get((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10);
        if (!f) {
            break;
        }
        tj_set((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10, tj_get(f, 0x10));
        free((void *)f);
    }
    join_key = key;
    join_script = script;
    puts("hot join side table: every context of the global list, AI tree, wake vectors and MD heap (cues keyed by name paths, "
         "creator lists and sub-cue slots) captured, restored into a world loaded at other addresses in the session's order, "
         "strict refusals PASS");
}
/* A refusal names its record: the part, the site, the counts so far, the record's index and fields, the
 * check. */
static int tj_has(const char *text, const char *format, ...) {
    char want[256];
    va_list list;
    va_start(list, format);
    vsnprintf(want, sizeof(want), format, list);
    va_end(list);
    if (strstr(text, want)) {
        return 1;
    }
    printf("missing '%s' in '%s'\n", want, text);
    return 0;
}
static void test_join_refusals(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    uint64_t (*script)(uintptr_t) = join_script;
    join_key = tj_key_of;
    join_script = tj_script_of;
    static tj_world w;
    join_engine e = tj_engine();
    join_tables t;
#define TJ_REFUSED()              \
    do {                          \
        tj_world_build(&w, 0);    \
        tj_install(&w, 9);        \
        tj_session_heap(&w);      \
        memset(&t, 0, sizeof(t)); \
    } while (0)
    /* A root missing from its creator's list (md#2 = I2). */
    TJ_REFUSED();
    w.created[0][1] = 0;
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why, "tables:md:22:6/0/0/2,md#2,kind=2,seq=39,time=9.5,cue=%llx,",
                  JOIN_P(tj_cue(&w, TJ_I2))) &&
           tj_has(join_tables_why, "check=creator_index,root=%llx,creator=%llx,created=2,why=-1",
                  JOIN_P(tj_cue(&w, TJ_I2)), JOIN_P(tj_cue(&w, TJ_B))));
    join_tables_free(&t);
    /* A nested cue its parent does not hold in a sub-cue slot (md#4 = C2). */
    TJ_REFUSED();
    w.kids[3][0] = 0;
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why, "tables:md:22:6/0/0/3,md#4,kind=1,seq=43,time=12,cue=%llx,",
                  JOIN_P(tj_cue(&w, TJ_C2))) &&
           tj_has(join_tables_why, "check=slot,cue=%llx,at=%llx,parent=%llx,root=%llx,slots=3,why=-1",
                  JOIN_P(tj_cue(&w, TJ_C2)), JOIN_P(tj_cue(&w, TJ_C2)), JOIN_P(tj_cue(&w, TJ_I2)),
                  JOIN_P(tj_cue(&w, TJ_I2))));
    join_tables_free(&t);
    /* No cue at all; a nested instance without a root; J's creator without a static cue. */
    TJ_REFUSED();
    tj_set(tj_cue(&w, TJ_D2), 0, 0x1234);
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why,
                  "md#5,kind=1,seq=45,time=12.5,cue=%llx,check=cue_vtable,cue=%llx,vtable=1234",
                  JOIN_P(tj_cue(&w, TJ_D2)), JOIN_P(tj_cue(&w, TJ_D2))));
    join_tables_free(&t);
    TJ_REFUSED();
    tj_set(tj_cue(&w, TJ_C2), JOIN_CUE_ROOT, 0);
    assert(!join_capture_tables(&e, &t) && tj_has(join_tables_why, "check=root,cue=%llx,def=%llx,root=0",
                                                  JOIN_P(tj_cue(&w, TJ_C2)), JOIN_P(tj_cue(&w, TJ_C))));
    join_tables_free(&t);
    TJ_REFUSED();
    tj_set(tj_cue(&w, TJ_E2), JOIN_CUE_DEF, 0);
    assert(!join_capture_tables(&e, &t) && tj_has(join_tables_why, "md#6,") &&
           tj_has(join_tables_why, "check=creator_def,root=%llx,creator=%llx,def=0", JOIN_P(tj_cue(&w, TJ_J)),
                  JOIN_P(tj_cue(&w, TJ_E2))));
    join_tables_free(&t);
    /* The context list: a broken back link, a tail that is not the last context, an entry that is no
     * AIScriptContext. */
    TJ_REFUSED();
    tj_set((uintptr_t)&w.ctx[3], JOIN_CTX_PREV, (uintptr_t)&w.ctx[1]);
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why,
                  "tables:ctx:1:0/0/0/0,check=list_prev,index=3,ctx=%llx,prev=%llx,expected=%llx",
                  JOIN_P(&w.ctx[3]), JOIN_P(&w.ctx[1]), JOIN_P(&w.ctx[2])));
    join_tables_free(&t);
    TJ_REFUSED();
    tj_ctx_tail = (uintptr_t)&w.ctx[4];
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why, "tables:ctx:1:0/0/0/0,check=list_tail,count=6,last=%llx,tail=%llx",
                  JOIN_P(&w.ctx[5]), JOIN_P(&w.ctx[4])));
    join_tables_free(&t);
    TJ_REFUSED();
    tj_set((uintptr_t)&w.ctx[4], 0, 0x55);
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why, "tables:ctx:2:4/0/0/0,ctx#4,check=ctx_vtable,ctx=%llx,vtable=55,id=1",
                  JOIN_P(&w.ctx[4])));
    join_tables_free(&t);
    /* A tree node whose context is gone; a tree that counts more nodes than it links. */
    TJ_REFUSED();
    {
        void *node = NULL;
        double due = 5.5;
        uintptr_t gone = (uintptr_t)&w.ent[0];
        tj_insert(tj_dir + JOIN_DIR_TREE, &node, &due, &gone);
        assert(!join_capture_tables(&e, &t) &&
               tj_has(join_tables_why,
                      "tables:wake:11:6/0/0/0,wake#0,check=ctx_vtable,ctx=%llx,vtable=0,id=1000,node=%llx",
                      JOIN_P(&w.ent[0]), JOIN_P(node)));
    }
    join_tables_free(&t);
    TJ_REFUSED();
    tj_wake(&w, 1, 5.5, 2);
    tj_set((uintptr_t)(tj_dir + JOIN_DIR_TREE), JOIN_TREE_SIZE, 2);
    assert(!join_capture_tables(&e, &t) &&
           tj_has(join_tables_why, "tables:wake:14:6/1/0/0,check=tree_count,seen=1,size=2"));
    join_tables_free(&t);
    /* The joiner's admission names its record the same way. */
    TJ_REFUSED();
    assert(join_capture_tables(&e, &t));
    static tj_world j;
    tj_world_build(&j, 1);
    tj_install(&j, 9);
    tj_session_heap(&j);
    j.created[1][1] = 0;
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(!join_admit_md(&e) && join_rx.why == JOIN_WHY_CAPTURE &&
           tj_has(join_rx.detail, "cue_key:md#6,kind=1,seq=46,time=13,cue=%llx,", JOIN_P(tj_cue(&j, TJ_J))) &&
           tj_has(join_rx.detail, "check=creator_index,root=%llx,creator=%llx,created=2,why=-1",
                  JOIN_P(tj_cue(&j, TJ_J)), JOIN_P(tj_cue(&j, TJ_E2))));
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    tj_ctx_head = 0;
    assert(!join_admit_ai(&e) &&
           tj_has(join_rx.detail, "contexts:check=list_tail,count=0,last=0,tail=%llx", JOIN_P(tj_ctx_tail)));
    join_tables_free(&t);
    memset(&join_rx, 0, sizeof(join_rx));
#undef TJ_REFUSED
    for (int i = 0; i < 64; i++) {
        uintptr_t f = tj_get((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10);
        if (!f) {
            break;
        }
        tj_set((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10, tj_get(f, 0x10));
        free((void *)f);
    }
    join_key = key;
    join_script = script;
    puts("hot join refusals name their record: part, site, counts, the record's fields and the check (creator list, sub-cue slot, "
         "cue vtable, root, creator, context list links and entries, tree node and count; the joiner's cue_key and contexts) PASS");
}
/* The static cue path key (J1 j1-7 refused a static cue four levels below a root, every level unnamed: the
 * name map's walk gives up before the late names of the large story scripts). Roles: Story_Criminal Start >
 * Setup > Setup_Character_Maestro > PATCH_AddStoryMentors_Maestro (pending its delayed actions, kind 2) and
 * Story_Thefan Start > Setup (the same names in another script). The joiner's cues lie at other addresses,
 * its strings in the pointer form. */
enum {
    TJS_START,
    TJS_SETUP,
    TJS_CHAR,
    TJS_LEAF,
    TJS_START2,
    TJS_SETUP2,
    TJS_CUES
};
typedef struct {
    tj_cue_t cue[TJS_CUES];
    unsigned char script[2][0x40];
    unsigned char heap[2][24];
    uintptr_t kids[TJS_CUES][1];
    int joiner;
} tj_story;
static uintptr_t tjs_cue(tj_story *s, unsigned role) {
    return (uintptr_t)&s->cue[s->joiner ? TJS_CUES - 1 - role : role];
}
static void tj_story_build(tj_story *s, int joiner) {
    memset(s, 0, sizeof(*s));
    s->joiner = joiner;
    static const char *const names[TJS_CUES] = {
            "Start", "Setup", "Setup_Character_Maestro", "PATCH_AddStoryMentors_Maestro", "Start", "Setup"};
    tj_string((uintptr_t)s->script[0] + JOIN_SCRIPT_NAME, "Story_Criminal", joiner);
    tj_string((uintptr_t)s->script[1] + JOIN_SCRIPT_NAME, "Story_Thefan", joiner);
    for (unsigned r = 0; r < TJS_CUES; r++) {
        uintptr_t c = tjs_cue(s, r);
        uint32_t state = 2;
        double act = 29.0;
        tj_set(c, 0, tj_cue_vt);
        tj_set(c, JOIN_CUE_DEF, c);
        memcpy((void *)(c + JOIN_CUE_STATE), &state, 4);
        memcpy((void *)(c + JOIN_CUE_ACTIVATION), &act, 8);
        tj_set(c, JOIN_CUE_SCRIPT, (uintptr_t)s->script[r < TJS_START2 ? 0 : 1]);
        tj_string(c + JOIN_CUE_NAME, names[r], joiner);
        if (r != TJS_START && r != TJS_START2) { /* the parent and its sub-cue slot */
            uintptr_t parent = tjs_cue(s, r - 1);
            tj_set(c, JOIN_CUE_PARENT, parent);
            s->kids[r][0] = c;
            tj_vector(parent + JOIN_CUE_CHILDREN, s->kids[r], 1);
        }
    }
    double time[2] = {30.0, 31.0};
    uint32_t seq[2] = {11541, 11542}, kind[2] = {2, 1};
    unsigned role[2] = {TJS_LEAF, TJS_SETUP2};
    for (int i = 0; i < 2; i++) {
        int at = joiner ? 1 - i : i;
        double t = joiner ? time[i] - 20.0 : time[i];
        uint32_t q = joiner ? seq[i] - 11000 : seq[i];
        uintptr_t c = tjs_cue(s, role[i]);
        memcpy(s->heap[at], &t, 8);
        memcpy(s->heap[at] + 8, &q, 4);
        memcpy(s->heap[at] + 12, &kind[i], 4);
        memcpy(s->heap[at] + 16, &c, 8);
    }
    memset(tj_sched, 0, sizeof(tj_sched));
    tj_set((uintptr_t)tj_sched, JOIN_MD_HEAP, (uintptr_t)s->heap);
    tj_set((uintptr_t)tj_sched, JOIN_MD_HEAP + 8, (uintptr_t)(s->heap[0] + 48));
}
static void test_join_static_keys(void) {
    static tj_story s, j;
    join_engine e = tj_engine();
    join_tables t;
    memset(&t, 0, sizeof(t));
    const uint64_t leaf =
            tj_fnv("Story_Criminal.Start.Setup.Setup_Character_Maestro.PATCH_AddStoryMentors_Maestro");
    tj_story_build(&s, 0);
    tj_seq = 11543;
    join_keys_reset();
    assert(join_capture_md(&e, &t) && t.nmd == 2 && t.gate.md_seq == 11543);
    assert(t.md[0].name == leaf && !t.md[0].root && !t.md[0].ordinal && t.md[0].kind == 2 &&
           t.md[0].seq == 11541 && t.md[0].state == 2);
    assert(t.md[1].name == tj_fnv("Story_Thefan.Start.Setup") &&
           t.md[1].name != tj_fnv("Story_Criminal.Start.Setup") && !t.md[1].root);
    /* The joiner: the same cues at other addresses, every string behind a pointer, other heap order, times
     * and seqs. */
    tj_story_build(&j, 1);
    tj_seq = 9;
    join_keys_reset();
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    assert(join_admit_md(&e) && join_rx.md_applied == 2 && !join_rx.md_missing && !join_rx.md_extra &&
           !join_rx.md_ambiguous && tj_seq == 11543);
    {
        double time;
        uint32_t seq;
        uintptr_t c;
        memcpy(&time, j.heap[0], 8);
        memcpy(&seq, j.heap[0] + 8, 4);
        memcpy(&c, j.heap[0] + 16, 8);
        assert(time == 30.0 && seq == 11541 && c == tjs_cue(&j, TJS_LEAF));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    /* A nameless cue below the root by its slot (the loader makes none; the fallback is defined). */
    tj_story_build(&s, 0);
    tj_string(tjs_cue(&s, TJS_CHAR) + JOIN_CUE_NAME, "", 0);
    join_keys_reset();
    join_tables_free(&t);
    assert(join_capture_md(&e, &t) &&
           t.md[0].name == tj_fnv("Story_Criminal.Start.Setup.#0.PATCH_AddStoryMentors_Maestro"));
    join_tables_free(&t);
    /* Refusals: the record (j1-7's fields) and the check with the static cue's fields. */
#define TJS_REFUSED(check, ...)                                                          \
    do {                                                                                 \
        join_keys_reset();                                                               \
        assert(!join_capture_md(&e, &t));                                                \
        join_tables_free(&t);                                                            \
        assert(tj_has(join_fault, "md#0,kind=2,seq=11541,time=30,cue=%llx,check=" check, \
                      JOIN_P(tjs_cue(&s, TJS_LEAF)), __VA_ARGS__));                      \
    } while (0)
    uintptr_t L = tjs_cue(&s, TJS_LEAF), S0 = tjs_cue(&s, TJS_START), S1 = tjs_cue(&s, TJS_SETUP),
              S2 = tjs_cue(&s, TJS_CHAR);
    tj_story_build(&s, 0);
    tj_string(S0 + JOIN_CUE_NAME, "", 0);
    TJS_REFUSED("static_root,static=%llx,root=%llx,depth=4", JOIN_P(L), JOIN_P(S0));
    tj_story_build(&s, 0);
    tj_set(S1, JOIN_CUE_SCRIPT, (uintptr_t)s.script[1]);
    TJS_REFUSED("static_parent,static=%llx,at=%llx,depth=2,vtable=%llx,def=%llx,script=%llx,expected=%llx",
                JOIN_P(L), JOIN_P(S1), JOIN_P(tj_cue_vt), JOIN_P(S1), JOIN_P(s.script[1]),
                JOIN_P(s.script[0]));
    tj_story_build(&s, 0);
    tj_set(S2, JOIN_CUE_DEF, L);
    TJS_REFUSED("static_parent,static=%llx,at=%llx,depth=1,vtable=%llx,def=%llx", JOIN_P(L), JOIN_P(S2),
                JOIN_P(tj_cue_vt), JOIN_P(L));
    tj_story_build(&s, 0);
    tj_set(L, JOIN_CUE_SCRIPT, 0);
    TJS_REFUSED("static_script,static=%llx,script=0,size=0", JOIN_P(L));
    tj_story_build(&s, 0);
    tj_string((uintptr_t)s.script[0] + JOIN_SCRIPT_NAME, "", 0);
    TJS_REFUSED("static_script,static=%llx,script=%llx,size=0", JOIN_P(L), JOIN_P(s.script[0]));
    tj_story_build(&s, 0);
    {
        uint64_t cap = 3;
        memcpy((void *)(S2 + JOIN_CUE_NAME + 24), &cap, 8);
    }
    TJS_REFUSED("static_string,static=%llx,at=%llx,size=23", JOIN_P(L), JOIN_P(S2));
    tj_story_build(&s, 0);
    tj_set(S0, JOIN_CUE_PARENT, L);
    TJS_REFUSED("static_depth,static=%llx,at=%llx,depth=64", JOIN_P(L), JOIN_P(L));
    tj_story_build(&s, 0);
    tj_string(S2 + JOIN_CUE_NAME, "", 0);
    tj_vector(S1 + JOIN_CUE_CHILDREN, s.kids[TJS_CHAR], 0);
    TJS_REFUSED("static_slot,static=%llx,at=%llx,parent=%llx,slots=0,why=-1", JOIN_P(L), JOIN_P(S2),
                JOIN_P(S1));
#undef TJS_REFUSED
    /* The joiner names its record the same way (cue_key:). */
    tj_story_build(&s, 0);
    join_keys_reset();
    assert(join_capture_md(&e, &t));
    tj_story_build(&j, 1);
    tj_string(tjs_cue(&j, TJS_START) + JOIN_CUE_NAME, "", 1);
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(!join_admit_md(&e) && join_rx.why == JOIN_WHY_CAPTURE &&
           tj_has(join_rx.detail,
                  "cue_key:md#1,kind=2,seq=541,time=10,cue=%llx,"
                  "check=static_root,static=%llx,root=%llx,depth=4",
                  JOIN_P(tjs_cue(&j, TJS_LEAF)), JOIN_P(tjs_cue(&j, TJS_LEAF)),
                  JOIN_P(tjs_cue(&j, TJS_START))));
    join_tables_free(&t);
    memset(&join_rx, 0, sizeof(join_rx));
    memset(tj_sched, 0, sizeof(tj_sched));
    join_keys_reset();
    puts("hot join static cue keys: script and name path (j1-7's four-level story chain pending kind 2), the same at other "
         "addresses and in the pointer form, another script apart, a nameless sub-cue by its slot; refusals static_root, "
         "static_parent, static_script, static_string, static_depth, static_slot and the joiner's cue_key PASS");
}
/* J1 j1-8: md_applied 243, md_missing 11,987: the save writes a cue's time with six significant digits, so
 * the joiner's activation (+0x1f8) is the session's rounded and only the entries whose activation survives
 * that rounding paired. Now the pairing leaves the activation out and the admission gives each paired cue the
 * session's bits back; one further off than the rounding counts far (strict refuses). Unpaired entries are
 * classified by the first key part without a counterpart and sampled with every key part, contexts too. */
static int tj_row_has(const char *needle) {
    for (unsigned i = 1; join_unpaired_row(i); i++) {
        if (strstr(join_unpaired_row(i), needle)) {
            return 1;
        }
    }
    printf("no unpaired row with '%s' among %u\n", needle, join_rx.nrows);
    for (unsigned i = 1; join_unpaired_row(i); i++) {
        printf("  %s\n", join_unpaired_row(i));
    }
    fflush(stdout);
    return 0;
}
static double tj_g6(double v) {
    char text[32];
    snprintf(text, sizeof(text), "%g", v);
    return strtod(text, NULL);
}
static void test_join_activation_rows(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    uint64_t (*script)(uintptr_t) = join_script;
    join_key = tj_key_of;
    join_script = tj_script_of;
    static tj_world session, joiner;
    tj_world_build(&session, 0);
    tj_world_build(&joiner, 1);
    /* The session's activations as a running clock leaves them (28.199666...), the joiner's as the save wrote
     * them. */
    double acts[TJ_CUES];
    unsigned differ = 0;
    for (unsigned r = 0; r < TJ_CUES; r++) {
        acts[r] = r % 3 == 0 ? 10.0 + r : 28.0 + r + 1.0 / 3.0;
        memcpy((void *)(tj_cue(&session, r) + JOIN_CUE_ACTIVATION), &acts[r], 8);
        double loaded = tj_g6(acts[r]);
        memcpy((void *)(tj_cue(&joiner, r) + JOIN_CUE_ACTIVATION), &loaded, 8);
    }
    tj_install(&session, 9);
    tj_session_heap(&session);
    tj_seq = 48;
    join_engine e = tj_engine();
    join_tables t;
    memset(&t, 0, sizeof(t));
    assert(join_capture_tables(&e, &t) && t.nmd == 8);
    for (uint32_t i = 0; i < t.nmd; i++) {
        if (tj_g6(join_double(t.md[i].activation)) != join_double(t.md[i].activation)) {
            ++differ;
        }
    }
    assert(differ >= 4);
    tj_install(&joiner, 8);
    static const unsigned jroles[8] = {TJ_I2, TJ_C2, TJ_I1, TJ_A, TJ_J, TJ_D2, TJ_F, TJ_C1};
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    assert(join_admit_md(&e) && join_rx.md_applied == 8 && !join_rx.md_missing && !join_rx.md_extra &&
           join_rx.md_activation_fixed == differ && !join_rx.md_activation_far && !join_rx.nrows &&
           tj_seq == 48);
    for (unsigned k = 0; k < 8; k++) {
        double back;
        memcpy(&back, (void *)(tj_cue(&joiner, jroles[k]) + JOIN_CUE_ACTIVATION), 8);
        assert(back == acts[jroles[k]]);
    }
    /* Further off than the save's rounding: far (report applies it, strict refuses). */
    double off = acts[TJ_C1] + 0.01;
    memcpy((void *)(tj_cue(&joiner, TJ_C1) + JOIN_CUE_ACTIVATION), &off, 8);
    tj_install(&joiner, 8);
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_STRICT;
    assert(!join_admit_md(&e) && join_rx.md_applied == 8 && join_rx.md_activation_far == 1 &&
           !strcmp(join_rx.detail, "md_activation_far"));
    memcpy((void *)(tj_cue(&joiner, TJ_C1) + JOIN_CUE_ACTIVATION), &off, 8);
    tj_install(&joiner, 8);
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_md(&e) && join_rx.md_activation_far == 1);
    {
        double back;
        memcpy(&back, (void *)(tj_cue(&joiner, TJ_C1) + JOIN_CUE_ACTIVATION), 8);
        assert(back == acts[TJ_C1]);
    }
    /* Unpaired: C2 in another state on the joiner -> kind_state, both sides sampled with every key part. */
    uint32_t state = 1;
    memcpy((void *)(tj_cue(&joiner, TJ_C2) + JOIN_CUE_STATE), &state, 4);
    tj_install(&joiner, 8);
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_md(&e) && join_rx.md_missing == 1 && join_rx.md_extra == 1 && join_rx.md_diff[3] == 1 &&
           !join_rx.md_diff[0] && !join_rx.md_diff[1] && !join_rx.md_diff[2] && join_rx.nrows == 2);
    {
        char want[256];
        snprintf(want, sizeof(want), "md side=session name=%016llx ",
                 (unsigned long long)tj_fnv("TJ_Script.b.c"));
        assert(tj_row_has(want));
        assert(tj_row_has("kind=1 state=2 ") && tj_row_has("path=TJ_Script.b.c") &&
               tj_row_has("kind=1 state=1 ") && tj_row_has(" creator=TJ_Script.b index=1/2 slots=0"));
        snprintf(want, sizeof(want), "md side=joiner name=%016llx ",
                 (unsigned long long)tj_fnv("TJ_Script.b.c"));
        assert(tj_row_has(want));
    }
    state = 2;
    memcpy((void *)(tj_cue(&joiner, TJ_C2) + JOIN_CUE_STATE), &state, 4);
    /* A root created after the save on the joiner only (B's list [I1, X, I2]): I2's tree (I2, C2, D2) and J
     * (made by E2 of that tree) differ by their root; the joiner's J by an instance creator (E2's list [-,
     * J]: index 0 of 2). */
    uintptr_t grown[3] = {tj_cue(&joiner, TJ_I1), tj_cue(&joiner, TJ_C), tj_cue(&joiner, TJ_I2)};
    tj_vector(tj_cue(&joiner, TJ_B) + JOIN_CUE_INSTANCES, grown, 3);
    tj_install(&joiner, 8);
    for (int i = 0; i < 8; i++) {
        tj_heap_entry(&joiner, i, 7.0 + 0.05 * i, (uint32_t)(i + 1),
                      jroles[i] == TJ_I1 || jroles[i] == TJ_I2 ? 2 : 1, tj_cue(&joiner, jroles[i]));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_md(&e) && join_rx.md_applied == 4 && join_rx.md_missing == 4 && join_rx.md_extra == 4 &&
           join_rx.md_diff[1] == 4 && join_rx.nrows == 8);
    assert(tj_row_has(" creator=TJ_Script.b index=2/3 slots=-") &&
           tj_row_has(" creator=inst:TJ_Script.b.e index=0/2 slots=-") &&
           tj_row_has(" creator=TJ_Script.b index=2/3 slots=1"));
    /* Contexts: entity 5 keyed otherwise on the joiner; one row per side. */
    tj_world_build(&joiner, 1);
    tj_install(&joiner, 0);
    uint64_t other = 0x1777;
    memcpy(joiner.ent[5].b + 8, &other, 8);
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = t;
    join_rx.mode = JOIN_REPORT;
    assert(join_admit_ai(&e) && join_rx.ctx_missing == 1 && join_rx.ctx_extra == 1 && join_rx.nrows == 2);
    {
        char want[160];
        snprintf(want, sizeof(want), "ctx side=joiner class=0 owner=%016llx ",
                 (unsigned long long)(0x1777 + 0x100000));
        assert(tj_row_has(want));
        snprintf(want, sizeof(want), " entity_id=1777");
        assert(tj_row_has(want));
        snprintf(want, sizeof(want), "ctx side=session class=1 owner=%016llx ",
                 (unsigned long long)(0x9001 + 0x100000));
        assert(tj_row_has(want));
    }
    assert(!join_unpaired_row(0) && !join_unpaired_row(3));
    join_tables_free(&t);
    memset(&join_rx, 0, sizeof(join_rx));
    for (int i = 0; i < 64; i++) {
        uintptr_t f = tj_get((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10);
        if (!f) {
            break;
        }
        tj_set((uintptr_t)(tj_dir + JOIN_DIR_TREE), 0x10, tj_get(f, 0x10));
        free((void *)f);
    }
    join_key = key;
    join_script = script;
    puts("hot join MD pairing without the activation (j1-8: the save's six-digit times), the session's activation restored, far "
         "ones counted and refused in strict mode; unpaired entries classified (kind_state, root) and sampled with every key part "
         "(static path, creator, created index, sub-cue slots), contexts too PASS");
}
/* A joiner's configuration against the package: the fixture's saved IDs must be saved identities of it, the
 * session past tick 4; boot binds only a tick-0 snapshot can satisfy refuse. */
static void test_join_config_refused(void) {
    join_tables t;
    memset(&t, 0, sizeof(t));
    char why[64];
    join_id_rec ids[13];
    for (unsigned i = 0; i < 12; i++) {
        ids[i] = (join_id_rec){0x6c689 + i, 0x176a13 + i, WORLD_KEY_SAVED, 0};
    }
    ids[12] = (join_id_rec){0x7000, 0x176a13 + 11, WORLD_KEY_CREATED, 0};
    t.ids = ids;
    t.nids = 12;
    t.gate.tick = 633;
    assert(!join_config_refused(&t, why, sizeof(why))); /* no fixture configured */
    snapshot_configured = 1;
    for (unsigned i = 0; i < 12; i++) {
        snapshot_actors[i].saved = 0x176a13 + i;
    }
    /* The session's views at T: missing (a package of a build before them), one the joiner cannot bind, then
     * j1-9's. */
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_view_missing"));
    for (unsigned i = 0; i < 12; i++) {
        t.gate.fixture[i] = SNAPSHOT_VIEW_NAV;
    }
    t.gate.fixture[7] = SNAPSHOT_VIEW_OTHER;
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_view:8:other"));
    t.gate.fixture[7] = SNAPSHOT_VIEW_LOST;
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_view:8:lost"));
    t.gate.fixture[0] = SNAPSHOT_VIEW_UNSET;
    t.gate.fixture[7] = SNAPSHOT_VIEW_DRIFT;
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_view:1:unset"));
    t.gate.fixture[0] = SNAPSHOT_VIEW_BARE;
    assert(!join_config_refused(&t, why, sizeof(why)));
    t.gate.fixture[0] = SNAPSHOT_VIEW_NAV;
    assert(!join_config_refused(&t, why, sizeof(why)));
    t.ids[11].klass = WORLD_KEY_CREATED;
    t.nids = 13;
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_unmapped:0000000000176a1e"));
    t.ids[11].klass = WORLD_KEY_SAVED;
    t.gate.tick = 3;
    assert(join_config_refused(&t, why, sizeof(why)) && !strcmp(why, "fixture_early:3"));
    t.gate.tick = 633;
    snapshot_configured = 0;
    memset(snapshot_actors, 0, sizeof(snapshot_actors));
    puts("hot join configuration: the fixture's saved IDs against the package (unmapped, a created identity, a session before tick 4), "
         "the session's fixture views (missing, unbindable), boot-only binds refused PASS");
}
static void test_join_identities_and_wire(void) {
    memset(&join_rx, 0, sizeof(join_rx));
    join_id_rec ids[3] = {{0x1001, 0x2001, WORLD_KEY_SAVED, 0},
                          {0x1002, (1ULL << 63) | (600ULL << 40) | 0x55, WORLD_KEY_CREATED, 0},
                          {0x1003, 0x2003, WORLD_KEY_SAVED, 0}};
    join_rx.t.ids = ids;
    join_rx.t.nids = 3;
    assert(join_idmap_build());
    join_rx.loaded = 1;
    uint64_t p = 0;
    assert(join_import_active() && join_import(0x1001, 0x77, &p) == 0 && p == 0x2001);
    assert(join_import(0x4242, 0x78, &p) == 2 && join_rx.unmapped == 1);
    assert(join_import(0x1002, 0x79, &p) == 1 &&
           (join_rx.mapped_created == 1 || join_rx.created_failures == 1));
    VirtualFree(join_rx.idmap, 0, MEM_RELEASE);
    /* The stand-in rule: before the handover tick a permit's own-slot blob is not this client's proposal. */
    join_rx.based = 1;
    join_rx.handover = UINT64_MAX;
    join_rx.t.gate.tick = 600;
    assert(join_own(650, "abcd") == gate_proposal_any && join_unsealed_ok(650));
    assert(join_handover(700) && !join_handover(710) && join_own(699, "abcd") == gate_proposal_any &&
           !strcmp(join_own(700, "abcd"), "abcd") && !join_unsealed_ok(700));
    char blobs[3][GATE_BLOB_HEX_MAX + 1];
    const char *p1 = "NGGO|3|t|2|651|aa|4d014a07010403580200|bb", *p2 = "NGGO|3|t|2|651|aa|4d01|bb";
    assert(gate_permit_blobs(p1, strlen(p1), "NGGO|3|t|2|651", 2, 3, gate_proposal_any, blobs) == 1 &&
           !strcmp(blobs[1], "4d014a07010403580200"));
    assert(gate_permit_blobs(p2, strlen(p2), "NGGO|3|t|2|651", 2, 3, "", blobs) == -1);
    memset(&join_rx, 0, sizeof(join_rx));
    assert(join_own(5, "x")[0] == 'x');
    puts("hot join identities (saved, created, unmapped) and the stand-in proposal rule PASS");
}
/* A page this gate could own near the image: private, committed, executable, within a 32-bit displacement of
 * it. */
static unsigned char *tj_near_page(void) {
    for (uintptr_t at = ((uintptr_t)X4P(0x6fa9000u) + 0xffffu) & ~(uintptr_t)0xffffu, n = 0; n < 4096;
         n++, at += 0x10000u) {
        unsigned char *p = VirtualAlloc((void *)at, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        if (p) {
            return p;
        }
    }
    return NULL;
}
static void tj_rel32(unsigned rva, const unsigned char *target) {
    int32_t rel = (int32_t)((intptr_t)target - (intptr_t)(X4P(rva) + 5));
    memcpy(X4P(rva) + 1, &rel, 4);
}
static unsigned tj_flip_rva;
static int tj_pristine_flipped(unsigned rva, unsigned size, unsigned char *out) {
    if (!join_pristine_native(rva, size, out)) {
        return 0;
    }
    if (rva == tj_flip_rva) {
        out[size / 2] ^= 1;
    }
    return 1;
}
/* Stands in for X4's call for a dock's moved fence. */
static void *tcrowd_fence[2];
static void tcrowd_fence_moved(void *room, void *moved) {
    tcrowd_fence[0] = room;
    tcrowd_fence[1] = moved;
}
static void test_join_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    WCHAR wide[MAX_PATH];
    assert(MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, MAX_PATH) > 0);
    join_exe_override = wide;
    join_pins_reset();
    char why[48];
    assert(join_pins_check(why, sizeof(why)) && join_pins_state == 1 && join_patched == 0);
    { /* the pool of asteroids: found by its emptying on this build, empty, its first node the tree itself */
        const unsigned char *pool = join_pool_tree();
        uint64_t first = 0;
        assert(pool && !join_pool_rocks());
        memcpy(&first, pool + JOIN_POOL_FIRST, 8);
        assert(first == nt.OptionalHeader.ImageBase + (uint64_t)(pool - image));
    }
    test_join_load_hold();
    { /* the rooms' crowds held (join/crowd_hold.h): X4's calls, its lookup hidden and back */
        static const unsigned char none[3] = {0x31, 0xc0, 0xc3};
        unsigned char *lookup = X4P(X4_RVA_NAV_MESH_CACHE_WALKABLE_NAV_HELPER), before[16];
        memcpy(before, lookup, sizeof(before));
        assert(join_crowd == &join_crowd_x4 && join_crowd_known());
        assert(join_crowd->hide(1) && !memcmp(lookup, none, 3) && !memcmp(lookup + 5, before + 5, 11));
        assert(join_crowd->hide(1) && join_pins_check(why, sizeof(why)));
        assert(join_crowd->hide(0) && !memcmp(lookup, before, sizeof(before)) && join_crowd->hide(0));
        /* a dock is filled by the call that also checks its places; no other room is one */
        uintptr_t table[JOIN_CROWD_READY / 8u + 1u] = {0}, dock[2] = {(uintptr_t)table, 0};
        void (*const to)(void *, void *) = tcrowd_fence_moved;
        unsigned char *at = X4P(0x80e7d0), jump[12] = {0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0};
        DWORD old = 0;
        assert(!join_crowd->fill((unsigned char *)dock) && !tcrowd_fence[0]);
        table[JOIN_CROWD_READY / 8u] = (uintptr_t)(X4P(0x80e7a0));
        memcpy(before, at, sizeof(before));
        memcpy(jump + 2, &to, 8);
        assert(VirtualProtect(at, sizeof(jump), PAGE_EXECUTE_READWRITE, &old));
        memcpy(at, jump, sizeof(jump)); /* mov rax, to; jmp rax */
        assert(join_crowd->fill((unsigned char *)dock) == 1);
        assert(tcrowd_fence[0] == dock && tcrowd_fence[1] == dock);
        memcpy(at, before, sizeof(before));
        assert(VirtualProtect(at, sizeof(jump), old, &old) && join_crowd_known());
    }
    /* native_gate_join_storage_ticks: the storage and retrieval listeners' slots on this build */
    assert(join_anit_storage_layout(JOIN_ANIT_STORE_VT, nt.OptionalHeader.ImageBase));
    assert(join_anit_storage_layout(JOIN_ANIT_RETRIEVE_VT, nt.OptionalHeader.ImageBase));
    /* The globals the pinned code names: g_AIDirector in SetTimedWake, g_MDScheduler in Cue_ResumeAfterLoad,
     * the seq counter in MDScheduler_Schedule, the save's game object, file and name strings at its only
     * call. */
    int32_t rel;
    memcpy(&rel, X4P(0x10668d1) + 3, 4);
    assert(X4P(0x10668d1)[0] == 0x48 && X4REL(0x10668d8, rel) == JOIN_AI_DIRECTOR);
    memcpy(&rel, X4P(0x1115a57) + 3, 4);
    assert(X4REL(0x1115a5e, rel) == JOIN_MD_SCHEDULER);
    memcpy(&rel, X4P(0x1122b17) + 2, 4);
    assert(X4REL(0x1122b1d, rel) == JOIN_MD_SEQ);
    memcpy(&rel, X4P(0x9fe7c3) + 3, 4);
    assert(X4REL(0x9fe7ca, rel) == JOIN_SAVE_GAME);
    memcpy(&rel, X4P(0x9fe7ca) + 1, 4);
    assert(X4REL(0x9fe7cf, rel) == JOIN_SAVE);
    /* NAV's selectors: RefreshFromPathingState reads g_PathingStateBufferIndex 0x38f4ee4 (the read selector
     * the cursor is relative to); WaitAndSwapBuffers writes it and the write selector 0x2f4b6f4
     * (session/world_nav.h reads both). */
    memcpy(&rel, X4P(0xea2a69) + 2, 4);
    assert(X4P(0xea2a69)[0] == 0x8b && X4REL(0xea2a6f, rel) == 0x38f4ee4);
    memcpy(&rel, X4P(0xeac1d9) + 2, 4);
    assert(X4P(0xeac1d9)[0] == 0x89 && X4REL(0xeac1df, rel) == 0x2f4b6f4);
    memcpy(&rel, X4P(0xeac1df) + 2, 4);
    assert(X4P(0xeac1df)[0] == 0x89 && X4REL(0xeac1e5, rel) == 0x38f4ee4);
    /* The layouts the capture reads (corrected after J1 build 177), as the pinned code writes them: the
     * context list's head and tail globals and its links in the AIScriptContext constructor and destructor;
     * the cue vtable and the parent, static cue, creator and root fields in Cue_CreateInstance; the creator's
     * list in Cue_CheckConditions; Cue_Destroy's removal from the creator's list (the last entry moves into
     * the hole); the sub-cue slot in FUN_111dbb0; RequestWake's vector index and base; the heap entry's seq,
     * kind and cue in MDScheduler_Schedule, its cue in MDScheduler_Update; the created list and a root's
     * creator and root in the MD import, the created list in the MD export. */
    memcpy(&rel, X4P(0x10631db) + 3, 4);
    assert(X4REL(0x10631e2, rel) == JOIN_CTX_TAIL);
    memcpy(&rel, X4P(0x10631fd) + 3, 4);
    assert(X4REL(0x1063204, rel) == JOIN_CTX_LIST);
    memcpy(&rel, X4P(0x10635b8) + 3, 4);
    assert(X4REL(0x10635bf, rel) == JOIN_CTX_LIST);
    memcpy(&rel, X4P(0x10635d0) + 3, 4);
    assert(X4REL(0x10635d7, rel) == JOIN_CTX_TAIL);
    memcpy(&rel, X4P(0x1111ab5) + 3, 4);
    assert(X4REL(0x1111abc, rel) == JOIN_CUE_VTABLE && JOIN_CUE_VTABLE == SCRIPT_RNG_CUE_VT &&
           JOIN_CUE_VTABLE == JOIN_LSTN_CUE_VT);
    static const struct {
        unsigned rva;
        const char *op;
        unsigned n;
        uint32_t disp;
    } layout[] = {
            {0x10631e2, "\x48\x89\x81", 3, JOIN_CTX_PREV},
            {0x10631f5, "\x48\x05", 2, JOIN_CTX_NEXT},
            {0x1063207, "\x48\x89\xa9", 3, JOIN_CTX_NEXT},
            {0x10635af, "\x48\x8d\x90", 3, JOIN_CTX_NEXT},
            {0x10635c7, "\x48\x89\x81", 3, JOIN_CTX_PREV},
            {0x1111b88, "\x48\x89\x83", 3, JOIN_CUE_PARENT},
            {0x1111b96, "\x48\x89\x83", 3, JOIN_CUE_DEF},
            {0x1111ba7, "\x48\x89\x83", 3, JOIN_CUE_CREATOR},
            {0x1111caf, "\x48\x89\x83", 3, JOIN_CUE_ROOT},
            {0x111c482, "\x48\x8d\x8e", 3, JOIN_CUE_INSTANCES},
            {0x1113a75, "\x4c\x8b\x87", 3, JOIN_CUE_CREATOR},
            {0x1113a7c, "\x49\x8b\x90", 3, JOIN_CUE_INSTANCES + 8},
            {0x1113aa8, "\x48\x8b\x42\xf8", 4, UINT32_MAX},
            {0x111dc95, "\x48\x8b\x85", 3, JOIN_CUE_CHILDREN},
            {0x111dc9c, "\x48\x89\x14\xd8", 4, UINT32_MAX},
            {0x106f919, "\x8b\x81", 2, JOIN_DIR_VEC_INDEX},
            {0x106f92e, "\x48\x81\xc1", 3, JOIN_DIR_VEC},
            {0x1122b21, "\x89\x4a\x08", 3, UINT32_MAX},
            {0x1122b24, "\x44\x89\x42\x0c", 4, UINT32_MAX},
            {0x1122b2b, "\x4c\x89\x4a\x10", 4, UINT32_MAX},
            {0x1121ff8, "\x48\x8b\x48\x10", 4, UINT32_MAX},
            {0x1112b2b, "\x4d\x8d\xb4\x24", 4, JOIN_CUE_INSTANCES},
            {0x11125a7, "\x4d\x89\x94\x24", 4, JOIN_CUE_CREATOR},
            {0x11125b6, "\x4d\x89\xa4\x24", 4, JOIN_CUE_ROOT},
            {0x111b022, "\x49\x8b\xb6", 3, JOIN_CUE_INSTANCES},
            /* The static cue path key (j1-7): the name (+0xc8), script (+0x150), parent (+0x158) and static
             * cue (+0x160) as the XML constructor 0x1111170, a library user's sub-cue copy 0x1111dd0 (its
             * library cue's name, its parent's script) and the MD import write them; the import's second pass
             * reads a copy's name size and gives it its library cue's name; the script constructors (XML,
             * save) put the script's name at +0x18. */
            {0x1111203, "\x4c\x8d\xa6", 3, JOIN_CUE_NAME},
            {0x1111317, "\x4c\x89\xae", 3, JOIN_CUE_SCRIPT},
            {0x1111326, "\x48\x89\x86", 3, JOIN_CUE_PARENT},
            {0x111144a, "\x48\x89\xb6", 3, JOIN_CUE_DEF},
            {0x1111e63, "\x48\x8d\x93", 3, JOIN_CUE_NAME},
            {0x1111e6a, "\x48\x8d\x8e", 3, JOIN_CUE_NAME},
            {0x1111ef6, "\x49\x8b\x86", 3, JOIN_CUE_SCRIPT},
            {0x1111efd, "\x48\x89\x86", 3, JOIN_CUE_SCRIPT},
            {0x1111f04, "\x4c\x89\xb6", 3, JOIN_CUE_PARENT},
            {0x1112041, "\x48\x89\xb6", 3, JOIN_CUE_DEF},
            {0x111227a, "\x49\x8d\xb4\x24", 4, JOIN_CUE_NAME},
            {0x111233e, "\x4d\x89\xb4\x24", 4, JOIN_CUE_SCRIPT},
            {0x111234d, "\x4d\x89\x84\x24", 4, JOIN_CUE_PARENT},
            {0x11125f5, "\x4d\x89\xa4\x24", 4, JOIN_CUE_DEF},
            {0x1118e9c, "\x49\x83\xbf", 3, JOIN_CUE_NAME + 0x10},
            {0x1118ee5, "\x48\x8d\xb7", 3, JOIN_CUE_NAME},
            {0x1118f1d, "\x49\x8d\x8f", 3, JOIN_CUE_NAME},
            {0x110e04d, "\x48\x83\xc1\x18", 4, UINT32_MAX},
            {0x110e1e1, "\x48\x8d\x79\x18", 4, UINT32_MAX},
            /* The world side table: the pose getters read their four vectors from controller+0x10 and +0x20
             * (movups xmm,[rcx+d8]). */
            // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
        {JOIN_POSE_GETTER_10+5,"\x0f\x10\x41\x10",4,UINT32_MAX},{JOIN_POSE_GETTER_10+0x1c,"\x0f\x10\x41\x40",4,UINT32_MAX},
        {JOIN_POSE_GETTER_20+0x11,"\x0f\x10\x41\x20",4,UINT32_MAX},{JOIN_POSE_GETTER_20+0x15,"\x0f\x10\x59\x50",4,UINT32_MAX},
        {JOIN_POSE_GETTER_LINEAR+0x59,"\x0f\x10\x41\x20",4,UINT32_MAX},{JOIN_POSE_GETTER_LINEAR+0x77,"\x0f\x10\x49\x50",4,UINT32_MAX},
        {JOIN_POSE_GETTER_LINEARV+0x4f,"\x0f\x10\x41\x20",4,UINT32_MAX},{JOIN_POSE_GETTER_LINEARV+0x66,"\x0f\x10\x49\x50",4,UINT32_MAX},
        {JOIN_POSE_GETTER_LINEARD+0xc9,"\x0f\x10\x43\x20",4,UINT32_MAX},{JOIN_POSE_GETTER_LINEARD+0xe0,"\x0f\x10\x4b\x50",4,UINT32_MAX},
            // clang-format on
            {JOIN_POSE_GETTER_TSPEED + 0xc8, "\x0f\x10\x43\x20", 4, UINT32_MAX},
            {JOIN_POSE_GETTER_TSPEED + 0xdf, "\x0f\x10\x4b\x50", 4, UINT32_MAX},
            /* Version 3 (j1-12): RefreshFromPathingState compares the cursor (+0xc8) with the read selector,
             * adds the pending entries (+0x50), writes the refresh time (+0xc0) and the cursor, indexes the
             * banks (+0x30) by 0x1a0 and reads the eta +0x150; SetAttention writes the level +0x1ec; the
             * attention timer compares and writes the due +0x2e0. */
            {0xea2a6f, "\x3b\x87", 2, JOIN_NAV_CURSOR},
            {0xea2aa2, "\x48\x03\x57\x50", 4, UINT32_MAX},
            {0xea2aa6, "\xf2\x0f\x11\x87", 4, JOIN_NAV_REFRESH},
            {0xea2ab3, "\x89\x87", 2, JOIN_NAV_CURSOR},
            {0xea2ace, "\x48\x69\xc8", 3, WORLD_NAV_BANK_BYTES},
            {0xea2ad5, "\x48\x8b\x47\x30", 4, UINT32_MAX},
            {0xea2ad9, "\x66\x0f\x2f\x84\x08", 5, 0x150},
            {0x3d56eb, "\x89\xae", 2, JOIN_ATTENTION},
            {0x6d2043, "\x66\x0f\x2f\x87", 4, JOIN_ATTENTION_DUE},
            {0x6d208a, "\xf2\x0f\x11\x8f", 4, JOIN_ATTENTION_DUE},
            /* Version 4 (j1-14): Run waits on +0x18, stores the pass time +0x200, tests and clears the skip
             * flag +0x208 and releases +0x10; the load reset sets the flag; CreateAgent appends to the
             * new-agent list (sentinel +0x178, count +0x170, a 0x18-byte node); RunPass walks that list
             * (+0x178, next +8, Agent +0x10) into AssignAgentToBatch and clears it (+0x170), which counts
             * round robin over the vectors (+0x1b8 over +0x180..+0x188, +0x1c0 over +0x198..+0x1a0); a
             * batch's push inserts before its cursor (list +0x10); Region::Move reads the field vector
             * +0x288. */
            {0xeac005, "\x48\x8b\x4b\x18", 4, UINT32_MAX},
            {0xeac06f, "\xf2\x0f\x11\xb3", 4, JOIN_PATH_TIME},
            {0xeac0c0, "\x80\xbb", 2, JOIN_PATH_SKIP},
            {0xeac0c6, "\x00", 1, UINT32_MAX},
            {0xeac0e2, "\xc6\x83", 2, JOIN_PATH_SKIP},
            {0xeac0e8, "\x00", 1, UINT32_MAX},
            {0xeac10e, "\x48\x8b\x4b\x10", 4, UINT32_MAX},
            {0xeac356, "\xc6\x86", 2, JOIN_PATH_SKIP},
            {0xeac35c, "\x01", 1, UINT32_MAX},
            {0xeac691, "\x49\x8b\x9e", 3, JOIN_PATH_PENDING + 8},
            {0xeac69f, "\x49\xff\x86", 3, JOIN_PATH_PENDING},
            {0xeac6c1, "\xb9\x18\x00\x00\x00", 5, UINT32_MAX},
            {0xeac6cb, "\x48\x89\x70\x10", 4, UINT32_MAX},
            {0xeae498, "\x49\x8b\xbd", 3, JOIN_PATH_PENDING + 8},
            {0xeae4b0, "\x48\x8b\x53\x10", 4, UINT32_MAX},
            {0xeae4bc, "\x48\x8b\x5b\x08", 4, UINT32_MAX},
            {0xeae4c5, "\x49\x8d\x8d", 3, JOIN_PATH_PENDING},
            {0xeaf2d4, "\x48\x8b\x93", 3, JOIN_PATH_NEXT + 8},
            {0xeaf2ea, "\x48\x8b\x8b", 3, JOIN_PATH_VECTORS + 0x18},
            {0xeaf302, "\x48\x8b\x83", 3, JOIN_PATH_VECTORS + 0x20},
            {0xeaf32e, "\x48\x8b\x8b", 3, JOIN_PATH_NEXT},
            {0xeaf349, "\x48\x8b\x83", 3, JOIN_PATH_VECTORS},
            {0xeaf35c, "\x48\x8b\x83", 3, JOIN_PATH_VECTORS + 8},
            {0xf16894, "\x48\x8b\x59\x10", 4, UINT32_MAX},
            {0xf168d4, "\x48\x89\x18", 3, UINT32_MAX},
            {0xf168d7, "\x48\x89\x78\x08", 4, UINT32_MAX},
            {0x767428, "\x49\x8b\x9e", 3, REGION_RNG_FIELDS}};
    for (unsigned i = 0; i < sizeof(layout) / sizeof(*layout); i++) {
        uint32_t disp = 0;
        memcpy(&disp, X4P(layout[i].rva) + layout[i].n, 4);
        if (memcmp(X4P(layout[i].rva), layout[i].op, layout[i].n) ||
            (layout[i].disp != UINT32_MAX && disp != layout[i].disp)) {
            printf("join layout %x\n", layout[i].rva);
            assert(0);
        }
    }
    /* The session's own hooks inside the pinned functions, as the modules install them (live j1-4 refused the
     * save on these): determinism/scripts/ai.h's call at 106e3f6, determinism/scripts/md/script_rng_md.h's at
     * 112208b, determinism/scripts/md/md_resume_rng.h's at 1115bad (a new displacement of X4's own E8), an
     * entry jump (E9) and an entry call through a pointer of ours (FF15,
     * the removed world queue trace's form). Then: refused when anything else differs. */
    unsigned char *page = tj_near_page();
    assert(page);
    memset(page, 0xc3, 0x1000);
    assert(X4P(0x106e3f6)[0] == 0xe8 && X4P(0x112208b)[0] == 0xe8 && X4P(0x1115bad)[0] == 0xe8);
    unsigned char saved[5][8];
    const unsigned sites[5] = {0x106e3f6, 0x112208b, 0x1115bad, 0x10669c0, JOIN_TREE_ERASE};
    for (unsigned i = 0; i < 5; i++) {
        memcpy(saved[i], X4P(sites[i]), 8);
    }
    tj_rel32(0x106e3f6, page + 0x10);
    tj_rel32(0x112208b, page + 0x20);
    tj_rel32(0x1115bad, page + 0x30);
    X4P(0x10669c0)[0] = 0xe9;
    tj_rel32(0x10669c0, page + 0x40);
    {
        unsigned char *target = page + 0x50;
        memcpy(page + 0x100, &target, 8);
        int32_t r = (int32_t)((intptr_t)(page + 0x100) - (intptr_t)(X4P(JOIN_TREE_ERASE) + 6));
        X4P(JOIN_TREE_ERASE)[0] = 0xff;
        X4P(JOIN_TREE_ERASE + 1)[0] = 0x15;
        memcpy(X4P(JOIN_TREE_ERASE) + 2, &r, 4);
    }
    assert(join_pins_check(why, sizeof(why)) && join_patched == 5 &&
           !strcmp(join_patched_text, "106e3f6,10669c0,b4b810,112208b,1115bad"));
    /* A byte that is no hook; a jump into X4 itself; a pointer to another module's code; X4's own call with
     * its own target. */
    X4P(0x106d250 + 0x40)[0] ^= 1;
    assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:106d290"));
    X4P(0x106d250 + 0x40)[0] ^= 1;
    {
        unsigned char keep[5];
        memcpy(keep, X4P(0x10668b0), 5);
        X4P(0x10668b0)[0] = 0xe9;
        tj_rel32(0x10668b0, X4P(0x1000));
        assert(!join_pins_check(why, sizeof(why)) && !strncmp(why, "patch:10668b", 12));
        memcpy(X4P(0x10668b0), keep, 5);
    }
    {
        unsigned char *foreign =
                (unsigned char *)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetTickCount");
        assert(foreign);
        memcpy(page + 0x100, &foreign, 8);
        assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:b4b810"));
        unsigned char *target = page + 0x50;
        memcpy(page + 0x100, &target, 8);
    }
    assert(join_pins_check(why, sizeof(why)) && join_patched == 5);
    { /* J1 j1-16: the travel snapshot's disp32 byte inside the pinned Agent update is ours only while the module says so. */
        uint64_t keep, patched;
        memcpy(&keep, X4P(TSNAP_READ_WORD), 8);
        patched = keep ^ (0x0full << 56);
        memcpy(X4P(TSNAP_READ_WORD), &patched, 8);
        assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:e918d7"));
        tsnap_read_installed = 1;
        tsnap_read_patched = patched;
        assert(join_pins_check(why, sizeof(why)) && join_patched == 6 && strstr(join_patched_text, "e918d0"));
        tsnap_read_patched = patched ^ 1;
        assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:e918d7"));
        tsnap_read_installed = 0;
        tsnap_read_patched = 0;
        memcpy(X4P(TSNAP_READ_WORD), &keep, 8);
    }
    { /* J1 j1-17 (patch:eb28d2, an exact_reciprocal rewrite): a byte our modules changed before the arming is kept; one changed
       * after it (and no hook of ours) still refuses. */
        unsigned char keep = X4P(0x106d250 + 0x40)[0];
        X4P(0x106d250 + 0x40)[0] ^= 0x10;
        assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:106d290"));
        assert(join_pins_baseline() && join_pins_check(why, sizeof(why)) && join_armed_kept > 1 &&
               join_patched == 0); /* the hooks, armed before, are kept too */
        X4P(0x106d250 + 0x41)[0] ^= 0x10;
        assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "patch:106d291"));
        X4P(0x106d250 + 0x41)[0] ^= 0x10;
        X4P(0x106d250 + 0x40)[0] = keep;
        for (unsigned i = 0; i < JOIN_PINS; i++) {
            free(join_armed_bytes[i]);
            join_armed_bytes[i] = NULL;
        }
    }
    for (unsigned i = 0; i < 5; i++) {
        memcpy(X4P(sites[i]), saved[i], 8);
    }
    assert(join_pins_check(why, sizeof(why)) && join_patched == 0 && !strcmp(join_patched_text, "-"));
    const unsigned tampers[] = {0x106d250 + 0x40, JOIN_TREE_INSERT + 8, JOIN_TREE_ERASE + 8,
                                0x1122ae0 + 0x30, 0x115a6f0 + 0x20,     JOIN_SAVE + 0x40,
                                0x9fe7c5};
    for (unsigned i = 0; i < sizeof(tampers) / sizeof(*tampers); i++) {
        X4P(tampers[i])[0] ^= 1;
        assert(!join_pins_check(why, sizeof(why)) && !strncmp(why, "patch:", 6));
        X4P(tampers[i])[0] ^= 1;
    }
    /* The file: a pinned range that is not the pin; no executable to read. */
    tj_flip_rva = 0x1121f80;
    join_pristine_read = tj_pristine_flipped;
    join_pins_reset();
    assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "pins:1121f80") && join_pins_state == -1);
    join_pristine_read = join_pristine_native;
    join_exe_override = L"C:/nonexistent/X4.exe";
    join_pins_reset();
    assert(!join_pins_check(why, sizeof(why)) && !strcmp(why, "pins:file"));
    join_exe_override = NULL;
    join_pins_reset();
    assert(VirtualFree(page, 0, MEM_RELEASE));
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("hot join native pins (AI director, MD scheduler, tree insert/erase, save and its call site) from the file, the session's "
         "hooks inside them accepted, foreign bytes, jumps and file tampers refused PASS");
}
/* The world side table (session/join/join_world.h) on synthetic objects with the census's layouts: hull
 * +0x280, the shield group +0x290 (a ShieldRechargeSource at +0x90 whose +8 is the group), a pure-transform
 * controller +0x200 (getter at vtable+0x30: 0x10ba20 reads four vectors at +0x10, 0x46ff70 at +0x20). The
 * session (j1-11's shapes): a ship with a recharging shield (navigation controller: no pose) and its weapon
 * reading the same group, a build storage cargo bay with an empty group whose changed time is the loading
 * clock, a turret and a station module with poses, a shield whose recharge is complete at T (captured in the
 * census's full form), an object of an unknown class, one with an unknown controller getter, an absent one.
 * The joiner holds them at other addresses and runtime IDs, as its load left them (the shield's changed time
 * rounded, the empty group's its own loading clock, the rotations rebuilt from rounded degrees). The
 * admission writes what differs; then each object reads as the session's (shield_state, hull, lanes). */
enum {
    TW_SHIP,
    TW_WEAPON,
    TW_CARGO,
    TW_TURRET,
    TW_MODULE,
    TW_FULL,
    TW_UNKNOWN,
    TW_ODD,
    TW_OBJECTS
};
typedef struct {
    unsigned char object[TW_OBJECTS][0x300], group[4][0xc0], controller[4][0x80];
    uint64_t runtime[TW_OBJECTS + 1];
    __attribute__((aligned(16))) unsigned char nav[0x100];
    __attribute__((aligned(16))) unsigned char agent[0x1000];
    int created; /* the joiner's load made one object of its own (a created identity the package does not name) */
} tw_world;
static tw_world tw_session, tw_joiner;
static unsigned char
        *tj_solver_fresh; /* the engine's preparation of a solver, as join_admit_solver calls it */
static uintptr_t tj_solver_cell; /* the one address the synthetic process maps (join_mapped) */
static int tj_solver_mapped(uint64_t q) {
    return q == tj_solver_cell;
}
/* List `k` of the 26 in a solver block: each PC's own, all its words marked in a record. */
enum { TJ_SOLVER_LISTS = 26, TJ_SOLVER_LIST_WORDS = 3 * TJ_SOLVER_LISTS };
static unsigned tj_solver_list(unsigned k) {
    static const uint32_t motion[3] = {0x6a00u, 0xb800u, 0x12cd0u}, one[4] = {0x3e0u, 0x42e8u, 0x105e0u, 0x17ad0u};
    if (k >= 18u) {
        return one[(k - 18u) / 2u] + 0xa48u + k % 2u * 0x1b0u; /* a motion of one axis */
    }
    return motion[k / 6u] + 0x17c8u + k % 3u * 0x4f0u + (k / 3u % 2u) * 0x1b0u;
}
static int tj_solver_listed(unsigned at) {
    for (unsigned k = 0; k < TJ_SOLVER_LISTS; k++) {
        if (at - tj_solver_list(k) < 24u) {
            return 1;
        }
    }
    return 0;
}
static uintptr_t
        tj_solver_low_cell; /* the one private address below 4 GiB of the synthetic Wine process (join_mapped_low) */
static int tj_solver_low_mapped(uint64_t q) {
    return q == tj_solver_low_cell;
}
static void tj_gravq_cs(void *cs, int enter) {
    (void)cs;
    (void)enter;
} /* the synthetic worker's ready lock */
static void *tj_jobinit_filter;
static unsigned tj_jobinit_n; /* JobEngine::Init, recorded */
static unsigned tj_bootev_n;
static void tj_bootev(void) {
    ++tj_bootev_n;
} /* the event pass, counted */
/* PostEvent's timed path for a live source: the event's handle (+0x10) referenced once more; a dying one
 * (state 3) untouched. */
static unsigned tj_repost_posts;
static void tj_repost_post(void *source, void *event, double time, char immediate) {
    unsigned char *held = NULL;
    (void)source;
    (void)time;
    (void)immediate;
    ++tj_repost_posts;
    memcpy(&held, (unsigned char *)event + 0x10, 8);
    if (held && *(uint32_t *)(held + 0xc) != 3u) {
        InterlockedIncrement((volatile LONG *)(held + 8));
    }
}
static unsigned char *tj_jobinit_flag_seen, tj_jobinit_flag; /* a job's +0x469 as Init saw it */
static double *tj_jobend[3];                             /* waiting ships' times: in Init none is past */
static uint64_t tj_jobinit(void *engine, void *filter) {
    (void)engine;
    tj_jobinit_filter = filter;
    ++tj_jobinit_n;
    for (unsigned k = 0; tj_jobend[0] && k < 3u; k++) {
        assert(*tj_jobend[k] == INFINITY);
    }
    if (tj_jobinit_flag_seen) {
        tj_jobinit_flag |= *tj_jobinit_flag_seen;
    }
    return 1;
}
/* EVQT: the class's type (slot 1), the engine's removal and post, recorded */
static char tj_diff_buf[8192];
static size_t tj_diff_len;
static unsigned tj_diff_lines;
static void tj_diff_write(const char *text, int n) {
    if (n > 0 && tj_diff_len + (size_t)n < sizeof(tj_diff_buf)) {
        memcpy(tj_diff_buf + tj_diff_len, text, (size_t)n);
        tj_diff_len += (size_t)n;
        tj_diff_buf[tj_diff_len] = 0;
    }
    ++tj_diff_lines;
}
/* native_gate_join_fence_ticks: the listener's state key the ANIT tests' fence listener reports */
static uint64_t tj_fence_key(unsigned char *listener) {
    (void)listener;
    return 0x41;
}
/* mute_mod_load's question: the test marks a mod's cue in its first byte. */
static int tj_load_deaf(const unsigned char *cue) {
    return cue[0] == 1;
}
static uint32_t tj_evqt_type(uint32_t cls) {
    return cls == 0x2baf650u               ? 0x20fu
           : cls == 0x2ac17b8u             ? 0x215u
           : cls == 0x2ac1710u             ? 0x20du
           : cls == JOIN_TURRET_OFF_EVENT ? 0x1ffu
                                           : 0u;
}
static void *tj_evqt_rm_src[8];
static int tj_evqt_rm_type[8];
static unsigned tj_evqt_rms;
static void tj_evqt_remove(void *src, int type, double before) {
    (void)before;
    if (tj_evqt_rms < 8) {
        tj_evqt_rm_src[tj_evqt_rms] = src;
        tj_evqt_rm_type[tj_evqt_rms] = type;
    }
    ++tj_evqt_rms;
}
static void *tj_evqt_post_src[8];
static uint64_t *tj_evqt_post_ev[8];
static double tj_evqt_post_t[8];
static unsigned tj_evqt_posts;
static void tj_evqt_post(void *src, void *ev, double t, char imm) {
    (void)imm;
    if (tj_evqt_posts < 8) {
        tj_evqt_post_src[tj_evqt_posts] = src;
        tj_evqt_post_ev[tj_evqt_posts] = ev;
        tj_evqt_post_t[tj_evqt_posts] = t;
    }
    ++tj_evqt_posts;
}
static char tj_jobe_text[JOIN_JOBE_CURSOR];
static size_t tj_jobe_n;
static void *tj_jobe_at; /* the engine's string assign, recorded */
static void *tj_jobe_assign(void *s, const char *text, size_t n) {
    memcpy(tj_jobe_text, text, n);
    tj_jobe_n = n;
    tj_jobe_at = s;
    return s;
}
static void *tj_solver_prepare(void *agent) {
    if (tj_solver_fresh) {
        *(unsigned char **)((unsigned char *)agent + JOIN_AGENT_SOLVER) = tj_solver_fresh;
    }
    return tj_solver_fresh;
}
static tw_world *tw_find_world;
/* The radar's engine calls as join_admit_grav makes them (version 11): no locks, the joiner's units by owner,
 * the passive unit maker. */
static tw_world *tj_grav_world;
static unsigned char *tj_grav_units[2];
static unsigned tj_grav_made;
static void tj_grav_lock(void *cs, int enter) {
    (void)cs;
    (void)enter;
}
static void *tj_grav_lookup(void *w, uint64_t runtime) {
    (void)w;
    if (runtime == tj_grav_world->runtime[TW_SHIP]) {
        return tj_grav_units[0];
    }
    if (runtime == tj_grav_world->runtime[TW_WEAPON] && tj_grav_made) {
        return tj_grav_units[1];
    }
    return NULL;
}
static void *tj_grav_passive(void *w, void *object) {
    (void)w;
    if (object != tj_grav_world->object[TW_WEAPON] || !tj_grav_units[1]) {
        return NULL;
    }
    *(void **)tj_grav_units[1] = X4P(JOIN_GRAV_PASSIVE_VT);
    memcpy(tj_grav_units[1] + 8, &tj_grav_world->runtime[TW_WEAPON], 8);
    ++tj_grav_made;
    return tj_grav_units[1];
}
static const uint64_t tw_portable[TW_OBJECTS + 1] = {0x2001, 0x2002, 0x2003, 0x2004, 0x2005,
                                                     0x2008, 0x2006, 0x2007, 0x2009};
#define TW_CREATED_RUNTIME 0x6001u
#define TW_CREATED_KEY ((1ULL << 63) | 0x77u)
/* The joiner's shots by runtime ID; NULL entries are not found. */
static unsigned char *tj_shot[3];
static void *tj_shot_find(void *map, uint64_t runtime, unsigned mode) {
    assert(map == (void *)tj_shot && mode == 4);
    for (unsigned i = 0; i < 3; i++) {
        if (tj_shot[i] && !memcmp(tj_shot[i] + 8, &runtime, 8)) {
            return tj_shot[i];
        }
    }
    return NULL;
}
static void *tw_find(void *map, uint64_t runtime, unsigned mode) {
    assert(map == (void *)tw_find_world && mode == 4);
    for (unsigned i = 0; i < TW_OBJECTS; i++) {
        if (tw_find_world->runtime[i] == runtime) {
            return tw_find_world->object[i];
        }
    }
    return NULL;
}
static int tw_ids(join_tables *t) {
    t->nids = TW_OBJECTS + 1 + (tw_find_world->created ? 1u : 0u);
    t->ids = calloc(t->nids, sizeof(*t->ids));
    if (!t->ids) {
        return 0;
    }
    for (unsigned i = 0; i <= TW_OBJECTS; i++) {
        t->ids[i] = (join_id_rec){tw_find_world->runtime[i], tw_portable[i], WORLD_KEY_SAVED, 0};
    }
    if (tw_find_world->created) {
        t->ids[TW_OBJECTS + 1] = (join_id_rec){TW_CREATED_RUNTIME, TW_CREATED_KEY, WORLD_KEY_CREATED, 0};
    }
    return 1;
}
/* The world's portable key of a runtime ID (NAV's references, KEYS' actors). */
static uint64_t tw_named_dead; /* a destroyed object of the save: no component, its name still in the table */
static uint64_t tw_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    if (tw_named_dead && runtime == tw_named_dead) {
        return 0x2fff;
    }
    for (unsigned i = 0; i <= TW_OBJECTS; i++) {
        if (tw_find_world->runtime[i] == runtime) {
            return tw_portable[i];
        }
    }
    *klass = WORLD_KEY_NONE;
    return 0;
}
static void tw_group(unsigned char *g, double value, double changed, double maximum, double delay, float rate,
                     float factor, unsigned count) {
    memset(g, 0, 0xc0);
    *(void **)(g + JOIN_SHIELD_SOURCE) = X4P(JOIN_SHIELD_SOURCE_VT);
    *(void **)(g + JOIN_SHIELD_SOURCE + 8) = g;
    *(uintptr_t *)(g + JOIN_SHIELD_BEGIN) = 0x1000;
    *(uintptr_t *)(g + JOIN_SHIELD_BEGIN + 8) = 0x1000 + 8 * count;
    memcpy(g + JOIN_SHIELD_VALUE, &value, 8);
    memcpy(g + JOIN_SHIELD_CHANGED, &changed, 8);
    memcpy(g + JOIN_SHIELD_MAX, &maximum, 8);
    memcpy(g + JOIN_SHIELD_DELAY, &delay, 8);
    memcpy(g + JOIN_SHIELD_RATE, &rate, 4);
    memcpy(g + JOIN_SHIELD_FACTOR, &factor, 4);
}
static void tw_object(tw_world *w, unsigned i, unsigned vt, double hull, unsigned char *group,
                      unsigned char *controller) {
    unsigned char *o = w->object[i];
    memset(o, 0, 0x300);
    *(void **)o = X4P(vt);
    memcpy(o + 8, &w->runtime[i], 8);
    memcpy(o + JOIN_HULL, &hull, 8);
    *(unsigned char **)(o + JOIN_SHIELD_GROUP) = group;
    *(unsigned char **)(o + JOIN_CONTROLLER) = controller;
}
static void tw_controller(unsigned char *c, unsigned vt, float base) {
    memset(c, 0, 0x80);
    *(void **)c = X4P(vt);
    for (unsigned i = 0; i < 20; i++) {
        float f = base + 0.25f * (float)i;
        memcpy(c + 0x10 + 4 * i, &f, 4);
    }
}
/* The pathing state's read and write selectors (WaitAndSwapBuffers 0xeac170): the session read 1 at T, the
 * joiner 0 (j1-12). */
static void tw_phase(int joiner) {
    *(uint32_t *)(X4P(0x38f4ee4)) = joiner ? 0u : 1u;
    *(uint32_t *)(X4P(0x2f4b6f4)) = joiner ? 1u : 0u;
}
/* The ship's navigation controller and pathing Agent with session/world_nav.h's links. The session (j1-12 at
 * T): cursor 1 on the read bank, a stale parameter due, the probe due, two different states in the banks with
 * mode 1, a reference to the cargo bay in the read bank, pending transition counts 1 and 2, the write bank's
 * pending entry naming the cargo bay. The joiner (its loader): cursor 1 (now the write bank), no parameter
 * due, both banks the save's rounded state with mode 27, no references, no counts. */
static void tw_nav(tw_world *w, int joiner) {
    unsigned char *c = w->nav, *a = w->agent, *ship = w->object[TW_SHIP];
    memset(c, 0, sizeof(w->nav));
    memset(a, 0, sizeof(w->agent));
    *(void **)c = X4P(JOIN_NAV_VTABLE);
    *(void **)(c + 0x28) = ship;
    *(void **)(c + 0x30) = a + 0xad0;
    *(void **)(c + 0x38) = a + 0xe10;
    *(void **)(c + 0x40) = a;
    *(void **)(c + 0x48) = a + 0x6e0;
    *(void **)(c + 0x50) = a + 0xed0;
    *(void **)(a + 0xef0) = ship;
    double refresh = 26.98, due = joiner ? -1.0 : 9.075415789763133, probe = joiner ? 7.5 : 27.5, eta = -1.0;
    uint32_t cursor = 1;
    memcpy(c + JOIN_NAV_REFRESH, &refresh, 8);
    memcpy(c + JOIN_NAV_CURSOR, &cursor, 4);
    memcpy(c + JOIN_NAV_PARAMS_DUE, &due, 8);
    c[JOIN_NAV_PARAMS_ON] = 1;
    memcpy(a + 0x6e0 + JOIN_NAV_PROBE_DUE, &probe, 8);
    a[0x6e0 + JOIN_NAV_PROBE_ON] = 1;
    for (unsigned p = 0; p < 2; p++) {
        unsigned char *bank = a + 0xad0 + p * 0x1a0;
        uint32_t mode = joiner ? 27u : 1u;
        for (unsigned v = 0; v < 6; v++) {
            for (unsigned l = 0; l < 4; l++) {
                float f = joiner ? 100.25f + (float)(4 * v + l) : (p ? 100.0f : 200.0f) + (float)(4 * v + l);
                if (l == 3) {
                    f = joiner ? -1.0f : 1.0f; /* w lanes: not the census's */
                }
                memcpy(bank + 16 * v + 4 * l, &f, 4);
            }
        }
        memcpy(bank + 0xcc, &mode, 4);
        memcpy(bank + 0x150, &eta, 8);
        bank[0x15b] = 2;
        if (!joiner && p == 1) {
            memcpy(bank + 0xb0, &w->runtime[TW_CARGO], 8);
        }
    }
    if (!joiner) {
        uint64_t count1 = 1, count0 = 2;
        memcpy(a + 0xed0 + 16 + 8, &count1, 8);
        memcpy(a + 0xed0, &w->runtime[TW_CARGO], 8);
        memcpy(a + 0xed0 + 8, &count0, 8);
    }
}
static void tw_level(tw_world *w, unsigned i, uint32_t level, double due) {
    memcpy(w->object[i] + JOIN_ATTENTION, &level, 4);
    memcpy(w->object[i] + JOIN_ATTENTION_DUE, &due, 8);
}
static void tw_build(tw_world *w, int joiner) {
    memset(w, 0, sizeof(*w));
    for (unsigned i = 0; i <= TW_OBJECTS; i++) {
        w->runtime[i] = (joiner ? 0x5001 : 0x1001) + i;
    }
    /* the ship's group: the session's changed time 26.41633..., the joiner's the save's 26.4163 (and its rate
     * summed in another order); the cargo bay's empty group: each side's loading clock; the full one: value
     * 100 of 200, its recharge complete at 12 s, before T = 30 (the joiner: as saved). */
    tw_group(w->group[0], 1150.0, joiner ? 26.4163 : 26.416333333333, 1955.0, 15.0,
             joiner ? 1.0000001f : 1.0f, 120.0f, 1);
    tw_group(w->group[1], 0.0, joiner ? 28.183 : 7.083, 0.0, 0.0, 0.0f, 0.0f, 0);
    tw_group(w->group[2], 100.0, 1.0, 200.0, 1.0, 10.0f, 1.0f, 1);
    tw_controller(w->controller[1], 0x2a35000,
                  joiner ? -0.9999999f : -1.0f); /* the turret's rotation rebuilt from rounded degrees */
    tw_controller(w->controller[2], 0x2a35100, joiner ? 0.0174531f : 0.0174533f);
    tw_controller(w->controller[3], 0x2a35200, 3.0f);
    tw_object(w, TW_SHIP, 0x4700, 3100.0, w->group[0], w->nav);
    tw_object(w, TW_WEAPON, 0x4500, 500.0, w->group[0], NULL);
    tw_object(w, TW_CARGO, 0x4500, 2500.0, w->group[1], NULL);
    tw_object(w, TW_TURRET, 0x4300, 1000.0, NULL, w->controller[1]);
    tw_object(w, TW_MODULE, 0x4400, 0.0, NULL, w->controller[2]);
    tw_object(w, TW_FULL, 0x4500, 800.0, w->group[2], NULL);
    tw_object(w, TW_UNKNOWN, 0x4600, 1.0, NULL, NULL);
    tw_object(w, TW_ODD, 0x4400, 0.0, NULL, w->controller[3]);
    tw_nav(w, joiner);
    /* attention (j1-12): the session's ship at 5 (an Object: its timer due), the cargo bay at 3; the joiner's
     * both at 2 */
    tw_level(w, TW_SHIP, joiner ? 2u : 5u, joiner ? 7.0 : 28.1);
    tw_level(w, TW_CARGO, joiner ? 2u : 3u, 0.0);
    for (unsigned i = TW_WEAPON; i < TW_OBJECTS; i++) {
        if (i != TW_CARGO) {
            tw_level(w, i, 2u, 0.0);
        }
    }
}
static void tw_admit(tw_world *joiner_world, const join_tables *package, int mode) {
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.t = *package;
    join_rx.mode = mode;
    tw_find_world = joiner_world;
    join_world_map = joiner_world;
    tw_phase(1);
}
/* The census's navigation tuple of the world's ship (session/world_nav.h, as the census encodes it). */
static void tw_census_nav(tw_world *w, int joiner, unsigned char timing[WORLD_NAV_TIMING_BYTES],
                          unsigned char motion[WORLD_NAV_MOTION_BYTES]) {
    world_nav_snapshot n;
    const char *why;
    unsigned char raw[WORLD_NAV_RAW_BYTES];
    unsigned flags = 0;
    tw_find_world = w;
    tw_phase(joiner);
    assert(world_nav_capture(join_read, join_nav_key, (uintptr_t)image, (uintptr_t)w->object[TW_SHIP],
                             (uintptr_t)w->nav, w->runtime[TW_SHIP], &n, &why));
    world_nav_encode(&n, timing, motion, raw, &flags);
    assert(!flags);
}
/* The gate's first-call tables as the session left them at T (attention_all and the nav parameter init know
 * the ship, fixture actor 1 is the ship and had its attention first refresh); restored by tw_tables_reset. */
static uint64_t tw_actor_id;
static unsigned tw_snapshot_configured;
static uint64_t tw_snapshot_saved;
static struct {
    uint64_t *attention_all, *probe, *params;
    unsigned all_count, probe_count, params_count;
    unsigned attention_init[ACTOR_CAPACITY], nav_init[ACTOR_CAPACITY];
    int all_armed, probe_armed, params_armed;
} tw_saved;
static void tw_tables_save(int restore) {
    if (!restore) {
        tw_saved.attention_all = malloc(sizeof(attention_all_table));
        tw_saved.probe = malloc(sizeof(nav_probe_table));
        tw_saved.params = malloc(sizeof(nav_params_table));
        assert(tw_saved.attention_all && tw_saved.probe && tw_saved.params);
        memcpy(tw_saved.attention_all, attention_all_table, sizeof(attention_all_table));
        memcpy(tw_saved.probe, nav_probe_table, sizeof(nav_probe_table));
        memcpy(tw_saved.params, nav_params_table, sizeof(nav_params_table));
        tw_saved.all_count = attention_all_count;
        tw_saved.probe_count = nav_probe_count;
        tw_saved.params_count = nav_params_count;
        tw_saved.all_armed = attention_all_armed;
        tw_saved.probe_armed = nav_probe_armed;
        tw_saved.params_armed = nav_params_armed;
        memcpy(tw_saved.attention_init, attention_initialized, sizeof(attention_initialized));
        memcpy(tw_saved.nav_init, nav_initialized, sizeof(nav_initialized));
        memset(attention_initialized, 0, sizeof(attention_initialized));
        memset(nav_initialized, 0, sizeof(nav_initialized));
        return;
    }
    memcpy(attention_all_table, tw_saved.attention_all, sizeof(attention_all_table));
    memcpy(nav_probe_table, tw_saved.probe, sizeof(nav_probe_table));
    memcpy(nav_params_table, tw_saved.params, sizeof(nav_params_table));
    attention_all_count = tw_saved.all_count;
    nav_probe_count = tw_saved.probe_count;
    nav_params_count = tw_saved.params_count;
    attention_all_armed = tw_saved.all_armed;
    nav_probe_armed = tw_saved.probe_armed;
    nav_params_armed = tw_saved.params_armed;
    memcpy(attention_initialized, tw_saved.attention_init, sizeof(attention_initialized));
    memcpy(nav_initialized, tw_saved.nav_init, sizeof(nav_initialized));
    free(tw_saved.attention_all);
    free(tw_saved.probe);
    free(tw_saved.params);
}
static void tw_tables_reset(int armed) {
    memset(attention_all_table, 0, sizeof(attention_all_table));
    attention_all_count = 0;
    attention_all_armed = armed;
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    nav_probe_count = 0;
    nav_probe_armed = armed;
    memset(nav_params_table, 0, sizeof(nav_params_table));
    nav_params_count = 0;
    nav_params_armed = armed;
    attention_initialized[0] = 0;
    nav_initialized[0] = 0;
}
/* Version 4 (session/join/join_world.h, report 1.8) on a synthetic pathing manager with the engine's list
 * layout (a 0x18-byte node {prev, next, Agent}, a ring through a sentinel; a batch {flag, count, sentinel,
 * cursor}; the new-agent list's count +0x170 and sentinel +0x178; the vectors +0x180/+0x198, the round-robin
 * indices +0x1b8/+0x1c0) and on hazard regions (U::Region with its field vector +0x288, DamageFields with
 * last +0x10f0 and due +0x10f8). The session (j1-14's shapes): a flagged batch of the ship and the cargo bay
 * with its cursor on the cargo bay, a batch whose member's owner has no portable ID, an empty batch, the
 * turret's Agent new. The joiner as its load left it: every batch empty, every loaded Agent on the new-agent
 * list in its load order, one Agent of its own. */
enum {
    TP_SHIP,
    TP_CARGO,
    TP_LOCAL,
    TP_TURRET,
    TP_EXTRA,
    TP_AGENTS
};
typedef struct {
    uintptr_t prev, next, agent;
} tp_node;
typedef struct {
    __attribute__((aligned(16))) unsigned char manager[0x240];
    unsigned char batches[2][2 * JOIN_PATH_BATCH];
    tp_node sentinel[4], node[TP_AGENTS];
    unsigned char agent[TP_AGENTS][0xf00], owner[TP_AGENTS][0x20];
    unsigned char region[0x300], field[3][0x1100];
    uintptr_t fields[3];
} tp_world;
static tp_world tp_session, tp_joiner;
static const uint64_t tp_portable[TP_AGENTS] = {0x2001, 0x2003, 0, 0x2004, (1ULL << 63) | 0x99};
#define TP_REGION_KEY 0x2005u
static tp_world *tp_keys;
static uint64_t tp_key(uint64_t runtime, unsigned *klass) {
    for (unsigned i = 0; i < TP_AGENTS; i++) {
        if (tp_portable[i] && runtime == 0x7000u + i + (tp_keys == &tp_joiner ? 0x100u : 0u)) {
            *klass = tp_portable[i] >> 63 ? WORLD_KEY_CREATED : WORLD_KEY_SAVED;
            return tp_portable[i];
        }
    }
    *klass = WORLD_KEY_NONE;
    return 0;
}
static void tp_ring(tp_node *sentinel) {
    sentinel->prev = sentinel->next = (uintptr_t)sentinel;
    sentinel->agent = 0;
}
static void tp_push(tp_node *sentinel, tp_node *node) {
    join_path_append((uintptr_t)sentinel, (uintptr_t)node);
}
static void tp_batch(tp_world *w, unsigned v, unsigned b, unsigned char flag, unsigned sentinel) {
    unsigned char *at = w->batches[v] + b * JOIN_PATH_BATCH;
    tp_ring(&w->sentinel[sentinel]);
    at[0] = flag;
    *(uint64_t *)(at + 8) = 0;
    *(uintptr_t *)(at + 0x10) = (uintptr_t)&w->sentinel[sentinel];
    *(uintptr_t *)(at + 0x18) = (uintptr_t)&w->sentinel[sentinel];
}
static void tp_member(tp_world *w, unsigned v, unsigned b, unsigned agent) {
    unsigned char *at = w->batches[v] + b * JOIN_PATH_BATCH;
    tp_push(*(tp_node **)(at + 0x10), &w->node[agent]);
    ++*(uint64_t *)(at + 8);
}
static void tp_pending(tp_world *w, unsigned agent) {
    tp_push(&w->sentinel[3], &w->node[agent]);
    ++*(uint64_t *)(w->manager + JOIN_PATH_PENDING);
}
/* joiner: the load order of the new-agent list, the agents present (a mask). */
static void tp_build(tp_world *w, int joiner, const unsigned *order, unsigned n) {
    memset(w, 0, sizeof(*w));
    unsigned char *m = w->manager;
    for (unsigned i = 0; i < TP_AGENTS; i++) {
        uint64_t runtime = 0x7000u + i + (joiner ? 0x100u : 0u);
        memcpy(w->owner[i] + 8, &runtime, 8);
        *(uintptr_t *)(w->agent[i] + PATH_DET_AGENT_OWNER) = (uintptr_t)w->owner[i];
        w->node[i].agent = (uintptr_t)w->agent[i];
    }
    uintptr_t v0[2] = {(uintptr_t)w->batches[0], (uintptr_t)w->batches[0] + 2 * JOIN_PATH_BATCH},
              v1[2] = {(uintptr_t)w->batches[1], (uintptr_t)w->batches[1] + JOIN_PATH_BATCH};
    memcpy(m + JOIN_PATH_VECTORS, v0, 16);
    memcpy(m + JOIN_PATH_VECTORS + 0x18, v1, 16);
    tp_batch(w, 0, 0, 1, 0);
    tp_batch(w, 0, 1, 0, 1);
    tp_batch(w, 1, 0, 0, 2);
    tp_ring(&w->sentinel[3]);
    *(uintptr_t *)(m + JOIN_PATH_PENDING + 8) = (uintptr_t)&w->sentinel[3];
    *(int32_t *)(m + JOIN_PATH_STATE) = 2;
    m[JOIN_PATH_WAITED] = 1;
    m[JOIN_PATH_SKIP] = 1;
    if (!joiner) {
        tp_member(w, 0, 0, TP_SHIP);
        tp_member(w, 0, 0, TP_CARGO);
        *(uintptr_t *)(w->batches[0] + 0x18) = (uintptr_t)&w->node[TP_CARGO];
        tp_member(w, 0, 1, TP_LOCAL);
        *(uintptr_t *)(w->batches[0] + JOIN_PATH_BATCH + 0x18) = (uintptr_t)&w->node[TP_LOCAL];
        tp_pending(w, TP_TURRET);
        *(uint64_t *)(m + JOIN_PATH_NEXT) = 1;
        m[JOIN_PATH_SKIP] = 0;
    } else {
        for (unsigned i = 0; i < n; i++) {
            tp_pending(w, order[i]);
        }
    }
    /* a region: a DamageField, a field of another kind, a DamageField */
    *(void **)w->region = X4P(JOIN_REGION_VTABLE);
    {
        uint64_t runtime = joiner ? 0x7205u : 0x7105u;
        memcpy(w->region + 8, &runtime, 8);
    }
    for (unsigned f = 0; f < 3; f++) {
        *(void **)w->field[f] = X4P((f == 1 ? 0x2c4b400u : REGION_RNG_FIELD_VTABLE));
        w->fields[f] = (uintptr_t)w->field[f];
        double last = joiner ? 28.183
                      : f    ? 20.383
                             : 27.316333333333866,
               due = joiner ? 28.183
                     : f    ? 21.5
                            : 28.4;
        memcpy(w->field[f] + REGION_RNG_LAST, &last, 8);
        memcpy(w->field[f] + REGION_RNG_DUE, &due, 8);
    }
    uintptr_t fv[2] = {(uintptr_t)w->fields, (uintptr_t)(w->fields + 3)};
    memcpy(w->region + REGION_RNG_FIELDS, fv, 16);
}
/* Every batch's ring and the new-agent list as portable IDs in list order ('-' an Agent without one), with
 * the cursor ('*'). */
static void tp_layout(tp_world *w, char *out, size_t cap) {
    size_t used = 0;
    out[0] = 0;
    tp_keys = w;
    for (unsigned v = 0; v < 2; v++) {
        for (unsigned b = 0; b < (v ? 1u : 2u); b++) {
            unsigned char *at = w->batches[v] + b * JOIN_PATH_BATCH;
            uintptr_t s = *(uintptr_t *)(at + 0x10), cursor = *(uintptr_t *)(at + 0x18), *nodes = NULL;
            uint64_t count = *(uint64_t *)(at + 8);
            assert(join_path_ring(s, count, &nodes, "test"));
            used += (size_t)snprintf(out + used, cap - used, "%s%u.%u:", used ? " " : "", v, b);
            for (uint64_t i = 0; i < count; i++) {
                uint64_t k = join_path_owner(nodes[i]);
                used += (size_t)snprintf(out + used, cap - used, "%s%llx%s", i ? "," : "",
                                         (unsigned long long)k, nodes[i] == cursor ? "*" : "");
            }
            if (!count) {
                assert(cursor == s);
                used += (size_t)snprintf(out + used, cap - used, "-");
            }
            free(nodes);
        }
    }
    uintptr_t *nodes = NULL;
    uint64_t count = *(uint64_t *)(w->manager + JOIN_PATH_PENDING);
    assert(join_path_ring(*(uintptr_t *)(w->manager + JOIN_PATH_PENDING + 8), count, &nodes, "test"));
    used += (size_t)snprintf(out + used, cap - used, " new:");
    for (uint64_t i = 0; i < count; i++) {
        used += (size_t)snprintf(out + used, cap - used, "%s%llx", i ? "," : "",
                                 (unsigned long long)join_path_owner(nodes[i]));
    }
    free(nodes);
    snprintf(out + used, cap - used, " next=%llu/%llu",
             (unsigned long long)*(uint64_t *)(w->manager + JOIN_PATH_NEXT),
             (unsigned long long)*(uint64_t *)(w->manager + JOIN_PATH_NEXT + 8));
}
static unsigned tp_primes;
static int tp_prime_stub(unsigned char *manager, char *why, size_t cap) {
    (void)why;
    (void)cap;
    ++tp_primes;
    manager[JOIN_PATH_SKIP] = 0;
    return 1;
}
/* PathingManager::Run for one wake (0xeabf00): wait, the pass time from TimerBase, a pass only without the
 * skip flag, the flag cleared, done. */
static volatile LONG tp_passes;
static DWORD WINAPI tp_run(void *arg) {
    unsigned char *m = arg;
    if (WaitForSingleObject(*(HANDLE *)(m + JOIN_PATH_WAKE), 5000) != WAIT_OBJECT_0) {
        return 1;
    }
    memcpy(m + JOIN_PATH_TIME, X4P(GAME_RVA), 8);
    if (!m[JOIN_PATH_SKIP]) {
        InterlockedIncrement(&tp_passes);
    }
    m[JOIN_PATH_SKIP] = 0;
    ReleaseSemaphore(*(HANDLE *)(m + JOIN_PATH_DONE), 1, NULL);
    return 0;
}
static void *tp_find(void *map, uint64_t runtime, unsigned mode) {
    tp_world *w = map;
    assert(mode == 4);
    uint64_t own;
    memcpy(&own, w->region + 8, 8);
    return runtime == own ? w->region : NULL;
}
static void test_join_path_region(void) {
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PATH_MANAGER), 8);
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    int (*prime)(unsigned char *, char *, size_t) = join_path_prime;
    double game_saved;
    memcpy(&game_saved, X4P(GAME_RVA), 8);
    join_key = tp_key;
    join_path_prime = tp_prime_stub;
    join_world_find = tp_find;
    /* The saver: PATH as golden_v4 (the round-robin index of vector 0 at 1), REGION of the two DamageFields.
     */
    tp_build(&tp_session, 0, NULL, 0);
    tp_keys = &tp_session;
    *(unsigned char **)(X4P(JOIN_PATH_MANAGER)) = tp_session.manager;
    join_tables t;
    memset(&t, 0, sizeof(t));
    assert(join_capture_path(&t));
    const join_path_rec want[9] = {{0, JOIN_PATH_KIND_MANAGER, 0, 2, 0, 1, 0},
                                   {0, JOIN_PATH_KIND_MANAGER, 1, 1, 0, 0, 0},
                                   {0, JOIN_PATH_KIND_BATCH, 0, 0, 1, 2, 1},
                                   {0, JOIN_PATH_KIND_BATCH, 0, 1, 0, 1, 0},
                                   {0, JOIN_PATH_KIND_BATCH, 1, 0, 0, 0, 0},
                                   {0x2001, JOIN_PATH_KIND_MEMBER, 0, 0, 0, 0, 0},
                                   {0x2003, JOIN_PATH_KIND_MEMBER, 0, 0, 1, 0, 0},
                                   {0, JOIN_PATH_KIND_MEMBER, 0, 1, 0, 0, JOIN_PATH_LOCAL},
                                   {0x2004, JOIN_PATH_KIND_PENDING, 0, 0, 0, 0, 0}};
    assert(t.npath == 9 && !memcmp(t.path, want, sizeof(want)));
    {
        uint32_t cap = 0;
        assert(join_capture_region(&t, tp_session.region, TP_REGION_KEY, &cap) && t.nregion == 2);
        assert(t.region[0].region == TP_REGION_KEY && t.region[0].field == 0 &&
               t.region[0].last == tj_bits(27.316333333333866) && t.region[0].due == tj_bits(28.4) &&
               t.region[1].field == 2 && t.region[1].last == tj_bits(20.383) &&
               t.region[1].due == tj_bits(21.5));
    }
    char layout[256];
    tp_layout(&tp_session, layout, sizeof(layout));
    assert(!strcmp(layout, "0.0:2001,2003* 0.1:0* 1.0:- new:2004 next=1/0"));
    /* A broken ring, a cursor outside its batch: the capture refuses, naming them. */
    {
        join_tables bad;
        memset(&bad, 0, sizeof(bad));
        tp_session.node[TP_CARGO].prev = 0x1234;
        assert(!join_capture_path(&bad) && strstr(join_fault, "path,check=batch_link,index=1") &&
               strstr(join_fault, "vector=0,batch=0"));
        tp_session.node[TP_CARGO].prev = (uintptr_t)&tp_session.node[TP_SHIP];
        join_tables_free(&bad);
        memset(&bad, 0, sizeof(bad));
        *(uintptr_t *)(tp_session.batches[0] + 0x18) = (uintptr_t)&tp_session.node[TP_TURRET];
        assert(!join_capture_path(&bad) && strstr(join_fault, "path,check=cursor,vector=0,batch=0"));
        *(uintptr_t *)(tp_session.batches[0] + 0x18) = (uintptr_t)&tp_session.node[TP_CARGO];
        join_tables_free(&bad);
    }
    /* The joiner (report): its load order turret, ship, its own Agent, the local one, the cargo bay. The
     * batches as the session's, the cursor on the cargo bay, the local member not placed (its batch empty,
     * the sentinel its cursor), the session's new Agent on the list, the joiner's two others parked in their
     * order, the round-robin indices; one wake. */
    static const unsigned order[] = {TP_TURRET, TP_SHIP, TP_EXTRA, TP_LOCAL, TP_CARGO};
    tp_build(&tp_joiner, 1, order, 5);
    tp_keys = &tp_joiner;
    *(unsigned char **)(X4P(JOIN_PATH_MANAGER)) = tp_joiner.manager;
    t.version = JOIN_PACKAGE_VERSION;
    memset(&join_rx, 0, sizeof(join_rx));
    tp_primes = 0;
    assert(join_admit_path(&t, 0));
    assert(join_rx.path_members == 2 && join_rx.path_pending == 1 && join_rx.path_missing == 0 &&
           join_rx.path_local == 1 && join_rx.path_extra == 2 && join_rx.path_shape == 0 &&
           join_rx.path_primed == 1 && tp_primes == 1 && !tp_joiner.manager[JOIN_PATH_SKIP]);
    tp_layout(&tp_joiner, layout, sizeof(layout));
    assert(!strcmp(layout, "0.0:2001,2003* 0.1:- 1.0:- new:2004 next=1/0"));
    {
        uintptr_t *parked = NULL;
        assert(join_path_ring((uintptr_t)join_path_parked, 2, &parked, "test") &&
               parked[0] == (uintptr_t)&tp_joiner.node[TP_EXTRA] &&
               parked[1] == (uintptr_t)&tp_joiner.node[TP_LOCAL]);
        free(parked);
        join_path_parked[0] = join_path_parked[1] = (uintptr_t)join_path_parked;
    }
    {
        int extra = 0;
        for (unsigned i = 0; i < join_rx.nrows; i++) {
            extra |= strstr(join_rx.rows[i], "path side=joiner id=8000000000000099 why=extra") != NULL;
        }
        assert(extra);
    }
    /* Strict: the local member and the extras refuse before anything is written. */
    tp_build(&tp_joiner, 1, order, 5);
    memset(&join_rx, 0, sizeof(join_rx));
    tp_primes = 0;
    assert(join_admit_path(&t, 1) && join_rx.path_local == 1 && join_rx.path_extra == 2 &&
           !join_rx.path_members && !tp_primes);
    tp_layout(&tp_joiner, layout, sizeof(layout));
    assert(!strcmp(layout, "0.0:- 0.1:- 1.0:- new:2004,2001,8000000000000099,0,2003 next=0/0"));
    /* Strict and whole: a session without the local member, a joiner without Agents of its own. Every Agent
     * placed. */
    {
        join_tables s = t;
        join_path_rec clean[8];
        memcpy(clean, want, sizeof(clean));
        clean[3].value = 0;
        clean[3].position = 0;
        clean[7] = want[8];
        s.path = clean;
        s.npath = 8;
        assert(join_path_shape(clean, 8));
        static const unsigned loaded[] = {TP_CARGO, TP_TURRET, TP_SHIP};
        tp_build(&tp_joiner, 1, loaded, 3);
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_path(&s, 1) && join_rx.path_members == 2 && join_rx.path_pending == 1 &&
               !join_rx.path_extra && !join_rx.path_local && !join_rx.path_shape && join_rx.path_primed == 1);
        tp_layout(&tp_joiner, layout, sizeof(layout));
        assert(!strcmp(layout, "0.0:2001,2003* 0.1:- 1.0:- new:2004 next=1/0"));
        /* again on that joiner: its batches are not empty any more (shape, nothing written) */
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_path(&s, 0) && join_rx.path_shape == 1 && !join_rx.path_members &&
               strstr(join_rx.rows[0], "path side=joiner why=shape check=batch,vector=0,batch=0"));
        /* another number of batches: shape */
        tp_build(&tp_joiner, 1, loaded, 3);
        *(uintptr_t *)(tp_joiner.manager + JOIN_PATH_VECTORS + 8) -= JOIN_PATH_BATCH;
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_path(&s, 0) && join_rx.path_shape == 1 &&
               strstr(join_rx.rows[0], "check=batches,vector=0,joiner=1,session=2"));
        /* a session Agent the joiner does not have: missing (report places the rest) */
        static const unsigned short_order[] = {TP_TURRET, TP_SHIP};
        tp_build(&tp_joiner, 1, short_order, 2);
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_path(&s, 0) && join_rx.path_missing == 1 && join_rx.path_members == 1 &&
               strstr(join_rx.rows[0], "path side=session id=0000000000002003 why=missing kind=2 at=0/0/1"));
        tp_layout(&tp_joiner, layout, sizeof(layout));
        assert(!strcmp(layout, "0.0:2001* 0.1:- 1.0:- new:2004 next=1/0"));
    }
    /* The wake itself: PathingManager::Run on a thread with the engine's two semaphores. The skip flag keeps
     * the pass out; the pass time is TimerBase's; a pass in flight (waited 0) is not woken. */
    {
        unsigned char *m = tp_joiner.manager;
        HANDLE wake = CreateSemaphoreW(NULL, 0, 1, NULL), done = CreateSemaphoreW(NULL, 0, 1, NULL);
        assert(wake && done);
        memcpy(m + JOIN_PATH_WAKE, &wake, 8);
        memcpy(m + JOIN_PATH_DONE, &done, 8);
        double game = 28.183;
        memcpy(X4P(GAME_RVA), &game, 8);
        m[JOIN_PATH_SKIP] = 0;
        m[JOIN_PATH_WAITED] = 1;
        *(int32_t *)(m + JOIN_PATH_STATE) = 2;
        tp_passes = 0;
        HANDLE thread = CreateThread(NULL, 0, tp_run, m, 0, NULL);
        assert(thread);
        char why[96];
        assert(join_path_prime_native(m, why, sizeof(why)) && !m[JOIN_PATH_SKIP] && !tp_passes);
        double time;
        memcpy(&time, m + JOIN_PATH_TIME, 8);
        assert(time == 28.183);
        assert(WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0);
        CloseHandle(thread);
        m[JOIN_PATH_WAITED] = 0;
        assert(!join_path_prime_native(m, why, sizeof(why)) && !strcmp(why, "state=2,waited=0"));
        CloseHandle(wake);
        CloseHandle(done);
        memset(m + JOIN_PATH_DONE, 0, 16);
    }
    /* REGION into the joiner's region (another runtime ID): both fields' times written; a field index that is
     * no DamageField, a region the joiner lacks. */
    {
        join_tables mine;
        memset(&mine, 0, sizeof(mine));
        join_id_rec id = {0x7205u, TP_REGION_KEY, WORLD_KEY_SAVED, 0};
        mine.ids = &id;
        mine.nids = 1;
        join_world_map = &tp_joiner;
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_region(&t, &mine) && join_rx.region_applied == 2 && join_rx.region_fixed == 2 &&
               !join_rx.region_missing && !join_rx.region_shape);
        for (unsigned f = 0; f < 3; f += 2) {
            assert(!memcmp(tp_joiner.field[f] + REGION_RNG_LAST, tp_session.field[f] + REGION_RNG_LAST, 16));
        }
        assert(join_admit_region(&t, &mine) && join_rx.region_applied == 4 &&
               join_rx.region_fixed == 2); /* nothing differs any more */
        t.region[1].field = 1;
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_region(&t, &mine) && join_rx.region_shape == 1 &&
               strstr(join_rx.rows[0], "region side=joiner id=0000000000002005 field=1 why=shape"));
        t.region[1].field = 2;
        id.runtime = 0x7999u;
        memset(&join_rx, 0, sizeof(join_rx));
        assert(join_admit_region(&t, &mine) && join_rx.region_missing == 2 &&
               strstr(join_rx.rows[0], "region side=session id=0000000000002005 field=0 why=missing"));
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_tables_free(&t);
    memcpy(X4P(JOIN_PATH_MANAGER), &saved_manager, 8);
    memcpy(X4P(GAME_RVA), &game_saved, 8);
    join_key = key;
    join_path_prime = prime;
    join_world_find = find;
    join_world_map = map;
    puts("hot join PATH and REGION: the pathing manager's batches (members by owner, cursor, flag), round-robin indices and new agents "
         "captured; rebuilt on a joiner from its new-agent list in the session's layout (local, extra, missing, shape, strict without "
         "writes), its pathing thread woken once with the skip flag; damage field pass times written PASS");
}
/* The save boundary's PORD test (join_orders_pending) on a synthetic pathing manager with the engine's order
 * list: +0xb8 the sentinel node, +0xc0 the size; a node {next, prev, +0x10 the key, +0x18 the order}. No
 * manager and an empty list let the save go; one queued order (an OnCollisionOrder) holds it as busy with
 * path_orders:1 and its class, and the list stays as it was. */
static uint64_t test_tp_zone_key(void *zone) {
    return zone ? 0xabcu : 0u;
}
static unsigned test_tp_offs, test_tp_readies;
static void test_tp_network_off(void *network) {
    (void)network;
    ++test_tp_offs;
}
static char test_tp_ready(void *network) {
    (void)network;
    ++test_tp_readies;
    return 1;
}
static unsigned test_tp_switch_ons;
static int test_tp_switch_fails; /* builds that fail first; -1: every one */
static void test_tp_switch_on(void *object) {
    ++test_tp_switch_ons;
    if (test_tp_switch_fails < 0) {
        return;
    }
    if (test_tp_switch_fails > 0) {
        --test_tp_switch_fails;
        return;
    }
    ((unsigned char *)object)[0x1d0] = 1;
}
static void test_join_orders_pending(void) {
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PORD_MANAGER), 8);
    static __attribute__((aligned(16))) unsigned char m[0x100];
    static uintptr_t sentinel[4], node[4], order[2];
    char why[48] = "-";
    uint64_t size = 0;
    const uintptr_t s = (uintptr_t)sentinel;
    memset(m, 0, sizeof(m));
    memset(sentinel, 0, sizeof(sentinel));
    memset(node, 0, sizeof(node));
    *(unsigned char **)(X4P(JOIN_PORD_MANAGER)) = NULL;
    assert(!join_orders_pending(why, sizeof(why)) && !strcmp(why, "-"));
    sentinel[0] = sentinel[1] = s;
    memcpy(m + JOIN_PORD_LIST, &s, 8);
    memcpy(m + JOIN_PORD_LIST + 8, &size, 8);
    *(unsigned char **)(X4P(JOIN_PORD_MANAGER)) = m;
    assert(!join_orders_pending(why, sizeof(why)) && !strcmp(why, "-"));
    order[0] = (uintptr_t)X4P(0x2c51478u);
    order[1] = 0;
    node[0] = s;
    node[1] = s;
    node[2] = 0x7001;
    node[3] = (uintptr_t)order;
    sentinel[0] = sentinel[1] = (uintptr_t)node;
    size = 1;
    memcpy(m + JOIN_PORD_LIST + 8, &size, 8);
    join_pord_saver = 0;
    assert(join_orders_pending(why, sizeof(why)) && !strcmp(why, "path_orders:1") && join_pord_saver == 1);
    assert(join_pord_svt[0] == 0x2c51478u && join_pord_svtn[0] == 1 && !join_pord_svt[1]);
    uint64_t left = 0;
    memcpy(&left, m + JOIN_PORD_LIST + 8, 8);
    assert(sentinel[0] == (uintptr_t)node && sentinel[1] == (uintptr_t)node && node[0] == s && left == 1 &&
           order[0] == (uintptr_t)X4P(0x2c51478u));
    memcpy(X4P(JOIN_PORD_MANAGER), &saved_manager, 8);
    join_pord_saver = 0;
    puts("hot join save boundary: queued Path orders hold the save as busy (path_orders:N, the classes), counted only; no "
         "manager or an empty list let it go PASS");
}
/* PORD drain: a synthetic ApplyQueuedOrders that empties the manager's list (or, keep, leaves it) */
static unsigned test_pord_applies;
static int test_pord_apply_keep;
static void test_pord_apply(void *manager) {
    unsigned char *m = manager;
    uintptr_t s = 0;
    const uint64_t zero = 0;
    ++test_pord_applies;
    if (test_pord_apply_keep) {
        return;
    }
    memcpy(&s, m + JOIN_PORD_LIST, 8);
    ((uintptr_t *)s)[0] = ((uintptr_t *)s)[1] = s;
    memcpy(m + JOIN_PORD_LIST + 8, &zero, 8);
}
static void test_join_pord_drain(void) {
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PORD_MANAGER), 8);
    static __attribute__((aligned(16))) unsigned char m[0x100];
    static uintptr_t sentinel[4], node[4], order[2];
    char why[48] = "-";
    uint64_t size = 0;
    const uintptr_t s = (uintptr_t)sentinel;
    memset(m, 0, sizeof(m));
    memset(sentinel, 0, sizeof(sentinel));
    memset(node, 0, sizeof(node));
    sentinel[0] = sentinel[1] = s;
    memcpy(m + JOIN_PORD_LIST, &s, 8);
    memcpy(m + JOIN_PORD_LIST + 8, &size, 8);
    *(unsigned char **)(X4P(JOIN_PORD_MANAGER)) = m;
    join_pord_apply_test = test_pord_apply;
    test_pord_applies = 0;
    test_pord_apply_keep = 0;
    join_pord_drains = join_pord_drained = 0;
    join_pord_drain(100);
    assert(!test_pord_applies && !join_pord_drains); /* an empty list: no call */
    order[0] = (uintptr_t)X4P(0x2c51478u);
    order[1] = 0;
    node[0] = s;
    node[1] = s;
    node[2] = 0x7001;
    node[3] = (uintptr_t)order;
    sentinel[0] = sentinel[1] = (uintptr_t)node;
    size = 1;
    memcpy(m + JOIN_PORD_LIST + 8, &size, 8);
    join_pord_drain_on = 0;
    join_pord_drain(100);
    assert(!test_pord_applies); /* the switch off: the busy test as before */
    assert(join_orders_pending(why, sizeof(why)) && !strcmp(why, "path_orders:1"));
    join_pord_drain_on = 1;
    join_pord_drain(100);
    assert(test_pord_applies == 1 && join_pord_drains == 1 && join_pord_drained == 1 && sentinel[0] == s &&
           sentinel[1] == s);
    strcpy(why, "-");
    assert(!join_orders_pending(why, sizeof(why)) && !strcmp(why, "-")); /* applied: the save goes ahead */
    /* CBUSY: the applied OnCollisionOrder is counted for this boundary; off, or another boundary, the save goes
     * ahead */
    assert(join_pord_collide == 1 && join_pord_collide_tick == 100);
    join_collide_busy_on = 0;
    assert(!join_collide_pending(100, why, sizeof(why)) && !strcmp(why, "-"));
    join_collide_busy_on = 1;
    join_collide_declined = 0;
    assert(join_collide_pending(100, why, sizeof(why)) && !strcmp(why, "collisions:1/0") &&
           join_collide_declined == 1);
    strcpy(why, "-");
    assert(!join_collide_pending(101, why, sizeof(why)) && !strcmp(why, "-") && join_collide_declined == 1);
    join_collide_busy_on = 0;
    join_collide_declined = 0;
    sentinel[0] = sentinel[1] = (uintptr_t)node;
    memcpy(m + JOIN_PORD_LIST + 8, &size, 8);
    test_pord_apply_keep = 1; /* orders left: still busy */
    join_pord_drain(100);
    assert(test_pord_applies == 1u + JOIN_PORD_PASSES && join_orders_pending(why, sizeof(why)) &&
           !strcmp(why, "path_orders:1"));
    /* the boundary drains only at a session client's T */
    const uint64_t at = join_avdc_at;
    join_avdc_at = 0;
    test_pord_applies = 0;
    join_boundary(100);
    assert(!test_pord_applies);
    join_avdc_at = at;
    join_pord_apply_test = NULL;
    test_pord_apply_keep = 0;
    join_pord_saver = 0;
    join_pord_drains = join_pord_drained = 0;
    memcpy(X4P(JOIN_PORD_MANAGER), &saved_manager, 8);
    puts("hot join save boundary: every session client applies the queued Path orders at T through "
         "ApplyQueuedOrders (PORD drain), then the busy test finds none; off, an empty list or orders left keep "
         "the old answer PASS");
}
/* The scripts' waiting states (join/cues.h): a scheduler whose heap moves while a state is applied and gets one
 * more, as when a cue starts another; the MoveWorker's clock, view and random word on this thread for the while. */
static unsigned char tcues_scheduler[0x60], tcues_heap[2][5][JOIN_CUES_ENTRY], tcues_cue[3][JOIN_CUES_HOLDS + 8u];
static unsigned char tcues_mine[0x320], tcues_worker[0x320];
static unsigned tcues_updates, tcues_applies, tcues_wrong, tcues_unnamed;
static unsigned char *tcues_tls(void) {
    return tcues_mine;
}
static void tcues_place(unsigned heap, unsigned entries) {
    unsigned char *const begin = tcues_heap[heap][0], *const end = begin + (size_t)entries * JOIN_CUES_ENTRY;
    memcpy(tcues_scheduler + JOIN_MD_HEAP, &begin, 8);
    memcpy(tcues_scheduler + JOIN_MD_HEAP + 8, &end, 8);
}
static void tcues_entry(unsigned heap, unsigned at, uint32_t kind, const unsigned char *cue) {
    memcpy(tcues_heap[heap][at] + 0xcu, &kind, 4);
    memcpy(tcues_heap[heap][at] + 0x10u, &cue, 8);
}
static int tcues_holds(unsigned cue) {
    int32_t holds;
    memcpy(&holds, tcues_cue[cue] + JOIN_CUES_HOLDS, 4);
    return holds;
}
static void tcues_thread(void) { /* the save's thread, as a cue sees it: the MoveWorker's words, its own beside them */
    tcues_wrong += memcmp(tcues_mine + 0x300, tcues_worker + 0x300, 8) != 0;
    tcues_wrong += memcmp(tcues_mine + 0x314, tcues_worker + 0x314, 4) != 0;
    tcues_wrong += memcmp(tcues_mine + 0x318, tcues_worker + 0x318, 8) != 0;
    tcues_wrong += tcues_mine[0x310] != 0x11 || tcues_mine[0x2ff] != 0x11;
}
static void tcues_update(unsigned char *scheduler) {
    tcues_wrong += scheduler != tcues_scheduler;
    tcues_unnamed += !pslot_frame_thread(); /* a player's scope is refused then: the session's end (161) */
    ++tcues_updates;
    if (join_cues_tls == tcues_tls) {
        tcues_thread();
    }
}
static void tcues_apply(unsigned char *cue) {
    tcues_thread();
    tcues_unnamed += !pslot_frame_thread();
    ++tcues_applies;
    if (cue == tcues_cue[1]) { /* a script of player 2 */
        InterlockedIncrement64(&mpp_frames);
    }
    if (cue == tcues_cue[0]) {
        memcpy(tcues_heap[1], tcues_heap[0], sizeof(tcues_heap[0]));
        memset(tcues_heap[0], 0xee, sizeof(tcues_heap[0]));
        tcues_entry(1, 4, JOIN_CUES_WAITS, tcues_cue[1]);
        tcues_place(1, 5);
    }
}
static void test_join_cues(void) {
    void (*const update)(unsigned char *) = join_cues_update, (*const apply)(unsigned char *) = join_cues_apply;
    unsigned char *(*const tls)(void) = join_cues_tls;
    const uintptr_t worker = join_cues_worker, scheduler = (uintptr_t)tcues_scheduler;
    const uint64_t at = join_avdc_at;
    const int hold = join_shape_hold_on, holds = 2;
    const DWORD named = ui_thread, other = GetCurrentThreadId() + 1u;
    unsigned char saved[8], mine[sizeof(tcues_mine)];
    memcpy(saved, X4P(JOIN_MD_SCHEDULER), 8);
    memset(tcues_mine, 0x11, sizeof(tcues_mine));
    memset(tcues_worker, 0x22, sizeof(tcues_worker));
    memcpy(mine, tcues_mine, sizeof(mine));
    for (unsigned i = 0; i < 3; i++) {
        memcpy(tcues_cue[i] + JOIN_CUES_HOLDS, &holds, 4);
    }
    memset(tcues_heap, 0, sizeof(tcues_heap));
    tcues_entry(0, 0, 2, tcues_cue[2]); /* delayed actions: they wait for their time */
    tcues_entry(0, 1, JOIN_CUES_WAITS, NULL); /* taken back */
    tcues_entry(0, 2, JOIN_CUES_WAITS, tcues_cue[0]);
    tcues_entry(0, 3, 1, tcues_cue[2]);
    tcues_place(0, 4);
    tcues_updates = tcues_applies = tcues_wrong = tcues_unnamed = 0;
    ui_thread = other; /* the boundary runs on the main thread, the MoveWorker waits */
    join_cues_update = tcues_update;
    join_cues_apply = tcues_apply;
    join_cues_tls = tcues_tls;
    join_cues_worker = (uintptr_t)tcues_worker;
    memcpy(X4P(JOIN_MD_SCHEDULER), &scheduler, 8);
    join_shape_hold_on = 0;
    join_cues_run(100);
    join_shape_hold_on = 1;
    join_cues_worker = 0;
    join_cues_run(100);
    join_cues_worker = (uintptr_t)tcues_worker;
    join_avdc_at = 0; /* no join at this step */
    join_boundary(100);
    assert(!tcues_updates && !tcues_applies && !join_cues_rounds && tcues_holds(0) == 2);
    join_cues_run(100);
    assert(tcues_updates == 2 && tcues_applies == 2 && !tcues_wrong && join_cues_rounds == 2 && join_cues_applied == 2);
    assert(tcues_holds(0) == 1 && tcues_holds(1) == 1 && tcues_holds(2) == 2);
    assert(!memcmp(mine, tcues_mine, sizeof(mine))); /* this thread's own words are back */
    join_cues_run(101); /* what the save's own loop finds: nothing */
    assert(tcues_updates == 3 && tcues_applies == 2 && join_cues_rounds == 1 && !join_cues_applied && !tcues_wrong);
    assert(!tcues_unnamed && ui_thread == other); /* each ran as the step's thread, whose name is the MoveWorker's again */
    ui_thread = named;
    memcpy(X4P(JOIN_MD_SCHEDULER), saved, 8);
    join_cues_update = update;
    join_cues_apply = apply;
    join_cues_tls = tls;
    join_cues_worker = worker;
    join_shape_hold_on = hold;
    join_avdc_at = at;
}
/* The scripts in every other save (join/cues.h, SAVE_SCRIPTS): behind the step a save was asked for they run on every
 * client, on one that cannot save too, as the step's thread; right before X4's save once more, and its own loop finds
 * nothing. X4's writing itself has the main thread's name. */
static unsigned tscripts_saves;
static unsigned char tscripts_save(const char *file, const char *name) {
    (void)file;
    (void)name;
    ++tscripts_saves;
    tcues_wrong += join_cues_waiting(tcues_scheduler) != 0 || pslot_frame_thread();
    return 1;
}
static int tscripts_cannot(char *why, size_t capacity) {
    snprintf(why, capacity, "is_saving_possible_6");
    return 0;
}
static void tscripts_heap(void) { /* player 1's state that waits, one that starts player 2's, an action of a later time */
    const double later = 1e9;
    memset(tcues_heap, 0, sizeof(tcues_heap));
    tcues_entry(0, 0, JOIN_CUES_WAITS, tcues_cue[0]);
    tcues_entry(0, 1, 2, tcues_cue[2]);
    memcpy(tcues_heap[0][1], &later, 8);
    tcues_place(0, 2);
}
static void tscripts_apply(unsigned char *cue) {
    tcues_unnamed += !pslot_frame_thread();
    ++tcues_applies;
    if (cue == tcues_cue[0]) {
        tcues_entry(0, 2, JOIN_CUES_WAITS, tcues_cue[1]);
        tcues_place(0, 3);
    } else {
        InterlockedIncrement64(&mpp_frames);
    }
}
static void test_join_scripts(void) {
    void (*const update)(unsigned char *) = join_cues_update, (*const apply)(unsigned char *) = join_cues_apply;
    unsigned char *(*const tls)(void) = join_cues_tls;
    unsigned char (*const save)(const char *, const char *) = join_save_call;
    int (*const checks)(char *, size_t) = psave_checks;
    const uintptr_t worker = join_cues_worker, scheduler = (uintptr_t)tcues_scheduler;
    const DWORD named = ui_thread, other = GetCurrentThreadId() + 1u;
    const unsigned scope = pstk_scope_slot;
    const int hold = join_shape_hold_on, active = stats.active;
    const psave_state armed = psave;
    const LONG failures = psave_failures;
    const double now = 1000.0;
    const WCHAR folder[] = L"x4lan-none\\";
    unsigned char saved[8];
    memcpy(saved, X4P(JOIN_MD_SCHEDULER), 8);
    memcpy(X4P(JOIN_MD_SCHEDULER), &scheduler, 8);
    memset(tcues_mine, 0x11, sizeof(tcues_mine));
    memset(tcues_worker, 0x22, sizeof(tcues_worker));
    memcpy(tcues_worker + 0x300, &now, 8);
    join_cues_update = tcues_update;
    join_cues_apply = tscripts_apply;
    join_cues_tls = tcues_tls;
    join_save_call = tscripts_save;
    psave_checks = tscripts_cannot;
    join_shape_hold_on = 0; /* the join's switch has no say in a save */
    stats.active = 1;
    ui_thread = other;
    tcues_updates = tcues_applies = tcues_wrong = tcues_unnamed = tscripts_saves = 0;
    /* Asked for behind step 100; this client cannot save: the scripts run all the same, once, in that step. */
    tscripts_heap();
    psave_arm_at(100, 0, folder, 0);
    join_scripts_due(100);
    assert(join_scripts_at == 100 && join_cues_worker == (uintptr_t)join_tls_block());
    join_cues_worker = (uintptr_t)tcues_worker;
    psave_boundary(99);
    assert(!tcues_updates && join_scripts_at == 100);
    psave_boundary(100);
    assert(psave.state == PSAVE_FAILED && !tscripts_saves);
    assert(tcues_applies == 2 && join_cues_due == 1 && join_cues_owned == 1 && !join_cues_left && !join_cues_busy);
    const unsigned ran = tcues_updates;
    psave_boundary(100);
    psave_boundary(101);
    assert(tcues_updates == ran && !join_scripts_at);
    /* A client whose save could not even be armed (its folder): the scripts run there too. */
    tscripts_heap();
    memset(&psave, 0, sizeof(psave));
    join_scripts_due(200);
    join_cues_worker = (uintptr_t)tcues_worker;
    psave_boundary(200);
    assert(tcues_applies == 4 && join_cues_owned == 1 && !join_cues_left);
    /* A step that was never at a boundary: nothing is made up for later. */
    tscripts_heap();
    join_scripts_due(300);
    join_cues_worker = (uintptr_t)tcues_worker;
    psave_boundary(301);
    assert(tcues_applies == 4 && !join_scripts_at);
    /* X4's save itself, asked for by no step (the quit's): what waits runs before it, not in it. */
    assert(join_save_with_tls("mpsave/s", "MP save", 0) && tscripts_saves == 1);
    assert(tcues_applies == 6 && join_cues_due == 1 && join_cues_owned == 1 && !join_cues_left);
    assert(join_save_with_tls("mpsave/s", "MP save", 0) && tscripts_saves == 2);
    assert(tcues_applies == 6 && !join_cues_due && !join_cues_owned && !join_cues_left);
    /* A player's scope is open: nothing runs, and it is told. */
    tscripts_heap();
    pstk_scope_slot = 2;
    join_scripts_last((uintptr_t)tcues_worker);
    assert(tcues_applies == 6 && join_cues_busy && join_cues_left == 1);
    pstk_scope_slot = scope;
    /* The session is over: X4's save is X4's own. */
    stats.active = 0;
    tcues_updates = 0;
    join_scripts_last((uintptr_t)tcues_worker);
    assert(!tcues_updates);
    assert(!tcues_wrong && !tcues_unnamed && ui_thread == other);
    ui_thread = named;
    stats.active = active;
    psave = armed;
    psave_failures = failures;
    psave_checks = checks;
    join_save_call = save;
    memcpy(X4P(JOIN_MD_SCHEDULER), saved, 8);
    join_cues_update = update;
    join_cues_apply = apply;
    join_cues_tls = tls;
    join_cues_worker = worker;
    join_shape_hold_on = hold;
    puts("scripts in a save: run behind the save's step on every client, one that cannot save too, and before X4's save, "
         "as the step's thread; nothing left for X4's own loop PASS");
}
/* The traffic ships X4 keeps for use again (join/spare_ships.h): a tree of three alive ones whose order is not that of
 * their runtime IDs and one that something else holds too; the join saves at T = 100, its quiet window begins at 94. */
static unsigned char tspare_tree[0x30], tspare_node[4][0x30], tspare_ship[4][0x100];
static unsigned tspare_released, tspare_clears;
static uint64_t tspare_order[8];
static void tspare_life(unsigned ship, unsigned char life, int32_t holds) {
    tspare_ship[ship][JOIN_SPARE_LIFE] = life;
    memcpy(tspare_ship[ship] + JOIN_SPARE_HOLDS, &holds, 4);
}
static void tspare_place(unsigned first, unsigned ships) { /* a tree that leans to the right */
    const uint64_t count = ships;
    unsigned char *const begin = ships ? tspare_node[first] : tspare_tree;
    memset(tspare_node, 0, sizeof(tspare_node));
    for (unsigned i = first; i < first + ships; i++) {
        unsigned char *const ship = tspare_ship[i], *const up = i > first ? tspare_node[i - 1] : tspare_tree;
        unsigned char *const next = i + 1 < first + ships ? tspare_node[i + 1] : NULL;
        memcpy(tspare_node[i], &up, 8);
        memcpy(tspare_node[i] + 0x10, &next, 8);
        memcpy(tspare_node[i] + JOIN_SPARE_SHIP, &ship, 8);
    }
    memcpy(tspare_tree + 0x20, &begin, 8);
    memcpy(tspare_tree + 0x28, &count, 8);
}
static void tspare_release(unsigned char *ship) { /* X4's 0x3e5680 for the last hold */
    tcues_thread();
    memcpy(&tspare_order[tspare_released++], ship + JOIN_SPARE_RUNTIME, 8);
    memset(ship + JOIN_SPARE_HOLDS, 0, 4);
    ship[JOIN_SPARE_LIFE] = 1;
}
static void tspare_clear(void) {
    ++tspare_clears;
    tspare_place(0, 0);
}
static void test_join_spare_ships(void) {
    static const uint64_t runtime[4] = {0x30, 0x10, 0x20, 0x40};
    void (*const release)(unsigned char *) = join_spare_release, (*const clear)(void) = join_spare_clear;
    unsigned char *(*const tls)(void) = join_cues_tls;
    const uintptr_t worker = join_cues_worker;
    const uint64_t at = join_avdc_at, from = mt_quiet_from, to = mt_quiet_to;
    const int hold = join_shape_hold_on;
    memset(tspare_ship, 0, sizeof(tspare_ship));
    for (unsigned i = 0; i < 4; i++) {
        memcpy(tspare_ship[i] + JOIN_SPARE_RUNTIME, &runtime[i], 8);
        tspare_life(i, 0, 1);
    }
    memset(tcues_mine, 0x11, sizeof(tcues_mine));
    memset(tcues_worker, 0x22, sizeof(tcues_worker));
    tspare_released = tspare_clears = tcues_wrong = 0;
    join_spare_release = tspare_release;
    join_spare_clear = tspare_clear;
    join_spare_tree_test = tspare_tree;
    join_cues_tls = tcues_tls;
    join_cues_worker = (uintptr_t)tcues_worker;
    mt_quiet_from = mt_quiet_to = 0;
    assert(mt_quiet_at(100, 50) && mt_quiet_from == 94);
    join_avdc_at = 100;
    tspare_place(0, 3);
    join_shape_hold_on = 0;
    join_spare_run(94);
    join_shape_hold_on = 1;
    join_spare_run(93); /* the traffic still runs */
    assert(!tspare_released && !tspare_clears);
    join_spare_run(94);
    assert(tspare_released == 3 && !tspare_clears && !tcues_wrong && tcues_mine[0x300] == 0x11);
    assert(tspare_order[0] == 0x10 && tspare_order[1] == 0x20 && tspare_order[2] == 0x30);
    tspare_life(1, 2, 0);
    join_spare_run(95); /* two of them still wait for their event */
    assert(tspare_released == 3 && !tspare_clears);
    tspare_life(0, 2, 0);
    tspare_life(2, 2, 0);
    join_spare_run(96); /* all dead: the tree may let go of them */
    assert(tspare_released == 3 && tspare_clears == 1 && join_spare_ended == 3 && join_spare_cleared == 1);
    join_spare_run(97); /* an empty tree is X4's own business */
    assert(tspare_released == 3 && tspare_clears == 1);
    tspare_life(0, 0, 1);
    tspare_place(0, 1); /* one more leaves in the last step before T: it dies in T */
    join_spare_run(99);
    tspare_life(0, 2, 0);
    join_spare_run(100);
    assert(tspare_released == 4 && tspare_clears == 2 && !join_spare_count && !join_spare_held && !join_spare_ended);
    tspare_life(3, 0, 2);
    tspare_place(3, 1); /* something else holds it: it stays, and the row says so */
    join_spare_run(98);
    join_spare_run(100);
    assert(tspare_released == 4 && tspare_clears == 2 && join_spare_count == 1 && join_spare_held == 1);
    tspare_life(3, 0, 1);
    join_spare_run(101); /* behind T the traffic is every client's again */
    join_avdc_at = 0;
    join_spare_run(98); /* a joiner: no save of its own */
    assert(tspare_released == 4 && !tcues_wrong);
    join_spare_tree_test = NULL;
    join_spare_release = release;
    join_spare_clear = clear;
    join_cues_tls = tls;
    join_cues_worker = worker;
    join_avdc_at = at;
    mt_quiet_from = from;
    mt_quiet_to = to;
    join_shape_hold_on = hold;
}
static unsigned char tj_flight_pool[4][0x400];
static unsigned tj_flight_allocs;
static int tj_flight_fail;
static void *tj_flight_alloc(size_t bytes) {
    return tj_flight_fail || tj_flight_allocs >= 4 || bytes > 0x400 ? NULL
                                                                    : tj_flight_pool[tj_flight_allocs++];
}
static __attribute__((aligned(16))) unsigned char tj_big_pool[24][0x400];
static unsigned tj_big_allocs; /* versions 11, 12: more and larger lists */
static void *tj_big_alloc(size_t bytes) {
    return tj_big_allocs >= 24 || bytes > 0x400 ? NULL : tj_big_pool[tj_big_allocs++];
}
/* The engine's FlightPoint vectors as the joiner's ROUTE admission drives them (synthetic): clear sets end =
 * begin; push_back copy-constructs at the end what the engine's copy copies (+0x10..+0x67, +0x70..+0x7e,
 * +0x80..+0x8f; +0x08 and +0x7f stay as the buffer had them; the sub-point into a pool slot), first into a
 * fresh pool buffer of four entries when the vector has no room. tj_route_drop: the copy zeroes the reference
 * (the engine's when it finds no object for it). */
static __attribute__((aligned(16))) unsigned char tj_route_pool[4][4 * JOIN_AGENT_WAYPOINT],
        tj_route_subs[8][JOIN_ROUTE_SUBSIZE];
static unsigned tj_route_pools, tj_route_nsubs, tj_route_clears, tj_route_pushes;
static int tj_route_drop;
static void tj_route_reset(void) {
    tj_route_pools = tj_route_nsubs = tj_route_clears = tj_route_pushes = 0;
    tj_route_drop = 0;
}
static void tj_route_clear(void *vector) {
    uintptr_t *v = vector;
    v[1] = v[0];
    ++tj_route_clears;
}
static void tj_route_push(void *vector, const void *point) {
    uintptr_t *v = vector, sub = 0;
    const unsigned char *src = point;
    ++tj_route_pushes;
    if (v[1] == v[2]) {
        assert(tj_route_pools < 4);
        unsigned char *p = tj_route_pool[tj_route_pools++];
        const size_t used = v[1] - v[0];
        assert(used + JOIN_AGENT_WAYPOINT <= sizeof(tj_route_pool[0]));
        memset(p, 0xee, sizeof(tj_route_pool[0]));
        if (used) {
            memcpy(p, (void *)v[0], used);
        }
        v[0] = (uintptr_t)p;
        v[1] = v[0] + used;
        v[2] = v[0] + sizeof(tj_route_pool[0]);
    }
    unsigned char *dst = (unsigned char *)v[1];
    *(void **)dst = X4P(JOIN_ROUTE_POINT_VT);
    memcpy(dst + 0x10, src + 0x10, 0x58);
    memcpy(dst + 0x70, src + 0x70, 0xf);
    memcpy(dst + 0x80, src + 0x80, 0x10);
    if (tj_route_drop) {
        memset(dst + 0x10, 0, 8);
    }
    memcpy(&sub, src + JOIN_ROUTE_SUBPOINT, 8);
    if (sub) {
        assert(tj_route_nsubs < 8);
        unsigned char *u = tj_route_subs[tj_route_nsubs++];
        memset(u, 0, JOIN_ROUTE_SUBSIZE);
        *(void **)u = X4P(JOIN_ROUTE_NAV_VT);
        memcpy(u + 0x10, (const void *)(sub + 0x10), 0x50);
        sub = (uintptr_t)u;
    }
    memcpy(dst + JOIN_ROUTE_SUBPOINT, &sub, 8);
    v[1] += JOIN_AGENT_WAYPOINT;
}
static unsigned tshape_calls;
static double tshape_time;
static unsigned char *tshape_last, *tshape_tls_block, tshape_none[0x60];
static unsigned char *tshape_tls(void) {
    return tshape_tls_block;
}
static void tshape_update(unsigned char *record, unsigned char force) {
    assert(force == 1);
    ++tshape_calls;
    tshape_last = record;
    memcpy(&tshape_time, tshape_tls_block + 0x300, 8);
}
static uint64_t tconn_key(uint64_t runtime,
                          unsigned *klass); /* below: a runtime ID's key, runtime|0x100000 */
static unsigned tparts_calls, tparts_from, tparts_number;
static void *tparts_compound;
static void tparts_bounds(void *compound, uint32_t from, uint32_t number) {
    ++tparts_calls;
    tparts_compound = compound;
    tparts_from = from;
    tparts_number = number;
}
/* Five parts of one shape as two clients added them: two of X4's own at one place, told apart by their component;
 * one there of another kind; one turned; one elsewhere that belongs to the turned one's component. */
static void tparts_build(unsigned char *compound, unsigned char entry[5][JOIN_PARTS_ENTRY],
                         unsigned char leaf[5][0x48], unsigned char *inner, const unsigned *order) {
    static const float place[5][3] = {{1, 2, 3}, {1, 2, 3}, {1, 2, 3}, {1, 2, 3}, {-4, 0, 9}};
    static const uint64_t owner[5] = {0x7000u, 0x6000u, 0, 0x5000u, 0x5000u};
    const uint64_t count = 5;
    const uint16_t kind = JOIN_PARTS_COMPOUND;
    unsigned char *p = entry[0];
    memset(compound, 0, 0x68);
    memcpy(compound + JOIN_PARTS_KIND, &kind, 2);
    memcpy(compound + 0x50, &count, 8);
    memcpy(compound + 0x60, &p, 8);
    for (unsigned i = 0; i < 5; i++) {
        const unsigned k = order[i];
        const float turn[3] = {0.0f, k == 3 ? 0.5f : 0.0f, 0.0f};
        memset(leaf[k], 0, 0x48);
        leaf[k][JOIN_PARTS_KIND] = k == 2 ? 0u : JOIN_PARTS_DECORATED;
        leaf[k][JOIN_PARTS_KIND + 1] = k == 2 ? 6u : JOIN_PARTS_X4;
        memcpy(leaf[k] + JOIN_PARTS_INNER, &inner, 8);
        memcpy(leaf[k] + JOIN_PARTS_OWNER, &owner[k], 8);
        p = leaf[k];
        memset(entry[i], 0, JOIN_PARTS_ENTRY);
        memcpy(entry[i], &p, 8);
        memcpy(entry[i] + 8, place[k], 12);
        memcpy(entry[i] + 0x14, turn, 12);
        entry[i][0x24] = k != 3;
    }
}
/* The times of effects (join/effects.h): two definitions, one with two objects and one with one, all over whether they
 * still ran or not, and nothing beside them touched; the time in the ship. */
static void test_join_effects(void) {
    static uint64_t manager[16], kind[2][16], node[3][8];
    static unsigned char ship[JOIN_EFFECTS_SPEED + 0x10u];
    const double until[3] = {99.0, 102.9, 101.0}, next = 104.0, over = -1.0;
    const uint64_t beside = 0x1111111111111111ull;
    uint64_t kept[2][16];
    memset(manager, 0, sizeof(manager));
    memset(kind, 0, sizeof(kind));
    memset(node, 0, sizeof(node));
    for (unsigned i = 0; i < 3; i++) {
        node[i][4] = 0x100u + i;
        memcpy(&node[i][5], &until[i], 8);
        node[i][6] = beside;
    }
    node[0][2] = (uintptr_t)node[1]; /* the second the right child of the first */
    node[1][0] = (uintptr_t)node[0];
    node[0][0] = (uintptr_t)&kind[0][6];
    node[2][0] = (uintptr_t)&kind[1][6];
    kind[0][10] = (uintptr_t)node[0];
    kind[0][11] = 2;
    kind[1][10] = (uintptr_t)node[2];
    kind[1][11] = 1;
    kind[0][2] = (uintptr_t)kind[1];
    kind[1][0] = (uintptr_t)kind[0];
    kind[0][0] = (uintptr_t)&manager[2];
    manager[6] = (uintptr_t)kind[0];
    manager[7] = 2;
    memcpy(kept, kind, sizeof(kept));
    join_effects_kinds = join_effects_times = join_effects_running = join_effects_ship = join_effects_left = 0;
    join_effects_manager((unsigned char *)manager, 100.0);
    assert(join_effects_kinds == 2 && join_effects_times == 3 && join_effects_running == 2 && !join_effects_left);
    for (unsigned i = 0; i < 3; i++) {
        assert(node[i][4] == 0x100u + i && !node[i][5] && node[i][6] == beside);
    }
    assert(!memcmp(kept, kind, sizeof(kept)));
    kind[1][10] = 0; /* a map that says it has one and shows none */
    join_effects_manager((unsigned char *)manager, 100.0);
    assert(join_effects_times == 5 && join_effects_running == 2 && join_effects_left == 1);
    memset(ship, 0x11, sizeof(ship));
    memcpy(ship + JOIN_EFFECTS_SPEED, &next, 8);
    join_effects_object(ship);
    assert(join_effects_ship == 1 && !memcmp(ship + JOIN_EFFECTS_SPEED, &over, 8) &&
           ship[JOIN_EFFECTS_SPEED - 1u] == 0x11 && ship[JOIN_EFFECTS_SPEED + 8u] == 0x11);
    join_effects_object(ship); /* again: none waits */
    join_effects_object(NULL);
    assert(!join_effects_ship);
    join_effects_forget(800); /* no manager and no player's ship in this scene */
    assert(!join_effects_kinds && !join_effects_times && !join_effects_ship && !join_effects_left);
}
static void test_join_parts(unsigned char *body) {
    static unsigned char compound[0x68], around[0x40], entry[5][JOIN_PARTS_ENTRY], leaf[5][0x48], inner[0x40];
    static unsigned char first[5][JOIN_PARTS_ENTRY], was[0x10];
    static const unsigned built[5] = {0, 1, 2, 3, 4}, loaded[5] = {3, 4, 1, 0, 2};
    uint64_t (*const key)(uint64_t, unsigned *) = join_key;
    const sorder_bounds_fn bounds = join_parts_bounds;
    const int held = join_shape_hold_on;
    const uint64_t none = 0;
    uint64_t names, places;
    unsigned char *p = compound;
    memcpy(was, body + 0x40, sizeof(was));
    join_key = tconn_key;
    join_parts_bounds = tparts_bounds;
    join_shape_hold_on = 1;
    memset(around, 0, sizeof(around)); /* the body's shape: one that moves the centre, around the compound */
    around[JOIN_PARTS_KIND] = JOIN_PARTS_DECORATED;
    around[JOIN_PARTS_KIND + 1] = 11u;
    memcpy(around + JOIN_PARTS_INNER, &p, 8);
    p = around;
    memcpy(body + 0x40, &p, 8);
    tparts_calls = 0;
    tparts_build(compound, entry, leaf, inner, built);
    join_parts_order(800);
    assert(join_parts.shapes == 1 && join_parts.parts == 5 && join_parts.turned == 1 && join_parts.moved &&
           !join_parts.ties && !join_parts.over && !join_parts.unread);
    assert(tparts_calls == 1 && tparts_compound == compound && !tparts_from && tparts_number == 5);
    memcpy(first, entry, sizeof(first));
    names = join_parts.names;
    places = join_parts.places;
    for (unsigned i = 0; i < 5; i++) { /* the one without a component, then by component, then by place */
        static const unsigned sorted[5] = {2, 4, 3, 1, 0};
        p = leaf[sorted[i]];
        assert(!memcmp(entry[i], &p, 8));
    }
    /* the shape is told in one row, its parts one by one only when it has many */
    assert(strstr(join_parts_sums.row, " JOIN_PARTS_SHAPE tick=800 ") && strstr(join_parts_sums.row, ":5:") &&
           !join_parts_sums.n && !join_parts_poses_told.n && !join_parts_told);
    join_parts_many = 5u;
    join_parts_order(800); /* in order already: nothing is written */
    join_parts_many = 40u;
    assert(join_parts_told == 5 && !join_parts_poses_told.n &&
           strstr(join_parts_poses_told.row, " JOIN_PARTS_POSE tick=800 "));
    assert(join_parts.shapes == 1 && !join_parts.turned && !join_parts.moved && tparts_calls == 1);
    tparts_build(compound, entry, leaf, inner, loaded); /* another client's order: the same after it */
    join_parts_order(800);
    assert(join_parts.turned == 1 && tparts_calls == 2 && !memcmp(first, entry, sizeof(first)));
    assert(join_parts.names == names && join_parts.places == places);
    { /* a last bit in one part's place moves no other component's part */
        float x;
        memcpy(&x, entry[3] + JOIN_PARTS_POSE, 4);
        x = nextafterf(x, 9.0f);
        memcpy(entry[3] + JOIN_PARTS_POSE, &x, 4);
        join_parts_order(800);
        assert(!join_parts.turned && join_parts.shapes == 1);
        assert(join_parts.names == names && join_parts.places != places);
        memcpy(entry[3], first[3], JOIN_PARTS_ENTRY);
    }
    memcpy(leaf[0] + JOIN_PARTS_OWNER, &none, 8); /* two nobody can tell apart: counted */
    memcpy(leaf[1] + JOIN_PARTS_OWNER, &none, 8);
    join_parts_order(800);
    assert(join_parts.ties == 1 && join_parts.turned == 1 && tparts_calls == 3);
    tparts_build(compound, entry, leaf, inner, loaded);
    memcpy(entry[2], &none, 8); /* a part without a shape: the whole stays as it is */
    memcpy(first, entry, sizeof(first));
    join_parts_order(800);
    assert(!join_parts.shapes && join_parts.unread == 1 && !memcmp(first, entry, sizeof(first)));
    tparts_build(compound, entry, leaf, inner, loaded);
    memcpy(first, entry, sizeof(first));
    compound[JOIN_PARTS_KIND + 1] = 7u; /* a compound whose parts never change */
    join_parts_order(800);
    assert(!join_parts.shapes && !memcmp(first, entry, sizeof(first)));
    compound[JOIN_PARTS_KIND + 1] = 8u;
    join_shape_hold_on = 0;
    join_parts_order(800);
    assert(!join_parts.shapes && !memcmp(first, entry, sizeof(first)) && tparts_calls == 3);
    join_shape_hold_on = held;
    join_parts_bounds = bounds;
    join_key = key;
    memcpy(body + 0x40, was, sizeof(was));
}
static void test_join_world(void) {
    /* The engine event and join tests must share the initialized slots even in a mixed build. */
    assert(join_flight_alloc == join_flight_alloc_native);
    assert(join_evqt_post == join_evqt_post_native);
    join_find_fn find = join_world_find;
    int (*ids)(join_tables *) = join_world_ids;
    unsigned classes = world_class_count;
    join_route_clear_fn route_clear = join_route_clear;
    join_route_push_fn route_push = join_route_push;
    join_route_clear = tj_route_clear;
    join_route_push = tj_route_push;
    tj_route_reset();
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    /* Version 4 needs a pathing manager on both sides (here one without batches or new Agents;
     * test_join_path_region has one with). */
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PATH_MANAGER), 8);
    int (*prime)(unsigned char *, char *, size_t) = join_path_prime;
    static __attribute__((aligned(16))) unsigned char tw_manager[0x240];
    static tp_node tw_pending;
    memset(tw_manager, 0, sizeof(tw_manager));
    tp_ring(&tw_pending);
    *(uintptr_t *)(tw_manager + JOIN_PATH_PENDING + 8) = (uintptr_t)&tw_pending;
    *(unsigned char **)(X4P(JOIN_PATH_MANAGER)) = tw_manager;
    join_path_prime = tp_prime_stub;
    tp_primes = 0;
    tw_actor_id = actor_ids[0];
    tw_snapshot_configured = snapshot_configured;
    tw_snapshot_saved = snapshot_actors[0].saved;
    tw_tables_save(0);
    world_classes[world_class_count++] =
            (world_class_cache){(uintptr_t)(X4P(0x4300)), 3}; /* destructible, positional */
    world_classes[world_class_count++] = (world_class_cache){(uintptr_t)(X4P(0x4400)), 2}; /* positional */
    world_classes[world_class_count++] = (world_class_cache){(uintptr_t)(X4P(0x4500)), 1}; /* destructible */
    world_classes[world_class_count++] = (world_class_cache){(uintptr_t)(X4P(0x4600)), 0x80000000u};
    world_classes[world_class_count++] =
            (world_class_cache){(uintptr_t)(X4P(0x4700)), 7}; /* destructible, positional, Object (a ship) */
    *(void **)(X4P(0x2a35000) + 0x30) = X4P(JOIN_POSE_GETTER_10);
    *(void **)(X4P(0x2a35100) + 0x30) = X4P(JOIN_POSE_GETTER_20);
    *(void **)(X4P(0x2a35200) + 0x30) = X4P(0x123450);
    { /* form 3: a linear acceleration's start transform; the admission takes it only within the save's rounding */
        unsigned char ctrl[0x60];
        void *vt = X4P(0x2a35300);
        uint32_t kind = 0, a[12], b[12];
        memset(ctrl, 0, sizeof(ctrl));
        memcpy(ctrl, &vt, 8);
        *(void **)(X4P(0x2a35300) + 0x30) =
                X4P(JOIN_POSE_GETTER_LINEARV); /* its base, a linear velocity (no acceleration) */
        assert(join_pose_form(ctrl, &kind) == 3 && kind == 0x2a35300u);
        *(void **)(X4P(0x2a35300) + 0x30) = X4P(JOIN_POSE_GETTER_LINEAR);
        assert(join_pose_form(ctrl, &kind) == 3 && kind == 0x2a35300u);
        for (unsigned i = 0; i < 12u; i++) {
            float x = i < 9u ? 0.5f : 30000.0f + (float)i, y = i < 9u ? x + 3e-7f : x;
            memcpy(&a[i], &x, 4);
            memcpy(&b[i], &y, 4);
        }
        assert(join_pose_near(a, b));
        {
            float moved = 30012.0f;
            memcpy(&a[9], &moved, 4);
            assert(!join_pose_near(a, b));
        }
        {
            float nan = NAN;
            memcpy(&a[9], &b[9], 4);
            memcpy(&a[0], &nan, 4);
            assert(!join_pose_near(a, b));
        }
    }
    join_world_find = tw_find;
    join_world_ids = tw_ids;
    join_key = tw_key;
    tw_build(&tw_session, 0);
    tw_build(&tw_joiner, 1);
    /* The session's first-call tables at T. */
    tw_find_world = &tw_session;
    tw_tables_reset(1);
    nav_probe_armed = 0; /* so its probe's due counts as the session's */
    assert(attention_all_first_call(0x2001) == 1 &&
           nav_first_call(nav_params_table, &nav_params_count, 0x2001) == 1);
    actor_ids[0] = tw_session.runtime[TW_SHIP];
    attention_initialized[0] = 1;
    /* The saver: every present object of the identity table, the full shield in the census's form at T = 30
     * (the ship's recharges until 48 s). */
    join_tables t;
    memset(&t, 0, sizeof(t));
    tw_find_world = &tw_session;
    join_world_map = &tw_session;
    tw_phase(0);
    assert(tw_ids(&t));
    assert(join_capture_world(&t, 30.0));
    assert(t.nhealth == 5 && t.npose == 2 && t.nshield == 4 && t.nnav == 1 && t.nattn == 7 && t.nkeys == 3 &&
           t.npath == 2 && !t.nregion);
    assert(t.health[0].portable == 0x2001 && t.health[0].flags == JOIN_HEALTH_SHIELD &&
           t.health[0].count == 1 && t.health[0].hull == tj_bits(3100.0) &&
           t.health[0].changed == tj_bits(26.416333333333) && t.health[0].maximum == tj_bits(1955.0));
    assert(t.health[1].portable == 0x2002 && t.health[1].changed == t.health[0].changed &&
           t.health[1].hull == tj_bits(500.0));
    assert(t.health[2].portable == 0x2003 && t.health[2].value == 0 &&
           t.health[2].changed == tj_bits(7.083) && t.health[2].count == 0);
    assert(t.health[3].portable == 0x2004 && t.health[3].flags == 0 && t.health[3].hull == tj_bits(1000.0));
    assert(t.health[4].portable == 0x2008 && t.health[4].flags == (JOIN_HEALTH_SHIELD | JOIN_HEALTH_FULL) &&
           t.health[4].value == tj_bits(200.0) && t.health[4].changed == 0);
    assert(t.pose[0].portable == 0x2004 && t.pose[0].kind == 0x2a35000 && t.pose[0].form == 1 &&
           t.pose[1].portable == 0x2005 && t.pose[1].form == 2);
    {
        float lane;
        memcpy(&lane, &t.pose[1].xyz[3], 4);
        assert(lane == 0.0174533f + 0.25f * (float)8);
    } /* vector 1 x: +0x30, the ninth float from +0x10 */
    /* SHIELD: the ship's and its weapon's group (rate 1.0), the cargo bay's, the full one's; NAV: the ship,
     * by role. */
    assert(t.shield[0].portable == 0x2001 && t.shield[0].delay == tj_bits(15.0) &&
           t.shield[0].rate == tj_f32(1.0f) && t.shield[0].factor == tj_f32(120.0f) &&
           t.shield[0].mods[0] == 0x3f800000u && !t.shield[0].flags && t.shield[1].portable == 0x2002 &&
           t.shield[3].portable == 0x2008);
    {
        const join_nav_rec *n = &t.nav[0];
        float f;
        assert(n->portable == 0x2001 && n->relation == 0 && n->refresh == tj_bits(26.98) &&
               n->params_due == tj_bits(9.075415789763133) && n->params_on == 1 &&
               n->probe_due == tj_bits(27.5) && n->probe_on == 1 && !n->flags);
        memcpy(&f, &n->bank[0].xyz[0], 4);
        assert(f == 100.0f);
        memcpy(&f, &n->bank[1].xyz[0], 4);
        assert(f == 200.0f); /* role 0 = bank 1 (read) */
        assert(n->bank[0].ref[0] == 0x2003 && !n->bank[1].ref[0] && n->bank[0].pending_count == 1 &&
               n->bank[0].pending_state == WORLD_NAV_NULL && n->bank[1].pending_count == 2 &&
               n->bank[1].pending_state == WORLD_NAV_SAVED && n->bank[1].pending_ref == 0x2003 &&
               n->bank[0].mode == 1 && n->bank[1].layer == 2);
    }
    { /* J1 j1-13 (saver_disagree): an off probe's due is per process, so it is not carried; an armed one is. */
        unsigned char *probe_on = tw_session.agent + 0x6e0 + JOIN_NAV_PROBE_ON;
        join_nav_rec off;
        *probe_on = 0;
        assert(join_nav_capture(tw_session.object[TW_SHIP], tw_session.nav, tw_session.runtime[TW_SHIP],
                                0x2001, &off, NULL) &&
               !off.probe_on && !off.probe_due);
        *probe_on = 1;
        /* Nor is an armed one's of a ship that was never guided: its load drew it, on each PC another one (a third
         * player's join was refused for it, 25 Dec). */
        nav_probe_armed = 1;
        assert(join_nav_capture(tw_session.object[TW_SHIP], tw_session.nav, tw_session.runtime[TW_SHIP],
                                0x2001, &off, NULL) &&
               off.probe_on && !off.probe_due);
        assert(nav_first_call(nav_probe_table, &nav_probe_count, 0x2001) == 1);
        assert(join_nav_capture(tw_session.object[TW_SHIP], tw_session.nav, tw_session.runtime[TW_SHIP],
                                0x2001, &off, NULL) &&
               off.probe_on && off.probe_due == tj_bits(27.5));
    }
    assert(t.attn[0].portable == 0x2001 && t.attn[0].level == 5 && t.attn[0].flags == JOIN_ATTN_DUE &&
           t.attn[0].due == tj_bits(28.1) && t.attn[2].portable == 0x2003 && t.attn[2].level == 3 &&
           !t.attn[2].flags);
    assert(t.keys[0].table == JOIN_KEYS_ATTENTION_ALL && t.keys[0].key == 0x2001 &&
           t.keys[1].table == JOIN_KEYS_NAV_PARAMS && t.keys[2].table == JOIN_KEYS_ATTENTION_ACTOR &&
           t.keys[2].actor == 1 && t.keys[2].key == 0x2001);
    /* Through the package: the records survive byte for byte and enter the portable digest. */
    t.version = JOIN_PACKAGE_VERSION;
    t.gate.tick = 633;
    memset(t.gate.digest, 'd', 64);
    join_buf b = {0};
    assert(join_package_build(&t, &b));
    join_tables r;
    const char *why;
    assert(join_package_parse(b.data, b.size, &r, &why) && r.nhealth == 5 && r.npose == 2 &&
           !memcmp(r.health, t.health, 5 * sizeof(*r.health)) &&
           !memcmp(r.pose, t.pose, 2 * sizeof(*r.pose)) && r.nnav == 1 &&
           !memcmp(r.nav, t.nav, sizeof(*r.nav)) && r.nattn == 7 && r.nkeys == 3 && r.nshield == 4);
    unsigned char portable[16];
    memcpy(portable, r.gate.portable, 16);
    r.health[2].changed ^= 1;
    assert(join_portable(&r, r.gate.portable) && memcmp(portable, r.gate.portable, 16));
    r.health[2].changed ^= 1;
    r.pose[0].xyz[0] ^= 1;
    assert(join_portable(&r, r.gate.portable) && memcmp(portable, r.gate.portable, 16));
    r.pose[0].xyz[0] ^= 1;
    r.nav[0].bank[1].mode ^= 1;
    assert(join_portable(&r, r.gate.portable) && memcmp(portable, r.gate.portable, 16));
    r.nav[0].bank[1].mode ^= 1;
    r.attn[1].level ^= 1;
    assert(join_portable(&r, r.gate.portable) && memcmp(portable, r.gate.portable, 16));
    r.attn[1].level ^= 1;
    memcpy(r.gate.portable, portable, 16);
    free(b.data);
    /* A group that is no ShieldRechargeSource's: the capture refuses naming the object; a navigation
     * controller whose Agent names another owner: the capture refuses naming it and the census check. */
    {
        join_tables bad;
        memset(&bad, 0, sizeof(bad));
        assert(tw_ids(&bad));
        *(void **)(tw_session.group[1] + JOIN_SHIELD_SOURCE) = X4P(0x1234);
        assert(!join_capture_world(&bad, 30.0) && !strcmp(join_fault, "shield,id=2003"));
        *(void **)(tw_session.group[1] + JOIN_SHIELD_SOURCE) = X4P(JOIN_SHIELD_SOURCE_VT);
        join_tables_free(&bad);
        memset(&bad, 0, sizeof(bad));
        assert(tw_ids(&bad));
        *(void **)(tw_session.agent + 0xef0) = tw_session.object[TW_CARGO];
        assert(!join_capture_world(&bad, 30.0) && !strcmp(join_fault, "nav,id=2001,why=nav_owner_invalid"));
        *(void **)(tw_session.agent + 0xef0) = tw_session.object[TW_SHIP];
        join_tables_free(&bad);
    }
    unsigned char session_timing[WORLD_NAV_TIMING_BYTES], session_motion[WORLD_NAV_MOTION_BYTES],
            timing[WORLD_NAV_TIMING_BYTES], motion[WORLD_NAV_MOTION_BYTES];
    tw_census_nav(&tw_session, 0, session_timing, session_motion);
    tw_census_nav(&tw_joiner, 1, timing, motion);
    assert(memcmp(timing, session_timing, sizeof(timing)) && memcmp(motion, session_motion, sizeof(motion)));
    /* The joiner (strict): everything placed, what differs written, then every object reads as the session's.
     * Its own tables empty, armed; the fixture configured with the ship as actor 1. */
    tw_tables_reset(1);
    snapshot_configured = 1;
    snapshot_actors[0].saved = 0x2001;
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(join_admit_world());
    assert(join_rx.health_applied == 5 && join_rx.health_hull_fixed == 0 &&
           join_rx.health_shield_fixed == 3 && !join_rx.health_missing && !join_rx.health_shape &&
           !join_rx.health_conflict && join_rx.pose_applied == 2 && join_rx.pose_fixed == 2 &&
           !join_rx.pose_missing && !join_rx.pose_shape);
    assert(join_rx.shield_applied == 4 && join_rx.shield_fixed == 1 && !join_rx.shield_mods &&
           !join_rx.shield_conflict && !join_rx.shield_shape);
    assert(join_rx.nav_applied == 1 && join_rx.nav_fixed == 1 && !join_rx.nav_missing && !join_rx.nav_shape &&
           !join_rx.nav_unmapped);
    assert(join_rx.nav_field[JOIN_NAVF_CURSOR] == 1 && join_rx.nav_field[JOIN_NAVF_REFRESH] == 0 &&
           join_rx.nav_field[JOIN_NAVF_PARAMS] == 1 && join_rx.nav_field[JOIN_NAVF_PROBE] == 1 &&
           join_rx.nav_field[JOIN_NAVF_VECTORS] == 1 && join_rx.nav_field[JOIN_NAVF_REFS] == 1 &&
           join_rx.nav_field[JOIN_NAVF_MODE] == 1 && join_rx.nav_field[JOIN_NAVF_ETA] == 0 &&
           join_rx.nav_field[JOIN_NAVF_LAYER] == 0 && join_rx.nav_field[JOIN_NAVF_PENDING] == 1);
    assert(join_rx.attn_applied == 7 && join_rx.attn_level_fixed == 2 && join_rx.attn_due_fixed == 1 &&
           !join_rx.attn_missing && !join_rx.attn_shape);
    assert(!join_attn_high && !join_attn_high_n); /* the fixes 2>5 and 2>3 lie below 7 */
    { /* every object of the package has its level in both view banks, also one whose own level was right */
        unsigned fixed = 0;
        for (unsigned i = 0; i < TW_OBJECTS; i++) {
            uint32_t live = 0, view[2] = {0, 0};
            memcpy(&live, tw_joiner.object[i] + JOIN_ATTENTION, 4);
            memcpy(&view[0], tw_joiner.object[i] + JOIN_ATTN_VIEW, 4);
            memcpy(&view[1], tw_joiner.object[i] + JOIN_ATTN_VIEW + JOIN_ATTN_VIEW_STRIDE, 4);
            if (view[0] || view[1]) {
                assert(view[0] == live && view[1] == live);
                ++fixed;
            }
        }
        assert(fixed > 2 && join_attn_view_levels == fixed);
    }
    { /* the join boundary's shape reset forgets the fixture holders and the region camera's aligned objects (every body) */
        const uint32_t before = join_shape_resets;
        rc_shape_keys[5] = 0x1234;
        shape_initialized[0][0].holder = (void *)1;
        join_shape_reset(700);
        assert(!rc_shape_keys[5] && !shape_initialized[0][0].holder && join_shape_resets == before + 1u);
        {
            static _Alignas(16) unsigned char scene[0x60], frame[0x10], system[0x640], body[3][0x80],
                    record[3][0x80], owner[3][0x10], holder[2][0x40], tls[0x400];
            static unsigned char *list[4];
            memset(scene, 0, sizeof(scene));
            memset(system, 0, sizeof(system));
            memset(body, 0, sizeof(body));
            memset(record, 0, sizeof(record));
            memset(owner, 0, sizeof(owner));
            memset(holder, 0, sizeof(holder));
            memset(tls, 0, sizeof(tls));
            unsigned char *p;
            uint64_t four = 4;
            p = system;
            memcpy(scene + 0x20, &p, 8);
            p = frame;
            memcpy(scene + 0x40, &p, 8);
            memcpy(system + 0x10, &four, 8);
            p = (unsigned char *)list;
            memcpy(system + 0x20, &p, 8);
            list[0] = body[0];
            list[1] = (unsigned char *)(uintptr_t)0x11;
            list[2] = body[1];
            list[3] = body[2]; /* slot 1: a free-list entry */
            for (unsigned k = 0; k < 3; k++) {
                p = record[k];
                memcpy(body[k] + 0x50, &p, 8);
                p = owner[k];
                memcpy(record[k], &p, 8);
            }
            p = holder[0];
            memcpy(record[0] + 0x20, &p, 8);
            p = holder[1];
            memcpy(record[1] + 0x20, &p, 8); /* body 2: no holder */
            void (*update)(unsigned char *, unsigned char) = join_shape_update;
            unsigned char *(*tlsf)(void) = join_shape_tls;
            join_shape_update = tshape_update;
            join_shape_tls = tshape_tls;
            tshape_tls_block = tls;
            tshape_calls = 0;
            tshape_time = 0;
            join_shape_scene_test[0] = scene;
            join_shape_scene_test[1] = join_shape_scene_test[2] = tshape_none;
            const uint64_t forced = join_shape_hold_forced, held = join_shape_hold_held;
            double before_time = 5.0, due;
            memcpy(tls + 0x300, &before_time, 8);
            { /* what the solver remembers of a touch: two touches in one bucket, three points, one pair; the cache the
               * next step writes stays as it is, and a word that names no cache touches nothing */
                static unsigned char block[0x200], *blocks[1], *other;
                static uint32_t touches[4], pairs[300];
                unsigned char *manager = system + JOIN_CONTACT_MANAGER, *cache = manager + JOIN_CONTACT_CACHE;
                const int hold = join_shape_hold_on;
                const uint32_t none = JOIN_CONTACT_NONE, short_list = 4, long_list = 300, later = 0x100;
                const uint16_t two = 2, one = 1;
                const float push[3] = {5.0f, -1.0f, 0.25f};
                memset(block, 0x11, sizeof(block));
                memset(touches, 0xff, sizeof(touches));
                memset(pairs, 0xff, sizeof(pairs));
                blocks[0] = block;
                touches[2] = 0;
                memcpy(block + JOIN_CONTACT_NEXT, &later, 4);
                memcpy(block + later + JOIN_CONTACT_NEXT, &none, 4);
                memcpy(block + JOIN_CONTACT_POINTS, &two, 2);
                memcpy(block + later + JOIN_CONTACT_POINTS, &one, 2);
                memcpy(block + JOIN_CONTACT_POINT + JOIN_CONTACT_PUSH, push, 12);
                memset(block + JOIN_CONTACT_POINT + JOIN_CONTACT_STRIDE + JOIN_CONTACT_PUSH, 0, 12);
                memcpy(block + later + JOIN_CONTACT_POINT + JOIN_CONTACT_PUSH, push, 12);
                pairs[299] = 0x40;
                other = (unsigned char *)blocks;
                memcpy(cache + JOIN_CONTACT_TOUCHES, &other, 8);
                other = (unsigned char *)touches;
                memcpy(cache + JOIN_CONTACT_TOUCHES + 8, &other, 8);
                memcpy(cache + JOIN_CONTACT_TOUCHES + 16, &short_list, 4);
                other = (unsigned char *)pairs;
                memcpy(cache + JOIN_CONTACT_PAIRS, &other, 8);
                memcpy(cache + JOIN_CONTACT_PAIRS + 8, &long_list, 4);
                static unsigned char before[0x200], sys[sizeof(system)];
                memcpy(before, block, sizeof(block));
                memcpy(sys, system, sizeof(system));
                join_shape_hold_on = 0;
                join_contacts_forget(800);
                assert(!memcmp(before, block, sizeof(block)) && pairs[299] == 0x40);
                join_shape_hold_on = 1;
                *(uint32_t *)(manager + JOIN_CONTACT_WRITE) = 2;
                join_contacts_forget(800);
                assert(join_contacts.odd == 1 && !join_contacts.scenes && !memcmp(before, block, sizeof(block)) &&
                       pairs[299] == 0x40);
                *(uint32_t *)(manager + JOIN_CONTACT_WRITE) = 0;
                join_contacts_forget(800);
                assert(join_contacts.scenes == 1 && join_contacts.touches == 2 && join_contacts.points == 3 &&
                       join_contacts.pushes == 2 && join_contacts.pairs == 1 && !join_contacts.odd);
                memset(before + JOIN_CONTACT_POINT + JOIN_CONTACT_PUSH, 0, 12);
                memset(before + later + JOIN_CONTACT_POINT + JOIN_CONTACT_PUSH, 0, 12);
                assert(!memcmp(before, block, sizeof(block)) && !memcmp(sys, system, sizeof(system)));
                assert(pairs[299] == none && touches[2] == 0);
                join_contacts_forget(800); /* again: the touches stand, nothing is left to forget */
                assert(join_contacts.touches == 2 && !join_contacts.pushes && !join_contacts.pairs);
                assert(!join_contacts.stuck && !join_contacts.ended && !join_contacts.odd); /* no two ships touch */
                { /* X4's records of ships that touch, three in its tree, one past its end time: each is as if its
                   * ships had moved and never ends until it is written anew; ships and tree stay */
                    static unsigned char node[3][JOIN_STUCK_BYTES], was[3][JOIN_STUCK_BYTES];
                    uint64_t (*key)(uint64_t, unsigned *) = join_key;
                    const double now = 100.0, end[3] = {104.0, 99.5, 130.0};
                    uint64_t count = 3;
                    join_key = tj_key_of;
                    memset(node, 0, sizeof(node));
                    for (unsigned k = 0; k < 3; k++) {
                        const uint64_t ship[2] = {0x8000u + k, 0x9000u + k};
                        const float place[3] = {10.0f, 20.0f, (float)k};
                        memcpy(node[k] + JOIN_STUCK_SHIP, &ship[0], 8);
                        memcpy(node[k] + JOIN_STUCK_OTHER, &ship[1], 8);
                        memcpy(node[k] + JOIN_STUCK_PLACE, place, 12);
                        memcpy(node[k] + JOIN_STUCK_END, &end[k], 8);
                    }
                    p = node[1];
                    memcpy(node[0] + JOIN_STUCK_LEFT, &p, 8);
                    p = node[2];
                    memcpy(node[0] + JOIN_STUCK_RIGHT, &p, 8);
                    p = node[0];
                    memcpy(system + JOIN_STUCK_RECORDS + 8, &p, 8);
                    memcpy(system + JOIN_STUCK_RECORDS + 0x28, &count, 8);
                    memcpy(system + JOIN_STUCK_NOW, &now, 8);
                    memcpy(was, node, sizeof(node));
                    memcpy(sys, system, sizeof(system));
                    join_contacts_show(801); /* names them, writes nothing */
                    assert(!memcmp(was, node, sizeof(node)) && !memcmp(sys, system, sizeof(system)));
                    join_contacts_forget(800);
                    assert(join_contacts.stuck == 3 && join_contacts.ended == 1 && !join_contacts.odd);
                    assert(!memcmp(sys, system, sizeof(system)));
                    for (unsigned k = 0; k < 3; k++) {
                        float place[3];
                        double until;
                        memcpy(place, node[k] + JOIN_STUCK_PLACE, 12);
                        memcpy(&until, node[k] + JOIN_STUCK_END, 8);
                        /* X4 writes a record anew when the ships moved by more than max(5, a tenth of a size): the
                         * square of our place must be a number, and more than any ship's */
                        const float off = place[0] * place[0] + place[1] * place[1] + place[2] * place[2];
                        assert(off > 1e30f && off < 3e38f && until > 1e200);
                        memcpy(node[k] + JOIN_STUCK_PLACE, was[k] + JOIN_STUCK_PLACE, 12);
                        memcpy(node[k] + JOIN_STUCK_END, was[k] + JOIN_STUCK_END, 8);
                    }
                    assert(!memcmp(was, node, sizeof(node)));
                    { /* how the bodies moved: three, one with a name, and that one was pushed; nothing is written */
                        const uint64_t ship = 0x8000u, nobody = 0;
                        const float turned = 0.5f;
                        static unsigned char kept[sizeof(record)];
                        memcpy(owner[2] + 8, &ship, 8);
                        memcpy(record[2] + JOIN_MOVED_NOW + 0x30, &turned, 4);
                        memcpy(kept, record, sizeof(record));
                        join_moved_rows(801);
                        assert(join_moved.bodies == 3 && join_moved.nameless == 2 && join_moved.pushed == 1 &&
                               join_moved.rows == 1 && !memcmp(kept, record, sizeof(record)));
                        memset(record[2] + JOIN_MOVED_NOW, 0, 2 * JOIN_MOVED_EACH);
                        join_moved_rows(801);
                        assert(join_moved.bodies == 3 && !join_moved.pushed && join_moved.rows == 1);
                        memcpy(owner[2] + 8, &nobody, 8);
                    }
                    { /* the bodies by name: told once, and again when the flags change or the body goes */
                        const uint64_t ship = 32768u, nobody = 0;
                        const unsigned char sensor = 1; /* Jolt's first flag, behind the motion type */
                        memset(&join_look, 0, sizeof(join_look));
                        join_look_at.first = 801;
                        memcpy(owner[2] + 8, &ship, 8);
                        join_look_body_rows(801);
                        assert(join_look.bodies == 1 && join_look_at.bodies);
                        join_look_body_rows(802);
                        assert(join_look.bodies == 1);
                        memcpy(body[2] + JOIN_LOOK_BODY_KIND + 5, &sensor, 1);
                        join_look_body_rows(803);
                        assert(join_look.bodies == 2);
                        memcpy(owner[2] + 8, &nobody, 8);
                        join_look_body_rows(804);
                        assert(join_look.bodies == 3);
                        join_look_body_rows(805);
                        assert(join_look.bodies == 3);
                        body[2][JOIN_LOOK_BODY_KIND + 5] = 0;
                        join_look_at.first = 0;
                    }
                    { /* the touches by name: the first one's two bodies, one shape of 17 parts for both; the second
                       * names no body of the scene; nothing is written, and nothing said without the hold */
                        static unsigned char shape[0x68], kids[17][JOIN_SHAPE_KIDS], moving[0x78], pilot[0x19510];
                        static unsigned char kept[sizeof(block)], bodies[sizeof(body)];
                        const uint32_t id[4] = {0x01000000u, 7, 0x00800002u, 9}; /* places 0 and 2 */
                        const uint64_t parts = 17, ship = 0x8000u, nobody = 0;
                        memcpy(kept, block, sizeof(block));
                        memcpy(block, id, 16);
                        shape[JOIN_PARTS_KIND] = JOIN_SHAPE_COMPOUND;
                        shape[JOIN_PARTS_KIND + 1] = 8u;
                        memcpy(shape + 0x50, &parts, 8);
                        p = kids[0];
                        memcpy(shape + 0x60, &p, 8);
                        p = shape;
                        memcpy(body[0] + 0x40, &p, 8);
                        memcpy(body[1] + 0x40, &p, 8);
                        p = moving;
                        memcpy(body[0] + 0x48, &p, 8);
                        memcpy(owner[0] + 8, &ship, 8);
                        memcpy(bodies, body, sizeof(body));
                        join_pairs_rows(801);
                        assert(join_pairs.touches == 2 && join_pairs.bodies == 2 && join_pairs.parts == 34 &&
                               !join_pairs.unread && !memcmp(bodies, body, sizeof(body)));
                        shape[0x18] = JOIN_SHAPE_COMPOUND + 1u; /* another kind of shape has no parts */
                        join_pairs_rows(801);
                        assert(join_pairs.bodies == 2 && !join_pairs.parts);
                        join_pilots_rows(800); /* no player's ship among them */
                        join_pilot_rows(800, 0x8000u, pilot);
                        /* a row of the controls: what can be read, up to our bound */
                        assert(join_stick_row(800, "player_times", pilot, 16) == 1 &&
                               !join_stick_row(800, "player_times", pilot, JOIN_STICK_BYTES + 1u) &&
                               !join_stick_row(800, "player_times", NULL, 16));
                        { /* a block of the solver: nothing, an address (which one says nothing), a last bit */
                            uint64_t one[8] = {0}, two[8] = {0};
                            assert(!join_pilot_block(one));
                            one[3] = 0x20000000010ull;
                            two[3] = 0x30000000020ull;
                            assert(join_pilot_block(one) && join_pilot_block(one) == join_pilot_block(two));
                            one[5] = 0x3ff0000000000001ull;
                            two[5] = 0x3ff0000000000000ull;
                            assert(join_pilot_block(one) != join_pilot_block(two));
                        }
                        { /* the avoidance of one player's ship: gone, and the time of its last touch */
                            const float steer[4] = {0.0f, 0.25f, 0.0f, -0.5f}, beside[2] = {7.0f, 8.0f};
                            const double touched = 95.0;
                            double last;
                            memcpy(pilot + JOIN_AVOIDANCE, steer, sizeof(steer));
                            memcpy(pilot + JOIN_AVOIDANCE - 4, &beside[0], 4);
                            memcpy(pilot + JOIN_AVOIDANCE + sizeof(steer), &beside[1], 4);
                            memcpy(pilot + JOIN_LAST_TOUCH, &touched, 8);
                            join_avoidance_ships = join_avoidance_steered = 0;
                            join_avoidance_one(800, 0x8000u, pilot);
                            join_avoidance_one(800, 0x8000u, pilot);
                            assert(join_avoidance_ships == 2 && join_avoidance_steered == 1);
                            for (unsigned k = 0; k < JOIN_AVOIDANCE_BYTES; k++) {
                                assert(!pilot[JOIN_AVOIDANCE + k]);
                            }
                            assert(!memcmp(pilot + JOIN_AVOIDANCE - 4, &beside[0], 4) &&
                                   !memcmp(pilot + JOIN_AVOIDANCE + sizeof(steer), &beside[1], 4));
                            memcpy(&last, pilot + JOIN_LAST_TOUCH, 8);
                            assert(last == -1.0);
                            join_avoidance_forget(800); /* no player's ship in this scene */
                            assert(!join_avoidance_ships && !join_avoidance_steered);
                        }
                        test_join_effects();
                        test_join_parts(body[0]);
                        join_steer_in_rows(801); /* none of them steers */
                        assert(!join_steer_in.ships && !join_steer_in.unread && !join_steer_in.over);
                        assert(!memcmp(bodies, body, sizeof(body)));
                        join_shape_hold_on = 0;
                        join_pairs_rows(801);
                        assert(!join_pairs.touches && !join_pairs.bodies);
                        join_shape_hold_on = 1;
                        memset(body[0] + 0x40, 0, 0x10);
                        memset(body[1] + 0x40, 0, 0x10);
                        memcpy(owner[0] + 8, &nobody, 8);
                        memcpy(block, kept, sizeof(block));
                    }
                    p = node[0]; /* a tree that leads back to its root: counted, and it ends */
                    memcpy(node[2] + JOIN_STUCK_LEFT, &p, 8);
                    join_contacts_forget(800);
                    assert(join_contacts.odd == 1);
                    count = 0; /* a root without records: not a list as we know it, nothing written */
                    memcpy(system + JOIN_STUCK_RECORDS + 0x28, &count, 8);
                    memcpy(node, was, sizeof(node));
                    join_contacts_forget(800);
                    assert(join_contacts.odd == 1 && !join_contacts.stuck && !memcmp(was, node, sizeof(node)));
                    memset(system + JOIN_STUCK_RECORDS, 0, 0x30);
                    join_key = key;
                }
                join_shape_hold_on = hold;
            }
            { /* the shots' names and the hits told: gone after T, only while the hits are held back at all */
                const int hold = join_shape_hold_on, armed = hitn_armed;
                static unsigned char shot[16];
                for (int on = 0; on < 2; on++) {
                    hitn_projectile *e = hitn_lookup(shot, 0xb0b0, 1, 800);
                    assert(e);
                    hit_stage_count[5] = 2;
                    hit_consumed_count = 1;
                    hitn_queue_count = 1;
                    join_shape_hold_on = 1;
                    hitn_armed = on;
                    join_hits_forget(800);
                    assert(on ? !hitn_lookup(shot, 0xb0b0, 0, 800) : hitn_lookup(shot, 0xb0b0, 0, 800) == e);
                    assert(hit_stage_count[5] == (on ? 0u : 2u) && hit_consumed_count == (on ? 0u : 1u) &&
                           hitn_queue_count == (on ? 0u : 1u));
                }
                assert(!hitn_forget());
                join_shape_hold_on = hold;
                hitn_armed = armed;
            }
            { /* the load's waiting mesh requests: one the thread holds, one still wanted, one of a ship taken down
               * again (goes), one without a name; a second set with a ship taken down */
                static unsigned char cache[0x400], node[7][0x28];
                static const uint64_t id[7] = {0x8003, 0x8001, 0x8005, 0x8006, 0x8007, 0x8001, 0x8006};
                uint64_t (*key)(uint64_t, unsigned *) = join_key;
                int (*erase)(unsigned char *, uint64_t) = join_mesh_erase;
                const int was_held = nmesh_held;
                const uint64_t was_id = nmesh_held_id;
                const int was_closed = nmesh_closed, was_joining = nmesh_joining, was_state = nmesh_tstate;
                const uint32_t asks = join_question_asks;
                join_nmesh_rec named[2];
                char why[48] = "";
                uint64_t count = 2;
                const uint64_t receipt = nmesh_receipt, builds = nmesh_receipt_builds;
                const int installed = nmesh_installed, mode = nmesh_mode; /* as an earlier test left them */
                uint64_t term[2];
                unsigned char *at;
                memset(cache, 0, sizeof(cache));
                memset(node, 0, sizeof(node));
                for (unsigned k = 0; k < 7; k++) {
                    memcpy(node[k] + JOIN_MESH_ID, &id[k], 8);
                }
#define TJ_MESH_LINK(where, n) (at = node[n], memcpy((where), &at, 8))
                TJ_MESH_LINK(cache + JOIN_MESH_WAITING + 8, 0); /* 8003: 8001 to its left, 8005 to its right */
                TJ_MESH_LINK(node[0] + 8, 1);
                TJ_MESH_LINK(node[0] + 0x10, 2);
                TJ_MESH_LINK(node[2] + 0x10, 3); /* 8006 */
                TJ_MESH_LINK(cache + JOIN_MESH_WAITING + 2u * JOIN_MESH_WAITING_EACH + 8, 4);
                TJ_MESH_LINK(cache + JOIN_MESH_WANTED + 8, 6); /* wanted: 8006, 8001 to its left */
                TJ_MESH_LINK(node[6] + 8, 5);
#undef TJ_MESH_LINK
                join_mesh_cache_test = cache;
                join_mesh_erase = tj_mesh_erase;
                join_key = tj_key_of;
                for (unsigned k = 0; k < 2; k++) { /* the session built 8005's and 8001's before T */
                    term[k] = nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, 0x108005u - 4u * k),
                                                  WORLD_KEY_SAVED),
                                        NMESH_K_GENERATE);
                }
                if (term[0] > term[1]) {
                    const uint64_t t = term[0];
                    term[0] = term[1];
                    term[1] = t;
                }
                nmesh_installed = 1;
                nmesh_mode = NMESH_SYNC;
                assert(nmesh_join_adopt(1, 2, term, 2, 810) && nmesh_nskip == 2);
                /* the thread holds none, but it may be about to take one: nothing goes. In the last two rows it stands
                 * before its take behind the shut gate, as in every late join measured: all three go. */
                static const int stands[5][3] = {{1, 0, NS_RUN},
                                                 {0, 0, NS_TAKE_WAIT},
                                                 {1, 1, NS_TAKE_WAIT},
                                                 {1, 0, NS_TAKE_WAIT},
                                                 {1, 0, NS_PARKED}};
                nmesh_held = 0;
                nmesh_held_id = 0x8003; /* the last build's, long done */
                for (unsigned k = 0; k < 5; k++) {
                    nmesh_closed = stands[k][0];
                    nmesh_joining = stands[k][1];
                    nmesh_tstate = stands[k][2];
                    tj_mesh_erased = 0;
                    join_mesh_requests_forget(800);
                    assert(tj_mesh_erased == (k < 3 ? 0u : 3u) && join_mesh.odd == (k < 3 ? 3u : 0u) &&
                           join_mesh.waiting == 5 && join_mesh.unwanted == 3 && !join_mesh.held);
                }
                assert(tj_mesh_id[0] + tj_mesh_id[1] + tj_mesh_id[2] == 0x8003u + 0x8005u + 0x8007u);
                tj_mesh_erased = 0;
                nmesh_tstate = NS_BUILD_WAIT;
                nmesh_held = 1;
                nmesh_held_id = 0x8003;
                join_mesh_requests_forget(800);
                assert(tj_mesh_erased == 2 && tj_mesh_set[0] == cache + JOIN_MESH_WAITING &&
                       tj_mesh_id[0] == 0x8005 && tj_mesh_id[1] == 0x8007 &&
                       tj_mesh_set[1] == cache + JOIN_MESH_WAITING + 2u * JOIN_MESH_WAITING_EACH);
                assert(join_mesh.waiting == 5 && join_mesh.unwanted == 3 && join_mesh.erased == 2 &&
                       join_mesh.held == 1 && !join_mesh.odd);
                /* the saver names the builds of the meshes X4 holds: 8005's here, not 8001's, whose mesh is gone; 8003's
                 * was never counted. A map that leads back to itself: all of them, as before. */
                at = node[0];
                memset(node[0], 0, sizeof(node[0]));
                memset(node[2], 0, sizeof(node[2]));
                memcpy(node[0] + JOIN_MESH_ID, &id[0], 8);
                memcpy(node[2] + JOIN_MESH_ID, &id[2], 8);
                memcpy(cache + NMESH_MAP + 8, &at, 8);
                at = node[2];
                memcpy(node[0] + 0x10, &at, 8);
                const uint64_t of8005 =
                        nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, 0x108005u), WORLD_KEY_SAVED),
                                  NMESH_K_GENERATE);
                assert(join_mesh_held_terms(term, 2, named) == 1 && named[0].v == of8005);
                assert(!join_mesh_held_terms(term, 0, named));
                memcpy(node[2] + 8, &at, 8);
                assert(join_mesh_held_terms(term, 2, named) == 2 && named[0].v == term[0] &&
                       named[1].v == term[1]);
                memset(cache + NMESH_MAP, 0, 0x30);
                assert(!join_mesh_held_terms(term, 2, named)); /* no mesh at all: none */
                /* the saver waits for a player's missile launchers */
                assert(!join_launchers_shooting());
                pfire_missiles[2].shooting = 1;
                assert(join_launchers_shooting() == 3);
                pfire_missiles[2].shooting = 0;
                assert(!join_launchers_shooting());
                /* and while a player is dead, has no ship or is on the way into a suit */
                {
                    const unsigned dead = pdeath_dead;
                    const pdeath_slot was = pdeath_slots[3];
                    pdeath_dead = 0;
                    assert(!join_player_dead(~0u));
                    pdeath_dead = 2u;
                    assert(join_player_dead(~0u) == 2);
                    pdeath_dead = 0;
                    pdeath_slots[3].lost = 1;
                    assert(join_player_dead(~0u) == 4);
                    pdeath_slots[3] = was;
                    pdeath_slots[3].suit_tick = 77;
                    assert(join_player_dead(~0u) == 4);
                    pdeath_slots[3] = was;
                    pdeath_dead = dead;
                }
                /* a walk that no package carries: player 1 getting up, players 2..8 on foot or aboard */
                {
                    const int armed = pfoot_armed, slots_armed = pfslot_armed, walking = pfslots[3].walking;
                    const unsigned state = pfoot_state;
                    __typeof__(pslots[2].aboard) aboard = pslots[2].aboard;
                    pfoot_armed = pfslot_armed = 1;
                    pfslots[3].walking = 0;
                    pslots[2].aboard = 0;
                    pfoot_state = PFOOT_WALKING;
                    assert(!join_player_on_foot(~0u));
                    pfoot_state = PFOOT_LEAVING;
                    assert(join_player_on_foot(~0u) == 1);
                    pfoot_state = PFOOT_DOCKED;
                    pfslots[3].walking = 1;
                    assert(join_player_on_foot(~0u) == 3);
                    pfslot_armed = 0;
                    assert(!join_player_on_foot(~0u));
                    pslots[2].aboard = (__typeof__(aboard))1;
                    assert(join_player_on_foot(~0u) == 2);
                    /* player 2 left like that: the friend is sent away at once, not asked to wait */
                    {
                        const unsigned dropped = pilot_dropped, count = pilot_slot_count;
                        const unsigned absent = pilot_absent, dead = pdeath_dead;
                        const uint64_t from = pilot_drop_from[1], tick = 100u + pilot_delay;
                        int gone = 0;
                        pilot_dropped = pilot_absent = pdeath_dead = 0;
                        pilot_slot_count = 3;
                        assert(!join_player_on_foot(~2u) && join_player_away(tick, why, sizeof(why), &gone) &&
                               !gone && !strcmp(why, "on_foot:2"));
                        pilot_dropped = 2u;
                        pilot_drop_from[1] = 50;
                        assert(join_player_away(tick, why, sizeof(why), &gone) && gone &&
                               !strcmp(why, "gone_on_foot:2"));
                        pilot_dropped = dropped;
                        pilot_drop_from[1] = from;
                        pilot_slot_count = count;
                        pilot_absent = absent;
                        pdeath_dead = dead;
                        why[0] = 0;
                    }
                    pslots[2].aboard = aboard;
                    pfslots[3].walking = walking;
                    pfslot_armed = slots_armed;
                    pfoot_armed = armed;
                    pfoot_state = state;
                }
                /* the saver declines while a request (or a rebuild) of the session's own waits, but not for ever */
                assert(!join_mesh_pending(why, sizeof(why)) && !why[0]);
                for (unsigned k = 0; k < 5; k++) {
                    memcpy(cache + nmesh_count_offsets[k], &count, 8);
                    for (join_question_asks = 0; join_question_asks <= JOIN_MESH_ASKS; join_question_asks++) {
                        assert(join_mesh_pending(why, sizeof(why)) && !strcmp(why, "nav_meshes:2"));
                    }
                    assert(!join_mesh_pending(why, sizeof(why)));
                    memset(cache + nmesh_count_offsets[k], 0, 8);
                    join_question_asks = 1;
                    assert(!join_mesh_pending(why, sizeof(why)));
                }
                join_question_asks = asks;
                nmesh_closed = was_closed;
                nmesh_joining = was_joining;
                nmesh_tstate = was_state;
                nmesh_join_forget();
                nmesh_installed = installed;
                nmesh_mode = mode;
                nmesh_receipt = receipt;
                nmesh_receipt_builds = builds;
                nmesh_held = was_held;
                nmesh_held_id = was_id;
                join_mesh_cache_test = NULL;
                join_mesh_erase = erase;
                join_key = key;
                test_mesh_ask();
            }
            { /* the asteroids X4 keeps: emptied once, in step T-1, and the saver waits for one that came later */
                static unsigned char pool[0x40];
                void (*empty)(void) = join_pool_empty;
                const uint64_t mask = join_cap.mask;
                const int hold = join_shape_hold_on, split = join_question_split_test, joiner = join_shape_joiner;
                const int based = join_rx.based;
                const uint64_t at = join_shape_at, jt = join_rx.t.gate.tick, done = join_pool_step_done;
                const uint32_t asks = join_question_asks;
                uint64_t count = 3;
                char why[48] = "";
                assert(join_pool_rocks() <= 0 && !join_pool_pending(why, sizeof(why))); /* no pool we know */
                join_pool_test = pool;
                join_pool_empty = tj_pool_empty;
                join_shape_hold_on = 1;
                join_question_split_test = 0;
                join_question_asks = 1;
                join_shape_joiner = 0;
                join_shape_at = 700;
                join_pool_step(699);
                assert(!tj_pool_calls); /* nothing kept: X4 is not called */
                memcpy(pool + JOIN_POOL_COUNT, &count, 8);
                assert(join_pool_rocks() == 3);
                join_shape_at = 0;
                join_pool_step(799); /* no join */
                join_shape_at = 800;
                join_pool_step(798);
                join_pool_step(800);
                join_shape_joiner = 1; /* a joiner's own T, then a later player's join in its game */
                join_rx.based = 1;
                join_rx.t.gate.tick = 799;
                join_pool_step(799);
                assert(!tj_pool_calls);
                join_rx.t.gate.tick = 500;
                join_pool_step(799);
                assert(tj_pool_calls == 1 && !join_pool_rocks());
                assert(!join_pool_pending(why, sizeof(why)) && !why[0]);
                count = 2; /* two came later: declined, but not for ever, on the questions' counter */
                memcpy(pool + JOIN_POOL_COUNT, &count, 8);
                join_pool_step(799); /* X4 may update its world twice in a step: not again */
                assert(tj_pool_calls == 1);
                for (join_question_asks = 0; join_question_asks <= JOIN_POOL_ASKS; join_question_asks++) {
                    assert(join_pool_pending(why, sizeof(why)) && !strcmp(why, "field_rocks:2"));
                }
                assert(!join_pool_pending(why, sizeof(why)));
                join_question_asks = 1;
                join_question_split_test = 1; /* sector loading, two savers: each has its own fields */
                join_cap.mask = 3;
                assert(!join_pool_pending(why, sizeof(why)));
                join_cap.mask = 1;
                assert(join_pool_pending(why, sizeof(why)));
                join_shape_hold_on = 0; /* without the rule for T nothing was emptied: no reason to wait */
                assert(!join_pool_pending(why, sizeof(why)));
                join_shape_hold_on = hold;
                join_question_split_test = split;
                join_question_asks = asks;
                join_shape_joiner = joiner;
                join_shape_at = at;
                join_rx.based = based;
                join_rx.t.gate.tick = jt;
                join_pool_step_done = done;
                join_cap.mask = (unsigned)mask;
                join_pool_empty = empty;
                join_pool_test = NULL;
            }
            join_shape_hold(800, 40.0, 0); /* a session client: the due times alone */
            assert(!tshape_calls && join_shape_hold_forced == forced && join_shape_hold_held == held + 2u);
            memcpy(&due, holder[0] + 0x28, 8);
            assert(due == 40.0 + 1.5 * gate_tick_dt());
            memcpy(&due, holder[1] + 0x28, 8);
            assert(due == 40.0 + 1.5 * gate_tick_dt());
            join_shape_hold(900, 50.0, 1); /* a joiner: each compound at T's time, then held */
            assert(tshape_calls == 2 && tshape_time == 50.0 && tshape_last == record[1] &&
                   join_shape_hold_forced == forced + 2u && join_shape_hold_held == held + 4u);
            memcpy(&due, holder[1] + 0x28, 8);
            assert(due == 50.0 + 1.5 * gate_tick_dt());
            memcpy(&due, tls + 0x300, 8);
            assert(due == 5.0); /* the thread's time back */
            /* the session's boundaries: after T-1 forgotten, after T held, after T+1 the reset; off: neither
             */
            {
                const uint64_t at = join_shape_at;
                const int joiner = join_shape_joiner, on = join_shape_hold_on;
                const uint64_t calls = join_shape_hold_calls;
                const LONG64 mark = InterlockedCompareExchange64(&tp_rebuild_tick, 0, 0);
                const uint32_t resets = join_shape_resets;
                join_shape_joiner = 0;
                join_shape_at = 1000;
                join_shape_hold_on = 0;
                rc_shape_keys[5] = 0x1234;
                join_boundary(999);
                join_boundary(1000);
                assert(rc_shape_keys[5] && join_shape_hold_calls == calls);
                join_shape_at = 1000;
                join_shape_hold_on = 1;
                join_boundary(998);
                assert(rc_shape_keys[5]);
                join_boundary(999);
                assert(!rc_shape_keys[5] && join_shape_hold_calls == calls && join_shape_resets == resets);
                rc_shape_keys[5] = 0x1234;
                join_boundary(1000);
                assert(rc_shape_keys[5] && join_shape_hold_calls == calls + 1u);
                assert(tshape_calls == 4); /* the session forces every part after T, as the joiner did */
                join_boundary(1001);
                assert(!rc_shape_keys[5] && join_shape_resets == resets + 1u && !join_shape_at);
                /* a joiner of T=500 that plays: a later join's T=1000 holds as on every session client (t2:
                 * it skipped both and parted at T+1); its own T+1 is no session client's step */
                {
                    const int based = join_rx.based;
                    const uint64_t jt = join_rx.t.gate.tick;
                    const uint64_t calls2 = join_shape_hold_calls;
                    join_shape_joiner = 1;
                    join_rx.based = 1;
                    join_rx.t.gate.tick = 500;
                    join_shape_at = 1000;
                    rc_shape_keys[5] = 0x1234;
                    join_boundary(999);
                    assert(!rc_shape_keys[5] && join_shape_hold_calls == calls2);
                    join_boundary(1000);
                    assert(join_shape_hold_calls == calls2 + 1u);
                    join_boundary(1001);
                    assert(join_shape_resets == resets + 2u && !join_shape_at);
                    join_shape_at = 501;
                    rc_shape_keys[5] = 0x1234;
                    join_boundary(500);
                    assert(rc_shape_keys[5] && join_shape_hold_calls == calls2 + 1u);
                    join_shape_at = 0;
                    join_rx.based = based;
                    join_rx.t.gate.tick = jt;
                }
                join_shape_at = at;
                join_shape_joiner = joiner;
                join_shape_hold_on = on;
                InterlockedExchange64(&tp_rebuild_tick, mark);
            }
            {
                char status[8192];
                join_shape_hold_on = 1;
                assert(join_status(status, sizeof(status)) && strstr(status, " shape_hold=1:"));
                join_shape_hold_on = 0;
            }
            join_shape_update = update;
            join_shape_tls = tlsf;
            memset(join_shape_scene_test, 0, sizeof(join_shape_scene_test));
        }
        /* ... and asks for the traffic restart in the next step: active traffic objects get X4's own rebuild
         * byte, others not */
        (void)0;
        assert(tp_rebuild_tick == 701);
        static unsigned char net[0x380], on[0x300], off[0x300], second[0x300];
        unsigned char *list[2] = {off, second};
        memset(net, 0, sizeof(net));
        memset(on, 0, sizeof(on));
        memset(off, 0, sizeof(off));
        memset(second, 0, sizeof(second));
        *(unsigned char **)(net + 0x40) = on;
        *(uint64_t *)(net + 0x368) = 0;
        *(uint64_t *)(net + 0x370) = 2;
        *(unsigned char ***)(net + 0x48) = list;
        on[0x1d0] = 1;
        second[0x1d0] = 1;
        const LONG64 was = tp_rebuilt, nets = tp_rebuild_networks;
        tp_rebuild_mark(net, NULL);
        assert(on[0x28c] == 1 && second[0x28c] == 1 && !off[0x28c] && tp_rebuilt == was + 2 &&
               tp_rebuild_networks == nets + 1);
        /* ... and every one's camera step starts over (the 0.2 s phase), switched on or not */
        {
            double t[3];
            memcpy(&t[0], on + TP_CAMERA_STEP, 8);
            memcpy(&t[1], off + TP_CAMERA_STEP, 8);
            memcpy(&t[2], second + TP_CAMERA_STEP, 8);
            assert(t[0] == -1.0 && t[1] == -1.0 && t[2] == -1.0);
        }
        /* The session's objects on, carried: every update notes its network's zone, count and the objects on;
         * the saver's notes are its 'traffic' state; a joiner's restart also marks what the session had on,
         * by place in the list where the counts agree (switched), counts an object on here only (extra) and a
         * count that differs (mismatch). */
        {
            static unsigned char zone[0x20];
            char text[256];
            const unsigned wait_ms = tp_switch_wait_ms;
            tp_zone_key_test = test_tp_zone_key;
            tp_switch_on_native = test_tp_switch_on;
            test_tp_switch_ons = 0;
            test_tp_switch_fails = 2;
            tp_switch_wait_ms = 1000;
            memset(tp_active_notes, 0, sizeof(tp_active_notes));
            tp_active_nnotes = 0;
            tp_active_nrx = 0;
            assert(tp_active_state(text, sizeof(text)) && !strcmp(text, "v1|-"));
            tp_active_note_network(net, zone);
            tp_active_note_network(net, zone); /* one note per network, the last update's */
            assert(tp_active_nnotes == 1 && tp_active_state(text, sizeof(text)) &&
                   !strcmp(text, "v1|abc:3:5"));
            assert(!tp_active_restore("v2|abc:3:5") && !tp_active_restore("v1|abc:3") &&
                   !tp_active_restore("v1|0:3:5") && !tp_active_restore("v1|abc:41:5") &&
                   !tp_active_restore(NULL) && tp_active_restore("v1|-") && !tp_active_nrx);
            on[0x28c] = off[0x28c] = second[0x28c] = 0;
            assert(tp_active_restore("v1|ab:1:1;abc:3:6") &&
                   tp_active_nrx == 2); /* the session: objects 1 and 2 on, 0 off */
            const LONG64 sw = tp_active_switched, ex = tp_active_extra, mm = tp_active_mismatch,
                         bu = tp_active_built, ub = tp_active_unbuilt;
            tp_rebuild_mark(
                    net,
                    zone); /* the object off here and on there: switched on by X4's switch-on, then marked */
            assert(on[0x28c] == 1 && off[0x28c] == 1 && second[0x28c] == 1 && tp_active_switched == sw + 1 &&
                   tp_active_extra == ex + 1 && tp_active_mismatch == mm);
            /* two failed builds first (caches not there yet): retried until on */
            assert(test_tp_switch_ons == 3 && off[0x1d0] == 1 && tp_active_built == bu + 1 &&
                   tp_active_unbuilt == ub);
            /* a build that keeps failing: off at the time cap (unbuilt); objects on here are never switched
             * on again */
            off[0x1d0] = 0;
            off[0x28c] = 0;
            test_tp_switch_fails = -1;
            tp_switch_wait_ms = 30;
            tp_rebuild_mark(net, zone);
            assert(test_tp_switch_ons > 4 && !off[0x1d0] && tp_active_unbuilt == ub + 1 &&
                   tp_active_built == bu + 1);
            test_tp_switch_fails = 0;
            tp_switch_wait_ms = wait_ms;
            const unsigned ons = test_tp_switch_ons;
            on[0x28c] = off[0x28c] = second[0x28c] = 0;
            assert(tp_active_restore("v1|abc:2:3"));
            tp_rebuild_mark(net, zone); /* another count: only its own on objects */
            assert(on[0x28c] == 1 && !off[0x28c] && second[0x28c] == 1 && tp_active_mismatch == mm + 1 &&
                   tp_active_switched == sw + 2 && test_tp_switch_ons == ons);
            {
                char status[512];
                const int mode = tp_mode;
                tp_mode = TP_VIEW;
                tp_status(status, sizeof(status));
                tp_mode = mode;
                assert(strstr(status, ",active:1/1/"));
            }
            tp_zone_key_test = NULL;
            tp_switch_on_native = NULL;
            tp_watch_network = NULL;
            tp_watch_nobjects = 0;
            tp_watch_nevents = 0;
            mt_join_watch = NULL;
            tp_active_nrx = 0;
            memset(tp_active_notes, 0, sizeof(tp_active_notes));
            tp_active_nnotes = 0;
        }
        /* The join's quiet traffic: from T-6 to T+2 every client keeps traffic off. The window: late calls
         * start at the next tick, a covered one is kept; inside it tq_check switches a network with an object
         * on off with X4's switch-off and reports it not ready (no pass, no camera test); outside it the
         * native check answers as before. */
        {
            const uint64_t qf = mt_quiet_from, qt = mt_quiet_to, issued = stats.issued;
            const LONG64 rebuild = tp_rebuild_tick;
            mt_quiet_from = mt_quiet_to = 0;
            tp_rebuild_tick = 0;
            assert(!mt_quiet_at(0, 100) && !mt_quiet_at(99, 100) && !mt_quiet(150));
            assert(mt_quiet_at(200, 100) && mt_quiet_from == 194 && mt_quiet_to == 202 && mt_quiet(194) &&
                   mt_quiet(202) && !mt_quiet(193) && !mt_quiet(203));
            assert(mt_quiet_at(200, 197) && mt_quiet_from == 194 &&
                   mt_quiet_to == 202); /* covered already: kept */
            mt_quiet_from = mt_quiet_to = 0;
            assert(mt_quiet_at(200, 197) && mt_quiet_from == 198 && mt_quiet_to == 202); /* late */
            mt_quiet_from = mt_quiet_to = 0;
            assert(mt_quiet_at(2400, 2400) && mt_quiet_from == 2401 && mt_quiet_to == 2402); /* a joiner's */
            test_tp_offs = 0;
            tp_network_off_native = test_tp_network_off;
            tq_check_native = test_tp_ready;
            test_tp_readies = 0;
            on[0x1d0] = 1;
            off[0x1d0] = 0;
            second[0x1d0] = 0;
            const LONG64 qc = tp_quiet_checks, qo = tp_quiet_offs;
            stats.issued = 2401;
            assert(tq_check(net, NULL) == 0 && test_tp_offs == 1 && !test_tp_readies &&
                   tp_quiet_offs == qo + 1);
            on[0x1d0] = 0;
            stats.issued = 2402;
            assert(tq_check(net, NULL) == 0 && test_tp_offs == 1 && !test_tp_readies &&
                   tp_quiet_checks == qc + 2);
            second[0x1d0] = 1;
            assert(tq_check(net, NULL) == 0 && test_tp_offs == 2); /* any object on, not only the first */
            second[0x1d0] = 0;
            stats.issued = 2403;
            assert(tq_check(net, NULL) == 1 && test_tp_readies == 1 && test_tp_offs == 2); /* after it */
            {
                char status[1024];
                const int mode = tp_mode;
                tp_mode = TP_VIEW;
                tp_status(status, sizeof(status));
                tp_mode = mode;
                assert(strstr(status, ",quiet:2401-2402/"));
            }
            tp_network_off_native = NULL;
            tq_check_native = NULL;
            mt_quiet_from = qf;
            mt_quiet_to = qt;
            stats.issued = issued;
            tp_rebuild_tick = rebuild;
        }
        tp_rebuild_tick = 0;
    }
    { /* a fix across 7 is counted and listed (status attn_high=), one below is not; the list keeps the first JOIN_ATTN_HIGH_IDS */
        char text[JOIN_ATTN_HIGH_IDS * 40 + 8], status[8192];
        join_attn_high_text(text, sizeof(text));
        assert(!strcmp(text, "-"));
        join_attn_note(0x6f1e7ull, 6, 7);
        join_attn_note(0x2003ull, 2, 3);
        join_attn_note(0x6f226ull, 8, 7);
        join_attn_high_text(text, sizeof(text));
        assert(join_attn_high == 2 && !strcmp(text, "000000000006f1e7:6>7,000000000006f226:8>7"));
        assert(join_status(status, sizeof(status)) &&
               strstr(status, " attn_high=2:000000000006f1e7:6>7,000000000006f226:8>7 "));
        for (unsigned i = 0; i < JOIN_ATTN_HIGH_IDS + 3; i++) {
            join_attn_note(0x100ull + i, 7, 5);
        }
        assert(join_attn_high == JOIN_ATTN_HIGH_IDS + 5 && join_attn_high_n == JOIN_ATTN_HIGH_IDS);
        join_attn_high = 0;
        join_attn_high_n = 0;
    }
    assert(join_rx.keys_applied[JOIN_KEYS_ATTENTION_ALL] == 1 &&
           join_rx.keys_applied[JOIN_KEYS_NAV_PARAMS] == 1 &&
           join_rx.keys_applied[JOIN_KEYS_ATTENTION_ACTOR] == 1 && !join_rx.keys_known &&
           !join_rx.keys_unarmed && !join_rx.keys_actor && !join_rx.created_extra);
    assert(!join_rx.path_members && !join_rx.path_missing && !join_rx.path_shape &&
           join_rx.path_primed == 1 && tp_primes == 1 && !join_rx.region_applied);
    assert(attention_all_first_call(0x2001) == 0 &&
           nav_first_call(nav_params_table, &nav_params_count, 0x2001) == 0 && attention_initialized[0] &&
           !nav_initialized[0] && nav_probe_count == 0);
    assert(join_rx.nrows == 4 &&
           strstr(join_rx.rows[0], "shield side=joiner id=0000000000002001 why=fixed") &&
           strstr(join_rx.rows[1],
                  "nav side=joiner id=0000000000002001 fixed=cursor,params,probe,vectors,refs,mode,pending relation=0") &&
           strstr(join_rx.rows[2], "attn side=joiner id=0000000000002001 level=2/5") &&
           strstr(join_rx.rows[3], "attn side=joiner id=0000000000002003 level=2/3"));
    {
        char text[256];
        join_nav_fields_text(text, sizeof(text));
        assert(!strcmp(text, "1:0:1:1:1:1:1:0:0:1"));
    }
    for (unsigned i = 0; i < TW_OBJECTS; i++) {
        char a[192], c[192];
        assert(shield_state(tw_session.object[i], a) && shield_state(tw_joiner.object[i], c));
        if (i != TW_FULL) {
            assert(!strcmp(a, c)); /* the full one: the session's raw state, the joiner's its census form */
        }
        assert(!memcmp(tw_session.object[i] + JOIN_HULL, tw_joiner.object[i] + JOIN_HULL, 8));
        assert(!memcmp(tw_session.object[i] + JOIN_ATTENTION, tw_joiner.object[i] + JOIN_ATTENTION, 4));
    }
    assert(!memcmp(tw_session.object[TW_SHIP] + JOIN_ATTENTION_DUE,
                   tw_joiner.object[TW_SHIP] + JOIN_ATTENTION_DUE, 8));
    /* The census reads the joiner's ship as the session's: the cursor's relation, both banks by role, the
     * references and pending entries by portable ID, the dues; the joiner's selectors untouched, its cursor
     * now its read bank, the w lanes its own. */
    tw_census_nav(&tw_joiner, 1, timing, motion);
    assert(!memcmp(timing, session_timing, sizeof(timing)) &&
           !memcmp(motion, session_motion, sizeof(motion)));
    {
        uint32_t cursor;
        float w;
        memcpy(&cursor, tw_joiner.nav + JOIN_NAV_CURSOR, 4);
        memcpy(&w, tw_joiner.agent + 0xad0 + 12, 4);
        assert(cursor == 0 && w == -1.0f && *(uint32_t *)(X4P(0x38f4ee4)) == 0 &&
               *(uint64_t *)(tw_joiner.agent + 0xed0 + 16) == tw_joiner.runtime[TW_CARGO] &&
               *(uint64_t *)(tw_joiner.agent + 0xad0 + 0xb0) == tw_joiner.runtime[TW_CARGO]);
    }
    {
        double v, c;
        memcpy(&v, tw_joiner.group[2] + JOIN_SHIELD_VALUE, 8);
        memcpy(&c, tw_joiner.group[2] + JOIN_SHIELD_CHANGED, 8);
        assert(v == 200.0 && c == 0.0);
    }
    for (unsigned k = 1; k < 3; k++) {
        unsigned off = k == 1 ? 0x10 : 0x20;
        for (unsigned v = 0; v < 4; v++) {
            assert(!memcmp(tw_session.controller[k] + off + 16 * v, tw_joiner.controller[k] + off + 16 * v,
                           12));
        }
        float w, want = (k == 1 ? -0.9999999f : 0.0174531f) + 0.25f * (float)((off - 0x10) / 4 + 3);
        memcpy(&w, tw_joiner.controller[k] + off + 12, 4);
        assert(w == want); /* w lanes untouched */
    }
    /* Again: nothing differs, nothing written; the keys are known now. */
    assert(join_admit_world() && join_rx.health_shield_fixed == 3 && join_rx.pose_fixed == 2 &&
           join_rx.nav_fixed == 1 && join_rx.attn_level_fixed == 2 && join_rx.shield_fixed == 1 &&
           join_rx.keys_known == 3);
    { /* a probe nobody asked yet: the joiner keeps the due its own load drew */
        const double own = 7.5;
        double due = 0;
        r.nav[0].probe_due = 0;
        memcpy(tw_joiner.agent + 0x6e0 + JOIN_NAV_PROBE_DUE, &own, 8);
        assert(r.nav[0].probe_on == 1 && join_admit_world() && join_rx.nav_fixed == 1);
        memcpy(&due, tw_joiner.agent + 0x6e0 + JOIN_NAV_PROBE_DUE, 8);
        assert(due == own);
        r.nav[0].probe_due = tj_bits(27.5);
    }
    /* Report mode: a missing object, another group shape, another controller getter; the ship's controller
     * without its Agent's owner (nav shape), the cargo bay's level and the actor key on an unconfigured
     * fixture, a table not armed. */
    tw_build(&tw_joiner, 1);
    *(uint64_t *)(tw_joiner.object[TW_CARGO] + 8) = 0x9999; /* gone: the lookup finds another object */
    tw_group(tw_joiner.group[2], 100.0, 1.0, 250.0, 1.0, 10.0f, 1.0f, 1);
    tw_controller(tw_joiner.controller[2], 0x2a35000, 0.0174531f);
    *(void **)(tw_joiner.agent + 0xef0) = NULL;
    tw_tables_reset(0);
    snapshot_configured = 0;
    tw_admit(&tw_joiner, &r, JOIN_REPORT);
    assert(join_admit_world());
    assert(join_rx.health_missing == 1 && join_rx.health_shape == 1 && join_rx.pose_shape == 1 &&
           join_rx.health_applied == 3 && join_rx.pose_applied == 1 && !join_rx.health_conflict);
    assert(join_rx.shield_missing == 1 && join_rx.nav_shape == 1 && !join_rx.nav_applied &&
           join_rx.attn_missing == 1 && join_rx.attn_applied == 6 && join_rx.keys_unarmed == 2 &&
           join_rx.keys_actor == 1);
    assert(join_rx.nrows >= 3 &&
           strstr(join_rx.rows[0], "health side=session id=0000000000002003 why=missing runtime=5003") &&
           strstr(join_rx.rows[1],
                  "health side=joiner id=0000000000002008 why=shape group=1/1 max=406f400000000000/4069000000000000") &&
           strstr(join_rx.rows[2],
                  "pose side=joiner id=0000000000002005 why=shape classes=2 kind=2a35000/2a35100 form=1/2"));
    {
        int nav_row = 0, keys_row = 0;
        for (unsigned i = 0; i < join_rx.nrows; i++) {
            nav_row |=
                    strstr(join_rx.rows[i],
                           "nav side=joiner id=0000000000002001 why=shape check=nav_owner_invalid") != NULL;
            keys_row |= strstr(join_rx.rows[i],
                               "keys side=session table=4 actor=1 key=0000000000002001 why=actor") != NULL;
        }
        assert(nav_row && keys_row);
    }
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:health_missing"));
    tw_build(&tw_joiner, 1);
    tw_controller(tw_joiner.controller[2], 0x2a35000, 0.0174531f);
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:pose_shape"));
    /* Strict, v3 only: a navigation shape, a table not armed, a created identity of the joiner's own. */
    tw_build(&tw_joiner, 1);
    *(void **)(tw_joiner.agent + 0xef0) = NULL;
    tw_tables_reset(1);
    snapshot_configured = 1;
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:nav_shape"));
    tw_build(&tw_joiner, 1);
    tw_tables_reset(0);
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:keys_unarmed"));
    tw_build(&tw_joiner, 1);
    tw_joiner.created = 1;
    tw_tables_reset(1);
    tw_admit(&tw_joiner, &r, JOIN_REPORT);
    join_unmapped_note(TW_CREATED_RUNTIME);
    assert(join_admit_world());
    assert(join_rx.created_extra == 1 && join_rx.created_extra_loaded == 1 &&
           join_unmapped_has(TW_CREATED_RUNTIME) && !join_unmapped_has(0x6002));
    {
        int row = 0;
        for (unsigned i = 0; i < join_rx.nrows; i++) {
            row |= strstr(join_rx.rows[i],
                          "created side=joiner id=8000000000000077 runtime=6001 vtable=0 loaded=1") != NULL;
        }
        assert(row);
    }
    {
        int row = 0;
        for (unsigned i = 0; i < join_rx.nrows; i++) {
            row |= strstr(join_rx.rows[i], "created_root runtime=6001 id=8000000000000077 ") != NULL &&
                   strstr(join_rx.rows[i], " n=1 groups=1 ") != NULL;
        }
        assert(row);
    }
    /* The extra identities by root (run d5): R (0x601) with C1 under it and C2 under C1, R2 (0x700), both on
     * the session's A (0x500). */
    {
        static _Alignas(16) unsigned char a[0x80], r1[0x80], c1[0x80], c2[0x80], r2[0x80];
        unsigned saved = join_rx.nrows;
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        join_key = tconn_key;
        unsigned char *objs[5] = {a, r1, c1, c2, r2}, *parents[5] = {NULL, a, r1, c1, a};
        const uint64_t ids[5] = {0x500, 0x601, 0x602, 0x603, 0x700};
        for (int i = 0; i < 5; i++) {
            memset(objs[i], 0, 0x80);
            memcpy(objs[i] + 8, &ids[i], 8);
            memcpy(objs[i] + JOIN_PARENT, &parents[i], 8);
        }
        void *bay = X4P(0x2ad9ca0u), *npc = X4P(0x2b38a48u);
        memcpy(a, &bay, 8);
        join_extra_rec x[4] = {{0x601, 0x8000000000000601ull, 0, r1, NULL, (uintptr_t)bay},
                               {0x602, 0x8000000000000602ull, 0, c1, NULL, (uintptr_t)npc},
                               {0x603, 0x8000000000000603ull, 0, c2, NULL, (uintptr_t)npc},
                               {0x700, 0x8000000000000700ull, 0, r2, NULL, (uintptr_t)bay}};
        join_rx.nrows = 0;
        join_extra_rows(x, 4);
        assert(join_rx.nrows == 3 && strstr(join_rx.rows[0], "created_classes n=4 2ad9ca0:2 2b38a48:2"));
        assert(strstr(
                join_rx.rows[1],
                "created_root runtime=601 id=8000000000000601 vtable=2ad9ca0 macro=- n=3 groups=2 attach=0000000000100500 "
                "attach_runtime=500 attach_vtable=2ad9ca0 attach_macro=-"));
        assert(strstr(join_rx.rows[2], "created_root runtime=700 id=8000000000000700 ") &&
               strstr(join_rx.rows[2], " n=1 groups=2 "));
        join_key = key;
        join_rx.nrows = saved;
    }
    tw_build(&tw_joiner, 1);
    tw_joiner.created = 1;
    tw_tables_reset(1);
    tw_admit(&tw_joiner, &r, JOIN_STRICT);
    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:created_extra") &&
           !join_rx.created_extra_loaded);
    tw_joiner.created = 0;
    /* The session's weapon reads a group of its own (the same shape, another changed time); the joiner's
     * reads its ship's: the second write wins and the ship's check after all writes names the conflict. */
    {
        join_tables two;
        memset(&two, 0, sizeof(two));
        tw_build(&tw_session, 0);
        tw_group(tw_session.group[3], 1150.0, 20.0, 1955.0, 15.0, 1.0f, 120.0f, 1);
        *(unsigned char **)(tw_session.object[TW_WEAPON] + JOIN_SHIELD_GROUP) = tw_session.group[3];
        tw_find_world = &tw_session;
        join_world_map = &tw_session;
        tw_phase(0);
        assert(tw_ids(&two) && join_capture_world(&two, 30.0));
        two.version = JOIN_PACKAGE_VERSION;
        tw_build(&tw_joiner, 1);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &two, JOIN_REPORT);
        assert(join_admit_world() && join_rx.health_conflict == 1 &&
               strstr(join_rx.rows[0], "health side=joiner id=0000000000002001 why=conflict") &&
               !join_rx.shield_conflict);
        tw_admit(&tw_joiner, &two, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:health_conflict"));
        memset(&join_rx, 0, sizeof(join_rx));
        join_tables_free(&two);
    }
    /* Version 5 (j1-15, report 1.9): the ship's linear flight control model. The session's: a leg under way
     * (its last step at 28.05, five frames before T+1; started at 27.8), a spline of two Bezier segments and
     * three parameter pairs, the spline flag set. The joiner's as its load left it: new (last step -1, the
     * new-leg flag 1, an empty spline). The admission writes the spline into buffers of the engine's
     * allocator, then the state; the joiner's model then reads as the session's. */
    {
        static __attribute__((aligned(16))) unsigned char model[2][0x3a0], segs[2 * JOIN_FLIGHT_SEGMENT];
        static uint64_t pairs[4];
        void *(*alloc)(size_t) = join_flight_alloc;
        join_flight_alloc = tj_flight_alloc;
#define TJ_FLIGHT_WORLDS(session_kind, joiner_kind)                                           \
    do {                                                                                      \
        tw_build(&tw_session, 0);                                                             \
        tw_build(&tw_joiner, 1);                                                              \
        for (unsigned side = 0; side < 2; side++) {                                           \
            tw_world *w = side ? &tw_joiner : &tw_session;                                    \
            unsigned char *m = model[side];                                                   \
            memset(m, 0, sizeof(model[side]));                                                \
            *(void **)m = X4P((side ? (joiner_kind) : (session_kind)));                       \
            *(void **)(m + JOIN_FLIGHT_OWNER) = w->agent;                                     \
            *(void **)(m + JOIN_FLIGHT_SPLINE) = X4P(JOIN_FLIGHT_SPLINE_VT);                  \
            *(unsigned char **)(w->agent + JOIN_AGENT_MODEL) = m;                             \
            double last = side ? -1.0 : 28.05, start = side ? -1.0 : 27.8;                    \
            float progress = side ? 0.0f : 0.375f;                                            \
            memcpy(m + 0x88, &last, 8);                                                       \
            memcpy(m + 0x80, &start, 8);                                                      \
            memcpy(m + 0x90, &progress, 4);                                                   \
            m[0x94] = side ? 1 : 0;                                                           \
            m[0x130] = side ? 0 : 1;                                                          \
            {                                                                                 \
                float accel = 251.0f, limit = side ? 2500.0f : 2706.0f;                       \
                memcpy(w->agent + 0x340, &accel, 4);                                          \
                memcpy(w->agent + 0x364, &limit, 4);                                          \
            }                                                                                 \
            for (unsigned i = 0; i < 16; i++) {                                               \
                float f = side ? 0.0f : 100.5f + (float)i;                                    \
                memcpy(m + 0x20 + 4 * i, &f, 4);                                              \
            }                                                                                 \
        }                                                                                     \
        for (unsigned k = 0; k < 2; k++) {                                                    \
            unsigned char *g = segs + k * JOIN_FLIGHT_SEGMENT;                                \
            memset(g, 0x11 * (k + 1), JOIN_FLIGHT_SEGMENT);                                   \
            *(void **)(g + JOIN_FLIGHT_BEZIER_AT) = X4P(JOIN_FLIGHT_BEZIER_VT);               \
        }                                                                                     \
        for (unsigned k = 0; k < 4; k++)                                                      \
            pairs[k] = 0x3f80000000000000ULL + k;                                             \
        uintptr_t sv[3] = {(uintptr_t)segs, (uintptr_t)segs + 2 * JOIN_FLIGHT_SEGMENT,        \
                           (uintptr_t)segs + 2 * JOIN_FLIGHT_SEGMENT};                        \
        uintptr_t pv[3] = {(uintptr_t)pairs, (uintptr_t)(pairs + 3), (uintptr_t)(pairs + 4)}; \
        memcpy(model[0] + JOIN_FLIGHT_SEGMENTS_AT, sv, 24);                                   \
        memcpy(model[0] + JOIN_FLIGHT_PAIRS_AT, pv, 24);                                      \
        tj_flight_allocs = 0;                                                                 \
        tj_flight_fail = 0;                                                                   \
    } while (0)
#define TJ_FLIGHT_CAPTURE(tables)                                         \
    do {                                                                  \
        memset(&(tables), 0, sizeof(tables));                             \
        tw_find_world = &tw_session;                                      \
        join_world_map = &tw_session;                                     \
        tw_phase(0);                                                      \
        assert(tw_ids(&(tables)) && join_capture_world(&(tables), 30.0)); \
        (tables).version = JOIN_PACKAGE_VERSION;                          \
    } while (0)
        join_tables f;
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        TJ_FLIGHT_CAPTURE(f);
        assert(f.nflight == 1 && f.nspline == 3 && f.flight[0].portable == 0x2001 &&
               f.flight[0].kind == JOIN_FLIGHT_LINEAR && !f.flight[0].flags && f.flight[0].segments == 2 &&
               f.flight[0].pairs == 3 && join_flight_shape(f.flight, 1, f.spline, 3));
        {
            double last;
            memcpy(&last, f.flight[0].state + 0x40 + (0x88 - 0x68), 8);
            assert(last == 28.05);
        } /* the step clock rides the record */
        assert(!f.spline[0].part && f.spline[1].index == 1 && f.spline[2].part == 1 && !f.spline[2].index &&
               !f.spline[0].data[JOIN_FLIGHT_BEZIER_AT] && f.spline[0].data[0] == 0x11 &&
               f.spline[1].data[0] == 0x22 && !memcmp(f.spline[2].data, pairs, 24));
        {
            join_buf b = {0};
            join_tables r5;
            const char *why;
            assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r5, &why) &&
                   r5.nflight == 1 && r5.nspline == 3 && !memcmp(r5.flight, f.flight, sizeof(*f.flight)) &&
                   !memcmp(r5.spline, f.spline, 3 * sizeof(*f.spline)));
            join_tables_free(&r5);
            free(b.data);
        }
        /* Version 6: the ship's Agent rides along (the session's speed limit 2706, the joiner's 2500, both
         * accelerating at 251). */
        assert(f.nagent == 1 && f.agent[0].portable == 0x2001 && f.agent[0].value[0] == tj_f32(251.0f) &&
               f.agent[0].value[7] == tj_f32(2706.0f) && join_agent_shape(f.flight, 1, f.agent, 1));
        /* the session's X4 made its Agent with an empty hold, the joiner's with a full one */
        assert(!f.agent[0].made[0] && !f.agent[0].made[1] && !f.agent[0].made[5]);
        f.agent[0].made[1] = tj_f32(114.25f);
        f.agent[0].made[5] = tj_f32(91.5f);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(join_admit_world());
        assert(join_rx.flight_applied == 1 && join_rx.flight_fixed == 1 && join_rx.flight_spline == 1 &&
               tj_flight_allocs == 2 && !join_rx.flight_missing && !join_rx.flight_kind &&
               !join_rx.flight_other && !join_rx.flight_shape && !join_rx.flight_alloc &&
               !join_rx.flight_word);
        {
            float limit, made[2];
            memcpy(&limit, tw_joiner.agent + 0x364, 4);
            memcpy(&made[0], tw_joiner.agent + 0x4e4, 4);
            memcpy(&made[1], tw_joiner.agent + 0x514, 4);
            assert(made[0] == 114.25f && made[1] == 91.5f && join_rx.agent_field[34] == 1 &&
                   join_rx.agent_field[38] == 1 && !join_rx.agent_field[33]);
            assert(limit == 2706.0f && join_rx.agent_applied == 1 && join_rx.agent_fixed == 1 &&
                   !join_rx.agent_state && !join_rx.agent_missing && !join_rx.agent_shape &&
                   join_rx.agent_field[7] == 1 && !join_rx.agent_field[0]);
            char fields[512];
            join_agent_fields_text(fields, sizeof(fields));
            assert(!strcmp(fields, "a364:1,a4e4:1,a514:1"));
            int row = 0;
            for (unsigned i = 0; i < join_rx.nrows; i++) {
                row |= strstr(join_rx.rows[i],
                              "agent side=joiner id=0000000000002001 why=values fields=a364,a4e4,a514 first=a364:45292000/451c4000") !=
                       NULL;
            }
            assert(row);
        }
        {
            unsigned char a[JOIN_FLIGHT_STATE], c[JOIN_FLIGHT_STATE];
            uintptr_t v[3], u[3];
            assert(join_flight_state_read(model[0], a) && join_flight_state_read(model[1], c) &&
                   !memcmp(a, c, sizeof(a)) && model[1][0x94] == 0);
            /* J1 j1-18: the padding after the leg length and after the spline flags is per process: carried
             * as 0. */
            {
                unsigned char k0[5] = {model[0][0xac], model[0][0xad], model[0][0xae], model[0][0xaf],
                                       model[0][0x133]};
                memset(model[0] + 0xac, 0xff, 4);
                model[0][0x133] = 0xe8;
                assert(join_flight_state_read(model[0], a) && !memcmp(a, c, sizeof(a)));
                memcpy(model[0] + 0xac, k0, 4);
                model[0][0x133] = k0[4];
            }
            /* The sign of a zero that is the fourth number of a row is nobody's either; another number there is told. */
            for (unsigned at = 0x2c; at < 0x60; at += 0x10) {
                const float none = 0.0f, minus = -0.0f, one = 1.0f;
                unsigned char was[4], plain[JOIN_FLIGHT_STATE];
                memcpy(was, model[0] + at, 4);
                memcpy(model[0] + at, &none, 4);
                assert(join_flight_state_read(model[0], plain));
                memcpy(model[0] + at, &minus, 4);
                assert(join_flight_state_read(model[0], a) && !memcmp(a, plain, sizeof(a)));
                memcpy(model[0] + at, &one, 4);
                assert(join_flight_state_read(model[0], a) && memcmp(a, plain, sizeof(a)));
                memcpy(model[0] + at, was, 4);
            }
            assert(join_flight_state_read(model[0], a));
            memcpy(v, model[1] + JOIN_FLIGHT_SEGMENTS_AT, 24);
            assert(v[0] == (uintptr_t)tj_flight_pool[0] && v[1] == v[0] + 2 * JOIN_FLIGHT_SEGMENT &&
                   v[2] == v[1] && !memcmp((void *)v[0], segs, 2 * JOIN_FLIGHT_SEGMENT));
            memcpy(u, model[1] + JOIN_FLIGHT_PAIRS_AT, 24);
            assert(u[0] == (uintptr_t)tj_flight_pool[1] && u[1] == u[0] + 24 && u[2] == u[1] &&
                   !memcmp((void *)u[0], pairs, 24));
        }
        /* Again: the joiner's own buffers have the room, nothing allocated, nothing differs. */
        tw_admit(&tw_joiner, &f, JOIN_REPORT);
        assert(join_admit_world() && join_rx.flight_applied == 1 && !join_rx.flight_fixed &&
               !join_rx.flight_spline && tj_flight_allocs == 2 && join_rx.agent_applied == 1 &&
               !join_rx.agent_fixed);
        /* A player's ship on the autopilot: X4's PlayerController holds the Agent, its model takes the whole
         * state too. */
        {
            unsigned char a[JOIN_FLIGHT_STATE], c[JOIN_FLIGHT_STATE];
            const double load = -1.0;
            memcpy(model[1] + 0x88, &load, 8);
            model[1][0x94] = 1;
            *(void **)tw_joiner.nav = X4P(PSLOT_VTABLE);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.flight_applied == 1 && join_rx.flight_fixed == 1 &&
                   !join_rx.flight_shape && !join_rx.flight_kind);
            assert(join_flight_state_read(model[0], a) && join_flight_state_read(model[1], c) &&
                   !memcmp(a, c, sizeof(a)));
            *(void **)tw_joiner.nav = X4P(JOIN_NAV_VTABLE);
            /* once more as the ship before: nothing differs, and the counters below are of this admission */
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.flight_applied == 1 && !join_rx.flight_fixed);
        }
        /* The step of T+1 (JOIN_STATUS t1=): the admission listed the model it wrote; the joiner's step then
         * restarted the leg after a SetState (+0x6d) with another target, the probe counts each; a later tick
         * probes nothing and disarms. */
        {
            const double now = 28.216333333333;
            char status[8192];
            join_t1_arm(633);
            assert(join_t1.armed && join_t1.listed == 1);
            memcpy(model[1] + 0x88, &now, 8);
            memcpy(model[1] + 0x80, &now, 8);
            model[1][0x6d] = 1;
            model[1][0x20] ^= 1;
            join_t1_probe(633, now);
            assert(join_t1.armed && !join_t1.probed); /* T itself: not yet */
            join_t1_probe(634, now);
            assert(!join_t1.armed && join_t1.probed == 1 && join_t1.stepped == 1 && join_t1.newleg == 1 &&
                   join_t1.pending == 1 && join_t1.retarget == 1 && !join_t1.missing);
            assert(join_status(status, sizeof(status)) && strstr(status, " t1=1:1:1:1:1:1:0") &&
                   strstr(status, " flight=1:0:0:0:0:0:0:0:0 agent=1:0:0:0:0 agent_fields=-"));
            join_t1_probe(634, now);
            assert(join_t1.probed == 1); /* once */
            model[1][0x20] ^= 1;
            model[1][0x6d] = 0;
            /* A saver: its capture listed the session's model; a full update along the leg (stepped only). */
            join_tables g;
            TJ_FLIGHT_CAPTURE(g);
            join_t1_arm(633);
            assert(join_t1.listed == 1);
            memcpy(model[0] + 0x88, &now, 8);
            join_t1_probe(634, now);
            assert(join_t1.probed == 1 && join_t1.stepped == 1 && !join_t1.newleg && !join_t1.pending &&
                   !join_t1.retarget && !join_t1.missing);
            /* Armed, then the tick passed: nothing probed. And an object gone: missing. */
            join_tables_free(&g);
            TJ_FLIGHT_CAPTURE(g);
            join_t1_arm(633);
            join_t1_probe(636, now);
            assert(!join_t1.armed && !join_t1.probed);
            join_tables_free(&g);
            TJ_FLIGHT_CAPTURE(g);
            join_t1_arm(633);
            *(unsigned char **)(tw_session.agent + JOIN_AGENT_MODEL) = NULL;
            join_t1_probe(634, now);
            assert(join_t1.missing == 1 && !join_t1.probed);
            *(unsigned char **)(tw_session.agent + JOIN_AGENT_MODEL) = model[0];
            join_tables_free(&g);
            join_t1_reset();
            tw_find_world = &tw_joiner;
            join_world_map = &tw_joiner;
            tw_phase(1);
        }
        /* Report, then strict: another kind on the joiner; a smaller buffer of the joiner's own; the
         * allocator failing. */
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, 0x2c4e9c8);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_REPORT);
        assert(join_admit_world() && join_rx.flight_kind == 1 && !join_rx.flight_applied);
        {
            int row = 0;
            for (unsigned i = 0; i < join_rx.nrows; i++) {
                row |= strstr(join_rx.rows[i],
                              "flight side=joiner id=0000000000002001 why=kind kind=2c4f610/2c4e9c8") != NULL;
            }
            assert(row);
        }
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:flight_kind"));
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        {
            static unsigned char own[JOIN_FLIGHT_SEGMENT];
            uintptr_t sv[3] = {(uintptr_t)own, (uintptr_t)own, (uintptr_t)own + JOIN_FLIGHT_SEGMENT};
            memcpy(model[1] + JOIN_FLIGHT_SEGMENTS_AT, sv, 24);
        }
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && join_rx.flight_shape == 1 &&
               !strcmp(join_rx.detail, "world:flight_shape") && !tj_flight_allocs);
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        tj_flight_fail = 1;
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && join_rx.flight_alloc == 1 &&
               !strcmp(join_rx.detail, "world:flight_alloc"));
        {
            double last;
            memcpy(&last, model[1] + 0x88, 8);
            assert(last == -1.0);
        } /* nothing of the record written */
        join_tables_free(&f);
        join_t1_reset();
        /* A highway model: its words, the ship it follows as each PC knows it. */
        enum {
            KIND = X4_RVA_HIGHWAY_FLIGHT_CONTROL_MODEL_VTABLE,
            FIRST = X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET,
            LEADER = X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_LEADER,
            UNWRITTEN = X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_UNWRITTEN,
            PAST = X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET + X4_HIGHWAY_FLIGHT_CONTROL_MODEL_WORDS
        };
        TJ_FLIGHT_WORLDS(KIND, KIND);
        memcpy(model[0] + LEADER, &tw_session.runtime[TW_SHIP], 8);
        model[0][PAST - 1] = 5;
        model[0][PAST] = 6;
        model[0][UNWRITTEN] = 7; /* what lay in the memory: not carried */
        TJ_FLIGHT_CAPTURE(f);
        model[0][UNWRITTEN] = 0;
        assert(f.nflight == 1 && !f.flight[0].flags && f.flight[0].kind == KIND && !f.nspline && !f.nsteer &&
               !f.nsplm && join_flight_shape(f.flight, 1, NULL, 0) &&
               !memcmp(f.flight[0].state + LEADER - FIRST, &f.flight[0].portable, 8));
        f.flight[0].state[PAST - FIRST] = 1;
        assert(!join_flight_shape(f.flight, 1, NULL, 0));
        f.flight[0].state[PAST - FIRST] = 0;
        f.flight[0].flags = JOIN_FLIGHT_WORD;
        assert(!join_flight_shape(f.flight, 1, NULL, 0));
        f.flight[0].flags = 0;
        for (unsigned round = 0; round < 2; round++) { /* the second time nothing differs */
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world() && join_rx.flight_applied == 1 && join_rx.flight_fixed == !round &&
                   !join_rx.flight_other && !memcmp(model[1] + FIRST, model[0] + FIRST, LEADER - FIRST) &&
                   !memcmp(model[1] + LEADER, &tw_joiner.runtime[TW_SHIP], 8) &&
                   !memcmp(model[1] + LEADER + 8, model[0] + LEADER + 8, PAST - LEADER - 8) &&
                   !model[1][PAST]);
        }
        { /* the joiner has no such ship: nothing written, a stop when strict */
            const uint64_t none = 0x7fff;
            memcpy(f.flight[0].state + LEADER - FIRST, &none, 8);
            model[1][PAST - 1] = 9;
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && join_rx.flight_missing == 1 && model[1][PAST - 1] == 9 &&
                   !strcmp(join_rx.detail, "world:flight_missing"));
        }
        join_tables_free(&f);
        /* What a record cannot carry: the ship it follows has no portable ID (kind only; a
         * steering model is STEER's from version 9, a spline model SPLM's from version 12, below), a segment
         * that is no BezierSpline (no spline records), a word at +0x60 (the rest written, the word the
         * joiner's own). */
        TJ_FLIGHT_WORLDS(KIND, KIND);
        {
            const uint64_t unknown = 4660;
            memcpy(model[0] + LEADER, &unknown, 8);
        }
        TJ_FLIGHT_CAPTURE(f);
        assert(f.nflight == 1 && f.flight[0].flags == JOIN_FLIGHT_OTHER && f.flight[0].kind == KIND &&
               !f.nspline && !f.nsteer && !f.nsplm);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && join_rx.flight_other == 1 &&
               !strcmp(join_rx.detail, "world:flight_other"));
        join_tables_free(&f);
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        *(void **)(segs + JOIN_FLIGHT_SEGMENT + JOIN_FLIGHT_BEZIER_AT) = X4P(0x2a84ca8);
        TJ_FLIGHT_CAPTURE(f);
        assert(f.nflight == 1 && f.flight[0].flags == JOIN_FLIGHT_UNCARRIED && !f.flight[0].segments &&
               !f.flight[0].pairs && !f.nspline);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_REPORT);
        assert(join_admit_world() && join_rx.flight_other == 1 && !join_rx.flight_applied);
        join_tables_free(&f);
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        *(uint64_t *)(model[0] + JOIN_FLIGHT_WORD_AT) = 0x1234;
        *(uint64_t *)(model[1] + JOIN_FLIGHT_WORD_AT) = 7;
        TJ_FLIGHT_CAPTURE(f);
        assert(f.flight[0].flags == JOIN_FLIGHT_WORD && f.nspline == 3);
        /* J1 j1-20: a version 6 package counts it as word, not other; from version 7 ROUTE carries the word
         * as a portable ID, and 0x1234 names no object of the session's: route unmapped, the word stays the
         * joiner's (a mapped word: the ROUTE test below). */
        f.version = 6;
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &f, JOIN_REPORT);
        assert(join_admit_world() && join_rx.flight_applied == 1 && join_rx.flight_word == 1 &&
               !join_rx.flight_other && !join_rx.route_applied &&
               *(uint64_t *)(model[1] + JOIN_FLIGHT_WORD_AT) == 7 && model[1][0x130] == 1);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:flight_word"));
        f.version = JOIN_PACKAGE_VERSION;
        assert(f.nroute == 1 && f.route[0].flags == (JOIN_ROUTE_LINEAR | 1u) && !f.route[0].ref[0]);
        tw_admit(&tw_joiner, &f, JOIN_REPORT);
        assert(join_admit_world() && join_rx.flight_applied == 1 && !join_rx.flight_word &&
               join_rx.route_unmapped == 1 && *(uint64_t *)(model[1] + JOIN_FLIGHT_WORD_AT) == 7);
        tw_admit(&tw_joiner, &f, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:route_unmapped"));
        join_tables_free(&f);
        /* A ship that waits for a transition: with the flag comes how many updates it has waited, or each PC would go on
         * from its own old number and X4 give the wait up in another step. */
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        {
            const uint32_t session = 2, joiner = 11;
            uint32_t waited;
            char fields[512];
            tw_session.agent[0xf7a] = 1;
            memcpy(tw_session.agent + JOIN_AGENT_WAITED, &session, 4);
            memcpy(tw_joiner.agent + JOIN_AGENT_WAITED, &joiner, 4);
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nagent == 1 && f.agent[0].flag[9] == 1 && f.agent[0].waited == 2 &&
                   join_agent_shape(f.flight, 1, f.agent, 1));
            f.version = 6; /* neither is written */
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world());
            memcpy(&waited, tw_joiner.agent + JOIN_AGENT_WAITED, 4);
            assert(waited == 11 && !tw_joiner.agent[0xf7a] && join_rx.agent_state == 1);
            f.version = JOIN_PACKAGE_VERSION;
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world());
            memcpy(&waited, tw_joiner.agent + JOIN_AGENT_WAITED, 4);
            assert(waited == 2 && tw_joiner.agent[0xf7a] == 1 && !join_rx.agent_state && join_rx.agent_fixed == 1);
            join_agent_fields_text(fields, sizeof(fields));
            assert(strstr(fields, "bf7a:1") && strstr(fields, "af6c:1"));
            join_tables_free(&f);
            /* a wait that has only begun goes over the rest of this PC's last one, with which X4 would give it up at once */
            memset(tw_session.agent + JOIN_AGENT_WAITED, 0, 4);
            memcpy(tw_joiner.agent + JOIN_AGENT_WAITED, &joiner, 4);
            tw_joiner.agent[0xf7a] = 0;
            TJ_FLIGHT_CAPTURE(f);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world());
            memcpy(&waited, tw_joiner.agent + JOIN_AGENT_WAITED, 4);
            assert(!waited && tw_joiner.agent[0xf7a] == 1);
            join_tables_free(&f);
            memcpy(tw_session.agent + JOIN_AGENT_WAITED, &session, 4);
            tw_session.agent[0xf7a] = 0; /* what is left of a wait that is over says nothing */
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nagent == 1 && !f.agent[0].flag[9] && !f.agent[0].waited);
            join_tables_free(&f);
            for (unsigned i = 0; i < 2; i++) {
                unsigned char *agent = i ? tw_joiner.agent : tw_session.agent;
                agent[0xf7a] = 0;
                memset(agent + JOIN_AGENT_WAITED, 0, 4);
            }
        }
        /* Version 6, what AGENT only counts: the session's Agent leads a group of two and has no re-target
         * pending, the joiner's leads none, has the re-target flag set and a waypoint not applied yet (no
         * FlightPoint: ROUTE's read-back of it fails, the rebuild clears it). Report counts them per field,
         * strict refuses (members); from version 7 the flags are written and the vectors are ROUTE's. */
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
        {
            static uintptr_t members[2];
            static __attribute__((aligned(16))) unsigned char group[0x60], waypoint[JOIN_AGENT_WAYPOINT];
            uintptr_t mv[2] = {(uintptr_t)members, (uintptr_t)(members + 2)};
            uintptr_t wv[3] = {(uintptr_t)waypoint, (uintptr_t)waypoint + JOIN_AGENT_WAYPOINT,
                               (uintptr_t)waypoint + JOIN_AGENT_WAYPOINT};
            memset(group, 0, sizeof(group));
            memcpy(group + 0x48, mv, 16);
            *(unsigned char **)(tw_session.agent + JOIN_AGENT_GROUP) = group;
            tw_joiner.agent[0xf33] = 1;
            memcpy(tw_joiner.agent + JOIN_AGENT_PENDING, wv, 24);
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nagent == 1 && f.agent[0].members == 2 && !f.agent[0].flag[4] && !f.agent[0].pending &&
                   !f.agent[0].formation);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            tj_route_reset();
            assert(join_admit_world() && join_rx.agent_applied == 1 && join_rx.agent_fixed == 1 &&
                   join_rx.agent_state == 1 && tw_joiner.agent[0xf33] == 0 && join_rx.agent_field[22] == 1 &&
                   join_rx.agent_field[29] == 1 && join_rx.agent_field[30] == 1 && !join_rx.agent_field[28]);
            assert(join_rx.route_applied == 1 && join_rx.route_rebuilt == 1 && tj_route_clears == 2 &&
                   !tj_route_pushes);
            {
                uintptr_t u[3];
                memcpy(u, tw_joiner.agent + JOIN_AGENT_PENDING, 24);
                assert(u[1] == u[0]);
            }
            char fields[512];
            join_agent_fields_text(fields, sizeof(fields));
            assert(!strcmp(fields, "a364:1,bf33:1,pending:1,members:1"));
            int row = 0;
            for (unsigned i = 0; i < join_rx.nrows; i++) {
                row |= strstr(join_rx.rows[i],
                              "agent side=joiner id=0000000000002001 why=state fields=a364,bf33,pending,members f33=0/1 waypoints=0/0"
                              " pending=0/1 members=2/0 formation=0/0") != NULL;
            }
            assert(row);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:agent_state"));
            /* An Agent whose waypoint vector is out of shape: agent_shape (and ROUTE's). */
            wv[1] = wv[0] + 1;
            memcpy(tw_joiner.agent + JOIN_AGENT_PENDING, wv, 16);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.agent_shape == 1 && !join_rx.agent_applied &&
                   join_rx.route_shape == 1 && !join_rx.route_applied);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:agent_shape"));
            *(unsigned char **)(tw_session.agent + JOIN_AGENT_GROUP) = NULL;
            join_tables_free(&f);
            join_t1_reset();
        }
        /* Version 7 (j1-21): the session's Agent holds one applied waypoint (a FlightPoint on the cargo bay
         * with a sub-point on the turret), none pending, the re-target flag clear, its IDs (+0xef8 the
         * module, +0xf60 the cargo bay) and bytes, the model's word the cargo bay; the joiner's, as its load
         * left it, the waypoint pending with the save's rounded transform and removal time, the flag set, no
         * IDs, the word 0. The admission rebuilds both vectors through the engine's clear and push_back
         * (synthetic here) and writes the IDs, bytes and word: the joiner then holds the session's entry with
         * its own runtime IDs. */
        {
            static __attribute__((aligned(16))) unsigned char wp[2][JOIN_AGENT_WAYPOINT],
                    sp[2][JOIN_ROUTE_SUBSIZE];
#define TJ_ROUTE_WORLDS()                                                                 \
    do {                                                                                  \
        TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);                         \
        tj_route_reset();                                                                 \
        for (unsigned side = 0; side < 2; side++) {                                       \
            tw_world *w = side ? &tw_joiner : &tw_session;                                \
            unsigned char *e = wp[side], *u = sp[side];                                   \
            memset(e, side ? 0x5a : 0xa5, JOIN_AGENT_WAYPOINT);                           \
            memset(u, 0, JOIN_ROUTE_SUBSIZE); /* +0x08 and +0x7f: per process */          \
            *(void **)e = X4P(JOIN_ROUTE_POINT_VT);                                       \
            memcpy(e + 0x10, &w->runtime[TW_CARGO], 8);                                   \
            memset(e + 0x18, 0, 8);                                                       \
            for (unsigned i = 0; i < 16; i++) {                                           \
                float x = (side ? 100.25f : 100.0f) + (float)i;                           \
                memcpy(e + 0x20 + 4 * i, &x, 4);                                          \
            }                                                                             \
            {                                                                             \
                uint32_t key = 17, behaviour = 2;                                         \
                memcpy(e + 0x60, &key, 4);                                                \
                memcpy(e + 0x64, &behaviour, 4);                                          \
            }                                                                             \
            *(unsigned char **)(e + JOIN_ROUTE_SUBPOINT) = u;                             \
            memset(e + 0x70, 0, 0xf);                                                     \
            e[0x75] = 1;                                                                  \
            e[0x76] = 1;                                                                  \
            e[0x7d] = 1;                                                                  \
            {                                                                             \
                double removal = side ? 30.1163 : 30.116333333333;                        \
                float m = -1.0f;                                                          \
                memcpy(e + 0x80, &removal, 8);                                            \
                memset(e + 0x88, 0, 4);                                                   \
                memcpy(e + 0x8c, &m, 4);                                                  \
            }                                                                             \
            *(void **)u = X4P(JOIN_ROUTE_NAV_VT);                                         \
            memcpy(u + 0x10, &w->runtime[TW_TURRET], 8);                                  \
            for (unsigned i = 0; i < 16; i++) {                                           \
                float x = 7.0f + (float)i;                                                \
                memcpy(u + 0x20 + 4 * i, &x, 4);                                          \
            }                                                                             \
            uintptr_t v[3] = {(uintptr_t)e, (uintptr_t)e + JOIN_AGENT_WAYPOINT,           \
                              (uintptr_t)e + JOIN_AGENT_WAYPOINT};                        \
            memcpy(w->agent + (side ? JOIN_AGENT_PENDING : JOIN_AGENT_WAYPOINTS), v, 24); \
            if (side)                                                                     \
                w->agent[0xf33] = 1;                                                      \
            else {                                                                        \
                uint32_t f70 = 3;                                                         \
                memcpy(w->agent + 0xef8, &w->runtime[TW_MODULE], 8);                      \
                memcpy(w->agent + 0xf60, &w->runtime[TW_CARGO], 8);                       \
                w->agent[0xf5c] = 1;                                                      \
                w->agent[0xf7b] = 1;                                                      \
                memcpy(w->agent + JOIN_ROUTE_F70, &f70, 4);                               \
                memcpy(model[0] + JOIN_FLIGHT_WORD_AT, &w->runtime[TW_CARGO], 8);         \
            }                                                                             \
        }                                                                                 \
    } while (0)
            TJ_ROUTE_WORLDS();
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nagent == 1 && f.agent[0].waypoints == 1 && !f.agent[0].pending && f.nroute == 2 &&
                   join_route_shape(f.agent, 1, f.route, 2));
            {
                const join_route_rec *h = &f.route[0], *q = &f.route[1];
                uint16_t n[2];
                memcpy(n, h->data, 4);
                assert(h->kind == JOIN_ROUTE_HEAD && h->flags == JOIN_ROUTE_LINEAR && h->ref[0] == 0x2003 &&
                       h->ref[1] == 0x2005 && !h->ref[2] && !h->ref[3] && h->ref[4] == 0x2003 && n[0] == 1 &&
                       !n[1] && h->data[4] == 1 && h->data[9] == 1 && h->data[12] == 3);
                assert(q->kind == JOIN_ROUTE_POINT && !q->list && !q->index && q->flags == JOIN_ROUTE_SUB &&
                       q->ref[0] == 0x2003 && q->ref[1] == 0x2004 && !q->data[0x48 + 0xf] &&
                       !memcmp(q->data, wp[0] + 0x20, 0x48) && !memcmp(q->data + 0x68, sp[0] + 0x20, 0x40));
            }
            {
                join_buf b = {0};
                join_tables r7;
                const char *why;
                assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r7, &why) &&
                       r7.nroute == 2 && !memcmp(r7.route, f.route, 2 * sizeof(*f.route)));
                join_tables_free(&r7);
                free(b.data);
            }
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world());
            assert(join_rx.route_applied == 1 && join_rx.route_rebuilt == 1 && join_rx.route_fixed == 1 &&
                   !join_rx.route_missing && !join_rx.route_other && !join_rx.route_unmapped &&
                   !join_rx.route_shape && tj_route_clears == 2 && tj_route_pushes == 1 &&
                   tw_joiner.agent[0xf33] == 0);
            {
                uintptr_t v[3], u[3];
                unsigned char *e, *sub;
                uint64_t id;
                memcpy(v, tw_joiner.agent + JOIN_AGENT_WAYPOINTS, 24);
                memcpy(u, tw_joiner.agent + JOIN_AGENT_PENDING, 24);
                assert(v[0] == (uintptr_t)tj_route_pool[0] && v[1] == v[0] + JOIN_AGENT_WAYPOINT &&
                       u[1] == u[0]);
                e = (unsigned char *)v[0];
                memcpy(&id, e + 0x10, 8);
                memcpy(&sub, e + JOIN_ROUTE_SUBPOINT, 8);
                assert(id == tw_joiner.runtime[TW_CARGO] && !memcmp(e + 0x20, wp[0] + 0x20, 0x48) &&
                       !memcmp(e + 0x70, wp[0] + 0x70, 0xf) && !memcmp(e + 0x80, wp[0] + 0x80, 0x10) &&
                       e[0x7f] == 0xee && sub == tj_route_subs[0]);
                memcpy(&id, sub + 0x10, 8);
                assert(id == tw_joiner.runtime[TW_TURRET] && !memcmp(sub + 0x20, sp[0] + 0x20, 0x40));
            }
            {
                uint64_t a, c, word;
                uint32_t f70;
                memcpy(&a, tw_joiner.agent + 0xef8, 8);
                memcpy(&c, tw_joiner.agent + 0xf60, 8);
                memcpy(&word, model[1] + JOIN_FLIGHT_WORD_AT, 8);
                memcpy(&f70, tw_joiner.agent + JOIN_ROUTE_F70, 4);
                assert(a == tw_joiner.runtime[TW_MODULE] && c == tw_joiner.runtime[TW_CARGO] &&
                       word == tw_joiner.runtime[TW_CARGO] && tw_joiner.agent[0xf5c] == 1 &&
                       tw_joiner.agent[0xf7b] == 1 && f70 == 3 && !join_rx.flight_word);
            }
            {
                char status[8192];
                assert(join_status(status, sizeof(status)) &&
                       strstr(status,
                              " route=1:1:1:0:0:0:0 param=1:0:0:0:0:0:0:0:0 dock=0:0:0:0:0 steer=0:0:0:0:0:0:0:0:0 t1="));
            }
            /* Again: the vectors equal, nothing rebuilt or written. */
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world() && join_rx.route_applied == 1 && !join_rx.route_rebuilt &&
                   !join_rx.route_fixed && tj_route_clears == 2 && tj_route_pushes == 1);
            join_tables_free(&f);
            join_t1_reset();
            /* The engine's copy finds no object for the reference (it zeroes it): the read-back differs,
             * route shape; strict refuses. */
            TJ_ROUTE_WORLDS();
            TJ_FLIGHT_CAPTURE(f);
            tj_route_drop = 1;
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.route_shape == 1 && !join_rx.route_applied &&
                   tj_route_pushes == 1);
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "route side=joiner id=0000000000002001 why=shape check=rebuilt waypoints=1 pending=0") !=
                           NULL;
                }
                assert(row);
            }
            TJ_ROUTE_WORLDS();
            tj_route_drop = 1;
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:route_shape"));
            join_tables_free(&f);
            join_t1_reset();
            /* A reference without a portable ID on the session: route unmapped, the joiner's Agent untouched
             * (its pending waypoint stays). */
            TJ_ROUTE_WORLDS();
            {
                uint64_t lost = 0x7777;
                memcpy(wp[0] + 0x10, &lost, 8);
            }
            TJ_FLIGHT_CAPTURE(f);
            assert(f.route[1].flags == (JOIN_ROUTE_SUB | 1u) && !f.route[1].ref[0] &&
                   join_route_shape(f.agent, 1, f.route, 2));
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.route_unmapped == 1 && !join_rx.route_applied &&
                   !tj_route_clears);
            {
                uintptr_t u[3];
                memcpy(u, tw_joiner.agent + JOIN_AGENT_PENDING, 24);
                assert(u[1] == u[0] + JOIN_AGENT_WAYPOINT);
            }
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:route_unmapped"));
            join_tables_free(&f);
            join_t1_reset();
            /* A connection pointer (+0x18) on the session's entry, an entry that is no FlightPoint: route
             * other. */
            TJ_ROUTE_WORLDS();
            {
                uint64_t connection = 0x1234;
                memcpy(wp[0] + 0x18, &connection, 8);
            }
            TJ_FLIGHT_CAPTURE(f);
            assert(f.route[1].flags == (JOIN_ROUTE_SUB | JOIN_ROUTE_CONN));
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.route_other == 1 && !tj_route_clears);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:route_other"));
            join_tables_free(&f);
            join_t1_reset();
            TJ_ROUTE_WORLDS();
            *(void **)wp[0] = X4P(0x2c4f000);
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nroute == 1 && f.route[0].flags == (JOIN_ROUTE_LINEAR | JOIN_ROUTE_OTHER) &&
                   join_route_shape(f.agent, 1, f.route, 1));
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.route_other == 1);
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "route side=session id=0000000000002001 why=other flags=300 points=0 waypoints=1 pending=0") !=
                           NULL;
                }
                assert(row);
            }
            join_tables_free(&f);
            join_t1_reset();
            /* native_gate_join_forced_ref: a forced reference can differ from the active one; both in the
             * joiner's IDs. An explicit null clears a stale override, a head without the flag leaves it. */
            for (unsigned mode = 0; mode < 3; mode++) {
                char why[64];
                uint64_t active, forced;
                join_forced_ref_on = mode != 0;
                TJ_ROUTE_WORLDS();
                memcpy(tw_session.agent + 0xf48, &tw_session.runtime[TW_TURRET], 8);
                if (mode != 2) {
                    memcpy(tw_session.agent + JOIN_AGENT_FORCED_REF, &tw_session.runtime[TW_MODULE], 8);
                }
                memcpy(tw_joiner.agent + JOIN_AGENT_FORCED_REF, &tw_joiner.runtime[TW_CARGO], 8);
                TJ_FLIGHT_CAPTURE(f);
                assert(!!(f.route[0].flags & JOIN_ROUTE_FORCED) == join_forced_ref_on);
                assert(join_route_forced(f.route) == (mode == 1 ? 0x2005u : 0u) &&
                       f.route[0].ref[3] == 0x2004u);
                join_forced_ref_on = !join_forced_ref_on;
                assert(join_config_refused(&f, why, sizeof(why)) && !strcmp(why, "forced_ref"));
                join_forced_ref_on = mode != 0;
                join_buf b = {0};
                join_tables parsed;
                const char *fault;
                assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &parsed, &fault));
                assert(!memcmp(f.route, parsed.route, 2 * sizeof(*f.route)));
                join_tables_free(&parsed);
                free(b.data);
                tw_tables_reset(1);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(join_admit_world());
                memcpy(&active, tw_joiner.agent + 0xf48, 8);
                memcpy(&forced, tw_joiner.agent + JOIN_AGENT_FORCED_REF, 8);
                assert(active == tw_joiner.runtime[TW_TURRET]);
                assert(forced == (mode == 0   ? tw_joiner.runtime[TW_CARGO]
                                  : mode == 1 ? tw_joiner.runtime[TW_MODULE]
                                              : 0));
                join_tables_free(&f);
                join_t1_reset();
            }
            /* Unresolved on the session or the joiner, or the ship itself, never reaches the Agent. */
            join_forced_ref_on = 1;
            for (unsigned mode = 0; mode < 3; mode++) {
                TJ_ROUTE_WORLDS();
                uint64_t id = mode == 0 ? 0x7777u : tw_session.runtime[mode == 1 ? TW_MODULE : TW_SHIP];
                memcpy(tw_session.agent + JOIN_AGENT_FORCED_REF, &id, 8);
                memcpy(tw_joiner.agent + JOIN_AGENT_FORCED_REF, &tw_joiner.runtime[TW_CARGO], 8);
                TJ_FLIGHT_CAPTURE(f);
                assert(!!(f.route[0].flags & JOIN_ROUTE_FORCE_UNMAPPED) == (mode == 0));
                if (mode == 1) {
                    uint64_t missing = 0x7777;
                    memcpy(f.route[0].data + JOIN_ROUTE_FORCE_AT, &missing, 8);
                }
                assert(join_route_shape(f.agent, 1, f.route, 2));
                tw_tables_reset(1);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(!join_admit_world() && !strcmp(join_rx.detail, "world:route_unmapped") &&
                       !tj_route_clears);
                assert(!memcmp(tw_joiner.agent + JOIN_AGENT_FORCED_REF, &tw_joiner.runtime[TW_CARGO], 8));
                join_tables_free(&f);
                join_t1_reset();
            }
            join_forced_ref_on = 0;
#undef TJ_ROUTE_WORLDS
        }
        /* Version 8, PARAM (j1-22: the turn rates +0x378..+0x380 of the Agent's own flight parameter slot,
         * which the step and the update's angular clamp read, are not in AGENT): the session's three slots
         * (its read slot +0x1a0 and write slot +0x000 at T, selectors 1/0) with their own bytes, the read
         * slot's ID the cargo bay, the write slot's an object without a portable ID; the joiner's (read slot
         * +0x000, write slot +0x1a0) as its load left them. The admission writes each role's carried bytes:
         * the joiner's slot of a role then holds the session's slot of that role, its ID as the joiner's
         * runtime ID; the scratch +0x140..+0x15f and an unmapped ID stay the joiner's. */
        {
            TJ_FLIGHT_WORLDS(JOIN_FLIGHT_LINEAR, JOIN_FLIGHT_LINEAR);
            static unsigned char before[2][3][JOIN_PARAM_STRIDE];
            for (unsigned side = 0; side < 2; side++) {
                tw_world *w = side ? &tw_joiner : &tw_session;
                for (unsigned k = 0; k < 3; k++) {
                    unsigned char *at = w->agent + k * JOIN_PARAM_STRIDE;
                    for (unsigned i = 0; i < JOIN_PARAM_STRIDE; i++) {
                        at[i] = (unsigned char)(i * 7u + k * 31u + (side ? 5u : 0u));
                    }
                    const float turn[3] = {side ? 0.4f : 0.5f, 0.25f, 0.125f};
                    memcpy(at + JOIN_PARAM_TURN, turn, 12);
                    uint64_t id = side ? 0x5555 : k == 1 ? w->runtime[TW_CARGO] : k == 0 ? 0x7777 : 0;
                    memcpy(at + JOIN_PARAM_ID, &id, 8);
                    for (unsigned i = 0x190; i < 0x194; i++) {
                        at[i] &= 1u; /* the mode bytes, AGENT's flags */
                    }
                    memcpy(before[side][k], at, JOIN_PARAM_STRIDE);
                }
            }
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nparam == 1 && f.param[0].portable == 0x2001 && f.param[0].flags == 2u &&
                   join_param_shape(f.agent, 1, f.param, 1));
            { /* J1 j1-23: two slots apart only in the padding pack to the same block. */
                unsigned char s1[JOIN_PARAM_SPAN], s2[JOIN_PARAM_SPAN], b1[JOIN_PARAM_SLOT],
                        b2[JOIN_PARAM_SLOT];
                for (unsigned i = 0; i < sizeof(s1); i++) {
                    s1[i] = (unsigned char)(i * 7);
                }
                memcpy(s2, s1, sizeof(s1));
                memcpy(s2 + 0x5c, "eyes", 4);
                memcpy(s2 + 0xe9, "own", 3);
                memcpy(s2 + 0x13c, "evem", 4);
                join_param_pack(s1, 0x2001, b1);
                join_param_pack(s2, 0x2001, b2);
                assert(!memcmp(b1, b2, sizeof(b1)) && !b1[0x5c] && !b1[0xe9] && !b1[0x13c]);
                s2[0x58] ^= 1;
                join_param_pack(s2, 0x2001, b2);
                assert(memcmp(b1, b2, sizeof(b1))); /* a real field still counts */
            }
            {
                uint64_t id;
                memcpy(&id, f.param[0].slot[0] + JOIN_PARAMB_ID, 8);
                assert(id == 0x2003); /* the read role: the session's +0x1a0 */
                unsigned char e[3][JOIN_PARAM_OBJECT];
                memcpy(e[0], before[0][1], JOIN_PARAM_OBJECT);
                memcpy(e[1], before[0][0], JOIN_PARAM_OBJECT);
                memcpy(e[2], before[0][2], JOIN_PARAM_OBJECT);
                for (unsigned k = 0; k < 3; k++) {
                    join_param_pad_copy(e[k], NULL); /* padding carried as 0 */
                }
                assert(!memcmp(f.param[0].slot[0], e[0], JOIN_PARAM_OBJECT) &&
                       !memcmp(f.param[0].slot[1], e[1], JOIN_PARAM_OBJECT) &&
                       !memcmp(f.param[0].slot[2], e[2], JOIN_PARAM_OBJECT));
                memcpy(&id, f.param[0].slot[1] + JOIN_PARAMB_ID, 8);
                assert(!id);
                memcpy(&id, f.param[0].slot[2] + JOIN_PARAMB_ID, 8);
                assert(!id);
                assert(!memcmp(f.param[0].slot[2] + JOIN_PARAMB_TIME, before[0][2] + JOIN_PARAM_TIME, 8) &&
                       !memcmp(f.param[0].slot[2] + JOIN_PARAMB_TAIL, before[0][2] + JOIN_PARAM_TAIL,
                               JOIN_PARAM_TAIL_LEN));
            }
            {
                join_buf b = {0};
                join_tables r8;
                const char *why;
                assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r8, &why) &&
                       r8.nparam == 1 && !memcmp(r8.param, f.param, sizeof(*f.param)));
                join_tables_free(&r8);
                free(b.data);
            }
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world());
            assert(join_rx.param_applied == 1 && join_rx.param_fixed == 1 && join_rx.param_unmapped == 1 &&
                   join_rx.param_read == 1 && join_rx.param_write == 1 && join_rx.param_own == 1 &&
                   join_rx.param_turn == 1 && !join_rx.param_missing && !join_rx.param_shape);
            for (unsigned role = 0; role < 3; role++) {
                const unsigned mine = role == 0   ? 0u
                                      : role == 1 ? 1u
                                                  : 2u,
                               theirs = role == 0 ? 1u
                                        : role == 1
                                                ? 0u
                                                : 2u; /* joiner read 0 / write 1, session read 1 / write 0 */
                const unsigned char *j = tw_joiner.agent + mine * JOIN_PARAM_STRIDE, *q = before[0][theirs];
                uint64_t id;
                unsigned char qe[JOIN_PARAM_OBJECT];
                memcpy(qe, q, JOIN_PARAM_OBJECT);
                join_param_pad_copy(qe, j); /* the joiner keeps its padding */
                assert(!memcmp(j, qe, JOIN_PARAM_OBJECT) &&
                       !memcmp(j + JOIN_PARAM_VECTOR, q + JOIN_PARAM_VECTOR, 16) &&
                       !memcmp(j + JOIN_PARAM_TIME, q + JOIN_PARAM_TIME, 8) &&
                       !memcmp(j + JOIN_PARAM_TAIL, q + JOIN_PARAM_TAIL, JOIN_PARAM_TAIL_LEN));
                assert(!memcmp(j + JOIN_PARAM_OBJECT, before[1][mine] + JOIN_PARAM_OBJECT,
                               0x20)); /* the scratch: the joiner's */
                memcpy(&id, j + JOIN_PARAM_ID, 8);
                assert(id == (role == 0   ? tw_joiner.runtime[TW_CARGO]
                              : role == 1 ? 0x5555u
                                          : 0u)); /* the write role's ID had no portable ID: kept */
            }
            {
                float turn;
                memcpy(&turn, tw_joiner.agent + JOIN_PARAM_OWN + JOIN_PARAM_TURN, 4);
                assert(turn == 0.5f);
            }
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "param side=session id=0000000000002001 why=unmapped flags=2") != NULL;
                }
                assert(row);
                row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "param side=joiner id=0000000000002001 why=values first=read+0:") != NULL;
                }
                assert(row);
            }
            {
                char status[8192];
                assert(join_status(status, sizeof(status)) &&
                       strstr(status, " param=1:1:0:0:1:1:1:1:1 dock=0:0:0:0:0 steer=0:0:0:0:0:0:0:0:0 t1="));
            }
            /* Again: nothing differs (the unmapped ID counted again, the joiner's kept); strict refuses the
             * unmapped ID. */
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.param_applied == 1 && !join_rx.param_fixed &&
                   join_rx.param_unmapped == 1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:param_unmapped"));
            join_tables_free(&f);
            join_t1_reset();
            /* Without the unmapped ID strict admits it; joiner selectors that are not one each: param shape
             * (NAV's too), nothing written. */
            {
                uint64_t none = 0;
                memcpy(tw_session.agent + JOIN_PARAM_ID, &none, 8);
            }
            TJ_FLIGHT_CAPTURE(f);
            assert(!f.param[0].flags);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world() && join_rx.param_applied == 1 && !join_rx.param_unmapped);
            {
                uint64_t id;
                memcpy(&id, tw_joiner.agent + JOIN_PARAM_STRIDE + JOIN_PARAM_ID, 8);
                assert(!id);
            }
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            *(uint32_t *)(X4P(JOIN_PARAM_WRITE_INDEX)) = 0u;
            assert(join_admit_world() && join_rx.param_shape == 1 && !join_rx.param_applied);
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "param side=joiner id=0000000000002001 why=shape check=selectors") != NULL;
                }
                assert(row);
            }
            tw_phase(1);
            join_tables_free(&f);
            join_t1_reset();
        }
        /* Version 9, STEER (j1-25: the 13 ships with a steering or spline model were the census's motion at
         * T+1; FLIGHT held their kind only): the session's steering model mid-dogfight (every byte its own
         * pattern, the target the cargo bay and the module, a chase behaviour and the generic default, one
         * path point on the cargo bay, two avoidance contacts, its avoidance time 28.1), the joiner's as its
         * load left it (other bytes, the same behaviour classes with other fields, no path, no contacts, the
         * avoidance time -1). Every byte no constructor writes and every vector's w lane differs per side:
         * never carried. The admission writes the carried bytes, maps the IDs, rebuilds the path through the
         * engine's vector functions (synthetic here) and writes the behaviours: the joiner's model then reads
         * as the session's in every carried byte and keeps its own elsewhere (its pointers, the avoidance
         * cache, the w lanes, the padding). */
        {
            static __attribute__((aligned(16))) unsigned char beh[2][2][0xb0], pt[JOIN_AGENT_WAYPOINT],
                    contacts[2 * JOIN_STEER_CONTACT];
            static unsigned char before[2][0x3a0], bbefore[2][2][0xb0], carried[0x3a0], bcarried[2][0xb0];
#define TJ_STEER_WORLDS()                                                                            \
    do {                                                                                             \
        TJ_FLIGHT_WORLDS(JOIN_STEER_VTABLE, JOIN_STEER_VTABLE);                                      \
        tj_route_reset();                                                                            \
        for (unsigned side = 0; side < 2; side++) {                                                  \
            tw_world *w = side ? &tw_joiner : &tw_session;                                           \
            unsigned char *m = model[side];                                                          \
            for (unsigned i = 0x18; i < 0x3a0; i++)                                                  \
                m[i] = (unsigned char)(i * 13u + (side ? 101u : 7u));                                \
            memset(m + 0x60, 0, 0x48);                                                               \
            memset(m + JOIN_STEER_PATH, 0, 0x18);                                                    \
            memset(m + JOIN_STEER_JOB_AT, 0, 8);                                                     \
            *(unsigned char **)(m + JOIN_FLIGHT_OWNER) = w->agent;                                   \
            {                                                                                        \
                double avoid = side ? -1.0 : 28.1;                                                   \
                memcpy(m + 0x88, &avoid, 8);                                                         \
            }                                                                                        \
            for (unsigned b = 0; b < 2; b++) {                                                       \
                unsigned char *o = beh[side][b];                                                     \
                for (unsigned i = 0; i < 0xb0; i++)                                                  \
                    o[i] = (unsigned char)(i * 7u + b * 3u + (side ? 50u : 1u));                     \
                *(void **)o = X4P((b ? 0x2c4edc0u : 0x2c4e840u));                                    \
                *(unsigned char **)(o + 8) = m;                                                      \
                *(unsigned char **)(m + JOIN_STEER_BEHAVIOURS + 8u * b) = o;                         \
            }                                                                                        \
            if (!side) {                                                                             \
                memcpy(m + JOIN_STEER_IDS_AT0, &w->runtime[TW_CARGO], 8);                            \
                memcpy(m + JOIN_STEER_IDS_AT1, &w->runtime[TW_MODULE], 8);                           \
                memset(pt, 0xa5, sizeof(pt));                                                        \
                *(void **)pt = X4P(JOIN_ROUTE_POINT_VT);                                             \
                memcpy(pt + 0x10, &w->runtime[TW_CARGO], 8);                                         \
                memset(pt + 0x18, 0, 8);                                                             \
                memset(pt + JOIN_ROUTE_SUBPOINT, 0, 8);                                              \
                uintptr_t v[3] = {(uintptr_t)pt, (uintptr_t)pt + JOIN_AGENT_WAYPOINT,                \
                                  (uintptr_t)pt + JOIN_AGENT_WAYPOINT};                              \
                memcpy(m + JOIN_STEER_PATH, v, 24);                                                  \
                uintptr_t c[3] = {(uintptr_t)contacts, (uintptr_t)contacts + 2 * JOIN_STEER_CONTACT, \
                                  (uintptr_t)contacts + 2 * JOIN_STEER_CONTACT};                     \
                memcpy(m + JOIN_STEER_CONTACTS, c, 24);                                              \
            }                                                                                        \
            memcpy(before[side], m, 0x3a0);                                                          \
            memcpy(bbefore[side], beh[side], sizeof(beh[side]));                                     \
        }                                                                                            \
    } while (0)
            memset(carried, 0, sizeof(carried));
            memset(bcarried, 0, sizeof(bcarried));
            for (unsigned i = 0; i < X4_STEERING_FLIGHT_CONTROL_MODEL_STEP_STATE; i++) {
                const x4_lane_range *r = &x4_steering_flight_control_model_step_state[i];
                for (unsigned k = 0; k < r->size; k++) {
                    if (!r->vectors || k % 16u < 12u) {
                        carried[r->offset + k] = 1;
                    }
                }
            }
            for (unsigned b = 0; b < 2; b++) {
                /* GenericSteeringBehaviour, ChaseBehaviour */
                const x4_lane_range *c = b ? x4_generic_steering_behaviour_constructor_fields
                                           : x4_chase_behaviour_constructor_fields;
                const unsigned cn = b ? X4_GENERIC_STEERING_BEHAVIOUR_CONSTRUCTOR_FIELDS
                                      : X4_CHASE_BEHAVIOUR_CONSTRUCTOR_FIELDS;
                for (unsigned i = 0; i < cn; i++) {
                    for (unsigned k = 0; k < c[i].size; k++) {
                        if (!c[i].vectors || k % 16u < 12u) {
                            bcarried[b][c[i].offset + k] = 1;
                        }
                    }
                }
            }
            assert(!carried[0x18] && !carried[0x2c] && !carried[0x60] && !carried[0x70] && !carried[0x80] &&
                   !carried[0x88] && !carried[0x90] && !carried[0xb4] && !carried[0x118] && !carried[0x1c8] &&
                   !carried[0x274] && !carried[0x300] && !carried[0x310] && !carried[0x320] &&
                   !carried[0x344] && !carried[0x360] && !carried[0x381] && !carried[0x388] &&
                   !carried[0x398] && carried[0x33c] && carried[0x340] && carried[0x330] &&
                   carried[0x338] && join_steer_packed_at(0x33c) == 532 &&
                   join_steer_packed_at(0x343) == 539 && join_steer_packed_at(0x2c) == -1 &&
                   join_steer_packed_at(0x20) == 0 && join_steer_packed_at(0x30) == 12);
            TJ_STEER_WORLDS();
            TJ_FLIGHT_CAPTURE(f);
            assert(f.nflight == 1 && f.flight[0].flags == JOIN_FLIGHT_OTHER && f.nsteer == 1 &&
                   f.nsteerpt == 1 && !f.nspline);
            const join_steer_rec *r = &f.steer[0];
            assert(r->portable == 0x2001 && r->kind == JOIN_STEER_VTABLE && !r->flags &&
                   r->ref[0] == 0x2003 && r->ref[1] == 0x2005 && r->behaviour[0] == 0x2c4e840u &&
                   r->behaviour[1] == 0x2c4edc0u && r->points == 1 && r->contacts == 2 &&
                   join_steer_shape(f.flight, 1, f.steer, 1, f.steerpt, 1));
            assert(!memcmp(r->model + 532, model[0] + JOIN_STEER_LOCAL, JOIN_STEER_LOCAL_LEN)); /* the wander's angles */
            assert(f.steerpt[0].portable == 0x2001 && f.steerpt[0].list == JOIN_STEER_LIST &&
                   f.steerpt[0].ref[0] == 0x2003 && !f.steerpt[0].flags);
            { /* What is not carried does not reach the record: the padding, the w lanes, the avoidance time, the behaviours' own +8. */
                model[0][0x118] ^= 0xff;
                model[0][0x2c] ^= 0xff;
                model[0][0x88] ^= 0xff;
                beh[0][0][0x78] ^= 0xff;
                beh[0][1][0x19] ^= 0xff;
                join_tables g;
                TJ_FLIGHT_CAPTURE(g);
                assert(g.nsteer == 1 && !memcmp(g.steer, f.steer, sizeof(*f.steer)));
                join_tables_free(&g);
                model[0][0x118] ^= 0xff;
                model[0][0x2c] ^= 0xff;
                model[0][0x88] ^= 0xff;
                beh[0][0][0x78] ^= 0xff;
                beh[0][1][0x19] ^= 0xff;
            }
            {
                join_buf b = {0};
                join_tables r9;
                const char *why;
                assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r9, &why) &&
                       r9.nsteer == 1 && !memcmp(r9.steer, f.steer, sizeof(*f.steer)) && r9.nsteerpt == 1 &&
                       !memcmp(r9.steerpt, f.steerpt, sizeof(*f.steerpt)));
                join_tables_free(&r9);
                free(b.data);
            }
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world());
            assert(join_rx.steer_applied == 1 && join_rx.steer_fixed == 1 && join_rx.steer_rebuilt == 1 &&
                   !join_rx.steer_missing && !join_rx.steer_kind && !join_rx.steer_shape &&
                   !join_rx.steer_unmapped && !join_rx.steer_other && !join_rx.steer_job &&
                   !join_rx.flight_other && tj_route_clears == 1 && tj_route_pushes == 1);
            for (unsigned i = 0x18; i < 0x3a0; i++) {
                if (i >= 0x60 && i < 0x68) {
                    continue; /* the IDs, below */
                }
                if (i >= 0x80 && i < 0x88) {
                    continue;
                }
                if (i >= JOIN_STEER_PATH && i < JOIN_STEER_PATH + 0x18) {
                    continue; /* the path vector, rebuilt */
                }
                assert(model[1][i] == (carried[i] ? before[0][i] : before[1][i]));
            }
            {
                uint64_t a, c;
                memcpy(&a, model[1] + JOIN_STEER_IDS_AT0, 8);
                memcpy(&c, model[1] + JOIN_STEER_IDS_AT1, 8);
                assert(a == tw_joiner.runtime[TW_CARGO] && c == tw_joiner.runtime[TW_MODULE]);
                double avoid;
                memcpy(&avoid, model[1] + 0x88, 8);
                assert(avoid == -1.0);
            } /* the avoidance cache: the joiner's own */
            for (unsigned b = 0; b < 2; b++) {
                for (unsigned i = 0; i < (b ? 0x20u : 0xb0u); i++) {
                    assert(beh[1][b][i] == (bcarried[b][i]
                                                    ? bbefore[0][b][i]
                                                    : bbefore[1][b][i])); /* vtable and +8: the joiner's */
                }
            }
            {
                uintptr_t v[3];
                memcpy(v, model[1] + JOIN_STEER_PATH, 24);
                assert(v[1] == v[0] + JOIN_AGENT_WAYPOINT && v[0] == (uintptr_t)tj_route_pool[0] &&
                       !memcmp((void *)(v[0] + 0x10), &tw_joiner.runtime[TW_CARGO], 8) &&
                       !memcmp((void *)(v[0] + 0x20), pt + 0x20, 0x48));
            }
            {
                char status[8192];
                assert(join_status(status, sizeof(status)) && strstr(status, " steer=1:1:0:0:0:0:0:0:1 t1="));
            }
            /* Again: every carried byte equal, nothing written or rebuilt. */
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(join_admit_world() && join_rx.steer_applied == 1 && !join_rx.steer_fixed &&
                   !join_rx.steer_rebuilt && tj_route_clears == 1);
            /* A version 8 package (the same tables): FLIGHT counts the steering model other, STEER is not
             * admitted. */
            f.version = 8;
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.flight_other == 1 && !join_rx.steer_applied);
            f.version = JOIN_PACKAGE_VERSION;
            join_tables_free(&f);
            join_t1_reset();
            /* A path job pending at T on the session: counted, the rest written; strict refuses it. */
            TJ_STEER_WORLDS();
            *(uintptr_t *)(model[0] + JOIN_STEER_JOB_AT) = (uintptr_t)contacts;
            TJ_FLIGHT_CAPTURE(f);
            assert(f.steer[0].flags == JOIN_STEER_JOB);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.steer_job == 1 && join_rx.steer_applied == 1 &&
                   join_rx.steer_fixed == 1 && !*(uintptr_t *)(model[1] + JOIN_STEER_JOB_AT));
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i], "steer side=session id=0000000000002001 why=job") != NULL;
                }
                assert(row);
            }
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:steer_job"));
            join_tables_free(&f);
            join_t1_reset();
            /* The joiner's active behaviour of another class: steer other (the default still written); a
             * session's behaviour of a class this build does not carry: flagged, kind only, steer other;
             * strict refuses both. */
            TJ_STEER_WORLDS();
            *(void **)beh[1][0] = X4P(0x2c4d288u);
            TJ_FLIGHT_CAPTURE(f);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.steer_other == 1 && join_rx.steer_applied == 1 &&
                   beh[1][1][0x18] == bbefore[0][1][0x18] && beh[1][0][0x10] == bbefore[1][0][0x10]);
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "steer side=session id=0000000000002001 why=other what=2 flags=0 behaviours=2c4e840/2c4edc0 points=1 joiner=2c4d288/2c4edc0") !=
                           NULL;
                }
                assert(row);
            }
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:steer_other"));
            join_tables_free(&f);
            join_t1_reset();
            TJ_STEER_WORLDS();
            *(void **)beh[0][1] = X4P(JOIN_DOCKP_VTABLE);
            *(void **)beh[1][1] = X4P(JOIN_DOCKP_VTABLE);
            TJ_FLIGHT_CAPTURE(f);
            assert(f.steer[0].flags == JOIN_STEER_UNCARRIED1 &&
                   f.steer[0].behaviour[1] == JOIN_DOCKP_VTABLE &&
                   join_steer_zero(f.steer[0].state[1], JOIN_STEER_STATE) &&
                   join_steer_shape(f.flight, 1, f.steer, 1, f.steerpt, 1));
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.steer_other == 1 &&
                   !memcmp(beh[1][1] + 0x10, bbefore[1][1] + 0x10, 0x10));
            join_tables_free(&f);
            join_t1_reset();
            { /* The log's rows of what a ship steers by (join/steer_in.h): one word that is otherwise changes the hash
               * of its own group alone; a w lane, padding and which address it is say nothing. Nothing is written. */
                unsigned char *a = tw_session.agent, *m = model[0], *solver = NULL;
                uint32_t was[JOIN_STEER_IN_GROUPS], is[JOIN_STEER_IN_GROUPS], kind[2];
                unsigned bank = *(uint32_t *)X4P(JOIN_PARAM_READ_INDEX);
                TJ_STEER_WORLDS();
                memcpy(&solver, a + JOIN_AGENT_SOLVER, 8);
                *(void **)(a + JOIN_AGENT_SOLVER) = NULL;
                static unsigned char kept[sizeof(tw_session.agent)];
                memcpy(kept, a, sizeof(kept));
                assert(join_steer_in_of(a, was, kind) == 1 && kind[0] == 0x2c4e840u && kind[1] == 0x2c4edc0u &&
                       !memcmp(kept, a, sizeof(kept)) && !memcmp(before[0], m, sizeof(before[0])));
                const struct {
                    unsigned char *at;
                    unsigned group; /* JOIN_STEER_IN_GROUPS: none */
                } word[] = {{m + 0x20, 0},
                            {m + 0x2c, JOIN_STEER_IN_GROUPS}, /* a w lane */
                            {m + 0x130, 1},
                            {m + 0x1d4, 2},
                            {m + 0x1f0, 3},
                            {m + 0x334, 4},
                            {m + JOIN_STEER_LOCAL + 4, 5},
                            {m + 0xa8, 6},
                            {beh[0][0] + 0x10, 7},
                            {beh[0][1] + 0x18, 8},
                            {a + JOIN_AGCB_AT + JOIN_PROBE_VECTORS + bank * JOIN_PROBE_BANK + 0x20, 9},
                            {a + JOIN_AGCB_AT + JOIN_PROBE_VECTORS + (1u - bank) * JOIN_PROBE_BANK + 0x20,
                             JOIN_STEER_IN_GROUPS}, /* the step's to write */
                            {a + JOIN_AGCB_AT + 8, 10},
                            {a + JOIN_PARAM_OWN + 0x24, 11},
                            {a + JOIN_PARAM_OWN + 0x5c, JOIN_STEER_IN_GROUPS}, /* padding */
                            {a + JOIN_STEER_IN_BANKS + bank * JOIN_PARAM_STRIDE + 0x44, 12},
                            {a + 0xac8, 14}};
                for (unsigned i = 0; i < sizeof(word) / sizeof(*word); i++) {
                    *word[i].at ^= 1u;
                    assert(join_steer_in_of(a, is, kind) == 1);
                    *word[i].at ^= 1u;
                    for (unsigned g = 0; g < JOIN_STEER_IN_GROUPS; g++) {
                        assert((is[g] != was[g]) == (g == word[i].group));
                    }
                }
                *(uint64_t *)(a + 0xf18) = 0x20000000010ull;
                assert(join_steer_in_of(a, was, kind) == 1);
                for (unsigned i = 0; i < 2; i++) { /* the other address below 4 GB, as under Proton */
                    *(uint64_t *)(a + 0xf18) = i ? 1ull << 30 : 0x30000000020ull;
                    assert(join_steer_in_of(a, is, kind) == 1 && !memcmp(is, was, sizeof(is)));
                }
                *(uint64_t *)(a + 0xf18) = 0;
                assert(join_steer_in_of(a, is, kind) == 1 && is[14] != was[14]);
                static unsigned char block[JOIN_SOLVER_BYTES], *const at_block = block;
                memcpy(a + JOIN_AGENT_SOLVER, &at_block, 8);
                assert(join_steer_in_of(a, was, kind) == 1 && was[15] != is[15]);
                block[sizeof(block) - 8u] ^= 1u;
                assert(join_steer_in_of(a, is, kind) == 1 && is[15] != was[15]);
                block[sizeof(block) - 8u] ^= 1u;
                assert(join_steer_in_of(a, is, kind) == 1 && is[15] == was[15]);
                *(void **)m = X4P(JOIN_SPLINE_VTABLE); /* another kind of model has no row */
                assert(!join_steer_in_of(a, is, kind));
                *(void **)(a + JOIN_AGENT_SOLVER) = solver;
            }
            { /* The rows after T+1 (join/look.h): off unless asked for, a script told once per change, over after n
               * steps. */
                static const char *const none[] = {"", "x", "12x", "2001", "99999999"};
                const uint64_t end = join_look_at.until;
                for (unsigned i = 0; i < sizeof(none) / sizeof(*none); i++) {
                    SetEnvironmentVariableA("X4MP_JOIN_LOOK", none[i]);
                    assert(!join_look_steps());
                }
                SetEnvironmentVariableA("X4MP_JOIN_LOOK", NULL);
                assert(!end && !join_look_steps());
                join_look_begin(900);
                assert(!join_look_at.until && !join_look_scripts);
                SetEnvironmentVariableA("X4MP_JOIN_LOOK", "2000");
                assert(join_look_steps() == 2000u);
                SetEnvironmentVariableA("X4MP_JOIN_LOOK", "3");
                join_look_begin(900);
                assert(join_look_at.first == 900 && join_look_at.until == 902 && join_look_scripts);
                assert(join_look_news(0x10010, 5) && !join_look_news(0x10010, 5) && join_look_news(0x10010, 6) &&
                       join_look_news(0x20020, 6) && !join_look_news(0x10010, 6));
                join_look_begin(900); /* a later join tells all of them again */
                assert(join_look_news(0x10010, 6) && !join_look.over);
                { /* a shot that moves and a hit are told with the step they belong to, once */
                    static _Alignas(16) unsigned char shot[0x2b0];
                    const LONG64 claimed = dring_claimed;
                    dring_entry *d = &dring_ring[(uint64_t)claimed & (DRING_ENTRIES - 1u)];
                    const dring_entry was_hit = *d;
                    const uint32_t hits = 2;
                    const DWORD ui = ui_thread;
                    ui_thread = GetCurrentThreadId();
                    memcpy(shot + X4_OFF_BULLET_HITS, &hits, 4);
                    memset(&join_look, 0, sizeof(join_look));
                    bullet_look(shot);
                    bullet_look(shot); /* a worker gave it back: it moves again in the same step */
                    assert(bullet_looks_n == 1 && bullet_looks[0].hits == 2 && !bullet_looks[0].gun);
                    join_look_shots(901);
                    assert(join_look.shots == 1 && !bullet_looks_n);
                    assert(join_look_hit == claimed);
                    memset(d, 0, sizeof(*d));
                    d->seq = dring_claimed = claimed + 1;
                    join_look_hits(901);
                    assert(join_look.hits == 1 && join_look_hit == claimed + 1 && !join_look.over);
                    join_look_hits(902);
                    assert(join_look.hits == 1);
                    d->tick = 900; /* a hit of T+1 itself stands in T+1's rows */
                    join_look_begin(900);
                    assert(join_look_hit == claimed);
                    d->tick = 899; /* one before it does not */
                    join_look_begin(900);
                    assert(join_look_hit == claimed + 1);
                    *d = was_hit;
                    dring_claimed = claimed;
                    ui_thread = ui;
                }
                { /* the warm guns and the ends of the shots stand in X4's waiting events alone */
                    static const unsigned char answers[3][6] = {{0xb8, JOIN_LOOK_COOLED, 0, 0, 0, 0xc3},
                                                                {0xb8, JOIN_LOOK_KILL, 0, 0, 0, 0xc3},
                                                                {0x90, JOIN_LOOK_KILL, 0, 0, 0, 0xc3}};
                    static _Alignas(16) unsigned char gun[0x340], shot[0x2b0], heat[0x50];
                    uintptr_t vt[3][2], event[3], head[5] = {0}, node[2][6] = {{0}}, queue[2][6] = {{0}}, entry[3][6] = {{0}};
                    unsigned char *was = join_evq_head_test;
                    const uint32_t value = 7;
                    for (unsigned i = 0; i < 3; i++) {
                        vt[i][1] = (uintptr_t)answers[i];
                        event[i] = (uintptr_t)vt[i];
                        entry[i][5] = (uintptr_t)&event[i];
                    }
                    memcpy(heat + JOIN_LOOK_HEAT_VALUE, &value, 4);
                    *(uintptr_t *)(gun + JOIN_LOOK_HEAT) = (uintptr_t)heat;
                    *(uintptr_t *)(gun + 0x20) = (uintptr_t)queue[0];
                    *(uintptr_t *)gun = (uintptr_t)vt[2];
                    *(uintptr_t *)shot = (uintptr_t)X4P(JOIN_BULLET_VTABLE);
                    *(uintptr_t *)(shot + 0x20) = (uintptr_t)queue[1];
                    entry[0][2] = (uintptr_t)entry[2]; /* the gun waits for two things, one of no type we know */
                    queue[0][4] = (uintptr_t)entry[0];
                    queue[0][5] = 2;
                    queue[1][4] = (uintptr_t)entry[1];
                    queue[1][5] = 1;
                    node[0][5] = (uintptr_t)gun;
                    node[0][2] = (uintptr_t)node[1];
                    node[1][5] = (uintptr_t)shot;
                    head[3] = (uintptr_t)node[0];
                    head[4] = 2;
                    join_evq_head_test = (unsigned char *)head;
                    memset(&join_look, 0, sizeof(join_look));
                    assert(join_look_event_type((uintptr_t)vt[0]) == JOIN_LOOK_COOLED &&
                           !join_look_event_type((uintptr_t)vt[2]));
                    join_look_events(901, 0);
                    assert(join_look.warm == 1 && !join_look.ends);
                    join_look_events(901, 1);
                    assert(join_look.warm == 1 && join_look.ends == 1);
                    char row[160];
                    assert(join_look_warm(row, sizeof(row), gun, 5) > 0 && strstr(row, ":0000000000000005:7:"));
                    head[4] = 0;
                    join_look_events(902, 0);
                    assert(join_look.warm == 2);
                    join_evq_head_test = was;
                }
                { /* a player's doors: both lists of a room, one that stands as before is not told again */
                    static _Alignas(16) unsigned char player[PFLOCK_MEMORY + 16u], room[16];
                    static _Alignas(16) unsigned char doors[2][PFLOCK_RECORD_BYTES];
                    static uint64_t head[2], node[5], vectors[2][3], entries[2][4];
                    const uintptr_t memory = (uintptr_t)head;
                    unsigned char *const had = pslots[2].player;
                    room[8] = 77;
                    head[0] = (uintptr_t)node;
                    node[0] = memory;
                    node[2] = (uintptr_t)room;
                    for (unsigned l = 0; l < 2; l++) {
                        const uint32_t says[4] = {2, 0, 1, 0};
                        node[3 + l] = (uintptr_t)vectors[l];
                        vectors[l][0] = (uintptr_t)entries[l];
                        vectors[l][1] = vectors[l][0] + PFLOCK_ENTRY_BYTES;
                        entries[l][0] = (uintptr_t)room;
                        entries[l][1] = (uintptr_t)doors[l];
                        entries[l][2] = entries[l][1] + PFLOCK_RECORD_BYTES;
                        memcpy(doors[l] + PFLOCK_STATE, says, sizeof(says));
                    }
                    memcpy(player + PFLOCK_MEMORY, &memory, 8);
                    pslots[2].player = player;
                    char row[JOIN_LOOK_PIECE];
                    assert(join_look_door(row, sizeof(row), 2, 0, room, doors[0]) > 0 &&
                           !strcmp(row, " 2:0:4d:0:2:0:1:0:0000000000000000:0000000000000000"));
                    assert(!join_look_door(row, sizeof(row), 1, 0, room, doors[0]));
                    memset(&join_look, 0, sizeof(join_look));
                    join_look_doors(901);
                    assert(join_look.doors == 2);
                    doors[0][PFLOCK_STATE] = 4; /* it has closed */
                    assert(join_look_door(row, sizeof(row), 1, 1, room, doors[0]) > 0);
                    assert(!join_look_door(row, sizeof(row), 1, 1, room, doors[1]));
                    vectors[1][1] = 0; /* not a list */
                    memset(&join_look, 0, sizeof(join_look));
                    join_look_doors(902);
                    assert(join_look.doors == 1);
                    pslots[2].player = had;
                }
                { /* the guns: one without a controller of ours has no piece */
                    uint64_t *const had = join_look_at.guns, none[2] = {1, 0};
                    char piece[JOIN_LOOK_PIECE];
                    memset(&join_look, 0, sizeof(join_look));
                    assert(!join_look_gun(piece, sizeof(piece), 0));
                    join_look_at.guns = none;
                    join_look_gun_rows(901);
                    assert(!join_look.guns);
                    join_look_at.guns = had;
                }
                join_look_rows(903);
                assert(!join_look_at.until && !bullet_look_on);
                bullet_look(NULL); /* off: not even looked at */
                assert(!bullet_looks_n);
                SetEnvironmentVariableA("X4MP_JOIN_LOOK", NULL);
                free(join_look_scripts);
                join_look_scripts = NULL;
                free(join_look_at.guns);
                join_look_at.guns = NULL;
                free(join_look_at.bodies);
                join_look_at.bodies = NULL;
            }
            /* The big ships' attacks: the distance the ship keeps is the turrets' range on the session (X4
             * answered long ago) and still the constructor's 2,000 on a fresh load. All five are carried, so
             * strict admits them and the joiner's ship keeps the session's distance. */
            {
                static const uint32_t big[5] = {0x2c4f3c0u, 0x2c4ec38u, 0x2c4eb70u, 0x2c4eaa8u, 0x2c4ee80u};
                for (unsigned k = 0; k < 5; k++) {
                    const unsigned at = k == 4 ? 0x80u : 0x18u; /* BigFight's lies behind Dogfight1's fields */
                    const float range = 6150.0f, fresh = 2000.0f;
                    TJ_STEER_WORLDS();
                    for (unsigned side = 0; side < 2; side++) {
                        *(void **)beh[side][0] = X4P(big[k]);
                        memcpy(beh[side][0] + at, side ? &fresh : &range, 4);
                        beh[side][0][at + 4] = (unsigned char)!side;
                    }
                    TJ_FLIGHT_CAPTURE(f);
                    assert(!f.steer[0].flags && f.steer[0].behaviour[0] == big[k] &&
                           join_steer_shape(f.flight, 1, f.steer, 1, f.steerpt, 1));
                    tw_tables_reset(1);
                    tw_admit(&tw_joiner, &f, JOIN_STRICT);
                    assert(join_admit_world() && join_rx.steer_applied == 1 && !join_rx.steer_other);
                    float kept;
                    memcpy(&kept, beh[1][0] + at, 4);
                    assert(kept == range && beh[1][0][at + 4] == 1 &&
                           !memcmp(beh[1][0] + 0x10, beh[0][0] + 0x10, 2) &&
                           beh[1][0][at + 5] == bbefore[1][0][at + 5]); /* the byte behind: the joiner's own */
                    join_tables_free(&f);
                    join_t1_reset();
                }
            }
            /* Every kind X4's factory makes (a late join of 24 Dec: one ship of 530,667 objects flew an evasive loop
             * and the joiner's load had begun it anew): each kind once, its fields in order and within the record.
             * The session's go into the joiner's behaviour, every other byte stays the joiner's, strict admits. */
            for (unsigned k = 0; k < JOIN_STEER_NCLASSES; k++) {
                const join_steer_class *kind = &join_steer_classes[k];
                const int pilot = kind->vtable == JOIN_STEER_AUTOPILOT;
                assert(join_steer_class_of(kind->vtable) == (int)k && kind->n && kind->r[0].at == 0x10 &&
                       join_steer_bytes(kind->r, kind->n) <= JOIN_STEER_STATE);
                for (unsigned i = 1; i < kind->n; i++) {
                    assert(kind->r[i].at >= kind->r[i - 1].at + kind->r[i - 1].len);
                }
                TJ_STEER_WORLDS();
                *(void **)beh[0][0] = X4P(kind->vtable);
                *(void **)beh[1][0] = X4P(kind->vtable);
                if (pilot) {
                    memcpy(beh[0][0] + JOIN_STEER_AUTOPILOT_TARGET, &tw_session.runtime[TW_CARGO], 8);
                }
                TJ_FLIGHT_CAPTURE(f);
                assert(!f.steer[0].flags && f.steer[0].behaviour[0] == kind->vtable &&
                       join_steer_shape(f.flight, 1, f.steer, 1, f.steerpt, 1));
                tw_tables_reset(1);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(join_admit_world() && join_rx.steer_applied == 1 && !join_rx.steer_other);
                for (unsigned at = 0x10; at < 0xb0; at++) {
                    if (pilot && at - JOIN_STEER_AUTOPILOT_TARGET < 8u) {
                        continue; /* the runtime ID, below */
                    }
                    const unsigned from = join_steer_place(kind->r, kind->n, at) < 0;
                    assert(beh[1][0][at] == bbefore[from][0][at]);
                }
                assert(!pilot || !memcmp(beh[1][0] + JOIN_STEER_AUTOPILOT_TARGET,
                                         &tw_joiner.runtime[TW_CARGO], 8));
                join_tables_free(&f);
                join_t1_reset();
            }
            /* What no constructor sets is the memory's until the first step: carried as zeros, or two savers
             * would not agree; afterwards as it is. */
            {
                static const struct {
                    uint32_t vtable, at, fresh, unset, n;
                } raw[4] = {{JOIN_STEER_HALF_LOOP, 0x18, 0, 0x1c, 8},
                            {JOIN_STEER_FULL_LOOP, 0x18, 0, 0x1c, 8},
                            {JOIN_STEER_OBSERVE, 0x30, JOIN_STEER_OBSERVE_FRESH, 0x20, 12},
                            {JOIN_STEER_CRAZY_IVAN, 0x18, 0, 0x40, 12}};
                for (unsigned k = 0; k < 8; k++) {
                    const uint32_t vtable = raw[k / 2].vtable, word = k % 2 ? 1u : raw[k / 2].fresh;
                    const join_steer_class *kind = &join_steer_classes[join_steer_class_of(vtable)];
                    const int at = join_steer_place(kind->r, kind->n, raw[k / 2].unset);
                    TJ_STEER_WORLDS();
                    *(void **)beh[0][0] = X4P(vtable);
                    memcpy(beh[0][0] + raw[k / 2].at, &word, 4);
                    TJ_FLIGHT_CAPTURE(f);
                    assert(k % 2 ? !memcmp(f.steer[0].state[0] + at, bbefore[0][0] + raw[k / 2].unset,
                                           raw[k / 2].n)
                                 : join_steer_zero(f.steer[0].state[0] + at, raw[k / 2].n));
                    join_tables_free(&f);
                    join_t1_reset();
                }
            }
            /* The autopilot still has another object's box: X4 looks the target up again in the next step, on
             * the joiner too. */
            {
                const uint64_t old = 0x7777, none = 0;
                TJ_STEER_WORLDS();
                *(void **)beh[0][0] = X4P(JOIN_STEER_AUTOPILOT);
                *(void **)beh[1][0] = X4P(JOIN_STEER_AUTOPILOT);
                memcpy(beh[0][0] + JOIN_STEER_AUTOPILOT_TARGET, &old, 8);
                TJ_FLIGHT_CAPTURE(f);
                tw_tables_reset(1);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(join_admit_world() && !join_rx.steer_other &&
                       !memcmp(beh[1][0] + JOIN_STEER_AUTOPILOT_TARGET, &none, 8));
                join_tables_free(&f);
                join_t1_reset();
            }
            /* The target without a portable ID: the record flags it, the joiner keeps its IDs (the rest
             * written); strict refuses. */
            TJ_STEER_WORLDS();
            {
                uint64_t none = 0x7777;
                memcpy(model[0] + JOIN_STEER_IDS_AT0, &none, 8);
            }
            TJ_FLIGHT_CAPTURE(f);
            assert(f.steer[0].flags == 1u && !f.steer[0].ref[0] && f.steer[0].ref[1] == 0x2005);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.steer_unmapped == 1 && join_rx.steer_fixed == 1 &&
                   !*(uint64_t *)(model[1] + JOIN_STEER_IDS_AT0) && model[1][0x330] == before[0][0x330] &&
                   model[1][0x33c] == before[0][0x33c]); /* the rest written */
            tw_admit(&tw_joiner, &f, JOIN_STRICT);
            assert(!join_admit_world() && !strcmp(join_rx.detail, "world:steer_unmapped"));
            join_tables_free(&f);
            join_t1_reset();
            /* Another model kind on the joiner: FLIGHT's kind and STEER's, nothing written. */
            TJ_STEER_WORLDS();
            TJ_FLIGHT_CAPTURE(f);
            *(void **)model[1] = X4P(JOIN_FLIGHT_LINEAR);
            tw_tables_reset(1);
            tw_admit(&tw_joiner, &f, JOIN_REPORT);
            assert(join_admit_world() && join_rx.flight_kind == 1 && join_rx.steer_kind == 1 &&
                   !join_rx.steer_applied && model[1][0x33c] == before[1][0x33c]);
            {
                int row = 0;
                for (unsigned i = 0; i < join_rx.nrows; i++) {
                    row |= strstr(join_rx.rows[i],
                                  "steer side=joiner id=0000000000002001 why=kind kind=2c4e9c8/2c4f610") !=
                           NULL;
                }
                assert(row);
            }
            join_tables_free(&f);
            join_t1_reset();
            /* Version 10, SOLVER (j1-27: ten steering models with every carried byte equal still differed at
             * T+1: they fly through the Agent's motion solver, which no save holds): the session's solver
             * with its own bytes, a pointer into itself and a vtable; the joiner's Agent has none, the
             * engine's preparation (synthetic here) makes one with other bytes. The admission writes every
             * byte and makes the pointers this object's and this image's; again: nothing written, none
             * created. */
            {
                static __attribute__((aligned(16))) unsigned char so[2][JOIN_SOLVER_BYTES];
#define TJ_SOLVER_WORLDS()                                                  \
    do {                                                                    \
        TJ_STEER_WORLDS();                                                  \
        tj_solver_fresh = so[1];                                            \
        for (unsigned side = 0; side < 2; side++)                           \
            for (unsigned i = 0; i < JOIN_SOLVER_BYTES; i++)                \
                so[side][i] = (unsigned char)(i * 13u + (side ? 71u : 3u)); \
        for (unsigned k = 0; k < 2u * TJ_SOLVER_LISTS; k++)                 \
            memset(so[k % 2u] + tj_solver_list(k / 2u), 0, 24);             \
        *(uintptr_t *)(so[0] + 0x16a0) = (uintptr_t)so[0] + 0x3e8;          \
        *(uintptr_t *)(so[0] + 0x6a00) = (uintptr_t)X4P(0x2c1f0f8);         \
        *(uintptr_t *)(so[1] + 0x16a0) = (uintptr_t)so[1] + 0x3e8;          \
        *(uintptr_t *)(so[1] + 0x6a00) = (uintptr_t)X4P(0x2c1f0f8);         \
        *(unsigned char **)(tw_session.agent + JOIN_AGENT_SOLVER) = so[0];  \
        *(unsigned char **)(tw_joiner.agent + JOIN_AGENT_SOLVER) = NULL;    \
    } while (0)
                join_solver_prepare_fn prepare = join_solver_prepare;
                join_solver_prepare = tj_solver_prepare;
                TJ_SOLVER_WORLDS();
                TJ_FLIGHT_CAPTURE(f);
                {
                    const join_solver_rec *s = &f.solver[0];
                    uint64_t q;
                    assert(f.nsolver == 1 && s->portable == 0x2001 && s->flags == JOIN_SOLVER_ACTIVE &&
                           s->kind == JOIN_STEER_VTABLE && s->pointers == 2 && !s->reserved);
                    assert(s->pointer[0] == ((0x16a0u / 8u) << 1) &&
                           s->pointer[1] == ((0x6a00u / 8u) << 1 | 1u) && !s->pointer[2] &&
                           join_solver_shape(s, 1));
                    memcpy(&q, s->data + 0x16a0, 8);
                    assert(q == 0x3e8);
                    memcpy(&q, s->data + 0x6a00, 8);
                    assert(q == 0x2c1f0f8);
                    assert(s->data[0x10] == so[0][0x10] && join_t1x.n == 1 && join_t1x.portable[0] == 0x2001);
                }
                {
                    join_buf b = {0};
                    join_tables r10;
                    const char *why;
                    assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r10, &why) &&
                           r10.nsolver == 1 && !memcmp(r10.solver, f.solver, sizeof(*f.solver)));
                    join_tables_free(&r10);
                    free(b.data);
                }
                {
                    unsigned char a[16], c[16];
                    assert(join_portable(&f, a));
                    f.solver[0].data[0x10] ^= 1;
                    assert(join_portable(&f, c) && !memcmp(a, c, 16));
                    f.solver[0].data[0x10] ^= 1;
                    f.solver[0].kind ^= 1;
                    assert(join_portable(&f, c) && memcmp(a, c, 16));
                    f.solver[0].kind ^= 1;
                }
                join_t1_reset();
                tw_tables_reset(1);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(join_admit_world());
                assert(join_rx.solver_applied == 1 && join_rx.solver_fixed == 1 &&
                       join_rx.solver_created == 1 && !join_rx.solver_missing && !join_rx.solver_shape &&
                       !join_rx.solver_kind);
                assert(*(unsigned char **)(tw_joiner.agent + JOIN_AGENT_SOLVER) == so[1]);
                for (unsigned i = 0; i < JOIN_SOLVER_BYTES; i += 8) {
                    if (i == 0x16a0) {
                        assert(*(uintptr_t *)(so[1] + i) == (uintptr_t)so[1] + 0x3e8);
                    } else if (i == 0x6a00) {
                        assert(*(uintptr_t *)(so[1] + i) == (uintptr_t)X4P(0x2c1f0f8));
                    } else {
                        assert(!memcmp(so[1] + i, so[0] + i, 8));
                    }
                }
                {
                    char status[8192];
                    assert(join_status(status, sizeof(status)) && strstr(status, " solver=1:1:1:0:0:0"));
                }
                /* The rows of T+1 name the model's wanted velocities, its avoidance cache and the solver's
                 * clock. */
                {
                    assert(join_t1x.n == 1 && join_t1x.runtime[0] == tw_joiner.runtime[TW_SHIP]);
                    join_t1_arm(633);
                    join_t1_probe(633, 0.0);
                    assert(!join_t1x_row(1));
                    join_t1_probe(634, 0.0);
                    const char *row = join_t1x_row(1);
                    char want[80];
                    snprintf(want, sizeof(want),
                             "id=%016llx kind=%x solver=1 rem=", (unsigned long long)0x2001,
                             JOIN_STEER_VTABLE);
                    assert(row && strstr(row, want) && strstr(row, " contacts=0 state=0 want=") &&
                           !join_t1x_row(2));
                    join_t1_reset();
                }
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(join_admit_world() && join_rx.solver_applied == 1 && !join_rx.solver_fixed &&
                       !join_rx.solver_created);
                join_t1_reset();
                /* Version 12 (j1-41): the session's vector begin (an address of its memory) rides as
                 * JOIN_SOLVER_HEAP and the joiner keeps its own value there; an int pair that only looks like
                 * an address (0, 0x7a) is written. A version 11 package keeps the joiner's own for both. */
                {
                    const uint64_t vec = 0x00007ff012345670ull, pair = 0x0000007a00000000ull;
                    int (*mapped)(uint64_t) = join_mapped;
                    join_mapped = tj_solver_mapped;
                    tj_solver_cell = (uintptr_t)vec;
                    join_tables h;
                    TJ_SOLVER_WORLDS();
                    memcpy(so[0] + 0x81c8, &vec, 8);
                    memcpy(so[0] + 0x81e8, &pair, 8);
                    TJ_FLIGHT_CAPTURE(h);
                    uint64_t q, own[2];
                    memcpy(&q, h.solver[0].data + 0x81c8, 8);
                    assert(q == JOIN_SOLVER_HEAP && join_cap.solver_mapped == 1);
                    memcpy(&q, h.solver[0].data + 0x81e8, 8);
                    assert(q == pair);
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) && strstr(status, " solver_mapped=1"));
                    }
                    memcpy(&own[0], so[1] + 0x81c8, 8);
                    memcpy(&own[1], so[1] + 0x81e8, 8);
                    join_t1_reset();
                    tw_tables_reset(1);
                    tw_admit(&tw_joiner, &h, JOIN_STRICT);
                    assert(join_admit_world() && join_rx.solver_heap == TJ_SOLVER_LIST_WORDS);
                    memcpy(&q, so[1] + 0x81c8, 8);
                    assert(q == own[0]);
                    memcpy(&q, so[1] + 0x81e8, 8);
                    assert(q == pair);
                    /* version 11 (the session's raw address again): both kept, the old test */
                    memcpy(so[1] + 0x81c8, &own[0], 8);
                    memcpy(so[1] + 0x81e8, &own[1], 8);
                    *(unsigned char **)(tw_joiner.agent + JOIN_AGENT_SOLVER) = NULL;
                    h.version = 11;
                    memcpy(h.solver[0].data + 0x81c8, &vec, 8);
                    join_t1_reset();
                    tw_tables_reset(1);
                    tw_admit(&tw_joiner, &h, JOIN_REPORT);
                    assert(join_admit_world() && join_rx.solver_heap == 2);
                    memcpy(&q, so[1] + 0x81c8, 8);
                    assert(q == own[0]);
                    memcpy(&q, so[1] + 0x81e8, 8);
                    assert(q == own[1]);
                    join_mapped = mapped;
                    join_tables_free(&h);
                    join_t1_reset();
                }
                /* A pair of turn counters or packed flags is a number even where memory lies at that address:
                 * it is written over the joiner's own. In an axis list the same word is an address. */
                {
                    static const struct {
                        uint32_t at;
                        uint64_t word;
                        int number;
                    } row[] = {
                            {0x20, 0x0000000100000000ull, 1},    {0x2c0, 0x0000010100000000ull, 1},
                            {0x8e98, 0x0000000200000000ull, 1},  {0x15168, 0x0000000300000000ull, 1},
                            {0x81c8, 0x0000000300000000ull, 0},  {0x8d68, 0x0000000100000000ull, 0},
                            {0xcfc8, 0x0000000300000000ull, 0},  {0xdb68, 0x0000000100000000ull, 0},
                            {0x4d30, 0x0000000200000000ull, 0},  {0x186c8, 0x0000000100000000ull, 0},
                            {0x14e88, 0x0000000200000000ull, 0}, {0x15028, 0x0000000200000000ull, 0},
                            {0x8e98, 0x0000000200010000ull, 0},  {0x8e98, 0x00007ff000000100ull, 1},
                            {0x8e98, 0x00007ff012345670ull, 0}};
                    int (*mapped)(uint64_t) = join_mapped;
                    join_mapped = tj_solver_mapped;
                    for (unsigned n = 0; n < sizeof(row) / sizeof(*row); n++) {
                        join_tables h;
                        uint64_t q, own;
                        tj_solver_cell = (uintptr_t)row[n].word;
                        TJ_SOLVER_WORLDS();
                        memcpy(so[0] + row[n].at, &row[n].word, 8);
                        memcpy(&own, so[1] + row[n].at, 8);
                        TJ_FLIGHT_CAPTURE(h);
                        memcpy(&q, h.solver[0].data + row[n].at, 8);
                        assert(q == (row[n].number ? row[n].word : JOIN_SOLVER_HEAP) &&
                               join_cap.solver_mapped == (row[n].number ? 0u : 1u));
                        join_t1_reset();
                        tw_tables_reset(1);
                        tw_admit(&tw_joiner, &h, JOIN_STRICT);
                        assert(join_admit_world() &&
                               join_rx.solver_heap ==
                                       TJ_SOLVER_LIST_WORDS + !(row[n].number || tj_solver_listed(row[n].at)));
                        memcpy(&q, so[1] + row[n].at, 8);
                        assert(q == (row[n].number ? row[n].word : own));
                        join_tables_free(&h);
                        join_t1_reset();
                    }
                    join_mapped = mapped;
                }
                /* A list is each PC's own: where the session has none, or what is no address of its own, the joiner keeps
                 * the one it has. It was overwritten, and no two sums of such a ship were the same. */
                {
                    join_tables h;
                    unsigned char own[24];
                    TJ_SOLVER_WORLDS();
                    memset(so[0] + 0x14e78, 0x5a, 8);
                    memset(so[1] + 0x14e78, 0x77, 24);
                    memset(so[1] + 0xd178, 0x66, 24);
                    memset(so[0] + 0x81d8, 0x5a, 8); /* a capacity that looks like no address, the joiner has no list */
                    memcpy(own, so[1] + 0x14e78, 24);
                    TJ_FLIGHT_CAPTURE(h);
                    for (unsigned k = 0; k < TJ_SOLVER_LISTS; k++) {
                        for (unsigned w = 0; w < 24u; w += 8u) {
                            uint64_t q;
                            memcpy(&q, h.solver[0].data + tj_solver_list(k) + w, 8);
                            assert(q == JOIN_SOLVER_HEAP);
                        }
                    }
                    assert(!join_cap.solver_mapped);
                    join_t1_reset();
                    tw_tables_reset(1);
                    tw_admit(&tw_joiner, &h, JOIN_STRICT);
                    assert(join_admit_world() && join_rx.solver_heap == TJ_SOLVER_LIST_WORDS &&
                           !memcmp(own, so[1] + 0x14e78, 24) && so[1][0xd178] == 0x66 && !so[1][0x81d8]);
                    join_tables_free(&h);
                    join_t1_reset();
                }
                /* A Wine saver (vpsproton vp-j1): its heap lies below 4 GiB too. A low vector begin of its
                 * private memory rides as JOIN_SOLVER_HEAP and the joiner keeps its own; a float pair over a
                 * zero high word that is no such address (1.0, 0) is written; a listed qword (the image
                 * pointer +0x6a00, an RVA now) is never taken for an address even where that value is mapped;
                 * nor are packed flag bytes or a 64 KiB-aligned constant. A Windows saver (join_low_heap 0)
                 * lets the low begin ride raw, as before. */
                {
                    const uint64_t low = 0x000000000273fe70ull, one = 0x000000003f800000ull;
                    int (*mapped_low)(uint64_t) = join_mapped_low;
                    const int was = join_low_heap;
                    join_mapped_low = tj_solver_low_mapped;
                    tj_solver_low_cell = (uintptr_t)low;
                    join_low_heap = 1;
                    join_tables h;
                    TJ_SOLVER_WORLDS();
                    memcpy(so[0] + 0x81c8, &low, 8);
                    memcpy(so[0] + 0x81e8, &one, 8);
                    TJ_FLIGHT_CAPTURE(h);
                    uint64_t q, own[2];
                    memcpy(&q, h.solver[0].data + 0x81c8, 8);
                    assert(q == JOIN_SOLVER_HEAP && join_cap.solver_mapped == 1);
                    memcpy(&q, h.solver[0].data + 0x81e8, 8);
                    assert(q == one);
                    memcpy(&q, h.solver[0].data + 0x16a0, 8);
                    assert(q == 0x3e8);
                    memcpy(&own[0], so[1] + 0x81c8, 8);
                    memcpy(&own[1], so[1] + 0x81e8, 8);
                    join_t1_reset();
                    tw_tables_reset(1);
                    tw_admit(&tw_joiner, &h, JOIN_STRICT);
                    assert(join_admit_world() && join_rx.solver_heap == TJ_SOLVER_LIST_WORDS);
                    memcpy(&q, so[1] + 0x81c8, 8);
                    assert(q == own[0]);
                    memcpy(&q, so[1] + 0x81e8, 8);
                    assert(q == one);
                    join_tables_free(&h);
                    join_t1_reset();
                    tj_solver_low_cell = 0x2c1f0f8;
                    TJ_SOLVER_WORLDS();
                    memcpy(so[0] + 0x81c8, &low, 8); /* a listed RVA that is "mapped" */
                    TJ_FLIGHT_CAPTURE(h);
                    memcpy(&q, h.solver[0].data + 0x6a00, 8);
                    assert(q == 0x2c1f0f8 && !join_cap.solver_mapped);
                    join_tables_free(&h);
                    join_t1_reset();
                    {
                        const uint64_t flags =
                                0x0000000001010100ull; /* packed flag bytes and a 64 KiB-aligned constant: values, even where mapped */
                        tj_solver_low_cell = (uintptr_t)flags;
                        TJ_SOLVER_WORLDS();
                        memcpy(so[0] + 0x81e8, &flags, 8);
                        TJ_FLIGHT_CAPTURE(h);
                        memcpy(&q, h.solver[0].data + 0x81e8, 8);
                        assert(q == flags && !join_cap.solver_mapped);
                        join_tables_free(&h);
                        join_t1_reset();
                        tj_solver_low_cell = 0x10000;
                        TJ_SOLVER_WORLDS();
                        q = 0x10000;
                        memcpy(so[0] + 0x81e8, &q, 8);
                        TJ_FLIGHT_CAPTURE(h);
                        memcpy(&q, h.solver[0].data + 0x81e8, 8);
                        assert(q == 0x10000 && !join_cap.solver_mapped);
                        join_tables_free(&h);
                        join_t1_reset();
                    }
                    join_low_heap = 0;
                    tj_solver_low_cell = (uintptr_t)low;
                    TJ_SOLVER_WORLDS();
                    memcpy(so[0] + 0x81e8, &low, 8);
                    TJ_FLIGHT_CAPTURE(h);
                    memcpy(&q, h.solver[0].data + 0x81e8, 8);
                    assert(q == low && !join_cap.solver_mapped);
                    join_tables_free(&h);
                    join_t1_reset();
                    join_mapped_low = mapped_low;
                    join_low_heap = was;
                }
                TJ_SOLVER_WORLDS();
                /* A version 9 package (the same tables): SOLVER is not admitted. */
                f.version = 9;
                tw_admit(&tw_joiner, &f, JOIN_REPORT);
                assert(join_admit_world() && !join_rx.solver_applied);
                f.version = JOIN_PACKAGE_VERSION;
                join_t1_reset();
                /* The preparation gives no solver: counted, nothing else touched; strict refuses it. */
                *(unsigned char **)(tw_joiner.agent + JOIN_AGENT_SOLVER) = NULL;
                tj_solver_fresh = NULL;
                tw_admit(&tw_joiner, &f, JOIN_REPORT);
                assert(join_admit_world() && join_rx.solver_shape == 1 && !join_rx.solver_applied);
                tw_admit(&tw_joiner, &f, JOIN_STRICT);
                assert(!join_admit_world() && !strcmp(join_rx.detail, "world:solver_shape"));
                tj_solver_fresh = so[1];
                /* A record that names a place of X4 the saver's map does not know: refused with its row, no
                 * solver made, none written. */
                {
                    int row = 0;
                    join_t1_reset();
                    f.solver[0].flags |= JOIN_SOLVER_UNKNOWN;
                    f.solver[0].pointers = 0;
                    memset(f.solver[0].pointer, 0, sizeof(f.solver[0].pointer));
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world() && join_rx.solver_shape == 1 && join_rx.solver_unknown == 1 &&
                           !join_rx.solver_created && !join_rx.solver_applied);
                    for (unsigned i = 0; i < join_rx.nrows; i++) {
                        row |= strstr(join_rx.rows[i],
                                      "solver side=joiner id=0000000000002001 why=shape check=place") != NULL;
                    }
                    assert(row);
                }
                join_tables_free(&f);
                join_t1_reset();
                /* Another model class on the joiner: counted, the solver still written. */
                TJ_SOLVER_WORLDS();
                TJ_FLIGHT_CAPTURE(f);
                *(void **)model[1] = X4P(JOIN_FLIGHT_LINEAR);
                tw_admit(&tw_joiner, &f, JOIN_REPORT);
                assert(join_admit_world() && join_rx.solver_kind == 1 && join_rx.solver_applied == 1);
                join_tables_free(&f);
                join_t1_reset();
                /* A record of a ship without a flight model (a player's own, join_capture_flight; here its
                 * kind only): the same kind when the joiner has none either, another one when it has. */
                TJ_SOLVER_WORLDS();
                {
                    void *own;
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.nsolver == 1 && f.nflight == 1);
                    f.solver[0].kind = f.flight[0].kind = JOIN_FLIGHT_NOMODEL;
                    f.flight[0].flags = JOIN_FLIGHT_OTHER;
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world() && join_rx.solver_kind == 1 && join_rx.solver_applied == 1);
                    memcpy(&own, tw_joiner.agent + JOIN_AGENT_MODEL, 8);
                    memset(tw_joiner.agent + JOIN_AGENT_MODEL, 0, 8);
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world() && !join_rx.solver_kind && join_rx.solver_applied == 1);
                    memcpy(tw_joiner.agent + JOIN_AGENT_MODEL, &own, 8);
                }
                join_tables_free(&f);
                join_t1_reset();
                /* A session Agent without a solver: no record. A dormant one under a linear model: no T+1
                 * row; past the cap: counted. */
                TJ_SOLVER_WORLDS();
                *(unsigned char **)(tw_session.agent + JOIN_AGENT_SOLVER) = NULL;
                TJ_FLIGHT_CAPTURE(f);
                assert(!f.nsolver && !join_t1x.n);
                join_tables_free(&f);
                join_t1_reset();
                {
                    join_tables g;
                    memset(&g, 0, sizeof(g));
                    uint32_t cap = 0;
                    *(unsigned char **)(tw_session.agent + JOIN_AGENT_SOLVER) = so[0];
                    join_solver_dormant = 0;
                    join_cap.solver_over = 0;
                    assert(join_capture_solver(&g, tw_session.agent, tw_session.runtime[TW_SHIP], 0x2001,
                                               JOIN_FLIGHT_LINEAR, &cap) &&
                           g.nsolver == 1 && !g.solver[0].flags && !join_t1x.n);
                    join_solver_dormant = JOIN_SOLVER_DORMANT;
                    assert(join_capture_solver(&g, tw_session.agent, tw_session.runtime[TW_SHIP], 0x2001,
                                               JOIN_FLIGHT_LINEAR, &cap) &&
                           g.nsolver == 1 && join_cap.solver_over == 1);
                    /* More pointers than the list holds: flagged, raw, not applied. */
                    for (unsigned i = 0; i < JOIN_SOLVER_POINTERS + 1u; i++) {
                        *(uintptr_t *)(so[0] + 0x100 + 8u * i) = (uintptr_t)X4P(0x1000u);
                    }
                    assert(join_capture_solver(&g, tw_session.agent, tw_session.runtime[TW_SHIP], 0x2002,
                                               JOIN_STEER_VTABLE, &cap) &&
                           g.nsolver == 2);
                    const join_solver_rec *o = &g.solver[1];
                    assert(o->flags == (JOIN_SOLVER_ACTIVE | JOIN_SOLVER_OVERFLOW) && !o->pointers &&
                           !o->pointer[0] && *(uintptr_t *)(o->data + 0x100) == (uintptr_t)X4P(0x1000u) &&
                           join_solver_shape(o, 1));
                    join_tables_free(&g);
                    join_t1_reset();
                }
                /* The census of the bullets (j1-28/29: none in any zone's children vector): every live
                 * U::Bullet of the component registry, in slot order, keyed by its parent zone (a zone of the
                 * identity table by its portable ID, a temp zone by its runtime ID with the bit). A synthetic
                 * registry: one block of 9 slots; a dead slot, another class, a NULL block. */
                {
                    static __attribute__((aligned(16))) unsigned char bu[3][JOIN_BULLET_BYTES],
                            mo[JOIN_BULLET_MOTION], ma[0x48], tz[0x80];
                    static __attribute__((aligned(16))) unsigned char reg[0x58 + 32 * 8], block[3 * 32];
                    TJ_SOLVER_WORLDS();
                    unsigned char *zone = tw_session.object[TW_MODULE];
                    for (unsigned k = 0; k < 3; k++) {
                        for (unsigned i = 0; i < JOIN_BULLET_BYTES; i++) {
                            bu[k][i] = (unsigned char)(i * 3u + k + 5u);
                        }
                        *(void **)bu[k] = X4P(JOIN_BULLET_VTABLE);
                        memset(bu[k] + 0x60, 0, 8);
                        memset(bu[k] + JOIN_CONTROLLER, 0, 8);
                        memset(bu[k] + JOIN_BULLET_SHOOTER, 0, 8);
                        *(unsigned char **)(bu[k] + JOIN_PARENT) = zone;
                    }
                    *(unsigned char **)(bu[0] + 0x60) = ma;
                    *(unsigned char **)(bu[0] + JOIN_BULLET_SHOOTER) = tw_session.object[TW_SHIP];
                    *(unsigned char **)(bu[0] + JOIN_CONTROLLER) = mo;
                    *(uintptr_t *)(bu[1] + 0x10) = (uintptr_t)bu[1] + 0x20;
                    memset(tz, 0, sizeof(tz));
                    *(void **)tz = X4P(JOIN_ZONE_VTABLE);
                    {
                        uint64_t rid = 0x7777;
                        memcpy(tz + 8, &rid, 8);
                    }
                    *(unsigned char **)(bu[2] + JOIN_PARENT) = tz;
                    memset(ma, 0, sizeof(ma));
                    *(void **)ma = X4P(JOIN_MACRO_VTABLE);
                    memcpy(ma + 0x20, "bullet_x", 8);
                    {
                        uint64_t l = 8, c = 15;
                        memcpy(ma + 0x30, &l, 8);
                        memcpy(ma + 0x38, &c, 8);
                    }
                    for (unsigned i = 0; i < JOIN_BULLET_MOTION; i++) {
                        mo[i] = (unsigned char)(i * 9u + 2u);
                    }
                    *(void **)mo = X4P(JOIN_BULLET_LINEAR);
                    memset(reg, 0, sizeof(reg));
                    memset(block, 0, sizeof(block));
                    *(unsigned char **)(reg + JOIN_REGISTRY_BLOCKS) = block;
                    /* slots: 2 bu[0] live, 3 the cargo bay live, 4 bu[1] live, 5 bu[2] dead (bit 2 clear), 7
                     * bu[2] live; nibbles at bit 16+4e */
                    {
                        void *slot[9] = {0};
                        unsigned nib[9] = {0};
                        slot[2] = bu[0];
                        nib[2] = 5;
                        slot[3] = tw_session.object[TW_CARGO];
                        nib[3] = 5;
                        slot[4] = bu[1];
                        nib[4] = 0xd;
                        slot[5] = bu[2];
                        nib[5] = 1;
                        slot[7] = bu[2];
                        nib[7] = 5;
                        for (unsigned k = 0; k < 3; k++) {
                            uint32_t flags = 0;
                            for (unsigned e = 0; e < 3; e++) {
                                memcpy(block + 32 * k + 8 * e, &slot[3 * k + e], 8);
                                flags |= nib[3 * k + e] << (16 + 4 * e);
                            }
                            memcpy(block + 32 * k + 0x1c, &flags, 4);
                        }
                    }
                    join_bullet_registry = reg;
                    join_bullet_block_slots = 9;
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.nbullet == 3 && join_bullet_shape(f.bullet, 3));
                    const join_bullet_rec *b0 = &f.bullet[0], *b1 = &f.bullet[1], *b2 = &f.bullet[2];
                    assert(b0->zone == tw_portable[TW_MODULE] && b0->shooter == 0x2001 && b0->position == 2 &&
                           !b0->index && !b0->flags && b0->motion_kind == JOIN_BULLET_LINEAR &&
                           !strcmp(b0->macro, "bullet_x") && !memcmp(b0->bullet + 0x20, bu[0] + 0x20, 8) &&
                           b0->motion[8] == mo[8]);
                    {
                        uint64_t q;
                        memcpy(&q, b0->bullet, 8);
                        assert(q == JOIN_BULLET_VTABLE);
                        memcpy(&q, b0->motion, 8);
                        assert(q == JOIN_BULLET_LINEAR);
                    }
                    assert(b1->zone == tw_portable[TW_MODULE] && b1->position == 4 && b1->index == 1 &&
                           !b1->shooter && !b1->macro[0] &&
                           b1->flags ==
                                   (JOIN_BULLET_NO_SHOOTER | JOIN_BULLET_NO_MACRO | JOIN_BULLET_NO_MOTION));
                    {
                        uint64_t q;
                        memcpy(&q, b1->bullet + 0x10, 8);
                        assert(q == 0x20);
                    }
                    assert(b2->zone == (0x7777u | JOIN_BULLET_ZONE_RUNTIME) && b2->position == 7 &&
                           !b2->index);
                    assert(join_cap.bullet_blocks == 1 && join_cap.bullet_live == 4 &&
                           join_cap.bullet_unkeyed == 1 && !join_cap.bullet_fault);
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) && strstr(status, " bullet_walk=1:4:1"));
                    }
                    {
                        join_buf b = {0};
                        join_tables r10;
                        const char *why;
                        assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r10, &why) &&
                               r10.nbullet == 3 && !memcmp(r10.bullet, f.bullet, 3 * sizeof(*f.bullet)));
                        join_tables_free(&r10);
                        free(b.data);
                    }
                    join_tables_free(&f);
                    join_t1_reset();
                    /* The damage clock of a burning shot (p1-3-01, 24 Dec: a beam that last hurt its ship 0.01 s
                     * before the save hurt it again in the joiner's first step). X4 loads every shot with -1.
                     * Two burn in the session, the third does not; then one the joiner has no object for, and a
                     * clock that is no number. */
                    {
                        const double none = -1.0, burn[3] = {4870.8066, -1.0, 4870.7166}, nan = NAN;
                        join_find_fn find = join_world_find;
                        void *map = join_world_map;
                        for (unsigned k = 0; k < 3; k++) {
                            memcpy(bu[k] + 0x288, &burn[k], 8);
                            tj_shot[k] = bu[k];
                        }
                        TJ_FLIGHT_CAPTURE(f);
                        join_world_find = tj_shot_find;
                        join_world_map = tj_shot;
                        for (unsigned pass = 0; pass < 3; pass++) {
                            unsigned char before[JOIN_BULLET_BYTES];
                            for (unsigned k = 0; k < 3; k++) {
                                memcpy(bu[k] + 0x288, &none, 8);
                            }
                            tj_shot[2] = pass == 1 ? NULL : bu[2];
                            if (pass == 2) {
                                memcpy(f.bullet[0].bullet + 0x288, &nan, 8);
                            }
                            memcpy(before, bu[0], sizeof(before));
                            join_admit_bullets(&f);
                            assert(join_bul_paired == 3 && !join_bul_missing && !join_bul_extra);
                            assert(!memcmp(bu[0] + 0x288, pass == 2 ? &none : &burn[0], 8));
                            assert(!memcmp(bu[1] + 0x288, &none, 8));
                            assert(!memcmp(bu[2] + 0x288, pass == 1 ? &none : &burn[2], 8));
                            assert(join_bul_clock == (pass ? 1u : 2u) &&
                                   join_bul_clock_missing == (pass == 1 ? 1u : 0u));
                            /* nothing else of the shot is written */
                            assert(!memcmp(before, bu[0], 0x288) &&
                                   !memcmp(before + 0x290, bu[0] + 0x290, JOIN_BULLET_BYTES - 0x290));
                        }
                        {
                            char status[8192];
                            assert(join_status(status, sizeof(status)) && strstr(status, " bullet_clock=1:0 "));
                        }
                        { /* the session's shots in another order: each finds its own; a fourth like the first
                           * finds none left */
                            join_bullet_rec *more = malloc(4 * sizeof(*more));
                            assert(more);
                            for (unsigned k = 0; k < 3; k++) {
                                memcpy(bu[k] + 0x288, &none, 8);
                                more[k] = f.bullet[2 - k];
                            }
                            memcpy(more[2].bullet + 0x288, &burn[0], 8);
                            more[3] = more[2];
                            free(f.bullet);
                            f.bullet = more;
                            f.nbullet = 4;
                            join_admit_bullets(&f);
                            assert(join_bul_session == 4 && join_bul_paired == 3 && join_bul_missing == 1 &&
                                   !join_bul_extra && join_bul_clock == 2 && !join_bul_clock_missing);
                            assert(!memcmp(bu[0] + 0x288, &burn[0], 8) && !memcmp(bu[1] + 0x288, &none, 8) &&
                                   !memcmp(bu[2] + 0x288, &burn[2], 8));
                        }
                        join_world_find = find;
                        join_world_map = map;
                        join_tables_free(&f);
                        join_t1_reset();
                    }
                    /* The flight (gk1, 24 Dec: a beam burning at T hit player 1's ship on the joiner alone). X4's save
                     * keeps a shot's turn as angles, and of a beam's sweep the start only in name: the loaded beam
                     * sweeps from now on and without an angle. bu[0] flies straight, bu[1] is a beam, bu[2] has no
                     * controller. */
                    {
                        static __attribute__((aligned(16))) unsigned char length[0xd0], sweep[0xa0];
                        unsigned char straight[JOIN_BULLET_MOTION], beam[sizeof(sweep)], outer[sizeof(length)];
                        const double began = 59.4686, loaded = 59.733;
                        const float angle = -0.0125f, none = 0;
                        join_find_fn find = join_world_find;
                        void *map = join_world_map;
                        for (unsigned i = 0; i < sizeof(length); i++) {
                            length[i] = (unsigned char)(i * 5u + 1u);
                        }
                        for (unsigned i = 0; i < sizeof(sweep); i++) {
                            sweep[i] = (unsigned char)(i * 7u + 3u);
                        }
                        void *const stands = X4P(JOIN_BULLET_STATIC);
                        *(void **)length = X4P(JOIN_BULLET_SCALE);
                        *(unsigned char **)(length + JOIN_BULLET_INNER) = sweep;
                        *(void **)sweep = X4P(JOIN_BULLET_SWEEP);
                        memcpy(sweep + 0x60, &began, 8);
                        memcpy(sweep + 0x84, &angle, 4);
                        *(unsigned char **)(bu[1] + JOIN_CONTROLLER) = length;
                        for (unsigned k = 0; k < 3; k++) {
                            tj_shot[k] = bu[k];
                        }
                        TJ_FLIGHT_CAPTURE(f);
                        const join_bullet_rec *r = &f.bullet[1];
                        assert(f.nbullet == 3 && join_bullet_shape(f.bullet, 3));
                        assert(r->motion_kind == JOIN_BULLET_SCALE && (r->flags & JOIN_BULLET_BEAM) &&
                               !(f.bullet[0].flags & JOIN_BULLET_BEAM));
                        assert(!memcmp(r->motion + 0x60, sweep + 0x60, 8) &&
                               !memcmp(r->motion + 0x80, sweep + 0x80, 12) &&
                               !memcmp(r->motion + 0x90, length + 0x60, 8) &&
                               !memcmp(r->motion + 0xa0, length + 0xa8, 8));
                        memcpy(straight, mo, sizeof(straight));
                        memcpy(beam, sweep, sizeof(beam));
                        memcpy(outer, length, sizeof(outer));
                        join_world_find = tj_shot_find;
                        join_world_map = tj_shot;
                        for (unsigned pass = 0; pass < 4; pass++) {
                            /* what the load makes of them: other last bits, a sweep that starts now */
                            mo[0x30] ^= 1u;
                            mo[0x5c] ^= 1u;
                            memcpy(sweep + 0x60, &loaded, 8);
                            memcpy(sweep + 0x84, &none, 4);
                            if (pass == 1) { /* no object for the first */
                                tj_shot[0] = NULL;
                            } else if (pass == 2) { /* another controller around the beam's */
                                *(void **)length = stands;
                            } else if (pass == 3) { /* the joiner's beam has none of its own */
                                *(unsigned char **)(length + JOIN_BULLET_INNER) = NULL;
                            }
                            join_admit_bullets(&f);
                            assert(join_bul_paired == 3 && join_bul_flight == (pass ? 1u : 2u) &&
                                   join_bul_flight_missing == (pass ? 1u : 0u));
                            assert(!memcmp(mo, straight, sizeof(straight)) == (pass != 1));
                            assert(!memcmp(sweep, beam, sizeof(beam)) == (pass < 2));
                            tj_shot[0] = bu[0];
                            memcpy(mo, straight, sizeof(straight));
                            memcpy(sweep, beam, sizeof(beam));
                            memcpy(length, outer, sizeof(outer));
                        }
                        {
                            char status[8192];
                            assert(join_status(status, sizeof(status)) && strstr(status, " bullet_flight=1:1 "));
                        }
                        { /* bu[1] is a railgun's shot: its length grows around one that stands still.
                           * The load leaves the growth's start at 0 and gives the turn other last bits. */
                            const double never = 0;
                            join_tables_free(&f);
                            *(void **)sweep = stands;
                            memcpy(beam, sweep, sizeof(beam));
                            join_world_find = find;
                            TJ_FLIGHT_CAPTURE(f);
                            join_world_find = tj_shot_find;
                            join_world_map = tj_shot;
                            assert(f.nbullet == 3 && join_bullet_shape(f.bullet, 3) &&
                                   !(f.bullet[1].flags & JOIN_BULLET_BEAM));
                            for (unsigned pass = 0; pass < 2; pass++) {
                                memcpy(length + SHOT_GROWTH_START, &never, 8);
                                sweep[SHOT_PLACE + 20u] ^= 1u;
                                sweep[SHOT_PLACE + 56u] ^= 1u;
                                if (pass) { /* a host that does not tell the place */
                                    memset(f.bullet[1].motion + SHOT_REC_PLACE, 0, 48);
                                }
                                join_admit_bullets(&f);
                                assert(join_bul_paired == 3 && !join_bul_flight_missing &&
                                       !memcmp(length, outer, sizeof(outer)));
                                assert(!memcmp(sweep, beam, sizeof(beam)) == !pass);
                            }
                        }
                        /* a package whose straight shot claims a beam's words */
                        f.bullet[0].flags |= JOIN_BULLET_BEAM;
                        assert(!join_bullet_shape(f.bullet, 3));
                        *(unsigned char **)(bu[1] + JOIN_CONTROLLER) = NULL;
                        join_world_find = find;
                        join_world_map = map;
                        join_tables_free(&f);
                        join_t1_reset();
                    }
                    /* A bullet without a parent: counted as a fault, not recorded, the save goes on. */
                    *(unsigned char **)(bu[1] + JOIN_PARENT) = NULL;
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.nbullet == 2 && join_cap.bullet_fault == 1);
                    join_tables_free(&f);
                    join_t1_reset();
                    join_bullet_registry = NULL;
                    join_bullet_block_slots = 1u << 20;
                }
                /* Version 11, the radar (j1-32: the joiner's units new, 262 of 2,638 passive units at T+1): a
                 * synthetic AI::Gravidar per side with the engine's layout (a bucket tree holding the ship's
                 * active unit, another the weapon's passive one; the active sources; one field sector). The
                 * session's unit has contacts (the cargo bay, the module, one destroyed (0xdead, no
                 * component); a second list with the turret), its factor and times; the joiner's is new, the
                 * passive one missing. The capture keys everything by portable ID; the admission writes the
                 * times, rebuilds both lists in the joiner's runtime IDs, sorted, makes the passive unit
                 * through the engine (a stub here), writes the sources and the sector's deadline. */
                {
                    static __attribute__((aligned(16))) unsigned char gw[2][0x6a00], gnode[3][0x30],
                            gunit[2][JOIN_GRAV_BYTES], gpass[2][0x68];
                    static uint64_t gprimary[3], gsecond[1], gsrc[1];
                    static uintptr_t gsectors[4];
                    TJ_SOLVER_WORLDS();
                    unsigned char *sector[2] = {tw_session.object[TW_FULL], tw_joiner.object[TW_FULL]};
                    uintptr_t sector_vt[2];
                    memset(gw, 0, sizeof(gw));
                    memset(gnode, 0, sizeof(gnode));
                    memset(gunit, 0, sizeof(gunit));
                    memset(gpass, 0, sizeof(gpass));
                    for (unsigned side = 0; side < 2; side++) {
                        tw_world *w = side ? &tw_joiner : &tw_session;
                        *(void **)gw[side] = X4P(JOIN_GRAV_WORKER_VT);
                        *(void **)gunit[side] = X4P(JOIN_GRAV_ACTIVE_VT);
                        memcpy(gunit[side] + 8, &w->runtime[TW_SHIP], 8);
                        float factor = side ? 1.0f : 0.5f;
                        memcpy(gunit[side] + 0x44, &factor, 4);
                        double times[3] = {side ? -1.0 : 25.0, side ? -1.0 : 25.7, side ? -1.0 : 22.5};
                        memcpy(gunit[side] + 0xa8, times, 24);
                        uint32_t flags = 3;
                        memcpy(gunit[side] + 0xc4, &flags, 4);
                        memcpy(&sector_vt[side], sector[side], 8);
                        *(void **)sector[side] = X4P(JOIN_GRAV_SECTOR_VT);
                        sector[side][0x442] = 1;
                        double deadline = side ? 0.0 : 12.5;
                        memcpy(sector[side] + 0x448, &deadline, 8);
                    }
                    *(unsigned char **)(gnode[0] + 0x28) = gunit[0];
                    *(unsigned char **)(gw[0] + 0x2890 + 3 * 0x40 + 8) = gnode[0];
                    *(void **)gpass[0] = X4P(JOIN_GRAV_PASSIVE_VT);
                    memcpy(gpass[0] + 8, &tw_session.runtime[TW_WEAPON], 8);
                    {
                        float factor = 0.25f;
                        memcpy(gpass[0] + 0x44, &factor, 4);
                    }
                    *(unsigned char **)(gnode[1] + 0x28) = gpass[0];
                    *(unsigned char **)(gw[0] + 0x2890 + 7 * 0x40 + 8) = gnode[1];
                    gprimary[0] = tw_session.runtime[TW_CARGO];
                    gprimary[1] = tw_session.runtime[TW_MODULE];
                    gprimary[2] = 0xdead;
                    qsort(gprimary, 3, 8, join_u64_cmp);
                    gsecond[0] = tw_session.runtime[TW_TURRET];
                    {
                        uintptr_t v[3] = {(uintptr_t)gprimary, (uintptr_t)(gprimary + 3),
                                          (uintptr_t)(gprimary + 3)};
                        memcpy(gunit[0] + 0x68, v, 24);
                    }
                    {
                        uintptr_t v[3] = {(uintptr_t)gsecond, (uintptr_t)(gsecond + 1),
                                          (uintptr_t)(gsecond + 1)};
                        memcpy(gunit[0] + 0x80, v, 24);
                    }
                    gsrc[0] = (uint64_t)(uintptr_t)tw_session.object[TW_CARGO];
                    {
                        uintptr_t v[3] = {(uintptr_t)gsrc, (uintptr_t)(gsrc + 1), (uintptr_t)(gsrc + 1)};
                        memcpy(gw[0] + 0x48, v, 24);
                    }
                    gsectors[0] = (uintptr_t)sector[0];
                    {
                        uintptr_t v[2] = {(uintptr_t)gsectors, (uintptr_t)(gsectors + 4)};
                        memcpy(gw[0] + 0x68b8, v, 16);
                    }
                    /* version 12: the sector's two zone groups (the module's and the cargo bay's zones), each
                     * other's neighbour on the session, none on the joiner (its load built the lists
                     * otherwise) */
                    static __attribute__((aligned(16))) unsigned char ggrp[2][2][JOIN_GRAVN_GROUP];
                    static uint64_t gnb[2];
                    static uintptr_t jsectors[4];
                    memset(ggrp, 0, sizeof(ggrp));
                    gnb[0] = 1;
                    gnb[1] = 0;
                    for (unsigned side = 0; side < 2; side++) {
                        tw_world *w = side ? &tw_joiner : &tw_session;
                        *(unsigned char **)ggrp[side][0] = w->object[TW_MODULE];
                        *(unsigned char **)ggrp[side][1] = w->object[TW_CARGO];
                    }
                    for (unsigned g = 0; g < 2; g++) {
                        uintptr_t v[3] = {(uintptr_t)&gnb[g], (uintptr_t)(&gnb[g] + 1),
                                          (uintptr_t)(&gnb[g] + 1)};
                        memcpy(ggrp[0][g] + 0x38, v, 24);
                    }
                    gsectors[1] = (uintptr_t)ggrp[0];
                    gsectors[2] = (uintptr_t)(ggrp[0] + 2);
                    memset(jsectors, 0, sizeof(jsectors));
                    jsectors[0] = (uintptr_t)sector[1];
                    jsectors[1] = (uintptr_t)ggrp[1];
                    jsectors[2] = (uintptr_t)(ggrp[1] + 2);
                    {
                        uintptr_t v[2] = {(uintptr_t)jsectors, (uintptr_t)(jsectors + 4)};
                        memcpy(gw[1] + 0x68b8, v, 16);
                    }
                    void *(*grav_alloc)(size_t) = join_flight_alloc;
                    join_flight_alloc = tj_big_alloc;
                    tj_big_allocs = 0;
                    void (*lock)(void *, int) = join_grav_lock;
                    void *(*lookup)(void *, uint64_t) = join_grav_lookup;
                    void *(*passive)(void *, void *) = join_grav_passive_new;
                    join_grav_lock = tj_grav_lock;
                    join_grav_lookup = tj_grav_lookup;
                    join_grav_passive_new = tj_grav_passive;
                    /* version 12, GRAVP (j1-40: the session's scan read older published poses than the
                     * joiner's): the ship's poses, the session's in the current view only, the joiner's in
                     * both (its load published them); every other pose slot empty */
                    static __attribute__((aligned(16))) unsigned char gpose[3][0x40];
                    static uint64_t gslot[2][TW_OBJECTS][2];
                    const uint32_t gcur = join_view_index();
                    for (unsigned side = 0; side < 2; side++) {
                        tw_world *w = side ? &tw_joiner : &tw_session;
                        for (unsigned o = 0; o < TW_OBJECTS; o++) {
                            for (unsigned v = 0; v < 2; v++) {
                                unsigned char *at =
                                        w->object[o] + JOIN_VIEW_SLOTS + v * 0x80u + JOIN_VIEW_POSE;
                                memcpy(&gslot[side][o][v], at, 8);
                                memset(at, 0, 8);
                            }
                        }
                    }
                    for (unsigned i = 0; i < 0x40; i++) {
                        gpose[0][i] = (unsigned char)(i * 7 + 1);
                        gpose[1][i] = (unsigned char)(i * 11 + 2);
                        gpose[2][i] = (unsigned char)(i * 13 + 3);
                    }
                    *(unsigned char **)(tw_session.object[TW_SHIP] + JOIN_VIEW_SLOTS + gcur * 0x80u +
                                        JOIN_VIEW_POSE) = gpose[0];
                    *(unsigned char **)(tw_joiner.object[TW_SHIP] + JOIN_VIEW_SLOTS + gcur * 0x80u +
                                        JOIN_VIEW_POSE) = gpose[1];
                    *(unsigned char **)(tw_joiner.object[TW_SHIP] + JOIN_VIEW_SLOTS + (gcur ^ 1u) * 0x80u +
                                        JOIN_VIEW_POSE) = gpose[2];
                    /* version 12, GRAVQ (j1-42: the pass of T's has_scanned posts wait in the worker's list;
                     * the session delivers them at T+1): the session's list holds a post for the cargo bay's
                     * unit and a node of another kind; the joiner's is empty */
                    static __attribute__((aligned(16))) uint64_t qsent[2][8], qnode[2][8], qevent[3];
                    void (*qcs)(void *, int) = join_gravq_cs;
                    join_gravq_cs = tj_gravq_cs;
                    memset(qsent, 0, sizeof(qsent));
                    memset(qnode, 0, sizeof(qnode));
                    qevent[0] = (uintptr_t)X4P(JOIN_GRAVQ_EVENT_VT);
                    qevent[1] = qevent[2] = 0;
                    qnode[0][0] = (uintptr_t)qnode[1];
                    qnode[0][1] = (uintptr_t)qsent[0];
                    qnode[0][2] = 3;
                    qnode[0][3] = tw_session.runtime[TW_CARGO];
                    qnode[0][4] = (uintptr_t)qevent;
                    qnode[0][5] = 0x403c400000000000ull;
                    qnode[1][0] = (uintptr_t)qsent[0];
                    qnode[1][1] = (uintptr_t)qnode[0];
                    qnode[1][2] = 1;
                    qnode[1][3] = tw_session.runtime[TW_CARGO];
                    qsent[0][0] = (uintptr_t)qnode[0];
                    qsent[0][1] = (uintptr_t)qnode[1];
                    qsent[1][0] = qsent[1][1] = (uintptr_t)qsent[1];
                    for (unsigned side = 0; side < 2; side++) {
                        uint64_t v[2] = {(uintptr_t)qsent[side], side ? 0u : 2u};
                        memcpy(gw[side] + JOIN_GRAVQ_LIST, v, 16);
                        gw[side][AI_SCHED_W_READY] = 1;
                    }
                    join_grav_worker_test = gw[0];
                    tw_named_dead = 0xdead; /* the destroyed contact: by its number, not by the name it had */
                    TJ_FLIGHT_CAPTURE(f);
                    tw_named_dead = 0;
                    assert(f.ngravq == 2 && join_gravq_shape(f.gravq, 2) &&
                           f.gravq[0].portable == tw_portable[TW_CARGO] && f.gravq[0].kind == 3 &&
                           !f.gravq[0].flags && f.gravq[0].event == JOIN_GRAVQ_EVENT_VT &&
                           f.gravq[0].time == 0x403c400000000000ull && f.gravq[1].kind == 1 &&
                           f.gravq[1].flags == JOIN_GRAVQ_OTHER && !join_cap.gravq_busy);
                    assert(f.ngrav == 2 && f.ngravc == 4 && f.ngravs == 2 &&
                           join_grav_shape(f.grav, f.ngrav, f.gravc, f.ngravc, f.gravs, f.ngravs));
                    { /* both views of every radar object up to the sector, sorted; only the ship's current one holds a pose */
                        const join_gravp_rec *g = NULL;
                        uint32_t present = 0;
                        for (uint32_t i = 0; i < f.ngravp; i++) {
                            if (!g && f.gravp[i].portable == 0x2001) {
                                g = &f.gravp[i];
                            }
                            present += f.gravp[i].flags == JOIN_GRAVP_PRESENT;
                        }
                        assert(g && f.ngravp >= 4 && !(f.ngravp & 1u) &&
                               join_gravp_shape(f.gravp, f.ngravp) && present == 1 && !g->rel &&
                               g->flags == JOIN_GRAVP_PRESENT && !memcmp(g->pose, gpose[0], 0x40) &&
                               g[1].portable == 0x2001 && g[1].rel == 1 && !g[1].flags);
                        for (uint32_t i = 0; i < f.ngravp; i++) {
                            assert(f.gravp[i].portable != tw_portable[TW_FULL]); /* the sector: not walked */
                        }
                    }
                    assert(f.ngravn == 2 && join_gravn_shape(f.gravn, f.ngravn) &&
                           f.gravn[0].sector == tw_portable[TW_FULL] &&
                           f.gravn[0].zone == tw_portable[TW_CARGO] &&
                           f.gravn[0].neighbour == tw_portable[TW_MODULE] &&
                           f.gravn[1].zone == tw_portable[TW_MODULE] &&
                           f.gravn[1].neighbour == tw_portable[TW_CARGO]);
                    {
                        const join_grav_rec *a = &f.grav[0], *p = &f.grav[1];
                        float factor;
                        double times[3];
                        assert(a->portable == 0x2001 && a->kind == JOIN_GRAV_ACTIVE_VT &&
                               a->flags == JOIN_GRAV_ACTIVE && a->count[0] == 3 && a->count[1] == 1 &&
                               !a->count[2]);
                        memcpy(&factor, a->unit + 0x44, 4);
                        memcpy(times, a->unit + 0xa8, 24);
                        assert(factor == 0.5f && times[0] == 25.0 && times[2] == 22.5);
                        for (unsigned i = 0; i < 0x40; i++) {
                            assert(!a->unit[i]);
                        }
                        for (unsigned i = 0x68; i < 0xa8; i++) {
                            assert(!a->unit[i]);
                        }
                        assert(p->portable == 0x2002 && p->kind == JOIN_GRAV_PASSIVE_VT && !p->flags &&
                               !p->count[0] && join_cap.grav_passive == 1);
                        uint32_t dead = 0;
                        for (unsigned i = 0; i < 3; i++) {
                            dead += f.gravc[i].flags == JOIN_GRAVC_DEAD &&
                                    f.gravc[i].contact == 0xdead; /* its runtime ID */
                        }
                        assert(dead == 1 && join_cap.grav_dead == 1 && f.gravc[3].list == 1 &&
                               f.gravc[3].contact == 0x2004);
                        assert(f.gravs[0].kind == JOIN_GRAVS_PENDING && f.gravs[0].portable == 0x2003 &&
                               f.gravs[1].kind == JOIN_GRAVS_SECTOR &&
                               f.gravs[1].portable == tw_portable[TW_FULL] &&
                               f.gravs[1].value == 0x4029000000000000ull && !f.gravs[1].flags);
                    }
                    {
                        join_buf b = {0};
                        join_tables r11;
                        const char *why;
                        assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r11, &why) &&
                               r11.ngrav == 2 && r11.ngravc == 4 && r11.ngravs == 2 &&
                               !memcmp(r11.grav, f.grav, 2 * sizeof(*f.grav)));
                        join_tables_free(&r11);
                        free(b.data);
                    }
                    /* The joiner: its unit new, the passive one missing, no sources; the admission (report
                     * mode: the other sections' counts are not this test's) makes it the session's. */
                    tj_grav_world = &tw_joiner;
                    tj_grav_units[0] = gunit[1];
                    tj_grav_units[1] = gpass[1];
                    tj_grav_made = 0;
                    /* native_gate_join_grav_dead: the destroyed contact stays in the joiner's list (no
                     * component of its own either) */
                    join_grav_dead_on = 1;
                    join_grav_worker_test = gw[1];
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world());
                    join_grav_dead_on = 0;
                    assert(join_rx.grav_applied == 2 && join_rx.grav_created == 1 &&
                           join_rx.grav_contacts == 4 && !join_rx.grav_unmapped && join_rx.grav_dead == 1 &&
                           join_rx.grav_buffers == 2 && !join_rx.grav_missing && !join_rx.grav_kind &&
                           !join_rx.grav_shape);
                    {
                        float factor;
                        double times[3];
                        uintptr_t v[3];
                        uint64_t want[3] = {tw_joiner.runtime[TW_CARGO], tw_joiner.runtime[TW_MODULE],
                                            0xdead};
                        memcpy(&factor, gunit[1] + 0x44, 4);
                        memcpy(times, gunit[1] + 0xa8, 24);
                        assert(factor == 0.5f && times[0] == 25.0 && times[1] == 25.7 && times[2] == 22.5);
                        qsort(want, 3, 8, join_u64_cmp);
                        memcpy(v, gunit[1] + 0x68, 24);
                        assert(v[1] - v[0] == 24 && !memcmp((void *)v[0], want, 24));
                        memcpy(v, gunit[1] + 0x80, 24);
                        assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == tw_joiner.runtime[TW_TURRET]);
                        memcpy(&factor, gpass[1] + 0x44, 4);
                        assert(tj_grav_made == 1 && factor == 0.25f);
                        memcpy(v, gw[1] + 0x48, 24);
                        assert(v[1] - v[0] == 8 && *(unsigned char **)v[0] == tw_joiner.object[TW_CARGO]);
                        double deadline;
                        memcpy(&deadline, sector[1] + 0x448, 8);
                        assert(deadline == 12.5 && join_rx.gravs_sectors == 1 && join_rx.gravs_lists == 2);
                    }
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) &&
                               strstr(status, " grav=2:2:0:0:0:4:0:2:1 gravs=2:0:1:2") &&
                               strstr(status, " grav_dead=0:1:1"));
                    }
                    /* GRAVP: the ship's current pose now the session's; its other view's pose (the session
                     * has none) left, counted */
                    assert(!memcmp(gpose[1], gpose[0], 0x40) && join_rx.gravp_fixed == 1 &&
                           join_rx.gravp_extra == 1 && !join_rx.gravp_equal && !join_rx.gravp_missing &&
                           !join_rx.gravp_absent);
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) && strstr(status, " gravp=1:0:0:0:1"));
                    }
                    { /* GRAVQ: the post appended to the joiner's empty list (its runtime ID, this process's vtable), the other node counted */
                        uint64_t *n = (uint64_t *)(uintptr_t)qsent[1][0], *e, size;
                        assert(n != qsent[1] && qsent[1][1] == (uintptr_t)n && n[0] == (uintptr_t)qsent[1] &&
                               n[1] == (uintptr_t)qsent[1] && n[2] == 3 &&
                               n[3] == tw_joiner.runtime[TW_CARGO] && n[5] == 0x403c400000000000ull &&
                               !n[6] && !n[7]);
                        memcpy(&size, gw[1] + JOIN_GRAVQ_LIST + 8, 8);
                        e = (uint64_t *)(uintptr_t)n[4];
                        assert(size == 1 && e && e[0] == (uintptr_t)X4P(JOIN_GRAVQ_EVENT_VT) && !e[1] &&
                               !e[2]);
                        assert(join_rx.gravq_posted == 1 && join_rx.gravq_other == 1 &&
                               !join_rx.gravq_unmapped && !join_rx.gravq_busy && !join_rx.gravq_alloc &&
                               !join_rx.gravq_had);
                        char status[8192];
                        assert(join_status(status, sizeof(status)) &&
                               strstr(status, " gravq=1:0:1:0:0:0 gravq_cap="));
                    }
                    { /* the joiner's groups now each other's neighbours, in its own indices */
                        uintptr_t v[3];
                        memcpy(v, ggrp[1][0] + 0x38, 24);
                        assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == 1);
                        memcpy(v, ggrp[1][1] + 0x38, 24);
                        assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == 0);
                        assert(join_rx.gravn_groups == 2 && join_rx.gravn_fixed == 2 &&
                               !join_rx.gravn_missing && !join_rx.gravn_unfound);
                    }
                    { /* GRAVN extra (opt-in): a third joiner group the session has no record of (the turret's "zone": a zone the joiner's load
                       * grouped before the session added it), its own neighbour list {0}. Off: group 0 gets the session's list {1} alone;
                       * on: {1, 2}, the extra group's own list untouched, counted. Twice: that zone without a key (2, a region cell's)
                       * keeps its place the same way, and no row calls it missing. */
                        static __attribute__((aligned(16))) unsigned char g3[3][JOIN_GRAVN_GROUP];
                        static uint64_t nb3[3][4];
                        static uint64_t bare[2] = {0, 0x9f9f9f}; /* a component's runtime ID, in no table */
                        for (unsigned on = 0; on < 3; on++) {
                            memset(g3, 0, sizeof(g3));
                            memset(nb3, 0, sizeof(nb3));
                            *(unsigned char **)g3[0] = tw_joiner.object[TW_MODULE];
                            *(unsigned char **)g3[1] = tw_joiner.object[TW_CARGO];
                            *(unsigned char **)g3[2] =
                                    on == 2 ? (unsigned char *)bare : tw_joiner.object[TW_TURRET];
                            nb3[2][0] = 0;
                            for (unsigned g = 0; g < 3; g++) {
                                uintptr_t v[3] = {(uintptr_t)nb3[g], (uintptr_t)(nb3[g] + (g == 2 ? 1 : 0)),
                                                  (uintptr_t)(nb3[g] + 4)};
                                memcpy(g3[g] + 0x38, v, 24);
                            }
                            jsectors[1] = (uintptr_t)g3;
                            jsectors[2] = (uintptr_t)(g3 + 3);
                            join_gravn_extra_on = on != 0;
                            join_t1_reset();
                            tw_admit(&tw_joiner, &f, JOIN_REPORT);
                            assert(join_admit_world());
                            uintptr_t v[3];
                            memcpy(v, g3[0] + 0x38, 24);
                            if (on) {
                                assert(v[1] - v[0] == 16 && ((uint64_t *)v[0])[0] == 1 &&
                                       ((uint64_t *)v[0])[1] == 2 && join_gravn_kept == 1);
                            } else {
                                assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == 1 && !join_gravn_kept);
                            }
                            memcpy(v, g3[1] + 0x38, 24);
                            assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == 0);
                            memcpy(v, g3[2] + 0x38, 24);
                            assert(v[1] - v[0] == 8 && *(uint64_t *)v[0] == 0);
                            assert(join_rx.gravn_missing == (on == 2 ? 0 : 1) && join_rx.gravn_groups == 2);
                            if (on) {
                                char status[8192];
                                assert(join_status(status, sizeof(status)) &&
                                       strstr(status, " gravn_kept=1:1 "));
                            }
                        }
                        join_gravn_extra_on = 0;
                        jsectors[1] = (uintptr_t)ggrp[1];
                        jsectors[2] = (uintptr_t)(ggrp[1] + 2);
                        printf("join GRAVN extra: a joiner-only zone group kept in its neighbours' rewritten lists (opt-in), untouched itself PASS\n");
                    }
                    /* Strict: a unit the joiner cannot find refuses. */
                    tj_grav_units[0] = NULL;
                    tw_admit(&tw_joiner, &f, JOIN_STRICT);
                    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:grav_missing"));
                    join_tables_free(&f);
                    join_t1_reset();
                    for (unsigned side = 0; side < 2; side++) {
                        memcpy(sector[side], &sector_vt[side], 8);
                        sector[side][0x442] = 0;
                        memset(sector[side] + 0x448, 0, 8);
                    }
                    for (unsigned side = 0; side < 2; side++) {
                        tw_world *w = side ? &tw_joiner : &tw_session;
                        for (unsigned o = 0; o < TW_OBJECTS; o++) {
                            for (unsigned v = 0; v < 2; v++) {
                                memcpy(w->object[o] + JOIN_VIEW_SLOTS + v * 0x80u + JOIN_VIEW_POSE,
                                       &gslot[side][o][v], 8);
                            }
                        }
                    }
                    join_gravq_cs = qcs;
                    memset(gw, 0, sizeof(gw));
                    join_grav_worker_test = NULL;
                    join_grav_lock = lock;
                    join_grav_lookup = lookup;
                    join_grav_passive_new = passive;
                    join_flight_alloc = grav_alloc;
                }
                /* Version 13, the joiner's JobEngine::Init (j1-56/57/59): from its package load to its
                 * admission the call gets an empty job filter (no initial spawns) in place of none or the
                 * load's own; every call outside that window passes through. */
                {
                    uint64_t (*fn)(void *, void *) = join_jobinit_fn;
                    join_jobinit_fn = tj_jobinit;
                    int ints[2];
                    struct {
                        int *b, *e;
                    } own = {ints, ints + 2};
                    /* a DB of two jobs (the header, a root with a right child; the second has +0x469 set) */
                    static __attribute__((aligned(16))) unsigned char db[0x40], node[2][0x500];
                    memset(db, 0, sizeof(db));
                    memset(node, 0, sizeof(node));
                    *(unsigned char **)(node[0] + 0) = db + 0x10;
                    *(unsigned char **)(node[0] + 0x10) = node[1];
                    *(unsigned char **)(node[1] + 0) = node[0];
                    node[1][0x4b1] = 1;
                    *(unsigned char **)(db + 0x30) = node[0];
                    {
                        uint64_t c = 2;
                        memcpy(db + 0x38, &c, 8);
                    }
                    join_jobdb_test = db;
                    tj_jobinit_flag_seen = &node[1][0x4b1];
                    /* The first job waits for three ships (a root and its two children), two past their time.
                     * Init's updates see none past; one entry goes in between; the others' times come back. */
                    static __attribute__((aligned(16))) unsigned char jstate[0xc0], jend[3][0x40];
                    static const double jtime[3] = {4870.5, 12.0625, 9000.0};
                    memset(jstate, 0, sizeof(jstate));
                    memset(jend, 0, sizeof(jend));
                    {
                        const uint64_t name = 5, three = 3;
                        void *p = jstate;
                        memcpy(node[0] + 0x28, "job_a", 5);
                        memcpy(node[0] + 0x38, &name, 8);
                        memcpy(node[0] + 0x48 + JOIN_JOBS_STATE, &p, 8);
                        for (unsigned k = 0; k < 3u; k++) {
                            const uint64_t ship = 0x10889u + k; /* left, root, right */
                            *(unsigned char **)jend[k] = k == 1u ? jstate + 0x90 : jend[1];
                            memcpy(jend[k] + 0x20, &ship, 8);
                            memcpy(jend[k] + 0x38, &jtime[k], 8);
                            tj_jobend[k] = (double *)(void *)(jend[k] + 0x38);
                        }
                        *(unsigned char **)(jend[1] + 8) = jend[0];
                        *(unsigned char **)(jend[1] + 0x10) = jend[2];
                        *(unsigned char **)(jstate + 0x98) = jend[1];
                        *(unsigned char **)(jstate + 0xb0) = jend[0];
                        memcpy(jstate + 0xb8, &three, 8);
                    }
                    join_t1_reset();
                    memset(&join_rx, 0, sizeof(join_rx));
                    join_rx.t.version = 13;
                    join_rx.loaded = 1;
                    assert(join_job_init(NULL, NULL) == 1 && tj_jobinit_filter == &join_jobinit_none &&
                           !join_jobinit_none.begin && !join_jobinit_none.end);
                    assert(join_job_init(NULL, &own) == 1 &&
                           tj_jobinit_filter == &join_jobinit_none); /* the load's own filter too (j1-59) */
                    assert(join_jobinit_jobs == 2 && join_jobinit_cleared == 2 && !tj_jobinit_flag &&
                           node[1][0x4b1] == 1); /* off in Init, back after */
                    assert(join_jobends_n == 3 && join_jobends_back == 3 && !join_jobends_left);
                    assert(!memcmp(tj_jobend[0], &jtime[0], 8) && !memcmp(tj_jobend[1], &jtime[1], 8) &&
                           !memcmp(tj_jobend[2], &jtime[2], 8));
                    {
                        /* the last entry removed by Init, another ship's put in its place with its own time */
                        const uint64_t other = 0x20000u;
                        const double later = 9999.5;
                        join_jobends(1);
                        memcpy(jend[2] + 0x20, &other, 8);
                        memcpy(tj_jobend[2], &later, 8);
                        join_jobends(0);
                        assert(join_jobends_n == 3 && join_jobends_back == 2);
                        assert(!memcmp(tj_jobend[1], &jtime[1], 8) && !memcmp(tj_jobend[2], &later, 8));
                        char status[8192];
                        assert(join_status(status, sizeof(status)) && strstr(status, " jobends=3:2:0 "));
                    }
                    tj_jobend[0] = NULL;
                    tj_jobinit_flag_seen = NULL;
                    join_rx.admitted = 1;
                    assert(join_job_init(NULL, &own) == 1 && tj_jobinit_filter == &own);
                    join_rx.admitted = 0;
                    join_rx.t.version = 12;
                    assert(join_job_init(NULL, NULL) == 1 && !tj_jobinit_filter);
                    assert(tj_jobinit_n == 4 && join_jobinit_empty == 2 && join_jobinit_calls == 4);
                    assert(join_jobinit_cleared == 2); /* nothing cleared outside the window */
                    { /* behind every load, on every PC: what waits at its shipyard is not active, too */
                        static uint64_t ship[2] = {0, 55}, *waiting[1] = {ship}, active[3] = {11, 55, 22};
                        const uintptr_t w[2] = {(uintptr_t)waiting, (uintptr_t)(waiting + 1)};
                        const uintptr_t v[2] = {(uintptr_t)active, (uintptr_t)(active + 3)};
                        memcpy(jstate + JOIN_JOBS_WAITING, w, 16);
                        memcpy(jstate + JOIN_JOBS_ACTIVE, v, 16);
                        const uint64_t *const n = join_rx.job_ships;
                        join_jobs_once();
                        assert(n[0] == 1u && n[1] == 1u && n[2] == 1u);
                        assert(join_jobs_ships(jstate, JOIN_JOBS_ACTIVE) == 2u && active[1] == 22);
                        join_jobs_once();
                        assert(n[0] == 1u && !n[1] && !n[2] && active[0] == 11);
                    }
                    join_jobdb_test = NULL;
                    join_jobinit_cleared = 0;
                    join_jobinit_fn = fn;
                    join_jobinit_calls = join_jobinit_empty = 0;
                    memset(&join_rx, 0, sizeof(join_rx));
                    join_t1_reset();
                }
                /* The boot event passes held by class (report 1.18): from a version 13 joiner's package load
                 * to its admission the pass's due events of the classes the session had due at T are swapped
                 * for stand-ins and kept; the pass always runs. */
                {
                    void (*fn)(void) = join_bootev_fn;
                    join_bootev_fn = tj_bootev;
                    tj_bootev_n = 0;
                    join_t1_reset();
                    memset(&join_rx, 0, sizeof(join_rx));
                    join_rx.t.version = 13;
                    join_rx.loaded = 1;
                    static join_evqt_rec ev[3];
                    double t = 10.0;
                    memcpy(&join_rx.t.gate.game, &t, 8);
                    ev[0] = (join_evqt_rec){0x2001, 0x2ba7280u, 0x1u, 0, 0, 0};
                    memcpy(&ev[0].time, &t, 8); /* due at T: held */
                    ev[1] = (join_evqt_rec){0x2001, 0x2ac1710u, 0x20du, 1, 0, 0};
                    memcpy(&ev[1].time, &t, 8); /* rebuilt: not held */
                    t = 10.5;
                    ev[2] = (join_evqt_rec){0x2002, 0x2ae9af0u, 0x2u, 0, 0, 0};
                    memcpy(&ev[2].time, &t, 8); /* later: not held */
                    join_rx.t.evqt = ev;
                    join_rx.t.nevqt = 3;
                    join_bootev_classes();
                    assert(join_bootev_nclasses == 1 && join_bootev_class[0] == 0x2ba7280u);
                    {
                        void **s = calloc(1, 0x40);
                        s[0] = (void *)join_bootev_standin_vt;
                        assert(((int (*)(void *))join_bootev_standin_vt[1])(s) == JOIN_BOOTEV_STANDIN_TYPE);
                        ((void (*)(void *, int))join_bootev_standin_vt[0])(s, 1);
                    }
                    static unsigned char hdr[0x40];
                    memset(hdr, 0, sizeof(hdr));
                    join_evq_head_test = hdr; /* an empty schedule */
                    join_boot_events(NULL, NULL);
                    assert(tj_bootev_n == 1 && join_bootev_held == 1 &&
                           join_bootev_n == 0); /* nothing due: nothing kept */
                    join_rx.admitted = 1;
                    join_boot_events(NULL, NULL);
                    assert(tj_bootev_n == 2 && join_bootev_held == 1);
                    join_rx.admitted = 0;
                    join_rx.t.version = 12;
                    join_boot_events(NULL, NULL);
                    assert(tj_bootev_n == 3 && join_bootev_held == 1);
                    join_rx.t.evqt = NULL;
                    join_rx.t.nevqt = 0;
                    join_bootev_nclasses = 0;
                    join_evq_head_test = NULL;
                    join_bootev_fn = fn;
                    join_bootev_calls = join_bootev_held = 0;
                    memset(&join_rx, 0, sizeof(join_rx));
                    join_t1_reset();
                }
                { /* an area's hits waiting at T: two sources, the first with another event and two hits, the second with
                   * another event alone; off, nothing is asked */
                    static uint64_t head[8], node[2][6], source[2][8], queue[2][8], e[4][6], ev[4][4];
                    void (*remove_was)(void *, int, double) = join_evqt_remove;
                    const int hold = join_shape_hold_on;
                    const uint32_t cls[4] = {JOIN_SENSOR_EVENT, 0x2baf650u, JOIN_SENSOR_EVENT, 0x2baf650u};
                    memset(head, 0, sizeof(head));
                    memset(node, 0, sizeof(node));
                    memset(source, 0, sizeof(source));
                    memset(queue, 0, sizeof(queue));
                    memset(e, 0, sizeof(e));
                    memset(ev, 0, sizeof(ev));
                    for (unsigned k = 0; k < 4; k++) {
                        ev[k][0] = (uintptr_t)X4P(cls[k]);
                        e[k][5] = (uintptr_t)ev[k];
                        e[k][0] = (uintptr_t)(k == 0 ? queue[0] : k == 3 ? queue[1] : e[k - 1]);
                        e[k][2] = k < 2 ? (uintptr_t)e[k + 1] : 0; /* each the right child of the one before */
                    }
                    for (unsigned k = 0; k < 2; k++) {
                        queue[k][1] = queue[k][4] = (uintptr_t)e[3 * k];
                        queue[k][5] = k ? 1 : 3;
                        source[k][4] = (uintptr_t)queue[k];
                        node[k][5] = (uintptr_t)source[k];
                        node[k][0] = (uintptr_t)(k ? node[0] : head);
                    }
                    node[0][2] = (uintptr_t)node[1];
                    head[0] = head[3] = (uintptr_t)node[0];
                    head[4] = 2;
                    join_evq_head_test = (unsigned char *)head;
                    join_evqt_remove = tj_evqt_remove;
                    tj_evqt_rms = 0;
                    join_shape_hold_on = 0;
                    join_sensors_forget(700);
                    assert(!tj_evqt_rms);
                    join_shape_hold_on = 1;
                    join_sensors_forget(700);
                    assert(tj_evqt_rms == 1 && tj_evqt_rm_src[0] == (void *)source[0] &&
                           tj_evqt_rm_type[0] == JOIN_SENSOR_TYPE && join_sensor_sources == 1 &&
                           join_sensor_events == 2 && !join_sensor_left);
                    head[4] = 0; /* no source waits */
                    join_sensors_forget(701);
                    assert(tj_evqt_rms == 1 && !join_sensor_sources && !join_sensor_events);
                    join_shape_hold_on = hold;
                    join_evqt_remove = remove_was;
                    join_evq_head_test = NULL;
                    tj_evqt_rms = 0;
                }
                /* Version 13, EVQT (j1-50: the joiner's own UpdateEngineParametersEvents up to 8 s from the
                 * session's): the session's ship waits for an UpdateEngineParametersEvent at 30.25 and an
                 * UpdateTradeOffersEvent at 31.5 (its tree: the first the root, the second its right child;
                 * the schedule: one node); the joiner's ship for its own UpdateEngineParametersEvent at 33.
                 * The capture keys both; the admission removes the joiner's of that type and posts the
                 * session's two at their times. */
                {
                    static uint64_t g[2][8], q[2][8], node[2][6], e[3][6], ev[3][3];
                    unsigned char *ship[2] = {tw_session.object[TW_SHIP], tw_joiner.object[TW_SHIP]};
                    uint64_t keep[2];
                    memset(g, 0, sizeof(g));
                    memset(q, 0, sizeof(q));
                    memset(node, 0, sizeof(node));
                    memset(e, 0, sizeof(e));
                    memset(ev, 0, sizeof(ev));
                    for (unsigned side = 0; side < 2; side++) {
                        memcpy(&keep[side], ship[side] + 0x20, 8);
                        uint64_t qa = (uintptr_t)q[side];
                        memcpy(ship[side] + 0x20, &qa, 8);
                    }
                    ev[0][0] = (uintptr_t)X4P(0x2baf650u);
                    ev[1][0] = (uintptr_t)X4P(0x2ac17b8u);
                    ev[2][0] = (uintptr_t)X4P(0x2baf650u);
                    double t;
                    /* the session: q[0] root e[0] (30.25) with right child e[1] (31.5) */
                    e[0][0] = (uintptr_t)q[0];
                    e[0][2] = (uintptr_t)e[1];
                    t = 30.25;
                    memcpy(&e[0][4], &t, 8);
                    e[0][5] = (uintptr_t)ev[0];
                    e[1][0] = (uintptr_t)e[0];
                    t = 31.5;
                    memcpy(&e[1][4], &t, 8);
                    e[1][5] = (uintptr_t)ev[1];
                    q[0][1] = (uintptr_t)e[0];
                    q[0][4] = (uintptr_t)e[0];
                    q[0][5] = 2;
                    /* the joiner: q[1] root e[2] (33) */
                    e[2][0] = (uintptr_t)q[1];
                    t = 33.0;
                    memcpy(&e[2][4], &t, 8);
                    e[2][5] = (uintptr_t)ev[2];
                    q[1][1] = (uintptr_t)e[2];
                    q[1][4] = (uintptr_t)e[2];
                    q[1][5] = 1;
                    for (unsigned side = 0; side < 2; side++) {
                        node[side][0] = (uintptr_t)g[side];
                        t = side ? 33.0 : 30.25;
                        memcpy(&node[side][4], &t, 8);
                        node[side][5] = (uintptr_t)ship[side];
                        g[side][0] = (uintptr_t)node[side];
                        g[side][3] = (uintptr_t)node[side];
                        g[side][4] = 1;
                    }
                    uint32_t (*type)(uint32_t) = join_evqt_type;
                    join_evqt_type = tj_evqt_type;
                    join_tables f;
                    join_evq_head_test = (unsigned char *)g[0];
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.nevqt == 2 && join_evqt_shape(f.evqt, 2) && f.evqt[0].portable == 0x2001 &&
                           f.evqt[0].cls == 0x2ac17b8u && f.evqt[0].type == 0x215u && f.evqt[0].index == 1 &&
                           f.evqt[1].cls == 0x2baf650u && f.evqt[1].type == 0x20fu && !f.evqt[1].index &&
                           !f.evqt[1].flags);
                    {
                        double a, b2;
                        memcpy(&a, &f.evqt[0].time, 8);
                        memcpy(&b2, &f.evqt[1].time, 8);
                        assert(a == 31.5 && b2 == 30.25);
                    }
                    void (*rm)(void *, int, double) = join_evqt_remove;
                    void (*post)(void *, void *, double, char) = join_evqt_post;
                    join_evqt_remove = tj_evqt_remove;
                    join_evqt_post = tj_evqt_post;
                    tj_evqt_rms = tj_evqt_posts = 0;
                    void *(*alloc)(size_t) = join_flight_alloc;
                    join_flight_alloc = tj_big_alloc;
                    tj_big_allocs = 0;
                    join_evq_head_test = (unsigned char *)g[1];
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world());
                    assert(tj_evqt_rms == 1 && tj_evqt_rm_src[0] == ship[1] && tj_evqt_rm_type[0] == 0x20f &&
                           join_rx.evqt_removed == 1);
                    assert(tj_evqt_posts == 2 && join_rx.evqt_posted == 2 && !join_rx.evqt_missing &&
                           !join_rx.evqt_other && !join_rx.evqt_alloc);
                    assert(tj_evqt_post_src[0] == ship[1] &&
                           tj_evqt_post_ev[0][0] == (uintptr_t)X4P(0x2ac17b8u) && tj_evqt_post_t[0] == 31.5 &&
                           !tj_evqt_post_ev[0][1] && !tj_evqt_post_ev[0][2] &&
                           tj_evqt_post_ev[1][0] == (uintptr_t)X4P(0x2baf650u) && tj_evqt_post_t[1] == 30.25);
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) && strstr(status, " evqt=1:2:0:0:0 "));
                    }
                    /* a source by its runtime ID (RUNTIME) is a shape; RUNTIME with UNMAPPED, or UNMAPPED
                     * with an ID, is not */
                    {
                        join_evqt_rec v[2];
                        memset(v, 0, sizeof(v));
                        v[0].portable = 0x6d9f0u;
                        v[0].flags = JOIN_EVQT_RUNTIME;
                        v[0].cls = 0x2a36518u;
                        assert(join_evqt_shape(v, 1));
                        v[0].flags = JOIN_EVQT_RUNTIME | JOIN_EVQT_UNMAPPED;
                        assert(!join_evqt_shape(v, 1));
                        v[0].flags = JOIN_EVQT_UNMAPPED;
                        assert(!join_evqt_shape(v, 1));
                        v[0].portable = 0;
                        assert(join_evqt_shape(v, 1));
                    }
                    /* the wrecks' kill checks are rebuilt too (every load posts its own an hour on); the
                     * other event classes are not */
                    assert(join_evqt_is_rebuilt(0x2a36518u) && join_evqt_is_rebuilt(0x2ac1710u) &&
                           join_evqt_is_rebuilt(JOIN_TURRET_OFF_EVENT) &&
                           !join_evqt_is_rebuilt(0x2a36519u) && !join_evqt_is_rebuilt(0));
                    assert(join_evqt_source_is_object(ship[1]) &&
                           !join_evqt_source_is_object(NULL)); /* an object's own source; none */
                    {
                        static unsigned char area[0x40];
                        uint64_t rt = 0x7fff1u;
                        memcpy(area + 8, &rt, 8);
                        assert(!join_evqt_source_is_object(area));
                    } /* an area's */
                    join_flight_alloc = alloc;
                    join_evqt_remove = rm;
                    join_evqt_post = post;
                    join_evqt_type = type;
                    join_evq_head_test = NULL;
                    for (unsigned side = 0; side < 2; side++) {
                        memcpy(ship[side] + 0x20, &keep[side], 8);
                    }
                    join_tables_free(&f);
                    join_t1_reset();
                }
                /* Version 12, JOBE (j1-45: the joiner's load ran a full job pass, the session's ran at 634
                 * from its cursor): the session's engine (last run 23.25, a heap cursor of 20 bytes), the
                 * joiner's (never run, an empty cursor); the admission writes the time and assigns the cursor
                 * through the engine's std::string assign (a stub here). */
                {
                    static __attribute__((aligned(16))) unsigned char eng[2][0x68];
                    static char heap[32];
                    memset(eng, 0, sizeof(eng));
                    for (unsigned side = 0; side < 2; side++) {
                        *(void **)eng[side] = X4P(JOIN_JOBE_VT);
                    }
                    eng[0][8] = 1;
                    eng[0][9] = 1;
                    {
                        double t = 23.25;
                        memcpy(eng[0] + 0x10, &t, 8);
                    }
                    memcpy(heap, "argon_scout_patrol_s", 20);
                    *(char **)(eng[0] + 0x18) = heap;
                    {
                        uint64_t v[2] = {20, 31};
                        memcpy(eng[0] + 0x28, v, 16);
                    }
                    eng[1][8] = 1;
                    {
                        double t = -1.0;
                        memcpy(eng[1] + 0x10, &t, 8);
                        uint64_t v[2] = {0, 15};
                        memcpy(eng[1] + 0x28, v, 16);
                    }
                    static unsigned char sw;
                    sw = 1;
                    join_jobe_switch_test = &sw;
                    join_tables f;
                    join_jobe_engine_test = eng[0];
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.njobe == 1 && join_jobe_shape(f.jobe, 1) &&
                           f.jobe[0].flags == (JOIN_JOBE_ENABLED | JOIN_JOBE_RUNNING | JOIN_JOBE_GATE) &&
                           f.jobe[0].len == 20 && !memcmp(f.jobe[0].cursor, "argon_scout_patrol_s", 20) &&
                           f.jobe[0].last == 0x4037400000000000ull);
                    void *(*assign)(void *, const char *, size_t) = join_jobe_assign;
                    join_jobe_assign = tj_jobe_assign;
                    /* the joiner's load: every import turns the switch off (Init passes nothing), the
                     * admission turns it back on */
                    /* (the joiner's engine still running from the main menu's game: the hold stops it too) */
                    eng[1][9] = 1;
                    join_jobe_engine_test = eng[1];
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    join_jobe_hold();
                    join_jobe_hold();
                    assert(!sw && !eng[1][9] && join_rx.jobe_held == 0x101);
                    assert(join_admit_world() && sw == 1 && eng[1][8] == 1 && eng[1][9] == 1);
                    double t;
                    memcpy(&t, eng[1] + 0x10, 8);
                    assert(t == 23.25 && join_rx.jobe_applied == 1 && !join_rx.jobe_missing &&
                           join_rx.jobe_prev_last == 0xbff0000000000000ull && !join_rx.jobe_prev_len &&
                           tj_jobe_n == 20 && !memcmp(tj_jobe_text, "argon_scout_patrol_s", 20) &&
                           tj_jobe_at == eng[1] + 0x18);
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) &&
                               strstr(status, " jobe=1:0:bff0000000000000:0:257 "));
                    }
                    join_jobe_engine_test = NULL;
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world() && join_rx.jobe_missing == 1);
                    join_jobe_assign = assign;
                    join_jobe_switch_test = NULL;
                    join_tables_free(&f);
                    join_t1_reset();
                }
                /* Version 12, the spline models (j1-27: the joiner's route empty, the ship brakes): the
                 * session's model with a route of two entries (the first owning a CompositeSpline of one
                 * segment and three pairs, the second none; the deque's offset 6 of a map of 8) and its first
                 * embedded spline holding two segments; the joiner's as the load leaves it. The capture keys
                 * it, the admission rebuilds the route in this process (offset 0, blocks and the spline from
                 * the allocator) and writes the carried bytes. */
                {
                    static __attribute__((aligned(16))) unsigned char sm[2][JOIN_SPLM_BYTES], sblk[2][0x50],
                            scs[0x50], sseg[JOIN_FLIGHT_SEGMENT], eseg[2 * JOIN_FLIGHT_SEGMENT],
                            sload[JOIN_SPLM_BYTES];
                    static uintptr_t smap[8];
                    static uint64_t spairs[3];
                    TJ_SOLVER_WORLDS();
                    unsigned char *agent[2] = {tw_session.agent, tw_joiner.agent}, *saved_model[2];
                    for (unsigned side = 0; side < 2; side++) {
                        unsigned char *m = sm[side];
                        memcpy(&saved_model[side], agent[side] + JOIN_AGENT_MODEL, 8);
                        for (unsigned i = 0; i < JOIN_SPLM_BYTES; i++) {
                            m[i] = side ? 0 : (unsigned char)(i * 11 + 5);
                        }
                        *(void **)m = X4P(JOIN_SPLINE_VTABLE);
                        *(unsigned char **)(m + JOIN_FLIGHT_OWNER) = agent[side];
                        memset(m + 0x70, 0, 0x50);
                        memset(m + 0x428, 0, 0x28);
                        for (unsigned l = 0; l < 2; l++) {
                            memset(m + JOIN_SPLM_EMB0 + l * 0x50 + 0x10, 0, 0x30);
                            *(void **)(m + JOIN_SPLM_EMB0 + l * 0x50) = X4P(JOIN_FLIGHT_SPLINE_VT);
                        }
                        *(unsigned char **)(agent[side] + JOIN_AGENT_MODEL) = m;
                    }
                    /* the session's route and splines */
                    for (unsigned k = 0; k < 2; k++) {
                        unsigned char *g = eseg + k * JOIN_FLIGHT_SEGMENT;
                        memset(g, 0x21 * (k + 1), JOIN_FLIGHT_SEGMENT);
                        *(void **)(g + JOIN_FLIGHT_BEZIER_AT) = X4P(JOIN_FLIGHT_BEZIER_VT);
                    }
                    {
                        uintptr_t v[3] = {(uintptr_t)eseg, (uintptr_t)eseg + 2 * JOIN_FLIGHT_SEGMENT,
                                          (uintptr_t)eseg + 2 * JOIN_FLIGHT_SEGMENT};
                        memcpy(sm[0] + JOIN_SPLM_EMB0 + 0x10, v, 24);
                    }
                    memset(sseg, 0x33, sizeof(sseg));
                    *(void **)(sseg + JOIN_FLIGHT_BEZIER_AT) = X4P(JOIN_FLIGHT_BEZIER_VT);
                    for (unsigned k = 0; k < 3; k++) {
                        spairs[k] = 0x4000000000000000ull + k;
                    }
                    memset(scs, 0, sizeof(scs));
                    *(void **)scs = X4P(JOIN_FLIGHT_SPLINE_VT);
                    {
                        float f = 1.0f;
                        memcpy(scs + 8, &f, 4);
                    }
                    {
                        uintptr_t v[3] = {(uintptr_t)sseg, (uintptr_t)sseg + JOIN_FLIGHT_SEGMENT,
                                          (uintptr_t)sseg + JOIN_FLIGHT_SEGMENT};
                        memcpy(scs + 0x10, v, 24);
                    }
                    {
                        uintptr_t v[3] = {(uintptr_t)spairs, (uintptr_t)(spairs + 3),
                                          (uintptr_t)(spairs + 3)};
                        memcpy(scs + 0x28, v, 24);
                    }
                    {
                        float len = 1234.5f;
                        memcpy(scs + 0x40, &len, 4);
                    }
                    for (unsigned k = 0; k < 2; k++) {
                        for (unsigned i = 0; i < 0x50; i++) {
                            sblk[k][i] = (unsigned char)(i * 3 + k + 9);
                        }
                    }
                    *(unsigned char **)sblk[0] = scs;
                    memset(sblk[1], 0, 8);
                    memset(smap, 0, sizeof(smap));
                    smap[6] = (uintptr_t)sblk[0];
                    smap[7] = (uintptr_t)sblk[1];
                    {
                        uint64_t d[5] = {0x1234, (uint64_t)(uintptr_t)smap, 8, 6, 2};
                        memcpy(sm[0] + 0x70, d, 40);
                    }
                    TJ_FLIGHT_CAPTURE(f);
                    assert(f.nsplm == 1 && f.splm[0].portable == 0x2001 && !f.splm[0].flags &&
                           f.splm[0].entries[0] == 2 && !f.splm[0].entries[1] && f.splm[0].segments[0] == 2 &&
                           !f.splm[0].pairs[0] && f.nsplme == 2 && f.nsplmseg == 4 &&
                           join_splm_shape(f.splm, f.nsplm, f.splme, f.nsplme, f.splmseg, f.nsplmseg));
                    assert(f.splme[0].flags == JOIN_SPLME_SPLINE && f.splme[0].segments == 1 &&
                           f.splme[0].pairs == 3 && !f.splme[1].flags &&
                           f.splme[0].entry[0x10] == sblk[0][0x10] && !f.splme[0].entry[8] &&
                           f.splme[1].entry[0x20] == sblk[1][0x20]);
                    for (unsigned i = 0; i < 8; i++) {
                        assert(!f.splme[0].entry[i] && !f.splme[0].spline[i]);
                    }
                    {
                        float len;
                        memcpy(&len, f.splme[0].spline + 0x40, 4);
                        assert(len == 1234.5f);
                    }
                    for (unsigned k = 0; k < X4_SPLINE_FLIGHT_CONTROL_MODEL_UNSET_RANGES; k++) {
                        const x4_byte_range *skip = &x4_spline_flight_control_model_unset_ranges[k];
                        for (unsigned i = 0; i < skip->size; i++) {
                            assert(!f.splm[0].model[skip->offset + i]);
                        }
                    }
                    assert(f.splm[0].model[0x300] == sm[0][0x300]);
                    {
                        join_buf b = {0};
                        join_tables r12;
                        const char *why;
                        assert(join_package_build(&f, &b) && join_package_parse(b.data, b.size, &r12, &why) &&
                               r12.nsplm == 1 && r12.nsplme == 2 && r12.nsplmseg == 4);
                        join_tables_free(&r12);
                        free(b.data);
                    }
                    /* the joiner: an empty route; the admission rebuilds it from a larger pool */
                    void *(*alloc)(size_t) = join_flight_alloc;
                    join_flight_alloc = tj_big_alloc;
                    /* first a player's ship on the autopilot (X4's PlayerController holds the Agent), then a
                     * navigation ship: the same words */
                    memcpy(sload, sm[1], sizeof(sload));
                    for (unsigned player = 2; player--;) {
                        memcpy(sm[1], sload, sizeof(sload));
                        *(void **)tw_joiner.nav = X4P(player ? PSLOT_VTABLE : JOIN_NAV_VTABLE);
                        tj_big_allocs = 0;
                        join_t1_reset();
                        tw_admit(&tw_joiner, &f, JOIN_REPORT);
                        assert(join_admit_world() && join_rx.splm_applied == 1 && !join_rx.splm_kind);
                        for (unsigned k = 0, at = 0; k <= JOIN_SPLM_SKIPS; k++) { /* every carried byte */
                            const unsigned end = k < JOIN_SPLM_SKIPS ? join_splm_skip[k].at : JOIN_SPLM_BYTES;
                            assert(end <= at || !memcmp(sm[1] + at, f.splm[0].model + at, end - at));
                            at = k < JOIN_SPLM_SKIPS ? join_splm_skip[k].at + join_splm_skip[k].len : end;
                        }
                    }
                    assert(join_rx.splm_applied == 1 && join_rx.splm_entries == 2 && !join_rx.splm_missing &&
                           !join_rx.splm_kind && !join_rx.splm_shape && !join_rx.splm_alloc &&
                           !join_rx.splm_other);
                    {
                        unsigned char *m = sm[1];
                        uint64_t d[5];
                        memcpy(d, m + 0x70, 40);
                        assert(d[1] && d[2] == 8 && d[3] == 0 && d[4] == 2);
                        unsigned char *b0 = *(unsigned char **)(uintptr_t)d[1],
                                      *b1 = ((unsigned char **)(uintptr_t)d[1])[1],
                                      *cs = *(unsigned char **)b0;
                        assert(b0 && b1 && cs && !*(void **)b1 && !memcmp(b0 + 0x10, sblk[0] + 0x10, 0x40) &&
                               !memcmp(b1 + 0x10, sblk[1] + 0x10, 0x40));
                        assert(*(void **)cs == X4P(JOIN_FLIGHT_SPLINE_VT));
                        uintptr_t v[3];
                        memcpy(v, cs + 0x10, 24);
                        assert(v[1] - v[0] == JOIN_FLIGHT_SEGMENT &&
                               !memcmp((void *)v[0], sseg, JOIN_FLIGHT_SEGMENT));
                        memcpy(v, cs + 0x28, 24);
                        assert(v[1] - v[0] == 24 && !memcmp((void *)v[0], spairs, 24));
                        memcpy(v, m + JOIN_SPLM_EMB0 + 0x10, 24);
                        assert(v[1] - v[0] == 2 * JOIN_FLIGHT_SEGMENT &&
                               !memcmp((void *)v[0], eseg, 2 * JOIN_FLIGHT_SEGMENT));
                        assert(m[0x300] == sm[0][0x300] && m[0xc4] == sm[0][0xc4] && !m[0x210] &&
                               *(unsigned char **)(m + JOIN_FLIGHT_OWNER) == tw_joiner.agent);
                    }
                    {
                        char status[8192];
                        assert(join_status(status, sizeof(status)) &&
                               strstr(status, " splm=1:1:0:0:0:0:0:2"));
                    }
                    /* a joiner route not empty: refused for that model (shape), strict stops */
                    join_t1_reset();
                    tw_admit(&tw_joiner, &f, JOIN_REPORT);
                    assert(join_admit_world() && join_rx.splm_shape == 1 && !join_rx.splm_applied);
                    tw_admit(&tw_joiner, &f, JOIN_STRICT);
                    assert(!join_admit_world() && !strcmp(join_rx.detail, "world:splm_shape"));
                    join_flight_alloc = alloc;
                    join_tables_free(&f);
                    join_t1_reset();
                    for (unsigned side = 0; side < 2; side++) {
                        memcpy(agent[side] + JOIN_AGENT_MODEL, &saved_model[side], 8);
                    }
                }

                join_solver_prepare = prepare;
#undef TJ_SOLVER_WORLDS
            }
#undef TJ_STEER_WORLDS
        }
#undef TJ_FLIGHT_WORLDS
#undef TJ_FLIGHT_CAPTURE
        tw_build(&tw_session, 0);
        tw_build(&tw_joiner, 1);
        join_flight_alloc = alloc;
        memset(&join_rx, 0, sizeof(join_rx));
    }
    /* Version 8, DOCK (j1-22: 48 ships docking differ at T+1, their start times and vectors rounded by the
     * save): the odd object docking on both sides, the session's start 13.950000000001 and exact lanes, the
     * joiner's as its load left it (13.95, rounded lanes, its own w lanes). The admission writes the census's
     * fields: the census string (determinism/flight/dock.h) is then equal, the w lanes stay the joiner's.
     * Another controller kind on the joiner, a controller another object owns: dock kind, dock shape. */
    {
        static __attribute__((aligned(16))) unsigned char dc[2][0x140];
        char census[2][512];
        for (unsigned side = 0; side < 2; side++) {
            tw_world *w = side ? &tw_joiner : &tw_session;
            unsigned char *c = dc[side];
            memset(c, 0, sizeof(dc[side]));
            *(void **)c = X4P(DOCK_CONTROLLER_VTABLE);
            *(unsigned char **)(c + 0x70) = w->object[TW_ODD];
            for (unsigned k = 0; k < JOIN_DOCK_VECTORS; k++) {
                for (unsigned l = 0; l < 4; l++) {
                    float f = l == 3 ? (side ? 9.0f : -9.0f)
                              : side ? 100.1235f + (float)(4 * k + l)
                                     : 100.123456f + (float)(4 * k + l);
                    memcpy(c + join_dock_at(k) + 4 * l, &f, 4);
                }
            }
            double start = side ? 13.95 : 13.950000000001;
            uint32_t animation = 2;
            memcpy(c + 0x60, &start, 8);
            memcpy(c + 0x120, &animation, 4);
            c[0x124] = 1;
            *(unsigned char **)(w->object[TW_ODD] + JOIN_CONTROLLER) = c;
        }
        join_tables d;
        memset(&d, 0, sizeof(d));
        tw_find_world = &tw_session;
        join_world_map = &tw_session;
        tw_phase(0);
        assert(tw_ids(&d) && join_capture_world(&d, 30.0));
        d.version = JOIN_PACKAGE_VERSION;
        assert(d.ndock == 1 && d.dock[0].portable == 0x2007 && d.dock[0].kind == DOCK_CONTROLLER_VTABLE &&
               d.dock[0].time == tj_bits(13.950000000001) && d.dock[0].animation == 2 &&
               d.dock[0].option[0] == 1 && !d.dock[0].option[1] && d.npose == 2 &&
               join_dock_shape(d.dock, 1));
        {
            float x;
            memcpy(&x, &d.dock[0].xyz[3 * 13 + 2], 4);
            assert(x == 100.123456f + 54.0f);
        } /* vector 13 z: +0x110+8 */
        {
            join_buf b = {0};
            join_tables r8;
            const char *why;
            assert(join_package_build(&d, &b) && join_package_parse(b.data, b.size, &r8, &why) &&
                   r8.ndock == 1 && !memcmp(r8.dock, d.dock, sizeof(*d.dock)));
            join_tables_free(&r8);
            free(b.data);
        }
        assert(dock_controller_state(dc[0], tw_session.object[TW_ODD], census[0]) &&
               dock_controller_state(dc[1], tw_joiner.object[TW_ODD], census[1]) &&
               strcmp(census[0], census[1]));
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &d, JOIN_STRICT);
        assert(join_admit_world());
        assert(join_rx.dock_applied == 1 && join_rx.dock_fixed == 1 && !join_rx.dock_missing &&
               !join_rx.dock_kind && !join_rx.dock_shape);
        assert(dock_controller_state(dc[1], tw_joiner.object[TW_ODD], census[1]) &&
               !strcmp(census[0], census[1]));
        {
            float w;
            memcpy(&w, dc[1] + join_dock_at(5) + 12, 4);
            assert(w == 9.0f);
        }
        tw_admit(&tw_joiner, &d, JOIN_REPORT);
        assert(join_admit_world() && join_rx.dock_applied == 1 && !join_rx.dock_fixed);
        *(void **)dc[1] = X4P(UNDOCK_CONTROLLER_VTABLE);
        tw_admit(&tw_joiner, &d, JOIN_REPORT);
        assert(join_admit_world() && join_rx.dock_kind == 1);
        {
            int row = 0;
            for (unsigned i = 0; i < join_rx.nrows; i++) {
                row |= strstr(join_rx.rows[i],
                              "dock side=joiner id=0000000000002007 why=kind kind=2c3fdc0/2c3e568") != NULL;
            }
            assert(row);
        }
        tw_admit(&tw_joiner, &d, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:dock_kind"));
        *(void **)dc[1] = X4P(DOCK_CONTROLLER_VTABLE);
        *(unsigned char **)(dc[1] + 0x70) = tw_joiner.object[TW_SHIP];
        tw_admit(&tw_joiner, &d, JOIN_REPORT);
        assert(join_admit_world() && join_rx.dock_shape == 1 && !join_rx.dock_applied);
        tw_admit(&tw_joiner, &d, JOIN_STRICT);
        assert(!join_admit_world() && !strcmp(join_rx.detail, "world:dock_shape"));
        /* An undock controller on the session: eight vectors, one option; the joiner's undock controller
         * written alike. */
        for (unsigned side = 0; side < 2; side++) {
            tw_world *w = side ? &tw_joiner : &tw_session;
            unsigned char *c = dc[side];
            *(void **)c = X4P(UNDOCK_CONTROLLER_VTABLE);
            *(unsigned char **)(c + 0x70) = w->object[TW_ODD];
            uint32_t animation = side ? 4u : 5u;
            memcpy(c + 0xc0, &animation, 4);
            c[0xc4] = 1;
        }
        join_tables_free(&d);
        memset(&d, 0, sizeof(d));
        tw_find_world = &tw_session;
        join_world_map = &tw_session;
        tw_phase(0);
        assert(tw_ids(&d) && join_capture_world(&d, 30.0));
        d.version = JOIN_PACKAGE_VERSION;
        assert(d.ndock == 1 && d.dock[0].kind == UNDOCK_CONTROLLER_VTABLE && d.dock[0].animation == 5 &&
               !d.dock[0].xyz[3 * 8] && join_dock_shape(d.dock, 1));
        tw_admit(&tw_joiner, &d, JOIN_STRICT);
        assert(join_admit_world() && join_rx.dock_fixed == 1);
        assert(dock_controller_state(dc[0], tw_session.object[TW_ODD], census[0]) &&
               dock_controller_state(dc[1], tw_joiner.object[TW_ODD], census[1]) &&
               !strcmp(census[0], census[1]));
        join_tables_free(&d);
        tw_build(&tw_session, 0);
        tw_build(&tw_joiner, 1);
        memset(&join_rx, 0, sizeof(join_rx));
    }
    /* Version 2 and 1 packages: HEALTH and POSE only, nothing else placed; nothing at all. */
    {
        join_tables v2 = r;
        v2.version = 2;
        tw_build(&tw_joiner, 1);
        tw_tables_reset(1);
        tw_admit(&tw_joiner, &v2, JOIN_REPORT);
        assert(join_admit_world() && join_rx.health_applied == 5 && !join_rx.nav_applied &&
               !join_rx.attn_applied && !join_rx.shield_applied &&
               !join_rx.keys_applied[JOIN_KEYS_ATTENTION_ALL]);
    }
    {
        join_tables v1;
        memset(&v1, 0, sizeof(v1));
        v1.version = 1;
        tw_admit(&tw_joiner, &v1, JOIN_REPORT);
        assert(join_admit_world() && !join_rx.health_applied);
    }
    memset(&join_rx, 0, sizeof(join_rx));
    join_tables_free(&r);
    join_tables_free(&t);
    tw_tables_save(1);
    actor_ids[0] = tw_actor_id;
    snapshot_configured = tw_snapshot_configured;
    snapshot_actors[0].saved = tw_snapshot_saved;
    join_world_find = find;
    join_world_ids = ids;
    join_world_map = NULL;
    world_class_count = classes;
    join_key = key;
    memcpy(X4P(JOIN_PATH_MANAGER), &saved_manager, 8);
    join_path_prime = prime;
    join_route_clear = route_clear;
    join_route_push = route_push;
    puts("hot join world side table: health (hull, shield value and changed time, the census's full form, shared groups), poses, "
         "shield parameters, navigation banks by role against the joiner's own selectors (the census tuple equal after the "
         "admission), attention levels and dues, the first-call keys, a linear flight model's leg, step clock and spline (into "
         "buffers of the engine's allocator), its Agent's step inputs and its waypoint entries (rebuilt through the engine's vector "
         "clear and push_back, the references by portable ID) captured, through the package and its portable digest, restored into a "
         "world loaded at other addresses; the step of T+1 probed on both sides; missing, shape, conflict, unarmed, actor, "
         "created_extra, flight kind/shape/alloc/other/word, agent state/shape, route shape/unmapped/other, the Agent's flight parameter "
         "slots by role (param unmapped/shape) and a dock and undock controller (the census string equal after the admission; dock "
         "kind/shape) and version 1/2 refusals PASS");
}
/* BODY: the Jolt body behind an XPhys record (session/join/join_body.h), on owned memory: the chain
 * body_state reads, a moving and a static body, the checks that refuse, and a read record round trip. */
static void *tbody_owner_object;
static void *tbody_owner(uint32_t ret) {
    (void)ret;
    return tbody_owner_object;
}
static void test_join_body(void) {
    static unsigned char object[JOIN_BODY_TRIGGER + 8], record[0x80], xbody[0x10], scene[0x28], system_[0x1c0],
            iface[0x10], manager[0x18], body[0x80], motion[0x80];
    static unsigned char *bodies[4];
    memset(object, 0, sizeof(object));
    memset(record, 0, sizeof(record));
    memset(body, 0, sizeof(body));
    memset(motion, 0, sizeof(motion));
    unsigned char *p;
    uint32_t id = 2;
    uint64_t count = 4;
    p = record;
    memcpy(object + JOIN_BODY_RECORD, &p, 8);
    p = object;
    memcpy(record, &p, 8);
    p = xbody;
    memcpy(record + 0x10, &p, 8);
    memcpy(xbody + 8, &id, 4);
    p = scene;
    memcpy(record + 0x18, &p, 8);
    p = system_;
    memcpy(scene + 0x20, &p, 8);
    p = iface;
    memcpy(system_ + 0x1b8, &p, 8);
    p = manager;
    memcpy(iface + 8, &p, 8);
    memcpy(manager, &count, 8);
    p = (unsigned char *)bodies;
    memcpy(manager + 0x10, &p, 8);
    bodies[2] = body;
    memcpy(body + 0x70, &id, 4);
    p = record;
    memcpy(body + 0x50, &p, 8);
    p = motion;
    memcpy(body + 0x48, &p, 8);
    for (unsigned i = 0; i < 32; i++) {
        body[i] = (unsigned char)(i + 1);
        record[0x40 + i] = (unsigned char)(0x40 + i);
        record[0x60 + i] = (unsigned char)(0x80 + i);
    }
    for (unsigned i = 0; i < JOIN_BODY_MOTION_BYTES; i++) {
        motion[i] = (unsigned char)(0xa0 + i);
    }
    uint32_t flags = 0x11;
    memcpy(record + 0x38, &flags, 4);
    unsigned char *r, *b, *m;
    join_body_rec rec;
    assert(join_body_locate(object, 0, &r, &b, &m) && r == record && b == body && m == motion &&
           !join_body_locate(object, 1, &r, &b, &m));
    assert(join_body_read(object, 0, 0x2001, &rec) && rec.portable == 0x2001 && rec.which == 0 &&
           rec.flags == 0x11 && rec.pad == 1 && !memcmp(rec.pose, body, 32) &&
           !memcmp(rec.motion, motion, JOIN_BODY_MOTION_BYTES) && !memcmp(rec.pre, record + 0x40, 32) &&
           !memcmp(rec.delta, record + 0x60, 32));
    { /* a sensor's bit goes in the byte X4 leaves alone, whatever lies there, and is written alone */
        unsigned char *const kind = body + X4_OFF_JOLT_BODY_FLAGS;
        const uint64_t had = join_body_sensor;
        record[59] = 255; /* behind X4's three flag bytes */
        assert(join_body_read(object, 0, 1, &rec) && rec.flags == 17u);
        *kind = 5; /* a sensor, and in the broad phase */
        assert(join_body_read(object, 0, 1, &rec) && rec.flags == (17u | JOIN_BODY_SENSOR));
        assert(!join_body_touch(body, rec.flags, JOIN_BODY_SENSOR) && *kind == 5 && join_body_sensor == had);
        assert(join_body_touch(body, rec.flags, 17u) && *kind == 4 && join_body_sensor == had + 1);
        assert(join_body_touch(body, 17u, JOIN_BODY_SENSOR) && *kind == 5 && join_body_sensor == had + 2);
        *kind = 0;
        record[59] = 0;
        join_body_sensor = had;
        assert(join_body_read(object, 0, 1, &rec) && rec.flags == 17u);
    }
    /* A static body (no motion properties) reads without motion; each broken link refuses. */
    p = NULL;
    memcpy(body + 0x48, &p, 8);
    assert(join_body_read(object, 0, 0x2001, &rec) && !rec.pad);
    p = motion;
    memcpy(body + 0x48, &p, 8);
    p = object + 8;
    memcpy(record, &p, 8);
    assert(!join_body_locate(object, 0, &r, &b, &m));
    p = object;
    memcpy(record, &p, 8);
    id = 3;
    memcpy(body + 0x70, &id, 4);
    assert(!join_body_locate(object, 0, &r, &b, &m));
    id = 2;
    memcpy(body + 0x70, &id, 4);
    p = record + 8;
    memcpy(body + 0x50, &p, 8);
    assert(!join_body_locate(object, 0, &r, &b, &m));
    p = record;
    memcpy(body + 0x50, &p, 8);
    count = 2;
    memcpy(manager, &count, 8);
    assert(!join_body_locate(object, 0, &r, &b, &m));
    count = 4;
    memcpy(manager, &count, 8);
    id = 0xffffffffu;
    memcpy(xbody + 8, &id, 4);
    assert(!join_body_locate(object, 0, &r, &b, &m));
    id = 2;
    memcpy(xbody + 8, &id, 4);
    assert(join_body_locate(object, 0, &r, &b, &m));
    { /* the third record, a dock's field, goes with the first; there is no fourth */
        join_tables three;
        uint32_t room = 0;
        memset(&three, 0, sizeof(three));
        p = record;
        memcpy(object + JOIN_BODY_RECORD + 16, &p, 8);
        memcpy(object + JOIN_BODY_RECORD + 24, &p, 8);
        assert(join_body_locate(object, 2, &r, &b, &m) && r == record && b == body && m == motion &&
               !join_body_locate(object, 1, &r, &b, &m) && !join_body_locate(object, 3, &r, &b, &m));
        assert(join_capture_body(&three, object, 0x2001, &room) && three.nbody == 2 && !three.body[0].which &&
               three.body[1].which == 2 && three.body[1].portable == 0x2001 &&
               !memcmp(three.body[1].pose, body, 32) && !memcmp(three.body[1].pre, record + 0x40, 32));
        free(three.body);
        memset(object + JOIN_BODY_RECORD + 16, 0, 16);
    }
    { /* the place alone, before the shapes are refreshed: how far, no other byte; a body of another kind is left */
        unsigned char before[sizeof(body)];
        join_body_rec to;
        const float at[4] = {1.0f, 2.0f, 3.0f, 3.0f}, there[4] = {1.0f, 5.0f, 7.0f, 7.0f};
        memcpy(before, body, sizeof(before));
        assert(join_body_read(object, 0, 0x2001, &to));
        memcpy(body, at, 16);
        memcpy(to.pose, there, 16);
        float stands[3] = {0};
        assert(join_body_stands(object, 0, stands) && stands[1] == 2.0f);
        assert(!join_body_stands(object, 3, stands) && !join_body_stands(NULL, 0, stands));
        assert(join_body_place_one(object, &to) == 5.0f && !memcmp(body, to.pose, 32));
        assert(!memcmp(body + 0x20, before + 0x20, sizeof(before) - 0x20) && !join_body_place_one(object, &to));
        { /* a trigger's disc that stood where its gate stood goes with it; one that stood elsewhere stays */
            static unsigned char own[0x40], number[0x10], disc[0x78], other[0x28];
            const uint32_t third = 3;
            void *link[5] = {own, object, number, scene, other};
            memcpy(object + JOIN_BODY_TRIGGER, link, 8);
            memcpy(own, link + 1, 8), memcpy(own + 0x10, link + 2, 8), memcpy(own + 0x18, link + 3, 8);
            memcpy(number + 8, &third, 4), memcpy(disc + 0x70, &third, 4), memcpy(disc + 0x50, link, 8);
            bodies[3] = disc;
            join_body_discs = 0;
            memcpy(body, at, 16), memcpy(disc, body, 32);
            assert(join_body_place_one(object, &to) == 5.0f && !memcmp(disc, to.pose, 32) && join_body_discs == 1);
            assert(!join_body_place_one(object, &to) && join_body_discs == 1); /* nothing to do */
            memcpy(body, at, 16);
            assert(join_body_place_one(object, &to) == 5.0f && !memcmp(disc, to.pose, 32) && join_body_discs == 1);
            memcpy(body, at, 16), memcpy(disc, at, 16);
            disc[0x1c] ^= 1; /* turned by one bit */
            assert(join_body_place_one(object, &to) == 5.0f && !memcmp(disc, at, 16) && join_body_discs == 1);
            disc[0x1c] ^= 1;
            memcpy(body, at, 16), memcpy(own + 0x18, link + 4, 8); /* in another scene */
            assert(join_body_place_one(object, &to) == 5.0f && !memcmp(disc, at, 16) && join_body_discs == 1);
            memset(object + JOIN_BODY_TRIGGER, 0, 8);
            bodies[3] = NULL;
        }
        to.pad = 0;
        memcpy(body, before, 32);
        assert(join_body_place_one(object, &to) < 0.0f && !memcmp(body, before, sizeof(before)));
        to.which = 1;
        assert(join_body_place_one(object, &to) < 0.0f && join_body_place_one(NULL, &to) < 0.0f);
    }
    /* join_body_make: off, nothing named; on, the object is pending and each of its two records' IDs takes
     * the view route once, by the frame's rdi; another object's, a record made again and a frame without its
     * register stay shared */
    {
        void *(*owner)(uint32_t) = rid_body_owner;
        rid_body_owner = tbody_owner;
        rid_body_clear();
        join_body_named = 0;
        InterlockedExchange64(&rid_body_routed, 0);
        InterlockedExchange64(&rid_body_misses, 0);
        const uint32_t fa[3] = {0xc0039u, RID_BODY_RET_A, 0x7cc8f2u},
                       fb[3] = {0xc0039u, RID_BODY_RET_B, 0x7cc8f2u}, other[2] = {0xc0039u, 0x7cc8f2u};
        tbody_owner_object = object;
        join_body_make_on = 0;
        join_body_make(object);
        assert(!join_body_named && !rid_body_pending_n && !rid_body_route(fa, 3));
        join_body_make_on = 1;
        join_body_make(NULL);
        join_body_make(object);
        join_body_make(object);
        assert(join_body_named == 2 && rid_body_pending_n == 1);
        assert(!rid_body_route(other, 2)); /* no maker frame */
        tbody_owner_object = record;
        assert(!rid_body_route(fa, 3) && rid_body_pending_n == 1); /* another object's body */
        tbody_owner_object = NULL;
        assert(!rid_body_route(fa, 3) && rid_body_misses == 1); /* the frame not found */
        tbody_owner_object = object;
        assert(rid_body_route(fa, 3) == (int)RID_ROUTE_VIEW && rid_body_routed == 1 &&
               rid_body_pending_n == 1 && !rid_body_route(fa, 3)); /* once */
        assert(rid_body_route(fb, 3) == (int)RID_ROUTE_VIEW && rid_body_routed == 2 && !rid_body_pending_n &&
               !rid_body_route(fb, 3)); /* both: done */
        {
            char status[8192];
            assert(join_status(status, sizeof(status)) && strstr(status, " body_make=1:2:2:1"));
        }
        join_body_make_on = 0;
        join_body_named = 0;
        rid_body_clear();
        rid_body_owner = owner;
        InterlockedExchange64(&rid_body_routed, 0);
        InterlockedExchange64(&rid_body_misses, 0);
    }
    /* Records sort by (portable, which), a duplicate refuses. */
    join_tables t;
    memset(&t, 0, sizeof(t));
    uint32_t cap = 0;
    join_body_rec a = rec, c = rec;
    a.portable = 0x3001;
    c.which = 1;
    assert(JOIN_PUSH(t.body, t.nbody, cap, a) && JOIN_PUSH(t.body, t.nbody, cap, c) &&
           JOIN_PUSH(t.body, t.nbody, cap, rec) && join_body_sort(&t));
    assert(t.body[0].portable == 0x2001 && !t.body[0].which && t.body[1].which == 1 &&
           t.body[2].portable == 0x3001 && join_body_cap == 3);
    assert(JOIN_PUSH(t.body, t.nbody, cap, rec) && !join_body_sort(&t));
    free(t.body);
    join_body_cap = 0;
    { /* JOBS: the lengths of a job state's ship vectors (a broken vector reads 65535) */
        static unsigned char state[0x50];
        static uint64_t ships[3];
        uintptr_t v[2] = {(uintptr_t)ships, (uintptr_t)(ships + 3)};
        memset(state, 0, sizeof(state));
        memcpy(state + JOIN_JOBS_WAITING, v, 16);
        v[1] = (uintptr_t)ships;
        memcpy(state + JOIN_JOBS_ACTIVE, v, 16);
        assert(join_jobs_ships(state, JOIN_JOBS_WAITING) == 3u && !join_jobs_ships(state, JOIN_JOBS_ACTIVE));
        v[1] = (uintptr_t)ships + 4u;
        memcpy(state + JOIN_JOBS_ACTIVE, v, 16);
        assert(join_jobs_ships(state, JOIN_JOBS_ACTIVE) == 0xffffu);
    }
    { /* a ship that waits is taken off its job's active list, the others keep their order; once is enough */
        static unsigned char state[80];
        static uint64_t ship[2][2] = {{0, 77}, {0, 55}};
        static uint64_t *waiting[2] = {ship[0], ship[1]};
        static uint64_t active[4] = {11, 55, 22, 33};
        uintptr_t w[2] = {(uintptr_t)waiting, (uintptr_t)(waiting + 2)};
        uintptr_t v[2] = {(uintptr_t)active, (uintptr_t)(active + 4)};
        memset(state, 0, sizeof(state));
        memcpy(state + JOIN_JOBS_WAITING, w, 16);
        memcpy(state + JOIN_JOBS_ACTIVE, v, 16);
        assert(join_jobs_once_one(state) == 1u && join_jobs_ships(state, JOIN_JOBS_ACTIVE) == 3u &&
               join_jobs_ships(state, JOIN_JOBS_WAITING) == 2u);
        assert(active[0] == 11 && active[1] == 22 && active[2] == 33 && !join_jobs_once_one(state));
        v[1] = (uintptr_t)active + 4u; /* a broken list is left alone */
        memcpy(state + JOIN_JOBS_ACTIVE, v, 16);
        assert(!join_jobs_once_one(state) && active[0] == 11);
    }
    printf("hot join BODY: the Jolt body behind a record, moving and static, refusals, order, a missing body's two IDs routed once; JOBS ship vectors PASS\n");
}
/* RESV (session/join/join_world.h): a zone's reservation tree walked in order as 0x835aa9 .. 0x835aef takes
 * it, a count that does not match refused; the capture's records by the zone's and the owner's portable IDs
 * and the index; the admission writes the session's box and expiry into the joiner's node with the same key,
 * counts missing and extra nodes. */
static _Alignas(16) unsigned char tresv_zone[0x500], tresv_node[4][0xb0];
static uint64_t tresv_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime ? runtime | 0x100000ull : 0;
}
static void *tresv_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x77ull ? tresv_zone : NULL;
}
static int tresv_visit(unsigned char *node, void *p) {
    uint64_t *seen = (uint64_t *)p, index = 0;
    memcpy(&index, node + JOIN_RESV_INDEX, 8);
    seen[++seen[0]] = index;
    return 1;
}
static void tresv_link(unsigned char *n, unsigned char *parent, unsigned char *left, unsigned char *right) {
    memcpy(n, &parent, 8);
    memcpy(n + 8, &left, 8);
    memcpy(n + 0x10, &right, 8);
}
static void tresv_build(void) {
    memset(tresv_zone, 0, sizeof(tresv_zone));
    memset(tresv_node, 0, sizeof(tresv_node));
    uintptr_t vt = (uintptr_t)X4P(JOIN_ZONE_VTABLE);
    uint64_t runtime = 0x77ull;
    memcpy(tresv_zone, &vt, 8);
    memcpy(tresv_zone + 8, &runtime, 8);
    unsigned char *h = tresv_zone + JOIN_RESV_TREE, *a = tresv_node[0], *b = tresv_node[1],
                  *c = tresv_node[2];
    /* root b (index 2), its left a (1), its right c (3); the header's +8 the root */
    tresv_link(b, h, a, c);
    tresv_link(a, b, NULL, NULL);
    tresv_link(c, b, NULL, NULL);
    memcpy(h + 8, &b, 8);
    memcpy(tresv_zone + JOIN_RESV_BEGIN, &a, 8);
    uint64_t count = 3;
    memcpy(tresv_zone + JOIN_RESV_COUNT, &count, 8);
    for (unsigned i = 0; i < 3; i++) {
        uint64_t owner = 0x500ull + i, index = i + 1u;
        double expiry = 40.0 + i;
        unsigned char *n = tresv_node[i == 0 ? 0 : i == 1 ? 1 : 2];
        memcpy(n + JOIN_RESV_OWNER, &owner, 8);
        memcpy(n + JOIN_RESV_INDEX, &index, 8);
        memcpy(n + JOIN_RESV_EXPIRY, &expiry, 8);
        for (unsigned k = 0; k < JOIN_RESV_BOX_BYTES; k++) {
            n[JOIN_RESV_BOX + k] = (unsigned char)(0x10 * i + k);
        }
    }
}
/* PCSV (session/join/join_world.h): a PlayerController's own solver block (+0x3b0) captured as SOLVER keeps
 * an Agent's (a pointer into itself relative, an image pointer as its RVA, an address of the saver's memory
 * marked) and admitted into the joiner's controller of the same ship (the pointers absolute, the joiner's own
 * value at the mark, nothing outside the block touched); a ship without a PlayerController and one the joiner
 * lacks count missing, a record of another kind shape. */
static _Alignas(16) unsigned char tpcsv_obj[2][0x300], tpcsv_ctl[2][JOIN_PCSV_AT + JOIN_SOLVER_BYTES + 0x40];
static uint64_t tpcsv_cell;
static int tpcsv_mapped(uint64_t q) {
    return q == tpcsv_cell;
}
static void *tpcsv_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81ull ? tpcsv_obj[1] : NULL;
}
#include "x4/tests/session/solver_two_maps.h"
static void test_join_pcsv(void) {
    for (unsigned side = 0; side < 2; side++) {
        unsigned char *c = tpcsv_ctl[side], *sv = c + JOIN_PCSV_AT;
        uintptr_t vt = (uintptr_t)X4P(PSLOT_VTABLE);
        const uint64_t runtime = side ? 0x81ull : 0x82ull;
        memset(tpcsv_obj[side], 0, sizeof(tpcsv_obj[side]));
        memcpy(tpcsv_obj[side] + 8, &runtime, 8);
        memcpy(tpcsv_obj[side] + JOIN_CONTROLLER, &c, 8);
        for (unsigned i = 0; i < sizeof(tpcsv_ctl[side]); i++) {
            c[i] = (unsigned char)(i * 13u + (side ? 71u : 3u));
        }
        memcpy(c, &vt, 8);
        for (unsigned k = 0; k < TJ_SOLVER_LISTS; k++) {
            memset(sv + tj_solver_list(k), 0, 24);
        }
        *(uintptr_t *)(sv + 0x40) = (uintptr_t)sv + 0x100; /* into the block itself */
        *(uintptr_t *)(sv + 0x48) = (uintptr_t)X4P(0x2c1f0f8); /* a vtable */
    }
    assert(join_pcsv_controller(tpcsv_obj[0]) == tpcsv_ctl[0] && !join_pcsv_controller(NULL));
    int (*mapped)(uint64_t) = join_mapped;
    join_mapped = tpcsv_mapped;
    tpcsv_cell = 0x00007ff012345670ull;
    memcpy(tpcsv_ctl[0] + JOIN_PCSV_AT + 0x81c8, &tpcsv_cell, 8);
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_pcsv_capn = 0;
    assert(join_capture_pcsv(&t, tpcsv_ctl[0], 0x2082ull) && t.npcsv == 1);
    const join_solver_rec *r = &t.pcsv[0];
    uint64_t q;
    assert(r->portable == 0x2082ull && r->kind == PSLOT_VTABLE && !r->flags && !r->reserved &&
           r->pointers == 2 && r->pointer[0] == ((0x40u / 8u) << 1) &&
           r->pointer[1] == ((0x48u / 8u) << 1 | 1u) && !r->pointer[2] && join_solver_shape(r, 1));
    memcpy(&q, r->data + 0x40, 8);
    assert(q == 0x100);
    memcpy(&q, r->data + 0x48, 8);
    assert(q == 0x2c1f0f8);
    memcpy(&q, r->data + 0x81c8, 8);
    assert(q == JOIN_SOLVER_HEAP);
    assert(r->data[0x10] == tpcsv_ctl[0][JOIN_PCSV_AT + 0x10]);
    /* the admission: the joiner's ship 0x81 (portable 0x2082) with its own controller; a second record for a
     * ship it lacks */
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tpcsv_find;
    join_world_map = tpcsv_obj;
    static join_solver_rec recs[2];
    memcpy(&recs[0], r, sizeof(*r));
    memcpy(&recs[1], r, sizeof(*r));
    recs[1].portable = 0x2083ull;
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.version = JOIN_PACKAGE_VERSION;
    s.pcsv = recs;
    s.npcsv = 2;
    join_id_rec mine_ids[1] = {{0x81ull, 0x2082ull, 0, 0}};
    mine.ids = mine_ids;
    mine.nids = 1;
    unsigned char *a = tpcsv_ctl[0] + JOIN_PCSV_AT, *b = tpcsv_ctl[1] + JOIN_PCSV_AT;
    uint64_t own;
    memcpy(&own, b + 0x81c8, 8);
    const unsigned char before = tpcsv_ctl[1][JOIN_PCSV_AT - 1], after = b[JOIN_SOLVER_BYTES];
    join_pcsv_on = 0;
    join_admit_pcsv(&s, &mine);
    assert(!join_pcsv_written && !join_pcsv_equal && !join_pcsv_missing && !join_pcsv_shape);
    join_pcsv_on = 1;
    join_admit_pcsv(&s, &mine);
    assert(join_pcsv_written == 1 && !join_pcsv_equal && join_pcsv_missing == 1 && !join_pcsv_shape);
    for (unsigned i = 0; i < JOIN_SOLVER_BYTES; i += 8) {
        if (i == 0x40) {
            assert(*(uintptr_t *)(b + i) == (uintptr_t)b + 0x100);
        } else if (i == 0x48) {
            assert(*(uintptr_t *)(b + i) == (uintptr_t)X4P(0x2c1f0f8));
        } else if (i == 0x81c8) {
            memcpy(&q, b + i, 8);
            assert(q == own);
        } else {
            assert(!memcmp(a + i, b + i, 8));
        }
    }
    assert(tpcsv_ctl[1][JOIN_PCSV_AT - 1] == before &&
           b[JOIN_SOLVER_BYTES] == after); /* the controller outside the block untouched */
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " pcsv=1:1:0:1:0 "));
    }
    join_admit_pcsv(&s, &mine);
    assert(!join_pcsv_written && join_pcsv_equal == 1 && join_pcsv_missing == 1); /* again: nothing left */
    { /* the joiner's ship has another controller: missing, nothing written */
        uintptr_t vt = (uintptr_t)X4P(JOIN_NAV_VTABLE);
        memcpy(tpcsv_ctl[1], &vt, 8);
        b[0x10] ^= 1;
        join_admit_pcsv(&s, &mine);
        assert(join_pcsv_missing == 2 && !join_pcsv_written && !join_pcsv_equal && b[0x10] != a[0x10]);
        vt = (uintptr_t)X4P(PSLOT_VTABLE);
        memcpy(tpcsv_ctl[1], &vt, 8);
    }
    recs[0].kind = JOIN_STEER_VTABLE;
    join_admit_pcsv(&s, &mine);
    assert(join_pcsv_shape == 1 && !join_pcsv_written && b[0x10] != a[0x10]);
    recs[0].kind = PSLOT_VTABLE;
    join_admit_pcsv(&s, &mine);
    assert(join_pcsv_written == 1 && b[0x10] == a[0x10]);
    tpcsv_two_maps(&s, &mine);
    join_pcsv_on = 0;
    join_world_find = find;
    join_world_map = map;
    join_mapped = mapped;
    free(t.pcsv);
    printf("join PCSV: a PlayerController's solver block captured as SOLVER (relative, RVA, heap mark), admitted into the joiner's controller (absolute, own heap value, nothing else), missing and shape PASS\n");
}
/* GRAVP restore after T+1: a view still holding the session's pose is left; the first publication after the
 * admission is the load's and is mended (also again while the view keeps it), however far (counted in
 * gravp_first's buckets); a later publication that is neither the session's pose nor the load's drops the
 * entry for good (gravp_moved_pose). */
static _Alignas(16) unsigned char tgravp_obj[2][0x200], tgravp_pose[2][0x40], tgravp_want[2][0x40],
        tgravp_parent[16];
static void *tgravp_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x91ull ? tgravp_obj[0] : runtime == 0x92ull ? tgravp_obj[1] : NULL;
}
static void tgravp_pos(unsigned char *pose, float x, float y, float z) {
    float p[3] = {x, y, z};
    memcpy(pose, p, 12);
}
static void test_join_gravp_restore(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tgravp_find;
    join_world_map = tgravp_obj;
    for (unsigned k = 0; k < 2; k++) {
        const uint64_t runtime = 0x91ull + k;
        unsigned char *parent = tgravp_parent, *pose = tgravp_pose[k];
        memset(tgravp_obj[k], 0, sizeof(tgravp_obj[k]));
        memcpy(tgravp_obj[k] + 8, &runtime, 8);
        memcpy(tgravp_obj[k] + JOIN_VIEW_SLOTS, &parent, 8);
        memcpy(tgravp_obj[k] + JOIN_VIEW_SLOTS + JOIN_VIEW_POSE, &pose, 8);
        for (unsigned i = 0; i < 0x40; i++) {
            tgravp_want[k][i] = (unsigned char)(i * 5u + k);
        }
    }
    tgravp_pos(tgravp_want[0], -108792.4f, 3759.1f, -105166.9f);
    tgravp_pos(tgravp_want[1], -133114.0f, -1960.9f, -137241.0f);
    free(join_gravp_set);
    join_gravp_set = calloc(2, sizeof(*join_gravp_set));
    join_gravp_nset = 2;
    join_gravp_setcap = 2;
    for (unsigned k = 0; k < 2; k++) {
        join_gravp_set[k].runtime = 0x91ull + k;
        join_gravp_set[k].pose = tgravp_want[k];
        join_gravp_set[k].parent = tgravp_parent;
    }
    join_gravp_set_heads();
    assert(join_gravp_set[0].head == 0 && join_gravp_set[1].head == 1);
    join_gravp_restored = join_gravp_checked = join_gravp_gone = join_gravp_moved = join_gravp_moved_pose = 0;
    join_view_skip = 0;
    memset(join_gravp_first, 0, sizeof(join_gravp_first));
    /* entry 0 still holds the session's pose (the admission's): left, not yet seen */
    memcpy(tgravp_pose[0], tgravp_want[0], 0x40);
    memcpy(tgravp_pose[1], tgravp_want[1], 0x40);
    join_gravp_restore();
    assert(!join_gravp_restored && !join_gravp_moved_pose && !join_gravp_set[0].seen &&
           join_gravp_checked == 2);
    /* entry 0: the load's publication (ulps from the session's) is mended; entry 1: its first publication 40
     * km off, mended too */
    tgravp_pose[0][0] ^= 1;
    tgravp_pos(tgravp_pose[1], -108792.4f, 3759.1f, -105166.9f);
    unsigned char load[0x40];
    memcpy(load, tgravp_pose[0], 0x40);
    join_gravp_restore();
    assert(join_gravp_restored == 2 && !join_gravp_moved_pose && !join_gravp_set[1].dropped &&
           !join_gravp_set[0].dropped);
    assert(join_gravp_first[0] == 1 && join_gravp_first[4] == 1 && !join_gravp_first[1] &&
           !join_gravp_first[2] && !join_gravp_first[3]);
    assert(!memcmp(tgravp_pose[0], tgravp_want[0], 0x40) && !memcmp(tgravp_pose[1], tgravp_want[1], 0x40));
    /* the load's republication again (own0): mended again */
    memcpy(tgravp_pose[0], load, 0x40);
    join_gravp_restore();
    assert(join_gravp_restored == 3 && !join_gravp_set[0].dropped);
    /* the engine publishes something new (a few cm moved): dropped for good, left as published */
    memcpy(tgravp_pose[0], tgravp_want[0], 0x40);
    tgravp_pos(tgravp_pose[0], -108792.3f, 3759.1f, -105166.9f);
    unsigned char fresh[0x40];
    memcpy(fresh, tgravp_pose[0], 0x40);
    join_gravp_restore();
    assert(join_gravp_moved_pose == 1 && join_gravp_set[0].dropped && !memcmp(tgravp_pose[0], fresh, 0x40) &&
           join_gravp_restored == 3);
    join_gravp_restore();
    assert(join_gravp_moved_pose == 1 && join_gravp_restored == 3); /* dropped entries stay dropped */
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) &&
               strstr(status, " gravp_moved=0 gravp_moved_pose=1 gravp_first=1:0:0:0:1 "));
    }
    free(join_gravp_set);
    join_gravp_set = NULL;
    join_gravp_nset = join_gravp_setcap = 0;
    /* ca34..ca36: one object, both views, each twice (GRAVP's entry and VIEWP's), built out of order. The
     * load publishes view 1 at T+1 and view 0 at T+2 (both mended, once each, through whichever entry comes
     * first); the engine then publishes view 1 anew at T+2 (left: the slot drops, and its second entry mends
     * nothing); a publication seen after T+2 is left and counted. */
    {
        static _Alignas(16) unsigned char pose1[0x40];
        unsigned char *parent = tgravp_parent, *p1 = pose1, eng0[0x40], eng1[0x40], late[0x40];
        memcpy(tgravp_obj[0] + JOIN_VIEW_SLOTS + 0x80u, &parent, 8);
        memcpy(tgravp_obj[0] + JOIN_VIEW_SLOTS + 0x80u + JOIN_VIEW_POSE, &p1, 8);
        join_gravp_set = calloc(5, sizeof(*join_gravp_set));
        join_gravp_nset = 5;
        join_gravp_setcap = 5;
        const uint32_t slot[5] = {1, 0, 0, 1, 0};
        const uint64_t rt[5] = {0x91, 0x91, 0x92, 0x91, 0x91};
        for (unsigned k = 0; k < 5; k++) {
            join_gravp_set[k].runtime = rt[k];
            join_gravp_set[k].slot = slot[k];
            join_gravp_set[k].pose = tgravp_want[rt[k] - 0x91];
            join_gravp_set[k].parent = tgravp_parent;
        }
        join_gravp_set_heads();
        for (unsigned k = 0; k < 4; k++) {
            assert(join_gravp_set[k].runtime == 0x91 && join_gravp_set[k].slot == k / 2u &&
                   join_gravp_set[k].head == (k / 2u) * 2u);
        }
        assert(join_gravp_set[4].runtime == 0x92 && join_gravp_set[4].head == 4);
        memcpy(tgravp_pose[0], tgravp_want[0], 0x40);
        memcpy(pose1, tgravp_want[0], 0x40);
        memcpy(tgravp_pose[1], tgravp_want[1], 0x40);
        join_gravp_restored = join_gravp_checked = join_gravp_moved_pose = join_gravp_late = 0;
        memset(join_gravp_first, 0, sizeof(join_gravp_first));
        join_gravp_step = 1;
        tgravp_pos(pose1, -108000.0f, 3759.1f, -105166.9f); /* T+1: the load's, into view 1 */
        join_gravp_restore();
        assert(join_gravp_restored == 1 && !memcmp(pose1, tgravp_want[0], 0x40) && join_gravp_set[2].seen &&
               !join_gravp_set[0].seen);
        join_gravp_restore();
        assert(join_gravp_restored == 1 &&
               join_gravp_checked == 10); /* nothing new: all five looked at, twice */
        join_gravp_step = 2;
        tgravp_pos(tgravp_pose[0], -108001.0f, 3759.1f, -105166.9f); /* T+2: the load's, into view 0 */
        tgravp_pos(pose1, -101000.0f, 1755.0f, -105166.9f);
        memcpy(eng1, pose1, 0x40); /* and the engine's own in view 1 */
        join_gravp_restore();
        assert(join_gravp_restored == 2 && !memcmp(tgravp_pose[0], tgravp_want[0], 0x40) &&
               join_gravp_set[0].seen && !join_gravp_set[0].dropped && join_gravp_moved_pose == 1 &&
               join_gravp_set[2].dropped && !memcmp(pose1, eng1, 0x40));
        join_gravp_step = 3;
        tgravp_pos(tgravp_pose[0], -101000.5f, 1755.8f, -105166.9f);
        memcpy(eng0, tgravp_pose[0], 0x40); /* T+3: view 0 anew */
        tgravp_pose[1][0] ^= 1;
        memcpy(late, tgravp_pose[1], 0x40); /* and the other object's first */
        join_gravp_restore();
        assert(join_gravp_restored == 2 && join_gravp_moved_pose == 1 && join_gravp_late == 2 &&
               !memcmp(tgravp_pose[0], eng0, 0x40) && !memcmp(pose1, eng1, 0x40) &&
               !memcmp(tgravp_pose[1], late, 0x40) && join_gravp_first[2] == 2 && !join_gravp_first[0]);
        join_gravp_restore();
        assert(join_gravp_late == 2 && join_gravp_restored == 2); /* left for good */
        {
            char status[8192];
            assert(join_status(status, sizeof(status)) && strstr(status, " gravp_late=2"));
        }
        join_gravp_step = 0;
        join_gravp_late = 0;
        free(join_gravp_set);
        join_gravp_set = NULL;
        join_gravp_nset = join_gravp_setcap = 0;
        memset(tgravp_obj[0] + JOIN_VIEW_SLOTS + 0x80u, 0, 0x30);
    }
    join_gravp_restored = join_gravp_checked = join_gravp_gone = join_gravp_moved = join_gravp_moved_pose = 0;
    join_world_find = find;
    join_world_map = map;
    printf("join GRAVP restore: the session's pose left, the load's first publication mended however far, a later new one dropped for good, one state for a slot's entries, nothing mended after T+2 PASS\n");
}
/* FOBJ (j1-399): a region field's spawned-object list the load left empty takes the session's objects in
 * order (the capture writes them back the same); an equal list is left, another one counted as a conflict, a
 * region not found as missing. */
static _Alignas(16) unsigned char tfobj_obj[6][0x300];
static unsigned char *tfobj_fields[2];
static _Alignas(16) unsigned char tfobj_field[2][0xa8];
static unsigned char *tfobj_sent[2][3];
static uintptr_t tfobj_vt[1];
static void *tfobj_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xc0u && runtime < 0xc6u ? tfobj_obj[runtime - 0xc0u] : NULL;
}
static uint64_t tfobj_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
static void *tfobj_alloc(size_t n) {
    return calloc(1, n);
}
static void tfobj_reset(void) {
    for (unsigned f = 0; f < 2; f++) {
        unsigned char *s = (unsigned char *)tfobj_sent[f];
        memcpy(s, &s, 8);
        memcpy(s + 8, &s, 8);
        memset(tfobj_field[f], 0, sizeof(tfobj_field[f]));
        memcpy(tfobj_field[f] + JOIN_FOBJ_LIST, &s, 8);
    }
}
static unsigned tfobj_list(unsigned f, unsigned char **out) {
    unsigned char *s = (unsigned char *)tfobj_sent[f], *node = NULL;
    unsigned n = 0;
    memcpy(&node, s, 8);
    while (node != s && n < 8) {
        memcpy(&out[n++], node + 0x10, 8);
        memcpy(&node, node, 8);
    }
    return n;
}
static void test_join_fobj(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    void *(*alloc)(size_t) = join_fobj_alloc;
    join_world_find = tfobj_find;
    join_world_map = tfobj_obj;
    join_key = tfobj_key;
    join_fobj_alloc = tfobj_alloc;
    join_fobj_region_vt = (uintptr_t)tfobj_vt;
    memset(tfobj_obj, 0, sizeof(tfobj_obj));
    for (unsigned k = 0; k < 6; k++) {
        uint64_t runtime = 0xc0u + k;
        memcpy(tfobj_obj[k] + 8, &runtime, 8);
    }
    {
        uintptr_t vt = (uintptr_t)tfobj_vt;
        memcpy(tfobj_obj[0], &vt, 8);
    } /* object 0: the region */
    tfobj_fields[0] = tfobj_field[0];
    tfobj_fields[1] = tfobj_field[1];
    {
        unsigned char **b = tfobj_fields, **e = tfobj_fields + 2;
        memcpy(tfobj_obj[0] + JOIN_FOBJ_FIELDS, &b, 8);
        memcpy(tfobj_obj[0] + JOIN_FOBJ_FIELDS + 8, &e, 8);
    }
    tfobj_reset();
    static join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    static join_id_rec ids[6];
    for (unsigned k = 0; k < 6; k++) {
        ids[k].runtime = 0xc0u + k;
        ids[k].portable = 0x10c0u + k;
    }
    mine.ids = ids + 1;
    mine.nids = 5; /* the joiner's own table leaves the region out: the session's runtime ID finds it */
    s.ids = ids;
    s.nids = 6;
    static join_fobj_rec g[3];
    memset(g, 0, sizeof(g));
    g[0].region = 0x10c0u;
    g[0].field = 1;
    g[0].index = 0;
    g[0].object = 0x10c3u;
    g[1].region = 0x10c0u;
    g[1].field = 1;
    g[1].index = 1;
    g[1].object = 0x10c2u;
    s.fobj = g;
    s.nfobj = 2;
    join_fobj_on = 0;
    join_admit_fobj(&s, &mine);
    assert(!join_fobj_groups);
    /* each inserted entry holds a counted reference: a first one (count 1, state 1) and one beside others (5,
     * 2) */
    {
        LONG one = 1, two = 2, five = 5;
        memcpy(tfobj_obj[3] + JOIN_REF_COUNT, &one, 4);
        memcpy(tfobj_obj[3] + JOIN_REF_STATE, &one, 4);
        memcpy(tfobj_obj[2] + JOIN_REF_COUNT, &five, 4);
        memcpy(tfobj_obj[2] + JOIN_REF_STATE, &two, 4);
    }
    join_fobj_on = 1;
    join_admit_fobj(&s, &mine);
    {
        LONG c3 = 0, s3 = 0, c2 = 0, s2 = 0;
        memcpy(&c3, tfobj_obj[3] + JOIN_REF_COUNT, 4);
        memcpy(&s3, tfobj_obj[3] + JOIN_REF_STATE, 4);
        memcpy(&c2, tfobj_obj[2] + JOIN_REF_COUNT, 4);
        memcpy(&s2, tfobj_obj[2] + JOIN_REF_STATE, 4);
        assert(c3 == 2 && s3 == 2 && c2 == 6 && s2 == 2);
    }
    unsigned char *got[8];
    uint64_t size = 0;
    memcpy(&size, tfobj_field[1] + JOIN_FOBJ_SIZE, 8);
    assert(join_fobj_groups == 1 && join_fobj_written == 1 && join_fobj_inserted == 2 && size == 2);
    assert(tfobj_list(1, got) == 2 && got[0] == tfobj_obj[3] && got[1] == tfobj_obj[2] &&
           !tfobj_list(0, got));
    join_admit_fobj(&s, &mine);
    assert(join_fobj_equal == 1 && !join_fobj_written && !join_fobj_inserted); /* again: equal */
    {
        LONG c3 = 0;
        memcpy(&c3, tfobj_obj[3] + JOIN_REF_COUNT, 4);
        assert(c3 == 2);
    } /* and no second reference */
    /* the capture writes the joiner's lists back as the session's records */
    {
        join_tables t;
        memset(&t, 0, sizeof(t));
        t.ids = ids;
        t.nids = 6;
        join_capture_fobj(&t);
        assert(t.nfobj == 2 && t.fobj[0].region == 0x10c0u && t.fobj[0].field == 1 &&
               t.fobj[0].object == 0x10c3u && t.fobj[1].object == 0x10c2u && t.fobj[1].index == 1);
        free(t.fobj);
    }
    /* the region's own list of waiting objects: captured in order without an ID whose object is gone; into a
     * joiner's empty list, then left; one with less room is a conflict */
    {
        const uint64_t first = ids[5].runtime, second = ids[4].runtime;
        uint64_t kept[3] = {first, 1, second}, *at = kept, *end = kept + 3;
        unsigned char *const list = tfobj_obj[0] + X4_OFF_REGION_OBJECTS;
        __typeof__(join_flight_alloc) flight_alloc = join_flight_alloc;
        join_tables t;
        memset(&t, 0, sizeof(t));
        t.ids = ids;
        t.nids = 6;
        memcpy(list, &at, 8);
        memcpy(list + 8, &end, 8);
        join_capture_fobj(&t);
        assert(t.nfobj == 4 && t.fobj[2].field == JOIN_FOBJ_WAITING && !t.fobj[2].index &&
               t.fobj[2].object == ids[5].portable && t.fobj[3].object == ids[4].portable &&
               t.fobj[3].index == 1 && !t.fobj[3].flags);
        s.fobj = t.fobj + 2;
        s.nfobj = 2;
        memset(list, 0, 24);
        join_flight_alloc = tfobj_alloc;
        join_admit_fobj(&s, &mine);
        assert(join_fobj_groups == 1 && join_fobj_written == 1 && !join_fobj_inserted);
        memcpy(&at, list, 8);
        memcpy(&end, list + 8, 8);
        assert(end == at + 2 && !memcmp(list + 8, list + 16, 8) && at[0] == first && at[1] == second);
        join_admit_fobj(&s, &mine);
        assert(join_fobj_equal == 1 && !join_fobj_written);
        end = at + 1;
        memcpy(list + 16, &end, 8);
        join_admit_fobj(&s, &mine);
        assert(join_fobj_conflict == 1 && at[1] == second);
        memset(list, 0, 24);
        free(at);
        free(t.fobj);
        join_flight_alloc = flight_alloc;
        s.fobj = g;
    }
    /* another object in the joiner's list: a conflict, left */
    g[1].object = 0x10c4u;
    join_admit_fobj(&s, &mine);
    assert(join_fobj_conflict == 1 && tfobj_list(1, got) == 2 && got[1] == tfobj_obj[2]);
    /* a region the joiner does not have: missing */
    g[0].region = g[1].region = 0x10c9u;
    join_admit_fobj(&s, &mine);
    assert(join_fobj_missing == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " fobj=1:1:0:0:1:0:0 "));
    }
    for (unsigned f = 0; f < 2; f++) { /* free the test's nodes */
        unsigned char *sent = (unsigned char *)tfobj_sent[f], *node = NULL;
        memcpy(&node, sent, 8);
        while (node != sent) {
            unsigned char *next = NULL;
            memcpy(&next, node, 8);
            free(node);
            node = next;
        }
    }
    join_fobj_on = 0;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    join_fobj_alloc = alloc;
    join_fobj_region_vt = 0;
    printf("join FOBJ: an empty region field list takes the session's objects in order, an equal one left, others counted PASS\n");
}
/* ANIS: a made sequence with its unit is a record (its queue by template index and length); the admission
 * counts a sequence whose words differ and, armed, writes the session's start and clears the cache; another
 * queue is left; a unit that does not point back is no sequence. Synthetic memory. */
static unsigned char tanis_obj[2][0x300];
static void *tanis_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xd0u && runtime < 0xd2u ? tanis_obj[runtime - 0xd0u] : NULL;
}
static unsigned tanis_sets, tanis_load_seen, tanis_made, tanis_made_flag;
static unsigned char *tanis_made_unit, *tanis_made_target, tanis_listener[0x28];
static uintptr_t tanis_pending[2];
static void
tanis_set(unsigned char *owner, unsigned char *unit,
          unsigned char *state) { /* X4's state entry: +0x28 set, one stage queued, three IDs taken */
    (void)owner;
    ++tanis_sets;
    tanis_load_seen += (unsigned)join_ids_admit_load;
    memcpy(unit + 0x28, &state, 8);
    join_ids_list.allocs += 3;
}
static int tanis_make(unsigned char *unit, uint32_t cls, unsigned char *target, unsigned flag) {
    (void)cls;
    ++tanis_made;
    tanis_made_unit = unit;
    tanis_made_target = target;
    tanis_made_flag = flag;
    return 1;
}
static uint64_t tanis_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
static void tanis_push(
        unsigned char *seq,
        uintptr_t
                stage) { /* X4's append on a sequence's queue: here always the storage it has (4 inline or the heap's) */
    uint64_t cap = 0, count = 0;
    unsigned char *data = seq + 0x10;
    memcpy(&cap, seq + 0x30, 8);
    memcpy(&count, seq + 0x38, 8);
    if (cap != 4u) {
        memcpy(&data, seq + 0x10, 8);
    }
    assert(count < cap);
    memcpy(data + 8u * count, &stage, 8);
    ++count;
    memcpy(seq + 0x38, &count, 8);
}
/* native_gate_join_keep_stamps: the hook's hold (synthetic memory; X4's PropagateCacheFlags replaced by a
 * stand-in that records the cursor it sees and may write a stamp of its own) and the two session lookups. */
static unsigned char *tks_controller;
static uint32_t tks_seen_cursor, tks_calls, tks_write;
static void tks_call(void *object, uint32_t view, const uint32_t *flags) {
    (void)object;
    (void)view;
    (void)flags;
    ++tks_calls;
    memcpy(&tks_seen_cursor, tks_controller + JOIN_KS_CURSOR, 4);
    if (tks_write != ~0u) {
        memcpy(tks_controller + JOIN_KS_CURSOR, &tks_write,
               4); /* the engine stamped it after all (another call inside) */
    }
}
static void *trc_find(void *map, uint64_t runtime, unsigned mode) {
    (void)mode;
    return runtime >= 0x200u && runtime < 0x202u ? (unsigned char *)map + (runtime - 0x200u) * 0x100u : NULL;
}
static uint64_t trc_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_CREATED;
    return 0x8000000000000000ull | runtime;
}
static unsigned char *tstnw_obj[3];
static void *tstnw_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x300u && runtime < 0x303u ? tstnw_obj[runtime - 0x300u] : NULL;
}
/* STNW: SHPW's capture takes stations (the traffic qword alone) beside ships; the admission writes the
 * session's float +0xa14 by kind (mask bit 1 stations, bit 2 ships), leaves the level +0xa10 beside it and
 * every other object alone. */
static void test_join_stnw(void) {
    _Alignas(16) static unsigned char obj[3][0xc80];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const unsigned mask = join_stnw_mask;
    const int shpw = join_shpw_on;
    /* station, S ship, other */
    const uintptr_t vt[3] = {(uintptr_t)X4P(JOIN_VIEWF_STATION_VT), (uintptr_t)X4P(0x2b7feb8u),
                             (uintptr_t)X4P(0x1000u)};
    const float session[3] = {0.0f, 19.5f, 7.0f}, load = -1.0f;
    const uint32_t level = 1u;
    join_tables s, mine;
    join_id_rec ids[3];
    memset(obj, 0, sizeof(obj));
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3; k++) {
        const uint64_t runtime = 0x300u + k;
        tstnw_obj[k] = obj[k];
        memcpy(obj[k], &vt[k], 8);
        memcpy(obj[k] + 8, &runtime, 8);
        memcpy(obj[k] + 0xa10, &level, 4);
        memcpy(obj[k] + JOIN_STNW_FLOAT, &session[k], 4);
        memset(obj[k] + 0x3b0, 0x5a, 8);
        ids[k].runtime = runtime;
        ids[k].portable = 0x8000000000000300ull + k;
    }
    join_world_find = tstnw_find;
    join_world_map = obj;
    s.ids = ids;
    s.nids = 3;
    join_capture_shpw(&s);
    assert(s.nshpw == 2 && s.shpw[0].portable == ids[0].portable && s.shpw[1].portable == ids[1].portable);
    /* a station's record holds the traffic word alone */
    assert(!s.shpw[0].word[0] && s.shpw[1].word[0] == 0x5a5a5a5a5a5a5a5aull);
    {
        uint32_t f;
        memcpy(&f, &session[1], 4);
        assert(s.shpw[1].word[JOIN_SHPW_TRAFFIC] == ((uint64_t)f << 32 | level));
    }
    for (unsigned k = 0; k < 3; k++) {
        memcpy(obj[k] + JOIN_STNW_FLOAT, &load, 4); /* the joiner's load default */
    }
    mine.ids = ids;
    mine.nids = 3;
    join_shpw_on = 0;
    float f[3];
    join_stnw_mask = 0;
    join_admit_stnw(&s, &mine);
    memcpy(&f[0], obj[0] + JOIN_STNW_FLOAT, 4);
    assert(f[0] == -1.0f && !join_stnw_written);
    join_stnw_mask = JOIN_STNW_STATION;
    join_admit_stnw(&s, &mine);
    for (unsigned k = 0; k < 3; k++) {
        memcpy(&f[k], obj[k] + JOIN_STNW_FLOAT, 4);
    }
    assert(f[0] == 0.0f && f[1] == -1.0f && f[2] == -1.0f && join_stnw_written == 1 && !join_stnw_equal &&
           !join_stnw_missing);
    join_stnw_mask = JOIN_STNW_STATION | JOIN_STNW_SHIP;
    join_admit_stnw(&s, &mine);
    for (unsigned k = 0; k < 3; k++) {
        memcpy(&f[k], obj[k] + JOIN_STNW_FLOAT, 4);
    }
    assert(f[0] == 0.0f && f[1] == 19.5f && f[2] == -1.0f && join_stnw_written == 1 && join_stnw_equal == 1);
    for (unsigned k = 0; k < 3; k++) {
        uint32_t l;
        memcpy(&l, obj[k] + 0xa10, 4);
        assert(l == level);
    }
    /* a ship whose whole qword SHPW writes is SHPW's */
    memcpy(obj[1] + JOIN_STNW_FLOAT, &load, 4);
    join_shpw_on = 1;
    join_admit_stnw(&s, &mine);
    memcpy(&f[1], obj[1] + JOIN_STNW_FLOAT, 4);
    assert(f[1] == -1.0f && join_stnw_equal == 1 && !join_stnw_written);
    join_shpw_on = 0;
    /* the joiner without the ship: missing */
    mine.nids = 1;
    join_admit_stnw(&s, &mine);
    assert(join_stnw_missing == 1 && join_stnw_equal == 1);
    free(s.shpw);
    join_stnw_mask = mask;
    join_shpw_on = shpw;
    join_world_find = find;
    join_world_map = map;
    puts("join STNW: the containers' float +0xa14 by kind PASS (synthetic)");
}
/* native_gate_join_dock_queues (join_world/dock_trace.h): a station with a waiting request, a bay below it;
 * bounded samples, both identity orders (the save's runtime order, the admission's portable order). */
static uint64_t tdq_key(uint64_t id, unsigned *klass) {
    *klass = id >= 0x300 && id <= 0x302 ? WORLD_KEY_SAVED : WORLD_KEY_NONE;
    return *klass == WORLD_KEY_NONE ? 0 : (id == 0x302 ? 0x1202 : id + 0x1000);
}
/* The path manager's pending removals: keys sorted whatever the tree's shape; a cycle, a short walk or too
 * many nodes refused. */
static void test_join_pending_removals(void) {
    _Alignas(16) unsigned char manager[0x120] = {0};
    uint64_t root[5] = {0}, left[5] = {0}, right[5] = {0};
    join_dq_removals sample, other;
    assert(!join_dq_read_removed(NULL, &sample));
    assert(join_dq_read_removed(manager, &sample) && !sample.count && !sample.seen);
    *(uint64_t *)(manager + 0x118) = 3;
    assert(!join_dq_read_removed(manager, &sample));
    *(void **)(manager + 0xf8) = root;
    root[1] = (uintptr_t)left;
    root[2] = (uintptr_t)right;
    root[4] = 0x301;
    left[4] = 0x300;
    right[4] = 0x302;
    assert(join_dq_read_removed(manager, &sample) && sample.seen == 3 && !sample.unknown);
    assert(sample.keys[0] == 0x1202 && sample.keys[1] == 0x1300 && sample.keys[2] == 0x1301);
    /* the same set with a different root */
    *(void **)(manager + 0xf8) = right;
    root[2] = 0;
    right[1] = (uintptr_t)root;
    assert(join_dq_read_removed(manager, &other) && !memcmp(&sample, &other, sizeof(sample)));
    left[4] = 0x7777;
    assert(join_dq_read_removed(manager, &other) && other.unknown == 1);
    root[1] = (uintptr_t)right;
    assert(!join_dq_read_removed(manager, &other)); /* a cycle */
    root[1] = 0;
    assert(!join_dq_read_removed(manager, &other)); /* short */
    *(uint64_t *)(manager + 0x118) = JOIN_DQ_REMOVED + 1;
    assert(!join_dq_read_removed(manager, &other) && !other.seen);
}
static void test_join_waiting_docks(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    const int on = join_dq_on;
    static _Alignas(16) unsigned char station[0xb00], bay[0x380];
    uint64_t head[2] = {0}, node[6] = {0};
    unsigned char *prior[3];
    memcpy(prior, tstnw_obj, sizeof(prior));
    memset(station, 0, sizeof(station));
    memset(bay, 0, sizeof(bay));
    tstnw_obj[0] = station;
    tstnw_obj[1] = NULL;
    tstnw_obj[2] = bay;
    join_world_find = tstnw_find;
    join_world_map = station;
    join_key = tdq_key;
    test_join_pending_removals();
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PATH_MANAGER), 8);
    _Alignas(16) unsigned char manager[0x120] = {0};
    *(unsigned char **)X4P(JOIN_PATH_MANAGER) = manager;
    *(void **)station = X4P(JOIN_VIEWF_STATION_VT);
    *(uint64_t *)(station + 8) = 0x300;
    *(void **)bay = X4P(JOIN_BAYS_VT);
    *(uint64_t *)(bay + 8) = 0x302;
    *(void **)(bay + 0x70) = station;
    bay[0x368] = 3;
    bay[0x36c] = 1;
    bay[0x370] = 17;
    head[0] = (uintptr_t)node;
    node[0] = (uintptr_t)head;
    node[2] = 0x301;
    node[3] = 0x100;
    node[4] = 0x302;
    *(void **)(station + 0x998) = head;
    station[0x9a0] = 1;
    station[0xa10] = 2;
    /* runtime order at the capture is the reverse of the portable order at the admission */
    join_id_rec ids[] = {{0x300, 0x1300, 0, 0}, {0x302, 0x1202, 0, 0}};
    join_tables t = {0};
    t.ids = ids;
    t.nids = 2;
    join_dq_line q;
    char out[768];
    assert(!join_dq_read(station, 3, &q) && join_dq_read(station, 0, &q) && q.seen == 1 && !q.short_list);
    assert(!join_dq_format(out, 8, 11, 0x1300, 0, &q) && join_dq_format(out, sizeof(out), 11, 0x1300, 0, &q));
    assert(strstr(
            out,
            "tick=11 id=1300 list=0 count=1 traffic=2 seen=1 unknown=0 short=0 requests=1301/1202/100/0\r\n"));
    /* all three lists carry the selected component */
    *(void **)(station + 0x9a8) = head;
    station[0x9b0] = 1;
    *(void **)(station + 0x9b8) = head;
    station[0x9c0] = 1;
    node[4] = 0;
    node[5] = 0x302;
    for (unsigned list = 0; list < 3; list++) {
        assert(join_dq_read(station, list, &q) && q.seen == 1 && !q.unknown && !q.first[0].wanted);
        assert(q.first[0].selector == 0x1202);
    }
    node[4] = 0x302;
    node[5] = 0x300;
    assert(join_dq_read(station, 2, &q) && !q.unknown && q.first[0].selector == 0x1300);
    assert(join_dq_format(out, sizeof(out), 11, 0x1300, 2, &q) &&
           strstr(out, "requests=1301/1202/100/1300\r\n"));
    node[5] = 0x7777;
    assert(join_dq_read(station, 2, &q) && q.unknown == 1 && !q.first[0].selector);
    station[0x9b0] = 0;
    station[0x9c0] = 0;
    node[5] = 0;
    station[0x9a0] = 2;
    assert(join_dq_read(station, 0, &q) && q.short_list && q.seen == 1);
    station[0x9a0] = 20;
    node[0] = (uintptr_t)node;
    assert(join_dq_read(station, 0, &q) && q.seen == JOIN_DQ_REQUESTS && q.count == 20);
    node[0] = (uintptr_t)head;
    station[0x9a0] = 1;
    node[4] = 0x7777;
    assert(join_dq_read(station, 0, &q) && q.unknown == 1 && !q.first[0].wanted);
    node[4] = 0x302;
    join_dq_on = 0;
    join_dq.base = 0;
    join_dq_start(11, NULL);
    assert(!join_dq.base);
    join_dq_on = 1;
    join_dq_start(11, &t);
    assert(join_dq.owners == 1 && join_dq.bays == 1 && !join_dq.truncated);
    assert(join_dq.owner[0].id.key == 0x1300 && join_dq.bay[0].id.key == 0x1202);
    assert(join_dq.owner[0].queues[0].count == 1 && join_dq.bay[0].owner == 0x1300);
    assert(ids[0].runtime == 0x300);
    qsort(t.ids, t.nids, sizeof(*t.ids), join_id_portable_cmp);
    join_dq_start(11, &t);
    assert(ids[0].runtime == 0x302);
    assert(join_dq.owners == 1 && join_dq.bays == 1 && !join_dq.truncated);
    assert(join_dq.bay[0].owner == 0x1300 && join_dq.bay[0].last.until == 17 &&
           join_dq.bay[0].last.flag == 1);
    assert(join_dq.owner[0].queues[0].count == 1 && !join_dq.owner[0].queues[1].count);
    station[0x9a0] = 0;
    bay[0x368] = 4;
    join_dq_step(11);
    assert(join_dq.bay[0].last.state == 3);
    join_dq_step(12);
    assert(join_dq.bay[0].last.state == 4 && !join_dq.owner[0].queues[0].count);
    bay[0x368] = 5;
    join_dq_step(11 + 543);
    assert(join_dq.bay[0].last.state == 5);
    bay[0x368] = 6;
    join_dq_step(11 + JOIN_DQ_STEPS);
    assert(join_dq.bay[0].last.state == 6);
    bay[0x368] = 7;
    join_dq_step(11 + JOIN_DQ_STEPS + 1);
    assert(join_dq.bay[0].last.state == 6);
    memcpy(X4P(JOIN_PATH_MANAGER), &saved_manager, 8);
    join_dq_start(1000, &t);
    assert(!join_dq.owners && !join_dq.bays);
    memset(&join_dq, 0, sizeof(join_dq));
    join_dq_on = on;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    memcpy(tstnw_obj, prior, sizeof(prior));
    puts("join diagnostic: waiting ships, mapped bays, bounded samples and admission reset PASS (synthetic)");
}
/* RCNT with kept boot events (synthetic memory): the reference of a kept event the session has no counterpart of is
 * no difference, and no count is written, whatever the difference. */
static void test_join_rcnt_kept(void) {
    _Alignas(16) static unsigned char obj[2][0x100], ev[2][0x40];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_tables s, mine;
    join_rcnt_rec rc[2];
    join_id_rec ids[2];
    join_evqt_rec q[1];
    join_bootev_item items[2];
    join_bootev_item *prior_items = join_bootev_items;
    const uint32_t prior_n = join_bootev_n;
    const int on = join_rcnt_on;
    const join_tables rx = join_rx.t;
    const double now = 30.0;
    memset(obj, 0, sizeof(obj));
    memset(ev, 0, sizeof(ev));
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(rc, 0, sizeof(rc));
    memset(ids, 0, sizeof(ids));
    memset(q, 0, sizeof(q));
    join_world_find = trc_find;
    join_world_map = obj;
    join_key = trc_key;
    for (unsigned k = 0; k < 2; k++) {
        const uint64_t runtime = 0x200u + k;
        const uint32_t count = k ? 6u : 4u, state = 2u;
        void *held = obj[k] + 0x38;
        const uintptr_t v = (uintptr_t)X4P(0x1000u),
                        evt = (uintptr_t)X4P(
                                0x2baf880u); /* an object's vtable in the image; an event class */
        memcpy(obj[k], &v, 8);
        memcpy(obj[k] + 8, &runtime, 8);
        memcpy(obj[k] + 0x40, &count, 4);
        memcpy(obj[k] + 0x44, &state, 4);
        memcpy(ev[k], &evt, 8);
        memcpy(ev[k] + JOIN_EVENT_CONTEXT, &held, 8);
        ids[k].runtime = runtime;
        ids[k].portable = 0x8000000000000200ull + k;
        rc[k].portable = ids[k].portable;
        rc[k].count = 3u;
        items[k].source = obj[k];
        items[k].event = ev[k];
        items[k].time = now;
    }
    /* the session has the class due for the second object alone */
    q[0].portable = rc[1].portable;
    q[0].cls = 0x2baf880u;
    memcpy(&q[0].time, &now, 8);
    join_rx.t.evqt = q;
    join_rx.t.nevqt = 1;
    s.rcnt = rc;
    s.nrcnt = 2;
    s.evqt = q; /* the same tables as join_rx.t's in a join */
    s.nevqt = 1;
    memcpy(&s.gate.game, &now, 8);
    mine.ids = ids;
    mine.nids = 2;
    join_bootev_items = items;
    join_bootev_n = 2;
    join_rcnt_on = 1;
    assert(join_rcnt_kept_refs(obj[0], now) == 1u && join_rcnt_kept_refs(obj[1], now) == 0u);
    join_admit_rcnt(&s, &mine);
    {
        uint32_t a, b;
        memcpy(&a, obj[0] + 0x40, 4);
        memcpy(&b, obj[1] + 0x40, 4);
        /* first: 4 with one unpaired kept reference -> equal; second: 6 with a paired one -> 3 more here */
        assert(a == 4u && b == 6u && join_rcnt_equal == 1 && join_rcnt_higher == 1 &&
               join_rcnt_held_objects == 1 && join_rcnt_held_refs == 1);
    }
    /* without kept events: the plain rule */
    {
        const uint32_t count = 5u;
        memcpy(obj[0] + 0x40, &count, 4);
        join_bootev_n = 0;
        join_admit_rcnt(&s, &mine);
        uint32_t a;
        memcpy(&a, obj[0] + 0x40, 4);
        assert(a == 5u && join_rcnt_higher == 2 && !join_rcnt_held_objects && !join_rcnt_event_objects);
    }
    join_bootev_items = prior_items;
    join_bootev_n = prior_n;
    join_rcnt_on = on;
    join_rx.t = rx;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    puts("join RCNT: the kept boot events' references PASS (synthetic)");
}
static void *trce_find(void *map, uint64_t runtime, unsigned mode) {
    (void)mode;
    return runtime >= 0x200u && runtime < 0x20cu ? (unsigned char *)map + (runtime - 0x200u) * 0x100u : NULL;
}
/* RCNT with waiting events (synthetic memory): an event holds a reference on its source, and the two PCs do not
 * wait for the same ones, so the counts are compared without them on both sides. No count is written (C33: a
 * holder of the joiner's own let go behind the admission, and the object lowered under it was deleted). */
static void test_join_rcnt_events(void) {
    static const struct {
        uint32_t own, queued, standins, count, events, payload;
        int more; /* here than there, the events aside; -9: not comparable */
    } row[12] = {
            {2, 1, 0, 1, 0, 0, 0}, /* the load's own event, none in the session */
            {1, 0, 0, 2, 1, 0, 0}, /* the session's event alone: its post brings the reference */
            {5, 2, 0, 3, 1, 0, 1}, /* events here and there, and one reference more here */
            {5, 2, 0, 1, 0, 0, 2}, /* two events and two holders of this PC's own */
            {3, 0, 0, 2, 0, 1, 1}, /* a payload record is no event of this object */
            {2, 0, 0, 1, 0, 0, 0}, /* a kept boot event the session has not due */
            {3, 0, 0, 2, 1, 0, 1}, /* a kept boot event the session has due as well, and one more here */
            {3, 1, 1, 1, 0, 0, 1}, /* a stand-in beside the event holds nothing */
            {1, 2, 0, 1, 0, 0, -9}, /* more events than references */
            {3, 0, 0, 1, 2, 0, -9}, /* the same in the package */
            {3, 1, 0, 1, 1, 0, 2}, /* the event is the session's only reference */
            {5, 1, 0, 1, 0, 0, -9}, /* a queue longer than EVQT walks (below) */
    };
    _Alignas(16) static unsigned char obj[12][0x100], queue[12][0x30], ev[2][0x40];
    static uint64_t node[12][2][6], event[12][2][4];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_bootev_item item[2], *prior_items = join_bootev_items;
    const uint32_t prior_n = join_bootev_n;
    const int on = join_rcnt_on;
    const join_tables rx = join_rx.t;
    const double now = 30.0;
    join_tables s, mine;
    join_rcnt_rec rc[13];
    join_id_rec ids[12];
    join_evqt_rec q[12];
    uint32_t nq = 0;
    memset(obj, 0, sizeof(obj));
    memset(queue, 0, sizeof(queue));
    memset(ev, 0, sizeof(ev));
    memset(item, 0, sizeof(item));
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(rc, 0, sizeof(rc));
    memset(ids, 0, sizeof(ids));
    memset(q, 0, sizeof(q));
    join_world_find = trce_find;
    join_world_map = obj;
    join_key = trc_key;
    for (unsigned k = 0; k < 12; k++) {
        const uint64_t runtime = 0x200u + k, queued = row[k].queued + row[k].standins;
        const uint32_t state = 2u;
        const uintptr_t v = (uintptr_t)X4P(0x1000u);
        void *tree = queue[k];
        memcpy(obj[k], &v, 8);
        memcpy(obj[k] + 8, &runtime, 8);
        memcpy(obj[k] + 0x40, &row[k].own, 4);
        memcpy(obj[k] + 0x44, &state, 4);
        for (unsigned i = 0; i < queued; i++) { /* a tree of right children, in the order of the walk */
            void *first = node[k][0], *holder = obj[k] + 0x38;
            node[k][i][0] = i ? (uintptr_t)node[k][i - 1] : (uintptr_t)queue[k];
            node[k][i][1] = node[k][i][2] = 0;
            node[k][i][5] = (uintptr_t)event[k][i];
            if (i) {
                node[k][i - 1][2] = (uintptr_t)node[k][i];
            }
            memset(event[k][i], 0, sizeof(event[k][i]));
            if (i >= row[k].standins) {
                memcpy(&event[k][i][2], &holder, 8);
            }
            memcpy(queue[k] + 0x20, &first, 8);
        }
        memcpy(queue[k] + 0x28, &queued, 8);
        if (k == 11) {
            const uint64_t many = JOIN_RCNT_QUEUED_MAX + 1u;
            memcpy(queue[k] + 0x28, &many, 8);
        }
        if (queued || k == 1) {
            memcpy(obj[k] + 0x20, &tree, 8); /* an object that never waited for one has no tree */
        }
        ids[k].runtime = runtime;
        rc[k].portable = ids[k].portable = 0x8000000000000200ull + k;
        rc[k].count = row[k].count;
        for (uint32_t i = 0; i < row[k].events + row[k].payload; i++) {
            q[nq].portable = rc[k].portable;
            q[nq].cls = 0x2baf880u;
            q[nq].flags = i < row[k].events ? 0u : JOIN_EVQT_PAYLOAD;
            memcpy(&q[nq].time, &now, 8);
            q[nq++].index = i;
        }
    }
    rc[12].portable = 0x800000000000020cull; /* the joiner has no such object */
    rc[12].count = 1;
    for (unsigned k = 0; k < 2; k++) { /* the kept boot events */
        const uintptr_t evt = (uintptr_t)X4P(0x2baf880u);
        void *held = obj[5 + k] + 0x38;
        memcpy(ev[k], &evt, 8);
        memcpy(ev[k] + JOIN_EVENT_CONTEXT, &held, 8);
        item[k].source = obj[5 + k];
        item[k].event = ev[k];
        item[k].time = now;
    }
    s.rcnt = rc;
    s.nrcnt = 13;
    s.evqt = q;
    s.nevqt = nq;
    memcpy(&s.gate.game, &now, 8);
    mine.ids = ids;
    mine.nids = 12;
    join_rx.t.evqt = q;
    join_rx.t.nevqt = nq;
    join_bootev_items = item;
    join_bootev_n = 2;
    join_rcnt_on = 1;
    join_admit_rcnt(&s, &mine);
    unsigned equal = 0, higher = 0, kept = 0;
    for (unsigned k = 0; k < 12; k++) {
        uint32_t left;
        memcpy(&left, obj[k] + 0x40, 4);
        assert(left == row[k].own);
        equal += !row[k].more;
        higher += row[k].more > 0;
        kept += row[k].more == -9;
    }
    assert(equal == 3 && higher == 6 && kept == 3);
    assert(join_rcnt_equal == equal && join_rcnt_higher == higher && join_rcnt_kept == kept && join_rcnt_missing == 1);
    assert(join_rcnt_event_objects == 5 && join_rcnt_event_refs == 6 && join_rcnt_event_alone == 1);
    assert(join_rcnt_held_objects == 1 && join_rcnt_held_refs == 1);
    join_rcnt_on = 0;
    join_admit_rcnt(&s, &mine);
    assert(!join_rcnt_event_objects && !join_rcnt_event_refs && !join_rcnt_event_alone);
    join_bootev_items = prior_items;
    join_bootev_n = prior_n;
    join_rcnt_on = on;
    join_rx.t = rx;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    puts("join RCNT: counted without the waiting events of either side PASS (synthetic)");
}
static void *tvkr_find(void *map, uint64_t runtime, unsigned mode) {
    (void)mode;
    return runtime >= 0x200u && runtime < 0x205u ? (unsigned char *)map + (runtime - 0x200u) * 0x200u : NULL;
}
/* VIEWK's references (synthetic memory; C37): a child cut out of a view gives the view's one back, its last one
 * stays, a child the view keeps and a view that is the session's already lose none. */
static void test_join_viewk_refs(void) {
    _Alignas(16) static unsigned char obj[5][0x200];
    static const uint32_t own[5] = {9, 3, 3, 1, 3}, left[5] = {9, 2, 3, 1, 2};
    static uint64_t cut[4], same[2];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const uint32_t cur = join_view_index();
    join_tables s, mine;
    join_viewk_rec vk[2];
    join_viewkc_rec kid[3];
    join_id_rec ids[5];
    memset(obj, 0, sizeof(obj));
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(vk, 0, sizeof(vk));
    memset(kid, 0, sizeof(kid));
    memset(ids, 0, sizeof(ids));
    join_world_find = tvkr_find;
    join_world_map = obj;
    for (unsigned k = 0; k < 5; k++) {
        const uint64_t runtime = 0x200u + k;
        const uintptr_t v = (uintptr_t)X4P(0x1000u);
        memcpy(obj[k], &v, 8);
        memcpy(obj[k] + 8, &runtime, 8);
        memcpy(obj[k] + JOIN_REF_COUNT, &own[k], 4);
        ids[k].runtime = runtime;
        ids[k].portable = 0x40u + k; /* the save's: RCNT carries none of them */
    }
    for (unsigned k = 0; k < 4; k++) {
        cut[k] = (uintptr_t)obj[k + 1];
    }
    same[0] = (uintptr_t)obj[1];
    same[1] = (uintptr_t)obj[4];
    for (uint32_t rel = 0; rel < 2; rel++) {
        unsigned char *at = obj[0] + JOIN_VIEW_SLOTS + (size_t)(cur ^ rel) * 0x80u + JOIN_VIEW_CHILDREN;
        const uint64_t *list = rel ? same : cut;
        const uintptr_t begin = (uintptr_t)list, end = begin + (rel ? sizeof(same) : sizeof(cut));
        memcpy(at, &begin, 8);
        memcpy(at + 8, &end, 8);
        memcpy(at + 16, &end, 8); /* its capacity */
        vk[rel].portable = 0x40u;
        vk[rel].rel = rel;
        vk[rel].count = rel ? 2u : 1u;
    }
    kid[0].child = 0x42u; /* the session's current view has the second child alone */
    kid[1].child = 0x41u;
    kid[2].child = 0x44u;
    s.viewk = vk;
    s.nviewk = 2;
    s.viewkc = kid;
    s.nviewkc = 3;
    mine.ids = ids;
    mine.nids = 5;
    join_admit_viewk(&s, &mine);
    assert(cut[0] == (uintptr_t)obj[2]);
    for (unsigned k = 0; k < 5; k++) {
        uint32_t count;
        memcpy(&count, obj[k] + JOIN_REF_COUNT, 4);
        assert(count == left[k]);
    }
    assert(join_viewk_given == 2 && join_viewk_last == 1);
    join_admit_viewk(&s, &mine); /* the views are the session's now: nothing more is given */
    assert(!join_viewk_given && !join_viewk_last);
    join_world_find = find;
    join_world_map = map;
    puts("join VIEWK: a child cut out of a view gives its reference back PASS (synthetic)");
}
static unsigned char *tks_class_of[2];
static uint32_t tks_class[2];
static int tks_isa(unsigned char *object, uint32_t klass) {
    for (unsigned k = 0; k < 2; k++) {
        if (tks_class_of[k] == object) {
            return tks_class[k] == klass;
        }
    }
    return 0;
}
static uint64_t tks_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime;
}
static void test_join_keep_stamps(void) {
    _Alignas(16) static unsigned char object[2][0x300], controller[2][0x100];
    void (*call)(void *, uint32_t, const uint32_t *) = join_pcf_call;
    unsigned char *prior = image;
    const uint64_t issued = stats.issued;
    unsigned char *fake = VirtualAlloc(NULL, 0x3900000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(fake); /* the read selector's place in a synthetic image */
    const uint32_t flags = 8u;
    uint32_t cursor;
    memset(object, 0, sizeof(object));
    memset(controller, 0, sizeof(controller));
    for (unsigned k = 0; k < 2; k++) {
        void *p = controller[k];
        memcpy(object[k] + JOIN_CONTROLLER, &p, 8);
    }
    image = fake;
    join_pcf_call = tks_call;
    tks_controller = controller[0];
    tks_write = ~0u;
    tks_calls = 0;
    {
        const uint32_t bank = 1u;
        memcpy(X4P(JOIN_KS_SELECTOR), &bank, 4);
    }
    join_ks_controller[0] = controller[0];
    join_ks_n = 1;
    InterlockedExchange64(&join_ks_tick, 686);
    InterlockedExchange64(&join_ks_seen, 0);
    InterlockedExchange64(&join_ks_kept, 0);
    /* in step T+1 a listed controller whose cursor is the other bank: the engine's call sees the read bank,
     * the cursor comes back */
    stats.issued = 686;
    cursor = 0u;
    memcpy(controller[0] + JOIN_KS_CURSOR, &cursor, 4);
    join_pcf_hook(object[0], 0, &flags);
    memcpy(&cursor, controller[0] + JOIN_KS_CURSOR, 4);
    assert(tks_calls == 1 && tks_seen_cursor == 1u && cursor == 0u && join_ks_seen == 1 && join_ks_kept == 1);
    /* its cursor already the read bank: nothing to hold */
    cursor = 1u;
    memcpy(controller[0] + JOIN_KS_CURSOR, &cursor, 4);
    join_pcf_hook(object[0], 0, &flags);
    memcpy(&cursor, controller[0] + JOIN_KS_CURSOR, 4);
    assert(tks_calls == 2 && tks_seen_cursor == 1u && cursor == 1u && join_ks_seen == 2 && join_ks_kept == 1);
    /* a controller that is not listed, and the cursor value 2 (never refreshed) of a listed one */
    tks_controller = controller[1];
    cursor = 0u;
    memcpy(controller[1] + JOIN_KS_CURSOR, &cursor, 4);
    join_pcf_hook(object[1], 0, &flags);
    assert(tks_calls == 3 && tks_seen_cursor == 0u && join_ks_seen == 2);
    tks_controller = controller[0];
    cursor = 2u;
    memcpy(controller[0] + JOIN_KS_CURSOR, &cursor, 4);
    join_pcf_hook(object[0], 0, &flags);
    memcpy(&cursor, controller[0] + JOIN_KS_CURSOR, 4);
    assert(tks_calls == 4 && tks_seen_cursor == 1u && cursor == 2u && join_ks_kept == 2);
    /* the engine wrote another cursor inside the call: left as written */
    cursor = 0u;
    memcpy(controller[0] + JOIN_KS_CURSOR, &cursor, 4);
    tks_write = 0u;
    join_pcf_hook(object[0], 0, &flags);
    memcpy(&cursor, controller[0] + JOIN_KS_CURSOR, 4);
    assert(cursor == 0u && join_ks_kept == 3);
    tks_write = 7u;
    join_pcf_hook(object[0], 0, &flags);
    memcpy(&cursor, controller[0] + JOIN_KS_CURSOR, 4);
    assert(cursor == 7u);
    tks_write = ~0u;
    /* any other step: the plain call */
    stats.issued = 687;
    cursor = 0u;
    memcpy(controller[0] + JOIN_KS_CURSOR, &cursor, 4);
    join_pcf_hook(object[0], 0, &flags);
    assert(tks_seen_cursor == 0u && join_ks_seen == 5);
    /* no object, an object without a controller */
    stats.issued = 686;
    {
        const LONG64 seen = join_ks_seen;
        const uint32_t calls = tks_calls;
        void *none = NULL;
        join_pcf_hook(NULL, 0, &flags);
        memcpy(object[1] + JOIN_CONTROLLER, &none, 8);
        join_pcf_hook(object[1], 0, &flags);
        assert(tks_calls == calls + 2u && join_ks_seen == seen);
    }
    /* the session's PEND and SPEC lookups (sorted by portable ID) */
    {
        join_tables s;
        memset(&s, 0, sizeof(s));
        join_pend_rec pend[3] = {{0x10u, 0x19u, 0}, {0x20u, 0u, 0}, {0x30u, 4u, 0}};
        join_spec_rec spec[3];
        memset(spec, 0, sizeof(spec));
        spec[0].portable = 0x10u;
        spec[0].kind = 2u;
        spec[1].portable = 0x10u;
        spec[1].kind = 7u;
        spec[2].portable = 0x40u;
        spec[2].kind = 7u;
        s.pend = pend;
        s.npend = 3;
        s.spec = spec;
        s.nspec = 3;
        assert(join_ks_session_pending(&s, 0x10u) && !join_ks_session_pending(&s, 0x20u) &&
               join_ks_session_pending(&s, 0x30u) && !join_ks_session_pending(&s, 0x25u));
        assert(join_ks_session_spec(&s, 0x10u) == 0u && join_ks_session_spec(&s, 0x40u) == 2u &&
               join_ks_session_spec(&s, 0x20u) == 3u && join_ks_session_spec(&s, 0x50u) == 3u);
    }
    /* the specification rule on a chain ship < zone < sector < galaxy (runtime ID = portable ID through the
     * stand-in key): a galaxy entry for the sector's class stops at the sector (its children, the zones, are
     * the last to get it); an entry for every class reaches all; an entry on the parent reaches whatever the
     * parent's class; one that is not due reaches nothing */
    {
        _Alignas(16) static unsigned char chain[4][0x80];
        join_tables s;
        join_spec_rec spec[2];
        const double none = -0.5, t = 30.0, later = 40.0;
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        int (*isa)(unsigned char *, uint32_t) = join_ks_isa;
        memset(chain, 0, sizeof(chain));
        memset(&s, 0, sizeof(s));
        memset(spec, 0, sizeof(spec));
        join_key = tks_key;
        join_ks_isa = tks_isa;
        for (unsigned k = 0; k < 4; k++) {
            const uint64_t runtime = 0x100u + k;
            void *parent = k < 3 ? chain[k + 1] : NULL;
            memcpy(chain[k] + 8, &runtime, 8);
            memcpy(chain[k] + JOIN_PARENT, &parent, 8);
        }
        tks_class_of[0] = chain[2];
        tks_class[0] = 0x58u;
        tks_class_of[1] = chain[1];
        tks_class[1] = 0x6du; /* the sector is of class 0x58, the zone of 0x6d */
        s.spec = spec;
        s.nspec = 1;
        spec[0].portable = 0x103u;
        spec[0].kind = 1u;
        spec[0].flags = 0x6bu;
        spec[0].klass = 0x58u;
        memcpy(&spec[0].last, &t, 8);
        assert(!join_ks_under_spec(&s, chain[0],
                                   30.03)); /* the galaxy's entry stopped at the sector: not the ship */
        assert(join_ks_under_spec(&s, chain[1], 30.03)); /* the zone, a child of the sector, still gets it */
        spec[0].klass = JOIN_KS_ANY;
        assert(join_ks_under_spec(&s, chain[0], 30.03)); /* an entry for every class reaches the ship */
        spec[0].klass = 0x77u;
        assert(join_ks_under_spec(&s, chain[0], 30.03)); /* a class nobody on the way is of */
        spec[0].klass = 0x58u;
        memcpy(&spec[0].last, &later, 8);
        assert(!join_ks_under_spec(&s, chain[1], 30.03)); /* not due */
        memcpy(&spec[0].last, &t, 8);
        memcpy(&spec[0].interval, &none, 8);
        spec[0].flags = 0u;
        assert(!join_ks_under_spec(&s, chain[1], 30.03)); /* no flags */
        spec[0].flags = 2u;
        spec[0].portable = 0x101u;
        spec[0].klass = 0x6du;
        assert(join_ks_under_spec(&s, chain[0], 30.03)); /* the parent's own entry, the parent of its class */
        spec[0].portable = 0x102u;
        assert(join_ks_under_spec(
                &s, chain[0],
                30.03)); /* the sector's entry for zones: the zone's children are the last to get it */
        tks_class_of[0] = chain[2];
        tks_class[0] = 0x6du;
        spec[0].portable = 0x103u; /* now part < ship < zone < sector, the sector's entry for zones */
        assert(!join_ks_under_spec(&s, chain[0], 30.03) &&
               join_ks_under_spec(&s, chain[1], 30.03)); /* the ship gets it, its part does not */
        s.nspec = 0;
        assert(!join_ks_under_spec(&s, chain[0], 30.03));
        join_key = key;
        join_ks_isa = isa;
    }
    join_ks_n = 0;
    InterlockedExchange64(&join_ks_tick, 0);
    InterlockedExchange64(&join_ks_seen, 0);
    InterlockedExchange64(&join_ks_kept, 0);
    join_pcf_call = call;
    image = prior;
    stats.issued = issued;
    assert(VirtualFree(fake, 0, MEM_RELEASE));
    puts("join keep stamps: the republication's hold in step T+1 and the session lookups PASS (synthetic)");
}
static void test_join_anis(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tanis_find;
    join_world_map = tanis_obj;
    _Alignas(16) static unsigned char seq[3][JOIN_ANIS_SEQ], unit[3][0x58], tmpl[0x40], stage[3][0x100],
            container[0x60];
    static uintptr_t heap[8];
    memset(tanis_obj, 0, sizeof(tanis_obj));
    memset(seq, 0, sizeof(seq));
    memset(unit, 0, sizeof(unit));
    memset(tmpl, 0, sizeof(tmpl));
    memset(stage, 0, sizeof(stage));
    memset(container, 0, sizeof(container));
    for (unsigned k = 0; k < 2; k++) {
        uint64_t runtime = 0xd0u + k;
        memcpy(tanis_obj[k] + 8, &runtime, 8);
    }
    {
        void *p = container;
        memcpy(tanis_obj[0] + JOIN_ANIS_CONTAINER, &p, 8);
        p = seq[0];
        memcpy(container, &p, 8);
        p = seq[0] + 3 * JOIN_ANIS_SEQ;
        memcpy(container + 8, &p, 8);
    }
    {
        void *p = stage[0];
        memcpy(tmpl + 0x28, &p, 8);
        p = stage[0] + sizeof(stage);
        memcpy(tmpl + 0x30, &p, 8);
    }
    {
        const float len[3] = {2.0f, 5.0f, 1.5f};
        for (unsigned k = 0; k < 3; k++) {
            uint64_t key = 0xa0u + k;
            memcpy(stage[k] + 0xa0, &len[k], 4);
            memcpy(stage[k], &key, 8);
        }
    }
    static uint64_t ustate[2] = {0xa1u, 0xa2u};
    const double none = -1.0;
    for (unsigned k = 0; k < 3; k++) {
        void *p = X4P(JOIN_ANIS_UNIT_VT);
        memcpy(unit[k], &p, 8);
        p = seq[k];
        memcpy(unit[k] + 8, &p, 8);
        p = tmpl;
        memcpy(seq[k] + 0x48, &p, 8);
        p = unit[k];
        memcpy(seq[k] + 0x50, &p, 8);
        p = &ustate[k ? 1 : 0];
        memcpy(unit[k] + 0x28, &p, 8);
        memcpy(seq[k] + 0x68, &none, 8);
        memcpy(seq[k] + 0x78, &none, 8);
        memcpy(seq[k] + 0x80, &none, 8);
        seq[k][0x88] = 1;
    }
    {
        uint64_t cap = 4, count = 1;
        void *p = stage[1];
        double start = 100.0, cached = 99.0; /* sequence 0: one inline stage, a cache, a pointer at +0x70 */
        memcpy(seq[0] + 0x30, &cap, 8);
        memcpy(seq[0] + 0x38, &count, 8);
        memcpy(seq[0] + 0x10, &p, 8);
        memcpy(seq[0] + 0x08, &start, 8);
        memcpy(seq[0] + 0x68, &cached, 8);
        memcpy(seq[0] + 0x60, &p, 8);
        memcpy(seq[0] + 0x70, &p, 8);
    }
    seq[1][0x88] = 0; /* sequence 1: not made */
    {
        uint64_t cap = 8, count = 2;
        void *p = heap;
        double start = 50.0;
        heap[0] = (uintptr_t)stage[0];
        heap[1] = (uintptr_t)stage[2]; /* sequence 2: two stages on the heap */
        memcpy(seq[2] + 0x30, &cap, 8);
        memcpy(seq[2] + 0x38, &count, 8);
        memcpy(seq[2] + 0x10, &p, 8);
        memcpy(seq[2] + 0x08, &start, 8);
    }
    static join_id_rec ids[2];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 2; k++) {
        ids[k].runtime = 0xd0u + k;
        ids[k].portable = 0x10d0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    join_capture_anis(&t);
    assert(t.nanis == 2 && t.anis[0].portable == 0x10d0u && t.anis[0].part == 0 && t.anis[0].stages == 1 &&
           t.anis[0].first == 1 && t.anis[0].flags == 1 && t.anis[1].part == 2 && t.anis[1].stages == 2 &&
           t.anis[1].first == 0 && t.anis[0].sig != t.anis[1].sig);
    {
        double start;
        memcpy(&start, &t.anis[0].start, 8);
        assert(start == 100.0 && t.anis[0].w78 == 0xbff0000000000000ull && t.anis[0].w70 == 1 &&
               !t.anis[1].w70);
    }
    assert(t.anis[0].keys[0] == 0xa1u && !t.anis[0].keys[1] && t.anis[0].state == 0xa1u &&
           t.anis[1].keys[0] == 0xa0u && t.anis[1].keys[1] == 0xa2u && t.anis[1].state == 0xa2u &&
           !t.anis[0].next && !t.anis[0].pending && !t.nanil);
    assert(join_anis_cmp(&t.anis[0], &t.anis[1]) < 0); /* the records' order is the package's */
    { /* the look behind a join: three parts, two of them made; told again when one changes or goes */
        uint64_t state = 0;
        void *p;
        memset(&join_look, 0, sizeof(join_look));
        join_look_anims_take(&t);
        assert(join_look_at.anims_n == 3 && join_look_at.anims[0].runtime == 0xd0u);
        join_look_anim_rows(900);
        assert(join_look.anims == 2 && join_look_at.anims[0].hash && !join_look_at.anims[1].hash);
        join_look_anim_rows(901);
        assert(join_look.anims == 2);
        memcpy(&p, unit[2] + JOIN_LOOK_ANIM_STATES, 8);
        memcpy(unit[2] + JOIN_LOOK_ANIM_STATES, &state, 8);
        join_look_anim_rows(902);
        assert(join_look.anims == 3);
        memcpy(unit[2] + JOIN_LOOK_ANIM_STATES, &p, 8);
        seq[0][JOIN_LOOK_ANIM_MADE] = 0;
        join_look_anim_rows(903);
        assert(join_look.anims == 5 && !join_look_at.anims[0].hash);
        seq[0][JOIN_LOOK_ANIM_MADE] = 1;
        join_look_at.anims_n = 0;
    }
    /* the session's records: sequence 0 started at 80, sequence 2 with another queue */
    static join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 2;
    static join_anis_rec g[2];
    memcpy(g, t.anis, sizeof(g));
    free(t.anis);
    {
        double start = 80.0;
        memcpy(&g[0].start, &start, 8);
        g[0].first = 9;
    }
    g[1].sig ^= 1u;
    g[1].start = 1; /* another first index alone is the same queue */
    s.anis = g;
    s.nanis = 2;
    join_anis_on = 0;
    join_admit_anis(&s, &mine);
    {
        double start;
        memcpy(&start, seq[0] + 0x08, 8);
        assert(join_anis_apart == 1 && !join_anis_written && join_anis_shape == 1 && !join_anis_equal &&
               !join_anis_missing && !join_anis_absent && start == 100.0);
    }
    assert(strstr(join_anis_refused, "10d0/2/2:a0>2:a0") && join_anis_kind[2] == 1 &&
           join_anis_kind[3] == 1 && !join_anis_kind[0] && !join_anis_kind[1] && !join_anis_kind[4]);
    join_anis_on = 1;
    join_admit_anis(&s, &mine);
    {
        double start, cached, two;
        uint64_t w70;
        memcpy(&start, seq[0] + 0x08, 8);
        memcpy(&cached, seq[0] + 0x68, 8);
        memcpy(&w70, seq[0] + 0x70, 8);
        memcpy(&two, seq[2] + 0x08, 8);
        assert(join_anis_apart == 1 && join_anis_written == 1 && join_anis_shape == 1 && start == 80.0 &&
               cached == -1.0 && !w70 && two == 50.0);
    } /* the saver's pointer is not written */
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " anis=1:1:1:0:0:1:0 anis_cap=") &&
               strstr(status, " anis_kinds=0:0:1:1:0 "));
    }
    join_admit_anis(&s, &mine);
    assert(join_anis_equal == 1 && !join_anis_apart && !join_anis_written &&
           join_anis_shape == 1); /* again: equal */
    g[0].state = 0xa9u;
    g[1].keys[0] = 0xa7u;
    join_admit_anis(&s, &mine);
    assert(join_anis_kind[4] == 1 && join_anis_kind[1] == 1 &&
           join_anis_equal == 1); /* another state, another first key */
    g[0].state = 0xa1u;
    g[1].keys[0] = 0xa0u;
    /* native_gate_join_anis_state: sequence 0's unit to the session's state 0xa2 with the queue [0xa2, 0xa0]
     * from 70 and the next state 0xa1; the state through X4's calls (here a stand-in that sets +0x28), the
     * queue written inline; a listener made */
    {
        void (*set)(unsigned char *, unsigned char *, unsigned char *) = join_anis_set;
        int (*make)(unsigned char *, uint32_t, unsigned char *, unsigned) = join_anil_make;
        void (*push)(unsigned char *, uintptr_t) = join_anis_push;
        join_anis_push = tanis_push;
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        const uint64_t allocs = join_ids_list.allocs;
        join_anis_set = tanis_set;
        join_anil_make = tanis_make;
        join_key = tanis_key;
        static uintptr_t states[2];
        states[0] = (uintptr_t)&ustate[0];
        states[1] = (uintptr_t)&ustate[1];
        static uintptr_t statevec[2];
        statevec[0] = (uintptr_t)&states[0];
        statevec[1] = (uintptr_t)&states[2];
        {
            void *p = statevec;
            for (unsigned k = 0; k < 3; k++) {
                memcpy(unit[k] + 0x38, &p, 8);
            }
        }
        {
            double start = 70.0;
            memcpy(&g[0].start, &start, 8);
        }
        g[0].state = 0xa2u;
        g[0].next = 0xa1u;
        g[0].stages = 2;
        g[0].keys[0] = 0xa2u;
        g[0].keys[1] = 0xa0u;
        g[0].sig ^= 5u;
        g[0].pending = 1;
        g[0].flags = 5;
        static join_anil_rec gl[2];
        memset(gl, 0, sizeof(gl));
        gl[0].portable = 0x10d0u;
        gl[0].part = 0;
        gl[0].cls = JOIN_ANIL_COCKPIT_VT;
        gl[0].flag = 1;
        gl[0].target = 0x10d1u;
        gl[1] = gl[0];
        gl[1].place = 1;
        gl[1].cls = JOIN_ANIT_DOOR_VT; /* a door without a record of its container */
        s.anil = gl;
        s.nanil = 2;
        tanis_sets = tanis_made = 0;
        join_anis_state_on = 0;
        join_admit_anis(&s, &mine);
        assert(!tanis_sets && !tanis_made && join_anis_shape == 2 && join_anil_conflict == 1 &&
               !join_anis_restated); /* off: counted, nothing set */
        join_anis_state_on = 1;
        join_admit_anis(&s, &mine);
        {
            uintptr_t st = 0, nx = 0, q0 = 0, q1 = 0;
            uint64_t count = 0;
            double start;
            memcpy(&st, unit[0] + 0x28, 8);
            memcpy(&nx, unit[0] + 0x30, 8);
            memcpy(&q0, seq[0] + 0x10, 8);
            memcpy(&q1, seq[0] + 0x18, 8);
            memcpy(&count, seq[0] + 0x38, 8);
            memcpy(&start, seq[0] + 0x08, 8);
            assert(tanis_sets == 1 && tanis_load_seen == 1 && !join_ids_admit_load &&
                   st == (uintptr_t)&ustate[1] && nx == (uintptr_t)&ustate[0] && q0 == (uintptr_t)stage[2] &&
                   q1 == (uintptr_t)stage[0] && count == 2 && start == 70.0 && seq[0][0x88] == 5);
            assert(join_anis_restated == 1 && join_anis_requeued == 2 && !join_anis_drift &&
                   !join_anis_unplaced &&
                   join_anis_ids == 3); /* sequence 2: its queue written again, no state call */
            assert(tanis_made == 1 && tanis_made_unit == unit[0] && tanis_made_target == tanis_obj[1] &&
                   tanis_made_flag == 1 && join_anil_made == 1 && join_anil_unknown == 1);
        }
        {
            char status[8192];
            assert(join_status(status, sizeof(status)) &&
                   strstr(status, " anis_state=1:1:2:0:0:3 anis_why=0:0:0:0:0 anil=1:0:1:0 anil_cap="));
        }
        /* the capture reads the unit back as the session's record: the queue's keys, the states, a waiting
         * listener */
        {
            void *p = tanis_listener;
            uintptr_t vt = (uintptr_t)X4P(JOIN_ANIL_COCKPIT_VT);
            uint64_t target = 0xd1u;
            memcpy(tanis_listener, &vt, 8);
            memcpy(tanis_listener + 0x18, &target, 8);
            tanis_listener[0x20] = 1;
            tanis_pending[0] = (uintptr_t)p;
            p = &tanis_pending[0];
            memcpy(unit[0] + 0x40, &p, 8);
            p = &tanis_pending[1];
            memcpy(unit[0] + 0x48, &p, 8);
        }
        {
            join_tables t2;
            memset(&t2, 0, sizeof(t2));
            t2.ids = ids;
            t2.nids = 2;
            join_capture_anis(&t2);
            assert(t2.nanis == 2 && t2.anis[0].stages == 2 && t2.anis[0].keys[0] == 0xa2u &&
                   t2.anis[0].keys[1] == 0xa0u && t2.anis[0].state == 0xa2u && t2.anis[0].next == 0xa1u &&
                   t2.anis[0].pending == 1 && t2.nanil == 1 && t2.anil[0].portable == 0x10d0u &&
                   !t2.anil[0].part && !t2.anil[0].place && t2.anil[0].cls == JOIN_ANIL_COCKPIT_VT &&
                   t2.anil[0].flag == 1 && t2.anil[0].target == 0x10d1u);
            free(t2.anis);
            free(t2.anil);
        }
        s.nanil = 1;
        g[0].sig =
                0; /* equal listeners now; the queue's signature is the capture's business: recompute through a capture */
        {
            join_tables t3;
            memset(&t3, 0, sizeof(t3));
            t3.ids = ids;
            t3.nids = 2;
            join_capture_anis(&t3);
            g[0].sig = t3.anis[0].sig;
            g[0].first = t3.anis[0].first;
            free(t3.anis);
            free(t3.anil);
        }
        tanis_sets = tanis_made = 0;
        join_admit_anis(&s, &mine);
        assert(!tanis_sets && !tanis_made && join_anil_equal == 1 && join_anis_equal == 1 &&
               !join_anis_restated);
        /* a state the joiner's unit lacks: unplaced, nothing written */
        g[0].state = 0xafu;
        join_admit_anis(&s, &mine);
        assert(!tanis_sets && join_anis_unplaced == 1 && join_anis_why[2] == 1);
        s.anil = NULL;
        s.nanil = 0;
        /* a queue longer than the record carries: left, by its reason */
        g[0].state = 0xa2u;
        g[0].stages = JOIN_ANIS_KEYS + 1u;
        join_admit_anis(&s, &mine);
        assert(join_anis_unplaced == 1 && join_anis_why[0] == 1 && !join_anis_why[2]);
        {
            char status[8192];
            assert(join_status(status, sizeof(status)) && strstr(status, " anis_why=1:0:0:0:0 "));
        }
        join_anis_state_on = 0;
        join_anis_set = set;
        join_anil_make = make;
        join_anis_push = push;
        join_key = key;
        join_ids_list.allocs = allocs;
    }
    /* a unit that does not point back at its sequence: no sequence (the session's record is absent here) */
    {
        void *p = seq[1];
        memcpy(unit[0] + 8, &p, 8);
        join_admit_anis(&s, &mine);
        assert(!join_anis_equal && join_anis_shape == 1 && join_anis_absent == 1);
        p = seq[0];
        memcpy(unit[0] + 8, &p, 8);
    }
    /* a sequence the session has no record for: missing; an array of another size: left */
    s.nanis = 1;
    g[0].portable = 0x10d9u;
    join_admit_anis(&s, &mine);
    assert(join_anis_missing == 2 && join_anis_absent == 1);
    {
        void *p = seq[0] + 3 * JOIN_ANIS_SEQ - 8;
        memcpy(container + 8, &p, 8);
        join_admit_anis(&s, &mine);
        assert(!join_anis_missing && join_anis_absent == 1);
    }
    join_anis_on = 0;
    join_world_find = find;
    join_world_map = map;
    printf("join ANIS: a made sequence's queue and start captured; the session's start written where the queue is the same, others counted PASS\n");
}
/* LSTN (j1-386): a source's listener vector for one event type, keyed listeners (here components) put into
 * the session's order in the slots they hold; a key the joiner lacks orders the common ones (partial); a key
 * twice leaves the vector. */
static unsigned char tlstn_obj[5][0x40], tlstn_table[16], tlstn_entries[2][0x28];
static unsigned char *tlstn_vec[8];
static void *tlstn_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xa0u && runtime < 0xa5u ? tlstn_obj[runtime - 0xa0u] : NULL;
}
static uint64_t tlstn_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
/* LSTN, story cues: a source's listener vector of cues and a cue's list of the cues waiting for its events,
 * captured, then shuffled as a load leaves them: both back in the session's order, a cue listed twice included. */
static unsigned char tlstn_cue[5][0x2a0];
static struct {
    unsigned char *cue;
    uint32_t event, capacity;
} tlstn_wait[4];
static void *tlstn_cue_find(void *map, uint64_t runtime, unsigned mode) {
    if (runtime >= 0xc0u && runtime < 0xc5u) { /* as in X4: a cue's entry has no component's mark */
        return mode & 4u ? NULL : tlstn_cue[runtime - 0xc0u];
    }
    return tlstn_find(map, runtime, mode);
}
static void tlstn_cues_put(const unsigned *vector, const unsigned *waits, const uint32_t *events) {
    for (unsigned k = 0; k < 4; k++) {
        tlstn_vec[k] = tlstn_cue[vector[k]];
        tlstn_wait[k].cue = tlstn_cue[waits[k]];
        tlstn_wait[k].event = events[k];
        tlstn_wait[k].capacity = 0x5a5a5a5au; /* the pair's last word: left alone */
    }
}
static void test_join_lstn_cues(void) {
    join_world_find = tlstn_cue_find;
    void *vt = X4P(JOIN_LSTN_CUE_VT), *p;
    static join_cuei_rec cues[5];
    memset(tlstn_cue, 0, sizeof(tlstn_cue));
    memset(cues, 0, sizeof(cues));
    for (unsigned k = 0; k < 5; k++) {
        const uint64_t runtime = 0xc0u + k;
        memcpy(tlstn_cue[k], &vt, 8);
        memcpy(tlstn_cue[k] + 8, &runtime, 8);
        cues[k].runtime = runtime;
    }
    p = tlstn_vec + 4;
    memcpy(tlstn_entries[1] + 0x10, &p, 8);
    p = tlstn_wait;
    memcpy(tlstn_cue[0] + JOIN_LSTN_WAIT_AT, &p, 8);
    p = tlstn_wait + 4;
    memcpy(tlstn_cue[0] + JOIN_LSTN_WAIT_AT + 8, &p, 8);
    static const unsigned vector[4] = {3, 1, 3, 2}, waits[4] = {4, 2, 4, 1};
    static const unsigned loaded_vector[4] = {1, 2, 3, 3}, loaded_waits[4] = {1, 2, 4, 4};
    static const uint32_t events[4] = {7, 7, 9, 7}, loaded_events[4] = {7, 7, 7, 9};
    static join_tables t, mine;
    static join_id_rec ids[1];
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    ids[0].runtime = 0xa0u;
    ids[0].portable = 0x10a0u;
    t.ids = mine.ids = ids;
    t.nids = mine.nids = 1;
    t.cuei = cues;
    t.ncuei = 5;
    tlstn_cues_put(vector, waits, events);
    join_capture_lstn(&t);
    assert(t.nlstn == 8 && !join_lstn_over);
    unsigned waiting = 0;
    for (uint32_t i = 0; i < t.nlstn; i++) {
        const join_lstn_rec *r = &t.lstn[i];
        assert(r->kind == JOIN_LSTN_CUE && !r->flags && (!i || join_lstn_cmp(r - 1, r) < 0));
        if (r->type == JOIN_LSTN_WAITING) {
            assert(r->source == 0xc0u && r->owner == 0xc0u + waits[r->index] && r->script == events[r->index]);
            ++waiting;
        } else {
            assert(r->source == 0x10a0u && r->type == 306 && r->owner == 0xc0u + vector[r->index] && !r->script);
        }
    }
    assert(waiting == 4);
    tlstn_cues_put(loaded_vector, loaded_waits, loaded_events);
    join_admit_lstn(&t, &mine);
    for (unsigned k = 0; k < 4; k++) {
        assert(tlstn_vec[k] == tlstn_cue[vector[k]]);
        assert(tlstn_wait[k].cue == tlstn_cue[waits[k]] && tlstn_wait[k].event == events[k]);
        assert(tlstn_wait[k].capacity == 0x5a5a5a5au);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " lstn=1:2:2:0:0:0:0:1:0 "));
    }
    join_admit_lstn(&t, &mine);
    assert(join_lstn_equal == 2 && !join_lstn_written && !join_lstn_cues); /* again: equal */
    /* a list longer than the join reads is left alone and counted */
    p = tlstn_wait + 4u * JOIN_LSTN_MAX;
    memcpy(tlstn_cue[0] + JOIN_LSTN_WAIT_AT + 8, &p, 8);
    join_admit_lstn(&t, &mine);
    assert(join_lstn_missing == 1 && join_lstn_equal == 1 && join_lstn_over == 1);
    free(t.lstn);
    printf("join LSTN: story cues in the session's order, in a source's vector and in a cue's own list PASS\n");
}
#ifndef X4MP_RUST_JOIN_WORLD
/* LSTN, script groups: two groups among a source's listeners and the cues that listen on one of them, captured, then
 * loaded into other places in another order: both lists back in the session's order. */
static _Alignas(16) unsigned char tlstn_group[3][0x90], tlstn_node[3][4][0x30];
static unsigned char *tlstn_member[3][1], *tlstn_groups_head;
static void tlstn_group_put(unsigned place, unsigned n, const uint32_t *types, const unsigned *cues) {
    unsigned char *g = tlstn_group[place], *header = g + JOIN_LSTN_GROUP_TREE;
    void *vt = X4P(JOIN_LSTN_GROUP_VT), *next = place < 2u ? tlstn_group[place + 1u] : NULL, *p;
    const uint64_t count = n;
    memset(g, 0, 0x90);
    memset(tlstn_node[place], 0, sizeof(tlstn_node[place]));
    memcpy(g, &vt, 8);
    memcpy(g + JOIN_LSTN_GROUP_NEXT, &next, 8);
    tlstn_member[place][0] = tlstn_obj[1];
    p = tlstn_member[place];
    memcpy(g + JOIN_LSTN_GROUP_MEMBERS, &p, 8);
    p = tlstn_member[place] + 1;
    memcpy(g + JOIN_LSTN_GROUP_MEMBERS + 8, &p, 8);
    memcpy(header + 0x28, &count, 8);
    p = n ? tlstn_node[place][0] : header;
    memcpy(header + 0x20, &p, 8);
    p = n ? tlstn_node[place][0] : NULL;
    memcpy(header + 8, &p, 8);
    for (unsigned k = 0; k < n; k++) { /* a tree of right children only */
        unsigned char *node = tlstn_node[place][k];
        p = k ? tlstn_node[place][k - 1u] : header;
        memcpy(node, &p, 8);
        p = k + 1u < n ? tlstn_node[place][k + 1u] : NULL;
        memcpy(node + 0x10, &p, 8);
        memcpy(node + JOIN_LSTN_NODE_TYPE, &types[k], 4);
        p = tlstn_cue[cues[k]];
        memcpy(node + JOIN_LSTN_NODE_LISTENER, &p, 8);
    }
}
static unsigned char *tlstn_group_hears(unsigned place, unsigned k) {
    unsigned char *l;
    memcpy(&l, tlstn_node[place][k] + JOIN_LSTN_NODE_LISTENER, 8);
    return l;
}
static void test_join_lstn_groups(void) {
    static const uint32_t types[4] = {57, 57, 57, 60};
    static const unsigned session[4] = {2, 0, 1, 3}, loaded[4] = {0, 1, 2, 3}, other[1] = {4};
    static join_tables t, mine;
    static join_id_rec ids[1];
    void *p = tlstn_vec + 4;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    ids[0].runtime = 0xa0u;
    ids[0].portable = 0x10a0u;
    t.ids = mine.ids = ids;
    t.nids = mine.nids = 1;
    memcpy(tlstn_entries[1] + 0x10, &p, 8);
    tlstn_groups_head = tlstn_group[0];
    join_lstn_head_test = (unsigned char *)&tlstn_groups_head;
    tlstn_group_put(0, 4, types, session);
    tlstn_group_put(1, 1, types, other);
    tlstn_group_put(2, 0, types, other); /* nobody listens on it */
    tlstn_vec[0] = tlstn_group[1];
    tlstn_vec[1] = tlstn_cue[3];
    tlstn_vec[2] = tlstn_group[0];
    tlstn_vec[3] = tlstn_cue[2];
    join_capture_lstn(&t);
    assert(t.nlstn == 7 && !join_lstn_shared && !join_lstn_known && !join_lstn_names);
    unsigned grouped = 0;
    for (uint32_t i = 0; i < t.nlstn; i++) {
        const join_lstn_rec *r = &t.lstn[i];
        assert(!r->flags && r->owner && r->kind <= 4u && (!i || join_lstn_cmp(r - 1, r) < 0));
        if (r->type & JOIN_LSTN_GROUPED) {
            assert(r->type == (JOIN_LSTN_GROUPED | 57u) && r->owner == 0xc0u + session[r->index]);
            ++grouped;
        } else {
            assert(r->source == 0x10a0u && r->kind == (r->index & 1u ? JOIN_LSTN_CUE : 0u));
        }
    }
    assert(grouped == 3);
    /* the joiner: the groups in each other's places, their listeners and the source's in the load's order */
    tlstn_group_put(0, 1, types, other);
    tlstn_group_put(1, 4, types, loaded);
    tlstn_vec[0] = tlstn_cue[2];
    tlstn_vec[1] = tlstn_group[1];
    tlstn_vec[2] = tlstn_group[0];
    tlstn_vec[3] = tlstn_cue[3];
    join_admit_lstn(&t, &mine);
    assert(tlstn_vec[0] == tlstn_group[0] && tlstn_vec[1] == tlstn_cue[3] && tlstn_vec[2] == tlstn_group[1] &&
           tlstn_vec[3] == tlstn_cue[2]);
    for (unsigned k = 0; k < 4; k++) {
        assert(tlstn_group_hears(1, k) == tlstn_cue[session[k]]);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " lstn=1:2:2:0:0:0:0:0:0 ") &&
               strstr(status, " lstn_groups=2:0:1:0:0 "));
    }
    join_admit_lstn(&t, &mine);
    assert(join_lstn_equal == 2 && join_lstn_group_equal == 1 && !join_lstn_written); /* again: equal */
    /* two groups nothing tells apart have no name: they stay where they are, and the list lacks one (partial) */
    tlstn_group_put(2, 1, types, other);
    join_admit_lstn(&t, &mine);
    assert(join_lstn_shared == 1 && join_lstn_found == 1 && join_lstn_partial == 1 && join_lstn_notes == 1 &&
           tlstn_vec[0] == tlstn_group[0]);
    free(t.lstn);
    join_lstn_head_test = NULL;
    printf("join LSTN: script groups among the listeners and their own listeners in the session's order PASS\n");
}
#endif
static void test_join_lstn(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_world_find = tlstn_find;
    join_world_map = tlstn_obj;
    join_key = tlstn_key;
    memset(tlstn_obj, 0, sizeof(tlstn_obj));
    memset(tlstn_entries, 0, sizeof(tlstn_entries));
    for (unsigned k = 0; k < 5; k++) {
        uint64_t runtime = 0xa0u + k;
        memcpy(tlstn_obj[k] + 8, &runtime, 8);
    }
    unsigned char *t = tlstn_table;
    void *p = tlstn_entries[0];
    memcpy(t, &p, 8);
    p = tlstn_entries[0] + 0x50;
    memcpy(t + 8, &p, 8);
    memcpy(tlstn_obj[0] + JOIN_LSTN_TABLE, &t, 8);
    uint32_t other = 70, type = 306;
    memcpy(tlstn_entries[0], &other, 4);
    memcpy(tlstn_entries[1], &type, 4); /* entry 0: another type, empty */
    tlstn_vec[0] = tlstn_obj[2];
    tlstn_vec[1] = tlstn_obj[3];
    tlstn_vec[2] = tlstn_obj[1]; /* the joiner's order: a2, a3, a1 */
    p = tlstn_vec;
    memcpy(tlstn_entries[1] + 8, &p, 8);
    p = tlstn_vec + 3;
    memcpy(tlstn_entries[1] + 0x10, &p, 8);
    static join_lstn_rec g[4];
    memset(g, 0, sizeof(g));
    const uint64_t order[3] = {0x10a1u, 0x10a3u, 0x10a2u}; /* the session's: a1, a3, a2 */
    for (unsigned k = 0; k < 3; k++) {
        g[k].source = 0x10a0u;
        g[k].owner = order[k];
        g[k].type = 306;
        g[k].index = k;
        g[k].kind = 3;
    }
    static join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    static join_id_rec ids[1];
    ids[0].runtime = 0xa0u;
    ids[0].portable = 0x10a0u;
    mine.ids = ids;
    mine.nids = 1;
    s.lstn = g;
    s.nlstn = 3;
    join_lstn_on = 0;
    join_admit_lstn(&s, &mine);
    assert(!join_lstn_groups && tlstn_vec[0] == tlstn_obj[2]);
    join_lstn_on = 1;
    join_admit_lstn(&s, &mine);
    assert(join_lstn_groups == 1 && join_lstn_written == 1 && !join_lstn_partial && !join_lstn_dup);
    assert(tlstn_vec[0] == tlstn_obj[1] && tlstn_vec[1] == tlstn_obj[3] && tlstn_vec[2] == tlstn_obj[2]);
    join_admit_lstn(&s, &mine);
    assert(join_lstn_equal == 1 && !join_lstn_written); /* again: equal */
    /* the session also holds a4, the joiner does not: the three common ones ordered all the same (partial) */
    tlstn_vec[0] = tlstn_obj[3];
    tlstn_vec[1] = tlstn_obj[2];
    tlstn_vec[2] = tlstn_obj[1];
    g[3] = g[2];
    g[2].owner = 0x10a4u;
    g[3].index = 3;
    s.nlstn = 4;
    join_admit_lstn(&s, &mine);
    assert(join_lstn_written == 1 && join_lstn_partial == 1);
    assert(tlstn_vec[0] == tlstn_obj[1] && tlstn_vec[1] == tlstn_obj[3] && tlstn_vec[2] == tlstn_obj[2]);
    /* a key twice in the session's: left */
    g[2].owner = 0x10a1u;
    tlstn_vec[0] = tlstn_obj[2];
    join_admit_lstn(&s, &mine);
    assert(join_lstn_dup == 1 && !join_lstn_written && tlstn_vec[0] == tlstn_obj[2]);
    /* no such object or type on the joiner: missing */
    for (unsigned k = 0; k < 4; k++) {
        g[k].type = 307;
    }
    join_admit_lstn(&s, &mine);
    assert(join_lstn_missing == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " lstn=1:1:0:0:1:0:0:0:0 "));
    }
    assert(join_lstn_cmp(&g[0], &g[1]) < 0);
    test_join_lstn_cues();
#ifndef X4MP_RUST_JOIN_WORLD
    test_join_lstn_groups();
#endif
    join_lstn_on = 0;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    printf("join LSTN: a source's keyed listeners in the session's order in their slots, partial and duplicate keys PASS\n");
}
/* The views' cached parents: the counted store, and GRAVD keep through the load's publications
 * (session/join/join_world.h). */
static _Alignas(16) unsigned char tkeep_obj[3][0x200];
static void *tkeep_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x191ull && runtime <= 0x193ull ? tkeep_obj[runtime - 0x191ull] : NULL;
}
static void test_join_gravd_keep(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tkeep_find;
    join_world_map = tkeep_obj;
    unsigned char *ship = tkeep_obj[0], *pad = tkeep_obj[1], *store = tkeep_obj[2];
    LONG n = 0;
    for (unsigned k = 0; k < 3; k++) {
        const uint64_t runtime = 0x191u + k;
        memset(tkeep_obj[k], 0, sizeof(tkeep_obj[k]));
        memcpy(tkeep_obj[k] + 8, &runtime, 8);
    }
    /* the counted store: the new parent's count up and its state from 1 to 2, the old one's count down;
     * nothing for the same parent */
    n = 3;
    memcpy(pad + JOIN_REF_COUNT, &n, 4);
    n = 1;
    memcpy(store + JOIN_REF_COUNT, &n, 4);
    memcpy(store + JOIN_REF_STATE, &n, 4);
    unsigned char *slot0 = ship + JOIN_VIEW_SLOTS, *slot1 = ship + JOIN_VIEW_SLOTS + 0x80u, *p = pad;
    memcpy(slot0, &p, 8);
    join_parent_last = 0;
    assert(join_view_parent_set(slot0, store) == 1);
    memcpy(&p, slot0, 8);
    assert(p == store);
    memcpy(&n, pad + JOIN_REF_COUNT, 4);
    assert(n == 2);
    memcpy(&n, store + JOIN_REF_COUNT, 4);
    assert(n == 2);
    memcpy(&n, store + JOIN_REF_STATE, 4);
    assert(n == 2);
    assert(join_view_parent_set(slot0, store) == 0);
    memcpy(&n, store + JOIN_REF_COUNT, 4);
    assert(n == 2 && !join_parent_last);
    /* an old parent's last reference is not given back */
    n = 1;
    memcpy(store + JOIN_REF_COUNT, &n, 4);
    assert(join_view_parent_set(slot0, pad) == 1);
    memcpy(&n, store + JOIN_REF_COUNT, 4);
    assert(n == 1 && join_parent_last == 1);
    memcpy(&n, pad + JOIN_REF_COUNT, 4);
    assert(n == 3);
    /* no parent: stored, no count taken */
    assert(join_view_parent_set(slot1, NULL) == 0);
    p = store;
    memcpy(slot1, &p, 8);
    n = 5;
    memcpy(store + JOIN_REF_COUNT, &n, 4);
    assert(join_view_parent_set(slot1, NULL) == 1);
    memcpy(&p, slot1, 8);
    assert(!p);
    memcpy(&n, store + JOIN_REF_COUNT, 4);
    assert(n == 4);
    /* GRAVD keep. The session: ship 0x10 at a live attention of 2, its current view on the pad (unpublished,
     * word 0x50059), the other on the storage it lives in */
    static join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    static join_gravd_rec g[2];
    g[0] = (join_gravd_rec){0x10, 0x20, 0, 0};
    g[1] = (join_gravd_rec){0x10, 0x21, 1, 0};
    static join_attn_rec at[1];
    memset(at, 0, sizeof(at));
    at[0].portable = 0x10;
    at[0].level = 2;
    static join_viewk_rec vk[1];
    memset(vk, 0, sizeof(vk));
    vk[0].portable = 0x10;
    vk[0].rel = 0;
    vk[0].vflags = 0x50059u;
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    ids[0].portable = 0x10;
    ids[0].runtime = 0x191;
    ids[1].portable = 0x20;
    ids[1].runtime = 0x192;
    ids[2].portable = 0x21;
    ids[2].runtime = 0x193;
    s.gravd = g;
    s.ngravd = 2;
    s.attn = at;
    s.nattn = 1;
    s.viewk = vk;
    s.nviewk = 1;
    mine.ids = ids;
    mine.nids = 3;
    {
        int stale = 0;
        join_gravp_settled_on = 1;
        assert(join_gravp_class(&s, 0x10, 0, &stale) == 1 && stale);
        g[1].parent = 0x20; /* one parent in both views: the same */
        assert(join_gravp_class(&s, 0x10, 0, &stale) == 1 && stale);
        g[1].parent = 0x21;
        at[0].level = 3;
        assert(join_gravp_class(&s, 0x10, 0, &stale) == 0);
        at[0].level = 2;
        join_gravp_settled_on = 0;
        assert(join_gravp_class(&s, 0x10, 0, &stale) == 0);
    }
    const uint32_t cur = join_view_index();
    uint32_t word = 0x50059u;
    unsigned char *vcur = ship + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u,
                  *voth = ship + JOIN_VIEW_SLOTS + (size_t)(cur ^ 1u) * 0x80u;
    p = store;
    memcpy(ship + JOIN_KEEP_LIVE_PARENT, &p, 8); /* it lives in the storage */
    p = pad;
    memcpy(vcur, &p, 8);
    memcpy(vcur + JOIN_KEEP_VIEW_WORD, &word, 4);
    p = store;
    memcpy(voth, &p, 8); /* as the admission left the views */
    join_gravd_keep_build(&s, &mine);
    assert(!join_gravd_nkeep); /* off: nothing kept */
    join_gravp_settled_on = 1;
    join_gravd_keep_build(&s, &mine);
    assert(join_gravd_nkeep == 2);
    join_gravd_keep_apply();
    assert(!join_gravd_kept && !join_gravd_keep_dropped); /* nothing published: nothing to do */
    /* the load's publication: the live parent and a clean word into the current view */
    n = 4;
    memcpy(pad + JOIN_REF_COUNT, &n, 4);
    memcpy(store + JOIN_REF_COUNT, &n, 4);
    p = store;
    memcpy(vcur, &p, 8);
    word = 0x10040u;
    memcpy(vcur + JOIN_KEEP_VIEW_WORD, &word, 4);
    join_gravd_keep_apply();
    assert(join_gravd_kept == 1 && !join_gravd_keep_dropped);
    memcpy(&p, vcur, 8);
    assert(p == pad);
    memcpy(&word, vcur + JOIN_KEEP_VIEW_WORD, 4);
    assert(word == 0x50059u);
    memcpy(&p, voth, 8);
    assert(p == store);
    memcpy(&n, pad + JOIN_REF_COUNT, 4);
    assert(n == 5);
    memcpy(&n, store + JOIN_REF_COUNT, 4);
    assert(n == 3);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " gravd_keep=2:1:0:1 "));
    }
    /* the ship changes its parent in a step: the engine's own publication stays, both entries are dropped */
    p = pad;
    memcpy(ship + JOIN_KEEP_LIVE_PARENT, &p, 8);
    p = store;
    memcpy(vcur, &p, 8);
    join_gravd_keep_apply();
    assert(join_gravd_kept == 1 && join_gravd_keep_dropped == 2);
    memcpy(&p, vcur, 8);
    assert(p == store);
    /* a ship whose publication the session has in progress at T is not kept, and its poses are the engine's
     */
    {
        static join_spec_rec sp[1];
        memset(sp, 0, sizeof(sp));
        double now = 209.357;
        sp[0].portable = 0x10;
        sp[0].kind = JOIN_SPEC_ONE_SHOT;
        sp[0].flags = 0x19;
        memcpy(&sp[0].last, &now, 8);
        memcpy(&s.gate.game, &now, 8);
        s.spec = sp;
        s.nspec = 1;
        join_gravd_keep_build(&s, &mine);
        assert(!join_gravd_nkeep);
        {
            int stale = 0;
            assert(join_gravp_class(&s, 0x10, 0, &stale) == 0 && !stale);
        }
        s.spec = NULL;
        s.nspec = 0;
        memset(&s.gate.game, 0, 8);
        join_gravd_keep_build(&s, &mine);
        assert(join_gravd_nkeep == 2);
    }
    /* a ship of attention 3 or more is not kept */
    at[0].level = 3;
    join_gravd_keep_build(&s, &mine);
    assert(!join_gravd_nkeep);
    join_gravp_settled_on = 0;
    free(join_gravd_keep);
    join_gravd_keep = NULL;
    join_gravd_nkeep = join_gravd_keepcap = 0;
    join_gravd_kept = join_gravd_keep_dropped = 0;
    join_parent_last = 0;
    join_world_find = find;
    join_world_map = map;
    printf("join GRAVD keep: a view's cached parent stored as a counted reference, put back after the load's publication with the session's word, left after a real parent change PASS\n");
}
/* GRAVP settled (j1-381..384): which session poses the restore after T+1 takes, with and without
 * native_gate_join_gravp_settled. */
static void test_join_gravp_settled(void) {
    static join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    static join_gravp_rec g[8];
    memset(g, 0, sizeof(g));
    static join_viewf_rec f[5];
    memset(f, 0, sizeof(f));
    static join_viewp_rec vp[1];
    memset(vp, 0, sizeof(vp));
    static join_id_rec ids[5];
    memset(ids, 0, sizeof(ids));
    const uint32_t attention[5] = {
            5, 5, 1, 6,
            5}; /* 0x10 settled at 5, 0x11 in flight at 5, 0x12 settled at 1, 0x13 settled at 6, 0x14 VIEWP at 5 */
    for (unsigned k = 0; k < 5; k++) {
        f[k].portable = 0x10u + k;
        f[k].attention[0] = attention[k];
        f[k].attention[1] = attention[k];
        ids[k].portable = 0x10u + k;
        ids[k].runtime = 0x100u + k;
    }
    for (unsigned k = 0; k < 4; k++) {
        for (unsigned r = 0; r < 2; r++) {
            join_gravp_rec *e = &g[2 * k + r];
            e->portable = 0x10u + k;
            e->rel = r;
            e->flags = JOIN_GRAVP_PRESENT;
            for (unsigned i = 0; i < sizeof(e->pose); i++) {
                e->pose[i] = (unsigned char)(k * 7u + i + (k == 1u ? r : 0u)); /* 0x11's views differ */
            }
        }
    }
    vp[0].portable = 0x14;
    memset(vp[0].pose, 0x33, sizeof(vp[0].pose));
    s.gravp = g;
    s.ngravp = 8;
    s.viewf = f;
    s.nviewf = 5;
    s.viewp = vp;
    s.nviewp = 1;
    mine.ids = ids;
    mine.nids = 5;
    assert(join_gravp_shape(g, 8) && join_gravp_views_equal(&s, 0) && join_gravp_views_equal(&s, 1) &&
           !join_gravp_views_equal(&s, 2) && !join_gravp_views_equal(&s, 3) && join_gravp_views_equal(&s, 4));
    join_gravp_settled_on = 0;
    join_gravp_settled_build(&s, &mine);
    assert(join_gravp_nset == 2 && join_gravp_set[0].runtime == 0x102 && join_gravp_set[1].runtime == 0x102 &&
           !join_gravp_settled_extra);
    join_gravp_settled_on = 1;
    join_gravp_settled_build(&s, &mine);
    assert(join_gravp_nset == 6 && join_gravp_settled_extra == 4);
    {
        unsigned extra = 0;
        for (uint32_t i = 0; i < join_gravp_nset; i++) {
            extra += join_gravp_set[i].extra != 0;
            assert(!join_gravp_set[i].extra == (join_gravp_set[i].runtime == 0x102));
        }
        assert(extra == 4);
    }
    /* the extra entries take the restore at the first boundary only: later ones leave them (counted neither
     * checked nor restored) */
    {
        join_find_fn find = join_world_find;
        void *map = join_world_map;
        join_world_find = tgravp_find;
        join_world_map = tgravp_obj;
        join_gravp_restored = join_gravp_checked = join_gravp_gone = 0;
        join_gravp_step = 2;
        join_gravp_restore();
        assert(!join_gravp_checked && !join_gravp_restored &&
               join_gravp_gone == 2); /* only the two low-attention entries looked at (not found here) */
        join_gravp_step = 0;
        join_world_find = find;
        join_world_map = map;
    }
    unsigned n10 = 0, n12 = 0, n14 = 0;
    for (uint32_t i = 0; i < join_gravp_nset; i++) {
        const uint64_t r = join_gravp_set[i].runtime;
        n10 += r == 0x100;
        n12 += r == 0x102;
        n14 += r == 0x104;
        assert(r != 0x101 && r != 0x103); /* in flight at 5, settled at 6: the joiner's */
    }
    assert(n10 == 2 && n12 == 2 && n14 == 2);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " gravp_settled=1:4:0:0 "));
    }
    /* the live attention (ATTN): 0x13, settled with a published 6, is a low one at a live 2 and a settled one
     * at a live 4; 0x11, whose views differ, stays the joiner's while its live attention is 3 or more; without
     * the option nothing changes */
    {
        static join_attn_rec at[2];
        memset(at, 0, sizeof(at));
        at[0].portable = 0x11;
        at[0].level = 3;
        at[1].portable = 0x13;
        at[1].level = 2;
        s.attn = at;
        s.nattn = 2;
        assert(join_gravp_live_attention(&s, 0x13) == 2 && join_gravp_live_attention(&s, 0x11) == 3 &&
               join_gravp_live_attention(&s, 0x12) == UINT32_MAX);
        join_gravp_settled_build(&s, &mine);
        assert(join_gravp_nset == 8 && join_gravp_settled_extra == 4 && join_gravp_stale == 2);
        {
            unsigned n13 = 0;
            for (uint32_t i = 0; i < join_gravp_nset; i++) {
                assert(join_gravp_set[i].runtime != 0x101);
                if (join_gravp_set[i].runtime == 0x103) {
                    ++n13;
                    assert(!join_gravp_set[i].extra);
                }
            }
            assert(n13 == 2);
        }
        {
            char status[8192];
            assert(join_status(status, sizeof(status)) && strstr(status, " gravp_settled=1:4:2:0 "));
        }
        /* a one-shot specification of the frame of T on 0x13: its publication is in progress, the session
         * completes it, nothing is restored; an old one-shot (long past) changes nothing */
        {
            static join_spec_rec sp[1];
            memset(sp, 0, sizeof(sp));
            double now = 209.357, last = 209.357;
            sp[0].portable = 0x13;
            sp[0].kind = JOIN_SPEC_ONE_SHOT;
            sp[0].flags = 0x19;
            memcpy(&sp[0].last, &last, 8);
            memcpy(&s.gate.game, &now, 8);
            s.spec = sp;
            s.nspec = 1;
            assert(join_spec_in_progress(&s, 0x13) && !join_spec_in_progress(&s, 0x12));
            join_gravp_settled_build(&s, &mine);
            assert(join_gravp_nset == 6 && !join_gravp_stale && join_gravp_progress == 2);
            last = 7.083;
            memcpy(&sp[0].last, &last, 8);
            assert(!join_spec_in_progress(&s, 0x13));
            join_gravp_settled_build(&s, &mine);
            assert(join_gravp_nset == 8 && join_gravp_stale == 2 && !join_gravp_progress);
            sp[0].kind = 2;
            last = 209.357;
            memcpy(&sp[0].last, &last, 8);
            assert(!join_spec_in_progress(&s, 0x13)); /* not a one-shot */
            s.spec = NULL;
            s.nspec = 0;
            memset(&s.gate.game, 0, 8);
        }
        at[1].level = 4;
        join_gravp_settled_build(&s, &mine);
        assert(join_gravp_nset == 8 && join_gravp_settled_extra == 6 && join_gravp_stale == 2);
        for (uint32_t i = 0; i < join_gravp_nset; i++) {
            if (join_gravp_set[i].runtime == 0x103) {
                assert(join_gravp_set[i].extra);
            }
        }
        at[1].level = 6;
        join_gravp_settled_build(&s, &mine);
        assert(join_gravp_nset == 6 && !join_gravp_stale);
        /* 0x11's attention fell to 2 in the middle of a move: X4 publishes it no more, the session keeps two
         * different poses, and each of the joiner's views gets its own back, through the whole window */
        at[0].level = 2;
        join_gravp_settled_build(&s, &mine);
        assert(join_gravp_nset == 8 && join_gravp_settled_extra == 4 && join_gravp_stale == 2);
        {
            const uint32_t cur = join_view_index();
            unsigned slots = 0;
            for (uint32_t i = 0; i < join_gravp_nset; i++) {
                const join_gravp_settled *e = &join_gravp_set[i];
                if (e->runtime == 0x101) {
                    slots |= 1u << e->slot;
                    assert(!e->extra && !memcmp(e->pose, g[2u + (cur ^ e->slot)].pose, sizeof(g[0].pose)));
                }
            }
            assert(slots == 3u && memcmp(g[2].pose, g[3].pose, sizeof(g[2].pose)));
        }
        at[1].level = 2;
        join_gravp_settled_on = 0;
        join_gravp_settled_build(&s, &mine);
        assert(join_gravp_nset == 2 && !join_gravp_stale);
        s.attn = NULL;
        s.nattn = 0;
    }
    join_gravp_settled_on = 0;
    free(join_gravp_set);
    join_gravp_set = NULL;
    join_gravp_nset = join_gravp_setcap = 0;
    join_gravp_settled_extra = join_gravp_stale = 0;
    printf("join GRAVP settled: settled poses below attention 6 restored with the option, by the published or the live attention, two different poses at a low live attention too, in-flight and attention 6 left PASS\n");
}
/* CODE over the in-window resume: the counter held from begin to end (the codes the rebuild drew counted, the
 * counter put back); without CODE nothing happens. */
static void test_join_code_hold(void) {
    uint32_t *counter = (uint32_t *)(X4P(JOIN_CODE_COUNTER)), keep = *counter;
    join_code_on = 0;
    *counter = 100u;
    join_code_hold(1);
    *counter = 103u;
    join_code_hold(0);
    assert(*counter == 103u && !join_code_resume_draws);
    join_code_on = 1;
    *counter = 100u;
    join_code_hold(1);
    *counter = 104u;
    join_code_hold(0);
    assert(*counter == 100u && join_code_resume_draws == 4u);
    join_code_hold(0);
    assert(*counter == 100u && join_code_resume_draws == 4u); /* an end without a begin changes nothing */
    *counter = 0xffffffu;
    join_code_hold(1);
    *counter = 1u;
    join_code_hold(0);
    assert(*counter == 0xffffffu && join_code_resume_draws == 2u); /* wrapped */
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " code_resume=2"));
    }
    join_code_on = 0;
    *counter = keep;
    join_code_resume_draws = 0;
    printf("join CODE resume: the code counter held over the in-window resume, the draws counted, nothing without CODE PASS\n");
}
static void test_join_resv(void) {
    tresv_build();
    uint64_t seen[8] = {0};
    assert(join_resv_walk(tresv_zone, tresv_visit, seen) == 3 && seen[0] == 3 && seen[1] == 1 &&
           seen[2] == 2 && seen[3] == 3);
    {
        uint64_t two = 2;
        memcpy(tresv_zone + JOIN_RESV_COUNT, &two, 8);
        assert(join_resv_walk(tresv_zone, NULL, NULL) == -1);
        two = 3;
        memcpy(tresv_zone + JOIN_RESV_COUNT, &two, 8);
    }
    assert(join_resv_zone(tresv_zone) && !join_resv_zone(tresv_node[0]));
    /* the capture: three records by (zone, owner, index), the owners' portable keys */
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_key = tresv_key;
    join_world_find = tresv_find;
    join_world_map = tresv_zone;
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_id_rec ids[1] = {{0x77ull, 0x2077ull, 0, 0}};
    t.ids = ids;
    t.nids = 1;
    join_capture_resv(&t);
    assert(t.nresv == 3 && t.resv[0].zone == 0x2077ull && t.resv[0].owner == (0x500ull | 0x100000ull) &&
           t.resv[0].index == 1u && t.resv[2].index == 3u && t.resv[1].expiry == 41.0 &&
           t.resv[1].box[5] == 0x15);
    /* the admission: the joiner's same tree with other boxes and expiries; one session record has no node,
     * one node no record */
    join_resv_rec s_rec[3];
    memcpy(s_rec, t.resv, sizeof(s_rec));
    free(t.resv);
    s_rec[2].index = 9u; /* no joiner node with index 9 */
    for (unsigned i = 0; i < 3; i++) {
        memset(tresv_node[i] + JOIN_RESV_BOX, 0xee, JOIN_RESV_BOX_BYTES);
        double e = -1.0;
        memcpy(tresv_node[i] + JOIN_RESV_EXPIRY, &e, 8);
    }
    memcpy(tresv_node[1] + JOIN_RESV_BOX, s_rec[1].box, JOIN_RESV_BOX_BYTES);
    memcpy(tresv_node[1] + JOIN_RESV_EXPIRY, &s_rec[1].expiry, 8); /* equal already */
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.resv = s_rec;
    s.nresv = 3;
    join_id_rec mine_ids[4] = {{0x77ull, 0x2077ull, 0, 0},
                               {0x500ull, 0x100500ull, 0, 0},
                               {0x501ull, 0x100501ull, 0, 0},
                               {0x502ull, 0x100502ull, 0, 0}};
    mine.ids = mine_ids;
    mine.nids = 4; /* sorted by portable */
    join_resv_on = 0;
    join_admit_resv(&s, &mine);
    assert(!join_resv_written && !join_resv_equal && !join_resv_missing);
    join_resv_on = 1;
    join_admit_resv(&s, &mine);
    assert(join_resv_written == 1 && join_resv_equal == 1 && join_resv_missing == 1 && join_resv_extra == 1);
    assert(!memcmp(tresv_node[0] + JOIN_RESV_BOX, s_rec[0].box, JOIN_RESV_BOX_BYTES) &&
           !memcmp(tresv_node[0] + JOIN_RESV_EXPIRY, &s_rec[0].expiry, 8));
    {
        double e;
        memcpy(&e, tresv_node[2] + JOIN_RESV_EXPIRY, 8);
        assert(e == -1.0 && tresv_node[2][JOIN_RESV_BOX] == 0xee);
    } /* the unmatched node untouched */
    join_admit_resv(&s, &mine);
    assert(join_resv_written == 0 && join_resv_equal == 2 &&
           join_resv_missing == 1); /* again: nothing left */
    join_resv_on = 0;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    printf("join RESV: the reservation tree in order (count checked), the capture by zone/owner/index, the admission's box and expiry writes, missing and extra PASS\n");
}
/* ZREF (session/join/join_world.h): the zone reference table walked in order and found by a zone's ID; the
 * capture by the zones' portable keys (a zone without one left out); the admission gives the joiner the
 * session's: a higher count and the time written, a count of its own that is higher kept, an entry it lacks
 * made by the game's own call and set, an entry no record names left as it is, a zone the joiner does not
 * have counted missing; off, or with a package without the table, nothing is touched. */
static _Alignas(16) unsigned char tzref_head[0x30], tzref_node[5][0x38], tzref_zone[4][0x20];
static unsigned tzref_adds, tzref_locks, tzref_depth;
static void tzref_lock(int enter) {
    ++tzref_locks;
    if (enter) {
        ++tzref_depth;
    } else {
        assert(tzref_depth);
        --tzref_depth;
    }
}
static uint64_t tzref_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime == 0x99ull ? 0 : runtime ? runtime | 0x100000ull : 0;
}
static void *tzref_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; i < 4; i++) {
        uint64_t id = 0;
        memcpy(&id, tzref_zone[i] + 8, 8);
        if (id == runtime) {
            return tzref_zone[i];
        }
    }
    return NULL;
}
static void tzref_set(unsigned char *n, uint64_t key, int32_t count, double time) {
    memcpy(n + JOIN_ZREF_KEY, &key, 8);
    memcpy(n + JOIN_ZREF_COUNT, &count, 4);
    memcpy(n + JOIN_ZREF_TIME, &time, 8);
}
static void tzref_get(const unsigned char *n, int32_t *count, double *time) {
    memcpy(count, n + JOIN_ZREF_COUNT, 4);
    memcpy(time, n + JOIN_ZREF_TIME, 8);
}
/* the game's "take a reference" for the one zone the test adds: a new rightmost node (count 1, a time of now)
 */
static void tzref_add(unsigned char *zone) {
    uint64_t id = 0, size = 0;
    memcpy(&id, zone + 8, 8);
    assert(id == 0x70ull && tzref_depth);
    unsigned char *n = tzref_node[3], *parent = tzref_node[2];
    tresv_link(n, parent, NULL, NULL);
    memcpy(parent + 0x10, &n, 8);
    tzref_set(n, id, 1, 300.0);
    memcpy(&size, tzref_head + JOIN_ZREF_SIZE, 8);
    ++size;
    memcpy(tzref_head + JOIN_ZREF_SIZE, &size, 8);
    ++tzref_adds;
}
static void tzref_build(void) {
    memset(tzref_head, 0, sizeof(tzref_head));
    memset(tzref_node, 0, sizeof(tzref_node));
    memset(tzref_zone, 0, sizeof(tzref_zone));
    unsigned char *h = tzref_head, *a = tzref_node[0], *b = tzref_node[1], *c = tzref_node[2];
    /* root b (zone 0x40), its left a (0x30), its right c (0x50); the header's +8 the root, +0x20 the
     * leftmost, +0x28 the size */
    tresv_link(b, h, a, c);
    tresv_link(a, b, NULL, NULL);
    tresv_link(c, b, NULL, NULL);
    memcpy(h + 8, &b, 8);
    memcpy(h + JOIN_ZREF_BEGIN, &a, 8);
    {
        uint64_t size = 3;
        memcpy(h + JOIN_ZREF_SIZE, &size, 8);
    }
    tzref_set(a, 0x30ull, 2, 10.5);
    tzref_set(b, 0x40ull, 0, 20.25);
    tzref_set(c, 0x50ull, 7, 0.0);
    const uint64_t ids[4] = {0x30ull, 0x40ull, 0x50ull, 0x70ull};
    for (unsigned i = 0; i < 4; i++) {
        memcpy(tzref_zone[i] + 8, &ids[i], 8);
    }
}
static int tzref_visit(unsigned char *node, void *p) {
    uint64_t *seen = (uint64_t *)p, key = 0;
    memcpy(&key, node + JOIN_ZREF_KEY, 8);
    seen[++seen[0]] = key;
    return 1;
}
/* DRON: a container whose pending or user drone modes are not its current ones is a record; the joiner's,
 * loaded as the current ones, take it; another class is none. SHGR: a record whose group the joiner's
 * container lacks waits; once the joiner's engine has made the group, untouched, it takes the session's value
 * and time; a touched one is left. */
static _Alignas(16) unsigned char tdron_obj[3][0x800];
static unsigned char tdron_vt[8];
static void *tdron_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xa0u && runtime < 0xa3u ? tdron_obj[runtime - 0xa0u] : NULL;
}
static void tdron_set(unsigned k, uint32_t c, uint32_t p, uint32_t u) {
    uint32_t w[7] = {0x12, 0x12, c, 0x12, 0x12, p, u};
    memcpy(tdron_obj[k] + JOIN_DRON_MODES, w, sizeof(w));
}
static _Alignas(16) unsigned char tshgr_group[2][0xb0];
static unsigned char *tshgr_list[2];
/* the joiner's engine makes container 0's group for child 1 (name 7), as a finished module asks */
static void tshgr_make(unsigned char *container) {
    uint64_t rt = 0xa1u;
    uint32_t key = 7;
    unsigned char *g = tshgr_group[1];
    memset(g, 0, 0xb0);
    memcpy(g, &rt, 8);
    memcpy(g + 8, &key, 4);
    uintptr_t vt = (uintptr_t)X4P(JOIN_SHGR_SOURCE_VT);
    memcpy(g + 0x90, &vt, 8);
    tshgr_list[1] = g;
    unsigned char *b = (unsigned char *)tshgr_list, *e = b + 16;
    memcpy(container + JOIN_SHGR_LIST, &b, 8);
    memcpy(container + JOIN_SHGR_LIST + 8, &e, 8);
}
/* REFP: a reference price with hundredths is a record, a whole one none; the joiner's, as a load of the save
 * leaves it, takes it; one apart from that is left; another class is none. */
static _Alignas(16) unsigned char tref_obj[2][0x900], tref_ware[2][0x30];
static unsigned char tref_vt[8];
static void *tref_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x90u && runtime < 0x92u ? tref_obj[runtime - 0x90u] : NULL;
}
static void tref_entry(unsigned k, int64_t buy, int64_t sell) {
    unsigned char *e = tref_obj[0] + JOIN_REFP_REFERENCE + 24u * k;
    memcpy(e + 8, &buy, 8);
    memcpy(e + 16, &sell, 8);
}
/* SPWN: a wreck spawned from field 1 of a region, its yield from area 1 of a sector, is a record by index;
 * the joiner's, both zero as a load leaves them, takes the field and the area's ID; again equal; another area
 * left; another class missing. */
static _Alignas(16) unsigned char tspwn_obj[5][0x440], tspwn_src[0x28];
static unsigned char *tspwn_fields[2], *tspwn_areas[2];
static _Alignas(16) unsigned char tspwn_field[2][0x20];
static uintptr_t tspwn_rvt[1], tspwn_svt[1], tspwn_avt[1];
/* as the engine's: areas (0xd3, 0xd4) are no components, so a lookup wanting one (mode 4) misses them */
static void *tspwn_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    return runtime >= 0xd0u && runtime < 0xd5u && !(mode == 4u && runtime >= 0xd3u)
                   ? tspwn_obj[runtime - 0xd0u]
                   : NULL;
}
static uint64_t tspwn_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
static void test_join_spwn(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_world_find = tspwn_find;
    join_world_map = tspwn_obj;
    join_key = tspwn_key;
    join_fobj_region_vt = (uintptr_t)tspwn_rvt;
    join_spwn_vt = (uintptr_t)tspwn_svt;
    join_spwn_area_vt = (uintptr_t)tspwn_avt;
    memset(tspwn_obj, 0, sizeof(tspwn_obj));
    memset(tspwn_src, 0, sizeof(tspwn_src));
    for (unsigned k = 0; k < 5; k++) {
        uint64_t runtime = 0xd0u + k;
        memcpy(tspwn_obj[k] + 8, &runtime, 8);
    }
    /* 0xd0 the region (fields 0, 1), 0xd1 the wreck, 0xd2 the sector (areas 0xd4, 0xd3), 0xd3 and 0xd4 areas
     */
    unsigned char *region = tspwn_obj[0], *wreck = tspwn_obj[1], *sector = tspwn_obj[2], *src = tspwn_src;
    {
        uintptr_t vt = (uintptr_t)tspwn_rvt;
        memcpy(region, &vt, 8);
        tspwn_fields[0] = tspwn_field[0];
        tspwn_fields[1] = tspwn_field[1];
        uintptr_t f[2] = {(uintptr_t)tspwn_fields, (uintptr_t)(tspwn_fields + 2)};
        memcpy(region + JOIN_FOBJ_FIELDS, f, 16);
    }
    {
        tspwn_areas[0] = tspwn_obj[4];
        tspwn_areas[1] = tspwn_obj[3];
        uintptr_t a[2] = {(uintptr_t)tspwn_areas, (uintptr_t)(tspwn_areas + 2)};
        memcpy(sector + JOIN_SPWN_SECTOR_AREAS, a, 16);
    }
    for (unsigned k = 3; k < 5; k++) {
        uintptr_t vt = (uintptr_t)tspwn_avt;
        memcpy(tspwn_obj[k], &vt, 8);
        memcpy(tspwn_obj[k] + JOIN_SPWN_AREA_SECTOR, &sector, 8);
    }
    {
        uintptr_t vt = (uintptr_t)tspwn_svt, v[4] = {(uintptr_t)region, (uintptr_t)tspwn_field[1], 0xd3u, 1u};
        memcpy(src, &vt, 8);
        memcpy(src + 8, v, 32);
        memcpy(wreck + JOIN_SPWN_ORIGIN, &src, 8);
    }
    static join_id_rec ids[5];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 5; k++) {
        ids[k].portable = 0x10d0u + k;
        ids[k].runtime = 0xd0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 5;
    join_capture_spwn(&t);
    assert(t.nspwn == 1 && t.spwn[0].portable == 0x10d1u && t.spwn[0].region == 0x10d0u &&
           t.spwn[0].sector == 0x10d2u && t.spwn[0].field == 1 && t.spwn[0].area == 1 &&
           t.spwn[0].flags == 3);
    /* the joiner: its load left field and area zero; off writes nothing, on writes both, again equal */
    {
        uintptr_t z[2] = {0, 0};
        memcpy(src + 0x10, z, 16);
    }
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 5;
    join_spwn_on = 0;
    join_admit_spwn(&t, &mine);
    {
        uintptr_t v[2];
        memcpy(v, src + 0x10, 16);
        assert(!v[0] && !v[1] && !join_spwn_written);
    }
    join_spwn_on = 1;
    join_admit_spwn(&t, &mine);
    {
        uintptr_t v[2];
        memcpy(v, src + 0x10, 16);
        assert(v[0] == (uintptr_t)tspwn_field[1] && v[1] == 0xd3u && join_spwn_written == 1 &&
               !join_spwn_missing);
    }
    join_admit_spwn(&t, &mine);
    assert(join_spwn_equal == 1 && !join_spwn_written);
    /* another area since: left, counted apart; the record another class: missing */
    {
        uintptr_t v = 0xd4u;
        memcpy(src + 0x18, &v, 8);
        join_admit_spwn(&t, &mine);
        memcpy(&v, src + 0x18, 8);
        assert(v == 0xd4u && join_spwn_apart == 1);
    }
    {
        uintptr_t other = 1;
        memcpy(src, &other, 8);
        join_admit_spwn(&t, &mine);
        assert(join_spwn_missing == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " spwn=1:0:0:0:1 "));
    }
    /* a source with neither field nor area (as loaded) is none */
    {
        uintptr_t vt = (uintptr_t)tspwn_svt, z[2] = {0, 0};
        memcpy(src, &vt, 8);
        memcpy(src + 0x10, z, 16);
        free(t.spwn);
        memset(&t, 0, sizeof(t));
        t.version = JOIN_PACKAGE_VERSION;
        t.ids = ids;
        t.nids = 5;
        join_capture_spwn(&t);
        assert(!t.nspwn);
    }
    free(t.spwn);
    join_spwn_on = 0;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    join_fobj_region_vt = 0;
    join_spwn_vt = join_spwn_area_vt = 0;
    puts("hot join SPWN: a wreck's field and area captured by index, the joiner's loaded source set, moved and other class left PASS");
}
/* DKEY: the session's door maps with entries by their keys; the joiner drops the entries the session's map
 * lacks (its load's own), keeps the rest, counts a key it lacks, and leaves a container whose key it cannot
 * name. */
static _Alignas(16) unsigned char tdk_obj[3][0xa00], tdk_node[8][0x70];
static unsigned char tdk_vt[8];
static uint64_t tdk_removed[8];
static unsigned tdk_nremoved;
static void *tdk_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xd0u && runtime < 0xd3u ? tdk_obj[runtime - 0xd0u] : NULL;
}
static uint64_t tdk_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime == 0xe9u ? 0 : runtime + 0x1000u;
}
static void tdk_remove(unsigned char *container, uint64_t key) {
    (void)container;
    if (tdk_nremoved < 8u) {
        tdk_removed[tdk_nremoved++] = key;
    }
}
/* node k: key, left child, right child (node indices + 1, 0 none) */
static void tdk_set(unsigned k, uint64_t key, unsigned left, unsigned right) {
    unsigned char *l = left ? tdk_node[left - 1] : NULL, *r = right ? tdk_node[right - 1] : NULL;
    memset(tdk_node[k], 0, 0x70);
    memcpy(tdk_node[k] + 0x20, &key, 8);
    memcpy(tdk_node[k] + 8, &l, 8);
    memcpy(tdk_node[k] + 0x10, &r, 8);
}
static void tdk_root(unsigned o, unsigned k) {
    unsigned char *root = k ? tdk_node[k - 1] : NULL;
    memcpy(tdk_obj[o] + JOIN_DOOR_MAP + 8, &root, 8);
}
static void test_join_dkey(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    void (*remove)(unsigned char *, uint64_t) = join_dkey_remove;
    join_world_find = tdk_find;
    join_world_map = (void *)tdk_obj;
    join_key = tdk_key;
    join_dkey_remove = tdk_remove;
    join_need_vt = (uintptr_t)tdk_vt;
    memset(tdk_obj, 0, sizeof(tdk_obj));
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xd0u + k;
        uintptr_t vt = (uintptr_t)tdk_vt;
        memcpy(tdk_obj[k] + 8, &runtime, 8);
        memcpy(tdk_obj[k], &vt, 8);
    }
    /* the session: container 0 holds bays 0xe1 and 0xe2 (root 0xe2, left 0xe1); container 1 holds 0xe5;
     * container 2 none */
    tdk_set(0, 0xe1, 0, 0);
    tdk_set(1, 0xe2, 1, 0);
    tdk_root(0, 2);
    tdk_set(2, 0xe5, 0, 0);
    tdk_root(1, 3);
    tdk_root(2, 0);
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x10d0u + k;
        ids[k].runtime = 0xd0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    join_capture_dkey(&t);
    assert(t.ndkey == 3 && t.dkey[0].portable == 0x10d0u && t.dkey[0].key == 0x10e1u &&
           t.dkey[1].portable == 0x10d0u && t.dkey[1].key == 0x10e2u && t.dkey[2].portable == 0x10d1u &&
           t.dkey[2].key == 0x10e5u);
    /* the joiner: container 0 also holds its own entry (0xd0, root, left 0xe1 ... ), container 1 nothing */
    tdk_set(0, 0xe1, 0, 0);
    tdk_set(3, 0xd0, 1, 2);
    tdk_set(1, 0xe2, 0, 0);
    tdk_root(0, 4);
    tdk_root(1, 0);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_door_on = 0;
    tdk_nremoved = 0;
    join_admit_dkey(&t, &mine);
    assert(!tdk_nremoved && !join_dkey_removed);
    join_door_on = 1;
    join_admit_dkey(&t, &mine);
    assert(tdk_nremoved == 1 && tdk_removed[0] == 0xd0u && join_dkey_removed == 1 && join_dkey_lacking == 1 &&
           join_dkey_equal == 1 && !join_dkey_missing);
    /* a joiner key without a portable ID: the container is left */
    tdk_set(3, 0xe9, 1, 2);
    tdk_nremoved = 0;
    join_admit_dkey(&t, &mine);
    assert(!tdk_nremoved && join_dkey_missing == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " dkey=1:0:1:1:1 "));
    }
    /* a cycle in the tree does not read as one */
    {
        unsigned char *self = tdk_node[3];
        memcpy(tdk_node[3] + 8, &self, 8);
        uint64_t keys[JOIN_DKEY_MAX];
        assert(join_dkey_keys(tdk_obj[0], keys, JOIN_DKEY_MAX) < 0);
    }
    free(t.dkey);
    join_door_on = 0;
    join_need_vt = 0;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    join_dkey_remove = remove;
    puts("hot join DKEY: door map keys captured, the joiner's extra entry removed, lacking and unnamed keys counted, a bad tree refused PASS");
}
/* Dock doors and cockpits in motion (join_world/capture/dock_doors.h): the states beside ANIL's listeners, the container a
 * door's listener names, the states written at the joiner, which listener a tick is for, the joiner's own waiting listeners
 * gone first. */
static _Alignas(16) unsigned char tdr_obj[3][0xc00], tdr_node[4][0x70];
static unsigned char *tdr_door, *tdr_container, *tdr_pushed, *tdr_freed[4];
static unsigned tdr_flag, tdr_nfreed, tdr_cls, tdr_load_seen;
static char tdr_row[1024];
static void *tdr_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xd0u && runtime < 0xd3u ? tdr_obj[runtime - 0xd0u] : NULL;
}
static uint64_t tdr_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
static unsigned char *tdr_make(unsigned char *door, unsigned char *container, unsigned flag) {
    static unsigned char listener[0x30];
    tdr_door = door;
    tdr_container = container;
    tdr_flag = flag;
    tdr_load_seen = join_ids_admit_load;
    return listener;
}
static unsigned char *tdr_make_plain(uint32_t cls, unsigned char *target, unsigned flag) {
    tdr_cls = cls;
    tdr_flag = flag;
    tdr_load_seen = join_ids_admit_load;
    return target;
}
static void tdr_push(unsigned char *unit, unsigned char *listener) {
    (void)unit;
    tdr_pushed = listener;
}
static void tdr_free(unsigned char *listener) {
    tdr_freed[tdr_nfreed++ & 3u] = listener;
}
static void tdr_note(const char *text, int n) {
    const size_t at = strlen(tdr_row);
    if (n > 0 && at + (size_t)n < sizeof(tdr_row)) {
        memcpy(tdr_row + at, text, (size_t)n);
        tdr_row[at + (size_t)n] = 0;
    }
}
static uint64_t tdr_state_key(unsigned char *listener) {
    return listener[0x2f];
}
static void tdr_set(unsigned k, uint64_t key, uint32_t state, unsigned left, unsigned right) {
    unsigned char *l = left ? tdr_node[left - 1] : NULL, *r = right ? tdr_node[right - 1] : NULL;
    memset(tdr_node[k], 0, 0x70);
    memcpy(tdr_node[k] + 0x20, &key, 8);
    memcpy(tdr_node[k] + 0x60, &state, 4);
    memcpy(tdr_node[k] + 8, &l, 8);
    memcpy(tdr_node[k] + 0x10, &r, 8);
}
static uint32_t tdr_state(const unsigned char *at) {
    uint32_t state;
    memcpy(&state, at, 4);
    return state;
}
static void test_join_doors(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    const uintptr_t ship = (uintptr_t)X4P(0x2b7feb8u);
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    memset(tdr_obj, 0, sizeof(tdr_obj));
    memset(tdr_node, 0, sizeof(tdr_node));
    join_world_find = tdr_find;
    join_world_map = (void *)tdr_obj;
    join_key = tdr_key;
    join_need_vt = ship; /* every object here is a container and a ship */
    for (unsigned k = 0; k < 3u; k++) {
        const uint64_t runtime = 0xd0u + k;
        const uint32_t cockpit = k == 2 ? 9u : 4u - k; /* the third one's is no state */
        memcpy(tdr_obj[k] + 8, &runtime, 8);
        memcpy(tdr_obj[k], &ship, 8);
        memcpy(tdr_obj[k] + JOIN_DOORS_COCKPIT, &cockpit, 4);
        ids[k].portable = 0x10d0u + k;
        ids[k].runtime = runtime;
    }
    /* the session: container 0 shuts its door 0xd1 and has its own (0xd0) open */
    tdr_set(0, 0xd0, 2, 0, 0);
    tdr_set(1, 0xd1, 3, 1, 0);
    {
        unsigned char *root = tdr_node[1];
        memcpy(tdr_obj[0] + JOIN_DOOR_MAP + 8, &root, 8);
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    uint32_t cap = 0;
    join_doors_capture(&t, &cap);
    assert(t.nanil == 4);
    assert(t.anil[0].portable == 0x10d0u && t.anil[0].place == JOIN_DOORS_DOCK && t.anil[0].flag == 2 &&
           t.anil[0].target == 0x10d0u && t.anil[0].cls == JOIN_ANIT_DOOR_VT);
    assert(t.anil[1].portable == 0x10d0u && t.anil[1].place == JOIN_DOORS_SHIP && t.anil[1].flag == 4 &&
           t.anil[1].cls == JOIN_ANIT_ACTIVATION_VT);
    assert(t.anil[2].portable == 0x10d1u && t.anil[2].place == JOIN_DOORS_DOCK && t.anil[2].flag == 3 &&
           t.anil[2].target == 0x10d0u);
    assert(t.anil[3].portable == 0x10d1u && t.anil[3].place == JOIN_DOORS_SHIP && t.anil[3].flag == 3);
    for (unsigned k = 0; k < 4u; k++) {
        assert(t.anil[k].part == JOIN_DOORS_PART && !t.anil[k].reserved && !t.anil[k].pad);
    }
    /* the joiner's load: both doors shut, the second cockpit shut */
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    {
        const uint32_t shut = 4;
        memcpy(tdr_node[0] + 0x60, &shut, 4);
        memcpy(tdr_node[1] + 0x60, &shut, 4);
        memcpy(tdr_obj[1] + JOIN_DOORS_COCKPIT, &shut, 4);
    }
    void (*note)(const char *, int) = join_evqt_diff_write;
    join_evqt_diff_write = tdr_note;
    tdr_row[0] = 0;
    join_doors_dropped = join_doors_unheard_n = 0;
    join_door_on = 0;
    join_admit_doors(&t, &mine);
    assert(tdr_state(tdr_node[0] + 0x60) == 4 && !tdr_row[0]);
    join_door_on = 1;
    /* a door that shuts and a cockpit that shuts, their listeners not made: at rest as the load left them */
    join_doors_unheard(0x10d1u, 0x2c770b0u); /* another class's */
    assert(!join_doors_unheard_n);
    join_doors_unheard(0x10d1u, JOIN_ANIT_DOOR_VT);
    join_doors_unheard(0x10d0u, 0);
    join_admit_doors(&t, &mine);
    assert(tdr_state(tdr_node[0] + 0x60) == 2 && tdr_state(tdr_node[1] + 0x60) == 4 &&
           tdr_state(tdr_obj[1] + JOIN_DOORS_COCKPIT) == 4);
    assert(strstr(tdr_row, "JOIN_DOORS written=1 equal=1 missing=0 odd=0 dropped=0 unheard=2 first=10d0/d:4>2\r\n"));
    join_doors_unheard_n = JOIN_DOORS_UNHEARD + 1u;
    assert(join_doors_is_unheard(0x10d2u));
    join_doors_unheard_n = 0;
    assert(!join_doors_is_unheard(0x10d1u));
    {
        const uint32_t shut = 4;
        memcpy(tdr_node[0] + 0x60, &shut, 4);
    }
    tdr_row[0] = 0;
    join_admit_doors(&t, &mine);
    assert(tdr_state(tdr_node[0] + 0x60) == 2 && tdr_state(tdr_node[1] + 0x60) == 3 &&
           tdr_state(tdr_obj[1] + JOIN_DOORS_COCKPIT) == 3 && tdr_state(tdr_obj[0] + JOIN_DOORS_COCKPIT) == 4);
    assert(strstr(tdr_row, "JOIN_DOORS written=3 equal=1 missing=0 odd=0 dropped=0 unheard=0 "
                           "first=10d0/d:4>2,10d1/d:4>3,10d1/s:4>3\r\n"));
    join_admit_doors(&t, &mine);
    assert(!join_doors_written && join_doors_equal == 4);
    /* a door the joiner's map lacks, a word that is no state */
    {
        const uint32_t odd = 0;
        unsigned char *none = NULL;
        memcpy(tdr_node[1] + 8, &none, 8);
        memcpy(tdr_obj[1] + JOIN_DOORS_COCKPIT, &odd, 4);
    }
    join_admit_doors(&t, &mine);
    assert(join_doors_missing == 1 && join_doors_odd == 1 && !tdr_state(tdr_obj[1] + JOIN_DOORS_COCKPIT));
    /* the container of a door's listener, and the listener for a tick */
    assert(join_doors_container(&t, &mine, 0x10d1u) == tdr_obj[0] && !join_doors_container(&t, &mine, 0x10d2u));
    unsigned char *(*make)(unsigned char *, unsigned char *, unsigned) = join_doors_make;
    join_anit_make_fn plain = join_anit_make;
    join_doors_make = tdr_make;
    join_anit_make = tdr_make_plain;
    join_evqt_rec p;
    memset(&p, 0, sizeof(p));
    p.portable = 0x10d1u;
    p.cls = JOIN_ANIT_DOOR_VT;
    assert(join_anit_make_for(&t, &mine, &p, tdr_obj[1], 1) && tdr_door == tdr_obj[1] &&
           tdr_container == tdr_obj[0] && tdr_flag == 1 && tdr_load_seen && !join_ids_admit_load);
    p.portable = 0x10d2u;
    assert(!join_anit_make_for(&t, &mine, &p, tdr_obj[2], 1)); /* no record of its container */
    p.cls = JOIN_ANIT_ACTIVATION_VT;
    assert(join_anit_make_for(&t, &mine, &p, tdr_obj[2], 0) == tdr_obj[2] && tdr_cls == JOIN_ANIT_ACTIVATION_VT &&
           !tdr_flag && tdr_load_seen && !join_ids_admit_load);
    p.cls = JOIN_ANIT_FENCE_VT;
    assert(join_anit_make_for(&t, &mine, &p, tdr_obj[2], 1) == tdr_obj[2] && !tdr_load_seen);
    join_doors_make = make;
    join_anit_make = plain;
    assert(join_anit_class(JOIN_ANIT_DOOR_VT) && join_anit_class(JOIN_ANIT_ACTIVATION_VT) &&
           join_anit_flag_at(JOIN_ANIT_DOOR_VT) == 0x28u && join_anit_flag_at(JOIN_ANIT_ACTIVATION_VT) == 0x20u &&
           join_anil_ctor(JOIN_ANIT_ACTIVATION_VT) == JOIN_ANIL_ACTIVATION_CTOR &&
           join_anil_ctor(JOIN_ANIL_FENCE_VT) == JOIN_ANIL_FENCE_CTOR &&
           join_anil_ctor(JOIN_ANIL_COCKPIT_VT) == JOIN_ANIL_COCKPIT_CTOR);
    /* which listener a tick is for: by its state key, each once; without a key by its place */
    {
        uint64_t (*key_of)(unsigned char *) = join_anit_key;
        static unsigned char l[3][0x30];
        unsigned char *heard[3] = {l[0], l[1], l[2]};
        uint64_t ev[4] = {0, 0, 0, 0x32};
        uint32_t named = 0;
        l[0][0x2f] = 0x31;
        l[1][0x2f] = l[2][0x2f] = 0x32;
        join_anit_key = tdr_state_key;
        assert(join_anit_heard((unsigned char *)ev, heard, 3, 0, &named) == 1 &&
               join_anit_heard((unsigned char *)ev, heard, 3, 1, &named) == 2 &&
               join_anit_heard((unsigned char *)ev, heard, 3, 2, &named) == 3);
        ev[3] = 0;
        assert(join_anit_heard((unsigned char *)ev, heard, 3, 1, &named) == 1 &&
               join_anit_heard((unsigned char *)ev, heard, 3, 5, &named) == 3);
        join_anit_key = key_of;
    }
    /* a unit's waiting listener of a dock door: made with the container and pushed on the unit */
    {
        void (*push)(unsigned char *, unsigned char *) = join_anil_push;
        const int state_on = join_anis_state_on;
        join_anis_rec unit_now;
        join_anil_rec waits;
        join_anis_admit_ctx c;
        memset(&unit_now, 0, sizeof(unit_now));
        memset(&waits, 0, sizeof(waits));
        memset(&c, 0, sizeof(c));
        unit_now.pending = 1;
        waits.portable = 0x10d0u;
        waits.part = 7;
        waits.cls = JOIN_ANIT_DOOR_VT;
        waits.target = 0x10d1u;
        waits.flag = 1;
        assert(JOIN_PUSH(t.anil, t.nanil, cap, waits));
        qsort(t.anil, t.nanil, sizeof(*t.anil), join_anil_cmp);
        c.s = &t;
        c.mine = &mine;
        c.portable = 0x10d0u;
        join_doors_make = tdr_make;
        join_anil_push = tdr_push;
        join_anis_state_on = 1;
        join_anil_made = join_anil_unknown = 0;
        join_anil_admit(&c, 7, tdr_obj[0], 0, &unit_now);
        assert(join_anil_made == 1 && !join_anil_unknown && tdr_pushed && tdr_door == tdr_obj[1] &&
               tdr_container == tdr_obj[0] && tdr_flag == 1 && tdr_load_seen);
        /* one of the joiner's own is there: equal only if it is the same class for the same door with the same flag */
        {
            void (*free_was)(unsigned char *) = join_anil_free;
            static unsigned char unit[0x58], l[0x30];
            const uintptr_t list[1] = {(uintptr_t)l}, v[2] = {(uintptr_t)&list[0], (uintptr_t)&list[1]},
                            vt = (uintptr_t)X4P(JOIN_ANIT_DOOR_VT);
            const uint64_t door = 0xd1u;
            join_anil_free = tdr_free;
            memcpy(unit + 0x40, v, 16);
            memcpy(l, &vt, 8);
            memcpy(l + 0x18, &door, 8);
            l[0x28] = 1;
            join_anil_made = join_anil_equal = 0;
            join_anil_admit(&c, 7, unit, 1, &unit_now);
            assert(join_anil_equal == 1 && !join_anil_made && !tdr_nfreed);
            l[0x28] = 0; /* the session's opens, this one shuts */
            join_anil_admit(&c, 7, unit, 1, &unit_now);
            assert(join_anil_equal == 1 && join_anil_made == 1 && tdr_nfreed == 1 && !join_doors_unheard_n);
            /* not to be taken away: the session's is not made, its door unheard */
            const uintptr_t other = (uintptr_t)X4P(JOIN_ANIT_EVENT);
            memcpy(l, &other, 8);
            memcpy(unit + 0x40, v, 16);
            join_anil_conflict = 0;
            join_anil_admit(&c, 7, unit, 1, &unit_now);
            assert(join_anil_conflict == 1 && join_anil_made == 1 && join_doors_is_unheard(0x10d1u));
            join_anil_free = free_was;
            join_anil_conflict = join_anil_equal = 0;
            join_doors_dropped = join_doors_unheard_n = 0;
            tdr_nfreed = 0;
        }
        join_doors_make = make;
        join_anil_push = push;
        join_anis_state_on = state_on;
        join_anil_made = 0;
    }
    /* the joiner's own waiting listeners: gone when all are of the classes made here, else they stay */
    {
        void (*free_was)(unsigned char *) = join_anil_free;
        static unsigned char unit[0x58], l[2][0x30];
        uintptr_t list[2] = {(uintptr_t)l[0], (uintptr_t)l[1]}, v[2] = {(uintptr_t)&list[0], (uintptr_t)&list[2]};
        const uintptr_t vts[2] = {(uintptr_t)X4P(JOIN_ANIT_DOOR_VT), (uintptr_t)X4P(JOIN_ANIT_EVENT)};
        join_anil_free = tdr_free;
        memcpy(l[0], &vts[0], 8);
        memcpy(l[1], &vts[1], 8);
        memcpy(unit + 0x40, v, 16);
        assert(!join_anil_drop(unit) && !tdr_nfreed && !join_doors_dropped && !memcmp(unit + 0x40, v, 16));
        memcpy(l[1], &vts[0], 8);
        v[1] = v[0];
        assert(join_anil_drop(unit) && tdr_nfreed == 2 && tdr_freed[0] == l[0] && tdr_freed[1] == l[1] &&
               join_doors_dropped == 2 && !memcmp(unit + 0x40, v, 16));
        join_anil_free = free_was;
        join_doors_dropped = 0;
    }
    /* a tick the joiner does not get says which listener it was for */
    {
        const double due = 12.5;
        memset(&p, 0, sizeof(p));
        p.portable = 0x10d1u;
        memcpy(&p.time, &due, 8);
        p.cls = 0x2c770b0u;
        p.flags = JOIN_EVQT_PAYLOAD;
        join_evqt_rec tick = p;
        tick.cls = JOIN_ANIT_EVENT;
        tick.flags = 0;
        t.evqt = &p;
        t.nevqt = 1;
        tdr_row[0] = 0;
        join_anit_other_rows = 0;
        join_anit_refuse(&t, &tick, 2);
        assert(strstr(tdr_row, "JOIN_ANIT_OTHER id=00000000000010d1 time=12.500000 listener=2c770b0 why=2\r\n"));
        t.evqt = NULL;
        t.nevqt = 0;
        assert(!join_doors_unheard_n); /* no door's, no cockpit's */
        join_anit_other = join_anit_other_rows = 0;
    }
    join_evqt_diff_write = note;
    free(t.anil);
    join_door_on = 0;
    join_need_vt = 0;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    puts("hot join DOORS: doors and cockpits in motion captured with their container, written back, their listeners made, own ones dropped PASS");
}
/* BCLK: every note of the body clock captured with its slot, in slot order; the joiner's table replaced by
 * them (its own notes counted and dropped), so a note the session made answers the joiner's person; off: the
 * table left. */
/* HWCF: a highway's access points. Four highways on each side (and one object of another class): A the joiner
 * one point more (written in place, the extra destroyed), B two points fewer (one built into the room left,
 * one by the insert once full), C none on the session (the joiner's one destroyed), D equal (untouched). Then
 * the shape: by highway, count records of index 0... */
#define THW_N 5u
static unsigned thw_ctor_calls, thw_insert_calls, thw_dtor_calls;
static unsigned char thw_obj[2][THW_N][0x6b0];
static uint64_t thw_runtime[2][THW_N];
static const uint64_t thw_portable[THW_N] = {0x5001u, 0x5002u, 0x5003u, 0x5004u, 0x5005u};
static int thw_side;
static void *thw_ctor(void *self, float fraction, void *highway) {
    unsigned char *e = self;
    memset(e, 0, 0x20);
    *(uintptr_t *)e = (uintptr_t)X4P(JOIN_HWCF_JUNCTION_VT);
    *(uint64_t *)(e + 8) = 0x77u;
    memcpy(e + 0x10, &fraction, 4);
    *(void **)(e + 0x18) = highway;
    ++thw_ctor_calls;
    return self;
}
static void *thw_insert(void *vector, void *at, const float *fraction, void *const *highway) {
    uintptr_t *v = vector;
    const size_t n = (size_t)(v[1] - v[0]) / 0x20u;
    assert(at == (void *)v[1] && v[1] == v[2]);
    unsigned char *grown = calloc(n + 3u, 0x20u);
    assert(grown);
    memcpy(grown, (void *)v[0], n * 0x20u);
    thw_ctor(grown + n * 0x20u, *fraction, *highway);
    --thw_ctor_calls;
    v[0] = (uintptr_t)grown;
    v[1] = (uintptr_t)(grown + (n + 1u) * 0x20u);
    v[2] = (uintptr_t)(grown + (n + 3u) * 0x20u);
    ++thw_insert_calls;
    return grown + n * 0x20u;
}
static void *thw_dtor(void *self, unsigned flags) {
    assert(!flags);
    memset(self, 0xdd, 0x20);
    ++thw_dtor_calls;
    return self;
}
static void *thw_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    assert(mode == 4);
    for (unsigned i = 0; i < THW_N; i++) {
        if (thw_runtime[thw_side][i] == runtime) {
            return thw_obj[thw_side][i];
        }
    }
    return NULL;
}
static int thw_ids(join_tables *t) {
    t->nids = THW_N;
    t->ids = calloc(THW_N, sizeof(*t->ids));
    if (!t->ids) {
        return 0;
    }
    for (unsigned i = 0; i < THW_N; i++) {
        t->ids[i] = (join_id_rec){thw_runtime[thw_side][i], thw_portable[i], WORLD_KEY_SAVED, 0};
    }
    return 1;
}
/* An object: a highway (or not) with n points of these fractions in a vector of room cap. */
static unsigned char *thw_list(int side, unsigned i, int highway, const float *f, unsigned n, unsigned cap) {
    unsigned char *o = thw_obj[side][i];
    memset(o, 0, 0x6b0);
    *(uintptr_t *)o = (uintptr_t)X4P((highway ? JOIN_HIGHWAY_VTABLE : 0x2b66080u));
    thw_runtime[side][i] = 0x9000u + 16u * (unsigned)side + i;
    memcpy(o + 8, &thw_runtime[side][i], 8);
    unsigned char *e = cap ? calloc(cap, 0x20u) : NULL;
    assert(!cap || e);
    for (unsigned k = 0; k < n; k++) {
        thw_ctor(e + k * 0x20u, f[k], o);
        --thw_ctor_calls;
    }
    uintptr_t v[3] = {(uintptr_t)e, (uintptr_t)(e + n * 0x20u), (uintptr_t)(e + cap * 0x20u)};
    memcpy(o + JOIN_HWCF_LIST, v, sizeof(v));
    return o;
}
/* TURT: every weapon's next weapon-mode update time (+0x360) by portable ID; the admission writes the
 * session's. */
static _Alignas(16) unsigned char tturt_obj[2][3][0x380];
static uint64_t tturt_rt[2][3];
static int tturt_side;
static void *tturt_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; i < 3; i++) {
        if (tturt_rt[tturt_side][i] == runtime) {
            return tturt_obj[tturt_side][i];
        }
    }
    return NULL;
}
static void test_join_turt(void) {
    const join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tturt_find;
    join_world_map = &tturt_side;
    static const uint32_t vt[3] = {0x2b6e910u, 0x2b68278u,
                                   0x2b66080u}; /* a turret, a weapon, a zone (no weapon) */
    static const double s_next[3] = {12.5, 7.0, 3.0}, j_next[3] = {2.25, 7.0, 9.0};
    for (int side = 0; side < 2; side++) {
        for (unsigned i = 0; i < 3; i++) {
            unsigned char *o = tturt_obj[side][i];
            memset(o, 0, sizeof(tturt_obj[0][0]));
            *(uintptr_t *)o = (uintptr_t)X4P(vt[i]);
            tturt_rt[side][i] = 0x5001u + i + 16u * (unsigned)side;
            memcpy(o + 8, &tturt_rt[side][i], 8);
            memcpy(o + JOIN_TURT_NEXT, side ? &j_next[i] : &s_next[i], 8);
        }
    }
    /* the saver: portable 0x2003 the turret, 0x2001 the weapon, 0x2002 the zone; ids out of order, one
     * without a portable ID */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = 13;
    tturt_side = 0;
    join_id_rec ids[4] = {{tturt_rt[0][0], 0x2003u, WORLD_KEY_SAVED, 0},
                          {tturt_rt[0][1], 0x2001u, WORLD_KEY_SAVED, 0},
                          {tturt_rt[0][2], 0x2002u, WORLD_KEY_SAVED, 0},
                          {0x5999u, 0, WORLD_KEY_SAVED, 0}};
    t.ids = ids;
    t.nids = 4;
    join_capture_turt(&t);
    assert(t.nturt == 2 && t.turt[0].portable == 0x2001u && t.turt[0].next == 7.0 &&
           t.turt[1].portable == 0x2003u && t.turt[1].next == 12.5);
    /* the joiner: the turret's time written, the weapon's equal; a record whose object the joiner lacks is
     * missing */
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    tturt_side = 1;
    join_id_rec mids[3] = {{tturt_rt[1][1], 0x2001u, WORLD_KEY_SAVED, 0},
                           {tturt_rt[1][2], 0x2002u, WORLD_KEY_SAVED, 0},
                           {tturt_rt[1][0], 0x2003u, WORLD_KEY_SAVED, 0}};
    mine.ids = mids;
    mine.nids = 3;
    join_turt_rec recs[3] = {t.turt[0], {0x2002u, 5.0}, t.turt[1]};
    join_tables s = t;
    s.turt = recs;
    s.nturt = 3;
    join_admit_turt(&s, &mine);
    double got;
    memcpy(&got, tturt_obj[1][0] + JOIN_TURT_NEXT, 8);
    assert(got == 12.5 && join_turt_written == 1 && join_turt_equal == 1 &&
           join_turt_missing == 1); /* 0x2002: a zone, no weapon */
    memcpy(&got, tturt_obj[1][2] + JOIN_TURT_NEXT, 8);
    assert(got == 9.0);
    free(t.turt);
    join_world_find = find;
    join_world_map = map;
    join_turt_written = join_turt_equal = join_turt_missing = 0;
    printf("join TURT: the weapons' next weapon-mode update times by portable ID, the admission's writes, equal and missing PASS\n");
}
/* BAYF: the docking bays' flags +0x36c where not 1: the capture takes bays only and only those; the admission
 * writes the session's flag, counts equal and missing (an object that is no bay). */
static void test_join_bayf(void) {
    const join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tturt_find;
    join_world_map = &tturt_side;
    static const uint32_t vt[3] = {JOIN_BAYS_VT, JOIN_BAYS_VT, 0x2b66080u}; /* two docking bays, a zone */
    static const unsigned char s_flag[3] = {0, 1, 0}, j_flag[3] = {1, 1, 1};
    for (int side = 0; side < 2; side++) {
        for (unsigned i = 0; i < 3; i++) {
            unsigned char *o = tturt_obj[side][i];
            memset(o, 0, sizeof(tturt_obj[0][0]));
            *(uintptr_t *)o = (uintptr_t)X4P(vt[i]);
            tturt_rt[side][i] = 0x7001u + i + 16u * (unsigned)side;
            memcpy(o + 8, &tturt_rt[side][i], 8);
            o[JOIN_BAYF_FLAG] = side ? j_flag[i] : s_flag[i];
        }
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = 13;
    tturt_side = 0;
    join_id_rec ids[4] = {{tturt_rt[0][1], 0x2002u, WORLD_KEY_SAVED, 0},
                          {tturt_rt[0][0], 0x2005u, WORLD_KEY_SAVED, 0},
                          {tturt_rt[0][2], 0x2001u, WORLD_KEY_SAVED, 0},
                          {0x7999u, 0, WORLD_KEY_SAVED, 0}};
    t.ids = ids;
    t.nids = 4;
    join_capture_bayf(&t);
    assert(t.nbayf == 1 && t.bayf[0].portable == 0x2005u && t.bayf[0].flag == 0 &&
           !t.bayf[0].pad); /* the bay at 1 and the zone left out */
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    tturt_side = 1;
    join_id_rec mids[3] = {{tturt_rt[1][2], 0x2001u, WORLD_KEY_SAVED, 0},
                           {tturt_rt[1][1], 0x2002u, WORLD_KEY_SAVED, 0},
                           {tturt_rt[1][0], 0x2005u, WORLD_KEY_SAVED, 0}};
    mine.ids = mids;
    mine.nids = 3;
    join_bayf_rec recs[3] = {{0x2001u, 0, 0}, {0x2002u, 1, 0}, t.bayf[0]};
    join_tables s = t;
    s.bayf = recs;
    s.nbayf = 3;
    join_admit_bayf(&s, &mine);
    assert(tturt_obj[1][0][JOIN_BAYF_FLAG] == 0 && tturt_obj[1][1][JOIN_BAYF_FLAG] == 1 &&
           tturt_obj[1][2][JOIN_BAYF_FLAG] == 1);
    assert(join_bayf_written == 1 && join_bayf_equal == 1 &&
           join_bayf_missing == 1); /* 0x2001: a zone, no bay */
    free(t.bayf);
    join_world_find = find;
    join_world_map = map;
    join_bayf_written = join_bayf_equal = join_bayf_missing = 0;
    printf("join BAYF: the docking bays' flags by portable ID, the admission's writes, equal and missing PASS\n");
}
/* SMOV: a drifting wreck's parts' static movement controllers: the capture takes the parts under a parent
 * with a linear deceleration controller; the admission builds a missing one (the test's allocator and
 * setter), writes a transform, counts. */
enum {
    TSMOV_N = 6
};
static _Alignas(16) unsigned char tsmov_obj[2][TSMOV_N][0x220], tsmov_ctl[2][TSMOV_N][0x60];
static uint64_t tsmov_rt[2][TSMOV_N];
static int tsmov_side;
static uintptr_t tsmov_vtable[0x19f0 / 8];
static unsigned tsmov_sets;
static void *tsmov_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; i < TSMOV_N; i++) {
        if (tsmov_rt[tsmov_side][i] == runtime) {
            return tsmov_obj[tsmov_side][i];
        }
    }
    return NULL;
}
static _Alignas(16) unsigned char tsmov_made[2][0x60];
static unsigned tsmov_allocs;
static void *tsmov_alloc(size_t n, uintptr_t a, uintptr_t b, uintptr_t c, unsigned align) {
    (void)a;
    (void)b;
    (void)c;
    assert(n == 0x60 && align == 0x10 && tsmov_allocs < 2);
    return tsmov_made[tsmov_allocs++];
}
static void tsmov_set(
        void *object, void *controller, char flag,
        void *r9) { /* as X4's: a part flagged at +0xd0 refused, a static controller at position x 0 dropped */
    float x;
    memcpy(&x, (unsigned char *)controller + JOIN_SMOV_XF, 4);
    assert(flag == 1 && !r9);
    ++tsmov_sets;
    if (!((unsigned char *)object)[JOIN_SMOV_PART_FLAG] && x != 0.0f) {
        memcpy((unsigned char *)object + JOIN_SMOV_CTL, &controller, 8);
    }
}
static void tsmov_ctl_set(int side, unsigned i, uint32_t vt, unsigned char fill) {
    unsigned char *c = tsmov_ctl[side][i];
    memset(c, 0, 0x60);
    uintptr_t v = (uintptr_t)X4P(vt);
    memcpy(c, &v, 8);
    memset(c + JOIN_SMOV_XF, fill, 64);
    memcpy(tsmov_obj[side][i] + JOIN_SMOV_CTL, &c, 8);
}
static void test_join_smov(void) {
    const join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tsmov_find;
    join_world_map = &tsmov_side;
    tsmov_vtable[JOIN_SMOV_SETTER / 8] = (uintptr_t)(void *)tsmov_set;
    /* 0: a drifting wreck (linear deceleration); 1: its engine, 2: its cockpit (static); 3: a flying ship
     * (another controller); 4: its engine (static, not taken); 5: the wreck's weapon (static) the joiner
     * lacks */
    for (int side = 0; side < 2; side++) {
        for (unsigned i = 0; i < TSMOV_N; i++) {
            unsigned char *o = tsmov_obj[side][i];
            memset(o, 0, sizeof(tsmov_obj[0][0]));
            uintptr_t vt = (uintptr_t)tsmov_vtable;
            memcpy(o, &vt, 8);
            tsmov_rt[side][i] = 0x6001u + i + 16u * (unsigned)side;
            memcpy(o + 8, &tsmov_rt[side][i], 8);
            unsigned char *parent = (i == 1 || i == 2 || i == 5) ? tsmov_obj[side][0]
                                    : i == 4                     ? tsmov_obj[side][3]
                                                                 : NULL;
            memcpy(o + JOIN_PARENT, &parent, 8);
        }
    }
    tsmov_ctl_set(0, 0, JOIN_SMOV_LINDEC_VT, 0);
    tsmov_ctl_set(0, 1, JOIN_SMOV_STATIC_VT, 0x11);
    tsmov_ctl_set(0, 2, JOIN_SMOV_STATIC_VT, 0x22);
    tsmov_ctl_set(0, 3, 0x2c51158u, 0);
    tsmov_ctl_set(0, 4, JOIN_SMOV_STATIC_VT, 0x44);
    tsmov_ctl_set(0, 5, JOIN_SMOV_STATIC_VT, 0x55);
    {
        uintptr_t engine = (uintptr_t)X4P(JOIN_ENGR_VTABLE);
        memcpy(tsmov_obj[0][4], &engine, 8);
    } /* 4: an engine (d13): taken under any parent */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = 13;
    tsmov_side = 0;
    join_id_rec ids[TSMOV_N];
    static const uint64_t portable[TSMOV_N] = {0x2010, 0x2013, 0x2011, 0x2020, 0x2021, 0x2015};
    for (unsigned i = 0; i < TSMOV_N; i++) {
        ids[i] = (join_id_rec){tsmov_rt[0][i], portable[i], WORLD_KEY_SAVED, 0};
    }
    t.ids = ids;
    t.nids = TSMOV_N;
    join_capture_smov(&t);
    assert(t.nsmov == 4 && t.smov[0].portable == 0x2011 && t.smov[0].xf[0] == 0x22 &&
           t.smov[1].portable == 0x2013 && t.smov[1].xf[63] == 0x11 && t.smov[2].portable == 0x2015 &&
           t.smov[2].xf[5] == 0x55 && t.smov[3].portable == 0x2021 && t.smov[3].xf[9] == 0x44);
    /* the joiner: the engine without a controller (built), the cockpit's static with another transform
     * (written), the weapon with another kind (not replaced), and a record of an object the joiner lacks */
    tsmov_ctl_set(1, 0, JOIN_SMOV_LINDEC_VT, 0);
    memset(tsmov_obj[1][1] + JOIN_SMOV_CTL, 0, 8);
    tsmov_ctl_set(1, 2, JOIN_SMOV_STATIC_VT, 0x99);
    tsmov_ctl_set(1, 5, 0x2c51158u, 0);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    tsmov_side = 1;
    join_id_rec mids[TSMOV_N];
    for (unsigned i = 0; i < TSMOV_N; i++) {
        mids[i] = (join_id_rec){tsmov_rt[1][i], portable[i], WORLD_KEY_SAVED, 0};
    }
    for (unsigned a = 0; a < TSMOV_N; a++) {
        for (unsigned b = a + 1; b < TSMOV_N; b++) {
            if (mids[b].portable < mids[a].portable) {
                join_id_rec x = mids[a];
                mids[a] = mids[b];
                mids[b] = x;
            }
        }
    }
    mine.ids = mids;
    mine.nids = TSMOV_N;
    join_smov_rec recs[4] = {t.smov[0], t.smov[1], t.smov[2], {0x2099u, {0}}};
    join_tables s = t;
    s.smov = recs;
    s.nsmov = 4;
    const join_smov_alloc_fn alloc = join_smov_fn.alloc;
    const int pinned = join_smov_fn.pinned;
    join_smov_fn.alloc = tsmov_alloc;
    join_smov_fn.pinned = 1;
    tsmov_sets = 0;
    join_admit_smov(&s, &mine);
    assert(join_smov_created == 1 && join_smov_written == 1 && join_smov_other == 1 &&
           join_smov_missing == 1 && !join_smov_equal && tsmov_sets == 1);
    unsigned char *made = NULL;
    memcpy(&made, tsmov_obj[1][1] + JOIN_SMOV_CTL, 8);
    assert(made && made[JOIN_SMOV_XF] == 0x11 && made[JOIN_SMOV_XF + 63] == 0x11);
    uintptr_t v0, v8, v50;
    memcpy(&v0, made, 8);
    memcpy(&v8, made + 8, 8);
    memcpy(&v50, made + 0x50, 8);
    assert(v0 == (uintptr_t)X4P(JOIN_SMOV_STATIC_VT) && v8 == (uintptr_t)X4P(JOIN_SMOV_VBTABLE) &&
           v50 == (uintptr_t)X4P(JOIN_SMOV_VB2));
    assert(tsmov_ctl[1][2][JOIN_SMOV_XF] == 0x22); /* the cockpit's transform: the session's */
    join_admit_smov(&s, &mine);
    assert(join_smov_equal == 2 && !join_smov_created && !join_smov_written); /* again: nothing to do */

    /* d11: X4's setter drops a static controller at the identity; the controller goes in nudged (x 1e-20,
     * seen by the setter) and holds the session's exact transform after (here all zero, as the wreck
     * engine's) */
    {
        memset(tsmov_obj[1][1] + JOIN_SMOV_CTL, 0, 8);
        tsmov_obj[1][1][JOIN_SMOV_PART_FLAG] = 1;
        join_smov_rec zero = {0x2013u, {0}}; /* a wreck's part (d12) */
        join_tables z = t;
        z.smov = &zero;
        z.nsmov = 1;
        tsmov_sets = 0;
        join_admit_smov(&z, &mine);
        unsigned char *m = NULL;
        memcpy(&m, tsmov_obj[1][1] + JOIN_SMOV_CTL, 8);
        assert(join_smov_created == 1 && tsmov_sets == 1 && m && join_steer_zero(m + JOIN_SMOV_XF, 64) &&
               tsmov_obj[1][1][JOIN_SMOV_PART_FLAG] == 1);
    }
    free(t.smov);
    tsmov_allocs = 0;
    join_smov_fn.alloc = alloc;
    join_smov_fn.pinned = pinned;
    join_world_find = find;
    join_world_map = map;
    join_smov_created = join_smov_written = join_smov_equal = join_smov_other = join_smov_missing = 0;
    printf("join SMOV: a drifting wreck's parts' static controllers captured, a missing one built and set, a transform written, other kinds kept PASS\n");
}
static void test_join_highways(void); /* x4/tests/join/test_behind_join.h */
static void test_join_hwcf(void) {
    const join_find_fn find = join_world_find;
    int (*ids)(join_tables *) = join_world_ids;
    void *map = join_world_map;
    const int on = join_hwcf_on;
    join_world_find = thw_find;
    join_world_ids = thw_ids;
    join_world_map = &thw_side;
    join_hwcf_fn.ctor = thw_ctor;
    join_hwcf_fn.insert = thw_insert;
    join_hwcf_fn.dtor = thw_dtor;
    join_hwcf_fn.pinned = 1;
    static const float a_s[5] = {0.1f, 0.5f, 0.685f, 0.9f, 1.0f},
                       a_j[6] = {0.1f, 0.5f, 0.685f, 0.71f, 0.9f, 1.0f};
    static const float b_s[3] = {0.2f, 0.4f, 0.6f}, b_j[1] = {0.2f}, c_j[1] = {0.3f}, d[2] = {0.25f, 0.75f};
    thw_list(0, 0, 1, a_s, 5, 6);
    thw_list(0, 1, 1, b_s, 3, 4);
    thw_list(0, 2, 1, NULL, 0, 0);
    thw_list(0, 3, 1, d, 2, 2);
    thw_list(0, 4, 0, d, 2, 2);
    thw_list(1, 0, 1, a_j, 6, 6);
    thw_list(1, 1, 1, b_j, 1, 2);
    thw_list(1, 2, 1, c_j, 1, 1);
    thw_list(1, 3, 1, d, 2, 2);
    thw_list(1, 4, 0, NULL, 0, 0);
    /* The saver: every highway, in portable order; C as one record of count 0; the other class left out. */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = 13;
    thw_side = 0;
    assert(thw_ids(&t));
    join_capture_hwcf(&t);
    assert(t.nhwcf == 5 + 3 + 1 + 2 && !join_hwcf_unread && join_hwcf_shape(t.hwcf, t.nhwcf));
    assert(t.hwcf[0].portable == 0x5001u && t.hwcf[0].count == 5 && t.hwcf[4].index == 4 &&
           t.hwcf[8].portable == 0x5003u && !t.hwcf[8].count);
    /* The joiner: each list made the session's. */
    thw_side = 1;
    thw_ctor_calls = thw_insert_calls = thw_dtor_calls = 0;
    join_hwcf_on = 1;
    join_admit_hwcf(&t);
    assert(!strcmp(join_hwcf_why, "-") && join_hwcf_highways == 4 && join_hwcf_equal == 1 &&
           join_hwcf_rewritten == 3 && join_hwcf_missing == 0);
    assert(join_hwcf_built == 2 && join_hwcf_destroyed == 2 && thw_ctor_calls == 1 && thw_insert_calls == 1 &&
           thw_dtor_calls == 2);
    const float *want[4] = {a_s, b_s, NULL, d};
    const unsigned count[4] = {5, 3, 0, 2};
    for (unsigned i = 0; i < 4; i++) {
        uint32_t frac[JOIN_HWCF_MAX];
        unsigned n = 99;
        assert(join_hwcf_read(thw_obj[1][i], frac, &n) && n == count[i]);
        for (unsigned k = 0; k < n; k++) {
            assert(!memcmp(&frac[k], &want[i][k], 4));
        }
    }
    /* Again: every list equal now, nothing written. */
    join_admit_hwcf(&t);
    assert(join_hwcf_equal == 4 && !join_hwcf_rewritten && !join_hwcf_built && !join_hwcf_destroyed);
    /* Off: nothing read. A Junction that names another highway: that highway is missing, not written. */
    join_hwcf_on = 0;
    join_admit_hwcf(&t);
    assert(!strcmp(join_hwcf_why, "off") && !join_hwcf_highways);
    join_hwcf_on = 1;
    {
        uintptr_t v[3];
        memcpy(v, thw_obj[1][3] + JOIN_HWCF_LIST, sizeof(v));
        *(void **)((unsigned char *)v[0] + 0x18) = thw_obj[1][0];
    }
    join_admit_hwcf(&t);
    assert(join_hwcf_missing == 1 && join_hwcf_equal == 3);
    /* The shape. */
    const join_hwcf_rec ok[3] = {{0x5001u, 0, 2, 1u}, {0x5001u, 1, 2, 2u}, {0x5005u, 0, 0, 0u}};
    assert(join_hwcf_shape(ok, 3) && join_hwcf_shape(NULL, 0));
    const join_hwcf_rec fewer[1] = {{0x5001u, 0, 2, 1u}}, index[1] = {{0x5001u, 1, 1, 1u}},
                        twice[2] = {{0x5001u, 0, 1, 1u}, {0x5001u, 0, 1, 2u}},
                        order[2] = {{0x5005u, 0, 0, 0u}, {0x5001u, 0, 0, 0u}},
                        empty[1] = {{0x5001u, 0, 0, 5u}}, none[1] = {{0, 0, 0, 0}},
                        past[1] = {{0x5001u, 0, (uint16_t)(JOIN_HWCF_MAX + 1u), 0u}};
    assert(!join_hwcf_shape(fewer, 1) && !join_hwcf_shape(index, 1) && !join_hwcf_shape(twice, 2) &&
           !join_hwcf_shape(order, 2) && !join_hwcf_shape(empty, 1) && !join_hwcf_shape(none, 1) &&
           !join_hwcf_shape(past, 1));
    join_tables_free(&t);
    test_join_highways();
    memset(&join_hwcf_fn, 0, sizeof(join_hwcf_fn));
    join_hwcf_on = on;
    join_world_find = find;
    join_world_ids = ids;
    join_world_map = map;
}
static double tbclk_now(void) {
    return 206.0;
}
static void test_join_bclk(void) {
    memset(bclk_entries, 0, sizeof(bclk_entries));
    /* the session: a running note and a spent one (a play without a control), where the clock's own insert
     * puts them */
    bclk_entry_t *run = bclk_entry(0x2001u, bclk_motion_key(0x00007f07ee000001ull), 1),
                 *spent = bclk_entry(0x2005u, 0x07000002u, 1);
    run->start = 204.0;
    run->whole = 4.375;
    spent->start = 203.5;
    spent->whole = -1.0;
    spent->over_tick = 6100u;
    run->observed = 1;
    run->seen = 1.5; /* a note the clock took from X4's answers (native_gate_body_clock_observe) */
    const uint32_t rs = (uint32_t)(run - bclk_entries), ss = (uint32_t)(spent - bclk_entries),
                   lo = rs < ss ? rs : ss, hi = rs < ss ? ss : rs;
    const uint32_t other = (hi + 1u) & (BCLK_ENTRIES - 1u);
    bclk_entries[other] =
            (bclk_entry_t){0x2006u, 0, 0x07000003u, 0u, 1.0, 2.0, 0u, 0u, 0.0}; /* not used: left out */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    join_capture_bclk(&t);
    assert(rs != ss && t.nbclk == 2 && (t.bclk[0].slot & ~JOIN_BCLK_OBSERVED) == lo &&
           (t.bclk[1].slot & ~JOIN_BCLK_OBSERVED) == hi);
    {
        const join_bclk_rec *r = (t.bclk[0].slot & ~JOIN_BCLK_OBSERVED) == rs ? &t.bclk[0] : &t.bclk[1],
                            *q = r == &t.bclk[0] ? &t.bclk[1] : &t.bclk[0];
        assert(r->slot == (rs | JOIN_BCLK_OBSERVED) && q->slot == ss);
        assert(r->id == 0x2001u && !r->over_tick && r->motion == 0x07000001u &&
               join_double(r->start) == 204.0 && join_double(r->whole) == 4.375);
        assert(q->id == 0x2005u && q->over_tick == 6100u && q->motion == 0x07000002u &&
               join_double(q->whole) == -1.0);
    }
    /* the joiner: one note of its own, in a slot of its own */
    const uint32_t mine = (hi + 2u) & (BCLK_ENTRIES - 1u);
    memset(bclk_entries, 0, sizeof(bclk_entries));
    bclk_entries[mine] = (bclk_entry_t){0x2001u, 0, 0x07000001u, 1u, 210.0, 6.0, 0u, 0u, 0.0};
    join_bclk_on = 0;
    join_admit_bclk(&t);
    assert(bclk_entries[mine].used && !bclk_entries[rs].used && !join_bclk_written);
    join_bclk_on = 1;
    join_admit_bclk(&t);
    assert(join_bclk_written == 2 && join_bclk_own == 1 && !bclk_entries[mine].used &&
           bclk_entries[rs].used && bclk_entries[rs].id == 0x2001u && bclk_entries[rs].start == 204.0 &&
           bclk_entries[rs].whole == 4.375 && bclk_entries[ss].over_tick == 6100u &&
           bclk_entries[ss].motion == 0x07000002u);
    assert(bclk_entries[rs].observed && isinf(bclk_entries[rs].seen) &&
           !bclk_entries[ss].observed); /* observed, never refined on the joiner */
    assert(bclk_entries[rs].carried && bclk_entries[ss].carried && bclk_carried_left == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " bclk=1:2:1 "));
    }
    /* the joiner's person asks inside its Move: the session's note answers */
    {
        double (*now)(void) = bclk_now_override;
        LONG on = bclk_clock_on;
        DWORD thread = ui_thread;
        bclk_now_override = tbclk_now;
        bclk_clock_on = 1;
        bclk_inside = 1;
        bclk_npc = 0x2001u;
        ui_thread = GetCurrentThreadId();
        double elapsed = 0, whole = 0;
        assert(bclk_clock(0x00007f07ee000001ull, &elapsed, &whole) && whole == 4.375 && elapsed == 2.0);
        bclk_inside = 0;
        bclk_npc = 0;
        bclk_now_override = now;
        bclk_clock_on = on;
        ui_thread = thread;
    }
    /* an empty session table empties the joiner's */
    {
        join_tables e;
        memset(&e, 0, sizeof(e));
        e.version = JOIN_PACKAGE_VERSION;
        join_admit_bclk(&e);
        assert(!join_bclk_written && join_bclk_own == 2 && !bclk_entries[rs].used && !bclk_carried_left);
    }
    free(t.bclk);
    join_bclk_on = 0;
    memset(bclk_entries, 0, sizeof(bclk_entries));
    puts("hot join BCLK: the body clock's notes captured with their slots, the joiner's table replaced, the session's note answers PASS");
}
/* DEFR: the deferred list's posts of the two classes captured in list order (a trade by its parties, the rest
 * counted); the joiner finds its own trade of those parties and posts the events again, leaves a record whose
 * trade it finds twice. */
static _Alignas(16) unsigned char tdf_obj[3][0x40], tdf_node[7][0x30], tdf_ev[5][0x40], tdf_trade[4][0x30],
        tdf_reg[0x98];
static _Alignas(16) unsigned char tdf_bank[(0x8000u / 3u + 1u) * 32u];
static unsigned char tdf_vt[4], tdf_list[16], tdf_out[4][0x40];
static double tdf_time[4];
static void *tdf_to[4];
static unsigned tdf_nposts;
static void *tdf_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xd0u && runtime < 0xd3u ? tdf_obj[runtime - 0xd0u] : NULL;
}
static uint64_t tdf_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime == 0xe9u ? 0 : runtime + 0x1000u;
}
static void tdf_post(void *listener, void *event, double time) {
    if (tdf_nposts < 4u) {
        memcpy(tdf_out[tdf_nposts], event, 0x38);
        tdf_to[tdf_nposts] = listener;
        tdf_time[tdf_nposts] = time;
        ++tdf_nposts;
    }
    free(event);
}
static void *tdf_alloc(size_t bytes) {
    return malloc(bytes < 0x40u ? 0x40u : bytes);
}
/* slot (0-based) of bank 0 holds trade k with ID id and parties */
static void tdf_slot(uint32_t slot, unsigned k, uint64_t id, uint64_t seller, uint64_t buyer,
                     uint64_t partner) {
    unsigned char *g = tdf_bank + (slot / 3u) * 32u, *o = tdf_trade[k];
    uintptr_t vt = (uintptr_t)&tdf_vt[2];
    uint32_t flags = 0;
    memset(o, 0, 0x30);
    memcpy(o, &vt, 8);
    memcpy(o + 8, &id, 8);
    memcpy(o + 0x10, &seller, 8);
    memcpy(o + 0x18, &buyer, 8);
    memcpy(o + 0x20, &partner, 8);
    memcpy(g + (slot % 3u) * 8u, &o, 8);
    memcpy(&flags, g + 0x1c, 4);
    flags |= 1u << (16u + (slot % 3u) * 4u);
    memcpy(g + 0x1c, &flags, 4);
}
static void tdf_link(unsigned n, uint32_t type, uint64_t id, unsigned char *ev, double time) {
    unsigned char *next = n + 1u < 7u ? tdf_node[n + 1] : tdf_node[0];
    memset(tdf_node[n], 0, 0x30);
    memcpy(tdf_node[n], &next, 8);
    memcpy(tdf_node[n] + 0x10, &type, 4);
    memcpy(tdf_node[n] + 0x18, &id, 8);
    memcpy(tdf_node[n] + 0x20, &ev, 8);
    memcpy(tdf_node[n] + 0x28, &time, 8);
}
static void test_join_defr(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    void *(*alloc)(size_t) = join_flight_alloc;
    join_world_find = tdf_find;
    join_world_map = (void *)tdf_obj;
    join_key = tdf_key;
    join_defr_post = tdf_post;
    join_flight_alloc = tdf_alloc;
    for (unsigned k = 0; k < 3u; k++) {
        join_defr_vt_test[k] = (uintptr_t)&tdf_vt[k];
    }
    memset(tdf_obj, 0, sizeof(tdf_obj));
    memset(tdf_bank, 0, sizeof(tdf_bank));
    memset(tdf_reg, 0, sizeof(tdf_reg));
    memset(tdf_ev, 0, sizeof(tdf_ev));
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xd0u + k;
        memcpy(tdf_obj[k] + 8, &runtime, 8);
    }
    {
        unsigned char *bank = tdf_bank;
        memcpy(tdf_reg + 0x58, &bank, 8);
    }
    join_defr_registry_test = tdf_reg;
    join_defr_list_test = tdf_list;
    /* the session: trade 5 (slot 4) sells from 0xd1 to 0xd0; the list: its arrival at 0xd1, a unit back to
     * 0xd0, a listener record (type 1), a post of another class, an arrival at a listener without a portable
     * ID, the arrival at 0xd0 */
    tdf_slot(4, 0, 5, 0xd1, 0xd0, 0xd1);
    {
        uintptr_t a = (uintptr_t)&tdf_vt[0], u = (uintptr_t)&tdf_vt[1], x = (uintptr_t)&tdf_vt[3];
        uint64_t trade = 5, word = 0x20db55294400ull;
        uint32_t amount = 500;
        double stamp = 203.06;
        for (unsigned e = 0; e < 5u; e++) {
            memcpy(tdf_ev[e], e == 1u ? &u : e == 3u ? &x : &a, 8);
            memcpy(tdf_ev[e] + 0x18, e == 1u ? &word : &trade, 8);
            memcpy(tdf_ev[e] + 0x20, &amount, 4);
            memcpy(tdf_ev[e] + 0x28, &stamp, 8);
        }
    }
    {
        uint32_t hi = 0x25u;
        memcpy(tdf_ev[0] + 0x24, &hi, 4);
    } /* the 32 bits above the amount are not the event's */
    memset(tdf_node[0], 0, 0x30);
    {
        unsigned char *first = tdf_node[1];
        memcpy(tdf_node[0], &first, 8);
    }
    tdf_link(1, 3, 0xd1, tdf_ev[0], 208.99);
    tdf_link(2, 3, 0xd0, tdf_ev[1], 209.09);
    tdf_link(3, 1, 0xd0, NULL, 0);
    tdf_link(4, 3, 0xd0, tdf_ev[3], 209.0);
    tdf_link(5, 3, 0xe9, tdf_ev[4], 208.99);
    tdf_link(6, 3, 0xd0, tdf_ev[2], 208.99);
    {
        unsigned char *head = tdf_node[0];
        uint64_t count = 6;
        memcpy(tdf_list, &head, 8);
        memcpy(tdf_list + 8, &count, 8);
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    join_capture_defr(&t);
    assert(t.ndefr == 3 && join_defr_cap_other == 2 && join_defr_cap_unkeyed == 1 &&
           join_defr_cap_class == 1u);
    assert(t.defr[0].portable == 0x10d1u && t.defr[0].cls == JOIN_DEFR_ARRIVED && t.defr[0].index == 0 &&
           t.defr[0].flags == JOIN_DEFR_TRADE && t.defr[0].seller == 0x10d1u && t.defr[0].buyer == 0x10d0u &&
           t.defr[0].partner == 0x10d1u && t.defr[0].amount == 500u && !t.defr[0].word &&
           join_double(t.defr[0].time) == 208.99 && join_double(t.defr[0].stamp) == 203.06);
    assert(t.defr[1].portable == 0x10d0u && t.defr[1].cls == JOIN_DEFR_RETURN && t.defr[1].index == 1 &&
           t.defr[1].flags == JOIN_DEFR_UNIT && t.defr[1].word == 0x20db55294400ull && !t.defr[1].seller &&
           !t.defr[1].amount && join_double(t.defr[1].time) == 209.09);
    assert(t.defr[2].portable == 0x10d0u && t.defr[2].index == 5 && t.defr[2].flags == JOIN_DEFR_TRADE);
    /* the joiner: its load made the trade 9 (slot 8) of the same parties */
    memset(tdf_bank, 0, sizeof(tdf_bank));
    tdf_slot(8, 1, 9, 0xd1, 0xd0, 0xd1);
    tdf_slot(10, 2, 11, 0xd2, 0xd0, 0xd2);
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x10d0u + k;
        ids[k].runtime = 0xd0u + k;
    }
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_defr_on = 0;
    tdf_nposts = 0;
    join_admit_defr(&t, &mine);
    assert(!tdf_nposts && !join_defr_posted);
    join_defr_on = 1;
    join_admit_defr(&t, &mine);
    assert(tdf_nposts == 3 && join_defr_posted == 3 && !join_defr_unmatched && !join_defr_missing &&
           !join_defr_alloc);
    {
        uintptr_t vt;
        uint64_t id, word;
        uint32_t amount, hi;
        double stamp;
        memcpy(&vt, tdf_out[0], 8);
        memcpy(&id, tdf_out[0] + 0x18, 8);
        memcpy(&amount, tdf_out[0] + 0x20, 4);
        memcpy(&hi, tdf_out[0] + 0x24, 4);
        memcpy(&stamp, tdf_out[0] + 0x28, 8);
        assert(tdf_to[0] == tdf_obj[1] && vt == (uintptr_t)&tdf_vt[0] && id == 9u && amount == 500u && !hi &&
               stamp == 203.06 && tdf_time[0] == 208.99);
        memcpy(&vt, tdf_out[1], 8);
        memcpy(&word, tdf_out[1] + 0x18, 8);
        assert(tdf_to[1] == tdf_obj[0] && vt == (uintptr_t)&tdf_vt[1] && word == 0x20db55294400ull &&
               tdf_time[1] == 209.09);
        memcpy(&id, tdf_out[2] + 0x18, 8);
        assert(tdf_to[2] == tdf_obj[0] && id == 9u);
    }
    /* a second trade of the same parties: the arrivals are left, the unit's return still posted */
    tdf_slot(9, 3, 10, 0xd1, 0xd0, 0xd1);
    tdf_nposts = 0;
    join_admit_defr(&t, &mine);
    assert(tdf_nposts == 1 && join_defr_posted == 1 && join_defr_unmatched == 2);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " defr=1:1:2:0:0 "));
    }
    /* a listener the joiner lacks */
    ids[1].portable = 0x20d1u;
    tdf_nposts = 0;
    join_admit_defr(&t, &mine);
    assert(join_defr_missing == 2 && join_defr_posted == 1); /* and a seller it lacks */
    /* a list that does not end at its head is read up to its count */
    tdf_slot(4, 0, 5, 0xd1, 0xd0, 0xd1); /* the session's trade again */
    {
        uint64_t count = 2;
        memcpy(tdf_list + 8, &count, 8);
        join_tables u;
        memset(&u, 0, sizeof(u));
        u.version = JOIN_PACKAGE_VERSION;
        join_capture_defr(&u);
        assert(u.ndefr == 2 && !join_defr_cap_other);
        free(u.defr);
    }
    free(t.defr);
    join_defr_on = 0;
    join_defr_list_test = join_defr_registry_test = NULL;
    memset(join_defr_vt_test, 0, sizeof(join_defr_vt_test));
    join_defr_post = join_defr_post_native;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    join_flight_alloc = alloc;
    puts("hot join DEFR: deferred posts captured in list order, trades matched by their parties and posted again, a twice-found trade left PASS");
}
static void test_join_refp(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tref_find;
    join_world_map = (void *)tref_obj;
    join_need_vt = (uintptr_t)tref_vt;
    memset(tref_obj, 0, sizeof(tref_obj));
    memset(tref_ware, 0, sizeof(tref_ware));
    static const char *names[2] = {"ore", "silicon"};
    for (unsigned w = 0; w < 2u; w++) {
        uint64_t size = strlen(names[w]), cap = 15;
        memcpy(tref_ware[w] + 0x10, names[w], size);
        memcpy(tref_ware[w] + 0x20, &size, 8);
        memcpy(tref_ware[w] + 0x28, &cap, 8);
    }
    for (unsigned k = 0; k < 2u; k++) {
        uint64_t runtime = 0x90u + k;
        uintptr_t vt = k ? 1u : (uintptr_t)tref_vt;
        memcpy(tref_obj[k] + 8, &runtime, 8);
        memcpy(tref_obj[k], &vt, 8);
    }
    /* the session: the reference list inline (capacity 4) with ore 5.18 Cr and silicon 5 Cr; the override
     * list empty */
    {
        uint64_t cap = 4, n = 2;
        unsigned char *v = tref_obj[0] + JOIN_REFP_REFERENCE, *w0 = tref_ware[0], *w1 = tref_ware[1];
        memcpy(v + 0x60, &cap, 8);
        memcpy(v + 0x68, &n, 8);
        memcpy(v, &w0, 8);
        memcpy(v + 24, &w1, 8);
        n = 0;
        memcpy(tref_obj[0] + JOIN_REFP_OVERRIDE + 0x60, &cap, 8);
        memcpy(tref_obj[0] + JOIN_REFP_OVERRIDE + 0x68, &n, 8);
    }
    tref_entry(0, 518, 0);
    tref_entry(1, 500, 500);
    static join_id_rec ids[2];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 2u; k++) {
        ids[k].portable = 0x3090u + k;
        ids[k].runtime = 0x90u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 2;
    join_capture_refp(&t);
    assert(t.nrefp == 1 && t.refp[0].portable == 0x3090u && t.refp[0].which == 1 && t.refp[0].buy == 518 &&
           !t.refp[0].sell && t.refp[0].ware == join_need_ware(tref_ware[0]));
    /* the joiner: its load gave 500; off writes nothing, on writes 518, again equal */
    tref_entry(0, 500, 0);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 2;
    join_refp_on = 0;
    join_admit_refp(&t, &mine);
    {
        int64_t b;
        memcpy(&b, tref_obj[0] + JOIN_REFP_REFERENCE + 8, 8);
        assert(b == 500 && !join_refp_written);
    }
    join_refp_on = 1;
    join_admit_refp(&t, &mine);
    {
        int64_t b;
        memcpy(&b, tref_obj[0] + JOIN_REFP_REFERENCE + 8, 8);
        assert(b == 518 && join_refp_written == 1 && !join_refp_missing);
    }
    join_admit_refp(&t, &mine);
    assert(join_refp_equal == 1 && !join_refp_written);
    /* moved on since (600): left, counted apart; the container another class: missing */
    tref_entry(0, 600, 0);
    join_admit_refp(&t, &mine);
    {
        int64_t b;
        memcpy(&b, tref_obj[0] + JOIN_REFP_REFERENCE + 8, 8);
        assert(b == 600 && join_refp_apart == 1);
    }
    {
        uintptr_t other = 1;
        memcpy(tref_obj[0], &other, 8);
        join_admit_refp(&t, &mine);
        assert(join_refp_missing == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " refp=1:0:0:0:1 "));
    }
    free(t.refp);
    join_refp_on = 0;
    join_need_vt = 0;
    join_world_find = find;
    join_world_map = map;
    puts("hot join REFP: prices with hundredths captured, the joiner's loaded ones set to them, moved ones and another class left PASS");
}
static void test_join_dron(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tdron_find;
    join_world_map = (void *)tdron_obj;
    join_need_vt = (uintptr_t)tdron_vt;
    memset(tdron_obj, 0, sizeof(tdron_obj));
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xa0u + k;
        uintptr_t vt = k == 2u ? 1u : (uintptr_t)tdron_vt;
        memcpy(tdron_obj[k] + 8, &runtime, 8);
        memcpy(tdron_obj[k], &vt, 8);
    }
    /* the session: 0 transport trade (0x10), pending and user none (0x12); 1 as a load leaves it; 2 another
     * class */
    tdron_set(0, 0x10, 0x12, 0x12);
    tdron_set(1, 0x11, 0x11, 0x11);
    tdron_set(2, 0x10, 0x12, 0x12);
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x30a0u + k;
        ids[k].runtime = 0xa0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    join_capture_dron(&t);
    assert(t.ndron == 1 && t.dron[0].portable == 0x30a0u && t.dron[0].pending[0] == 0x12 &&
           t.dron[0].pending[1] == 0x12 && t.dron[0].pending[2] == 0x12 && t.dron[0].user == 0x12);
    /* the joiner: its load wrote the current modes in their places; off writes nothing, on writes the
     * session's, again is equal */
    tdron_set(0, 0x10, 0x10, 0x10);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_dron_on = 0;
    join_admit_dron(&t, &mine);
    {
        uint32_t w[7];
        memcpy(w, tdron_obj[0] + JOIN_DRON_MODES, sizeof(w));
        assert(w[5] == 0x10 && !join_dron_written);
    }
    join_dron_on = 1;
    join_admit_dron(&t, &mine);
    {
        uint32_t w[7];
        memcpy(w, tdron_obj[0] + JOIN_DRON_MODES, sizeof(w));
        assert(w[2] == 0x10 && w[3] == 0x12 && w[4] == 0x12 && w[5] == 0x12 && w[6] == 0x12 &&
               join_dron_written == 1 && !join_dron_missing);
    }
    join_admit_dron(&t, &mine);
    assert(join_dron_equal == 1 && !join_dron_written);
    {
        uintptr_t other = 1;
        memcpy(tdron_obj[0], &other, 8);
        join_admit_dron(&t, &mine);
        assert(join_dron_missing == 1);
        uintptr_t vt = (uintptr_t)tdron_vt;
        memcpy(tdron_obj[0], &vt, 8);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " dron=1:0:0:1 "));
    }
    free(t.dron);
    join_dron_on = 0;
    /* SHGR: container 0 keeps a group for child 1 on the session; the joiner's list has only its own */
    {
        unsigned char *g = tshgr_group[0];
        uint64_t rt = 0xa0u;
        uint32_t key = 7;
        uintptr_t vt = (uintptr_t)X4P(JOIN_SHGR_SOURCE_VT);
        memset(g, 0, 0xb0);
        memcpy(g, &rt, 8);
        memcpy(g + 8, &key, 4);
        memcpy(g + 0x90, &vt, 8);
        tshgr_list[0] = g;
        tshgr_list[1] = NULL;
        unsigned char *b = (unsigned char *)tshgr_list, *e = b + 8;
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST, &b, 8);
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST + 8, &e, 8);
    }
    /* X4's names on this PC: the group's has the number 7 here; on the session's PC it had 4 */
    test_names_keep(0);
    test_names_put(1);
    slotw.keys_unlike = slotw.keys_unread = 0;
    static join_shgr_rec sg[1];
    memset(sg, 0, sizeof(sg));
    sg[0].container = 0x30a0u;
    sg[0].ship = 0x30a1u;
    assert(slotw_number_key(7, &sg[0].key) && sg[0].key != 7);
    sg[0].pad = 4u << 8;
    /* the package has the name's key, and above the flag this PC's number; without a name no record */
    join_capture_shgr(&t);
    assert(t.nshgr == 1 && t.shgr[0].key == sg[0].key && t.shgr[0].pad >> 8 == 7 && !slotw.keys_unread);
    t.nshgr = 0;
    test_names_put(0);
    join_capture_shgr(&t);
    assert(!t.nshgr && slotw.keys_unread == 1);
    test_names_put(1);
    free(t.shgr);
    slotw.keys_unread = 0;
    sg[0].value = 0.0;
    sg[0].changed = 14.857;
    join_tables s;
    memset(&s, 0, sizeof(s));
    s.version = JOIN_PACKAGE_VERSION;
    s.shgr = sg;
    s.nshgr = 1;
    join_shgr_on = 1;
    join_admit_shgr(&s, &mine);
    assert(join_shgr_missing == 1 && !join_shgr_written &&
           join_shgr_nwait == 1); /* missing at the admission: it waits */
    join_shgr_late(9000);
    assert(join_shgr_nwait == 1 && !join_shgr_late_written); /* not made yet: still waiting */
    tshgr_make(tdron_obj[0]);
    join_shgr_late(9001);
    {
        double c;
        memcpy(&c, tshgr_group[1] + 0x70, 8);
        assert(!join_shgr_nwait && join_shgr_late_written == 1 && c == 14.857);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " shgr=1:0:0:1:0:1:0:0 ") &&
               strstr(status, " shgr_names=1:0 "));
    }
    /* made and touched already (a time of its own): left; never made: expires */
    {
        unsigned char *b = (unsigned char *)tshgr_list, *e = b + 8;
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST, &b, 8);
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST + 8, &e, 8);
    }
    join_admit_shgr(&s, &mine);
    tshgr_make(tdron_obj[0]);
    {
        double t = 410.5;
        memcpy(tshgr_group[1] + 0x70, &t, 8);
    }
    join_shgr_late(9100);
    {
        double c;
        memcpy(&c, tshgr_group[1] + 0x70, 8);
        assert(join_shgr_late_left == 1 && !join_shgr_late_written && c == 410.5 && !join_shgr_nwait);
    }
    {
        unsigned char *b = (unsigned char *)tshgr_list, *e = b + 8;
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST, &b, 8);
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST + 8, &e, 8);
    }
    join_admit_shgr(&s, &mine);
    join_shgr_late(9200);
    join_shgr_late(9200 + JOIN_SHGR_WAIT);
    assert(join_shgr_expired == 1 && !join_shgr_nwait);
    /* a child recorded by its runtime ID (no portable ID at T): looked up as that runtime */
    sg[0].ship = 0xa1u;
    sg[0].pad = JOIN_SHGR_RUNTIME | 7u << 8; /* the same number on both PCs */
    join_shgr_wait_until = 0;
    join_admit_shgr(&s, &mine);
    assert(join_shgr_nwait == 1);
    tshgr_make(tdron_obj[0]);
    join_shgr_late(9300);
    {
        double c;
        memcpy(&c, tshgr_group[1] + 0x70, 8);
        assert(join_shgr_late_written == 1 && c == 14.857 && slotw.keys_unlike == 2);
    }
    /* a container the joiner cannot look up yet (under construction): the record waits for it */
    {
        unsigned char *b = (unsigned char *)tshgr_list, *e = b + 8;
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST, &b, 8);
        memcpy(tdron_obj[0] + JOIN_SHGR_LIST + 8, &e, 8);
    }
    {
        uint64_t gone = 0xa9u;
        memcpy(tdron_obj[0] + 8, &gone, 8);
        join_shgr_wait_until = 0;
        join_admit_shgr(&s, &mine);
        assert(join_shgr_nwait == 1 && join_shgr_missing == 1);
        join_shgr_late(9500);
        assert(join_shgr_nwait == 1);
        gone = 0xa0u;
        memcpy(tdron_obj[0] + 8, &gone, 8);
    }
    tshgr_make(tdron_obj[0]);
    join_shgr_late(9501);
    {
        double c;
        memcpy(&c, tshgr_group[1] + 0x70, 8);
        assert(join_shgr_late_written == 1 && !join_shgr_nwait && c == 14.857);
    }
    join_shgr_on = 0;
    join_shgr_wait_until = 0;
    test_names_keep(1);
    join_need_vt = 0;
    join_world_find = find;
    join_world_map = map;
    puts("hot join DRON: pending and user drone modes captured and written; SHGR: a group the joiner lacks made by the engine and written PASS");
}
/* DOOR: a container whose dock doors are not set up is a record; the joiner's, set up by its load, is
 * cleared; another class is none. */
static _Alignas(16) unsigned char tdoor_obj[3][0xa40], tdoor_block[2][0x10 + 2 * 0x70], tdoor_inner[0x40];
static unsigned char tdoor_vt[8];
static void *tdoor_freed[4];
static size_t tdoor_bytes[4];
static unsigned tdoor_frees;
static void tdoor_free(void *p, size_t bytes) {
    if (tdoor_frees < 4u) {
        tdoor_freed[tdoor_frees] = p;
        tdoor_bytes[tdoor_frees] = bytes;
    }
    ++tdoor_frees;
}
/* The doors' map of container 0 as a set-up leaves it: a first block of two entries (one used, its vector of
 * 8 on the heap; one free) and a second block of one used entry (its vector inline). */
static void tdoor_map(void) {
    unsigned char *m = tdoor_obj[0] + JOIN_DOOR_MAP, *b0 = tdoor_block[0], *b1 = tdoor_block[1],
                  *inner = tdoor_inner;
    uint64_t v;
    memset(tdoor_block, 0, sizeof(tdoor_block));
    memset(m, 0, 0x40);
    tdoor_frees = 0;
    v = 2;
    memcpy(m + 8, &v, 8);
    memcpy(m + 0x38, &b0, 8);
    v = 2;
    memcpy(b0, &v, 8);
    memcpy(b0 + 8, &b1, 8);
    v = 1;
    memcpy(b1, &v, 8);
    v = 0x77;
    memcpy(b0 + 0x10, &v, 8);
    memcpy(b0 + 0x10 + 0x28, &inner, 8);
    v = 8;
    memcpy(b0 + 0x10 + 0x48, &v, 8); /* entry 0: used, a heap vector of capacity 8 */
    v = 4;
    memcpy(b0 + 0x10 + 0x70 + 0x48, &v, 8); /* entry 1: free */
    v = 0x78;
    memcpy(b1 + 0x10, &v, 8);
    v = 4;
    memcpy(b1 + 0x10 + 0x48, &v, 8); /* block 2's entry: used, inline */
}
static void *tdoor_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xb0u && runtime < 0xb3u ? tdoor_obj[runtime - 0xb0u] : NULL;
}
static void test_join_door(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    void (*dfree)(void *, size_t) = join_door_free;
    join_door_free = tdoor_free;
    join_world_find = tdoor_find;
    join_world_map = (void *)tdoor_obj;
    join_need_vt = (uintptr_t)tdoor_vt;
    memset(tdoor_obj, 0, sizeof(tdoor_obj));
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xb0u + k;
        uintptr_t vt = k == 2u ? 1u : (uintptr_t)tdoor_vt;
        memcpy(tdoor_obj[k] + 8, &runtime, 8);
        memcpy(tdoor_obj[k], &vt, 8);
    }
    tdoor_obj[1][JOIN_DOOR_READY] =
            1; /* the session: container 0 not set up, container 1 set up with an empty map, 2 another class */
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x30b0u + k;
        ids[k].runtime = 0xb0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    join_capture_door(&t);
    assert(t.ndoor == 2 && t.door[0].portable == 0x30b0u && t.door[0].flags == 3 &&
           t.door[1].portable == 0x30b1u && t.door[1].flags == 2);
    {
        uint64_t v = 5;
        memcpy(tdoor_obj[1] + JOIN_DOOR_MAP + 8, &v, 8);
        join_tables u;
        memset(&u, 0, sizeof(u));
        u.version = JOIN_PACKAGE_VERSION;
        u.ids = ids;
        u.nids = 3;
        join_capture_door(&u);
        assert(u.ndoor == 1);
        free(u.door);
        v = 0;
        memcpy(tdoor_obj[1] + JOIN_DOOR_MAP + 8, &v, 8);
    } /* set up, with an open door: none */
    /* the joiner: its load set both up; off writes nothing, on clears container 0 alone, again is equal */
    tdoor_obj[0][JOIN_DOOR_READY] = 1;
    tdoor_map();
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_door_on = 0;
    join_admit_door(&t, &mine);
    assert(tdoor_obj[0][JOIN_DOOR_READY] == 1 && !join_door_written);
    join_door_on = 1;
    join_admit_door(&t, &mine);
    assert(!tdoor_obj[0][JOIN_DOOR_READY] && tdoor_obj[1][JOIN_DOOR_READY] == 1 && join_door_written == 1 &&
           join_door_equal == 1 && !join_door_missing);
    {
        unsigned char *m = tdoor_obj[0] + JOIN_DOOR_MAP, *b0 = tdoor_block[0], *p;
        uint64_t v; /* the map taken down as the engine does */
        assert(tdoor_frees == 2 && tdoor_freed[0] == (void *)tdoor_inner && tdoor_bytes[0] == 0x40u &&
               tdoor_freed[1] == (void *)tdoor_block[1] && tdoor_bytes[1] == 0x80u);
        memcpy(&v, m + 8, 8);
        assert(!v);
        memcpy(&v, m + 0x30, 8);
        assert(v == 2);
        memcpy(&p, m + 0x10, 8);
        assert(p == b0 + 0x10);
        memcpy(&p, m + 0x20, 8);
        assert(p == m);
        memcpy(&v, m + 0x28, 8);
        assert(!v);
        memcpy(&v, b0 + 0x10, 8);
        assert(!v);
        memcpy(&p, b0 + 0x10 + 0x10, 8);
        assert(p == b0 + 0x10 + 0x70);
        memcpy(&p, b0 + 0x10 + 0x70 + 0x10, 8);
        assert(!p);
        memcpy(&p, b0 + 8, 8);
        assert(!p);
    }
    /* a map that does not read as one (a used entry with a capacity below 4): left as it is, counted missing
     */
    {
        uint64_t v = 1;
        tdoor_obj[0][JOIN_DOOR_READY] = 1;
        tdoor_map();
        memcpy(tdoor_block[0] + 0x10 + 0x48, &v, 8);
        join_admit_door(&t, &mine);
        assert(tdoor_obj[0][JOIN_DOOR_READY] == 1 && join_door_missing == 1 && !tdoor_frees);
        tdoor_obj[0][JOIN_DOOR_READY] = 0;
        memset(tdoor_obj[0] + JOIN_DOOR_MAP, 0, 0x40);
    }
    /* the session's map empty, its doors up (flags 2): the joiner's map is taken down, its byte stays */
    {
        unsigned char *keep = tdoor_obj[1] + JOIN_DOOR_MAP, save[0x40];
        memcpy(save, keep, 0x40);
        tdoor_obj[0][JOIN_DOOR_READY] = 1;
        tdoor_map();
        t.door[0].flags = 2;
        join_admit_door(&t, &mine);
        uint64_t v;
        memcpy(&v, tdoor_obj[0] + JOIN_DOOR_MAP + 8, 8);
        assert(!v && tdoor_obj[0][JOIN_DOOR_READY] == 1 && join_door_written == 1 && tdoor_frees == 2);
        t.door[0].flags = 3;
        tdoor_obj[0][JOIN_DOOR_READY] = 0;
        memcpy(keep, save, 0x40);
    }
    join_admit_door(&t, &mine);
    assert(join_door_equal == 2 && !join_door_written);
    {
        uintptr_t other = 1;
        memcpy(tdoor_obj[0], &other, 8);
        tdoor_obj[0][JOIN_DOOR_READY] = 1;
        join_admit_door(&t, &mine);
        assert(tdoor_obj[0][JOIN_DOOR_READY] == 1 && join_door_missing == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " door=1:0:1:1 "));
    }
    free(t.door);
    join_door_on = 0;
    join_need_vt = 0;
    join_door_free = dfree;
    join_world_find = find;
    join_world_map = map;
    puts("hot join DOOR: a container without its dock doors set up captured, the joiner's cleared, another class left PASS");
}
/* KIDS: the order of a bucket of the session's children is records; the joiner's bucket and its two lists of
 * all children take it; a bucket of one child or of the save's children alone is none; other children: apart,
 * nothing written. */
static _Alignas(16) unsigned char tkids_obj[5][0x200], tkids_table[0x20], tkids_buckets[6][0x20];
static unsigned char *tkids_b3[3], *tkids_b5[1], *tkids_la[4], *tkids_lb[4];
static int tkids_saved;
static void *tkids_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xc0u && runtime < 0xc5u ? tkids_obj[runtime - 0xc0u] : NULL;
}
static uint64_t tkids_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime == 0xc0u                     ? 0x30c0u
           : runtime > 0xc0u && runtime < 0xc5u ? (tkids_saved ? 0x3000u : 0x8000000000000000ull) + runtime
                                                : 0;
}
static void tkids_vec(unsigned char *at, void *begin, size_t n) {
    unsigned char *b = begin, *e = b + 8u * n;
    memcpy(at, &b, 8);
    memcpy(at + 8, &e, 8);
    memcpy(at + 16, &e, 8);
}
static void test_join_kids(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_world_find = tkids_find;
    join_world_map = (void *)tkids_obj;
    join_key = tkids_key;
    tkids_saved = 0;
    memset(tkids_obj, 0, sizeof(tkids_obj));
    memset(tkids_table, 0, sizeof(tkids_table));
    memset(tkids_buckets, 0, sizeof(tkids_buckets));
    for (unsigned k = 0; k < 5u; k++) {
        uint64_t runtime = 0xc0u + k;
        memcpy(tkids_obj[k] + 8, &runtime, 8);
    }
    unsigned char *P = tkids_obj[0], *K1 = tkids_obj[1], *K2 = tkids_obj[2], *K3 = tkids_obj[3],
                  *K4 = tkids_obj[4];
    /* the parent's six buckets: bucket 3 holds three children, bucket 5 one; its two lists hold all four */
    {
        unsigned char *t0 = tkids_table, *b = tkids_buckets[0], *e = tkids_buckets[0] + sizeof(tkids_buckets);
        memcpy(P + JOIN_KIDS_TABLE, &t0, 8);
        memcpy(tkids_table + 8, &b, 8);
        memcpy(tkids_table + 0x10, &e, 8);
    }
    tkids_b3[0] = K1;
    tkids_b3[1] = K2;
    tkids_b3[2] = K3;
    tkids_b5[0] = K4;
    tkids_vec(tkids_buckets[3], tkids_b3, 3);
    tkids_vec(tkids_buckets[5], tkids_b5, 1);
    tkids_la[0] = K1;
    tkids_la[1] = K2;
    tkids_la[2] = K3;
    tkids_la[3] = K4;
    tkids_lb[0] = K4;
    tkids_lb[1] = K1;
    tkids_lb[2] = K2;
    tkids_lb[3] = K3;
    tkids_vec(P + JOIN_KIDS_LIST_A, tkids_la, 4);
    tkids_vec(P + JOIN_KIDS_LIST_B, tkids_lb, 4);
    static join_id_rec ids[5];
    memset(ids, 0, sizeof(ids));
    ids[0].portable = 0x30c0u;
    ids[0].runtime = 0xc0u;
    for (unsigned k = 1; k < 5u; k++) {
        ids[k].portable = 0x8000000000000000ull + 0xc0u + k;
        ids[k].runtime = 0xc0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 5;
    join_capture_kids(&t);
    assert(t.nkids == 3 && t.kids[0].parent == 0x30c0u && t.kids[0].bucket == 3 && t.kids[0].index == 0 &&
           t.kids[0].child == 0x80000000000000c1ull && t.kids[1].index == 1 &&
           t.kids[1].child == 0x80000000000000c2ull && t.kids[2].index == 2 &&
           t.kids[2].child == 0x80000000000000c3ull);
    /* children of the save alone under a parent of the save: a load gives the same order, no record */
    {
        join_tables u;
        memset(&u, 0, sizeof(u));
        u.version = JOIN_PACKAGE_VERSION;
        u.ids = ids;
        u.nids = 1;
        tkids_saved = 1;
        join_capture_kids(&u);
        assert(!u.nkids);
        tkids_saved = 0;
    }
    /* the joiner: the save's order K3, K1, K2 in the bucket and in both lists */
    tkids_b3[0] = K3;
    tkids_b3[1] = K1;
    tkids_b3[2] = K2;
    tkids_la[0] = K3;
    tkids_la[1] = K1;
    tkids_la[2] = K2;
    tkids_lb[1] = K3;
    tkids_lb[2] = K1;
    tkids_lb[3] = K2;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 5;
    join_kids_on = 0;
    join_admit_kids(&t, &mine);
    assert(tkids_b3[0] == K3 && !join_kids_written);
    join_kids_on = 1;
    join_admit_kids(&t, &mine);
    assert(join_kids_written == 1 && !join_kids_apart && !join_kids_missing && tkids_b3[0] == K1 &&
           tkids_b3[1] == K2 && tkids_b3[2] == K3 && tkids_b5[0] == K4);
    assert(tkids_la[0] == K1 && tkids_la[1] == K2 && tkids_la[2] == K3 && tkids_la[3] == K4 &&
           tkids_lb[0] == K4 && tkids_lb[1] == K1 && tkids_lb[2] == K2 && tkids_lb[3] == K3);
    join_admit_kids(&t, &mine);
    assert(join_kids_equal == 1 && !join_kids_written);
    /* another child in the joiner's bucket: apart, nothing written; another number of children: missing */
    tkids_b3[0] = K2;
    tkids_b3[1] = K1;
    tkids_b3[2] = K4;
    join_admit_kids(&t, &mine);
    assert(join_kids_apart == 1 && tkids_b3[0] == K2 && tkids_b3[2] == K4);
    tkids_vec(tkids_buckets[3], tkids_b3, 2);
    join_admit_kids(&t, &mine);
    assert(join_kids_missing == 1 && tkids_b3[0] == K2);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " kids=1:0:0:0:1 "));
    }
    free(t.kids);
    join_kids_on = 0;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    puts("hot join KIDS: the order of the session's children captured, the joiner's bucket and lists set to it, other children left PASS");
}
/* ACCT: a container on another account than the default is a record, one that owns its account is none; the
 * joiner's loaded container (the default) takes the session's handle when its own table knows it. */
static _Alignas(16) unsigned char tacct_obj[4][0x800];
static unsigned char tacct_vt[8];
static void *tacct_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xd0u && runtime < 0xd4u ? tacct_obj[runtime - 0xd0u] : NULL;
}
static int tacct_known(uint64_t handle) {
    return handle == 0x124u || handle == 0xb0u;
}
static void tacct_set(unsigned k, uint64_t handle, unsigned char owned) {
    memcpy(tacct_obj[k] + JOIN_ACCT_HANDLE, &handle, 8);
    memcpy(tacct_obj[k] + JOIN_ACCT_OWNED, &owned, 1);
}
static uint64_t tacct_get(unsigned k) {
    uint64_t h;
    memcpy(&h, tacct_obj[k] + JOIN_ACCT_HANDLE, 8);
    return h;
}
static void test_join_acct(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    int (*known)(uint64_t) = join_acct_known;
    join_world_find = tacct_find;
    join_world_map = (void *)tacct_obj;
    join_need_vt = (uintptr_t)tacct_vt;
    join_acct_known = tacct_known;
    memset(tacct_obj, 0, sizeof(tacct_obj));
    for (unsigned k = 0; k < 4u; k++) {
        uint64_t runtime = 0xd0u + k;
        uintptr_t vt = k == 3u ? 1u : (uintptr_t)tacct_vt;
        memcpy(tacct_obj[k] + 8, &runtime, 8);
        memcpy(tacct_obj[k], &vt, 8);
    }
    /* the session: 0 on its faction's account, 1 on the default, 2 the owner of its account, 3 another class
     */
    tacct_set(0, 0x124u, 0);
    tacct_set(1, 1u, 0);
    tacct_set(2, 0x14cu, 1);
    tacct_set(3, 0x124u, 0);
    static join_id_rec ids[4];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 4u; k++) {
        ids[k].portable = 0x30d0u + k;
        ids[k].runtime = 0xd0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 4;
    join_capture_acct(&t);
    assert(t.nacct == 1 && t.acct[0].portable == 0x30d0u && t.acct[0].account == 0x124u);
    /* the joiner: its loaded container is on the default; off writes nothing, on writes the handle, again is
     * equal */
    tacct_set(0, 1u, 0);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 4;
    join_acct_on = 0;
    join_admit_acct(&t, &mine);
    assert(tacct_get(0) == 1u && !join_acct_written);
    join_acct_on = 1;
    join_admit_acct(&t, &mine);
    assert(tacct_get(0) == 0x124u && join_acct_written == 1 && !join_acct_missing && !join_acct_unknown);
    join_admit_acct(&t, &mine);
    assert(join_acct_equal == 1 && !join_acct_written);
    /* a handle the joiner's table does not know: left, counted */
    tacct_set(0, 1u, 0);
    t.acct[0].account = 0x999u;
    join_admit_acct(&t, &mine);
    assert(tacct_get(0) == 1u && join_acct_unknown == 1 && !join_acct_written);
    /* the joiner's container owns its account, or is another class: missing, nothing written */
    t.acct[0].account = 0x124u;
    tacct_set(0, 0x150u, 1);
    join_admit_acct(&t, &mine);
    assert(tacct_get(0) == 0x150u && join_acct_missing == 1);
    {
        uintptr_t other = 1;
        memcpy(tacct_obj[0], &other, 8);
        tacct_set(0, 1u, 0);
        join_admit_acct(&t, &mine);
        assert(tacct_get(0) == 1u && join_acct_missing == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " acct=1:0:0:1:0 "));
    }
    free(t.acct);
    join_acct_on = 0;
    join_need_vt = 0;
    join_acct_known = known;
    join_world_find = find;
    join_world_map = map;
    puts("hot join ACCT: a container's account captured, the joiner's default set to it, an unknown handle and an owner left PASS");
}
/* NEED: a container's two ware maps and its byte are records; the joiner's unset container gets the engine's
 * maps (the test's fill), then the session's amounts and byte; other wares: apart, nothing written; another
 * class: none. */
static _Alignas(16) unsigned char tneed_obj[3][0xa00], tneed_map[4][0x30], tneed_heap[2][64],
        tneed_ware[5][0x30];
static unsigned char tneed_vt[8];
static unsigned tneed_fills;
static void *tneed_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xf0u && runtime < 0xf3u ? tneed_obj[runtime - 0xf0u] : NULL;
}
static void tneed_put(unsigned char *at, unsigned ware, int32_t amount) {
    uint64_t q0 = (uint64_t)(uintptr_t)at ^ (uint64_t)(uintptr_t)tneed_ware[ware];
    uint32_t d8 = ((uint32_t)q0 & 0x7fffffffu) ^ (uint32_t)amount;
    memcpy(at, &q0, 8);
    memcpy(at + 8, &d8, 4);
}
static void tneed_set(unsigned char *map, unsigned char *heap, unsigned n, const unsigned *wares,
                      const int32_t *amounts) {
    uint64_t cap = heap ? 4u : 2u, count = n;
    unsigned char *base = heap ? heap : map;
    memset(map, 0, 0x30);
    if (heap) {
        memcpy(map, &heap, 8);
    }
    memcpy(map + 0x20, &cap, 8);
    memcpy(map + 0x28, &count, 8);
    for (unsigned e = 0; e < n; e++) {
        tneed_put(base + 16u * e, wares[e], amounts[e]);
    }
}
static void tneed_fill(
        void *container) { /* the engine's own: the first map with wares 0 and 1 (fresh amounts), the second with ware 2 */
    unsigned char *o = container, *m0 = tneed_map[2], *m1 = tneed_map[3], one = 1;
    static const unsigned w0[2] = {1, 0}, w1[1] = {2};
    static const int32_t a0[2] = {40, -3}, a1[1] = {9};
    tneed_set(m0, NULL, 2, w0, a0);
    tneed_set(m1, NULL, 1, w1, a1);
    memcpy(o + JOIN_NEED_MAP, &m0, 8);
    memcpy(o + JOIN_NEED_MAP2, &m1, 8);
    memcpy(o + JOIN_NEED_VALID, &one, 1);
    ++tneed_fills;
}
static void test_join_needs_cost(void); /* x4/tests/join/test_behind_join.h */
static void test_join_need(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_need_fill_fn fill = join_need_fill;
    join_world_find = tneed_find;
    join_world_map = (void *)tneed_obj;
    join_need_vt = (uintptr_t)tneed_vt;
    join_need_fill = tneed_fill;
    tneed_fills = 0;
    memset(tneed_obj, 0, sizeof(tneed_obj));
    memset(tneed_ware, 0, sizeof(tneed_ware));
    static const char *names[5] = {"energycells", "hullparts", "claytronics",
                                   "advancedcomposites_of_a_long_name", "water"};
    static char longname[40];
    for (unsigned w = 0; w < 5u;
         w++) { /* a ware: its ID a std::string at +0x10 (inline below 16 bytes, else a pointer) */
        uint64_t size = strlen(names[w]), cap = size < 16u ? 15u : 47u;
        if (size < 16u) {
            memcpy(tneed_ware[w] + 0x10, names[w], size);
        } else {
            char *p = longname;
            strcpy(longname, names[w]);
            memcpy(tneed_ware[w] + 0x10, &p, 8);
        }
        memcpy(tneed_ware[w] + 0x20, &size, 8);
        memcpy(tneed_ware[w] + 0x28, &cap, 8);
    }
    uint64_t key[5];
    for (unsigned w = 0; w < 5u; w++) {
        key[w] = join_need_ware(tneed_ware[w]);
        assert(key[w]);
    }
    /* FNV-1a of the ID, the same on every client */
    {
        uint64_t h = 0xcbf29ce484222325ull;
        for (const char *c = names[3]; *c; c++) {
            h = (h ^ (unsigned char)*c) * 0x100000001b3ull;
        }
        assert(h == key[3]);
    }
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xf0u + k;
        memcpy(tneed_obj[k] + 8, &runtime, 8);
    }
    {
        uintptr_t vt = (uintptr_t)tneed_vt;
        memcpy(tneed_obj[0], &vt, 8);
        memcpy(tneed_obj[1], &vt, 8);
    } /* 0 and 1: containers; 2: another class */
    /* the session: container 0 has both maps (the first on the heap: three wares) and the byte; container 1
     * has nothing */
    static const unsigned w0[3] = {0, 1, 3}, w1[1] = {2};
    static const int32_t a0[3] = {25375, -3, 292}, a1[1] = {1516};
    tneed_set(tneed_map[0], tneed_heap[0], 3, w0, a0);
    tneed_set(tneed_map[1], NULL, 1, w1, a1);
    {
        unsigned char *m0 = tneed_map[0], *m1 = tneed_map[1], one = 1;
        memcpy(tneed_obj[0] + JOIN_NEED_MAP, &m0, 8);
        memcpy(tneed_obj[0] + JOIN_NEED_MAP2, &m1, 8);
        memcpy(tneed_obj[0] + JOIN_NEED_VALID, &one, 1);
    }
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x30f0u + k;
        ids[k].runtime = 0xf0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    join_capture_need(&t);
    assert(t.nneed == 5 && !t.need[0].which && t.need[0].portable == 0x30f0u && t.need[0].flags == 7 &&
           t.need[0].ware == 1);
    for (unsigned e = 1; e < 4u; e++) {
        assert(t.need[e].which == 1 && (e == 1 || t.need[e - 1].ware < t.need[e].ware));
    }
    assert(t.need[4].which == 2 && t.need[4].ware == key[2] && t.need[4].amount == 1516);
    {
        int seen = 0;
        for (unsigned e = 1; e < 4u; e++) {
            seen |= t.need[e].ware == key[0] && t.need[e].amount == 25375 ? 1
                    : t.need[e].ware == key[1] && t.need[e].amount == -3  ? 2
                    : t.need[e].ware == key[3] && t.need[e].amount == 292 ? 4
                                                                          : 0;
        }
        assert(seen == 7);
    }
    /* (the package test above checks the section's shape) */
    /* a session whose first map held two wares, for the joiner's fill to meet: energycells 25375 (the fill
     * says -3), hullparts -3 (40) */
    static join_need_rec two[4];
    memset(two, 0, sizeof(two));
    two[0].portable = 0x30f0u;
    two[0].ware = 1;
    two[0].flags = 6; /* both maps, the byte clear: left from before its inputs changed */
    two[1].portable = two[2].portable = two[3].portable = 0x30f0u;
    two[1].which = two[2].which = 1;
    two[3].which = 2;
    two[1].ware = key[0] < key[1] ? key[0] : key[1];
    two[1].amount = key[0] < key[1] ? 25375 : -3;
    two[2].ware = key[0] < key[1] ? key[1] : key[0];
    two[2].amount = key[0] < key[1] ? -3 : 25375;
    two[3].ware = key[2];
    two[3].amount = 1516;
    join_tables s;
    memset(&s, 0, sizeof(s));
    s.version = JOIN_PACKAGE_VERSION;
    s.need = two;
    s.nneed = 4;
    /* the joiner: its loaded container has no map and no byte */
    memset(tneed_obj[0] + JOIN_NEED_VALID, 0, 1);
    memset(tneed_obj[0] + JOIN_NEED_MAP, 0, 16);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_need_on = 0;
    join_admit_need(&s, &mine);
    assert(!tneed_fills && !join_need_seen);
    join_need_on = 1;
    join_admit_need(&s, &mine);
    assert(tneed_fills == 1 && join_need_seen == 1 && join_need_filled == 1 && join_need_patched == 1 &&
           !join_need_apart && !join_need_missing);
    {
        uint64_t ware;
        int32_t amount;
        unsigned char valid =
                9; /* the fill's entries (hullparts, energycells) now hold the session's amounts, the byte is clear */
        assert(join_need_entry(tneed_map[2], &ware, &amount) && ware == key[1] && amount == -3);
        assert(join_need_entry(tneed_map[2] + 16, &ware, &amount) && ware == key[0] && amount == 25375);
        assert(join_need_entry(tneed_map[3], &ware, &amount) && ware == key[2] && amount == 1516);
        memcpy(&valid, tneed_obj[0] + JOIN_NEED_VALID, 1);
        assert(!valid);
    }
    join_admit_need(&s, &mine);
    assert(tneed_fills == 1 && join_need_equal == 1 && !join_need_patched); /* again: equal, no second fill */
    /* other wares on the session (three in the first map): apart, the joiner's amounts stay */
    join_admit_need(&t, &mine);
    assert(join_need_apart == 1 && !join_need_patched && !join_need_equal);
    {
        uint64_t ware;
        int32_t amount;
        assert(join_need_entry(tneed_map[2], &ware, &amount) && amount == -3);
    }
    /* the record's object is another class on the joiner, or its class differs: missing */
    two[0].ware = 2;
    join_admit_need(&s, &mine);
    assert(join_need_missing == 1);
    two[0].ware = 1;
    {
        uintptr_t other = 1;
        memcpy(tneed_obj[0], &other, 8);
        join_admit_need(&s, &mine);
        assert(join_need_missing == 1 && tneed_fills == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " need=1:1:0:0:0:0:1 "));
    }
    /* a map that is none (a count above its capacity): no record of that container */
    {
        uintptr_t vt = (uintptr_t)tneed_vt;
        uint64_t bad = 9;
        unsigned char *m0 = tneed_map[0], one = 1;
        memcpy(tneed_obj[0], &vt, 8);
        memcpy(tneed_obj[0] + JOIN_NEED_MAP, &m0, 8);
        memcpy(tneed_obj[0] + JOIN_NEED_VALID, &one, 1);
        memcpy(tneed_map[0] + 0x28, &bad, 8);
        free(t.need);
        t.need = NULL;
        t.nneed = 0;
        join_capture_need(&t);
        assert(!t.nneed);
    }
    test_join_needs_cost();
    free(t.need);
    join_need_on = 0;
    join_need_vt = 0;
    join_need_fill = fill;
    join_world_find = find;
    join_world_map = map;
    puts("hot join NEED: a container's resource needs captured, the joiner's made by the engine's fill and set to the session's, other wares apart PASS");
}
/* PMOD: a processing module's due time and state time are records; the joiner's module takes them; another
 * class is none. */
static _Alignas(16) unsigned char tpmod_obj[3][0x400];
static unsigned char tpmod_vt[8];
static void *tpmod_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xe0u && runtime < 0xe3u ? tpmod_obj[runtime - 0xe0u] : NULL;
}
static void test_join_pmod(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tpmod_find;
    join_world_map = (void *)tpmod_obj;
    join_pmod_vt = (uintptr_t)tpmod_vt;
    memset(tpmod_obj, 0, sizeof(tpmod_obj));
    for (unsigned k = 0; k < 3u; k++) {
        uint64_t runtime = 0xe0u + k;
        memcpy(tpmod_obj[k] + 8, &runtime, 8);
    }
    {
        uintptr_t vt = (uintptr_t)tpmod_vt;
        memcpy(tpmod_obj[0], &vt, 8);
        memcpy(tpmod_obj[2], &vt, 8);
    } /* objects 0 and 2: modules; 1: another class */
    double due0 = 210.5, since0 = 190.25, due2 = 233.0, since2 = 0.0;
    memcpy(tpmod_obj[0] + JOIN_PMOD_NEXT, &due0, 8);
    memcpy(tpmod_obj[0] + JOIN_PMOD_SINCE, &since0, 8);
    memcpy(tpmod_obj[2] + JOIN_PMOD_NEXT, &due2, 8);
    memcpy(tpmod_obj[2] + JOIN_PMOD_SINCE, &since2, 8);
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned k = 0; k < 3u; k++) {
        ids[k].portable = 0x30e0u + k;
        ids[k].runtime = 0xe0u + k;
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    t.ids = ids;
    t.nids = 3;
    join_capture_pmod(&t);
    assert(t.npmod == 2 && t.pmod[0].portable == 0x30e0u && t.pmod[1].portable == 0x30e2u);
    {
        double d;
        memcpy(&d, &t.pmod[0].next, 8);
        assert(d == 210.5);
        memcpy(&d, &t.pmod[0].since, 8);
        assert(d == 190.25);
        memcpy(&d, &t.pmod[1].next, 8);
        assert(d == 233.0);
    }
    /* the joiner: its loaded modules are due at once (0); off writes nothing, on writes both times, again is
     * equal */
    memset(tpmod_obj[0] + JOIN_PMOD_NEXT, 0, 8);
    memset(tpmod_obj[0] + JOIN_PMOD_SINCE, 0, 8);
    memset(tpmod_obj[2] + JOIN_PMOD_NEXT, 0, 8);
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.version = JOIN_PACKAGE_VERSION;
    mine.ids = ids;
    mine.nids = 3;
    join_pmod_on = 0;
    join_admit_pmod(&t, &mine);
    {
        double d;
        memcpy(&d, tpmod_obj[0] + JOIN_PMOD_NEXT, 8);
        assert(d == 0.0 && !join_pmod_written);
    }
    join_pmod_on = 1;
    join_admit_pmod(&t, &mine);
    {
        double d;
        memcpy(&d, tpmod_obj[0] + JOIN_PMOD_NEXT, 8);
        assert(d == 210.5);
        memcpy(&d, tpmod_obj[0] + JOIN_PMOD_SINCE, 8);
        assert(d == 190.25);
        memcpy(&d, tpmod_obj[2] + JOIN_PMOD_NEXT, 8);
        assert(d == 233.0 && join_pmod_written == 2 && !join_pmod_missing);
    }
    join_admit_pmod(&t, &mine);
    assert(join_pmod_equal == 2 && !join_pmod_written);
    /* a record whose object is another class on the joiner: missing, nothing written */
    {
        uintptr_t other = 1;
        memcpy(tpmod_obj[2], &other, 8);
        memset(tpmod_obj[2] + JOIN_PMOD_NEXT, 0, 8);
        join_admit_pmod(&t, &mine);
        double d;
        memcpy(&d, tpmod_obj[2] + JOIN_PMOD_NEXT, 8);
        assert(d == 0.0 && join_pmod_missing == 1 && join_pmod_equal == 1);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " pmod=1:0:1:1 "));
    }
    free(t.pmod);
    join_pmod_on = 0;
    join_pmod_vt = 0;
    join_world_find = find;
    join_world_map = map;
    puts("hot join PMOD: the processing modules' due and state times captured, written, equal, another class left PASS");
}
/* SREF (session/join/join_sref.h): the saver's notes in the order the writers are called, and the joiner's
 * values taking them. */
static void *tsref_native(void *a, void *b, void *c) {
    (void)b;
    (void)c;
    return a;
}
static void test_join_sref(void) {
    float rot[3][12], pos[3][4];
    memset(rot, 0, sizeof(rot));
    memset(pos, 0, sizeof(pos));
    for (unsigned n = 0; n < 3u; n++) {
        rot[n][0] = rot[n][5] = rot[n][10] = 1.0f;
        rot[n][2] = 0.125f * (float)(n + 1u);
        rot[n][8] = -0.125f * (float)(n + 1u);
        pos[n][0] = 1000.0f * (float)(n + 1u);
        pos[n][1] = 0.00003f;
        pos[n][2] = -250.5f;
    }
    /* the saver: nothing off its thread or without a buffer; then rotation, position, position, rotation,
     * rotation, position */
    join_sref_rec *held = join_sref_buf;
    static join_sref_rec buf[8];
    join_sref_buf = NULL;
    join_sref_thread = GetCurrentThreadId();
    InterlockedExchange(&join_sref_n, 0);
    InterlockedExchange(&join_sref_over, 0);
    join_sref_note(JOIN_SREF_ROT, rot[0]);
    assert(!join_sref_n);
    join_sref_buf = buf;
    join_sref_thread = GetCurrentThreadId() + 1u;
    join_sref_note(JOIN_SREF_ROT, rot[0]);
    assert(!join_sref_n);
    join_sref_thread = GetCurrentThreadId();
    join_sref_note(JOIN_SREF_ROT, rot[0]);
    join_sref_note(JOIN_SREF_POS, pos[0]);
    join_sref_note(JOIN_SREF_POS, pos[1]);
    join_sref_note(JOIN_SREF_ROT, rot[1]);
    join_sref_note(JOIN_SREF_ROT, rot[2]);
    join_sref_note(JOIN_SREF_POS, pos[2]);
    assert(join_sref_n == 6 && !join_sref_over && buf[0].kind == JOIN_SREF_ROT &&
           !memcmp(buf[0].value, rot[0], 48) && buf[1].kind == JOIN_SREF_POS &&
           !memcmp(buf[1].value, pos[0], 16) && !buf[1].value[16] && !buf[1].pad &&
           buf[5].kind == JOIN_SREF_POS && !memcmp(buf[5].value, pos[2], 16));
    join_sref_thread = 0;
    /* the capture takes them once, and only after a join save that ran with the writers taken and did not
     * overflow */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = JOIN_PACKAGE_VERSION;
    join_sref_saved = 0;
    join_capture_sref(&t);
    assert(!t.nsref && !t.sref);
    join_sref_saved = 1;
    InterlockedExchange(&join_sref_over, 1);
    join_capture_sref(&t);
    assert(!t.nsref && !join_sref_saved);
    join_sref_saved = 1;
    InterlockedExchange(&join_sref_over, 0);
    join_capture_sref(&t);
    assert(t.nsref == 6 && !memcmp(t.sref, buf, 6 * sizeof(*buf)) && !join_sref_saved);
    /* the joiner: what the text gave (a rotation a few bits off, a position with its small coordinate gone)
     * takes the note's bits */
    float mine_rot[3][12], mine_pos[3][4];
    memcpy(mine_rot, rot, sizeof(rot));
    memcpy(mine_pos, pos, sizeof(pos));
    for (unsigned n = 0; n < 3u; n++) {
        mine_rot[n][2] += 3e-7f;
        mine_rot[n][8] -= 3e-7f;
        mine_pos[n][1] = 0.0f;
    }
    join_sref_on = 0;
    join_sref_load_begin(&t);
    assert(!join_sref_reading && !join_sref_rx); /* off */
    join_sref_rx = t.sref;
    join_sref_rx_n = t.nsref;
    join_sref_rx_at[0] = join_sref_rx_at[1] = 0;
    memset(join_sref_read, 0, sizeof(join_sref_read));
    memset(join_sref_set, 0, sizeof(join_sref_set));
    join_sref_apart = join_sref_short = join_sref_skipped = 0;
    assert(memcmp(mine_rot[0], rot[0], 48) && memcmp(mine_pos[0], pos[0], 16));
    join_sref_take(JOIN_SREF_POS, mine_pos[0]);
    join_sref_take(JOIN_SREF_ROT, mine_rot[0]); /* each kind in its own order */
    assert(!memcmp(mine_rot[0], rot[0], 48) && !memcmp(mine_pos[0], pos[0], 16) && join_sref_set[0] == 1 &&
           join_sref_set[1] == 1);
    /* a rotation the load left out (the second): the third's value finds its note one ahead */
    join_sref_take(JOIN_SREF_ROT, mine_rot[2]);
    assert(!memcmp(mine_rot[2], rot[2], 48) && join_sref_skipped == 1 && join_sref_set[0] == 2);
    /* a value no note fits stays, and the place too; a value past the last note stays */
    {
        float odd[4] = {5.0f, 6.0f, 7.0f, 0.0f}, kept[4];
        memcpy(kept, odd, sizeof(odd));
        join_sref_take(JOIN_SREF_POS, odd);
        assert(!memcmp(odd, kept, sizeof(odd)) && join_sref_apart == 1 && join_sref_rx_at[1] == 2);
    }
    join_sref_take(JOIN_SREF_POS, mine_pos[1]);
    join_sref_take(JOIN_SREF_POS, mine_pos[2]);
    assert(!memcmp(mine_pos[1], pos[1], 16) && !memcmp(mine_pos[2], pos[2], 16) && join_sref_set[1] == 3);
    {
        float kept[12];
        memcpy(kept, mine_rot[1], 48);
        join_sref_take(JOIN_SREF_ROT, mine_rot[1]);
        assert(!memcmp(kept, mine_rot[1], 48) && join_sref_short == 1);
    }
    /* an equal value counts as read, not as changed; a NaN fits nothing */
    join_sref_rx_at[0] = 0;
    join_sref_take(JOIN_SREF_ROT, mine_rot[0]);
    assert(join_sref_set[0] == 2 && join_sref_read[0] == 4 && join_sref_read[1] == 4);
    {
        float nan_rot[12];
        memcpy(nan_rot, rot[1], 48);
        nan_rot[0] = NAN;
        assert(!join_sref_fits(JOIN_SREF_ROT, (unsigned char *)nan_rot, (unsigned char *)rot[1]));
    }
    /* the status names the counters */
    {
        char status[8192];
        join_sref_on = 1;
        join_rx.t.nsref = 6;
        assert(join_status(status, sizeof(status)) && strstr(status, " sref=1:6:4/2:4/3:1:1:1 "));
        join_rx.t.nsref = 0;
    }
    /* the hook tells its four calls by the return address; the test's natives stand in */
    for (unsigned i = 0; i < 4u; i++) {
        join_sref_test[i] = tsref_native;
    }
    assert(join_sref_call(0, rot[0], NULL, NULL) == (void *)rot[0]);
    for (unsigned i = 0; i < 4u; i++) {
        join_sref_test[i] = NULL;
    }
    /* the package refuses a record of another kind, a set pad and a position with a rest */
    join_sref_on = 0;
    join_sref_rx = NULL;
    join_sref_rx_n = 0;
    join_sref_buf = held;
    free(t.sref);
    puts("hot join SREF: notes in the writers' order, taken by the readers' values, one left out, none fitting PASS");
}
#if !defined(X4MP_RUST_JOIN_WORLD) && !defined(X4MP_RUST_REGION_CAMERA)
/* The region cells' holds: the zones they keep, some twice, one whose macro is not a temporary zone's. */
static unsigned tzref_cells, tzref_given;
static uint64_t tzref_back[4];
static unsigned char tzref_data[2][JOIN_ZREF_TEMPORARY + 1u];
static _Alignas(16) unsigned char tzref_macro[2][0x20], tzref_celled[4][0x70];
static void tzref_kept(void (*visit)(unsigned char *, void *), void *ctx) {
    for (unsigned i = 0; i < tzref_cells; i++) {
        visit(tzref_celled[i], ctx);
    }
}
static void tzref_cell(unsigned i, uint64_t runtime, int temporary) {
    uintptr_t data = (uintptr_t)tzref_data[temporary], macro = (uintptr_t)tzref_macro[temporary];
    tzref_data[1][JOIN_ZREF_TEMPORARY] = 1;
    memcpy(tzref_macro[temporary] + JOIN_ZREF_DATA, &data, 8);
    memcpy(tzref_celled[i] + 8, &runtime, 8);
    memcpy(tzref_celled[i] + JOIN_ZREF_MACRO, &macro, 8);
}
static void tzref_give(uint64_t runtime) {
    unsigned char *n = join_zref_find(runtime);
    int32_t count;
    double time;
    assert(n && tzref_given < 4u);
    tzref_get(n, &count, &time);
    tzref_set(n, runtime, count - 1, 400.0);
    tzref_back[tzref_given++] = runtime;
}
/* A zone two cells and three others hold is recorded with three, one that a cell alone holds with minus one; at the
 * joiner that one gets a loan, given back when the first region run has ended. */
static void test_join_zref_cells(join_tables *mine) {
    void (*kept)(void (*)(unsigned char *, void *), void *) = join_zref_kept;
    void (*give)(uint64_t) = join_zref_give;
    int32_t count;
    double time;
    join_zref_kept = tzref_kept;
    join_zref_give = tzref_give;
    tzref_build();
    tzref_set(tzref_node[0], 0x30ull, 5, 10.5);
    tzref_set(tzref_node[1], 0x40ull, 1, 20.25);
    tzref_cell(0, 0x40ull, 1);
    tzref_cell(1, 0x30ull, 1);
    tzref_cell(2, 0x50ull, 0); /* not a temporary zone: X4 counts nothing for it */
    tzref_cell(3, 0x30ull, 1);
    tzref_cells = 4;
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_capture_zref(&t);
    assert(t.nzref == 3 && t.zref[0].count == 3 && t.zref[1].count == -1 && t.zref[2].count == 7 &&
           join_zref_left == 3);
    /* the joiner: no cell yet, its own load holds the first zone once and the second not at all */
    t.version = JOIN_PACKAGE_VERSION;
    tzref_cells = 0;
    tzref_build();
    tzref_set(tzref_node[0], 0x30ull, 1, 300.0);
    tzref_set(tzref_node[1], 0x40ull, 0, 300.0);
    join_admit_zref(&t, mine);
    assert(!join_zref_own && join_zref_loans == 1 && !join_zref_back && rc_fs_ran == join_zref_ran);
    tzref_get(tzref_node[0], &count, &time);
    assert(count == 3 && time == 10.5);
    tzref_get(tzref_node[1], &count, &time);
    assert(count == 1 && time == 20.25); /* its kill check keeps it, as the session's */
    tzref_set(tzref_node[0], 0x30ull, 5, 10.5); /* the first run: the cells take theirs ... */
    tzref_set(tzref_node[1], 0x40ull, 2, 20.25);
    tzref_cells = 4;
    rc_fs_ran();
    tzref_get(tzref_node[0], &count, &time);
    assert(count == 5); /* ... as the session's */
    tzref_get(tzref_node[1], &count, &time);
    assert(count == 1 && tzref_given == 1 && tzref_back[0] == 0x40ull && join_zref_back == 1 && !join_zref_apart &&
           !rc_fs_ran);
    /* a joiner whose cells are filled already: theirs stay, nothing is lent */
    join_admit_zref(&t, mine);
    assert(join_zref_own == 3 && !join_zref_loans && !rc_fs_ran && !join_zref_higher);
    tzref_get(tzref_node[0], &count, &time);
    assert(count == 5 && time == 10.5);
    tzref_get(tzref_node[1], &count, &time);
    assert(count == 1 && time == 20.25);
    free(t.zref);
    tzref_cells = 0;
    join_zref_kept = kept;
    join_zref_give = give;
}
#endif
static void test_join_zref(void) {
    void (*lock)(int) = join_zref_lock;
    void (*add)(unsigned char *) = join_zref_add;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_zref_lock = tzref_lock;
    join_zref_add = tzref_add;
    join_key = tzref_key;
    join_world_find = tzref_find;
    join_world_map = tzref_zone;
    join_zref_head_test = tzref_head;
#if !defined(X4MP_RUST_JOIN_WORLD) && !defined(X4MP_RUST_REGION_CAMERA)
    void (*kept)(void (*)(unsigned char *, void *), void *) = join_zref_kept;
    join_zref_kept = tzref_kept;
#endif
    tzref_adds = tzref_locks = tzref_depth = 0;
    /* an empty table (X4 before the first reference: no root, no leftmost) walks to nothing */
    memset(tzref_head, 0, sizeof(tzref_head));
    assert(join_zref_walk(NULL, NULL) == 0 && !join_zref_find(0x30ull));
    tzref_build();
    uint64_t seen[8] = {0};
    assert(join_zref_walk(tzref_visit, seen) == 3 && seen[0] == 3 && seen[1] == 0x30ull &&
           seen[2] == 0x40ull && seen[3] == 0x50ull);
    {
        uint64_t two = 2;
        memcpy(tzref_head + JOIN_ZREF_SIZE, &two, 8);
        assert(join_zref_walk(NULL, NULL) == -1);
        two = 3;
        memcpy(tzref_head + JOIN_ZREF_SIZE, &two, 8);
    }
    assert(join_zref_find(0x30ull) == tzref_node[0] && join_zref_find(0x40ull) == tzref_node[1] &&
           join_zref_find(0x50ull) == tzref_node[2] && !join_zref_find(0x35ull) && !join_zref_find(0x60ull) &&
           !join_zref_find(0x10ull) && !join_zref_find(0));
    /* the capture: by the zones' portable keys, inside the lock; a zone without a key is left out */
    tzref_set(tzref_node[2], 0x99ull, 7,
              0.0); /* the rightmost: a zone no client names (keys stay in order for the walk) */
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_capture_zref(&t);
    assert(t.nzref == 2 && t.zref[0].zone == (0x30ull | 0x100000ull) && t.zref[0].count == 2 &&
           t.zref[0].time == 10.5 && !t.zref[0].pad && t.zref[1].zone == (0x40ull | 0x100000ull) &&
           t.zref[1].count == 0 && t.zref[1].time == 20.25 && tzref_locks == 2 && !tzref_depth);
    free(t.zref);
    /* the admission. The session: zone 0x30 with a higher count and another time, 0x40 with its time and no
     * count where the joiner holds three, 0x70 the joiner has no entry for, and a zone the joiner does not
     * have; the joiner's entry of 0x50 is in no record */
    tzref_build();
    tzref_set(tzref_node[1], 0x40ull, 3, 20.25);
    static join_zref_rec recs[4];
    memset(recs, 0, sizeof(recs));
    recs[0].zone = 0x100030ull;
    recs[0].count = 5;
    recs[0].time = 99.5;
    recs[1].zone = 0x100040ull;
    recs[1].count = 0;
    recs[1].time = 20.25;
    recs[2].zone = 0x100070ull;
    recs[2].count = 4;
    recs[2].time = 12.0;
    recs[3].zone = 0x100080ull;
    recs[3].count = 1;
    recs[3].time = 1.0;
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.version = JOIN_PACKAGE_VERSION;
    s.zref = recs;
    s.nzref = 4;
    join_id_rec mine_ids[5] = {{0x30ull, 0x100030ull, 0, 0},
                               {0x40ull, 0x100040ull, 0, 0},
                               {0x50ull, 0x100050ull, 0, 0},
                               {0x70ull, 0x100070ull, 0, 0},
                               {0x80ull, 0x100080ull, 0, 0}};
    mine.ids = mine_ids;
    mine.nids = 5; /* sorted by portable; 0x80 has a key and no object */
    int32_t count;
    double time;
    join_zref_on = 0;
    join_admit_zref(&s, &mine);
    assert(!join_zref_written && !join_zref_equal && !join_zref_made && !join_zref_missing &&
           !join_zref_extra && !join_zref_higher && !tzref_adds);
    tzref_get(tzref_node[0], &count, &time);
    assert(count == 2 && time == 10.5); /* off: nothing touched */
    join_zref_on = 1;
    {
        join_tables none;
        memset(&none, 0, sizeof(none));
        none.version = JOIN_PACKAGE_VERSION;
        join_admit_zref(&none, &mine);
    } /* a package without the table */
    tzref_get(tzref_node[2], &count, &time);
    assert(count == 7 && time == 0.0 && !join_zref_extra);
    join_admit_zref(&s, &mine);
    assert(join_zref_written == 2 && join_zref_equal == 1 && join_zref_made == 1 && join_zref_missing == 1 &&
           join_zref_extra == 1 && join_zref_higher == 1 && tzref_adds == 1 && !tzref_depth);
    tzref_get(tzref_node[0], &count, &time);
    assert(count == 5 && time == 99.5);
    tzref_get(tzref_node[1], &count, &time);
    assert(count == 3 && time == 20.25); /* its own higher count kept */
    tzref_get(tzref_node[3], &count, &time);
    assert(count == 4 && time == 12.0); /* made by the game's call, then set */
    tzref_get(tzref_node[2], &count, &time);
    assert(count == 7 && time == 0.0); /* in no record: the joiner's own */
    join_admit_zref(&s, &mine); /* again: nothing left to do */
    assert(!join_zref_written && join_zref_equal == 3 && !join_zref_made && join_zref_missing == 1 &&
           join_zref_extra == 1 && join_zref_higher == 1 && tzref_adds == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " zref=1:0:3:0:1:1:1 zref_cap="));
    }
#if !defined(X4MP_RUST_JOIN_WORLD) && !defined(X4MP_RUST_REGION_CAMERA)
    test_join_zref_cells(&mine);
    join_zref_kept = kept;
#endif
    join_zref_on = 0;
    join_zref_head_test = NULL;
    join_zref_lock = lock;
    join_zref_add = add;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    printf("join ZREF: the zone reference table in order and by ID, the capture by portable keys inside the lock, the admission's writes, kept higher counts, made, missing and extra entries PASS\n");
}
/* OMGS admission write (session/join/join_world.h join_omgs_write): the raw runs land, the masked words and
 * the vector triples are not written raw; an empty session vector empties the joiner's own (its begin and
 * capacity kept), a non-empty one leaves it. */
static void test_join_omgs_write(void) {
    join_omgs_masks();
    assert(join_omgs_nmask >= 35u && join_omgs_vec[0] == 0x50u + 0x190u + 0x168u &&
           join_omgs_vec[5] == 0x50u + 2u * 0x4f0u + 0x340u + 0x168u);
    static unsigned char o[JOIN_OMGS_SIZE];
    static join_omgs_rec r;
    for (unsigned i = 0; i < JOIN_OMGS_SIZE; i++) {
        o[i] = 0xee;
    }
    memset(&r, 0, sizeof(r));
    r.portable = 0x2001;
    for (unsigned i = 0; i < JOIN_OMGS_BYTES; i++) {
        r.data[i] = (unsigned char)(i * 7u + 1u);
    }
    uint64_t own[2][3];
    for (unsigned v = 0; v < JOIN_OMGS_VECTORS; v++) {
        const unsigned at = join_omgs_vec[v];
        uint64_t s[3] = {0x1e8cfcf7f70ull, 0x1e8cfcf7f70ull, 0x1e8cfcf7f78ull}; /* the saver's: empty */
        if (v == 1u) {
            s[1] = s[0] + 16u;
            s[2] = s[0] + 32u;
        } /* the saver's: 2 doubles */
        memcpy(r.data + (at - JOIN_OMGS_FROM), s, 24);
        uint64_t j[3] = {0x2277bb48000ull + v * 64u, 0x2277bb48000ull + v * 64u + 24u,
                         0x2277bb48000ull + v * 64u + 40u}; /* the joiner's: 3 doubles */
        memcpy(o + at, j, 24);
        if (v < 2u) {
            memcpy(own[v], j, 24);
        }
    }
    join_omgs_vec_cleared = join_omgs_vec_equal = join_omgs_vec_kept = join_omgs_vec_differs = 0;
    assert(join_omgs_write(o, &r) == 1);
    uint64_t got[3];
    memcpy(got, o + join_omgs_vec[0], 24);
    assert(got[0] == own[0][0] && got[1] == own[0][0] &&
           got[2] == own[0][2]); /* emptied in place: the joiner's storage */
    memcpy(got, o + join_omgs_vec[1], 24);
    assert(!memcmp(got, own[1], 24)); /* a non-empty session vector: left alone */
    assert(join_omgs_vec_cleared == 5u && join_omgs_vec_differs == 1u && !join_omgs_vec_kept &&
           !join_omgs_vec_equal);
    for (unsigned k = 0; k < join_omgs_nmask; k++) {
        for (unsigned b = 0; b < join_omgs_mask[k].len; b++) {
            assert(o[join_omgs_mask[k].at + b] == 0xee);
        }
    }
    for (unsigned i = 0; i < JOIN_OMGS_FROM; i++) {
        assert(o[i] == 0xee); /* the vtable and the marker bytes: never */
    }
    assert(o[0x50] == r.data[0x40] && o[0x2b0 + 0x50] == r.data[0x2b0 + 0x40] &&
           o[JOIN_OMGS_SIZE - 1u] == r.data[JOIN_OMGS_BYTES - 1u]);
    assert(join_omgs_write(o, &r) == 0 && join_omgs_vec_equal == 5u); /* again: nothing left to write */
    printf("hot join OMGS: raw runs, masks, the vector triples emptied in place or left PASS\n");
}
/* CONN (session/join/join_world.h): an NPC (runtime 0x81) with two connection buckets (kind 1 empty, kind 2
 * its roomposition 0x163e5c) and a ship (0x91) with one (its con_control 0x163e5d), connected to each other
 * on the session. The capture keeps both directions by (owner key, ID); the joiner's pair is unconnected and
 * the admission connects it (written 2, left 0), then finds it equal; another partner is a conflict and
 * stays; an unknown ID is missing. */
static _Alignas(16) unsigned char tconn_obj[2][0x100], tconn_cont[2][0x20], tconn_bucket[2][2][0x18],
        tconn_head[2][2][0x40], tconn_node[3][0x40];
static uint64_t tconn_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime ? runtime | 0x100000ull : 0;
}
/* Two ships (runtime 0x71, 0x72), a part of the second (0x73) and a turret on each (0x74, 0x75; the second on
 * the part). tj_fold_gone is not there. */
static _Alignas(16) unsigned char tj_fold_obj[5][0x100];
static uint64_t tj_fold_gone;
static void *tj_fold_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x71ull && runtime <= 0x75ull && runtime != tj_fold_gone ? tj_fold_obj[runtime - 0x71ull]
                                                                               : NULL;
}
/* The same, but 0x91 to 0x93 have no portable ID (a shot). */
static uint64_t tj_shot_key(uint64_t runtime, unsigned *klass) {
    return runtime >= 0x91ull && runtime <= 0x93ull ? 0 : tconn_key(runtime, klass);
}
static void *tconn_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81ull ? tconn_obj[0] : runtime == 0x91ull ? tconn_obj[1] : NULL;
}
static void tconn_put(unsigned char *at, const void *value) {
    memcpy(at, &value, 8);
}
static void tconn_build(void) {
    memset(tconn_obj, 0, sizeof(tconn_obj));
    memset(tconn_cont, 0, sizeof(tconn_cont));
    memset(tconn_bucket, 0, sizeof(tconn_bucket));
    memset(tconn_head, 0, sizeof(tconn_head));
    memset(tconn_node, 0, sizeof(tconn_node));
    for (unsigned side = 0; side < 2; side++) {
        uintptr_t vt = (uintptr_t)X4P((side ? 0x2b7feb8u : JOIN_CONN_NPC_VTABLE));
        uint64_t runtime = side ? 0x91ull : 0x81ull;
        const unsigned nb = side ? 1u : 2u;
        memcpy(tconn_obj[side], &vt, 8);
        memcpy(tconn_obj[side] + 8, &runtime, 8);
        tconn_put(tconn_obj[side] + JOIN_CONN_CONTAINER, tconn_cont[side]);
        tconn_put(tconn_cont[side], tconn_bucket[side][0]);
        tconn_put(tconn_cont[side] + 8, tconn_bucket[side][nb]);
        uint32_t count = 1;
        memcpy(tconn_cont[side] + 0x18, &count, 4);
        for (unsigned k = 0; k < nb; k++) {
            const int used = k + 1u == nb;
            uint64_t size = used ? 1u : 0u;
            unsigned char *head = tconn_head[side][k], *node = tconn_node[side];
            tconn_put(tconn_bucket[side][k], head);
            memcpy(tconn_bucket[side][k] + 8, &size, 8);
            if (!used) {
                tconn_put(head, head);
                tconn_put(head + 8, head);
                continue;
            }
            tconn_put(head, node);
            tconn_put(head + 8, node);
            tconn_put(node, head);
            tconn_put(node + 8, head);
            uintptr_t cvt = (uintptr_t)X4P(JOIN_CONN_VTABLE);
            uint64_t id = side ? 0x163e5dull : 0x163e5cull;
            memcpy(node + JOIN_CONN_NODE, &cvt, 8);
            memcpy(node + JOIN_CONN_NODE + JOIN_CONN_ID, &id, 8);
            tconn_put(node + JOIN_CONN_NODE + JOIN_CONN_OWNER, tconn_obj[side]);
        }
    }
    tconn_put(tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER,
              tconn_node[1] + JOIN_CONN_NODE); /* connected both ways */
    tconn_put(tconn_node[1] + JOIN_CONN_NODE + JOIN_CONN_PEER, tconn_node[0] + JOIN_CONN_NODE);
}
static int tconn_count(unsigned char *conn, void *p) {
    (void)conn;
    ++*(long *)p;
    return 1;
}
/* BNDS: the five bounding structs and the six floats of a station, in the record's order, and nothing between
 * them. */
static void test_join_bnds_layout(void) {
    static unsigned char station[0xd80];
    for (unsigned i = 0; i < sizeof(station); i++) {
        station[i] = (unsigned char)(i * 7 + 3);
    }
    uint32_t w[JOIN_BNDS_WORDS];
    assert(join_bnds_read(station, w));
    static const unsigned at[5] = {0xc90u, 0xcc0u, 0xcf0u, 0xc60u, 0xd20u};
    for (unsigned k = 0; k < 5u; k++) {
        assert(!memcmp(w + k * 9u, station + at[k], 0x24));
    }
    assert(!memcmp(w + 45, station + 0xd50, 0x18) && JOIN_BNDS_WORDS == 51u);
    printf("join BNDS layout: five structs (+0xc90 +0xcc0 +0xcf0 +0xc60 +0xd20, 0x24 each) and +0xd50 six floats PASS\n");
}
static void test_join_conn(void) {
    tconn_build();
    long n = 0;
    assert(join_conn_walk(tconn_obj[0], tconn_count, &n) == 1 && n == 1 &&
           join_conn_walk(tconn_obj[1], NULL, NULL) == 1);
    assert(join_conn_npc(tconn_obj[0]) && !join_conn_npc(tconn_obj[1]) &&
           join_conn_is(tconn_node[0] + JOIN_CONN_NODE) && !join_conn_is(tconn_obj[0]));
    {
        uint64_t two = 2;
        memcpy(tconn_bucket[0][1] + 8, &two, 8);
        assert(join_conn_walk(tconn_obj[0], NULL, NULL) == -1);
        two = 1;
        memcpy(tconn_bucket[0][1] + 8, &two, 8);
    }
    {
        unsigned char *none = NULL;
        tconn_put(tconn_obj[1] + JOIN_CONN_CONTAINER, none);
        assert(join_conn_walk(tconn_obj[1], NULL, NULL) == 0);
        tconn_put(tconn_obj[1] + JOIN_CONN_CONTAINER, tconn_cont[1]);
    }
    /* the capture (the session): the NPC's connection and its partner's, both directions, sorted */
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_key = tconn_key;
    join_world_find = tconn_find;
    join_world_map = tconn_obj;
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_id_rec ids[2] = {{0x81ull, 0x100081ull, 0, 0}, {0x91ull, 0x100091ull, 0, 0}};
    t.ids = ids;
    t.nids = 2;
    join_capture_conn(&t);
    assert(t.nconn == 2 && t.conn[0].owner == 0x100081ull && t.conn[0].id == 0x163e5cull &&
           t.conn[0].peer_owner == 0x100091ull && t.conn[0].peer_id == 0x163e5dull &&
           t.conn[1].owner == 0x100091ull && t.conn[1].id == 0x163e5dull && t.conn[1].peer_id == 0x163e5cull);
    /* the admission (the joiner): the same pair unconnected */
    join_conn_rec s_rec[3];
    memcpy(s_rec, t.conn, 2 * sizeof(*t.conn));
    free(t.conn);
    memset(&s_rec[2], 0, sizeof(s_rec[2]));
    s_rec[2].owner = 0x100091ull;
    s_rec[2].id = 0x777ull;
    s_rec[2].peer_owner = 0x100081ull;
    s_rec[2].peer_id = 0x163e5cull;
    unsigned char *none = NULL, *got = NULL;
    tconn_put(tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, none);
    tconn_put(tconn_node[1] + JOIN_CONN_NODE + JOIN_CONN_PEER, none);
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.conn = s_rec;
    s.nconn = 3;
    mine.ids = ids;
    mine.nids = 2;
    join_conn_on = 0;
    join_admit_conn(&s, &mine);
    assert(!join_conn_written && !join_conn_equal && !join_conn_missing && !join_conn_left);
    memcpy(&got, tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, 8);
    assert(!got);
    join_conn_on = 1;
    join_admit_conn(&s, &mine);
    assert(join_conn_written == 2 && !join_conn_equal && join_conn_missing == 1 && !join_conn_conflict &&
           !join_conn_left);
    memcpy(&got, tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, 8);
    assert(got == tconn_node[1] + JOIN_CONN_NODE);
    memcpy(&got, tconn_node[1] + JOIN_CONN_NODE + JOIN_CONN_PEER, 8);
    assert(got == tconn_node[0] + JOIN_CONN_NODE);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " conn=1:2:0:1:0:0 "));
    }
    join_admit_conn(&s, &mine);
    assert(!join_conn_written && join_conn_equal == 2 && join_conn_missing == 1); /* again: nothing left */
    /* another partner on the joiner: a conflict, left as it is */
    tconn_put(tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, tconn_node[2]);
    join_admit_conn(&s, &mine);
    assert(join_conn_conflict == 1 && join_conn_equal == 1 && !join_conn_written);
    memcpy(&got, tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, 8);
    assert(got == tconn_node[2]);
    /* an NPC connection the records do not reach stays null: left */
    tconn_put(tconn_node[0] + JOIN_CONN_NODE + JOIN_CONN_PEER, none);
    s.nconn = 0;
    join_admit_conn(&s, &mine);
    assert(join_conn_left == 1 && !join_conn_written);
    join_conn_on = 0;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    printf("join CONN: the connection buckets (lists, sizes checked), the capture of both directions by owner key and ID, the admission's partner writes, equal, conflict, missing and left PASS\n");
}
/* WARP: a source's pending events in its own tree (one non-warp, one warp), the schedule naming it; the
 * capture takes the warp's destination by the source's key and place, the admission writes the session's into
 * the joiner's event at the same place. */
static _Alignas(16) unsigned char twarp_obj[2][0x40], twarp_q[2][0x40],
        twarp_node[2][2][0x40], twarp_ev[2][2][0x40], twarp_xf[2][0x40], twarp_sched[0x40], twarp_snode[0x40];
static void *twarp_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81ull ? twarp_obj[0] : runtime == 0x91ull ? twarp_obj[1] : NULL;
}
static void twarp_put(unsigned char *at, const void *value) {
    memcpy(at, &value, 8);
}
static void twarp_build(unsigned side, unsigned char fill) {
    unsigned char *o = twarp_obj[side], *q = twarp_q[side];
    memset(o, 0, 0x40);
    memset(q, 0, 0x40);
    uint64_t runtime = side ? 0x91ull : 0x81ull, two = 2;
    memcpy(o + 8, &runtime, 8);
    twarp_put(o + 0x20, q);
    twarp_put(q + 0x20, twarp_node[side][0]);
    memcpy(q + 0x28, &two, 8);
    for (unsigned k = 0; k < 2; k++) {
        unsigned char *n = twarp_node[side][k], *ev = twarp_ev[side][k];
        memset(n, 0, 0x40);
        memset(ev, 0, 0x40);
        double time = 101.1 + (double)k;
        memcpy(n + 0x20, &time, 8);
        twarp_put(n + 0x28, ev);
        twarp_put(ev, X4P((k ? JOIN_WARP_VTABLE : 0x2baf650u)));
    }
    twarp_put(twarp_node[side][0] + 0x10, twarp_node[side][1]);
    twarp_put(twarp_node[side][1], twarp_node[side][0]); /* node 1: node 0's right child */
    for (unsigned b = 0; b < 0x40; b++) {
        twarp_xf[side][b] = (unsigned char)(fill + b);
    }
    twarp_put(twarp_ev[side][1] + JOIN_WARP_XFORM, twarp_xf[side]);
}
/* ATTN set: the native change only where a write at or over level 6 leaves the states apart, SetAttention's
 * PostEvent sites swapped for the calls (slot 80's join_boot_events destroys what they post); every due event
 * the calls queued (absent from the snapshot before them) swapped for a stand-in and destroyed unless the
 * session's EVQT names that source and class due at T. */
static unsigned char tattn_state[2], tattn_need[2];
static unsigned tattn_calls, tattn_level, tattn_destroyed, tattn_swaps, tattn_swap_ok;
static _Alignas(16) unsigned char tattn_obj[2][0x200], tattn_q[0x40], tattn_node[3][0x40], tattn_ev[3][0x40],
        tattn_sched[0x40], tattn_snode[0x40];
static unsigned char tattn_flag(unsigned char *object, uint32_t level, int need) {
    (void)level;
    const unsigned k = object == tattn_obj[1];
    return need ? tattn_need[k] : tattn_state[k];
}
static unsigned tattn_load_seen;
static uint32_t tattn_compute_level, tattn_drift, tattn_was;
static void tattn_set(unsigned char *object, uint32_t level) {
    ++tattn_calls;
    tattn_level = level;
    tattn_load_seen = (unsigned)join_ids_admit_load;
    memcpy(&tattn_was, object + JOIN_ATTENTION, 4);
    if (join_ids_admit_load) {
        join_ids_list.allocs += 2; /* the animation units, on the load list */
    }
    if (tattn_drift) {
        memcpy(object + JOIN_ATTENTION, &tattn_drift, 4); /* a call that left another level */
    }
}
static uint32_t tattn_compute(unsigned char *object) {
    (void)object;
    return tattn_compute_level;
}
static void tattn_destroy(unsigned char *ev) {
    (void)ev;
    ++tattn_destroyed;
}
static int tattn_swap(int on) {
    ++tattn_swaps;
    return on ? (int)tattn_swap_ok : 1;
}
/* A zone, a ship in it, a mount on the ship and a part on the mount. The records come by portable ID, so the
 * part's stands first. */
enum { TNEAR_PART, TNEAR_ZONE, TNEAR_SHIP, TNEAR_MOUNT, TNEAR_OBJECTS };
static _Alignas(16) unsigned char tnear_obj[TNEAR_OBJECTS][0x200];
static unsigned tnear_calls, tnear_order[8], tnear_take;
static void *tnear_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x81ull && runtime < 0x81ull + TNEAR_OBJECTS ? tnear_obj[runtime - 0x81ull] : NULL;
}
static uint32_t tnear_level(unsigned i) {
    uint32_t level;
    memcpy(&level, tnear_obj[i] + JOIN_ATTENTION, 4);
    return level;
}
static void tnear_set(unsigned char *object, uint32_t level) { /* as X4: its own level, then its parts */
    unsigned i = 0;
    while (object != tnear_obj[i]) {
        ++i;
    }
    assert(tnear_calls < 8 && join_ids_admit_load);
    tnear_order[tnear_calls++] = i;
    memcpy(object + JOIN_ATTENTION, &level, 4);
    if (tnear_take && i == TNEAR_SHIP) {
        memcpy(tnear_obj[TNEAR_MOUNT] + JOIN_ATTENTION, &level, 4);
        memcpy(tnear_obj[TNEAR_PART] + JOIN_ATTENTION, &level, 4);
    }
}
static void tnear_admit(uint32_t was, uint32_t level, int take) {
    static const unsigned up[TNEAR_OBJECTS] = {TNEAR_MOUNT, TNEAR_OBJECTS, TNEAR_ZONE, TNEAR_SHIP};
    join_attn_rec attn[TNEAR_OBJECTS];
    join_id_rec ids[TNEAR_OBJECTS];
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(attn, 0, sizeof(attn));
    memset(tnear_obj, 0, sizeof(tnear_obj));
    for (unsigned i = 0; i < TNEAR_OBJECTS; i++) {
        const uint64_t runtime = 0x81ull + i;
        const uint32_t loaded = i == TNEAR_ZONE ? 5u : was;
        unsigned char *parent = up[i] < TNEAR_OBJECTS ? tnear_obj[up[i]] : NULL;
        void *vt = X4P(0x4500);
        memcpy(tnear_obj[i], &vt, 8);
        memcpy(tnear_obj[i] + 8, &runtime, 8);
        memcpy(tnear_obj[i] + JOIN_PARENT, &parent, 8);
        memcpy(tnear_obj[i] + JOIN_ATTENTION, &loaded, 4);
        ids[i] = (join_id_rec){runtime, runtime | 0x100000ull, 0, 0};
        attn[i].portable = runtime | 0x100000ull;
        attn[i].level = i == TNEAR_ZONE ? 5u : level;
    }
    s.attn = attn;
    mine.ids = ids;
    s.nattn = mine.nids = TNEAR_OBJECTS;
    memset(&join_rx, 0, sizeof(join_rx));
    tnear_calls = 0;
    tnear_take = (unsigned)take;
    assert(join_admit_attn(&s, &mine) && join_rx.attn_applied == TNEAR_OBJECTS && !join_attn_post_on);
    assert(tnear_level(TNEAR_ZONE) == 5);
    for (unsigned i = 0; i < TNEAR_OBJECTS; i++) {
        assert(i == TNEAR_ZONE || tnear_level(i) == level);
    }
}
static void test_join_attn_parents(void) {
    unsigned char (*flag)(unsigned char *, uint32_t, int) = join_attn_flag;
    void (*set)(unsigned char *, uint32_t) = join_set_attention;
    void (*pass)(void) = join_bootev_fn;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    int (*swap)(int) = join_attn_post_swap;
    unsigned char *head = join_evq_head_test;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const unsigned classes = world_class_count;
    join_attn_flag = tattn_flag;
    join_set_attention = tnear_set;
    join_bootev_fn = tj_bootev;
    join_key = tconn_key;
    join_attn_post_swap = tattn_swap;
    memset(tattn_sched, 0, sizeof(tattn_sched));
    join_evq_head_test = tattn_sched;
    join_world_find = tnear_find;
    join_world_map = tnear_obj;
    world_classes[world_class_count++] = (world_class_cache){(uintptr_t)(X4P(0x4500)), 1};
    tattn_state[0] = tattn_need[0] = 1; /* the states agree */
    tattn_swap_ok = 1;
    join_attn_set_on = 1;
    /* off: the levels are written, nothing is called */
    tnear_admit(9, 8, 0);
    assert(!tnear_calls && join_rx.attn_level_fixed == 3);
    /* down from 9: the ship before its mount, the mount before the part */
    join_attn_leave_on = 1;
    tnear_admit(9, 8, 0);
    assert(tnear_calls == 3 && tnear_order[0] == TNEAR_SHIP && tnear_order[1] == TNEAR_MOUNT &&
           tnear_order[2] == TNEAR_PART);
    assert(join_attn_leave_calls == 3 && !join_attn_leave_drift && join_rx.attn_level_fixed == 3 &&
           join_attn_high == 3 &&
           join_attn_high_ids[0].portable == ((0x81ull + TNEAR_SHIP) | 0x100000ull));
    /* the ship's handler takes both along: one call, and their records find the level done */
    tnear_admit(9, 8, 1);
    assert(tnear_calls == 1 && tnear_order[0] == TNEAR_SHIP && join_attn_leave_calls == 1 &&
           join_rx.attn_level_fixed == 1 && join_attn_high == 1);
    /* up to 9 the same, with its own switch */
    tnear_admit(8, 9, 0);
    assert(!tnear_calls);
    join_attn_arrive_on = 1;
    tnear_admit(8, 9, 0);
    assert(tnear_calls == 3 && tnear_order[0] == TNEAR_SHIP && tnear_order[2] == TNEAR_PART &&
           join_attn_arrive_calls == 3 && !join_attn_leave_calls);
    /* a change below 9 keeps the records' order and calls nothing here */
    tnear_admit(3, 4, 0);
    assert(!tnear_calls && join_rx.attn_level_fixed == 3);
    join_attn_set_on = join_attn_leave_on = join_attn_arrive_on = 0;
    join_attn_arrive_calls = join_attn_arrive_loaded = join_attn_arrive_drift = 0;
    join_attn_high = 0;
    join_attn_high_n = 0;
    memset(&join_rx, 0, sizeof(join_rx));
    world_class_count = classes;
    join_attn_flag = flag;
    join_set_attention = set;
    join_bootev_fn = pass;
    join_key = key;
    join_attn_post_swap = swap;
    join_evq_head_test = head;
    join_world_find = find;
    join_world_map = map;
}
static void test_join_attn_set(void) {
    unsigned char (*flag)(unsigned char *, uint32_t, int) = join_attn_flag;
    void (*set)(unsigned char *, uint32_t) = join_set_attention;
    void (*destroy)(unsigned char *) = join_event_destroy;
    void (*pass)(void) = join_bootev_fn;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    int (*swap)(int) = join_attn_post_swap;
    unsigned char *head = join_evq_head_test;
    join_attn_flag = tattn_flag;
    join_set_attention = tattn_set;
    join_event_destroy = tattn_destroy;
    join_bootev_fn = tj_bootev;
    join_key = tconn_key;
    join_attn_post_swap = tattn_swap;
    tattn_state[0] = 0;
    tattn_need[0] = 1;
    tattn_state[1] = tattn_need[1] = 1;
    tattn_calls = tattn_swaps = 0;
    join_attn_set_calls = join_attn_set_refused = 0;
    join_attn_set_on = 0;
    assert(!join_attn_reconcile(tattn_obj[0], 6, 7, 0) && !tattn_calls); /* off */
    join_attn_set_on = 1;
    assert(!join_attn_reconcile(tattn_obj[0], 2, 3, 0) &&
           !join_attn_reconcile(tattn_obj[0], 2, 5, 0)); /* below 6: the direct write stays */
    assert(!join_attn_reconcile(tattn_obj[0], 7, 1, 0)); /* 1: SetAttention computes its own */
    assert(!join_attn_reconcile(tattn_obj[1], 6, 7, 0) && !tattn_swaps); /* the states agree */
    tattn_swap_ok = 0;
    assert(!join_attn_reconcile(tattn_obj[0], 6, 7, 0) && !tattn_calls && join_attn_set_refused == 1 &&
           !join_attn_post_on);
    join_attn_set_loaded = 0;
    const uint64_t tattn_allocs0 = join_ids_list.allocs;
    tattn_swap_ok = 1;
    assert(join_attn_reconcile(tattn_obj[0], 6, 7, 0) && tattn_calls == 1 && tattn_level == 7 &&
           join_attn_set_calls == 1 && join_attn_post_on);
    assert(tattn_load_seen == 1 && !join_ids_admit_load &&
           join_attn_set_loaded == 2); /* hjs1: its units on the load list */
    assert(join_attn_reconcile(tattn_obj[0], 6, 7, 0) && tattn_calls == 2 && tattn_swaps == 2 &&
           join_attn_set_loaded == 4); /* swapped once for the pass */
    join_ids_list.allocs = tattn_allocs0; /* the stub's counts, for the tests after */
    /* a post through the swapped sites: destroyed, counted; the boot passes untouched */
    {
        uint64_t calls = (uint64_t)join_bootev_calls;
        tattn_destroyed = 0;
        InterlockedExchange64(&join_attn_set_posted, 0);
        join_boot_events(tattn_obj[0], tattn_ev[0]);
        assert(tattn_destroyed == 1 && join_attn_set_posted == 1 && (uint64_t)join_bootev_calls == calls);
    }
    InterlockedExchange(&join_attn_post_on, 0);
    /* ATTN states: with attn_states, a state ATTN left or wrote apart below 6 (or at equal levels) gets the
     * native call when the session's record is settled; level 1 with its own attention only where
     * ComputeAttention answers 1; the call's allocations on the load list; a call that leaves another level
     * is written back. */
    {
        uint32_t (*compute)(unsigned char *) = join_attn_compute;
        join_attn_compute = tattn_compute;
        const uint64_t allocs = join_ids_list.allocs;
        const unsigned calls = tattn_calls;
        uint32_t at;
        join_attn_states_apart = join_attn_states_unsettled = join_attn_states_computed =
                join_attn_states_calls = join_attn_states_loaded = 0;
        join_attn_states_drift = 0;
        tattn_drift = 0;
        at = 3;
        memcpy(tattn_obj[0] + JOIN_ATTENTION, &at, 4);
        assert(!join_attn_reconcile(tattn_obj[0], 3, 3, JOIN_ATTN_SETTLED) &&
               tattn_calls == calls); /* attn_states off */
        join_attn_states_on = 1;
        assert(!join_attn_reconcile(tattn_obj[1], 3, 3, JOIN_ATTN_SETTLED) &&
               !join_attn_states_apart); /* the states agree */
        assert(!join_attn_reconcile(tattn_obj[0], 3, 3, 0) && join_attn_states_apart == 1 &&
               join_attn_states_unsettled == 1); /* apart there too */
        assert(join_attn_reconcile(tattn_obj[0], 2, 3, JOIN_ATTN_SETTLED) == 2 && tattn_calls == calls + 1 &&
               tattn_level == 3 && tattn_load_seen == 1 && !join_ids_admit_load &&
               join_attn_states_calls == 1 && join_attn_states_loaded == 2 && join_attn_set_refused == 1);
        at = 1;
        memcpy(tattn_obj[0] + JOIN_ATTENTION, &at, 4);
        tattn_obj[0][JOIN_ATTN_OWN] = 1;
        tattn_compute_level = 4;
        assert(!join_attn_reconcile(tattn_obj[0], 1, 1, JOIN_ATTN_SETTLED) &&
               join_attn_states_computed == 1); /* it would move to 4 */
        tattn_compute_level = 1;
        assert(join_attn_reconcile(tattn_obj[0], 1, 1, JOIN_ATTN_SETTLED) == 2 && tattn_level == 1);
        tattn_obj[0][JOIN_ATTN_OWN] = 0;
        tattn_compute_level = 4;
        assert(join_attn_reconcile(tattn_obj[0], 1, 1, JOIN_ATTN_SETTLED) == 2 &&
               tattn_level == 1); /* no own attention: 1 is the level */
        at = 3;
        memcpy(tattn_obj[0] + JOIN_ATTENTION, &at, 4);
        tattn_drift = 5;
        assert(join_attn_reconcile(tattn_obj[0], 2, 3, JOIN_ATTN_SETTLED) == 2 &&
               join_attn_states_drift == 1);
        memcpy(&at, tattn_obj[0] + JOIN_ATTENTION, 4);
        assert(at == 3);
        tattn_drift = 0;
        at = 7;
        memcpy(tattn_obj[0] + JOIN_ATTENTION, &at, 4);
        assert(join_attn_reconcile(tattn_obj[0], 7, 7, JOIN_ATTN_SETTLED) == 2 &&
               join_attn_set_calls == 2); /* equal at 7: the states path */
        assert(join_attn_states_apart == 7 && join_attn_states_calls == 5 && join_attn_states_loaded == 10 &&
               tattn_calls == calls + 5);
        /* ATTN leave: down from 9 or more to less than 9 (not to 1) the native call runs from the load's
         * level, whatever the states say (object 1's agree); off, up to 9, or within one side of 9: as before
         */
        {
            const unsigned c0 = tattn_calls;
            const uint64_t set_calls = join_attn_set_calls;
            join_attn_states_on = 0;
            join_attn_leave_calls = join_attn_leave_loaded = join_attn_leave_drift = 0;
            tattn_was = 0;
            at = 8;
            memcpy(tattn_obj[1] + JOIN_ATTENTION, &at, 4);
            assert(!join_attn_reconcile(tattn_obj[1], 9, 8, 0) &&
                   tattn_calls == c0); /* off: the states agree */
            join_attn_leave_on = 1;
            assert(join_attn_reconcile(tattn_obj[1], 9, 8, 0) == 3 && tattn_calls == c0 + 1 &&
                   tattn_level == 8 && tattn_was == 9 && tattn_load_seen == 1 && !join_ids_admit_load &&
                   join_attn_leave_calls == 1 && join_attn_leave_loaded == 2 &&
                   join_attn_set_calls == set_calls);
            memcpy(&at, tattn_obj[1] + JOIN_ATTENTION, 4);
            assert(at == 8 && join_attn_leave_drift == 1); /* the fake call writes no level: written back */
            at = 8;
            memcpy(tattn_obj[1] + JOIN_ATTENTION, &at, 4);
            tattn_drift = 8;
            assert(join_attn_reconcile(tattn_obj[1], 10, 8, 0) == 3 && tattn_was == 10 &&
                   join_attn_leave_drift == 1 && join_attn_leave_calls == 2);
            tattn_drift = 0;
            assert(!join_attn_reconcile(tattn_obj[1], 8, 9, 0) &&
                   !join_attn_reconcile(tattn_obj[1], 10, 9, 0) &&
                   !join_attn_reconcile(tattn_obj[1], 8, 7, 0) &&
                   !join_attn_reconcile(tattn_obj[1], 9, 1, 0) && tattn_calls == c0 + 2);
            {
                char status[8192];
                assert(join_status(status, sizeof(status)) && strstr(status, " attn_leave=1:2:4:1 "));
            }
            /* ATTN arrive: up from less than 9 to 9 or more, the same call from the load's level; off: as
             * before */
            {
                const unsigned c1 = tattn_calls;
                join_attn_arrive_calls = join_attn_arrive_loaded = join_attn_arrive_drift = 0;
                at = 9;
                memcpy(tattn_obj[1] + JOIN_ATTENTION, &at, 4);
                tattn_drift = 9;
                assert(!join_attn_reconcile(tattn_obj[1], 8, 9, 0) && tattn_calls == c1);
                join_attn_arrive_on = 1;
                assert(join_attn_reconcile(tattn_obj[1], 8, 9, 0) == 4 && tattn_calls == c1 + 1 &&
                       tattn_level == 9 && tattn_was == 8 && join_attn_arrive_calls == 1 &&
                       join_attn_arrive_loaded == 2 && !join_attn_arrive_drift && join_attn_leave_calls == 2);
                assert(join_attn_reconcile(tattn_obj[1], 9, 8, 0) == 3 && join_attn_leave_calls == 3 &&
                       join_attn_arrive_calls == 1); /* leave is its own */
                assert(!join_attn_reconcile(tattn_obj[1], 9, 10, 0) &&
                       !join_attn_reconcile(tattn_obj[1], 7, 8, 0) && tattn_calls == c1 + 2);
                {
                    char status[8192];
                    assert(join_status(status, sizeof(status)) && strstr(status, " attn_arrive=1:1:2:0 "));
                }
                tattn_drift = 0;
                join_attn_arrive_on = 0;
                join_attn_arrive_calls = join_attn_arrive_loaded = join_attn_arrive_drift = 0;
            }
            join_attn_leave_on = 0;
            join_attn_leave_calls = join_attn_leave_loaded = join_attn_leave_drift = 0;
        }
        join_attn_states_on = 0;
        join_ids_list.allocs = allocs;
        join_attn_compute = compute;
        memset(tattn_obj, 0, sizeof(tattn_obj));
    }
    InterlockedExchange(&join_attn_post_on, 0);
    /* the schedule: one source (runtime 0x81); before the calls its tree holds the
     * UpdateEngineParametersEvent (node 1) alone, after them also a ChangedAttentionEvent (node 0) and a
     * ChangedAdjacentZoneAttentionEvent (node 2), all due at T; the session's EVQT holds the adjacent-zone
     * one */
    memset(tattn_sched, 0, sizeof(tattn_sched));
    memset(tattn_snode, 0, sizeof(tattn_snode));
    memset(tattn_q, 0, sizeof(tattn_q));
    memset(tattn_obj, 0, sizeof(tattn_obj));
    join_evq_head_test = tattn_sched;
    {
        uint64_t one = 1, three = 3, runtime = 0x81ull;
        unsigned char *p;
        p = tattn_snode;
        memcpy(tattn_sched + (JOIN_EVQ_LEFT - JOIN_EVQ_ROOT), &p, 8);
        memcpy(tattn_sched + (JOIN_EVQ_COUNT - JOIN_EVQ_ROOT), &one, 8);
        p = tattn_obj[0];
        memcpy(tattn_snode + 0x28, &p, 8);
        memcpy(tattn_obj[0] + 8, &runtime, 8);
        p = tattn_q;
        memcpy(tattn_obj[0] + 0x20, &p, 8);
        const uint32_t cls[3] = {JOIN_ATTN_EVENT, 0x2baf650u, JOIN_ATTN_ADJ_EVENT};
        for (unsigned k = 0; k < 3; k++) {
            memset(tattn_node[k], 0, 0x40);
            memset(tattn_ev[k], 0, 0x40);
            double t = 9.0 + 0.5 * k;
            memcpy(tattn_node[k] + 0x20, &t, 8);
            p = tattn_ev[k];
            memcpy(tattn_node[k] + 0x28, &p, 8);
            p = X4P(cls[k]);
            memcpy(tattn_ev[k], &p, 8);
        }
        p = tattn_node[1];
        memcpy(tattn_node[0] + 0x10, &p, 8);
        p = tattn_node[0];
        memcpy(tattn_node[1], &p, 8); /* node 1: node 0's right child */
        p = tattn_node[2];
        memcpy(tattn_node[1] + 0x10, &p, 8);
        p = tattn_node[1];
        memcpy(tattn_node[2], &p, 8); /* node 2: node 1's right child */
        p = tattn_node[1];
        memcpy(tattn_q + 0x20, &p, 8);
        memcpy(tattn_q + 0x28, &one, 8); /* before: node 1 alone */
        static join_evqt_rec ev[1];
        double now = 10.0;
        memset(&join_rx, 0, sizeof(join_rx));
        memcpy(&join_rx.t.gate.game, &now, 8);
        ev[0] = (join_evqt_rec){0x100081ull, JOIN_ATTN_ADJ_EVENT, 0, 0, 0, 0};
        memcpy(&ev[0].time, &now, 8);
        join_rx.t.evqt = ev;
        join_rx.t.nevqt = 1;
        tattn_destroyed = 0;
        assert(join_attn_events_drop(1, NULL) == 1);
        p = tattn_node[0];
        memcpy(tattn_q + 0x20, &p, 8);
        memcpy(tattn_q + 0x28, &three, 8);
    } /* after: all three */
    uint64_t kept = 0;
    assert(join_attn_events_drop(0, &kept) == 1 && kept == 1 && tattn_destroyed == 1);
    {
        void *now_ev;
        memcpy(&now_ev, tattn_node[0] + 0x28, 8);
        assert(now_ev != tattn_ev[0] && *(void **)now_ev == (void *)join_bootev_standin_vt);
    }
    {
        void *e1, *e2;
        memcpy(&e1, tattn_node[1] + 0x28, 8);
        memcpy(&e2, tattn_node[2] + 0x28, 8);
        assert(e1 == tattn_ev[1] && e2 == tattn_ev[2]);
    }
    assert(join_attn_events_drop(1, NULL) == 2 &&
           !join_attn_events_drop(0, &kept)); /* nothing new: nothing dropped */
    {
        void *now_ev;
        memcpy(&now_ev, tattn_node[0] + 0x28, 8);
        ((void (*)(void *, int))join_bootev_standin_vt[0])(now_ev, 1);
    } /* the calls above read it */
    {
        char status[8192];
        join_attn_set_dropped = 1;
        join_attn_set_kept = 1;
        join_attn_set_due[0] = join_attn_set_due[1] = 5;
        assert(join_status(status, sizeof(status)) &&
               strstr(status, " attn_set=1:2:1:1:1:5:5 attn_set_refused=1 attn_states=0:7:1:1:5:10:1 "));
    }
    join_rx.t.evqt = NULL;
    join_rx.t.nevqt = 0;
    memset(&join_rx, 0, sizeof(join_rx));
    InterlockedExchange64(&join_attn_set_posted, 0);
    join_attn_set_on = 0;
    join_attn_set_calls = join_attn_set_dropped = join_attn_set_kept = join_attn_set_refused = 0;
    join_attn_set_due[0] = join_attn_set_due[1] = 0;
    join_attn_flag = flag;
    join_set_attention = set;
    join_event_destroy = destroy;
    join_bootev_fn = pass;
    join_key = key;
    join_attn_post_swap = swap;
    join_evq_head_test = head;
    /* CUEI: the save table's cue entries (type 0x5c, the pointer the cue's +0xb0) by ordinal, others left
     * out; the joiner's lookup */
    {
        static _Alignas(16) unsigned char header[0x40], node[3][0x40], cueobj[2][0x100], other[0x100];
        memset(header, 0, sizeof(header));
        memset(node, 0, sizeof(node));
        memset(cueobj, 0, sizeof(cueobj));
        memset(other, 0, sizeof(other));
        void *vt = X4P(JOIN_CUE_VTABLE);
        uint64_t ids[2] = {0x162569ull, 0x1624aaull}, three = 3;
        uint32_t ord[3] = {690475u, 7u, 690112u}, type = JOIN_CUEI_TYPE, five = 5;
        for (unsigned k = 0; k < 2; k++) {
            memcpy(cueobj[k], &vt, 8);
            memcpy(cueobj[k] + 8, &ids[k], 8);
        }
        /* in order: node 0 (cue 0), node 1 (not a cue), node 2 (cue 1): a right-leaning chain from the root
         */
        unsigned char *p;
        p = node[0];
        memcpy(header + 8, &p, 8);
        memcpy(header + 0x20, &p, 8);
        memcpy(header + 0x28, &three, 8);
        p = header;
        memcpy(node[0], &p, 8);
        p = node[1];
        memcpy(node[0] + 0x10, &p, 8);
        p = node[0];
        memcpy(node[1], &p, 8);
        p = node[2];
        memcpy(node[1] + 0x10, &p, 8);
        p = node[1];
        memcpy(node[2], &p, 8);
        for (unsigned k = 0; k < 3; k++) {
            memcpy(node[k] + 0x20, k == 1 ? &five : &type, 4);
            memcpy(node[k] + 0x30, &ord[k], 4);
        }
        p = cueobj[0] + JOIN_CUEI_POINTER;
        memcpy(node[0] + 0x28, &p, 8);
        p = other + JOIN_CUEI_POINTER;
        memcpy(node[1] + 0x28, &p, 8);
        p = cueobj[1] + JOIN_CUEI_POINTER;
        memcpy(node[2] + 0x28, &p, 8);
        join_tables t;
        memset(&t, 0, sizeof(t));
        join_cuei_table_test = header;
        assert(join_capture_cuei(&t) && t.ncuei == 2 && join_cuei_seen == 3 && join_cuei_other == 1);
        assert(t.cuei[0].ordinal == 690112u && t.cuei[0].runtime == ids[1] && t.cuei[1].ordinal == 690475u &&
               t.cuei[1].runtime == ids[0]);
        memset(&join_rx, 0, sizeof(join_rx));
        join_rx.t.cuei = t.cuei;
        join_rx.t.ncuei = t.ncuei;
        assert(join_cuei_runtime(690475u) == ids[0] && join_cuei_runtime(690112u) == ids[1] &&
               !join_cuei_runtime(7u) && !join_cuei_runtime(690476u));
        memset(&join_rx, 0, sizeof(join_rx));
        free(t.cuei);
        join_cuei_table_test = NULL;
        memset(header + 0x28, 0, 8);
        memset(&t, 0, sizeof(t));
        join_cuei_table_test = header;
        assert(join_capture_cuei(&t) && !t.ncuei);
        join_cuei_table_test = NULL;
    }
    /* mute_load_npcs: a cue whose event record's keyword is the muted one is skipped, others and the off
     * state run */
    {
        static _Alignas(16) unsigned char cue[0x40];
        unsigned char *const event_id = cue + X4_OFF_SCRIPT_EVENT_HANDLER_EVENT_ID;
        uint32_t kw = JOIN_NPC_CREATED_KEYWORD;
        memcpy(event_id, &kw, 4);
        const LONG64 muted = script_rng_muted;
        assert(!script_rng_cue_muted(cue));
        InterlockedExchange(&script_rng_mute_keyword, JOIN_NPC_CREATED_KEYWORD);
        assert(script_rng_cue_muted(cue) && script_rng_muted == muted + 1);
        kw = 1286;
        memcpy(event_id, &kw, 4);
        assert(!script_rng_cue_muted(cue) && !script_rng_cue_muted(NULL));
        /* mute_mod_load: the cues the question names hear nothing the load raises, beside the muted keyword
         * or alone, whatever the event is called ('player made' comes past the boot hold); the muted keyword
         * keeps its own count; another cue's event passes, and a check without an event; after a stop
         * everybody hears */
        const uint32_t words[3] = {X4_MD_KEYWORD_EVENT_GAME_LOADED, X4_MD_KEYWORD_EVENT_PLAYER_CREATED, 1286};
        const LONG64 unheard = script_rng_load.unheard;
        uint32_t about = 0;
        cue[0] = 1;
        for (unsigned i = 0; i < 3; i++) {
            memcpy(event_id, &words[i], 4);
            script_rng_load.deaf = NULL;
            assert(!script_rng_cue_muted(cue));
            script_rng_load.deaf = tj_load_deaf;
            assert(script_rng_cue_muted(cue) && script_rng_load.unheard == unheard + 2 * i + 1);
            InterlockedExchange(&script_rng_mute_keyword, 0);
            assert(script_rng_cue_muted(cue) && script_rng_load.unheard == unheard + 2 * i + 2);
            InterlockedExchange(&script_rng_mute_keyword, JOIN_NPC_CREATED_KEYWORD);
            cue[0] = 0;
            assert(!script_rng_cue_muted(cue) && !script_rng_cue_muted(NULL));
            cue[0] = 1;
        }
        about = X4_VALUE_SCRIPT_VALUE_TYPE_CUE;
        memcpy(cue + X4_OFF_CUE_EVENT_OBJECT_KIND, &about, 4);
        assert(!script_rng_cue_muted(cue));
        about = 0;
        memcpy(cue + X4_OFF_CUE_EVENT_OBJECT_KIND, &about, 4);
        kw = 0;
        memcpy(event_id, &kw, 4);
        assert(!script_rng_cue_muted(cue) && script_rng_load.unheard == unheard + 6);
        kw = JOIN_NPC_CREATED_KEYWORD;
        memcpy(event_id, &kw, 4);
        assert(script_rng_cue_muted(cue) && script_rng_load.unheard == unheard + 6);
        const LONG64 muted_now = script_rng_muted;
        assert(muted_now == muted + 2);
        InterlockedExchange(&script_rng_mute_keyword, 0);
        script_rng_restore();
        assert(!script_rng_load.deaf && script_rng_load.unheard == unheard + 6);
        assert(script_rng_muted == muted_now);
    }
    /* ANIT: a bay's pending tick gets a PAYLOAD record naming its fence listener (class, type 19, flag); the
     * plan names the sources whose ticks differ; the partner lookup finds the record by source and time */
    {
        static uint64_t head[8], node[6], q[8], e0[6], ev[4], table[2], entry[5], lv[1];
        static _Alignas(16) unsigned char bay[0x40], fence[0x40];
        memset(head, 0, sizeof(head));
        memset(node, 0, sizeof(node));
        memset(q, 0, sizeof(q));
        memset(e0, 0, sizeof(e0));
        memset(ev, 0, sizeof(ev));
        memset(bay, 0, sizeof(bay));
        memset(fence, 0, sizeof(fence));
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        join_key = tconn_key;
        uint32_t (*type)(uint32_t) = join_evqt_type;
        join_evqt_type = tj_evqt_type;
        const uint64_t rb = 0x61ull;
        memcpy(bay + 8, &rb, 8);
        {
            uint64_t qa = (uintptr_t)q, ta = (uintptr_t)table;
            memcpy(bay + 0x20, &qa, 8);
            memcpy(bay + JOIN_LSTN_TABLE, &ta, 8);
        }
        {
            void *fv = X4P(JOIN_ANIT_FENCE_VT);
            memcpy(fence, &fv, 8);
            fence[JOIN_ANIT_LISTENER_FLAG] = 1;
        }
        lv[0] = (uintptr_t)fence;
        memset(entry, 0, sizeof(entry));
        {
            uint32_t ty = JOIN_ANIT_TYPE;
            memcpy(entry, &ty, 4);
        }
        entry[1] = (uintptr_t)lv;
        entry[2] = (uintptr_t)(lv + 1);
        table[0] = (uintptr_t)entry;
        table[1] = (uintptr_t)entry + 0x28u;
        ev[0] = (uintptr_t)X4P(JOIN_ANIT_EVENT);
        const double t = 10.5;
        e0[0] = (uintptr_t)q;
        memcpy(&e0[4], &t, 8);
        e0[5] = (uintptr_t)ev;
        q[1] = (uintptr_t)e0;
        q[4] = (uintptr_t)e0;
        q[5] = 1;
        node[0] = (uintptr_t)head;
        memcpy(&node[4], &t, 8);
        node[5] = (uintptr_t)bay;
        head[0] = (uintptr_t)node;
        head[3] = (uintptr_t)node;
        head[4] = 1;
        unsigned char *heard[2];
        assert(join_anit_listeners(bay, heard, 2u) == 1 && heard[0] == fence &&
               !join_anit_listeners(NULL, heard, 2u));
        join_tables f;
        memset(&f, 0, sizeof(f));
        join_evq_head_test = (unsigned char *)head;
        join_capture_evqt(&f);
        join_evq_head_test = NULL;
        assert(f.nevqt == 2 && join_evqt_shape(f.evqt, f.nevqt));
        assert(f.evqt[0].portable == 0x100061ull && f.evqt[0].cls == JOIN_ANIT_FENCE_VT &&
               f.evqt[0].type == JOIN_ANIT_TYPE && f.evqt[0].index == 1 &&
               f.evqt[0].flags == JOIN_EVQT_PAYLOAD && !memcmp(&f.evqt[0].time, &t, 8));
        assert(f.evqt[1].portable == 0x100061ull && f.evqt[1].cls == JOIN_ANIT_EVENT && !f.evqt[1].flags &&
               !memcmp(&f.evqt[1].time, &t, 8));
        assert(join_anit_partner(&f, 0x100061ull, f.evqt[1].time) == &f.evqt[0] &&
               !join_anit_partner(&f, 0x100062ull, f.evqt[1].time));
        {
            uint64_t later;
            double t2 = 11.0;
            memcpy(&later, &t2, 8);
            assert(!join_anit_partner(&f, 0x100061ull, later));
        }
        /* the plan: session ticks on 0x51 (10.5) and 0x52; the joiner's on 0x51 (10.5) and 0x53: 0x52 and
         * 0x53 differ, 0x51 is alike */
        {
            join_evqt_rec s2[2], j2[2];
            uint64_t out[4], eq = 0;
            memset(s2, 0, sizeof(s2));
            memset(j2, 0, sizeof(j2));
            s2[0].portable = 0x51;
            s2[0].time = f.evqt[1].time;
            s2[1].portable = 0x52;
            s2[1].time = f.evqt[1].time;
            j2[0] = s2[0];
            j2[1].portable = 0x53;
            j2[1].time = f.evqt[1].time;
            assert(join_anit_plan(s2, 2, j2, 2, out, 4, &eq) == 2 && out[0] == 0x52 && out[1] == 0x53 &&
                   eq == 1);
            eq = 0;
            assert(!join_anit_plan(s2, 1, j2, 1, out, 4, &eq) && eq == 1);
            eq = 0;
            {
                double t3 = 10.75;
                memcpy(&j2[0].time, &t3, 8);
            }
            assert(join_anit_plan(s2, 1, j2, 1, out, 4, &eq) == 1 && out[0] == 0x51 && !eq);
        }
        free(f.evqt);
        /* native_gate_join_fence_ticks: one pending fence listener for the first of two ticks */
        {
            static uint64_t e1[6], ev1[4];
            const double due = 12.0;
            memset(e1, 0, sizeof(e1));
            memset(ev1, 0, sizeof(ev1));
            ev[3] = 0x41;
            ev1[0] = ev[0];
            ev1[3] = 0x42;
            e0[2] = (uintptr_t)e1;
            e1[0] = (uintptr_t)e0;
            memcpy(&e1[4], &due, 8);
            e1[5] = (uintptr_t)ev1;
            q[5] = 2;
            uint64_t (*key_of)(unsigned char *) = join_anit_key;
            join_anit_key = tj_fence_key;
            join_fence_ticks_on = 1;
            memset(&f, 0, sizeof(f));
            f.flags = JOIN_FLAG_FENCE_TICKS;
            join_evq_head_test = (unsigned char *)head;
            join_capture_evqt(&f);
            join_evq_head_test = NULL;
            assert(f.nevqt == 3 && join_evqt_shape(f.evqt, f.nevqt));
            join_evqt_rec *ticks = f.evqt + 1;
            assert(f.evqt[0].index == (JOIN_ANIT_MATCHED_FENCE | 1u) && ticks[0].time != ticks[1].time);
            assert(join_anit_fence_prefix(&f, ticks, 2, 0, 0));
            assert(!join_anit_fence_prefix(&f, ticks, 1, 0, 0) &&
                   !join_anit_fence_prefix(&f, ticks, 2, 1, 0));
            assert(!join_anit_fence_prefix(&f, ticks, 2, 0, 1));
            join_evqt_rec both[2] = {f.evqt[0], f.evqt[0]};
            both[1].time = ticks[1].time;
            join_tables other;
            memset(&other, 0, sizeof(other));
            other.flags = f.flags;
            other.evqt = both;
            other.nevqt = 2;
            assert(!join_anit_fence_prefix(&other, ticks, 2, 0, 0)); /* a second payload */
            ticks[1].time = ticks[0].time;
            assert(!join_anit_fence_prefix(&f, ticks, 2, 0, 0));
            memcpy(&ticks[1].time, &due, 8);
            f.evqt[0].index = 1;
            assert(!join_anit_fence_prefix(&f, ticks, 2, 0, 0));
            assert(!join_anit_first_fence((unsigned char *)ev1, fence, JOIN_ANIT_FENCE_VT, 0, 1));
            assert(!join_anit_first_fence((unsigned char *)ev, fence, JOIN_ANIT_COCKPIT_VT, 0, 1));
            assert(!join_anit_first_fence((unsigned char *)ev, fence, JOIN_ANIT_FENCE_VT, 0, 2));
            assert(!join_anit_first_fence((unsigned char *)ev, fence, JOIN_ANIT_FENCE_VT, 1, 1));
            f.evqt[0].index |= JOIN_ANIT_MATCHED_FENCE;
            f.flags = 0;
            assert(!join_anit_fence_prefix(&f, ticks, 2, 0, 0));
            {
                char why[32];
                assert(join_config_refused(&f, why, sizeof(why)) && !strcmp(why, "fence_ticks"));
                f.flags = JOIN_FLAG_FENCE_TICKS;
                join_fence_ticks_on = 0;
                assert(join_config_refused(&f, why, sizeof(why)) && !strcmp(why, "fence_ticks"));
            }
            assert(!join_anit_fence_prefix(&f, ticks, 2, 0, 0));
            /* native_gate_join_storage_ticks: the storage and retrieval listeners share a state but have
             * different targets. Keep their places, and an unknown class is no fence. */
            {
                uint64_t store[6] = {(uintptr_t)X4P(JOIN_ANIT_STORE_VT), 0, 0, 0x62, 0x63, 0x61};
                uint64_t get[4] = {(uintptr_t)X4P(JOIN_ANIT_RETRIEVE_VT), 0, 0, 0x64};
                uint64_t other_vt = (uintptr_t)X4P(JOIN_ANIT_EVENT);
                uint64_t set[4] = {(uintptr_t)store, (uintptr_t)fence, (uintptr_t)&other_vt, (uintptr_t)get};
                const unsigned slots[] = {0, 332, 566, 567, 569};
                uintptr_t prior_slots[2][5];
                for (unsigned k = 0; k < 2; k++) {
                    unsigned char *v = X4P(k ? JOIN_ANIT_RETRIEVE_VT : JOIN_ANIT_STORE_VT);
                    const uint32_t fns[] = {k ? 0x7c7c50u : 0x116da30u, 0x116ebc0u, 0x116e820u, 0x387f10u,
                                            k ? 0x116e930u : 0x116e8e0u};
                    for (unsigned a = 0; a < 5; a++) {
                        uintptr_t fn = (uintptr_t)X4P(fns[a]);
                        memcpy(&prior_slots[k][a], v + 8u * slots[a], 8);
                        memcpy(v + 8u * slots[a], &fn, 8);
                    }
                }
                entry[1] = (uintptr_t)set;
                entry[2] = (uintptr_t)(set + 4);
                join_anit_list ls;
                join_anit_inspect(bay, &ls);
                assert(!ls.partial && ls.count == 4 && ls.item[0].key == 0x41 && !ls.item[0].missing);
                assert(ls.item[0].target == 0x100062 && ls.item[0].storage == 0x100063 &&
                       ls.item[0].bay == 0x100061);
                assert(ls.item[1].cls == JOIN_ANIT_FENCE_VT && !ls.item[2].key && ls.item[3].key == 0x41);
                assert(!ls.item[3].target && !ls.item[3].storage && ls.item[3].bay == 0x100064);
                assert(join_anit_listeners(bay, heard, 2u) == 1 && heard[0] == fence);
                for (unsigned k = 0; k < 2; k++) {
                    unsigned char *v = X4P(k ? JOIN_ANIT_RETRIEVE_VT : JOIN_ANIT_STORE_VT);
                    for (unsigned a = 0; a < 5; a++) {
                        memset(v + 8u * slots[a], 0, 8);
                    }
                }
                join_anit_inspect(bay, &ls);
                assert(!ls.item[0].key && !ls.item[3].key);
                set[3] = 0;
                join_anit_inspect(bay, &ls);
                assert(ls.partial && ls.count == 3);
                entry[1] = (uintptr_t)lv;
                entry[2] = (uintptr_t)(lv + 1);
                for (unsigned k = 0; k < 2; k++) {
                    unsigned char *v = X4P(k ? JOIN_ANIT_RETRIEVE_VT : JOIN_ANIT_STORE_VT);
                    for (unsigned a = 0; a < 5; a++) {
                        memcpy(v + 8u * slots[a], &prior_slots[k][a], 8);
                    }
                }
            }
            /* Storage listeners use the keyed bay, not the first reference at hand; the two clients have
             * different runtime IDs. */
            {
                join_id_rec host_ids[3] = {
                        {0x61, 0x100061, 0, 0}, {0x62, 0x100062, 0, 0}, {0x63, 0x100063, 0, 0}};
                join_id_rec own_ids[3] = {
                        {0x71, 0x100061, 0, 0}, {0x72, 0x100062, 0, 0}, {0x73, 0x100063, 0, 0}};
                join_tables s, mine;
                memset(&s, 0, sizeof(s));
                memset(&mine, 0, sizeof(mine));
                s.ids = host_ids;
                s.nids = 3;
                mine.ids = own_ids;
                mine.nids = 3;
                s.flags = JOIN_FLAG_STORAGE_TICKS;
                join_anit_list heard_storage, empty;
                memset(&heard_storage, 0, sizeof(heard_storage));
                memset(&empty, 0, sizeof(empty));
                heard_storage.count = 1;
                heard_storage.bay_state = empty.bay_state = 5;
                join_anit_listener *a = &heard_storage.item[0];
                a->cls = JOIN_ANIT_STORE_VT;
                a->key = 0x42;
                a->bay = 0x100061;
                a->ship_id = 0x62;
                a->target = 0x100062;
                a->storage_id = 0x63;
                a->storage = 0x100063;
                join_evqt_rec tick = ticks[1], p;
                memset(&p, 0, sizeof(p));
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                join_storage_ticks_on = 1;
                assert(!join_anit_storage_payload(&s, &tick, 0x41, 0, &heard_storage, &p));
                a->bay++;
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                a->bay--;
                a->storage_id = 0;
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                a->storage_id = 0x63;
                a->missing = 1;
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                a->missing = 0;
                heard_storage.partial = 1;
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                heard_storage.partial = 0;
                assert(join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                assert(p.type == 2 && p.index == 3 && p.flags == JOIN_EVQT_PAYLOAD && p.time == tick.time &&
                       p.portable == tick.portable);
                s.evqt = &p;
                s.nevqt = 1;
                assert(join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty) == &p);
                assert(!join_anit_storage_plan(&s, &tick, 1, 1, 0, &empty));
                assert(!join_anit_storage_plan(&s, &tick, 1, 0, 0, &heard_storage));
                empty.bay_state = 3;
                assert(!join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty));
                empty.bay_state = 5;
                join_anit_refs refs;
                assert(join_anit_resolve(&s, &mine, &p, &refs));
                assert(refs.ship == 0x72 && refs.storage == 0x73 && refs.bay == 0x71);
                uint64_t listener[6];
                join_anit_storage_init((unsigned char *)listener, p.cls, &refs);
                assert(listener[0] == (uintptr_t)X4P(JOIN_ANIT_STORE_VT) && !listener[1] && !listener[2]);
                assert(listener[3] == 0x72 && listener[4] == 0x73 && listener[5] == 0x71);
                mine.nids = 2;
                assert(!join_anit_resolve(&s, &mine, &p, &refs));
                mine.nids = 3;
                p.index = 4;
                assert(!join_anit_resolve(&s, &mine, &p, &refs) &&
                       !join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty));
                p.index = 3;
                join_evqt_rec pair[2] = {p, p};
                s.evqt = pair;
                s.nevqt = 2;
                assert(!join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty));
                /* Storage after a fence: the listener order has no bearing on the storage match, but the first
                 * fence needs its own proof. */
                join_fence_ticks_on = 1;
                s.flags |= JOIN_FLAG_FENCE_TICKS;
                heard_storage.count = 2;
                heard_storage.item[1] = *a;
                assert(!join_anit_storage_payload(&s, &tick, 0x42, 1, &heard_storage, &p));
                heard_storage.item[1].cls = JOIN_ANIT_FENCE_VT;
                heard_storage.item[1].key = 0x41;
                heard_storage.item[1].target = 0x100061;
                assert(join_anit_storage_payload(&s, &tick, 0x42, 1, &heard_storage, &p));
                pair[0] = f.evqt[0];
                pair[1] = p;
                assert(join_evqt_shape(pair, 2) && join_anit_fence_prefix(&s, ticks, 2, 0, 0));
                assert(!join_anit_storage_plan(&s, ticks, 2, 0, 0, &empty));
                assert(join_anit_storage_plan(&s, ticks, 2, 0, 1, &empty) == &pair[1]);
                join_fence_ticks_on = 0;
                s.flags = JOIN_FLAG_STORAGE_TICKS;
                /* A retrieval carries the bay alone. */
                heard_storage.count = 1;
                heard_storage.bay_state = empty.bay_state = 4;
                a->cls = JOIN_ANIT_RETRIEVE_VT;
                assert(join_anit_storage_payload(&s, &tick, 0x42, 0, &heard_storage, &p));
                s.evqt = &p;
                s.nevqt = 1;
                assert(!p.index && !p.type && join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty) == &p);
                assert(join_anit_resolve(&s, &mine, &p, &refs) && !refs.ship && !refs.storage);
                listener[4] = 123;
                join_anit_storage_init((unsigned char *)listener, p.cls, &refs);
                assert(listener[0] == (uintptr_t)X4P(JOIN_ANIT_RETRIEVE_VT) && listener[3] == 0x71 &&
                       listener[4] == 123);
                p.index = 1;
                assert(!join_anit_storage_plan(&s, &tick, 1, 0, 0, &empty));
                char why[32];
                s.flags = 0;
                assert(join_config_refused(&s, why, sizeof(why)) && !strcmp(why, "storage_ticks"));
                s.flags = JOIN_FLAG_STORAGE_TICKS;
                join_storage_ticks_on = 0;
                assert(join_config_refused(&s, why, sizeof(why)) && !strcmp(why, "storage_ticks"));
            }
            join_anit_key = key_of;
            e0[2] = 0;
            q[5] = 1;
            ev[3] = 0;
            free(f.evqt);
        }
        join_key = key;
        join_evqt_type = type;
    }
    /* hold_all_events: any class of X4's is held (the open-fence trigger of d16/d17 among them), never a
     * stand-in */
    {
        const unsigned n = join_bootev_nclasses;
        join_bootev_nclasses = 0;
        assert(!join_bootev_held_class((uintptr_t)X4P(0x2bab1f0u)));
        join_bootev_all = 1;
        assert(join_bootev_held_class((uintptr_t)X4P(0x2bab1f0u)) &&
               !join_bootev_held_class((uintptr_t)join_bootev_standin_vt));
        join_bootev_all = 0;
        join_bootev_nclasses = n;
    }
    /* bootev_session: a kept event goes back only where the session's EVQT names its source (runtime 0x81 ->
     * 0x100081) and class due at T; another class, another source, or no source is destroyed. */
    {
        static join_evqt_rec evs[1];
        double now = 10.0;
        memset(&join_rx, 0, sizeof(join_rx));
        memcpy(&join_rx.t.gate.game, &now, 8);
        evs[0] = (join_evqt_rec){0x100081ull, JOIN_ATTN_ADJ_EVENT, 0, 0, 0, 0};
        memcpy(&evs[0].time, &now, 8);
        join_rx.t.evqt = evs;
        join_rx.t.nevqt = 1;
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        join_key = tconn_key;
        static _Alignas(16) unsigned char src81[0x40], src91[0x40], ev_adj[0x40], ev_other[0x40];
        uint64_t r81 = 0x81ull, r91 = 0x91ull;
        memcpy(src81 + 8, &r81, 8);
        memcpy(src91 + 8, &r91, 8);
        void *p = X4P(JOIN_ATTN_ADJ_EVENT);
        memcpy(ev_adj, &p, 8);
        p = X4P(JOIN_ATTN_EVENT);
        memcpy(ev_other, &p, 8);
        assert(join_bootev_session_keep(src81, ev_adj, now) &&
               !join_bootev_session_keep(src81, ev_other, now) &&
               !join_bootev_session_keep(src91, ev_adj, now) && !join_bootev_session_keep(NULL, ev_adj, now));
        /* A shot has no portable ID. The package names it by the session's runtime ID, its ID in the save
         * (0x500091); the loader may give it another (0x91). Its event due at T goes back; another class, an
         * event due later (0x92) and a shot the import did not see do not. A record's flag tells the two kinds
         * of ID apart: neither the portable 0x91 nor the runtime 0x100081 names this client's sources. */
        {
            static join_evqt_rec shots[5];
            static _Alignas(16) unsigned char src92[0x40], src93[0x40], ev_check[0x40];
            const double later = 10.05;
            uint64_t r92 = 0x92ull, r93 = 0x93ull, portable = 0;
            void *check = X4P(JOIN_EVQT_KILLCHECK);
            memcpy(src92 + 8, &r92, 8);
            memcpy(src93 + 8, &r93, 8);
            memcpy(ev_check, &check, 8);
            shots[0] = (join_evqt_rec){0x91ull, JOIN_ATTN_ADJ_EVENT, 0, 0, 0, 0};
            shots[1] = (join_evqt_rec){0x100081ull, JOIN_ATTN_ADJ_EVENT, 0, 0, JOIN_EVQT_RUNTIME, 0};
            shots[2] = (join_evqt_rec){0x500091ull, JOIN_ATTN_ADJ_EVENT, 0, 0, JOIN_EVQT_RUNTIME, 0};
            shots[3] = (join_evqt_rec){0x500092ull, JOIN_ATTN_ADJ_EVENT, 0, 0, JOIN_EVQT_RUNTIME, 0};
            /* a class the admission rebuilds from the same records */
            shots[4] = (join_evqt_rec){0x500093ull, JOIN_EVQT_KILLCHECK, 0, 0, JOIN_EVQT_RUNTIME, 0};
            for (unsigned i = 0; i < 5; i++) {
                memcpy(&shots[i].time, i != 3 ? &now : &later, 8);
            }
            join_rx.t.evqt = shots;
            join_rx.t.nevqt = 5;
            join_key = tj_shot_key;
            assert(!join_bootev_session_keep(src91, ev_adj, now) &&
                   !join_bootev_session_keep(src81, ev_adj, now));
            assert(join_import(0x500091ull, 0x91ull, &portable) == 2 &&
                   join_import(0x500092ull, 0x92ull, &portable) == 2 &&
                   join_import(0x500093ull, 0x93ull, &portable) == 2 && join_rx.named_found == 1);
            assert(join_bootev_session_keep(src91, ev_adj, now) &&
                   !join_bootev_session_keep(src91, ev_other, now) &&
                   !join_bootev_session_keep(src92, ev_adj, now) &&
                   !join_bootev_session_keep(src93, ev_check, now) &&
                   !join_bootev_session_keep(src81, ev_adj, now));
            /* and through the repost, with the session filter on */
            void (*post)(void *, void *, double, char) = join_evqt_post;
            const int session_on = join_bootev_session_on;
            join_evqt_post = tj_repost_post;
            join_bootev_session_on = 1;
            join_bootev_reposted = 0;
            tj_repost_posts = 0;
            join_bootev_items = calloc(1, sizeof(*join_bootev_items));
            join_bootev_n = join_bootev_cap = 1;
            join_bootev_items[0] = (join_bootev_item){src91, ev_adj, now};
            join_bootev_repost();
            assert(tj_repost_posts == 1 && join_bootev_reposted == 1 && !join_bootev_session_dropped);
            /* two due (the runtime 0x100081, which no load made, and the shot), one found, one back */
            assert(join_rx.named_due == 2 && join_rx.named_found == 1 && join_rx.named_back == 1);
            join_evqt_post = post;
            join_bootev_session_on = session_on;
            join_bootev_reposted = 0;
        }
        join_key = key;
        join_rx.t.evqt = NULL;
        join_rx.t.nevqt = 0;
        memset(&join_rx, 0, sizeof(join_rx));
    }
    /* The repost gives a kept event's first reference back: PostEvent takes another on the same handle. Not
     * with no handle, and not with a source being destroyed (state 3: PostEvent deletes the event, its
     * destructor releases). */
    {
        static _Alignas(16) unsigned char block[0x20], dying[0x20], ev[3][0x40], src[0x40];
        void (*post)(void *, void *, double, char) = join_evqt_post;
        join_evqt_post = tj_repost_post;
        memset(block, 0, sizeof(block));
        memset(dying, 0, sizeof(dying));
        memset(ev, 0, sizeof(ev));
        *(LONG *)(block + 8) = 5;
        *(uint32_t *)(block + 0xc) = 2;
        *(LONG *)(dying + 8) = 7;
        *(uint32_t *)(dying + 0xc) = 3;
        {
            void *p = block;
            memcpy(ev[0] + JOIN_EVENT_CONTEXT, &p, 8);
            p = dying;
            memcpy(ev[2] + JOIN_EVENT_CONTEXT, &p, 8);
        }
        assert(join_bootev_first_reference(ev[0]) == block && !join_bootev_first_reference(ev[1]) &&
               !join_bootev_first_reference(ev[2]) && !join_bootev_first_reference(NULL));
        memset(&join_rx, 0, sizeof(join_rx));
        join_bootev_reposted = 0;
        tj_repost_posts = 0;
        join_bootev_items = calloc(3, sizeof(*join_bootev_items));
        join_bootev_n = join_bootev_cap = 3;
        for (unsigned i = 0; i < 3; i++) {
            join_bootev_items[i] = (join_bootev_item){src, ev[i], 10.0 + i};
        }
        join_bootev_repost();
        assert(tj_repost_posts == 3 && join_bootev_reposted == 3 && join_bootev_released == 1 &&
               !join_bootev_items && !join_bootev_n);
        assert(*(LONG *)(block + 8) == 5 &&
               *(LONG *)(dying + 8) ==
                       7); /* the post's +1 and the release of the first; the dying one untouched */
        join_evqt_post = post;
        join_bootev_reposted = 0;
        join_bootev_released = 0;
        memset(&join_rx, 0, sizeof(join_rx));
    }
    /* A folded turret's event (join p1-3-01, 13 of them, in no save): the capture names the turret in a PAYLOAD
     * record; the admission posts the event to the ship with the joiner's turret inside. Two ships whose turrets
     * fold in at the same time and place get each its own; without the turret the event is missing. */
    {
        static uint64_t head[8], node[6], q[8], e[6], ev[4];
        static join_id_rec id[5];
        static join_evqt_rec rec[4];
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        uint32_t (*type)(uint32_t) = join_evqt_type;
        void (*rm)(void *, int, double) = join_evqt_remove;
        void (*post)(void *, void *, double, char) = join_evqt_post;
        void *(*alloc)(size_t) = join_flight_alloc;
        void *map = join_world_map;
        join_find_fn find = join_world_find;
        const double now = 10.0, folded = 12.5;
        join_key = tconn_key;
        join_evqt_type = tj_evqt_type;
        join_evqt_remove = tj_evqt_remove;
        join_evqt_post = tj_evqt_post;
        join_flight_alloc = tj_big_alloc;
        join_world_map = tj_fold_obj;
        join_world_find = tj_fold_find;
        tj_fold_gone = 0;
        memset(tj_fold_obj, 0, sizeof(tj_fold_obj));
        memset(head, 0, sizeof(head));
        memset(node, 0, sizeof(node));
        memset(q, 0, sizeof(q));
        memset(e, 0, sizeof(e));
        memset(ev, 0, sizeof(ev));
        memset(id, 0, sizeof(id));
        for (unsigned i = 0; i < 5; i++) {
            static const unsigned parent[5] = {5, 5, 1, 0, 2};
            const uint64_t runtime = 0x71ull + i, up = parent[i] < 5 ? (uintptr_t)tj_fold_obj[parent[i]] : 0;
            memcpy(tj_fold_obj[i] + 8, &runtime, 8);
            memcpy(tj_fold_obj[i] + JOIN_KEEP_LIVE_PARENT, &up, 8);
            id[i].runtime = runtime;
            id[i].portable = runtime | 0x100000ull;
        }
        {
            uint64_t qa = (uintptr_t)q;
            memcpy(tj_fold_obj[0] + 0x20, &qa, 8);
        }
        ev[0] = (uintptr_t)X4P(JOIN_TURRET_OFF_EVENT);
        ev[3] = 0x74ull;
        e[0] = (uintptr_t)q;
        memcpy(&e[4], &folded, 8);
        e[5] = (uintptr_t)ev;
        q[1] = q[4] = (uintptr_t)e;
        q[5] = 1;
        node[0] = (uintptr_t)head;
        memcpy(&node[4], &folded, 8);
        node[5] = (uintptr_t)tj_fold_obj[0];
        head[0] = head[3] = (uintptr_t)node;
        head[4] = 1;
        join_evq_head_test = (unsigned char *)head;
        join_tables f, mine;
        memset(&f, 0, sizeof(f));
        memset(&mine, 0, sizeof(mine));
        join_capture_evqt(&f);
        assert(f.nevqt == 2 && join_evqt_shape(f.evqt, 2) && f.evqt[0].portable == 0x100071ull &&
               !f.evqt[0].flags && f.evqt[0].type == 0x1ffu && f.evqt[1].portable == 0x100074ull &&
               f.evqt[1].flags == JOIN_EVQT_PAYLOAD && f.evqt[1].cls == JOIN_TURRET_OFF_EVENT &&
               f.evqt[1].time == f.evqt[0].time && f.evqt[1].index == f.evqt[0].index);
        /* the session's second ship, its turret folded in at the same time and place */
        rec[0] = rec[1] = f.evqt[0];
        rec[1].portable = 0x100072ull;
        rec[2] = rec[3] = f.evqt[1];
        rec[3].portable = 0x100075ull;
        join_tables_free(&f);
        memset(&f, 0, sizeof(f));
        assert(join_evqt_shape(rec, 4));
        f.evqt = rec;
        f.nevqt = 4;
        mine.ids = id;
        mine.nids = 5;
        memset(&join_rx, 0, sizeof(join_rx));
        tj_evqt_rms = tj_evqt_posts = 0;
        tj_big_allocs = 0;
        join_admit_evqt(&f, &mine); /* the joiner's own event of the class goes first */
        assert(tj_evqt_rms == 1 && tj_evqt_rm_src[0] == tj_fold_obj[0] && tj_evqt_rm_type[0] == 0x1ff);
        assert(tj_evqt_posts == 2 && join_rx.evqt_posted == 2 && !join_rx.evqt_missing && !join_rx.evqt_other);
        for (unsigned i = 0; i < 2; i++) {
            assert(tj_evqt_post_src[i] == tj_fold_obj[i] && tj_evqt_post_t[i] == folded &&
                   tj_evqt_post_ev[i][0] == (uintptr_t)X4P(JOIN_TURRET_OFF_EVENT) && !tj_evqt_post_ev[i][1] &&
                   !tj_evqt_post_ev[i][2] && tj_evqt_post_ev[i][3] == 0x74ull + i);
        }
        /* the second turret is gone: its ship's event is missing, not the first ship's turret's */
        join_evq_head_test = NULL;
        memset(&join_rx, 0, sizeof(join_rx));
        tj_evqt_posts = 0;
        tj_big_allocs = 0;
        tj_fold_gone = 0x75ull;
        join_admit_evqt(&f, &mine);
        assert(tj_evqt_posts == 1 && tj_evqt_post_src[0] == tj_fold_obj[0] && join_rx.evqt_missing == 1);
        /* a turret by its runtime ID that has a key here is another object */
        tj_fold_gone = 0;
        rec[2].portable = 0x74ull;
        rec[2].flags = JOIN_EVQT_PAYLOAD | JOIN_EVQT_RUNTIME;
        memset(&join_rx, 0, sizeof(join_rx));
        tj_evqt_posts = 0;
        tj_big_allocs = 0;
        join_admit_evqt(&f, &mine);
        assert(tj_evqt_posts == 1 && tj_evqt_post_src[0] == tj_fold_obj[1] && join_rx.evqt_missing == 1);
        /* and it is never held at a boot pass: the admission brings it */
        join_rx.t.evqt = rec;
        join_rx.t.nevqt = 4;
        assert(!join_evqt_session_due(0x100071ull, 0, folded) && now < folded);
        memset(&join_rx, 0, sizeof(join_rx));
        join_world_map = map;
        join_world_find = find;
        join_flight_alloc = alloc;
        join_evqt_post = post;
        join_evqt_remove = rm;
        join_evqt_type = type;
        join_key = key;
    }
    /* NPC created events (run d4, T=7669): every one comes from the universe's one source, so the capture
     * adds a PAYLOAD record per event naming its NPC (event +0x18); the joiner's repost (mute_load_npcs)
     * keeps only the events whose NPC the session had due at T and destroys the load's others unheard; with
     * no PAYLOAD records (an older saver) or the option off, all go back. */
    {
        static uint64_t head[8], node[6], q[8], e[2][6], ev[2][4];
        static _Alignas(16) unsigned char universe[0x40], npc_a[0x40];
        uint64_t (*key)(uint64_t, unsigned *) = join_key;
        join_key = tconn_key;
        memset(head, 0, sizeof(head));
        memset(node, 0, sizeof(node));
        memset(q, 0, sizeof(q));
        memset(e, 0, sizeof(e));
        memset(ev, 0, sizeof(ev));
        uint64_t ru = 0x71ull;
        memcpy(universe + 8, &ru, 8);
        {
            uint64_t qa = (uintptr_t)q;
            memcpy(universe + 0x20, &qa, 8);
        }
        ev[0][0] = ev[1][0] = (uintptr_t)X4P(JOIN_NPC_CREATED_EVENT);
        ev[0][3] = 0x81ull;
        ev[1][3] = 0x91ull;
        const double now = 10.0;
        double t = now;
        /* the session: the universe's tree, e[0] (NPC 0x81) the root with right child e[1] (NPC 0x91), both
         * due at 10 */
        e[0][0] = (uintptr_t)q;
        e[0][2] = (uintptr_t)e[1];
        memcpy(&e[0][4], &t, 8);
        e[0][5] = (uintptr_t)ev[0];
        e[1][0] = (uintptr_t)e[0];
        memcpy(&e[1][4], &t, 8);
        e[1][5] = (uintptr_t)ev[1];
        q[1] = (uintptr_t)e[0];
        q[4] = (uintptr_t)e[0];
        q[5] = 2;
        node[0] = (uintptr_t)head;
        memcpy(&node[4], &t, 8);
        node[5] = (uintptr_t)universe;
        head[0] = (uintptr_t)node;
        head[3] = (uintptr_t)node;
        head[4] = 1;
        uint32_t (*type)(uint32_t) = join_evqt_type;
        join_evqt_type = tj_evqt_type;
        join_tables f;
        memset(&f, 0, sizeof(f));
        join_evq_head_test = (unsigned char *)head;
        join_capture_evqt(&f);
        join_evq_head_test = NULL;
        assert(f.nevqt == 4 && join_evqt_shape(f.evqt, f.nevqt));
        assert(f.evqt[0].portable == 0x100071ull && !f.evqt[0].flags &&
               f.evqt[0].cls == JOIN_NPC_CREATED_EVENT && !f.evqt[0].index);
        assert(f.evqt[1].portable == 0x100071ull && !f.evqt[1].flags && f.evqt[1].index == 1);
        assert(f.evqt[2].portable == 0x100081ull && f.evqt[2].flags == JOIN_EVQT_PAYLOAD &&
               f.evqt[2].cls == JOIN_NPC_CREATED_EVENT && !f.evqt[2].index);
        assert(f.evqt[3].portable == 0x100091ull && f.evqt[3].flags == JOIN_EVQT_PAYLOAD &&
               f.evqt[3].index == 1);
        /* JOIN_EVQT_DIFF (diagnostic): the joiner's queue (the universe's two at 10) against a session whose
         * second is at 11 and whose PAYLOAD records are skipped: one the same, one of the class on each side
         * alone, two JOIN_EVQT_ODD lines */
        {
            static join_evqt_rec dsess[3];
            dsess[0] = f.evqt[0];
            dsess[1] = f.evqt[1];
            dsess[2] = f.evqt[2];
            {
                double later = 11.0;
                memcpy(&dsess[1].time, &later, 8);
            }
            join_tables ds;
            memset(&ds, 0, sizeof(ds));
            ds.evqt = dsess;
            ds.nevqt = 3;
            tj_diff_len = 0;
            tj_diff_lines = 0;
            void (*w)(const char *, int) = join_evqt_diff_write;
            join_evqt_diff_write = tj_diff_write;
            join_evq_head_test = (unsigned char *)head;
            join_evqt_diff_note(&ds);
            join_evq_head_test = NULL;
            join_evqt_diff_write = w;
            char want[96];
            snprintf(want, sizeof(want), " same=1 other=0:0 %x:1:1\r\n", JOIN_NPC_CREATED_EVENT);
            assert(tj_diff_lines == 3 && strstr(tj_diff_buf, "JOIN_EVQT_DIFF session=3 joiner=2") &&
                   strstr(tj_diff_buf, want));
            assert(strstr(tj_diff_buf, "JOIN_EVQT_ODD side=j id=0000000000100071 flags=0") &&
                   strstr(tj_diff_buf, "index=1 time=10.000000") &&
                   strstr(tj_diff_buf, "JOIN_EVQT_ODD side=s id=0000000000100071") &&
                   strstr(tj_diff_buf, "time=11.000000"));
        }
        /* the PAYLOAD records are no source's: the class set and the (source, class) lookup see the
         * universe's only */
        memset(&join_rx, 0, sizeof(join_rx));
        memcpy(&join_rx.t.gate.game, &now, 8);
        static join_evqt_rec sess[3];
        sess[0] = f.evqt[0];
        sess[1] = f.evqt[2];
        sess[1].index = 0;
        sess[2] = f.evqt[3];
        sess[2].portable = 0x2000ull;
        qsort(sess, 3, sizeof(*sess), join_evqt_cmp);
        assert(join_evqt_shape(sess, 3));
        join_rx.t.evqt = sess;
        join_rx.t.nevqt = 3;
        join_bootev_classes();
        assert(join_bootev_nclasses == 1 && join_bootev_class[0] == JOIN_NPC_CREATED_EVENT);
        assert(join_evqt_session_due(0x100071ull, JOIN_NPC_CREATED_EVENT, now) &&
               !join_evqt_session_due(0x100081ull, JOIN_NPC_CREATED_EVENT, now));
        assert(join_npc_payloads(now) == 2 && !join_npc_payloads(now - 1.0));
        assert(join_npc_event_is((unsigned char *)ev[0]) && !join_npc_event_is(npc_a) &&
               !join_npc_event_is(NULL));
        assert(join_npc_event_session((unsigned char *)ev[0], now) &&
               !join_npc_event_session((unsigned char *)ev[1], now)); /* 0x91: not the session's */
        {
            uint64_t keep = ev[1][3];
            ev[1][3] = 0x2000ull;
            assert(!join_npc_event_session((unsigned char *)ev[1], now));
            ev[1][3] = keep;
        } /* a runtime ID is no key */
        /* CBUSY: the queue's ObjectCollidedEvents are counted (none here; then the second event made one) and
         * hold the save */
        {
            join_evq_head_test = (unsigned char *)head;
            assert(!join_collided_events());
            const uint64_t keep = ev[1][0];
            ev[1][0] = (uintptr_t)X4P(JOIN_COLLIDED_EVENT);
            assert(join_collided_events() == 1);
            char why[48] = "-";
            join_pord_collide_tick = 0;
            join_collide_busy_on = 0;
            assert(!join_collide_pending(7, why, sizeof(why)));
            join_collide_busy_on = 1;
            assert(join_collide_pending(7, why, sizeof(why)) && !strcmp(why, "collisions:0/1"));
            join_collide_busy_on = 0;
            join_collide_declined = 0;
            ev[1][0] = keep;
            assert(!join_collided_events());
            join_evq_head_test = NULL;
        }
        /* the repost: two kept NPC events and one of another class; the load's NPC event (0x91) is destroyed,
         * the others go back */
        void (*post)(void *, void *, double, char) = join_evqt_post;
        void (*destroy)(unsigned char *) = join_event_destroy;
        join_evqt_post = tj_repost_post;
        join_event_destroy = tattn_destroy;
        static _Alignas(16) unsigned char other[0x40];
        void *ov = X4P(JOIN_ATTN_EVENT);
        memcpy(other, &ov, 8);
        static join_evqt_rec older[1];
        older[0] = f.evqt[0]; /* an older saver's: the universe's record alone */
        for (int round = 0; round < 3; round++) {
            join_mute_load_npcs_on =
                    round != 1; /* 1: the option off; 2: an older saver (no PAYLOAD records) */
            join_rx.t.evqt = round == 2 ? older : sess;
            join_rx.t.nevqt = round == 2 ? 1u : 3u;
            tj_repost_posts = 0;
            tattn_destroyed = 0;
            join_bootev_reposted = 0;
            join_bootev_items = calloc(3, sizeof(*join_bootev_items));
            join_bootev_n = join_bootev_cap = 3;
            join_bootev_items[0] = (join_bootev_item){universe, (unsigned char *)ev[0], now};
            join_bootev_items[1] = (join_bootev_item){universe, (unsigned char *)ev[1], now};
            join_bootev_items[2] = (join_bootev_item){npc_a, other, now};
            join_bootev_repost();
            if (!round) {
                assert(tj_repost_posts == 2 && tattn_destroyed == 1 && join_npc_dropped == 1 &&
                       join_bootev_reposted == 2);
            } else {
                assert(tj_repost_posts == 3 && !tattn_destroyed && !join_npc_dropped &&
                       join_bootev_reposted == 3);
            }
            {
                char status[8192];
                join_rx.t.evqt = sess;
                join_rx.t.nevqt = 3;
                assert(join_status(status, sizeof(status)) &&
                       strstr(status, round ? " npc_mute=" : " npc_mute=1:"));
                if (!round) {
                    char *at = strstr(status, " npc_mute=1:");
                    assert(at && strstr(at, ":1 ") - at < 40);
                }
            }
        }
        join_mute_load_npcs_on = 0;
        join_npc_dropped = 0;
        join_bootev_reposted = 0;
        join_evqt_post = post;
        join_event_destroy = destroy;
        join_evqt_type = type;
        join_key = key;
        join_tables_free(&f);
        join_rx.t.evqt = NULL;
        join_rx.t.nevqt = 0;
        join_bootev_nclasses = 0;
        memset(&join_rx, 0, sizeof(join_rx));
    }
    /* SHOOT's last shot time: equal, the save's four decimals of the session's (written always), far (a
     * load's reset: shoot_far) */
    {
        const double session = 28.149667, saved = 28.1497, reset = 31.0;
        uint64_t a, b, c;
        memcpy(&a, &session, 8);
        memcpy(&b, &saved, 8);
        memcpy(&c, &reset, 8);
        assert(join_shoot_time_kind(a, a) == 0 && join_shoot_time_kind(b, a) == 1 &&
               join_shoot_time_kind(c, a) == 2);
    }
    printf("join ATTN set: the native change where a write at or over 6 leaves the states apart, its posts destroyed through the swapped sites, the events it queued dropped (the session's kept); ATTN states at any level, settled, on the load list PASS\n");
}
/* ARES: the capture takes both result banks by role through the read selector, the first qword's runtime ID
 * as a portable ID (0 in the bank, a flag when it has none); the write maps it back and puts each role into
 * the joiner's bank of that role. */
static _Alignas(16) unsigned char tares_agent[0x1000];
static uint32_t tares_sel;
static uint32_t tares_selector(void) {
    return tares_sel;
}
static void test_join_ares(void) {
    uint32_t (*selector)(void) = join_read_selector;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_read_selector = tares_selector;
    join_key = tconn_key;
    memset(tares_agent, 0, sizeof(tares_agent));
    for (unsigned b = 0; b < 2; b++) {
        unsigned char *bank = tares_agent + JOIN_ARES_AT + JOIN_ARES_BANK * b;
        uint64_t runtime = b ? 0x91ull : 0;
        for (unsigned k = 8; k < JOIN_ARES_BANK; k++) {
            bank[k] = (unsigned char)(0x10 * b + k);
        }
        memcpy(bank, &runtime, 8);
    }
    /* the session's selector 1: role 0 is bank 1 (runtime 0x91 -> portable 0x100091), role 1 bank 0 (no ID)
     */
    join_tables t;
    memset(&t, 0, sizeof(t));
    tares_sel = 1;
    join_ares_capn = 0;
    assert(join_ares_push(&t, tares_agent, 0x100081ull) && t.nares == 1);
    const join_ares_rec *r = &t.ares[0];
    uint64_t w0;
    memcpy(&w0, r->bank[0], 8);
    assert(r->portable == 0x100081ull && r->ref[0] == 0x100091ull && !r->ref[1] && !r->flags && !w0 &&
           r->bank[0][8] == 0x18 && r->bank[1][8] == 0x08);
    tares_sel = 2;
    assert(join_ares_push(&t, tares_agent, 0x100082ull) && t.nares == 1); /* no selector: nothing */
    /* the joiner's selector 0: role 0 goes into bank 0 with the joiner's runtime of 0x100091 (0x91), role 1
     * into bank 1 */
    join_id_rec ids[2] = {{0x81ull, 0x100081ull, 0, 0}, {0x91ull, 0x100091ull, 0, 0}};
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 2;
    static _Alignas(16) unsigned char joiner[0x1000];
    memset(joiner, 0, sizeof(joiner));
    assert(join_ares_write(joiner, r, &mine, 0) == 1);
    {
        uint64_t id0, id1;
        memcpy(&id0, joiner + JOIN_ARES_AT, 8);
        memcpy(&id1, joiner + JOIN_ARES_AT + JOIN_ARES_BANK, 8);
        assert(id0 == 0x91ull && !id1 && joiner[JOIN_ARES_AT + 8] == 0x18 &&
               joiner[JOIN_ARES_AT + JOIN_ARES_BANK + 8] == 0x08);
    }
    assert(join_ares_write(joiner, r, &mine, 0) == 0); /* again: equal */
    join_ares_rec u = *r;
    u.ref[0] = 0x100099ull;
    assert(join_ares_write(joiner, &u, &mine, 0) == -1); /* an ID the joiner lacks */
    u = *r;
    u.flags = JOIN_ARES_UNMAPPED1;
    assert(join_ares_write(joiner, &u, &mine, 0) == -1);
    {
        char status[8192];
        join_ares_on = 1;
        join_ares_written = 1;
        join_ares_unmapped = 2;
        assert(join_status(status, sizeof(status)) && strstr(status, " ares=1:1:0:0:2 ") &&
               !strstr(status, " join_bp="));
        join_ares_on = 0;
        join_ares_written = join_ares_unmapped = 0;
    }
    free(t.ares);
    join_read_selector = selector;
    join_key = key;
    printf("join ARES: both Agent result banks by role through the read selector, their first qword's ID as a portable, written back by role PASS\n");
}
/* UNDK: a steering model's active undocking behaviour, +0x10 .. +0xd7 with its ID as a portable and its two
 * embedded vtables as RVAs */
static struct {
    _Alignas(16) unsigned char agent[0x1000];
    _Alignas(16) unsigned char model[0x100];
    _Alignas(16) unsigned char beh[0xe0];
    unsigned char *obj[1];
} tundk;
static void *tundk_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81u ? tundk.obj[0] : NULL;
}
static void test_join_undk(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_key = tconn_key;
    memset(tundk.beh, 0, sizeof(tundk.beh));
    {
        uintptr_t v = (uintptr_t)X4P(JOIN_UNDK_VTABLE);
        memcpy(tundk.beh, &v, 8);
    }
    for (unsigned k = JOIN_UNDK_FROM; k < JOIN_UNDK_FROM + JOIN_UNDK_BYTES; k++) {
        tundk.beh[k] = (unsigned char)k;
    }
    {
        uint64_t id = 0x91ull;
        memcpy(tundk.beh + 0x18, &id, 8);
        uintptr_t a = (uintptr_t)X4P(0x2c4e100u), b = (uintptr_t)X4P(0x2c4e200u);
        memcpy(tundk.beh + 0x38, &a, 8);
        memcpy(tundk.beh + 0x98, &b, 8);
        uintptr_t heap = 0x7ff012345678ull;
        memcpy(tundk.beh + 0xd8, &heap, 8);
    }
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_undk_capn = 0;
    assert(join_undk_push(&t, tundk.beh, 0x100081ull, 0) && t.nundk == 1);
    const join_undk_rec *r = &t.undk[0];
    uint64_t q[3];
    memcpy(&q[0], r->state + 8, 8);
    memcpy(&q[1], r->state + 0x38 - JOIN_UNDK_FROM, 8);
    memcpy(&q[2], r->state + 0x98 - JOIN_UNDK_FROM, 8);
    assert(r->portable == 0x100081ull && r->ref == 0x100091ull && !r->flags && !q[0] && q[1] == 0x2c4e100u &&
           q[2] == 0x2c4e200u && r->state[0] == 0x10 && r->state[0x30] == 0x40);
    /* the joiner: a freshly constructed behaviour of the class under the Agent's steering model */
    unsigned char session_state[JOIN_UNDK_BYTES];
    memcpy(session_state, tundk.beh + JOIN_UNDK_FROM, sizeof(session_state));
    memset(tundk.beh + JOIN_UNDK_FROM, 0, 0xd8u - JOIN_UNDK_FROM);
    join_id_rec ids[2] = {{0x81ull, 0x100081ull, 0, 0}, {0x91ull, 0x100091ull, 0, 0}};
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 2;
    s.version = 13;
    s.undk = t.undk;
    s.nundk = 1;
    assert(join_undk_write(tundk.beh, r, &mine) == 1 &&
           !memcmp(tundk.beh + JOIN_UNDK_FROM, session_state, sizeof(session_state)));
    {
        uintptr_t heap;
        memcpy(&heap, tundk.beh + 0xd8, 8);
        assert(heap == 0x7ff012345678ull);
    } /* +0xd8 stays the joiner's */
    assert(join_undk_write(tundk.beh, r, &mine) == 0); /* again: equal */
    { /* +0x98 a float pair (copied raw), +0x38 a heap pointer (the joiner's kept) */
        uint64_t f = 0xbf80000000000000ull, h = 0x7ff012345000ull;
        memcpy(tundk.beh + 0x98, &f, 8);
        memcpy(tundk.beh + 0x38, &h, 8);
        join_tables t2;
        memset(&t2, 0, sizeof(t2));
        join_undk_capn = 0;
        assert(join_undk_push(&t2, tundk.beh, 0x100081ull, 0) && t2.nundk == 1 &&
               t2.undk[0].flags == (JOIN_UNDK_HEAP | (JOIN_UNDK_RAW << 1)));
        uint64_t own38 = 0x7ff0aaaa0000ull, z = 0, g38 = 0, g98 = 0;
        memcpy(tundk.beh + 0x38, &own38, 8);
        memcpy(tundk.beh + 0x98, &z, 8);
        assert(join_undk_write(tundk.beh, &t2.undk[0], &mine) == 1);
        memcpy(&g38, tundk.beh + 0x38, 8);
        memcpy(&g98, tundk.beh + 0x98, 8);
        assert(g38 == own38 && g98 == f);
        free(t2.undk);
        join_undk_capn = 0;
        uint64_t small = 0xc6e51f80ull;
        memcpy(tundk.beh + 0x38, &small, 8);
        memcpy(tundk.beh + 0x98, &z, 8); /* a float over a zero high word: raw */
        join_tables t3;
        memset(&t3, 0, sizeof(t3));
        assert(join_undk_push(&t3, tundk.beh, 0x100081ull, 0) && t3.nundk == 1 &&
               (t3.undk[0].flags & (JOIN_UNDK_RAW | JOIN_UNDK_HEAP)) == JOIN_UNDK_RAW);
        free(t3.undk);
        join_undk_capn = 0;
    }
    join_undk_rec u = *r;
    u.ref = 0x100099ull;
    assert(join_undk_write(tundk.beh, &u, &mine) == -1); /* an ID the joiner lacks */
    u = *r;
    u.flags = 1;
    assert(join_undk_write(tundk.beh, &u, &mine) == -1);
    /* the admission: off writes nothing; on, an Agent without the model counts missing */
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tundk_find;
    join_world_map = tundk.obj;
    tundk.obj[0] = tundk.agent;
    join_undk_on = 0;
    join_admit_undk(&s, &mine);
    assert(!join_undk_written && !join_undk_missing);
    join_undk_on = 1;
    join_admit_undk(&s, &mine);
    assert(!join_undk_written && join_undk_missing == 1);
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " undk=1:0:0:1:0 "));
    }
    /* DockPathBehaviour carries the common prefix only. The last eight record bytes stay zero. */
    {
        static _Alignas(16) unsigned char dock[0xe0];
        const uintptr_t vt = (uintptr_t)X4P(JOIN_DOCKP_VTABLE);
        memset(dock, 0, sizeof(dock));
        memcpy(dock, &vt, 8);
        for (unsigned k = JOIN_UNDK_FROM; k < sizeof(dock); k++) {
            dock[k] = (unsigned char)(k ^ 0x5a);
        }
        memset(dock + 0x18, 0, 8);
        memset(dock + 0x38, 0, 8);
        memset(dock + 0x98, 0, 8);
        join_tables td = {0};
        join_undk_capn = 0;
        assert(join_undk_push(&td, dock, 0x100081ull, 1) && td.nundk == 1);
        assert((td.undk[0].flags & JOIN_UNDK_DOCK) && !td.undk[0].ref);
        for (unsigned k = JOIN_DOCKP_BYTES; k < JOIN_UNDK_BYTES; ++k) {
            assert(!td.undk[0].state[k]);
        }
        unsigned char want[sizeof(dock)];
        memcpy(want, dock, sizeof(want));
        memset(dock + JOIN_UNDK_FROM, 0, JOIN_DOCKP_BYTES);
        dock[0xd0] = 0x77;
        assert(join_undk_write(dock, &td.undk[0], &mine) == 1);
        assert(!memcmp(dock + JOIN_UNDK_FROM, want + JOIN_UNDK_FROM, JOIN_DOCKP_BYTES));
        assert(dock[0xd0] == 0x77 && join_undk_write(dock, &td.undk[0], &mine) == 0);
        td.version = 13;
        join_dockp_on = 0;
        join_undk_on = 1;
        join_admit_undk(&td, &mine);
        assert(!join_dockp_missing && !join_undk_missing);
        join_dockp_on = 1;
        join_undk_on = 0;
        join_admit_undk(&td, &mine);
        assert(join_dockp_missing == 1 && !join_undk_missing);
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " dockp=1:0:0:1:0 "));
        join_dockp_missing = 0;
        free(td.undk);
        join_undk_capn = 0;

        /* Synthetic class keys, in first-seen order. Both carried path classes are omitted. */
        memset(join_steer_other_cls, 0, sizeof(join_steer_other_cls));
        char cls[200];
        join_steer_other_text(cls, sizeof(cls));
        assert(!strcmp(cls, "-"));
        join_steer_other_note(0x1a51a98u);
        join_steer_other_note(JOIN_DOCKP_VTABLE);
        join_steer_other_note(0x1a51a98u);
        join_steer_other_note(0x1a4e180u);
        join_steer_other_note(JOIN_UNDK_VTABLE);
        join_steer_other_text(cls, sizeof(cls));
        assert(!strcmp(cls, "1a51a98:2,1a4e180:1"));
        assert(join_status(status, sizeof(status)) && strstr(status, " steer_classes=1a51a98:2,1a4e180:1 "));
        memset(join_steer_other_cls, 0, sizeof(join_steer_other_cls));
    }
    join_undk_on = 0;
    join_undk_missing = 0;
    join_world_find = find;
    join_world_map = map;
    free(t.undk);
    join_key = key;
    printf("join UNDK: a steering model's undocking behaviour, its ID as a portable and embedded vtables as RVAs, written back, equal, "
           "unmapped and missing, DOCKP uses only the shared prefix PASS\n");
}
/* VIEWM: the saver takes the motion of both view blocks (the current view first) where one is not zero; the
 * joiner writes each record's into its views, zeros its own motion where the session had none, keeps the
 * poses; off: no records, nothing written. */
/* A join into a running fight: how far the guns' aim at a ship is off follows the ship's evasion, which X4's save
 * leaves out and a load starts over. The joiner must hold the session's value and time for every ship somebody
 * has aimed at, or its guns shoot elsewhere than everybody else's for as long as the value runs down. */
static _Alignas(16) unsigned char tevade_host[3][0xb40], tevade_mine[3][0xb40], tevade_worker[0x7000];
static unsigned char (*tevade_side)[0xb40];
static void *tevade_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x401u && runtime <= 0x403u ? tevade_side[runtime - 0x401u] : NULL;
}
static void tevade_set(unsigned char *object, uint32_t vtable, float value, double at) {
    void *vt = X4P(vtable);
    memcpy(object, &vt, 8);
    memcpy(object + JOIN_EVADE_VALUE, &value, 4);
    memcpy(object + JOIN_EVADE_AT, &at, 8);
}
static void test_join_evasion(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *worker = join_grav_worker_test;
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    memset(tevade_host, 0, sizeof(tevade_host));
    memset(tevade_mine, 0, sizeof(tevade_mine));
    for (unsigned i = 0; i < 3; i++) {
        ids[i].runtime = 0x401u + i;
        ids[i].portable = 0x41u + i;
        memcpy(tevade_host[i] + 8, &ids[i].runtime, 8); /* an object whose own ID is another is not found */
        memcpy(tevade_mine[i] + 8, &ids[i].runtime, 8);
        /* the load's start on the joiner: 1.0, never aimed at */
        tevade_set(tevade_mine[i], i == 2 ? 0x2b43330u : 0x2b7feb8u, 1.0f, -1.0);
    }
    /* the session: 0x41 under fire (with an attack time the save cannot hold), 0x42 never aimed at, 0x43 a
     * destructible that is no ship, whose bytes there mean something else */
    tevade_set(tevade_host[0], 0x2b7feb8u, 5.25f, 1234.0625);
    tevade_set(tevade_host[1], 0x2b7feb8u, 1.0f, -1.0);
    tevade_set(tevade_host[2], 0x2b43330u, 3.0f, 77.0);
    const double hit = 1234.03333333;
    memcpy(tevade_host[0] + JOIN_ATTK_TIMES, &hit, 8);
    join_world_find = tevade_find;
    join_world_map = tevade_host;
    tevade_side = tevade_host;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 3;
    join_capture_attk(&t);
    assert(t.nattk == 2 && t.attk[0].portable == 0x41 && !t.attk[0].pad && t.attk[1].portable == 0x41 &&
           t.attk[1].pad == JOIN_ATTK_EVASION);
    /* the joiner, freshly loaded, before its first step */
    join_world_map = tevade_mine;
    tevade_side = tevade_mine;
    memset(tevade_worker, 0, sizeof(tevade_worker));
    void *vt = X4P(JOIN_GRAV_WORKER_VT);
    memcpy(tevade_worker, &vt, 8);
    join_grav_worker_test = tevade_worker;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 3;
    t.version = 13;
    assert(join_admit_grav(&t, &mine));
    for (unsigned i = 0; i < 2; i++) {
        assert(!memcmp(tevade_mine[i] + JOIN_EVADE_VALUE, tevade_host[i] + JOIN_EVADE_VALUE, 12));
    }
    float other;
    memcpy(&other, tevade_mine[2] + JOIN_EVADE_VALUE, 4);
    assert(other == 1.0f); /* no ship: its bytes stay its own */
    free(t.attk);
    join_grav_worker_test = worker;
    join_world_find = find;
    join_world_map = map;
}

/* A join into a running fight: a gun that may fire at any part of a big ship keeps the part it chose, and a big
 * ship's gun its aim point beside the middle of its target. X4's save has neither. Without them the joiner's guns
 * aim elsewhere than everybody else's: six fired in its first step that were silent in the session (p1-3-01, 24
 * Dec). 0x501 chose the part 0x506; 0x502 is a big ship's gun; 0x503 has chosen nothing; 0x504 chose a part the
 * joiner does not have; 0x505 has a controller of another class. */
static _Alignas(16) unsigned char tgun_obj[2][7][0x360], tgun_ctl[2][5][0xd0], tgun_worker[0x7000];
static unsigned tgun_side;
static void *tgun_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime < 0x501u || runtime > 0x507u || (tgun_side && runtime == 0x507u)
                   ? NULL
                   : tgun_obj[tgun_side][runtime - 0x501u];
}
static uint64_t tgun_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime >= 0x501u && runtime <= 0x507u ? runtime - 0x4c0u : 0; /* 0x41 to 0x47 */
}
static void test_join_gun_choice(void) {
    static const uint32_t weapon[5] = {0x2b68278u, 0x2b5fce8u, 0x2b68278u, 0x2b68278u, 0x2b68278u};
    static const uint32_t ctl[5] = {0x2b7cdf8u, 0x2b7d088u, 0x2b7cdf8u, 0x2b7cdf8u, 0x2b7fcc0u};
    static const float aim[4] = {12.5f, -3.0f, 40.25f, 0.0f};
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *worker = join_grav_worker_test;
    static join_id_rec ids[7];
    memset(ids, 0, sizeof(ids));
    memset(tgun_obj, 0, sizeof(tgun_obj));
    memset(tgun_ctl, 0, sizeof(tgun_ctl));
    for (unsigned i = 0; i < 7u; i++) {
        ids[i].runtime = 0x501u + i;
        ids[i].portable = 0x41u + i;
        for (unsigned side = 0; side < 2u; side++) {
            unsigned char *o = tgun_obj[side][i], *c = i < 5u ? tgun_ctl[side][i] : NULL;
            const LONG count = 3, state = 1;
            void *vt = X4P(i < 5u ? weapon[i] : 0x2b43330u);
            memcpy(o, &vt, 8);
            memcpy(o + 8, &ids[i].runtime, 8);
            memcpy(o + JOIN_REF_COUNT, &count, 4);
            memcpy(o + JOIN_REF_STATE, &state, 4);
            if (c) {
                vt = X4P(ctl[i]);
                memcpy(c, &vt, 8);
                memcpy(o + 0x318, &c, 8);
            }
        }
    }
    unsigned char *part = tgun_obj[0][5], *gone = tgun_obj[0][6];
    memcpy(tgun_ctl[0][0] + JOIN_GUN_CHOSEN, &part, 8);
    memcpy(tgun_ctl[0][1] + JOIN_GUN_AIM, aim, 16);
    memcpy(tgun_ctl[0][3] + JOIN_GUN_CHOSEN, &gone, 8);
    memcpy(tgun_ctl[0][4] + JOIN_GUN_AIM, aim, 16); /* what another class keeps there is not carried */
    join_key = tgun_key;
    join_world_find = tgun_find;
    join_world_map = tgun_obj;
    tgun_side = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 7;
    join_capture_attk(&t);
    assert(t.nattk == 9 && !join_gun_unkeyed); /* and for each of the five what its next shot waits for */
    assert(t.attk[0].portable == 0x41 && t.attk[0].pad == JOIN_ATTK_TARGET && t.attk[0].attacker == 0x46);
    assert(t.attk[2].portable == 0x42 && t.attk[2].pad == JOIN_ATTK_AIM && !t.attk[2].attacker &&
           !memcmp(t.attk[2].times, aim, 16));
    assert(t.attk[4].portable == 0x43 && t.attk[4].pad == JOIN_ATTK_TARGET && !t.attk[4].attacker);
    assert(t.attk[6].portable == 0x44 && t.attk[6].attacker == 0x47);
    assert(t.attk[7].pad == JOIN_ATTK_LOAD && t.attk[8].portable == 0x45 && t.attk[8].pad == JOIN_ATTK_LOAD);
    /* a chosen target no key names is counted and not carried */
    {
        const uint64_t nobody = 0x5ff;
        join_tables u;
        memset(&u, 0, sizeof(u));
        u.ids = ids;
        u.nids = 7;
        memcpy(gone + 8, &nobody, 8);
        join_capture_attk(&u);
        assert(u.nattk == 8 && join_gun_unkeyed == 1);
        free(u.attk);
        memcpy(gone + 8, &ids[6].runtime, 8);
    }
    /* the joiner, freshly loaded, before its first step: nothing chosen, except that 0x503 holds a target the
     * session's gun does not have */
    tgun_side = 1;
    unsigned char *mine_part = tgun_obj[1][5], *now = NULL;
    memcpy(tgun_ctl[1][2] + JOIN_GUN_CHOSEN, &mine_part, 8);
    memset(tgun_worker, 0, sizeof(tgun_worker));
    void *vt = X4P(JOIN_GRAV_WORKER_VT);
    memcpy(tgun_worker, &vt, 8);
    join_grav_worker_test = tgun_worker;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 7;
    t.version = 13;
    for (unsigned pass = 0; pass < 2u; pass++) { /* again: nothing left to write */
        LONG count = 0, state = 0;
        assert(join_admit_grav(&t, &mine));
        assert(join_gun_target == (pass ? 0u : 2u) && join_gun_target_missing == 1);
        assert(join_gun_aim == (pass ? 0u : 1u) && !join_gun_aim_missing);
        memcpy(&now, tgun_ctl[1][0] + JOIN_GUN_CHOSEN, 8);
        assert(now == mine_part);
        memcpy(&now, tgun_ctl[1][2] + JOIN_GUN_CHOSEN, 8);
        assert(!now);
        memcpy(&now, tgun_ctl[1][3] + JOIN_GUN_CHOSEN, 8);
        assert(!now);
        assert(!memcmp(tgun_ctl[1][1] + JOIN_GUN_AIM, aim, 16));
        /* one reference taken by 0x501's gun, one given back by 0x503's */
        memcpy(&count, mine_part + JOIN_REF_COUNT, 4);
        memcpy(&state, mine_part + JOIN_REF_STATE, 4);
        assert(count == 3 && state == 2);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " guns=0:1:0:0:1 "));
    }
    free(t.attk);
    join_grav_worker_test = worker;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
}

/* A join into a running fight: a gun with several barrels fires from them in turn, and X4's save does not say whose
 * turn it is; nor that a gun has already said it aims. Without them the first shot of a joiner's gun left from another
 * barrel, half a metre beside the session's, and its aim went another way (lj-fight3a, 24 Dec). 0x701 fired from its
 * second barrel and aims; 0x702 only aims; 0x703 did neither, but the joiner's fired in the load; 0x704 is no gun and
 * keeps something else there; 0x705 holds a number no barrel has. And a gun that has lost its target just before turns its
 * joints back in every step (C63, 25 Dec): 0x701's joints and 0x702's do at the session, 0x703's only at the joiner. */
static _Alignas(16) unsigned char tbar_obj[2][5][0x360], tbar_worker[0x7000];
static _Alignas(16) unsigned char tbar_anim[2][3][0x80], tbar_skel[2][3][0x40];
static unsigned tbar_side;
static void *tbar_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x701u && runtime <= 0x705u ? tbar_obj[tbar_side][runtime - 0x701u] : NULL;
}
static void tbar_set(unsigned char *o, uint64_t last, uint64_t next, unsigned char aims) {
    memcpy(o + JOIN_GUN_BARREL, &last, 8);
    memcpy(o + JOIN_GUN_BARREL + 8, &next, 8);
    o[JOIN_GUN_AIMING] = aims;
}
static int tbar_is(const unsigned char *o, uint64_t last, uint64_t next, unsigned char aims) {
    return !memcmp(o + JOIN_GUN_BARREL, &last, 8) && !memcmp(o + JOIN_GUN_BARREL + 8, &next, 8) &&
           o[JOIN_GUN_AIMING] == aims;
}
static void tbar_head(unsigned char *object, uint32_t rva) {
    void *const vt = X4P(rva);
    memcpy(object, &vt, 8);
}
/* The five things of the gun tests, on both sides, and their IDs: the fourth is no gun. */
static void tbar_things(join_id_rec *ids) {
    static const uint32_t vts[5] = {0x2b6e910u, 0x2b68278u, 0x2b6e910u, 0x2b43330u, 0x2b6e910u};
    memset(ids, 0, 5u * sizeof(*ids));
    memset(tbar_obj, 0, sizeof(tbar_obj));
    for (unsigned i = 0; i < 5u; i++) {
        ids[i].runtime = 0x701u + i;
        ids[i].portable = 0x41u + i;
        for (unsigned side = 0; side < 2u; side++) {
            tbar_head(tbar_obj[side][i], vts[i]);
            memcpy(tbar_obj[side][i] + 8, &ids[i].runtime, 8);
        }
    }
}
/* The joiner, freshly loaded, before its first step. */
static void tbar_joins(void) {
    tbar_side = 1;
    unsigned char *const vt = X4P(JOIN_GRAV_WORKER_VT);
    memset(tbar_worker, 0, sizeof(tbar_worker));
    memcpy(tbar_worker, &vt, 8);
    join_grav_worker_test = tbar_worker;
}
static void test_join_gun_barrel(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *worker = join_grav_worker_test;
    static join_id_rec ids[5];
    tbar_things(ids);
    for (unsigned i = 0; i < 3u; i++) {
        for (unsigned side = 0; side < 2u; side++) {
            unsigned char *const a = tbar_anim[side][i], *const k = tbar_skel[side][i];
            memcpy(tbar_obj[side][i] + 0x208, &a, 8);
            memcpy(a + 0x48, &k, 8);
            k[8] = side ? i != 2u : i == 2u; /* in place: 0x703's at the session, the other two's at the joiner */
        }
    }
    tbar_set(tbar_obj[0][0], 0, 1, 1);
    tbar_set(tbar_obj[0][1], 0, 0, 1);
    tbar_set(tbar_obj[0][3], 7, 7, 7);
    tbar_set(tbar_obj[0][4], 0, JOIN_GUN_BARRELS, 0);
    tbar_set(tbar_obj[1][2], 1, 2, 1);
    tbar_set(tbar_obj[1][3], 9, 9, 9);
    join_world_find = tbar_find;
    join_world_map = tbar_obj;
    tbar_side = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 5;
    join_capture_attk(&t);
    assert(t.nattk == 2 && join_barrel_refused == 1);
    assert(t.attk[0].portable == 0x41 && t.attk[0].pad == JOIN_ATTK_BARREL && !t.attk[0].times[0] &&
           t.attk[0].times[1] == 1 && t.attk[0].times[2] == 3 && !t.attk[0].attacker && !t.attk[0].method);
    assert(t.attk[1].portable == 0x42 && !t.attk[1].times[0] && !t.attk[1].times[1] && t.attk[1].times[2] == 3);
    /* the joiner, freshly loaded, before its first step */
    tbar_joins();
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 5;
    t.version = 13;
    assert(join_admit_grav(&t, &mine));
    assert(join_barrel_written == 2 && !join_barrel_missing);
    assert(tbar_is(tbar_obj[1][0], 0, 1, 1) && tbar_is(tbar_obj[1][1], 0, 0, 1));
    assert(tbar_is(tbar_obj[1][2], 0, 0, 0)); /* the load's own shot is no part of the session */
    assert(!tbar_skel[1][0][8] && !tbar_skel[1][1][8] && tbar_skel[1][2][8] == 1); /* as the session's */
    assert(tbar_is(tbar_obj[1][3], 9, 9, 9)); /* no gun: its bytes stay its own */
    {
        char status[8192];
        join_attk_rec row = t.attk[0];
        join_tables u = t;
        row.portable = 0x44; /* no gun here */
        u.attk = &row;
        u.nattk = 1;
        assert(join_admit_grav(&u, &mine) && !join_barrel_written && join_barrel_missing == 1);
        assert(tbar_is(tbar_obj[1][0], 0, 0, 0) && tbar_is(tbar_obj[1][3], 9, 9, 9));
        assert(join_status(status, sizeof(status)) && strstr(status, " barrel=0:1:1 "));
    }
    free(t.attk);
    join_grav_worker_test = worker;
    join_world_find = find;
    join_world_map = map;
}

/* A join while missiles fly (C70, 25 Dec, reading): X4 works out whether they are enough for a ship only when one joins or
 * leaves its list, a load once more with the save's hull and shield. 0x801 has two on the way and enough of them, 0x802 one
 * and not enough, 0x803 none; 0x804 is no ship. The joiner's load says the opposite for the first two. */
static _Alignas(16) unsigned char tmis_obj[2][4][0xc00], tmis_worker[0x7000];
static unsigned tmis_side;
static void *tmis_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime < 0x801u || runtime > 0x804u ? NULL : tmis_obj[tmis_side][runtime - 0x801u];
}
static void test_join_missiles(void) {
    static const uint32_t vts[4] = {0x2b99a88u, 0x2b764d8u, 0x2b7d738u, 0x2b43330u};
    static const unsigned char enough[2][4] = {{1, 0, 0, 1}, {0, 1, 0, 0}};
    static const unsigned count[4] = {2, 1, 0, 3};
    static uint64_t list[3] = {0x901, 0x902, 0x903};
    static const double never = -1.0;
    static join_id_rec ids[4];
    join_find_fn find = join_world_find;
    void *map = join_world_map, *vt;
    unsigned char *worker = join_grav_worker_test;
    memset(ids, 0, sizeof(ids));
    memset(tmis_obj, 0, sizeof(tmis_obj));
    for (unsigned side = 0; side < 2u; side++) {
        for (unsigned i = 0; i < 4u; i++) {
            unsigned char *const o = tmis_obj[side][i];
            uint64_t *const range[2] = {list, list + count[i]};
            ids[i].runtime = 0x801u + i;
            ids[i].portable = 0x51u + i;
            vt = X4P(vts[i]);
            memcpy(o, &vt, 8);
            memcpy(o + 8, &ids[i].runtime, 8);
            memcpy(o + JOIN_EVADE_AT, &never, 8);
            memcpy(o + JOIN_MISSILES_LIST, range, 16);
            o[JOIN_MISSILES_ENOUGH] = enough[side][i];
        }
    }
    join_world_find = tmis_find;
    join_world_map = tmis_obj;
    tmis_side = 0;
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 4;
    join_capture_attk(&t);
    assert(t.nattk == 2);
    for (unsigned i = 0; i < 2u; i++) {
        assert(t.attk[i].portable == 0x51u + i && t.attk[i].pad == JOIN_ATTK_MISSILES);
        assert(t.attk[i].times[0] == count[i] && t.attk[i].times[1] == enough[0][i]);
    }
    tmis_side = 1;
    memset(tmis_worker, 0, sizeof(tmis_worker));
    vt = X4P(JOIN_GRAV_WORKER_VT);
    memcpy(tmis_worker, &vt, 8);
    join_grav_worker_test = tmis_worker;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 4;
    t.version = 13;
    for (unsigned pass = 0; pass < 2u; pass++) { /* again: nothing left to write */
        assert(join_admit_grav(&t, &mine));
        assert(join_missiles_written == (pass ? 0u : 2u) && join_missiles_equal == (pass ? 2u : 0u));
        assert(!join_missiles_missing && !join_missiles_unlike && join_missiles_here == 2);
        for (unsigned i = 0; i < 4u; i++) {
            assert(tmis_obj[1][i][JOIN_MISSILES_ENOUGH] == enough[i < 2u ? 0 : 1][i]);
        }
    }
    { /* one missile less on the way here: said */
        uint64_t *const end = list + 1;
        char status[8192];
        memcpy(tmis_obj[1][0] + JOIN_MISSILES_LIST + 8, &end, 8);
        assert(join_admit_grav(&t, &mine) && join_missiles_unlike == 1);
        assert(join_status(status, sizeof(status)) && strstr(status, " missiles=0:2:0:1:2 "));
    }
    free(t.attk);
    join_grav_worker_test = worker;
    join_world_find = find;
    join_world_map = map;
}

/* A join into a running fight (C67, 25 Dec): X4's load starts some engaged guns over, with a full magazine and their aim at
 * nothing, and the joiner had fewer hits soon after. 0x701 aims and has 3 shots left, 0x702 charges and has no magazine;
 * 0x703 fired lately and has no controller; 0x704 is no gun; 0x705 never fired. The joiner's 0x701 was started over,
 * its 0x702 is as the session's, its 0x703 has a full magazine. */
static void test_join_gun_load(void) {
    static _Alignas(16) unsigned char ctl[2][2][0xa0];
    static join_id_rec ids[5];
    static const double never = -1.0, fired = 90.0, since[2] = {95.5, 100.0}, charge = 99.25;
    static const float aim[2] = {0.75f, 0.0f};
    static const int32_t left[2][5] = {{3, -1, 2, 9, 5}, {8, -1, 8, 7, 5}};
    join_find_fn find = join_world_find;
    void *map = join_world_map, *vt;
    unsigned char *worker = join_grav_worker_test;
    tbar_things(ids);
    memset(ctl, 0, sizeof(ctl));
    for (unsigned side = 0; side < 2u; side++) {
        for (unsigned i = 0; i < 5u; i++) {
            unsigned char *const o = tbar_obj[side][i], *const c = i < 2u ? ctl[side][i] : NULL;
            memcpy(o + JOIN_GUN_LEFT, &left[side][i], 4);
            memcpy(o + JOIN_SHOOT_LASTSHOT, i == 4u ? &never : &fired, 8);
            memcpy(o + JOIN_SHOOT_CTL, &c, 8);
            if (c) {
                vt = X4P(join_shoot_ctl_vt[0]);
                memcpy(c, &vt, 8);
                memcpy(c + JOIN_GUN_AIMED, &aim[i ? 1u : side], 4);
                memcpy(c + JOIN_GUN_AIMED_SINCE, &since[i ? 1u : side], 8);
                memcpy(c + JOIN_GUN_CHARGE_SINCE, i ? &charge : &never, 8);
                c[JOIN_GUN_CHARGED] = i == 1u;
            }
        }
    }
    join_world_find = tbar_find;
    join_world_map = tbar_obj;
    tbar_side = 0;
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 5;
    join_capture_attk(&t);
    assert(t.nattk == 3);
    for (unsigned i = 0; i < 3u; i++) {
        assert(t.attk[i].portable == 0x41u + i && t.attk[i].pad == JOIN_ATTK_LOAD && !t.attk[i].attacker);
        assert((int32_t)(t.attk[i].times[2] >> 32) == left[0][i]);
    }
    assert(t.attk[0].method == JOIN_GUN_LOAD_CTL && t.attk[1].method == (JOIN_GUN_LOAD_CTL | JOIN_GUN_LOAD_CHARGED));
    assert(!t.attk[2].method && !t.attk[2].times[0] && !t.attk[2].times[1] && !(uint32_t)t.attk[2].times[2]);
    tbar_joins();
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 5;
    t.version = 13;
    assert(join_admit_grav(&t, &mine));
    assert(join_guns.load.written == 2 && join_guns.load.equal == 1 && !join_guns.load.missing);
    for (unsigned i = 0; i < 5u; i++) {
        assert(!memcmp(tbar_obj[1][i] + JOIN_GUN_LEFT, &left[i < 3u ? 0 : 1][i], 4)); /* no gun, never fired: its own */
    }
    assert(!memcmp(ctl[1][0] + JOIN_GUN_AIMED, ctl[0][0] + JOIN_GUN_AIMED, 0x10) &&
           !memcmp(ctl[1][0] + JOIN_GUN_CHARGE_SINCE, ctl[0][0] + JOIN_GUN_CHARGE_SINCE, 9));
    { /* no controller here: nothing of the gun is taken, and it is said */
        void *const none = NULL;
        char status[8192];
        memcpy(tbar_obj[1][0] + JOIN_SHOOT_CTL, &none, 8);
        memcpy(tbar_obj[1][0] + JOIN_GUN_LEFT, &left[1][0], 4);
        assert(join_admit_grav(&t, &mine) && join_guns.load.missing == 1 && join_guns.load.equal == 2);
        assert(!memcmp(tbar_obj[1][0] + JOIN_GUN_LEFT, &left[1][0], 4));
        assert(join_status(status, sizeof(status)) && strstr(status, " gun_load=0:2:1 "));
    }
    free(t.attk);
    join_grav_worker_test = worker;
    join_world_find = find;
    join_world_map = map;
}

/* A join into a battle (25 Dec): a gun that begins to fire while the joiner loads has another heat than the
 * host's. The first is warm and fires, the second is cold and has a controller, the third is cold and has
 * none (not told), the fourth is no gun, the fifth is too hot. At the joiner the first is hotter, the
 * second warm and firing, the fifth knows no heat; the third began to fire while it loaded, which no row
 * says: it is cold afterwards. */
typedef struct {
    double since, until;
    int32_t value;
    unsigned char fires, mark;
} theat_gun;
static const theat_gun theat_guns[2][5] = {{{95.5, -1.0, 5179, 1, 0},
                                            {80.0, -1.0, 0, 0, 0},
                                            {70.0, -1.0, 0, 0, 0},
                                            {90.0, 7.0, 3, 1, 0},
                                            {99.0, 104.5, 9000, 0, 1}},
                                           {{100.0, -1.0, 6394, 1, 0},
                                            {100.0, -1.0, 1300, 1, 0},
                                            {70.0, 103.0, 9100, 1, 1},
                                            {91.0, 8.0, 4, 0, 0},
                                            {99.0, -1.0, 9000, 0, 0}}};
/* The gun `o` as `g` says, its controller (NULL: none) and its heat (NULL: it knows none). */
static void theat_make(unsigned char *o, const theat_gun *g, const unsigned char *ctl, unsigned char *heat) {
    static const double never = -1.0;
    static const int32_t no_magazine = -1;
    memcpy(o + JOIN_GUN_LEFT, &no_magazine, 4);
    memcpy(o + JOIN_SHOOT_LASTSHOT, &never, 8);
    memcpy(o + JOIN_SHOOT_CTL, &ctl, 8);
    memcpy(o + X4_OFF_WEAPON_HEAT, &heat, 8);
    o[X4_OFF_WEAPON_FIRES] = g->fires;
    o[X4_OFF_WEAPON_FIRES_MARK] = g->mark;
    if (heat) {
        memcpy(heat + X4_OFF_WEAPON_HEAT_VALUE, &g->value, 4);
        memcpy(heat + X4_OFF_WEAPON_HEAT_SINCE, &g->since, 8);
        memcpy(heat + X4_OFF_WEAPON_HEAT_UNTIL, &g->until, 8);
    }
}
/* The host's rows: the first gun's heat, the second's load and heat, the fifth's heat. */
static int theat_rows(const join_tables *t, const join_id_rec *ids) {
    static const unsigned gun[4] = {0, 1, 1, 4};
    for (unsigned i = 0; i < 4u; i++) {
        const uint32_t kind = i == 1u ? JOIN_ATTK_LOAD : JOIN_ATTK_HEAT;
        if (t->nattk != 4 || t->attk[i].portable != ids[gun[i]].portable || t->attk[i].pad != kind) {
            return 0;
        }
    }
    return t->attk[0].times[2] == (1ull << 32 | 5179u) && !t->attk[2].times[2] &&
           t->attk[3].times[2] == (1ull << 40 | 9000u) &&
           !memcmp(&t->attk[3].times[1], &theat_guns[0][4].until, 8);
}
static void test_join_gun_heat(void) {
    static _Alignas(16) unsigned char ctl[2][0xa0], heat[2][5][X4_OFF_WEAPON_HEAT_UNTIL + 8u];
    static join_id_rec ids[5];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *worker = join_grav_worker_test;
    tbar_things(ids);
    memset(ctl, 0, sizeof(ctl));
    memset(heat, 0, sizeof(heat));
    for (unsigned side = 0; side < 2u; side++) {
        tbar_head(ctl[side], join_shoot_ctl_vt[0]);
        for (unsigned i = 0; i < 5u; i++) {
            theat_make(tbar_obj[side][i], &theat_guns[side][i], i == 1u ? ctl[side] : NULL,
                       side && i == 4u ? NULL : heat[side][i]);
        }
    }
    join_world_find = tbar_find;
    join_world_map = tbar_obj;
    tbar_side = 0;
    join_tables t = {0}, mine = {0};
    t.ids = mine.ids = ids;
    t.nids = mine.nids = 5;
    join_capture_attk(&t);
    assert(theat_rows(&t, ids));
    tbar_joins();
    t.version = 13;
    assert(join_admit_grav(&t, &mine));
    assert(join_guns.heat.written == 2 && !join_guns.heat.equal && join_guns.heat.missing == 1 &&
           join_guns.heat.cooled == 1);
    for (unsigned i = 0; i < 3u; i++) { /* the third without a row: only since when it is cold is its own */
        assert(!memcmp(heat[1][i], heat[0][i], sizeof(heat[0][i])));
        assert(tbar_obj[1][i][X4_OFF_WEAPON_FIRES] == theat_guns[0][i].fires &&
               tbar_obj[1][i][X4_OFF_WEAPON_FIRES_MARK] == theat_guns[0][i].mark);
    }
    { /* a second time nothing is left to write */
        char status[8192];
        assert(join_admit_grav(&t, &mine) && join_status(status, sizeof(status)));
        assert(strstr(status, " gun_heat=0:2:1:0 "));
    }
    /* X4 plans the cooling down by an event: the joiner's own goes, the host's comes */
    assert(join_evqt_is_rebuilt(0x2b8a4f0u));
    free(t.attk);
    join_grav_worker_test = worker;
    join_world_find = find;
    join_world_map = map;
}

/* A join into a running fight: X4 raises the evasion of the player's ship when a gun has it in its line of fire, but
 * one shooter only once in a while, and which ones it counted lately stands in a list of the player's object that no
 * save has. Without it the joiner counted a shooter again 8 steps after the join and its guns aimed elsewhere than
 * everybody else's (gk4, 24 Dec). 0x601 is the player, 0x602 to 0x604 shooters; the session's list has 0x602, 0x604
 * and 0x6ff, which has no key; the joiner's load put 0x603 and 0x604 into its own. */
static _Alignas(16) unsigned char tnot_obj[2][4][0x7410], tnot_node[2][4][0x30], tnot_worker[0x7000];
static unsigned tnot_side, tnot_used, tnot_added;
static void *tnot_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x601u && runtime <= 0x604u ? tnot_obj[tnot_side][runtime - 0x601u] : NULL;
}
static uint64_t tnot_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime >= 0x601u && runtime <= 0x604u ? runtime - 0x5c0u : 0; /* 0x41 to 0x44 */
}
/* A node into a list, where its number belongs, as X4 does, but without the balance. */
static void tnot_add(unsigned char *map, uint64_t shooter, uint64_t until) {
    unsigned char *node = tnot_node[tnot_side][tnot_used++], *up = map, *at = NULL, *first;
    size_t side = 8;
    uint64_t key, count;
    assert(tnot_used <= 4u);
    memset(node, 0, 0x30);
    for (memcpy(&at, map + 8, 8); at; memcpy(&at, up + side, 8)) {
        up = at;
        memcpy(&key, up + JOIN_NOTICED_KEY, 8);
        assert(key != shooter); /* what is in the list already is not put in again */
        side = shooter < key ? 8 : 0x10;
    }
    memcpy(node, &up, 8);
    memcpy(up + side, &node, 8);
    memcpy(node + JOIN_NOTICED_KEY, &shooter, 8);
    memcpy(node + JOIN_NOTICED_KEY + 8, &until, 8);
    memcpy(&first, map + 0x20, 8);
    if (!first || (up == first && side == 8)) {
        memcpy(map + 0x20, &node, 8);
    }
    memcpy(&count, map + 0x28, 8);
    ++count;
    memcpy(map + 0x28, &count, 8);
    ++tnot_added;
}
static double tnot_until(unsigned side, uint64_t shooter) {
    for (unsigned i = 0; i < 4u; i++) {
        if (!memcmp(tnot_node[side][i] + JOIN_NOTICED_KEY, &shooter, 8)) {
            double until;
            memcpy(&until, tnot_node[side][i] + JOIN_NOTICED_KEY + 8, 8);
            return until;
        }
    }
    return 0.0;
}
static void test_join_noticed(void) {
    static const double until[3] = {66.6, 65.9, 67.1}, own = 64.5, never = -1.0, cleaned[2] = {0.0, 63.25};
    static const uint64_t listed[3] = {0x604u, 0x602u, 0x6ffu};
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *worker = join_grav_worker_test;
    join_noticed_add_fn add = join_noticed_add;
    static join_id_rec ids[4];
    uint64_t bits;
    memset(ids, 0, sizeof(ids));
    memset(tnot_obj, 0, sizeof(tnot_obj));
    memset(tnot_node, 0, sizeof(tnot_node));
    for (unsigned i = 0; i < 4u; i++) {
        ids[i].runtime = 0x601u + i;
        ids[i].portable = 0x41u + i;
        for (unsigned side = 0; side < 2u; side++) {
            void *vt = X4P(i ? 0x2b43330u : JOIN_PLAYER_VT);
            memcpy(tnot_obj[side][i], &vt, 8);
            memcpy(tnot_obj[side][i] + 8, &ids[i].runtime, 8);
            memset(tnot_obj[side][i] + JOIN_NOTICED, i ? 0x5a : 0, 0x40); /* no player: something else stands there */
        }
    }
    tnot_side = tnot_used = tnot_added = 0;
    for (unsigned i = 0; i < 3u; i++) {
        memcpy(&bits, &until[i], 8);
        tnot_add(tnot_obj[0][0] + JOIN_NOTICED, listed[i], bits);
    }
    join_key = tnot_key;
    join_world_find = tnot_find;
    join_world_map = tnot_obj;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 4;
    join_capture_attk(&t);
    assert(t.nattk == 2 && join_noticed_unkeyed == 1);
    for (unsigned i = 0; i < 2u; i++) {
        assert(t.attk[i].portable == (i ? 0x44u : 0x42u) && t.attk[i].pad == JOIN_ATTK_NOTICED &&
               t.attk[i].attacker == 0x41 && !memcmp(&t.attk[i].times[0], &until[!i], 8) && !t.attk[i].times[1]);
    }
    /* the joiner */
    tnot_side = 1;
    tnot_used = tnot_added = 0;
    memcpy(&bits, &own, 8);
    tnot_add(tnot_obj[1][0] + JOIN_NOTICED, 0x603u, bits);
    tnot_add(tnot_obj[1][0] + JOIN_NOTICED, 0x604u, bits);
    join_noticed_add = tnot_add;
    memset(tnot_worker, 0, sizeof(tnot_worker));
    void *vt = X4P(JOIN_GRAV_WORKER_VT);
    memcpy(tnot_worker, &vt, 8);
    join_grav_worker_test = tnot_worker;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 4;
    t.version = 13;
    for (unsigned pass = 0; pass < 2u; pass++) { /* again: every shooter has its node */
        /* a list never cleaned would be emptied at the next Move of a player on foot; a real time stays */
        memcpy(tnot_obj[1][0] + JOIN_NOTICED + JOIN_NOTICED_CLEANED, pass ? &cleaned[1] : &never, 8);
        assert(join_admit_grav(&t, &mine));
        assert(!memcmp(tnot_obj[1][0] + JOIN_NOTICED + JOIN_NOTICED_CLEANED, &cleaned[pass], 8));
        assert(join_noticed_written == 2 && !join_noticed_missing && tnot_added == 3);
        assert(tnot_until(1, 0x602u) == until[1] && tnot_until(1, 0x604u) == until[0]);
        assert(tnot_until(1, 0x603u) == -1.0); /* the load's own: past */
    }
    /* a shooter and a player the joiner has not */
    {
        join_attk_rec rows[2] = {t.attk[0], t.attk[1]};
        join_tables u = t;
        rows[0].portable = 0x40;
        rows[1].attacker = 0x42;
        u.attk = rows;
        assert(join_admit_grav(&u, &mine) && !join_noticed_written && join_noticed_missing == 2);
        assert(tnot_until(1, 0x602u) == -1.0 && tnot_until(1, 0x604u) == -1.0);
    }
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " noticed=0:2:1 "));
    }
    free(t.attk);
    join_noticed_add = add;
    join_grav_worker_test = worker;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
}

/* PLANS: side 0 the session, 1 the joiner. Station 0x61 with a sequence of two entries; storage 0x62 with a waiting task of one
 * entry, and two running ones: the first has none, the second one entry. 0x63 is no container. */
static _Alignas(16) unsigned char tplans_obj[2][3][0xa80], tplans_entry[2][4][0x210], tplans_task[2][3][0x390],
        tplans_bank[2][0x40], tplans_reg[2][0x100];
static uintptr_t tplans_lists[2][6], tplans_own[2][3], tplans_seq[2][3][2];
static uint64_t tplans_ids[2][3];
static unsigned tplans_side;
static void *tplans_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x601u && runtime <= 0x603u ? tplans_obj[tplans_side][runtime - 0x601u] : NULL;
}
static float *tplans_place(unsigned side, unsigned entry) {
    return (float *)(void *)(tplans_entry[side][entry] + JOIN_PLANS_PLACE);
}
static void tplans_look(unsigned side) {
    tplans_side = side;
    join_defr_registry_test = tplans_reg[side];
}
static void tplans_make(void) {
    memset(tplans_obj, 0, sizeof(tplans_obj));
    memset(tplans_task, 0, sizeof(tplans_task));
    memset(tplans_bank, 0, sizeof(tplans_bank));
    memset(tplans_reg, 0, sizeof(tplans_reg));
    for (unsigned side = 0; side < 2u; side++) {
        static const uint32_t vts[3] = {0x2b764d8u, 0x2aaca18u, 0x2b43330u};
        void *p;
        for (unsigned i = 0; i < 3u; i++) {
            uint64_t runtime = 0x601u + i;
            p = X4P(vts[i]);
            memcpy(tplans_obj[side][i], &p, 8);
            memcpy(tplans_obj[side][i] + 8, &runtime, 8);
        }
        for (unsigned e = 0; e < 4u; e++) {
            for (unsigned k = 0; k < 16u; k++) {
                tplans_place(side, e)[k] = k % 4u == 3u ? 77.0f + (float)side : (float)(e * 100u + k);
            }
            tplans_seq[side][e < 2u ? 0 : e - 1u][e == 1u] = (uintptr_t)tplans_entry[side][e];
        }
        tplans_own[side][0] = (uintptr_t)tplans_seq[side][0]; /* the station's own: entries 0 and 1 */
        tplans_own[side][1] = tplans_own[side][2] = (uintptr_t)(tplans_seq[side][0] + 2);
        p = tplans_own[side];
        memcpy(tplans_obj[side][0] + JOIN_PLANS_OWN, &p, 8);
        for (unsigned t = 0; t < 3u; t++) { /* tasks in the slots 0 to 2; other IDs at the joiner (a task's generation) */
            const uint64_t id = (t + 1u) | (uint64_t)(side + 1u) << 18;
            const uintptr_t range[3] = {t == 1u ? 0 : (uintptr_t)tplans_seq[side][t ? 2 : 1],
                                        t == 1u ? 0 : (uintptr_t)(tplans_seq[side][t ? 2 : 1] + 1), 0};
            uint32_t flags = 0;
            p = X4P(JOIN_PLANS_TASK_VT);
            memcpy(tplans_task[side][t], &p, 8);
            memcpy(tplans_task[side][t] + 8, &id, 8);
            memcpy(tplans_task[side][t] + JOIN_PLANS_SEQUENCE, range, 24);
            tplans_ids[side][t] = id;
            p = tplans_task[side][t];
            memcpy(tplans_bank[side] + t * 8u, &p, 8);
            memcpy(&flags, tplans_bank[side] + 0x1c, 4);
            flags |= 1u << (16u + t * 4u);
            memcpy(tplans_bank[side] + 0x1c, &flags, 4);
        }
        p = tplans_bank[side];
        memcpy(tplans_reg[side] + 0x58, &p, 8);
        tplans_lists[side][0] = (uintptr_t)tplans_ids[side];
        tplans_lists[side][1] = tplans_lists[side][2] = tplans_lists[side][3] = (uintptr_t)(tplans_ids[side] + 1);
        tplans_lists[side][4] = tplans_lists[side][5] = (uintptr_t)(tplans_ids[side] + 3);
        p = tplans_lists[side];
        memcpy(tplans_obj[side][1] + JOIN_PLANS_TASKS, &p, 8);
    }
}
static void test_join_plans(void) {
    static join_id_rec ids[3];
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *registry = join_defr_registry_test;
    join_tables t, mine;
    tplans_make();
    for (unsigned i = 0; i < 3u; i++) {
        ids[i].runtime = 0x601u + i;
        ids[i].portable = 0x61u + i;
    }
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    t.ids = mine.ids = ids;
    t.nids = mine.nids = 3;
    join_world_find = tplans_find;
    join_world_map = tplans_obj;
    tplans_look(0);
    join_capture_plans(&t);
    static const uint32_t want[4][5] = {{0x61, 0, 0, 0, 2}, {0x61, 0, 0, 1, 2}, {0x62, 1, 0, 0, 1}, {0x62, 2, 1, 0, 1}};
    assert(t.nplans == 4 && join_plans_stations == 2 && join_plans_tasks == 2 && !join_plans_unread);
    for (unsigned i = 0; i < 4u; i++) {
        const join_plan_rec *r = &t.plans[i];
        assert(r->portable == want[i][0] && r->list == want[i][1] && r->task == want[i][2] && r->entry == want[i][3] &&
               r->entries == want[i][4]);
        assert(r->place[0] == (float)(i * 100u) && r->place[3] == (float)(i * 100u + 4u) &&
               r->place[11] == (float)(i * 100u + 14u));
    }
    /* the joiner's load worked the turns out anew: the last bits; one entry stands elsewhere */
    tplans_look(1);
    for (unsigned e = 0; e < 4u; e++) {
        tplans_place(1, e)[4] = nextafterf(tplans_place(1, e)[4], 1e9f);
        tplans_place(1, e)[14] = nextafterf(tplans_place(1, e)[14], -1e9f);
    }
    tplans_place(1, 1)[9] += 0.5f;
    for (unsigned pass = 0; pass < 2u; pass++) { /* again: nothing left to write */
        join_admit_plans(&t, &mine);
        assert(join_plans_written == (pass ? 0u : 3u) && join_plans_equal == (pass ? 3u : 0u) && join_plans_unlike == 1 &&
               !join_plans_missing);
        for (unsigned e = 0; e < 4u; e++) {
            for (unsigned k = 0; k < 16u; k++) {
                const int same = tplans_place(1, e)[k] == tplans_place(0, e)[k];
                assert(same == (k % 4u != 3u && (e != 1u || (k != 4u && k != 9u && k != 14u)))); /* the fourth stays X4's own */
            }
        }
    }
    /* a running task the joiner has not, and one more entry in its own sequence: left as they are, and said */
    tplans_lists[1][4] = (uintptr_t)(tplans_ids[1] + 2);
    tplans_own[1][1] = (uintptr_t)(tplans_seq[1][0] + 1);
    tplans_place(1, 0)[4] = nextafterf(tplans_place(1, 0)[4], 1e9f);
    join_admit_plans(&t, &mine);
    assert(!join_plans_written && join_plans_equal == 1 && join_plans_unlike == 1 && join_plans_missing == 2);
    assert(tplans_place(1, 0)[4] != tplans_place(0, 0)[4]);
    /* the session: a place that is no number, and a list that does not read, are not sent and are counted */
    tplans_make();
    tplans_look(0);
    tplans_place(0, 1)[6] = NAN;
    tplans_lists[0][4] -= 4u;
    free(t.plans);
    t.plans = NULL;
    t.nplans = 0;
    join_capture_plans(&t);
    assert(t.nplans == 2 && join_plans_unread == 2 && t.plans[0].entry == 0 && t.plans[1].list == 1);
    free(t.plans);
    t.plans = NULL;
    t.nplans = 0;
    join_plans_on = 0;
    join_capture_plans(&t);
    assert(!t.nplans);
    join_plans_on = 1;
    join_defr_registry_test = registry;
    join_world_find = find;
    join_world_map = map;
    printf("join plans: the stations' planned modules stand where the session has them, to the last bit; what is not the same "
           "sequence is left and said PASS\n");
}

/* SPOKEN: X4's set of running lines and its timers in the test's memory. A tree is a chain to the right: X4's walk goes
 * over it as over any other. Side 0 the session, 1 the joiner; a speaker's runtime ID differs between them. */
#define TSPOKEN_LINES 5u
static _Alignas(16) unsigned char tspoken_data[TSPOKEN_LINES][0x98], tspoken_set[TSPOKEN_LINES][0x28],
        tspoken_map[TSPOKEN_LINES][0x70], tspoken_in[TSPOKEN_LINES][0x28], tspoken_timers[0x98];
static struct {
    unsigned char *object;
    double due;
} tspoken_entry[TSPOKEN_LINES];
static unsigned tspoken_entries, tspoken_moves, tspoken_side;
static double tspoken_time;
static void tspoken_chain(unsigned char *header, unsigned char *node, unsigned char *last) {
    void *none = NULL;
    memcpy(node, last ? &last : &header, 8);
    memcpy((last ? last + 0x10 : header + 8), &node, 8);
    if (!last) {
        memcpy(header + 0x20, &node, 8);
    }
    memcpy(node + 8, &none, 8);
    memcpy(node + 0x10, &none, 8);
}
/* The timers' map anew from the entries: by time, the objects of one time in one node. */
static void tspoken_timers_make(void) {
    unsigned char *header = tspoken_timers + 0x10, *node = NULL, *in = NULL;
    for (unsigned i = 1; i < tspoken_entries; i++) {
        for (unsigned k = i; k && tspoken_entry[k - 1].due > tspoken_entry[k].due; k--) {
            const __typeof__(tspoken_entry[0]) swap = tspoken_entry[k];
            tspoken_entry[k] = tspoken_entry[k - 1];
            tspoken_entry[k - 1] = swap;
        }
    }
    memset(tspoken_timers, 0, sizeof(tspoken_timers));
    memcpy(header + 0x20, &header, 8);
    for (unsigned i = 0; i < tspoken_entries; i++) {
        if (!i || tspoken_entry[i - 1].due != tspoken_entry[i].due) {
            tspoken_chain(header, tspoken_map[i], node);
            node = tspoken_map[i];
            memcpy(node + 0x20, &tspoken_entry[i].due, 8);
            in = NULL;
        }
        tspoken_chain(node + 0x30, tspoken_in[i], in);
        in = tspoken_in[i];
        memcpy(in + 0x20, &tspoken_entry[i].object, 8);
    }
}
static void tspoken_insert(void *timers, void *object, double seconds) {
    assert(timers == tspoken_timers && tspoken_entries < TSPOKEN_LINES);
    tspoken_entry[tspoken_entries].object = object;
    tspoken_entry[tspoken_entries++].due = tspoken_time + seconds; /* as X4 adds it */
    ++tspoken_moves;
    tspoken_timers_make();
}
static void tspoken_remove(void *timers, void *object, void *map) {
    assert(timers == tspoken_timers && map == tspoken_timers + 0x10);
    for (unsigned i = 0; i < tspoken_entries; i++) {
        if (tspoken_entry[i].object == object) {
            tspoken_entry[i] = tspoken_entry[--tspoken_entries];
            break;
        }
    }
    tspoken_timers_make();
}
static uint64_t tspoken_key(uint64_t runtime, unsigned *klass) {
    const uint64_t who = runtime - (tspoken_side ? 0x900u : 0x700u);
    *klass = 0x48;
    return who < 0x10u ? 0x50u + who : 0; /* 0x10 and on: no portable ID */
}
/* The i-th line of the set: its speaker, the line of three, its times, its state, the bytes about its event. */
static void tspoken_line(unsigned i, unsigned who, unsigned index, double start, double length, unsigned state,
                         const char *event, double due) {
    unsigned char *const data = tspoken_data[i], *const set = (unsigned char *)X4P(JOIN_SPOKEN_SET);
    const uint64_t runtime = who + (tspoken_side ? 0x900u : 0x700u);
    const uintptr_t lines[2] = {0x10000u, 0x10000u + 3u * 0x30u};
    if (!i) {
        memset(tspoken_data, 0, sizeof(tspoken_data));
        memset(tspoken_set, 0, sizeof(tspoken_set));
        tspoken_entries = 0;
    }
    memcpy(data + JOIN_SPOKEN_WHO, &runtime, 8);
    memcpy(data + JOIN_SPOKEN_STATE, &state, 4);
    memcpy(data + 0x14, &i, 4); /* the voice's handle: each PC's own */
    memcpy(data + JOIN_SPOKEN_LENGTH, &length, 8);
    memcpy(data + JOIN_SPOKEN_START, &start, 8);
    memcpy(data + JOIN_SPOKEN_LINES, lines, 16);
    memcpy(data + JOIN_SPOKEN_INDEX, &index, 4);
    memcpy(data + JOIN_SPOKEN_EVENT, event, 3);
    tspoken_chain(set, tspoken_set[i], i ? tspoken_set[i - 1u] : NULL);
    memcpy(tspoken_set[i] + 0x20, &data, 8);
    if (due > 0) {
        tspoken_entry[tspoken_entries].object = data;
        tspoken_entry[tspoken_entries++].due = due;
    }
    tspoken_timers_make();
}
static void test_join_spoken(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    unsigned char saved[0x28];
    void *timers = tspoken_timers, *was;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memcpy(saved, X4P(JOIN_SPOKEN_SET), sizeof(saved));
    memcpy(&was, X4P(JOIN_SPOKEN_TICKER), 8);
    memcpy(X4P(JOIN_SPOKEN_TICKER), &timers, 8);
    join_key = tspoken_key;
    join_spoken_insert = tspoken_insert;
    join_spoken_remove = tspoken_remove;
    join_spoken_now = &tspoken_time;
    /* nothing spoken: an empty set, and one X4 has not made */
    memset(X4P(JOIN_SPOKEN_SET), 0, sizeof(saved));
    join_capture_spoken(&t);
    {
        void *own = X4P(JOIN_SPOKEN_SET);
        memcpy((unsigned char *)X4P(JOIN_SPOKEN_SET) + 0x20, &own, 8);
    }
    join_capture_spoken(&t);
    assert(!t.nspoken && !join_spoken_unread);
    /* the session at T = 1,000 s: a line on its way, a pause before one, one the joiner has not, one without an ID */
    const double T = 1000.0, looks = T + 1.0 / 30, later = T + 2.0 / 60;
    tspoken_side = 0;
    tspoken_line(0, 3, 0, 65732.25, 2.28, 4, "\1\0\1", looks);
    tspoken_line(1, 1, 2, 65733.75, 0.7, 2, "\0\0\0", later + 0.01);
    tspoken_line(2, 5, 1, 65733.0, 4.0, 4, "\0\0\0", looks);
    tspoken_line(3, 0x11, 0, 65733.0, 4.0, 4, "\0\0\0", looks);
    join_capture_spoken(&t);
    assert(t.nspoken == 3 && join_spoken_unnamed == 1 && !join_spoken_twice && !join_spoken_undue &&
           !join_spoken_unread);
    assert(t.spoken[0].portable == 0x51 && t.spoken[1].portable == 0x53 && t.spoken[2].portable == 0x55);
    assert(t.spoken[0].state == 2 && t.spoken[0].index == 2 && t.spoken[0].lines == 3 && !t.spoken[0].event);
    assert(t.spoken[1].start == join_bits(65732.25) && t.spoken[1].length == join_bits(2.28) &&
           t.spoken[1].event == 0x010001u && t.spoken[1].due == join_bits(looks));
    { /* a speaker with no line left, and one with no state: left out and counted, the others go; X4 saves neither */
        join_tables o;
        memset(&o, 0, sizeof(o));
        tspoken_line(0, 3, 3, 65732.25, 2.28, 4, "\0\0\0", looks);
        tspoken_line(1, 1, 2, 65733.75, 0.7, 2, "\0\0\0", looks);
        tspoken_line(2, 5, 0, 65733.0, 4.0, 0, "\0\0\0", looks);
        join_capture_spoken(&o);
        assert(o.nspoken == 1 && o.spoken[0].portable == 0x51 && join_spoken_odd == 2);
        free(o.spoken);
    }
    /* the joiner: the load began every line anew by its boot's clock, all timers at once; and one speaks here alone */
    for (unsigned on = 0; on < 2u; on++) {
        tspoken_side = 1;
        tspoken_time = T;
        tspoken_moves = 0;
        tspoken_line(0, 1, 2, 32.9, 0.7, 4, "\0\0\0", T + 0.05);
        tspoken_line(1, 3, 0, 32.9, 2.28, 4, "\0\0\0", T + 0.05);
        tspoken_line(2, 7, 0, 32.9, 1.0, 4, "\0\0\0", T + 0.05);
        join_spoken_on = (int)on;
        join_admit_spoken(&t);
        double start;
        memcpy(&start, tspoken_data[1] + JOIN_SPOKEN_START, 8);
        if (!on) { /* as it was: over at the next look, the session's clock being at 65,734 */
            assert(start == 32.9 && !tspoken_moves && !join_spoken_alike);
            continue;
        }
        assert(start == 65732.25 && join_spoken_alike == 2 && join_spoken_moved == 2 && join_spoken_missing == 1 &&
               join_spoken_extra == 1 && !join_spoken_unlike && tspoken_moves == 2);
        for (unsigned i = 0; i < 2u; i++) {
            uint32_t handle;
            memcpy(&handle, tspoken_data[i] + 0x14, 4);
            assert(handle == i);
        }
        assert(!memcmp(tspoken_data[1] + JOIN_SPOKEN_EVENT, "\1\0\1", 3));
        for (unsigned i = 0; i < tspoken_entries; i++) { /* to the last bit, the third one's untouched */
            assert(tspoken_entry[i].due == (tspoken_entry[i].object == tspoken_data[0]   ? later + 0.01
                                            : tspoken_entry[i].object == tspoken_data[1] ? looks
                                                                                         : T + 0.05));
        }
        join_admit_spoken(&t); /* again: nothing left to move */
        assert(join_spoken_alike == 2 && !join_spoken_moved && tspoken_moves == 2);
    }
    /* another line of the same speaker: left as it is, and said */
    tspoken_line(0, 1, 1, 32.9, 0.7, 4, "\0\0\0", T + 0.05);
    join_admit_spoken(&t);
    assert(join_spoken_unlike == 1 && join_spoken_missing == 2 && !join_spoken_alike && !join_spoken_moved);
    free(t.spoken);
    join_key = key;
    join_spoken_insert = NULL;
    join_spoken_remove = NULL;
    join_spoken_now = NULL;
    memcpy(X4P(JOIN_SPOKEN_SET), saved, sizeof(saved));
    memcpy(X4P(JOIN_SPOKEN_TICKER), &was, 8);
    printf("join spoken lines: what is spoken at T ends at the joiner when it ends at everybody else, to the last bit "
           "of its timer PASS\n");
}

/* SPEAKERS: three speakers noted at the saver, one of them no more and one without a portable ID; the joiner's runtime
 * IDs are others. */
static unsigned char tspeakers_obj[0x10];
static void *tspeakers_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    memcpy(tspeakers_obj + 8, &runtime, 8);
    return runtime == 0x702u ? NULL : tspeakers_obj; /* the second one is no more */
}
static uint64_t tspeakers_key(uint64_t runtime, unsigned *klass) {
    *klass = 0x48;
    return runtime < 0x703u ? runtime - 0x700u + 0x50u : 0;
}
static void test_join_speakers(void) {
    static join_id_rec ids[2] = {{.runtime = 0x901u, .portable = 0x51u}, {.runtime = 0x909u, .portable = 0x59u}};
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const unsigned next = spl_speaker_next;
    spl_speaker_entry was[SPL_SPEAKERS];
    join_tables t, mine;
    memcpy(was, spl_speakers, sizeof(was));
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 2;
    join_key = tspeakers_key;
    join_world_find = tspeakers_find;
    join_world_map = tspeakers_obj;
    memset(spl_speakers, 0, sizeof(spl_speakers));
    spl_speakers[0] = (spl_speaker_entry){.id = 0x701u, .owner = 2, .kind = SPL_KIND_CONV};
    spl_speakers[3] = (spl_speaker_entry){.id = 0x702u, .owner = 3, .kind = SPL_KIND_CUE};
    spl_speakers[4] = (spl_speaker_entry){.id = 0x710u, .kind = SPL_KIND_VOICE, .voice = 1};
    spl_speaker_next = 9;
    join_capture_speakers(&t);
    assert(t.nspeakers == 4 && join_speakers_notes == 3 && join_speakers_gone == 1);
    assert(t.speakers[0].portable == 0x51 && t.speakers[0].lives && t.speakers[1].at == 3 && !t.speakers[1].lives &&
           t.speakers[2].at == 4 && !t.speakers[2].portable && t.speakers[3].at == JOIN_SPEAKERS_MAX);
    /* the joiner, with a note of its own load: switched off it keeps that; else the session's table, place by place */
    for (unsigned on = 0; on < 2u; on++) {
        memset(spl_speakers, 0, sizeof(spl_speakers));
        spl_speakers[7] = (spl_speaker_entry){.id = 0x909u, .owner = 1, .kind = SPL_KIND_CUE};
        spl_speaker_next = 0;
        join_speakers_on = (int)on;
        join_admit_speakers(&t, &mine);
        assert(join_speakers_own == 1);
        if (!on) {
            assert(spl_speakers[7].id == 0x909u && !spl_speakers[0].id && !join_speakers_notes);
        }
    }
    assert(spl_speakers[0].id == 0x901u && spl_speakers[0].owner == 2 && spl_speakers[0].kind == SPL_KIND_CONV);
    assert(spl_speakers[3].id == ~(uint64_t)3 && spl_speakers[3].owner == 3 && spl_speakers[4].id == ~(uint64_t)4 &&
           spl_speakers[4].voice == 1 && !spl_speakers[7].id && spl_speaker_next == 9);
    assert(join_speakers_notes == 3 && join_speakers_gone == 1 && join_speakers_missing == 1);
    t.nspeakers = 3; /* not whole: the joiner's own stays */
    join_admit_speakers(&t, &mine);
    assert(!join_speakers_notes && join_speakers_own == 3 && spl_speakers[0].id == 0x901u);
    free(t.speakers);
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    memcpy(spl_speakers, was, sizeof(was));
    spl_speaker_next = next;
    printf("join speakers: whose the lines are goes along, place by place PASS\n");
}

static _Alignas(16) unsigned char tviewm_obj[3][0x200], tviewm_block[3][2][0x70];
static void *tviewm_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x301u && runtime <= 0x303u ? tviewm_obj[runtime - 0x301u] : NULL;
}
static void test_join_viewm(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tviewm_find;
    join_world_map = tviewm_obj;
    uint32_t saved_view;
    memcpy(&saved_view, X4P(JOIN_VIEW_INDEX), 4);
    const uint32_t one = 1;
    memcpy(X4P(JOIN_VIEW_INDEX), &one, 4);
    memset(tviewm_obj, 0, sizeof(tviewm_obj));
    memset(tviewm_block, 0, sizeof(tviewm_block));
    static join_id_rec ids[3];
    memset(ids, 0, sizeof(ids));
    for (unsigned i = 0; i < 3; i++) {
        const uint64_t runtime = 0x301u + i;
        memcpy(tviewm_obj[i] + 8, &runtime, 8);
        ids[i].runtime = runtime;
        ids[i].portable = 0x31u + i;
        for (unsigned v = 0; v < 2; v++) {
            unsigned char *p = tviewm_block[i][v];
            memcpy(tviewm_obj[i] + JOIN_VIEW_SLOTS + v * 0x80u + JOIN_VIEW_POSE, &p, 8);
            memset(p, 0x11, 0x40);
        }
    }
    tviewm_block[0][1][JOIN_VIEWM_AT + 3] = 7; /* 0x31: motion in the current view (1) */
    tviewm_block[2][0][JOIN_VIEWM_AT + 0x1f] = 9; /* 0x33: motion in the other view (0); 0x32 none */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 3;
    join_viewm_on = 1;
    join_capture_viewm(&t);
    assert(t.nviewm == 2 && t.viewm[0].portable == 0x31 && t.viewm[1].portable == 0x33);
    assert(t.viewm[0].motion[0][3] == 7 && t.viewm[1].motion[1][0x1f] == 9 && !t.viewm[1].motion[0][0x1f]);
    /* the joiner: current view 0; its own motion apart everywhere, 0x32 with motion the session did not
     * have */
    const uint32_t zero = 0;
    memcpy(X4P(JOIN_VIEW_INDEX), &zero, 4);
    for (unsigned i = 0; i < 3; i++) {
        for (unsigned v = 0; v < 2; v++) {
            memset(tviewm_block[i][v] + JOIN_VIEWM_AT, 0x22, JOIN_VIEWM_BYTES);
        }
    }
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 3;
    t.version = 13;
    join_admit_viewm(&t, &mine);
    /* rel 0 -> view 0 */
    assert(tviewm_block[0][0][JOIN_VIEWM_AT + 3] == 7 && !tviewm_block[0][0][JOIN_VIEWM_AT] &&
           !tviewm_block[0][1][JOIN_VIEWM_AT + 3]);
    /* rel 1 -> view 1 */
    assert(tviewm_block[2][1][JOIN_VIEWM_AT + 0x1f] == 9 && !tviewm_block[2][0][JOIN_VIEWM_AT + 0x1f]);
    /* zeroed */
    assert(!tviewm_block[1][0][JOIN_VIEWM_AT] && !tviewm_block[1][1][JOIN_VIEWM_AT + 0x1f]);
    assert(join_viewm_written == 4 && join_viewm_zeroed == 2 && !join_viewm_equal && !join_viewm_missing);
    for (unsigned i = 0; i < 3; i++) {
        for (unsigned v = 0; v < 2; v++) {
            assert(tviewm_block[i][v][0x3f] == 0x11); /* poses kept */
        }
    }
    join_admit_viewm(&t, &mine);
    assert(join_viewm_equal == 4 && !join_viewm_written && !join_viewm_zeroed);
    /* off: the saver takes nothing, the joiner writes nothing */
    free(t.viewm);
    t.viewm = NULL;
    t.nviewm = 0;
    join_viewm_on = 0;
    join_capture_viewm(&t);
    assert(!t.nviewm);
    memset(tviewm_block[1][0] + JOIN_VIEWM_AT, 0x22, JOIN_VIEWM_BYTES);
    join_admit_viewm(&t, &mine);
    assert(tviewm_block[1][0][JOIN_VIEWM_AT] == 0x22 && !join_viewm_zeroed);
    join_viewm_on = 1;
    join_world_find = find;
    join_world_map = map;
    memcpy(X4P(JOIN_VIEW_INDEX), &saved_view, 4);
    printf("join VIEWM: the view blocks' published motion by portable ID (current view first) carried and "
           "written into the joiner's views, its own zeroed where the session had none, poses kept, off PASS\n");
}
/* The published motion back after T+1 and T+2 (join_world/motion_back.h). Nine objects, portable 0x41.. = runtime
 * 0x401..: 0 out of sight, 1 near a player, 2 out of sight at T and near one since, 3 out of sight and moved to another
 * parent, 4 a part of 5, 5 that asks for its parts' places and speeds once a second, in T+1, 6 of the poses' set
 * (settled), 7 a part of 8, 8 that asks for its parts' places alone in every step, as a sector near a player does. */
#define TMOTION 9u
static _Alignas(16) unsigned char tmotion_obj[TMOTION][0x240], tmotion_block[TMOTION][2][0x70];
static void *tmotion_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x401u && runtime < 0x401u + TMOTION ? tmotion_obj[runtime - 0x401u] : NULL;
}
static uint64_t tmotion_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime >= 0x401u && runtime < 0x401u + TMOTION ? runtime - 0x3c0u : 0;
}
static void tmotion_load(unsigned v, float x) { /* the load's publication of view v: every object's */
    for (unsigned i = 0; i < TMOTION; i++) {
        const float own[8] = {x, 0, 0, 0, 0, 0.5f, 0, 0};
        memcpy(tmotion_block[i][v] + JOIN_VIEWM_AT, own, sizeof(own));
    }
}
static int tmotion_is(unsigned i, unsigned v, float x) {
    float own[8];
    memcpy(own, tmotion_block[i][v] + JOIN_VIEWM_AT, sizeof(own));
    return own[0] == x && own[5] == (x == 0.0f ? 0.0f : x == 9.0f || x == 8.0f ? 0.5f : 0.25f);
}
static void test_join_motion_back(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    static join_tables s, mine;
    static join_id_rec ids[TMOTION];
    static join_viewf_rec vf[TMOTION];
    static join_viewm_rec vm[TMOTION - 1];
    static join_spec_rec sp[2];
    const double now = 100.0, last = 99.0, interval = 1.0;
    const uint32_t one = 1;
    uint32_t saved_view;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    memset(ids, 0, sizeof(ids));
    memset(vf, 0, sizeof(vf));
    memset(vm, 0, sizeof(vm));
    memset(sp, 0, sizeof(sp));
    memset(tmotion_obj, 0, sizeof(tmotion_obj));
    memset(tmotion_block, 0, sizeof(tmotion_block));
    join_world_find = tmotion_find;
    join_world_map = tmotion_obj;
    join_key = tmotion_key;
    memcpy(&saved_view, X4P(JOIN_VIEW_INDEX), 4);
    memcpy(X4P(JOIN_VIEW_INDEX), &one, 4); /* the joiner's current view at T */
    for (unsigned i = 0; i < TMOTION; i++) {
        const uint64_t runtime = 0x401u + i;
        unsigned char *up = tmotion_obj[i + 1u];
        memcpy(tmotion_obj[i] + 8, &runtime, 8);
        if (i == 4 || i == 7) {
            memcpy(tmotion_obj[i] + JOIN_PARENT, &up, 8);
        }
        ids[i].runtime = runtime;
        ids[i].portable = vf[i].portable = 0x41u + i;
        vf[i].attention[0] = vf[i].attention[1] = i == 1 || i == 6 ? 5u : 1u;
        memcpy(tmotion_obj[i] + JOIN_ATTENTION, &vf[i].attention[0], 4);
        for (unsigned v = 0; v < 2; v++) {
            unsigned char *p = tmotion_block[i][v];
            memcpy(tmotion_obj[i] + JOIN_VIEW_SLOTS + v * 0x80u + JOIN_VIEW_POSE, &p, 8);
            memset(p, 0x11, 0x40);
        }
        if (i) { /* object 0x41: the session had no motion */
            const float cur[8] = {1, 0, 0, 0, 0, 0.25f, 0, 0}, other[8] = {2, 0, 0, 0, 0, 0.25f, 0, 0};
            vm[i - 1].portable = 0x41u + i;
            memcpy(vm[i - 1].motion[0], cur, sizeof(cur));
            memcpy(vm[i - 1].motion[1], other, sizeof(other));
        }
    }
    sp[0].portable = 0x46; /* the parent of 0x45: due in T+1 */
    sp[0].kind = 2;
    sp[0].flags = 0x19;
    sp[0].klass = 0x79;
    memcpy(&sp[0].interval, &interval, 8);
    memcpy(&sp[0].last, &last, 8);
    sp[1].portable = 0x49; /* the parent of 0x48: in every step, no speeds */
    sp[1].flags = 0x4b;
    sp[1].klass = 0x79;
    memcpy(&sp[1].last, &now, 8);
    s.version = 13;
    s.gate.tick_hz = 20;
    memcpy(&s.gate.game, &now, 8);
    s.viewf = vf;
    s.nviewf = TMOTION;
    s.viewm = vm;
    s.nviewm = TMOTION - 1;
    s.spec = sp;
    s.nspec = 2;
    mine.ids = ids;
    mine.nids = TMOTION;
    free(join_gravp_set); /* the poses' set: object 0x47, both views, at the first boundary only */
    join_gravp_set = calloc(2, sizeof(*join_gravp_set));
    join_gravp_nset = join_gravp_setcap = 2;
    for (unsigned k = 0; k < 2; k++) {
        join_gravp_set[k].runtime = 0x407u;
        join_gravp_set[k].slot = k;
        join_gravp_set[k].extra = 1;
    }
    join_gravp_set_heads();
    join_admit_viewm(&s, &mine);
    join_motion_keep(&s, &mine);
    assert(join_motion_n == TMOTION && join_motion_asks.nspec == 1 && join_motion_cur == 1 && !join_motion[0].want && join_motion[6].want == &vm[5]);
    assert(tmotion_is(1, 1, 1) && tmotion_is(1, 0, 2) && tmotion_is(0, 0, 0));
    join_motion_back(&s, 501, 1, 100.05); /* nothing published: nothing apart */
    assert(!join_motion_apart && !join_motion_put && join_motion);
    join_motion_keep(&s, &mine); /* from T again */
    /* T+1: the load's publication into view 0; a player came near 0x43, and 0x44 has another parent */
    const uint32_t beside = 5;
    unsigned char *up = tmotion_obj[0];
    memcpy(tmotion_obj[2] + JOIN_ATTENTION, &beside, 4);
    memcpy(tmotion_obj[3] + JOIN_PARENT, &up, 8);
    tmotion_load(0, 9);
    join_motion_back(&s, 501, 1, 100.05);
    assert(join_motion_apart == 9 && join_motion_put == 5);
    assert(tmotion_is(7, 0, 2) && tmotion_is(8, 0, 2)); /* a request for places alone publishes no speed */
    assert(tmotion_is(0, 0, 0) && tmotion_is(5, 0, 2) && tmotion_is(6, 0, 2)); /* back: none, and the other view's */
    assert(tmotion_is(1, 0, 9) && tmotion_is(2, 0, 9) && tmotion_is(3, 0, 9) && tmotion_is(4, 0, 9)); /* left */
    /* T+2: view 1; the settled object's is X4's own from here on, and what was asked for once a second in T+1 is not due
     * now. X4 publishes view 0 of 0x41 anew: left */
    tmotion_load(1, 8);
    memcpy(tmotion_block[0][0] + JOIN_VIEWM_AT, tmotion_block[0][1] + JOIN_VIEWM_AT, JOIN_VIEWM_BYTES);
    join_motion_back(&s, 502, 2, 100.1);
    assert(join_motion_put == 10 && tmotion_is(0, 1, 0) && tmotion_is(5, 1, 1) && tmotion_is(4, 1, 1));
    assert(tmotion_is(0, 0, 8) && tmotion_is(6, 1, 8) && tmotion_is(1, 1, 8));
    assert(tmotion_is(4, 0, 9)); /* what the session published itself in T+1 */
    assert(!join_motion && !join_motion_n && !join_motion_asks.spec); /* the lists are gone after the second step */
    for (unsigned i = 0; i < TMOTION; i++) {
        assert(tmotion_block[i][0][0x3f] == 0x11 && tmotion_block[i][1][0x3f] == 0x11); /* the poses' own way */
    }
    join_motion_back(&s, 502, 2, 100.1);
    assert(join_motion_put == 10);
    /* a pose the restore gave up keeps X4's motion too; an old session's package (no VIEWM): nothing is kept */
    join_motion_keep(&s, &mine);
    join_gravp_set[0].dropped = 1;
    tmotion_load(0, 9);
    join_motion_back(&s, 501, 1, 100.05);
    assert(tmotion_is(6, 0, 9) && tmotion_is(5, 0, 2));
    s.nviewm = 0;
    join_motion_keep(&s, &mine);
    assert(!join_motion);
    /* a one-shot request runs in two steps from -1, in one from -0.5 */
    const double two = -1.0, once = -0.5;
    sp[0].flags = sp[1].flags = 0x19;
    memcpy(&sp[0].interval, &two, 8);
    memcpy(&sp[1].interval, &once, 8);
    join_motion_ask(&s);
    assert(join_motion_asks.nspec == 2);
    join_motion_asked(100.05);
    assert(join_motion_asks.nspec == 1 && join_motion_asks.spec[0].portable == 0x46 &&
           !memcmp(&join_motion_asks.spec[0].interval, &once, 8));
    join_motion_asked(100.1);
    assert(!join_motion_asks.nspec);
    join_motion_forget();
    free(join_gravp_set);
    join_gravp_set = NULL;
    join_gravp_nset = join_gravp_setcap = 0;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    memcpy(X4P(JOIN_VIEW_INDEX), &saved_view, 4);
    printf("join motion back: what the load publishes over the session's speeds in T+1 and T+2 is put back, each view "
           "once, a settled one with its pose; near a player, moved, or published by the session: left PASS\n");
}
/* AVDC. One steering model and one spline in a batch, a linear model on the pending list. */
static uint64_t tavdc_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return 0x100000u | runtime;
}
static struct {
    _Alignas(16) unsigned char manager[0x240];
    _Alignas(16) unsigned char batch[JOIN_PATH_BATCH];
    _Alignas(16) unsigned char agent[3][0x1000];
    _Alignas(16) unsigned char owner[3][0x20];
    _Alignas(16) unsigned char model[3][0x480];
    _Alignas(16) unsigned char contact[2][JOIN_AVDC_CONTACT];
    tp_node sentinel[2], node[3];
} tavdc;

static void tavdc_times(double steer, double spline, double linear) {
    memcpy(tavdc.model[0] + JOIN_AVDC_STEER_TIME, &steer, 8);
    memcpy(tavdc.model[1] + JOIN_AVDC_SPLINE_TIME, &spline, 8);
    memcpy(tavdc.model[2] + JOIN_AVDC_STEER_TIME, &linear, 8);
}
static int tavdc_is(unsigned m, unsigned at, double want) {
    double v;
    memcpy(&v, tavdc.model[m] + at, 8);
    return v == want;
}
static void tavdc_setup(void) {
    memset(tavdc.manager, 0, sizeof(tavdc.manager));
    memset(tavdc.batch, 0, sizeof(tavdc.batch));
    memset(tavdc.agent, 0, sizeof(tavdc.agent));
    memset(tavdc.model, 0, sizeof(tavdc.model));
    memset(tavdc.contact, 0, sizeof(tavdc.contact));
    static const uint32_t kinds[3] = {JOIN_STEER_VTABLE, JOIN_SPLINE_VTABLE, JOIN_FLIGHT_LINEAR};
    for (unsigned i = 0; i < 3; ++i) {
        uint64_t runtime = 0x7000u + i;
        memcpy(tavdc.owner[i] + 8, &runtime, 8);
        *(uintptr_t *)(tavdc.agent[i] + PATH_DET_AGENT_OWNER) = (uintptr_t)tavdc.owner[i];
        *(uintptr_t *)(tavdc.agent[i] + JOIN_AGENT_MODEL) = (uintptr_t)tavdc.model[i];
        *(void **)tavdc.model[i] = X4P(kinds[i]);
        *(uintptr_t *)(tavdc.model[i] + JOIN_FLIGHT_OWNER) = (uintptr_t)tavdc.agent[i];
        tavdc.node[i].agent = (uintptr_t)tavdc.agent[i];
    }
    for (unsigned c = 0; c < 2; ++c) {
        uint64_t id = 0x7001u - c;
        memcpy(tavdc.contact[c], &id, 8);
        tavdc.contact[c][8] = 1;
        for (unsigned b = 0x10; b < 0x74; ++b) {
            tavdc.contact[c][b] = (unsigned char)(b + c);
        }
        uintptr_t begin = (uintptr_t)tavdc.contact[c];
        uintptr_t v[3] = {begin, begin + JOIN_AVDC_CONTACT, begin + JOIN_AVDC_CONTACT};
        memcpy(tavdc.model[c] + (c ? JOIN_AVDC_SPLINE_CONTACTS : JOIN_AVDC_STEER_CONTACTS), v, 24);
    }
    uintptr_t v0[2] = {(uintptr_t)tavdc.batch, (uintptr_t)tavdc.batch + JOIN_PATH_BATCH};
    uintptr_t v1[2] = {(uintptr_t)tavdc.batch, (uintptr_t)tavdc.batch};
    memcpy(tavdc.manager + JOIN_PATH_VECTORS, v0, 16);
    memcpy(tavdc.manager + JOIN_PATH_VECTORS + 0x18, v1, 16);
    tp_ring(&tavdc.sentinel[0]);
    tp_ring(&tavdc.sentinel[1]);
    tp_push(&tavdc.sentinel[0], &tavdc.node[0]);
    tp_push(&tavdc.sentinel[0], &tavdc.node[1]);
    *(uint64_t *)(tavdc.batch + 8) = 2;
    *(uintptr_t *)(tavdc.batch + 0x10) = (uintptr_t)&tavdc.sentinel[0];
    *(uintptr_t *)(tavdc.batch + 0x18) = (uintptr_t)&tavdc.node[0];
    tp_push(&tavdc.sentinel[1], &tavdc.node[2]);
    *(uint64_t *)(tavdc.manager + JOIN_PATH_PENDING) = 1;
    *(uintptr_t *)(tavdc.manager + JOIN_PATH_PENDING + 8) = (uintptr_t)&tavdc.sentinel[1];
    *(unsigned char **)X4P(JOIN_PATH_MANAGER) = tavdc.manager;
}
/* SJOB: a stand-in release list (its head word) and lock; the release records the slot and its job */
static _Alignas(16) unsigned char tsjob_list[16], tsjob_job[2][0x60];
static CRITICAL_SECTION tsjob_lock;
static uintptr_t tsjob_released[4];
static unsigned tsjob_n;
static void *tsjob_release(void *list, uintptr_t head, uintptr_t *slot) {
    assert(list == tsjob_list && head == *(uintptr_t *)tsjob_list && tsjob_n < 4);
    tsjob_released[tsjob_n++] = *slot;
    return NULL;
}
static int tjq_ask(uint64_t tick, char *why, size_t cap) {
    join_questions_ask(tick);
    return join_questions_pending(why, cap);
}
static void tavdc_check_digest(void) {
    /* A fixed answer shared with the Rust test. Padding is ignored, pose bytes are significant. */
    unsigned n = 0;
    assert(join_avdc_walk(0, &n) == 2 && n == 2);
    assert(join_avdc_items[0].contacts == 1 && join_avdc_items[1].contacts == 1);
    const uint64_t h0 = join_avdc_items[0].hash;
    assert(h0 == 0x1f41447208712099ULL && join_avdc_items[0].key == 0x107000u);
    tavdc.contact[0][0x0a] = 0x55;
    tavdc.contact[0][0x74] = 0x66;
    assert(join_avdc_walk(0, &n) == 2 && n == 2 && join_avdc_items[0].hash == h0);
    tavdc.contact[0][0x20] ^= 1;
    assert(join_avdc_walk(0, &n) == 2 && join_avdc_items[0].hash != h0);
    tavdc.contact[0][0x20] ^= 1;
}
static void test_join_avdc(void) {
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(JOIN_PATH_MANAGER), 8);
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_key = tavdc_key;
    const int based = join_rx.based, admitted = join_rx.admitted;
    join_rx.based = join_rx.admitted = 0;
    tavdc_setup();
    tavdc_check_digest();

    /* A session client invalidates both caches only at T, then reports T+1 without another write. */
    assert(join_avdc_on == 1);
    join_avdc_forgot = join_avdc_models_seen = join_avdc_rows = 0;
    tavdc_times(12.5, 7.0, 3.0);
    join_avdc_at = 1000;
    join_boundary(999);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, 12.5) && tavdc_is(1, JOIN_AVDC_SPLINE_TIME, 7.0));
    assert(join_avdc_at == 1000 && !join_avdc_rows);
    join_boundary(1000);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, -1.0) && tavdc_is(1, JOIN_AVDC_SPLINE_TIME, -1.0));
    assert(tavdc_is(2, JOIN_AVDC_STEER_TIME, 3.0));
    assert(join_avdc_forgot == 2 && join_avdc_models_seen == 2 && join_avdc_at == 1000);
    tavdc_times(13.0, 8.0, 3.0);
    join_boundary(1001);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, 13.0) && tavdc_is(1, JOIN_AVDC_SPLINE_TIME, 8.0));
    assert(!join_avdc_at && join_avdc_rows == 2);
    join_boundary(1002); /* the rows once more after T+2 */
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, 13.0) && join_avdc_rows == 3 && !join_avdc_t2);

    /* The switch also controls the joiner's admission. */
    join_avdc_on = 0;
    join_avdc_at = 2000;
    join_boundary(2000);
    join_boundary(2001);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, 13.0) && tavdc_is(1, JOIN_AVDC_SPLINE_TIME, 8.0));
    assert(join_avdc_forgot == 2 && !join_avdc_at);
    join_avdc_admit(500);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, 13.0));
    join_avdc_on = 1;
    join_avdc_admit(500);
    assert(tavdc_is(0, JOIN_AVDC_STEER_TIME, -1.0) && tavdc_is(1, JOIN_AVDC_SPLINE_TIME, -1.0));
    assert(join_avdc_forgot == 4);
    /* SJOB: the steering model's published job is released at the boundary after T (+0x388 0), an
     * unpublished one stays and is counted, the spline model's word is no job; off, nothing */
    InitializeCriticalSection(&tsjob_lock);
    *(uintptr_t *)tsjob_list = (uintptr_t)tsjob_list;
    tsjob_n = 0;
    join_sjob_lock_test = &tsjob_lock;
    join_sjob_list_test = tsjob_list;
    join_sjob_release_test = tsjob_release;
    memset(tsjob_job, 0, sizeof(tsjob_job));
    *(uint32_t *)(tsjob_job[0] + JOIN_SJOB_DONE) = 1;
    *(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) = (uintptr_t)tsjob_job[0];
    *(uintptr_t *)(tavdc.model[1] + JOIN_SJOB_AT) = (uintptr_t)tsjob_job[1];
    join_sjob_on = 0;
    join_avdc_at = 4000;
    join_boundary(4000);
    assert(*(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) && !tsjob_n);
    join_boundary(4001);
    join_sjob_on = 2;
    join_sjob_dropped = join_sjob_running = join_sjob_refused = 0;
    join_avdc_at = 5000;
    join_boundary(5000);
    assert(!*(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) && tsjob_n == 1 &&
           tsjob_released[0] == (uintptr_t)tsjob_job[0] && join_sjob_dropped == 1);
    /* a spline model: not a steering job */
    assert(*(uintptr_t *)(tavdc.model[1] + JOIN_SJOB_AT) == (uintptr_t)tsjob_job[1]);
    join_boundary(5001);
    *(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) = (uintptr_t)tsjob_job[1]; /* unpublished */
    join_avdc_at = 6000;
    join_boundary(6000);
    assert(*(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) == (uintptr_t)tsjob_job[1] &&
           join_sjob_running == 1 && tsjob_n == 1);
    join_boundary(6001);
    {
        char sjob_status[8192];
        assert(join_status(sjob_status, sizeof(sjob_status)) && strstr(sjob_status, " sjob=2:1:1:0:0 "));
    }
    /* busy: the steering models with a pending job are counted (the spline model's word is none) */
    join_sjob_on = 1;
    assert(join_sjob_count() == 1);
    *(uintptr_t *)(tavdc.model[0] + JOIN_SJOB_AT) = 0;
    assert(join_sjob_count() == 0);
    *(uintptr_t *)(tavdc.model[1] + JOIN_SJOB_AT) = 0;
    { /* route questions: a spline model's only; the save asked for again, then it goes ahead */
        static _Alignas(16) unsigned char cache[0x100], room[3][0x30], helper[3][0x20], crowd[3][0x10],
                agent[3][3 * JOIN_WALKER_AGENT_SIZE];
        char why[48] = "";
        *(uint64_t *)(tavdc.model[0] + JOIN_QUESTION_COUNT) = 3;
        assert(join_questions_open() == 0 && !tjq_ask(7000, why, sizeof(why)) && !why[0]);
        *(uint64_t *)(tavdc.model[1] + JOIN_QUESTION_COUNT) = 2;
        assert(join_questions_open() == 2);
        for (unsigned k = 0; k < JOIN_QUESTION_ASKS; k++) {
            assert(tjq_ask(7100 + 40 * k, why, sizeof(why)) &&
                   !strcmp(why, "path_questions:2,walkers:0,call:0"));
        }
        assert(!tjq_ask(7600, why, sizeof(why)));
        assert(tjq_ask(7640, why, sizeof(why)) && join_question_asks == 1);
        /* a later join, and a new session's first steps: counted from the start */
        assert(tjq_ask(7640 + JOIN_QUESTION_GAP + 1, why, sizeof(why)) && join_question_asks == 1);
        assert(tjq_ask(30, why, sizeof(why)) && join_question_asks == 1);
        *(uint64_t *)(tavdc.model[1] + JOIN_QUESTION_COUNT) = 0;
        assert(!tjq_ask(70, why, sizeof(why)) && !join_question_asks);
        /* walkers: active agents with a target, in every room; for fewer saves than a question */
        memset(cache, 0, sizeof(cache));
        memset(room, 0, sizeof(room));
        memset(agent, 0, sizeof(agent));
        join_walker_cache_test = cache;
        assert(!join_walkers());
        *(uintptr_t *)(cache + JOIN_WALKER_CACHE_MAP + 8) = (uintptr_t)room[0];
        *(uintptr_t *)(room[0] + 8) = (uintptr_t)room[1];
        *(uintptr_t *)(room[0] + 0x10) = (uintptr_t)room[2];
        for (unsigned k = 0; k < 3; k++) {
            *(uintptr_t *)(room[k] + 0x28) = k == 1 ? 0 : (uintptr_t)helper[k]; /* room 1: no helper yet */
            *(uintptr_t *)(helper[k] + JOIN_WALKER_HELPER_CROWD) = (uintptr_t)crowd[k];
            *(int32_t *)crowd[k] = 3;
            *(uintptr_t *)(crowd[k] + 8) = (uintptr_t)agent[k];
        }
        agent[0][0] = 1;                                                    /* stands */
        agent[0][JOIN_WALKER_AGENT_SIZE + JOIN_WALKER_AGENT_TARGET] = 2;    /* a free place's rest */
        assert(!join_walkers() && !tjq_ask(80, why, sizeof(why)));
        agent[0][2 * JOIN_WALKER_AGENT_SIZE] = 1;
        agent[0][2 * JOIN_WALKER_AGENT_SIZE + JOIN_WALKER_AGENT_TARGET] = 2;
        agent[2][0] = 1;
        agent[2][JOIN_WALKER_AGENT_TARGET] = 5;
        assert(join_walkers() == 2);
        for (unsigned k = 0; k < JOIN_WALKER_ASKS; k++) {
            assert(tjq_ask(120 + 40 * k, why, sizeof(why)) &&
                   !strcmp(why, "path_questions:0,walkers:2,call:0"));
        }
        assert(!tjq_ask(600, why, sizeof(why)) && !join_question_asks);
        /* two savers: declined alike without sector loading, never with it */
        const uint32_t mask = join_cap.mask;
        join_cap.mask = 3;
        join_question_split_test = 0;
        assert(tjq_ask(640, why, sizeof(why)) && join_busy_alike(640, "steer_jobs:1"));
        join_question_split_test = 2;
        assert(!tjq_ask(680, why, sizeof(why)) && !join_question_asks && !join_busy_alike(680, "steer_jobs:1"));
        join_cap.mask = 2; /* one saver */
        assert(tjq_ask(720, why, sizeof(why)) && join_busy_alike(720, "steer_jobs:1"));
        /* another reason declined between: its ask counts */
        join_questions_ask(760);
        assert(join_question_asks == 2);
        /* a call that waits for a player's answer: asked for again until the relay's limit is near */
        *(uintptr_t *)(cache + JOIN_WALKER_CACHE_MAP + 8) = 0;
        join_question_asks = 0;
        join_question_call_test = 1;
        for (unsigned k = 0; k < JOIN_CALL_ASKS; k++) {
            assert(tjq_ask(800 + 40 * k, why, sizeof(why)) &&
                   !strcmp(why, "path_questions:0,walkers:0,call:1"));
        }
        assert(!tjq_ask(1600, why, sizeof(why)) && !join_question_asks && JOIN_CALL_ASKS < 20u);
        assert(tjq_ask(1640, why, sizeof(why)));
        join_question_call_test = 0;
        assert(!tjq_ask(1680, why, sizeof(why)) && !join_question_asks);
        join_question_split_test = -1;
        join_cap.mask = mask;
        join_question_asks = 0;
        join_walker_cache_test = NULL;
        *(uint64_t *)(tavdc.model[0] + JOIN_QUESTION_COUNT) = 0;
        join_question_tick = 0;
    }
    join_sjob_lock_test = NULL;
    join_sjob_list_test = NULL;
    join_sjob_release_test = NULL;
    DeleteCriticalSection(&tsjob_lock);
    join_sjob_dropped = join_sjob_running = join_sjob_refused = 0;
    join_sjob_on = 2;
    /* the real step's sites: its bytes in this image (the pinned step) give the lock, the list and the
     * release */
    {
        void *lock = NULL, *release = NULL;
        unsigned char *list = NULL;
        if (join_sjob_sites(&lock, &list, &release)) {
            assert(X4R(list) == 0x3d74a10u && X4R(lock) == 0x3d749c0u && X4R(release) == 0xf27f30u);
        }
    }
    /* a T the client passed without its boundary is dropped */
    join_avdc_at = 3000;
    join_boundary(3005);
    assert(!join_avdc_at);
    char status[8192];
    assert(join_status(status, sizeof(status)) && strstr(status, " avdc=1:4:2:13 "));
    join_avdc_forgot = join_avdc_models_seen = join_avdc_rows = 0;
    join_avdc_t2 = 0;
    memcpy(X4P(JOIN_PATH_MANAGER), &saved_manager, 8);
    join_key = key;
    join_rx.based = based;
    join_rx.admitted = admitted;
    printf("join AVDC: T+1 cache refresh on session and joiner, switch off, portable contact digest PASS\n");
}
/* SRCS: keyed listeners (here components) with their sources in their +0x10 lists; the session's listener c
 * on a, the joiner's on b */
static struct {
    _Alignas(16) unsigned char obj[4][0x60];
    _Alignas(16) unsigned char table[2][16];
    _Alignas(16) unsigned char entry[2][0x28];
    _Alignas(16) unsigned char ent[4][2][JOIN_SRCS_ENTRY];
    unsigned char *vec[2][2];
    uintptr_t book[4][3];
    unsigned char *calls[8][2];
    uint32_t types[8];
    unsigned ncalls;
} tsrcs;
static void *tsrcs_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xb0u && runtime < 0xb4u ? tsrcs.obj[runtime - 0xb0u] : NULL;
}
static uint64_t tsrcs_key(uint64_t runtime, unsigned *klass) {
    *klass = WORLD_KEY_SAVED;
    return runtime + 0x1000u;
}
static void tsrcs_set(unsigned o, const unsigned *src, const uint64_t *bits,
                      unsigned n) { /* object o's +0x10 list: n sources */
    memset(tsrcs.ent[o], 0, sizeof(tsrcs.ent[o]));
    for (unsigned k = 0; k < n; k++) {
        unsigned char *x = tsrcs.obj[src[k]];
        memcpy(tsrcs.ent[o][k], &x, 8);
        memcpy(tsrcs.ent[o][k] + 8, &bits[k], 8);
    }
    tsrcs.book[o][0] = (uintptr_t)tsrcs.ent[o];
    tsrcs.book[o][1] = tsrcs.book[o][2] = (uintptr_t)tsrcs.ent[o] + (uintptr_t)n * JOIN_SRCS_ENTRY;
    uintptr_t b = (uintptr_t)tsrcs.book[o];
    memcpy(tsrcs.obj[o] + 0x10, &b, 8);
}
static void tsrcs_listen(unsigned source, unsigned slot, unsigned char *const *l,
                         unsigned n) { /* source's one type entry */
    uintptr_t t = (uintptr_t)tsrcs.table[slot], p = (uintptr_t)tsrcs.entry[slot];
    memcpy(tsrcs.obj[source] + 0x28, &t, 8);
    memcpy(tsrcs.table[slot], &p, 8);
    p += 0x28u;
    memcpy(tsrcs.table[slot] + 8, &p, 8);
    uint32_t type = 306;
    memcpy(tsrcs.entry[slot], &type, 4);
    for (unsigned k = 0; k < n; k++) {
        tsrcs.vec[slot][k] = l[k];
    }
    p = (uintptr_t)tsrcs.vec[slot];
    memcpy(tsrcs.entry[slot] + 8, &p, 8);
    p += 8u * n;
    memcpy(tsrcs.entry[slot] + 0x10, &p, 8);
}
static int tsrcs_register(unsigned char *source, uint32_t type, unsigned char *listener) {
    tsrcs.calls[tsrcs.ncalls][0] = source;
    tsrcs.calls[tsrcs.ncalls][1] = listener;
    tsrcs.types[tsrcs.ncalls++] = type;
    return 1;
}
static void tsrcs_drop(unsigned char *source, unsigned char *listener) {
    tsrcs.calls[tsrcs.ncalls][0] = source;
    tsrcs.calls[tsrcs.ncalls][1] = listener;
    tsrcs.types[tsrcs.ncalls++] = 0xffffffffu;
}
static void test_join_srcs(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    int (*reg)(unsigned char *, uint32_t, unsigned char *) = join_srcs_register;
    void (*drop)(unsigned char *, unsigned char *) = join_srcs_drop;
    join_world_find = tsrcs_find;
    join_world_map = tsrcs.obj;
    join_key = tsrcs_key;
    join_srcs_register = tsrcs_register;
    join_srcs_drop = tsrcs_drop;
    const unsigned kinds = join_srcs_kinds;
    join_srcs_kinds |= 1u << 3; /* the fixture listeners are components */
    memset(tsrcs.obj, 0, sizeof(tsrcs.obj));
    for (unsigned k = 0; k < 4; k++) {
        uint64_t runtime = 0xb0u + k;
        memcpy(tsrcs.obj[k] + 8, &runtime, 8);
    }
    /* objects: 0 a, 1 b (sources), 2 c (the listener), 3 d (a second listener, on b and itself) */
    join_id_rec ids[4] = {
            {0xb0u, 0x10b0u, 0, 0}, {0xb1u, 0x10b1u, 0, 0}, {0xb2u, 0x10b2u, 0, 0}, {0xb3u, 0x10b3u, 0, 0}};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 4;
    /* the session: c on a, d on b (and its own entry, not recorded) */
    {
        const unsigned sc[1] = {0}, sd[2] = {1, 3};
        const uint64_t bc[1] = {1ull << 50}, bd[2] = {1ull << 50, 1ull << 5};
        tsrcs_set(2, sc, bc, 1);
        tsrcs_set(3, sd, bd, 2);
    }
    {
        unsigned char *l0[1] = {tsrcs.obj[2]}, *l1[1] = {tsrcs.obj[3]};
        tsrcs_listen(0, 0, l0, 1);
        tsrcs_listen(1, 1, l1, 1);
    }
    join_capture_srcs(&t);
    assert(t.nsrcs == 2 && t.srcs[0].kind == 3 && t.srcs[0].owner == 0x10b2u && t.srcs[0].source == 0x10b0u &&
           !t.srcs[0].index && !t.srcs[0].flags);
    assert(t.srcs[1].owner == 0x10b3u && t.srcs[1].source == 0x10b1u && !t.srcs[1].index);
    /* the joiner: c on b instead (types 50 and 51 there), d as the session's; b's vector holds both */
    {
        const unsigned sc[1] = {1};
        const uint64_t bc[1] = {3ull << 50};
        tsrcs_set(2, sc, bc, 1);
    }
    memset(tsrcs.obj[0] + 0x28, 0, 8);
    {
        unsigned char *l[2] = {tsrcs.obj[2], tsrcs.obj[3]};
        tsrcs_listen(1, 0, l, 2);
    }
    join_tables s;
    memset(&s, 0, sizeof(s));
    s.version = 13;
    s.srcs = t.srcs;
    s.nsrcs = t.nsrcs;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 4;
    tsrcs.ncalls = 0;
    join_srcs_on = 0;
    join_admit_srcs(&s, &mine);
    assert(!tsrcs.ncalls && !join_srcs_contexts);
    join_srcs_on = 1;
    join_admit_srcs(&s, &mine);
    assert(join_srcs_contexts == 2 && join_srcs_added == 2 && join_srcs_removed == 1 &&
           join_srcs_equal == 1 && !join_srcs_missing && !join_srcs_dup && !join_srcs_unmapped);
    assert(tsrcs.ncalls == 3 && tsrcs.calls[0][0] == tsrcs.obj[0] && tsrcs.calls[0][1] == tsrcs.obj[2] &&
           tsrcs.types[0] == 50u); /* a, its types */
    assert(tsrcs.calls[1][0] == tsrcs.obj[0] && tsrcs.types[1] == 51u);
    assert(tsrcs.calls[2][0] == tsrcs.obj[1] && tsrcs.calls[2][1] == tsrcs.obj[2] &&
           tsrcs.types[2] == 0xffffffffu); /* then b dropped */
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " srcs=1:2:2:1:1:0:0:0 ") &&
               strstr(status, " srcs_values=0:1 "));
    }
    assert(!join_srcs_values && join_srcs_valueless == 1); /* a component has no stack of values: counted */
#ifndef X4MP_RUST_JOIN_WORLD
    assert(join_srcs_notes == 1); /* and named in a row */
#endif
    { /* the values the conditions compare: a stack of two scripts, 2 + 3 for handlers, 2 for the block */
        static _Alignas(16) unsigned char stack[0xd0], ctx[2][0x200], script[2][0x260];
        static uint64_t value[7][2];
        const uint64_t base[2] = {0, 2}, handlers[2] = {2, 3};
        const uintptr_t v[2] = {(uintptr_t)value, (uintptr_t)value + sizeof(value)};
        unsigned char *top = ctx[1], *from = tsrcs.obj[1], *to = tsrcs.obj[0], *none = tsrcs.obj[3];
        for (unsigned k = 0; k < 2u; k++) {
            unsigned char *st = stack, *sc = script[k];
            memcpy(ctx[k] + JOIN_SRCS_STACK, &st, 8);
            memcpy(ctx[k] + JOIN_SRCS_SCRIPT, &sc, 8);
            memcpy(ctx[k] + JOIN_SRCS_BASE, &base[k], 8);
            memcpy(script[k] + JOIN_SRCS_HANDLERS, &handlers[k], 8);
        }
        memcpy(stack + JOIN_SRCS_TOP, &top, 8);
        memcpy(stack + JOIN_SRCS_VALUES, v, 16);
        for (unsigned k = 0; k < 7u; k++) {
            value[k][0] = JOIN_SRCS_COMPONENT;
            value[k][1] = 0xb1u;
        }
        value[1][0] = 0x57u; /* a list, whatever its bits say */
        value[3][1] = 0xb2u; /* another object */
        assert(join_srcs_revalue(2, stack, from, to) == 3u && value[0][1] == 0xb0u && value[1][1] == 0xb1u &&
               value[2][1] == 0xb0u && value[3][1] == 0xb2u && value[4][1] == 0xb0u && value[5][1] == 0xb1u &&
               value[6][1] == 0xb1u); /* the handlers' of both scripts, not the block's */
        assert(join_srcs_revalue(1, ctx[0], from, to) == 0u); /* it does not block: the other runs */
        assert(join_srcs_revalue(1, ctx[1], from, to) == 2u && value[5][1] == 0xb0u && value[6][1] == 0xb0u &&
               value[1][1] == 0xb1u);
        assert(join_srcs_revalue(1, ctx[1], none, from) == 0u && join_srcs_revalue(3, stack, to, from) == 0u);
        const uint64_t beyond = 8;
        memcpy(ctx[1] + JOIN_SRCS_BASE, &beyond, 8); /* beyond the stack's end: nothing is touched */
        assert(join_srcs_revalue(2, stack, to, from) == 0u && join_srcs_revalue(1, ctx[1], to, from) == 0u &&
               value[0][1] == 0xb0u);
    }
    /* two sources the joiner's lacks against its one: left; a source of the session's the joiner lacks: left
     */
    join_srcs_rec u[2];
    u[0] = t.srcs[0];
    u[1] = t.srcs[0];
    u[1].source = 0x10b3u;
    u[1].index = 1;
    s.srcs = u;
    s.nsrcs = 2;
    tsrcs.ncalls = 0;
    join_admit_srcs(&s, &mine);
    assert(join_srcs_unmapped == 1 && !tsrcs.ncalls);
    u[1].source = 0x10b9u;
    join_admit_srcs(&s, &mine);
    assert(join_srcs_unmapped == 1 && !tsrcs.ncalls);
    /* a listener the joiner does not have: missing */
    u[0].owner = u[1].owner = 0x10b9u;
    join_admit_srcs(&s, &mine);
    assert(join_srcs_missing == 1 && !tsrcs.ncalls);
    { /* the listener set across its growth: 200000 distinct pointers, each added twice */
        join_srcs_set set = {0};
        uint32_t fresh = 0;
        for (uint32_t r = 0; r < 2u; r++) {
            for (uintptr_t k = 1; k <= 200000u; k++) {
                const int a = join_srcs_set_add(&set, k * 0x40u);
                assert(a >= 0);
                fresh += (uint32_t)a;
            }
        }
        assert(fresh == 200000u && set.n == 200000u && set.cap >= 400000u);
        free(set.slot);
    }
    join_srcs_on = 0;
    free(t.srcs);
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    join_srcs_register = reg;
    join_srcs_drop = drop;
    join_srcs_kinds = kinds;
    printf("join SRCS: each keyed listener's sources from its own list by portable ID, a one-source move registered for the types "
           "of its entry and the old source dropped, equal, left and missing PASS\n");
}
/* NPCA: a person its script has ended (lifecycle 2) and still holds. X4 saves it, and the load makes it alive. */
static struct {
    _Alignas(16) unsigned char obj[4][0x700];
    int gone; /* the object the joiner does not have; -1: none */
} tended;
static void *tended_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0xc0u && runtime < 0xc4u && (int)(runtime - 0xc0u) != tended.gone ? tended.obj[runtime - 0xc0u]
                                                                                       : NULL;
}
static void test_join_ended(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const int on = join_npca_on;
    static unsigned char anim[0x200];
    const uintptr_t vt = (uintptr_t)X4P(JOIN_CONN_NPC_VTABLE);
    unsigned char *state = anim;
    join_world_find = tended_find;
    join_world_map = tended.obj;
    memset(&tended, 0, sizeof(tended));
    tended.gone = -1;
    for (unsigned k = 0; k < 4; k++) {
        const uint64_t runtime = 0xc0u + k;
        memcpy(tended.obj[k], &vt, 8);
        memcpy(tended.obj[k] + 8, &runtime, 8);
        memset(tended.obj[k] + 0x5b0, 0x30 + (int)k, 48);
    }
    /* the session: 0 ended, 1 alive and idle, 2 alive and active, 3 ended and no longer in the save */
    tended.obj[0][0xd3] = tended.obj[3][0xd3] = 2;
    tended.obj[0][0x370] = 1;
    tended.obj[2][0x370] = 1;
    memcpy(tended.obj[2] + 0x5a0, &state, 8);
    join_id_rec ids[4] = {
            {0xc0u, 0x10c0u, 0, 0}, {0xc1u, 0x10c1u, 0, 0}, {0xc2u, 0x10c2u, 0, 0}, {0xc3u, 0x10c3u, 0, 0}};
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    t.version = 13;
    t.ids = ids;
    t.nids = 4;
    join_capture_npca(&t);
    assert(t.nnpca == 3 && t.npca[0].portable == 0x10c0u && t.npca[0].flags == 4u && !t.npca[0].stamps[0] &&
           t.npca[1].portable == 0x10c2u && t.npca[1].flags == 3u && t.npca[1].stamps[0] == 0x32 &&
           t.npca[2].portable == 0x10c3u && t.npca[2].flags == 4u);
    /* the joiner: 0 alive again, 2 as in the session, 3 not there */
    static unsigned char before[0x700];
    tended.obj[0][0xd3] = 0;
    tended.gone = 3;
    memcpy(before, tended.obj[0], sizeof(before));
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 3;
    join_npca_on = 1;
    join_admit_npca(&t, &mine);
    assert(tended.obj[0][0xd3] == 2 && !tended.obj[1][0xd3] && !tended.obj[2][0xd3]);
    before[0xd3] = 2;
    assert(!memcmp(before, tended.obj[0], sizeof(before))); /* its life and nothing else */
    assert(join_npca_written == 1 && join_npca_equal == 1 && !join_npca_missing && !join_npca_started &&
           !join_npca_failed);
    join_admit_npca(&t, &mine);
    assert(!join_npca_written && join_npca_equal == 2);
    /* off: nothing is touched */
    tended.obj[0][0xd3] = 0;
    join_npca_on = 0;
    join_admit_npca(&t, &mine);
    assert(!tended.obj[0][0xd3] && !join_npca_written);
    join_npca_on = on;
    free(t.npca);
    join_world_find = find;
    join_world_map = map;
    printf("join NPCA: a person ended by its script and still held is ended at the joiner too, one not in the save is no "
           "fault, a living one keeps its rule PASS\n");
}
/* AGCB for a nav ship: written only with join_agcb_nav_on. */
static struct {
    _Alignas(16) unsigned char obj[0x300];
    _Alignas(16) unsigned char ctl[0x80];
    _Alignas(16) unsigned char agent[0x1000];
    unsigned char *objs[1];
} tagcb;
static void *tagcb_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81u ? tagcb.objs[0] : NULL;
}
/* native_gate_join_probe_roles: two different cached hits. The next upkeep copies the selected bank without
 * casting. The capture and admission must agree on that bank for all four selector combinations. */
static void test_join_probe_roles(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    const uint32_t rd = *(uint32_t *)X4P(JOIN_PARAM_READ_INDEX),
                   wr = *(uint32_t *)X4P(JOIN_PARAM_WRITE_INDEX);
    const uint32_t cap = join_agcb_capn;
    char fault[sizeof(join_fault)];
    memcpy(fault, join_fault, sizeof(fault));
    join_key = tj_key_of;
    join_probe_roles_on = 1;
    const uint64_t targets[2] = {0x82, 0x83}, local[2] = {0x92, 0x93};
    join_id_rec ids[] = {{0x81, 0x100081, 0, 0}, {0x92, 0x100082, 0, 0}, {0x93, 0x100083, 0, 0}};
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    mine.ids = ids;
    mine.nids = 3;
    unsigned char *block = tagcb.agent + JOIN_AGCB_AT;
    static join_agcb_rec canonical;
    memset(&canonical, 0, sizeof(canonical));
    for (unsigned host = 0; host < 2; host++) {
        join_tables s;
        memset(&s, 0, sizeof(s));
        join_agcb_capn = 0;
        tw_phase(host == 0);
        memset(block, 0x17, JOIN_AGCB_BYTES);
        for (unsigned i = 0; i < 2; i++) {
            const unsigned role = i ^ host;
            memset(block + JOIN_PROBE_VECTORS + i * JOIN_PROBE_BANK, 0x40 + role, JOIN_PROBE_BANK);
            memcpy(block + JOIN_PROBE_TARGET + 8 * i, &targets[role], 8);
            memset(block + JOIN_PROBE_POINT + 16 * i, 0x70 + role, 16);
        }
        memset(block + JOIN_PROBE_BYTES, 0xa0 + host, 16);
        assert(join_capture_agcb(&s, tagcb.ctl, 0x100081) && s.nagcb == 1 &&
               s.flags == JOIN_FLAG_PROBE_ROLES);
        if (!host) {
            canonical = s.agcb[0];
        }
        assert(!memcmp(&canonical, s.agcb, sizeof(canonical)));
        char why[64];
        join_probe_roles_on = 0;
        assert(join_config_refused(&s, why, sizeof(why)) && !strcmp(why, "probe_roles"));
        join_probe_roles_on = 1;
        for (unsigned guest = 0; guest < 2; guest++) {
            tw_phase(guest == 0);
            memset(block, 0xcd, JOIN_AGCB_BYTES);
            join_admit_agcb(&s, &mine);
            assert(block[0] == 0x17 && block[JOIN_NAV_PROBE_DUE] == 0x17);
            for (unsigned i = 0; i < 2; i++) {
                const unsigned role = i ^ guest;
                const unsigned char *v = block + JOIN_PROBE_VECTORS + i * JOIN_PROBE_BANK;
                assert(v[0] == 0x40 + role && v[JOIN_PROBE_BANK - 1] == 0x40 + role);
                assert(!memcmp(block + JOIN_PROBE_TARGET + 8 * i, &local[role], 8));
                assert(block[JOIN_PROBE_POINT + 16 * i] == 0x70 + role);
            }
            assert(block[JOIN_PROBE_BYTES] == 0xcd && block[JOIN_AGCB_BYTES - 1] == 0xcd);
            assert(!memcmp(&canonical, s.agcb, sizeof(canonical)));
        }
        /* An unmapped target must not resolve to a different object with the same runtime ID. */
        mine.nids = 1;
        join_admit_agcb(&s, &mine);
        mine.nids = 3;
        const uint64_t absent[2] = {0, 0};
        assert(!memcmp(block + JOIN_PROBE_TARGET, absent, sizeof(absent)));
        *(uint32_t *)X4P(JOIN_PARAM_WRITE_INDEX) = 1;
        const uint64_t missing = join_agcb_missing;
        block[0] = 0;
        join_admit_agcb(&s, &mine);
        assert(!block[0] && join_agcb_missing == missing + 1);
        assert(!join_capture_agcb(&s, tagcb.ctl, 0x100081) && s.nagcb == 1);
        free(s.agcb);
    }
    *(uint32_t *)X4P(JOIN_PARAM_READ_INDEX) = rd;
    *(uint32_t *)X4P(JOIN_PARAM_WRITE_INDEX) = wr;
    join_key = key;
    join_probe_roles_on = 0;
    join_agcb_capn = cap;
    memcpy(join_fault, fault, sizeof(fault));
    printf("join probes: both selectors, cached hits and targets by role, pathing vector left alone PASS\n");
}
/* JOIN_AVDC_FRAME (join_dock_frame, release 7c62b241c): an Agent's references in read/write order by the read
 * selector, each as a portable key, the pending transitions' counts raw; bounded, refused without an Agent, a
 * selector past 1 or room for the row. */
static void test_join_dock_frame(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    static _Alignas(16) unsigned char agent[0x1000];
    char out[384];
    join_key = tj_key_of;
    memset(agent, 0, sizeof(agent));
    agent[0xf48] = 0x82;
    agent[JOIN_AGENT_FORCED_REF] = 0x83;
    agent[0xb80] = 0x84;
    agent[0xb88] = 0x85;
    agent[0xed0] = 0x86;
    agent[0xed8] = 3;
    agent[0xb80 + WORLD_NAV_BANK_BYTES] = 0x87;
    agent[0xee8] = 5;
    assert(!join_dock_frame(NULL, 0, out, sizeof(out)) && !join_dock_frame(agent, 2, out, sizeof(out)));
    assert(!join_dock_frame(agent, 1, out, 16) && join_dock_frame(agent, 1, out, sizeof(out)));
    assert(strstr(
            out,
            "active=100082 fallback=0 forced=100083 rd=100087/0/0/5 wr=100084/100085/100086/3 unknown=0"));
    assert(join_dock_frame(agent, 0, out, sizeof(out)) &&
           strstr(out, "rd=100084/100085/100086/3 wr=100087/0/0/5"));
    join_key = key;
    printf("join dock frame: references by the read selector as portable keys, bounded PASS (synthetic)\n");
}
/* The approach in the JOIN_AVDC_FRAME rows (join_dock_approach, release b77be793d). Steering points and waypoints
 * are separate sources. A published pose uses only xyz from each vector, and a broken chain must be bounded. */
static void test_join_dock_approach(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *const saved_obj = tagcb.objs[0];
    static _Alignas(16) unsigned char ship[0x400], agent[0x1000], model[0x400];
    _Alignas(16) unsigned char area[16] = {0}, pose[64] = {0}, other[64] = {0};
    _Alignas(16) unsigned char waypoint[JOIN_AGENT_WAYPOINT] = {0}, steering[JOIN_AGENT_WAYPOINT] = {0};
    char out[256], frame[640];
    uint64_t h = 0, g = 0;
    const uint32_t saved_view = *(uint32_t *)X4P(X4_RVA_COMPONENT_VIEW_CACHE_INDEX);
    memset(ship, 0, sizeof(ship));
    memset(agent, 0, sizeof(agent));
    memset(model, 0, sizeof(model));
    join_key = tj_key_of;
    join_world_find = tagcb_find;
    join_world_map = tagcb.objs;
    tagcb.objs[0] = ship;
    *(uint64_t *)(ship + 8) = 0x81u;
    *(void **)(agent + PATH_DET_AGENT_OWNER) = ship;
    *(void **)(agent + JOIN_AGENT_MODEL) = model;
    *(void **)(model + JOIN_FLIGHT_OWNER) = agent;
    *(void **)model = X4P(JOIN_STEER_VTABLE);
    *(uint32_t *)X4P(X4_RVA_COMPONENT_VIEW_CACHE_INDEX) = 0;
    *(uint64_t *)(area + 8) = 0x80;
    *(uint64_t *)(agent + x4_agent_route_id_words[0]) = 0x80;
    *(void **)(ship + 0xe0) = area;
    *(void **)(ship + 0x108) = pose;
    *(void **)(ship + 0x160) = area;
    *(void **)(ship + 0x188) = other;
    assert(join_dock_published(ship, 0x80, 0, &h));
    other[12] = 1;
    other[60] = 1;
    assert(join_dock_published(ship, 0x80, 1, &g) && h == g);
    other[32] = 1;
    assert(join_dock_published(ship, 0x80, 1, &g) && h != g);
    *(void **)(ship + 0x160) = ship;
    assert(!join_dock_published(ship, 0x80, 1, &g) && !join_dock_published(ship, 0x80, 2, &g));
    assert(join_dock_approach(agent, out, sizeof(out)) && strstr(out, "waypoint=0/0/0/0/0") &&
           strstr(out, "steering=0/0") && strstr(out, "unavailable=0"));
    assert(join_dock_frame(agent, 0, frame, sizeof(frame)) && strstr(frame, " waypoint=0/0/0/0/0") &&
           strstr(frame, "steering=0/0") && !strstr(frame, "approach_missing="));
    unsigned char **route = (unsigned char **)(agent + JOIN_AGENT_WAYPOINTS);
    unsigned char **path = (unsigned char **)(model + JOIN_STEER_PATH);
    route[0] = waypoint;
    route[1] = route[2] = waypoint + sizeof(waypoint);
    path[0] = steering;
    path[1] = path[2] = steering + sizeof(steering);
    assert(!join_dock_approach(agent, out, sizeof(out))); /* wrong point type */
    assert(join_dock_frame(agent, 0, frame, sizeof(frame)) && strstr(frame, " approach_missing=1"));
    *(void **)waypoint = *(void **)steering = X4P(JOIN_ROUTE_POINT_VT);
    *(uint64_t *)(waypoint + 0x10) = 0x82;
    *(uint64_t *)(steering + 0x10) = 0x83;
    waypoint[0x18] = 1;
    waypoint[0x60] = 0x32;
    waypoint[0x79] = 1;
    *(float *)(waypoint + 0x88) = 2.0f;
    *(float *)(waypoint + 0x8c) = 0.5f;
    assert(!join_dock_approach(agent, out, 10));
    assert(join_dock_approach(agent, out, sizeof(out)) && strstr(out, "waypoint=1/100082/32/1/1") &&
           strstr(out, "limits=40000000/3f000000 steering=1/100083") && strstr(out, "unavailable=2"));
    path[1]--;
    assert(!join_dock_approach(agent, out, sizeof(out))); /* partial steering entry */
    *(uint32_t *)X4P(X4_RVA_COMPONENT_VIEW_CACHE_INDEX) = saved_view;
    tagcb.objs[0] = saved_obj;
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    printf("join dock approach: waypoint and steering point apart, published poses by xyz, bounded chain PASS "
           "(synthetic)\n");
}
static void test_join_agcb_nav(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_world_find = tagcb_find;
    join_world_map = tagcb.objs;
    tagcb.objs[0] = tagcb.obj;
    memset(tagcb.obj, 0, sizeof(tagcb.obj));
    memset(tagcb.ctl, 0, sizeof(tagcb.ctl));
    memset(tagcb.agent, 0, sizeof(tagcb.agent));
    {
        uintptr_t c = (uintptr_t)tagcb.ctl, vt = (uintptr_t)X4P(JOIN_NAV_VTABLE), a = (uintptr_t)tagcb.agent;
        memcpy(tagcb.obj + JOIN_CONTROLLER, &c, 8);
        memcpy(tagcb.ctl, &vt, 8);
        memcpy(tagcb.ctl + 0x40, &a, 8);
        uint64_t rt = 0x81u;
        memcpy(tagcb.obj + 8, &rt, 8);
    }
    static join_agcb_rec rec[1];
    memset(rec, 0, sizeof(rec));
    rec[0].portable = 0x100081ull;
    for (unsigned k = 0; k < JOIN_AGCB_BYTES; k++) {
        rec[0].block[k] = (unsigned char)(k | 1u);
    }
    join_id_rec ids[1] = {{0x81ull, 0x100081ull, 0, 0}};
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.agcb = rec;
    s.nagcb = 1;
    mine.ids = ids;
    mine.nids = 1;
    join_agcb_written = join_agcb_equal = join_agcb_missing = 0;
    join_agcb_nav_on = 0;
    join_admit_agcb(&s, &mine);
    assert(!join_agcb_written && !join_agcb_equal && !join_agcb_missing &&
           !tagcb.agent[JOIN_AGCB_AT]); /* off: a nav ship's block left */
    join_agcb_nav_on = 1;
    join_admit_agcb(&s, &mine);
    assert(join_agcb_written == 1 && !memcmp(tagcb.agent + JOIN_AGCB_AT, rec[0].block, JOIN_AGCB_BYTES));
    join_admit_agcb(&s, &mine);
    assert(join_agcb_equal == 1);
    test_join_probe_roles();
    join_agcb_nav_on = 0;
    join_agcb_written = join_agcb_equal = join_agcb_missing = 0;
    join_world_find = find;
    join_world_map = map;
    printf("join AGCB nav: a nav ship's Agent block left without the option, written with it, equal again PASS\n");
}
static void test_join_warp(void) {
    twarp_build(0, 0x10);
    uint32_t n = 9;
    uint64_t time = 0;
    double want = 102.1, got_time;
    assert(join_warp_event(twarp_obj[0], 0, &n, &time) == twarp_ev[0][1] && n == 1);
    memcpy(&got_time, &time, 8);
    assert(got_time == want);
    assert(!join_warp_event(twarp_obj[0], 1, &n, NULL) && n == 1 &&
           !join_warp_event(twarp_obj[1], 0, &n, NULL) && !n); /* past the last; no tree */
    /* the capture: the schedule (leftmost +0x18 from the root, count +0x20) names source 0 */
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    unsigned char *head = join_evq_head_test;
    join_key = tconn_key;
    join_world_find = twarp_find;
    join_world_map = twarp_obj;
    memset(twarp_sched, 0, sizeof(twarp_sched));
    memset(twarp_snode, 0, sizeof(twarp_snode));
    join_evq_head_test = twarp_sched;
    {
        uint64_t one = 1;
        twarp_put(twarp_sched + (JOIN_EVQ_LEFT - JOIN_EVQ_ROOT), twarp_snode);
        memcpy(twarp_sched + (JOIN_EVQ_COUNT - JOIN_EVQ_ROOT), &one, 8);
    }
    twarp_put(twarp_snode + 0x28, twarp_obj[0]);
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_capture_warp(&t);
    assert(t.nwarp == 1 && t.warp[0].portable == 0x100081ull && !t.warp[0].index && !t.warp[0].flags &&
           !memcmp(t.warp[0].xform, twarp_xf[0], 0x40));
    memcpy(&got_time, &t.warp[0].time, 8);
    assert(got_time == want);
    /* the admission: the joiner's source 0 with another destination; a record of a source the joiner lacks:
     * missing */
    join_warp_rec s_rec[2];
    memcpy(s_rec, t.warp, sizeof(*t.warp));
    free(t.warp);
    s_rec[1] = s_rec[0];
    s_rec[1].portable = 0x100099ull;
    unsigned char session[0x40];
    memcpy(session, twarp_xf[0], 0x40);
    twarp_build(0, 0x55);
    join_id_rec ids[2] = {{0x81ull, 0x100081ull, 0, 0}, {0x91ull, 0x100091ull, 0, 0}};
    join_tables s, mine;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    s.warp = s_rec;
    s.nwarp = 2;
    mine.ids = ids;
    mine.nids = 2;
    join_warp_on = 0;
    join_admit_warp(&s, &mine);
    assert(!join_warp_written && !join_warp_equal && !join_warp_missing && twarp_xf[0][0] == 0x55);
    join_warp_on = 1;
    join_admit_warp(&s, &mine);
    assert(join_warp_written == 1 && !join_warp_equal && join_warp_missing == 1 && !join_warp_extra &&
           !memcmp(twarp_xf[0], session, 0x40));
    {
        char status[8192];
        assert(join_status(status, sizeof(status)) && strstr(status, " warp=1:1:0:1:0 "));
    }
    join_admit_warp(&s, &mine);
    assert(!join_warp_written && join_warp_equal == 1); /* again: equal */
    /* a second warp at the joiner's source the session had none of: extra */
    twarp_put(twarp_ev[0][0], X4P(JOIN_WARP_VTABLE));
    twarp_put(twarp_ev[0][0] + JOIN_WARP_XFORM, twarp_xf[1]);
    join_admit_warp(&s, &mine);
    assert(join_warp_extra == 1);
    /* the warp held by the boot event hold (a stand-in in the tree, the event kept): place 0 is the kept one
     */
    twarp_build(0, 0x55);
    static void *standin_vt[1];
    twarp_put(twarp_ev[0][1], standin_vt);
    {
        static unsigned char held[0x40], held_xf[0x40];
        memset(held, 0, sizeof(held));
        memset(held_xf, 0x66, sizeof(held_xf));
        twarp_put(held, X4P(JOIN_WARP_VTABLE));
        twarp_put(held + JOIN_WARP_XFORM, held_xf);
        join_bootev_item it = {twarp_obj[0], held, 102.1};
        join_bootev_items = &it;
        join_bootev_n = 1;
        uint32_t nh = 0;
        assert(join_bootev_warp(twarp_obj[0], 0, &nh) == held && nh == 1 &&
               !join_bootev_warp(twarp_obj[1], 0, &nh) && !nh);
        join_admit_warp(&s, &mine);
        assert(join_warp_written == 1 && !join_warp_extra && !memcmp(held_xf, session, 0x40) &&
               twarp_xf[0][0] == 0x55);
        join_bootev_items = NULL;
        join_bootev_n = 0;
    }
    join_warp_on = 0;
    join_key = key;
    join_world_find = find;
    join_world_map = map;
    join_evq_head_test = head;
    printf("join WARP: a source's pending warp by place (other events skipped, the tree walked), the capture by key and place with its due "
           "time, the admission's destination write, equal, missing and extra PASS\n");
}
/* ---- The rooms' crowds at a join (session/join/join/crowd_hold.h) ---- */

/* X4's calls played: people 5, 7, 9 in room 0x30, person 11 in room 0x20. */
#define TCROWD_PEOPLE 4u
static struct {
    _Alignas(16) unsigned char cache[0x100], node[2][0x30], helper[2][0x50], crowd[2][0x270],
            agent[2][4 * JOIN_WALKER_AGENT_SIZE], room[2][0x10], person[TCROWD_PEOPLE][0x430];
    unsigned hides, shows, takes, adds, lost, places; /* room 0x20 is a dock with places for people */
    int hidden, backwards;
    unsigned char walks[TCROWD_PEOPLE]; /* 1 walks */
    unsigned ends, told[TCROWD_PEOPLE]; /* who was told as which */
} tcrowd;
static const uint64_t tcrowd_ids[TCROWD_PEOPLE] = {5, 7, 9, 11};
static int32_t *tcrowd_index(unsigned i) {
    return (int32_t *)(void *)(tcrowd.person[i] + JOIN_CROWD_INDEX);
}
static unsigned char *tcrowd_agent(unsigned room, unsigned place) {
    return tcrowd.agent[room] + place * JOIN_WALKER_AGENT_SIZE;
}
static unsigned char *tcrowd_find(uint64_t id) {
    for (unsigned i = 0; i < TCROWD_PEOPLE; i++) {
        if (tcrowd_ids[i] == id) {
            return tcrowd.person[i];
        }
    }
    return id == 0x30 ? tcrowd.room[0] : id == 0x20 ? tcrowd.room[1] : NULL;
}
static unsigned tcrowd_who(const unsigned char *person) {
    return (unsigned)((size_t)(person - tcrowd.person[0]) / sizeof(tcrowd.person[0]));
}
static void tcrowd_take(unsigned char *person, unsigned char *room) {
    const unsigned i = tcrowd_who(person), r = i == 3u;
    assert(room == tcrowd.room[r] && *tcrowd_index(i) >= 0);
    tcrowd_agent(r, (unsigned)*tcrowd_index(i))[0] = 0;
    *tcrowd_index(i) = -1;
    ++tcrowd.takes;
}
/* As X4's addAgent: the lowest free place, and nobody while the lookup answers none. */
static void tcrowd_add(unsigned char *person) {
    const unsigned i = tcrowd_who(person), r = i == 3u;
    if (tcrowd.hidden) {
        ++tcrowd.lost;
        return;
    }
    for (unsigned k = 0; k < 4u && *tcrowd_index(i) < 0; k++) {
        if (!tcrowd_agent(r, k)[0]) {
            memset(tcrowd_agent(r, k), 0, JOIN_WALKER_AGENT_SIZE);
            tcrowd_agent(r, k)[0] = 1;
            memcpy(tcrowd_agent(r, k) + JOIN_CROWD_PERSON, &tcrowd_ids[i], 8);
            *tcrowd_index(i) = (int32_t)k;
            ++tcrowd.adds;
        }
    }
}
/* X4's check of a dock's places: the old ones go first, and a hidden room gets none. */
static void tcrowd_check_places(void) {
    tcrowd.places = tcrowd.hidden ? 0u : 6u;
}
/* The room's own order: another one on each client. */
static int tcrowd_fill(unsigned char *room) {
    for (unsigned k = 0; k < TCROWD_PEOPLE; k++) {
        const unsigned i = tcrowd.backwards ? TCROWD_PEOPLE - 1u - k : k;
        if (room == tcrowd.room[i == 3u]) {
            tcrowd_add(tcrowd.person[i]);
        }
    }
    if (room != tcrowd.room[1]) {
        return 0;
    }
    tcrowd_check_places();
    return 1;
}
static int tcrowd_hide(int on) {
    tcrowd.hidden = on;
    ++*(on ? &tcrowd.hides : &tcrowd.shows);
    return 1;
}
/* A walk ends only when the person is an agent again: the call takes X4's own place for them. */
static int tcrowd_end(unsigned char *person) {
    const unsigned i = tcrowd_who(person);
    if (!tcrowd.walks[i]) {
        return 0;
    }
    assert(*tcrowd_index(i) >= 0 && !tcrowd.hidden);
    tcrowd.walks[i] = 0;
    tcrowd.told[i] = ++tcrowd.ends;
    return 1;
}
static const join_crowd_calls tcrowd_calls = {tcrowd_find, tcrowd_take, tcrowd_add,
                                              tcrowd_fill, tcrowd_hide, tcrowd_end};
static void tcrowd_world(int backwards) {
    memset(&tcrowd, 0, sizeof(tcrowd));
    tcrowd.backwards = backwards;
    tcrowd.walks[0] = tcrowd.walks[2] = tcrowd.walks[3] = 1; /* 7 stands */
    for (unsigned i = 0; i < TCROWD_PEOPLE; i++) {
        *tcrowd_index(i) = -1;
    }
    *(uintptr_t *)(void *)(tcrowd.cache + JOIN_WALKER_CACHE_MAP + 8) = (uintptr_t)tcrowd.node[0];
    *(uintptr_t *)(void *)(tcrowd.node[0] + 8) = (uintptr_t)tcrowd.node[1];
    for (unsigned r = 0; r < 2u; r++) {
        *(uint64_t *)(void *)(tcrowd.node[r] + 0x20) = r ? 0x20u : 0x30u;
        *(uintptr_t *)(void *)(tcrowd.node[r] + 0x28) = (uintptr_t)tcrowd.helper[r];
        *(uintptr_t *)(void *)(tcrowd.helper[r] + JOIN_WALKER_HELPER_CROWD) = (uintptr_t)tcrowd.crowd[r];
        *(int32_t *)(void *)tcrowd.crowd[r] = 4;
        *(uintptr_t *)(void *)(tcrowd.crowd[r] + 8) = (uintptr_t)tcrowd.agent[r];
    }
}
static void tcrowd_check_back(double now) {
    const uint32_t first = 1;
    assert(*tcrowd_index(0) == 0 && *tcrowd_index(1) == 1 && *tcrowd_index(2) == 2 && *tcrowd_index(3) == 0);
    for (unsigned r = 0; r < 2u; r++) {
        assert(!memcmp(tcrowd.helper[r] + JOIN_CROWD_HELPER_TIME, &now, 8));
        for (unsigned q = 0; q < 8u; q++) {
            const unsigned char *query = tcrowd.crowd[r] + JOIN_CROWD_QUEUE + q * JOIN_CROWD_QUEUE_STRIDE;
            assert(!*(const uint32_t *)(const void *)query &&
                   !*(const uint64_t *)(const void *)(query + JOIN_CROWD_QUEUE_STATUS));
        }
        assert(!memcmp(tcrowd.crowd[r] + JOIN_CROWD_QUEUE_HANDLE, &first, 4) &&
               !*(uint32_t *)(void *)(tcrowd.crowd[r] + JOIN_CROWD_QUEUE_HANDLE + 8));
    }
    assert(!tcrowd.hidden && !join_crowd_until && !tcrowd.lost && tcrowd.places == 6u);
    /* nobody walks on, each told once, in one order on every client: room 0x20 is the tree's first */
    assert(tcrowd.ends == 3u && !tcrowd.walks[0] && !tcrowd.walks[2] && !tcrowd.walks[3] && !tcrowd.told[1]);
    assert(tcrowd.told[0] + 1u == tcrowd.told[2] && (tcrowd.told[3] == 1u || tcrowd.told[3] == 3u));
}
/* The walk's end goes through the person's own table, told and with the pose; without a walk or a table nothing is called. */
static struct {
    void *person;
    int calls, tell, pose, asked;
} tcrowd_told;
static _Alignas(16) unsigned char tcrowd_walk[0x100];
static void tcrowd_own_end(void *person, char tell, char pose) {
    tcrowd_told.person = person;
    tcrowd_told.tell = tell;
    tcrowd_told.pose = pose;
    tcrowd_told.asked = tcrowd_walk[JOIN_CROWD_ASKED];
    ++tcrowd_told.calls;
}
static void test_join_crowd_walk_end(void) {
    static uintptr_t table[JOIN_CROWD_WALK_END / 8u + 1u];
    static uintptr_t person[2];
    unsigned char *who = (unsigned char *)person;
    memset(&tcrowd_told, 0, sizeof(tcrowd_told));
    memset(tcrowd_walk, 0, sizeof(tcrowd_walk));
    assert(!join_crowd_walk_end(who, tcrowd_walk)); /* no table */
    person[0] = (uintptr_t)table;
    assert(!join_crowd_walk_end(who, tcrowd_walk) && !tcrowd_walk[JOIN_CROWD_ASKED]); /* an empty slot */
    table[JOIN_CROWD_WALK_END / 8u] = (uintptr_t)tcrowd_own_end;
    assert(!join_crowd_walk_end(who, NULL) && !tcrowd_told.calls); /* they stand */
    assert(join_crowd_walk_end(who, tcrowd_walk) && tcrowd_told.calls == 1 && tcrowd_told.person == who &&
           tcrowd_told.tell == 1 && tcrowd_told.pose == 1 && tcrowd_told.asked == 1);
}
static void test_join_crowd(void) {
    const join_crowd_calls *calls = join_crowd;
    test_join_crowd_walk_end();
    const unsigned char *cache = join_walker_cache_test;
    const int hold = join_shape_hold_on;
    const uint64_t gone = 99;
    join_crowd = &tcrowd_calls;
    join_walker_cache_test = tcrowd.cache;
    join_crowd_until = 0;
    /* the session: 9, 5, 7 came in that order, a place names a person who is gone, the queue is in use */
    tcrowd_world(0);
    tcrowd_add(tcrowd.person[2]);
    tcrowd_agent(0, 1)[0] = 1;
    memcpy(tcrowd_agent(0, 1) + JOIN_CROWD_PERSON, &gone, 8);
    tcrowd_add(tcrowd.person[0]);
    tcrowd_add(tcrowd.person[1]);
    tcrowd_add(tcrowd.person[3]);
    assert(*tcrowd_index(0) == 2 && *tcrowd_index(1) == 3 && *tcrowd_index(2) == 0);
    memset(tcrowd.crowd[0] + JOIN_CROWD_QUEUE, 0x11, 0x270u - JOIN_CROWD_QUEUE);
    join_shape_hold_on = 0; /* off: nothing is touched */
    join_crowd_out(800);
    join_crowd_back(900, 1.0);
    assert(!tcrowd.takes && !tcrowd.hides && !tcrowd.shows && !join_crowd_until);
    join_shape_hold_on = 1;
    join_crowd_out(800);
    assert(tcrowd.takes == 4 && tcrowd.hidden && join_crowd_until == 800u + JOIN_CROWD_STEPS);
    for (unsigned k = 0; k < 4u; k++) {
        assert(!tcrowd_agent(0, k)[0] && !tcrowd_agent(1, k)[0]);
    }
    assert(!join_walkers()); /* so no save waits for walkers */
    join_crowd_back(800u + JOIN_CROWD_STEPS - 1u, 7.0);
    assert(tcrowd.hidden && *tcrowd_index(0) == -1);
    join_crowd_back(800u + JOIN_CROWD_STEPS, 8.0);
    tcrowd_check_back(8.0);
    join_crowd_back(800u + JOIN_CROWD_STEPS + 1u, 9.0); /* once */
    tcrowd_check_back(8.0);
    /* the joiner: no room yet at T, the rooms built meanwhile, the people in another order */
    tcrowd_world(1);
    *(uintptr_t *)(void *)(tcrowd.cache + JOIN_WALKER_CACHE_MAP + 8) = 0;
    join_crowd_out(800);
    *(uintptr_t *)(void *)(tcrowd.cache + JOIN_WALKER_CACHE_MAP + 8) = (uintptr_t)tcrowd.node[0];
    tcrowd_check_places(); /* the joiner's dock is built while the lookup is hidden */
    assert(!tcrowd.takes && tcrowd.hidden && !tcrowd.places);
    join_crowd_back(800u + JOIN_CROWD_STEPS, 8.0);
    tcrowd_check_back(8.0);
    /* a later join within the hold: longer; a new round or the stop: X4's lookup back, nobody put back */
    join_crowd_out(900);
    join_crowd_out(905);
    assert(join_crowd_until == 905u + JOIN_CROWD_STEPS && tcrowd.hidden);
    join_crowd_restore();
    assert(!tcrowd.hidden && !join_crowd_until && *tcrowd_index(0) == -1);
    join_shape_hold_on = hold;
    join_walker_cache_test = cache;
    join_crowd = calls;
}
/* The numbers of orders (x4/id_maps/load.h) without X4 behind them: a join's calls leave its list alone. */
static void test_join_numbers_no_x4(void) {
    unsigned char *const prior = image;
    char was[8] = {0}, row[480] = {0};
    const DWORD was_set = GetEnvironmentVariableA("X4MP_JOIN_NUMBERS", was, sizeof(was));
    image = NULL;
    SetEnvironmentVariableA("X4MP_JOIN_NUMBERS", "1");
    x4own_join_arm(0);
    x4own_join_even(700); /* a PC that plays */
    assert(!x4own_join_word(700));
#ifdef X4_RUST_BRIDGE
    assert(x4own_join_text(row, sizeof(row)) > 0);
    assert(strstr(row, " state=0 ") && strstr(row, " used=0 free=0 next=0 "));
#else
    assert(!x4own_join_text(row, sizeof(row)));
#endif
    x4own_join_arm(2u << 16 | 5u); /* the one that joins: the host's list has two banks */
    x4own_join_begin();
    x4own_join_end(700);
    assert(!x4own_join_word(700));
#ifdef X4_RUST_BRIDGE
    assert(x4own_join_text(row, sizeof(row)) > 0 && strstr(row, " state=4 "));
#endif
    x4own_join_arm(0);
    x4vis_join_even(700); /* who sees what (players/factions/faction_present.h): no radar of X4's to ask */
#ifdef X4_RUST_BRIDGE
    assert(x4vis_join_text(row, sizeof(row)) > 0 && strstr(row, " state=0 radars=0 sources="));
#else
    assert(!x4vis_join_text(row, sizeof(row)));
#endif
    SetEnvironmentVariableA("X4MP_JOIN_NUMBERS", was_set ? was : NULL);
    image = prior;
    printf("join numbers: without X4's list nothing is touched, and the row says so PASS\n");
}
#include "x4/tests/join/test_behind_join.h"
static void test_join(void) {
    join_crowd = &tcrowd_calls; /* the boundaries below: no call into X4 */
    join_cues_update = tcues_update; /* nor into its scripts */
    test_join_crowd();
    test_join_numbers_no_x4();
    test_join_precise();
    test_join_towed();
    test_join_pickups();
    test_join_turns();
    test_join_fuses();
    test_join_clips();
    test_join_rows();
    test_join_scenes();
    test_join_stay();
    test_join_rock_cells();
    test_join_every_word();
    test_join_apart();
    test_join_golden();
    test_join_capture_restore();
    test_join_refusals();
    test_join_static_keys();
    test_join_activation_rows();
    test_join_waiting_docks();
    test_join_keep_stamps();
    test_join_gravd_keep();
    test_join_sref();
    test_join_pmod();
    test_join_need();
    test_join_acct();
    test_join_kids();
    test_join_door();
    test_join_dron();
    test_join_refp();
    test_join_spwn();
    test_join_dkey();
    test_join_doors();
    test_join_defr();
    test_join_trade_look();
    test_join_bclk();
    test_join_hwcf();
    test_join_turt();
    test_join_bayf();
    test_join_smov();
    test_join_stnw();
    test_join_rcnt_kept();
    test_join_rcnt_events();
    test_join_viewk_refs();
    test_join_config_refused();
    test_join_identities_and_wire();
    test_join_world();
    test_join_path_region();
    test_join_orders_pending();
    test_join_pord_drain();
    test_join_cues();
    test_join_scripts();
    test_join_reserved();
    test_join_spare_ships();
    test_join_omgs_write();
    test_join_resv();
    test_join_zref();
    test_join_pcsv();
    test_join_code_hold();
    test_join_gravp_restore();
    test_join_gravp_settled();
    test_join_lstn();
    test_join_fobj();
    test_join_anis();
    test_join_conn();
    test_join_bnds_layout();
    test_join_warp();
    test_join_attn_set();
    test_join_attn_parents();
    test_join_ares();
    test_join_undk();
    test_join_lines();
    test_join_avdc();
    test_join_viewm();
    test_join_plans();
    test_join_spoken();
    test_join_speakers();
    test_join_motion_back();
    test_join_evasion();
    test_join_gun_choice();
    test_join_gun_barrel();
    test_join_gun_load();
    test_join_gun_heat();
    test_join_missiles();
    test_join_noticed();
    test_join_srcs();
    test_join_ended();
    test_join_agcb_nav();
    test_join_dock_frame();
    test_join_dock_approach();
    join_crowd_until = 0;
    join_crowd = &join_crowd_x4;
}
