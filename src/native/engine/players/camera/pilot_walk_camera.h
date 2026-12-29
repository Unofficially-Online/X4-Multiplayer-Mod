/* Walk camera: client k's camera hangs on its own walking or seated player's eye, not on slot 1's chain.
 * X4's camera keeps slot 1's chain of movement controllers (seat anchor, head, shakes), which moved client
 * k's world-space UI off the eye: too large, or turning. In the scope the chain comes off or starts after
 * the head link, and goes back at the exit.
 * Turn on: native_gate_pilot_present_walk_camera and _seat_camera (both on by default).
 * Limits: presentation only, this client only; client k's own shots make no shake on its camera yet.
 * History: docs/native/history/pilot_walk_camera.md */

#ifndef X4MP_RUST_PILOT_WALK_CAMERA /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4's player camera keeps a chain of movement controllers: a seated player's UI anchor and head links,
 * and one link per effect's shake. A walking player has none. On client k X4's player is slot 1's, so the
 * camera keeps slot 1's chain. In the scope the chain's first link is swapped at the entry and back at the
 * exit: a walking slot gets no chain, a seated slot the chain after its head link, and a chain with shakes
 * or over PWCAM_LINKS links comes off whole. No link is written or freed. At the exit the finished shakes
 * are aged out, as X4's render would have done. */

/* Entry points.
 *   pwcam_pins()              gate.pilot_present_walk_camera(on) and _seat_camera(on) in
 *                             players/slots/pilot_present/pilot_present_lua.h: the probe, before
 *                             gate.pilot_present
 *   pwcam_enter(camera, s)    players/slots/pilot_present.h pres_enter, frame thread, after the eye's pose
 *   pwcam_leave()             pres_leave, frame thread, at the scope's exit; ages the shakes
 *   pwcam_reset()             pilot_present's arming
 *   pwcam_status(out, size)   pilot_present: a fragment of the PILOT_INPUTS present row */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_present_walk_camera   on by default: a walking slot's camera without slot 1's chain
 *   native_gate_pilot_present_seat_camera   on by default: a seated slot's camera without the head link
 *   Stop reason: none; a chain that is not ours at the exit is counted (lost) and stays X4's.
 *   Status: pwcam_status, a fragment of the present row; tools parse its keys. */

#include "players/camera/pilot_walk_camera/types.h" /* X4's camera chain, the pins */

/* ---- State ---- */

/* Switches, set by the Lua arming on the UI thread: armed on a client of slot 2..N, and asked. */
static int pwcam_on, pwcam_asked;
static int pwcam_seat_on, pwcam_seat_asked;
static unsigned char *pwcam_vtables[3]; /* the image's vtables (UI anchor, head, shake), or a test's */
/* The open scope (frame thread): the camera, X4's chain, what the scope put there. */
static unsigned char *pwcam_camera, *pwcam_saved, *pwcam_put;
static int pwcam_open;
static unsigned pwcam_other_vtable; /* the last unknown link's vtable, for the status */
/* Counters of the status (frame thread, interlocked). */
static volatile LONG64 pwcam_scopes, pwcam_other, pwcam_lost, pwcam_seat_scopes, pwcam_seat_whole,
        pwcam_seat_shake, pwcam_long;
typedef unsigned char (*pwcam_finished_fn)(void *link);
static pwcam_detach_fn pwcam_detach; /* X4's link detach, or a test's; NULL: no ageing */
static int pwcam_age_stopped; /* after a fault in it */
static volatile LONG64 pwcam_aged, pwcam_age_faults;

/* ---- Pins ---- */

/* The pins and the vtables' slots as X4 has them; 1 = usable. fpc_base patches one pinned function, so its
 * pin hash sees X4's own bytes there. */
static int fpcb_pin_hash(const unsigned char *base, unsigned rva, unsigned size,
                         const char *sha); /* players/camera/fpc_base.h */
/* Patched GetOffset applies a local pose even with an empty chain. Hold the identity pose
 * for this scope, preserving each fourth word and any row the camera updates meanwhile. */
static int pwcam_foreign;
static unsigned char *pwcam_hold_camera;
static int pwcam_hold_open;
static float pwcam_hold_saved[16], pwcam_hold_put[16];
static volatile LONG64 pwcam_holds, pwcam_hold_lost;
static int pwcam_cas16(unsigned char *p, const float expected[4], const float value[4]) {
    unsigned __int128 e, v;
    memcpy(&e, expected, 16);
    memcpy(&v, value, 16);
    return __sync_val_compare_and_swap((unsigned __int128 *)p, e, v) == e;
}
static void pwcam_hold_enter(unsigned char *camera) {
    pwcam_hold_open = 0;
    if (!foreign_patch_active(FOREIGN_GETOFFSET)) {
        return;
    }
    pwcam_foreign = 1;
    unsigned char *at = camera + PWCAM_LOCAL;
    if (((uintptr_t)at & 15) || !x4_camera_read_offset_at(camera, pwcam_hold_saved, 64)) {
        return;
    }
    memcpy(pwcam_hold_put, pwcam_hold_saved, 64);
    for (unsigned i = 0; i < 3; i++) {
        pwcam_hold_put[i] = 0.0f; /* position 0 (w kept) */
    }
    for (unsigned r = 0; r < 3; r++) {
        for (unsigned c = 0; c < 3; c++) {
            pwcam_hold_put[4 + 4 * r + c] = r == c ? 1.0f : 0.0f; /* unit rows (w kept) */
        }
    }
    for (unsigned i = 0; i < 4; i++) {
        if (!pwcam_cas16(at + 16 * i, pwcam_hold_saved + 4 * i, pwcam_hold_put + 4 * i)) {
            while (i--) {
                pwcam_cas16(at + 16 * i, pwcam_hold_put + 4 * i, pwcam_hold_saved + 4 * i);
            }
            return;
        }
    }
    pwcam_hold_camera = camera;
    pwcam_hold_open = 1;
    InterlockedIncrement64(&pwcam_holds);
}
static void pwcam_hold_leave(void) {
    if (!pwcam_hold_open) {
        return;
    }
    pwcam_hold_open = 0;
    unsigned char *at = pwcam_hold_camera + PWCAM_LOCAL;
    int lost = 0;
    for (unsigned i = 0; i < 4; i++) {
        if (!pwcam_cas16(at + 16 * i, pwcam_hold_put + 4 * i, pwcam_hold_saved + 4 * i)) {
            lost = 1;
        }
    }
    if (lost) {
        InterlockedIncrement64(&pwcam_hold_lost);
    }
}
static int pwcam_pins(void) {
    pwcam_foreign = foreign_patch_active(FOREIGN_GETOFFSET);
    for (unsigned i = 0; i < PWCAM_PIN_COUNT; i++) {
        if (!fpcb_pin_hash(image, pwcam_pin_table[i].rva, pwcam_pin_table[i].size, pwcam_pin_table[i].sha)) {
            pin_failed_rva = pwcam_pin_table[i].rva;
            return 0;
        }
    }
    void *const *a = (void *const *)(X4P(PWCAM_UIANCHOR_VTABLE)),
                *const *h = (void *const *)(X4P(PWCAM_HEAD_VTABLE)),
                *const *k = (void *const *)(X4P(PWCAM_SHAKE_VTABLE));
    if (a[PWCAM_ISA_SLOT] != (void *)(X4P(0x6f7d90u)) || h[PWCAM_ISA_SLOT] != (void *)(X4P(0x9778e0u)) ||
        k[PWCAM_ISA_SLOT] != (void *)(X4P(PWCAM_SHAKE_ISA)) ||
        a[PWCAM_POSE_SLOT] != (void *)(X4P(PWCAM_POSE_FN)) ||
        h[PWCAM_POSE_SLOT] != (void *)(X4P(PWCAM_POSE_FN)) ||
        k[PWCAM_POSE_SLOT] != (void *)(X4P(PWCAM_POSE_FN))) {
        pin_failed_rva = PWCAM_UIANCHOR_VTABLE;
        return 0;
    }
    static const unsigned char never[] = {0x32, 0xc0, 0xc3};
    if (a[PWCAM_FINISHED_SLOT] != (void *)(X4P(PWCAM_NEVER)) ||
        h[PWCAM_FINISHED_SLOT] != (void *)(X4P(PWCAM_NEVER)) ||
        k[PWCAM_FINISHED_SLOT] != (void *)(X4P(PWCAM_SHAKE_FINISHED)) ||
        memcmp(X4P(PWCAM_NEVER), never, sizeof(never))) {
        pin_failed_rva = PWCAM_SHAKE_VTABLE;
        return 0;
    }
    pwcam_detach = (pwcam_detach_fn)(void *)(X4P(PWCAM_DETACH));
    pwcam_vtables[0] = X4P(PWCAM_UIANCHOR_VTABLE);
    pwcam_vtables[1] = X4P(PWCAM_HEAD_VTABLE);
    pwcam_vtables[2] = X4P(PWCAM_SHAKE_VTABLE);
    return 1;
}

/* ---- Reading the chain ---- */

/* 1 when every link is a UI anchor, head or shake link; else 0, with the first other vtable in *other.
 * *shake: a shaking link is on it. *longer: more than PWCAM_LINKS links (or a loop), all of those classes. */
static int pwcam_seated_chain(unsigned char *head, const void **other, int *shake, int *longer) {
    unsigned char *link = head;
    *shake = 0;
    *longer = 0;
    for (unsigned n = 0; link && n < PWCAM_LINKS; n++) {
        void *vt = NULL;
        if (!read_local(link, &vt, 8) || (vt != pwcam_vtables[0] && vt != pwcam_vtables[1] &&
                                          (!pwcam_vtables[2] || vt != pwcam_vtables[2]))) {
            *other = vt;
            return 0;
        }
        if (pwcam_vtables[2] && vt == pwcam_vtables[2]) {
            *shake = 1;
        }
        if (!read_local(link + PWCAM_NEXT, &link, 8)) {
            *other = NULL;
            return 0;
        }
    }
    if (link) {
        *longer = 1; /* on client k a long chain comes off whole: its shakes would land on the UI */
    }
    return 1;
}
/* The head link's place on the chain: 0 the first, 1.. later, -1 none. */
static int pwcam_head_at(unsigned char *head) {
    unsigned char *link = head, *next = NULL;
    for (int n = 0; link && n < (int)PWCAM_LINKS; n++) {
        void *vt = NULL;
        if (!read_local(link, &vt, 8) || !read_local(link + PWCAM_NEXT, &next, 8)) {
            return -1;
        }
        if (vt == pwcam_vtables[1]) {
            return n;
        }
        link = next;
    }
    return -1;
}

/* ---- Scope entry ---- */

/* In pres_enter, with the eye's pose in place: a walking slot's camera without slot 1's chain, a seated
 * slot's without the head link. */
static void pwcam_enter(unsigned char *camera, const void *slot) {
    const pslot_slot *s = slot; /* pilot_slots' record: read only for its walking flag */
    pwcam_open = 0;
    const int walk = pwcam_on && s->walking && peye_walk_fpc, seat = !walk && pwcam_seat_on && peye_seat_mode;
    if (!camera || !peye_published || !(walk || seat)) {
        return;
    }
    unsigned char *head = *(unsigned char *volatile *)(camera + PWCAM_CHAIN), *put = NULL;
    const void *other = NULL;
    int shake = 0, longer = 0;
    if (!head) {
        return; /* nothing to take off */
    }
    if (!pwcam_seated_chain(head, &other, &shake, &longer)) {
        InterlockedIncrement64(&pwcam_other);
        pwcam_other_vtable = other && image && (const unsigned char *)other >= image
                                     ? (unsigned)(X4R((const unsigned char *)other))
                                     : 0;
        return;
    }
    const int whole = shake || longer; /* a shake or a long chain on a seated chain: the whole chain off */
    const int at = seat && !whole ? pwcam_head_at(head) : 0;
    if (at < 0) {
        return; /* seated without a head link or a shake: no head movement to keep off the UI */
    }
    if (seat && !whole && !at && !read_local(head + PWCAM_NEXT, &put, 8)) {
        return; /* the head first: the chain from its next link */
    }
    if (InterlockedCompareExchangePointer((void *volatile *)(camera + PWCAM_CHAIN), put, head) != head) {
        return;
    }
    pwcam_camera = camera;
    pwcam_saved = head;
    pwcam_put = put;
    pwcam_open = 1;
    if (!put) {
        pwcam_hold_enter(camera);
    }
    InterlockedIncrement64(longer  ? &pwcam_long
                           : !seat ? &pwcam_scopes
                           : shake ? &pwcam_seat_shake
                           : at    ? &pwcam_seat_whole
                                   : &pwcam_seat_scopes);
}

/* ---- Ageing the shakes ---- */

/* With X4's chain back: what the camera's render does first, for the shaking links: a finished one off.
 * A fault stops the ageing for the session. */
static void pwcam_age(unsigned char *camera) {
    if (!pwcam_detach || pwcam_age_stopped || !pwcam_vtables[2]) {
        return;
    }
    __try {
        unsigned char *link = *(unsigned char *volatile *)(camera + PWCAM_CHAIN);
        for (unsigned n = 0; link && n < PWCAM_AGE_LINKS; n++) {
            void *const *vt = NULL;
            unsigned char *next = NULL;
            if (!read_local(link, &vt, 8) || !read_local(link + PWCAM_NEXT, &next, 8)) {
                return;
            }
            if ((const void *)vt == pwcam_vtables[2] && ((pwcam_finished_fn)vt[PWCAM_FINISHED_SLOT])(link)) {
                unsigned char *volatile *at = (unsigned char *volatile *)(camera + PWCAM_CHAIN);
                for (unsigned m = 0; *at && *at != link && m < PWCAM_AGE_LINKS; m++) {
                    at = (unsigned char *volatile *)(*at + PWCAM_NEXT);
                }
                if (*at != link) {
                    return; /* not on the chain any more */
                }
                *at = (unsigned char *)pwcam_detach(link,
                                                    1); /* as the render: the next link where this one was */
                InterlockedIncrement64(&pwcam_aged);
                link = *at;
                continue;
            }
            link = next;
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        pwcam_age_stopped = 1;
        InterlockedIncrement64(&pwcam_age_faults);
    }
}

/* ---- Scope exit ---- */

/* In pres_leave: slot 1's chain back where X4 keeps it. A value X4 wrote in the scope stays: lost. */
static void pwcam_leave(void) {
    if (!pwcam_open) {
        return;
    }
    pwcam_open = 0;
    pwcam_hold_leave();
    if (InterlockedCompareExchangePointer((void *volatile *)(pwcam_camera + PWCAM_CHAIN), pwcam_saved,
                                          pwcam_put) != pwcam_put) {
        InterlockedIncrement64(&pwcam_lost);
        return;
    }
    pwcam_age(pwcam_camera); /* the render ran without the chain: its shakes' age now */
}

/* ---- Reset and status ---- */

static void pwcam_reset(void) {
    pwcam_open = 0;
    pwcam_hold_open = pwcam_foreign = 0;
    pwcam_hold_camera = NULL;
    pwcam_holds = pwcam_hold_lost = 0;
    pwcam_camera = pwcam_saved = pwcam_put = NULL;
    pwcam_scopes = pwcam_other = pwcam_lost = pwcam_seat_scopes = pwcam_seat_whole = pwcam_seat_shake =
            pwcam_long = 0;
    pwcam_other_vtable = 0;
    pwcam_aged = pwcam_age_faults = 0;
    pwcam_age_stopped = 0;
}
static int pwcam_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_key(&row, "walk_cam");
    status_append_int(&row, pwcam_on);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_scopes);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_other);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_lost);
    if (pwcam_other_vtable) {
        status_append_text(&row, "/");
        status_append_hex(&row, pwcam_other_vtable);
    }
    status_key(&row, "seat_cam");
    status_append_int(&row, pwcam_seat_on);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_seat_scopes);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_seat_whole);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_seat_shake);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_long);
    status_key(&row, "cam_aged");
    status_append_i64(&row, pwcam_aged);
    status_append_text(&row, "/");
    status_append_i64(&row, pwcam_age_faults);
    if (pwcam_foreign) {
        status_append_text(&row, " cam_foreign=X4_VR:GetOffset/");
        status_append_i64(&row, pwcam_holds);
        status_append_text(&row, "/");
        status_append_i64(&row, pwcam_hold_lost);
    }
    return status_end(&row);
}

/* ---- The shake in the seat and between two steps: Rust only (own_shake::seat, own_shake::between) ---- */

static __attribute__((unused)) void pwcam_seat_refilled(unsigned char *camera) {
    (void)camera;
}
static __attribute__((unused)) int pwcam_seat_moved(unsigned char *link, unsigned char *out) {
    (void)link;
    (void)out;
    return 0;
}
static __attribute__((unused)) int pwcam_shake_sampled(void) {
    return 0;
}
static __attribute__((unused)) void pwcam_shake_off(unsigned char *eye) {
    (void)eye;
}
static __attribute__((unused)) void pwcam_shake_on(unsigned char *eye, double s) {
    (void)eye;
    (void)s;
}
static __attribute__((unused)) void pwcam_shake_row(unsigned char *row, double s) {
    (void)row;
    (void)s;
}
static __attribute__((unused)) void pwcam_shake_drawn(unsigned char *row) {
    (void)row;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/camera/pilot_walk_camera/rust_check.h"
#endif
#else
#include "players/camera/pilot_walk_camera/rust.h"
#endif
