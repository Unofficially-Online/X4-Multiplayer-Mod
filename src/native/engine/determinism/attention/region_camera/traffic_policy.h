/* Region camera, part: the policy's mass traffic calls: zone test, activation, collection, lane camera, and
 * simulation relative transforms (0x3dde10). */
#ifndef X4MP_RUST_REGION_CAMERA
static uint64_t tp_thread_word(void);
static void tp_build_dump(unsigned char *traffic); /* determinism/attention/traffic_rows.h */
#ifndef X4MP_RUST_TRAFFIC_ROWS
static void tp_lanes_note(const unsigned char *traffic); /* determinism/attention/traffic_rows/lanes.h */
#endif

/* The stand-in a camera belongs to (either buffer): 1..7, 0 for view point 1's or another. */
static int rc_camera_k(const void *camera) {
    if (!rc_page || !camera) {
        return 0;
    }
    for (unsigned k = 1; k < VIEW_MAX; k++) {
        if (camera == rc_page + rc_k_cameras[k] || camera == rc_page + rc_k_cameras[k] + RC_CAMERA_SIZE) {
            return k == 1 || (LONG)k < 2 + rc_more ? (int)k : 0;
        }
    }
    return 0;
}
/* A stand-in camera other than view point 1's. */
static inline int rc_is_camera2(const void *camera) {
    return rc_camera_k(camera) != 0;
}
/* The stand-in index 0..7 a camera of our page belongs to (either buffer); -1 for any other camera. */
static int rc_standin_k(const void *camera) {
    if (!rc_page || !camera) {
        return -1;
    }
    if (camera == rc_page + rc_k_cameras[0] || camera == rc_page + rc_k_cameras[0] + RC_CAMERA_SIZE) {
        return 0;
    }
    const int k = rc_camera_k(camera);
    return k ? k : -1;
}
typedef void (*rc_zone_test_fn)(void *, float *, void *);
static rc_zone_test_fn rc_zone_test_native; /* tests only: replaces 0x3e35d0 */
/* 0x83ef20's zone test (0x83f26f): every stand-in (including view point 1) from the simulation's transforms. */
static void rc_zone_test(void *component, float *out, void *camera) {
    InterlockedIncrement64(&rc_stub_calls[RC_ZONE_TEST_CALL]);
    const int k = rc_policy ? rc_standin_k(camera) : -1, two = k > 0;
    void *vp = NULL, *cluster = k == 0 ? rc_view_sector : k > 0 ? rc_k_cluster_of((unsigned)k) : NULL;
    if (k >= 0) {
        memcpy(&vp, (unsigned char *)camera + 0x770, 8);
    }
    if (k >= 0 && vp && cluster && component) {
        __declspec(align(16)) float a[16], b[16];
        double now = rc_thread_time();
        rc_gtr(component, a, now, cluster);
        rc_gtr(vp, b, now, cluster);
        memcpy(out, a, 64);
        out[0] = a[0] - b[0];
        out[1] = a[1] - b[1];
        out[2] = a[2] - b[2];
        out[3] = 0;
    } else {
        (rc_zone_test_native ? rc_zone_test_native
                             : (rc_zone_test_fn)(void *)(X4P(rc_calls[RC_ZONE_TEST_CALL].target)))(
                component, out, camera);
    }
    if (rc_pick_rows_ticks && camera) {
        rc_pick_note_pos(0x103u, component, RC_OBJ_R12, two, out);
    }
}
typedef void (*rc_activate_fn)(void *);
static rc_activate_fn rc_activate_native; /* tests only: replaces 0x8aacb0 */
#ifdef X4_RUST_BRIDGE
extern void x4netg_launched(unsigned char *traffic); /* determinism/attention/network_groups: a test's row */
#else /* a C build has no such rows */
static void x4netg_launched(unsigned char *traffic) {
    (void)traffic;
}
#endif
/* A traffic object switched on: its lanes into the running sum; rows (diagnostic): +0x1d0 before and after, +0x228. */
static void rc_activate(unsigned call, uint32_t site, unsigned char *traffic) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    unsigned before = traffic ? *(volatile unsigned char *)(traffic + 0x1d0) : 0;
    (rc_activate_native ? rc_activate_native : (rc_activate_fn)(void *)(X4P(rc_calls[call].target)))(traffic);
    const unsigned after = traffic ? *(volatile unsigned char *)(traffic + 0x1d0) : 0;
#ifndef X4MP_RUST_TRAFFIC_ROWS
    if (!before && after) {
        tp_lanes_note(traffic);
    }
#endif
    if (!before && after) {
        x4netg_launched(traffic);
    }
    if (rc_pick_rows_ticks && traffic) {
        rc_pick_note_ab(site, traffic, RC_OBJ_R12_TRAFFIC, rc_object_two(traffic, RC_OBJ_R12_TRAFFIC), before,
                        after, *(volatile unsigned char *)(traffic + 0x228));
        if (!before && after) {
            tp_build_dump(traffic); /* switched on just now ('view' only) */
        }
    }
}
static void rc_activate_pass(void *traffic) {
    rc_activate(RC_ACTIVATE_CALL, 0x105u, traffic);
}
static void rc_activate_update_a(void *traffic) {
    rc_activate(RC_ACTIVATE_CALL + 1, 0x106u, traffic);
}
static void rc_activate_update_b(void *traffic) {
    rc_activate(RC_ACTIVATE_CALL + 2, 0x107u, traffic);
}
typedef void *(*rc_collect_fn)(void *, void **);
static rc_collect_fn rc_collect_native; /* tests only: replaces 0x8afaf0 */
/* Component RuntimeID at +0x8 (0 when NULL). */
static inline uint64_t rc_mt_comp_id(const void *comp) {
    uint64_t id = 0;
    if (comp) {
        memcpy(&id, (const unsigned char *)comp + 8, sizeof(id));
    }
    return id;
}
/* Deterministic Component* order by RuntimeID (pointer tie-break only when both IDs are 0). */
static int rc_mt_comp_less(const void *a, const void *b) {
    const uint64_t a_id = rc_mt_comp_id(a), b_id = rc_mt_comp_id(b);
    if (a_id != b_id) {
        return a_id < b_id;
    }
    return a_id == 0 && (uintptr_t)a < (uintptr_t)b;
}
static void rc_mt_comp_sift(void **arr, size_t root, size_t n) {
    for (;;) {
        size_t child = root * 2u + 1u;
        if (child >= n) {
            return;
        }
        if (child + 1u < n && rc_mt_comp_less(arr[child], arr[child + 1u])) {
            child++;
        }
        if (!rc_mt_comp_less(arr[root], arr[child])) {
            return;
        }
        void *tmp = arr[root];
        arr[root] = arr[child];
        arr[child] = tmp;
        root = child;
    }
}
/* In-place heapsort of std::vector<RefPtr<Component>> by Component->RuntimeID (zero allocation). */
static void rc_mt_sort_components(void **vector) {
    const uintptr_t begin = (uintptr_t)vector[0], end = (uintptr_t)vector[1];
    if (!begin || end <= begin || ((end - begin) & 7u) != 0u) {
        return;
    }
    const size_t n = (size_t)((end - begin) / 8u);
    if (n <= 1u) {
        return;
    }
    void **arr = (void **)begin;
    for (size_t i = n / 2u; i > 0u; i--) {
        rc_mt_comp_sift(arr, i - 1u, n);
    }
    for (size_t m = n; m > 1u; m--) {
        void *tmp = arr[0];
        arr[0] = arr[m - 1u];
        arr[m - 1u] = tmp;
        rc_mt_comp_sift(arr, 0u, m - 1u);
    }
}
/* The build's objects with cached waypoints: sort by RuntimeID so BuildLanes processes stations deterministically. */
static void *rc_collect(void *traffic, void **vector) {
    InterlockedIncrement64(&rc_stub_calls[RC_COLLECT_CALL]);
    void *result = (rc_collect_native ? rc_collect_native
                                      : (rc_collect_fn)(void *)(X4P(rc_calls[RC_COLLECT_CALL].target)))(
            traffic, vector);
    if (rc_policy && !rc_world_gone() && vector) {
        rc_mt_sort_components(vector);
    }
    if (rc_pick_rows_ticks && traffic && vector) {
        uint64_t count = vector[1] >= vector[0] ? ((uintptr_t)vector[1] - (uintptr_t)vector[0]) / 8 : 0;
        const uint64_t word = tp_thread_word(); /* b= pend= the thread's RNG word before this build */
        rc_pick_note_ab(0x108u, traffic, RC_OBJ_R12_TRAFFIC, rc_object_two(traffic, RC_OBJ_R12_TRAFFIC),
                        (uint32_t)count, (uint32_t)word, (uint32_t)(word >> 32));
    }
    return result;
}
typedef void *(*rc_lane_camera_fn)(void *, float *, void *);
static rc_lane_camera_fn rc_lane_camera_native; /* tests only: replaces 0x979ef0 */
/* 0x8ab1e0's camera in the frame zone (0x8ab419): every stand-in's own transform there (including view point 1). */
static void *rc_lane_camera(void *camera, float *out, void *frame_zone) {
    InterlockedIncrement64(&rc_stub_calls[RC_LANE_CAMERA_CALL]);
    void *vp = NULL, *result = out;
    const int k = rc_policy ? rc_standin_k(camera) : -1, two = k > 0;
    if (k >= 0) {
        memcpy(&vp, (unsigned char *)camera + 0x770, 8);
    }
    if (k >= 0 && vp && frame_zone) {
        __declspec(align(16)) float m[16];
        rc_gtr(vp, m, rc_thread_time(), frame_zone);
        memcpy(out, m, 64);
    } else {
        result = (rc_lane_camera_native
                          ? rc_lane_camera_native
                          : (rc_lane_camera_fn)(void *)(X4P(rc_calls[RC_LANE_CAMERA_CALL].target)))(
                camera, out, frame_zone);
    }
    if (rc_pick_rows_ticks && camera) {
        rc_pick_note_pos(0x104u, frame_zone, RC_OBJ_R12, two, out);
    }
    return result;
}
typedef void *(*rc_traffic_rel_fn)(void *, float *, void *, unsigned char);
static rc_traffic_rel_fn rc_traffic_rel_native; /* tests only: replaces 0x3dde10 */
/* Mass traffic simulation 0x3dde10(a, out, b, flag) (calls 75..90): compose incoming `out` from `a`'s frame
 * into `b`'s frame using simulation transforms in their common Cluster. */
static void *rc_traffic_rel(unsigned call, void *a, float *out, void *b, unsigned char flag) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    if (rc_policy && !rc_world_gone() && out) {
        if (a == b) {
            return out;
        }
        void *const cluster = a && b ? rc_ancestor(a, 0xf) : NULL;
        if (cluster && rc_ancestor(b, 0xf) == cluster) {
            __declspec(align(16)) float incoming[16], ta[16], tb[16], composed[16], result[16];
            memcpy(incoming, out, sizeof(incoming));
            const double now = rc_thread_time();
            rc_gtr(a, ta, now, cluster);
            rc_gtr(b, tb, now, cluster);
            rc_pose_forward(composed, incoming, ta);
            rc_pose_relative(result, composed, tb);
            memcpy(out, result, sizeof(result));
            return out;
        }
    }
    return (rc_traffic_rel_native ? rc_traffic_rel_native
                                  : (rc_traffic_rel_fn)(void *)(X4P(rc_calls[call].target)))(a, out, b, flag);
}
static void *rc_traffic_rel0(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL, a, out, b, flag);
}
static void *rc_traffic_rel1(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 1u, a, out, b, flag);
}
static void *rc_traffic_rel2(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 2u, a, out, b, flag);
}
static void *rc_traffic_rel3(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 3u, a, out, b, flag);
}
static void *rc_traffic_rel4(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 4u, a, out, b, flag);
}
static void *rc_traffic_rel5(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 5u, a, out, b, flag);
}
static void *rc_traffic_rel6(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 6u, a, out, b, flag);
}
static void *rc_traffic_rel7(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 7u, a, out, b, flag);
}
static void *rc_traffic_rel8(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 8u, a, out, b, flag);
}
static void *rc_traffic_rel9(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 9u, a, out, b, flag);
}
static void *rc_traffic_rel10(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 10u, a, out, b, flag);
}
static void *rc_traffic_rel11(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 11u, a, out, b, flag);
}
static void *rc_traffic_rel12(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 12u, a, out, b, flag);
}
static void *rc_traffic_rel13(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 13u, a, out, b, flag);
}
static void *rc_traffic_rel14(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 14u, a, out, b, flag);
}
static void *rc_traffic_rel15(void *a, float *out, void *b, unsigned char flag) {
    return rc_traffic_rel(RC_TRAFFIC_REL_CALL + 15u, a, out, b, flag);
}
/* Deterministic Waypoint (0x60 bytes: +0x00 Component*, +0x08 WaypointDef*, +0x10 uint32 idx) comparator:
 * orders by (Component->RuntimeID, WaypointDef*, idx) instead of raw Component* heap address. */
static int rc_mt_wp_cmp(const void *a, const void *b) {
    void *a_comp = NULL, *b_comp = NULL, *a_def = NULL, *b_def = NULL;
    uint32_t a_idx = 0, b_idx = 0;
    memcpy(&a_comp, (const unsigned char *)a + 0x00, sizeof(a_comp));
    memcpy(&b_comp, (const unsigned char *)b + 0x00, sizeof(b_comp));
    const uint64_t a_id = rc_mt_comp_id(a_comp), b_id = rc_mt_comp_id(b_comp);
    if (a_id != b_id) {
        return a_id < b_id ? -1 : 1;
    }
    if (a_id == 0 && a_comp != b_comp) {
        return (uintptr_t)a_comp < (uintptr_t)b_comp ? -1 : 1;
    }
    memcpy(&a_def, (const unsigned char *)a + 0x08, sizeof(a_def));
    memcpy(&b_def, (const unsigned char *)b + 0x08, sizeof(b_def));
    if ((uintptr_t)a_def != (uintptr_t)b_def) {
        return (uintptr_t)a_def < (uintptr_t)b_def ? -1 : 1;
    }
    memcpy(&a_idx, (const unsigned char *)a + 0x10, sizeof(a_idx));
    memcpy(&b_idx, (const unsigned char *)b + 0x10, sizeof(b_idx));
    if (a_idx != b_idx) {
        return a_idx < b_idx ? -1 : 1;
    }
    return 0;
}
static void rc_mt_wp_swap(unsigned char *a, unsigned char *b) {
    unsigned char tmp[0x60];
    memcpy(tmp, a, sizeof(tmp));
    memcpy(a, b, sizeof(tmp));
    memcpy(b, tmp, sizeof(tmp));
}
static void rc_mt_wp_sift(unsigned char *base, size_t root, size_t n) {
    for (;;) {
        size_t child = root * 2u + 1u;
        if (child >= n) {
            return;
        }
        if (child + 1u < n && rc_mt_wp_cmp(base + child * 0x60u, base + (child + 1u) * 0x60u) < 0) {
            child++;
        }
        if (rc_mt_wp_cmp(base + root * 0x60u, base + child * 0x60u) >= 0) {
            return;
        }
        rc_mt_wp_swap(base + root * 0x60u, base + child * 0x60u);
        root = child;
    }
}
/* In-place heapsort of std::vector<Waypoint> (stride 0x60) by (Component->RuntimeID, WaypointDef*, idx). */
static void rc_mt_sort_waypoints(void **wp_vec) {
    const uintptr_t begin = (uintptr_t)wp_vec[0], end = (uintptr_t)wp_vec[1];
    if (!begin || end <= begin || ((end - begin) % 0x60u) != 0u) {
        return;
    }
    const size_t n = (size_t)((end - begin) / 0x60u);
    if (n <= 1u) {
        return;
    }
    unsigned char *base = (unsigned char *)begin;
    for (size_t i = n / 2u; i > 0u; i--) {
        rc_mt_wp_sift(base, i - 1u, n);
    }
    for (size_t m = n; m > 1u; m--) {
        rc_mt_wp_swap(base, base + (m - 1u) * 0x60u);
        rc_mt_wp_sift(base, 0u, m - 1u);
    }
}
typedef void (*rc_mt_wp_filter_fn)(void *, void **);
static rc_mt_wp_filter_fn rc_mt_wp_filter_native; /* tests only: replaces 0x8b04f0 */
/* BuildLanes 0x8b04f0 waypoint filter calls (calls 91..95): run native filter then sort deterministically. */
static void rc_mt_wp_filter(unsigned call, void *traffic, void **wp_vec) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    (rc_mt_wp_filter_native ? rc_mt_wp_filter_native
                            : (rc_mt_wp_filter_fn)(void *)(X4P(rc_calls[call].target)))(traffic, wp_vec);
    if (rc_policy && !rc_world_gone() && wp_vec) {
        rc_mt_sort_waypoints(wp_vec);
    }
}
static void rc_mt_wp_filter0(void *traffic, void **wp_vec) {
    rc_mt_wp_filter(RC_MT_WP_FILTER_CALL, traffic, wp_vec);
}
static void rc_mt_wp_filter1(void *traffic, void **wp_vec) {
    rc_mt_wp_filter(RC_MT_WP_FILTER_CALL + 1u, traffic, wp_vec);
}
static void rc_mt_wp_filter2(void *traffic, void **wp_vec) {
    rc_mt_wp_filter(RC_MT_WP_FILTER_CALL + 2u, traffic, wp_vec);
}
static void rc_mt_wp_filter3(void *traffic, void **wp_vec) {
    rc_mt_wp_filter(RC_MT_WP_FILTER_CALL + 3u, traffic, wp_vec);
}
static void rc_mt_wp_filter4(void *traffic, void **wp_vec) {
    rc_mt_wp_filter(RC_MT_WP_FILTER_CALL + 4u, traffic, wp_vec);
}
typedef rc_mt_emplace_result_t *(*rc_mt_wp_emplace_fn)(void *, rc_mt_emplace_result_t *, void *, const void *);
typedef void *(*rc_mt_wp_alloc_fn)(void *);
typedef void (*rc_mt_wp_construct_fn)(void *, const void *);
typedef void (*rc_mt_rbtree_rebalance_fn)(void *);
static rc_mt_wp_emplace_fn rc_mt_wp_emplace_native; /* tests only: replaces 0x966d90 */
static rc_mt_wp_alloc_fn rc_mt_wp_alloc_native; /* tests only: replaces 0xd03d0 */
static rc_mt_wp_construct_fn rc_mt_wp_construct_native; /* tests only: replaces 0x96aa80 */
static rc_mt_rbtree_rebalance_fn rc_mt_rbtree_rebalance_native; /* tests only: replaces 0xb32e0 */
/* BuildLanes 0x8b38b0 waypoint RB-tree emplace (calls 96..98 -> 0x966d90): identical RB-tree layout and
 * allocator/constructor/rebalance helpers, but ordered by (Component->RuntimeID, WaypointDef*, idx) instead
 * of raw Component* heap address so synthetic node IDs and graph edge insertion order match across peers. */
static rc_mt_emplace_result_t *rc_mt_wp_emplace(unsigned call, void *tree, rc_mt_emplace_result_t *out, void *hint,
                                                const void *wp) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    if (!rc_policy || rc_world_gone() || !tree || !out || !wp) {
        return (rc_mt_wp_emplace_native
                        ? rc_mt_wp_emplace_native
                        : (rc_mt_wp_emplace_fn)(void *)(X4P(rc_calls[call].target)))(tree, out, hint, wp);
    }
    rc_mt_wp_alloc_fn alloc_fn =
            rc_mt_wp_alloc_native ? rc_mt_wp_alloc_native : (rc_mt_wp_alloc_fn)(void *)(X4P(RC_MT_WP_TREE_ALLOC));
    rc_mt_wp_construct_fn construct_fn = rc_mt_wp_construct_native
                                                 ? rc_mt_wp_construct_native
                                                 : (rc_mt_wp_construct_fn)(void *)(X4P(RC_MT_WP_TREE_CONSTRUCT));
    rc_mt_rbtree_rebalance_fn rebalance_fn = rc_mt_rbtree_rebalance_native
                                                     ? rc_mt_rbtree_rebalance_native
                                                     : (rc_mt_rbtree_rebalance_fn)(void *)(X4P(RC_MT_RBTREE_REBALANCE));
    unsigned char *const t = (unsigned char *)tree;
    unsigned char *cur = NULL;
    memcpy(&cur, t + 0x08, sizeof(cur));
    if (!cur) {
        unsigned char *const n = (unsigned char *)alloc_fn(tree);
        void *const hdr = t;
        const uint64_t one = 1;
        const uint32_t black = 1;
        memcpy(t + 0x08, &n, sizeof(n));
        memcpy(t + 0x20, &n, sizeof(n));
        memcpy(n + 0x00, &hdr, sizeof(hdr));
        construct_fn(n + 0x20, wp);
        memcpy(t + 0x28, &one, sizeof(one));
        memcpy(n + 0x18, &black, sizeof(black));
        out->node = n;
        out->inserted = 1;
        return out;
    }
    unsigned char *n = NULL;
    for (;;) {
        const int cmp = rc_mt_wp_cmp(wp, cur + 0x20);
        if (cmp < 0) {
            unsigned char *left = NULL;
            memcpy(&left, cur + 0x08, sizeof(left));
            if (left) {
                cur = left;
                continue;
            }
            n = (unsigned char *)alloc_fn(tree);
            memcpy(cur + 0x08, &n, sizeof(n));
            memcpy(n + 0x00, &cur, sizeof(cur));
            void *leftmost = NULL;
            memcpy(&leftmost, t + 0x20, sizeof(leftmost));
            if (leftmost == cur) {
                memcpy(t + 0x20, &n, sizeof(n));
            }
            break;
        }
        if (cmp > 0) {
            unsigned char *right = NULL;
            memcpy(&right, cur + 0x10, sizeof(right));
            if (right) {
                cur = right;
                continue;
            }
            n = (unsigned char *)alloc_fn(tree);
            memcpy(cur + 0x10, &n, sizeof(n));
            memcpy(n + 0x00, &cur, sizeof(cur));
            break;
        }
        out->node = cur;
        out->inserted = 0;
        return out;
    }
    out->node = n;
    out->inserted = 1;
    construct_fn(n + 0x20, wp);
    uint64_t count = 0;
    memcpy(&count, t + 0x28, sizeof(count));
    count++;
    memcpy(t + 0x28, &count, sizeof(count));
    rebalance_fn(n);
    return out;
}
static rc_mt_emplace_result_t *rc_mt_wp_emplace0(void *tree, rc_mt_emplace_result_t *out, void *hint, const void *wp) {
    return rc_mt_wp_emplace(RC_MT_WP_EMPLACE_CALL, tree, out, hint, wp);
}
static rc_mt_emplace_result_t *rc_mt_wp_emplace1(void *tree, rc_mt_emplace_result_t *out, void *hint, const void *wp) {
    return rc_mt_wp_emplace(RC_MT_WP_EMPLACE_CALL + 1u, tree, out, hint, wp);
}
static rc_mt_emplace_result_t *rc_mt_wp_emplace2(void *tree, rc_mt_emplace_result_t *out, void *hint, const void *wp) {
    return rc_mt_wp_emplace(RC_MT_WP_EMPLACE_CALL + 2u, tree, out, hint, wp);
}
/* A trade's traffic flies between two places X4 works out once, when the trade starts, and keeps. For a docked ship that
 * is 0x7d3030: where the ship will be when its ride into the bay is over. X4 takes the ride's length and the platform's
 * movement from the platform as it stands at this moment, which two PCs need not have alike. The place here is the bay's with the platform at rest (0x53f280, not animated), the very end X4
 * gives the ride itself, taken from the parents' places alone: equal on every PC. rc_trade_apart: how often X4's answer
 * was more than 1 cm from it. rc_trade_x4 and rc_trade_rest: sums over both answers, any order of the calls; X4's may
 * differ between two PCs, ours must not. */
typedef void (*rc_trade_place_fn)(void *, float *, void *);
typedef void (*rc_bay_place_fn)(void *, float *, void *, void *, char, char, double);
static rc_trade_place_fn rc_trade_place_native; /* tests only: replaces 0x7d3030 */
static rc_bay_place_fn rc_bay_place_native; /* tests only: replaces 0x53f280 */
static volatile LONG64 rc_trade_bays, rc_trade_apart, rc_trade_x4, rc_trade_rest;
/* When a repair begins, the drones' behaviour (0x8985b0) keeps one box for each part to be mended, in the ship's frame,
 * and the drones' lanes later end at a point sought inside it. The part's place on the ship came from the picture's
 * copy, the one 0x3dde10 of the mass traffic without a rule of ours. Here it is the same answer as calls 75..90.
 * rc_repair_apart: how often X4's was more than 1 cm from it. rc_repair_x4 and rc_repair_ours: sums over both answers,
 * in any order of the calls; X4's may differ between two PCs, ours must not. */
static volatile LONG64 rc_repair_boxes, rc_repair_apart, rc_repair_x4, rc_repair_ours;
/* The part's portable key and the twelve floats of a place (no fourth column) as one word. */
static uint64_t rc_place_hash(uint64_t key, const float place[16]) {
    uint64_t h = key ^ 0xcbf29ce484222325ull;
    for (unsigned i = 0; i < 16; i++) {
        if ((i & 3u) != 3u) {
            uint32_t bits;
            memcpy(&bits, &place[i], 4);
            h = (h ^ bits) * 0x100000001b3ull;
        }
    }
    return h;
}
static void *rc_repair_box(void *part, float *out, void *ship, unsigned char flag) {
    if (!rc_policy || rc_world_gone() || !part || !out || !ship || part == ship) {
        return rc_traffic_rel(RC_REPAIR_BOX_CALL, part, out, ship, flag);
    }
    __declspec(align(16)) float x4[16];
    memcpy(x4, out, sizeof(x4));
    (rc_traffic_rel_native ? rc_traffic_rel_native
                           : (rc_traffic_rel_fn)(void *)(X4P(rc_calls[RC_REPAIR_BOX_CALL].target)))(
            part, x4, ship, flag);
    void *const answer = rc_traffic_rel(RC_REPAIR_BOX_CALL, part, out, ship, flag);
    const uint64_t runtime = *(volatile uint64_t *)((unsigned char *)part + 8);
    unsigned klass;
    const uint64_t key = runtime ? world_identity_key(runtime, &klass) : 0;
    const float dx = x4[0] - out[0], dy = x4[1] - out[1], dz = x4[2] - out[2];
    InterlockedIncrement64(&rc_repair_boxes);
    if (!(dx * dx + dy * dy + dz * dz <= 1.0e-4f)) {
        InterlockedIncrement64(&rc_repair_apart);
    }
    InterlockedExchangeAdd64(&rc_repair_x4, (LONG64)rc_place_hash(key, x4));
    InterlockedExchangeAdd64(&rc_repair_ours, (LONG64)rc_place_hash(key, out));
    if (rc_pick_rows_ticks) {
        rc_pick_note_pos(0x123u, part, RC_OBJ_R12, 0, x4);
        rc_pick_note_pos(0x124u, part, RC_OBJ_R12, 0, out);
    }
    return answer;
}
static void rc_trade_place(unsigned call, void *ship, float *out, void *space) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    (rc_trade_place_native ? rc_trade_place_native
                           : (rc_trade_place_fn)(void *)(X4P(rc_calls[call].target)))(ship, out, space);
    if (!rc_policy || rc_world_gone() || !ship || !out || !space) {
        return;
    }
    void *const bay = *(void *volatile *)((unsigned char *)ship + 0x70);
    if (!rc_is_class(bay, 0x28)) {
        return;
    }
    const rc_bay_place_fn bay_place =
            rc_bay_place_native ? rc_bay_place_native : (rc_bay_place_fn)(void *)(X4P(RC_BAY_PLACE));
    const double now = rc_thread_time();
    __declspec(align(16)) float rest[16], at[16], place[16];
    bay_place(bay, rest, ship, bay, 0, 0, now);
    rc_gtr(bay, at, now, space);
    rc_pose_forward(place, rest, at);
    const uint64_t runtime = *(volatile uint64_t *)((unsigned char *)ship + 8);
    unsigned klass;
    const uint64_t key = runtime ? world_identity_key(runtime, &klass) : 0;
    const float dx = out[0] - place[0], dy = out[1] - place[1], dz = out[2] - place[2];
    InterlockedIncrement64(&rc_trade_bays);
    if (!(dx * dx + dy * dy + dz * dz <= 1.0e-4f)) {
        InterlockedIncrement64(&rc_trade_apart);
    }
    InterlockedExchangeAdd64(&rc_trade_x4, (LONG64)rc_place_hash(key, out));
    InterlockedExchangeAdd64(&rc_trade_rest, (LONG64)rc_place_hash(key, place));
    if (rc_pick_rows_ticks) {
        /* X4's place, ours, and how far the platform is from its rest (in the bay's own frame). */
        __declspec(align(16)) float moved[16];
        bay_place(bay, moved, ship, bay, 1, 0, now);
        const float away[3] = {moved[0] - rest[0], moved[1] - rest[1], moved[2] - rest[2]};
        rc_pick_note_pos(0x120u, ship, RC_OBJ_R12, (int)(call - RC_TRADE_PLACE_CALL), out);
        rc_pick_note_pos(0x121u, ship, RC_OBJ_R12, (int)(call - RC_TRADE_PLACE_CALL), place);
        rc_pick_note_pos(0x122u, bay, RC_OBJ_R12, (int)(call - RC_TRADE_PLACE_CALL), away);
    }
    memcpy(out, place, sizeof(place));
}
static void rc_trade_place0(void *ship, float *out, void *space) {
    rc_trade_place(RC_TRADE_PLACE_CALL, ship, out, space);
}
static void rc_trade_place1(void *ship, float *out, void *space) {
    rc_trade_place(RC_TRADE_PLACE_CALL + 1u, ship, out, space);
}
static void rc_trade_place2(void *ship, float *out, void *space) {
    rc_trade_place(RC_TRADE_PLACE_CALL + 2u, ship, out, space);
}
/* Where a place or a thing that a script asks about lies in another space (calls 107..139): the search for a free place,
 * a place reserved, a line of sight, a point on a surface, the flight orders, places to dock and to park, the rest, and
 * the things a drop's place keeps clear of.
 * X4 asked 0x3dde10, which answers from the picture's copy: it holds a new zone, or a far ship's turn, on the PC that has
 * drawn since and not yet on the other, and one ship was given two goals. Here the same question goes to the simulation's
 * transforms, by way of the nearest parent both share. rc_place_apart: how often X4's place was more than 1 cm from it,
 * for each kind. rc_place_x4, rc_place_ours: the sums over X4's answers and over ours, in any order of the calls.
 * X4's own answer stays where no parent is shared (rc_place_none; it goes into both sums, so a difference shows) and on
 * every thread but the one that runs the steps (rc_place_helper, in no sum): a helper of the walk would read a transform
 * another one is writing. */
static volatile LONG64 rc_place_asked[RC_PLACE_KINDS], rc_place_apart[RC_PLACE_KINDS], rc_place_x4, rc_place_ours;
static volatile LONG64 rc_place_none, rc_place_helper;
/* On in every session; X4MP_SCRIPT_PLACE=0 gives the scripts X4's own answers, still counted (all clients alike). */
static int rc_place_on = 1;
static void rc_place_prepare(void) { /* when the policy group arms, before the load */
    char value[4];
    rc_place_on = !(GetEnvironmentVariableA("X4MP_SCRIPT_PLACE", value, sizeof(value)) == 1 && value[0] == '0');
}
/* The last places asked about, for a desync's report (diagnostics/damage_ring.h): whose script asked, which call, what lay
 * where, X4's answer and ours. Two PCs' rows side by side name the first question or answer that was another one. */
#define RC_PLACES_KEPT 4096u
typedef struct {
    uint64_t step, owner, thing, space;
    unsigned index;
    float asked[3], x4[3], ours[3];
    char script[48];
} rc_place_kept;
static rc_place_kept rc_places_kept[RC_PLACES_KEPT];
static volatile LONG64 rc_places_seen;
static void rc_place_keep(unsigned index, const unsigned char *thing, const unsigned char *space, const float *asked,
                          const float *x4, const float *ours) {
    rc_place_kept *k = &rc_places_kept[(uint64_t)(InterlockedIncrement64(&rc_places_seen) - 1) % RC_PLACES_KEPT];
    const script_rng_frame *f = script_rng_current;
    k->step = stats.issued;
    k->owner = f ? f->id.owner : 0;
    memcpy(&k->thing, thing + 8, 8);
    memcpy(&k->space, space + 8, 8);
    k->index = index;
    memcpy(k->asked, asked, 12);
    memcpy(k->x4, x4, 12);
    memcpy(k->ours, ours, 12);
    memcpy(k->script, f && f->id.name[0] ? f->id.name : "-", f && f->id.name[0] ? sizeof(k->script) - 1 : 2);
    k->script[sizeof(k->script) - 1] = 0;
}
#define RC_PLACE_DEPTH 17u
/* The nearest of `a` and its parents that is `b` or one of its parents; NULL: none, or a parent cannot be read. */
static void *rc_common_parent(void *a, void *b) {
    unsigned char *p = a;
    for (unsigned i = 0; p && i < RC_PLACE_DEPTH; i++) {
        unsigned char *q = b;
        for (unsigned j = 0; q && j < RC_PLACE_DEPTH; j++) {
            if (q == p) {
                return p;
            }
            if (!read_local(q + 0x70, &q, 8)) {
                return NULL;
            }
        }
        if (!read_local(p + 0x70, &p, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static const unsigned char rc_place_kind[RC_PLACE_CALLS] = {0, 0, 0, 1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7};
static void *rc_script_place(unsigned index, void *thing, float *out, void *space, unsigned char flag) {
    const unsigned call = RC_PLACE_CALL + index, kind = rc_place_kind[index];
    InterlockedIncrement64(&rc_stub_calls[call]);
    const rc_traffic_rel_fn native = rc_traffic_rel_native
                                             ? rc_traffic_rel_native
                                             : (rc_traffic_rel_fn)(void *)(X4P(rc_calls[call].target));
    if (!rc_policy || rc_world_gone() || !out || thing == space) {
        return native(thing, out, space, flag);
    }
    /* Not X4's MoveWorker, which runs the steps and their scripts; while the walk of the ships is spread over cores nobody
     * bears that name, the world stands still, and all of them take the one road. */
    if (hud_here() || (ui_thread_move && GetCurrentThreadId() != ui_thread_move)) {
        InterlockedIncrement64(&rc_place_helper);
        return native(thing, out, space, flag);
    }
    void *const common = rc_common_parent(thing, space);
    if (!common) {
        void *const answer = native(thing, out, space, flag);
        const LONG64 sum = (LONG64)rc_place_hash(kind, out);
        InterlockedIncrement64(&rc_place_none);
        InterlockedExchangeAdd64(&rc_place_x4, sum);
        InterlockedExchangeAdd64(&rc_place_ours, sum);
        return answer;
    }
    __declspec(align(16)) float x4[16], ours[16], pose[16];
    const float asked[3] = {out[0], out[1], out[2]};
    memcpy(x4, out, sizeof(x4));
    memcpy(ours, out, sizeof(ours));
    native(thing, x4, space, flag);
    const double now = rc_thread_time();
    if (thing != common) {
        rc_gtr(thing, pose, now, common);
        rc_pose_forward(ours, ours, pose);
    }
    if (space != common) {
        rc_gtr(space, pose, now, common);
        rc_pose_relative(ours, ours, pose);
    }
    memcpy(out, rc_place_on ? ours : x4, sizeof(ours));
    const float dx = x4[0] - ours[0], dy = x4[1] - ours[1], dz = x4[2] - ours[2];
    const int apart = !(dx * dx + dy * dy + dz * dz <= 1.0e-4f);
    InterlockedIncrement64(&rc_place_asked[kind]);
    if (apart) {
        InterlockedIncrement64(&rc_place_apart[kind]);
    }
    InterlockedExchangeAdd64(&rc_place_x4, (LONG64)rc_place_hash(kind, x4));
    InterlockedExchangeAdd64(&rc_place_ours, (LONG64)rc_place_hash(kind, ours));
    if (apart || kind != RC_PLACE_KINDS - 1u) { /* a drop asks about every thing in its zone: only X4's other answers */
        rc_place_keep(index, thing, space, asked, x4, ours);
    }
    return out;
}
#define RC_PLACE_HOOK(i)                                                                 \
    static void *rc_place##i(void *thing, float *out, void *space, unsigned char flag) { \
        return rc_script_place(i##u, thing, out, space, flag);                           \
    }
RC_PLACE_HOOK(0)
RC_PLACE_HOOK(1)
RC_PLACE_HOOK(2)
RC_PLACE_HOOK(3)
RC_PLACE_HOOK(4)
RC_PLACE_HOOK(5)
RC_PLACE_HOOK(6)
RC_PLACE_HOOK(7)
RC_PLACE_HOOK(8)
RC_PLACE_HOOK(9)
RC_PLACE_HOOK(10)
RC_PLACE_HOOK(11)
RC_PLACE_HOOK(12)
RC_PLACE_HOOK(13)
RC_PLACE_HOOK(14)
RC_PLACE_HOOK(15)
RC_PLACE_HOOK(16)
RC_PLACE_HOOK(17)
RC_PLACE_HOOK(18)
RC_PLACE_HOOK(19)
RC_PLACE_HOOK(20)
RC_PLACE_HOOK(21)
RC_PLACE_HOOK(22)
RC_PLACE_HOOK(23)
RC_PLACE_HOOK(24)
RC_PLACE_HOOK(25)
RC_PLACE_HOOK(26)
RC_PLACE_HOOK(27)
RC_PLACE_HOOK(28)
RC_PLACE_HOOK(29)
RC_PLACE_HOOK(30)
RC_PLACE_HOOK(31)
RC_PLACE_HOOK(32)
#endif
