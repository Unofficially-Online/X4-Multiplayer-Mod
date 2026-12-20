/* UI construct, part: the capture of the confirm claim's 'Q' argument: the holomap's sequence
 * as one record (version 2), each entry's loadout and transform; a scripted plan's record. */

/* ---- Version 2: numbers, rotations, transforms ---- */

/* The 24 axis rotations as rows of -1, 0 and 1 (the transform's words 4-6, 8-10, 12-14): the permutations in
 * order, then the sign masks 0-7, those of determinant 1 (tools/dev/plan_v2_model.py ROTATIONS). */
static const signed char uicons_rotations[UICONS_ROTATIONS][9] = {
        {1, 0, 0, 0, 1, 0, 0, 0, 1},   {-1, 0, 0, 0, -1, 0, 0, 0, 1},  {-1, 0, 0, 0, 1, 0, 0, 0, -1},
        {1, 0, 0, 0, -1, 0, 0, 0, -1}, {-1, 0, 0, 0, 0, 1, 0, 1, 0},   {1, 0, 0, 0, 0, -1, 0, 1, 0},
        {1, 0, 0, 0, 0, 1, 0, -1, 0},  {-1, 0, 0, 0, 0, -1, 0, -1, 0}, {0, -1, 0, 1, 0, 0, 0, 0, 1},
        {0, 1, 0, -1, 0, 0, 0, 0, 1},  {0, 1, 0, 1, 0, 0, 0, 0, -1},   {0, -1, 0, -1, 0, 0, 0, 0, -1},
        {0, 1, 0, 0, 0, 1, 1, 0, 0},   {0, -1, 0, 0, 0, -1, 1, 0, 0},  {0, -1, 0, 0, 0, 1, -1, 0, 0},
        {0, 1, 0, 0, 0, -1, -1, 0, 0}, {0, 0, 1, 1, 0, 0, 0, 1, 0},    {0, 0, -1, -1, 0, 0, 0, 1, 0},
        {0, 0, -1, 1, 0, 0, 0, -1, 0}, {0, 0, 1, -1, 0, 0, 0, -1, 0},  {0, 0, -1, 0, 1, 0, 1, 0, 0},
        {0, 0, 1, 0, -1, 0, 1, 0, 0},  {0, 0, 1, 0, 1, 0, -1, 0, 0},   {0, 0, -1, 0, -1, 0, -1, 0, 0},
};
/* The transform's words outside the rotation (the position, w, the rows' last words), and the rotation's. */
static const unsigned char uicons_pos_words[7] = {0, 1, 2, 3, 7, 11, 15};
static const unsigned char uicons_rot_words[9] = {4, 5, 6, 8, 9, 10, 12, 13, 14};
/* A number as 7-bit groups, the lowest first, bit 7 set while more follow. */
static void uicons_varint(uibuild_writer *w, uint64_t v) {
    while (v > 127u) {
        uibuild_u8(w, (unsigned)(v & 127u) | 128u);
        v >>= 7;
    }
    uibuild_u8(w, (unsigned)v);
}
/* A difference as a number: 0, -1, 1, -2 ... become 0, 1, 2, 3 ... (wrapping 64-bit). */
static uint64_t uicons_zigzag(uint64_t d) {
    return (d << 1) ^ (d >> 63 ? UINT64_MAX : 0);
}
/* A rotation word: the float bits of 1, -1 or 0. */
static uint32_t uicons_unit(int v) {
    const float f = (float)v;
    uint32_t bits;
    memcpy(&bits, &f, sizeof(bits));
    return bits;
}
/* The code of a transform's rotation when its nine words are exactly one of the 24, else UICONS_ROTATIONS
 * (-0.0, a NaN or a word near 1 stays raw). */
static unsigned uicons_rotation_code(const uint32_t t[16]) {
    for (unsigned code = 0; code < UICONS_ROTATIONS; code++) {
        unsigned k = 0;
        while (k < 9 && t[uicons_rot_words[k]] == uicons_unit(uicons_rotations[code][k])) {
            k++;
        }
        if (k == 9) {
            return code;
        }
    }
    return UICONS_ROTATIONS;
}
/* Some of a transform's words: a mask of the nonzero ones (a byte for 7, two for 9), then those words. */
static void uicons_words_out(uibuild_writer *w, const uint32_t t[16], const unsigned char *words,
                             unsigned n) {
    unsigned mask = 0;
    for (unsigned b = 0; b < n; b++) {
        mask |= t[words[b]] ? 1u << b : 0u;
    }
    if (n > 8) {
        uibuild_u16(w, mask);
    } else {
        uibuild_u8(w, mask);
    }
    for (unsigned b = 0; b < n; b++) {
        if (t[words[b]]) {
            uibuild_u32(w, t[words[b]]);
        }
    }
}

/* ---- Loadouts ---- */

/* One entry's loadout as X4's converter makes it, into l (its arrays: the capture's); 0 with w->why. */
static int uicons_loadout_get(uibuild_writer *w, uint64_t holomap, size_t idx, uicons_loadout1 *l) {
    uicons_counts1 c;
    memset(&c, 0, sizeof(c));
    if (!uicons_fn.counts || !uicons_fn.loadout) {
        w->why = "loadout";
        return 0;
    }
    uicons_fn.counts(&c, holomap, idx, 0, 0);
    const uint32_t *n = &c.nweapons;
    for (unsigned k = 0; k < 9; k++) {
        if (n[k] > UIBUILD_ARRAY_MAX) {
            w->why = "array";
            return 0;
        }
    }
    memset(l, 0, sizeof(*l));
    l->weapons = uicons_cap_macro[0];
    l->nweapons = c.nweapons;
    l->turrets = uicons_cap_macro[1];
    l->nturrets = c.nturrets;
    l->shields = uicons_cap_macro[2];
    l->nshields = c.nshields;
    l->engines = uicons_cap_macro[3];
    l->nengines = c.nengines;
    l->turretgroups = uicons_cap_group[0];
    l->nturretgroups = c.nturretgroups;
    l->shieldgroups = uicons_cap_group[1];
    l->nshieldgroups = c.nshieldgroups;
    l->ammo = uicons_cap_ammo[0];
    l->nammo = c.nammo;
    l->units = uicons_cap_ammo[1];
    l->nunits = c.nunits;
    l->software = uicons_cap_software;
    l->nsoftware = c.nsoftware;
    memset(uicons_cap_macro, 0, sizeof(uicons_cap_macro));
    memset(uicons_cap_group, 0, sizeof(uicons_cap_group));
    memset(uicons_cap_ammo, 0, sizeof(uicons_cap_ammo));
    memset(uicons_cap_software, 0, sizeof(uicons_cap_software));
    uicons_fn.loadout(l, holomap, idx, 0, 0);
    return 1;
}
/* A loadout as version 1 lays it out (version 2 after its 0). */
static void uicons_loadout_put(uibuild_writer *w, const uicons_loadout1 *l) {
    const uicons_macro1 *m[4] = {l->weapons, l->turrets, l->shields, l->engines};
    const uint32_t mn[4] = {l->nweapons, l->nturrets, l->nshields, l->nengines};
    for (unsigned k = 0; k < 4 && !w->why; k++) {
        uibuild_u16(w, uibuild_count(mn[k], w));
        for (uint32_t e = 0; e < mn[k] && !w->why; e++) {
            uibuild_string(w, m[k][e].macro, 1);
            uibuild_string(w, m[k][e].type, 1);
            if ((uint64_t)m[k][e].slot > 0xffffffffu) {
                w->why = "slot";
            }
            uibuild_u32(w, (uint32_t)m[k][e].slot);
            uibuild_u8(w, m[k][e].optional);
        }
    }
    const uicons_group1 *g[2] = {l->turretgroups, l->shieldgroups};
    const uint32_t gn[2] = {l->nturretgroups, l->nshieldgroups};
    for (unsigned k = 0; k < 2 && !w->why; k++) {
        uibuild_u16(w, uibuild_count(gn[k], w));
        for (uint32_t e = 0; e < gn[k] && !w->why; e++) {
            uibuild_string(w, g[k][e].macro, 1);
            uibuild_string(w, g[k][e].path, 1);
            uibuild_string(w, g[k][e].group, 1);
            uibuild_u32(w, g[k][e].count);
            uibuild_u8(w, g[k][e].optional);
        }
    }
    uibuild_ammo_out(w, l->ammo, l->nammo);
    uibuild_ammo_out(w, l->units, l->nunits);
    uibuild_u16(w, uibuild_count(l->nsoftware, w));
    for (uint32_t e = 0; e < l->nsoftware && !w->why; e++) {
        uibuild_string(w, l->software[e].ware, 1);
    }
    uibuild_string(w, l->thruster.macro, 1);
    uibuild_u8(w, l->thruster.optional);
}
/* A version 2 record's writer state, cleared (the UI thread). */
static uicons_v2_out *uicons_v2_start(void) {
    static uicons_v2_out s;
    s.previous = 0;
    s.classes = 0;
    s.used = 0;
    return &s;
}
/* The class of a loadout's key; s->classes when no earlier loadout has it. */
static unsigned uicons_class_of(const uicons_v2_out *s, const unsigned char *key, unsigned length) {
    unsigned c = 0;
    while (c < s->classes && (s->length[c] != length || memcmp(s->keys + s->at[c], key, length))) {
        c++;
    }
    return c;
}
/* A loadout's key as a new class, its last entry i, when it fits (else it is never referred to). */
static void uicons_class_add(uicons_v2_out *s, unsigned i, const unsigned char *key, unsigned length) {
    if (length > UICONS_LOADOUT_KEY_MAX || s->classes >= UICONS_LOADOUT_CLASSES ||
        length > UICONS_LOADOUT_KEYS - s->used) {
        return;
    }
    memcpy(s->keys + s->used, key, length);
    s->at[s->classes] = s->used;
    s->length[s->classes] = length;
    s->last[s->classes] = i;
    s->classes++;
    s->used += length;
}
/* Entry i's loadout in a version 2 record: how far back the last entry with the same loadout is, or 0 and the
 * loadout. Its key is its bytes once every string is in the pool: written again when it brought new strings,
 * then taken back (bytes that hold a new string are never taken back). */
static void uicons_loadout2_out(uibuild_writer *w, uicons_v2_out *s, unsigned i, const uicons_loadout1 *l) {
    const unsigned at = w->n, strings = w->strings;
    uibuild_u8(w, 0);
    uicons_loadout_put(w, l);
    if (w->why) {
        return;
    }
    const unsigned end = w->n;
    if (w->strings == strings) {
        const unsigned c = uicons_class_of(s, w->b + at + 1, end - at - 1);
        if (c < s->classes) {
            const unsigned back = i - s->last[c];
            s->last[c] = i;
            w->n = at;
            uicons_varint(w, back);
        } else {
            uicons_class_add(s, i, w->b + at + 1, end - at - 1);
        }
        return;
    }
    uicons_loadout_put(w, l);
    if (!w->why) {
        uicons_class_add(s, i, w->b + end, w->n - end);
    }
    w->why = NULL;
    w->n = end;
}

/* ---- Entries ---- */

/* Entry i of a version 2 record (its names are C strings, its predecessor is earlier or UICONS_NONE). */
static void uicons_entry2_out(uibuild_writer *w, uicons_v2_out *s, unsigned i, const uicons_entry *e) {
    const unsigned code = uicons_rotation_code(e->transform);
    uibuild_u8(w, (e->flags & UICONS_H_FLAGS) | (e->id ? UICONS_H_ID : 0) |
                          (e->pred != UICONS_NONE ? UICONS_H_PRED : 0) |
                          (code < UICONS_ROTATIONS ? UICONS_H_ROTATION : 0));
    if (e->id) {
        uicons_varint(w, uicons_zigzag(e->id - s->previous));
        s->previous = e->id;
    }
    uibuild_string(w, e->macro, 0);
    uibuild_string(w, e->conn, 1);
    if (e->pred != UICONS_NONE) {
        uicons_varint(w, i - 1 - e->pred);
    }
    uibuild_string(w, e->pred_conn, 1);
    uicons_words_out(w, e->transform, uicons_pos_words, 7);
    if (code < UICONS_ROTATIONS) {
        uibuild_u8(w, code);
    } else {
        uicons_words_out(w, e->transform, uicons_rot_words, 9);
    }
    if ((e->flags & UICONS_F_LOADOUT) && !e->loadout && !w->why) {
        w->why = "loadout";
    } else if (e->flags & UICONS_F_LOADOUT) {
        uicons_loadout2_out(w, s, i, e->loadout);
    }
}

/* ---- Capture: the holomap's sequence as one record, the claim's 'Q' ---- */

/* The head every plan record starts with: the station's base (planned sequence) and plot as they are now. */
static unsigned char *uicons_head_out(uibuild_writer *w, uint64_t container) {
    unsigned char *object = uirep_component(container);
    if (!object) {
        w->why = "unmapped";
        return NULL;
    }
    if (!uicons_is(object, UICONS_IS_CLASS_SLOT, UICONS_CLASS_CONTAINER)) {
        w->why = "container";
        return NULL;
    }
    uint32_t plot[6];
    uicons_plot(container, plot);
    uibuild_u8(w, UICONS_PLAN_VERSION);
    uibuild_u64(w, uicons_fingerprint(uicons_planned(object)));
    for (unsigned i = 0; i < 6; i++) {
        uibuild_u32(w, plot[i]);
    }
    return object;
}
/* The confirm's whole sequence into the record; w->why says why when it is refused. */
static void uicons_plan_out(uibuild_writer *w, uint64_t container, uint64_t holomap) {
    if (w->why) {
        return;
    }
    if (!uicons_ready) {
        w->why = "plan_off";
        return;
    }
    unsigned char *object = uicons_head_out(w, container);
    if (!object) {
        return;
    }
    unsigned char *map = uicons_fn.holomap ? uicons_fn.holomap(holomap) : NULL,
                  *behavior = map ? uicons_ptr(map + UICONS_BEHAVIOR) : NULL;
    if (!behavior ||
        !((unsigned char (*)(void *, unsigned))(*(void ***)behavior)[UICONS_BEHAVIOR_KIND])(behavior, 2)) {
        w->why = "holomap";
        return;
    }
    void *sequence = uicons_ptr(behavior + UICONS_BEHAVIOR_SEQUENCE), *planned = uicons_planned(object);
    size_t count = 0;
    void **entries = uicons_entries(sequence, &count);
    if (!sequence || !entries) {
        w->why = "sequence";
        return;
    }
    if (count > uicons_entries_limit()) {
        w->why = "entries";
        return;
    }
    uint32_t bookmark = 0;
    unsigned char flag = 0;
    if (!read_local((unsigned char *)sequence + 0x30, &bookmark, 4) ||
        !read_local((unsigned char *)sequence + 0x34, &flag, 1)) {
        w->why = "sequence";
        return;
    }
    uicons_varint(w, bookmark);
    uibuild_u8(w, flag);
    uicons_varint(w, count);
    uicons_v2_out *s = uicons_v2_start();
    for (size_t i = 0; i < count && !w->why; i++) {
        unsigned char *e = uicons_ptr(entries + i);
        uicons_entry x;
        uicons_loadout1 l;
        unsigned char flags[3];
        char names[3][UIBUILD_STRING_MAX + 1];
        unsigned n = 0;
        memset(&x, 0, sizeof(x));
        if (!e || !read_local(e + UICONS_E_ID, &x.id, 8) ||
            !read_local(e + UICONS_E_TRANSFORM, x.transform, 64) ||
            !read_local(e + UICONS_E_FIXED, flags, 3)) {
            w->why = "memory";
            return;
        }
        void *macro = uicons_ptr(e + UICONS_E_MACRO), *conn = uicons_ptr(e + UICONS_E_CONNECTION),
             *pred = uicons_ptr(e + UICONS_E_PRED), *pred_conn = uicons_ptr(e + UICONS_E_PRED_CONNECTION);
        if (!uicons_known_id(planned, x.id)) {
            x.id = 0; /* an entry new to the station: every client draws its ID */
        }
        /* each name must find the same object again (the lookup the apply makes) */
        if (!uicons_macro_name(macro, names[0], &n) || uicons_macro(names[0], n) != macro) {
            w->why = "macro";
            return;
        }
        x.macro = names[0];
        if (conn &&
            (!uicons_connection_name(conn, names[1], &n) || uicons_connection(macro, names[1], n) != conn)) {
            w->why = "connection";
            return;
        }
        x.conn = conn ? names[1] : NULL;
        x.pred = pred ? uicons_index_of(entries, count, pred) : UICONS_NONE;
        if (pred && (x.pred == UICONS_NONE || x.pred >= i)) {
            w->why = "order";
            return;
        } /* a predecessor is built earlier */
        if (pred_conn) {
            void *pmacro = pred ? uicons_ptr((unsigned char *)pred + UICONS_E_MACRO) : NULL;
            if (!uicons_connection_name(pred_conn, names[2], &n) ||
                uicons_connection(pmacro, names[2], n) != pred_conn) {
                w->why = "connection";
                return;
            }
            x.pred_conn = names[2];
        }
        int loadout = uicons_fn.upgrade_empty && !uicons_fn.upgrade_empty(e + UICONS_E_UPGRADE);
        x.flags = (unsigned char)((flags[0] ? UICONS_F_FIXED : 0) | (flags[1] ? UICONS_F_FLAG : 0) |
                                  (flags[2] ? UICONS_F_BOOKMARK : 0) | (loadout ? UICONS_F_LOADOUT : 0));
        if (loadout && !uicons_loadout_get(w, holomap, i, &l)) {
            return;
        }
        x.loadout = loadout ? &l : NULL;
        uicons_entry2_out(w, s, (unsigned)i, &x);
    }
}
/* A plan from a script's text, native_gate_ui_build_script 'plan':
 * "macro,connection,pred,predconnection,x,y,z;..." with '-' for none and the identity rotation. The same
 * record the capture makes, without a construction map. */
static void uicons_spec_out(uibuild_writer *w, uint64_t container, const char *spec) {
    if (w->why) {
        return;
    }
    if (!uicons_ready) {
        w->why = "plan_off";
        return;
    }
    if (!uicons_head_out(w, container)) {
        return;
    }
    static char text[UICONS_SPEC_MAX];
    size_t length = strlen(spec);
    if (length >= sizeof(text)) {
        w->why = "spec";
        return;
    }
    memcpy(text, spec, length + 1);
    static char *rows[UICONS_ENTRIES_CAP];
    unsigned count = 0;
    const unsigned limit = uicons_entries_limit();
    for (char *s = text; s && *s;) {
        if (count >= limit) {
            w->why = "entries";
            return;
        }
        rows[count++] = s;
        char *semi = strchr(s, ';');
        if (semi) {
            *semi = 0;
            s = semi + 1;
        } else {
            s = NULL;
        }
    }
    uicons_varint(w, 0);
    uibuild_u8(w, 0);
    uicons_varint(w, count);
    uicons_v2_out *out = uicons_v2_start();
    static void *macros[UICONS_ENTRIES_CAP];
    for (unsigned i = 0; i < count && !w->why; i++) {
        char *f[7];
        unsigned nf = 0;
        for (char *s = rows[i]; s && nf < 7;) {
            f[nf++] = s;
            char *comma = strchr(s, ',');
            if (comma) {
                *comma = 0;
                s = comma + 1;
            } else {
                s = NULL;
            }
        }
        if (nf != 7) {
            w->why = "spec";
            return;
        }
        uicons_entry x;
        memset(&x, 0, sizeof(x));
        unsigned n = (unsigned)strlen(f[0]);
        macros[i] = uicons_macro(f[0], n);
        if (!macros[i]) {
            w->why = "macro";
            return;
        }
        x.macro = f[0];
        int has_conn = strcmp(f[1], "-") != 0;
        if (has_conn && !uicons_connection(macros[i], f[1], (unsigned)strlen(f[1]))) {
            w->why = "connection";
            return;
        }
        x.conn = has_conn ? f[1] : NULL;
        x.pred = strcmp(f[2], "-") ? (unsigned)strtoul(f[2], NULL, 10) : UICONS_NONE;
        if (x.pred != UICONS_NONE && x.pred >= i) {
            w->why = "order";
            return;
        }
        int has_pc = strcmp(f[3], "-") != 0;
        if (has_pc &&
            (x.pred == UICONS_NONE || !uicons_connection(macros[x.pred], f[3], (unsigned)strlen(f[3])))) {
            w->why = "connection";
            return;
        }
        x.pred_conn = has_pc ? f[3] : NULL;
        float v[16] = {0};
        v[0] = strtof(f[4], NULL);
        v[1] = strtof(f[5], NULL);
        v[2] = strtof(f[6], NULL);
        v[4] = v[9] = v[14] = 1.0f; /* position, w 0, identity rows */
        memcpy(x.transform, v, 64);
        uicons_entry2_out(w, out, i, &x);
    }
}
