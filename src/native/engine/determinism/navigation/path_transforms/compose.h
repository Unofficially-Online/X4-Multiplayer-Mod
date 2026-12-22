/* Path transforms, part: composition. */

/* ---- Composition ---- */

/* The sites divert only while this is set; the restore clears it first. */
static int ptf_on(void) {
    return InterlockedCompareExchange(&ptf_active, 0, 0) != 0;
}
/* Invoke X4's original call (4-arg 0x3dde10 or 6-arg 0x3df3f0) with its original arguments. */
static void *ptf_invoke_native(ptf_hier_fn native, ptf_frame_fn frame_native, void *a, float *out,
                               float *vel, void *b, uint64_t flag, uint8_t include_vel) {
    if (frame_native) {
        frame_native(a, out, vel, b, (uint8_t)flag, include_vel);
        return out;
    }
    return native(a, out, b, flag);
}
/* Non-zero linear velocity in a 0x3df3f0 velocity block (lin[4], ang[4]). */
static int ptf_vel_nonzero(const float *vel) {
    return vel && (vel[0] != 0.0f || vel[1] != 0.0f || vel[2] != 0.0f);
}
/* Forward-rotate linear velocity by m's 3x3 basis (matching 0x3df3f0's x != a loop). */
static void ptf_rotate_vel(float *v, const float *m) {
    const float x = v[0], y = v[1], z = v[2];
    for (unsigned k = 0; k < 3; k++) {
        v[k] = x * m[4 + k] + y * m[8 + k] + z * m[12 + k];
    }
}
/* Inverse-rotate linear velocity by tb's 3x3 basis (matching 0x3df3f0's b -> c inverse). */
static void ptf_inv_rotate_vel(float *v, const float *tb) {
    const float x = v[0], y = v[1], z = v[2];
    for (unsigned j = 0; j < 3; j++) {
        v[j] = x * tb[4 + 4 * j] + y * tb[5 + 4 * j] + z * tb[6 + 4 * j];
    }
}
/* A dock site's call, the chain known to reach to (agent: it holds an Agent's object): X4's hierarchy walk.
 * b is the caller's original frame argument (may be NULL for single-link local transforms); to is the resolved
 * non-null target frame passed to walk. */
static void *ptf_dock_core(unsigned site, void *a, float *out, void *b, void *to, uint64_t flag,
                           ptf_hier_fn native, ptf_frame_fn frame_native, float *vel, uint8_t include_vel,
                           const unsigned char *object, uint32_t ctrl_vt, int agent,
                           const unsigned char *manager, unsigned *outcome) {
    double time = 0;
    if (!manager || !read_local(manager + PTF_PASS_TIME, &time, 8) || !isfinite(time)) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "pass_time";
        InterlockedIncrement64(&ptf_failures);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    __declspec(align(16)) float sim[16], pa_mat[16];
    memcpy(sim, out, sizeof(sim));
    void *from = a, *target = to;
    unsigned char *parent_a = NULL;
    const int rot_vel = site >= PTF_SITE_AVOID && ptf_mode != PTF_OBSERVE && ptf_vel_nonzero(vel) &&
                        read_local((const unsigned char *)a + PTF_PARENT, &parent_a, 8) && parent_a &&
                        (void *)parent_a != to;
    if (rot_vel) {
        memcpy(pa_mat, identity, sizeof(pa_mat));
    }
    int ok = 1;
    const ptf_walk_fn walk = ptf_walk_native ? ptf_walk_native : (ptf_walk_fn)(void *)(X4P(PTF_WALK));
    ++ptf_dock_depth;
    __try {
        walk(sim, NULL, &from, &target);
        if (rot_vel) {
            void *pfrom = parent_a, *pto = to;
            walk(pa_mat, NULL, &pfrom, &pto);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    --ptf_dock_depth;
    if (!ok) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "dock_walk";
        InterlockedIncrement64(&ptf_failures);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    ptf_last_time = time;
    if (agent) {
        InterlockedIncrement64(&ptf_dock_agents);
    }
    if (object) {
        InterlockedIncrement64(&ptf_objects);
    }
    if (ptf_mode == PTF_OBSERVE) {
        *outcome = PTF_OUT_OBSERVE;
        void *result = ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
        const int differs = memcmp(sim, out, sizeof(sim)) != 0;
        if (differs) {
            InterlockedIncrement64(&ptf_differs);
        }
        if (object || agent || differs) {
            ptf_row(site, a, b, object, ctrl_vt, time, sim, out, differs, 0);
        }
        return result;
    }
    *outcome = PTF_OUT_DIVERTED;
    InterlockedIncrement64(&ptf_diverted);
    memcpy(out, sim, sizeof(sim));
    if (rot_vel) {
        ptf_rotate_vel(vel, pa_mat);
    }
    if (object) {
        ptf_row(site, a, b, object, ctrl_vt, time, sim, NULL, 0, 0);
    }
    return out;
}
/* The first common live ancestor of a and b within PTF_DEPTH links each, NULL none. */
static unsigned char *ptf_common_ancestor(unsigned char *a, unsigned char *b) {
    unsigned char *above[PTF_DEPTH], *link = a;
    unsigned n = 0;
    for (; link && n < PTF_DEPTH; n++) {
        above[n] = link;
        unsigned char *parent = NULL;
        if (!read_local(link + PTF_PARENT, &parent, 8)) {
            break;
        }
        link = parent;
    }
    link = b;
    for (unsigned depth = 0; link && depth < PTF_DEPTH; depth++) {
        for (unsigned i = 0; i < n; i++) {
            if (above[i] == link) {
                return link;
            }
        }
        unsigned char *parent = NULL;
        if (!read_local(link + PTF_PARENT, &parent, 8)) {
            break;
        }
        link = parent;
    }
    return NULL;
}
/* a's transform in b's frame from a's and b's transforms in their common ancestor's frame. */
static void ptf_sibling_matrix(const float *ta, const float *tb, float *sim) {
    const float d[3] = {ta[0] - tb[0], ta[1] - tb[1], ta[2] - tb[2]};
    for (unsigned j = 0; j < 3; j++) {
        sim[j] = d[0] * tb[4 + 4 * j] + d[1] * tb[5 + 4 * j] + d[2] * tb[6 + 4 * j];
    }
    sim[3] = ta[3];
    for (unsigned i = 0; i < 3; i++) {
        for (unsigned j = 0; j < 3; j++) {
            sim[4 + 4 * i + j] = ta[4 + 4 * i] * tb[4 + 4 * j] + ta[5 + 4 * i] * tb[5 + 4 * j] +
                                 ta[6 + 4 * i] * tb[6 + 4 * j];
        }
        sim[7 + 4 * i] = ta[7 + 4 * i];
    }
}
/* A dock site's call where b is not above a: both legs walked up to their common live ancestor by X4's
 * pathing walk and composed in b's frame. Only falls back to native when no common ancestor exists. */
static void *ptf_dock_sibling_core(unsigned site, unsigned char *a, float *out, unsigned char *b,
                                   uint64_t flag, ptf_hier_fn native, ptf_frame_fn frame_native, float *vel,
                                   uint8_t include_vel, const unsigned char *manager, unsigned *outcome) {
    unsigned char *c = ptf_common_ancestor(a, b);
    if (!c) {
        *outcome = PTF_OUT_NOT_ANCESTOR;
        InterlockedIncrement64(&ptf_not_ancestor);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    unsigned char *oa = NULL, *ob = NULL;
    uint32_t va = 0, vb = 0;
    const int ca = a == c ? 1 : ptf_chain(a, c, &oa, &va);
    const int cb = b == c ? 1 : ptf_chain(b, c, &ob, &vb);
    const int agent = ca < 0 || cb < 0;
    const unsigned char *object = oa ? oa : ob;
    const uint32_t ctrl_vt = oa ? va : vb;
    double time = 0;
    if (!manager || !read_local(manager + PTF_PASS_TIME, &time, 8) || !isfinite(time)) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "pass_time";
        InterlockedIncrement64(&ptf_failures);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    __declspec(align(16)) float ta[16], tb[16], sim[16], pa_mat[16];
    memcpy(ta, out, sizeof(ta));
    memcpy(tb, identity, sizeof(tb));
    const int do_vel = site >= PTF_SITE_AVOID && ptf_mode != PTF_OBSERVE && ptf_vel_nonzero(vel);
    unsigned char *parent_a = NULL;
    const int rot_pa = do_vel && a != c && read_local(a + PTF_PARENT, &parent_a, 8) && parent_a && parent_a != c;
    if (rot_pa) {
        memcpy(pa_mat, identity, sizeof(pa_mat));
    }
    int ok = 1;
    const ptf_walk_fn walk = ptf_walk_native ? ptf_walk_native : (ptf_walk_fn)(void *)(X4P(PTF_WALK));
    ++ptf_dock_depth;
    __try {
        if (a != c) {
            void *from = a, *to = c;
            walk(ta, NULL, &from, &to);
        }
        if (rot_pa) {
            void *from = parent_a, *to = c;
            walk(pa_mat, NULL, &from, &to);
        }
        if (b != c) {
            void *from = b, *to = c;
            walk(tb, NULL, &from, &to);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    --ptf_dock_depth;
    if (!ok) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "dock_walk";
        InterlockedIncrement64(&ptf_failures);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    ptf_sibling_matrix(ta, tb, sim);
    ptf_last_time = time;
    if (agent) {
        InterlockedIncrement64(&ptf_dock_agents);
    }
    if (object) {
        InterlockedIncrement64(&ptf_objects);
    }
    if (ptf_mode == PTF_OBSERVE) {
        *outcome = PTF_OUT_OBSERVE;
        void *result = ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
        const int differs = memcmp(sim, out, sizeof(sim)) != 0;
        if (differs) {
            InterlockedIncrement64(&ptf_differs);
        }
        if (object || agent || differs) {
            ptf_row(site, a, b, object, ctrl_vt, time, sim, out, differs, 0);
        }
        return result;
    }
    *outcome = PTF_OUT_DIVERTED;
    InterlockedIncrement64(&ptf_diverted);
    InterlockedIncrement64(&ptf_siblings);
    memcpy(out, sim, sizeof(sim));
    if (do_vel) {
        if (rot_pa) {
            ptf_rotate_vel(vel, pa_mat);
        }
        if (b != c) {
            ptf_inv_rotate_vel(vel, tb);
        }
    }
    if (object) {
        ptf_row(site, a, b, object, ctrl_vt, time, sim, NULL, 0, 0);
    }
    return out;
}
/* b is not above a ('all', 'observe'): both chains composed up to their first common live ancestor. */
static void *ptf_sibling_core(unsigned site, unsigned char *a, float *out, unsigned char *b, uint64_t flag,
                              ptf_hier_fn native, ptf_gtr_fn gtr, const unsigned char *manager,
                              double outside_time, unsigned *outcome) {
    unsigned char *c = ptf_common_ancestor(a, b);
    unsigned char *oa = NULL, *ob = NULL;
    uint32_t va = 0, vb = 0;
    const int ca = !c       ? 0
                   : a == c ? 1
                            : ptf_chain(a, c, &oa, &va),
              cb = !c       ? 0
                   : b == c ? 1
                            : ptf_chain(b, c, &ob, &vb);
    if (ca < 0 || cb < 0) {
        *outcome = PTF_OUT_NAV;
        InterlockedIncrement64(&ptf_nav);
        return native(a, out, b, flag);
    }
    if (!ca || !cb) {
        *outcome = PTF_OUT_NOT_ANCESTOR;
        InterlockedIncrement64(&ptf_not_ancestor);
        return native(a, out, b, flag);
    }
    double time = outside_time;
    if (!isfinite(time) && (!manager || !read_local(manager + PTF_PASS_TIME, &time, 8) || !isfinite(time))) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "pass_time";
        InterlockedIncrement64(&ptf_failures);
        return native(a, out, b, flag);
    }
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    __declspec(align(16)) float ta[16], tb[16], sim[16];
    memcpy(ta, out, sizeof(ta));
    memcpy(tb, identity, sizeof(tb));
    int ok = 1;
    __try {
        if (a != c) {
            gtr(a, ta, time, c, 0);
        }
        if (b != c) {
            gtr(b, tb, time, c, 0);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    if (!ok) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "compose";
        InterlockedIncrement64(&ptf_failures);
        return native(a, out, b, flag);
    }
    ptf_sibling_matrix(ta, tb, sim);
    ptf_last_time = time;
    const unsigned char *object = oa ? oa : ob;
    const uint32_t ctrl_vt = oa ? va : vb;
    if (ptf_mode == PTF_OBSERVE) {
        *outcome = PTF_OUT_OBSERVE;
        void *result = native(a, out, b, flag);
        const int differs = memcmp(sim, out, sizeof(sim)) != 0;
        if (differs) {
            InterlockedIncrement64(&ptf_differs);
            ptf_row(site, a, b, object, ctrl_vt, time, sim, out, 1, 0);
        }
        return result;
    }
    *outcome = PTF_OUT_DIVERTED;
    InterlockedIncrement64(&ptf_diverted);
    InterlockedIncrement64(&ptf_siblings);
    memcpy(out, sim, sizeof(sim));
    return out;
}
/* One call of a site: cls the thread's path_thread_class, tls its TLS block, manager the PathingManager. */
static void *ptf_call_core(unsigned site, void *a, float *out, void *b, uint64_t flag, unsigned cls,
                           const unsigned char *tls, ptf_hier_fn native, ptf_frame_fn frame_native,
                           float *vel, uint8_t include_vel, ptf_gtr_fn gtr, const unsigned char *manager,
                           unsigned *outcome) {
    uint32_t view = 1;
    /* 'all+outside': a call outside a pass is composed at the thread's own game time (the time a client that
     * does not view the objects composes them at) */
    double outside_time = NAN;
    /* The route calculator's calls (its own thread, at the spline phase's points): at the pass's time */
    const int route = site == PTF_SITE_ROUTE || site == PTF_SITE_ROUTE + 1u;
    if (route) {
        if (!ptf_on() || !stats.active || boot_phase != 3 || !manager ||
            !read_local(manager + PTF_PASS_TIME, &outside_time, 8) || !isfinite(outside_time)) {
            *outcome = PTF_OUT_OUTSIDE;
            InterlockedIncrement64(&ptf_outside);
            return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
        }
    } else if (!ptf_on() || !stats.active || boot_phase != 3 || cls != PATH_THREAD_PASS || !tls ||
               !read_local(tls + PTF_TLS_VIEW, &view, 4) || view) {
        if (ptf_mode != PTF_ALL_OUTSIDE || site >= PTF_SITE_DOCK || !ptf_on() || !stats.active ||
            boot_phase != 3 || !tls || !read_local(tls + X4_OFF_THREAD_STATE_GAME_TIME, &outside_time, 8) ||
            !isfinite(outside_time)) {
            *outcome = PTF_OUT_OUTSIDE;
            InterlockedIncrement64(&ptf_outside);
            return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
        }
        view = 1;
        read_local(tls + PTF_TLS_VIEW, &view, 4);
        InterlockedIncrement64(view ? &ptf_outside_composed_view : &ptf_outside_composed);
    }
    if ((flag & 0xff) || !a || a == b || !out) {
        *outcome = PTF_OUT_TRIVIAL;
        InterlockedIncrement64(&ptf_trivial);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    /* When b == NULL on a SteeringBehaviour site (0x3dde10 / 0x3df3f0 single-link local transform into a's
     * direct parent), resolve to a's live parent so walk composes that single link deterministically. */
    void *target_b = b;
    if (!target_b) {
        unsigned char *parent = NULL;
        if (site < PTF_SITE_DOCK || !read_local((const unsigned char *)a + PTF_PARENT, &parent, 8) ||
            !parent || (void *)parent == a) {
            *outcome = PTF_OUT_TRIVIAL;
            InterlockedIncrement64(&ptf_trivial);
            return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
        }
        target_b = parent;
    }
    unsigned char *object;
    uint32_t ctrl_vt;
    const int chain = ptf_chain(a, target_b, &object, &ctrl_vt);
    const unsigned nested = ptf_dock_depth; /* a call of the walk's sites from inside a dock site's walk */
    if (ptf_mode == PTF_OBSERVE && !nested) {
        InterlockedIncrement64(&ptf_parent_calls);
        if (ptf_published_differs(a) || ptf_published_differs(target_b)) {
            InterlockedIncrement64(&ptf_parent_differs);
        }
    }
    /* A route keeps X4's call unless the chain up to its space holds an object without an Agent (a drifting
     * wreck or fragment, whose published pose each client wrote at its own frame time). */
    if (route && (chain <= 0 || !object)) {
        *outcome = chain < 0 ? PTF_OUT_NAV : !chain ? PTF_OUT_NOT_ANCESTOR : PTF_OUT_SPACES;
        InterlockedIncrement64(chain < 0 ? &ptf_nav : !chain ? &ptf_not_ancestor : &ptf_spaces);
        return ptf_invoke_native(native, frame_native, a, out, vel, b, flag, include_vel);
    }
    if (site >= PTF_SITE_DOCK && chain && (chain > 0 || ptf_is_ancestor(a, target_b))) {
        return ptf_dock_core(site, a, out, b, target_b, flag, native, frame_native, vel, include_vel, object,
                             ctrl_vt, chain < 0, manager, outcome);
    }
    if (site >= PTF_SITE_DOCK) {
        return ptf_dock_sibling_core(site, a, out, target_b, flag, native, frame_native, vel, include_vel,
                                     manager, outcome);
    }
    if (chain < 0) {
        *outcome = PTF_OUT_NAV;
        InterlockedIncrement64(&ptf_nav);
        return native(a, out, b, flag);
    }
    if (!chain) {
        if (ptf_mode == PTF_SIM || nested) {
            *outcome = PTF_OUT_NOT_ANCESTOR;
            InterlockedIncrement64(&ptf_not_ancestor);
            return native(a, out, b, flag);
        }
        return ptf_sibling_core(site, a, out, b, flag, native, gtr, manager, outside_time, outcome);
    }
    /* Spaces only (zones, sectors, parts): 'sim' keeps stock's bits there; 'all' composes them too. */
    if (!object && ptf_mode == PTF_SIM && !nested) {
        *outcome = PTF_OUT_SPACES;
        InterlockedIncrement64(&ptf_spaces);
        return native(a, out, b, flag);
    }
    double time = outside_time;
    if (!isfinite(time) && (!manager || !read_local(manager + PTF_PASS_TIME, &time, 8) || !isfinite(time))) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "pass_time";
        InterlockedIncrement64(&ptf_failures);
        return native(a, out, b, flag);
    }
    __declspec(align(16)) float sim[16];
    memcpy(sim, out, sizeof(sim));
    int ok = 1;
    __try {
        gtr(a, sim, time, b, 0);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    if (!ok) {
        *outcome = PTF_OUT_FAILURE;
        ptf_stage = "compose";
        InterlockedIncrement64(&ptf_failures);
        return native(a, out, b, flag);
    }
    ptf_last_time = time;
    if (object) {
        InterlockedIncrement64(&ptf_objects);
    }
    if (ptf_mode == PTF_OBSERVE && !nested) {
        *outcome = PTF_OUT_OBSERVE;
        void *result = native(a, out, b, flag);
        const int differs = memcmp(sim, out, sizeof(sim)) != 0;
        if (differs) {
            InterlockedIncrement64(&ptf_differs);
        }
        if (object || differs) {
            ptf_row(site, a, b, object, ctrl_vt, time, sim, out, differs, 0);
        }
        return result;
    }
    *outcome = PTF_OUT_DIVERTED;
    InterlockedIncrement64(&ptf_diverted);
    memcpy(out, sim, sizeof(sim));
    if (object) {
        ptf_row(site, a, b, object, ctrl_vt, time, sim, NULL, 0, 0);
    }
    return out;
}
