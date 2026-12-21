/* UI build, kept C part: native hook & replay wrapper for U::BuildPlotPlacementMapBehavior::apply_build_plot_placement.
 * Moving an existing unbuilt station build plot on the HoloMap invokes apply_build_plot_placement directly
 * from the HoloMap mouse handler (bypassing all Lua FFI exports). In a local UI phase this hook captures the
 * station, target sector, plot box (+0x1100, 48B) and sector-relative transform (+0x1140, 64B) into the open
 * ui_build batch, clears station_id (+0x10b0) and lets X4's epilogue reset the HoloMap behavior without
 * mutating the live simulation. On every client at the lockstep step, uibuild_plot_run builds a minimal
 * aligned behavior struct on the stack, calls the real apply_build_plot_placement trampoline in the simulation
 * frame, and destroys the temporary sector-plot map (+0x10c0) with X4's own destructor (0xe4d4b0). */

/* ---- Pinned 9.00 RVAs and offsets (mapped to running build via X4P / X4B / X4REL) ---- */

#define UIBUILD_PLOT_APPLY X4_RVA_BUILD_PLOT_PLACEMENT_MAP_BEHAVIOR_APPLY_BUILD_PLOT_PLACEMENT
#define UIBUILD_PLOT_APPLY_PIN 0x2eu /* 46 bytes: zero RIP-relative operands, identical across builds */
#define UIBUILD_PLOT_APPLY_SHA "9740d893784381ad70b8fc3b1202927820e42a8a314e0b6252c56bfa62145903"
#define UIBUILD_PLOT_APPLY_FIND_CALL (UIBUILD_PLOT_APPLY + 0x41u)
#define UIBUILD_PLOT_APPLY_FIND_TARGET 0xced70u /* component_registry.find */
#define UIBUILD_PLOT_APPLY_FZONE_CALL (UIBUILD_PLOT_APPLY + 0x107u)
#define UIBUILD_PLOT_APPLY_FZONE_TARGET X4_RVA_SECTOR_FIND_ZONE_AT
#define UIBUILD_PLOT_APPLY_CZONE_RET X4_MAP_BUILD_PLOT_PLACEMENT_RETURN_CREATE
#define UIBUILD_PLOT_APPLY_CZONE_TARGET X4_RVA_SECTOR_CREATE_TEMP_ZONE_POST_NOW

#define UIBUILD_PLOT_MAP_DTOR 0xe4d4b0u /* frees slab pool of BuildPlotPlacementMapBehavior + 0x10c0 */
#define UIBUILD_PLOT_MAP_DTOR_PIN 0x30u /* 48 bytes: zero RIP-relative operands, identical across builds */
#define UIBUILD_PLOT_MAP_DTOR_SHA "f565bf273e1e76927b943bacf7342a4fc126ca858717c6077f04873bb9dc8449"
#define UIBUILD_PLOT_MAP_DTOR_CALL 0xe014deu /* lea rcx, [rdi+0x10c0]; call UIBUILD_PLOT_MAP_DTOR */

#define UIBUILD_PLOT_BEHAVIOR_SIZE 0x1190u
#define UIBUILD_PLOT_OFF_STATION 0x10b0u
#define UIBUILD_PLOT_OFF_MAP 0x10c0u
#define UIBUILD_PLOT_OFF_BOX 0x1100u
#define UIBUILD_PLOT_OFF_SECTOR 0x1130u
#define UIBUILD_PLOT_OFF_XFORM 0x1140u
#define UIBUILD_PLOT_OFF_VALID 0x1180u

#define UIBUILD_PLOT_STUB 0x00u
#define UIBUILD_PLOT_TRAMPOLINE 0x20u

/* push rbp; push r13; sub rsp, 0x108 (11 position-independent bytes) */
static const unsigned char uibuild_plot_apply_head[11] = {0x40, 0x55, 0x41, 0x55, 0x48, 0x81,
                                                          0xec, 0x08, 0x01, 0x00, 0x00};
/* lea rcx, [rdi + 0x10c0]; call rel32 */
static const unsigned char uibuild_plot_dtor_call_prefix[8] = {0x48, 0x8d, 0x8f, 0xc0, 0x10, 0x00, 0x00, 0xe8};

typedef void (*uibuild_plot_apply_fn)(void *behavior);
typedef void (*uibuild_plot_dtor_fn)(void *map);

static unsigned char *uibuild_plot_page;
static int uibuild_plot_installed;
static unsigned char uibuild_plot_patched[5];
static uibuild_plot_apply_fn uibuild_plot_original_test; /* tests: fake apply_build_plot_placement */
static uibuild_plot_dtor_fn uibuild_plot_dtor_test; /* tests: fake map destructor */

static uibuild_plot_apply_fn uibuild_plot_original(void) {
    if (uibuild_plot_original_test) {
        return uibuild_plot_original_test;
    }
    return uibuild_plot_page ? (uibuild_plot_apply_fn)(void *)(uibuild_plot_page + UIBUILD_PLOT_TRAMPOLINE)
                             : NULL;
}

static int uibuild_plot_pins(void) {
    int32_t find_rel = 0, fzone_rel = 0, czone_rel = 0, dtor_rel = 0;
    if (!hash_ok(X4P(UIBUILD_PLOT_APPLY), UIBUILD_PLOT_APPLY_PIN, UIBUILD_PLOT_APPLY_SHA) ||
        memcmp(X4P(UIBUILD_PLOT_APPLY), uibuild_plot_apply_head, sizeof(uibuild_plot_apply_head)) ||
        ((x4_rva(UIBUILD_PLOT_APPLY) + 4u) & ~(size_t)15u) != (x4_rva(UIBUILD_PLOT_APPLY) & ~(size_t)15u)) {
        pin_failed_rva = UIBUILD_PLOT_APPLY;
        return 0;
    }
    memcpy(&find_rel, X4P(UIBUILD_PLOT_APPLY_FIND_CALL + 1u), 4);
    memcpy(&fzone_rel, X4P(UIBUILD_PLOT_APPLY_FZONE_CALL + 1u), 4);
    memcpy(&czone_rel, X4P(UIBUILD_PLOT_APPLY_CZONE_RET - 4u), 4);
    if (X4P(UIBUILD_PLOT_APPLY_FIND_CALL)[0] != 0xe8 ||
        X4REL(UIBUILD_PLOT_APPLY_FIND_CALL + 5u, find_rel) != UIBUILD_PLOT_APPLY_FIND_TARGET ||
        X4P(UIBUILD_PLOT_APPLY_FZONE_CALL)[0] != 0xe8 ||
        X4REL(UIBUILD_PLOT_APPLY_FZONE_CALL + 5u, fzone_rel) != UIBUILD_PLOT_APPLY_FZONE_TARGET ||
        X4P(UIBUILD_PLOT_APPLY_CZONE_RET - 5u)[0] != 0xe8 ||
        X4REL(UIBUILD_PLOT_APPLY_CZONE_RET, czone_rel) != UIBUILD_PLOT_APPLY_CZONE_TARGET) {
        pin_failed_rva = UIBUILD_PLOT_APPLY;
        return 0;
    }
    memcpy(&dtor_rel, X4P(UIBUILD_PLOT_MAP_DTOR_CALL + 8u), 4);
    if (memcmp(X4P(UIBUILD_PLOT_MAP_DTOR_CALL), uibuild_plot_dtor_call_prefix,
               sizeof(uibuild_plot_dtor_call_prefix)) ||
        X4REL(UIBUILD_PLOT_MAP_DTOR_CALL + 12u, dtor_rel) != UIBUILD_PLOT_MAP_DTOR) {
        pin_failed_rva = UIBUILD_PLOT_MAP_DTOR_CALL;
        return 0;
    }
    if (!hash_ok(X4P(UIBUILD_PLOT_MAP_DTOR), UIBUILD_PLOT_MAP_DTOR_PIN, UIBUILD_PLOT_MAP_DTOR_SHA)) {
        pin_failed_rva = UIBUILD_PLOT_MAP_DTOR;
        return 0;
    }
    return 1;
}

static void __attribute__((noinline)) uibuild_plot_hook(void *behavior) {
    const uibuild_plot_apply_fn original = uibuild_plot_original();
    if (!behavior || !uibuild_armed || !(uirep_families & UIREP_FAMILY_BUILD) || uirep_stopped ||
        InterlockedCompareExchange(&uirep_replaying, 0, 0) ||
        InterlockedCompareExchange(&rid_probe_frame, 0, 0) || !uirep_local_phase()) {
        if (original) {
            original(behavior);
        }
        return;
    }
    unsigned char *const raw = (unsigned char *)behavior;
    uint8_t valid = 0;
    uint64_t station_id = 0, sector_id = 0;
    unsigned char plot_box[UIBUILD_PLOT_BOX_BYTES];
    unsigned char transform[UIBUILD_PLOT_XFORM_BYTES];
    if (!read_local(raw + UIBUILD_PLOT_OFF_VALID, &valid, sizeof(valid)) ||
        !read_local(raw + UIBUILD_PLOT_OFF_STATION, &station_id, sizeof(station_id))) {
        uibuild_note("MoveBuildPlot", "read");
        return;
    }
    if (!valid || !station_id) {
        /* Nothing to mutate: let X4's epilogue reset the behavior cleanly. */
        if (original) {
            original(behavior);
        }
        return;
    }
    if (!read_local(raw + UIBUILD_PLOT_OFF_SECTOR, &sector_id, sizeof(sector_id)) ||
        !read_local(raw + UIBUILD_PLOT_OFF_BOX, plot_box, sizeof(plot_box)) ||
        !read_local(raw + UIBUILD_PLOT_OFF_XFORM, transform, sizeof(transform))) {
        uibuild_note("MoveBuildPlot", "read");
    } else {
        (void)uibuild_capture_plot(station_id, sector_id, plot_box, transform);
    }
    /* Clear station_id so original jumps straight to epilogue (0xe0375e): resets +0x1100..+0x112f,
     * +0x10b0, +0x1130 on the local HoloMap behavior with zero simulation mutation. */
    uint64_t zero = 0;
    memcpy(raw + UIBUILD_PLOT_OFF_STATION, &zero, sizeof(zero));
    if (original) {
        original(behavior);
    }
}

static int uibuild_plot_install(void) {
    DWORD old, ignored;
    if (uibuild_plot_installed) {
        return 1;
    }
    if (!pnat_base ||
        memcmp(X4B(pnat_base, UIBUILD_PLOT_APPLY), uibuild_plot_apply_head,
               sizeof(uibuild_plot_apply_head))) {
        return 0;
    }
    if (!uibuild_plot_page && !(uibuild_plot_page = pslot_alloc_page())) {
        return 0;
    }
    const intptr_t delta =
            (intptr_t)(uibuild_plot_page + UIBUILD_PLOT_STUB) -
            (intptr_t)(X4B(pnat_base, UIBUILD_PLOT_APPLY) + 5);
    if (delta <= INT32_MIN + 0x10000 || delta >= INT32_MAX - 0x10000) {
        return 0;
    }
    if (!VirtualProtect(uibuild_plot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(uibuild_plot_page, 0xcc, 0x60);
    pview_abs_jump(uibuild_plot_page + UIBUILD_PLOT_STUB, (void *)uibuild_plot_hook);
    memcpy(uibuild_plot_page + UIBUILD_PLOT_TRAMPOLINE, uibuild_plot_apply_head,
           sizeof(uibuild_plot_apply_head));
    pview_abs_jump(uibuild_plot_page + UIBUILD_PLOT_TRAMPOLINE + sizeof(uibuild_plot_apply_head),
                   X4B(pnat_base, UIBUILD_PLOT_APPLY) + sizeof(uibuild_plot_apply_head));
    if (!VirtualProtect(uibuild_plot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), uibuild_plot_page, 0x60);
    const int32_t rel = (int32_t)delta;
    uibuild_plot_patched[0] = 0xe9;
    memcpy(uibuild_plot_patched + 1, &rel, 4);
    if (!pview_cas(UIBUILD_PLOT_APPLY, uibuild_plot_apply_head, uibuild_plot_patched, 5)) {
        return 0;
    }
    uibuild_plot_installed = 1;
    return 1;
}

static int uibuild_plot_intact(void) {
    if (!uibuild_plot_installed) {
        return 1;
    }
    return pnat_base && !memcmp(X4B(pnat_base, UIBUILD_PLOT_APPLY), uibuild_plot_patched, 5);
}

static void uibuild_plot_restore(void) {
    if (uibuild_plot_installed && pnat_base &&
        pview_cas(UIBUILD_PLOT_APPLY, uibuild_plot_patched, uibuild_plot_apply_head, 5)) {
        uibuild_plot_installed = 0;
    }
}

/* Replays a captured build-plot move inside the simulation frame using a stack-local behavior buffer. */
static void uibuild_plot_run(uint64_t station_id, uint64_t sector_id,
                             const unsigned char *plot_box, const unsigned char *transform) {
    const uibuild_plot_apply_fn original = uibuild_plot_original();
    const uibuild_plot_dtor_fn dtor = uibuild_plot_dtor_test
                                              ? uibuild_plot_dtor_test
                                              : (uibuild_plot_dtor_fn)(void *)X4P(UIBUILD_PLOT_MAP_DTOR);
    __attribute__((aligned(16))) unsigned char behavior[UIBUILD_PLOT_BEHAVIOR_SIZE];
    memset(behavior, 0, sizeof(behavior));
    /* Match BuildPlotPlacementMapBehavior constructor (+0x10c0): sentinel self-links at +0x00 and +0x20.
     * HoloMap* at +0x10 stays NULL so sub_e02fd0 skips all event listener registrations. */
    void **const map = (void **)(behavior + UIBUILD_PLOT_OFF_MAP);
    map[0] = map;
    map[4] = map;
    memcpy(behavior + UIBUILD_PLOT_OFF_STATION, &station_id, sizeof(station_id));
    memcpy(behavior + UIBUILD_PLOT_OFF_BOX, plot_box, UIBUILD_PLOT_BOX_BYTES);
    memcpy(behavior + UIBUILD_PLOT_OFF_SECTOR, &sector_id, sizeof(sector_id));
    memcpy(behavior + UIBUILD_PLOT_OFF_XFORM, transform, UIBUILD_PLOT_XFORM_BYTES);
    behavior[UIBUILD_PLOT_OFF_VALID] = 1;
    original(behavior);
    if (dtor) {
        dtor(map);
    }
}
