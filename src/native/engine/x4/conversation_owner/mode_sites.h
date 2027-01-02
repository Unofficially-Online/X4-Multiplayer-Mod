/* The two setup calls and the turn share a page. Check all setup pins before installation.
 * The turn is optional. Only restore bytes still belonging to this hook. */
#define CVO_SETUP 0x117ae90u            /* the setup: (manager, char again) */
#define CVO_CHOOSER 0x117ada0u          /* its mode chooser, called first (at +0x31) */
#define CVO_CHOOSER_CALL 0x117aec1u
#define CVO_MODE_FIELD 0x1b8u
static const unsigned cvo_mode_sites[2] = {0x1179ff9u,
                                           0x1176213u};   /* the start's call, the change of actor's call */
typedef void (*cvo_setup_fn)(void *, char);
/* Setup and teardown each redirect two original calls to a single entry on the same page. */
typedef struct {
    unsigned char patched[2][5];
    int installed[2];
} cvo_call_pair;
static struct {
    unsigned char *page;
    cvo_call_pair setup;
    int last;
    unsigned owner;
    volatile LONG64 calls, scoped, inside, unscoped;
} cvo_mode = {.last = -1};
#define cvo_mode_page cvo_mode.page
#define cvo_mode_installed cvo_mode.setup.installed
#define cvo_mode_last cvo_mode.last
#define cvo_mode_owner cvo_mode.owner
#define cvo_mode_calls cvo_mode.calls
#define cvo_mode_scoped cvo_mode.scoped
#define cvo_mode_inside cvo_mode.inside
#define cvo_mode_unscoped cvo_mode.unscoped
/* X4 chooses the kind of a talk from this PC's camera first: in any view but the normal one it answers
 * CVO_KIND_CAMERA, whoever talks. Only CVO_KIND_ROOM turns the partner and gives the talker the look at them,
 * so a player with an outside view, or a scene on their PC, parted from the talker's PC (six reports). With the
 * talker on foot in the partner's room the answer is CVO_KIND_ROOM on every PC, whatever its camera shows. */
#define CVO_KIND_SEAT 1
#define CVO_KIND_ROOM 2
#define CVO_KIND_CAMERA 4
#define CVO_CONTROLLED 0x9f9250u /* (unused, out): the ship X4's player controls (0: none) */
#define CVO_ROOM 0x75b5f0u       /* (positional, out, 1): the room it stands in */
#define CVO_ACTOR_FIELD 0x38u    /* the manager's partner */
#define CVO_ACTOR_STATE 0x1ecu
#define CVO_IS_CLASS 0x11e8u
#define CVO_CAN_TURN 0x1580u
#define CVO_CLASS_PERSON 0x48u
typedef int (*cvo_chooser_fn)(unsigned char *manager);
typedef uint64_t *(*cvo_controlled_fn)(void *unused, uint64_t *out);
typedef uint64_t *(*cvo_room_fn)(unsigned char *positional, uint64_t *out, unsigned char flag);
typedef char (*cvo_class_fn)(unsigned char *object, unsigned class_id);
typedef char (*cvo_can_turn_fn)(unsigned char *object, unsigned state, unsigned flag);
static struct {
    cvo_chooser_fn x4; /* the tests' stand-ins (NULL: X4's own) */
    cvo_controlled_fn controlled;
    cvo_room_fn room;
    unsigned char *(*player)(void);
    unsigned char patched[5];
    int installed;
    volatile LONG64 camera;
} cvo_kind;
#define cvo_kind_camera cvo_kind.camera
/* X4's player of the moment: the slot's own in its scope, else player 1, the same on every PC. */
static unsigned char *cvo_player(void) {
    return cvo_kind.player ? cvo_kind.player() : (unsigned char *)x4_universe_player(x4_universe_get()).raw;
}
/* X4's own tests behind the camera's (0x117add5 on), in its order. */
static int cvo_talker_in_room(unsigned char *manager) {
    uint64_t ship[2] = {0}, partner_room[2] = {0}, player_room[2] = {0};
    unsigned char *partner = NULL, **table = NULL;
    const cvo_controlled_fn controlled =
            cvo_kind.controlled ? cvo_kind.controlled : (cvo_controlled_fn)X4P(CVO_CONTROLLED);
    const cvo_room_fn room = cvo_kind.room ? cvo_kind.room : (cvo_room_fn)X4P(CVO_ROOM);
    if (*controlled(manager, ship)) {
        return 0;
    }
    memcpy(&partner, manager + CVO_ACTOR_FIELD, sizeof(partner));
    if (!partner) {
        return 0;
    }
    memcpy(&table, partner, sizeof(table));
    if (!((cvo_class_fn)table[CVO_IS_CLASS / 8])(partner, CVO_CLASS_PERSON)) {
        return 0;
    }
    unsigned state = 0;
    memcpy(&state, partner + CVO_ACTOR_STATE, sizeof(state));
    if (!((cvo_can_turn_fn)table[CVO_CAN_TURN / 8])(partner, state, 0)) {
        return 0;
    }
    const uint64_t there = *room(partner, partner_room, 1);
    unsigned char *const player = cvo_player();
    if (player) {
        room(player, player_room, 1);
    }
    return there == player_room[0];
}
static int cvo_choose(unsigned char *manager) {
    const int kind = (cvo_kind.x4 ? cvo_kind.x4 : (cvo_chooser_fn)X4P(CVO_CHOOSER))(manager);
    if (kind != CVO_KIND_CAMERA || !cvo_armed || !manager || GetCurrentThreadId() != ui_thread ||
        !cvo_talker_in_room(manager)) {
        return kind;
    }
    InterlockedIncrement64(&cvo_kind_camera);
    return CVO_KIND_ROOM;
}
/* During setup the talker's position in the room determines which way the speaker turns. X4 takes this PC's
 * camera: right for player 1 on their own PC only, on every other PC it is that PC's player. */
#define CVO_TURN_SITE 0x117b156u        /* the setup's call of Camera::GetOffset */
#define CVO_CAMERA_OFFSET 0x97a300u
#define CVO_GTR 0x3db8a0u /* U::Component::GetTransformRelativeTo(component, inout, time, space, flag) */
typedef void (*cvo_offset_fn)(void *camera, float *out, double time, void *space);
typedef void (*cvo_gtr_fn)(void *component, float *inout, double time, void *space, unsigned char flag);
static struct {
    unsigned slot;
    unsigned char patched[5];
    int installed;
    cvo_gtr_fn gtr;       /* the tests' stand-ins (NULL: X4's own) */
    cvo_offset_fn offset;
    volatile LONG64 ours, x4, failed;
    float last[2];
} cvo_turn;
#define cvo_turn_slot cvo_turn.slot
#define cvo_turn_patched cvo_turn.patched
#define cvo_turn_installed cvo_turn.installed
#define cvo_turn_ours cvo_turn.ours
#define cvo_turn_x4 cvo_turn.x4
#define cvo_turn_failed cvo_turn.failed
#define cvo_turn_last cvo_turn.last
static void cvo_turn_offset(void *camera, float *out, double time, void *space) {
    const unsigned k = cvo_turn_slot;
    if (cvo_armed && space && out && GetCurrentThreadId() == ui_thread) {
        unsigned char *player = k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : cvo_player();
        if (player) {
            (cvo_turn.gtr ? cvo_turn.gtr : (cvo_gtr_fn)X4P(CVO_GTR))(player, out, time, space, 0);
            cvo_turn_last[0] = out[0];
            cvo_turn_last[1] = out[2];
            InterlockedIncrement64(&cvo_turn_ours);
            return;
        }
        InterlockedIncrement64(&cvo_turn_failed);
    }
    InterlockedIncrement64(&cvo_turn_x4);
    (cvo_turn.offset ? cvo_turn.offset : (cvo_offset_fn)X4P(CVO_CAMERA_OFFSET))(camera, out, time, space);
}
enum {
    CVO_CALL = 0xe8,
    CVO_PAD = 0xcc
};
static int cvo_rel_call(unsigned site, unsigned target, unsigned char out[5]) {
    const int32_t rel = (int32_t)((intptr_t)X4P(target) - (intptr_t)(X4P(site) + 5));
    out[0] = CVO_CALL;
    memcpy(out + 1, &rel, 4);
    return 1;
}
static int cvo_pair_pins(const unsigned sites[2], unsigned target) {
    unsigned char want[5];
    for (unsigned i = 0; i < 2; ++i) {
        cvo_rel_call(sites[i], target, want);
        if (memcmp(X4P(sites[i]), want, sizeof(want))) {
            return 0;
        }
    }
    return 1;
}
static int cvo_pair_reach(const unsigned sites[2], unsigned offset, int32_t rel[2]) {
    for (unsigned i = 0; i < 2; ++i) {
        const intptr_t d = (intptr_t)(cvo_mode_page + offset) - (intptr_t)(X4P(sites[i]) + 5);
        if (d <= INT32_MIN + 65536 || d >= INT32_MAX - 65536) {
            return 0;
        }
        rel[i] = (int32_t)d;
    }
    return 1;
}
static int cvo_pair_install(cvo_call_pair *pair, const unsigned sites[2], unsigned target,
                            const int32_t rel[2]) {
    for (unsigned i = 0; i < 2; ++i) {
        unsigned char original[5];
        cvo_rel_call(sites[i], target, original);
        pair->patched[i][0] = original[0];
        memcpy(pair->patched[i] + 1, &rel[i], sizeof(rel[i]));
        pair->installed[i] = pview_cas(sites[i], original, pair->patched[i], 5);
    }
    return pair->installed[0] && pair->installed[1];
}
static void cvo_pair_restore(cvo_call_pair *pair, const unsigned sites[2], unsigned target) {
    for (unsigned i = 0; i < 2; ++i) {
        if (pair->installed[i]) {
            unsigned char original[5];
            cvo_rel_call(sites[i], target, original);
            if (pview_cas(sites[i], pair->patched[i], original, 5)) {
                pair->installed[i] = 0;
            }
        }
    }
}
static int cvo_pair_intact(const cvo_call_pair *pair, const unsigned sites[2]) {
    for (unsigned i = 0; i < 2; ++i) {
        if (pair->installed[i] && memcmp(X4P(sites[i]), pair->patched[i], 5)) {
            return 0;
        }
    }
    return 1;
}
static int cvo_mode_pins(void) {
    unsigned char want[5];
    cvo_rel_call(CVO_CHOOSER_CALL, CVO_CHOOSER, want);
    return cvo_pair_pins(cvo_mode_sites, CVO_SETUP) && !memcmp(X4P(CVO_CHOOSER_CALL), want, 5);
}
