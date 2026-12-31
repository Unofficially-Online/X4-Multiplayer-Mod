/* Gravidar wide, part: 'sort', one sector entry planned and permuted in place. */

/* One sector entry: plan the order (or take the kept plan), permute in place, keep what the settle needs.
 * 1 done, 0 failure. index: the entry's place in the worker's vector; plans: gwide_plan_usable's answer. */
static int gwide_sort_record(uintptr_t record, unsigned index, int plans) {
    uintptr_t g[2];
    if (!gwide_vector((const void *)(record + 8), GWIDE_GROUP, GWIDE_GROUPS_MAX, g)) {
        return 0;
    }
    unsigned n = (unsigned)((g[1] - g[0]) / GWIDE_GROUP);
    unsigned char *groups = (unsigned char *)g[0];
    if (n < 2) {
        return 1;
    }
    if (n > GWIDE_SORT_SCRATCH || gwide_sorted_count == GWIDE_SORT_SECTORS ||
        gwide_perm_used + n > GWIDE_SORT_GROUPS) {
        gwide_stage = "sort_capacity";
        return 0;
    }
    uint32_t *perm = gwide_perm + gwide_perm_used;
    if (!gwide_gather(groups, n, gwide_now_runtime)) {
        gwide_stage = "sort_zone";
        return 0;
    }
    gwide_plan_t *plan = plans && index < GWIDE_PLANS ? &gwide_plans[index] : NULL;
    unsigned moved = 0;
    int kept = 0;
    if (plan && plan->n == n && !memcmp(gwide_plan_runtime + plan->first, gwide_now_runtime, (size_t)n * 8)) {
        const uint64_t *keys = gwide_plan_key + plan->first;
        const uint8_t *classes = gwide_plan_class + plan->first;
        kept = 1;
        if (plan->generation != gwide_plan_generation) {
            if (gwide_plan_unsaved[index]) {
                for (unsigned i = 0; i < n && kept; i++) {
                    if (classes[i] != WORLD_KEY_SAVED) {
                        unsigned klass = WORLD_KEY_NONE;
                        const uint64_t key = gwide_key_of(gwide_now_runtime[i], &klass);
                        ++gwide_plan_asks;
                        if (key != keys[i] || klass != classes[i]) {
                            kept = 0;
                        }
                    }
                }
            }
            if (kept) {
                plan->generation = gwide_plan_generation;
            }
        }
        if (kept) {
            moved = plan->moved;
            if (moved) {
                memcpy(perm, gwide_plan_perm + plan->first, (size_t)n * 4);
                for (unsigned i = 0; i < n; i++) {
                    if (classes[perm[i]] != WORLD_KEY_NONE) {
                        gwide_order_hash =
                                (gwide_order_hash ^ ((uint64_t)classes[perm[i]] << 62 ^ keys[perm[i]])) *
                                0x100000001b3ULL;
                    }
                }
            } else {
                for (unsigned i = 0; i < n; i++) {
                    if (classes[i] != WORLD_KEY_NONE) {
                        gwide_order_hash =
                                (gwide_order_hash ^ ((uint64_t)classes[i] << 62 ^ keys[i])) * 0x100000001b3ULL;
                    }
                }
            }
            gwide_unmapped += plan->unnamed;
            gwide_unnamed_now += plan->unnamed;
            ++gwide_plan_hits;
        }
    }
    if (!kept) {
        unsigned unnamed = 0;
        uint8_t has_unsaved = 0;
        if (plan) {
            plan->n = 0;
            ++gwide_plan_misses;
        }
        for (unsigned i = 0; i < n; i++) {
            unsigned klass = WORLD_KEY_NONE;
            gwide_keys[i] = gwide_key_of(gwide_now_runtime[i], &klass);
            gwide_classes[i] = (uint8_t)klass;
            perm[i] = i;
            if (klass != WORLD_KEY_SAVED) {
                has_unsaved = 1;
                if (klass == WORLD_KEY_NONE) {
                    ++unnamed;
                }
            }
        }
        gwide_unmapped += unnamed;
        gwide_unnamed_now += unnamed;
        if (unnamed > 1) {
            gwide_part_equals(n);
        }
        gwide_sort_perm(perm, n);
        for (unsigned i = 0; i < n; i++) {
            if (i && !gwide_before(perm[i - 1], perm[i])) {
                gwide_stage = "sort_collision";
                return 0;
            }
            if (gwide_classes[perm[i]] != WORLD_KEY_NONE) {
                gwide_order_hash =
                        (gwide_order_hash ^ ((uint64_t)gwide_classes[perm[i]] << 62 ^ gwide_keys[perm[i]])) *
                        0x100000001b3ULL;
            }
            if (perm[i] != i) {
                ++moved;
            }
        }
        if (plan) {
            if (plan->cap < n) {
                if (gwide_plan_used + n > GWIDE_PLAN_POOL) {
                    gwide_plan_flush(); /* every plan goes; they come back as their sectors sort */
                }
                plan->first = gwide_plan_used;
                plan->cap = n;
                gwide_plan_used += n;
            }
            memcpy(gwide_plan_runtime + plan->first, gwide_now_runtime, (size_t)n * 8);
            memcpy(gwide_plan_key + plan->first, gwide_keys, (size_t)n * 8);
            memcpy(gwide_plan_class + plan->first, gwide_classes, n);
            memcpy(gwide_plan_perm + plan->first, perm, (size_t)n * 4);
            plan->moved = moved;
            plan->unnamed = unnamed;
            plan->generation = gwide_plan_generation;
            gwide_plan_unsaved[index] = has_unsaved;
            plan->n = n;
        }
    }
    if (!moved) {
        return 1;
    }
    for (unsigned i = 0; i < n; i++) {
        gwide_rank[perm[i]] = i;
    }
    uint64_t zones = gwide_zones_hash(groups, n);
    if (!gwide_remap(groups, n, gwide_rank)) {
        gwide_stage = "sort_neighbours";
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        memcpy(gwide_scratch + (size_t)i * GWIDE_GROUP, groups + (size_t)perm[i] * GWIDE_GROUP, GWIDE_GROUP);
    }
    memcpy(groups, gwide_scratch, (size_t)n * GWIDE_GROUP);
    gwide_sorted_t *t = &gwide_sorted[gwide_sorted_count++];
    t->record = record;
    t->begin = g[0];
    t->end = g[1];
    t->zones = zones;
    t->first = gwide_perm_used;
    t->count = n;
    gwide_perm_used += n;
    gwide_moved += moved;
    ++gwide_sectors;
    return 1;
}
