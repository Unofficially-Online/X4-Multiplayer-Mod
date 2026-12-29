/* Runtime IDs, part: routes: which list an allocation takes; allocating from a local list. */

/* ---- Routes: which list an allocation takes ---- */

#ifndef RID_OWN_PLATFORM
/* Around an engine call this client makes alone for its own view. */
static void rid_scope(int open) {
    rid_scope_thread = open ? GetCurrentThreadId() : 0;
}
/* A client's guidance: what X4 runs for it in the simulation (native_gate_guidance_local, on by default). */
#include "determinism/creation/guidance_local.h"
/* Which list a stack belongs to: the presentation scope, a view call, then the table, ui over view. */
/* native_gate_runtime_ids_ui_elements: what a U::UIElement's own attention change makes takes local IDs. The
 * site table cannot tell the element, the object can: an allocation whose stack holds SetAttention's handler
 * return is unwound to that frame, whose rsi is SetAttention's object (pinned), and a U::UIElement there
 * routes it to the ui list. Status ui_elements=on:allocations:unwind_failures. */
static int rid_ui_elements_on;
static volatile LONG64 rid_ui_element_allocs, rid_ui_element_misses;
static volatile LONG64 rid_load_ui_calls; /* numbers the UI's own listeners took in the load */
static volatile LONG64 rid_load_maps;     /* maps of space the load made for this PC's display */
#include "determinism/creation/runtime_ids/c_kept.h"
static void *rid_setatt_object_native(void) {
    return rid_frame_register(RID_SETATT_HANDLER_RET, 0);
}
static void *(*rid_setatt_object)(void) = rid_setatt_object_native; /* tests replace it */
static int rid_ui_element_route(const uint32_t *frames, unsigned count) {
    if (!rid_ui_elements_on) {
        return 0;
    }
    unsigned i = 0;
    while (i < count && frames[i] != RID_SETATT_HANDLER_RET) {
        ++i;
    }
    if (i == count) {
        return 0;
    }
    unsigned char *object = (unsigned char *)rid_setatt_object();
    uintptr_t vt = 0;
    uint64_t id = 0;
    if (!object || !read_local(object, &vt, 8)) {
        InterlockedIncrement64(&rid_ui_element_misses);
        return 0;
    }
    /* The same for any object whose own ID is a local one: the owner's list is the route. */
    unsigned route = vt == (uintptr_t)(X4P(RID_UI_ELEMENT_VT)) ? RID_ROUTE_UI : 0u;
    if (!route && read_local(object + 8, &id, 8) && ((uint32_t)id & 0x1ffffffu)) {
        const uint32_t block = (((uint32_t)id & 0x1ffffffu) - 1u) >> 20;
        route = block == RID_LOCAL_UI_BLOCK     ? RID_ROUTE_UI
                : block == RID_LOCAL_VIEW_BLOCK ? RID_ROUTE_VIEW
                                                : 0u;
    }
    if (route) {
        InterlockedIncrement64(&rid_ui_element_allocs);
    }
    return (int)route;
}
/* native_gate_join_body_make (session/join/join_body.h): the physics bodies a joiner makes in its first Move
 * after the admission were the session's already, so they take its view list. The admission names the
 * objects; an allocation whose stack holds one of the maker's two returns is unwound for its object (rdi).
 * Status body_make=on:objects:routed:misses. */
static void *volatile rid_body_pending[RID_BODY_PENDING];
static volatile LONG rid_body_mask[RID_BODY_PENDING], rid_body_pending_n;
static volatile LONG64 rid_body_routed, rid_body_misses;
static void *rid_body_owner_native(uint32_t ret) {
    return rid_frame_register(ret, 2);
}
static void *(*rid_body_owner)(uint32_t) = rid_body_owner_native; /* tests replace it */
static int rid_body_add(void *object) { /* 1 pending now (or already), 0 full */
    for (unsigned k = 0; k < RID_BODY_PENDING; k++) {
        if (rid_body_pending[k] == object) {
            return 1;
        }
    }
    for (unsigned k = 0; k < RID_BODY_PENDING; k++) {
        if (!rid_body_pending[k]) {
            InterlockedExchange(&rid_body_mask[k], 0);
            rid_body_pending[k] = object;
            InterlockedIncrement(&rid_body_pending_n);
            return 1;
        }
    }
    return 0;
}
static void rid_body_clear(void) {
    for (unsigned k = 0; k < RID_BODY_PENDING; k++) {
        rid_body_pending[k] = NULL;
        InterlockedExchange(&rid_body_mask[k], 0);
    }
    InterlockedExchange(&rid_body_pending_n, 0);
}
static int rid_body_route(const uint32_t *frames, unsigned count) {
    if (!InterlockedCompareExchange(&rid_body_pending_n, 0, 0)) {
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        if (frames[i] != RID_BODY_RET_A && frames[i] != RID_BODY_RET_B) {
            continue;
        }
        void *owner = rid_body_owner(frames[i]);
        const LONG bit = frames[i] == RID_BODY_RET_A ? 1 : 2;
        if (!owner) {
            InterlockedIncrement64(&rid_body_misses);
            return 0;
        }
        for (unsigned k = 0; k < RID_BODY_PENDING; k++) {
            if (rid_body_pending[k] != owner) {
                continue;
            }
            const LONG before = InterlockedOr(&rid_body_mask[k], bit);
            if (before & bit) {
                return 0; /* that record once: a body made again later is the session's too */
            }
            if ((before | bit) == 3) {
                rid_body_pending[k] = NULL;
                InterlockedDecrement(&rid_body_pending_n);
            }
            InterlockedIncrement64(&rid_body_routed);
            return (int)RID_ROUTE_VIEW;
        }
        return 0;
    }
    return 0;
}
/* SetAttention's prologue up to the slot-703 call (view points rewrite that call) and its body from after
 * it through the handler call: the object in rsi from 0x3d5669 to 0x3d5747. */
static int rid_ui_element_pins(void) {
    return hash_ok(X4P(0x3d5660u), 29, "d293dd29f6dac300cc28273913ea1a5c041b86d1a810dd31bdc0edf76b96ae46") &&
           hash_ok(X4P(0x3d5683u), 196, "36e0df3a5311e974ebe9699bab5ea358ca2e147b95c814ffed22d91f35fed895");
}
static int rid_ui_elements_arm(void) {
    if (!rid_local_on) {
        rid_stage = "ui_elements_local";
        return 0;
    }
    if (!rid_ui_element_pins()) {
        rid_stage = "ui_elements_pins";
        return 0;
    }
    rid_ui_elements_on = 1;
    return 1;
}
/* The site table alone: UI over any other; the last other found. */
static unsigned rid_scan_sites(const uint32_t *frames, unsigned count, int probe) {
    unsigned route = RID_ROUTE_SHARED;
    for (unsigned i = 0; i < count; i++) {
        for (unsigned s = 0; s < RID_SITES; s++) {
            const rid_site_t *site = &rid_sites[s];
            if (frames[i] < site->lo || frames[i] > site->hi || (site->ui_move && probe)) {
                continue;
            }
            if (site->route == RID_ROUTE_UI) {
                return RID_ROUTE_UI;
            }
            route = site->route;
        }
    }
    return route;
}
/* players/input/pilot_inputs/shared.h: this thread is inside X4's UI move, as its entry counts it. */
static int rid_ui_move_here(void);
/* The site table's route of a stack. Inside the UI move and outside the probe's frame it is the UI's, whether X4's
 * function is on the stack or not: the HUD part (X4MP_PIPE_HUD) runs the probe's step inside the entry but before it. */
static unsigned rid_site_route(const uint32_t *frames, unsigned count, int probe) {
    return !probe && rid_ui_move_here() ? RID_ROUTE_UI : rid_scan_sites(frames, count, probe);
}
/* native_gate_unwind_compare: the site table's route on RtlCaptureStackBackTrace's walk beside
 * unwind_capture's. */
static void rid_compare_route(const uint32_t *frames, unsigned count) {
    void *stack[RID_STACK];
    const USHORT got = RtlCaptureStackBackTrace(0, RID_STACK, stack, NULL);
    uint32_t old[RID_STACK];
    unsigned m = 0;
    for (USHORT i = 0; i < got; i++) {
        if ((unsigned char *)stack[i] >= image && (unsigned char *)stack[i] < X4P(0x6fa9000u)) {
            old[m++] = (uint32_t)(X4R((unsigned char *)stack[i]));
        }
    }
    const int probe = InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0;
    unwind_compare_note(UNWIND_TEST_RID, count > m, rid_scan_sites(old, m, probe),
                        rid_scan_sites(frames, count, probe), stats.issued);
}
/* Whether a frame lies in a view site; a UI site further out does not decide it (the load runs under the UI's
 * own calls). */
static int rid_in_view_site(const uint32_t *frames, unsigned count) {
    for (unsigned i = 0; i < count; i++) {
        for (unsigned s = 0; s < RID_SITES; s++) {
            const rid_site_t *site = &rid_sites[s];
            if (site->route == RID_ROUTE_VIEW && frames[i] >= site->lo && frames[i] <= site->hi) {
                return 1;
            }
        }
    }
    return 0;
}
/* Before the seal a lone return address identifies a view allocation only at an exact CALL site. */
static int rid_load_view(const uint32_t *frames, unsigned count) {
    if (rid_load_effect_depth && rid_scan_sites(frames, count, 0) == RID_ROUTE_VIEW) {
        return 1;
    }
    /* An action container asked from a view body (a client's own message manager): its view, as in play. */
    if (count > 1 && frames[0] == RID_ACTION_ID_RVA && rid_in_view_site(frames, count)) {
        return 1;
    }
    if (count == 1) {
        for (unsigned s = 0; s < RID_SITES; s++) {
            const rid_site_t *site = &rid_sites[s];
            if (site->target && site->lo == frames[0] && site->hi == frames[0] &&
                site->route == RID_ROUTE_VIEW) {
                return 1;
            }
        }
    }
    return 0;
}

/* What the UI's own code registers by a direct AssignNewID call (Lua::NotifyOn*, the cockpit's animation listeners, the
 * start menu) is the UI's in the load too: how often it does so before the seal is a matter of that PC alone. One
 * player's UI set two of its parts up a second time inside the load: five shared numbers more, and the continued game
 * parted at its first step. */
static int rid_load_ui_call(const uint32_t *frames, unsigned count) {
    for (unsigned s = 0; count && s < RID_SITES; s++) {
        const rid_site_t *site = &rid_sites[s];
        if (site->target == 0xcc220u && site->lo == frames[0] && site->hi == frames[0] &&
            site->route == RID_ROUTE_UI) {
            InterlockedIncrement64(&rid_load_ui_calls);
            return 1;
        }
    }
    return 0;
}

/* Only a Junction in the player's map or course search is local. Highways and AI use shared IDs. */
static int rid_load_own_route(const uint32_t *frames, unsigned count) {
    if (count < 2 || frames[0] != RID_JUNCTION_RVA) {
        return 0;
    }
    for (unsigned i = 1; i < count; i++) {
        if (frames[i] == RID_COURSE_ROUTE_RET ||
            (frames[i] >= RID_MAP_ROUTE_LO && frames[i] <= RID_MAP_ROUTE_HI)) {
            return 1;
        }
    }
    return 0;
}

/* The display can create its next instance on either side of the first step. */
static int rid_load_ui_element(const uint32_t *frames, unsigned count) {
    return count >= sizeof(rid_load_display_path) / sizeof(*rid_load_display_path) &&
           !memcmp(frames, rid_load_display_path, sizeof(rid_load_display_path));
}

/* In the load, a map of space made for this PC's display (the cockpit's radar, a menu's map) takes the
 * UI's list, as in play. A player who has switched the radar off has none: with one shared number less in
 * his load than in the other's, the two parted at their first step, and every Resync did it again. What a
 * save brings has the other constructor, on every PC alike: it stays shared. */
static int rid_load_map(const uint32_t *frames, unsigned count) {
    const x4_function *maker = &x4_fn_holo_map_holomap_construct_second;
    for (unsigned i = 1; i < count && frames[0] == RID_LOAD_STACK_RVA; i++) {
        if (frames[i] >= maker->rva && frames[i] < maker->rva + maker->size) {
            InterlockedIncrement64(&rid_load_maps);
            return 1;
        }
    }
    return 0;
}

static unsigned rid_route_of(const uint32_t *frames, unsigned count) {
    if (!InterlockedCompareExchange(&rid_local_on, 0, 0)) {
        return RID_ROUTE_SHARED;
    }
    if (!rid_sealed) {
        if (rid_load_view(frames, count)) {
            return RID_ROUTE_VIEW;
        }
        if (rid_load_ui_call(frames, count) || rid_load_own_route(frames, count) ||
            rid_load_ui_element(frames, count) || rid_load_map(frames, count)) {
            return RID_ROUTE_UI;
        }
        /* What an object's attention change makes takes that object's list, as in play: a view object's parts
         * made before the seal on one PC and after it on the other took shared IDs on the first PC alone
         * (rqB1). */
        const int own = count > 1 ? rid_ui_element_route(frames, count) : 0;
        return own ? (unsigned)own : RID_ROUTE_SHARED;
    }
    if (InterlockedCompareExchange(&pres_open, 0, 0) && GetCurrentThreadId() == ui_thread) {
        return RID_ROUTE_UI;
    }
    /* A presentation id this client dispatched (camera, menus, map): its own, presenting or not. */
    if (InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0) > 0 && GetCurrentThreadId() == ui_thread) {
        return RID_ROUTE_UI;
    }
    if (rid_scope_thread && rid_scope_thread == GetCurrentThreadId()) {
        return RID_ROUTE_UI;
    }
    const int probe = InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0;
    unsigned route = rid_site_route(frames, count, probe);
    if (route == RID_ROUTE_UI) {
        return RID_ROUTE_UI;
    }
    /* What the table calls shared but this client's guidance alone asked for
     * (determinism/creation/guidance_local.h). */
    if (route == RID_ROUTE_SHARED && glocal_route_of(frames, count)) {
        return RID_ROUTE_UI;
    }
    if (route == RID_ROUTE_SHARED) {
        const int own = rid_ui_element_route(frames, count);
        if (own) {
            return (unsigned)own;
        }
    } /* native_gate_runtime_ids_ui_elements */
    if (route == RID_ROUTE_SHARED) {
        const int own = rid_body_route(frames, count);
        if (own) {
            return (unsigned)own;
        }
    } /* native_gate_join_body_make */
    return route;
}
static created_assign_fn rid_assign_original(void) {
    return rid_assign_native ? rid_assign_native : (created_assign_fn)(void *)(thunk + CREATED_THUNK);
}
#endif
/* ---- Allocating from a local list ---- */

/* AssignNewID on a local list, the shared fields untouched afterwards. A list near its end: the shared one,
 * and the gate stops at the boundary. */
static uint64_t rid_local_assign(rid_local_t *list, void *object) {
    const created_assign_fn original = rid_assign_original();
    unsigned char *map = rid_map();
    if (!map) {
        return original(object);
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    EnterCriticalSection(lock);
    uint64_t result;
    if (list->free < RID_LOCAL_MIN) {
        rid_fail("local_exhausted");
        result = original(object);
    } else {
        const uint64_t before = *(volatile uint64_t *)(map + RID_F_INSERTS);
        rid_fields_t shared;
        rid_local_in(map, list, &shared);
        result = original(object);
        rid_local_out(map, list, &shared);
        list->allocs += *(volatile uint64_t *)(map + RID_F_INSERTS) - before;
    }
    LeaveCriticalSection(lock);
    return result;
}
static uint64_t rid_assign_ui(void *object) {
    return rid_local_assign(&rid_local[RID_ROUTE_UI], object);
}
static uint64_t rid_assign_view(void *object) {
    return rid_local_assign(&rid_local[RID_ROUTE_VIEW], object);
}
