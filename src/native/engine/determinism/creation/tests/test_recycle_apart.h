/* Players apart: two clients that make the same far objects and each its own near ones, far more of them on one.
 * Each takes its own slots back. Every ID from the first wave on must be larger than all before it on its client, so
 * two far objects stand in the same order on both; the highest slot must stop rising; a joiner that comes with one
 * client's state must hand out that client's IDs for as long as their worlds are the same. */
#define TEST_APART_RING 4096u
#define TEST_APART_FAR 20u
typedef struct {
    test_rid_process p;
    rrc_t r;
    struct {
        uint64_t *ids;
        uint32_t n, cap;
    } due[TEST_APART_RING];
    char sent[16][2 * (RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES) + 1];
    uint64_t highest_id, made;
    uint32_t highest_slot, own_objects;
} test_apart_client;

static void test_apart_use(test_apart_client *c) {
    test_rid_select(c->p.map);
    rrc = &c->r;
}
static void test_apart_later(test_apart_client *c, uint32_t t, uint64_t id) {
    const unsigned at = t % TEST_APART_RING;
    if (c->due[at].n == c->due[at].cap) {
        c->due[at].cap = c->due[at].cap ? c->due[at].cap * 2u : 64u;
        c->due[at].ids = realloc(c->due[at].ids, c->due[at].cap * sizeof(uint64_t));
        assert(c->due[at].ids);
    }
    c->due[at].ids[c->due[at].n++] = id;
}
static uint64_t test_apart_make(test_apart_client *c, uint32_t t, uint64_t what) {
    const uint64_t h = lockstep_mix(what * 0x9e3779b97f4a7c15ULL + 1u), id = test_rid_insert(&c->p);
    const uint32_t slot = (uint32_t)id & RID_SLOT_MASK;
    assert(!c->r.waves || id > c->highest_id);
    c->highest_id = id > c->highest_id ? id : c->highest_id;
    c->highest_slot = slot > c->highest_slot ? slot : c->highest_slot;
    ++c->made;
    if (h % 4096u) { /* the others live for good */
        test_apart_later(c, t + 20u + (uint32_t)((h >> 16) % 3000u), id);
    }
    return id;
}
/* Step t: the far objects in one order on every client, the client's own ones between them; its frees; the boundary. */
static void test_apart_step(test_apart_client *c, uint32_t t, uint32_t split, uint64_t *far_ids) {
    for (uint32_t i = 0; i < TEST_APART_FAR; i++) {
        far_ids[i] = test_apart_make(c, t, (uint64_t)t * TEST_APART_FAR + i);
        if (t > split && i < c->own_objects) {
            (void)test_apart_make(c, t, ((uint64_t)c->own_objects << 40) + (uint64_t)t * 64u + i);
        }
    }
    const unsigned at = t % TEST_APART_RING;
    for (uint32_t i = 0; i < c->due[at].n; i++) {
        assert(rid_remove(c->p.map, c->due[at].ids[i]) & 1u);
    }
    c->due[at].n = 0;
    EnterCriticalSection(rid_map_lock(c->p.map));
    assert(rrc_frame(&c->r, c->p.map, t));
    LeaveCriticalSection(rid_map_lock(c->p.map));
}
/* The proposals of three steps ago to every client; the receipts, which stay compared, are the same. */
static void test_apart_admit(test_apart_client **c, unsigned clients, uint32_t t, uint32_t split) {
    char payloads[2 * sizeof(c[0]->sent[0]) + 8], receipt[3][160];
    snprintf(payloads, sizeof(payloads), "%s,%s", t > 3u ? c[0]->sent[(t - 3u) % 16u] : "",
             t > 3u ? c[1]->sent[(t - 3u) % 16u] : "");
    for (unsigned k = 0; k < clients; k++) {
        test_apart_use(c[k]);
        if (t > split) {
            rrc_part(&c[k]->r, c[k]->p.map);
        }
        assert(rrc_agree_text(&c[k]->r, c[k]->p.map, t, 2, payloads, 0, receipt[k], sizeof(receipt[k])) > 0 &&
               !strcmp(receipt[k], receipt[0]));
    }
}
static test_apart_client *test_apart_join(const test_apart_client *saver) {
    test_apart_client *j = calloc(1, sizeof(*j));
    assert(j);
    j->p = test_rid_new();
    while (j->p.blocks < saver->p.blocks) {
        test_rid_append_block(j->p.map, j->p.blocks++);
    }
    for (uint32_t slot = 1; slot <= saver->p.blocks * RID_BLOCK_LAST; slot++) {
        if (rid_slot_used(saver->p.map, slot)) {
            unsigned entry;
            unsigned char *b = rid_bucket(j->p.map, slot, &entry);
            rid_slot_set_generation(j->p.map, slot, rid_slot_generation(saver->p.map, slot));
            *(uint32_t *)(b + 0x1c) |= 1u << (entry * 4u + 16u);
            *test_rid_entry(j->p.map, slot) = (uint64_t)(uintptr_t)j->p.map;
        }
    }
    *(uint32_t *)(j->p.map + RID_F_LIVE) = *(uint32_t *)(saver->p.map + RID_F_LIVE);
    rrc_buf state;
    assert(rrc_join_export(&saver->r, saver->p.map, &state) &&
           rrc_join_import(&j->r, j->p.map, state.b, state.n, 2u));
    free(state.b);
    assert(j->r.apart == saver->r.apart && j->r.generation == saver->r.generation &&
           rrc_run_left(&j->r, j->p.map) == rrc_run_left(&saver->r, saver->p.map));
    j->highest_id = saver->highest_id;
    j->own_objects = saver->own_objects;
    for (unsigned at = 0; at < TEST_APART_RING; at++) {
        for (uint32_t i = 0; i < saver->due[at].n; i++) {
            test_apart_later(j, at, saver->due[at].ids[i]);
        }
    }
    return j;
}
static void test_apart_close(test_apart_client *c) {
    for (unsigned at = 0; at < TEST_APART_RING; at++) {
        free(c->due[at].ids);
    }
    rrc_reset(&c->r);
    test_rid_free_process(&c->p);
    free(c);
}
static void test_rrc_apart(void) {
    const uint32_t split = 3700u, join_at = 20000u, steps = 60000u; /* the round of step 3600 is open */
    test_apart_client *c[3] = {calloc(1, sizeof(test_apart_client)), calloc(1, sizeof(test_apart_client)),
                               NULL};
    uint64_t far_ids[3][TEST_APART_FAR], before[3][TEST_APART_FAR] = {{0}};
    uint32_t apart_slots = 0, highest_mid = 0;
    assert(c[0] && c[1]);
    for (unsigned k = 0; k < 2u; k++) {
        c[k]->p = test_rid_new();
        c[k]->own_objects = k ? 3u : 18u;
        rid_mode = RID_SET;
        rid_sealed = 0;
        assert(rrc_arm(&c[k]->r, k + 1u));
    }
    for (uint32_t t = 1; t <= steps; t++) {
        const unsigned clients = c[2] ? 3u : 2u;
        test_apart_admit(c, clients, t, split);
        for (unsigned k = 0; k < clients; k++) {
            test_apart_use(c[k]);
            test_apart_step(c[k], t, split, far_ids[k]);
            for (uint32_t i = 0; c[k]->r.waves > 1u && i < TEST_APART_FAR; i++) {
                assert(far_ids[k][i] > (i ? far_ids[k][i - 1u] : before[k][TEST_APART_FAR - 1u]));
            }
            memcpy(before[k], far_ids[k], sizeof(before[k]));
            if (k < 2u) {
                c[k]->sent[t % 16u][0] = 0;
                (void)rrc_report_text(&c[k]->r, c[k]->p.map, t, 400, c[k]->sent[t % 16u],
                                      sizeof(c[k]->sent[0]));
            }
        }
        apart_slots += t > split && far_ids[0][0] != far_ids[1][0];
        if (c[2]) { /* the same world as client 1's: its IDs, wave after wave */
            assert(!memcmp(far_ids[2], far_ids[0], sizeof(far_ids[0])) &&
                   c[2]->highest_id == c[0]->highest_id);
        }
        if (t == join_at) {
            c[2] = test_apart_join(c[0]);
        }
        if (t == steps / 2u) {
            highest_mid = c[0]->highest_slot;
        }
    }
    assert(apart_slots > steps / 2u && c[0]->made > 2200000u && c[2]);
    for (unsigned k = 0; k < 3u; k++) {
        const rrc_t *r = &c[k]->r;
        assert(r->apart && r->phase == RRC_IDLE && r->round == steps / RRC_ROUND && !r->run_out &&
               !r->waves_missed);
        assert(r->waves > 3u && r->released > c[k]->made / 2u && c[k]->p.blocks == 1u);
        assert(c[k]->highest_slot < 0x90000u && rid_walk(c[k]->p.map));
        char row[1200];
        assert(rrc_status_text(r, row, sizeof(row)) > 0 && strstr(row, " apart=1 waves="));
    }
    assert(c[0]->highest_slot < highest_mid + 0xc000u); /* it stopped rising */
    printf("runtime IDs apart: %llu and %llu objects, %llu and %llu waves, highest slot %u and %u, each ID "
           "above the last PASS\n",
           (unsigned long long)c[0]->made, (unsigned long long)c[1]->made, (unsigned long long)c[0]->r.waves,
           (unsigned long long)c[1]->r.waves, c[0]->highest_slot, c[1]->highest_slot);
    for (unsigned k = 0; k < 3u; k++) {
        test_apart_close(c[k]);
    }
}
/* The players part in the step of a join's save, a round's time is the next one: the joiner, who is told a step
 * later than the others, has their round count all the same (it is in the compared receipt). */
static void test_rrc_apart_in_a_joins_save(void) {
    const uint32_t save = 2u * RRC_ROUND - 1u;
    test_apart_client *c = calloc(1, sizeof(*c));
    assert(c);
    c->p = test_rid_new();
    rid_mode = RID_SET;
    rid_sealed = 0;
    test_apart_use(c);
    assert(rrc_arm(&c->r, 1));
    c->r.round = 1u;
    rrc_join_open(&c->r, 2u, save);
    assert(rrc_frame(&c->r, c->p.map, save));
    test_apart_client *j = test_apart_join(c);
    assert(!j->r.apart);
    for (uint32_t t = save + 1u; t <= save + 1u + RRC_ROUND; t++) {
        test_apart_use(c);
        rrc_part(&c->r, c->p.map);
        assert(rrc_frame(&c->r, c->p.map, t));
        test_apart_use(j);
        if (t > save + 1u) {
            rrc_part(&j->r, j->p.map);
        }
        assert(rrc_frame(&j->r, j->p.map, t) && j->r.round == c->r.round && j->r.phase == c->r.phase);
    }
    assert(c->r.round == 2u && c->r.apart && j->r.apart);
    test_apart_close(j);
    test_apart_close(c);
}
/* What stops the gate, with nothing changed: a pending slot in use, one of another generation, one twice. */
static void test_rrc_apart_refused(void) {
    test_rid_process p = test_rid_new();
    rrc_t *r = calloc(1, sizeof(rrc_t));
    uint64_t ids[4];
    assert(r);
    rid_mode = RID_SET;
    rid_sealed = 0;
    test_rid_select(p.map);
    rrc = r;
    assert(rrc_arm(r, 1));
    rrc_part(r, p.map);
    for (unsigned i = 0; i < 4u; i++) {
        ids[i] = test_rid_insert(&p);
    }
    assert(rid_remove(p.map, ids[1]) & 1u && r->pool_n == 1u);
    r->wait = 0;
    r->round = 1;
    const uint32_t head = *(uint32_t *)(p.map + RID_F_HEAD), listed = *(uint32_t *)(p.map + RID_F_FREE);
    ++r->pool[0].gen;
    assert(!rrc_frame(r, p.map, 1) && !strcmp(r->stage, "recycle_slot"));
    --r->pool[0].gen;
    r->pool[0].slot = (uint32_t)ids[2] & RID_SLOT_MASK;
    assert(!rrc_frame(r, p.map, 1) && !strcmp(r->stage, "recycle_slot"));
    r->pool[0].slot = head;
    r->pool[0].gen = 0;
    assert(!rrc_frame(r, p.map, 1) && !strcmp(r->stage, "recycle_twice"));
    assert(*(uint32_t *)(p.map + RID_F_HEAD) == head && *(uint32_t *)(p.map + RID_F_FREE) == listed &&
           !r->waves);
    r->pool[0].slot = (uint32_t)ids[1] & RID_SLOT_MASK;
    r->pool[0].gen = 1;
    assert(rrc_frame(r, p.map, 1) && r->waves == 1u && !r->pool_n &&
           *(uint32_t *)(p.map + RID_F_HEAD) == ((uint32_t)ids[1] & RID_SLOT_MASK) && r->generation == 2u);
    assert(test_rid_insert(&p) == (((uint64_t)2u << 25) | (ids[1] & RID_SLOT_MASK)));
    /* the test games' switch: the first wave's IDs have more than 32 bits, and the map takes them back */
    r->generation = 0;
    r->run = 0;
    assert(SetEnvironmentVariableA("X4MP_RID_WAVE_GEN", "200") && rrc_frame(r, p.map, 1) &&
           r->generation == 200u);
    const uint64_t large = test_rid_insert(&p);
    assert(large >> 32 && large >> 25 == 200u && rid_remove(p.map, large) & 1u && r->pool_n == 1u &&
           r->pool[0].gen == 201u && SetEnvironmentVariableA("X4MP_RID_WAVE_GEN", NULL));
    /* no generation left: no wave, the list goes on */
    r->generation = RRC_GENERATIONS;
    r->run = 0;
    assert(rrc_frame(r, p.map, 2) && r->waves == 2u && r->waves_missed == 1u);
    rrc_reset(r);
    free(r);
    test_rid_free_process(&p);
}
