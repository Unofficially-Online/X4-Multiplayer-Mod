/* Region camera, part: the stand-ins' answers behind the call stubs (camera zone and sector, controllables, the
 * effects' camera, active camera, scenes, context events) and the effect deferral rows. */
#ifndef X4MP_RUST_REGION_CAMERA
/* Forward declarations for the C parts. Rust declares these in its generated shell. */
static void *rc_fv_highway_zone(void);
static void *rc_ancestor(void *object, int klass);
static void rc_gtr(void *self, float out[16], double time, void *ancestor);
static void rc_hw_others(void *first); /* highway.h, C in this build too */

/* Replacements reached through the stubs: the stand-in's answer while it is set. */
static int rc_is_class(void *object, int klass);
/* field_fill 'views': every view point */
static int rc_fill_views;
/* Field::vfunc10 in progress: view point 1 rides a highway, the camera zone is another's */
static unsigned rc_fv_highway;
static DWORD rc_fv_thread; /* the thread of the Field::vfunc10 in progress */
static __declspec(align(16)) float rc_fv_camera[4]; /* its camera offset (0x97a300 at 0xedc629) */
static void **rc_camera_zone(void *unused, void **out) {
    InterlockedIncrement64(&rc_stub_calls[0]);
    if (rc_standin(rc_manager_camera())) {
        void *zone = rc_view_zone, *other = NULL;
        rc_fv_thread = GetCurrentThreadId();
        memset(rc_fv_camera, 0, sizeof(rc_fv_camera));
        rc_fv_highway = 0;
        /* 'views': view point 1 in a highway (X4 keeps no field object then): another view point's zone, so
         * Field::vfunc10 still tests its objects and spawns what the fill gave it. */
        if (rc_fill_views && zone && rc_is_class(zone, 0x33) && (other = rc_fv_highway_zone()) != NULL) {
            zone = other;
            rc_fv_highway = 1;
        }
        *out = zone;
        return out;
    }
    return ((void **(*)(void *, void **))(void *)(X4P(rc_calls[0].target)))(unused, out);
}
static int rc_object_two(void *object, unsigned kind);
static int rc_object_k(void *object, unsigned kind);
static void rc_pick_note(uint32_t site, void *object, unsigned kind, int two);
/* 0x9fcad0 (the camera's class-0xf Cluster) at 0x83f2ff; the stub puts 0x83ef20's component (r12) in r8. */
static void **rc_camera_sector(void *unused, void **out, void *object) {
    InterlockedIncrement64(&rc_stub_calls[1]);
    const int k = rc_object_k(object, RC_OBJ_R12);
    if (rc_policy && rc_pick_rows_ticks && object) {
        rc_pick_note(0x101u, object, RC_OBJ_R12, k);
    }
    if (k) {
        *out = rc_k_cluster_of((unsigned)k);
        return out;
    }
    if (rc_standin(rc_manager_camera())) {
        *out = rc_view_sector;
        return out;
    }
    return ((void **(*)(void *, void **))(void *)(X4P(rc_calls[1].target)))(unused, out);
}
/* 0x9f9da0(unused, out) for the view point: its class-0x75 ancestor (itself included), then upwards every
 * class-0x6f parent that is also class 0x75 replaces it, until one is not (the native walk from the camera
 * anchor). */
static int rc_is_class(void *object, int klass) {
    void **vtable = NULL;
    rc_is_class_fn is_class = NULL;
    return object && read_local(object, &vtable, 8) && vtable &&
           read_local((unsigned char *)vtable + 0x11e8, &is_class, 8) && is_class && is_class(object, klass);
}
/* Viewpoint 2 is latched in a sector other than viewpoint 1's. */
static int rc_two_sectors(void) {
    return rc_policy && rc_standin(rc_manager2_camera()) && rc_vp2_sector &&
           rc_vp2_sector != rc_view_sector58;
}
/* The controllable of a stand-in camera, as 0x9f9da0 finds it from its anchor. */
static unsigned char *rc_controllable_of(void *camera) {
    void *viewpoint = NULL;
    read_local((unsigned char *)camera + 0x770, &viewpoint, 8);
    unsigned char *p = viewpoint ? rc_ancestor(viewpoint, 0x75) : NULL, *found = p;
    while (p) {
        unsigned char *parent = NULL;
        if (!read_local(p + 0x70, &parent, 8)) {
            break;
        }
        for (p = NULL; parent;) {
            if (rc_is_class(parent, 0x6f)) {
                if (rc_is_class(parent, 0x75)) {
                    found = parent;
                    p = parent;
                }
                break;
            }
            if (!read_local(parent + 0x70, &parent, 8)) {
                break;
            }
        }
    }
    return found;
}
static void **rc_controllable(unsigned call, void *unused, void **out) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    void *camera = rc_standin(rc_manager_camera());
    /* every further stand-in's highway, before X4's block sets view point 1's */
    if (camera && call == 4u && rc_two_sectors()) {
        rc_hw_others(camera);
    }
    if (!camera) {
        return ((void **(*)(void *, void **))(void *)(X4P(rc_calls[call].target)))(unused, out);
    }
    *out = rc_controllable_of(camera);
    return out;
}
static void **rc_controllable_a(void *unused, void **out) {
    return rc_controllable(4, unused, out);
}
static void **rc_controllable_b(void *unused, void **out) {
    return rc_controllable(5, unused, out);
}
static volatile LONG64 rc_effect_policy_own, rc_effect_policy_standin, rc_effect_policy_near,
        rc_effect_policy_first, rc_effect_policy_gone;
static void *(*rc_effect_native)(void *, void *, double, void *); /* tests: in place of 0x9fcb90 */
static void (*rc_get_offset_native)(void *, void *, double, void *); /* tests: in place of 0x97a300 */
static int rc_effect_own_ship(unsigned char *owner) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const unsigned char *ship = pslots[k].seated ? pslots[k].ship : NULL;
        if (!ship) {
            continue;
        }
        unsigned char *p = owner;
        for (unsigned depth = 0; p && depth < 12; depth++) {
            if (p == ship) {
                return 1;
            }
            p = *(unsigned char *volatile *)(p + 0x70);
        }
    }
    return 0;
}
/* the latched view points' sectors (rc_frame_body), NULL unknown */
static void *volatile rc_vp_sector[VIEW_MAX];
/* The owner's class-0x58 ancestor (itself included), walked as rc_object_k walks its object: the hot path,
 * the object live in the native caller. */
static void *rc_effect_sector(unsigned char *p) {
    for (unsigned depth = 0; p && depth < 17; depth++) {
        void **vtable = *(void **volatile *)p;
        rc_is_class_fn is_class = vtable ? (rc_is_class_fn)vtable[0x11e8 / 8] : NULL;
        if (!is_class) {
            return NULL;
        }
        if (is_class(p, 0x58)) {
            return p;
        }
        p = *(unsigned char *volatile *)(p + 0x70);
    }
    return NULL;
}
/* The latched view point of the owner's sector nearest to the effect: its translation in the owner's frame
 * into out (16 bytes, as GetOffset answers a stand-in camera anchored there); 0 when there is none: the
 * caller answers as before. Ties go to the lower view point index, so every client picks the same one. */
static int rc_effect_nearest(void *out, const unsigned char *frame, unsigned char *owner) {
    if (!frame || !view_latched || !view_count) {
        return 0;
    }
    void *const sector = rc_effect_sector(owner);
    if (!sector) {
        return 0;
    }
    double time = 0;
    float effect[4];
    memcpy(&time, frame + RC_EFFECT_TIME, 8);
    memcpy(effect, frame - 0x80, 16);
    if (!isfinite(time) || !isfinite(effect[0]) || !isfinite(effect[1]) || !isfinite(effect[2])) {
        return 0;
    }
    __attribute__((aligned(16))) float best[16];
    float best_d2 = 0.0f;
    int found = -1;
    for (unsigned i = 0; i < view_count && i < VIEW_MAX; i++) {
        void *p = x4_component_pointer(view_points[i]);
        uint64_t pid = 0;
        if (!p || rc_vp_sector[i] != sector || !read_local((unsigned char *)p + 8, &pid, 8) ||
            pid != view_ids[i]) {
            continue;
        }
        __attribute__((aligned(16))) float m[16];
        rc_gtr(p, m, time, owner);
        const float dx = m[0] - effect[0], dy = m[1] - effect[1], dz = m[2] - effect[2],
                    d2 = dx * dx + dy * dy + dz * dz;
        if (!isfinite(d2)) {
            continue;
        }
        if (found < 0 || d2 < best_d2) {
            best_d2 = d2;
            memcpy(best, m, sizeof(best));
            found = (int)i;
        }
    }
    if (found < 0) {
        return 0;
    }
    memcpy(out, best, 16);
    InterlockedIncrement64(found ? &rc_effect_policy_near : &rc_effect_policy_first);
    if (rc_pick_rows_ticks) {
        rc_pick_note(0x10au, owner, RC_OBJ_R12, found);
    }
    return 1;
}
/* The player's object that the stand-in `camera` hangs on has gone since the players were latched for this
 * step: X4 must not be asked for its place. */
static int rc_effect_anchor_gone(const unsigned char *camera) {
    unsigned char *anchor = NULL;
    read_local(camera + 0x770, &anchor, 8);
    for (unsigned i = 0; anchor && i < view_count && i < VIEW_MAX; i++) {
        uint64_t pid = 0;
        if (x4_component_pointer(view_points[i]) == (void *)anchor &&
            (!read_local(anchor + 8, &pid, 8) || pid != view_ids[i])) {
            return 1;
        }
    }
    return 0;
}
static void *rc_effect_camera(void *unused, void *out, unsigned char *frame, unsigned char *owner) {
    InterlockedIncrement64(&rc_stub_calls[RC_EFFECT_CAMERA_CALL]);
    double time = 0; /* X4 asks for the effect's time, and seen from its owner */
    if (frame) {
        memcpy(&time, frame + RC_EFFECT_TIME, 8);
    }
    if (rc_policy && owner && out) {
        if (frame && rc_effect_own_ship(owner)) {
            memcpy(out, frame - 0x80, 16);
            InterlockedIncrement64(&rc_effect_policy_own);
            return out;
        }
        if (rc_effect_nearest(out, frame, owner)) {
            return out;
        }
        const int k = rc_object_k(owner, RC_OBJ_R12);
        void *camera = k == 1  ? rc_standin(rc_manager2_camera())
                       : k > 1 ? rc_standin(rc_k_manager_camera((unsigned)k))
                               : NULL;
        const void *asked = camera ? camera : rc_standin(rc_manager_camera()); /* X4 itself reads stand-in 0 */
        if (asked && rc_effect_anchor_gone(asked)) { /* as if everybody were too far, on every PC */
            static const float unseen[4] = {1e18f, 1e18f, 1e18f, 0};
            memcpy(out, unseen, 16);
            InterlockedIncrement64(&rc_effect_policy_gone);
            return out;
        }
        if (camera) {
            __attribute__((aligned(16))) unsigned char posrot[0x40];
            memset(posrot, 0, 0x10);
            memcpy(posrot + 0x10, X4P(RC_EFFECT_POSROT), 0x30);
            (rc_get_offset_native
                     ? rc_get_offset_native
                     : (void (*)(void *, void *, double, void *))(void *)(X4P(RC_GET_OFFSET)))(camera, posrot, time, owner);
            memcpy(out, posrot, 16);
            InterlockedIncrement64(&rc_effect_policy_standin);
            if (rc_pick_rows_ticks) {
                rc_pick_note(0x109u, owner, RC_OBJ_R12, k);
            }
            return out;
        }
    }
    return (rc_effect_native ? rc_effect_native
                             : (void *(*)(void *, void *, double, void *))(void *)(X4P(
                                       rc_calls[RC_EFFECT_CAMERA_CALL].target)))(unused, out, time, owner);
}
/* 0x9f9eb0 (the active camera) at 0x8ab40a; the stub puts 0x8ab1e0's traffic object (r12) in rcx. */
static void *rc_active_camera(void *object) {
    InterlockedIncrement64(&rc_stub_calls[2]);
    void *camera = rc_standin(rc_manager_camera());
    const int k = camera ? rc_object_k(object, RC_OBJ_R12_TRAFFIC) : 0;
    if (rc_policy && rc_pick_rows_ticks && object) {
        rc_pick_note(0x102u, object, RC_OBJ_R12_TRAFFIC, k);
    }
    if (k) {
        return k == 1 ? rc_standin(rc_manager2_camera()) : rc_standin(rc_k_manager_camera((unsigned)k));
    }
    return camera ? camera : ((void *(*)(void))(void *)(X4P(rc_calls[2].target)))();
}
/* The scene choice's active-camera calls: viewpoint 2 while its stand-in is set. */
static void **rc_scene_ancestor(unsigned call, void *unused, void **out, void *volatile *answer) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    if (rc_standin(rc_manager2_camera())) {
        *out = *answer;
        return out;
    }
    return ((void **(*)(void *, void **))(void *)(X4P(rc_calls[call].target)))(unused, out);
}
static void **rc_scene_sector6(void *unused, void **out) {
    return rc_scene_ancestor(6, unused, out, &rc_vp2_sector);
}
static void **rc_scene_zone7(void *unused, void **out) {
    return rc_scene_ancestor(7, unused, out, &rc_vp2_zone);
}
static void *rc_scene_active8(void) {
    InterlockedIncrement64(&rc_stub_calls[8]);
    void *camera = rc_standin(rc_manager2_camera());
    return camera ? camera : ((void *(*)(void))(void *)(X4P(rc_calls[8].target)))();
}
/* Call 8's entry. X4's function writes rax alone, and X4 counts on it: it holds the player's own camera in rcx across the
 * call and compares the answer with it. */
static void *const rc_active8_keep[1] __attribute__((used)) = {(void *)rc_scene_active8};
__asm__(".text\n.p2align 4\n.def rc_active8_entry; .scl 3; .type 32; .endef\n"
        ".seh_proc rc_active8_entry\nrc_active8_entry:\n"
        " subq $0xb8,%rsp\n .seh_stackalloc 0xb8\n .seh_endprologue\n"
        " movaps %xmm0,0x20(%rsp)\n movaps %xmm1,0x30(%rsp)\n movaps %xmm2,0x40(%rsp)\n"
        " movaps %xmm3,0x50(%rsp)\n movaps %xmm4,0x60(%rsp)\n movaps %xmm5,0x70(%rsp)\n"
        " movq %rcx,0x80(%rsp)\n movq %rdx,0x88(%rsp)\n movq %r8,0x90(%rsp)\n"
        " movq %r9,0x98(%rsp)\n movq %r10,0xa0(%rsp)\n movq %r11,0xa8(%rsp)\n"
        " call *rc_active8_keep(%rip)\n"
        " movaps 0x20(%rsp),%xmm0\n movaps 0x30(%rsp),%xmm1\n movaps 0x40(%rsp),%xmm2\n"
        " movaps 0x50(%rsp),%xmm3\n movaps 0x60(%rsp),%xmm4\n movaps 0x70(%rsp),%xmm5\n"
        " movq 0x80(%rsp),%rcx\n movq 0x88(%rsp),%rdx\n movq 0x90(%rsp),%r8\n"
        " movq 0x98(%rsp),%r9\n movq 0xa0(%rsp),%r10\n movq 0xa8(%rsp),%r11\n"
        " addq $0xb8,%rsp\n ret\n.seh_endproc\n");
extern char rc_active8_entry[];
static void **rc_scene_sector9(void *unused, void **out) {
    return rc_scene_ancestor(9, unused, out, &rc_vp2_sector);
}
static void **rc_scene_sector10(void *unused, void **out) {
    return rc_scene_ancestor(10, unused, out, &rc_vp2_sector);
}
/* SetParent's camera context call (0x6ce60d): the anchor test above it read the
 * shadow universe; the events go out for the live player camera, as natively. */
static void rc_context_events(void *camera, void *old_parent, void *new_parent) {
    InterlockedIncrement64(&rc_stub_calls[RC_CONTEXT_CALL]);
    if (rc_page && (camera == rc_page + RC_CAMERAS || camera == rc_page + RC_CAMERAS + RC_CAMERA_SIZE)) {
        unsigned char *universe = *(unsigned char *volatile *)(X4P(RC_UNIVERSE));
        camera = NULL;
        if (universe) {
            read_local(universe + 0x3d0, &camera, 8);
        }
        if (!camera) {
            InterlockedIncrement64(&rc_context_skipped);
            return;
        }
    }
    (rc_context_native ? rc_context_native : (rc_context_fn)(void *)(X4P(rc_calls[RC_CONTEXT_CALL].target)))(
            camera, old_parent, new_parent);
}
static rc_effect_row_t rc_effect_ring[RC_EFFECT_ROW_RING];
static volatile LONG64 rc_effect_rows;
static void rc_effect_note(uint64_t element, uint64_t context, uint64_t time) {
    rc_effect_row_t r;
    memset(&r, 0, sizeof(r));
    r.tick = stats.issued;
    r.time = time;
    r.klass = WORLD_KEY_NONE;
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    void *owner = NULL;
    uint64_t runtime = 0;
    unsigned klass = WORLD_KEY_NONE;
    float delay = 0;
    double now = 0, shot;
    if (!tls || !tls[0] || !read_local((unsigned char *)tls[0] + 0x300, &r.now, 8) ||
        !read_local((unsigned char *)tls[0] + 0x318, &r.word, 8) ||
        !read_local((void *)(uintptr_t)(element + 0x68), &r.delay, 4)) {
        r.unreadable = 1;
    }
    if (context && read_local((void *)(uintptr_t)(context + 0x38), &owner, 8) && owner &&
        read_local((unsigned char *)owner + 8, &runtime, 8) && runtime) {
        r.key = world_identity_key(runtime, &klass);
        r.klass = (unsigned char)klass;
    }
    memcpy(&delay, &r.delay, 4);
    memcpy(&now, &r.now, 8);
    memcpy(&shot, &time, 8);
    r.deferred = !r.unreadable && (double)delay + shot > now;
    LONG64 index = InterlockedIncrement64(&rc_effect_rows) - 1;
    rc_effect_ring[(uint64_t)index % RC_EFFECT_ROW_RING] = r;
}
typedef void *(*rc_creator_fn)(void *, void *, void *, void *, uint64_t, uint64_t, uint64_t, uint64_t,
                               uint64_t, uint64_t, uint64_t, uint64_t);
static void *rc_effect_creator(void *a1, void *a2, void *a3, void *a4, uint64_t a5, uint64_t a6, uint64_t a7,
                               uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12) {
    InterlockedIncrement64(&rc_stub_calls[3]);
    rc_effect_note(a5, a6, a8);
    return ((rc_creator_fn)(void *)(X4P(rc_calls[3].target)))(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11,
                                                              a12);
}
static int rc_effect_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&rc_effect_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)RC_EFFECT_ROW_RING && index < (uint64_t)(count - (LONG64)RC_EFFECT_ROW_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const rc_effect_row_t *r = &rc_effect_ring[index % RC_EFFECT_ROW_RING];
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_hex64(&row, "key", r->key);
    status_uint(&row, "klass", r->klass);
    status_hex_digits(&row, "delay", r->delay, 8);
    status_hex64(&row, "time", r->time);
    status_hex64(&row, "now", r->now);
    status_uint(&row, "deferred", r->deferred);
    status_uint(&row, "unreadable", r->unreadable);
    status_hex64(&row, "word", r->word);
    return status_end(&row);
}
#endif
