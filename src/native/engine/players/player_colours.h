/* Player colours: every other player, its figure on foot and its fleet in that player's colour on this PC.
 * Three X4 entries go through a near page: the HUD's relation answer, Anark's getElapsedTime (it puts the
 * colours into the target system's own Lua once) and the map and radar icon colour. Presentation only.
 * Turn on: native_gate_player_colours = true (default; needs player_groups, UI replay; Windows gate).
 * Limits: a failed chunk refuses the HUD part for the session (X4's colours stay).
 * History: docs/native/history/player_colours.md */

#ifndef X4MP_RUST_PLAYER_COLOURS /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   gate.player_colours(1, chunk, colours)   tools/dev/native_gate_probe.lua at arming (UI thread)
 *   gate.player_colours_set('id:code,...')   the probe, whenever this client's set changes (UI thread)
 *   gate.player_colours_status()             the PLAYER_COLOURS status row
 *   pcol_restore()                           players/input/pilot_native.h at the stop
 *   pcol_overlaps, pcol_unpatch_copy         core/gate.c: other modules' pins read X4's bytes, not ours
 *   pcol_lua_api(), pcol_lua                 presentation/ui/hud_boxes.h: the Lua API of X4's runtime
 *   pcol_rel4_hook, pcol_elapsed_hook, pcol_map_hook   called by X4 through the page (UI thread) */

/* Switches.
 *   native_gate_player_colours   default on; needs native_gate_player_groups and native_gate_ui_replay */

#include "players/player_colours/types.h"

#include "players/player_colours/c_shared.h"
static int pcol_armed, pcol_rel4_installed, pcol_elapsed_installed, pcol_map_installed, pcol_hud_refused;
static unsigned char pcol_rel4_patched[5], pcol_elapsed_patched[5], pcol_map_patched[5];
static volatile uint64_t pcol_ids[PCOL_MAX];
static volatile unsigned char pcol_codes[PCOL_MAX];
static volatile LONG pcol_count;
static uint32_t pcol_rgb[PCOL_CODES + 1]; /* 0x00RRGGBB per code */
static char pcol_chunk[PCOL_CHUNK_MAX];
static size_t pcol_chunk_size;
static volatile LONG pcol_hud_ok; /* the last getElapsedTime caller's environment holds the entries */
static volatile LONG64 pcol_sets, pcol_checks, pcol_injected, pcol_inject_failed, pcol_rel_hits,
        pcol_rel_held, pcol_map_hits, pcol_map_kept;
static const char *pcol_why = "-";
static char pcol_error[96];
static const char pcol_no_faction[1] = "";
static pcol_rel4_fn pcol_rel4_original; /* tests: X4's functions' stand-ins */
static pcol_cfn pcol_elapsed_original;
static pcol_map_fn pcol_map_original;

/* ---- The set and the configuration ---- */

/* The code of an object of the set (its runtime ID), 0 for every other one. The hooks may read while the
 * probe writes: the count goes to 0 first and to the new length last. */
static unsigned pcol_code_of(uint64_t id) {
    LONG n = pcol_count;
    if (n <= 0 || !id) {
        return 0;
    }
    for (LONG i = 0; i < n && i < (LONG)PCOL_MAX; i++) {
        if (pcol_ids[i] == id) {
            return pcol_codes[i];
        }
    }
    return 0;
}
/* This client's set, whole: "id:code,id:code,..." (decimal runtime IDs, codes 1..24; '' clears it). 1
 * taken; 0 refused (malformed, a code out of range, too many), and the old set stays. */
static int pcol_set_text(const char *text) {
    uint64_t ids[PCOL_MAX];
    unsigned char codes[PCOL_MAX];
    unsigned n = 0;
    if (!text) {
        return 0;
    }
    while (*text) {
        char *end = NULL;
        unsigned long long id = strtoull(text, &end, 10), code;
        if (end == text || *end != ':' || !id || n >= PCOL_MAX) {
            return 0;
        }
        text = end + 1;
        code = strtoull(text, &end, 10);
        if (end == text || code < 1 || code > PCOL_CODES) {
            return 0;
        }
        ids[n] = (uint64_t)id;
        codes[n++] = (unsigned char)code;
        text = end;
        if (*text == ',') {
            text++;
            if (!*text) {
                return 0;
            }
        } else if (*text) {
            return 0;
        }
    }
    InterlockedExchange(&pcol_count, 0);
    for (unsigned i = 0; i < n; i++) {
        pcol_ids[i] = ids[i];
        pcol_codes[i] = codes[i];
    }
    InterlockedExchange(&pcol_count, (LONG)n);
    InterlockedIncrement64(&pcol_sets);
    return 1;
}
/* The chunk for the target system's environment and the 24 colours for the map and the radar ("rrggbb,..."
 * in code order), given before the arm. 1 taken. */
static int pcol_configure(const char *chunk, size_t size, const char *colours) {
    uint32_t rgb[PCOL_CODES + 1] = {0};
    if (pcol_armed || !chunk || !size || size >= PCOL_CHUNK_MAX || !colours) {
        return 0;
    }
    for (unsigned code = 1; code <= PCOL_CODES; code++) {
        char *end = NULL;
        unsigned long value = strtoul(colours, &end, 16);
        if (end != colours + 6 || value > 0xffffffu) {
            return 0;
        }
        rgb[code] = (uint32_t)value;
        colours = end;
        if (code < PCOL_CODES) {
            if (*colours != ',') {
                return 0;
            }
            colours++;
        }
    }
    if (*colours) {
        return 0;
    }
    memcpy(pcol_chunk, chunk, size);
    pcol_chunk[size] = 0;
    pcol_chunk_size = size;
    memcpy(pcol_rgb, rgb, sizeof(rgb));
    return 1;
}

/* ---- The target system's relation answer ---- */

static __attribute__((noinline)) pcol_relation *pcol_rel4_hook(pcol_relation *out, uint64_t component,
                                                               const char *connection) {
    pcol_relation *r = (pcol_rel4_original ? pcol_rel4_original
                                           : (pcol_rel4_fn)(void *)(pcol_page + PCOL_REL4_TRAMPOLINE))(
            out, component, connection);
    unsigned code;
    if (!out || out->status < 0 || out->status > PCOL_STATUS_BASE || !(code = pcol_code_of(component)) ||
        GetCurrentThreadId() != ui_thread) {
        return r;
    }
    if (!pcol_hud_ok) {
        InterlockedIncrement64(&pcol_rel_held);
        return r;
    }
    out->status = PCOL_STATUS_BASE + (int)code;
    out->faction = pcol_no_faction;
    InterlockedIncrement64(&pcol_rel_hits);
    return r;
}
/* ---- The target system's own Lua: its entries for the new statuses ---- */

/* The caller of getElapsedTime: 1 when its environment holds the entries (after this call's injection, if it
 * is a target system's that has none yet). Every value it pushes is gone at its return. */
static int pcol_hud_check(lua_State *L) {
    pcol_debug ar;
    int ok = 0;
    if (!pcol_lua.gettop || !L) {
        return 0;
    }
    InterlockedIncrement64(&pcol_checks);
    const int top = pcol_lua.gettop(L);
    memset(&ar, 0, sizeof(ar));
    if (pcol_lua.getstack(L, 1, &ar) && pcol_lua.getinfo(L, "f", &ar)) { /* top+1: the calling function */
        pcol_lua.getfenv(L, -1); /* top+2: its environment */
        if (pcol_lua.type(L, top + 2) == PCOL_LUA_TTABLE) {
            pcol_lua.getfield(L, top + 2, PCOL_MARKER);
            if (pcol_lua.type(L, -1) == PCOL_LUA_TNUMBER) {
                ok = 1;
            } else if (!pcol_hud_refused) {
                /* a target system's: config.relationColor[6] (the player's own property) is a table */
                pcol_lua.settop(L, top + 2);
                pcol_lua.getfield(L, top + 2, "config");
                if (pcol_lua.type(L, -1) == PCOL_LUA_TTABLE) {
                    pcol_lua.getfield(L, -1, "relationColor");
                    if (pcol_lua.type(L, -1) == PCOL_LUA_TTABLE) {
                        pcol_lua.rawgeti(L, -1, 6);
                        if (pcol_lua.type(L, -1) == PCOL_LUA_TTABLE) {
                            pcol_lua.settop(L, top + 2);
                            int failed = pcol_lua.loadbuffer(L, pcol_chunk, pcol_chunk_size,
                                                             "=x4lan_player_colours");
                            if (!failed) {
                                pcol_lua.pushvalue(L, top + 2);
                                pcol_lua.setfenv(L, -2);
                                failed = pcol_lua.pcall(L, 0, 0, 0);
                            }
                            if (failed) {
                                size_t n = 0;
                                const char *text = pcol_lua.tolstring ? pcol_lua.tolstring(L, -1, &n) : NULL;
                                snprintf(pcol_error, sizeof(pcol_error), "%.*s", (int)(n < 80 ? n : 80),
                                         text ? text : "?");
                                pcol_hud_refused = 1;
                                pcol_why = "chunk";
                                InterlockedIncrement64(&pcol_inject_failed);
                            } else {
                                pcol_lua.settop(L, top + 2);
                                pcol_lua.getfield(L, top + 2, PCOL_MARKER);
                                ok = pcol_lua.type(L, -1) == PCOL_LUA_TNUMBER;
                                if (ok) {
                                    InterlockedIncrement64(&pcol_injected);
                                } else {
                                    pcol_hud_refused = 1;
                                    pcol_why = "marker";
                                    InterlockedIncrement64(&pcol_inject_failed);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pcol_lua.settop(L, top);
    return ok && !pcol_hud_refused;
}
static __attribute__((noinline)) int pcol_elapsed_hook(lua_State *L) {
    if (pcol_armed && GetCurrentThreadId() == ui_thread) {
        InterlockedExchange(&pcol_hud_ok, pcol_hud_check(L));
        hbox_note(L);
    }
    return (pcol_elapsed_original ? pcol_elapsed_original
                                  : (pcol_cfn)(void *)(pcol_page + PCOL_ELAPSED_TRAMPOLINE))(L);
}
/* ---- The map's and the radar's icon colour ---- */

static __attribute__((noinline)) uint64_t pcol_map_hook(void *behavior, uint64_t *out, unsigned char *object,
                                                        const unsigned char *palette) {
    uint64_t r =
            (pcol_map_original ? pcol_map_original : (pcol_map_fn)(void *)(pcol_page + PCOL_MAP_TRAMPOLINE))(
                    behavior, out, object, palette);
    uint64_t id, colour, entry;
    unsigned code;
    if (pcol_count <= 0 || !out || !object || !palette) {
        return r;
    }
    memcpy(&id, object + 8, 8);
    if (!(code = pcol_code_of(id))) {
        return r;
    }
    colour = *out;
    for (unsigned at = PCOL_PALETTE_FIRST; at <= PCOL_PALETTE_LAST; at += 8) {
        memcpy(&entry, palette + at, 8);
        if (entry == colour) {
            *out = (colour & 0xffffffff00000000ULL) | (colour & 0xff000000ULL) |
                   (uint64_t)(pcol_rgb[code] & 0xffffffu);
            InterlockedIncrement64(&pcol_map_hits);
            return r;
        }
    }
    InterlockedIncrement64(&pcol_map_kept);
    return r;
}

/* ---- Pins, the page, the patches ---- */

static int pcol_pins(void) {
    int32_t rel;
    if (!pnat_base) {
        return 0;
    }
    if (memcmp(X4B(pnat_base, PCOL_REL4), pcol_rel4_head, PCOL_REL4_HEAD) ||
        !hash_ok(X4B(pnat_base, PCOL_REL4), PCOL_REL4_SIZE, PCOL_REL4_SHA)) {
        return 0;
    }
    if (memcmp(X4B(pnat_base, PCOL_ELAPSED), pcol_elapsed_head, PCOL_ELAPSED_HEAD) ||
        !hash_ok(X4B(pnat_base, PCOL_ELAPSED), PCOL_ELAPSED_SIZE, PCOL_ELAPSED_SHA)) {
        return 0;
    }
    if (memcmp(X4B(pnat_base, PCOL_MAP), pcol_map_head, PCOL_MAP_HEAD) ||
        !hash_ok(X4B(pnat_base, PCOL_MAP_RELATIONS), PCOL_MAP_RELATIONS_SIZE, PCOL_MAP_RELATIONS_SHA)) {
        return 0;
    }
    /* getElapsedTime is the function registered under that name (lea rdx,[fn]; ...; lea r8,[name]) */
    if (memcmp(X4B(pnat_base, PCOL_ELAPSED_REG), "\x48\x8d\x15", 3) ||
        memcmp(X4B(pnat_base, PCOL_ELAPSED_NAME_REG), "\x4c\x8d\x05", 3)) {
        return 0;
    }
    memcpy(&rel, X4B(pnat_base, PCOL_ELAPSED_REG) + 3, 4);
    if (X4REL(PCOL_ELAPSED_REG + 7u, rel) != PCOL_ELAPSED) {
        return 0;
    }
    memcpy(&rel, X4B(pnat_base, PCOL_ELAPSED_NAME_REG) + 3, 4);
    if (memcmp(X4B(pnat_base, PCOL_ELAPSED_NAME_REG) + 7u + (uint32_t)rel, "getElapsedTime", 15)) {
        return 0;
    }
    return ((PCOL_REL4 + 4) & ~15u) == (PCOL_REL4 & ~15u) &&
           ((PCOL_ELAPSED + 4) & ~15u) == (PCOL_ELAPSED & ~15u) &&
           ((PCOL_MAP + 4) & ~15u) == (PCOL_MAP & ~15u);
}
#include "players/player_colours/c_kept.h"
/* The page: each entry's stub (a jump to its hook) and trampoline (the entry's first bytes, then back). */
static void pcol_write_page(unsigned char *p) {
    memset(p, 0xcc, PCOL_PAGE_USED);
    pview_abs_jump(p + PCOL_REL4_STUB, (void *)pcol_rel4_hook);
    memcpy(p + PCOL_REL4_TRAMPOLINE, pcol_rel4_head, PCOL_REL4_HEAD);
    pview_abs_jump(p + PCOL_REL4_TRAMPOLINE + PCOL_REL4_HEAD, X4B(pnat_base, PCOL_REL4) + PCOL_REL4_HEAD);
    pview_abs_jump(p + PCOL_ELAPSED_STUB, (void *)pcol_elapsed_hook);
    memcpy(p + PCOL_ELAPSED_TRAMPOLINE, pcol_elapsed_head, PCOL_ELAPSED_HEAD);
    pview_abs_jump(p + PCOL_ELAPSED_TRAMPOLINE + PCOL_ELAPSED_HEAD,
                   X4B(pnat_base, PCOL_ELAPSED) + PCOL_ELAPSED_HEAD);
    pview_abs_jump(p + PCOL_MAP_STUB, (void *)pcol_map_hook);
    memcpy(p + PCOL_MAP_TRAMPOLINE, pcol_map_head, PCOL_MAP_HEAD);
    pview_abs_jump(p + PCOL_MAP_TRAMPOLINE + PCOL_MAP_HEAD, X4B(pnat_base, PCOL_MAP) + PCOL_MAP_HEAD);
}
static void pcol_jump(unsigned char out[5], unsigned rva, unsigned stub) {
    int32_t rel = (int32_t)((intptr_t)(pcol_page + stub) - (intptr_t)(X4B(pnat_base, rva) + 5));
    out[0] = 0xe9;
    memcpy(out + 1, &rel, 4);
}
static void pcol_restore(void) {
    hbox_restore();
    if (pcol_elapsed_installed && pview_cas(PCOL_ELAPSED, pcol_elapsed_patched, pcol_elapsed_head, 5)) {
        pcol_elapsed_installed = 0;
    }
    if (pcol_rel4_installed && pview_cas(PCOL_REL4, pcol_rel4_patched, pcol_rel4_head, 5)) {
        pcol_rel4_installed = 0;
    }
    if (pcol_map_installed && pview_cas(PCOL_MAP, pcol_map_patched, pcol_map_head, 5)) {
        pcol_map_installed = 0;
    }
    if (!pcol_elapsed_installed && !pcol_rel4_installed && !pcol_map_installed) {
        pcol_armed = 0;
        InterlockedExchange(&pcol_hud_ok, 0);
    }
}
static int pcol_arm(void) {
    DWORD old, ignored;
    if (pcol_armed) {
        return 1;
    }
    if (!pcol_chunk_size) {
        pcol_why = "unconfigured";
        return 0;
    }
    if (!pcol_lua_api()) {
        pcol_why = "lua_api";
        return 0;
    }
    if (!pcol_pins()) {
        pcol_why = "pins";
        return 0;
    }
    if (!pcol_page && !(pcol_page = pslot_alloc_page())) {
        pcol_why = "page";
        return 0;
    }
    if (!VirtualProtect(pcol_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        pcol_why = "protect";
        return 0;
    }
    pcol_write_page(pcol_page);
    if (!VirtualProtect(pcol_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        pcol_why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pcol_page, PVIEW_PAGE);
    pcol_sets = pcol_checks = pcol_injected = pcol_inject_failed = pcol_rel_hits = pcol_rel_held =
            pcol_map_hits = pcol_map_kept = 0;
    pcol_hud_refused = 0;
    pcol_hud_ok = 0;
    pcol_error[0] = 0;
    pcol_why = "-";
    pcol_jump(pcol_rel4_patched, PCOL_REL4, PCOL_REL4_STUB);
    pcol_jump(pcol_map_patched, PCOL_MAP, PCOL_MAP_STUB);
    pcol_jump(pcol_elapsed_patched, PCOL_ELAPSED, PCOL_ELAPSED_STUB);
    pcol_armed = 1; /* the hooks' own test: set before the first entry turns */
    if (!pview_cas(PCOL_REL4, pcol_rel4_head, pcol_rel4_patched, 5)) {
        pcol_why = "rel4_entry";
        pcol_restore();
        pcol_armed = 0;
        return 0;
    }
    pcol_rel4_installed = 1;
    if (!pview_cas(PCOL_MAP, pcol_map_head, pcol_map_patched, 5)) {
        pcol_why = "map_entry";
        pcol_restore();
        pcol_armed = 0;
        return 0;
    }
    pcol_map_installed = 1;
    if (!pview_cas(PCOL_ELAPSED, pcol_elapsed_head, pcol_elapsed_patched, 5)) {
        pcol_why = "elapsed_entry";
        pcol_restore();
        pcol_armed = 0;
        return 0;
    }
    pcol_elapsed_installed = 1;
    return 1;
}

/* ---- Patched bytes as other modules' pins see them ---- */

/* While an entry is patched, the bytes others read through hash_ok/read_local are X4's (fp_patch_view). */
static int pcol_overlaps(const void *source, size_t bytes) {
    const unsigned char *s = (const unsigned char *)source;
    if (!pnat_base || !(pcol_rel4_installed || pcol_elapsed_installed || pcol_map_installed)) {
        return 0;
    }
    const unsigned rvas[3] = {PCOL_REL4, PCOL_ELAPSED, PCOL_MAP};
    const int on[3] = {pcol_rel4_installed, pcol_elapsed_installed, pcol_map_installed};
    for (unsigned i = 0; i < 3; i++) {
        if (on[i] && s < X4B(pnat_base, rvas[i]) + 5 && s + bytes > X4B(pnat_base, rvas[i])) {
            return 1;
        }
    }
    return 0;
}
static void pcol_unpatch_copy(const void *source, void *copy, size_t bytes) {
    const unsigned char *s = (const unsigned char *)source;
    unsigned char *c = (unsigned char *)copy;
    if (!pnat_base) {
        return;
    }
    const unsigned rvas[3] = {PCOL_REL4, PCOL_ELAPSED, PCOL_MAP};
    const int on[3] = {pcol_rel4_installed, pcol_elapsed_installed, pcol_map_installed};
    const unsigned char *heads[3] = {pcol_rel4_head, pcol_elapsed_head, pcol_map_head};
    for (unsigned i = 0; i < 3; i++) {
        if (!on[i]) {
            continue;
        }
        for (unsigned j = 0; j < 5; j++) {
            const unsigned char *at = X4B(pnat_base, rvas[i]) + j;
            if (at >= s && at < s + bytes) {
                c[at - s] = heads[i][j];
            }
        }
    }
}

/* ---- Status ---- */

static int pcol_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "armed=%d set=%ld sets=%lld checks=%lld injected=%lld failed=%lld hud=%ld rel=%lld held=%lld map=%lld kept=%lld why=%s%s%s",
            pcol_armed, (long)pcol_count, (long long)pcol_sets, (long long)pcol_checks,
            (long long)pcol_injected, (long long)pcol_inject_failed, (long)pcol_hud_ok,
            (long long)pcol_rel_hits, (long long)pcol_rel_held, (long long)pcol_map_hits,
            (long long)pcol_map_kept, pcol_why, pcol_error[0] ? " error=" : "", pcol_error);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ---- Lua calls ---- */

/* gate.player_colours(1, chunk, colours) arms: the chunk for the target system's environment, the 16 map
 * colours "rrggbb,..." in code order. gate.player_colours_set('id:code,...') is this client's set. */
static int lua_player_colours(lua_State *L) {
    size_t size = 0;
    const char *chunk = p_lua_tolstring(L, 2, &size), *colours = p_lua_tolstring(L, 3, NULL);
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() &&
             (pcol_armed || pcol_configure(chunk, size, colours)) && pcol_arm();
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_player_colours_set(lua_State *L) {
    size_t size = 0;
    const char *text = p_lua_tolstring(L, 1, &size);
    p_lua_pushnumber(L, accept_ui() && pcol_armed && text && size < PCOL_MAX * 24u && pcol_set_text(text));
    return 1;
}
static int lua_player_colours_status(lua_State *L) {
    char out[320];
    out[0] = 0;
    int n = srow_done("player_colours_status", out, sizeof(out), pcol_status(out, sizeof(out)));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
/* gate.ui_function_env(function): the table a function of X4's Lua reads its globals from; else nil. */
static int lua_ui_function_env(lua_State *L) {
    if (accept_ui() && pcol_lua_api() && pcol_lua.type(L, 1) == PCOL_LUA_TFUNCTION) {
        pcol_lua.getfenv(L, 1);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/player_colours/rust_check.h"
#endif
#else
#include "players/player_colours/rust.h"
#endif
