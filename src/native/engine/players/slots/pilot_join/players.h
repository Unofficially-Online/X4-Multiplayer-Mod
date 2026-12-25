/* Pilot join, part: the joiner's side, R1 and R2: pilot_players parsed, each slot's player and seat rebuilt
 * with the session's IDs. */

static int join_ids_replay(const uint64_t *ids,
                           unsigned n); /* session/join/join_ids.h (the hot join's allocator) */
#ifndef X4MP_RUST_JOIN_IDS
static unsigned join_ids_replay_n, join_ids_replay_done, join_ids_replay_other,
        join_ids_replay_wrong; /* its counters (tentative) */
#else /* the Rust state as session/join/join_ids/rust.h declares it, needed before it */
unsigned *x4jids_state_join_ids_replay_n(void);
#define join_ids_replay_n (*x4jids_state_join_ids_replay_n())
unsigned *x4jids_state_join_ids_replay_done(void);
#define join_ids_replay_done (*x4jids_state_join_ids_replay_done())
unsigned *x4jids_state_join_ids_replay_other(void);
#define join_ids_replay_other (*x4jids_state_join_ids_replay_other())
unsigned *x4jids_state_join_ids_replay_wrong(void);
#define join_ids_replay_wrong (*x4jids_state_join_ids_replay_wrong())
#endif
static char pjoin_why_text[192];
static uint64_t pjoin_replay_got(unsigned i); /* core/gate.c: join_ids_replay_got[i] of the last replay */
static int join_ids_replay_end(void);
static int join_package_line(const char *name, char *out,
                             size_t capacity); /* core/gate.c: a line of the package's LUA section */
static pjoin_slot_rx pjoin_rx[PILOT_SLOTS + 1];
static unsigned pjoin_rx_mask, pjoin_rx_slots; /* slots with a player to rebuild; the session's slot mask */
static int pjoin_resumed;
static const char *pjoin_resume_why = "-";
/* pilot_players (pjoin_state's text): 1 parsed into pjoin_rx; 0 refused (pjoin_resume_why). The construct's and
 * the seat's ranges must be the whole list of IDs, one behind the other. */
static int pjoin_parse_players(const char *text) {
    unsigned mask = 0;
    int used = 0;
    memset(pjoin_rx, 0, sizeof(pjoin_rx));
    pjoin_rx_mask = 0;
    pjoin_rx_slots = 0;
    if (!text || sscanf(text, "v2/m%x%n", &mask, &used) != 1 || (mask & 1u) || mask >= (1u << PILOT_SLOTS)) {
        pjoin_resume_why = "players_head";
        return 0;
    }
    text += used;
    while (*text) {
        unsigned k = 0;
        if (sscanf(text, "|%u:%n", &k, &used) != 1 || k < 2 || k > PILOT_SLOTS || !(mask >> (k - 1) & 1u)) {
            pjoin_resume_why = "players_slot";
            return 0;
        }
        text += used;
        if (!strncmp(text, "none", 4)) {
            text += 4;
            continue;
        }
        pjoin_slot_rx *r = &pjoin_rx[k];
        for (unsigned step = 0; step < PJOIN_STEPS; step++) {
            unsigned a = 0, b = 0;
            if (sscanf(text, step ? ",%x-%x%n" : "%x-%x%n", &a, &b, &used) != 2 || b < a) {
                pjoin_resume_why = "players_range";
                return 0;
            }
            r->range[step][0] = a;
            r->range[step][1] = b;
            text += used;
        }
        if (*text == ';') {
            text++;
            for (;;) {
                unsigned long long id = 0, created = 0;
                unsigned tick = 0;
                if (r->n >= PJOIN_IDS_MAX ||
                    sscanf(text, "%llx:%llx:%x%n", &id, &created, &tick, &used) != 3) {
                    pjoin_resume_why = "players_ids";
                    return 0;
                }
                r->ids[r->n] = id;
                r->created[r->n] = created;
                r->tick[r->n] = tick;
                r->n++;
                text += used;
                if (*text != ',') {
                    break;
                }
                text++;
            }
        }
        const uint32_t(*range)[2] = r->range;
        if (range[PJOIN_CONSTRUCT][0] || range[PJOIN_SEAT][0] != range[PJOIN_CONSTRUCT][1] ||
            range[PJOIN_SEAT][1] != r->n || range[PJOIN_SEAT][0] > r->n || !r->n) {
            pjoin_resume_why = "players_count";
            return 0;
        }
        r->listed = 1;
        pjoin_rx_mask |= 1u << (k - 1);
    }
    pjoin_rx_slots = mask;
    return 1;
}
/* The session's created identities of slot k's rebuilt objects, before the boundary resolves this frame's
 * creations (determinism/creation/world_created.h: a runtime already in the table is skipped there, counted
 * duplicate, and takes no ordinal). */
__attribute__((unused)) static int pjoin_created_keys(unsigned k, unsigned n) {
    const pjoin_slot_rx *r = &pjoin_rx[k];
    if (!created_enabled()) {
        return 1;
    }
    int ok = 1;
    AcquireSRWLockExclusive(&created_lock);
    for (unsigned i = 0; ok && i < n && i < r->n; i++) {
        if (!r->created[i]) {
            continue;
        }
        if (created_find_runtime(r->ids[i]) || created_find_id(r->created[i])) {
            ok = 0;
        } else {
            ok = created_live_add(r->ids[i], r->created[i], r->tick[i]);
        }
    }
    if (ok) {
        InterlockedIncrement64(&world_created_generation);
    }
    ReleaseSRWLockExclusive(&created_lock);
    return ok;
}
/* The steps' own IDs as the session has them, those not replayed here as well: every client writes the next join's
 * package, and the packages must be the same. The body's connect is redone here and notes its own. */
static void pjoin_took_adopt(unsigned k) {
    const pjoin_slot_rx *r = &pjoin_rx[k];
    for (unsigned step = PJOIN_CONSTRUCT; step <= PJOIN_SEAT; step++) {
        const uint32_t first = r->range[step][0], n = r->range[step][1] - first;
        pjoin_took[k][step][0] = n;
        memcpy(pjoin_took[k][step] + 1, r->ids + first, n * sizeof(*r->ids));
    }
}
/* R1: slot k's player and seat as the session built them at take-2 and take-1, with the session's runtime IDs
 * (one replay around both) and created identities. */
static int pjoin_rebuild_slot(unsigned k) {
    const pjoin_slot_rx *r = &pjoin_rx[k];
    if (pslots[k].player) {
        pjoin_resume_why = "rebuild_player_exists";
        return 0;
    }
    /* The loaded ship has its PlayerController already: the seat adopts it, so only the construct's IDs
     * are replayed; the session's take() allocation stays an unused slot here (set mode never hands a slot
     * out twice). */
    unsigned char *ship = pilot_slots[k - 1].resolved ? pilot_slots[k - 1].object : NULL;
    const int adopt = ship && pslot_controller_has(ship, PSLOT_CONTROLLER_CLASS, NULL) == 1;
    /* At a secondary post at T (m5's post, pslot_start_post): the seat there takes no controller, so only the
     * construct's IDs as well; the session's own take allocations (its pilot seat before the post) stay
     * unused slots here. */
    const int post = pslot_start_post[k][0] != 0;
    const unsigned n = adopt || post ? r->range[PJOIN_CONSTRUCT][1] - r->range[PJOIN_CONSTRUCT][0] : r->n;
    if (!n || n > r->n) {
        pjoin_resume_why = "rebuild_count";
        return 0;
    }
    if (!join_ids_replay(r->ids, n)) {
        snprintf(pjoin_why_text, sizeof(pjoin_why_text), "rebuild_ids_arm:slot%u:n%u:id%llx:why%llu", k, n,
                 (unsigned long long)pjoin_replay_got(0), (unsigned long long)pjoin_replay_got(1));
        pjoin_resume_why = pjoin_why_text;
        return 0;
    }
    pslot_adopt = adopt;
    pchair_hold = 1;
    phelm_hold = 1; /* the save holds this seat's chair and NPC pilot state: no chair post, no signal */
    const int built = pslot_construct(k) && pslot_seat(k);
    pslot_adopt = 0;
    pchair_hold = 0;
    phelm_hold = 0;
    const int placed = join_ids_replay_end();
    if (!built) {
        pjoin_resume_why = pslot_why;
        return 0;
    }
    if (!placed) {
        snprintf(pjoin_why_text, sizeof(pjoin_why_text),
                 "rebuild_ids:slot%u:adopt%d:n%u:done%u:other%u:wrong%u:got%llx,%llx", k, adopt,
                 join_ids_replay_n, join_ids_replay_done, join_ids_replay_other, join_ids_replay_wrong,
                 (unsigned long long)pjoin_replay_got(0), (unsigned long long)pjoin_replay_got(1));
        pjoin_resume_why = pjoin_why_text;
        return 0;
    }
    if (adopt && !(pjoin_adopted >> (k - 1) & 1u)) {
        pjoin_resume_why = "rebuild_adopt";
        return 0;
    }
    if (post && !pslots[k].at_post) {
        pjoin_resume_why = "rebuild_post";
        return 0;
    }
    if (!pjoin_created_keys(k, n)) {
        pjoin_resume_why = "rebuild_created";
        return 0;
    }
    pjoin_took_adopt(k);
    return 1;
}
