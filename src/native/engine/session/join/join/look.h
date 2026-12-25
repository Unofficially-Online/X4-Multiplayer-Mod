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
 *   JOIN_LOOK_HIT  whom:kind:source:hull:shield; every hit of the step, by the damage ring's numbers, with what it left
 *   JOIN_LOOK_WARM gun:told that it is cool:heat:since:too hot until:last shot; every warm gun (after T+1 too)
 *   JOIN_LOOK_END  gun:began:ends; every shot on its way, once, after T+1
 *   JOIN_LOOK_TREE object:flag:content:cells; each obstacle octree shown, once, after T+2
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
typedef struct {
    uintptr_t ctx;
    uint64_t hash;
} join_look_script;
static uint64_t join_look_first, join_look_until; /* T+1; the last step with rows, 0: none */
static join_look_script *join_look_scripts;
static struct {
    uint32_t scripts, changed, over, trees, shots, hits, warm, ends;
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
        uint32_t wait[2]; /* JOIN_CTX_MASK, JOIN_CTX_REASON: side by side */
        uint64_t due;
        if (!join_ctx_key(e, list[i], &k, &flags) || !join_read((void *)(list[i] + JOIN_CTX_MASK), wait, 8) ||
            !join_read((void *)(list[i] + JOIN_CTX_DUE), &due, 8)) {
            continue;
        }
        ++join_look.scripts;
        const uint64_t said[3] = {k.script, due, (uint64_t)wait[1] << 32 | wait[0]};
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
                      (uint32_t)(k.script ^ (k.script >> 32)), wait[1], (unsigned long long)due, wait[0]);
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
        n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%u:%x:%016llx:%016llx",
                      (unsigned long long)join_look_name(d->victim), d->kind, d->source_vt, (unsigned long long)d->hull[1],
                      (unsigned long long)d->shield[1]);
        if (n > (int)sizeof(row) - 90) {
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
/* After every step, once the join's own rows are written. */
static void join_look_rows(uint64_t tick) {
    char row[200];
    if (!join_look_until) {
        return;
    }
    if (tick > join_look_until) {
        join_look_until = 0;
        bullet_look_on = 0;
        return;
    }
    const join_engine e = join_engine_get();
    memset(&join_look, 0, sizeof(join_look));
    join_look_ai(tick, &e);
    join_look_events(tick, 0);
    if (tick == join_look_first) {
        join_look_events(tick, 1);
    }
    if (tick != join_look_first) { /* those of T+1 stand in the log already */
        join_steer_in_rows(tick);
        join_avdc_joiner_t1(tick, "w");
        join_pairs_rows(tick);
        join_look_shots(tick);
        join_look_hits(tick);
    }
    if (tick == join_look_first + 1u) {
        join_look_trees(tick);
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_LOOKED tick=%llu joiner=%d scripts=%u changed=%u over=%u trees=%u "
                           "shots=%u hits=%u warm=%u ends=%u",
                           (unsigned long long)tick, join_shape_joiner, join_look.scripts, join_look.changed,
                           join_look.over, join_look.trees, join_look.shots, join_look.hits, join_look.warm,
                           join_look.ends);
    join_moved_write(row, n, (int)sizeof(row));
}
/* After step T+1 of a join, on the session's clients and on the joiner. */
static void join_look_begin(uint64_t tick) {
    const uint32_t steps = join_look_steps();
    join_look_first = tick;
    join_look_until = steps ? tick - 1u + steps : 0;
    bullet_look_on = steps != 0;
    bullet_looks_n = bullet_looks_over = 0;
    join_look_hit = InterlockedCompareExchange64(&dring_claimed, 0, 0);
    if (steps && !join_look_scripts) {
        join_look_scripts = malloc(JOIN_LOOK_SLOTS * sizeof(*join_look_scripts));
    }
    if (steps && join_look_scripts) {
        memset(join_look_scripts, 0, JOIN_LOOK_SLOTS * sizeof(*join_look_scripts));
    }
}
