/* Join part: the portable digest and the package bytes. Included by session/join/join.h only. */

/* ---- The portable digest ---- */

#ifndef X4MP_RUST_JOIN /* the portable digest; Rust: src/native/rust/engine */
/* `line` goes into the digest `c`, and what it is of into join_kinds: its first word, how many records there are
 * and the begin of their own digest. */
static void join_portable_kind(lockstep_sha256_ctx *c, const char *line, int n) {
    const char *const count = strchr(line, '|'), *const digest = strrchr(line, '|');
    const size_t used = strlen(join_kinds);
    lockstep_sha256_update(c, line, (size_t)n);
    if (count) {
        snprintf(join_kinds + used, sizeof(join_kinds) - used, "%s%.*s=%lu:%.8s", used ? "," : "",
                 (int)(count - line), line, strtoul(count + 1, NULL, 10), digest + 1);
    }
}
/* The client-independent text (native_gate_join.py portable_text) and its digest: every saver must announce
 * the same one. */
static int join_portable(join_tables *t, unsigned char out[16]) {
    lockstep_sha256_ctx c;
    lockstep_sha256_init(&c);
    join_kinds[0] = 0;
    char line[192];
    for (uint32_t i = 0; i < t->nctx; i++) {
        const join_ctx_rec *r = &t->ctx[i];
        int n = snprintf(line, sizeof(line), "CTX|%u|%016llx|%016llx|%u\n", r->klass,
                         (unsigned long long)r->owner, (unsigned long long)r->script, r->version);
        lockstep_sha256_update(&c, line, (size_t)n);
    }
    for (uint32_t i = 0; i < t->nwake; i++) {
        const join_wake_rec *r = &t->wake[i];
        int n = snprintf(line, sizeof(line), "WAKE|%u|%016llx|%016llx|%u|%016llx|%u\n", r->klass,
                         (unsigned long long)r->owner, (unsigned long long)r->script, r->version,
                         (unsigned long long)r->due, r->reason);
        lockstep_sha256_update(&c, line, (size_t)n);
    }
    for (uint32_t i = 0; i < t->nvec; i++) {
        const join_vec_rec *r = &t->vec[i];
        int n = snprintf(line, sizeof(line), "VEC|%u|%u|%u|%016llx|%016llx|%u|%u\n", r->vector, r->position,
                         r->klass, (unsigned long long)r->owner, (unsigned long long)r->script, r->version,
                         r->mask);
        lockstep_sha256_update(&c, line, (size_t)n);
    }
    join_md_rec *sorted = t->nmd ? malloc(t->nmd * sizeof(*sorted)) : NULL;
    if (t->nmd && !sorted) {
        return 0;
    }
    if (t->nmd) {
        memcpy(sorted, t->md, t->nmd * sizeof(*sorted));
        qsort(sorted, t->nmd, sizeof(*sorted), join_md_order);
    }
    for (uint32_t i = 0; i < t->nmd; i++) {
        const join_md_rec *r = &sorted[i];
        int n = snprintf(line, sizeof(line), "MD|%016llx|%016llx|%u|%u|%u|%016llx|%016llx\n",
                         (unsigned long long)r->name, (unsigned long long)r->root, r->ordinal, r->kind,
                         r->state, (unsigned long long)r->activation, (unsigned long long)r->time);
        lockstep_sha256_update(&c, line, (size_t)n);
    }
    free(sorted);
    /* The snapshot fixture's views: a line only when the session bound a fixture, so packages without one
     * keep their digest. */
    if (join_fixture_any(&t->gate)) {
        int n = snprintf(line, sizeof(line), "FIXTURE|");
        for (unsigned i = 0; i < 12; i++) {
            line[n++] = (char)('0' + t->gate.fixture[i] % 10u);
        }
        line[n++] = '\n';
        lockstep_sha256_update(&c, line, (size_t)n);
    }
    { /* join_kinds: all lines up to here are one kind */
        lockstep_sha256_ctx scripts = c;
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256_final(&scripts, sha);
        hex32(sha, hex);
        snprintf(join_kinds, sizeof(join_kinds), "SCRIPTS=%u:%.8s", t->nctx + t->nwake + t->nvec + t->nmd,
                 hex);
    }
    /* Version 2: the world side table, one line per section (its count and the SHA-256 of its records). */
    if (t->version >= 2) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256(t->health ? (const void *)t->health : "", (size_t)t->nhealth * sizeof(*t->health),
                        sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "HEALTH|%u|%s\n", t->nhealth, hex);
        join_portable_kind(&c, line, n);
        lockstep_sha256(t->pose ? (const void *)t->pose : "", (size_t)t->npose * sizeof(*t->pose), sha);
        hex32(sha, hex);
        n = snprintf(line, sizeof(line), "POSE|%u|%s\n", t->npose, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 3: SHIELD, NAV, ATTN, KEYS, the same way. */
    if (t->version >= 3) {
        const struct {
            const char *name;
            const void *records;
            size_t bytes;
            uint32_t count;
        } v3[] = {{"SHIELD", t->shield, (size_t)t->nshield * sizeof(*t->shield), t->nshield},
                  {"NAV", t->nav, (size_t)t->nnav * sizeof(*t->nav), t->nnav},
                  {"ATTN", t->attn, (size_t)t->nattn * sizeof(*t->attn), t->nattn},
                  {"KEYS", t->keys, (size_t)t->nkeys * sizeof(*t->keys), t->nkeys}};
        for (unsigned i = 0; i < 4; i++) {
            unsigned char sha[32];
            char hex[65];
            lockstep_sha256(v3[i].records ? v3[i].records : "", v3[i].bytes, sha);
            hex32(sha, hex);
            int n = snprintf(line, sizeof(line), "%s|%u|%s\n", v3[i].name, v3[i].count, hex);
            join_portable_kind(&c, line, n);
        }
    }
    /* Version 4: PATH and REGION, the same way. */
    if (t->version >= 4) {
        const struct {
            const char *name;
            const void *records;
            size_t bytes;
            uint32_t count;
        } v4[] = {{"PATH", t->path, (size_t)t->npath * sizeof(*t->path), t->npath},
                  {"REGION", t->region, (size_t)t->nregion * sizeof(*t->region), t->nregion}};
        for (unsigned i = 0; i < 2; i++) {
            unsigned char sha[32];
            char hex[65];
            lockstep_sha256(v4[i].records ? v4[i].records : "", v4[i].bytes, sha);
            hex32(sha, hex);
            int n = snprintf(line, sizeof(line), "%s|%u|%s\n", v4[i].name, v4[i].count, hex);
            join_portable_kind(&c, line, n);
        }
    }
    /* Version 5: FLIGHT and SPLINE, the same way. */
    if (t->version >= 5) {
        const struct {
            const char *name;
            const void *records;
            size_t bytes;
            uint32_t count;
        } v5[] = {{"FLIGHT", t->flight, (size_t)t->nflight * sizeof(*t->flight), t->nflight},
                  {"SPLINE", t->spline, (size_t)t->nspline * sizeof(*t->spline), t->nspline}};
        for (unsigned i = 0; i < 2; i++) {
            unsigned char sha[32];
            char hex[65];
            lockstep_sha256(v5[i].records ? v5[i].records : "", v5[i].bytes, sha);
            hex32(sha, hex);
            int n = snprintf(line, sizeof(line), "%s|%u|%s\n", v5[i].name, v5[i].count, hex);
            join_portable_kind(&c, line, n);
        }
    }
    /* Version 6: AGENT, the same way. */
    if (t->version >= 6) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256(t->agent ? (const void *)t->agent : "", (size_t)t->nagent * sizeof(*t->agent), sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "AGENT|%u|%s\n", t->nagent, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 7: ROUTE, the same way. */
    if (t->version >= 7) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256(t->route ? (const void *)t->route : "", (size_t)t->nroute * sizeof(*t->route), sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "ROUTE|%u|%s\n", t->nroute, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 8: PARAM and DOCK, the same way. */
    if (t->version >= 8) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256(t->param ? (const void *)t->param : "", (size_t)t->nparam * sizeof(*t->param), sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "PARAM|%u|%s\n", t->nparam, hex);
        join_portable_kind(&c, line, n);
        lockstep_sha256(t->dock ? (const void *)t->dock : "", (size_t)t->ndock * sizeof(*t->dock), sha);
        hex32(sha, hex);
        n = snprintf(line, sizeof(line), "DOCK|%u|%s\n", t->ndock, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 9: STEER and STEERPT, the same way. */
    if (t->version >= 9) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256(t->steer ? (const void *)t->steer : "", (size_t)t->nsteer * sizeof(*t->steer), sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "STEER|%u|%s\n", t->nsteer, hex);
        join_portable_kind(&c, line, n);
        lockstep_sha256(t->steerpt ? (const void *)t->steerpt : "", (size_t)t->nsteerpt * sizeof(*t->steerpt),
                        sha);
        hex32(sha, hex);
        n = snprintf(line, sizeof(line), "STEERPT|%u|%s\n", t->nsteerpt, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 10: which Agents hold a solver and under which model, not its bytes. BULLET not at all. */
    if (t->version >= 10) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256_ctx ids;
        lockstep_sha256_init(&ids);
        for (uint32_t i = 0; i < t->nsolver; i++) {
            lockstep_sha256_update(&ids, &t->solver[i].portable, 8);
            lockstep_sha256_update(&ids, &t->solver[i].kind, 4);
        }
        lockstep_sha256_final(&ids, sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "SOLVER|%u|%s\n", t->nsolver, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 11: which units, of which kind, with how many contacts per list. Their bytes, contacts and
     * GRAVS stay out until two savers are seen to agree on them ('native_gate_join.py compare'). */
    if (t->version >= 11) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256_ctx ids;
        lockstep_sha256_init(&ids);
        for (uint32_t i = 0; i < t->ngrav; i++) {
            lockstep_sha256_update(&ids, &t->grav[i].portable, 8);
            lockstep_sha256_update(&ids, &t->grav[i].kind, 4);
            lockstep_sha256_update(&ids, t->grav[i].count, sizeof(t->grav[i].count));
        }
        lockstep_sha256_final(&ids, sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "GRAV|%u|%u|%u|%s\n", t->ngrav, t->ngravc, t->ngravs, hex);
        join_portable_kind(&c, line, n);
    }
    /* Version 12: which spline models, how many entries, requests, segments and pairs; their bytes stay out,
     * as GRAV's. */
    if (t->version >= 12) {
        unsigned char sha[32];
        char hex[65];
        lockstep_sha256_ctx ids;
        lockstep_sha256_init(&ids);
        for (uint32_t i = 0; i < t->nsplm; i++) {
            const join_splm_rec *r = &t->splm[i];
            lockstep_sha256_update(&ids, &r->portable, 8);
            lockstep_sha256_update(&ids, r->entries, 8);
            lockstep_sha256_update(&ids, &r->requests, 4);
            lockstep_sha256_update(&ids, r->segments, 8);
            lockstep_sha256_update(&ids, r->pairs, 8);
        }
        lockstep_sha256_final(&ids, sha);
        hex32(sha, hex);
        int n = snprintf(line, sizeof(line), "SPLM|%u|%u|%u|%s\n", t->nsplm, t->nsplme, t->nsplmseg, hex);
        join_portable_kind(&c, line, n);
        lockstep_sha256(t->gravn ? (const void *)t->gravn : "", (size_t)t->ngravn * sizeof(*t->gravn), sha);
        hex32(sha, hex); /* deterministic: keys only */
        n = snprintf(line, sizeof(line), "GRAVN|%u|%s\n", t->ngravn, hex);
        join_portable_kind(&c, line, n);
        { /* GRAVP: which objects and views hold a pose; its bytes stay out */
            lockstep_sha256_ctx pc;
            lockstep_sha256_init(&pc);
            for (uint32_t i = 0; i < t->ngravp; i++) {
                lockstep_sha256_update(&pc, &t->gravp[i].portable, 8);
                lockstep_sha256_update(&pc, &t->gravp[i].rel, 8);
            }
            lockstep_sha256_final(&pc, sha);
            hex32(sha, hex);
        }
        n = snprintf(line, sizeof(line), "GRAVP|%u|%s\n", t->ngravp, hex);
        join_portable_kind(&c, line, n);
        { /* GRAVQ: which sources, kinds, flags and events, in which order; times and qwords stay out */
            lockstep_sha256_ctx qc;
            lockstep_sha256_init(&qc);
            for (uint32_t i = 0; i < t->ngravq; i++) {
                lockstep_sha256_update(&qc, &t->gravq[i], 24);
            }
            lockstep_sha256_final(&qc, sha);
            hex32(sha, hex);
        }
        n = snprintf(line, sizeof(line), "GRAVQ|%u|%s\n", t->ngravq, hex);
        join_portable_kind(&c, line, n);
        if (t->version >= 13) { /* version 13: the job engine's schedule, all of it */
            lockstep_sha256(t->jobe ? (const void *)t->jobe : "", (size_t)t->njobe * sizeof(*t->jobe), sha);
            hex32(sha, hex);
            n = snprintf(line, sizeof(line), "JOBE|%u|%s\n", t->njobe, hex);
            join_portable_kind(&c, line, n);
            /* EVQT stays out: two savers' pending events differ, each client has its own player objects. */
        }
    }
    unsigned char full[32];
    lockstep_sha256_final(&c, full);
    memcpy(out, full, 16);
    return 1;
}
#endif /* X4MP_RUST_JOIN */
/* MODULES: one line per armed module, name=status (serialized, superseded, unsupported, unaudited); in
 * modules_cues.h. */
static unsigned join_audit(join_tables *t);

/* ---- The package bytes ---- */

#ifndef X4MP_RUST_JOIN /* the package's bytes; Rust: src/native/rust/engine */
static void join_put(join_buf *b, const void *p, size_t n) {
    if (b->failed) {
        return;
    }
    if (b->size + n > b->cap) {
        size_t next = b->cap ? b->cap : 65536;
        while (next < b->size + n) {
            next *= 2;
        }
        unsigned char *q = realloc(b->data, next);
        if (!q) {
            b->failed = 1;
            return;
        }
        b->data = q;
        b->cap = next;
    }
    memcpy(b->data + b->size, p, n);
    b->size += n;
}
#ifdef X4_RUST_BRIDGE /* perf/sector_owner/one_sum.rs: 16 bytes behind a package of a running game */
extern int32_t x4sown_one_sum_on(void);
extern void x4sown_one_sum_made(const unsigned char *data, size_t length, unsigned char *out);
#else
static int32_t x4sown_one_sum_on(void) {
    return 0;
}
static void x4sown_one_sum_made(const unsigned char *data, size_t length, unsigned char *out) {
    (void)data, (void)length, (void)out;
}
#endif
static void join_section(join_buf *b, uint32_t kind, uint32_t count, const void *payload, uint64_t bytes) {
    unsigned char head[48], sha[32] = {0};
    if (!b->one_sum) {
        lockstep_sha256(payload ? payload : "", (size_t)bytes, sha);
    }
    memcpy(head, &kind, 4);
    memcpy(head + 4, &count, 4);
    memcpy(head + 8, &bytes, 8);
    memcpy(head + 16, sha, 32);
    join_put(b, head, 48);
    if (bytes) {
        join_put(b, payload, (size_t)bytes);
    }
}
/* RECORDS IN THE TEXT PART. A lobby server reads every package that goes over it and refuses one with a section it does not
 * know (0.29.4.1 and before), but hands every line of the text part on. So what a package has gained since goes there: one
 * line 'name=' and the records in hex; the reader takes the line out again (join_text_take). Without records no line. */
static void join_text_put(join_buf *b, uint32_t *lines, const char *name, const void *data, size_t bytes) {
    static const char digits[] = "0123456789abcdef";
    const unsigned char *p = data;
    if (!bytes) {
        return;
    }
    join_put(b, name, strlen(name));
    join_put(b, "=", 1);
    for (size_t i = 0; i < bytes; i++) {
        const char two[2] = {digits[p[i] >> 4], digits[p[i] & 15u]};
        join_put(b, two, 2);
    }
    join_put(b, "\n", 1);
    ++*lines;
}
static void join_text_section(join_buf *b, const join_tables *t) {
    join_buf text = {0};
    uint32_t lines = t->nlua;
    if (t->lua_len) {
        join_put(&text, t->lua, t->lua_len);
    }
    join_text_put(&text, &lines, JOIN_TEXT_PLANS, t->plans, (size_t)t->nplans * sizeof(*t->plans));
    join_buf heat = {0};
    for (uint32_t i = 0; i < t->nattk; i++) {
        if (t->attk[i].pad == JOIN_ATTK_HEAT) {
            join_put(&heat, &t->attk[i], sizeof(t->attk[i]));
        }
    }
    join_text_put(&text, &lines, JOIN_TEXT_HEAT, heat.data, heat.size);
    b->failed |= heat.failed;
    free(heat.data);
    join_text_put(&text, &lines, JOIN_TEXT_SPOKEN, t->spoken, (size_t)t->nspoken * sizeof(*t->spoken));
    join_text_put(&text, &lines, JOIN_TEXT_SPEAKERS, t->speakers, (size_t)t->nspeakers * sizeof(*t->speakers));
    join_text_put(&text, &lines, JOIN_TEXT_PICKUPS, t->pickups, (size_t)t->npickups * sizeof(*t->pickups));
    join_text_put(&text, &lines, JOIN_TEXT_TURNS, t->turns, (size_t)t->nturns * sizeof(*t->turns));
    join_text_put(&text, &lines, JOIN_TEXT_FUSES, t->fuses, (size_t)t->nfuses * sizeof(*t->fuses));
    join_text_put(&text, &lines, JOIN_TEXT_ROWS, t->rows, (size_t)t->nrows * sizeof(*t->rows));
    join_text_put(&text, &lines, JOIN_TEXT_SCENES, t->scenes, (size_t)t->nscenes * sizeof(*t->scenes));
    join_text_put(&text, &lines, JOIN_TEXT_CELLS, t->cells, (size_t)t->ncells * sizeof(*t->cells));
    join_text_put(&text, &lines, JOIN_TEXT_CLIPS, t->clips, (size_t)t->nclips * sizeof(*t->clips));
    b->failed |= text.failed;
    join_section(b, JOIN_SEC_LUA, lines, text.data, text.size);
    free(text.data);
}
/* ATTK without the guns' heat, which is a kind of row the servers' reader does not know (above). */
static void join_attk_section(join_buf *b, const join_tables *t) {
    join_buf rows = {0};
    for (uint32_t i = 0; i < t->nattk; i++) {
        if (t->attk[i].pad != JOIN_ATTK_HEAT) {
            join_put(&rows, &t->attk[i], sizeof(t->attk[i]));
        }
    }
    b->failed |= rows.failed;
    join_section(b, JOIN_SEC_ATTK, (uint32_t)(rows.size / sizeof(*t->attk)), rows.data, rows.size);
    free(rows.data);
}
/* Byte for byte native_gate_join.py write_package; the portable digest goes into the GATE record first. */
static int join_package_build(join_tables *t, join_buf *b) {
    if (b->one_sum) {
        memset(t->gate.portable, 0, sizeof(t->gate.portable));
    } else if (!join_portable(t, t->gate.portable)) {
        return 0;
    }
    unsigned char header[96];
    uint32_t version = JOIN_PACKAGE_VERSION,
             count = JOIN_SECTIONS(JOIN_PACKAGE_VERSION) + (t->nrrcs ? 1u : 0u) + (t->nviewm ? 1u : 0u) +
                     (t->nadapt ? 1u : 0u);
    uint64_t zero = 0;
    if (t->version != JOIN_PACKAGE_VERSION) {
        return 0; /* the world side table is part of every package this build writes */
    }
    memcpy(header, b->one_sum ? "X4MPOS01" : "X4MPJN01", 8);
    memcpy(header + 8, &version, 4);
    memcpy(header + 12, &count, 4);
    memcpy(header + 16, &t->gate.tick, 8);
    memcpy(header + 24, &t->gate.game, 8);
    memcpy(header + 32, &t->gate.real, 8);
    memcpy(header + 40, t->save_sha, 32);
    memcpy(header + 72, &t->save_bytes, 8);
    memcpy(header + 80, &t->gate.slot, 4);
    memcpy(header + 84, &t->flags, 4);
    memcpy(header + 88, &zero, 8);
    join_put(b, header, 96);
    join_section(b, JOIN_SEC_GATE, 1, &t->gate, sizeof(t->gate));
    join_section(b, JOIN_SEC_IDS, t->nids, t->ids, (uint64_t)t->nids * sizeof(*t->ids));
    join_section(b, JOIN_SEC_WAKE, t->nwake, t->wake, (uint64_t)t->nwake * sizeof(*t->wake));
    join_section(b, JOIN_SEC_WAKEVEC, t->nvec, t->vec, (uint64_t)t->nvec * sizeof(*t->vec));
    join_section(b, JOIN_SEC_MDHEAP, t->nmd, t->md, (uint64_t)t->nmd * sizeof(*t->md));
    join_section(b, JOIN_SEC_MODULES, t->nmodules, t->modules, t->modules_len);
    join_section(b, JOIN_SEC_CTX, t->nctx, t->ctx, (uint64_t)t->nctx * sizeof(*t->ctx));
    join_text_section(b, t);
    join_section(b, JOIN_SEC_HEALTH, t->nhealth, t->health, (uint64_t)t->nhealth * sizeof(*t->health));
    join_section(b, JOIN_SEC_POSE, t->npose, t->pose, (uint64_t)t->npose * sizeof(*t->pose));
    join_section(b, JOIN_SEC_SHIELD, t->nshield, t->shield, (uint64_t)t->nshield * sizeof(*t->shield));
    join_section(b, JOIN_SEC_NAV, t->nnav, t->nav, (uint64_t)t->nnav * sizeof(*t->nav));
    join_section(b, JOIN_SEC_ATTN, t->nattn, t->attn, (uint64_t)t->nattn * sizeof(*t->attn));
    join_section(b, JOIN_SEC_KEYS, t->nkeys, t->keys, (uint64_t)t->nkeys * sizeof(*t->keys));
    join_section(b, JOIN_SEC_PATH, t->npath, t->path, (uint64_t)t->npath * sizeof(*t->path));
    join_section(b, JOIN_SEC_REGION, t->nregion, t->region, (uint64_t)t->nregion * sizeof(*t->region));
    join_section(b, JOIN_SEC_FLIGHT, t->nflight, t->flight, (uint64_t)t->nflight * sizeof(*t->flight));
    join_section(b, JOIN_SEC_SPLINE, t->nspline, t->spline, (uint64_t)t->nspline * sizeof(*t->spline));
    join_section(b, JOIN_SEC_AGENT, t->nagent, t->agent, (uint64_t)t->nagent * sizeof(*t->agent));
    join_section(b, JOIN_SEC_ROUTE, t->nroute, t->route, (uint64_t)t->nroute * sizeof(*t->route));
    join_section(b, JOIN_SEC_PARAM, t->nparam, t->param, (uint64_t)t->nparam * sizeof(*t->param));
    join_section(b, JOIN_SEC_DOCK, t->ndock, t->dock, (uint64_t)t->ndock * sizeof(*t->dock));
    join_section(b, JOIN_SEC_STEER, t->nsteer, t->steer, (uint64_t)t->nsteer * sizeof(*t->steer));
    join_section(b, JOIN_SEC_STEERPT, t->nsteerpt, t->steerpt, (uint64_t)t->nsteerpt * sizeof(*t->steerpt));
    join_section(b, JOIN_SEC_SOLVER, t->nsolver, t->solver, (uint64_t)t->nsolver * sizeof(*t->solver));
    join_section(b, JOIN_SEC_BULLET, t->nbullet, t->bullet, (uint64_t)t->nbullet * sizeof(*t->bullet));
    join_section(b, JOIN_SEC_GRAV, t->ngrav, t->grav, (uint64_t)t->ngrav * sizeof(*t->grav));
    join_section(b, JOIN_SEC_GRAVC, t->ngravc, t->gravc, (uint64_t)t->ngravc * sizeof(*t->gravc));
    join_section(b, JOIN_SEC_GRAVS, t->ngravs, t->gravs, (uint64_t)t->ngravs * sizeof(*t->gravs));
    join_section(b, JOIN_SEC_SPLM, t->nsplm, t->splm, (uint64_t)t->nsplm * sizeof(*t->splm));
    join_section(b, JOIN_SEC_SPLME, t->nsplme, t->splme, (uint64_t)t->nsplme * sizeof(*t->splme));
    join_section(b, JOIN_SEC_SPLMSEG, t->nsplmseg, t->splmseg, (uint64_t)t->nsplmseg * sizeof(*t->splmseg));
    join_section(b, JOIN_SEC_GRAVN, t->ngravn, t->gravn, (uint64_t)t->ngravn * sizeof(*t->gravn));
    join_section(b, JOIN_SEC_GRAVP, t->ngravp, t->gravp, (uint64_t)t->ngravp * sizeof(*t->gravp));
    join_section(b, JOIN_SEC_GRAVQ, t->ngravq, t->gravq, (uint64_t)t->ngravq * sizeof(*t->gravq));
    join_section(b, JOIN_SEC_JOBE, t->njobe, t->jobe, (uint64_t)t->njobe * sizeof(*t->jobe));
    join_section(b, JOIN_SEC_EVQT, t->nevqt, t->evqt, (uint64_t)t->nevqt * sizeof(*t->evqt));
    join_section(b, JOIN_SEC_GRAVD, t->ngravd, t->gravd, (uint64_t)t->ngravd * sizeof(*t->gravd));
    join_section(b, JOIN_SEC_VIEWK, t->nviewk, t->viewk, (uint64_t)t->nviewk * sizeof(*t->viewk));
    join_section(b, JOIN_SEC_VIEWKC, t->nviewkc, t->viewkc, (uint64_t)t->nviewkc * sizeof(*t->viewkc));
    join_section(b, JOIN_SEC_VIEWF, t->nviewf, t->viewf, (uint64_t)t->nviewf * sizeof(*t->viewf));
    join_section(b, JOIN_SEC_VIEWP, t->nviewp, t->viewp, (uint64_t)t->nviewp * sizeof(*t->viewp));
    join_section(b, JOIN_SEC_SHOOT, t->nshoot, t->shoot, (uint64_t)t->nshoot * sizeof(*t->shoot));
    join_attk_section(b, t);
    join_section(b, JOIN_SEC_LIVEF, t->nlivef, t->livef, (uint64_t)t->nlivef * sizeof(*t->livef));
    join_section(b, JOIN_SEC_SPEC, t->nspec, t->spec, (uint64_t)t->nspec * sizeof(*t->spec));
    join_section(b, JOIN_SEC_NAVC, t->nnavc, t->navc, (uint64_t)t->nnavc * sizeof(*t->navc));
    join_section(b, JOIN_SEC_JOBS, t->njobs, t->jobs, (uint64_t)t->njobs * sizeof(*t->jobs));
    join_section(b, JOIN_SEC_GONE, t->ngone, t->gone, (uint64_t)t->ngone * sizeof(*t->gone));
    join_section(b, JOIN_SEC_BODY, t->nbody, t->body, (uint64_t)t->nbody * sizeof(*t->body));
    join_section(b, JOIN_SEC_BUPD, t->nbupd, t->bupd, (uint64_t)t->nbupd * sizeof(*t->bupd));
    join_section(b, JOIN_SEC_LDC, t->nldc, t->ldc, (uint64_t)t->nldc * sizeof(*t->ldc));
    join_section(b, JOIN_SEC_NAVT, t->nnavt, t->navt, (uint64_t)t->nnavt * sizeof(*t->navt));
    join_section(b, JOIN_SEC_NMESH, t->nnmesh, t->nmesh, (uint64_t)t->nnmesh * sizeof(*t->nmesh));
    join_section(b, JOIN_SEC_NOCT, t->nnoct, t->noct, (uint64_t)t->nnoct * sizeof(*t->noct));
    join_section(b, JOIN_SEC_AGTT, t->nagtt, t->agtt, (uint64_t)t->nagtt * sizeof(*t->agtt));
    join_section(b, JOIN_SEC_AGCB, t->nagcb, t->agcb, (uint64_t)t->nagcb * sizeof(*t->agcb));
    join_section(b, JOIN_SEC_PBNK, t->npbnk, t->pbnk, (uint64_t)t->npbnk * sizeof(*t->pbnk));
    join_section(b, JOIN_SEC_PEND, t->npend, t->pend, (uint64_t)t->npend * sizeof(*t->pend));
    join_section(b, JOIN_SEC_GRAVB, t->ngravb, t->gravb, (uint64_t)t->ngravb * sizeof(*t->gravb));
    join_section(b, JOIN_SEC_VIEWL, t->nviewl, t->viewl, (uint64_t)t->nviewl * sizeof(*t->viewl));
    join_section(b, JOIN_SEC_IKV, t->nikv, t->ikv, (uint64_t)t->nikv * sizeof(*t->ikv));
    join_section(b, JOIN_SEC_RCNT, t->nrcnt, t->rcnt, (uint64_t)t->nrcnt * sizeof(*t->rcnt));
    join_section(b, JOIN_SEC_ECOS, t->necos, t->ecos, (uint64_t)t->necos * sizeof(*t->ecos));
    join_section(b, JOIN_SEC_SHPW, t->nshpw, t->shpw, (uint64_t)t->nshpw * sizeof(*t->shpw));
    join_section(b, JOIN_SEC_TRDN, t->ntrdn, t->trdn, (uint64_t)t->ntrdn * sizeof(*t->trdn));
    join_section(b, JOIN_SEC_NPCA, t->nnpca, t->npca, (uint64_t)t->nnpca * sizeof(*t->npca));
    join_section(b, JOIN_SEC_JOBG, t->njobg, t->jobg, (uint64_t)t->njobg * sizeof(*t->jobg));
    join_section(b, JOIN_SEC_CODE, t->ncode, t->code, (uint64_t)t->ncode * sizeof(*t->code));
    join_section(b, JOIN_SEC_ENGR, t->nengr, t->engr, (uint64_t)t->nengr * sizeof(*t->engr));
    join_section(b, JOIN_SEC_SHGR, t->nshgr, t->shgr, (uint64_t)t->nshgr * sizeof(*t->shgr));
    join_section(b, JOIN_SEC_BNDS, t->nbnds, t->bnds, (uint64_t)t->nbnds * sizeof(*t->bnds));
    join_section(b, JOIN_SEC_OMGS, t->nomgs, t->omgs, (uint64_t)t->nomgs * sizeof(*t->omgs));
    join_section(b, JOIN_SEC_RESV, t->nresv, t->resv, (uint64_t)t->nresv * sizeof(*t->resv));
    join_section(b, JOIN_SEC_PCSV, t->npcsv, t->pcsv, (uint64_t)t->npcsv * sizeof(*t->pcsv));
    join_section(b, JOIN_SEC_CONN, t->nconn, t->conn, (uint64_t)t->nconn * sizeof(*t->conn));
    join_section(b, JOIN_SEC_WARP, t->nwarp, t->warp, (uint64_t)t->nwarp * sizeof(*t->warp));
    join_section(b, JOIN_SEC_ARES, t->nares, t->ares, (uint64_t)t->nares * sizeof(*t->ares));
    join_section(b, JOIN_SEC_LSTN, t->nlstn, t->lstn, (uint64_t)t->nlstn * sizeof(*t->lstn));
    join_section(b, JOIN_SEC_UNDK, t->nundk, t->undk, (uint64_t)t->nundk * sizeof(*t->undk));
    join_section(b, JOIN_SEC_SRCS, t->nsrcs, t->srcs, (uint64_t)t->nsrcs * sizeof(*t->srcs));
    join_section(b, JOIN_SEC_FOBJ, t->nfobj, t->fobj, (uint64_t)t->nfobj * sizeof(*t->fobj));
    join_section(b, JOIN_SEC_CUEI, t->ncuei, t->cuei, (uint64_t)t->ncuei * sizeof(*t->cuei));
    join_section(b, JOIN_SEC_ANIS, t->nanis, t->anis, (uint64_t)t->nanis * sizeof(*t->anis));
    join_section(b, JOIN_SEC_ANIL, t->nanil, t->anil, (uint64_t)t->nanil * sizeof(*t->anil));
    join_section(b, JOIN_SEC_ZREF, t->nzref, t->zref, (uint64_t)t->nzref * sizeof(*t->zref));
    join_section(b, JOIN_SEC_SREF, t->nsref, t->sref, (uint64_t)t->nsref * sizeof(*t->sref));
    join_section(b, JOIN_SEC_PMOD, t->npmod, t->pmod, (uint64_t)t->npmod * sizeof(*t->pmod));
    join_section(b, JOIN_SEC_NEED, t->nneed, t->need, (uint64_t)t->nneed * sizeof(*t->need));
    join_section(b, JOIN_SEC_ACCT, t->nacct, t->acct, (uint64_t)t->nacct * sizeof(*t->acct));
    join_section(b, JOIN_SEC_KIDS, t->nkids, t->kids, (uint64_t)t->nkids * sizeof(*t->kids));
    join_section(b, JOIN_SEC_DOOR, t->ndoor, t->door, (uint64_t)t->ndoor * sizeof(*t->door));
    join_section(b, JOIN_SEC_DRON, t->ndron, t->dron, (uint64_t)t->ndron * sizeof(*t->dron));
    join_section(b, JOIN_SEC_REFP, t->nrefp, t->refp, (uint64_t)t->nrefp * sizeof(*t->refp));
    join_section(b, JOIN_SEC_SPWN, t->nspwn, t->spwn, (uint64_t)t->nspwn * sizeof(*t->spwn));
    join_section(b, JOIN_SEC_DKEY, t->ndkey, t->dkey, (uint64_t)t->ndkey * sizeof(*t->dkey));
    join_section(b, JOIN_SEC_DEFR, t->ndefr, t->defr, (uint64_t)t->ndefr * sizeof(*t->defr));
    join_section(b, JOIN_SEC_BCLK, t->nbclk, t->bclk, (uint64_t)t->nbclk * sizeof(*t->bclk));
    join_section(b, JOIN_SEC_HWCF, t->nhwcf, t->hwcf, (uint64_t)t->nhwcf * sizeof(*t->hwcf));
    join_section(b, JOIN_SEC_TURT, t->nturt, t->turt, (uint64_t)t->nturt * sizeof(*t->turt));
    join_section(b, JOIN_SEC_SMOV, t->nsmov, t->smov, (uint64_t)t->nsmov * sizeof(*t->smov));
    join_section(b, JOIN_SEC_BAYF, t->nbayf, t->bayf, (uint64_t)t->nbayf * sizeof(*t->bayf));
    if (t->nrrcs) {
        join_section(b, JOIN_SEC_RRCS, t->nrrcs, t->rrcs, (uint64_t)t->nrrcs * sizeof(*t->rrcs));
    }
    if (t->nviewm) { /* only with VIEWM */
        join_section(b, JOIN_SEC_VIEWM, t->nviewm, t->viewm, (uint64_t)t->nviewm * sizeof(*t->viewm));
    }
    if (t->nadapt) { /* only with ADAPT (protocol 5 adaptive / dynamic tick-rate state) */
        join_section(b, JOIN_SEC_ADAPT, t->nadapt, t->adapt, (uint64_t)t->nadapt * sizeof(*t->adapt));
    }
    unsigned char sha[32];
    if (b->one_sum && !b->failed) {
        x4sown_one_sum_made(b->data, b->size, sha);
        join_put(b, sha, 16);
    } else if (!b->failed) {
        lockstep_sha256(b->data, b->size, sha);
        join_put(b, sha, 32);
    }
    return !b->failed;
}
/* The same for a package that only the other PCs of this game read, in these steps: with one sum when that is on. */
static int join_package_build_own(join_tables *t, join_buf *b) {
    b->one_sum = x4sown_one_sum_on();
    const int built = join_package_build(t, b);
    b->one_sum = 0;
    return built;
}
#endif /* X4MP_RUST_JOIN */
