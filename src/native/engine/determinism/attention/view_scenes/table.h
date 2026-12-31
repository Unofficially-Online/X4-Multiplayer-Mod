/* View scenes, part: the table of scenes, kept at every latch. */

/* ---- The table of scenes ---- */

static void vsc_view_forget(void) {
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        vsc_view_entry[i] = -1;
        vsc_view_id[i] = 0;
    }
}
static unsigned vsc_blocked_now;
static int vsc_read_ok(void *p, uint64_t id) {
    uint64_t now = 0;
    return p && read_local((unsigned char *)p + 8, &now, 8) && now == id;
}
/* How many new scenes at the first frame (B is there): two for every slot but the first. All of them can leave
 * their sectors in one step (a load puts everybody back where they stood), and a scene that was left rests.
 * Tests only: X4LS_SCENE_START=0 to 9 is that number, and the table grows as ever (for a late join into a
 * grown one: with a seat still open those who play cannot use up the shipped number on purpose). */
static unsigned vsc_extra_count(void) {
    char text[8];
    unsigned n = pilot_slot_count > 2u ? 2u * (pilot_slot_count - 1u) - 1u : 2u;
    if (!vsc_spare_on) {
        n = pilot_slot_count > 4u ? pilot_slot_count - 2u : 2u;
    } else if (GetEnvironmentVariableA("X4LS_SCENE_START", text, sizeof(text)) == 1 && text[0] >= '0' &&
               text[0] <= '9') {
        n = (unsigned)(text[0] - '0');
    }
    return n < VSC_TABLE ? n : VSC_TABLE;
}
/* Read when the scenes are made; on unless it is "0": X4LS_SCENE_A_KEEP (answer.h vsc_a_keeps_sector),
 * X4LS_SCENE_SPARE (the scenes beyond one per player: vsc_extra_count, vsc_grow), X4MP_SCENE_SYNC (below). */
static int vsc_switch_read(const char *name) {
    char text[8];
    const DWORD n = GetEnvironmentVariableA(name, text, sizeof(text));
    return !(n == 1 && text[0] == '0');
}
/* X4's constructor writes every field of a scene but one, +0x4b: "in the next step every body goes to where
 * its owner is". It stays what the memory held before, another byte on every PC. X4's own A and B have it
 * from the session's first step (physics/shape_order, sync_first); these had not. A new scene's first step
 * sets its clock alone, the second reads the byte: set, a dock area's sensor (X4 makes it in its zone's
 * frame, not in the scene's) goes to its dock; clear, it stays off by the two zones' distance. So a ship on
 * its approach touched the dock on one PC and not on the next, and flew at another speed. Set on every PC.
 * X4MP_SCENE_SYNC=0: as before. */
static void vsc_scene_sync(unsigned char *scene) {
    vsc_sync_found += scene[X4_OFF_PHYSICS_SCENE_SYNC_BODIES] != 0;
    if (vsc_switch_read("X4MP_SCENE_SYNC")) {
        scene[X4_OFF_PHYSICS_SCENE_SYNC_BODIES] = 1;
        ++vsc_synced;
    }
}
/* Into the note file: this PC's own number, how many of the scenes made so far had the byte set by chance. */
static void vsc_sync_note(void) {
    char row[96];
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE SCENE_SYNC set=%llu found=%llu\r\n",
                           (unsigned long long)vsc_synced, (unsigned long long)vsc_sync_found);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* B from the image, C, D (E..) new. Frame thread, first frame. */
static void *vsc_new_scene(void) {
    void *self = rid_allocate(0x50);
    if (!self) {
        return NULL;
    }
    vsc_name_t name;
    memset(&name, 0, sizeof(name));
    memcpy(name.text, "Cutscene", 8);
    name.size = 8;
    name.capacity = 15;
    void *const scene = (vsc_ctor_native ? vsc_ctor_native : (vsc_ctor_fn)(void *)(X4P(VSC_CTOR)))(
            self, &name, 0, VSC_BODIES, VSC_BODIES, VSC_BODIES);
    if (scene) {
        vsc_scene_sync(scene);
    }
    return scene;
}
static int vsc_create(void) {
    void *b = NULL;
    if (!read_local(X4P(VSC_SCENE_B), &b, 8) || !b) {
        return 0;
    }
    vsc_spare_on = vsc_switch_read("X4LS_SCENE_SPARE");
    void *made[VSC_TABLE];
    const unsigned n = vsc_extra_count();
    for (unsigned i = 0; i < n; i++) {
        if (!(made[i] = vsc_new_scene())) {
            return 0;
        }
    }
    if (!x4sown_rides_make(pilot_slot_count, vsc_new_scene, vsc_extra + VSC_TABLE)) {
        return 0;
    }
    memset(vsc_entries, 0, sizeof(vsc_entries));
    vsc_entries[0].scene = b;
    vsc_view_forget();
    memset(&vsc_a, 0, sizeof(vsc_a));
    read_local(X4P(VSC_SCENE_A), &vsc_a.scene, 8);
    for (unsigned i = 0; i < n; i++) {
        vsc_entries[1 + i].scene = made[i];
        vsc_extra[i] = made[i];
    }
    vsc_a_keep_on = vsc_switch_read("X4LS_SCENE_A_KEEP");
    vsc_sync_note();
    vsc_created = 1;
    return 1;
}
/* No body left in a scene: its PhysicsSystem (scene+0x20) counts none (+0x28) and has none in its
 * active list (+0x680), the physics trace's num= and bodies=. Unreadable is not empty. */
static int vsc_empty(void *scene) {
    unsigned char *system = NULL;
    uint32_t num = 1;
    uint64_t active = 1;
    return scene && read_local((unsigned char *)scene + 0x20, &system, 8) && system &&
           x4_physics_system_read_body_count_at(system, &num, 4) && read_local(system + 0x680, &active, 8) &&
           !num && !active;
}
/* 0 held, still waiting or no scene (an entry beyond vsc_extra_count), 1 free (never used or the grace over),
 * 2 free early (released and empty). */
static int vsc_free(const vsc_entry_t *e, uint64_t tick) {
    if (e->sector || !e->scene) {
        return 0;
    }
    if (!e->released || tick >= e->released + VSC_GRACE) {
        return 1;
    }
    return vsc_empty(e->scene) ? 2 : 0;
}
/* The entry that served the holder `id` at the last latch, -1 none. By its ID: a view left out moves the later ones up. */
static int vsc_entry_was(uint64_t id) {
    for (unsigned i = 0; id && i < VIEW_MAX; i++) {
        if (vsc_view_id[i] == id && vsc_view_entry[i] >= 0 && (unsigned)vsc_view_entry[i] < VSC_ENTRIES) {
            return vsc_view_entry[i];
        }
    }
    return -1;
}
/* One more scene, when every one is held or rests: its entry, VSC_ENTRIES when the table is full or X4 makes
 * none. A sector without a scene has no floor and no hull, for good: what is in it asks once, as its level
 * rises. */
static unsigned vsc_grow(void) {
    unsigned k = 1;
    while (k < VSC_ENTRIES && vsc_entries[k].scene) {
        ++k;
    }
    if (!vsc_spare_on || !vsc_created || k == VSC_ENTRIES || !(vsc_extra[k - 1] = vsc_new_scene())) {
        return VSC_ENTRIES;
    }
    vsc_entries[k].scene = vsc_extra[k - 1];
    ++vsc_grown;
    vsc_sync_note();
    return k;
}
/* The scene for `sector`: the one that still rests from it, for what stands there is in it and does not ask
 * again (*how 3); else the first that is free (B first; *how as vsc_free), while the PCs share the sectors out only one
 * with nothing in it; VSC_ENTRIES when none is. */
static unsigned vsc_first_free(void *sector, uint64_t tick, int *how) {
    unsigned k = 0;
    for (; vsc_spare_on && sector && k < VSC_ENTRIES; k++) {
        const vsc_entry_t *const e = &vsc_entries[k];
        if (e->scene && !e->sector && e->released && e->left == sector) {
            *how = 3;
            return k;
        }
    }
    k = 0;
    while (k < VSC_ENTRIES &&
           (!(*how = vsc_free(&vsc_entries[k], tick)) ||
            !x4sown_scene_may_take(!vsc_entries[k].released || vsc_empty(vsc_entries[k].scene)))) {
        ++k;
    }
    return k;
}
/* When vsc_first_free has none and no more can be made: the first that is free, whatever still stands in it. */
static unsigned vsc_last_free(uint64_t tick, int *how) {
    unsigned k = 0;
    while (k < VSC_ENTRIES && !(*how = vsc_free(&vsc_entries[k], tick))) {
        ++k;
    }
    if (k < VSC_ENTRIES) {
        x4sown_scene_taken_full();
    }
    return k;
}
/* The table for this frame, from all who hold a scene (left_out.h); home is view point 1's sector (A's). */
static int vsc_a_pin_from(void *scene, void *next);
/* On returning from a spacesuit the latched suit can lose its parent before the ship replaces it.
 * A still holds the zone and all its bodies. Treating that sector as foreign even for one query
 * gives a second player there a new scene, which the next latch keeps for both players. The
 * walkers then leave A, but their floors stay behind. Use the held zone only in this gap. */
static void *vsc_home_sector(void *home) {
    if (home || !vsc_anchor_latch || !vsc_a.scene || vsc_a.sector) {
        return home;
    }
    void *zone = NULL;
    return x4_physics_scene_read_anchor_at(vsc_a.scene, &zone, sizeof(zone))
                   ? rc_ancestor(zone, X4_CLASS_SECTOR)
                   : NULL;
}
/* How many scenes no player is in the sector of still have something in them: a number for the log. */
static uint32_t vsc_resting(void) {
    uint32_t n = vsc_a.sector && !vsc_a.point && !vsc_empty(vsc_a.scene);
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        const vsc_entry_t *const e = &vsc_entries[k];
        n += e->released && !e->point && !vsc_empty(e->scene);
    }
    return n;
}
static void vsc_latch_home(uint64_t tick, void *current) {
    void *const home = vsc_home_sector(current);
    vsc_arrival_room = NULL; /* the arrival is the latched view point's from here (vsc_arrival_note) */
    void *points[VIEW_MAX], *sectors[VIEW_MAX], *own[VIEW_MAX], *in[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    memset(sectors, 0, sizeof(sectors));
    memset(own, 0, sizeof(own));
    const unsigned count = vsc_holders(points, ids);
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        vsc_entries[k].point = NULL;
    }
    vsc_a.point = NULL;
    /* 'latch': view point 1 is no longer in A's anchor sector and another view point stays there: A is pinned
     * to that sector before the table is built, as X4's camera call would have been met in 'native'. */
    if (vsc_anchor_latch && vsc_a.scene && !vsc_a.sector && home && vsc_a_pin_from(vsc_a.scene, home)) {
        ++vsc_pins_latch;
    }
    /* View point 1's sector is X4's own A's, unless the table holds that sector (it had a scene before view
     * point 1 came) or A is pinned to another sector (then view point 1's needs a table scene like any
     * other). */
    int home_native = home != NULL;
    for (unsigned k = 0; home && k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].sector == home) {
            home_native = 0;
        }
    }
    if (vsc_a.sector && vsc_a.sector != home) {
        home_native = 0;
    }
    /* Who still holds a scene: the first view point in slot order. The others in a held sector need nothing
     * more. */
    for (unsigned i = 0; i < count; i++) {
        sectors[i] = i ? (vsc_read_ok(points[i], ids[i]) ? rc_ancestor(points[i], 0x58) : NULL) : home;
        in[i] = sectors[i];
        /* A's, pinned. */
        if (sectors[i] && vsc_a.sector && sectors[i] == vsc_a.sector) {
            if (!vsc_a.point) {
                vsc_a.point = points[i];
                vsc_a.view = i;
            }
            sectors[i] = NULL;
        }
        if (home_native && sectors[i] == home) {
            sectors[i] = NULL;
        }
        own[i] = sectors[i];
        if (!sectors[i]) {
            continue;
        }
        for (unsigned k = 0; k < VSC_ENTRIES; k++) {
            if (vsc_entries[k].sector == sectors[i]) {
                if (!vsc_entries[k].point) {
                    vsc_entries[k].point = points[i];
                    vsc_entries[k].view = i;
                    if (!i && vsc_view_entry[0] != (int)k) {
                        ++vsc_keeps;
                    }
                }
                sectors[i] = NULL;
                break;
            }
        }
    }
    /* A goes back to X4 when nobody is left in its sector, or when view point 1 is in it again. While the PCs share
     * the sectors out it rests there first until it is empty (perf/sector_owner/left_out.rs). */
    if (vsc_a.sector &&
        (vsc_a.sector == home || (!vsc_a.point && !x4sown_scene_rests(vsc_empty(vsc_a.scene))))) {
        vsc_a.sector = NULL;
        vsc_a.point = NULL;
        ++vsc_unpins;
    }
    /* A view point whose sector's scene nobody holds any more and whose new sector has none: the scene goes
     * with it, unless it rests where it is: then it is given back below and the new sector gets one of its own. */
    for (unsigned i = 1; i < count; i++) {
        const int k = vsc_entry_was(ids[i]);
        if (!sectors[i] || k < 0) {
            continue;
        }
        vsc_entry_t *const e = &vsc_entries[k];
        int held = 0;
        if (!e->sector || e->point) {
            continue;
        }
        for (unsigned j = 0; j < VSC_ENTRIES; j++) {
            held |= vsc_entries[j].sector == sectors[i];
        }
        if (held || x4sown_scene_rests(vsc_empty(e->scene))) {
            continue;
        }
        e->point = points[i];
        e->view = i;
        e->released = 0;
        MemoryBarrier();
        e->sector = sectors[i];
        ++vsc_follows;
    }
    /* Nobody in it any more: back to the pool once empty, after the grace at the latest. */
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].sector && !vsc_entries[k].point) {
            vsc_entries[k].left = vsc_entries[k].sector;
            vsc_entries[k].sector = NULL;
            vsc_entries[k].released = tick;
            ++vsc_releases;
        }
    }
    /* New sectors, in slot order, to the first free scene (B first). */
    vsc_blocked_now = 0;
    for (unsigned i = 0; i < count; i++) {
        if (!sectors[i]) {
            continue;
        }
        int held = 0;
        for (unsigned k = 0; k < VSC_ENTRIES; k++) {
            held |= vsc_entries[k].sector == sectors[i];
        }
        if (held) {
            continue;
        }
        int free = 0;
        unsigned k = vsc_first_free(sectors[i], tick, &free);
        if (k == VSC_ENTRIES && (k = vsc_grow()) == VSC_ENTRIES &&
            (k = vsc_last_free(tick, &free)) == VSC_ENTRIES) {
            ++vsc_blocked_now;
            continue;
        }
        if (free == 2) {
            ++vsc_early;
        }
        vsc_returns += free == 3;
        vsc_entries[k].point = points[i];
        vsc_entries[k].view = i;
        vsc_entries[k].released = 0;
        MemoryBarrier();
        vsc_entries[k].sector = sectors[i];
        ++vsc_assigns;
    }
    if (vsc_blocked_now) {
        ++vsc_blocked_ticks;
    }
    /* One stays free for who arrives inside a step (answer.h vsc_lazy_scene). */
    int spare = 0;
    if (vsc_first_free(NULL, tick, &spare) == VSC_ENTRIES) {
        (void)vsc_grow();
    }
    vsc_view_forget();
    for (unsigned i = 0; i < count; i++) {
        void *scene = in[i] && !own[i] ? vsc_a.scene : NULL; /* in A's sector, X4's own or pinned */
        for (unsigned k = 0; own[i] && k < VSC_ENTRIES; k++) {
            if (vsc_entries[k].sector == own[i]) {
                vsc_view_entry[i] = (int)k;
                vsc_view_id[i] = ids[i];
                scene = vsc_entries[k].scene;
                break;
            }
        }
        if (in[i]) {
            x4sown_scene_held(i, points[i], scene, i >= view_count);
        }
    }
    x4sown_scenes_resting(vsc_resting());
}
static void vsc_latch(uint64_t tick) {
    vsc_latch_home(tick, rc_view_sector58);
}
