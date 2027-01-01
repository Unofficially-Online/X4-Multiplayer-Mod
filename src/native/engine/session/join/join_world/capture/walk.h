#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the capture's timing and the object walk. Included by session/join/join_world.h only. */

/* ---- The capture's timing ---- */

/* Where the world side table's capture spends its time at the saver's stop: the object walk, its sorts, each
 * section after it. The JOIN status row shows the eight slowest parts in ms (cap_world=). */
#define JCW_MAX 96u
/* in Rust: session/join/join_world/state.rs */
static const char *jcw_name[JCW_MAX];
static uint64_t jcw_us[JCW_MAX];
static unsigned jcw_n;
static LARGE_INTEGER jcw_last;
/* in Rust: session/join/join_world/capture/pool.rs */
static void jcw_begin(void) {
    jcw_n = 0;
    QueryPerformanceCounter(&jcw_last);
}
static void jcw_mark(const char *name) {
    LARGE_INTEGER now, f;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    if (jcw_n < JCW_MAX && f.QuadPart) {
        jcw_name[jcw_n] = name;
        jcw_us[jcw_n] = (uint64_t)((now.QuadPart - jcw_last.QuadPart) * 1000000 / f.QuadPart);
        ++jcw_n;
    }
    jcw_last = now;
}
/* the C twin's only */
#define JCW_MARK(n) jcw_mark(#n)
/* in Rust: session/join/join_world/status_write.rs */
static void jcw_text(char *out, size_t cap) {
    unsigned used[JCW_MAX] = {0};
    size_t at = 0;
    out[0] = 0;
    for (unsigned k = 0; k < 8 && k < jcw_n; k++) {
        unsigned best = JCW_MAX;
        for (unsigned i = 0; i < jcw_n; i++) {
            if (!used[i] && (best == JCW_MAX || jcw_us[i] > jcw_us[best])) {
                best = i;
            }
        }
        if (best == JCW_MAX) {
            break;
        }
        used[best] = 1;
        int n = snprintf(out + at, cap - at, "%s%s:%llu", k ? "," : "", jcw_name[best],
                         (unsigned long long)(jcw_us[best] / 1000));
        if (n < 0 || (size_t)n >= cap - at) {
            break;
        }
        at += (size_t)n;
    }
    if (!at) {
        snprintf(out, cap, "-");
    }
}

/* ---- The object walk ---- */

/* in Rust: session/join/join_world/state.rs */
/* BUPD's class test per vtable, once a capture: the test hashes the class stub, and once per object it took a
 * good part of the walk's time on a late game. The main thread's walk only. */
static join_bupd_seen_rec join_bupd_seen[512];
static unsigned join_bupd_seen_n;
/* in Rust: session/join/join_world/capture/walk.rs */
static int join_bupd_class_once(uintptr_t vtable) {
    for (unsigned i = 0; i < join_bupd_seen_n; i++) {
        if (join_bupd_seen[i].vtable == vtable) {
#ifdef JW_PLANT_WKBUILD
            return !join_bupd_seen[i].bupd;
#else
            return join_bupd_seen[i].bupd;
#endif
        }
    }
    const int bupd = join_bupd_class(vtable);
    if (join_bupd_seen_n < 512u) {
        join_bupd_seen[join_bupd_seen_n].vtable = vtable;
        join_bupd_seen[join_bupd_seen_n++].bupd = bupd;
    }
    return bupd;
}
static int join_world_walk_only; /* capture/pool.h */
/* The object walk and the sorts of what it found (the main thread, beside the workers' sections). */
static int join_capture_objects(join_tables *t, double now) {
    join_agtt_capn = 0;
    join_ares_capn = 0;
    join_undk_capn = 0;
    join_agcb_capn = 0;
    join_pbnk_capn = 0;
    join_pcsv_capn = 0;
    join_bupd_seen_n = 0;
    uint32_t ntcap = 0, bupdcap = 0, bodycap = 0, hcap = 0, pcap = 0, scap = 0, ncap = 0, acap = 0, gcap = 0,
             fcap = 0, lcap = 0, agcap = 0, rcap = 0, pacap = 0, dcap = 0, stcap = 0, stpcap = 0, socap = 0;
    join_t1_reset();
    join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
    join_solver_dormant = 0;
    join_cap.solver_over = 0;
    join_cap.solver_mapped = 0;
    join_cap.solver_unknown = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        const join_id_rec *id = &t->ids[i];
        unsigned char *object = join_object(id->runtime);
        uintptr_t vtable = 0;
        if (!object) {
            continue;
        }
        if (!join_read(object, &vtable, 8)) {
            return join_note("object,id=%llx", (unsigned long long)id->portable);
        }
        if (vtable == (uintptr_t)(X4P(JOIN_REGION_VTABLE)) &&
            !join_capture_region(t, object, id->portable, &gcap)) {
            return 0;
        }
        unsigned classes = world_class_flags(vtable);
        if (classes & 0x80000000u) {
            continue;
        }
        if (join_bupd_class_once(vtable)) { /* BUPD: its last build update */
            join_bupd_rec u = {id->portable, 0};
            if (!join_read(object + JOIN_BUPD_FIELD, &u.last, 8)) {
                return join_note("bupd,id=%llx", (unsigned long long)id->portable);
            }
            if (!JOIN_PUSH(t->bupd, t->nbupd, bupdcap, u)) {
                return join_note("memory");
            }
        }
        /* ATTN: every present object of a known class; the census's timing domain reads every one's level */
        {
            join_attn_rec a;
            memset(&a, 0, sizeof(a));
            a.portable = id->portable;
            if (!join_read(object + JOIN_ATTENTION, &a.level, 4) ||
                ((classes & 4u) && !join_read(object + JOIN_ATTENTION_DUE, &a.due, 8))) {
                return join_note("attention,id=%llx", (unsigned long long)id->portable);
            }
            if (classes & 4u) {
#ifndef JW_PLANT_WKATTN
                a.flags |= JOIN_ATTN_DUE;
#endif
            }
            if (join_attn_states_on && join_attn_settled(object, a.level)) {
                a.flags |= JOIN_ATTN_SETTLED;
            }
            if (!JOIN_PUSH(t->attn, t->nattn, acap, a)) {
                return join_note("memory");
            }
        }
        if (classes & 1u) {
            join_health_rec h;
            memset(&h, 0, sizeof(h));
            h.portable = id->portable;
            unsigned char *group;
            int full;
            if (!join_read(object + JOIN_HULL, &h.hull, 8)) {
                return join_note("hull,id=%llx", (unsigned long long)id->portable);
            }
            if (!join_shield_read(object, &group, &h.value, &h.changed, &h.maximum, &h.count, &now, &full)) {
                return join_note("shield,id=%llx", (unsigned long long)id->portable);
            }
            h.flags = (group ? JOIN_HEALTH_SHIELD : 0u) | (full ? JOIN_HEALTH_FULL : 0u);
#ifdef JW_PLANT_WKHEALTH
            h.flags ^= JOIN_HEALTH_FULL;
#endif
            if (!JOIN_PUSH(t->health, t->nhealth, hcap, h)) {
                return join_note("memory");
            }
            if (!join_capture_body(t, object, id->portable, &bodycap)) {
                return 0;
            }
            if (group) {
                join_shield_rec r;
                memset(&r, 0, sizeof(r));
                r.portable = id->portable;
                if (!join_shield_params(group, &r)) {
                    return join_note("shield_params,id=%llx", (unsigned long long)id->portable);
                }
                if (!JOIN_PUSH(t->shield, t->nshield, scap, r)) {
                    return join_note("memory");
                }
            }
        }
        if (classes & 2u) {
            unsigned char *controller = NULL;
            if (!join_read(object + JOIN_CONTROLLER, &controller, 8)) {
                return join_note("controller,id=%llx", (unsigned long long)id->portable);
            }
            if (!controller) {
                continue;
            }
            if (join_world_walk_only) { /* a turn, a put */
                controller = join_mover(controller);
            }
            join_pose_rec p;
            memset(&p, 0, sizeof(p));
            p.portable = id->portable;
            int form = join_pose_form(controller, &p.kind);
            if (form < 0) {
                return join_note("controller_vtable,id=%llx", (unsigned long long)id->portable);
            }
            if (p.kind == JOIN_NAV_VTABLE) {
                join_nav_rec r;
                join_navt_rec tr;
                if (!join_nav_capture(object, controller, id->runtime, id->portable, &r, &tr)) {
                    return 0;
                }
                if (!JOIN_PUSH(t->nav, t->nnav, ncap, r) || !JOIN_PUSH(t->navt, t->nnavt, ntcap, tr)) {
                    return join_note("memory");
                }
                if (!join_capture_flight(t, controller, id->runtime, id->portable, &fcap, &lcap, &agcap,
                                         &rcap, &pacap, &stcap, &stpcap, &socap)) {
                    return 0; /* versions 5..10 */
                }
                if (!join_capture_agcb(t, controller, id->portable)) {
                    return 0; /* AGCB: a nav ship's Agent block too (native_gate_join_agcb_nav) */
                }
                continue;
            }
            /* A pilot slot ship (X4's PlayerController or a slot's copy): its Agent's sections as a nav
             * ship's, then its pose as before. */
            if (p.kind == PSLOT_VTABLE &&
                !join_capture_flight(t, controller, id->runtime, id->portable, &fcap, &lcap, &agcap, &rcap,
                                     &pacap, &stcap, &stpcap, &socap)) {
                return 0;
            }
            if (p.kind == PSLOT_VTABLE) { /* PBNK: its Agent's pathing state banks by role */
                unsigned char *agent = NULL;
                unsigned read = 0, write = 0;
                if (join_read(controller + 0x40, &agent, 8) && agent && join_param_selectors(&read, &write)) {
                    join_pbnk_rec *r = calloc(1, sizeof(*r));
                    int ok = r != NULL;
                    if (r) {
                        r->portable = id->portable;
                    }
                    for (unsigned role = 0; ok && role < 2; role++) {
#ifdef JW_PLANT_WKBANK
                        const unsigned bp = role ? read : write;
#else
                        const unsigned bp = role ? write : read;
#endif
                        unsigned char bank[WORLD_NAV_BANK_BYTES];
                        uint64_t pend[2];
                        if (!join_read(agent + 0xad0 + (size_t)bp * WORLD_NAV_BANK_BYTES, bank,
                                       sizeof(bank)) ||
                            !join_read(agent + 0xed0 + 16u * bp, pend, 16)) {
                            ok = 0;
                            break;
                        }
                        join_nav_bank *b = &r->bank[role];
                        uint64_t refs[2];
                        memcpy(refs, bank + 0xb0, 16);
                        for (unsigned v = 0; v < 6; v++) {
                            memcpy(b->xyz + 3 * v, bank + 16 * v, 12);
                        }
                        for (unsigned k = 0; k < 2; k++) {
                            b->ref[k] = refs[k] ? join_nav_key(refs[k]) : 0;
                            if (refs[k] && !b->ref[k]) {
                                r->flags |= 1u << (3 * role + k);
                            }
                        }
                        memcpy(&b->eta, bank + 0x150, 8);
                        memcpy(&b->mode, bank + 0xcc, 4);
                        b->arrived = bank[0x159];
                        b->notified = bank[0x15a];
                        b->layer = bank[0x15b];
                        b->pending_ref = pend[0] ? join_nav_key(pend[0]) : 0;
                        b->pending_count = pend[1];
#ifdef JW_PLANT_WKPEND
                        b->pending_count = 0;
#endif
                        b->pending_state = (uint8_t)(!pend[0]         ? WORLD_NAV_NULL
                                                     : b->pending_ref ? WORLD_NAV_SAVED
                                                                      : WORLD_NAV_UNKNOWN);
                        if (b->pending_state == WORLD_NAV_UNKNOWN) {
                            r->flags |= 1u << (3 * role + 2);
                        }
                        for (unsigned v = 0; v < JOIN_NAVT_VECTORS; v++) {
                            memcpy(r->tail[role] + 3 * v, bank + JOIN_NAVT_FROM + 16 * v, 12);
                        }
                    }
                    if (ok && !JOIN_PUSH(t->pbnk, t->npbnk, join_pbnk_capn, *r)) {
                        free(r);
                        return join_note("memory");
                    }
                    free(r);
                }
            }
            if (p.kind == PSLOT_VTABLE && !join_capture_pcsv(t, controller, id->portable)) {
                return 0; /* PCSV: its own motion solver */
            }
            if (p.kind == PSLOT_VTABLE && !join_capture_agcb(t, controller, id->portable)) {
                return 0; /* AGCB: its Agent's command and probe block */
            }
            if (join_dock_kind(p.kind)) { /* version 8: a ship docking or undocking */
                join_dock_rec d;
                memset(&d, 0, sizeof(d));
                d.portable = id->portable;
                if (!join_dock_read(controller, object, p.kind, &d)) {
                    return join_note("dock,id=%llx", (unsigned long long)id->portable);
                }
                if (!JOIN_PUSH(t->dock, t->ndock, dcap, d)) {
                    return join_note("memory");
                }
                continue;
            }
            if (!form) {
                continue;
            }
            p.form = (uint32_t)form;
            if (!join_pose_lanes(controller, p.form, p.xyz)) {
                return join_note("pose,id=%llx", (unsigned long long)id->portable);
            }
            if (!JOIN_PUSH(t->pose, t->npose, pcap, p)) {
                return join_note("memory");
            }
        }
    }
    JCW_MARK(objects);
    if (t->nhealth) {
        qsort(t->health, t->nhealth, sizeof(*t->health), join_health_cmp);
    }
    if (!join_body_sort(t)) {
        return 0;
    }
    if (t->nbupd) {
        qsort(t->bupd, t->nbupd, sizeof(*t->bupd), join_bupd_cmp);
    }
    if (t->nnavt > 1) {
        qsort(t->navt, t->nnavt, sizeof(*t->navt), join_navt_cmp);
    }
    for (uint32_t i = 1; i < t->nnavt; i++) {
        if (t->navt[i].portable == t->navt[i - 1].portable) {
            return join_note("navt_duplicate,id=%llx", (unsigned long long)t->navt[i].portable);
        }
    }
    for (uint32_t i = 1; i < t->nbupd; i++) {
        if (t->bupd[i].portable == t->bupd[i - 1].portable) {
            return join_note("bupd_duplicate,id=%llx", (unsigned long long)t->bupd[i].portable);
        }
    }
    if (t->npose) {
        qsort(t->pose, t->npose, sizeof(*t->pose), join_pose_cmp);
    }
    if (t->nshield) {
        qsort(t->shield, t->nshield, sizeof(*t->shield), join_shield_cmp);
    }
    if (t->nnav) {
        qsort(t->nav, t->nnav, sizeof(*t->nav), join_nav_cmp);
    }
#ifndef JW_PLANT_WKSORT
    if (t->nattn) {
        qsort(t->attn, t->nattn, sizeof(*t->attn), join_attn_cmp);
    }
#endif
    for (uint32_t i = 1; i < t->nhealth; i++) {
        if (t->health[i].portable == t->health[i - 1].portable) {
            return join_note("health_duplicate,id=%llx", (unsigned long long)t->health[i].portable);
        }
    }
    for (uint32_t i = 1; i < t->npose; i++) {
        if (t->pose[i].portable == t->pose[i - 1].portable) {
            return join_note("pose_duplicate,id=%llx", (unsigned long long)t->pose[i].portable);
        }
    }
    for (uint32_t i = 1; i < t->nnav; i++) {
        if (t->nav[i].portable == t->nav[i - 1].portable) {
            return join_note("nav_duplicate,id=%llx", (unsigned long long)t->nav[i].portable);
        }
    }
#ifndef JW_PLANT_WKDUP
    for (uint32_t i = 1; i < t->nattn; i++) {
        if (t->attn[i].portable == t->attn[i - 1].portable) {
            return join_note("attn_duplicate,id=%llx", (unsigned long long)t->attn[i].portable);
        }
    }
#endif
    if (t->nregion) {
        qsort(t->region, t->nregion, sizeof(*t->region), join_region_cmp);
    }
    for (uint32_t i = 1; i < t->nregion; i++) {
        if (!join_region_cmp(&t->region[i], &t->region[i - 1])) {
            return join_note("region_duplicate,id=%llx,field=%u", (unsigned long long)t->region[i].region,
                             t->region[i].field);
        }
    }
    if (t->nflight) {
        qsort(t->flight, t->nflight, sizeof(*t->flight), join_flight_cmp);
    }
    if (t->nspline) {
        qsort(t->spline, t->nspline, sizeof(*t->spline), join_spline_cmp);
    }
    for (uint32_t i = 1; i < t->nflight; i++) {
        if (t->flight[i].portable == t->flight[i - 1].portable) {
            return join_note("flight_duplicate,id=%llx", (unsigned long long)t->flight[i].portable);
        }
    }
    if (t->nagent) {
        /* pushed with FLIGHT: the same portable IDs */
        qsort(t->agent, t->nagent, sizeof(*t->agent), join_agent_cmp);
    }
    if (t->nagcb > 1) {
        qsort(t->agcb, t->nagcb, sizeof(*t->agcb), join_agcb_cmp);
    }
    if (t->npbnk > 1) {
        qsort(t->pbnk, t->npbnk, sizeof(*t->pbnk), join_pbnk_cmp);
    }
    if (t->nares > 1) {
        qsort(t->ares, t->nares, sizeof(*t->ares), join_ares_cmp);
    }
    if (t->nundk > 1) {
        /* pushed with AGTT: unique portable IDs */
        qsort(t->undk, t->nundk, sizeof(*t->undk), join_undk_cmp);
    }
    if (t->nagtt) {
        /* pushed with AGENT: the same portable IDs; unsorted, the driver's reader once refused the package */
        qsort(t->agtt, t->nagtt, sizeof(*t->agtt), join_agtt_cmp);
    }
    if (t->nroute) {
        /* each Agent's head and points, keys unique */
        qsort(t->route, t->nroute, sizeof(*t->route), join_route_cmp);
    }
    if (t->nparam) {
        /* pushed with AGENT: the same portable IDs */
        qsort(t->param, t->nparam, sizeof(*t->param), join_param_cmp);
    }
    if (t->ndock) {
        qsort(t->dock, t->ndock, sizeof(*t->dock), join_dock_cmp);
    }
    for (uint32_t i = 1; i < t->ndock; i++) {
        if (t->dock[i].portable == t->dock[i - 1].portable) {
            return join_note("dock_duplicate,id=%llx", (unsigned long long)t->dock[i].portable);
        }
    }
    if (t->nsteer) {
        /* pushed with FLIGHT: the same portable IDs */
        qsort(t->steer, t->nsteer, sizeof(*t->steer), join_steer_cmp);
    }
    if (t->nsteerpt) {
        /* (portable, index): kind and list constant */
        qsort(t->steerpt, t->nsteerpt, sizeof(*t->steerpt), join_route_cmp);
    }
    if (t->nsolver) {
        qsort(t->solver, t->nsolver, sizeof(*t->solver), join_solver_cmp);
    }
    JCW_MARK(sorts);
    return 1;
}
#endif
