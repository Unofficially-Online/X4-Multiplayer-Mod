/* View points, part: a view point's new parent is raised first.
 * When X4 re-parents its own player's ship (a gate, a highway, docking), ConnectTo recomputes the new parent
 * first and the ship after it, so the ship never sees a cold zone and never goes inactive. Here every view
 * point gets that rule: ConnectTo's SetAttention call for the object goes through view_connect_attention,
 * which raises the new parent's chain first when the object is in a view point's chain. The latched list is
 * the same on every PC, so is every raise. 'players' mode only. Counted: connect=installed/raises/calls. */

/* faction_present.h (static there, its C module or its Rust shell) comes after view_points.h in core/gate.c. */
static int fpres_vision_all(void);

/* Called after X4 has recomputed a view point's ship at its re-parent (players/factions/faction_present.h sets it in
 * a factions session: what X4 tells the player faction about a zone, told to the ship's own player faction).
 * NULL: nothing. */
static void (*view_after_connect)(void *object);

/* The object is this client's alone (its display made it: an ID of the interface's or the view's list), no part of the
 * simulation: a target box's copy of a company's ship discovers nothing. A hot joiner's load list holds the simulation's
 * own objects, so its IDs are none of these. */
static int view_own_display(x4_component object) {
    const x4_u64 runtime = x4_component_runtime_id(object);
    const uint32_t slot = (uint32_t)runtime.value & X4_UNIVERSE_ID_INDEX_MASK;
    return runtime.ok && (slot - 1u) >> 20 != RID_JOIN_BLOCK && rid_local_of(slot) != NULL;
}

/* The rewritten call in ConnectTo (view_connect_call): ConnectTo's SetAttention(object, level), after the
 * re-parent. */
static void view_connect_attention(x4_component object, int level) {
    InterlockedIncrement64(&view_points_sites.connect_calls);
    const int view_point = level == 1 && view_points_sites.connect_on && view_mode == VIEW_PLAYERS &&
                           InterlockedCompareExchange(&view_active, 0, 0) && !x4_is_null(object);
    if (view_point && view_point_chain_has(object)) {
        const x4_component parent = x4_component_parent(object);
        if (!x4_is_null(parent)) {
            view_raise_chain(parent);
            InterlockedIncrement64(&view_points_sites.connect_raises);
        }
    }
    if (view_set_attention_override) {
        view_set_attention_override(object, level);
    } else {
        x4_component_set_attention(object, level);
    }
    if (level == 1 && view_after_connect && view_points_sites.connect_on && view_mode == VIEW_PLAYERS &&
        InterlockedCompareExchange(&view_active, 0, 0) && !x4_is_null(object) &&
        (view_point_chain_has(object) || fpres_vision_all()) && !view_own_display(object)) {
        view_after_connect(x4_component_pointer(object));
    }
}

/* ---- The stub ---- */

/* The stub page: within reach of the site, executable, holding jmp [rip+0] and view_connect_attention's
 * address. */
static unsigned char *view_stub_near(void) {
    uintptr_t at = (uintptr_t)(X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, VIEW_STUB_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            if (x4_patch_reaches(&view_connect_call, p)) {
                const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
                void *target = (void *)view_connect_attention;
                DWORD old;
                memcpy(p, jump, 6);
                memcpy(p + 6, &target, 8);
                if (VirtualProtect(p, VIEW_STUB_SIZE, PAGE_EXECUTE_READ, &old)) {
                    FlushInstructionCache(GetCurrentProcess(), p, VIEW_STUB_SIZE);
                    return p;
                }
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
