/* Head own: the camera's cockpit head sways only with this client's own player's ship.
 * X4 gives the camera one head, made for the pilot who sat down last, and every player's seat changes run on
 * every client, so another player's turns, boost and travel drive moved this player's view and map.
 * Here X4 makes a head only for this client's own player and drops only the heads of the controller that ends;
 * each frame a head made for another player, or left by its controller, is swept off, and a head whose
 * controller is gone is posed without one. Only this client's player can reset the
 * external camera, write speed blur, or run this client's UI and zoom for a live stream or the cinematic
 * camera key, when the corresponding site passes its checks. Display only: what a head draws from the
 * thread's dice is taken back (24 Dec).
 * Turn on: native_gate_head_own (on in every session; 'observe' only counts). Stop 263 when a hook is lost.
 * History: docs/native/history/head_own.md */

#ifndef X4MP_RUST_HEAD_OWN /* the C module; Rust: src/native/rust/engine */
/* Entry points (the Lua surface is presentation/render/lua/head_own_lua.h).
 *   hown_arm(mode)                gate.head_own(1|2): before the first tick, frame thread
 *   hown_intact()                 core/gate.c, every gate tick: both hooks ours, else stop HOWN_STOP_REASON
 *   hown_frame()                  stock pilot pass on the adopted frame thread, before any scope: the sweep too
 *   hown_judge_refresh()          refresh the local player outside every player scope
 *   hown_sweep()                  hown_frame: other slots' heads and dead ones off (core/gate.c asks for it on
 *                                 the frame thread too, where its tick never runs)
 *   hown_pose_guard(link)         players/camera/fpc_base/c_kept.h, before X4's pose of a head
 *   hown_restore()                core/gate.c, at the stop
 *   hown_status(out, capacity)    gate.head_own_status(): the HEAD_OWN row
 *   hown_pin_view(...)            players/camera/fpc_base.h fpcb_pin_hash: other pins see X4's bytes
 *   hown_make(controller)         called by X4: the head maker's entry, through the stub on the near page
 *   hown_drop()                   called by X4: the head drop's entry, through the stub on the near page */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_head_own   true (default) | 'observe': counts what it would skip or keep, X4 does as it does.
 * Stop reason HOWN_STOP_REASON: a hook was lost. */

#include "presentation/render/head_own/types.h"

/* ---- State ---- */

/* The patches and the mode: written at arming and the stop (frame thread), read by the hooks. */
static unsigned char hown_make_patched[5], hown_drop_patched[5];
static unsigned char hown_judge_patched[HOWN_JUDGE_SITE_SIZE];
static int hown_judge_installed;
/* The teleport's two judged resets (x4/head_own/move.h hown_tele_write): as written, X4's, and the arming. */
static struct {
    unsigned char patched[HOWN_TELE_SITES][HOWN_TELE_SITE_SIZE], saved[HOWN_TELE_SITES][HOWN_TELE_SITE_SIZE];
    int installed, tried, off;
    const char *why;
} hown_tele_site = {.why = "-"};
static const char *hown_judge_why = "-";
static unsigned char hown_blur_patched[HOWN_BLUR_SITE_SIZE];
static int hown_blur_installed;
static const char *hown_blur_why = "-";
static unsigned char *hown_page;
static int hown_installed, hown_mode;
static const char *hown_why = "-";
/* Counters of the status row: any thread X4 runs the hooks on, interlocked. */
static volatile LONG64 hown_asked, hown_made, hown_skipped, hown_dropped, hown_kept, hown_plain, hown_foreign,
        hown_swept, hown_dice, hown_sweeps, hown_links, hown_cut, hown_dead, hown_posed, hown_gone;
/* X4's functions and globals, set at arming; tests set their own. */
static hown_make_fn hown_make_original; /* the trampoline (tests: theirs) */
static hown_unlink_fn hown_unlink; /* X4's 0x9828a0 (tests: theirs) */
static uint64_t *(*hown_word_test)(void); /* tests: a word in place of the thread's */
#include "presentation/render/head_own/c_shared.h"
static uintptr_t hown_head_vtable; /* the CockpitHead class's vtable (status rows; tests: theirs) */
static unsigned hown_own_test; /* tests: this client's own slot */
static uintptr_t hown_controller_vtable; /* the PlayerController class's, 0: not compared (tests: theirs) */

/* ---- Whose head ---- */

/* This client's own slot. */
static unsigned hown_own(void) {
    return hown_own_test ? hown_own_test : pstk_capture_slot ? pstk_capture_slot : 1u;
}
/* The slot whose PlayerController this is: k a slot's, 1 X4's own player's (the controller of slot 1's ship),
 * 0 none. Another player can fly slot 1's ship: its records go first, and this client's own player at that
 * ship's controls keeps a head whose controller the records do not have yet. */
static unsigned hown_slot_of(const void *controller) {
    unsigned char *ship = pilot_slot_count >= 1 ? pilot_slots[0].object : NULL, *c1 = NULL;
    const unsigned of = controller ? pslot_of(controller) : 0u, own = hown_own();
    if (!controller || of) {
        return of;
    }
    if (!ship || !read_local(ship + HOWN_SHIP_CONTROLLER, &c1, 8) || c1 != controller) {
        return 0;
    }
    return own != 1 && pslot_at_helm(own, ship) ? own : 1u;
}
/* X4's own player is the universe's player: inside slot k's scope somebody lent it to X4 for a call (the camera
 * hung back to the cockpit, perf/space_guard), and what X4 does then it does for player 1. */
static int hown_first_player_lent(void) {
    return pslot_p1 && hown_first_player_in(hown_universe ? *hown_universe : NULL) == (void *)pslot_p1;
}
/* Whose head X4 makes now: the controller's slot where it is known, else the frame thread's open scope's, but
 * player 1's outside every scope and while player 1 is lent to X4. */
static unsigned hown_maker(const void *controller) {
    const unsigned scope = GetCurrentThreadId() == ui_thread ? pstk_scope_slot : 0u,
                   of = pslot_of(controller);
    return of ? of : !scope || hown_first_player_lent() ? 1u : scope;
}
/* The head's controller lives, X4's pose may read through it. At its end X4 puts the base class's table in and
 * clears the pathing state, then the memory is anybody's. */
static int hown_lives(const unsigned char *controller) {
    uintptr_t vt = 0, state = 0;
    return controller && read_local(controller, &vt, 8) &&
           read_local(controller + HOWN_CONTROLLER_STATE, &state, 8) && state &&
           (!hown_controller_vtable || pslot_canonical_vtable(vt) == hown_controller_vtable);
}

/* ---- The hooks ---- */

/* X4's head maker, at its entry: no head when it would be made for another client's player. */
static __attribute__((noinline)) void hown_make(void *controller) {
    InterlockedIncrement64(&hown_asked);
    if (hown_mode != HOWN_OFF && hown_maker(controller) != hown_own()) {
        InterlockedIncrement64(&hown_skipped);
        if (hown_mode == HOWN_ON) {
            return;
        }
    }
    InterlockedIncrement64(&hown_made);
    /* the head draws its sway's phases from the thread's dice, on this client alone: the simulation's word comes back */
    uint64_t *word = hown_mode != HOWN_ON ? NULL : hown_word_test ? hown_word_test() : actor_all_tls_rng();
    const uint64_t before = word ? *word : 0;
    hown_make_original(controller);
    if (word && *word != before) {
        *word = before;
        InterlockedIncrement64(&hown_dice);
    }
}
static void hown_longest(LONG64 links) {
    if (links > InterlockedCompareExchange64(&hown_links, 0, 0)) {
        InterlockedExchange64(&hown_links, links);
    }
}
/* The camera's head links, walked with X4's own calls: the one made for `controller` (NULL: none), and the
 * first one; the links looked at. 0: links are left that nobody looked at. */
static int hown_heads_walk(unsigned char *camera, const void *controller, unsigned char **mine,
                           unsigned char **first, LONG64 *links) {
    unsigned char *link = NULL;
    *mine = *first = NULL;
    if (!read_local(camera + HOWN_CHAIN, &link, 8)) {
        return 0;
    }
    for (unsigned n = 0; link && n < HOWN_LINKS; n++) {
        void *const *vt = NULL;
        hown_isa_fn isa = NULL;
        hown_next_fn next_fn = NULL;
        *links = n + 1;
        if (!read_local(link, &vt, 8) || !vt || !read_local(vt + HOWN_ISA_SLOT, &isa, 8) || !isa) {
            return 0;
        }
        if (isa(link, HOWN_HEAD_CLASS)) {
            unsigned char *owner = NULL;
            if (!*first) {
                *first = link;
            }
            if (controller && read_local(link + HOWN_OWNER, &owner, 8) && owner == controller) {
                *mine = link;
                return 1;
            }
        }
        if (!read_local(vt + HOWN_NEXT_SLOT, &next_fn, 8) || !next_fn) {
            return 0;
        }
        link = next_fn(link);
    }
    return !link;
}
static void hown_heads(unsigned char *camera, const void *controller, unsigned char **mine,
                       unsigned char **first) {
    LONG64 links = 0;
    if (!hown_heads_walk(camera, controller, mine, first, &links)) {
        InterlockedIncrement64(&hown_cut);
    }
    hown_longest(links);
}
/* The head has no controller any more, if it still is this one's: X4's pose then sways it with none. */
static int hown_part(unsigned char *link, void *controller) {
    return InterlockedCompareExchangePointer((void *volatile *)(void *)(link + HOWN_OWNER), NULL,
                                             controller) == controller;
}
/* The controller's heads on the chain that the walk camera took off for a scope: it puts them back as they are,
 * so they lose their controller there. The next sweep takes them off. */
static void hown_part_hidden(void *controller) {
    unsigned char *link = pwcam_open && hown_head_vtable ? pwcam_saved : NULL;
    for (unsigned n = 0; link && n < HOWN_LINKS; n++) {
        uintptr_t vt = 0;
        unsigned char *next = NULL;
        if (!read_local(link, &vt, 8) || !read_local(link + PWCAM_NEXT, &next, 8)) {
            break;
        }
        if (vt == hown_head_vtable && hown_part(link, controller)) {
            InterlockedIncrement64(&hown_dead);
        }
        link = next;
    }
    if (link) {
        InterlockedIncrement64(&hown_cut);
    }
}
/* The controller's end: every head of it goes off this camera, wherever it stands; another player's stays. */
static void hown_drop_ended(unsigned char *camera, void *controller) {
    unsigned char *mine = NULL, *first = NULL;
    hown_part_hidden(controller);
    hown_heads(camera, controller, &mine, &first);
    if (!mine && first) {
        InterlockedIncrement64(&hown_kept);
    }
    while (mine) {
        /* first of all without its controller: a link X4 did not find would stand there with a dead one */
        (void)hown_part(mine, controller);
        hown_unlink(camera, mine);
        InterlockedIncrement64(&hown_dropped);
        hown_heads(camera, controller, &mine, &first);
    }
}
/* X4's head drop, at its entry: at a controller's end only its own heads go, else X4's own rule. */
static __attribute__((noinline)) void hown_drop(void) {
    unsigned char *universe = hown_universe ? *hown_universe : NULL, *camera = NULL, *mine = NULL,
                  *first = NULL;
    if (!universe || !read_local(universe + HOWN_CAMERA, &camera, 8) || !camera) {
        return;
    }
    void *const ending = pslot_ending_thread == GetCurrentThreadId() ? pslot_ending : NULL;
    if (hown_mode == HOWN_ON && ending) {
        hown_drop_ended(camera, ending);
        return;
    }
    hown_heads(camera, ending, &mine, &first);
    if (ending && first && first != mine) {
        InterlockedIncrement64(&hown_kept); /* observe: what it would have kept */
    }
    if (first) {
        hown_unlink(camera, first);
    }
    InterlockedIncrement64(&hown_plain);
}

/* ---- The sweep ---- */

/* Every frame (hown_frame): a head made for another slot's controller goes off this client's camera, and one
 * whose controller is gone: X4 makes no new head beside it.
 * Only on the frame thread outside every scope: in a presentation scope the seat cameras hold the chain. */
static void hown_sweep(void) {
    unsigned char *universe = hown_universe ? *hown_universe : NULL, *camera = NULL, *link = NULL;
    const unsigned own = hown_own();
    if (hown_mode != HOWN_ON || pstk_scope_slot || GetCurrentThreadId() != ui_thread ||
        InterlockedCompareExchange(&pres_open, 0, 0) || pwcam_open || !universe || !hown_head_vtable ||
        !read_local(universe + HOWN_CAMERA, &camera, 8) || !camera ||
        !read_local(camera + HOWN_CHAIN, &link, 8)) {
        return;
    }
    InterlockedIncrement64(&hown_sweeps);
    unsigned i = 0;
    for (; link && i < HOWN_LINKS; i++) {
        uintptr_t vt = 0;
        unsigned char *owner = NULL, *next = NULL;
        if (!read_local(link, &vt, 8) || !read_local(link + PWCAM_NEXT, &next, 8)) {
            break;
        }
        if (vt == hown_head_vtable && read_local(link + HOWN_OWNER, &owner, 8)) {
            const unsigned k = hown_slot_of(owner);
            if (!hown_lives(owner)) {
                (void)hown_part(link, owner);
                hown_unlink(camera, link);
                InterlockedIncrement64(&hown_dead);
            } else if (k && k != own) {
                hown_unlink(camera, link);
                InterlockedIncrement64(&hown_swept);
            }
        }
        link = next;
    }
    hown_longest(i);
    if (link) {
        InterlockedIncrement64(&hown_cut);
    }
}
/* Before X4's pose of a head, whoever asks and whatever the mode: a head whose controller is gone has none from
 * here on, and X4 sways it with none. X4 reads through the controller unasked; without one it asks first. */
static void hown_pose_guard(void *head) {
    unsigned char *const link = head, *owner = NULL;
    InterlockedIncrement64(&hown_posed);
    if (read_local(link + HOWN_OWNER, &owner, 8) && owner && !hown_lives(owner) && hown_part(link, owner)) {
        InterlockedIncrement64(&hown_gone);
    }
}

/* Only the local Move may reset the external camera to a cockpit. Outside all scopes slot 1
 * lives in the universe, guest players in their own slots. NULL preserves the stock camera. */
static void hown_judge_refresh(void) {
    unsigned char *universe = hown_universe ? *hown_universe : NULL;
    void *own = NULL;
    const unsigned k = hown_own();
    if ((!hown_judge_installed && !hown_blur_installed) || pstk_scope_slot ||
        GetCurrentThreadId() != ui_thread) {
        return;
    }
    if (hown_mode == HOWN_ON) {
        if (k == 1) {
            own = hown_first_player_in(universe);
        } else if (k <= PILOT_SLOTS) {
            own = pslots[k].player;
        }
    }
    hown_judge.own = hown_judge_installed ? own : NULL;
    hown_blur.own = hown_blur_installed ? own : NULL;
}

/* The adopted frame thread runs the stock pass before opening any player scope. */
static int hown_tele_arm(void);
static void hown_frame(void) {
    if (hown_installed) {
        hown_judge_refresh();
        hown_sweep();
        /* After every module's arming: pilot_death pins the whole handler then (before the first tick). */
        if (!hown_tele_site.installed && !hown_tele_site.tried && stats.issued) {
            hown_tele_site.tried = 1;
            (void)hown_tele_arm();
        }
    }
}

/* ---- Install, check, restore ---- */

/* Another module's pin of the two hooked functions sees X4's own bytes; pilot_walk_camera pins one of
 * them, and asks again at a UI reload. 1: answered into *ok. */
static int hown_pin_view(const unsigned char *base, unsigned rva, unsigned size, const char *sha, int *ok) {
    const unsigned char *head = rva == HOWN_MAKE ? hown_make_head : rva == HOWN_DROP ? hown_drop_head : NULL;
    if (!head || !hown_installed || base != pnat_base || size < 5 || size > HOWN_DROP_SIZE + 0x100u) {
        return 0;
    }
    unsigned char copy[HOWN_DROP_SIZE + 0x100u];
    memcpy(copy, X4B(base, rva), size);
    memcpy(copy, head, 5);
    *ok = hash_ok(copy, size, sha);
    return 1;
}
/* The entry's jump to our stub, written by compare-and-swap. */
static int hown_entry(unsigned rva, unsigned stub, const unsigned char head[5], unsigned char patched[5]) {
    const int32_t rel = (int32_t)((intptr_t)(hown_page + stub) - (intptr_t)(X4B(pnat_base, rva) + 5));
    patched[0] = 0xe9;
    memcpy(patched + 1, &rel, 4);
    return pview_cas(rva, head, patched, 5);
}
static void hown_judge_site(unsigned char out[HOWN_JUDGE_SITE_SIZE], int32_t rel) {
    out[0] = HOWN_CALL;
    memcpy(out + 1, &rel, 4);
    out[5] = HOWN_NOP_PREFIX;
    out[6] = HOWN_NOP;
}
/* A failed pin leaves X4's stock camera reset in place. */
static int hown_judge_arm(void) {
    if (hown_judge_installed) {
        return 1;
    }
    if (!hown_judge_pins()) {
        hown_judge_why = "pins";
        return 0;
    }
    if (!hown_judge_target()) {
        hown_judge_why = "call";
        return 0;
    }
    const intptr_t d =
            (intptr_t)(hown_page + HOWN_JUDGE_STUB) - (intptr_t)(X4B(pnat_base, HOWN_JUDGE_SITE) + 5);
    if (d <= INT32_MIN || d >= INT32_MAX) {
        hown_judge_why = "reach";
        return 0;
    }
    const int32_t rel = (int32_t)d;
    hown_judge_site(hown_judge_patched, rel);   /* call stub; nop */
    hown_judge.own = NULL;
    hown_judge.skipped = hown_judge.kept = 0;
    if (!pview_cas(HOWN_JUDGE_SITE, hown_judge_head, hown_judge_patched, HOWN_JUDGE_SITE_SIZE)) {
        hown_judge_why = "site";
        return 0;
    }
    hown_judge_installed = 1;
    hown_judge_why = "-";
    return 1;
}
/* Site i's patch: the call of the stub, then the judge's two-byte nop (0: out of reach). */
static int hown_tele_patch(unsigned i) {
    const intptr_t d =
            (intptr_t)(hown_page + hown_tele_stub(i)) - (intptr_t)(X4B(pnat_base, hown_tele_sites[i]) + 5);
    if (d <= INT32_MIN || d >= INT32_MAX) {
        return 0;
    }
    hown_tele_original(i, hown_tele_site.saved[i]);
    hown_judge_site(hown_tele_site.patched[i], (int32_t)d);
    return 1;
}
/* Why the teleport's sites stay X4's, NULL when every patch is ready. */
static const char *hown_tele_refusal(void) {
    if (hown_tele_site.off) {
        return "off";
    }
    if (!hown_tele_pins(pnat_base)) {
        return "pins";
    }
    if (!hown_tele_target(pnat_base)) {
        return "call";
    }
    for (unsigned i = 0; i < HOWN_TELE_SITES; i++) {
        if (!hown_tele_patch(i)) {
            return "reach";
        }
    }
    return NULL;
}
/* Site i back to X4's bytes, the last first (restore and a refused arming). */
static int hown_tele_unpatch(unsigned i) {
    return pview_cas(hown_tele_sites[i], hown_tele_site.patched[i], hown_tele_site.saved[i],
                     HOWN_TELE_SITE_SIZE);
}
/* The teleport's resets: every site or none; a refusal leaves X4's resets in place (tele_why names it:
 * site, stand, ext, watch, stream, activate: the site that refused). */
static int hown_tele_arm(void) {
    static const char *const refused[HOWN_TELE_SITES] = {"site",  "stand",  "ext",
                                                         "watch", "stream", "activate"};
    if (hown_tele_site.installed) {
        return 1;
    }
    const char *why = hown_tele_refusal();
    hown_tele.skipped = hown_tele.kept = hown_tele.ext_skipped = hown_tele.ext_kept = 0;
    hown_tele.stream_skipped = hown_tele.stream_kept = 0;
    hown_tele.activate_skipped = hown_tele.activate_kept = 0;
    for (unsigned i = 0; !why && i < HOWN_TELE_SITES; i++) {
        if (!pview_cas(hown_tele_sites[i], hown_tele_site.saved[i], hown_tele_site.patched[i],
                       HOWN_TELE_SITE_SIZE)) {
            why = refused[i];
            while (i--) {
                (void)hown_tele_unpatch(i);
            }
        }
    }
    hown_tele_site.installed = !why;
    hown_tele_site.why = why ? why : "-";
    return !why;
}
/* Every site still calls its stub (or none was installed). */
static int hown_tele_intact(void) {
    for (unsigned i = 0; hown_tele_site.installed && i < HOWN_TELE_SITES; i++) {
        if (memcmp(X4B(pnat_base, hown_tele_sites[i]), hown_tele_site.patched[i], HOWN_TELE_SITE_SIZE)) {
            return 0;
        }
    }
    return 1;
}
#else
#include "presentation/render/head_own/rust.h"
#endif
#include "x4/head_own/blur_check.h"
#ifndef X4MP_RUST_HEAD_OWN
/* The blur's site (header, the blur), after the entries: 1 installed. */
static int hown_blur_arm(void) {
    if (hown_blur_installed) {
        return 1;
    }
    if (!hown_blur_image_ok(pnat_base)) {
        return 0;
    }
    const intptr_t d =
            (intptr_t)(hown_page + HOWN_BLUR_STUB) - (intptr_t)(X4B(pnat_base, HOWN_BLUR_SITE) + 5);
    if (d <= INT32_MIN || d >= INT32_MAX) {
        hown_blur_why = "reach";
        return 0;
    }
    const int32_t rel = (int32_t)d;
    hown_blur_patched[0] = HOWN_CALL;
    memcpy(hown_blur_patched + 1, &rel, 4);
    hown_blur.own = NULL;
    hown_blur.skipped = hown_blur.kept = 0;
    if (!pview_cas(HOWN_BLUR_SITE, hown_blur_head, hown_blur_patched, HOWN_BLUR_SITE_SIZE)) {
        hown_blur_why = "cas";
        return 0;
    }
    hown_blur_installed = 1;
    hown_blur_why = "-";
    hown_blur_global = (const float *)(const void *)X4B(pnat_base, HOWN_BLUR_GLOBAL);
    return 1;
}
/* gate.head_own(1) on, (2) observe: before the first tick, on the frame thread. */
static int hown_arm(int mode) {
    DWORD old, ignored;
    hown_tele_site.off = (mode & HOWN_TELE_OFF) != 0;
    mode &= ~HOWN_TELE_OFF;
    if (hown_installed) {
        if (mode == HOWN_ON || mode == HOWN_OBSERVE) {
            hown_mode = mode;
        }
        return hown_mode == mode;
    }
    if (mode != HOWN_ON && mode != HOWN_OBSERVE) {
        hown_why = "mode";
        return 0;
    }
    if (stats.issued || !pnat_base) {
        hown_why = stats.issued ? "late" : "no_image";
        return 0;
    }
    if (!hash_ok(X4B(pnat_base, HOWN_MAKE), HOWN_MAKE_PIN, HOWN_MAKE_SHA) ||
        memcmp(X4B(pnat_base, HOWN_MAKE), hown_make_head, 5) ||
        !hash_ok(X4B(pnat_base, HOWN_DROP), HOWN_DROP_SIZE, HOWN_DROP_SHA) ||
        memcmp(X4B(pnat_base, HOWN_DROP), hown_drop_head, 5) ||
        !hash_ok(X4B(pnat_base, HOWN_UNLINK), HOWN_UNLINK_SIZE, HOWN_UNLINK_SHA)) {
        hown_why = "pins";
        return 0;
    }
    if (!hown_page && !(hown_page = pslot_alloc_page())) {
        hown_why = "page";
        return 0;
    }
    if (!VirtualProtect(hown_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        hown_why = "protect";
        return 0;
    }
    pview_abs_jump(hown_page + HOWN_MAKE_STUB, (void *)hown_make);
    memcpy(hown_page + HOWN_MAKE_TRAMPOLINE, hown_make_head, 5);
    pview_abs_jump(hown_page + HOWN_MAKE_TRAMPOLINE + 5, X4B(pnat_base, HOWN_MAKE) + 5);
    pview_abs_jump(hown_page + HOWN_DROP_STUB, (void *)hown_drop);
    (void)hown_judge_write(hown_page + HOWN_JUDGE_STUB, &hown_judge);
    (void)hown_blur_write(hown_page + HOWN_BLUR_STUB, &hown_blur, X4B(pnat_base, HOWN_BLUR_PAST));
    (void)hown_tele_write(hown_page + HOWN_TELE_STUB, &hown_judge, &hown_tele,
                          X4B(pnat_base, HOWN_JUDGE_RESET));
    for (unsigned k = 0; k < HOWN_EXT_LOADS; k++) {
        (void)hown_ext_write(hown_page + hown_tele_stub(k + HOWN_TELE_CALLS), k, &hown_judge,
                             &hown_tele.ext_skipped);
    }
    (void)hown_stream_write(hown_page + HOWN_STREAM_STUB, &hown_judge, &hown_tele.stream_skipped);
    (void)hown_stream_write(hown_page + HOWN_ACTIVATE_STUB, &hown_judge, &hown_tele.activate_skipped);
    if (!VirtualProtect(hown_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        hown_why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), hown_page, PVIEW_PAGE);
    hown_make_original = (hown_make_fn)(void *)(hown_page + HOWN_MAKE_TRAMPOLINE);
    hown_unlink = (hown_unlink_fn)(void *)(X4B(pnat_base, HOWN_UNLINK));
    hown_universe = (unsigned char *const volatile *)(void *)(X4B(pnat_base, VPL_UNIVERSE));
    hown_head_vtable = (uintptr_t)(X4B(pnat_base, PWCAM_HEAD_VTABLE));
    hown_controller_vtable = (uintptr_t)(X4B(pnat_base, HOWN_CONTROLLER_VTABLE));
    hown_mode = mode;
    if (!hown_entry(HOWN_MAKE, HOWN_MAKE_STUB, hown_make_head, hown_make_patched)) {
        hown_mode = HOWN_OFF;
        hown_why = "make_entry";
        return 0;
    }
    if (!hown_entry(HOWN_DROP, HOWN_DROP_STUB, hown_drop_head, hown_drop_patched)) {
        pview_cas(HOWN_MAKE, hown_make_patched, hown_make_head, 5);
        hown_mode = HOWN_OFF;
        hown_why = "drop_entry";
        return 0;
    }
    hown_installed = 1;
    hown_why = "-";
    (void)hown_judge_arm();
    (void)hown_blur_arm();
    hown_tele_site.tried = 0; /* the teleport's sites at the first tick (hown_frame) */
    return 1;
}
/* Every gate tick: both entries and any installed Move sites still jump to us (0: lost, stop 263). */
static int hown_intact(void) {
    return !hown_installed || (!memcmp(X4B(pnat_base, HOWN_MAKE), hown_make_patched, 5) &&
                               !memcmp(X4B(pnat_base, HOWN_DROP), hown_drop_patched, 5) &&
                               (!hown_judge_installed || !memcmp(X4B(pnat_base, HOWN_JUDGE_SITE),
                                                                 hown_judge_patched, HOWN_JUDGE_SITE_SIZE)) &&
                               (!hown_blur_installed || !memcmp(X4B(pnat_base, HOWN_BLUR_SITE),
                                                                hown_blur_patched, HOWN_BLUR_SITE_SIZE)) &&
                               hown_tele_intact());
}
static void hown_restore(void) {
    hown_judge.own = NULL;
    hown_blur.own = NULL;
    if (hown_blur_installed &&
        pview_cas(HOWN_BLUR_SITE, hown_blur_patched, hown_blur_head, HOWN_BLUR_SITE_SIZE)) {
        hown_blur_installed = 0;
        hown_blur_global = NULL;
    }
    if (hown_judge_installed &&
        pview_cas(HOWN_JUDGE_SITE, hown_judge_patched, hown_judge_head, HOWN_JUDGE_SITE_SIZE)) {
        hown_judge_installed = 0;
    }
    unsigned back = hown_tele_site.installed ? HOWN_TELE_SITES : 0;
    while (back && hown_tele_unpatch(back - 1)) {
        back--;
    }
    if (hown_tele_site.installed && !back) {
        hown_tele_site.installed = 0;
    }
    hown_tele_site.tried = 0;
    if (hown_installed && !hown_judge_installed && !hown_blur_installed && !hown_tele_site.installed &&
        pview_cas(HOWN_DROP, hown_drop_patched, hown_drop_head, 5) &&
        pview_cas(HOWN_MAKE, hown_make_patched, hown_make_head, 5)) {
        hown_installed = 0;
    }
    hown_mode = HOWN_OFF;
}

/* ---- Status ---- */

/* The camera's head links now, read only on the frame thread: their slots into out.
 * Like "1+2"; "0" none, "?" not a player's. 1 when one of them is another slot's, counted as foreign. */
static int hown_heads_now(char *out, size_t capacity) {
    unsigned char *universe = hown_universe ? *hown_universe : NULL, *camera = NULL, *link = NULL;
    size_t n = 0;
    int foreign = 0;
    const unsigned own = hown_own();
    if (capacity) {
        out[0] = 0;
    }
    if (!universe || !hown_head_vtable || !read_local(universe + HOWN_CAMERA, &camera, 8) || !camera ||
        !read_local(camera + HOWN_CHAIN, &link, 8)) {
        snprintf(out, capacity, "-");
        return 0;
    }
    unsigned i = 0;
    for (; link && i < HOWN_LINKS; i++) {
        uintptr_t vt = 0;
        unsigned char *owner = NULL;
        if (!read_local(link, &vt, 8)) {
            break;
        }
        if (vt == hown_head_vtable) {
            const unsigned k = read_local(link + HOWN_OWNER, &owner, 8) ? hown_slot_of(owner) : 0;
            if (k && k != own) {
                foreign = 1;
            }
            if (n + 4 < capacity) {
                n += (size_t)snprintf(out + n, capacity - n, "%s%c", n ? "+" : "",
                                      k ? (char)('0' + (k % 10)) : '?');
            }
        }
        if (!read_local(link + PWCAM_NEXT, &link, 8)) {
            break;
        }
    }
    hown_longest(i);
    if (!n) {
        snprintf(out, capacity, "0");
    }
    return foreign;
}
/* The HEAD_OWN row. */
static int hown_status(char *out, size_t capacity) {
    char heads[40];
    if (hown_heads_now(heads, sizeof(heads))) {
        InterlockedIncrement64(&hown_foreign);
    }
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", hown_installed);
    status_int(&row, "on", hown_mode != HOWN_OFF);
    status_text(&row, "mode", hown_mode == HOWN_ON ? "on" : hown_mode == HOWN_OBSERVE ? "observe" : "off");
    status_i64(&row, "asked", hown_asked);
    status_i64(&row, "made", hown_made);
    status_i64(&row, "skipped", hown_skipped);
    status_i64(&row, "dropped", hown_dropped);
    status_i64(&row, "kept", hown_kept);
    status_i64(&row, "plain", hown_plain);
    status_i64(&row, "swept", hown_swept);
    status_i64(&row, "dice", hown_dice);
    status_text(&row, "head", heads);
    status_i64(&row, "foreign", hown_foreign);
    status_uint(&row, "own", hown_own());
    status_text(&row, "why", hown_why);
    status_int(&row, "judge", hown_judge_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_judge.skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_judge.kept);
    status_text(&row, "judge_why", hown_judge_why);
    status_int(&row, "blur", hown_blur_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_blur.skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_blur.kept);
    status_text(&row, "blur_why", hown_blur_why);
    status_int(&row, "tele", hown_tele_site.installed);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_tele.skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_tele.kept);
    status_text(&row, "tele_why", hown_tele_site.why);
    status_i64(&row, "ext", hown_tele.ext_skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_tele.ext_kept);
    status_i64(&row, "stream", hown_tele.stream_skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_tele.stream_kept);
    status_i64(&row, "activate", hown_tele.activate_skipped);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_tele.activate_kept);
    float blur_now = 0;
    if (hown_blur_read(&blur_now)) {
        status_fixed(&row, "blur_now", (double)blur_now, 3);
    } else {
        status_text(&row, "blur_now", "-");
    }
    status_i64(&row, "sweeps", hown_sweeps);
    status_i64(&row, "links", hown_links);
    status_i64(&row, "cut", hown_cut);
    status_i64(&row, "dead", hown_dead);
    status_i64(&row, "pose", hown_posed);
    status_append_text(&row, "/");
    status_append_i64(&row, hown_gone);
    return status_end(&row);
}
#endif
