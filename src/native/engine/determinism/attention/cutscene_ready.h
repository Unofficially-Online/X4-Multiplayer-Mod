/* Cutscene ready: a cutscene's ready event comes on the game clock, at the same tick on every client.
 * X4 posts it when the shown object has streamed in; that differs per PC and split the scripts that wait.
 * Here X4's own post never runs; the gate posts X4's event 2.0 s of game time after a cutscene first shows.
 * Turn on: native_gate_cutscene_ready = true, with serial pathing; on in every session. Stop reason 178.
 * Limits: the scripts may go on before the caller has streamed in; the screen waits for them (presentation/ui/call_open.h).
 * History: docs/native/history/cutscene_ready.md */

#ifndef X4MP_RUST_CUTSCENE_READY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * One jump in X4's post makes it always "already posted". Each admitted step, before the pathing pass, the
 * gate walks the cutscene manager's active list, which is simulation state. A cutscene 2.0 s of game time
 * after the first pass that saw it gets X4's own event, through X4's allocation, string copy and deferred
 * post. A cutscene that leaves the list before then is dropped and counted. */

/* Entry points (callers in core/gate.c unless named).
 *   cr_arm()                 lua_cutscene_ready (cutscene_ready_lua.h), before the first tick
 *   cr_before_release()      path_release, every admitted step before the pass: false stops with 178
 *   cr_owned()               gate_sites_owned and gate_sites_unowned, every gate tick
 *   cr_restore()             finish, at the stop: X4's jump back
 *   cr_status(out, size)     lua_cutscene_ready_status: the CUTSCENE_READY status row
 *   cr_take_row()            lua_cutscene_ready_row: the posted cutscenes, drained each tick */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_cutscene_ready  true (default; needs native_gate_serial_pathing)
 * Stop reason CR_STOP_REASON; the status row's stage says why. */

/* ---- X4's code and data (9.00 addresses; the build table maps later builds) ---- */

#include "determinism/attention/cutscene_ready/types.h"

/* ---- State ---- */

static cr_fns cr_fn; /* X4's functions (cr_use_image), or a test's */
/* The cutscenes seen, written by cr_before_release on the frame thread. */
static cr_entry cr_table[CR_TABLE];
static int cr_armed, cr_patched, cr_restored, cr_pins_checked;
static uint64_t cr_posted, cr_dropped, cr_seen, cr_frames, cr_last_id, cr_last_tick;
static volatile LONG64 cr_failures;
static const char *cr_stage = "off";
static unsigned char *cr_base; /* image, or a test region */
/* The rows ring: written on the frame thread, drained on the UI thread, the same thread in a session. */
static char cr_rows[8][96];
static unsigned cr_row_head, cr_row_tail;

/* ---- Pins ---- */

static int cr_pins(void) {
    if (!cr_pins_checked) {
        unsigned char copy[0x461];
        uint16_t site = CR_ORIGINAL;
        int ok = read_local(X4P(0x10d7a40u), copy, sizeof(copy));
        if (ok) {
            memcpy(copy + (CR_SITE - 0x10d7a40u), &site, 2); /* the site as X4 has it */
        }
        ok = ok &&
             hash_ok(copy, sizeof(copy),
                     "37de7f1739250ac193dc880973b83f5218c2368902185df06b203c7c568178e0") &&
             hash_ok(X4P(0x10f1930u), 0x11bu,
                     "7ccdec616bd2aa0b537f47f7cc7c208573da921a22a967f6b09e6f2d9c6d8b10") && /* manager frame update: list +0x30 */
             hash_ok(X4P(CR_POST), 0xedu,
                     "58b80a15cd07746aeb8e15c6b91230adeb30b3355fe80f58dc1b93b5c72925c3") &&
             hash_ok(X4P(CR_COPY), 0x9bu, "5f86799588500c46ea15775f00849e0cc191d2c79faf2cfb87379628d78ad07e");
        if (ok) {
            void *slot = NULL;
            /* The event vtable's slot 1 is its GetType. */
            ok = read_local(X4P(CR_EVENT_VTABLE) + 8, &slot, 8) && slot == (void *)(X4P(0x10d1090u));
        }
        cr_pins_checked = ok ? 1 : -1;
    }
    return cr_pins_checked == 1;
}
static void cr_use_image(void) {
    cr_base = image;
    cr_fn.alloc = (cr_alloc_fn)(X4P(CR_ALLOCATE));
    cr_fn.copy = (cr_copy_fn)(X4P(CR_COPY));
    cr_fn.post = (cr_post_fn)(X4P(CR_POST));
    cr_fn.now = pnat_time_tls;
}

/* ---- The patch ---- */

/* The two bytes at the site: CR_ORIGINAL is X4's, CR_PATCHED ours. */
static uint16_t cr_site(void) {
    uint16_t v = 0;
    read_local(X4B(cr_base, CR_SITE), &v, 2);
    return v;
}
#include "determinism/attention/cutscene_ready/c_kept.h"
/* 1 while the site holds our jump, or nothing is patched. */
static int cr_owned(void) {
    return !cr_patched || cr_site() == CR_PATCHED;
}

/* ---- Rows ---- */

/* One row per posted cutscene: its tick, id and key (letters, digits and _ only, else "-"). */
static void cr_row(uint64_t tick, int id, const unsigned char *cutscene) {
    char key[48];
    uint64_t size = 0, capacity = 0;
    const unsigned char *at = cutscene + CR_KEY;
    key[0] = 0;
    if (read_local(cutscene + CR_KEY + X4_OFF_STD_STRING_SIZE, &size, 8) &&
        read_local(cutscene + CR_KEY + X4_OFF_STD_STRING_CAPACITY, &capacity, 8) && size &&
        size < sizeof(key) && (capacity <= 15 || read_local(cutscene + CR_KEY, &at, 8)) &&
        read_local(at, key, (size_t)size)) {
        key[size] = 0;
    }
    for (unsigned i = 0; key[i]; i++) {
        if (!((key[i] >= 'a' && key[i] <= 'z') || (key[i] >= 'A' && key[i] <= 'Z') ||
              (key[i] >= '0' && key[i] <= '9') || key[i] == '_')) {
            key[0] = 0;
            break;
        }
    }
    snprintf(cr_rows[cr_row_head++ % 8u], sizeof(cr_rows[0]), "tick=%llu id=%d key=%s",
             (unsigned long long)tick, id, key[0] ? key : "-");
    if (cr_row_head - cr_row_tail > 8u) {
        cr_row_tail = cr_row_head - 8u;
    }
}
static const char *cr_take_row(void) {
    return cr_row_tail != cr_row_head ? cr_rows[cr_row_tail++ % 8u] : NULL;
}

/* ---- Posting ---- */

static int cr_fail(const char *why) {
    cr_stage = why;
    InterlockedIncrement64(&cr_failures);
    return 0;
}
/* X4's own post, with the same fields as 0x10d7a40's. */
static int cr_post_ready(unsigned char *manager, unsigned char *cutscene, double now) {
    unsigned char *event = cr_fn.alloc(0x48, 0, 0, 0, 0x10);
    if (!event) {
        return cr_fail("alloc");
    }
    void *vtable = X4B(cr_base, CR_EVENT_VTABLE);
    int id = 0;
    uint64_t extra = 0;
    read_local(cutscene + CR_ID, &id, 4);
    read_local(cutscene + CR_EXTRA, &extra, 8);
    memset(event, 0, 0x18);
    memcpy(event, &vtable, 8);
    cr_fn.copy(event + X4_OFF_CUTSCENE_READY_EVENT_KEY, cutscene + CR_KEY);
    memcpy(event + X4_OFF_CUTSCENE_READY_EVENT_ID, &id, 4);
    memcpy(event + 0x40, &extra, 8);
    cr_fn.post(manager, event, now);
    cutscene[CR_FLAG] = 1;
    return 1;
}
/* path_release (frame thread): the active list as the simulation left it after the last frame. */
static int cr_before_release(void) {
    unsigned char *manager = NULL, *sentinel = NULL, *node = NULL;
    double now = 0;
    if (!cr_armed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&cr_failures, 0, 0)) {
        return 0;
    }
    if (cr_site() != CR_PATCHED) {
        return cr_fail("site_changed");
    }
    ++cr_frames;
    if (!read_local(X4B(cr_base, CR_MANAGER), &manager, 8) || !manager) {
        return 1; /* no cutscene manager (menus) */
    }
    if (!cr_fn.now(&now)) {
        return cr_fail("time");
    }
    if (!read_local(manager + CR_ACTIVE, &sentinel, 8) || !sentinel || !read_local(sentinel, &node, 8)) {
        return cr_fail("list");
    }
    for (unsigned i = 0; i < CR_TABLE; i++) {
        cr_table[i].seen = 0;
    }
    for (unsigned steps = 0; node && node != sentinel; steps++) {
        unsigned char *cutscene = NULL;
        int id = 0;
        if (steps >= CR_LIST_MAX || !read_local(node + 0x10, &cutscene, 8) || !cutscene ||
            !read_local(cutscene + CR_ID, &id, 4)) {
            return cr_fail("node");
        }
        cr_entry *e = NULL, *free_slot = NULL;
        for (unsigned i = 0; i < CR_TABLE; i++) {
            if (cr_table[i].cutscene == cutscene && cr_table[i].id == id) {
                e = &cr_table[i];
                break;
            }
            if (!cr_table[i].cutscene && !free_slot) {
                free_slot = &cr_table[i];
            }
        }
        if (!e) {
            if (!free_slot) {
                return cr_fail("table_full");
            }
            e = free_slot;
            e->cutscene = cutscene;
            e->id = id;
            e->first = now;
            e->posted = 0;
            ++cr_seen;
        }
        e->seen = 1;
        if (!e->posted && now >= e->first + CR_DELAY) {
            if (!cr_post_ready(manager, cutscene, now)) {
                return 0;
            }
            e->posted = 1;
            ++cr_posted;
            cr_last_id = (uint64_t)(unsigned)id;
            cr_last_tick = stats.issued;
            cr_row(stats.issued, id, cutscene);
        }
        if (!read_local(node, &node, 8)) {
            return cr_fail("node");
        }
    }
    for (unsigned i = 0; i < CR_TABLE; i++) {
        if (cr_table[i].cutscene && !cr_table[i].seen) {
            if (!cr_table[i].posted) {
                ++cr_dropped; /* stopped before its deadline */
            }
            memset(&cr_table[i], 0, sizeof(cr_table[i]));
        }
    }
    return 1;
}

/* ---- Arm and restore ---- */

/* Once before the first tick, on the UI thread, with serial pathing installed. */
static int cr_arm(void) {
    if (cr_armed) {
        return stats.active != 0; /* identical rerun after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!path_installed) {
        cr_stage = "serial_pathing";
        return 0;
    }
    if (!cr_pins()) {
        cr_stage = "pins";
        return 0;
    }
    cr_use_image();
    if (cr_site() != CR_ORIGINAL) {
        cr_stage = "site";
        return 0;
    }
    if (!cr_swap(CR_ORIGINAL, CR_PATCHED)) {
        cr_stage = "cas";
        return 0;
    }
    memset(cr_table, 0, sizeof(cr_table));
    cr_patched = 1;
    cr_restored = 0;
    cr_armed = 1;
    cr_stage = "armed";
    return 1;
}
static void cr_restore(void) {
    if (!cr_armed) {
        return;
    }
    if (cr_patched) {
        if (!cr_swap(CR_PATCHED, CR_ORIGINAL)) {
            return; /* a foreign value stays */
        }
        cr_patched = 0;
    }
    cr_restored = 1;
    cr_armed = 0;
}

/* ---- Status row ---- */

/* site= is the two site bytes (850f X4's, e990 ours); last= is the id and tick of the last post. */
static int cr_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", cr_armed);
    status_hex_digits(&row, "site", cr_base ? cr_site() : 0, 4);
    status_u64(&row, "seen", cr_seen);
    status_u64(&row, "posted", cr_posted);
    status_u64(&row, "dropped", cr_dropped);
    status_u64(&row, "frames", cr_frames);
    status_key(&row, "last");
    status_append_u64(&row, cr_last_id);
    status_append_text(&row, "/t");
    status_append_u64(&row, cr_last_tick);
    status_int(&row, "restored", cr_restored);
    status_text(&row, "stage", cr_stage);
    status_i64(&row, "failures", cr_failures);
    return status_end(&row);
}
#else
#include "determinism/attention/cutscene_ready/rust.h"
#endif
