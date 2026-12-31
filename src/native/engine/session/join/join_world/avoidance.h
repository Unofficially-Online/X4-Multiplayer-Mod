/* AVDC. Each contact's geometry is relative to the ship at the last radar publication. The joiner's
 * load discards that history. Invalidate the times after T so all clients rebuild from the same poses
 * in T+1. The session learns T from SAVE_AT, the joiner from the admitted package. */
#define JOIN_AVDC_STEER_TIME X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLES_TIME
#define JOIN_AVDC_STEER_CONTACTS X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLES
#define JOIN_AVDC_SPLINE_TIME X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_OBSTACLES_TIME
#define JOIN_AVDC_SPLINE_CONTACTS X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_OBSTACLES_VECTOR
#define JOIN_AVDC_CONTACT X4_AVOIDANCE_CONTACT_SIZE
#define JOIN_AVDC_CONTACTS_MAX 4096u
#define JOIN_AVDC_ITEMS 512u

typedef struct {
    uint64_t key, time, hash;
    uint32_t contacts, kind;
} join_avdc_item;
static int join_avdc_on = 1;
static uint64_t join_avdc_at; /* A session client's T, zero when idle. */
static uint64_t join_avdc_t2; /* A session client's T+2 for the last rows, zero when idle. */
/* A joiner's save is taken at the end of this step (every session client answers alike): the next step's pathing pass
 * may not run before it (X4MP_PATH_EARLY), the joiner makes that pass itself. */
static int join_saves_after(uint64_t step) {
    return join_avdc_at && step == join_avdc_at;
}
static uint64_t join_avdc_forgot, join_avdc_models_seen, join_avdc_rows;
static join_avdc_item join_avdc_items[JOIN_AVDC_ITEMS];
/* Diagnostic beside the rows: every sampled steering model whose active behaviour is a DockPathBehaviour, raw:
 * the behaviour +0x10..+0xcf, the model's target +0x20..+0x5f and its wanted velocities +0x1d0..+0x1ef
 * (JOIN_AVDC_DOCK rows), and its first contacts' portable keys and hashes (JOIN_AVDC_CONT rows); phases as the
 * rows. The walk fills them (join_avdc_contact_note, join_avdc_dock_sample), the report prints them. */
#define JOIN_AVDC_DOCKS 64u
#define JOIN_AVDC_DOCK_CONTACTS 64u
typedef struct {
    uint64_t key;
    unsigned char beh[0xc0], tgt[0x40], want[0x20];
    uint32_t n;
    uint64_t ckey[JOIN_AVDC_DOCK_CONTACTS];
    uint32_t chash[JOIN_AVDC_DOCK_CONTACTS];
    unsigned char *model;
} join_avdc_dock_row;
static join_avdc_dock_row join_avdc_docks[JOIN_AVDC_DOCKS];
static unsigned join_avdc_ndocks;
/* the model being sampled: its first contacts' keys and hashes */
static uint64_t join_avdc_ckey[JOIN_AVDC_DOCK_CONTACTS];
static uint32_t join_avdc_chash[JOIN_AVDC_DOCK_CONTACTS];

/* SJOB (native_gate_join_sjob). A steering model's async path job (+0x388) that step T made is computed in
 * the frame's drain and published (+0x58 = 1); the step of T+1 copies its points into the path +0x360 and
 * hands the job to the release list (the step at +0x8ef..+0x921: under its lock, release(&list, list head,
 * &model+0x388), then +0x388 = 0). The package carries no job: the joiner's model has none, so at T+1 the
 * session took the job's path and the joiner started a new job, and the ship's steering parted (the one
 * docking ship with a job, its wanted velocities apart after T+1). join_sjob_on: 0 off; 1 busy, a save at a T
 * with a pending steering job is declined (steer_jobs:N, every client alike) and the relay asks again; 2
 * release (the default: busy declined six saves in a row and never joined; release joined at the first save),
 * every session client hands every published job to the release list at the boundary after T, as the step
 * would, without its points: at T+1 the session and the joiner both have no job and the same path, and both
 * start the same new job. A job still unpublished there is left and counted (running). The lock, the list and
 * the release function are read from the pinned step's own instructions. Status sjob=on:dropped:running:
 * refused:busy. */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: c_api.rs constants */
#define JOIN_SJOB_AT 0x388u
#define JOIN_SJOB_DONE 0x58u
#define JOIN_SJOB_STEP 0xec7200u
#endif /* X4MP_RUST_JOIN_WORLD */
static int join_sjob_on = 2;
static uint64_t join_sjob_dropped, join_sjob_running, join_sjob_refused, join_sjob_busy;
static unsigned join_sjob_pending;
typedef void *(*join_sjob_release_fn)(void *list, uintptr_t head, uintptr_t *slot);
/* tests: a stand-in lock, list head word and release (all three or none) */
static CRITICAL_SECTION *join_sjob_lock_test;
static unsigned char *join_sjob_list_test;
static join_sjob_release_fn join_sjob_release_test;

/* Both builds share the row buffer and formatter. Hash fixed-width fields, never pointers or padding. */
static void join_avdc_store(unsigned i, uint64_t key, uint64_t time, uint64_t hash, uint32_t contacts,
                            uint32_t kind) {
    join_avdc_items[i] = (join_avdc_item){key, time, hash, contacts, kind};
}
static uint64_t join_avdc_fnv(uint64_t h, const void *p, size_t n) {
    const unsigned char *bytes = p;
    for (size_t i = 0; i < n; ++i) {
        h ^= bytes[i];
        h *= 0x100000001b3ULL;
    }
    return h;
}
static int join_avdc_item_cmp(const void *a, const void *b) {
    const join_avdc_item *x = a, *y = b;
    return x->key < y->key ? -1 : x->key > y->key;
}
/* Contact c of the model being sampled, its portable key and raw entry: kept for its dock row. */
static void join_avdc_contact_note(uint32_t c, uint64_t named, const unsigned char *entry) {
    if (c < JOIN_AVDC_DOCK_CONTACTS) {
        uint64_t one = join_avdc_fnv(0xcbf29ce484222325ULL, entry + 8, 2);
        one = join_avdc_fnv(one, entry + 0x10, 0x64);
        join_avdc_ckey[c] = named;
        join_avdc_chash[c] = (uint32_t)(one ^ (one >> 32));
    }
}
/* A sampled steering model: one dock row when its active behaviour is a DockPathBehaviour. */
static void join_avdc_dock_sample(unsigned char *model, uint64_t key, uint32_t contacts) {
    unsigned char *beh = NULL;
    uintptr_t bvt = 0;
    if (join_avdc_ndocks >= JOIN_AVDC_DOCKS || !join_read(model + JOIN_STEER_BEHAVIOURS, &beh, 8) || !beh ||
        !join_read(beh, &bvt, 8) || bvt != (uintptr_t)X4P(JOIN_DOCKP_VTABLE)) {
        return;
    }
    join_avdc_dock_row *d = &join_avdc_docks[join_avdc_ndocks];
    memset(d, 0, sizeof(*d));
    d->key = key;
    if (join_read(beh + 0x10, d->beh, sizeof(d->beh)) && join_read(model + 0x20, d->tgt, sizeof(d->tgt)) &&
        join_read(model + 0x1d0, d->want, sizeof(d->want))) {
        d->n = contacts < JOIN_AVDC_DOCK_CONTACTS ? contacts : JOIN_AVDC_DOCK_CONTACTS;
        memcpy(d->ckey, join_avdc_ckey, sizeof(d->ckey));
        memcpy(d->chash, join_avdc_chash, sizeof(d->chash));
        d->model = model;
        ++join_avdc_ndocks;
    }
}
#include "session/join/join_world/approach.h" /* both builds: the frame's approach= (release b77be793d) */
/* native_gate_join_probe_roles trace (JOIN_AVDC_FRAME rows, release 7c62b241c), diagnostic only. Record references
 * in read/write order. Each bank shows both path references, the pending transition and its count. A set bit in
 * unknown means an ID was present but had no portable key, in field order, excluding the counts. The Agent's
 * ROUTE IDs at x4_agent_route_id_words (C's join_route_ids_at), its forced reference at JOIN_AGENT_FORCED_REF.
 * Then the approach (approach.h join_dock_approach), approach_missing=1 without one. */
static int join_dock_frame(const unsigned char *agent, unsigned read, char *out, size_t cap) {
    if (!agent || read > 1) {
        return 0;
    }
    uint64_t ids[11], counts[2];
    unsigned unknown = 0;
    for (unsigned i = 0; i < 4; i++) {
        if (!join_read(agent + x4_agent_route_id_words[i], &ids[i], 8)) {
            return 0;
        }
    }
    if (!join_read(agent + JOIN_AGENT_FORCED_REF, &ids[4], 8)) {
        return 0;
    }
    for (unsigned role = 0; role < 2; role++) {
        const unsigned p = read ^ role;
        if (!join_read(agent + 0xad0 + p * WORLD_NAV_BANK_BYTES + 0xb0, &ids[5 + 3 * role], 16) ||
            !join_read(agent + 0xed0 + p * 16, &ids[7 + 3 * role], 8) ||
            !join_read(agent + 0xed8 + p * 16, &counts[role], 8)) {
            return 0;
        }
    }
    unsigned long long key[11];
    for (unsigned i = 0; i < 11; i++) {
        key[i] = join_nav_key(ids[i]);
        if (ids[i] && !key[i]) {
            unknown |= 1u << i;
        }
    }
    char approach[256];
    const int have = join_dock_approach(agent, approach, sizeof(approach));
    const int n = snprintf(out, cap,
                           "area=%llx dest=%llx active=%llx fallback=%llx forced=%llx "
                           "rd=%llx/%llx/%llx/%llx wr=%llx/%llx/%llx/%llx unknown=%x %s",
                           key[0], key[1], key[2], key[3], key[4], key[5], key[6], key[7],
                           (unsigned long long)counts[0], key[8], key[9], key[10],
                           (unsigned long long)counts[1], unknown, have ? approach : "approach_missing=1");
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* native_gate_join_probe_roles trace (JOIN_AVDC_PROBE rows), diagnostic only. The cache has one target per
 * bank, not an object for each ray. A hit vector is the contact normal scaled by the unused range. Estimate
 * distance from that length, and hash the exact bank as well so rounding never hides which one was copied. */
static void join_probe_report(const join_avdc_dock_row *r, uint64_t tick, const char *phase) {
    unsigned read, write;
    unsigned char *agent = NULL, block[JOIN_PROBE_BYTES];
    if (!join_param_selectors(&read, &write) || !join_read(r->model + JOIN_FLIGHT_OWNER, &agent, 8) ||
        !agent || !join_read(agent + JOIN_AGCB_AT, block, sizeof(block))) {
        return;
    }
    char frame[640];
    if (join_dock_frame(agent, read, frame, sizeof(frame))) {
        char row[800];
        const int n = snprintf(row, sizeof(row),
                               "[X4LAN] NATIVE_GATE JOIN_AVDC_FRAME tick=%llu phase=%s id=%llx %s\r\n",
                               (unsigned long long)tick, phase, (unsigned long long)r->key, frame);
        if (n > 0 && n < (int)sizeof(row)) {
            crash_note_write(row, n);
        }
    }
    for (unsigned bank = 0; bank < 2; bank++) {
        const unsigned char *vectors = block + JOIN_PROBE_VECTORS + bank * JOIN_PROBE_BANK;
        const uint64_t hash = join_avdc_fnv(0xcbf29ce484222325ULL, vectors, JOIN_PROBE_BANK);
        uint64_t target;
        memcpy(&target, block + JOIN_PROBE_TARGET + 8 * bank, 8);
        char row[768];
        int n = snprintf(row, sizeof(row),
                         "[X4LAN] NATIVE_GATE JOIN_AVDC_PROBE tick=%llu phase=%s "
                         "id=%llx read=%u bank=%u target=%llx hash=%016llx distance_est=",
                         (unsigned long long)tick, phase, (unsigned long long)r->key, read, bank,
                         (unsigned long long)join_nav_key(target), (unsigned long long)hash);
        for (unsigned i = 0; i < JOIN_PROBE_COUNT && n > 0 && n < (int)sizeof(row) - 40; i++) {
            float v[3], range;
            memcpy(v, vectors + i * 16, 12);
            memcpy(&range, block + i * 4, 4);
            const float length = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            if (length > 0) {
                n += snprintf(row + n, sizeof(row) - (size_t)n, "%u:%.7g,", i, (double)(range - length));
            }
        }
        if (n > 0 && n < (int)sizeof(row) - 2) {
            row[n++] = '\r';
            row[n++] = '\n';
            crash_note_write(row, n);
        }
    }
}
static void join_avdc_report(uint64_t tick, const char *phase, unsigned nitems, unsigned models) {
    qsort(join_avdc_items, nitems, sizeof(*join_avdc_items), join_avdc_item_cmp);
    uint64_t all = 0xcbf29ce484222325ULL;
    for (unsigned i = 0; i < nitems; ++i) {
        all = join_avdc_fnv(all, &join_avdc_items[i], sizeof(join_avdc_items[i]));
    }
    char row[2400];
    int n = snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_AVDC tick=%llu phase=%s on=%d models=%u items=%u "
                     "forgot=%llu sjob=%d:%llu:%llu:%llu digest=%016llx\r\n",
                     (unsigned long long)tick, phase, join_avdc_on, models, nitems,
                     (unsigned long long)join_avdc_forgot, join_sjob_on,
                     (unsigned long long)join_sjob_dropped, (unsigned long long)join_sjob_running,
                     (unsigned long long)join_sjob_refused, (unsigned long long)all);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
    for (unsigned i = 0; i < nitems; i += 24u) {
        n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_AVDC_ROW tick=%llu phase=%s",
                     (unsigned long long)tick, phase);
        for (unsigned k = i; k < nitems && k < i + 24u && n > 0 && n < (int)sizeof(row) - 80; ++k) {
            const join_avdc_item *it = &join_avdc_items[k];
            n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%s%016llx:%u:%016llx",
                          (unsigned long long)it->key, it->kind == JOIN_SPLINE_VTABLE ? "s" : "",
                          (unsigned long long)it->time, it->contacts, (unsigned long long)it->hash);
        }
        if (n > 0 && n < (int)sizeof(row) - 2) {
            row[n++] = '\r';
            row[n++] = '\n';
            crash_note_write(row, n);
        }
    }
    for (unsigned i = 0; i < join_avdc_ndocks; i++) {
        const join_avdc_dock_row *r = &join_avdc_docks[i];
        if (join_probe_trace) {
            join_probe_report(r, tick, phase);
        }
        n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_AVDC_DOCK tick=%llu phase=%s id=%llx beh=",
                     (unsigned long long)tick, phase, (unsigned long long)r->key);
        for (unsigned b = 0; b < sizeof(r->beh) && n > 0; b++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%02x", r->beh[b]);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " tgt=");
        for (unsigned b = 0; b < sizeof(r->tgt) && n > 0; b++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%02x", r->tgt[b]);
        }
        n += snprintf(row + n, sizeof(row) - (size_t)n, " want=");
        for (unsigned b = 0; b < sizeof(r->want) && n > 0; b++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%02x", r->want[b]);
        }
        if (n > 0 && n < (int)sizeof(row) - 2) {
            row[n++] = '\r';
            row[n++] = '\n';
            crash_note_write(row, n);
        }
        n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_AVDC_CONT tick=%llu phase=%s id=%llx c=",
                     (unsigned long long)tick, phase, (unsigned long long)r->key);
        for (uint32_t c = 0; c < r->n && n > 0 && n < (int)sizeof(row) - 40; c++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%s%llx:%08x", c ? "," : "",
                          (unsigned long long)r->ckey[c], r->chash[c]);
        }
        if (n > 0 && n < (int)sizeof(row) - 2) {
            row[n++] = '\r';
            row[n++] = '\n';
            crash_note_write(row, n);
        }
    }
    ++join_avdc_rows;
}

#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/avoidance_refresh.rs */
static uint64_t join_avdc_key(uint64_t runtime) {
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = runtime ? join_key(runtime, &klass) : 0;
    return klass == WORLD_KEY_NONE ? runtime | (1ULL << 62) : key;
}
static uint64_t join_avdc_owner_key(const unsigned char *agent) {
    uintptr_t owner = 0;
    uint64_t runtime = 0;
    if (!join_read(agent + PATH_DET_AGENT_OWNER, &owner, 8) || !owner ||
        !join_read((void *)(owner + 8), &runtime, 8) || !runtime) {
        return 0;
    }
    return join_avdc_key(runtime);
}
static void join_avdc_sample(unsigned i, unsigned char *agent, unsigned char *model, uint32_t kind,
                             unsigned at_time) {
    const uint64_t key = join_avdc_owner_key(agent);
    uint64_t time = 0, h = 0xcbf29ce484222325ULL;
    uintptr_t v[3] = {0};
    uint32_t contacts = ~0u;
    const unsigned at = kind == JOIN_STEER_VTABLE ? JOIN_AVDC_STEER_CONTACTS : JOIN_AVDC_SPLINE_CONTACTS;
    if (!join_read(model + at_time, &time, 8)) {
        time = ~0ULL;
    }
    if (join_read(model + at, v, sizeof(v)) && v[1] >= v[0] && (v[1] - v[0]) % JOIN_AVDC_CONTACT == 0 &&
        (v[1] - v[0]) / JOIN_AVDC_CONTACT <= JOIN_AVDC_CONTACTS_MAX) {
        contacts = (uint32_t)((v[1] - v[0]) / JOIN_AVDC_CONTACT);
        for (uint32_t c = 0; c < contacts; ++c) {
            unsigned char entry[JOIN_AVDC_CONTACT];
            uint64_t id;
            if (!join_read((void *)(v[0] + (uintptr_t)c * JOIN_AVDC_CONTACT), entry, sizeof(entry))) {
                h = join_avdc_fnv(h, "?", 1);
                continue;
            }
            memcpy(&id, entry, 8);
            const uint64_t named = join_avdc_key(id);
            h = join_avdc_fnv(h, &named, 8);
            h = join_avdc_fnv(h, entry + 8, 2);
            h = join_avdc_fnv(h, entry + 0x10, 0x64);
            join_avdc_contact_note(c, named, entry);
        }
    }
    join_avdc_store(i, key, time, h, contacts, kind);
    if (kind == JOIN_STEER_VTABLE) {
        join_avdc_dock_sample(model, key, contacts);
    }
}
/* SJOB: the step's lea of the lock (+0x8ef), lea of the list (+0x915) and call of the release (+0x91c); 0
 * when the bytes are not those. */
static int join_sjob_sites(void **lock, unsigned char **list, void **release) {
    if (join_sjob_release_test) {
        *lock = join_sjob_lock_test;
        *list = join_sjob_list_test;
        *release = (void *)join_sjob_release_test;
        return 1;
    }
    unsigned char *step = X4P(JOIN_SJOB_STEP), a[7], b[7], c[5];
    int32_t d;
    if (!join_read(step + 0x8ef, a, 7) || !join_read(step + 0x915, b, 7) || !join_read(step + 0x91c, c, 5) ||
        a[0] != 0x48 || a[1] != 0x8d || (a[2] & 0xc7) != 0x05 || b[0] != 0x48 || b[1] != 0x8d ||
        b[2] != 0x0d || c[0] != 0xe8) {
        return 0;
    }
    memcpy(&d, a + 3, 4);
    *lock = step + 0x8ef + 7 + d;
    memcpy(&d, b + 3, 4);
    *list = step + 0x915 + 7 + d;
    memcpy(&d, c + 1, 4);
    *release = step + 0x91c + 5 + d;
    return 1;
}
/* SJOB release: a steering model's published job handed to the step's release list, +0x388 cleared. */
static void join_sjob_drop(unsigned char *model) {
    uintptr_t job = 0, head = 0;
    uint32_t done = 0;
    void *lock, *release;
    unsigned char *list;
    if (!join_read(model + JOIN_SJOB_AT, &job, 8) || !job) {
        return;
    }
    if (!join_read((void *)(job + JOIN_SJOB_DONE), &done, 4) || !done) {
        ++join_sjob_running;
        return;
    }
    if (!join_sjob_sites(&lock, &list, &release)) {
        ++join_sjob_refused;
        return;
    }
    EnterCriticalSection((CRITICAL_SECTION *)lock);
    if (join_read(list, &head, 8) && head) {
        ((join_sjob_release_fn)release)(list, head, (uintptr_t *)(model + JOIN_SJOB_AT));
        *(uintptr_t *)(model + JOIN_SJOB_AT) = 0;
        ++join_sjob_dropped;
    } else {
        ++join_sjob_refused;
    }
    LeaveCriticalSection((CRITICAL_SECTION *)lock);
}
/* The sample limit only bounds the report. All qualifying models must be refreshed. forget: bit 1 the cache
 * times to -1 (AVDC), bit 2 the published steering job released (SJOB release), bit 4 a pending steering job
 * counted (SJOB busy). */
static unsigned join_avdc_model(unsigned char *agent, int forget, unsigned *nitems) {
    unsigned char *model = NULL;
    uintptr_t vt = 0, owner = 0;
    if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model || !join_read(model, &vt, 8) ||
        vt < (uintptr_t)image || !join_read(model + JOIN_FLIGHT_OWNER, &owner, 8) ||
        owner != (uintptr_t)agent) {
        return 0;
    }
    const uint32_t kind = (uint32_t)X4R(vt);
    if (kind != JOIN_STEER_VTABLE && kind != JOIN_SPLINE_VTABLE) {
        return 0;
    }
    const int steer = kind == JOIN_STEER_VTABLE;
    const unsigned at_time = steer ? JOIN_AVDC_STEER_TIME : JOIN_AVDC_SPLINE_TIME;
    if (nitems && *nitems < JOIN_AVDC_ITEMS) {
        join_avdc_sample((*nitems)++, agent, model, kind, at_time);
    }
    if (forget & 1) {
        const double none = -1.0;
        if (join_poke((uintptr_t)(model + at_time), &none, 8)) {
            ++join_avdc_forgot;
        }
    }
    if ((forget & 2) && steer && join_sjob_on == 2) {
        join_sjob_drop(model);
    }
    if ((forget & 4) && steer) {
        uintptr_t job = 0;
        if (join_read(model + JOIN_SJOB_AT, &job, 8) && job) {
            ++join_sjob_pending;
        }
    }
    return 1;
}
static unsigned join_avdc_list(uintptr_t sentinel, uint64_t count, int forget, unsigned *nitems) {
    uintptr_t node = 0;
    unsigned models = 0;
    if (!sentinel || count > JOIN_PATH_LIST_MAX || !join_read((void *)(sentinel + 8), &node, 8)) {
        return 0;
    }
    for (uint64_t i = 0; i < count && node && node != sentinel; ++i) {
        uintptr_t agent = 0, next = 0;
        if (!join_read((void *)(node + 0x10), &agent, 8) || !join_read((void *)(node + 8), &next, 8)) {
            break;
        }
        models += join_avdc_model((unsigned char *)agent, forget, nitems);
        node = next;
    }
    return models;
}
/* Both batch vectors, then the pathing manager's pending agents. Skip unreadable lists independently. */
static unsigned join_avdc_walk(int forget, unsigned *nitems) {
    unsigned char *manager = join_path_manager();
    unsigned models = 0;
    if (nitems) {
        *nitems = 0;
        join_avdc_ndocks = 0;
    }
    if (!manager) {
        return 0;
    }
    for (unsigned v = 0; v < 2; ++v) {
        uintptr_t begin;
        uint32_t nb;
        if (!join_path_vector(manager, v, &begin, &nb)) {
            continue;
        }
        for (uint32_t b = 0; b < nb; ++b) {
            join_path_batch batch;
            if (join_path_batch_read(begin + (uintptr_t)b * JOIN_PATH_BATCH, &batch)) {
                models += join_avdc_list(batch.sentinel, batch.count, forget, nitems);
            }
        }
    }
    uintptr_t sentinel = 0;
    uint64_t count = 0;
    if (join_read(manager + JOIN_PATH_PENDING, &count, 8) &&
        join_read(manager + JOIN_PATH_PENDING + 8, &sentinel, 8)) {
        models += join_avdc_list(sentinel, count, forget, nitems);
    }
    return models;
}
static void join_avdc_snapshot(uint64_t tick, const char *phase) {
    unsigned nitems = 0;
    const unsigned models = join_avdc_walk(0, &nitems);
    join_avdc_report(tick, phase, nitems, models);
}
static void join_avdc_boundary(uint64_t completed) {
    if (!join_avdc_at) {
        return;
    }
    if (completed == join_avdc_at) {
        join_avdc_snapshot(completed, "t");
        const int what = (join_avdc_on ? 1 : 0) | (join_sjob_on == 2 ? 2 : 0);
        if (what) {
            join_avdc_models_seen = join_avdc_walk(what, NULL);
        }
    } else if (completed == join_avdc_at + 1u) {
        join_avdc_snapshot(completed, "t1");
        join_avdc_t2 = join_avdc_at + 2u;
        join_avdc_at = 0;
    } else if (completed > join_avdc_at + 1u) {
        join_avdc_at = 0;
    }
}
/* A session client after T+2: the rows once more. */
static void join_avdc_t2_rows(uint64_t completed) {
    if (!join_avdc_t2 || completed != join_avdc_t2) {
        if (join_avdc_t2 && completed > join_avdc_t2) {
            join_avdc_t2 = 0;
        }
        return;
    }
    join_avdc_snapshot(completed, "t2");
    join_avdc_t2 = 0;
}
static void join_avdc_admit(uint64_t tick) {
    if (join_avdc_on) {
        join_avdc_models_seen = join_avdc_walk(1, NULL);
    }
    join_avdc_snapshot(tick, "a");
}
/* SJOB busy: the steering models with a pending path job now (the capture's test at T). */
static unsigned join_sjob_count(void) {
    join_sjob_pending = 0;
    (void)join_avdc_walk(4, NULL);
    return join_sjob_pending;
}
/* The joiner after its steps T+1 (phase t1) and T+2 (t2). */
static void join_avdc_joiner_t1(uint64_t completed, const char *phase) {
    join_avdc_snapshot(completed, phase);
}
#endif /* X4MP_RUST_JOIN_WORLD */
