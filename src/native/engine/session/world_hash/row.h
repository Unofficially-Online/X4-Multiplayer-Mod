/* World census part: what reads as absent, and one object's row. Included by session/world_hash.h only. */

static uint64_t world_hash_dead_zones;
/* In a game (created identities on) a zone of the save too: one that stood at the save is detached and deleted like
 * any other. Without them only a zone made at runtime (a created key, bit 63): a saved zone without a parent is
 * the census fixtures' top level. */
static int world_dead_zone(unsigned type, const void *parent, uint64_t saved) {
    return type == WORLD_DEAD_ZONE_TYPE && !parent && ((saved >> 63) || created_enabled());
}
/* The object is such a zone. */
static int world_detached(const unsigned char *object, uint64_t saved) {
    uintptr_t vt = 0;
    unsigned char *up = NULL;
    return world_hash_reader(object, &vt, 8) && vt >= (uintptr_t)image && vt < (uintptr_t)(X4P(0x6fa9000)) &&
           world_hash_reader(object + 0x70, &up, 8) && world_dead_zone((unsigned)(X4R(vt)), up, saved);
}
/* A runtime-made object (a created key, bit 63) without a parent is in no space: its motion is not hashed
 * (its presence, class and parent still are). A story call's speaker is one: posed for the call's picture,
 * which only the call's owner draws, so its controller differs per client; nothing simulated reads it. */
static int world_unplaced(const void *parent, uint64_t saved) {
    return !parent && (saved >> 63);
}
/* Decode only the sixteen lowercase hex digits accepted in the shield text. */
static int world_raw_hex(const unsigned char *text, uint64_t *out) {
    uint64_t v = 0;
    for (unsigned i = 0; i < 16u; i++) {
        const unsigned c = text[i];
        if (c >= '0' && c <= '9') {
            v = (v << 4) | (c - '0');
        } else if (c >= 'a' && c <= 'f') {
            v = (v << 4) | (c - 'a' + 10u);
        } else {
            return 0;
        }
    }
    *out = v;
    return 1;
}
static void world_raw_health(world_hash_item *item, const world_hash_data *health) {
    if (health->length < 8) {
        return;
    }
    memcpy(&item->raw_hull, health->data, 8);
    item->raw = 1;
    if (health->length >= 40 && world_raw_hex(health->data + 8, &item->raw_shield) &&
        world_raw_hex(health->data + 24, &item->raw_shield_changed)) {
        item->raw = 3;
    }
}
static int world_hash_record(world_hash_item *item, world_hash_data data[WORLD_HASH_DOMAINS],
                             unsigned char *object) {
    world_hash_stage = "topology";
    item->type = item->flags = item->ctl = 0;
    item->parent = 0;
    item->nav_raw_length = 0;
    item->raw = 0;
    item->raw_hull = item->raw_shield = item->raw_shield_changed = 0;
    if (object && world_detached(object, item->saved)) {
        ++world_hash_dead_zones;
        object = NULL;
    }
    if (object) {
        uint64_t id;
        uintptr_t vtable;
        unsigned char *parent;
        unsigned classes, mode;
        if (!world_hash_reader(object, &vtable, 8) || vtable < (uintptr_t)image ||
            vtable >= (uintptr_t)(X4P(0x6fa9000)) || !world_hash_reader(object + 8, &id, 8) ||
            id != item->runtime || !world_hash_reader(object + 0x70, &parent, 8) ||
            !world_hash_reader(object + 0x68, &mode, 4)) {
            return 0;
        }
        item->type = (unsigned)(X4R(vtable));
        item->flags = 1;
        classes = world_class_flags(vtable);
        if (classes & 0x80000000u) {
            item->flags |= 32;
            ++world_hash_class_unknown;
        }
        if (parent) {
            uint64_t parent_id;
            if (!world_hash_reader(parent + 8, &parent_id, 8)) {
                return 0;
            }
            item->parent = world_hash_reference(parent_id, &item->flags);
        }
        if (!world_hash_add(&data[0], &mode, 4) || !world_hash_read(&data[0], object + 0xd3, 1) ||
            !world_hash_read(&data[3], object + 0x1ec, 4)) {
            return 0;
        }
        if (classes & 1) {
            world_hash_stage = "health";
            char shield[192];
            item->flags |= 2;
            if (!world_hash_read(&data[1], object + 0x280, 8) ||
                !shield_state_at(object, shield, shield_canonical ? &shield_canonical_now : NULL) ||
                !world_hash_add(&data[1], shield, (unsigned)strlen(shield))) {
                return 0;
            }
            world_raw_health(item, &data[1]);
        }
        if ((classes & 2) && !world_unplaced(parent, item->saved)) {
            unsigned char *controller;
            item->flags |= 4;
            if (!world_hash_reader(object + 0x200, &controller, 8) ||
                !world_hash_motion(object, controller, &data[2], &data[3], &item->flags, item)) {
                return 0;
            }
        }
        world_hash_stage = "identity_recheck";
        if (!world_hash_reader(object + 8, &id, 8) || id != item->runtime) {
            return 0;
        }
        ++world_hash_alive;
        if (item->flags & 8) {
            ++world_hash_motion_unknown;
        }
        if (world_static_now && ((item->flags & 8) || (classes & 4u) || world_static_space(item->type))) {
            world_static_row(item, object); /* 4: class 73 (0x49), the controllables */
        }
        if (item->flags & 16) {
            ++world_hash_parent_unknown;
        }
    }
    /* Absence, class and reference coverage are part of every domain. */
    for (unsigned domain = 0; domain < WORLD_HASH_DOMAINS; domain++) {
        if (!world_hash_add(&data[domain], &item->type, 4) ||
            !world_hash_add(&data[domain], &item->flags, 4) ||
            !world_hash_add(&data[domain], &item->parent, 8)) {
            return 0;
        }
    }
    return 1;
}
