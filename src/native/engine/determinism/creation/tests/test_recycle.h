/* Simulated clients use the same ID allocation order and different free schedules.
 * Every allocation, receipt and list must agree through missed proposals and hot joins.
 * One client keeps a batch of objects that the others free. Those IDs must never come back. */
#define TEST_RRC_LAG 3u
#define TEST_RRC_RING 8192u          /* steps a free is scheduled ahead at most */
#define TEST_RRC_SLOTS 8u
typedef struct {
    uint32_t *items, n, cap;
} test_rrc_due;
typedef struct {
    test_rid_process p;
    rrc_t r;
    test_rrc_due due[TEST_RRC_RING];
    char sent[16][2 * (RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES) + 1];
} test_rrc_client;
static void test_rrc_use(test_rrc_client *c) {
    test_rid_select(c->p.map);
    rrc = &c->r;
}
static void test_rrc_push(test_rrc_due *d, uint32_t i) {
    if (d->n == d->cap) {
        d->cap = d->cap ? d->cap * 2u : 64u;
        d->items = realloc(d->items, d->cap * sizeof(*d->items));
        assert(d->items);
    }
    d->items[d->n++] = i;
}
/* The step object i (allocated at step born) is freed on client c; 0: never on that client. */
static uint32_t test_rrc_die(uint32_t i, uint32_t born, unsigned c, unsigned clients, uint32_t burst,
                             uint32_t stray) {
    const uint64_t h = lockstep_mix((uint64_t)i * 0x9e3779b97f4a7c15ULL + 1u),
                   g = lockstep_mix(((uint64_t)i << 8) ^ c ^ 0x1a7eULL);
    if (!(h % 16u)) {
        return 0;                                                 /* lives for good, on every client */
    }
    if (clients > 1 && i >= stray && i < stray + 40u && c == 0) {
        return 0;              /* 40 objects client 1 never frees */
    }
    if (i >= burst && i < burst + 480u) {
        return born + 500u + (clients > 1 && c == 1 ? 1800u : 0u); /* a batch, 1,800 steps late on client 2 */
    }
    uint32_t die = born + 50u + (uint32_t)((h >> 8) % 2000u);
    if (!(g % 10000u)) {
        die += 1500u + (uint32_t)((g >> 16) % 500u); /* now and then one late on one client */
    }
    return die;
}
/* The frees of run A (9 Dec, two clients on one PC, 150 ms; RUNTIME_IDS fepoch=/frees= of both
 * clients): about 37 shared frees a step, the per-epoch counts of the clients within 0-22 of each
 * other, EXCEPT one batch: at steps 47-49 client 2 alone freed 768 shared slots of objects from the
 * load (right after building its own view and UI on the local lists), and client 1 freed only about
 * 30 % of them in the next 10,000 steps. Here: 40 allocations a step; the load's batch (every other
 * object of the first 39 steps) freed at 47-49 on every client but client 1, which frees 30 % of it
 * 1,000-9,000 steps later and the rest never; one object in 400 freed 300-4,000 steps late on one
 * client; one in 2,000 never on one client; ids-1's batch of 480 freed 1,800 steps late on client 2.
 * test_rrc_live 2: a load's batch of 6,000 (every object of the first 150 steps, freed at 160-162),
 * far more than one round's table peels, so the load level must split it up. */
static unsigned test_rrc_live;
static uint32_t
        test_rrc_wait; /* rrc wait in the sessions (0: the sessions written before RRC_WAIT, their numbers) */
/* A key is offered only RRC_WAIT rounds after its free: every key flagged offered in the pool froze
 * at least wait rounds after it. */
static void test_rrc_waited(const rrc_t *r) {
    for (uint32_t i = 0; i < r->pool_n; i++) {
        if (r->pool[i].flags & RRC_OFFERED) {
            assert(r->pool[i].round + r->wait <= r->round);
        }
    }
}
static uint32_t test_rrc_die_live(uint32_t i, uint32_t born, unsigned c, unsigned clients, uint32_t per_step,
                                  uint32_t burst) {
    const uint64_t h = lockstep_mix((uint64_t)i * 0x9e3779b97f4a7c15ULL + 1u),
                   g = lockstep_mix(((uint64_t)i << 8) ^ c ^ 0x11feULL),
                   w = lockstep_mix((uint64_t)i * 0xc2b2ae3d27d4eb4fULL ^ 0x57a7ULL);
    if (test_rrc_live == 2u && i < 150u * per_step) { /* a load's batch too big for one table */
        if (c) {
            return 160u + i % 3u;
        }
        return w % 10u < 3u ? 1160u + (uint32_t)((w >> 8) % 6000u) : 0u;
    }
    if (i < 39u * per_step && (i & 1u)) { /* the load's batch */
        if (c) {
            return 47u + i % 3u;
        }
        return w % 10u < 3u ? 1047u + (uint32_t)((w >> 8) % 7000u) : 0u;
    }
    if (!(h % 16u)) {
        return 0; /* lives for good, on every client */
    }
    if (clients > 1 && !((h >> 32) % 2000u) && (h >> 44) % clients == c) {
        return 0; /* never on this one client */
    }
    if (i >= burst && i < burst + 480u) {
        return born + 500u + (clients > 1 && c == 1 ? 1800u : 0u);
    }
    uint32_t die = born + 20u + (uint32_t)((h >> 8) % 1500u);
    if (!((h >> 40) % 400u) && (g >> 4) % clients == 0u) {
        die += 300u + (uint32_t)((g >> 16) % 3700u); /* late on about one client in clients */
    }
    return die;
}
/* clients slots, the first `simulated` of them run (the rest are silent: the relay's stand-ins);
 * recycle on or off. */
/* The joiner's load: the saver's live objects at their slots and generations, every block the saver
 * has (the join save's objects as lockstep_join_ids.h places them). */
static void test_rrc_load(test_rrc_client *joiner, const test_rrc_client *saver) {
    while (joiner->p.blocks < saver->p.blocks) {
        test_rid_append_block(joiner->p.map, joiner->p.blocks++);
    }
    for (uint32_t slot = 1; slot <= saver->p.blocks * RID_BLOCK_LAST; slot++) {
        if (!rid_slot_used(saver->p.map, slot)) {
            continue;
        }
        unsigned entry;
        unsigned char *b = rid_bucket(joiner->p.map, slot, &entry);
        rid_slot_set_generation(joiner->p.map, slot, rid_slot_generation(saver->p.map, slot));
        *(uint32_t *)(b + 0x1c) |= 1u << (entry * 4u + 16u);
        *test_rid_entry(joiner->p.map, slot) = (uint64_t)(uintptr_t)joiner->p.map;
    }
    *(uint32_t *)(joiner->p.map + RID_F_LIVE) = *(uint32_t *)(saver->p.map + RID_F_LIVE);
}

static void test_rrc_admit(test_rrc_client **c, unsigned clients, unsigned simulated, uint32_t t,
                           unsigned joiner, uint32_t handover, uint32_t join_at, uint32_t handover_after,
                           int recycle, char *payloads, unsigned *silent) {
    /* a joiner's slot is the relay's stand-in until its own proposals are admitted */
    unsigned silent_now = ((1u << clients) - 1u) & ~((1u << simulated) - 1u);
    if (joiner && t < handover + TEST_RRC_LAG) {
        silent_now |= 1u << joiner;
    }
    /* the join's records, every client at the same step: SAVE_AT (T ahead) and the HANDOVER (H ahead;
     * the joiner too) */
    if (handover_after && recycle && t + 30u == join_at) {
        for (unsigned k = 0; k < simulated; k++) {
            rrc_join_open(&c[k]->r, simulated + 1u, join_at);
        }
    }
    /* another player's ABORT while the joiner is still silent: the rounds stay held */
    if (handover_after && recycle && t == join_at + 40u) {
        for (unsigned k = 0; k < simulated; k++) {
            rrc_join_close(&c[k]->r, 1u, 0);
        }
    }
    if (handover_after && recycle && t + 10u == handover) {
        for (unsigned k = 0; k < simulated; k++) {
            rrc_join_close(&c[k]->r, joiner + 1u, (uint64_t)handover + 1u);
        }
    }
    /* the admission of t: the proposals of t-LAG, the same string on every client */
    payloads[0] = 0;
    for (unsigned k = 0; k < clients; k++) {
        if (k) {
            strcat(payloads, ",");
        }
        if (k < simulated && t > TEST_RRC_LAG && !(joiner && k == joiner && t - TEST_RRC_LAG < handover)) {
            strcat(payloads, c[k]->sent[(t - TEST_RRC_LAG) % 16u]);
        }
    }
    *silent = silent_now;
}

static void test_rrc_simulate(test_rrc_client *x, uint64_t *ids, unsigned k, uint32_t t, uint32_t per_step,
                              unsigned clients, uint32_t steps, uint32_t burst, uint32_t stray) {
    /* the frame: the same allocations in the same order */
    for (uint32_t a = 0; a < per_step; a++) {
        const uint64_t i = (uint64_t)(t - 1u) * per_step + a, id = test_rid_insert(&x->p);
        if (!k) {
            ids[i] = id;
        } else {
            assert(ids[i] == id);
        }
        const uint32_t die = test_rrc_live ? test_rrc_die_live((uint32_t)i, t, k, clients, per_step, burst)
                                           : test_rrc_die((uint32_t)i, t, k, clients, burst, stray);
        if (die && die <= steps) {
            assert(die > t && die - t < TEST_RRC_RING);
            test_rrc_push(&x->due[die % TEST_RRC_RING], (uint32_t)i);
        }
    }
    /* its frees: in allocation order on odd clients, the other way on even ones */
    test_rrc_due *d = &x->due[t % TEST_RRC_RING];
    for (uint32_t m = 0; m < d->n; m++) {
        const uint32_t i = d->items[k % 2u ? m : d->n - 1u - m];
        assert(rid_remove(x->p.map, ids[i]) & 1u);
    }
    d->n = 0;
    /* the boundary */
    CRITICAL_SECTION *lock = rid_map_lock(x->p.map);
    EnterCriticalSection(lock);
    assert(rrc_frame(&x->r, x->p.map, t));
    LeaveCriticalSection(lock);
}

static int test_rrc_propose(test_rrc_client *x, uint32_t t, unsigned k, int recycle) {
    /* the proposal of t: a budget that differs by client and step, sometimes none; now and then
     * refused (hex characters: run A's blobs held 40-60 of their 240 bytes before the cells, so 5 to
     * 8 cells fit) */
    const size_t budget = (t + k) % 7u ? 2u * (RRC_HEAD_BYTES + (5u + (t + k) % 4u) * RRC_CELL_BYTES) : 0u;
    char *out = x->sent[t % 16u];
    out[0] = 0;
    if (recycle) {
        const int n = rrc_report_text(&x->r, x->p.map, t, budget, out, sizeof(x->sent[0]));
        assert(n >= 0 && (size_t)n <= budget && (size_t)n == strlen(out));
        if (n && !((t + 3u * k) % 11u)) {
            out[0] = 0;
            rrc_refused(&x->r, t);
            return 1;
        }
    }
    return 0;
}

static test_rrc_client *test_rrc_join_client(test_rrc_client **c, unsigned simulated,
                                             uint32_t handover_after) {
    test_rrc_client *j = c[simulated] = calloc(1, sizeof(test_rrc_client));
    assert(j);
    j->p = test_rid_new();
    test_rrc_load(j, c[0]);
    rrc_buf state;
    CRITICAL_SECTION *lock = rid_map_lock(c[0]->p.map);
    EnterCriticalSection(lock);
    assert(rrc_join_export(&c[0]->r, c[0]->p.map, &state));
    LeaveCriticalSection(lock);
    assert(!rrc_join_import(&j->r, j->p.map, state.b, state.n - 1u, simulated + 1u) &&
           !strcmp(j->r.stage, "join_list")); /* torn */
    {
        uint32_t blocks = 0, high = 0;
        assert(rrc_join_peek(state.b, state.n, &blocks, &high) && blocks == c[0]->p.blocks &&
               !rrc_join_peek(state.b, 3, &blocks, &high));
    }
    assert(rrc_join_import(&j->r, j->p.map, state.b, state.n, simulated + 1u) &&
           !strcmp(j->r.stage, "joined") && j->r.own_slot == simulated + 1u && j->r.wait == RRC_WAIT);
    j->r.wait = test_rrc_wait; /* as the session's clients */
    free(state.b);
    assert(j->r.join_open == (handover_after ? 1u << simulated : 0u) && j->r.join_t == c[0]->r.join_t);
    assert(j->r.round == c[0]->r.round && j->r.phase == c[0]->r.phase && j->r.pool_n == c[0]->r.pool_n);
    for (unsigned f = RID_F_LIVE; f < RID_F_BLOCKS; f += 4) {
        if (f != 0x48 && f != RID_F_GENERATION) {
            assert(*(uint32_t *)(j->p.map + f) == *(uint32_t *)(c[0]->p.map + f));
        }
    }
    return j;
}

static uint32_t test_rrc_reschedule(test_rrc_client *j, const uint64_t *ids, uint32_t t, uint32_t per_step,
                                    unsigned simulated, unsigned clients, uint32_t burst, uint32_t stray,
                                    uint32_t handover_after, uint32_t steps) {
    uint32_t unsaved = 0;
    /* its own frees from here: what it loaded alive dies on its own schedule (at once if the others
     * had freed it) */
    for (uint64_t i = 0; i < (uint64_t)t * per_step; i++) {
        const uint32_t slot = (uint32_t)ids[i] & RID_SLOT_MASK;
        if (!rid_slot_used(j->p.map, slot) ||
            rid_slot_generation(j->p.map, slot) != (uint32_t)(ids[i] >> 25)) {
            continue;
        }
        if (handover_after && i % 997u == 7u &&
            !(i >= stray && i < stray + 40u)) { /* the save leaves it out: not on the joiner */
            unsigned entry;
            unsigned char *b = rid_bucket(j->p.map, slot, &entry);
            *(uint32_t *)(b + 0x1c) &= ~(1u << (entry * 4u + 16u));
            *(uint32_t *)(j->p.map + RID_F_LIVE) -= 1u;
            ++unsaved;
            continue;
        }
        uint32_t die = test_rrc_live ? test_rrc_die_live((uint32_t)i, 1u + (uint32_t)(i / per_step),
                                                         simulated, clients, per_step, burst)
                                     : test_rrc_die((uint32_t)i, 1u + (uint32_t)(i / per_step), simulated,
                                                    clients, burst, stray);
        if (!die) {
            continue;
        }
        if (die <= t) {
            die = t + 1u;
        }
        if (die <= steps) {
            test_rrc_push(&j->due[die % TEST_RRC_RING], (uint32_t)i);
        }
    }
    return unsaved;
}

static void test_rrc_equal(test_rrc_client **c, unsigned simulated, int recycle) {
    /* Equal lists: the same next ID, the same slots from head to tail, the same free count, the same
     * generations. The live count (+RID_F_LIVE) is NOT equal and need not be: it counts each client's
     * own objects, and this test has client 1 keep 40 that the others free and lets one client's
     * stragglers lag (as X4 does); what the design promises is the list and so every ID handed out.
     * Each client's live count must match the slots its own map holds. */
    for (unsigned k = 0; k < simulated; k++) {
        unsigned char *m = c[k]->p.map;
        uint32_t used = 0;
        for (uint32_t slot = 1; slot <= c[k]->p.blocks * RID_BLOCK_LAST; slot++) {
            used += (uint32_t)rid_slot_used(m, slot);
        }
        assert(*(uint32_t *)(m + RID_F_LIVE) == used);
    }
    for (unsigned k = 1; k < simulated; k++) {
        unsigned char *m0 = c[0]->p.map, *mk = c[k]->p.map;
        assert(c[k]->p.blocks == c[0]->p.blocks && rid_next(m0) == rid_next(mk));
        for (unsigned f = RID_F_FREE; f <= RID_F_TAIL; f += 4) {
            assert(*(uint32_t *)(m0 + f) == *(uint32_t *)(mk + f)); /* free, +0x48, generation, head, tail */
        }
        for (uint32_t at = *(uint32_t *)(m0 + RID_F_HEAD), bt = *(uint32_t *)(mk + RID_F_HEAD); at || bt;
             at = (uint32_t)(*test_rid_entry(m0, at) >> 32), bt = (uint32_t)(*test_rid_entry(mk, bt) >> 32)) {
            assert(at == bt && !rid_slot_used(m0, at) && !rid_slot_used(mk, at) &&
                   rid_slot_generation(m0, at) == rid_slot_generation(mk, at));
        }
        /* off the list a slot may differ (one client's straggler, a stray never freed), never an
         * object both hold */
        for (uint32_t slot = 1; slot <= c[0]->p.blocks * RID_BLOCK_LAST; slot++) {
            if (rid_slot_used(m0, slot) && rid_slot_used(mk, slot)) {
                assert(rid_slot_generation(m0, slot) == rid_slot_generation(mk, slot));
            }
        }
        if (recycle) {
            assert(c[k]->r.released == c[0]->r.released && c[k]->r.decisions == c[0]->r.decisions &&
                   c[k]->r.groups_ok == c[0]->r.groups_ok && c[k]->r.groups_failed == c[0]->r.groups_failed &&
                   c[k]->r.round == c[0]->r.round && c[k]->r.level == c[0]->r.level &&
                   c[k]->r.disp_n == c[0]->r.disp_n && c[k]->r.banned == c[0]->r.banned &&
                   (!c[0]->r.disp_n ||
                    !memcmp(c[k]->r.disp, c[0]->r.disp,
                            c[0]->r.disp_n *
                                    sizeof(*c[0]->r.disp)))); /* the dispute list: the same everywhere */
        }
    }
}

static void test_rrc_observed(test_rrc_client **c, unsigned simulated, unsigned clients, uint32_t steps,
                              uint32_t per_step, unsigned join_at, uint32_t handover_after, uint64_t total,
                              uint32_t burst, const uint64_t *ids, unsigned level_peak) {
    /* Run A's frees: what every client has freed one round before the end comes back (at least 90 %
     * of it), and the highest slot handed out stays flat: in the second half of the session it grows
     * by little more than the objects that live for good (one in 16), where set mode alone climbs by
     * every allocation. */
    const uint32_t start = handover_after || join_at ? simulated - 1u : simulated;
    uint64_t eligible = 0;
    for (uint64_t i = 0; i < total; i++) {
        uint32_t last = 0;
        const uint32_t born = 1u + (uint32_t)(i / per_step);
        for (unsigned k = 0; k < start && last != UINT32_MAX; k++) {
            const uint32_t die = test_rrc_die_live((uint32_t)i, born, k, clients, per_step, burst);
            last = !die ? UINT32_MAX : die > last ? die : last;
        }
        eligible += last + RRC_ROUND * 2u <= steps;
    }
    uint32_t high1 = 0, high2 = 0;
    for (uint64_t i = total / 4u; i < total; i++) {
        const uint32_t slot = (uint32_t)ids[i] & RID_SLOT_MASK;
        if (i < total / 2u) {
            if (slot > high1) {
                high1 = slot;
            }
        } else if (slot > high2) {
            high2 = slot;
        }
    }
    const double share = eligible ? (double)c[0]->r.released / (double)eligible : 0.0;
    for (unsigned k = 0; k < simulated; k++) {
        test_rrc_waited(&c[k]->r);
    }
    printf("runtime IDs recycling, run A's frees%s%s: released %llu of %llu freed everywhere (%.1f "
           "%%), highest slot %u at half time, %u at the end (set mode alone: +%llu); "
           "groups %llu/%llu, disputes %llu, set aside for good %u, highest load level %u\n",
           test_rrc_live == 2u ? " (a batch of 6,000)" : "",
           test_rrc_wait ? " (each key offered RRC_WAIT rounds after its free)" : "",
           (unsigned long long)c[0]->r.released, (unsigned long long)eligible, 100.0 * share, high1, high2,
           (unsigned long long)(total / 2u), (unsigned long long)c[0]->r.groups_ok,
           (unsigned long long)c[0]->r.groups_failed, (unsigned long long)c[0]->r.disputes, c[0]->r.banned,
           level_peak);
    /* what froze in the last wait rounds has not come back yet */
    assert(share >= 0.90 - (double)test_rrc_wait * RRC_ROUND / (double)steps &&
           high2 < high1 + total / 2u / 8u);
    if (start > 1) {
        assert(c[0]->r.disputes &&
               c[0]->r.banned); /* the load's batch and the strays set aside, for good where never freed */
    }
    if (start > 1 && test_rrc_live == 2u) {
        assert(level_peak > 0u); /* a batch too big for one table raised the load level */
    }
    {
        char row[1000];
        assert(rrc_status_text(&c[0]->r, row, sizeof(row)) > 0 && strstr(row, " last=") &&
               strstr(row, " level="));
        if (start == 2u && test_rrc_live == 1u) {
            printf("  %s\n", row);
        }
    }
}

static void test_rrc_reused(test_rrc_client **c, unsigned simulated, unsigned clients, uint32_t steps,
                            uint32_t per_step, uint32_t handover_after, uint64_t total, uint32_t burst,
                            uint32_t stray, const uint64_t *ids, uint64_t refusals) {
    /* Slots came back: the head stayed in block 0 (1.2 M allocations; without recycling block 1 is
     * appended, below); a join's hold skips the freezes between T and H. */
    const uint32_t held = handover_after ? handover_after / RRC_ROUND + 1u : 0u;
    assert(c[0]->r.released > total / 2u && c[0]->r.decisions >= steps / RRC_ROUND - 2u - held &&
           c[0]->p.blocks == 1u && refusals);
    /* ...and the slots linked back go first (in front of the head): the highest slot handed out stays
     * near what the session holds (about 381,000 for these 1.2 M allocations; 0.5-0.56 M with a
     * join's held rounds), far below block 0's end, where linking at the tail took every fresh slot
     * first. */
    {
        uint32_t highest = 0;
        for (uint64_t i = 0; i < total; i++) {
            if (((uint32_t)ids[i] & RID_SLOT_MASK) > highest) {
                highest = (uint32_t)ids[i] & RID_SLOT_MASK;
            }
        }
        assert(highest < (handover_after ? 0xa0000u : 0x70000u));
    }
    if (simulated > 1) {
        assert(c[0]->r.disputes); /* the late batch and the strays were found and set aside */
    }
    /* The 40 that client 1 never frees: freed once on the others (generation 1, unused), never handed
     * out again. */
    for (uint32_t i = stray; simulated > 1 && i < stray + 40u; i++) {
        if (!test_rrc_die(i, 1u + i / per_step, 1u, clients, burst, stray)) {
            continue; /* one that lives for good anyway */
        }
        const uint32_t slot = (uint32_t)ids[i] & RID_SLOT_MASK;
        assert(rid_slot_used(c[0]->p.map, slot) && !rid_slot_generation(c[0]->p.map, slot));
        for (unsigned k = 1; k < simulated; k++) {
            assert(!rid_slot_used(c[k]->p.map, slot) && rid_slot_generation(c[k]->p.map, slot) == 1u);
        }
    }
    if (simulated > 1) {
        assert(c[1]->r.forgotten + c[1]->r.dropped > 0 && c[1]->r.kept > 0);
    }
    char text[1000];
    assert(rrc_status_text(&c[0]->r, text, sizeof(text)) > 0 && strstr(text, "on=1 slot=1 stage=on "));
}

static void test_rrc_clients_start(test_rrc_client **c, unsigned simulated, int recycle) {
    for (unsigned k = 0; k < simulated; k++) {
        c[k] = calloc(1, sizeof(test_rrc_client));
        assert(c[k]);
        c[k]->p = test_rid_new();
        if (recycle) {
            rid_mode = RID_SET;
            rid_sealed = 0;
            assert(rrc_arm(&c[k]->r, k + 1u) && c[k]->r.forget == RRC_FORGET && c[k]->r.wait == RRC_WAIT);
            if (!test_rrc_live) {
                c[k]->r.forget = 8u;
            }
            c[k]->r.wait = test_rrc_wait;
        }
    }
}

static void test_rrc_clients_close(test_rrc_client **c, unsigned simulated, uint64_t *ids) {
    for (unsigned k = 0; k < simulated; k++) {
        for (unsigned d = 0; d < TEST_RRC_RING; d++) {
            free(c[k]->due[d].items);
        }
        rrc_reset(&c[k]->r);
        test_rid_free_process(&c[k]->p);
        free(c[k]);
    }
    free(ids);
}

static void test_rrc_receive(test_rrc_client *x, unsigned k, uint32_t t, unsigned clients,
                             const char *payloads, unsigned silent_now, char receipt[][160]) {
    assert(rrc_agree_text(&x->r, x->p.map, t, clients, payloads, silent_now, receipt[k], sizeof(receipt[k])) >
           0);
    assert(!strcmp(receipt[k], receipt[0]));
}

static void test_rrc_log_session(unsigned clients, unsigned simulated, int recycle, uint32_t join_at,
                                 uint32_t handover_after, uint32_t steps, uint32_t per_step) {
    /* the session's name first, on stderr beside a failed assert's line, so a failure names its session */
    fprintf(stderr,
            "runtime IDs recycling session: %u slots (%u playing), recycle %s, join at %u, handover "
            "%u later, %u steps x %u\n",
            clients, simulated, recycle ? "on" : "off", join_at, handover_after, steps, per_step);
}

static void test_rrc_session_join(unsigned clients, unsigned simulated, int recycle, uint32_t steps,
                                  uint32_t per_step, uint32_t join_at, uint32_t handover_after) {
    test_rrc_client *c[TEST_RRC_SLOTS];
    const uint64_t total = (uint64_t)steps * per_step;
    test_rrc_log_session(clients, simulated, recycle, join_at, handover_after, steps, per_step);
    const uint32_t handover = handover_after ? join_at + handover_after
                                             : join_at + 1u; /* H: the joiner's proposals count from here */
    uint32_t unsaved = 0;
    fflush(stderr);
    uint64_t *ids = calloc((size_t)total, sizeof(*ids));
    assert(ids);
    const uint32_t burst = 2000u * per_step, stray = 1000u * per_step + 7u;
    test_rrc_clients_start(c, simulated, recycle);
    char receipt[TEST_RRC_SLOTS][160],
            payloads[TEST_RRC_SLOTS * (2 * (RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES) + 1) + 8];
    uint64_t refusals = 0;
    unsigned joiner = 0, level_peak = 0;
    for (uint32_t t = 1; t <= steps; t++) {
        unsigned silent_now;
        test_rrc_admit(c, clients, simulated, t, joiner, handover, join_at, handover_after, recycle, payloads,
                       &silent_now);
        for (unsigned k = 0; k < simulated; k++) {
            test_rrc_client *x = c[k];
            test_rrc_use(x);
            if (recycle) {
                test_rrc_receive(x, k, t, clients, payloads, silent_now, receipt);
            }
            test_rrc_simulate(x, ids, k, t, per_step, clients, steps, burst, stray);
            if (x->r.level > level_peak) {
                level_peak = x->r.level;
            }
            refusals += test_rrc_propose(x, t, k, recycle);
        }
        if (join_at && t == join_at) {
            assert(recycle && simulated < clients);
            test_rrc_client *j = test_rrc_join_client(c, simulated, handover_after);
            unsaved += test_rrc_reschedule(j, ids, t, per_step, simulated, clients, burst, stray,
                                           handover_after, steps);
            joiner = simulated++;
        }
    }
    test_rrc_equal(c, simulated, recycle);
    if (recycle && test_rrc_live) {
        test_rrc_observed(c, simulated, clients, steps, per_step, join_at, handover_after, total, burst, ids,
                          level_peak);
    } else if (recycle) {
        test_rrc_reused(c, simulated, clients, steps, per_step, handover_after, total, burst, stray, ids,
                        refusals);
    } else {
        assert(c[0]->p.blocks == 2u); /* set mode alone: every slot once, past block 0 */
    }
    test_rrc_clients_close(c, simulated, ids);
    if (handover_after) {
        assert(unsaved > (test_rrc_live ? 5u : 50u));
    }
    printf("runtime IDs recycling: %u slots (%u playing), recycle %s, join at %u (handover %u later, "
           "%u left out of the save), %llu allocations equal on every client PASS\n",
           clients, simulated, recycle ? "on" : "off", join_at, handover_after, unsaved,
           (unsigned long long)total);
}
static void test_rrc_session(unsigned clients, unsigned simulated, int recycle, uint32_t steps,
                             uint32_t per_step) {
    test_rrc_session_join(clients, simulated, recycle, steps, per_step, 0, 0);
}

static void test_rrc_group_load(uint32_t round, uint64_t *out) {
    uint32_t n;
    /* a key's group moves with the round (keys that failed together are split up the next time) */
    {
        unsigned moved = 0;
        for (uint32_t s = 1; s <= 1000u; s++) {
            moved += rrc_group(rrc_key(s, 1u), round) != rrc_group(rrc_key(s, 1u), round + 1u);
        }
        assert(moved > 800u);
    }
    /* 40 differences in every group still peel (a group peels about 65): a 640-key difference agrees
     * in every group */
    {
        static rrc_cell c[RRC_TOTAL], z[RRC_TOTAL];
        memset(c, 0, sizeof(c));
        memset(z, 0, sizeof(z));
        unsigned per[RRC_GROUPS] = {0};
        for (uint32_t s = 1; s <= 200000u; s++) {
            const uint64_t key = rrc_key((2u * RID_BLOCK_LAST) + s, 2u);
            const unsigned g = rrc_group(key, round);
            if (per[g] < 40u) {
                rrc_toggle(c + g * RRC_CELLS, key, 1);
                ++per[g];
            }
        }
        for (unsigned g = 0; g < RRC_GROUPS; g++) {
            n = 0;
            assert(rrc_decode(c + g * RRC_CELLS, z + g * RRC_CELLS, g, round, out, &n, RRC_UNION_MAX) &&
                   n == 40u);
        }
    }
}

/* The table: a key in, out, the difference of two tables peeled into exactly the keys that differ;
 * too many differences refuse. */
static void test_rrc_table(void) {
    static rrc_cell a[RRC_TOTAL], b[RRC_TOTAL];
    uint64_t out[RRC_UNION_MAX];
    uint32_t n;
    memset(a, 0, sizeof(a));
    memset(b, 0, sizeof(b));
    const uint32_t round = 5u;
    for (uint32_t s = 1; s <= 5000u; s++) {
        const uint64_t key = rrc_key(s, s % 3u);
        rrc_toggle(a + rrc_group(key, round) * RRC_CELLS, key, 1);
        if (s % 500u) {
            rrc_toggle(b + rrc_group(key, round) * RRC_CELLS, key, 1);
        }
    }
    const uint64_t extra = rrc_key(0x123456u, 7u);
    rrc_toggle(b + rrc_group(extra, round) * RRC_CELLS, extra, 1); /* in b only */
    uint32_t found = 0;
    int extra_seen = 0;
    for (unsigned g = 0; g < RRC_GROUPS; g++) {
        n = 0;
        assert(rrc_decode(a + g * RRC_CELLS, b + g * RRC_CELLS, g, round, out, &n, RRC_UNION_MAX));
        for (uint32_t i = 0; i < n; i++) {
            assert(rrc_group(out[i], round) == g);
            if (out[i] == extra) {
                extra_seen = 1;
            } else {
                const uint32_t s = (uint32_t)(out[i] & RID_SLOT_MASK);
                assert(!(s % 500u) && out[i] == rrc_key(s, s % 3u));
            }
            ++found;
        }
    }
    assert(found == 11u && extra_seen);
    /* the same table twice: nothing differs; a key out again: back to empty */
    for (unsigned g = 0; g < RRC_GROUPS; g++) {
        n = 0;
        assert(rrc_decode(a + g * RRC_CELLS, a + g * RRC_CELLS, g, round, out, &n, RRC_UNION_MAX) && !n);
    }
    test_rrc_group_load(round, out);
    /* 5,000 differences cannot peel: every group refuses (the round keeps them pending) */
    memset(b, 0, sizeof(b));
    unsigned refused = 0;
    for (unsigned g = 0; g < RRC_GROUPS; g++) {
        n = 0;
        refused += !rrc_decode(a + g * RRC_CELLS, b + g * RRC_CELLS, g, round, out, &n, RRC_UNION_MAX);
    }
    assert(refused == RRC_GROUPS);
    /* a cell on the wire and back */
    unsigned char bytes[RRC_CELL_BYTES];
    rrc_cell cell = {(UINT16_MAX - 1u), 0x123456789abcULL, 0xfedcba987654ULL}, back;
    rrc_cell_put(bytes, &cell);
    rrc_cell_get(bytes, &back);
    assert(back.count == cell.count && back.key == cell.key && back.check == cell.check);
    puts("runtime IDs recycling table: differences peeled exactly, too many refused PASS");
}

static void test_rrc_admissions(rrc_t *r, unsigned char *map, const char *out) {
    char receipt[160];
    /* refusals: not hex, a wrong version, a length that is not the cells', too short, too few or too
     * many fields */
    static const char *const bad[] = {",zz", ",0201000000000001", ",010100000000000200", ",01010000005001"};
    for (unsigned i = 0; i < 4; i++) {
        assert(!rrc_agree_text(r, map, 603, 2, bad[i], 0, receipt, sizeof(receipt)));
    }
    assert(!rrc_agree_text(r, map, 603, 2, "", 0, receipt, sizeof(receipt)) &&
           !rrc_agree_text(r, map, 603, 2, ",,", 0, receipt, sizeof(receipt)));
    assert(rrc_agree_text(r, map, 603, 2, ",", 0, receipt, sizeof(receipt)) &&
           !strcmp(receipt, "RIDS_1|1|1|0|0|0|0000000000000000"));
    /* another round's cells count as late; slot 2's own cell 0 admitted */
    {
        char row[300];
        snprintf(row, sizeof(row), ",%s", out);
        row[4] = '9';
        assert(rrc_agree_text(r, map, 604, 2, row, 0, receipt, sizeof(receipt)) && r->late == 1 &&
               !r->got[1]);
    }
    {
        char row[300];
        snprintf(row, sizeof(row), ",%s", out);
        assert(rrc_agree_text(r, map, 604, 2, row, 0, receipt, sizeof(receipt)) && r->got[1] == 1 &&
               r->have[1][0]);
    }
}

/* The wire: payload shape, refusals, a round's cells sent once and again only when not admitted. */
static void test_rrc_wire(void) {
    test_rid_process p = test_rid_new();
    rrc_t *r = calloc(1, sizeof(rrc_t));
    assert(r);
    char out[256];
    rid_mode = RID_OFF;
    assert(!rrc_arm(r, 1) && !strcmp(r->stage, "recycle_phase"));
    rid_mode = RID_SET;
    rid_sealed = 1;
    assert(!rrc_arm(r, 1));
    rid_sealed = 0;
    assert(!rrc_arm(r, 0) && !rrc_arm(r, 9) && rrc_arm(r, 2) && rrc_arm(r, 2) && !rrc_arm(r, 1));
    assert(!rrc_report_text(r, p.map, 1, 400, out, sizeof(out))); /* no round frozen */
    EnterCriticalSection(rid_map_lock(p.map));
    assert(rrc_frame(r, p.map, 599) && r->phase == RRC_IDLE && rrc_frame(r, p.map, 600) &&
           r->phase == RRC_SENDING && r->round == 1);
    LeaveCriticalSection(rid_map_lock(p.map));
    assert(!rrc_report_text(r, p.map, 601, 2 * (RRC_HEAD_BYTES + RRC_CELL_BYTES) - 2, out,
                            sizeof(out))); /* no room for one cell */
    assert(rrc_report_text(r, p.map, 601, 400, out, sizeof(out)) ==
                   (int)(2 * (RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES)) &&
           !strncmp(out, "0101000000000008", 16));
    rrc_refused(r, 601);
    assert(r->cursor == 0);
    assert(rrc_report_text(r, p.map, 602, 2 * (RRC_HEAD_BYTES + RRC_CELL_BYTES), out, sizeof(out)) ==
                   (int)(2 * (RRC_HEAD_BYTES + RRC_CELL_BYTES)) &&
           r->cursor == 1);
    test_rrc_admissions(r, p.map, out);
    /* every cell sent once: then the first one not admitted, only RRC_RESEND steps after the last proposal */
    r->cursor = RRC_TOTAL;
    r->sent_tick = 700;
    assert(!rrc_report_text(r, p.map, 700 + RRC_RESEND - 1, 400, out, sizeof(out)) &&
           rrc_report_text(r, p.map, 700 + RRC_RESEND, 400, out, sizeof(out)) &&
           !strncmp(out + 10, "010008", 6));
    rrc_reset(r);
    free(r);
    test_rid_free_process(&p);
    rid_mode = RID_OFF;
    puts("runtime IDs recycling wire: payloads, refusals, resends PASS");
}
#include "determinism/creation/tests/test_recycle_apart.h"
/* Two joins at once: each slot's records end its own hold only, and a slot that is none opens nothing. */
static void test_rrc_two_joins(void) {
    rrc_t *r = calloc(1, sizeof(*r));
    assert(r);
    r->on = 1;
    rrc_join_open(r, 0, 90);
    rrc_join_open(r, RRC_CLIENTS + 1u, 90);
    assert(!r->join_open);
    rrc_join_open(r, 2, 100);
    rrc_join_open(r, 3, 700);
    assert(r->join_open == 6u && r->join_t == 100u && r->join_end == 700u + RRC_JOIN_HOLD);
    rrc_join_close(r, 2, 0); /* its ABORT */
    assert(r->join_open == 4u && !r->hold_until);
    rrc_join_close(r, 1, 0); /* a player's who left */
    assert(r->join_open == 4u);
    rrc_join_close(r, 3, 901); /* its HANDOVER */
    assert(!r->join_open && r->hold_until == 901u);
    free(r);
}
static void test_runtime_ids_recycle(void) {
    unsigned char *saved_map = test_rid_map();
    const uint32_t saved_base = rid_base;
    rrc_t *saved_rrc = rrc;
    rid_remove_native = test_rid_remove_native;
    InterlockedExchange(&rid_active, 1);
    rid_base = 1;
    test_rrc_table();
    test_rrc_wire();
    test_rrc_two_joins();
    test_rrc_session(2, 2, 0, 12000u, 100u); /* the control: set mode alone appends block 1 */
    test_rrc_session(1, 1, 1, 12000u, 100u);
    test_rrc_session(2, 2, 1, 12000u, 100u);
    test_rrc_session(3, 3, 1, 12000u, 100u);
    test_rrc_session(3, 2, 1, 12000u,
                     100u); /* slot 3 open or dropped: the relay's stand-in, not waited for */
    test_rrc_session(8, 8, 1, 12000u, 100u);
    test_rrc_session_join(3, 2, 1, 12000u, 100u, 4111u,
                          0); /* slot 3 drops in at step 4111, mid-round; the late batch still in flight */
    test_rrc_session_join(3, 2, 1, 12000u, 100u, 4200u, 0); /* at a round's freeze */
    test_rrc_session_join(
            3, 2, 1, 12000u, 100u, 4111u,
            1500u); /* as the gate joins: SAVE_AT, handover 1,500 steps later (two freezes held) */
    test_rrc_session_join(4, 3, 1, 12000u, 100u, 4200u,
                          2000u); /* a freeze at T itself, slot 4 silent past three held freezes */
    /* run A's frees (test_rrc_die_live): 1, 2, 3 and 8 clients, joins with a late handover */
    test_rrc_live = 1;
    test_rrc_session(1, 1, 1, 24000u, 40u);
    test_rrc_session(2, 2, 1, 24000u, 40u);
    test_rrc_session(3, 3, 1, 24000u, 40u);
    test_rrc_session(8, 8, 1, 24000u, 40u);
    test_rrc_session_join(3, 2, 1, 24000u, 40u, 6111u, 1500u);
    test_rrc_session_join(4, 3, 1, 24000u, 40u, 6200u, 2000u);
    test_rrc_live = 2;
    test_rrc_session(2, 2, 1, 24000u, 40u);
    test_rrc_session(8, 8, 1, 24000u, 40u);
    /* RRC_WAIT (the session default): a key comes back only RRC_WAIT rounds after its free, so the
     * slots that cycle are spread over more rounds (the generation's wrap: ~2,000 hours instead of
     * ~550 at any pace); the same pattern, with joins */
    test_rrc_live = 1;
    test_rrc_wait = RRC_WAIT;
    test_rrc_session(2, 2, 1, 24000u, 40u);
    test_rrc_session(8, 8, 1, 24000u, 40u);
    test_rrc_session_join(3, 2, 1, 24000u, 40u, 6111u, 1500u);
    test_rrc_wait = 0;
    test_rrc_live = 0;
    test_rrc_apart();
    test_rrc_apart_in_a_joins_save();
    test_rrc_apart_refused();
    InterlockedExchange(&rid_active, 0);
    rid_remove_native = NULL;
    rid_base = saved_base;
    rrc = saved_rrc;
    rid_mode = RID_OFF;
    rid_sealed = 0;
    test_rid_select(saved_map);
}
