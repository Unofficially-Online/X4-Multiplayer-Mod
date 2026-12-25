/* MD presentation, kept C part: the wrappers' table and the vtable slot swap (VirtualProtect and a pointer
 * compare-and-swap in X4's vtable); it stays C until the core offers a vtable-slot site (RESHAPE
 * CORE-REQUESTS.md, lane ui-b, md_presentation). The C module includes it at its old spot, the Rust module's
 * shell at its end. */

static const mdp_fn mdp_wrappers[MDP_ACTIONS] = {mdp_wrap_0,  mdp_wrap_1,  mdp_wrap_2,  mdp_wrap_3,
                                                 mdp_wrap_4,  mdp_wrap_5,  mdp_wrap_6,  mdp_wrap_7,
                                                 mdp_wrap_8,  mdp_wrap_9,  mdp_wrap_10, mdp_wrap_11,
                                                 mdp_wrap_12, mdp_wrap_13, mdp_wrap_14, mdp_wrap_15};

/* ---- Install, help switch, restore ---- */

/* One vtable slot from expected to value by compare-and-swap; 1 when it held expected. */
static int mdp_slot_swap(unsigned i, void *expected, void *value) {
    void **slot = (void **)(X4P(mdp_actions[i].vtable) + MDP_SLOT);
    DWORD old, ignored;
    if (!VirtualProtect(slot, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((PVOID volatile *)slot, value, expected);
    VirtualProtect(slot, 8, old, &ignored);
    return actual == expected;
}
