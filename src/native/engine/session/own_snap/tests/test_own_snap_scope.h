/* own snap's scope (op 8): the exchange's key fold, the scope text, and op 4's kept identities. */
static void test_own_snap_walk(void);
static void test_own_snap_small_index(void);
static void test_own_snap_remove(void);
static void test_own_snap_make(void);
static void test_own_snap_zref(void);
static void test_own_snap_cut(void);
static void test_own_snap_scope(void) {
    test_own_snap_walk();
    test_own_snap_small_index();
    test_own_snap_remove();
    test_own_snap_make();
    test_own_snap_cut();
    /* the fold of tools/dev/native_gate_merge_far_core.lua K.key (tests/test_native_gate_merge_far.py: fold) */
    assert(own_snap_fold_key(0x16) == 0x16);
    assert(own_snap_fold_key(0xffffffffull) == 0xffffffffu);
    assert(own_snap_fold_key(0x80000038bef8ab3bull) ==
           0x80000000u + (uint32_t)(((0x80000038ull) * 31u + 0xbef8ab3bull) % 0x80000000u));
    assert(own_snap_fold_key(0x8000000100000021ull) == own_snap_fold_key(0x8000000200000002ull));
    assert(own_snap_scope_set("22,3221225472") && own_snap_scope_n == 2);
    assert(own_snap_scope_has(22) && own_snap_scope_has(3221225472u));
    assert(!own_snap_scope_has(0) && !own_snap_scope_has(23));
    assert(own_snap_scope_set("-") && own_snap_scope_n == 0);
    assert(own_snap_scope_set("") && own_snap_scope_n == 0);
    assert(!own_snap_scope_set("22,x") && own_snap_scope_n == 0);
    assert(!own_snap_scope_set("0") && own_snap_scope_n == 0); /* UNPLACED is never far */
    assert(!own_snap_scope_set("4294967296") && own_snap_scope_n == 0); /* above 2^32: not a folded key */
#ifdef X4_RUST_BRIDGE
    /* '@<slot>': the sectors that slot decides for (perf/sector_owner) */
    assert(SetEnvironmentVariableA("X4MP_SECTOR_OWNER", "22:1,3221225472:2,0x8000000100000021:1") &&
           x4sown_read());
    assert(own_snap_scope_set("@1") && own_snap_scope_n == 2 && own_snap_scope_has(22) &&
           own_snap_scope_has(own_snap_fold_key(0x8000000100000021ull)));
    assert(own_snap_scope_set("@2") && own_snap_scope_n == 1 && own_snap_scope_has(3221225472u));
    assert(own_snap_scope_set("@3") && own_snap_scope_n == 0);
    assert(!own_snap_scope_set("@") && !own_snap_scope_set("@9") && !own_snap_scope_set("@1,2"));
    assert(SetEnvironmentVariableA("X4MP_SECTOR_OWNER", NULL) && !x4sown_read());
#endif
    /* op 4 takes op 5's identities only at op 5's step, and those of its own scope */
    join_id_rec kept[2] = {{0x10, 0x20, WORLD_KEY_SAVED, 0}, {0x11, 0x21, WORLD_KEY_SAVED, 0}};
    own_snap_kept_ids = malloc(sizeof(kept));
    assert(own_snap_kept_ids);
    memcpy(own_snap_kept_ids, kept, sizeof(kept));
    own_snap_kept_n = 2;
    own_snap_kept_tick = 5430;
    join_tables t;
    memset(&t, 0, sizeof(t));
    own_snap_admit_tick = 5431;
    assert(!own_snap_kept_identities(&t) && !t.ids);
    own_snap_admit_tick = 5430;
    assert(own_snap_kept_identities(&t) && t.nids == 2 && t.ids[1].runtime == 0x11);
    free(t.ids);
    assert(!own_snap_scope_kept(5430)); /* no scope: the whole world */
    assert(own_snap_scope_set("22"));
    own_snap_kept_scope = own_snap_scope_hash();
    assert(own_snap_scope_kept(5430));
    const uint64_t of_22 = own_snap_scope_hash();
    assert(own_snap_scope_set("23") && own_snap_scope_hash() != of_22);
    assert(own_snap_scope_set("-"));
    free(own_snap_kept_ids);
    own_snap_kept_ids = NULL;
    own_snap_kept_n = 0;
    own_snap_kept_tick = own_snap_admit_tick = UINT64_MAX;
    /* ops 9 / 10: an index as hex and back, its step set to the host's */
    unsigned char idx[24 + sizeof(own_snap_ix)];
    memset(idx, 0, sizeof(idx));
    const uint64_t head[2] = {6001, 1};
    memcpy(idx, "X4OSKIX1", 8);
    memcpy(idx + 8, head, 16);
    for (size_t i = 24; i < sizeof(idx); i++) {
        idx[i] = (unsigned char)(i * 7u);
    }
    char *hex = own_snap_idx_hex(idx, sizeof(idx));
    assert(hex && strlen(hex) == 2 * sizeof(idx) && !memcmp(hex, "58344f534b495831", 16));
    size_t size = 0;
    unsigned char *back = own_snap_idx_unhex(hex, strlen(hex), 6030, &size);
    assert(back && size == sizeof(idx) && !memcmp(back + 16, idx + 16, size - 16));
    uint64_t at = 0;
    memcpy(&at, back + 8, 8);
    assert(at == 6030);
    free(back);
    assert(!own_snap_idx_unhex(hex, strlen(hex) - 2, 6030, &size)); /* one byte short: not an index */
    hex[0] = 'X';
    assert(!own_snap_idx_unhex(hex, strlen(hex), 6030, &size));
    free(hex);
    assert(!own_snap_idx_hex(idx, sizeof(idx) - 1));
    /* the own ship's guard (op 11): a node is within a target that is itself or one of its parents */
    static unsigned char child[0x80], ship[0x80];
    uintptr_t up = (uintptr_t)ship, none = 0;
    memcpy(child + OWN_SNAP_PARENT_OFFSET, &up, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &none, 8);
    assert(own_snap_within(child, (uintptr_t)ship) && own_snap_within(ship, (uintptr_t)ship));
    assert(!own_snap_within(ship, (uintptr_t)child) && !own_snap_within(NULL, (uintptr_t)ship));
}

/* the scope's walk DOWN: a synthetic world in owned memory (no X4 code runs): galaxy -> cluster ->
 * sectors A (key 22) and B (key 23); A -> zone -> ship -> part (no identity), B -> zone -> ship. Each object keeps its
 * children in one class bucket at +0xa8 as X4 does. The walk's identities equal the filter's; a refused table falls
 * back to the filter; an unknown sector too. */
typedef struct {
    unsigned char o[0x430]; /* an engine's fields, a turret's and a missile's, too */
    unsigned char table[0x18];
    unsigned char bucket[0x20];
    const unsigned char *kids[4];
    unsigned nk;
} test_osw_node;
static test_osw_node test_osw[9];
/* How hard two ships are to hit and since when is one number, whichever comes first; what is no ship has none. */
static _Alignas(16) unsigned char test_hard_ship[3][0xb40];
static void *test_hard_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x401u && runtime <= 0x403u ? test_hard_ship[runtime - 0x401u] : NULL;
}
static uint64_t test_hard_sum(const join_tables *t, float number, double since) {
    memcpy(test_hard_ship[0] + JOIN_EVADE_VALUE, &number, 4);
    memcpy(test_hard_ship[0] + JOIN_EVADE_AT, &since, 8);
    return own_snap_hard_sum(t);
}
static void test_hard_ships(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_id_rec ids[3];
    join_tables t;
    memset(ids, 0, sizeof(ids));
    memset(&t, 0, sizeof(t));
    memset(test_hard_ship, 0, sizeof(test_hard_ship));
    for (unsigned i = 0; i < 3; i++) {
        const uintptr_t table = (uintptr_t)X4P(i == 2 ? 0x2b43330u : join_evade_vt[2]);
        const float fresh = 1.0f;
        const double never = -1.0;
        ids[i].runtime = 0x401u + i;
        ids[i].portable = 0x41u + i;
        memcpy(test_hard_ship[i], &table, 8);
        memcpy(test_hard_ship[i] + 8, &ids[i].runtime, 8);
        memcpy(test_hard_ship[i] + JOIN_EVADE_VALUE, &fresh, 4);
        memcpy(test_hard_ship[i] + JOIN_EVADE_AT, &never, 8);
    }
    join_world_find = test_hard_find;
    join_world_map = test_hard_ship;
    t.ids = ids;
    t.nids = 3;
    const uint64_t fresh = own_snap_hard_sum(&t), lifted = test_hard_sum(&t, 7.0f, -1.0);
    const uint64_t asked = test_hard_sum(&t, 7.0f, 512.5), run_down = test_hard_sum(&t, 1.0f, 512.5);
    assert(fresh && fresh != lifted && lifted != asked && asked != run_down && run_down != fresh);
    memset(test_hard_ship[2] + JOIN_EVADE_VALUE, 0, 12); /* no ship */
    assert(own_snap_hard_sum(&t) == run_down);
    const join_id_rec first = ids[0];
    ids[0] = ids[1];
    ids[1] = first;
    assert(own_snap_hard_sum(&t) == run_down);
    t.nids = 0;
    assert(!own_snap_hard_sum(&t));
    join_world_find = find;
    join_world_map = map;
}
static void *test_osw_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; runtime && i < 9; i++) {
        uint64_t r = 0;
        memcpy(&r, test_osw[i].o + 8, 8);
        if (r == runtime) {
            return test_osw[i].o;
        }
    }
    return NULL;
}
static void test_osw_make_in(test_osw_node *nodes, unsigned i, uintptr_t vtable, uint64_t runtime, int parent) {
    test_osw_node *n = &nodes[i];
    memcpy(n->o, &vtable, 8);
    memcpy(n->o + 8, &runtime, 8);
    if (parent < 0) {
        return;
    }
    test_osw_node *p = &nodes[parent];
    const unsigned char *up = p->o, *table = p->table, *b = p->bucket, *e = p->bucket + 0x20;
    const unsigned char **ka = p->kids, **kz = p->kids + p->nk + 1;
    p->kids[p->nk++] = n->o;
    memcpy(n->o + 0x70, &up, 8);
    memcpy(p->o + 0xa8, &table, 8);
    memcpy(p->table + 8, &b, 8);
    memcpy(p->table + 0x10, &e, 8);
    memcpy(p->bucket, &ka, 8);
    memcpy(p->bucket + 8, &kz, 8);
}
static void test_osw_make(unsigned i, uintptr_t vtable, uint64_t runtime, int parent) {
    test_osw_make_in(test_osw, i, vtable, runtime, parent);
}
static void test_osw_kind(uintptr_t vtable, int sector) {
    __typeof__(own_snap_kinds[0]) *slot = own_snap_kind_slot(vtable);
    assert(slot);
    slot->vtable = vtable;
    slot->sector = sector;
}
static int test_osw_ids(const char *scope, uint64_t *out, uint32_t *n) {
    join_tables t;
    memset(&t, 0, sizeof(t));
    assert(own_snap_scope_set(scope));
    const int ok = own_snap_scoped_ids(&t);
    *n = t.nids;
    for (uint32_t i = 0; i < t.nids && i < 8; i++) {
        out[i] = t.ids[i].runtime;
    }
    free(t.ids);
    return ok;
}
#ifdef X4_RUST_BRIDGE
/* X4's orders for the next step (own_snap_waits) to one ship: two of one class, one of another. One names no ship, and one is
 * another ship's. */
static void test_own_snap_waits(void) {
    unsigned char *before, *manager;
    static __attribute__((aligned(16))) unsigned char own[0x100];
    static uintptr_t end[2], node[5][4], order[2];
    char text[120];
    uint32_t struck = 7;
    memcpy(&before, X4P(JOIN_PORD_MANAGER), 8);
    memset(X4P(JOIN_PORD_MANAGER), 0, 8);
    assert(own_snap_waits(0x7001, text, sizeof(text), &struck) == -1 && !struck && !strcmp(text, "-"));
    order[0] = (uintptr_t)X4P(0x2c51478u);
    order[1] = (uintptr_t)X4P(0x2c51408u);
    for (unsigned i = 0; i < 5; i++) {
        node[i][0] = (uintptr_t)(i < 4 ? node[i + 1] : end);
        node[i][2] = i == 1 ? 0 : i == 4 ? 0x7002 : 0x7001;
        node[i][3] = (uintptr_t)&order[i == 2];
    }
    const uintptr_t at = (uintptr_t)end;
    manager = own;
    memcpy(own + JOIN_PORD_LIST, &at, 8);
    memcpy(X4P(JOIN_PORD_MANAGER), &manager, 8);
    end[0] = at;
    assert(!own_snap_waits(0x7001, text, sizeof(text), &struck) && !struck && !strcmp(text, "-"));
    end[0] = (uintptr_t)node[0];
    assert(own_snap_waits(0x7001, text, sizeof(text), &struck) == 3 && struck == 1);
    assert(!strcmp(text, "2c51478=2,2c51408=1") && end[0] == (uintptr_t)node[0]);
    memcpy(X4P(JOIN_PORD_MANAGER), &before, 8);
}
/* A ship that leaves an owned sector (own_snap_piece_doors), in the walk's world: what is under it, the keys its state
 * names, wherever their objects are, and a state none of whose objects is here. */
static void test_own_snap_ship(void) {
    uint64_t under[4] = {0};
    assert(own_snap_ship_under(0x601, under, 4) == 2 && under[0] == 0x601 && under[1] == 0x602);
    assert(own_snap_ship_under(0x777, under, 4) == -1);
    join_health_rec health[2];
    join_nav_rec nav;
    join_route_rec route;
    join_steer_rec steer;
    static join_param_rec param;
    join_tables s, t;
    memset(&param, 0, sizeof(param));
    memset(health, 0, sizeof(health));
    memset(&nav, 0, sizeof(nav));
    memset(&route, 0, sizeof(route));
    memset(&steer, 0, sizeof(steer));
    memset(&s, 0, sizeof(s));
    memset(&t, 0, sizeof(t));
    health[0].portable = 0x31;
    health[1].portable = 0x32; /* not here */
    nav.portable = 0x31;
    nav.bank[1].ref[0] = 22;
    nav.bank[1].pending_ref = 0x99; /* not here, but no object of the ship */
    route.portable = 0x31;
    route.ref[4] = 0x41; /* a ship in the other sector */
    route.flags = JOIN_ROUTE_FORCED;
    const uint64_t forced = 0x2, reads = 0x40, gone = 0x98; /* the cluster; the other sector's zone; not here */
    memcpy(route.data + JOIN_ROUTE_FORCE_AT, &forced, sizeof(forced));
    param.portable = 0x31;
    memcpy(param.slot[0] + JOIN_PARAMB_ID, &reads, sizeof(reads));
    memcpy(param.slot[2] + JOIN_PARAMB_ID, &gone, sizeof(gone));
    steer.portable = 0x31;
    steer.ref[1] = 0x1;
    s.health = health;
    s.nhealth = 2;
    s.nav = &nav;
    s.nnav = 1;
    s.route = &route;
    s.nroute = 1;
    s.steer = &steer;
    s.nsteer = 1;
    s.param = &param;
    s.nparam = 1;
    own_snap_named = &s;
    static const uint64_t here[6][2] = {{0x1, 0x100}, {0x2, 0x200},   {22, 0x500},
                                        {0x31, 0x601}, {0x40, 0x700}, {0x41, 0x701}};
    assert(own_snap_named_ids(&t) && t.nids == 6 && own_snap_named_missing == 1 && own_snap_named_absents == 2);
    for (unsigned i = 0; i < 6; i++) {
        assert(t.ids[i].portable == here[i][0] && t.ids[i].runtime == here[i][1]);
    }
    free(t.ids);
    own_snap_named = NULL;
    /* what was told and not taken in is counted and named */
    const uint64_t kept[2] = {join_rx.route_unmapped, join_rx.dock_kind};
    const uint64_t before = own_snap_count_not_taken();
    join_rx.route_unmapped += 2;
    join_rx.dock_kind += 1;
    assert(own_snap_count_not_taken() == before + 3 && strstr(own_snap_not_taken, "route_unmapped:") &&
           strstr(own_snap_not_taken, "dock_kind:"));
    const unsigned rows = join_rx.nrows;
    snprintf(join_rx.rows[0], sizeof(join_rx.rows[0]), "agent side=joiner id=5 why=values fields=a340");
    snprintf(join_rx.rows[1], sizeof(join_rx.rows[1]), "nav side=joiner id=5 why=shape check=type");
    join_rx.nrows = 2;
    assert(own_snap_count_not_taken() == before + 3 &&
           strstr(own_snap_not_taken, " first=(nav side=joiner id=5 why=shape") &&
           strstr(own_snap_not_taken, " none=98+99"));
    join_rx.nrows = rows;
    join_rx.route_unmapped = kept[0];
    join_rx.dock_kind = kept[1];
    assert(own_snap_count_not_taken() == before);
    uint64_t key = 0x32;
    own_snap_diff d;
    join_buf out = {0};
    int (*ids)(join_tables *) = join_world_ids;
    memset(&s, 0, sizeof(s));
    memset(&d, 0, sizeof(d));
    s.version = JOIN_PACKAGE_VERSION;
    s.health = health;
    s.nhealth = 2;
    d.w = &key;
    d.nw = 1;
    assert(own_snap_cut(&s, &d, &out));
    assert(own_snap_ship_set(out.data, out.size) == 1);
    assert(own_snap_ship_set(out.data, out.size - 1) == -1);
    assert(join_world_ids == ids && !join_world_narrow && !own_snap_named);
#ifdef X4_RUST_BRIDGE
    /* with a quick sum (X4MP_SECTOR_LESS=4): the same state, one changed byte anywhere is found, and no join takes it */
    join_buf quick = {0};
    join_tables read;
    const char *why = "";
    assert(SetEnvironmentVariableA("X4MP_SECTOR_LESS", "4") && !x4sown_read());
    assert(own_snap_cut(&s, &d, &quick) && !memcmp(quick.data, "X4MPOS01", 8) && quick.size + 16 == out.size);
    assert(SetEnvironmentVariableA("X4MP_SECTOR_LESS", NULL) && !x4sown_read());
    assert(join_package_parse_own(quick.data, quick.size, &read, &why) && read.nhealth == 1 &&
           read.health[0].portable == key);
    join_tables_free(&read);
    assert(join_package_parse_own(out.data, out.size, &read, &why) && read.nhealth == 1);
    join_tables_free(&read);
    assert(!join_package_parse(quick.data, quick.size, &read, &why) && !strcmp(why, "package_own"));
    join_tables_free(&read);
    assert(own_snap_ship_set(quick.data, quick.size) == 1);
    for (size_t i = 0; i < quick.size; i++) {
        quick.data[i] ^= 0x10;
        assert(!join_package_parse_own(quick.data, quick.size, &read, &why));
        join_tables_free(&read);
        quick.data[i] ^= 0x10;
    }
    free(quick.data);
#endif
    free(out.data);
    /* a piece goes and is found again; one that did not go is not */
    char dir[MAX_PATH], place[MAX_PATH];
    unsigned char back[8] = {0};
    assert(GetTempPathA(sizeof(dir), dir));
    snprintf(place, sizeof(place), "%sx4os-piece-%lu-", dir, (unsigned long)GetCurrentProcessId());
    assert(!own_snap_pieces_at("") && own_snap_pieces_at(place));
    assert(own_snap_piece_send(2, 17, (const unsigned char *)"piece", 5));
    assert(own_snap_piece_find(2, 17, back, sizeof(back)) == 5 && !memcmp(back, "piece", 5));
    assert(own_snap_piece_find(1, 17, back, sizeof(back)) == -1);
    own_snap_piece_path(2, 17, dir, sizeof(dir));
    assert(DeleteFileA(dir));
}
#endif
/* Which zone an object sits in (own_snap/zone_of.h), in the walk's world with a second zone in sector 22. */
static const unsigned char *test_osz_pod; /* one of the ships is one of the smallest */
static int test_osz_class(const unsigned char *object, unsigned klass) {
    uintptr_t vtable = 0;
    if (object) {
        memcpy(&vtable, object, 8);
    }
    /* 0x1060: a highway, which is a zone, too; 0x1050: a ship; 0x1070: a dock; 0x1080: a station, which X4 answers for with yes
     * to what ships have with it, and with no to a ship */
    return (klass == X4_ZONE_CLASS_ZONE && (vtable == 0x1040 || vtable == 0x1060)) ||
           (klass == X4_CLASS_ID_HIGHWAY && vtable == 0x1060) ||
           (klass == OWN_SNAP_SHIP_CLASS && (vtable == 0x1050 || vtable == 0x1080)) ||
           (klass == X4_CLASS_ID_SHIP && vtable == 0x1050) || (klass == OWN_SNAP_DOCK_CLASS && vtable == 0x1070) ||
           (klass == X4_CLASS_ID_SHIP_XS && object == test_osz_pod);
}
static unsigned test_osz_moves;
static int test_osz_move(unsigned char *zone, unsigned char *object) {
    test_osz_moves++;
    memcpy(object + OWN_SNAP_PARENT_OFFSET, &zone, 8);
    return 1;
}
static void test_own_snap_zones(void) {
    unsigned char *ship = test_osw[5].o, *zone = test_osw[4].o, *sector = test_osw[2].o, other[0x100];
    unsigned char *up = NULL;
    const uint64_t other_runtime = 0x603;
    memcpy(other, zone, sizeof(other));
    memcpy(other + 8, &other_runtime, 8);
    own_snap_zone_class = test_osz_class;
    own_snap_zone_move = test_osz_move;
    test_osz_moves = 0;
    join_id_rec ids[3] = {{0x600, 0x30, WORLD_KEY_SAVED, 0},
                          {0x601, 0x31, WORLD_KEY_SAVED, 0},
                          {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 3;
    /* off: no sum changes and nothing is told */
    own_snap_ix sums[2] = {{0x31, 5, 0}, {0x41, 6, 0}};
    const uint64_t told[2] = {0x31, 0x41};
    own_snap_zone_rec out[2];
    size_t size = 0;
    int ok = 1;
    own_snap_zones_on = 0;
    own_snap_zones_sum(&t, sums, 2);
    assert(sums[0].hash == 5 && sums[1].hash == 6 && !own_snap_zones_tell(&t, told, 2, out));
    assert(!own_snap_zones_append((const unsigned char *)"pk", 2, &t, told, 2, 9, &size, &ok) && ok);
    /* on: THE FAULT: the same numbers in another zone are another sum. The zone itself, in none, has no entry and gets
     * none */
    own_snap_zones_on = 1;
    own_snap_zones_sum(&t, sums, 2);
    const uint64_t in_first = sums[0].hash;
    assert(in_first != 5 && sums[1].hash != 6);
    up = test_osw[7].o;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &up, 8);
    sums[0].hash = 5;
    own_snap_zones_sum(&t, sums, 1);
    assert(sums[0].hash != 5 && sums[0].hash != in_first);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &zone, 8);
    /* what is told: the zones of the asked objects alone; behind a package, and cut off it again */
    assert(own_snap_zones_tell(&t, told, 2, out) == 2 && out[0].key == 0x31 && out[0].zone == 0x30 &&
           out[1].key == 0x41 && out[1].zone == 0x40);
    assert(own_snap_zones_tell(&t, told + 1, 1, out) == 1 && out[0].key == 0x41);
    unsigned char *with = own_snap_zones_append((const unsigned char *)"pk", 2, &t, told, 1, 9, &size, &ok);
    assert(with && ok && size == 2 + sizeof(own_snap_zone_rec) + 24);
    size_t cut = size;
    assert(own_snap_zones_strip(with, &cut, 8) == -1);
    cut = size;
    assert(own_snap_zones_strip(with, &cut, 9) == 1 && cut == 2 && own_snap_zn_list.n == 1);
    /* the ship is in the other zone here: it goes to the one it was told in, once */
    up = other;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &up, 8);
    own_snap_zones_take();
    memcpy(&up, ship + OWN_SNAP_PARENT_OFFSET, 8);
    assert(own_snap_zn.told == 1 && own_snap_zn.moved == 1 && up == zone && test_osz_moves == 1);
    assert(!own_snap_zones_apart() && !own_snap_zn_list.records);
    assert(!strcmp(own_snap_zn_where, "31:0>30")); /* the other zone has no key */
    own_snap_zones_take(); /* a package without a list */
    assert(!own_snap_zn.told && !own_snap_zn.moved && test_osz_moves == 1 && !own_snap_zn_where[0]);
    assert(!own_snap_zn.highway);
    free(with);
    /* the other zone, 0x603, has no key: nothing is told of it, and it is counted. Out of a highway: counted, too */
    const uint64_t nameless = own_snap_zn_nameless;
    const uintptr_t highway = 0x1060;
    const own_snap_zone_rec home = {0x31, 0x30};
    up = other;
    memcpy(other, &highway, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &up, 8);
    assert(!own_snap_zones_tell(&t, told, 1, out) && own_snap_zn_nameless == nameless + 1);
    own_snap_zones_put(&home, 1);
    assert(own_snap_zn.moved == 1 && own_snap_zn.highway == 1 && test_osz_moves == 2);
    test_osz_moves = 1;
    /* there already; its zone not here; not here itself; the ship of the other sector stays where it is */
    const own_snap_zone_rec all[4] = {{0x31, 0x30}, {0x31, 0x39}, {0x38, 0x30}, {0x41, 0x30}};
    own_snap_zones_put(all, 4);
    assert(own_snap_zn.told == 4 && own_snap_zn.in == 1 && own_snap_zn.no_zone == 1 && own_snap_zn.absent == 1 &&
           own_snap_zn.elsewhere == 1 && !own_snap_zn.moved && test_osz_moves == 1);
    assert(own_snap_zones_apart() == 1);
    /* a turn of another sector: the ship crossed out of that one while the turn was made, and X4 moved it on
     * since. THE FAULT (tbr-stand-0540-c, 1,891): it was moved back into the zone it had crossed into.
     * The turn of its own sector may */
    const unsigned char *const on = other, *const beside = test_osw[3].o;
    const unsigned char *const list = (const unsigned char *)all;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &on, 8);
    assert(own_snap_sector_walk(sector) && own_snap_sector_walk(beside) != own_snap_sector_walk(sector));
    own_snap_zones_put_of(list, 1, beside);
    assert(own_snap_zn.beyond == 1 && own_snap_zn.beyond_key == all[0].key && !own_snap_zones_apart());
    assert(!own_snap_zn.moved && test_osz_moves == 1);
    own_snap_zones_put_of(list, 1, sector);
    assert(!own_snap_zn.beyond && own_snap_zn.moved == 1 && test_osz_moves == 2);
    test_osz_moves = 1;
    own_snap_zones_put(all, 4); /* what the next lines ask for */
    /* one object between two lists: out of the other zone into its own, and there already; its zone not here, itself not
     * here. What the rows say of the last list stays */
    const unsigned char *const away = other;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &away, 8);
    assert(own_snap_zone_into(0x31, 0x30) == 1 && test_osz_moves == 2 && own_snap_zone_into(0x31, 0x30) == 0);
    assert(own_snap_zone_into(0x31, 0x39) == -1 && own_snap_zone_into(0x38, 0x30) == -1 && test_osz_moves == 2);
    assert(own_snap_zn.told == 4 && own_snap_zn.no_zone == 1 && own_snap_zones_apart() == 1);
    test_osz_moves = 1;
    /* docked here: it stays, and is counted */
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &sector, 8);
    own_snap_zones_put(all, 1);
    assert(own_snap_zn.docked == 1 && own_snap_zones_apart() == 1 && test_osz_moves == 1);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &zone, 8);
    char row[256] = "a";
    own_snap_zones_row(row, sizeof(row));
    assert(strstr(row, "a zn_told=1 ") && strstr(row, " zn_docked=1 "));
    /* a zone with nothing under it is left to X4's own check */
    assert(!own_snap_empty(zone) && own_snap_empty(test_osw[8].o));
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    own_snap_zones_on = 0;
    own_snap_zone_class = own_snap_is_class;
    own_snap_zone_move = own_snap_move_into;
}
/* A turn of sector 22 makes the zone 0x30 (own_snap.h own_snap_make_kids) and names the ship 0x31 in it, which has crossed into
 * the zone of the other sector since its owner read the turn. */
static void test_own_snap_kids_elsewhere(void) {
    unsigned char *const ship = test_osw[5].o, *const zone = test_osw[4].o, *const sector = test_osw[2].o,
                         *const there = test_osw[7].o, *up = NULL, beside[0x100];
    const uint64_t keys[1] = {0x31}, rt[1] = {0x601};
    own_snap_make_rec *const r = calloc(1, sizeof(*r));
    assert(r);
    r->key = 0x30;
    r->nkids = 1;
    r->kids[0] = 0x31;
    own_snap_kid_class = test_osz_class;
    own_snap_kid_moves = test_osz_move;
    test_osz_moves = 0;
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &there, 8);
    own_snap_make_at_once = 1;
    own_snap_make_kids(r, zone, sector, keys, rt, 1, 1);
    memcpy(&up, ship + OWN_SNAP_PARENT_OFFSET, 8);
    assert(up == there && !test_osz_moves); /* THE FAULT: it was pulled back, on this PC alone */
    assert(own_snap_cr.row.kids_elsewhere == 1 && own_snap_cr.row.kids_elsewhere_key == 0x31 &&
           !own_snap_cr.row.kids_moved && !own_snap_cr.row.kids_unmoved);
    /* one in another zone of the sector itself moves in, as ever */
    memcpy(beside, zone, sizeof(beside));
    up = beside;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &up, 8);
    own_snap_make_kids(r, zone, sector, keys, rt, 1, 1);
    memcpy(&up, ship + OWN_SNAP_PARENT_OFFSET, 8);
    assert(up == zone && test_osz_moves == 1 && own_snap_cr.row.kids_moved == 1 && own_snap_cr.row.kids_elsewhere == 1);
    /* a join's repair is of the very step: the host says where it is */
    own_snap_make_at_once = 0;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &there, 8);
    own_snap_make_kids(r, zone, sector, keys, rt, 1, 1);
    assert(test_osz_moves == 2 && own_snap_cr.row.kids_moved == 2 && own_snap_cr.row.kids_elsewhere == 1);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &zone, 8);
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    own_snap_kid_class = own_snap_is_class;
    own_snap_kid_moves = own_snap_reparent;
    free(r);
}
/* A ship in the scene of a highway (own_snap/scene_of.h): the zone 0x30 of the walk's world is the highway, its ship 0x31 hangs
 * in the scene, and what steers the ship is behind the scene's controller. X4's call is a stand-in that does what it does. */
static unsigned test_oss_left;
static int test_oss_leave(unsigned char *scene, unsigned char *ship) {
    unsigned char *road = NULL, *front = NULL;
    memcpy(&road, scene + OWN_SNAP_SCENE_ROAD, 8);
    memcpy(&front, ship + JOIN_CONTROLLER, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &road, 8);
    memcpy(ship + JOIN_CONTROLLER, front + OWN_SNAP_SCENE_OWN, 8);
    test_oss_left++;
    return 1;
}
static int test_oss_stay(unsigned char *scene, unsigned char *ship) {
    (void)scene;
    (void)ship;
    return 0;
}
/* X4 hangs a ship into a highway, and that hands it to its scene at once. */
static unsigned char *test_oss_scene, *test_oss_front;
static int test_oss_hand(unsigned char *zone, unsigned char *ship) {
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &test_oss_scene, 8);
    memcpy(ship + JOIN_CONTROLLER, &test_oss_front, 8);
    return own_snap_hangs_by(ship, zone);
}
static int test_oss_is(const unsigned char *ship, const unsigned char *up, const unsigned char *controller) {
    return !memcmp(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) && !memcmp(ship + JOIN_CONTROLLER, &controller, 8);
}
#ifdef X4_RUST_BRIDGE
/* X4 takes a scene's controller off the ship, wherever it is before what steers. */
static unsigned test_oss_offs;
static int test_oss_off(unsigned char *front) {
    unsigned char *const ship = test_osw[5].o, *at = ship + JOIN_CONTROLLER, *is = NULL;
    for (memcpy(&is, at, 8); is != front; memcpy(&is, at, 8)) {
        at = is + OWN_SNAP_SCENE_OWN;
    }
    memcpy(at, front + OWN_SNAP_SCENE_OWN, 8);
    test_oss_offs++;
    return 1;
}
/* THE FAULT (names415-0586, 95ad3 from 6,419 on): a scene's controller stayed before what steers the ship
 * (own_snap/fronts_of.h). `scene`, `front` and `own` are those of the test below. */
static void test_own_snap_fronts(unsigned char *ship, unsigned char *scene, unsigned char *front,
                                 const unsigned char *own, const unsigned char *agent) {
    static unsigned char second[0x100], other[0x100];
    const uintptr_t is_other = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE);
    unsigned char *const road = test_osw[4].o, *const last = other;
    unsigned char was[2][8];
    join_nav_rec nav;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&nav, 0, sizeof(nav));
    memcpy(was[0], ship + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(was[1], ship + JOIN_CONTROLLER, 8);
    nav.portable = 0x31;
    t.nav = &nav;
    t.nnav = 1;
    own_snap_front_off = test_oss_off;
    /* it hangs in the zone, and the scene's is still in front: that goes, once */
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &road, 8);
    assert(!join_nav_agent(ship));
    /* THE FAULT (row 614): who tells it finds what steers it no more than anyone else, so nothing is told of its way, and no
     * record that goes in takes it off */
    join_id_rec ids[1] = {{0x601, 0x31, WORLD_KEY_SAVED, 0}};
    join_tables tells;
    memset(&tells, 0, sizeof(tells));
    tells.ids = ids;
    tells.nids = 1;
    own_snap_behind_ids(&tells);
    assert(!join_nav_agent(ship));
    own_snap_behind_end();
    own_snap_fronts_off(&tells, 0);
    assert(!test_oss_offs && test_oss_is(ship, road, front));
    /* taken off by itself it is told as any other; and nothing is left to take */
    assert(own_snap_fronts_go(ship) == 1 && test_oss_is(ship, road, own));
    own_snap_behind_ids(&tells);
    assert(join_nav_agent(ship) == agent);
    own_snap_behind_end();
    assert(!own_snap_fronts_go(ship) && test_oss_offs == 1);
    test_oss_offs = 0;
    memcpy(ship + JOIN_CONTROLLER, &front, 8);
    own_snap_fronts_off(&t, 0);
    assert(test_oss_offs == 1 && test_oss_is(ship, road, own) && join_nav_agent(ship) == agent);
    own_snap_fronts_off(&t, 1);
    assert(test_oss_offs == 1);
    /* told from one highway into another it came into a scene there with the old one before its own: one more
     * was put in front. The scene's stays, the other one goes, and who looks behind it finds what steers */
    memcpy(second, front, 8);
    memcpy(second + OWN_SNAP_SCENE_OWN, &front, 8);
    const unsigned char *const both = second;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &scene, 8);
    memcpy(ship + JOIN_CONTROLLER, &both, 8);
    own_snap_behind_told(&t);
    assert(!join_nav_agent(ship));
    own_snap_behind_end();
    own_snap_fronts_off(&t, 0);
    assert(test_oss_offs == 2 && test_oss_is(ship, scene, second));
    own_snap_behind_told(&t);
    assert(join_nav_agent(ship) == agent);
    own_snap_behind_end();
    own_snap_fronts_off(&t, 0); /* the scene's own is as it was */
    assert(test_oss_offs == 2 && test_oss_is(ship, scene, second));
    /* both are left over: both go */
    memcpy(second + OWN_SNAP_SCENE_OWN, &front, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &road, 8);
    own_snap_fronts_off(&t, 1);
    assert(test_oss_offs == 4 && test_oss_is(ship, road, own));
    /* of another kind in front nothing is changed */
    memcpy(other, &is_other, 8);
    memcpy(other + OWN_SNAP_SCENE_OWN, &own, 8);
    memcpy(ship + JOIN_CONTROLLER, &last, 8);
    own_snap_fronts_off(&t, 0);
    assert(test_oss_offs == 4 && test_oss_is(ship, road, other));
    own_snap_front_off = own_snap_front_off_x4;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, was[0], 8);
    memcpy(ship + JOIN_CONTROLLER, was[1], 8);
}
#endif
static void test_own_snap_scene(void) {
    static unsigned char scene[0x300], front[0x100], own[0x100], agent[0x10];
    unsigned char *const ship = test_osw[5].o, *const road = test_osw[4].o, *const other = test_osw[7].o;
    unsigned char *const sector = test_osw[2].o, *const none = NULL, *other_up = NULL;
    const unsigned char *const to[6] = {(const unsigned char *)X4P(X4_RVA_HIGHWAY_SCENE_VTABLE),
                                        (const unsigned char *)X4P(X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090),
                                        (const unsigned char *)X4P(JOIN_NAV_VTABLE), scene, front, own};
    const own_snap_zone_rec here = {0x31, 0x30}, there = {0x31, 0x40};
    int nameless = 0;
    memcpy(scene, &to[0], 8);
    memcpy(scene + OWN_SNAP_PARENT_OFFSET, &road, 8);
    memcpy(scene + OWN_SNAP_SCENE_ROAD, &road, 8);
    memcpy(front, &to[1], 8);
    memcpy(front + OWN_SNAP_SCENE_OWN, &to[5], 8);
    memcpy(own, &to[2], 8);
    const unsigned char *const flies = agent;
    memcpy(own + 0x40, &flies, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &to[3], 8);
    memcpy(ship + JOIN_CONTROLLER, &to[4], 8);
    own_snap_zone_class = test_osz_class;
    own_snap_zone_move = test_osz_move;
    own_snap_scene_leave = test_oss_leave;
    own_snap_zones_on = 1;
    test_oss_left = 0;
    /* THE FAULT: a scene is no zone. It is told in the highway */
    assert(own_snap_zone_of(ship, &nameless) == 0x30 && !nameless);
#ifdef X4_RUST_BRIDGE
    /* THE FAULT: what is in front does not steer. While its record is written the join finds what does, and only then; a door
     * in a door ends nothing, and every other read is as it was */
    const join_reader before = join_read;
    join_id_rec ids[2] = {{0x601, 0x31, WORLD_KEY_SAVED, 0}, {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    static join_nav_rec nav;
    uint64_t runtime = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    assert(!join_nav_agent(ship));
    own_snap_behind_ids(&t);
    own_snap_behind_ids(&t);
    own_snap_behind_end();
    assert(join_nav_agent(ship) == agent && join_read(ship + 8, &runtime, 8) && runtime == 0x601);
    assert(join_read(ship + OWN_SNAP_PARENT_OFFSET, &runtime, 8) && runtime == (uint64_t)(uintptr_t)scene);
    own_snap_behind_end();
    assert(!join_nav_agent(ship) && join_read == before && !own_snap_behind.n && !own_snap_behind.deep);
    /* the same when one is taken in; X4's own is as it was; nobody in a scene: nothing is changed at all */
    nav.portable = 0x31;
    t.nav = &nav;
    t.nnav = 1;
    own_snap_behind_told(&t);
    assert(join_nav_agent(ship) == agent && test_oss_is(ship, scene, front));
    own_snap_behind_end();
    nav.portable = 0x41;
    own_snap_behind_told(&t);
    assert(!join_nav_agent(ship) && join_read == before);
    own_snap_behind_end();
    test_own_snap_fronts(ship, scene, front, own, agent);
#endif
    /* told in the highway it stays in the scene, and told in a zone of another sector, too */
    own_snap_zones_put(&here, 1);
    assert(own_snap_zn.in == 1 && !test_oss_left && test_oss_is(ship, scene, front));
    own_snap_zones_put(&there, 1);
    assert(own_snap_zn.elsewhere == 1 && !test_oss_left && test_oss_is(ship, scene, front));
    /* told in another zone of this one it leaves the scene first; if X4 does not let it, it stays and is counted */
    memcpy(&other_up, other + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(other + OWN_SNAP_PARENT_OFFSET, &sector, 8);
    own_snap_scene_leave = test_oss_stay;
    own_snap_zones_put(&there, 1);
    assert(own_snap_zn.unmoved == 1 && test_oss_is(ship, scene, front));
    own_snap_scene_leave = test_oss_leave;
    /* one whose highway has taken the scene down hangs in nothing: it is told nowhere, and can go nowhere (hl40-loop, 2,735) */
    memcpy(scene + OWN_SNAP_SCENE_ROAD, &none, 8);
    own_snap_zones_put(&there, 1);
    assert(own_snap_zn.docked == 1 && !own_snap_zn.moved && !test_oss_left && !own_snap_zone_of(ship, &nameless));
    memcpy(scene + OWN_SNAP_SCENE_ROAD, &road, 8);
    own_snap_zones_put(&there, 1);
    assert(own_snap_zn.moved == 1 && test_oss_left == 1 && test_oss_is(ship, other, own));
    memcpy(other + OWN_SNAP_PARENT_OFFSET, &other_up, 8);
#ifdef X4_RUST_BRIDGE
    /* it crosses: out of the scene, once; one that is in none stays where it is */
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &to[3], 8);
    memcpy(ship + JOIN_CONTROLLER, &to[4], 8);
    own_snap_ship_leaves_scene(0x601);
    assert(test_oss_left == 2 && test_oss_is(ship, road, own));
    own_snap_ship_leaves_scene(0x601);
    own_snap_ship_leaves_scene(0x777); /* it is not here */
    assert(test_oss_left == 2 && test_oss_is(ship, road, own));
    /* THE FAULT (loop2-0550h-asks, 1,046): one that crosses was in another zone here than its owner told, that highway. X4 handed
     * it to the scene as soon as it hung there, and it crossed out of the scene. It leaves it again, and hangs in the highway */
    test_oss_scene = scene;
    test_oss_front = front;
    own_snap_zone_move = test_oss_hand;
    memcpy(other + OWN_SNAP_PARENT_OFFSET, &sector, 8);
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &other, 8);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_ship_leaves_scene(0x601);
    own_snap_aboard_flies(ship, &here);
    assert(test_oss_left == 3 && test_oss_is(ship, road, own) && own_snap_ab.hung == 1 && !own_snap_ab.sits);
    /* one that stays where it is does not cross: it goes into the scene as any other there, and is where it was told */
    own_snap_scene_crosses = 0;
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &other, 8);
    own_snap_aboard_flies(ship, &here);
    assert(test_oss_left == 3 && test_oss_is(ship, scene, front) && own_snap_ab.hung == 1);
    memcpy(other + OWN_SNAP_PARENT_OFFSET, &other_up, 8);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
#endif
    memcpy(ship + OWN_SNAP_PARENT_OFFSET, &road, 8);
    memcpy(ship + JOIN_CONTROLLER, &none, 8);
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    own_snap_zones_on = 0;
    own_snap_zone_class = own_snap_is_class;
    own_snap_zone_move = own_snap_move_into;
    own_snap_scene_leave = own_snap_scene_leave_x4;
}
/* The docks of an owned sector (own_snap/docks_of.h): beside the zone 0x30 and the ship 0x31 of the walk's world two docks,
 * 0x51 and 0x52, a ship 0x54, and one that has no key. X4's calls are stand-ins that only move a ship: a dock holds one. */
#define TEST_OSK_NODES 4u
static unsigned char test_osk[TEST_OSK_NODES][0x100];
static unsigned test_osk_stuck;
static unsigned char *test_osk_up(const unsigned char *object) {
    unsigned char *up = NULL;
    memcpy(&up, object + OWN_SNAP_PARENT_OFFSET, 8);
    return up;
}
static void test_osk_sit(unsigned char *object, const unsigned char *place) {
    memcpy(object + OWN_SNAP_PARENT_OFFSET, &place, 8);
}
static void *test_osk_find(void *map, uint64_t runtime, unsigned mode) {
    return runtime >= 0x801 && runtime < 0x801 + TEST_OSK_NODES ? test_osk[runtime - 0x801]
                                                                : test_osw_find(map, runtime, mode);
}
static unsigned char *test_osk_other(unsigned char *dock, const unsigned char *ship) {
    unsigned char *const ships[3] = {test_osw[5].o, test_osk[2], test_osk[3]};
    for (unsigned i = 0; i < 3; i++) {
        if (ships[i] != ship && test_osk_up(ships[i]) == dock) {
            return ships[i];
        }
    }
    return NULL;
}
static int test_osk_leave(unsigned char *dock, unsigned char *ship, uint64_t key) {
    assert(key && test_osk_up(ship) == dock);
    unsigned char *out = test_osk_up(dock); /* a station's stands in the zone X4 lets the ship out into */
    if (test_osz_class(out, OWN_SNAP_SHIP_CLASS)) {
        out = test_osk_up(out);
    }
    if (!test_osk_stuck) {
        test_osk_sit(ship, out);
    }
    return !test_osk_stuck;
}
static int test_osk_enter(unsigned char *dock, unsigned char *ship, uint64_t key) {
    assert(key);
    if (test_osk_other(dock, ship)) {
        return 0;
    }
    test_osk_sit(ship, dock);
    return 1;
}
static unsigned test_osk_hulls;
static int test_osk_on_hull(unsigned char *hull, unsigned char *pod, uint64_t key) {
    assert(key);
    test_osk_hulls++;
    if (!test_osk_stuck) {
        test_osk_sit(pod, hull);
    }
    return !test_osk_stuck;
}
/* A pod sticks to a hull at its owner (own_snap/hulls_of.h), in the docks' world: `pod` has the key of its
 * ship, `hull` that of its guest, and both are in `zone`. */
static void test_own_snap_hulls(const join_tables *t, unsigned char *pod, unsigned char *hull,
                                unsigned char *zone) {
    int (*const enter)(unsigned char *, unsigned char *, uint64_t) = own_snap_hull_enter;
    own_snap_ix sums[2] = {{0x31, 5, 0}, {0x31, 5, 0}};
    const uint64_t told = 0x31;
    const own_snap_zone_rec on = {0x31, 0x54}, off = {0x31, 0x30};
    own_snap_zone_rec out;
    own_snap_hull_enter = test_osk_on_hull;
    test_osk_hulls = 0;
    test_osk_sit(hull, zone);
    test_osk_sit(pod, hull);
    /* what is no pod is told nowhere, as ever: a yard builds ships in its modules */
    own_snap_zones_sum(t, &sums[0], 1);
    assert(sums[0].hash == 5 && !own_snap_zones_tell(t, &told, 1, &out));
    test_osk_sit(pod, zone);
    own_snap_zones_put(&on, 1);
    assert(test_osk_up(pod) == zone && own_snap_zn.no_zone == 1 && !test_osk_hulls);
    /* THE FAULT: a pod on a hull was a ship in no zone, and nobody was told. Now the hull is told, and its sum is
     * another than that of the zone */
    test_osz_pod = pod;
    own_snap_zones_sum(t, &sums[1], 1);
    test_osk_sit(pod, hull);
    own_snap_zones_sum(t, &sums[0], 1);
    assert(sums[0].hash != 5 && sums[1].hash != 5 && sums[0].hash != sums[1].hash);
    assert(own_snap_zones_tell(t, &told, 1, &out) == 1 && out.key == 0x31 && out.zone == 0x54);
    /* here it hangs beside the ship: onto it, once */
    test_osk_sit(pod, zone);
    own_snap_zones_put(&on, 1);
    assert(test_osk_up(pod) == hull && own_snap_zn.hull == 1 && test_osk_hulls == 1);
    assert(!own_snap_zones_apart());
    own_snap_zones_put(&on, 1);
    assert(own_snap_zn.in == 1 && !own_snap_zn.hull && test_osk_hulls == 1);
    char row[640] = "";
    own_snap_zones_put(&off, 1); /* nothing takes it off again: a turn from before its landing does not */
    own_snap_zones_row(row, sizeof(row));
    assert(test_osk_up(pod) == hull && own_snap_zn.docked == 1 && strstr(row, " zn_hull=0"));
    /* X4 does not: counted as apart. The ship is in another sector here: left alone. A player's: never */
    test_osk_sit(pod, zone);
    test_osk_stuck = 1;
    own_snap_zones_put(&on, 1);
    assert(test_osk_up(pod) == zone && own_snap_zn.unmoved == 1 && test_osk_hulls == 2);
    assert(own_snap_zones_apart() == 1);
    test_osk_stuck = 0;
    test_osk_sit(hull, test_osw[7].o);
    own_snap_zones_put(&on, 1);
    assert(test_osk_up(pod) == zone && own_snap_zn.elsewhere == 1 && test_osk_hulls == 2);
    test_osk_sit(hull, zone);
    const x4_component view = view_points[0];
    view_points[0] = x4_component_from_pointer(pod);
    own_snap_zones_put(&on, 1);
    assert(test_osk_up(pod) == zone && own_snap_zn.own == 1 && test_osk_hulls == 2);
    view_points[0] = view;
    test_osz_pod = NULL;
    own_snap_hull_enter = enter;
}
static void test_own_snap_docks(void) {
    unsigned char *const zone = test_osw[4].o, *const ship = test_osw[5].o, *const first = test_osk[0],
                         *const second = test_osk[1], *const guest = test_osk[2], *const nobodys = test_osk[3];
    join_find_fn find = join_world_find;
    const x4_component view = view_points[0];
    memset(test_osk, 0, sizeof(test_osk));
    for (unsigned i = 0; i < TEST_OSK_NODES; i++) {
        const uintptr_t vtable = i < 2 ? 0x1070 : 0x1050;
        const uint64_t runtime = 0x801 + i;
        memcpy(test_osk[i], &vtable, 8);
        memcpy(test_osk[i] + 8, &runtime, 8);
        test_osk_sit(test_osk[i], zone);
    }
    test_osw_kind(0x1070, 0);
    assert(world_identity_record(0x801, 0x51) && world_identity_record(0x802, 0x52) &&
           world_identity_record(0x803, 0x54));
    join_world_find = test_osk_find;
    own_snap_zone_class = test_osz_class;
    own_snap_zone_move = test_osz_move;
    own_snap_dock_other = test_osk_other;
    own_snap_dock_leave = test_osk_leave;
    own_snap_dock_enter = test_osk_enter;
    own_snap_zones_on = 1;
    test_osk_stuck = 0;
    /* THE FAULT: a ship that docked was a ship in no zone, whichever dock it lay in, and nobody was told */
    join_id_rec id = {0x601, 0x31, WORLD_KEY_SAVED, 0};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = &id;
    t.nids = 1;
    test_own_snap_hulls(&t, ship, guest, zone);
    own_snap_ix sums[3] = {{0x31, 5, 0}, {0x31, 5, 0}, {0x31, 5, 0}};
    const uint64_t told = 0x31;
    own_snap_zone_rec out;
    unsigned char *const at[3] = {zone, first, second};
    const uint64_t keys[3] = {0x30, 0x51, 0x52};
    for (unsigned i = 0; i < 3; i++) {
        test_osk_sit(ship, at[i]);
        own_snap_zones_sum(&t, &sums[i], 1);
        assert(sums[i].hash != 5 && own_snap_zones_tell(&t, &told, 1, &out) == 1 && out.zone == keys[i]);
    }
    assert(sums[0].hash != sums[1].hash && sums[1].hash != sums[2].hash && sums[0].hash != sums[2].hash);
    /* two ships that changed places: both let go before either docks, and nobody has to make room */
    const own_snap_zone_rec change[2] = {{0x31, 0x51}, {0x54, 0x52}};
    test_osk_sit(guest, first);
    own_snap_zones_put(change, 2);
    assert(test_osk_up(ship) == first && test_osk_up(guest) == second && !own_snap_zones_apart());
    assert(own_snap_zn.out == 2 && own_snap_zn.dock == 2 && !own_snap_zn.room);
    own_snap_zones_put(change, 2);
    assert(own_snap_zn.in == 2 && !own_snap_zn.out && !own_snap_zn.dock);
    /* one the owner let go lets go here: its zone is the dock's */
    const own_snap_zone_rec gone = {0x31, 0x30};
    own_snap_zones_put(&gone, 1);
    assert(test_osk_up(ship) == zone && own_snap_zn.out == 1 && own_snap_zn.in == 1 && !own_snap_zones_apart());
    /* THE YARD'S FAULT: the dock is taken here by a ship nobody told of: that one lets go, with its row */
    test_osk_sit(nobodys, first);
    own_snap_zones_put(change, 1);
    assert(test_osk_up(ship) == first && test_osk_up(nobodys) == zone && own_snap_zn.dock == 1 &&
           own_snap_zn.room == 1 && own_snap_zn.room_dock == 0x51 && !own_snap_zn.room_ship);
    test_osk_sit(ship, zone);
    test_osk_sit(guest, first);
    own_snap_zones_put(change, 1);
    assert(own_snap_zn.room == 1 && own_snap_zn.room_ship == 0x54 && !own_snap_zones_apart());
    char row[512] = "";
    own_snap_zones_row(row, sizeof(row));
    assert(strstr(row, " zn_out=0 zn_dock=1 zn_room=1 zn_room_dock=51 zn_room_ship=54"));
    /* a ship that is being built there keeps the dock: the one that was told stays outside, and is counted as apart */
    const uint32_t being_built = 1, whole = 0;
    memcpy(guest + X4_OFF_COMPONENT_CREATION_MODE, &being_built, 4);
    test_osk_sit(ship, zone);
    test_osk_sit(guest, first);
    own_snap_zones_put(change, 1);
    assert(test_osk_up(ship) == zone && test_osk_up(guest) == first && !own_snap_zn.room && !own_snap_zn.dock &&
           own_snap_zones_apart() == 1);
    memcpy(guest + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    test_osk_sit(guest, zone);
    test_osk_sit(ship, first);
    /* no such dock here: it stays where it is; X4 does not let it go: it is counted as apart */
    const own_snap_zone_rec nowhere = {0x31, 0x59};
    own_snap_zones_put(&nowhere, 1);
    assert(test_osk_up(ship) == first && own_snap_zn.no_zone == 1 && !own_snap_zn.out);
    test_osk_stuck = 1;
    own_snap_zones_put(&gone, 1);
    assert(test_osk_up(ship) == first && own_snap_zn.docked == 1 && own_snap_zones_apart() == 1);
    test_osk_stuck = 0;
    /* a dock in another sector: left alone; so is a ship a player is in, whether it moves or another needs its dock */
    test_osk_sit(second, test_osw[7].o);
    const own_snap_zone_rec far_off = {0x31, 0x52}, theirs = {0x54, 0x51};
    own_snap_zones_put(&far_off, 1);
    assert(test_osk_up(ship) == first && own_snap_zn.elsewhere == 1 && !own_snap_zn.out);
    test_osk_sit(second, zone);
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_zones_put(&far_off, 1);
    assert(test_osk_up(ship) == first && own_snap_zn.own == 1 && !own_snap_zn.out);
    test_osk_sit(guest, zone);
    own_snap_zones_put(&theirs, 1);
    assert(test_osk_up(ship) == first && test_osk_up(guest) == zone && own_snap_zn.own == 1 && !own_snap_zn.room);
#ifdef X4_RUST_BRIDGE
    /* THE FAULT: a player takes off alone, and on the other PCs the ship lay in its dock for good. Once its own PC has told it,
     * it goes out into that zone there, and into the dock it lands in; whoever lies there lets go. Once is enough */
    const x4_component second_view = view_points[1];
    static unsigned char away[0x100];
    const uint64_t no_key = 0x8ff;
    memcpy(away, zone, sizeof(away));
    memcpy(away + 8, &no_key, 8);
    test_osz_moves = 0;
    assert(own_snap_zone_into(0x31, 0x30) == -1 && test_osk_up(ship) == first);
    assert(own_snap_ship_moors(0x31, 0x30) == 1 && test_osk_up(ship) == zone && !test_osz_moves);
    assert(own_snap_ship_moors(0x31, 0x30) == 0);
    test_osk_sit(ship, away); /* free, and in another zone */
    assert(own_snap_ship_moors(0x31, 0x30) == 1 && test_osk_up(ship) == zone && test_osz_moves == 1);
    test_osk_sit(guest, second);
    assert(own_snap_ship_moors(0x31, 0x52) == 1 && test_osk_up(ship) == second && test_osk_up(guest) == zone);
    assert(own_snap_ship_moors(0x31, 0x52) == 0 && own_snap_ship_moors(0x31, 0x51) == 1 && test_osk_up(ship) == first);
    /* not where another player's ship lies, or one that is being built: both stay */
    test_osk_sit(guest, second);
    view_points[1] = x4_component_from_pointer(guest);
    assert(own_snap_ship_moors(0x31, 0x52) == -1 && test_osk_up(ship) == first && test_osk_up(guest) == second);
    view_points[1] = second_view;
    memcpy(guest + X4_OFF_COMPONENT_CREATION_MODE, &being_built, 4);
    assert(own_snap_ship_moors(0x31, 0x52) == -1 && test_osk_up(ship) == first && test_osk_up(guest) == second);
    memcpy(guest + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    test_osk_sit(guest, zone);
    /* X4 does not let it go; the dock or the ship is not here, or in another sector */
    test_osk_stuck = 1;
    assert(own_snap_ship_moors(0x31, 0x30) == -1 && test_osk_up(ship) == first);
    test_osk_stuck = 0;
    assert(own_snap_ship_moors(0x31, 0x59) == -1 && own_snap_ship_moors(0x59, 0x51) == -1);
    test_osk_sit(second, test_osw[7].o);
    assert(own_snap_ship_moors(0x31, 0x52) == -1 && test_osk_up(ship) == first);
    test_osk_sit(second, zone);
#endif
    /* THE FAULT (s3-0553h-13-walk): a player walks in the station, and every ship in its docks was his: what its owner had let
     * go lay there for good, in a turn and when it was put. It goes out */
    static unsigned char station[0x100], hall[0x100];
    const uintptr_t is_station = 0x1080, is_ship = 0x1050, is_hall = 0x1040;
    memcpy(station, &is_station, 8);
    memcpy(hall, &is_hall, 8);
    test_osk_sit(station, zone);
    test_osk_sit(hall, station);
    test_osw_kind(is_station, 0);
    own_snap_ship_class = test_osz_class;
    test_osk_sit(first, station);
    test_osk_sit(ship, first);
    test_osk_sit(guest, first);
    view_points[0] = x4_component_from_pointer(hall);
    assert(own_snap_is_beside(first) && !own_snap_is_beside(second) && !own_snap_is_players(ship));
    own_snap_zones_put(&gone, 1);
    assert(test_osk_up(ship) == zone && own_snap_zn.out == 1 && !own_snap_zones_apart());
    /* one a player sits in stays his, there too, and the others in that dock are not */
    view_points[0] = x4_component_from_pointer(guest);
    test_osk_sit(ship, first);
    assert(!own_snap_is_beside(first) && own_snap_is_players(guest) && !own_snap_is_players(ship));
    /* THE FAULT (lays67-near): what lies in a dock of the SHIP a player is in was his, too: four laser towers lay in the bay of a
     * player's ship for 950 steps on the other PC, and stood outside at their owner. It goes by its owner: out in a turn, in
     * again, and out for another one that was told there. Its state otherwise stays his while it lies there */
    view_points[0] = x4_component_from_pointer(hall);
    memcpy(station, &is_ship, 8);
    assert(!own_snap_is_beside(first) && own_snap_is_players(ship) && !own_snap_has_player(ship));
    own_snap_zones_put(&gone, 1);
    assert(test_osk_up(ship) == zone && own_snap_zn.out == 1 && !own_snap_zn.own && !own_snap_zones_apart());
    own_snap_zones_put(change, 1);
    assert(test_osk_up(ship) == first && own_snap_zn.dock == 1 && !own_snap_zones_apart());
    const own_snap_zone_rec instead = {0x54, 0x51};
    test_osk_sit(guest, zone);
    own_snap_zones_put(&instead, 1);
    assert(test_osk_up(guest) == first && test_osk_up(ship) == zone && own_snap_zn.room == 1 && !own_snap_zn.own);
    /* the ship itself has a player, and so has the one in its dock while a player sits in that one: nobody lets it out */
    test_osk_sit(guest, zone);
    test_osk_sit(ship, first);
    assert(own_snap_has_player(station) && own_snap_has_player(hall));
    view_points[0] = x4_component_from_pointer(ship);
    assert(own_snap_has_player(ship) && own_snap_has_player(station));
    own_snap_zones_put(&gone, 1);
    assert(test_osk_up(ship) == first && !own_snap_zn.out);
    own_snap_zones_put(&instead, 1);
    assert(test_osk_up(ship) == first && test_osk_up(guest) == zone && own_snap_zn.own == 1);
#ifdef X4_RUST_BRIDGE
    /* the log says why one that was put lies there still: 1 a player's, 2 not whole, 3 X4 did not let it go */
    char lies[160] = "";
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_flies(ship, &gone);
    own_snap_aboard_row(lies, sizeof(lies));
    assert(own_snap_ab.lay == 2 && own_snap_ab.lay_why == 1 && strstr(lies, " lay=2 ") && strstr(lies, " lay_why=1"));
    memcpy(station, &is_station, 8);
    view_points[0] = x4_component_from_pointer(hall);
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &being_built, 4);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_flies(ship, &gone);
    assert(own_snap_ab.lay == 2 && own_snap_ab.lay_why == 2);
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    test_osk_stuck = 1;
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_flies(ship, &gone);
    assert(own_snap_ab.lay == 2 && own_snap_ab.lay_why == 3);
    test_osk_stuck = 0;
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_flies(ship, &gone);
    assert(own_snap_ab.lay == 1 && !own_snap_ab.lay_why && test_osk_up(ship) == zone);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
#endif
    own_snap_ship_class = own_snap_is_class;
    test_osk_sit(first, zone);
    test_osk_sit(ship, first);
    test_osk_sit(guest, zone);
    view_points[0] = view;
    /* X4's code is not here: nothing is called */
    assert(!own_snap_dock_let_go(first, ship, 1) && !own_snap_dock_put_in(second, ship, 1));
    /* THE FAULT (row 442): a pad a player's word keeps for 40 s was free for good, on this PC alone, once a ship its owner had
     * docked was put in. It is open while X4 puts the ship in, and kept until the same time behind that. */
    {
        static unsigned char pad[OWN_SNAP_DOCK_KEPT + 8];
        unsigned char *const time = pad + OWN_SNAP_DOCK_KEPT;
        const double now = 100.0, long_over = 60.0, until = 140.0, nobody = -1.0, x4s = 105.0;
        memcpy(time, &until, 8);
        double before = own_snap_dock_opens(pad, until, now);
        assert(!memcmp(&before, &until, 8) && !memcmp(time, &nobody, 8));
        own_snap_dock_keeps(pad, before);
        assert(!memcmp(time, &until, 8));
        /* one whose time is over is left alone */
        memcpy(time, &long_over, 8);
        before = own_snap_dock_opens(pad, long_over, now);
        own_snap_dock_keeps(pad, before);
        assert(!memcmp(&before, &nobody, 8) && !memcmp(time, &long_over, 8));
        /* and so is what X4 writes itself */
        before = own_snap_dock_opens(pad, until, now);
        memcpy(time, &x4s, 8);
        own_snap_dock_keeps(pad, before);
        assert(!memcmp(time, &x4s, 8));
    }
    test_osk_sit(ship, zone);
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    own_snap_zones_on = 0;
    own_snap_dock_other = own_snap_dock_taken;
    own_snap_dock_leave = own_snap_dock_let_go;
    own_snap_dock_enter = own_snap_dock_put_in;
    own_snap_zone_class = own_snap_is_class;
    own_snap_zone_move = own_snap_move_into;
    join_world_find = find;
}
#ifdef X4_RUST_BRIDGE
/* A ship its owner tells a navigation controller of (own_snap/flies_of.h): the ship 0x31 of the walk's world. */
static unsigned char test_osf_controller[0x48];
static unsigned test_osf_given;
static int test_osf_refuses;
static int test_osf_give(unsigned char *ship, uint64_t key) {
    const unsigned char *const controller = test_osf_controller;
    assert(key == 0x31 && ship == test_osw[5].o);
    test_osf_given++;
    if (!test_osf_refuses) {
        memcpy(ship + JOIN_CONTROLLER, &controller, 8);
    }
    return !test_osf_refuses;
}
static void test_own_snap_flies(void) {
    unsigned char *const zone = test_osw[4].o, *const ship = test_osw[5].o, *const dock = test_osk[0];
    const uintptr_t flies = (uintptr_t)X4P(X4_RVA_NAVIGATION_CONTROLLER_VTABLE), stands = 0x1090;
    const x4_component view = view_points[0];
    unsigned char *const nothing = NULL, *const other = test_osf_controller;
    join_nav_rec told[2];
    memset(told, 0, sizeof(told));
    told[0].portable = 0x31;
    told[1].portable = 0x59; /* not here */
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.nav = told;
    t.nnav = 2;
    own_snap_zone_class = test_osz_class;
    own_snap_flies_give = test_osf_give;
    own_snap_flies_made = own_snap_flies_none = 0;
    test_osk_sit(ship, zone);
    memcpy(test_osf_controller + 0x40, &other, 8); /* the agent of a navigation controller: any */
    assert(!join_nav_agent(ship));
    /* sectors have no owners: nothing is made */
    own_snap_flies_put(&t);
    assert(!test_osf_given);
    own_snap_zones_on = 1;
    /* THE FAULT: it left its dock and is moved by what lets a thing stand, so nothing told of its flight fitted */
    memcpy(test_osf_controller, &stands, 8);
    memcpy(ship + JOIN_CONTROLLER, &other, 8);
    test_osf_refuses = 1;
    own_snap_flies_put(&t);
    assert(test_osf_given == 1 && !own_snap_flies_made && own_snap_flies_none == 1);
    test_osf_refuses = 0;
    memcpy(test_osf_controller, &flies, 8);
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    own_snap_flies_put(&t);
    assert(test_osf_given == 2 && own_snap_flies_made == 1 && join_nav_agent(ship));
    /* it has one: nothing more */
    own_snap_flies_put(&t);
    assert(test_osf_given == 2);
    /* one that lies in a dock here, and a player's, get none */
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    test_osk_sit(ship, dock);
    own_snap_flies_put(&t);
    test_osk_sit(ship, zone);
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_flies_put(&t);
    view_points[0] = view;
    assert(test_osf_given == 2 && own_snap_flies_made == 1 && own_snap_flies_none == 1);
    /* X4's code is not here: nothing is called */
    assert(!own_snap_flies_by_x4(ship, 0x31));
    own_snap_flies_give = own_snap_flies_by_x4;
    own_snap_flies_made = own_snap_flies_none = 0;
    own_snap_zones_on = 0;
    own_snap_zone_class = own_snap_is_class;
}
/* A ship its owner tells to be on its way out of its dock, or into it (own_snap/ways_of.h): the ship 0x31 in the dock 0x51. */
static unsigned char test_osy_controller[0x10];
static unsigned test_osy_outs;
static int test_osy_refuses, test_osy_leaves;
static void test_osy_moves(uint32_t kind) {
    const uintptr_t vtable = (uintptr_t)X4P(kind);
    memcpy(test_osy_controller, &vtable, 8);
}
static int test_osy_out(unsigned char *dock, unsigned char *ship, uint64_t key) {
    assert(key == 0x31 && ship == test_osw[5].o && test_osk_up(ship) == dock);
    test_osy_outs++;
    if (test_osy_leaves) {
        test_osk_sit(ship, test_osk_up(dock));
    } else if (!test_osy_refuses) {
        test_osy_moves(UNDOCK_CONTROLLER_VTABLE);
    }
    return !test_osy_leaves;
}
static int test_osy_enter(unsigned char *dock, unsigned char *ship, uint64_t key) {
    test_osy_moves(DOCK_CONTROLLER_VTABLE);
    return test_osk_enter(dock, ship, key);
}
/* How much room a station takes up: its six records, what of them counts, and that they wait for the end of a turn. */
static void test_own_snap_boxes(void) {
    static _Alignas(16) unsigned char station[2][0xd80], other[0x40];
    static uintptr_t table[OWN_SNAP_BOX_GETTER / 8u + 1u], no_table[OWN_SNAP_BOX_GETTER / 8u + 1u];
    own_snap_box_rec boxes[OWN_SNAP_BOXES], again[OWN_SNAP_BOXES];
    const uintptr_t is_station = (uintptr_t)table, is_none = (uintptr_t)no_table;
    const float size = 3531.0825f, more = size + 0.0234375f;
    const uint32_t rest = 0x7fc12345u;
    uint64_t apart = 7;
    table[OWN_SNAP_BOX_GETTER / 8u] = (uintptr_t)X4P(JOIN_BNDS_GETTER);
    for (unsigned at = 0xc60u; at < 0xd68u; at += 4u) {
        const float number = (float)at;
        memcpy(station[0] + at, &number, 4);
    }
    memcpy(station[0], &is_station, 8);
    memcpy(other, &is_none, 8);
    assert(!own_snap_boxes_of(5, other, boxes) && !own_snap_boxes_of(0, station[0], boxes) && !own_snap_boxes_of(5, NULL, boxes));
    assert(own_snap_boxes_of(5, station[0], boxes));
    /* the same words as the late join's record has, in its order */
    uint32_t join[JOIN_BNDS_WORDS];
    assert(join_bnds_read(station[0], join) && OWN_SNAP_BOXES == JOIN_BNDS_STRUCTS + 1u);
    for (uint32_t which = 0; which < OWN_SNAP_BOXES; which++) {
        const uint32_t words = which < JOIN_BNDS_STRUCTS ? 9u : JOIN_BNDS_TAIL_WORDS;
        assert(boxes[which].key == 5 && boxes[which].which == which && boxes[which].mark == OWN_SNAP_BOX_MARK &&
               !memcmp(boxes[which].words, join + which * 9u, words * 4u));
    }
    /* one that is alike; one a hair apart, which gets what was told; and what no number depends on goes along unsaid */
    memcpy(station[1], station[0], sizeof(station[0]));
    memcpy(station[0] + 0xca4u, &size, 4);
    memcpy(station[1] + 0xca4u, &more, 4);
    assert(own_snap_boxes_of(5, station[0], boxes) && own_snap_boxes_of(5, station[1], again));
    assert(!own_snap_box_apart(&boxes[1], &again[1]) && own_snap_box_apart(&boxes[0], &again[0]) / 100u == 234u);
    assert(!own_snap_box_put(station[1], &boxes[1], &apart, 1) && !apart && own_snap_box_put(station[1], &boxes[0], &apart, 1) == 1 &&
           apart / 100u == 234u && !memcmp(station[0], station[1], sizeof(station[0])));
    memcpy(station[1] + 0xc9cu, &rest, 4); /* the middle's fourth number, */
    memcpy(station[1] + 0xd5cu, &rest, 4); /* and the fourth length: that is a number */
    assert(own_snap_boxes_of(5, station[1], again) && !own_snap_box_apart(&boxes[0], &again[0]) &&
           own_snap_box_apart(&boxes[5], &again[5]) == UINT64_MAX);
    assert(!own_snap_box_put(station[1], &boxes[0], &apart, 1) && own_snap_box_put(station[1], &boxes[5], &apart, 1) == 1 &&
           !memcmp(station[0], station[1], sizeof(station[0])));
    assert(own_snap_box_put(other, &boxes[0], &apart, 1) == -1);
    boxes[1].which = OWN_SNAP_BOXES;
    assert(own_snap_box_put(station[1], &boxes[1], &apart, 1) == -1);
    boxes[1].which = 1;
    /* they wait for the last part of the turn, and nothing else does */
    own_snap_boxes_list list = {NULL, 0, 0};
    boxes[2].mark = OWN_SNAP_HIT_MARK;
    own_snap_boxes_keep(boxes, OWN_SNAP_BOXES); /* no turn is taken in */
    own_snap_boxes_now = &list;
    own_snap_boxes_keep(boxes, OWN_SNAP_BOXES);
    own_snap_boxes_keep(boxes, 1);
    own_snap_boxes_now = NULL;
    assert(list.n == OWN_SNAP_BOXES && list.records[2].which == 3 && !memcmp(&list.records[5], &boxes[0], sizeof(boxes[0])));
    own_snap_boxes_put(&list, NULL); /* the sector is not here */
    assert(!list.n);
    free(list.records);
}
/* A nav context and a module have four boxes each, told and put as a station's; a thing of another kind gets none of them. */
static void test_own_snap_hung_boxes(void) {
    static _Alignas(16) unsigned char things[2][2][1088];
    static uintptr_t tables[2][OWN_SNAP_BOX_GETTER / 8u + 1u];
    const uint32_t first[2] = {X4_OFF_NAV_CONTEXT_BOXES, X4_OFF_WALKABLE_MODULE_BOXES};
    tables[0][OWN_SNAP_BOX_GETTER / 8u] = (uintptr_t)X4P(X4_RVA_NAV_CONTEXT_GET_BOUNDS);
    tables[1][OWN_SNAP_BOX_GETTER / 8u] = (uintptr_t)X4P(X4_RVA_WALKABLE_MODULE_GET_BOUNDS);
    for (unsigned kind = 0; kind < 2u; kind++) {
        own_snap_box_rec boxes[OWN_SNAP_BOXES], again[OWN_SNAP_BOXES];
        const uintptr_t table = (uintptr_t)tables[kind], of_other = (uintptr_t)tables[1u - kind];
        unsigned char *const here = things[kind][0], *const there = things[kind][1];
        uint64_t apart = 0;
        for (unsigned at = first[kind]; at < first[kind] + 4u * 48u; at += 4u) {
            const float number = (float)at;
            memcpy(here + at, &number, 4);
        }
        memcpy(here, &table, 8);
        memcpy(there, &table, 8);
        assert(own_snap_boxes_of(5, here, boxes) == 4u && !own_snap_boxes_of(0, here, boxes));
        assert(own_snap_boxes_of(5, here, boxes) == 4u && own_snap_boxes_of(5, there, again) == 4u);
        for (uint32_t i = 0; i < 4u; i++) {
            const unsigned at = first[kind] + i * 48u;
            assert(boxes[i].which == (kind + 1u) * 16u + i && !memcmp(boxes[i].words, here + at, 36));
            /* counted alone, then put, then alike */
            assert(own_snap_box_put(there, &boxes[i], &apart, 0) == 1);
            assert(!memcmp(again[i].words, there + at, 36));
            assert(own_snap_box_put(there, &boxes[i], &apart, 1) == 1);
            assert(own_snap_box_put(there, &boxes[i], &apart, 1) == 0);
        }
        assert(own_snap_boxes_of(5, there, again) == 4u && !memcmp(boxes, again, 4u * sizeof(boxes[0])));
        boxes[0].which += 4u;
        assert(own_snap_box_put(there, &boxes[0], &apart, 1) == -1); /* there is no fifth */
        memcpy(there, &of_other, 8);
        assert(own_snap_box_put(there, &boxes[1], &apart, 1) == -1);
    }
}
/* What is left in a shield group when its last generator is shot down goes, and a group no part of its ship points to is full; no
 * other is touched. The ship 0x601, whose list has all of them, a part of it that was told, 0x701, a generator without a
 * name, 0x602, and a part no record was told of, which only hangs on the ship. */
enum { TEST_DRY, TEST_DRY_HELD, TEST_HELD, TEST_LOOSE, TEST_NAMELESS, TEST_NO_RATE, TEST_UNTOLD, TEST_GROUPS };
static _Alignas(16) unsigned char test_drained_group[TEST_GROUPS][0x100];
static const unsigned char *test_drained_list[TEST_GROUPS];
static unsigned char test_drained_things[4][0x700];
static _Alignas(16) unsigned char test_drained_mods[0x30];
static const double test_drained_left = 250.0, test_drained_hit = 4000.0, test_drained_room = 500.0;
static void *test_drained_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x601 && runtime <= 0x602 ? test_drained_things[runtime - 0x601]
           : runtime == 0x701                   ? test_drained_things[2]
                                                : NULL;
}
static void test_drained_make(void) {
    static const uint64_t runtimes[3] = {0x601, 0x602, 0x701}, nameless = 0x602;
    static const unsigned holds[3] = {TEST_HELD, TEST_NAMELESS, TEST_DRY_HELD};
    const uintptr_t vtable = 0x1050, list[2] = {(uintptr_t)test_drained_list, (uintptr_t)(test_drained_list + TEST_GROUPS)};
    const uintptr_t generators[2] = {(uintptr_t)&nameless, (uintptr_t)(&nameless + 1)};
    const float rate = 10.0f, factor = 1.0f;
    memset(test_drained_group, 0, sizeof(test_drained_group));
    memset(test_drained_things, 0, sizeof(test_drained_things));
    for (unsigned i = 0; i < TEST_GROUPS; i++) {
        unsigned char *const g = test_drained_group[i];
        *(void **)(g + JOIN_SHIELD_SOURCE) = X4P(JOIN_SHIELD_SOURCE_VT);
        memcpy(g + JOIN_SHIELD_SOURCE + 8, &(unsigned char *){g}, 8);
        memcpy(g + JOIN_SHIELD_VALUE, &test_drained_left, 8);
        memcpy(g + JOIN_SHIELD_CHANGED, &test_drained_hit, 8);
        memcpy(g + JOIN_SHIELD_FACTOR, &factor, 4);
        if (i != TEST_DRY && i != TEST_DRY_HELD) {
            memcpy(g + JOIN_SHIELD_MAX, &test_drained_room, 8);
        }
        if (i != TEST_NO_RATE) {
            memcpy(g + JOIN_SHIELD_RATE, &rate, 4);
        }
        test_drained_list[i] = g;
    }
    memcpy(test_drained_group[TEST_NAMELESS] + JOIN_SHIELD_BEGIN, generators, 16);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(test_drained_things[i], &vtable, 8);
        memcpy(test_drained_things[i] + 8, &runtimes[i], 8);
        memcpy(test_drained_things[i] + JOIN_SHIELD_GROUP, &test_drained_list[holds[i]], 8);
    }
    memcpy(test_drained_things[0] + JOIN_SHGR_LIST, list, 16);
    /* X4's table of what hangs on a thing: blocks of lists */
    static uintptr_t child[1], block[4], table[5];
    child[0] = (uintptr_t)test_drained_things[3];
    block[0] = (uintptr_t)child;
    block[1] = block[2] = (uintptr_t)(child + 1);
    table[1] = (uintptr_t)block;
    table[2] = table[3] = (uintptr_t)(block + 4);
    memcpy(test_drained_things[0] + X4_OFF_COMPONENT_CHILDREN, &(uintptr_t *){table}, 8);
    memcpy(test_drained_things[3] + JOIN_SHIELD_GROUP, &test_drained_list[TEST_UNTOLD], 8);
}
/* The group `which` has `value`, since `changed`. */
static int test_drained_has(unsigned which, double value, double changed) {
    double has[2];
    memcpy(&has[0], test_drained_group[which] + JOIN_SHIELD_VALUE, 8);
    memcpy(&has[1], test_drained_group[which] + JOIN_SHIELD_CHANGED, 8);
    return has[0] == value && has[1] == changed;
}
static int test_drained_stays(unsigned which) {
    return test_drained_has(which, test_drained_left, test_drained_hit);
}
static void test_own_snap_drained(void) {
    const join_find_fn find = join_world_find;
    const uintptr_t kind = join_need_vt;
    const int zones_on = own_snap_zones_on, want = own_snap_loose_want;
    __typeof__(view_points) views;
    uintptr_t told[2] = {(uintptr_t)test_drained_group[TEST_HELD], (uintptr_t)test_drained_group[TEST_DRY_HELD]};
    const own_snap_groups held = {told, 2};
    const uintptr_t first = (uintptr_t)test_drained_list, end = first + sizeof(test_drained_list);
    uint64_t put[2] = {0, 0}, most = 0;
    join_health_rec hulls[2];
    join_tables t;
    memcpy(views, view_points, sizeof(views));
    memset(view_points, 0, sizeof(view_points));
    memset(hulls, 0, sizeof(hulls));
    hulls[0].portable = 0x31;
    hulls[1].portable = 0x41;
    memset(&t, 0, sizeof(t));
    t.health = hulls;
    t.nhealth = 2;
    join_world_find = test_drained_find;
    join_need_vt = 0x1050;
    own_snap_loose_want = 1;
    /* sectors have no owners: nothing is touched */
    test_drained_make();
    own_snap_zones_on = 0;
    own_snap_drained_rest(&t);
    for (unsigned i = 0; i < TEST_GROUPS; i++) {
        assert(test_drained_stays(i));
    }
    /* THE FAULT: the table a put is taken in with has records and no ids, so none was ever emptied */
    own_snap_zones_on = 1;
    assert(!t.nids);
    own_snap_drained_rest(&t);
    assert(test_drained_has(TEST_DRY, 0.0, 0.0) && test_drained_has(TEST_DRY_HELD, 0.0, 0.0));
    /* and one with a generator that works, to which nothing points, is full */
    assert(test_drained_has(TEST_LOOSE, test_drained_room, 0.0) && test_drained_has(TEST_NO_RATE, test_drained_room, 0.0));
    /* what a part that was told, or its own generator, points to stays; that of a part without a record is full on every PC */
    assert(test_drained_stays(TEST_HELD) && test_drained_stays(TEST_NAMELESS));
    assert(test_drained_has(TEST_UNTOLD, test_drained_room, 0.0));
    /* THE FAULT: where nothing comes back it was empty on the PC that had it worn, and full on the one that had it full */
    test_drained_make();
    memcpy(test_drained_group[TEST_NO_RATE] + JOIN_SHIELD_VALUE, &test_drained_room, 8);
    own_snap_drained_rest(&t);
    assert(test_drained_has(TEST_NO_RATE, test_drained_room, 0.0));
    /* more room by what was built in, as X4 has it */
    test_drained_make();
    memcpy(test_drained_group[TEST_NO_RATE] + JOIN_SHIELD_MODS, &(const unsigned char *){test_drained_mods}, 8);
    memcpy(test_drained_mods + 0x18, &(const float[3]){2.0f, 1.0f, 1.0f}, 12);
    own_snap_drained_rest(&t);
    assert(test_drained_has(TEST_NO_RATE, 2.0 * test_drained_room, 0.0));
    /* they are counted apart, and once */
    test_drained_make();
    own_snap_drains(test_drained_things[0], first, end, &held, 0, put);
    assert(put[0] == 2 && put[1] == 3);
    own_snap_drains(test_drained_things[0], first, end, &held, 0, put);
    assert(put[0] == 2 && put[1] == 3);
    /* a player's ship keeps what a part still has, though its generators are shot down, but not what nobody can hit */
    test_drained_make();
    memset(put, 0, sizeof(put));
    own_snap_drains(test_drained_things[0], first, end, &held, 1, put);
    assert(put[0] == 1 && put[1] == 3 && test_drained_stays(TEST_DRY_HELD) && test_drained_has(TEST_DRY, 0.0, 0.0));
    /* X4MP_LOOSE_SHIELDS=0, the counter-proof: those without a generator alone */
    own_snap_loose_want = 0;
    test_drained_make();
    memset(put, 0, sizeof(put));
    own_snap_drains(test_drained_things[0], first, end, &held, 0, put);
    assert(put[0] == 2 && !put[1] && test_drained_stays(TEST_LOOSE) && test_drained_stays(TEST_NO_RATE));
    assert(own_snap_is_drained(most));
    memcpy(&most, &test_drained_room, 8);
    assert(!own_snap_is_drained(most));
    own_snap_loose_want = want;
    own_snap_zones_on = zones_on;
    join_need_vt = kind;
    join_world_find = find;
    memcpy(view_points, views, sizeof(views));
}
/* The same name is the same in a sum, whatever number it has on this PC, and another name is another one. */
static void test_own_snap_shield_names(void) {
    uint32_t here[8];
    const uint64_t named = own_snap_shields_named, unnamed = own_snap_shields_unnamed;
    uint64_t *table, *entries, first[4];
    test_names_keep(0);
    test_names_put(1);
    for (uint32_t i = 0; i < 8; i++) {
        here[i] = own_snap_shield_name(i);
        for (uint32_t k = 0; k < i; k++) {
            assert(here[k] != here[i]);
        }
    }
    assert(own_snap_shields_named == named + 8 && own_snap_shields_unnamed == unnamed);
    /* THE FAULT: the other PC met the third name before the second */
    memcpy(&table, X4P(SLOTW_STRINGS), 8);
    entries = (uint64_t *)(uintptr_t)table[8];
    memcpy(first, entries + 4 * 2, sizeof(first));
    memcpy(entries + 4 * 2, entries + 4 * 3, sizeof(first));
    memcpy(entries + 4 * 3, first, sizeof(first));
    assert(own_snap_shield_name(3) == here[2] && own_snap_shield_name(2) == here[3]);
    /* no table: it counts without a name, and is counted */
    test_names_put(0);
    assert(!own_snap_shield_name(2) && own_snap_shields_unnamed == unnamed + 1);
    test_names_keep(1);
}

static void test_own_snap_ways(void) {
    unsigned char *const zone = test_osw[4].o, *const ship = test_osw[5].o, *const dock = test_osk[0],
                         *const by = test_osy_controller, *const nothing = NULL;
    join_find_fn find = join_world_find;
    const x4_component view = view_points[0];
    join_dock_rec told[2];
    memset(told, 0, sizeof(told));
    told[0].portable = 0x31;
    told[1].portable = 0x59; /* not here */
    told[0].kind = told[1].kind = UNDOCK_CONTROLLER_VTABLE;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.dock = told;
    t.ndock = 2;
    join_world_find = test_osk_find;
    own_snap_zone_class = test_osz_class;
    own_snap_dock_leave = test_osk_leave;
    own_snap_dock_enter = test_osy_enter;
    own_snap_way_out = test_osy_out;
    own_snap_ways_made = own_snap_ways_none = 0;
    for (unsigned i = 1; i < TEST_OSK_NODES; i++) {
        test_osk_sit(test_osk[i], zone);
    }
    test_osk_sit(dock, zone);
    test_osk_sit(ship, dock);
    memcpy(ship + JOIN_CONTROLLER, &by, 8);
    test_osy_moves(DOCK_CONTROLLER_VTABLE);
    /* sectors have no owners: nothing begins */
    own_snap_ways_put(&t);
    assert(!test_osy_outs);
    own_snap_zones_on = 1;
    /* THE FAULT: at its owner it is on its way out, here it lies still, and what was told of its way had no place */
    test_osy_refuses = 1;
    own_snap_ways_put(&t);
    assert(test_osy_outs == 1 && !own_snap_ways_made && own_snap_ways_none == 1);
    test_osy_refuses = 0;
    own_snap_ways_put(&t);
    assert(test_osy_outs == 2 && own_snap_ways_made == 1 && own_snap_moved_by(ship) == UNDOCK_CONTROLLER_VTABLE &&
           test_osk_up(ship) == dock);
    /* it is on its way already: nothing more */
    own_snap_ways_put(&t);
    assert(test_osy_outs == 2 && own_snap_ways_made == 1 && own_snap_ways_none == 1);
    /* it turned back at its owner: out and in again */
    told[0].kind = DOCK_CONTROLLER_VTABLE;
    own_snap_ways_put(&t);
    assert(test_osy_outs == 2 && own_snap_ways_made == 2 && own_snap_moved_by(ship) == DOCK_CONTROLLER_VTABLE &&
           test_osk_up(ship) == dock);
    /* one a yard still builds is not let out: it is counted */
    const uint32_t being_built = 1, whole = 0;
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &being_built, 4);
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    own_snap_ways_put(&t);
    assert(own_snap_ways_made == 2 && own_snap_ways_none == 2 && test_osk_up(ship) == dock);
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    /* X4 lets it out at once: it goes back into its dock, and is counted */
    told[0].kind = UNDOCK_CONTROLLER_VTABLE;
    memcpy(ship + JOIN_CONTROLLER, &by, 8);
    test_osy_leaves = 1;
    own_snap_ways_put(&t);
    assert(test_osy_outs == 3 && own_snap_ways_none == 3 && test_osk_up(ship) == dock);
    test_osy_leaves = 0;
    /* one that is out in the zone here, too, is left to own_snap_glides_out */
    own_snap_ways_past = 0;
    test_osk_sit(ship, zone);
    own_snap_ways_put(&t);
    assert(!own_snap_ways_past);
    /* one that is out in the zone here and is to come in, and a player's, stay as they are, and are counted */
    told[0].kind = DOCK_CONTROLLER_VTABLE;
    test_osy_moves(UNDOCK_CONTROLLER_VTABLE);
    own_snap_ways_put(&t);
    told[0].kind = UNDOCK_CONTROLLER_VTABLE;
    test_osy_moves(DOCK_CONTROLLER_VTABLE);
    assert(own_snap_ways_past == 1 && own_snap_ways_past_key == 0x31 && own_snap_ways_past_why == OWN_SNAP_WAYS_NO_DOCK);
    test_osk_sit(ship, dock);
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_ways_put(&t);
    assert(own_snap_ways_past == 2 && own_snap_ways_past_why == OWN_SNAP_WAYS_PLAYERS);
    view_points[0] = view;
    assert(test_osy_outs == 3 && own_snap_ways_made == 2 && own_snap_ways_none == 3);
    own_snap_ways_past = own_snap_ways_past_key = own_snap_ways_past_why = 0;
    /* X4's code is not here: nothing is called */
    assert(!own_snap_way_out_by_x4(dock, ship, 0x31));
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    test_osk_sit(ship, zone);
    own_snap_way_out = own_snap_way_out_by_x4;
    own_snap_dock_leave = own_snap_dock_let_go;
    own_snap_dock_enter = own_snap_dock_put_in;
    own_snap_ways_made = own_snap_ways_none = 0;
    own_snap_zones_on = 0;
    own_snap_zone_class = own_snap_is_class;
    join_world_find = find;
}
/* Who is aboard a ship that crosses (own_snap/aboard_of.h), in the walk's sector 22: a zone 0x66 with a miner 0x61, whose docks
 * are 0x62 and 0x63, and its drones 0x64 and 0x65. X4's calls are stand-ins: who lets go is in the zone. */
enum {
    TEST_OSA_ZONE,
    TEST_OSA_MINER,
    TEST_OSA_DOCK,
    TEST_OSA_OTHER,
    TEST_OSA_DRONE,
    TEST_OSA_SECOND,
    TEST_OSA_NODES
};
static test_osw_node test_osa[TEST_OSA_NODES];
static int test_osa_stuck;
static void *test_osa_find(void *map, uint64_t runtime, unsigned mode) {
    return runtime >= 0x901 && runtime < 0x901 + TEST_OSA_NODES ? test_osa[runtime - 0x901].o
                                                                : test_osw_find(map, runtime, mode);
}
static unsigned char *test_osa_other(unsigned char *dock, const unsigned char *ship) {
    for (unsigned i = TEST_OSA_DRONE; i <= TEST_OSA_SECOND; i++) {
        if (test_osa[i].o != ship && test_osk_up(test_osa[i].o) == dock) {
            return test_osa[i].o;
        }
    }
    return NULL;
}
static unsigned test_osa_leaves, test_osa_enters;
static int test_osa_leave(unsigned char *dock, unsigned char *ship, uint64_t key) {
    assert(key && test_osk_up(ship) == dock);
    test_osa_leaves++;
    if (!test_osa_stuck) {
        test_osk_sit(ship, test_osa[TEST_OSA_ZONE].o);
    }
    return !test_osa_stuck;
}
static int test_osa_enter(unsigned char *dock, unsigned char *ship, uint64_t key) {
    assert(key && !test_osa_other(dock, ship));
    test_osa_enters++;
    test_osk_sit(ship, dock);
    return 1;
}
static void test_own_snap_aboard(void) {
    static const uintptr_t vtable[TEST_OSA_NODES] = {0x1040, 0x1050, 0x1070, 0x1070, 0x1050, 0x1050};
    static const int parent[TEST_OSA_NODES] = {-1, TEST_OSA_ZONE, TEST_OSA_MINER, TEST_OSA_MINER, TEST_OSA_DOCK,
                                               TEST_OSA_OTHER};
    static const uint64_t key[TEST_OSA_NODES] = {0x66, 0x61, 0x62, 0x63, 0x64, 0x65};
    unsigned char *const zone = test_osa[TEST_OSA_ZONE].o, *const dock = test_osa[TEST_OSA_DOCK].o,
                         *const drone = test_osa[TEST_OSA_DRONE].o, *const second = test_osa[TEST_OSA_SECOND].o;
    join_find_fn find = join_world_find;
    const x4_component view = view_points[0];
    join_id_rec ids[TEST_OSA_NODES - 1];
    join_tables t;
    memset(test_osa, 0, sizeof(test_osa));
    memset(&t, 0, sizeof(t));
    for (unsigned i = 0; i < TEST_OSA_NODES; i++) {
        test_osw_make_in(test_osa, i, vtable[i], 0x901 + i, parent[i]);
        assert(world_identity_record(0x901 + i, key[i]));
        if (i) {
            ids[i - 1] = (join_id_rec){0x901 + i, key[i], WORLD_KEY_SAVED, 0};
        }
    }
    test_osk_sit(zone, test_osw[2].o);
    join_world_find = test_osa_find;
    own_snap_zone_class = test_osz_class;
    own_snap_dock_other = test_osa_other;
    own_snap_dock_leave = test_osa_leave;
    own_snap_dock_enter = test_osa_enter;
    test_osa_stuck = 0;
    /* its owner's: the first drone is out, the second has landed where the first was */
    unsigned char state[256] = "st", empty[256] = "st";
    char row[128] = "";
    t.ids = ids;
    t.nids = TEST_OSA_NODES - 1;
    test_osk_sit(drone, zone);
    test_osk_sit(second, dock);
    const int64_t with = own_snap_aboard_behind(&t, 0x902, 9, state, 2, sizeof(state));
    assert(with == 2 + 2 * (int64_t)sizeof(own_snap_zone_rec) + 24);
    assert(own_snap_aboard_behind(&t, 0x902, 9, empty, 2, (size_t)with - 1) == -1 &&
           own_snap_aboard_behind(&t, 0x902, 9, empty, -1, sizeof(empty)) == -1);
    /* he takes in what he told: nothing changes */
    size_t size = (size_t)with;
    assert(own_snap_aboard_from(state, &size) && size == 2 && own_snap_ab.told == 1);
    own_snap_aboard_row(row, sizeof(row));
    assert(!strstr(row, "aboard=") && test_osk_up(second) == dock && test_osk_up(drone) == zone);
    /* THE FAULT: elsewhere the first is aboard and the second out. The first would go along, though nobody told of it */
    test_osk_sit(second, zone);
    test_osk_sit(drone, dock);
    size = (size_t)with;
    assert(own_snap_aboard_from(state, &size) && size == 2);
    assert(test_osk_up(drone) == zone && test_osk_up(second) == dock);
    own_snap_aboard_row(row, sizeof(row));
    assert(strstr(row, " aboard=1/1/1/0/0 last=64"));
    /* nobody is aboard at its owner: all let go; a state without a list changes nothing */
    size = 2;
    assert(own_snap_aboard_from(state, &size) && size == 2 && test_osk_up(second) == dock && !own_snap_ab.out);
    test_osk_sit(second, zone);
    const int64_t alone = own_snap_aboard_behind(&t, 0x902, 9, empty, 2, sizeof(empty));
    test_osk_sit(second, dock);
    size = (size_t)alone;
    assert(own_snap_aboard_from(empty, &size) && test_osk_up(second) == zone && own_snap_ab.out == 1);
    /* THE FAULT: the ship itself flies at its owner and lies in a dock here. It lets go of it, and once is enough */
    unsigned char *const miner = test_osa[TEST_OSA_MINER].o;
    test_osk_sit(test_osk[0], zone);
    test_osk_sit(miner, test_osk[0]);
    size = (size_t)alone;
    assert(own_snap_aboard_from(empty, &size) && test_osk_up(miner) == zone && own_snap_ab.lay == 1);
    size = (size_t)alone;
    assert(own_snap_aboard_from(empty, &size) && test_osk_up(miner) == zone && !own_snap_ab.lay);
    /* THE FAULT: it hangs in another zone here than at its owner, and X4 turned the place that was told from that one. It is
     * hung into its owner's first, and once is enough */
    static unsigned char away[sizeof(test_osa[0].o)];
    const uint64_t hung[2] = {own_snap_hung, own_snap_hung_not}, no_key = 0x9ff;
    unsigned char other[256] = "st";
    memcpy(away, zone, sizeof(away));
    memcpy(away + 8, &no_key, 8);
    own_snap_zone_move = test_osz_move;
    test_osz_moves = 0;
    row[0] = 0;
    test_osk_sit(miner, away);
    size = (size_t)alone;
    assert(own_snap_aboard_from(empty, &size) && test_osk_up(miner) == zone && own_snap_ab.hung == 1 && !own_snap_ab.lay);
    own_snap_aboard_row(row, sizeof(row));
    assert(strstr(row, " hung=1/") && own_snap_hung == hung[0] + 1);
    size = (size_t)alone;
    assert(own_snap_aboard_from(empty, &size) && !own_snap_ab.hung && test_osz_moves == 1);
    /* its owner's zone is not here: it stays, and that is said */
    const own_snap_zone_rec nowhere = {0x61, 0x99};
    size_t with_one = 0;
    unsigned char *const lost = own_snap_trailer_append(other, 2, &nowhere, sizeof(nowhere), 1, 9, OWN_SNAP_ABOARD_MAGIC,
                                                        &with_one);
    test_osk_sit(miner, away);
    assert(lost && own_snap_aboard_from(lost, &with_one) && with_one == 2 && test_osk_up(miner) == away);
    assert(own_snap_ab.hung == -1 && own_snap_hung_not == hung[1] + 1 && test_osz_moves == 1);
    free(lost);
    test_osk_sit(miner, zone);
    /* THE FAULT: one that is told where it stays lies in a dock at its owner, and every PC let go of it. It stays there, and
     * where it flies it goes back into it */
    test_osk_sit(drone, dock);
    const int64_t lies = own_snap_aboard_behind(&t, 0x905, 9, other, 2, sizeof(other));
    size = (size_t)lies;
    assert(own_snap_aboard_from(other, &size) && test_osk_up(drone) == dock && !own_snap_ab.lay && !own_snap_ab.hung);
    test_osk_sit(drone, zone);
    size = (size_t)lies;
    assert(own_snap_aboard_from(other, &size) && test_osk_up(drone) == dock && own_snap_ab.hung == 1);
    test_osk_sit(drone, zone);
    own_snap_zone_move = own_snap_move_into;
    /* X4 does not let it go: that is said */
    test_osk_sit(miner, test_osk[0]);
    test_osa_stuck = 1;
    size = (size_t)alone;
    row[0] = 0;
    assert(own_snap_aboard_from(empty, &size) && test_osk_up(miner) == test_osk[0] && own_snap_ab.lay == 2);
    own_snap_aboard_row(row, sizeof(row));
    assert(!strncmp(row, " lay=2 sits=", 12));
    test_osa_stuck = 0;
    test_osk_sit(miner, zone);
    /* one that is not here; one that X4 does not let go, and a player's: they are counted */
    const own_snap_zone_rec missing[2] = {{0x61, 0}, {0x69, 0x62}};
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(missing, 2);
    assert(own_snap_ab.absent == 1 && !own_snap_ab.apart && own_snap_ab.last == 0x69);
    test_osk_sit(drone, dock);
    test_osa_stuck = 1;
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(missing, 1);
    assert(own_snap_ab.apart == 1 && !own_snap_ab.out && own_snap_ab.last == 0x64);
    row[0] = 0;
    own_snap_aboard_row(row, sizeof(row));
    assert(strstr(row, " last=64 stays=64:62:3/0/0")); /* the log says which, where and why */
    test_osa_stuck = 0;
    const own_snap_zone_rec nobody = {0x69, 0}; /* nor one whose ship is not here */
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(&nobody, 1);
    assert(own_snap_ab.apart == 1 && own_snap_ab.last == 0x69);
    view_points[0] = x4_component_from_pointer(drone);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(missing, 1);
    assert(own_snap_ab.apart == 1 && test_osk_up(drone) == dock && own_snap_ab.stays.why == 1);
    view_points[0] = view;
    /* THE FAULT: both are in one dock, and on this PC the first was put there only now, so X4 goes through them the other way
     * round. Whatever else the dock holds, and an emptied place, stay where they are; and once is enough */
    test_osw_node *const store = &test_osa[TEST_OSA_DOCK];
    const unsigned char *const shut = test_osa[TEST_OSA_OTHER].o;
    const own_snap_zone_rec both[3] = {{0x61, 0}, {0x65, 0x62}, {0x64, 0x62}};
    const uint64_t turned = own_snap_ab_turned;
    const unsigned char *const kids[4] = {second, shut, NULL, drone};
    const unsigned char *const *from = store->kids, *const *to = store->kids + 4;
    uint32_t flags[3] = {0x40u, 0x40u, 0x40u};
    const test_osw_node was = *store;
    test_osk_sit(second, dock);
    memcpy(store->kids, kids, sizeof(kids));
    memcpy(store->bucket, &from, 8);
    memcpy(store->bucket + 8, &to, 8);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(dock + own_snap_kids_flags[i], &flags[i], 4);
    }
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(both, 3);
    assert(own_snap_ab.turned == 2 && own_snap_ab_turned == turned + 2);
    assert(store->kids[0] == drone && store->kids[1] == shut && !store->kids[2] && store->kids[3] == second);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(&flags[i], dock + own_snap_kids_flags[i], 4);
        assert(flags[i] == 0x42u);
    }
    row[0] = 0;
    own_snap_aboard_row(row, sizeof(row));
    assert(strstr(row, " turned=2/"));
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    own_snap_aboard_put(both, 3);
    assert(!own_snap_ab.turned && own_snap_ab_turned == turned + 2 && store->kids[0] == drone);
    *store = was;
    /* THE FAULT: the ship dies. At its owner the second drone is aboard and the first is out; elsewhere it is the other way
     * round, and X4 would kill the wrong one with the ship. The ship itself stays in the dock it lies in. */
    uint64_t pairs[4] = {0};
    uint32_t did[5] = {9, 9, 9, 9, 9};
    test_osk_sit(drone, zone);
    test_osk_sit(second, dock);
    assert(own_snap_aboard_who(0x902, pairs, 2) == 1 && pairs[0] == 0x906 && pairs[1] == 0x903);
    assert(own_snap_aboard_who(0x902, pairs, 0) == -1 && own_snap_aboard_who(0x777, pairs, 2) == -1);
    const uint64_t told[2] = {0x65, 0x62};
    own_snap_aboard_are(0x61, told, 1, 0, did);
    assert(!did[0] && !did[1] && !did[2] && !did[3] && !did[4] && test_osk_up(second) == dock);
    test_osk_sit(second, zone);
    test_osk_sit(drone, dock);
    test_osk_sit(miner, test_osk[0]);
    own_snap_aboard_are(0x61, told, 1, 0, did);
    assert(did[0] == 1 && did[1] == 1 && !did[2] && !did[3] && !did[4]);
    assert(test_osk_up(drone) == zone && test_osk_up(second) == dock && test_osk_up(miner) == test_osk[0]);
    /* THE FAULT (recorded game X1): a ship told to go down with the one it lies in was on its way out at its owner by then.
     * It is laid into its dock anew; a player's, one that flies and one that is not here stay as they are */
    test_osa_leaves = test_osa_enters = 0;
    assert(own_snap_aboard_anew(0x65) == 1 && test_osk_up(second) == dock);
    assert(test_osa_leaves == 1 && test_osa_enters == 1);
    view_points[0] = x4_component_from_pointer(second);
    assert(!own_snap_aboard_anew(0x65));
    view_points[0] = view;
    assert(!own_snap_aboard_anew(0x64) && !own_snap_aboard_anew(0x69) && test_osa_leaves == 1);
    test_osa_stuck = 1;
    assert(!own_snap_aboard_anew(0x65) && test_osa_leaves == 2 && test_osa_enters == 1);
    test_osa_stuck = 0;
    /* THE FAULT (sr19-still, 4,639): the ship goes into another sector of its owner. The second drone landed on it there since it
     * was told last; here it flies, and would stay behind for good. It goes along, the first does not, and the ship lets go of the
     * dock it lies in here. Once is enough */
    test_osk_sit(second, zone);
    test_osk_sit(drone, dock);
    own_snap_aboard_are(0x61, told, 1, 1, did);
    assert(did[0] == 1 && did[1] == 1 && !did[2] && !did[3] && did[4] == 1);
    assert(test_osk_up(drone) == zone && test_osk_up(second) == dock && test_osk_up(miner) == zone);
    own_snap_aboard_are(0x61, told, 1, 1, did);
    assert(!did[0] && !did[1] && !did[2] && !did[3] && !did[4]);
    /* its dock is not here: that is counted, and the log says how */
    const uint64_t no_dock[2] = {0x64, 0x69};
    own_snap_aboard_are(0x61, no_dock, 1, 1, did);
    row[0] = 0;
    own_snap_aboard_row(row, sizeof(row));
    assert(did[0] == 1 && did[3] == 1 && test_osk_up(drone) == zone && strstr(row, " how=1/0/0/0/0"));
    test_osk_sit(second, dock);
    own_snap_aboard_are(0x61, told, 0, 0, did); /* nobody was aboard: both live */
    assert(did[0] == 1 && !did[1] && test_osk_up(second) == zone && test_osk_up(drone) == zone);
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    own_snap_dock_other = own_snap_dock_taken;
    own_snap_dock_leave = own_snap_dock_let_go;
    own_snap_dock_enter = own_snap_dock_put_in;
    own_snap_zone_class = own_snap_is_class;
    join_world_find = find;
}
/* The zones a ship that leaves brings (own_snap/brings_of.h), in the walk's world: the zone 0x40 of sector 23 counts as made
 * in the session, and so does 0x43, which is not here. */
static uint32_t test_osb_makes;
static int test_osb_class(const unsigned char *object, unsigned klass) {
    uintptr_t vtable = 0;
    if (object) {
        memcpy(&vtable, object, 8);
    }
    return klass == X4_CLASS_SECTOR ? vtable == 0x1030 : test_osz_class(object, klass);
}
static int test_osb_is(uint64_t key, const unsigned char *sector) {
    return sector == test_osw[3].o && (key == 0x40 || key == 0x41);
}
static void test_osb_head(unsigned char *zone, uint64_t key, unsigned char *sector, uint64_t in, own_snap_make_rec *r) {
    assert(zone == test_osw[7].o && sector == test_osw[3].o);
    memset(r, 0, sizeof(*r));
    r->key = key;
    r->sector = in;
    r->pos[2] = 7.0f;
}
static void test_osb_make(const own_snap_make_rec *r, uint32_t n) {
    assert(own_snap_make_at_once && n == 2 && r[0].key == 0x40 && r[1].key == 0x43 && r[1].sector == 23);
    assert(world_identity_record(0x703, 0x43)); /* the one that is not here is made */
    test_osb_makes++;
}
static void test_osb_none(const own_snap_make_rec *r, uint32_t n) {
    (void)r;
    assert(!n);
}
/* A zone told by a record of its own: X4 makes the first one, and not the second. */
static uint32_t test_osb_zones;
static void test_osb_zone(const own_snap_make_rec *r, uint32_t n) {
    assert(own_snap_make_at_once && n == 1 && r->sector == 23 && r->pos[0] == 5.0f && r->pos[2] == 7.0f);
    assert(!r->nkids && !r->kids_all && !r->zref_has);
    assert(r->key != 0x44 || world_identity_record(0x704, 0x44));
    test_osb_zones++;
}
/* Whether the zone's sector is not being handed over, and is this PC's (1) or another's (2). */
static int test_osb_is_open = 2;
static int test_osb_fits(const own_snap_make_rec *r) {
    return r->sector == 23 ? test_osb_is_open : 0;
}
static void test_own_snap_brings(void) {
    static unsigned char out[4096];
    static own_snap_make_rec made[OWN_SNAP_MAKE_MAX];
    join_route_rec route[2];
    join_tables t;
    memset(route, 0, sizeof(route));
    memset(&t, 0, sizeof(t));
    route[0].portable = route[1].portable = 0x31;
    route[1].kind = JOIN_ROUTE_POINT;
    route[1].ref[0] = 0x40; /* THE FAULT: its way goes through a zone only its owner has */
    route[1].ref[1] = 0x30; /* one of the save, */
    route[0].ref[0] = 0x41; /* a ship, */
    route[0].ref[1] = 0x99; /* and what is nowhere are not brought */
    t.route = route;
    t.nroute = 2;
    own_snap_zone_class = test_osb_class;
    own_snap_brings_is = test_osb_is;
    own_snap_brings_head = test_osb_head;
    own_snap_brings_makes = test_osb_make;
    own_snap_brings_only = UINT64_MAX;
    own_snap_brings_fits = test_osb_fits;
    assert(own_snap_brings_tell(&t, 0, made, 0) == 1 && made[0].key == 0x40 && made[0].sector == 23);
    assert(!own_snap_named && !own_snap_named_only);
    /* a turn: its own sector's zones it tells anyhow, and what another part named goes once */
    assert(!own_snap_brings_tell(&t, 23, made, 0) && own_snap_brings_tell(&t, 22, made, 1) == 1);
    made[0].key = 0x43;
    assert(own_snap_brings_tell(&t, 22, made, 1) == 2 && made[0].key == 0x43 && made[1].key == 0x40);
    assert(own_snap_brings_tell(&t, 0, made, OWN_SNAP_MAKE_MAX) == OWN_SNAP_MAKE_MAX); /* no more fit */
    own_snap_brings_only = CREATED_BIT; /* of the save: not even looked at */
    assert(!own_snap_brings_tell(&t, 0, made, 0));
    own_snap_brings_only = UINT64_MAX;
    assert(own_snap_brings_tell(&t, 0, made, 0) == 1 && made[0].key == 0x40);
    /* behind the state it is found again, and the state is as long as before */
    memset(out, 5, 40);
    const int64_t with = own_snap_brings_behind(&t, 77, out, 40, sizeof(out));
    assert(with == 40 + (int64_t)sizeof(*made) + 24);
    size_t size = (size_t)with;
    own_snap_make_rec both[2] = {made[0], made[0]};
    both[1].key = 0x43;
    size_t length = 0;
    unsigned char *const two = own_snap_trailer_append(out, 40, both, sizeof(both[0]), 2, 77, OWN_SNAP_MAKE_MAGIC, &length);
    assert(two && own_snap_brings_from(two, &length) && length == 40 && test_osb_makes == 1);
    /* one of the two was here already */
    assert(own_snap_brings == 2 && own_snap_brings_made == 1 && !own_snap_make_at_once);
    free(two);
    /* THE SECOND FAULT: the sector they are in is handed over now. None is made, and nothing else of the state stays out */
    unsigned char *const late = own_snap_trailer_append(out, 40, both, sizeof(both[0]), 2, 77, OWN_SNAP_MAKE_MAGIC, &length);
    test_osb_is_open = 0;
    own_snap_brings_makes = test_osb_none;
    assert(late && own_snap_brings_from(late, &length) && length == 40 && !own_snap_brings && !own_snap_brings_made);
    /* THE THIRD FAULT: its owner has let such a zone go, and has the way of the ship that comes alone to hold it */
    for (test_osb_is_open = 1; test_osb_is_open < 3; test_osb_is_open++) {
        both[0].zref_has = both[1].zref_has = 1;
        assert(own_snap_brings_sift(0, both, 2) == 2 && own_snap_brings_sift(22, both, 2) == 2);
        assert(both[0].zref_has == (test_osb_is_open == 2) && both[1].zref_has == both[0].zref_has);
    }
    both[0].zref_has = both[1].zref_has = 1;
    test_osb_is_open = 1;
    assert(own_snap_brings_sift(23, both, 2) == 2 && both[0].zref_has); /* a turn's own sector is another PC's */
    test_osb_is_open = 2;
    own_snap_brings_makes = test_osb_make;
    free(late);
    /* a state as it is told: the ship's own place is behind it, and the zones behind that. Both are found */
    static unsigned char away[sizeof(test_osw[0].o)];
    unsigned char *const ship = test_osw[5].o, *const zone = test_osw[4].o;
    const own_snap_zone_rec own = {0x31, 0x30};
    size_t behind = 0;
    unsigned char *const place = own_snap_trailer_append(out, 40, &own, sizeof(own), 1, 77, OWN_SNAP_ABOARD_MAGIC, &behind);
    unsigned char *const told = place ? own_snap_trailer_append(place, behind, both, sizeof(both[0]), 2, 77,
                                                                OWN_SNAP_MAKE_MAGIC, &length)
                                      : NULL;
    memcpy(away, zone, sizeof(away));
    test_osk_sit(ship, away);
    own_snap_zone_class = test_osz_class;
    own_snap_zone_move = test_osz_move;
    assert(told && own_snap_ship_set(told, length) == -1); /* those 40 bytes are no state */
    assert(test_osb_makes == 2 && own_snap_ab.hung == 1 && test_osk_up(ship) == zone);
    own_snap_zone_class = test_osb_class;
    own_snap_zone_move = own_snap_move_into;
    free(told);
    free(place);
    /* no room for them, one cut short, and a state without any */
    assert(own_snap_brings_behind(&t, 77, out, 40, 100) == -1 && own_snap_brings_behind(&t, 77, out, -1, 100) == -1);
    size -= 25u;
    memcpy(out + size - 8u, &(uint64_t){OWN_SNAP_MAKE_MAGIC}, 8);
    assert(!own_snap_brings_from(out, &size));
    size = 40;
    memset(out, 5, 40);
    assert(own_snap_brings_from(out, &size) && size == 40 && !own_snap_brings && !own_snap_brings_made);
    t.nroute = 0;
    assert(own_snap_brings_behind(&t, 77, out, 40, sizeof(out)) == 40);
    static const float at[3] = {5.0f, 6.0f, 7.0f};
    own_snap_brings_makes = test_osb_zone;
    assert(own_snap_zone_now(0x44, 23, at) && test_osb_zones == 1 && !own_snap_make_at_once);
    assert(own_snap_zone_now(0x44, 23, at) && test_osb_zones == 1); /* it is here already */
    assert(!own_snap_zone_now(0x45, 23, at) && test_osb_zones == 2 && !own_snap_make_at_once);
    own_snap_zone_class = own_snap_is_class;
    own_snap_brings_is = own_snap_is_not_alls;
    own_snap_brings_only = CREATED_BIT;
    own_snap_brings_fits = own_snap_is_welcome;
    own_snap_brings_head = own_snap_make_head;
    own_snap_brings_makes = own_snap_make;
    assert(!own_snap_is_not_alls(0x8000000100000033ull, test_osw[3].o)); /* no sector has an owner in a test */
    assert(!own_snap_is_not_alls(0x40, test_osw[3].o));
}
/* An answer of another PC, which has the `n` objects `has` of sector 22, to the numbers `parts`: its bytes in `out`. */
static size_t test_own_snap_answer(const own_snap_ix *has, uint32_t n, const uint64_t *parts,
                                   unsigned char *out) {
    own_snap_ix *own = malloc(n * sizeof(*own));
    assert(own);
    memcpy(own, has, n * sizeof(*own));
    own_snap_answer_make(own, n, parts);
    assert(own_snap_turn_answer(out, 7) == -1 && !own_snap_answer.sums); /* no room */
    own = malloc(n * sizeof(*own));
    assert(own);
    memcpy(own, has, n * sizeof(*own));
    own_snap_answer_make(own, n, parts);
    const int64_t size = own_snap_turn_answer(out, 8 + n * sizeof(*own));
    assert(size >= 8 && !own_snap_answer.sums);
    return (size_t)size;
}
/* The owner has `n` objects `own` of sector 22 in the step of the turn. */
static void test_own_snap_own(const own_snap_ix *own, uint32_t n) {
    own_snap_told_of[0].now = malloc(n * sizeof(*own));
    assert(own_snap_told_of[0].now);
    memcpy(own_snap_told_of[0].now, own, n * sizeof(*own));
    own_snap_told_of[0].nnow = n;
    own_snap_checks_row[0] = 0;
}
/* The check of a turn in its own step. The owner told the four objects `told`. */
static void test_own_snap_check(void) {
    const own_snap_ix told[4] = {{0x30, 1, 0}, {0x31, 7, 0}, {0x35, 1, 0}, {0x36, 4, 0}};
    const own_snap_ix turned[4] = {told[2], told[0], told[3], told[1]};
    uint64_t parts[OWN_SNAP_CHECK_PARTS + 1u], other[OWN_SNAP_CHECK_PARTS];
    unsigned char out[8 + 5 * sizeof(own_snap_ix)];
    assert(own_snap_turn_know(22, (const unsigned char *)told, sizeof(told)) == 0);
    own_snap_turn_parts(22, parts);
    own_snap_check_parts(turned, 4, other);
    assert(!memcmp(parts, other, sizeof(other)) && parts[OWN_SNAP_CHECK_PARTS] == 4); /* in any order */
    /* it has the same: no sum goes, and the turn made the sector one on both */
    size_t size = test_own_snap_answer(told, 4, parts, out);
    assert(size == 8 && own_snap_turn_check(22, out, size) == -1); /* the owner did not look at its own */
    test_own_snap_own(told, 4);
    own_snap_told_of[0].nmade = 1; /* the answer says whether that zone is there */
    assert(own_snap_turn_check(22, out, size) == 0 && !own_snap_told_of[0].now &&
           own_snap_told_of[0].count == 4 && !own_snap_told_of[0].nmade);
    own_snap_turn_checked(22, 2);
    assert(!strcmp(own_snap_checks_row, "sector=16 from=2 objects=4 other=0 there=0 here=0 moved=0"));
    /* 0x31 did not go in there, in two of its sections; it has 0x37, and lacks 0x35 */
    own_snap_ix has[4] = {told[0], {0x31, 8, (uint64_t)5 << 36 | (uint64_t)1 << 8}, told[3], {0x37, 2, 0}};
    size = test_own_snap_answer(has, 4, parts, out);
    assert(size >= 8 + 2 * sizeof(own_snap_ix));
    test_own_snap_own(told, 4);
    const int64_t mends = (int64_t)1 << 32; /* in the upper half: one of them a turn more mends */
    assert(own_snap_turn_check(22, out, size) == 3 * mends + 3 && !own_snap_checked.rest);
    own_snap_turn_checked(22, 2);
    own_snap_turn_checked(22, 3);
    const char *const row =
            "sector=16 from=2 objects=4 other=1 there=1:37 here=1:35 moved=0 only=35:- shield=1:31 route=1:31 | "
            "sector=16 from=3 ";
    assert(!strncmp(own_snap_checks_row, row, strlen(row)));
    /* and that is what the others have from now on: the next turn tells it again */
    assert(own_snap_told_of[0].count == 4 && !memcmp(own_snap_told_of[0].sums, has, sizeof(has)));
    /* the owner's sector did not stand still: 0x36 is another there since it was read, while the others have what was told */
    own_snap_ix own[4];
    memcpy(own, has, sizeof(own));
    own[2].hash = 5;
    own[2].nib = 3;
    own_snap_turn_parts(22, parts);
    size = test_own_snap_answer(has, 4, parts, out);
    test_own_snap_own(own, 4);
    assert(size == 8 && own_snap_turn_check(22, out, size) == mends + 1);
    own_snap_turn_checked(22, 2);
    assert(!strcmp(own_snap_checks_row,
                   "sector=16 from=2 objects=4 other=1 there=0 here=0 moved=1 health=1:36"));
    /* where X4's pathing pass has it go, and how it steers: no turn more mends that; with its flight one does */
    for (uint64_t flight = 0; flight < 2; flight++) {
        own[2].nib = (uint64_t)5 << 12 | (uint64_t)1 << 16 | (uint64_t)9 << 48 | flight << 24;
        own_snap_turn_parts(22, parts);
        size = test_own_snap_answer(has, 4, parts, out);
        test_own_snap_own(own, 4);
        assert(size == 8 && own_snap_turn_check(22, out, size) == (int64_t)flight * mends + 1);
    }
    /* beside that way one that a PC has alone: the next turn mends it, whichever of the two has it */
    own[2].nib = (uint64_t)5 << 12;
    for (uint32_t less = 0; less < 2; less++) {
        own_snap_turn_parts(22, parts);
        size = test_own_snap_answer(has, 4 - less, parts, out);
        test_own_snap_own(own, 3 + less);
        assert(own_snap_turn_check(22, out, size) == mends + 2 &&
               own_snap_checked.there + own_snap_checked.here == 1);
        assert(own_snap_turn_know(22, (const unsigned char *)has, sizeof(has)) == 0);
    }
    /* one is in another zone alone: no section says so, and the row names it */
    own[2].nib = 0;
    own_snap_turn_parts(22, parts);
    size = test_own_snap_answer(has, 4, parts, out);
    test_own_snap_own(own, 4);
    assert(size == 8 && own_snap_turn_check(22, out, size) == mends + 1);
    own_snap_turn_checked(22, 2);
    assert(!strcmp(own_snap_checks_row, "sector=16 from=2 objects=4 other=1 there=0 here=0 moved=1 rest=1:36"));
    /* no answer: cut short, or its sums out of order */
    test_own_snap_own(own, 4);
    assert(own_snap_turn_check(22, out, 7) == -1 && own_snap_turn_check(22, out, 9) == -1);
    assert(own_snap_told_of[0].count == 4);
    /* a look at another sector while one is half read, and one half listed beside it: both go on as if nothing had been.
     * Sector 99 is nowhere */
    assert(own_snap_look_begin(23, 1) == 0 && own_snap_beside.sector == 23);
    assert(own_snap_turn_begin(22, UINT32_MAX) == 1);
    const uint32_t nids = own_snap_turn.ids.nids;
    own_snap_turn.at = 1;
    assert(own_snap_turn_now(99, 5, parts) == -1 && own_snap_turn_answer(out, sizeof(out)) == 1);
    assert(own_snap_turn_check(22, out, 1) == -1 && own_snap_told_of[0].now); /* that is no answer */
    assert(own_snap_turn.sector == 22 && own_snap_turn.ids.nids == nids && own_snap_turn.at == 1);
    own_snap_turn_end();
    assert(own_snap_beside.sector == 23 && own_snap_look_list(UINT32_MAX) == 1 && own_snap_beside.ids.nids);
    own_snap_beside_swap();
    own_snap_turn_end();
    own_snap_beside_swap();
    own_snap_checks_row[0] = 0;
}
/* A sector's turn (own_snap/turn.h), in the walk's world: sector 22 has the zone 0x30 and the ship 0x31, sector 23 the ship
 * 0x41. */
/* Ships that were gone when they should die or cross: those noted before are not named again, and one more than there is
 * room for is counted. */
static void test_own_snap_gone(void) {
    uint64_t before[OWN_SNAP_GONE_NOTES][2] = {{0x31, 0}}, later[OWN_SNAP_GONE_NOTES][2] = {{0x31, 0}};
    char gone[200] = "x";
    own_snap_gone_row(before, later, 0, gone, sizeof(gone));
    assert(!gone[0]);
    later[1][0] = 0x35;
    later[1][1] = (uint64_t)1 << 63 | (uint64_t)1921 << 32 | 3u;
    later[2][0] = 0x36;
    own_snap_gone_row(before, later, 2, gone, sizeof(gone));
    assert(!strcmp(gone, " gone=35/d3@1921,36/c"));
    own_snap_gone_row(before, later, 3, gone, sizeof(gone));
    assert(!strcmp(gone, " gone=35/d3@1921,36/c,+1"));
    own_snap_gone_row(later, later, 1, gone, sizeof(gone));
    assert(!strcmp(gone, " gone=+1"));
}
static int towes_zone(uint64_t key) {
    return key != 0x8000000100000004ull; /* a ship, not a zone */
}
/* What finds no room in a turn is told by the next one: a thing that is gone stays among what the others have, a zone they do
 * not make is not among it. */
static void test_own_snap_owes(void) {
    enum { OVER = 3, GONE = OWN_SNAP_GONE_MAX + OVER };
    static own_snap_ix before[GONE + 1];
    memset(&own_snap_turn, 0, sizeof(own_snap_turn));
    own_snap_told told = {.sums = malloc(sizeof(*told.sums)), .count = 1};
    assert(told.sums);
    for (uint32_t i = 0; i < GONE; i++) {
        before[i] = (own_snap_ix){0x100000 + i, 1, 0};
    }
    before[GONE] = told.sums[0] = (own_snap_ix){0x200000, 2, 0}; /* that one is still there */
    own_snap_turn.ngone = own_snap_turn_gone(before, GONE + 1, told.sums, 1, own_snap_turn.gone, OWN_SNAP_GONE_MAX);
    assert(own_snap_turn.ngone == OWN_SNAP_GONE_MAX && own_snap_owes_gone(&told, before, GONE + 1) == OVER);
    assert(told.count == OVER + 1 && told.sums[0].key == before[OWN_SNAP_GONE_MAX].key &&
           told.sums[OVER].key == 0x200000);
    uint64_t next[OVER + 1];
    const own_snap_ix now = before[GONE];
    assert(own_snap_turn_gone(told.sums, told.count, &now, 1, next, OVER + 1) == OVER && next[0] == before[OWN_SNAP_GONE_MAX].key);
    /* with room for all of it nothing is left */
    own_snap_turn.ngone = OVER;
    assert(!own_snap_owes_gone(&told, before, GONE + 1) && told.count == OVER + 1);
    free(told.sums);
    /* of five things made in this session one the others had, one the turn has them make, and one that is no zone */
    const own_snap_ix had = {0x8000000100000001ull, 1, 0};
    own_snap_ix five[6] = {{0x30, 1, 0}, had};
    for (uint32_t i = 2; i < 6; i++) {
        five[i] = (own_snap_ix){0x8000000100000000ull + i, 1, 0};
    }
    own_snap_told some = {.sums = five, .count = 6, .made = {0x8000000100000003ull}, .nmade = 1};
    own_snap_owes_is = towes_zone;
    assert(!own_snap_owes_zones(&some, &had, 1) && some.count == 6); /* there was room for every zone: nobody looks */
    own_snap_turn.made.over = 2;
    assert(own_snap_owes_zones(&some, &had, 1) == 2 && some.count == 4);
    assert(five[0].key == 0x30 && five[1].key == had.key && five[2].key == some.made[0] && five[3].key << 60 >> 60 == 4);
    own_snap_owes_is = own_snap_zone_by_key;
    memset(&own_snap_turn, 0, sizeof(own_snap_turn));
}
static void test_own_snap_turn(void) {
    /* THE RULE: what the others are to take away this PC has NOWHERE. The ship 0x41 was told as one of sector 22 and has
     * gone to 23: it stays. 0x33 is gone for good. 0x31 is still there. */
    const own_snap_ix told[4] = {{0x30, 1, 0}, {0x31, 2, 0}, {0x33, 3, 0}, {0x41, 4, 0}};
    const own_snap_ix now[2] = {{0x30, 1, 0}, {0x31, 9, 0}};
    uint64_t gone[2] = {0};
    assert(own_snap_turn_gone(told, 4, now, 2, gone, 2) == 1 && gone[0] == 0x33);
    assert(own_snap_turn_gone(told, 4, now, 2, gone, 0) == 0);
    test_own_snap_owes();
    /* it begins with a sector that is here */
    assert(own_snap_turn_begin(23, UINT32_MAX) == 1 && own_snap_turn.sector == 23 &&
           own_snap_turn.ids.nids == 3);
    uint64_t inside[8] = {0};
    assert(own_snap_turn_under(22, inside, 8) == 4 && own_snap_turn_under(99, inside, 8) == -1);
    assert(own_snap_turn_begin(99, UINT32_MAX) == -1 && !own_snap_turn.sector &&
           own_snap_turn_read(1, 9, 1, 0) == -1);
    assert(own_snap_turn_begin(99, 1) == -1 && own_snap_turn_list(1) == -1 && own_snap_turn_ready(1) == -1);
    /* or with one object of it, the others one at a time: the same list. One that goes meanwhile is in none, nor what is
     * under it */
    for (int goes = 0; goes < 2; goes++) {
        const uint64_t ship = 0x601, none = 0;
        uint64_t runtimes[3] = {0};
        assert(own_snap_turn_begin(22, 1) == 0 && own_snap_turn_list(1) == 0 && own_snap_turn.ids.nids == 2);
        memcpy(test_osw[5].o + 8, goes ? &none : &ship, 8);
        int64_t whole = 0;
        for (int passes = 0; !whole; passes++) {
            whole = own_snap_turn_list(1);
            assert(passes < 4);
        }
        memcpy(test_osw[5].o + 8, &ship, 8);
        for (uint32_t i = 0; i < own_snap_turn.ids.nids && i < 3; i++) {
            runtimes[i] = own_snap_turn.ids.ids[i].runtime;
        }
        assert(whole == 1 && own_snap_turn.ids.nids == (goes ? 2 : 3) && !own_snap_turn.walk.later &&
               !own_snap_turn.spare);
        assert(runtimes[0] == 0x500 && runtimes[1] == 0x600 && runtimes[2] == (goes ? 0 : 0x601));
    }
    /* another PC's sums before the first turn: what it has from now on, in whatever order this PC had it. Out of order they
     * are none */
    memset(own_snap_told_of, 0, sizeof(own_snap_told_of));
    assert(own_snap_turn_know(22, (const unsigned char *)told, sizeof(told)) == 0);
    assert(own_snap_told_of[0].sector == 22 && own_snap_told_of[0].count == 4);
    const own_snap_ix other[3] = {{0x30, 1, 0}, {0x31, 7, 0}, {0x35, 1, 0}}, wrong[2] = {{5, 1, 0}, {5, 1, 0}};
    assert(own_snap_turn_know(22, (const unsigned char *)wrong, sizeof(wrong)) == -1);
    assert(own_snap_turn_know(22, (const unsigned char *)other, sizeof(other) - 1) == -1);
    assert(own_snap_told_of[0].count == 4);
    test_own_snap_check();
    assert(own_snap_turn_know(22, (const unsigned char *)other, sizeof(other)) == 0);
    /* a zone X4 made since the last turn was read is the owner's alone; one of the save, one the others have and one that turn
     * told to be made are not. With no sums of the others nobody knows */
    const uint64_t new_zone = 0x8004698f00000001ull;
    own_snap_ix theirs[2] = {{0x30, 1, 0}, {new_zone, 1, 0}};
    const own_snap_told last = {.sums = theirs, .count = 2, .made = {new_zone + 1u}, .nmade = 1};
    assert(!own_snap_is_untold(&last, 0) && !own_snap_is_untold(&last, 0x99) && !own_snap_is_untold(&last, new_zone));
    assert(!own_snap_is_untold(&last, new_zone + 1u) && own_snap_is_untold(&last, new_zone + 2u));
    assert(own_snap_turn_alone(22, inside, 8) == 0 && own_snap_turn_alone(99, inside, 8) == -1);
    /* what is told for the first time: made in this session, not known, and no zone the turn has every PC make */
    uint64_t first[5] = {0x30, 0x99, new_zone, new_zone + 1u, new_zone + 2u};
    const own_snap_diff firsts = {.w = first, .nw = 5};
    memset(&own_snap_turn, 0, sizeof(own_snap_turn));
    own_snap_turn_fresh(&firsts, theirs, 2);
    assert(own_snap_turn.nfresh == 2 && own_snap_turn.fresh[0] == new_zone + 1u);
    assert(own_snap_fresh_left(&last) == 1 && own_snap_turn.fresh[0] == new_zone + 2u);
    own_snap_turn_end();
    /* a whole battle at once: all of it */
    static uint64_t battle[3284];
    for (uint32_t i = 0; i < 3284; i++) {
        battle[i] = new_zone + 2u + i;
    }
    const own_snap_diff fights = {.w = battle, .nw = 3284};
    own_snap_turn_fresh(&fights, theirs, 2);
    assert(own_snap_turn.nfresh == 3284 && !own_snap_turn.fresh_over && own_snap_fresh_left(&last) == 3284);
    assert(!memcmp(own_snap_turn.fresh, battle, sizeof(battle)));
    own_snap_turn_end();
    assert(!own_snap_turn.fresh && !own_snap_turn.nfresh);
    /* what is told next may name what a turn told, not what is new since, and nothing of a sector nobody read */
    assert(own_snap_turn_know(22, (const unsigned char *)theirs, sizeof(theirs)) == 0);
    assert(own_snap_turn_has(22, new_zone) && !own_snap_turn_has(22, new_zone + 2u));
    assert(!own_snap_turn_has(99, new_zone));
    assert(own_snap_turn_know(22, (const unsigned char *)other, sizeof(other)) == 0);
    assert(!own_snap_turn_has(22, new_zone));
    own_snap_told_at(99)->sector = 0;
    /* a brief turn tells of what changed only the objects the others do not have */
    uint64_t changed[4] = {47, 48, 49, 54};
    own_snap_diff some = {.w = changed, .nw = 4};
    own_snap_turn_new(&some, other, 3);
    assert(some.nw == 2 && changed[0] == 0x2f && changed[1] == 0x36);
    own_snap_turn_new(&some, other, 0);
    assert(some.nw == 2);
    /* and of the others the ship that lies in a dock */
    const uint64_t dock = 0x1070;
    uint64_t was = 0;
    memcpy(&was, test_osw[4].o, 8);
    memcpy(test_osw[4].o, &dock, 8);
    own_snap_zone_class = test_osz_class;
    uint64_t again[4] = {47, 48, 49, 54};
    some = (own_snap_diff){.w = again, .nw = 4};
    own_snap_turn_new(&some, other, 3);
    assert(some.nw == 3 && again[0] == 0x2f && again[1] == 0x31 && again[2] == 0x36);
    own_snap_zone_class = own_snap_is_class;
    memcpy(test_osw[4].o, &was, 8);
    /* a sector whose objects are all read: 0x35 is gone, and what was read is what the others have from now on; but behind a
     * brief turn they have what they had */
    unsigned char out[256];
    int64_t size = 0;
    for (int brief = 1; brief >= 0; brief--) {
        assert(own_snap_told_of[0].count == 3 && own_snap_turn_begin(22, UINT32_MAX) == 1);
        own_snap_turn.at = own_snap_turn.ids.nids;
        own_snap_turn.sums = malloc(sizeof(now));
        assert(own_snap_turn.sums && !own_snap_turn.is_brief);
        own_snap_turn.is_brief = brief;
        own_snap_turn.sums[0] = now[1];
        own_snap_turn.sums[1] = now[0];
        own_snap_turn.count = 2;
        size = own_snap_turn_piece(out, sizeof(out));
        assert(size == 4 + 4 + 8 + 4 + 4 + 4 && !own_snap_turn.sector);
    }
    assert(own_snap_told_of[0].count == 2 && own_snap_told_of[0].sums[0].key == 0x30 &&
           own_snap_told_of[0].sums[1].hash == 9);
    /* the others take that piece in: what is gone is not here either; a piece cut short changes nothing */
    assert(own_snap_turn_set(22, out, (size_t)size, 1, 0, 0) == 0 && own_snap_turn_in.gone == 1 &&
           own_snap_rm.absent == 1 && !own_snap_turn_in.removed);
    /* 0x31 is gone there and still here, and no ship: it stays, and the row names it */
    const uint64_t stays = 0x31;
    memcpy(out + 8, &stays, 8);
    assert(own_snap_turn_set(22, out, (size_t)size, 1, 0, 0) == 0 && own_snap_turn_in.refused == 1);
    own_snap_turn_note(22, 2, (uint64_t)size, 0, 0);
    assert(strstr(own_snap_turn_row, " refused=1 ") && strstr(own_snap_turn_row, " absent=0 ending=0 brings=0/0 aims=") &&
           strstr(own_snap_turn_row, " wheels=0 took=") &&
           strstr(own_snap_turn_row, " stays=31:") && !own_snap_turn_in.stays[0]);
    /* it went here too, only its key is still known: nothing stays */
    const uint64_t ended = 0;
    uint64_t ship31 = 0;
    memcpy(&ship31, test_osw[5].o + 8, 8);
    memcpy(test_osw[5].o + 8, &ended, 8);
    assert(own_snap_turn_set(22, out, (size_t)size, 1, 0, 0) == 0 && own_snap_rm.absent == 1 &&
           !own_snap_turn_in.refused);
    memcpy(test_osw[5].o + 8, &ship31, 8);
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
    own_snap_turn_row[0] = 0;
    memset(&own_snap_rm, 0, sizeof(own_snap_rm));
    own_snap_refused[0] = 0;
    for (size_t cut = 0; cut < (size_t)size; cut++) {
        assert(own_snap_turn_set(22, out, cut, 1, 0, 0) == -1);
    }
    assert(own_snap_turn_set(99, out, (size_t)size, 1, 0, 0) == -1 && !own_snap_rm.gone);
    /* the line of what is lost names the first one's sector and what was wrong with it */
    char words[320];
    own_snap_lost_why("leave_lost", words, sizeof(words));
    assert(strstr(words, "leave_lost rec=") == words && strstr(words, " cl=0 ld=0 sector=16 refused=piece:length"));
    own_snap_refused[0] = 0;
    assert(own_snap_turn_set(99, out, (size_t)size, 1, 0, 0) == -1 &&
           !strcmp(own_snap_refused, "piece:no_sector"));
    own_snap_refused[0] = 0;
    own_snap_lost_why("leave_lost", words, sizeof(words));
    assert(!strstr(words, "refused"));
    unsigned char no_package[4 + 8 + 16] = {8}; /* a package of 8 bytes that is none, nothing gone, no zones */
    assert(own_snap_turn_set(22, no_package, sizeof(no_package), 1, 0, 0) == -1 &&
           strstr(own_snap_refused, "parse:") == own_snap_refused && own_snap_refused_of == 22);
    own_snap_refused[0] = 0;
    /* and the zones it names: the ship 0x31 goes into the zone it was told in */
    unsigned char *zone = test_osw[4].o, *up = test_osw[2].o, at_home[5 * 4 + sizeof(own_snap_zone_rec)] = {0};
    const uint32_t one = 1;
    const own_snap_zone_rec home = {0x31, 0x30};
    memcpy(at_home + 12, &one, 4);
    memcpy(at_home + 16, &home, sizeof(home));
    own_snap_zone_class = test_osz_class;
    assert(own_snap_turn_set(22, at_home, sizeof(at_home), 1, 0, 0) == 0 && own_snap_zn.in == 1);
    memcpy(test_osw[5].o + OWN_SNAP_PARENT_OFFSET, &up, 8); /* inside something else here: told, and counted as apart */
    assert(own_snap_turn_set(22, at_home, sizeof(at_home), 1, 0, 0) == 1 && own_snap_turn_in.astray == 1);
    memcpy(test_osw[5].o + OWN_SNAP_PARENT_OFFSET, &zone, 8);
    own_snap_zone_class = own_snap_is_class;
    /* what is no longer in the sector goes out of a state; what is nowhere stays, to be counted */
    join_health_rec health[3];
    join_tables t;
    memset(health, 0, sizeof(health));
    memset(&t, 0, sizeof(t));
    health[0].portable = 0x31;
    health[1].portable = 0x32;
    health[2].portable = 0x41;
    t.health = health;
    t.nhealth = 3;
    own_snap_only_in(&t, test_osw[2].o);
    assert(t.nhealth == 2 && health[0].portable == 0x31 && health[1].portable == 0x32);
    /* and of a ship that was told by itself since (quick.h) all goes but the solver, which that did not tell */
    static join_solver_rec solver;
    uint64_t told_since = 0x31;
    const own_snap_newer_list since = {&told_since, 1, 1};
    const uint32_t left_out = own_snap_turn_in.left_out;
    solver.portable = 0x31;
    t.solver = &solver;
    t.nsolver = 1;
    own_snap_newer_now = &since;
    own_snap_only_in(&t, test_osw[2].o);
    own_snap_newer_now = NULL;
    assert(t.nhealth == 1 && health[0].portable == 0x32 && t.nsolver == 1);
    assert(own_snap_turn_in.left_out == left_out + 2); /* the health and the solver stand apart: told twice */
    health[0].portable = 0x31;
    health[1].portable = 0x32;
    t.nhealth = 2;
    t.solver = NULL;
    t.nsolver = 0;
    /* which of them is nowhere: the turn's row names the first one */
    join_tables asked;
    memset(&asked, 0, sizeof(asked));
    own_snap_named = &t;
    assert(own_snap_named_ids(&asked) && asked.nids == 1 && own_snap_named_missing == 1 && own_snap_named_lack == 0x32);
    assert(own_snap_named_nlacks == 1 && own_snap_named_lacks[0] == 0x32);
    free(asked.ids);
    own_snap_turn_row[0] = 0;
    own_snap_turn_in.lack = own_snap_named_lack;
    own_snap_turn_note(22, 2, 0, 0, 0);
    assert(strstr(own_snap_turn_row, " lack=32") && !own_snap_turn_in.lack);
    own_snap_turn_row[0] = 0;
    t.nhealth = 1;
    assert(own_snap_named_ids(&asked) && !own_snap_named_missing && !own_snap_named_lack && !own_snap_named_nlacks);
    free(asked.ids);
    own_snap_named = NULL;
    own_snap_turn_note(22, 2, 0, 0, 0);
    assert(!strstr(own_snap_turn_row, "lack"));
    own_snap_turn_row[0] = 0;
    own_snap_turns_by();
    assert(!own_snap_told_of[0].sector && !own_snap_told_of[0].sums);
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
}
/* What the engines do (own_snap/drives_of.h), in the walk's world: the ship 0x31 waits for its travel to start and for its next
 * refresh, and 0x41 of the other sector is made an engine. */
static const unsigned char *test_osd_ship; /* a ship beside it */
static int test_osd_class(const unsigned char *object, unsigned klass) {
    return klass == OWN_SNAP_SHIP_CLASS && (object == test_osw[5].o || object == test_osd_ship);
}
/* The list of a sector that flies through its last turn: its ships go before all else, both in the order they had. */
static void test_own_snap_ships_first(void) {
    const uint64_t zone = 0x500, first = 0x601;
    assert(own_snap_turn_begin(22, UINT32_MAX) == 1 && own_snap_turn.ids.nids == 3 && !own_snap_turn.ships);
    join_id_rec *ids = own_snap_turn.ids.ids, was[3];
    memcpy(was, ids, sizeof(was));
    assert(was[0].runtime == zone && was[2].runtime == first);
    /* no ship among them: nothing moves */
    own_snap_drive_class = own_snap_is_class;
    const uint32_t none = own_snap_ships_first(&own_snap_turn.ids);
    assert(none == 0 && !memcmp(was, ids, sizeof(was)));
    own_snap_drive_class = test_osd_class;
    assert(own_snap_ships_first(&own_snap_turn.ids) == 1);
    assert(!memcmp(ids, was + 2, sizeof(*was)) && !memcmp(ids + 1, was, 2 * sizeof(*was)));
    /* that one is read whatever was asked for, the others as many as were */
    own_snap_turn.ships = 2;
    own_snap_turn.at = 3;
    assert(own_snap_turn_portion(1) == 0);
    own_snap_turn.at = 0;
    assert(own_snap_turn_portion(1) == 2 && own_snap_turn_portion(3) == 2);
    own_snap_turn.at = 1;
    assert(own_snap_turn_portion(1) == 1 && own_snap_turn_portion(0) == 1);
    own_snap_turn.at = 2;
    assert(own_snap_turn_portion(1) == 1 && own_snap_turn_portion(9) == 1 && own_snap_turn_portion(0) == 0);
    own_snap_drive_class = own_snap_is_class;
    own_snap_turn_end();
}
static uint32_t test_osd_type(uint32_t vtable) {
    return vtable == OWN_SNAP_TRAVEL_STARTED ? 0x1fau
           : vtable == OWN_SNAP_REFRESH      ? 0x20fu
           : vtable == OWN_SNAP_BOOST_ENDS   ? 0x1c3u
                                             : 0u;
}
static double test_osd_now(void) {
    return 100.0;
}
/* of a travel's start, a refresh, a boost's end */
static unsigned test_osd_removed[3], test_osd_posts[3];
static double test_osd_due[3];
static const uint32_t test_osd_events[3] = {OWN_SNAP_TRAVEL_STARTED, OWN_SNAP_REFRESH, OWN_SNAP_BOOST_ENDS};
static unsigned char *test_osd_player; /* who flies the ship, and what is posted on them */
static double test_osd_player_due;
static unsigned test_osd_player_posts, test_osd_player_removed;
static unsigned char *test_osd_flier(unsigned char *ship) {
    return ship == test_osw[5].o ? test_osd_player : NULL;
}
static void test_osd_remove(void *source, int type, double before) {
    unsigned i = 0;
    if (test_osd_player && source == test_osd_player) {
        assert((uint32_t)type == test_osd_type(OWN_SNAP_TRAVEL_STARTED) && before < 0.0);
        test_osd_player_removed++;
        return;
    }
    while (i < 3 && (int)test_osd_type(test_osd_events[i]) != type) {
        i++;
    }
    assert(i < 3 && source == test_osw[i == 2 ? 8 : 5].o && before < 0.0);
    test_osd_removed[i]++;
}
static void test_osd_post(void *source, void *event, double time, char immediate) {
    uintptr_t is = 0;
    unsigned i = 0;
    memcpy(&is, event, 8);
    if (test_osd_player && source == test_osd_player) {
        assert(is == (uintptr_t)X4P(OWN_SNAP_TRAVEL_STARTED) && !immediate);
        test_osd_player_due = time;
        test_osd_player_posts++;
        free(event);
        return;
    }
    while (i < 3 && (uintptr_t)X4P(test_osd_events[i]) != is) {
        i++;
    }
    assert(i < 3 && source == test_osw[i == 2 ? 8 : 5].o && !immediate);
    test_osd_due[i] = time;
    test_osd_posts[i]++;
    free(event);
}
static void *test_osd_alloc(size_t size) {
    return malloc(size);
}
/* A cube of scrap (join_world/health.h, join_mover): what lets it drift is inside of another mover, which only makes it small. */
static void test_own_snap_cubes(void) {
    unsigned char *const thing = test_osw[8].o;
    const uintptr_t is_thing = 0x1088, slows = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE),
                    small = (uintptr_t)X4P(0x2c3e8f8u); /* U::ScaleController's table */
    static unsigned char owners[0xb0], mine[0xb0], around[0x100], as_was[0x100];
    unsigned char *const theirs = owners, *const here = mine, *const shell = around, *const nothing = NULL;
    unsigned char *const inside = around + X4_OFF_NESTABLE_MOVEMENT_CONTROLLER_INSIDE;
    unsigned char was[8], place[8];
    const int zones_on = own_snap_zones_on, want = join_movers_want;
    const unsigned classes = world_class_count;
    const uint64_t taken = own_snap_drifts_taken;
    uint32_t kind = 0, ship = 0;
    for (unsigned i = 8; i < sizeof(owners); i++) {
        owners[i] = (unsigned char)(3u * i + 1u);
        mine[i] = (unsigned char)(5u * i + 2u);
    }
    memcpy(owners, &slows, 8);
    memcpy(mine, &slows, 8);
    memset(around, 0x77, sizeof(around));
    memcpy(around, &small, 8);
    /* what each of the two answers by when it is asked where the thing is */
    void **const answers[2] = {(void **)(slows + 0x30), (void **)(small + 0x30)};
    void *const answered[2] = {*answers[0], *answers[1]};
    *answers[0] = X4P(JOIN_POSE_GETTER_LINEARD);
    *answers[1] = X4P(X4_RVA_NESTABLE_MOVEMENT_CONTROLLER_POSE_AT_TIME);
    memcpy(was, thing, 8);
    memcpy(place, thing + JOIN_CONTROLLER, 8);
    memcpy(thing, &is_thing, 8);
    memcpy(thing + JOIN_CONTROLLER, &shell, 8);
    world_classes[world_class_count++] = (world_class_cache){is_thing, OWN_SNAP_CLASS_MOVES};
    own_snap_drive_class = test_osd_class;
    own_snap_zones_on = 1;
    join_id_rec id = {0x701, 0x41, WORLD_KEY_SAVED, 0};
    join_pose_rec pose;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&pose, 0, sizeof(pose));
    t.ids = &id;
    t.nids = 1;
    const uint64_t told = 0x41;
    own_snap_drive_rec out;
    memcpy(inside, &theirs, 8);
    /* THE FAULT: the outer one is none of those a turn knows, and its owner told nothing */
    join_movers_want = 0;
    assert(!own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) && !own_snap_drift(thing, &kind, &ship));
    /* the one inside is told, with the place where it began */
    join_movers_want = 1;
    assert(join_mover(shell) == theirs && join_mover(theirs) == theirs && !join_mover(nothing));
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1 && out.key == 0x41);
    assert(own_snap_drift(thing, &kind, &ship) == theirs && kind == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE && !ship);
    pose.portable = 0x41;
    assert(join_pose_form(join_mover(shell), &pose.kind) == 3 && pose.kind == kind);
    pose.form = 3;
    assert(join_pose_lanes(join_mover(shell), 3, pose.xyz));
    t.pose = &pose;
    t.npose = 1;
    /* and goes into the one inside here; what makes it small stays as it is */
    memcpy(inside, &here, 8);
    memcpy(as_was, around, sizeof(around));
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    for (unsigned line = 0; line < 4; line++) {
        const size_t at = OWN_SNAP_DRIFT_FROM + (size_t)16 * line;
        assert(!memcmp(mine + at, owners + at, 12));
    }
    assert(!memcmp(mine + OWN_SNAP_DRIFT_BEGUN, owners + OWN_SNAP_DRIFT_BEGUN, 8) &&
           !memcmp(mine + OWN_SNAP_DRIFT_SPEED, owners + OWN_SNAP_DRIFT_SPEED, 12) &&
           !memcmp(mine + OWN_SNAP_DRIFT_LASTS, owners + OWN_SNAP_DRIFT_LASTS, 9) &&
           own_snap_drifts_taken == taken + 1 && !memcmp(around, as_was, sizeof(around)));
    /* with nothing inside it is what it is, and so is one with itself inside */
    memcpy(inside, &nothing, 8);
    assert(join_mover(shell) == shell && !own_snap_drift(thing, &kind, &ship));
    memcpy(inside, &shell, 8);
    assert(join_mover(shell) == shell);
    *answers[0] = answered[0];
    *answers[1] = answered[1];
    memcpy(thing, was, 8);
    memcpy(thing + JOIN_CONTROLLER, place, 8);
    world_class_count = classes;
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_drive_class = own_snap_is_class;
    own_snap_zones_on = zones_on;
    join_movers_want = want;
    own_snap_drifts_taken = taken;
}
/* What drifts (own_snap/drifts_of.h): the object 0x41 of the walk's world is a crate that was dropped. */
static void test_own_snap_drifts(void) {
    unsigned char *const thing = test_osw[8].o;
    const uintptr_t is_thing = 0x1088, slows = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE),
                    goes_on = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE);
    static unsigned char owners[0xb0], mine[0xb0], as_was[0xb0], end[0xb0];
    unsigned char *const theirs = owners, *const here = mine;
    unsigned char was[8], place[8];
    const int zones_on = own_snap_zones_on;
    const unsigned classes = world_class_count;
    const uint64_t taken = own_snap_drifts_taken;
    for (unsigned i = 8; i < sizeof(owners); i++) {
        owners[i] = (unsigned char)(3u * i + 1u);
        mine[i] = (unsigned char)(5u * i + 2u);
    }
    memcpy(owners, &slows, 8);
    memcpy(mine, &slows, 8);
    memcpy(as_was, mine, sizeof(mine));
    memcpy(was, thing, 8);
    memcpy(place, thing + JOIN_CONTROLLER, 8);
    memcpy(thing, &is_thing, 8);
    world_classes[world_class_count++] = (world_class_cache){is_thing, OWN_SNAP_CLASS_MOVES};
    own_snap_drive_class = test_osd_class;
    own_snap_zones_on = 1;
    /* its owner tells the whole formula, and the pose where it began */
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    join_id_rec id = {0x701, 0x41, WORLD_KEY_SAVED, 0};
    join_pose_rec pose;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&pose, 0, sizeof(pose));
    t.ids = &id;
    t.nids = 1;
    const uint64_t told = 0x41;
    own_snap_drive_rec out;
    own_snap_ix sum = {0x41, 6, 0}, other = {0x41, 6, 0};
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1 && out.key == 0x41);
    own_snap_drives_sum(&t, &sum, 1);
    pose.portable = 0x41;
    pose.kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    pose.form = 3;
    for (unsigned line = 0; line < 4; line++) {
        memcpy(&pose.xyz[(size_t)3 * line], owners + OWN_SNAP_DRIFT_FROM + (size_t)16 * line, 12);
    }
    t.pose = &pose;
    t.npose = 1;
    /* THE FAULT: here it began elsewhere, at another moment, at another speed, and all of that stayed */
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    own_snap_drives_sum(&t, &other, 1);
    assert(other.hash != sum.hash);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    other.hash = 6;
    own_snap_drives_sum(&t, &other, 1);
    assert(other.hash == sum.hash && own_snap_drifts_taken == taken + 1 && !own_snap_dr.absent && !own_snap_dr.lost);
    memcpy(end, as_was, sizeof(end));
    for (unsigned at = OWN_SNAP_DRIFT_FROM; at < OWN_SNAP_DRIFT_BEGUN; at += 16) {
        memcpy(end + at, owners + at, 12);
    }
    memcpy(end + OWN_SNAP_DRIFT_BEGUN, owners + OWN_SNAP_DRIFT_BEGUN, 8);
    memcpy(end + OWN_SNAP_DRIFT_SPEED, owners + OWN_SNAP_DRIFT_SPEED, 12);
    memcpy(end + OWN_SNAP_DRIFT_TURN, owners + OWN_SNAP_DRIFT_TURN, 12);
    memcpy(end + OWN_SNAP_DRIFT_LASTS, owners + OWN_SNAP_DRIFT_LASTS, 9);
    assert(!memcmp(mine, end, sizeof(end)));
    /* told once more: nothing changes, and nothing is counted */
    own_snap_drives_put(&out, 1, NULL);
    assert(own_snap_drifts_taken == taken + 1 && !memcmp(mine, end, sizeof(end)));
    /* the same in one record, for a look at a sector that flies (adrift_of.h): its place goes with it */
    own_snap_adrift_rec whole, mines;
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_adrift_read(0x701, &whole) == 1 && whole.drift.key == 0x41 && whole.in == 0x40);
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    memcpy(mine, as_was, sizeof(mine));
    assert(own_snap_adrift_read(0x701, &mines) == 1 && memcmp(&mines, &whole, sizeof(whole)) != 0);
    assert(own_snap_adrift_set(&whole) == 1 && !memcmp(mine, end, sizeof(end)));
    assert(own_snap_adrift_read(0x701, &mines) == 1 && !memcmp(&mines, &whole, sizeof(whole)));
    assert(own_snap_adrift_set(&whole) == 0);
    /* it hangs in something else there, or something else moves it, or it is not here: nothing is written */
    memcpy(mine, as_was, sizeof(mine));
    mines.in = 0x30;
    assert(own_snap_adrift_set(&mines) == -1);
    mines = whole;
    mines.drift.kind = X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE;
    assert(own_snap_adrift_set(&mines) == -1);
    mines.drift.key = 0x32;
    assert(own_snap_adrift_set(&mines) == -1 && !memcmp(mine, as_was, sizeof(mine)));
    assert(!own_snap_adrift_read(0x777, &mines) && !mines.drift.key);
    own_snap_drifts_taken = taken + 1;
    /* something else moves it here: nothing is written */
    memcpy(mine, as_was, sizeof(mine));
    memcpy(mine, &goes_on, 8);
    memcpy(as_was, &goes_on, 8);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(!memcmp(mine, as_was, sizeof(mine)) && own_snap_drifts_taken == taken + 1);
    /* one that never slows down: what lies there in it is not told */
    own_snap_drift_rec drift;
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1);
    memcpy(&drift, &out, sizeof(drift));
    assert(drift.kind == X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE && drift.lasts == 0.0 && !drift.turns);
    /* THE FAULT of s76-fly: the same for the wreck of a ship, whose place and way were each PC's own. A mark says what it is */
    const uint32_t wreck = OWN_SNAP_DRIFT_WRECK, lives = 0;
    unsigned char state[4];
    memcpy(state, thing + OWN_SNAP_DRIFT_STATE, 4);
    memcpy(as_was, &slows, 8);
    memcpy(mine, as_was, sizeof(mine));
    test_osd_ship = thing;
    memcpy(thing + OWN_SNAP_DRIFT_STATE, &wreck, 4);
    assert(own_snap_is_wreck(thing) && !own_snap_is_wreck(NULL)); /* (its shields are in no sum) */
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1 && (out.on & OWN_SNAP_DRIFT_SHIP));
    sum.hash = other.hash = 6;
    own_snap_drives_sum(&t, &sum, 1);
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    own_snap_drives_sum(&t, &other, 1);
    assert(other.hash == sum.hash && !memcmp(mine, end, sizeof(end)) && own_snap_drifts_taken == taken + 2 &&
           !own_snap_dr.absent);
    /* THE FAULT of rocks41-orered: a look at what drifts left a wreck out, and one that lay elsewhere was seen by nobody */
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_adrift_read(0x701, &whole) == 1 && (whole.drift.turns & OWN_SNAP_DRIFT_SHIP));
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    memcpy(mine, as_was, sizeof(mine));
    assert(own_snap_adrift_read(0x701, &mines) == 1 && memcmp(&mines, &whole, sizeof(whole)) != 0);
    assert(own_snap_adrift_set(&whole) == 1 && !memcmp(mine, end, sizeof(end)) && own_snap_adrift_set(&whole) == 0);
    own_snap_drifts_taken = taken + 2;
    /* a crate's record is none for a wreck, */
    own_snap_drive_rec crate = out;
    crate.on &= ~OWN_SNAP_DRIFT_SHIP;
    memcpy(mine, as_was, sizeof(mine));
    own_snap_drives_put(&crate, 1, NULL);
    assert(!memcmp(mine, as_was, sizeof(mine)));
    /* and a ship that lives here still takes nothing of a wreck's: it has a ship's record of its own */
    memcpy(thing + OWN_SNAP_DRIFT_STATE, &lives, 4);
    assert(!own_snap_is_wreck(thing));
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(!memcmp(mine, as_was, sizeof(mine)) && own_snap_dr.absent == 1 && own_snap_drifts_taken == taken + 2);
    assert(!own_snap_adrift_read(0x701, &mines) && own_snap_adrift_set(&whole) == -1 && !memcmp(mine, as_was, sizeof(mine)));
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_SHIPS, &out) == 1 && !(out.on & OWN_SNAP_DRIFT_SHIP));
    memcpy(thing + OWN_SNAP_DRIFT_STATE, state, 4);
    test_osd_ship = NULL;
    /* what has no controller has nothing to tell, whatever stands there */
    world_classes[world_class_count - 1].flags = 0;
    assert(!own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out));
    world_class_count = classes;
    memcpy(thing, was, 8);
    memcpy(thing + JOIN_CONTROLLER, place, 8);
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_drifts_taken = taken;
    own_snap_zones_on = zones_on;
    own_snap_drive_class = own_snap_is_class;
}
static double test_osd_missile_now(void) {
    return 100.0;
}
/* X4's two questions of a load that flies: it goes on at its speed. */
static uintptr_t test_osd_rope_pose(void *self, float *out, double time, uint8_t set) {
    float speed[3];
    double clock;
    assert(set == 1 && tow_active(ttow_tug));
    memcpy(out, (unsigned char *)self + TOW_POSE, TOW_POSE_BYTES);
    memcpy(speed, (unsigned char *)self + TOW_SPEED, sizeof(speed));
    memcpy(&clock, (unsigned char *)self + TOW_CLOCK, 8);
    for (unsigned k = 0; k < 3; k++) {
        out[k] += speed[k] * (float)(time - clock);
    }
    return 1;
}
static uintptr_t test_osd_rope_speed(void *self, float *out, double time, uint8_t set, uint64_t more) {
    assert(set == 1 && time == 100.0 && !more);
    memcpy(out, (unsigned char *)self + TOW_SPEED, TOW_SPEED_BYTES);
    return 1;
}
/* The load at `controller` lies `behind` its tug since `clock`, and has a turn and a speed of its own. */
static void test_osd_rope_make(unsigned char *controller, float behind, float turn, double clock) {
    const uintptr_t is = (uintptr_t)X4P(OWN_SNAP_TOW_CONTROLLER);
    const float pose[16] = {0, 0, -behind, 0, 1, turn, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0},
                speed[8] = {2.0f * turn, 0, 4.0f, 0, 0, turn, 0, 0};
    ttow_make(controller);
    memcpy(controller, &is, 8);
    memcpy(controller + TOW_POSE, pose, sizeof(pose));
    memcpy(controller + TOW_SPEED, speed, sizeof(speed));
    memcpy(controller + TOW_CLOCK, &clock, 8);
}
/* A load on a tug's rope (own_snap/adrift_of.h): the object 0x41 of the walk's world, a wreck first. */
static void test_own_snap_loads(void) {
    unsigned char *const thing = test_osw[8].o;
    const uintptr_t is_thing = 0x1088;
    static _Alignas(16) unsigned char owners[TOW_BYTES], mine[TOW_BYTES], as_was[TOW_BYTES], end[TOW_BYTES];
    unsigned char *const theirs = owners, *const here = mine;
    unsigned char was[8], moved_by[8], state[4];
    const unsigned classes = world_class_count;
    const uint64_t taken = own_snap_drifts_taken;
    const uint32_t wreck = OWN_SNAP_DRIFT_WRECK, lives = 0;
    const double lasts = 3.0;
    const float gone = -684.0f;
    double (*const now)(void) = own_snap_drive_now;
    own_snap_adrift_rec told, other;
    memcpy(was, thing, 8);
    memcpy(moved_by, thing + JOIN_CONTROLLER, 8);
    memcpy(state, thing + OWN_SNAP_DRIFT_STATE, 4);
    memcpy(thing, &is_thing, 8);
    memcpy(thing + OWN_SNAP_DRIFT_STATE, &wreck, 4);
    world_classes[world_class_count++] = (world_class_cache){is_thing, OWN_SNAP_CLASS_MOVES};
    own_snap_drive_class = test_osd_class;
    own_snap_drive_now = test_osd_missile_now;
    test_osd_ship = thing;
    ttow_world();
    ttow_attention(7);
    tow_x4.tug = ttow_get_tug;
    tow_x4.pose = test_osd_rope_pose;
    tow_x4.speed = test_osd_rope_speed;
    tow_on = 1;
    /* THE FAULT of s4-0557b-13-walk and -19-mods: it had flown for long at its owner, 686 m behind the tug, and began anew right
     * behind it here, turned otherwise: a look saw neither. Told in the step of 99.5 s, */
    test_osd_rope_make(owners, 686.0f, 0.25f, 99.5);
    memcpy(owners + OWN_SNAP_DRIFT_LASTS, &lasts, 8);
    owners[OWN_SNAP_DRIFT_TURNS] = 1;
    tow_note(99.5);
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_adrift_read(0x701, &told) == 1 && told.drift.key == 0x41 && told.in == 0x40);
    assert(told.drift.kind == OWN_SNAP_TOW_CONTROLLER &&
           told.drift.turns == (OWN_SNAP_DRIFT_ROPE | OWN_SNAP_DRIFT_SHIP | 1u));
    /* and put in the one of 100 s, on both PCs: X4 flies it on for so long, the rope and the tug stay as they are */
    tow_note(100.0);
    test_osd_rope_make(mine, 141.0f, 0.0f, 100.0);
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    assert(own_snap_adrift_read(0x701, &other) == 1 && memcmp(&other, &told, sizeof(told)) != 0);
    memcpy(end, owners, sizeof(end));
    memcpy(end + TOW_CLOCK, &(double){100.0}, 8);
    memcpy(end + TOW_POSE, &(float){0.25f}, 4);
    memcpy(end + TOW_POSE + 8, &gone, 4);
    assert(own_snap_adrift_set(&told) == 1 && !memcmp(mine, end, sizeof(end)));
    memcpy(thing + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_adrift_set(&told) == 1 && !memcmp(owners, end, sizeof(end)));
    /* what follows: it is so already, a look sees the same, and the next step flies on from there */
    assert(own_snap_adrift_set(&told) == 0 && own_snap_adrift_read(0x701, &other) == 1 && !tow_due(owners, ttow_tug));
    /* one that has not flown here yet: a look sees none, and it lies there as told all the same */
    memcpy(thing + JOIN_CONTROLLER, &here, 8);
    test_osd_rope_make(mine, 141.0f, 0.0f, 90.0);
    assert(!own_snap_adrift_read(0x701, &other) && !other.drift.key);
    assert(own_snap_adrift_set(&told) == 1 && !memcmp(mine, end, sizeof(end)));
    /* the tug is far from every player here, or a crate is told: nothing is written, and X4 has it behind the tug */
    test_osd_rope_make(mine, 141.0f, 0.0f, 100.0);
    memcpy(as_was, mine, sizeof(mine));
    ttow_attention(6);
    assert(!own_snap_adrift_read(0x701, &other) && own_snap_adrift_set(&told) == -1);
    ttow_attention(7);
    other = told;
    other.drift.kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    assert(own_snap_adrift_set(&other) == -1 && !memcmp(mine, as_was, sizeof(mine)));
    /* a ship that lives is towed, too, and has not the mark of a wreck; without the cure of the tows nothing is told */
    memcpy(thing + OWN_SNAP_DRIFT_STATE, &lives, 4);
    assert(own_snap_adrift_read(0x701, &other) == 1 && (other.drift.turns & OWN_SNAP_DRIFT_ROPE) &&
           !(other.drift.turns & OWN_SNAP_DRIFT_SHIP));
    tow_on = 0;
    assert(!own_snap_adrift_read(0x701, &other) && own_snap_drifts_taken == taken);
    memset(&tow_x4, 0, sizeof(tow_x4));
    tow_last_time = 0;
    test_osd_ship = NULL;
    own_snap_drive_now = now;
    own_snap_drive_class = own_snap_is_class;
    world_class_count = classes;
    memcpy(thing, was, 8);
    memcpy(thing + OWN_SNAP_DRIFT_STATE, state, 4);
    memcpy(thing + JOIN_CONTROLLER, moved_by, 8);
}
/* A missile that nobody guides (own_snap/drifts_of.h): the object 0x41 of the walk's world, shot from another place here. */
static void test_own_snap_missiles(void) {
    unsigned char *const missile = test_osw[8].o;
    const uintptr_t is_missile = (uintptr_t)X4P(X4_RVA_MISSILE_VTABLE), is_thing = 0x1088,
                    gains = (uintptr_t)X4P(X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE);
    static unsigned char owners[0xc0], mine[0xc0], as_was[0xc0], end[0xc0], before[0x430];
    unsigned char *const theirs = owners, *const here = mine;
    const int zones_on = own_snap_zones_on;
    const unsigned classes = world_class_count;
    const uint64_t taken = own_snap_drifts_taken, moved = own_snap_missiles_moved, told = 0x41;
    double (*const now)(void) = own_snap_drive_now;
    const double looked = 99.95;
    double looks = 0.0;
    memcpy(before, missile, sizeof(before));
    for (unsigned i = 8; i < sizeof(owners); i++) {
        owners[i] = (unsigned char)(3u * i + 1u);
        mine[i] = (unsigned char)(5u * i + 2u);
    }
    memcpy(owners, &gains, 8);
    memcpy(mine, &gains, 8);
    memset(owners + OWN_SNAP_DRIFT_GAINS_TURN, 0, 12);
    memset(mine + OWN_SNAP_DRIFT_GAINS_TURN, 0, 12);
    memcpy(as_was, mine, sizeof(mine));
    memcpy(missile, &is_missile, 8);
    memcpy(missile + OWN_SNAP_MISSILE_LOOKED, &looked, 8);
    world_classes[world_class_count++] = (world_class_cache){is_missile, OWN_SNAP_CLASS_MOVES};
    world_classes[world_class_count++] = (world_class_cache){is_thing, OWN_SNAP_CLASS_MOVES};
    own_snap_drive_class = test_osd_class;
    own_snap_drive_now = test_osd_missile_now;
    own_snap_zones_on = 1;
    memcpy(missile + JOIN_CONTROLLER, &theirs, 8);
    join_id_rec id = {0x701, 0x41, WORLD_KEY_SAVED, 0};
    join_pose_rec pose;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&pose, 0, sizeof(pose));
    t.ids = &id;
    t.nids = 1;
    own_snap_drive_rec out;
    own_snap_ix sum = {0x41, 6, 0}, other = {0x41, 6, 0};
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1 && out.key == 0x41);
    own_snap_drives_sum(&t, &sum, 1);
    pose.portable = 0x41;
    pose.kind = X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE;
    pose.form = 3;
    for (unsigned line = 0; line < 4; line++) {
        memcpy(&pose.xyz[(size_t)3 * line], owners + OWN_SNAP_DRIFT_FROM + (size_t)16 * line, 12);
    }
    t.pose = &pose;
    t.npose = 1;
    /* it flies as at its owner, and does not look along the way to there: the step behind the record's is left out */
    memcpy(missile + JOIN_CONTROLLER, &here, 8);
    own_snap_drives_sum(&t, &other, 1);
    assert(other.hash != sum.hash);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    other.hash = 6;
    own_snap_drives_sum(&t, &other, 1);
    assert(other.hash == sum.hash && own_snap_drifts_taken == taken + 1 && own_snap_missiles_moved == moved + 1);
    memcpy(end, as_was, sizeof(end));
    for (unsigned at = OWN_SNAP_DRIFT_FROM; at < OWN_SNAP_DRIFT_BEGUN; at += 16) {
        memcpy(end + at, owners + at, 12);
    }
    memcpy(end + OWN_SNAP_DRIFT_BEGUN, owners + OWN_SNAP_DRIFT_BEGUN, 8);
    memcpy(end + OWN_SNAP_DRIFT_SPEED, owners + OWN_SNAP_DRIFT_SPEED, 12);
    memcpy(end + OWN_SNAP_DRIFT_TURN, owners + OWN_SNAP_DRIFT_TURN, 12);
    memcpy(end + OWN_SNAP_DRIFT_GAINS, owners + OWN_SNAP_DRIFT_GAINS, 12);
    assert(!memcmp(mine, end, sizeof(end)));
    memcpy(&looks, missile + OWN_SNAP_MISSILE_LOOKED, 8);
    assert(looks + 0.05 >= 100.05 && looks + 0.05 < 100.1);
    /* one that flew right here already looks as ever */
    memcpy(missile + OWN_SNAP_MISSILE_LOOKED, &looked, 8);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(!memcmp(missile + OWN_SNAP_MISSILE_LOOKED, &looked, 8) && own_snap_missiles_moved == moved + 1);
    /* another thing that gains speed is put right, too, and has no such look: nothing of it is written */
    memcpy(mine, as_was, sizeof(mine));
    memcpy(missile, &is_thing, 8);
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(!memcmp(mine, end, sizeof(end)) && !memcmp(missile + OWN_SNAP_MISSILE_LOOKED, &looked, 8));
    assert(own_snap_drifts_taken == taken + 2 && own_snap_missiles_moved == moved + 1);
    /* one whose turning gains, too, does not fit into the record: it is not told, and takes nothing */
    memcpy(mine, as_was, sizeof(mine));
    mine[OWN_SNAP_DRIFT_GAINS_TURN + 4u] = 1;
    memcpy(as_was, mine, sizeof(mine));
    own_snap_drifts_place(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(!memcmp(mine, as_was, sizeof(mine)) && !own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &out));
    world_class_count = classes;
    memcpy(missile, before, sizeof(before));
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_drifts_taken = taken;
    own_snap_missiles_moved = moved;
    own_snap_zones_on = zones_on;
    own_snap_drive_now = now;
    own_snap_drive_class = own_snap_is_class;
}
/* What does not steer here and steers at its owner (own_snap/steers_of.h): the ship 0x31 of the walk's world slides out of its
 * hangar, or has the controller of the dock it was let out of. */
static __attribute__((aligned(16))) unsigned char test_osr_wheel[0xc0], test_osr_agent[0x1000], test_osr_model[0x40];
static unsigned test_osr_steers, test_osr_models, test_osr_settled;
static void test_osr_settle(uint64_t step) {
    assert(step == 1679 && test_osr_steers == 2 && test_osr_models == 2); /* between the two */
    test_osr_settled++;
}
static void test_osr_settle_nothing(uint64_t step) {
    assert(step == 1679);
}
static uint32_t test_osr_may_steer;
static uint32_t test_osr_wheel_for(uintptr_t object) {
    return object == (uintptr_t)test_osw[5].o ? test_osr_may_steer : 0u;
}
static int test_osr_steer(unsigned char *object) {
    const uintptr_t steers = (uintptr_t)X4P(JOIN_NAV_VTABLE);
    unsigned char *const own = test_osr_wheel, *const agent = test_osr_agent;
    assert(object == test_osw[5].o);
    memcpy(test_osr_wheel, &steers, 8);
    memcpy(test_osr_wheel + 0x40, &agent, 8);
    memcpy(object + JOIN_CONTROLLER, &own, 8);
    test_osr_steers++;
    return 1;
}
static int test_osr_make(unsigned char *agent, int model) {
    const uintptr_t linear = (uintptr_t)X4P(JOIN_FLIGHT_LINEAR), highway = (uintptr_t)X4P(OWN_SNAP_HIGHWAY_VTABLE);
    unsigned char *const own = test_osr_model;
    assert(agent == test_osr_agent && (model == OWN_SNAP_LINEAR || model == OWN_SNAP_HIGHWAY));
    memcpy(test_osr_model, model == OWN_SNAP_HIGHWAY ? &highway : &linear, 8);
    memcpy(agent + JOIN_AGENT_MODEL, &own, 8);
    test_osr_models++;
    return 1;
}
/* The same for the ship of a player: X4's choice, and what it was given last and before that. */
static int32_t test_osr_choice;
static int test_osr_numbers[2];
static int32_t test_osr_chosen(uintptr_t object, uint64_t key, int32_t told) {
    assert(object == (uintptr_t)test_osw[5].o && key == 0x31 && (told == 0 || told == 5));
    return test_osr_choice;
}
/* Nobody is at the helm of a ship a player is in. */
static int test_osr_crew;
static int32_t test_osr_nobody(uintptr_t object) {
    (void)object;
    return test_osr_crew;
}
static int test_osr_give(unsigned char *agent, int model) {
    const uintptr_t table = (uintptr_t)X4P(model == 5 ? JOIN_SPLINE_VTABLE : JOIN_STEER_VTABLE);
    unsigned char *const own = model ? test_osr_model : NULL;
    memcpy(test_osr_model, &table, 8);
    memcpy(agent + JOIN_AGENT_MODEL, &own, 8);
    test_osr_numbers[0] = test_osr_numbers[1];
    test_osr_numbers[1] = model;
    test_osr_models++;
    return 1;
}
static void test_own_snap_steers(void) {
    static unsigned char slides[0xb0];
    unsigned char *const ship = test_osw[5].o, *const own = slides;
    const uintptr_t vtable = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE),
                    getter = (uintptr_t)X4P(JOIN_POSE_GETTER_LINEARV);
    uintptr_t *const slot = (uintptr_t *)(vtable + 0x30);
    const uintptr_t slot_was = *slot;
    const int zones_on = own_snap_zones_on;
    unsigned char was[8];
    join_nav_rec way;
    join_flight_rec flight;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&way, 0, sizeof(way));
    memset(&flight, 0, sizeof(flight));
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    *slot = getter;
    memcpy(slides, &vtable, 8);
    memcpy(ship + JOIN_CONTROLLER, &own, 8);
    own_snap_steer_make = test_osr_steer;
    own_snap_wheel_for = test_osr_wheel_for;
    test_osr_may_steer = 1;
    own_snap_model_make = test_osr_make;
    own_snap_zones_on = 1;
    way.portable = flight.portable = 0x31;
    t.nav = &way;
    t.flight = &flight;
    /* it drifts at its owner, too, and has no way: nothing is made */
    own_snap_steers_make(&t, 0);
    assert(!test_osr_steers && !own_snap_steers_made);
    /* THE FAULT: its owner's steers, and here was nothing its way and its flight could be written into */
    flight.kind = JOIN_FLIGHT_LINEAR;
    t.nnav = t.nflight = 1;
    own_snap_steers_make(&t, 0);
    assert(test_osr_steers == 1 && own_snap_steers_made == 1 && test_osr_models == 1 && own_snap_models_made == 1);
    /* once more: it steers, with a model */
    own_snap_steers_make(&t, 0);
    assert(test_osr_steers == 1 && test_osr_models == 1);
    /* a model whose state no record has is not made; one of another kind here gives way */
    const uintptr_t spline = (uintptr_t)X4P(JOIN_SPLINE_VTABLE);
    unsigned char *const nothing = NULL;
    flight.kind = 0x1234;
    own_snap_steers_make(&t, 0);
    assert(test_osr_models == 1 && own_snap_model_of(JOIN_SPLINE_VTABLE) == 5 && own_snap_model_of(JOIN_STEER_VTABLE) == 6);
    memcpy(test_osr_model, &spline, 8);
    flight.kind = JOIN_FLIGHT_LINEAR;
    own_snap_steers_make(&t, 0);
    own_snap_steers_make(&t, 0);
    assert(test_osr_models == 2 && own_snap_model_here(test_osr_agent) == JOIN_FLIGHT_LINEAR);
    flight.kind = JOIN_FLIGHT_NOMODEL; /* a player's */
    own_snap_steers_make(&t, 0);
    assert(test_osr_models == 2);
    /* the one of a highway has no state in any record, and is made all the same */
    flight.kind = OWN_SNAP_HIGHWAY_VTABLE;
    own_snap_steers_make(&t, 0);
    own_snap_steers_make(&t, 0);
    assert(test_osr_models == 3 && own_snap_model_here(test_osr_agent) == OWN_SNAP_HIGHWAY_VTABLE);
    test_osr_models = 2;
    own_snap_models_made--;
    /* THE FAULT, at two crossings of 0468: it was let out of its dock here, and has that one's controller still */
    const uintptr_t docks = (uintptr_t)X4P(DOCK_CONTROLLER_VTABLE);
    memcpy(slides, &docks, 8);
    memcpy(ship + JOIN_CONTROLLER, &own, 8);
    own_snap_steers_settle = test_osr_settle;
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &nothing, 8);
    flight.kind = JOIN_FLIGHT_LINEAR;
    own_snap_steers_make(&t, 1679);
    assert(test_osr_steers == 2 && own_snap_steers_made == 2 && join_nav_agent(ship) == test_osr_agent);
    /* THE FAULT, at a crossing of 0474: what X4 ordered with the wheel was carried out in the next step, over what was told.
     * Now before the model is made, once; a sector's turn leaves the list alone */
    assert(test_osr_settled == 1 && test_osr_models == 3 && own_snap_model_here(test_osr_agent) == JOIN_FLIGHT_LINEAR);
    own_snap_steers_settle = join_pord_drain;
    /* THE FAULT, at three crossings of 0474: the place it flies to had jumped on one PC alone. It is as told, or none */
    const float jumped = 625.0f, none = 0.0f;
    float jump = 1.0f;
    join_agent_rec agent;
    memset(&agent, 0, sizeof(agent));
    agent.portable = 0x31;
    t.agent = &agent;
    t.nagent = 1;
    memcpy(test_osr_agent + 0xf34, &jumped, 4);
    own_snap_steers_make(&t, 0);
    memcpy(&jump, test_osr_agent + 0xf34, 4);
    assert(jump == none && own_snap_jumps_set == 1);
    memcpy(&agent.value[JOIN_AGENT_VALUES - 1u], &jumped, 4);
    own_snap_steers_make(&t, 0);
    own_snap_steers_make(&t, 0);
    memcpy(&jump, test_osr_agent + 0xf34, 4);
    assert(jump == jumped && own_snap_jumps_set == 2 && test_osr_steers == 2 && test_osr_models == 3);
    t.nagent = 0;
    memset(test_osr_agent + 0xf34, 0, 4);
    own_snap_jumps_set = 0;
    /* a ship that is not here, and a session without zones told */
    memcpy(ship + JOIN_CONTROLLER, &own, 8);
    way.portable = flight.portable = 0x7fff;
    flight.kind = JOIN_FLIGHT_LINEAR;
    own_snap_steers_make(&t, 0);
    own_snap_zones_on = 0;
    way.portable = flight.portable = 0x31;
    own_snap_steers_make(&t, 0);
    assert(test_osr_steers == 2 && test_osr_models == 3 && test_osr_settled == 1);
    /* before a sector is handed over: it flies free and drifts, so it gets its wheel; once more, or in a dock: nothing. And
     * one that steers without a model gets that */
    unsigned char *zone = NULL;
    uintptr_t what = 0, dock = 0x1070, is_zone = 0x1040, highway = 0x1060;
    memcpy(&zone, ship + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(&what, zone, 8);
    own_snap_zone_class = test_osz_class;
    memcpy(zone, &dock, 8);
    assert(!own_snap_ship_steers(0x31) && test_osr_steers == 2);
    memcpy(zone, &highway, 8);
    assert(!own_snap_ship_steers(0x31) && test_osr_steers == 2);
    memcpy(zone, &is_zone, 8);
    /* THE FAULT of the public server, 45,751: a story moved its station into another sector, and X4 was to give it a wheel.
     * Its body stands for good, and X4 ended */
    test_osr_may_steer = 0;
    assert(!own_snap_ship_steers(0x31) && test_osr_steers == 2);
    test_osr_may_steer = 1;
    assert(own_snap_ship_steers(0x31) && test_osr_steers == 3 && own_snap_steers_made == 3);
    assert(!own_snap_ship_steers(0x31) && !own_snap_ship_steers(0x7fff) && test_osr_steers == 3 && test_osr_models == 3);
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &nothing, 8);
    assert(own_snap_ship_steers(0x31) && test_osr_steers == 3 && test_osr_models == 4 && !own_snap_ship_steers(0x31));
    /* THE FAULT, at a crossing of 0480: in a highway nothing at all moved it here. A sector's turn gives it one elsewhere,
     * and in a dock it needs none */
    own_snap_zones_on = 1;
    own_snap_steers_settle = test_osr_settle_nothing;
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    memcpy(zone, &dock, 8);
    own_snap_steers_make(&t, 1679);
    memcpy(zone, &highway, 8);
    own_snap_steers_make(&t, 0);
    assert(test_osr_steers == 3);
    test_osr_may_steer = 0; /* nor by what its owner told of it */
    own_snap_steers_make(&t, 1679);
    assert(test_osr_steers == 3);
    test_osr_may_steer = 1;
    own_snap_steers_make(&t, 1679);
    assert(test_osr_steers == 4 && own_snap_steers_made == 4 && join_nav_agent(ship) == test_osr_agent);
    /* THE FAULT of docks19-start1, 2,072: the ship of a player was told as flown by hand, and X4 has chosen steering since */
    join_flight_rec hands;
    memset(&hands, 0, sizeof(hands));
    hands.portable = 0x31;
    hands.kind = JOIN_FLIGHT_NOMODEL;
    own_snap_hands_model = test_osr_chosen;
    own_snap_hands_none = test_osr_nobody;
    test_osr_crew = 0;
    own_snap_model_make = test_osr_give;
    test_osr_choice = 6;
    test_osr_models = 0;
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &nothing, 8);
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == 1 && test_osr_numbers[0] == 0 && test_osr_numbers[1] == 6);
    /* once more: it has flown here since, so it gets a new one as well */
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == 1 && test_osr_models == 4);
    /* what was told is what X4 chooses: made where another one is here, and only there */
    test_osr_choice = 5;
    hands.kind = JOIN_SPLINE_VTABLE;
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &nothing, 8);
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == 1 && test_osr_models == 5 && test_osr_numbers[1] == 5);
    assert(!own_snap_hands_put(ship, test_osr_agent, &hands) && test_osr_models == 5);
    /* flown by hand at both ends, and a model here: it goes */
    test_osr_choice = 0;
    hands.kind = JOIN_FLIGHT_NOMODEL;
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == 1 && test_osr_numbers[1] == 0);
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &nothing, 8);
    assert(!own_snap_hands_put(ship, test_osr_agent, &hands) && test_osr_models == 6);
    /* nobody is at its helm: it keeps its own, and only a model that was told and is not here is counted */
    test_osr_choice = -1;
    assert(!own_snap_hands_put(ship, test_osr_agent, &hands));
    hands.kind = JOIN_SPLINE_VTABLE;
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == -1 && test_osr_models == 6);
    /* THE FAULT of r60on-server4-0595w28-1, 18,518 to 18,658: X4's pilot flies it with the player aboard, and it kept its own. It gets
     * the one that is told, once; where none was told, or X4 is asked, it is as before */
    test_osr_crew = 1;
    assert(own_snap_hands_put(ship, test_osr_agent, &hands) == 1 && test_osr_models == 7 && test_osr_numbers[1] == 5);
    assert(!own_snap_hands_put(ship, test_osr_agent, &hands) && test_osr_models == 7);
    hands.kind = JOIN_FLIGHT_NOMODEL;
    assert(!own_snap_hands_put(ship, test_osr_agent, &hands) && test_osr_models == 7);
    own_snap_hands_none = x4sown_hands_none;
    own_snap_hands_model = x4sown_hands_model;
    /* THE FAULT of pilotfoot605-0595w28c-red, 2,456 to 2,839, asked of the door itself: the ship is player 2's own by its slot, they are
     * out of the chair, and what steers it is no player's controls. The first mend asked whose ship it is, and did nothing */
    {
        const unsigned slots_were = pilot_slot_count;
        const pilot_slot two = pilot_slots[1];
        pilot_slot_count = 2;
        pilot_slots[1].object = ship;
        pilot_slots[1].resolved = 1;
        assert(x4sown_hands_none((uintptr_t)ship) == 1);
        pilot_slots[1] = two;
        pilot_slot_count = slots_were;
    }
    own_snap_steers_settle = join_pord_drain;
    memcpy(zone, &what, 8);
    own_snap_zone_class = own_snap_is_class;
    *slot = slot_was;
    memcpy(ship + JOIN_CONTROLLER, was, 8);
    own_snap_steers_made = own_snap_models_made = 0;
    own_snap_steer_make = own_snap_steer_x4;
    own_snap_wheel_for = x4sown_wheel_for;
    own_snap_model_make = own_snap_model_x4;
    own_snap_zones_on = zones_on;
}
/* What a ship on its autopilot does here and at its owner (own_snap/does_of.h): the ship 0x31 of the walk's world, on a model
 * that steers, whose behaviours are these. */
static __attribute__((aligned(16))) unsigned char test_osq_model[0x3a0], test_osq_does[4][0x10];
static unsigned test_osq_made, test_osq_refuses;
static uint32_t test_osq_asked[2];
static void test_osq_set(unsigned slot, unsigned at, uint32_t kind) {
    const uintptr_t table = (uintptr_t)X4P(kind);
    unsigned char *const own = kind ? test_osq_does[at] : NULL;
    memcpy(test_osq_does[at], &table, 8);
    memcpy(test_osq_model + JOIN_STEER_BEHAVIOURS + 8u * slot, &own, 8);
}
static void test_osq_make(unsigned char *model, unsigned which, uint32_t kind) {
    assert(model == test_osq_model && (which == OWN_SNAP_DOES_NOW || which == OWN_SNAP_DOES_ELSE));
    test_osq_asked[test_osq_made++ & 1u] = kind;
    if (!test_osq_refuses) {
        test_osq_set(which == OWN_SNAP_DOES_ELSE, which == OWN_SNAP_DOES_ELSE ? 3u : 2u, kind);
    }
}
static void test_own_snap_does(void) {
    enum { GENERIC = 0x2c4edc0, FIGHT = 0x2c4db70 };
    unsigned char *const ship = test_osw[5].o, *const model = test_osq_model;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_STEER_VTABLE), linear = (uintptr_t)X4P(JOIN_FLIGHT_LINEAR);
    const int zones_on = own_snap_zones_on;
    unsigned char was[8], before[8];
    uint32_t here[2];
    join_steer_rec told;
    join_undk_rec way;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&told, 0, sizeof(told));
    memset(&way, 0, sizeof(way));
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    test_osr_steer(ship);
    memcpy(before, test_osr_agent + JOIN_AGENT_MODEL, 8);
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &model, 8);
    memcpy(test_osq_model, &steers, 8);
    own_snap_does_make = test_osq_make;
    own_snap_zones_on = 1;
    told.portable = 0x31;
    told.behaviour[1] = GENERIC;
    t.steer = &told;
    t.nsteer = 1;
    /* THE FAULT, 12d32a of test-meets-0512: it flies out of its dock here for ever, and does nothing at its owner */
    test_osq_set(0, 0, JOIN_UNDK_VTABLE);
    test_osq_set(1, 1, GENERIC);
    own_snap_does_put(&t);
    own_snap_does_here(model, here);
    assert(test_osq_made == 1 && !test_osq_asked[0] && !here[0] && here[1] == GENERIC);
    assert(own_snap_does_made == 1 && !own_snap_does_left);
    /* once more: it does the same */
    own_snap_does_put(&t);
    assert(test_osq_made == 1 && !own_snap_does_made && !own_snap_does_left);
    /* the other way round, and a move of a fight in the place of another; what it does else comes first */
    told.behaviour[0] = JOIN_UNDK_VTABLE;
    own_snap_does_put(&t);
    own_snap_does_here(model, here);
    assert(test_osq_made == 2 && here[0] == JOIN_UNDK_VTABLE && here[1] == GENERIC && own_snap_does_made == 1);
    told.behaviour[0] = GENERIC;
    told.behaviour[1] = FIGHT;
    own_snap_does_put(&t);
    own_snap_does_here(model, here);
    assert(test_osq_made == 4 && test_osq_asked[0] == FIGHT && test_osq_asked[1] == GENERIC);
    assert(here[0] == GENERIC && here[1] == FIGHT && own_snap_does_made == 2 && !own_snap_does_left);
    /* what no record has a state for is not made, and said; so is one X4 does not make */
    told.behaviour[0] = 0x1234;
    own_snap_does_put(&t);
    assert(test_osq_made == 4 && own_snap_does_left == 1);
    test_osq_refuses = 1;
    told.behaviour[0] = JOIN_DOCKP_VTABLE;
    own_snap_does_put(&t);
    assert(test_osq_made == 5 && own_snap_does_left == 1);
    test_osq_refuses = 0;
    /* one on another model, one that is not here, a session without zones told */
    memcpy(test_osq_model, &linear, 8);
    own_snap_does_put(&t);
    memcpy(test_osq_model, &steers, 8);
    told.portable = 0x7fff;
    own_snap_does_put(&t);
    told.portable = 0x31;
    own_snap_zones_on = 0;
    own_snap_does_put(&t);
    assert(test_osq_made == 5 && !own_snap_does_made && !own_snap_does_left);
    /* X4's number of a behaviour is what its function says; one that does more than that has none */
    static unsigned char says[6] = {0xb8, 0x33, 0, 0, 0, 0xc3};
    unsigned char *const code = says, **const slot = (unsigned char **)(X4P(JOIN_UNDK_VTABLE) + 0x18);
    unsigned char *const slot_was = *slot;
    *slot = code;
    assert(own_snap_does_number(JOIN_UNDK_VTABLE) == 0x33);
    says[5] = 0x90;
    assert(!own_snap_does_number(JOIN_UNDK_VTABLE));
    *slot = slot_was;
    /* the state of a dock way goes with its ship, and the dock is among the things a state names */
    uint64_t picked[1] = {0x31};
    own_snap_diff d;
    join_buf out = {0};
    join_tables back, kept, named;
    const char *why = NULL;
    memset(&d, 0, sizeof(d));
    way.portable = 0x31;
    way.ref = 0x23;
    way.state[0] = 7;
    t.nsteer = 0;
    t.version = JOIN_PACKAGE_VERSION;
    t.gate.tick = 600;
    t.gate.slot = 1;
    t.undk = &way;
    t.nundk = 1;
    d.w = picked;
    d.nw = 1;
    assert(own_snap_cut(&t, &d, &out) && join_package_parse(out.data, out.size, &back, &why) && back.nundk == 1);
    own_snap_narrow(&back, &kept);
    assert(kept.nundk == 1 && kept.undk[0].portable == 0x31 && kept.undk[0].ref == 0x23 && kept.undk[0].state[0] == 7);
    const join_tables *const named_was = own_snap_named;
    memset(&named, 0, sizeof(named));
    own_snap_named = &back;
    assert(own_snap_named_ids(&named) && own_snap_named_missing == 0);
    int has_dock = own_snap_runtime(0x23) == 0;
    for (uint32_t i = 0; i < named.nids; i++) {
        has_dock |= named.ids[i].portable == 0x23;
    }
    assert(has_dock);
    own_snap_named = named_was;
    free(named.ids);
    join_tables_free(&back);
    free(out.data);
    own_snap_does_make = own_snap_does_x4;
    own_snap_zones_on = zones_on;
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, before, 8);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
    test_osr_steers = 0;
}
/* The numbers the ships have in the line of a dock's way (session/join/join_world/lines.h): the ship 0x31 of the walk's world,
 * whose model has this behaviour, and the part of the station, that knows who is in the line of its way 3. */
enum { TEST_OSL_WAY = 3, TEST_OSL_NUMBERS = 16 };
static __attribute__((aligned(16))) unsigned char test_osl_way[0xe0];
static unsigned char test_osl_part[1], test_osl_taken[TEST_OSL_NUMBERS];
static unsigned test_osl_ends;
static int test_osl_time(double *now) {
    *now = 1234.5;
    return 1;
}
static unsigned char *test_osl_find(const void *runtime) {
    assert(runtime == test_osl_way + DLINE_PART);
    return test_osl_part;
}
static int32_t test_osl_number(void) {
    return dline_number(test_osl_way);
}
/* as X4's: the number is free again, and the behaviour says that it is the plain kind */
static void test_osl_end(unsigned char *behaviour) {
    const uintptr_t plain = (uintptr_t)X4P(0x2c4d790u);
    const int32_t number = test_osl_number();
    assert(behaviour == test_osl_way && number >= 0 && number < TEST_OSL_NUMBERS);
    test_osl_taken[number] = 0;
    memcpy(behaviour, &plain, 8);
    test_osl_ends++;
}
/* as X4's: the first free one from the one the time makes */
static int32_t test_osl_next(unsigned char *part, const void *from, float speed, float space, uint32_t way) {
    assert(part == test_osl_part && !from && speed == 1.0f && space >= 0.0001f && way == TEST_OSL_WAY);
    int32_t number = (int32_t)((double)speed * 1234.5 / (double)space + 0.5);
    while (test_osl_taken[number]) {
        number++;
    }
    test_osl_taken[number] = 1;
    return number;
}
/* Its ship has `here` in the line, and is told `told`; how many are taken behind it. */
static unsigned test_osl_told(join_tables *t, const join_tables *mine, int32_t here, int32_t told) {
    const uint32_t which = TEST_OSL_WAY;
    unsigned taken = 0;
    memcpy(test_osl_way + DLINE_WAY, &which, 4);
    memcpy(test_osl_way + DLINE_NUMBER, &here, 4);
    memcpy(t->undk[0].state + DLINE_WAY - JOIN_UNDK_FROM, &which, 4);
    memcpy(t->undk[0].state + DLINE_NUMBER - JOIN_UNDK_FROM, &told, 4);
    join_admit_undk_in_line(t, mine);
    for (unsigned i = 0; i < TEST_OSL_NUMBERS; i++) {
        taken += test_osl_taken[i];
    }
    uintptr_t kind = 0;
    memcpy(&kind, test_osl_way, 8);
    assert(kind == (uintptr_t)X4P(JOIN_UNDK_VTABLE)); /* it is what it was */
    return taken;
}
static void test_own_snap_lines(void) {
    enum { OTHER = 5 };
    unsigned char *const ship = test_osw[5].o, *const model = test_osq_model, *const way = test_osl_way;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_STEER_VTABLE), leaves = (uintptr_t)X4P(JOIN_UNDK_VTABLE);
    const int undk_on = join_undk_on;
    unsigned char was[8], before[8], did[8];
    join_undk_rec told, again;
    join_id_rec id = {own_snap_runtime(0x31), 0x31, 0, 0};
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    memset(&told, 0, sizeof(told));
    mine.ids = &id;
    mine.nids = 1;
    told.portable = 0x31;
    t.undk = &told;
    t.nundk = 1;
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    test_osr_steer(ship);
    memcpy(before, test_osr_agent + JOIN_AGENT_MODEL, 8);
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, &model, 8);
    memcpy(did, test_osq_model + JOIN_STEER_BEHAVIOURS, 8);
    memcpy(test_osq_model, &steers, 8);
    memcpy(test_osq_model + JOIN_STEER_BEHAVIOURS, &way, 8);
    memcpy(test_osl_way, &leaves, 8);
    dline_x4.part = test_osl_find;
    dline_x4.end = test_osl_end;
    dline_x4.time = test_osl_time;
    dline_x4.next = test_osl_next;
    join_undk_on = 1;
    test_osl_taken[OTHER] = 1;
    /* THE FAULT: it is told 9, and here 7 stayed taken for good and 9 was free for the next ship */
    test_osl_taken[7] = 1;
    assert(test_osl_told(&t, &mine, 7, 9) == 2 && test_osl_number() == 9 && test_osl_taken[9] && !test_osl_taken[7]);
    assert(join_lines_taken == 1 && !join_lines_else && test_osl_ends == 1);
    /* the same once more, the first of all numbers, and one that has none yet, here and there */
    assert(test_osl_told(&t, &mine, 9, 9) == 2 && test_osl_number() == 9 && test_osl_taken[9]);
    assert(test_osl_told(&t, &mine, 9, 0) == 2 && test_osl_number() == 0 && test_osl_taken[0] && !join_lines_else);
    assert(test_osl_told(&t, &mine, 0, -1) == 1 && test_osl_number() == -1 && test_osl_ends == 4);
    assert(!join_lines_taken && !join_lines_else);
    assert(test_osl_told(&t, &mine, -1, 6) == 2 && test_osl_number() == 6 && test_osl_ends == 4 && join_lines_taken == 1);
    /* the state could not go in: it has the number it had */
    told.flags = 1;
    assert(test_osl_told(&t, &mine, 6, 11) == 2 && test_osl_number() == 6 && test_osl_taken[6] && !test_osl_taken[11]);
    told.flags = 0;
    /* another ship has that number here: it keeps it, no other one stays taken, and it is said */
    assert(test_osl_told(&t, &mine, 6, OTHER) == 1 && test_osl_number() == OTHER && test_osl_taken[OTHER]);
    assert(!join_lines_taken && join_lines_else == 1);
    /* a look: another number or another way is a difference, what else is in the state is none, nor is what cannot be told */
    again = told;
    const uint64_t sum = own_snap_sum_lines(&t);
    again.state[0x40] ^= 0xffu;
    t.undk = &again;
    assert(sum && own_snap_sum_lines(&t) == sum);
    again.state[DLINE_NUMBER - JOIN_UNDK_FROM] ^= 1u;
    assert(own_snap_sum_lines(&t) != sum);
    again.state[DLINE_NUMBER - JOIN_UNDK_FROM] ^= 1u;
    again.state[DLINE_WAY - JOIN_UNDK_FROM] ^= 1u;
    assert(own_snap_sum_lines(&t) != sum);
    again.flags = 1;
    assert(!own_snap_sum_lines(&t));
    memset(&dline_x4, 0, sizeof(dline_x4));
    memset(test_osl_taken, 0, sizeof(test_osl_taken));
    join_lines_taken = join_lines_else = 0;
    test_osl_ends = 0;
    join_undk_on = undk_on;
    memcpy(test_osq_model + JOIN_STEER_BEHAVIOURS, did, 8);
    memcpy(test_osr_agent + JOIN_AGENT_MODEL, before, 8);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
    test_osr_steers = 0;
}
/* Whether X4 has a ship awake (own_snap/awake_of.h): the ship 0x31 of the walk's world, whose byte is this. */
static int test_osa_awake, test_osa_stays;
static unsigned test_osa_sets;
static unsigned char test_osa_flag(unsigned char *object, uint32_t level, int need) {
    uint32_t is = 0;
    memcpy(&is, object + JOIN_ATTENTION, 4);
    assert(object == test_osw[5].o && level == is && !need);
    return (unsigned char)test_osa_awake;
}
static void test_osa_set(unsigned char *object, uint32_t level) {
    memcpy(object + JOIN_ATTENTION, &level, 4);
    test_osa_awake = test_osa_stays ? test_osa_awake : level >= 7u;
    test_osa_sets++;
}
static void test_own_snap_awake(void) {
    unsigned char *const ship = test_osw[5].o;
    const uintptr_t is_ship = 0x1090;
    const int zones_on = own_snap_zones_on;
    const join_attn_flag_fn flag = join_attn_flag;
    const x4_component view = view_points[0];
    const uint32_t beside = 7, beyond = 6;
    uint32_t level = 0;
    unsigned char was[8], was_near[4];
    join_nav_rec way;
    join_attn_rec told;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&way, 0, sizeof(way));
    memset(&told, 0, sizeof(told));
    way.portable = told.portable = 0x31;
    t.nav = &way;
    t.attn = &told;
    t.nnav = t.nattn = 1;
    memcpy(was, ship, 8);
    memcpy(was_near, ship + JOIN_ATTENTION, 4);
    memcpy(ship, &is_ship, 8);
    own_snap_drive_class = test_osd_class;
    own_snap_awake_set = test_osa_set;
    join_attn_flag = test_osa_flag;
    own_snap_zones_on = 1;
    /* THE FAULT, at a crossing of sa-on-10: told asleep, and a player had come nearer to it here since */
    memcpy(ship + JOIN_ATTENTION, &beside, 4);
    test_osa_awake = 1;
    told.level = beyond;
    own_snap_awake_put(&t);
    memcpy(&level, ship + JOIN_ATTENTION, 4);
    assert(test_osa_sets == 1 && !test_osa_awake && level == beyond && own_snap_awake_puts == 1);
    assert(own_snap_wheels() == own_snap_steers_made + own_snap_models_made + 1);
    /* on the other PC nobody had been near: it sleeps already, and nothing is done */
    own_snap_awake_put(&t);
    assert(test_osa_sets == 1);
    /* the other way round */
    told.level = beside;
    way.params_on = 1;
    own_snap_awake_put(&t);
    own_snap_awake_put(&t);
    assert(test_osa_sets == 2 && test_osa_awake && own_snap_awake_puts == 2);
    /* it does not go to sleep with a player in it; one that would not do as told is done once and counted */
    told.level = beyond;
    way.params_on = 0;
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_awake_put(&t);
    assert(test_osa_sets == 2);
    view_points[0] = view;
    test_osa_stays = 1;
    own_snap_awake_put(&t);
    assert(test_osa_sets == 3 && test_osa_awake);
    test_osa_stays = 0;
    /* without a level told, one that is not here, no ship, and a session without zones told */
    t.nattn = 0;
    own_snap_awake_put(&t);
    t.nattn = 1;
    way.portable = told.portable = 0x7fff;
    own_snap_awake_put(&t);
    way.portable = told.portable = 0x31;
    own_snap_drive_class = own_snap_is_class;
    own_snap_awake_put(&t);
    own_snap_drive_class = test_osd_class;
    own_snap_zones_on = 0;
    own_snap_awake_put(&t);
    assert(test_osa_sets == 3);
    memcpy(ship, was, 8);
    memcpy(ship + JOIN_ATTENTION, was_near, 4);
    own_snap_drive_class = own_snap_is_class;
    own_snap_awake_set = own_snap_awake_x4;
    join_attn_flag = flag;
    own_snap_awake_puts = 0;
    own_snap_zones_on = zones_on;
}
/* A ship that nobody steers (own_snap/glides_of.h): the ship 0x31 of the walk's world was thrown out of a tube at its owner, and
 * here it has the dock's controller still. */
static __attribute__((aligned(16))) unsigned char test_osg_alone[0xc0];
static unsigned test_osg_makes, test_osg_did[OWN_SNAP_GLIDE_IN_DOCK + 1];
static int test_osg_refuses;
static void test_osg_count(int32_t what) {
    assert(what >= 0 && what <= OWN_SNAP_GLIDE_IN_DOCK);
    test_osg_did[what]++;
}
/* The last ship that did not get the controller of its way out: what moves it here, and why. */
static uint32_t test_osg_not[2];
static void test_osg_out_not(uint64_t key, uint32_t here, uint32_t why) {
    assert(key == 0x31);
    test_osg_not[0] = here;
    test_osg_not[1] = why;
}
static int test_osg_make(unsigned char *object, uint64_t key, uint32_t kind, const float *place) {
    const uintptr_t vtable = (uintptr_t)X4P(kind);
    unsigned char *const own = test_osg_alone;
    assert(object == test_osw[5].o && key == 0x31 && place[4] == 1.0f && !((uintptr_t)place & 15u));
    test_osg_makes++;
    if (test_osg_refuses) {
        return 0;
    }
    memset(test_osg_alone, 0, sizeof(test_osg_alone));
    memcpy(test_osg_alone, &vtable, 8);
    memcpy(object + JOIN_CONTROLLER, &own, 8);
    return 1;
}
static int test_osg_did_all(unsigned made, unsigned taken, unsigned none) {
    return test_osg_did[OWN_SNAP_GLIDE_MADE] == made && test_osg_did[OWN_SNAP_GLIDE_TAKEN] == taken &&
           test_osg_did[OWN_SNAP_GLIDE_NONE] == none;
}
/* X4's maker of a controller that flies on (0xe23440), as far as it counts here: a whole one says itself where its last part
 * lies, a part of something finds that in the table at its 16th byte. */
static void *test_osg_x4(void *room, const float *place, const float *speed, double when, int whole) {
    static const int32_t own[2] = {0, 0xa8 - 16};
    const int32_t *own_at = own, *at = NULL;
    const uintptr_t vtable = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE), last = 0x1111;
    unsigned char *const to = room;
    int32_t apart = 0;
    if (whole) {
        memcpy(to + 16, &own_at, 8);
    }
    memcpy(&at, to + 16, 8);
    apart = at[1] - 0x98;
    memcpy(to, &vtable, 8);
    memcpy(to + OWN_SNAP_DRIFT_FROM, place, 64);
    memcpy(to + OWN_SNAP_DRIFT_BEGUN, &when, 8);
    memcpy(to + OWN_SNAP_DRIFT_SPEED, speed, 32);
    memcpy(to + 16 + at[1], &last, 8);
    memcpy(to + 12 + at[1], &apart, 4);
    return room;
}
/* A controller that slows down is laid out as X4 does it (0x524140), and one that flies on is X4's own work. */
static void test_own_snap_glide_fill(void) {
    static __attribute__((aligned(16))) unsigned char room[0xf0];
    static const _Alignas(16) float place[16] = {7.0f, 8.0f, 9.0f};
    const uintptr_t stops = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE),
                    flies = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE),
                    last = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_BASE_VTABLE);
    const int32_t *at = NULL;
    uint64_t word = 0;
    uint32_t apart = 1;
    memset(room, 0x5a, sizeof(room));
    assert(own_snap_glide_fill(test_osg_x4, room, X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE, place, 5.0) == room);
    assert(!memcmp(room, &stops, 8) && !memcmp(room + 0xb8, &last, 8) && !memcmp(room + OWN_SNAP_DRIFT_FROM, place, 64));
    memcpy(&apart, room + 0xb4, 4);
    memcpy(&word, room + OWN_SNAP_DRIFT_LASTS, 8);
    assert(!apart && !word && !room[OWN_SNAP_DRIFT_TURNS] && room[0xc0] == 0x5a);
    memcpy(&at, room + 8, 8);
    assert(at[0] == -8 && 8 + at[1] == 0xb8);
    memcpy(&at, room + 16, 8);
    assert(!at[0] && 16 + at[1] == 0xb8);
    memset(room, 0x5a, sizeof(room));
    assert(own_snap_glide_fill(test_osg_x4, room, X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE, place, 5.0) == room);
    assert(!memcmp(room, &flies, 8) && room[OWN_SNAP_GLIDE_BYTES] == 0x5a);
    /* that of a way out of a dock, as in 0x7d0ec0: it begins and ends where the ship is, until its record goes in */
    const uintptr_t leaves = (uintptr_t)X4P(UNDOCK_CONTROLLER_VTABLE),
                    leaves_last = (uintptr_t)X4P(X4_RVA_UNDOCK_MOVEMENT_CONTROLLER_BASE_VTABLE);
    memset(room, 0x5a, sizeof(room));
    assert(own_snap_glide_fill(test_osg_x4, room, UNDOCK_CONTROLLER_VTABLE, place, 5.0) == room);
    assert(!memcmp(room, &leaves, 8) && !memcmp(room + 0xd8, &leaves_last, 8) &&
           !memcmp(room + OWN_SNAP_DRIFT_FROM, place, 64) && !memcmp(room + 0x80, place, 64));
    memcpy(&apart, room + 0xd4, 4);
    memcpy(&word, room + 0xc0, 8);
    assert(!apart && word == 1 && room[0xe0] == 0x5a);
    memcpy(&at, room + 8, 8);
    assert(at[0] == -8 && 8 + at[1] == 0xd8);
    memcpy(&at, room + 16, 8);
    assert(!at[0] && 16 + at[1] == 0xd8);
}
/* The wreck of the ship 0x31 (own_snap/glides_of.h), told by `t`: `owners` is what moves it at its owner. */
static void test_osg_wreck(const join_tables *t, join_pose_rec *pose, unsigned char *ship, unsigned char *owners,
                           unsigned char *docks) {
    const uintptr_t stops = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE),
                    stands = (uintptr_t)X4P(X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    const uint32_t wreck = OWN_SNAP_DRIFT_WRECK, lives = 0;
    const uint64_t told = 0x31;
    const double lasts = 6.0;
    const unsigned makes = test_osg_makes;
    unsigned char kept[0xc0];
    own_snap_drive_rec out;
    memcpy(kept, owners, sizeof(kept));
    memcpy(owners, &stops, 8);
    memcpy(owners + OWN_SNAP_DRIFT_LASTS, &lasts, 8);
    owners[OWN_SNAP_DRIFT_TURNS] = 1;
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &wreck, 4);
    memcpy(ship + JOIN_CONTROLLER, &owners, 8);
    assert(own_snap_drives_tell(t, &told, 1, OWN_SNAP_DRIFTS, &out) == 1 && out.key == 0x31);
    /* THE FAULT (test-scenes-0512, 2,566): here it hung when it died, and neither its place nor its speed could go in */
    memcpy(docks, &stands, 8);
    memcpy(ship + JOIN_CONTROLLER, &docks, 8);
    pose->kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    own_snap_drifts_place(t);
    own_snap_drives_put(&out, 1, NULL);
    assert(own_snap_moved_by(ship) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE && !test_osg_did[OWN_SNAP_GLIDE_WRECK]);
    own_snap_glides_make(t);
    own_snap_drives_put(&out, 1, NULL);
    assert(test_osg_makes == makes + 1 && test_osg_did[OWN_SNAP_GLIDE_WRECK] == 1 && !memcmp(test_osg_alone, owners, 0xc0));
    own_snap_glides_make(t);
    assert(test_osg_makes == makes + 1 && test_osg_did[OWN_SNAP_GLIDE_WRECK] == 1);
    /* the other way round: it stood when it died at its owner, and moved here */
    pose->kind = X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE;
    own_snap_glides_make(t);
    assert(test_osg_makes == makes + 2 && test_osg_did[OWN_SNAP_GLIDE_WRECK] == 2 &&
           own_snap_moved_by(ship) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &lives, 4);
    memcpy(owners, kept, sizeof(kept));
}
/* The ship 0x31 is out of its dock at its owner and has had no order yet (own_snap/glides_of.h); `docks` is what moves it here, in
 * `zone`. */
static void test_osg_out(unsigned char *ship, unsigned char *zone, unsigned char *docks) {
    const uintptr_t stands = (uintptr_t)X4P(X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE),
                    steers = (uintptr_t)X4P(JOIN_NAV_VTABLE), is_dock = 0x1070;
    const x4_component view = view_points[0];
    const unsigned makes = test_osg_makes;
    const uint32_t whole = 0, being_built = 1;
    const float one = 1.0f;
    const own_snap_zone_rec elsewhere = {0x31, 0x7fff};
    const own_snap_zone_who who = {ship, NULL, 0};
    unsigned char zone_was[8];
    join_dock_rec told;
    join_tables t;
    memcpy(zone_was, zone, 8);
    memset(&t, 0, sizeof(t));
    memset(&told, 0, sizeof(told));
    told.portable = 0x31;
    told.kind = UNDOCK_CONTROLLER_VTABLE;
    memcpy(&told.xyz[3], &one, 4);
    t.dock = &told;
    t.ndock = 1;
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    memcpy(docks, &stands, 8);
    memcpy(ship + JOIN_CONTROLLER, &docks, 8);
    /* its owner has it in a place it is not in here, a dock that is taken: those numbers are not of this zone */
    own_snap_astrays = 0;
    own_snap_astray_note(&elsewhere, &who);
    assert(own_snap_is_astray(0x31) && !own_snap_is_astray(0x59));
    own_snap_glide_out_not = test_osg_out_not;
    own_snap_glides_out(&t);
    assert(test_osg_makes == makes && test_osg_did[OWN_SNAP_GLIDE_OUT_NOT] == 1 && !own_snap_astrays);
    assert(test_osg_not[0] == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE && test_osg_not[1] == OWN_SNAP_OUT_ASTRAY);
    own_snap_astrays = OWN_SNAP_ASTRAY + 1u; /* more than fit: anybody may be one */
    assert(own_snap_is_astray(0x59));
    own_snap_astrays = 0;
    /* one a yard builds, and one that steers here, stay as they are, and are counted */
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &being_built, 4);
    own_snap_glides_out(&t);
    assert(test_osg_not[1] == OWN_SNAP_OUT_UNFINISHED);
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &whole, 4);
    memcpy(docks, &steers, 8);
    own_snap_glides_out(&t);
    assert(test_osg_not[0] == JOIN_NAV_VTABLE && test_osg_not[1] == OWN_SNAP_OUT_STIFF);
    memcpy(docks, &stands, 8);
    assert(test_osg_makes == makes && test_osg_did[OWN_SNAP_GLIDE_OUT_NOT] == 3);
    /* a player's, one that lies in a dock here, and one that is to come in: not this one's work */
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_glides_out(&t);
    view_points[0] = view;
    memcpy(zone, &is_dock, 8);
    own_snap_glides_out(&t);
    memcpy(zone, zone_was, 8);
    told.kind = DOCK_CONTROLLER_VTABLE;
    own_snap_glides_out(&t);
    told.kind = UNDOCK_CONTROLLER_VTABLE;
    assert(test_osg_makes == makes && test_osg_did[OWN_SNAP_GLIDE_OUT_NOT] == 3 && !test_osg_did[OWN_SNAP_GLIDE_OUT]);
    /* THE FAULT (loop401-0583-green, 9,802): it held still here, and nothing that was told of its way had a place */
    own_snap_glides_out(&t);
    assert(test_osg_makes == makes + 1 && test_osg_did[OWN_SNAP_GLIDE_OUT] == 1 &&
           own_snap_moved_by(ship) == UNDOCK_CONTROLLER_VTABLE);
    own_snap_glides_out(&t); /* it has it: nothing more */
    assert(test_osg_makes == makes + 1 && test_osg_did[OWN_SNAP_GLIDE_OUT] == 1);
    own_snap_glide_out_not = x4sown_glides_out_not;
    test_osg_makes = makes;
}
/* THE FAULT OF ROW 635: the wreck of the ship 0x31 lies in a dock, which holds it here; at its owner it slows down there. */
static void test_osg_in_dock(const join_tables *t, join_pose_rec *pose, unsigned char *ship, unsigned char *docks) {
    const uintptr_t held = (uintptr_t)X4P(DOCK_CONTROLLER_VTABLE), is_dock = 0x1070, is_ship = 0x1050;
    const uint32_t wreck = OWN_SNAP_DRIFT_WRECK, lives = 0;
    const own_snap_zone_rec elsewhere = {0x31, 0x7fff};
    const own_snap_zone_who who = {ship, NULL, 0};
    const unsigned makes = test_osg_makes, *const did = test_osg_did, wrecks = did[OWN_SNAP_GLIDE_WRECK],
                   none = did[OWN_SNAP_GLIDE_NONE];
    unsigned char *up = NULL, up_was[8], ship_was[8];
    memcpy(&up, ship + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(up_was, up, 8);
    memcpy(ship_was, ship, 8);
    memcpy(up, &is_dock, 8);
    memcpy(docks, &held, 8);
    memcpy(ship + JOIN_CONTROLLER, &docks, 8);
    pose->kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    pose->form = 0;
    own_snap_dock_wrecks_want = 1;
    own_snap_astrays = 0;
    /* one that lives stays as it is */
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &lives, 4);
    own_snap_glides_make(t);
    assert(test_osg_makes == makes && did[OWN_SNAP_GLIDE_NONE] == none + 1 && own_snap_moved_by(ship) == DOCK_CONTROLLER_VTABLE);
    /* and a wreck whose owner has it in another place */
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &wreck, 4);
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &wreck, 4);
    memcpy(ship, &is_ship, 8);
    own_snap_astray_note(&elsewhere, &who);
    memcpy(ship, ship_was, 8);
    assert(own_snap_is_astray(0x31));
    own_snap_glides_make(t);
    assert(test_osg_makes == makes && did[OWN_SNAP_GLIDE_NONE] == none + 2);
    own_snap_astrays = 0;
    /* and every one without the cure */
    own_snap_dock_wrecks_want = 0;
    own_snap_glides_make(t);
    assert(test_osg_makes == makes && did[OWN_SNAP_GLIDE_NONE] == none + 3 && !did[OWN_SNAP_GLIDE_IN_DOCK]);
    /* THE CURE: it slows down here, too, once */
    own_snap_dock_wrecks_want = 1;
    own_snap_glides_make(t);
    own_snap_glides_make(t);
    assert(test_osg_makes == makes + 1 && did[OWN_SNAP_GLIDE_NONE] == none + 3 && did[OWN_SNAP_GLIDE_IN_DOCK] == 1 &&
           did[OWN_SNAP_GLIDE_WRECK] == wrecks + 1 &&
           own_snap_moved_by(ship) == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE);
    own_snap_dock_wrecks_want = -1;
    memcpy(ship + X4_OFF_COMPONENT_CREATION_MODE, &lives, 4);
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &lives, 4);
    memcpy(up, up_was, 8);
}
static void test_own_snap_glides(void) {
    static __attribute__((aligned(16))) unsigned char owners[0xc0], docks[0xc0];
    unsigned char *const ship = test_osw[5].o, *const theirs = owners, *const here = docks, *zone = NULL;
    const uintptr_t flies = (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE),
                    held = (uintptr_t)X4P(DOCK_CONTROLLER_VTABLE), steers = (uintptr_t)X4P(JOIN_NAV_VTABLE),
                    is_ship = 0x1090, is_zone = 0x1040, dock = 0x1070;
    const int zones_on = own_snap_zones_on;
    const unsigned classes = world_class_count;
    const uint64_t drifts = own_snap_drifts_taken, told = 0x31;
    const uint32_t lives = 0;
    const double since = 4735.144;
    const float speed[3] = {291.946f, 0.0f, -69.0492f}, one = 1.0f;
    const x4_component view = view_points[0];
    unsigned char was[0x208], zone_was[8];
    memcpy(was, ship, sizeof(was));
    memcpy(&zone, ship + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(zone_was, zone, 8);
    memcpy(zone, &is_zone, 8);
    memcpy(ship, &is_ship, 8);
    memcpy(ship + OWN_SNAP_DRIFT_STATE, &lives, 4);
    world_classes[world_class_count++] = (world_class_cache){is_ship, OWN_SNAP_CLASS_MOVES};
    own_snap_drive_class = test_osd_class;
    own_snap_zone_class = test_osz_class;
    own_snap_glide_make = test_osg_make;
    own_snap_glide_did = test_osg_count;
    own_snap_zones_on = 1;
    memset(owners, 0, sizeof(owners));
    memset(docks, 0x5a, sizeof(docks));
    memcpy(owners, &flies, 8);
    memcpy(docks, &held, 8);
    memcpy(owners + OWN_SNAP_DRIFT_FROM, speed, 12); /* any place */
    memcpy(owners + OWN_SNAP_DRIFT_FROM + 0x10u, &one, 4);
    memcpy(owners + OWN_SNAP_DRIFT_BEGUN, &since, 8);
    memcpy(owners + OWN_SNAP_DRIFT_SPEED, speed, 12);
    join_id_rec id = {0x601, 0x31, WORLD_KEY_SAVED, 0};
    join_pose_rec pose;
    join_tables t;
    memset(&t, 0, sizeof(t));
    memset(&pose, 0, sizeof(pose));
    t.ids = &id;
    t.nids = 1;
    /* its owner tells how it flies, in a record of its own beside a ship's, and never as a drift */
    own_snap_drive_rec out, other;
    own_snap_ix sum = {0x31, 6, 0}, mine = {0x31, 6, 0};
    memcpy(ship + JOIN_CONTROLLER, &theirs, 8);
    assert(own_snap_drives_tell(&t, &told, 1, OWN_SNAP_GLIDES, &out) == 1 && out.key == 0x31 && own_snap_is_glide(&out));
    assert(!own_snap_drives_tell(&t, &told, 1, OWN_SNAP_DRIFTS, &other));
    assert(own_snap_drives_tell(&t, NULL, 1, OWN_SNAP_SHIPS, &other) == 1 && !own_snap_is_glide(&other));
    own_snap_drives_sum(&t, &sum, 1);
    const uint64_t looks = own_snap_glides_sum(&t);
    pose.portable = 0x31;
    pose.kind = X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE;
    pose.form = 3;
    for (unsigned line = 0; line < 4; line++) {
        memcpy(&pose.xyz[(size_t)3 * line], owners + OWN_SNAP_DRIFT_FROM + (size_t)16 * line, 12);
    }
    t.pose = &pose;
    t.npose = 1;
    /* THE FAULT: here the dock's controller holds it, and nothing that was told could be written into that */
    memcpy(ship + JOIN_CONTROLLER, &here, 8);
    assert(!own_snap_drives_tell(&t, &told, 1, OWN_SNAP_GLIDES, &other) && looks && !own_snap_glides_sum(&t));
    own_snap_drifts_place(&t);
    own_snap_glide_put(ship, &out);
    assert(own_snap_moved_by(ship) == DOCK_CONTROLLER_VTABLE && test_osg_did_all(0, 0, 0));
    own_snap_glides_make(&t);
    own_snap_drives_put(&out, 1, NULL);
    own_snap_drives_sum(&t, &mine, 1);
    assert(test_osg_makes == 1 && test_osg_did_all(1, 1, 0) && !own_snap_dr.absent);
    assert(!memcmp(test_osg_alone, owners, sizeof(owners)) && mine.hash == sum.hash && own_snap_glides_sum(&t) == looks);
    /* told once more: nothing changes, and nothing is counted */
    own_snap_glides_make(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(test_osg_makes == 1 && test_osg_did_all(1, 1, 0));
    /* THE FAULT, the other half: it flies here, too, but was let out elsewhere, at another speed and moment */
    memset(test_osg_alone + OWN_SNAP_DRIFT_FROM, 0, 12);
    memset(test_osg_alone + OWN_SNAP_DRIFT_BEGUN, 0, 0x30);
    own_snap_glides_make(&t);
    own_snap_drives_put(&out, 1, NULL);
    assert(test_osg_makes == 1 && test_osg_did_all(1, 2, 0) && !memcmp(test_osg_alone, owners, sizeof(owners)));
    /* one that steers here stays as it is, and so does one that X4 gives no controller, or that lies in a dock: counted */
    memcpy(docks, &steers, 8);
    memcpy(ship + JOIN_CONTROLLER, &here, 8);
    own_snap_glides_make(&t);
    assert(test_osg_makes == 1 && test_osg_did_all(1, 2, 1));
    memcpy(docks, &held, 8);
    test_osg_refuses = 1;
    own_snap_glides_make(&t);
    test_osg_refuses = 0;
    assert(test_osg_makes == 2 && test_osg_did_all(1, 2, 2) && own_snap_moved_by(ship) == DOCK_CONTROLLER_VTABLE);
    memcpy(zone, &dock, 8);
    own_snap_glides_make(&t);
    memcpy(zone, &is_zone, 8);
    assert(test_osg_makes == 2 && test_osg_did_all(1, 2, 3));
    /* one that gains speed at its owner stays as it is, one that slows down there does so here */
    pose.kind = X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE;
    own_snap_glides_make(&t);
    assert(test_osg_makes == 2 && test_osg_did_all(1, 2, 4));
    pose.kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    own_snap_glides_make(&t);
    assert(test_osg_makes == 3 && test_osg_did_all(2, 2, 4) &&
           own_snap_moved_by(ship) == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE);
    test_osg_wreck(&t, &pose, ship, owners, docks);
    memcpy(docks, &held, 8);
    memcpy(ship + JOIN_CONTROLLER, &here, 8);
    assert(test_osg_makes == 5 && test_osg_did_all(2, 2, 4));
    /* a player's ship, what is no ship and what is not here: nothing is done, and nothing counted */
    pose.kind = X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE;
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_glides_make(&t);
    memcpy(ship + JOIN_CONTROLLER, &theirs, 8);
    assert(!own_snap_drives_tell(&t, &told, 1, OWN_SNAP_GLIDES, &other));
    view_points[0] = view;
    memcpy(ship + JOIN_CONTROLLER, &here, 8);
    pose.portable = 0x7fff;
    own_snap_glides_make(&t);
    pose.portable = 0x31;
    own_snap_zones_on = 0;
    own_snap_glides_make(&t);
    own_snap_zones_on = 1;
    assert(test_osg_makes == 5 && test_osg_did_all(2, 2, 4));
    /* held still at its owner: here, too */
    pose.kind = X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE;
    pose.form = 1;
    own_snap_glides_make(&t);
    assert(test_osg_makes == 6 && test_osg_did_all(3, 2, 4) &&
           own_snap_moved_by(ship) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    test_osg_out(ship, zone, docks);
    test_osg_in_dock(&t, &pose, ship, docks);
    /* X4's code is not here: nothing is called */
    assert(!own_snap_glide_by_x4(ship, 0x31, pose.kind, NULL));
    world_class_count = classes;
    memcpy(zone, zone_was, 8);
    memcpy(ship, was, sizeof(was));
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_drifts_taken = drifts;
    own_snap_zones_on = zones_on;
    own_snap_zone_class = own_snap_is_class;
    own_snap_drive_class = own_snap_is_class;
    own_snap_glide_make = own_snap_glide_by_x4;
    own_snap_glide_did = x4sown_glides_did;
}
/* What is being picked up as its sector is handed over (own_snap/rests_of.h): 0x31 of the walk's world, which is no ship here. */
static unsigned test_osr_bodies;
static int test_osr_is_ship;
static int test_osr_class(const unsigned char *object, unsigned klass) {
    return object == test_osw[5].o && klass == OWN_SNAP_SHIP_CLASS && test_osr_is_ship;
}
static void test_osr_where(unsigned char *thing, unsigned char *zone, float *place) {
    uintptr_t up = 0;
    memcpy(&up, thing + OWN_SNAP_PARENT_OFFSET, 8);
    assert(thing == test_osw[5].o && (uintptr_t)zone == up && place[4] == 1.0f && place[9] == 1.0f && place[14] == 1.0f);
    place[0] = 7.0f;
}
static int test_osr_body(unsigned char *thing, uint64_t key) {
    /* it holds still already: X4 makes a body where a thing is */
    assert(key == 0x31 && own_snap_moved_by(thing) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    return ++test_osr_bodies == 1; /* the second one is so far from all players that it has none */
}
static int test_osr_did(unsigned off, unsigned body, unsigned still, unsigned not) {
    return test_osg_did[OWN_SNAP_REST_OFF] == off && test_osg_did[OWN_SNAP_REST_BODY] == body &&
           test_osg_did[OWN_SNAP_REST_STILL] == still && test_osg_did[OWN_SNAP_REST_NOT] == not;
}
/* X4's own way to a body, where it calls nothing: a thing that can have none, and one that has one. */
static unsigned char test_osr_can_not(void *thing) {
    assert(thing == test_osw[5].o);
    return 0;
}
static void test_osr_body_x4(unsigned char *thing) {
    static void *list[OWN_SNAP_REST_IS_TO + 1u];
    void **const own = list;
    unsigned char was[8], bodies[8];
    list[OWN_SNAP_REST_CAN] = (void *)test_osr_can_not;
    memcpy(was, thing, 8);
    memcpy(bodies, thing + JOIN_BODY_RECORD, 8);
    memcpy(thing, &own, 8);
    memset(thing + JOIN_BODY_RECORD, 0, 8);
    assert(!own_snap_rest_body_x4(thing, 0x31));
    list[OWN_SNAP_REST_CAN] = NULL; /* it would not be asked */
    memcpy(thing + JOIN_BODY_RECORD, &own, 8);
    assert(!own_snap_rest_body_x4(thing, 0x31));
    memcpy(thing, was, 8);
    memcpy(thing + JOIN_BODY_RECORD, bodies, 8);
}
static void test_own_snap_rests(void) {
    static __attribute__((aligned(16))) unsigned char moves[0x150];
    unsigned char *const thing = test_osw[5].o, *const by = moves, *zone = NULL;
    const uintptr_t glides = (uintptr_t)X4P(X4_RVA_STOP_AND_ALIGN_CONTROLLER_VTABLE),
                    slows = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE),
                    steers = (uintptr_t)X4P(JOIN_NAV_VTABLE), is_thing = 0x1090, is_zone = 0x1040, is_ship = 0x1050;
    const uint64_t all[3] = {own_snap_runtime(0x31), 0x7ffff, 0};
    const int zones_on = own_snap_zones_on;
    const unsigned classes = world_class_count;
    const float one = 1.0f;
    unsigned char was[0x208], zone_was[8];
    join_pose_rec pose;
    join_tables t;
    memcpy(was, thing, sizeof(was));
    memcpy(&zone, thing + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(zone_was, zone, 8);
    memcpy(zone, &is_zone, 8);
    memcpy(thing, &is_thing, 8);
    world_classes[world_class_count++] = (world_class_cache){is_thing, OWN_SNAP_CLASS_MOVES};
    memset(moves, 0, sizeof(moves));
    memcpy(moves, &glides, 8);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    own_snap_drive_class = test_osr_class;
    own_snap_zone_class = test_osz_class;
    own_snap_glide_make = test_osg_make;
    own_snap_glide_did = test_osg_count;
    own_snap_rest_where = test_osr_where;
    own_snap_rest_body = test_osr_body;
    own_snap_zones_on = 1;
    memset(test_osg_did, 0, sizeof(test_osg_did));
    test_osg_makes = 0;
    assert(all[0]);
    test_osr_body_x4(thing);
    /* THE FAULT (near26-stay, 929): the rock glides to its miner at its owner alone, and nobody comes for it any more */
    assert(own_snap_rests(all, 3) == 1 && own_snap_moved_by(thing) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    assert(test_osr_did(1, 1, 0, 0) && test_osr_bodies == 1);
    /* it holds still now, and nothing is done; another one gets no body, for nobody is near */
    assert(!own_snap_rests(all, 3) && test_osg_makes == 1);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    assert(own_snap_rests(all, 3) == 1 && test_osr_did(2, 1, 0, 0) && test_osr_bodies == 2);
    /* one that hangs in its ship already, and one X4 has no controller for: counted */
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    memcpy(zone, &is_ship, 8);
    assert(own_snap_rests(all, 3) == 1 && test_osr_did(2, 1, 0, 1) && test_osg_makes == 2);
    memcpy(zone, &is_zone, 8);
    test_osg_refuses = 1;
    assert(own_snap_rests(all, 3) == 1 && test_osr_did(2, 1, 0, 2) && test_osr_bodies == 2);
    test_osg_refuses = 0;
    /* on the other PC it is told as one that holds still, and does so whatever moved it */
    memset(&t, 0, sizeof(t));
    memset(&pose, 0, sizeof(pose));
    pose.portable = 0x31;
    pose.kind = X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE;
    pose.form = 1;
    memcpy(&pose.xyz[3], &one, 4);
    t.pose = &pose;
    t.npose = 1;
    own_snap_glides_make(&t);
    assert(test_osr_did(2, 1, 1, 2) && own_snap_moved_by(thing) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    own_snap_glides_make(&t);
    assert(test_osr_did(2, 1, 1, 2));
    memcpy(moves, &slows, 8);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    own_snap_glides_make(&t);
    assert(test_osr_did(2, 1, 2, 2) && test_osg_did_all(0, 0, 0));
    /* one that is steered, one that drifts at its owner, too, and one in a session without zones told stay as they are */
    memcpy(moves, &steers, 8);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    own_snap_glides_make(&t);
    memcpy(moves, &glides, 8);
    pose.kind = X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE;
    own_snap_glides_make(&t);
    own_snap_zones_on = 0;
    pose.kind = X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE;
    own_snap_glides_make(&t);
    assert(!own_snap_rests(all, 3));
    own_snap_zones_on = 1;
    /* a ship is done as glides_of.h has it, and not here */
    test_osr_is_ship = 1;
    own_snap_rest_put(thing, &pose, NULL);
    test_osr_is_ship = 0;
    own_snap_rest_put(NULL, &pose, NULL);
    assert(test_osr_did(2, 1, 2, 2) && test_osg_did_all(0, 0, 0));
    /* THE FAULT (try13-crew-02993a, 13,555): the turn was read while the cube hung still in the ship that had pressed it, and
     * goes in when it was thrown out: it has no zone for it, and where it holds still is told in the frame of the ship. So it
     * drifts on, and so does one that was told in another zone. One that was told in this zone holds still. */
    const own_snap_zone_rec there[2] = {{0x41, 0x30}, {0x31, 0x40}}, here = {0x31, 0x30};
    memcpy(moves, &slows, 8);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    own_snap_rest_turn(22, (const unsigned char *)there, 0, 1);
    own_snap_glides_make(&t);
    assert(test_osg_did[OWN_SNAP_REST_INSIDE] == 1 && test_osr_did(2, 1, 2, 2));
    own_snap_rest_turn(22, (const unsigned char *)there, 2, 1);
    own_snap_glides_make(&t);
    assert(test_osg_did[OWN_SNAP_REST_INSIDE] == 2 && test_osr_did(2, 1, 2, 2) &&
           own_snap_moved_by(thing) == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE);
    own_snap_rest_turn(22, (const unsigned char *)&here, 1, 1);
    own_snap_glides_make(&t);
    assert(test_osr_did(2, 1, 3, 2) && own_snap_moved_by(thing) == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    memcpy(thing + JOIN_CONTROLLER, &by, 8);
    own_snap_rest_turn(22, NULL, 0, 1);
    own_snap_rest_inside_want = 0; /* the switch: as before */
    own_snap_glides_make(&t);
    assert(test_osg_did[OWN_SNAP_REST_INSIDE] == 2 && test_osr_did(2, 1, 4, 2));
    own_snap_rest_inside_want = 1;
    /* in a turn in parts the first one has the zones of all: a later one asks those, also when a whole piece came between, with
     * its own, or a turn of another PC; behind the last part nothing is left of them, and a part whose first one is not known,
     * or is another sector's, lets the thing hold still */
    static const struct {
        uint32_t slot;
        uint64_t sector;
        int begins, more, is_part, zones, is_inside;
    } parts[] = {{2, 22, 1, 1, 1, 1, 0}, {2, 22, 0, 1, 1, 0, 0}, {2, 23, 0, 0, 0, 0, 1}, {3, 24, 1, 1, 1, 0, 1},
                 {2, 22, 0, 1, 1, 0, 0}, {3, 24, 0, 1, 1, 0, 1}, {3, 25, 0, 1, 1, 0, 0}, {3, 24, 0, 0, 1, 0, 1},
                 {3, 24, 0, 0, 1, 0, 0}, {2, 22, 0, 0, 1, 0, 0}, {2, 22, 1, 0, 1, 0, 1}, {2, 22, 0, 0, 1, 0, 0}};
    for (size_t i = 0; i < sizeof(parts) / sizeof(parts[0]); i++) {
        const unsigned inside = test_osg_did[OWN_SNAP_REST_INSIDE], still = test_osg_did[OWN_SNAP_REST_STILL];
        memcpy(thing + JOIN_CONTROLLER, &by, 8);
        if (parts[i].is_part) {
            own_snap_rest_part(parts[i].slot, parts[i].begins, parts[i].more);
        }
        own_snap_rest_turn(parts[i].sector, parts[i].zones ? (const unsigned char *)&here : NULL, (uint32_t)parts[i].zones,
                           parts[i].begins);
        own_snap_glides_make(&t);
        own_snap_rest_turn_end();
        if (parts[i].is_part) {
            own_snap_rest_part_end(parts[i].more);
        }
        assert(test_osg_did[OWN_SNAP_REST_INSIDE] == inside + (unsigned)parts[i].is_inside);
        assert(test_osg_did[OWN_SNAP_REST_STILL] == still + (unsigned)!parts[i].is_inside);
    }
    own_snap_rest_forget();
    assert(!own_snap_rest_kept[2].records && !own_snap_rest_now && !own_snap_rest_told.on);
    own_snap_rest_inside_want = -1;
    world_class_count = classes;
    memcpy(zone, zone_was, 8);
    memcpy(thing, was, sizeof(was));
    own_snap_zones_on = zones_on;
    own_snap_zone_class = own_snap_is_class;
    own_snap_drive_class = own_snap_is_class;
    own_snap_glide_make = own_snap_glide_by_x4;
    own_snap_glide_did = x4sown_glides_did;
    own_snap_rest_where = own_snap_rest_where_x4;
    own_snap_rest_body = own_snap_rest_body_x4;
}
/* The way a model keeps that flies a spline (own_snap/bends_of.h): the ship 0x31 of the walk's world has such a model, and its
 * owner told two pieces of a way. */
static __attribute__((aligned(16))) unsigned char test_osb_wheel[0xc0], test_osb_agent[0x1000], test_osb_model[0x500];
static unsigned test_osb_emptied;
static int test_osb_empty(unsigned char *model) {
    assert(model == test_osb_model);
    return ++test_osb_emptied != 4; /* the fourth: these are not X4's functions */
}
static int32_t test_osb_pilots_on;
static int32_t test_osb_pilots(void) {
    return test_osb_pilots_on;
}
static void test_osb_told(join_tables *told, join_splm_rec *way, join_splme_rec *piece, join_spline_rec *bend) {
    static const uint64_t whose[4] = {1, 0x31, 0x31, 0x7fff}; /* the first and the last are not here */
    memset(told, 0, sizeof(*told));
    memset(way, 0, 3 * sizeof(*way));
    memset(piece, 0, 4 * sizeof(*piece));
    memset(bend, 0, 2 * sizeof(*bend));
    way[0].portable = 1;
    way[1].portable = 0x31;
    way[2].portable = 0x7fff;
    way[0].entries[0] = way[2].entries[0] = 1;
    way[1].entries[0] = 2;
    way[1].flags = JOIN_SPLM_REQUESTS;
    way[1].requests = 1;
    for (uint32_t i = 0; i < 4; i++) {
        piece[i].portable = whose[i];
        piece[i].index = i == 2;
        piece[i].entry[0x10] = (unsigned char)(i + 1u);
    }
    bend[0].portable = 1;
    bend[1].portable = 0x31;
    told->splm = way;
    told->splme = piece;
    told->splmseg = bend;
    told->nsplm = 3;
    told->nsplme = 4;
    told->nsplmseg = 2;
}
static void test_own_snap_bends(void) {
    unsigned char *const ship = test_osw[5].o, *const wheel = test_osb_wheel, *const agent = test_osb_agent,
                         *const model = test_osb_model;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_NAV_VTABLE), spline = (uintptr_t)X4P(JOIN_SPLINE_VTABLE),
                    linear = (uintptr_t)X4P(JOIN_FLIGHT_LINEAR);
    const int zones_on = own_snap_zones_on;
    const x4_component view = view_points[0];
    unsigned char was[8];
    join_tables told, t;
    join_splm_rec way[3];
    join_splme_rec piece[4];
    join_spline_rec bend[2];
    own_snap_bends_had had;
    char row[256] = "row";
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    memcpy(ship + JOIN_CONTROLLER, &wheel, 8);
    memcpy(test_osb_wheel, &steers, 8);
    memcpy(test_osb_wheel + 0x40, &agent, 8);
    memcpy(test_osb_agent + JOIN_AGENT_MODEL, &model, 8);
    memcpy(test_osb_model, &spline, 8);
    own_snap_bends_empty = test_osb_empty;
    own_snap_zones_on = 1;
    memset(&t, 0, sizeof(t));
    /* THE FAULT: its owner's model had a way of two pieces, and here was another one, or none. Only what is here is left */
    test_osb_told(&told, way, piece, bend);
    own_snap_bends_take(&told, &t, &had, 1);
    assert(test_osb_emptied == 1 && had.other == 1 && had.asked == 1 && !had.refused && had.sum);
    assert(t.nsplm == 1 && t.splm[0].portable == 0x31 && t.nsplme == 2 && t.splme[0].entry[0x10] == 2 &&
           t.splme[1].entry[0x10] == 3 && t.nsplmseg == 1 && t.splmseg[0].portable == 0x31);
    /* the row says it of this ship alone */
    own_snap_bends_row(&t, 0x7fff, row, sizeof(row));
    assert(!strcmp(row, "row"));
    own_snap_bends_row(&t, 0x31, row, sizeof(row));
    assert(!strncmp(row, "row way=", 8) && strlen(row) == 8 + 2 * (JOIN_SPLM_BYTES / 64u) + strlen("/2.0/1/ffff") &&
           strstr(row, "/2.0/1/"));
    /* the number is of all that was told, whatever is here */
    const uint64_t sum = had.sum;
    memcpy(test_osb_model, &linear, 8);
    test_osb_told(&told, way, piece, bend);
    own_snap_bends_take(&told, &t, &had, 1);
    assert(test_osb_emptied == 1 && had.sum == sum && !had.other && !had.refused && !t.nsplm && !t.nsplme && !t.nsplmseg);
    memcpy(test_osb_model, &spline, 8);
    /* a way the join cannot hold stays as it is on every PC, and so does a player's in a sector's turn, or with the switch off */
    test_osb_told(&told, way, piece, bend);
    way[1].flags = JOIN_SPLM_UNCARRIED;
    own_snap_bends_take(&told, &t, &had, 1);
    assert(test_osb_emptied == 1 && !had.refused && !t.nsplm);
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_bends_pilots = test_osb_pilots;
    for (test_osb_pilots_on = 0; test_osb_pilots_on < 2; test_osb_pilots_on++) {
        test_osb_told(&told, way, piece, bend);
        own_snap_bends_take(&told, &t, &had, !test_osb_pilots_on);
        assert(test_osb_emptied == 1 && !had.refused && !t.nsplm);
    }
    /* THE FAULT of the public server, 15,763: player 3 flew by autopilot, their ship was put twice, and its way stayed another
     * one on each PC */
    test_osb_pilots_on = 1;
    test_osb_told(&told, way, piece, bend);
    own_snap_bends_take(&told, &t, &had, 1);
    assert(test_osb_emptied == 2 && had.other == 1 && !had.refused && t.nsplm == 1 && t.splm[0].portable == 0x31);
    test_osb_emptied = 1;
    view_points[0] = view;
    /* one after the other; and where they could not be emptied nothing is written over what is there */
    for (unsigned i = 2; i < 5; i++) {
        test_osb_told(&told, way, piece, bend);
        own_snap_bends_take(&told, &t, &had, 1);
        assert(test_osb_emptied == i && had.refused == (i == 4) && t.nsplm == (i != 4) && had.other == (i != 4));
    }
    own_snap_zones_on = 0;
    test_osb_told(&told, way, piece, bend);
    own_snap_bends_take(&told, &t, &had, 1);
    assert(test_osb_emptied == 4 && !t.nsplm && !had.sum);
    own_snap_zones_on = zones_on;
    own_snap_bends_empty = own_snap_bends_x4;
    /* THE FAULT of lays73-near-c: no look compared the way. A model the join cannot hold has no number, any other one has, and
     * another one with another place for its last route (its first number, +0x450) or another brake (+0xd4) */
    const uintptr_t composite = (uintptr_t)X4P(JOIN_FLIGHT_SPLINE_VT);
    const float aside = 24.0f;
    join_nav_rec nav[2];
    memset(nav, 0, sizeof(nav));
    nav[0].portable = 0x31;
    nav[1].portable = 0x7fff; /* not here */
    memset(&t, 0, sizeof(t));
    t.nav = nav;
    t.nnav = 2;
    assert(!own_snap_bends_look(&t));
    memcpy(test_osb_model + 0x158, &composite, 8);
    memcpy(test_osb_model + 0x1a8, &composite, 8);
    const uint64_t look = own_snap_bends_look(&t);
    assert(look && look == own_snap_bends_look(&t));
    memcpy(test_osb_model + OWN_SNAP_BENDS_TO, &aside, 4);
    const uint64_t to = own_snap_bends_look(&t);
    assert(to && to != look);
    memset(test_osb_model + OWN_SNAP_BENDS_TO, 0, 4);
    memcpy(test_osb_model + 0xd4, &aside, 4);
    assert(own_snap_bends_look(&t) && own_snap_bends_look(&t) != look);
    memset(test_osb_model + 0xd4, 0, 4);
    assert(own_snap_bends_look(&t) == look);
    /* a player's has the same one, with the switch off none; nor has one that flies no spline */
    view_points[0] = x4_component_from_pointer(ship);
    assert(own_snap_bends_look(&t) == look);
    test_osb_pilots_on = 0;
    assert(!own_snap_bends_look(&t));
    own_snap_bends_pilots = x4sown_bends_pilots;
    view_points[0] = view;
    memcpy(test_osb_model, &linear, 8);
    assert(!own_snap_bends_look(&t));
    /* a test's help lays the second piece of a way aside, by the middle of each of its bends, and neither the first piece nor a
     * way that has only that one */
    static float bends[3][JOIN_FLIGHT_SEGMENT / 4];
    memset(bends, 0, sizeof(bends));
    bends[2][0] = -36000.0f;
    bends[2][4] = 7.0f;
    const uintptr_t from[2] = {(uintptr_t)bends[0], (uintptr_t)bends[1]}, first_way[5] = {0, 0, from[0], from[1], from[1]},
                    second_way[5] = {0, 0, from[1], from[1] + 2 * JOIN_FLIGHT_SEGMENT, from[1] + 2 * JOIN_FLIGHT_SEGMENT},
                    first_piece[2] = {(uintptr_t)first_way, 0}, second_piece[2] = {(uintptr_t)second_way, 0},
                    blocks[4] = {(uintptr_t)second_piece, 0, 0, (uintptr_t)first_piece}; /* they begin with the last place */
    uint64_t list[5] = {0, (uintptr_t)blocks, 4, 3, 1};
    memcpy(test_osb_model, &spline, 8);
    assert(!own_snap_bends_shift(0x31, 0)); /* no way at all */
    memcpy(test_osb_model + X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_DEQUES, list, sizeof(list));
    assert(!own_snap_bends_shift(0x31, 1));
    list[4] = 2;
    memcpy(test_osb_model + X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_DEQUES, list, sizeof(list));
    assert(!own_snap_bends_shift(0x7fff, 1) && own_snap_bends_shift(0x31, 1) == 1);
    assert(!bends[0][0] && bends[1][0] == 0.03125f && bends[2][0] == -35999.96875f && bends[2][4] == 7.0f && !bends[2][1]);
    /* or the whole way, with the piece it flies on */
    assert(own_snap_bends_shift(0x31, 0) == 1 && bends[0][0] == 0.03125f && bends[1][0] == 0.0625f && !bends[0][1]);
    /* a piece's own bytes count, up to its two marks; what X4 leaves unset behind them does not */
    const uint64_t pieces = own_snap_bends_sum(piece, 2, bend, 1);
    memset(piece[1].entry + OWN_SNAP_BENDS_SET, 0xcd, sizeof(piece[1].entry) - OWN_SNAP_BENDS_SET);
    assert(own_snap_bends_sum(piece, 2, bend, 1) == pieces);
    piece[1].entry[OWN_SNAP_BENDS_SET - 1u] = 1;
    assert(own_snap_bends_sum(piece, 2, bend, 1) != pieces);
    /* as it was: test_own_snap_parts.h flies a ship by this agent, too, and nobody can read one whose model has no table */
    memset(test_osb_model, 0, sizeof(test_osb_model));
    memcpy(test_osb_model, &spline, 8);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
}
/* What a ship keeps of those around it (own_snap/anew_of.h). */
static __attribute__((aligned(16))) unsigned char test_osa_agent[0x1000], test_osa_model[0x480], test_osa_way[0x60];
static uintptr_t test_osa_list[2] = {1, 0};
static unsigned test_osa_backs;
static void *test_osa_release(void *list, uintptr_t head, uintptr_t *slot) {
    assert(list == test_osa_list && head == 1 && *slot == (uintptr_t)test_osa_way);
    test_osa_backs++;
    return NULL;
}
static unsigned test_osa_called;
static int test_osa_call_back(unsigned char *model) {
    assert(model == test_osa_model);
    return ++test_osa_called == 1; /* the second time: this is not X4's function */
}
/* The solver of a player's controller (own_snap/solvers_of.h): the ship 0x31 of the walk's world has such a controller. */
static void test_own_snap_solver(void) {
    unsigned char *const ship = test_osw[5].o, *const controller = tpcsv_ctl[1], *const agent = test_osb_agent;
    unsigned char *const solver = controller + JOIN_PCSV_AT;
    const uintptr_t kind = (uintptr_t)X4P(PSLOT_VTABLE);
    const x4_component view = view_points[0];
    const uint32_t reads = 1, writes = 0;
    static join_param_rec param;
    unsigned char was[8], selectors[2][4];
    uint64_t key = 0x31;
    own_snap_diff d;
    join_tables s;
    join_buf out = {0};
    char row[256] = "row", other[256] = "row";
    memset(&d, 0, sizeof(d));
    memset(&s, 0, sizeof(s));
    memset(&param, 0, sizeof(param));
    memset(controller, 0, sizeof(tpcsv_ctl[1]));
    memcpy(controller, &kind, 8);
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    memcpy(ship + JOIN_CONTROLLER, &controller, 8);
    solver[0x10] = 7;
    join_pcsv_capn = 0;
    assert(join_capture_pcsv(&s, controller, key) && s.npcsv == 1);
    s.version = JOIN_PACKAGE_VERSION;
    d.w = &key;
    d.nw = 1;
    assert(own_snap_cut(&s, &d, &out));
    /* THE FAULT: with the join's switch off, as in every game nobody can join, it was told and not written */
    for (int is_on = 0; is_on < 2; is_on++) {
        solver[0x10] = 9;
        join_pcsv_on = is_on;
        assert(own_snap_ship_set(out.data, out.size) == 0 && solver[0x10] == 7 && join_pcsv_on == is_on);
    }
    join_pcsv_on = 0;
    free(out.data);
    /* what its autopilot had before is said of a player's ship alone */
    memcpy(controller + 0x40, &agent, 8);
    memcpy(selectors[0], X4P(JOIN_PARAM_READ_INDEX), 4);
    memcpy(selectors[1], X4P(JOIN_PARAM_WRITE_INDEX), 4);
    memcpy(X4P(JOIN_PARAM_READ_INDEX), &reads, 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), &writes, 4);
    param.portable = key;
    s.param = &param;
    s.nparam = 1;
    own_snap_had_put(&s, row, sizeof(row));
    assert(!strcmp(row, "row"));
    view_points[0] = x4_component_from_pointer(ship);
    own_snap_had_put(&s, row, sizeof(row));
    assert(!strncmp(row, "row ship=31 had=", 16) && strstr(row, " due=") &&
           strlen(row) == strlen("row ship=31 had= due=") + JOIN_PARAM_ROLES * JOIN_PARAM_SLOT / 8u + 14u);
    agent[JOIN_PARAM_OWN + JOIN_PARAM_TIME] ^= 1; /* when they were worked out */
    own_snap_had_put(&s, other, sizeof(other));
    assert(strcmp(row, other) && strlen(row) == strlen(other));
    agent[JOIN_PARAM_OWN + JOIN_PARAM_TIME] ^= 1;
    memcpy(X4P(JOIN_PARAM_READ_INDEX), selectors[0], 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), selectors[1], 4);
    view_points[0] = view;
    memcpy(ship + JOIN_CONTROLLER, was, 8);
    free(s.pcsv);
}
/* What a ship can fly is worked out once more behind its crossing (own_snap/powers_of.h): the ship 0x31 of the walk's world. X4's
 * function is a stand-in that writes one number, and the place in the highway X4 leaves as it was. */
static float test_osv_speeds;
static int test_osv_works = 1;
static int test_osv_make(unsigned char *controller, unsigned char *slot) {
    const double now = 8.5;
    unsigned char *agent = NULL;
    memcpy(&agent, controller + 0x40, 8);
    assert(slot == agent + JOIN_PARAM_STRIDE); /* the slot X4 writes into */
    memcpy(slot, &test_osv_speeds, 4);
    memcpy(slot + JOIN_PARAM_TIME, &now, 8);
    return test_osv_works;
}
/* A ship is otherwise in its autopilot's solver alone: the row says in which part, what it keeps of a curve, and which word is
 * marked that nobody knows. */
static int test_osl_mapped(uint64_t q) {
    return q == 0x1f234567000ull;
}
static void test_own_snap_solver_row(void) {
    static uint64_t solver[JOIN_SOLVER_BYTES / 8u];
    static join_solver_rec told;
    unsigned char *const agent = test_osb_agent;
    const uint64_t *const at = solver;
    int (*const mapped)(uint64_t) = join_mapped;
    unsigned char was[8];
    char row[256] = "row", again[256] = "row";
    join_tables t;
    memset(&t, 0, sizeof(t));
    memcpy(was, agent + JOIN_AGENT_SOLVER, 8);
    memcpy(agent + JOIN_AGENT_SOLVER, &at, 8);
    memset(solver, 0, sizeof(solver));
    solver[0x1750 / 8] = 0x1f234567000ull; /* the curve is there */
    solver[0x1758 / 8] = 0x1f299990010ull; /* and that one no more */
    solver[0x8e98 / 8] = 0x1f234567000ull; /* a number that looks like it */
    solver[0x18f50 / 8] = 0x1f234567000ull; /* in no list, and where X4 keeps other things than numbers */
    join_mapped = test_osl_mapped;
    memset(&told, 0, sizeof(told));
    told.portable = 0x31;
    told.kind = JOIN_STEER_VTABLE;
    assert(join_solver_fill(&told, (const unsigned char *)solver));
    t.solver = &told;
    t.nsolver = 1;
    own_snap_solver_row(&t, 0x7fff, agent, row, sizeof(row));
    assert(!strcmp(row, "row"));
    own_snap_solver_row(&t, 0x31, agent, row, sizeof(row));
    assert(!strncmp(row, "row solver=", 11));
#ifndef X4MP_RUST_JOIN_WORLD
    char end[64];
    snprintf(end, sizeof(end), " curve=mg000000/%x stray=18f50", JOIN_STEER_VTABLE);
    assert(strlen(row) == 11 + 60 + strlen(end) && !strcmp(row + 71, end));
#endif
    told.data[0x18f58] ^= 1; /* the last word, in the last part */
    own_snap_solver_row(&t, 0x31, agent, again, sizeof(again));
    assert(!strncmp(row, again, 69) && strncmp(row, again, 71));
    join_mapped = mapped;
    memcpy(agent + JOIN_AGENT_SOLVER, was, 8);
}
static void test_own_snap_powers(void) {
    unsigned char *const ship = test_osw[5].o, *const wheel = test_osb_wheel, *const agent = test_osb_agent;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_NAV_VTABLE);
    const uint32_t reads = 0, writes = 1;
    const float slow = 0.0f, fast = 20.0f;
    unsigned char was[8], front[2][8], selectors[2][4], kept[JOIN_PARAM_OWN + JOIN_PARAM_SPAN];
    uint64_t one[2], two[2], again[2];
    char row[64] = "row";
    memcpy(kept, agent, sizeof(kept));
    memcpy(front[0], wheel, 8);
    memcpy(front[1], wheel + 0x40, 8);
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    memcpy(selectors[0], X4P(JOIN_PARAM_READ_INDEX), 4);
    memcpy(selectors[1], X4P(JOIN_PARAM_WRITE_INDEX), 4);
    memcpy(X4P(JOIN_PARAM_READ_INDEX), &reads, 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), &writes, 4);
    memcpy(wheel, &steers, 8);
    memcpy(wheel + 0x40, &agent, 8);
    memcpy(ship + JOIN_CONTROLLER, &wheel, 8);
    memset(agent, 0, sizeof(kept));
    own_snap_powers_make = test_osv_make;
    test_osv_speeds = fast;
    /* THE FAULT: the ship was put alike on both PCs, and on this one what it can fly was worked out at another speed */
    memcpy(agent + JOIN_PARAM_OWN, &slow, 4);
    memcpy(agent + JOIN_PARAM_OWN + 0x44, &fast, 4); /* and this is X4's own business */
    assert(own_snap_ship_powers(0x601, one) == 1 && own_snap_powers_were.key == 0x31);
    for (unsigned role = 0; role < 3; role++) {
        assert(!memcmp(agent + role * JOIN_PARAM_STRIDE, &fast, 4));
    }
    own_snap_powers_row(0x41, row, sizeof(row));
    assert(!strcmp(row, "row"));
    own_snap_powers_row(0x31, row, sizeof(row));
    assert(!strcmp(row, "row anew=000011"));
    /* on the other it was that already: nothing changes, and what comes out is the same number */
    assert(own_snap_ship_powers(0x601, two) == 0 && two[0] == two[1] && two[1] == one[1] && one[0] != one[1]);
    row[3] = 0;
    own_snap_powers_row(0x31, row, sizeof(row));
    assert(!strcmp(row, "row"));
    /* the place X4 reads has it already, and what the autopilot goes by does not: that is put all the same */
    memcpy(agent + JOIN_PARAM_OWN, &slow, 4);
    assert(own_snap_ship_powers(0x601, two) == 1 && two[1] == one[1] && two[0] != two[1]);
    assert(!memcmp(agent + JOIN_PARAM_OWN, &fast, 4));
    /* it cannot be done; nothing steers it; it is not here */
    test_osv_works = 0;
    assert(own_snap_ship_powers(0x601, again) == -2 && !again[0] && !again[1]);
    test_osv_works = 1;
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), &reads, 4);
    assert(own_snap_ship_powers(0x601, again) == -2);
    memset(ship + JOIN_CONTROLLER, 0, 8);
    assert(own_snap_ship_powers(0x601, again) == -1 && own_snap_ship_powers(0x777, again) == -1);
    own_snap_powers_make = own_snap_powers_x4;
    memcpy(X4P(JOIN_PARAM_READ_INDEX), selectors[0], 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), selectors[1], 4);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
    memcpy(wheel, front[0], 8);
    memcpy(wheel + 0x40, front[1], 8);
    memcpy(agent, kept, sizeof(kept));
}
/* The same for the solver of an autopilot the ship's owner has none of. */
static unsigned test_oss_called;
static int test_oss_end(unsigned char *agent) {
    assert(agent == test_osb_agent);
    if (++test_oss_called == 1) {
        return 0; /* this is not X4's function: it stays */
    }
    memset(agent + JOIN_AGENT_SOLVER, 0, 8);
    return 1;
}
static void test_own_snap_solver_ends(void) {
    static join_agent_rec agents[2];
    static join_solver_rec solver;
    static unsigned char block[0x20];
    unsigned char *const ship = test_osw[5].o, *const wheel = test_osb_wheel, *const agent = test_osb_agent;
    unsigned char *const own = block, *is = NULL;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_NAV_VTABLE);
    unsigned char was[8], pilot[8], had[8];
    int (*const end)(unsigned char *) = own_snap_solver_end;
    join_tables s;
    memset(&s, 0, sizeof(s));
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    memcpy(pilot, wheel + 0x40, 8);
    memcpy(had, agent + JOIN_AGENT_SOLVER, 8);
    memcpy(ship + JOIN_CONTROLLER, &wheel, 8);
    memcpy(wheel, &steers, 8);
    memcpy(wheel + 0x40, &agent, 8);
    memcpy(agent + JOIN_AGENT_SOLVER, &own, 8);
    assert(join_nav_agent(ship) == agent);
    agents[0].portable = 0x31;
    agents[1].portable = 0x7777; /* nobody here has this ship */
    solver.portable = 0x31;
    s.agent = agents;
    s.nagent = 2;
    s.solver = &solver;
    own_snap_solver_end = test_oss_end;
    test_oss_called = 0;
    s.nsolver = 1; /* its owner has one: it was written, and stays */
    own_snap_solvers_end(&s);
    assert(test_oss_called == 0);
    s.nsolver = 0; /* THE FAULT: its owner has none */
    own_snap_solvers_end(&s);
    assert(test_oss_called == 1 && join_read(agent + JOIN_AGENT_SOLVER, &is, 8) && is == own);
    own_snap_solvers_end(&s);
    assert(test_oss_called == 2 && join_read(agent + JOIN_AGENT_SOLVER, &is, 8) && !is);
    own_snap_solvers_end(&s); /* and none is left to go */
    assert(test_oss_called == 2);
    own_snap_solver_end = end;
    memcpy(agent + JOIN_AGENT_SOLVER, had, 8);
    memcpy(wheel + 0x40, pilot, 8);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
}
/* Where a player's ship is and how fast, for its autopilot (own_snap/solvers_of.h): the ship 0x31 of the walk's world has a player's
 * controller. A crossing tells both banks and every PC takes them in, each into the one it reads or writes; no turn has them. */
static void test_own_snap_helms(void) {
    unsigned char *const ship = test_osw[5].o, *const controller = tpcsv_ctl[1], *const agent = test_osb_agent;
    const uintptr_t kind = (uintptr_t)X4P(PSLOT_VTABLE);
    const uint32_t reads = 1, writes = 0, was_here = 0x40400000u;
    unsigned char *const read = agent + 0xad0 + WORLD_NAV_BANK_BYTES, *const write = agent + 0xad0;
    unsigned char was[8], selectors[2][4];
    static unsigned char banks[2u * WORLD_NAV_BANK_BYTES + 0x20u];
    join_pbnk_rec told = {.portable = 0x31};
    uint64_t key = 0x31;
    own_snap_diff d;
    join_tables s, back, named;
    join_buf out = {0};
    const char *why = NULL;
    memset(&d, 0, sizeof(d));
    memset(&s, 0, sizeof(s));
    memset(controller, 0, sizeof(tpcsv_ctl[1]));
    memcpy(controller, &kind, 8);
    memcpy(controller + 0x40, &agent, 8);
    memcpy(was, ship + JOIN_CONTROLLER, 8);
    memcpy(ship + JOIN_CONTROLLER, &controller, 8);
    memcpy(banks, agent + 0xad0, sizeof(banks));
    memcpy(selectors[0], X4P(JOIN_PARAM_READ_INDEX), 4);
    memcpy(selectors[1], X4P(JOIN_PARAM_WRITE_INDEX), 4);
    memcpy(X4P(JOIN_PARAM_READ_INDEX), &reads, 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), &writes, 4);
    told.bank[0].xyz[12] = 0x43000000u; /* how fast it is, in the bank the last pass read, */
    told.bank[1].xyz[12] = 0x43010000u; /* and in the other */
    told.bank[0].ref[0] = 0x23;
    s.pbnk = &told;
    s.npbnk = 1;
    s.version = JOIN_PACKAGE_VERSION;
    d.w = &key;
    d.nw = 1;
    assert(own_snap_cut(&s, &d, &out) && join_package_parse(out.data, out.size, &back, &why) && back.npbnk == 1);
    /* what its banks name is among the things a state names */
    const join_tables *const named_was = own_snap_named;
    memset(&named, 0, sizeof(named));
    own_snap_named = &back;
    assert(own_snap_named_ids(&named));
    int has_space = own_snap_runtime(0x23) == 0;
    for (uint32_t i = 0; i < named.nids; i++) {
        has_space |= named.ids[i].portable == 0x23;
    }
    assert(has_space);
    own_snap_named = named_was;
    free(named.ids);
    /* THE FAULT: this PC went on from its own */
    memcpy(read + 0x40, &was_here, 4);
    memcpy(write + 0x40, &was_here, 4);
    assert(own_snap_ship_set(out.data, out.size) >= 0);
    assert(!memcmp(read + 0x40, &told.bank[0].xyz[12], 4) && !memcmp(write + 0x40, &told.bank[1].xyz[12], 4));
    /* a turn says nothing of them */
    own_snap_flown_out(&back);
    assert(back.npbnk == 0);
    join_tables_free(&back);
    free(out.data);
    memcpy(agent + 0xad0, banks, sizeof(banks));
    memcpy(X4P(JOIN_PARAM_READ_INDEX), selectors[0], 4);
    memcpy(X4P(JOIN_PARAM_WRITE_INDEX), selectors[1], 4);
    memcpy(ship + JOIN_CONTROLLER, was, 8);
}
/* THE FAULT, turns309-0584: a player's suit drifted under parked controls, its solver was alike on both PCs, and it lay five last
 * digits elsewhere in the bank X4 takes it from. No part of a look said so. The number names the ship, too, and the bank the
 * next pass writes is not in it. */
static void test_own_snap_helms_look(void) {
    join_pbnk_rec one[2] = {{.portable = 0x31}, {.portable = 0x41}}, other[2];
    join_tables s;
    memset(&s, 0, sizeof(s));
    assert(!own_snap_sum_helms(&s));
    one[0].bank[0].xyz[2] = 0xc6c76282u;
    one[1].bank[0].xyz[2] = 0x43000000u;
    memcpy(other, one, sizeof(other));
    s.pbnk = one;
    s.npbnk = 2;
    const uint64_t read = own_snap_helms_read, here = own_snap_sum_helms(&s);
    s.pbnk = other;
    assert(here && own_snap_sum_helms(&s) == here && own_snap_helms_read == read + 4);
    other[0].bank[1].xyz[2] = 0xc6c76281u; /* the other bank */
    assert(own_snap_sum_helms(&s) == here);
    other[0].bank[0].xyz[2] = 0xc6c7627du;
    assert(own_snap_sum_helms(&s) != here);
    other[0].bank[0].xyz[2] = one[0].bank[0].xyz[2];
    other[0].bank[0].xyz[17] = 1; /* the last word of how it turns */
    assert(own_snap_sum_helms(&s) != here);
    other[0].bank[0].xyz[17] = 0;
    other[1].portable = 0x31; /* two ships in each other's place */
    other[0].portable = 0x41;
    assert(own_snap_sum_helms(&s) != here);
}
/* Two PCs have the same solver of a player's ship, and one has a pad in hand: a look finds them alike, and any other byte not. */
static void test_own_snap_pads(void) {
    static join_solver_rec one, other;
    join_tables s;
    memset(&s, 0, sizeof(s));
    memset(&one, 0, sizeof(one));
    one.data[OWN_SNAP_SOLVER_PAD + 1] = 7;
    other = one;
    other.data[OWN_SNAP_SOLVER_PAD] = 1;
    s.pcsv = &other;
    s.npcsv = 1;
    assert(memcmp(&one, &other, sizeof(one)));
    own_snap_pads_out(&s);
    assert(!memcmp(&one, &other, sizeof(one)));
    other.data[OWN_SNAP_SOLVER_PAD + 1] = 8;
    own_snap_pads_out(&s);
    assert(memcmp(&one, &other, sizeof(one)));
}
/* Of three things two stand elsewhere on another PC, and one of these is somebody near a player: a look finds that one alike. */
static void test_own_snap_people(void) {
    join_id_rec ids[3] = {{.runtime = 5, .portable = 0x33}, {.runtime = 7, .portable = 0x11}, {.runtime = 9, .portable = 0x22}};
    join_pose_rec one[3] = {{.portable = 0x11, .form = 1, .xyz = {1}}, {.portable = 0x22, .form = 1, .xyz = {2}},
                            {.portable = 0x33, .form = 1, .xyz = {3}}};
    join_pose_rec other[3];
    const uint64_t told[4] = {7, 8, 9, 0}; /* 8 is not here */
    const uint64_t left = own_snap_people_left;
    join_tables s;
    memcpy(other, one, sizeof(other));
    other[0].xyz[0] = 4;
    other[2].xyz[0] = 5;
    memset(&s, 0, sizeof(s));
    s.ids = ids;
    s.nids = 3;
    s.pose = one;
    s.npose = 3;
    own_snap_people_out(&s, told, 2);
    s.pose = other;
    own_snap_people_out(&s, told, 2);
    assert(own_snap_people_left == left + 2);
    assert(!memcmp(&one[0], &other[0], sizeof(one[0])) && one[0].portable == 0x11);
    assert(one[1].xyz[0] == 2 && other[1].xyz[0] == 2);  /* not told of: it stays */
    assert(memcmp(&one[2], &other[2], sizeof(one[2]))); /* and so does what is unlike there */
    s.npose = 0;
    own_snap_people_out(&s, told, 4);
    assert(own_snap_people_left == left + 2);
}
static void test_own_snap_anew(void) {
    static CRITICAL_SECTION lock;
    unsigned char *const agent = test_osa_agent, *const model = test_osa_model, *const way = test_osa_way;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_STEER_VTABLE), spline = (uintptr_t)X4P(JOIN_SPLINE_VTABLE),
                    linear = (uintptr_t)X4P(JOIN_FLIGHT_LINEAR);
    const uint64_t forgot = join_avdc_forgot, dropped = join_sjob_dropped, running = join_sjob_running, two = 2;
    const uint32_t ready = 1;
    const int on = join_sjob_on;
    const double looked = 12.5;
    double now = 0;
    uintptr_t kept = 0;
    InitializeCriticalSection(&lock);
    join_sjob_lock_test = &lock;
    join_sjob_list_test = (unsigned char *)test_osa_list;
    join_sjob_release_test = test_osa_release;
    join_sjob_on = 2;
    memcpy(agent + JOIN_AGENT_MODEL, &model, 8);
    memcpy(model + JOIN_FLIGHT_OWNER, &agent, 8);
    /* THE HOLE: a way from before the opening. The list's time is the radar's to outdate: X4 keeps a list of the same time */
    memcpy(model, &steers, 8);
    memcpy(model + JOIN_AVDC_STEER_TIME, &looked, 8);
    memcpy(model + JOIN_SJOB_AT, &way, 8);
    assert(own_snap_agent_anew((uintptr_t)agent) == OWN_SNAP_ANEW_LEFT && !test_osa_backs); /* not ready */
    memcpy(way + JOIN_SJOB_DONE, &ready, 4);
    assert(own_snap_agent_anew((uintptr_t)agent) == OWN_SNAP_ANEW_BACK && test_osa_backs == 1);
    memcpy(&kept, model + JOIN_SJOB_AT, 8);
    assert(!kept && !own_snap_agent_anew((uintptr_t)agent));
    memcpy(&now, model + JOIN_AVDC_STEER_TIME, 8);
    assert(now == looked && join_avdc_forgot == forgot);
    /* one that flies a spline asks for long ways; one that does neither keeps nothing */
    memcpy(model, &spline, 8);
    assert(!own_snap_agent_anew((uintptr_t)agent));
    memcpy(model + JOIN_QUESTION_COUNT, &two, 8);
    own_snap_anew_call_back = test_osa_call_back;
    assert(own_snap_agent_anew((uintptr_t)agent) == (OWN_SNAP_ANEW_ASKS | OWN_SNAP_ANEW_CALLED) && test_osa_called == 1);
    assert(own_snap_agent_anew((uintptr_t)agent) == OWN_SNAP_ANEW_ASKS && test_osa_called == 2);
    own_snap_anew_call_back = own_snap_anew_call_back_x4;
    memcpy(model, &linear, 8);
    assert(!own_snap_agent_anew((uintptr_t)agent) && !own_snap_agent_anew(0) && test_osa_backs == 1);
    DeleteCriticalSection(&lock);
    join_sjob_lock_test = NULL;
    join_sjob_list_test = NULL;
    join_sjob_release_test = NULL;
    join_sjob_on = on;
    join_sjob_dropped = dropped;
    join_sjob_running = running;
}
/* How fast a ship is when it changes its space (own_snap/speed_of.h): the ship 0x31 of the walk's world, in its zone. */
static void test_own_snap_speed(void) {
    static __attribute__((aligned(16))) unsigned char controller[0xc0], agent[0x1000];
    unsigned char *const zone = test_osw[4].o, *const ship = test_osw[5].o;
    unsigned char *const bank = agent + OWN_SNAP_SPEED_BANKS + WORLD_NAV_BANK_BYTES, *const kept = controller + 0x60;
    unsigned char *const nothing = NULL, *const own[2] = {controller, agent};
    const uintptr_t flies = (uintptr_t)X4P(X4_RVA_NAVIGATION_CONTROLLER_VTABLE);
    uint32_t *const read = (uint32_t *)X4P(JOIN_PARAM_READ_INDEX), *const write = (uint32_t *)X4P(JOIN_PARAM_WRITE_INDEX);
    const uint32_t were[2] = {*read, *write};
    const uint64_t elsewhere = 0x7777, two = 2, one = 1;
    uint64_t here = 0, left = 1;
    *read = 1;
    *write = 0;
    test_osk_sit(ship, zone);
    memcpy(&here, zone + OWN_SNAP_RUNTIME_OFFSET, 8);
    /* a ship that does not fly keeps nothing */
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    assert(own_snap_speed_note(ship));
    own_snap_speeds_put();
    assert(!own_snap_speeds_were && !own_snap_speeds_n);
    memcpy(controller, &flies, 8);
    memcpy(controller + 0x40, &own[1], 8);
    memcpy(ship + JOIN_CONTROLLER, &own[0], 8);
    for (unsigned i = 0; i < 0x60u; i++) {
        bank[i] = (unsigned char)(i + 1u); /* what was told */
        kept[i] = 0xee;                    /* and an old change of this PC's own */
    }
    /* THE FAULT: the ship hangs in another zone here than the one that was told, and X4 took this PC's old speed */
    memcpy(bank + OWN_SNAP_SPEED_STANDS, &elsewhere, 8);
    memcpy(agent + OWN_SNAP_SPEED_SPACES, &two, 8);
    memcpy(agent + OWN_SNAP_SPEED_FIRST, &one, 8);
    agent[0xf74] = 1; /* it has no waypoint, and flies round others; no bank says so */
    assert(own_snap_speed_note(ship) && own_snap_speeds_n == 1);
    own_snap_speeds_put();
    assert(bank[0x15c] == 1 && (bank - WORLD_NAV_BANK_BYTES)[0x15c] == 1 && !bank[0x15d]);
    assert(own_snap_speeds_were == 3 && !own_snap_speeds_n);
    for (unsigned row = 0; row < 6u; row++) { /* the fourth number of a row is nothing */
        assert(!memcmp(kept + 16u * row, bank + 16u * row, 12) && kept[16u * row + 12u] == 0xee);
    }
    memcpy(&left, agent + OWN_SNAP_SPEED_SPACES, 8);
    assert(!left);
    memcpy(&left, agent + OWN_SNAP_SPEED_FIRST, 8);
    assert(!left);
    /* once more: nothing was another one */
    assert(own_snap_speed_note(ship));
    own_snap_speeds_put();
    assert(!own_snap_speeds_were);
    /* where the bank stands in the ship's zone, X4 takes the bank's; the same is kept, so that both ways are one */
    memcpy(bank + OWN_SNAP_SPEED_STANDS, &here, 8);
    memset(kept, 0xee, 0x60);
    memcpy(bank + OWN_SNAP_SPEED_ON, &one, 8); /* and a bank that stands on another thing is counted */
    assert(own_snap_speed_note(ship));
    own_snap_speeds_put();
    assert(own_snap_speeds_were == 4 && own_snap_speeds_on && !memcmp(kept + 0x40, bank + 0x40, 12));
    own_snap_speeds_n = OWN_SNAP_SPEED_SHIPS;
    assert(!own_snap_speed_note(ship) && own_snap_speeds_n == OWN_SNAP_SPEED_SHIPS); /* no room: the caller counts it */
    own_snap_speeds_n = 0;
    memcpy(ship + JOIN_CONTROLLER, &nothing, 8);
    *read = were[0];
    *write = were[1];
}
/* As X4 works out what a store has left: `store` is the base of it, 0x30 behind the ship's own. */
static float test_store_says;
static unsigned test_store_asked;
static float test_store_left(unsigned char *store, double now) {
    double since = 0.0;
    memcpy(&since, store - 0x30 + OWN_SNAP_STORE_BOOST_AT - OWN_SNAP_STORE, 8);
    assert(now == 1000.5 && since <= now);
    test_store_asked++;
    return test_store_says;
}
/* THE FAULT of tow149-0564: what a ship has left for its boost was in no number of the looks. Full is full, whoever asked. */
static void test_own_snap_left(void) {
    static unsigned char ship[2][0xc80];
    static const own_snap_store_fn functions[6] = {NULL, NULL, NULL, NULL, NULL, test_store_left};
    static const int32_t bases[2] = {0, 0x28};
    const uintptr_t is_ship = (uintptr_t)X4P(join_evade_vt[1]), vtable = (uintptr_t)functions, table = (uintptr_t)bases;
    const float left[2] = {57.5f, 38.5f};
    const double since[2] = {902.75, 894.0}, now = 1000.5, never = 0.0;
    own_snap_drive_rec r[2];
    memset(ship, 0, sizeof(ship));
    memset(r, 0, sizeof(r));
    for (unsigned i = 0; i < 2; i++) {
        memcpy(ship[i], &is_ship, 8);
        memcpy(ship[i] + OWN_SNAP_STORE_BOOST, &left[i], 4);
        memcpy(ship[i] + OWN_SNAP_STORE_BOOST_AT, &since[i], 8);
        own_snap_stores_of(ship[i], &r[i]);
        r[i].key = 0x31;
    }
    /* a ship without X4's store asks nobody, and is compared by what stands there */
    assert(own_snap_left_by_x4(ship[0], now) == -1.0f && !test_store_asked);
    const uint64_t raw = own_snap_left_of(ship[0], &r[0], now);
    assert(raw && own_snap_left_of(ship[1], &r[1], now) != raw);
    for (unsigned i = 0; i < 2; i++) {
        memcpy(ship[i] + OWN_SNAP_STORE + 8, &table, 8);
        memcpy(ship[i] + OWN_SNAP_STORE + 0x30, &vtable, 8);
    }
    /* another rest on each PC: another number, until the owner's record is put */
    test_store_says = 66.25f;
    const uint64_t owners = own_snap_left_of(ship[0], &r[0], now);
    assert(owners && test_store_asked == 1 && own_snap_left_of(ship[1], &r[1], now) != owners);
    const uint64_t taken = own_snap_stores_taken;
    assert(own_snap_stores_put(ship[1], &r[0]));
    own_snap_stores_of(ship[1], &r[1]);
    assert(own_snap_left_of(ship[1], &r[1], now) == owners);
    /* full on both: nobody asked on this one, X4 wrote it down on the other */
    test_store_says = 100.0f;
    const float full = 100.0f;
    memcpy(ship[1] + OWN_SNAP_STORE_BOOST, &full, 4);
    memcpy(ship[1] + OWN_SNAP_STORE_BOOST_AT, &never, 8);
    own_snap_stores_of(ship[1], &r[1]);
    assert(!own_snap_left_of(ship[0], &r[0], now) && !own_snap_left_of(ship[1], &r[1], now));
    r[0].on = 0; /* none of X4's ships */
    test_store_says = 66.25f;
    assert(!own_snap_left_of(ship[0], &r[0], now));
    own_snap_stores_taken = taken;
}
/* What a ship has left (own_snap/stores_of.h) goes in the ship's record; nothing is read or written that is no ship. */
static void test_own_snap_stores(void) {
    static unsigned char ship[2][0xc80];
    const uintptr_t is_ship = (uintptr_t)X4P(join_evade_vt[1]), is_none = (uintptr_t)X4P(JOIN_ENGR_VTABLE);
    const float left = 0.25f;
    const double since = 410.5, steady = 1200.0, hit = 409.0, began = 407.25;
    const uint64_t taken = own_snap_stores_taken;
    own_snap_drive_rec r, other;
    memset(ship, 0, sizeof(ship));
    memset(&r, 0, sizeof(r));
    memcpy(ship[0], &is_ship, 8);
    memcpy(ship[1], &is_ship, 8);
    memcpy(ship[0] + OWN_SNAP_STORE_BOOST, &left, 4);
    memcpy(ship[0] + OWN_SNAP_STORE_BOOST_AT, &since, 8);
    memcpy(ship[0] + OWN_SNAP_STORE_BEGAN, &began, 8);
    memcpy(ship[0] + OWN_SNAP_STORE_TRAVEL, &steady, 8);
    memcpy(ship[0] + OWN_SNAP_STORE_TRAVEL_AT, &hit, 8);
    own_snap_stores_of(ship[0], &r);
    assert(r.on == 1 && r.on != OWN_SNAP_HIT_MARK && r.from == since && r.ramp_time == steady &&
           r.travel_time == hit && !memcmp(&r.travel, &left, 4) && !memcmp(&r.ramp, &began, 8));
    assert(own_snap_stores_put(ship[1], &r) && !own_snap_stores_put(ship[1], &r) &&
           !memcmp(ship[0], ship[1], sizeof(ship[0])));
    /* THE FAULT of docks19-start1: that X4 flies a ship by steering was written on its owner's PC alone. Now it is told */
    own_snap_drive_rec steers;
    memset(&steers, 0, sizeof(steers));
    ship[0][OWN_SNAP_SHIP_STEERED_AT] = 1;
    own_snap_stores_of(ship[0], &steers);
    assert(steers.on == (OWN_SNAP_SHIP_STEERED | 1u) && !own_snap_is_glide(&steers) && !(steers.on & OWN_SNAP_DRIFT_SHIP));
    assert(own_snap_steered_put(ship[1], steers.on) && ship[1][OWN_SNAP_SHIP_STEERED_AT] == 1);
    assert(!own_snap_steered_put(ship[1], steers.on) && own_snap_steered_put(ship[1], r.on) &&
           !ship[1][OWN_SNAP_SHIP_STEERED_AT]);
    /* THE FAULT of lays69-near: it was in no look. One PC's tower was to steer and the other's not: another number, until the
     * owner's record is put; and one that is not to steer has none */
    own_snap_drive_rec mine;
    memset(&mine, 0, sizeof(mine));
    steers.key = 0x31;
    own_snap_stores_of(ship[1], &mine);
    mine.key = 0x31;
    const uint64_t to_steer = own_snap_forced_of(&steers);
    assert(to_steer && !own_snap_forced_of(&mine));
    assert(own_snap_steered_put(ship[1], steers.on));
    own_snap_stores_of(ship[1], &mine);
    assert(own_snap_forced_of(&mine) == to_steer);
    mine.key = 0x32;
    assert(own_snap_forced_of(&mine) && own_snap_forced_of(&mine) != to_steer); /* and it says which ship */
    assert(own_snap_steered_put(ship[1], r.on));
    own_snap_stores_out(&steers);
    assert(steers.on == OWN_SNAP_SHIP_STEERED); /* and it is in the ship's sum */
    assert(!own_snap_steered_put(ship[1], steers.on)); /* a record without its first part says nothing of it */
    ship[0][OWN_SNAP_SHIP_STEERED_AT] = 0;
    /* the moments of a ship stay when its stores go out of a sum */
    r.until = 30.25;
    r.start = 31.5;
    own_snap_stores_out(&r);
    assert(!r.on && !r.travel && !r.ramp && r.from == 0.0 && r.until == 30.25 && r.start == 31.5);
    /* a record without them, and an object that is no ship */
    ship[1][OWN_SNAP_STORE_TRAVEL] = 0x55;
    assert(!own_snap_stores_put(ship[1], &r) && ship[1][OWN_SNAP_STORE_TRAVEL] == 0x55);
    memcpy(ship[0], &is_none, 8);
    memset(&other, 0, sizeof(other));
    own_snap_stores_of(ship[0], &other);
    r.on = 1;
    assert(!other.on && other.from == 0.0 && !own_snap_stores_put(ship[0], &r));
    own_snap_stores_taken = taken;
}
/* A list of influences in X4's form: the list, and the node, the influence and the profile of each of two. */
static struct {
    uint64_t list[10], node[2][6], influence[2][3], profile[2][8];
} test_halt;
static unsigned test_halt_copies, test_halt_sweeps;
static void test_halt_hang(unsigned i, uint64_t kind, double start, double length) {
    memset(test_halt.node[i], 0, sizeof(test_halt.node[i]));
    test_halt.node[i][4] = kind;
    test_halt.node[i][5] = (uintptr_t)test_halt.influence[i];
    test_halt.influence[i][1] = (uintptr_t)test_halt.profile[i];
    memcpy((unsigned char *)test_halt.profile[i] + X4_OFF_CONTINUOUS_PROFILE_START, &start, 8);
    memcpy((unsigned char *)test_halt.profile[i] + X4_OFF_CONTINUOUS_PROFILE_LENGTH, &length, 8);
}
/* X4's copy: another of the same kind that begins now. */
static void test_halt_copy(void *list, const void *from) {
    const uint64_t *source = (const uint64_t *)from;
    const uint64_t *node = (const uint64_t *)(uintptr_t)source[X4_OFF_INFLUENCE_LIST_FIRST / 8u];
    const uint64_t *influence = (const uint64_t *)(uintptr_t)node[5];
    const unsigned char *profile = (const unsigned char *)(uintptr_t)influence[1];
    double length = 0.0;
    memcpy(&length, profile + X4_OFF_CONTINUOUS_PROFILE_LENGTH, 8);
    assert(source[0] == (uintptr_t)source && source[1] == (uintptr_t)node && node[0] == (uintptr_t)source && !node[1] &&
           !node[2] && influence[0] == (uintptr_t)X4P(X4_RVA_DISABLE_TRAVEL_INFLUENCE_VTABLE));
    test_halt_hang(0, node[4], 777.0, length);
    ((uint64_t *)list)[1] = (uintptr_t)test_halt.node[0];
    test_halt_copies++;
}
/* X4's look for those that are over: here all of them have to be. */
static void test_halt_sweep(void *list) {
    double next = -1.0, length = -1.0;
    memcpy(&next, (unsigned char *)list + X4_OFF_INFLUENCE_LIST_NEXT_SWEEP, 8);
    memcpy(&length, (unsigned char *)test_halt.profile[0] + X4_OFF_CONTINUOUS_PROFILE_LENGTH, 8);
    assert(next == 0.0 && length == 0.0);
    ((uint64_t *)list)[1] = 0;
    test_halt_sweeps++;
}
static void *test_halt_alloc(size_t bytes) {
    assert(bytes == sizeof(test_halt.list));
    memset(test_halt.list, 0xcc, sizeof(test_halt.list));
    return test_halt.list;
}
/* What keeps a ship from travelling (own_snap/halts_of.h) is there, ends and is looked for as at its owner. */
static void test_own_snap_halts(void) {
    static unsigned char ship[0xc80];
    void *(*const allocates)(size_t) = join_flight_alloc;
    const uintptr_t is_ship = (uintptr_t)X4P(join_evade_vt[1]);
    const uint64_t taken = own_snap_halts_taken;
    own_snap_halt_rec told, r;
    own_snap_drive_rec sent;
    memset(ship, 0, sizeof(ship));
    memset(&told, 0, sizeof(told));
    assert(!own_snap_halt_of(5, ship, &r));
    memcpy(ship, &is_ship, 8);
    assert(!own_snap_halt_of(5, ship, &r)); /* a ship without a list has nothing to tell */
    join_flight_alloc = test_halt_alloc;
    own_snap_halt_copy = test_halt_copy;
    own_snap_halt_sweep = test_halt_sweep;
    /* its owner's was hit: this one has no list yet, and gets one with one of the same end */
    told.key = 5;
    told.mark = OWN_SNAP_HALT_MARK;
    told.next = 612.5;
    told.start = 610.25;
    told.length = 5.0;
    told.value = 9;
    told.is_kept = 1;
    memcpy(&sent, &told, sizeof(sent));
    assert(sent.on == OWN_SNAP_HALT_MARK && own_snap_halt_put(ship, &sent) && test_halt_copies == 1 && !test_halt_sweeps);
    assert(own_snap_halt_of(5, ship, &r) && !memcmp(&r, &told, sizeof(r)) && own_snap_halts_taken == taken + 1);
    assert(own_snap_halt_put(ship, &sent) && test_halt_copies == 1 && own_snap_halts_taken == taken + 1);
    /* two of them, and one of another kind on the way: the one that ends last is told, and both end when told */
    test_halt.node[0][4] = 6;
    test_halt.node[0][2] = (uintptr_t)test_halt.node[1];
    test_halt_hang(1, OWN_SNAP_HALT_KIND, 620.0, 5.0);
    assert(own_snap_halt_of(5, ship, &r) && r.is_kept && r.start == 620.0);
    test_halt.node[0][4] = OWN_SNAP_HALT_KIND;
    assert(own_snap_halt_of(5, ship, &r) && r.start == 620.0 && own_snap_halt_put(ship, &sent) &&
           own_snap_halt_of(5, ship, &r) && r.start == 610.25);
    /* its owner's may travel again: here X4 takes out what is over, and looks next when it does there */
    test_halt.node[0][2] = 0;
    told.next = 617.75;
    told.start = told.length = 0.0;
    told.value = told.is_kept = 0;
    memcpy(&sent, &told, sizeof(sent));
    assert(own_snap_halt_put(ship, &sent) && test_halt_sweeps == 1 && own_snap_halt_of(5, ship, &r) &&
           !memcmp(&r, &told, sizeof(r)));
    /* its sector opens: a player's ship keeps what keeps it, and only X4's look at it is another one; nothing keeps any other */
    test_halt_hang(0, OWN_SNAP_HALT_KIND, 640.0, 5.0);
    test_halt.list[X4_OFF_INFLUENCE_LIST_ROOT / 8u] = (uintptr_t)test_halt.node[0];
    const uint64_t before = own_snap_halts_taken, number = own_snap_halt_number(ship, 644.75);
    assert(number && !own_snap_halt_number(ship, 645.0) && own_snap_halt_began(ship) == 640.0);
    assert(own_snap_halt_opens(ship, 1) == 2 && test_halt_sweeps == 1 && own_snap_halt_of(5, ship, &r) && r.is_kept &&
           r.start == 640.0 && r.next == 0.0 && own_snap_halt_number(ship, 640.0) == number);
    assert(own_snap_halt_opens(ship, 0) == 2 && test_halt_sweeps == 2 && own_snap_halt_of(5, ship, &r) && !r.is_kept &&
           r.next == 0.0 && !own_snap_halt_number(ship, 640.0) && own_snap_halt_began(ship) == -1.0);
    told.next = 655.25;
    memcpy(&sent, &told, sizeof(sent));
    assert(own_snap_halt_put(ship, &sent) && own_snap_halt_opens(ship, 1) == 1 && own_snap_halt_of(5, ship, &r) && r.next == 0.0 &&
           test_halt_sweeps == 2);
    memset(ship + X4_OFF_OBJECT_INFLUENCES, 0, 8);
    assert(!own_snap_halt_of(5, ship, &r) && own_snap_halt_opens(ship, 0) == 1 && own_snap_halt_of(5, ship, &r) &&
           !r.is_kept && own_snap_halts_taken == before);
    /* a test keeps one from travelling that nobody hit, and its opening ends that */
    own_snap_halt_keeps(ship, 660.0, 10.0);
    assert(own_snap_halt_began(ship) == 660.0 && own_snap_halt_number(ship, 669.0) && !own_snap_halt_number(ship, 670.0));
    assert(own_snap_halt_opens(ship, 0) == 2 && own_snap_halt_began(ship) == -1.0 && own_snap_halts_taken == before);
    memset(ship, 0, 8);
    assert(!own_snap_halt_put(ship, &sent) && !own_snap_halt_opens(ship, 0) && !own_snap_halt_number(ship, 0.0));
    join_flight_alloc = allocates;
    own_snap_halt_copy = own_snap_halt_copy_native;
    own_snap_halt_sweep = own_snap_halt_sweep_native;
    own_snap_halts_taken = taken;
}
/* What waits for a gun, as X4 keeps it: one event, or none. */
static struct {
    uint64_t queue[6], node[6], event[3];
    unsigned posts, removes;
} test_osd_heat;
static uint32_t test_osd_heat_type(uint32_t vtable) {
    assert(vtable == OWN_SNAP_COOLED);
    return 0x79;
}
static void test_osd_heat_post(void *source, void *event, double time, char immediate) {
    assert(source && event == test_osd_heat.event && test_osd_heat.event[0] == (uintptr_t)X4P(OWN_SNAP_COOLED) && !immediate);
    memcpy(&test_osd_heat.node[4], &time, 8);
    test_osd_heat.node[5] = (uintptr_t)event;
    test_osd_heat.queue[4] = (uintptr_t)test_osd_heat.node;
    test_osd_heat.queue[5] = 1;
    test_osd_heat.posts++;
}
static void test_osd_heat_remove(void *source, int type, double before) {
    assert(source && type == 0x79 && before < 0.0);
    test_osd_heat.queue[5] = 0;
    test_osd_heat.removes++;
}
static void *test_osd_heat_alloc(size_t size) {
    assert(size == sizeof(test_osd_heat.event));
    return test_osd_heat.event;
}
/* How hot a gun is goes with a record of its own, and a gun its owner has cold gets cold. `t` and `guns`: as for test_osd_gun_loads. */
static void test_osd_gun_heat(unsigned char *gun, const join_tables *t, uint64_t guns) {
    uint32_t (*const type)(uint32_t) = join_evqt_type;
    void (*const post)(void *, void *, double, char) = join_evqt_post;
    void (*const removes)(void *, int, double) = join_evqt_remove;
    void *(*const allocates)(size_t) = join_flight_alloc;
    const uint64_t heats[4] = {own_snap_heats_told, own_snap_heats_taken, own_snap_heats_cooled, own_snap_heats_none};
    _Alignas(8) unsigned char heat[X4_OFF_WEAPON_HEAT_UNTIL + 8];
    const uintptr_t heat_at = (uintptr_t)heat, queue_at = (uintptr_t)test_osd_heat.queue, none = 0;
    const double never = -1.0, since = 610.5, until = 613.25, cools = 615.0;
    const uint64_t one[1] = {0x41};
    const uint32_t hot = 77;
    own_snap_drive_rec cold[1], warm[1], told[1];
    own_snap_heat_rec r;
    uint64_t had[2];
    memcpy(&had[0], gun + 0x20, 8);
    memcpy(&had[1], gun + X4_OFF_WEAPON_HEAT, 8);
    const unsigned char had_mark = gun[X4_OFF_WEAPON_FIRES_MARK];
    memset(&test_osd_heat, 0, sizeof(test_osd_heat));
    memset(heat, 0, sizeof(heat));
    memcpy(heat + X4_OFF_WEAPON_HEAT_UNTIL, &never, 8);
    join_evqt_type = test_osd_heat_type;
    join_evqt_post = test_osd_heat_post;
    join_evqt_remove = test_osd_heat_remove;
    join_flight_alloc = test_osd_heat_alloc;
    memcpy(gun + 0x20, &queue_at, 8);
    /* without a heat, as far from every player, and with a cold one: nothing to tell */
    memcpy(gun + X4_OFF_WEAPON_HEAT, &none, 8);
    assert(!own_snap_drives_tell(t, one, 1, OWN_SNAP_HEATS, told));
    memcpy(gun + X4_OFF_WEAPON_HEAT, &heat_at, 8);
    assert(!own_snap_drives_tell(t, one, 1, OWN_SNAP_HEATS, told) && own_snap_heats_told == heats[0]);
    assert(own_snap_drives_tell(t, one, 1, OWN_SNAP_GUNS, cold) == 1 && !(cold[0].on & OWN_SNAP_GUN_WARM));
    /* too hot to shoot at its owner: no sum has that */
    memcpy(heat + X4_OFF_WEAPON_HEAT_VALUE, &hot, 4);
    memcpy(heat + X4_OFF_WEAPON_HEAT_SINCE, &since, 8);
    memcpy(heat + X4_OFF_WEAPON_HEAT_UNTIL, &until, 8);
    gun[X4_OFF_WEAPON_FIRES_MARK] = 1;
    own_snap_due_put(gun, OWN_SNAP_COOLED, cools);
    assert(own_snap_drives_tell(t, one, 1, OWN_SNAP_HEATS, told) == 1 && own_snap_heats_told == heats[0] + 1);
    assert(own_snap_drives_tell(t, one, 1, OWN_SNAP_GUNS, warm) == 1 &&
           warm[0].on == (cold[0].on | OWN_SNAP_GUN_WARM) && own_snap_guns_sum(t) == guns);
    memcpy(&r, &told[0], sizeof(r));
    assert(r.key == cold[0].key && told[0].on == OWN_SNAP_HEAT_MARK && r.value == hot && r.since == since && r.until == until &&
           r.cools == cools && r.fires == 1);
    /* cold there: nothing of it is left, and nobody is told that it has cooled */
    own_snap_drives_put(cold, 1, NULL);
    assert(!own_snap_heat_of(1, gun, &r) && r.value == 0 && r.until == -1.0 && r.cools == -1.0 && !own_snap_dr.absent &&
           test_osd_heat.removes == 1 && own_snap_heats_cooled == heats[2] + 1);
    own_snap_drives_put(cold, 1, NULL);
    assert(own_snap_heats_cooled == heats[2] + 1 && test_osd_heat.removes == 1);
    /* hot there and cold here, told twice and done once; its own record alone changes nothing */
    own_snap_drives_put(warm, 1, NULL);
    assert(!own_snap_heat_of(1, gun, &r) && own_snap_heats_taken == heats[1]);
    own_snap_drives_put(told, 1, NULL);
    own_snap_drives_put(told, 1, NULL);
    assert(own_snap_heat_of(told[0].key, gun, &r) && !memcmp(&r, &told[0], sizeof(r)) && !own_snap_dr.absent &&
           own_snap_heats_taken == heats[1] + 1 && test_osd_heat.posts == 2);
    own_snap_drives_put(warm, 1, NULL);
    assert(own_snap_heat_of(1, gun, &r) && own_snap_heats_cooled == heats[2] + 1);
    /* what this PC noted itself of a warm gun (ends_of.h) says nothing of its heat */
    own_snap_drive_rec noted;
    assert(own_snap_drive_of(told[0].key, gun, &noted) == OWN_SNAP_GUNS);
    own_snap_drives_put(&noted, 1, NULL);
    assert(own_snap_heat_of(1, gun, &r) && own_snap_heats_cooled == heats[2] + 1);
    /* no heat here: counted, and it is here all the same */
    memcpy(gun + X4_OFF_WEAPON_HEAT, &none, 8);
    own_snap_drives_put(told, 1, NULL);
    assert(own_snap_heats_none == heats[3] + 1 && !own_snap_dr.absent && own_snap_heats_taken == heats[1] + 1);
    own_snap_drives_put(cold, 1, NULL);
    assert(own_snap_heats_cooled == heats[2] + 1);
    memcpy(gun + 0x20, &had[0], 8);
    memcpy(gun + X4_OFF_WEAPON_HEAT, &had[1], 8);
    gun[X4_OFF_WEAPON_FIRES_MARK] = had_mark;
    join_evqt_type = type;
    join_evqt_post = post;
    join_evqt_remove = removes;
    join_flight_alloc = allocates;
    own_snap_heats_told = heats[0];
    own_snap_heats_taken = heats[1];
    own_snap_heats_cooled = heats[2];
    own_snap_heats_none = heats[3];
}
/* Whether a gun has its own bullet or is laid up goes with it, and back; what else it is loaded with stays, and which that is
 * makes another number. `t`: it is the one gun in there, `guns` its number while nobody can say what its own bullet is. */
static void test_osd_gun_loads(unsigned char *gun, join_tables *t, uint64_t guns) {
    static unsigned char macro[OWN_SNAP_GUN_KIND + 8], kind[OWN_SNAP_GUN_BULLET + 8];
    static unsigned char missiles[2][X4_OFF_MACRO_NAME_CAPACITY + 8];
    const uintptr_t macro_at = (uintptr_t)macro, kind_at = (uintptr_t)kind, bullet = 0x5150, none = 0;
    const uintptr_t missile = (uintptr_t)missiles[0], another = (uintptr_t)missiles[1];
    const uint64_t letters = 4, capacity = 15;
    const uint64_t told[1] = {0x41}, loads_taken = own_snap_loads_taken;
    own_snap_drive_rec ready[1], laid_up[1], other[1];
    uint64_t had[2];
    uintptr_t has = 0;
    memcpy(&had[0], gun + X4_OFF_COMPONENT_MACRO, 8);
    memcpy(&had[1], gun + OWN_SNAP_GUN_LOADED, 8);
    memcpy(macro + OWN_SNAP_GUN_KIND, &kind_at, 8);
    memcpy(kind + OWN_SNAP_GUN_BULLET, &bullet, 8);
    memcpy(gun + X4_OFF_COMPONENT_MACRO, &macro_at, 8);
    memcpy(gun + OWN_SNAP_GUN_LOADED, &bullet, 8);
    const uint64_t is_ready = own_snap_guns_sum(t);
    assert(own_snap_drives_tell(t, told, 1, OWN_SNAP_GUNS, ready) == 1 && is_ready != guns &&
           ready[0].on == (OWN_SNAP_GUN_READY << OWN_SNAP_GUN_LOAD_AT | OWN_SNAP_GUN_AIM_TOLD | 1u));
    for (int i = 0; i < 2; i++) {
        memcpy(missiles[i] + X4_OFF_MACRO_NAME, i ? "mis2" : "mis1", 4);
        memcpy(missiles[i] + X4_OFF_MACRO_NAME_LENGTH, &letters, 8);
        memcpy(missiles[i] + X4_OFF_MACRO_NAME_CAPACITY, &capacity, 8);
    }
    memcpy(gun + OWN_SNAP_GUN_LOADED, &another, 8);
    const uint64_t has_another = own_snap_guns_sum(t);
    memcpy(gun + OWN_SNAP_GUN_LOADED, &missile, 8);
    assert(own_snap_drives_tell(t, told, 1, OWN_SNAP_GUNS, other) == 1 && own_snap_guns_sum(t) != has_another &&
           other[0].on == (OWN_SNAP_GUN_OTHER << OWN_SNAP_GUN_LOAD_AT | OWN_SNAP_GUN_AIM_TOLD | 1u));
    memcpy(gun + OWN_SNAP_GUN_LOADED, &none, 8);
    const uint64_t is_laid_up = own_snap_guns_sum(t);
    assert(own_snap_drives_tell(t, told, 1, OWN_SNAP_GUNS, laid_up) == 1 && is_laid_up != guns && is_laid_up != is_ready &&
           laid_up[0].on == (OWN_SNAP_GUN_LAID_UP << OWN_SNAP_GUN_LOAD_AT | OWN_SNAP_GUN_AIM_TOLD | 1u));
    /* laid up here and not at its owner, twice told and once done; then the other way round */
    own_snap_drives_put(ready, 1, NULL);
    memcpy(&has, gun + OWN_SNAP_GUN_LOADED, 8);
    assert(has == bullet && own_snap_loads_taken == loads_taken + 1);
    own_snap_drives_put(ready, 1, NULL);
    assert(own_snap_loads_taken == loads_taken + 1 && own_snap_guns_sum(t) == is_ready);
    own_snap_drives_put(laid_up, 1, NULL);
    memcpy(&has, gun + OWN_SNAP_GUN_LOADED, 8);
    assert(!has && own_snap_loads_taken == loads_taken + 2);
    /* something else is there: no pointer goes to another PC, and one whose own bullet nobody can name keeps what it has */
    own_snap_drives_put(other, 1, NULL);
    memcpy(&has, gun + OWN_SNAP_GUN_LOADED, 8);
    assert(!has && own_snap_loads_taken == loads_taken + 2);
    memcpy(gun + X4_OFF_COMPONENT_MACRO, &none, 8);
    own_snap_drives_put(ready, 1, NULL);
    memcpy(&has, gun + OWN_SNAP_GUN_LOADED, 8);
    assert(!has && own_snap_loads_taken == loads_taken + 2);
    memcpy(gun + X4_OFF_COMPONENT_MACRO, &had[0], 8);
    memcpy(gun + OWN_SNAP_GUN_LOADED, &had[1], 8);
    assert(own_snap_guns_sum(t) == guns);
    own_snap_loads_taken = loads_taken;
}
static void test_own_snap_drives(void) {
    unsigned char *ship = test_osw[5].o, *engine = test_osw[8].o;
    const uintptr_t is_engine = (uintptr_t)X4P(JOIN_ENGR_VTABLE), start = (uintptr_t)X4P(OWN_SNAP_TRAVEL_STARTED);
    const uintptr_t refresh = (uintptr_t)X4P(OWN_SNAP_REFRESH), ends = (uintptr_t)X4P(OWN_SNAP_BOOST_ENDS);
    uintptr_t was = 0, none = 0;
    uint32_t (*type)(uint32_t) = join_evqt_type;
    void (*post)(void *, void *, double, char) = join_evqt_post;
    void (*removes)(void *, int, double) = join_evqt_remove;
    void *(*alloc)(size_t) = join_flight_alloc;
    join_evqt_type = test_osd_type;
    join_evqt_post = test_osd_post;
    join_evqt_remove = test_osd_remove;
    join_flight_alloc = test_osd_alloc;
    own_snap_drive_class = test_osd_class;
    memcpy(&was, engine, 8);
    memcpy(engine, &is_engine, 8);
    /* the ship's queue: its next refresh at 30.25, and behind it the travel's start at 31.5; the engine's: its boost ends */
    uintptr_t events[3][6] = {{0}}, queue[6] = {0}, engines[6] = {0};
    const double due = 31.5, next_one = 30.25, over = 33.75;
    events[0][2] = (uintptr_t)events[1];
    events[0][5] = (uintptr_t)&refresh;
    memcpy(&events[0][4], &next_one, 8);
    events[2][5] = (uintptr_t)&ends;
    memcpy(&events[2][4], &over, 8);
    engines[4] = (uintptr_t)events[2];
    engines[5] = 1;
    const uintptr_t engines_at = (uintptr_t)engines;
    events[1][0] = (uintptr_t)events[0];
    events[1][5] = (uintptr_t)&start;
    memcpy(&events[1][4], &due, 8);
    queue[4] = (uintptr_t)events[0];
    queue[5] = 2;
    const uintptr_t at = (uintptr_t)queue;
    memcpy(ship + 0x20, &at, 8);
    const float factor = 3.5f, gone = 1.0f;
    const double from = 30.0, never = -1.0;
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &never, 8);
    memcpy(engine + OWN_SNAP_DRIVE_UNTIL, &never, 8);
    memcpy(engine + 0x338, &from, 8);
    memcpy(engine + 0x330, &factor, 4);
    engine[OWN_SNAP_DRIVE_ON] = 1;
    engine[0x2fd] = 0x77; /* behind the flag: nothing */
    join_id_rec ids[3] = {{0x600, 0x30, WORLD_KEY_SAVED, 0},
                          {0x601, 0x31, WORLD_KEY_SAVED, 0},
                          {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 3;
    /* what is told: the ship with its start, the engine with its travel; the zone has nothing to tell */
    const uint64_t told[3] = {0x30, 0x31, 0x41};
    own_snap_drive_rec out[3];
    const int moves = OWN_SNAP_DRIVES | OWN_SNAP_SHIPS;
    assert(own_snap_drives_tell(&t, told, 3, moves, out) == 2 && out[0].key == 0x31 && out[0].start == due && !out[0].on);
    assert(out[0].until == next_one);
    assert(out[1].key == 0x41 && out[1].on == 1 && out[1].travel_time == from && out[1].from == never &&
           !memcmp(&out[1].travel, &factor, 4) && !out[1].ramp && out[1].start == never);
    /* a travel that began is another sum */
    own_snap_ix sums[2] = {{0x31, 5, 0}, {0x41, 6, 0}};
    own_snap_drives_sum(&t, sums, 2);
    const uint64_t on = sums[1].hash;
    assert(sums[0].hash != 5 && on != 6);
    /* another refresh is none, for a ship that lies still has one every 8 to 10 s; another start of its travel is */
    const uint64_t waits = sums[0].hash;
    const double later = next_one + 1.0, sooner = due - 1.0;
    memcpy(&events[0][4], &later, 8);
    sums[0].hash = 5;
    own_snap_drives_sum(&t, sums, 1);
    assert(sums[0].hash == waits);
    memcpy(&events[0][4], &next_one, 8);
    memcpy(&events[1][4], &sooner, 8);
    sums[0].hash = 5;
    own_snap_drives_sum(&t, sums, 1);
    assert(sums[0].hash != waits);
    memcpy(&events[1][4], &due, 8);
    engine[OWN_SNAP_DRIVE_ON] = 0;
    sums[1].hash = 6;
    own_snap_drives_sum(&t, sums, 2);
    assert(sums[1].hash != on);
    engine[OWN_SNAP_DRIVE_ON] = 1;
    /* so is a boost that is to end, for only then is it over: it goes with the engine */
    memcpy(engine + 0x20, &engines_at, 8);
    sums[1].hash = 6;
    own_snap_drives_sum(&t, sums, 2);
    assert(sums[1].hash != on && own_snap_drives_tell(&t, told + 2, 1, OWN_SNAP_DRIVES, out + 2) == 1 &&
           out[2].start == over);
    memcpy(engine + 0x20, &none, 8);
    own_snap_drives_put(&out[2], 1, NULL);
    assert(test_osd_posts[2] == 1 && test_osd_due[2] == over && !test_osd_removed[2] && own_snap_dr.waits == 1);
    memcpy(engine + 0x20, &engines_at, 8);
    own_snap_drives_put(&out[1], 1, NULL); /* the owner's does not boost: the end that waits here goes */
    assert(test_osd_posts[2] == 1 && test_osd_removed[2] == 1 && !own_snap_dr.lost);
    memcpy(engine + 0x20, &none, 8);
    /* behind the ship's state, and into a world where that travel never began and the start waits for another moment */
    unsigned char state[256] = "pk";
    const int64_t with = own_snap_drives_behind(&t, told, 3, 9, state, 2, sizeof(state));
    assert(with == 2 + 2 * (int64_t)sizeof(own_snap_drive_rec) + 24);
    assert(own_snap_drives_behind(&t, told, 3, 9, state, 2, (size_t)with - 1) == -1);
    engine[OWN_SNAP_DRIVE_ON] = 0;
    memcpy(engine + 0x330, &gone, 4);
    size_t size = (size_t)with;
    assert(own_snap_drives_from(state, &size) && size == 2 && own_snap_dr.told == 2 && !own_snap_dr.absent);
    assert(engine[OWN_SNAP_DRIVE_ON] == 1 && !memcmp(engine + 0x330, &factor, 4) && engine[0x2fd] == 0x77);
    assert(test_osd_removed[0] == 1 && test_osd_posts[0] == 1 && test_osd_due[0] == due &&
           test_osd_removed[1] == 1 && test_osd_posts[1] == 1 && test_osd_due[1] == next_one &&
           own_snap_dr.waits == 2 && !own_snap_dr.lost);
    /* THE FAULT, in two games of 0474: the ship got its wheel behind that, and the factor of its travel was X4's own again. It
     * is told once more then, and only then */
    memcpy(engine + 0x330, &gone, 4);
    own_snap_drives_again(state, (size_t)with, own_snap_wheels());
    assert(!memcmp(engine + 0x330, &gone, 4));
    own_snap_steers_made++;
    own_snap_drives_again(state, (size_t)with, own_snap_wheels() - 1);
    own_snap_steers_made--;
    assert(!memcmp(engine + 0x330, &factor, 4) && !own_snap_dr.lost && own_snap_speeds_n == 1);
    own_snap_speeds_n = 0;
    /* THE FAULT, in two games of kit 0511: the scripts of a ship that had just been told ended, and that stopped its boost on
     * one PC (ends_of.h). What the engine did before goes on, and so does the end that waits for it */
    memcpy(engine + 0x20, &engines_at, 8);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &from, 8);
    own_snap_ends.is = malloc(sizeof(*own_snap_ends.is));
    own_snap_ends.n = own_snap_drive_of(0x701, engine, own_snap_ends.is) == OWN_SNAP_DRIVES;
    const unsigned boosts = test_osd_posts[2];
    assert(own_snap_ends.n == 1 && own_snap_ends.is->start == over);
    memcpy(engine + 0x20, &none, 8);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &never, 8);
    memcpy(engine + OWN_SNAP_DRIVE_UNTIL, &due, 8);
    assert(own_snap_ship_ends(0, 1) == 1 && !memcmp(engine + OWN_SNAP_DRIVE_FROM, &from, 8) &&
           !memcmp(engine + OWN_SNAP_DRIVE_UNTIL, &never, 8) && (unsigned)test_osd_posts[2] == boosts + 1 &&
           test_osd_due[2] == over);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &never, 8);
    assert(!own_snap_ship_ends(0, 1)); /* it is put back once */
    assert(own_snap_ship_ends(0x999, 0) == -1 && !own_snap_ship_ends(0x999, 1)); /* no such ship */
    test_osd_removed[0] = test_osd_removed[1] = test_osd_posts[0] = test_osd_posts[1] = 1;
    size = 2;
    assert(own_snap_drives_from(state, &size) && size == 2 && !own_snap_dr.told); /* nothing told */
    /* told: nothing waits. What waits here goes, and nothing is made */
    own_snap_drive_rec quiet = {0x31, 0, -1.0, 0, 0, 0, 0, 0, -1.0};
    own_snap_drives_put(&quiet, 1, NULL);
    assert(test_osd_removed[0] == 2 && test_osd_removed[1] == 2 && test_osd_posts[0] == 1 && test_osd_posts[1] == 1 &&
           !own_snap_dr.waits);
    memcpy(ship + 0x20, &none, 8);
    own_snap_drives_put(&quiet, 1, NULL);
    assert(test_osd_removed[0] == 2 && test_osd_removed[1] == 2 && test_osd_posts[0] == 1 && test_osd_posts[1] == 1);
    /* a refresh that was due since it was told: a crossing is every PC's and waits for it again, a turn leaves it as it is here */
    own_snap_drive_now = test_osd_now;
    quiet.until = 99.5;
    own_snap_ship_waits(ship, &quiet, 1);
    assert(test_osd_posts[1] == 1);
    quiet.until = 100.5;
    own_snap_ship_waits(ship, &quiet, 1);
    assert(test_osd_posts[1] == 2 && test_osd_due[1] == quiet.until);
    quiet.until = 99.5;
    own_snap_ship_waits(ship, &quiet, 0);
    assert(test_osd_posts[1] == 3 && test_osd_due[1] == quiet.until);
    own_snap_drive_now = own_snap_now;
    /* THE FAULT of docks21-stays, 2,091: the ship's start was told, and the one X4 posts on the player who flies it stood at this
     * PC's own moment, 55 steps later. It goes with the ship's, and away with it */
    static unsigned char flier[0x28];
    uintptr_t own[6] = {0}, own_queue[6] = {0};
    const uintptr_t own_at = (uintptr_t)own_queue;
    const double elsewhere = 33.5;
    own[5] = (uintptr_t)&start;
    memcpy(&own[4], &elsewhere, 8);
    own_queue[4] = (uintptr_t)own;
    own_queue[5] = 1;
    memcpy(flier + 0x20, &own_at, 8);
    test_osd_player = flier;
    own_snap_flier = test_osd_flier;
    test_osd_player_posts = test_osd_player_removed = 0;
    const unsigned starts = test_osd_posts[0];
    quiet.start = due;
    own_snap_ship_waits(ship, &quiet, 1);
    assert(test_osd_posts[0] == starts + 1 && test_osd_due[0] == due);
    assert(test_osd_player_removed == 1 && test_osd_player_posts == 1 && test_osd_player_due == due);
    quiet.start = -1.0;
    own_snap_ship_waits(ship, &quiet, 1);
    assert(test_osd_posts[0] == starts + 1 && test_osd_player_removed == 2 && test_osd_player_posts == 1);
    memcpy(flier + 0x20, &none, 8);
    own_snap_ship_waits(ship, &quiet, 1); /* nothing waits, nothing is told */
    assert(test_osd_player_removed == 2 && test_osd_player_posts == 1);
    own_snap_flier = own_snap_flier_of;
    test_osd_player = NULL;
    /* a sector's turn leaves alone what is in another sector here, and what is nowhere is counted */
    engine[OWN_SNAP_DRIVE_ON] = 0;
    own_snap_drives_put(&out[1], 1, test_osw[2].o);
    assert(!engine[OWN_SNAP_DRIVE_ON] && own_snap_dr.absent == 1);
    /* nor does it take what something newer was told of (quick.h) */
    uint64_t told_since = 0x41;
    const own_snap_newer_list since = {&told_since, 1, 1};
    own_snap_newer_now = &since;
    own_snap_drives_put(&out[1], 1, test_osw[3].o);
    own_snap_newer_now = NULL;
    assert(!engine[OWN_SNAP_DRIVE_ON] && !own_snap_dr.absent);
    own_snap_drives_put(&out[1], 1, test_osw[3].o);
    assert(engine[OWN_SNAP_DRIVE_ON] == 1 && !own_snap_dr.absent);
    /* THE FAULT (test-words-rocks33, 0533): the end of a script stopped this PC's boost between the two last turns. A look
     * finds that, and the start of a travel that waits on one PC alone; */
    const uint64_t moving = own_snap_sum_ramps(&t), busy = own_snap_busy_summed, others = own_snap_engines_taken;
    memcpy(engine + 0x20, &engines_at, 8);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &from, 8);
    const uint64_t boosts_on = own_snap_sum_ramps(&t);
    memcpy(ship + 0x20, &at, 8);
    assert(boosts_on != moving && own_snap_sum_ramps(&t) != boosts_on && own_snap_busy_summed == busy + 3);
    memcpy(ship + 0x20, &none, 8);
    assert(own_snap_sum_ramps(&t) == boosts_on);
    /* and the last turn tells the engine, though its owner's has not changed, once: not when it is among the changed ones */
    own_snap_turn.drives = NULL;
    own_snap_turn.ndrives = 0;
    assert(own_snap_turn_engines(&t, told + 2, 1) && !own_snap_turn.ndrives);
    assert(own_snap_turn_engines(&t, told, 2) && own_snap_turn.ndrives == 1 && own_snap_turn.drives->key == 0x41 &&
           own_snap_turn.drives->on == (OWN_SNAP_DRIVE_STILL | 1u) && own_snap_turn.drives->start == over);
    const own_snap_drive_rec still = *own_snap_turn.drives;
    free(own_snap_turn.drives);
    own_snap_turn.drives = NULL;
    own_snap_turn.ndrives = 0;
    own_snap_drives_put(&still, 1, NULL);
    assert(own_snap_engines_taken == others); /* it was so here, too */
    memcpy(engine + 0x20, &none, 8);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &never, 8);
    memcpy(engine + OWN_SNAP_DRIVE_UNTIL, &due, 8);
    const unsigned ends_put = test_osd_posts[2];
    own_snap_drives_put(&still, 1, NULL);
    assert(own_snap_engines_taken == others + 1 && !memcmp(engine + OWN_SNAP_DRIVE_FROM, &from, 8) &&
           !memcmp(engine + OWN_SNAP_DRIVE_UNTIL, &never, 8) && engine[OWN_SNAP_DRIVE_ON] == 1 &&
           test_osd_posts[2] == ends_put + 1 && test_osd_due[2] == over && !own_snap_dr.absent);
    memcpy(engine + 0x20, &engines_at, 8);
    assert(own_snap_sum_ramps(&t) == boosts_on);
    memcpy(engine + 0x20, &none, 8);
    memcpy(engine + OWN_SNAP_DRIVE_FROM, &never, 8);
    own_snap_engines_taken = others;
    own_snap_busy_summed = busy;
    out[1].key = 0x77;
    own_snap_drives_put(&out[1], 1, NULL);
    assert(own_snap_dr.absent == 1);
    /* a weapon: its next mode update, last shot, magazine and that it is out go with a ship and are in no sum; asked for by
     * itself, it is all there is */
    const uintptr_t is_gun = (uintptr_t)X4P(0x2b6e910), no_turret = (uintptr_t)X4P(0x2b68278);
    const double next = 77.25;
    memcpy(engine, &is_gun, 8);
    memcpy(engine + JOIN_TURT_NEXT, &next, 8);
    const double shot = 44.5;
    const uint32_t left = 5, fewer = 4;
    const unsigned char is_out = 1, is_in = 0;
    memset(engine + OWN_SNAP_AIM_CONTROLLER, 0, 8); /* it aims at nobody and rests: test_aims_of.h */
    memset(engine + JOIN_IKV_CONTAINER, 0, 8);
    engine[JOIN_GUN_AIMING] = 0;
    memcpy(engine + JOIN_SHOOT_LASTSHOT, &shot, 8);
    memcpy(engine + OWN_SNAP_GUN_LEFT, &left, 4);
    memcpy(engine + OWN_SNAP_GUN_OUT, &is_out, 1);
    sums[1].hash = 6;
    own_snap_drives_sum(&t, sums, 2);
    assert(sums[1].hash == 6 && own_snap_drives_tell(&t, told, 3, moves, out) == 1 && out[0].key == 0x31);
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, out) == 1 && out[0].key == 0x41 && out[0].start == next);
    assert(out[0].from == shot && out[0].travel == left && out[0].on == (OWN_SNAP_GUN_AIM_TOLD | 1u));
    /* a sector's row names it while that lies ahead, and counts it when there is no room */
    char ahead[96] = "x";
    own_snap_due_guns_put(&t, 76.0, ahead, sizeof(ahead));
    assert(!strcmp(ahead, "x due_guns=41:1.25+0"));
    ahead[1] = 0;
    own_snap_due_guns_put(&t, next, ahead, sizeof(ahead));
    assert(!strcmp(ahead, "x due_guns=+0"));
    ahead[1] = 0;
    own_snap_due_guns_put(&t, 76.0, ahead, 70);
    assert(!strcmp(ahead, "x due_guns=+1"));
    /* a sector's row has a number for them; when each is updated next is another one's */
    const uint64_t guns = own_snap_guns_sum(&t);
    memcpy(engine + JOIN_TURT_NEXT, &never, 8);
    assert(guns && own_snap_guns_sum(&t) == guns);
    memcpy(engine + JOIN_TURT_NEXT, &next, 8);
    memcpy(engine + OWN_SNAP_GUN_LEFT, &fewer, 4);
    assert(own_snap_guns_sum(&t) != guns);
    memcpy(engine + OWN_SNAP_GUN_LEFT, &left, 4);
    /* and so has whether a turret is folded out, which goes with the rest */
    engine[OWN_SNAP_TURRET_DEPLOYED] = 1;
    assert(own_snap_guns_sum(&t) != guns && own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, out) == 1 &&
           out[0].on == (OWN_SNAP_GUN_DEPLOYED | OWN_SNAP_GUN_AIM_TOLD | 1u));
    const own_snap_drive_rec deployed = out[0];
    const uint64_t deployed_taken = own_snap_deployed_taken, taken_before = own_snap_guns_taken;
    engine[OWN_SNAP_TURRET_DEPLOYED] = 0;
    engine[OWN_SNAP_GUN_OUT] = 0;
    own_snap_drives_put(&deployed, 1, NULL);
    assert(engine[OWN_SNAP_TURRET_DEPLOYED] == 1 && engine[OWN_SNAP_GUN_OUT] == 1 && !own_snap_dr.absent &&
           own_snap_deployed_taken == deployed_taken + 1);
    own_snap_drives_put(&deployed, 1, NULL);
    assert(own_snap_deployed_taken == deployed_taken + 1);
    /* a weapon is taken all the same, for what was told since says nothing of weapons */
    engine[OWN_SNAP_GUN_OUT] = 0;
    own_snap_newer_now = &since;
    own_snap_drives_put(&deployed, 1, NULL);
    own_snap_newer_now = NULL;
    assert(engine[OWN_SNAP_GUN_OUT] == 1 && !own_snap_dr.absent);
    /* a weapon that is no turret ends before that byte: it is not read there, and not written */
    memcpy(engine, &no_turret, 8);
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, out) == 1 && out[0].on == (OWN_SNAP_GUN_AIM_TOLD | 1u));
    engine[OWN_SNAP_TURRET_DEPLOYED] = 0;
    own_snap_drives_put(&deployed, 1, NULL);
    assert(!engine[OWN_SNAP_TURRET_DEPLOYED] && own_snap_deployed_taken == deployed_taken + 1);
    memcpy(engine, &is_gun, 8);
    assert(own_snap_guns_sum(&t) == guns);
    /* what a weapon is set to, of every kind */
    const uint32_t set_to_tow = 13, set_to_attack = 11;
    const uint64_t modes_taken = own_snap_modes_taken;
    uint32_t set_to = set_to_tow;
    memcpy(engine + OWN_SNAP_GUN_MODE, &set_to_tow, 4);
    assert(own_snap_guns_sum(&t) != guns && own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, out) == 1 &&
           out[0].on == (set_to_tow << OWN_SNAP_GUN_MODE_AT | OWN_SNAP_GUN_AIM_TOLD | 1u));
    memcpy(engine + OWN_SNAP_GUN_MODE, &set_to_attack, 4);
    own_snap_drives_put(out, 1, NULL);
    memcpy(&set_to, engine + OWN_SNAP_GUN_MODE, 4);
    assert(set_to == set_to_tow && own_snap_modes_taken == modes_taken + 1 && !engine[OWN_SNAP_TURRET_DEPLOYED]);
    own_snap_drives_put(out, 1, NULL);
    assert(own_snap_modes_taken == modes_taken + 1);
    memset(engine + OWN_SNAP_GUN_MODE, 0, 4);
    assert(own_snap_guns_sum(&t) == guns);
    test_osd_gun_loads(engine, &t, guns);
    test_osd_gun_heat(engine, &t, guns);
    own_snap_modes_taken = modes_taken;
    own_snap_deployed_taken = deployed_taken;
    own_snap_guns_taken = taken_before;
    /* a sector that is handed over tells the refresh of every ship beside it */
    memcpy(ship + 0x20, &at, 8);
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS | OWN_SNAP_SHIPS, out) == 2 && out[0].key == 0x31 &&
           out[0].until == next_one && out[1].key == 0x41);
    memcpy(ship + 0x20, &none, 8);
    assert(own_snap_drives_behind(&t, told, 3, 9, state, 2, sizeof(state)) == with);
    memcpy(engine + JOIN_TURT_NEXT, &never, 8);
    memcpy(engine + JOIN_SHOOT_LASTSHOT, &never, 8);
    memcpy(engine + OWN_SNAP_GUN_LEFT, &fewer, 4);
    memcpy(engine + OWN_SNAP_GUN_OUT, &is_in, 1);
    size = (size_t)with;
    const uint64_t guns_taken = own_snap_guns_taken;
    assert(own_snap_drives_from(state, &size) && own_snap_dr.told == 2 && !own_snap_dr.absent &&
           !memcmp(engine + JOIN_TURT_NEXT, &next, 8) && own_snap_guns_sum(&t) == guns &&
           own_snap_guns_taken == guns_taken + 1);
    size = (size_t)with;
    assert(own_snap_drives_from(state, &size) && own_snap_guns_taken == guns_taken + 1);
    /* a weapon that is no turret ends before that time: it is not read there, and not written */
    memcpy(engine, &no_turret, 8);
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, out) == 1 && out[0].start == -1.0 && out[0].from == shot);
    memcpy(engine + JOIN_TURT_NEXT, &never, 8);
    size = (size_t)with;
    assert(own_snap_drives_from(state, &size) && !memcmp(engine + JOIN_TURT_NEXT, &never, 8));
    memcpy(engine, &is_gun, 8);
    memcpy(engine + JOIN_TURT_NEXT, &next, 8);
    own_snap_guns_taken = guns_taken;
    /* what a gun keeps is in a crossing's row in plain numbers: the barrel, whether it aims, the ship's place among its guns */
    char keeps[3][48] = {"", "", ""};
    uint64_t lists[OWN_SNAP_LISTS_CURSOR / 8 + 1] = {0};
    const uintptr_t lists_at = (uintptr_t)lists, no_lists = 0;
    const uint64_t second = 1;
    unsigned char gun_was[OWN_SNAP_GUN_CONTROLLER + 8 - OWN_SNAP_GUN_BARRELS]; /* it was an engine before */
    memcpy(gun_was, engine + OWN_SNAP_GUN_BARRELS, sizeof(gun_was));
    memset(engine + OWN_SNAP_GUN_BARRELS, 0, sizeof(gun_was));
    own_snap_kept_put(keeps[0], sizeof(keeps[0]), &t);
    lists[OWN_SNAP_LISTS_CURSOR / 8] = 25;
    memcpy(engine + OWN_SNAP_GUN_BARRELS + 8, &second, 8);
    memcpy(engine + OWN_SNAP_GUN_CONTROLLER, &lists_at, 8);
    memcpy(ship + OWN_SNAP_SHIP_GUN_LISTS, &lists_at, 8);
    own_snap_kept_put(keeps[1], sizeof(keeps[1]), &t);
    memcpy(engine + OWN_SNAP_GUN_BARRELS, &second, 8);
    own_snap_kept_put(keeps[2], sizeof(keeps[2]), &t);
    assert(!strcmp(keeps[0], " kept=0:0000/0/0") && !strncmp(keeps[1], " kept=1:", 8) && !strcmp(keeps[1] + 12, "/1/25") &&
           strcmp(keeps[1], keeps[2]));
    memcpy(engine + OWN_SNAP_GUN_BARRELS, gun_was, sizeof(gun_was));
    memcpy(ship + OWN_SNAP_SHIP_GUN_LISTS, &no_lists, 8);
    /* two digits for each part: one apart shows where */
    const uint32_t one[3] = {1, 2, 3}, other[3] = {1, 9, 3};
    char row[2][16] = {"a", "a"};
    own_snap_marks_put(row[0], sizeof(row[0]), "b", one, sizeof(one), 4);
    own_snap_marks_put(row[1], sizeof(row[1]), "b", other, sizeof(other), 4);
    assert(strlen(row[0]) == 10 && !strncmp(row[0], "a b=", 4) && !strncmp(row[0], row[1], 6) &&
           strncmp(row[0] + 6, row[1] + 6, 2) && !strcmp(row[0] + 8, row[1] + 8));
    /* who attacked it last goes by itself, once it was attacked, and with a ship that crosses; one that is no more is
     * nobody */
    own_snap_drive_rec hits[3];
    own_snap_hit_rec hit;
    const uint64_t by = 0x600, no_more = 0x999, nobody = 0;
    const double attacked[3] = {512.5, 512.5, -1.0}, not_yet[3] = {-1.0, -1.0, -1.0};
    const double on_purpose[3] = {-1.0, -1.0, 512.5};
    const uint32_t method = 7;
    uint64_t foes = 1;
    assert(!own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_HITS, hits) && !own_snap_hits_sum(&t, &foes) && !foes);
    memcpy(engine + JOIN_ATTK_TIMES, not_yet, 24);
    assert(!own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_HITS, hits));
    /* on purpose alone: each PC's own, so it is told, and no part of the number that must be alike */
    memcpy(engine + JOIN_ATTK_TIMES, on_purpose, 24);
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_HITS, hits) == 1 && !own_snap_hits_sum(&t, &foes) && foes);
    memcpy(engine + JOIN_ATTK_TIMES, attacked, 24);
    memcpy(engine + JOIN_ATTK_ATTACKER, &no_more, 8);
    memcpy(engine + OWN_SNAP_HIT_SHIP, &by, 8);
    memcpy(engine + JOIN_ATTK_METHOD, &method, 4);
    assert(own_snap_drives_tell(&t, told, 3, OWN_SNAP_HITS, hits) == 1 &&
           !own_snap_drives_tell(&t, told, 2, OWN_SNAP_HITS, hits + 1));
    memcpy(&hit, &hits[0], sizeof(hit));
    assert(hit.key == 0x41 && hit.mark == OWN_SNAP_HIT_MARK && hit.method == method && !hit.attacker &&
           hit.times[0] == 512.5);
    const uint64_t attacks = own_snap_hits_sum(&t, &foes), named = foes;
    /* when and who are two numbers */
    memcpy(engine + JOIN_ATTK_METHOD, &nobody, 4);
    assert(own_snap_hits_sum(&t, &foes) == attacks && foes != named);
    memcpy(engine + JOIN_ATTK_METHOD, &method, 4);
    assert(attacks && named && own_snap_drives_behind(&t, told, 3, 9, state, 2, sizeof(state)) ==
                              with + (int64_t)sizeof(own_snap_drive_rec));
    memcpy(engine + JOIN_ATTK_TIMES, not_yet, 24);
    size = (size_t)with + sizeof(own_snap_drive_rec);
    const uint64_t hits_taken = own_snap_hits_taken;
    assert(own_snap_drives_from(state, &size) && size == 2 && own_snap_dr.told == 3 && !own_snap_dr.absent);
    assert(own_snap_hits_taken == hits_taken + 1 && !memcmp(engine + JOIN_ATTK_TIMES, attacked, 24) &&
           !memcmp(engine + JOIN_ATTK_ATTACKER, &nobody, 8) && !memcmp(engine + JOIN_ATTK_METHOD, &method, 4) &&
           own_snap_hits_sum(&t, &foes) == attacks && foes == named);
    /* a ship that was hit behind the writing of a crossing, and never before: no record says so, and it goes back; what has a record,
     * and what is no ship, does not */
    unsigned char ship_was[8], hit_was[0x30];
    const uintptr_t is_ship = (uintptr_t)X4P(join_attk_vt[0]);
    memcpy(ship_was, ship, 8);
    memcpy(hit_was, ship + JOIN_ATTK_ATTACKER, sizeof(hit_was));
    memcpy(ship, &is_ship, 8);
    memcpy(ship + JOIN_ATTK_TIMES, attacked, 24);
    own_snap_drive_rec crosses[2] = {{.key = 0x31}, {.key = 0x41}};
    own_snap_hit_rec said = {.key = 0x31, .mark = OWN_SNAP_HIT_MARK};
    memcpy(engine + JOIN_ATTK_TIMES, attacked, 24);
    memcpy(&crosses[1], &said, sizeof(said));
    own_snap_hits_unsaid(crosses, 2);
    assert(!memcmp(ship + JOIN_ATTK_TIMES, attacked, 24));
    crosses[1] = (own_snap_drive_rec){.key = 0x41};
    own_snap_hits_unsaid(crosses, 2);
    assert(!memcmp(ship + JOIN_ATTK_TIMES, not_yet, 24) && !memcmp(engine + JOIN_ATTK_TIMES, attacked, 24));
    memcpy(ship + JOIN_ATTK_ATTACKER, hit_was, sizeof(hit_was));
    memcpy(ship, ship_was, 8);
    /* a turn leaves what is in another sector alone */
    memcpy(engine + JOIN_ATTK_TIMES, not_yet, 24);
    own_snap_drives_put(hits, 1, test_osw[2].o);
    assert(own_snap_dr.absent == 1 && !memcmp(engine + JOIN_ATTK_TIMES, not_yet, 24));
    memset(engine + JOIN_ATTK_ATTACKER, 0, 0x30);
    own_snap_hits_taken = hits_taken;
    test_hard_ships();
    /* THE FAULT: somebody asked on one PC what a ship without an autopilot can do, and its engine kept the moment. With one it
     * is worked out in the same steps everywhere, and the moment counts; the factor always does */
    unsigned char *const pilot = test_osb_agent, *const wheel = test_osb_wheel;
    const uintptr_t steers = (uintptr_t)X4P(JOIN_NAV_VTABLE);
    unsigned char zone[8], controller[8];
    memcpy(engine, &is_engine, 8); /* no gun any more */
    memcpy(zone, engine + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(controller, ship + JOIN_CONTROLLER, 8);
    memcpy(test_osb_wheel, &steers, 8);
    memcpy(test_osb_wheel + 0x40, &pilot, 8);
    memcpy(engine + OWN_SNAP_PARENT_OFFSET, &ship, 8);
    for (unsigned flies = 0; flies < 2; flies++) {
        const double asked = from + 9.0;
        const uint64_t rested = own_snap_rests_out;
        memcpy(ship + JOIN_CONTROLLER, flies ? (const void *)&wheel : (const void *)&none, 8);
        memcpy(engine + 0x338, &from, 8);
        const uint64_t before = own_snap_sum_ramps(&t);
        memcpy(engine + 0x338, &asked, 8);
        assert((own_snap_sum_ramps(&t) == before) == !flies && own_snap_rests_out == rested + (flies ? 0u : 2u));
        memcpy(engine + 0x338, &from, 8);
        memcpy(engine + 0x330, &gone, 4);
        assert(own_snap_sum_ramps(&t) != before);
        memcpy(engine + 0x330, &factor, 4);
    }
    memcpy(engine + OWN_SNAP_PARENT_OFFSET, zone, 8);
    memcpy(ship + JOIN_CONTROLLER, controller, 8);
    memcpy(engine, &was, 8);
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    join_evqt_type = type;
    join_evqt_post = post;
    join_evqt_remove = removes;
    join_flight_alloc = alloc;
    own_snap_drive_class = own_snap_is_class;
}
#include "session/own_snap/tests/test_folds_of.h"
#include "session/own_snap/tests/test_aims_of.h"
/* The sums of the physics' bodies (own_snap/bodies_of.h): one for each piece, whatever the order. */
static void test_own_snap_bodies(void) {
    join_body_rec first = {.portable = 0x31, .which = 0, .pad = 1}, second = {.portable = 0x71, .which = 1};
    own_snap_body_sums here, there;
    for (unsigned i = 0; i < 8; i++) {
        first.pose[i] = 0x3f000000u + i;
        first.pre[i] = 0x40000000u + i;
    }
    for (unsigned i = 0; i < 23; i++) {
        first.motion[i] = 0x3e000000u + i;
    }
    memset(&here, 0, sizeof(here));
    own_snap_body_add(&first, 5, &here);
    own_snap_body_add(&second, 5, &here);
    memset(&there, 0, sizeof(there));
    own_snap_body_add(&second, 5, &there);
    /* the fourth of three numbers says nothing */
    first.pose[3] ^= 1u;
    first.pre[3] ^= 1u;
    first.motion[3] ^= 1u;
    first.motion[11] ^= 1u;
    join_body_rec same = first;
    own_snap_body_sums other = there;
    own_snap_body_add(&same, 5, &there);
    assert(!memcmp(&here, &there, sizeof(here)) && here.all == 2 && here.moving == 1);
    /* another scene, place, speed, mass or step is another sum of that piece alone */
    uint32_t *const words[OWN_SNAP_BODY_PIECES] = {
            [OWN_SNAP_BODY_PLACE] = &same.pose[4],
            [OWN_SNAP_BODY_SPEED] = &same.motion[17],
            [OWN_SNAP_BODY_MASS] = &same.motion[12],
            [OWN_SNAP_BODY_STEP] = &same.delta[0]};
    for (unsigned piece = 0; piece < OWN_SNAP_BODY_PIECES; piece++) {
        there = other;
        if (words[piece]) {
            *words[piece] ^= 1u;
        }
        own_snap_body_add(&same, words[piece] ? 5 : 6, &there);
        for (unsigned i = 0; i < OWN_SNAP_BODY_PIECES; i++) {
            assert((there.sums[i] != here.sums[i]) == (i == piece));
        }
        /* and the thing's mark says whose, but for the scene */
        assert(!memcmp(there.marks, here.marks, sizeof(here.marks)) == (piece == OWN_SNAP_BODY_SCENE));
        assert(!memcmp(there.speeds, here.speeds, sizeof(here.speeds)) == (piece != OWN_SNAP_BODY_SPEED));
        if (words[piece]) {
            *words[piece] ^= 1u;
        }
    }
}
/* One that came nowhere and is pushed all the same has its name; one that came somewhere has none, nor has one at
 * rest, nor one whose zeros have a sign. */
static void test_own_snap_body_rests(void) {
    own_snap_body_sums there;
    memset(&there, 0, sizeof(there));
    join_body_rec rest = {.portable = 0x51, .which = 1};
    own_snap_body_add(&rest, 5, &there);
    rest.motion[1] = rest.motion[17] = 0x80000000u;
    own_snap_body_add(&rest, 5, &there);
    assert(!there.rests);
    rest.motion[17] = 0x3f800000u;
    own_snap_body_add(&rest, 5, &there);
    rest.delta[2] = 0x3f800000u;
    own_snap_body_add(&rest, 5, &there);
    assert(there.rests == 1 && there.rest[0].key == 0x51 && there.rest[0].which == 1);
    assert(!there.rest[0].speed && there.rest[0].push);
}

/* What a ship tows and when a wreck goes (own_snap/tows_of.h): the ship 0x31 of the walk's world and the thing 0x41 of the
 * other sector. The connection as X4 has it: lists, one for each kind, and in a node the other end. */
static struct {
    uint64_t all[2], lists[OWN_SNAP_TOW_KIND][3], end[2], node[5], other[4];
    unsigned char controller[0xd0];
    unsigned begun, ended, stopped, claimed, emptied, unposted[2], posted[2];
    unsigned is_rock, is_crate, held, took, taken, cut;
    uint64_t *waits; /* the count of what waits for the thing: X4 sets its end anew when a tow ends */
    uint64_t *ends;  /* and the moment of it */
    double due[2];
    uint32_t why;
    uint64_t by;
} test_tow;
static unsigned char test_tow_gun[8];
static int test_tow_class(const unsigned char *object, unsigned klass) {
    return klass == OWN_SNAP_TOW_GUN_CLASS ? object == test_tow_gun
           : klass == OWN_SNAP_HOLD_CLASS  ? test_tow.is_rock && object == test_osw[8].o
           : klass == OWN_SNAP_HOLD_CRATE  ? test_tow.is_crate && object == test_osw[8].o
                                           : test_osd_class(object, klass);
}
static void test_hold_does(unsigned char *ship, unsigned char *rock, uint64_t key) {
    assert(ship == test_osw[5].o && rock == test_osw[8].o && key == 0x41);
    memcpy(rock + OWN_SNAP_PARENT_OFFSET, &ship, 8);
    test_tow.held++;
}
static void test_tow_cut(unsigned char *ship, unsigned char *end, uint64_t key) {
    assert(ship == test_osw[5].o && key == 0x31 && end == (unsigned char *)test_tow.node + 0x10);
    test_tow.end[0] = (uintptr_t)test_tow.end;
    test_tow.cut++;
}
static void test_tow_stays(unsigned char *ship, unsigned char *end, uint64_t key) {
    (void)ship;
    (void)end;
    (void)key;
    test_tow.cut++;
}
static void test_tow_does(unsigned char *ship, unsigned char *thing, uint64_t key) {
    if (ship == test_osw[7].o) { /* stands for a second ship: its rope is no matter here */
        assert(key == 0x40 && thing == test_osw[8].o);
        test_tow.begun++;
        return;
    }
    assert(ship == test_osw[5].o && key == 0x31 && (!thing || thing == test_osw[8].o));
    test_tow.end[0] = thing ? (uintptr_t)test_tow.node : (uintptr_t)test_tow.end;
    test_tow.begun += thing != NULL;
    test_tow.ended += thing == NULL;
    if (!thing && test_tow.waits) {
        const double anew = 1900.0;
        *test_tow.waits = 2;
        memcpy(test_tow.ends, &anew, 8);
    }
}
static uint32_t test_tow_type(uint32_t vtable) {
    assert(vtable == OWN_SNAP_TOW_GOES || vtable == X4_RVA_KILL_CHECK_EVENT_VTABLE);
    return vtable == OWN_SNAP_TOW_GOES ? 0xebu : 0xecu;
}
static void test_tow_remove(void *source, int type, double before) {
    if (type == OWN_SNAP_HOLD_TOOK || type == OWN_SNAP_HOLD_TAKEN) {
        assert(source == test_osw[type == OWN_SNAP_HOLD_TOOK ? 5 : 8].o && before == 100.0);
        test_tow.took += type == OWN_SNAP_HOLD_TOOK;
        test_tow.taken += type == OWN_SNAP_HOLD_TAKEN;
        return;
    }
    if (type == OWN_SNAP_TOW_STOPPED || type == OWN_SNAP_TOW_CLAIMED ||
        type == OWN_SNAP_TOW_GUN_EMPTY) { /* only what this very call raised */
        assert(source == test_osw[type == OWN_SNAP_TOW_CLAIMED ? 8 : 5].o && before == 100.0);
        test_tow.emptied += type == OWN_SNAP_TOW_GUN_EMPTY;
        test_tow.stopped += type == OWN_SNAP_TOW_STOPPED;
        test_tow.claimed += type == OWN_SNAP_TOW_CLAIMED;
        return;
    }
    assert((source == test_osw[8].o || source == test_osw[5].o) && before < 0.0 && (type == 0xeb || type == 0xec));
    test_tow.unposted[type - 0xeb]++;
}
static void test_tow_post(void *source, void *event, double time, char immediate) {
    uintptr_t is = 0;
    memcpy(&is, event, 8);
    const unsigned which = is == (uintptr_t)X4P(OWN_SNAP_TOW_GOES) ? 0 : 1;
    assert((source == test_osw[8].o || source == test_osw[5].o) && !immediate &&
           (!which || is == (uintptr_t)X4P(X4_RVA_KILL_CHECK_EVENT_VTABLE)));
    if (!which) {
        memcpy(&test_tow.why, (unsigned char *)event + OWN_SNAP_TOW_GOES_WHY, 4);
        memcpy(&test_tow.by, (unsigned char *)event + OWN_SNAP_TOW_GOES_BY, 8);
    }
    test_tow.posted[which]++;
    test_tow.due[which] = time;
    free(event);
}
static void test_own_snap_tows(void) {
    unsigned char *const ship = test_osw[5].o, *const thing = test_osw[8].o, *controller = test_tow.controller;
    const uintptr_t tows = (uintptr_t)X4P(OWN_SNAP_TOW_CONTROLLER), drifts = (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE);
    const uint64_t by = 0x601, taken = own_snap_tows_taken, none = own_snap_tows_none, nothing = 0;
    const uint32_t wreck = 1, lives = 0;
    uint32_t (*type)(uint32_t) = join_evqt_type;
    void (*post)(void *, void *, double, char) = join_evqt_post;
    void (*removes)(void *, int, double) = join_evqt_remove;
    void *(*alloc)(size_t) = join_flight_alloc;
    unsigned char place[8], other[8];
    join_id_rec ids[2] = {{0x601, 0x31, WORLD_KEY_SAVED, 0}, {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    join_tables t;
    own_snap_drive_rec out[2];
    own_snap_tow_rec told, r;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    memset(&test_tow, 0, sizeof(test_tow));
    join_evqt_type = test_tow_type;
    join_evqt_post = test_tow_post;
    join_evqt_remove = test_tow_remove;
    join_flight_alloc = test_osd_alloc;
    own_snap_drive_class = test_tow_class;
    own_snap_drive_now = test_osd_now;
    memcpy(place, thing + JOIN_CONTROLLER, 8);
    /* a ship without a gun that tows has no record, one that has it tells that it tows nothing */
    const unsigned char *guns[2] = {test_osw[8].o, test_tow_gun};
    uint64_t kinds[OWN_SNAP_TOW_FIRST + 2u][4] = {{0}}, children[3] = {0, (uintptr_t)kinds, (uintptr_t)(kinds + 5)};
    const uintptr_t under = (uintptr_t)children;
    uintptr_t none_under = 0;
    memcpy(&none_under, ship + X4_OFF_COMPONENT_CHILDREN, 8);
    memcpy(ship + X4_OFF_COMPONENT_CHILDREN, &under, 8);
    kinds[6][0] = (uintptr_t)guns;
    kinds[6][1] = (uintptr_t)(guns + 2);
    assert(!own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out) && !own_snap_tows_sum(&t));
    children[2] = (uintptr_t)(kinds + 7);
    kinds[6][1] = (uintptr_t)(guns + 1);
    assert(!own_snap_tow_guns(ship));
    kinds[6][1] = (uintptr_t)(guns + 2);
    own_snap_tow_does = test_tow_does;
    own_snap_tow_cut = test_tow_cut;
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out) == 1);
    memcpy(&told, &out[0], sizeof(told));
    assert(told.key == 0x31 && told.mark == OWN_SNAP_TOW_MARK && !told.thing && !told.goes);
    const uint64_t alone = own_snap_tows_sum(&t);
    /* with the connection, and the thing's controller that names the ship, it tows */
    const uintptr_t all = (uintptr_t)test_tow.all;
    memcpy(ship + X4_OFF_COMPONENT_CONNECTIONS, &all, 8);
    test_tow.all[0] = (uintptr_t)test_tow.lists;
    test_tow.all[1] = (uintptr_t)(test_tow.lists + OWN_SNAP_TOW_KIND);
    test_tow.lists[OWN_SNAP_TOW_KIND - 1u][0] = (uintptr_t)test_tow.end;
    test_tow.end[0] = test_tow.node[0] = (uintptr_t)test_tow.end;
    test_tow.node[OWN_SNAP_TOW_OTHER / 8u] = (uintptr_t)test_tow.other;
    test_tow.other[OWN_SNAP_TOW_WHOSE / 8u] = (uintptr_t)thing;
    memcpy(controller, &tows, 8);
    memcpy(controller + OWN_SNAP_TOW_BY, &by, 8);
    memcpy(thing + JOIN_CONTROLLER, &controller, 8);
    assert(!own_snap_tow_of(ship)); /* an empty list */
    test_tow.end[0] = (uintptr_t)test_tow.node;
    assert(own_snap_tow_of(ship) == thing);
    assert(!own_snap_tow_along(ship)); /* it lies in another sector, and does not come along */
    memcpy(controller + OWN_SNAP_TOW_BY, &nothing, 8);
    assert(!own_snap_tow_of(ship)); /* another ship's */
    memcpy(controller + OWN_SNAP_TOW_BY, &by, 8);
    memcpy(controller, &drifts, 8);
    assert(!own_snap_tow_of(ship)); /* it drifts */
    memcpy(controller, &tows, 8);
    test_tow.all[1] -= 1u;
    assert(!own_snap_tow_of(ship)); /* no list of that kind */
    test_tow.all[1] += 1u;
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out) == 1);
    memcpy(&r, &out[0], sizeof(r));
    assert(r.key == 0x31 && r.thing == 0x41 && own_snap_tows_sum(&t) != alone);
    /* told: nothing. The tow ends, and nobody hears it; then the owner's begins again; once more changes nothing */
    own_snap_tows_put(&told, 1, NULL);
    assert(test_tow.ended == 1 && test_tow.stopped == 1 && test_tow.emptied == 1 && !own_snap_tow_of(ship) &&
           own_snap_tows_sum(&t) == alone);
    own_snap_tows_put(&told, 1, NULL);
    assert(test_tow.ended == 1 && own_snap_tows_taken == taken + 1);
    own_snap_tows_put(&r, 1, test_osw[3].o); /* another sector's turn leaves it alone */
    assert(!test_tow.begun);
    own_snap_tows_put(&r, 1, NULL); /* and no rope goes from one sector into another */
    assert(!test_tow.begun && own_snap_tows_none == none + 1);
    own_snap_tows_none = none;
    memcpy(other, thing + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, ship + OWN_SNAP_PARENT_OFFSET, 8);
    own_snap_tows_put(&r, 1, NULL);
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.begun == 1 && test_tow.claimed == 1 && own_snap_tow_of(ship) == thing && own_snap_tows_none == none &&
           own_snap_tows_taken == taken + 2);
    assert(own_snap_tow_along(ship) == thing); /* the state of the ship has it, too */
    /* what is not here cannot be towed: the old tow ends, and it is counted */
    r.thing = 0x77;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.begun == 1 && test_tow.ended == 2 && own_snap_tows_none == none + 1);
    /* the records of the engines leave these to that */
    own_snap_drives_put(&r, 1, NULL);
    assert(own_snap_dr.told == 1 && !own_snap_dr.absent && test_tow.ended == 2);
    own_snap_drives_put(&r, 1, test_osw[3].o);
    assert(own_snap_dr.absent == 1);
    /* a wreck: when it goes and why, and when X4 looks at it */
    uint64_t goes[5] = {(uintptr_t)X4P(OWN_SNAP_TOW_GOES)}, looks[3] = {(uintptr_t)X4P(X4_RVA_KILL_CHECK_EVENT_VTABLE)};
    uint64_t events[2][6] = {{0}}, queue[6] = {0};
    const double when[2] = {500.5, 300.25}, over = 99.0;
    const uint32_t why = 14;
    memcpy(&goes[3], &why, 4);
    goes[4] = by;
    events[0][2] = (uintptr_t)events[1];
    events[1][0] = (uintptr_t)events[0];
    memcpy(&events[0][4], &when[1], 8);
    events[0][5] = (uintptr_t)looks;
    memcpy(&events[1][4], &when[0], 8);
    events[1][5] = (uintptr_t)goes;
    queue[4] = (uintptr_t)events[0];
    queue[5] = 2;
    const uintptr_t at = (uintptr_t)queue;
    uintptr_t was = 0;
    memcpy(&was, thing + 0x20, 8);
    /* what floats has X4's time, too; when nothing waits it is nothing to tell */
    queue[5] = 0;
    memcpy(thing + 0x20, &at, 8);
    assert(!own_snap_tow_rec_of(0x41, thing, &r));
    queue[5] = 1; /* X4 only looks at it: a zone */
    assert(!own_snap_tow_rec_of(0x41, thing, &r));
    queue[5] = 2;
    assert(own_snap_tow_rec_of(0x41, thing, &r) && r.goes && r.ends == when[0] && r.why == why);
    memcpy(thing + OWN_SNAP_TOW_STATE, &wreck, 4);
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out) == 2);
    memcpy(&r, &out[1], sizeof(r));
    assert(r.key == 0x41 && r.goes && r.ends == when[0] && r.looks == when[1] && r.why == why && r.by == 0x31 && !r.thing);
    own_snap_tows_put(&r, 1, NULL);
    assert(!test_tow.unposted[0] && !test_tow.unposted[1]); /* as it is here */
    r.ends = 700.0;
    r.looks = -1.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.unposted[0] == 1 && test_tow.posted[0] == 1 && test_tow.due[0] == 700.0 && test_tow.why == why &&
           test_tow.by == by && test_tow.unposted[1] == 1 && !test_tow.posted[1]);
    /* the same moment, but by nobody */
    r.ends = when[0];
    r.by = 0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.unposted[0] == 2 && test_tow.posted[0] == 2 && test_tow.due[0] == when[0] && !test_tow.by);
    test_tow.unposted[0] = test_tow.unposted[1] = test_tow.posted[0] = 1;
    /* what was due since it was told stays as it is here: that it is gone is told */
    r.ends = r.looks = over;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.unposted[0] == 1 && test_tow.unposted[1] == 1);
    /* THE FAULT (share-audit): told before its end was asked for, and taken in behind it: the end stays */
    r.ends = r.looks = -1.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.unposted[0] == 1 && test_tow.unposted[1] == 1 && test_tow.posted[0] == 1);
    /* none waits here */
    queue[5] = 0;
    r.ends = 700.0;
    r.looks = 650.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.unposted[0] == 1 && test_tow.posted[0] == 2 && test_tow.unposted[1] == 1 && test_tow.posted[1] == 1 &&
           test_tow.due[1] == 650.0);
    memcpy(thing + 0x20, &was, 8);
    assert(!own_snap_tow_rec_of(0x41, thing, &r)); /* a wreck's part for which nothing waits */
    memcpy(thing + OWN_SNAP_TOW_STATE, &lives, 4);
    /* another PC made what floats with the turn: it goes when it does at its owner */
    r.key = 0x41;
    r.goes = 1;
    r.mark = OWN_SNAP_TOW_MARK;
    r.ends = 800.0;
    r.looks = -1.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.posted[0] == 3 && test_tow.due[0] == 800.0);
    memcpy(ship + X4_OFF_COMPONENT_CHILDREN, &none_under, 8);
    /* THE FAULT (share-audit): a drone lives on until it is put away, and its owner alone knew when */
    assert(!own_snap_tow_rec_of(0x31, ship, &r) && !r.goes);
    memcpy(&was, ship + 0x20, 8);
    memcpy(ship + 0x20, &at, 8);
    queue[5] = 1; /* X4 only looks at it */
    assert(!own_snap_tow_rec_of(0x31, ship, &r));
    queue[5] = 2;
    assert(own_snap_tow_rec_of(0x31, ship, &r) && r.goes && !r.thing && r.ends == when[0] && r.why == why);
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.posted[0] == 3 && test_tow.unposted[0] == 1 && !own_snap_ends_taken); /* as it is here */
    queue[5] = 0; /* another PC made it with this turn */
    r.looks = -1.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.posted[0] == 4 && test_tow.due[0] == when[0] && test_tow.why == why && own_snap_ends_taken == 1);
    memcpy(ship + 0x20, &was, 8);
    own_snap_ends_taken = 0;
    /* THE FAULT (row 197, open-0565-battle): a drone has taken hold of a rock at its owner, and here the rock lies loose */
    const uint64_t loose = own_snap_tows_sum(&t), below = (uintptr_t)ship;
    unsigned char zone[8];
    test_tow.is_rock = 1;
    own_snap_hold_does = test_hold_does;
    own_snap_holds_taken = own_snap_holds_none = own_snap_holds_left = 0;
    assert(!own_snap_tow_rec_of(0x41, thing, &r)); /* it lies there: nothing to tell */
    memcpy(zone, thing + OWN_SNAP_PARENT_OFFSET, 8);
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, &below, 8);
    assert(own_snap_holder_of(thing) == ship && !own_snap_holder_of(ship));
    assert(own_snap_tow_rec_of(0x41, thing, &r) && r.goes && r.thing == 0x31 && r.ends < 0.0 && r.looks < 0.0);
    assert(own_snap_tows_sum(&t) != loose); /* and a look at the sector hears of it */
    own_snap_tows_put(&r, 1, NULL);
    assert(!test_tow.held && !own_snap_holds_taken); /* as it is here */
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
    own_snap_tows_put(&r, 1, test_osw[3].o); /* another sector's turn leaves it alone */
    assert(!test_tow.held && !own_snap_holds_none);
    own_snap_tows_put(&r, 1, NULL);
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.held == 1 && test_tow.took == 1 && test_tow.taken == 1 && own_snap_holder_of(thing) == ship &&
           own_snap_holds_taken == 1 && !own_snap_holds_none && own_snap_tows_sum(&t) != loose);
    /* one that has an end at its owner, where no ship has it: it is counted, and stays as it is */
    r.thing = 0;
    r.ends = 900.0;
    own_snap_tows_put(&r, 1, NULL);
    assert(own_snap_holds_left == 1 && test_tow.posted[0] == 5 && own_snap_holder_of(thing) == ship);
    /* the ship is not here, or in another sector: the rock lies there, and it is counted */
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
    r.thing = 0x77;
    r.ends = -1.0;
    own_snap_tows_put(&r, 1, NULL);
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, other, 8);
    r.thing = 0x31;
    own_snap_tows_put(&r, 1, NULL);
    assert(test_tow.held == 1 && own_snap_holds_none == 2 && !own_snap_holder_of(thing));
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
    test_tow.is_rock = 0;
    /* THE FAULT (row 572, crates572-0595w20): the same with a crate; without the switch nobody is told, and nobody hangs it */
    test_tow.is_crate = 1;
    for (int is_on = 0; is_on <= 1; is_on++) {
        own_snap_crates_want = is_on;
        own_snap_holds_taken = own_snap_holds_none = own_snap_holds_left = 0;
        test_tow.held = test_tow.took = test_tow.taken = 0;
        memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
        assert(!own_snap_tow_rec_of(0x41, thing, &r)); /* it lies there: nothing to tell */
        const uint64_t lies = own_snap_tows_sum(&t);
        memcpy(thing + OWN_SNAP_PARENT_OFFSET, &below, 8);
        assert((own_snap_holder_of(thing) == ship) == is_on);
        assert(own_snap_tow_rec_of(0x41, thing, &r) == is_on && (own_snap_tows_sum(&t) != lies) == is_on);
        if (is_on) {
            assert(r.goes && r.thing == 0x31 && r.ends < 0.0 && r.looks < 0.0);
            memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
            own_snap_tows_put(&r, 1, NULL);
            own_snap_tows_put(&r, 1, NULL);
            assert(test_tow.held == 1 && test_tow.took == 1 && test_tow.taken == 1 && own_snap_holder_of(thing) == ship &&
                   own_snap_holds_taken == 1 && !own_snap_holds_none);
        }
    }
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
    own_snap_crates_want = -1;
    test_tow.is_crate = 0;
    own_snap_hold_does = own_snap_hold_does_native;
    own_snap_holds_taken = own_snap_holds_none = own_snap_holds_left = 0;
    /* THE FAULT (join70-friend): when a tow ended here X4 set when the wreck goes, and its owner has no such end */
    memcpy(controller, &tows, 8);
    memcpy(controller + OWN_SNAP_TOW_BY, &by, 8);
    memcpy(thing + JOIN_CONTROLLER, &controller, 8);
    memcpy(&was, thing + 0x20, 8);
    memcpy(thing + 0x20, &at, 8);
    test_tow.end[0] = (uintptr_t)test_tow.node;
    test_tow.unposted[0] = test_tow.unposted[1] = test_tow.posted[0] = test_tow.posted[1] = 0;
    test_tow.waits = &queue[5];
    test_tow.ends = &events[1][4];
    queue[5] = 0;
    own_snap_tows_put(&told, 1, NULL);
    assert(!own_snap_tow_of(ship) && test_tow.unposted[0] == 1 && test_tow.unposted[1] == 1 && !test_tow.posted[0] &&
           !test_tow.posted[1] && own_snap_tows_undone == 1);
    /* one that a record set while the thing was still on its rope here stays as told */
    test_tow.end[0] = (uintptr_t)test_tow.node;
    memcpy(&events[1][4], &when[0], 8);
    own_snap_tows_put(&told, 1, NULL);
    assert(!own_snap_tow_of(ship) && test_tow.unposted[0] == 3 && test_tow.posted[0] == 1 && test_tow.due[0] == when[0] &&
           test_tow.unposted[1] == 1 && !test_tow.posted[1] && own_snap_tows_undone == 2);
    /* and one that was due already does not come back, nor does X4's new one stay (share-audit) */
    test_tow.end[0] = (uintptr_t)test_tow.node;
    memcpy(&events[1][4], &over, 8);
    own_snap_tows_put(&told, 1, NULL);
    assert(test_tow.unposted[0] == 4 && test_tow.posted[0] == 1 && own_snap_tows_undone == 3);
    memcpy(thing + 0x20, &was, 8);
    test_tow.waits = NULL;
    own_snap_tows_undone = 0;
    const uint64_t second = 0x999;
    /* THE FAULT (row 646, a round of 0.29.9.5): a second ship took the thing from the first one at their owner, and the first one
     * kept its rope here. X4 sends what is on a ship's first rope after it, and the new load stayed behind */
    for (int is_on = 0; is_on <= 1; is_on++) {
        own_snap_old_want = is_on;
        test_tow.begun = test_tow.ended = test_tow.cut = 0;
        test_tow.end[0] = (uintptr_t)test_tow.node;
        memcpy(thing + OWN_SNAP_PARENT_OFFSET, other, 8);
        memcpy(&r, &told, sizeof(r));
        r.key = 0x40;
        r.thing = 0x41;
        own_snap_tows_put(&r, 1, NULL);
        assert(test_tow.begun == 1 && test_tow.ended == (unsigned)is_on && !test_tow.cut);
        assert(own_snap_tow_of(ship) == (is_on ? NULL : thing));
        memcpy(thing + OWN_SNAP_PARENT_OFFSET, zone, 8);
        /* and so it stands when something else moves the thing: the next record of the ship, by which it tows nothing or the same
         * thing anew, cuts the old rope, and leaves one that holds */
        test_tow.end[0] = (uintptr_t)test_tow.node;
        memcpy(controller, &drifts, 8);
        own_snap_tows_put(&told, 1, test_osw[3].o); /* another sector's turn leaves it alone */
        assert(!test_tow.cut);
        own_snap_tows_put(&told, 1, NULL);
        assert(test_tow.cut == (unsigned)is_on && test_tow.ended == (unsigned)is_on);
        assert((test_tow.end[0] == (uintptr_t)test_tow.end) == (is_on != 0));
        /* a save can bring it to its owner, too, which cuts it when it tells of the ship: when another ship has the thing. One
         * that something else moves may be a good rope's (LEAD) */
        test_tow.end[0] = (uintptr_t)test_tow.node;
        test_tow.cut = 0;
        (void)own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out);
        assert(!test_tow.cut);
        memcpy(controller, &tows, 8);
        memcpy(controller + OWN_SNAP_TOW_BY, &second, 8);
        (void)own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out);
        assert(test_tow.cut == (unsigned)is_on);
        /* and when the ship has another load: the new rope is behind the old one */
        static unsigned char old[0x430];
        uint64_t last[5] = {(uintptr_t)test_tow.end, 0, 0, 0, (uintptr_t)test_tow.other}, whose[4] = {0, 0, 0, (uintptr_t)old};
        memcpy(controller + OWN_SNAP_TOW_BY, &by, 8);
        test_tow.node[0] = (uintptr_t)last;
        test_tow.node[OWN_SNAP_TOW_OTHER / 8u] = (uintptr_t)whose;
        test_tow.end[0] = (uintptr_t)test_tow.node;
        test_tow.cut = 0;
        assert(own_snap_tow_of(ship) == thing);
        (void)own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_TOWS, out);
        assert(test_tow.cut == (unsigned)is_on);
        /* so the old one goes before a second ship's rope ends the good one, for X4 ends a ship's first (share-audit) */
        test_tow.end[0] = (uintptr_t)test_tow.node;
        test_tow.cut = test_tow.ended = 0;
        own_snap_tow_gives_way(test_osw[7].o, thing);
        assert(test_tow.cut == (unsigned)is_on && test_tow.ended == (unsigned)is_on);
        test_tow.node[0] = (uintptr_t)test_tow.end;
        test_tow.node[OWN_SNAP_TOW_OTHER / 8u] = (uintptr_t)test_tow.other;
        test_tow.end[0] = (uintptr_t)test_tow.node;
        r.key = 0x31;
        own_snap_tows_put(&r, 1, NULL);
        assert(test_tow.cut == (unsigned)is_on && test_tow.begun == 1 && own_snap_tow_of(ship) == thing);
    }
    /* what X4 does not cut is asked of it once a record */
    own_snap_tow_cut = test_tow_stays;
    test_tow.cut = 0;
    memcpy(controller, &drifts, 8);
    own_snap_tows_put(&told, 1, NULL);
    assert(test_tow.cut == 1);
    memcpy(controller, &tows, 8);
    test_tow.end[0] = (uintptr_t)test_tow.end;
    own_snap_old_want = -1;
    /* THE FAULT (s76-long): only the ship itself crossed, and what it tows came 21 steps later. It is among the objects of the
     * ship, behind its own, and those that have no room are counted all the same; and its zone is told */
    uint64_t under_ship[4] = {0};
    unsigned char state[128] = "st";
    memcpy(controller, &tows, 8);
    memcpy(controller + OWN_SNAP_TOW_BY, &by, 8);
    memcpy(thing + JOIN_CONTROLLER, &controller, 8);
    test_tow.end[0] = (uintptr_t)test_tow.node;
    const int64_t alone_n = own_snap_runtimes_under(ship, under_ship, 4);
    assert(own_snap_ship_tows(by) && alone_n > 0 && own_snap_ship_under(by, under_ship, 4) > alone_n &&
           under_ship[0] == by && under_ship[alone_n] == 0x701);
    assert(own_snap_ship_under(by, under_ship, 1) > alone_n);
    /* THE FAULT (s5-0562-13-walk): it had flown by itself at its owner alone, and flew on from there behind the crossing. Its
     * clock says that it begins from the ship (determinism/flight/solver_init/tow_state.h) */
    unsigned char had[8];
    double told_clock = 100.0;
    memcpy(had, controller + TOW_CLOCK, 8);
    memcpy(controller + TOW_CLOCK, &told_clock, 8);
    assert(own_snap_ship_load_anew(by) == -1 && !memcmp(controller + TOW_CLOCK, &told_clock, 8)); /* X4 as it was */
    ttow_world();
    ttow_attention(7);
    tow_x4.tug = ttow_get_tug;
    tow_on = 1;
    tow_note(100.0);
    assert(own_snap_ship_load_anew(by) == 1 && own_snap_ship_load_anew(by) == 0);
    memcpy(&told_clock, controller + TOW_CLOCK, 8);
    assert(told_clock == TOW_BEGINS && own_snap_ship_load_anew(0x777) == -1); /* no such ship here */
    tow_on = 0;
    memset(&tow_x4, 0, sizeof(tow_x4));
    tow_last_time = 0;
    memcpy(controller + TOW_CLOCK, had, 8);
    int nameless = 0;
    const int is_in_zone = own_snap_zone_of(thing, &nameless) != 0;
    assert(own_snap_aboard_behind(&t, by, 9, state, 2, sizeof(state)) ==
           2 + (1 + is_in_zone) * (int64_t)sizeof(own_snap_zone_rec) + 24);
    memcpy(thing + JOIN_CONTROLLER, place, 8);
    assert(!own_snap_ship_tows(by) && own_snap_ship_under(by, under_ship, 4) == alone_n);
    memcpy(thing + OWN_SNAP_PARENT_OFFSET, other, 8);
    memcpy(ship + X4_OFF_COMPONENT_CONNECTIONS, &nothing, 8);
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_tows_taken = taken;
    own_snap_tows_none = none;
    own_snap_tow_does = own_snap_tow_does_native;
    own_snap_tow_cut = own_snap_tow_cut_native;
    own_snap_drive_now = own_snap_now;
    own_snap_drive_class = own_snap_is_class;
    join_evqt_type = type;
    join_evqt_post = post;
    join_evqt_remove = removes;
    join_flight_alloc = alloc;
}
/* Where a large ship is parked (own_snap/parks_of.h): the ship 0x31 at the thing 0x41. A tie as X4 has it: a node in
 * the ship's list of the kind, with the end there, and in that whose it is and what X4 knows of the place. */
static struct {
    uint64_t all[2], lists[OWN_SNAP_PARK_KIND][3], end[2];
    uint64_t node[2][9], other[2][9]; /* two ties */
    uint64_t own[2], place[2][2];     /* X4's hash of a place is the second word */
    unsigned large, tied, cut;
} test_moor;
static int test_moor_class(const unsigned char *object, unsigned klass) {
    return klass == test_moor.large ? object == test_osw[5].o : test_osd_class(object, klass);
}
/* The ship's list holds the ties whose bits are in `which`. */
static void test_moor_list(unsigned which) {
    uint64_t *last = test_moor.end;
    for (unsigned i = 0; i < 2; i++) {
        if (which >> i & 1u) {
            *last = (uintptr_t)test_moor.node[i];
            last = test_moor.node[i];
        }
    }
    *last = (uintptr_t)test_moor.end;
}
static unsigned test_moor_has(void) {
    unsigned has = 0;
    for (uintptr_t at = test_moor.end[0]; at != (uintptr_t)test_moor.end; at = *(uint64_t *)at) {
        has |= at == (uintptr_t)test_moor.node[0] ? 1u : 2u;
    }
    return has;
}
static void test_moor_does(unsigned char *ship, unsigned char *tie, unsigned char *other,
                           const own_snap_park_rec *r) {
    const unsigned which = r->place == 0x1f0u ? 0 : 1;
    assert(ship == test_osw[5].o && r->key == 0x31 && r->at == 0x41 && r->own == 0xf0u && !other == !!tie);
    assert(other ? other == test_osw[8].o : tie == (unsigned char *)test_moor.node[which] + OWN_SNAP_PARK_END);
    test_moor_list(other ? test_moor_has() | 1u << which : test_moor_has() & ~(1u << which));
    test_moor.tied += other != NULL;
    test_moor.cut += other == NULL;
}
static void test_moor_leaves(unsigned char *ship, unsigned char *tie, unsigned char *other,
                             const own_snap_park_rec *r) {
    assert(ship && tie && !other && r);
    test_moor.cut++;
}
static void test_own_snap_parks(void) {
    unsigned char *const ship = test_osw[5].o, *const thing = test_osw[8].o;
    const uintptr_t all = (uintptr_t)test_moor.all;
    const uint32_t wreck = 1, lives = 0;
    join_id_rec ids[2] = {{0x601, 0x31, WORLD_KEY_SAVED, 0}, {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    join_tables t;
    own_snap_drive_rec out[2];
    own_snap_park_rec none, r[2], away;
    uint64_t had = 0, one = 0;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    memset(&test_moor, 0, sizeof(test_moor));
    memcpy(&had, ship + X4_OFF_COMPONENT_CONNECTIONS, 8);
    own_snap_drive_class = test_moor_class;
    own_snap_park_does = test_moor_does;
    /* a small ship has no record, one of the two large classes tells that it is parked nowhere */
    assert(!own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out));
    test_moor.large = OWN_SNAP_PARK_XL;
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out) == 1);
    test_moor.large = OWN_SNAP_PARK_L;
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out) == 1);
    memcpy(&none, &out[0], sizeof(none));
    assert(none.key == 0x31 && none.mark == OWN_SNAP_PARK_MARK && !none.at && !own_snap_parks_sum(&t));
    /* tied to a place it says where, by which of its own and to which one, in X4's hashes */
    memcpy(ship + X4_OFF_COMPONENT_CONNECTIONS, &all, 8);
    test_moor.all[0] = (uintptr_t)test_moor.lists;
    test_moor.all[1] = (uintptr_t)(test_moor.lists + OWN_SNAP_PARK_KIND);
    test_moor.lists[OWN_SNAP_PARK_KIND - 1u][0] = (uintptr_t)test_moor.end;
    test_moor.own[1] = 0xf0u;
    for (unsigned i = 0; i < 2; i++) {
        uint64_t *const mine = test_moor.node[i] + OWN_SNAP_PARK_END / 8u, *const there = test_moor.other[i];
        test_moor.place[i][1] = 0x1f0u + i;
        mine[OWN_SNAP_PARK_PLACE / 8u] = (uintptr_t)test_moor.own;
        there[OWN_SNAP_PARK_PLACE / 8u] = (uintptr_t)test_moor.place[i];
        there[OWN_SNAP_TOW_WHOSE / 8u] = (uintptr_t)thing;
        test_moor.node[i][OWN_SNAP_TOW_OTHER / 8u] = (uintptr_t)there;
    }
    test_moor_list(0);
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out) == 1 && !memcmp(&out[0], &none, sizeof(none)));
    test_moor_list(1);
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out) == 1);
    memcpy(&r[0], &out[0], sizeof(r[0]));
    assert(r[0].at == 0x41 && r[0].own == 0xf0u && r[0].place == 0x1f0u && (one = own_snap_parks_sum(&t)) != 0);
    memcpy(ship + OWN_SNAP_TOW_STATE, &wreck, 4);
    assert(!own_snap_park_of(0x31, ship, 0, &away)); /* a wreck is parked nowhere */
    memcpy(ship + OWN_SNAP_TOW_STATE, &lives, 4);
    /* THE FAULT, both ways: parked here and not at its owner, it is cut, once; */
    own_snap_parks_put(&r[0], 1, NULL);
    assert(!test_moor.tied && !test_moor.cut); /* as told already */
    own_snap_parks_put(&none, 1, test_osw[3].o); /* another sector's turn leaves it alone */
    assert(!test_moor.cut);
    own_snap_parks_put(&none, 1, NULL);
    own_snap_parks_put(&none, 1, NULL);
    assert(test_moor.cut == 1 && !test_moor.tied && !own_snap_parks_sum(&t));
    /* and parked at its owner and not here, it is tied, once */
    own_snap_parks_put(&r[0], 1, NULL);
    own_snap_parks_put(&r[0], 1, NULL);
    assert(test_moor.tied == 1 && test_moor.cut == 1 && own_snap_parks_sum(&t) == one);
    /* ANOTHER ONE TRADES WITH IT, TOO: both ties are told, in any order, and what nobody tells goes alone */
    test_moor_list(3);
    assert(own_snap_drives_tell(&t, NULL, 2, OWN_SNAP_PARKS, out) == 2 && own_snap_parks_sum(&t) != one);
    memcpy(&r[1], &out[0], sizeof(r[1]));
    memcpy(&r[0], &out[1], sizeof(r[0]));
    assert(r[1].place == 0x1f0u && r[0].place == 0x1f1u);
    own_snap_parks_put(r, 2, NULL);
    assert(test_moor.tied == 1 && test_moor.cut == 1);
    test_moor_list(1);
    own_snap_parks_put(r, 2, NULL);
    assert(test_moor.tied == 2 && test_moor.cut == 1 && test_moor_has() == 3);
    own_snap_parks_put(&r[0], 1, NULL);
    assert(test_moor.tied == 2 && test_moor.cut == 2 && test_moor_has() == 2);
    /* one X4 does not cut is asked once and left */
    own_snap_park_does = test_moor_leaves;
    own_snap_parks_put(&none, 1, NULL);
    assert(test_moor_has() == 2 && test_moor.cut == 3);
    own_snap_park_does = test_moor_does;
    /* parked at something this PC lacks it is cut alone */
    memcpy(&away, &r[0], sizeof(away));
    away.at = 0x77;
    own_snap_parks_put(&away, 1, NULL);
    assert(test_moor.cut == 4 && test_moor.tied == 2 && !test_moor_has());
    /* the records of the engines leave these to that */
    own_snap_drives_put(&r[0], 1, NULL);
    assert(own_snap_dr.told == 1 && !own_snap_dr.absent && test_moor.tied == 2);
    own_snap_drives_put(&r[0], 1, test_osw[3].o);
    assert(own_snap_dr.absent == 1);
    memcpy(ship + X4_OFF_COMPONENT_CONNECTIONS, &had, 8);
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_park_does = own_snap_park_does_x4;
    own_snap_drive_class = own_snap_is_class;
}
/* X4's own finder of a place, run from its file: it knows a place by the hash of the name, the second word of what it
 * gives back. THE FAULT: the name itself finds nothing. */
static void test_own_snap_parks_image(const char *path) {
    static const struct {
        uint32_t rva, size;
    } code[] = {{0x3d5c60u, 84}, {0xa2c330u, 99}, {0xa2c4d0u, 99}, {0xa89940u, 98}, {0x88cb60u, 153}};
    enum { STRIDE = 0x160, PLACES = 3 };
    static uint64_t places[PLACES][STRIDE / 8], macro[0x100 / 8], source[0x200 / 8], object[0x80 / 8];
    unsigned char *const prior = image;
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    DWORD old = 0;
    FILE *const f = fopen(path, "rb");
    assert(f && fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp));
    const unsigned count = nt.FileHeader.NumberOfSections;
    assert(count <= 32 && fread(sections, sizeof(*sections), count, f) == count);
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < sizeof(code) / sizeof(*code); i++) {
        assert(test_pnat_file_bytes(f, sections, count, code[i].rva, code[i].size, X4P(code[i].rva)));
    }
    for (unsigned i = 0; i < OWN_SNAP_PARK_CALLS; i++) {
        assert(test_pnat_file_bytes(f, sections, count, own_snap_park_code[i].rva, 16,
                                    X4P(own_snap_park_code[i].rva)));
        assert(hash_ok(X4P(own_snap_park_code[i].rva), 16, own_snap_park_code[i].sha));
    }
    fclose(f);
    assert(VirtualProtect(image, nt.OptionalHeader.SizeOfImage, PAGE_EXECUTE_READ, &old));
    FlushInstructionCache(GetCurrentProcess(), NULL, 0);
    /* X4's object: what it was made of at 0x58, with its places by their hashes, and its macro at 0x60, with none */
    object[0x58 / 8] = (uintptr_t)source;
    object[0x60 / 8] = (uintptr_t)macro;
    source[0x170 / 8] = (uintptr_t)places;
    source[0x178 / 8] = (uintptr_t)(places + PLACES);
    for (unsigned i = 0; i < PLACES; i++) {
        places[i][OWN_SNAP_PARK_HASH / 8u] = 0x1000u + i;
    }
    const own_snap_park_named_fn finds =
            (own_snap_park_named_fn)(void *)X4P(own_snap_park_code[OWN_SNAP_PARK_NAMED].rva);
    char text[64];
    join_msvc_string name;
    join_string(&name, text, "con_trade_01");
    const uint64_t second = 0x1001u, strange = 0x2000u;
    assert(finds(object, &second) == places[1] && !finds(object, &strange));
    assert(!finds(object, (const uint64_t *)(const void *)&name));
    /* one its macro has in its own way stands before that: the place is told by it at 0x58 */
    static uint64_t entry[0x98 / 8];
    entry[0] = second;
    entry[0x58 / 8] = (uintptr_t)places[2];
    macro[0x78 / 8] = (uintptr_t)entry;
    macro[0x80 / 8] = (uintptr_t)(entry + 0x98 / 8);
    assert(finds(object, &second) == places[2]);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    puts("own snapshot, a ship's place: X4's finder run from its file, by the hash and not by the name PASS");
}
/* X4 as own_snap_offers_out asks it: the first one asked is a station, the others are ships that never have offers. */
/* what the ship 0x72 keeps by itself (own_snap_ship_keeps) */
static uint64_t test_ship_kept[OWN_SNAP_SHIP_KEEPS];
static void test_ship_keeps(uint64_t key, uint64_t *to) {
    if (key == 0x72) {
        memcpy(to, test_ship_kept, sizeof(test_ship_kept));
    }
}
static unsigned test_ofe_asked;
static int test_ofe_ever(unsigned char *container) {
    (void)container;
    return !test_ofe_asked++;
}
/* The row about a sector (own_snap/sums.h), in the walk's world: a sum is the same in whatever order the records are, and
 * another one when a record is; the children's order is in it. */
static void test_own_snap_sums(void) {
    const uint64_t one[4] = {1, 2, 3, 4}, turned[4] = {3, 4, 1, 2}, other[4] = {1, 2, 3, 5};
    const uint64_t sum = own_snap_sum_records(one, 2, 16, 1);
    assert(sum && sum == own_snap_sum_records(turned, 2, 16, 1) && sum != own_snap_sum_records(other, 2, 16, 1));
    assert(sum != own_snap_sum_records(one, 2, 16, 2) && !own_snap_sum_records(NULL, 0, 16, 1));
    char row[24] = "a";
    own_snap_sum_put(row, sizeof(row), "pose", 0x100000002ull);
    assert(!strcmp(row, "a pose=00000003"));
    own_snap_sum_put(row, sizeof(row), "longername", 1); /* no room: cut, and nothing behind it is touched */
    assert(strlen(row) == sizeof(row) - 1);
    char staff[128] = "boxes=1";
    own_snap_staff_row((const uint64_t[]){0x51, 3, 0x100000002ull, 0x53, 1500, 0}, staff, sizeof(staff));
    assert(!strcmp(staff, "boxes=1 crew=00000051 crewmen=3 posts=00000003 labour=00000053 labourers=1500 coming=00000000"));
    own_snap_staff_row((const uint64_t[OWN_SNAP_STAFF]){0}, row, sizeof(row)); /* no room */
    assert(strlen(row) == sizeof(row) - 1);
    /* two PCs' record of one reserved place: what lay on X4's stack is out of it, the size beside it is not */
    join_resv_rec places[2];
    memset(places, 0, sizeof(places));
    memset(places[1].box + 0x24, 0x5a, 12);
    join_tables reserved;
    memset(&reserved, 0, sizeof(reserved));
    reserved.resv = places;
    reserved.nresv = 2;
    own_snap_chance_out(&reserved);
    assert(!memcmp(&places[0], &places[1], sizeof(places[0])));
    places[1].box[0x23] = places[1].box[0x30] = 1;
    own_snap_chance_out(&reserved);
    assert(places[1].box[0x23] == 1 && places[1].box[0x30] == 1);
    /* THE FAULT: two PCs' sectors were never the same again. A weapon nobody has updated since the load was due at another
     * time on each PC; an update to come stays. Needs that X4 works out anew at the next question are none. */
    join_turt_rec weapons[3] = {{1, 11.5}, {2, 40.0}, {3, 40.5}};
    join_need_rec needs[5];
    memset(needs, 0, sizeof(needs));
    needs[0].portable = needs[1].portable = 7; /* to be worked out anew: its head and a ware */
    needs[0].flags = 6;
    needs[1].which = 1;
    needs[2].portable = needs[3].portable = needs[4].portable = 8;
    needs[2].flags = 7;
    needs[3].which = 1;
    needs[4].which = 2;
    reserved.turt = weapons;
    reserved.nturt = 3;
    reserved.need = needs;
    reserved.nneed = 5;
    for (unsigned times = 0; times < 2; times++) { /* once more changes nothing */
        own_snap_forms_out(&reserved, 40.0);
        assert(weapons[0].next == 0.0 && weapons[1].next == 0.0 && weapons[2].next == 40.5);
        assert(reserved.nneed == 3 && needs[0].portable == 8 && needs[0].flags == 7 && needs[2].which == 2);
    }
    /* which piece of a ship's navigation is otherwise, and which ship: the other columns and digits stay */
    join_nav_rec way[2];
    memset(way, 0, sizeof(way));
    way[0].portable = 0x31;
    way[1].portable = 0x72;
    reserved.nav = way;
    reserved.nnav = 2;
    own_snap_nav_pieces(&reserved);
    for (unsigned piece = 0; piece < OWN_SNAP_NAV_PIECES; piece++) {
        const join_nav_rec before = way[1];
        const uint64_t whole = own_snap_sum_records(way, 2, sizeof(way[0]), 1);
        uint64_t sums[OWN_SNAP_NAV_PIECES];
        uint8_t marks[OWN_SNAP_NAV_MARKS];
        memcpy(sums, own_snap_nav_sum.sums, sizeof(sums));
        memcpy(marks, own_snap_nav_sum.marks, sizeof(marks));
        way[1].refresh = piece == OWN_SNAP_NAV_ASKED ? 7 : 0;
        way[1].params_due = piece == OWN_SNAP_NAV_DUES ? 7 : 0;
        way[1].probe_due = piece == OWN_SNAP_NAV_PROBE ? 7 : 0;
        way[1].bank[0].arrived = piece == OWN_SNAP_NAV_BANKS;
        own_snap_nav_pieces(&reserved);
        for (unsigned i = 0; i < OWN_SNAP_NAV_PIECES; i++) {
            assert((sums[i] == own_snap_nav_sum.sums[i]) == (i != piece));
        }
        for (unsigned i = 0; i < OWN_SNAP_NAV_MARKS; i++) {
            assert(i == 0x72 % OWN_SNAP_NAV_MARKS || marks[i] == own_snap_nav_sum.marks[i]);
        }
        assert(whole != own_snap_sum_records(way, 2, sizeof(way[0]), 1)); /* and the part itself has all of it */
        way[1] = before;
        own_snap_nav_pieces(&reserved);
    }
    /* a probe whose time is over looks at the ship's next steering, as that of a ship never steered here, which has no time:
     * the same number. One that is still to come is another */
    const double times[3] = {39.5, 40.0, 40.5};
    const uint64_t never = own_snap_sum_records(way, 2, sizeof(way[0]), 1), were = own_snap_probes_were();
    for (unsigned i = 0; i < 3; i++) {
        memcpy(&way[1].probe_due, &times[i], sizeof(times[i]));
        own_snap_probes_out(&reserved, 40.0);
        assert((own_snap_sum_records(way, 2, sizeof(way[0]), 1) == never) == (i < 2));
    }
    assert(own_snap_probes_were() == were + 2);
    way[1].probe_due = 0;
    /* THE FAULT: how many things a ship gives way to is each PC's own, and no put sets it. All else of the record counts: a
     * way that is worked out beside the step still, another behaviour, another place of the model */
    join_steer_rec turns[2] = {{.portable = 0x71, .contacts = 3}, {.portable = 0x72, .contacts = 0}};
    join_tables steers = {.steer = turns, .nsteer = 2};
    const uint64_t gave = own_snap_yields_ships;
    assert(own_snap_yields_out(&steers) == 3 && own_snap_yields_ships == gave + 1 && !turns[0].contacts);
    const uint64_t none = own_snap_sum_records(turns, 2, sizeof(turns[0]), 13);
    turns[0].contacts = 1;
    turns[1].contacts = 7;
    assert(own_snap_sum_records(turns, 2, sizeof(turns[0]), 13) != none);
    assert(own_snap_yields_out(&steers) == 8 && own_snap_sum_records(turns, 2, sizeof(turns[0]), 13) == none);
    assert(own_snap_yields_out(&steers) == 0 && own_snap_yields_ships == gave + 3);
    for (unsigned piece = 0; piece < 4; piece++) {
        join_steer_rec other[2];
        memcpy(other, turns, sizeof(other));
        other[1].flags = piece == 0 ? JOIN_STEER_JOB : 0;
        other[1].behaviour[0] = piece == 1;
        other[1].points = piece == 2;
        other[1].model[17] = piece == 3;
        join_tables another = {.steer = other, .nsteer = 2};
        assert(!own_snap_yields_out(&another) && own_snap_sum_records(other, 2, sizeof(other[0]), 13) != none);
    }
    /* THE FAULT: somebody had looked for the offers of a ship that never has any, on one PC alone. When it is to have new ones
     * is no difference; when a station is to is one, and what is no container of X4's keeps its time */
    join_id_rec whose[3];
    memset(whose, 0, sizeof(whose));
    join_trdn_rec offers[3] = {{0x71, 1240.5}, {0x72, -1.0}, {0x73, 61.5}};
    for (unsigned i = 0; i < 3; i++) {
        whose[i].portable = offers[2 - i].portable; /* in another order */
    }
    join_tables sells = {.ids = whose, .nids = 3, .trdn = offers, .ntrdn = 3};
    const uint64_t looked = own_snap_offers_were();
    own_snap_offers_out(&sells);
    assert(offers[0].next == 1240.5 && offers[1].next == -1.0 && offers[2].next == 61.5 && own_snap_offers_were() == looked);
    own_snap_offers_ever = test_ofe_ever;
    for (unsigned times = 0; times < 2; times++) { /* once more changes nothing */
        test_ofe_asked = 0;
        own_snap_offers_out(&sells);
        assert(offers[0].next == 0.0 && offers[1].next == 0.0 && offers[2].next == 61.5);
        assert(own_snap_offers_were() == looked + 2 && test_ofe_asked == (times ? 1u : 3u));
    }
    own_snap_offers_ever = own_snap_offers_x4;
    /* what a ship can fly: the older of the two places and every time say nothing, the newer one and the autopilot's do */
    join_param_rec able[3];
    memset(able, 0, sizeof(able));
    const double worked[3][3] = {{100.0, 90.0, 100.0}, {104.0, 104.05, 103.95}, {90.0, 100.0, 100.0}};
    for (unsigned i = 0; i < 3; i++) {
        for (unsigned role = 0; role < JOIN_PARAM_ROLES; role++) {
            able[i].portable = 0x51;
            able[i].slot[role][0x10] = 7;
            memcpy(able[i].slot[role] + JOIN_PARAMB_TIME, &worked[i][role], 8);
        }
    }
    able[0].slot[1][0x10] = 3; /* left from before */
    able[0].flags = 2u; /* the one before had an object without a name */
    able[2].slot[1][0x10] = 8; /* the newer one is another */
    const uint64_t older = own_snap_older;
    uint64_t can[3];
    for (unsigned i = 0; i < 3; i++) {
        join_tables flown = {.param = &able[i], .nparam = 1};
        own_snap_older_out(&flown);
        can[i] = own_snap_sum_records(&able[i], 1, sizeof(able[i]), 11);
    }
    assert(can[0] == can[1] && can[0] != can[2] && own_snap_older == older + 2 && !able[0].flags);
    /* the row names each ship with a digit for each part: another point of one ship's way is in that ship's third alone */
    join_flight_rec flies[2] = {{.portable = 0x71}, {.portable = 0x72}};
    join_route_rec points[3] = {{.portable = 0x71}, {.portable = 0x71, .index = 1}, {.portable = 0x72}};
    join_agent_rec has[2] = {{.portable = 0x72}, {.portable = 0x99}}; /* one without a way; one that is no ship here */
    join_nav_rec ways[2] = {{.portable = 0x71}, {.portable = 0x72}};
    join_tables told = {.nav = ways, .nnav = 2, .flight = flies, .nflight = 2, .route = points, .nroute = 3, .agent = has,
                        .nagent = 2};
    char ships[2][112] = {"", ""}, little[40] = "";
    own_snap_ship_keeps = test_ship_keeps;
    memset(test_ship_kept, 0, sizeof(test_ship_kept));
    own_snap_ships_put(&told, ships[0], sizeof(ships[0]));
    assert(!strncmp(ships[0], " ships=71:", 10) && ships[0][13] == '0' && ships[0][14] == '0' && ships[0][19] == ',' &&
           !strncmp(ships[0] + 20, "72:", 3) && !strcmp(ships[0] + 32, "+0"));
    unsigned otherwise = 0;
    for (uint16_t index = 2; index < 10; index++) { /* half a byte is the same by chance, not eight times */
        points[1].index = index;
        ships[1][0] = 0;
        own_snap_ships_put(&told, ships[1], sizeof(ships[1]));
        otherwise += ships[1][12] != ships[0][12];
        ships[1][12] = ships[0][12];
        assert(!strcmp(ships[0], ships[1]));
    }
    assert(otherwise);
    /* behind them what it keeps by itself: the way of the second ship is in the second's sixth alone, and so on to the ninth */
    for (unsigned keeps = 0; keeps < OWN_SNAP_SHIP_KEEPS; keeps++) {
        for (otherwise = 0, test_ship_kept[keeps] = 1; test_ship_kept[keeps] < 9; test_ship_kept[keeps]++) {
            ships[1][0] = 0;
            own_snap_ships_put(&told, ships[1], sizeof(ships[1]));
            otherwise += ships[1][28 + keeps] != ships[0][28 + keeps];
            ships[1][28 + keeps] = ships[0][28 + keeps];
            ships[1][12] = ships[0][12]; /* the point from before */
            assert(!strcmp(ships[0], ships[1]));
        }
        assert(otherwise);
        test_ship_kept[keeps] = 0;
    }
    own_snap_ship_keeps = own_snap_ship_keeps_x4;
    own_snap_ships_put(&told, little, sizeof(little)); /* no room for one: how many they are */
    /* the columns of a ship's pieces: eight other bytes of a piece, of its curve or of a bend are in that column alone */
    join_splme_rec pieces[2];
    join_spline_rec bend[1];
    memset(pieces, 0, sizeof(pieces));
    memset(bend, 0, sizeof(bend));
    char is[OWN_SNAP_BENDS_ROOM], changed[OWN_SNAP_BENDS_ROOM];
    own_snap_bends_columns(pieces, 2, bend, 1, is);
    assert(!strncmp(is, "2.1/", 4) && strlen(is) == 4 + OWN_SNAP_BENDS_PIECE + 1 + OWN_SNAP_BENDS_BEND);
    /* but what X4 never writes of a piece is in none */
    memset(pieces[1].entry + OWN_SNAP_BENDS_SET, 0xcd, sizeof(pieces[1].entry) - OWN_SNAP_BENDS_SET);
    own_snap_bends_columns(pieces, 2, bend, 1, changed);
    assert(!strcmp(is, changed));
    unsigned char *const bytes[3] = {pieces[1].entry + 0x18, pieces[1].spline + 0x18, bend[0].data + 0x18};
    const size_t column[3] = {4 + 3, 4 + 10 + 3, 4 + OWN_SNAP_BENDS_PIECE + 1 + 3};
    for (unsigned what = 0; what < 3; what++) {
        unsigned differs = 0;
        for (bytes[what][0] = 1; bytes[what][0] < 9; bytes[what][0]++) { /* half a byte is the same by chance, not eight times */
            own_snap_bends_columns(pieces, 2, bend, 1, changed);
            differs += changed[column[what]] != is[column[what]];
            changed[column[what]] = is[column[what]];
            assert(!strcmp(changed, is));
        }
        assert(differs);
        bytes[what][0] = 0;
    }
    assert(!strcmp(little, " ships=+2"));
    /* an engine is its two factors and when each was worked out, at rest too, and its boost and its travel */
    const own_snap_drive_rec rests = {.key = 9, .from = -1.0, .until = -1.0, .ramp_time = 12.0, .ramp = 0x13f800000ull,
                                      .travel_time = 12.0, .travel = 0x3f800000u};
    own_snap_drive_rec engine = rests;
    engine.from = 3.0;
    engine.until = 5.0;
    engine.start = 7.0;
    engine.on = 1;
    assert(own_snap_ramps_of(&engine) != own_snap_ramps_of(&rests));
    /* THE FAULT (docks26b-exhaust, 0526): each of what it does by itself was the same to a look as rest */
    for (unsigned i = 0; i < 4; i++) {
        engine = rests;
        engine.from = i == 0 ? 3.0 : engine.from;
        engine.until = i == 1 ? 5.0 : engine.until;
        engine.start = i == 2 ? 7.0 : engine.start;
        engine.on = i == 3;
        assert(own_snap_ramps_of(&engine) != own_snap_ramps_of(&rests));
    }
    engine = rests;
    engine.ramp_time = 11.5;
    assert(own_snap_ramps_of(&engine) != own_snap_ramps_of(&rests));
    engine = rests;
    engine.travel_time = 11.5;
    assert(own_snap_ramps_of(&engine) != own_snap_ramps_of(&rests));
    engine = rests;
    engine.ramp = 0x140000000ull;
    assert(own_snap_ramps_of(&engine) != own_snap_ramps_of(&rests));
    /* the cluster with its two sectors: in the other order they give another number, without a key none at all */
    join_id_rec id = {0x200, 0x2, WORLD_KEY_SAVED, 0};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = &id;
    t.nids = 1;
    int ok = 0;
    const uint64_t order = own_snap_sum_order(&t, NULL, 0, &ok);
    assert(ok && order && order == own_snap_sum_order(&t, NULL, 0, &ok));
    unsigned char *at = NULL, *kids[2], *swapped[2];
    memcpy(&at, test_osw[1].bucket, 8);
    memcpy(kids, at, sizeof(kids));
    swapped[0] = kids[1];
    swapped[1] = kids[0];
    memcpy(at, swapped, sizeof(swapped));
    assert(own_snap_sum_order(&t, NULL, 0, &ok) != order && ok);
    /* one of them is somebody who is told of: the order of the two is no matter any more, and it is not the sum of both */
    uint64_t walker = 0;
    memcpy(&walker, kids[0] + OWN_SNAP_RUNTIME_OFFSET, 8);
    const uint64_t without = own_snap_sum_order(&t, &walker, 1, &ok);
    assert(ok && without && without != order);
    memcpy(at, kids, sizeof(kids));
    assert(own_snap_sum_order(&t, &walker, 1, &ok) == without && ok);
    memcpy(at, kids, sizeof(kids));
    assert(own_snap_sum_order(&t, NULL, 0, &ok) == order && ok);
    id.runtime = 0x999; /* it is not here */
    (void)own_snap_sum_order(&t, NULL, 0, &ok);
    assert(!ok);
    /* no sector is due in a session without owners */
    snprintf(own_snap_status_text, sizeof(own_snap_status_text), "x");
    own_snap_sums(1200, 600);
    assert(!own_snap_status_text[0]);
    /* one that is not here says so, and a turn that is under way goes on */
    assert(own_snap_turn_begin(22, UINT32_MAX) == 1);
    own_snap_sums_row(99, 7);
    assert(strstr(own_snap_status_text, "role=sums tick=7 sector=63 owned=0 read=0 us=") == own_snap_status_text);
    assert(own_snap_turn.sector == 22 && own_snap_turn.ids.nids == 3 && own_snap_turn.ids.ids);
    /* the sector that is compared has a list of its own; what has gone since is in the sum by its key */
    assert(own_snap_back_begin(99) == -1 && own_snap_back_begin(22) == 3);
    /* another PC has the same things under other numbers, so in another order: in every part they are the same */
    uint64_t sums[2] = {0, 0}, parted[2][3] = {{0}}, less = 0;
    for (unsigned pc = 0; pc < 2; pc++) {
        assert(own_snap_back_begin(22) == 3);
        const uint64_t first = own_snap_back.ids[0].portable;
        for (uint32_t i = 0; i < 3; i++) {
            own_snap_back.ids[i].runtime = 0x997 + i;
            own_snap_back.ids[i].portable = !pc ? own_snap_back.ids[i].portable :
                                            i < 2 ? own_snap_back.ids[i + 1].portable : first;
        }
        assert(own_snap_back_add(7, 0, 1, &sums[pc]));
        for (uint32_t part = 0; part < 3; part++) {
            assert(own_snap_back_add(8 + part, part, 3, &parted[pc][part]));
        }
    }
    assert(sums[0] && sums[0] == sums[1] && !memcmp(parted[0], parted[1], sizeof(parted[0])));
    own_snap_back.nids = 2;
    assert(own_snap_back_add(9, 0, 1, &less) && less != sums[0]);
    /* a ship that is not here has no number and no marks, alone or among others */
    const uint64_t gone[2] = {0x601, 0x998};
    uint64_t marks = 9;
    assert(!own_snap_ships_sum(gone + 1, 1, 7, &marks) && !marks);
    marks = 9;
    assert(!own_snap_ships_sum(gone, 2, 7, &marks) && !marks);
    /* and a test's line has nothing of them */
    uint64_t left[OWN_SNAP_SUM_PARTS];
    memset(left, 9, sizeof(left));
    assert(own_snap_ships_parts(left) == OWN_SNAP_SUM_PARTS);
    for (unsigned i = 0; i < OWN_SNAP_SUM_PARTS; i++) {
        assert(!left[i]);
    }
    assert(!own_snap_shields_left(OWN_SNAP_SHIELDS_LAST, left));
    own_snap_back_by();
    assert(!own_snap_back.ids && own_snap_turn.ids.nids == 3);
    own_snap_turn_end();
}
#endif
static void test_own_snap_walk(void) {
    world_identity_entry *prior = world_identities;
    const LONG64 prior_count = world_identity_count;
    const LONG prior_sealed = world_identity_sealed;
    join_find_fn prior_find = join_world_find;
    void *prior_map = join_world_map;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    join_world_find = test_osw_find;
    join_world_map = test_osw;
    memset(test_osw, 0, sizeof(test_osw));
    const uintptr_t vg = 0x1010, vc = 0x1020, vs = 0x1030, vz = 0x1040, vo = 0x1050;
    test_osw_kind(vg, 0);
    test_osw_kind(vc, 0);
    test_osw_kind(vs, 1);
    test_osw_kind(vz, 0);
    test_osw_kind(vo, 0);
    test_osw_make(0, vg, 0x100, -1); /* galaxy */
    test_osw_make(1, vc, 0x200, 0); /* cluster */
    test_osw_make(2, vs, 0x500, 1); /* sector A */
    test_osw_make(3, vs, 0x501, 1); /* sector B */
    test_osw_make(4, vz, 0x600, 2); /* zone in A */
    test_osw_make(5, vo, 0x601, 4); /* ship in A */
    test_osw_make(6, vo, 0x602, 5); /* its part: no identity */
    test_osw_make(7, vz, 0x700, 3); /* zone in B */
    test_osw_make(8, vo, 0x701, 7); /* ship in B */
    assert(world_identity_record(0x100, 0x1) && world_identity_record(0x200, 0x2) &&
           world_identity_record(0x500, 22) && world_identity_record(0x501, 23) &&
           world_identity_record(0x600, 0x30) && world_identity_record(0x601, 0x31) &&
           world_identity_record(0x700, 0x40) && world_identity_record(0x701, 0x41));
    /* key -> this client's runtime ID; a key it does not hold, from the save or made since, is 0 */
    const uint64_t asked[4] = {0x31, 0x32, 0x41, 0x8000000100000033ull};
    uint64_t rt[4] = {9, 9, 9, 9};
    own_snap_runtimes(asked, 4, rt);
    assert(rt[0] == 0x601 && !rt[1] && rt[2] == 0x701 && !rt[3]);
    own_snap_sectors_n = 0;
    own_snap_scope_walk_want = 1;
    own_snap_scope_check_want = 1;
    uint64_t ids[8];
    uint32_t n = 0;
    assert(test_osw_ids("22", ids, &n) && n == 3 && ids[0] == 0x500 && ids[1] == 0x600 && ids[2] == 0x601);
    assert(!strcmp(own_snap_scope_by, "walk") && own_snap_scope_nodes == 4 && own_snap_sectors_n == 2);
    assert(own_snap_scope_checked == 1 && !own_snap_scope_check_walk && !own_snap_scope_check_filter);
    assert(test_osw_ids("23", ids, &n) && n == 3 && ids[0] == 0x501 && ids[2] == 0x701);
    assert(!strcmp(own_snap_scope_by, "walk") && own_snap_scope_checked == 1 && !own_snap_scope_check_filter);
    assert(test_osw_ids("22,23", ids, &n) && n == 6 && own_snap_scope_nodes == 7);
    /* the export for merge-state: every object under the sector, identity or not */
    uint64_t under[8] = {0};
    assert(own_snap_sector_runtimes(22, under, 8) == 4 && own_snap_sector_runtimes(23, under, 2) == 3);
    assert(own_snap_sector_runtimes(22, NULL, 0) == 4 && own_snap_sector_runtimes(99, under, 8) == -1);
    test_own_snap_zones();
    test_own_snap_kids_elsewhere();
    test_own_snap_scene();
    test_own_snap_docks();
#ifdef X4_RUST_BRIDGE
    test_own_snap_flies();
    test_own_snap_ways();
    test_own_snap_drained();
    test_own_snap_shield_names();
    test_own_snap_boxes();
    test_own_snap_hung_boxes();
    test_own_snap_bodies();
    test_own_snap_body_rests();
    test_own_snap_aboard();
    test_own_snap_gone();
    test_own_snap_brings();
    test_own_snap_ship();
    test_own_snap_waits();
    test_own_snap_turn();
    test_own_snap_ships_first();
    test_own_snap_drives();
    test_own_snap_aims();
    test_own_snap_stores();
    test_own_snap_left();
    test_own_snap_halts();
    test_own_snap_tows();
    test_own_snap_parks();
    test_own_snap_speed();
    test_own_snap_drifts();
    test_own_snap_cubes();
    test_own_snap_loads();
    test_own_snap_missiles();
    test_own_snap_steers();
    test_own_snap_does();
    test_own_snap_lines();
    test_own_snap_awake();
    test_own_snap_glide_fill();
    test_own_snap_glides();
    test_own_snap_rests();
    test_own_snap_bends();
    test_own_snap_solver();
    test_own_snap_powers();
    test_own_snap_solver_row();
    test_own_snap_solver_ends();
    test_own_snap_helms();
    test_own_snap_helms_look();
    test_own_snap_pads();
    test_own_snap_people();
    test_own_snap_anew();
    test_own_snap_sums();
    assert(own_snap_room("480", 480) == 480 && own_snap_room("26", 480) == 26 && own_snap_room("900", 480) == 480);
    assert(!own_snap_room("-4", 480) && !own_snap_room("0", 480) && !own_snap_room("", 480)); /* a full message */
#endif
    /* a moved cache entry is looked up again */
    own_snap_sectors[0].key ^= 1u;
    own_snap_sectors[1].key ^= 1u;
    assert(test_osw_ids("23", ids, &n) && n == 3 && !strcmp(own_snap_scope_by, "walk"));
    /* a refused table (a bucket of half a pointer): the filter instead, the same identities */
    unsigned char *last = NULL;
    memcpy(&last, test_osw[4].bucket + 8, 8);
    unsigned char *bad = last - 4;
    memcpy(test_osw[4].bucket + 8, &bad, 8);
    assert(test_osw_ids("22", ids, &n) && n == 3 && ids[2] == 0x601 &&
           !strcmp(own_snap_scope_by, "fallback"));
    memcpy(test_osw[4].bucket + 8, &last, 8);
    /* a sector that is not there: the filter, nothing in it */
    assert(test_osw_ids("99", ids, &n) && n == 0 && !strcmp(own_snap_scope_by, "fallback"));
    /* the walk off: the filter */
    own_snap_scope_walk_want = 0;
    assert(test_osw_ids("22", ids, &n) && n == 3 && ids[1] == 0x600 && !strcmp(own_snap_scope_by, "filter"));
    own_snap_scope_set("-");
    own_snap_scope_walk_want = own_snap_scope_check_want = -1;
    own_snap_scope_checked = 0;
    own_snap_sectors_n = 0;
    join_world_find = prior_find;
    join_world_map = prior_map;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
}

/* the small index (12 bytes a key) and the same-step read: op 9's form, op 6 reading both forms. */
static void test_own_snap_small_index(void) {
    own_snap_ix full[3] = {
            {0x10, 0x1111222233334444ull, 0x5}, {0x20, 0xaaaabbbbccccddddull, 0}, {0x30, 7, 0}};
    unsigned char idx[24 + sizeof(full)];
    const uint64_t head[2] = {5401, 3};
    memcpy(idx, "X4OSKIX1", 8);
    memcpy(idx + 8, head, 16);
    memcpy(idx + 24, full, sizeof(full));
    assert(own_snap_idx_shape(idx, sizeof(idx)) == sizeof(own_snap_ix));
    size_t size = 0;
    unsigned char *compact = own_snap_idx_small(idx, sizeof(idx), &size);
    assert(compact && size == 24 + 3 * OWN_SNAP_IX2 && !memcmp(compact, "X4OSKIX2", 8));
    assert(own_snap_idx_shape(compact, size) == OWN_SNAP_IX2 && !own_snap_idx_small(compact, size, &size));
    char *hex = own_snap_idx_hex(compact, size);
    assert(hex && strlen(hex) == 2 * size);
    size_t back_size = 0;
    unsigned char *back = own_snap_idx_unhex(hex, strlen(hex), 5401, &back_size);
    assert(back && back_size == size && !memcmp(back, compact, size));
    /* the files: the client's small index and the host's full one of the same step, compared */
    char dir[MAX_PATH], client[MAX_PATH], host[MAX_PATH], name[MAX_PATH];
    assert(GetTempPathA(sizeof(dir), dir));
    snprintf(client, sizeof(client), "%sx4os-test-%lu-c", dir, (unsigned long)GetCurrentProcessId());
    snprintf(host, sizeof(host), "%sx4os-test-%lu-h", dir, (unsigned long)GetCurrentProcessId());
    snprintf(name, sizeof(name), "%s.idx", client);
    assert(own_snap_write(name, back, back_size));
    own_snap_ix hostix[3] = {full[0], full[1], full[2]};
    hostix[1].hash ^= 0x100; /* key 0x20 differs */
    memcpy(idx + 24, hostix, sizeof(hostix));
    snprintf(name, sizeof(name), "%s.idx", host);
    assert(own_snap_write(name, idx, sizeof(idx)));
    uint32_t nh = 0, nc = 0;
    size_t bh = 0, bc = 0;
    uint64_t at = 0;
    int is_small = -1;
    char why[64] = "";
    own_snap_ix *h = own_snap_index_read(host, UINT64_MAX, 0, &nh, &bh, 1, &at, &is_small, why, sizeof(why));
    assert(h && nh == 3 && at == 5401 && !is_small && bh == sizeof(idx));
    assert(GetFileAttributesA(name) != INVALID_FILE_ATTRIBUTES); /* kept */
    assert(!own_snap_index_read(client, 5430, 0, &nc, &bc, 0, NULL, &is_small, why, sizeof(why)) &&
           !strcmp(why, "index:tick"));
    snprintf(name, sizeof(name), "%s.idx", client);
    assert(own_snap_write(name, back, back_size));
    own_snap_ix *c = own_snap_index_read(client, at, 0, &nc, &bc, 0, NULL, &is_small, why, sizeof(why));
    assert(c && nc == 3 && is_small && bc == size && c[0].hash == own_snap_h32(full[0].hash) && !c[0].nib);
    assert(GetFileAttributesA(name) == INVALID_FILE_ATTRIBUTES); /* deleted */
    join_tables t;
    memset(&t, 0, sizeof(t));
    own_snap_diff d;
    assert(own_snap_compare(&t, h, nh, c, nc, 1, &d) && d.nw == 1 && d.w[0] == 0x20 && d.differ == 1 &&
           !d.section[0]);
    free(d.w);
    assert(own_snap_compare(&t, h, nh, h, nh, 0, &d) && d.nw == 0);
    free(d.w);
    /* keys on one side only: the host's 0x30 missing on the client (a host-only key travels, named with
     * its runtime and class), the client's 0x28 unknown to the host: the client stays apart = needs a resync */
    own_snap_ix side[3] = {full[0], full[1], {0x28, 9, 0}};
    join_id_rec idr = {0x7777, 0x30, 12, 0};
    t.ids = &idr;
    t.nids = 1;
    assert(own_snap_compare(&t, full, 3, side, 3, 0, &d) && d.nw == 1 && d.w[0] == 0x30 && d.host_only == 1 &&
           d.client_only == 1 && d.differ == 0 && d.apart_host == 0x30 && d.apart_host_rt == 0x7777 &&
           d.apart_host_class == 12 && d.apart_client == 0x28 && own_snap_needs_resync(&d));
    free(d.w);
    assert(own_snap_compare(&t, full, 3, full, 3, 0, &d) && !own_snap_needs_resync(&d) && !d.apart_host &&
           !d.apart_client);
    free(d.w);
    /* the client-only key is kept for the gone trailer; sent (gone), only the host-only key stays apart */
    assert(own_snap_compare(&t, full, 3, side, 3, 0, &d) && d.ng == 1 && d.g[0] == 0x28);
    d.gone = d.ng;
    assert(own_snap_needs_resync(&d)); /* 0x30: host only, no create */
    free(d.w);
    own_snap_ix only_client[4] = {full[0], full[1], full[2], {0x38, 1, 0}};
    assert(own_snap_compare(&t, full, 3, only_client, 4, 0, &d) && d.client_only == 1 && d.ng == 1 &&
           d.g[0] == 0x38 && own_snap_needs_resync(&d));
    d.gone = d.ng;
    assert(!own_snap_needs_resync(&d));
    free(d.w);
    t.ids = NULL;
    t.nids = 0;
    snprintf(name, sizeof(name), "%s.idx", host);
    DeleteFileA(name);
    free(h);
    free(c);
    free(back);
    free(hex);
    free(compact);
}

/* the gone trailer behind a package, its refusals, the keys' runtime IDs, and what goes with a ship. */
static void test_own_snap_remove(void) {
    const unsigned char pkg[5] = {1, 2, 3, 4, 5};
    const uint64_t keys[3] = {0x11, 0x22, 0x8000000100000033ull};
    size_t size = 0;
    unsigned char *b = own_snap_gone_append(pkg, sizeof(pkg), keys, 3, 5430, &size);
    assert(b && size == sizeof(pkg) + 3 * 8 + 24);
    uint64_t got[OWN_SNAP_GONE_MAX];
    uint32_t n = 9;
    size_t cut = size;
    assert(own_snap_gone_strip(b, &cut, 5431, got, &n) == -1 && cut == size && !n); /* another step's */
    assert(own_snap_gone_strip(b, &cut, 5430, got, &n) == 1 && cut == sizeof(pkg) && n == 3 &&
           !memcmp(got, keys, sizeof(keys)) && !memcmp(b, pkg, sizeof(pkg)));
    cut = sizeof(pkg);
    /* a plain package */
    assert(own_snap_gone_strip(b, &cut, 5430, got, &n) == 0 && cut == sizeof(pkg) && !n);
    b[size - 24] = 0xff; /* a count past the data */
    cut = size;
    assert(own_snap_gone_strip(b, &cut, 5430, got, &n) == -1 && cut == size);
    free(b);
    /* a crew member and a docked ship inside a listed ship go with its kill; a ship of its own does not */
    unsigned char ship[0x80], crew[0x80], docked[0x80], other[0x80];
    memset(ship, 0, sizeof(ship));
    memset(crew, 0, sizeof(crew));
    memset(docked, 0, sizeof(docked));
    memset(other, 0, sizeof(other));
    const uintptr_t up = (uintptr_t)ship;
    memcpy(crew + OWN_SNAP_PARENT_OFFSET, &up, 8);
    memcpy(docked + OWN_SNAP_PARENT_OFFSET, &up, 8);
    unsigned char *obj[5] = {crew, ship, docked, other, NULL};
    const int is_ship[5] = {0, 1, 1, 1, 0};
    unsigned char inside[5];
    own_snap_gone_inside(obj, is_ship, 5, inside);
    assert(inside[0] && !inside[1] && inside[2] && !inside[3] && !inside[4]);
    /* the host-only object's macro name for the row: inline (capacity 15) and on the heap */
    unsigned char macro[0x40];
    char name[96];
    memset(macro, 0, sizeof(macro));
    const uintptr_t mp = (uintptr_t)macro;
    memcpy(ship + X4_OFF_COMPONENT_MACRO, &mp, 8);
    uint64_t length = 9, capacity = 15;
    memcpy(macro + X4_OFF_MACRO_NAME, "ship_xs_a", 9);
    memcpy(macro + X4_OFF_MACRO_NAME_LENGTH, &length, 8);
    memcpy(macro + X4_OFF_MACRO_NAME_CAPACITY, &capacity, 8);
    own_snap_macro_name(ship, name, sizeof(name));
    assert(!strcmp(name, "ship_xs_a"));
    static const char heap[] = "ship_arg_m_frigate_01_a_macro";
    const uintptr_t hp = (uintptr_t)heap;
    length = sizeof(heap) - 1;
    capacity = 31;
    memcpy(macro + X4_OFF_MACRO_NAME, &hp, 8);
    memcpy(macro + X4_OFF_MACRO_NAME_LENGTH, &length, 8);
    memcpy(macro + X4_OFF_MACRO_NAME_CAPACITY, &capacity, 8);
    own_snap_macro_name(ship, name, sizeof(name));
    assert(!strcmp(name, heap));
    own_snap_macro_name(crew, name, sizeof(name)); /* no macro */
    assert(!strcmp(name, "-"));
}

/* 64 children in one record go through the trailer whole; the client's child pass counts a child
 * not found here and does not move it, and sees whether the made zone is already in its sector. */
static void test_own_snap_make_kids(void) {
    assert(OWN_SNAP_MAKE_KIDS == 64u && sizeof(own_snap_make_rec) == 568);
    const unsigned char pkg[2] = {5, 6};
    own_snap_make_rec *r = calloc(1, sizeof(*r)), *got = calloc(OWN_SNAP_MAKE_MAX, sizeof(*got));
    assert(r && got);
    r->key = 0x800b2bfd4146b4b4ull;
    r->sector = 0x31;
    r->nkids = OWN_SNAP_MAKE_KIDS;
    r->kids_all = OWN_SNAP_MAKE_KIDS + 3;
    for (uint32_t k = 0; k < OWN_SNAP_MAKE_KIDS; k++) {
        r->kids[k] = 0x1000 + k;
    }
    r->zref_count = 2;
    r->zref_time = 77;
    size_t msize = 0, cut;
    uint32_t n = 0;
    unsigned char *m =
            own_snap_trailer_append(pkg, sizeof(pkg), r, sizeof(*r), 1, 3000, OWN_SNAP_MAKE_MAGIC, &msize);
    assert(m && msize == sizeof(pkg) + sizeof(*r) + 24);
    cut = msize;
    assert(own_snap_trailer_strip(m, &cut, 3000, OWN_SNAP_MAKE_MAGIC, sizeof(*got), OWN_SNAP_MAKE_MAX, got,
                                  &n) == 1 &&
           n == 1 && cut == sizeof(pkg) && !memcmp(got, r, sizeof(*r)) && got->kids[63] == 0x103f);
    /* an old OSMAKE02 trailer is not this one */
    cut = msize;
    assert(own_snap_trailer_strip(m, &cut, 3000, 0x3230454b414d534full, sizeof(*got), OWN_SNAP_MAKE_MAX, got,
                                  &n) != 1);
    free(m);
    /* the child pass: no child here (runtime 0) -> counted, not found, not moved; the zone's parent is the sector */
    _Alignas(16) unsigned char sector[0x100], zone[0x100];
    memset(sector, 0, sizeof(sector));
    memset(zone, 0, sizeof(zone));
    const uintptr_t up = (uintptr_t)sector;
    memcpy(zone + OWN_SNAP_PARENT_OFFSET, &up, 8);
    uint64_t keys[1] = {0x1000}, rt[1] = {0};
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    r->nkids = 2;
    own_snap_make_kids(r, zone, sector, keys, rt, 1, 1);
    assert(own_snap_cr.row.kids == 2 && !own_snap_cr.row.kids_found && !own_snap_cr.row.kids_moved &&
           !own_snap_cr.row.kids_unmoved && own_snap_cr.row.zone_in == 1);
    memset(zone + OWN_SNAP_PARENT_OFFSET, 0, 8); /* not yet in its sector */
    own_snap_make_kids(r, zone, sector, keys, rt, 1, 1);
    assert(own_snap_cr.row.kids == 4 && own_snap_cr.row.zone_in == 1);
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    free(got);
    free(r);
}

/* Of the objects of test_own_snap_make only this one is a zone. */
static int tmake_zone(uint64_t runtime) {
    return runtime == 0x7002;
}
static int tmake_every(uint64_t runtime) {
    return runtime != 0;
}
/* the make trailer behind the gone trailer, the records' keys, the class kept for a host-only key, and
 * needs_resync once the host-only zone went as a make record. */
static void test_own_snap_make(void) {
    const unsigned char pkg[3] = {7, 8, 9};
    const uint64_t gone[1] = {0x44};
    own_snap_make_rec r[2];
    memset(r, 0, sizeof(r));
    r[0].key = 0x800b2bfd4146b4b4ull;
    r[0].sector = 0x31;
    r[0].pos[0] = 1.5f;
    r[0].nkids = 2;
    r[0].kids_all = 2;
    r[0].kids[0] = 0x55;
    r[0].kids[1] = 0x31;
    r[1].key = 0x8000000100000077ull;
    r[1].sector = 0x31;
    size_t gsize = 0, msize = 0;
    unsigned char *g = own_snap_gone_append(pkg, sizeof(pkg), gone, 1, 3000, &gsize);
    unsigned char *m =
            g ? own_snap_trailer_append(g, gsize, r, sizeof(*r), 2, 3000, OWN_SNAP_MAKE_MAGIC, &msize) : NULL;
    assert(m && msize == gsize + 2 * sizeof(*r) + 24);
    static own_snap_make_rec got[OWN_SNAP_MAKE_MAX]; /* too large for the stack */
    uint64_t keys[OWN_SNAP_GONE_MAX];
    uint32_t n = 9, ng = 9;
    size_t cut = msize;
    /* the gone strip sees no gone trailer last: unchanged */
    assert(own_snap_gone_strip(m, &cut, 3000, keys, &ng) == 0 && cut == msize && !ng);
    assert(own_snap_trailer_strip(m, &cut, 2999, OWN_SNAP_MAKE_MAGIC, sizeof(*got), OWN_SNAP_MAKE_MAX, got,
                                  &n) == -1);
    assert(own_snap_trailer_strip(m, &cut, 3000, OWN_SNAP_MAKE_MAGIC, sizeof(*got), 1, got, &n) ==
           -1); /* > max */
    assert(own_snap_trailer_strip(m, &cut, 3000, OWN_SNAP_MAKE_MAGIC, sizeof(*got), OWN_SNAP_MAKE_MAX, got,
                                  &n) == 1 &&
           n == 2 && cut == gsize && !memcmp(got, r, sizeof(r)));
    assert(own_snap_gone_strip(m, &cut, 3000, keys, &ng) == 1 && ng == 1 && keys[0] == 0x44 &&
           cut == sizeof(pkg) && !memcmp(m, pkg, sizeof(pkg)));
    free(m);
    free(g);
    /* every named key once, sorted; a key's runtime ID by its place */
    static uint64_t all[OWN_SNAP_MAKE_MAX * (2u + OWN_SNAP_MAKE_KIDS)];
    const uint64_t rt[4] = {0x901, 0x902, 0x903, 0x904};
    assert(own_snap_make_keys(r, 2, all) == 4 && all[0] == 0x31 && all[1] == 0x55 &&
           all[2] == 0x8000000100000077ull && all[3] == 0x800b2bfd4146b4b4ull);
    assert(own_snap_rt_in(all, rt, 4, 0x55) == 0x902 &&
           own_snap_rt_in(all, rt, 4, 0x800b2bfd4146b4b4ull) == 0x904 && !own_snap_rt_in(all, rt, 4, 0x56));
    assert(OWN_SNAP_KEY_TICK(0x800b2bfd4146b4b4ull) == 0xb2bu);
    /* the compare keeps a host-only CREATED zone for the make records; a saved one is not kept */
    own_snap_make_zone = tmake_zone;
    own_snap_ix host[3] = {{0x10, 1, 0}, {0x20, 2, 0}, {0x8000000100000030ull, 3, 0}},
                client[1] = {{0x10, 1, 0}};
    join_id_rec idr[2] = {{0x7001, 0x20, WORLD_KEY_SAVED, 0},
                          {0x7002, 0x8000000100000030ull, WORLD_KEY_CREATED, 0}};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = idr;
    t.nids = 2;
    own_snap_diff d;
    assert(own_snap_compare(&t, host, 3, client, 1, 0, &d) && d.host_only == 2 && d.nhk == 1 &&
           d.hk[0] == 0x8000000100000030ull && own_snap_needs_resync(&d));
    d.made = 1;
    assert(own_snap_needs_resync(&d)); /* 0x20 still host only */
    d.made = 2;
    assert(!own_snap_needs_resync(&d));
    d.kids_over = 1; /* a zone with more children than its record names stays apart */
    assert(own_snap_needs_resync(&d));
    free(d.w);
    /* the parts of a new ship, more than the list holds, stand before the new zone: they do not take its place */
    enum { PARTS_NEW = OWN_SNAP_MAKE_MAX + 6 };
    static own_snap_ix news[PARTS_NEW + 1];
    static join_id_rec ids[PARTS_NEW + 1];
    for (uint32_t i = 0; i <= PARTS_NEW; i++) {
        const uint64_t key = 0x8000000100000100ull + i;
        news[i] = (own_snap_ix){key, 1, 0};
        ids[i] = (join_id_rec){i == PARTS_NEW ? 0x7002 : 0x8000 + i, key, WORLD_KEY_CREATED, 0};
    }
    t.ids = ids;
    t.nids = PARTS_NEW + 1;
    assert(own_snap_compare(&t, news, PARTS_NEW + 1, client, 0, 0, &d) && d.host_only == PARTS_NEW + 1 && d.nhk == 1 &&
           d.hk[0] == news[PARTS_NEW].key && !d.over);
    free(d.w);
    /* a rock field's zones, more than a package makes: it says how many it leaves out, and so it does of what nobody looks at */
    own_snap_make_zone = tmake_every;
    assert(own_snap_compare(&t, news, PARTS_NEW + 1, client, 0, 0, &d) && d.nhk == OWN_SNAP_MAKE_MAX && d.over == 7 &&
           d.nlooked == PARTS_NEW + 1);
    free(d.w);
    own_snap_make_zone = tmake_zone;
    /* A zone without a record has a number like any other object, and one that is no zone gets none. Nothing is written down
     * of it: it is in the list of those to make, and when it is not there any more it is told as gone. */
    uint32_t have = 0;
    own_snap_ix *sums = malloc(sizeof(*sums));
    t.ids = idr;
    t.nids = 2;
    assert(sums && (sums = own_snap_bare_add(&t, sums, &have)) != NULL && have == 1 &&
           sums[0].key == 0x8000000100000030ull && own_snap_is_bare(&sums[0]));
    sums[0] = (own_snap_ix){0x20, 2, 0};
    assert((sums = own_snap_bare_add(&t, sums, &have)) != NULL && have == 2 && sums[0].key == 0x20 && sums[0].hash == 2 &&
           !own_snap_is_bare(&sums[0]) && own_snap_is_bare(&sums[1]));
    assert((sums = own_snap_bare_add(&t, sums, &have)) != NULL && have == 2);
    assert(own_snap_compare(&t, sums, 2, sums, 1, 0, &d) && d.nw == 1 && d.nhk == 1);
    own_snap_bare_leave(&d, sums, 2);
    assert(!d.nw && d.nhk == 1 && d.hk[0] == 0x8000000100000030ull);
    free(d.w);
    assert(own_snap_compare(&t, sums, 2, NULL, 0, 0, &d) && d.nw == 2);
    own_snap_bare_leave(&d, sums, 2);
    assert(d.nw == 1 && d.w[0] == 0x20);
    free(d.w);
    uint64_t went[2] = {0};
    assert(own_snap_turn_gone(sums, 2, sums, 1, went, 2) == 1 && went[0] == 0x8000000100000030ull);
    free(sums);
    own_snap_make_zone = own_snap_make_is;
    test_own_snap_zref();
    test_own_snap_make_kids();
}

/* a zone reference table of one node (the header's +8 the root), the zone the test makes,
 * X4's add calls and the lock's depth */
static struct {
    _Alignas(16) unsigned char head[48], node[56], zone[32];
    unsigned adds, depth;
} tosz;
static void tosz_lock(int enter) {
    if (enter) {
        ++tosz.depth;
    } else {
        assert(tosz.depth);
        --tosz.depth;
    }
}
/* X4's add for a zone without an entry: the table's one node, count 1 and time 5.0 (the creator's) */
static void tosz_add(unsigned char *zone) {
    uint64_t id = 0, one = 1;
    const int32_t count = 1;
    const double time = 5.0;
    unsigned char *n = tosz.node;
    assert(tosz.depth);
    memcpy(&id, zone + 8, 8);
    memset(tosz.node, 0, sizeof(tosz.node));
    memcpy(n + JOIN_ZREF_KEY, &id, 8);
    memcpy(n + JOIN_ZREF_COUNT, &count, 4);
    memcpy(n + JOIN_ZREF_TIME, &time, 8);
    memcpy(tosz.head + 8, &n, 8);
    memcpy(tosz.head + JOIN_ZREF_BEGIN, &n, 8);
    memcpy(tosz.head + JOIN_ZREF_SIZE, &one, 8);
    ++tosz.adds;
}
/* the record carries the host's entry; the made zone gets it (X4's add when it has none, then the
 * host's count and time); a record without an entry gives nothing; a second give adds no second entry */
static void test_own_snap_zref(void) {
    void (*lock)(int) = join_zref_lock;
    void (*add)(unsigned char *) = join_zref_add;
    unsigned char *head = join_zref_head_test;
    join_zref_lock = tosz_lock;
    join_zref_add = tosz_add;
    join_zref_head_test = tosz.head;
    memset(tosz.head, 0, sizeof(tosz.head));
    memset(tosz.zone, 0, sizeof(tosz.zone));
    tosz.adds = tosz.depth = 0;
    const uint64_t zone_rt = 112;
    memcpy(tosz.zone + 8, &zone_rt, 8);
    own_snap_make_rec r;
    memset(&r, 238, sizeof(r)); /* every byte set */
    own_snap_zref_read(zone_rt, &r); /* an empty table: no entry */
    assert(!r.zref_has && !r.zref_count && !r.zref_time && !tosz.depth);
    assert(!own_snap_zref_give(tosz.zone, zone_rt, &r) && !tosz.adds);
    const double host_time = 1234.5;
    r.zref_has = 1;
    r.zref_count = 2;
    memcpy(&r.zref_time, &host_time, 8);
    assert(own_snap_zref_give(tosz.zone, zone_rt, &r) && tosz.adds == 1 && !tosz.depth);
    own_snap_make_rec back;
    memset(&back, 0, sizeof(back));
    own_snap_zref_read(zone_rt, &back);
    assert(back.zref_has == 1 && back.zref_count == 2 && back.zref_time == r.zref_time);
    r.zref_count = 3;
    assert(own_snap_zref_give(tosz.zone, zone_rt, &r) && tosz.adds == 1); /* the entry is there: no add */
    own_snap_zref_read(zone_rt, &back);
    assert(back.zref_count == 3);
    own_snap_zref_read(zone_rt + 1, &back); /* another zone: none */
    assert(!back.zref_has && !back.zref_count);
    join_zref_lock = lock;
    join_zref_add = add;
    join_zref_head_test = head;
}
/* A sector read in two portions, each in the order of its keys, the second with a key below the first one's: the reader
 * takes the package of both, in one order. The records of one object keep theirs. */
static void test_own_snap_portions(void) {
    const uint64_t keys[4] = {7, 11, 5, 9}, hulls[4] = {102, 100, 103, 101}; /* as read; as told, by the keys */
    join_health_rec health[4];
    uint64_t picked[4] = {5, 7, 9, 11};
    join_tables cut, back;
    own_snap_diff d;
    join_buf out = {0};
    const char *why = NULL;
    memset(health, 0, sizeof(health));
    memset(&cut, 0, sizeof(cut));
    memset(&d, 0, sizeof(d));
    d.w = picked;
    d.nw = 4;
    for (uint32_t i = 0; i < 4; i++) {
        health[i].portable = keys[i];
        health[i].hull = 100u + i;
    }
    for (uint32_t portion = 0; portion < 2; portion++) {
        join_tables t;
        memset(&t, 0, sizeof(t));
        t.version = JOIN_PACKAGE_VERSION;
        t.gate.tick = 600;
        t.gate.slot = 1;
        t.health = &health[portion * 2u];
        t.nhealth = 2;
        assert(own_snap_cut_add(&cut, &t, &d));
    }
    assert(own_snap_cut_build(&cut, &out));
    const int read = join_package_parse(out.data, out.size, &back, &why);
    if (!read) {
        printf("own_snap_portions: %s\n", why);
    }
    assert(read && back.nhealth == 4);
    for (uint32_t i = 0; i < 4; i++) {
        assert(back.health[i].portable == picked[i] && back.health[i].hull == hulls[i]);
    }
    join_tables_free(&back);
    join_tables_free(&cut);
    free(out.data);
    uint64_t rows[5][2] = {{1, 7}, {2, 7}, {3, 5}, {4, 7}, {5, 5}};
    const uint64_t in_order[5][2] = {{3, 5}, {5, 5}, {1, 7}, {2, 7}, {4, 7}};
    assert(own_snap_in_order(rows, 5, sizeof(rows[0]), sizeof(uint64_t)));
    assert(!memcmp(rows, in_order, sizeof(rows)));
    assert(own_snap_in_order(rows, 5, sizeof(rows[0]), sizeof(uint64_t)) && !memcmp(rows, in_order, sizeof(rows)));
    assert(own_snap_in_order(NULL, 0, 16, 8));
}
/* The times of a ship's flight controller go where its record goes, one beside the other, and one that changed alone is a
 * change of the ship. */
static void test_own_snap_times(void) {
    join_agent_rec agent[3];
    join_agtt_rec times[3];
    uint64_t picked[2] = {5, 9}, records;
    uint32_t n[2];
    join_tables t, cut;
    own_snap_diff d;
    memset(agent, 0, sizeof(agent));
    memset(times, 0, sizeof(times));
    memset(&t, 0, sizeof(t));
    memset(&cut, 0, sizeof(cut));
    memset(&d, 0, sizeof(d));
    for (uint32_t i = 0; i < 3; i++) {
        agent[i].portable = times[i].portable = 9u - 2u * i;
        times[i].v[1] = 100u + i;
    }
    t.agent = agent;
    t.agtt = times;
    t.nagent = t.nagtt = 3;
    own_snap_ix *before = own_snap_index_of(&t, &n[0], &records);
    assert(before && n[0] == 3 && records == 6);
    times[2].v[1]++; /* the ship 5 */
    own_snap_ix *now = own_snap_index_of(&t, &n[1], &records);
    assert(now && n[1] == 3 && now[0].key == 5 && now[0].hash != before[0].hash &&
           !((now[0].nib ^ before[0].nib) & ~(15ull << 32)) && !memcmp(now + 1, before + 1, 2 * sizeof(*now)));
    free(before);
    free(now);
    d.w = picked;
    d.nw = 2;
    /* the way a model keeps goes with the ship, and is no change of it (bends_of.h) */
    join_splm_rec way[2];
    join_splme_rec piece[2];
    memset(way, 0, sizeof(way));
    memset(piece, 0, sizeof(piece));
    way[0].portable = piece[0].portable = 5;
    way[1].portable = piece[1].portable = 7;
    way[0].entries[0] = way[1].entries[0] = 1;
    t.splm = way;
    t.splme = piece;
    t.nsplm = t.nsplme = 2;
    own_snap_ix *with = own_snap_index_of(&t, &n[0], &records);
    assert(with && n[0] == 3 && records == 6);
    free(with);
    assert(own_snap_cut_add(&cut, &t, &d) && cut.nagent == 2 && cut.nagtt == 2);
    for (uint32_t i = 0; i < 2; i++) {
        assert(cut.agtt[i].portable == cut.agent[i].portable && cut.agtt[i].v[1] == (i ? 103u : 100u));
    }
    assert(cut.nsplm == 1 && cut.splm[0].portable == 5 && cut.nsplme == 1 && cut.splme[0].portable == 5 && !cut.nsplmseg);
    join_tables_free(&cut);
}
#ifdef X4_RUST_BRIDGE
/* Object 9 changed in its shield alone: its hull is told and counts as the same. Object 5 is new, 7 did not change. */
static void test_own_snap_weigh(void) {
    join_health_rec health[3];
    join_shield_rec shield[1];
    join_tables t;
    own_snap_diff d;
    char row[256] = "row";
    memset(health, 0, sizeof(health));
    memset(shield, 0, sizeof(shield));
    memset(&t, 0, sizeof(t));
    for (uint32_t i = 0; i < 3; i++) {
        health[i].portable = 5u + 2u * i;
        health[i].hull = 100u + i;
    }
    shield[0].portable = 9;
    t.health = health;
    t.nhealth = 3;
    t.shield = shield;
    t.nshield = 1;
    const own_snap_ix now[3] = {{5, 1, 1}, {7, 2, 2}, {9, 3, 0x203}}, before[2] = {{7, 2, 2}, {9, 4, 0x103}};
    memset(own_snap_turn_told, 0, sizeof(own_snap_turn_told));
    memset(own_snap_turn_same, 0, sizeof(own_snap_turn_same));
    own_snap_turn_weights(row, sizeof(row));
    assert(!strcmp(row, "row"));
    assert(own_snap_compare(&t, now, 3, before, 2, 0, &d) && d.nw == 2);
    own_snap_turn_weigh(&t, now, 3, before, 2, &d);
    free(d.w);
    assert(own_snap_turn_told[0] == 2 * sizeof(health[0]) && own_snap_turn_same[0] == sizeof(health[0]));
    assert(own_snap_turn_told[2] == sizeof(shield[0]) && !own_snap_turn_same[2]);
    own_snap_turn_told[1] = 3u << 10;
    own_snap_turn_same[1] = 1u << 10;
    own_snap_turn_weights(row, sizeof(row));
    assert(strstr(row, "row | told_kb=") == row && strstr(row, ",3/1,"));
    memset(own_snap_turn_told, 0, sizeof(own_snap_turn_told));
    memset(own_snap_turn_same, 0, sizeof(own_snap_turn_same));
}
/* The next turn of a sector with the ships `t`, of which 5 and 9 changed: how many solvers it tells. */
static uint32_t tos_solvers(const join_tables *t, int which) {
    uint64_t changed[2] = {5, 9};
    own_snap_diff d;
    memset(&d, 0, sizeof(d));
    d.w = changed;
    d.nw = 2;
    own_snap_turn.sector = 0x99;
    assert(own_snap_cut_add(&own_snap_turn.changed, t, &d) && own_snap_turn.changed.nsolver == 2);
    assert(own_snap_turn_solvers(t) && own_snap_turn.nsolvers == 3);
    own_snap_turn_solvers_leave(0, 0, which);
    const uint32_t n = own_snap_turn.changed.nsolver;
    for (uint32_t i = 0; i < n; i++) { /* what is told is whole */
        const join_solver_rec *own = &own_snap_turn.changed.solver[i];
        assert(!memcmp(own, &t->solver[own->portable == 5 ? 2 : 0], sizeof(*own)));
    }
    own_snap_solvers_told(own_snap_told_at(0x99));
    own_snap_turn_end();
    return n;
}
/* A motion solver goes with its ship only when it is not the one the others were told last. */
static void test_own_snap_solvers(void) {
    static join_solver_rec solver[3]; /* as they are read: by runtime ID */
    static const uint64_t ship[3] = {9, 7, 5};
    join_tables t;
    memset(&t, 0, sizeof(t));
    for (uint32_t i = 0; i < 3; i++) {
        solver[i].portable = ship[i];
        memset(solver[i].data, (int)i + 1, sizeof(solver[i].data));
    }
    t.solver = solver;
    t.nsolver = 3;
    own_snap_turns_by();
    assert(tos_solvers(&t, 0) == 2 && !own_snap_turn_left); /* the first turn: nobody was told one */
    assert(tos_solvers(&t, 0) == 0 && own_snap_turn_left == 2);
    solver[0].data[JOIN_SOLVER_BYTES - 1u] ^= 1u;
    assert(tos_solvers(&t, 0) == 1 && own_snap_turn_left == 3);
    solver[2].data[0] ^= 1u;
    assert(tos_solvers(&t, 0) == 1 && own_snap_turn_left == 4);
    assert(tos_solvers(&t, 1) == 2 && own_snap_turn_left == 4); /* the sector is handed over */
    /* The first of the last turns in flight: one that is another now stays with the others as it was, and so its ship is otherwise
     * for them; the next turn tells it. */
    static own_snap_ix sums[3] = {{5, 50, 1}, {7, 70, 1}, {9, 90, 1}};
    own_snap_told *told = own_snap_told_at(0x99);
    own_snap_ix *const had = told->sums;
    const uint32_t count = told->count;
    solver[0].data[0] ^= 1u;
    assert(tos_solvers(&t, OWN_SNAP_SOLVERS_NEW) == 0 && own_snap_turn_left == 5);
    told->sums = sums;
    told->count = 3;
    own_snap_solvers_owed(told);
    own_snap_solvers_owed(told); /* once */
    assert(sums[0].hash == 50 && sums[1].hash == 70 && sums[2].hash == (90 ^ 1u));
    told->sums = had;
    told->count = count;
    assert(tos_solvers(&t, 0) == 1 && own_snap_turn_left == 6);
    /* One the others have none of goes with it. */
    own_snap_solvers_forget(told, 1ull << own_snap_check_part(5));
    assert(tos_solvers(&t, OWN_SNAP_SOLVERS_NEW) == 1 && own_snap_turn_left == 7);
    /* Another PC says that it has the ship 5, or all, otherwise. */
    own_snap_solvers_forget(own_snap_told_at(0x99), 1ull << own_snap_check_part(5));
    assert(own_snap_check_part(5) != own_snap_check_part(9) && tos_solvers(&t, 0) == 1);
    own_snap_solvers_forget(own_snap_told_at(0x99), UINT64_MAX);
    assert(tos_solvers(&t, 0) == 2 && tos_solvers(&t, 0) == 0);
    /* The weight, when it is asked for. */
    own_snap_turn.changed = t;
    own_snap_weigh_want = 0;
    own_snap_turn_pack_weigh();
    assert(!own_snap_turn_packed[14]);
    own_snap_weigh_want = 1;
    own_snap_turn_pack_weigh();
    assert(own_snap_turn_packed[14] && own_snap_turn_packed[14] < sizeof(solver) / 4u && !own_snap_turn_packed[0]);
    own_snap_weigh_want = -1;
    memset(&own_snap_turn.changed, 0, sizeof(own_snap_turn.changed)); /* `t` is this test's own */
    own_snap_turns_by();
    assert(!own_snap_turn_left && !own_snap_turn_packed[14] && !own_snap_told_at(0x99)->solvers);
    own_snap_turns_by();
}
#endif
/* The package of a narrow repair holds the picked keys' records and nothing of the whole world's: the pathing table, 430 KB
 * in a busy universe, stays at home, and the reader still takes the package. */
static void test_own_snap_cut(void) {
    enum { PATHS = 4096 };
    join_health_rec health[3];
    join_path_rec *path = calloc(PATHS, sizeof(*path));
    uint64_t picked[1] = {9};
    join_tables t, back;
    own_snap_diff d;
    join_buf out = {0};
    const char *why = NULL;
    assert(path);
    memset(health, 0, sizeof(health));
    memset(&t, 0, sizeof(t));
    memset(&d, 0, sizeof(d));
    for (uint32_t i = 0; i < 3; i++) {
        health[i].portable = 5u + 2u * i;
        health[i].hull = 100u + i;
    }
    t.version = JOIN_PACKAGE_VERSION;
    t.gate.tick = 600;
    t.gate.slot = 1;
    t.health = health;
    t.nhealth = 3;
    t.path = path;
    t.npath = PATHS;
    d.w = picked;
    d.nw = 1;
    assert(own_snap_cut(&t, &d, &out) && out.size < PATHS * sizeof(*path) / 4u);
    assert(t.path == path && t.npath == PATHS);
    const int read = join_package_parse(out.data, out.size, &back, &why);
    if (!read) {
        printf("own_snap_cut: %s\n", why);
    }
    assert(read && back.nhealth == 1 && back.health[0].portable == 9 && back.health[0].hull == 102);
    join_tables_free(&back);
    free(out.data);
    free(path);
    test_own_snap_portions();
    test_own_snap_times();
#ifdef X4_RUST_BRIDGE
    test_own_snap_weigh();
    test_own_snap_solvers();
#endif
}
