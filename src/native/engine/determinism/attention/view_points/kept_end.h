/* View points, part: how a question ends that a filter kept out.
 * SetAttention(object, 1) asks for the object's level (view_attention) and stops when the object has that level,
 * but only behind a second comparison: is the object active at this level? Slot 689 answers with what the nearest
 * ship or zone above stored when its own level was last set, slot 688 works it out now. Where the two differ, X4
 * tells the object anew as if its level had changed: a landing pad then takes its bodies down and makes them
 * again, with a new shared number.
 * A question the filters kept out came from one PC's camera or menus, so that PC alone did all this. X4's second
 * call is ours too: a kept question gets slot 689's answer again, the two agree and SetAttention ends. Every
 * other question gets X4's own answer.
 * Status: kept_ends=ended/unlike[@step:object:level] (this PC's own), owed=slot:count:object:level:stored:now,..
 * (around each player, up to the sector, the objects whose two answers differ: the same on every PC). */
#ifndef X4MP_RUST_VIEW_POINTS

/* X4's answer to "is it active at this level?": the object, the level, whose parents are asked (0: the
 * simulation's, 1: the picture's). X4 compares the low byte. */
typedef uint8_t (*view_active_fn)(x4_component object, int level, int picture);

static _Thread_local x4_component view_kept_object; /* this thread's kept question, until its SetAttention ends */
static struct {
    volatile LONG64 ended, unlike;
    uint64_t last_tick, last_id;
    int last_level;
} view_kept_ends;

static view_active_fn view_active_rule(x4_component object, unsigned slot) {
    return (view_active_fn)(*(void ***)object.raw)[slot];
}
/* X4's rewritten call of slot 688 in SetAttention. Any thread. */
static uint8_t view_active_answer(x4_component object, int level, int picture) {
    const uint8_t now = view_active_rule(object, X4_SLOT_COMPONENT_ACTIVE_AT)(object, level, picture);
    if (!x4_same(view_kept_object, object)) {
        return now;
    }
    view_kept_object = x4_component_none();
    const uint8_t stored = view_active_rule(object, X4_SLOT_COMPONENT_STORED_ACTIVE)(object, level, picture);
    InterlockedIncrement64(&view_kept_ends.ended);
    if (stored != now) {
        const x4_u64 id = x4_component_runtime_id(object);
        InterlockedIncrement64(&view_kept_ends.unlike);
        view_kept_ends.last_tick = stats.issued;
        view_kept_ends.last_id = id.ok ? id.value : 0;
        view_kept_ends.last_level = level;
    }
    return stored;
}

/* ---- The status row's two fields ---- */

/* Appends kept_ends= behind the row's first n characters, whole or not at all; the row's new length. */
static int view_kept_text(char *out, size_t capacity, int n) {
    int more;
    if (view_kept_ends.unlike) {
        more = snprintf(out + n, capacity - (size_t)n, " kept_ends=%llu/%llu@%llu:%llx:%u",
                        (unsigned long long)view_kept_ends.ended, (unsigned long long)view_kept_ends.unlike,
                        (unsigned long long)view_kept_ends.last_tick, (unsigned long long)view_kept_ends.last_id,
                        (unsigned)view_kept_ends.last_level);
    } else {
        more = snprintf(out + n, capacity - (size_t)n, " kept_ends=%llu/%llu",
                        (unsigned long long)view_kept_ends.ended, (unsigned long long)view_kept_ends.unlike);
    }
    if (more > 0 && (size_t)(n + more) < capacity) {
        return n + more;
    }
    out[n] = 0;
    return n;
}
/* The object's answer for its simulation parents, its function read with the guard; 0: unreadable. */
static int view_active_read(x4_component object, unsigned slot, int level, uint8_t *answer) {
    void **vtable = NULL;
    view_active_fn rule = NULL;
    if (!read_local((const void *)object.raw, &vtable, 8) || !vtable ||
        !read_local(vtable + slot, &rule, 8) || !rule) {
        return 0;
    }
    *answer = rule(object, level, 0);
    return 1;
}
/* From a slot's place up to its sector: how many objects' two answers differ; the innermost one as
 * ":count:object:level:stored:now" (empty: none). */
static void view_owed_find(x4_component place, char *text, size_t capacity) {
    unsigned count = 0;
    uint64_t id = 0;
    int first_level = 0;
    uint8_t first_stored = 0, first_now = 0;
    x4_component object = place;
    text[0] = 0;
    for (unsigned depth = 0; depth < VIEW_CHAIN_DEPTH && !x4_is_null(object); ++depth) {
        const x4_bool sector = x4_component_is_class(object, X4_CLASS_SECTOR);
        if (!sector.ok || sector.value) {
            break;
        }
        const x4_u8 inside = x4_component_in_universe(object);
        const x4_i32 level = x4_component_attention(object);
        uint8_t stored, now;
        if (inside.ok && inside.value && level.ok &&
            view_active_read(object, X4_SLOT_COMPONENT_STORED_ACTIVE, level.value, &stored) &&
            view_active_read(object, X4_SLOT_COMPONENT_ACTIVE_AT, level.value, &now) && stored != now &&
            !count++) {
            const x4_u64 runtime = x4_component_runtime_id(object);
            id = runtime.ok ? runtime.value : 0;
            first_level = level.value;
            first_stored = stored;
            first_now = now;
        }
        x4_component parent = x4_component_none();
        if (!x4_component_read_parent(object, &parent)) {
            break;
        }
        object = parent;
    }
    if (count) {
        snprintf(text, capacity, ":%u:%llx:%d:%u:%u", count, (unsigned long long)id, first_level,
                 (unsigned)first_stored, (unsigned)first_now);
    }
}
/* Appends owed= as view_kept_text does. */
static int view_owed_text(char *out, size_t capacity, int n) {
    int end = n + snprintf(out + n, capacity - (size_t)n, " owed=");
    unsigned any = 0;
    for (unsigned slot = 1; slot <= PILOT_SLOTS && (size_t)end < capacity; ++slot) {
        char one[64];
        view_owed_find(view_slot_parent(slot), one, sizeof(one));
        if (one[0]) {
            end += snprintf(out + end, capacity - (size_t)end, "%s%u%s", any++ ? "," : "", slot, one);
        }
    }
    if (!any && (size_t)end < capacity) {
        end += snprintf(out + end, capacity - (size_t)end, "-");
    }
    if ((size_t)end < capacity) {
        return end;
    }
    out[n] = 0;
    return n;
}
#endif
