/* Physics trace, part: resolving created keys, the row texts, the status. */

/* ---- Row texts and status ---- */

/* Rows of completed ticks (any with final, at the stop): a body made in a row's own tick gets its created key
 * at that tick's boundary. */
static void ptrace_resolve(ptrace_id *id) {
    if (id->key || !id->runtime) {
        return;
    }
    uint64_t created = created_lookup(id->runtime);
    if (created) {
        id->key = created;
        id->klass = WORLD_KEY_CREATED;
    }
}
static int ptrace_hex(char *out, size_t cap, const uint32_t *words, unsigned n) {
    int k = 0;
    for (unsigned i = 0; i < n && (size_t)k + 9 <= cap; i++) {
        k += snprintf(out + k, cap - (size_t)k, "%08x", words[i]);
    }
    return k;
}
/* A PHYSICS_STEP row: one step of a scene, its bodies and contacts. */
static void ptrace_row_step(status_row *row, uint64_t index, const ptrace_step_row *r) {
    status_u64(row, "index", index);
    status_u64(row, "tick", r->tick);
    status_uint(row, "step", r->step);
    status_uint(row, "scene", r->scene);
    status_hex(row, "result", r->result);
    status_uint(row, "det", r->det);
    status_uint(row, "bodies", r->bodies);
    status_uint(row, "keyed", r->keyed);
    status_uint(row, "created", r->created);
    status_uint(row, "local", r->local);
    status_uint(row, "missing", r->missing);
    status_u64(row, "size", r->size);
    status_uint(row, "num", r->num);
    status_hex64(row, "manager", r->manager);
    status_hex64(row, "ids", r->ids);
    status_hex64(row, "active", r->active);
    status_hex64(row, "flags", r->flags);
    status_hex64(row, "shape", r->shape);
    status_hex64(row, "mass", r->mass);
    status_hex64(row, "pre", r->pre);
    status_hex64(row, "post", r->post);
    status_hex64(row, "cids", r->cids);
    status_hex64(row, "cshape", r->cshape);
    status_hex64(row, "cmass", r->cmass);
    status_hex64(row, "cpre", r->cpre);
    status_hex64(row, "cpost", r->cpost);
    status_uint(row, "contacts", r->contacts);
    status_uint(row, "ckeyed", r->ckeyed);
    status_uint(row, "ccreated", r->ccreated);
    status_uint(row, "clocal", r->clocal);
    status_uint(row, "cforeign", r->cforeign);
    status_uint(row, "flips", r->flips);
    status_uint(row, "sensors", r->sensors);
    status_hex64(row, "cset", r->cset);
    status_hex64(row, "corder", r->corder);
    status_hex64(row, "ccset", r->ccset);
}
/* A PHYSICS_BODY row: one body, its state and words before and after the step; 0 while its tick is not done
 * (unless final). */
static int ptrace_row_body(status_row *row, uint64_t index, uint64_t ring, int final) {
    ptrace_body_row r = ptrace_body_ring[index % ring];
    char pre[PTRACE_WORDS * 8 + 1], post[PTRACE_WORDS * 8 + 1];
    if (!final && r.tick >= stats.issued) {
        return 0;
    }
    ptrace_resolve(&r.id);
    ptrace_hex(pre, sizeof(pre), r.pre, PTRACE_WORDS);
    ptrace_hex(post, sizeof(post), r.post, PTRACE_WORDS);
    status_u64(row, "index", index);
    status_u64(row, "tick", r.tick);
    status_uint(row, "step", r.step);
    status_uint(row, "scene", r.scene);
    status_hex64(row, "key", r.id.key);
    status_uint(row, "klass", r.id.klass);
    status_uint(row, "which", r.id.which);
    status_hex_digits(row, "body", r.body_id, 8);
    status_hex_digits(row, "active", r.active, 8);
    status_uint(row, "motion", r.motion);
    status_hex_digits(row, "flags", r.flags, 2);
    status_hex_digits(row, "layer", r.layer, 4);
    status_uint(row, "children", r.children);
    status_hex64(row, "shape", r.shape);
    status_hex64(row, "mass", r.mass);
    status_text(row, "pre", pre);
    status_text(row, "post", post);
    return 1;
}
/* A PHYSICS_CHILD row: one child of a body, its part and pose; 0 while its tick is not done (unless final). */
static int ptrace_row_child(status_row *row, uint64_t index, uint64_t ring, int final) {
    ptrace_child_row r = ptrace_child_ring[index % ring];
    char pose[6 * 8 + 1];
    if (!final && r.tick >= stats.issued) {
        return 0;
    }
    ptrace_resolve(&r.id);
    ptrace_hex(pose, sizeof(pose), r.pose, 6);
    ptrace_id part = {r.part, 0, WORLD_KEY_NONE, 0};
    unsigned klass = WORLD_KEY_NONE;
    if (r.part) {
        part.key = world_identity_key(r.part, &klass);
        part.klass = (uint8_t)klass;
        ptrace_resolve(&part);
    }
    status_u64(row, "index", index);
    status_u64(row, "tick", r.tick);
    status_uint(row, "step", r.step);
    status_uint(row, "scene", r.scene);
    status_hex64(row, "key", r.id.key);
    status_uint(row, "klass", r.id.klass);
    status_uint(row, "which", r.id.which);
    status_key(row, "child");
    status_append_uint(row, r.index);
    status_append_text(row, "/");
    status_append_uint(row, r.count);
    status_hex_digits(row, "class", r.klass, 8);
    status_key(row, "type");
    status_append_hex_digits(row, r.type, 2);
    status_append_text(row, "/");
    status_append_hex_digits(row, r.subtype, 2);
    status_uint(row, "readable", r.readable);
    status_key(row, "part");
    status_append_uint(row, part.klass);
    status_append_text(row, ":");
    status_append_hex64(row, part.key);
    status_hex_u64(row, "part_runtime", r.part);
    status_text(row, "pose", pose);
    status_hex_digits(row, "user", r.user, 8);
    return 1;
}
/* A PHYSICS_CONTACT row: the two bodies of a contact and its settings; 0 while its tick is not done (unless
 * final). */
static int ptrace_row_contact(status_row *row, uint64_t index, uint64_t ring, int final) {
    ptrace_contact_row r = ptrace_contact_ring[index % ring];
    char settings[7 * 8 + 1];
    if (!final && r.tick >= stats.issued) {
        return 0;
    }
    ptrace_resolve(&r.id[0]);
    ptrace_resolve(&r.id[1]);
    ptrace_hex(settings, sizeof(settings), r.settings, 7);
    status_u64(row, "index", index);
    status_u64(row, "tick", r.tick);
    status_uint(row, "step", r.step);
    status_uint(row, "ord", r.ord);
    status_uint(row, "added", r.added);
    status_key(row, "a");
    status_append_uint(row, r.id[0].klass);
    status_append_text(row, ":");
    status_append_hex64(row, r.id[0].key);
    status_append_text(row, "/");
    status_append_uint(row, r.id[0].which);
    status_append_text(row, "/");
    status_append_hex_digits(row, r.body_id[0], 8);
    status_append_text(row, "/");
    status_append_uint(row, r.motion[0]);
    status_key(row, "b");
    status_append_uint(row, r.id[1].klass);
    status_append_text(row, ":");
    status_append_hex64(row, r.id[1].key);
    status_append_text(row, "/");
    status_append_uint(row, r.id[1].which);
    status_append_text(row, "/");
    status_append_hex_digits(row, r.body_id[1], 8);
    status_append_text(row, "/");
    status_append_uint(row, r.motion[1]);
    status_key(row, "sub");
    status_append_hex_digits(row, r.sub[0], 8);
    status_append_text(row, "/");
    status_append_hex_digits(row, r.sub[1], 8);
    status_uint(row, "flip", r.flip);
    status_key(row, "base");
    status_append_hex_digits(row, r.base[0], 8);
    status_append_hex_digits(row, r.base[1], 8);
    status_append_hex_digits(row, r.base[2], 8);
    status_key(row, "normal");
    status_append_hex_digits(row, r.normal[0], 8);
    status_append_hex_digits(row, r.normal[1], 8);
    status_append_hex_digits(row, r.normal[2], 8);
    status_hex_digits(row, "depth", r.depth, 8);
    status_uint(row, "count", r.count);
    status_hex64(row, "points", r.points);
    status_text(row, "settings", settings);
    status_uint(row, "sensor", r.sensor);
    return 1;
}
/* One PHYSICS_STEP, _BODY, _CONTACT or _CHILD row; "evicted=1" when the ring has dropped it. */
static int ptrace_row(unsigned kind, uint64_t index, int final, char *out, size_t cap) {
    volatile LONG64 *rows = kind == PTRACE_ROW_STEP      ? &ptrace_step_rows
                            : kind == PTRACE_ROW_BODY    ? &ptrace_body_rows
                            : kind == PTRACE_ROW_CONTACT ? &ptrace_contact_rows
                                                         : &ptrace_child_rows;
    uint64_t ring = kind == PTRACE_ROW_STEP      ? PTRACE_STEP_RING
                    : kind == PTRACE_ROW_BODY    ? PTRACE_BODY_RING
                    : kind == PTRACE_ROW_CONTACT ? PTRACE_CONTACT_RING
                                                 : PTRACE_CHILD_RING;
    LONG64 count = InterlockedCompareExchange64(rows, 0, 0);
    status_row row = status_begin(out, cap);
    if (kind > PTRACE_ROW_CHILD || !ptrace_step_ring || (kind == PTRACE_ROW_CHILD && !ptrace_child_ring) ||
        (LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)ring && index < (uint64_t)(count - (LONG64)ring)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    if (kind == PTRACE_ROW_STEP) {
        ptrace_row_step(&row, index, &ptrace_step_ring[index % ring]);
        return status_end(&row);
    }
    if (kind == PTRACE_ROW_BODY) {
        return ptrace_row_body(&row, index, ring, final) ? status_end(&row) : 0;
    }
    if (kind == PTRACE_ROW_CHILD) {
        return ptrace_row_child(&row, index, ring, final) ? status_end(&row) : 0;
    }
    return ptrace_row_contact(&row, index, ring, final) ? status_end(&row) : 0;
}
/* The status row (gate.physics_trace_status). */
static int ptrace_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "installed", ptrace_installed);
    status_uint(&row, "rows", ptrace_row_ticks);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "steps", ptrace_steps);
    status_u64(&row, "native", ptrace_native);
    status_i64(&row, "foreign_steps", ptrace_foreign_steps);
    status_u64(&row, "contacts", ptrace_contacts);
    status_i64(&row, "foreign", ptrace_foreign);
    status_u64(&row, "stray", ptrace_stray);
    status_i64(&row, "step_rows", ptrace_step_rows);
    status_i64(&row, "body_rows", ptrace_body_rows);
    status_i64(&row, "contact_rows", ptrace_contact_rows);
    status_int(&row, "restored", ptrace_restored);
    status_text(&row, "stage", ptrace_stage);
    status_i64(&row, "failures", ptrace_failures);
    status_uint(&row, "child_ticks", ptrace_child_ticks);
    status_uint(&row, "child_from", ptrace_child_from);
    status_i64(&row, "child_rows", ptrace_child_rows);
    status_int(&row, "saved_rows", ptrace_saved_rows);
    status_uint(&row, "row_from", ptrace_row_from);
    return status_end(&row);
}
