/* Runtime IDs, part: Remove's hook, pins, install, and the arm. */

/* ---- Remove hook, pins, install ---- */

/* Remove's entry. A local slot goes back on its list; a shared one comes off the tail again, nothing
 * recycles. Recursive critical section. */
static uint64_t rid_remove_call(rid_remove_fn original, void *map, uint64_t id) {
    const uint32_t slot = (uint32_t)id & 0x1ffffffu;
    const int is_rid_map = (map == (void *)rid_map());
    if (InterlockedCompareExchange(&rid_removes_on, 0, 0) && rid_sealed && slot && is_rid_map) {
        rid_remove_note(id, __builtin_return_address(0));
    }
    if (!InterlockedCompareExchange(&rid_active, 0, 0) || !slot || !is_rid_map) {
        uint64_t removed = original(map, id);
#ifdef CREATED_REMOVED_TRACKING
        if ((removed & 0xffu) && is_rid_map) {
            created_note_remove(id);
        }
#endif
        return removed;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)((unsigned char *)map + 0x10);
    EnterCriticalSection(lock);
    rid_local_t *list = rid_local_of(slot);
    uint64_t removed;
    if (list) {
        rid_fields_t shared;
        rid_local_in(map, list, &shared);
        removed = original(map, id);
        rid_local_out(map, list, &shared);
        if (removed & 0xffu) {
            ++list->frees;
        }
    } else {
        removed = original(map, id);
        if ((removed & 0xffu) && *(volatile uint32_t *)((unsigned char *)map + RID_F_TAIL) == slot) {
            volatile uint64_t *p = rid_slot(map, slot);
            const uint32_t prev = p ? (uint32_t)*p : 0u;
            volatile uint64_t *q = prev ? rid_slot(map, prev) : NULL;
            if (q) {
                *q &= 0xffffffffULL;
                *(volatile uint32_t *)((unsigned char *)map + RID_F_TAIL) = prev;
                *(volatile uint32_t *)((unsigned char *)map + RID_F_FREE) -= 1u;
                InterlockedIncrement64(&rid_dropped);
                rid_free_note((unsigned char *)map, slot);
                rrc_note(rrc, (unsigned char *)map, slot);
            } else {
                rid_fail("remove_tail");
            }
        } else if (removed & 0xffu) {
            rid_fail("remove_not_tail");
        }
    }
    LeaveCriticalSection(lock);
#ifdef CREATED_REMOVED_TRACKING
    if (removed & 0xffu) {
        created_note_remove(id);
    }
#endif
    return removed;
}
static uint64_t rid_remove(void *map, uint64_t id) {
    return rid_remove_call(rid_remove_native ? rid_remove_native
                                             : (rid_remove_fn)(void *)(thunk + RID_REMOVE_THUNK),
                           map, id);
}
#ifdef RID_OWN_PLATFORM
static int rid_pins(void);
static int rid_swap(uint64_t expected, uint64_t value);
static int rid_install(void);
#else
static int rid_pins(void) {
    return hash_ok(X4P(0xcc228), 260,
                   "160c9a5f794275df134c21359996420b316e8f1eee68a5cf794451fd71c172b9") && /* AssignNewID past the entry word */
           hash_ok(X4P(0xcc500), 353,
                   "b512d37e15c7d8d1e3deba7ae50e18cf3b94e93805668bea8a7834fb8eee22e3") && /* InsertAtSlot */
           hash_ok(X4P(0xcc670), 468,
                   "dd29f1a7637f7948e8c774d39713a2482966e268cf370eab106036f5e6d771c5") && /* EnsureFreeSlots */
           hash_ok(X4P(0xced70), 184,
                   "3209f7be0616de6d0ecc20ce3cfd82fd16d0524c09635d86995210598b0a5f36"); /* Find */
}
#include "determinism/creation/runtime_ids/c_kept_patch.h"
#endif
/* ---- Arm ---- */

/* Right before LoadGame (UI thread, boot phase 0). base 0: observe. A rerun after a loading-UI reload is
 * accepted. */
static int rid_arm(uint32_t base) {
    if (rid_mode) {
        return stats.active && rid_base == base && rid_mode == (base ? RID_SET : RID_OBSERVE);
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        rid_stage = "phase";
        return 0;
    }
    if (!world_identity_installed || !world_identities) {
        rid_stage = "identities";
        return 0;
    }
    if (base > RID_BASE_MAX) {
        rid_stage = "base_range";
        return 0;
    }
    if (!rid_pins()) {
        rid_stage = "pins";
        return 0;
    }
    unsigned char *map = rid_map();
    if (!map) {
        rid_stage = "map";
        return 0;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    if (base && !rid_install()) {
        return 0;
    }
    EnterCriticalSection(lock);
    rid_before = rid_counts(map);
    rid_head_before = rid_before.head;
    int ok = !base || rid_apply(map, base);
    if (ok) {
        rid_base = base;
        rid_now = rid_counts(map);
        rid_mode = base ? RID_SET : RID_OBSERVE;
        if (!base) {
            rid_stage = "observe";
        }
        InterlockedExchange(&rid_active, base ? 1 : 0);
    }
    LeaveCriticalSection(lock);
    if (!ok && rid_installed && rid_swap(rid_patched_word, rid_original_word)) {
        rid_installed = 0;
    }
    return ok;
}
