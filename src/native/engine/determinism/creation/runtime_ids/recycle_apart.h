/* Players apart (sector loading): each client takes its own freed slots back, alone.
 * The clients hold different objects then: hardly a slot is free on all of them, and the rounds release nothing.
 * One thing must stay alike all the same, the order: X4 walks agents, contacts and other tables in ascending ID, and two
 * objects that two clients both make must stand in the same order on both. So no slot goes back by itself. They go
 * back in waves: all ripe pending slots and the front of the shared list, in slot order, under one generation above
 * every earlier one. Each ID handed out is larger than all before it then, on every client, as if every slot were
 * fresh. The next wave comes while the last one still has slots left.
 * A client's waves are its own and nobody compares them. The round counter alone goes on alike on every client. */
#define RRC_RUN 262144u    /* a wave's slots at least: what the pending ones lack comes off the list's front */
#define RRC_RUN_LOW 32768u /* slots left of the last wave when the next one is made: more than a step hands out */
#define RRC_GENERATIONS ((uint32_t)UINT16_MAX)

/* The highest generation of any shared slot, used or not. */
static uint32_t rrc_top_generation(unsigned char *map) {
    uint32_t top = 0;
    for (uint32_t b = 0; b < RID_BLOCK_LIMIT; b++) {
        const unsigned char *base = *(unsigned char *volatile *)(map + RID_F_BLOCKS + b * 8u);
        for (uint32_t i = 0; base && i <= (RID_BLOCK_LAST - 1u) / 3u; i++) {
            const volatile uint32_t *w = (const volatile uint32_t *)(base + i * 0x20u + 0x18u);
            const uint32_t two = w[0], third = w[1] & RRC_GENERATIONS;
            const uint32_t low = two & RRC_GENERATIONS, high = two >> 16;
            top = low > top ? low : top;
            top = high > top ? high : top;
            top = third > top ? third : top;
        }
    }
    return top;
}
/* The slots of the last wave not handed out yet: every allocation takes one off the list's front, and only a
 * new block (at the tail) adds to the list between two waves. */
static uint32_t rrc_run_left(const rrc_t *r, unsigned char *map) {
    const uint64_t added = (uint64_t)(rrc_blocks(map) - r->run_blocks) * RID_BLOCK_LAST,
                   before = r->run_free + added, now = *(volatile uint32_t *)(map + RID_F_FREE);
    const uint64_t taken = before > now ? before - now : 0u;
    return taken < r->run ? (uint32_t)(r->run - taken) : 0u;
}
/* n slots ascending; spare holds as many. Two passes over the slot's 25 bits. */
static void rrc_slots_sort(uint32_t *slots, uint32_t *spare, uint32_t n) {
    static uint32_t at[1u << 13];
    for (unsigned pass = 0; pass < 2u; pass++) {
        const uint32_t *from = pass ? spare : slots;
        uint32_t *to = pass ? slots : spare, sum = 0;
        memset(at, 0, sizeof(at));
        for (uint32_t i = 0; i < n; i++) {
            ++at[from[i] >> (13u * pass) & 0x1fffu];
        }
        for (uint32_t i = 0; i < 1u << 13; i++) {
            const uint32_t count = at[i];
            at[i] = sum;
            sum += count;
        }
        for (uint32_t i = 0; i < n; i++) {
            to[at[from[i] >> (13u * pass) & 0x1fffu]++] = from[i];
        }
    }
}
/* The front slots of the shared list and the ripe pending ones into slots, ascending; *after: the list's rest.
 * 0 with the stage: a slot that is used, of another generation or there twice. Nothing is changed. */
static int rrc_wave_slots(rrc_t *r, unsigned char *map, uint32_t *slots, uint32_t front, uint32_t total,
                          uint32_t *after) {
    uint32_t at = *(volatile uint32_t *)(map + RID_F_HEAD), n = 0;
    while (n < front) {
        const volatile uint64_t *p = rid_slot(map, at);
        if (!p || rid_slot_used(map, at)) {
            r->stage = "recycle_run";
            return 0;
        }
        slots[n++] = at;
        at = (uint32_t)(*p >> 32);
    }
    *after = at;
    for (uint32_t i = 0; i < r->pool_n; i++) {
        const rrc_item it = r->pool[i];
        if (!rrc_mature(it.round, r->wait, r->round)) {
            continue;
        }
        if (n >= total || !rid_slot(map, it.slot) || rid_slot_used(map, it.slot) ||
            rid_slot_generation(map, it.slot) != it.gen) {
            r->stage = "recycle_slot";
            return 0;
        }
        slots[n++] = it.slot;
    }
    rrc_slots_sort(slots, slots + total, total);
    for (uint32_t i = 1; i < total; i++) {
        if (slots[i] <= slots[i - 1u]) {
            r->stage = "recycle_twice";
            return 0;
        }
    }
    return 1;
}
/* The slots in front of `after`, linked in their order, all of generation gen. */
static void rrc_wave_link(unsigned char *map, const uint32_t *slots, uint32_t total, uint32_t after,
                          uint32_t gen) {
    for (uint32_t i = 0; i < total; i++) {
        const uint32_t prev = i ? slots[i - 1u] : 0u, next = i + 1u < total ? slots[i + 1u] : after;
        *rid_slot(map, slots[i]) = (uint64_t)prev | ((uint64_t)next << 32);
        rid_slot_set_generation(map, slots[i], gen);
    }
    *(volatile uint32_t *)(map + RID_F_HEAD) = slots[0];
    if (after) {
        volatile uint64_t *p = rid_slot(map, after);
        *p = (*p & ((uint64_t)UINT32_MAX << 32)) | slots[total - 1u];
    } else {
        *(volatile uint32_t *)(map + RID_F_TAIL) = slots[total - 1u];
    }
}
/* For test games: X4MP_RID_WAVE_GEN=N, the first wave's generation at least. From 128 on an ID has more than 32 bits,
 * which an ordinary session reaches after hours only. This client's own business, like the waves. */
static uint32_t rrc_first_generation(void) {
    char value[16] = {0};
    const DWORD got = GetEnvironmentVariableA("X4MP_RID_WAVE_GEN", value, sizeof(value));
    const unsigned long wanted = got && got < sizeof(value) ? strtoul(value, NULL, 10) : 0u;
    return wanted && wanted < RRC_GENERATIONS ? (uint32_t)wanted - 1u : 0u;
}
/* The next wave, `left` slots of the last one still in front. No memory or no generation left: none, and the
 * list goes on with its fresh slots as before. 0: a broken list, the gate stops. */
static int rrc_wave(rrc_t *r, unsigned char *map, uint32_t left) {
    LARGE_INTEGER from, to;
    QueryPerformanceCounter(&from);
    if (!r->generation) {
        const uint32_t top = rrc_top_generation(map), wanted = rrc_first_generation();
        r->generation = top > wanted ? top : wanted;
    }
    uint32_t ripe = 0;
    for (uint32_t i = 0; i < r->pool_n; i++) {
        ripe += rrc_mature(r->pool[i].round, r->wait, r->round) != 0;
    }
    const uint32_t listed = *(volatile uint32_t *)(map + RID_F_FREE);
    uint32_t front = ripe + left < RRC_RUN ? RRC_RUN - ripe : left, after = 0;
    if (front > listed) {
        front = listed;
    }
    const uint32_t total = front + ripe;
    uint32_t *slots = total && r->generation < RRC_GENERATIONS ? malloc((size_t)total * 2u * sizeof(*slots))
                                                               : NULL;
    if (!slots) {
        ++r->waves_missed;
        return 1;
    }
    if (!rrc_wave_slots(r, map, slots, front, total, &after)) {
        free(slots);
        return 0;
    }
    rrc_wave_link(map, slots, total, after, ++r->generation);
    free(slots);
    uint32_t keep = 0;
    for (uint32_t i = 0; i < r->pool_n; i++) {
        if (!rrc_mature(r->pool[i].round, r->wait, r->round)) {
            r->pool[keep++] = r->pool[i];
        }
    }
    r->pool_n = keep;
    r->released += ripe;
    r->fresh += front - (left < front ? left : front);
    *(volatile uint32_t *)(map + RID_F_FREE) = listed + ripe;
    r->run = total;
    r->run_free = listed + ripe;
    r->run_blocks = rrc_blocks(map);
    ++r->waves;
    QueryPerformanceCounter(&to);
    if (to.QuadPart - from.QuadPart > r->wave_count) {
        r->wave_count = to.QuadPart - from.QuadPart;
    }
    return 1;
}
/* The gate boundary of tick with the players apart and no round open: no hold for a hot join either, a joiner
 * comes with the saver's list and makes its own waves. No round counts in the first step after a join's save,
 * for anybody: when the players part in the save's very step, the joiner learns of it one step after the others. */
static int rrc_apart_frame(rrc_t *r, unsigned char *map, uint64_t tick) {
    if (rrc_due(tick, 0, tick == r->join_t + 1u)) {
        ++r->round;
        ++r->rounds;
    }
    const uint32_t left = rrc_run_left(r, map);
    if (left >= RRC_RUN_LOW) {
        return 1;
    }
    r->run_out += r->run && !left; /* the list went on with older generations for a while: must stay 0 */
    return rrc_wave(r, map, left);
}
/* The first split of the session, at the same step on every client; for the rest of the session. A round still
 * open is finished by all first. */
__attribute__((unused)) static void rrc_part(rrc_t *r, unsigned char *map) {
    if (r->on && !r->apart && map) {
        CRITICAL_SECTION *lock = rid_map_lock(map);
        EnterCriticalSection(lock);
        r->apart = 1;
        LeaveCriticalSection(lock);
    }
}
