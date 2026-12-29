/* MD presentation: what a mission's cue shows runs on its owner's client only.
 * MD runs on every client, so a cue one player owns showed its hints, menus, tint, fades, music and
 * a live stream's banner to every player. On the other clients the stock action is skipped; it changes
 * no simulation state. Not
 * the conversation's own menu: it marks the conversation manager, so it runs everywhere.
 * Also here: MD's player.isinfullscreenmenu answers false everywhere, so no script waits on one PC's menu.
 * Turn on: native_gate_missions_per_player, native_gate_help_per_player (both on); menu state: always.
 * Limits: spoken lines and the target monitor's picture run everywhere (speech_local.h, md_media.h).
 * History: docs/native/history/md_presentation.md */

#ifndef X4MP_RUST_MD_PRESENTATION /* the C module; Rust: src/native/rust/engine */
static unsigned cvo_event_slot_now(void); /* conversation_owner.h, included after this module */

/* How it works.
 * The 16 actions below are Scripts::*Action objects; MD's interpreter calls their vtable slot 3.
 * Each slot points at a wrapper. In an MD frame of a cue that slot k owns (mpp_show_slot), a client whose
 * own slot is not k skips the action; everywhere else X4's own function runs.
 * open_menu can cancel a running conversation, which is simulation state: that cancel is decided alike on
 * every client. The menu state is one call site that answers "no full-screen menu" while a session runs. */

/* Entry points (the Lua surface is presentation/ui/menus/lua/md_presentation_lua.h; the probe, frame thread).
 *   mdp_arm()                        gate.md_presentation(1): with missions per player, before the first tick
 *   mdp_help(on)                     gate.md_presentation_help(on): right after the arm
 *   mdp_wrap_0..15(node, exec, frame)  called by X4: slot 3 of the 16 actions, in MD frames
 *   mdp_status(out, capacity)        gate.md_presentation_status(): the OWNER_PRESENTATION row
 *   mdp_restore()                    core/gate.c, at the stop
 *   mdm_arm()                        gate.md_menu_state(1): every session, after the gate's start
 *   mdm_status(out, capacity)        gate.md_menu_state_status(): the MD_MENU_STATE_ARMED row
 *   mdm_restore()                    core/gate.c, at the stop */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_missions_per_player  default on: the probe arms the owner rule with it
 *   native_gate_help_per_player      default on; needs missions per player: the help of a frame nobody owns
 * The menu state has no switch: it is armed in every session.
 * No stop reason: a part that cannot arm leaves X4's code as it is and says why in its row. */

/* ---- X4 code this module needs ---- */

#include "presentation/ui/menus/md_presentation/types.h"

/* ---- State ---- */

/* Arming, the stock functions we replaced, the rules' switches: the frame thread, at arming and the stop. */
static mdp_fn mdp_original[MDP_ACTIONS];
static int mdp_installed[MDP_ACTIONS], mdp_armed;
static const char *mdp_why = "-";
static int mdp_menu_on;
static int mdp_help_on;
/* Our marks around a script's Lua event: X4's queue gets them from the Rust module alone, here a test
 * hears them. */
static struct {
    int on;
    volatile LONG64 done;
    void (*test)(const char *);
} mdp_marking;
#define mdp_marks_on mdp_marking.on
#define mdp_marked mdp_marking.done
#define mdp_mark_test mdp_marking.test
/* Counters of the status row: the frame thread, interlocked. */
static volatile LONG64 mdp_runs, mdp_skips[MDP_ACTIONS];
static struct {
    struct {
        uint64_t id, tick;
        unsigned slot;
    } signals[MDP_SIGNALS];
    unsigned signal_count;
    volatile LONG64 kept, cancelled, talk_held, help_held, notify_held;
} mdp_counts;
#define mdp_signal_count mdp_counts.signal_count
#define mdp_menu_kept mdp_counts.kept
#define mdp_menu_cancelled mdp_counts.cancelled
#define mdp_menu_talk_held mdp_counts.talk_held
#define mdp_help_held mdp_counts.help_held
#define mdp_notify_held mdp_counts.notify_held
/* The menu state's arming: the frame thread, at arming and the stop. */
static int mdm_armed;
static const char *mdm_why = "-";

/* ---- Owner rule ---- */

static unsigned mpp_show_slot(void); /* players/missions/mission_owners.h */
static unsigned mpp_present_slot(void); /* players/missions/mission_owners.h */
static void *uitrade_slot_faction(unsigned slot); /* presentation/ui/menus/ui_trade.h */
/* This call is inside an MD frame of a cue another player owns. */
static int mdp_foreign(void) {
    if (!mdp_armed || !stats.active || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    const unsigned k = mpp_show_slot();
    return k && k != stats.slot;
}
/* Whose client shows the help of a frame nobody owns: the slot whose call scope is open, else slot 1. */
static unsigned mdp_help_owner(void) {
    const unsigned s = pstk_scope_slot;
    return s >= 1 && s <= PILOT_SLOTS ? s : 1u;
}
/* Audience of an unowned MD frame for show_notification: 0 unclassified, 1 personal, 2 company, 3 global. */
static int mdp_notify_audience(unsigned kind, const char *name) {
    if (kind != SCRIPT_RNG_MD || !name || !name[0]) {
        return 0;
    }
    if (!strncmp(name, "Notifications.", 14)) {
        const char *cue = name + 14;
        if (!strncmp(cue, "Init.", 5)) {
            cue += 5;
        }
        const char *dot = strchr(cue, '.');
        const size_t len = dot ? (size_t)(dot - cue) : strlen(cue);
        if (!len || (len == 5 && !memcmp(cue, "Debug", 5))) {
            return 3;
        }
        static const char *const company[] = {
                "PlayerMoneyTransfer",      "BaseRelationChanged", "TempRelationDropped",
                "PlayerDiscountCommission", "BlueprintUnlocked",   "PlayerOwnedKilled",
                "PlayerOwnedAttacked",      "PlayerAlert",         "VentureMissionCompleted"};
        for (unsigned j = 0; j < sizeof(company) / sizeof(company[0]); j++) {
            if (len == strlen(company[j]) && !memcmp(cue, company[j], len)) {
                return 2;
            }
        }
        return 1;
    }
    if (!strncmp(name, "PlayerReputation.", 17) || !strncmp(name, "Diplomacy.", 10) ||
        !strncmp(name, "MC_Management.", 14) || !strncmp(name, "Terraforming.", 13)) {
        return 2;
    }
    if (!strncmp(name, "Signal_Leaks.", 13) || !strncmp(name, "PlacedObjects.", 14) ||
        !strncmp(name, "Modes.", 6) || !strncmp(name, "Tutorial_", 9)) {
        return 1;
    }
    if (!strncmp(name, "GenericMissions.", 16)) {
        return strstr(name + 16, "GenericNewsLogbookEntry") ? 3 : 1;
    }
    return 0;
}
/* 1 when slots a and b share a company faction (or either faction cannot be read). */
static int mdp_same_company(unsigned a, unsigned b) {
    if (a == b || !a || !b) {
        return 1;
    }
    void *const fa = uitrade_slot_faction(a);
    void *const fb = uitrade_slot_faction(b);
    return !fa || !fb || fa == fb;
}
/* 1: an unowned show_notification (mpp_show_slot() == 0) displays on this client. */
static int mdp_notify_keep(void) {
    const unsigned own = stats.slot;
    if (!own || own > PILOT_SLOTS) {
        return 1;
    }
    const unsigned present = mpp_present_slot();
    if (present) {
        return present == own;
    }
    const unsigned kind = script_rng_current ? script_rng_current->id.kind : 0u;
    const char *const name = script_rng_current ? script_rng_current->id.name : "";
    const int audience = mdp_notify_audience(kind, name);
    const unsigned scope = pstk_scope_slot;
    /* What the cue is about, player 1 or that company, is not shown to another company. */
    const int about = mdp_notify_audience(kind, script_rng_frame_name(script_rng_current));
    if (!scope && (about == 1 || about == 2) && !mdp_same_company(1, own)) {
        return 0;
    }
    if (scope >= 1 && scope <= PILOT_SLOTS) {
        if (audience == 3) {
            return 1;
        }
        if (audience == 2) {
            return mdp_same_company(scope, own);
        }
        return scope == own;
    }
    if (audience == 1) {
        return own == 1;
    }
    if (audience == 2) {
        return mdp_same_company(1, own);
    }
    return 1;
}

/* ---- open_menu and a running conversation ---- */

/* The conversation menu itself updates the manager on every client. A menu opened by name
 * inside an unowned cue during a conversation event belongs to the event's player. */
static int mdp_named_menu(const void *node) {
    uint32_t type = 0;
    return read_local((const unsigned char *)node + 8, &type, 4) && type != MDP_CONV_MENU;
}

/* ---- The wrapper ---- */

/* A script's Lua event between its two marks: the player whose cue or whose event the script runs in, 0
 * nobody's, and the player whose notebook it writes to. */
static void mdp_raise(void *node, void *exec, void *frame) {
    const int on =
            mdp_marks_on && mdp_armed && mdp_mark_test && stats.active && GetCurrentThreadId() == ui_thread;
    if (on) {
        char name[16];
        const unsigned scope = pstk_scope_slot <= PILOT_SLOTS ? pstk_scope_slot : 0u;
        const unsigned owner = mpp_show_slot() <= PILOT_SLOTS ? mpp_show_slot() : 0u;
        snprintf(name, sizeof(name), "X4LAN.For%u%u", owner ? owner : scope, scope ? scope : 1u);
        mdp_mark_test(name);
    }
    mdp_original[MDP_RAISE](node, exec, frame);
    if (on) {
        mdp_mark_test("X4LAN.Done");
        InterlockedIncrement64(&mdp_marked);
    }
}
/* gate.md_raise_marks(1|0), after the arm. */
static int mdp_marks(int on) {
    mdp_marks_on = on && mdp_armed;
    return mdp_marks_on;
}
/* One action's call: the open_menu rule, the owner rule and the help rule, else X4's own function. */
static void mdp_run(unsigned i, void *node, void *exec, void *frame) {
    if (i == MDP_RAISE) { /* a script's event: every client */
        InterlockedIncrement64(&mdp_runs);
        mdp_raise(node, exec, frame);
        return;
    }
    /* open_menu would cancel a running conversation: decided alike on every client. */
    if (i == MDP_OPEN_MENU && mdp_menu_on && mdp_armed && stats.active && GetCurrentThreadId() == ui_thread) {
        const unsigned cue = mpp_show_slot();
        const unsigned event = cue ? 0 : cvo_event_slot_now();
        const int named = (cue || event) && mdp_named_menu(node);
        const unsigned talk = named ? event : 0;
        const unsigned k = cue ? cue : talk;
        unsigned char *manager = named ? conv_running(image) : NULL;
        if (manager) {
            const unsigned owner = cvo_owner_now() ? cvo_owner_now() : 1u;
            /* Another slot's conversation: not cancelled, and X4 opens no menu then. */
            if (owner != k) {
                InterlockedIncrement64(&mdp_menu_kept);
                InterlockedIncrement64(&mdp_skips[i]);
                return;
            }
            /* Slot k's own conversation: cancelled everywhere, the menu shown on client k only. */
            if (k != stats.slot) {
                conv_cancel(image, manager);
                InterlockedIncrement64(&mdp_menu_cancelled);
                InterlockedIncrement64(&mdp_skips[i]);
                return;
            }
        }
        if (talk && talk != stats.slot) {
            InterlockedIncrement64(&mdp_menu_talk_held);
            InterlockedIncrement64(&mdp_skips[i]);
            return;
        }
    }
    /* Not the conversation's own menu (open_conversation_menu): X4's action marks the manager (+0x1a5,
     * simulation state), which waits for the menu only where the mark was made; conversation_owner hides
     * the menu itself on the clients that do not own the conversation. */
    if (mdp_foreign() && !(i == MDP_OPEN_MENU && !mdp_named_menu(node))) {
        InterlockedIncrement64(&mdp_skips[i]);
        return;
    }
    if (i == MDP_SHOW_NOTIFICATION && mdp_armed && stats.active && GetCurrentThreadId() == ui_thread &&
        !mpp_show_slot() && !mdp_notify_keep()) {
        InterlockedIncrement64(&mdp_notify_held);
        InterlockedIncrement64(&mdp_skips[i]);
        return;
    }
    /* The help of a frame nobody owns: on one client only. */
    if ((i <= MDP_HELP_LAST || i == MDP_FADE) && mdp_help_on && mdp_armed && stats.active &&
        GetCurrentThreadId() == ui_thread && !mpp_show_slot() && mdp_help_owner() != stats.slot) {
        InterlockedIncrement64(&mdp_help_held);
        InterlockedIncrement64(&mdp_skips[i]);
        return;
    }
    InterlockedIncrement64(&mdp_runs);
    mdp_original[i](node, exec, frame);
}
/* One wrapper per action: the vtable slot holds no index, the wrapper brings it. */
#define MDP_WRAP(i)                                                 \
    static void mdp_wrap_##i(void *node, void *exec, void *frame) { \
        mdp_run(i, node, exec, frame);                              \
    }
MDP_WRAP(0)
MDP_WRAP(1)
MDP_WRAP(2)
MDP_WRAP(3)
MDP_WRAP(4)
MDP_WRAP(5)
MDP_WRAP(6)
MDP_WRAP(7)
MDP_WRAP(8)
MDP_WRAP(9)
MDP_WRAP(10)
MDP_WRAP(11)
MDP_WRAP(12)
MDP_WRAP(13)
MDP_WRAP(14)
MDP_WRAP(15)
MDP_WRAP(16)
#include "presentation/ui/menus/md_presentation/signals.h"
#include "presentation/ui/menus/md_presentation/c_kept_slot.h" /* the wrappers' table, the slot swap */
/* Every slot back that still holds our wrapper; 1 when none of ours is left. */
static int mdp_uninstall(void) {
    int clean = 1;
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        if (mdp_installed[i]) {
            if (mdp_slot_swap(i, (void *)mdp_wrappers[i], (void *)mdp_original[i])) {
                mdp_installed[i] = 0;
            } else {
                clean = 0;
            }
        }
    }
    return clean;
}
/* gate.md_presentation(1): before the first tick, on the frame thread, so no action is inside a slot now.
 * Every vtable must hold the stock execute of build 9.00; one that does not refuses the whole module. */
static int mdp_arm(void) {
    if (mdp_armed) {
        return 1;
    }
    if (!image || !stats.active) {
        mdp_why = "not_started";
        return 0;
    } /* the gate's start finds the image */
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        mdp_why = "late_or_thread";
        return 0;
    }
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        void *now = NULL;
        if (!read_local(X4P(mdp_actions[i].vtable) + MDP_SLOT, &now, 8) ||
            now != (void *)(X4P(mdp_actions[i].execute))) {
            mdp_why = mdp_actions[i].name;
            return 0;
        }
    }
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        mdp_original[i] = (mdp_fn)(X4P(mdp_actions[i].execute));
        if (!mdp_slot_swap(i, (void *)mdp_original[i], (void *)mdp_wrappers[i])) {
            mdp_uninstall();
            mdp_why = "swap";
            return 0;
        }
        mdp_installed[i] = 1;
    }
    mdp_runs = 0;
    memset((void *)mdp_skips, 0, sizeof(mdp_skips));
    mdp_armed = 1;
    mdp_why = "-";
    mdp_menu_kept = mdp_menu_cancelled = 0;
    mdp_menu_talk_held = 0;
    mdp_help_held = 0;
    mdp_notify_held = 0;
    mdp_marks_on = 0;
    mdp_marked = 0;
    mdp_signal_install();
    mdp_menu_on = hash_ok(X4P(MDP_MENU_PIN), MDP_MENU_PIN_SIZE, MDP_MENU_PIN_SHA) &&
                  hash_ok(X4P(CONV_CANCEL), CONV_CANCEL_SIZE, CONV_CANCEL_SHA);
    return 1;
}
/* gate.md_presentation_help(1|0): the help rule on or off, after the arm. */
static int mdp_help(int on) {
    if (!mdp_armed) {
        return 0;
    }
    mdp_help_on = on ? 1 : 0;
    return 1;
}
/* The session's end: the stock functions back in their slots. */
static void mdp_restore(void) {
    mdp_signal_uninstall();
    mdp_help_on = 0;
    if (!mdp_armed) {
        return;
    }
    if (!mdp_uninstall()) {
        mdp_why = "restore";
    }
    mdp_armed = 0;
}

/* ---- Status ---- */

/* The OWNER_PRESENTATION row; by= lists the skips of each action in the table's order. */
static int mdp_status(char *out, size_t capacity) {
    unsigned installed = 0;
    long long skipped = 0;
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        installed += mdp_installed[i] != 0;
        skipped += (long long)mdp_skips[i];
    }
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", mdp_armed);
    status_key(&row, "installed");
    status_append_uint(&row, installed);
    status_append_text(&row, "/");
    status_append_uint(&row, MDP_ACTIONS);
    status_i64(&row, "ran", mdp_runs);
    status_i64(&row, "skipped", skipped);
    status_key(&row, "menu");
    status_append_int(&row, mdp_menu_on);
    status_append_text(&row, ":");
    status_append_i64(&row, mdp_menu_kept);
    status_append_text(&row, ":");
    status_append_i64(&row, mdp_menu_cancelled);
    status_key(&row, "help");
    status_append_int(&row, mdp_help_on);
    status_append_text(&row, ":");
    status_append_i64(&row, mdp_help_held);
    status_text(&row, "why", mdp_why);
    status_key(&row, "by");
    for (unsigned i = 0; status_fits(&row) && i < MDP_ACTIONS; i++) {
        status_append_text(&row, i ? "/" : "");
        status_append_i64(&row, mdp_skips[i]);
    }
    status_i64(&row, "talk", mdp_menu_talk_held);
    status_key(&row, "signals");
    status_append_int(&row, mdp_signal_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, mdp_signal_noted);
    status_append_text(&row, "/");
    status_append_i64(&row, mdp_signal_shown);
    status_i64(&row, "notify", mdp_notify_held);
    return status_end(&row);
}

/* ---- MD's menu state ---- */

#include "presentation/ui/menus/md_presentation/c_kept_menu.h" /* the menu state's site and its write */
/* gate.md_menu_state(1): after the gate's start, before the first tick, on the frame thread. */
static int mdm_arm(void) {
    if (mdm_armed) {
        return 1;
    }
    if (!image || !stats.active) {
        mdm_why = "not_started";
        return 0;
    } /* the gate's start finds the image */
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        mdm_why = "late_or_thread";
        return 0;
    }
    if (!mdm_pin()) {
        mdm_why = "pin";
        return 0;
    }
    if (!mdm_write(mdm_stock, mdm_patched)) {
        mdm_why = "site";
        return 0;
    }
    mdm_armed = 1;
    mdm_why = "-";
    return 1;
}
static void mdm_restore(void) {
    if (!mdm_armed) {
        return;
    }
    if (!mdm_write(mdm_patched, mdm_stock)) {
        mdm_why = "restore";
    }
    mdm_armed = 0;
}
/* The MD_MENU_STATE_ARMED row, with the two first bytes at the site. */
static int mdm_status(char *out, size_t capacity) {
    /* Before the gate's start there is no image to read the site from. */
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", mdm_armed);
    status_key(&row, "site");
    status_append_hex_digits(&row, image ? X4P(MDM_SITE)[0] : 0u, 2);
    status_append_hex_digits(&row, image ? X4P(MDM_SITE + 1)[0] : 0u, 2);
    status_text(&row, "why", mdm_why);
    return status_end(&row);
}
#else
#include "presentation/ui/menus/md_presentation/rust.h"
#endif
