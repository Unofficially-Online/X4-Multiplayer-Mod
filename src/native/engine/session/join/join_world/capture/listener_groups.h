/* Status lstn_groups= (below); 0 while this part is Rust. */
static uint32_t join_lstn_found, join_lstn_shared;
static uint64_t join_lstn_group_written, join_lstn_group_equal, join_lstn_group_missing;
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the script groups among LSTN's listeners. Included by session/join/join_world.h only. */

/* A script group (Scripts::ScriptGroupRef) listens on its members and hands each event on to its own listeners, per event
 * type in the order they registered (its slot 4, 0xc9d360). A load registers both anew in its own order, the groups on
 * their members and the scripts on the groups, so cues that wait on groups ran in another order on the joiner. X4 gives a
 * group a new number at each load and saves none, so a group is named here by what both sides have: its members and its
 * listeners, whatever their order. Only groups somebody listens on are named; a name two groups share names neither.
 * In the package a named group is a listener of kind 0 without a flag, the name its owner; a group's own list has the
 * name as its source and JOIN_LSTN_GROUPED in its type. Status lstn_groups=: groups named, names shared by two, group
 * lists written, equal, missing. */
#define JOIN_LSTN_GROUP_VT 0x2c082f0u /* Scripts::ScriptGroupRef */
#define JOIN_LSTN_GROUP_HEAD 0x6cf2820u /* X4's list of all groups */
#define JOIN_LSTN_GROUP_NEXT 0x30u
#define JOIN_LSTN_GROUP_MEMBERS 0x38u /* {begin, end}: pointers to components */
#define JOIN_LSTN_GROUP_TREE 0x50u /* its listeners by type: +8 the root, +0x20 the first node, +0x28 the count */
#define JOIN_LSTN_NODE_TYPE 0x20u
#define JOIN_LSTN_NODE_LISTENER 0x28u
#define JOIN_LSTN_GROUP_WALK 4000000u
#define JOIN_LSTN_GROUP_LISTENERS 65536u
#define JOIN_LSTN_GROUPED 0x80000000u /* in a record's type: the list of a group */
#define JOIN_LSTN_GROUP 5u /* the kind here, never in a record */
#define JOIN_LSTN_NOTES 64u
typedef struct {
    unsigned char *group;
    uint64_t name;
} join_lstn_group;
static join_lstn_group *join_lstn_known, *join_lstn_names; /* by address; by name */
static uint32_t join_lstn_nknown, join_lstn_nnames, join_lstn_notes;
static uint64_t join_lstn_over; /* capture/listeners_1.h */
static unsigned char *join_lstn_head_test; /* tests only: the place of X4's list head */

static uint64_t join_lstn_mix(uint64_t h, uint64_t v) {
    h = (h ^ v) * 0x9e3779b97f4a7c15ull;
    return (h ^ (h >> 31)) * 0xff51afd7ed558ccdull;
}
/* The next node of a group's tree in order; its header after the last, NULL unread. */
static unsigned char *join_lstn_after(unsigned char *node) {
    unsigned char *at = NULL, *next = NULL;
    if (!join_read(node + 0x10, &at, 8)) {
        return NULL;
    }
    if (at) {
        for (unsigned d = 0; d < 128u; d++) {
            if (!join_read(at + 8, &next, 8)) {
                return NULL;
            }
            if (!next) {
                return at;
            }
            at = next;
        }
        return NULL;
    }
    for (unsigned d = 0; d < JOIN_LSTN_GROUP_LISTENERS; d++) {
        if (!join_read(node, &at, 8) || !at || !join_read(at + 8, &next, 8)) {
            return NULL;
        }
        if (next == node) {
            return at;
        }
        node = at;
    }
    return NULL;
}
/* A group's name; 0: nobody listens on it, or it was not read whole. */
static uint64_t join_lstn_group_name(const join_engine *e, unsigned char *group) {
    unsigned char *const header = group + JOIN_LSTN_GROUP_TREE, *node = NULL;
    uintptr_t m[2] = {0, 0};
    uint64_t count = 0, members = 0, listeners = 0, seen = 0;
    if (!join_read(header + 0x28, &count, 8) || !count || count > JOIN_LSTN_GROUP_LISTENERS ||
        !join_read(group + JOIN_LSTN_GROUP_MEMBERS, m, 16) || m[1] < m[0] || ((m[1] - m[0]) & 7u) ||
        !join_read(header + 0x20, &node, 8)) {
        return 0;
    }
    for (uintptr_t p = m[0]; p < m[1]; p += 8u) {
        unsigned char *member = NULL;
        uint64_t runtime = 0;
        unsigned klass;
        if (!join_read((void *)p, &member, 8) || !member || !join_read(member + 8, &runtime, 8)) {
            return 0;
        }
        members += join_lstn_mix(0x6du, join_key(runtime, &klass));
    }
    for (; node && node != header && seen < count; node = join_lstn_after(node), seen++) {
        unsigned char *l = NULL;
        uint32_t type = 0;
        uint64_t owner = 0, script = 0;
        if (!join_read(node + JOIN_LSTN_NODE_TYPE, &type, 4) || !join_read(node + JOIN_LSTN_NODE_LISTENER, &l, 8)) {
            return 0;
        }
        const unsigned kind = join_lstn_key(e, l, &owner, &script);
        listeners += join_lstn_mix(join_lstn_mix(join_lstn_mix(type, kind), kind ? owner : 0), script);
    }
    if (node != header || seen != count) {
        return 0;
    }
    const uint64_t name = join_lstn_mix(join_lstn_mix((m[1] - m[0]) / 8u, members), listeners);
    return name ? name : 1u;
}
static int join_lstn_group_by_name(const void *a, const void *b) {
    const join_lstn_group *x = a, *y = b;
    return x->name < y->name ? -1 : x->name > y->name;
}
static int join_lstn_group_by_place(const void *a, const void *b) {
    const join_lstn_group *x = a, *y = b;
    return x->group < y->group ? -1 : x->group > y->group;
}
static void join_lstn_groups_forget(void) {
    free(join_lstn_known);
    free(join_lstn_names);
    join_lstn_known = join_lstn_names = NULL;
    join_lstn_nknown = join_lstn_nnames = 0;
}
/* Every group somebody listens on, by address and by name. */
static void join_lstn_groups_find(const join_engine *e) {
    uint32_t cap = 0;
    uintptr_t vt = 0;
    unsigned char *g = NULL;
    join_lstn_groups_forget();
    join_lstn_shared = 0;
    (void)join_read(join_lstn_head_test ? join_lstn_head_test : X4P(JOIN_LSTN_GROUP_HEAD), &g, 8);
    for (uint32_t i = 0; g && i < JOIN_LSTN_GROUP_WALK; i++) {
        if (!join_read(g, &vt, 8) || vt != (uintptr_t)X4P(JOIN_LSTN_GROUP_VT)) {
            break;
        }
        const join_lstn_group x = {g, join_lstn_group_name(e, g)};
        if (x.name && !JOIN_PUSH(join_lstn_names, join_lstn_nnames, cap, x)) {
            break;
        }
        if (!join_read(g + JOIN_LSTN_GROUP_NEXT, &g, 8)) {
            break;
        }
    }
    if (join_lstn_nnames > 1) {
        qsort(join_lstn_names, join_lstn_nnames, sizeof(*join_lstn_names), join_lstn_group_by_name);
    }
    uint32_t k = 0;
    for (uint32_t i = 0; i < join_lstn_nnames;) {
        uint32_t j = i + 1u;
        while (j < join_lstn_nnames && join_lstn_names[j].name == join_lstn_names[i].name) {
            ++j;
        }
        if (j == i + 1u) {
            join_lstn_names[k++] = join_lstn_names[i];
        } else {
            ++join_lstn_shared;
        }
        i = j;
    }
    join_lstn_nnames = k;
    if (k && (join_lstn_known = malloc((size_t)k * sizeof(*join_lstn_known))) != NULL) {
        memcpy(join_lstn_known, join_lstn_names, (size_t)k * sizeof(*join_lstn_known));
        qsort(join_lstn_known, k, sizeof(*join_lstn_known), join_lstn_group_by_place);
        join_lstn_nknown = k;
    }
}
/* join_lstn_key, and a named group. */
static unsigned join_lstn_named(const join_engine *e, unsigned char *l, uint64_t *owner, uint64_t *script) {
    const unsigned kind = join_lstn_key(e, l, owner, script);
    if (!kind && join_lstn_nknown) {
        const join_lstn_group want = {l, 0};
        const join_lstn_group *const x = bsearch(&want, join_lstn_known, join_lstn_nknown, sizeof(want),
                                                 join_lstn_group_by_place);
        if (x) {
            *owner = x->name;
            *script = 0;
            return JOIN_LSTN_GROUP;
        }
    }
    return kind;
}
static void join_lstn_record(join_lstn_rec *r, const join_engine *e, unsigned char *l) {
    const unsigned kind = join_lstn_named(e, l, &r->owner, &r->script);
    r->flags = !kind || !r->owner ? 1u /* JOIN_LSTN_UNMAPPED */ : 0u;
    r->kind = kind == JOIN_LSTN_GROUP ? 0u : kind;
}
static unsigned join_lstn_kind(const join_lstn_rec *r) {
    return r->kind || r->flags ? r->kind : JOIN_LSTN_GROUP;
}
/* These may stand in one list more than once: each place is taken once. */
static int join_lstn_many(unsigned kind) {
    return kind == JOIN_LSTN_CUE || kind == JOIN_LSTN_GROUP;
}
/* The listeners of one type of the group of that name: they and the places that hold them; the count. */
static uint32_t join_lstn_group_list(uint64_t name, uint32_t type, unsigned char **l, uintptr_t *at, uint32_t max) {
    const join_lstn_group want = {NULL, name};
    const join_lstn_group *const x = join_lstn_nnames ? bsearch(&want, join_lstn_names, join_lstn_nnames, sizeof(want),
                                                                join_lstn_group_by_name)
                                                      : NULL;
    unsigned char *const header = x ? x->group + JOIN_LSTN_GROUP_TREE : NULL, *node = NULL;
    uint32_t n = 0;
    if (!x || !join_read(header + 0x20, &node, 8)) {
        return 0;
    }
    for (uint32_t i = 0; node && node != header && i < JOIN_LSTN_GROUP_LISTENERS; i++, node = join_lstn_after(node)) {
        uint32_t have = 0;
        if (!join_read(node + JOIN_LSTN_NODE_TYPE, &have, 4) || have > type) {
            break;
        }
        if (have == type) {
            if (n >= max) {
                ++join_lstn_over;
                return 0;
            }
            if (!join_read(node + JOIN_LSTN_NODE_LISTENER, &l[n], 8)) {
                return 0;
            }
            at[n++] = (uintptr_t)(node + JOIN_LSTN_NODE_LISTENER);
        }
    }
    return n;
}
/* What one side alone has in a list, by name (crash note JOIN_LSTN, the first of an admission). */
static void join_lstn_note(const char *side, const join_lstn_rec *g, unsigned kind, uint64_t owner, uint64_t script) {
    char row[240];
    if (join_lstn_notes >= JOIN_LSTN_NOTES) {
        return;
    }
    ++join_lstn_notes;
    const int n = snprintf(row, sizeof(row),
                           "JOIN_LSTN side=%s source=%016llx type=%x kind=%u owner=%016llx script=%016llx\r\n", side,
                           (unsigned long long)g->source, g->type, kind, (unsigned long long)owner,
                           (unsigned long long)script);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
#endif
