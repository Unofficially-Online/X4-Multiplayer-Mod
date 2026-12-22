/* Read both trigger lists for a part. The probe shares this walk with the C apply.
 * A changed list may end the walk early. Cap nodes, rows and entries independently. */
typedef void (*uics_memory_fn)(uics_part_object context, unsigned list, unsigned char *component,
                               unsigned char *entry);

static int uics_group_none(int *none) {
    if (uics_group_none_tested) {
        *none = uics_group_none_test;
        return 1;
    }
    return pnat_base && uics_part_read(X4B(pnat_base, UICS_GROUP_NONE), none, 4);
}

static int uics_memory_walk(unsigned char *player, unsigned char *component, uics_memory_fn visit,
                            uics_part_object context) {
    unsigned char *head = NULL, *node = NULL;
    unsigned nodes = 0, rows = 0, entries = 0;
    if (!player || !x4_player_read_interactables_at(player, &head, 8) || !head ||
        !uics_part_read(head, &node, 8)) {
        return 0;
    }
    while (node && node != head) {
        if (++nodes > UICS_MEMORY_BOUND) {
            return -1;
        }
        for (unsigned list = 0; list < 2; list++) {
            unsigned char *vector = NULL, *span[2];
            if (!uics_part_read(node + UICS_MEMORY_LISTS + 8u * list, &vector, 8) || !vector ||
                !uics_part_read(vector, span, sizeof(span))) {
                continue;
            }
            for (unsigned char *item = span[0]; item && item < span[1]; item += 32) {
                unsigned char *row[3];
                if (++rows > UICS_MEMORY_BOUND || !uics_part_read(item, row, sizeof(row))) {
                    return -1;
                }
                if (!row[0] || (component && row[0] != component)) {
                    continue;
                }
                for (unsigned char *entry = row[1]; entry && entry < row[2]; entry += UICS_MEMORY_STRIDE) {
                    if (++entries > UICS_MEMORY_BOUND) {
                        return -1;
                    }
                    visit(context, list, row[0], entry);
                }
            }
        }
        if (!uics_part_read(node, &node, 8)) {
            return -1;
        }
    }
    return (int)entries;
}

/* The read-only part_look probe lists each group member and marks the two engine lookup results. */
typedef struct {
    unsigned char *record, *found[2];
    int none;
    char *out;
    size_t capacity;
    int n;
    unsigned shown;
} uics_group_look;

static void uics_group_show(uics_part_object context, unsigned list, unsigned char *component,
                            unsigned char *entry) {
    uics_group_look *const look = context;
    unsigned char head[32], *rec = NULL, *box = NULL;
    uint64_t hash = 0;
    (void)component;
    if (look->n < 0 || (size_t)look->n >= look->capacity || !uics_part_read(entry, head, sizeof(head))) {
        return;
    }
    memcpy(&rec, head, 8);
    if (!uics_group_member(look->record, rec, look->none)) {
        return;
    }
    if (!rec || !uics_part_read(rec + UICS_RECORD_HASH, &hash, 8)) {
        hash = 0;
    }
    memcpy(&box, head + 8, 8);
    const int m =
            snprintf(look->out + look->n, look->capacity - (size_t)look->n, "%s%c%08x=%d/%d/%d/%d%s%s%s",
                     look->shown ? "," : "", list ? 'B' : 'A', (unsigned)hash,
                     uics_entry_int(head, UICS_ENTRY_STATE), uics_entry_int(head, UICS_ENTRY_QUEUED),
                     uics_entry_int(head, UICS_ENTRY_COUNT), head[UICS_ENTRY_LOCKED], box ? "x" : "",
                     entry == look->found[0] ? "a" : "", entry == look->found[1] ? "b" : "");
    look->n = m > 0 ? look->n + m : -1;
    look->shown++;
}

static void uics_group_records(uics_group_look *look, unsigned char *component) {
    unsigned char *template_ = NULL, *begin = NULL, *end = NULL;
    if (!uics_part_read(component + UICS_TEMPLATE, &template_, 8) || !template_ ||
        !x4_std_vector_read_begin_at(template_ + UICS_TEMPLATE_RECORDS, &begin, 8) ||
        !x4_std_vector_read_end_at(template_ + UICS_TEMPLATE_RECORDS, &end, 8) || !begin || end <= begin ||
        (size_t)(end - begin) / UICS_RECORD_SIZE > UICS_MEMORY_BOUND) {
        return;
    }
    for (unsigned char *r = begin; r < end && look->n > 0 && (size_t)look->n < look->capacity;
         r += UICS_RECORD_SIZE) {
        uint64_t hash = 0, flags = 0;
        unsigned char *animation = NULL;
        if (!uics_group_member(look->record, r, look->none) ||
            !uics_part_read(r + UICS_RECORD_HASH, &hash, 8) ||
            !uics_part_read(r + UICS_RECORD_FLAGS, &flags, 8)) {
            continue;
        }
        (void)uics_part_read(r + UICS_RECORD_GROUP + 8, &animation, 8);
        const int m = snprintf(look->out + look->n, look->capacity - (size_t)look->n, "%s%08x:%d:%d",
                               look->shown++ ? "," : "", (unsigned)hash, (flags & UICS_RECORD_ABOVE) != 0,
                               animation != NULL);
        look->n = m > 0 ? look->n + m : -1;
    }
}

static int uics_group_lookups(uics_group_look *look, unsigned char *player, unsigned char *component) {
    int fault = 0;
    look->found[0] = look->found[1] = NULL;
    if (uics_entry_test) {
        uint64_t flags = 0;
        (void)uics_part_read(look->record + UICS_RECORD_FLAGS, &flags, 8);
        look->found[(flags & UICS_RECORD_ABOVE) ? 1 : 0] = uics_entry_test(player, component, look->record);
    } else if (uics_parts_pinned) {
        __try {
            look->found[0] = uics_entry_fns[0](player, component, look->record);
            look->found[1] = uics_entry_fns[1](player, component, look->record);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
    }
    return fault;
}

static int uics_group_text(unsigned char *component, unsigned char *record, char *out, size_t capacity) {
    uics_group_look look = {.record = record, .out = out, .capacity = capacity};
    int group = 0;
    if (!component || !record || !capacity || !uics_group_none(&look.none) ||
        !x4_connection_read_group_at(record, &group, 4)) {
        return 0;
    }
    look.n = snprintf(out, capacity, "g=%x none=%d recs=", (unsigned)group, group == look.none);
    uics_group_records(&look, component);
    for (unsigned k = 1; k <= PILOT_SLOTS && look.n > 0 && (size_t)look.n < capacity; k++) {
        unsigned char *const player = uics_slot_player(k);
        if (!player) {
            continue;
        }
        const int fault = uics_group_lookups(&look, player, component);
        const int m = snprintf(out + look.n, capacity - (size_t)look.n, " %s%u:", k == 1 ? "p" : "s", k);
        if (m <= 0) {
            return 0;
        }
        look.n += m;
        look.shown = 0;
        const int walked = uics_memory_walk(player, component, uics_group_show, &look);
        if (look.n <= 0 || (size_t)look.n >= capacity) {
            break;
        }
        const int t = snprintf(out + look.n, capacity - (size_t)look.n, "%s%s%s", look.shown ? "" : "-",
                               walked < 0 ? "!cut" : "", fault ? "!fault" : "");
        look.n = t >= 0 ? look.n + t : -1;
    }
    if (look.n <= 0 || (size_t)look.n >= capacity) {
        out[capacity - 1] = 0;
        return (int)strlen(out);
    }
    return look.n;
}
