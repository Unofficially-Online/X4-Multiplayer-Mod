/* A mesh the session holds and the load did not ask for (x4/navigation/room_mesh.h, used by
 * session/join/join/mesh_requests.h): asked for at the admission, once, and no other. Four objects:
 * 1 the load wants, 2 it does not, 3 the session holds none of, 4 the session holds and no player is near. */
static struct {
    unsigned char cache[0x400], node[2][0x28], object[5][0x10];
    unsigned calls;
    uint64_t last;
} tma;

static void *tma_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x8001 && runtime <= 0x8004 ? tma.object[runtime - 0x8000] : NULL;
}
static int tma_ids(join_tables *t) {
    t->ids = calloc(4, sizeof(*t->ids));
    t->nids = 4;
    for (uint32_t i = 0; i < 4; i++) {
        t->ids[i].runtime = 0x8004 - i;
        t->ids[i].portable = 0x108004 - i;
    }
    return 1;
}
/* X4's: into the wanted set (here: 0x8002 hangs right of 0x8001). */
static uint64_t tma_ask(unsigned char *object, uint32_t priority) {
    unsigned char *at = tma.node[1];
    assert(priority == RMESH_LAST);
    memcpy(&tma.last, object + 8, 8);
    memcpy(tma.node[1] + JOIN_MESH_ID, &tma.last, 8);
    memcpy(tma.node[0] + 0x10, &at, 8);
    ++tma.calls;
    return 0;
}
static uint64_t tma_term(uint64_t runtime) {
    return nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, runtime + 0x100000), WORLD_KEY_SAVED),
                     NMESH_K_GENERATE);
}
static int tma_order(const void *a, const void *b) {
    const uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}
static void tma_stand(void) {
    unsigned char *at = tma.node[0];
    const uint64_t first = 0x8001;
    memset(tma.cache, 0, sizeof(tma.cache));
    memset(tma.node, 0, sizeof(tma.node));
    memcpy(tma.cache + JOIN_MESH_WANTED + 8, &at, 8);
    memcpy(tma.node[0] + JOIN_MESH_ID, &first, 8);
    for (uint64_t k = 1; k < 5; k++) {
        const uint64_t id = 0x8000 + k;
        memcpy(tma.object[k] + 8, &id, 8);
    }
}
static void test_mesh_ask(void) {
    static join_attn_rec level[4] = {
            {0x108001, 0, 9, 0}, {0x108002, 0, 10, 0}, {0x108003, 0, 11, 0}, {0x108004, 0, 8, 0}};
    int (*ids)(join_tables *) = join_world_ids;
    const join_find_fn find = join_world_find;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    void *map = join_world_map;
    const join_tables t = join_rx.t;
    uint64_t term[3] = {tma_term(0x8001), tma_term(0x8002), tma_term(0x8004)};
    qsort(term, 3, sizeof(term[0]), tma_order);
    tma_stand();
    join_rx.t.attn = level;
    join_rx.t.nattn = 4;
    join_world_ids = tma_ids;
    join_world_find = tma_find;
    join_world_map = tma.cache;
    join_key = tj_key_of;
    join_mesh_cache_test = tma.cache;
    rmesh_ask_x4 = tma_ask;
    memset(&join_mesh, 0, sizeof(join_mesh));
    join_mesh_requests_ask(800, term, 3);
    assert(tma.calls == 1 && tma.last == 0x8002 && join_mesh.missing == 2 && join_mesh.asked == 1);
    memset(&join_mesh, 0, sizeof(join_mesh)); /* again: it is wanted now */
    join_mesh_requests_ask(801, term, 3);
    assert(tma.calls == 1 && join_mesh.missing == 1 && !join_mesh.asked);
    join_mesh_requests_ask(802, term, 0); /* the session holds none */
    assert(tma.calls == 1);
    rmesh_ask_x4 = NULL;
    join_mesh_cache_test = NULL;
    join_key = key;
    join_world_map = map;
    join_world_find = find;
    join_world_ids = ids;
    join_rx.t = t;
}
