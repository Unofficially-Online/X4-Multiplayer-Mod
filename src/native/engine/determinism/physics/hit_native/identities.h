/* Hit native, part: projectile identities.
 * A projectile's key comes from its shooter's identity and the shooter's ordinal of first casts in the tick.
 * The table is addressed by runtime ID, but where an entry lies can differ between clients: one shot of the load's last
 * frames in one client's table only, or the shots of a zone only one of them runs (sector loading), shift the others.
 * Whether a shot gets an entry must not depend on that: a shot with a key on one client only hits a player's ship at
 * another step there. So a shot without a place near its home looks on through the whole table, and an entry makes room
 * when its shot has left the game (no claim can use it then: hitn_world_projectile), one older than 30 s first. The
 * entry of a shot in flight never does: a shot goes without only when every entry is a shot in flight. */
static int hitn_gone(const hitn_projectile *e) {
    return hitn_find(e->runtime) != e->object;
}

static hitn_projectile *hitn_lookup(unsigned char *object, uint64_t runtime, int insert, uint64_t tick) {
    unsigned home = (unsigned)lockstep_mix(runtime) & (HITN_TABLE - 1), victim = UINT32_MAX;
    unsigned place = 0;
    const unsigned window = HITN_PROBES + hitn_far;
    for (unsigned n = 0; n < HITN_TABLE; n++) {
        if (n == window && insert && victim == UINT32_MAX) { /* the young ones */
            for (unsigned m = 0; m < n && victim == UINT32_MAX; m++) {
                if (hitn_gone(&hitn_table[(home + m) & (HITN_TABLE - 1)])) {
                    victim = (home + m) & (HITN_TABLE - 1);
                    place = m;
                }
            }
        }
        if (n >= window && (!insert || victim != UINT32_MAX)) {
            break;
        }
        hitn_projectile *e = &hitn_table[(home + n) & (HITN_TABLE - 1)];
        if (e->object == object && e->runtime == runtime) {
            return e;
        }
        if (!insert) {
            if (!e->object) {
                return NULL;
            }
            continue;
        }
        if (!e->object) {
            victim = (home + n) & (HITN_TABLE - 1);
            place = n;
            break;
        }
        if (victim == UINT32_MAX && (n >= window || e->tick + HITN_EVICT_TICKS < tick) && hitn_gone(e)) {
            victim = (home + n) & (HITN_TABLE - 1);
            place = n;
        }
    }
    if (!insert || victim == UINT32_MAX) {
        return NULL;
    }
    if (place >= window) {
        hitn_far = place + 1 - HITN_PROBES;
    }
    hitn_projectile *e = &hitn_table[victim];
    memset(e, 0, sizeof(*e));
    e->object = object;
    e->runtime = runtime;
    e->tick = tick;
    return e;
}
/* Where a key's entry is: a hit's resolution looks its projectile up twice, and walking the whole table (then 1.8 MB) for
 * that took about 60 of a hit's 257 us (the busy save, 1.7 hits a step). Four places per bucket, each a table index + 1 that counts only while that entry
 * still has a key of the bucket. An entry pushed out of a full bucket sets hitn_key_lost: from then on a key not
 * found here is looked for in the whole table, so the answer is always the walk's. */
#define HITN_KEY_BUCKETS 65536u
#define HITN_KEY_WAYS 4u
static uint32_t hitn_key_ways[HITN_KEY_BUCKETS][HITN_KEY_WAYS];
static uint64_t hitn_key_lost;
static unsigned hitn_key_bucket(uint64_t key) {
    return (unsigned)(key >> 48); /* the key is a mixed 64-bit value */
}
static void hitn_table_clear(void) {
    memset(hitn_table, 0, sizeof(hitn_table));
    memset(hitn_key_ways, 0, sizeof(hitn_key_ways));
    hitn_key_lost = 0;
    hitn_far = 0;
}
static void hitn_key_note(const hitn_projectile *e) {
    const unsigned bucket = hitn_key_bucket(e->key);
    uint32_t *ways = hitn_key_ways[bucket];
    unsigned way = 0;
    for (; way < HITN_KEY_WAYS; way++) {
        const hitn_projectile *held = ways[way] ? &hitn_table[ways[way] - 1] : NULL;
        if (!held || held == e || !held->object || !held->key || hitn_key_bucket(held->key) != bucket) {
            break;
        }
    }
    if (way == HITN_KEY_WAYS) {
        way = 0;
        ++hitn_key_lost;
    }
    ways[way] = (uint32_t)(e - hitn_table + 1);
}
static unsigned hitn_next_ordinal(uint64_t shooter, uint64_t tick) {
    if (hitn_ordinal_tick != tick) {
        memset(hitn_ordinals, 0, sizeof(hitn_ordinals));
        hitn_ordinal_tick = tick;
    }
    unsigned home = (unsigned)lockstep_mix(shooter) & (HITN_ORDINALS - 1);
    for (unsigned n = 0; n < HITN_ORDINALS; n++) {
        hitn_ordinal *o = &hitn_ordinals[(home + n) & (HITN_ORDINALS - 1)];
        if (!o->shooter) {
            o->shooter = shooter;
        }
        if (o->shooter == shooter) {
            return o->count++;
        }
    }
    return UINT32_MAX;
}
/* First sight assigns the key; later casts return the same entry. The bullet
 * is the running UpdateFlight's own object, so its header is read directly. */
static hitn_projectile *hitn_identify(unsigned char *bullet, uint64_t tick) {
    uint64_t runtime = *(volatile uint64_t *)(bullet + 8);
    if (!runtime || *(uintptr_t volatile *)bullet != (uintptr_t)(X4P(HITN_BULLET_VTABLE))) {
        return NULL;
    }
    hitn_projectile *e = hitn_lookup(bullet, runtime, 0, tick);
    if (e) {
        return e;
    }
    if (!(e = hitn_lookup(bullet, runtime, 1, tick))) {
        ++hitn_full;
        return NULL;
    }
    unsigned char *shooter = NULL;
    unsigned flags = 0, limit = 0;
    if (!x4_bullet_read_source_weapon_at(bullet, &shooter, 8) || !hitn_bullet_flags(bullet, &flags, &limit)) {
        flags |= HITN_UNMAPPED;
    }
    if (shooter && hitn_find(hitn_runtime(shooter)) != shooter) {
        shooter = NULL; /* the gun has left the game: a joiner's load has none for the shot, so no client names it */
    }
    e->shooter = shooter ? world_identity_portable(hitn_runtime(shooter)) : 0;
    e->shooter_slot = hitn_slot_of(shooter);
    if (!e->shooter) {
        flags |= HITN_UNMAPPED;
    }
    if (!(flags & (HITN_UNMAPPED | HITN_BEAM | HITN_PIERCE))) {
        unsigned ordinal = hitn_next_ordinal(e->shooter, tick);
        if (ordinal != UINT32_MAX) {
            e->ordinal = ordinal;
            e->key = hit_projectile_key(tick, e->shooter, 0, ordinal);
            hitn_key_note(e);
            flags |= HITN_KEYED;
        }
    }
    e->flags = flags;
    if (flags & HITN_KEYED) {
        ++hitn_keyed;
    } else {
        ++*(tick ? &hitn_unkeyed : &hitn_unkeyed_early);
    }
    return e;
}
static hitn_projectile *hitn_by_key(uint64_t key) {
    if (!key) {
        return NULL;
    }
    const uint32_t *ways = hitn_key_ways[hitn_key_bucket(key)];
    for (unsigned way = 0; way < HITN_KEY_WAYS; way++) {
        hitn_projectile *e = ways[way] ? &hitn_table[ways[way] - 1] : NULL;
        if (e && e->object && e->key == key) {
            return e;
        }
    }
    if (!hitn_key_lost) {
        return NULL;
    }
    for (unsigned i = 0; i < HITN_TABLE; i++) {
        if (hitn_table[i].object && hitn_table[i].key == key) {
            return &hitn_table[i];
        }
    }
    return NULL;
}
