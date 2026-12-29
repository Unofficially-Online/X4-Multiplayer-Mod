/* Join part: what the ships near a player steer by, step after step behind a join, for a test. Included by
 * session/join/join.h only. */

/* A join can hold for some dozen or some hundred steps before one ship flies otherwise at the joiner (two joins
 * into a battle: 35 and 236 steps after T). At T and T+1 the rows of steer_in.h and of the obstacles were equal
 * there, and nothing in the logs named what differed later.
 * X4MP_JOIN_LOOK=n (1..2000; not set: off) goes on writing after the steps T+1 to T+n, on every client:
 *   JOIN_STEER_IN  every steered ship near a player (steer_in.h), JOIN_PAIR the touches (pairs.h)
 *   JOIN_AVDC_ROW  phase=w: every ship's list of obstacles (join_world/avoidance.h)
 *   JOIN_LOOK_AI   ship:script:why it waits:until when:what it waits for; a script that belongs to a ship and waits
 *                  otherwise than after the step before (after T+1 every one)
 *   JOIN_LOOK_SHOT id:gun:hits:tested last:began; every shot that moved in the step, as it stood before. Compare a
 *                  step's as a set: X4 walks them in the order of the zone's list, which a load may turn round
 *   JOIN_LOOK_HIT  whom:kind:source:hull:shield:hull before:shield before:when that shield had changed:
 *                  its rate:most:delay:factor:the source's five words; every hit of the step (T+1's too), by
 *                  the damage ring's numbers
 *   JOIN_LOOK_TURRETS whom:turrets:their names' sum in the order they stand in; every ship and station with two
 *                  or more, once behind the join: X4 rolls the dice of an unseen attack turret by turret
 *   JOIN_LOOK_WARM gun:told that it is cool:heat:since:too hot until:last shot; every warm gun (after T+1 too)
 *   JOIN_LOOK_END  gun:began:ends; every shot on its way, once, after T+1
 *   JOIN_LOOK_TREE object:flag:content:cells; each obstacle octree shown, once, after T+2
 *   JOIN_LOOK_DOOR player:list:room:group:state:queued:count:locked:two times; every door and sensor in a
 *                  player's own memory that stands otherwise than after the step before (after T+1 every one)
 *   JOIN_LOOK_GUN  gun:last shot:the controller's five words:aim:cone:flags:barrels:joints; every gun with a
 *                  target where one of them changed; aim, barrels and joints as hashes
 *   JOIN_LOOK_ANIM object/part:made and has a unit:state:next state:stages:waiting:began; every animated
 *                  part that stands otherwise than after the step before (after T+1 every one that is made)
 *   JOIN_LOOK_BODY owner.which:layer, motion type and flags:place; every body the physics got, or whose flags
 *                  changed, and owner.which:- for one it lost (after T+1 every one)
 * The first step in which one client has a row the other has not names the ship and what was unlike.
 * Read only. Many rows a step: never in a game that is timed. */
#define JOIN_LOOK_STEPS 2000u
#define JOIN_LOOK_SLOTS 0x10000u /* AI scripts remembered; our bound */
#define JOIN_LOOK_TRIES 64u
#define JOIN_LOOK_PARENTS 8u
#define JOIN_LOOK_SOURCES 200000u /* event sources walked; our bound */
#define JOIN_LOOK_COOLED 0x79u    /* U::CooldownFinishedEvent's type; one waits for every gun with heat */
#define JOIN_LOOK_KILL 0xebu      /* U::KillEvent's */
#define JOIN_LOOK_HEAT 0x300u     /* U::Weapon: its heat; 0 for a gun that knows none */
#define JOIN_LOOK_HEAT_VALUE 0x20u
#define JOIN_LOOK_HEAT_SINCE 0x28u
#define JOIN_LOOK_HEAT_UNTIL 0x48u
#define JOIN_LOOK_GUNS 262144u /* guns looked at; our bound */
#define JOIN_LOOK_BODIES 65536u /* a scene's places for bodies looked at; our bound */
#define JOIN_LOOK_BODY_KIND 116u /* a Jolt body: its layers, motion type and flags, behind its ID */
#define JOIN_LOOK_ANIMS 1048576u /* animated parts looked at; our bound */
/* An animated part: its start, its stages' count, its unit, whether it is made; the unit's two states
 * (now, next) and the list of who waits for one. In X4's bytes, as in join_world/capture/animation.h. */
#define JOIN_LOOK_ANIM_START 8u
#define JOIN_LOOK_ANIM_STAGES 56u
#define JOIN_LOOK_ANIM_UNIT 80u
#define JOIN_LOOK_ANIM_MADE 136u
#define JOIN_LOOK_ANIM_STATES 40u
#define JOIN_LOOK_ANIM_WAITS 64u
#define JOIN_LOOK_PIECE 330u    /* the longest piece of a row */
#define JOIN_LOOK_DOOR_LISTS 2u /* a room's two lists of triggers: with a sensor, and all under one */
#define JOIN_LOOK_DOOR_ROOM 16u /* a node of the memory: next, previous, room, the two lists */
#define JOIN_LOOK_DOOR_GROUP X4_OFF_CONNECTION_GROUP
#define JOIN_LOOK_DOOR_TIMES 88u /* a trigger's two times */
typedef struct {
    uintptr_t ctx;
    uint64_t hash;
} join_look_script;
static struct {
    uint64_t first, until; /* T+1; the last step with rows, 0: none */
    uint64_t *guns;        /* how many guns there are, then their runtime IDs: taken once after T+1 */
    struct join_look_anim *anims; /* the animated parts, an object's side by side: taken once after T+1 */
    uint64_t anims_n;
    struct join_look_body *bodies; /* the three scenes' places, as they stood after the step before */
} join_look_at;
static join_look_script *join_look_scripts;
static struct {
    uint32_t scripts, changed, over, trees, shots, hits, warm, ends, doors, guns, bodies, anims;
} join_look;

/* n of the switch; 0: off, or no number of ours. */
static uint32_t join_look_steps(void) {
    char text[8];
    uint32_t n = 0;
    const DWORD got = GetEnvironmentVariableA("X4MP_JOIN_LOOK", text, sizeof(text));
    if (!got || got >= sizeof(text)) {
        return 0;
    }
    for (DWORD i = 0; i < got; i++) {
        if (text[i] < '0' || text[i] > '9') {
            return 0;
        }
        n = n * 10u + (uint32_t)(text[i] - '0');
    }
    return n <= JOIN_LOOK_STEPS ? n : 0;
}
static uint64_t join_look_hash(const void *p, size_t n) {
    const unsigned char *bytes = p;
    uint64_t h = 0xcbf29ce484222325ull;
    for (size_t i = 0; i < n; i++) {
        h = (h ^ bytes[i]) * 0x100000001b3ull;
    }
    return h;
}
/* Eight bytes of a script's context. */
static int join_look_word(uintptr_t ctx, size_t offset, uint64_t *word) {
    return join_read((void *)(ctx + offset), word, 8);
}
/* The script waits otherwise than after the step before, or is new. */
static int join_look_news(uintptr_t ctx, uint64_t hash) {
    uint32_t at = (uint32_t)(((uint64_t)ctx * 0x9e3779b97f4a7c15ull) >> 48);
    for (uint32_t i = 0; i < JOIN_LOOK_TRIES; i++, at = (at + 1u) % JOIN_LOOK_SLOTS) {
        join_look_script *s = &join_look_scripts[at];
        if (!s->ctx || s->ctx == ctx) {
            const int news = s->ctx != ctx || s->hash != hash;
            *s = (join_look_script){ctx, hash};
            return news;
        }
    }
    ++join_look.over;
    return 1;
}
/* The ship whose script this is: the entity it belongs to or the first of its parents that steers. */
static uint64_t join_look_ship(uintptr_t ctx) {
    unsigned char *at = NULL;
    uint64_t runtime = 0;
    unsigned klass = 0;
    if (!join_read((void *)(ctx + JOIN_CTX_ENTITY), &at, 8)) {
        return 0;
    }
    for (unsigned n = 0; n < JOIN_LOOK_PARENTS && at; n++) {
        if (join_nav_agent(at)) {
            return join_read(at + 8, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
        }
        if (!join_read(at + JOIN_PARENT, &at, 8)) {
            break;
        }
    }
    return 0;
}
static void join_look_ai(uint64_t tick, const join_engine *e) {
    uintptr_t *list = NULL;
    uint32_t count = 0;
    char row[1200];
    int n = 0;
    if (!join_look_scripts || !join_ctx_list(e, &list, &count)) {
        return;
    }
    for (uint32_t i = 0; i < count; i++) {
        join_ctx_rec k;
        unsigned flags;
        uint64_t waits, due; /* JOIN_CTX_MASK, JOIN_CTX_REASON: side by side */
        if (!join_ctx_key(e, list[i], &k, &flags) || !join_look_word(list[i], JOIN_CTX_MASK, &waits) ||
            !join_look_word(list[i], JOIN_CTX_DUE, &due)) {
            continue;
        }
        ++join_look.scripts;
        const uint64_t said[3] = {k.script, due, waits};
        if (!join_look_news(list[i], join_look_hash(said, sizeof(said)))) {
            continue;
        }
        const uint64_t ship = join_look_ship(list[i]);
        if (!ship) {
            continue;
        }
        ++join_look.changed;
        if (!n) {
            n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_LOOK_AI tick=%llu joiner=%d", (unsigned long long)tick,
                         join_shape_joiner);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%08x:%x:%016llx:%x", (unsigned long long)ship,
                      (uint32_t)(k.script ^ (k.script >> 32)), (uint32_t)(waits >> 32),
                      (unsigned long long)due, (uint32_t)waits);
        if (n > (int)sizeof(row) - 80) {
            join_moved_write(row, n, (int)sizeof(row));
            n = 0;
        }
    }
    join_moved_write(row, n, (int)sizeof(row));
    free(list);
}
/* The key of a runtime ID, or the ID itself where it has none. */
static uint64_t join_look_name(uint64_t runtime) {
    unsigned klass = 0;
    const uint64_t key = runtime ? join_key(runtime, &klass) : 0;
    return key ? key : runtime;
}
/* The shots of the step (determinism/physics/bullet/look.h), for the next step none. */
static void join_look_shots(uint64_t tick) {
    char row[1200];
    int n = 0;
    for (uint32_t i = 0; i < bullet_looks_n; i++) {
        if (!n) {
            n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_LOOK_SHOT tick=%llu joiner=%d",
                         (unsigned long long)tick, join_shape_joiner);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%llx:%u:%016llx:%016llx",
                      (unsigned long long)bullet_looks[i].id, (unsigned long long)join_look_name(bullet_looks[i].gun),
                      bullet_looks[i].hits,
                      (unsigned long long)bullet_looks[i].last, (unsigned long long)bullet_looks[i].start);
        if (n > (int)sizeof(row) - 100) {
            join_moved_write(row, n, (int)sizeof(row));
            n = 0;
        }
    }
    join_moved_write(row, n, (int)sizeof(row));
    join_look.shots = bullet_looks_n;
    join_look.over += bullet_looks_over;
    bullet_looks_n = bullet_looks_over = 0;
}
/* The hits since the last call (x4/diagnostics/damage_capture.h). Threads write them in their own order: compare a step's
 * rows as a set. */
static LONG64 join_look_hit;
static void join_look_hits(uint64_t tick) {
    const LONG64 last = InterlockedCompareExchange64(&dring_claimed, 0, 0);
    char row[1200];
    int n = 0;
    if (last - join_look_hit > (LONG64)DRING_ENTRIES) {
        join_look.over += (uint32_t)(last - join_look_hit - DRING_ENTRIES);
        join_look_hit = last - DRING_ENTRIES;
    }
    while (join_look_hit < last) {
        const LONG64 seq = ++join_look_hit;
        const dring_entry *d = &dring_ring[(uint64_t)(seq - 1) & (DRING_ENTRIES - 1u)];
        if (d->seq != seq) {
            ++join_look.over;
            continue;
        }
        ++join_look.hits;
        if (!n) {
            n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_LOOK_HIT tick=%llu joiner=%d", (unsigned long long)tick,
                         join_shape_joiner);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%u:%x:%016llx:%016llx:%016llx:%016llx",
                      (unsigned long long)join_look_name(d->victim), d->kind, d->source_vt,
                      (unsigned long long)d->hull[1], (unsigned long long)d->shield[1],
                      (unsigned long long)d->hull[0], (unsigned long long)d->shield[0]);
        n += snprintf(row + n, sizeof(row) - (size_t)n, ":%llx", (unsigned long long)d->changed[0]);
        for (unsigned i = 0; i < 4 + DRING_STRENGTHS; i++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, ":%llx",
                          (unsigned long long)(i < 4 ? d->figures[i] : d->strength[i - 4]));
        }
        if (n > (int)sizeof(row) - 330) {
            join_moved_write(row, n, (int)sizeof(row));
            n = 0;
        }
    }
    join_moved_write(row, n, (int)sizeof(row));
}
/* The octrees shown here, the joiner's own among them: the same objects with the same contents on every client. */
static void join_look_trees(uint64_t tick) {
    char row[1200];
    int n = 0;
    if (!noct_installed || !noct_lock_ready) {
        return;
    }
    EnterCriticalSection(&noct_lock);
    for (unsigned i = 0; i < NOCT_RECORDS; i++) {
        const noct_record *r = &noct_records[i];
        unsigned klass = 0;
        if (r->state != NOCT_R_VISIBLE) {
            continue;
        }
        ++join_look.trees;
        if (!n) {
            n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_LOOK_TREE tick=%llu joiner=%d",
                         (unsigned long long)tick, join_shape_joiner);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%u:%016llx:%llx",
                      (unsigned long long)join_key(r->key >> 1, &klass), (unsigned)(r->key & 1u),
                      (unsigned long long)r->content, (unsigned long long)r->cells);
        if (n > (int)sizeof(row) - 80) {
            join_moved_write(row, n, (int)sizeof(row));
            n = 0;
        }
    }
    LeaveCriticalSection(&noct_lock);
    join_moved_write(row, n, (int)sizeof(row));
}
/* The type ID an event's slot 1 answers (mov eax, imm32; ret), 0 when it is not that. */
static uint32_t join_look_event_type(uintptr_t vtable) {
    unsigned char *slot = NULL, code[6];
    uint32_t type = 0;
    if (join_read((void *)(vtable + 8), &slot, 8) && slot && join_read(slot, code, 6) && code[0] == 0xb8 &&
        code[5] == 0xc3) {
        memcpy(&type, code + 1, 4);
    }
    return type;
}
/* A warm gun: when it is told that it has cooled down, its heat, since when that counts, too hot until, its last shot. */
static int join_look_warm(char *out, size_t cap, const unsigned char *gun, uint64_t due) {
    const unsigned char *heat = NULL;
    uint64_t runtime = 0, since = 0, until = 0, last = 0;
    uint32_t value = 0;
    (void)join_read(gun + 8, &runtime, 8);
    (void)join_read(gun + JOIN_SHOOT_LASTSHOT, &last, 8);
    if (join_read(gun + JOIN_LOOK_HEAT, &heat, 8) && heat) {
        (void)join_read(heat + JOIN_LOOK_HEAT_VALUE, &value, 4);
        (void)join_read(heat + JOIN_LOOK_HEAT_SINCE, &since, 8);
        (void)join_read(heat + JOIN_LOOK_HEAT_UNTIL, &until, 8);
    }
    ++join_look.warm;
    return snprintf(out, cap, " %llx:%016llx:%u:%016llx:%016llx:%016llx", (unsigned long long)join_look_name(runtime),
                    (unsigned long long)due, value, (unsigned long long)since, (unsigned long long)until,
                    (unsigned long long)last);
}
/* A shot on its way: who fired it, when it began, when it ends. X4 keeps the end in this event alone. */
static int join_look_end(char *out, size_t cap, const unsigned char *shot, uint64_t due) {
    const unsigned char *gun = NULL;
    uint64_t runtime = 0, start = 0;
    if (join_read(shot + JOIN_BULLET_SHOOTER, &gun, 8) && gun) {
        (void)join_read(gun + 8, &runtime, 8);
    }
    (void)x4_bullet_read_start_time_at(shot, &start, 8);
    ++join_look.ends;
    return snprintf(out, cap, " %llx:%016llx:%016llx", (unsigned long long)join_look_name(runtime),
                    (unsigned long long)start, (unsigned long long)due);
}
/* X4's waiting events: the warm guns' (ends 0) or the shots' (1). */
static void join_look_events(uint64_t tick, int ends) {
    const uint32_t wanted = ends ? JOIN_LOOK_KILL : JOIN_LOOK_COOLED;
    uintptr_t vtable = 0; /* of the events looked for, once one was seen */
    uint64_t count = 0;
    unsigned char *node = NULL;
    char row[1200];
    int n = 0;
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && i < JOIN_LOOK_SOURCES && node; i++, node = join_evq_next(node)) {
        unsigned char *source = NULL, *queue = NULL, *entry = NULL;
        uintptr_t kind = 0;
        uint64_t waiting = 0;
        if (!join_read(node + 0x28, &source, 8) || !source || !join_read(source, &kind, 8) ||
            (ends && kind != (uintptr_t)X4P(JOIN_BULLET_VTABLE)) || !join_read(source + 0x20, &queue, 8) || !queue ||
            !join_read(queue + 0x28, &waiting, 8) || !join_read(queue + 0x20, &entry, 8)) {
            continue;
        }
        for (uint32_t k = 0; k < waiting && k < 4096u && entry; k++, entry = join_evq_next(entry)) {
            unsigned char *event = NULL;
            uintptr_t is = 0;
            uint64_t due = 0;
            if (!join_read(entry + 0x28, &event, 8) || !event || !join_read(event, &is, 8) || !is ||
                !join_read(entry + 0x20, &due, 8)) {
                break;
            }
            if (is != vtable && (vtable || join_look_event_type(is) != wanted)) {
                continue;
            }
            vtable = is;
            if (!n) {
                n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE %s tick=%llu joiner=%d",
                             ends ? "JOIN_LOOK_END" : "JOIN_LOOK_WARM", (unsigned long long)tick, join_shape_joiner);
            }
            n += ends ? join_look_end(row + n, sizeof(row) - (size_t)n, source, due)
                      : join_look_warm(row + n, sizeof(row) - (size_t)n, source, due);
            if (n > (int)sizeof(row) - 120) {
                join_moved_write(row, n, (int)sizeof(row));
                n = 0;
            }
        }
    }
    join_moved_write(row, n, (int)sizeof(row));
}
/* A row of short pieces: a piece goes in behind the last one, a full row is written. */
typedef struct {
    unsigned char *room, *first, *last, *space; /* a room's triggers: PFLOCK_RECORD_BYTES each */
} join_look_entry;
typedef struct {
    const char *kind;
    uint64_t tick;
    int n;
    char text[1200];
} join_look_row;
static void join_look_end_row(join_look_row *r) {
    join_moved_write(r->text, r->n, (int)sizeof(r->text));
    r->n = 0;
}
static void join_look_add(join_look_row *r, const char *piece, int size) {
    if (!r->n) {
        r->n = snprintf(r->text, sizeof(r->text), "[X4LAN] NATIVE_GATE %s tick=%llu joiner=%d", r->kind,
                        (unsigned long long)r->tick, join_shape_joiner);
    }
    memcpy(r->text + r->n, piece, (size_t)size + 1u);
    r->n += size;
    if (r->n > (int)sizeof(r->text) - (int)JOIN_LOOK_PIECE) {
        join_look_end_row(r);
    }
}
/* One trigger of player k's memory; 0: as after the step before, or not to be read. */
static int join_look_door(char *out, size_t cap, unsigned k, unsigned list, const unsigned char *room,
                          unsigned char *trigger) {
    unsigned char record[PFLOCK_RECORD_BYTES], *connection = NULL;
    uint64_t runtime = 0, times[2];
    uint32_t group = 0, says[4];
    if (!join_read(trigger, record, sizeof(record)) || !join_read(room + 8, &runtime, 8)) {
        return 0;
    }
    memcpy(&connection, record, 8);
    if (connection) {
        (void)join_read(connection + JOIN_LOOK_DOOR_GROUP, &group, 4);
    }
    memcpy(says, record + PFLOCK_STATE, sizeof(says)); /* state, queued, count, locked: side by side */
    memcpy(times, record + JOIN_LOOK_DOOR_TIMES, sizeof(times));
    says[3] = record[PFLOCK_LOCKED]; /* one byte; behind it nothing X4 wrote */
    ++join_look.doors;
    const uint64_t said[6] = {runtime, (uint64_t)group << 32 | says[0], (uint64_t)says[1] << 32 | says[2],
                              says[3], times[0], times[1]};
    if (!join_look_news((uintptr_t)trigger, join_look_hash(said, sizeof(said)))) {
        return 0;
    }
    return snprintf(out, cap, " %u:%u:%llx:%x:%u:%u:%u:%u:%016llx:%016llx", k, list,
                    (unsigned long long)join_look_name(runtime), group, says[0], says[1], says[2], says[3],
                    (unsigned long long)times[0], (unsigned long long)times[1]);
}
/* The doors of one room in player k's memory (players/on_foot/pilot_foot_doors: the same walk). */
static void join_look_room(join_look_row *row, unsigned k, unsigned list, unsigned char *vector) {
    unsigned char *rooms[2] = {NULL, NULL};
    if (!vector || !join_read(vector, rooms, 16) || rooms[1] < rooms[0] ||
        rooms[1] - rooms[0] > (ptrdiff_t)(PFLOCK_NODES * PFLOCK_ENTRY_BYTES)) {
        return;
    }
    for (unsigned char *at = rooms[0]; at < rooms[1]; at += PFLOCK_ENTRY_BYTES) {
        join_look_entry e;
        if (!join_read(at, &e, sizeof(e)) || !e.room || e.last < e.first ||
            e.last - e.first > (ptrdiff_t)(PFLOCK_NODES * PFLOCK_RECORD_BYTES)) {
            continue;
        }
        for (unsigned char *t = e.first; t < e.last; t += PFLOCK_RECORD_BYTES) {
            char piece[JOIN_LOOK_PIECE];
            const int size = join_look_door(piece, sizeof(piece), k, list, e.room, t);
            if (size > 0 && size < (int)sizeof(piece)) {
                join_look_add(row, piece, size);
            }
        }
    }
}
static void join_look_doors(uint64_t tick) {
    join_look_row row = {"JOIN_LOOK_DOOR", tick, 0, ""};
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        unsigned char *const player = k == 1u ? pjoin_b1_player() : pslots[k].player, *head = NULL, *node = NULL;
        if (!player || !join_read(player + PFLOCK_MEMORY, &head, 8) || !head || !join_read(head, &node, 8)) {
            continue;
        }
        for (unsigned i = 0; i < PFLOCK_NODES && node && node != head; i++) {
            unsigned char *lists[JOIN_LOOK_DOOR_LISTS + 1u];
            if (!join_read(node + JOIN_LOOK_DOOR_ROOM, lists, sizeof(lists))) {
                break;
            }
            for (unsigned l = 0; l < JOIN_LOOK_DOOR_LISTS; l++) {
                join_look_room(&row, k, l, lists[l + 1u]);
            }
            if (!join_read(node, &node, 8)) {
                break;
            }
        }
    }
    join_look_end_row(&row);
}
/* Every gun of the world, once: 0 when there is no room for them. */
typedef struct join_look_anim {
    uint64_t runtime, hash; /* whose part, how it stood; 0: not made */
} join_look_anim;
static void join_look_anim_count(void *ctx, uint32_t part, unsigned char *seq) {
    (void)seq;
    *(uint32_t *)ctx = part + 1u;
}
static void join_look_anims_take(const join_tables *t) {
    join_look_at.anims_n = 0;
    if (!join_look_at.anims) {
        join_look_at.anims = malloc(JOIN_LOOK_ANIMS * sizeof(*join_look_at.anims));
    }
    for (uint32_t i = 0; join_look_at.anims && i < t->nids; i++) {
        uint32_t parts = 0;
        (void)join_anis_walk(join_object(t->ids[i].runtime), join_look_anim_count, &parts);
        if (join_look_at.anims_n + parts > JOIN_LOOK_ANIMS) {
            ++join_look.over;
            break;
        }
        while (parts--) {
            join_look_at.anims[join_look_at.anims_n++] = (join_look_anim){t->ids[i].runtime, 0};
        }
    }
}
static void join_look_turrets(const join_tables *t) {
    join_look_row row = {"JOIN_LOOK_TURRETS", join_look_at.first, 0, ""};
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *const object = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        char piece[JOIN_LOOK_PIECE];
        uint64_t order = 0;
        const uint32_t turrets = join_turn_manager(object) ? join_turn_row(object, &order) : 0;
        if (turrets > 1u) {
            join_look_add(&row, piece,
                          snprintf(piece, sizeof(piece), " %llx:%u:%016llx",
                                   (unsigned long long)t->ids[i].portable, turrets, (unsigned long long)order));
        }
    }
    join_look_end_row(&row);
}
static int join_look_guns_take(void) {
    join_tables t;
    memset(&t, 0, sizeof(t));
    if (!join_look_at.guns) {
        join_look_at.guns = malloc((JOIN_LOOK_GUNS + 1u) * sizeof(*join_look_at.guns));
    }
    if (join_look_at.guns) {
        join_look_at.guns[0] = 0;
    }
    if (!join_look_at.guns || !join_capture_ids(&t)) {
        join_tables_free(&t);
        return 0;
    }
    for (uint32_t i = 0; i < t.nids; i++) {
        unsigned char *ctl = NULL;
        join_shoot_rec r;
        if (!join_shoot_read(join_object(t.ids[i].runtime), &r, &ctl)) {
            continue;
        }
        if (join_look_at.guns[0] == JOIN_LOOK_GUNS) {
            ++join_look.over;
            break;
        }
        join_look_at.guns[++join_look_at.guns[0]] = t.ids[i].runtime;
    }
    join_look_anims_take(&t);
    join_words_rows(&t, join_look_at.first); /* last: it puts the objects into another order */
    join_look_turrets(&t);
    join_tables_free(&t);
    return 1;
}
static void join_look_joint(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    uint64_t *sum = ctx, said[2 + JOIN_IKV_STATE / 8u] = {*sum, (uint64_t)group << 16 | joint};
    if (join_read(at + JOIN_IKV_AT, said + 2, JOIN_IKV_STATE)) {
        *sum = join_look_hash(said, sizeof(said));
    }
}
static int join_look_gun(char *out, size_t cap, uint64_t runtime) {
    unsigned char *const gun = join_object(runtime), *ctl = NULL;
    unsigned char barrels[17] = {0}; /* the two barrels' numbers, and whether it aims */
    join_shoot_rec r;
    uint64_t joints = 0;
    if (!gun || !join_shoot_read(gun, &r, &ctl) || !r.has_ctl) {
        return 0;
    }
    ++join_look.guns;
    (void)join_read(gun + JOIN_GUN_BARREL, barrels, 16);
    (void)join_read(gun + JOIN_GUN_AIMING, barrels + 16, 1);
    (void)join_ikv_walk(gun, join_look_joint, &joints);
    r.portable = joints; /* no use of ours for it: the joints' hash goes into the row's */
    const uint64_t numbers = join_look_hash(barrels, sizeof(barrels));
    if (!join_look_news((uintptr_t)gun, join_look_hash(&r, sizeof(r)) ^ numbers)) {
        return 0;
    }
    return snprintf(out, cap,
                    " %llx:%016llx:%llx:%llx:%llx:%llx:%llx:%016llx:%08x:%x%x%x.%x.%x:%016llx:%016llx",
                    (unsigned long long)join_look_name(runtime), (unsigned long long)r.lastshot,
                    (unsigned long long)r.ctl[0], (unsigned long long)r.ctl[1], (unsigned long long)r.ctl[2],
                    (unsigned long long)r.ctl[3], (unsigned long long)r.ctl[4],
                    (unsigned long long)join_look_hash(r.aim, sizeof(r.aim)), r.tol, r.wflags[0], r.wflags[1],
                    r.wflags[2], r.cflags[0], r.cflags[1],
                    (unsigned long long)numbers,
                    (unsigned long long)joints);
}
static void join_look_gun_rows(uint64_t tick) {
    join_look_row row = {"JOIN_LOOK_GUN", tick, 0, ""};
    for (uint64_t i = 1; join_look_at.guns && i <= join_look_at.guns[0]; i++) {
        char piece[JOIN_LOOK_PIECE];
        const int size = join_look_gun(piece, sizeof(piece), join_look_at.guns[i]);
        if (size > 0 && size < (int)sizeof(piece)) {
            join_look_add(&row, piece, size);
        }
    }
    join_look_end_row(&row);
}
/* How an animated part stands: made and has a unit, the unit's states, its stages, who waits. */
typedef struct {
    uint64_t made, state, next, stages, waiting;
} join_look_anim_now;
static join_look_anim_now join_look_anim_of(const unsigned char *raw) {
    join_look_anim_now a = {raw[JOIN_LOOK_ANIM_MADE] & 1u, 0, 0, 0, 0};
    unsigned char *unit = NULL, *states[2] = {NULL, NULL};
    uintptr_t waits[2] = {0, 0};
    memcpy(&unit, raw + JOIN_LOOK_ANIM_UNIT, 8);
    if (!a.made) {
        return a;
    }
    memcpy(&a.stages, raw + JOIN_LOOK_ANIM_STAGES, 8);
    if (unit && join_read(unit + JOIN_LOOK_ANIM_STATES, states, sizeof(states)) &&
        join_read(unit + JOIN_LOOK_ANIM_WAITS, waits, sizeof(waits))) {
        a.made = 3;
        a.waiting = (waits[1] - waits[0]) / 8u;
        (void)(states[0] && join_read(states[0], &a.state, 8));
        (void)(states[1] && join_read(states[1], &a.next, 8));
    }
    return a;
}
typedef struct {
    join_look_row *row;
    join_look_anim *had; /* the object's first part */
    uint32_t parts;
} join_look_anim_walk;
static void join_look_anim_one(void *ctx, uint32_t part, unsigned char *seq) {
    join_look_anim_walk *w = ctx;
    unsigned char raw[JOIN_ANIS_SEQ];
    char piece[JOIN_LOOK_PIECE];
    uint64_t start = 0;
    if (part >= w->parts || !join_read(seq, raw, sizeof(raw))) {
        return;
    }
    const join_look_anim_now a = join_look_anim_of(raw);
    const uint64_t hash = a.made ? join_look_hash(&a, sizeof(a)) : 0;
    if (hash == w->had[part].hash) {
        return;
    }
    w->had[part].hash = hash;
    ++join_look.anims;
    memcpy(&start, raw + JOIN_LOOK_ANIM_START, 8);
    join_look_add(w->row, piece,
                  snprintf(piece, sizeof(piece), " %llx/%u:%llu:%llx:%llx:%llu:%llu:%016llx",
                           (unsigned long long)join_look_name(w->had->runtime), part,
                           (unsigned long long)a.made, (unsigned long long)a.state, (unsigned long long)a.next,
                           (unsigned long long)a.stages, (unsigned long long)a.waiting,
                           (unsigned long long)start));
}
static void join_look_anim_rows(uint64_t tick) {
    join_look_row row = {"JOIN_LOOK_ANIM", tick, 0, ""};
    for (uint64_t i = 0; i < join_look_at.anims_n;) {
        join_look_anim_walk w = {&row, join_look_at.anims + i, 1};
        while (i + w.parts < join_look_at.anims_n && w.had[w.parts].runtime == w.had->runtime) {
            ++w.parts;
        }
        (void)join_anis_walk(join_object(w.had->runtime), join_look_anim_one, &w);
        i += w.parts;
    }
    join_look_end_row(&row);
}
/* What a body is: whose, which of the owner's, and its flags. 0: no body here. */
typedef struct join_look_body {
    uint64_t owner, kind;
    uint32_t which, place;
    join_apart_state apart; /* x4/join/apart.h */
} join_look_body;
static join_look_body join_look_body_of(const unsigned char *system, uint32_t at) {
    join_look_body b;
    unsigned char place[32];
    const unsigned char *body = join_pair_body(system, at);
    unsigned which = 0;
    memset(&b, 0, sizeof(b));
    if (body && join_read(body, place, sizeof(place)) && join_read(body + JOIN_LOOK_BODY_KIND, &b.kind, 8)) {
        b.kind = b.kind << 16 >> 16; /* the last two bytes are nobody's */
        b.owner = join_pair_name(body, &which);
        if (!b.owner) { /* nobody's: as if there were none */
            b.kind = 0;
            return b;
        }
        b.which = which;
        memset(place + 12, 0, 4); /* three floats, then the turn */
        b.place = join_moved_hash(place, sizeof(place));
        b.apart = join_apart_body(body);
    }
    return b;
}
static void join_look_body_scene(join_look_row *row, const unsigned char *system, join_look_body *had) {
    uint64_t slots = 0;
    if (!join_read(system + 16, &slots, 8)) { /* join_pair_body's list */
        return;
    }
    for (uint32_t i = 0; i < slots && i < JOIN_LOOK_BODIES; i++) {
        const join_look_body b = join_look_body_of(system, i);
        char piece[JOIN_LOOK_PIECE];
        if (b.owner == had[i].owner && b.which == had[i].which && b.kind == had[i].kind &&
            !memcmp(&b.apart, &had[i].apart, sizeof(b.apart))) {
            continue; /* where it lies is told, not looked after: JOIN_MOVED has the moving ones */
        }
        if (had[i].owner && (b.owner != had[i].owner || b.which != had[i].which)) {
            join_look_add(row, piece,
                          snprintf(piece, sizeof(piece), " %llx.%u:-", (unsigned long long)had[i].owner,
                                   had[i].which));
        }
        if (b.owner) {
            int n = snprintf(piece, sizeof(piece), " %llx.%u:%012llx:%08x", (unsigned long long)b.owner,
                             b.which, (unsigned long long)b.kind, b.place);
            n += join_apart_state_text(piece + n, sizeof(piece) - (size_t)n, &b.apart);
            join_look_add(row, piece, n);
            if (!b.which && row->tick != join_look_at.first) {
                join_rock_row(row->tick, join_pair_body(system, i), b.owner);
            }
        }
        had[i] = b;
        ++join_look.bodies;
    }
}
static void join_look_body_rows(uint64_t tick) {
    join_look_row row = {"JOIN_LOOK_BODY", tick, 0, ""};
    if (!join_look_at.bodies) {
        join_look_at.bodies = malloc(JOIN_SCENES * JOIN_LOOK_BODIES * sizeof(join_look_body));
    }
    if (!join_look_at.bodies) {
        return;
    }
    if (tick == join_look_at.first) {
        memset(join_look_at.bodies, 0, JOIN_SCENES * JOIN_LOOK_BODIES * sizeof(join_look_body));
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        const unsigned char *system = join_contact_system(s);
        if (system) {
            join_look_body_scene(&row, system, join_look_at.bodies + s * JOIN_LOOK_BODIES);
        }
    }
    join_look_end_row(&row);
}
/* After every step, once the join's own rows are written. */
static void join_look_rows(uint64_t tick) {
    char row[260];
    if (!join_look_at.until) {
        return;
    }
    if (tick > join_look_at.until) {
        join_look_at.until = 0;
        bullet_look_on = 0;
        return;
    }
    const join_engine e = join_engine_get();
    memset(&join_look, 0, sizeof(join_look));
    join_look_ai(tick, &e);
    join_look_events(tick, 0);
    if (tick == join_look_at.first) {
        join_look_events(tick, 1);
    }
    if (tick != join_look_at.first) { /* those of T+1 stand in the log already */
        join_steer_in_rows(tick);
        join_avdc_joiner_t1(tick, "w");
        join_pairs_rows(tick);
        join_look_shots(tick);
    }
    join_look_hits(tick);
    if (tick != join_look_at.first || join_look_guns_take()) {
        join_look_gun_rows(tick);
    }
    join_look_doors(tick);
    join_look_body_rows(tick);
    join_apart_rows(tick, tick == join_look_at.first);
    join_look_anim_rows(tick);
    if (tick == join_look_at.first + 1u) {
        join_look_trees(tick);
    }
    uint64_t order;
    const uint32_t nodes = mnode_step(tick, &order);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_LOOKED tick=%llu joiner=%d scripts=%u changed=%u over=%u "
                           "trees=%u shots=%u hits=%u warm=%u ends=%u doors=%u guns=%u bodies=%u anims=%u "
                           "nodes=%u:%llx",
                           (unsigned long long)tick, join_shape_joiner, join_look.scripts, join_look.changed,
                           join_look.over, join_look.trees, join_look.shots, join_look.hits, join_look.warm,
                           join_look.ends, join_look.doors, join_look.guns, join_look.bodies,
                           join_look.anims, nodes, (unsigned long long)order);
    join_moved_write(row, n, (int)sizeof(row));
}
/* After step T+1 of a join, on the session's clients and on the joiner. */
static void join_look_begin(uint64_t tick) {
    const uint32_t steps = join_look_steps();
    join_look_at.first = tick;
    join_look_at.until = steps ? tick - 1u + steps : 0;
    bullet_look_on = steps != 0;
    bullet_looks_n = bullet_looks_over = 0;
    join_look_hit = InterlockedCompareExchange64(&dring_claimed, 0, 0);
    for (uint32_t i = 0; i < DRING_ENTRIES && join_look_hit > 0; i++, join_look_hit--) { /* back to T+1's */
        if (dring_ring[(uint64_t)(join_look_hit - 1) & (DRING_ENTRIES - 1u)].tick < tick) {
            break;
        }
    }
    if (steps && !join_look_scripts) {
        join_look_scripts = malloc(JOIN_LOOK_SLOTS * sizeof(*join_look_scripts));
    }
    if (steps && join_look_scripts) {
        memset(join_look_scripts, 0, JOIN_LOOK_SLOTS * sizeof(*join_look_scripts));
    }
}
