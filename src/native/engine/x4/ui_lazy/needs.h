/* The table of the wares a container needs, who asks X4 to fill it, and the menus' own copy.
 * The fill (container, a horizon in seconds or -1 for X4's own, 1, 0) writes two tables at the container, says in a
 * byte that they are up to date and answers the first, or an empty list for a container without needs. X4's menus read
 * the tables at the container and not the answer, so a menu's copy lies there while the menus work: from the question
 * to the end of X4's UI move, or to the probe's frame inside it, whichever comes first. The move may run on the HUD
 * helper (X4MP_PIPE_HUD): the copies belong to the thread it runs on, and only that thread makes them and ends them. */

/* The return address of a call site of the facts. */
#define UL_NEED_BACK(site) ((const unsigned char *)X4P((site) + 5u))
/* Containers with a menu's copy at one time; one more reads what the simulation left. */
#define UL_NEED_LENT 128u
/* The owner's alone, but for the counters. */
static struct {
    volatile LONG owner; /* the thread X4's UI move runs on, 0 outside it */
    int probe;           /* the probe's frame inside that move */
    unsigned count;
    struct {
        unsigned char *container;
        uint64_t id;
        void *tables[2]; /* the simulation's */
        unsigned char current;
    } lent[UL_NEED_LENT];
    uint64_t copies, none; /* copies made; questions outside the menus' move that found no table */
    LONGLONG ticks;        /* the performance counter's, in X4's fill for a copy */
    void (*drop)(void *);  /* tests: in place of X4's free */
    void *(*find)(uint64_t);
} ul_needs;

/* 1 for X4's own calls that leave their tables at the container. Not the question for another horizon, which puts
 * the container's tables back itself, and not a call of ours (the join makes a joiner's tables). */
static int ul_need_kept(const unsigned char *back) {
    return ul_rva(back) != 0xffffffffu && back != UL_NEED_BACK(X4_RVA_CONTAINER_STORAGE_FOR_TIME_NEEDS_CALL);
}
/* 1 for a player's order that cuts its limit to the table: a replayed one needs the table up to date. */
static uint64_t ul_need_order(const unsigned char *back) {
    return back == UL_NEED_BACK(X4_RVA_CONTAINER_SET_BUY_LIMIT_NEEDS_CALL) ||
           back == UL_NEED_BACK(X4_RVA_CONTAINER_SET_SELL_LIMIT_NEEDS_CALL);
}
/* A table of X4's, freed as 0x424240 frees the ones it made. */
static void ul_need_drop(void *table) {
    uint64_t room;
    void *entries;
    if (!table) {
        return;
    }
    if (ul_needs.drop) {
        ul_needs.drop(table);
        return;
    }
    memcpy(&room, (unsigned char *)table + X4_OFF_WARE_AMOUNTS_ROOM, 8);
    if (room != 2) {
        memcpy(&entries, table, 8);
        ((void (*)(void *, size_t, unsigned))(void *)(X4P(X4_RVA_S_MEM_SMEM_FREE)))(
                entries, ((size_t)room * X4_WARE_AMOUNTS_ENTRY_SIZE + 0x3fu) & ~(size_t)0x3f, 0x40u);
    }
    ((void (*)(void *))(void *)(X4P(X4_RVA_MEMORY_FREE)))(table);
}
static void *ul_need_object(uint64_t id) {
    if (ul_needs.find) {
        return ul_needs.find(id);
    }
    void *map = *(void **)(X4P(X4_RVA_UNIVERSE_ID_MAP));
    return map ? ((void *(*)(void *, uint64_t, unsigned))(void *)(X4P(X4_RVA_UNIVERSE_ID_MAP_FIND)))(map, id, 4u)
               : NULL;
}
/* The newest copy ends: the simulation's tables and byte lie at the container again. A container a menu made and took
 * away meanwhile (a preview) freed the copy itself. */
static void ul_need_return(void) {
    const unsigned i = --ul_needs.count;
    unsigned char *const c = ul_needs.lent[i].container;
    if (ul_need_object(ul_needs.lent[i].id) != c) {
        ul_need_drop(ul_needs.lent[i].tables[0]);
        ul_need_drop(ul_needs.lent[i].tables[1]);
        return;
    }
    void *copies[2];
    memcpy(&copies[0], c + X4_OFF_CONTAINER_NEEDS, 8);
    memcpy(&copies[1], c + X4_OFF_CONTAINER_NEEDS_SECOND, 8);
    memcpy(c + X4_OFF_CONTAINER_NEEDS, &ul_needs.lent[i].tables[0], 8);
    memcpy(c + X4_OFF_CONTAINER_NEEDS_SECOND, &ul_needs.lent[i].tables[1], 8);
    c[X4_OFF_CONTAINER_NEEDS_CURRENT] = ul_needs.lent[i].current;
    ul_need_drop(copies[0]);
    ul_need_drop(copies[1]);
}
static int ul_need_owner(void) {
    return ul_needs.owner == (LONG)GetCurrentThreadId();
}
static void ul_need_return_all(void) {
    while (ul_needs.count) {
        ul_need_return();
    }
}
/* A call of the simulation in the middle of the menus' move (none is known): its own tables first. */
static void ul_need_simulation(void) {
    if (ul_need_owner()) {
        ul_need_return_all();
    }
}
/* What lies at the container, or a list as X4's empty one is (its two entries lie in the list itself, none used). */
static void *ul_need_table(const unsigned char *container) {
    static uint64_t empty[X4_WARE_AMOUNTS_SIZE / 8u] = {[X4_OFF_WARE_AMOUNTS_ROOM / 8u] = 2};
    void *table = NULL;
    memcpy(&table, container + X4_OFF_CONTAINER_NEEDS, 8);
    return table ? table : empty;
}
/* A menu's question about tables that are not up to date: a copy of its own while the menus work. Outside their move
 * (a script event's Lua, the map's drawing) what the simulation left. */
static void *ul_need_answer(void *container, double horizon, uint64_t a3, uint64_t a4) {
    unsigned char *const c = container;
    unsigned i;
    uint64_t id;
    if (c[X4_OFF_CONTAINER_NEEDS_CURRENT]) {
        return ul_need_table(c);
    }
    memcpy(&id, c + 8, 8);
    if (!ul_need_owner() || ul_needs.probe || ul_needs.count == UL_NEED_LENT || ul_need_object(id) != c) {
        void *left = NULL;
        memcpy(&left, c + X4_OFF_CONTAINER_NEEDS, 8);
        ul_needs.none += !left;
        return ul_need_table(c);
    }
    i = ul_needs.count;
    ul_needs.lent[i].container = c;
    ul_needs.lent[i].id = id;
    ul_needs.lent[i].current = 0;
    memcpy(&ul_needs.lent[i].tables[0], c + X4_OFF_CONTAINER_NEEDS, 8);
    memcpy(&ul_needs.lent[i].tables[1], c + X4_OFF_CONTAINER_NEEDS_SECOND, 8);
    memset(c + X4_OFF_CONTAINER_NEEDS, 0, 8);
    memset(c + X4_OFF_CONTAINER_NEEDS_SECOND, 0, 8);
    ul_needs.count = i + 1;
    ++ul_needs.copies;
    LARGE_INTEGER from, to;
    QueryPerformanceCounter(&from);
    void *copy = ((ul_need_fn)(void *)ul_trampoline(UL_NEED))(container, horizon, a3, a4);
    QueryPerformanceCounter(&to);
    ul_needs.ticks += to.QuadPart - from.QuadPart;
    if (!c[X4_OFF_CONTAINER_NEEDS_CURRENT]) { /* X4 made none (a container on its way out) */
        ul_need_return();
        return ul_need_table(c);
    }
    return copy;
}
/* The time of the copies in microseconds. */
static uint64_t ul_need_us(void) {
    LARGE_INTEGER f;
    return QueryPerformanceFrequency(&f) && f.QuadPart ? (uint64_t)(ul_needs.ticks * 1000000 / f.QuadPart) : 0;
}
static void ul_need_clear(void) {
    ul_needs.copies = ul_needs.none = 0;
    ul_needs.ticks = 0;
}
/* uirep_ui_move: X4's outermost UI move begins or ends, on the thread it runs on. */
static void ul_need_ui(int enter) {
    const LONG here = (LONG)GetCurrentThreadId();
    if (enter) {
        if (!InterlockedCompareExchange(&ul_needs.owner, here, 0)) {
            ul_needs.probe = 0;
        }
    } else if (ul_need_owner()) {
        ul_need_return_all();
        InterlockedExchange(&ul_needs.owner, 0);
    }
}
/* gate.runtime_ids_probe: the probe's frame (it applies, every client alike) begins inside the menus' move, or ends. */
static void ul_need_probe(int on) {
    if (ul_need_owner()) {
        ul_need_return_all();
        ul_needs.probe = on;
    }
}
