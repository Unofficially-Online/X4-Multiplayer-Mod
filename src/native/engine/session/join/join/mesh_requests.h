/* Join part: the nav meshes of rooms, alike on both sides of a join. Included by session/join/join.h only. */

/* An object at attention 9 or more asks AI::NavMeshCache for its room's mesh, and gives it back on the way down. The
 * load brings up a ship at 9 that the session holds at 8, so the admission takes it down again (attn_leave). X4's own
 * way down (0x1088050) takes the object out of the wanted set and drops a mesh that is there, but a request that still
 * waits stays: the cache's thread builds nothing before the first join, so every request of the load still waits.
 *
 * So the joiner would build it at T+1 or T+2. The session builds it when the ship goes up, or never; and its scripts put
 * people into the rooms when it does. Four rules make both sides build the same meshes in the same steps:
 *   the saver declines a T at which a request of the session's own waits (join_mesh_pending): no save holds it;
 *   the package names the builds of the meshes X4 holds at T, no others (join_mesh_held_terms): the joiner builds those
 *     again for the load's requests and leaves them out of its count; any other build is the session's too and counts;
 *   the admission takes a request back whose object does not want its mesh (join_mesh_requests_forget). X4's thread
 *     then stands before its take, since our gate keeps it there until the first join. If it held a build already, that
 *     request would stay (held);
 *   the admission asks for each mesh the session holds that the load did not ask for
 *     (join_mesh_requests_ask): in every join measured at a big station that was the part a player stands
 *     in, and the next rebuild of it did nothing at the joiner. */
#include "x4/navigation/room_mesh.h"
#define JOIN_MESH_WANTED 0x330u /* X4's sets of runtime IDs in the cache: a root at +8, the number at +0x28 */
#define JOIN_MESH_WAITING 0x220u /* four, by priority, under the lock at +0x1f0 */
#define JOIN_MESH_WAITING_EACH 0x40u
#define JOIN_MESH_WAITING_SETS 4u
#define JOIN_MESH_WAITING_LOCK 0x1f0u
#define JOIN_MESH_ID 0x20u     /* a node: parent, left +8, right +0x10, the ID */
#define JOIN_MESH_MAX 4096u    /* our bounds: requests of one set, nodes on one way down */
#define JOIN_MESH_DEPTH 64u
#define JOIN_MESH_ASKS 8u /* saves declined in a row at most, counted with the route questions' */
#define JOIN_MESH_ERASE 0xc9920u /* (set, &id): X4's erase of one ID; its first 16 bytes, the same in both builds: */
#define JOIN_MESH_ERASE_CODE 0x8b4820ec83485340ull
#define JOIN_MESH_ERASE_CODE_8 0xd98b4cd98b480841ull
typedef struct {
    uint32_t waiting, unwanted, erased, held, odd, missing, asked;
} join_mesh_counts;
static join_mesh_counts join_mesh; /* the last admission's */
static uint64_t join_mesh_ids[JOIN_MESH_MAX];
static unsigned char *join_mesh_cache_test; /* tests: the cache in place of X4's, without its lock */

static int join_mesh_erase_native(unsigned char *set, uint64_t id) {
    uint64_t code[2] = {0, 0};
    if (!join_read(X4P(JOIN_MESH_ERASE), code, sizeof(code)) || code[0] != JOIN_MESH_ERASE_CODE ||
        code[1] != JOIN_MESH_ERASE_CODE_8) {
        return 0;
    }
    return (((uint64_t (*)(void *, uint64_t *))(void *)(X4P(JOIN_MESH_ERASE)))(set, &id) & 0xffu) != 0;
}
static int (*join_mesh_erase)(unsigned char *, uint64_t) = join_mesh_erase_native; /* tests replace it */

/* Is the ID in the set? */
static int join_mesh_has(const unsigned char *set, uint64_t id) {
    const unsigned char *node = NULL;
    uint64_t at = 0;
    if (!join_read(set + 8, &node, 8)) {
        return 0;
    }
    for (unsigned i = 0; node && i < JOIN_MESH_DEPTH; i++) {
        if (!join_read(node + JOIN_MESH_ID, &at, 8) || at == id) {
            return at == id;
        }
        if (!join_read(node + (at < id ? 0x10 : 8), &node, 8)) {
            return 0;
        }
    }
    return 0;
}
/* The set's IDs into join_mesh_ids. A set we cannot read whole counts as odd. */
static uint32_t join_mesh_list(const unsigned char *set) {
    const unsigned char *stack[JOIN_MESH_DEPTH * 2u], *node = NULL;
    unsigned depth = 0;
    uint32_t n = 0;
    if (join_read(set + 8, &node, 8) && node) {
        stack[depth++] = node;
    }
    while (depth) {
        const unsigned char *child[2] = {NULL, NULL};
        node = stack[--depth];
        if (n == JOIN_MESH_MAX || depth + 2u > sizeof(stack) / sizeof(stack[0]) ||
            !join_read(node + 8, child, sizeof(child)) || !join_read(node + JOIN_MESH_ID, &join_mesh_ids[n], 8)) {
            ++join_mesh.odd;
            return 0;
        }
        ++n;
        for (unsigned k = 0; k < 2; k++) {
            if (child[k]) {
                stack[depth++] = child[k];
            }
        }
    }
    return n;
}
static unsigned char *join_mesh_cache(void) {
    unsigned char *cache = NULL;
    if (join_mesh_cache_test) {
        return join_mesh_cache_test;
    }
    return join_read(X4P(X4_RVA_NAV_MESH_CACHE_INSTANCE), &cache, 8) ? cache : NULL;
}
/* The saver at T: requests and rebuilds of the session that still wait. Such a build ends at T+1 or T+2, and a joiner
 * asks for it in another step or not at all: asked again later, but not for ever. */
static int join_mesh_pending(char *why, size_t cap) {
    const unsigned char *cache = nmesh_installed ? join_mesh_cache() : NULL;
    const int64_t waiting = cache ? nmesh_pending(cache) : 0;
    const uint32_t before = join_question_asks ? join_question_asks - 1u : 0;
    if (waiting > 0 && before < JOIN_MESH_ASKS) {
        snprintf(why, cap, "nav_meshes:%lld", (long long)waiting);
        return 1;
    }
    return 0;
}
/* What the count of builds calls the first build of this object's mesh; 0: the session has no name for it. */
static uint64_t join_mesh_term(uint64_t id) {
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t key = join_key(id, &klass);
    return klass == WORLD_KEY_NONE
                   ? 0
                   : nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, key), klass), NMESH_K_GENERATE);
}
/* The saver's package: of the n builds the session counted (known, sorted), those of the meshes X4 holds now, into out,
 * in the same order. A map we cannot read whole: all of them. */
static uint32_t join_mesh_held_terms(const uint64_t *known, uint32_t n, join_nmesh_rec *out) {
    unsigned char *cache = join_mesh_cache(), *held = n ? calloc(n, 1) : NULL;
    uint32_t meshes = 0, kept = 0;
    int whole = 0;
    if (cache && held) {
        CRITICAL_SECTION *lock =
                join_mesh_cache_test ? NULL : (CRITICAL_SECTION *)(void *)(cache + NMESH_MAP_LOCK);
        const uint32_t odd = join_mesh.odd;
        if (lock) {
            EnterCriticalSection(lock);
        }
        meshes = join_mesh_list(cache + NMESH_MAP);
        if (lock) {
            LeaveCriticalSection(lock);
        }
        whole = join_mesh.odd == odd;
        for (uint32_t i = 0; i < meshes; i++) {
            const int64_t k = nmesh_term_find(known, n, join_mesh_term(join_mesh_ids[i]));
            if (k >= 0) {
                held[k] = 1;
            }
        }
    }
    for (uint32_t i = 0; i < n; i++) {
        if (!whole || held[i]) {
            out[kept++].v = known[i];
        }
    }
    free(held);
    char row[160];
    const int len = snprintf(row, sizeof(row),
                             "JOIN_MESH_TERMS tick=%llu meshes=%u counted=%u named=%u whole=%d\r\n",
                             (unsigned long long)nmesh_join_tick, meshes, n, kept, whole);
    if (len > 0 && len < (int)sizeof(row)) {
        crash_note_write(row, len);
    }
    return kept;
}
/* In the admission, once the session's levels and its receipt are in. */
static void join_mesh_requests_forget(uint64_t tick) {
    unsigned char *cache = join_mesh_cache();
    char names[JOIN_MESH_DEPTH * 4u] = "";
    int at = 0;
    memset(&join_mesh, 0, sizeof(join_mesh));
    if (!cache) {
        return;
    }
    if (nmesh_lock_ready) { /* read before X4's lock is taken: the two are never held together */
        EnterCriticalSection(&nmesh_lock);
    }
    const int held = nmesh_held;
    const uint64_t held_id = held ? nmesh_held_id : 0;
    /* before its take, and our gate is shut until this thread opens it: it holds none and can take none */
    const int none = !held && nmesh_closed && !nmesh_joining &&
                     (nmesh_tstate == NS_TAKE_WAIT || nmesh_tstate == NS_PARKED);
    if (nmesh_lock_ready) {
        LeaveCriticalSection(&nmesh_lock);
    }
    CRITICAL_SECTION *lock =
            join_mesh_cache_test ? NULL : (CRITICAL_SECTION *)(void *)(cache + JOIN_MESH_WAITING_LOCK);
    if (lock) {
        EnterCriticalSection(lock);
    }
    for (unsigned s = 0; s < JOIN_MESH_WAITING_SETS; s++) {
        unsigned char *set = cache + JOIN_MESH_WAITING + s * JOIN_MESH_WAITING_EACH;
        const uint32_t n = join_mesh_list(set);
        join_mesh.waiting += n;
        for (uint32_t i = 0; i < n; i++) {
            const uint64_t id = join_mesh_ids[i];
            if (join_mesh_has(cache + JOIN_MESH_WANTED, id)) {
                continue;
            }
            ++join_mesh.unwanted;
            unsigned klass = WORLD_KEY_NONE;
            const uint64_t key = join_key(id, &klass);
            if ((!held && !none) || klass == WORLD_KEY_NONE) { /* it may be about to take one; or no name */
                ++join_mesh.odd;
            } else if (id == held_id) {
                ++join_mesh.held;
            } else if (!join_mesh_erase(set, id)) {
                ++join_mesh.odd;
            } else {
                ++join_mesh.erased;
                if (at >= 0 && at < (int)sizeof(names) - 20) {
                    at += snprintf(names + at, sizeof(names) - (size_t)at, "%s%llx", at ? "," : "",
                                   (unsigned long long)key);
                }
            }
        }
    }
    if (lock) {
        LeaveCriticalSection(lock);
    }
    char row[480];
    const int n = snprintf(row, sizeof(row),
                           "JOIN_MESH_REQUESTS tick=%llu waiting=%u unwanted=%u erased=%u held=%u odd=%u names=%s\r\n",
                           (unsigned long long)tick, join_mesh.waiting, join_mesh.unwanted, join_mesh.erased,
                           join_mesh.held, join_mesh.odd, names);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}

/* Ask for the session's meshes nobody asked for: `term` names the n it holds, `asked` marks those the load
 * wants. Only an object a player is near holds one, so the package's levels lead to them. */
static void join_mesh_ask_each(unsigned char *cache, const uint64_t *term, uint32_t n,
                               unsigned char *asked) {
    const join_tables *s = &join_rx.t;
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    if (join_world_ids(&mine)) {
        if (mine.nids > 1) {
            qsort(mine.ids, mine.nids, sizeof(*mine.ids), join_id_portable_cmp);
        }
        for (uint32_t i = 0; i < s->nattn; i++) {
            const int close = s->attn[i].level >= JOIN_ATTN_NEAR;
            const uint64_t id = close ? join_runtime_of(&mine, s->attn[i].portable) : 0;
            const int64_t k = id ? nmesh_term_find(term, n, join_mesh_term(id)) : -1;
            unsigned char *object = k >= 0 && !asked[k] ? join_object(id) : NULL;
            if (object && rmesh_ask(object) && join_mesh_has(cache + JOIN_MESH_WANTED, id)) {
                asked[k] = 1;
                ++join_mesh.asked;
            }
        }
    }
    join_tables_free(&mine);
}
/* In the admission, behind join_mesh_requests_forget: what the session holds and the load does not want. */
static void join_mesh_requests_ask(uint64_t tick, const uint64_t *term, uint32_t n) {
    unsigned char *cache = join_mesh_cache(), *asked = n ? calloc(n, 1) : NULL;
    if (!cache || !asked) {
        free(asked);
        return;
    }
    const uint32_t wanted = join_mesh_list(cache + JOIN_MESH_WANTED);
    uint32_t found = 0;
    for (uint32_t i = 0; i < wanted; i++) {
        const int64_t k = nmesh_term_find(term, n, join_mesh_term(join_mesh_ids[i]));
        if (k >= 0 && !asked[k]) {
            asked[k] = 1;
            ++found;
        }
    }
    join_mesh.missing = n - found;
    if (join_mesh.missing) {
        join_mesh_ask_each(cache, term, n, asked);
    }
    free(asked);
    char row[160];
    const int len = snprintf(row, sizeof(row),
                             "JOIN_MESH_ASKED tick=%llu session=%u load=%u missing=%u asked=%u\r\n",
                             (unsigned long long)tick, n, wanted, join_mesh.missing, join_mesh.asked);
    if (len > 0 && len < (int)sizeof(row)) {
        crash_note_write(row, len);
    }
}
