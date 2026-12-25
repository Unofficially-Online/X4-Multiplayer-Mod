/* MD media, part: once per step in the probe's frame (upkeep, timeouts, the displayed ID); the status
 * row. */

/* ---- The frame ---- */

/* The manager's current notification cutscene is simulation input: X4's request to speak skips the comm delay
 * for a speaker in it. So it is the newest picture on every client. When that one ends while an older
 * picture of ours still runs, the newest running one takes its place, at one tick everywhere. */
static void mdv_connected(void) {
    unsigned char *manager = NULL, *now = NULL, *best = NULL;
    unsigned seq = 0;
    if (!read_local(X4B(mdv_base, MDV_MANAGER), &manager, 8) || !manager ||
        !read_local(manager + 0xa8, &now, 8)) {
        return;
    }
    if (now && mdv_listed(manager, now)) {
        return;
    }
    for (unsigned i = 0; i < MDV_MAX; i++) {
        unsigned char *at = NULL;
        if (!mdv[i].used || mdv[i].seq <= seq || !mdv[i].cutscene ||
            (at = mdv_find_listed(manager, NULL, mdv[i].cutscene)) == NULL) {
            continue;
        }
        best = at;
        seq = mdv[i].seq;
    }
    if (best) {
        memcpy(manager + 0xa8, &best, 8);
        InterlockedIncrement64(&mdv_refills);
    }
}
/* X4 asks which caller is on the line when it queues a request to speak. */
#include "x4/ui/speech_picture.h"
#include "x4/ui/speech_line.h"

static int mdv_line_set(int on) {
    mdv_line_on = on != 0;
    return mdv_line_on;
}

/* gate.md_media_frame(): once per step, in the probe's frame, on every client. The notifications that are
 * gone leave the table, a timeout that is over removes its notification, and the UI's displayed ID is not one
 * of ours. Answers how many pictures the table holds. */
static int mdv_frame(void) {
    unsigned live = 0;
    double now = 0;
    unsigned char *notes = NULL;
    int shown = 0;
    if (!mdv_live()) {
        return 0;
    }
    mdv_install();
    const int timed = mdv_fn.now && mdv_fn.now(&now);
    const int have_notes = read_local(X4B(mdv_base, MDV_NOTES), &notes, 8) && notes;
    for (unsigned i = 0; i < MDV_MAX; i++) {
        mdv_t *e = mdv_valid(&mdv[i]);
        if (!e) {
            continue;
        }
        if (timed && have_notes && e->end > 0 && now >= e->end) {
            int id = e->id;
            memset(e, 0, sizeof(*e));
            mdv_fn.remove(notes, &id);
            InterlockedIncrement64(&mdv_timeouts);
            continue;
        }
        ++live;
    }
    if (live) {
        mdv_connected();
    }
    if (have_notes && read_local(notes + 0x50, &shown, 4) && shown) {
        for (unsigned i = 0; i < MDV_MAX; i++) {
            if (mdv[i].used && mdv[i].id == shown) {
                shown = 0;
                memcpy(notes + 0x50, &shown, 4);
                InterlockedIncrement64(&mdv_ui_shown);
                break;
            }
        }
    }
    return (int)live;
}

/* ---- Status ---- */

/* Separate display routing from playback and delivery counters. */
static void mdv_status_routes(status_row *row) {
    status_i64(row, "present", mdv_present_scope);
    status_append_text(row, "/");
    status_append_i64(row, mdv_present_world);
    status_append_text(row, "/");
    status_append_i64(row, mdv_present_cmd);
    status_append_text(row, "/");
    status_append_i64(row, mdv_present_ai);
    status_i64(row, "answers", mdv_answers);
    status_append_text(row, "/");
    status_append_i64(row, mdv_answers_gone);
    status_append_text(row, "/");
    status_append_i64(row, mdv_answers_scoped);
    status_append_text(row, "/");
    status_append_i64(row, mdv_answers_refused);
    status_append_text(row, "/");
    status_append_i64(row, mdv_answers_foreign);
    status_i64(row, "same_key", mdv_same_key);
    status_i64(row, "menu_key", mdv_same_key_menu);
}

/* The MD_MEDIA_STATUS row. */
static int mdv_status(char *out, size_t capacity) {
    unsigned live = 0, owned = 0, hooks = 0;
    for (unsigned i = 0; i < MDV_MAX; i++) {
        if (mdv[i].used) {
            ++live;
            owned += mdv[i].owner != 0;
        }
    }
    for (unsigned i = 0; i < MDV_UI; i++) {
        hooks += mdv_ui_installed[i] != 0;
    }
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", mdv_armed);
    status_key(&row, "installed");
    status_append_int(&row, mdv_site_installed);
    status_append_text(&row, "/");
    status_append_int(&row, mdv_slot_installed);
    status_append_text(&row, "/");
    status_append_uint(&row, hooks);
    status_key(&row, "live");
    status_append_uint(&row, live);
    status_append_text(&row, "/");
    status_append_uint(&row, owned);
    status_i64(&row, "actions", mdv_actions);
    status_i64(&row, "started", mdv_started);
    status_i64(&row, "replaced", mdv_replaced);
    status_i64(&row, "failed", mdv_failed);
    status_i64(&row, "interactive", mdv_interactive);
    status_i64(&row, "full", mdv_full);
    status_i64(&row, "timeouts", mdv_timeouts);
    status_i64(&row, "gone", mdv_gone);
    status_key(&row, "ui");
    status_append_i64(&row, mdv_ui_starts);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_ui_none);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_ui_stops);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_ui_releases);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_ui_hidden);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_ui_shown);
    status_text(&row, "why", mdv_why);
    status_key(&row, "conv");
    status_append_int(&row, mdv_conv_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_conv_adds);
    status_i64(&row, "hidden", mdv_hidden_starts);
    status_i64(&row, "connected", mdv_refills);
    status_key(&row, "line");
    status_append_int(&row, mdv_line_on);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_line_swaps);
    status_append_text(&row, "/");
    status_append_i64(&row, mdv_line_kept);
    mdv_status_routes(&row);
    return status_end(&row);
}
