/* Traverse active sectors, highways and docking bays in container order. */
static int mdg_bay_holder(uint32_t type) {
    for (unsigned i = 0; i < sizeof(mdg_bay_holders) / sizeof(*mdg_bay_holders); i++) {
        if (mdg_bay_holders[i] == type) {
            return 1;
        }
    }
    return 0;
}
/* The docked walk below a station or an L/XL ship of a near space: holders -> bays -> the ships in them. */
typedef struct {
    mdg_space_walk *w;
    unsigned char *bay;
    uint64_t bay_key, aux;
    unsigned depth;
    int late; /* the bay's key and platform at its first ship: 2 read there, 1 compared, 0 read (or no bay) */
} mdg_dock_walk;
static int mdg_dock_tree(mdg_space_walk *w, unsigned char *node, unsigned depth, unsigned char *bay);
/* X4MP_V3_PROBE part 8: only a docked ship's row names its bay's key and its platform's hash, and most bays
 * are empty. Both are read when the bay's first ship is met, in the same step of the same resting world. */
static int mdg_bays_late(void) {
    return x4_v3_probe(V3_PROBE_BAYS);
}
static int (*mdg_bay_way)(void) = mdg_bays_late;
static void mdg_bay_read(mdg_walk *o, unsigned char *bay, uint64_t *key, uint64_t *platform) {
    uint64_t runtime = 0;
    (void)mdg_live(bay, &runtime, NULL);
    *key = mdg_key(runtime);
    *platform = mdg_platform(bay);
    ++o->bays_read;
}
static void mdg_bay_late(mdg_dock_walk *d) {
    uint64_t key = 0, platform = 0;
    mdg_bay_read(d->w->out, d->bay, &key, &platform);
    if (d->late == 2) {
        d->bay_key = key;
        d->aux = platform;
        x4_v3_probe_count(V3_PROBE_BAYS, -1);
    } else {
        x4_v3_probe_count(V3_PROBE_BAYS, key == d->bay_key && platform == d->aux);
    }
    d->late = 0;
}
static int mdg_visit_docked(unsigned char *child, void *context) {
    mdg_dock_walk *d = context;
    mdg_space_walk *w = d->w;
    uintptr_t vtable = 0;
    uint64_t runtime = 0;
    uint32_t type = 0;
    if (++w->dock_children > MDG_DOCK_CHILDREN) {
        w->dock_capped = 1;
        return 0;
    }
    if (!mdg_read(child, &vtable, 8) || vtable < (uintptr_t)image || vtable >= (uintptr_t)X4P(0x6fa9000u)) {
        return 1;
    }
    type = (uint32_t)(X4R(vtable));
    if (d->bay) {
        if (!mdg_is_ship(type) || !mdg_live_known(child, &runtime)) {
            return 1;
        }
        if (d->late) {
            mdg_bay_late(d);
        }
        return mdg_ship_row(w, child, runtime, type, d->bay_key, w->flags | MDG_FLAG_DOCKED, d->aux);
    }
    if (d->depth + 1 >= MDG_DOCK_DEPTH || !(type == MDG_BAY || mdg_bay_holder(type)) ||
        !mdg_live_known(child, &runtime)) {
        return 1;
    }
    return mdg_dock_tree(w, child, d->depth + 1, type == MDG_BAY ? child : NULL);
}
/* 0: the walk must stop (a cap); 1: go on. An unreadable container counts as the cap (the space's
 * marker row). */
static int mdg_dock_tree(mdg_space_walk *w, unsigned char *node, unsigned depth, unsigned char *bay) {
    mdg_dock_walk d = {.w = w, .bay = bay, .depth = depth};
    if (bay) {
        ++w->out->bays;
        d.late = mdg_bay_way();
        if (d.late != 2) {
            mdg_bay_read(w->out, bay, &d.bay_key, &d.aux);
        }
    }
    if (mdg_children(node, mdg_visit_docked, &d) < 0 && !w->dock_capped) {
        w->dock_capped = 2;
    }
    return !w->dock_capped && w->ships <= MDG_SPACE_SHIPS;
}
static int mdg_visit_ship(unsigned char *child, void *context) {
    mdg_space_walk *w = context;
    uint64_t runtime = 0;
    uintptr_t vtable = 0;
    if (++w->children > MDG_SPACE_CHILDREN) {
        return 0;
    }
    /* the class first: one read for the many children that are no ship (stations, asteroids,
     * lockboxes, wrecks) */
    if (!mdg_read(child, &vtable, 8) || vtable < (uintptr_t)image || vtable >= (uintptr_t)X4P(0x6fa9000u)) {
        return 1;
    }
    const uint32_t klass = (uint32_t)(X4R(vtable));
    const int in_near = (w->flags & MDG_FLAG_NEAR) != 0 && !w->no_docks;
    if (!mdg_is_ship(klass)) {
        if (in_near && klass == MDG_STATION && mdg_live_known(child, NULL)) {
            return mdg_dock_tree(w, child, 0, NULL);
        }
        return 1;
    }
    if (!mdg_live_known(child, &runtime)) {
        return 1;
    }
    if (!mdg_ship_row(w, child, runtime, klass, w->space, w->flags, 0)) {
        return 0;
    }
    /* an L/XL ship of a near space: the ships in its bays (a carrier's) */
    if (in_near && (klass == 0x2b9bff8u || klass == 0x2b99a88u)) {
        return mdg_dock_tree(w, child, 0, NULL);
    }
    return 1;
}
static void mdg_space(mdg_walk *o, unsigned char *space, uint64_t runtime, unsigned flags) {
    const unsigned first = o->nrows;
    mdg_space_walk w = {.out = o, .space = mdg_key(runtime), .flags = flags};
    w.no_docks = (flags & MDG_FLAG_NEAR) && mdg_was_owned(space);
    const int n = mdg_children(space, mdg_visit_ship, &w);
    o->children += w.children;
    o->dock_children += w.dock_children;
    /* the space's count: its ships, or its cap's marker (a walk stopped early counts what its order
     * met first) */
    const uint32_t count = n < 0                             ? 0xffffffffu
                           : w.children > MDG_SPACE_CHILDREN ? 0xfffffffeu
                           : w.ships > MDG_SPACE_SHIPS       ? 0xfffffffdu
                           : w.dock_capped
                                   ? 0xfffffffbu - (w.dock_capped - 1u)
                                   : w.ships; /* 0xfffffffb: the docked walk's cap, 0xfffffffa: unreadable */
    if (w.dock_capped) {
        ++o->dock_capped;
    }
    if (!count && !(flags & MDG_FLAG_NEAR) && mdg_was_owned(space)) {
        return; /* X4 lets an empty zone go within two seconds, and the look before the opening passes over it */
    }
    o->tally += mdg_mix(mdg_mix(flags, w.space), count); /* a sum: free of the spaces' order */
    if (o->overflow || o->nblocks >= MDG_SPACES_MAX) {
        o->overflow = 1;
        o->nrows = first;
        return;
    }
    mdg_block *b = &o->blocks[o->nblocks];
    memset(b, 0, sizeof(*b));
    b->key = w.space;
    b->flags = flags;
    b->walk = (uint32_t)(o - mdg.walks);
    if (count != w.ships) {
        /* all or nothing: a marker row of the counts that do not depend on the container's order */
        o->nrows = first;
        if (o->nrows >= MDG_STEP_ROWS) {
            o->overflow = 1;
            return;
        }
        mdg_row *r = &o->rows[o->nrows++];
        memset(r, 0, sizeof(*r));
        r->space = w.space;
        r->flags = flags | MDG_FLAG_CAPPED | (n < 0 ? MDG_FLAG_UNREAD : 0u);
        r->count = count;
        r->hash = mdg_row_hash(r);
        ++o->capped;
    }
    b->first = first;
    b->count = o->nrows - first;
    b->hash = mdg_order_block(b);
    ++o->nblocks;
}
/* The first space up a slot ship's parent chain (itself excluded). */
static unsigned char *mdg_space_of(unsigned char *object, uint64_t *runtime) {
    unsigned char *at = object;
    for (unsigned depth = 0; depth < MDG_DEPTH; depth++) {
        unsigned char *parent = NULL;
        uint32_t type = 0;
        if (!mdg_read(at + 0x70, &parent, 8) || !mdg_live(parent, runtime, &type)) {
            return NULL;
        }
        if (mdg_is_space(type)) {
            return parent;
        }
        at = parent;
    }
    return NULL;
}
/* The slice list: the galaxy's sectors and cluster-level highways, sorted by key (the galaxy: the
 * parent of the first cluster up a slot ship's chain). */
typedef struct {
    unsigned want_highways;
} mdg_list_walk;
static int mdg_list_add(unsigned char *child, void *context) {
    const unsigned want_highways = context ? ((mdg_list_walk *)context)->want_highways : 0u;
    uint64_t runtime = 0;
    uint32_t type = 0;
    if (!mdg_live(child, &runtime, &type) ||
        !(type == MDG_SECTOR || (want_highways && type == MDG_HIGHWAY))) {
        return 1;
    }
    if (mdg.nentries >= MDG_ENTRIES_MAX) {
        mdg.entries_full = 1;
        return 0;
    }
    mdg.entries[mdg.nentries++] = (mdg_entry){mdg_key(runtime), runtime};
    return 1;
}
static int mdg_list_cluster(unsigned char *child, void *context) {
    (void)context;
    uint32_t type = 0;
    if (!mdg_live(child, NULL, &type) || type != MDG_CLUSTER) {
        return 1;
    }
    mdg_list_walk walk = {1};
    return mdg_children(child, mdg_list_add, &walk) >= 0 && !mdg.entries_full;
}
static int mdg_entry_order(const void *x, const void *y) {
    const mdg_entry *a = x, *b = y;
    return a->key < b->key ? -1 : a->key > b->key;
}
static unsigned char *mdg_galaxy(unsigned char *ship) {
    unsigned char *at = ship;
    for (unsigned depth = 0; at && depth < MDG_DEPTH; depth++) {
        unsigned char *parent = NULL;
        uint32_t type = 0;
        if (!mdg_read(at + 0x70, &parent, 8) || !mdg_live(parent, NULL, &type)) {
            return NULL;
        }
        if (type == MDG_CLUSTER) {
            unsigned char *galaxy = NULL;
            return mdg_read(parent + 0x70, &galaxy, 8) ? mdg_live(galaxy, NULL, NULL) : NULL;
        }
        at = parent;
    }
    return NULL;
}
static void mdg_list_build(unsigned char *galaxy, uint64_t tick) {
    mdg.nentries = 0;
    mdg.entries_full = 0;
    mdg.entries_tick = tick;
    if (!galaxy || mdg_children(galaxy, mdg_list_cluster, NULL) < 0) {
        mdg.nentries = 0;
        ++mdg.galaxy_missing;
        return;
    }
    qsort(mdg.entries, mdg.nentries, sizeof(*mdg.entries), mdg_entry_order);
}
static int mdg_slice_space(unsigned char *child, void *context) {
    uint64_t runtime = 0;
    uint32_t type = 0;
    if (!mdg_live(child, &runtime, &type) || !mdg_is_space(type)) {
        return 1;
    }
    mdg_space(context, child, runtime, MDG_FLAG_SLICE);
    return 1;
}
static int mdg_watch_space(unsigned char *child, void *context) {
    uint64_t runtime = 0;
    uint32_t type = 0;
    if (mdg_live(child, &runtime, &type) && mdg_is_space(type)) {
        mdg_space(context, child, runtime, MDG_FLAG_SLICE | MDG_FLAG_WATCH);
    }
    return 1;
}
