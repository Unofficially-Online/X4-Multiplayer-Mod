/* The physics of the other players' sectors at a late join. Each sector with a player has a physics scene of
 * its own (determinism/attention/view_scenes.h); X4 alone knows player 1's. A joiner's X4 loads with player 1
 * alone, so the admission wakes the other sectors; X4 makes a thing's body when its level rises, in the scene
 * its sector has then. The table came one step later: who joined as the third while the others were apart had
 * no body for anything beside player 2 (late-drop-0296m15: 983 of 1,150). Now the package names each scene's
 * sector and anchor (records.h, SCENES), the joiner makes them before it writes a level, then the bodies that
 * still lack. Without another sector nothing is done. Notes JOIN_SCENES_SAVED; JOIN_SCENES others= above
 * 0 = the case this is for, swap= scene A taken for one of the table, left= bodies still missing, missing= no
 * such sector or zone. Included by session/join/join_world_parts.h only. History: join_world.md */
#define JOIN_SCENES_BODY 0x260u    /* U::Destructible: its bodies' records */
#define JOIN_SCENES_BODIES 2u      /* X4 makes them together */
#define JOIN_SCENES_MAKE_SLOT 904u /* U::Destructible: makes them in its zone's scene */
#define JOIN_SCENES_ACTIVE 7u      /* X4: a thing has a body from this level on */
#define JOIN_SCENES_GROUP (1u << RC_VIEW_SCENES)
#define JOIN_SCENES_CLOCK 0x28u     /* double: the time the scene is stepped to; -1 before its first step */
#define JOIN_SCENES_STEP_FROM 0x678u /* double in its physics system: the time of the step before */
#define JOIN_SCENES_STEPPED(clock) ((clock) > -0.9999) /* X4's own test, 0xba600 */
#ifndef X4MP_RUST_JOIN_WORLD
static struct {
    uint32_t others, swap, missing, unnamed, moved, made, left, clocks, waits, grown, full;
    int in;
    void *left_by[VSC_ENTRIES]; /* the sector each scene of the table was left by in the session */
    const char *why, *anchor; /* scene A here and in the session: same, other, - not named */
} join_scenes;                /* the rows' numbers */

static uint64_t join_scenes_name(void *object) {
    uint64_t runtime = 0;
    unsigned klass = 0;
    if (!object || !join_read((unsigned char *)object + 8, &runtime, 8) || !runtime) {
        return 0;
    }
    return join_key(runtime, &klass);
}
/* A sector of its own, or a scene that waits until it is empty: something a joiner has to know. */
static uint32_t join_scenes_others(const uint64_t *w, uint32_t n, uint64_t tick) {
    uint32_t others = 0;
    for (uint32_t p = 0; n == JOIN_SCENES_WORDS && p < JOIN_SCENES_PLACES; p++, w += JOIN_SCENES_EACH) {
        others += w[0] != 0 || (w[2] && tick < w[2] + VSC_GRACE);
    }
    return others;
}
static uint64_t join_scenes_anchor_name(void *scene) {
    void *anchor = NULL;
    return scene && join_read((unsigned char *)scene + X4_OFF_PHYSICS_SCENE_ANCHOR, &anchor, 8)
                   ? join_scenes_name(anchor)
                   : 0;
}
/* A sector or its anchor has no name (a zone its last ship has just left): the bodies' places are in that
 * zone's frame. */
static int join_scenes_nameless(const vsc_entry_t *e) {
    return e->scene && e->sector && (!join_scenes_name(e->sector) || !join_scenes_anchor_name(e->scene));
}
/* Made behind the physics of this very step: X4's next step only sets its clock (join_scenes_clocks). */
static int join_scenes_fresh(const vsc_entry_t *e) {
    double clock = 0.0;
    return e->scene && join_read((unsigned char *)e->scene + JOIN_SCENES_CLOCK, &clock, 8) &&
           !JOIN_SCENES_STEPPED(clock);
}
/* 1: decline this save, before X4 is asked for one: the relay asks for a later step. Alike on every saver. A
 * scene that rests with bodies in it (some 60 steps, VSC_GRACE at most) waits too: its sector is not in the
 * table any more, so a joiner could not make them. */
static int join_scenes_pending(uint64_t tick, char *why, size_t cap) {
    uint32_t nameless = 0, fresh = 0, rests = 0;
    if (vsc_created && InterlockedCompareExchange(&vsc_active, 0, 0)) {
        for (uint32_t p = 0; p < JOIN_SCENES_PLACES; p++) {
            const vsc_entry_t *e = p ? &vsc_entries[p - 1u] : &vsc_a;
            nameless += (unsigned)join_scenes_nameless(e);
            fresh += (unsigned)join_scenes_fresh(e);
            rests += p && e->released && !e->sector && !vsc_free(e, tick);
        }
    }
    if (nameless) {
        snprintf(why, cap, "scenes_anchor:%u", nameless);
    } else if (fresh) {
        snprintf(why, cap, "scenes_new:%u", fresh);
    } else if (rests) {
        snprintf(why, cap, "scenes_rest:%u", rests);
    }
    return nameless || fresh || rests;
}
/* The saver, between two steps on the main thread: the table as the latch of T left it. 0: one without a name
 * after all, no package. Row: full= scenes past their rest that still hold bodies, which a joiner lacks. */
static int join_scenes_saved(join_tables *t) {
    char row[200];
    unsigned klass = 0;
    memset(&join_scenes, 0, sizeof(join_scenes));
    t->scenes = vsc_created && InterlockedCompareExchange(&vsc_active, 0, 0)
                        ? calloc(JOIN_SCENES_WORDS, sizeof(*t->scenes))
                        : NULL;
    t->nscenes = t->scenes ? JOIN_SCENES_WORDS : 0;
    for (uint32_t p = 0; p < JOIN_SCENES_PLACES && t->scenes; p++) {
        const vsc_entry_t *e = p ? &vsc_entries[p - 1u] : &vsc_a;
        uint64_t *w = t->scenes + p * JOIN_SCENES_EACH;
        if (!e->scene) {
            continue;
        }
        w[0] = join_scenes_name(e->sector);
        w[1] = !p || e->sector ? join_scenes_anchor_name(e->scene) : 0;
        w[2] = e->sector ? 0 : e->released;
        w[3] = 1;
        w[4] = p && !e->sector ? join_scenes_name(e->left) : 0;
        join_scenes.unnamed += (unsigned)join_scenes_nameless(e);
        join_scenes.full += w[2] && !vsc_free(e, w[2]);
    }
    for (unsigned i = 0; i < VIEW_MAX && t->scenes; i++) {
        uint64_t *w = t->scenes + JOIN_SCENES_PLACES * JOIN_SCENES_EACH + 2u * i;
        w[0] = (uint64_t)(vsc_view_entry[i] + 1);
        w[1] = vsc_view_id[i] ? join_key(vsc_view_id[i], &klass) : 0;
    }
    join_scenes.others = join_scenes_others(t->scenes, t->nscenes, t->gate.tick);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SCENES_SAVED tick=%llu words=%u others=%u pinned=%d "
                           "unnamed=%u full=%u\r\n",
                           (unsigned long long)t->gate.tick, t->nscenes, join_scenes.others,
                           t->scenes && t->scenes[0], join_scenes.unnamed, join_scenes.full);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
    return !join_scenes.unnamed;
}

/* ---- The joiner ---- */

static void *join_scenes_home_native(void) {
    return rc_ancestor(x4_component_pointer(x4_universe_player(x4_universe_get())), X4_CLASS_SECTOR);
}
static void join_scenes_make_native(void *object) {
    void **vtable = *(void ***)object;
    ((void (*)(void *))vtable[JOIN_SCENES_MAKE_SLOT])(object);
}
/* tests replace them: the sector X4 answers scene A for, and X4's maker */
static void *(*join_scenes_home)(void) = join_scenes_home_native;
static void (*join_scenes_make)(void *) = join_scenes_make_native;

/* Player 1's sector has a scene of the table in the session (another player was there before, or stayed where
 * scene A is). Its bodies are in scene A here, as X4 loads them: the two scenes change places, in X4's two
 * globals too, which every reader asks anew. */
static void join_scenes_change(unsigned k) {
    void *const a = vsc_a.scene, *const other = vsc_entries[k].scene;
    InterlockedExchangePointer((void *volatile *)(X4P(VSC_SCENE_A)), other);
    if (k) {
        InterlockedExchangePointer(&vsc_extra[k - 1u], a);
    } else {
        InterlockedExchangePointer((void *volatile *)(X4P(VSC_SCENE_B)), a);
    }
    vsc_a.scene = other;
    vsc_entries[k].scene = a;
    join_scenes.swap = k + 1u;
}
static void *join_scenes_here(const join_tables *mine, uint64_t portable) {
    unsigned char *object = portable ? join_object(join_runtime_of(mine, portable)) : NULL;
    join_scenes.missing += portable && !object;
    return object;
}
/* As many scenes as in the session, whose table grows (view_scenes/table.h): a place without a scene would
 * be a sector without a floor here, and the end of X4 where it is player 1's own. */
static int join_scenes_as_many(const join_tables *s) {
    for (unsigned k = 1; k < VSC_ENTRIES; k++) {
        if (!s->scenes[(k + 1u) * JOIN_SCENES_EACH + 3u] || vsc_entries[k].scene) {
            continue;
        }
        if (vsc_grow() != k) {
            return 0;
        }
        ++join_scenes.grown;
    }
    return 1;
}
/* One scene as the session's: its sector, its anchor by X4's own call, how long it waits, who left it. */
static void join_scenes_place(vsc_entry_t *e, const uint64_t *w, const join_tables *mine) {
    vsc_entry_t at = *e;
    const uint64_t moves = vsc_moves;
    void *const sector = join_scenes_here(mine, w[0]);
    at.point = join_scenes_here(mine, w[1]);
    if (at.point && e->scene) {
        vsc_anchor(&at);
        join_scenes.moved += vsc_moves != moves;
    }
    e->point = sector ? at.point : NULL;
    e->released = w[2];
    MemoryBarrier();
    e->sector = sector;
}
/* X4 asks our table from here on. The rest of the region camera goes in at the end of the admission
 * (session/join/join_passes.h) and finds this group in. The MoveWorker, whose code it is, stands. */
static int join_scenes_ask_native(void) {
    const ULONGLONG started = GetTickCount64();
    while (!mt_worker_parked()) {
        if (GetTickCount64() - started >= MT_TIMEOUT_MS) {
            join_scenes.why = "worker";
            return 0;
        }
        Sleep(1);
    }
    InterlockedExchange(&vsc_active, 1);
    if (!rc_install_group(RC_VIEW_SCENES)) {
        InterlockedExchange(&vsc_active, 0);
        rc_remove_patches();
        join_scenes.why = "slot";
        return 0;
    }
    return 1;
}
static int (*join_scenes_ask)(void) = join_scenes_ask_native; /* tests replace it */
static int join_scenes_in(const join_tables *s, const join_tables *mine) {
    const uint64_t *w = s->scenes;
    join_scenes.why = !vsc_armed || !(rc_armed_groups & JOIN_SCENES_GROUP) ? "off"
                      : vsc_created                                        ? "late"
                      : !vsc_create() || !join_scenes_as_many(s)           ? "create"
                                                                           : "-";
    if (*join_scenes.why != '-') {
        return 0;
    }
    void *const home = join_scenes_home();
    for (unsigned k = 0; home && k < VSC_ENTRIES; k++) {
        const uint64_t sector = w[(k + 1u) * JOIN_SCENES_EACH];
        if (sector && join_object(join_runtime_of(mine, sector)) == home) {
            join_scenes_change(k);
            break;
        }
    }
    for (uint32_t p = 0; p < JOIN_SCENES_PLACES; p++, w += JOIN_SCENES_EACH) {
        join_scenes_place(p ? &vsc_entries[p - 1u] : &vsc_a, w, mine);
        if (p) {
            vsc_entries[p - 1u].left = join_scenes.left_by[p - 1u];
        }
    }
    for (unsigned i = 0; i < VIEW_MAX; i++, w += 2) { /* who held which scene at the latch of T */
        vsc_view_entry[i] = w[0] <= VSC_ENTRIES ? (int)w[0] - 1 : -1;
        vsc_view_id[i] = w[1] ? join_runtime_of(mine, w[1]) : 0;
    }
    return join_scenes_ask();
}
/* Before the levels. */
static void join_admit_scenes(const join_tables *s, const join_tables *mine) {
    memset(&join_scenes, 0, sizeof(join_scenes));
    join_scenes.why = "none";
    join_scenes.anchor = "-";
    join_scenes.others = join_scenes_others(s->scenes, s->nscenes, s->gate.tick);
    if (s->nscenes && s->scenes[1]) {
        const uint64_t here = join_scenes_anchor_name(*(void *volatile *)(X4P(VSC_SCENE_A)));
        join_scenes.anchor = here == s->scenes[1] ? "same" : "other";
    }
    for (unsigned k = 0; s->nscenes && k < VSC_ENTRIES; k++) {
        const uint64_t left = s->scenes[(k + 1u) * JOIN_SCENES_EACH + 4u];
        join_scenes.left_by[k] = left ? join_object(join_runtime_of(mine, left)) : NULL;
    }
    if (join_scenes.others) {
        join_scenes.in = join_scenes_in(s, mine);
    }
}
/* NULL, or why this join must not go on: another sector with a player has not the session's physics here. */
static const char *join_scenes_refused(void) {
    return !join_scenes.others    ? NULL
           : !join_scenes.in      ? "world:scenes_off"
           : join_scenes.missing ? "world:scenes_missing"
                                  : NULL;
}
/* A thing that rises to where X4 gives it a body, beside another player: X4's own change, from the load's
 * level (admit/attention.h). The direct write left out what the change does. */
static int join_scenes_wakes(uint32_t was, uint32_t level) {
    return join_scenes.in && was < JOIN_SCENES_ACTIVE && level >= JOIN_SCENES_ACTIVE;
}
static int join_scenes_body(const unsigned char *object, uint32_t which) {
    void *record = NULL;
    return join_read(object + JOIN_SCENES_BODY + which * 8u, &record, 8) && record;
}
/* Behind the levels, before any place or shape: a body the session has and this PC has not, by X4's maker.
 * What it makes is on the load list, as all a load makes. */
static void join_admit_scene_bodies(const join_tables *s, const join_tables *mine) {
    char row[240];
    for (uint32_t i = 0; i < s->nbody && join_scenes.in; i++) {
        const join_body_rec *r = &s->body[i];
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        if (!object || r->which >= JOIN_SCENES_BODIES || join_scenes_body(object, r->which)) {
            continue;
        }
        join_ids_admit_load = 1;
        join_scenes_make(object);
        join_ids_admit_load = 0;
        *(join_scenes_body(object, r->which) ? &join_scenes.made : &join_scenes.left) += 1u;
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SCENES tick=%llu in=%d why=%s a=%s others=%u swap=%u "
                           "anchors=%u missing=%u made=%u left=%u\r\n",
                           (unsigned long long)s->gate.tick, join_scenes.in, join_scenes.why,
                           join_scenes.anchor, join_scenes.others, join_scenes.swap, join_scenes.moved,
                           join_scenes.missing, join_scenes.made, join_scenes.left);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* A scene's physics system (NULL: no scene) and its clock; counts the parts that wait for a file. */
static unsigned char *join_scenes_system(void *scene, double *clock) {
    unsigned char *system = NULL;
    uint64_t shapes = 0, meshes = 0;
    if (!scene || !join_read((unsigned char *)scene + JOIN_SCENES_CLOCK, clock, 8) ||
        !join_read((unsigned char *)scene + X4_OFF_PHYSICS_SCENE_SYSTEM, &system, 8) || !system ||
        !join_read(system + X4_OFF_PHYSICS_SYSTEM_SHAPE_REQUESTS_COUNT, &shapes, 8) ||
        !join_read(system + X4_OFF_PHYSICS_SYSTEM_MESH_REQUESTS_COUNT, &meshes, 8)) {
        return NULL;
    }
    join_scenes.waits += (uint32_t)(shapes + meshes);
    return system;
}
/* Everybody is together at T, but the session has parted before: its table goes along all the same, so that
 * who parts next gets the same scene on every PC. Without that the table is made in the first own step
 * (vsc_frame), as in every session; here as vsc_frame makes it. */
static void join_scenes_remember(const join_tables *s) {
    uint64_t parted = 0;
    for (unsigned k = 0; s->nscenes && k < VSC_ENTRIES; k++) {
        parted |= s->scenes[(k + 1u) * JOIN_SCENES_EACH + 2u];
    }
    if (join_scenes.in || !parted || !vsc_armed || (!vsc_created && !vsc_create())) {
        return;
    }
    InterlockedExchange(&vsc_active, 1);
    (void)join_scenes_as_many(s);
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].scene && !vsc_entries[k].sector) {
            vsc_entries[k].released = s->scenes[(k + 1u) * JOIN_SCENES_EACH + 2u];
            vsc_entries[k].left = join_scenes.left_by[k];
        }
    }
}
/* The end of the admission, behind the passes (who joins two players in one sector makes the table there).
 * X4's first step of a scene only sets its clock: what is in it stands still in that step. The scenes just
 * made take the clock of those X4 has stepped, so step T+1 moves the other sectors as the session's
 * (third-three-0296m17t2: two touches against 14). Note JOIN_SCENES_CLOCK: set= scenes given it; waits= parts
 * of shapes without their file, 0 wanted; grown= scenes made because the session's table had grown. */
static void join_scenes_clocks(const join_tables *s) {
    unsigned char *system[JOIN_SCENES_PLACES] = {NULL};
    double clock[JOIN_SCENES_PLACES], now = -1.0;
    char row[180];
    join_scenes_remember(s);
    join_scenes.clocks = join_scenes.waits = 0;
    for (uint32_t p = 0; vsc_created && p < JOIN_SCENES_PLACES; p++) {
        system[p] = join_scenes_system(p ? vsc_entries[p - 1u].scene : vsc_a.scene, &clock[p]);
        now = system[p] && clock[p] > now ? clock[p] : now;
    }
    for (uint32_t p = 0; JOIN_SCENES_STEPPED(now) && p < JOIN_SCENES_PLACES; p++) {
        unsigned char *const scene = p ? vsc_entries[p - 1u].scene : vsc_a.scene;
        if (system[p] && !JOIN_SCENES_STEPPED(clock[p])) {
            memcpy(scene + JOIN_SCENES_CLOCK, &now, 8);
            memcpy(system[p] + JOIN_SCENES_STEP_FROM, &now, 8);
            ++join_scenes.clocks;
        }
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SCENES_CLOCK tick=%llu set=%u clock=%.6f waits=%u "
                           "grown=%u\r\n",
                           (unsigned long long)s->gate.tick, join_scenes.clocks, now, join_scenes.waits,
                           join_scenes.grown);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
#endif
