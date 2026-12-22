/* Region camera, part: a stand-in camera's layout, the policy's stand-in per object, the policy rows (diagnostic). */
#ifndef X4MP_RUST_REGION_CAMERA /* this part's C; Rust: src/native/rust/engine (policy) */

/* A stand-in camera at the viewpoint's origin. Only pointers change between
 * writes, each by one aligned store. */
static void rc_write_camera(unsigned char *camera, void *viewpoint) {
    static const float rows[12] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    for (unsigned b = 0; b < 2; b++) {
        unsigned char *bank = camera + b * RC_BANK, *entry = bank + 0x40;
        uint64_t capacity = 8, count = 1;
        memcpy(entry + 0x20, rows, sizeof(rows));
        memset(entry + 0x10, 0, 16);
        memcpy(bank + 0x2c0, &capacity, 8);
        memcpy(bank + 0x2d0, &count, 8);
        InterlockedExchangePointer((void *volatile *)(bank + 0x30), viewpoint);
        InterlockedExchangePointer((void *volatile *)entry, viewpoint);
    }
    memset(camera + 0x590, 0, 16);
    memcpy(camera + 0x5a0, rows, sizeof(rows)); /* local PosRot: translation, three rows */
    int32_t mode = 1;
    memcpy(camera + 0x868, &mode, 4);
    InterlockedExchangePointer((void *volatile *)(camera + 0x770), viewpoint);
    InterlockedExchangePointer((void *volatile *)(camera + 0x778), viewpoint);
}
static double rc_thread_time(void); /* poses.h */
/* The policy's choice for an object: non-zero when served by a stand-in other than view point 1's (a mass
 * traffic object through its zone/owner). Hot path: the object is live in the native caller, which walks the
 * same fields itself, so they are read directly here instead of through read_local's system call. */
static int rc_object_two(void *object, unsigned kind) {
    return rc_object_k(object, kind) != 0;
}
/* The stand-in for the object's sector: 0..7. When only one active stand-in is in the object's sector, it
 * answers directly with zero transform calls; when two or more active stand-ins share that sector (e.g.
 * players separated inside the same sector), picks the nearest stand-in using deterministic simulation /
 * latched transforms at the thread's game time, breaking ties by lowest stand-in index k. */
static int rc_object_k(void *object, unsigned kind) {
    if (!object || !rc_policy) {
        return 0;
    }
    void *const cam0 = rc_standin(rc_manager_camera());
    void *const cam1 = rc_standin(rc_manager2_camera());
    if (!cam0 || !cam1) {
        return 0;
    }
    const LONG more = rc_more;
    if (!rc_vp2_sector && more <= 0) {
        return 0;
    }
    unsigned char *start = object;
    if (kind == RC_OBJ_R12_TRAFFIC) {
        unsigned char *zone = *(unsigned char *volatile *)(start + 0x108);
        start = zone ? zone : *(unsigned char *volatile *)(start + 0x100);
    }
    if (!start) {
        return 0;
    }
    unsigned char *p = start;
    void *sector = NULL;
    for (unsigned depth = 0; p && depth < 17; depth++) {
        void **vtable = *(void **volatile *)p;
        rc_is_class_fn is_class = vtable ? (rc_is_class_fn)vtable[0x11e8 / 8] : NULL;
        if (!is_class) {
            return 0;
        }
        if (is_class(p, 0x58)) {
            sector = p;
            break;
        }
        p = *(unsigned char *volatile *)(p + 0x70);
    }
    if (!sector) {
        return 0;
    }
    unsigned count = 2u + (more > 0 ? (unsigned)more : 0u);
    if (count > VIEW_MAX) {
        count = VIEW_MAX;
    }
    unsigned matches[VIEW_MAX];
    void *anchors[VIEW_MAX];
    unsigned n = 0;
    for (unsigned k = 0; k < count; k++) {
        void *const k_sec = k == 0 ? rc_view_sector58 : k == 1 ? rc_vp2_sector : rc_k_sector[k];
        if (k_sec != sector) {
            continue;
        }
        void *const cam = k == 0 ? cam0 : k == 1 ? cam1 : rc_standin(rc_k_manager_camera(k));
        if (!cam) {
            continue;
        }
        void *vp = NULL;
        memcpy(&vp, (unsigned char *)cam + 0x770, 8);
        matches[n] = k;
        anchors[n] = vp;
        ++n;
    }
    if (n == 0) {
        return 0;
    }
    if (n == 1) {
        return (int)matches[0];
    }
    int distinct = 0;
    for (unsigned i = 1; i < n; i++) {
        if (anchors[i] && anchors[i] != anchors[0]) {
            distinct = 1;
            break;
        }
    }
    if (!distinct) {
        return (int)matches[0];
    }
    const double now = rc_thread_time();
    float obj_pos[3] = {0.0f, 0.0f, 0.0f};
    if (start != sector) {
        __declspec(align(16)) float obj_m[16];
        rc_gtr(start, obj_m, now, sector);
        obj_pos[0] = obj_m[0];
        obj_pos[1] = obj_m[1];
        obj_pos[2] = obj_m[2];
    }
    if (!isfinite(obj_pos[0]) || !isfinite(obj_pos[1]) || !isfinite(obj_pos[2])) {
        return (int)matches[0];
    }
    int best_k = (int)matches[0];
    float best_d2 = 0.0f;
    int have_best = 0;
    for (unsigned i = 0; i < n; i++) {
        if (!anchors[i]) {
            continue;
        }
        __declspec(align(16)) float vp_m[16];
        rc_gtr(anchors[i], vp_m, now, sector);
        const float dx = vp_m[0] - obj_pos[0];
        const float dy = vp_m[1] - obj_pos[1];
        const float dz = vp_m[2] - obj_pos[2];
        const float d2 = dx * dx + dy * dy + dz * dz;
        if (!isfinite(d2)) {
            continue;
        }
        if (!have_best || d2 < best_d2) {
            best_d2 = d2;
            best_k = (int)matches[i];
            have_best = 1;
        }
    }
    return best_k;
}
static void *rc_k_cluster_of(unsigned k) {
    return k == 1 ? rc_vp2_cluster : k < VIEW_MAX ? rc_k_cluster[k] : NULL;
}
/* A policy row (diagnostic) for an object the policy decided on. */
static void rc_pick_note_full(uint32_t site, void *object, unsigned kind, int two, const float *pos,
                              const uint32_t *ab) {
    if (!rc_pick_rows_ticks || stats.issued < rc_pick_rows_from ||
        stats.issued > rc_pick_rows_from + rc_pick_rows_ticks) {
        return;
    }
    rc_pick_row_t r;
    memset(&r, 0, sizeof(r));
    r.tick = stats.issued;
    r.site = site;
    r.two = (unsigned char)two;
    if (pos) {
        r.has_pos = 1;
        memcpy(r.pos, pos, 12);
    }
    if (ab) {
        r.has_ab = 1;
        r.a = ab[0];
        r.b = ab[1];
        r.pend = ab[2];
    }
    unsigned char *p = object;
    if (p && kind == RC_OBJ_R12_TRAFFIC) {
        unsigned char *zone = *(unsigned char *volatile *)(p + 0x108);
        p = zone ? zone : *(unsigned char *volatile *)(p + 0x100);
    }
    if (p) {
        unsigned klass;
        r.runtime = *(volatile uint64_t *)(p + 8);
        r.key = r.runtime ? world_identity_key(r.runtime, &klass) : 0;
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    r.mover = tls && tls[0] && *(volatile uint32_t *)((unsigned char *)tls[0] + 0x314) != 0 ? 1
              : GetCurrentThreadId() == ui_thread                                           ? 2
                                                                                            : 3;
    LONG64 index = InterlockedIncrement64(&rc_pick_rows) - 1;
    rc_pick_ring[(uint64_t)index % RC_PICK_ROWS] = r;
}
static void rc_pick_note_pos(uint32_t site, void *object, unsigned kind, int two, const float *pos) {
    rc_pick_note_full(site, object, kind, two, pos, NULL);
}
static void rc_pick_note(uint32_t site, void *object, unsigned kind, int two) {
    rc_pick_note_full(site, object, kind, two, NULL, NULL);
}
/* A row with two counters (activation: +0x1d0 before/after, +0x228; collection: the count). */
static void rc_pick_note_ab(uint32_t site, void *object, unsigned kind, int two, uint32_t a, uint32_t b,
                            uint32_t pend) {
    const uint32_t ab[3] = {a, b, pend};
    rc_pick_note_full(site, object, kind, two, NULL, ab);
}
#endif
