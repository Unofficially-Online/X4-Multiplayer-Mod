/* View scenes, part: stepping C and D, the slot swaps, install and remove. */

/* ---- Stepping and install ---- */

/* UniverseFrameUpdate's step of B, then C, D (E..). */
static void vsc_step(void *scene, double time) {
    const vsc_step_fn step = vsc_step_native ? vsc_step_native : (vsc_step_fn)(void *)(X4P(VSC_STEP));
    InterlockedIncrement64(&rc_stub_calls[RC_VIEW_STEP_CALL]);
    step(scene, time);
    if (!InterlockedCompareExchange(&vsc_active, 0, 0)) {
        return;
    }
    for (unsigned i = 0; i < VSC_EXTRA; i++) {
        if (vsc_extra[i] && (i < VSC_TABLE || !x4sown_ride_idle(i - VSC_TABLE))) {
            step(vsc_extra[i], time);
            ++vsc_steps;
        }
    }
}
static int vsc_swap(unsigned slot, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(slot), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)(X4P(slot)), value, expected);
    VirtualProtect(X4P(slot), 8, old, &ignored);
    return actual == expected;
}
static int vsc_slots_native(void) {
    return *(void *volatile *)(X4P(VSC_ZONE_SLOT)) == (void *)(X4P(VSC_ZONE)) &&
           *(void *volatile *)(X4P(VSC_HIGHWAY_SLOT)) == (void *)(X4P(VSC_HIGHWAY));
}
static int vsc_install(void) {
    if (!vsc_swap(VSC_ZONE_SLOT, X4P(VSC_ZONE), (void *)vsc_zone_scene)) {
        return 0;
    }
    if (!vsc_swap(VSC_HIGHWAY_SLOT, X4P(VSC_HIGHWAY), (void *)vsc_highway_scene)) {
        vsc_swap(VSC_ZONE_SLOT, (void *)vsc_zone_scene, X4P(VSC_ZONE));
        return 0;
    }
    vsc_installed = 1;
    return 1;
}
static int vsc_owned(void) {
    return !vsc_installed || (*(void *volatile *)(X4P(VSC_ZONE_SLOT)) == (void *)vsc_zone_scene &&
                              *(void *volatile *)(X4P(VSC_HIGHWAY_SLOT)) == (void *)vsc_highway_scene);
}
static int vsc_remove(void) {
    if (!vsc_installed) {
        return 1;
    }
    const int zone = vsc_swap(VSC_ZONE_SLOT, (void *)vsc_zone_scene, X4P(VSC_ZONE)),
              highway = vsc_swap(VSC_HIGHWAY_SLOT, (void *)vsc_highway_scene, X4P(VSC_HIGHWAY));
    if (zone && highway) {
        vsc_installed = 0;
    }
    return zone && highway;
}
