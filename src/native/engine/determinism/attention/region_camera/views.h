/* Region camera, part: effect_views and field_fill 'views': effects and field objects near every view point. */

/* effect_views (with region 'sim'): EffectField::vfunc10 asks only X4's player whether it is near the point
 * it drew and makes the effect in that player's sector, so Boron lightning flashed only around player 1.
 * rc_ev_entry hands the call to rc_ev_distance: the nearest latched view point in the region's cluster wins
 * (ties: the lowest index), by its simulation transform, and its sector goes back into rbx, so the effect is
 * made where that player is. With one view point it is rc_rsim_distance's answer. Status:
 * effect_views=on/calls/moved. */
#ifndef X4MP_RUST_REGION_CAMERA
static int rc_effect_views;
static volatile LONG64 rc_ev_calls, rc_ev_moved;
static float rc_ev_distance(void *object, float *point, void *space, uint32_t flag, uint64_t e, float f,
                            void **sector) {
    float best = rc_rsim_distance(object, point, space, flag, e, f);
    if (!rc_effect_views || !rc_rsim || !sector || !point || !space || flag != 1u || f != 0.0f ||
        !rc_standin(rc_manager_camera()) || !view_latched) {
        return best;
    }
    InterlockedIncrement64(&rc_ev_calls);
    void *const cluster = rc_ancestor(space, 0xf);
    void *chosen = NULL;
    if (!cluster) {
        return best;
    }
    for (unsigned i = 1; i < view_count && i < VIEW_MAX; i++) {
        void *const p = rc_view_point(i);
        if (!p || rc_ancestor(p, 0xf) != cluster) {
            continue;
        }
        void *const s = rc_ancestor(p, 0x58);
        if (!s) {
            continue;
        }
        __declspec(align(16)) float m[16];
        rc_gtr(p, m, rc_thread_time(), space);
        const float dx = m[0] - point[0], dy = m[1] - point[1], dz = m[2] - point[2],
                    d = dx * dx + dy * dy + dz * dz;
        if (d < best) {
            best = d;
            chosen = s;
        }
    }
    if (chosen) {
        *sector = chosen;
        InterlockedIncrement64(&rc_ev_moved);
    }
    return best;
}
/* The entry the stub of call 67 jumps to ([rsp] = 0xee0972): arguments 5 and 6 copied down, rbx's copy as the
 * 7th. */
static void *const rc_ev_keep[1] __attribute__((used)) = {(void *)rc_ev_distance};
__asm__(".text\n.p2align 4\n.def rc_ev_entry; .scl 3; .type 32; .endef\n.seh_proc rc_ev_entry\nrc_ev_entry:\n"
        " subq $0x48,%rsp\n .seh_stackalloc 0x48\n .seh_endprologue\n"
        " movq 0x70(%rsp),%rax\n movq %rax,0x20(%rsp)\n movq 0x78(%rsp),%rax\n movq %rax,0x28(%rsp)\n"
        " movq %rbx,0x38(%rsp)\n leaq 0x38(%rsp),%rax\n movq %rax,0x30(%rsp)\n"
        " call *rc_ev_keep(%rip)\n"
        " movq 0x38(%rsp),%rbx\n addq $0x48,%rsp\n ret\n.seh_endproc\n");
extern char rc_ev_entry[];
static unsigned rc_fill_points; /* the points of the last fill (status) */
/* 'views': the latched view points whose zone takes field objects, with their clusters (one frame's). */
static unsigned rc_fill_view_points(void *viewpoint, void *points[VIEW_MAX], void *clusters[VIEW_MAX]) {
    unsigned n = 0;
    for (unsigned i = 0; i < view_count && i < VIEW_MAX; i++) {
        void *const p = i ? rc_view_point(i) : viewpoint;
        if (!p || !rc_fill_zone_takes(rc_ancestor(p, 0x6d))) {
            continue;
        }
        points[n] = p;
        clusters[n] = rc_ancestor(p, 0xf);
        ++n;
    }
    return n;
}
static int rc_fill_frame_tls(void *viewpoint, uint64_t tick, unsigned char *tls) {
    unsigned char *const zone = rc_view_zone;
    if (!tls || !zone || !rc_view_sector) {
        return 1;
    }
    const int own = rc_fill_zone_takes(zone);
    /* 'views': every latched view point whose zone takes field objects; each entry is walked in its cell's
     * own frame with those of the cell's cluster. */
    void *vps[VIEW_MAX], *vclusters[VIEW_MAX];
    const unsigned nvps = rc_fill_views ? rc_fill_view_points(viewpoint, vps, vclusters) : 0;
    const int insert = rc_fill_views ? nvps != 0 : own;
    unsigned char *const manager = *(unsigned char **)(X4P(RC_FILL_MANAGER));
    if (!manager) {
        return 1;
    }
    unsigned char *const store = manager + 0x60;
    static unsigned char *copy[RC_FILL_ENTRIES];
    size_t count;
    EnterCriticalSection((LPCRITICAL_SECTION)(store + 0x68));
    unsigned char **const begin = *(unsigned char ***)(store + 0x40),
                          **const end = *(unsigned char ***)(store + 0x48);
    count = (size_t)(end - begin);
    if (count <= RC_FILL_ENTRIES && count) {
        memcpy(copy, begin, count * sizeof(*copy));
    }
    LeaveCriticalSection((LPCRITICAL_SECTION)(store + 0x68));
    if (count > RC_FILL_ENTRIES) {
        return 0;
    }
    const rc_fill_calls_t c = rc_fill_calls();
    double now;
    memcpy(&now, tls + 0x300, 8);
    /* The points the fill takes nodes for, in view point 1's zone's axes: view point 1, then with 'views'
     * every other latched view point in its cluster whose own zone takes them, in slot order. */
    float at[VIEW_MAX][3];
    unsigned points = 0;
    if (!rc_fill_views) {
        __declspec(align(16)) float m[16];
        rc_gtr(viewpoint, m, now, zone);
        if (own) {
            at[0][0] = m[0];
            at[0][1] = m[1];
            at[0][2] = m[2];
            points = 1;
        }
    }
    rc_fill_points = rc_fill_views ? nvps : points;
    uint64_t saved;
    memcpy(&saved, tls + 0x318, 8);
    const uint64_t word = lockstep_seed(RC_FILL_DOMAIN, tick, 0, 0, 0, 0);
    memcpy(tls + 0x318, &word, 8);
    for (size_t i = 0; i < count; i++) {
        unsigned char *const entry = copy[i];
        EnterCriticalSection((LPCRITICAL_SECTION)(entry + 0x8f0));
        unsigned char *const cell = *(unsigned char **)(entry + 0x8e0);
        if (cell && !(*(uint32_t *)(cell + 0x1e4) & 0x20000u)) {
            rc_yield_ctx.yield_armed = 0;
            c.refresh(entry);
            rc_yield_ctx.yield_armed = 0;
            InterlockedIncrement64(&rc_fill_cells);
            if (insert && ((char (*)(void *, int32_t, int))rc_fill_slot(cell, 0x1580))(
                                  cell, *(int32_t *)(cell + 0x1ec), 0)) {
                unsigned char *const header = entry + 0x10;
                if (rc_fill_views) { /* the view points of the cell's cluster, in the cell's axes */
                    void *const cluster = rc_ancestor(cell, 0xf);
                    points = 0;
                    for (unsigned k = 0; k < nvps; k++) {
                        if (!cluster || vclusters[k] != cluster) {
                            continue;
                        }
                        __declspec(align(16)) float m[16];
                        rc_gtr(vps[k], m, now, cell);
                        at[points][0] = m[0];
                        at[points][1] = m[1];
                        at[points][2] = m[2];
                        ++points;
                    }
                    if (points) {
                        for (unsigned char *walk = *(unsigned char **)(entry + 0x30); walk != header;
                             walk = rc_fill_next(walk)) {
                            rc_fill_field(&c, cell, walk, cell, (const float (*)[3])at, points, now);
                        }
                    }
                } else {
                    for (unsigned char *walk = *(unsigned char **)(entry + 0x30); walk != header;
                         walk = rc_fill_next(walk)) {
                        rc_fill_field(&c, cell, walk, zone, (const float (*)[3])at, points, now);
                    }
                }
            }
        }
        LeaveCriticalSection((LPCRITICAL_SECTION)(entry + 0x8f0));
    }
    memcpy(tls + 0x318, &saved, 8);
    InterlockedIncrement64(&rc_fill_frames);
    return 1;
}
static int rc_fill_frame(void *viewpoint, uint64_t tick) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return rc_fill_frame_tls(viewpoint, tick, tls ? (unsigned char *)tls[0] : NULL);
}
#endif
/* field_fill 'views' in Field::vfunc10 (the simulation thread): X4 keeps a field object only near the
 * camera's offset and removes every other one, so objects filled for another view point went at the next
 * Region::Move. Two stubs: GetOffset (the camera's offset, kept for the loop) and GetTransformRelativeTo (the
 * object in the camera's zone): an object near another latched view point in its cluster, outside a highway,
 * gets the camera's offset as its position, so X4's own test keeps it. Status field_views=keeps,highway. */
#ifndef X4MP_RUST_REGION_CAMERA
/* 0xedc629 in Field::vfunc10: Camera::GetOffset 0x97a300(camera, &offset, time, zone) */
#define RC_FV_OFFSET_CALL 60u
/* 0xedc734: GetTransformRelativeTo 0x3db8a0(object, &out, time, zone, 0); mov r8, rsi */
#define RC_FV_GTR_CALL 61u
#define RC_FV_FACTOR RCF_FV_FACTOR /* the 1.0201 Field::vfunc10 multiplies the radius' square by */
#define RC_FV_FAR 1.0e18f
static volatile LONG64 rc_fv_keeps, rc_fv_highways, rc_fv_foreign;
typedef void *(*rc_fv_offset_fn)(void *, float *, double, void *);
static rc_fv_offset_fn rc_fv_offset_native; /* tests only: 0x97a300 */
static float rc_fv_factor_test; /* tests only: in place of the image's 1.0201 */
/* The zone of the first latched view point outside a highway (slot order), NULL if none. */
static void *rc_fv_highway_zone(void) {
    for (unsigned i = 1; i < view_count && i < VIEW_MAX; i++) {
        void *const p = rc_view_point(i);
        void *const zone = p ? rc_ancestor(p, 0x6d) : NULL;
        if (zone && !rc_is_class(zone, 0x33)) {
            return zone;
        }
    }
    return NULL;
}
static void *rc_fv_offset(void *camera, float *out, double time, void *zone) {
    InterlockedIncrement64(&rc_stub_calls[RC_FV_OFFSET_CALL]);
    void *const r =
            (rc_fv_offset_native ? rc_fv_offset_native
                                 : (rc_fv_offset_fn)(void *)(X4P(rc_calls[RC_FV_OFFSET_CALL].target)))(
                    camera, out, time, zone);
    if (rc_fill_views && rc_fv_thread == GetCurrentThreadId()) {
        if (rc_fv_highway) {
            out[0] = out[1] = out[2] = RC_FV_FAR;
            InterlockedIncrement64(&rc_fv_highways);
        }
        memcpy(rc_fv_camera, out, sizeof(rc_fv_camera));
    }
    return r;
}
static void *rc_fv_gtr(void *object, float *out, void *field, void *zone, unsigned char flag) {
    InterlockedIncrement64(&rc_stub_calls[RC_FV_GTR_CALL]);
    const double now = rc_thread_time();
    (rc_gtr_native ? rc_gtr_native
                   : (rc_gtr_fn)(void *)(X4P(rc_calls[RC_FV_GTR_CALL].target)))(object, out, now, zone, flag);
    if (!rc_fill_views || !object || !field || !zone || !view_latched) {
        return out;
    }
    if (rc_fv_thread != GetCurrentThreadId()) {
        InterlockedIncrement64(&rc_fv_foreign);
        return out;
    }
    float factor = rc_fv_factor_test;
    if (!(factor > 0) && !read_local(X4P(RC_FV_FACTOR), &factor, 4)) {
        return out;
    }
    const float limit = rc_fill_radius_sq((unsigned char *)field) * factor;
    float dx = out[0] - rc_fv_camera[0], dy = out[1] - rc_fv_camera[1], dz = out[2] - rc_fv_camera[2];
    if (dx * dx + dy * dy + dz * dz <= limit) {
        return out; /* X4 keeps it */
    }
    void *const cluster = rc_ancestor(object, 0xf);
    if (!cluster) {
        return out;
    }
    __declspec(align(16)) float a[16];
    int placed = 0;
    for (unsigned i = 1; i < view_count && i < VIEW_MAX; i++) {
        void *const p = rc_view_point(i);
        void *const pz = p ? rc_ancestor(p, 0x6d) : NULL;
        if (!pz || rc_is_class(pz, 0x33) || rc_ancestor(p, 0xf) != cluster) {
            continue;
        }
        if (!placed) {
            rc_gtr(object, a, now, cluster);
            placed = 1;
        }
        __declspec(align(16)) float b[16];
        rc_gtr(p, b, now, cluster);
        dx = a[0] - b[0];
        dy = a[1] - b[1];
        dz = a[2] - b[2];
        if (dx * dx + dy * dy + dz * dz <= limit) {
            memcpy(out, rc_fv_camera, sizeof(rc_fv_camera));
            InterlockedIncrement64(&rc_fv_keeps);
            return out;
        }
    }
    return out;
}
#endif
