/* MD media, part: the UI's four entries as pinned, the render targets' names, the module's state, and
 * the picture table. */

#include "presentation/ui/menus/md_media/c_kept_ui.h" /* the UI entries, names, other modules' functions */

/* ---- State ---- */

/* X4's functions and the image: set at arming on the frame thread; tests set their own. */
static mdv_fns mdv_fn; /* the image's; tests set their own */
static unsigned char *mdv_base; /* the image, or a test region */
/* The picture table, one entry per started notification: the frame thread only, in MD frames, the probe's
 * frame and the UI hooks. */
static mdv_t mdv[MDV_MAX];
static unsigned mdv_seq; /* started notifications, in the simulation's order: the same on every client */
static unsigned char *mdv_made; /* the notification the action that runs now has made */
/* Arming and what is installed: the frame thread, at arming, the first frame and the stop. */
static int mdv_armed, mdv_slot_installed, mdv_site_installed, mdv_install_tried, mdv_pins_checked;
static int mdv_ui_installed[MDV_UI];
static unsigned char mdv_ui_patched[MDV_UI][6];
static unsigned char mdv_site_patched[5], mdv_conv_patched[5];
static int mdv_conv_pinned, mdv_conv_installed;
static const char *mdv_why = "-";
/* Counters of the status row: interlocked. */
static volatile LONG64 mdv_actions, mdv_started, mdv_replaced, mdv_failed, mdv_interactive, mdv_full,
        mdv_timeouts, mdv_gone, mdv_ui_starts, mdv_ui_none, mdv_ui_stops, mdv_ui_releases, mdv_ui_hidden,
        mdv_ui_shown, mdv_hidden_starts, mdv_same_key, mdv_same_key_menu;
static struct {
    volatile LONG64 refills, swaps, kept;
    int on;
} mdv_line;
#define mdv_refills mdv_line.refills
#define mdv_line_swaps mdv_line.swaps
#define mdv_line_kept mdv_line.kept
#define mdv_line_on mdv_line.on
static struct {
    volatile LONG64 conv_adds, answers, gone, scoped, refused, foreign, scope, world, command, ai;
} mdv_counts;
#define mdv_answers mdv_counts.answers
#define mdv_answers_gone mdv_counts.gone
#define mdv_answers_scoped mdv_counts.scoped
#define mdv_answers_refused mdv_counts.refused
#define mdv_answers_foreign mdv_counts.foreign
#define mdv_present_scope mdv_counts.scope
#define mdv_present_world mdv_counts.world
#define mdv_present_cmd mdv_counts.command
#define mdv_present_ai mdv_counts.ai
#define mdv_conv_adds mdv_counts.conv_adds

/* ---- The picture table ---- */

/* This module acts now: armed, a session running, on the frame thread. */
static int mdv_live(void) {
    return mdv_armed && stats.active && GetCurrentThreadId() == ui_thread;
}
/* The manager's listed cutscene that is this one, or has this ID when cutscene is NULL; NULL: not listed. */
static unsigned char *mdv_find_listed(unsigned char *manager, const unsigned char *cutscene, int id) {
    unsigned char *sentinel = NULL, *node = NULL;
    if ((!cutscene && !id) || !read_local(manager + 0x30, &sentinel, 8) || !sentinel ||
        !read_local(sentinel, &node, 8)) {
        return NULL;
    }
    for (unsigned steps = 0; node && node != sentinel && steps < MDV_LIST_MAX; steps++) {
        unsigned char *at = NULL;
        int at_id = 0;
        if (!read_local(node + 0x10, &at, 8)) {
            return NULL;
        }
        if (at && (cutscene ? at == cutscene : read_local(at + 8, &at_id, 4) && at_id == id)) {
            return at;
        }
        if (!read_local(node, &node, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* A key's characters into key[MDV_KEY_MAX]: their count; 0 when it is empty, too long or cannot be read. */
static size_t mdv_key_read(const unsigned char *string, char *key) {
    const unsigned char *at = string;
    uint64_t size = 0, capacity = 0;
    if (!read_local(string + X4_OFF_STD_STRING_SIZE, &size, 8) ||
        !read_local(string + X4_OFF_STD_STRING_CAPACITY, &capacity, 8) || !size || size > MDV_KEY_MAX ||
        (capacity > 15 && !read_local(string, &at, 8)) || !read_local(at, key, (size_t)size)) {
        return 0;
    }
    return (size_t)size;
}
/* The listed cutscene with the descriptor's key: X4's start refuses a second one of a key ("already
 * playing"), by this comparison (0x10f1500); NULL: none. */
static unsigned char *mdv_find_key(unsigned char *manager, const unsigned char *desc) {
    unsigned char *sentinel = NULL, *node = NULL;
    char wanted[MDV_KEY_MAX], key[MDV_KEY_MAX];
    const size_t size = mdv_key_read(desc, wanted);
    if (!size || !read_local(manager + 0x30, &sentinel, 8) || !sentinel || !read_local(sentinel, &node, 8)) {
        return NULL;
    }
    for (unsigned steps = 0; node && node != sentinel && steps < MDV_LIST_MAX; steps++) {
        unsigned char *at = NULL;
        if (!read_local(node + 0x10, &at, 8)) {
            return NULL;
        }
        if (at && mdv_key_read(at + X4_OFF_CUTSCENE_KEY, key) == size && !memcmp(key, wanted, size)) {
            return at;
        }
        if (!read_local(node, &node, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* 1 when the manager lists this cutscene. */
static int mdv_listed(unsigned char *manager, const unsigned char *cutscene) {
    return cutscene && mdv_find_listed(manager, cutscene, 0) != NULL;
}
/* Two pictures share a monitor when one of them is everybody's or both are one player's. */
static int mdv_shares(unsigned a, unsigned b) {
    return !a || !b || a == b;
}
/* This client's monitor shows a picture of this owner (0: everybody's). */
static int mdv_shown_here(unsigned owner) {
    return !owner || owner == stats.slot;
}
/* An entry whose notification is still the one it was made for; one that is gone leaves the table. */
static mdv_t *mdv_valid(mdv_t *e) {
    if (!e->used) {
        return NULL;
    }
    if (mdv_fn.find(e->id) == (void *)e->note) {
        return e;
    }
    InterlockedIncrement64(&mdv_gone);
    memset(e, 0, sizeof(*e));
    return NULL;
}
/* The cutscene an entry started, while it runs (in the manager's list); else 0. */
static int mdv_running(const mdv_t *e) {
    unsigned char *manager = NULL;
    if (!e->cutscene || !read_local(X4B(mdv_base, MDV_MANAGER), &manager, 8) || !manager) {
        return 0;
    }
    return mdv_find_listed(manager, NULL, e->cutscene) ? e->cutscene : 0;
}

/* Who draws the picture is independent of the owner used for replacement and simulation. */
static unsigned mdv_present(unsigned owner) {
    if (owner) {
        return owner;
    }
    const unsigned cmd = mpp_present_slot(), scope = pstk_scope_slot;
    if (cmd) {
        InterlockedIncrement64(&mdv_present_cmd);
        return cmd;
    }
    if (scope && scope <= PILOT_SLOTS) {
        InterlockedIncrement64(&mdv_present_scope);
        return scope;
    }
    if (!scope && script_rng_current && script_rng_current->id.kind == SCRIPT_RNG_MD) {
        InterlockedIncrement64(&mdv_present_world);
        return 1;
    }
    if (!scope && script_rng_current && script_rng_current->id.kind == SCRIPT_RNG_AI) {
        InterlockedIncrement64(&mdv_present_ai);
        return 1;
    }
    return 0;
}
