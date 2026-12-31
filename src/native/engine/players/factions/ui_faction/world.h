/* UI faction, part: the rule managers and the player entity, read only. */

/* ---- The world, read only ---- */

static int uifac_ptr(const unsigned char *at, unsigned char **out) {
    *out = NULL;
    return read_local(at, out, 8);
}
static int uifac_tree_key(const unsigned char *node, int32_t *key) {
    return read_local(node + UIFAC_N_KEY, key, sizeof(*key));
}
/* The rule manager of a kind; NULL when unreadable. */
static unsigned char *uifac_manager(unsigned kind) {
    unsigned char *m = NULL;
    return kind >= 1 && kind < UIFAC_KINDS && uifac_ptr(X4B(pnat_base, uifac_manager_rva[kind]), &m) ? m
                                                                                                     : NULL;
}
/* The rule `id` of a manager as X4's own lookups find it: 1 and its owner, 0 none, -1 unreadable. */
static int uifac_rule_owner(unsigned kind, int32_t id, void **owner) {
    unsigned char *m = uifac_manager(kind), *node = NULL, *cand, *value = NULL;
    int32_t key = 0;
    *owner = NULL;
    if (!m || !uifac_ptr(m + UIFAC_M_ROOT, &node)) {
        return -1;
    }
    cand = m + UIFAC_M_HEADER;
    for (unsigned depth = 0; node; depth++) {
        if (depth > UIFAC_DEPTH_MAX || !uifac_tree_key(node, &key)) {
            return -1;
        }
        if (key < id) {
            if (!uifac_ptr(node + UIFAC_N_RIGHT, &node)) {
                return -1;
            }
        } else {
            cand = node;
            if (!uifac_ptr(node + UIFAC_N_LEFT, &node)) {
                return -1;
            }
        }
    }
    if (cand == m + UIFAC_M_HEADER) {
        return 0;
    }
    if (!uifac_tree_key(cand, &key)) {
        return -1;
    }
    if (id < key) {
        return 0;
    }
    if (!uifac_ptr(cand + UIFAC_N_VALUE, &value)) {
        return -1;
    }
    if (!value) {
        return 0;
    }
    return uifac_ptr(value, (unsigned char **)owner) ? 1 : -1;
}
/* In-order successor, with the same bounded walk for rules and notification types. */
static int uifac_tree_next(unsigned char *node, unsigned char **out) {
    unsigned char *next = NULL;
    if (!uifac_ptr(node + UIFAC_N_RIGHT, &next)) {
        return 0;
    }
    if (next) {
        node = next;
        for (unsigned d = 0;; d++) {
            unsigned char *left = NULL;
            if (d > UIFAC_DEPTH_MAX || !uifac_ptr(node + UIFAC_N_LEFT, &left)) {
                return 0;
            }
            if (!left) {
                break;
            }
            node = left;
        }
    } else {
        unsigned char *parent = NULL, *child = node, *left = NULL;
        for (unsigned d = 0;; d++) {
            if (d > UIFAC_DEPTH_MAX || !uifac_ptr(child, &parent) || !parent ||
                !uifac_ptr(parent + UIFAC_N_LEFT, &left)) {
                return 0;
            }
            if (left == child) {
                break;
            }
            child = parent;
        }
        node = parent;
    }
    *out = node;
    return 1;
}
/* The company whose fleet lists the fleet unit `number` (alike on every PC); NULL: no fleet does, or the map cannot be
 * read. The head keeps the least node where a node keeps its key. */
static void *uifac_unit_company(uint64_t number) {
    unsigned char *head = NULL, *node = NULL, *company = NULL;
    if (!uifac_ptr(X4B(pnat_base, UIFAC_FLEETS), &head) || !number || !head ||
        !uifac_ptr(head + UIFAC_N_KEY, &node)) {
        return NULL;
    }
    for (unsigned steps = 0; node && node != head && steps <= UIFAC_TREE_MAX; steps++) {
        unsigned char *unit = NULL, *end = NULL;
        if (!uifac_ptr(node + UIFAC_FLEET_UNITS, &unit) || !uifac_ptr(node + UIFAC_FLEET_UNITS_END, &end)) {
            return NULL;
        }
        for (; unit != end && steps <= UIFAC_TREE_MAX; unit += 8, steps++) {
            uint64_t listed = 0;
            if (!read_local(unit, &listed, 8)) {
                return NULL;
            }
            if (listed == number) {
                return uifac_ptr(node + UIFAC_FLEET_COMPANY, &company) ? company : NULL;
            }
        }
        if (!uifac_tree_next(node, &node)) {
            return NULL;
        }
    }
    return NULL;
}

/* A manager's counter and size, and how many of its rules each slot's faction owns, by the lister's in-order
 * walk. 1, or 0 when it cannot be read. */
static int uifac_walk(unsigned kind, void *const factions[PILOT_SLOTS], unsigned counts[PILOT_SLOTS],
                      int32_t *counter, uint64_t *size) {
    unsigned char *m = uifac_manager(kind), *header, *node = NULL;
    memset(counts, 0, sizeof(unsigned) * PILOT_SLOTS);
    *counter = 0;
    *size = 0;
    if (!m || !read_local(m, counter, 4) || !read_local(m + UIFAC_M_SIZE, size, 8) ||
        !uifac_ptr(m + UIFAC_M_LEFTMOST, &node)) {
        return 0;
    }
    header = m + UIFAC_M_HEADER;
    for (unsigned steps = 0; node && node != header; steps++) {
        unsigned char *value = NULL, *owner = NULL;
        if (steps > UIFAC_TREE_MAX || steps > *size || !uifac_ptr(node + UIFAC_N_VALUE, &value)) {
            return 0;
        }
        if (value && !uifac_ptr(value, &owner)) {
            return 0;
        }
        for (unsigned s = 0; s < PILOT_SLOTS; s++) {
            if (factions[s] && owner == (unsigned char *)factions[s]) {
                ++counts[s];
            }
        }
        if (!uifac_tree_next(node, &node)) {
            return 0;
        }
    }
    return 1;
}
/* Hash each key and both flag bytes in tree order. A missing manager differs from a failed read. */
static int uifac_notify(unsigned *count, unsigned *on, uint32_t *hash) {
    unsigned char *m = NULL, *node = NULL;
    uint64_t size = 0;
    *count = *on = 0;
    *hash = 2166136261u;
    if (!uifac_ptr(X4B(pnat_base, UIFAC_NOTIFY), &m)) {
        return 0;
    }
    if (!m) {
        return -1;
    }
    if (!read_local(m + UIFAC_M_SIZE, &size, 8) || !uifac_ptr(m + UIFAC_M_LEFTMOST, &node)) {
        return 0;
    }
    unsigned char *header = m + UIFAC_M_HEADER;
    for (unsigned steps = 0; node && node != header; steps++) {
        int32_t key = 0;
        unsigned char *flags = NULL, bytes[6] = {0};
        if (steps > UIFAC_TREE_MAX || steps >= size || !uifac_tree_key(node, &key) ||
            !uifac_ptr(node + UIFAC_NOTIFY_FLAGS, &flags) || !flags || !read_local(flags, bytes + 4, 2)) {
            return 0;
        }
        memcpy(bytes, &key, sizeof(key));
        for (unsigned i = 0; i < sizeof(bytes); i++) {
            *hash = (*hash ^ bytes[i]) * 16777619u;
        }
        ++*count;
        if (bytes[4]) {
            ++*on;
        }
        if (!uifac_tree_next(node, &node)) {
            return 0;
        }
    }
    return *count == size ? 1 : 0;
}

/* X4's own player (the canonical one, the simulation's): its settings; 0 without one. */
static int uifac_entity(unsigned char flags[3], uint32_t *loadout) {
    unsigned char *game = NULL, *player = NULL;
    if (pss_entity_own(flags, loadout)) {
        return 1; /* a settings scope holds a slot's values in the fields: X4's own, saved */
    }
    if (!uifac_ptr(X4B(pnat_base, UIFAC_GAME), &game) || !game ||
        !uifac_ptr(game + UIFAC_GAME_PLAYER, &player) || !player) {
        return 0;
    }
    return read_local(player + UIFAC_E_SHIPS_WAIT, &flags[0], 1) &&
           read_local(player + UIFAC_E_TAXI_WAITS, &flags[1], 1) &&
           read_local(player + UIFAC_E_LOOP_RESERVE, &flags[2], 1) &&
           read_local(player + UIFAC_E_LOADOUT, loadout, 4);
}
