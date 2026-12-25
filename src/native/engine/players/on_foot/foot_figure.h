/* Foot figure: a client neither draws its own player's stand-in figure nor points at it with its crosshair.
 * The figures are simulation objects: every PC has every player's, its own too, just behind that player.
 * Only this client's drawing and picking change: its own figure's body is not queued, its picks pass it.
 * Turn on: with native_gate_foot_avatars (on by default); armed when the cue has made the own figure.
 * Limits: presentation only, this client only. A refused arming installs nothing (FOOT_FIGURE_REFUSED).
 * History: docs/native/history/foot_figure.md */

#ifndef X4MP_RUST_FOOT_FIGURE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Drawing: X4's NPC draw entry points at ffig_draw, which marks the thread while this client's own figure is
 * drawn; the entry's call that queues the body points at ffig_body, which queues nothing on a marked thread.
 * Picking: each of the four stores of the pick's exclude argument jumps to a stub on the module's near page.
 * The stub makes X4's store; when X4 excluded nothing, it excludes this client's own figure (ffig_pick_cell).
 * Nothing of the simulation is read or written. */

/* Entry points (Lua methods in players/on_foot/lua/foot_figure_lua.h; other callers named).
 *   ffig_own(id)              gate.foot_figure_own(id): the probe, once the own figure exists
 *   ffig_pick_refresh()       players/slots/pilot_present.h pres_pick_call: frame thread, before X4's picks
 *   ffig_draw, ffig_body      called by X4: the NPC vtable's draw slot and the body call in it, render thread
 *   ffig_restore()            core/gate.c, at the stop
 *   ffig_status(out, size)    gate.foot_figure_status() */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_foot_avatars   on by default: the probe arms this module for the own figure
 *   Stop reason: none. A refused arming answers 0 with why=reason@rva; the probe logs FOOT_FIGURE_REFUSED.
 *   Status: ffig_status, one row; tools parse its keys. */

#include "players/on_foot/foot_figure/types.h"

/* ---- X4 code we hook: the draw ---- */

/* The draw's state: X4's functions and the patch (UI thread at arming and restore). */
static ffig_draw_fn ffig_native; /* the image's, a test's */
static ffig_body_fn ffig_body_native;
/* The own figure's ID (UI thread writes, frame thread reads) and the bodies left out (render thread). */
static volatile LONG64 ffig_own_id, ffig_skips;
static int ffig_installed;
static unsigned char ffig_site_patched[5];
#include "players/on_foot/foot_figure/c_shared.h" /* ffig_hiding, ffig_pick_sites (tests read them) */

/* ---- X4 code we hook: the crosshair's picks ---- */

/* The picks' patches (UI thread at arming and restore). */
static unsigned char *ffig_page; /* its own near page */
static unsigned char ffig_pick_store[FFIG_PICK_SITES][5], ffig_pick_patched[FFIG_PICK_SITES][5];
static int ffig_picks_installed;
static unsigned char
        *volatile ffig_pick_cell; /* the own figure the stubs name (NULL: none), refreshed before each pick */
static const char *ffig_why = "-"; /* why the last arming was refused (status why=), and where */
static unsigned ffig_why_rva;
static int (*ffig_cas)(unsigned rva, const unsigned char *expected, const unsigned char *value,
                       unsigned n); /* NULL: pview_cas (tests) */
static int ffig_refuse(const char *why, unsigned rva) {
    ffig_why = why;
    ffig_why_rva = rva;
    return 0;
}
static int ffig_patch(unsigned rva, const unsigned char *expected, const unsigned char *value) {
    return ffig_cas ? ffig_cas(rva, expected, value, 5) : pview_cas(rva, expected, value, 5);
}
/* Counters of the status: the stubs (X4's frame thread) and the refresh (frame thread), interlocked. */
static volatile LONG64 ffig_pick_named, ffig_pick_kept, ffig_pick_refreshes;
static unsigned char *
rshot_live(uint64_t id); /* presentation/render/render_shots.h: the registry's object of an ID */
static unsigned char *(*ffig_lookup)(uint64_t id); /* NULL: rshot_live (tests set their own) */

/* ---- The own figure ---- */

/* This client's own figure as a live U::NPC with that ID, else NULL. */
static unsigned char *ffig_own_component(void) {
    const uint64_t id = (uint64_t)InterlockedCompareExchange64(&ffig_own_id, 0, 0);
    if (!id) {
        return NULL;
    }
    unsigned char *c = ffig_lookup ? ffig_lookup(id) : rshot_live(id);
    void *vt = NULL;
    uint64_t check = 0;
    return c && sample_read(c, &vt, 8) && vt == (void *)(X4P(FFIG_NPC_VTABLE)) &&
                           sample_read(c + 8, &check, 8) && check == id
                   ? c
                   : NULL;
}
/* Before X4's picks run, on the frame thread that runs them: the cell the stubs read, the own figure if it is
 * alive now. The figure can only go in the simulation, never during the pick. */
static void ffig_pick_refresh(void) {
    if (!ffig_picks_installed) {
        return;
    }
    ffig_pick_cell = ffig_own_component();
    InterlockedIncrement64(&ffig_pick_refreshes);
}

/* ---- Picking: the stub ---- */

static int ffig_pick_pinned(void) {
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        if (!hash_ok(X4P(ffig_pick_sites[i].call) - 0x38u, 0x3du, ffig_pick_sites[i].sha)) {
            return ffig_refuse("pick_pin", ffig_pick_sites[i].call);
        }
    }
    return 1;
}
/* The form of X4's store at a site: mov [rsp+0x48],reg (REX.W, R for r8..r15), inside one 16-byte block. */
static int ffig_store_form(unsigned at, const unsigned char s[5]) {
    return ((at + 4u) & ~15u) == (at & ~15u) && (s[0] & ~4u) == 0x48 && s[1] == 0x89 &&
           (s[2] & 0xc7u) == 0x44 && s[3] == 0x24 && s[4] == 0x48;
}
/* One site's stub: X4's store of the exclude; when it stored nothing and the cell holds the figure,
 * the figure in its place and the descendants flag cleared; back after the store. r9 and the flags are
 * free there. No call, no stack: the stub runs in X4's frame. */
static unsigned ffig_stub_write(unsigned char *p, const unsigned char store[5], const unsigned char *back) {
    const unsigned reg = (store[2] >> 3) & 7u, ext = (store[0] & 4u) ? 1u : 0u;
    unsigned n = 0;
    uint64_t a;
    memcpy(p + n, store, 5);
    n += 5;
    p[n++] = (unsigned char)(0x48u | (ext ? 5u : 0u));
    p[n++] = 0x85;
    p[n++] = (unsigned char)(0xc0u | (reg << 3) | reg); /* test reg,reg */
    p[n++] = 0x75;
    unsigned char *kept = p + n++; /* jnz: X4 excluded something */
    const unsigned kept_from = n;
    p[n++] = 0x49;
    p[n++] = 0xb9;
    a = (uint64_t)(uintptr_t)&ffig_pick_cell;
    memcpy(p + n, &a, 8);
    n += 8; /* mov r9,&cell */
    p[n++] = 0x4d;
    p[n++] = 0x8b;
    p[n++] = 0x09; /* mov r9,[r9] */
    p[n++] = 0x4d;
    p[n++] = 0x85;
    p[n++] = 0xc9; /* test r9,r9 */
    p[n++] = 0x74;
    unsigned char *none = p + n++; /* jz: no figure */
    const unsigned none_from = n;
    p[n++] = 0x4c;
    p[n++] = 0x89;
    p[n++] = 0x4c;
    p[n++] = 0x24;
    p[n++] = 0x48; /* mov [rsp+0x48],r9 */
    p[n++] = 0xc6;
    p[n++] = 0x44;
    p[n++] = 0x24;
    p[n++] = 0x50;
    p[n++] = 0x00; /* mov byte [rsp+0x50],0 */
    p[n++] = 0x49;
    p[n++] = 0xb9;
    a = (uint64_t)(uintptr_t)&ffig_pick_named;
    memcpy(p + n, &a, 8);
    n += 8;
    p[n++] = 0xf0;
    p[n++] = 0x49;
    p[n++] = 0xff;
    p[n++] = 0x01; /* lock inc qword [r9] */
    n += pview_abs_jump(p + n, back);
    *none = (unsigned char)(n - none_from);
    n += pview_abs_jump(p + n, back);
    *kept = (unsigned char)(n - kept_from);
    p[n++] = 0x49;
    p[n++] = 0xb9;
    a = (uint64_t)(uintptr_t)&ffig_pick_kept;
    memcpy(p + n, &a, 8);
    n += 8;
    p[n++] = 0xf0;
    p[n++] = 0x49;
    p[n++] = 0xff;
    p[n++] = 0x01;
    n += pview_abs_jump(p + n, back);
    return n;
}

/* ---- Installing the picks' stubs ---- */

/* All four or none, and never silently: a refusal names its reason and the site (ffig_why, status
 * why=reason@rva), and the arming (ffig_own) is refused with it. */
static int ffig_picks_install(void) {
    if (ffig_picks_installed) {
        return 1;
    }
    if (!pnat_base) {
        return ffig_refuse("pick_base", 0);
    }
    if (!ffig_pick_pinned()) {
        return 0;
    }
    if (!ffig_page && !(ffig_page = pslot_alloc_page())) {
        return ffig_refuse("pick_page", 0);
    }
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        memcpy(ffig_pick_store[i], X4B(pnat_base, ffig_pick_sites[i].store), 5);
        if (!ffig_store_form(ffig_pick_sites[i].store, ffig_pick_store[i])) {
            return ffig_refuse("pick_store_form", ffig_pick_sites[i].store);
        }
    }
    DWORD old, ignored;
    if (!VirtualProtect(ffig_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return ffig_refuse("pick_page_protect", 0);
    }
    memset(ffig_page, 0xcc, FFIG_PICK_SITES * FFIG_PICK_STUB);
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        (void)ffig_stub_write(ffig_page + FFIG_PICK_STUB * i, ffig_pick_store[i],
                              X4B(pnat_base, ffig_pick_sites[i].store) + 5);
    }
    if (!VirtualProtect(ffig_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return ffig_refuse("pick_page_protect", 0);
    }
    FlushInstructionCache(GetCurrentProcess(), ffig_page, PVIEW_PAGE);
    ffig_pick_cell = ffig_own_component();
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        const unsigned at = ffig_pick_sites[i].store;
        const int32_t rel =
                (int32_t)((intptr_t)(ffig_page + FFIG_PICK_STUB * i) - (intptr_t)(X4B(pnat_base, at) + 5));
        ffig_pick_patched[i][0] = 0xe9;
        memcpy(ffig_pick_patched[i] + 1, &rel, 4);
        if (!ffig_patch(at, ffig_pick_store[i], ffig_pick_patched[i])) {
            int back = 1;
            while (i-- > 0) {
                back &= ffig_patch(ffig_pick_sites[i].store, ffig_pick_patched[i], ffig_pick_store[i]);
            }
            ffig_pick_cell = NULL;
            return ffig_refuse(back ? "pick_cas" : "pick_cas_unrolled", at);
        }
    }
    ffig_picks_installed = 1;
    return 1;
}
static int ffig_picks_uninstall(void) {
    if (!ffig_picks_installed) {
        return 1;
    }
    int all = 1;
    for (unsigned i = 0; i < FFIG_PICK_SITES; i++) {
        all &= ffig_patch(ffig_pick_sites[i].store, ffig_pick_patched[i], ffig_pick_store[i]);
    }
    if (all) {
        ffig_picks_installed = 0;
        ffig_pick_cell = NULL;
    }
    return all;
}

/* ---- Drawing: the body left out ---- */

/* X4's NPC draw entry: the thread is marked while this client's own figure is drawn. */
static void ffig_draw(void *self, void *view, unsigned char a, float b, uint32_t c, void *d) {
    const uint64_t own = (uint64_t)InterlockedCompareExchange64(&ffig_own_id, 0, 0);
    uint64_t id = 0;
    const int mine = own && self && read_local((unsigned char *)self + 8, &id, 8) && id == own;
    const int was = ffig_hiding;
    if (mine) {
        ffig_hiding = 1;
    }
    ffig_native(self, view, a, b, c, d);
    ffig_hiding = was;
}
/* The body's queueing, as the NPC routine calls it (the fourth argument is a float in xmm3, the rest as passed). */
static void ffig_body(void *body, void *view, unsigned char a, float b, uint64_t c, uint64_t d, uint64_t e,
                      uint64_t f) {
    if (ffig_hiding) {
        InterlockedIncrement64(&ffig_skips);
        return;
    }
    ffig_body_native(body, view, a, b, c, d, e, f);
}

/* ---- Arming and restore ---- */

/* This client's own figure (0: none). The entry is ours from the first call on (the frame thread). */
static int ffig_body_uninstall(void);
/* gate.foot_figure_own(id): the body left out of this client's draw and the figure out of its picks, both or
 * neither; 0 with the reason in the status (why=reason@rva) when either cannot be installed. */
static int ffig_own(uint64_t id) {
    if (!ffig_installed) {
        if (!hash_ok(X4P(FFIG_DRAW), 0x40, FFIG_DRAW_SHA)) {
            return ffig_refuse("draw_pin", FFIG_DRAW);
        }
        if (!pnat_base || (!pslot_page && !(pslot_page = pslot_alloc_page()))) {
            return ffig_refuse("slot_page", 0);
        }
        ffig_native = (ffig_draw_fn)(X4P(FFIG_DRAW));
        ffig_body_native = (ffig_body_fn)(X4P(FFIG_BODY));
        if (!pres_site_install(FFIG_BODY_SITE, FFIG_BODY, FFIG_BODY_STUB, (void *)ffig_body,
                               ffig_site_patched)) {
            return ffig_refuse("body_site", FFIG_BODY_SITE);
        }
        if (!script_rng_slot_swap(FFIG_NPC_VTABLE + FFIG_DRAW_SLOT * 8u, X4P(FFIG_DRAW), (void *)ffig_draw)) {
            (void)pres_site_uninstall(FFIG_BODY_SITE, FFIG_BODY, ffig_site_patched);
            return ffig_refuse("draw_slot", FFIG_NPC_VTABLE);
        }
        ffig_installed = 1;
    }
    InterlockedExchange64(&ffig_own_id, (LONG64)id);
    if (!ffig_picks_install()) { /* the crosshair: refused, so the whole arming is (the body drawn again) */
        InterlockedExchange64(&ffig_own_id, 0);
        (void)ffig_body_uninstall();
        return 0;
    }
    ffig_pick_cell = ffig_own_component();
    ffig_why = "-";
    ffig_why_rva = 0;
    return 1;
}
static int ffig_body_uninstall(void) {
    if (ffig_installed &&
        script_rng_slot_swap(FFIG_NPC_VTABLE + FFIG_DRAW_SLOT * 8u, (void *)ffig_draw, X4P(FFIG_DRAW)) &&
        pres_site_uninstall(FFIG_BODY_SITE, FFIG_BODY, ffig_site_patched)) {
        ffig_installed = 0;
    }
    return !ffig_installed;
}
static void ffig_restore(void) {
    InterlockedExchange64(&ffig_own_id, 0);
    (void)ffig_picks_uninstall();
    (void)ffig_body_uninstall();
}

/* ---- Status ---- */

static int ffig_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_key(&row, "figure");
    status_append_int(&row, ffig_installed + ffig_picks_installed);
    status_append_text(&row, "/");
    status_append_hex_u64(&row, ffig_own_id);
    status_append_text(&row, "/");
    status_append_i64(&row, ffig_skips);
    status_append_text(&row, "/");
    status_append_i64(&row, ffig_pick_named);
    status_append_text(&row, "/");
    status_append_i64(&row, ffig_pick_kept);
    status_append_text(&row, "/");
    status_append_i64(&row, ffig_pick_refreshes);
    status_append_text(&row, "/");
    status_append_int(&row, ffig_pick_cell != NULL);
    status_key(&row, "why");
    status_append_text(&row, ffig_why);
    status_append_text(&row, "@");
    status_append_hex(&row, ffig_why_rva);
    return status_end(&row);
}
#else
#include "players/on_foot/foot_figure/rust.h"
#endif
