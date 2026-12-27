/* Pilot eye, part: the live pose, scope entry and exit, the HUD's anchor scene. */

/* ---- The live pose ---- */

/* The live pose: X4's own answer, then D, only for the presented controller in the scope. */
static void peye_pose(void *self, float *out, double time, unsigned char overwrite) {
    if (!(time >= 0.0) || self != (void *)peye_ctl || !peye_live ||
        !InterlockedCompareExchange(&pres_open, 0, 0)) {
        peye_fpc_pose(self, out, time, overwrite);
        return;
    }
    __attribute__((aligned(16))) float local[16];
    if (peye_walk_fpc) {
        peye_fpc_pose(peye_walk_fpc, local, time, 1); /* slot k on foot: its own pose in its room */
    } else {
        peye_fpc_pose(self, local, time, 1);
        peye_apply(local, local);
    }
    if (overwrite) {
        memcpy(out, local, sizeof(local));
    } else {
        float r[16];
        peye_compose(out, local, r);
        memcpy(out, r, sizeof(r));
    }
    InterlockedIncrement64(&peye_poses);
}

/* ---- Scope entry and exit ---- */

/* In pres_enter, after the identity: both poses of the canonical player p1 (view = its cache entry of this bank).
 * A walking slot's pose is its own in the room it is in now, the scope's parent, so a walk keeps its
 * eye through a room move (counted eye_walk=rooms). A walker that stopped since the tick's update gets
 * none (counted stale). Slot 1's room is asked only for D, which is made of both seats: slot k's own seat
 * is the same wherever slot 1 went in this tick. */
static volatile LONG64 peye_walk_rooms, peye_walk_stale;
static void peye_enter(unsigned char *p1, unsigned char *view, unsigned bank, const pslot_slot *s,
                       unsigned char *room1) {
    peye_live = peye_published = 0;
    if (!peye_on || !peye_vt_ready || bank > 1 || peye_key[2] != s->ship) {
        return;
    }
    if (peye_walk_fpc) {
        if (pfslot_walking_fpc(pres_slot) != peye_walk_fpc) {
            InterlockedIncrement64(&peye_walk_stale);
            return;
        }
        if (peye_key[1] != room1 || peye_key[3] != pslot_at(s)) {
            InterlockedIncrement64(&peye_walk_rooms);
        }
    } else if ((!peye_seat_mode && peye_key[1] != room1) || peye_key[3] != pslot_at(s)) {
        return;
    }
    unsigned char *ctl = NULL;
    void *vt = NULL;
    if (read_local(p1 + PEYE_MOVEMENT, &ctl, 8) && ctl && read_local(ctl, &vt, 8)) {
        if (vt == (void *)peye_fpc_stock) {
            peye_ctl = ctl;
            if (InterlockedCompareExchangePointer((void *volatile *)ctl, &peye_vt[1], vt) == vt) {
                peye_live = 1;
            }
        } else if (vt != (void *)&peye_vt[1]) {
            InterlockedIncrement64(&peye_other);
            peye_other_vtable = (unsigned)(X4R((uintptr_t)vt));
        }
    }
    /* Both poses or neither: the camera (live) and the HUD's anchor (published) must agree. */
    if (!peye_live) {
        return;
    }
    unsigned char *volatile *at = (unsigned char *volatile *)(view + PEYE_VIEW_BLOCK);
    unsigned char *published = *at;
    __attribute__((aligned(16))) float pose[16];
    if (published) {
        memcpy(pose, published, sizeof(pose));
    } else {
        peye_identity(pose);
    }
    double now = 0;
    if (peye_walk_fpc && pnat_fn.time(&now)) {
        peye_fpc_pose(peye_walk_fpc, peye_block[bank], now, 1);
    } else {
        peye_apply(pose, peye_block[bank]);
    }
    peye_block_at = at;
    peye_block_saved = published;
    peye_bank = bank;
    *at = (unsigned char *)peye_block[bank];
    peye_published = 1;
    InterlockedIncrement64(&peye_scopes);
}
/* In pres_enter, right after peye_enter: the published pose of the OTHER view bank, which the frame thread's
 * readers use between two swaps (the HUD's camera rotation among them). Built the same way; its own pointer
 * goes back at the exit. */
static void peye_enter_main(unsigned char *view, unsigned bank) {
    peye_main_published = 0;
    if (!peye_published || !view || bank > 1 || bank == peye_bank) {
        return;
    }
    unsigned char *volatile *at = (unsigned char *volatile *)(view + PEYE_VIEW_BLOCK);
    unsigned char *published = *at;
    __attribute__((aligned(16))) float pose[16];
    if (published) {
        memcpy(pose, published, sizeof(pose));
    } else {
        peye_identity(pose);
    }
    double now = 0;
    if (peye_walk_fpc && pnat_fn.time(&now)) {
        peye_fpc_pose(peye_walk_fpc, peye_block[bank], now, 1);
    } else {
        peye_apply(pose, peye_block[bank]);
    }
    peye_main_at = at;
    peye_main_saved = published;
    peye_main_bank = bank;
    *at = (unsigned char *)peye_block[bank];
    peye_main_published = 1;
    InterlockedIncrement64(&peye_main_scopes);
}
/* ---- The HUD's anchor scene ---- */

/* The HUD hangs on the camera's anchor scene, which answers the inverse of the head movement. With a
 * pose held at a seat or at slot k's own walk, the scene's published pose in both banks is the
 * identity, as at rest (the w lanes kept). The engine's pointers go back at the exit. The D pose keeps
 * X4's scene. Counted eye_anchor=. */
static __attribute__((aligned(16))) float peye_anchor_block[2][16];
static unsigned char *peye_anchor_saved[2], *volatile *peye_anchor_at[2];
static unsigned peye_anchor_published; /* bit per bank */
static volatile LONG64 peye_anchor_scopes;
static void peye_anchor_enter(unsigned char *p1, unsigned char *camera) {
    unsigned char *scene = NULL, *parent = NULL, *ctl = NULL;
    void *vt = NULL;
    peye_anchor_published = 0;
    if (!peye_published || !(peye_seat_mode || peye_walk_fpc) || !camera ||
        !read_local(camera + PEYE_CAMERA_ANCHOR, &scene, 8) || !scene ||
        !read_local(scene + PRES_PARENT, &parent, 8) || parent != p1 ||
        !read_local(scene + PEYE_MOVEMENT, &ctl, 8) || !ctl || !read_local(ctl, &vt, 8) ||
        vt != (void *)(X4B(pnat_base, PEYE_UI_ANCHOR_VTABLE))) {
        return;
    }
    for (unsigned bank = 0; bank < 2; bank++) {
        unsigned char *volatile *at = (unsigned char *volatile *)(scene + PRES_VIEW_CACHE +
                                                                  bank * PRES_VIEW_STRIDE + PEYE_VIEW_BLOCK);
        unsigned char *published = *at;
        float pose[16];
        if (!published || !read_local(published, pose, sizeof(pose))) {
            continue; /* none: the identity already */
        }
        peye_identity(peye_anchor_block[bank]);
        for (unsigned i = 0; i < 4; i++) {
            peye_anchor_block[bank][4 * i + 3] = pose[4 * i + 3];
        }
        peye_anchor_at[bank] = at;
        peye_anchor_saved[bank] = published;
        *at = (unsigned char *)peye_anchor_block[bank];
        peye_anchor_published |= 1u << bank;
    }
    if (peye_anchor_published) {
        InterlockedIncrement64(&peye_anchor_scopes);
    }
}
static void peye_anchor_leave(void) {
    for (unsigned bank = 0; bank < 2; bank++) {
        if (peye_anchor_published >> bank & 1u) {
            if (*peye_anchor_at[bank] == (unsigned char *)peye_anchor_block[bank]) {
                *peye_anchor_at[bank] = peye_anchor_saved[bank];
            } else {
                InterlockedIncrement64(&peye_lost);
            }
        }
    }
    peye_anchor_published = 0;
}
/* In pres_leave, before the identity goes back: every pointer back, the last swapped first. */
static void peye_leave(void) {
    peye_anchor_leave();
    if (peye_main_published) {
        if (*peye_main_at == (unsigned char *)peye_block[peye_main_bank]) {
            *peye_main_at = peye_main_saved;
        } else {
            InterlockedIncrement64(&peye_lost);
        }
        peye_main_published = 0;
    }
    if (peye_published) {
        if (*peye_block_at == (unsigned char *)peye_block[peye_bank]) {
            *peye_block_at = peye_block_saved;
        } else {
            InterlockedIncrement64(&peye_lost);
        }
        peye_published = 0;
    }
    if (peye_live) {
        peye_live = 0;
        if (InterlockedCompareExchangePointer((void *volatile *)peye_ctl, (void *)peye_fpc_stock,
                                              &peye_vt[1]) != (void *)&peye_vt[1]) {
            InterlockedIncrement64(&peye_lost);
        }
    }
}
