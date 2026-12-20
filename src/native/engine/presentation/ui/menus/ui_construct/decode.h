/* UI construct, part: the record at the apply: the arena, the loadouts and the plan decoded into
 * uicons_rx_plan (run) or only walked (check). */

/* ---- The record at the apply ---- */

/* The decoded plan's base, for the rows. */
static uint64_t uicons_rx_base(void) {
    return uicons_rx_plan.base;
}
/* n zeroed bytes of the arena at the run; the check pass only walks. */
static void *uicons_alloc(uibuild_reader *r, size_t n) {
    size_t need = (n + 15) & ~(size_t)15;
    if (r->why) {
        return NULL;
    }
    if (!r->run) {
        return uicons_arena; /* the check pass only walks */
    }
    if (need > sizeof(uicons_arena) - uicons_arena_used) {
        r->why = "arena";
        return NULL;
    }
    void *p = uicons_arena + uicons_arena_used;
    uicons_arena_used += (unsigned)need;
    memset(p, 0, n);
    return p;
}
/* A loadout's macro and group arrays, its whole loadout. */
static uicons_macro1 *uicons_gmacro1(uibuild_reader *r, uint32_t *count) {
    unsigned n = uibuild_g16(r);
    uicons_macro1 *a = n ? uicons_alloc(r, sizeof(*a) * n) : NULL;
    *count = n;
    if (n > UIBUILD_ARRAY_MAX && !r->why) {
        r->why = "array";
    }
    for (unsigned i = 0; i < n && !r->why; i++) {
        uicons_macro1 e;
        memset(&e, 0, sizeof(e));
        e.macro = uibuild_gstring(r, 1);
        e.type = uibuild_gstring(r, 1);
        e.slot = uibuild_g32(r);
        e.optional = (unsigned char)uibuild_g8(r);
        if (r->run && a) {
            a[i] = e;
        }
    }
    return r->run ? a : NULL;
}
static uicons_group1 *uicons_ggroup1(uibuild_reader *r, uint32_t *count) {
    unsigned n = uibuild_g16(r);
    uicons_group1 *a = n ? uicons_alloc(r, sizeof(*a) * n) : NULL;
    *count = n;
    if (n > UIBUILD_ARRAY_MAX && !r->why) {
        r->why = "array";
    }
    for (unsigned i = 0; i < n && !r->why; i++) {
        uicons_group1 e;
        memset(&e, 0, sizeof(e));
        e.macro = uibuild_gstring(r, 1);
        e.path = uibuild_gstring(r, 1);
        e.group = uibuild_gstring(r, 1);
        e.count = uibuild_g32(r);
        e.optional = (unsigned char)uibuild_g8(r);
        if (r->run && a) {
            a[i] = e;
        }
    }
    return r->run ? a : NULL;
}
static uicons_loadout1 *uicons_gloadout(uibuild_reader *r) {
    uicons_loadout1 *l = uicons_alloc(r, sizeof(*l)), t;
    memset(&t, 0, sizeof(t));
    t.weapons = uicons_gmacro1(r, &t.nweapons);
    t.turrets = uicons_gmacro1(r, &t.nturrets);
    t.shields = uicons_gmacro1(r, &t.nshields);
    t.engines = uicons_gmacro1(r, &t.nengines);
    t.turretgroups = uicons_ggroup1(r, &t.nturretgroups);
    t.shieldgroups = uicons_ggroup1(r, &t.nshieldgroups);
    t.ammo = uibuild_gammo(r, &t.nammo);
    t.units = uibuild_gammo(r, &t.nunits); /* from the batch arena (reset per record) */
    t.nsoftware = uibuild_g16(r);
    t.software = t.nsoftware ? uicons_alloc(r, sizeof(uibuild_software) * t.nsoftware) : NULL;
    if (t.nsoftware > UIBUILD_ARRAY_MAX && !r->why) {
        r->why = "array";
    }
    for (unsigned e = 0; e < t.nsoftware && !r->why; e++) {
        const char *ware = uibuild_gstring(r, 1);
        if (r->run && t.software) {
            t.software[e].ware = ware;
        }
    }
    t.thruster.macro = uibuild_gstring(r, 1);
    t.thruster.optional = (unsigned char)uibuild_g8(r);
    if (!r->run) {
        return NULL;
    }
    if (l) {
        *l = t;
    }
    return l;
}
/* Entry i of a version 1 record into e. */
static void uicons_gentry1(uibuild_reader *r, unsigned i, uicons_entry *e) {
    e->id = uibuild_g64(r);
    e->macro = uibuild_gstring(r, 0);
    e->conn = uibuild_gstring(r, 1);
    e->pred = uibuild_g16(r);
    e->pred_conn = uibuild_gstring(r, 1);
    if (e->pred != UICONS_NONE && e->pred >= i && !r->why) {
        r->why = "order";
    }
    if (e->pred == UICONS_NONE && e->pred_conn && !r->why) {
        r->why = "order";
    }
    unsigned mask = uibuild_g16(r);
    for (unsigned k = 0; k < 16; k++) {
        e->transform[k] = (mask >> k) & 1u ? uibuild_g32(r) : 0;
    }
    e->flags = (unsigned char)uibuild_g8(r);
    if (e->flags > 15 && !r->why) {
        r->why = "flags";
    }
    if (e->flags & UICONS_F_LOADOUT) {
        e->loadout = uicons_gloadout(r);
    }
}
/* A number as 7-bit groups (version 2); "varint" past limit or past 64 bits. */
static uint64_t uicons_gvarint(uibuild_reader *r, uint64_t limit) {
    uint64_t v = 0;
    for (unsigned shift = 0; shift < 70; shift += 7) {
        const unsigned byte = uibuild_g8(r);
        if (r->why) {
            return 0;
        }
        if (shift == 63 && byte > 1) {
            break;
        }
        v |= (uint64_t)(byte & 127u) << shift;
        if (!(byte & 128u)) {
            if (v > limit) {
                break;
            }
            return v;
        }
    }
    r->why = "varint";
    return 0;
}
/* A zigzag number back to its difference. */
static uint64_t uicons_unzigzag(uint64_t z) {
    return (z >> 1) ^ (z & 1u ? UINT64_MAX : 0);
}
/* A version 2 transform: the words outside the rotation, then the rotation's code or mask and words. */
static void uicons_gtransform2(uibuild_reader *r, unsigned head, uint32_t t[16]) {
    const unsigned mask = uibuild_g8(r);
    if ((mask >> 7) && !r->why) {
        r->why = "transform";
    }
    for (unsigned b = 0; b < 7; b++) {
        t[uicons_pos_words[b]] = (mask >> b) & 1u ? uibuild_g32(r) : 0;
    }
    if (head & UICONS_H_ROTATION) {
        const unsigned code = uibuild_g8(r);
        if (code >= UICONS_ROTATIONS) {
            if (!r->why) {
                r->why = "transform";
            }
            return;
        }
        for (unsigned k = 0; k < 9; k++) {
            t[uicons_rot_words[k]] = uicons_unit(uicons_rotations[code][k]);
        }
        return;
    }
    const unsigned rot = uibuild_g16(r);
    if ((rot >> 9) && !r->why) {
        r->why = "transform";
    }
    for (unsigned b = 0; b < 9; b++) {
        t[uicons_rot_words[b]] = (rot >> b) & 1u ? uibuild_g32(r) : 0;
    }
}
/* Entry i of a version 2 record into e; previous: the last present ID; flags: the entries' flags so far (a
 * loadout may be the one of an earlier entry: the run gets that entry's loadout). */
static void uicons_gentry2(uibuild_reader *r, unsigned i, uicons_entry *e, uint64_t *previous,
                           unsigned char *flags) {
    const unsigned head = uibuild_g8(r);
    if ((head & UICONS_H_RESERVED) && !r->why) {
        r->why = "flags";
    }
    e->flags = (unsigned char)(head & UICONS_H_FLAGS);
    if (head & UICONS_H_ID) {
        e->id = *previous + uicons_unzigzag(uicons_gvarint(r, UINT64_MAX));
        *previous = e->id;
    }
    e->macro = uibuild_gstring(r, 0);
    e->conn = uibuild_gstring(r, 1);
    e->pred = UICONS_NONE;
    if (head & UICONS_H_PRED) {
        const uint64_t back = uicons_gvarint(r, UINT64_MAX);
        if (back >= i && !r->why) {
            r->why = "order";
        }
        e->pred = back < i ? i - 1 - (unsigned)back : UICONS_NONE;
    }
    e->pred_conn = uibuild_gstring(r, 1);
    uicons_gtransform2(r, head, e->transform);
    if (e->pred == UICONS_NONE && e->pred_conn && !r->why) {
        r->why = "order";
    }
    flags[i] = e->flags;
    if (!(e->flags & UICONS_F_LOADOUT)) {
        return;
    }
    const uint64_t back = uicons_gvarint(r, UINT64_MAX);
    if (!back) {
        e->loadout = uicons_gloadout(r);
    } else if (back > i || !(flags[i - back] & UICONS_F_LOADOUT)) {
        if (!r->why) {
            r->why = "loadout";
        }
    } else if (r->run) {
        e->loadout = uicons_rx_plan.e[i - back].loadout;
    }
}
/* The record (version 2 or 1) into uicons_rx_plan (run) or only walked (check). 1, or 0 with r->why. */
static int uicons_gplan(uibuild_reader *r) {
    static unsigned char flags[UICONS_ENTRIES_CAP];
    uicons_plan *p = &uicons_rx_plan;
    if (r->run) {
        uicons_arena_used = 0;
        memset(p, 0, sizeof(*p));
    }
    const unsigned version = uibuild_g8(r);
    if (version != UICONS_PLAN_VERSION && version != UICONS_PLAN_V1 && !r->why) {
        r->why = "plan_version";
    }
    const int v1 = version == UICONS_PLAN_V1;
    uint64_t base = uibuild_g64(r);
    uint32_t plot[6];
    for (unsigned i = 0; i < 6; i++) {
        plot[i] = uibuild_g32(r);
    }
    uint32_t bookmark = v1 ? uibuild_g32(r) : (uint32_t)uicons_gvarint(r, UINT32_MAX);
    unsigned flag = uibuild_g8(r), count = v1 ? uibuild_g16(r) : (unsigned)uicons_gvarint(r, UINT32_MAX);
    if (count > uicons_entries_limit() && !r->why) {
        r->why = "entries";
    }
    if (r->run) {
        p->base = base;
        memcpy(p->plot, plot, 24);
        p->bookmark = bookmark;
        p->seq_flag = (unsigned char)flag;
        p->count = count;
    }
    uint64_t previous = 0;
    for (unsigned i = 0; i < count && !r->why; i++) {
        uicons_entry e;
        memset(&e, 0, sizeof(e));
        if (v1) {
            uicons_gentry1(r, i, &e);
        } else {
            uicons_gentry2(r, i, &e, &previous, flags);
        }
        if (r->run) {
            p->e[i] = e;
        }
    }
    return !r->why;
}
