/* Region camera, part: field_fill: region content becomes field objects near view point 1. */

/* field_fill's defines and call table: region_camera/types.h (both builds). */
#ifndef X4MP_RUST_REGION_CAMERA
static const rc_fill_calls_t *rc_fill_test; /* tests only: replaces the native functions */
static rc_shape_rand_fn rc_yield_float_native; /* tests only: replaces Random::FloatState 0x14ddc90 */
static rc_area_activate_fn rc_area_activate_native; /* tests only: replaces 0xedd610 */
static rc_area_transform_fn rc_area_transform_native; /* tests only: replaces 0x3dde10 */
static _Thread_local rc_yield_ctx_t rc_yield_ctx;
/* Both builds take the test table by value when present. */
static int rc_fill_view; /* 'view': the fill runs; 'block': only the render pass's insert is closed */
static volatile LONG64 rc_fill_frames, rc_fill_cells, rc_fill_nodes, rc_fill_spawned;
static rc_fill_calls_t rc_fill_calls(void) {
    if (rc_fill_test) {
        return *rc_fill_test;
    }
    rc_fill_calls_t c;
    c.position = (void (*)(void *, float *, void *, void *, unsigned char))(void *)(X4P(0xee5b30u));
    c.emplace = (void *(*)(void *, void *, void *, void **, void *))(void *)(X4P(0xf33dd0u));
    c.node = (void *(*)(void *))(void *)(X4P(0x6976e0u));
    c.construct = (void (*)(void *, void **, void *))(void *)(X4P(0xf35460u));
    c.release = (void (*)(void *, size_t))(void *)(X4P(0x174f310u));
    c.refresh = (void (*)(void *))(void *)(X4P(0xee6a80u));
    c.area = (void *(*)(void *, float *, void *, char, char, char, char, unsigned, float *))(
            void *)(X4P(0x78a690u));
    return c;
}
/* A node's resource area on a word from its position: the same whatever walks the dirty fields and on
 * whichever thread. When an area is found, arm the thread-local yield seed for the vfunc18 roll that
 * immediately follows in x4_region_entry_refresh (0xee6da1). */
static void *rc_fill_area_tls(unsigned char *tls, void *sector, float *pos, void *wares, char a, char b,
                              char c, char d, unsigned e, float *factor) {
    const rc_fill_calls_t calls = rc_fill_calls();
    if (!tls) {
        rc_yield_ctx.yield_armed = 0;
        return calls.area(sector, pos, wares, a, b, c, d, e, factor);
    }
    uint32_t bits[3];
    memcpy(bits, pos, sizeof(bits));
    const uint64_t hi = ((uint64_t)bits[0] << 32) | bits[1];
    const uint64_t word = lockstep_seed(RC_FILL_AREA_DOMAIN, hi, bits[2], 0, 0, 0);
    uint64_t saved;
    memcpy(&saved, tls + 0x318, 8);
    memcpy(tls + 0x318, &word, 8);
    void *const area = calls.area(sector, pos, wares, a, b, c, d, e, factor);
    memcpy(tls + 0x318, &saved, 8);
    if (area) {
        rc_yield_ctx.yield_seed = lockstep_seed(RC_FILL_YIELD_DOMAIN, hi, bits[2], 0, 0, 0);
        rc_yield_ctx.yield_armed = 1;
    } else {
        rc_yield_ctx.yield_armed = 0;
    }
    return area;
}
static void *rc_fill_area(void *sector, float *pos, void *wares, char a, char b, char c, char d, unsigned e,
                          float *factor) {
    InterlockedIncrement64(&rc_stub_calls[RC_FILL_AREA_CALL]);
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return rc_fill_area_tls(tls ? (unsigned char *)tls[0] : NULL, sector, pos, wares, a, b, c, d, e, factor);
}
/* Stub 71 (0xedfa93 in ResourceObjectField::vfunc18 0xedfa60): consume the armed position/item yield seed on
 * a local RNG word so heap-pointer field/list order never leaks through TLS+0x318. */
static float rc_fill_yield_float(void *state, float range) {
    InterlockedIncrement64(&rc_stub_calls[RC_FILL_YIELD_CALL]);
    const rc_shape_rand_fn native =
            rc_yield_float_native ? rc_yield_float_native
                                  : (rc_shape_rand_fn)(void *)(X4P(rc_calls[RC_FILL_YIELD_CALL].target));
    if (rc_yield_ctx.yield_armed) {
        rc_yield_ctx.yield_armed = 0;
        uint64_t word = rc_yield_ctx.yield_seed;
        return native(&word, range);
    }
    return native(state, range);
}
/* Stub 72 (0xeef06b in 0xeeee60): wrap ResourceObjectField resource-area activation (0xedd610) with per-item
 * context and preserve TLS+0x318 so entry+0x10 Field* heap order cannot leak between fields or past the event. */
static void rc_area_activate_tls(unsigned char *tls, void *field, void *area, void *list_ptr, void *cell,
                                 void *aabb) {
    const rc_area_activate_fn native =
            rc_area_activate_native ? rc_area_activate_native
                                    : (rc_area_activate_fn)(void *)(X4P(rc_calls[RC_AREA_ACTIVATE_CALL].target));
    const rc_yield_ctx_t prev = rc_yield_ctx;
    rc_yield_ctx_t next;
    memset(&next, 0, sizeof(next));
    if (area && aabb) {
        next.area_active = 1;
        next.area_tick = stats.issued;
        memcpy(&next.area_sector, (const unsigned char *)area + 0x38, sizeof(next.area_sector));
        memcpy(next.area_pos, (const unsigned char *)area + 0x40, sizeof(next.area_pos));
        memcpy(next.cell_pos, (const unsigned char *)aabb + 0x10, sizeof(next.cell_pos));
    }
    rc_yield_ctx = next;
    uint64_t saved = 0;
    if (tls) {
        memcpy(&saved, tls + 0x318, 8);
    }
    native(field, area, list_ptr, cell, aabb);
    if (tls) {
        memcpy(tls + 0x318, &saved, 8);
    }
    rc_yield_ctx = prev;
}
static void rc_area_activate(void *field, void *area, void *list_ptr, void *cell, void *aabb) {
    InterlockedIncrement64(&rc_stub_calls[RC_AREA_ACTIVATE_CALL]);
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    rc_area_activate_tls(tls ? (unsigned char *)tls[0] : NULL, field, area, list_ptr, cell, aabb);
}
/* Keyed probability + armed yield seed for one item in 0xedd610, independent of field/list heap order. */
static float rc_area_item_prob(void *state, float range, const uint32_t item_pos[3], uint64_t prob_domain,
                               uint64_t yield_domain) {
    const rc_shape_rand_fn native =
            rc_yield_float_native ? rc_yield_float_native
                                  : (rc_shape_rand_fn)(void *)(X4P(rc_calls[RC_FILL_YIELD_CALL].target));
    const uint64_t a = ((uint64_t)item_pos[0] << 32) | item_pos[1];
    const uint64_t b = ((uint64_t)item_pos[2] << 32) | rc_yield_ctx.cell_pos[0];
    const uint64_t c = ((uint64_t)rc_yield_ctx.cell_pos[1] << 32) | rc_yield_ctx.cell_pos[2];
    const uint64_t d = ((uint64_t)rc_yield_ctx.area_pos[0] << 32) | rc_yield_ctx.area_pos[1];
    const uint64_t e = ((uint64_t)rc_yield_ctx.area_pos[2] << 32) ^ rc_yield_ctx.area_tick;
    uint64_t prob_word = lockstep_seed(prob_domain, a, b, c, d, e);
    rc_yield_ctx.yield_seed = lockstep_seed(yield_domain, a, b, c, d, e);
    rc_yield_ctx.yield_armed = 1;
    (void)state;
    return native(&prob_word, range);
}
/* Stub 73 (0xedd6a0 in 0xedd610 Loop 1): unspawned record probability roll; arms vfunc18 yield seed. */
static float rc_area_rec_prob(void *state, float range, void *node, void *area) {
    InterlockedIncrement64(&rc_stub_calls[RC_AREA_REC_PROB_CALL]);
    if (!rc_yield_ctx.area_active || !node || !area) {
        rc_yield_ctx.yield_armed = 0;
        const rc_shape_rand_fn native =
                rc_yield_float_native ? rc_yield_float_native
                                      : (rc_shape_rand_fn)(void *)(X4P(rc_calls[RC_AREA_REC_PROB_CALL].target));
        return native(state, range);
    }
    uint32_t rec_pos[3];
    memcpy(rec_pos, (const unsigned char *)node + 0x10, sizeof(rec_pos));
    return rc_area_item_prob(state, range, rec_pos, RC_AREA_REC_PROB_DOMAIN, RC_AREA_REC_YIELD_DOMAIN);
}
/* Stub 74 (0xedd8a8 in 0xedd610 Loop 2): spawned live object probability roll; arms vfunc18 yield seed. */
static float rc_area_obj_prob(void *state, float range, void *node, void *area) {
    InterlockedIncrement64(&rc_stub_calls[RC_AREA_OBJ_PROB_CALL]);
    if (!rc_yield_ctx.area_active || !node || !area) {
        rc_yield_ctx.yield_armed = 0;
        const rc_shape_rand_fn native =
                rc_yield_float_native ? rc_yield_float_native
                                      : (rc_shape_rand_fn)(void *)(X4P(rc_calls[RC_AREA_OBJ_PROB_CALL].target));
        return native(state, range);
    }
    void *obj = NULL;
    memcpy(&obj, (const unsigned char *)node + 0x10, sizeof(obj));
    if (!obj) {
        rc_yield_ctx.yield_armed = 0;
        const rc_shape_rand_fn native =
                rc_yield_float_native ? rc_yield_float_native
                                      : (rc_shape_rand_fn)(void *)(X4P(rc_calls[RC_AREA_OBJ_PROB_CALL].target));
        return native(state, range);
    }
    const rc_area_transform_fn transform =
            rc_area_transform_native ? rc_area_transform_native
                                     : (rc_area_transform_fn)(void *)(X4P(RCF_QUIET_TRANSFORM));
    __declspec(align(16)) float m[16];
    memcpy(m, rc_identity, sizeof(m));
    transform(obj, m, rc_yield_ctx.area_sector, 0);
    uint32_t obj_pos[3];
    memcpy(obj_pos, m, sizeof(obj_pos));
    return rc_area_item_prob(state, range, obj_pos, RC_AREA_OBJ_PROB_DOMAIN, RC_AREA_OBJ_YIELD_DOMAIN);
}
/* The render pass's refresh: with the fill running it has done this frame's already. */
static void rc_fill_render_refresh(void *entry) {
    InterlockedIncrement64(&rc_stub_calls[RC_FILL_REFRESH_CALL]);
    if (!rc_fill_view) {
        rc_yield_ctx.yield_armed = 0;
        rc_fill_calls().refresh(entry);
        rc_yield_ctx.yield_armed = 0;
    }
}
static void *rc_fill_slot(void *object, unsigned offset) {
    return (*(void ***)object)[offset / 8u];
}
/* The field's radius, squared, as Field::vfunc10 and the render pass take it. */
static float rc_fill_radius_sq(unsigned char *field) {
    const float value = ((float (*)(void *))rc_fill_slot(field, 0x20))(field);
    float *const *table = *(float *const *const *)(X4P(RC_FILL_RADII));
    const float *p = table[0];
    while (p != table[1] && !(*p <= value)) {
        p += 5;
    }
    if (p == table[1]) {
        p = table[1] - 5;
    }
    return p[3] * p[3];
}
/* Into the field's pending tree (root +0x58, leftmost +0x70, count +0x78), as the render pass does. */
static void rc_fill_insert(const rc_fill_calls_t *c, unsigned char *field, void *cell, void *record) {
    unsigned char *tree = field + 0x50;
    void *key = cell;
    EnterCriticalSection((LPCRITICAL_SECTION)(field + 0x20));
    if (*(void **)(field + 0x58)) {
        unsigned char out[16];
        c->emplace(tree, out, NULL, &key, record);
    } else {
        unsigned char *node = c->node(tree);
        *(void **)(field + 0x58) = node;
        *(void **)(field + 0x70) = node;
        *(void **)node = tree;
        c->construct(node + 0x20, &key, record);
        *(uint64_t *)(field + 0x78) = 1;
        *(uint32_t *)(node + 0x18) = 1;
    }
    LeaveCriticalSection((LPCRITICAL_SECTION)(field + 0x20));
}
/* A cell's record (+0x10 of its node: position, +0x40 its drift, +0x60 the time it was placed) that lies
 * clearly out of every point's reach, by position + drift * age. 0.2% of the squared radius is kept as a
 * margin: anything nearer is X4's to place. Every 256th answer is compared with X4's; a difference ends the
 * shortcut (field_fill's far:) and X4 places them all. */
static volatile LONG rc_fill_far_off;
static volatile LONG64 rc_fill_fars, rc_fill_far_checked, rc_fill_far_bad;
static int rc_fill_far(const unsigned char *record, double now, const float (*at)[3], unsigned n,
                       float radius) {
    float pos[3], drift[3];
    double placed;
    memcpy(pos, record, 12);
    memcpy(drift, record + 0x40, 12);
    memcpy(&placed, record + 0x60, 8);
    const float age = (float)(now - placed), limit = radius * 1.002f + 1.0f;
    for (unsigned k = 0; k < 3; k++) {
        pos[k] += age * drift[k];
    }
    for (unsigned k = 0; k < n; k++) {
        const float dx = pos[0] - at[k][0], dy = pos[1] - at[k][1], dz = pos[2] - at[k][2];
        if (!(dx * dx + dy * dy + dz * dz > limit)) {
            return 0;
        }
    }
    return n != 0;
}
/* One tree node of an entry (key +0x20 the field, list +0x28, count +0x30): its nodes within the field's
 * radius of any of the n points (view point 1's, then with 'views' those of the other view points, all in
 * view point 1's zone's axes). */
static void rc_fill_field(const rc_fill_calls_t *c, unsigned char *cell, unsigned char *hit, void *zone,
                          const float (*at)[3], unsigned n, double now) {
    unsigned char *const field = *(unsigned char **)(hit + 0x20);
    /* An empty list has nothing to take: its count lies beside the key, its head a cache miss away. */
    if (!*(uint64_t *)(hit + 0x30)) {
        return;
    }
    if (!field || !((char (*)(void *))rc_fill_slot(field, 0xd8))(field)) {
        return;
    }
    void *const *variants = ((void *const *(*)(void *))rc_fill_slot(field, 0xe8))(field);
    if (variants[0] == variants[1]) {
        return;
    }
    EnterCriticalSection((LPCRITICAL_SECTION)(field + 0x20));
    const int busy = *(uint64_t *)(field + 0x78) != 0;
    LeaveCriticalSection((LPCRITICAL_SECTION)(field + 0x20));
    if (busy) {
        return;
    }
    const float radius = rc_fill_radius_sq(field);
    unsigned char *const list = *(unsigned char **)(hit + 0x28);
    for (unsigned char *node = *(unsigned char **)list, *next; node != list; node = next) {
        next = *(unsigned char **)node;
        if (node[0x90]) {
            continue;
        }
        InterlockedIncrement64(&rc_fill_nodes);
        /* only in the cell's own axes ('views'): another zone's are X4's to compose */
        int far_away =
                zone == (void *)cell && !rc_fill_far_off && rc_fill_far(node + 0x10, now, at, n, radius);
        if (far_away && (InterlockedIncrement64(&rc_fill_fars) & 255)) {
            continue;
        }
        __declspec(align(16)) float m[16];
        c->position(node + 0x10, m, zone, cell, 0);
        unsigned inside = 0;
        for (unsigned k = 0; k < n && !inside; k++) {
            const float dx = m[0] - at[k][0], dy = m[1] - at[k][1], dz = m[2] - at[k][2];
            inside = dx * dx + dy * dy + dz * dz <= radius;
        }
        if (far_away) {
            InterlockedIncrement64(&rc_fill_far_checked);
            if (inside) {
                InterlockedIncrement64(&rc_fill_far_bad);
                InterlockedExchange(&rc_fill_far_off, 1);
            }
        }
        if (!inside) {
            continue;
        }
        rc_fill_insert(c, field, cell, node + 0x10);
        unsigned char *const prev = *(unsigned char **)(node + 8);
        *(unsigned char **)prev = next;
        *(unsigned char **)(next + 8) = prev;
        --*(uint64_t *)(hit + 0x30);
        c->release(node, 0xa0);
        InterlockedIncrement64(&rc_fill_spawned);
    }
}
/* The next tree node in order (parent +0, left +8, right +0x10); the header is the root's parent, its left
 * the root. */
static unsigned char *rc_fill_next(unsigned char *n) {
    unsigned char *right = *(unsigned char **)(n + 0x10);
    if (right) {
        for (unsigned char *left; (left = *(unsigned char **)(right + 8)) != NULL;) {
            right = left;
        }
        return right;
    }
    unsigned char *parent = *(unsigned char **)n;
    while (*(unsigned char **)(parent + 8) != n) {
        n = parent;
        parent = *(unsigned char **)n;
    }
    return parent;
}
/* 0 only when the store has more entries than the copy holds: never a partial pass. */
/* A view point's zone takes field objects as view point 1's does in X4's render pass: not a highway,
 * attention >= 8. */
static int rc_fill_zone_takes(unsigned char *zone) {
    int32_t attention = 0;
    return zone && !rc_is_class(zone, 0x33) && read_local(zone + 0x1ec, &attention, 4) && attention >= 8;
}
/* View point i of the latch (1..view_count-1), checked against its ID; NULL when gone. */
static void *rc_view_point(unsigned i) {
    void *p = i < view_count && i < VIEW_MAX ? x4_component_pointer(view_points[i]) : NULL;
    uint64_t id = 0;
    return p && read_local((unsigned char *)p + 8, &id, 8) && id == view_ids[i] ? p : NULL;
}
#endif
