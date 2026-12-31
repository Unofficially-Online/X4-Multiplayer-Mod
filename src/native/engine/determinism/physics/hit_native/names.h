/* Hit native, part: a hit is named by its shot's touch (X4MP_HIT_NAMES: 1 on, the default | 0 off).
 * A hit takes 16 bytes of its owner's message, so 10 to 14 of them leave a step; in a heavy burst more come in, and what
 * finds no place in the queue or waits too long does nothing (docs/native/history/hit_native.md, 30 Dec).
 * Every client sees the same shot touch the same player's ship in the same step (kept.h). So each one keeps, for every
 * player's ship, the touches of the last steps: the shots' names in rising order, with the place on the ship. The owner
 * then says "step and place in that list", 2 bytes; the others read the shot, the ship and the point from their own
 * list. A list is named only when its step is over (hitn_names_closed). What is told is the same hit as before: its
 * staging, its checks and its receipt do not change (hit_claims.h).
 * In the old form as before: a hit whose shot did not touch the ship in the simulation, one beyond HITN_NAMES_STEP in a
 * step (the same ones are left out on every client: the names are sorted), and all when kept.h's rule is off.
 * The section: how many (1 to HIT_NAMED_MAX), version 3 and whether a lot of the old form follows, the step the ages
 * count from (2 bytes), then a word for each hit in rising order: its age above bit 7, its place below. */

typedef struct {
    uint64_t key;
    int16_t point[3];
} hitn_touched;
typedef struct {
    uint64_t tick, target; /* 0: empty; the ship as it was then */
    unsigned count;
    hitn_touched at[HITN_NAMES_STEP];
} hitn_touches;
static hitn_touches hitn_touch_lists[HIT_SLOTS][HITN_NAMES_STEPS];
static int hitn_names_on;             /* read when the hits are armed */
static uint64_t hitn_names_closed;    /* the last step whose lists are complete */
static uint64_t hitn_names_kept, hitn_names_full, hitn_names_late, hitn_names_told, hitn_names_read, hitn_names_lost;

/* A round's start or a join (forget.h), too: the steps may count from the beginning again. */
static void hitn_names_clear(void) {
    hitn_names_closed = 0;
    for (unsigned slot = 0; slot < HIT_SLOTS; slot++) {
        for (unsigned i = 0; i < HITN_NAMES_STEPS; i++) {
            hitn_touch_lists[slot][i].tick = hitn_touch_lists[slot][i].target = 0;
            hitn_touch_lists[slot][i].count = 0;
        }
    }
}
static void hitn_names_begin(void) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_HIT_NAMES", value, sizeof(value));
    hitn_names_on = !(got == 1 && value[0] == '0');
    hitn_names_clear();
}
/* Slot 6 of a step: its rays are over. */
static void hitn_names_close(uint64_t tick) {
    if (tick > hitn_names_closed) {
        hitn_names_closed = tick;
    }
}
/* The first name not below key in a list. */
static unsigned hitn_names_place(const hitn_touches *list, uint64_t key) {
    unsigned low = 0, high = list->count;
    while (low < high) {
        const unsigned mid = (low + high) / 2;
        if (list->at[mid].key < key) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    return low;
}
/* A shot touched slot's ship for the first time (kept.h; every client, UI thread). */
static void hitn_names_touch(uint64_t key, unsigned slot, const unsigned char *result, uint64_t tick) {
    float bank[24], local[3];
    int16_t point[3];
    const uint64_t target = hitn_slot_saved(slot);
    if (!target || slot > HIT_SLOTS || !hitn_bank(pilot_slots[slot - 1].object, bank)) {
        return;
    }
    hitn_local(bank, (const float *)result, local);
    if (!hitn_quantize(local, point)) {
        return;
    }
    if (tick <= hitn_names_closed) {
        ++hitn_names_late;
        return;
    }
    hitn_touches *list = &hitn_touch_lists[slot - 1][tick % HITN_NAMES_STEPS];
    if (list->tick != tick || list->target != target) {
        list->tick = tick;
        list->target = target;
        list->count = 0;
    }
    const unsigned place = hitn_names_place(list, key);
    if (place < list->count && list->at[place].key == key) {
        return;
    }
    if (list->count == HITN_NAMES_STEP) {
        ++hitn_names_full;
        if (place == HITN_NAMES_STEP) {
            return;
        }
        --list->count;
    }
    memmove(&list->at[place + 1], &list->at[place], (list->count - place) * sizeof(list->at[0]));
    list->at[place].key = key;
    memcpy(list->at[place].point, point, sizeof(point));
    ++list->count;
    ++hitn_names_kept;
}
/* The word of a waiting hit, its age counted from step `from`; HITN_NAMES_NONE when its shot is in no list. */
static unsigned hitn_names_word(const hit_claim *claim, unsigned slot, uint64_t from, uint64_t tick) {
    for (uint64_t t = from; claim->kind == HIT_INCOMING && t <= tick; t++) {
        const hitn_touches *list = &hitn_touch_lists[slot - 1][t % HITN_NAMES_STEPS];
        if (list->tick != t || list->target != claim->target) {
            continue;
        }
        const unsigned place = hitn_names_place(list, claim->projectile);
        if (place < list->count && list->at[place].key == claim->projectile) {
            return (unsigned)(t - from) << HITN_NAMES_PLACE_BITS | place;
        }
    }
    return HITN_NAMES_NONE;
}
/* This client's waiting hits that have a name, the oldest first, as many as fit: taken out of the queue and written.
 * Returns the bytes. */
static size_t hitn_names_tell(uint64_t tick, unsigned char *out, size_t capacity) {
    const unsigned slot = stats.slot;
    if (!hitn_names_on || slot < 1 || slot > HIT_SLOTS || capacity < HITN_NAMES_HEAD + 2 ||
        hitn_names_closed != tick) {
        return 0;
    }
    const uint64_t from = tick > HIT_WINDOW ? tick - HIT_WINDOW : 1;
    const size_t fit = (capacity - HITN_NAMES_HEAD) / 2;
    const unsigned most = fit < HIT_NAMED_MAX ? (unsigned)fit : HIT_NAMED_MAX;
    unsigned words[HIT_NAMED_MAX], n = 0, kept = 0;
    for (unsigned i = 0; i < hitn_queue_count; i++) {
        const unsigned word = n < most ? hitn_names_word(&hitn_queue[i].claim, slot, from, tick) : HITN_NAMES_NONE;
        if (word == HITN_NAMES_NONE) {
            hitn_queue[kept++] = hitn_queue[i];
            continue;
        }
        unsigned at = n++;
        for (; at && words[at - 1] > word; at--) {
            words[at] = words[at - 1];
        }
        words[at] = word;
    }
    if (!n) {
        return 0;
    }
    hitn_queue_count = kept;
    hitn_names_told += n;
    out[0] = (unsigned char)n;
    out[1] = HITN_NAMES_VERSION << 4;
    out[2] = (unsigned char)from;
    out[3] = (unsigned char)(from >> 8);
    for (unsigned i = 0; i < n; i++) {
        out[HITN_NAMES_HEAD + 2 * i] = (unsigned char)words[i];
        out[HITN_NAMES_HEAD + 2 * i + 1] = (unsigned char)(words[i] >> 8);
    }
    return HITN_NAMES_HEAD + 2 * (size_t)n;
}
/* A section that begins with named hits, at step r: their claims, and how many bytes they took (0: not such a section or
 * not a valid one). A name this client has no touch for still counts as a hit, of a shot nobody has: refused as
 * 'projectile', as the old form's of a shot this client does not know (*lost: how many). */
static unsigned hitn_names_claims(unsigned slot, const unsigned char *p, unsigned length, uint64_t r,
                                  hit_claim *claims, unsigned *count, unsigned *lost) {
    if (length < HITN_NAMES_HEAD + 2 || p[1] >> 4 != HITN_NAMES_VERSION || (p[1] & 15) > 1 || !p[0] ||
        p[0] > HIT_NAMED_MAX) {
        return 0;
    }
    const unsigned n = p[0], used = HITN_NAMES_HEAD + 2 * n;
    const uint16_t from = (uint16_t)(p[2] | p[3] << 8);
    if ((p[1] & 15) ? length <= used : length != used) {
        return 0;
    }
    for (unsigned i = 0, last = 0; i < n; i++) {
        const unsigned word = p[HITN_NAMES_HEAD + 2 * i] | (unsigned)p[HITN_NAMES_HEAD + 2 * i + 1] << 8;
        const unsigned place = word & (HITN_NAMES_STEP - 1);
        if (word >> HITN_NAMES_WORD_BITS || (i && word <= last)) {
            return 0;
        }
        last = word;
        hit_claim *c = &claims[i];
        memset(c, 0, sizeof(*c));
        c->kind = HIT_INCOMING;
        c->observe16 = (uint16_t)(from + (word >> HITN_NAMES_PLACE_BITS));
        const uint64_t back = (uint16_t)((uint16_t)r - c->observe16), t = r - back;
        const hitn_touches *list = &hitn_touch_lists[slot - 1][t % HITN_NAMES_STEPS];
        if (back < r && back < HITN_NAMES_STEPS && list->tick == t && place < list->count) {
            c->projectile = list->at[place].key;
            c->target = list->target;
            memcpy(c->point, list->at[place].point, sizeof(c->point));
        } else {
            c->projectile = c->target = lockstep_seed(HIT_DOMAIN, t, slot, place, 0, HITN_NAMES_DOMAIN) | 1;
            ++*lost;
        }
    }
    *count = n;
    return used;
}
