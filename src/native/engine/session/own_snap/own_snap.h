/* Own snapshot: a sector's state from the PC that works it out into the running world of the others.
 *
 * At a common step boundary the writer captures the hot join's world side table (the capture of
 * session/join/join/saver.h, without X4's save) and every reader runs the join's admission of the world sections
 * (join_admit_world) on its RUNNING world: every field the package carries is written where it differs, by portable
 * key, with the join's shape checks. Used by the sector owners (engine/perf/sector_owner, X4MP_SECTOR_OWNER) through
 * the probe; with that switch unset nothing calls it. Developed in December as the resync without a load.
 *
 * The keyed diff: the reader sends an index (one hash per portable key over the 16 per-object sections: health, pose,
 * shield, nav + nav tails, attn, flight + splines, agent, route, param, dock, steer, steer points, solver + player
 * solver), the writer compares it with its own and writes a package of the records that differ, which the reader
 * admits with the narrow admission (join_world_narrow: those sections only). Objects on the reader's side only are
 * removed by X4's own quiet kill; temporary zones on the writer's side only can be made; every other one-sided object
 * is counted (needs_resync=1), not made.
 *
 * Not carried: cargo, orders, script state, reservations, offers.
 * Transport: a file every client can reach, or the index as hex over the inputs (ops 9 / 10).
 * gate.own_snap(op, ...) is described at lua_own_snap. Included by core/gate.c after the join. */

static char own_snap_status_text[16384] = "off"; /* with a turn's row and its check's, or a sector's guns */
static __typeof__(join_rx) own_snap_rx_saved;

static uint64_t own_snap_us(LARGE_INTEGER a, LARGE_INTEGER b, LARGE_INTEGER f) {
    return f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
}

/* X4MP_OWN_SNAP_WALK=1 (default off): the keyed diff's captures (op 5 index, op 6 keyed) take the object walk, its
 * sorts and PATH only (join_world_walk_only), no GONE / fixture rows: the 16 sections they hash and cut all come
 * from the walk. Read once. */
static int own_snap_walk_want = -1;
static int own_snap_walk_on(void) {
    if (own_snap_walk_want < 0) {
        char v[8] = "";
        own_snap_walk_want = GetEnvironmentVariableA("X4MP_OWN_SNAP_WALK", v, sizeof(v)) == 1 && v[0] == '1';
    }
    return own_snap_walk_want;
}
/* The last capture's parts in ms (the eight slowest: cap_world= of the JOIN status row) for the OWN_SNAP rows. */
static char own_snap_cap_world[160] = "-";

/* ---- Scope: the repair of a FAR verdict's sectors only ----
 * gate.own_snap(8, tick, 'k,k,..') sets the sectors ('' or '-' clears): the merge-far exchange's keys (a sector key
 * below 2^32 as it is, a wider one folded as tools/dev/native_gate_merge_far_core.lua K.key folds it). While set, the
 * captures of ops 5 / 6 hold the objects in those sectors only: the identities filtered by sector BEFORE the sort,
 * no director / scheduler tables, the walk only (no pool sections), and op 5 (the client's index) no PATH; op 4's
 * admission takes the identities op 5 kept at the same step instead of the whole world's (join_world_ids: 120 ms
 * over 431k keys). The whole world's capture took 1.15-1.27 s per repair. Empty: the whole world. */
#define OWN_SNAP_SCOPE_MAX 512u /* every sector of the universe, with mods: plan.rs NAMED_MAX */
#define OWN_SNAP_SECTOR_CLASS 0x58u /* X4's class id of Sector (far_sectors.rs: sector::CLASS_ID) */
#define OWN_SNAP_PARENT_OFFSET 0x70u /* component::PARENT */
#define OWN_SNAP_RUNTIME_OFFSET 0x8u /* component::RUNTIME_ID */
#define OWN_SNAP_DEPTH 16u
#define OWN_SNAP_PARENTS 8192u
static uint32_t own_snap_scope[OWN_SNAP_SCOPE_MAX];
static unsigned own_snap_scope_n;
static int own_snap_scope_path = 1; /* op 5 clears it around its capture: the client's index needs no PATH */
static uint64_t own_snap_scope_ids_us, own_snap_scope_seen;
static struct {
    uintptr_t parent;
    uint32_t key, stamp;
} own_snap_parents[OWN_SNAP_PARENTS];
static uint32_t own_snap_parent_stamp;
static struct {
    uintptr_t vtable;
    int sector;
} own_snap_kinds[256];
/* op 5's scoped identities, kept for op 4 at the same step */
static join_id_rec *own_snap_kept_ids;
static uint32_t own_snap_kept_n;
static uint64_t own_snap_kept_tick = UINT64_MAX;
static uint64_t own_snap_kept_scope; /* own_snap_scope_hash() of the scope they belong to */

#ifdef X4_RUST_BRIDGE
extern uint64_t x4sown_named_for(size_t index, uint32_t slot);
extern void x4sown_carry(int32_t on);
extern int64_t x4sown_events_take(unsigned char *out, size_t capacity);
extern int32_t x4sown_events_tell(const unsigned char *bytes, size_t length);
extern uint64_t x4sown_leave_count(int32_t which);
extern uint64_t x4sown_leave_gone(size_t index, size_t what);
extern int32_t x4sown_share_waits(void);
extern uint64_t x4sown_share_objects(const uint64_t *runtimes, size_t count);
extern int64_t x4sown_share_out(const uint64_t (*all)[2], size_t count, size_t players);
extern int64_t x4sown_holds_send(const uint64_t *runtimes, size_t count, unsigned char *out, size_t room);
extern int32_t x4sown_holds_set(const unsigned char *bytes, size_t length);
extern uint64_t x4sown_holds_count(size_t which);
extern size_t x4sown_records_message(uint64_t tick, unsigned char *out, size_t capacity);
extern int64_t x4sown_records_go(const unsigned char *text, size_t length);
extern uint64_t x4sown_records_lost(void);
extern void x4sown_records_refused(void);
extern uint64_t x4sown_looks_go(void);
extern size_t x4sown_asks_take(char *out, size_t capacity); /* perf/sector_owner/asks.rs */
extern size_t x4sown_stations_take(uint64_t tick, uint64_t every, char *out, size_t capacity); /* .../station_list.rs */
extern uint64_t x4sown_looks_count(int32_t which);
extern int32_t x4sown_read(void); /* the switch again; 1: some sector has an owner */
typedef struct {
    int64_t (*under)(uint64_t runtime, uint64_t *out, size_t room);
    int64_t (*state)(uint64_t runtime, uint64_t tick, unsigned char *out, size_t room);
    int64_t (*set)(const unsigned char *bytes, size_t length);
    uint64_t (*mark)(uint64_t runtime, uint64_t key, uint64_t tick);
    int32_t (*send)(uint32_t slot, uint64_t number, const unsigned char *bytes, size_t length);
    int64_t (*find)(uint32_t slot, uint64_t number, unsigned char *out, size_t room);
    int32_t (*held)(uint64_t number);
    int64_t (*on_way)(void);
    int64_t (*fills)(void);
    int64_t (*aboard)(uint64_t runtime, uint64_t *out, size_t room);
    void (*are_aboard)(uint64_t key, const uint64_t *told, size_t count, int32_t goes, uint32_t *did);
    int32_t (*steers)(uint64_t key);
    int32_t (*into)(uint64_t key, uint64_t place);
    int32_t (*moors)(uint64_t key, uint64_t place);
    int32_t (*tows)(uint64_t runtime);
    uint32_t (*anew)(uintptr_t agent);
    int64_t (*ends)(uint64_t runtime, int32_t over);
    void (*leaves_scene)(uint64_t runtime);
    int32_t (*powers)(uint64_t runtime, uint64_t *sums);
    void (*hurry)(int32_t on);
    uint32_t (*guns)(const uint64_t *runtimes, size_t count, uint64_t *marks);
    int64_t (*guns_state)(const uint64_t *runtimes, size_t count, uint64_t tick, unsigned char *out, size_t room);
    int64_t (*guns_set)(const unsigned char *bytes, size_t length);
    uint32_t (*rests)(const uint64_t *runtimes, size_t count);
    int32_t (*lies_anew)(uint64_t key);
    int32_t (*load_anew)(uint64_t runtime);
} own_snap_piece_doors; /* perf/sector_owner/pieces.rs Doors: what each does stands there */
extern void x4sown_pieces_by(const own_snap_piece_doors *doors);
typedef struct {
    int64_t (*begin)(uint64_t sector, uint32_t most);
    int64_t (*list)(uint32_t most);
    int64_t (*read)(uint64_t tick, uint32_t most, int32_t pack, uint64_t full);
    int64_t (*ready)(int32_t pack);
    int64_t (*piece)(unsigned char *out, size_t room);
    int64_t (*sums)(unsigned char *out, size_t room);
    int64_t (*know)(uint64_t sector, const unsigned char *bytes, size_t length);
    int64_t (*set)(uint64_t sector, const unsigned char *bytes, size_t length, uint32_t slot, uint32_t part,
                   int32_t more);
    void (*note)(uint64_t sector, uint32_t owner, uint64_t bytes, uint64_t events, uint64_t looks);
    int64_t (*under)(uint64_t sector, uint64_t *runtimes, size_t room);
    void (*parts)(uint64_t sector, uint64_t *parts);
    int64_t (*now)(uint64_t sector, uint64_t tick, const uint64_t *parts);
    int64_t (*answer)(unsigned char *out, size_t room);
    int64_t (*check)(uint64_t sector, const unsigned char *bytes, size_t length);
    void (*checked)(uint64_t sector, uint32_t slot);
    int64_t (*look)(uint64_t sector, uint32_t most);
    int64_t (*look_list)(uint32_t most);
    int64_t (*look_read)(uint64_t tick, uint32_t part, uint32_t of);
    int64_t (*look_end)(void);
    int64_t (*look_tell)(uint64_t sector, uint64_t *out);
    int64_t (*look_answer)(uint64_t sector, const uint64_t *parts);
    int64_t (*alone)(uint64_t sector, uint64_t *runtimes, size_t room);
    int (*has)(uint64_t sector, uint64_t key);
    int (*zone)(uint64_t key, uint64_t sector, const float *at);
    int64_t (*words)(const uint64_t *keys, size_t nkeys, const uint64_t *player, size_t players, uint64_t tick,
                     uint32_t number, uint32_t deep);
    /* The first step in which the relay found two PCs otherwise, 0: none (session/own_snap/words_of.h). */
    uint64_t (*unlike)(void);
    /* The rest of a sector is read while the frame waits (perf/sector_owner/in_wait.rs): what waits for its ships is
     * carried out, and of so many objects the sums are kept; how many. And what was read since is compared with these. */
    int64_t (*leave)(uint64_t tick, uint32_t most);
    int64_t (*same)(uint64_t *told);
} own_snap_turn_doors; /* perf/sector_owner/turns.rs Doors */
extern void x4sown_turns_by(const own_snap_turn_doors *doors);
typedef struct {
    int64_t (*read)(uint64_t sector, const uint64_t *keys, size_t n, uint64_t tick, unsigned char *out, size_t room,
                    uint32_t *left);
    int64_t (*put)(uint64_t sector, const unsigned char *bytes, size_t length, uint32_t slot);
} own_snap_quick_doors; /* perf/sector_owner/quick.rs Doors */
extern void x4sown_quick_by(const own_snap_quick_doors *doors);
extern void x4sown_quick_apart(const uint64_t *keys, size_t n, uint32_t over, uint32_t astray, uint32_t undriven,
                               uint32_t otherwise);
extern void x4sown_quick_rest(const unsigned char *text, size_t length);
extern void x4sown_turns_go(uint64_t tick, const unsigned char *text, size_t length);
extern void x4sown_join(uint32_t slot, int32_t on);
extern void x4sown_save(int32_t how);
extern int32_t x4sown_joined(const unsigned char *text, size_t length);
extern uint32_t x4sown_joins(void);
extern size_t x4sown_joins_text(unsigned char *out, size_t room);
extern void x4sown_join_save_at(uint64_t tick); /* perf/sector_owner/joiners.rs */
extern size_t x4sown_join_words(uint64_t from, unsigned char *out, size_t room);
extern int32_t x4sown_join_take(const unsigned char *text, size_t length);
extern int32_t x4sown_join_taken(void);
extern int32_t x4sown_whole(uint64_t tick);
extern void x4sown_save_is_near(uint64_t tick); /* perf/sector_owner/hold.rs */
extern void x4sown_last_save_next(void); /* perf/sector_owner/last_save.rs */
extern void x4sown_points_on(uint32_t is_x4s); /* perf/sector_owner/released.rs */
extern size_t x4sown_last_save_text(unsigned char *out, size_t room);
extern int32_t x4sown_owned(void);
extern size_t x4sown_took(uint8_t *out, size_t room);
extern int32_t x4sown_is_far(void);
extern void x4sown_told_read(uint64_t sector, size_t object);
extern int32_t x4sown_turn_closes(uint64_t sector);
extern int32_t x4sown_turn_brief(uint64_t sector);
extern int32_t x4sown_turn_early(uint64_t sector);
extern void x4sown_solvers_later(uint32_t n);
extern void x4sown_unsaid(uint64_t sector, uint32_t gone, uint32_t zones); /* perf/sector_owner/unsaid.rs */
/* perf/sector_owner/absent.rs: what a PC that writes a turn down does not have of it */
extern int32_t x4sown_absent(uint64_t key, int32_t again);
extern void x4sown_absent_told(uint64_t sector, const uint64_t *keys, size_t n, uint32_t over);
extern void x4sown_absent_here(uint32_t slot, int32_t begins, const uint64_t *keys, size_t n, uint32_t over);
extern void x4sown_misfits(uint64_t sector, uint32_t refused); /* perf/sector_owner/misfits.rs */
extern int32_t x4sown_turn_flies(uint64_t sector); /* 1: this PC's own, and it flies through its last turn */
extern uint64_t x4sown_packs_to(const unsigned char *bytes, size_t length); /* perf/sector_owner/pieces.rs */
extern uint32_t x4sown_ships_left(void);
/* perf/sector_owner/zones.rs: a zone made in `sector` may go ahead of that one's own turn: 1: this PC tells it, 2: another PC's
 * that was told is made here, 0: neither; and whether the one with this key may be told so (not 0); */
extern int32_t x4sown_zone_ahead(uintptr_t sector);
extern int32_t x4sown_zone_tells(uint64_t key, uintptr_t sector);
extern void x4sown_zone_back(uint32_t many); /* of this PC's sectors, gone here and made again for a way (brings_of.h) */
extern void x4sown_ways_lost(uint32_t many, int32_t in_turn); /* ways not taken in, for something they name is not here */
extern void x4sown_zone_brings(uint32_t named, uint32_t made, uint32_t left, uint32_t over); /* of those, for the log */
extern void x4sown_zone_told(uint64_t runtime);
extern void x4sown_zone_gone(uint64_t runtime);
/* perf/sector_owner/region_things.rs: 1: it is a rock out of no region, and ends here as it did at its owner */
extern int32_t x4sown_rock_gone(uint64_t runtime);
extern void x4sown_zone_bare(uint64_t key, int32_t is_gone); /* told to be made, or gone: one without a record */
extern int32_t x4sown_zone_off(uint64_t runtime); /* 1: a zone X4 is taking away, in no sector */
/* perf/sector_owner/carried.rs */
extern void x4sown_orders_first(uint64_t *runtimes, size_t count, int32_t told, uintptr_t sector);
extern void x4sown_limits_put(uint64_t count, uint64_t turns); /* limits of an autopilot's making that were others here; how it turns */
/* perf/sector_owner/bends.rs: what own_snap_bends_had says of one state */
extern void x4sown_bends_put(int32_t crosses, uint64_t taken, uint64_t other, uint64_t asked, uint64_t refused, uint64_t sum);
extern int32_t x4sown_bends_look(void); /* 0: no look compares the ways, for a counter-proof */
extern int32_t x4sown_bends_pilots(void); /* 0: the way of a player's ship is left out, the red game */
/* the way of the ship `key`, which a player flies, was taken in, and was another one here or not */
extern void x4sown_bends_pilot(uint64_t key, int32_t other);
/* perf/sector_owner/awake.rs: ships told awake or asleep, those that were otherwise here, that still are, a number for all */
extern void x4sown_awake_put(uint64_t asked, uint64_t put, uint64_t apart, uint64_t sum);
extern void x4sown_models_put(uint64_t highways, uint64_t unmade, uint64_t players);
/* perf/sector_owner/lets_go.rs: a ship was to let go of its dock: whether it did, whether a player walks in that station, and
 * whether the dock is in the ship a player is in */
extern void x4sown_lets_go(int32_t did, int32_t is_beside, int32_t is_aboard);
/* perf/sector_owner/hand_models.rs: X4's number of the model it gives the ship at `object` now, in the scope of the player who
 * flies it, `told`: the one it had when it was told; -1: nobody is at its helm. And what was otherwise here: models, and ships
 * that are flown by steering, or are not */
extern int32_t x4sown_hands_model(uintptr_t object, uint64_t key, int32_t told);
extern int32_t x4sown_hands_none(uintptr_t object);
extern void x4sown_hands_put(uint64_t models, uint64_t steered);
/* perf/sector_owner/wheeled.rs: `object`, which has nothing that steers it, may be given that: it is a ship, or was one */
extern uint32_t x4sown_wheel_for(uintptr_t object);
/* what ships do was made as told, is something else all the same; states of the two ways of a dock not taken in */
extern void x4sown_does_put(uint64_t made, uint64_t left, uint64_t refused);
/* and of the numbers they have in the lines of the docks: taken as told, and not */
extern void x4sown_lines_put(uint64_t taken, uint64_t left);
extern void x4sown_ways_again(uintptr_t agent); /* perf/sector_owner/kept.rs: its banks say what its first waypoint says */
/* perf/sector_owner/solvers.rs: the solvers of players' controllers in one state: were others here, were the same, refused */
extern void x4sown_solvers_put(int32_t crosses, uint64_t other, uint64_t same, uint64_t refused);
/* The solvers of autopilots that went, for their owner has none, and those that could not */
extern void x4sown_solvers_ended(uint64_t ended, uint64_t stay);
extern void x4sown_drained_put(uint64_t put, uint64_t loose, uint64_t last); /* perf/sector_owner/drained.rs, from drained_of.h */
/* The same: does something that hangs on `ship`, itself too, point to the shield `group`, which no record knows? It is counted */
extern void x4sown_shield_looks(uintptr_t ship, uintptr_t group);
extern void x4sown_shields_named(uint64_t named, uint64_t unnamed); /* the same, from sums.h */
/* perf/sector_owner/boxes.rs, from boxes_of.h */
extern void x4sown_boxes_put(uint64_t told, uint64_t unlike, uint64_t none, uint64_t last, uint64_t most);
/* perf/sector_owner/hung_sizes.rs, the same of nav contexts and modules; 0: they are counted and not put */
extern void x4sown_sizes_put(uint64_t told, uint64_t unlike, uint64_t none, uint64_t last, uint64_t most);
extern int32_t x4sown_sizes_on(void);
extern void x4sown_sizes_left(uint64_t boxes); /* there was no room for them in the turn, from turn.h */
extern void x4sown_dock_kept_on(void); /* perf/sector_owner/dock_lets_go.rs, from docks_of.h */
extern void x4sown_glides_out_not(uint64_t key, uint32_t here, uint32_t why); /* the same: OWN_SNAP_OUT_STIFF .. */
/* perf/sector_owner/parked.rs, from parks_of.h */
extern void x4sown_parks_read(uint64_t ships);
extern void x4sown_parks_cut(uint64_t key, uint64_t was, uint64_t at);
extern void x4sown_parks_told(uint64_t key, uint64_t at, int32_t was_other, int32_t is_so);
/* perf/sector_owner/fronts.rs, from fronts_of.h */
extern void x4sown_fronts_off(uint64_t key, uint32_t gone, int32_t crosses);
extern void x4sown_fronts_not(uint64_t key, uint32_t front, uint32_t behind, uint32_t why);
extern void x4sown_glides_did(int32_t what); /* perf/sector_owner/glides.rs: OWN_SNAP_GLIDE_MADE and those behind it */
extern void x4sown_crate_held(int32_t is_held); /* perf/sector_owner/with_a_drone.rs, from tows_of.h */
extern void x4sown_tow_old(uint64_t ship, uint64_t thing, uint32_t what); /* perf/sector_owner/tows.rs, from tows_of.h */
extern int32_t x4v3r_watches(void); /* perf/v3_register */
extern void x4v3r_told(const uint64_t *runtimes, size_t count);
#endif
/* A sector key as the merge-far exchange carries it: below 2^32 as it is, wider folded to
 * 2^31 + (hi*31 + lo) mod 2^31. */
static uint32_t own_snap_fold_key(uint64_t key) {
    if (!(key >> 32)) {
        return (uint32_t)key;
    }
    return 0x80000000u + (uint32_t)(((key >> 32) * 31u + (key & 0xffffffffu)) % 0x80000000u);
}
static uint64_t own_snap_scope_hash(void) {
    uint64_t h = own_snap_scope_n;
    for (unsigned i = 0; i < own_snap_scope_n; i++) {
        h = lockstep_mix(h ^ own_snap_scope[i]);
    }
    return h;
}
static int own_snap_scope_has(uint32_t key) {
    for (unsigned i = 0; i < own_snap_scope_n; i++) {
        if (own_snap_scope[i] == key) {
            return 1;
        }
    }
    return 0;
}
/* 'k,k,..' (decimal, as the exchange's numbers) or '@<slot>' (the sectors that slot decides for now:
 * engine/perf/sector_owner) -> the scope; 0 on bad text (the scope is then empty). */
static int own_snap_scope_set(const char *text) {
    own_snap_scope_n = 0;
    if (!text || !text[0] || !strcmp(text, "-")) {
        return 1;
    }
#ifdef X4_RUST_BRIDGE
    if (text[0] == '@') {
        char *end = NULL;
        const unsigned long slot = strtoul(text + 1, &end, 10);
        if (end == text + 1 || *end || !slot || slot > PILOT_SLOTS) {
            return 0;
        }
        for (size_t i = 0;; i++) {
            const uint64_t key = x4sown_named_for(i, (uint32_t)slot);
            if (key == UINT64_MAX) {
                return 1;
            }
            if (key && own_snap_scope_n == OWN_SNAP_SCOPE_MAX) {
                own_snap_scope_n = 0;
                return 0;
            }
            if (key) {
                own_snap_scope[own_snap_scope_n++] = own_snap_fold_key(key);
            }
        }
    }
#endif
    for (const char *p = text; *p;) {
        char *end = NULL;
        const unsigned long long v = strtoull(p, &end, 10);
        if (end == p || v > 0xffffffffull || v == 0 || own_snap_scope_n == OWN_SNAP_SCOPE_MAX ||
            (*end && *end != ',')) {
            own_snap_scope_n = 0;
            return 0;
        }
        own_snap_scope[own_snap_scope_n++] = (uint32_t)v;
        p = *end ? end + 1 : end;
    }
    return 1;
}
/* `vtable`'s place in the kind cache (its own or the first free one); NULL when the cache is full. */
static __typeof__(own_snap_kinds[0]) *own_snap_kind_slot(uintptr_t vtable) {
    unsigned at = ((uint32_t)(vtable >> 4) * 0x9e3779b1u) >> 24;
    for (unsigned k = 0; k < 256; k++, at = (at + 1u) & 255u) {
        if (own_snap_kinds[at].vtable == vtable || !own_snap_kinds[at].vtable) {
            return &own_snap_kinds[at];
        }
    }
    return NULL;
}
static int own_snap_is_sector(uintptr_t vtable) {
    __typeof__(own_snap_kinds[0]) *slot = own_snap_kind_slot(vtable);
    if (slot && slot->vtable == vtable) {
        return slot->sector;
    }
    uint32_t words[8];
    const int s = world_class_words(vtable, words) && world_class_has(words, OWN_SNAP_SECTOR_CLASS);
    if (slot) {
        slot->vtable = vtable;
        slot->sector = s;
    }
    return s;
}
/* `node`'s key when it is a sector (as far_sectors.rs keys it: its portable key, else runtime | 2^62); *is = 0 else. */
static uint64_t own_snap_sector_here(const unsigned char *node, int *is) {
    uintptr_t vtable = 0;
    uint64_t runtime = 0;
    *is = join_read(node, &vtable, 8) && vtable && own_snap_is_sector(vtable) &&
          join_read(node + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8);
    if (!*is) {
        return 0;
    }
    const uint64_t key = world_identity_portable(runtime);
    return key ? key : (runtime | (1ull << 62));
}
/* The nearest sector at or above `node` (0: none within the depth). */
static uint64_t own_snap_sector_walk(const unsigned char *node) {
    for (unsigned d = 0; d < OWN_SNAP_DEPTH && node; d++) {
        int is = 0;
        const uint64_t key = own_snap_sector_here(node, &is);
        if (is) {
            return key;
        }
        uintptr_t up = 0;
        if (!join_read(node + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            return 0;
        }
        node = (const unsigned char *)up;
    }
    return 0;
}
/* The folded sector key of `object` (0: none), cached per parent for one capture (own_snap_parent_stamp). */
static uint32_t own_snap_sector_of(const unsigned char *object) {
    int is = 0;
    const uint64_t key = own_snap_sector_here(object, &is);
    if (is) {
        return own_snap_fold_key(key);
    }
    uintptr_t up = 0;
    if (!join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up) {
        return 0;
    }
    /* 13 bits: OWN_SNAP_PARENTS */
    const unsigned at = (unsigned)(((uint64_t)up * 0x9e3779b97f4a7c15ull) >> 51);
    if (own_snap_parents[at].stamp == own_snap_parent_stamp && own_snap_parents[at].parent == up) {
        return own_snap_parents[at].key;
    }
    const uint32_t k = own_snap_fold_key(own_snap_sector_walk((const unsigned char *)up));
    own_snap_parents[at].parent = up;
    own_snap_parents[at].key = k;
    own_snap_parents[at].stamp = own_snap_parent_stamp;
    return k;
}
static int own_snap_in_scope(uint64_t runtime) {
    const unsigned char *object = join_object(runtime);
    ++own_snap_scope_seen;
    return object && own_snap_scope_has(own_snap_sector_of(object));
}
/* by runtime ID (own: capture.h's join_id_cmp is not in this unit where join is the Rust port) */
static int own_snap_id_cmp(const void *a, const void *b) {
    const join_id_rec *x = a, *y = b;
    return x->runtime < y->runtime ? -1 : x->runtime > y->runtime;
}
/* join_capture_ids for the scope by the FILTER: every identity of the world tested for a scoped sector up its parent
 * chain, sorted by runtime (0.29-0.32 s over ~533k identities; the walk below replaces it). */
static int own_snap_scoped_ids_filter(join_tables *t) {
    uint32_t cap = 0;
    if (!++own_snap_parent_stamp) {
        memset(own_snap_parents, 0, sizeof(own_snap_parents));
        own_snap_parent_stamp = 1;
    }
    own_snap_scope_seen = 0;
    if (world_identities) {
        for (unsigned i = 0; i < WORLD_IDENTITY_CAPACITY; i++) {
            const world_identity_entry *e = &world_identities[i];
            if (!e->runtime || !own_snap_in_scope(e->runtime)) {
                continue;
            }
            join_id_rec r = {e->runtime, e->saved, WORLD_KEY_SAVED, 0};
            if (!JOIN_PUSH(t->ids, t->nids, cap, r)) {
                return 0;
            }
        }
    }
    if (created_enabled() && created_live) {
        AcquireSRWLockShared(&created_lock);
        int ok = 1;
        for (unsigned i = 0; i < created_live_count && ok; i++) {
            if (own_snap_in_scope(created_live[i].runtime)) {
                join_id_rec r = {created_live[i].runtime, created_live[i].created, WORLD_KEY_CREATED,
                                 created_live[i].captured ? 1u : 0u};
                ok = JOIN_PUSH(t->ids, t->nids, cap, r);
            }
        }
        t->gate.created_live = created_live_count;
        ReleaseSRWLockShared(&created_lock);
        if (!ok) {
            return 0;
        }
    }
    if (t->nids > 1) {
        qsort(t->ids, t->nids, sizeof(*t->ids), own_snap_id_cmp);
    }
    for (uint32_t i = 1; i < t->nids; i++) {
        if (t->ids[i].runtime == t->ids[i - 1].runtime) {
            return 0;
        }
    }
    t->gate.identities = t->nids;
    t->gate.created_generation = (uint64_t)InterlockedCompareExchange64(&world_created_generation, 0, 0);
    return 1;
}

/* ---- The scope by a WALK DOWN ----
 * The filter above tests every identity of the world for a scoped sector up its parent chain: 0.29-0.32 s of each
 * capture, while the sector's own 2,655 objects cost ~5 ms. The walk goes the other way: from each scoped
 * sector down its children and keeps every object met that has an identity (saved or created). An object keeps its
 * children by class in buckets (capture/containers_1.h KIDS, pilot_slots' pslot_listed): +0xa8 the table, table +8 /
 * +0x10 the buckets' [begin, end), a bucket 0x20 bytes whose first two words are its [begin, end) of child pointers.
 * The sectors themselves are found from the root above any sector (the galaxy) once per game, kept, and checked at
 * each use (the sector's class and key again). An unreadable table or a bound passed: the filter instead, for that
 * capture (scope_by=fallback). The rows: scope_by=walk|filter|fallback scope_nodes=<objects met> scope_sectors=<known>.
 * X4MP_OWN_SNAP_SCOPE_WALK=0: the filter always. X4MP_OWN_SNAP_SCOPE_CHECK=1: the walk and the filter both, their sets
 * compared (scope_check=<walk only>/<filter only>; its time in scope_check_us, not in scope_ids_us). */
#define OWN_SNAP_KIDS_TABLE 0xa8u
#define OWN_SNAP_KIDS_BUCKETS 256u
#define OWN_SNAP_KIDS_PER_BUCKET 65536u
#define OWN_SNAP_WALK_NODES (1u << 21)
#define OWN_SNAP_SECTORS_MAX 2048u
#define OWN_SNAP_GALAXY_DEPTH 4u /* galaxy (or a root above it) -> clusters -> sectors */
#define OWN_SNAP_FIND_TRIES 64u /* identities tried for a start object when the sectors are looked up */
typedef struct {
    const unsigned char **p;
    uint32_t n, cap;
} own_snap_nodes;
static struct {
    uint32_t key;
    const unsigned char *at;
} own_snap_sectors[OWN_SNAP_SECTORS_MAX];
static uint32_t own_snap_sectors_n, own_snap_scope_nodes, own_snap_scope_check_walk,
        own_snap_scope_check_filter;
static uint64_t own_snap_scope_check_us;
static int own_snap_scope_checked; /* 1 compared, -1 the filter failed, 0 no check */
static const char *own_snap_scope_by = "filter";
static int own_snap_scope_walk_want = -1, own_snap_scope_check_want = -1;

static int own_snap_env_flag(const char *name, int *cache, int fallback) {
    if (*cache < 0) {
        char v[8] = "";
        const DWORD n = GetEnvironmentVariableA(name, v, sizeof(v));
        *cache = n == 1 && (v[0] == '0' || v[0] == '1') ? v[0] == '1' : fallback;
    }
    return *cache;
}
static int own_snap_nodes_push(own_snap_nodes *v, const unsigned char *p) {
    if (v->n == v->cap) {
        const uint32_t cap = v->cap ? v->cap * 2u : 4096u;
        void *grown = cap <= OWN_SNAP_WALK_NODES ? realloc(v->p, (size_t)cap * sizeof(*v->p)) : NULL;
        if (!grown) {
            return 0;
        }
        v->p = grown;
        v->cap = cap;
    }
    v->p[v->n++] = p;
    return 1;
}
/* `node`'s children onto `v`: 1 done (none is fine), 0 a table unreadable or past its bounds, or no memory. */
static int own_snap_kids(const unsigned char *node, own_snap_nodes *v) {
    unsigned char *table = NULL, *begin = NULL, *end = NULL;
    if (!join_read(node + OWN_SNAP_KIDS_TABLE, &table, 8)) {
        return 0;
    }
    if (!table) {
        return 1;
    }
    if (!join_read(table + 8, &begin, 8) || !join_read(table + 0x10, &end, 8)) {
        return 0;
    }
    if (!begin && !end) {
        return 1;
    }
    if (!begin || end < begin || (size_t)(end - begin) % 0x20u ||
        (size_t)(end - begin) / 0x20u > OWN_SNAP_KIDS_BUCKETS) {
        return 0;
    }
    for (unsigned char *b = begin; b < end; b += 0x20) {
        unsigned char *at = NULL, *last = NULL;
        if (!join_read(b, &at, 8) || !join_read(b + 8, &last, 8)) {
            return 0;
        }
        if (!at && !last) {
            continue;
        }
        if (!at || last < at || (size_t)(last - at) % 8u ||
            (size_t)(last - at) / 8u > OWN_SNAP_KIDS_PER_BUCKET) {
            return 0;
        }
        for (unsigned char *p = at; p < last; p += 8u * 64u) {
            const unsigned char *kids[64];
            const size_t k = (size_t)(last - p) / 8u < 64u ? (size_t)(last - p) / 8u : 64u;
            if (!join_read(p, kids, 8u * k)) {
                return 0;
            }
            for (size_t i = 0; i < k; i++) {
                if (kids[i] && !own_snap_nodes_push(v, kids[i])) {
                    return 0;
                }
            }
        }
    }
    return 1;
}
/* The nearest sector node at or above `node` (NULL: none within the depth). */
static const unsigned char *own_snap_sector_node(const unsigned char *node) {
    for (unsigned d = 0; d < OWN_SNAP_DEPTH && node; d++) {
        int is = 0;
        own_snap_sector_here(node, &is);
        if (is) {
            return node;
        }
        uintptr_t up = 0;
        if (!join_read(node + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            return NULL;
        }
        node = (const unsigned char *)up;
    }
    return NULL;
}
/* Every sector under the root above `start` (down to OWN_SNAP_GALAXY_DEPTH, not into a sector) into the cache;
 * 1 when one or more. A node whose children cannot be read is passed over (the cache is checked at each use). */
static int own_snap_sectors_from(const unsigned char *start) {
    const unsigned char *root = start;
    for (unsigned d = 0; d < 2u * OWN_SNAP_DEPTH; d++) {
        uintptr_t up = 0;
        if (!join_read(root + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            return 0;
        }
        if (!up) {
            break;
        }
        root = (const unsigned char *)up;
    }
    own_snap_nodes level = {0}, next = {0};
    own_snap_sectors_n = 0;
    int ok = own_snap_nodes_push(&level, root);
    for (unsigned d = 0; ok && d <= OWN_SNAP_GALAXY_DEPTH && level.n; d++) {
        next.n = 0;
        for (uint32_t i = 0; i < level.n; i++) {
            int is = 0;
            const uint64_t key = own_snap_sector_here(level.p[i], &is);
            if (is) {
                if (own_snap_sectors_n < OWN_SNAP_SECTORS_MAX) {
                    own_snap_sectors[own_snap_sectors_n].key = own_snap_fold_key(key);
                    own_snap_sectors[own_snap_sectors_n++].at = level.p[i];
                }
            } else if (d < OWN_SNAP_GALAXY_DEPTH) {
                const uint32_t before = next.n;
                if (!own_snap_kids(level.p[i], &next)) {
                    next.n = before; /* this node's children only */
                }
            }
        }
        const own_snap_nodes swap = level;
        level = next;
        next = swap;
    }
    free(level.p);
    free(next.p);
    return own_snap_sectors_n > 0;
}
/* The sectors again, from the first identities whose object has a sector up its chain. */
static void own_snap_sectors_find(void) {
    own_snap_sectors_n = 0;
    unsigned tried = 0;
    for (unsigned i = 0; world_identities && i < WORLD_IDENTITY_CAPACITY && tried < OWN_SNAP_FIND_TRIES;
         i++) {
        const uint64_t runtime = world_identities[i].runtime;
        const unsigned char *object = runtime ? join_object(runtime) : NULL;
        if (!object) {
            continue;
        }
        ++tried;
        const unsigned char *sector = own_snap_sector_node(object);
        if (sector && own_snap_sectors_from(sector)) {
            return;
        }
    }
}
/* The cached sector of folded `key`, checked again (its class and key); NULL when not cached or no longer it. */
static const unsigned char *own_snap_sector_cached(uint32_t key) {
    for (uint32_t i = 0; i < own_snap_sectors_n; i++) {
        if (own_snap_sectors[i].key == key) {
            int is = 0;
            const uint64_t k = own_snap_sector_here(own_snap_sectors[i].at, &is);
            return is && own_snap_fold_key(k) == key ? own_snap_sectors[i].at : NULL;
        }
    }
    return NULL;
}
/* The scoped sectors' nodes into `out` (own_snap_scope's order): the cache, looked up again once when one is
 * missing. */
static int own_snap_scope_sectors(const unsigned char **out) {
    for (int pass = 0; pass < 2; pass++) {
        unsigned found = 0;
        for (unsigned i = 0; i < own_snap_scope_n; i++) {
            out[i] = own_snap_sector_cached(own_snap_scope[i]);
            found += out[i] != NULL;
        }
        if (found == own_snap_scope_n) {
            return 1;
        }
        if (!pass) {
            own_snap_sectors_find();
        }
    }
    return 0;
}
/* A walk down from some objects that can stop between two steps: the nodes it has still to look at, and while it stops
 * their runtime numbers, for X4 may free a node meanwhile and put another at its address. */
typedef struct {
    own_snap_nodes now;
    uint64_t *later;
    uint32_t nlater, later_room;
    uint32_t ids_room; /* room in the list of identities it makes */
    uint32_t seen; /* nodes it has looked at */
} own_snap_walk;
static void own_snap_walk_end(own_snap_walk *w) {
    free(w->now.p);
    free(w->later);
    memset(w, 0, sizeof(*w));
}
/* `w` goes on for `most` nodes, and for those that have no number to be found by later: what has an identity goes to the end
 * of `t`. It is through when `w->nlater` is 0. 0: a table refused, no memory. */
static int own_snap_walk_more(join_tables *t, own_snap_walk *w, uint32_t most) {
    const uint32_t until = most < UINT32_MAX - w->seen ? w->seen + most : UINT32_MAX;
    int ok = 1;
    const int created = created_enabled() && created_live && created_by_runtime;
    if (created) {
        AcquireSRWLockShared(&created_lock);
    }
    while (ok && (w->now.n || (w->nlater && w->seen < until))) {
        if (!w->now.n) {
            const unsigned char *again = join_object(w->later[--w->nlater]);
            ok = !again || own_snap_nodes_push(&w->now, again); /* it may have gone since */
            continue;
        }
        const unsigned char *node = w->now.p[--w->now.n];
        uint64_t runtime = 0;
        if (!join_read(node + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8)) {
            ok = 0;
            break;
        }
        if (w->seen >= until && runtime && join_object(runtime) == node) {
            ok = JOIN_PUSH(w->later, w->nlater, w->later_room, runtime);
            continue;
        }
        if (++w->seen > OWN_SNAP_WALK_NODES || !own_snap_kids(node, &w->now)) {
            ok = 0;
            break;
        }
        const uint64_t saved = runtime ? world_identity_lookup(runtime) : 0;
        if (saved) {
            join_id_rec r = {runtime, saved, WORLD_KEY_SAVED, 0};
            ok = JOIN_PUSH(t->ids, t->nids, w->ids_room, r);
        } else if (runtime && created) {
            const uint32_t at = created_by_runtime[created_index_slot(created_by_runtime, 0, runtime)];
            if (at && at <= created_live_count && created_live[at - 1u].runtime == runtime) {
                join_id_rec r = {runtime, created_live[at - 1u].created, WORLD_KEY_CREATED,
                                 created_live[at - 1u].captured ? 1u : 0u};
                ok = JOIN_PUSH(t->ids, t->nids, w->ids_room, r);
            }
        }
    }
    if (created) {
        t->gate.created_live = created_live_count;
        ReleaseSRWLockShared(&created_lock);
    }
    return ok;
}
/* The identities of `t`, sorted by runtime: an object met twice is kept once. */
static void own_snap_ids_once(join_tables *t) {
    uint32_t m = t->nids ? 1u : 0u;
    for (uint32_t i = 1; i < t->nids; i++) {
        if (t->ids[i].runtime != t->ids[m - 1u].runtime) {
            t->ids[m++] = t->ids[i];
        }
    }
    t->nids = m;
    t->gate.identities = t->nids;
    t->gate.created_generation = (uint64_t)InterlockedCompareExchange64(&world_created_generation, 0, 0);
}
/* The `count` objects at `roots` and every object under them with an identity, sorted by runtime. 0: a table refused, no
 * memory. */
static int own_snap_ids_under(join_tables *t, const unsigned char *const *roots, unsigned count) {
    own_snap_walk w = {0};
    int ok = 1;
    for (unsigned i = 0; ok && i < count; i++) {
        ok = own_snap_nodes_push(&w.now, roots[i]);
    }
    ok = ok && own_snap_walk_more(t, &w, UINT32_MAX);
    own_snap_scope_nodes = w.seen;
    own_snap_walk_end(&w);
    if (!ok) {
        return 0;
    }
    if (t->nids > 1) {
        qsort(t->ids, t->nids, sizeof(*t->ids), own_snap_id_cmp);
    }
    own_snap_ids_once(t);
    return 1;
}
/* join_capture_ids for the scope by the walk: the scoped sectors and all under them. 0: also a sector not found. */
static int own_snap_scoped_ids_walk(join_tables *t) {
    const unsigned char *roots[OWN_SNAP_SCOPE_MAX];
    own_snap_scope_nodes = 0;
    return own_snap_scope_sectors(roots) && own_snap_ids_under(t, roots, own_snap_scope_n);
}
/* The runtime IDs of `root` and of every object under it (the walk above, no identity needed), unsorted, the first `cap`
 * into `out`. Returns how many were met (more than `cap`: `out` holds the first `cap`), -1: a table was refused. */
static int64_t own_snap_runtimes_under(const unsigned char *root, uint64_t *out, uint64_t cap) {
    own_snap_nodes v = {0};
    int64_t n = 0;
    int ok = own_snap_nodes_push(&v, root);
    while (ok && v.n) {
        const unsigned char *node = v.p[--v.n];
        uint64_t runtime = 0;
        ok = n < (int64_t)OWN_SNAP_WALK_NODES && join_read(node + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8) &&
             own_snap_kids(node, &v);
        if (ok && runtime) {
            if (out && (uint64_t)n < cap) {
                out[n] = runtime;
            }
            ++n;
        }
    }
    free(v.p);
    return ok ? n : -1;
}
/* For other modules (merge-state's op 7 wraps it in its C bridge shim): the same for the sector of folded key `key`; -1 also
 * when it is not found. The game's main thread at a step boundary only (the sector cache is not locked). */
__attribute__((unused)) static int64_t own_snap_sector_runtimes(uint32_t key, uint64_t *out, uint64_t cap) {
    const unsigned char *sector = own_snap_sector_cached(key);
    if (!sector) {
        own_snap_sectors_find();
        sector = own_snap_sector_cached(key);
    }
    return sector ? own_snap_runtimes_under(sector, out, cap) : -1;
}
/* X4MP_OWN_SNAP_SCOPE_CHECK: the filter's set against the walk's `t` (both sorted by runtime). */
static void own_snap_scope_check(const join_tables *t) {
    LARGE_INTEGER f, a, b;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&a);
    join_tables other;
    memset(&other, 0, sizeof(other));
    own_snap_scope_check_walk = own_snap_scope_check_filter = 0;
    own_snap_scope_checked = -1;
    if (own_snap_scoped_ids_filter(&other)) {
        uint32_t i = 0, j = 0;
        while (i < t->nids || j < other.nids) {
            if (j >= other.nids || (i < t->nids && t->ids[i].runtime < other.ids[j].runtime)) {
                ++own_snap_scope_check_walk;
                i++;
            } else if (i >= t->nids || other.ids[j].runtime < t->ids[i].runtime) {
                ++own_snap_scope_check_filter;
                j++;
            } else {
                i++;
                j++;
            }
        }
        own_snap_scope_checked = 1;
    }
    free(other.ids);
    QueryPerformanceCounter(&b);
    own_snap_scope_check_us = own_snap_us(a, b, f);
}
/* join_capture_ids for the scope: the walk, else the filter (above). */
static int own_snap_scoped_ids(join_tables *t) {
    own_snap_scope_checked = 0;
    own_snap_scope_check_us = 0;
    if (!own_snap_env_flag("X4MP_OWN_SNAP_SCOPE_WALK", &own_snap_scope_walk_want, 1)) {
        own_snap_scope_by = "filter";
        return own_snap_scoped_ids_filter(t);
    }
    if (own_snap_scoped_ids_walk(t)) {
        own_snap_scope_by = "walk";
        if (own_snap_env_flag("X4MP_OWN_SNAP_SCOPE_CHECK", &own_snap_scope_check_want, 0)) {
            own_snap_scope_check(t);
        }
        own_snap_scope_seen = own_snap_scope_nodes;
        return 1;
    }
    free(t->ids);
    t->ids = NULL;
    t->nids = 0;
    own_snap_scope_by = "fallback";
    return own_snap_scoped_ids_filter(t);
}
/* op 4's identities at op 5's step: a copy of what op 5 kept (join_world_ids' form); 0 when none kept for it. */
static uint64_t own_snap_admit_tick = UINT64_MAX;
static int own_snap_kept_identities(join_tables *t) {
    if (own_snap_kept_tick != own_snap_admit_tick || !own_snap_kept_ids) {
        return 0;
    }
    t->ids = malloc((own_snap_kept_n ? own_snap_kept_n : 1u) * sizeof(*t->ids));
    if (!t->ids) {
        return 0;
    }
    memcpy(t->ids, own_snap_kept_ids, (size_t)own_snap_kept_n * sizeof(*t->ids));
    t->nids = own_snap_kept_n;
    return 1;
}
/* Keep `t`'s identities, those of the scope set now, for op 4 at the same step. */
static void own_snap_keep(const join_tables *t, uint64_t tick) {
    free(own_snap_kept_ids);
    own_snap_kept_ids = t->nids ? malloc((size_t)t->nids * sizeof(*t->ids)) : NULL;
    own_snap_kept_n = own_snap_kept_ids ? t->nids : 0;
    own_snap_kept_tick = own_snap_kept_ids ? tick : UINT64_MAX;
    own_snap_kept_scope = own_snap_scope_hash();
    if (own_snap_kept_ids) {
        memcpy(own_snap_kept_ids, t->ids, (size_t)t->nids * sizeof(*t->ids));
    }
}
/* The scope's identities are kept for `tick`: op 5's, or taken again when another capture came between (a PC that
 * reads one sector and decides for another in the same step); 0: the admission looks through the whole world. */
static int own_snap_scope_kept(uint64_t tick) {
    if (!own_snap_scope_n) {
        return 0;
    }
    if (own_snap_kept_tick != tick || own_snap_kept_scope != own_snap_scope_hash()) {
        join_tables t;
        memset(&t, 0, sizeof(t));
        if (own_snap_scoped_ids(&t)) {
            own_snap_keep(&t, tick);
        }
        join_tables_free(&t);
    }
    return own_snap_kept_tick == tick && own_snap_kept_scope == own_snap_scope_hash();
}
/* " scope=<sectors> scope_ids=<kept> scope_seen=<identities tested> scope_ids_us=<filter time>" for the rows */
static void own_snap_scope_note(void) {
    if (!own_snap_scope_n) {
        return;
    }
    size_t used = strlen(own_snap_status_text);
    snprintf(
            own_snap_status_text + used, sizeof(own_snap_status_text) - used,
            " scope=%u scope_ids=%u scope_seen=%llu scope_ids_us=%llu scope_by=%s scope_nodes=%u scope_sectors=%u",
            own_snap_scope_n, own_snap_kept_tick == UINT64_MAX ? 0u : own_snap_kept_n,
            (unsigned long long)own_snap_scope_seen, (unsigned long long)own_snap_scope_ids_us,
            own_snap_scope_by, own_snap_scope_nodes, own_snap_sectors_n);
    used = strlen(own_snap_status_text);
    if (own_snap_scope_checked > 0) {
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used,
                 " scope_check=%u/%u scope_check_us=%llu", own_snap_scope_check_walk,
                 own_snap_scope_check_filter, (unsigned long long)own_snap_scope_check_us);
    } else if (own_snap_scope_checked < 0) {
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used, " scope_check=failed");
    }
}

/* The side table of the running world at the boundary after step `tick` into `t` (the join's capture without X4's
 * save; `walk`: the walk-only capture above); on failure `t` is freed and `why` names the part. */
static int own_snap_tables(join_tables *t, uint64_t tick, int walk, char *why, size_t n) {
    memset(t, 0, sizeof(*t));
    join_gate_fields(t, tick);
    if (own_snap_scope_n) { /* the scope (above): its sectors' identities, the walk only */
        LARGE_INTEGER f, a, b;
        QueryPerformanceFrequency(&f);
        QueryPerformanceCounter(&a);
        join_keys_reset();
        snprintf(join_fault, sizeof(join_fault), "-");
        int ok = own_snap_scoped_ids(t);
        QueryPerformanceCounter(&b);
        own_snap_scope_ids_us = own_snap_us(a, b, f);
        /* the check's filter is no part of the walk's time */
        own_snap_scope_ids_us -= own_snap_scope_check_us < own_snap_scope_ids_us ? own_snap_scope_check_us
                                                                                 : own_snap_scope_ids_us;
        if (!ok) {
            snprintf(why, n, "scope_ids");
            join_tables_free(t);
            return 0;
        }
        own_snap_keep(t, tick);
        t->version = JOIN_PACKAGE_VERSION;
        join_world_walk_only = 1;
        join_world_skip_path = !own_snap_scope_path;
        ok = join_capture_world(t, stats.game);
        join_world_walk_only = 0;
        join_world_skip_path = 0;
        jcw_text(own_snap_cap_world, sizeof(own_snap_cap_world));
        if (ok) {
            return 1;
        }
        snprintf(why, n, "world:%s", join_fault);
        join_tables_free(t);
        return 0;
    }
    join_engine e = join_engine_get();
    const char *part = NULL;
    if (!join_capture_tables(&e, t)) {
        snprintf(why, n, "tables:%s", join_tables_why);
    } else if (!join_capture_ids(t)) {
        part = "identities";
    } else if (!walk &&
               !join_capture_gone(t, (world_hash_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)))) {
        part = "gone";
    } else {
        if (!walk) {
            join_capture_fixture(t, (snapshot_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)));
        }
        snprintf(join_fault, sizeof(join_fault), "-");
        t->version = JOIN_PACKAGE_VERSION;
        join_world_walk_only = walk;
        const int ok = join_capture_world(t, stats.game);
        join_world_walk_only = 0;
        jcw_text(own_snap_cap_world, sizeof(own_snap_cap_world));
        if (ok) {
            return 1;
        }
        snprintf(why, n, "world:%s", join_fault);
    }
    if (part) {
        snprintf(why, n, "%s", part);
    }
    join_tables_free(t);
    return 0;
}

/* `size` bytes into `path` through a temp file renamed when complete (readers never see a part). */
static int own_snap_write(const char *path, const void *data, size_t size) {
    char temp[MAX_PATH];
    snprintf(temp, sizeof(temp), "%s", path);
    char *slash = strrchr(temp, '/');
    if (slash) {
        *slash = 0;
        CreateDirectoryA(temp, NULL); /* the folder may exist */
    }
    snprintf(temp, sizeof(temp), "%s.part", path);
    FILE *file = fopen(temp, "wb");
    int ok = file && fwrite(data, 1, size, file) == size;
    if (file) {
        ok = fclose(file) == 0 && ok;
    }
    return ok && MoveFileExA(temp, path, MOVEFILE_REPLACE_EXISTING);
}

/* The host at the boundary after step `tick`: the side table into `path`. */
static int own_snap_capture(const char *path, uint64_t tick, char *why, size_t n) {
    LARGE_INTEGER f, t0, t1, t2;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    join_tables t;
    if (!own_snap_tables(&t, tick, 0, why, n)) {
        return 0;
    }
    QueryPerformanceCounter(&t1);
    join_buf out = {0};
    int ok = join_package_build(&t, &out);
    unsigned long long health = t.nhealth, pose = t.npose, nav = t.nnav, solver = t.nsolver;
    join_tables_free(&t);
    if (!ok || out.failed) {
        free(out.data);
        snprintf(why, n, "build");
        return 0;
    }
    ok = own_snap_write(path, out.data, out.size);
    free(out.data);
    if (!ok) {
        snprintf(why, n, "write");
        return 0;
    }
    QueryPerformanceCounter(&t2);
    snprintf(
            own_snap_status_text, sizeof(own_snap_status_text),
            "role=host tick=%llu bytes=%llu capture_us=%llu write_us=%llu health=%llu pose=%llu nav=%llu solver=%llu",
            (unsigned long long)tick, (unsigned long long)out.size,
            (unsigned long long)own_snap_us(t0, t1, f), (unsigned long long)own_snap_us(t1, t2, f), health,
            pose, nav, solver);
    return 1;
}

/* the meeting in BOTH directions (op 11, default off): the sector's PC admits the entering player's
 * ship package and the entering PC admits the sector's package at the same step; the entering ship lies inside the
 * sector's package too, so with the guard on, a narrow admission (op 4) leaves this PC's OWN ship (the first ship
 * at or above its view point, and everything under it) as it is: each ship's own PC decides it. Row: guard_ship=
 * <address> guard_kept=<identities left alone>. */
/* X4's class of what has a pilot and orders: every ship, AND EVERY STATION (MEASURED in X4's own table of a station: yes to
 * 0x70, no to 0x75). It tells a ship from what is no station; where a station can come, ask for X4_CLASS_ID_SHIP. */
#define OWN_SNAP_SHIP_CLASS 0x70u
static int own_snap_is_class(const unsigned char *object, unsigned klass);
static int (*own_snap_ship_class)(const unsigned char *, unsigned) = own_snap_is_class; /* a test has its own */
static int own_snap_guard_on;
static uintptr_t own_snap_guarded;
static uint32_t own_snap_guard_kept;
static int (*own_snap_guard_inner)(join_tables *);
/* The first object of X4's class `klass` at or above `node` (its address; 0 none within the depth). */
static uintptr_t own_snap_first_of(const unsigned char *node, unsigned klass) {
    for (unsigned d = 0; d < OWN_SNAP_DEPTH && node; d++) {
        uintptr_t vtable = 0, up = 0;
        if (!join_read(node, &vtable, 8) || !vtable) {
            return 0;
        }
        if (own_snap_ship_class(node, klass)) {
            return (uintptr_t)node;
        }
        if (!join_read(node + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            return 0;
        }
        node = (const unsigned char *)up;
    }
    return 0;
}
/* The first ship at or above `node`: 0 for who walks in a station. (Asked for by OWN_SNAP_SHIP_CLASS it was that station.) */
static uintptr_t own_snap_ship_of(const unsigned char *node) {
    return own_snap_first_of(node, X4_CLASS_ID_SHIP);
}
/* Whether `target` is `node` or one of its parents (at most OWN_SNAP_DEPTH up). */
static int own_snap_within(const unsigned char *node, uintptr_t target) {
    for (unsigned d = 0; d < OWN_SNAP_DEPTH && node; d++) {
        uintptr_t up = 0;
        if ((uintptr_t)node == target) {
            return 1;
        }
        if (!join_read(node + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            return 0;
        }
        node = (const unsigned char *)up;
    }
    return 0;
}
/* join_world_ids for a guarded admission: the inner identities without those of the own ship (order kept). */
static int own_snap_guard_ids(join_tables *t) {
    if (!own_snap_guard_inner(t)) {
        return 0;
    }
    uint32_t w = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        const unsigned char *object = join_object(t->ids[i].runtime);
        if (own_snap_guarded && object && own_snap_within(object, own_snap_guarded)) {
            ++own_snap_guard_kept;
            continue;
        }
        t->ids[w++] = t->ids[i];
    }
    t->nids = w;
    return 1;
}

/* ---- REMOVE: objects only the client holds ----
 * The keyed compare names the keys only the client holds (client_only); the narrow repair carries records of objects
 * both sides hold, so those would stay on the client for good. The host appends them to the package as a trailer
 * (it travels wherever the package goes: the shared folder or merge-far's file relay): keys u64[n], n u32, 0 u32,
 * the step u64, the magic u64. The client strips it before the parse and, after the admission, removes each key's
 * object by X4's own quiet kill: Kill through the vtable with method 'removed' (what X4 kills the player's old suit
 * with: no wreck, explosion or drop). Ships only, alive, holding no player's view point; anything else is refused,
 * and a refusal leaves the client apart (the row's refused=N: the probe asks for the host's Resync). Switch
 * X4MP_OWN_SNAP_REMOVE (default 1; 0: no trailer, client-only keys flag needs_resync as before). */
#define OWN_SNAP_GONE_MAX 1024u /* a turn that has more tells them in the next one: own_snap_owes_gone, turn.h */
#define OWN_SNAP_GONE_MAGIC 0x3130454e4f47534full /* "OSGONE01" */
static int own_snap_remove_want = -1;
static int own_snap_remove_on(void) {
    return own_snap_env_flag("X4MP_OWN_SNAP_REMOVE", &own_snap_remove_want, 1);
}

/* a trailer behind the package: n records of `rec` bytes, n u32, 0 u32, the step u64, `magic` u64.
 * `data` (`size` bytes) with it: malloc'd (*out bytes); NULL on memory. */
static unsigned char *own_snap_trailer_append(const unsigned char *data, size_t size, const void *recs,
                                              size_t rec, uint32_t n, uint64_t tick, uint64_t magic,
                                              size_t *out) {
    const size_t body = (size_t)n * rec;
    unsigned char *b = malloc(size + body + 24u);
    if (!b) {
        return NULL;
    }
    const uint32_t tail[2] = {n, 0};
    memcpy(b, data, size);
    memcpy(b + size, recs, body);
    memcpy(b + size + body, tail, 8);
    memcpy(b + size + body + 8u, &tick, 8);
    memcpy(b + size + body + 16u, &magic, 8);
    *out = size + body + 24u;
    return b;
}

/* The LAST trailer of `magic`: 1 found (its records into `recs`, *n of them; *size cut before it), 0 none
 * (unchanged), -1 one that does not fit (another step's, no records, more than `max`, longer than the data). */
static int own_snap_trailer_strip(const unsigned char *data, size_t *size, uint64_t tick, uint64_t magic,
                                  size_t rec, uint32_t max, void *recs, uint32_t *n) {
    uint64_t found = 0, at = 0;
    uint32_t tail[2] = {0, 0};
    *n = 0;
    if (*size < 24u) {
        return 0;
    }
    memcpy(&found, data + *size - 8u, 8);
    if (found != magic) {
        return 0;
    }
    memcpy(&at, data + *size - 16u, 8);
    memcpy(tail, data + *size - 24u, 8);
    if (at != tick || !tail[0] || tail[0] > max || tail[1] || *size < 24u + (size_t)tail[0] * rec) {
        return -1;
    }
    *size -= 24u + (size_t)tail[0] * rec;
    memcpy(recs, data + *size, (size_t)tail[0] * rec);
    *n = tail[0];
    return 1;
}

/* The package `data` (`size` bytes) with the trailer of `keys` (n > 0): malloc'd (*out bytes); NULL on memory. */
static unsigned char *own_snap_gone_append(const unsigned char *data, size_t size, const uint64_t *keys,
                                           uint32_t n, uint64_t tick, size_t *out) {
    return own_snap_trailer_append(data, size, keys, 8u, n, tick, OWN_SNAP_GONE_MAGIC, out);
}

/* A package's trailer: 1 found (its keys into `keys`, *n of them; *size cut to the package), 0 none (unchanged),
 * -1 one that does not fit (another step's, no keys, more than OWN_SNAP_GONE_MAX, longer than the data). */
static int own_snap_gone_strip(const unsigned char *data, size_t *size, uint64_t tick, uint64_t *keys,
                               uint32_t *n) {
    return own_snap_trailer_strip(data, size, tick, OWN_SNAP_GONE_MAGIC, 8u, OWN_SNAP_GONE_MAX, keys, n);
}

/* This client's runtime ID of `key` wherever its object is; 0 when it has no such key. */
static uint64_t own_snap_runtime(uint64_t key) {
    return key & CREATED_BIT ? created_runtime_of(key) : world_identity_runtime_of(key);
}
/* The same for `keys` (n of them). Asked one by one: a list of every identity of the universe took about 100 ms for
 * these few. */
static void own_snap_runtimes(const uint64_t *keys, uint32_t n, uint64_t *rt) {
    for (uint32_t i = 0; i < n; i++) {
        rt[i] = own_snap_runtime(keys[i]);
    }
}

typedef void (*own_snap_kill_fn)(void *, unsigned, void *, double);
/* X4's quiet kill of one ship (above); 1 killed, else 0 and *why: object, class, dying, player, time, vtable. */
static int own_snap_kill_quiet(unsigned char *object, const char **why) {
    uintptr_t vtable = 0, entry = 0;
    uint32_t words[8];
    unsigned char life = 0;
    double now = 0.0;
    if (!object || !join_read(object, &vtable, 8) || !vtable) {
        *why = "object";
        return 0;
    }
    if (!world_class_words(vtable, words) || !world_class_has(words, OWN_SNAP_SHIP_CLASS)) {
        *why = "class";
        return 0;
    }
    if (!join_read(object + X4_OFF_COMPONENT_LIFECYCLE, &life, 1) || life) {
        *why = "dying";
        return 0;
    }
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *p = (const unsigned char *)x4_component_pointer(view_points[v]);
        if (p && own_snap_within(p, (uintptr_t)object)) {
            *why = "player";
            return 0;
        }
    }
    if (!pnat_time_tls(&now)) {
        *why = "time";
        return 0;
    }
    if (!join_read((const unsigned char *)vtable + (size_t)X4_SLOT_COMPONENT_KILL * 8u, &entry, 8) ||
        !entry) {
        *why = "vtable";
        return 0;
    }
    ((own_snap_kill_fn)entry)(object, X4_COMPONENT_KILL_METHOD_REMOVED, NULL, now);
    return 1;
}

/* Whether `object` is of X4's class `klass` (the class bitmap of its vtable). */
static int own_snap_is_class(const unsigned char *object, unsigned klass) {
    uintptr_t vtable = 0;
    uint32_t words[8];
    return object && join_read(object, &vtable, 8) && vtable && world_class_words(vtable, words) &&
           world_class_has(words, klass);
}

/* Whether `object` is a ship. */
static int own_snap_is_ship(const unsigned char *object) {
    return own_snap_is_class(object, OWN_SNAP_SHIP_CLASS);
}

/* Which of `obj` (n, NULL = absent) lies inside another listed ship: those go with that ship's kill (its crew, a
 * docked ship, ..) instead of a kill of their own. `inside` gets 1 / 0 per object. */
static void own_snap_gone_inside(unsigned char *const *obj, const int *ship, uint32_t n,
                                 unsigned char *inside) {
    for (uint32_t i = 0; i < n; i++) {
        inside[i] = 0;
        for (uint32_t j = 0; obj[i] && j < n && !inside[i]; j++) {
            inside[i] = j != i && ship[j] && obj[j] && own_snap_within(obj[i], (uintptr_t)obj[j]);
        }
    }
}

/* The client's removal of the trailer's keys (after the admission): counts and the first refusal for the row.
 * removed = own kills, with = gone with a listed ship's kill, absent = no such key here (gone meanwhile). */
static struct {
    uint32_t gone, removed, with, absent, refused;
    uint32_t ending; /* zones with nothing in them: X4's own check takes them away within a minute */
    uint64_t refused_key;
    const char *refused_why;
} own_snap_rm;
/* Nothing is under `node`. */
static int own_snap_empty(const unsigned char *node) {
    own_snap_nodes kids = {0};
    const int none = own_snap_kids(node, &kids) && !kids.n;
    free(kids.p);
    return none;
}
static void own_snap_remove(const uint64_t *keys, uint32_t n) {
    memset(&own_snap_rm, 0, sizeof(own_snap_rm));
    own_snap_rm.gone = n;
    own_snap_rm.refused_why = "-";
    uint64_t rt[OWN_SNAP_GONE_MAX];
    unsigned char *obj[OWN_SNAP_GONE_MAX];
    int ship[OWN_SNAP_GONE_MAX];
    unsigned char inside[OWN_SNAP_GONE_MAX];
    if (!n || n > OWN_SNAP_GONE_MAX) {
        return;
    }
    own_snap_runtimes(keys, n, rt);
    /* every object before the first kill: a kill may take others with it */
    for (uint32_t i = 0; i < n; i++) {
        obj[i] = rt[i] ? join_object(rt[i]) : NULL;
        ship[i] = own_snap_is_ship(obj[i]);
    }
    own_snap_gone_inside(obj, ship, n, inside);
    for (uint32_t i = 0; i < n; i++) {
        const char *why = "object";
        if (!rt[i] || !obj[i]) { /* it went here too; its key is still told of */
            own_snap_rm.absent++;
        } else if (inside[i]) {
            own_snap_rm.with++;
        } else if (own_snap_is_class(obj[i], X4_ZONE_CLASS_ZONE)) {
            const int is_empty = own_snap_empty(obj[i]);
            own_snap_rm.ending += (uint32_t)is_empty;
            if (!is_empty && !own_snap_rm.refused++) {
                own_snap_rm.refused_key = keys[i];
                own_snap_rm.refused_why = "full";
            }
#ifdef X4_RUST_BRIDGE
            x4sown_zone_gone(rt[i]); /* one that is not empty goes when it is */
        } else if (x4sown_rock_gone(rt[i])) {
            own_snap_rm.removed++;
#endif
        } else if (own_snap_kill_quiet(obj[i], &why)) {
            own_snap_rm.removed++;
        } else if (!own_snap_rm.refused++) {
            own_snap_rm.refused_key = keys[i];
            own_snap_rm.refused_why = why;
        }
    }
}

/* op 7 kind 'k' (the test lever of the removal, on the HOST): `count` ships picked evenly over the identities, each
 * killed quietly as the removal would, so every client holds them (and what went with them) as client-only keys at
 * the next repair. The row: picked, the identities, the first keys. */
static int own_snap_force_kill(uint32_t count, char *why, size_t n) {
    join_tables ids;
    memset(&ids, 0, sizeof(ids));
    if (!join_capture_ids(&ids)) {
        join_tables_free(&ids);
        snprintf(why, n, "identities");
        return 0;
    }
    const uint32_t stride = ids.nids > count ? ids.nids / count : 1u;
    uint32_t killed = 0, refused = 0;
    char first[160] = "";
    size_t used = 0;
    for (uint32_t w = 0; w < ids.nids && killed < count; w += stride) {
        const uint32_t end = w + stride < ids.nids ? w + stride : ids.nids;
        for (uint32_t i = w; i < end; i++) {
            unsigned char *object = join_object(ids.ids[i].runtime);
            const char *no = "-";
            if (!own_snap_is_ship(object)) {
                continue;
            }
            if (!own_snap_kill_quiet(object, &no)) {
                refused++;
                continue;
            }
            if (++killed <= 4) {
                int m = snprintf(first + used, sizeof(first) - used, " k%u=%llx/%llx", killed - 1,
                                 (unsigned long long)ids.ids[i].portable,
                                 (unsigned long long)ids.ids[i].runtime);
                used += m > 0 && (size_t)m < sizeof(first) - used ? (size_t)m : 0;
            }
            break;
        }
    }
    const uint32_t total = ids.nids;
    join_tables_free(&ids);
    if (!killed) {
        snprintf(why, n, "none");
        return 0;
    }
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=forced kind=k killed=%u of=%u refused=%u%s", killed, total, refused, first);
    return 1;
}

/* ---- CREATE: temp zones only the host holds ----
 * the one host-only key of a 20,000-object repair was a TEMP ZONE the host made as a large ship's parent (the
 * client made its own zone later). The host sends each host-only created zone as a 'make' record behind the package
 * (after the gone trailer): its key, its sector's key, its position in the sector's frame, its children's keys. The
 * client, after the admission and the removal, makes a temp zone there by X4's own creator (the one the region and
 * the pathing call: it allocates the zone and posts AddTempZoneEvent to the sector) and enters the host's key for it
 * in the created table (a creation on the main thread gets no key of its own). The creator's reference is held until
 * the next apply (an empty zone may go before ships move in). Slice 1 moves no ship: the row counts the zone's
 * children found and already under it, to read whether X4's own zone switch takes them in. Switch
 * X4MP_OWN_SNAP_CREATE (default 0: no records; a host-only key leaves needs_resync=1 as before).
 * Part 2: the host's zone was EMPTY at the capture (its large ship came 3,600
 * ticks later) and X4 kept it alive by its zone reference table (the kill check keeps an empty temp
 * zone while that table counts it; the guidance counts the temp zones of a ship's route); the
 * client's made zone had no count and went. So the record also carries the host's entry (count and
 * time), the client makes its zones BEFORE the admission (route and nav records that name the
 * host's zone key then map to the made zone) and gives each made zone the host's entry. */
/* The most zones one package makes: as many as may go at a hand-over (GO_MOST, perf/sector_owner/zones.rs). MEASURED
 * (s4-0557b-22-far, 13,585): X4 made 91 where a player came into a rock field, and a turn had room for 64. A turn that has more
 * tells them in the next one: own_snap_owes_zones, turn.h. */
#define OWN_SNAP_MAKE_MAX 512u
#define OWN_SNAP_MAKE_KIDS 64u /* the most children keys one zone's record names (8 -> 64) */
#define OWN_SNAP_MAKE_LOOK 2048u /* host-only keys made in this session that are looked up (linear) for their class */
/* "OSMAKE03" (part 2: the zone's ZREF; 64 kids) */
#define OWN_SNAP_MAKE_MAGIC 0x3330454b414d534full
/* X4's transform of an object in another's frame: (object, &out 16 floats, frame, 0) (as quiet_cells reads it) */
#define OWN_SNAP_TRANSFORM 0x3dde10u
/* The created key's tick: id = bit 63 | tick << 40 | hash (world_created) */
#define OWN_SNAP_KEY_TICK(key) ((uint32_t)(((key) >> 40) & 0x7fffffu))
typedef struct {
    uint64_t key; /* the zone's created key on the host */
    uint64_t sector; /* its parent sector's portable key */
    float pos[4]; /* its position in the sector's frame (x, y, z, 0) */
    uint32_t nkids; /* how many keys `kids` names */
    uint32_t kids_all; /* all its children with a key on the host */
    uint64_t kids[OWN_SNAP_MAKE_KIDS]; /* its first children's keys (identity order) */
    int32_t zref_count; /* the host's zone reference count of the zone (its holders) */
    uint32_t zref_has; /* 1 when the host's zone reference table has an entry for the zone */
    uint64_t zref_time; /* that entry's time (the kill check's hold runs from it) */
} own_snap_make_rec;
_Static_assert(sizeof(own_snap_make_rec) == 568, "own_snap_make_rec: the trailer's record size");
typedef void *(*own_snap_transform_fn)(void *, float *, void *, uint32_t);
/* The client's makes for the row: records, made, exists (the key is here already), refused (+ the first), the
 * named children found here and those already under the made zone, the first made zone's runtime ID. */
typedef struct {
    uint32_t make, made, exists; /* records; zones made and keyed; keys already here */
    uint32_t refused; /* records not made (refused_why: the first one's reason) */
    uint32_t kids, kids_found, kids_in; /* children named; found here; already under the made zone */
    uint32_t kids_moved,
            kids_unmoved; /* found children X4's re-parent moved under the made zone; not moved */
    uint32_t kids_elsewhere; /* found in another sector here, by a turn: they stay there, */
    uint64_t kids_elsewhere_key; /* and the first of them */
    uint32_t zone_in; /* made zones already in their sector when their children were moved */
    uint32_t made_now; /* zones made by CreateTempZone (they have children: in the sector at once) */
    uint32_t zref, zref_none; /* made zones given the host's reference entry; made zones without it */
    uint32_t unmapped; /* route records the admission could not map (join_rx.route_unmapped after the make) */
    uint64_t refused_key, made_rt; /* the first refused key; the first made zone's runtime ID */
    const char *refused_why; /* the first refusal: pins, identities, sector, create, rekey */
} own_snap_make_row;
/* CREATE's state: the switch, the creator's references of the last apply's zones, the last apply's row */
static struct {
    int want; /* X4MP_OWN_SNAP_CREATE (-1 not read yet) */
    uint32_t nrefs; /* how many refs holds */
    int64_t refs[OWN_SNAP_MAKE_MAX]; /* released at the next apply */
    own_snap_make_row row; /* the last apply's counts */
} own_snap_cr = {.want = -1};
static int own_snap_create_on(void) {
    return own_snap_env_flag("X4MP_OWN_SNAP_CREATE", &own_snap_cr.want, 0);
}

/* `key`'s runtime ID in `keys` (sorted, n) / `rt` (own_snap_runtimes); 0 none. */
static uint64_t own_snap_rt_in(const uint64_t *keys, const uint64_t *rt, uint32_t n, uint64_t key) {
    uint32_t lo = 0, hi = n;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (keys[mid] < key) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < n && keys[lo] == key ? rt[lo] : 0;
}

static int own_snap_u64_order(const void *a, const void *b) {
    const uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return x < y ? -1 : x > y;
}

/* Every key the records name (zone, sector, children), sorted and once each, into `keys`; how many. */
static uint32_t own_snap_make_keys(const own_snap_make_rec *r, uint32_t n, uint64_t *keys) {
    uint32_t m = 0;
    for (uint32_t i = 0; i < n; i++) {
        keys[m++] = r[i].key;
        keys[m++] = r[i].sector;
        for (uint32_t k = 0; k < r[i].nkids && k < OWN_SNAP_MAKE_KIDS; k++) {
            keys[m++] = r[i].kids[k];
        }
    }
    qsort(keys, m, sizeof(*keys), own_snap_u64_order);
    uint32_t w = 0;
    for (uint32_t i = 0; i < m; i++) {
        if (!w || keys[w - 1u] != keys[i]) {
            keys[w++] = keys[i];
        }
    }
    return w;
}

/* The last apply's zone references back to X4. */
static void own_snap_make_release(void) {
    for (uint32_t i = 0; i < own_snap_cr.nrefs; i++) {
        if (own_snap_cr.refs[i]) {
            ((tz_release_fn)(void *)X4P(TZ_RELEASE))(&own_snap_cr.refs[i]);
        }
        own_snap_cr.refs[i] = 0;
    }
    own_snap_cr.nrefs = 0;
}

/* X4's zone reference add (join ZREF's JOIN_ZREF_ADD): its pinned size and hash (session/join/join/pins.h) */
#define OWN_SNAP_ZREF_ADD_SIZE 0x111u
/* the hash of those bytes */
#define OWN_SNAP_ZREF_ADD_SHA "fc442530461bd8deb047f1136990ef3cc97376540fd48dee59562c6dfeee1ec0"
/* X4's code is there, whole; its first instruction may be a jump to ours: the door of tempzone_local/holds (X4MP_ZONE_HOLDS),
 * which hands a call from our own code on to X4's. */
static int own_snap_zref_add_ok(void) {
    static const unsigned char head[5] = {0x48, 0x89, 0x5c, 0x24, 0x10}; /* mov [rsp + 0x10], rbx */
    unsigned char bytes[OWN_SNAP_ZREF_ADD_SIZE];
    unsigned start = 0, end = 0;
    char hex[65];
    if (X4P(JOIN_ZREF_ADD)[0] != 0xe9) {
        return hash_ok(X4P(JOIN_ZREF_ADD), OWN_SNAP_ZREF_ADD_SIZE, OWN_SNAP_ZREF_ADD_SHA);
    }
    if (!join_hook_at(JOIN_ZREF_ADD, &start, &end) || end - start != sizeof(head)) {
        return 0;
    }
    memcpy(bytes, X4P(JOIN_ZREF_ADD), sizeof(bytes));
    memcpy(bytes, head, sizeof(head));
    return digest_hex(bytes, sizeof(bytes), hex) &&
           !strcmp(hex, x4_pin_sha(x4_rva(JOIN_ZREF_ADD), sizeof(bytes), OWN_SNAP_ZREF_ADD_SHA));
}

/* the host's zone reference entry of the zone `zone_rt` into `r` (zref_has 0: none). */
static void own_snap_zref_read(uint64_t zone_rt, own_snap_make_rec *r) {
    r->zref_has = 0;
    r->zref_count = 0;
    r->zref_time = 0;
    join_zref_lock(1);
    const unsigned char *node = join_zref_find(zone_rt);
    if (node && join_read(node + JOIN_ZREF_COUNT, &r->zref_count, 4) &&
        join_read(node + JOIN_ZREF_TIME, &r->zref_time, 8)) {
        r->zref_has = 1;
    }
    join_zref_lock(0);
}

/* the host's entry onto the made `zone` (runtime `zone_rt`): X4's own add makes the entry
 * when it has none, then the host's count and time replace it (the client's count was only the
 * creator's: as join ZREF does for an entry it made). 1 given; 0 no entry in the record or the table. */
static int own_snap_zref_give(unsigned char *zone, uint64_t zone_rt, const own_snap_make_rec *r) {
    if (!r->zref_has) {
        return 0;
    }
    join_zref_lock(1); /* a critical section: X4's own add enters it again on this thread */
    unsigned char *node = join_zref_find(zone_rt);
    if (!node) {
        join_zref_add(zone);
        node = join_zref_find(zone_rt);
    }
    if (node) {
        (void)join_poke((uintptr_t)(node + JOIN_ZREF_COUNT), &r->zref_count, 4);
        (void)join_poke((uintptr_t)(node + JOIN_ZREF_TIME), &r->zref_time, 8);
    }
    join_zref_lock(0);
    return node != NULL;
}

static void own_snap_make_refuse(uint64_t key, const char *why) {
    if (!own_snap_cr.row.refused++) {
        own_snap_cr.row.refused_key = key;
        own_snap_cr.row.refused_why = why;
    }
}

/* the record's children into the made zone, BEFORE the admission. The record's kids are the only
 * place the host says 'ship X lives in zone Z' (the pose / nav records name no parent), so a named child found
 * here under another zone is moved by X4's own re-parent, Space::AddChild (the call OnWarpEvent ends in when a
 * ship crosses into another zone), with its transform in the made zone's frame (its place in the world kept;
 * the admission then writes the host's pose in that frame). Only a child that sits directly in a zone moves (a
 * docked one stays: its parent is not a zone), and only once the made zone is in its sector (X4's
 * AddTempZoneEvent attaches it); else kids_unmoved counts it and the census says what followed. */
typedef char (*own_snap_add_child_fn)(void *space, void *child, const float *transform);
/* X4's U::Sector::CreateTempZone(sector, &zone, pose): makes the zone and posts its AddTempZoneEvent at once */
#define OWN_SNAP_TZ_NOW X4_RVA_SECTOR_CREATE_TEMP_ZONE_POST_NOW
typedef int64_t *(*own_snap_tz_now_fn)(void *sector, int64_t *zone, const void *pose);
/* Its head as pinned, or the head replaced by a jump: tempzone_local's hook (determinism/navigation), which guards
 * the original bytes itself and hands a caller it does not know (this one) to X4's code. */
static int own_snap_tz_now_ok(void) {
    const unsigned char *at = X4P(OWN_SNAP_TZ_NOW);
    unsigned char first = 0;
    return hash_ok(at, x4_pin_sector_create_temp_zone_post_now_head.size,
                   x4_pin_sector_create_temp_zone_post_now_head.sha900) ||
           (join_read(at, &first, 1) && first == 0xe9 &&
            hash_ok(X4P(TZ_CREATE), TZ_CREATE_SIZE, TZ_CREATE_SHA));
}
static int own_snap_hangs_by(const unsigned char *kid, const unsigned char *zone); /* scene_of.h */
/* `kid` under `zone`, its place in the world kept; 1: it is there now, or in the scene of that highway. */
static int own_snap_reparent(unsigned char *zone, unsigned char *kid) {
    _Alignas(16) float m[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    ((own_snap_transform_fn)(void *)X4P(OWN_SNAP_TRANSFORM))(kid, m, zone, 0);
    ((own_snap_add_child_fn)(void *)X4P(X4_RVA_SPACE_ADD_CHILD))(zone, kid, m);
    return own_snap_hangs_by(kid, zone);
}
/* The same, once X4's code is the pinned one. */
static int own_snap_move_into(unsigned char *zone, unsigned char *kid) {
    return hash_ok(X4P(x4_fn_space_add_child.rva), x4_fn_space_add_child.size, x4_fn_space_add_child.sha900) &&
           own_snap_reparent(zone, kid);
}
/* Every zone made now is in its sector on return, one without children, too (brings_of.h, turn.h). */
static int own_snap_make_at_once;
/* What a test has its own of. */
static int (*own_snap_kid_class)(const unsigned char *, unsigned) = own_snap_is_class;
static int (*own_snap_kid_moves)(unsigned char *, unsigned char *) = own_snap_reparent;
/* A turn makes a zone in `sector`, and a child of it sits in the zone `up` here, of another sector: it stays there.
 * THE FAULT: a turn is taken in some steps behind the one its owner read it in. A ship that crossed into another sector in
 * between, on every PC in one step, was still named as a child of the zone, and the PCs that took the turn in pulled it back,
 * alone and without a word: it stood in two sectors from then on, for a turn leaves a ship alone that is in another sector here.
 * own_snap_zone_put (zone_of.h) has always asked this, for the zones that were there before. FOUND BY READING. Whether it was
 * the way of b021a (near32-save, kit 0532) is not proven: the one turn of its old sector in the time in which it went astray,
 * 9,684, did make two zones. A join's own repair is of one step, and there the host is right about the sector, too. */
static int own_snap_kid_is_elsewhere(const unsigned char *up, const unsigned char *sector) {
    uintptr_t in = 0;
    return own_snap_make_at_once &&
           (!join_read(up + OWN_SNAP_PARENT_OFFSET, &in, 8) || in != (uintptr_t)sector);
}
static void own_snap_make_kids(const own_snap_make_rec *r, unsigned char *zone, const unsigned char *sector,
                               const uint64_t *keys, const uint64_t *rt, uint32_t nk, int add_ok) {
    uintptr_t zone_up = 0;
    const int zone_in = join_read(zone + OWN_SNAP_PARENT_OFFSET, &zone_up, 8) && zone_up == (uintptr_t)sector;
    own_snap_cr.row.zone_in += zone_in;
    for (uint32_t k = 0; k < r->nkids && k < OWN_SNAP_MAKE_KIDS; k++) {
        const uint64_t kid_rt = own_snap_rt_in(keys, rt, nk, r->kids[k]);
        unsigned char *kid = kid_rt ? join_object(kid_rt) : NULL;
        uintptr_t up = 0;
        own_snap_cr.row.kids++;
        if (!kid) {
            continue;
        }
        own_snap_cr.row.kids_found++;
        if (!join_read(kid + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
            own_snap_cr.row.kids_unmoved++;
            continue;
        }
        if (up == (uintptr_t)zone) {
            own_snap_cr.row.kids_in++;
            continue;
        }
        if (!add_ok || !zone_in || !own_snap_kid_class((const unsigned char *)up, X4_ZONE_CLASS_ZONE)) {
            own_snap_cr.row.kids_unmoved++;
            continue;
        }
        if (own_snap_kid_is_elsewhere((const unsigned char *)up, sector)) {
            if (!own_snap_cr.row.kids_elsewhere++) {
                own_snap_cr.row.kids_elsewhere_key = r->kids[k];
            }
            continue;
        }
        const int moved = own_snap_kid_moves(zone, kid);
        own_snap_cr.row.kids_moved += moved;
        own_snap_cr.row.kids_unmoved += !moved;
    }
}

/* The client's makes of `r` (n records, before the admission). */
static void own_snap_make(const own_snap_make_rec *r, uint32_t n) {
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    own_snap_cr.row.make = n;
    own_snap_cr.row.refused_why = "-";
    if (!n || n > OWN_SNAP_MAKE_MAX) {
        return;
    }
    if (!hash_ok(X4P(TZ_CREATE), TZ_CREATE_SIZE, TZ_CREATE_SHA) ||
        !hash_ok(X4P(TZ_RELEASE), TZ_RELEASE_SIZE, TZ_RELEASE_SHA) ||
        !own_snap_zref_add_ok() || !created_enabled()) {
        own_snap_make_refuse(r[0].key, "pins");
        return;
    }
    /* the re-parent's pin; without it the zones are still made and their children stay */
    const int add_ok =
            hash_ok(X4P(x4_fn_space_add_child.rva), x4_fn_space_add_child.size, x4_fn_space_add_child.sha900);
    const int now_ok = add_ok && own_snap_tz_now_ok();
    /* too large for the stack */
    static uint64_t keys[OWN_SNAP_MAKE_MAX * (2u + OWN_SNAP_MAKE_KIDS)],
            rt[OWN_SNAP_MAKE_MAX * (2u + OWN_SNAP_MAKE_KIDS)];
    const uint32_t nk = own_snap_make_keys(r, n, keys);
    own_snap_runtimes(keys, nk, rt);
    for (uint32_t i = 0; i < n; i++) {
        if (own_snap_rt_in(keys, rt, nk, r[i].key)) {
            own_snap_cr.row.exists++;
            continue;
        }
        const uint64_t sector_rt = own_snap_rt_in(keys, rt, nk, r[i].sector);
        unsigned char *sector = sector_rt ? join_object(sector_rt) : NULL;
        if (!own_snap_is_class(sector, X4_CLASS_SECTOR)) {
            own_snap_make_refuse(r[i].key, "sector");
            continue;
        }
        _Alignas(16) float transform[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        memcpy(transform, r[i].pos, 12);
        int64_t zone = 0;
        uint64_t zone_rt = 0;
        /* a zone with children is made by X4's CreateTempZone, which posts its AddTempZoneEvent NOW
         * (the zone is in its sector on return, as for a zone a ship's crossing makes), so the children can move
         * in before the admission; no reference is ours then (the sector holds it). Without children: as before. */
        const int now = (r[i].nkids || own_snap_make_at_once) && now_ok;
        if (now) {
            ((own_snap_tz_now_fn)(void *)X4P(OWN_SNAP_TZ_NOW))(sector, &zone, transform);
        } else {
            ((tz_create_fn)(void *)X4P(TZ_CREATE))(sector, &zone, transform);
        }
        if (!zone || !join_read((const unsigned char *)(uintptr_t)zone + 8, &zone_rt, 8) || !zone_rt) {
            own_snap_make_refuse(r[i].key, "create");
            continue;
        }
        if (!now) {
            own_snap_cr.refs[own_snap_cr.nrefs++] = zone;
        } else {
            own_snap_cr.row.made_now++;
        }
        AcquireSRWLockExclusive(&created_lock);
        const int keyed = !created_find_runtime(zone_rt) && !created_find_id(r[i].key) &&
                          created_live_add(zone_rt, r[i].key, OWN_SNAP_KEY_TICK(r[i].key));
        ReleaseSRWLockExclusive(&created_lock);
        if (!keyed) {
            own_snap_make_refuse(r[i].key, "rekey");
            continue;
        }
        if (!own_snap_cr.row.made++) {
            own_snap_cr.row.made_rt = zone_rt;
        }
        if (own_snap_zref_give((unsigned char *)(uintptr_t)zone, zone_rt, &r[i])) {
            own_snap_cr.row.zref++;
        } else {
            own_snap_cr.row.zref_none++;
        }
        own_snap_make_kids(&r[i], (unsigned char *)(uintptr_t)zone, sector, keys, rt, nk, add_ok);
    }
}

/* Which zone each object sits in (session/own_snap/zone_of.h). */
static int own_snap_zones_strip(const unsigned char *data, size_t *size, uint64_t tick);
static void own_snap_zones_take(void);
static void own_snap_zones_row(char *text, size_t size);

/* The sections with a record per object. */
#define OWN_SNAP_SECTIONS 16
#define OWN_SNAP_EACH(X) \
    X(0, health)         \
    X(1, pose)           \
    X(2, shield)         \
    X(3, nav)            \
    X(4, navt)           \
    X(5, attn)           \
    X(6, flight)         \
    X(7, spline)         \
    X(8, agent)          \
    X(9, route)          \
    X(10, param)         \
    X(11, dock)          \
    X(12, steer)         \
    X(13, steerpt)       \
    X(14, solver)        \
    X(15, pcsv)
/* And the times of the ships' flight controllers (AGTT: when each last looked at its travel drive), one record beside each
 * AGENT record. They count as a part of it: the index has four bits for each of 16 sections. */
#define OWN_SNAP_EACH_RECORD(X) \
    OWN_SNAP_EACH(X)            \
    X(8, agtt)
/* And what a ship does on its way into a dock or out of it (does_of.h), and the ways the models keep that fly a spline: told and
 * taken in with the ship, and in no index; in a sum are of these the place in a dock's line and the ways (sums.h, bends_of.h). */
#define OWN_SNAP_EACH_TOLD(X) \
    OWN_SNAP_EACH_RECORD(X)   \
    X(3, pbnk)                \
    X(12, undk)               \
    X(7, splm)                \
    X(7, splme)               \
    X(7, splmseg)
/* Of a parsed package only these, for the narrow admission; the arrays stay `parsed`'s. */
static void own_snap_narrow(const join_tables *parsed, join_tables *keep) {
    memset(keep, 0, sizeof(*keep));
    keep->gate = parsed->gate;
    keep->version = parsed->version;
    keep->flags = parsed->flags;
#define OWN_SNAP_KEEP(s, f) \
    keep->f = parsed->f;    \
    keep->n##f = parsed->n##f;
    OWN_SNAP_EACH_RECORD(OWN_SNAP_KEEP)
    OWN_SNAP_KEEP(3, pbnk)
    OWN_SNAP_KEEP(12, undk)
#undef OWN_SNAP_KEEP
}

/* An admission writes a far ship's Agent, controller and banks by hand, and X4 has no order for that. With
 * X4MP_V3_REGISTER on, none of the ships of `t`, the records just admitted, may sleep through the next pass. */
static void own_snap_wake(const join_tables *t) {
#ifdef X4_RUST_BRIDGE
    const size_t n = (size_t)t->nnav + t->nagent;
    if (!n || !x4v3r_watches()) {
        return;
    }
    uint64_t *runtimes = malloc(n * sizeof(*runtimes)); /* without memory: every ship is awake */
    for (uint32_t i = 0; runtimes && i < t->nnav; i++) {
        runtimes[i] = own_snap_runtime(t->nav[i].portable);
    }
    for (uint32_t i = 0; runtimes && i < t->nagent; i++) {
        runtimes[t->nnav + i] = own_snap_runtime(t->agent[i].portable);
    }
    x4v3r_told(runtimes, n);
    free(runtimes);
#else
    (void)t;
#endif
}

/* Every other client at the same boundary: wait for the host's file (at most `wait_ms`), parse it and admit its world
 * sections into the running world. The join's own receive state is kept aside and put back after. */
static int own_snap_apply(const char *path, uint64_t tick, unsigned wait_ms, int narrow, char *why,
                          size_t n) {
    LARGE_INTEGER f, t0, t1, t2, t3;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    FILE *file = NULL;
    for (unsigned waited = 0; !(file = fopen(path, "rb")) && waited < wait_ms; waited += 20) {
        Sleep(20);
    }
    if (!file) {
        snprintf(why, n, "no_file");
        return 0;
    }
    QueryPerformanceCounter(&t1);
    fseek(file, 0, SEEK_END);
    long size = ftell(file);
    fseek(file, 0, SEEK_SET);
    unsigned char *data = size > 0 ? malloc((size_t)size) : NULL;
    int ok = data && fread(data, 1, (size_t)size, file) == (size_t)size;
    fclose(file);
    if (!ok) {
        free(data);
        snprintf(why, n, "read");
        return 0;
    }
    /* the host's client-only keys ride behind the package (own_snap_gone_append) */
    uint64_t gone[OWN_SNAP_GONE_MAX];
    uint32_t ngone = 0;
    size_t body = (size_t)size;
    /* the host-only zones' make records ride last (own_snap_make_build); too large for the stack */
    static own_snap_make_rec make[OWN_SNAP_MAKE_MAX];
    uint32_t nmake = 0;
    /* and behind them the zones of the package's objects (own_snap_zones_append) */
    const int zone_trailer = own_snap_zones_strip(data, &body, tick);
    const int made_trailer = zone_trailer < 0 ? -1
                                              : own_snap_trailer_strip(data, &body, tick, OWN_SNAP_MAKE_MAGIC,
                                                                       sizeof(*make), OWN_SNAP_MAKE_MAX, make, &nmake);
    const int trailer = made_trailer < 0 ? -1 : own_snap_gone_strip(data, &body, tick, gone, &ngone);
    if (trailer < 0) {
        free(data);
        snprintf(why, n, zone_trailer < 0 ? "zone_trailer" : made_trailer < 0 ? "make_trailer" : "gone_trailer");
        return 0;
    }
    size = (long)body;
    join_tables parsed;
    memset(&parsed, 0, sizeof(parsed));
    const char *parse_why = "parse";
    ok = join_package_parse_own(data, (size_t)size, &parsed, &parse_why);
    free(data);
    if (!ok) {
        join_tables_free(&parsed);
        snprintf(why, n, "parse:%s", parse_why ? parse_why : "-");
        return 0;
    }
    if (parsed.gate.tick != tick) {
        join_tables_free(&parsed);
        snprintf(why, n, "tick:%llu", (unsigned long long)parsed.gate.tick);
        return 0;
    }
    QueryPerformanceCounter(&t2);
    /* the host's zones are made (and keyed) BEFORE the admission: its identities then
     * hold them, so the route and nav records that name a made zone map to it (once made them
     * after: none could) */
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    own_snap_cr.row.refused_why = "-";
    own_snap_make_release(); /* the last apply's zones: their ships moved in or not */
    LARGE_INTEGER m0 = t2, m1 = t2;
    if (nmake) {
        own_snap_make(make, nmake);
        QueryPerformanceCounter(&m1);
    }
    own_snap_zones_take(); /* the places the admission writes are in the frames of these zones */
    memcpy(&own_snap_rx_saved, &join_rx, sizeof(join_rx));
    memset(&join_rx, 0, sizeof(join_rx));
    if (narrow) { /* the per-object sections only; the arrays stay owned by `parsed` */
        own_snap_narrow(&parsed, &join_rx.t);
    } else {
        join_rx.t = parsed;
    }
    join_rx.mode = JOIN_REPORT;
    join_world_narrow = narrow; /* no global step on the emptied sections (EVQT would empty the queue) */
    /* the scope: op 5's identities at this step instead of the whole world's (join_world_ids) */
    const int scoped = narrow && own_snap_scope_kept(tick);
    int (*ids_before)(join_tables *) = join_world_ids;
    if (scoped) {
        own_snap_admit_tick = tick;
        join_world_ids = own_snap_kept_identities;
        join_ref_outside = own_snap_runtime; /* a route out of the sector, a target elsewhere */
    }
    join_refs_outside = 0;
    const int guarded = narrow && own_snap_guard_on;
    own_snap_guard_kept = 0;
    own_snap_guarded = 0;
    if (guarded) {
        own_snap_guarded = own_snap_ship_of((const unsigned char *)x4_component_pointer(view_points[0]));
        own_snap_guard_inner = join_world_ids;
        join_world_ids = own_snap_guard_ids;
    }
    int admitted = join_admit_world();
    own_snap_wake(&join_rx.t);
    join_world_ids = ids_before;
    join_ref_outside = NULL;
    join_world_narrow = 0;
    QueryPerformanceCounter(&t3);
    LARGE_INTEGER t4 = t3;
    memset(&own_snap_rm, 0, sizeof(own_snap_rm));
    if (admitted && ngone) {
        own_snap_remove(gone, ngone);
        QueryPerformanceCounter(&t4);
    }
    own_snap_cr.row.unmapped = (uint32_t)join_rx.route_unmapped;
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=client narrow=%d tick=%llu bytes=%ld admitted=%d wait_us=%llu parse_us=%llu admit_us=%llu"
             " health=%u/%u+%u pose=%u/%u shield=%u/%u nav=%u/%u solver=%u/%u steer=%u/%u flight=%u/%u"
             " agent=%u/%u route=%u/%u param=%u/%u dock=%u/%u attn=%u lvl=%u missing=%u/%u shape=%u/%u"
             " evqt_rm=%u",
             narrow, (unsigned long long)tick, size, admitted, (unsigned long long)own_snap_us(t0, t1, f),
             (unsigned long long)own_snap_us(t1, t2, f), (unsigned long long)own_snap_us(m1, t3, f),
             (unsigned)join_rx.health_hull_fixed, (unsigned)join_rx.health_applied,
             (unsigned)join_rx.health_shield_fixed, (unsigned)join_rx.pose_fixed,
             (unsigned)join_rx.pose_applied, (unsigned)join_rx.shield_fixed, (unsigned)join_rx.shield_applied,
             (unsigned)join_rx.nav_fixed, (unsigned)join_rx.nav_applied, (unsigned)join_rx.solver_fixed,
             (unsigned)join_rx.solver_applied, (unsigned)join_rx.steer_fixed, (unsigned)join_rx.steer_applied,
             (unsigned)join_rx.flight_fixed, (unsigned)join_rx.flight_applied, (unsigned)join_rx.agent_fixed,
             (unsigned)join_rx.agent_applied, (unsigned)join_rx.route_fixed, (unsigned)join_rx.route_applied,
             (unsigned)join_rx.param_fixed, (unsigned)join_rx.param_applied, (unsigned)join_rx.dock_fixed,
             (unsigned)join_rx.dock_applied, (unsigned)join_rx.attn_due_fixed,
             (unsigned)join_rx.attn_level_fixed, (unsigned)join_rx.health_missing,
             (unsigned)join_rx.pose_missing, (unsigned)join_rx.health_shape, (unsigned)join_rx.pose_shape,
             (unsigned)join_rx.evqt_removed);
    { /* what was told and not written: such an object stays apart in every later round, too. flight_other: agents
       * without a model of their own (nothing told) and models the package does not carry */
        const size_t used = strlen(own_snap_status_text);
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used,
                 " refs_out=%u curves_grown=%u flight_other=%u left_flight=%u left_agent=%u left_route=%u"
                 " left_param=%u",
                 join_refs_outside, (unsigned)join_rx.flight_spline, (unsigned)join_rx.flight_other,
                 (unsigned)(join_rx.flight_missing + join_rx.flight_kind + join_rx.flight_shape +
                            join_rx.flight_alloc),
                 (unsigned)(join_rx.agent_missing + join_rx.agent_shape),
                 (unsigned)(join_rx.route_missing + join_rx.route_other + join_rx.route_unmapped +
                            join_rx.route_shape),
                 (unsigned)(join_rx.param_missing + join_rx.param_unmapped + join_rx.param_shape));
    }
    if (own_snap_scope_n) {
        const size_t used = strlen(own_snap_status_text);
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used, " scope=%u scoped_ids=%d",
                 own_snap_scope_n, scoped);
    }
    if (guarded) {
        const size_t used = strlen(own_snap_status_text);
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used,
                 " guard_ship=%llx guard_kept=%u", (unsigned long long)own_snap_guarded,
                 (unsigned)own_snap_guard_kept);
    }
    if (trailer > 0) { /* the removal; the runtime-ID heads (the host's at its capture, this client's now) */
        unsigned char *map = rid_map();
        const size_t used = strlen(own_snap_status_text);
        snprintf(
                own_snap_status_text + used, sizeof(own_snap_status_text) - used,
                " gone=%u removed=%u with=%u absent=%u refused=%u refused_key=%llx refused_why=%s remove_us=%llu"
                " rid_host=%llx rid_client=%llx ending=%u",
                own_snap_rm.gone, own_snap_rm.removed, own_snap_rm.with, own_snap_rm.absent,
                own_snap_rm.refused, (unsigned long long)own_snap_rm.refused_key, own_snap_rm.refused_why,
                (unsigned long long)own_snap_us(t3, t4, f), (unsigned long long)parsed.gate.rid_next,
                (unsigned long long)(map ? rid_next(map) : 0), own_snap_rm.ending);
    }
    if (zone_trailer > 0) {
        own_snap_zones_row(own_snap_status_text, sizeof(own_snap_status_text));
    }
    if (made_trailer > 0) { /* the host-only zones made here */
        const size_t used = strlen(own_snap_status_text);
        snprintf(
                own_snap_status_text + used, sizeof(own_snap_status_text) - used,
                " make=%u made=%u exists=%u make_refused=%u make_refused_key=%llx make_refused_why=%s made_rt=%llx"
                " kids=%u kids_found=%u kids_in=%u make_us=%llu zref=%u zref_none=%u zref_host=%d/%u"
                " route_unmapped=%u kids_moved=%u kids_unmoved=%u zone_in=%u made_now=%u",
                own_snap_cr.row.make, own_snap_cr.row.made, own_snap_cr.row.exists, own_snap_cr.row.refused,
                (unsigned long long)own_snap_cr.row.refused_key, own_snap_cr.row.refused_why,
                (unsigned long long)own_snap_cr.row.made_rt, own_snap_cr.row.kids, own_snap_cr.row.kids_found,
                own_snap_cr.row.kids_in, (unsigned long long)own_snap_us(m0, m1, f), own_snap_cr.row.zref,
                own_snap_cr.row.zref_none, nmake ? make[0].zref_count : 0, nmake ? make[0].zref_has : 0u,
                own_snap_cr.row.unmapped, own_snap_cr.row.kids_moved, own_snap_cr.row.kids_unmoved,
                own_snap_cr.row.zone_in, own_snap_cr.row.made_now);
    }
    join_tables_free(&parsed); /* join_rx.t is `parsed` or a view into it */
    memcpy(&join_rx, &own_snap_rx_saved, sizeof(join_rx));
    if (!admitted) {
        snprintf(why, n, "admit_refused");
        return 0;
    }
    return 1;
}

/* The forced split of the test (one client only): the hull of `runtime`'s object times 0.999. */
static int own_snap_force(uint64_t runtime, char *why, size_t n) {
    unsigned char *object = join_object(runtime);
    double hull = 0.0;
    if (!object || !join_read(object + JOIN_HULL, &hull, 8) || !(hull > 1.0)) {
        snprintf(why, n, "object");
        return 0;
    }
    double want = hull * 0.999;
    memcpy(object + JOIN_HULL, &want, 8);
    snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=forced runtime=%llx hull=%.6f->%.6f",
             (unsigned long long)runtime, hull, want);
    return 1;
}

/* ---- Mode 4: the keyed diff ----
 * Every client but the host captures its own side table at R and sends an index: per portable key one hash over its
 * records in the 16 per-object sections (the narrow set). The host compares it with its own index; the keys whose hash
 * differs or that only the host has are the objects to repair. The index also carries 4 bits per section (the top
 * nibble of each record hash, XORed per key and section), so the host can name the differing sections. */
static const char *const own_snap_section_names[OWN_SNAP_SECTIONS] = {
        "health", "pose",  "shield", "nav",  "navt",  "attn",    "flight", "spline",
        "agent",  "route", "param",  "dock", "steer", "steerpt", "solver", "pcsv"};

typedef struct {
    uint64_t key, hash, nib;
} own_snap_ix; /* the index file: "X4OSKIX1", uint64 tick, uint64 count, then `count` entries sorted by key */

static uint64_t own_snap_fold(uint64_t x) {
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    x ^= x >> 33;
    x *= 0xc4ceb9fe1a85ec53ULL;
    return x ^ (x >> 33);
}

static uint64_t own_snap_bytes(const void *data, size_t size, uint64_t seed) {
    const unsigned char *b = data;
    uint64_t h = own_snap_fold(seed * 0x9e3779b97f4a7c15ULL + size);
    size_t i = 0;
    for (; i + 8 <= size; i += 8) {
        uint64_t w;
        memcpy(&w, b + i, 8);
        h = ((h ^ w) * 0x100000001b3ULL);
        h ^= h >> 29;
    }
    uint64_t tail = 0;
    memcpy(&tail, b + i, size - i);
    return own_snap_fold(h ^ tail);
}

static int own_snap_ix_cmp(const void *a, const void *b) {
    uint64_t x = ((const own_snap_ix *)a)->key, y = ((const own_snap_ix *)b)->key;
    return x < y ? -1 : x > y;
}

static void own_snap_zones_sum(const join_tables *t, own_snap_ix *e, uint32_t n);
/* The index of `t` (malloc'd, sorted by key, one entry per key); `records` = the records hashed. */
static own_snap_ix *own_snap_index_of(const join_tables *t, uint32_t *count, uint64_t *records) {
    size_t total = 0, k = 0;
#define OWN_SNAP_COUNT(s, f) total += t->n##f;
    OWN_SNAP_EACH_RECORD(OWN_SNAP_COUNT)
#undef OWN_SNAP_COUNT
    own_snap_ix *e = malloc((total ? total : 1) * sizeof(*e));
    if (!e) {
        return NULL;
    }
#define OWN_SNAP_HASH(s, f)                                                     \
    for (uint32_t i = 0; i < t->n##f; i++) {                                    \
        const uint64_t h = own_snap_bytes(&t->f[i], sizeof(t->f[i]), (s) + 1u); \
        e[k].key = t->f[i].portable;                                            \
        e[k].hash = h;                                                          \
        e[k].nib = (h >> 60) << (4u * (s));                                     \
        k++;                                                                    \
    }
    OWN_SNAP_EACH_RECORD(OWN_SNAP_HASH)
#undef OWN_SNAP_HASH
    *records = k;
    qsort(e, k, sizeof(*e), own_snap_ix_cmp);
    size_t m = 0;
    for (size_t i = 0; i < k; i++) {
        if (m && e[m - 1].key == e[i].key) { /* order-free: equal records in any order give the same entry */
            e[m - 1].hash += e[i].hash;
            e[m - 1].nib ^= e[i].nib;
        } else {
            e[m++] = e[i];
        }
    }
    own_snap_zones_sum(t, e, (uint32_t)m);
    *count = (uint32_t)m;
    return e;
}

/* op 5, a client at the boundary after step `tick`: its own index into `path`.idx. */
static int own_snap_index(const char *path, uint64_t tick, char *why, size_t n) {
    LARGE_INTEGER f, t0, t1, t2, t3;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    join_tables t;
    own_snap_scope_path = 0; /* the index hashes the 16 sections only: no PATH under a scope */
    const int captured = own_snap_tables(&t, tick, own_snap_walk_on(), why, n);
    own_snap_scope_path = 1;
    if (!captured) {
        return 0;
    }
    QueryPerformanceCounter(&t1);
    uint32_t count = 0;
    uint64_t records = 0;
    own_snap_ix *e = own_snap_index_of(&t, &count, &records);
    join_tables_free(&t);
    if (!e) {
        snprintf(why, n, "memory");
        return 0;
    }
    QueryPerformanceCounter(&t2);
    const size_t size = 24 + (size_t)count * sizeof(*e);
    unsigned char *data = malloc(size);
    if (!data) {
        free(e);
        snprintf(why, n, "memory");
        return 0;
    }
    const uint64_t head[2] = {tick, count};
    memcpy(data, "X4OSKIX1", 8);
    memcpy(data + 8, head, 16);
    memcpy(data + 24, e, (size_t)count * sizeof(*e));
    free(e);
    char name[MAX_PATH];
    snprintf(name, sizeof(name), "%s.idx", path);
    int ok = own_snap_write(name, data, size);
    free(data);
    if (!ok) {
        snprintf(why, n, "write");
        return 0;
    }
    QueryPerformanceCounter(&t3);
    snprintf(
            own_snap_status_text, sizeof(own_snap_status_text),
            "role=index tick=%llu keys=%u records=%llu idx_bytes=%llu capture_us=%llu index_us=%llu write_us=%llu"
            " walk=%d cap_world=%s",
            (unsigned long long)tick, count, (unsigned long long)records, (unsigned long long)size,
            (unsigned long long)own_snap_us(t0, t1, f), (unsigned long long)own_snap_us(t1, t2, f),
            (unsigned long long)own_snap_us(t2, t3, f), own_snap_walk_on(), own_snap_cap_world);
    own_snap_scope_note();
    return 1;
}

/* the SMALL index for the inputs: "X4OSKIX2", tick, count, then per key 12 bytes (the key, then the
 * hash folded to 32 bits: own_snap_h32), no section nibbles; half the bytes of "X4OSKIX1"'s 24 (63.8 KB = 265
 * input parts for a sector's 2,655 keys). Op 9 sends it; op 10 writes it as it came; op 6 reads both forms and, for a
 * small one, compares its own hashes folded the same way (the differing sections are then not named: sections=-). */
#define OWN_SNAP_IX2 12u
#define OWN_SNAP_IDX_MAX (4u << 20) /* one index on the inputs (below) */
static uint32_t own_snap_h32(uint64_t h) {
    return (uint32_t)(h ^ (h >> 32));
}
/* An index's entry size by its magic and length (24 or OWN_SNAP_IX2), 0 when the shape is not an index's. */
static size_t own_snap_idx_shape(const unsigned char *data, size_t size) {
    uint64_t c = 0;
    if (size < 24 || size > OWN_SNAP_IDX_MAX) {
        return 0;
    }
    const size_t each = !memcmp(data, "X4OSKIX1", 8)   ? sizeof(own_snap_ix)
                        : !memcmp(data, "X4OSKIX2", 8) ? OWN_SNAP_IX2
                                                       : 0;
    memcpy(&c, data + 16, 8);
    return each && c <= (OWN_SNAP_IDX_MAX - 24) / each && size == 24 + (size_t)c * each ? each : 0;
}
/* A full index's bytes -> the small form (malloc'd; *out bytes); NULL when not a full index. */
static unsigned char *own_snap_idx_small(const unsigned char *data, size_t size, size_t *out) {
    if (own_snap_idx_shape(data, size) != sizeof(own_snap_ix)) {
        return NULL;
    }
    uint64_t c = 0;
    memcpy(&c, data + 16, 8);
    unsigned char *s = malloc(24 + (size_t)c * OWN_SNAP_IX2);
    if (!s) {
        return NULL;
    }
    memcpy(s, data, 24);
    memcpy(s, "X4OSKIX2", 8);
    for (uint64_t i = 0; i < c; i++) {
        own_snap_ix e;
        memcpy(&e, data + 24 + i * sizeof(e), sizeof(e));
        const uint32_t h = own_snap_h32(e.hash);
        memcpy(s + 24 + i * OWN_SNAP_IX2, &e.key, 8);
        memcpy(s + 24 + i * OWN_SNAP_IX2 + 8, &h, 4);
    }
    *out = 24 + (size_t)c * OWN_SNAP_IX2;
    return s;
}

/* An index at `path`.idx (waited for at most `wait_ms`; deleted after reading unless `keep`), of step `tick`
 * (UINT64_MAX: any; *step = its step). A small index's entries come with hash = its 32 bits, nib = 0, *small = 1. */
static own_snap_ix *own_snap_index_read(const char *path, uint64_t tick, unsigned wait_ms, uint32_t *count,
                                        size_t *bytes, int keep, uint64_t *step, int *compact, char *why,
                                        size_t n) {
    char name[MAX_PATH];
    snprintf(name, sizeof(name), "%s.idx", path);
    FILE *file = NULL;
    for (unsigned waited = 0; !(file = fopen(name, "rb")) && waited < wait_ms; waited += 20) {
        Sleep(20);
    }
    if (!file) {
        snprintf(why, n, "no_index");
        return NULL;
    }
    unsigned char head[24];
    uint64_t at = 0, c = 0;
    own_snap_ix *e = NULL;
    int ok = fread(head, 1, 24, file) == 24;
    const int two = ok && !memcmp(head, "X4OSKIX2", 8);
    ok = ok && (two || !memcmp(head, "X4OSKIX1", 8));
    if (ok) {
        memcpy(&at, head + 8, 8);
        memcpy(&c, head + 16, 8);
        ok = (tick == UINT64_MAX || at == tick) && c < 0x10000000u &&
             (e = malloc((size_t)(c ? c : 1) * sizeof(*e))) != NULL;
        if (ok && !two) {
            ok = fread(e, sizeof(*e), (size_t)c, file) == (size_t)c;
        }
        for (uint64_t i = 0; ok && two && i < c; i++) {
            unsigned char b[OWN_SNAP_IX2];
            uint32_t h = 0;
            ok = fread(b, 1, sizeof(b), file) == sizeof(b);
            memcpy(&e[i].key, b, 8);
            memcpy(&h, b + 8, 4);
            e[i].hash = h;
            e[i].nib = 0;
        }
    }
    fclose(file);
    if (!keep) {
        DeleteFileA(name);
    }
    for (uint64_t i = 1; ok && i < c; i++) {
        ok = e[i - 1].key < e[i].key;
    }
    if (!ok) {
        free(e);
        snprintf(why, n, "index:%s", at && tick != UINT64_MAX && at != tick ? "tick" : "shape");
        return NULL;
    }
    *count = (uint32_t)c;
    *bytes = 24 + (size_t)c * (two ? OWN_SNAP_IX2 : sizeof(*e));
    if (step) {
        *step = at;
    }
    if (compact) {
        *compact = two;
    }
    return e;
}

/* the index's transport by the lockstep inputs (ops 9 / 10): the client's index travels as hex in input
 * parts, so the host and the client need no shared folder for it. OWN_SNAP_IDX_MAX bounds one index (a scoped one is a
 * few KB; the whole world's ~10 MB is not meant to travel this way): defined above, with the small index. */

/* An index file's bytes -> lower-case hex (malloc'd, NUL-terminated); 0 when the shape is not an index's. */
static char *own_snap_idx_hex(const unsigned char *data, size_t size) {
    if (!own_snap_idx_shape(data, size)) {
        return NULL;
    }
    static const char digits[] = "0123456789abcdef";
    char *hex = malloc(2 * size + 1);
    if (!hex) {
        return NULL;
    }
    for (size_t i = 0; i < size; i++) {
        hex[2 * i] = digits[data[i] >> 4];
        hex[2 * i + 1] = digits[data[i] & 15];
    }
    hex[2 * size] = 0;
    return hex;
}

/* hex (`len` digits) -> an index's bytes with its step set to `tick` (malloc'd; *size); 0 when not an index's shape. */
static unsigned char *own_snap_idx_unhex(const char *hex, size_t len, uint64_t tick, size_t *size) {
    if (len % 2 || len / 2 < 24 || len / 2 > OWN_SNAP_IDX_MAX) {
        return NULL;
    }
    const size_t n = len / 2;
    unsigned char *data = malloc(n);
    if (!data) {
        return NULL;
    }
    for (size_t i = 0; i < n; i++) {
        int v = 0;
        for (int j = 0; j < 2; j++) {
            const char ch = hex[2 * i + (size_t)j];
            const int d = ch >= '0' && ch <= '9' ? ch - '0' : ch >= 'a' && ch <= 'f' ? ch - 'a' + 10 : -1;
            if (d < 0) {
                free(data);
                return NULL;
            }
            v = v * 16 + d;
        }
        data[i] = (unsigned char)v;
    }
    if (!own_snap_idx_shape(data, n)) {
        free(data);
        return NULL;
    }
    /* the step op 6 checks: the host's repair step, or the index's own step when the host indexed it */
    memcpy(data + 8, &tick, 8);
    *size = n;
    return data;
}

/* op 9, a client: `path`.idx (op 5's, written at this step) as hex in the small form, the file
 * deleted. -> malloc'd hex or 0. */
static char *own_snap_index_take(const char *path, char *why, size_t n) {
    char name[MAX_PATH];
    snprintf(name, sizeof(name), "%s.idx", path);
    FILE *file = fopen(name, "rb");
    if (!file) {
        snprintf(why, n, "no_index");
        return NULL;
    }
    unsigned char *data = malloc(OWN_SNAP_IDX_MAX);
    const size_t size = data ? fread(data, 1, OWN_SNAP_IDX_MAX, file) : 0;
    const int whole = data && fgetc(file) == EOF;
    fclose(file);
    DeleteFileA(name);
    size_t small_size = 0;
    unsigned char *compact = whole ? own_snap_idx_small(data, size, &small_size) : NULL;
    char *hex = compact ? own_snap_idx_hex(compact, small_size) : NULL;
    free(compact);
    free(data);
    if (!hex) {
        snprintf(why, n, whole ? "index:shape" : "index:size");
    }
    return hex;
}

/* op 10, the host: a client's index from hex ("<path>|<hex>") into `path`.idx, its step set to `tick`. */
static int own_snap_index_put(const char *text, uint64_t tick, char *why, size_t n) {
    const char *bar = strchr(text, '|');
    if (!bar || bar == text || (size_t)(bar - text) >= MAX_PATH - 8) {
        snprintf(why, n, "args");
        return 0;
    }
    char name[MAX_PATH];
    snprintf(name, sizeof(name), "%.*s.idx", (int)(bar - text), text);
    size_t size = 0;
    unsigned char *data = own_snap_idx_unhex(bar + 1, strlen(bar + 1), tick, &size);
    if (!data) {
        snprintf(why, n, "index:shape");
        return 0;
    }
    const size_t each = own_snap_idx_shape(data, size);
    const int ok = own_snap_write(name, data, size);
    free(data);
    if (!ok) {
        snprintf(why, n, "write");
        return 0;
    }
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=index_put tick=%llu keys=%llu idx_bytes=%llu small=%d", (unsigned long long)tick,
             (unsigned long long)((size - 24) / each), (unsigned long long)size, each == OWN_SNAP_IX2);
    return 1;
}

/* The keys to repair (malloc'd, sorted): host keys whose hash differs from the client's, and host-only keys. The row
 * names the counts, the differing sections and the first four keys (key/runtime/section mask). the narrow
 * repair neither makes nor removes objects, so a key on one side only leaves the client apart: the row says
 * needs_resync=1 and names the first host-only key (key/runtime/class) and the first client-only key. */
/* the client-only keys (at most OWN_SNAP_GONE_MAX, in key order) go to the client as the package's
 * 'gone' trailer (own_snap_gone_append): `gone` = how many were sent; the client removes them (own_snap_remove). */
typedef struct {
    uint64_t *w;
    uint32_t nw, differ, host_only, client_only;
    uint32_t section[OWN_SNAP_SECTIONS];
    uint64_t apart_host, apart_host_rt, apart_client;
    uint32_t apart_host_class;
    char sample[200];
    uint64_t g[OWN_SNAP_GONE_MAX];
    uint32_t ng, gone;
    uint64_t hk[OWN_SNAP_MAKE_MAX]; /* the first host-only keys of class WORLD_KEY_CREATED that are zones */
    uint32_t nhk; /* how many hk holds */
    uint32_t nlooked; /* host-only keys made in this session that were looked at; */
    uint32_t over; /* zones hk has no room for, and such keys behind the last look */
    uint32_t made; /* host-only zones sent as make records (own_snap_make_build) */
    uint32_t kids_over; /* made records with more children than they name (kids_all > nkids) */
} own_snap_diff;

/* Apart for good unless every client-only key went to the client for removal and every host-only key as a zone to
 * make (whether its ships follow is the next census's answer). */
static int own_snap_needs_resync(const own_snap_diff *d) {
    return d->host_only > d->made || d->client_only > d->gone || d->kids_over;
}

/* The object `runtime` is a zone: the only thing the others make of what they are told. A list of all that is new was full
 * of a new ship's parts (it holds OWN_SNAP_MAKE_MAX) before a new zone came, and nobody told that one. */
static int own_snap_make_is(uint64_t runtime) {
    return own_snap_is_class(join_object(runtime), X4_ZONE_CLASS_ZONE);
}
static int (*own_snap_make_zone)(uint64_t runtime) = own_snap_make_is; /* a test has its own */

static const join_id_rec *own_snap_id_of(const join_tables *t, uint64_t portable) {
    for (uint32_t k = 0; k < t->nids; k++) {
        if (t->ids[k].portable == portable) {
            return &t->ids[k];
        }
    }
    return NULL;
}

/* The record of the `zone` with the key `key` in `sector`: where it is and what keeps it alive here, not what is in it. */
static void own_snap_make_head(unsigned char *zone, uint64_t key, unsigned char *sector, uint64_t sector_key,
                               own_snap_make_rec *r) {
    _Alignas(16) float m[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    uint64_t runtime = 0;
    ((own_snap_transform_fn)(void *)X4P(OWN_SNAP_TRANSFORM))(zone, m, sector, 0);
    memset(r, 0, sizeof(*r));
    r->key = key;
    r->sector = sector_key;
    memcpy(r->pos, m, 12);
    if (join_read(zone + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8)) {
        own_snap_zref_read(runtime, r);
    }
}
/* the host's make records (at most OWN_SNAP_MAKE_MAX) of `d`'s host-only created keys whose object is
 * a zone in a sector with a key; `t` = the host's identities (a scoped capture names only the scope's children). */
static uint32_t own_snap_make_build(const join_tables *t, const own_snap_diff *d, own_snap_make_rec *out) {
    uint32_t n = 0;
    for (uint32_t k = 0; k < d->nhk && n < OWN_SNAP_MAKE_MAX; k++) {
        const join_id_rec *id = own_snap_id_of(t, d->hk[k]);
        unsigned char *zone = id ? join_object(id->runtime) : NULL, *sector = NULL;
        uint64_t sector_rt = 0, sector_key = 0;
        if (!own_snap_is_class(zone, X4_ZONE_CLASS_ZONE) ||
            !join_read(zone + OWN_SNAP_PARENT_OFFSET, &sector, 8) ||
            !own_snap_is_class(sector, X4_CLASS_SECTOR) || !join_read(sector + 8, &sector_rt, 8)) {
            continue;
        }
        for (uint32_t j = 0; j < t->nids && !sector_key; j++) {
            sector_key = t->ids[j].runtime == sector_rt ? t->ids[j].portable : 0;
        }
        if (!sector_key) {
            continue;
        }
        own_snap_make_rec *r = &out[n++];
        own_snap_make_head(zone, d->hk[k], sector, sector_key, r);
        for (uint32_t j = 0; j < t->nids; j++) {
            const unsigned char *kid = join_object(t->ids[j].runtime);
            uintptr_t up = 0;
            if (kid && join_read(kid + OWN_SNAP_PARENT_OFFSET, &up, 8) && up == (uintptr_t)zone) {
                if (r->nkids < OWN_SNAP_MAKE_KIDS) {
                    r->kids[r->nkids++] = t->ids[j].portable;
                }
                r->kids_all++;
            }
        }
    }
    return n;
}

/* `small`: the client's index is the small form (hash = 32 bits, no nibbles): the host's hashes are folded the same
 * way and no section is named. */
static int own_snap_compare(const join_tables *t, const own_snap_ix *h, uint32_t nh, const own_snap_ix *c,
                            uint32_t nc, int compact, own_snap_diff *d) {
    memset(d, 0, sizeof(*d));
    d->w = malloc((size_t)(nh ? nh : 1) * sizeof(*d->w));
    if (!d->w) {
        return 0;
    }
    size_t used = 0;
    uint32_t i = 0, j = 0;
    while (i < nh || j < nc) {
        if (j >= nc || (i < nh && h[i].key < c[j].key)) {
            const int is_new = (h[i].key & CREATED_BIT) != 0;
            const int is_looked_at = !d->host_only || (is_new && d->nlooked < OWN_SNAP_MAKE_LOOK);
            const join_id_rec *id = is_looked_at ? own_snap_id_of(t, h[i].key) : NULL;
            d->nlooked += is_new && is_looked_at;
            d->over += is_new && !is_looked_at;
            if (!d->host_only++) {
                d->apart_host = h[i].key;
                d->apart_host_rt = id ? id->runtime : 0;
                d->apart_host_class = id ? id->klass : 0;
            }
            if (id && id->klass == WORLD_KEY_CREATED && own_snap_make_zone(id->runtime)) {
                if (d->nhk < OWN_SNAP_MAKE_MAX) {
                    d->hk[d->nhk++] = h[i].key;
                } else {
                    d->over++;
                }
            }
        } else if (i >= nh || c[j].key < h[i].key) {
            if (!d->client_only++) {
                d->apart_client = c[j].key;
            }
            if (d->ng < OWN_SNAP_GONE_MAX) {
                d->g[d->ng++] = c[j].key;
            }
            j++;
            continue;
        } else if ((compact ? (uint64_t)own_snap_h32(h[i].hash) : h[i].hash) == c[j].hash) {
            i++;
            j++;
            continue;
        } else {
            d->differ++;
        }
        const int both = j < nc && c[j].key == h[i].key;
        const uint64_t x = both && !compact ? h[i].nib ^ c[j].nib : 0;
        uint32_t mask = 0;
        for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
            if (both && (x >> (4u * s) & 15u)) {
                d->section[s]++;
                mask |= 1u << s;
            }
        }
        if (d->nw < 4) {
            const join_id_rec *id = own_snap_id_of(t, h[i].key);
            const uint64_t runtime = id ? id->runtime : 0;
            int m = snprintf(d->sample + used, sizeof(d->sample) - used, " w%u=%llx/%llx/%s%x", d->nw,
                             (unsigned long long)h[i].key, (unsigned long long)runtime, both ? "" : "h",
                             mask);
            used += m > 0 && (size_t)m < sizeof(d->sample) - used ? (size_t)m : 0;
        }
        d->w[d->nw++] = h[i].key;
        i++;
        if (both) {
            j++;
        }
    }
    return 1;
}

static int own_snap_has(const uint64_t *w, uint32_t n, uint64_t key) {
    uint32_t lo = 0, hi = n;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (w[mid] < key) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < n && w[lo] == key;
}

#ifdef X4_RUST_BRIDGE
/* Objects told by themselves (quick.h) since the first part of a turn came that is not whole yet, by the slot that tells it: what
 * its later parts say of them is older. */
typedef struct {
    uint64_t *keys; /* sorted */
    uint32_t n;
    int is_open; /* such a turn is under way */
} own_snap_newer_list;
static own_snap_newer_list own_snap_newer[9];
static const own_snap_newer_list *own_snap_newer_now; /* those of the turn that is taken in now; NULL: none is */
static int own_snap_is_newer(uint64_t key) {
    return own_snap_newer_now && own_snap_has(own_snap_newer_now->keys, own_snap_newer_now->n, key);
}
#endif

#include "session/own_snap/docks_of.h"
#include "session/own_snap/hulls_of.h"
#include "session/own_snap/scene_of.h"
#include "session/own_snap/zone_of.h"
#ifdef X4_RUST_BRIDGE
#include "session/own_snap/aboard_of.h"
#endif
#include "session/own_snap/flies_of.h"
#include "session/own_snap/ways_of.h"
#include "session/own_snap/drained_of.h"
#include "session/own_snap/drives_of.h"
#include "session/own_snap/awake_of.h"
#include "session/own_snap/fronts_of.h"
#include "session/own_snap/steers_of.h"
#include "session/own_snap/does_of.h"
#include "session/own_snap/bends_of.h"
#include "session/own_snap/anew_of.h"
#include "session/own_snap/solvers_of.h"
#include "session/own_snap/touches_of.h"
#include "session/own_snap/adrift_of.h"
#include "session/own_snap/powers_of.h"

/* The package of the keys to repair only: the 16 sections cut to them (each key keeps all its records, in their
 * order, so the per-object shapes FLIGHT/SPLINE/AGENT/ROUTE/PARAM/STEER hold), every other section empty. */
static int own_snap_cut_add(join_tables *cut, const join_tables *t, const own_snap_diff *d) {
    cut->gate = t->gate;
    cut->version = t->version;
    cut->flags = t->flags;
    int ok = 1;
#define OWN_SNAP_CUT(s, f)                                                              \
    if (ok && d->nw) {                                                                  \
        uint32_t kept = 0;                                                              \
        for (uint32_t i = 0; i < t->n##f; i++) {                                        \
            kept += (uint32_t)own_snap_has(d->w, d->nw, t->f[i].portable);              \
        }                                                                               \
        if (kept) {                                                                     \
            void *grown = realloc(cut->f, ((size_t)cut->n##f + kept) * sizeof(*t->f));  \
            ok = grown != NULL;                                                         \
            cut->f = ok ? grown : cut->f;                                               \
            for (uint32_t i = 0; ok && i < t->n##f; i++) {                              \
                if (own_snap_has(d->w, d->nw, t->f[i].portable)) {                      \
                    cut->f[cut->n##f++] = t->f[i];                                      \
                }                                                                       \
            }                                                                           \
        }                                                                               \
    }
    OWN_SNAP_EACH_TOLD(OWN_SNAP_CUT)
#undef OWN_SNAP_CUT
    return ok;
}
/* A record of a section: the key of its object, and where it stands. */
typedef struct {
    uint64_t key;
    uint32_t at;
} own_snap_spot;
static int own_snap_spot_cmp(const void *a, const void *b) {
    const own_snap_spot *l = a, *r = b;
    return l->key != r->key ? (l->key < r->key ? -1 : 1) : (l->at > r->at) - (l->at < r->at);
}
/* These `n` records of `size` bytes in the order of their keys, which stand `key_at` bytes in; the records of one object
 * stay as they stood. 0: no memory. */
static int own_snap_in_order(void *records, uint32_t n, size_t size, size_t key_at) {
    unsigned char *own = records;
    uint64_t last = 0, key = 0;
    uint32_t i = 0;
    for (; i < n; i++, last = key) {
        memcpy(&key, own + i * size + key_at, sizeof(key));
        if (key < last) {
            break;
        }
    }
    if (i == n) {
        return 1;
    }
    own_snap_spot *spots = malloc((size_t)n * sizeof(*spots));
    unsigned char *before = malloc((size_t)n * size);
    const int ok = spots && before;
    if (ok) {
        memcpy(before, own, (size_t)n * size);
        for (i = 0; i < n; i++) {
            memcpy(&spots[i].key, own + i * size + key_at, sizeof(spots[i].key));
            spots[i].at = i;
        }
        qsort(spots, n, sizeof(*spots), own_snap_spot_cmp);
        for (i = 0; i < n; i++) {
            memcpy(own + i * size, before + spots[i].at * size, size);
        }
    }
    free(spots);
    free(before);
    return ok;
}
/* The package of `cut`. A sector is read in portions (turn.h): each has its records in the order of their keys, the next
 * one begins again, and the parse takes a section in one order only (world_order). */
static int own_snap_cut_build(join_tables *cut, join_buf *out) {
    int sorted = 1;
#define OWN_SNAP_ORDER(s, f)                                                                               \
    if (sorted && cut->n##f > 1) {                                                                         \
        sorted = own_snap_in_order(cut->f, cut->n##f, sizeof(*cut->f),                                     \
                                   (size_t)((const unsigned char *)&cut->f->portable -                     \
                                            (const unsigned char *)cut->f));                               \
    }
    OWN_SNAP_EACH_TOLD(OWN_SNAP_ORDER)
#undef OWN_SNAP_ORDER
    /* PATH: X4's two lists with nothing in them, borrowed. The parse refuses a package without them (path_shape), and
     * the narrow apply does not read them: whole they were 430 KB of every carry. */
    join_path_rec path[2] = {{.kind = JOIN_PATH_KIND_MANAGER, .vector = 0},
                             {.kind = JOIN_PATH_KIND_MANAGER, .vector = 1}};
    cut->path = path;
    cut->npath = 2;
    const int ok = sorted && join_package_build_own(cut, out) && !out->failed;
    cut->path = NULL;
    cut->npath = 0;
    return ok;
}
static int own_snap_cut(const join_tables *t, const own_snap_diff *d, join_buf *out) {
    join_tables cut;
    memset(&cut, 0, sizeof(cut));
    const int ok = own_snap_cut_add(&cut, t, d) && own_snap_cut_build(&cut, out);
    join_tables_free(&cut);
    return ok;
}

/* op 6, the host at the boundary after step `tick`: its own index, the client's (`path`.idx, waited for at most
 * `wait_ms`), the compare, and the package of the differing objects into `path` (the client applies it with op 4).
 * `host` (the text "<path>|<host>"): the host's OWN index taken at the client's index step (op 5 into
 * `host`.idx, kept) instead of one from this step: the two indexes of the SAME step are compared (the client's
 * index was ~350 steps older than the host's and the second repair missed what had spread meanwhile); the package is
 * still cut from this step's capture. */
/* Three clients made the host capture the world once PER CLIENT (~1.3 s each): op 6's tables, and
 * its own index when it is from this step (no `host`), kept for the next op 6 of the same step when the caller says
 * more clients follow (`more`); freed by the last client's op 6 (more 0) or by any op 6 of another step. The users
 * between the calls only read them (const). */
static struct {
    int live;
    uint64_t tick;
    join_tables t;
    own_snap_ix *h; /* NULL: not made yet (the calls so far compared a kept `host` index) */
    uint32_t nh;
    uint64_t records;
} own_snap_kept;

static void own_snap_kept_free(void) {
    if (own_snap_kept.live) {
        free(own_snap_kept.h);
        join_tables_free(&own_snap_kept.t);
    }
    memset(&own_snap_kept, 0, sizeof(own_snap_kept));
}

/* the macro name of `object` (CREATE's first fact: what to make) into `out`; "-" when it does not read.
 * The name is an MSVC std::string at the macro's +0x20: inline below 16 bytes of capacity, else a pointer there. */
static void own_snap_macro_name(const unsigned char *object, char *out, size_t size) {
    uintptr_t macro = 0, text = 0;
    uint64_t length = 0, capacity = 0;
    snprintf(out, size, "-");
    if (!object || size < 2 || !join_read(object + X4_OFF_COMPONENT_MACRO, &macro, 8) || !macro ||
        !join_read((const unsigned char *)macro + X4_OFF_MACRO_NAME_LENGTH, &length, 8) ||
        !join_read((const unsigned char *)macro + X4_OFF_MACRO_NAME_CAPACITY, &capacity, 8) || !length ||
        length >= size || length > capacity) {
        return;
    }
    text = macro + X4_OFF_MACRO_NAME;
    if (capacity >= 16u && !join_read((const unsigned char *)text, &text, 8)) {
        return;
    }
    char name[128];
    if (length >= sizeof(name) || !text || !join_read((const unsigned char *)text, name, (size_t)length)) {
        return;
    }
    name[length] = 0;
    for (uint64_t i = 0; i < length; i++) {
        if (name[i] <= ' ' || name[i] > '~') {
            return;
        }
    }
    snprintf(out, size, "%s", name);
}

/* The end of one op 6: the tables (and this step's own index `own`, NULL when the call read a `host` index) kept for
 * the next client of this step (more), or freed. */
static void own_snap_keyed_done(join_tables *t, own_snap_ix *own, uint32_t nh, uint64_t records,
                                uint64_t tick, int more) {
    if (more) {
        own_snap_kept.live = 1;
        own_snap_kept.tick = tick;
        own_snap_kept.t = *t;
        if (own) {
            own_snap_kept.h = own;
            own_snap_kept.nh = nh;
            own_snap_kept.records = records;
        }
        return;
    }
    if (own_snap_kept.live && own_snap_kept.h != own) {
        free(own_snap_kept.h);
    }
    memset(&own_snap_kept, 0, sizeof(own_snap_kept));
    free(own);
    join_tables_free(t);
}

static int own_snap_keyed(const char *path, const char *host, uint64_t tick, unsigned wait_ms, int more,
                          char *why, size_t n) {
    LARGE_INTEGER f, t0, t1, t2, t3, t4, t5, t6;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    if (own_snap_kept.live && own_snap_kept.tick != tick) {
        own_snap_kept_free();
    }
    const int reused = own_snap_kept.live;
    join_tables t;
    if (reused) {
        t = own_snap_kept.t;
    } else if (!own_snap_tables(&t, tick, own_snap_walk_on(), why, n)) {
        return 0;
    }
    QueryPerformanceCounter(&t1);
    uint32_t nh = 0, nc = 0;
    uint64_t records = 0, at = tick;
    size_t idx_bytes = 0, host_bytes = 0;
    int compact = 0;
    own_snap_ix *own =
            NULL; /* this step's own index (kept with the tables); a `host` index is freed after use */
    if (!host && reused && own_snap_kept.h) {
        own = own_snap_kept.h;
        nh = own_snap_kept.nh;
        records = own_snap_kept.records;
    } else if (!host) {
        own = own_snap_index_of(&t, &nh, &records);
    }
    own_snap_ix *h =
            host ? own_snap_index_read(host, UINT64_MAX, 0, &nh, &host_bytes, 1, &at, NULL, why, n) : own;
    if (!h) {
        own_snap_keyed_done(&t, NULL, 0, 0, tick, more);
        if (!host) {
            snprintf(why, n, "memory");
        } else {
            const size_t used = strlen(why);
            snprintf(why + used, n - used, ":host");
        }
        return 0;
    }
    QueryPerformanceCounter(&t2);
    own_snap_ix *c = own_snap_index_read(path, at, wait_ms, &nc, &idx_bytes, 0, NULL, &compact, why, n);
    if (!c) {
        if (host) {
            free(h);
        }
        own_snap_keyed_done(&t, own, nh, records, tick, more);
        return 0;
    }
    QueryPerformanceCounter(&t3);
    own_snap_diff d;
    int ok = own_snap_compare(&t, h, nh, c, nc, compact, &d);
    if (host) {
        free(h);
    }
    free(c);
    QueryPerformanceCounter(&t4);
    if (!ok) {
        own_snap_keyed_done(&t, own, nh, records, tick, more);
        snprintf(why, n, "memory");
        return 0;
    }
    join_buf out = {0};
    ok = own_snap_cut(&t, &d, &out);
    /* every client-only key (when all fit) rides behind the package for the client's removal */
    d.gone = ok && own_snap_remove_on() && d.ng == d.client_only ? d.ng : 0;
    unsigned char *with_gone = NULL;
    size_t with_gone_size = 0;
    if (d.gone) {
        with_gone = own_snap_gone_append(out.data, out.size, d.g, d.gone, tick, &with_gone_size);
        ok = with_gone != NULL;
    }
    /* the host-only zones as make records, last; too large for the stack */
    static own_snap_make_rec make[OWN_SNAP_MAKE_MAX];
    d.made = ok && own_snap_create_on() && d.nhk ? own_snap_make_build(&t, &d, make) : 0;
    for (uint32_t k = 0; k < d.made; k++) {
        d.kids_over += make[k].kids_all > make[k].nkids;
    }
    unsigned char *with_make = NULL;
    size_t with_make_size = 0;
    if (d.made) {
        with_make = own_snap_trailer_append(with_gone ? with_gone : out.data,
                                            with_gone ? with_gone_size : out.size, make, sizeof(*make),
                                            d.made, tick, OWN_SNAP_MAKE_MAGIC, &with_make_size);
        ok = with_make != NULL;
    }
    size_t with_zones_size = 0;
    unsigned char *with_zones =
            ok ? own_snap_zones_append(with_make   ? with_make
                                       : with_gone ? with_gone
                                                   : out.data,
                                       with_make   ? with_make_size
                                       : with_gone ? with_gone_size
                                                   : out.size,
                                       &t, d.w, d.nw, tick, &with_zones_size, &ok)
               : NULL;
    QueryPerformanceCounter(&t5);
    ok = ok && (with_zones  ? own_snap_write(path, with_zones, with_zones_size)
                : with_make ? own_snap_write(path, with_make, with_make_size)
                : with_gone ? own_snap_write(path, with_gone, with_gone_size)
                            : own_snap_write(path, out.data, out.size));
    free(with_zones);
    free(with_make);
    free(with_gone);
    QueryPerformanceCounter(&t6);
    char sections[256] = "";
    size_t used = 0;
    for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
        if (d.section[s]) {
            int m = snprintf(sections + used, sizeof(sections) - used, "%s%s:%u", used ? "," : "",
                             own_snap_section_names[s], d.section[s]);
            used += m > 0 && (size_t)m < sizeof(sections) - used ? (size_t)m : 0;
        }
    }
    char apart_macro[96];
    own_snap_macro_name(d.host_only ? join_object(d.apart_host_rt) : NULL, apart_macro, sizeof(apart_macro));
    snprintf(
            own_snap_status_text, sizeof(own_snap_status_text),
            "role=keyed tick=%llu host_keys=%u client_keys=%u records=%llu idx_bytes=%llu repair=%u differ=%u"
            " host_only=%u client_only=%u sections=%s%s bytes=%llu capture_us=%llu index_us=%llu wait_us=%llu"
            " compare_us=%llu build_us=%llu write_us=%llu walk=%d cap_world=%s index_at=%llu same_step=%d small=%d"
            " host_idx_bytes=%llu reused=%d needs_resync=%d apart_host=%llx/%llx/%u apart_client=%llx gone=%u"
            " apart_macro=%s made=%u kids_over=%u zn_nameless=%llu",
            (unsigned long long)tick, nh, nc, (unsigned long long)records, (unsigned long long)idx_bytes,
            d.nw, d.differ, d.host_only, d.client_only, used ? sections : "-", d.sample,
            (unsigned long long)out.size, (unsigned long long)own_snap_us(t0, t1, f),
            (unsigned long long)own_snap_us(t1, t2, f), (unsigned long long)own_snap_us(t2, t3, f),
            (unsigned long long)own_snap_us(t3, t4, f), (unsigned long long)own_snap_us(t4, t5, f),
            (unsigned long long)own_snap_us(t5, t6, f), own_snap_walk_on(), own_snap_cap_world,
            (unsigned long long)at, host != NULL, compact, (unsigned long long)host_bytes, reused,
            own_snap_needs_resync(&d), (unsigned long long)d.apart_host, (unsigned long long)d.apart_host_rt,
            d.apart_host_class, (unsigned long long)d.apart_client, d.gone, apart_macro, d.made, d.kids_over,
            (unsigned long long)own_snap_zn_nameless);
    own_snap_scope_note();
    free(out.data);
    free(d.w);
    own_snap_keyed_done(&t, own, nh, records, tick, more);
    if (!ok) {
        snprintf(why, n, "package");
        return 0;
    }
    return 1;
}

/* op 7, one client only, the test's larger split: `count` objects changed through the narrow admission itself. The
 * client's own side table at `tick`; `count` records of one kind picked evenly over the table ('h': a hull > 1 times
 * 0.999; 'p': a pose's position x + 1 m, the motion of an object on a pure-transform controller); the package of
 * those keys into `path`, admitted here as the repair would (op 4). The row: kind, picked, the first keys, then the
 * admission's row. A test lever: nothing calls it unless the probe's own_snap table names a force kind. */
static int own_snap_force_many(char kind, uint32_t count, const char *path, uint64_t tick, char *why,
                               size_t n) {
    join_tables t;
    /* 'H' / 'P': the same split from the middle of each window: other objects than 'h' / 'p' (client 3's own) */
    const uint32_t late = kind == 'H' || kind == 'P';
    kind = kind == 'H' ? 'h' : kind == 'P' ? 'p' : kind;
    if (kind == 'k' && count) { /* the removal's lever (the host's quiet kills) */
        return own_snap_force_kill(count, why, n);
    }
    if (!count || (kind != 'h' && kind != 'p')) {
        snprintf(why, n, "kind");
        return 0;
    }
    if (!own_snap_tables(&t, tick, 0, why, n)) {
        return 0;
    }
    const uint32_t total = kind == 'h' ? t.nhealth : t.npose;
    own_snap_diff d;
    memset(&d, 0, sizeof(d));
    d.w = malloc((size_t)(count < total ? count : (total ? total : 1)) * sizeof(*d.w));
    const uint32_t stride = total > count ? total / count : 1u;
    char first[160] = "";
    size_t used = 0;
    /* one record per stride window: the first usable one in it (count 1 took record 0 only, whose x + 1 m
     * rounded back to x in float, so the admission changed nothing and no split was made) */
    for (uint32_t w = 0; d.w && w < total && d.nw < count; w += stride) {
        uint64_t key = 0;
        const uint32_t end = w + stride < total ? w + stride : total;
        uint32_t i = late && stride > 1u && w + stride / 2u < end ? w + stride / 2u : w;
        if (kind == 'h') {
            double hull = 0.0;
            for (; i < end; i++) {
                memcpy(&hull, &t.health[i].hull, 8);
                if (hull > 1.0 && hull * 0.999 != hull) {
                    break;
                }
            }
            if (i == end) {
                continue;
            }
            hull *= 0.999;
            memcpy(&t.health[i].hull, &hull, 8);
            key = t.health[i].portable;
        } else {
            float x = 0.0f;
            for (; i < end; i++) {
                memcpy(&x, &t.pose[i].xyz[0], 4);
                if (x == x && x < 1e6f && x > -1e6f && x + 1.0f != x) {
                    break; /* below 1e6 the float step is < 0.1 m: the +1 m survives */
                }
            }
            if (i == end) {
                continue;
            }
            x += 1.0f;
            memcpy(&t.pose[i].xyz[0], &x, 4);
            key = t.pose[i].portable;
        }
        if (d.nw && d.w[d.nw - 1] == key) {
            continue;
        }
        d.w[d.nw++] = key;
        if (d.nw <= 4) {
            int m = snprintf(first + used, sizeof(first) - used, " f%u=%llx", d.nw - 1,
                             (unsigned long long)key);
            used += m > 0 && (size_t)m < sizeof(first) - used ? (size_t)m : 0;
        }
    }
    /* the records are sorted by portable ID, so the picked keys are too (own_snap_has searches them) */
    join_buf out = {0};
    int ok = d.w && d.nw && own_snap_cut(&t, &d, &out) && own_snap_write(path, out.data, out.size);
    const uint32_t picked = d.nw;
    free(out.data);
    free(d.w);
    join_tables_free(&t);
    if (!ok) {
        snprintf(why, n, picked ? "package" : "none");
        return 0;
    }
    ok = own_snap_apply(path, tick, 0, 1, why, n);
    DeleteFileA(path);
    if (ok) {
        char row[sizeof(own_snap_status_text)];
        snprintf(row, sizeof(row), "%s", own_snap_status_text);
        snprintf(own_snap_status_text, sizeof(own_snap_status_text),
                 "role=forced kind=%c%s picked=%u of=%u%s | %s", kind, late ? "+mid" : "", picked, total,
                 first, row);
    }
    return ok;
}

#ifdef X4_RUST_BRIDGE
/* What mission scripts hear from an owned sector (perf/sector_owner/events.rs), in the step of the carry: when they hear it
 * they look there, and only then is it the same everywhere. Op 12, the owner: the events it kept back, into `path`. Op 13,
 * every PC, the owner too: they are told. */
#define OWN_SNAP_LEAVE_MAGIC 0x3256454C4E574F53ull /* "SOWNLEV2" */
#define OWN_SNAP_LEAVE_BYTES 0x240000u
static int own_snap_leave(const char *path, uint64_t tick, unsigned wait_ms, int write, char *why, size_t n) {
    uint64_t *data = malloc(OWN_SNAP_LEAVE_BYTES);
    unsigned char *body = data ? (unsigned char *)(data + 2) : NULL;
    size_t size = 0;
    int ok = 0;
    snprintf(why, n, "leave_memory");
    if (data && write) {
        const int64_t length = x4sown_events_take(body, OWN_SNAP_LEAVE_BYTES - 16u);
        data[0] = OWN_SNAP_LEAVE_MAGIC;
        data[1] = tick;
        size = length < 0 ? 0 : (size_t)length;
        snprintf(why, n, length < 0 ? "leave_take" : "leave_write");
        ok = length >= 0 && own_snap_write(path, data, size + 16u);
    } else if (data) {
        FILE *file = NULL;
        for (unsigned waited = 0; !(file = fopen(path, "rb")) && waited < wait_ms; waited += 20) {
            Sleep(20);
        }
        size = file ? fread(data, 1, OWN_SNAP_LEAVE_BYTES, file) : 0;
        if (file) {
            fclose(file);
        }
        ok = size >= 16u && data[0] == OWN_SNAP_LEAVE_MAGIC && data[1] == tick;
        snprintf(why, n, !file ? "leave_no_file" : ok ? "leave_go" : "leave_file");
        size = ok ? size - 16u : 0;
        ok = ok && x4sown_events_tell(body, size);
    }
    free(data);
    if (ok && x4sown_leave_count(3)) { /* X4 did one on this PC alone: the worlds part from here on */
        snprintf(why, n, "leave_lost");
        ok = 0;
    }
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=leave tick=%llu bytes=%llu held=%llu let_go=%llu missing=%llu lost=%llu", (unsigned long long)tick,
             (unsigned long long)size, (unsigned long long)x4sown_leave_count(0),
             (unsigned long long)x4sown_leave_count(1), (unsigned long long)x4sown_leave_count(2),
             (unsigned long long)x4sown_leave_count(3));
    /* the first ships that were gone since the last file: key, c crossing or d death / reason @ step it was told in */
    for (size_t i = 0; ok && !write && x4sown_leave_gone(i, 0); i++) {
        const uint64_t how = x4sown_leave_gone(i, 1);
        const size_t used = strlen(own_snap_status_text);
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used, " gone=%llx/%c%u@%u",
                 (unsigned long long)x4sown_leave_gone(i, 0), how >> 63 ? 'd' : 'c', (unsigned)how,
                 (unsigned)(how >> 32) & 0x7fffffffu);
    }
    return ok;
}
#endif

/* Op 19, once in the first steps, on every PC in the same one: when the switch asks for the rule (X4MP_SECTOR_OWNER=all),
 * every sector of the universe with the count of its objects from the save is shared out among the `players`
 * (perf/sector_owner/share.rs).
 * Without a rule, or when it is done: nothing. */
static int own_snap_share(uint64_t tick, size_t players, char *why, size_t n) {
    int64_t owned = 0;
    size_t count = 0;
#ifdef X4_RUST_BRIDGE
    if (x4sown_share_waits()) {
        uint64_t(*all)[2] = NULL, *ids = NULL;
        uint64_t cap = 0;
        own_snap_sectors_find();
        const size_t sectors = own_snap_sectors_n;
        all = malloc((sectors + 1u) * sizeof(*all));
        owned = all ? 0 : -1;
        for (size_t i = 0; all && i < sectors; i++) {
            const uint32_t key = own_snap_sectors[i].key;
            const unsigned char *at = own_snap_sectors[i].at;
            int64_t met = own_snap_sector_runtimes(key, ids, cap);
            if (met > (int64_t)cap) {
                free(ids);
                cap = (uint64_t)met * 2u;
                ids = malloc((size_t)cap * sizeof(*ids));
                met = ids ? own_snap_sector_runtimes(key, ids, cap) : -1;
                cap = ids ? cap : 0;
            }
            if (met >= 0) {
                all[count][0] = (uint64_t)(uintptr_t)at;
                all[count++][1] = x4sown_share_objects(ids, (size_t)met);
            }
        }
        free(ids);
        if (all) {
            owned = x4sown_share_out((const uint64_t(*)[2])all, count, players);
        }
        free(all);
    }
#else
    (void)players;
#endif
    int is_far = 0; /* `far` is a word of Windows' own headers */
#ifdef X4_RUST_BRIDGE
    is_far = x4sown_is_far(); /* owners come later, by records */
#endif
    snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=share tick=%llu sectors=%llu owned=%lld far=%d",
             (unsigned long long)tick, (unsigned long long)count, (long long)owned, is_far);
    if (count > OWN_SNAP_SCOPE_MAX) {
        snprintf(why, n, "share: %llu sectors, room for %u", (unsigned long long)count, OWN_SNAP_SCOPE_MAX);
    } else {
        snprintf(why, n, "share");
    }
    return owned >= 0;
}

#ifdef X4_RUST_BRIDGE
/* What the ships and stations of an owned sector hold and who has booked there (perf/sector_owner/trade/holds.rs), after
 * the last op 4 and before op 12. Op 17, the owner: that of the scope's sectors, into `path`. Op 18, every other PC: set. */
#define OWN_SNAP_HOLDS_MAGIC 0x3153444C4F484F53ull /* "SOHOLDS1" */
#define OWN_SNAP_HOLDS_BYTES 0x400000u
static int own_snap_holds(const char *path, uint64_t tick, unsigned wait_ms, int write, char *why, size_t n) {
    uint64_t *data = malloc(OWN_SNAP_HOLDS_BYTES);
    unsigned char *body = data ? (unsigned char *)(data + 2) : NULL;
    size_t size = 0;
    int ok = data != NULL;
    snprintf(why, n, "holds_memory");
    if (ok && write) {
        /* the objects first: each sector counted, then listed */
        uint64_t *runtimes = NULL;
        size_t count = 0;
        for (unsigned i = 0; ok && i < own_snap_scope_n; i++) {
            const int64_t met = own_snap_sector_runtimes(own_snap_scope[i], NULL, 0);
            uint64_t *grown = met < 0 ? NULL : realloc(runtimes, (count + (size_t)met + 1u) * sizeof(*runtimes));
            ok = grown != NULL;
            if (ok) {
                runtimes = grown;
                ok = own_snap_sector_runtimes(own_snap_scope[i], runtimes + count, (uint64_t)met) == met;
                count += (size_t)met;
            }
        }
        snprintf(why, n, "holds_objects");
        if (ok) {
            const int64_t length = x4sown_holds_send(runtimes, count, body, OWN_SNAP_HOLDS_BYTES - 16u);
            data[0] = OWN_SNAP_HOLDS_MAGIC;
            data[1] = tick;
            size = length < 0 ? 0 : (size_t)length;
            snprintf(why, n, length < 0 ? "holds_send" : "holds_write");
            ok = length >= 0 && own_snap_write(path, data, size + 16u);
        }
        free(runtimes);
    } else if (ok) {
        FILE *file = NULL;
        for (unsigned waited = 0; !(file = fopen(path, "rb")) && waited < wait_ms; waited += 20) {
            Sleep(20);
        }
        size = file ? fread(data, 1, OWN_SNAP_HOLDS_BYTES, file) : 0;
        if (file) {
            fclose(file);
        }
        ok = size >= 16u && data[0] == OWN_SNAP_HOLDS_MAGIC && data[1] == tick;
        snprintf(why, n, !file ? "holds_no_file" : ok ? "holds_set" : "holds_file");
        size = ok ? size - 16u : 0;
        ok = ok && x4sown_holds_set(body, size);
    }
    free(data);
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=holds tick=%llu bytes=%llu sent=%llu compared=%llu wares=%llu bookings=%llu missing=%llu refused=%llu",
             (unsigned long long)tick, (unsigned long long)size, (unsigned long long)x4sown_holds_count(0),
             (unsigned long long)x4sown_holds_count(1), (unsigned long long)x4sown_holds_count(2),
             (unsigned long long)x4sown_holds_count(3), (unsigned long long)x4sown_holds_count(4),
             (unsigned long long)x4sown_holds_count(7));
    return ok;
}
#endif

#ifdef X4_RUST_BRIDGE
/* ---- A ship that leaves an owned sector (perf/sector_owner/pieces.rs) ----
 * The owner writes down what moves the ship and all under it: the sections above cut to them, as in an answer of op 6. It
 * goes to the others beside the messages (piece_lane.h).
 * Taken in, every key it names is looked up by itself, wherever its object is: a course and an order refer to gates,
 * zones and ships far away. */
static char own_snap_crossed[3072]; /* the ships that crossed in this op 15, for the log */
static uint64_t own_snap_crossed_at; /* and its step */
static const join_tables *own_snap_named; /* the state taken in now, for own_snap_named_ids */
static uint32_t own_snap_named_missing; /* how many of its objects are not here, */
static uint64_t own_snap_named_lack; /* and the key of the first of them */
#define OWN_SNAP_LACKS_MAX 512u /* and those of so many of them: more are lacking only in the next turn */
static uint64_t own_snap_named_lacks[OWN_SNAP_LACKS_MAX];
static uint32_t own_snap_named_nlacks, own_snap_named_over; /* so many, and those without room */
/* The first two of the other things it names that are not here: a way with one of them is not taken in at all. */
static uint64_t own_snap_named_absent[2];
static uint32_t own_snap_named_absents;

/* The objects of the ship `runtime`, and those of what it tows, which crosses with it. */
static int64_t own_snap_ship_under(uint64_t runtime, uint64_t *out, size_t room) {
    const unsigned char *const ship = join_object(runtime), *const thing = ship ? own_snap_tow_along(ship) : NULL;
    const int64_t own = ship ? own_snap_runtimes_under(ship, out, room) : -1;
    const size_t used = own < 0 ? 0 : (size_t)own < room ? (size_t)own : room;
    const int64_t towed = own >= 0 && thing ? own_snap_runtimes_under(thing, out + used, room - used) : 0;
    return own < 0 || towed < 0 ? -1 : own + towed;
}
static int32_t own_snap_ship_tows(uint64_t runtime) {
    const unsigned char *const ship = join_object(runtime);
    return ship && own_snap_tow_along(ship);
}
/* The ship `runtime` crosses in this step, on every PC: what it tows begins from it in the next one, whatever it did
 * here (determinism/flight/solver_init/tow_state.h tow_begins_anew, and what it says); -1: it tows nothing, too. */
static int32_t own_snap_ship_load_anew(uint64_t runtime) {
    const unsigned char *const ship = join_object(runtime), *const thing = ship ? own_snap_tow_of(ship) : NULL;
    unsigned char *controller = NULL;
    return thing && join_read(thing + JOIN_CONTROLLER, &controller, 8) && controller ? tow_begins_anew(controller) : -1;
}
/* The ship `runtime` crosses in this step, on every PC, and its state is still to go in: it and what it tows are in no
 * highway's scene any longer (scene_of.h), nor when they have been hung where their owner told them. */
static void own_snap_ship_leaves_scene(uint64_t runtime) {
    unsigned char *const ship = join_object(runtime);
    own_snap_scene_crosses = runtime;
    if (ship) {
        (void)own_snap_scene_leaves((unsigned char *)own_snap_tow_along(ship), OWN_SNAP_SCENE_CROSSED);
        (void)own_snap_scene_leaves(ship, OWN_SNAP_SCENE_CROSSED);
    }
}
/* The side table of the ship `runtime` and all under it, and of what it tows, after step `tick`; 0: it is freed. `tells`: this
 * PC tells the others of it, so what X4 has told its autopilot and not done yet is done first (sector_owner/carried.rs). */
static int own_snap_ship_tables(join_tables *t, uint64_t runtime, uint64_t tick, int tells) {
    const unsigned char *const ship = join_object(runtime);
    memset(t, 0, sizeof(*t));
    if (!ship) {
        return 0;
    }
    const unsigned char *const roots[2] = {ship, own_snap_tow_along(ship)};
    join_gate_fields(t, tick);
    join_keys_reset();
    snprintf(join_fault, sizeof(join_fault), "-");
    int ok = own_snap_ids_under(t, roots, roots[1] ? 2u : 1u);
    if (ok && tells) {
        own_snap_orders_first(t, 0, 0);
    }
    if (ok) {
        t->version = JOIN_PACKAGE_VERSION;
        join_world_walk_only = 1;
        join_world_skip_path = 1;
        own_snap_behind_ids(t);
        ok = join_capture_world(t, stats.game);
        own_snap_behind_end();
        join_world_walk_only = 0;
        join_world_skip_path = 0;
    }
    if (!ok) {
        join_tables_free(t);
    }
    return ok;
}
static int64_t own_snap_brings_behind(const join_tables *t, uint64_t tick, unsigned char *out, int64_t size,
                                      size_t room); /* brings_of.h */
static int64_t own_snap_ship_state(uint64_t runtime, uint64_t tick, unsigned char *out, size_t room) {
    join_tables t;
    own_snap_diff all;
    join_buf package = {0};
    if (!own_snap_ship_tables(&t, runtime, tick, 1)) {
        return -1;
    }
    memset(&all, 0, sizeof(all));
    all.w = malloc((size_t)(t.nids ? t.nids : 1u) * sizeof(*all.w));
    for (uint32_t i = 0; all.w && i < t.nids; i++) {
        all.w[all.nw++] = t.ids[i].portable;
    }
    if (all.nw > 1) {
        qsort(all.w, all.nw, sizeof(*all.w), own_snap_u64_order);
    }
    const int ok = all.w && own_snap_cut(&t, &all, &package) && package.size <= room;
    int64_t size = -1;
    if (ok) {
        memcpy(out, package.data, package.size);
        size = own_snap_drives_behind(&t, all.w, all.nw, tick, out, package.size, room);
        size = own_snap_aboard_behind(&t, runtime, tick, out, size, room);
        size = own_snap_brings_behind(&t, tick, out, size, room);
    }
    free(package.data);
    free(all.w);
    join_tables_free(&t);
    return size;
}

static int own_snap_id_key_cmp(const void *a, const void *b) {
    const join_id_rec *x = a, *y = b;
    return x->portable < y->portable ? -1 : x->portable > y->portable;
}
/* `key` is told and not here. */
static void own_snap_named_lacks_add(uint64_t key) {
    if (own_snap_named_nlacks < OWN_SNAP_LACKS_MAX) {
        own_snap_named_lacks[own_snap_named_nlacks++] = key;
    } else {
        own_snap_named_over++;
    }
}
/* join_world_ids for a state taken in: every key its records name, with this PC's runtime ID; what is not here is left out,
 * as in a list of the whole world. klass 1 while they are gathered: the key is an object of the state itself. */
static uint64_t own_snap_named_only; /* not 0: only keys with one of these bits, and not those of the objects themselves */
static int own_snap_named_ids(join_tables *t) {
    const join_tables *s = own_snap_named;
    const uint64_t only = own_snap_named_only ? own_snap_named_only : UINT64_MAX;
    size_t room = (size_t)s->nnav * 6u + (size_t)s->npbnk * 7u + (size_t)s->nroute * (JOIN_ROUTE_REFS + 1u) +
                  (size_t)s->nsteerpt * JOIN_ROUTE_REFS + (size_t)s->nsteer * 2u + (size_t)s->nundk +
                  (size_t)s->nparam * JOIN_PARAM_ROLES;
#define OWN_SNAP_ROOM(k, f) room += s->n##f;
    OWN_SNAP_EACH(OWN_SNAP_ROOM)
#undef OWN_SNAP_ROOM
    join_id_rec *ids = calloc(room ? room : 1u, sizeof(*ids));
    uint32_t n = 0, m = 0;
    if (!ids) {
        return 0;
    }
#define OWN_SNAP_NAME(key, own)                      \
    if ((key) & only) {                              \
        ids[n++] = (join_id_rec){0, (key), (own), 0}; \
    }
#define OWN_SNAP_OBJECT(k, f)                                        \
    for (uint32_t i = 0; i < s->n##f && !own_snap_named_only; i++) { \
        OWN_SNAP_NAME(s->f[i].portable, 1u)                          \
    }
    OWN_SNAP_EACH(OWN_SNAP_OBJECT)
    OWN_SNAP_OBJECT(3, pbnk)
#undef OWN_SNAP_OBJECT
    for (uint32_t i = 0; i < s->nnav + s->npbnk; i++) {
        for (unsigned role = 0; role < 2; role++) {
            const join_nav_bank *bank = i < s->nnav ? &s->nav[i].bank[role] : &s->pbnk[i - s->nnav].bank[role];
            OWN_SNAP_NAME(bank->ref[0], 0u)
            OWN_SNAP_NAME(bank->ref[1], 0u)
            OWN_SNAP_NAME(bank->pending_ref, 0u)
        }
    }
    for (unsigned k = 0; k < JOIN_ROUTE_REFS; k++) {
        for (uint32_t i = 0; i < s->nroute; i++) {
            OWN_SNAP_NAME(s->route[i].ref[k], 0u)
        }
        for (uint32_t i = 0; i < s->nsteerpt; i++) {
            OWN_SNAP_NAME(s->steerpt[i].ref[k], 0u)
        }
    }
    for (uint32_t i = 0; i < s->nsteer; i++) {
        OWN_SNAP_NAME(s->steer[i].ref[0], 0u)
        OWN_SNAP_NAME(s->steer[i].ref[1], 0u)
    }
    for (uint32_t i = 0; i < s->nundk; i++) {
        OWN_SNAP_NAME(s->undk[i].ref, 0u)
    }
    for (uint32_t i = 0; i < s->nroute; i++) {
        if (s->route[i].flags & JOIN_ROUTE_FORCED) {
            OWN_SNAP_NAME(join_route_forced(&s->route[i]), 0u)
        }
    }
    for (uint32_t i = 0; i < s->nparam; i++) {
        for (unsigned role = 0; role < JOIN_PARAM_ROLES; role++) {
            uint64_t object;
            memcpy(&object, s->param[i].slot[role] + JOIN_PARAMB_ID, sizeof(object));
            OWN_SNAP_NAME(object, 0u)
        }
    }
#undef OWN_SNAP_NAME
    if (n > 1) {
        qsort(ids, n, sizeof(*ids), own_snap_id_key_cmp);
    }
    own_snap_named_missing = own_snap_named_absents = 0;
    own_snap_named_lack = 0;
    own_snap_named_nlacks = own_snap_named_over = 0;
    for (uint32_t i = 0; i < n;) {
        const uint64_t key = ids[i].portable;
        uint64_t runtime = 0;
        uint32_t own = 0;
        for (; i < n && ids[i].portable == key; i++) {
            own |= ids[i].klass;
        }
        own_snap_runtimes(&key, 1, &runtime);
        if (runtime) {
            ids[m++] = (join_id_rec){runtime, key, key & CREATED_BIT ? WORLD_KEY_CREATED : WORLD_KEY_SAVED, 0};
        } else {
            own_snap_named_missing += own;
            own_snap_named_lack = own && !own_snap_named_lack ? key : own_snap_named_lack;
            if (own) {
                own_snap_named_lacks_add(key);
            }
            if (!own && own_snap_named_absents < 2) {
                own_snap_named_absent[own_snap_named_absents++] = key;
            }
        }
    }
    t->ids = ids;
    t->nids = m;
    return 1;
}
/* The first piece since the session's arm that this PC could not take in: its sector and what was wrong with it, for the
 * words the session stops with. */
static char own_snap_refused[160];
static uint64_t own_snap_refused_of;
static void own_snap_refuse(const char *what, const char *why) {
    if (!own_snap_refused[0]) {
        snprintf(own_snap_refused, sizeof(own_snap_refused), "%s:%s", what, why ? why : "-");
    }
}
/* What of the last state was told and not taken in, by name and count, the first such object as the join's row names it,
 * and what it names that is not here; "": all was. */
static char own_snap_not_taken[512];
static uint32_t own_snap_misfits; /* of the last state: things with another shape here, so nothing was written into them */
static uint64_t own_snap_count_not_taken(void) {
#define OWN_SNAP_LEFT(name) {#name, &join_rx.name}
    static const struct {
        const char *name;
        const uint64_t *count;
    } left[] = {
            OWN_SNAP_LEFT(health_shape), OWN_SNAP_LEFT(pose_shape),    OWN_SNAP_LEFT(shield_shape),
            OWN_SNAP_LEFT(nav_shape),    OWN_SNAP_LEFT(nav_unmapped),  OWN_SNAP_LEFT(attn_shape),
            OWN_SNAP_LEFT(flight_shape), OWN_SNAP_LEFT(flight_kind),   OWN_SNAP_LEFT(flight_alloc),
            OWN_SNAP_LEFT(agent_shape),  OWN_SNAP_LEFT(route_shape),   OWN_SNAP_LEFT(route_unmapped),
            OWN_SNAP_LEFT(param_shape),  OWN_SNAP_LEFT(param_unmapped), OWN_SNAP_LEFT(dock_shape),
            OWN_SNAP_LEFT(dock_kind),    OWN_SNAP_LEFT(steer_shape),   OWN_SNAP_LEFT(steer_kind),
            OWN_SNAP_LEFT(steer_unmapped), OWN_SNAP_LEFT(solver_shape), OWN_SNAP_LEFT(solver_kind),
    };
#undef OWN_SNAP_LEFT
    uint64_t all = 0;
    own_snap_not_taken[0] = 0;
    own_snap_misfits = (uint32_t)join_rx.health_shape;
    for (size_t i = 0; i < sizeof(left) / sizeof(left[0]); i++) {
        const size_t used = strlen(own_snap_not_taken);
        if (*left[i].count) {
            all += *left[i].count;
            snprintf(own_snap_not_taken + used, sizeof(own_snap_not_taken) - used, "%s%s:%llu", used ? "," : "",
                     left[i].name, (unsigned long long)*left[i].count);
        }
    }
    for (unsigned i = 0; all && i < join_rx.nrows; i++) {
        if (strstr(join_rx.rows[i], " why=") && !strstr(join_rx.rows[i], " why=values")) { /* those were taken in */
            const size_t used = strlen(own_snap_not_taken);
            snprintf(own_snap_not_taken + used, sizeof(own_snap_not_taken) - used, " first=(%.160s)", join_rx.rows[i]);
            break;
        }
    }
    for (uint32_t i = 0; all && i < own_snap_named_absents; i++) {
        const size_t used = strlen(own_snap_not_taken);
        snprintf(own_snap_not_taken + used, sizeof(own_snap_not_taken) - used, "%s%llx", i ? "+" : " none=",
                 (unsigned long long)own_snap_named_absent[i]);
    }
    return all;
}
static void own_snap_only_in(join_tables *t, const unsigned char *sector); /* turn.h */
/* `sector` (NULL: anywhere): only the records of objects that are in it. */
static int64_t own_snap_state_set(const unsigned char *bytes, size_t length, const unsigned char *sector) {
    join_tables parsed;
    const char *why = "parse";
    memset(&parsed, 0, sizeof(parsed));
    if (!join_package_parse_own(bytes, length, &parsed, &why)) {
        own_snap_refuse("parse", why);
        join_tables_free(&parsed);
        return -1;
    }
    if (sector) {
        own_snap_only_in(&parsed, sector);
    }
    memcpy(&own_snap_rx_saved, &join_rx, sizeof(join_rx));
    memset(&join_rx, 0, sizeof(join_rx));
    own_snap_narrow(&parsed, &join_rx.t);
    join_rx.mode = JOIN_REPORT;
    int (*ids_before)(join_tables *) = join_world_ids;
    own_snap_named = &parsed;
    join_world_ids = own_snap_named_ids;
    join_world_narrow = 1;
    if (sector) { /* a crossing has carried out all that waited */
        own_snap_orders_first(&join_rx.t, 1, 0); /* what has left the sector is out of it */
    }
    own_snap_fronts_off(&join_rx.t, sector == NULL);
    own_snap_behind_told(&join_rx.t);
    if (!sector) {
        own_snap_awake_put(&join_rx.t);
    }
    /* first: the event of its flight values and its way are the new controller's */
    own_snap_steers_make(&join_rx.t, sector ? 0 : own_snap_crossed_at);
    own_snap_does_put(&join_rx.t);
    own_snap_bends_had bends;
    own_snap_bends_take(&parsed, &join_rx.t, &bends, sector == NULL);
    if (sector) { /* a turn; a ship that crosses is the same everywhere */
        own_snap_flies_put(&join_rx.t);
    }
    own_snap_ways_put(&join_rx.t);
    own_snap_drifts_place(&join_rx.t);
    own_snap_glides_make(&join_rx.t);
    own_snap_glides_out(&join_rx.t);
    const int admitted = own_snap_admit(sector == NULL);
    if (!sector) { /* a crossing or a put, which its owner takes in, too */
        own_snap_drained_rest(&join_rx.t);
    }
    uint64_t limits = 0, turns = 0;
    for (unsigned i = JOIN_AGENT_MADE_FIELD; i < JOIN_AGENT_FIELDS; i++) {
        const uint64_t others = join_rx.agent_field[i];
        limits += others;
        turns += i < JOIN_AGENT_MADE_FIELD + 6u || i == JOIN_AGENT_FIELDS - 1u ? 0 : others; /* 0x4f8, 0x4fc, 0x500 */
    }
    x4sown_limits_put(limits, turns);
    own_snap_bends_count(&bends, sector == NULL);
    own_snap_behind_end();
    own_snap_wake(&join_rx.t);
    join_world_narrow = 0;
    join_world_ids = ids_before;
    own_snap_named = NULL;
    const uint64_t apart = own_snap_named_missing + own_snap_count_not_taken();
    if (join_rx.route_unmapped) {
        x4sown_ways_lost((uint32_t)join_rx.route_unmapped, sector != NULL);
    }
    if (!admitted) {
        own_snap_refuse("admit", join_rx.detail);
    }
    join_tables_free(&parsed); /* join_rx.t is a view into it */
    memcpy(&join_rx, &own_snap_rx_saved, sizeof(join_rx));
    return admitted ? (int64_t)apart : -1;
}
#include "session/own_snap/brings_of.h"
static int64_t own_snap_ship_set(const unsigned char *bytes, size_t length) {
    own_snap_speeds_n = 0;
    join_pord_drain(own_snap_crossed_at);
    const uint64_t made = own_snap_wheels();
    /* the zones first: the ship, or what it tows, may be told in one of them */
    int fits = own_snap_brings_from(bytes, &length) && own_snap_aboard_from(bytes, &length);
    own_snap_scene_crosses = 0;
    const size_t with_drives = length;
    fits = fits && own_snap_drives_from(bytes, &length);
    const int64_t apart = fits ? own_snap_state_set(bytes, length, NULL) : -1;
    if (fits) {
        own_snap_drives_again(bytes, with_drives, made);
    }
    own_snap_speeds_put();
    return apart < 0 ? -1 : apart + own_snap_dr.lost;
}
/* The orders to the ship `runtime` that X4's pathing manager keeps for the next step, by class into `text`, and how many; -1:
 * they could not be read. Those that name no ship are `struck`: a crossing takes a ship out of its orders
 * (perf/sector_owner/hushed.rs), and X4 passes them over, so how many they are is each PC's own and no difference. */
#define OWN_SNAP_WAITS_SHIP 0x10u /* in a node of the list: the ship's runtime ID, */
#define OWN_SNAP_WAITS_ORDER 0x18u /* and the order */
#define OWN_SNAP_AGENT_ASKS 0xf7au /* in an autopilot: it asks for a change of space, and JOIN_AGENT_WAITED counts */
static int64_t own_snap_waits(uint64_t runtime, char *text, size_t room, uint32_t *struck) {
    unsigned char *manager = NULL, *end = NULL, *node = NULL;
    uint32_t vtable[4] = {0}, each[4] = {0};
    int64_t n = 0;
    *struck = 0;
    if (!join_read(X4P(JOIN_PORD_MANAGER), &manager, 8) || !manager ||
        !join_read(manager + JOIN_PORD_LIST, &end, 8) || !end || !join_read(end, &node, 8)) {
        snprintf(text, room, "-");
        return -1;
    }
    for (uint32_t i = 0; node && node != end && i < 100000u; i++) {
        const unsigned char *order = NULL;
        uint64_t ship = 0;
        uintptr_t is = 0;
        if (!join_read(node + OWN_SNAP_WAITS_SHIP, &ship, 8) || !join_read(node + OWN_SNAP_WAITS_ORDER, &order, 8) ||
            !join_read(node, &node, 8)) {
            break;
        }
        if (!ship) {
            ++*struck;
        }
        if (!ship || ship != runtime) {
            continue;
        }
        n++;
        const uint32_t kind = order && join_read(order, &is, 8) && is > (uintptr_t)image ? (uint32_t)X4R(is) : 0;
        unsigned k = 0;
        while (k < 4u && vtable[k] && vtable[k] != kind) {
            k++;
        }
        if (kind && k < 4u) {
            vtable[k] = kind;
            each[k]++;
        }
    }
    join_pord_text(text, room, vtable, each);
    return n;
}
/* The parts a crossing has had apart, field by field, and what the ship's engines do: into the log's text. */
static void own_snap_ship_fields(const join_tables *t, uint64_t runtime, uint64_t key) {
    const unsigned char *const ship = join_object(runtime), *const thing = ship ? own_snap_tow_along(ship) : NULL;
    if (thing) { /* it came with the ship, and is among the objects */
        const size_t end = strlen(own_snap_crossed);
        snprintf(own_snap_crossed + end, sizeof(own_snap_crossed) - end, " tow=%llx",
                 (unsigned long long)own_snap_hit_by(thing + 8));
    }
    const size_t used = strlen(own_snap_crossed);
    /* What the crossing told the ship's autopilot has been carried out in it (perf/sector_owner/carried.rs): more than 0 orders
     * that wait, or an autopilot that still asks for another space (ask=1/, and how many passes it has asked), is a fault: the
     * PCs would do it in different passes. */
    char orders[120];
    uint32_t struck, passes = 0;
    unsigned char asks = 0;
    const unsigned char *const agent = ship ? join_nav_agent(ship) : NULL;
    const int64_t wait = own_snap_waits(runtime, orders, sizeof(orders), &struck);
    if (!agent || !join_read(agent + OWN_SNAP_AGENT_ASKS, &asks, 1) || !join_read(agent + JOIN_AGENT_WAITED, &passes, 4)) {
        asks = passes = 0;
    }
    snprintf(own_snap_crossed + used, sizeof(own_snap_crossed) - used,
             " brings=%u/%u were=%u wait=%lld:%s struck=%u ask=%u/%u", own_snap_brings, own_snap_brings_made,
             own_snap_speeds_were, (long long)wait, orders, struck, asks, passes);
    /* what its place is measured from: the key, 0: only this PC has it, and X4's table of its class */
    if (own_snap_speeds_on) {
        const unsigned char *const on = join_object(own_snap_speeds_on);
        uintptr_t is = 0;
        const uint32_t kind = on && join_read(on, &is, 8) && is > (uintptr_t)image ? (uint32_t)X4R(is) : 0;
        const size_t end = strlen(own_snap_crossed);
        snprintf(own_snap_crossed + end, sizeof(own_snap_crossed) - end, " on=%llx/%x",
                 (unsigned long long)own_snap_hit_by((const unsigned char *)&own_snap_speeds_on), kind);
    }
    for (uint32_t i = 0; i < t->nnav; i++) {
        if (t->nav[i].portable == key) { /* 4 of when what is due and whether, then 15 of each bank, as join_nav_rec has them */
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "nav", &t->nav[i].refresh,
                               sizeof(t->nav[i]) - offsetof(join_nav_rec, refresh), 8);
        }
    }
    for (uint32_t i = 0; i < t->npbnk; i++) {
        if (t->pbnk[i].portable == key) { /* the same of a player's ship (helm banks, solvers_of.h) */
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "helm", t->pbnk[i].bank, sizeof(t->pbnk[i].bank), 8);
        }
    }
    for (uint32_t i = 0; i < t->nagent; i++) {
        if (t->agent[i].portable == key) {
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "agent", t->agent[i].value,
                               sizeof(t->agent[i]) - offsetof(join_agent_rec, value), 4);
        }
    }
    for (uint32_t i = 0; i < t->nparam; i++) {
        if (t->param[i].portable == key) {
            static const char *const role[JOIN_PARAM_ROLES] = {"read", "write", "own"};
            for (unsigned r = 0; r < JOIN_PARAM_ROLES; r++) {
                own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), role[r], t->param[i].slot[r],
                                   JOIN_PARAM_SLOT, 16);
            }
            /* of what was worked out in the crossing: the third is how far the ship takes to stop, the last its pilot's skill */
            uint32_t tail[4];
            memcpy(tail, t->param[i].slot[1] + JOIN_PARAMB_TAIL, sizeof(tail));
            const size_t end = strlen(own_snap_crossed);
            snprintf(own_snap_crossed + end, sizeof(own_snap_crossed) - end, " tail=%x.%x.%x.%x", tail[0], tail[1],
                     tail[2], tail[3]);
        }
    }
    own_snap_powers_row(key, own_snap_crossed, sizeof(own_snap_crossed));
    own_snap_solver_row(t, key, agent, own_snap_crossed, sizeof(own_snap_crossed));
    own_snap_bends_row(t, key, own_snap_crossed, sizeof(own_snap_crossed));
    /* of all its guns together, a number for each 4 bytes of their records: the last shot (2), the aim (2), a barrel (2), the
     * target (2), the other barrel (2), the magazine, what is on, the next mode update (2) */
    uint32_t guns[(sizeof(own_snap_drive_rec) - offsetof(own_snap_drive_rec, from)) / sizeof(uint32_t)] = {0};
    int has_guns = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *const object = join_object(t->ids[i].runtime);
        own_snap_drive_rec r;
        const int kind = own_snap_drive_of(t->ids[i].portable, object, &r);
        if (kind == OWN_SNAP_GUNS) {
            own_snap_gun_aims(object, &r);
            for (size_t w = 0; w < sizeof(guns) / sizeof(*guns); w++) {
                guns[w] += (uint32_t)own_snap_bytes((const unsigned char *)&r.from + 4u * w, 4u, r.key);
            }
            has_guns = 1;
        }
        if (kind & (OWN_SNAP_DRIVES | OWN_SNAP_SHIPS)) {
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "drive", &r.from,
                               sizeof(r) - offsetof(own_snap_drive_rec, from), 8);
        }
    }
    if (has_guns) {
        own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "guns", guns, sizeof(guns), sizeof(*guns));
        own_snap_kept_put(own_snap_crossed, sizeof(own_snap_crossed), t);
    }
    for (uint32_t i = 0; i < t->nsteer; i++) {
        const join_steer_rec *const r = &t->steer[i];
        if (r->portable == key) { /* the kinds, two names, the two behaviours, how many points; then the model and those two */
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "steer", &r->flags,
                               offsetof(join_steer_rec, model) - offsetof(join_steer_rec, flags), 8);
            own_snap_marks_put(own_snap_crossed, sizeof(own_snap_crossed), "model", r->model,
                               sizeof(*r) - offsetof(join_steer_rec, model), 16);
        }
    }
}

static void own_snap_probes_out(join_tables *t, double now); /* sums.h */
static uint32_t own_snap_yields_out(join_tables *t);
static void own_snap_told_out(join_tables *t);
/* The ship after its crossing: a number a section, in OWN_SNAP_EACH's order, into the log's text, and one of them all but
 * ATTN, which is each PC's own. */
static uint64_t own_snap_ship_mark(uint64_t runtime, uint64_t key, uint64_t tick) {
    join_tables t;
    uint64_t all = own_snap_fold(key), part[OWN_SNAP_SECTIONS] = {0};
    if (!own_snap_ship_tables(&t, runtime, tick, 0)) {
        return 0;
    }
    own_snap_behind_ids(&t);
    own_snap_probes_out(&t, own_snap_drive_now());
    const uint32_t yields = own_snap_yields_out(&t);
    own_snap_pads_out(&t);
    own_snap_told_out(&t);
#define OWN_SNAP_MARK(s, f)                                                 \
    for (uint32_t i = 0; i < t.n##f; i++) {                                 \
        part[s] += own_snap_bytes(&t.f[i], sizeof(t.f[i]), (s) + 1u);       \
    }
    OWN_SNAP_EACH_RECORD(OWN_SNAP_MARK)
#undef OWN_SNAP_MARK
    const uint32_t objects = t.nids;
    size_t used = strlen(own_snap_crossed);
    snprintf(own_snap_crossed + used, sizeof(own_snap_crossed) - used, " ship=%llx objects=%u parts=",
             (unsigned long long)key, objects);
    for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
        used = strlen(own_snap_crossed);
        snprintf(own_snap_crossed + used, sizeof(own_snap_crossed) - used, "%s%04x", s ? "." : "",
                 (unsigned)(own_snap_fold(part[s]) & 0xffffu));
        if (strcmp(own_snap_section_names[s], "attn")) {
            all = own_snap_fold(all ^ part[s]);
        }
    }
    if (t.nsteer) { /* each PC's own: how many things it gives way to */
        used = strlen(own_snap_crossed);
        snprintf(own_snap_crossed + used, sizeof(own_snap_crossed) - used, " yields=%u", yields);
    }
    if (own_snap_not_taken[0]) {
        used = strlen(own_snap_crossed);
        snprintf(own_snap_crossed + used, sizeof(own_snap_crossed) - used, " not_taken=%s", own_snap_not_taken);
        own_snap_not_taken[0] = 0;
    }
    own_snap_aboard_row(own_snap_crossed, sizeof(own_snap_crossed));
    own_snap_ship_fields(&t, runtime, key); /* last: a large ship's may not all fit */
    own_snap_behind_end();
    join_tables_free(&t);
    return all;
}
#endif
#ifdef X4_RUST_BRIDGE
/* The ships that were gone when they were to die or to cross (perf/sector_owner/leave.rs, `gone`), as they are noted. */
#define OWN_SNAP_GONE_NOTES 4u
static void own_snap_gone_notes(uint64_t notes[OWN_SNAP_GONE_NOTES][2]) {
    for (size_t i = 0; i < OWN_SNAP_GONE_NOTES; i++) {
        notes[i][0] = x4sown_leave_gone(i, 0);
        notes[i][1] = x4sown_leave_gone(i, 1);
    }
}
/* For the log, those that came since `before`: " gone=KEY/d<reason>@<step it was told in>,KEY/c", into `text`; "": `more`,
 * their number, is 0. When no place was left to note them, "+<number>" stands there. */
static void own_snap_gone_row(uint64_t before[OWN_SNAP_GONE_NOTES][2], uint64_t now[OWN_SNAP_GONE_NOTES][2], uint64_t more,
                              char *text, size_t room) {
    uint64_t named = 0;
    text[0] = 0;
    for (size_t i = 0; more && i < OWN_SNAP_GONE_NOTES; i++) {
        const uint64_t key = now[i][0], how = now[i][1];
        const size_t used = strlen(text);
        if (!key || (key == before[i][0] && how == before[i][1])) {
            continue;
        }
        if (how >> 63) {
            snprintf(text + used, room - used, "%s%llx/d%u@%u", named++ ? "," : " gone=", (unsigned long long)key,
                     (unsigned)how, (unsigned)(how >> 32) & 0x7fffffffu);
        } else {
            snprintf(text + used, room - used, "%s%llx/c", named++ ? "," : " gone=", (unsigned long long)key);
        }
    }
    if (more > named) {
        const size_t used = strlen(text);
        snprintf(text + used, room - used, "%s+%llu", named ? "," : " gone=", (unsigned long long)(more - named));
    }
}
/* The last reading of a sector that failed (turn.h own_snap_turn_fails); `stage` NULL: none did. */
static struct {
    uint64_t sector, number, most;
    const char *stage;
} own_snap_unread;
/* Why the game is out of step, or a test's session stops: `what`, and how much each part of perf/sector_owner lost
 * (records, leave, trades, orders, pieces, turns, travel, builds, claims, leaders); with which record the first was lost: its kind, its first number (mostly the key
 * of what it changes), the step it was told in, the slot that told it; the first piece that was refused; and the sector
 * that could not be read: at which stage, with which number of how many. */
static void own_snap_lost_why(const char *what, char *why, size_t n) {
    snprintf(why, n, "%s rec=%llu lv=%llu td=%llu or=%llu pc=%llu tu=%llu tv=%llu bu=%llu cl=%llu ld=%llu", what,
             (unsigned long long)x4sown_records_lost(), (unsigned long long)x4sown_leave_count(4),
             (unsigned long long)x4sown_leave_count(5), (unsigned long long)x4sown_leave_count(6),
             (unsigned long long)x4sown_leave_count(7), (unsigned long long)x4sown_leave_count(8),
             (unsigned long long)x4sown_leave_count(9), (unsigned long long)x4sown_leave_count(10),
             (unsigned long long)x4sown_leave_count(11), (unsigned long long)x4sown_leave_count(12));
    if (x4sown_leave_count(20)) {
        const size_t used = strlen(why);
        snprintf(why + used, n - used, " with=%llu:%llx@%llu/%llu", (unsigned long long)x4sown_leave_count(20),
                 (unsigned long long)x4sown_leave_count(21), (unsigned long long)x4sown_leave_count(22),
                 (unsigned long long)x4sown_leave_count(23));
    }
    const uint64_t place = x4sown_leave_count(25);
    if (place) { /* of `lv`, the first: where it was lost, which thing, and the step (perf/sector_owner/leave.rs, Loses) */
        static const char *const places[] = {"-",    "ship",  "target", "about", "room",
                                             "crew", "books", "later",  "death", "staying"};
        const size_t used = strlen(why);
        snprintf(why + used, n - used, " lv1=%s:%llx@%llu",
                 places[place < sizeof(places) / sizeof(places[0]) ? place : 0],
                 (unsigned long long)x4sown_leave_count(26), (unsigned long long)x4sown_leave_count(27));
    }
    if (own_snap_refused[0]) {
        const size_t used = strlen(why);
        snprintf(why + used, n - used, " sector=%llx refused=%s", (unsigned long long)own_snap_refused_of,
                 own_snap_refused);
    }
    if (own_snap_unread.stage) {
        const size_t used = strlen(why);
        snprintf(why + used, n - used, " unread=%llx:%s:%llu/%llu", (unsigned long long)own_snap_unread.sector,
                 own_snap_unread.stage, (unsigned long long)own_snap_unread.number,
                 (unsigned long long)own_snap_unread.most);
    }
}
/* The letters a message may have, `most` at most, from the text the probe gives: below 0 when the inputs before the owners'
 * records have filled this step's message, and then nothing may be told. (Read without its sign it was all the room there is:
 * records went into a message that was thrown away, and nobody ever did them.) */
static size_t own_snap_room(const char *text, size_t most) {
    const long room = strtol(text, NULL, 10);
    return room <= 0 ? 0 : (size_t)room < most ? (size_t)room : most;
}
#endif
#ifdef X4_RUST_BRIDGE
/* guns_of.h */
static uint32_t own_snap_guns_number(const uint64_t *runtimes, size_t count, uint64_t *marks);
static int64_t own_snap_guns_state(const uint64_t *runtimes, size_t count, uint64_t tick, unsigned char *out,
                                   size_t room);
static int64_t own_snap_guns_set(const unsigned char *bytes, size_t length);
#endif
#include "session/own_snap/ends_of.h"
#include "session/own_snap/piece_lane.h"
#include "session/own_snap/turn.h"
#include "session/own_snap/quick.h"
#include "session/own_snap/sums.h"
#include "session/own_snap/guns_of.h"

/* gate.own_snap(op, tick, path_or_runtime, wait_ms): op 1 capture (host), 2 apply (client), 3 force, 4 narrow apply,
 * 5 index (client), 6 keyed compare (host), 7 force many (text "<kind>:<count>:<path>"), 8 the scope of ops 5 / 6 / 4
 * (text 'k,k,..' sector keys; '' or '-' clears), 9 a client's index `path`.idx as hex (the file deleted; returns the
 * hex), 10 the host writes a client's index from "<path>|<hex>" into `path`.idx stamped with `tick` (the
 * index's transport by the inputs; op 9 sends the small form, op 6 takes "<path>|<host index path>" for
 * the compare of two indexes of one step), 11 the own ship's guard of op 4 (text '1' on, '0' off: both
 * directions), 12 the events the owner kept back into a file, 13 a file's events told, 14 what this PC tells as the
 * owner of sectors (text: the letters there is room for; returns hexadecimal text, '' for nothing), 15 what every slot
 * told, done (text: the slots' texts with commas between; perf/sector_owner/records.rs), 16 after the last op 13: the mission scripts that looked into an owned sector look again (perf/sector_owner/looks.rs),
 * 17 the owner writes what is held and booked in its sectors, 18 a file of op 17 set in this world, 19 (text: the
 * count of the players) the sectors shared out by the rule, when the switch asks for it, 20 where the pieces of
 * ships that leave such a sector go (text: the beginning of their paths; perf/sector_owner/pieces.rs), 21 after every
 * step while the carry is spread (session/own_snap/turn.h), 22 and 23 somebody joins (perf/sector_owner/travel.rs), 24
 * in a test after every step: a row about one sector that has no owner (session/own_snap/sums.h), 25 there too: what
 * mission scripts asked of the others (perf/sector_owner/asks.rs); op 6's fifth argument 1 = more clients' op 6 follow at this step (the host's capture kept for them);
 * returns the status text, or nil and why. */
static int lua_own_snap(lua_State *L) {
    int op = (int)p_lua_tonumber(L, 1);
    uint64_t tick = (uint64_t)p_lua_tonumber(L, 2);
    const char *text = p_lua_tolstring(L, 3, NULL);
    char why[320] = "args";
    int ok = 0;
    if (text && op == 9) {
        char *hex = own_snap_index_take(text, why, sizeof(why));
        if (hex) {
            p_lua_pushlstring(L, hex, strlen(hex));
            free(hex);
            return 1;
        }
    } else if (text && op == 10) {
        ok = own_snap_index_put(text, tick, why, sizeof(why));
    } else if (text && op == 1) {
        ok = own_snap_capture(text, tick, why, sizeof(why));
    } else if (text && (op == 2 || op == 4)) {
#ifdef X4_RUST_BRIDGE
        x4sown_carry(1); /* what it makes takes its IDs from this PC's own list */
#endif
        __try { /* X4 may throw in here: a mark left standing would take every later ID from the own list */
            ok = own_snap_apply(text, tick, (unsigned)p_lua_tonumber(L, 4), op == 4, why, sizeof(why));
        } __finally {
#ifdef X4_RUST_BRIDGE
            x4sown_carry(0);
#endif
        }
    } else if (text && op == 3) {
        ok = own_snap_force(strtoull(text, NULL, 10), why, sizeof(why));
    } else if (text && op == 5) {
        ok = own_snap_index(text, tick, why, sizeof(why));
    } else if (text &&
               op == 6) { /* "<path>" or "<path>|<host index path>": the same-step compare */
        const char *bar = strchr(text, '|');
        char path[MAX_PATH];
        if (!bar) {
            ok = own_snap_keyed(text, NULL, tick, (unsigned)p_lua_tonumber(L, 4), p_lua_tonumber(L, 5) != 0,
                                why, sizeof(why));
        } else if (bar > text && bar[1] && (size_t)(bar - text) < sizeof(path) - 8 &&
                   strlen(bar + 1) < MAX_PATH - 8) {
            snprintf(path, sizeof(path), "%.*s", (int)(bar - text), text);
            ok = own_snap_keyed(path, bar + 1, tick, (unsigned)p_lua_tonumber(L, 4),
                                p_lua_tonumber(L, 5) != 0, why, sizeof(why));
        }
    } else if (op == 8) { /* the scope: 'k,k,..' or '' / '-' clears */
        ok = own_snap_scope_set(text);
        const unsigned char *nodes[OWN_SNAP_SCOPE_MAX];
        /* found=0: a sector the switch names is not in this universe (its keys belong to one save) */
        const int found = !text || text[0] != '@' || !own_snap_scope_n || own_snap_scope_sectors(nodes);
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=scope tick=%llu sectors=%u found=%d",
                 (unsigned long long)tick, own_snap_scope_n, found);
        if (!ok) {
            snprintf(why, sizeof(why), "scope_text");
        }
    } else if (text && op == 11 && (text[0] == '0' || text[0] == '1') && !text[1]) {
        own_snap_guard_on = text[0] == '1';
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=guard tick=%llu on=%d",
                 (unsigned long long)tick, own_snap_guard_on);
        ok = 1;
    } else if (text && op == 19) {
        ok = own_snap_share(tick, strtoul(text, NULL, 10), why, sizeof(why));
#ifdef X4_RUST_BRIDGE
    } else if (text && (op == 12 || op == 13)) {
        ok = own_snap_leave(text, tick, (unsigned)p_lua_tonumber(L, 4), op == 12, why, sizeof(why));
    } else if (text && (op == 17 || op == 18)) {
        ok = own_snap_holds(text, tick, (unsigned)p_lua_tonumber(L, 4), op == 17, why, sizeof(why));
    } else if (text && op == 14 && !strcmp(text, "refused")) { /* the last message was thrown away */
        ok = 1;
        x4sown_records_refused();
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=refused tick=%llu", (unsigned long long)tick);
    } else if (text && op == 14) {
        unsigned char told[480];
        const size_t length = x4sown_records_message(tick, told, own_snap_room(text, sizeof(told)));
        if (!x4sown_leave_count(3)) {
            p_lua_pushlstring(L, (const char *)told, length);
            return 1;
        }
        own_snap_lost_why("records_lost", why, sizeof(why)); /* a test asked for a stop (X4MP_SECTOR_LOST) */
    } else if (text && op == 15) {
        own_snap_crossed[0] = own_snap_had[0] = own_snap_was[0] = 0;
        own_snap_crossed_at = tick;
        uint64_t noted[OWN_SNAP_GONE_NOTES][2], later[OWN_SNAP_GONE_NOTES][2];
        char gone[200];
        own_snap_gone_notes(noted);
        const uint64_t were = x4sown_leave_count(2);
        const int64_t done = x4sown_records_go((const unsigned char *)text, strlen(text));
        own_snap_gone_notes(later);
        own_snap_gone_row(noted, later, x4sown_leave_count(2) - were, gone, sizeof(gone));
        ok = !x4sown_leave_count(3); /* below 0: the message was none for any PC, and counts as lost */
        own_snap_lost_why(done >= 0 ? "leave_lost" : "records_go", why, sizeof(why));
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=records tick=%llu done=%lld%s%s%s%s",
                 (unsigned long long)tick, (long long)done, gone, own_snap_was, own_snap_had, own_snap_crossed);
    } else if (text && op == 20) {
        ok = own_snap_pieces_at(text);
        own_snap_turns_by();
        own_snap_quick_by();
        own_snap_back_by();
        own_snap_zones_on = 1;
        snprintf(why, sizeof(why), "piece_place");
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=pieces tick=%llu",
                 (unsigned long long)tick);
    } else if (text && op == 21) {
        ok = own_snap_turns(text, tick, why, sizeof(why));
    } else if (text && op == 22) { /* "<slot>:1" somebody joins there, ":0" not after all; "=<text of op 23>" this PC joins;
                                    * "save:1" a save is due, "save:2" a resync's, "save:3" (a resync's "save:4") one for
                                    * which the sectors stay where they are, "save:0" it is made; "at:<step>" the one for
                                    * somebody who joins; "words:<those of op 23>" what came with it for this PC;
                                    * "save:last" the save that is prepared ends the session; "points" a word releases
                                    * the ships of a player's coordination point, "points:x4" a test: X4 does */
        int joined = -1; /* 1: this PC's lists are the saving one's now, 0: they are not */
        if (text[0] == '=') {
            ok = x4sown_joined((const unsigned char *)text + 1, strlen(text + 1));
        } else if (!strncmp(text, "save:", 5) && text[5] >= '0' && text[5] <= '4' && !text[6]) {
            ok = 1;
            x4sown_save(text[5] - '0');
        } else if (!strcmp(text, "save:last")) {
            ok = 1;
            x4sown_last_save_next();
        } else if (!strcmp(text, "points") || !strcmp(text, "points:x4")) {
            ok = 1;
            x4sown_points_on(text[6] == ':');
        } else if (!strncmp(text, "at:", 3) && text[3] >= '1' && text[3] <= '9') {
            ok = 1;
            x4sown_join_save_at(strtoull(text + 3, NULL, 10));
        } else if (!strncmp(text, "words:", 6)) { /* a text of another form is refused, a list that cannot be made is not */
            ok = !text[6] || x4sown_join_take((const unsigned char *)text + 6, strlen(text + 6));
            joined = ok ? x4sown_join_taken() : -1;
        } else {
            char *rest = NULL;
            const uint32_t slot = strtoul(text, &rest, 10);
            ok = slot >= 1 && slot <= 8 && rest[0] == ':' && (rest[1] == '0' || rest[1] == '1') && !rest[2];
            if (ok) {
                x4sown_join(slot, rest[1] == '1');
            }
        }
        snprintf(why, sizeof(why), "joins_text");
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=joins tick=%llu joins=%u same=%d",
                 (unsigned long long)tick, x4sown_joins(), joined);
    } else if (text && op == 23 && !strncmp(text, "words:", 6)) { /* "words:<from>": the next words for whoever joins */
        ok = 1;
        unsigned char *out = (unsigned char *)own_snap_status_text;
        out[x4sown_join_words(strtoull(text + 6, NULL, 10), out, sizeof(own_snap_status_text) - 1)] = 0;
    } else if (text && op == 23 && !strcmp(text, "wakes")) { /* a save is prepared, whether it waits for the sectors or not */
        ok = 1;
        x4sown_save_is_near(tick);
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=wakes tick=%llu", (unsigned long long)tick);
    } else if (text && op == 23 && !strcmp(text, "begun")) { /* who began right before the session's last save */
        ok = 1;
        unsigned char *out = (unsigned char *)own_snap_status_text;
        out[x4sown_last_save_text(out, sizeof(own_snap_status_text) - 1)] = 0;
    } else if (op == 23) { /* before a save: whole=1 now, 0 not yet, -1 never; left= sectors with an owner. "ships": how
                            * many ships are in those */
        unsigned char joins[OWN_SNAP_SCOPE_MAX + 64], took[160]; /* a letter for each sector behind three numbers */
        const size_t length = x4sown_joins_text(joins, sizeof(joins)), more = x4sown_took(took, sizeof(took));
        ok = 1;
        snprintf(own_snap_status_text, sizeof(own_snap_status_text), "role=whole tick=%llu whole=%d left=%d joins=%.*s%s%.*s",
                 (unsigned long long)tick, x4sown_whole(tick), x4sown_owned(), (int)length, (const char *)joins,
                 x4sown_is_far() ? " far=1" : "", (int)more, (const char *)took);
        if (text && !strcmp(text, "ships")) {
            const size_t used = strlen(own_snap_status_text);
            snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used, " ships=%u", x4sown_ships_left());
        }
    } else if (text && op == 24) { /* "<steps of a round>" */
        ok = 1;
        own_snap_sums(tick, strtoul(text, NULL, 10));
    } else if (op == 25) { /* after a step of a test: what mission scripts asked of owned sectors, "" for nothing */
        ok = 1;
        own_snap_status_text[x4sown_asks_take(own_snap_status_text, sizeof(own_snap_status_text) - 1)] = 0;
    } else if (text && op == 27) { /* "<steps of a round>", after a step of a test: a row of all stations, "" behind the last */
        ok = 1;
        own_snap_status_text[x4sown_stations_take(tick, strtoul(text, NULL, 10), own_snap_status_text,
                                                  sizeof(own_snap_status_text) - 1)] = 0;
    } else if (op == 26) { /* after every step: what is lost on this PC, "" for nothing; from then on the game is out of step */
        ok = 1;
        own_snap_status_text[0] = 0;
        if (x4sown_leave_count(24)) {
            own_snap_lost_why("lost", own_snap_status_text, sizeof(own_snap_status_text));
        }
    } else if (op == 16) {
        (void)x4sown_looks_go();
        ok = 1;
        snprintf(own_snap_status_text, sizeof(own_snap_status_text),
                 "role=looks tick=%llu done=%llu gone=%llu sum=%016llx", (unsigned long long)tick,
                 (unsigned long long)x4sown_looks_count(0), (unsigned long long)x4sown_looks_count(1),
                 (unsigned long long)x4sown_looks_count(2));
#endif
    } else if (text && op == 7 && text[0] && text[1] == ':') {
        char *rest = NULL;
        const unsigned long count = strtoul(text + 2, &rest, 10);
        ok = rest && *rest == ':' && count && count <= 100000 &&
             own_snap_force_many(text[0], (uint32_t)count, rest + 1, tick, why, sizeof(why));
    }
    if (!ok) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    p_lua_pushlstring(L, own_snap_status_text, strlen(own_snap_status_text));
    return 1;
}
