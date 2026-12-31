#ifndef OWN_SNAP_OPENED_OF_H
#define OWN_SNAP_OPENED_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What the step check reads of the ships of a sector that has opened (perf/sector_owner/opened.rs) ----
 * The check's own reading (diagnostics/motion_digest.h), of every ship in the sector's zones and highways, near a player or far:
 * one number for each and the check's flags. The step's hash and its ring have none of it. */
extern void x4sown_opened_ship(uint64_t space, uint64_t key, uint64_t hash, uint32_t flags);
static int own_snap_opened_ship(unsigned char *child, void *context) {
    const uint64_t space = *(const uint64_t *)context;
    uintptr_t vtable = 0;
    uint64_t runtime = 0;
    if (!mdg_read(child, &vtable, 8) || vtable < (uintptr_t)image || vtable >= (uintptr_t)X4P(0x6fa9000u) ||
        !mdg_is_ship((uint32_t)(X4R(vtable))) || !mdg_live_known(child, &runtime)) {
        return 1;
    }
    mdg_row r;
    memset(&r, 0, sizeof(r));
    r.key = mdg_key(runtime);
    r.space = space;
    r.type = (uint32_t)(X4R(vtable));
    r.flags = MDG_FLAG_SLICE;
    mdg_motion(child, &r);
    x4sown_opened_ship(space, r.key, mdg_row_hash(&r), r.flags);
    return 1;
}
static int own_snap_opened_space(unsigned char *child, void *context) {
    uint64_t runtime = 0;
    uint32_t type = 0;
    (void)context;
    if (mdg_live(child, &runtime, &type) && mdg_is_space(type)) {
        uint64_t space = mdg_key(runtime);
        (void)mdg_children(child, own_snap_opened_ship, &space);
    }
    return 1;
}
/* 0: the check cannot read here. The ships in tow it counts stay those of the check itself (SOLVER_INIT, tow_read). */
static int32_t own_snap_opened_read(uintptr_t sector) {
    if (!mdg_arm()) {
        return 0;
    }
    const LONG64 read = tow_read, idle = tow_idle;
    const int children = mdg_children((unsigned char *)sector, own_snap_opened_space, NULL);
    InterlockedExchange64(&tow_read, read);
    InterlockedExchange64(&tow_idle, idle);
    return children >= 0;
}
typedef struct {
    int32_t (*read)(uintptr_t sector);
} own_snap_opened_doors; /* perf/sector_owner/opened.rs Doors */
extern void x4sown_opened_by(const own_snap_opened_doors *doors);
#endif
#endif
