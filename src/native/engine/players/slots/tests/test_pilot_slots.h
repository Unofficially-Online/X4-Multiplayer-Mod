/* Stock piloting of slots 2..N (players/slots/pilot_slots.h) on the fake image region:
 * arming, the factory player, the seat inside slot 2's scope, the vtable copy
 * (scoped upkeep and environment entries, the 6/7/10 routes, counting thunks),
 * the re-pointed d95180 call, client 2's capture and staging of slot 2, slot 2's
 * replay inside its scope, the authority answers, the release and the
 * fail-closed paths. The image test checks every byte the module relies on. */
static __attribute__((aligned(16))) unsigned char test_pslot_p2[0x7000], test_pslot_ship2[0xc00],
        test_pslot_room[0x400], test_pslot_c2[0x400], test_pslot_agent2[0x40], test_pslot_macro[0x80],
        test_pslot_render[0x10], test_pslot_post[0x200];
static void *test_pslot_ship_vt[1100], *test_pslot_room_vt[600], *test_pslot_agent_vt[32];
static uint64_t test_pslot_rng;
static int test_pslot_inner_route;
static unsigned char *test_pslot_parent = test_pslot_room;
static unsigned char test_pslot_local_at_take[2];
typedef struct {
    char what;
    void *object, *singleton;
    unsigned char flight;
} test_pslot_call;
static test_pslot_call test_pslot_calls[64];
static unsigned test_pslot_call_count;
static unsigned char *test_pslot_singleton(void) {
    unsigned char *s = NULL;
    memcpy(&s, test_pnat_universe + VPS_SINGLETON, 8);
    return s;
}
static void test_pslot_log(char what, void *object) {
    assert(test_pslot_call_count < 64);
    test_pslot_calls[test_pslot_call_count++] =
            (test_pslot_call){what, object, test_pslot_singleton(), *PNAT_U8(PNAT_FLIGHT)};
}
static unsigned test_pslot_count(char what) {
    unsigned n = 0;
    for (unsigned i = 0; i < test_pslot_call_count; i++) {
        n += test_pslot_calls[i].what == what;
    }
    return n;
}
static uint64_t *test_pslot_rng_word(void) {
    return &test_pslot_rng;
}
/* The factory as X4's: a new player, the singleton repointed, the old player's Universe reference dropped. */
static void **test_pslot_factory(void *universe, void **out, void *parent, void *conn, void *a5, void *a6,
                                 void *macro, void *a8, uint64_t activate, void *a10, uint64_t a11,
                                 const void *s12, const void *s13, const void *s14, void *a15, uint64_t mode,
                                 uint64_t post) {
    assert(universe == test_pnat_universe && !parent && !conn && !a5 && !a6 && macro == test_pslot_macro &&
           !a8 && activate == 1 && !a10 && !a11 && s12 == pnat_base + VPS_EMPTY_STRING && s13 == s12 &&
           s14 == s12 && !a15 && !mode && post == 1);
    unsigned char *p1 = test_pslot_singleton(), *p2 = test_pslot_p2;
    uintptr_t vt = (uintptr_t)(pnat_base + VPS_PLAYER_VTABLE);
    void *m = test_pslot_macro;
    memset(test_pslot_p2, 0, sizeof(test_pslot_p2));
    memcpy(p2, &vt, 8);
    memcpy(p2 + 0x60, &m, 8);
    *(int *)(p2 + 0x40) = 2;
    memcpy(test_pnat_universe + VPS_SINGLETON, &p2, 8);
    --*(int *)(p1 + 0x40);
    test_pslot_rng += 2;
    *out = p2;
    return out;
}
static int
        test_pslot_p1_stood; /* slot 1 stood up: X4 deleted its PlayerController, 9fc550 answers none for it */
static void *test_pslot_controller_of(void *key) {
    assert(key == pnat_base + PNAT_CONTROLLER_KEY);
    if (test_pslot_singleton() != test_pslot_p2) {
        return test_pslot_p1_stood ? NULL : test_pnat_controller;
    }
    void *c = NULL;
    memcpy(&c, test_pslot_ship2 + 0x200, 8);
    return c == (void *)test_pslot_c2 ? c : NULL;
}
static unsigned char test_pslot_room_is(void *self, int cls) {
    assert(self == test_pslot_room);
    return cls == PSLOT_ROOM_CLASS;
}
static unsigned char test_pslot_agent_is(void *self, int cls) {
    assert(self == test_pslot_agent2);
    return cls == 0x2e;
}
static void *test_pslot_agent_next(void *self) {
    assert(self == test_pslot_agent2);
    return NULL;
}
static unsigned char test_pslot_c_is(void *self, int cls) {
    assert(self == test_pslot_c2);
    return cls == PSLOT_CONTROLLER_CLASS;
}
static void *test_pslot_c_next(void *self) {
    assert(self == test_pslot_c2);
    return test_pslot_agent2;
}
static unsigned char test_pslot_assist_value = 1, test_pslot_mode_value;
static unsigned char test_pslot_c_assist(void *self, unsigned char argument) {
    assert(self == test_pslot_c2);
    return argument ? (unsigned char)!test_pslot_assist_value : test_pslot_assist_value;
}
static unsigned char test_pslot_c_mode(void *self) {
    assert(self == test_pslot_c2);
    return test_pslot_mode_value;
}
static int test_pslot_c_getter(void *self) {
    assert(self == test_pslot_c2);
    return 13;
}
static void test_pslot_c_other(void) {
    assert(0);
}
/* Take control as Controllable::vfunc1074: inside slot 2's scope, a PlayerController on top, the bank reset. */
/* A highway the take's ship rides (highway_players.h): X4 asks it in the middle of the take, when the scene is made. */
static unsigned char *test_pslot_highway;
static void *test_pslot_highway_answer;
static void **test_pslot_no_ship(void *unused, void **out) {
    (void)unused;
    *out = NULL;
    return out;
}
static void test_pslot_leave_scene(void *scene, void *ship) {
    memcpy((unsigned char *)ship + 0x70, (unsigned char *)scene + 0x70, 8);
}
static void test_pslot_take(void *ship) {
    unsigned char *p2 = test_pslot_p2, *parent = NULL;
    if (test_pslot_highway) {
        hwp_out_rule(12, NULL, &test_pslot_highway_answer, ship, test_pslot_highway);
    }
    void *begin = NULL, *end = NULL, *first = NULL;
    assert(ship == test_pslot_ship2 && test_pslot_singleton() == p2 && pstk_scope_slot == 2);
    memcpy(&parent, p2 + 0x70, 8);
    memcpy(&begin, p2 + 0x308, 8);
    memcpy(&end, p2 + 0x310, 8);
    memcpy(&first, (void **)begin + 2, 8);
    assert(parent == test_pslot_parent && (unsigned char *)end - (unsigned char *)begin == 3 * 8 &&
           first == ship); /* the pilot post's index 2 */
    test_pslot_local_at_take[0] = *PNAT_U8(0x2f4b7e0);
    test_pslot_local_at_take[1] = *PNAT_U8(PNAT_CONTEXTS);
    void *vt = pnat_base + PSLOT_VTABLE, *s = ship, *c = test_pslot_c2;
    memset(test_pslot_c2, 0, sizeof(test_pslot_c2));
    memcpy(test_pslot_c2, &vt, 8);
    memcpy(test_pslot_c2 + 0x28, &s, 8);
    memcpy(test_pslot_ship2 + 0x200, &c, 8);
    *PNAT_U8(0x2f4b750) = 0x5a;
    *PNAT_U8(PNAT_FLIGHT) = 0; /* d84c20 in slot 2's scope */
    test_pslot_log('T', ship);
}
static void test_pslot_release(void *ship) {
    assert(ship == test_pslot_ship2 && test_pslot_singleton() == test_pslot_p2 &&
           *(void **)test_pslot_c2 == (void *)(pnat_base + PSLOT_VTABLE));
    void *a = test_pslot_agent2;
    memcpy(test_pslot_ship2 + 0x200, &a, 8);
    test_pslot_log('X', ship);
}
static void test_pslot_update(void *controller, double now) {
    assert(now == 100.0);
    test_pslot_log('U', controller);
}
static void *test_pslot_orig(void *self, void *out, double t, unsigned char flag) {
    (void)t;
    (void)flag;
    test_pslot_log('o', self);
    return out;
}
static void *test_pslot_agent(void *self, void *out, double t, unsigned char flag) {
    (void)t;
    (void)flag;
    test_pslot_log('a', self);
    return out;
}
static void *test_pslot_player(void *self, void *out, double t, unsigned char flag) {
    (void)t;
    (void)flag;
    test_pslot_log('p', self);
    return out;
}
static void *test_pslot_route(void *controller, unsigned slot) {
    void **vt = *(void ***)controller;
    return ((void *(*)(void *, void *, double, unsigned char))vt[slot])(controller, controller, 1.0, 0);
}
static void test_pslot_upkeep(void *controller, double now) {
    assert(now == 100.0);
    test_pslot_log('K', controller);
    if (test_pslot_inner_route) {
        test_pslot_route(controller, 6); /* inside the scope: the original */
    }
}
static void test_pslot_environment(void *controller, void *a, void *b) {
    assert(a == (void *)1 && b == (void *)2);
    test_pslot_log('E', controller);
}
static void test_pslot_owner(void *controller, void *a, void *b, void *c) {
    assert(a == (void *)1 && b == (void *)2 && c == (void *)3);
    test_pslot_log('O', controller);
}
static void test_pslot_change(void *controller, void *a, void *b, char c) {
    assert(a == (void *)1 && b == (void *)2 && c == 4);
    test_pslot_log('G', controller);
}
static void test_pslot_contact(void *controller, void *contact, void *out) {
    assert(contact == (void *)5 && out == (void *)6);
    test_pslot_log('C', controller);
}
static DWORD WINAPI test_pslot_foreign_thread(LPVOID controller) {
    void **vt = *(void ***)controller;
    ((void (*)(void *, double))vt[33])(controller, 100.0);
    return 0;
}
static unsigned test_pslot_store_offset(unsigned rva) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (rva >= r->offset && rva < r->offset + r->size) {
            return n + (rva - r->offset);
        }
        n += r->size;
    }
    assert(0);
    return 0;
}
/* gate.actor on a stock slot's ship (stock-J1b: refused with stage=controller_type at the seat). */
static double test_pslot_lua_args[3];
static char test_pslot_lua_text[8192];
static int test_pslot_lua_nil_seen;
static double test_pslot_lua_number(lua_State *L, int index) {
    (void)L;
    assert(index >= 1 && index <= 3);
    return test_pslot_lua_args[index - 1];
}
static void test_pslot_lua_nil(lua_State *L) {
    (void)L;
    test_pslot_lua_nil_seen = 1;
}
static void test_pslot_lua_string(lua_State *L, const char *text, size_t length) {
    (void)L;
    assert(length < sizeof(test_pslot_lua_text));
    memcpy(test_pslot_lua_text, text, length);
    test_pslot_lua_text[length] = 0;
}
static void *test_pslot_actor_find(void *map, uint64_t id, unsigned kind) {
    (void)map;
    assert(id == 0x176ad5 && kind == 4);
    return test_pslot_ship2;
}
static void test_pslot_actor_call(void) {
    test_pslot_lua_args[0] = (double)0x176ad5;
    test_pslot_lua_args[1] = 3;
    test_pslot_lua_args[2] = 0;
    test_pslot_lua_nil_seen = 0;
    test_pslot_lua_text[0] = 0;
    lua_actor(NULL);
}
static void test_pslot_actor(void) {
    static __attribute__((aligned(16))) unsigned char agent[0x1000], model[0x400];
    double (*old_number)(lua_State *, int) = p_lua_tonumber;
    void (*old_nil)(lua_State *) = p_lua_pushnil;
    void (*old_string)(lua_State *, const char *, size_t) = p_lua_pushlstring;
    int saved_agent = agent_installed, saved_flight = flight_installed, saved_initial = flight_initial,
        saved_spline = spline_installed, saved_params = params_enabled;
    int saved_configured = snapshot_configured, saved_gravidar = gravidar_initial;
    void *saved_component = actor_components[2];
    uint64_t saved_id = actor_ids[2];
    p_lua_tonumber = test_pslot_lua_number;
    p_lua_pushnil = test_pslot_lua_nil;
    p_lua_pushlstring = test_pslot_lua_string;
    agent_installed = 0;
    flight_installed = 0;
    flight_initial = 1;
    spline_installed = 0;
    params_enabled = 0;
    snapshot_configured = 0;
    gravidar_initial = 0;
    actor_find_override = test_pslot_actor_find;
    void *map = test_pslot_ship2;
    memcpy(X4P(0x6cf1500), &map, 8);
    uint64_t id = 0x176ad5;
    void *c = test_pslot_c2, *slots = agent + 0xad0, *zero = NULL;
    memset(test_pslot_ship2, 0, sizeof(test_pslot_ship2));
    memcpy(test_pslot_ship2 + 8, &id, 8);
    memcpy(test_pslot_ship2 + 0x200, &c, 8);
    memset(test_pslot_c2, 0, sizeof(test_pslot_c2));
    memcpy(test_pslot_c2 + 0x30, &slots, 8);
    memset(agent, 0, sizeof(agent));
    {
        void *copy = &pslots[2].vt.slots[0];
        memcpy(test_pslot_c2, &copy, 8);
    }
    memcpy(test_pslot_c2 + 0x40, (void *[]){agent}, 8);
    {
        void *owner = test_pslot_ship2;
        memcpy(agent + 0xef0, &owner, 8);
    }
    /* The slot's PlayerController: the row, with no Steering model, with a model of another class, with the spline. */
    test_pslot_actor_call();
    assert(!test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, ";current=") &&
           strstr(test_pslot_lua_text, ";previous=") && strstr(test_pslot_lua_text, ";steering=none:0") &&
           strstr(test_pslot_lua_text, ";nav_refresh="));
    {
        void *m = model, *vt = X4P(0x123);
        memcpy(agent + 0xf10, &m, 8);
        memcpy(model, &vt, 8);
    }
    test_pslot_actor_call();
    assert(!test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, ";steering=slot:0:123"));
    {
        void *vt = X4P(0x2c4f480);
        memcpy(model, &vt, 8);
    }
    test_pslot_actor_call();
    assert(!test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, ";steering=spline:0"));
    {
        void *vt = X4P(0x2c4f610);
        memcpy(model, &vt, 8);
    }
    test_pslot_actor_call();
    assert(!test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, ";steering=linear:0"));
    memcpy(agent + 0xf10, &zero, 8);
    /* The Agent keeps its identity under the slot's controller; a stock PlayerController is not a slot's. */
    actor_components[2] = test_pslot_ship2;
    actor_ids[2] = id;
    assert(agent_identity(2, agent));
    {
        void *vt = X4P(0x2c39488);
        memcpy(test_pslot_c2, &vt, 8);
    }
    assert(!agent_identity(2, agent));
    test_pslot_actor_call();
    assert(test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, "stage=controller_type"));
    /* A NavigationController is as before, any other class refused. */
    {
        void *vt = X4P(0x2c51158);
        memcpy(test_pslot_c2, &vt, 8);
    }
    test_pslot_actor_call();
    assert(!test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, ";steering=none:0"));
    assert(agent_identity(2, agent));
    {
        void *vt = X4P(0x1000);
        memcpy(test_pslot_c2, &vt, 8);
    }
    test_pslot_actor_call();
    assert(test_pslot_lua_nil_seen && strstr(test_pslot_lua_text, "stage=controller_type detail_rva=1000"));
    actor_find_override = NULL;
    memset(X4P(0x6cf1500), 0, 8);
    p_lua_tonumber = old_number;
    p_lua_pushnil = old_nil;
    p_lua_pushlstring = old_string;
    agent_installed = saved_agent;
    flight_installed = saved_flight;
    flight_initial = saved_initial;
    spline_installed = saved_spline;
    params_enabled = saved_params;
    snapshot_configured = saved_configured;
    gravidar_initial = saved_gravidar;
    actor_components[2] = saved_component;
    actor_ids[2] = saved_id;
}
/* Presentation fixtures: X4's calls as seen from the scope. */
static __attribute__((aligned(16))) unsigned char test_pres_self[0x200], test_pres_other_camera[16];
static unsigned test_pres_ui_calls, test_pres_refills, test_pres_renders, test_pres_local_calls;
static int test_pres_fault, test_pres_write, test_pres_off, test_pres_pick_target;
static uint64_t test_pres_target_seen;
static unsigned char test_pres_bank_slot, test_pres_bank_canonical;
static void (*test_pres_ui_hook)(
        void); /* runs in the scope, after the pause and resume (players/camera/tests/test_pilot_eye.h) */
static void test_mission_in_presentation(void);
static void test_mission_owner_ties(void);
static void test_pilot_eye_flow(pslot_slot *s2, void (*ui_entry)(void *), uint64_t canonical);
/* In the scope the canonical player stays the singleton and finds slot 2's room, ship and bank. */
static void *test_pres_room_now(void) {
    void *r = NULL;
    memcpy(&r, test_pnat_player + PRES_PARENT, 8);
    return r;
}
static int test_pres_in_scope(void) {
    void **vector = NULL, *ship = NULL, *view = NULL;
    memcpy(&vector, test_pnat_player + PRES_VECTOR, 8);
    ship = vector ? vector[2] : NULL;
    memcpy(&view, test_pnat_player + PRES_VIEW_CACHE + PRES_VIEW_STRIDE, 8);
    return test_pslot_singleton() == test_pnat_player && test_pres_room_now() == (void *)test_pslot_room &&
           ship == (void *)test_pslot_ship2 && view == (void *)test_pslot_room &&
           *(int *)(test_pslot_room + PRES_ATTENTION) == PRES_ROOM_ATTENTION &&
           *(int *)(test_pslot_room + PRES_VIEW_ATTENTION + PRES_VIEW_STRIDE) == PRES_ROOM_ATTENTION;
}
static void test_pres_ui(void *self) {
    ++test_pres_ui_calls;
    if (test_pres_off) {
        assert(self == test_pres_self && !test_pres_in_scope() && !pres_open);
        return;
    }
    assert(self == test_pres_self && test_pres_in_scope() && pres_open);
    assert(*PNAT_U8(0x2f4b750) == test_pres_bank_slot &&
           *PNAT_U8(PNAT_CONTEXTS) == 0x31); /* slot 2's SIM copy, this client's LOCAL */
    assert(pres_pause() && !test_pres_in_scope() && *PNAT_U8(0x2f4b750) == test_pres_bank_canonical &&
           !pres_open); /* the probe's frame */
    assert(pres_resume() == 1 && test_pres_in_scope() &&
           pres_open); /* a scripted click inside it (UI replay): slot 2's identity */
    assert(pres_pause() && !test_pres_in_scope() && !pres_open); /* and the probe's frame goes on canonical */
    assert(pres_resume() == 1);
    assert(test_pres_in_scope() && pres_open && *PNAT_U8(0x2f4b750) == test_pres_bank_slot);
    assert(pres_resume() == 0 && pres_open); /* not paused: nothing */
    if (test_pres_ui_hook) {
        test_pres_ui_hook();
    }
    if (test_pres_write) {
        *PNAT_U8(0x2f4b750) = 0x77;
        test_pnat_player[0x6e20] = 1;
    }
    test_pres_target_seen = *(uint64_t *)(test_pnat_player + PRES_TARGET);
    if (test_pres_pick_target) {
        *(uint64_t *)(test_pnat_player + PRES_TARGET) = 0x66;
    }
    if (test_pres_fault) {
        EnterCriticalSection(
                (CRITICAL_SECTION *)(test_pres_self + PRES_UI_LOCK)); /* as X4's entry holds it */
        volatile int *nothing = NULL;
        *nothing = 1;
    }
}
static void test_pres_refill(void *camera) {
    assert(camera == (void *)test_pview_camera || camera == (void *)test_pres_other_camera);
    assert(test_pres_in_scope() == (camera == (void *)test_pview_camera));
    ++test_pres_refills;
}
static void test_pres_render(void *self) {
    assert(self == test_pres_self && test_pres_in_scope());
    ++test_pres_renders;
    if (test_pres_fault) {
        volatile int *nothing = NULL;
        *nothing = 1;
    }
}
static unsigned char test_pres_roll_seen, test_pres_roll_turn; /* auto roll in the call; 1: a menu turns it */
static void test_pres_render_plain(void *self) {
    assert(self == test_pres_self && !pres_open);
    unsigned char *const roll = X4B(pnat_base, X4_RVA_OPTIONS_OPTION_AUTOROLL);
    test_pres_roll_seen = *roll;
    *roll ^= test_pres_roll_turn;
    ++test_pres_renders;
}
/* X4's 0x8e8450 for the player it finds: its room becomes the anchor's parent. */
static unsigned char test_pres_universe_anchor[0x100], *test_pres_room1;
static unsigned test_pres_anchor_calls;
static void test_pres_ui_anchors(void *universe) {
    (void)universe;
    ++test_pres_anchor_calls;
    ++test_pslot_rng;
    unsigned char *room = test_pres_room_now();
    memcpy(test_pres_universe_anchor + PRES_PARENT, &room, 8);
}
static void test_pres_local_action(int id) {
    assert(id == 0xa9 && test_pres_in_scope());
    ++test_pres_local_calls;
}
/* What X4 answers about the player in the scope: its own walks over the overlaid identity. */
static uint64_t test_pres_answer_ship;
static unsigned test_pres_picks;
static void test_pres_pick(void *player) {
    assert(player == test_pnat_player && test_pres_in_scope());
    ++test_pres_picks;
}
static unsigned test_pres_clicks;
static void test_pres_click(void *player) {
    assert(player == test_pnat_player && test_pres_in_scope());
    ++test_pres_clicks;
}
static uint64_t test_pres_occupied(void) {
    return test_pres_answer_ship ? test_pres_answer_ship : *(uint64_t *)(test_pslot_ship2 + 8);
}
/* Mirrors X4's GetPlayerOccupiedShipID (0xb05e30): scans Player+0x308 (PRES_VECTOR) for the first ship. */
static uint64_t test_pres_occupied_from_vector(void) {
    unsigned char **begin = NULL, **end = NULL;
    memcpy(&begin, pslot_p1 + PRES_VECTOR, 8);
    memcpy(&end, pslot_p1 + PRES_VECTOR + 8, 8);
    for (unsigned char **p = begin; p && p < end; p++) {
        if (*p) {
            uint64_t id = 0;
            memcpy(&id, *p + PRES_ID, 8);
            return id;
        }
    }
    return 0;
}
static uint64_t test_pres_controlled(void) {
    return *(uint64_t *)(test_pslot_ship2 + 8);
}
static uint64_t test_pres_zone(void) {
    return 0x5ca00;
}
static void **test_pres_ancestor(void *component, void **out, int cls, char from_self) {
    assert(component == test_pnat_player && cls == PSLOT_ROOM_CLASS && !from_self);
    memcpy(out, test_pnat_player + PRES_VIEW_CACHE + PRES_VIEW_STRIDE, 8);
    if (*out) {
        ++*(int *)((unsigned char *)*out + 0x40);
    }
    return out;
}
/* Three stock slots on client 3: two players from the factory, two seats, two scopes in one frame. */
static __attribute__((aligned(16))) unsigned char test_pslot3_p[2][0x7000], test_pslot3_ship[2][0x500],
        test_pslot3_room[2][0x400], test_pslot3_c[2][0x400];
static void *test_pslot3_ship_vt[1100], *test_pslot3_room_vt[600];
static unsigned test_pslot3_made;
typedef struct {
    void *controller, *singleton;
    unsigned char bank;
} test_pslot3_row;
static test_pslot3_row test_pslot3_rows[8];
static unsigned test_pslot3_row_count;
uint32_t x4perf_satt_mode_test(uint32_t mode);
static unsigned test_pslot3_parked_calls;
static unsigned test_pslot3_parked(void *self, void **out, unsigned capacity) {
    (void)out;
    assert(!self && capacity >= 2 && !test_pslot3_row_count); /* no player's Move in front, before the updates */
    ++test_pslot3_parked_calls;
    return 0;
}
/* Slots 2 and 3 seated, their bodies off the tree (somebody walks). Sector loading off: both Moves run behind X4's own
 * player's. On: that one may never come, so they are due at the slots' updates, once, and only for a slot of this PC's
 * world. */
static void test_pslot3_parked_moves(void *p1) {
    void *out[4] = {0};
    const uint32_t loading_was = x4perf_satt_mode_test(0);
    const unsigned mask = pfbody_mask, latched = view_latched, count = view_count, first = view_slots[0],
                   second = view_slots[1];
    const int installed = pt_installed, phase = boot_phase;
    const uint32_t active = stats.active;
    const uint64_t issued = stats.issued;
    unsigned (*const parked)(void *, void **, unsigned) = pt_slot_parked;
    stats.active = 1; /* an admitted frame, as in a session's step */
    boot_phase = 3;
    stats.issued = 5;
    pfbody_mask = 0;
    view_latched = 1;
    view_count = 1;
    view_slots[0] = 3;
    view_slots[1] = 2;
    pt_installed = 1;
    pt_slot_parked = test_pslot3_parked;
    assert(pfbody_move_parked(p1, out, 4) == 2 && out[0] == pslots[2].player && out[1] == pslots[3].player);
    assert(!pfbody_move_parked(NULL, out, 4) && !pfbody_move_parked(pslots[3].player, out, 4));
    test_pslot3_row_count = 0;
    pslot_update_slots(100.0);
    assert(!test_pslot3_parked_calls && test_pslot3_row_count == 2);
    x4perf_satt_mode_test(2);
    assert(pfbody_move_parked(NULL, out, 4) == 1 && out[0] == pslots[3].player);
    assert(!pfbody_move_parked(p1, out, 4));
    view_count = 2;
    assert(pfbody_move_parked(NULL, out, 4) == 2 && out[0] == pslots[2].player && out[1] == pslots[3].player);
    pfbody_mask = 2; /* slot 2's body is in the tree: X4 reaches it */
    assert(pfbody_move_parked(NULL, out, 4) == 1 && out[0] == pslots[3].player);
    test_pslot3_row_count = 0;
    pslot_update_slots(100.0);
    assert(test_pslot3_parked_calls == 1 && test_pslot3_row_count == 2);
    boot_phase = 2; /* no admitted frame: the slots' updates alone */
    test_pslot3_row_count = 0;
    pslot_update_slots(100.0);
    assert(test_pslot3_parked_calls == 1 && test_pslot3_row_count == 2);
    test_pslot3_row_count = 0;
    stats.active = active;
    boot_phase = phase;
    stats.issued = issued;
    pt_slot_parked = parked;
    pt_installed = installed;
    view_slots[0] = (unsigned char)first;
    view_slots[1] = (unsigned char)second;
    view_count = count;
    view_latched = latched;
    pfbody_mask = mask;
    x4perf_satt_mode_test(loading_was);
}
/* A ship flown by hand that X4 does not move on this PC (sector loading on, its pilot elsewhere): the hand step runs the
 * upkeep first, in the pilot's scope, once a step, and gives the thread's random word back. Not when X4 ran it in this
 * step, not on autopilot, not with sector loading off. */
static struct {
    void *controller, *singleton;
    unsigned rows;
} test_pslot3_upkeeps[8];
static unsigned test_pslot3_upkeep_count;
static uint64_t *test_pslot3_word(void) {
    unsigned char *block = (*(unsigned char ***)((unsigned char *)NtCurrentTeb() + 0x58))[0];
    return (uint64_t *)(block + X4_OFF_THREAD_STATE_RNG_STATE);
}
static void test_pslot3_upkeep(void *controller, double now) {
    assert(now == 100.0 && test_pslot3_upkeep_count < 8);
    test_pslot3_upkeeps[test_pslot3_upkeep_count].controller = controller;
    test_pslot3_upkeeps[test_pslot3_upkeep_count].singleton = test_pslot_singleton();
    test_pslot3_upkeeps[test_pslot3_upkeep_count++].rows = test_pslot3_row_count;
    ++*test_pslot3_word();
}
static void test_pslot3_frame(void *controller) {
    ++stats.issued;
    test_pslot3_row_count = test_pslot3_upkeep_count = 0;
    pslot_update(controller, 100.0);
    assert(test_pslot3_row_count == 3);
}
static void test_pslot3_far_upkeep(void *p1, unsigned char *controller, unsigned char *region) {
    static unsigned char own_ship[0x300];
    const uint32_t loading_was = x4perf_satt_mode_test(0);
    void (*const upkeep)(void *, double) = pslot_fn.upkeep;
    unsigned char *const image_was = image, *ship = own_ship, *ship_was = NULL;
    const uint64_t issued = stats.issued, tick = nav_player_tick, word = *test_pslot3_word();
    const uint32_t active = stats.active;
    const int installed = nav_player_installed, phase = boot_phase;
    void *const c2 = test_pslot3_c[0], *const c3 = test_pslot3_c[1];
    memcpy(&ship_was, controller + 0x28, 8);
    memcpy(controller + 0x28, &ship, 8);
    own_ship[NAV_PLAYER_OWN] = 1;
    image = region; /* X4's words are the scope's */
    uint64_t autopilot_was = 0;
    memcpy(&autopilot_was, region + NAV_PLAYER_AUTOPILOT, 8);
    const unsigned char flight_was = region[NAV_PLAYER_FLIGHT];
    uint64_t slot_autopilot[2];
    unsigned char slot_flight[2];
    memset(region + NAV_PLAYER_AUTOPILOT, 0, 8);
    region[NAV_PLAYER_FLIGHT] = 1;
    for (unsigned k = 2; k <= 3; k++) {
        assert(pslot_enter(k));
        memcpy(&slot_autopilot[k - 2], region + NAV_PLAYER_AUTOPILOT, 8);
        slot_flight[k - 2] = region[NAV_PLAYER_FLIGHT];
        memset(region + NAV_PLAYER_AUTOPILOT, 0, 8);
        region[NAV_PLAYER_FLIGHT] = 1;
        assert(pslot_leave(k));
    }
    pslot_fn.upkeep = test_pslot3_upkeep;
    nav_player_installed = 1;
    nav_player_tick = 0;
    stats.active = 1;
    boot_phase = 3;
    test_pslot3_frame(controller); /* sector loading off: X4 runs them all */
    assert(!test_pslot3_upkeep_count);
    x4perf_satt_mode_test(2);
    test_pslot3_frame(controller); /* X4 ran none: each before its own hand step, in its own scope */
    assert(test_pslot3_upkeep_count == 3 && test_pslot3_upkeeps[0].controller == controller &&
           test_pslot3_upkeeps[0].singleton == p1 && !test_pslot3_upkeeps[0].rows);
    for (unsigned i = 0; i < 2; i++) {
        assert(test_pslot3_upkeeps[i + 1].controller == test_pslot3_c[i] &&
               test_pslot3_upkeeps[i + 1].singleton == test_pslot3_p[i] && test_pslot3_upkeeps[i + 1].rows == i + 1);
    }
    assert(*test_pslot3_word() == word);
    test_pslot3_row_count = test_pslot3_upkeep_count = 0;
    pslot_update(controller, 100.0); /* a second frame of the same step: player 1's too ran already */
    assert(!test_pslot3_upkeep_count && test_pslot3_row_count == 3);
    boot_phase = 2; /* no admitted frame */
    test_pslot3_frame(controller);
    assert(!test_pslot3_upkeep_count);
    boot_phase = 3;
    /* X4 runs player 1's and slot 2's (through its table) in this step: slot 3's alone is missing. */
    nav_player_tick = stats.issued + 1;
    ++stats.issued;
    test_pslot3_row_count = test_pslot3_upkeep_count = 0;
    ((void (*)(void *, double))(*(void ***)c2)[33])(c2, 100.0);
    assert(test_pslot3_upkeep_count == 1 && test_pslot3_upkeeps[0].controller == c2);
    pslot_update(controller, 100.0);
    assert(test_pslot3_upkeep_count == 2 && test_pslot3_upkeeps[1].controller == c3);
    /* Slot 2 on autopilot: X4's path pass flies its ship here too. Player 1's own words say nothing about it. */
    assert(pslot_enter(2));
    region[NAV_PLAYER_AUTOPILOT] = 1;
    assert(pslot_leave(2) && !region[NAV_PLAYER_AUTOPILOT]);
    nav_player_installed = 0; /* nobody can tell for player 1: left alone */
    test_pslot3_frame(controller);
    assert(test_pslot3_upkeep_count == 1 && test_pslot3_upkeeps[0].controller == c3);
    for (unsigned k = 2; k <= 3; k++) {
        assert(pslot_enter(k));
        memcpy(region + NAV_PLAYER_AUTOPILOT, &slot_autopilot[k - 2], 8);
        region[NAV_PLAYER_FLIGHT] = slot_flight[k - 2];
        assert(pslot_leave(k));
    }
    *test_pslot3_word() = word;
    memcpy(region + NAV_PLAYER_AUTOPILOT, &autopilot_was, 8);
    region[NAV_PLAYER_FLIGHT] = flight_was;
    image = image_was;
    memcpy(controller + 0x28, &ship_was, 8);
    pslot_fn.upkeep = upkeep;
    nav_player_installed = installed;
    nav_player_tick = tick;
    stats.issued = issued;
    stats.active = active;
    boot_phase = phase;
    x4perf_satt_mode_test(loading_was);
}
static void **test_pslot3_factory(void *universe, void **out, void *parent, void *conn, void *a5, void *a6,
                                  void *macro, void *a8, uint64_t activate, void *a10, uint64_t a11,
                                  const void *s12, const void *s13, const void *s14, void *a15, uint64_t mode,
                                  uint64_t post) {
    (void)universe;
    (void)parent;
    (void)conn;
    (void)a5;
    (void)a6;
    (void)macro;
    (void)a8;
    (void)activate;
    (void)a10;
    (void)a11;
    (void)s12;
    (void)s13;
    (void)s14;
    (void)a15;
    (void)mode;
    (void)post;
    assert(test_pslot3_made < 2);
    unsigned char *p1 = test_pslot_singleton(), *made = test_pslot3_p[test_pslot3_made++];
    uintptr_t vt = (uintptr_t)(pnat_base + VPS_PLAYER_VTABLE);
    void *m = test_pslot_macro;
    memset(made, 0, 0x7000);
    memcpy(made, &vt, 8);
    memcpy(made + 0x60, &m, 8);
    *(int *)(made + 0x40) = 2;
    memcpy(test_pnat_universe + VPS_SINGLETON, &made, 8);
    --*(int *)(p1 + 0x40);
    test_pslot_rng += 2;
    *out = made;
    return out;
}
static int test_pslot3_of(const unsigned char *player) {
    for (int i = 0; i < 2; i++) {
        if (player == test_pslot3_p[i]) {
            return i;
        }
    }
    return -1;
}
static void *test_pslot3_controller_of(void *key) {
    assert(key == pnat_base + PNAT_CONTROLLER_KEY);
    int i = test_pslot3_of(test_pslot_singleton());
    void *c = NULL;
    if (i < 0) {
        return test_pnat_controller;
    }
    memcpy(&c, test_pslot3_ship[i] + 0x200, 8);
    return c;
}
static void
        *test_pslot3_view_at_take[2][2]; /* the ship's view parents (+0xe0, +0x160) as its take saw them */
static void test_pslot3_take(void *ship) {
    int i = test_pslot3_of(test_pslot_singleton());
    assert(i >= 0 && ship == test_pslot3_ship[i] && pstk_scope_slot == (unsigned)i + 2);
    memcpy(&test_pslot3_view_at_take[i][0], test_pslot3_ship[i] + 0xe0, 8);
    memcpy(&test_pslot3_view_at_take[i][1], test_pslot3_ship[i] + 0x160, 8);
    void *vt = pnat_base + PSLOT_VTABLE, *s = ship, *c = test_pslot3_c[i];
    memset(c, 0, 0x400);
    memcpy(test_pslot3_c[i], &vt, 8);
    memcpy(test_pslot3_c[i] + 0x28, &s, 8);
    memcpy(test_pslot3_ship[i] + 0x200, &c, 8);
    *PNAT_U8(0x2f4b750) = (unsigned char)(0x60 + i);
    {
        unsigned char *in = NULL;
        memcpy(&in, pnat_base + PSLOT_TAKE_INPUT,
               8); /* d84c20: flight control from the input object's flag */
        *PNAT_U8(PNAT_FLIGHT) = in ? (unsigned char)(in[PSLOT_TAKE_FLIGHT_FLAG] != 0) : 0u;
    }
}
static void test_pslot3_release(void *ship) {
    int i = test_pslot3_of(test_pslot_singleton());
    assert(i >= 0 && ship == test_pslot3_ship[i] &&
           *(void **)test_pslot3_c[i] == (void *)(pnat_base + PSLOT_VTABLE));
    memset(test_pslot3_ship[i] + 0x200, 0, 8);
}
static void test_pslot3_update(void *controller, double now) {
    assert(now == 100.0 && test_pslot3_row_count < 8);
    test_pslot3_rows[test_pslot3_row_count++] =
            (test_pslot3_row){controller, test_pslot_singleton(), *PNAT_U8(0x2f4b750)};
}
static unsigned char test_pslot3_assist(void *self, unsigned char argument) {
    (void)self;
    (void)argument;
    return 1;
}
static unsigned char test_pslot3_mode(void *self) {
    (void)self;
    return 0;
}
static unsigned char test_pslot3_is_room(void *self, int cls) {
    (void)self;
    return cls == PSLOT_ROOM_CLASS;
}
/* A slot ship's death: the registry's answer per runtime ID. */
static uint64_t test_pdeath_ids[3];
static unsigned char *test_pdeath_objects[3];
/* The ship slot 1's walking player stands in (pveh_around_test). */
static unsigned char *test_pdeath_around_ship;
static unsigned char *test_pdeath_around(const unsigned char *player) {
    (void)player;
    return test_pdeath_around_ship;
}
/* Distinguish an expired dock window from a lookup that returned the suit itself. */
static unsigned *test_pdeath_find_count(void) {
    static unsigned calls;
    return &calls;
}
static void *test_pdeath_find(void *map, uint64_t runtime, unsigned flags) {
    ++*test_pdeath_find_count();
    assert(map == test_pdeath_ids && flags == 4);
    for (unsigned i = 0; i < 3; i++) {
        if (test_pdeath_ids[i] == runtime) {
            return test_pdeath_objects[i];
        }
    }
    return NULL;
}
/* Kill through the component vtable: the suit a seat left. */
static unsigned test_pdeath_kills;
static void test_pdeath_kill(void *component, unsigned reason, void *killer, double now) {
    assert(component == test_pslot_ship2 && reason == 13 && !killer && now == 100.0);
    ++test_pdeath_kills;
}
/* Both slots' records of tick t, one state event, as the wire staged them at t-3. */
static void test_pdeath_stage(uint64_t t) {
    pstk_record r;
    unsigned char b[PSTK_BYTES_MAX];
    uint64_t saved = stats.issued;
    memset(&r, 0, sizeof(r));
    r.capture16 = (uint16_t)(t - 3);
    r.count = 1;
    r.events[0] = (pstk_event){PSTK_STATE, 0xd, 1};
    unsigned n = pstk_encode(&r, b);
    stats.issued = t - 3;
    memset(pstk_locals, 0, sizeof(pstk_locals));
    assert(pstk_stage(1, b, n, t - 3) && pstk_stage(2, b, n, t - 3));
    stats.issued = saved;
}
/* Crash note: a real access violation's information, the line, the file, X4's filter after it. */
static EXCEPTION_RECORD test_crash_record;
static CONTEXT test_crash_context;
static unsigned test_crash_previous_calls;
static LONG WINAPI test_crash_previous(EXCEPTION_POINTERS *info) {
    (void)info;
    ++test_crash_previous_calls;
    return EXCEPTION_EXECUTE_HANDLER;
}
static __attribute__((noinline)) void test_crash_fault(volatile int *where) {
    *where = 7;
}
static int test_crash_capture(EXCEPTION_POINTERS *info) {
    test_crash_record = *info->ExceptionRecord;
    test_crash_context = *info->ContextRecord;
    return EXCEPTION_EXECUTE_HANDLER;
}
static const char *test_crash_strings[3];
static double test_crash_pushed;
static const char *test_crash_tolstring(lua_State *L, int index, size_t *length) {
    (void)L;
    assert(index >= 1 && index <= 2);
    if (length && test_crash_strings[index]) {
        *length = strlen(test_crash_strings[index]);
    }
    return test_crash_strings[index];
}
static void test_crash_pushnumber(lua_State *L, double value) {
    (void)L;
    test_crash_pushed = value;
}
static void test_crash_note(void) {
    char dir[MAX_PATH], note[MAX_PATH], text[4096];
    DWORD n = GetTempPathA(MAX_PATH, dir);
    assert(n && n < MAX_PATH - 40);
    snprintf(note, sizeof(note), "%sx4lan-crash-test-%lu.txt", dir, (unsigned long)GetCurrentProcessId());
    DeleteFileA(note);
    __try {
        test_crash_fault((volatile int *)(uintptr_t)0x10);
    } __except (test_crash_capture(GetExceptionInformation())) {
    }
    EXCEPTION_POINTERS info = {&test_crash_record, &test_crash_context};
    uint64_t saved_issued = stats.issued;
    stats.issued = 1599;
    assert(crash_note_text(&info, text, sizeof(text)) &&
           strstr(text, "[X4LAN] NATIVE_GATE CRASH tick=1599 code=c0000005 at=") &&
           strstr(text, " access=1 data=10 thread=") && strstr(text, " chain=") && strstr(text, "\r\n"));
    /* All registers, and what Windows says of the address: nothing lies at 0x10, this stack is in use. */
    assert(strstr(text, " rbp=") && strstr(text, " r10=") && strstr(text, " r15=") && strstr(text, " mem=free pilot="));
    {
        EXCEPTION_RECORD here = test_crash_record;
        EXCEPTION_POINTERS there = {&here, &test_crash_context};
        here.ExceptionInformation[1] = (ULONG_PTR)&here;
        assert(crash_note_text(&there, text, sizeof(text)) && strstr(text, " mem=used pilot="));
        here.NumberParameters = 0;
        assert(crash_note_text(&there, text, sizeof(text)) && strstr(text, " mem=- pilot="));
    }
    /* Armed: the filter writes the line once and hands on to the filter that was there. */
    LPTOP_LEVEL_EXCEPTION_FILTER kept = SetUnhandledExceptionFilter(test_crash_previous);
    crash_note_armed = 0;
    crash_note_entered = 0;
    crash_note_previous = NULL;
    gate_module_pinned = 0;
    assert(!crash_note_arm("", NULL) && crash_note_arm(note, NULL) && crash_note_armed &&
           crash_note_previous == test_crash_previous);
    assert(gate_module_pinned == 1);
    gate_module_pinned = 0;
    assert(!luaopen_x4lan_gate(NULL) && gate_module_pinned == 1);
    assert(crash_note_arm(note, NULL) &&
           crash_note_previous == test_crash_previous); /* a UI reload keeps X4's */
    assert(crash_note_filter(&info) == EXCEPTION_EXECUTE_HANDLER && test_crash_previous_calls == 1);
    assert(crash_note_filter(&info) == EXCEPTION_EXECUTE_HANDLER &&
           test_crash_previous_calls == 2); /* once only */
    {
        FILE *f = fopen(note, "rb");
        char back[4096];
        size_t got = f ? fread(back, 1, sizeof(back) - 1, f) : 0;
        if (f) {
            fclose(f);
        }
        back[got] = 0;
        assert(got && strstr(back, "NATIVE_GATE CRASH tick=1599 code=c0000005") &&
               !strstr(strstr(back, "\n") + 1, "CRASH"));
    }
    /* First chance (footlook: X4's own handler ended the process before the filter): an access violation in X4's image
     * writes a CRASH_FIRST_CHANCE line, at most CRASH_NOTE_FIRST of them, and handles nothing; one elsewhere writes a
     * CRASH_FIRST_CHANCE_OUTSIDE line from its own budget. */
    {
        unsigned char *saved_image = image;
        static unsigned char fake_image[64];
        void *saved_address = test_crash_record.ExceptionAddress;
        __typeof__(stats.active) first_active = stats.active;
        stats.active = 0;
        crash_note_teardown = 0; /* no session teardown here */
        image = fake_image;
        crash_note_first_count = crash_note_outside_count = 0;
        test_crash_record.ExceptionAddress = fake_image + 8;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && crash_note_first_count == 1);
        test_crash_record.ExceptionAddress = (void *)(uintptr_t)0x10;
        for (unsigned i = 0; i < CRASH_NOTE_FIRST + 2; i++) {
            assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
                   crash_note_first_count == 1);
        }
        assert(crash_note_outside_count == (LONG)CRASH_NOTE_FIRST + 2);
        test_crash_record.ExceptionAddress = fake_image + 8;
        for (unsigned i = 0; i < CRASH_NOTE_FIRST + 2; i++) {
            assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH);
        }
        FILE *f = fopen(note, "rb");
        char back[16384];
        size_t got = f ? fread(back, 1, sizeof(back) - 1, f) : 0;
        if (f) {
            fclose(f);
        }
        back[got] = 0;
        unsigned lines = 0;
        for (const char *c = back; (c = strstr(c, "CRASH_FIRST_CHANCE tick=1599 code=c0000005 at=8 ")); c++) {
            ++lines;
        }
        assert(lines == CRASH_NOTE_FIRST && crash_note_vectored);
        lines = 0;
        for (const char *c = back; (c = strstr(c, "CRASH_FIRST_CHANCE_OUTSIDE tick=1599 code=c0000005 at="));
             c++) {
            ++lines;
        }
        assert(lines == CRASH_NOTE_FIRST);
        /* The quiet thread (the step watch's walk): not counted, no line; another thread is not quiet. */
        crash_note_outside_count = 0;
        test_crash_record.ExceptionAddress = (void *)(uintptr_t)0x10;
        crash_note_quiet = (LONG)GetCurrentThreadId();
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && !crash_note_outside_count);
        crash_note_quiet = (LONG)GetCurrentThreadId() + 4;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && crash_note_outside_count == 1);
        crash_note_quiet = 0;
        const LONG outside = crash_note_outside_count, first = crash_note_first_count;
        const LONG guarded = crash_note_guarded_count;
        crash_note_guard_depth = 1;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
               crash_note_outside_count == outside && crash_note_guarded_count == guarded + 1);
        test_crash_record.ExceptionAddress = fake_image + 8;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
               crash_note_first_count == first && crash_note_guarded_count == guarded + 2);
        crash_note_guard_depth = 0;
        test_crash_record.ExceptionAddress = (void *)(uintptr_t)0x10;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
               crash_note_outside_count == outside + 1);
        uint64_t word = 0;
        assert(!sample_read((const void *)(uintptr_t)0x10, &word, 8) && !crash_note_guard_depth);
#if defined(X4MP_RUST_CRASH_NOTE) && defined(_WIN32)
        /* The guarded copies raise no depth: a fault at one of their own reads is theirs by its address and takes
         * no line of the gate's own faults; one byte behind the copy does. */
        {
            extern const unsigned char x4_guard_fault_point[], x4_guard_fast_start[], x4_guard_fast_end[];
            extern const unsigned char x4_guard_sample_fault_point[], x4_guard_sample_fast_start[];
            const unsigned char *const owned[] = {x4_guard_fault_point, x4_guard_fast_start,
                                                  x4_guard_fast_end - 1, x4_guard_sample_fault_point,
                                                  x4_guard_sample_fast_start};
            const LONG seen = crash_note_gate_count + crash_note_outside_count + crash_note_first_count;
            for (unsigned i = 0; i < sizeof(owned) / sizeof(*owned); i++) {
                test_crash_record.ExceptionAddress = (void *)(uintptr_t)owned[i];
                assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
                       crash_note_gate_count + crash_note_outside_count + crash_note_first_count == seen);
            }
            const LONG gate = crash_note_gate_count;
            test_crash_record.ExceptionAddress = (void *)(uintptr_t)x4_guard_fast_end;
            assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
                   crash_note_gate_count + crash_note_outside_count + crash_note_first_count == seen + 1);
            crash_note_gate_count = gate;
        }
#endif
        crash_note_outside_count = outside;
        image = saved_image;
        test_crash_record.ExceptionAddress = saved_address;
        crash_note_first_count = crash_note_outside_count = 0;
        stats.active = first_active;
    }
    /* From a world teardown on (appStateFlags & 8 seen once: kept after the flag is down): every first-chance exception but a
     * thread name notice writes a CRASH_FIRST_CHANCE_AFTER line, CRASH_NOTE_AFTER at most, access violations too; none before
     * a teardown was seen. The process-exit line (DllMain) names the teardown, the filter set and this thread's chain. A
     * re-arm (the start menu's UI) puts the gate's filter back when another took its place and says so. */
    if (image) {
        uint32_t *flags = (uint32_t *)(X4P(MT_APP_FLAGS));
        const uint32_t kept_flags = *flags;
        const DWORD kept_code = test_crash_record.ExceptionCode;
        __typeof__(stats.active) kept_active = stats.active;
        stats.active = 0;
        crash_note_after_count = 0;
        crash_note_teardown = 0;
        test_crash_record.ExceptionCode = 0xc000001du;
        *flags = kept_flags & ~MT_TEARDOWN;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && !crash_note_after_count &&
               !crash_note_teardown);
        *flags = kept_flags | MT_TEARDOWN; /* the start menu's world at a load: no session, not counted */
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && !crash_note_after_count &&
               !crash_note_teardown);
        stats.active = 1;
        stats.issued = 0; /* the session's own load (active, tick 0): not counted either */
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && !crash_note_after_count &&
               !crash_note_teardown);
        stats.issued = 1599;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH && crash_note_after_count == 1 &&
               crash_note_teardown);
        *flags = kept_flags & ~MT_TEARDOWN; /* the teardown returned: still after it */
        for (unsigned i = 0; i < CRASH_NOTE_AFTER + 1; i++) {
            assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH);
        }
        test_crash_record.ExceptionCode = 0x406d1388u;
        assert(crash_note_first_chance(&info) == EXCEPTION_CONTINUE_SEARCH &&
               crash_note_after_count == (LONG)CRASH_NOTE_AFTER + 2);
        char exit_line[2048];
        assert(crash_note_exit_text(exit_line, sizeof(exit_line)) &&
               strstr(exit_line,
                      "NATIVE_GATE EXIT_NOTE what=process_exit exit_code=259 teardown=1 filter=gate tick=1599 ") &&
               strstr(exit_line, " chain="));
        /* Another filter in the gate's place at a re-arm: back, the other kept, one CRASH_FILTER line. */
        SetUnhandledExceptionFilter(test_crash_previous);
        assert(crash_note_arm(note, NULL) && crash_note_previous == test_crash_previous);
        {
            LPTOP_LEVEL_EXCEPTION_FILTER now = SetUnhandledExceptionFilter(crash_note_filter);
            assert(now == crash_note_filter);
        }
        assert(crash_note_arm(note, NULL)); /* ours already: no line */
        *flags = kept_flags;
        test_crash_record.ExceptionCode = kept_code;
        crash_note_teardown = 0;
        stats.active = kept_active;
        FILE *f = fopen(note, "rb");
        char back[65536];
        size_t got = f ? fread(back, 1, sizeof(back) - 1, f) : 0;
        if (f) {
            fclose(f);
        }
        back[got] = 0;
        unsigned lines = 0;
        for (const char *c = back; (c = strstr(c, "CRASH_FIRST_CHANCE_AFTER tick=1599 code=c000001d at="));
             c++) {
            ++lines;
        }
        assert(lines == CRASH_NOTE_AFTER && !strstr(back, "code=406d1388"));
        lines = 0;
        for (const char *c = back;
             (c = strstr(c, "NATIVE_GATE CRASH_FILTER tick=1599 replaced_by=x4 teardown=1")); c++) {
            ++lines;
        }
        assert(lines == 1);
        crash_note_after_count = 0;
    }
    SetUnhandledExceptionFilter(kept);
    crash_note_armed = 0;
    crash_note_entered = 0;
    crash_note_previous = NULL;
    crash_note_path[0][0] = 0;
    /* Through Lua, where the probe arms it: right after loading the gate, before gate.start names the UI thread
     * (build120 refused here: accept_ui). */
    {
        DWORD saved_ui = ui_thread;
        ui_thread = 0;
        const char *(*saved_tolstring)(lua_State *, int, size_t *) = p_lua_tolstring;
        void (*saved_push)(lua_State *, double) = p_lua_pushnumber;
        p_lua_tolstring = test_crash_tolstring;
        p_lua_pushnumber = test_crash_pushnumber;
        kept = SetUnhandledExceptionFilter(test_crash_previous);
        test_crash_strings[1] = note;
        test_crash_strings[2] = NULL;
        test_crash_pushed = -1;
        assert(lua_crash_note(NULL) == 1 && test_crash_pushed == 1 && crash_note_armed &&
               crash_note_previous == test_crash_previous && crash_note_vectored);
        test_crash_strings[1] = NULL;
        assert(lua_crash_note(NULL) == 1 && test_crash_pushed == 0);
        /* AGAIN unhook disarms this spent copy: clears armed, removes & nulls VEH, restores previous filter. */
        crash_note_disarm();
        assert(!crash_note_armed && !crash_note_vectored);
        assert(SetUnhandledExceptionFilter(kept) == test_crash_previous);
        crash_note_entered = 0;
        crash_note_previous = NULL;
        crash_note_path[0][0] = 0;
        p_lua_tolstring = saved_tolstring;
        p_lua_pushnumber = saved_push;
        ui_thread = saved_ui;
    }
    stats.issued = saved_issued;
    DeleteFileA(note);
}
static void test_pslot_reset(void) {
    memset(pslots, 0, sizeof(pslots));
    pslot_armed = 0;
    pslot_failed = 0;
    pslot_mask = 0;
    pslot_stage = "off";
    pslot_why = "-";
    pslot_p1 = NULL;
    pslot_update_tick = 0;
    pslot_hook_installed = 0;
    pslot_in_scope = 0;
    pstk_scope_slot = 0;
    memset(pslot_getter_orig, 0, sizeof(pslot_getter_orig));
    memset((void *)pslot_getter_out, 0, sizeof(pslot_getter_out));
    memset((void *)pslot_getter_in, 0, sizeof(pslot_getter_in));
    memset((void *)pslot_route_hits, 0, sizeof(pslot_route_hits));
    pslot_updates = pslot_hook_calls = 0;
    memset((void *)pslot_getter_render, 0, sizeof(pslot_getter_render));
    pslot_callers = 0;
    pslot_caller_tail = (unsigned)pslot_caller_head;
    pslot_caller_dropped = 0;
    test_pslot_assist_value = 1;
    test_pslot_mode_value = 0;
    render_rng_in_slot = 0;
    memset(pslot_start_post, 0, sizeof(pslot_start_post));
}
/* X4's 3d8420 as the body stage uses it (players/on_foot/pilot_foot_body.h): with a target, ConnectTo at the player slot (the
 * parent becomes the target; mode 1 lands elsewhere, mode 2 faults); without one, off the parent. With what X4's parent
 * change does to a Player besides (on-foot report, section 13g-13i):
 *   - off the parent with no hold (+0xd4 == 0), alive (+0xd3 == 0): 3d7010 kills it 'removed' (+0xd3 = 1, counted);
 *     the deferred KillEvent reaches the game over in X4's event phase (test_pfbody_x4_events);
 *   - into a room with no camera (+0x4e8 NULL): 702f40 -> 71a560 makes it one and X4's (Universe+0x3c8 and +0x3d0);
 *   - mode 3: X4 makes it a camera whatever +0x4e8 holds; mode 4: X4 kills it whatever its hold (another build). */
static __attribute__((aligned(16))) unsigned char test_pfbody_filter_object[16], test_pfbody_elsewhere[0x100],
        test_pfbody_x4_camera[0x1000];
static unsigned test_pfbody_calls, test_pfbody_mode, test_pfbody_removed, test_pfbody_cameras;
static unsigned char *test_pfbody_singleton;
static void *test_pfbody_target;
static int32_t test_pfbody_hold_seen;
static int test_pfbody_parking; /* the call was a park: the ship left keeps its player (hwp_park) */
static unsigned test_pfbody_marked;
static unsigned test_pfbody_parent_calls, test_pfbody_parent_saw_standin, test_pfbody_parent_made_cam;
static unsigned test_pfbody_parent_force_hijack, test_pfbody_set_camera_calls;
static void *test_pfbody_set_camera_last;
static void test_pfbody_set_camera_fake(void *camera) {
    ++test_pfbody_set_camera_calls;
    test_pfbody_set_camera_last = camera;
    memcpy(test_pnat_universe + PFBODY_CAMERAS, &camera, 8);
}
/* Fake X4 0x702f40 (Player::ChangeParent): calls 0x71a560 whenever self+0x4e8 == NULL (or when
 * test_pfbody_parent_force_hijack simulates a future build overwriting Universe+0x3c8/+0x3d0 anyway). */
static void test_pfbody_parent_fake(void *self, void *old_parent, void *old_conn, void *new_parent,
                                    void *new_conn, unsigned char flag) {
    (void)old_parent;
    (void)old_conn;
    (void)new_conn;
    assert(flag == 1);
    ++test_pfbody_parent_calls;
    unsigned char *p = (unsigned char *)self;
    void *cam = NULL;
    memcpy(&cam, p + PFBODY_CAMERA, 8);
    if (cam == (void *)pfbody_no_camera) {
        ++test_pfbody_parent_saw_standin;
    }
    memcpy(p + 0x70, &new_parent, 8);
    if (!cam || test_pfbody_parent_force_hijack) {
        void *made = test_pfbody_x4_camera;
        if (!cam) {
            memcpy(p + PFBODY_CAMERA, &made, 8);
        }
        memcpy(test_pnat_universe + PFBODY_CAMERAS, &made, 8);
        memcpy(test_pnat_universe + PFBODY_CAMERAS + 8, &made, 8);
        ++test_pfbody_parent_made_cam;
    }
}
static void test_pfbody_mark(void *component, unsigned char flag) {
    ++test_pfbody_marked;
    ((unsigned char *)component)[PFBODY_PLACED] = flag;
}
static void test_pfbody_connect(void *component, const void *filter, void *target, void *extra) {
    ++test_pfbody_calls;
    test_pfbody_singleton = test_pslot_singleton();
    test_pfbody_target = target;
    assert(component == test_pslot_p2 && filter == test_pfbody_filter_object && !extra);
    if (test_pfbody_mode == 2) {
        RaiseException(EXCEPTION_ACCESS_VIOLATION, 0, 0, NULL);
    }
    unsigned char *p = test_pslot_p2;
    void *old = *(void **)(p + 0x70), *camera = *(void **)(p + PFBODY_CAMERA);
    test_pfbody_hold_seen = *(int32_t *)(p + PFBODY_HOLD);
    test_pfbody_parking = hwp_parking;
    if (target) {
        assert(!old);
        void *at = test_pfbody_mode == 1 ? (void *)test_pfbody_elsewhere : target;
        memcpy(p + 0x70, &at, 8);
        if (!camera || test_pfbody_mode == 3) { /* 71a560: the Player's own camera, made this client's */
            void *made = test_pfbody_x4_camera;
            memcpy(p + PFBODY_CAMERA, &made, 8);
            memcpy(test_pnat_universe + PFBODY_CAMERAS, &made, 8);
            memcpy(test_pnat_universe + PFBODY_CAMERAS + 8, &made, 8);
            ++test_pfbody_cameras;
        }
    } else {
        memset(p + 0x70, 0, 8);
        if (old && !p[PFBODY_LIFECYCLE] && (!*(int32_t *)(p + PFBODY_HOLD) || test_pfbody_mode == 4)) {
            p[PFBODY_LIFECYCLE] = 1;
            ++test_pfbody_removed;
        }
    }
}
/* X4's event phase after the pass: a Player killed 'removed' gets its KilledEvent and Player::vfunc9's game over call,
 * which is the death module's guard while it is installed. */
static void test_pfbody_x4_events(void) {
    if (test_pslot_p2[PFBODY_LIFECYCLE] != 1) {
        return;
    }
    test_pslot_p2[PFBODY_LIFECYCLE] = 2;
    if (pdeath_guard_installed) {
        ((void (*)(void))(pslot_page + PDEATH_STUB))();
    }
}
/* This client's cameras (Universe+0x3c8, +0x3d0) as they were before the bodies: noted, compared, put back. */
static void *test_pfbody_cameras_at[2];
static void test_pfbody_cameras_note(void) {
    memcpy(test_pfbody_cameras_at, test_pnat_universe + PFBODY_CAMERAS, 16);
    test_pfbody_cameras = 0;
}
static int test_pfbody_cameras_kept(void) {
    void *c[2];
    memcpy(c, test_pnat_universe + PFBODY_CAMERAS, 16);
    return c[0] == test_pfbody_cameras_at[0] && c[1] == test_pfbody_cameras_at[1] &&
           !*(void **)(test_pslot_p2 + PFBODY_CAMERA) && !test_pfbody_cameras;
}
static void test_pfbody_cameras_back(void) {
    memcpy(test_pnat_universe + PFBODY_CAMERAS, test_pfbody_cameras_at, 16);
    memset(test_pslot_p2 + PFBODY_CAMERA, 0, 8);
    test_pfbody_cameras = 0;
}
static void
test_pilot_foot_slots_block(unsigned char *region, unsigned char *input, unsigned char *p1,
                            unsigned char *p2); /* players/on_foot/tests/test_pilot_foot_slots.h */
static void test_pilot_chair_slots(unsigned char *region,
                                   unsigned char *p1); /* players/on_foot/tests/test_pilot_foot_slots.h */
static void test_pilot_teleport_slots(unsigned char *region,
                                      unsigned char *p1); /* players/slots/tests/test_pilot_teleport.h */
static void test_pilot_death_foot_block(unsigned char *region, unsigned char *input, unsigned char *p1,
                                        unsigned char *p2); /* players/slots/tests/test_pilot_death_foot.h */
static void test_pilot_death_foot_stop(unsigned char *region, unsigned char *input, unsigned char *p1,
                                       unsigned char *p2);
/* pslot_call_begin's scope switch for any two slots (here 3 and 8): the exits and entries it makes, in order. */
static unsigned test_pswitch_log[8], test_pswitch_n;
static int test_pswitch_refuse_enter;
static int test_pswitch_enter(unsigned k) {
    assert(test_pswitch_n < 8);
    test_pswitch_log[test_pswitch_n++] = 0x10u | k;
    if (test_pswitch_refuse_enter == (int)k) {
        return 0;
    }
    assert(!pstk_scope_slot);
    pstk_scope_slot = k;
    return 1;
}
static int test_pswitch_leave(unsigned k) {
    assert(test_pswitch_n < 8 && pstk_scope_slot == k);
    test_pswitch_log[test_pswitch_n++] = 0x20u | k;
    pstk_scope_slot = 0;
    return 1;
}
static USHORT test_pswitch_capture(ULONG skip, ULONG capacity, void **frames, PULONG hash) {
    (void)skip;
    (void)hash;
    assert(capacity >= 3);
    frames[0] = X4P(0x5f0400);
    frames[1] = (void *)1;
    frames[2] = X4P(0x5ff998);
    return 3;
}
static DWORD WINAPI test_pswitch_thread(LPVOID unused) {
    (void)unused;
    unsigned outer = 9;
    assert(!pslot_call_begin(8, &pslots[8], "owner_scope", &outer) && !outer);
    return 0;
}
static void test_pilot_slot_switch(void) {
    int (*const enter_was)(unsigned) = pslot_switch_enter, (*const leave_was)(unsigned) = pslot_switch_leave;
    const unsigned scope_was = pstk_scope_slot;
    unsigned outer = 0;
    char text[512];
    pslot_switch_enter = test_pswitch_enter;
    pslot_switch_leave = test_pswitch_leave;
    pslot_capture_test = test_pswitch_capture;
    memset(&pslot_refusal, 0, sizeof(pslot_refusal));
    pslot_refusals = pslot_switches = pslot_switch_back_fails = 0;
    pslots[8].refused = 0;
    /* Slot 8's controller called inside slot 3's scope (both riding one highway): 3 left, 8 entered, then 8 left, 3 again. */
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    assert(pslot_call_begin(8, &pslots[8], "owner_scope", &outer) && outer == 3 && pstk_scope_slot == 8 &&
           pslot_switches == 1);
    pslot_call_end(8, outer, "owner_leave");
    assert(pstk_scope_slot == 3 && test_pswitch_n == 4 && test_pswitch_log[0] == 0x23 &&
           test_pswitch_log[1] == 0x18 && test_pswitch_log[2] == 0x28 && test_pswitch_log[3] == 0x13 &&
           !pslot_failed && !pslot_refusal.why);
    /* ...and slot 3's inside slot 8's, the same rule. */
    pstk_scope_slot = 8;
    test_pswitch_n = 0;
    assert(pslot_call_begin(3, &pslots[3], "upkeep_scope", &outer) && outer == 8 && pstk_scope_slot == 3);
    pslot_call_end(3, outer, "upkeep_leave");
    assert(pstk_scope_slot == 8 && test_pswitch_n == 4 && pslot_switches == 2);
    /* Outside every scope: only slot 8's own entry and exit. */
    pstk_scope_slot = 0;
    test_pswitch_n = 0;
    assert(pslot_call_begin(8, &pslots[8], "owner_scope", &outer) && !outer && test_pswitch_n == 1 &&
           test_pswitch_log[0] == 0x18);
    pslot_call_end(8, outer, "owner_leave");
    assert(!pstk_scope_slot && test_pswitch_n == 2);
    /* Slot 8's entry refused inside slot 3's scope: slot 3 entered again, the session stops (161) with the row. */
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    test_pswitch_refuse_enter = 8;
    stats.issued = 1067;
    assert(!pslot_call_begin(8, &pslots[8], "owner_scope", &outer) && !outer && pstk_scope_slot == 3 &&
           test_pswitch_n == 3 && test_pswitch_log[2] == 0x13 && pslots[8].refused == 1 && pslot_failed &&
           !strcmp(pslot_why, "owner_scope"));
    assert(pslot_refusal.why && pslot_refusal.slot == 8 && pslot_refusal.scope == 3 &&
           pslot_refusal.tick == 1067 && pslot_refusal.frames == 2 && pslot_refusal.rva[0] == 0x5f0400 &&
           pslot_refusal.rva[1] == 0x5ff998);
    assert(pslot_refusal_text(text, sizeof(text)) > 0 &&
           strstr(text, " slot_switches=3/0 slot_refusals=1 slot_highway=0/0/0 slot_refusal=1067/8/3/1/") &&
           strstr(text, "/owner_scope/5f0400,5ff998"));
    test_pswitch_refuse_enter = 0;
    pslot_failed = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pslot_why = "-";
    pilot_failures = 0;
    /* With the switch off (the repro build of stop 161): refused inside another scope, nothing left or entered. */
    pslot_switch_on = 0;
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    assert(!pslot_call_begin(8, &pslots[8], "owner_scope", &outer) && !test_pswitch_n &&
           pstk_scope_slot == 3 && pslot_failed && pslot_refusals == 2);
    pslot_switch_on = 1;
    pslot_failed = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pslot_why = "-";
    pilot_failures = 0;
    /* Off the frame thread: refused, no exit or entry. */
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    {
        HANDLE t = CreateThread(NULL, 0, test_pswitch_thread, NULL, 0, NULL);
        assert(t);
        WaitForSingleObject(t, INFINITE);
        CloseHandle(t);
    }
    assert(!test_pswitch_n && pstk_scope_slot == 3 && pslot_failed && pslot_refusals == 3);
    pslot_failed = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pslot_why = "-";
    pilot_failures = 0;
    /* Presentation calls skip without entering a slot or failing the simulation. */
    {
        const LONG saved_pres = pres_open;
        pres_open = 1;
        pstk_scope_slot = 0;
        pslot_present_skips = 0;
        memset(&pslot_present_first, 0, sizeof(pslot_present_first));
        stats.issued = 4363;
        for (unsigned k = 2; k <= 8; k += k == 3 ? 5 : 1) {
            test_pswitch_n = 0;
            outer = 9;
            assert(!pslot_call_begin(k, &pslots[k], k == 2 ? "environment_scope" : "owner_scope", &outer) &&
                   !outer && !test_pswitch_n && !pstk_scope_slot);
            assert(!pslot_failed && !pnat_failed && pslot_refusals == 3 && !strcmp(pslot_why, "-"));
        }
        assert(pslot_present_skips == 3 && pslot_present_first.slot == 2 &&
               pslot_present_first.tick == 4363 && !strcmp(pslot_present_first.why, "environment_scope") &&
               pslot_present_first.frames == 2);
        assert(pslot_present_text(text, sizeof(text)) > 0 &&
               !strcmp(text, " slot_present_skips=3/4363/2/environment_scope/5f0400,5ff998"));
        {
            char tiny[8];
            assert(!pslot_present_text(tiny, sizeof(tiny)));
        }
        pres_open = saved_pres;
        pslot_present_skips = 0;
        memset(&pslot_present_first, 0, sizeof(pslot_present_first));
        assert(pslot_present_text(text, sizeof(text)) > 0 && !strcmp(text, " slot_present_skips=0"));
    }
    pslot_switch_enter = enter_was;
    pslot_switch_leave = leave_was;
    pslot_capture_test = NULL;
    pstk_scope_slot = scope_was;
    stats.issued = 0;
    memset(&pslot_refusal, 0, sizeof(pslot_refusal));
    pslot_refusals = pslot_switches = pslot_switch_back_fails = 0;
    pslots[8].refused = pslots[3].refused = 0;
    printf("pilot slot switch (a slot's controller called inside another slot's scope runs in its own: slots 3 and 8; refused off the frame thread or on a refused entry, with the row) PASS\n");
}
/* One stock record of capture tick c for slot k, staged as the wire does at c (players/input/pilot_stock.h pstk_stage). */
static int test_absent_stage(unsigned k, uint64_t c) {
    pstk_record r;
    unsigned char b[PSTK_BYTES_MAX];
    memset(&r, 0, sizeof(r));
    r.capture16 = (uint16_t)c;
    r.count = 1;
    r.events[0] = (pstk_event){PSTK_STATE, 0xd, 1};
    return pstk_stage(k, b, pstk_encode(&r, b), c);
}
/* Hot join (players/input/pilot_inputs.h): a 3-slot stock session on client 1 with slot 3 absent. Slot 3 is neither built at
 * take-2 nor seated at take-1; through the window its record is neither needed (neutral: S3:0:0, no view, no trigger)
 * nor accepted; HANDOVER(3, H=12) applied at 8 builds its player at 10 and seats it at 11 (the late enrollment), its
 * records are required from 15 = H+delay (missing: 155), the slot scope replays them from there. A missing record of slot
 * 2, which is not absent, stops (155) all along. ABORT ends its records again from the row that carried it. */
static unsigned test_pslot_env_releases;
static void *test_pslot_env_last_iface;
static void test_pslot_env_release_cb(void *iface) {
    ++test_pslot_env_releases;
    test_pslot_env_last_iface = iface;
}
/* Regression: environment_zone (0x6b661e8) is an XLib::SharedPtr<U::Zone>.
 * pslot_store_init must zero environment (0x6b661d0) and environment_zone instead of copying slot 1's
 * live pointer without an AddRef; pslot_store_release_pointers must release owned zone refs on reseat/unseat
 * and safely ignore synthetic unmapped pointers or already-released (state 3) zones. */
static void test_pilot_slots_env_zone_refs(unsigned char *region) {
    static _Alignas(16) unsigned char z0[0x80], z2[0x80];
    static void *vt[2];
    vt[0] = (void *)test_pslot_env_release_cb;
    vt[1] = NULL;
    memset(z0, 0, sizeof(z0));
    memset(z2, 0, sizeof(z2));
    {
        void *vtp = vt;
        LONG r1 = 1, r2 = 2, st2 = 2;
        memcpy(z0 + 0x38, &vtp, 8);
        memcpy(z0 + 0x40, &r1, 4);
        memcpy(z0 + 0x44, &st2, 4);
        memcpy(z2 + 0x38, &vtp, 8);
        memcpy(z2 + 0x40, &r2, 4);
        memcpy(z2 + 0x44, &st2, 4);
    }
    unsigned char *saved_base = pnat_base;
    pnat_base = region;
    unsigned char saved_env[0x20];
    memcpy(saved_env, region + PNAT_HIGHWAY, sizeof(saved_env));
    /* Populate canonical live environment (highway flags + floats) and environment_zone = z0. */
    memset(region + PNAT_HIGHWAY, 0x55, 0x18);
    {
        unsigned char *zp = z0;
        memcpy(region + X4_RVA_UNIVERSE_PLAYER_CONTROLLER_ENVIRONMENT_ZONE, &zp, 8);
    }
    unsigned env_off = 0, zone_off = 0, env_size = 0, total = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (r->offset == PNAT_HIGHWAY) {
            env_off = total;
            env_size = r->size;
        }
        if (r->pointer) {
            zone_off = total;
        }
        total += r->size;
    }
    assert(env_size == 0x18u && zone_off + 8u <= total);
    unsigned char store[VPL_BLOCK_MAX];
    memset(store, 0xaa, sizeof(store));
    const unsigned len = pslot_store_init(store);
    assert(len == total);
    /* Canonical environment and environment_zone must NOT be aliased into store; z0 refs stay untouched. */
    for (unsigned j = 0; j < env_size; j++) {
        assert(store[env_off + j] == 0);
    }
    {
        void *got = (void *)1;
        LONG refs = 0;
        memcpy(&got, store + zone_off, 8);
        memcpy(&refs, z0 + 0x40, 4);
        assert(got == NULL && refs == 1);
    }
    /* Owned reference in store (refs 2 -> 1 -> 0 -> vtable[0] release). */
    test_pslot_env_releases = 0;
    test_pslot_env_last_iface = NULL;
    {
        unsigned char *zp = z2;
        void *got = NULL;
        LONG refs = 0, st = 0;
        memcpy(store + zone_off, &zp, 8);
        pslot_store_release_pointers(store, len);
        memcpy(&got, store + zone_off, 8);
        memcpy(&refs, z2 + 0x40, 4);
        memcpy(&st, z2 + 0x44, 4);
        assert(got == NULL && refs == 1 && st == 2 && test_pslot_env_releases == 0);
        /* Second release drops z2's last ref (1 -> 0, state 2 -> 3) and fires release callback once. */
        memcpy(store + zone_off, &zp, 8);
        pslot_store_release_pointers(store, len);
        memcpy(&got, store + zone_off, 8);
        memcpy(&refs, z2 + 0x40, 4);
        memcpy(&st, z2 + 0x44, 4);
        assert(got == NULL && refs == 0 && st == 3 && test_pslot_env_releases == 1 &&
               test_pslot_env_last_iface == (void *)(z2 + 0x38));
        /* Already state 3: releasing again is a safe no-op. */
        memcpy(store + zone_off, &zp, 8);
        pslot_store_release_pointers(store, len);
        assert(test_pslot_env_releases == 1);
        /* Synthetic unmapped sentinel address: safely zeroed without faulting. */
        uintptr_t bad = 0x2222u;
        memcpy(store + zone_off, &bad, 8);
        pslot_store_release_pointers(store, len);
        memcpy(&got, store + zone_off, 8);
        assert(got == NULL && test_pslot_env_releases == 1);
    }
    memcpy(region + PNAT_HIGHWAY, saved_env, sizeof(saved_env));
    pnat_base = saved_base;
    printf("pilot slots: environment_zone SharedPtr zeroed on store_init and released on overwrite/unseat PASS\n");
}
static void test_pilot_slots_absent(unsigned char *region, unsigned char *input, unsigned char *p1) {
    const char *why = "";
    char text[4096];
    const uint64_t saved_issued = stats.issued;
    unsigned char *saved_input = pnat_input;
    test_pslot_reset();
    test_pslot3_made = 0;
    test_pslot3_row_count = 0;
    pview_slot_player = NULL;
    test_pstk_call_count = 0;
    void **cvt = (void **)(region + PSLOT_VTABLE);
    cvt[49] = (void *)test_pslot3_assist;
    cvt[50] = (void *)test_pslot3_mode;
    vps_create = test_pslot3_factory;
    pnat_fn.controller = test_pslot3_controller_of;
    pslot_fn.take = test_pslot3_take;
    pslot_fn.release = test_pslot3_release;
    pslot_fn.update = test_pslot3_update;
    for (unsigned i = 0; i < 2; i++) {
        void *svt = test_pslot3_ship_vt, *rvt = test_pslot3_room_vt, *room = test_pslot3_room[i];
        memset(test_pslot3_ship[i], 0, 0x500);
        memcpy(test_pslot3_ship[i], &svt, 8);
        memcpy(test_pslot3_ship[i] + PSLOT_ROOM, &room, 8);
        test_pslot3_ship[i][0xd1] = 1;
        memcpy(test_pslot3_room[i], &rvt, 8);
        pilot_slots[i + 1].resolved = 1;
        pilot_slots[i + 1].object = test_pslot3_ship[i];
        pilot_slots[i + 1].player = 0;
        pilot_slots[i + 1].dead = 0;
    }
    pilot_slots[0].dead = 0;
    pilot_slot_count = 3;
    stats.slot = 1;
    pnat_input = input;
    pstk_capturing = 0;
    pstk_capture_slot = 0;
    pstk_slot_mask = 7;
    pilot_stock_slots = 7;
    pstk_capture_start = 1;
    pstk_first_apply = 1;
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(pstk_locals, 0, sizeof(pstk_locals));
    /* The session config names slot 3: before the first tick, never slot 1, the same mask on a UI reload. */
    stats.issued = 0;
    pilot_absent = 0;
    assert(!pilot_absent_arm(0) && !pilot_absent_arm(1) && !pilot_absent_arm(5) &&
           !pilot_absent_arm(1u << PILOT_SLOTS) && !pilot_absent);
    stats.issued = 3;
    assert(!pilot_absent_arm(4));
    stats.issued = 0;
    assert(pilot_absent_arm(4) && pilot_absent == 4 && pilot_absent_arm(4) && !pilot_absent_arm(6));
    const uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD; /* 7 */
    assert(pslot_arm_using(7) && pslot_mask == 6);
    assert(pslot_construct_all(take) && test_pslot3_made == 1 && pslots[2].player == test_pslot3_p[0] &&
           !pslots[3].player && pslot_p1 == p1);
    /* The throttles of the save: slot 2's as far open as it was, not taken from the ship's speed at the next
     * update (the bound byte 0); slot 3 is not here, its note goes unused. */
    pslot_start_throttle[2] = pslot_start_throttle[3] = 0.25f;
    pslot_start_throttled[2] = pslot_start_throttled[3] = 1;
    /* both flew in travel mode: slot 2 goes into it again (pilot_start), no ship does without its player */
    pstart[2].kind = pstart[3].kind = PSTART_TRAVEL;
    const LONG64 opened = pslot_start_throttles;
    assert(pslot_seat_all(take) && pslots[2].seated && !pslots[3].seated && test_pslot_singleton() == p1);
    {
        float open = 0;
        unsigned char bound = 1;
        for (unsigned i = 0; i < 4; i++) {
            assert(pslot_bank_u8(2, X4_RVA_PLAYER_INPUT_THROTTLE_SETPOINT + i, (unsigned char *)&open + i));
        }
        assert(pslot_bank_u8(2, X4_RVA_PLAYER_CONTROLLER_BANK_BOUND, &bound));
        assert(open == 0.25f && !bound && pslot_start_throttles == opened + 1);
        assert(!pslot_start_throttled[2] && !pslot_start_throttled[3]);
        assert(pstart[2].kind == PSTART_TRAVEL && !pstart[3].kind);
        memset(pstart, 0, sizeof(pstart));
    }
    /* 9: slots 1 and 2 have their records, slot 3 none (its row is the relay's stand-in): neutral, not a stop. */
    assert(test_absent_stage(1, 6) && test_absent_stage(2, 6) && !test_absent_stage(3, 6));
    LONG64 skips = pilot_absent_skips;
    stats.issued = 9;
    assert(pstk_frame(9, &why) && pstk_slot_frames[1].tick == 9 && pstk_slot_frames[2].tick != 9 &&
           pilot_absent_skips == skips + 1);
    assert(pstk_frame_text(text, sizeof(text)) && strstr(text, "|S2:1:") &&
           strstr(text, "|S3:0:0000000000000000:0"));
    assert(!pview_state[2] && !pview_target_replay[2] &&
           pview_target_tick[2] == 9); /* no view, no soft target */
    assert(!pstk_fire_on[2] && pstk_fire_tick[2] == 9 && pslot_replay(9) && pslots[2].replays == 1 &&
           !pslots[3].replays);
    /* A missing record of slot 2 (not absent) still stops: 155's stock_missing_slot. */
    assert(test_absent_stage(1, 7) && !test_absent_stage(3, 7));
    stats.issued = 10;
    assert(!pstk_frame(10, &why) && !strcmp(why, "stock_missing_slot"));
    /* HANDOVER(3, 12) applied at 8 on every client: at least PILOT_HANDOVER_LEAD ahead, absent slots only, one at a time. */
    stats.issued = 8;
    assert(!pilot_handover_apply(3, 10, 8) && !pilot_handover_apply(2, 12, 8) &&
           !pilot_handover_apply(1, 12, 8));
    assert(pilot_handover_apply(3, 12, 8) && !pilot_handover_apply(3, 13, 8) && pilot_enroll[2] == 12 &&
           pilot_from[2] == 12);
    assert(!pilot_slot_present(3, 11) && pilot_slot_present(3, 12) && pilot_slot_silent(3, 14, 3) &&
           !pilot_slot_silent(3, 15, 3) && !pilot_slot_enrolled(3, 11) && pilot_slot_enrolled(3, 12) &&
           pilot_slot_present(2, 5) && !pilot_slot_silent(2, 5, 3));
    /* The late enrollment: its player at H-2, its seat at H-1, nothing before. */
    assert(pslot_enroll_late(9, take) && !pslots[3].player && test_pslot3_made == 1);
    assert(pslot_enroll_late(10, take) && pslots[3].player == test_pslot3_p[1] && test_pslot3_made == 2 &&
           !pslots[3].seated);
    /* Its ship was destroyed while its player still loaded: X4 keeps it as a wreck, resolved as before (stop 161
     * take_controller of 25 Dec). With the respawn it is no seat but a loss for the death pass; without, a stop. */
    for (unsigned v = 0; v < 3; v++) {
        unsigned char *const hull = test_pslot3_ship[1];
        const uint32_t wreck = v == 1 ? 0 : 1, whole = 0;
        const LONG64 lost = pslot_late_lost;
        const int armed_was = pslot_respawn_armed;
        memcpy(hull + 0x68, &wreck, 4);
        hull[0xd3] = v == 1;
        pslot_respawn_armed = v < 2;
        strcpy(pslot_start_post[3], "turret");
        assert(pslot_enroll_late(11, take) == (v < 2) && !pslots[3].seated && !pslots[3].controller &&
               pslot_absent_lost_mask == (v < 2 ? 4u : 0u) && pslot_late_lost == lost + (v < 2));
        assert(v < 2 ? !pslot_failed && !pslot_start_post[3][0]
                     : pslot_failed && !strcmp(pslot_why, "absent_ship_lost"));
        pslot_start_post[3][0] = 0;
        pslot_failed = 0;
        pslot_why = "-";
        pslot_absent_lost_mask = 0;
        pslot_respawn_armed = armed_was;
        memcpy(hull + 0x68, &whole, 4);
        hull[0xd3] = 0;
    }
    assert(pslot_enroll_late(11, take) && pslots[3].seated && pslots[3].controller == test_pslot3_c[1] &&
           test_pslot_singleton() == p1);
    /* X4's call for slot 3's controller inside slot 2's scope (a highway's traffic hand-over, stop 161 of 27 Nov): it runs in
     * slot 3's scope, slot 2's scope is back after it, nothing refused. */
    {
        void (*const owner_was)(void *, void *, void *, void *) = pslot_fn.owner;
        pslot_fn.owner = test_pslot_owner;
        void **vt3 = *(void ***)pslots[3].controller;
        const LONG64 switches = pslot_switches;
        unsigned char *const roll = region + X4_RVA_OPTIONS_OPTION_AUTOROLL;
        const unsigned char roll_was = *roll;
        const int own_was = pstk_own_options;
        pstk_own_options = 1;
        pstk_fly_start();
        *roll = 1;
        pstk_fly_step();
        pstk_fly_slots[1] = PSTK_FLY_NO_ROLL; /* slot 2 has auto roll off: X4's option says so in its scope */
        assert(pslot_enter(2) && test_pslot_singleton() == pslots[2].player && !*roll);
        test_pslot_call_count = 0;
        ((void (*)(void *, void *, void *, void *))vt3[35])(pslots[3].controller, (void *)1, (void *)2,
                                                            (void *)3);
        assert(test_pslot_call_count == 1 && test_pslot_calls[0].what == 'O' &&
               test_pslot_calls[0].singleton == pslots[3].player);
        assert(pstk_scope_slot == 2 && test_pslot_singleton() == pslots[2].player &&
               pslot_switches == switches + 1 && !pslot_failed && pslots[3].owner == 1);
        assert(!*roll && pslot_leave(2) && test_pslot_singleton() == p1 && !pstk_scope_slot && *roll == 1);
        pstk_fly_stop();
        pstk_fly_start();
        pstk_own_options = own_was;
        *roll = roll_was;
        pslot_fn.owner = owner_was;
    }
    assert(pslot_enroll_late(12, take) && test_pslot3_made == 2);
    /* 12..14: seated, still silent (its first record is captured at 12): the scope replays slot 2 only. */
    for (uint64_t t = 12; t <= 14; t++) {
        assert(test_absent_stage(1, t - 3) && test_absent_stage(2, t - 3));
        if (t - 3 < 12) {
            assert(!test_absent_stage(3, t - 3));
        }
        test_pstk_call_count = 0;
        stats.issued = t;
        assert(pstk_frame(t, &why) && pslot_replay(t));
    }
    assert(pslots[2].replays == 4 && !pslots[3].replays);
    /* Its client's first record (captured at 12) is accepted; at 15 it is required: missing, 155. */
    assert(test_absent_stage(1, 12) && test_absent_stage(2, 12));
    stats.issued = 15;
    assert(!pstk_frame(15, &why) && !strcmp(why, "stock_missing_slot"));
    assert(test_absent_stage(1, 12) && test_absent_stage(2, 12) && test_absent_stage(3, 12));
    stats.issued = 15;
    assert(pstk_frame(15, &why) && pstk_slot_frames[2].tick == 15 && pslot_replay(15) &&
           pslots[3].replays == 1 && pslots[2].replays == 5);
    assert(pstk_frame_text(text, sizeof(text)) && strstr(text, "|S3:1:"));
    /* ABORT applied at 17 (protocol 3: its row 16): records end from capture 16, the seat stays. */
    assert(pilot_abort_apply(3, 17, 0) && pilot_until[2] == 16 && pilot_enroll[2] == 12 &&
           !pilot_slot_silent(3, 18, 3) && pilot_slot_silent(3, 19, 3));
    assert(test_absent_stage(3, 15) && !test_absent_stage(3, 16));
    {
        char status[512];
        assert(pilot_absent_text(status, sizeof(status)) && strstr(status, " absent=4 ") &&
               strstr(status, " h3=12/16/12"));
    }
    /* The join package's copy of this state, and a joiner restoring it (the mask must be the session's). */
    {
        char state[512];
        assert(pilot_absent_state(state, sizeof(state)) &&
               !strcmp(state, "1|4|-1,-1,-1|12,16,12|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1"));
        pilot_from[2] = pilot_until[2] = pilot_enroll[2] = UINT64_MAX;
        assert(!pilot_absent_restore("1|2|-1,-1,-1|12,16,12|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1") &&
               !pilot_absent_restore("1|4|5,-1,-1|12,16,12|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1") &&
               !pilot_absent_restore("1|4|-1,-1,-1|12,16,12") && pilot_from[2] == UINT64_MAX);
        assert(pilot_absent_restore(state) && pilot_from[2] == 12 && pilot_until[2] == 16 &&
               pilot_enroll[2] == 12);
        /* The admission restores it natively from the package's Lua lines (t2: before the gate replays T+1, not in the
         * probe's first frame); '-', no line or no text change nothing; a refused state stops the admission. */
        char lua[640];
        const uint64_t restored = join_pilot_absent_restored;
        char *lua_was = join_rx.t.lua;
        const size_t len_was = join_rx.t.lua_len;
        snprintf(lua, sizeof(lua), "chat=x\npilot_absent=%s\ntraffic=v1|-\n", state);
        pilot_from[2] = pilot_until[2] = pilot_enroll[2] = UINT64_MAX;
        join_rx.t.lua = lua;
        join_rx.t.lua_len = strlen(lua);
        assert(join_admit_pilot_absent() && pilot_from[2] == 12 && pilot_until[2] == 16 &&
               pilot_enroll[2] == 12 && join_pilot_absent_restored == restored + 1);
        snprintf(lua, sizeof(lua), "chat=x\npilot_absent=-\n");
        join_rx.t.lua_len = strlen(lua);
        pilot_from[2] = UINT64_MAX;
        assert(join_admit_pilot_absent() && pilot_from[2] == UINT64_MAX);
        snprintf(lua, sizeof(lua), "pilot_absents=1|4\ntraffic=v1|-");
        join_rx.t.lua_len = strlen(lua);
        assert(join_admit_pilot_absent() && pilot_from[2] == UINT64_MAX);
        snprintf(lua, sizeof(lua), "pilot_absent=1|2|-1,-1,-1\n");
        join_rx.t.lua_len = strlen(lua);
        assert(!join_admit_pilot_absent() && pilot_from[2] == UINT64_MAX &&
               join_pilot_absent_restored == restored + 1);
        join_rx.t.lua = lua_was;
        join_rx.t.lua_len = len_was;
        assert(pilot_absent_restore(state));
    }
    /* Dropped (protocols 4 and 5, roadmap D15): the permit with proposal 14 names slot 2 in its mask. At 16 every record
     * is there (captured at 13); at 17 slot 2 has none (captured at 14: refused, no own row): its frame of 17 is the release
     * (its held accelerate back to 0, then the stop action 0x7b), replayed once in its scope; from 18 it is neutral like an
     * absent slot. Slot 3 (its rows until 16) still replays. */
    {
        const LONG64 drops = pilot_drop_skips, absents = pilot_absent_skips;
        for (unsigned k = 1; k <= 3; k++) {
            assert(test_absent_stage(k, 13));
        }
        stats.issued = 16;
        assert(pstk_frame(16, &why) && pstk_slot_frames[1].tick == 16 && pslot_replay(16));
        const LONG64 replays2 = pslots[2].replays, replays3 = pslots[3].replays;
        pilot_drop_note(2u, 14);
        assert(test_absent_stage(1, 14) && !test_absent_stage(2, 14) && test_absent_stage(3, 14));
        const LONG64 releases = pstk_releases;
        stats.issued = 17;
        assert(pstk_frame(17, &why) && pstk_slot_frames[1].tick == 17 && pstk_slot_frames[2].tick == 17);
        const pstk_record *rel = &pstk_slot_frames[1].r;
        assert(rel->count == 2 && rel->events[0].kind == PSTK_STATE && rel->events[0].id == 0xd &&
               !rel->events[0].value && rel->events[1].kind == PSTK_ACTION &&
               rel->events[1].id == PSTK_ACTION_STOP && pstk_releases == releases + 1);
        assert(pilot_drop_skips == drops + 1 && pilot_absent_skips == absents && pslot_replay(17));
        assert(pslots[2].replays == replays2 + 1 && pslots[3].replays == replays3 + 1 && !pstk_fire_on[1] &&
               pstk_fire_tick[1] == 17);
        {
            unsigned i = 0;
            while (pstk_replay_states[i] != 0xd) {
                ++i;
            }
            assert(!pstk_held_states[1][i]);
        } /* released, once */
        /* Slot 1 dropped from proposal 15: at 18 the canonical update replays nothing (hash 0, no trigger), a record of
         * its refused; slot 3 (captured at 15, inside its rows) still replays. */
        pilot_drop_note(1u, 15);
        assert(!test_absent_stage(1, 15) && !test_absent_stage(2, 15) && test_absent_stage(3, 15));
        const LONG64 records = pstk_records;
        stats.issued = 18;
        assert(pstk_frame(18, &why));
        assert(!pstk_frame_hash && pstk_records == records + 1 && !pstk_fire_on[0] &&
               pstk_fire_tick[0] == 18); /* slot 3's record only */
        assert(pilot_drop_skips == drops + 3 && pstk_slot_frames[2].tick == 18 &&
               pstk_slot_frames[1].tick == 17 && pstk_releases == releases + 2);
        assert(pslot_replay(18) && pslots[3].replays == replays3 + 2 &&
               pslots[2].replays == replays2 + 1); /* slot 2 neutral now */
        pilot_dropped = 0;
        memset(pilot_drop_from, 0, sizeof(pilot_drop_from));
        pilot_drop_skips = 0;
    }
    /* Rejoinable (roadmap 15): slot 3 present from the start (rows its own from 0, enrolled at 0). The relay's drop is an
     * ABORT in its first missing row: neutral from there, its keys released at its first silent tick (once); a later
     * HANDOVER makes it a client again (enrollment kept: its seat stayed), and it can be dropped again. */
    {
        const unsigned sa = pilot_absent, sr = pilot_rejoin;
        const uint64_t sv[3] = {pilot_from[2], pilot_until[2], pilot_enroll[2]}, si = stats.issued;
        stats.issued = 0;
        pilot_absent = 0;
        assert(!pilot_absent_arm2(4, 2) && !pilot_absent_arm2(4, 1) && !pilot_absent);
        assert(pilot_absent_arm2(4, 4) && pilot_rejoin == 4 && pilot_absent_arm2(4, 4) &&
               !pilot_absent_arm2(4, 0) && !pilot_absent_arm(4));
        assert(pilot_from[2] == 0 && pilot_enroll[2] == 0 && pilot_until[2] == UINT64_MAX &&
               pilot_from[1] == UINT64_MAX);
        assert(pilot_slot_present(3, 0) && pilot_slot_enrolled(3, 0) && !pilot_slot_silent(3, 5, 3) &&
               !pstk_release_due(3, 5));
        assert(!pilot_handover_apply(3, 20, 10)); /* present: no handover before its drop */
        const unsigned sp = pres_slot;
        pres_slot = 3;
        assert(pres_begin() == pilot_start); /* its own client presents as any other */
        assert(pilot_abort_apply(3, 25, 1) && pilot_until[2] == 23 && pilot_enroll[2] == 0 &&
               pilot_slot_present(3, 22) && !pilot_slot_present(3, 23));
        assert(!pilot_slot_silent(3, 25, 3) && pilot_slot_silent(3, 26, 3) && pilot_slot_enrolled(3, 40) &&
               pres_begin() == UINT64_MAX);
        assert(!pstk_release_due(3, 25) && pstk_release_due(3, 26) && !pstk_release_due(3, 27));
        assert(pilot_handover_apply(3, 40, 30) && pilot_from[2] == 40 && pilot_until[2] == UINT64_MAX &&
               pilot_enroll[2] == 0);
        assert(pres_begin() == 40 + PILOT_SUPPRESS_LEAD);
        pres_slot = sp; /* a rejoiner presents from its new handover H+3 */
        assert(!pilot_slot_present(3, 39) && pilot_slot_present(3, 40) && pilot_slot_silent(3, 42, 3) &&
               !pilot_slot_silent(3, 43, 3));
        assert(!pstk_release_due(3, 43) && !pstk_release_due(3, 26));
        {
            char state[512];
            assert(pilot_absent_state(state, sizeof(state)) &&
                   !strcmp(state, "1|4|-1,-1,-1|40,-1,0|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1"));
        }
        assert(pilot_abort_apply(3, 60, 1) && pilot_until[2] == 58 && pstk_release_due(3, 61) &&
               !pstk_release_due(3, 62));
        pilot_absent = sa;
        pilot_rejoin = sr;
        pilot_from[2] = sv[0];
        pilot_until[2] = sv[1];
        pilot_enroll[2] = sv[2];
        stats.issued = si;
    }
    /* An ABORT before the player is built (applied before H-2) undoes the enrollment; a later join hands over again. */
    pilot_from[2] = pilot_until[2] = pilot_enroll[2] = UINT64_MAX;
    assert(pilot_handover_apply(3, 30, 20) && pilot_abort_apply(3, 25, 1) && pilot_until[2] == 23 &&
           pilot_enroll[2] == UINT64_MAX && !pilot_slot_present(3, 30) && !pilot_slot_enrolled(3, 40));
    assert(pilot_abort_apply(3, 26, 1) && pilot_until[2] == 23); /* nothing pending: nothing changes */
    assert(pilot_handover_apply(3, 40, 30) && pilot_from[2] == 40 && pilot_until[2] == UINT64_MAX &&
           pilot_enroll[2] == 40 && pilot_slot_present(3, 40));
    assert(pilot_abort_apply(3, 38, 1) && pilot_enroll[2] == 40 && pilot_until[2] == 36 &&
           !pilot_slot_present(3, 40)); /* 38+2: being built */
    /* One who came late, went (the drop, or a Resync by a second join) and comes again: its own client
     * presents from the new handover, and not before, though its enrollment stays the first one. */
    {
        const unsigned sp = pres_slot;
        pres_slot = 3;
        pilot_from[2] = pilot_enroll[2] = 40;
        pilot_until[2] = UINT64_MAX;
        assert(pres_begin() == 40 + PILOT_SUPPRESS_LEAD);
        assert(pilot_abort_apply(3, 60, 1) && pilot_until[2] == 58 && pilot_enroll[2] == 40 &&
               pres_begin() == UINT64_MAX);
        assert(pilot_handover_apply(3, 90, 80) && pilot_enroll[2] == 40 &&
               pres_begin() == 90 + PILOT_SUPPRESS_LEAD);
        pres_slot = sp;
    }
    pilot_from[2] = 12;
    pilot_until[2] = 16;
    pilot_enroll[2] = 12;
    assert(pslot_release_all() && !pslots[2].seated && !pslots[3].seated);
    /* A handover for take+1 (known by take-3): slot 3's player in the seats' pass at take-1, its seat at take, through the
     * slots' own schedule. */
    test_pslot_reset();
    test_pslot3_made = 0;
    for (unsigned i = 0; i < 2; i++) {
        memset(test_pslot3_ship[i] + 0x200, 0, 8);
    }
    pilot_slots[2].resolved = 1;
    pilot_slots[2].object = test_pslot3_ship[1];
    pilot_slots[2].player = 0;
    pilot_slots[2].dead = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_from[i] = pilot_until[i] = pilot_enroll[i] = UINT64_MAX;
    }
    /* native_gate_pilot_seat_live_pose: the late seat (slot 3) takes with its ship's view parents cleared and gets them back.
     * Slot 2's start seat at take-1 takes the same way under native_gate_pilot_seat_settle (seat-2: a view cache is what this
     * PC drew, so the start seat had the late seat's split too) and keeps its own view parents with the switch off. The
     * settle is the start seat's only: slot 2 counted (its ship has no controller before its take: left), slot 3 not. */
    const int settle_was = pslot_seat_settle;
    pslot_seat_settle = 1; /* the session default */
    const LONG64 settle_done = pslot_settled, settle_left = pslot_settle_left,
                 settle_restamped = pslot_settle_restamped;
    void *views[2][2] = {{(void *)0x1110, (void *)0x2220}, {(void *)0x3330, (void *)0x4440}};
    for (unsigned i = 0; i < 2; i++) {
        memcpy(test_pslot3_ship[i] + 0xe0, &views[i][0], 8);
        memcpy(test_pslot3_ship[i] + 0x160, &views[i][1], 8);
    }
    memset(test_pslot3_view_at_take, 0xcc, sizeof(test_pslot3_view_at_take));
    pslot_seat_live_pose = 1;
    const LONG64 live_seats = pslot_seat_live_seats, live_cleared = pslot_seat_live_cleared;
    /* native_gate_pilot_first_stores: the absent slot 3's first store at the take's seat pass, from the canonical block then;
     * its late seat keeps it though the canonical block changed since. */
    pslot_first_stores = 1;
    const LONG64 firsts = pslot_first_absent, flags = pslot_take_flags;
    pslots[3].first_length = 0;
    /* and the take's flight control from the store: this client's input flag 0 (a joiner in its catch-up), the canonical
     * block's flight control 1 at the take (the session's slot 1 flying), so every seat's take sees 1 */
    static unsigned char test_take_input[0x1000];
    memset(test_take_input, 0, sizeof(test_take_input));
    {
        unsigned char *in = test_take_input;
        memcpy(pnat_base + PSLOT_TAKE_INPUT, &in, 8);
    }
    const unsigned char flight_was = *PNAT_U8(PNAT_FLIGHT);
    *PNAT_U8(PNAT_FLIGHT) = 1;
    unsigned flight_at = 0;
    for (unsigned i = 0, n = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *g = &vpl_regions[i];
        if (g->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> g->cls & 1u)) {
            continue;
        }
        if (g->offset == PNAT_FLIGHT) {
            flight_at = n;
        }
        n += g->size;
    }
    unsigned sim_at = 0, sim_offset = 0;
    for (unsigned i = 0, n = 0; i < VPL_REGION_COUNT && !sim_offset; i++) {
        const vpl_region *g = &vpl_regions[i];
        if (g->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> g->cls & 1u)) {
            continue;
        }
        if (g->cls == VPL_SIM && !g->pointer && g->offset != 0x2f4b7e0u && g->offset != 0x2f4b829u) {
            sim_at = n;
            sim_offset = g->offset;
        }
        n += g->size;
    }
    assert(sim_offset);
    const unsigned char sim_was = pnat_base[sim_offset];
    assert(pilot_handover_apply(3, take + 1, take - 3) && pslot_arm_using(7));
    assert(pslot_pass(take - 2) && test_pslot3_made == 1 && !pslots[3].player);
    assert(pslot_pass(take - 1) && pslots[2].seated && pslots[3].player == test_pslot3_p[1] &&
           !pslots[3].seated);
    assert(pslots[3].first_length && pslots[3].first[sim_at] == sim_was && pslot_first_absent == firsts + 1);
    pnat_base[sim_offset] = (unsigned char)(sim_was ^ 0x5a);
    pslot_update_tick = take - 1;
    assert(pslot_pass(take) && pslots[3].seated && !strcmp(pslot_stage, "live"));
    assert(!test_pslot3_view_at_take[0][0] &&
           !test_pslot3_view_at_take[0][1] && /* the start seat: live, as the late one */
           !test_pslot3_view_at_take[1][0] && !test_pslot3_view_at_take[1][1]);
    for (unsigned i = 0; i < 2; i++) { /* both ships have their view parents back */
        void *v0 = NULL, *v1 = NULL;
        memcpy(&v0, test_pslot3_ship[i] + 0xe0, 8);
        memcpy(&v1, test_pslot3_ship[i] + 0x160, 8);
        assert(v0 == views[i][0] && v1 == views[i][1]);
    }
    {
        assert(pslot_seat_live_seats == live_seats + 2 && pslot_seat_live_cleared == live_cleared + 4 &&
               pslot_seat_live_pose == 1);
        assert(pslot_settled == settle_done && pslot_settle_restamped == settle_restamped &&
               pslot_settle_left == settle_left + 1);
        char row[1024];
        assert(pslot_status(row, sizeof(row)) && strstr(row, " seat_live=1:") &&
               strstr(row, " first_stores=1:") && strstr(row, " post=0:0:0:0:0:0") &&
               strstr(row, " seat_settle=1/"));
    }
    assert(pslots[3].first[sim_at] == sim_was);
    pnat_base[sim_offset] = sim_was;
    pslot_first_stores = 0;
    assert(pslots[2].store[flight_at] == 1 && pslots[3].store[flight_at] == 1 &&
           !test_take_input[PSLOT_TAKE_FLIGHT_FLAG] &&
           pslot_take_flags == flags + 2); /* both takes held the flag at 1 and gave the 0 back */
    *PNAT_U8(PNAT_FLIGHT) = flight_was;
    memset(pnat_base + PSLOT_TAKE_INPUT, 0, 8);
    pslot_seat_live_pose = 0;
    pslot_seat_settle = settle_was;
    for (unsigned i = 0; i < 2; i++) {
        memset(test_pslot3_ship[i] + 0xe0, 0, 8);
        memset(test_pslot3_ship[i] + 0x160, 0, 8);
    }
    assert(pslot_release_all() && !pslots[2].seated && !pslots[3].seated);
    pilot_absent = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_from[i] = pilot_until[i] = pilot_enroll[i] = 0;
    }
    pilot_absent_skips = 0;
    memset(&pilot_slots[2], 0, sizeof(pilot_slots[2]));
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    pstk_capture_start = pstk_first_apply = 0;
    pnat_input = saved_input;
    stats.issued = saved_issued;
    vps_create = test_pslot_factory;
    pnat_fn.controller = test_pslot_controller_of;
    printf("pilot stock slots: an absent slot (hot join) neutral and unseated until its handover, built at H-2, seated at H-1, "
           "its records required from H+delay, a missing record of a present slot still 155, the abort and the package state, a "
           "rejoinable slot dropped (keys released), rejoined and dropped again, the late seat past its ship's view caches PASS\n");
}
/* The ship's side of the seat inside the scope (pslot_post_enter / pslot_post_leave) on a stand-in ship with a post
 * table: the entry written and put back; nothing when switched off, not seated, walking or without a controller; an
 * entry X4 filled is left; a short or missing table and another ship ID are unreadable; a table that moved, a ship that
 * is gone and an entry somebody changed inside the scope are lost, nothing written. */
static unsigned test_pres_plan_calls, test_pres_plan_scoped;
static void test_pres_plan_cockpit(void *presenter) {
    ++test_pres_plan_calls;
    test_pres_plan_scoped += pres_open != 0;
    ((unsigned char *)presenter)[PRES_PLAN_FLAG] = 0;
}
static void test_pres_plan_firstperson(void *presenter) {
    ++test_pres_plan_calls;
    test_pres_plan_scoped += pres_open != 0;
    ((unsigned char *)presenter)[PRES_PLAN_FLAG] = 1;
}
/* Only the planted ship has this class method. */
static unsigned char test_pslot_is_ship(void *object, int cls) {
    return object && cls == X4_COMPONENT_CLASS_SHIP;
}

static void test_pslot_answer(pslot_slot *s, unsigned char **cell, unsigned char *other) {
    static __typeof__(&test_pslot_is_ship) vt[X4_SLOT_COMPONENT_IS_CLASS + 1];
    static unsigned char *vec[8];
    unsigned char **start = vec, **end = vec + 6;
    __typeof__(&vt[0]) table = vt;
    int flag = 1;
    pslot_pq_checks[2] = 0;
    pslot_post_enter(2, s);
    assert(*cell == s->player && pslot_pq_state[2] == 5u && pslot_pq_miss[2] == (4u | 8u) &&
           pslot_pq_checks[2] == 1);
    pslot_post_leave(2, s);
    memcpy(s->player + X4_OFF_ENTITY_OCCUPIED_BEGIN, &start, 8);
    memcpy(s->player + X4_OFF_ENTITY_OCCUPIED_END, &end, 8);
    vec[5] = s->ship;
    pslot_post_enter(2, s);
    assert(pslot_pq_miss[2] == 8u);
    pslot_post_leave(2, s);
    vt[X4_SLOT_COMPONENT_IS_CLASS] = test_pslot_is_ship;
    memcpy(s->ship, &table, 8);
    memcpy(s->player + X4_OFF_COMPONENT_PARENT, &s->ship, 8);
    pslot_post_enter(2, s);
    assert(!pslot_pq_miss[2]);
    pslot_post_leave(2, s);
    memcpy(s->player + X4_OFF_PLAYER_WORD_6A08, &flag, 4);
    *cell = other;
    pslot_post_enter(2, s);
    assert(pslot_pq_miss[2] == (2u | 16u));
    *cell = NULL;
    s->walking = 1;
    pslot_post_enter(2, s);
    assert(pslot_pq_state[2] == 7u && pslot_pq_checks[2] == 4);
    s->walking = 0;
    char row[4096];
    const unsigned mask = pslot_mask;
    pslot_mask |= 2u;
    pslot_stage = pslot_stage ? pslot_stage : "off";
    assert(pslot_status(row, sizeof(row)) && strstr(row, " pq2=7/12/4"));
    pslot_mask = mask;
    memset(s->ship, 0, 8);
    memset(s->player, 0, X4_OFF_PLAYER_WORD_6A08 + 4);
    pslot_post_swaps = 4;
    pslot_post_taken = 1;
    pslot_pq_checks[2] = 0;
    pslot_pq_state[2] = pslot_pq_miss[2] = 0;
}

static void test_pilot_slots_post(void) {
    static pslot_slot slot;
    _Alignas(16) static unsigned char ship[0x500], player[0x7000], other[0x100], controller[0x40];
    static unsigned char *table[2 * 8], *moved[2 * 8];
    pslot_slot *s = &slot;
    const int on = pslot_post_on;
    unsigned char **p;
    memset(s, 0, sizeof(*s));
    memset(ship, 0, sizeof(ship));
    memset(table, 0, sizeof(table));
    memset(moved, 0, sizeof(moved));
    *(uint64_t *)(ship + 8) = 0x22bce;
    p = table;
    memcpy(ship + PSLOT_POSTS, &p, 8);
    p = table + 2 * 8;
    memcpy(ship + PSLOT_POSTS + 8, &p, 8);
    s->player = player;
    s->ship = ship;
    s->runtime = 0x22bce;
    s->post = 5;
    s->seated = 1;
    s->controller = controller;
    pslot_post_swaps = pslot_post_same = pslot_post_taken = pslot_post_unreadable = pslot_post_lost = 0;
    unsigned char **cell = &table[2 * 5 + 1];
    assert((unsigned char **)pslot_post_cell_of(s) == cell);
    /* off, not seated, walking, no controller (and not docked): untouched */
    pslot_post_on = 0;
    pslot_post_enter(2, s);
    assert(!*cell && !pslot_post_cell[2]);
    pslot_post_on = 1;
    s->seated = 0;
    pslot_post_enter(2, s);
    assert(!*cell);
    s->seated = 1;
    s->walking = 1;
    pslot_post_enter(2, s);
    assert(!*cell);
    s->walking = 0;
    s->controller = NULL;
    pslot_post_enter(2, s);
    assert(!*cell && !pslot_post_swaps && !pslot_post_unreadable);
    /* in its seat of a docked ship (no controller): written, as X4's own player stays at its docked ship's pilot post */
    s->docked = 1;
    pslot_post_enter(2, s);
    assert(*cell == player && pslot_post_swaps == 1);
    pslot_post_leave(2, s);
    assert(!*cell);
    s->docked = 0;
    pslot_post_swaps = 0;
    s->controller = controller;
    /* the seat: written at the entry, back at the leave; the other entries never */
    table[2 * 4 + 1] = other;
    pslot_post_enter(2, s);
    assert(*cell == player && pslot_post_swaps == 1 && table[2 * 4 + 1] == other && !table[2 * 5]);
    pslot_post_leave(2, s);
    assert(!*cell && !pslot_post_cell[2] && !pslot_post_lost);
    pslot_post_leave(2, s);
    assert(!*cell && !pslot_post_lost); /* nothing open: nothing */
    /* an entry X4 filled: theirs; P_k there already: left there */
    *cell = other;
    pslot_post_enter(2, s);
    assert(*cell == other && pslot_post_taken == 1);
    pslot_post_leave(2, s);
    assert(*cell == other);
    *cell = player;
    pslot_post_enter(2, s);
    assert(pslot_post_same == 1);
    pslot_post_leave(2, s);
    assert(*cell == player);
    *cell = NULL;
    /* unreadable: a table too short for the post, no table, another ship under the pointer */
    p = table + 2 * 5;
    memcpy(ship + PSLOT_POSTS + 8, &p, 8);
    pslot_post_enter(2, s);
    assert(!*cell && pslot_post_unreadable == 1);
    p = NULL;
    memcpy(ship + PSLOT_POSTS, &p, 8);
    pslot_post_enter(2, s);
    assert(pslot_post_unreadable == 2);
    p = table;
    memcpy(ship + PSLOT_POSTS, &p, 8);
    p = table + 2 * 8;
    memcpy(ship + PSLOT_POSTS + 8, &p, 8);
    *(uint64_t *)(ship + 8) = 0x22bcf;
    pslot_post_enter(2, s);
    assert(!*cell && pslot_post_unreadable == 3);
    *(uint64_t *)(ship + 8) = 0x22bce;
    /* lost inside the scope: the table moved, the ship gone, somebody else in the entry */
    pslot_post_enter(2, s);
    assert(*cell == player);
    p = moved;
    memcpy(ship + PSLOT_POSTS, &p, 8);
    p = moved + 2 * 8;
    memcpy(ship + PSLOT_POSTS + 8, &p, 8);
    pslot_post_leave(2, s);
    assert(pslot_post_lost == 1 && *cell == player && !moved[2 * 5 + 1]);
    *cell = NULL;
    p = table;
    memcpy(ship + PSLOT_POSTS, &p, 8);
    p = table + 2 * 8;
    memcpy(ship + PSLOT_POSTS + 8, &p, 8);
    pslot_post_enter(2, s);
    *(uint64_t *)(ship + 8) = 0;
    pslot_post_leave(2, s);
    assert(pslot_post_lost == 2 && *cell == player);
    *cell = NULL;
    *(uint64_t *)(ship + 8) = 0x22bce;
    pslot_post_enter(2, s);
    *cell = other;
    pslot_post_leave(2, s);
    assert(pslot_post_lost == 3 && *cell == other);
    *cell = NULL;
    assert(pslot_post_swaps == 4);
    test_pslot_answer(s, cell, other);
    {
        char row[1024];
        pslot_stage = pslot_stage ? pslot_stage : "off";
        assert(pslot_status(row, sizeof(row)) && strstr(row, " post=1:4:1:1:3:3"));
    }
    pslot_post_on = on;
    pslot_post_cell[2] = NULL;
    pslot_post_swaps = pslot_post_same = pslot_post_taken = pslot_post_unreadable = pslot_post_lost = 0;
    const int vector_was = pslot_vector_on;
    const LONG64 restored = pslot_vector_restored;
    s->vector[s->post] = NULL;
    pslot_vector_on = 0;
    pslot_seat_vector(s);
    assert(!s->vector[s->post] && pslot_vector_restored == restored);
    pslot_vector_on = 1;
    pslot_seat_vector(s);
    assert(s->vector[s->post] == ship && pslot_vector_restored == restored + 1);
    pslot_seat_vector(s);
    assert(pslot_vector_restored == restored + 1);
    char vector_row[4096];
    assert(pslot_status(vector_row, sizeof(vector_row)) && strstr(vector_row, " seat_vector=1:"));
    s->vector[s->post] = NULL;
    pslot_vector_on = vector_was;
    pslot_vector_restored = restored;
    printf("pilot slots post: entry, restoration and pilot answers PASS\n");
}
/* The HUD's flight control events (phud_*): X4's two dispatch functions and the UI listeners' typed handlers as far as
 * the module sees them. */
static unsigned test_phud_passed[2], test_phud_handled[2], test_phud_fallback_hits[2];
static int test_phud_fallback(unsigned which) {
    ++test_phud_fallback_hits[which ? 1 : 0];
    return 1;
}
static void test_phud_pass_started(void *e, void *l, void *s, double t) {
    (void)e;
    (void)l;
    (void)s;
    (void)t;
    ++test_phud_passed[1];
}
static void test_phud_pass_stopped(void *e, void *l, void *s, double t) {
    (void)e;
    (void)l;
    (void)s;
    (void)t;
    ++test_phud_passed[0];
}
static void test_phud_on_started(void *l, void *s, double t, void *ship) {
    (void)l;
    (void)s;
    (void)t;
    (void)ship;
    ++test_phud_handled[1];
}
static void test_phud_on_stopped(void *l, void *s, double t, void *ship) {
    (void)l;
    (void)s;
    (void)t;
    (void)ship;
    ++test_phud_handled[0];
}
/* One client refreshed its parked ship earlier than the other. Both must agree before the take.
 * The fake refresh copies a bank only after time advances and the read cursor changes. */
enum {
    TEST_SETTLE_NAV_BYTES = 0x100,
    TEST_SETTLE_SHIP_BYTES = 0x300,
    TEST_SETTLE_POSE = 0x60,
    TEST_SETTLE_SECOND_VIEW = PSLOT_VIEW_SLOTS + 0x80
};
static struct {
    double now;
    uint32_t bank;
    unsigned char vtable[8];
    float pose[2][4];
} test_settle;
static void test_settle_refresh(void *controller) {
    unsigned char *c = controller;
    double stamp;
    uint32_t cursor;
    memcpy(&stamp, c + PSLOT_NAV_STAMP, 8);
    memcpy(&cursor, c + PSLOT_NAV_CURSOR, 4);
    if (!(test_settle.now > stamp) || cursor == test_settle.bank) {
        return;
    }
    memcpy(c + PSLOT_NAV_STAMP, &test_settle.now, 8);
    memcpy(c + PSLOT_NAV_CURSOR, &test_settle.bank, 4);
    memcpy(c + TEST_SETTLE_POSE, test_settle.pose[test_settle.bank], sizeof(test_settle.pose[0]));
}
static void test_settle_controller(unsigned char *c, double stamp, uint32_t cursor) {
    memset(c, 0, TEST_SETTLE_NAV_BYTES);
    const unsigned char *vt = test_settle.vtable;
    memcpy(c, &vt, 8);
    memcpy(c + PSLOT_NAV_STAMP, &stamp, 8);
    memcpy(c + PSLOT_NAV_CURSOR, &cursor, 4);
    memcpy(c + TEST_SETTLE_POSE, test_settle.pose[cursor & 1u], sizeof(test_settle.pose[0]));
}
/* A missing player stops the take. Check that both views and the independent live-pose option
 * are restored on failure, with initial seat settling enabled and disabled. */
static void test_settle_failed_take(unsigned k, unsigned char *ship_a, unsigned char *nav_a,
                                    unsigned char *nav_b) {
    unsigned char *views[2] = {nav_a, nav_b};
    memcpy(ship_a + PSLOT_VIEW_SLOTS, &views[0], 8);
    memcpy(ship_a + TEST_SETTLE_SECOND_VIEW, &views[1], 8);
    memcpy(ship_a + PSLOT_NAV_CONTROLLER, &nav_a, 8);
    test_settle_controller(nav_a, 99.95, 0);
    test_settle.now = 102.0;
    test_settle.bank = 1;
    unsigned char *player = pslots[k].player;
    pslots[k].player = NULL;
    const int failed = pslot_failed;
    const char *why = pslot_why, *stage = pslot_stage;
    const LONG64 seats = pslot_seat_live_seats, cleared = pslot_seat_live_cleared, done = pslot_settled,
                 missed = pslot_settle_left;
    pilot_slots[k - 1].object = ship_a;
    for (int on = 1; on >= 0; on--) {
        pslot_seat_settle = on;
        const int live_was = pslot_seat_live_pose;
        assert(!pslot_seat_start(k) && pslot_seat_live_pose == live_was);
        unsigned char *v0 = NULL, *v1 = NULL;
        memcpy(&v0, ship_a + PSLOT_VIEW_SLOTS, 8);
        memcpy(&v1, ship_a + TEST_SETTLE_SECOND_VIEW, 8);
        assert(v0 == views[0] && v1 == views[1]);
        pslot_failed = failed;
        pslot_why = why;
        pslot_stage = stage;
    }
    assert(pslot_seat_live_seats == seats + 1 && pslot_seat_live_cleared == cleared + 2 &&
           pslot_settled == done + 1 && pslot_settle_left == missed);
    double seated_stamp;
    memcpy(&seated_stamp, nav_a + PSLOT_NAV_STAMP, 8);
    assert(seated_stamp == 102.0);
    pslots[k].player = player;
    memset(ship_a + PSLOT_VIEW_SLOTS, 0, 8);
    memset(ship_a + TEST_SETTLE_SECOND_VIEW, 0, 8);
}
static void test_settle_slot(unsigned k) {
    /* A read bank 1 at 99.98. B still has bank 0 from 99.95. Both take at 100. */
    unsigned char ship_a[TEST_SETTLE_SHIP_BYTES], ship_b[TEST_SETTLE_SHIP_BYTES];
    unsigned char nav_a[TEST_SETTLE_NAV_BYTES], nav_b[TEST_SETTLE_NAV_BYTES];
    memset(ship_a, 0, sizeof(ship_a));
    memset(ship_b, 0, sizeof(ship_b));
    unsigned char *pa = nav_a, *pb = nav_b;
    memcpy(ship_a + PSLOT_NAV_CONTROLLER, &pa, 8);
    memcpy(ship_b + PSLOT_NAV_CONTROLLER, &pb, 8);
    test_settle_controller(nav_a, 99.98, 1);
    test_settle_controller(nav_b, 99.95, 0);
    assert(memcmp(nav_a, nav_b, sizeof(nav_a)));
    test_settle.now = 100.0;
    test_settle.bank = 1;
    pslot_seat_settle = 1;
    const LONG64 settled = pslot_settled, restamped = pslot_settle_restamped, left = pslot_settle_left;
    pilot_slots[k - 1].object = ship_a;
    pslot_nav_settle(k);
    pilot_slots[k - 1].object = ship_b;
    pslot_nav_settle(k);
    assert(!memcmp(nav_a, nav_b, sizeof(nav_a))); /* stamp, cursor and pose the same */
    double stamp;
    memcpy(&stamp, nav_a + PSLOT_NAV_STAMP, 8);
    assert(stamp == 100.0);
    assert(pslot_settled == settled + 2 && pslot_settle_restamped == restamped + 1 &&
           pslot_settle_left == left);
    /* A player's controller (another vtable) and a missing controller are left alone. */
    unsigned char other[TEST_SETTLE_NAV_BYTES];
    memcpy(other, nav_a, sizeof(other));
    const unsigned char *vt = other;
    memcpy(other, &vt, 8);
    unsigned char *po = other;
    memcpy(ship_a + PSLOT_NAV_CONTROLLER, &po, 8);
    unsigned char before[TEST_SETTLE_NAV_BYTES];
    memcpy(before, other, sizeof(before));
    pilot_slots[k - 1].object = ship_a;
    test_settle.now = 101.0;
    pslot_nav_settle(k);
    assert(!memcmp(before, other, sizeof(before)) && pslot_settle_left == left + 1);
    memset(ship_a + PSLOT_NAV_CONTROLLER, 0, 8);
    pslot_nav_settle(k);
    assert(pslot_settle_left == left + 2);
    /* Off: nothing touched. */
    pslot_seat_settle = 0;
    memcpy(ship_b + PSLOT_NAV_CONTROLLER, &pb, 8);
    test_settle_controller(nav_b, 99.95, 0);
    memcpy(before, nav_b, sizeof(before));
    pilot_slots[k - 1].object = ship_b;
    pslot_nav_settle(k);
    assert(!memcmp(before, nav_b, sizeof(before)));
    test_settle_failed_take(k, ship_a, nav_a, nav_b);
    pilot_slots[k - 1].object = NULL;
}
static void test_pslot_seat_settle(void) {
    static const unsigned slots[] = {2, 3, 8};
    unsigned char *saved_objects[PILOT_SLOTS];
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        saved_objects[i] = pilot_slots[i].object;
    }
    const int saved_on = pslot_seat_settle;
    pslot_nav_refresh_test = test_settle_refresh;
    pslot_nav_time_test = &test_settle.now;
    pslot_nav_bank_test = &test_settle.bank;
    pslot_nav_vtable_test = test_settle.vtable;
    for (unsigned b = 0; b < 2; b++) {
        for (unsigned j = 0; j < 4; j++) {
            test_settle.pose[b][j] = (float)(b * 10 + j) + 0.25f;
        }
    }
    for (unsigned i = 0; i < sizeof(slots) / sizeof(*slots); i++) {
        test_settle_slot(slots[i]);
    }
    /* The core's edges: no bank past 1, a time that is no number, a refresh that does not make it current. */
    unsigned char c[TEST_SETTLE_NAV_BYTES];
    test_settle_controller(c, 5.0, 0);
    assert(!pslot_nav_settle_at(c, 6.0, 2, test_settle_refresh) &&
           !pslot_nav_settle_at(c, NAN, 1, test_settle_refresh));
    test_settle.now = 4.0;
    test_settle.bank = 1;
    assert(!pslot_nav_settle_at(c, 4.0, 1, test_settle_refresh)); /* time not past the stamp */
    test_settle.now = 6.0;
    assert(pslot_nav_settle_at(c, 6.0, 1, test_settle_refresh) == 1);
    assert(pslot_nav_settle_at(c, 6.0, 1, test_settle_refresh) == 1); /* current, same stamp */
    pslot_nav_refresh_test = NULL;
    pslot_nav_time_test = NULL;
    pslot_nav_bank_test = NULL;
    pslot_nav_vtable_test = NULL;
    pslot_seat_settle = saved_on;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_slots[i].object = saved_objects[i];
    }
    puts("pilot slots: the start seat settles a parked slot ship's navigation state "
         "(slots 2, 3, 8: a reader's earlier refresh "
         "and none give the same stamp, cursor and pose before the take) PASS");
}
/* A mine's pilot test (mine_pilot/mine_pilot.h): X4's answer, or yes for a ship whose slot 2..N sits at its
 * controls. X4's test and slot 2's seat are stand-ins: X4 sees a pilot only in test_pmine_ships(0); slot 2
 * sits in test_pmine_ships(1). */
static unsigned char *test_pmine_ships(unsigned i) {
    _Alignas(16) static unsigned char ships[3][64];
    return ships[i];
}
static char test_pmine_x4(x4_ship ship) {
    return x4_ship_pointer(ship) == test_pmine_ships(0);
}
static char test_pmine_ask(unsigned i) {
    return pmine_has_pilot(x4_ship_from_pointer(i < 3 ? test_pmine_ships(i) : NULL), x4_mine_none());
}
static void test_pilot_slots_mine(void) {
    static unsigned char controller[64];
    pmine_state *m = pmine();
    const LONG64 asked = m->asked, seated = m->seated;
    m->test = test_pmine_x4;
    m->fof_test = 1;
    m->slot_test = 1;
    m->test_ship = test_pmine_ships(1);
    m->test_controller = controller;
    /* player 1's ship (X4 sees its pilot): X4's; an empty ship: none; slot 2 at its controls: a pilot */
    assert(test_pmine_ask(0) == 1);
    assert(test_pmine_ask(2) == 0);
    assert(test_pmine_ask(1) == 1);
    assert(test_pmine_ask(3) == 0);
    /* a friend-or-foe mine (or one whose defaults are unreadable): X4's answer */
    m->fof_test = 2;
    assert(test_pmine_ask(1) == 0);
    assert(test_pmine_ask(0) == 1);
    m->fof_test = 0;
    assert(test_pmine_ask(1) == 0);
    m->fof_test = 1;
    /* slot 2 on foot or out of its seat (no controller): X4's answer */
    m->test_controller = NULL;
    assert(test_pmine_ask(1) == 0);
    assert(test_pmine_ask(0) == 1);
    assert(m->asked - asked == 9 && m->seated - seated == 1);
    {
        char row[256] = "PILOT_SLOTS";
        const int n = pmine_status(row, sizeof(row), (int)strlen(row));
        assert(n > 11 && strstr(row, " mine=0:") && strstr(row, " mine_why="));
        assert(pmine_status(row, 12, (int)strlen(row)) == n);
    }
    m->test = NULL;
    m->fof_test = 0;
    m->slot_test = 0;
    m->test_ship = NULL;
}

/* Deterministic U::Ship::ShouldCockpitBeActive hook (cockpit_active.h / cockpit_active.rs):
 * activates Xenon PE/P/SE/B holographic cockpits for seated or walking (trigger_inside) slots 2..N on all
 * clients alike, while delegating to X4's original answer otherwise. */
static unsigned char test_pcockpit_orig_ret;
static int test_pcockpit_orig_calls;
static unsigned char test_pcockpit_orig(void *ship) {
    (void)ship;
    ++test_pcockpit_orig_calls;
    return test_pcockpit_orig_ret;
}
static unsigned char *test_pcockpit_fpc_val, *test_pcockpit_floor_comp, *test_pcockpit_ship_of_val;
static uint64_t test_pcockpit_floor_id_expect;
static unsigned char *test_pcockpit_fpc(unsigned k) {
    return k == 2u ? test_pcockpit_fpc_val : NULL;
}
static unsigned char *test_pcockpit_find(uint64_t id) {
    return id && id == test_pcockpit_floor_id_expect ? test_pcockpit_floor_comp : NULL;
}
static unsigned char *test_pcockpit_ship_of(unsigned char *comp) {
    return comp == test_pcockpit_floor_comp ? test_pcockpit_ship_of_val : NULL;
}
static void test_pilot_slots_cockpit(void) {
    static unsigned char pe_ship[64], other_ship[64], carrier[64], cockpit_room[64];
    static unsigned char fpc[PSLOT_COCKPIT_FLOOR_PART + 16], part[PSLOT_COCKPIT_PART_FLAGS + 16];
    const int saved_armed = pslot_armed;
    const pslot_slot saved_s2 = pslots[2], saved_s3 = pslots[3];
    const pslot_cockpit_fn saved_orig = pslot_cockpit_original;
    const pslot_cockpit_fpc_fn saved_fpc = pslot_cockpit_fpc_test;
    const pslot_cockpit_find_fn saved_find = pslot_cockpit_find_test;
    const pslot_cockpit_ship_of_fn saved_ship_of = pslot_cockpit_ship_of_test;
    const LONG64 asked0 = pslot_cockpit_asked, seated0 = pslot_cockpit_seated,
                 walking0 = pslot_cockpit_walking;

    memset(&pslots[2], 0, sizeof(pslots[2]));
    memset(&pslots[3], 0, sizeof(pslots[3]));
    memset(fpc, 0, sizeof(fpc));
    memset(part, 0, sizeof(part));
    pslot_cockpit_original = test_pcockpit_orig;
    pslot_cockpit_fpc_test = test_pcockpit_fpc;
    pslot_cockpit_find_test = test_pcockpit_find;
    pslot_cockpit_ship_of_test = test_pcockpit_ship_of;

    /* Original returns 1: passes through immediately without flipping */
    pslot_armed = 1;
    test_pcockpit_orig_ret = 1;
    test_pcockpit_orig_calls = 0;
    assert(pslot_cockpit_active(pe_ship) == 1 && test_pcockpit_orig_calls == 1);
    assert(pslot_cockpit_seated == seated0 && pslot_cockpit_walking == walking0);

    /* Unarmed: delegates to original (0) even when slot 2 is seated */
    test_pcockpit_orig_ret = 0;
    pslot_armed = 0;
    pslots[2].seated = 1;
    pslots[2].ship = pe_ship;
    assert(pslot_cockpit_active(pe_ship) == 0);

    /* Armed, slot 2 seated in pe_ship (undocked or docked): activates pe_ship, not other_ship */
    pslot_armed = 1;
    assert(pslot_cockpit_active(pe_ship) == 1);
    assert(pslot_cockpit_active(other_ship) == 0);
    pslots[2].docked = 1;
    assert(pslot_cockpit_active(pe_ship) == 1);
    assert(pslot_cockpit_seated == seated0 + 2);

    /* Seated at a secondary post aboard carrier: activates carrier, not pe_ship */
    pslots[2].aboard = carrier;
    assert(pslot_cockpit_active(carrier) == 1);
    assert(pslot_cockpit_active(pe_ship) == 0);
    assert(pslot_cockpit_seated == seated0 + 3);

    /* Walking slot 2: requires trigger_inside flag and ShipOf(floor_comp) == ship */
    pslots[2].aboard = NULL;
    pslots[2].walking = 1;
    test_pcockpit_fpc_val = fpc;
    test_pcockpit_floor_id_expect = 0x1234ULL;
    {
        unsigned char *part_ptr = part;
        const uint64_t fid = 0x1234ULL, inside = PSLOT_COCKPIT_TRIGGER_INSIDE, outside = 0x10ULL;
        memcpy(fpc + PSLOT_COCKPIT_FLOOR_ID, &fid, 8);
        memcpy(fpc + PSLOT_COCKPIT_FLOOR_PART, &part_ptr, 8);
        memcpy(part + PSLOT_COCKPIT_PART_FLAGS, &inside, 8);
        /* Direct floor_comp == pe_ship */
        test_pcockpit_floor_comp = pe_ship;
        test_pcockpit_ship_of_val = NULL;
        assert(pslot_cockpit_active(pe_ship) == 1);
        /* Floor is cockpit_room whose ShipOf(cockpit_room) == pe_ship */
        test_pcockpit_floor_comp = cockpit_room;
        test_pcockpit_ship_of_val = pe_ship;
        assert(pslot_cockpit_active(pe_ship) == 1);
        assert(pslot_cockpit_active(other_ship) == 0);
        assert(pslot_cockpit_walking == walking0 + 2);
        /* Without trigger_inside bit: does not activate */
        memcpy(part + PSLOT_COCKPIT_PART_FLAGS, &outside, 8);
        assert(pslot_cockpit_active(pe_ship) == 0);
    }
    assert(pslot_cockpit_active(NULL) == 0);
    assert(pslot_cockpit_asked > asked0);

    pslot_armed = saved_armed;
    pslots[2] = saved_s2;
    pslots[3] = saved_s3;
    pslot_cockpit_original = saved_orig;
    pslot_cockpit_fpc_test = saved_fpc;
    pslot_cockpit_find_test = saved_find;
    pslot_cockpit_ship_of_test = saved_ship_of;
    puts("pilot slots cockpit: ShouldCockpitBeActive deterministic for seated/walking slots 2..N PASS");
}

static int test_pres_cockpit_orig_calls;
static unsigned char test_pres_cockpit_orig_ret;
static unsigned char test_pres_cockpit_orig_stub(void *ship, void *camera) {
    (void)ship;
    (void)camera;
    ++test_pres_cockpit_orig_calls;
    return test_pres_cockpit_orig_ret;
}
static unsigned char *test_pres_cockpit_floor_comp_val, *test_pres_cockpit_fpc_val;
static unsigned char *test_pres_cockpit_resolve_stub(const uint64_t *id) {
    return (id && *id == 0x5555ULL) ? test_pres_cockpit_floor_comp_val : NULL;
}
static unsigned char *test_pres_cockpit_fpc_stub(unsigned k) {
    return k == 2u ? test_pres_cockpit_fpc_val : NULL;
}
static unsigned char test_pres_cockpit_is_ship_yes(void *c, int cls) {
    (void)c;
    return cls == PRES_SHIP_CLASS_ID ? 1 : 0;
}
static unsigned char test_pres_cockpit_is_ship_no(void *c, int cls) {
    (void)c;
    (void)cls;
    return 0;
}
static void test_pres_ship_cockpit(void) {
    unsigned char *saved_base = pnat_base;
    const unsigned saved_slot = pres_slot;
    const LONG saved_open = InterlockedCompareExchange(&pres_open, 0, 0);
    const DWORD saved_thread = ui_thread;
    const pslot_slot saved_s2 = pslots[2];
    static unsigned char *region;
    if (!region) {
        region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    }
    assert(region);
    pnat_base = region;
    ui_thread = GetCurrentThreadId();

    /* Populate all 7 ship vtables slot 836 with X4B(region, 0x7d4d40). */
    void *const orig = (void *)X4B(region, PRES_SHIP_HIDE_EXTERIOR_FN);
    for (unsigned i = 0; i < PRES_SHIP_VTABLE_COUNT; i++) {
        void **slot = (void **)(X4B(region, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        *slot = orig;
    }
    assert(pres_cockpit_install() && pres_cockpit_installed_mask == ((1u << PRES_SHIP_VTABLE_COUNT) - 1u) &&
           pres_cockpit_intact());
    for (unsigned i = 0; i < PRES_SHIP_VTABLE_COUNT; i++) {
        void **slot = (void **)(X4B(region, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        assert(*slot == (void *)pres_ship_hide_exterior);
    }

    /* Setup universe, main camera, Xenon ship (trigger_inside), plain ship (no trigger_inside). */
    static unsigned char uni[0x400], cam[0x900], other_cam[0x100], xenon_ship[0x200], plain_ship[0x200];
    static unsigned char xenon_macro[0x100], plain_macro[0x100], plain_tmpl[0x200], conn_in[0x120], conn_out[0x120];
    static unsigned char p1_obj[0x200], room_obj[0x200], fpc_obj[0x400], part_in[0x120], part_out[0x120];
    static void *vt_ship[0x250], *vt_room[0x250];
    memset(uni, 0, sizeof(uni));
    memset(cam, 0, sizeof(cam));
    memset(xenon_ship, 0, sizeof(xenon_ship));
    memset(plain_ship, 0, sizeof(plain_ship));
    memset(xenon_macro, 0, sizeof(xenon_macro));
    memset(plain_macro, 0, sizeof(plain_macro));
    memset(plain_tmpl, 0, sizeof(plain_tmpl));
    memset(conn_in, 0, sizeof(conn_in));
    memset(conn_out, 0, sizeof(conn_out));
    memset(p1_obj, 0, sizeof(p1_obj));
    memset(room_obj, 0, sizeof(room_obj));
    memset(fpc_obj, 0, sizeof(fpc_obj));
    memset(part_in, 0, sizeof(part_in));
    memset(part_out, 0, sizeof(part_out));
    vt_ship[PRES_SHIP_IS_A_SLOT] = (void *)test_pres_cockpit_is_ship_yes;
    vt_room[PRES_SHIP_IS_A_SLOT] = (void *)test_pres_cockpit_is_ship_no;
    *(void **)xenon_ship = vt_ship;
    *(void **)plain_ship = vt_ship;
    *(void **)room_obj = vt_room;
    *(void **)p1_obj = vt_room;
    *(void **)(room_obj + PRES_PARENT) = xenon_ship;
    *(void **)(p1_obj + PRES_PARENT) = room_obj;
    *(void **)(uni + PRES_CAMERA) = cam;
    *(void **)(uni + VPS_SINGLETON) = p1_obj;
    *(void **)(X4B(region, VPL_UNIVERSE)) = uni;

    /* Connections: xenon_ship has trigger_inside via macro+0xc8; plain_ship has only non-inside via tmpl+0x1b8. */
    *(uint64_t *)(conn_in + PRES_SHIP_CONN_FLAGS) = PRES_SHIP_TRIGGER_INSIDE_BIT;
    void *xenon_conns[2] = {conn_out, conn_in};
    uintptr_t xenon_vec[2] = {(uintptr_t)xenon_conns, (uintptr_t)(xenon_conns + 2)};
    *(void **)(xenon_macro + PRES_SHIP_MACRO_CONNS) = xenon_vec;
    *(void **)(xenon_ship + PRES_SHIP_MACRO) = xenon_macro;

    void *plain_conns[1] = {conn_out};
    uintptr_t plain_vec[2] = {(uintptr_t)plain_conns, (uintptr_t)(plain_conns + 1)};
    *(void **)(plain_tmpl + PRES_SHIP_TMPL_CONNS) = plain_vec;
    *(void **)(plain_macro + PRES_SHIP_MACRO_TMPL) = plain_tmpl;
    *(void **)(plain_ship + PRES_SHIP_MACRO) = plain_macro;

    pres_cockpit_original = test_pres_cockpit_orig_stub;
    pres_cockpit_resolve_test = test_pres_cockpit_resolve_stub;
    pres_cockpit_fpc_test = test_pres_cockpit_fpc_stub;
    test_pres_cockpit_orig_calls = 0;
    test_pres_cockpit_orig_ret = 1;

    /* Outside pres_open: forwards directly to original. */
    pres_slot = 2;
    InterlockedExchange(&pres_open, 0);
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 1 && test_pres_cockpit_orig_calls == 1);

    /* Inside pres_open on Client 2, seated in Xenon ship, cockpit mode (mode == 0). */
    memset(&pslots[2], 0, sizeof(pslots[2]));
    pslots[2].seated = 1;
    pslots[2].walking = 0;
    pslots[2].ship = xenon_ship;
    InterlockedExchange(&pres_open, 1);
    *(int *)(cam + PRES_MODE) = 0;
    assert(pres_ship_hide_exterior(xenon_ship, NULL) == 1);
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 1); /* cached hit */
    assert(pres_ship_hide_exterior(xenon_ship, other_cam) == 0); /* foreign camera */
    assert(pres_ship_hide_exterior(plain_ship, cam) == 0); /* different ship */
    *(int *)(cam + PRES_MODE) = 1;
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 0); /* external camera mode */
    *(int *)(cam + PRES_MODE) = 0;

    /* Seated in plain ship without trigger_inside -> returns 0. */
    pslots[2].ship = plain_ship;
    assert(pres_ship_hide_exterior(plain_ship, cam) == 0);
    /* Add trigger_inside on template connection after invalidating cache -> returns 1. */
    *(uint64_t *)(conn_out + PRES_SHIP_CONN_FLAGS) = PRES_SHIP_TRIGGER_INSIDE_BIT;
    pres_cockpit_cached_ship = NULL;
    assert(pres_ship_hide_exterior(plain_ship, cam) == 1);

    /* Walking inside xenon_ship: checks Slot 2's walking FPC floor_id + floor_part bit 32 + GetShip match. */
    pslots[2].walking = 1;
    pslots[2].ship = xenon_ship;
    *(uint64_t *)(part_in + PRES_SHIP_PART_FLAGS) = PRES_SHIP_TRIGGER_INSIDE_BIT;
    *(uint64_t *)(fpc_obj + PRES_SHIP_FPC_FLOOR_ID) = 0x5555ULL;
    *(void **)(fpc_obj + PRES_SHIP_FPC_FLOOR_PART) = part_in;
    test_pres_cockpit_fpc_val = fpc_obj;
    test_pres_cockpit_floor_comp_val = room_obj;
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 1);
    assert(pres_ship_hide_exterior(plain_ship, cam) == 0);
    *(void **)(fpc_obj + PRES_SHIP_FPC_FLOOR_PART) = part_out;
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 0);
    *(void **)(fpc_obj + PRES_SHIP_FPC_FLOOR_PART) = part_in;
    test_pres_cockpit_floor_comp_val = plain_ship;
    assert(pres_ship_hide_exterior(xenon_ship, cam) == 0);

    /* Clean restore of all 7 ship vtables. */
    pres_cockpit_original = (pres_ship_hide_fn)orig;
    pres_cockpit_uninstall();
    assert(!pres_cockpit_installed_mask && !pres_cockpit_cached_ship);
    for (unsigned i = 0; i < PRES_SHIP_VTABLE_COUNT; i++) {
        void **slot = (void **)(X4B(region, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        assert(*slot == orig);
    }
    pres_cockpit_resolve_test = NULL;
    pres_cockpit_fpc_test = NULL;
    pres_cockpit_original = NULL;
    pslots[2] = saved_s2;
    InterlockedExchange(&pres_open, saved_open);
    pres_slot = saved_slot;
    ui_thread = saved_thread;
    pnat_base = saved_base;
}

static void test_pilot_slots(void) {
    test_pres_ship_cockpit();
    test_pslot_seat_settle();
    pstk_focus_forced = 1;
    unsigned char *saved_image_base = pnat_base;
    pnat_fns saved_fns = pnat_fn;
    pstk_fns saved_pstk = pstk_fn;
    pslot_fns saved_slots = pslot_fn;
    uint64_t saved_issued = stats.issued;
    unsigned saved_slot = stats.slot;
    DWORD saved_ui_thread = ui_thread;
    const void *saved_ptrs[PSTK_HANDLERS];
    memcpy(saved_ptrs, pstk_handler_ptrs, sizeof(saved_ptrs));
    vps_create_fn saved_create = vps_create;
    uint64_t *(*saved_rng)(void) = vps_rng_word;
    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    ui_thread = GetCurrentThreadId();
    test_pslot_reset();
    /* The stock environment of test_pilot_stock: input object, multimaps, patches, aim slot, view sites. */
    pnat_fn = (pnat_fns){test_pnat_refresh,    test_pslot_controller_of, test_pnat_option,
                         test_pnat_steer_mode, test_pnat_steer_direct,   test_pnat_steer_reset,
                         test_pnat_throttle,   test_pnat_match_reset,    test_pnat_state,
                         test_pnat_range,      test_pnat_space_original, test_pstk_cursor_original,
                         test_pnat_time};
    pstk_fn = (pstk_fns){test_pstk_handoff, test_pstk_release,   test_pstk_started,      test_pstk_stopped,
                         test_pstk_curve,   test_pstk_authority, test_pstk_aim_original, test_pstk_transform,
                         test_pstk_ship,    test_pstk_ray,       test_pstk_zone_of};
    {
        void *aim = (void *)test_pstk_aim_original;
        memcpy(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT, &aim, 8);
    }
    pview_fns saved_view = pview_fn;
    pview_fn = (pview_fns){test_pview_fov, test_pview_floating, test_pview_portable};
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        memcpy(region + pview_sites[i].rva, pview_sites[i].original, pview_sites[i].length);
    }
    pstk_handler_ptrs[0] = (void *)test_pstk_action;
    pstk_handler_ptrs[1] = (void *)test_pstk_state;
    pstk_handler_ptrs[2] = (void *)test_pstk_range;
    pstk_handler_ptrs[3] = (void *)test_pstk_action;
    pstk_handler_ptrs[4] = (void *)test_pstk_state;
    unsigned char *input = test_pnat_input, *controller = test_pnat_controller, *map = input + 0x63e0,
                  *p1 = test_pnat_player, *p2 = test_pslot_p2;
    memset(test_pnat_input, 0, sizeof(test_pnat_input));
    memset(test_pnat_universe, 0, sizeof(test_pnat_universe));
    void *p = input;
    memcpy(region + PNAT_INPUT, &p, 8);
    p = test_pnat_universe;
    memcpy(region + PNAT_UNIVERSE, &p, 8);
    memcpy(region + PNAT_OPTIONS, &p, 8);
    memcpy(test_pnat_universe + VPS_SINGLETON, &p1, 8);
    static unsigned char config[0x300];
    memset(config, 0, sizeof(config));
    p = config;
    memcpy(region + PNAT_CONFIG, &p, 8);
    test_pnat_vtable[49] = (void *)test_pnat_assist;
    p = test_pnat_vtable;
    memcpy(controller, &p, 8);
    p = test_pnat_ship;
    memcpy(controller + 0x28, &p, 8);
    test_pnat_ship[0xd1] = 1;
    test_pnat_cursor_vtable[1] = (void *)test_pnat_cursor_slot1;
    test_pnat_cursor_vtable[2] = (void *)test_pnat_cursor_slot2;
    p = test_pnat_cursor_vtable;
    memcpy(test_pnat_cursor_object, &p, 8);
    p = test_pnat_cursor_object;
    memcpy(input + 0x8fe0, &p, 8);
    test_pnat_vector[0] = (void *)test_pnat_handler_action;
    test_pnat_vector[1] = region + PNAT_SPACE_RVA;
    test_pnat_vector[2] = (void *)test_pnat_handler_state;
    p = test_pnat_vector;
    memcpy(input + 0x10, &p, 8);
    p = test_pnat_vector + 3;
    memcpy(input + 0x18, &p, 8);
    for (unsigned i = 0; i < 3; i++) {
        p = region + pnat_vf_originals[i];
        memcpy(region + PNAT_VTABLE + 8 * pnat_vf_slots[i], &p, 8);
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        test_pnat_bytes(pnat_patches[i].rva, pnat_patches[i].expected);
    }
    for (unsigned kind = 0; kind < 3; kind++) {
        pnat_node *h = (pnat_node *)(map + 0x40 * kind);
        memset(h, 0, 0x40);
        h->parent = h;
    }
    test_pnat_node_count = 0;
    test_pnat_insert(map, 0x12f, (void *)test_pstk_action);
    test_pnat_insert(map + 0x40, 0xd, (void *)test_pstk_state);
    {
        void *camera = test_pview_camera;
        memset(test_pview_camera, 0, sizeof(test_pview_camera));
        memcpy(test_pnat_universe + 0x3d0, &camera, 8);
    }
    test_pview_floating_value = 0;
    memset(p1 + 0x6c60, 0, 0x40);
    *(uint64_t *)(p1 + 0x6dd0) = 0;
    /* Slot fixtures: the canonical player (seated pilot, assist on), the factory, slot 2's ship with its
     * Agent's controller and cockpit room, the PlayerController vtable, the pilot post, the call site. */
    {
        uintptr_t vt = (uintptr_t)(region + VPS_PLAYER_VTABLE);
        void *m = test_pslot_macro, *r = test_pslot_render, *post = test_pslot_post;
        memset(test_pslot_macro, 0, sizeof(test_pslot_macro));
        *(int *)(test_pslot_macro + 0x44) = VPS_PLAYER_CLASS;
        memcpy(p1, &vt, 8);
        memcpy(p1 + 0x60, &m, 8);
        *(int *)(p1 + 0x40) = 3;
        memset(p1 + 0x6aac, 0, 12);
        p1[0x6aac] = 1;
        *(int *)(p1 + 0x6ab8) = 0x77;
        memset(region + VPS_EMPTY_STRING, 0, 32);
        memcpy(region + VPS_RENDER_FLAG, &r, 8);
        region[VPS_CONTEXT_FLAG] = 1;
        region[VPL_REENTRY] = 0;
        *(int64_t *)(test_pslot_post + 0x1b0) = 2;
        memcpy(region + PSLOT_POST, &post, 8);
        *(int *)(region + PSLOT_PILOT_POSITION) = 0x77;
        memcpy(region + PSLOT_CALL_SITE, pslot_call_bytes, 5);
        test_pslot_rng = 0x99;
        vps_create = test_pslot_factory;
        vps_rng_word = test_pslot_rng_word;
    }
    {
        void *svt = test_pslot_ship_vt, *rvt = test_pslot_room_vt, *avt = test_pslot_agent_vt,
             *room = test_pslot_room, *agent = test_pslot_agent2;
        memset(test_pslot_ship2, 0, sizeof(test_pslot_ship2));
        memcpy(test_pslot_ship2, &svt, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        test_pslot_ship2[0xd1] = 1;
        test_pslot_ship_vt[PSLOT_TAKE] = (void *)test_pslot_take;
        test_pslot_ship_vt[PSLOT_RELEASE] = (void *)test_pslot_release;
        memcpy(test_pslot_room, &rvt, 8);
        test_pslot_room_vt[PSLOT_IS_CLASS] = (void *)test_pslot_room_is;
        memcpy(test_pslot_agent2, &avt, 8);
        test_pslot_agent_vt[3] = (void *)test_pslot_agent_is;
        test_pslot_agent_vt[20] = (void *)test_pslot_agent_next;
        void **cvt = (void **)(region + PSLOT_VTABLE);
        cvt[-1] = (void *)0xc01;
        for (unsigned i = 0; i < PSLOT_VT_SLOTS; i++) {
            cvt[i] = (void *)test_pslot_c_other;
        }
        cvt[3] = (void *)test_pslot_c_is;
        cvt[20] = (void *)test_pslot_c_next;
        cvt[49] = (void *)test_pslot_c_assist;
        cvt[50] = (void *)test_pslot_c_mode;
        cvt[13] = (void *)test_pslot_c_getter;
    }
    pslot_fn = (pslot_fns){test_pslot_update,
                           test_pslot_upkeep,
                           test_pslot_environment,
                           test_pslot_owner,
                           test_pslot_change,
                           test_pslot_take,
                           test_pslot_release,
                           {(void *)test_pslot_orig, (void *)test_pslot_orig, (void *)test_pslot_orig},
                           {(void *)test_pslot_agent, (void *)test_pslot_agent, (void *)test_pslot_agent},
                           {(void *)test_pslot_player, (void *)test_pslot_player, (void *)test_pslot_player}};
    /* Arming on client 2 (slot 2 captures its own input): slots 1 and 2. */
    pilot_armed = 1;
    pilot_suppress = 1;
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_slot_count = 2;
    pilot_delay = 3;
    pilot_start = 10;
    pilot_stop = 40;
    pilot_controls_owned = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pnat_installed = 0;
    pnat_restored = 1;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = test_pnat_ship;
    pilot_slots[0].player = 1;
    pilot_slots[1].resolved = 1;
    pilot_slots[1].object = test_pslot_ship2;
    pilot_slots[1].player = 0;
    pnat_armed = 0;
    pnat_mode = 0;
    stats.slot = 2;
    /* Client 2 captures exactly when slot 2 is a stock slot; every refusal names itself. */
    assert(!pnat_arm_stock_using(0, 3) && !strcmp(pstk_arm_why, "stock_slot_not_capturing"));
    assert(!pnat_arm_stock_using(1, 1) && !strcmp(pstk_arm_why, "capture_not_a_stock_slot"));
    vps_create = NULL;
    assert(!pnat_arm_stock_using(1, 3) && !strcmp(pstk_arm_why, "slots_factory"));
    vps_create = test_pslot_factory;
    pslot_fn.update = NULL;
    assert(!pnat_arm_stock_using(1, 3) && !strcmp(pstk_arm_why, "slots_fns"));
    pslot_fn.update = test_pslot_update;
    pilot_start = 5;
    assert(!pnat_arm_stock_using(1, 3) && !strcmp(pstk_arm_why, "slots_window"));
    pilot_start = 10; /* the player needs take-2 >= 1 */
    assert(pnat_arm_stock_using(1, 3) && pslot_armed && pslot_mask == 2 && pstk_slot_mask == 3 &&
           pstk_capture_slot == 2 && pilot_stock_slots == 3 && pstk_capturing &&
           !strcmp(pslot_stage, "armed"));
    assert(pnat_arm_stock_using(1, 3) && !pnat_arm_stock_using(1, 1));
    /* Presentation on client 2: needs the slots, the render split and X4's functions; every refusal named. */
    pres_fns saved_pres = pres_fn;
    /* The eye copies X4's table of a person's controller at the window start: one of our own here. What stood in
     * the pointer was left by a test before this one, whose made-up image is gone. */
    static void *test_pres_fpc_table[1 + PEYE_FPC_SLOTS];
    void **const saved_fpc_stock = peye_fpc_stock;
    peye_fpc_stock = &test_pres_fpc_table[1];
    pres_armed = 0;
    pres_active = 0;
    pres_ui_installed = 0;
    pres_refill_installed = 0;
    pres_failed = 0;
    pres_open = 0;
    pres_paused = 0;
    pres_scopes = pres_ui = pres_render = pres_local = pres_refills = pres_refused = pres_refused_player =
            pres_faults = pres_skipped = 0;
    pres_camera = NULL;
    pres_rng_moved = 0;
    pres_restored = 1;
    pres_anchor_moved = 0;
    pres_fault_detail[0] = 0;
    render_rng_installed = 0;
    pres_fn = (pres_fns){test_pres_ui,       test_pres_refill,     test_pres_ui_anchors,
                         test_pres_occupied, test_pres_controlled, test_pres_zone,
                         test_pres_ancestor, test_pres_pick,       test_pres_click};
    assert(!pres_arm_using(1) && !strcmp(pstk_arm_why, "present_without_render_split"));
    render_rng_installed = 1;
    pres_fn.zone = NULL;
    assert(!pres_arm_using(1) && !strcmp(pstk_arm_why, "present_functions"));
    pres_fn.zone = test_pres_zone;
    assert(pres_arm_using(1) && pres_slot == 2 && !strcmp(pres_stage, "armed") && !pres_active &&
           pres_hud == 1);
    assert(!pres_arm_using(0) && pres_arm_using(1)); /* armed: the same mode only */
    {
        unsigned char *anchor = test_pres_universe_anchor;
        memcpy(&test_pres_room1, p1 + PRES_PARENT, 8);
        test_pres_anchor_calls = 0;
        pres_anchor_moves = 0;
        memcpy(test_pres_universe_anchor + PRES_PARENT, &test_pres_room1, 8);
        unsigned char *universe = NULL;
        assert(read_local(region + VPL_UNIVERSE, &universe, 8) && universe);
        memcpy(universe + PRES_UI_ANCHOR, &anchor, 8);
    }
    {
        void *entry = (void *)test_pres_ui;
        memcpy(region + PRES_UI_ENTRY, &entry, 8);
        memcpy(region + PRES_REFILL_CALL, pres_refill_bytes, 5);
        memcpy(region + PRES_PICK_CALL, pres_pick_bytes, 5);
        *(int *)(test_pslot_room + PRES_ATTENTION) = 9;
        *(int *)(test_pslot_room + PRES_VIEW_ATTENTION + PRES_VIEW_STRIDE) = 8;
        test_pres_picks = 0;
        /* The canonical player's fixture stays as it is, its parent is what comes back. This thread reads bank 1. */
        *(int *)(region + PRES_VIEW_INDEX) = 1;
        *(int *)(region + PRES_MAIN_INDEX) = 1;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x176ad5;
        *(int *)(test_pslot_room + 0x40) = 5;
        test_pres_answer_ship = 0;
        test_pres_ui_calls = test_pres_refills = test_pres_renders = test_pres_local_calls = 0;
        test_pres_fault = test_pres_write = 0;
        memset(test_pres_self, 0, sizeof(test_pres_self));
        InitializeCriticalSection((CRITICAL_SECTION *)(test_pres_self + PRES_UI_LOCK));
    }
    test_pnat_insert(map, 0xa9, (void *)test_pres_local_action);
    /* Slot 2's pilot record is the stock section: no pilot capture on client 2, no pilot staging of slot 2. */
    {
        unsigned char rec[PILOT_RECORD_BYTES];
        const char *why = "";
        assert(!pilot_capture(1, rec, &why) && !strcmp(why, "stock_slot"));
    }
    uint32_t *counter = (uint32_t *)(region + PNAT_COUNTER);
    unsigned char *contexts = region + PNAT_CONTEXTS, *flight = region + PNAT_FLIGHT;
    *counter = 0;
    *contexts = 1;
    *flight = 0;
    /* take-2 (5): slot 2's player from the factory, the singleton back to slot 1's. */
    stats.issued = 5;
    assert(pnat_pass(5, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
    assert(!strcmp(pslot_stage, "constructed") && pslots[2].player == p2 && pslot_p1 == p1 &&
           test_pslot_singleton() == p1 && *(int *)(p1 + 0x40) == 3 && *(int *)(p2 + 0x40) == 1 &&
           test_pslot_rng == 0x99);
    /* take-1 (6): seated in slot 2's scope; the canonical block untouched, slot 2's store holds the bank reset. */
    region[0x2f4b750] = 0x11;
    region[0x2f4b7e0] = 0;
    *counter = 2;
    uint64_t canonical = pslot_hash();
    test_pslot_call_count = 0;
    stats.issued = 6;
    assert(pnat_pass(6, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
    pslot_slot *s2 = &pslots[2];
    assert(!strcmp(pslot_stage, "seated") && s2->seated && s2->controller == test_pslot_c2 &&
           s2->ship == test_pslot_ship2 && s2->room == test_pslot_room);
    assert(test_pslot_calls[0].what == 'T' && test_pslot_calls[0].singleton == p2 &&
           test_pslot_local_at_take[0] == 1 && test_pslot_local_at_take[1] == 1);
    /* P_k's seat holds from here to the release: upward pointers only. */
    assert(test_pslot_singleton() == p1 && *(void **)(p2 + 0x70) == (void *)test_pslot_room &&
           *(void **)(p2 + 0x308) == (void *)&s2->vector[0] &&
           *(void **)(p2 + 0x310) == (void *)&s2->vector[3] && s2->vector[2] == (void *)test_pslot_ship2);
    assert(region[0x2f4b750] == 0x11 && region[0x2f4b7e0] == 0 && *counter == 2 &&
           pslot_hash() == canonical && !pstk_scope_slot && !pslot_in_scope);
    assert(s2->store[test_pslot_store_offset(0x2f4b750)] == 0x5a &&
           s2->store[test_pslot_store_offset(0x2f4b7e0)] == 1 &&
           s2->store[test_pslot_store_offset(PNAT_CONTEXTS)] == 1 &&
           !s2->store[test_pslot_store_offset(0x2f4b720)]);
    assert(*(int *)(p2 + 0x6ab8) == 0x77 && p2[0x6aac] == 1 && s2->post == 2);
    *counter = 0;
    canonical = pslot_hash();
    /* C_k's own vtable: thunks, routes, scoped entries; the stock column object kept. */
    void **vt = *(void ***)test_pslot_c2;
    assert(vt == &s2->vt.slots[0] && vt[-1] == (void *)0xc01 && vt[33] == (void *)pslot_vf33 &&
           vt[34] == (void *)pslot_vf34 && vt[35] == (void *)pslot_vf35 && vt[36] == (void *)pslot_vf36 &&
           vt[6] == (void *)pslot_route6 && vt[7] == (void *)pslot_route7 &&
           vt[10] == (void *)pslot_route10 && vt[13] == pslot_thunks[13] &&
           pslot_getter_orig[13] == (void *)test_pslot_c_getter);
    /* Readers that identify a controller by its vtable see a PlayerController. */
    assert(pslot_canonical_vtable((uintptr_t)vt) == (uintptr_t)(region + PSLOT_VTABLE) &&
           pslot_canonical_vtable(0x1234) == 0x1234);
    assert(pslot_vtable_is_copy((uintptr_t)vt) && !pslot_vtable_is_copy((uintptr_t)(region + PSLOT_VTABLE)));
    /* Its predicate at the seat: no flight control, assist, no highway -> the Agent moves the ship. */
    assert(s2->authority == 1 && s2->vt.route[0] == (void *)test_pslot_agent);
    /* The call site: re-pointed to the near page, which jumps to pslot_update. */
    int32_t rel;
    memcpy(&rel, region + PSLOT_CALL_SITE + 1, 4);
    unsigned char *page = region + PSLOT_CALL_SITE + 5 + rel;
    void *jump = NULL;
    memcpy(&jump, page + 6, 8);
    assert(region[PSLOT_CALL_SITE] == 0xe8 && page == pslot_page && page[0] == 0xff && page[1] == 0x25 &&
           jump == (void *)pslot_update && pslot_hook_intact());
    /* Frame 6 through the page: the canonical update, then slot 2's in its scope. */
    void (*hooked)(void *, double) = (void (*)(void *, double))page;
    test_pslot_call_count = 0;
    hooked(controller, 100.0);
    assert(test_pslot_call_count == 2 && test_pslot_calls[0].what == 'U' &&
           test_pslot_calls[0].object == controller && test_pslot_calls[0].singleton == p1 &&
           test_pslot_calls[1].what == 'U' && test_pslot_calls[1].object == test_pslot_c2 &&
           test_pslot_calls[1].singleton == p2 && pslot_update_tick == 6 && s2->updates == 1 &&
           test_pslot_singleton() == p1 && pslot_hash() == canonical);
    /* The tree phase: upkeep and environment entries of C_2 run in its scope; 6/7/10 outside answer from
     * the snapshot (the Agent), inside from the original; other entries counted, then stock. */
    test_pslot_call_count = 0;
    test_pslot_inner_route = 1;
    ((void (*)(void *, double))vt[33])(test_pslot_c2, 100.0);
    test_pslot_inner_route = 0;
    ((void (*)(void *, void *, void *))vt[34])(test_pslot_c2, (void *)1, (void *)2);
    ((void (*)(void *, void *, void *, void *))vt[35])(test_pslot_c2, (void *)1, (void *)2, (void *)3);
    ((void (*)(void *, void *, void *, char))vt[36])(test_pslot_c2, (void *)1, (void *)2, 4);
    assert(test_pslot_calls[0].what == 'K' && test_pslot_calls[0].singleton == p2 &&
           test_pslot_calls[1].what == 'o' && test_pslot_calls[1].singleton == p2);
    assert(test_pslot_calls[2].what == 'E' && test_pslot_calls[2].singleton == p2 &&
           test_pslot_calls[3].what == 'O' && test_pslot_calls[4].what == 'G' &&
           test_pslot_calls[4].singleton == p2 && s2->upkeep == 1 && s2->environment == 2 && s2->owner == 1 &&
           test_pslot_singleton() == p1);
    /* Slot 22, a contact of C_2's ship (X4's contact pass, outside every scope): in slot 2's scope, where X4's player is P_2
     * (its ship's travel disrupt ends P_2's travel, not player 1's); in its own scope as it is; off the frame thread X4's
     * call as it is, counted. */
    {
        void *stock22 = pslot_getter_orig[22];
        const LONG64 scoped = pslot_contact_scoped, plain = pslot_contact_plain;
        pslot_getter_orig[22] = (void *)test_pslot_contact;
        test_pslot_call_count = 0;
        ((void (*)(void *, void *, void *))vt[22])(test_pslot_c2, (void *)5, (void *)6);
        assert(vt[22] == (void *)pslot_vf22 && test_pslot_call_count == 1 &&
               test_pslot_calls[0].what == 'C' && test_pslot_calls[0].object == test_pslot_c2 &&
               test_pslot_calls[0].singleton == p2 && pslot_contact_scoped == scoped + 1 &&
               pslot_contact_plain == plain && test_pslot_singleton() == p1 && !pstk_scope_slot &&
               pslot_hash() == canonical);
        assert(pslot_enter(2));
        ((void (*)(void *, void *, void *))vt[22])(test_pslot_c2, (void *)5, (void *)6);
        assert(pslot_leave(2));
        assert(test_pslot_call_count == 2 && test_pslot_calls[1].singleton == p2 &&
               pslot_contact_scoped == scoped + 1 && pslot_contact_plain == plain);
        const DWORD frame = ui_thread;
        const LONG64 refused = s2->refused;
        ui_thread = GetCurrentThreadId() + 1u;
        ((void (*)(void *, void *, void *))vt[22])(test_pslot_c2, (void *)5, (void *)6);
        ui_thread = frame;
        assert(test_pslot_call_count == 3 && test_pslot_calls[2].singleton == p1 &&
               pslot_contact_plain == plain + 1 && s2->refused == refused + 1 && !pslot_failed);
        s2->refused = refused;
        pslot_getter_orig[22] = stock22;
    }
    test_pslot_call_count = 0;
    test_pslot_route(test_pslot_c2, 6);
    test_pslot_route(test_pslot_c2, 7);
    test_pslot_route(test_pslot_c2, 10);
    assert(test_pslot_call_count == 3 && test_pslot_count('a') == 3 && pslot_route_hits[0] == 2 &&
           pslot_route_hits[1] == 1 && pslot_route_hits[2] == 1);
    assert(((int (*)(void *))vt[13])(test_pslot_c2) == 13 && pslot_getter_out[13] == 1 &&
           pslot_getter_in[49] >= 1 && !pslot_getter_out[49]);
    /* Rendering is counted apart from simulating; only simulating callers enter the table. */
    render_rng_in_slot = 1;
    assert(((int (*)(void *))vt[13])(test_pslot_c2) == 13 && pslot_getter_render[13] == 1 &&
           pslot_getter_out[13] == 1);
    render_rng_in_slot = 0;
    pslot_callers_drain();
    {
        char callers[256];
        assert(pslot_callers == 1 && pslot_caller_table[0].slot == 13 &&
               pslot_caller_table[0].rva == 0xffffffffu && pslot_caller_table[0].count == 1);
        assert(pslot_callers_text(callers, sizeof(callers)) &&
               !strcmp(callers, "callers=1 dropped=0 13:ffffffff:1"));
    }
    /* Slots 49, 50, 14, 23 outside the scope: slot 2's answers at its last scope exit, not the live globals or a later change. */
    region[0x2f4b828] = 1;
    region[0x2f4b7d8] = 1;
    region[PNAT_HIGHWAY] = 1;
    {
        float slot1_throttle = 0.75f;
        memcpy(region + 0x2f4b764, &slot1_throttle, 4);
    }
    test_pslot_assist_value = 0;
    test_pslot_mode_value = 1;
    {
        unsigned char a0 = ((unsigned char (*)(void *, unsigned char))vt[49])(test_pslot_c2, 0),
                      a1 = ((unsigned char (*)(void *, unsigned char))vt[49])(test_pslot_c2, 1);
        assert(a0 == 1 && a1 == 0 && !((unsigned char (*)(void *))vt[50])(test_pslot_c2) &&
               ((unsigned char (*)(void *))vt[23])(test_pslot_c2) == 1 &&
               ((float (*)(void *))vt[14])(test_pslot_c2) == 0.0f && pslot_getter_out[49] == 2 &&
               pslot_getter_out[50] == 1 && pslot_getter_out[23] == 1 && pslot_getter_out[14] == 1);
    }
    region[0x2f4b828] = 0;
    region[0x2f4b7d8] = 0;
    region[PNAT_HIGHWAY] = 0;
    memset(region + 0x2f4b764, 0, 4);
    /* The next scope exit takes the new answers. */
    test_pslot_call_count = 0;
    ((void (*)(void *, double))vt[33])(test_pslot_c2, 100.0);
    assert(s2->assist[0] == 0 && s2->assist[1] == 1 && s2->agent_mode == 1 && !s2->authority);
    test_pslot_assist_value = 1;
    test_pslot_mode_value = 0;
    ((void (*)(void *, double))vt[33])(test_pslot_c2, 100.0);
    assert(s2->assist[0] == 1 && s2->authority == 1);
    /* d8dd50 for C_2 outside its scope: the snapshot; the canonical controller untouched. */
    {
        unsigned char a = 7;
        assert(pslot_authority(test_pslot_c2, &a) && a == 1 && !pslot_authority(controller, &a) &&
               !pslot_authority(test_pnat_ship, &a));
    }
    /* A call from another thread never opens a scope: refused, the session stops with 161. */
    {
        HANDLE t = CreateThread(NULL, 0, test_pslot_foreign_thread, test_pslot_c2, 0, NULL);
        assert(t);
        WaitForSingleObject(t, INFINITE);
        CloseHandle(t);
        assert(pslot_failed && pnat_failed && pilot_stop_reason() == PSLOT_STOP_REASON && s2->refused == 1 &&
               !strcmp(pslot_why, "upkeep_scope"));
        pslot_failed = 0;
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        pslot_why = "-";
        pilot_failures = 0;
    }
    /* take (7) and take+1 (8): the last frame's update seen; stock pieces installed, d8dd50 patched too. */
    stats.issued = 7;
    assert(pnat_pass(7, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           pilot_controls_owned && !strcmp(pslot_stage, "live"));
    hooked(controller, 100.0);
    stats.issued = 8;
    assert(pnat_pass(8, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           pnat_installed && pstk_capture_start == 8 && pstk_first_apply == 11);
    assert(pnat_patches[0].installed && region[PNAT_AUTHORITY_RVA] == 0x48 &&
           region[PNAT_AUTHORITY_RVA + 1] == 0xb8);
    {
        unsigned char a = pnat_authority(test_pslot_c2);
        assert(a == 1);
    }
    /* Client 2 records its own input as slot 2: SPACE, accelerate; travel (MD activity) refused for slot 2. */
    stats.issued = 8;
    pnat_refused = 0;
    test_pstk_call_count = 0;
    pnat_space(8, 1);
    pnat_dispatch_state(map, 0xd, 1);
    pnat_dispatch_action(map, 0x12f);
    assert(pstk_build.count == 2 && pnat_refused == 1 && !test_pstk_call_count);
    /* With pilot fire X4's fire input is not refused, it rides the record's flag (with the focus). */
    pfire_armed = 1;
    pnat_refused = 0;
    pnat_dispatch_state(map, 0x18, 1);
    assert(!pnat_refused && pstk_build.count == 2 && (pnat_fire_buttons() & 1));
    pnat_refused = 1;
    /* Without the focus a control that engages is not recorded, a release is; the id is still refused or local as ever. */
    {
        unsigned count = pstk_build.count;
        LONG64 unfocused = pstk_unfocused;
        pstk_focus_forced = -1;
        pnat_dispatch_state(map, 0xd, 1);
        assert(pstk_build.count == count && pstk_unfocused == unfocused + 1);
        pnat_dispatch_state(map, 0xd, 0);
        assert(pstk_build.count == count + 1 && pstk_unfocused == unfocused + 1);
        pstk_focus_forced = 1;
        pstk_build.count = count;
    }
    unsigned char rec[PSTK_BYTES_MAX], one[PSTK_BYTES_MAX];
    unsigned length = 0, one_length;
    const char *why = "";
    memset(test_pnat_player + 0x6c60, 0, 0x40);
    LONG64 samples = pstk_aim_samples, failures = pstk_aim_sample_failures;
    assert(pstk_capture(8, rec, &length, &why) && !(rec[1] & PSTK_FLAG_AIM) && (rec[1] & PSTK_FLAG_VIEW) &&
           pstk_aim_samples == samples && pstk_aim_sample_failures == failures); /* aim is slot 1's only */
    assert(rec[1] & PSTK_FLAG_FIRE);
    pnat_dispatch_state(map, 0x18, 0);
    assert(!(pnat_fire_buttons() & 1));
    /* The secondary trigger rides the record only with the missile family (held with the focus, or scripted). */
    {
        unsigned saved_families = uirep_families;
        pnat_dispatch_state(map, 0x19, 1);
        assert(pnat_fire_buttons() & 4);
        uirep_families = 0;
        assert(!pstk_fire2_held());
        uirep_families = UIREP_FAMILY_MISSILES | UIREP_FAMILY_TARGET;
        assert(pstk_fire2_held());
        pfire_armed = 0;
        assert(!pstk_fire2_held());
        pfire_armed = 1;
        pnat_dispatch_state(map, 0x19, 0);
        assert(!(pnat_fire_buttons() & 4) && !pstk_fire2_held());
        pstk_fire2_scripted = 1;
        assert(pstk_fire2_held());
        pstk_fire2_scripted = 0;
        uirep_families = saved_families;
    }
    pfire_armed = 0;
    /* Staging: slot 2's record from client 2 (echo checked), slot 1's from client 1; a slot-2 record
     * with travel and a slot outside the stock set are refused. */
    pstk_record r1;
    memset(&r1, 0, sizeof(r1));
    r1.capture16 = 8;
    r1.count = 1;
    r1.events[0] = (pstk_event){PSTK_STATE, 0xd, 1};
    one_length = pstk_encode(&r1, one);
    assert(pstk_stage(2, rec, length, 8) && pstk_stage(1, one, one_length, 8) &&
           !pstk_stage(3, one, one_length, 8));
    {
        pstk_record bad = r1;
        bad.capture16 = 9;
        bad.events[0] = (pstk_event){PSTK_ACTION, 0x12f, 0};
        unsigned char b[PSTK_BYTES_MAX];
        unsigned n = pstk_encode(&bad, b);
        assert(!pstk_stage(2, b, n, 8) && pstk_stage(1, b, n, 9));
        pstk_ring[0][12 % PSTK_RING].present = 0;
    }
    {
        unsigned char changed[PSTK_BYTES_MAX];
        memcpy(changed, rec, length);
        changed[PSTK_HEAD + PSTK_EVENT + 2] ^= 1;
        assert(!pstk_stage(2, changed, length, 8));
    } /* echo mismatch */
    memcpy(&test_pres_room1, p1 + PRES_PARENT, 8);
    memcpy(test_pres_universe_anchor + PRES_PARENT, &test_pres_room1, 8);
    for (uint64_t t = 9; t <= 10; t++) {
        stats.issued = t - 1;
        hooked(controller, 100.0);
        stats.issued = t;
        assert(pnat_pass(t, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
    }
    /* 10, the window start: the camera on slot 2's player through X4's own call, inside the scope, the eye at the ship's
     * pilot connection; the UI entry and the refill call are the presentation's now. */
    assert(pres_active && !pres_open && !strcmp(pres_stage, "presenting") && test_pslot_singleton() == p1 &&
           !test_pres_in_scope() && pres_asked_ship == 0x176ad5 && pres_asked_controlled == 0x176ad5 &&
           pres_asked_zone == 0x5ca00 && !pres_restored);
    /* The room's attention is the simulation's again outside the scope. */
    assert(*(int *)(test_pslot_room + PRES_ATTENTION) == 9 &&
           *(int *)(test_pslot_room + PRES_VIEW_ATTENTION + PRES_VIEW_STRIDE) == 8);
    /* The self-test's reference is given back; the player's identity is the canonical one again. */
    assert(*(int *)(test_pslot_room + 0x40) == 5 && test_pres_room_now() == (void *)test_pres_room1);
    /* This client's own calls leave the thread's simulation stream where it was. */
    assert(test_pslot_rng == 0x99 && pres_rng_moved == 1);
    /* What a player's presence set on the ship: once, then nothing. */
    {
        const char *d = pres_diff_take();
        assert(d && !strncmp(d, "slot=2", 6) && !pres_diff_take());
    }
    /* An anchor under the player (a save's camera_anchor_scene) follows the scope: no connection needed. */
    {
        unsigned char *universe = test_pnat_universe, chain[0x100], *saved = NULL, *player = p1,
                      *link = chain;
        memset(chain, 0, sizeof(chain));
        memcpy(&saved, test_pres_universe_anchor + PRES_PARENT, 8);
        memcpy(chain + PRES_PARENT, &player, 8);
        memcpy(test_pres_universe_anchor + PRES_PARENT, &link, 8);
        assert(pres_anchor_placed(universe, &pslots[2]));
        /* The outside view: the camera's scene hangs on the ship, not on the player. The anchor in that
         * scene is where X4 puts it; in a scene that is not the camera's it is not. */
        unsigned char ship[0x100], *outside = ship, *scene_was = NULL;
        memset(ship, 0, sizeof(ship));
        memcpy(chain + PRES_PARENT, &outside, 8);
        memcpy(&scene_was, universe + PRES_CAMERA_SCENE, 8);
        assert(!pres_anchor_placed(universe, &pslots[2]));
        memcpy(universe + PRES_CAMERA_SCENE, &link, 8);
        assert(pres_anchor_placed(universe, &pslots[2]));
        memcpy(universe + PRES_CAMERA_SCENE, &outside, 8);
        assert(!pres_anchor_placed(universe, &pslots[2]));
        memcpy(universe + PRES_CAMERA_SCENE, &scene_was, 8);
        memcpy(test_pres_universe_anchor + PRES_PARENT, &saved, 8);
    }
    /* The HUD's place: X4's own call in the scope put the anchor in ship 2's room. */
    assert(test_pres_anchor_calls == 1 && pres_anchor_moves == 1 &&
           !memcmp(test_pres_universe_anchor + PRES_PARENT, &(unsigned char *){test_pslot_room}, 8));
    void (*ui_entry)(void *) = *(void (**)(void *))(region + PRES_UI_ENTRY);
    assert(ui_entry == pres_ui_move && region[PRES_REFILL_CALL] == 0xe8 &&
           memcmp(region + PRES_REFILL_CALL, pres_refill_bytes, 5));
    /* Slot 6: X4's UI in the scope with a copy of slot 2's block and this client's LOCAL; the probe's frame paused out of it. */
    uint64_t canonical_before = pslot_hash();
    unsigned char store_750 = s2->store[test_pslot_store_offset(0x2f4b750)];
    *contexts = 0x31;
    canonical_before = pslot_hash();
    region[0x2f4b750] = 0x11;
    canonical_before = pslot_hash();
    test_pres_bank_canonical = 0x11;
    test_pres_bank_slot = store_750 = 0x5a;
    s2->store[test_pslot_store_offset(0x2f4b750)] = 0x5a;
    ui_entry(test_pres_self);
    assert(test_pres_ui_calls == 1 && !pres_open && test_pslot_singleton() == p1 &&
           pslot_hash() == canonical_before && !pres_refused && !pres_refused_player);
    /* The eye at slot 2's seat in the same entry (players/camera/pilot_eye.h); everything back after it. */
    test_pilot_eye_flow(s2, ui_entry, canonical_before);
    assert(test_pres_ui_calls == 2 && !pres_open && test_pslot_singleton() == p1 &&
           pslot_hash() == canonical_before && !pres_refused && !pres_refused_player);
    test_pres_ui_calls = 1;
    /* A simulation write refuses itself: discarded, counted, named; the store, the player's field and the canonical block as before. */
    test_pres_write = 1;
    ui_entry(test_pres_self);
    test_pres_write = 0;
    assert(pres_refused == 1 && pres_refused_player == 1 &&
           s2->store[test_pslot_store_offset(0x2f4b750)] == store_750 && !p1[0x6e20] && !p2[0x6e20] &&
           pslot_hash() == canonical_before);
    /* A target selected in the scope: not a refusal, visible in later scopes and in the record's field, on nobody's player. */
    test_pres_pick_target = 1;
    ui_entry(test_pres_self);
    test_pres_pick_target = 0;
    assert(pres_refused == 1 && pres_refused_player == 1 && pres_targets == 1 && pres_local_target == 0x66 &&
           pview_slot_target == 0x66 && !*(uint64_t *)(p1 + PRES_TARGET) && !*(uint64_t *)(p2 + PRES_TARGET));
    ui_entry(test_pres_self);
    assert(test_pres_target_seen == 0x66 && pres_targets == 1 && !*(uint64_t *)(p1 + PRES_TARGET));
    pres_target_set = 0;
    pres_local_target = 0;
    pview_slot_target = 0;
    pres_targets = 0;
    *contexts = 1;
    /* Slot 10, the local ids of slot 4 and the refill of this camera run in it, another camera's refill not. */
    pres_render_call(test_pres_render, test_pres_self);
    assert(test_pres_renders == 1 && !pres_open && pres_render == 1);
    pnat_dispatch_action(map, 0xa9);
    assert(test_pres_local_calls == 1 && pres_local == 1 && !pres_open);
    {
        int32_t site;
        memcpy(&site, region + PRES_REFILL_CALL + 1, 4);
        void (*refill)(void *) = (void (*)(void *))(region + PRES_REFILL_CALL + 5 + site);
        assert((unsigned char *)refill == pslot_page + PRES_STUB_OFFSET);
        refill(test_pview_camera);
        refill(test_pres_other_camera);
        assert(test_pres_refills == 2 && pres_refills == 1 && !pres_open);
        /* The camera pick in the scope, through its own call. */
        memcpy(&site, region + PRES_PICK_CALL + 1, 4);
        void (*pick)(void *) = (void (*)(void *))(region + PRES_PICK_CALL + 5 + site);
        assert((unsigned char *)pick == pslot_page + PRES_PICK_STUB);
        pick(test_pnat_player);
        assert(test_pres_picks == 1 && pres_picks == 1 && !pres_open && !test_pres_clicks && !pres_clicks);
        /* A click asked for its pick (the flag): the same scope runs it and clears the flag, so X4's own call
         * after this one finds nothing to do; without the flag nothing more. */
        *(uint32_t *)(region + PRES_CLICK_ASKED) = 1;
        pick(test_pnat_player);
        assert(test_pres_picks == 2 && test_pres_clicks == 1 && pres_clicks == 1 && !pres_open &&
               !*(uint32_t *)(region + PRES_CLICK_ASKED));
        pick(test_pnat_player);
        assert(test_pres_picks == 3 && test_pres_clicks == 1 && pres_picks == 3);
        test_pres_picks = 1;
        InterlockedExchange64(&pres_picks, 1);
    }
    /* No scope in the middle of a slot's: the slot's update refuses a presentation scope and vice versa. */
    assert(pslot_enter(2) && !pres_enter() && pslot_leave(2));
    assert(pres_enter() && !pslot_enter(2));
    test_mission_in_presentation();
    pres_leave();
    test_mission_owner_ties();
    /* A walking slot controls nothing on its own client's screen: inside the scope the player's controlled-object vector
     * is empty (the cockpit HUD and the radar go, as after X4's own stand-up); seated, or switched off, it is slot 2's.
     * Outside the scope the canonical player's vector is as it was. */
    {
        void *seen[3], *before[3], *after[3];
        const int hud = pres_walk_hud, walking = pslots[2].walking;
        const LONG64 walks = pres_walk_scopes;
        memcpy(before, p1 + PRES_VECTOR, sizeof(before));
        pres_walk_hud = 1;
        pslots[2].walking = 1;
        /* X4's menus and HUD inside the scope see this PC's own auto roll, the world outside it slot 1's. */
        unsigned char *const roll = region + X4_RVA_OPTIONS_OPTION_AUTOROLL;
        const unsigned char roll_was = *roll;
        const int own_was = pstk_own_options;
        pstk_own_options = 1;
        pstk_fly_start();
        *roll = 0;
        pstk_fly_step();
        assert(*roll == 1);
        assert(pres_enter() && !*roll);
        memcpy(seen, p1 + PRES_VECTOR, sizeof(seen));
        pres_leave();
        assert(*roll == 1);
        pstk_fly_stop();
        pstk_fly_start();
        pstk_own_options = own_was;
        *roll = roll_was;
        assert(seen[0] == seen[1] && pres_walk_scopes == walks + 1);
        pslots[2].walking = 0;
        assert(pres_enter());
        memcpy(seen, p1 + PRES_VECTOR, sizeof(seen));
        pres_leave();
        assert(seen[0] != seen[1] && !memcmp(seen, pslots[2].player + PRES_VECTOR, sizeof(seen)) &&
               pres_walk_scopes == walks + 1);
        pres_walk_hud = 0;
        pslots[2].walking = 1;
        assert(pres_enter());
        memcpy(seen, p1 + PRES_VECTOR, sizeof(seen));
        pres_leave();
        assert(seen[0] != seen[1] && pres_walk_scopes == walks + 1);
        memcpy(after, p1 + PRES_VECTOR, sizeof(after));
        assert(!memcmp(before, after, sizeof(before)));
        /* HoloMap UMB_GetPlayerTarget (0xde5925) and GetLastPlayerControlledShipID (0x1e4f2c) read p1+0x6a30:
         * inside the scope it holds slot 2's own ship runtime ID (0 when shipless), restored on leave. */
        {
            const uint64_t p1_ship = 0x1111222233334444ULL, saved_rt = pslots[2].runtime;
            uint64_t seen_ship = 0, restored_ship = 0;
            memcpy(p1 + PRES_LAST_SHIP, &p1_ship, 8);
            assert(saved_rt != 0 && saved_rt != p1_ship);
            assert(pres_enter());
            memcpy(&seen_ship, p1 + PRES_LAST_SHIP, 8);
            pres_leave();
            memcpy(&restored_ship, p1 + PRES_LAST_SHIP, 8);
            assert(seen_ship == saved_rt && restored_ship == p1_ship);
            /* Shipless on foot: 0 inside scope (never Player 1's ship), Player 1's ship restored on leave. */
            pslots[2].runtime = 0;
            assert(pres_enter());
            memcpy(&seen_ship, p1 + PRES_LAST_SHIP, 8);
            pres_leave();
            memcpy(&restored_ship, p1 + PRES_LAST_SHIP, 8);
            assert(seen_ship == 0 && restored_ship == p1_ship);
            pslots[2].runtime = saved_rt;
            memset(p1 + PRES_LAST_SHIP, 0, 8);
        }
        /* A cover: X4's menus (0x3e88d0, 0x9f7ef0) read it from the player, p1+0x2c8. Inside the scope it is slot 2's
         * own, whether slot 1 wears one (a), slot 2 (b) or both; outside it is slot 1's again, slot 2's untouched. */
        {
            unsigned char *const p2 = pslots[2].player;
            const uint64_t worn[4][2] = {{0, 0}, {0xa0, 0}, {0, 0xb0}, {0xa0, 0xb0}}; /* slot 1's, slot 2's */
            uint64_t was[2], seen_cover = 0, after_cover = 0, own_cover = 0;
            const LONG64 covers = pres_covers;
            memcpy(&was[0], p1 + PRES_COVER, 8);
            memcpy(&was[1], p2 + PRES_COVER, 8);
            for (unsigned i = 0; i < 4u; i++) {
                memcpy(p1 + PRES_COVER, &worn[i][0], 8);
                memcpy(p2 + PRES_COVER, &worn[i][1], 8);
                assert(pres_enter());
                memcpy(&seen_cover, p1 + PRES_COVER, 8);
                pres_leave();
                memcpy(&after_cover, p1 + PRES_COVER, 8);
                memcpy(&own_cover, p2 + PRES_COVER, 8);
                assert(seen_cover == worn[i][1] && after_cover == worn[i][0] && own_cover == worn[i][1]);
                assert(pres_covers == covers + i); /* the first has nothing to change */
            }
            memcpy(p1 + PRES_COVER, &was[0], 8);
            memcpy(p2 + PRES_COVER, &was[1], 8);
            pres_covers = covers;
        }
        {
            char row[4096];
            assert(pres_status(row, sizeof(row)) && strstr(row, " walk_hud=0/") && strstr(row, " covers="));
        }
        pres_walk_hud = hud;
        pslots[2].walking = walking;
        pres_walk_scopes = walks;
    }
    /* A walking slot's on-foot interaction state: inside the scope X4's player holds P_2's interactables list and its
     * first-person controller P_2's floor words; outside both are slot 1's again, P_2's own untouched. Seated, without
     * the slot's controller, or with another class of controller on the player: nothing. */
    {
        static _Alignas(16) unsigned char ctl1[0x400], ctl2[0x400];
        unsigned char list1[16], floor1[0x20], seen_list[16], seen_floor[0x20], *was = NULL;
        const int walking = pslots[2].walking, farmed = pfslot_armed, fwalking = pfslots[2].walking;
        unsigned char *const ffpc = pfslots[2].fpc;
        const LONG64 scopes = pres_foot_scopes, moved = pres_foot_moved;
        void *vt = (void *)peye_fpc_stock, *other = (void *)(region + 0x10);
        unsigned char *p;
        enum {
            LIST = 0x6f00,
            FLOOR = 0x380,
            FSIZE = PRES_FOOT_FLOOR_SIZE
        }; /* the list inside the tests' 0x7000-byte players */
        memcpy(&was, p1 + PEYE_MOVEMENT, 8);
        memset(ctl1, 0, sizeof(ctl1));
        memset(ctl2, 0, sizeof(ctl2));
        memcpy(ctl1, &vt, 8);
        memcpy(ctl2, &vt, 8);
        memset(ctl1 + FLOOR, 0x11, FSIZE);
        memset(ctl2 + FLOOR, 0x22, FSIZE);
        memcpy(list1, p1 + LIST, 16);
        memset(p1 + LIST, 0x33, 16);
        memset(pslots[2].player + LIST, 0x44, 16);
        p = ctl1;
        memcpy(p1 + PEYE_MOVEMENT, &p, 8);
        memcpy(floor1, ctl1 + FLOOR, sizeof(floor1));
        pslots[2].walking = 1;
        pfslot_armed = 1;
        pfslots[2].walking = 1;
        pfslots[2].fpc = ctl2;
        pres_foot_list_at = pres_foot_floor_at = 0;
        assert(pres_enter());
        assert(p1[LIST] == 0x33 && ctl1[FLOOR] == 0x11);
        pres_leave(); /* off: no offsets */
        pres_foot_list_at = LIST;
        pres_foot_floor_at = FLOOR;
        pres_foot_inventory_at = PRES_FOOT_INVENTORY;
        {
            unsigned char *mine = (unsigned char *)0x1111, *theirs = (unsigned char *)0x2222, *seen = NULL,
                          *kept = NULL, *back = NULL; /* the inventory pointers */
            memcpy(&kept, p1 + PRES_FOOT_INVENTORY, 8);
            memcpy(p1 + PRES_FOOT_INVENTORY, &mine, 8);
            memcpy(pslots[2].player + PRES_FOOT_INVENTORY, &theirs, 8);
            assert(pres_enter());
            memcpy(&seen, p1 + PRES_FOOT_INVENTORY, 8);
            pres_leave();
            memcpy(&back, p1 + PRES_FOOT_INVENTORY, 8);
            assert(seen == theirs && back == mine && pres_foot_moved == moved);
            memcpy(p1 + PRES_FOOT_INVENTORY, &kept, 8);
            memset(pslots[2].player + PRES_FOOT_INVENTORY, 0, 8);
            InterlockedExchange64(&pres_foot_scopes, scopes);
        }
        assert(pres_enter());
        memcpy(seen_list, p1 + LIST, 16);
        memcpy(seen_floor, ctl1 + FLOOR, 0x20);
        pres_leave();
        assert(seen_list[0] == 0x44 && seen_list[15] == 0x44 && seen_floor[0] == 0x22 &&
               seen_floor[0x1f] == 0x22 && pres_foot_scopes == scopes + 1 && pres_foot_moved == moved);
        assert(p1[LIST] == 0x33 && p1[LIST + 15] == 0x33 && !memcmp(ctl1 + FLOOR, floor1, 0x20) &&
               ctl2[FLOOR] == 0x22 && pslots[2].player[LIST] == 0x44 && ctl1[FLOOR - 1] == 0 &&
               ctl1[FLOOR + FSIZE] == 0);
        pslots[2].walking = 0;
        {
            unsigned char *mine = (unsigned char *)0x3333, *theirs = (unsigned char *)0x4444, *seen = NULL,
                          *kept = NULL, *back = NULL; /* seated: inventory still swaps, list and floor do not */
            memcpy(&kept, p1 + PRES_FOOT_INVENTORY, 8);
            memcpy(p1 + PRES_FOOT_INVENTORY, &mine, 8);
            memcpy(pslots[2].player + PRES_FOOT_INVENTORY, &theirs, 8);
            assert(pres_enter());
            memcpy(&seen, p1 + PRES_FOOT_INVENTORY, 8);
            assert(p1[LIST] == 0x33 && ctl1[FLOOR] == 0x11 && seen == theirs);
            pres_leave();
            memcpy(&back, p1 + PRES_FOOT_INVENTORY, 8);
            assert(back == mine && pres_foot_moved == moved);
            memcpy(p1 + PRES_FOOT_INVENTORY, &kept, 8);
            memset(pslots[2].player + PRES_FOOT_INVENTORY, 0, 8);
        }
        pslots[2].walking = 1;
        pfslots[2].fpc = NULL;
        assert(pres_enter());
        assert(p1[LIST] == 0x33);
        pres_leave(); /* no controller of the slot */
        pfslots[2].fpc = ctl2;
        memcpy(ctl1, &other, 8);
        assert(pres_enter());
        /* P1 is not holding an FPC (e.g. P1 seated while P2 walks): interactables list still swaps, floor does not */
        assert(p1[LIST] == 0x44 && ctl1[FLOOR] == 0x11);
        pres_leave();
        assert(p1[LIST] == 0x33 && ctl1[FLOOR] == 0x11 && pres_foot_scopes == scopes + 2);
        {
            char row[4096];
            assert(pres_status(row, sizeof(row)) && strstr(row, " foot="));
        }
        memcpy(p1 + PEYE_MOVEMENT, &was, 8);
        memcpy(p1 + LIST, list1, 16);
        memset(pslots[2].player + LIST, 0, 16);
        pres_foot_list_at = pres_foot_floor_at = pres_foot_inventory_at = 0;
        pslots[2].walking = walking;
        pfslot_armed = farmed;
        pfslots[2].walking = fwalking;
        pfslots[2].fpc = ffpc;
        InterlockedExchange64(&pres_foot_scopes, scopes);
    }
    /* The UI's game plan follows this client's own slot: X4's own handler for "on foot" runs inside the presentation
     * scope when the slot walks and the byte says cockpit, the one for "sits" when it sits and the byte says on foot
     * (also after another player's stand-up moved it); nothing while they agree, when switched off, or after a fault;
     * the first byte goes back at the stop. */
    {
        static unsigned char manager[0x40], presenter[0x100];
        void *m = manager, *pp = presenter, *before = NULL;
        void (*const fn0)(void *) = pres_plan_fn[0], (*const fn1)(void *) = pres_plan_fn[1];
        const int hud = pres_walk_hud, walking = pslots[2].walking, state = pres_plan_state,
                  first = pres_plan_first;
        memcpy(&before, region + PRES_UI_MANAGER, 8);
        memset(manager, 0, sizeof(manager));
        memset(presenter, 0, sizeof(presenter));
        memcpy(manager + 8, &pp, 8);
        memcpy(region + PRES_UI_MANAGER, &m, 8);
        pres_plan_fn[0] = test_pres_plan_cockpit;
        pres_plan_fn[1] = test_pres_plan_firstperson;
        test_pres_plan_calls = test_pres_plan_scoped = 0;
        pres_plan_state = 1;
        pres_plan_first = -1;
        pres_plan_changes = pres_plan_faults = pres_plan_unreadable = 0;
        pres_walk_hud = 1;
        pslots[2].walking = 0;
        pres_plan_follow(&pslots[2]);
        assert(!test_pres_plan_calls && !presenter[PRES_PLAN_FLAG]); /* sits, cockpit: nothing */
        pslots[2].walking = 1;
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 1 && test_pres_plan_scoped == 1 && presenter[PRES_PLAN_FLAG] == 1 &&
               pres_plan_changes == 1 && !pres_open && pres_plan_first == 0);
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 1); /* agrees: nothing */
        presenter[PRES_PLAN_FLAG] = 0;
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 2 &&
               presenter[PRES_PLAN_FLAG] == 1); /* another player's sit-down moved it */
        pslots[2].walking = 0;
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 3 && !presenter[PRES_PLAN_FLAG] && pres_plan_changes == 3);
        pres_walk_hud = 0;
        pslots[2].walking = 1;
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 3); /* switched off */
        pres_walk_hud = 1;
        pres_plan_follow(&pslots[2]);
        assert(presenter[PRES_PLAN_FLAG] == 1);
        /* Client 1 (pres_plan_canon): its own player walks and the byte says cockpit, or sits and the byte says on foot:
         * X4's handler, no scope; nothing in the stand-up's transition, without a clear state, on another client. */
        {
            static unsigned char player1[0x7000];
            unsigned char *const p1 = pslot_p1;
            const unsigned slot = stats.slot;
            const int farmed = pfoot_armed, fstate = pfoot_state;
            int none = 77, position = 77, saved_none = 0;
            const unsigned calls = test_pres_plan_calls, scoped = test_pres_plan_scoped;
            const LONG64 changes = pres_plan_changes;
            memcpy(&saved_none, region + PEYE_POSITION_NONE, 4);
            memcpy(region + PEYE_POSITION_NONE, &none, 4);
            memset(player1, 0, sizeof(player1));
            memcpy(player1 + PEYE_POSITION, &position, 4);
            pslot_p1 = player1;
            stats.slot = 1;
            pfoot_armed = 1;
            pfoot_state = PFOOT_WALKING;
            presenter[PRES_PLAN_FLAG] = 0;
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 1 && test_pres_plan_scoped == scoped &&
                   presenter[PRES_PLAN_FLAG] == 1 && pres_plan_changes == changes + 1);
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 1); /* agrees */
            pfoot_state = PFOOT_LEAVING;
            presenter[PRES_PLAN_FLAG] = 0;
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 1); /* the transition: X4's */
            pfoot_state = PFOOT_SEATED;
            presenter[PRES_PLAN_FLAG] = 1;
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 1); /* seated, no control position (a suit): X4's */
            position = 3;
            memcpy(player1 + PEYE_POSITION, &position, 4);
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 2 &&
                   !presenter[PRES_PLAN_FLAG]); /* sits with a position: cockpit */
            pfoot_state = PFOOT_WALKING;
            pres_plan_canon();
            assert(test_pres_plan_calls ==
                   calls + 2); /* the foot module says walking, a position held: X4's */
            stats.slot = 2;
            pfoot_state = PFOOT_SEATED;
            presenter[PRES_PLAN_FLAG] = 1;
            pres_plan_canon();
            assert(test_pres_plan_calls == calls + 2); /* a client of slot 2: its own follow */
            stats.slot = slot;
            pfoot_armed = farmed;
            pfoot_state = fstate;
            pslot_p1 = p1;
            memcpy(region + PEYE_POSITION_NONE, &saved_none, 4);
            presenter[PRES_PLAN_FLAG] = 1;
            InterlockedExchange64(&pres_plan_changes, changes);
            test_pres_plan_calls = calls;
            test_pres_plan_scoped = scoped;
        }
        /* The plan told again while the byte agrees: twice, the second not before its tick; never against the byte. */
        {
            const unsigned calls = test_pres_plan_calls, scoped = test_pres_plan_scoped;
            pres_plan_kicked = 0;
            pres_plan_kick_due = 0;
            pres_plan_kicks = 0;
            presenter[PRES_PLAN_FLAG] = 0;
            pres_plan_kick(&pslots[2], 100);
            assert(test_pres_plan_calls == calls &&
                   !pres_plan_kicks); /* walks, byte says cockpit: the follow's */
            presenter[PRES_PLAN_FLAG] = 1;
            pres_plan_kick(&pslots[2], 100);
            assert(test_pres_plan_calls == calls + 2 && test_pres_plan_scoped == scoped + 2 &&
                   pres_plan_kicks == 1 && presenter[PRES_PLAN_FLAG] == 1 &&
                   !pres_open); /* the other plan, then its own */
            pres_plan_kick(&pslots[2], 100 + PRES_PLAN_KICK_LATER - 1);
            assert(test_pres_plan_calls == calls + 2);
            pres_plan_kick(&pslots[2], 100 + PRES_PLAN_KICK_LATER);
            assert(test_pres_plan_calls == calls + 4 && pres_plan_kicks == 2 &&
                   presenter[PRES_PLAN_FLAG] == 1);
            pres_plan_kick(&pslots[2], 100000);
            assert(test_pres_plan_calls == calls + 4);
            test_pres_plan_calls = calls;
            test_pres_plan_scoped = scoped;
            pres_plan_kicks = 0;
        }
        pres_plan_home();
        assert(!presenter[PRES_PLAN_FLAG] && test_pres_plan_calls == 5 && test_pres_plan_scoped == 4 &&
               pres_plan_first == -1); /* the stop: as it was, unscoped */
        {
            void *none = NULL;
            memcpy(manager + 8, &none, 8);
        }
        pres_plan_follow(&pslots[2]);
        assert(pres_plan_unreadable == 1 && test_pres_plan_calls == 5);
        memcpy(manager + 8, &pp, 8);
        pres_plan_state = -1;
        pres_plan_follow(&pslots[2]);
        assert(test_pres_plan_calls == 5); /* left to X4 */
        {
            char row[4096];
            assert(pres_status(row, sizeof(row)) && strstr(row, " plan=-1/5/0/1"));
        }
        memcpy(region + PRES_UI_MANAGER, &before, 8);
        pres_plan_fn[0] = fn0;
        pres_plan_fn[1] = fn1;
        pres_walk_hud = hud;
        pslots[2].walking = walking;
        pres_plan_state = state;
        pres_plan_first = first;
        pres_plan_changes = pres_plan_faults = pres_plan_unreadable = 0;
    }
    /* A fault in a presentation entry point: the scope closed, presentation ended, the session stops naming it (162). */
    *contexts = 0x31;
    test_pres_fault = 1;
    ui_entry(test_pres_self);
    test_pres_fault = 0;
    assert(pres_faults == 1 && !pres_open && !pres_active && test_pslot_singleton() == p1 &&
           pslot_hash() == canonical_before && pres_failed && pnat_failed &&
           pilot_stop_reason() == PRES_STOP_REASON && !strncmp(pres_why, "ui_fault:", 9) &&
           !test_pres_in_scope());
    /* Everything is back at once, on this thread: UI entry, refill call, the HUD's place, X4's lock. */
    assert(pres_restored && !pres_ui_installed && !pres_refill_installed &&
           *(void **)(region + PRES_UI_ENTRY) == (void *)test_pres_ui &&
           !memcmp(region + PRES_REFILL_CALL, pres_refill_bytes, 5) &&
           !memcmp(region + PRES_PICK_CALL, pres_pick_bytes, 5) && !strcmp(pres_stage, "failed") &&
           !memcmp(test_pres_universe_anchor + PRES_PARENT, &test_pres_room1, 8) && test_pslot_rng == 0x99);
    assert(((CRITICAL_SECTION *)(test_pres_self + PRES_UI_LOCK))->OwningThread == NULL);
    /* The fault names itself: address, access, registers, the chain from the faulting code up. */
    assert(strstr(pres_fault_detail, "addr=0 write=1 ") && strstr(pres_fault_detail, " rcx=") &&
           strstr(pres_fault_detail, " chain=@"));
    {
        const char *chain = strstr(pres_fault_detail, "chain=");
        unsigned hops = 0;
        for (const char *c = chain; *c; c++) {
            hops += *c == '>';
        }
        assert(hops >= 2);
    }
    {
        char row[4096];
        assert(pres_status(row, sizeof(row)) && strstr(row, " present=failed present_why=ui_fault:") &&
               strstr(row, " present_restored=1 present_fault=addr=0 "));
    }
    /* A later UI frame runs X4's entry alone. */
    {
        void (*entry)(void *) = *(void (**)(void *))(region + PRES_UI_ENTRY);
        unsigned calls = test_pres_ui_calls;
        test_pres_off = 1;
        entry(test_pres_self);
        test_pres_off = 0;
        assert(test_pres_ui_calls == calls + 1);
    }
    /* Slot 10 after pres_fault_stop(): pres_render_call skips hbox_frame() while pres_failed is set,
     * and still runs hbox_frame() in normal non-scoped frames when pres_failed is 0. */
    {
        const int was_armed = hbox_armed, was_off = hbox_off, was_ref = hbox_ref, was_failed = pres_failed;
        void *const was_L = hbox_L;
        const uint64_t was_frames = hbox_frames, was_thread = hbox_thread;
        const DWORD was_ui = ui_thread;
        const unsigned was_renders = test_pres_renders;
        hbox_armed = 1;
        hbox_off = 0;
        hbox_ref = 7;
        hbox_L = (void *)p1;
        ui_thread = GetCurrentThreadId() + 1; /* off-thread returns right after ++hbox_frames */
        assert(pres_failed && !pres_active);
        pres_render_call(test_pres_render_plain, test_pres_self);
        assert(test_pres_renders == was_renders + 1 && hbox_frames == was_frames);
        pres_failed = 0;
        pres_render_call(test_pres_render_plain, test_pres_self);
        assert(test_pres_renders == was_renders + 2 && hbox_frames == was_frames + 1);
        /* Player 1's PC has no scope: its menus and HUD see its own auto roll in here too, and turn it. */
        {
            unsigned char *const roll = X4B(pnat_base, X4_RVA_OPTIONS_OPTION_AUTOROLL);
            const unsigned char roll_was = *roll;
            const int own_was = pstk_own_options;
            pstk_own_options = 1;
            pstk_fly_start();
            *roll = 0;
            pstk_fly_step();
            assert(*roll == 1);
            test_pres_roll_turn = 1;
            pres_render_call(test_pres_render_plain, test_pres_self);
            assert(!test_pres_roll_seen && *roll == 1 && !(pstk_fly_own & PSTK_FLY_NO_ROLL) &&
                   pstk_fly_turned == 1);
            pres_render_call(test_pres_render_plain, test_pres_self);
            assert(test_pres_roll_seen == 1 && *roll == 1 && (pstk_fly_own & PSTK_FLY_NO_ROLL));
            test_pres_roll_turn = 0;
            pstk_fly_stop();
            pstk_fly_start();
            pstk_own_options = own_was;
            *roll = roll_was;
        }
        pres_failed = was_failed;
        hbox_armed = was_armed;
        hbox_off = was_off;
        hbox_ref = was_ref;
        hbox_L = was_L;
        hbox_frames = was_frames;
        hbox_thread = was_thread;
        ui_thread = was_ui;
        test_pres_renders = was_renders;
    }
    /* A failure found outside the pass: the tick gate leaves the stop to the frame thread for a while, then takes it. */
    {
        DWORD saved_thread = ui_thread;
        ui_thread = GetCurrentThreadId();
        assert(!pslot_stop_deferred());
        ui_thread = GetCurrentThreadId() + 1;
        pslot_stop_waits = 0;
        assert(pslot_stop_deferred());
        pslot_stop_waits = PSLOT_STOP_WAIT;
        assert(!pslot_stop_deferred());
        ui_thread = saved_thread;
        pslot_stop_waits = 0;
    }
    /* The next pass stops with the original failure, on the frame thread, before anything else can name another one. */
    stats.issued = 11;
    assert(!pnat_pass(11, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strncmp(pnat_stage, "ui_fault:", 9) && pilot_stop_reason() == PRES_STOP_REASON && !pslot_failed);
    /* An identity the self-test refuses: named, nothing left behind. */
    *contexts = 1;
    pres_failed = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pres_why = "-";
    pilot_failures = 0;
    pres_stage = "armed";
    pnat_stage = "live";
    test_pres_answer_ship = 0x999;
    assert(!pres_start(10) && !strcmp(pres_why, "identity_occupied") && !pres_active && !pres_open);
    pres_unhook();
    assert(pres_restored);
    test_pres_answer_ship = 0;
    /* Presenting again for the rest of the flow. */
    pres_failed = 0;
    pres_why = "-";
    pres_stage = "armed";
    pres_faults = 0;
    pres_fault_detail[0] = 0;
    assert(pres_start(10) && pres_active);
    test_pres_anchor_calls = 1;
    pres_anchor_moves = 1;
    test_pslot_rng = 0x99;
    /* X4 moved the anchor back for slot 1's player (slot 1 changed seat): the next pass puts it in ship 2's room again. */
    memcpy(test_pres_universe_anchor + PRES_PARENT, &test_pres_room1, 8);
    /* 11: slot 1's record on the canonical player, then slot 2's in its scope (Flight Started on P_2, d9c590 on C_2). */
    stats.issued = 10;
    hooked(controller, 100.0);
    stats.issued = 11;
    test_pstk_call_count = 0;
    test_pslot_call_count = 0;
    assert(pnat_pass(11, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
    assert(test_pres_anchor_calls == 2 && pres_anchor_moves == 2 &&
           !memcmp(test_pres_universe_anchor + PRES_PARENT, &(unsigned char *){test_pslot_room}, 8));
    /* The trigger of each slot's record of this tick: slot 2 held fire at capture 8, slot 1 did not. */
    {
        int saved_mode = pfire_mode;
        pfire_mode = PFIRE_RECORD;
        assert(pfire_wanted(&pilot_slots[1], 2, 11) && !pfire_wanted(&pilot_slots[0], 1, 11) &&
               !pfire_wanted(&pilot_slots[1], 2, 12));
        /* X4's own shoot controller coming back on a stock slot's gun is taken back, not a stop: replayed everywhere. */
        pfire_gun gun;
        memset(&gun, 0, sizeof(gun));
        unsigned char shoot[16];
        void *vt = region + PFIRE_PLAYER_VTABLE;
        memcpy(shoot, &vt, 8);
        const char *stage = pfire_stage;
        assert(pfire_replaced(&pilot_slots[1], &gun, 2, 0, shoot, 0) == 2 && gun.foreign);
        pfire_stage = stage;
        pfire_replaced_by_sim = 0;
        pfire_last_tick = 0;
        pfire_last_slot = 0;
        pfire_last_gun = 0;
        pfire_last_class = "none";
        pfire_last_local = 0;
        pfire_mode = saved_mode;
    }
    assert(test_pstk_calls[0].what == 's' && test_pstk_calls[0].id == 0xd &&
           !test_pstk_calls[0].flight); /* slot 1: no flight control */
    assert(test_pstk_calls[1].what == 'A' && test_pstk_calls[1].object == test_pslot_c2 &&
           test_pstk_calls[2].what == 'H' && test_pstk_calls[2].object == test_pslot_c2 &&
           test_pstk_calls[3].what == '+' && test_pstk_calls[3].object == p2 &&
           test_pstk_calls[4].what == 's' && test_pstk_calls[4].id == 0xd && test_pstk_calls[4].flight == 1 &&
           test_pstk_call_count == 5);
    assert(!*flight && !pstk_flight && pstk_slot_frames[1].flight == 1 &&
           s2->store[test_pslot_store_offset(PNAT_FLIGHT)] == 1 && s2->replays == 1);
    /* Slot 2 now has flight control: its routes answer with the PlayerController branch. */
    assert(s2->authority == 0 && s2->vt.route[0] == (void *)test_pslot_player);
    test_pslot_call_count = 0;
    test_pslot_route(test_pslot_c2, 6);
    assert(test_pslot_calls[0].what == 'p');
    {
        unsigned char a = pnat_authority(test_pslot_c2);
        assert(a == 0);
        test_pslot_ship2[0xd1] = 0;
        a = pnat_authority(test_pslot_c2);
        assert(a == 1);
        test_pslot_ship2[0xd1] = 1;
    }
    char text[4096];
    assert(pstk_frame_text(text, sizeof(text)) && !strncmp(text, "PSTOCK_1:11:1:", 14) &&
           strstr(text, "|S2:2:") && !strcmp(text + strlen(text) - 2, ":1"));
    { /* Eight slots with every part of the receipt armed: longer than the 320 bytes gate.pilot_stock_frame once had,
       * inside its buffer now, also with the largest numbers. */
        const unsigned stock_mask = pstk_slot_mask, slot_mask = pslot_mask, dead = pdeath_dead;
        const int foot = pfoot_armed, fslot = pfslot_armed, death = pdeath_armed;
        const uint64_t tick = pstk_frame_tick;
        const unsigned events = pstk_frame_events, flight0 = pstk_flight;
        char wide[PSTK_FRAME_TEXT];
        pstk_slot_mask = 0xffu;
        pslot_mask = 0xffu;
        pfoot_armed = 1;
        pfslot_armed = 1;
        pdeath_armed = 1;
        pdeath_dead = 0xfeu;
        int n = pstk_frame_text(wide, sizeof(wide));
        assert(n > 320 && n < 640 && strstr(wide, "|S8:") && strstr(wide, "|W8:") &&
               !strcmp(wide + n - 4, "|Dfe"));
        pstk_frame_tick = ~0ull;
        pstk_frame_events = ~0u;
        pstk_flight = ~0u;
        n = pstk_frame_text(wide, sizeof(wide));
        assert(n > 320 && n < (int)PSTK_FRAME_TEXT - 200);
        pstk_frame_tick = tick;
        pstk_frame_events = events;
        pstk_flight = flight0;
        pstk_slot_mask = stock_mask;
        pslot_mask = slot_mask;
        pfoot_armed = foot;
        pfslot_armed = fslot;
        pdeath_armed = death;
        pdeath_dead = dead;
    }
    {
        unsigned char c = 0, f = 0;
        float fov = 0;
        uint64_t target = 0;
        assert(pview_of(2, &c, &f, &fov, &target) && c == 1 && fov == 0.5f);
    }
    assert(pnat_status(text, sizeof(text)) &&
           strstr(text, " present=presenting present_why=- present_slot=2 ") &&
           strstr(text, " camera_mode=0 asks=176ad5/176ad5/5ca00 hud=1/2 "));
    assert(pnat_status(text, sizeof(text)) && strstr(text, " stock=capture slot=2 slots=3 ") &&
           strstr(text, " slots=live slots_why=- slots_mask=2 hook=1 ") && strstr(text, " s2=1/0/1/") &&
           strstr(text, " getters_out=13:1"));
    /* 12: slot 1's record is there, slot 2's is not: stop (155, a stock record). */
    stats.issued = 11;
    hooked(controller, 100.0);
    {
        pstk_record r = r1;
        r.capture16 = 9;
        unsigned char b[PSTK_BYTES_MAX];
        unsigned n = pstk_encode(&r, b);
        pstk_ring[0][12 % PSTK_RING].present = 0;
        stats.issued = 9;
        assert(pstk_stage(1, b, n, 9));
    }
    stats.issued = 12;
    assert(!pnat_pass(12, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pnat_stage, "stock_missing_slot") && pilot_stop_reason() == PSTK_STOP_REASON);
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    /* A frame without the re-pointed call: stop (161). */
    stats.issued = 13;
    assert(!pnat_pass(13, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pslot_why, "update_missing") && pilot_stop_reason() == PSLOT_STOP_REASON);
    pslot_failed = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pslot_why = "-";
    pslot_stage = "live";
    /* stop+1 (41): C_2 released in its scope with the stock vtable back, the call site restored. */
    test_pslot_call_count = 0;
    stats.issued = 41;
    assert(pnat_pass(41, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pslot_stage, "released"));
    /* The presentation back first, as the canonical player; the UI entry and the refill call restored. */
    assert(!pres_active && *(void **)(region + PRES_UI_ENTRY) == (void *)test_pres_ui && !pres_ui_installed &&
           !pres_refill_installed && pres_restored &&
           !memcmp(region + PRES_REFILL_CALL, pres_refill_bytes, 5) &&
           !memcmp(region + PRES_PICK_CALL, pres_pick_bytes, 5) && !strcmp(pres_stage, "stopped"));
    assert(test_pres_anchor_calls == 3 &&
           !memcmp(test_pres_universe_anchor + PRES_PARENT, &test_pres_room1, 8) && test_pslot_rng == 0x99);
    assert(test_pres_room_now() == (void *)test_pres_room1);
    /* Regression (v0.28.17 P0): slot 2 starting on foot (PSTART_FOOT) takes an untaken seat
     * with phelm_board=1, then pres_start runs at pilot_start BEFORE pstart_pass stands it up at
     * pilot_start+PSTART_LAG. s->vector[s->post] must hold s->ship through pres_start so
     * GetPlayerOccupiedShipID (0xb05e30) returns the ship ID instead of 0 (reason=162 identity_occupied). */
    {
        const pstart_slot start_was = pstart[2];
        const unsigned call_count_was = test_pslot_call_count;
        const __typeof__(test_pslot_calls[0]) call0_was = test_pslot_calls[0];
        const pslot_slot s2_saved = *s2;
        const LONG64 untaken_was = pslot_untaken_seats;
        const LONG64 anchor_moves_was = pres_anchor_moves;
        const unsigned anchor_calls_was = test_pres_anchor_calls;
        const char *const pslot_stage_was = pslot_stage;
        const char *const pres_stage_was = pres_stage;
        const char *const pres_why_was = pres_why;
        uint64_t (*const occupied_was)(void) = pres_fn.occupied;
        uint64_t ship2_id = 0;
        memcpy(&ship2_id, test_pslot_ship2 + PRES_ID, 8);
        memset(&pstart[2], 0, sizeof(pstart[2]));
        pstart[2].kind = PSTART_FOOT;
        assert(pslot_seat(2) && s2->seated && s2->docked && !s2->walking && !s2->controller &&
               s2->vector[s2->post] == test_pslot_ship2);
        pres_fn.occupied = test_pres_occupied_from_vector;
        pres_failed = 0;
        pres_why = "-";
        pres_stage = "armed";
        assert(pres_start(10) && pres_active && pres_asked_ship == ship2_id);
        pres_stop();
        assert(pres_restored);
        /* A stop inside X4's menus, which run on the helper beside slot 10's picture (X4MP_PIPE_HUD): it closes the one
         * scope both threads are in, and slot 10's own exit finds it closed: X4's player stays as the stop left it. */
        pres_failed = 0;
        pres_why = "-";
        pres_stage = "armed";
        assert(pres_start(10) && pres_enter() && pres_ui_share() && pres_opens[0] == 1 && pres_opens[1] == 1);
        hud_thread = GetCurrentThreadId(); /* this thread as the helper */
        pres_stop();
        hud_thread = 0; /* and as the frame thread again */
        assert(!pres_opens[0] && !pres_opens[1] && !fpres_opens[0] && !fpres_opens[1] && pres_restored);
        {
            unsigned char *const last_ship = pslot_p1 + PRES_LAST_SHIP;
            const uint64_t marked = 0x5566778899aabbccULL;
            uint64_t was = 0, kept = 0;
            memcpy(&was, last_ship, 8);
            memcpy(last_ship, &marked, 8);
            pres_leave();
            memcpy(&kept, last_ship, 8);
            assert(kept == marked);
            memcpy(last_ship, &was, 8);
        }
        pres_ui_unshare(1);
        pres_settings_due = 0;
        /* Clearing s->vector[s->post] prematurely reproduces the exact reported identity_occupied failure. */
        s2->vector[s2->post] = NULL;
        pres_failed = 0;
        pres_why = "-";
        pres_stage = "armed";
        assert(!pres_start(10) && !strcmp(pres_why, "identity_occupied") && !pres_active && !pres_open);
        pres_unhook();
        assert(pres_restored);
        s2->vector[s2->post] = test_pslot_ship2;
        assert(pslot_release(2) && !s2->seated && !s2->ship && !s2->runtime);
        pres_fn.occupied = occupied_was;
        pres_failed = 0;
        pres_why = pres_why_was;
        pres_stage = pres_stage_was;
        pres_anchor_moves = anchor_moves_was;
        test_pres_anchor_calls = anchor_calls_was;
        pslot_stage = pslot_stage_was;
        pslot_untaken_seats = untaken_was;
        pstart[2] = start_was;
        *s2 = s2_saved;
        test_pslot_call_count = call_count_was;
        test_pslot_calls[0] = call0_was;
    }
    DeleteCriticalSection((CRITICAL_SECTION *)(test_pres_self + PRES_UI_LOCK));
    pres_armed = 0;
    pres_slot = 0;
    render_rng_installed = 0;
    pres_fn = saved_pres;
    peye_fpc_stock = saved_fpc_stock;
    assert(!*(void **)(p2 + 0x70) && !*(void **)(p2 + 0x308));
    assert(test_pslot_calls[0].what == 'X' && test_pslot_calls[0].singleton == p2 && !s2->seated &&
           s2->released && !s2->controller && *(void **)test_pslot_c2 == (void *)(pnat_base + PSLOT_VTABLE) &&
           !memcmp(region + PSLOT_CALL_SITE, pslot_call_bytes, 5) && !pslot_hook_installed &&
           test_pslot_singleton() == p1 && !pnat_installed && pnat_restored);
    /* Seat refusals (fresh arming each): ship not a slot ship, unknown take entry, already player-controlled. */
    {
        static const char *const reasons[3] = {"ship_unresolved", "ship_vtable", "ship_controlled"};
        for (unsigned v = 0; v < 3; v++) {
            test_pslot_reset();
            pslot_fn.take = test_pslot_take;
            assert(pslot_arm_using(3));
            pslots[2].player = p2;
            pslot_p1 = p1;
            memset(p2 + 0x70, 0, 8);
            void *agent = test_pslot_agent2, *room = test_pslot_room;
            memcpy(test_pslot_ship2 + 0x200, &agent, 8);
            memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
            if (v == 0) {
                pilot_slots[1].player = 1;
            }
            if (v == 1) {
                pslot_fn.take = test_pslot_release;
            }
            if (v == 2) {
                void *c = test_pslot_c2;
                memcpy(test_pslot_ship2 + 0x200, &c, 8);
            }
            assert(!pslot_seat(2) && !strcmp(pslot_why, reasons[v]) && !pslots[2].seated &&
                   test_pslot_singleton() == p1);
            pilot_slots[1].player = 0;
            pslot_fn.take = test_pslot_take;
        }
        void *agent = test_pslot_agent2, *room = test_pslot_room;
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
    }
    /* A ship without a cockpit room: the ship itself is the parent inside the scope. */
    {
        void *agent = test_pslot_agent2, *room = test_pslot_room;
        test_pslot_reset();
        assert(pslot_arm_using(3));
        pslots[2].player = p2;
        pslot_p1 = p1;
        memset(test_pslot_ship2 + PSLOT_ROOM, 0, 8);
        test_pslot_parent = test_pslot_ship2;
        stats.issued = 6;
        assert(pslot_seat(2) && pslots[2].seated && pslots[2].roomless &&
               pslots[2].room == test_pslot_ship2 && test_pslot_singleton() == p1);
        assert(pslot_release(2) && !pslots[2].seated &&
               *(void **)test_pslot_c2 == (void *)(pnat_base + PSLOT_VTABLE));
        test_pslot_parent = test_pslot_room;
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
    }
    /* The control positions by name (X4's table at 0x6cf1600: +0x40..+0x48 32-byte strings, inline below 16 characters'
     * room, else a pointer): a position's name and a name's position; the first entry and any past the end are none. A
     * continued session's slot saved at a post (pslot_start_post, by name): its first seat at that post, untaken (seated,
     * docked, no controller: the ship's own stays X4's), P_2's position the post's, the name used once; a name the table
     * does not have: refused (start_post), nothing seated. */
    {
        static unsigned char table[0x60], names[4][32];
        static char longname[] = "engineeringcontrol";
        void *saved_table = NULL;
        memcpy(&saved_table, pnat_base + PSLOT_POST_NAMES, 8);
        memset(names, 0, sizeof(names));
        memcpy(names[1], "aipilot", 7);
        *(uint64_t *)(names[1] + 0x10) = 7;
        *(uint64_t *)(names[1] + 0x18) = 15;
        memcpy(names[2], "gunnercontrol", 13);
        *(uint64_t *)(names[2] + 0x10) = 13;
        *(uint64_t *)(names[2] + 0x18) = 15;
        {
            char *heap = longname;
            memcpy(names[3], &heap, 8);
            *(uint64_t *)(names[3] + 0x10) = 18;
            *(uint64_t *)(names[3] + 0x18) = 31;
        }
        {
            void *begin = names, *end = names + 4, *at = table;
            memset(table, 0, sizeof(table));
            memcpy(table + 0x40, &begin, 8);
            memcpy(table + 0x48, &end, 8);
            memcpy(pnat_base + PSLOT_POST_NAMES, &at, 8);
        }
        char name[PSLOT_POST_NAME_MAX + 1];
        assert(pslot_post_name(2, name, sizeof(name)) && !strcmp(name, "gunnercontrol"));
        assert(pslot_post_name(3, name, sizeof(name)) && !strcmp(name, "engineeringcontrol"));
        assert(!pslot_post_name(0, name, sizeof(name)) && !pslot_post_name(4, name, sizeof(name)) &&
               !pslot_post_name(-1, name, sizeof(name)));
        assert(!pslot_post_name(3, name, 10)); /* no room */
        assert(pslot_post_index("engineeringcontrol") == 3 && pslot_post_index("gunnercontrol") == 2 &&
               !pslot_post_index("bridge") && !pslot_post_index(""));
        void *agent = test_pslot_agent2, *room = test_pslot_room;
        const LONG64 starts = pslot_start_posts;
        test_pslot_reset();
        assert(pslot_arm_using(3));
        pslots[2].player = p2;
        pslot_p1 = p1;
        memset(p2 + 0x70, 0, 8);
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
        test_pslot_parent = test_pslot_room;
        stats.issued = 6;
        memcpy(pslot_start_post[2], "gunnercontrol", 14);
        assert(pslot_seat(2) && pslots[2].seated && pslots[2].docked && pslots[2].dock_checked &&
               !pslots[2].controller && pslots[2].at_post == 2);
        assert(*(int *)(p2 + 0x6ab8) == 2 && !pslot_start_post[2][0] && pslot_start_posts == starts + 1);
        {
            char row[1024];
            assert(pslot_status(row, sizeof(row)) && strstr(row, " start_posts="));
        }
        assert(*(void **)test_pslot_c2 ==
               (void *)(pnat_base + PSLOT_VTABLE)); /* the ship's controller: X4's */
        assert(pslot_release(2) && !pslots[2].seated && !pslots[2].at_post);
        memset(p2 + 0x70, 0, 8);
        assert(pslot_seat(2) && pslots[2].controller == test_pslot_c2 &&
               !pslots[2].at_post); /* used once: the pilot's seat */
        assert(pslot_release(2));
        test_pslot_reset();
        assert(pslot_arm_using(3));
        pslots[2].player = p2;
        pslot_p1 = p1;
        memset(p2 + 0x70, 0, 8);
        stats.issued = 6;
        memcpy(pslot_start_post[2], "bridge", 7);
        assert(!pslot_seat(2) && !strcmp(pslot_why, "start_post") && !pslots[2].seated &&
               pslot_start_posts == starts + 1);
        memset(pslot_start_post, 0, sizeof(pslot_start_post));
        memcpy(pnat_base + PSLOT_POST_NAMES, &saved_table, 8);
    }
    /* Bodies (players/on_foot/pilot_foot_body.h): P_2 into its seat's room through X4's connect at the player slot, in its
     * scope; checked every live pass; off again before the seats' release (the upward pointer back); a connect that
     * lands elsewhere or faults, a roomless seat, a moved body: stop 185. The kill guard at KillRecursive from take-1 (before
     * the first body is in a room) to stop+1 (after the last left), its site checked every live pass. */
    {
        void *agent = test_pslot_agent2, *room = test_pslot_room;
        test_pslot_reset();
        assert(pslot_arm_using(3));
        pslots[2].player = p2;
        pslot_p1 = p1;
        memset(p2 + 0x70, 0, 8);
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
        test_pslot_parent = test_pslot_room;
        stats.issued = 6;
        assert(pslot_seat(2) && pslots[2].seated && !pslots[2].roomless && *(void **)(p2 + 0x70) == room);
        pfbody_connect = test_pfbody_connect;
        pfbody_filter = test_pfbody_filter_object;
        pfoot_armed = 0;
        assert(!pfbody_arm_using() && !strcmp(pstk_arm_why, "bodies_without_foot"));
        pfoot_armed = 1;
        memcpy(region + PFBODY_KILL_SITE, pfbody_kill_bytes, sizeof(pfbody_kill_bytes));
        assert(pfbody_arm_using() && pfbody_armed && !strcmp(pfbody_stage, "armed") &&
               !pfbody_kill_installed);
        uint64_t start = pilot_start, stop = pilot_stop;
        pilot_start = 10;
        pilot_stop = 40; /* take 7: the seats at 6, the bodies after them */
        test_pfbody_calls = 0;
        test_pfbody_mode = 0;
        test_pfbody_removed = 0;
        test_pfbody_cameras_note();
        pfbody_held = 0;
        assert(pfbody_pass(6, 0) && !test_pfbody_calls && pfbody_pass(6, 1) && pfbody_mask == 2 &&
               test_pfbody_calls == 1 && test_pfbody_singleton == p2 && test_pfbody_target == room &&
               *(void **)(p2 + 0x70) == room && test_pslot_singleton() == p1 && !pstk_scope_slot &&
               !strcmp(pfbody_stage, "connected"));
        /* X4 connected it held and with the stand-in camera: no camera of its own, this client's cameras where they were, the
         * hold back to none (live d1s/df2: without it every client's camera became P_2's at take-1). */
        assert(test_pfbody_hold_seen == 1 && !*(int32_t *)(p2 + PFBODY_HOLD) && test_pfbody_cameras_kept() &&
               !p2[PFBODY_LIFECYCLE] && pfbody_held == 1);
        {
            int32_t at;
            memcpy(&at, region + PFBODY_KILL_SITE + 1,
                   4); /* X4's 6-byte call is a 5-byte call to the near page now */
            assert(pfbody_kill_installed && region[PFBODY_KILL_SITE] == 0xe8 &&
                   region + PFBODY_KILL_SITE + 5 + at == pslot_page + PFBODY_KILL_STUB &&
                   !memcmp(region + PFBODY_KILL_SITE + 5, pfbody_kill_bytes + 5, 3) && pfbody_kill_intact());
        }
        assert(pfbody_pass(7, 1) && pfbody_pass(20, 1) && pfbody_checks == 2 &&
               !strcmp(pfbody_stage, "live"));
        /* The site no longer ours: stop. */
        region[PFBODY_KILL_SITE + 1] ^= 1;
        assert(!pfbody_pass(20, 1) && !strcmp(pfbody_why, "body_kill_lost"));
        region[PFBODY_KILL_SITE + 1] ^= 1;
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        pfbody_checks = 2;
        pfbody_stage = "live";
        {
            char row[512];
            assert(pfbody_status(row, sizeof(row)) &&
                   strstr(row, " bodies=live bodies_why=- bodies_mask=2 connects=1/0 body_checks=2"));
        }
        { /* A room change X4 asks for a slot's player that does not walk is held (it stays in its seat's room,
           * players/on_foot/pilot_foot_body.h); the controller step is only for a walking slot. */
            LONG64 held = pfbody_rooms_held, drives = pfbody_drives;
            uint64_t room[2] = {0, 0x1234};
            assert(pslots[2].seated && pslots[2].player);
            pfbody_room(pslots[2].player, pslots[2].player, 1.0, room, NULL, 0, 0);
            assert(pfbody_rooms_held == held + 1 && pfbody_room_asked == 0x1234);
            pfbody_move_drive(pslots[2].player, 1.0);
            assert(pfbody_drives == drives);
            {
                char row[512];
                assert(pfbody_status(row, sizeof(row)) && strstr(row, " drive=") &&
                       strstr(row, " room=1/0/0/0/0 "));
            }
        }
        /* Player::ChangeParent (vtable +0x1380, 0x702f40) camera guard:
         * A synthetic slot player P_2 without a camera whose parent X4 changes OUTSIDE pfbody_guarded() gets
         * the pfbody_no_camera stand-in for the duration of 0x702f40 and has +0x4e8 cleared back to NULL
         * afterwards, leaving Universe+0x3c8/+0x3d0 untouched and preventing stop 222 (slot_camera). */
        {
            pfbody_parent_change_fn const was_native = pfbody_parent_native;
            pfbody_set_camera_fn const was_setter = pfbody_set_camera;
            const LONG64 was_guarded = pfbody_camera_guarded, was_reverted = pfbody_camera_reverted,
                         was_caller = pfbody_camera_caller, was_fails = pfbody_camera_install_fails;
            void *saved_u_cams[2] = {NULL, NULL}, *saved_p2_parent = NULL, *saved_p2_cam = NULL,
                 *saved_p1_parent = NULL, *saved_p1_cam = NULL;
            void *own_cam = test_pview_camera;
            memcpy(saved_u_cams, test_pnat_universe + PFBODY_CAMERAS, sizeof(saved_u_cams));
            memcpy(&saved_p2_parent, p2 + 0x70, 8);
            memcpy(&saved_p2_cam, p2 + PFBODY_CAMERA, 8);
            memcpy(&saved_p1_parent, p1 + 0x70, 8);
            memcpy(&saved_p1_cam, p1 + PFBODY_CAMERA, 8);
            memcpy(test_pnat_universe + PFBODY_CAMERAS, &own_cam, 8);
            memcpy(test_pnat_universe + PFBODY_CAMERAS + 8, &own_cam, 8);
            memset(p2 + PFBODY_CAMERA, 0, 8);
            pfbody_parent_native = test_pfbody_parent_fake;
            pfbody_set_camera = test_pfbody_set_camera_fake;
            InterlockedExchange64(&pfbody_camera_caller, 0);
            test_pfbody_parent_calls = test_pfbody_parent_saw_standin = test_pfbody_parent_made_cam = 0;
            test_pfbody_parent_force_hijack = 0;
            test_pfbody_set_camera_calls = 0;
            test_pfbody_set_camera_last = NULL;
            {
                char row[512];
                assert(pfbody_status(row, sizeof(row)) && strstr(row, " camera_caller=-"));
            }
            /* 1. P_2 parent change outside pfbody_guarded(): stand-in held during 0x702f40, cleared after,
             *    Universe+0x3c8/+0x3d0 untouched, P_2+0x4e8 empty, first caller recorded, and ptele_x4_took(2) == NULL. */
            pfbody_parent_change(p2, room, NULL, test_pfbody_elsewhere, NULL, 1);
            const LONG64 first_caller = pfbody_camera_caller;
            {
                void *after_cam = (void *)1, *after_parent = NULL, *u_cams[2] = {NULL, NULL};
                memcpy(&after_cam, p2 + PFBODY_CAMERA, 8);
                memcpy(&after_parent, p2 + 0x70, 8);
                memcpy(u_cams, test_pnat_universe + PFBODY_CAMERAS, sizeof(u_cams));
                assert(test_pfbody_parent_calls == 1 && test_pfbody_parent_saw_standin == 1 &&
                       test_pfbody_parent_made_cam == 0 && after_parent == (void *)test_pfbody_elsewhere &&
                       after_cam == NULL && u_cams[0] == own_cam && u_cams[1] == own_cam &&
                       pfbody_camera_guarded == was_guarded + 1 && pfbody_camera_reverted == was_reverted &&
                       first_caller != 0 && ptele_x4_took(2) == NULL);
            }
            /* 2. Nested inside pfbody_guarded(): stand-in already present -> preserved for outer caller. */
            {
                void *standin = pfbody_no_camera, *after_cam = NULL;
                memcpy(p2 + PFBODY_CAMERA, &standin, 8);
                pfbody_parent_change(p2, test_pfbody_elsewhere, NULL, room, NULL, 1);
                memcpy(&after_cam, p2 + PFBODY_CAMERA, 8);
                assert(test_pfbody_parent_calls == 2 && test_pfbody_parent_saw_standin == 2 &&
                       after_cam == standin && pfbody_camera_guarded == was_guarded + 1);
                memset(p2 + PFBODY_CAMERA, 0, 8);
            }
            /* 3. Fallback if X4 overwrote Universe+0x3c8/+0x3d0 anyway: +0x3c8 via 0x97df60, +0x3d0 plain write.
             *    Also confirms pfbody_camera_caller stays pinned to the FIRST guarded caller. */
            test_pfbody_parent_force_hijack = 1;
            pfbody_parent_change(p2, room, NULL, test_pfbody_elsewhere, NULL, 1);
            test_pfbody_parent_force_hijack = 0;
            {
                void *after_cam = (void *)1, *u_cams[2] = {NULL, NULL};
                memcpy(&after_cam, p2 + PFBODY_CAMERA, 8);
                memcpy(u_cams, test_pnat_universe + PFBODY_CAMERAS, sizeof(u_cams));
                assert(test_pfbody_parent_calls == 3 && test_pfbody_set_camera_calls == 1 &&
                       test_pfbody_set_camera_last == own_cam && u_cams[0] == own_cam && u_cams[1] == own_cam &&
                       after_cam == NULL && pfbody_camera_reverted == was_reverted + 1 &&
                       pfbody_camera_caller == first_caller);
            }
            /* 4. Slot 1 (P_1) passes straight through untouched (no stand-in, X4 makes P_1's camera normally). */
            memset(p1 + PFBODY_CAMERA, 0, 8);
            pfbody_parent_change(p1, NULL, NULL, room, NULL, 1);
            {
                void *p1_cam = NULL;
                memcpy(&p1_cam, p1 + PFBODY_CAMERA, 8);
                assert(test_pfbody_parent_calls == 4 && test_pfbody_parent_saw_standin == 3 &&
                       p1_cam == (void *)test_pfbody_x4_camera);
            }
            /* 5. Failed pfbody_parent_install(1) counts failures and emits one crash_note row (not silent). */
            {
                const int was_inst = pfbody_parent_installed;
                pfbody_parent_installed = 0;
                InterlockedExchange64(&pfbody_camera_install_fails, 0);
                pfbody_parent_install(1);
                assert(!pfbody_parent_installed && pfbody_camera_install_fails == 1);
                pfbody_parent_install(1);
                assert(!pfbody_parent_installed && pfbody_camera_install_fails == 2);
                pfbody_parent_installed = was_inst;
            }
            {
                char row[512], expect[64];
                snprintf(expect, sizeof(expect), " camera_caller=%llx", (unsigned long long)first_caller);
                assert(pfbody_status(row, sizeof(row)) && strstr(row, " camera=") && strstr(row, expect));
            }
            memcpy(p1 + 0x70, &saved_p1_parent, 8);
            memcpy(p1 + PFBODY_CAMERA, &saved_p1_cam, 8);
            memcpy(p2 + 0x70, &saved_p2_parent, 8);
            memcpy(p2 + PFBODY_CAMERA, &saved_p2_cam, 8);
            memcpy(test_pnat_universe + PFBODY_CAMERAS, saved_u_cams, sizeof(saved_u_cams));
            pfbody_parent_native = was_native;
            pfbody_set_camera = was_setter;
            InterlockedExchange64(&pfbody_camera_guarded, was_guarded);
            InterlockedExchange64(&pfbody_camera_reverted, was_reverted);
            InterlockedExchange64(&pfbody_camera_caller, was_caller);
            InterlockedExchange64(&pfbody_camera_install_fails, was_fails);
        }
        /* stop+1: off before the release, the upward pointer back; the release then finds the seat as it left it. */
        assert(pfbody_pass(41, 0) && !pfbody_mask && test_pfbody_calls == 2 && !test_pfbody_target &&
               test_pfbody_singleton == p2 && *(void **)(p2 + 0x70) == room &&
               !strcmp(pfbody_stage, "released") && pfbody_disconnects == 1);
        assert(!test_pfbody_parking); /* the seat ends: X4 may give the ship to a highway's traffic */
        /* Off its room held: X4 did not kill it 'removed' (live d1s: the game over in the teardown, stop 163), the hold back. */
        assert(test_pfbody_hold_seen == 1 && !test_pfbody_removed && !p2[PFBODY_LIFECYCLE] &&
               !*(int32_t *)(p2 + PFBODY_HOLD) && test_pfbody_cameras_kept() && pfbody_held == 2);
        assert(!pfbody_kill_installed &&
               !memcmp(region + PFBODY_KILL_SITE, pfbody_kill_bytes, 8)); /* X4's call back */
        assert(pfbody_kill_install()); /* for the live checks below */
        assert(pslot_release(2) && !pslots[2].seated && !*(void **)(p2 + 0x70));
        /* A player without a seat (dead) hangs on nothing and has its own vector, while the record names the old room:
         * no failure (report of 23 Dec: 'leave=parent' at a dead player's click stopped every client, 164). */
        {
            const LONG64 fails = pslot_leave_fails, seatless = pslot_leave_seatless;
            assert(pslots[2].room == room && pslot_enter(2) && pslot_leave(2));
            assert(pslot_leave_fails == fails && pslot_leave_seatless == seatless + 1 && !pslot_leave_last);
            /* ...also when the record names no room any more (pslot_retire), where the vector's check failed. */
            pslots[2].room = NULL;
            assert(pslot_enter(2) && pslot_leave(2) && pslot_leave_seatless == seatless + 2);
            pslots[2].room = room;
            /* Without a seat but under something else: still a failure. */
            void *stray = test_pfbody_elsewhere;
            memcpy(p2 + 0x70, &stray, 8);
            assert(pslot_enter(2) && !pslot_leave(2) && !strcmp(pslot_leave_last, "parent") &&
                   pslot_leave_fails == fails + 1 && pslot_leave_seatless == seatless + 2);
            InterlockedExchange64(&pslot_leave_fails, fails);
            InterlockedExchange64(&pslot_leave_seatless, seatless);
        }
        /* Moved off the room while live: stop. */
        memset(p2 + 0x70, 0, 8);
        assert(pslot_seat(2));
        assert(pfbody_connect_slot(2) && pfbody_mask == 2);
        {
            void *other = test_pfbody_elsewhere;
            memcpy(p2 + 0x70, &other, 8);
        }
        assert(!pfbody_pass(21, 1) && !strcmp(pfbody_why, "body_moved") && pfoot_failed &&
               !strcmp(pfoot_why, "body_moved"));
        memcpy(p2 + 0x70, &room, 8);
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        assert(pfbody_disconnect_slot(2) && !pfbody_mask && pslot_release(2));
        memset(p2 + 0x70, 0, 8);
        /* A park keeps the body's place for the scripts: marked 'in the universe' as its room is (X4's parent change had
         * cleared it), the seat's end takes the mark off; a room outside the universe and a plain take-off mark nothing. */
        {
            const LONG64 marks = pfbody_marks, unmarks = pfbody_unmarks;
            unsigned char *r = room;
            const unsigned char was = r[PFBODY_PLACED];
            pfbody_mark = test_pfbody_mark;
            pslot_unplace = pfbody_unplace;
            test_pfbody_marked = 0;
            r[PFBODY_PLACED] = 1;
            p2[PFBODY_PLACED] = 0;
            assert(pslot_seat(2) && pfbody_connect_slot(2) && pfbody_disconnect_slot_as(2, 1) &&
                   !pfbody_mask && *(void **)(p2 + 0x70) == room);
            assert(p2[PFBODY_PLACED] == 1 && pfbody_marks == marks + 1 && test_pfbody_marked == 1);
            assert(pslot_release(2) && !p2[PFBODY_PLACED] && pfbody_unmarks == unmarks + 1 &&
                   test_pfbody_marked == 2);
            memset(p2 + 0x70, 0, 8);
            r[PFBODY_PLACED] = 0;
            assert(pslot_seat(2) && pfbody_connect_slot(2) && pfbody_disconnect_slot_as(2, 1) &&
                   !p2[PFBODY_PLACED] && pfbody_marks == marks + 1);
            assert(pslot_release(2) && pfbody_unmarks == unmarks + 1);
            memset(p2 + 0x70, 0, 8);
            r[PFBODY_PLACED] = 1;
            assert(pslot_seat(2) && pfbody_connect_slot(2) && pfbody_disconnect_slot(2) &&
                   !p2[PFBODY_PLACED] && pfbody_marks == marks + 1);
            assert(pslot_release(2));
            memset(p2 + 0x70, 0, 8);
            {
                char out[2048];
                assert(pfbody_status(out, sizeof(out)) && strstr(out, " placed="));
            }
            r[PFBODY_PLACED] = was;
            pfbody_mark = NULL;
            pslot_unplace = NULL;
            InterlockedExchange64(&pfbody_marks, marks);
            InterlockedExchange64(&pfbody_unmarks, unmarks);
        }
        /* A connect that lands elsewhere: off again, the upward pointer back, stop; a fault: stop, the pointer back. */
        assert(pslot_seat(2));
        test_pfbody_mode = 1;
        test_pfbody_calls = 0;
        assert(!pfbody_connect_slot(2) && !strcmp(pfbody_why, "body_connect") && test_pfbody_calls == 2 &&
               !test_pfbody_target && *(void **)(p2 + 0x70) == room && !pfbody_mask &&
               test_pslot_singleton() == p1 && !pstk_scope_slot);
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        test_pfbody_mode = 2;
        assert(!pfbody_connect_slot(2) && !strcmp(pfbody_why, "body_connect_fault") &&
               *(void **)(p2 + 0x70) == room && !pfbody_mask && test_pslot_singleton() == p1);
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        test_pfbody_mode = 0;
        assert(pslot_release(2));
        memset(p2 + 0x70, 0, 8);
        /* X4's own rule, the call as it was before the hold: off its room unheld, the Player is killed 'removed' and X4's
         * event phase reaches its game over (the death module is off here: only the mark). */
        assert(pslot_seat(2) && pfbody_connect_slot(2) && pfbody_mask == 2);
        test_pfbody_connect(p2, test_pfbody_filter_object, NULL, NULL);
        assert(test_pfbody_removed == 1 && p2[PFBODY_LIFECYCLE] == 1);
        test_pfbody_removed = 0;
        p2[PFBODY_LIFECYCLE] = 0;
        memcpy(p2 + 0x70, &room, 8);
        /* Another build kills it however it is held (mode 4): stop 185 body_killed, never the game over unannounced; the
         * mask cleared, the upward pointer back for the release. */
        test_pfbody_mode = 4;
        assert(!pfbody_disconnect_slot(2) && !strcmp(pfbody_why, "body_killed") && pfoot_failed &&
               !pfbody_mask && *(void **)(p2 + 0x70) == room && !*(int32_t *)(p2 + PFBODY_HOLD) &&
               test_pslot_singleton() == p1 && !pstk_scope_slot);
        test_pfbody_mode = 0;
        test_pfbody_removed = 0;
        p2[PFBODY_LIFECYCLE] = 0;
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        /* Already dying: nothing is asked of X4. */
        assert(pfbody_connect_slot(2) && pfbody_mask == 2);
        p2[PFBODY_LIFECYCLE] = 1;
        test_pfbody_calls = 0;
        assert(!pfbody_disconnect_slot(2) && !strcmp(pfbody_why, "body_killed") && !test_pfbody_calls &&
               pfbody_mask == 2);
        p2[PFBODY_LIFECYCLE] = 0;
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        assert(pfbody_disconnect_slot(2) && !pfbody_mask);
        /* X4 gives it a camera however +0x4e8 reads (mode 3): stop body_camera, off again, the upward pointer back (this
         * client's cameras are X4's then: put back by hand here). */
        test_pfbody_mode = 3;
        test_pfbody_calls = 0;
        assert(!pfbody_connect_slot(2) && !strcmp(pfbody_why, "body_camera") && test_pfbody_calls == 2 &&
               !test_pfbody_target && *(void **)(p2 + 0x70) == room && !pfbody_mask &&
               test_pfbody_cameras == 1 && *(void **)(p2 + PFBODY_CAMERA) == (void *)test_pfbody_x4_camera);
        test_pfbody_mode = 0;
        test_pfbody_cameras_back();
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        /* A camera on P_2 from before: refused before X4 is asked. */
        {
            void *had = test_pfbody_x4_camera;
            memcpy(p2 + PFBODY_CAMERA, &had, 8);
        }
        test_pfbody_calls = 0;
        assert(!pfbody_connect_slot(2) && !strcmp(pfbody_why, "body_camera") && !test_pfbody_calls &&
               *(void **)(p2 + 0x70) == room && !pfbody_mask);
        test_pfbody_cameras_back();
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        assert(test_pfbody_cameras_kept() && !*(int32_t *)(p2 + PFBODY_HOLD));
        assert(pslot_release(2));
        memset(p2 + 0x70, 0, 8);
        /* A seat without a cockpit room has no player slot to sit at: refused. */
        memset(test_pslot_ship2 + PSLOT_ROOM, 0, 8);
        test_pslot_parent = test_pslot_ship2;
        assert(pslot_seat(2) && pslots[2].roomless && !pfbody_connect_slot(2) &&
               !strcmp(pfbody_why, "body_seat") && !pfbody_mask);
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        /* At take-1 such a seat gets no body (counted), the session goes on. */
        assert(pfbody_pass(6, 1) && !pfbody_mask && pfbody_roomless == 1 && !pfbody_failed);
        assert(pslot_release(2));
        test_pslot_parent = test_pslot_room;
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
        memset(p2 + 0x70, 0, 8);
        assert(pfbody_kill_uninstall());
        pfbody_armed = 0;
        pfbody_failed = 0;
        pfoot_failed = 0;
        pfbody_why = "-";
        pfoot_why = "-";
        pfbody_stage = "off";
        pfbody_mask = 0;
        pfbody_connects = pfbody_disconnects = pfbody_checks = 0;
        pfbody_connect = NULL;
        pfbody_filter = NULL;
        pfoot_armed = 0;
        pilot_start = start;
        pilot_stop = stop;
    }
    /* Slots 2..N on foot (players/on_foot/pilot_foot_slots.h) and the bodies parked around a get-up. */
    test_pilot_foot_slots_block(region, input, p1, p2);
    /* A slot ship's death (players/slots/pilot_death.h): the session goes on, the slot's records consumed and ignored; a
     * controller change with another cause still stops; the ship MD built becomes the slot's at a fixed tick. */
    {
        void *agent = test_pslot_agent2, *room = test_pslot_room;
        void *null = NULL;
        test_pslot_reset();
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
        test_pslot_parent = test_pslot_room;
        assert(pslot_arm_using(3));
        pslots[2].player = p2;
        pslot_p1 = p1;
        memcpy(p2 + 0x70, &null, 8);
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slots[0].resolved = 1;
        pilot_slots[0].object = test_pnat_ship;
        pilot_slots[0].player = 1;
        pilot_slots[0].saved = 0xa1;
        pilot_slots[0].runtime = 0x1001;
        pilot_slots[1].resolved = 1;
        pilot_slots[1].object = test_pslot_ship2;
        pilot_slots[1].saved = 0xa2;
        pilot_slots[1].runtime = 0x2001;
        pilot_slots[0].seen = pilot_slots[1].seen = 1;
        pilot_slots[0].found = test_pnat_ship;
        pilot_slots[1].found = test_pslot_ship2;
        *(double *)(test_pnat_ship + PDEATH_HULL) = 100.0;
        *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
        *(uint64_t *)(test_pnat_ship + 8) = 0x1001;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2001;
        test_pdeath_ids[0] = 0x1001;
        test_pdeath_ids[1] = 0x2001;
        test_pdeath_ids[2] = 0;
        test_pdeath_objects[0] = test_pnat_ship;
        test_pdeath_objects[1] = test_pslot_ship2;
        test_pdeath_objects[2] = test_pslot_ship2;
        pdeath_find = (pilot_find_fn)test_pdeath_find;
        pdeath_map = test_pdeath_ids;
        pdeath_player = test_pnat_ship;
        {
            int32_t call = (int32_t)((intptr_t)(region + PDEATH_GAME_OVER) -
                                     (intptr_t)(region + PDEATH_GAME_OVER_CALL + 5));
            region[PDEATH_GAME_OVER_CALL] = 0xe8;
            memcpy(region + PDEATH_GAME_OVER_CALL + 1, &call, 4);
        }
        /* Arming: stock piloting and the eject option, every refusal named. */
        pdeath_armed = 0;
        pnat_mode = 0;
        assert(!pdeath_arm_using(5, 0) && !strcmp(pstk_arm_why, "death_without_stock"));
        pnat_mode = PNAT_MODE_STOCK;
        assert(!pdeath_arm_using(PILOT_TICK_MAX + 1u, 0) && !strcmp(pstk_arm_why, "death_delay"));
        test_pnat_eject_option = 0;
        assert(!pdeath_arm_using(5, 0) && !strcmp(pstk_arm_why, "death_eject_off"));
        test_pnat_eject_option = 1;
        assert(pdeath_arm_using(5, 0) && pdeath_armed && !strcmp(pdeath_stage, "armed"));
        assert(!pdeath_arm_using(6, 0) && !strcmp(pstk_arm_why, "death_rerun") && !pdeath_arm_using(5, 1) &&
               pdeath_arm_using(5, 0));
        /* Off: the same text as ever, armed: the dead mask in the declared state. */
        pilot_start = 10;
        pilot_stop = 60;
        pstk_capture_start = 8;
        pstk_first_apply = 11;
        pstk_flight = 0;
        pstk_flight_known = 1;
        *flight = 0;
        *counter = 0;
        *contexts = 1;
        memset(pstk_ring, 0, sizeof(pstk_ring));
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
        pstk_local_active = 1;
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        pilot_failures = 0;
        pslot_failed = 0;
        pslot_why = "-";
        pslot_stage = "armed";
        stats.slot = 2;
        pnat_input = input;
        stats.issued = 6;
        assert(pslot_seat(2) && pslots[2].seated && pslots[2].first_length == pslots[2].length &&
               pslot_hook_install());
        pslot_slot *s = &pslots[2];
        void **cvtable = *(void ***)test_pslot_c2;
        assert(pnat_install(controller));
        int32_t site;
        memcpy(&site, region + PSLOT_CALL_SITE + 1, 4);
        void (*frame)(void *, double) = (void (*)(void *, double))(region + PSLOT_CALL_SITE + 5 + site);
#define TEST_PDEATH_PASS(t, c)                                                                   \
    (stats.issued = (t) - 1, frame(controller, 100.0), stats.issued = (t), test_pdeath_stage(t), \
     pnat_pass(t, c, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock))
        /* 12: alive. The guard in the game over's place from the first pass, X4's call re-pointed. */
        assert(TEST_PDEATH_PASS(12, controller) && !pdeath_dead && pdeath_guard_installed &&
               !strcmp(pdeath_stage, "live") && pdeath_held[0][0xd]);
        {
            int32_t at;
            memcpy(&at, region + PDEATH_GAME_OVER_CALL + 1, 4);
            assert(region[PDEATH_GAME_OVER_CALL] == 0xe8 &&
                   region + PDEATH_GAME_OVER_CALL + 5 + at == pslot_page + PDEATH_STUB);
        }
        /* A controller change without a dying ship: stop, as ever. */
        {
            static unsigned char other[0x100];
            assert(!TEST_PDEATH_PASS(13, other) && !strcmp(pnat_stage, "stock_controller_changed") &&
                   pilot_stop_reason() == PSTK_STOP_REASON && !pdeath_dead);
            pnat_failed = 0;
            pnat_fail_stage = NULL;
            pilot_failures = 0;
            /* Slot 1's controller went with its ship before the pass saw it: a scope must not read it. */
            unsigned char *kept = pnat_controller;
            pnat_controller = other;
            assert(pslot_enter(2) && pslot_leave(2));
            pnat_controller = kept;
        }
        /* Slot 2's hull at zero in this frame: its update is skipped (simulation state: on every client). */
        *(double *)(test_pslot_ship2 + PDEATH_HULL) = 0.0;
        {
            LONG64 updates = s->updates;
            stats.issued = 13;
            test_pslot_call_count = 0;
            frame(controller, 100.0);
            assert(s->updates == updates && test_pslot_call_count == 1 &&
                   test_pslot_calls[0].object == controller);
        }
        /* 14: the ship is whole, the kill still on its way: released in its scope, as the stock eject's order. */
        pfire_armed = 1;
        test_pslot_call_count = 0;
        test_pstk_call_count = 0;
        LONG64 replays = s->replays;
        stats.issued = 14;
        test_pdeath_stage(14);
        assert(pnat_pass(14, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
        pfire_armed = 0;
        assert(pdeath_dead == 2 && pilot_slots[1].dead && !pilot_slots[1].resolved &&
               !pilot_slots[1].object && !s->seated && !s->controller && test_pslot_count('X') == 1 &&
               *(void **)test_pslot_c2 == (void *)(region + PSLOT_VTABLE) && !*(void **)(p2 + 0x70) &&
               !pview_slot_player);
        /* Its record: consumed, its hash stays, nothing replayed, no fire, no view. */
        assert(pstk_slot_frames[1].tick == 14 && s->replays == replays && !pstk_fire_on[1] &&
               pdeath_slots[1].dead_tick == 14 && pdeath_slots[1].deaths == 1);
        {
            char text[256];
            assert(pstk_frame_text(text, sizeof(text)) && strstr(text, "|S2:1:") &&
                   !strcmp(text + strlen(text) - 3, "|D2"));
        }
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "die:2") && !pdeath_take_events());
        }
        /* Slot 1's ship goes: the eject took the controller. Flying: flight control off once, as the stock callback would, on every client. */
        pstk_flight = 1;
        *flight = 1;
        *(double *)(test_pnat_ship + PDEATH_HULL) = 0.0;
        {
            static unsigned char suit_controller[0x100];
            test_pstk_call_count = 0;
            assert(TEST_PDEATH_PASS(15, suit_controller));
            assert(pdeath_dead == 3 && pilot_slots[0].dead && !pnat_controller && !pnat_ship &&
                   !pstk_flight && !*flight && test_pstk_count('L') == 1 && test_pstk_count('-') == 1);
            assert(!test_pstk_count('s') && !pstk_frame_events && pstk_frame_hash && !pstk_fire_on[0]);
            {
                const char *events = pdeath_take_events();
                assert(events && !strcmp(events, "die:1"));
            }
            /* Dead: no flight or controller check, no replay; the aim of X4's player between ships is not a stop. */
            test_pstk_call_count = 0;
            assert(TEST_PDEATH_PASS(16, suit_controller) && !test_pstk_count('s') &&
                   !strcmp(pdeath_stage, "dead"));
            assert(TEST_PDEATH_PASS(17, NULL));
        }
        /* The capture goes on without aim and view; a dead slot's record is valid and ignored. */
        {
            unsigned char rec2[PSTK_BYTES_MAX];
            unsigned len2 = 0;
            const char *why2 = "";
            pstk_capture_slot = 1;
            assert(pstk_capture(17, rec2, &len2, &why2) && !(rec2[1] & (PSTK_FLAG_AIM | PSTK_FLAG_VIEW)));
            pstk_capture_slot = 2;
            memset(pstk_locals, 0, sizeof(pstk_locals));
        }
        /* The MD answer before its time is refused. */
        assert(!pdeath_ship(2, 0x2002));
        /* 19 and 20: dead+5, the probe raises the MD event; the answer for a slot waiting for one. */
        assert(TEST_PDEATH_PASS(18, NULL));
        assert(TEST_PDEATH_PASS(19, NULL) && pdeath_slots[1].state == PDEATH_CREATING);
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "create:2"));
        }
        assert(pdeath_ship(2, 0x2002) && !pdeath_ship(2, 0x2003) && !pdeath_ship(1, 0x1002));
        assert(TEST_PDEATH_PASS(20, NULL) && pdeath_slots[0].state == PDEATH_CREATING &&
               pdeath_ship(1, 0x1002));
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "create:1"));
        }
        for (uint64_t t = 21; t < 34; t++) {
            assert(TEST_PDEATH_PASS(t, NULL));
        }
        /* 34: slot 2's new ship is the slot's: the first store again, seated in its scope; the local controls get their edge. */
        *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2002;
        test_pdeath_ids[1] = 0x2002;
        {
            void *a = test_pslot_agent2;
            memcpy(test_pslot_ship2 + 0x200, &a, 8);
        }
        s->store[test_pslot_store_offset(0x2f4b750)] = 0x7f;
        memset(&pstk_build, 0, sizeof(pstk_build));
        {
            unsigned char first = s->first[test_pslot_store_offset(0x2f4b720)];
            assert(TEST_PDEATH_PASS(34, NULL));
            assert(pdeath_dead == 1 && !pilot_slots[1].dead && pilot_slots[1].renewed &&
                   pilot_slots[1].runtime == 0x2002 && pilot_slots[1].resolved &&
                   pilot_slots[1].object == test_pslot_ship2 && s->seated && s->controller == test_pslot_c2 &&
                   *(void **)(p2 + 0x70) == (void *)test_pslot_room && pview_slot_player == p2 &&
                   pdeath_slots[1].respawns == 1 && s->store[test_pslot_store_offset(0x2f4b720)] == first &&
                   s->store[test_pslot_store_offset(0x2f4b750)] == 0x5a && pstk_build.count == 1 &&
                   pstk_build.events[0].kind == PSTK_SPACE && pstk_build.events[0].value == 1);
        }
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "live:2"));
        }
        /* X4 skips the frame call when its player has no PlayerController: with slot 1 dead slot 2 still updates, from the pass. */
        {
            LONG64 updates = s->updates;
            stats.issued = 35;
            pslot_update_tick = 33;
            test_pslot_call_count = 0;
            assert(pslot_check(35) && s->updates == updates + 1 && test_pslot_call_count == 1 &&
                   test_pslot_calls[0].object == test_pslot_c2);
            pilot_slots[0].dead = 0;
            assert(!pslot_check(35) && !strcmp(pslot_why, "update_missing"));
            pilot_slots[0].dead = 1;
            pslot_failed = 0;
            pslot_why = "-";
            pslot_stage = "live";
        }
        /* A presenting client whose slot is dead has no player to act as: local ids are dropped. */
        {
            LONG64 dropped = pstk_dropped;
            unsigned saved_present = pres_slot;
            pres_slot = 1;
            pnat_dispatch_action(map, 0xa9);
            assert(pstk_dropped == dropped + 1);
            pres_slot = saved_present;
        }
        memset(&pstk_build, 0, sizeof(pstk_build));
        /* Only a previously seen ship disappears. Both hull bounds are strict. */
        {
            pilot_slot probe = {0};
            unsigned char image[PDEATH_HULL + sizeof(double)] = {0};
            assert(!pdeath_dying(&probe));
            probe.seen = 1;
            assert(pdeath_dying(&probe));
            probe.found = image;
            double hull = -PDEATH_HULL_EPSILON;
            memcpy(image + PDEATH_HULL, &hull, sizeof(hull));
            assert(!pdeath_dying(&probe));
            hull *= 0.5;
            memcpy(image + PDEATH_HULL, &hull, sizeof(hull));
            assert(pdeath_dying(&probe));
            hull = PDEATH_HULL_EPSILON;
            memcpy(image + PDEATH_HULL, &hull, sizeof(hull));
            assert(!pdeath_dying(&probe));
            /* A script's destroy order: the hull is whole, X4 is taking the ship away. */
            hull = 1000.0;
            memcpy(image + PDEATH_HULL, &hull, sizeof(hull));
            assert(!pdeath_dying(&probe));
            image[PDEATH_LIFECYCLE] = 1;
            assert(pdeath_dying(&probe));
            image[PDEATH_LIFECYCLE] = 2;
            assert(pdeath_dying(&probe));
        }
        /* Held state and range have independent rows. Preserve the raw range sign bit. */
        {
            const unsigned char state_last = pdeath_held[0][511], range_last = pdeath_held[1][511];
            const unsigned char range_first = pdeath_held[1][0];
            pdeath_held[0][511] = pdeath_held[1][511] = pdeath_held[1][0] = 0;
            pstk_event edge = {PSTK_STATE, 511, 1};
            pdeath_note(&edge);
            assert(pdeath_held[0][511] == 1 && !pdeath_held[1][511]);
            edge.id = 512;
            pdeath_note(&edge);
            assert(!pdeath_held[1][0]);
            edge.id = 511;
            edge.kind = PSTK_RANGE;
            edge.value = 1u << 31;
            pdeath_note(&edge);
            assert(pdeath_held[1][511] == 1);
            edge.kind = PSTK_SPACE;
            edge.value = 0;
            pdeath_note(&edge);
            assert(pdeath_held[0][511] && pdeath_held[1][511]);
            edge.kind = PSTK_STATE;
            pdeath_note(&edge);
            assert(!pdeath_held[0][511] && pdeath_held[1][511]);
            pdeath_held[0][511] = state_last;
            pdeath_held[1][511] = range_last;
            pdeath_held[1][0] = range_first;
        }
        /* A missing ship bypasses the adoption window only when armed. The last tick is included. */
        {
            const uint64_t saved_window = pveh_allow_until;
            const int armed_before = pdeath_armed;
            pdeath_armed = 0;
            pveh_allow(100);
            assert(!pveh_adopt_ok(100, NULL) && !pveh_adopt_ok(100, test_pnat_ship));
            pdeath_armed = 1;
            assert(pveh_allow_until == 100 + PVEH_WINDOW && pveh_adopt_ok(100 + PVEH_WINDOW, test_pnat_ship));
            assert(!pveh_adopt_ok(101 + PVEH_WINDOW, test_pnat_ship) &&
                   pveh_adopt_ok(101 + PVEH_WINDOW, NULL));
            pveh_allow(UINT64_MAX - PVEH_WINDOW + 1);
            assert(!pveh_allow_until && !pveh_adopt_ok(0, test_pnat_ship));
            pveh_allow_until = saved_window;
            pdeath_armed = armed_before;
        }
        /* A claim on the new ship answers to the slot's saved ID. */
        assert(hitn_runtime_of(0xa2) == 0x2002);
        /* 35: slot 1 without a ship: named. With it: controller and ship latched, what its records left held released. */
        {
            pdeath_slot *d = &pdeath_slots[0];
            uint64_t answer = d->ship;
            d->ship = 0;
            assert(!pdeath_seat(1, controller) && !strcmp(pdeath_why, "respawn_no_ship") && pdeath_failed);
            pdeath_failed = 0;
            pdeath_why = "-";
            pilot_slots[0].dead = 1;
            d->ship = answer;
            *(double *)(test_pnat_ship + PDEATH_HULL) = 100.0;
            *(uint64_t *)(test_pnat_ship + 8) = 0x1002;
            test_pdeath_ids[0] = 0x1002;
            static unsigned char wrong[0x100];
            assert(!pdeath_seat(1, wrong) && !strcmp(pdeath_why, "respawn_not_in_control") &&
                   pilot_slots[0].dead && !pnat_controller);
            pdeath_failed = 0;
            pdeath_why = "-";
            /* X4's teleport put the player into the new ship on foot (a big ship's bridge): they live there. Neither
             * seated nor inside: the slot waits, and only the wait's end is a stop. */
            {
                static unsigned char walker[0x100], other[0x800];
                const pilot_slot slot_before = pilot_slots[0];
                const pdeath_slot death_before = *d;
                const unsigned dead_before = pdeath_dead, state_before = (unsigned)pfoot_state;
                const uint64_t transition_before = pfoot_transition_tick;
                const int foot_before = pfoot_armed, suit_before = pveh_in_suit;
                const unsigned flight_before = pstk_flight, known_before = pstk_flight_known;
                const int capturing_before = pstk_capturing, local_before = pfoot_local_fp;
                const unsigned capture_before = pstk_capture_slot, count_before = pstk_build.count;
                const int on_before = pfoot_on;
                const LONG64 edges_before = pfoot_edges_recorded, recorded_before = pstk_recorded;
                const LONG64 max_before = pstk_max_events;
                const unsigned char held_before = pdeath_held[0][0xd];
                unsigned char *const ship_before = pnat_ship;
                (void)pdeath_take_events();
                memset(walker, 0, sizeof(walker));
                *(uint64_t *)(other + 8) = 0x7777;
                pveh_player_test = walker;
                pveh_around_test = test_pdeath_around;
                test_pdeath_around_ship = other;
                pfoot_armed = 1;
                d->state = PDEATH_CREATING;
                d->seat_tick = 34;
                /* in another ship, then in a controller that holds something else: waits, says so once */
                assert(pdeath_arrive_first(34, NULL) && pilot_slots[0].dead && !pdeath_failed);
                assert(!strcmp(pdeath_take_events(), "wait:1"));
                assert(pdeath_arrive_first(35, wrong) && pdeath_arrive_first(33 + PDEATH_ARRIVE_WAIT, NULL) &&
                       pilot_slots[0].dead && !pdeath_failed && !pdeath_take_events());
                assert(!pdeath_arrive_first(34 + PDEATH_ARRIVE_WAIT, NULL) &&
                       !strcmp(pdeath_why, "respawn_not_in_control") && pdeath_failed);
                pdeath_failed = 0;
                pdeath_why = "-";
                /* on foot in the new ship: alive, no controller, walking from this tick */
                test_pdeath_around_ship = test_pnat_ship;
                pveh_in_suit = 1;
                pstk_flight = !*PNAT_U8(PNAT_FLIGHT);
                pstk_capturing = 1;
                pstk_capture_slot = 1;
                pfoot_local_fp = 1;
                pfoot_on = 0;
                pdeath_held[0][0xd] = 1;
                assert(pdeath_arrive_first(40, NULL) && !pdeath_failed && !pilot_slots[0].dead &&
                       pilot_slots[0].runtime == 0x1002 && pilot_slots[0].object == test_pnat_ship);
                assert(!(pdeath_dead & 1u) && d->state == PDEATH_ALIVE &&
                       d->respawns == death_before.respawns + 1 && !pveh_in_suit && !pnat_controller &&
                       pnat_ship == test_pnat_ship && pfoot_state == PFOOT_WALKING && pfoot_transition_tick == 40 &&
                       pstk_flight == *PNAT_U8(PNAT_FLIGHT) && pstk_flight_known);
                assert(!strcmp(pdeath_take_events(), "live:1,foot:1"));
                /* what was held at the death is let go; the walking context's edge, lost to the dead slot, goes again */
                assert(!pdeath_held[0][0xd] && pstk_build.count == count_before + 1);
                assert(pstk_build.events[count_before].kind == PSTK_SPACE &&
                       pstk_build.events[count_before].id == PFOOT_CONTEXT &&
                       pstk_build.events[count_before].value == 1);
                assert(pfoot_edges_recorded == edges_before + 1);
                pfoot_edges_recorded = edges_before;
                pstk_recorded = recorded_before;
                pstk_max_events = max_before;
                pstk_build.count = count_before;
                pstk_capturing = capturing_before;
                pstk_capture_slot = capture_before;
                pfoot_local_fp = local_before;
                pfoot_on = on_before;
                pdeath_held[0][0xd] = held_before;
                /* a walk that is not ours to follow is no arrival */
                pilot_slots[0] = slot_before;
                *d = death_before;
                d->seat_tick = 34;
                pdeath_dead = dead_before;
                pfoot_armed = 0;
                assert(pdeath_arrive_first(40, NULL) && pilot_slots[0].dead && !pdeath_failed);
                pilot_slots[0] = slot_before;
                *d = death_before;
                pdeath_dead = dead_before;
                pfoot_armed = foot_before;
                pfoot_state = state_before;
                pfoot_transition_tick = transition_before;
                pveh_in_suit = suit_before;
                pstk_flight = flight_before;
                pstk_flight_known = known_before;
                pnat_ship = ship_before;
                pveh_player_test = NULL;
                pveh_around_test = NULL;
                (void)pdeath_take_events();
            }
            test_pstk_call_count = 0;
            assert(TEST_PDEATH_PASS(35, controller));
            assert(!pdeath_dead && pnat_controller == controller && pnat_ship == test_pnat_ship &&
                   pilot_slots[0].renewed && pilot_slots[0].player && pilot_slots[0].runtime == 0x1002 &&
                   d->respawns == 1);
            assert(test_pstk_calls[0].what == 's' && test_pstk_calls[0].id == 0xd &&
                   !test_pstk_calls[0].value); /* released, then this tick's record presses again */
            {
                const char *events = pdeath_take_events();
                assert(events && !strcmp(events, "live:1"));
            }
            char text[256];
            assert(pstk_frame_text(text, sizeof(text)) && !strcmp(text + strlen(text) - 3, "|D0"));
        }
        /* 36: slot 2 again, the kill already through: the controller stays with the ship under its copy; its entries do nothing. */
        pilot_slots[1].found = NULL;
        {
            test_pslot_call_count = 0;
            assert(TEST_PDEATH_PASS(36, controller));
            assert(pdeath_dead == 2 && !s->seated && !s->controller && !test_pslot_count('X') &&
                   *(void ***)test_pslot_c2 == cvtable && pslot_is_retired(test_pslot_c2) &&
                   !*(void **)(p2 + 0x70));
            ((void (*)(void *, double))cvtable[33])(test_pslot_c2, 100.0);
            ((void (*)(void *, void *, void *))cvtable[34])(test_pslot_c2, (void *)1, (void *)2);
            ((void (*)(void *, void *, void *, void *))cvtable[35])(test_pslot_c2, (void *)1, (void *)2,
                                                                    (void *)3);
            ((void (*)(void *, void *, void *, char))cvtable[36])(test_pslot_c2, (void *)1, (void *)2, 4);
            assert(!pnat_failed && !pslot_failed);
            unsigned char a = 7;
            assert(pslot_authority(test_pslot_c2, &a) && a == 1);
        }
        /* The resolve: a dead slot has no ship, a renewed one needs no saved identity or controller. */
        {
            pilot_slot probe;
            memset(&probe, 0, sizeof(probe));
            probe.reversed = 1;
            probe.runtime = 0x2002;
            probe.dead = 1;
            probe.saved = 0xa2;
            assert(!pilot_resolve(&probe, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                   !probe.found);
            probe.dead = 0;
            probe.renewed = 1;
            assert(pilot_resolve(&probe, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                   probe.seen && probe.found == test_pslot_ship2 && probe.object == test_pslot_ship2);
            probe.runtime = 0x9999;
            assert(!pilot_resolve(&probe, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                   !probe.found && pdeath_dying(&probe));
        }
        /* A hull without a pilot: no controller at +0x200. A stock slot resolves it by its identity alone, from its first
         * pass on (and stays so once the seat's controller is there); another slot, or a hull that lost its controller, not. */
        {
            const pilot_slot kept = pilot_slots[1];
            const unsigned stock = pilot_stock_slots;
            const LONG64 bare = pilot_bare;
            void *held = NULL, *none = NULL;
            memcpy(&held, test_pslot_ship2 + 0x200, 8);
            memcpy(test_pslot_ship2 + 0x200, &none, 8);
            pilot_slot *b = &pilot_slots[1];
            memset(b, 0, sizeof(*b));
            b->reversed = 1;
            b->runtime = 0x2002;
            b->saved = world_identity_lookup(0x2002);
            pilot_stock_slots = 1u;
            assert(!pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) && !b->bare &&
                   b->found == test_pslot_ship2 && !strcmp(b->why, "no_controller")); /* not a stock slot */
            pilot_stock_slots = 3u;
            b->seen = 1;
            assert(!pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                   !b->bare); /* it had one and lost it */
            b->seen = 0;
            assert(pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) && b->bare &&
                   b->resolved && b->seen && b->object == test_pslot_ship2 && !b->agent && !b->solver &&
                   !b->player && pilot_bare == bare + 1 && !strcmp(b->why, "-") &&
                   !strcmp(b->bare_why, "no_controller"));
            /* a controller that is not this hull's flight (no Agent of this ship behind it): the same */
            {
                static unsigned char other[0x80];
                void *o = other;
                pilot_slot was = *b;
                memset(other, 0, sizeof(other));
                memset(b, 0, sizeof(*b));
                b->reversed = 1;
                b->runtime = 0x2002;
                b->saved = was.saved;
                memcpy(test_pslot_ship2 + 0x200, &o, 8);
                assert(pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) && b->bare &&
                       !strcmp(b->bare_why, "controller_back") && pilot_bare == bare + 2);
                {
                    void *ship = test_pslot_ship2;
                    memcpy(other + 0x28, &ship, 8);
                    memset(b, 0, sizeof(*b));
                    b->reversed = 1;
                    b->runtime = 0x2002;
                    b->saved = was.saved;
                }
                assert(pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) && b->bare &&
                       !strcmp(b->bare_why, "no_agent") && pilot_bare == bare + 3);
                memcpy(test_pslot_ship2 + 0x200, &none, 8);
                *b = was;
                pilot_bare = bare + 1;
            }
            /* riding a highway as traffic (stop 161, 27 Nov): X4's HighwayShipController in front of the slot's own controller;
             * a stock slot's ship resolves by its identity (why highway), counted for the stop row */
            {
                static __attribute__((aligned(16))) unsigned char hsc[0x100];
                void *h = hsc, *vt = X4P(HIGHWAY_SHIP_CONTROLLER_VTABLE);
                pilot_slot was = *b;
                memset(hsc, 0, sizeof(hsc));
                memcpy(hsc, &vt, 8);
                memcpy(hsc + 0x80, &held, 8);
                {
                    void *ship = test_pslot_ship2;
                    memcpy(hsc + 0x28, &ship, 8);
                }
                memset(b, 0, sizeof(*b));
                b->reversed = 1;
                b->runtime = 0x2002;
                b->saved = was.saved;
                b->seen = 1;
                memcpy(test_pslot_ship2 + 0x200, &h, 8);
                const LONG64 ticks = pilot_highway_ticks;
                const uint64_t issued = stats.issued;
                stats.issued = 1066;
                pilot_highway_first = 0;
                pilot_highway_slot = 0;
                assert(pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                       b->resolved && b->object == test_pslot_ship2 && !b->agent &&
                       !strcmp(b->why, "highway") && !b->bare && pilot_highway_ticks == ticks + 1 &&
                       pilot_highway_first == 1066 && pilot_highway_slot == 2);
                {
                    pilot_slot probe;
                    memset(&probe, 0, sizeof(probe));
                    probe.reversed = 1;
                    probe.runtime = 0x2002;
                    probe.saved = was.saved;
                    probe.seen = 1; /* not a slot of the table */
                    assert(!pilot_resolve(&probe, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                           pilot_highway_ticks == ticks + 1);
                }
                memcpy(test_pslot_ship2 + 0x200, &none, 8);
                *b = was;
                stats.issued = issued;
                pilot_highway_ticks = ticks;
                pilot_highway_first = 0;
                pilot_highway_slot = 0;
            }
            memcpy(test_pslot_ship2 + 0x200, &held, 8); /* the seat's controller arrives: still so */
            assert(pilot_resolve(b, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                   b->object == test_pslot_ship2 && !b->agent && pilot_bare == bare + 1);
            {
                pilot_slot probe;
                memset(&probe, 0, sizeof(probe));
                probe.reversed = 1;
                probe.runtime = 0x2002;
                probe.saved = b->saved;
                memcpy(test_pslot_ship2 + 0x200, &none, 8);
                assert(!pilot_resolve(&probe, (pilot_find_fn)test_pdeath_find, test_pdeath_ids, NULL) &&
                       !probe.bare);
                memcpy(test_pslot_ship2 + 0x200, &held, 8);
            } /* not a slot of the table */
            pilot_slots[1] = kept;
            pilot_stock_slots = stock;
            pilot_bare = bare;
        }
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "die:2"));
        }
        /* 37: X4's game over stays out of reach in the same way below; first the suit. Slot 2 dead again, now with a suit:
         * the seat on what MD built, no ship of the slot's, its records still ignored. */
        {
            void *a = test_pslot_agent2;
            memcpy(test_pslot_ship2 + 0x200, &a, 8);
            memset(pslots[2].retired, 0, sizeof(pslots[2].retired));
        }
        pdeath_suit = 1;
        pdeath_slots[1].state = PDEATH_ALIVE;
        pilot_slots[1].dead = 0;
        pdeath_dead = 0;
        pilot_slots[1].seen = 1;
        pilot_slots[1].found = NULL;
        pdeath_slots[1].ship = 0;
        test_pslot_ship_vt[PDEATH_KILL_SLOT] = (void *)test_pdeath_kill;
        test_pdeath_kills = 0;
        assert(TEST_PDEATH_PASS(37, controller) && pdeath_dead == 2 && pdeath_slots[1].suit_tick == 42);
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "die:2,suit:2"));
        }
        assert(!pdeath_suit_ship(1, 0x2003) && pdeath_suit_ship(2, 0x2003) && !pdeath_suit_ship(2, 0x2009));
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2003;
        test_pdeath_ids[2] = 0x2003;
        *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
        for (uint64_t t = 38; t < 42; t++) {
            assert(TEST_PDEATH_PASS(t, controller) && !s->seated);
        }
        assert(TEST_PDEATH_PASS(42, controller) && s->seated && s->ship == test_pslot_ship2 &&
               s->runtime == 0x2003 && pdeath_slots[1].in_suit && pilot_slots[1].dead && pdeath_dead == 2 &&
               pdeath_slots[1].state == PDEATH_CREATING && *(void **)(p2 + 0x70) == (void *)test_pslot_room &&
               !pdeath_slots[1].suit_tick);
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "insuit:2,create:2"));
        }
        /* In the suit: the update in its scope, no record replayed, the local ids run in the scope again. */
        {
            LONG64 updates = s->updates, replays2 = s->replays;
            assert(TEST_PDEATH_PASS(43, controller) && s->updates == updates + 1 && s->replays == replays2);
            unsigned saved_present = pres_slot;
            pres_slot = 2;
            assert(pres_has_seat());
            pres_slot = saved_present;
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) && strstr(row, " dead=2 delay=5 suit=1 ") &&
                   strstr(row, " d2=2/3/1/37/suit"));
        }
        /* An answer that never came on a client: named, not a silent difference. */
        {
            pdeath_slot *d = &pdeath_slots[1];
            pdeath_slot kept = *d;
            d->in_suit = 0;
            d->suit_tick = 44;
            d->suit = 0;
            assert(pdeath_suit_pass(2, 43) && d->suit_tick == 44);
            assert(!pdeath_suit_pass(2, 44) && !strcmp(pdeath_why, "suit_no_ship") && pdeath_failed);
            assert(!d->suit_tick && pdeath_suit_pass(2, 45));
            *d = kept;
            pdeath_failed = 0;
            pdeath_why = "-";
            pdeath_stage = "dead";
        }
        /* The suit gone by another way than a hit: the seat ends, the slot stays dead. */
        {
            pdeath_slot *d = &pdeath_slots[1];
            uint64_t id = test_pdeath_ids[2];
            unsigned char *seated_ship = s->ship;
            void *c = s->controller;
            test_pdeath_ids[2] = 0;
            assert(pdeath_suit_pass(2, 44) && !d->in_suit && !s->seated && !s->ship && !s->runtime &&
                   pslot_is_retired(c));
            {
                const char *events = pdeath_take_events();
                assert(events && !strcmp(events, "nosuit:2"));
            }
            /* Back in it for the release below. */
            test_pdeath_ids[2] = id;
            void *a = test_pslot_agent2;
            memcpy(seated_ship + 0x200, &a, 8);
            memset(s->retired, 0, sizeof(s->retired));
            /* It rides a highway as traffic: out of the scene before the take, slot 2's in the take. */
            {
                static unsigned char highway[0x700], scene[0x100], highway_vt[8];
                const void *vt = highway_vt, *in_highway = highway, *in_scene = scene;
                unsigned char *was = NULL, *now = NULL;
                const hwp_fns kept = hwp_fn;
                const int installed = hwp_installed, hand = hwp_hand_installed;
                memcpy(highway, &vt, 8);
                memcpy(highway + X4_OFF_HIGHWAY_SCENE, &in_scene, 8);
                memcpy(scene + 0x70, &in_highway, 8);
                memcpy(&was, seated_ship + 0x70, 8);
                memcpy(seated_ship + 0x70, &in_scene, 8);
                hwp_fn.ship = test_pslot_no_ship;
                hwp_fn.highway_vt = highway_vt;
                hwp_fn.leave_scene = test_pslot_leave_scene;
                hwp_installed = hwp_hand_installed = 1;
                hwp_freed = hwp_left = 0;
                test_pslot_highway = highway;
                assert(!s->seated && pslot_seat_ship(2, seated_ship) && s->seated);
                memcpy(&now, seated_ship + 0x70, 8);
                assert(test_pslot_highway_answer == seated_ship && now == highway && hwp_freed == 1 && !hwp_left);
                test_pslot_highway = NULL;
                hwp_installed = installed;
                hwp_hand_installed = hand;
                hwp_fn = kept;
                hwp_takes = hwp_freed = 0;
                memset(hwp_records, 0, sizeof(hwp_records));
                memcpy(seated_ship + 0x70, &was, 8);
            }
            d->in_suit = 1;
        }
        /* 57: the new ship: out of the suit in its scope, the suit killed as X4 kills a player's old one, seated in the new. */
        assert(pdeath_ship(2, 0x2004));
        for (uint64_t t = 44; t < 57; t++) {
            assert(TEST_PDEATH_PASS(t, controller));
        }
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2004;
        test_pdeath_ids[1] = 0x2004;
        test_pslot_call_count = 0;
        assert(!test_pdeath_kills && TEST_PDEATH_PASS(57, controller));
        assert(test_pdeath_kills == 1 && test_pslot_count('X') == 1 && test_pslot_count('T') == 1 &&
               !pdeath_slots[1].in_suit && !pdeath_dead && !pilot_slots[1].dead &&
               pilot_slots[1].runtime == 0x2004 && s->seated && s->runtime == 0x2004 &&
               pdeath_slots[1].respawns == 2);
        {
            const char *events = pdeath_take_events();
            assert(events && !strcmp(events, "live:2"));
        }
        pdeath_suit = 0;
        /* The player killed some other way: X4's game over never runs and the session does NOT stop;
         * the guard flags slot 1 so the next pass transitions cleanly into the normal pilot_death respawn. */
        {
            void (*guard)(void) = (void (*)(void))(pslot_page + PDEATH_STUB);
            guard();
            assert(pdeath_game_overs == 1 && !pdeath_failed && !pnat_failed &&
                   (pdeath_player_killed_mask & 1) != 0);
            assert(TEST_PDEATH_PASS(58, controller) && !pdeath_failed && !pnat_failed &&
                   pdeath_dead == 1 && pilot_slots[0].dead && pdeath_slots[0].deaths == 2 &&
                   pdeath_slots[0].no_stay == 1 && pdeath_slots[0].create_tick == 63 &&
                   pdeath_slots[0].seat_tick == 78);
            {
                const char *events = pdeath_take_events();
                assert(events && !strcmp(events, "die:1"));
            }
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) &&
                   strstr(row,
                          " death=dead death_why=- dead=1 delay=5 suit=0 guard=1 game_overs=1 seats=1/1 d1=1/2/1/58 d2=0/3/2/37"));
        }
        /* At the end the call is X4's again. */
        pdeath_restore();
        {
            int32_t call = (int32_t)((intptr_t)(region + PDEATH_GAME_OVER) -
                                     (intptr_t)(region + PDEATH_GAME_OVER_CALL + 5));
            int32_t now;
            memcpy(&now, region + PDEATH_GAME_OVER_CALL + 1, 4);
            assert(!pdeath_guard_installed && region[PDEATH_GAME_OVER_CALL] == 0xe8 && now == call);
        }
#undef TEST_PDEATH_PASS
        /* Leave nothing behind for the blocks below. */
        pnat_uninstall();
        pslot_hook_uninstall();
        pdeath_armed = 0;
        pdeath_failed = 0;
        pdeath_dead = 0;
        pdeath_why = "-";
        pdeath_find = NULL;
        pdeath_map = NULL;
        pdeath_player = NULL;
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        pilot_failures = 0;
        pslot_failed = 0;
        pslot_why = "-";
        pstk_capture_slot = 2;
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slots[0].resolved = 1;
        pilot_slots[0].object = test_pnat_ship;
        pilot_slots[0].player = 1;
        pilot_slots[1].resolved = 1;
        pilot_slots[1].object = test_pslot_ship2;
        pilot_slots[1].player = 0;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0;
        *(uint64_t *)(test_pnat_ship + 8) = 0;
        memcpy(test_pslot_ship2 + 0x200, &agent, 8);
        memset(test_pslot_c2, 0, sizeof(test_pslot_c2));
        pilot_start = 10;
        pilot_stop = 40;
        pstk_flight = 0;
        *flight = 0;
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
        memset(pstk_ring, 0, sizeof(pstk_ring));
        pnat_controller = controller;
        pnat_ship = test_pnat_ship;
    }
    /* Death and on foot together (players/slots/tests/test_pilot_death_foot.h): each combination the two modules share pslot_* in. */
    test_pilot_death_foot_block(region, input, p1, p2);
    /* The same modules at the stop (stop+1 through the whole pass), seated and walking. */
    test_pilot_death_foot_stop(region, input, p1, p2);
    /* The PlayerController branches are the stock prologue, then an indirect jump to the continuation. */
    {
        static void (*const branches[3])(void) = {pslot_player6, pslot_player7, pslot_player10};
        for (unsigned i = 0; i < 3; i++) {
            const unsigned char *t = (const unsigned char *)branches[i];
            unsigned n = pslot_branches[i].a_len + pslot_branches[i].b_len;
            int32_t rel;
            assert(!memcmp(t, pslot_branches[i].pa, pslot_branches[i].a_len) &&
                   !memcmp(t + pslot_branches[i].a_len, pslot_branches[i].pb, pslot_branches[i].b_len));
            assert(t[n] == 0xff && t[n + 1] == 0x25);
            memcpy(&rel, t + n + 2, 4);
            assert(t + n + 6 + rel == (const unsigned char *)&pslot_player_resume[i]);
        }
    }
    /* Three stock slots on client 3: both players from the factory, both seated, two scopes in one frame with their own
     * stores and routes, the presentation of slot 3 with slot 2 remote, both released. */
    {
        test_pslot_reset();
        test_pslot3_made = 0;
        test_pslot3_row_count = 0;
        pview_slot_player = NULL;
        void **cvt = (void **)(region + PSLOT_VTABLE);
        cvt[49] = (void *)test_pslot3_assist;
        cvt[50] = (void *)test_pslot3_mode;
        vps_create = test_pslot3_factory;
        pnat_fn.controller = test_pslot3_controller_of;
        pslot_fn.take = test_pslot3_take;
        pslot_fn.release = test_pslot3_release;
        pslot_fn.update = test_pslot3_update;
        test_pslot3_ship_vt[PSLOT_TAKE] = (void *)test_pslot3_take;
        test_pslot3_ship_vt[PSLOT_RELEASE] = (void *)test_pslot3_release;
        test_pslot3_room_vt[PSLOT_IS_CLASS] = (void *)test_pslot3_is_room;
        for (unsigned i = 0; i < 2; i++) {
            void *svt = test_pslot3_ship_vt, *rvt = test_pslot3_room_vt, *room = test_pslot3_room[i];
            memset(test_pslot3_ship[i], 0, 0x500);
            memcpy(test_pslot3_ship[i], &svt, 8);
            memcpy(test_pslot3_ship[i] + PSLOT_ROOM, &room, 8);
            test_pslot3_ship[i][0xd1] = 1;
            memcpy(test_pslot3_room[i], &rvt, 8);
            pilot_slots[i + 1].resolved = 1;
            pilot_slots[i + 1].object = test_pslot3_ship[i];
            pilot_slots[i + 1].player = 0;
        }
        pilot_slot_count = 3;
        stats.slot = 3;
        region[0x2f4b750] = 0x11;
        assert(pslot_arm_using(7) && pslot_mask == 6);
        assert(pslot_construct_all(pilot_start - PILOT_SUPPRESS_LEAD) && test_pslot3_made == 2 &&
               pslots[2].player == test_pslot3_p[0] && pslots[3].player == test_pslot3_p[1] &&
               pslot_p1 == p1 && test_pslot_singleton() == p1);
        uint64_t canonical3 = pslot_hash();
        /* slot 3 is parked (the relay stands in for its player from the first step): its throttle stays shut */
        const LONG64 opened3 = pslot_start_throttles;
        pslot_start_throttle[3] = 1.0f;
        pslot_start_throttled[3] = 1;
        pilot_dropped = 4;
        pilot_drop_from[2] = 0;
        assert(pslot_seat_all(pilot_start - PILOT_SUPPRESS_LEAD) && pslots[2].seated && pslots[3].seated &&
               pslot_hash() == canonical3 && test_pslot_singleton() == p1);
        assert(!pslot_start_throttled[3] && pslot_start_throttles == opened3);
        pilot_dropped = 0;
        assert(pslots[2].store[test_pslot_store_offset(0x2f4b750)] == 0x60 &&
               pslots[3].store[test_pslot_store_offset(0x2f4b750)] == 0x61 && region[0x2f4b750] == 0x11);
        assert(pslots[2].vt.slots != pslots[3].vt.slots && pslot_of(test_pslot3_c[0]) == 2 &&
               pslot_of(test_pslot3_c[1]) == 3 &&
               *(void **)test_pslot3_c[0] == (void *)&pslots[2].vt.slots[0] &&
               *(void **)test_pslot3_c[1] == (void *)&pslots[3].vt.slots[0]);
        /* Only the capturing slot's player answers its view sample. */
        assert(pview_slot_player == test_pslot3_p[1]);
        /* One frame: the canonical update, then slot 2's and slot 3's, each with its own player and control block. */
        pslot_update(controller, 100.0);
        assert(test_pslot3_row_count == 3 && test_pslot3_rows[0].controller == controller &&
               test_pslot3_rows[0].singleton == p1 && test_pslot3_rows[0].bank == 0x11 &&
               test_pslot3_rows[1].controller == test_pslot3_c[0] &&
               test_pslot3_rows[1].singleton == test_pslot3_p[0] && test_pslot3_rows[1].bank == 0x60 &&
               test_pslot3_rows[2].controller == test_pslot3_c[1] &&
               test_pslot3_rows[2].singleton == test_pslot3_p[1] && test_pslot3_rows[2].bank == 0x61 &&
               test_pslot_singleton() == p1 && pslot_hash() == canonical3);
        test_pslot3_parked_moves(p1);
        test_pslot3_far_upkeep(p1, controller, region);
        /* A write in slot 2's scope stays in slot 2's store. */
        assert(pslot_enter(2));
        *PNAT_U8(0x2f4b750) = 0x70;
        assert(pslot_leave(2));
        assert(pslots[2].store[test_pslot_store_offset(0x2f4b750)] == 0x70 &&
               pslots[3].store[test_pslot_store_offset(0x2f4b750)] == 0x61 && region[0x2f4b750] == 0x11);
        /* Each authority answer is its own slot's. */
        pslots[2].authority = 1;
        pslots[3].authority = 0;
        {
            unsigned char a = 7;
            assert(pslot_authority(test_pslot3_c[0], &a) && a == 1 && pslot_authority(test_pslot3_c[1], &a) &&
                   a == 0);
        }
        /* Client 3 presents slot 3, slot 2 is remote. */
        pres_slot = 3;
        pres_active = 1;
        pres_open = 0;
        *(int *)(region + PRES_VIEW_INDEX) = 0;
        *(int *)(region + PRES_MAIN_INDEX) = 0;
        {
            void *room3 = test_pslot3_room[1], *parent = NULL, *view = NULL, *parent1 = NULL, *view1 = NULL;
            memcpy(&parent1, p1 + PRES_PARENT, 8);
            memcpy(&view1, p1 + PRES_VIEW_CACHE, 8);
            assert(pres_enter() && test_pslot_singleton() == p1 && region[0x2f4b750] == 0x61);
            memcpy(&parent, p1 + PRES_PARENT, 8);
            memcpy(&view, p1 + PRES_VIEW_CACHE, 8);
            assert(parent == room3 && view == room3);
            pres_leave();
            memcpy(&parent, p1 + PRES_PARENT, 8);
            memcpy(&view, p1 + PRES_VIEW_CACHE, 8);
            assert(parent == parent1 && view == view1 && region[0x2f4b750] == 0x11 &&
                   pslot_hash() == canonical3);
        }
        /* The sound update on client 3 and on client 2 in that slot's scope (players/slots/tests/test_player_sound.h). */
        test_player_sound_present(region, p1, test_pslot3_room[0], test_pslot3_room[1]);
        assert(pslot_hash() == canonical3 && test_pslot_singleton() == p1);
        pres_slot = 0;
        pres_active = 0;
        assert(pslot_release_all() && !pslots[2].seated && !pslots[3].seated &&
               !strcmp(pslot_stage, "released") && !pview_slot_player);
        assert(!*(void **)(test_pslot3_p[0] + 0x70) && !*(void **)(test_pslot3_p[1] + 0x70) &&
               !memcmp(region + PSLOT_CALL_SITE, pslot_call_bytes, 5));
        memset(&pilot_slots[2], 0, sizeof(pilot_slots[2]));
        vps_create = test_pslot_factory;
        pnat_fn.controller = test_pslot_controller_of;
    }
    test_pilot_chair_slots(
            region,
            p1); /* the pilot chair of slots 2 and 3 (players/on_foot/tests/test_pilot_foot_slots.h) */
    test_pilot_teleport_slots(
            region,
            p1); /* X4's move of slots 2 and 3 to a carrier's bridge (players/slots/tests/test_pilot_teleport.h) */
    test_pilot_slots_absent(region, input, p1);
    test_pilot_slots_env_zone_refs(region);
    test_pilot_slot_switch();
    printf("pilot stock slots 2..N arming/construct/seat/vtable copy/routes/authority/update hook/capture/staging/replay/release/fail-closed tests PASS\n");
    test_pslot_reset();
    pnat_armed = 0;
    pnat_mode = 0;
    pstk_capturing = 0;
    pstk_slot = 0;
    pilot_stock_slots = 0;
    pstk_slot_mask = 0;
    pstk_capture_slot = 0;
    pnat_stage = "off";
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_armed = 0;
    pilot_suppress = 0;
    pilot_source = 0;
    pilot_slot_count = 0;
    pilot_delay = 0;
    pilot_controls_owned = 0;
    pilot_failures = 0;
    pilot_start = pilot_stop = 0;
    pilot_stage = "off";
    memset(pilot_slots, 0, sizeof(pilot_slots));
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    memcpy(pstk_handler_ptrs, saved_ptrs, sizeof(saved_ptrs));
    pstk_fn = saved_pstk;
    pslot_fn = saved_slots;
    ui_thread = saved_ui_thread;
    vps_create = saved_create;
    vps_rng_word = saved_rng;
    pstk_aim_tick = 0;
    pstk_aim_valid_replay = 0;
    pstk_aim_installed = 0;
    InterlockedExchange(&pstk_aim_on, 0);
    pview_fn = saved_view;
    if (pview_page) {
        unwind_page_free(pview_page, PVIEW_PAGE);
        VirtualFree(pview_page, 0, MEM_RELEASE);
        pview_page = NULL;
    }
    pview_installed = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        InterlockedExchange64(&pview_state[i], 0);
    }
    /* the HUD's flight control events: on a client of slot 2..N a UI listener is noted, slot 1's event does not reach it,
     * anything else passes; the own slot's replayed edge calls the noted listeners of that class; a listener noted later
     * gets the state the slot is in; client 1 passes everything; a listener that is gone is dropped */
    {
        static _Alignas(16) unsigned char p1[0x40], other_source[8], plain[0x10];
        void *ui_started[1], *ui_stopped[1];
        unsigned char *const was_p1 = pslot_p1;
        const unsigned was_slot = pstk_capture_slot;
        const int was_installed = phud_installed, was_state = phud_state;
        phud_dispatch_fn was0 = phud_original[0], was1 = phud_original[1];
        const uint64_t id = 0x1234;
        ui_started[0] = region + PHUD_STARTED_UI;
        ui_stopped[0] = region + PHUD_STOPPED_UI;
        memset(plain, 0, sizeof(plain));
        memset(p1, 0, sizeof(p1));
        memcpy(p1 + 8, &id, 8);
        *(void **)(region + PHUD_STARTED_UI + 8u * PHUD_STARTED_HANDLER) = (void *)test_phud_on_started;
        *(void **)(region + PHUD_STOPPED_UI + 8u * PHUD_STOPPED_HANDLER) = (void *)test_phud_on_stopped;
        memset(phud_listeners, 0, sizeof(phud_listeners));
        memset(test_phud_passed, 0, sizeof(test_phud_passed));
        memset(test_phud_handled, 0, sizeof(test_phud_handled));
        phud_original[1] = test_phud_pass_started;
        phud_original[0] = test_phud_pass_stopped;
        phud_state = -1;
        phud_installed = 1;
        pslot_p1 = p1;
        phud_seen = phud_kept = phud_delivered = phud_faults = 0;
        pstk_capture_slot = 1;
        phud_started(NULL, ui_started, p1, 1.0);
        assert(test_phud_passed[1] == 1 && !phud_seen && !phud_kept); /* client 1: X4's */
        pstk_capture_slot = 2;
        phud_started(NULL, plain, p1, 1.0);
        assert(test_phud_passed[1] == 2 && !phud_seen); /* not a UI listener */
        phud_started(NULL, ui_started, other_source, 1.0);
        assert(test_phud_passed[1] == 3 && phud_seen == 1 && !phud_kept &&
               !test_phud_handled[1]); /* another source */
        phud_started(NULL, ui_started, p1, 1.0);
        assert(test_phud_passed[1] == 3 && phud_seen == 1 && phud_kept == 1); /* slot 1's: kept from the UI */
        phud_started(NULL, ui_started, (void *)(uintptr_t)id, 1.0);
        assert(test_phud_passed[1] == 3 && phud_kept == 2); /* by its ID */
        phud_edge(1, 1, 2.0);
        phud_edge(3, 1, 2.0);
        assert(!test_phud_handled[1] && phud_state == -1); /* not this client's slot */
        phud_edge(2, 1, 2.0);
        assert(test_phud_handled[1] == 1 && !test_phud_handled[0] && phud_state == 1 && phud_delivered == 1);
        phud_edge(2, 0, 3.0);
        assert(test_phud_handled[1] == 1 && !test_phud_handled[0] &&
               phud_state == 0); /* no stopped listener noted yet */
        phud_stopped(NULL, ui_stopped, p1, 3.0);
        assert(phud_seen == 2 && test_phud_handled[0] == 1 && !test_phud_passed[0] &&
               phud_kept == 3); /* noted late: its state */
        phud_edge(2, 0, 4.0);
        assert(test_phud_handled[0] == 2);
        *(void **)ui_started = plain;
        phud_edge(2, 1, 5.0);
        assert(test_phud_handled[1] == 1 && !phud_listeners[1][0]); /* gone: dropped */
        /* Fallback when no listener was ever noted (Player 1 never triggered flightControlStarted)
         * or after a UI reload dropped the old listener: queues the named Lua event on X4's UI controller. */
        memset(phud_listeners, 0, sizeof(phud_listeners));
        memset(test_phud_fallback_hits, 0, sizeof(test_phud_fallback_hits));
        phud_fallback_test = test_phud_fallback;
        phud_delivered = 0;
        phud_recent_n = 0;
        phud_edge(2, 1, 6.0);
        assert(test_phud_fallback_hits[1] == 1 && !test_phud_fallback_hits[0] && phud_delivered == 1 &&
               phud_recent_n == 1 && phud_recent[0].which == 1);
        phud_edge(2, 0, 7.0);
        assert(test_phud_fallback_hits[1] == 1 && test_phud_fallback_hits[0] == 1 && phud_delivered == 2 &&
               phud_recent_n == 2 && phud_recent[1].which == 0);
        /* Valid noted listener takes precedence (no redundant fallback raise). */
        *(void **)ui_started = region + PHUD_STARTED_UI;
        phud_listeners[1][0] = ui_started;
        phud_edge(2, 1, 8.0);
        assert(test_phud_handled[1] == 2 && test_phud_fallback_hits[1] == 1 && phud_delivered == 3);
        /* After a UI reload invalidates the noted listener, it is dropped and the fallback delivers. */
        *(void **)ui_started = plain;
        phud_edge(2, 1, 9.0);
        assert(!phud_listeners[1][0] && test_phud_handled[1] == 2 && test_phud_fallback_hits[1] == 2 &&
               phud_delivered == 4);
        /* Off-UI-thread (simulation thread) fallback latches pending for ui_thread drain, and direct
         * listener delivery clears any older latched pending state. */
        phud_fallback_test = NULL;
        phud_fallback_clear();
        {
            const DWORD saved_ui = ui_thread;
            const int saved_active = stats.active;
            stats.active = 1;
            ui_thread = GetCurrentThreadId() + 1;
            phud_edge(2, 1, 10.0);
            assert(phud_fallback_pending == 2 && phud_delivered == 4);
            phud_edge(2, 0, 11.0);
            assert(phud_fallback_pending == 1 && phud_delivered == 4);
            *(void **)ui_started = region + PHUD_STARTED_UI;
            phud_listeners[1][0] = ui_started;
            phud_edge(2, 1, 12.0);
            assert(phud_fallback_pending == 0 && test_phud_handled[1] == 3 && phud_delivered == 5);
            ui_thread = saved_ui;
            stats.active = saved_active;
        }
        phud_fallback_clear();
        phud_original[0] = was0;
        phud_original[1] = was1;
        phud_installed = was_installed;
        phud_state = was_state;
        pslot_p1 = was_p1;
        pstk_capture_slot = was_slot;
        memset(phud_listeners, 0, sizeof(phud_listeners));
        phud_seen = phud_kept = phud_delivered = phud_faults = 0;
    }
    if (pslot_page) {
        VirtualFree(pslot_page, 0, MEM_RELEASE);
        pslot_page = NULL;
    }
    memset(test_pnat_universe, 0, sizeof(test_pnat_universe));
    memset(test_pnat_player, 0, sizeof(test_pnat_player));
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(pstk_ring, 0, sizeof(pstk_ring));
    pnat_base = saved_image_base;
    pnat_fn = saved_fns;
    VirtualFree(region, 0, MEM_RELEASE);
}
/* stock-J1: gate.pilot_stock refused on both clients. The real order on the real bytes
 * (a relocated copy of the image, no X4 code runs): the pins seen with the boot hold
 * already patched into UniverseFrameUpdate at arming, then the whole arming path. */
static void test_pilot_slots_arming_order(const char *path) {
    unsigned char *prior = image, *prior_thunk = thunk, *prior_base = pnat_base;
    uint64_t saved_issued = stats.issued;
    unsigned saved_slot = stats.slot;
    int saved_active = stats.active;
    DWORD saved_ui_thread = ui_thread;
    pnat_fns saved_fns = pnat_fn;
    pstk_fns saved_pstk = pstk_fn;
    pslot_fns saved_slots = pslot_fn;
    pview_fns saved_view = pview_fn;
    vps_create_fn saved_create = vps_create;
    uint64_t *(*saved_rng)(void) = vps_rng_word;
    int saved_boot = boot_mode;
    int saved_phase = boot_phase;
    const void *saved_ptrs[PSTK_HANDLERS];
    memcpy(saved_ptrs, pstk_handler_ptrs, sizeof(saved_ptrs));
    image = test_pmath_map(path);
    thunk = make_thunk();
    assert(thunk);
    pnat_pins_checked = pstk_pins_checked = pslot_pins_checked = vps_pins_checked = vpl_pins_checked = 0;
    stats.active = 1;
    stats.issued = 0;
    stats.slot = 2;
    boot_mode = 1;
    boot_phase = 0;
    ui_thread = GetCurrentThreadId();
    /* Pristine: every table of the slots path passes on the bytes as loaded. */
    assert(pnat_stock_pins(3u));
    /* The real boot hold at its real point (armed before gate.pilot_stock): the whole-function hash the
     * first build pinned now fails, which is what stock-J1 hit; the call-site pin does not. */
    const char *whole = "ceea80a071d72ff5c47433884c1e64df2a570913077d631b2775adf989a93e93";
    assert(hash_ok(X4P(0x9fdef0), 3323, whole));
    assert(boot_hold_arm() && boot_hold_installed);
    assert(!hash_ok(X4P(0x9fdef0), 3323, whole));
    /* Every table from scratch with it installed (no cached answer), as an arming without the early check. */
    pnat_pins_checked = pstk_pins_checked = pslot_pins_checked = vps_pins_checked = vpl_pins_checked = 0;
    assert(pnat_stock_pins(3u));
    /* The calls the other modules re-point in UniverseFrameUpdate do not touch the pin either. */
    static const unsigned others[] = {0x9fe2e0u, 0x9fe337u, 0x9fe427u, 0x9fe573u};
    unsigned char kept[sizeof(others) / sizeof(*others)];
    for (unsigned i = 0; i < sizeof(others) / sizeof(*others); i++) {
        assert(X4P(others[i])[0] == 0xe8);
        kept[i] = X4P(others[i] + 1)[0];
        X4P(others[i] + 1)[0] ^= 0x55;
    }
    pslot_pins_checked = 0;
    assert(pslot_pins());
    for (unsigned i = 0; i < sizeof(others) / sizeof(*others); i++) {
        X4P(others[i] + 1)[0] = kept[i];
    }
    /* Cutscene ready: the native post, the manager's update, X4's post and string copy; the site's bytes. */
    cr_pins_checked = 0;
    assert(cr_pins() && X4P(CR_SITE)[0] == 0x0f && X4P(CR_SITE + 1)[0] == 0x85 &&
           X4P(CR_SITE - 7)[0] == 0x80);
    /* Ship death: the stock path it relies on, the call the guard re-points. */
    pdeath_pins_checked = 0;
    assert(pdeath_pins());
    /* A pin that does not hold (X4's player-killed slot emptied in this copy of the image): the failure's
     * RVA, the answer kept until the next check. */
    {
        unsigned char *test_killed = X4B(image, VPS_PLAYER_VTABLE) + 8u * PDEATH_PLAYER_KILLED_SLOT;
        unsigned char test_was[8];
        const __typeof__(pin_failed_rva) test_failed = pin_failed_rva;
        memcpy(test_was, test_killed, sizeof(test_was));
        memset(test_killed, 0, sizeof(test_was));
        pdeath_pins_checked = 0;
        assert(!pdeath_pins() && pdeath_pins_checked == -1 && pin_failed_rva == VPS_PLAYER_VTABLE &&
               !pdeath_pins());
        memcpy(test_killed, test_was, sizeof(test_was));
        pdeath_pins_checked = 0;
        pin_failed_rva = test_failed;
        assert(pdeath_pins() && pdeath_pins_checked == 1);
    }
    /* The suit's kit (psuit_*, players/slots/pilot_death.h): the eject's own operands read from the image (the ware filter
     * "equipment" and its test, the bomb tag, the empty connection's macro, the weapons' walk mask). */
    psuit_use_image();
    assert(X4R(psuit_fn.filter) == 0x2f61200u && X4R(psuit_fn.bomb_tag) == 0x39867d0u &&
           X4R(psuit_fn.empty) == 0x6cf17b8u && X4R(psuit_fn.mask) == 0x391be0du &&
           (void *)psuit_fn.fill == (void *)X4P(0x8eff70) && (void *)psuit_fn.ammo == (void *)X4P(0x81e0d0));
    {
        int32_t call;
        memcpy(&call, X4P(PDEATH_GAME_OVER_CALL) + 1, 4);
        assert(X4P(PDEATH_GAME_OVER_CALL)[0] == 0xe8 &&
               X4P(PDEATH_GAME_OVER_CALL) + 5 + call == X4P(PDEATH_GAME_OVER));
        assert(((PDEATH_GAME_OVER_CALL + 4) & ~15u) == (PDEATH_GAME_OVER_CALL & ~15u));
    }
    /* The whole arming path, client 2 with slots 1 and 2 as stock-J1's config asks. */
    pilot_armed = 1;
    pilot_suppress = 1;
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_slot_count = 2;
    pilot_delay = 3;
    pilot_start = 30;
    pilot_stop = 600;
    pnat_armed = 0;
    pnat_mode = 0;
    test_pslot_reset();
    assert(pnat_arm_stock(1, 3u) && pnat_armed && pnat_mode == PNAT_MODE_STOCK && pslot_armed &&
           pslot_mask == 2 && pstk_slot_mask == 3 && pstk_capture_slot == 2 &&
           vps_create == (vps_create_fn)(X4P(VPS_FACTORY)) &&
           pslot_fn.update == (void (*)(void *, double))(X4P(PSLOT_UPDATE_RVA)) && pnat_base == image);
    assert(pnat_arm_stock(1, 3u) && !pnat_arm_stock(0, 3u)); /* the reload's identical rerun */
    /* The call site on the real bytes: installed and restored with the boot hold's word next to it. */
    const int test_ctl_end_pinned =
            hash_ok(X4B(pnat_base, PSLOT_CTL_END), PSLOT_CTL_END_SIZE, PSLOT_CTL_END_SHA) &&
            !memcmp(X4B(pnat_base, PSLOT_CTL_END), pslot_ctl_end_head, sizeof(pslot_ctl_end_head));
    const int test_cockpit_pinned =
            hash_ok(X4B(pnat_base, PSLOT_COCKPIT_RVA), PSLOT_COCKPIT_SIZE, PSLOT_COCKPIT_SHA) &&
            !memcmp(X4B(pnat_base, PSLOT_COCKPIT_RVA), pslot_cockpit_head, sizeof(pslot_cockpit_head));
    assert(pslot_hook_install() && pslot_hook_intact() && X4P(PSLOT_CALL_SITE)[0] == 0xe8 &&
           memcmp(X4P(PSLOT_CALL_SITE), pslot_call_bytes, 5));
    /* The controller end's entry where this image has it (controller_end.h): X4's jump to the stub, and the
     * trampoline that runs X4's first instruction and jumps back past it. */
    if (pslot_lookup_installed && test_ctl_end_pinned) {
        const unsigned char *back = NULL;
        memcpy(&back, pslot_page + PSLOT_CTL_END_TRAMPOLINE + sizeof(pslot_ctl_end_head) + 6, 8);
        assert(pslot_ctl_end_installed && X4B(pnat_base, PSLOT_CTL_END)[0] == 0xe9 &&
               !memcmp(pslot_page + PSLOT_CTL_END_TRAMPOLINE, pslot_ctl_end_head,
                       sizeof(pslot_ctl_end_head)) &&
               back == X4B(pnat_base, PSLOT_CTL_END) + sizeof(pslot_ctl_end_head));
    }
    /* U::Ship::ShouldCockpitBeActive (cockpit_active.h): deterministic jump + 5-byte prologue trampoline. */
    if (pslot_lookup_installed && test_cockpit_pinned) {
        const unsigned char *back = NULL;
        memcpy(&back, pslot_cockpit_page + PSLOT_COCKPIT_TRAMPOLINE + sizeof(pslot_cockpit_head) + 6, 8);
        assert(pslot_cockpit_installed && X4B(pnat_base, PSLOT_COCKPIT_RVA)[0] == 0xe9 &&
               !memcmp(pslot_cockpit_page + PSLOT_COCKPIT_TRAMPOLINE, pslot_cockpit_head,
                       sizeof(pslot_cockpit_head)) &&
               back == X4B(pnat_base, PSLOT_COCKPIT_RVA) + sizeof(pslot_cockpit_head));
    }
    /* The bodies' kill guard on the real bytes (players/on_foot/pilot_foot_body.h): KillRecursive's first call, X4's spare query
     * ([rax+0x1408] with rax the component's vtable from [rcx]), its answer tested next; re-pointed to the near page and back. */
    {
        assert(!memcmp(X4P(PFBODY_KILL_SITE), pfbody_kill_bytes, 8) &&
               X4P(PFBODY_KILL_RVA + 0xd)[0] == 0x48 && X4P(PFBODY_KILL_RVA + 0xe)[0] == 0x8b &&
               X4P(PFBODY_KILL_RVA + 0xf)[0] == 0x01 && X4P(PFBODY_KILL_SITE + 8)[0] == 0x0f &&
               X4P(PFBODY_KILL_SITE + 9)[0] == 0x85);
        int32_t at;
        assert(pfbody_kill_install() && pfbody_kill_intact() && X4P(PFBODY_KILL_SITE)[0] == 0xe8);
        memcpy(&at, X4P(PFBODY_KILL_SITE) + 1, 4);
        assert(X4P(PFBODY_KILL_SITE) + 5 + at == pslot_page + PFBODY_KILL_STUB &&
               X4P(PFBODY_KILL_SITE + 5)[0] == 0x00);
        assert(pfbody_kill_uninstall() && !memcmp(X4P(PFBODY_KILL_SITE), pfbody_kill_bytes, 8));
    }
    assert(pslot_hook_uninstall() && !memcmp(X4P(PSLOT_CALL_SITE), pslot_call_bytes, 5) &&
           (!test_cockpit_pinned ||
            (!pslot_cockpit_installed &&
             !memcmp(X4B(pnat_base, PSLOT_COCKPIT_RVA), pslot_cockpit_head, sizeof(pslot_cockpit_head)))));
    /* Presentation on the real bytes: its pins with the boot hold installed, the refill call re-pointed and restored. */
    pres_armed = 0;
    pres_pins_checked = 0;
    render_rng_installed = 1;
    pres_fns saved_pres = pres_fn;
    assert(pres_arm(1) && pres_armed && pres_slot == 2 &&
           pres_fn.ui_move == (void (*)(void *))(X4P(PRES_UI_MOVE)));
    /* The walking slot's interaction state comes on with the real image; its offsets lie beyond the tests' players. */
    assert(pres_foot_list_at == PRES_FOOT_LIST && pres_foot_floor_at == PRES_FOOT_FLOOR &&
           pres_foot_inventory_at == PRES_FOOT_INVENTORY);
    pres_foot_list_at = pres_foot_floor_at = pres_foot_inventory_at = 0;
    assert(*(void **)(X4P(PRES_UI_ENTRY)) == (void *)(X4P(PRES_UI_MOVE)));
    /* The eye's X4 functions: the seat transform, the player's controller vtable and its pose slot. */
    assert(peye_seat == (peye_seat_fn)(X4P(PEYE_SEAT)) &&
           peye_fpc_pose == (peye_pose_fn)(X4P(PEYE_FPC_POSE)) &&
           peye_fpc_stock == (void **)(X4P(PEYE_FPC_VTABLE)) &&
           peye_fpc_stock[PEYE_POSE_SLOT] == (void *)(X4P(PEYE_FPC_POSE)));
    assert(pslot_hook_install() && pres_refill_install() && X4P(PRES_REFILL_CALL)[0] == 0xe8 &&
           memcmp(X4P(PRES_REFILL_CALL), pres_refill_bytes, 5));
    assert(pres_pick_install() && X4P(PRES_PICK_CALL)[0] == 0xe8 &&
           memcmp(X4P(PRES_PICK_CALL), pres_pick_bytes, 5));
    pres_pick_uninstall();
    assert(!memcmp(X4P(PRES_PICK_CALL), pres_pick_bytes, 5));
    pres_refill_uninstall();
    assert(!memcmp(X4P(PRES_REFILL_CALL), pres_refill_bytes, 5));
    assert(pslot_hook_uninstall());
    X4P(PRES_UI_ANCHORS + 3)[0] ^= 1;
    pres_armed = 0;
    pres_pins_checked = 0;
    assert(!pres_arm(1) && !strcmp(pstk_arm_why, "pins_present:8e8450"));
    X4P(PRES_UI_ANCHORS + 3)[0] ^= 1;
    X4P(PEYE_SEAT + 3)[0] ^= 1;
    pres_armed = 0;
    pres_pins_checked = 0;
    assert(!pres_arm(1) && !strcmp(pstk_arm_why, "pins_present:75d110"));
    X4P(PEYE_SEAT + 3)[0] ^= 1;
    X4P(PEYE_FPC_POSE + 3)[0] ^= 1;
    pres_armed = 0;
    pres_pins_checked = 0;
    assert(!pres_arm(1) && !strcmp(pstk_arm_why, "pins_present:d81ec0"));
    X4P(PEYE_FPC_POSE + 3)[0] ^= 1;
    pres_armed = 0;
    pres_slot = 0;
    pres_pins_checked = 0;
    render_rng_installed = 0;
    pres_fn = saved_pres;
    /* gate.actor on a stock slot's ship, on the real image (its guard hashes X4's lookup). */
    test_pslot_actor();
    /* A changed function names the table and the RVA, from the early check and from the arming. */
    pnat_armed = 0;
    pnat_mode = 0;
    test_pslot_reset();
    pslot_pins_checked = 0;
    X4P(PSLOT_TAKE_RVA + 3)[0] ^= 1;
    assert(!pnat_stock_pins(3u) && !strcmp(pstk_arm_why, "pins_slots:4ed040"));
    assert(!pnat_arm_stock(1, 3u) && !strcmp(pstk_arm_why, "pins_slots:4ed040"));
    X4P(PSLOT_TAKE_RVA + 3)[0] ^= 1;
    pslot_pins_checked = 0;
    X4P(0x8e0250 + 3)[0] ^= 1;
    vps_pins_checked = 0;
    assert(!pnat_stock_pins(3u) && !strcmp(pstk_arm_why, "pins_construct:8e0250"));
    X4P(0x8e0250 + 3)[0] ^= 1;
    vps_pins_checked = 0;
    X4P(0xd898c0 + 3)[0] ^= 1;
    vpl_pins_checked = 0;
    assert(!pnat_stock_pins(3u) && !strcmp(pstk_arm_why, "pins_players:d898c0"));
    X4P(0xd898c0 + 3)[0] ^= 1;
    vpl_pins_checked = 0;
    stats.issued = 1;
    assert(!pnat_arm_stock(1, 3u) && !strcmp(pstk_arm_why, "after_first_tick"));
    stats.issued = 0;
    boot_hold_restore();
    assert(!boot_hold_installed);
    boot_hold_armed = 0;
    boot_hold_restored = 0;
    boot_hold_stage = "off";
    InterlockedExchange(&boot_hold_active, 0);
    printf("pilot stock slots arming order on the pinned image verified (boot hold installed first, named refusals)\n");
    test_pslot_reset();
    pnat_armed = 0;
    pnat_mode = 0;
    pstk_capturing = 0;
    pstk_slot = 0;
    pilot_stock_slots = 0;
    pstk_slot_mask = 0;
    pstk_capture_slot = 0;
    pnat_stage = "off";
    pstk_arm_refuse("-");
    pilot_armed = 0;
    pilot_suppress = 0;
    pilot_source = 0;
    pilot_slot_count = 0;
    pilot_delay = 0;
    pilot_start = pilot_stop = 0;
    pnat_pins_checked = pstk_pins_checked = pslot_pins_checked = vps_pins_checked = vpl_pins_checked = 0;
    if (pslot_page) {
        VirtualFree(pslot_page, 0, MEM_RELEASE);
        pslot_page = NULL;
    }
    VirtualFree(thunk, 0, MEM_RELEASE);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    thunk = prior_thunk;
    pnat_base = prior_base;
    pnat_fn = saved_fns;
    pstk_fn = saved_pstk;
    pslot_fn = saved_slots;
    pview_fn = saved_view;
    vps_create = saved_create;
    vps_rng_word = saved_rng;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    ui_thread = saved_ui_thread;
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    stats.active = saved_active;
    memcpy(pstk_handler_ptrs, saved_ptrs, sizeof(saved_ptrs));
}
static void test_pilot_slots_image(const char *path) {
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
    static unsigned char bytes[8192];
    /* Static facts of the frame the module relies on: all of UniverseFrameUpdate as analysed (tree, then the
     * only d95180 call, then physics), U::ShipSmall's take and release control. */
    assert(test_pnat_file_bytes(f, sections, count, 0x9fdef0, 3323, bytes) &&
           hash_ok(bytes, 3323, "ceea80a071d72ff5c47433884c1e64df2a570913077d631b2775adf989a93e93"));
    {
        uint64_t take, release;
        assert(test_pnat_file_bytes(f, sections, count, 0x2b7feb8 + 8 * PSLOT_TAKE, 8, bytes));
        memcpy(&take, bytes, 8);
        assert(test_pnat_file_bytes(f, sections, count, 0x2b7feb8 + 8 * PSLOT_RELEASE, 8, bytes));
        memcpy(&release, bytes, 8);
        assert(take == 0x140000000ULL + x4_rva(PSLOT_TAKE_RVA) &&
               release == 0x140000000ULL + x4_rva(PSLOT_RELEASE_RVA));
    }
    for (unsigned i = 0; i < PSLOT_PIN_COUNT; i++) {
        assert(pslot_pin_table[i].size <= sizeof(bytes) &&
               test_pnat_file_bytes(f, sections, count, pslot_pin_table[i].rva, pslot_pin_table[i].size,
                                    bytes));
        assert(hash_ok(bytes, pslot_pin_table[i].size, pslot_pin_table[i].sha));
    }
    /* U::Ship::ShouldCockpitBeActive: pinned across 611726 and 634655, 5-byte prologue in one
     * 16-byte aligned block. */
    assert(test_pnat_file_bytes(f, sections, count, PSLOT_COCKPIT_RVA, PSLOT_COCKPIT_SIZE, bytes) &&
           hash_ok(bytes, PSLOT_COCKPIT_SIZE, PSLOT_COCKPIT_SHA) &&
           !memcmp(bytes, pslot_cockpit_head, sizeof(pslot_cockpit_head)) &&
           ((x4_rva(PSLOT_COCKPIT_RVA) + 4u) & ~15u) == (x4_rva(PSLOT_COCKPIT_RVA) & ~15u));
    /* X4's entry of a suited player (players/slots/pilot_death.h pvehk_enter): its pin and its connection lookup's, and the
     * no-room branch pvehk_entry_target reads as X4 does: the connections at suit+0xc0, 0x4a76a0(out, them, 14, the
     * flags byte, the filter), the connection out[1], +0x20, +0x18, then from +0x70 the first ancestor of class 0x6f. */
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    {   static const struct {unsigned rva;unsigned char n,b[8];} entry[]={
            {0x7103e7u,7,{0x48,0x8b,0x92,0xc0,0x00,0x00,0x00}},{0x710406u,6,{0x41,0xb8,0x0e,0x00,0x00,0x00}},
            {0x710423u,5,{0x48,0x8b,0x44,0x24,0x58}},{0x710428u,4,{0x48,0x8b,0x58,0x20}},{0x710431u,4,{0x48,0x8b,0x5b,0x18}},
            {0x71044cu,4,{0x48,0x8b,0x5b,0x70}},{0x710458u,5,{0xba,0x6f,0x00,0x00,0x00}}};
        int32_t rel;
        // clang-format on
        assert(test_pnat_file_bytes(f, sections, count, PVEHK_ENTER, PVEHK_ENTER_SIZE, bytes) &&
               hash_ok(bytes, PVEHK_ENTER_SIZE, PVEHK_ENTER_SHA));
        assert(test_pnat_file_bytes(f, sections, count, PVEHK_CONNECTION_FIND, PVEHK_CONNECTION_FIND_SIZE,
                                    bytes) &&
               hash_ok(bytes, PVEHK_CONNECTION_FIND_SIZE, PVEHK_CONNECTION_FIND_SHA));
        for (unsigned i = 0; i < sizeof(entry) / sizeof(*entry); i++) {
            assert(test_pnat_file_bytes(f, sections, count, entry[i].rva, entry[i].n, bytes) &&
                   !memcmp(bytes, entry[i].b, entry[i].n));
        }
        assert(test_pnat_file_bytes(f, sections, count, 0x7103f7u, 8, bytes) && bytes[0] == 0x44 &&
               bytes[1] == 0x0f && bytes[2] == 0xb6 && bytes[3] == 0x0d);
        memcpy(&rel, bytes + 4, 4);
        assert(X4REL(0x7103ffu, rel) == PVEHK_CONNECTION_FLAGS);
        assert(test_pnat_file_bytes(f, sections, count, 0x7103ffu, 7, bytes) && bytes[0] == 0x48 &&
               bytes[1] == 0x8d && bytes[2] == 0x05);
        memcpy(&rel, bytes + 3, 4);
        assert(X4REL(0x710406u, rel) == PVEHK_CONNECTION_FILTER);
        assert(test_pnat_file_bytes(f, sections, count, 0x710416u, 5, bytes) && bytes[0] == 0xe8);
        memcpy(&rel, bytes + 1, 4);
        assert(X4REL(0x71041bu, rel) == PVEHK_CONNECTION_FIND);
    }
    /* The call site in one 16-byte block, the only d95180 call; slot 1's controller in rdi, game time in xmm1. */
    assert(((PSLOT_CALL_SITE + 4) & ~15u) == (PSLOT_CALL_SITE & ~15u));
    assert(test_pnat_file_bytes(f, sections, count, PSLOT_CALL_SITE, 5, bytes) &&
           !memcmp(bytes, pslot_call_bytes, 5));
    {
        int32_t rel;
        memcpy(&rel, bytes + 1, 4);
        assert(X4REL(PSLOT_CALL_SITE + 5u, rel) == PSLOT_UPDATE_RVA);
    }
    /* 6/7/10: the prologue copies, the skipped global test (cmp [0x2f4b7d8],0; jne) and the continuation's
     * first instruction (the controller's component +0x28, then its +0xd1). */
    for (unsigned i = 0; i < 3; i++) {
        const unsigned b = pslot_branches[i].a + pslot_branches[i].a_len;
        int32_t rel;
        assert(test_pnat_file_bytes(f, sections, count, pslot_branches[i].a, pslot_branches[i].a_len,
                                    bytes) &&
               !memcmp(bytes, pslot_branches[i].pa, pslot_branches[i].a_len));
        assert(test_pnat_file_bytes(f, sections, count, pslot_branches[i].b, pslot_branches[i].b_len,
                                    bytes) &&
               !memcmp(bytes, pslot_branches[i].pb, pslot_branches[i].b_len));
        assert(test_pnat_file_bytes(f, sections, count, b, 8, bytes) && bytes[0] == 0x48 &&
               bytes[1] == 0x83 && bytes[2] == 0x3d && !bytes[7]);
        memcpy(&rel, bytes + 3, 4);
        assert(X4REL(b + 8u, rel) == 0x2f4b7d8u && pslot_branches[i].b == b + 8u);
        unsigned jne = pslot_branches[i].b + pslot_branches[i].b_len;
        assert(test_pnat_file_bytes(f, sections, count, jne, 2, bytes) &&
               (bytes[0] == 0x75 || (bytes[0] == 0x0f && bytes[1] == 0x85)));
        assert(test_pnat_file_bytes(f, sections, count, pslot_branches[i].resume, 4, bytes) &&
               bytes[0] == 0x48 && bytes[1] == 0x8b && bytes[3] == 0x28);
    }
    /* The PlayerController vtable: 71 entries, the wrapped and routed ones where the module expects them. */
    static const unsigned slots[][2] = {{6, 0xd8a680},  {7, 0xd8b3e0},  {10, 0xd8b790}, {33, 0xd97e80},
                                        {34, 0xd98e50}, {35, 0xd9cdb0}, {36, 0xd98de0}, {49, 0xd9bf70}};
    assert(test_pnat_file_bytes(f, sections, count, PSLOT_VTABLE, 8 * (PSLOT_VT_SLOTS + 1), bytes));
    for (unsigned i = 0; i < sizeof(slots) / sizeof(*slots); i++) {
        uint64_t v;
        memcpy(&v, bytes + 8 * slots[i][0], 8);
        assert(v == 0x140000000ULL + x4_rva(slots[i][1]));
    }
    for (unsigned i = 0; i < PSLOT_VT_SLOTS; i++) {
        uint64_t v;
        memcpy(&v, bytes + 8 * i, 8);
        assert(v > 0x140001000ULL && v < 0x141c00000ULL);
    }
    {
        uint64_t v;
        memcpy(&v, bytes + 8 * PSLOT_VT_SLOTS, 8);
        assert(v < 0x140001000ULL || v >= 0x141c00000ULL);
    }
    fclose(f);
    printf("pinned native image pilot stock slots verified (%u functions, call site, 6/7/10 branches, PlayerController vtable)\n",
           (unsigned)PSLOT_PIN_COUNT);
    test_pilot_slots_arming_order(path);
}
