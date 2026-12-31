/* Record health changes, area inputs and component removals until the first desync.
 * Each circular history has an independent cursor. Emit removals first so that
 * the report size limit cannot displace the most recent removal decisions. */
#include "x4/diagnostics/damage_capture.h"
#include "x4/diagnostics/damage_sites.h"
static int dring_status(char *out, size_t capacity) {
    const LONG64 claimed = InterlockedCompareExchange64(&dring_claimed, 0, 0),
                 areas = InterlockedCompareExchange64(&dring_area_claimed, 0, 0);
    int n = snprintf(out, capacity,
                     "installed=%d intact=%d stage=%s sites=%u calls=%lld kept=%lld areas=%lld kills=%lld "
                     "unread=%lld failures=%llu busy=%u dumps=%llu restored=%d kinds=",
                     dring_installed, dring_intact, dring_stage, DRING_SITES,
                     (long long)InterlockedCompareExchange64(&dring_calls, 0, 0), (long long)claimed,
                     (long long)areas, (long long)InterlockedCompareExchange64(&kring_claimed, 0, 0),
                     (long long)InterlockedCompareExchange64(&dring_unread, 0, 0),
                     (unsigned long long)dring_failures, dring_busy, (unsigned long long)dring_dumps,
                     dring_restored);
    for (unsigned k = 1; k < DRING_KINDS && n > 0 && (size_t)n < capacity; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%s:%lld", k > 1 ? "," : "", dring_kind_names[k],
                      (long long)InterlockedCompareExchange64(&dring_kept_kind[k], 0, 0));
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* ---- The dump ---- */
static char *
dring_key(char *out, uint64_t runtime) { /* the saved key (or created key) of a runtime ID, else r<runtime> */
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t k = runtime && world_identity_installed ? world_identity_key(runtime, &klass) : 0;
    if (k && klass == WORLD_KEY_SAVED) {
        snprintf(out, 24, "%016llx", (unsigned long long)k);
    } else if (k && klass == WORLD_KEY_CREATED) {
        snprintf(out, 24, "c%llx", (unsigned long long)k);
    } else {
        snprintf(out, 24, "r%llx", (unsigned long long)runtime);
    }
    return out;
}
static int dring_entry_text(const dring_entry *e, uint64_t seq, char *out, size_t cap) {
    char key[24];
    return snprintf(out, cap,
                    "D seq=%llu tick=%llu kind=%s site=%x thread=%x victim=%s rt=%llx source=%x arg=%llx "
                    "time=%016llx hull=%016llx>%016llx"
                    " shield=%016llx>%016llx changed=%016llx>%016llx shielded=%u\n",
                    (unsigned long long)seq, (unsigned long long)e->tick,
                    dring_kind_names[e->kind < DRING_KINDS ? e->kind : 0], e->site, e->thread,
                    dring_key(key, e->victim), (unsigned long long)e->victim, e->source_vt,
                    (unsigned long long)e->factor, (unsigned long long)e->time,
                    (unsigned long long)e->hull[0], (unsigned long long)e->hull[1],
                    (unsigned long long)e->shield[0], (unsigned long long)e->shield[1],
                    (unsigned long long)e->changed[0], (unsigned long long)e->changed[1], e->shielded);
}
static int dring_area_text(const dring_area *a, uint64_t seq, char *out, size_t cap) {
    char key[3][24];
    int n = snprintf(out, cap,
                     "A seq=%llu tick=%llu thread=%x victim=%s rt=%llx time=%016llx hull=%016llx>%016llx "
                     "shield=%016llx>%016llx"
                     " xmm6=%016llx xmm7=%016llx now=%016llx prev=%016llx sensor=%x:%s owner=%x:%s fields=",
                     (unsigned long long)seq, (unsigned long long)a->tick, a->thread,
                     dring_key(key[0], a->victim), (unsigned long long)a->victim, (unsigned long long)a->time,
                     (unsigned long long)a->hull[0], (unsigned long long)a->hull[1],
                     (unsigned long long)a->shield[0], (unsigned long long)a->shield[1],
                     (unsigned long long)a->x6, (unsigned long long)a->x7, (unsigned long long)a->now,
                     (unsigned long long)a->prev, a->sensor_vt, dring_key(key[1], a->sensor_id), a->owner_vt,
                     dring_key(key[2], a->owner_id));
    for (unsigned j = 0; j < DRING_FIELDS && n > 0 && (size_t)n < cap; j++) {
        n += snprintf(out + n, cap - (size_t)n, "%s%llx", j ? "," : "", (unsigned long long)a->fields[j]);
    }
    if (n > 0 && (size_t)n + 1 < cap) {
        out[n++] = '\n';
        out[n] = 0;
    }
    return n;
}
static int kring_entry_text(const kring_entry *k, uint64_t seq, char *out, size_t cap) {
    char key[2][24];
    int n = snprintf(out, cap,
                     "K seq=%llu tick=%llu thread=%x victim=%s rt=%llx vt=%x reason=%d killer=%s krt=%llx "
                     "kvt=%x time=%016llx hull=%016llx now=%016llx"
                     " caller=%x frames=",
                     (unsigned long long)seq, (unsigned long long)k->tick, k->thread,
                     dring_key(key[0], k->victim), (unsigned long long)k->victim, k->victim_vt, k->reason,
                     k->killer ? dring_key(key[1], k->killer) : "-", (unsigned long long)k->killer,
                     k->killer_vt, (unsigned long long)k->time, (unsigned long long)k->hull,
                     (unsigned long long)k->now, k->caller);
    for (unsigned j = 0; j < KRING_FRAMES && n > 0 && (size_t)n < cap; j++) {
        n += snprintf(out + n, cap - (size_t)n, "%s%x", j ? "," : "", k->frames[j]);
    }
    if (n > 0 && (size_t)n + 1 < cap) {
        out[n++] = '\n';
        out[n] = 0;
    }
    return n;
}
typedef struct {
    HANDLE file;
    char buffer[65536];
    size_t used, total;
    unsigned cut;
    int ok;
} dring_out;
static void dring_put(dring_out *o, const char *text, int n) {
    if (n <= 0 || !o->ok) {
        return;
    }
    if (o->total + (size_t)n > DRING_FILE_MAX - 256u) {
        ++o->cut;
        return;
    } /* bounded: the END row always fits */
    o->total += (size_t)n;
    if (o->used + (size_t)n > sizeof(o->buffer)) {
        DWORD done = 0;
        if (o->file &&
            (!WriteFile(o->file, o->buffer, (DWORD)o->used, &done, NULL) || done != (DWORD)o->used)) {
            o->ok = 0;
        }
        o->used = 0;
    }
    if ((size_t)n <= sizeof(o->buffer)) {
        memcpy(o->buffer + o->used, text, (size_t)n);
        o->used += (size_t)n;
    }
}
/* A missile's end: the step, which one, why, what it met with its key and its kind, and who ended it. */
static int mring_entry_text(const kring_entry *k, char *out, size_t cap) {
    char key[2][24];
    const int n = snprintf(out, cap, "M %llu %s reason=%d met=%s kvt=%x caller=%x now=%016llx\n",
                           (unsigned long long)k->tick, dring_key(key[0], k->victim), k->reason,
                           k->killer ? dring_key(key[1], k->killer) : "-", k->killer_vt, k->caller,
                           (unsigned long long)k->now);
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* The two rings, oldest first, into `file` (a test passes NULL: only counted); a slot rewritten while
 * copied is skipped (counted torn). rows: the rows written. */

static void dring_write_kills(dring_out *o, LONG64 kills, int missiles, unsigned *rows, unsigned *torn) {
    char line[1024];
    kring_entry *ring = missiles ? mring_ring : kring_ring;
    const LONG64 kept = missiles ? (LONG64)MRING_ENTRIES : (LONG64)KRING_ENTRIES;
    for (LONG64 s = kills > kept ? kills - kept + 1 : 1; s <= kills; s++) { /* first: never cut by the bound */
        kring_entry *slot = &ring[(uint64_t)(s - 1) & (uint64_t)(kept - 1)];
        kring_entry copy;
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        memcpy(&copy, slot, sizeof(copy));
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        const unsigned cut = o->cut;
        dring_put(o, line,
                  missiles ? mring_entry_text(&copy, line, sizeof(line))
                           : kring_entry_text(&copy, (uint64_t)s, line, sizeof(line)));
        *rows += o->cut == cut;
    }
}

#ifndef X4MP_RUST_HIT_NATIVE
/* The last shots (determinism/physics/hit_native/hit_log.h, UI thread as this), oldest first: step, gun, its ship, whom it
 * aims at, the way the shot flies, the target's published speed / the one of its flight state. */
static void dring_write_shots(dring_out *o, unsigned *rows) {
    char line[256], key[3][24];
    const uint64_t seen = hitn_shots_seen;
    for (uint64_t i = seen > HITN_SHOTS_KEPT ? seen - HITN_SHOTS_KEPT : 0; i < seen; i++) {
        const hitn_shot_kept *s = &hitn_shots_kept[i % HITN_SHOTS_KEPT];
        const uint32_t *d = s->direction, *p = s->speed[0], *f = s->speed[1];
        const unsigned cut = o->cut;
        dring_put(o, line,
                  snprintf(line, sizeof(line), "S %llu %s %s %s %08x,%08x,%08x %08x,%08x,%08x/%08x,%08x,%08x\n",
                           (unsigned long long)s->step, dring_key(key[0], s->gun), dring_key(key[1], s->ship),
                           dring_key(key[2], s->target), d[0], d[1], d[2], p[0], p[1], p[2], f[0], f[1], f[2]));
        *rows += o->cut == cut;
    }
}
#endif

#ifndef X4MP_RUST_REGION_CAMERA
/* The last places scripts asked about (determinism/attention/region_camera/traffic_policy.h), the newest first and behind
 * every other row: the file's bound takes the oldest of these alone. Step, which of the 33 calls, whose script and its
 * name, the thing and the space, the place given, our answer, and X4's when it was another one. */
static void dring_write_places(dring_out *o, unsigned *rows) {
    char line[384], key[3][24], other[40];
    const uint64_t seen = (uint64_t)rc_places_seen;
    for (uint64_t i = 0; i < seen && i < RC_PLACES_KEPT; i++) {
        const rc_place_kept *k = &rc_places_kept[(seen - 1 - i) % RC_PLACES_KEPT];
        uint32_t w[9];
        memcpy(w, k->asked, 12);
        memcpy(w + 3, k->ours, 12);
        memcpy(w + 6, k->x4, 12);
        snprintf(other, sizeof(other), "%08x,%08x,%08x", w[6], w[7], w[8]);
        const unsigned cut = o->cut;
        dring_put(o, line,
                  snprintf(line, sizeof(line), "P %llu %u %016llx %s %s %s %08x,%08x,%08x %08x,%08x,%08x %s\n",
                           (unsigned long long)k->step, k->index, (unsigned long long)k->owner, k->script,
                           dring_key(key[0], k->thing), dring_key(key[1], k->space), w[0], w[1], w[2], w[3], w[4],
                           w[5], memcmp(k->x4, k->ours, 12) ? other : "="));
        *rows += o->cut == cut;
    }
}
#endif

static void dring_write_entries(dring_out *o, LONG64 claimed, unsigned *rows, unsigned *torn) {
    char line[1024];
    for (LONG64 s = claimed > (LONG64)DRING_ENTRIES ? claimed - (LONG64)DRING_ENTRIES + 1 : 1; s <= claimed;
         s++) {
        dring_entry *slot = &dring_ring[(uint64_t)(s - 1) & (DRING_ENTRIES - 1u)];
        dring_entry copy;
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        memcpy(&copy, slot, sizeof(copy));
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        const unsigned cut = o->cut;
        dring_put(o, line, dring_entry_text(&copy, (uint64_t)s, line, sizeof(line)));
        *rows += o->cut == cut;
    }
}

static void dring_write_areas(dring_out *o, LONG64 areas, unsigned *rows, unsigned *torn) {
    char line[1024];
    for (LONG64 s = areas > (LONG64)DRING_AREAS ? areas - (LONG64)DRING_AREAS + 1 : 1; s <= areas; s++) {
        dring_area *slot = &dring_areas[(uint64_t)(s - 1) & (DRING_AREAS - 1u)];
        dring_area copy;
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        memcpy(&copy, slot, sizeof(copy));
        if (InterlockedCompareExchange64(&slot->seq, 0, 0) != s) {
            ++*torn;
            continue;
        }
        const unsigned cut = o->cut;
        dring_put(o, line, dring_area_text(&copy, (uint64_t)s, line, sizeof(line)));
        *rows += o->cut == cut;
    }
}

static int dring_write(HANDLE file, uint64_t tick, unsigned *rows, unsigned *torn) {
    static dring_out buffer;
    dring_out *o = &buffer;
    o->file = file;
    o->used = o->total = 0;
    o->cut = 0;
    o->ok = 1;
    *rows = *torn = 0;
    char line[1024];
    const LONG64 claimed = InterlockedCompareExchange64(&dring_claimed, 0, 0),
                 areas = InterlockedCompareExchange64(&dring_area_claimed, 0, 0),
                 kills = InterlockedCompareExchange64(&kring_claimed, 0, 0);
    int n = snprintf(line, sizeof(line),
                     "DAMAGE_RING_1 tick=%llu entries=%lld kept=%u areas=%lld kept_areas=%u kills=%lld "
                     "kept_kills=%u\n",
                     (unsigned long long)tick, (long long)claimed,
                     (unsigned)(claimed < (LONG64)DRING_ENTRIES ? claimed : (LONG64)DRING_ENTRIES),
                     (long long)areas, (unsigned)(areas < (LONG64)DRING_AREAS ? areas : (LONG64)DRING_AREAS),
                     (long long)kills,
                     (unsigned)(kills < (LONG64)KRING_ENTRIES ? kills : (LONG64)KRING_ENTRIES));
    dring_put(o, line, n);
    n = dring_status(line, sizeof(line));
    if (n > 0) {
        dring_put(o, "STATUS ", 7);
        dring_put(o, line, n);
        dring_put(o, "\n", 1);
    }
    dring_write_kills(o, kills, 0, rows, torn);
    dring_write_kills(o, InterlockedCompareExchange64(&mring_claimed, 0, 0), 1, rows, torn);
#ifndef X4MP_RUST_HIT_NATIVE
    dring_write_shots(o, rows);
#endif
    dring_write_entries(o, claimed, rows, torn);
    dring_write_areas(o, areas, rows, torn);
#ifndef X4MP_RUST_REGION_CAMERA
    dring_write_places(o, rows);
#endif
    n = snprintf(line, sizeof(line), "END rows=%u torn=%u cut=%u\n", *rows, *torn, o->cut);
    o->total = 0;
    dring_put(o, line, n);
    DWORD done = 0;
    if (o->used && file &&
        (!WriteFile(file, o->buffer, (DWORD)o->used, &done, NULL) || done != (DWORD)o->used)) {
        o->ok = 0;
    }
    return o->ok;
}
/* gate.damage_ring_dump(): the rings into the arm's file (UI thread). A summary row, or NULL with why. */
static int dring_dump(char *out, size_t cap) {
    if (!dring_path[0]) {
        snprintf(out, cap, "refused=not_armed");
        return 0;
    }
    if (GetCurrentThreadId() != ui_thread) {
        snprintf(out, cap, "refused=thread");
        return 0;
    }
    HANDLE file = CreateFileW(dring_path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, NULL,
                              CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) {
        snprintf(out, cap, "refused=file");
        return 0;
    }
    unsigned rows = 0, torn = 0;
    const int ok = dring_write(file, stats.issued, &rows, &torn);
    CloseHandle(file);
    ++dring_dumps;
    snprintf(out, cap, "ok=%d rows=%u torn=%u file=x4lan-damage-ring.txt", ok, rows, torn);
    return ok;
}
