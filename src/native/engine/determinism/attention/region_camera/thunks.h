/* Region camera, part: the policy thunks (rc_pick and its bytes) and rc_ancestor. */
#ifndef X4MP_RUST_REGION_CAMERA /* this part's C; Rust: src/native/rust/engine */

/* X4 lays a super highway's frame (+0x560) at the end its player is at, and that highway lies in no sector: view point 1
 * answers. Where one PC works a sector out for all (perf/sector_owner, the rule 'near'), view point 1 is each PC's own player:
 * perf/sector_owner/highways.rs shows X4 a world whose player is in the same sector on every PC; NULL, and X4's own stands. */
#define RC_HIGHWAY_PLAYER 0x5f4a85u /* Highway's Move (0x5f4a40) reads its world for the player */
#ifdef X4_RUST_BRIDGE
extern void *x4sown_highway_world(void *highway);
#else
static void *test_rc_highway, *test_rc_highway_world; /* tests: the highway that is shown one, and which */
static void *x4sown_highway_world(void *highway) {
    return highway && highway == test_rc_highway ? test_rc_highway_world : NULL;
}
#endif

/* Reached from a policy thunk: the value the site's load would read, for the object's viewpoint. */
static void *rc_pick(void *object, uint64_t site) {
    InterlockedIncrement64(&rc_picks);
    if (site >= RC_SITES || !rc_page) {
        return NULL;
    }
    const int k = rc_object_k(object, rc_sites[site].object);
    if (k) {
        InterlockedIncrement64(&rc_picks_two);
    }
    InterlockedIncrement64(&rc_site_picks[site]);
    if (rc_pick_rows_ticks) {
        rc_pick_note((uint32_t)site, object, rc_sites[site].object, k);
    }
    if (rc_sites[site].rva == RC_HIGHWAY_PLAYER) {
        void *world = x4sown_highway_world(object);
        if (world) {
            return world;
        }
    }
    if (rc_sites[site].slot == RC_SLOT_UNIVERSE) {
        return rc_page + rc_k_shadow[k];
    }
    return rc_page + rc_k_manager[k];
}
/* The thunk of a policy site (entered by the site's call, rsp = 8 mod 16): saves
 * rax..r11, flags and xmm0..xmm5, calls rc_pick(object, site) and puts the result
 * into the slot of the load's register, so the pops leave only that register changed. */
static unsigned rc_thunk_bytes(unsigned site, unsigned char *p) {
    static const unsigned char head[] = {0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53,
                                         0x9c, 0x48, 0x81, 0xec, 0x88, 0,    0,    0,    0xf3, 0x0f, 0x7f,
                                         0x44, 0x24, 0x20, 0xf3, 0x0f, 0x7f, 0x4c, 0x24, 0x30, 0xf3, 0x0f,
                                         0x7f, 0x54, 0x24, 0x40, 0xf3, 0x0f, 0x7f, 0x5c, 0x24, 0x50, 0xf3,
                                         0x0f, 0x7f, 0x64, 0x24, 0x60, 0xf3, 0x0f, 0x7f, 0x6c, 0x24, 0x70};
    static const unsigned char tail[] = {
            0xf3, 0x0f, 0x6f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x6f, 0x4c, 0x24, 0x30, 0xf3, 0x0f,
            0x6f, 0x54, 0x24, 0x40, 0xf3, 0x0f, 0x6f, 0x5c, 0x24, 0x50, 0xf3, 0x0f, 0x6f, 0x64,
            0x24, 0x60, 0xf3, 0x0f, 0x6f, 0x6c, 0x24, 0x70, 0x48, 0x81, 0xc4, 0x88, 0,    0,
            0,    0x9d, 0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58, 0xc3};
    const rc_site_t *s = &rc_sites[site];
    unsigned n = 0;
    const unsigned reg =
            ((s->prefix[2] >> 3) & 7u) | (s->prefix[0] & 4u ? 8u : 0u); /* ModRM.reg with REX.R */
    const uint32_t slot = reg == 0 ? 0xc0u : reg == 1 ? 0xb8u : reg == 2 ? 0xb0u : reg == 8 ? 0xa8u : 0u;
    if (!slot || !s->object) {
        return 0;
    }
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    if (s->object == RC_OBJ_RDI) {
        p[n] = 0x48;
        p[n + 1] = 0x89;
        p[n + 2] = 0xf9;
    } else {
        p[n] = 0x4c;
        p[n + 1] = 0x89;
        p[n + 2] = 0xe1;
    } /* mov rcx, rdi / r12 */
    n += 3;
    p[n++] = 0xba;
    uint32_t index = site;
    memcpy(p + n, &index, 4);
    n += 4; /* mov edx, site */
    p[n++] = 0x48;
    p[n++] = 0xb8;
    void *fn = (void *)rc_pick;
    memcpy(p + n, &fn, 8);
    n += 8; /* mov rax, rc_pick */
    p[n++] = 0xff;
    p[n++] = 0xd0; /* call rax */
    p[n++] = 0x48;
    p[n++] = 0x89;
    p[n++] = 0x84;
    p[n++] = 0x24;
    memcpy(p + n, &slot, 4);
    n += 4; /* mov [rsp+slot], rax */
    memcpy(p + n, tail, sizeof(tail));
    n += sizeof(tail);
    return n;
}
/* The first of object and its ancestors (+0x70) of the class, through the vtable's class test, read-only
 * otherwise. */
static void *rc_ancestor(void *object, int klass) {
    unsigned char *p = object;
    for (unsigned depth = 0; p && depth < 17; depth++) {
        void **vtable = NULL;
        rc_is_class_fn is_class = NULL;
        if (!read_local(p, &vtable, 8) || !vtable ||
            !read_local((unsigned char *)vtable + 0x11e8, &is_class, 8) || !is_class) {
            return NULL;
        }
        if (is_class(p, klass)) {
            return p;
        }
        if (!read_local(p + 0x70, &p, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* The state a written site of ours must be in: the thunk form under the policy, else the page slot. */
static int rc_site_ours(unsigned i) {
    return rc_policy && rc_sites[i].object ? 2 : 1;
}
#endif
