/* Every player's own superhighway (determinism/navigation/highway_players.h): a highway's player is X4's when
 * its ship is in it, else the slot 2..N ship it recorded (first come), else the first seated slot ship in it;
 * the camera calls of its scene, booster and controllers answer that ship, the add / remove tests answer the
 * recorded slot ship as X4's player's, the flight model's ID test the player's ID; slots 2, 3 and 8; many
 * laps of two highway chains with no remove at the far ends (records of a highway's player hold only while it
 * rides); a take of a ship's controls (the ship is its player's from the start, traffic leaves the scene first);
 * the sites by CAS, the tick check, another module's view. */
static unsigned char tdhwp_vt[8], tdhwp_other_vt[8];
static unsigned char *tdhwp_ships[PILOT_SLOTS + 1], *tdhwp_native;
static unsigned char *tdhwp_slot(unsigned k) {
    return k <= PILOT_SLOTS ? tdhwp_ships[k] : NULL;
}
static void **tdhwp_native_fn(void *unused, void **out) {
    (void)unused;
    *out = tdhwp_native;
    return out;
}
static uint64_t tdhwp_native_id(void *unused) {
    (void)unused;
    uint64_t id = 0;
    if (tdhwp_native) {
        memcpy(&id, tdhwp_native + 8, 8);
    }
    return id;
}
/* X4's call for its player's ship: back into the highway, which asks whether the scene's player is in it, and whether the
 * ship is its player's; a ship that is not joins the traffic again while such a player is there. */
static unsigned tdhwp_left_scenes;
static int tdhwp_stays; /* the ship does not come out */
static void tdhwp_leave_scene(void *scene, void *ship) {
    void *out = NULL, *highway = NULL, *in = NULL;
    tdhwp_left_scenes++;
    memcpy(&highway, (unsigned char *)scene + X4_OFF_COMPONENT_PARENT, 8);
    memcpy((unsigned char *)ship + X4_OFF_COMPONENT_PARENT, &highway, 8);
    hwp_out_rule(HWP_SITE_IN_SCENE, NULL, &in, scene, NULL);
    void *up = in ? *(void **)((unsigned char *)in + X4_OFF_COMPONENT_PARENT) : NULL;
    hwp_out_rule(10, NULL, &out, ship, highway);
    if (((up == highway || up == scene) && out != ship) || tdhwp_stays) {
        memcpy((unsigned char *)ship + X4_OFF_COMPONENT_PARENT, &scene, 8);
    }
}
/* X4's own hand-over of a ship to the scene's traffic. */
static void *tdhwp_handed[2];
static void tdhwp_add_scene(void *scene, void *ship) {
    tdhwp_handed[0] = scene;
    tdhwp_handed[1] = ship;
}
/* The ship each player is aboard, for hwp_aboard. */
static unsigned char *tdhwp_aboard[PILOT_SLOTS + 1];
static unsigned char *tdhwp_aboard_ship(unsigned k) {
    return tdhwp_aboard[k];
}
/* X4's class question of a ship's and a room's vtable. */
static unsigned char tdhwp_is_ship(void *self, int cls) {
    (void)self;
    return cls == PFSLOT_SHIP_CLASS;
}
static unsigned char tdhwp_is_room(void *self, int cls) {
    (void)self;
    return cls == X4_CLASS_ID_ROOM;
}
static void test_highway_players(void) {
    static unsigned char highway[0x700], other_highway[0x700], scene[0x100], booster[0x100],
            controller[0x100], zone[0x100];
    static unsigned char ships[PILOT_SLOTS + 1][0x100], npc[0x100];
#define TDHWP_PUT(buffer, offset, value)                      \
    do {                                                      \
        void *v_ = (void *)(value);                           \
        memcpy((unsigned char *)(buffer) + (offset), &v_, 8); \
    } while (0)
    void *const vt = tdhwp_vt, *const ovt = tdhwp_other_vt;
    memset(highway, 0, sizeof(highway));
    memcpy(highway, &vt, 8);
    TDHWP_PUT(highway, HWP_SCENE, scene);
    const int32_t with_scene = HWP_SCENE_LEVEL, without = HWP_SCENE_LEVEL - 1;
    memcpy(highway + X4_OFF_COMPONENT_ATTENTION, &with_scene, 4);
    memset(other_highway, 0, sizeof(other_highway));
    memcpy(other_highway, &vt, 8);
    memset(scene, 0, sizeof(scene));
    memcpy(scene, &ovt, 8);
    TDHWP_PUT(scene, X4_OFF_COMPONENT_PARENT, highway);
    memset(booster, 0, sizeof(booster));
    memcpy(booster, &ovt, 8);
    TDHWP_PUT(booster, X4_OFF_COMPONENT_PARENT, scene);
    memset(controller, 0, sizeof(controller));
    TDHWP_PUT(controller, X4_OFF_COMPONENT_PARENT, scene);
    memset(zone, 0, sizeof(zone));
    memcpy(zone, &ovt, 8);
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        memset(ships[k], 0, sizeof(ships[k]));
        memcpy(ships[k], &ovt, 8);
        uint64_t id = 0x3f200u + k;
        memcpy(ships[k] + 8, &id, 8);
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, zone);
    }
    memset(npc, 0, sizeof(npc));
    memcpy(npc, &ovt, 8);
    {
        uint64_t id = 0x3f2ffu;
        memcpy(npc + 8, &id, 8);
    }
    TDHWP_PUT(npc, X4_OFF_COMPONENT_PARENT, highway);
    memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
    const hwp_out_fn saved_camera = hwp_fn.camera, saved_ship = hwp_fn.ship;
    const hwp_id_fn saved_id = hwp_fn.id;
    const unsigned char *const saved_vt = hwp_fn.highway_vt;
    unsigned char *const saved_slot1 = pilot_slots[0].object;
    hwp_fn.camera = tdhwp_native_fn;
    hwp_fn.ship = tdhwp_native_fn;
    hwp_fn.id = tdhwp_native_id;
    hwp_fn.highway_vt = tdhwp_vt;
    hwp_slot_ship = tdhwp_slot;
    pilot_slots[0].object = ships[1];
    tdhwp_native = ships[1];
    memset(hwp_records, 0, sizeof(hwp_records));
    hwp_installed = 1;
    hwp_calls[0] = hwp_calls[1] = hwp_calls[2] = 0;
    hwp_follow = hwp_players = hwp_ids = hwp_recorded_count = hwp_released = hwp_full = hwp_no_highway =
            hwp_stale = hwp_shared = 0;
    const unsigned slots[3] = {2, 3, 8};
    for (unsigned j = 0; j < 3; j++) {
        const unsigned k = slots[j],
                       l = j == 2 ? 2
                                  : k + 1; /* slot k rides the highway; slot l (another slot) comes later */
        void *out = NULL;
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
        tdhwp_ships[k] = ships[k];
        tdhwp_ships[l] = ships[l];
        /* no slot ship in the highway: X4's answers */
        assert(hwp_out_rule(0, NULL, &out, scene, NULL) == &out && out == ships[1]);
        /* slot k's ship in the highway (not yet recorded): every camera call of the scene,
         * booster, controllers is slot k's */
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, highway);
        for (unsigned i = 0; i < 9; i++) {
            unsigned char *ctx = hwp_sites[i].ctx == HWP_CTX_CONTROLLER ? controller
                                 : i == 2                               ? booster
                                                                        : scene;
            out = NULL;
            assert(hwp_out_rule(i, NULL, &out, ctx, NULL) == &out && out == ships[k]);
        }
        out = NULL;
        assert(hwp_out_rule(9, NULL, &out, scene, NULL) == &out && out == ships[k]); /* the traffic density */
        /* a ship of another highway's scene: X4's */
        {
            static unsigned char far_scene[0x100];
            memset(far_scene, 0, sizeof(far_scene));
            memcpy(far_scene, &ovt, 8);
            TDHWP_PUT(far_scene, X4_OFF_COMPONENT_PARENT, other_highway);
            out = NULL;
            hwp_out_rule(0, NULL, &out, far_scene, NULL);
            assert(out == ships[1]);
        }
        /* no highway above the context: X4's, counted */
        {
            const LONG64 none = hwp_no_highway;
            out = NULL;
            hwp_out_rule(0, NULL, &out, zone, NULL);
            assert(out == ships[1] && hwp_no_highway == none + 1);
        }
        /* slot k enters: recorded, answered as X4's player's ship (the scene's
         * player); the NPC stays traffic */
        out = NULL;
        hwp_out_rule(10, NULL, &out, ships[k], highway);
        assert(out == ships[k] && hwp_record_of(highway) == ships[k]);
        out = NULL;
        hwp_out_rule(10, NULL, &out, npc, highway);
        assert(out == ships[1]);
        /* the scene's start (slot 701) asks again: the same answer */
        out = NULL;
        hwp_out_rule(12, NULL, &out, ships[k], highway);
        assert(out == ships[k]);
        /* slot l enters the same highway (header, two players in one highway): X4's player's ship too,
         * never the scene's traffic, at slot 129 and at the scene's start; not recorded (slot k stays the
         * scene's player: the camera slot k's) */
        TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, highway);
        {
            const LONG64 shared = hwp_shared, players = hwp_players;
            out = NULL;
            hwp_out_rule(10, NULL, &out, ships[l], highway);
            assert(out == ships[l] && hwp_record_of(highway) == ships[k]);
            out = NULL;
            hwp_out_rule(12, NULL, &out, ships[l], highway);
            assert(out == ships[l] && hwp_record_of(highway) == ships[k]);
            assert(hwp_shared == shared + 2 && hwp_players == players);
        }
        out = NULL;
        hwp_out_rule(0, NULL, &out, scene, NULL);
        assert(out == ships[k]);
        out = NULL;
        hwp_out_rule(12, NULL, &out, npc, highway);
        assert(out == ships[1]); /* the NPC: the scene's traffic, as X4's */
        /* the flight model: slot k's ID and slot l's are the player's (each rides
         * as X4's player), the NPC's not */
        {
            uint64_t id = 0;
            memcpy(&id, ships[k] + 8, 8);
            assert(hwp_id_rule(13, NULL, id) == id);
            memcpy(&id, ships[l] + 8, 8);
            assert(hwp_id_rule(14, NULL, id) == id);
            memcpy(&id, npc + 8, 8);
            assert(hwp_id_rule(13, NULL, id) == 0x3f201u);
        }
        /* a slot ship out of every highway: X4's ID */
        {
            uint64_t id = 0;
            TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, zone);
            memcpy(&id, ships[l] + 8, 8);
            assert(hwp_id_rule(14, NULL, id) == 0x3f201u);
            TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, highway);
        }
        /* slot l, had it been the traffic (parented to the scene), leaves: it was not the recorded player
         * (X4's: traffic removed); slot k leaves: the record goes */
        TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, scene);
        out = NULL;
        hwp_out_rule(11, NULL, &out, ships[l], highway);
        assert(out == ships[1] && hwp_record_of(highway) == ships[k]);
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, zone);
        out = NULL;
        hwp_out_rule(11, NULL, &out, ships[k], highway);
        assert(out == ships[k] && !hwp_record_of(highway));
        /* now slot l, still in the scene, is the first slot ship in it: the camera
         * follows it, its next entry records it */
        out = NULL;
        hwp_out_rule(5, NULL, &out, controller, NULL);
        assert(out == ships[l]);
        /* X4's own player in the highway (the live failure of 3 Dec, localhw: player 1 in, player 2 the same
         * highway 10 s later): the scene's answers are X4's, no slot ship is recorded, and slot l rides
         * beside it as X4's player's ship (not the scene's traffic) with the player's flight model */
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, highway);
        TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, highway);
        out = NULL;
        hwp_out_rule(0, NULL, &out, scene, NULL);
        assert(out == ships[1]);
        out = NULL;
        hwp_out_rule(10, NULL, &out, ships[l], highway);
        assert(out == ships[l] && !hwp_record_of(highway));
        out = NULL;
        hwp_out_rule(12, NULL, &out, ships[l], highway);
        assert(out == ships[l] && !hwp_record_of(highway));
        out = NULL;
        hwp_out_rule(12, NULL, &out, ships[1], highway);
        assert(out == ships[1]);
        out = NULL;
        hwp_out_rule(5, NULL, &out, controller, NULL);
        assert(out == ships[1]);
        {
            uint64_t id = 0;
            memcpy(&id, ships[l] + 8, 8);
            assert(hwp_id_rule(13, NULL, id) == id);
            memcpy(&id, ships[1] + 8, 8);
            assert(hwp_id_rule(13, NULL, id) == id);
        }
        /* X4's player rides on (out of the highway): slot l, still in it, is the scene's player now */
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, zone);
        out = NULL;
        hwp_out_rule(0, NULL, &out, scene, NULL);
        assert(out == ships[l]);
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, zone);
        TDHWP_PUT(ships[l], X4_OFF_COMPONENT_PARENT, zone);
    }
    /* A ship enters behind the first rider. The scene and entry tests must agree across cameras. */
    {
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
        hwp_installed = 1;
        tdhwp_ships[2] = ships[2];
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, highway);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
        hwp_camera_local = 0;
        hwp_local_mask = 0;
        unsigned char *const cameras[4] = {ships[1], NULL, ships[2],
                                           npc}; /* npc: in the highway (its parent), a camera target */
        for (unsigned c = 0; c < 4; c++) {
            void *out = NULL;
            tdhwp_native = cameras[c];
            hwp_out_rule(1, NULL, &out, scene, NULL);
            assert(out == ships[1]); /* slot 684: slot 1 rides this scene's highway */
            for (unsigned i = 0; i < 9; i++) {
                unsigned char *ctx = hwp_sites[i].ctx == HWP_CTX_CONTROLLER ? controller
                                     : i == 2                               ? booster
                                                                            : scene;
                out = NULL;
                hwp_out_rule(i, NULL, &out, ctx, NULL);
                assert(out == ships[1]);
            }
            out = NULL;
            hwp_out_rule(10, NULL, &out, npc, highway);
            assert(out == ships[1]); /* the NPC is not X4's player's: traffic */
        }
        assert(hwp_camera_local > 0 && (hwp_local_mask & 2) && hwp_last_local_tick >= 0);
        /* With no riders, every camera sees the first ship outside the highway. */
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, zone);
        for (unsigned c = 0; c < 4; c++) {
            void *out = NULL;
            tdhwp_native = cameras[c];
            hwp_out_rule(1, NULL, &out, scene, NULL);
            assert(out == ships[1]);
        }
        /* slot 2 rides it, slot 1 elsewhere: slot 2 on every client (its own camera, slot 1's, none) */
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, highway);
        for (unsigned c = 0; c < 4; c++) {
            void *out = NULL;
            tdhwp_native = cameras[c];
            hwp_out_rule(1, NULL, &out, scene, NULL);
            assert(out == ships[2]);
            out = NULL;
            hwp_out_rule(10, NULL, &out, npc, highway);
            assert(out == ships[1]);
        } /* the NPC: X4's player's ship is slot 1's */
        /* With both ships riding, slot order decides the answer on every client. */
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, highway);
        for (unsigned c = 0; c < 4; c++) {
            void *out = NULL;
            tdhwp_native = cameras[c];
            hwp_out_rule(1, NULL, &out, scene, NULL);
            assert(out == ships[1]);
            out = NULL;
            hwp_out_rule(10, NULL, &out, npc, highway);
            assert(out == ships[1]);
            out = NULL;
            hwp_out_rule(10, NULL, &out, ships[2], highway);
            assert(out == ships[2]);
        }
        {
            char row[512];
            assert(hwp_status(row, sizeof(row)) && strstr(row, " camera_local=") &&
                   strstr(row, " last_local=10:"));
        }
        /* slot 1 not resolved (or dead): X4's answer stands */
        pilot_slots[0].object = NULL;
        tdhwp_native = ships[2];
        {
            void *out = NULL;
            hwp_out_rule(10, NULL, &out, npc, highway);
            assert(out == ships[2]);
        }
        pilot_slots[0].object = ships[1];
        tdhwp_native = ships[1];
        TDHWP_PUT(ships[1], X4_OFF_COMPONENT_PARENT, zone);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
    }
    /* off: X4's answers */
    hwp_installed = 0;
    {
        void *out = NULL;
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, highway);
        tdhwp_ships[2] = ships[2];
        hwp_out_rule(0, NULL, &out, scene, NULL);
        assert(out == ships[1]);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
    }
    {
        char row[512];
        assert(hwp_status(row, sizeof(row)) && !strncmp(row, "installed=0 calls=", 18) &&
               strstr(row, " players=") && strstr(row, " shared=") && strstr(row, " why=- check=-"));
    }
    /* The live failure of 3 Dec (header): players 2 and 3 ride a chain of highways in opposite directions,
     * many laps. X4 never calls slot 130's site for a highway's player (it stays under the highway, not the
     * scene), so each ride ends with the ship re-parented to a zone and no remove. Every entry must still
     * take the entering slot ship as its highway's player (never the scene's traffic), the table must never
     * fill, and at most the riding ships' records hold at once. */
    {
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
        hwp_installed = 1;
        tdhwp_ships[2] = ships[2];
        tdhwp_ships[3] = ships[3];
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
        TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, zone);
        enum {
            CHAIN = 9,
            LAPS = 4
        }; /* tonight's chains had 9 and 7 highways: 4 laps are 2 x 36 rides, more than twice the table */
        static unsigned char chain[2][CHAIN][0x700], chain_scene[2][CHAIN][0x100];
        for (unsigned d = 0; d < 2; d++) {
            for (unsigned i = 0; i < CHAIN; i++) {
                memset(chain[d][i], 0, sizeof(chain[d][i]));
                memcpy(chain[d][i], &vt, 8);
                TDHWP_PUT(chain[d][i], HWP_SCENE, chain_scene[d][i]);
                memset(chain_scene[d][i], 0, sizeof(chain_scene[d][i]));
                memcpy(chain_scene[d][i], &ovt, 8);
                TDHWP_PUT(chain_scene[d][i], X4_OFF_COMPONENT_PARENT, chain[d][i]);
            }
        }
        const LONG64 full0 = hwp_full, stale0 = hwp_stale, recorded0 = hwp_recorded_count,
                     released0 = hwp_released;
        unsigned rides = 0;
        for (unsigned lap = 0; lap < LAPS; lap++) {
            for (unsigned step = 0; step < CHAIN; step++) {
                for (unsigned p = 0; p < 2; p++) {
                    /* player 2 forward on chain 0, player 3 backward on chain 1
                     * (the reverse direction's highways) */
                    unsigned char *const ship = ships[2 + p], *const h =
                                                                      chain[p][p ? CHAIN - 1 - step : step];
                    TDHWP_PUT(ship, X4_OFF_COMPONENT_PARENT, h);
                    void *out = NULL;
                    hwp_out_rule(10, NULL, &out, ship, h);
                    assert(out == ship &&
                           hwp_record_of(h) == ship); /* the highway's player, not its traffic */
                    out = NULL;
                    hwp_out_rule(12, NULL, &out, ship, h);
                    assert(out == ship); /* the scene's start asks again: the same */
                    out = NULL;
                    hwp_out_rule(0, NULL, &out, chain_scene[p][p ? CHAIN - 1 - step : step], NULL);
                    assert(out == ship); /* its scene follows it */
                    {
                        uint64_t id = 0;
                        memcpy(&id, ship + 8, 8);
                        assert(hwp_id_rule(13, NULL, id) == id);
                    } /* its flight model */
                    TDHWP_PUT(
                            ship, X4_OFF_COMPONENT_PARENT,
                            zone); /* the far end: X4 moves the ship out, no slot 130 for a highway's player */
                    assert(!hwp_record_of(h)); /* the record no longer holds */
                    rides++;
                }
            }
        }
        assert(rides == 2u * CHAIN * LAPS && rides > 2u * HWP_RECORDS);
        assert(hwp_full == full0 && hwp_released == released0 && hwp_recorded_count == recorded0 + rides &&
               hwp_stale > stale0);
        {
            char row[512];
            assert(hwp_status(row, sizeof(row)) && strstr(row, " live=0 entries=") &&
                   strstr(row, " table_full=0 ") && strstr(row, " stale="));
        }
        /* a highway player 2 rode before (its entry stale, naming player 2):
         * player 3 entering it is its player */
        {
            unsigned char *const h = chain[0][0];
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, h);
            void *out = NULL;
            hwp_out_rule(10, NULL, &out, ships[2], h);
            assert(out == ships[2]);
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
            TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, h);
            out = NULL;
            hwp_out_rule(10, NULL, &out, ships[3], h);
            assert(out == ships[3] && hwp_record_of(h) == ships[3]);
            /* while player 3 rides it, player 2 entering the same highway rides beside it (X4's player's, not
             * its traffic); player 3 stays the recorded one */
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, h);
            out = NULL;
            hwp_out_rule(10, NULL, &out, ships[2], h);
            assert(out == ships[2] && hwp_record_of(h) == ships[3]);
            {
                char row[512];
                assert(hwp_status(row, sizeof(row)) && strstr(row, " live=1 "));
            }
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
            TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, zone);
        }
        /* a recorded ship that is gone (its ID differs: the memory reused) is stale too */
        {
            unsigned char *const h = chain[1][0];
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, h);
            void *out = NULL;
            hwp_out_rule(10, NULL, &out, ships[2], h);
            assert(out == ships[2]);
            uint64_t id = 0, other = 0x7777u;
            memcpy(&id, ships[2] + 8, 8);
            memcpy(ships[2] + 8, &other, 8);
            assert(!hwp_record_of(h));
            memcpy(ships[2] + 8, &id, 8);
            TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, h);
            out = NULL;
            hwp_out_rule(10, NULL, &out, ships[3], h); /* ID back: holds */
            assert(out == ships[3] && hwp_record_of(h) == ships[2]);
            TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
            TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, zone);
        }
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
    }
    /* a take of a ship's controls (pslot_seat_ship), the slot not seated yet */
    for (unsigned j = 0; j < 3; j++) {
        const unsigned k = slots[j];
        const hwp_leave_fn saved_leave = hwp_fn.leave_scene;
        unsigned char *parent = NULL;
        void *out = NULL;
        char row[1024];
        hwp_installed = 1;
        hwp_fn.leave_scene = tdhwp_leave_scene;
        hwp_hand_installed = 1; /* its site is tested below */
        hwp_takes = hwp_freed = hwp_left = 0;
        tdhwp_left_scenes = 0;
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
        /* no take: a scene that starts now makes the ship traffic (GitHub 49) */
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, highway);
        hwp_out_rule(12, NULL, &out, ships[k], highway);
        assert(out == ships[1] && !hwp_record_of(highway));
        /* the take makes the scene: the ship is slot k's already, and only while the take runs */
        assert(hwp_take_begin(k, ships[k]) && !tdhwp_left_scenes);
        hwp_out_rule(12, NULL, &out, ships[k], highway);
        assert(out == ships[k] && hwp_record_of(highway) == ships[k]);
        hwp_out_rule(12, NULL, &out, npc, highway);
        assert(out == ships[1]);
        hwp_take_end();
        assert(hwp_takes == 1 && !hwp_freed && !hwp_left);
        memset(hwp_records, 0, sizeof(hwp_records));
        hwp_out_rule(12, NULL, &out, ships[k], highway);
        assert(out == ships[1]);
        /* the ship is traffic already: X4's call first, and the highway takes it for its player's */
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, scene);
        assert(hwp_take_begin(k, ships[k]) && tdhwp_left_scenes == 1);
        memcpy(&parent, ships[k] + X4_OFF_COMPONENT_PARENT, 8);
        assert(parent == highway && hwp_record_of(highway) == ships[k]);
        hwp_take_end();
        tdhwp_ships[k] = ships[k]; /* seated */
        assert(hwp_takes == 2 && hwp_freed == 1 && !hwp_left && hwp_status(row, sizeof(row)) &&
               strstr(row, " takes=2 freed=1 left=0 in_scene=0 "));
        /* it stays in the scene: counted, and seen in the row for as long as it hangs there */
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, scene);
        tdhwp_stays = 1;
        assert(hwp_take_begin(k, ships[k]));
        hwp_take_end();
        tdhwp_stays = 0;
        assert(hwp_left == 1 && hwp_status(row, sizeof(row)) &&
               strstr(row, " takes=3 freed=2 left=1 in_scene=1 "));
        /* no highway, and the rules off: X4 is not called, nothing is counted */
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, zone);
        assert(hwp_take_begin(k, ships[k]));
        hwp_take_end();
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, scene);
        hwp_installed = 0;
        assert(hwp_take_begin(k, ships[k]));
        hwp_take_end();
        assert(hwp_takes == 3 && hwp_left == 1 && tdhwp_left_scenes == 2);
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, zone);
        hwp_fn.leave_scene = saved_leave;
        hwp_hand_installed = 0;
        hwp_takes = hwp_freed = hwp_left = 0;
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
    }
    /* X4 takes the scene down: the highway's level is below 8 by then, and each ship is let out. THE FAULT (hl40-loop, kit 0540,
     * step 2,735): a player whose sector another PC works out flies there still, so the scene had its player, and the ship went
     * straight back into a scene that has no highway a moment later */
    for (unsigned k = 1; k <= 3; k++) {
        unsigned char *parent = NULL;
        void *out = NULL;
        hwp_installed = 1;
        memset(hwp_records, 0, sizeof(hwp_records));
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
        tdhwp_ships[k] = ships[k];
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, highway);
        TDHWP_PUT(npc, X4_OFF_COMPONENT_PARENT, scene);
        tdhwp_leave_scene(scene, npc);
        memcpy(&parent, npc + X4_OFF_COMPONENT_PARENT, 8);
        assert(parent == scene); /* while the scene lives X4 has it so */
        memcpy(highway + X4_OFF_COMPONENT_ATTENTION, &without, 4);
        tdhwp_leave_scene(scene, npc);
        memcpy(&parent, npc + X4_OFF_COMPONENT_PARENT, 8);
        assert(parent == highway);
        /* nobody rides for that question alone: all others are answered as before */
        for (unsigned i = 0; i < 10; i++) {
            unsigned char *ctx = hwp_sites[i].ctx == HWP_CTX_CONTROLLER ? controller : i == 2 ? booster : scene;
            out = npc;
            hwp_out_rule(i, NULL, &out, ctx, NULL);
            assert(out == (i == HWP_SITE_IN_SCENE ? NULL : ships[k]));
        }
        memcpy(highway + X4_OFF_COMPONENT_ATTENTION, &with_scene, 4);
        TDHWP_PUT(ships[k], X4_OFF_COMPONENT_PARENT, zone);
        TDHWP_PUT(npc, X4_OFF_COMPONENT_PARENT, highway);
        memset(tdhwp_ships, 0, sizeof(tdhwp_ships));
    }
    /* the record table full (16 ships, each in its own highway, all live): counted, X4's answer */
    {
        memset(hwp_records, 0, sizeof(hwp_records));
        hwp_installed = 1;
        static unsigned char highways[HWP_RECORDS][0x700], riders[HWP_RECORDS][0x100];
        for (unsigned i = 0; i < HWP_RECORDS; i++) {
            memset(highways[i], 0, sizeof(highways[i]));
            memcpy(highways[i], &vt, 8);
            memset(riders[i], 0, sizeof(riders[i]));
            memcpy(riders[i], &ovt, 8);
            {
                uint64_t id = 0x3f400u + i;
                memcpy(riders[i] + 8, &id, 8);
            }
            TDHWP_PUT(riders[i], X4_OFF_COMPONENT_PARENT, highways[i]);
            assert(hwp_record_add(highways[i], riders[i]));
        }
        TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, highway);
        const LONG64 full = hwp_full;
        assert(!hwp_record_add(highway, ships[3]) && hwp_full == full + 1);
        /* its entry: still X4's player's ship, not the traffic (counted shared) */
        {
            const LONG64 shared = hwp_shared;
            void *out = NULL;
            tdhwp_ships[3] = ships[3];
            hwp_out_rule(10, NULL, &out, ships[3], highway);
            tdhwp_ships[3] = NULL;
            assert(out == ships[3] && hwp_full == full + 2 && hwp_shared == shared + 1);
        }
        {
            char row[512];
            assert(hwp_status(row, sizeof(row)) && strstr(row, " live=16 entries=16/16 table_full="));
        }
        /* one of them leaves its highway: its entry is free for the next */
        TDHWP_PUT(riders[5], X4_OFF_COMPONENT_PARENT, zone);
        const LONG64 stale = hwp_stale;
        assert(hwp_record_add(highway, ships[3]) && hwp_record_of(highway) == ships[3] &&
               hwp_stale == stale + 1 && hwp_full == full + 2);
        TDHWP_PUT(ships[3], X4_OFF_COMPONENT_PARENT, zone);
        memset(hwp_records, 0, sizeof(hwp_records));
    }
    /* a player's change of parent gives the ship they left to the traffic: not while they only leave the tree and
     * their seat goes on (GitHub 49, somebody on foot) */
    {
        const hwp_leave_fn saved_hand = hwp_hand_native;
        const LONG64 kept = hwp_kept_out;
        char row[1024];
        hwp_hand_native = tdhwp_add_scene;
        tdhwp_handed[0] = tdhwp_handed[1] = NULL;
        hwp_hand_installed = 1;
        hwp_park(1);
        hwp_hand(scene, ships[2]);
        assert(!tdhwp_handed[0] && !tdhwp_handed[1] && hwp_kept_out == kept + 1);
        hwp_park(0);
        hwp_hand(scene, ships[2]);
        assert(tdhwp_handed[0] == scene && tdhwp_handed[1] == ships[2] && hwp_kept_out == kept + 1);
        /* into a suit by the airlock: they were parked before their seat ended, so it comes then, once */
        unsigned char *none = NULL;
        const LONG64 given = hwp_given;
        tdhwp_handed[0] = tdhwp_handed[1] = NULL;
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, highway);
        hwp_hand_installed = 0; /* X4's own call did it at the park */
        hwp_player_left(ships[2]);
        hwp_hand_installed = 1;
        hwp_player_left(NULL);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone); /* not on a highway */
        hwp_player_left(ships[2]);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, scene); /* traffic already */
        hwp_player_left(ships[2]);
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, highway);
        TDHWP_PUT(highway, HWP_SCENE, none); /* nobody is near: no scene, no traffic */
        hwp_player_left(ships[2]);
        TDHWP_PUT(highway, HWP_SCENE, scene);
        assert(!tdhwp_handed[0] && !tdhwp_handed[1] && hwp_given == given);
        hwp_player_left(ships[2]);
        assert(tdhwp_handed[0] == scene && tdhwp_handed[1] == ships[2] && hwp_given == given + 1);
        /* two players aboard, whoever flies: the first to go, by a teleport or the airlock, leaves the ship out of the
         * traffic, the last one gives it, once */
        memset(tdhwp_aboard, 0, sizeof(tdhwp_aboard));
        hwp_aboard_ship = tdhwp_aboard_ship;
        for (unsigned road = 0; road < 4; road++) {
            const unsigned stays = road & 1u ? 1 : 3;
            const LONG64 out_of = hwp_kept_out, by_us = hwp_given;
            tdhwp_handed[0] = tdhwp_handed[1] = NULL;
            tdhwp_aboard[stays] = ships[2];
            hwp_hand(scene, ships[2]);
            hwp_player_left(ships[2]);
            assert(!tdhwp_handed[1] && hwp_kept_out == out_of + 1 && hwp_given == by_us);
            tdhwp_aboard[stays] = ships[4]; /* in a ship docked aboard, or elsewhere: gone, as in X4 */
            if (road < 2) {
                hwp_hand(scene, ships[2]);
            } else {
                hwp_player_left(ships[2]);
            }
            assert(tdhwp_handed[0] == scene && tdhwp_handed[1] == ships[2] && hwp_kept_out == out_of + 1 &&
                   hwp_given == by_us + (road < 2 ? 0 : 1));
            tdhwp_aboard[stays] = NULL;
        }
        hwp_aboard_ship = NULL;
        /* the same from the players' own places: slot 3 parked (its place is kept) in a room of a fighter that is
         * docked in a room of ship 2 */
        {
            static void *ship_vt[0x11e8 / 8 + 1], *room_vt[0x11e8 / 8 + 1];
            static unsigned char carrier[0x100], bay[0x100], fighter[0x100], cockpit[0x100], player[0x100];
            void *const svt = ship_vt, *const rvt = room_vt;
            const pslot_slot was = pslots[3];
            ship_vt[0x11e8 / 8] = (void *)tdhwp_is_ship;
            room_vt[0x11e8 / 8] = (void *)tdhwp_is_room;
            memcpy(carrier, &svt, 8);
            memcpy(fighter, &svt, 8);
            memcpy(bay, &rvt, 8);
            memcpy(cockpit, &rvt, 8);
            TDHWP_PUT(carrier, X4_OFF_COMPONENT_PARENT, highway);
            TDHWP_PUT(bay, X4_OFF_COMPONENT_PARENT, carrier);
            TDHWP_PUT(fighter, X4_OFF_COMPONENT_PARENT, bay);
            TDHWP_PUT(cockpit, X4_OFF_COMPONENT_PARENT, fighter);
            TDHWP_PUT(player, X4_OFF_COMPONENT_PARENT, cockpit);
            pslots[3].player = player;
            pslots[3].seated = 1;
            assert(hwp_aboard(fighter) && !hwp_aboard(carrier) && !hwp_aboard(NULL));
            TDHWP_PUT(player, X4_OFF_COMPONENT_PARENT, bay);
            assert(hwp_aboard(carrier) && !hwp_aboard(fighter));
            pslots[3].seated = 0; /* nobody's place any more */
            assert(!hwp_aboard(carrier));
            pslots[3] = was;
        }
        TDHWP_PUT(ships[2], X4_OFF_COMPONENT_PARENT, zone);
        hwp_hand_installed = 0;
        hwp_kept_out = 7;
        hwp_given = 3;
        assert(hwp_status(row, sizeof(row)) && strstr(row, " hand=0 kept_out=7 given=3 "));
        hwp_kept_out = hwp_given = 0;
        hwp_hand_native = saved_hand;
    }
    /* the sites on a region of the image's shape: ours by CAS, the trampolines (context moves, the rule), the
     * tick check, another module's view of a pinned range reads X4's calls, X4's bytes back */
    {
        unsigned char *const block = VirtualAlloc(NULL, 0x1000000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(block);
        unsigned char *const region = block - 0x5e0000u, *const saved_image = image,
                             *const saved_page = hwp_page;
        image = region;
        hwp_page = NULL;
        hwp_installed = 0;
        hwp_check_why = "-";
        hwp_why = "-";
        for (unsigned i = 0; i < HWP_SITES; i++) {
            if (hwp_sites[i].site < 0x5e0000u || hwp_sites[i].site + 5 > 0x5e0000u + 0x1000000u) {
                continue;
            }
            unsigned char o[5];
            hwp_original(i, o);
            memcpy(region + hwp_sites[i].site, o, 5);
        }
        /* the region holds every site (0x5e0000..0x15e0000) */
        unsigned held = 0;
        for (unsigned i = 0; i < HWP_SITES; i++) {
            held += hwp_sites[i].site >= 0x5e0000u && hwp_sites[i].site + 5 <= 0x5e0000u + 0x1000000u;
        }
        assert(held == HWP_SITES);
        assert(hwp_install() && hwp_installed && hwp_check());
        for (unsigned i = 0; i < HWP_SITES; i++) {
            int32_t rel;
            memcpy(&rel, region + hwp_sites[i].site + 1, 4);
            unsigned char *t = region + hwp_sites[i].site + 5 + rel;
            assert(region[hwp_sites[i].site] == 0xe8 && t == hwp_page + i * HWP_TRAMP &&
                   !memcmp(t, hwp_sites[i].mov, 3));
            const unsigned j = hwp_sites[i].mov2[0] ? 6 : 3;
            assert(!hwp_sites[i].mov2[0] || !memcmp(t + 3, hwp_sites[i].mov2, 3));
            void *to = NULL;
            assert(t[j] == 0xff && t[j + 1] == 0x25);
            memcpy(&to, t + j + 6, 8);
            assert(to == hwp_rules[i]);
        }
        {
            unsigned char view[0x40];
            const unsigned at = 0xeb0995u;
            memcpy(view, region + at, sizeof(view));
            hwp_original_view(at, view, sizeof(view));
            unsigned char o[5];
            hwp_original(13, o);
            assert(!memcmp(view + (0xeb09a4u - at), o, 5));
        }
        region[hwp_sites[3].site + 1] ^= 1;
        assert(!hwp_check() && !strcmp(hwp_check_why, "site_lost"));
        region[hwp_sites[3].site + 1] ^= 1;
        hwp_check_why = "-";
        assert(hwp_check());
        /* the hand-over's site: X4's call until a player takes a ship, then ours; X4's to another module's pin */
        {
            unsigned char call[5], *const site = region + HWP_HAND_SITE;
            int32_t rel;
            void *to = NULL;
            hwp_hand_call(X4P(HWP_ADD_SCENE), call);
            memset(site, 0xcc, 5);
            assert(!hwp_hand_intact() && !hwp_hand_install() && !hwp_hand_installed && !strcmp(hwp_why, "hand"));
            assert(!hwp_take_begin(2, ships[2])); /* not X4's call there: no seat */
            hwp_take_end();
            hwp_why = "-";
            memcpy(site, call, 5);
            assert(hwp_hand_intact() && hwp_take_begin(2, ships[2]) && hwp_hand_installed && hwp_hand_intact());
            hwp_take_end();
            memcpy(&rel, site + 1, 4);
            unsigned char *const t = site + 5 + rel;
            assert(site[0] == 0xe8 && t == hwp_page + HWP_HAND_TRAMP && t[0] == 0xff && t[1] == 0x25);
            memcpy(&to, t + 6, 8);
            assert(to == (void *)hwp_hand && hwp_hand_install() && hwp_check());
            unsigned char view[0x20];
            memcpy(view, site - 8, sizeof(view));
            hwp_original_view(HWP_HAND_SITE - 8, view, sizeof(view));
            assert(memcmp(site, call, 5) && !memcmp(view + 8, call, 5));
            site[2] ^= 1;
            assert(!hwp_check() && !strcmp(hwp_check_why, "hand_lost"));
            site[2] ^= 1;
            hwp_check_why = "-";
            assert(hwp_check());
        }
        /* bytes that are not ours at the stop: the hand-over's site cannot be put back, and the stop sees it */
        region[HWP_HAND_SITE + 2] ^= 1;
        hwp_uninstall();
        assert(hwp_installed && hwp_hand_installed && !strcmp(hwp_why, "restore"));
        region[HWP_HAND_SITE + 2] ^= 1;
        hwp_why = "-";
        hwp_hand_uninstall();
        hwp_installed = 0;
        /* a park puts the site in place by itself: a player on foot who never took a ship */
        assert(hwp_install() && !hwp_hand_installed);
        hwp_park(1);
        hwp_park(0);
        assert(hwp_hand_installed && !hwp_parking);
        hwp_uninstall();
        assert(!hwp_installed && !hwp_hand_installed && hwp_hand_intact());
        for (unsigned i = 0; i < HWP_SITES; i++) {
            unsigned char o[5];
            hwp_original(i, o);
            assert(!memcmp(region + hwp_sites[i].site, o, 5));
        }
        /* a site that is not X4's call: refused, nothing written */
        region[hwp_sites[7].site] = 0xcc;
        hwp_why = "-";
        assert(!hwp_install() && !hwp_installed && !strcmp(hwp_why, "site"));
        for (unsigned i = 0; i < HWP_SITES; i++) {
            if (i != 7) {
                unsigned char o[5];
                hwp_original(i, o);
                assert(!memcmp(region + hwp_sites[i].site, o, 5));
            }
        }
        VirtualFree(hwp_page, 0, MEM_RELEASE);
        hwp_page = saved_page;
        image = saved_image;
        VirtualFree(block, 0, MEM_RELEASE);
    }
#undef TDHWP_PUT
    hwp_installed = 0;
    hwp_why = "-";
    hwp_check_why = "-";
    memset(hwp_records, 0, sizeof(hwp_records));
    hwp_slot_ship = NULL;
    hwp_fn.camera = saved_camera;
    hwp_fn.ship = saved_ship;
    hwp_fn.id = saved_id;
    hwp_fn.highway_vt = saved_vt;
    pilot_slots[0].object = saved_slot1;
    printf("highway players: a highway's player (X4's, the recorded slot, the first seated slot), the camera calls of its scene, booster and controllers, the add / remove tests, two players in one highway (beside X4's player, beside a slot's), the flight model's ID (slots 2, 3, 8), another highway, no highway, off, laps of two chains with no remove (stale records free), the table full, the sites, the check, another module's view tests PASS\n");
}
static void test_highway_players_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    unsigned count = nt.FileHeader.NumberOfSections;
    assert(fread(sections, sizeof(*sections), count, f) == count);
    static unsigned char bytes[0x200];
    for (unsigned i = 0; i < sizeof(hwp_fn_pins) / sizeof(*hwp_fn_pins); i++) {
        assert(test_pnat_file_bytes(f, sections, count, hwp_fn_pins[i].rva, hwp_fn_pins[i].size, bytes) &&
               hash_ok(bytes, hwp_fn_pins[i].size, hwp_fn_pins[i].sha));
    }
    for (unsigned i = 0; i < HWP_SITES; i++) {
        const hwp_site *s = &hwp_sites[i];
        assert(s->block <= s->site && s->site + 5 <= s->block + s->block_size &&
               s->block_size <= sizeof(bytes));
        assert(test_pnat_file_bytes(f, sections, count, s->block, s->block_size, bytes) &&
               hash_ok(bytes, s->block_size, s->block_sha));
        int32_t r;
        const unsigned char *call = bytes + (s->site - s->block);
        memcpy(&r, call + 1, 4);
        assert(call[0] == 0xe8 && X4REL((unsigned)(s->site + 5), r) == s->target);
    }
    /* the context registers: each is set from the function's this (or the ship / ID) before the call, and the compare after */
    static const struct {
        unsigned rva;
        unsigned char size, code[8];
    } sites[] = {{0x5edf24u, 3, {0x48, 0x8b, 0xf1}}, {0x5ee8cbu, 3, {0x48, 0x8b, 0xf9}},
                 {0x5ec4b6u, 3, {0x48, 0x8b, 0xe9}}, {0x5ef2f9u, 3, {0x48, 0x8b, 0xe9}},
                 {0x5f116bu, 3, {0x4c, 0x8b, 0xe9}}, {0xda0a38u, 3, {0x48, 0x8b, 0xd9}},
                 {0xda0cdcu, 3, {0x48, 0x8b, 0xd9}}, {0xda0fe5u, 3, {0x48, 0x8b, 0xf1}},
                 {0xda1618u, 3, {0x48, 0x8b, 0xf9}}, {0x5ef85au, 3, {0x4c, 0x8b, 0xf9}},
                 {0x5ff989u, 3, {0x48, 0x3b, 0x18}}, {0x5ffa4eu, 3, {0x48, 0x3b, 0x18}},
                 {0x5ffc7fu, 3, {0x48, 0x3b, 0x38}}, {0xeb09a9u, 3, {0x48, 0x3b, 0xf8}},
                 {0xeb104du, 3, {0x48, 0x3b, 0xd8}}, {0x5ffb92u, 3, {0x48, 0x8b, 0xf1}},
                 {0x5ff934u, 3, {0x48, 0x8b, 0xf1}}, {0x5ff9d4u, 3, {0x48, 0x8b, 0xf1}}};
    for (unsigned i = 0; i < sizeof(sites) / sizeof(*sites); i++) {
        assert(test_pnat_file_bytes(f, sections, count, sites[i].rva, sites[i].size, bytes) &&
               !memcmp(bytes, sites[i].code, sites[i].size));
    }
    fclose(f);
    printf("highway players image: pins, the 15 calls and their context registers PASS\n");
}
