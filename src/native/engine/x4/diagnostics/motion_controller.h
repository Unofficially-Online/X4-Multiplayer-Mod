/* Read the current controller bank and the docked platform through the pinned game view. */
typedef int (*mdg_read_fn)(const void *, void *, size_t);
typedef unsigned char *(*mdg_find_fn)(uint64_t runtime);
typedef uint64_t (*mdg_key_fn)(uint64_t runtime);
static unsigned char *mdg_find_native(uint64_t runtime);
static mdg_read_fn mdg_read = sample_read;
static mdg_find_fn mdg_find = mdg_find_native;
static mdg_key_fn mdg_key = world_identity_portable;
static unsigned char *mdg_find_native(uint64_t runtime) {
    void *map = NULL;
    if (!runtime || !mdg_read(X4P(MDG_MAP), &map, 8) || !map) {
        return NULL;
    }
    unsigned char *object = ((world_hash_find_fn)(X4P(MDG_FIND)))(map, runtime, 4);
    return object;
}
/* Live check when the caller already read and validated `vtable` in X4's image. */
static unsigned char *mdg_live_known(unsigned char *object, uint64_t *runtime) {
    uint64_t id = 0;
    unsigned char life = 0;
    if (!object || !mdg_read(object + 8, &id, 8) || !id || !mdg_read(object + 0xd3, &life, 1) || life == 2) {
        return NULL;
    }
    if (runtime) {
        *runtime = id;
    }
    return object;
}
/* A live object of this runtime ID (not dead: +0xd3 = 2 is absent for the census too), its 9.00 class. */
static unsigned char *mdg_live(unsigned char *object, uint64_t *runtime, uint32_t *type) {
    uintptr_t vtable = 0;
    if (!object || !mdg_read(object, &vtable, 8) || vtable < (uintptr_t)image ||
        vtable >= (uintptr_t)X4P(0x6fa9000u) || !mdg_live_known(object, runtime)) {
        return NULL;
    }
    if (type) {
        *type = (uint32_t)(X4R(vtable));
    }
    return object;
}
static int mdg_is_ship(uint32_t type) {
    for (unsigned i = 0; i < sizeof(mdg_ship_types) / sizeof(*mdg_ship_types); i++) {
        if (mdg_ship_types[i] == type) {
            return 1;
        }
    }
    return 0;
}
static int mdg_is_space(uint32_t type) {
    return type == MDG_ZONE || type == MDG_HIGHWAY;
}
/* Every live child of a component's two containers, in X4's order (the caller sorts): visit(child)
 * returning 0 stops the walk. -1 unreadable, else the number of children visited. */
typedef int (*mdg_visit_fn)(unsigned char *child, void *context);
/* X4MP_PIPE_CHECKS part 8 (core/gate/owned_turns.h): the children MDG_AHEAD places on are asked into the cache while
 * this one is read (its head, its life byte, its controller's place): a hint to the CPU, never a read of our own. */
#define MDG_AHEAD 5u
static int mdg_ahead;
static void mdg_child_ahead(const uint64_t *chunk, size_t k, size_t batch) {
    if (k + MDG_AHEAD < batch && chunk[k + MDG_AHEAD]) {
        const char *child = (const char *)(uintptr_t)chunk[k + MDG_AHEAD];
        __builtin_prefetch(child);
        __builtin_prefetch(child + 0xc0);
        __builtin_prefetch(child + 0x200);
    }
}
static int mdg_children(const unsigned char *component, mdg_visit_fn visit, void *context) {
    int n = 0;
    for (unsigned b = 0; b < 2; b++) {
        unsigned char *blocks = NULL;
        uint32_t count = 0;
        uint64_t first = 0, last = 0;
        if (!mdg_read(component + (b ? 0xa8 : 0xa0), &blocks, 8)) {
            return -1;
        }
        if (!blocks) {
            continue;
        }
        if (!mdg_read(blocks + 0x20, &count, 4)) {
            return -1;
        }
        if (!count) {
            continue;
        }
        if (!mdg_read(blocks + 8, &first, 8) || !mdg_read(blocks + 0x10, &last, 8) || last < first ||
            last - first > 0x100000u) {
            return -1;
        }
        for (uint64_t at = first; at < last; at += 0x20) {
            uint64_t vb = 0, ve = 0;
            if (!mdg_read((const void *)(uintptr_t)at, &vb, 8) ||
                !mdg_read((const void *)(uintptr_t)(at + 8), &ve, 8) || ve < vb || ve - vb > 0x100000u) {
                return -1;
            }
            for (uint64_t e = vb; e < ve;) {
                uint64_t chunk[64];
                const size_t avail = (size_t)((ve - e) / 8u);
                const size_t batch = avail > 64u ? 64u : avail;
                if (batch > 1u && mdg_read((const void *)(uintptr_t)e, chunk, batch * 8u)) {
                    for (size_t k = 0; k < batch; k++) {
                        if (mdg_ahead) {
                            mdg_child_ahead(chunk, k, batch);
                        }
                        if (!chunk[k]) {
                            continue;
                        }
                        ++n;
                        if (!visit((unsigned char *)(uintptr_t)chunk[k], context)) {
                            return n;
                        }
                    }
                    e += (uint64_t)batch * 8u;
                    continue;
                }
                uint64_t c = 0;
                if (!mdg_read((const void *)(uintptr_t)e, &c, 8)) {
                    return -1;
                }
                e += 8u;
                if (!c) {
                    continue;
                }
                ++n;
                if (!visit((unsigned char *)(uintptr_t)c, context)) {
                    return n;
                }
            }
        }
    }
    return n;
}
static uint64_t mdg_text_hash(const char *text) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (; *text; text++) {
        h ^= (unsigned char)*text;
        h *= 0x100000001b3ULL;
    }
    return h;
}
static void mdg_nav_motion(unsigned char *controller, mdg_row *r) {
    uint32_t words[24];
    unsigned char *slots = NULL;
    uint32_t index = 9;
    if (!mdg_read(controller + 0x30, &slots, 8) || !slots || !mdg_read(X4P(MDG_BANK_INDEX), &index, 4) ||
        index > 1 || !mdg_read(slots + (size_t)index * 0x1a0u, words, 6 * 16)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    for (unsigned i = 0; i < 6; i++) {
        memcpy(r->words + 3 * i, words + 4 * i, 12);
    }
}

/* A towed ship: pose +0x20, velocity +0x80, spin +0x90, when it flew in the step (its clock +0x60 is the time
 * determinism/flight/solver_init/tow_state.h noted, and that is the step's own). Else its state is only what X4 will not
 * use: a marker. The noted time alone does not say so: while no ship in tow is near a player it stays that of the last one
 * that was, and the ship with that clock holds what each PC left in it. MEASURED in try50f-mods at 5,393 and in
 * s1-0550h-19-mods at 5,329: in a highway far from both players, 58 and 30 steps behind the opening of its sector, such a
 * ship was the only one of the step that was not alike, and no ship in tow had flown on either PC (tow_starts 0). */
#define MDG_TOW_VTABLE 0x2b96cc8u
static volatile LONG64 tow_step_time;
/* Since the start: ships in tow read, and those passed over that have the noted time and did not fly in the step. */
static volatile LONG64 tow_read, tow_idle;
static void mdg_tow_motion(unsigned char *controller, mdg_row *r) {
    uint32_t words[16 + 8];
    LONG64 clock = 0, now = 0;
    const LONG64 step = InterlockedCompareExchange64(&tow_step_time, 0, 0);
    if (!mdg_read(controller + 0x60, &clock, 8) || !mdg_read(controller + 0x20, words, 4 * 16) ||
        !mdg_read(controller + 0x80, words + 16, 2 * 16) || !mdg_read(X4P(GAME_RVA), &now, 8)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    if (!step || clock != step || step != now) {
        if (step && clock == step) {
            InterlockedIncrement64(&tow_idle);
        }
        r->flags |= MDG_FLAG_UNKNOWN;
        return;
    }
    InterlockedIncrement64(&tow_read);
    for (unsigned i = 0; i < 6; i++) {
        memcpy(r->words + 3 * i, words + 4 * i, 12);
    }
}

/* A ship nobody steers flies by a formula: start pose +0x20, start time +0x60, velocity +0x80, spin +0x90, for the
 * accelerating kind two more vectors from +0xa0. X4's getters only read them (their bytes are pinned in
 * session/join/join/pins.h), so they are the ship's state in every step, bit for bit. The clock and the acceleration go
 * into the row's aux. */
#define MDG_STEADY_VTABLE 0x2c3f7c0u
#define MDG_ACCEL_VTABLE 0x2c3eb28u
static int mdg_by_formula(uint32_t ctl) {
    return ctl == MDG_STEADY_VTABLE || ctl == MDG_ACCEL_VTABLE;
}
static void mdg_formula_motion(unsigned char *controller, mdg_row *r) {
    uint32_t words[16 + 8 + 8] = {0};
    uint64_t clock = 0;
    const unsigned rest = r->ctl == MDG_ACCEL_VTABLE ? 4u : 2u;
    if (!mdg_read(controller + 0x60, &clock, 8) || !mdg_read(controller + 0x20, words, 4 * 16) ||
        !mdg_read(controller + 0x80, words + 16, rest * 16)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    for (unsigned i = 0; i < 6; i++) {
        memcpy(r->words + 3 * i, words + 4 * i, 12);
    }
    r->aux = mdg_mix(r->aux, clock);
    for (unsigned v = 24; v < 32 && rest == 4; v += 4) {
        r->aux = mdg_mix(mdg_mix(r->aux, (uint64_t)words[v] | (uint64_t)words[v + 1] << 32), words[v + 2]);
    }
}

/* The census's motion forms (lockstep_world_hash.h world_hash_motion), current bank only. */
static void mdg_motion(unsigned char *object, mdg_row *r) {
    unsigned char *controller = NULL;
    uintptr_t vtable = 0;
    if (!mdg_read(object + 0x200, &controller, 8)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    if (!controller) {
        r->ctl = MDG_CTL_NONE;
        return;
    }
    if (!mdg_read(controller, &vtable, 8)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    vtable = pslot_canonical_vtable(vtable);   /* a stock slot's PlayerController is a PlayerController */
    if (vtable < (uintptr_t)image || vtable >= (uintptr_t)X4P(0x6fa9000u)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    r->ctl = (uint32_t)(X4R(vtable));
    if (r->ctl == MDG_NAV_VTABLE) {
        mdg_nav_motion(controller, r);
        return;
    }
    if (r->ctl == MDG_TOW_VTABLE) {
        mdg_tow_motion(controller, r);
        return;
    }
    if (mdg_by_formula(r->ctl)) {
        mdg_formula_motion(controller, r);
        return;
    }
    if (r->ctl == DOCK_CONTROLLER_VTABLE || r->ctl == UNDOCK_CONTROLLER_VTABLE) {
        char dock[512];
        if (!dock_controller_state(controller, object, dock)) {
            r->flags |= MDG_FLAG_UNREAD;
            return;
        }
        const uint64_t h = mdg_text_hash(dock);
        memcpy(r->words, &h, 8);
        return;
    }
    uintptr_t getter = 0;
    if (!mdg_read((void *)(vtable + 0x30), &getter, 8)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    const unsigned offset = getter == (uintptr_t)X4P(0x10ba20)   ? 0x10u
                            : getter == (uintptr_t)X4P(0x46ff70) ? 0x20u
                                                                 : 0u;
    if (!offset) {
        r->flags |= MDG_FLAG_UNKNOWN;
        return;
    }
    uint32_t words[24];
    if (!mdg_read(controller + offset, words, 4 * 16)) {
        r->flags |= MDG_FLAG_UNREAD;
        return;
    }
    for (unsigned i = 0; i < 4; i++) {
        memcpy(r->words + 3 * i, words + 4 * i, 12);
    }
}
/* A bay's platform: the IK chains its frame update moves (0x544cc0 -> 0xe224f0), each joint's value
 * (+0x18) and angle (+0x08) bits. 1: unreadable; a bay without animations or IK hashes as such. */
static uint64_t mdg_platform(const unsigned char *bay) {
    unsigned char *animations = NULL, *ik = NULL;
    uint64_t h = mdg_mix(0x504c4154464f524dULL, 0);
    if (!mdg_read(bay + MDG_PLATFORM, &animations, 8)) {
        return 1;
    }
    if (!animations) {
        return h;
    }
    if (!mdg_read(animations + MDG_PLATFORM_IK, &ik, 8)) {
        return 1;
    }
    if (!ik) {
        return mdg_mix(h, 1);
    }
    uint64_t chains[2] = {0};
    if (!mdg_read(ik + 0x10, chains, 16) || chains[1] < chains[0] || (chains[1] - chains[0]) % 0x18u) {
        return 1;
    }
    const uint64_t nchains = (chains[1] - chains[0]) / 0x18u;
    h = mdg_mix(h, nchains);
    for (uint64_t c = 0; c < nchains && c < MDG_PLATFORM_MAX; c++) {
        uint64_t joints[2] = {0};
        if (!mdg_read((const void *)(uintptr_t)(chains[0] + c * 0x18u), joints, 16) ||
            joints[1] < joints[0] || (joints[1] - joints[0]) % MDG_PLATFORM_JOINT) {
            return 1;
        }
        const uint64_t n = (joints[1] - joints[0]) / MDG_PLATFORM_JOINT;
        h = mdg_mix(h, n);
        for (uint64_t j = 0; j < n && j < MDG_PLATFORM_MAX; j++) {
            uint32_t angle = 0, value = 0;
            const uint64_t at = joints[0] + j * MDG_PLATFORM_JOINT;
            if (!mdg_read((const void *)(uintptr_t)(at + 0x08), &angle, 4) ||
                !mdg_read((const void *)(uintptr_t)(at + 0x18), &value, 4)) {
                return 1;
            }
            h = mdg_mix(h, (uint64_t)value | (uint64_t)angle << 32);
        }
    }
    return h;
}
static uint64_t mdg_row_hash(const mdg_row *r);
/* A watch row's second line (MDG_FLAG_OTHER, see MDG_FLAG_WATCH): the other pathing bank and the Agent's words. */
static void mdg_watch_other(mdg_walk *w, unsigned char *ship, const mdg_row *r) {
    if (w->nrows >= MDG_STEP_ROWS) {
        ++w->watch_dropped;
        return;
    }
    mdg_row *o = &w->rows[w->nrows++];
    *o = *r;
    o->flags |= MDG_FLAG_OTHER;
    o->ctl = 0;
    o->count = 0;
    o->aux = 0;
    memset(o->words, 0, sizeof(o->words));
    unsigned char *controller = NULL, *slots = NULL, *agent = NULL, *back = NULL, *model = NULL;
    uint32_t index = 9, cursor = 0, words[24];
    uintptr_t vtable = 0;
    uint64_t reference = 0;
    unsigned char held = 0, waiting = 0;
    if (!mdg_read(ship + 0x200, &controller, 8) || !controller || !mdg_read(controller + 0x30, &slots, 8) ||
        !slots || !mdg_read(X4P(MDG_BANK_INDEX), &index, 4) || index > 1 ||
        !mdg_read(slots + (size_t)(1u - index) * 0x1a0u, words, 6 * 16)) {
        o->flags |= MDG_FLAG_UNREAD;
    } else {
        for (unsigned i = 0; i < 6; i++) {
            memcpy(o->words + 3 * i, words + 4 * i, 12);
        }
    }
    if (controller) {
        (void)mdg_read(controller + 0xc8, &cursor, 4);
        o->count = (index & 0xffu) | (cursor & 0xffu) << 8;
        if (mdg_read(controller + 0x40, &agent, 8) && agent && mdg_read(agent + 0xef0, &back, 8) &&
            back == ship) {
            o->count |= 1u << 16;
            if (mdg_read(agent + 0xf10, &model, 8) && model && mdg_read(model, &vtable, 8)) {
                o->ctl = vtable >= (uintptr_t)image && vtable < (uintptr_t)X4P(0x6fa9000u)
                                 ? (uint32_t)(X4R(vtable))
                                 : 1u;
            }
            if (mdg_read(agent + 0xf79, &held, 1)) {
                o->count |= (uint32_t)(held & 0xfu) << 20;
            }
            if (mdg_read(agent + 0xf7a, &waiting, 1)) {
                o->count |= (uint32_t)(waiting & 0xfu) << 24;
            }
            if (mdg_read(agent + 0xef8, &reference, 8) && reference) {
                const uint64_t key = mdg_key(reference);
                o->aux = key ? key : reference | 1ULL << 63;
            }
        }
    }
    o->hash = mdg_row_hash(o);
}
