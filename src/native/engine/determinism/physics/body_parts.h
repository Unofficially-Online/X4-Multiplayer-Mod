/* Body parts: what every moving body is made of, one row each (diagnostic, read only).
 * A body flies by its centre of mass, and X4 lays that and the places of its parts into the shape from the
 * parts' animations, every 0.5 to 5 s. The motion digest hashes the flight, not the shape, so a ship that
 * begins in full physics with another shape on one PC parts there and no row says why. After the first
 * desync the probe writes these rows at the next three steps divisible by 30, the same steps on every PC
 * (tools/dev/native_gate_probe.lua, native_gate_desync_record); tools/dev/desync_explain.py compares them.
 * No switch, no digest. Limits: reads memory only, after a desync. History: docs/native/history/body_look.md */

/* Entry points.
 *   bpart_text(scenes, letters, count, out, capacity)   the rows of these scenes, in the order of the keys
 *   lua_body_parts_rows(L)   Lua gate.body_parts_rows(), UI thread: the text, or nil */

#define BPART_BODIES 16384u
#define BPART_TEXT_BYTES (1u << 20) /* about 2,000 bodies; the order cuts the same ones on every PC */
#define BPART_ROW 1024u
#define BPART_RAW 8u     /* parts written out; the sum covers every part */
#define BPART_PARTS 512u /* more parts than any ship of X4 has */

typedef struct {
    uint64_t key, runtime;
    unsigned char *body;
    unsigned char klass, record, scene;
} bpart_entry;

/* ---- Finding the bodies ---- */

/* Never the place in X4's body table: a PC fills it in its own order. */
static int bpart_order(const void *left, const void *right) {
    const bpart_entry *a = left, *b = right;
    if (a->key != b->key) {
        return a->key < b->key ? -1 : 1;
    }
    if (a->runtime != b->runtime) {
        return a->runtime < b->runtime ? -1 : 1;
    }
    if (a->record != b->record) {
        return a->record < b->record ? -1 : 1;
    }
    return a->scene < b->scene ? -1 : a->scene > b->scene;
}
/* 0 or 1: the owner's first or second body; 2 another one (a turret's, a debris piece's). */
static unsigned char bpart_record(const unsigned char *owner, const unsigned char *record) {
    unsigned char *own[2] = {NULL, NULL};
    if (!x4_destructible_read_physics_records_at(owner, own, sizeof(own))) {
        return 2;
    }
    return own[0] == record ? 0 : own[1] == record ? 1 : 2;
}
/* Returns the moving bodies seen; those beyond the room are counted, not kept. */
static unsigned bpart_collect(unsigned char *scene, char letter, bpart_entry *entries, unsigned *kept) {
    unsigned char *system = NULL, *iface = NULL, *manager = NULL, *bodies = NULL;
    uint64_t count = 0;
    unsigned moving = 0;
    if (!x4_physics_scene_read_system_at(scene, &system, 8) || !system ||
        !x4_physics_system_read_body_interface_no_lock_lock_interface_at(system, &iface, 8) || !iface ||
        !x4_jolt_body_interface_read_manager_at(iface, &manager, 8) || !manager ||
        !x4_jolt_body_manager_read_bodies_size_at(manager, &count, 8) ||
        !x4_jolt_body_manager_read_bodies_at(manager, &bodies, 8) || !bodies) {
        return 0;
    }
    if (count > BCENSUS_SLOTS) {
        count = BCENSUS_SLOTS;
    }
    for (uint64_t i = 0; i < count; i++) {
        unsigned char *body = NULL, *record = NULL, *owner = NULL, motion = 0;
        uint64_t runtime = 0;
        unsigned klass = 0;
        if (!read_local(bodies + i * 8u, &body, 8) || !body || ((uintptr_t)body & 1u) ||
            !x4_jolt_body_read_motion_type_at(body, &motion, 1) || !motion ||
            !x4_jolt_body_read_user_data_at(body, &record, 8) || !record ||
            !x4_physics_body_record_read_owner_at(record, &owner, 8) || !owner ||
            !x4_component_read_runtime_id_at(owner, &runtime, 8)) {
            continue;
        }
        moving++;
        if (*kept < BPART_BODIES) {
            bpart_entry *e = &entries[(*kept)++];
            e->key = world_identity_key(runtime, &klass);
            e->runtime = runtime;
            e->body = body;
            e->klass = (unsigned char)klass;
            e->record = bpart_record(owner, record);
            e->scene = (unsigned char)letter;
        }
    }
    return moving;
}

/* ---- One body's row ---- */

/* The words as they lie in memory: two PCs' rows are compared as text. */
static size_t bpart_words(char *out, const void *data, unsigned words) {
    size_t used = 0;
    for (unsigned i = 0; i < words; i++) {
        uint32_t word;
        memcpy(&word, (const unsigned char *)data + i * 4u, 4);
        used += (size_t)snprintf(out + used, 9, "%08x", word);
    }
    return used;
}
/* The shape that holds the parts: X4 wraps a ship's in one that sets the mass. */
static unsigned char *bpart_shape(const unsigned char *body, unsigned char *type, unsigned char *subtype) {
    unsigned char *shape = NULL;
    if (!x4_jolt_body_read_shape_at(body, &shape, 8)) {
        return NULL;
    }
    for (unsigned depth = 0; shape && depth < 4; depth++) {
        if (!x4_jolt_shape_read_type_at(shape, type, 1) ||
            !x4_jolt_shape_read_subtype_at(shape, subtype, 1)) {
            return NULL;
        }
        if (*type != X4_JOLT_SHAPE_TYPE_DECORATED) {
            return shape;
        }
        if (!x4_jolt_shape_read_decorated_inner_at(shape, &shape, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static size_t bpart_shape_text(const unsigned char *body, char *out, size_t capacity) {
    unsigned char type = 0, subtype = 0, *parts = NULL, centre[12] = {0};
    const unsigned char *shape = bpart_shape(body, &type, &subtype);
    uint64_t count = 0, sum = 0xcbf29ce484222325ull;
    char raw[BPART_RAW * 49u + 1u] = "", centre_text[25];
    size_t used = 0;
    if (!shape) {
        return (size_t)snprintf(out, capacity, "shape=none");
    }
    if (type != X4_JOLT_SHAPE_TYPE_COMPOUND) {
        return (size_t)snprintf(out, capacity, "shape=%u/%u", type, subtype);
    }
    if (!x4_jolt_compound_shape_read_centre_of_mass_at(shape, centre, sizeof(centre)) ||
        !x4_jolt_compound_shape_read_sub_shape_count_at(shape, &count, 8) ||
        !x4_jolt_compound_shape_read_sub_shapes_at(shape, &parts, 8) || (count && !parts)) {
        return (size_t)snprintf(out, capacity, "shape=%u/%u unread", type, subtype);
    }
    for (uint64_t i = 0; i < count && i < BPART_PARTS; i++) {
        unsigned char pose[24] = {0};
        (void)x4_jolt_sub_shape_read_pose_at(parts + i * X4_JOLT_COMPOUND_SHAPE_SUB_SHAPE_SIZE, pose,
                                             sizeof(pose));
        sum = path_det_fnv(sum, pose, sizeof(pose));
        if (i < BPART_RAW) {
            raw[used++] = i ? ',' : ' ';
            used += bpart_words(raw + used, pose, 6);
        }
    }
    bpart_words(centre_text, centre, 3);
    return (size_t)snprintf(out, capacity, "shape=%u/%u com=%s parts=%llu sum=%016llx%s", type, subtype,
                            centre_text, (unsigned long long)count, (unsigned long long)sum, raw);
}
static size_t bpart_row(const bpart_entry *e, char *out, size_t capacity) {
    unsigned char place[12] = {0}, turn[16] = {0}, motion = 0, *properties = NULL;
    uint32_t mass = 0;
    char place_text[25], turn_text[33], shape_text[BPART_ROW - 256u];
    (void)x4_jolt_body_read_position_at(e->body, place, sizeof(place));
    (void)x4_jolt_body_read_rotation_at(e->body, turn, sizeof(turn));
    (void)x4_jolt_body_read_motion_type_at(e->body, &motion, 1);
    if (x4_jolt_body_read_motion_properties_at(e->body, &properties, 8) && properties) {
        (void)x4_jolt_motion_properties_read_inverse_mass_at(properties, &mass, 4);
    }
    bpart_words(place_text, place, 3);
    bpart_words(turn_text, turn, 4);
    bpart_shape_text(e->body, shape_text, sizeof(shape_text));
    const int n =
            snprintf(out, capacity,
                     "BODY_PARTS key=%016llx id=%llx/%u rec=%u scene=%c m=%u at=%s rot=%s mass=%08x %s\n",
                     (unsigned long long)e->key, (unsigned long long)e->runtime, e->klass, e->record,
                     e->scene, motion, place_text, turn_text, mass, shape_text);
    return n > 0 && (size_t)n < capacity ? (size_t)n : 0;
}

/* ---- The rows ---- */

static size_t bpart_text(unsigned char *const *scenes, const char *letters, unsigned count, char *out,
                         size_t capacity) {
    static bpart_entry *entries;
    unsigned kept = 0, moving = 0, written = 0;
    size_t used = 0;
    if (!entries) {
        entries =
                VirtualAlloc(NULL, BPART_BODIES * sizeof(*entries), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
#ifdef SESSION_BUFFER
        SESSION_BUFFER(entries);
#endif
    }
    if (!entries || capacity < 2u * BPART_ROW) {
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        moving += bpart_collect(scenes[i], letters[i], entries, &kept);
    }
    qsort(entries, kept, sizeof(*entries), bpart_order);
    for (; written < kept && used + 2u * BPART_ROW < capacity; written++) {
        used += bpart_row(&entries[written], out + used, BPART_ROW);
    }
    const int n = snprintf(out + used, capacity - used, "BODY_PARTS_END scenes=%u moving=%u written=%u\n",
                           count, moving, written);
    return used + (n > 0 ? (size_t)n : 0);
}
static int lua_body_parts_rows(lua_State *L) {
    static char *text;
    unsigned char *scenes[1 + VSC_EXTRA], *main_scene = NULL;
    char letters[1 + VSC_EXTRA];
    unsigned count = 0;
    size_t used = 0;
    if (!text) {
        text = VirtualAlloc(NULL, BPART_TEXT_BYTES, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
#ifdef SESSION_BUFFER
        SESSION_BUFFER(text);
#endif
    }
    /* The cutscene's and the universe's scenes are this PC's own; the others every PC has. */
    if (read_local(X4P(X4_RVA_PHYSICS_SCENE_MAIN), &main_scene, 8) && main_scene) {
        scenes[count] = main_scene;
        letters[count++] = 'A';
    }
    for (unsigned i = 0; i < VSC_EXTRA; i++) {
        if (vsc_extra[i]) {
            scenes[count] = vsc_extra[i];
            letters[count++] = (char)('C' + i);
        }
    }
    if (accept_ui() && text && count) {
        used = bpart_text(scenes, letters, count, text, BPART_TEXT_BYTES);
    }
    if (used) {
        p_lua_pushlstring(L, text, used);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
