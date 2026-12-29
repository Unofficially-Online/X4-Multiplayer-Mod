/* Death and on foot together: players/slots/pilot_death.h with players/on_foot/pilot_foot_slots.h,
 * players/on_foot/pilot_foot_body.h and players/on_foot/pilot_foot.h, on the slot fixtures of test_pilot_slots
 * (client 2, slots 1 and 2, the foot fixtures of players/on_foot/tests/test_pilot_foot_slots.h).
 * Design: reports/LOCKSTEP-ON-FOOT-20261101.txt section 13. */

/* The scenarios, in order.
 *   - both foot modules arm with the death module (its suit and respawn);
 *   - the bodies' kill guard through X4's own call shape (a 6-byte call [rax+0x1408] become a 5-byte call to
 *     the near page): another component gets X4's answer; slot 2's seat ship asked where no scope can open:
 *     the body stays and is spared when the walk reaches it; asked where one can: the body off the room in
 *     slot 2's scope, X4's answer;
 *   - slot 2 dies seated (the kill already took its body off), waits in its suit without a body and cannot
 *     get up;
 *   - slot 1 gets up while slot 2 is in its suit: slot 2 updated from the pass, slot 1's deleted controller
 *     never read; slot 2 respawns while slot 1 walks; its body comes back PFBODY_SETTLE ticks after slot 1
 *     sat down;
 *   - slot 2 then gets up (the body parked first) and walks; its empty docked ship dies: the frame's walking
 *     update skips it, the pass makes it a loss and no death (no suit, deaths unchanged, the walk ended, the
 *     seat's pointers back, stranded); the respawn seats it in a new ship and it gets up again from the FPC
 *     it kept;
 *   - slot 1 walking loses its ship: no death, it keeps walking; X4 killing slot 1 on foot: evacuates and
 *     respawns without stopping the session;
 *   - slot 1 leaving (X4's stand-up pending) when its ship dies with it aboard: a death, the GET_UP void;
 *   - slot 2 in its suit goes into another ship (one just claimed): seated there; which ships count, for
 *     slots 2, 3, 8. */
static unsigned test_pdf_spare_calls;
static unsigned char test_pdf_spare(void *self) {
    (void)self;
    ++test_pdf_spare_calls;
    return 0;
}
static void test_pdf_frame(uint64_t tick, unsigned count, unsigned id) {
    stats.issued = tick;
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    pstk_slot_frames[1].tick = tick;
    pstk_slot_frames[1].r.count = count;
    pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, id, 0};
}
static unsigned test_pdf_faded;
static void *test_pdf_fade(double a, double b, double c, double d, uint64_t e, uint64_t f, uint64_t g,
                           uint64_t h, uint64_t i) {
    if (test_pdf_faded == 2) {
        assert(a == 1.25 && b == -2.5 && c == 3.75 && d == 4.5);
        assert(e == 5 && f == 6 && g == 7 && h == 8 && i == 9000000001ull);
    }
    ++test_pdf_faded;
    return &test_pdf_faded;
}
/* The scan callback distinguishes an existing scope from a failed entry by the supplied byte. */
static void test_pdf_scan(void *player, unsigned char flag) {
    assert(player == pslots[2].player && flag == (pstk_scope_slot ? 167 : 195));
    assert(pvehk_scanner == (pslots[2].seated ? 2u : 0u));
    ++pslots[2].player[0];
}
static unsigned test_pdf_entered;
static void test_pdf_enter(void *player, void *suit, void *room, void *fourth, unsigned char fifth) {
    (void)player;
    (void)suit;
    (void)room;
    (void)fourth;
    (void)fifth;
    ++test_pdf_entered;
}
/* pvehk_aboard's answer in the pass's boarding case: none, or the ship the test's one ship object plays. */
static unsigned char test_pdf_room[0x90], *test_pdf_aboard_ship;
static unsigned test_pdf_aboard_asked;
static void *test_pdf_vt[0x11e8 / 8 + 1]; /* a component vtable: IsOfClass at +0x11e8 (test_pdf_isa) */
static unsigned char *test_pdf_aboard(unsigned k, unsigned char *room) {
    assert(k == 2 && room == test_pdf_room);
    ++test_pdf_aboard_asked;
    return test_pdf_aboard_ship;
}
/* X4's connection lookup (0x4a76a0) as pvehk_entry_target calls it: the slot asked, X4's flags byte and filter; it answers
 * the found connection in out[1] (out[0] the slot's entry) for the suit whose connections it was given. */
static unsigned char *test_pdf_connections, *test_pdf_connection;
static unsigned test_pdf_finds;
static void *test_pdf_find(uint64_t *out, void *connections, unsigned slot, unsigned char flags,
                           void *filter) {
    assert(slot == PVEHK_CONNECTION_SLOT && flags == pnat_base[PVEHK_CONNECTION_FLAGS] &&
           filter == pnat_base + PVEHK_CONNECTION_FILTER);
    ++test_pdf_finds;
    out[0] = out[1] = 0;
    if (connections == test_pdf_connections && test_pdf_connection) {
        out[0] = 1;
        out[1] = (uint64_t)(uintptr_t)test_pdf_connection;
    }
    return out;
}
/* Which ship X4's room names (pvehk_aboard_of, pveh_ship_from) for suited slots 2, 3 and 8: components whose IsOfClass
 * (vtable +0x11e8) says ship for the ship class where byte +0x80 is 1; +8 the ID, +0x70 the parent. */
static unsigned char test_pdf_isa(void *self, int cls) {
    return (cls == PVEH_SHIP_CLASS && ((unsigned char *)self)[0x80] == 1) ||
           (cls == PVEHK_ENTRY_CLASS && ((unsigned char *)self)[0x81] == 1);
}
static void test_pdf_component(unsigned char *c, void **vtable, uint64_t id, void *parent,
                               unsigned char ship) {
    memset(c, 0, 0x90);
    memcpy(c, &vtable, 8);
    memcpy(c + 8, &id, 8);
    memcpy(c + 0x70, &parent, 8);
    c[0x80] = ship;
}
/* The slot's faction owns the claimed ship and the ship it left, not the NPC's (pvehk_owner_test). */
static unsigned char *test_pdf_npc;
static int test_pdf_owned(unsigned char *ship) {
    return ship != test_pdf_npc;
}
/* The suit's start (pvehk_launch, X4's eject on the transporter's way: the exit pose and the push of 2 m/s from the ship
 * left, in its zone; a LinearVelocityController of both; the suit's movement setter) for slots 2, 3 and 8, and the second
 * of velocity and controller rows after an exit (pvehk_watch_*). Fakes stand for X4's functions; the zone is the
 * class-0x6d parent of the ship. */
static unsigned char test_plz_isa(void *self, int cls) {
    return cls == PVEHK_ZONE_CLASS && ((unsigned char *)self)[0x82] == 1;
}
static void *test_plz_seen[8];
static double test_plz_time[3];
static unsigned char test_plz_flags[3];
static unsigned test_plz_calls[5];
static float test_plz_pose_in[16], test_plz_vel_in[8], test_plz_push;
static _Alignas(16) unsigned char test_plz_memory[PVEHK_LINEAR_SIZE];
/* the start's answer, the size and alignment asked of the allocator, no memory to give */
static struct {
    int start_ok, no_memory;
    size_t size;
    unsigned align;
} test_plz;
static void test_plz_place(void *ship, float *pose, float *velocity, float push, void *zone, double t) {
    static const float start[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    static const float still[8];
    test_plz.start_ok = !memcmp(pose, start, sizeof(start)) &&
                        !memcmp(velocity, still, sizeof(still)); /* X4's zero pose, identity rows, at rest */
    test_plz_seen[0] = ship;
    test_plz_seen[1] = zone;
    test_plz_time[0] = t;
    test_plz_push = push;
    ++test_plz_calls[0];
    pose[0] = 1;
    pose[1] = 2;
    pose[2] = 3;
    velocity[0] = 4;
    velocity[1] = -5;
    velocity[2] = 6;
    velocity[4] = 0.25f;
    velocity[7] = 0.5f;
}
static void test_plz_velocity(void *c, float *out, double t, void *space, unsigned char a, unsigned char b,
                              void *z) {
    (void)c;
    (void)t;
    (void)space;
    (void)a;
    (void)b;
    (void)z;
    ++test_plz_calls[1];
    const int fractional = test_plz_calls[1] == PVEHK_WATCH_TICKS + 1;
    out[0] = fractional ? 1.0625f : 7;
    out[1] = fractional ? -3.1875f : 8;
    out[2] = fractional ? -0.0f : 9;
    out[4] = out[5] = out[6] = out[7] = -1; /* all 8 floats, as 0x3dc040 writes them */
}
static void *test_plz_linear(void *memory, const float *pose, const float *velocity, double t, int flag) {
    ++test_plz_calls[2];
    memcpy(test_plz_pose_in, pose, sizeof(test_plz_pose_in));
    memcpy(test_plz_vel_in, velocity, sizeof(test_plz_vel_in));
    test_plz_time[2] = t;
    test_plz_flags[2] = (unsigned char)flag;
    return memory;
}
static void *test_plz_allocate(size_t size, uintptr_t a, uintptr_t b, uintptr_t c, unsigned alignment) {
    (void)a;
    (void)b;
    (void)c;
    ++test_plz_calls[3];
    test_plz.size = size;
    test_plz.align = alignment;
    return test_plz.no_memory ? NULL : test_plz_memory;
}
static void test_plz_set(void *object, void *controller, unsigned char a, unsigned char b) {
    ++test_plz_calls[4];
    test_plz_seen[4] = object;
    test_plz_seen[5] = controller;
    test_plz_flags[1] = (unsigned char)(a | b << 1);
    memcpy((unsigned char *)object + PVEHK_MOVEMENT, &controller, 8); /* where X4's setter keeps it */
}
static int test_plz_now(double *now) {
    *now = 123.5;
    return 1;
}
static void test_pvehk_launch_slots(void) {
    static void *suit_vtable[PVEHK_SET_MOVEMENT + 1], *zone_vtable[0x11e8 / 8 + 1];
    static _Alignas(16) unsigned char zone[0x90], suit[PVEHK_MOVEMENT + 0x10], ship[0x90],
            other_controller[0x10];
    const pvehk_launch_fns lf_was = pvehk_lf;
    int (*const time_was)(double *) = pnat_fn.time;
    const uint64_t launches = pvehk_launches, skips = pvehk_launch_skips;
    const size_t events_was = pdeath_event_length;
    suit_vtable[0x11e8 / 8] = (void *)test_plz_isa;
    suit_vtable[PVEHK_SET_MOVEMENT] = (void *)test_plz_set;
    zone_vtable[0x11e8 / 8] = (void *)test_plz_isa;
    memset(zone, 0, sizeof(zone));
    {
        void *v = zone_vtable;
        memcpy(zone, &v, 8);
    }
    zone[0x82] = 1;
    memset(ship, 0, sizeof(ship));
    {
        uint64_t id = 0x3001;
        void *z = zone;
        memcpy(ship + 8, &id, 8);
        memcpy(ship + 0x70, &z, 8);
    } /* the ship in the zone */
    pvehk_lf.place = test_plz_place;
    pvehk_lf.velocity = test_plz_velocity;
    pvehk_lf.linear = test_plz_linear;
    pvehk_lf.allocate = test_plz_allocate;
    pnat_fn.time = test_plz_now;
    const unsigned slots[3] = {2, 3, 8};
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = slots[i];
        memset(suit, 0, sizeof(suit));
        {
            void *v = suit_vtable;
            uint64_t id = 0x3100 + k;
            memcpy(suit, &v, 8);
            memcpy(suit + 8, &id, 8);
        } /* MD's suit: no zone needed */
        memset(test_plz_calls, 0, sizeof(test_plz_calls));
        memset(test_plz_seen, 0, sizeof(test_plz_seen));
        test_plz.start_ok = 0;
        /* X4's steps in its order: the ship's exit pose and push (2 m/s) in the ship's zone at the game time from X4's start
         * values, the controller of both from 0xb0 bytes at 16, set on the suit with (1, 0) */
        assert(pvehk_launch(k, suit, ship) == 1 && pvehk_launches == launches + i + 1 &&
               !strcmp(pvehk_launch_why, "-"));
        assert(test_plz_seen[0] == ship && test_plz_seen[1] == zone && test_plz_time[0] == 123.5 &&
               test_plz_push == 2.0f && test_plz.start_ok && test_plz_calls[0] == 1 && !test_plz_calls[1]);
        assert(test_plz_calls[3] == 1 && test_plz.size == PVEHK_LINEAR_SIZE && test_plz.align == 0x10);
        assert(test_plz_calls[2] == 1 && test_plz_pose_in[0] == 1 && test_plz_pose_in[2] == 3 &&
               test_plz_pose_in[4] == 1 && test_plz_pose_in[9] == 1 && test_plz_pose_in[14] == 1 &&
               test_plz_vel_in[0] == 4 && test_plz_vel_in[1] == -5 && test_plz_vel_in[2] == 6 &&
               test_plz_vel_in[4] == 0.25f && test_plz_vel_in[7] == 0.5f && test_plz_time[2] == 123.5 &&
               test_plz_flags[2] == 1); /* all 32 bytes */
        assert(test_plz_calls[4] == 1 && test_plz_seen[4] == suit && test_plz_seen[5] == test_plz_memory &&
               test_plz_flags[1] == 1); /* (1, 0) */
        assert(pvehk_launch_velocity[0] == 4 && pvehk_launch_velocity[1] == -5 &&
               pvehk_launch_velocity[2] == 6);
        /* the second after the exit: one row a tick, the suit's own velocity (in its zone), then none; the controller's
         * class at the first row and at a change only */
        {
            void *z = zone;
            memcpy(suit + 0x70, &z, 8);
        }
        pdeath_event_length = 0;
        pvehk_watch_start(k, suit, 100);
        for (uint64_t t = 101; t <= 100 + PVEHK_WATCH_TICKS; t++) {
            if (t == 110) {
                void *c = other_controller;
                memcpy(suit + PVEHK_MOVEMENT, &c, 8);
            } /* another controller from tick 110 */
            if (t == 120) {
                void *c = NULL;
                memcpy(suit + PVEHK_MOVEMENT, &c, 8);
            } /* ...and none from 120 */
            pvehk_watch_row(k, t);
        }
        {
            char want[48];
            snprintf(want, sizeof(want), "suitv:%u@7.000/8.000/9.000", k);
            assert(strstr(pdeath_events, want));
            unsigned rows = 0;
            for (const char *at = pdeath_events; (at = strstr(at, "suitv:")); at++) {
                ++rows;
            }
            assert(rows == PVEHK_WATCH_TICKS);
            rows = 0;
            for (const char *at = pdeath_events; (at = strstr(at, "suitc:")); at++) {
                ++rows;
            }
            assert(rows == 3);
            snprintf(want, sizeof(want), "suitc:%u@0,suitv:%u@", k, k);
            assert(strstr(pdeath_events, want));
            snprintf(want, sizeof(want), ",suitc:%u@", k);
            assert(!strncmp(pdeath_events, want + 1, strlen(want + 1)));
        } /* the first row's */
        pdeath_event_length = 0;
        pvehk_watch_row(k, 101 + PVEHK_WATCH_TICKS);
        assert(!pdeath_event_length && !pvehk_watch[k - 1].suit);
        /* The diagnostic uses the same rounding and signed zero as the C runtime. */
        {
            char want[64];
            pvehk_watch_start(k, suit, 150);
            pvehk_watch_row(k, 150);
            snprintf(want, sizeof(want), "suitc:%u@0,suitv:%u@%.3f/%.3f/%.3f", k, k, 1.0625, -3.1875, -0.0);
            assert(!strcmp(pdeath_events, want) && pdeath_event_length == strlen(want));
            pdeath_event_length = 0;
            pvehk_lf.velocity = NULL;
            pvehk_watch_row(k, 151);
            assert(!pvehk_watch[k - 1].suit && !pdeath_event_length);
            pvehk_lf.velocity = test_plz_velocity;
        }
        pvehk_watch_start(k, suit, 200);
        {
            uint64_t other = 0x9999;
            memcpy(suit + 8, &other, 8);
        }
        pvehk_watch_row(k, 201); /* the suit gone (another ID) */
        assert(!pdeath_event_length && !pvehk_watch[k - 1].suit);
    }
    /* When suit and ship live in different zones, place() receives the suit's own zone (Known-Issue #35). */
    {
        static _Alignas(16) unsigned char suit_zone[0x90];
        memset(suit_zone, 0, sizeof(suit_zone));
        {
            void *v = zone_vtable;
            memcpy(suit_zone, &v, 8);
        }
        suit_zone[0x82] = 1;
        {
            void *z = suit_zone;
            memcpy(suit + 0x70, &z, 8);
        }
        memset(test_plz_calls, 0, sizeof(test_plz_calls));
        memset(test_plz_seen, 0, sizeof(test_plz_seen));
        assert(pvehk_launch(2, suit, ship) == 1 && test_plz_seen[0] == ship && test_plz_seen[1] == suit_zone);
    }
    /* refused, nothing set: the same object, no zone, no memory, no functions */
    {
        const uint64_t given = pvehk_launches;
        memset(test_plz_calls, 0, sizeof(test_plz_calls));
        assert(!pvehk_launch(2, ship, ship) && !strcmp(pvehk_launch_why, "objects"));
        {
            void *none = NULL;
            memcpy(ship + 0x70, &none, 8);
            memcpy(suit + 0x70, &none, 8);
        }
        assert(!pvehk_launch(3, suit, ship) && !strcmp(pvehk_launch_why, "zone") && !test_plz_calls[0]);
        {
            void *z = zone;
            memcpy(ship + 0x70, &z, 8);
        }
        pnat_fn.time = NULL;
        unsigned char setter[sizeof(suit_vtable[0])];
        memcpy(setter, &suit_vtable[PVEHK_SET_MOVEMENT], sizeof(setter));
        suit_vtable[PVEHK_SET_MOVEMENT] = NULL;
        assert(!pvehk_launch(2, suit, ship) && !strcmp(pvehk_launch_why, "time"));
        pnat_fn.time = test_plz_now;
        assert(!pvehk_launch(2, suit, ship) && !strcmp(pvehk_launch_why, "vtable") && !test_plz_calls[0]);
        memcpy(&suit_vtable[PVEHK_SET_MOVEMENT], setter, sizeof(setter));
        test_plz.no_memory = 1;
        assert(!pvehk_launch(8, suit, ship) && !strcmp(pvehk_launch_why, "allocate") && !test_plz_calls[4]);
        test_plz.no_memory = 0;
        pvehk_lf.linear = NULL;
        assert(!pvehk_launch(8, suit, ship) && !strcmp(pvehk_launch_why, "functions"));
        assert(pvehk_launches == given && pvehk_launch_skips == skips + 6);
    }
    {
        char row[4096];
        assert(pdeath_status(row, sizeof(row)) && strstr(row, " launch=") &&
               strstr(row, "/functions/4.000,-5.000,6.000"));
    }
    pvehk_lf = lf_was;
    pnat_fn.time = time_was;
    pvehk_launches = launches;
    pvehk_launch_skips = skips;
    pvehk_launch_why = "-";
    memset(pvehk_launch_velocity, 0, sizeof(pvehk_launch_velocity));
    memset(pvehk_watch, 0, sizeof(pvehk_watch));
    pdeath_event_length = events_was;
    printf("pilot suit start (X4's eject on the transporter's way: the exit pose and 2 m/s push from the ship left, in its zone, a linear velocity controller on the suit) and its velocity and controller rows: slots 2, 3, 8 PASS\n");
}
/* The eject's later steps for slots 2..N (pvehk_exit, as X4 runs them for its own player): the suit's path
 * (its mode 6 through the path's slot, no flight assist, the ship left as its forced reference), the ship's
 * suit hatch through the eject's filter, admitted and opened, or a ship without one raising its entry time
 * 5 s; the ship left noted on a suit with a body; off (suit value 3): none of it. */
static struct {
    unsigned calls[9];
    unsigned char *seen[6], flags[13], path[16], hatch[16], filter[8], *found;
    uint64_t id;
    unsigned mode;
    double until;
} test_pxe;
static void test_pxe_mode(unsigned char *path, unsigned mode) {
    ++test_pxe.calls[0];
    test_pxe.seen[0] = path;
    test_pxe.mode = mode;
}
static unsigned char *test_pxe_path_of(unsigned char *object, unsigned char one) {
    ++test_pxe.calls[1];
    return one == 1 && object ? test_pxe.path : NULL;
}
static void test_pxe_assist(unsigned char *object, unsigned char on) {
    ++test_pxe.calls[2];
    test_pxe.seen[1] = object;
    test_pxe.flags[0] = on;
}
static void test_pxe_reference(unsigned char *path, uint64_t id) {
    ++test_pxe.calls[3];
    test_pxe.seen[0] = path;
    test_pxe.id = id;
}
static unsigned char *test_pxe_filter(unsigned char *object, const uint32_t *cls, unsigned char a,
                                      unsigned char b, uint64_t c, unsigned char d, unsigned char e,
                                      unsigned char f, unsigned char g, unsigned char h, unsigned char i,
                                      unsigned char j, unsigned char l, unsigned char m, uint64_t n) {
    const unsigned char got[13] = {a, b, c != 0, d, e, f, g, h, i, j, l, m, n != 0};
    ++test_pxe.calls[4];
    test_pxe.seen[2] = object;
    memcpy(test_pxe.flags, got, sizeof(got));
    return cls && *cls == 77 ? test_pxe.filter : NULL;
}
static void test_pxe_first(unsigned char *object, unsigned char **out, unsigned char *filter) {
    ++test_pxe.calls[5];
    test_pxe.seen[3] = object;
    *out = filter == test_pxe.filter ? test_pxe.found : NULL;
}
static void test_pxe_admit(unsigned char *hatch, unsigned char *suit) {
    ++test_pxe.calls[6];
    test_pxe.seen[4] = hatch;
    test_pxe.seen[5] = suit;
}
static void test_pxe_open(unsigned char *hatch) {
    test_pxe.calls[7] += hatch == test_pxe.seen[4]; /* after the admit, the same hatch */
}
static void test_pxe_raise(unsigned char *ship, double until) {
    ++test_pxe.calls[8];
    test_pxe.seen[2] = ship;
    test_pxe.until = until;
}
static int test_pxe_event(const char *kind, unsigned k) {
    char want[32];
    snprintf(want, sizeof(want), "%s:%u", kind, k);
    return strstr(pdeath_events, want) != NULL;
}
/* One slot's exit with the steps on: what each fake saw, the counts, the event, the ship left on the suit. */
static void test_pxe_on(unsigned k, unsigned char *suit, unsigned char *ship, int hatch, int body) {
    static const unsigned char want[13] = {0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0}; /* the eject's flags */
    uint64_t before[3], left = 0;
    double when = 0;
    memcpy(before, pvehk_x.counts, sizeof(before));
    memset(&test_pxe.calls, 0, sizeof(test_pxe.calls));
    memset(test_plz_calls, 0, sizeof(test_plz_calls));
    test_pxe.found = hatch ? test_pxe.hatch : NULL;
    test_pxe.until = 0;
    pdeath_suit = 1;
    pdeath_event_length = 0;
    assert(pvehk_launch(k, suit, ship) == 1 && test_plz_calls[4] == 1);
    assert(test_pxe.calls[1] == 2 && test_pxe.calls[0] == 1 && test_pxe.mode == 6 && test_pxe.calls[2] == 1 &&
           test_pxe.seen[1] == suit && !test_pxe.flags[0] && test_pxe.calls[3] == 1 &&
           test_pxe.seen[0] == test_pxe.path && test_pxe.id == 3001); /* the path's three steps */
    assert(test_pxe.calls[4] == 1 && test_pxe.calls[5] == 1 && test_pxe.seen[3] == ship &&
           !memcmp(test_pxe.flags, want, sizeof(want)));
    if (hatch) {
        assert(test_pxe.calls[6] == 1 && test_pxe.seen[4] == test_pxe.hatch && test_pxe.seen[5] == suit &&
               test_pxe.calls[7] == 1 && !test_pxe.calls[8] && pvehk_x.counts[1] == before[1] + 1);
    } else {
        assert(!test_pxe.calls[6] && !test_pxe.calls[7] && test_pxe.calls[8] == 1);
        assert(test_pxe.seen[2] == ship && test_pxe.until == 123.5 + 5.0);
        assert(pvehk_x.counts[2] == before[2] + 1);
    }
    assert(pvehk_x.counts[0] == before[0] + 1 && test_pxe_event(hatch ? "hatch" : "nohatch", k));
    memcpy(&left, suit + X4_SUIT_EXIT_SUIT_LEFT_SHIP, 8);
    memcpy(&when, suit + X4_SUIT_EXIT_SUIT_LEFT_TIME, 8);
    assert(body ? left == 3001 && when == 123.5 : !left && when == 0);
}
/* Off (the arming's suit value 3): the start alone, none of the later steps. */
static void test_pxe_off(unsigned k, unsigned char *suit, unsigned char *ship) {
    uint64_t before[3];
    memcpy(before, pvehk_x.counts, sizeof(pvehk_x.counts));
    memset(&test_pxe.calls, 0, sizeof(test_pxe.calls));
    pdeath_suit = 3;
    assert(pvehk_launch(k, suit, ship) == 1 && !memcmp(before, pvehk_x.counts, sizeof(pvehk_x.counts)));
    for (unsigned c = 0; c < 9; c++) {
        assert(!test_pxe.calls[c]);
    }
}
/* The fakes in place: X4's start's (test_plz_*), the exit's, the path's slot, the ship's entry time slot. */
static void test_pxe_fakes(void **suit_vtable, void **zone_vtable, void **path_vtable, void **ship_vtable) {
    static const uint32_t hatch_class = 77;
    suit_vtable[PVEHK_SET_MOVEMENT] = (void *)test_plz_set;
    zone_vtable[0x11e8 / 8] = (void *)test_plz_isa;
    path_vtable[X4_SUIT_EXIT_PATH_MODE_SLOT] = (void *)test_pxe_mode;
    ship_vtable[X4_SLOT_CONTAINER_RAISE_OWN_ENTRY_TIME_TO_AT_LEAST] = (void *)test_pxe_raise;
    memcpy(test_pxe.path, &path_vtable, 8);
    pvehk_lf.place = test_plz_place;
    pvehk_lf.velocity = test_plz_velocity;
    pvehk_lf.linear = test_plz_linear;
    pvehk_lf.allocate = test_plz_allocate;
    pvehk_x.path_of = test_pxe_path_of;
    pvehk_x.assist = test_pxe_assist;
    pvehk_x.reference = test_pxe_reference;
    pvehk_x.filter = test_pxe_filter;
    pvehk_x.first = test_pxe_first;
    pvehk_x.admit = test_pxe_admit;
    pvehk_x.open = test_pxe_open;
    pvehk_x.hatch_class = &hatch_class;
    pnat_fn.time = test_plz_now;
}
static void test_pvehk_exit_slots(void) {
    static void *suit_vtable[PVEHK_SET_MOVEMENT + 1], *zone_vtable[0x11e8 / 8 + 1], *path_vtable[64],
            *ship_vtable[X4_SLOT_CONTAINER_RAISE_OWN_ENTRY_TIME_TO_AT_LEAST + 1];
    static _Alignas(16) unsigned char zone[144], suit[X4_SUIT_EXIT_SUIT_LEFT_TIME + 8], ship[144];
    const pvehk_launch_fns lf_was = pvehk_lf;
    const pvehk_exit_state x_was = pvehk_x;
    const int suit_was = pdeath_suit;
    int (*const time_was)(double *) = pnat_fn.time;
    const uint64_t launches = pvehk_launches;
    const size_t events_was = pdeath_event_length;
    test_pxe_fakes(suit_vtable, zone_vtable, path_vtable, ship_vtable);
    {
        void *zv = zone_vtable, *sv = ship_vtable, *z = zone;
        uint64_t id = 3001;
        memcpy(zone, &zv, 8);
        memcpy(ship, &sv, 8);
        memcpy(ship + 8, &id, 8);
        memcpy(ship + 0x70, &z, 8);
    } /* the ship in the zone, its vtable with the entry time's slot */
    zone[0x82] = 1;
    const unsigned slots[3] = {2, 3, 8};
    for (unsigned i = 0; i < 3; i++) {
        void *v = suit_vtable;
        uint64_t id = 3100 + slots[i], body = slots[i] == 3 ? 5000 : 0; /* slot 3's suit has a body */
        memset(suit, 0, sizeof(suit));
        memcpy(suit, &v, 8);
        memcpy(suit + 8, &id, 8);
        memcpy(suit + X4_SUIT_EXIT_SUIT_BODY, &body, 8);
        test_pxe_on(slots[i], suit, ship, slots[i] != 8, body != 0); /* slot 8's ship has no suit hatch */
        test_pxe_off(slots[i], suit, ship);
    }
    {
        char row[8192];
        assert(pdeath_status(row, sizeof(row)) && strstr(row, " exit="));
    }
    pvehk_lf = lf_was;
    pvehk_x = x_was;
    pdeath_suit = suit_was;
    pnat_fn.time = time_was;
    pvehk_launches = launches;
    pvehk_launch_why = "-";
    memset(pvehk_launch_velocity, 0, sizeof(pvehk_launch_velocity));
    pdeath_event_length = events_was;
    printf("pilot suit exit (X4's eject's later steps: the suit's path, the ship's suit hatch admitted and "
           "opened or the entry time without one, the ship left on a suit with a body; off: none): "
           "slots 2, 3, 8 PASS\n");
}
static void test_pvehk_aboard_slots(void) {
    static void *vtable[0x11e8 / 8 + 1];
    static _Alignas(16) unsigned char claimed[0x90], deck[0x90], room[0x90], home[0x90], ship1[0x90],
            ship4[0x90], cabin1[0x90], suits[9][0x90], player1[PFSLOT_POSITION + 8], loose[0x90];
    static pslot_slot kept[PILOT_SLOTS + 1];
    static pilot_slot kept_pilot[PILOT_SLOTS];
    const unsigned count = pilot_slot_count;
    unsigned char *const p1_was = pslot_p1;
    _Static_assert(sizeof(kept) == sizeof(pslots) && sizeof(kept_pilot) == sizeof(pilot_slots),
                   "the slot tables as kept");
    memcpy(kept, pslots, sizeof(kept));
    memcpy(kept_pilot, pilot_slots, sizeof(kept_pilot));
    vtable[0x11e8 / 8] = (void *)test_pdf_isa;
    test_pdf_component(claimed, vtable, 0x3001, NULL, 1);
    test_pdf_component(deck, vtable, 0x3002, claimed, 0);
    test_pdf_component(room, vtable, 0x3003, deck, 0);
    test_pdf_component(home, vtable, 0x2001, NULL, 1);
    test_pdf_component(ship1, vtable, 0x1001, NULL, 1);
    test_pdf_component(ship4, vtable, 0x4001, NULL, 1);
    test_pdf_component(cabin1, vtable, 0x5001, NULL, 1);
    test_pdf_component(player1, vtable, 0x5002, cabin1, 0);
    test_pdf_component(loose, vtable, 0x3004, NULL, 0);
    /* the room's ship: its first ancestor of the ship class (a ship is its own); a component under none: none */
    assert(pveh_ship_from(room) == claimed && pveh_ship_from(claimed) == claimed && !pveh_ship_from(NULL) &&
           !pveh_ship_from(loose));
    memset(pslots, 0, sizeof(pslots));
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = 8;
    pslot_p1 = player1;
    const int foot_armed_was = pfslot_armed;
    pfslot_armed = 0;
    pilot_slots[0].resolved = 1;
    pilot_slots[0].runtime = 0x1001; /* assigned, empty */
    pslots[4].ship = ship4;
    pslots[4].seated = 1;
    pilot_slots[3].resolved = 1;
    pilot_slots[3].runtime = 0x4001; /* slot 4 seated in ship4 */
    const unsigned suited[3] = {2, 3, 8};
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = suited[i];
        test_pdf_component(suits[k], vtable, 0x6000 + k, claimed,
                           1); /* each suit docked at the claimed ship */
        pslots[k].ship = suits[k];
        pslots[k].seated = 1;
        pilot_slots[k - 1].resolved = 1;
        pilot_slots[k - 1].runtime = 0x6000 + k;
    }
    pvehk_aboard_test = NULL;
    static _Alignas(16) unsigned char npc[0x90];
    test_pdf_component(npc, vtable, 0x7001, NULL, 1);
    test_pdf_npc = npc;
    pvehk_owner_test = test_pdf_owned;
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = suited[i], other = suited[(i + 1) % 3];
        /* Other ships: never none, never the caller's own (who is at whose controls: below). */
        assert(!pvehk_others_ship(k, NULL) && !pvehk_others_ship(k, suits[k]));
        assert(!pvehk_aboard_of(k, npc, home)); /* an NPC's ship (X4 let a suit in): no seat */
        assert(pvehk_aboard_of(k, claimed, home) == claimed); /* the ship just claimed */
        assert(pvehk_aboard_of(k, claimed, NULL) == claimed); /* ...also with the ship it left gone */
        assert(!pvehk_aboard_of(k, home, home) &&
               !pvehk_aboard_of(k, NULL, home)); /* the ship it left: home's way; none */
        assert(!pvehk_aboard_of(k, suits[k], home) &&
               !pvehk_aboard_of(k, suits[other], home)); /* its suit, another slot's suit */
        assert(pvehk_aboard_of(k, ship1, home) == ship1);
        assert(!pvehk_aboard_of(k, ship4, home));
        assert(pvehk_aboard_of(k, cabin1, home) == cabin1);
        int pilot = 119, none = 0;
        pfslot_pilot_position_test = pilot;
        memcpy(player1 + PFSLOT_POSITION, &pilot, 4);
        assert(!pvehk_aboard_of(k, cabin1, home) && pvehk_aboard_of(k, ship1, home) == ship1);
        assert(pvehk_others_ship(k, cabin1) && !pvehk_others_ship(k, ship1) &&
               !pvehk_others_ship(k, claimed));
        memcpy(player1 + PFSLOT_POSITION, &none, 4);
        assert(!pvehk_others_ship(k, cabin1));
        pslots[4].seated = 0;
        assert(!pvehk_others_ship(k, ship4));
        pslots[4].seated = 1;
        pfslot_pilot_position_test = 0;
        assert(pvehk_aboard(k, room, home) == claimed && !pvehk_aboard(k, loose, home));
        assert(!pvehk_aboard(k, NULL, home)); /* no room and no target: home's way */
    }
    /* X4's own target when its entry names no room (pvehk_entry_target): the suit's connection 14, its component, from
     * that component's parent on the first ancestor of class 0x6f (here: the claimed ship's deck, byte +0x81); a suit
     * without connections, a lookup that finds none, no such ancestor: none; without the pinned lookup: none. */
    {
        static _Alignas(16) unsigned char connections[0x20], connection[0x30], holder[0x20], dockcomp[0x90],
                suit[PVEHK_CONNECTIONS + 8];
        unsigned char *p;
        const pvehk_find_fn find_was = pvehk_find;
        test_pdf_component(dockcomp, vtable, 0x3005, deck, 0);
        test_pdf_component(suit, vtable, 0x6009, NULL, 1);
        p = connections;
        memcpy(suit + PVEHK_CONNECTIONS, &p, 8);
        p = holder;
        memcpy(connection + 0x20, &p, 8);
        p = dockcomp;
        memcpy(holder + 0x18, &p, 8);
        deck[0x81] = 1; /* the deck answers class 0x6f */
        pvehk_find = test_pdf_find;
        test_pdf_connections = connections;
        test_pdf_connection = connection;
        test_pdf_finds = 0;
        assert(pvehk_entry_target(suit) == deck && test_pdf_finds == 1);
        /* The deck is accepted at ancestor 32 and refused at 33. */
        {
            _Alignas(16) unsigned char links[32][sizeof(dockcomp)], saved[sizeof(dockcomp)];
            memcpy(saved, dockcomp, sizeof(saved));
            unsigned char *parent = deck;
            for (unsigned i = 0; i < 32; i++) {
                test_pdf_component(links[i], vtable, i + 1, parent, 0);
                parent = links[i];
            }
            test_pdf_component(dockcomp, vtable, 1, links[30], 0);
            assert(pvehk_entry_target(suit) == deck);
            test_pdf_component(dockcomp, vtable, 1, links[31], 0);
            assert(!pvehk_entry_target(suit));
            memcpy(dockcomp, saved, sizeof(saved));
        }
        assert(pvehk_aboard(2, pvehk_entry_target(suit), home) == claimed &&
               pvehk_aboard(3, pvehk_entry_target(suit), home) == claimed);
        test_pdf_connection = NULL;
        assert(!pvehk_entry_target(suit)); /* none found */
        test_pdf_connection = connection;
        deck[0x81] = 0;
        assert(!pvehk_entry_target(suit)); /* no 0x6f */
        deck[0x81] = 1;
        memset(suit + PVEHK_CONNECTIONS, 0, 8);
        assert(!pvehk_entry_target(suit)); /* no connections */
        p = connections;
        memcpy(suit + PVEHK_CONNECTIONS, &p, 8);
        pvehk_find = NULL;
        assert(!pvehk_entry_target(suit) && !pvehk_entry_target(NULL));
        pvehk_find = find_was;
        deck[0x81] = 0;
        test_pdf_connections = test_pdf_connection = NULL;
    }
    {
        uint64_t zero = 0;
        memcpy(claimed + 8, &zero, 8);
        assert(!pvehk_aboard_of(2, claimed, home) && !pvehk_aboard_of(3, claimed, home));
    } /* no ID yet */
    pvehk_owner_test = NULL;
    test_pdf_npc = NULL;
    pfslot_armed = foot_armed_was;
    memcpy(pslots, kept, sizeof(kept));
    memcpy(pilot_slots, kept_pilot, sizeof(kept_pilot));
    pilot_slot_count = count;
    pslot_p1 = p1_was;
}
static void *test_pdf_zone_live;
static unsigned test_pdf_zone_calls; /* 0xd9b250 as the hook's original: the zone it would read */
static void test_pdf_zone_original(void *controller) {
    (void)controller;
    memcpy(&test_pdf_zone_live, pnat_base + PVEHK_ZONE_POINTER, 8);
    ++test_pdf_zone_calls;
}
static struct {
    void *player;
    unsigned vtable;
    uint64_t was, is;
} test_pdf_posts[4];
static unsigned test_pdf_post_n; /* pvehk_event_post */
static void test_pdf_post(void *player, unsigned vtable, uint64_t was, uint64_t is) {
    if (test_pdf_post_n < 4) {
        test_pdf_posts[test_pdf_post_n].player = player;
        test_pdf_posts[test_pdf_post_n].vtable = vtable;
        test_pdf_posts[test_pdf_post_n].was = was;
        test_pdf_posts[test_pdf_post_n].is = is;
    }
    ++test_pdf_post_n;
}
static int test_pdf_events(const char *want) {
    const char *e = pdeath_take_events();
    return want ? e && !strcmp(e, want) : !e;
}
/* The suit's weapons (pvehk_equip): X4's installer, group and active-group calls as far as the module sees them. */
static unsigned test_pdf_installs, test_pdf_grouped[2], test_pdf_activated[2], test_pdf_ended;
static unsigned char test_pdf_weapon[4][16], test_pdf_macro_block[0x10c0];
static void test_pdf_install(void *ship, void **weapon, void *description) {
    void *macro = NULL, *vt = NULL;
    uint64_t cap = 0;
    memcpy(&vt, description, 8);
    memcpy(&cap, (unsigned char *)description + 0x28, 8);
    memcpy(&macro, (unsigned char *)description + 0x40, 8);
    assert(ship == test_pslot_ship2 && vt == (void *)(pnat_base + PVEHK_DESCRIPTION_VTABLE) && cap == 4 &&
           test_pdf_installs < 4);
    *weapon = macro == (void *)0x3333
                      ? NULL
                      : test_pdf_weapon[test_pdf_installs]; /* 0x3333: a macro the suit has no place for */
    ++test_pdf_installs;
}
static void test_pdf_group(void *ship, void *weapon, unsigned group, unsigned char primary) {
    (void)ship;
    (void)weapon;
    test_pdf_grouped[primary ? 1 : 0] += 1u + 16u * group;
}
static void test_pdf_activate(void *ship, unsigned group, unsigned char primary) {
    (void)ship;
    test_pdf_activated[primary ? 1 : 0] = group + 1u;
}
static unsigned char *test_pdf_macro_data(void *macro) {
    (void)macro;
    return test_pdf_macro_block;
}
static void test_pdf_description_end(void *description) {
    (void)description;
    ++test_pdf_ended;
}
/* The block's state before it, put back at its end. */
typedef struct {
    pfslot_fns fn;
    uint64_t start, stop, issued;
    int capturing;
    unsigned capture_slot;
    unsigned char room_parent[8], ship_parent[8];
    void *ship_is, *ship_spare, *ship_kill, *player_spare;
    double hull1, hull2;
    LONG64 walk_passes, adopted, kept_seated;
    const char *foot_stage;
} test_pdf_saved;
static void test_pdf_call(unsigned char out[5], unsigned site, unsigned target) {
    const int32_t rel = X4D(target, site + 5);
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
}
/* Slot 1's player and what held it before the block (test_pdf_begin takes it out, test_pdf_end puts it back). */
static unsigned char *test_pdf_p1;
static void *test_pdf_p1_parent;
/* Client 2, the window 10..200 (take 7), everything armed as the probe arms it; slot 2 seated at take-1 with its body in
 * its cockpit room, the walking update's call site and the death module's guard from take. */
static unsigned char *test_pdf_p1;
static void *test_pdf_p1_parent;
static void test_pdf_begin(unsigned char *region, unsigned char *input, unsigned char *p1, unsigned char *p2,
                           test_pdf_saved *v) {
    void *agent = test_pslot_agent2, *room = test_pslot_room;
    unsigned char *controller = test_pnat_controller;
    void **pvt = (void **)(region + VPS_PLAYER_VTABLE);
    pslot_slot *s = &pslots[2];
    v->fn = pfslot_fn;
    v->start = pilot_start;
    v->stop = pilot_stop;
    v->issued = stats.issued;
    v->capturing = pstk_capturing;
    v->capture_slot = pstk_capture_slot;
    memcpy(v->room_parent, test_pslot_room + 0x70, 8);
    memcpy(v->ship_parent, test_pslot_ship2 + 0x70, 8);
    v->ship_is = test_pslot_ship_vt[PSLOT_IS_CLASS];
    v->ship_spare = test_pslot_ship_vt[PFBODY_KILL_SLOT];
    v->ship_kill = test_pslot_ship_vt[PDEATH_KILL_SLOT];
    v->player_spare = pvt[PFBODY_KILL_SLOT];
    v->hull1 = *(double *)(test_pnat_ship + PDEATH_HULL);
    v->hull2 = *(double *)(test_pslot_ship2 + PDEATH_HULL);
    v->walk_passes = pfoot_walk_passes;
    v->adopted = pfoot_adopted;
    v->kept_seated = pfoot_kept_seated;
    v->foot_stage = pfoot_stage; /* slot 1's foot test counts from here */
    test_pfbody_cameras_note();
    test_pfbody_removed = 0;
    memset(p2 + PFBODY_CAMERA, 0, 8);
    memset(p2 + PFBODY_HOLD, 0, 4);
    p2[PFBODY_LIFECYCLE] = 0;
    /* Client 2, the window 10..200 (take 7); slot 2 seated at 6 in its ship's cockpit room, docked (room -> ship -> dock). */
    test_pslot_reset();
    assert(pslot_arm_using(3));
    pslots[2].player = p2;
    pslot_p1 = p1;
    /* Slot 1's player is not in slot 2's ship: a kill question about that ship is none of its own (pdeath_kill_guard). */
    test_pdf_p1 = p1;
    memcpy(&test_pdf_p1_parent, p1 + 0x70, 8);
    memset(p1 + 0x70, 0, 8);
    memset(p2 + 0x70, 0, 8);
    memset(p2 + 0x200, 0, 8);
    memcpy(test_pslot_ship2 + 0x200, &agent, 8);
    memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
    test_pslot_parent = test_pslot_room;
    stats.issued = 6;
    pilot_start = 10;
    pilot_stop = 200;
    pnat_input = input;
    pstk_capturing = 1;
    pstk_capture_slot = 2;
    pstk_local_active = 0;
    pnat_controller = controller;
    pnat_ship = test_pnat_ship;
    pstk_flight = 0;
    pfire_armed = 0;
    pres_slot = 0;
    test_pslot_p1_stood = 0;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = test_pnat_ship;
    pilot_slots[0].player = 1;
    pilot_slots[0].runtime = 0x1001;
    pilot_slots[0].seen = 1;
    pilot_slots[0].found = test_pnat_ship;
    pilot_slots[1].resolved = 1;
    pilot_slots[1].object = test_pslot_ship2;
    pilot_slots[1].runtime = 0x2001;
    pilot_slots[1].seen = 1;
    pilot_slots[1].found = test_pslot_ship2;
    *(double *)(test_pnat_ship + PDEATH_HULL) = 100.0;
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
    test_pnat_ship[PDEATH_LIFECYCLE] = 0;
    test_pslot_ship2[PDEATH_LIFECYCLE] = 0;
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
    test_pdf_call(region + PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER);
    test_pfslot_fpc_vt[3] = (void *)test_pfslot_fpc_is;
    test_pfslot_fpc_vt[20] = (void *)test_pfslot_fpc_next;
    {
        void *vt = test_pfslot_fpc_vt;
        memset(test_pfslot_fpc1, 0, sizeof(test_pfslot_fpc1));
        memcpy(test_pfslot_fpc1, &vt, 8);
        test_pfslot_fpc1[PFSLOT_FPC_READY] = 1;
    }
    test_pslot_ship_vt[PSLOT_IS_CLASS] = (void *)test_pfslot_ship_is;
    {
        void *vt = test_pfslot_dock_vt, *dock = test_pfslot_dock, *ship = test_pslot_ship2;
        test_pfslot_dock_vt[PSLOT_IS_CLASS] = (void *)test_pfslot_dock_is;
        memset(test_pfslot_dock, 0, sizeof(test_pfslot_dock));
        memcpy(test_pfslot_dock, &vt, 8);
        memcpy(test_pslot_ship2 + 0x70, &dock, 8);
        memcpy(test_pslot_room + 0x70, &ship, 8);
    }
    {
        void *vt = test_pfslot_target_vt;
        test_pfslot_target_vt[0x11e0 / 8] = (void *)test_pfslot_target_is;
        memset(test_pfslot_target, 0, sizeof(test_pfslot_target));
        memcpy(test_pfslot_target, &vt, 8);
    }
    {
        void *c = test_pfslot_conversation;
        memset(test_pfslot_conversation, 0, sizeof(test_pfslot_conversation));
        *(int *)(test_pfslot_conversation + 0x1a0) = 1;
        memcpy(region + PFSLOT_CONVERSATION, &c, 8);
    }
    *(int *)(region + PFSLOT_POSITION_NONE) = 0x55;
    test_pdf_call(region + PFSLOT_CALL_SITE, PFSLOT_CALL_SITE, PFSLOT_FPC_UPDATE);
    memcpy(region + PFBODY_KILL_SITE, pfbody_kill_bytes, sizeof(pfbody_kill_bytes));
    pfslot_fn = (pfslot_fns){test_pfslot_may_stand,
                             test_pfslot_make_fpc,
                             test_pfslot_update_fn,
                             test_pfslot_pose,
                             test_pfslot_place,
                             test_pfslot_conn_type,
                             test_pfslot_ship_conn,
                             test_pfslot_dock_conn,
                             test_pfslot_place_tagged,
                             test_pfslot_ship_record,
                             test_pfslot_dock_record,
                             test_pfslot_tag_has,
                             NULL};
    *(int *)(region + PFSLOT_GETUP_TAG) = 0x4242;
    test_pfslot_may = 1;
    test_pfslot_ship_found = 0;
    memset(test_pfslot_fpc, 0, sizeof(test_pfslot_fpc));
    test_pslot_ship_vt[PFBODY_KILL_SLOT] = (void *)test_pdf_spare;
    pvt[PFBODY_KILL_SLOT] = (void *)test_pdf_spare;
    test_pslot_ship_vt[PDEATH_KILL_SLOT] = (void *)test_pdeath_kill;
    test_pdeath_kills = 0;
    /* Arming: the death module with its suit and a respawn 20 ticks after a death, then slot 1 on foot, slots 2..N on foot and
     * the bodies, as the probe arms them; neither foot module refuses the death module any more. */
    pdeath_armed = 0;
    pdeath_failed = 0;
    pdeath_why = "-";
    test_pnat_eject_option = 1;
    pdeath_event("live", 2); /* still unread from the previous session */
    assert(pdeath_event_length);
    assert(pdeath_arm_using(20, 1) && pdeath_armed && pdeath_suit);
    assert(!pdeath_take_events());
    assert(!pdeath_suit_ship(2, 0x2003) && !pdeath_slots[1].suit);
    pfoot_armed = 1;
    pfoot_failed = 0;
    pfoot_why = "-";
    pfoot_state = PFOOT_SEATED;
    pfoot_transition_tick = 0;
    assert(pfslot_arm_using() && pfslot_armed);
    pfbody_connect = test_pfbody_connect;
    pfbody_filter = test_pfbody_filter_object;
    test_pfbody_mode = 0;
    test_pfbody_calls = 0;
    assert(pfbody_arm_using() && pfbody_armed);
    /* take-1 (6): the seat, the slots' call site (and their near page), the kill guard and the body; take (7): the walking
     * update's call site; the death module's guard from its first pass. */
    assert(pslot_seat(2) && s->seated && s->controller == test_pslot_c2);
    if (!pslot_hook_installed) {
        assert(pslot_hook_install());
    }
    test_pfbody_hold_seen = 0;
    assert(pfbody_pass(6, 1) && pfbody_kill_installed && pfbody_mask == 2 && *(void **)(p2 + 0x70) == room &&
           !strcmp(pfbody_stage, "connected"));
    /* Connected held and with the stand-in camera: P_2 has no camera of its own and this client's cameras stayed (live df2:
     * every client's camera was P_2's from take-1, and slot 1's stand-up left its own camera's head controller dangling). */
    assert(test_pfbody_hold_seen == 1 && !*(int32_t *)(p2 + PFBODY_HOLD) && test_pfbody_cameras_kept() &&
           !p2[PFBODY_LIFECYCLE]);
    assert(pfslot_pass(7) && pfslot_hook_installed && pdeath_pass(7, controller) && pdeath_guard_installed);
    assert(event_order_scope_enter == pvehk_deliver_enter);
    assert(event_order_scope_leave == pvehk_deliver_leave);
    assert(event_order_scope_forward == pvehk_deliver_forward);
}
static void test_pdf_end(unsigned char *region, unsigned char *p2, test_pdf_saved *v) {
    void *agent = test_pslot_agent2;
    unsigned char *controller = test_pnat_controller;
    void **pvt = (void **)(region + VPS_PLAYER_VTABLE);
    memcpy(test_pdf_p1 + 0x70, &test_pdf_p1_parent, 8);
    if (pdeath_guard_installed) {
        pdeath_restore();
    }
    assert(!pdeath_guard_installed);
    pdeath_armed = 0;
    pdeath_failed = 0;
    pdeath_dead = 0;
    pdeath_why = "-";
    pdeath_suit = 0;
    pdeath_find = NULL;
    pdeath_map = NULL;
    pdeath_player = NULL;
    memset(pdeath_slots, 0, sizeof(pdeath_slots));
    pfslot_armed = 0;
    pfslot_failed = 0;
    pfslot_hook_installed = 0;
    pfslot_stage = "off";
    pfslot_why = "-";
    pfslot_hook_calls = pfslot_late = pfslot_getups_claimed = pfslot_dying_skips = 0;
    memset(pfslots, 0, sizeof(pfslots));
    pfslot_fn = v->fn;
    pfbody_armed = 0;
    pfbody_failed = 0;
    pfbody_parked = 0;
    pfbody_seated_since = 0;
    pfbody_mask = 0;
    pfbody_stage = "off";
    pfbody_why = "-";
    memset(pfbody_back, 0, sizeof(pfbody_back));
    pfbody_connects = pfbody_disconnects = pfbody_checks = pfbody_parks = pfbody_unparks = pfbody_returns = 0;
    pfbody_kill_off = pfbody_kill_spared = pfbody_kill_late = 0;
    pfbody_connect = NULL;
    pfbody_filter = NULL;
    pfoot_armed = 0;
    pfoot_failed = 0;
    pfoot_why = "-";
    pfoot_state = PFOOT_SEATED;
    pfoot_transition_tick = 0;
    test_pslot_p1_stood = 0;
    pfoot_walk_passes = v->walk_passes;
    pfoot_adopted = v->adopted;
    pfoot_kept_seated = v->kept_seated;
    pfoot_stage = v->foot_stage;
    test_pslot_ship_vt[PSLOT_IS_CLASS] = v->ship_is;
    test_pslot_ship_vt[PFBODY_KILL_SLOT] = v->ship_spare;
    test_pslot_ship_vt[PDEATH_KILL_SLOT] = v->ship_kill;
    pvt[PFBODY_KILL_SLOT] = v->player_spare;
    memcpy(test_pslot_room + 0x70, v->room_parent, 8);
    memcpy(test_pslot_ship2 + 0x70, v->ship_parent, 8);
    memset(region + PFSLOT_CONVERSATION, 0, 8);
    memset(region + PFOOT_BANK, 0, PFOOT_BANK_SIZE);
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(p2 + 0x200, 0, 8);
    memset(p2 + 0x70, 0, 8);
    memset(&pstk_build, 0, sizeof(pstk_build));
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = test_pnat_ship;
    pilot_slots[0].player = 1;
    pilot_slots[1].resolved = 1;
    pilot_slots[1].object = test_pslot_ship2;
    pilot_slots[1].player = 0;
    *(uint64_t *)(test_pslot_ship2 + 8) = 0;
    *(uint64_t *)(test_pnat_ship + 8) = 0;
    *(double *)(test_pnat_ship + PDEATH_HULL) = v->hull1;
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = v->hull2;
    test_pslot_ship2[PDEATH_LIFECYCLE] = 0;
    memcpy(test_pslot_ship2 + 0x200, &agent, 8);
    memset(test_pslot_c2, 0, sizeof(test_pslot_c2));
    pnat_controller = controller;
    pnat_ship = test_pnat_ship;
    pstk_flight = 0;
    pilot_start = v->start;
    pilot_stop = v->stop;
    stats.issued = v->issued;
    pstk_capturing = v->capturing;
    pstk_capture_slot = v->capture_slot;
    pfbody_held = 0;
    test_pfbody_cameras_back();
    test_pfbody_removed = 0;
    memset(p2 + PFBODY_HOLD, 0, 4);
    p2[PFBODY_LIFECYCLE] = 0;
}

/* The synthetic region lacks the pinned suit entry body. Install both calls with the usual site
 * helper so a missing restore cannot pass just because the guard skipped them. */
static void test_pdf_guard_restore(void) {
    const unsigned sites[] = {PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER_SITE_KEY};
    unsigned char saved[2][5], original[2][5], saved_patch[2][5];
    assert(!pvehk_enter_installed);
    memcpy(saved_patch, pvehk_enter_patched, sizeof(saved_patch));
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *site = X4B(pnat_base, sites[i]);
        memcpy(saved[i], site, 5);
        test_pdf_call(original[i], sites[i], PVEHK_ENTER);
        memcpy(site, original[i], 5);
        assert(pres_site_install(sites[i], PVEHK_ENTER, PVEHK_ENTER_STUB, (void *)pvehk_enter,
                                 pvehk_enter_patched[i]));
        assert(memcmp(site, original[i], 5));
    }
    pvehk_enter_installed = 1;
    pdeath_restore();
    assert(!pdeath_guard_installed);
    assert(event_order_scope_enter == NULL && event_order_scope_leave == NULL &&
           event_order_scope_forward == NULL);
    assert(pvehk_enter_installed == 0);
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *site = X4B(pnat_base, sites[i]);
        assert(!memcmp(site, original[i], 5));
        memcpy(site, saved[i], 5);
    }
    memcpy(pvehk_enter_patched, saved_patch, sizeof(saved_patch));
}

/* An empty slot mask isolates the pass window from the per-slot work. Only active ticks publish a stage. */
static void test_pdf_pass_window(void) {
    const uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    const unsigned mask = pstk_slot_mask;
    const char *stage = pdeath_stage, *why = pdeath_why;
    assert(pdeath_guard_installed && !pdeath_failed && !pdeath_dead && !strcmp(stage, "armed"));
    pstk_slot_mask = 0;
    assert(pdeath_pass(take + 1, NULL) && !strcmp(pdeath_stage, "armed"));
    assert(pdeath_pass(take + 2, NULL) && !strcmp(pdeath_stage, "live"));
    pdeath_stage = stage;
    assert(pdeath_pass(pilot_stop, NULL) && !strcmp(pdeath_stage, "live"));
    pdeath_stage = stage;
    assert(pdeath_pass(pilot_stop + 1, NULL) && !strcmp(pdeath_stage, "armed"));
    /* The guard is checked even outside the window. Mismatch its saved copy for one pass. */
    pdeath_guard_patched[0] ^= 1;
    const int accepted = pdeath_pass(pilot_stop + 1, NULL);
    pdeath_guard_patched[0] ^= 1;
    assert(!accepted && pdeath_failed);
    assert(!strcmp(pdeath_stage, "failed") && !strcmp(pdeath_why, "guard_lost"));
    pdeath_failed = 0;
    pdeath_why = why;
    pdeath_stage = stage;
    pstk_slot_mask = mask;
}

/* A player who still loaded when their ship was lost (pslot_enroll_late's mark): never seated, they come in as one whose
 * ship was just destroyed, with no suit and the new ship asked for in the same step; nobody else's slot is touched. */
static void test_pdf_lost_before_seat(void) {
    const uint64_t tick = pilot_start - PILOT_SUPPRESS_LEAD + 3, enroll = pilot_enroll[1];
    const unsigned mask = pstk_slot_mask, absent = pilot_absent, bodies = pfbody_mask;
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const int seated = pslots[2].seated, delay = pdeath_delay;
    const uint64_t cause = pdeath_cause_ships[1];
    const char *stage = pdeath_stage;
    assert(!pdeath_failed && !pdeath_dead && !pslot_absent_lost_mask);
    (void)pdeath_take_events();
    pfbody_mask = 0; /* never seated: no body in a room either; the block's own body comes back below */
    pstk_slot_mask = 2;
    pilot_absent = absent | 2u;
    pilot_enroll[1] = tick;
    pslots[2].seated = 0;
    pilot_slots[1].dead = 0;
    pdeath_delay = 20;
    pslot_absent_lost_mask = 2;
    /* before its step nothing; in it the death, once, and the new ship asked for at once */
    assert(pdeath_pass(tick - 1, NULL) && test_pdf_events(NULL) && pslot_absent_lost_mask == 2);
    assert(pdeath_pass(tick, NULL) && !pslot_absent_lost_mask && pdeath_dead == 2 && pilot_slots[1].dead &&
           !pslots[2].seated && !pdeath_slots[1].suit_tick && pdeath_slots[1].create_tick == tick &&
           pdeath_slots[1].seat_tick == tick + PDEATH_SEAT_LAG && pdeath_slots[1].state == PDEATH_CREATING);
    assert(test_pdf_events("die:2,respawn:2,create:2"));
    assert(pdeath_pass(tick + 1, NULL) && test_pdf_events(NULL) && pdeath_dead == 2);
    pilot_slots[1] = pilot;
    pdeath_slots[1] = death;
    pdeath_cause_ships[1] = cause;
    pdeath_dead = 0;
    pdeath_delay = delay;
    pslots[2].seated = seated;
    pilot_enroll[1] = enroll;
    pilot_absent = absent;
    pstk_slot_mask = mask;
    pdeath_stage = stage;
    pfbody_mask = bodies;
}

static unsigned char test_pdf_evac_room[0x100];
static int test_pdf_evac_calls;
static void *test_pdf_evac_player;
static unsigned char test_pdf_evac_args[4];
static void test_pdf_evac_run(void *pl, unsigned char a, unsigned char b, unsigned char c, unsigned char d) {
    ++test_pdf_evac_calls;
    test_pdf_evac_player = pl;
    test_pdf_evac_args[0] = a;
    test_pdf_evac_args[1] = b;
    test_pdf_evac_args[2] = c;
    test_pdf_evac_args[3] = d;
    void *dst = test_pdf_evac_room;
    memcpy((unsigned char *)pl + 0x70, &dst, 8);
}

static void test_pilot_death_foot_block(unsigned char *region, unsigned char *input, unsigned char *p1,
                                        unsigned char *p2) {
    test_pdf_saved v;
    pdeath_causes[1].count = 7;
    pdeath_cause_ships[1] = 9;
    pdeath_causes_noted = 3; /* an earlier session's notes: the arm clears them */
    test_pdf_begin(region, input, p1, p2, &v);
    test_pdf_pass_window();
    test_pdf_lost_before_seat();
    assert(!pdeath_causes[1].count && !pdeath_cause_ships[1] && !pdeath_causes_noted);
    void *agent = test_pslot_agent2, *room = test_pslot_room;
    unsigned char *controller = test_pnat_controller;
    pslot_slot *s = &pslots[2];
    pfslot_slot *f = &pfslots[2];
    pdeath_slot *d1 = &pdeath_slots[0], *d2 = &pdeath_slots[1];
    /* The kill guard as X4 reaches it: a thunk with X4's shape around the call (rax the vtable from [rcx], a 5-byte call to the
     * near page's stub, one byte after it that must be skipped, rsp 8 mod 16 at the stub as in KillRecursive). */
    unsigned char *thunk = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(thunk);
    {
        static const unsigned char head[] = {0x48, 0x83, 0xec, 0x08, 0x48, 0x8b, 0x01, 0x49, 0xbb},
                                   tail[] = {0x41, 0xff, 0xd3, 0xcc, 0x48, 0x83, 0xc4, 0x08, 0xc3};
        void *page_stub = pslot_page + PFBODY_KILL_STUB;
        memcpy(thunk, head, sizeof(head));
        memcpy(thunk + sizeof(head), &page_stub, 8);
        memcpy(thunk + sizeof(head) + 8, tail, sizeof(tail));
        FlushInstructionCache(GetCurrentProcess(), thunk, 64);
    }
    unsigned char (*asked)(void *) = (unsigned char (*)(void *))thunk;
    { /* Any unrelated component: X4's own answer, nothing else. */
        static unsigned char other[0x100];
        memcpy(other, p1, 8);
        test_pdf_spare_calls = 0;
        assert(asked(other) == 0 && test_pdf_spare_calls == 1 && pfbody_mask == 2);
        /* Slot 2's ship asked while no scope can open (here: a presentation scope): the body stays; reached itself, it is spared
         * (1, X4's own answer not asked); the next pass's death path takes it off (late). */
        InterlockedExchange(&pres_open, 1);
        assert(asked(test_pslot_ship2) == 0 && test_pdf_spare_calls == 2 && pfbody_mask == 2 &&
               !pfbody_kill_off);
        assert(asked(p2) == 1 && test_pdf_spare_calls == 2 && pfbody_kill_spared == 1);
        InterlockedExchange(&pres_open, 0);
        /* Where a scope can open: the body off the room in slot 2's scope first, then X4's answer for the ship. */
        test_pfbody_calls = 0;
        assert(asked(test_pslot_ship2) == 0 && test_pdf_spare_calls == 3 && !pfbody_mask &&
               pfbody_kill_off == 1 && test_pfbody_calls == 1 && !test_pfbody_target &&
               test_pfbody_singleton == p2 && *(void **)(p2 + 0x70) == room && test_pslot_singleton() == p1 &&
               !pstk_scope_slot);
        assert(asked(p2) == 0 && test_pdf_spare_calls == 4); /* no body in a room any more: X4's answer */
        assert(pfbody_kill_query(test_pslot_room) == 0 && pfbody_kill_query(NULL) == 0);
    }
    /* 20: slot 2 dies seated. KillRecursive went through (the room and ship dying: +0xd3), the body already off: the frame's
     * update skips the ship, the death pass retires the seat, the suit is due at +5. */
    test_pslot_ship2[PDEATH_LIFECYCLE] = 1;
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = 0.0;
    test_pslot_call_count = 0;
    pslot_update_slots(100.0);
    assert(!test_pslot_count('U'));
    assert(pdeath_pass(20, controller));
    assert(pilot_slots[1].dead && !s->seated);
    assert(pdeath_dead == 2);
    assert(pslot_is_retired(test_pslot_c2) && !*(void **)(p2 + 0x70));
    assert(d2->deaths == 1 && !d2->lost && !d2->losses);
    assert(!d2->no_stay);
    assert(d2->suit_tick == 25 && d2->create_tick == 40 && d2->seat_tick == 55);
    assert(test_pdf_events("die:2,suit:2") && pfbody_guard(20) && !pfbody_mask && pfbody_pass(20, 1));
    assert(pdeath_cause_ships[1] ==
           pilot_slots[1]
                   .runtime); /* the death lines: the ship it died with, for a KillEvent that comes later */
    /* 25: into its suit (MD's answer); no body for a dead slot, however long everyone sits. */
    test_pslot_ship2[PDEATH_LIFECYCLE] = 0;
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
    *(uint64_t *)(test_pslot_ship2 + 8) = 0x2003;
    test_pdeath_ids[2] = 0x2003;
    memcpy(test_pslot_ship2 + 0x200, &agent, 8);
    memset(s->retired, 0, sizeof(s->retired));
    assert(pdeath_suit_ship(2, 0x2003));
    {
        /* The stay (native_gate_pilot_death_stay: the suit rule + PDEATH_SUIT_STAY): the suit is slot 2's
         * own vehicle at once, alive where it died, out of a ship with no home; the respawn's ticks never
         * come for a living slot. Then the state the suit rule alone leaves, for the steps below. */
        const pilot_slot was = pilot_slots[1];
        const pdeath_slot kept = *d2;
        const unsigned dead = pdeath_dead;
        pdeath_suit |= PDEATH_SUIT_STAY;
        assert(pdeath_pass(25, controller) && s->seated && !pilot_slots[1].dead &&
               pilot_slots[1].runtime == d2->suit && !(pdeath_dead & 2u) && d2->state == PDEATH_ALIVE &&
               d2->out == 2 && !d2->home && !d2->in_suit && !d2->suit_tick && !d2->lost && d2->stays == 1 &&
               test_pdf_events("insuit:2,stay:2"));
        {
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) && strstr(row, " stay=1/0 "));
        }
        pdeath_suit &= ~PDEATH_SUIT_STAY;
        pilot_slots[1] = was;
        *d2 = kept;
        d2->suit_tick = 0;
        d2->in_suit = 1;
        pdeath_dead = dead;
        pdeath_stage = "dead";
    }
    assert(s->seated && d2->in_suit && pilot_slots[1].dead && !strcmp(pdeath_stage, "dead"));
    for (uint64_t t = 26; t <= 26 + PFBODY_SETTLE + 2; t++) {
        assert(pfbody_guard(t));
    }
    assert(!pfbody_mask && !pfbody_returns && !pfbody_seat_ok(2));
    /* Its GET_UP in the suit: the claim refuses a dead slot, its record is consumed and ignored. */
    {
        LONG64 getups = f->getups;
        test_pdf_frame(30, 1, PFOOT_GET_UP);
        assert(!pfslot_claim_ok(2) && pslot_replay(30) && f->getups == getups && !f->walking && !s->walking);
    }
    /* 31..32: slot 1 gets up while slot 2 waits in its suit: X4 stood it up (no PlayerController), slot 1 walking. X4 skips
     * d95180: slot 2 (in its suit) updates from the pass; the scope never reads slot 1's deleted controller. */
    pfoot_state = PFOOT_LEAVING;
    pfoot_leave_tick = 31;
    test_pslot_p1_stood = 1;
    assert(pdeath_pass(32, NULL) && !(pdeath_dead & 1u) && !d1->lost &&
           pfoot_check(32, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_WALKING &&
           !pnat_controller);
    {
        test_pslot_call_count = 0;
        pslot_update_tick = 30;
        LONG64 gone = pslot_canonical_gone;
        assert(pslot_check(32) && test_pslot_count('U') == 1 && test_pslot_calls[0].object == test_pslot_c2 &&
               test_pslot_calls[0].singleton == p2 && pslot_canonical_gone == gone &&
               test_pslot_singleton() == p1);
        assert(pfbody_guard(32) && !pfbody_mask);
    }
    /* 40, 55: slot 2 respawns while slot 1 walks: out of its suit (killed as X4 kills a player's old suit), into the new ship. */
    assert(pdeath_pass(40, NULL) && d2->state == PDEATH_CREATING && test_pdf_events("create:2") &&
           pdeath_ship(2, 0x2004));
    *(uint64_t *)(test_pslot_ship2 + 8) = 0x2004;
    test_pdeath_ids[1] = 0x2004;
    test_pslot_call_count = 0;
    assert(pdeath_pass(55, NULL) && !pdeath_dead && !pilot_slots[1].dead && s->seated && !d2->in_suit &&
           s->runtime == 0x2004 && d2->respawns == 1 && test_pdeath_kills == 1 &&
           test_pslot_count('X') == 1 && test_pslot_count('T') == 1 && *(void **)(p2 + 0x70) == room &&
           test_pdf_events("live:2"));
    memset(&pstk_build, 0, sizeof(pstk_build));
    /* Its body waits while slot 1 walks; slot 1 sits down (adopted) at 56; the body back PFBODY_SETTLE ticks later. */
    assert(pfbody_guard(55) && !pfbody_mask);
    test_pslot_p1_stood = 0;
    assert(pfoot_check(56, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
           pfoot_state == PFOOT_SEATED && pnat_controller == controller);
    for (uint64_t t = 57; t < 57 + PFBODY_SETTLE; t++) {
        assert(pfbody_guard(t) && !pfbody_mask);
    }
    test_pfbody_calls = 0;
    assert(pfbody_guard(57 + PFBODY_SETTLE) && pfbody_mask == 2 && pfbody_returns == 1 &&
           test_pfbody_target == room && *(void **)(p2 + 0x70) == room && pfbody_pass(90, 1));
    /* 90: die seated, respawned, now it gets up: the body parked before the replay, then X4's stand-up path in its scope. */
    test_pdf_frame(90, 1, PFOOT_GET_UP);
    assert(pfbody_guard(90) && !pfbody_mask && pfbody_parked);
    assert(pslot_replay(90));
    assert(f->walking && s->walking && s->seated && !s->controller && f->fpc == test_pfslot_fpc &&
           f->stood == 1 && f->placed == 1 && *(void **)(p2 + 0x70) == room && p2[PFOOT_PLAYER_FLAG] == 1);
    /* 95: its empty docked ship dies while it walks. This frame's walking update skips it (the frame is the dying room). */
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = 0.0;
    test_pslot_ship2[PDEATH_LIFECYCLE] = 1;
    {
        void (*hooked)(void *) = (void (*)(void *))(region + PFSLOT_CALL_SITE + 5 +
                                                    *(int32_t *)(region + PFSLOT_CALL_SITE + 1));
        LONG64 updates = f->updates;
        test_pfslot_updates = 0;
        hooked(test_pfslot_fpc1);
        assert(test_pfslot_updates == 1 && f->updates == updates && pfslot_dying_skips == 1);
        assert(asked(test_pslot_ship2) == 0 && !pfbody_mask);
    } /* the guard: no body in a room while anyone walks */
    /* The pass: not aboard, so no death: lost, no suit, the walk ended (seat flag 1, first person off, its bank cleared),
     * the seat's pointers back, stranded (records ignored) until the respawn at +20. */
    f->bank[0x3d] = 1;
    assert(pdeath_pass(95, controller));
    assert(test_pdf_events("lost:2"));
    assert(d2->lost);
    assert(d2->losses == 1);
    assert(d2->deaths == 1);
    assert(!d2->suit_tick);
    assert(!d2->in_suit);
    assert(pilot_slots[1].dead);
    assert(pdeath_dead == 2);
    assert(d2->create_tick == 115);
    assert(d2->seat_tick == 130);
    assert(pdeath_cause_ships[1] == 0x2004); /* lost: the ship it lost */
    assert(!f->walking);
    assert(f->lost == 1);
    assert(!s->walking);
    assert(!s->seated);
    assert(s->released);
    assert(!*(void **)(p2 + 0x70));
    assert(test_pfslot_fpc[PFSLOT_FPC_SEAT] == 1);
    assert(!p2[PFOOT_PLAYER_FLAG]);
    assert(!f->bank[0x3d]);
    assert(!pfslot_own_walking());
    assert(pfoot_own_seated());
    assert(pfslot_pass(96));
    assert(!pfslot_failed);
    assert(pfbody_guard(96));
    assert(pfbody_pass(96, 1));
    {
        char row[1024];
        assert(pdeath_status(row, sizeof(row)) && strstr(row, " d2=1/1/1/95/lost") &&
               strstr(row, " losses=1"));
    }
    {
        char row[1024];
        assert(pfslot_status(row, sizeof(row)) && strstr(row, " dying_skips=1") &&
               strstr(row, " fs2=0/1/0/1/0/0/0/1/0/1"));
    }
    {
        LONG64 getups = f->getups;
        test_pdf_frame(100, 1, PFOOT_GET_UP);
        assert(pslot_replay(100) && f->getups == getups && !pfslot_claim_ok(2));
    }
    /* 115, 130: the respawn seats it in a new ship (the stranded mark gone), and it gets up again from the FPC it kept. */
    assert(pdeath_pass(115, controller) && test_pdf_events("create:2") && pdeath_ship(2, 0x2005));
    *(uint64_t *)(test_pslot_ship2 + 8) = 0x2005;
    test_pdeath_ids[1] = 0x2005;
    *(double *)(test_pslot_ship2 + PDEATH_HULL) = 100.0;
    test_pslot_ship2[PDEATH_LIFECYCLE] = 0;
    assert(pdeath_pass(130, controller));
    assert(!pdeath_dead);
    assert(!d2->lost);
    assert(d2->respawns == 2);
    assert(s->seated);
    assert(s->controller == test_pslot_c2);
    assert(test_pdf_events("live:2"));
    memset(&pstk_build, 0, sizeof(pstk_build));
    test_pdf_frame(140, 1, PFOOT_GET_UP);
    assert(pslot_replay(140));
    assert(f->walking);
    assert(f->stood == 2);
    assert(f->fpc == test_pfslot_fpc);
    assert(test_pfslot_fpc[PFSLOT_FPC_SEAT] == 0);
    /* 141..146: walking, slot 2 leaves through its ship's airlock: asked at the apply (out), MD's suit, and LAG ticks later
     * the walk ends, the seat's pointers go back and it sits in the suit, alive, its runtime ID the suit's. */
    {
        const unsigned kills = test_pdeath_kills;
        void *const parent_was = *(void **)(test_pslot_ship2 + 0x70);
        /* A death can schedule a replacement suit. A pending walk request ends on ship loss. */
        {
            const pdeath_slot original = *d2;
            const int was_dead = pilot_slots[1].dead;
            d2->out = 1;
            d2->suit_tick = 146;
            d2->suit = 17;
            d2->home = 18;
            d2->dock_tick = 140;
            d2->ask = d2->ranged = d2->arrive = 1;
            d2->arrive_room = test_pdf_room;
            d2->lost = 0;
            pilot_slots[1].dead = 1;
            assert(pvehk_pass(2, 141));
            assert(!d2->out);
            assert(!d2->home);
            assert(!d2->dock_tick);
            assert(!d2->ask);
            assert(!d2->ranged);
            assert(!d2->arrive);
            assert(!d2->arrive_room);
            assert(d2->suit_tick == 146);
            assert(d2->suit == 17);
            pilot_slots[1].dead = was_dead;
            d2->out = 1;
            d2->lost = 1;
            assert(pvehk_pass(2, 141));
            assert(!d2->out);
            assert(!d2->suit_tick);
            assert(!d2->suit);
            *d2 = original;
        }
        assert(pvehk_may(2));
        assert(pvehk_ask(2, 141));
        assert(!pvehk_ask(2, 141));
        assert(d2->out == 1);
        assert(d2->suit_tick == 141 + PDEATH_SUIT_LAG);
        assert(test_pdf_events("out:2"));
        /* It stands aboard another ship than its own: that is the one it leaves, for the suit's place and start and for
         * the highway's hand-over. */
        {
            static __attribute__((aligned(16))) unsigned char other[0x90], other_room[0x90];
            unsigned char *const place = s->walk_room;
            test_pdf_vt[0x11e8 / 8] = (void *)test_pdf_isa;
            test_pdf_component(other, test_pdf_vt, 0x2007, NULL, 1);
            test_pdf_component(other_room, test_pdf_vt, 0x2008, other, 0);
            s->walk_room = other_room;
            assert(pvehk_leaves(2) == other);
            s->walk_room = place;
            assert(pvehk_leaves(2) == s->ship);
        }
        /* The ship it is a guest in is shot down: X4 asks for the ship first, its mark of the end still 0,
         * then for its rooms: noted with that ship's ID, no tick due; the next pass asks for the suit there.
         * In its own ship: nothing. Dead: the death's way. The room alone, the ship living on: home, no suit. */
        {
            static __attribute__((aligned(16))) unsigned char wreck[PDEATH_LIFECYCLE + 1u], wreck_room[144];
            unsigned char *const place = s->walk_room;
            void *parent, *under;
            memcpy(&parent, s->player + X4_OFF_COMPONENT_PARENT, 8);
            unsigned char *const own = s->ship;
            const pdeath_slot asked = *d2;
            const int was_dead = pilot_slots[1].dead;
            test_pdf_component(wreck, test_pdf_vt, 8215, NULL, 1);
            test_pdf_component(wreck_room, test_pdf_vt, 8216, wreck, 0);
            s->walk_room = wreck_room;
            assert(!pfbody_kill_query(wreck)); /* on its way through the airlock already */
            assert(!memcmp(d2, &asked, sizeof(asked)));
            d2->out = 0;
            d2->suit_tick = 0;
            s->ship = wreck;
            assert(!pfbody_kill_query(wreck));
            s->ship = own;
            pilot_slots[1].dead = 1;
            assert(!pfbody_kill_query(wreck));
            pilot_slots[1].dead = was_dead;
            pvehk_thrown_out(1, wreck);
            assert(!pfbody_kill_query(wreck_room) && !s->walk_room);
            s->walk_room = wreck_room;
            assert(!d2->out && !d2->ask && !pdeath_slots[0].out);
            assert(!pfbody_kill_query(wreck) && s->walk_room == wreck_room);
            assert(!pfbody_kill_query(wreck_room) && !s->walk_room);
            memcpy(&under, s->player + X4_OFF_COMPONENT_PARENT, 8);
            assert(under == s->room);
            assert(d2->out == 1 && d2->ask == 1 && d2->home == 8215 && !d2->suit);
            assert(d2->suit_tick == UINT64_MAX);
            assert(!pvehk_home(2)); /* the wreck is no way home */
            assert(pvehk_pass(2, 141));
            assert(test_pdf_events("thrown:2"));
            assert(d2->out == 1 && d2->ask == 2 && d2->suit_tick == 141 + PDEATH_SUIT_LAG);
            assert(pvehk_pass(2, 142) && d2->out == 1);
            assert(pvehk_pass(2, 141 + PDEATH_SUIT_LAG)); /* MD gave none */
            assert(test_pdf_events("noout:2"));
            assert(!d2->out && !d2->ask && !d2->home && !d2->suit_tick);
            s->walk_room = wreck_room;
            assert(!pfbody_kill_query(wreck) && d2->ask == 1);
            pilot_slots[1].dead = 1;
            assert(pvehk_pass(2, 141));
            assert(!d2->out && !d2->ask && !d2->home && !d2->suit_tick);
            pilot_slots[1].dead = was_dead;
            s->walk_room = place;
            memcpy(s->player + X4_OFF_COMPONENT_PARENT, &parent, 8);
            *d2 = asked;
        }
        assert(pdeath_pass(142, controller));
        assert(d2->out == 1);
        assert(f->walking);
        assert(test_pdf_events(NULL));
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2006;
        test_pdeath_ids[2] = 0x2006;
        assert(pdeath_suit_ship(2, 0x2006));
        assert(pdeath_pass(141 + PDEATH_SUIT_LAG, controller));
        assert(d2->out == 2);
        assert(d2->home == 0x2005);
        assert(!f->walking);
        assert(!s->walking);
        assert(s->seated);
        assert(s->controller == test_pslot_c2);
        assert(s->runtime == 0x2006);
        assert(!pilot_slots[1].dead);
        assert(!pdeath_dead);
        assert(!d2->lost);
        assert(test_pdf_events("suited:2"));
        {
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) && strstr(row, "/out2") && strstr(row, " airlock=1/0"));
        }
        /* 147: flying its suit, not at home: nothing; its GET_UP is consumed and void, its dock keys are X4's own (not
         * consumed, the tick noted, counted), whatever the range. 148: the suit under its home ship: out of the suit (killed as X4 kills its
         * player's old suit), seated in the ship it left. */
        *(void **)(test_pslot_ship2 + 0x70) = NULL;
        assert(pdeath_pass(147, controller) && d2->out == 2 && test_pdf_events(NULL));
        assert(pvehk_suited(2));
        assert(pvehk_home(2) == 0x2005);
        assert(!pvehk_home(1));
        assert(!pvehk_home_key(2, 0x7b));
        assert(!pvehk_home_key(1, PFOOT_GET_UP));
        {
            assert(pvehk_range(2, -12.5) && !d2->ranged && d2->range == -12.5);
            assert(!pvehk_range(2, NAN));
            assert(!pvehk_range(2, INFINITY));
            assert(d2->range == -12.5);
            assert(!d2->ranged);
            assert(pvehk_range(2, 0.0) && d2->ranged && d2->range == 0.0);
            LONG64 getups = f->getups;
            test_pdf_frame(147, 1, PFOOT_GET_UP);
            assert(pslot_replay(147));
            assert(f->getups == getups);
            assert(!d2->ask);
            assert(pdeath_pass(147, controller));
            assert(d2->out == 2);
            assert(test_pdf_events(NULL));
            stats.issued = 147;
            assert(!pvehk_home_key(2, 0xaf));
            assert(!d2->ask);
            assert(d2->dock_tick == 147);
            assert(pdeath_pass(147, controller));
            assert(d2->out == 2);
            assert(test_pdf_events(NULL));
            assert(pvehk_range(2, 2500.0));
            assert(!pvehk_home_key(2, 0xaf));
            assert(pdeath_pass(147, controller));
            assert(d2->out == 2);
            assert(test_pdf_events(NULL));
            assert(pvehk_range(2, 10.0));
            assert(!pvehk_home_key(2, 0xd3));
            assert(pdeath_pass(147, controller));
            assert(d2->out == 2);
            assert(test_pdf_events(NULL)); /* no teleport by range */
            /* The last eligible dock tick performs a lookup. Neither refusal consumes the room. */
            const unsigned lookups = *test_pdeath_find_count();
            const uint64_t deadline = d2->dock_tick + PVEHK_DOCK_WINDOW;
            d2->arrive = 1;
            d2->arrive_room = test_pdf_room;
            assert(!pvehk_taken(2, deadline) && *test_pdeath_find_count() == lookups + 1);
            assert(!pvehk_taken(2, deadline + 1) && *test_pdeath_find_count() == lookups + 1);
            assert(d2->arrive && d2->arrive_room == test_pdf_room && d2->out == 2);
            d2->arrive = 0;
            d2->arrive_room = NULL;
            assert(!pvehk_taken(2, 147) &&
                   !pvehk_taken_in); /* P_2 is not in the ship it left (here: the same test object as its suit) */
            memset(&pstk_build, 0, sizeof(pstk_build));
        }
        *(void **)(test_pslot_ship2 + 0x70) = test_pslot_ship2;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2005;
        /* Its body sat in the suit's cockpit room (a suit has one; connected once everyone sits): off the room before the
         * suit is killed, or X4's kill of the suit walks into P_2 (live 12 Nov: both clients never left that tick). */
        {
            const LONG64 late = pfbody_kill_late, offs = pfbody_disconnects;
            const unsigned removed = test_pfbody_removed;
            pfbody_mask |= 2u;
            test_pfbody_calls = 0;
            assert(pdeath_pass(148, controller));
            assert(!d2->out);
            assert(!d2->home);
            assert(s->seated);
            assert(s->runtime == 0x2005);
            assert(test_pdeath_kills == kills + 1);
            assert(!pilot_slots[1].dead);
            assert(test_pdf_events("home:2"));
            assert(!(pfbody_mask & 2u));
            assert(test_pfbody_calls == 1);
            assert(!test_pfbody_target);
            assert(pfbody_kill_late == late + 1);
            assert(pfbody_disconnects == offs + 1);
            assert(test_pfbody_removed == removed);
            assert(!test_pslot_p2[PFBODY_LIFECYCLE]);
            InterlockedExchange64(&pfbody_kill_late, late);
            InterlockedExchange64(&pfbody_disconnects, offs);
        }
        {
            char row[4096];
            assert(pdeath_status(row, sizeof(row)));
            assert(!strstr(row, "/out"));
            assert(strstr(row, " airlock=1/1/3"));
            assert(!pvehk_suited(2));
            assert(!pvehk_range(2, 10.0));
        }
        *(void **)(test_pslot_ship2 + 0x70) = parent_was;
        test_pdeath_ids[2] = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        /* again; a key within range is no way home any more (the suit not docked anywhere: still out), the docked suit is */
        test_pdf_frame(149, 1, PFOOT_GET_UP);
        assert(pslot_replay(149) && f->walking);
        /* walking, its dock keys are X4's own player's on foot (players/slots/pilot_teleport.h; not armed here: nothing), never
         * the airlock any more; GET_UP is not one; the way out is the transporter menu's spacesuit (here: asked directly) */
        assert(!pvehk_home_key(2, PFOOT_GET_UP) && !pvehk_home_key(2, 0x7b) && !d2->out);
        test_pdf_frame(149, 1, 0xd3);
        assert(pslot_replay(149));
        assert(!d2->out);
        assert(f->walking);
        assert(test_pdf_events(NULL));
        assert(pvehk_home_key(2, 0xaf) && !d2->out && test_pdf_events(NULL));
        assert(pvehk_ask(2, 149));
        assert(d2->out == 1);
        assert(d2->suit_tick == 149 + PDEATH_SUIT_LAG);
        assert(f->walking);
        assert(test_pdf_events("out:2"));
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2007;
        test_pdeath_ids[2] = 0x2007;
        /* this suit gets the weapons slot 1's player keeps for a suit (P_2 keeps none): two primary groups (one macro finds
         * no place), no secondary; the active primary group 1, no active secondary */
        {
            static void *g0[2] = {(void *)0x1111, (void *)0x3333}, *g1[1] = {(void *)0x2222};
            static void **table[2][3];
            unsigned char saved[0x38], macro_was[8];
            void *t = table, *te = table + 2, *one = (void *)1;
            const int active = 1, none = -1;
            const unsigned two = 2, single = 1;
            const pvehk_functions fn_was = pvehk_fn;
            const uint64_t weapons = pvehk_weapons;
            memcpy(saved, p1 + PVEHK_WEAPONS_PRIMARY, sizeof(saved));
            memcpy(macro_was, test_pslot_ship2 + 0x60, 8);
            table[0][0] = g0;
            table[0][1] = g0 + 2;
            table[1][0] = g1;
            table[1][1] = g1 + 1;
            memset(p1 + PVEHK_WEAPONS_PRIMARY, 0, sizeof(saved));
            memcpy(p1 + PVEHK_WEAPONS_PRIMARY, &t, 8);
            memcpy(p1 + PVEHK_WEAPONS_PRIMARY + 8, &te, 8);
            memcpy(p1 + PVEHK_ACTIVE_PRIMARY, &active, 4);
            memcpy(p1 + PVEHK_ACTIVE_SECONDARY, &none, 4);
            memcpy(test_pslot_ship2 + 0x60, &one, 8);
            memcpy(test_pdf_macro_block + 0x10b8, &two, 4);
            memcpy(test_pdf_macro_block + 0x10bc, &single, 4);
            pvehk_fn = (pvehk_functions){test_pdf_install, test_pdf_group, test_pdf_activate,
                                         test_pdf_macro_data, test_pdf_description_end};
            test_pdf_installs = test_pdf_ended = 0;
            memset(test_pdf_grouped, 0, sizeof(test_pdf_grouped));
            memset(test_pdf_activated, 0, sizeof(test_pdf_activated));
            assert(pdeath_suit_ship(2, 0x2007));
            assert(pdeath_pass(149 + PDEATH_SUIT_LAG, controller));
            assert(d2->out == 2);
            assert(d2->home == 0x2005);
            assert(test_pdf_events("suited:2"));
            /* a suit has no room: P_2 gets its place for MD from the ship at the seat; the seat's end takes it off */
            {
                const LONG64 marks = pfbody_marks;
                const pfbody_mark_fn mark_was = pfbody_mark;
                void (*const unplace_was)(unsigned char *) = pslot_unplace;
                const int roomless = s->roomless;
                const unsigned char in_was = test_pslot_ship2[PFBODY_PLACED], p_was = p2[PFBODY_PLACED];
                pfbody_mark = test_pfbody_mark;
                pslot_unplace = pfbody_unplace;
                p2[PFBODY_PLACED] = 0;
                /* a seat with a room too, from the tick of the seat (its body comes later); once */
                s->roomless = 0;
                test_pslot_ship2[PFBODY_PLACED] = 1;
                pfbody_place_seat(2);
                assert(p2[PFBODY_PLACED] == 1 && pfbody_marks == marks + 1);
                pfbody_place_seat(2);
                assert(pfbody_marks == marks + 1);
                p2[PFBODY_PLACED] = 0;
                InterlockedExchange64(&pfbody_marks, marks);
                s->roomless = 1;
                test_pslot_ship2[PFBODY_PLACED] = 0;
                pfbody_place_seat(2);
                assert(!p2[PFBODY_PLACED] && pfbody_marks == marks);
                test_pslot_ship2[PFBODY_PLACED] = 1;
                pfbody_place_seat(2);
                pfbody_place_seat(1);
                assert(p2[PFBODY_PLACED] == 1 && pfbody_marks == marks + 1);
                pfbody_unplace(p2);
                assert(!p2[PFBODY_PLACED]);
                s->roomless = roomless;
                test_pslot_ship2[PFBODY_PLACED] = in_was;
                p2[PFBODY_PLACED] = p_was;
                pfbody_mark = mark_was;
                pslot_unplace = unplace_was;
                InterlockedExchange64(&pfbody_marks, marks);
                InterlockedDecrement64(&pfbody_unmarks);
            }
            assert(test_pdf_installs == 3);
            assert(test_pdf_ended == 3);
            assert(test_pdf_grouped[1] == 18);
            assert(!test_pdf_grouped[0]);
            assert(test_pdf_activated[1] == 2);
            assert(!test_pdf_activated[0]);
            assert(pvehk_weapons == weapons + 2);
            assert(!pvehk_equip_faults);
            pvehk_fn = fn_was;
            memcpy(p1 + PVEHK_WEAPONS_PRIMARY, saved, sizeof(saved));
            memcpy(test_pslot_ship2 + 0x60, macro_was, 8);
        }
        *(void **)(test_pslot_ship2 + 0x70) = NULL;
        *(uint64_t *)(test_pslot_ship2 + 8) = 0x2005;
        assert(pvehk_range(2, 120.0));
        assert(pvehk_home_key(2, PFOOT_GET_UP));
        assert(!d2->dock_tick);
        assert(!pvehk_home_key(2, 0xd3));
        assert(d2->dock_tick);
        assert(pdeath_pass(149 + PDEATH_SUIT_LAG + 1, controller));
        assert(d2->out == 2);
        assert(test_pdf_events(NULL));
        /* Without the board's way (players/slots/pilot_teleport.h not armed here): X4's own entry (0x710390) of the slot's player
         * is noted, never run; of any other player it is X4's. A noted arrival naming no room is home only where the suit is
         * docked under the ship it left (a crash: an arrival at an NPC capital ship sat the slot in its own fighter
         * stored there, stop 161); a room of the ship it left is home. */
        {
            const pvehk_enter_fn was = pvehk_enter_original;
            const LONG64 enters = pvehk_enters;
            test_pdf_entered = 0;
            {
                const int poll = pvehk_poll_on;
                unsigned char *const base_before = pnat_base;
                pnat_base = NULL;
                pvehk_poll_on = 1;
                pvehk_poll_pins();
                assert(!pvehk_poll_on);
                pvehk_poll_on = poll;
                pnat_base = base_before;
                assert(!pvehk_home_ship(1) && !pvehk_home_ship(PILOT_SLOTS + 1));
            }
            pvehk_enter_original = test_pdf_enter;
            pvehk_enter(test_pnat_ship, NULL, NULL, NULL, 0);
            assert(test_pdf_entered == 1 && !d2->arrive && pvehk_enters == enters);
            pvehk_enter(pslots[2].player, NULL, NULL, NULL, 0);
            assert(test_pdf_entered == 1 && d2->arrive == 1 && pvehk_enters == enters + 1);
            {
                const unsigned out = d2->out;
                d2->out = 0;
                d2->arrive = 0;
                pvehk_enter(pslots[2].player, NULL, NULL, NULL, 0);
                assert(!d2->arrive && test_pdf_entered == 1 && pvehk_enters == enters + 2);
                d2->arrive = 1;
                d2->out = out;
                InterlockedExchange64(&pvehk_enters, enters + 1);
            }
            pvehk_enter_original = was;
        }
        assert(pdeath_pass(149 + PDEATH_SUIT_LAG + 2, controller));
        assert(d2->out == 2);
        assert(!d2->arrive);
        assert(test_pdf_events(NULL)); /* the suit elsewhere */
        *(void **)(test_pslot_ship2 + 0x70) =
                test_pslot_ship2; /* the suit docked under the ship it left (the same test object) */
        assert(pdeath_pass(149 + PDEATH_SUIT_LAG + 3, controller));
        assert(!d2->out);
        assert(!d2->dock_tick);
        assert(!d2->arrive);
        assert(s->seated);
        assert(s->runtime == 0x2005);
        assert(test_pdeath_kills == kills + 2);
        assert(test_pdf_events("home:2"));
        *(void **)(test_pslot_ship2 + 0x70) = NULL;
        {
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) && strstr(row, " enter=") && strstr(row, " fade="));
        }
        /* the fade of an exit or an entry: shown where the action runs for this client's own slot (outside a scope:
         * slot 1), left out elsewhere with the same answer */
        {
            const pvehk_fade_fn was = pvehk_fade_original;
            const unsigned own = pstk_capture_slot, scope = pstk_scope_slot;
            const LONG64 shown = pvehk_fades_shown, kept = pvehk_fades_kept;
            test_pdf_faded = 0;
            /* Until the test overrides the caller, both hooks must use the real call site. */
            assert(pvehk_fade_site_test == -1 && pvehk_menu_site_test == -1);
            pvehk_fade_original = test_pdf_fade;
            pvehk_fade_site_test = 1;
            pstk_capture_slot = 1;
            pstk_scope_slot = 0;
            assert(pvehk_fade(1, 1, 0, 0, 0, 0, 1, 0, 1) == &test_pdf_faded &&
                   test_pdf_faded == 1); /* slot 1's, on client 1 */
            pstk_capture_slot = 2;
            assert(pvehk_fade(1, 1, 0, 0, 0, 0, 1, 0, 1) == (pnat_base + PVEHK_FADE_STATE) &&
                   test_pdf_faded == 1); /* slot 1's, on client 2 */
            pstk_scope_slot = 2;
            assert(pvehk_fade(1, 1, 0, 0, 0, 0, 1, 0, 1) == &test_pdf_faded &&
                   test_pdf_faded == 2); /* slot 2's, on client 2 */
            pstk_capture_slot = 1;
            assert(pvehk_fade(1, 1, 0, 0, 0, 0, 1, 0, 1) == (pnat_base + PVEHK_FADE_STATE) &&
                   test_pdf_faded == 2); /* slot 2's, on client 1 */
            assert(pvehk_fades_shown == shown + 2 && pvehk_fades_kept == kept + 2);
            /* another caller (the UI's FadeScreen, the game's own): X4's, whoever is running, uncounted */
            pvehk_fade_site_test = 0;
            pstk_capture_slot = 2;
            pstk_scope_slot = 0;
            assert(pvehk_fade(1.25, -2.5, 3.75, 4.5, 5, 6, 7, 8, 9000000001ull) == &test_pdf_faded);
            assert(test_pdf_faded == 3);
            assert(pvehk_fades_shown == shown + 2);
            assert(pvehk_fades_kept == kept + 2);
            pvehk_fade_site_test = -1;
            pvehk_fade_original = was;
            /* A changed entry must keep its flag. Only the matching five bytes can be restored. */
            {
                unsigned char *const site = X4B(pnat_base, PVEHK_FADE);
                const int installed = pvehk_fade_installed;
                unsigned char saved[9], patch[5];
                memcpy(saved, site, sizeof(saved));
                memcpy(patch, pvehk_fade_patched, sizeof(patch));
                memset(site, 204, sizeof(saved));
                memset(pvehk_fade_patched, 165, sizeof(patch));
                pvehk_fade_installed = 1;
                pvehk_fade_restore();
                assert(pvehk_fade_installed && site[0] == 204);
                memcpy(site, pvehk_fade_patched, sizeof(patch));
                pvehk_fade_restore();
                assert(!pvehk_fade_installed && !memcmp(site, pvehk_fade_head, 5) && site[5] == 204);
                memcpy(site, saved, sizeof(saved));
                memcpy(pvehk_fade_patched, patch, sizeof(patch));
                pvehk_fade_installed = installed;
            }
            pstk_capture_slot = own;
            pstk_scope_slot = scope;
        }
        /* a flying slot's reference frame (pvehk_zone): slot 2's controller outside its scope reads slot 2's own environment
         * zone for the call and X4's is back after it; a zone that is none (slot 2's, or X4's own player's on foot for any
         * other controller): no call, where X4's routine faults; inside slot 2's scope and for X4's own: as X4 has it */
        {
            pslot_slot *x = &pslots[2];
            void *const ctl = x->controller;
            const unsigned len = x->length, scope = pstk_scope_slot;
            unsigned at = 0, found = 0;
            static unsigned char fake[16];
            void *z1 = (void *)0x1111, *z2 = (void *)0x2222, *none = NULL, *was_live = NULL;
            unsigned char was_store[8];
            const pvehk_zone_fn was = pvehk_zone_original;
            const LONG64 own = pvehk_zone_own, nones = pvehk_zone_none;
            for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
                const vpl_region *r = &vpl_regions[i];
                if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
                    continue;
                }
                if (r->offset == PVEHK_ZONE_POINTER) {
                    found = 1;
                    break;
                }
                at += r->size;
            }
            assert(found && at + 8u <= sizeof(x->store));
            memcpy(&was_live, pnat_base + PVEHK_ZONE_POINTER, 8);
            memcpy(was_store, x->store + at, 8);
            if (x->length < at + 8u) {
                x->length = at + 8u;
            }
            x->controller = fake;
            pvehk_zone_original = test_pdf_zone_original;
            test_pdf_zone_calls = 0;
            pstk_scope_slot = 0;
            memcpy(pnat_base + PVEHK_ZONE_POINTER, &none, 8);
            memcpy(x->store + at, &z2, 8);
            {
                void *stored = z1;
                x->length = at + 7;
                assert(!pvehk_zone_stored(2, &stored) && stored == z1);
                x->length = at + 8;
                assert(pvehk_zone_stored(2, &stored) && stored == z2);
            }
            pvehk_zone(fake);
            assert(test_pdf_zone_calls == 1);
            assert(test_pdf_zone_live == z2);
            assert(!*(void **)(pnat_base + PVEHK_ZONE_POINTER));
            assert(pvehk_zone_own == own + 1);
            memcpy(x->store + at, &none, 8);
            pvehk_zone(fake);
            assert(test_pdf_zone_calls == 1 && pvehk_zone_none == nones + 1); /* slot 2's is none */
            pvehk_zone(fake + 8);
            assert(test_pdf_zone_calls == 1 && pvehk_zone_none == nones + 2); /* X4's own is none */
            memcpy(pnat_base + PVEHK_ZONE_POINTER, &z1, 8);
            pvehk_zone(fake + 8);
            assert(test_pdf_zone_calls == 2 && test_pdf_zone_live == z1); /* as X4 has it */
            pstk_scope_slot = 2;
            pvehk_zone(fake);
            assert(test_pdf_zone_calls == 3 && test_pdf_zone_live == z1 &&
                   pvehk_zone_own == own + 1); /* inside its scope */
            pstk_scope_slot = scope;
            x->controller = ctl;
            x->length = len;
            memcpy(x->store + at, was_store, 8);
            memcpy(pnat_base + PVEHK_ZONE_POINTER, &was_live, 8);
            pvehk_zone_original = was;
            InterlockedExchange64(&pvehk_zone_own, own);
            InterlockedExchange64(&pvehk_zone_none, nones);
        }
        /* MD's object and room events (pvehk_changed): after a seat change slot 2's player gets X4's two events, the old
         * and the new ship, the old and the new cockpit room; the same ship or room, or none before: no event of it */
        {
            static pslot_slot kept;
            static unsigned char ship[16], room[16], body[16];
            const uint64_t a = 0x111, b = 0x222;
            const LONG64 posted = pvehk_events_posted;
            kept = pslots[2];
            memcpy(ship + 8, &a, 8);
            memcpy(room + 8, &b, 8);
            pslots[2].seated = 1;
            pslots[2].ship = ship;
            pslots[2].room = room;
            pslots[2].player = body;
            pvehk_event_test = test_pdf_post;
            test_pdf_post_n = 0;
            {
                const unsigned char flag = pvehk_event_test_flag;
                uint64_t object = a, cockpit = b;
                unsigned cls = 0;
                pslots[2].seated = 0;
                pvehk_where(2, &object, &cockpit);
                assert(!object && !cockpit);
                pvehk_control_of(NULL, &object, &cls);
                assert(!object && cls == 121);
                pvehk_control(2, 1);
                pvehk_control_id(2, 1, 0, 7);
                pvehk_control_id(PILOT_SLOTS + 1, 1, a, 7);
                assert(!test_pdf_post_n);
                pslots[2].seated = 1;
                pvehk_event_now_flag(2, PVEHK_EVENT_TELEPORT, PVEHK_EVENT_TELEPORT_SIZE, a, b, 197, 2.5);
                assert(test_pdf_post_n == 1 && pvehk_event_test_flag == 197 &&
                       pvehk_events_posted == posted + 1);
                assert(test_pdf_posts[0].player == body && test_pdf_posts[0].was == a &&
                       test_pdf_posts[0].is == b);
                pvehk_event_test_flag = flag;
                test_pdf_post_n = 0;
            }
            pvehk_changed(2, 0x999, 0x888); /* the object, the room, then the teleport into the new room */
            assert(test_pdf_post_n == 3);
            assert(test_pdf_posts[0].player == body);
            assert(test_pdf_posts[0].vtable == PVEHK_EVENT_OBJECT);
            assert(test_pdf_posts[0].was == 0x999);
            assert(test_pdf_posts[0].is == a);
            assert(test_pdf_posts[1].vtable == PVEHK_EVENT_ROOM);
            assert(test_pdf_posts[1].was == 0x888);
            assert(test_pdf_posts[1].is == b);
            assert(test_pdf_posts[2].vtable == PVEHK_EVENT_TELEPORT);
            assert(test_pdf_posts[2].was == 0x888);
            assert(test_pdf_posts[2].is == b);
            pvehk_changed(2, a, b);
            assert(test_pdf_post_n == 3); /* where it was already */
            test_pdf_post_n = 0;
            pvehk_changed(2, 0, 0x888);
            assert(test_pdf_post_n == 2 && test_pdf_posts[0].vtable == PVEHK_EVENT_ROOM); /* no ship before */
            /* the controls: started and stopped with the ship's ID (its class is X4's to say; none in a test) */
            test_pdf_post_n = 0;
            pvehk_control(2, 1);
            pvehk_control(2, 0);
            pvehk_control_id(2, 0, 0x555, 7);
            pvehk_control(1, 1);
            assert(test_pdf_post_n == 3);
            assert(test_pdf_posts[0].vtable == PVEHK_EVENT_CONTROL_ON);
            assert(test_pdf_posts[0].was == a);
            assert(test_pdf_posts[1].vtable == PVEHK_EVENT_CONTROL_OFF);
            assert(test_pdf_posts[1].was == a);
            assert(test_pdf_posts[2].vtable == PVEHK_EVENT_CONTROL_OFF);
            assert(test_pdf_posts[2].was == 0x555);
            assert(test_pdf_posts[2].is == 7);
            /* a kill: by slot 2's ship it is told to slot 2's player; by any other object (player 1's ship, an NPC) not here */
            test_pdf_post_n = 0;
            assert(pvehk_killed(pslots[2].ship, 0x999, 3) == 2);
            assert(test_pdf_post_n == 1);
            assert(test_pdf_posts[0].vtable == PVEHK_EVENT_KILLED);
            assert(test_pdf_posts[0].was == 3);
            assert(test_pdf_posts[0].is == 0x999);
            assert(!pvehk_killed(pslots[1].ship, 0x999, 3));
            assert(!pvehk_killed((unsigned char *)&kept, 0x999, 3));
            assert(!pvehk_killed(pslots[2].ship, 0, 3));
            assert(test_pdf_post_n == 1);
            /* a repaired leak: from slot 2's ship or suit it is told to slot 2's player with the leak and its parent */
            test_pdf_post_n = 0;
            assert(pvehk_leak_repaired(pslots[2].ship, 0x777, 0x778) == 2);
            assert(test_pdf_post_n == 1);
            assert(test_pdf_posts[0].vtable == PVEHK_EVENT_LEAK);
            assert(test_pdf_posts[0].was == 0x777);
            assert(test_pdf_posts[0].is == 0x778);
            assert(!pvehk_leak_repaired(pslots[1].ship, 0x777, 0x778) &&
                   !pvehk_leak_repaired(pslots[2].ship, 0, 0x778) && test_pdf_post_n == 1);
            /* Each vtable selects its own payload width. Poison the words outside that width. */
            {
                unsigned char record[PVEHK_EVENT_SIZE] = {0};
                uint64_t first = 11, second = 22;
                memcpy(record + 24, &a, 8);
                memcpy(record + 32, &b, 8);
                assert(pvehk_did_read(NULL, &first, &second) == PVEHK_DID_SITES && !first && !second);
                assert(pvehk_did_read(record, &first, &second) == PVEHK_DID_SITES);
                for (unsigned i = 0; i < PVEHK_DID_SITES; i++) {
                    unsigned char *table = X4B(pnat_base, pvehk_did_sites[i].vtable);
                    memcpy(record, &table, 8);
                    first = second = 1;
                    assert(pvehk_did_read(record, &first, &second) == i);
                    assert(first == (i == PVEHK_DID_POWERUP ? 0 : a));
                    assert(second == (i == PVEHK_DID_POWERUP || i == PVEHK_DID_DEFUSED ? 0 : b));
                }
            }
            /* the other notices of the table, and the count each keeps */
            test_pdf_post_n = 0;
            assert(pvehk_did(PVEHK_DID_REPAIRED, pslots[2].ship, 0x111, 0x222) == 2);
            assert(pvehk_did(PVEHK_DID_DEFUSED, pslots[2].ship, 0x333, 0) == 2);
            assert(pvehk_did(PVEHK_DID_POWERUP, pslots[2].ship, 0, 0) == 2);
            assert(pvehk_did(PVEHK_DID_AMMO, pslots[2].ship, 0x444, 5) == 2);
            assert(test_pdf_post_n == 4);
            assert(test_pdf_posts[0].vtable == PVEHK_EVENT_REPAIRED);
            assert(test_pdf_posts[0].was == 0x111);
            assert(test_pdf_posts[0].is == 0x222);
            assert(test_pdf_posts[1].vtable == PVEHK_EVENT_DEFUSED);
            assert(test_pdf_posts[2].vtable == PVEHK_EVENT_POWERUP);
            assert(test_pdf_posts[3].vtable == PVEHK_EVENT_AMMO);
            assert(test_pdf_posts[3].is == 5);
            assert(!pvehk_did(PVEHK_DID_SITES, pslots[2].ship, 1, 1) &&
                   !pvehk_did(PVEHK_DID_AMMO, NULL, 1, 1) && test_pdf_post_n == 4);
            {
                int installed[PVEHK_DID_SITES];
                LONG64 seen[PVEHK_DID_SITES];
                char counts[64] = "untouched";
                for (unsigned i = 0; i < PVEHK_DID_SITES; i++) {
                    pvehk_did_site *site = &pvehk_did_sites[i];
                    installed[i] = site->installed;
                    site->installed = i % 2 ? 7 : 0;
                    seen[i] = InterlockedExchange64(&site->seen, i + 10);
                    InterlockedExchange64(&site->told, i + 1);
                }
                assert(pvehk_did_installed() == 3 && pvehk_did_told() == 21);
                assert(!pvehk_did_seen(counts, 0) && !strcmp(counts, "untouched"));
                assert(pvehk_did_seen(counts, 2) == 2 && !strcmp(counts, "1"));
                assert(pvehk_did_seen(counts, 4) == 5 && !strcmp(counts, "10:"));
                assert(pvehk_did_seen(counts, sizeof(counts)) == 17 && !strcmp(counts, "10:11:12:13:14:15"));
                for (unsigned i = 0; i < PVEHK_DID_SITES; i++) {
                    pvehk_did_sites[i].installed = installed[i];
                    InterlockedExchange64(&pvehk_did_sites[i].seen, seen[i]);
                    InterlockedExchange64(&pvehk_did_sites[i].told, 0);
                }
            }
            /* the scan routine's scope: slot 2's seated player only, and never inside an open scope */
            assert(pvehk_scan_slot(pslots[2].player) == 2);
            assert(!pvehk_scan_slot(pslots[1].player));
            assert(!pvehk_scan_slot(NULL));
            assert(!pvehk_scan_slot((unsigned char *)&kept));
            {
                const unsigned open = pstk_scope_slot;
                const unsigned char calls = body[0];
                const LONG64 plain = pvehk_scans_plain, scoped = pvehk_scans_scoped;
                void (*const original)(void *, unsigned char) = pvehk_scan_test;
                pvehk_scan_test = test_pdf_scan;
                pstk_scope_slot = 2;
                assert(!pvehk_scan_slot(pslots[2].player));
                pvehk_scan(body, 167);
                assert(pstk_scope_slot == 2 && body[0] == calls + 1 && pvehk_scans_plain == plain);
                pstk_scope_slot = 0;
                pslots[2].length = 0;
                pvehk_scan(body, 195);
                assert(!pstk_scope_slot && body[0] == calls + 2 && pvehk_scans_plain == plain + 1);
                pslots[2].seated = 0;
                pvehk_scan(body, 195);
                assert(body[0] == calls + 3 && pvehk_scans_plain == plain + 1 && !pvehk_scanner);
                assert(pvehk_scans_scoped == scoped);
                body[0] = calls;
                pvehk_scan_test = original;
                InterlockedExchange64(&pvehk_scans_plain, plain);
                pstk_scope_slot = open;
            }
            pslots[2] = kept;
            pvehk_event_test = NULL;
            InterlockedExchange64(&pvehk_events_posted, posted);
        }
        *(void **)(test_pslot_ship2 + 0x70) = parent_was;
        test_pdeath_ids[2] = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        /* an asked exit whose suit never came: nothing happens */
        test_pdf_frame(159, 1, PFOOT_GET_UP);
        assert(pslot_replay(159) && f->walking);
        assert(pvehk_ask(2, 160));
        assert(test_pdf_events("out:2"));
        assert(pdeath_pass(160 + PDEATH_SUIT_LAG, controller));
        assert(!d2->out);
        assert(f->walking);
        assert(test_pdf_events("noout:2"));
        /* Out through the airlock again, and into another ship from the suit (one just claimed with the suit's repair
         * laser): X4's own entry names a room there. A room in no ship it may go into: still in its suit, counted. In the
         * claimed ship (ID 0x2009; the test's one ship object plays it, as it plays the suit and the ship left): the suit
         * killed, seated there, the slot's runtime its ID, event aboard, nobody home any more. */
        test_pvehk_aboard_slots();
        test_pvehk_launch_slots();
        test_pvehk_exit_slots();
        {
            const unsigned kills2 = test_pdeath_kills;
            const LONG64 aboards = pvehk_aboards, elsewhere = pvehk_enters_else;
            const uint64_t homes = pvehk_homes;
            unsigned char *(*const aboard_was)(unsigned, unsigned char *) = pvehk_aboard_test;
            char want[96];
            assert(pvehk_ask(2, 166));
            assert(d2->out == 1);
            assert(d2->suit_tick == 166 + PDEATH_SUIT_LAG);
            assert(test_pdf_events("out:2")); /* the spacesuit (the dock key is no airlock now) */
            *(uint64_t *)(test_pslot_ship2 + 8) = 0x2008;
            test_pdeath_ids[2] = 0x2008;
            assert(pdeath_suit_ship(2, 0x2008));
            assert(pdeath_pass(166 + PDEATH_SUIT_LAG, controller));
            assert(d2->out == 2);
            assert(d2->home == 0x2005);
            assert(s->runtime == 0x2008);
            assert(test_pdf_events("suited:2"));
            *(void **)(test_pslot_ship2 + 0x70) = NULL;
            memset(test_pdf_room, 0, sizeof(test_pdf_room));
            pvehk_aboard_test = test_pdf_aboard;
            test_pdf_aboard_ship = NULL;
            test_pdf_aboard_asked = 0;
            pvehk_enter(pslots[2].player, NULL, test_pdf_room, NULL, 0);
            assert(pdeath_pass(172, controller));
            assert(d2->out == 2);
            assert(s->runtime == 0x2008);
            assert(test_pdf_aboard_asked == 1);
            assert(pvehk_enters_else == elsewhere + 1);
            assert(pvehk_aboards == aboards);
            assert(test_pdf_events(NULL));
            assert(pdeath_pass(173, controller) && d2->out == 2 &&
                   test_pdf_aboard_asked == 1); /* asked once per entry */
            /* X4's entry once the suit has its dock names no room (0x731560): X4's own target stands for it, noted at
             * the call (the suit's connection 14, its component's parent: here the room, of class 0x6f) */
            test_pdf_aboard_ship = test_pslot_ship2;
            {
                static _Alignas(16) unsigned char connections[0x20], connection[0x30], holder[0x20],
                        component[0x90];
                unsigned char *p, saved[8];
                const pvehk_find_fn find_was = pvehk_find;
                void *v = test_pdf_vt;
                test_pdf_vt[0x11e8 / 8] = (void *)test_pdf_isa;
                memset(test_pdf_room, 0, sizeof(test_pdf_room));
                memcpy(test_pdf_room, &v, 8);
                test_pdf_room[0x81] = 1;
                p = test_pdf_room;
                memcpy(component + 0x70, &p, 8);
                p = component;
                memcpy(holder + 0x18, &p, 8);
                p = holder;
                memcpy(connection + 0x20, &p, 8);
                memcpy(saved, test_pslot_ship2 + PVEHK_CONNECTIONS, 8);
                p = connections;
                memcpy(test_pslot_ship2 + PVEHK_CONNECTIONS, &p, 8);
                pvehk_find = test_pdf_find;
                test_pdf_connections = connections;
                test_pdf_connection = connection;
                test_pdf_finds = 0;
                pvehk_enter(pslots[2].player, test_pslot_ship2, NULL, NULL, 0);
                assert(d2->arrive && d2->arrive_room == test_pdf_room && test_pdf_finds == 1);
                pvehk_find = find_was;
                memcpy(test_pslot_ship2 + PVEHK_CONNECTIONS, saved, 8);
                test_pdf_connections = test_pdf_connection = NULL;
            }
            *(uint64_t *)(test_pslot_ship2 + 8) = 0x2009;
            test_pdeath_ids[2] = 0x2009;
            assert(pdeath_pass(174, controller));
            assert(test_pdf_aboard_asked == 2);
            assert(!d2->out);
            assert(!d2->home);
            assert(!d2->arrive);
            assert(s->seated);
            assert(s->runtime == 0x2009);
            assert(test_pdeath_kills == kills2 + 1);
            assert(pvehk_aboards == aboards + 1);
            assert(pvehk_enters_else == elsewhere + 1);
            assert(pvehk_homes == homes);
            assert(!pilot_slots[1].dead);
            assert(test_pdf_events("aboard:2"));
            {
                char row[4096];
                snprintf(want, sizeof(want), " enter=%d/%lld/%lld/%lld/", pvehk_enter_installed,
                         (long long)pvehk_enters, (long long)pvehk_enters_else, (long long)pvehk_aboards);
                assert(pdeath_status(row, sizeof(row)) && strstr(row, want) && !strstr(row, "/out"));
            }
            assert(pdeath_pass(175, controller) && s->runtime == 0x2009 &&
                   test_pdf_events(NULL)); /* seated there from now on */
            memset(test_pdf_room, 0, sizeof(test_pdf_room));
            pvehk_aboard_test = aboard_was;
            test_pdf_aboard_ship = NULL;
            *(void **)(test_pslot_ship2 + 0x70) = parent_was;
            InterlockedExchange64(&pvehk_aboards, aboards);
            InterlockedExchange64(&pvehk_enters_else, elsewhere);
        }
    }
    /* 150: slot 1 walking, its ship gone: no death, no ship asked for; it keeps walking (its records still apply). */
    pfoot_state = PFOOT_WALKING;
    pfoot_transition_tick = 149;
    test_pslot_p1_stood = 1;
    pnat_controller = NULL;
    pilot_slots[0].found = NULL;
    pilot_slots[0].resolved = 0;
    assert(pdeath_pass(150, NULL));
    assert(test_pdf_events("lost:1"));
    assert(d1->lost);
    assert(d1->losses == 1);
    assert(!d1->deaths);
    assert(!pilot_slots[0].dead);
    assert(!(pdeath_dead & 1u));
    assert(!pnat_ship);
    assert(pfoot_state == PFOOT_WALKING);
    assert(pdeath_pass(151, NULL));
    assert(test_pdf_events(NULL));
    assert(d1->losses == 1);
    assert(pfoot_check(151, NULL, &pnat_controller, pnat_ship, 0, 0) == 1);
    {
        char row[1024];
        assert(pdeath_status(row, sizeof(row)) && strstr(row, " d1=0/0/0/0/lost") &&
               strstr(row, " losses=2"));
    }
    /* X4 killing a dying room containing slot 1 on foot (tick 80057) or killing slot 1 directly:
     * KillRecursive evacuates slot 1 via X4's emergency eject before KillRecursive/Destroy can touch U::Player,
     * and the GameOver guard never stops the session (163); instead, the next pass transitions slot 1 into
     * the normal pilot_death respawn flow (die:1 -> create:1 -> live:1). */
    {
        static unsigned char dying_room[0x100];
        /* Save slot 1 state so the leaving+ejected test below still starts from walking+lost. */
        const pilot_slot kept_slot1 = pilot_slots[0];
        const pdeath_slot kept_d1 = *d1;
        const unsigned kept_dead = pdeath_dead;
        const LONG64 kept_evacs = pdeath_player_evacs;
        void *kept_p1_parent = NULL;
        memcpy(&kept_p1_parent, p1 + 0x70, 8);
        memcpy(dying_room, p1, 8);
        void *dying_ptr = dying_room;
        memcpy(p1 + 0x70, &dying_ptr, 8);
        pveh_player_test = p1;
        pdeath_eject_test = test_pdf_evac_run;
        test_pdf_evac_calls = 0;
        test_pdf_evac_player = NULL;
        memset(test_pdf_evac_args, 0, sizeof(test_pdf_evac_args));
        /* A: dying ancestor room -> evacuates p1 out of dying_room, returns 0 so dying_room still dies. */
        test_pdf_spare_calls = 0;
        assert(asked(dying_room) == 0);
        assert(test_pdf_spare_calls == 1);
        assert(test_pdf_evac_calls == 1);
        assert(test_pdf_evac_player == p1);
        assert(test_pdf_evac_args[0] == 1);
        assert(test_pdf_evac_args[1] == 1);
        assert(test_pdf_evac_args[2] == 1);
        assert(test_pdf_evac_args[3] == 1);
        assert(pdeath_player_evacs == kept_evacs + 1);
        assert(*(void **)(p1 + 0x70) == test_pdf_evac_room);
        assert((pdeath_player_killed_mask & 1) != 0);
        assert((pdeath_player_killed_no_stay & 1) != 0);
        assert(!pdeath_failed);
        assert(!pnat_failed);
        assert(pdeath_pass(152, NULL));
        assert(test_pdf_events("die:1"));
        assert(pilot_slots[0].dead);
        assert((pdeath_dead & 1u));
        assert(d1->deaths == 1);
        assert(!d1->lost);
        assert(d1->no_stay == 1);
        assert(d1->create_tick == 152 + pdeath_delay);
        assert(!pdeath_failed);
        assert(!pnat_failed);
        /* B: direct kill of p1 -> evacuates AND spares p1 (returns 1, X4's own answer not asked). */
        pilot_slots[0] = kept_slot1;
        *d1 = kept_d1;
        pdeath_dead = kept_dead;
        test_pdf_spare_calls = 0;
        assert(asked(p1) == 1);
        assert(test_pdf_spare_calls == 0);
        assert(test_pdf_evac_calls == 2);
        assert(pdeath_player_evacs == kept_evacs + 2);
        assert((pdeath_player_killed_mask & 1) != 0);
        assert(pdeath_pass(153, NULL));
        assert(test_pdf_events("die:1"));
        assert(pilot_slots[0].dead);
        assert((pdeath_dead & 1u));
        assert(d1->deaths == 1);
        assert(!d1->lost);
        assert(!pdeath_failed);
        assert(!pnat_failed);
        /* C: fallback GameOver guard (0x70498a) -> never stops the session; flags slot 1 for respawn. */
        pilot_slots[0] = kept_slot1;
        *d1 = kept_d1;
        pdeath_dead = kept_dead;
        void (*guard)(void) = (void (*)(void))(pslot_page + PDEATH_STUB);
        guard();
        assert(pdeath_game_overs == 1);
        assert(!pdeath_failed);
        assert(!pnat_failed);
        assert((pdeath_player_killed_mask & 1) != 0);
        assert(pdeath_pass(154, NULL));
        assert(test_pdf_events("die:1"));
        assert(pilot_slots[0].dead);
        assert((pdeath_dead & 1u));
        assert(d1->deaths == 1);
        assert(!d1->lost);
        assert(d1->no_stay == 1);
        /* Restore state for the leaving+ejected check below. */
        pilot_slots[0] = kept_slot1;
        *d1 = kept_d1;
        pdeath_dead = kept_dead;
        pdeath_stage = "live";
        pdeath_why = "-";
        pdeath_game_overs = 0;
        pdeath_player_killed_mask = 0;
        pdeath_player_killed_no_stay = 0;
        pdeath_eject_test = NULL;
        pveh_player_test = NULL;
        memcpy(p1 + 0x70, &kept_p1_parent, 8);
    }
    /* 160: slot 1 leaving (a GET_UP replayed, X4's stand-up still pending) when its ship dies with it aboard: the eject's suit
     * holds a controller, so a death; the GET_UP is void. */
    {
        static unsigned char suit_controller[0x100];
        d1->lost = 0;
        pilot_slots[0].found = test_pnat_ship;
        pilot_slots[0].resolved = 1;
        *(double *)(test_pnat_ship + PDEATH_HULL) = 0.0;
        pfoot_state = PFOOT_LEAVING;
        pfoot_leave_tick = 159;
        test_pslot_p1_stood = 0;
        pnat_controller = controller;
        pnat_ship = test_pnat_ship;
        LONG64 kept = pfoot_kept_seated;
        assert(pdeath_pass(160, suit_controller));
        assert(test_pdf_events("die:1"));
        assert(pilot_slots[0].dead);
        assert((pdeath_dead & 1u));
        assert(d1->deaths == 1);
        assert(pfoot_state == PFOOT_SEATED);
        assert(pfoot_kept_seated == kept + 1);
        assert(!pnat_controller);
    }
    /* The kill guard's counters, in the bodies' status row. */
    {
        char row[512];
        assert(pfbody_status(row, sizeof(row)) && strstr(row, " returns=1 kill=1/1/1/0"));
    }
    /* stop+1: the walking update's call site, the bodies (the kill guard after the last body), the walking seat, the slots. */
    assert(pfslot_pass(201));
    assert(!pfslot_hook_installed);
    assert(pfbody_pass(201, 0));
    assert(!pfbody_kill_installed);
    assert(!memcmp(region + PFBODY_KILL_SITE, pfbody_kill_bytes, 8));
    assert(pslot_release(2));
    assert(!s->seated);
    assert(!*(void **)(p2 + 0x70));
    assert(pslot_hook_uninstall());
    test_pdf_guard_restore();
    VirtualFree(thunk, 0, MEM_RELEASE);
    test_pdf_end(region, p2, &v);
    printf("pilot death and foot: both arm together; kill guard (body off at the seat's kill, spared where no scope opens); slot 2 dies seated, "
           "suit without body, slot 1 up meanwhile, respawn, body back, gets up; empty docked ship dies while walking (lost, no death, "
           "stranded, respawn, up again); slot 1 walking keeps walking without its ship; killed on foot evacuates and respawns (no 163); leaving and ejected: GET_UP void PASS\n");
}
/* stop+1 with death, suit, respawn, foot, foot slots and bodies all armed (the session defaults), through the whole pass
 * (pnat_pass: the bodies off, the walking call site back, the seats released), X4's event phase after it and the next
 * pass. Live d1s (build171): nobody died, nobody got up, and both clients stopped in this teardown with 163 player_killed:
 * the body leaving its room was a Player with no parent and no hold, which X4's parent change kills 'removed' (3d7010),
 * and its KilledEvent reached the game over (the guard). Then the same with slot 1 and slot 2 walking at the stop, slot 1
 * getting up first with slot 2's body in its room (live df2's order: the park takes the body off, held). */
static int test_pdf_pass(uint64_t tick, unsigned char *controller) {
    stats.issued = tick;
    return pnat_pass(tick, controller, test_pnat_refresh, (uint32_t *)(pnat_base + PNAT_COUNTER),
                     pnat_base + PNAT_CONTEXTS, pnat_base + PNAT_FLIGHT, pnat_authority_stock);
}
/* After stop+1: X4's event phase, then stop+2. No KillEvent for P_2, no game over, no failure; nothing left in the tree. */
static void test_pdf_stopped_clean(unsigned char *p2, unsigned char *controller) {
    assert(!test_pfbody_removed);
    assert(!p2[PFBODY_LIFECYCLE]);
    assert(!*(int32_t *)(p2 + PFBODY_HOLD));
    assert(test_pfbody_cameras_kept());
    test_pfbody_x4_events();
    assert(test_pdf_pass(pilot_stop + 2, controller));
    assert(!pnat_failed);
    assert(!pnat_fail_stage);
    assert(!pdeath_failed);
    assert(!pfoot_failed);
    assert(!pdeath_game_overs);
    assert(!strcmp(pdeath_why, "-"));
    assert(!strcmp(pfbody_why, "-"));
    assert(!pfbody_mask);
    assert(!pfbody_kill_installed);
    assert(!pfslot_hook_installed);
    assert(!pslot_hook_installed);
    assert(!pslots[2].seated);
    assert(!*(void **)(p2 + 0x70));
}
static void test_pilot_death_foot_stop(unsigned char *region, unsigned char *input, unsigned char *p1,
                                       unsigned char *p2) {
    unsigned char *controller = test_pnat_controller;
    void *room = test_pslot_room;
    pslot_slot *s = &pslots[2];
    pfslot_slot *f = &pfslots[2];
    test_pdf_saved v;
    /* A: everyone seated at the stop, slot 2's body in its cockpit room since take-1. */
    test_pdf_begin(region, input, p1, p2, &v);
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pilot_controls_owned = 0;
    pdeath_game_overs = 0;
    for (uint64_t t = 8; t <= 200; t += 48) {
        assert(pfbody_guard(t));
        assert(pfbody_pass(t, 1));
        assert(pdeath_pass(t, controller));
        assert(pfslot_pass(t));
        assert(pfbody_mask == 2);
    }
    test_pfbody_calls = 0;
    test_pfbody_hold_seen = 0;
    assert(test_pdf_pass(201, controller) && !pnat_failed);
    assert(!strcmp(pfbody_stage, "released"));
    assert(!pfbody_mask);
    assert(test_pfbody_calls == 1);
    assert(!test_pfbody_target);
    assert(test_pfbody_hold_seen == 1);
    assert(!strcmp(pfslot_stage, "released"));
    assert(!strcmp(pslot_stage, "released"));
    assert(!s->seated);
    assert(pdeath_guard_installed);
    test_pdf_stopped_clean(p2, controller);
    /* What d1s ran into, X4's own rule: the same body taken off its room unheld is killed 'removed', X4's event phase
     * reaches the game over; the guard now never stops the session, instead recording the hit and flagging slot 2
     * (identified via p2+0xd3 != 0) for deterministic respawn. */
    memcpy(p2 + 0x70, &room, 8);
    test_pfbody_connect(p2, test_pfbody_filter_object, NULL, NULL);
    assert(test_pfbody_removed == 1 && p2[PFBODY_LIFECYCLE] == 1);
    test_pfbody_x4_events();
    assert(pdeath_game_overs == 1);
    assert(!pdeath_failed);
    assert(!strcmp(pdeath_why, "-"));
    assert(!pnat_failed);
    assert((pdeath_player_killed_mask & 2) != 0);
    pdeath_player_killed_mask = 0;
    pdeath_player_killed_no_stay = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pilot_controls_owned = 0;
    test_pdf_end(region, p2, &v);
    /* B: slot 1 gets up while slot 2's body sits in its room (df2's order), then slot 2 gets up; both walk at the stop. */
    test_pdf_begin(region, input, p1, p2, &v);
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pilot_controls_owned = 0;
    pdeath_game_overs = 0;
    /* 31: slot 1's GET_UP replayed: every body off before X4 stands anyone up, held, no camera moved. */
    pfoot_state = PFOOT_LEAVING;
    pfoot_leave_tick = 31;
    test_pfbody_calls = 0;
    test_pfbody_hold_seen = 0;
    assert(pfbody_guard(31));
    assert(!pfbody_mask);
    assert(pfbody_parked);
    assert(test_pfbody_calls == 1);
    assert(test_pfbody_hold_seen == 1);
    assert(*(void **)(p2 + 0x70) == room);
    assert(!test_pfbody_removed && !p2[PFBODY_LIFECYCLE] && test_pfbody_cameras_kept());
    test_pfbody_x4_events();
    assert(!pdeath_game_overs && !pnat_failed);
    /* 32: X4 stood slot 1 up (no PlayerController): walking. */
    test_pslot_p1_stood = 1;
    assert(pdeath_pass(32, NULL));
    assert(pfoot_check(32, NULL, &pnat_controller, pnat_ship, 0, 0) == 1);
    assert(pfoot_state == PFOOT_WALKING);
    assert(!pnat_controller);
    assert(pfbody_guard(32) && !pfbody_mask);
    /* 40: slot 2 gets up and walks (no body to park). */
    test_pdf_frame(40, 1, PFOOT_GET_UP);
    assert(pfbody_guard(40));
    assert(!pfbody_mask);
    assert(pslot_replay(40));
    assert(f->walking);
    assert(s->walking);
    assert(s->seated);
    assert(*(void **)(p2 + 0x70) == room);
    memset(&pstk_build, 0, sizeof(pstk_build));
    /* stop+1 with both walking: no body to take off, the walking call site back, slot 2's seat pointers back. */
    test_pfbody_calls = 0;
    assert(test_pdf_pass(201, NULL));
    assert(!pnat_failed);
    assert(!test_pfbody_calls);
    assert(!strcmp(pfbody_stage, "released"));
    assert(!strcmp(pfslot_stage, "released"));
    assert(!strcmp(pslot_stage, "released"));
    assert(!f->walking);
    assert(!s->walking);
    assert(!s->seated);
    test_pdf_stopped_clean(p2, NULL);
    pfoot_state = PFOOT_SEATED;
    test_pslot_p1_stood = 0;
    pnat_controller = controller;
    test_pdf_end(region, p2, &v);
    printf("pilot death and foot at the stop: everything armed, stop+1 through the whole pass takes the body off held (no 'removed' kill, "
           "no game over, no camera of its own), the next pass clean; unheld flags slot 2 for respawn (no 163); slot 1 up with slot 2's body "
           "in its room (parked held), both walking at the stop PASS\n");
}

/* The death lines' cause (players/slots/pilot_death.h pdeath_cause_note, called first by every ship's KillEvent listener): a
 * slot ship's kill is noted with X4's method and the killer's runtime ID, on the UI thread only; another ship's kill, a
 * kill passed on from another source, an unarmed module and another thread note nothing. A KillEvent after the pass that
 * saw the death (slot 1's ship by then its eject suit) still finds the dead ship. */
/* The probe's Lua methods of pilot death (players/slots/pilot_death/pilot_death_lua.h) through fake Lua API
 * pointers: the arguments they refuse and what they push, logged as text ("n<number>;", "s<length>:<text>;",
 * "nil;"). */
typedef struct {
    double numbers[4];
    const char *text;
    char log[512];
} test_pdlua_state;
/* The fakes' state (a function's own, no file-level variable). */
static test_pdlua_state *test_pdlua(void) {
    static test_pdlua_state state;
    return &state;
}
static void test_pdlua_append(const char *text) {
    const size_t n = strlen(test_pdlua()->log);
    assert(n + strlen(text) < sizeof(test_pdlua()->log));
    strcpy(test_pdlua()->log + n, text);
}
static double test_pdlua_number(lua_State *L, int index) {
    (void)L;
    assert(index >= 1 && index <= 3);
    return test_pdlua()->numbers[index];
}
static const char *test_pdlua_string(lua_State *L, int index, size_t *length) {
    (void)L;
    const char *text = index == 2 ? test_pdlua()->text : NULL;
    if (text && length) {
        *length = strlen(text);
    }
    return text;
}
static void test_pdlua_push(lua_State *L, double value) {
    (void)L;
    char text[48];
    snprintf(text, sizeof(text), "n%.17g;", value);
    test_pdlua_append(text);
}
static void test_pdlua_pushstring(lua_State *L, const char *s, size_t length) {
    (void)L;
    char text[96];
    snprintf(text, sizeof(text), "s%u:%.*s;", (unsigned)length, (int)length, s);
    test_pdlua_append(text);
}
static void test_pdlua_pushnil(lua_State *L) {
    (void)L;
    test_pdlua_append("nil;");
}
/* One call: its arguments, how many results it answers (its log in test_pdlua()->log). */
static int test_pdlua_call(int (*method)(lua_State *), double a, double b, const char *text) {
    test_pdlua()->numbers[1] = a;
    test_pdlua()->numbers[2] = b;
    test_pdlua()->text = text;
    test_pdlua()->log[0] = 0;
    return method(NULL);
}
/* One call that must answer `results` and log `want`. */
static int test_pdlua_is(int (*method)(lua_State *), double a, double b, const char *text, int results,
                         const char *want) {
    return test_pdlua_call(method, a, b, text) == results && !strcmp(test_pdlua()->log, want);
}
/* The causes as test_pdeath_cause holds them (slot 2 killed at tick 500 by method 8, slot 1's suit at 601
 * by method 13 without a killer, its dead ship kept; three notes) and MD's answers refused before a slot is
 * asked. */
static void test_pdeath_lua_causes(void) {
    const char *s = NULL;
    assert(test_pdlua_is(lua_pilot_death_cause, 2, 0, s, 6, "n500;n8;n16385;n8193;n1;n0;"));
    assert(test_pdlua_is(lua_pilot_death_cause, 1, 0, s, 6, "n601;n13;n0;n4098;n2;n4097;"));
    assert(test_pdlua_is(lua_pilot_death_cause, 0, 0, s, 2, "n3;n0;"));
    const double none[] = {3, 9, 1.5, -1, NAN};
    for (unsigned i = 0; i < sizeof(none) / sizeof(none[0]); i++) {
        assert(test_pdlua_is(lua_pilot_death_cause, none[i], 0, s, 1, "nil;"));
    }
    const char *bad[] = {NULL, "", "12a", "-1", "123456789012345678901", "18446744073709551616"};
    for (unsigned i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
        assert(test_pdlua_is(lua_pilot_death_ship, 1, 0, bad[i], 1, "n0;"));
        assert(test_pdlua_is(lua_pilot_death_suit, 2, 0, bad[i], 1, "n0;"));
    }
    const double slots[] = {0, 9, 1.5, NAN};
    for (unsigned i = 0; i < sizeof(slots) / sizeof(slots[0]); i++) {
        assert(test_pdlua_is(lua_pilot_death_ship, slots[i], 0, "5", 1, "n0;"));
    }
}
/* A suit's calls take slots 2..N only (the suit wares: slot 1 too in the Rust image, its own suit when
 * X4 made no eject suit; slot 0 and a fraction are refused in both); only the argument 1 arms (a refused
 * kinds call also answers why); a death delay that is no whole number of ticks or a suit not 0 / 1 is
 * refused; nothing is asked off the UI thread. */
static void test_pdeath_lua_calls(void) {
    assert(test_pdlua_is(lua_pilot_death_home, 1, 0, NULL, 1, "nil;"));
    assert(test_pdlua_is(lua_pilot_death_leaves, 1, 0, NULL, 1, "nil;"));
    assert(test_pdlua_is(lua_pilot_death_leaves, 9, 0, NULL, 1, "nil;"));
    assert(test_pdlua_is(lua_pilot_death_range, 1, 5, NULL, 1, "n0;"));
    assert(test_pdlua_is(lua_pilot_death_out, 9, 0, NULL, 1, "n0;"));
    const unsigned was_dead = pilot_slots[1].dead;
    for (unsigned dead = 0; dead < 2; dead++) {
        pilot_slots[1].dead = dead;
        assert(test_pdlua_is(lua_pilot_slot_dead, 2, 0, NULL, 1, dead ? "n1;" : "n0;"));
    }
    const double nobody[] = {0, 1, 9, 2.5, NAN};
    for (unsigned i = 0; i < sizeof(nobody) / sizeof(nobody[0]); i++) {
        assert(test_pdlua_is(lua_pilot_slot_dead, nobody[i], 0, NULL, 1, "n0;"));
    }
    pilot_slots[1].dead = was_dead;
    assert(test_pdlua_is(lua_pilot_suit_wares, 0, 0, NULL, 2, "nil;s4:slot;"));
    assert(test_pdlua_is(lua_pilot_suit_wares, 2.5, 0, NULL, 2, "nil;s4:slot;"));
    assert(test_pdlua_is(lua_shared_listeners, 2, 0, NULL, 1, "n0;"));
    assert(test_pdlua_is(lua_shared_chains, 0, 0, NULL, 1, "n0;"));
    assert(test_pdlua_is(lua_autopilot_handover, 2, 0, NULL, 1, "n0;"));
    assert(test_pdlua_is(lua_computer_forward, 2, 0, NULL, 1, "n0;"));
    char want[64];
    snprintf(want, sizeof(want), "n0;s%u:%s;", (unsigned)strlen(pvehk_kinds_why), pvehk_kinds_why);
    assert(test_pdlua_is(lua_shared_kinds, 2, 0, NULL, 2, want));
    char why[sizeof(pstk_arm_why)];
    memcpy(why, pstk_arm_why, sizeof(why));
    const double delays[][2] = {{-1, 0}, {1.5, 0}, {NAN, 0}, {5, 2}, {5, 0.5}, {5, 4}, {5, 6}, {5, 9}};
    for (unsigned i = 0; i < sizeof(delays) / sizeof(delays[0]); i++) {
        assert(test_pdlua_is(lua_pilot_death, delays[i][0], delays[i][1], NULL, 2, "n0;s9:arguments;"));
    }
    memcpy(pstk_arm_why, why, sizeof(why));
    const DWORD ui = ui_thread;
    ui_thread = GetCurrentThreadId() + 1;
    assert(test_pdlua_is(lua_pilot_death_frame, 0, 0, NULL, 1, "nil;"));
    assert(test_pdlua_is(lua_pilot_death_cause, 2, 0, NULL, 1, "nil;"));
    assert(test_pdlua_is(lua_shared_listeners, 1, 0, NULL, 1, "n0;"));
    ui_thread = ui;
}
static void test_pdeath_lua(void) {
    __typeof__(p_lua_tonumber) old_number = p_lua_tonumber;
    __typeof__(p_lua_tolstring) old_string = p_lua_tolstring;
    __typeof__(p_lua_pushnumber) old_push = p_lua_pushnumber;
    __typeof__(p_lua_pushlstring) old_pushstring = p_lua_pushlstring;
    __typeof__(p_lua_pushnil) old_pushnil = p_lua_pushnil;
    p_lua_tonumber = test_pdlua_number;
    p_lua_tolstring = test_pdlua_string;
    p_lua_pushnumber = test_pdlua_push;
    p_lua_pushlstring = test_pdlua_pushstring;
    p_lua_pushnil = test_pdlua_pushnil;
    test_pdeath_lua_causes();
    test_pdeath_lua_calls();
    p_lua_tonumber = old_number;
    p_lua_tolstring = old_string;
    p_lua_pushnumber = old_push;
    p_lua_pushlstring = old_pushstring;
    p_lua_pushnil = old_pushnil;
    printf("pilot death Lua: the causes as the probe reads them (IDs, the dead ship, the counts), MD's "
           "answers, the suit's slots, the arming and the death's arguments refused, nothing asked off the "
           "UI thread PASS\n");
}

static void test_pdeath_cause(void) {
    int armed = pdeath_armed;
    unsigned count = pilot_slot_count;
    DWORD ui = ui_thread;
    uint64_t issued = stats.issued;
    pilot_slot saved[2];
    memcpy(saved, pilot_slots, sizeof(saved));
    unsigned char ship1[64] = {0}, ship2[64] = {0}, other[64] = {0}, killer[64] = {0}, suit1[64] = {0};
    *(uint64_t *)(ship1 + 8) = 0x1001;
    *(uint64_t *)(ship2 + 8) = 0x2001;
    *(uint64_t *)(other + 8) = 0x3001;
    *(uint64_t *)(killer + 8) = 0x4001;
    *(uint64_t *)(suit1 + 8) = 0x1002;
    memset(pdeath_causes, 0, sizeof(pdeath_causes));
    memset(pdeath_cause_ships, 0, sizeof(pdeath_cause_ships));
    pdeath_causes_noted = pdeath_causes_elsewhere = 0;
    pilot_slot_count = 2;
    pilot_slots[0].runtime = 0x1001;
    pilot_slots[1].runtime = 0x2001;
    ui_thread = GetCurrentThreadId();
    pdeath_cause_t c;
    uint64_t dead = 0;
    pdeath_armed = 0;
    stats.issued = 500;
    pdeath_cause_note(ship2, ship2, 8, killer);
    assert(!pdeath_cause_of(2, &c, &dead)); /* not armed */
    pdeath_armed = 1;
    pdeath_cause_note(other, other, 8, killer);
    pdeath_cause_note(ship2, other, 8, killer);
    pdeath_cause_note(NULL, NULL, 8, killer);
    assert(!pdeath_cause_of(1, &c, &dead) && !pdeath_cause_of(2, &c, &dead) &&
           !pdeath_causes_noted); /* nobody's / passed on */
    pdeath_cause_note(ship2, ship2, 8, killer); /* slot 2 shot by 0x4001 */
    assert(pdeath_cause_of(2, &c, &dead) && c.tick == 500 && c.ship == 0x2001 && c.method == 8 &&
           c.killer == 0x4001 && c.count == 1 && !dead);
    assert(!pdeath_cause_of(1, &c, &dead) && !pdeath_cause_of(3, &c, &dead) &&
           !pdeath_cause_of(0, &c, &dead) && pdeath_causes_noted == 1);
    /* Slot 1 died at 600 and sits in its eject suit; X4's KillEvent for the dead ship comes at 601, without a killer. */
    pdeath_cause_ships[0] = 0x1001;
    pilot_slots[0].runtime = 0x1002;
    stats.issued = 601;
    pdeath_cause_note(ship1, ship1, 6, NULL);
    assert(pdeath_cause_of(1, &c, &dead) && c.tick == 601 && c.ship == 0x1001 && c.method == 6 && !c.killer &&
           dead == 0x1001);
    pdeath_cause_note(suit1, suit1, 13, NULL); /* its suit (the slot's ship now): noted as well */
    assert(pdeath_cause_of(1, &c, &dead) && c.ship == 0x1002 && c.method == 13 && c.count == 2);
    test_pdeath_lua();
    /* Another thread: counted, the note stays. */
    ui_thread = GetCurrentThreadId() + 1;
    pdeath_cause_note(ship2, ship2, 10, NULL);
    assert(pdeath_causes_elsewhere == 1 && pdeath_cause_of(2, &c, &dead) && c.method == 8 && c.count == 1);
    memset(pdeath_causes, 0, sizeof(pdeath_causes));
    memset(pdeath_cause_ships, 0, sizeof(pdeath_cause_ships));
    pdeath_causes_noted = pdeath_causes_elsewhere = 0;
    pdeath_armed = armed;
    pilot_slot_count = count;
    ui_thread = ui;
    stats.issued = issued;
    memcpy(pilot_slots, saved, sizeof(saved));
    printf("pilot death cause: a slot ship's KillEvent noted with X4's method and killer (UI thread, own kill, armed), the dead ship "
           "found after the pass PASS\n");
}

/* The suit's equipment from its player's own things (players/slots/pilot_death.h psuit_wares, psuit_ammo), slots 2, 3 and 8
 * with X4's functions as fakes that keep X4's ware map as the eject sees it (16-byte entries {ware ^ entry, count ^ low
 * word}, two inline, grown storage freed through 174f74c): each slot's suit macro and L1 are its own player's (the
 * inventory's wares that pass the equipment filter, the suit macro's built-in engine added once, a ware held twice
 * counted twice, by ware id), the bombs go to the launchers only, through X4's tag filter of "bomb", with that player's
 * chosen bomb; the airlock's equip runs the step. Synthetic: no X4 here. */
typedef struct {
    _Alignas(16) unsigned char b[0x200];
} test_psuit_object;
typedef struct {
    _Alignas(16) unsigned char b[PSUIT_BOMB_CHOSEN + 0x10];
} test_psuit_player;
static test_psuit_object test_psuit_wares[8], test_psuit_macros[4], test_psuit_props[4], test_psuit_suits[2],
        test_psuit_weapons[2], test_psuit_component_props[3];
static test_psuit_player test_psuit_players[9];
static void *test_psuit_suit_vtable[PSUIT_IS_CLASS + 1];
static unsigned char test_psuit_filter_equipment[0x48], test_psuit_filter_bomb[0x48],
        test_psuit_holder[0x700], test_psuit_mask = 0x20;
static unsigned char *test_psuit_holder_at = test_psuit_holder;
static uint32_t test_psuit_tag = 0x51;
static struct {
    void *ware;
    uint32_t count;
} test_psuit_inventory[9][8];
static unsigned test_psuit_held[9];
static _Alignas(64) unsigned char test_psuit_grown[4][0x400];
static unsigned test_psuit_grows, test_psuit_releases;
static size_t test_psuit_released_bytes;
static unsigned test_psuit_tags, test_psuit_ammo_calls;
static void *test_psuit_ammo_weapon, *test_psuit_ammo_chosen;
static char test_psuit_ammo_seen[256];
static void *test_psuit_built_range[2], *test_psuit_built[3];
static unsigned char *test_psuit_suit_list;
static unsigned test_psuit_items;
static void test_psuit_string(unsigned char *at,
                              const char *text) { /* an MSVC std::string: inline below 16, else on the heap */
    const uint64_t size = strlen(text), capacity = size < 16 ? 15 : size;
    memset(at, 0, 0x20);
    memcpy(at + 0x10, &size, 8);
    memcpy(at + 0x18, &capacity, 8);
    if (size < 16) {
        memcpy(at, text, size);
    } else {
        char *heap = _strdup(text);
        memcpy(at, &heap, 8);
    }
}
static void *test_psuit_ware(unsigned i, const char *id, unsigned char equipment, unsigned char bomb) {
    unsigned char *w = test_psuit_wares[i].b;
    memset(w, 0, sizeof(test_psuit_wares[i].b));
    test_psuit_string(w + PSUIT_WARE_ID, id);
    w[0x140] = (unsigned char)(equipment ? 4 : 0);
    w[0x141] = bomb;
    return w;
}
static void *test_psuit_character(void *macro) {
    for (unsigned i = 0; i < 4; i++) {
        if (macro == test_psuit_macros[i].b) {
            return test_psuit_props[i].b;
        }
    }
    return NULL;
}
static void *test_psuit_suit_macro(void *properties) {
    void *m = NULL;
    memcpy(&m, (unsigned char *)properties + 8, 8);
    return m;
}
static void **test_psuit_built_in(void *macro, unsigned char flag) {
    assert(!flag && macro);
    return test_psuit_built_range;
}
static unsigned char *test_psuit_component(void *macro) {
    if (macro == test_psuit_holder + PSUIT_EMPTY_MACRO) {
        return test_psuit_component_props[2].b; /* an empty connection: no ware */
    }
    return macro == (void *)test_psuit_built[0] ? test_psuit_component_props[0].b
                                                : test_psuit_component_props[1].b;
}
static void test_psuit_fill(void *inventory, psuit_map *map, void *filter, unsigned char add) {
    const unsigned k = (unsigned)(((test_psuit_player *)inventory) -
                                  test_psuit_players); /* the fake inventory is the player itself */
    assert(!add && map->capacity == 2 && !map->count && k < 9 &&
           (filter == test_psuit_filter_equipment || filter == test_psuit_filter_bomb));
    for (unsigned i = 0; i < test_psuit_held[k]; i++) {
        const unsigned char *w = test_psuit_inventory[k][i].ware;
        if (filter == test_psuit_filter_equipment ? !((w[0x140] >> 2) & 1) : !w[0x141]) {
            continue; /* 8ee5b0's bit; the tag filter's */
        }
        if (map->count == 2 &&
            map->capacity == 2) { /* grown as 8f12e0 grows it: out of line, the two moved */
            unsigned char *heap = test_psuit_grown[test_psuit_grows++];
            for (unsigned j = 0; j < 2; j++) {
                uint64_t q;
                uint32_t d;
                memcpy(&q, map->storage + 16 * j, 8);
                memcpy(&d, map->storage + 16 * j + 8, 4);
                const uint64_t ware = q ^ (uint64_t)(uintptr_t)(map->storage + 16 * j),
                               count = ((uint32_t)q & 0x7fffffffu) ^ d,
                               nq = ware ^ (uint64_t)(uintptr_t)(heap + 16 * j);
                const uint32_t nd = ((uint32_t)nq & 0x7fffffffu) ^ (uint32_t)count;
                memcpy(heap + 16 * j, &nq, 8);
                memcpy(heap + 16 * j + 8, &nd, 4);
            }
            memcpy(map->storage, &heap, 8);
            map->capacity = 8;
        }
        unsigned char *e = (unsigned char *)psuit_entries(map) + 16 * map->count;
        const uint64_t q = (uint64_t)(uintptr_t)w ^ (uint64_t)(uintptr_t)e;
        const uint32_t d = ((uint32_t)q & 0x7fffffffu) ^ test_psuit_inventory[k][i].count;
        memcpy(e, &q, 8);
        memcpy(e + 8, &d, 4);
        ++map->count;
    }
}
static void *test_psuit_tag_filter(uint32_t tag, unsigned char flag) {
    assert(tag == test_psuit_tag && !flag);
    ++test_psuit_tags;
    return test_psuit_filter_bomb;
}
static void *test_psuit_ammo(void *weapon, psuit_map *map, void *ware) {
    psuit_list seen;
    memset(&seen, 0, sizeof(seen));
    seen.why = "-";
    psuit_take(&seen, map);
    test_psuit_ammo_weapon = weapon;
    test_psuit_ammo_chosen = ware;
    ++test_psuit_ammo_calls;
    assert(psuit_text(&seen, test_psuit_ammo_seen, sizeof(test_psuit_ammo_seen)) || !seen.n);
    if (!seen.n) {
        test_psuit_ammo_seen[0] = 0;
    }
    return NULL;
}
static void *test_psuit_first(void *walk, void *list, void *unused,
                              const unsigned char *mask) { /* X4's walk: {bucket, -, index} */
    void *bucket = test_psuit_items ? test_psuit_suit_list + 0x40 : NULL;
    assert(list == test_psuit_suit_list + 8 && !unused && mask == &test_psuit_mask);
    memset(walk, 0, 0x28);
    memcpy(walk, &bucket, 8);
    return walk;
}
static void test_psuit_next(void *walk) {
    uint32_t index;
    memcpy(&index, (unsigned char *)walk + 0x10, 4);
    ++index;
    memcpy((unsigned char *)walk + 0x10, &index, 4);
    if (index >= test_psuit_items) {
        memset(walk, 0, 8);
    }
}
static void test_psuit_release(void *memory, size_t bytes, unsigned alignment) {
    assert(alignment == 0x40 && (unsigned char *)memory >= test_psuit_grown[0] &&
           (unsigned char *)memory < (unsigned char *)test_psuit_grown + sizeof(test_psuit_grown));
    ++test_psuit_releases;
    test_psuit_released_bytes = bytes;
}
static unsigned char test_psuit_is_class(void *component, unsigned klass) {
    return klass == PSUIT_LAUNCHER && component == test_psuit_weapons[1].b;
}
static void test_psuit_slots(void) {
    static pslot_slot kept[PILOT_SLOTS + 1];
    const psuit_functions fn_was = psuit_fn;
    const pvehk_functions groups_was = pvehk_fn;
    const uint64_t lists = psuit_lists, launchers = psuit_launchers;
    const unsigned faults = psuit_faults;
    memcpy(kept, pslots, sizeof(kept));
    memset(pslots, 0, sizeof(pslots));
    psuit_fn = (psuit_functions){test_psuit_character,
                                 test_psuit_suit_macro,
                                 test_psuit_built_in,
                                 test_psuit_component,
                                 test_psuit_fill,
                                 test_psuit_tag_filter,
                                 test_psuit_ammo,
                                 test_psuit_first,
                                 test_psuit_next,
                                 test_psuit_release,
                                 test_psuit_filter_equipment,
                                 &test_psuit_tag,
                                 &test_psuit_holder_at,
                                 &test_psuit_mask};
    memset(&pvehk_fn, 0,
           sizeof(pvehk_fn)); /* no group tables here: the airlock's equip is the ammunition step alone */
    void *engine1 = test_psuit_ware(0, "engine_gen_spacesuit_01_mk1", 1, 0),
         *engine2 = test_psuit_ware(1, "engine_gen_spacesuit_01_mk2", 1, 0),
         *laser = test_psuit_ware(2, "weapon_gen_spacesuit_laser_01_mk1", 1, 0),
         *repair = test_psuit_ware(3, "weapon_gen_spacesuit_repairlaser_01_mk1", 1, 0),
         *launcher = test_psuit_ware(4, "weapon_gen_spacesuit_demolition_01_mk1", 1, 0),
         *emp = test_psuit_ware(5, "bomb_player_limpet_emp_01_mk1", 0, 1),
         *mine = test_psuit_ware(6, "bomb_player_limpet_mine_01_mk1", 0, 1),
         *hacker = test_psuit_ware(7, "software_x", 0, 0);
    /* two suit macros (slot 3's another race's), each built in: its cockpit (no ware), its engine, an empty connection */
    static const char *names[2] = {"ship_gen_xs_spacesuit_01_a_macro", "ship_spl_xs_spacesuit_01_a_macro"};
    for (unsigned i = 0; i < 2; i++) {
        memset(test_psuit_macros[i].b, 0, sizeof(test_psuit_macros[i].b));
        memset(test_psuit_props[i].b, 0, sizeof(test_psuit_props[i].b));
        test_psuit_string(test_psuit_macros[i + 2].b + PSUIT_MACRO_ID,
                          names[i]); /* the suit macros themselves */
        void *suit_macro = test_psuit_macros[i + 2].b;
        memcpy(test_psuit_props[i].b + 8, &suit_macro, 8); /* character i -> suit macro i */
    }
    test_psuit_built[0] = (void *)0x5001;
    test_psuit_built[1] = (void *)0x5002;
    test_psuit_built[2] = NULL;
    test_psuit_built_range[0] = test_psuit_built;
    test_psuit_built_range[1] = test_psuit_built + 3;
    memset(test_psuit_component_props, 0, sizeof(test_psuit_component_props));
    memcpy(test_psuit_component_props[0].b + PSUIT_MACRO_WARE, &engine1, 8);
    /* the suit: a laser and a bomb launcher, found by X4's walk of its components */
    for (unsigned i = 0; i < 2; i++) {
        void *v = test_psuit_suit_vtable;
        memset(test_psuit_weapons[i].b, 0, 0x40);
        memcpy(test_psuit_weapons[i].b, &v, 8);
    }
    test_psuit_suit_vtable[PSUIT_IS_CLASS] = (void *)test_psuit_is_class;
    {
        static unsigned char list[0x80];
        static void *items[2];
        items[0] = test_psuit_weapons[0].b;
        items[1] = test_psuit_weapons[1].b;
        void *b = items, *e = items + 2, *l = list;
        memset(list, 0, sizeof(list));
        memcpy(list + 0x40, &b, 8);
        memcpy(list + 0x48, &e, 8);
        test_psuit_suit_list = list;
        memset(test_psuit_suits[0].b, 0, 0x100);
        memcpy(test_psuit_suits[0].b + PSUIT_COMPONENTS, &l, 8);
        test_psuit_items = 2;
    }
    const unsigned slots[3] = {2, 3, 8};
    static const char *want_wares[3] = {
            ("engine_gen_spacesuit_01_mk1:1,engine_gen_spacesuit_01_mk2:1,weapon_gen_spacesuit_demolition_01_mk1:1,"
             "weapon_gen_spacesuit_laser_01_mk1:1,weapon_gen_spacesuit_repairlaser_01_mk1:1"),
            "engine_gen_spacesuit_01_mk1:2,weapon_gen_spacesuit_demolition_01_mk1:1",
            "engine_gen_spacesuit_01_mk1:1"};
    static const char *want_bombs[3] = {"bomb_player_limpet_emp_01_mk1:6,bomb_player_limpet_mine_01_mk1:3",
                                        "bomb_player_limpet_emp_01_mk1:4", ""};
    memset(test_psuit_held, 0, sizeof(test_psuit_held));
    test_psuit_inventory[2][0].ware = emp;
    test_psuit_inventory[2][0].count = 6;
    test_psuit_inventory[2][1].ware = laser;
    test_psuit_inventory[2][1].count = 1;
    test_psuit_inventory[2][2].ware = engine2;
    test_psuit_inventory[2][2].count = 1;
    test_psuit_inventory[2][3].ware = repair;
    test_psuit_inventory[2][3].count = 1;
    test_psuit_inventory[2][4].ware = launcher;
    test_psuit_inventory[2][4].count = 1;
    test_psuit_inventory[2][5].ware = mine;
    test_psuit_inventory[2][5].count = 3;
    test_psuit_inventory[2][6].ware = hacker;
    test_psuit_inventory[2][6].count = 1;
    test_psuit_held[2] = 7;
    test_psuit_inventory[3][0].ware = launcher;
    test_psuit_inventory[3][0].count = 1;
    test_psuit_inventory[3][1].ware = emp;
    test_psuit_inventory[3][1].count = 4;
    test_psuit_inventory[3][2].ware = engine1;
    test_psuit_inventory[3][2].count = 1;
    test_psuit_held[3] = 3;
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = slots[i];
        unsigned char *p = test_psuit_players[k].b;
        void *character = test_psuit_macros[i == 1 ? 1 : 0].b, *inventory = p;
        memset(p, 0, sizeof(test_psuit_players[k].b));
        pslots[k].player = p;
        memcpy(p + PSUIT_CHARACTER, &character, 8);
        if (test_psuit_held[k]) {
            memcpy(p + PSUIT_INVENTORY, &inventory, 8); /* slot 8 holds nothing: no inventory */
        }
    }
    /* the chosen bombs: slot 2 none, slot 3 its EMP bombs, slot 8 one it does not hold */
    {
        void *none = NULL;
        memcpy(test_psuit_players[2].b + PSUIT_BOMB_CHOSEN, &none, 8);
        memcpy(test_psuit_players[3].b + PSUIT_BOMB_CHOSEN, &emp, 8);
        memcpy(test_psuit_players[8].b + PSUIT_BOMB_CHOSEN, &mine, 8);
    }
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = slots[i];
        psuit_list l;
        char text[PSUIT_WARES * (PSUIT_ID + 12)];
        test_psuit_grows = test_psuit_releases = 0;
        assert(psuit_wares(k, &l) && !strcmp(l.why, "-") && !strcmp(l.macro, names[i == 1 ? 1 : 0]));
        assert(psuit_text(&l, text, sizeof(text)) && !strcmp(text, want_wares[i]));
        const size_t len = strlen(text);
        assert(len && !psuit_text(&l, text, 0) && !strcmp(text, want_wares[i]));
        assert(!psuit_text(&l, text, len) && !text[0]);
        assert(psuit_text(&l, text, len + 1) == len && !strcmp(text, want_wares[i]));
        assert(test_psuit_releases == test_psuit_grows &&
               (k != 2 || (test_psuit_grows == 1 && test_psuit_released_bytes == 0x80)));
        /* its suit seated through the airlock: X4's ammunition step for the launcher alone, from this player's bombs */
        test_psuit_ammo_calls = test_psuit_tags = test_psuit_grows = test_psuit_releases = 0;
        test_psuit_ammo_weapon = test_psuit_ammo_chosen = NULL;
        pvehk_equip(k, test_psuit_suits[0].b);
        assert(test_psuit_ammo_calls == 1 && test_psuit_ammo_weapon == test_psuit_weapons[1].b &&
               test_psuit_tags == (k == 8 ? 0u : 1u) && !strcmp(test_psuit_ammo_seen, want_bombs[i]) &&
               test_psuit_releases == test_psuit_grows);
        assert(test_psuit_ammo_chosen == (k == 2 ? NULL : k == 3 ? emp : mine));
    }
    assert(psuit_lists == lists + 3 && psuit_launchers == launchers + 3 && psuit_faults == faults);
    {
        char row[4096];
        snprintf(row, sizeof(row), "suitkit=%llu/%llu/%u", (unsigned long long)psuit_lists,
                 (unsigned long long)psuit_launchers, psuit_faults);
        char status[4096];
        assert(pdeath_status(status, sizeof(status)) && strstr(status, row) &&
               strlen(status) < 8192); /* the Lua status row's buffer (pilot_death_lua.h) */
    }
    /* Reject a missing grown array and an implausible count before walking either map. */
    {
        psuit_map m = {0};
        psuit_list l = {0};
        m.capacity = 4;
        m.count = 1;
        l.why = "-";
        psuit_take(&l, &m);
        assert(!strcmp(l.why, "map") && !l.n);
        m.capacity = 2;
        m.count = 4 * PSUIT_WARES + 1;
        l.why = "-";
        psuit_take(&l, &m);
        assert(!strcmp(l.why, "map") && !l.n);
    }
    /* refused: a slot without a player, slot 1 (X4's own), the functions off, a ware without a readable id, a suit without
     * weapons (no call), a player without a suit macro */
    {
        psuit_list l;
        assert(!psuit_wares(4, &l) && !strcmp(l.why, "no_player") && !psuit_wares(1, &l) &&
               !strcmp(l.why, "no_player"));
        {
            void *none = NULL, *was;
            memcpy(&was, test_psuit_players[8].b + PSUIT_CHARACTER, 8);
            memcpy(test_psuit_players[8].b + PSUIT_CHARACTER, &none, 8);
            assert(!psuit_wares(8, &l) && !strcmp(l.why, "no_suit_macro"));
            memcpy(test_psuit_players[8].b + PSUIT_CHARACTER, &was, 8);
        }
        {
            unsigned char kept_id[0x20];
            memcpy(kept_id, (unsigned char *)laser + PSUIT_WARE_ID, 0x20);
            memset((unsigned char *)laser + PSUIT_WARE_ID + 0x10, 0, 8);
            test_psuit_grows = test_psuit_releases = 0;
            assert(!psuit_wares(2, &l) && !strcmp(l.why, "ware_id") &&
                   test_psuit_releases == test_psuit_grows);
            memcpy((unsigned char *)laser + PSUIT_WARE_ID, kept_id, 0x20);
        }
        test_psuit_items = 0;
        test_psuit_ammo_calls = 0;
        assert(!psuit_ammo(3, test_psuit_suits[0].b) && !test_psuit_ammo_calls);
        test_psuit_items = 2;
        assert(!psuit_ammo(4, test_psuit_suits[0].b) && !psuit_ammo(3, NULL));
        psuit_fn.fill = NULL;
        assert(!psuit_wares(3, &l) && !strcmp(l.why, "off"));
        psuit_fn.ammo = NULL;
        assert(!psuit_ammo(3, test_psuit_suits[0].b));
        assert(psuit_lists == lists + 3 && psuit_faults == faults);
    }
    /* Each suit from its own player's things alone: three different inventories make three different lists, and a change
     * of one player's inventory changes that player's list and no other's (the user, 4 Dec: every player has an inventory
     * of its own). Slot 2 loses its launcher, mines and software; then slot 3 gains a laser like slot 2's. */
    {
        enum {
            TEXT = PSUIT_WARES * (PSUIT_ID + 12)
        };
        psuit_list l;
        static char was[3][TEXT], now[TEXT];
        static const char *slot2_less =
                "engine_gen_spacesuit_01_mk1:1,engine_gen_spacesuit_01_mk2:1,weapon_gen_spacesuit_laser_01_mk1:1,"
                "weapon_gen_spacesuit_repairlaser_01_mk1:1";
        static const char *slot3_more =
                "engine_gen_spacesuit_01_mk1:2,weapon_gen_spacesuit_demolition_01_mk1:1,weapon_gen_spacesuit_laser_01_mk1:1";
        psuit_fn.fill = test_psuit_fill;
        psuit_fn.ammo = test_psuit_ammo; /* back on after the refusals above */
        for (unsigned i = 0; i < 3; i++) {
            test_psuit_grows = test_psuit_releases = 0;
            assert(psuit_wares(slots[i], &l) && psuit_text(&l, was[i], TEXT) &&
                   !strcmp(was[i], want_wares[i]));
        }
        assert(strcmp(was[0], was[1]) && strcmp(was[0], was[2]) && strcmp(was[1], was[2]));
        const unsigned held2 = test_psuit_held[2], held3 = test_psuit_held[3];
        test_psuit_held[2] = 4; /* its EMP bombs, laser, engine and repair laser stay */
        for (unsigned i = 0; i < 3; i++) {
            test_psuit_grows = test_psuit_releases = 0;
            assert(psuit_wares(slots[i], &l) && psuit_text(&l, now, TEXT) &&
                   !strcmp(now, i ? was[i] : slot2_less) && test_psuit_releases == test_psuit_grows);
        }
        test_psuit_inventory[3][3].ware = laser;
        test_psuit_inventory[3][3].count = 1;
        test_psuit_held[3] = 4;
        for (unsigned i = 0; i < 3; i++) {
            test_psuit_grows = test_psuit_releases = 0;
            assert(psuit_wares(slots[i], &l) && psuit_text(&l, now, TEXT) &&
                   !strcmp(now, i == 0   ? slot2_less
                                : i == 1 ? slot3_more
                                         : was[2]));
        }
        test_psuit_held[2] = held2;
        test_psuit_held[3] = held3;
        assert(psuit_faults == faults);
    }
    psuit_fn = fn_was;
    pvehk_fn = groups_was;
    psuit_lists = lists;
    psuit_launchers = launchers;
    psuit_faults = faults;
    memcpy(pslots, kept, sizeof(kept));
    printf("pilot suit equipment (X4's eject: the suit macro and the loadout wares of each slot's own player, the launchers' bombs "
           "through X4's ammunition step; three inventories, three lists, one player's change no other's): slots 2, 3, 8 PASS\n");
}

/* The seating's menu and the conversation of now (players/slots/pilot_death.h pvehk_menu): a seat change of slot k with another
 * player's conversation running opens no menu on any client and cancels nothing; with slot k's own conversation every
 * client cancels it and client k opens the menu; without a conversation, or from another caller, as before. */
static unsigned test_pvmc_opened, test_pvmc_cancels;
static void *test_pvmc_cancelled;
static void test_pvmc_original(void *name) {
    (void)name;
    ++test_pvmc_opened;
}
static unsigned char test_pvmc_cancel(void *manager, unsigned char force) {
    assert(!force);
    test_pvmc_cancelled = manager;
    ++test_pvmc_cancels;
    return 1;
}
static void test_pvehk_menu_conversation(void) {
    unsigned char *const base_was = pnat_base;
    const unsigned scope_was = pstk_scope_slot, capture_was = pstk_capture_slot;
    const int cvo_armed_was = cvo_armed, conv_was = pvehk_menu_conv;
    const unsigned cvo_owner_was = cvo_owner;
    static __attribute__((aligned(16))) unsigned char manager[0x200];
    uint64_t set_was, manager_was;
    pnat_base = image;
    memcpy(&set_was, X4B(pnat_base, CONV_SET), 8);
    memcpy(&manager_was, X4B(pnat_base, CONV_MANAGER), 8);
    const uint64_t set = 1;
    unsigned char *const m = manager;
    memcpy(X4B(pnat_base, CONV_SET), &set, 8);
    memcpy(X4B(pnat_base, CONV_MANAGER), &m, 8);
    int state = 4;
    memcpy(manager + 0x1a0, &state, 4);
    pvehk_menu_original = test_pvmc_original;
    conv_cancel_override = test_pvmc_cancel;
    pvehk_menu_site_test = 1;
    pvehk_menu_conv = 1;
    pvehk_menus_shown = pvehk_menus_kept = pvehk_menu_conv_kept = pvehk_menu_conv_cancelled = 0;
    cvo_armed = 1;
    cvo_owner = 1;
    /* Player 2 is seated (slot 2's scope) while player 1 talks: no client opens the menu, nobody cancels. */
    pstk_scope_slot = 2;
    pstk_capture_slot = 2;
    pvehk_menu(NULL);
    pstk_capture_slot = 1;
    pvehk_menu(NULL);
    assert(!test_pvmc_opened && !test_pvmc_cancels && pvehk_menu_conv_kept == 2 && pvehk_menus_kept == 2);
    cvo_owner = 0;
    pstk_capture_slot = 2;
    pvehk_menu(NULL);
    assert(!test_pvmc_opened && pvehk_menu_conv_kept == 3); /* nobody's: slot 1's */
    /* Player 2's own conversation: every client cancels it, client 2 opens the menu. */
    cvo_owner = 2;
    pstk_capture_slot = 2;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 1 && test_pvmc_cancels == 1 && test_pvmc_cancelled == manager &&
           pvehk_menus_shown == 1);
    pstk_capture_slot = 1;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 1 && test_pvmc_cancels == 2 && pvehk_menu_conv_cancelled == 2);
    /* Player 1 seated outside any scope during its own conversation (nobody's: slot 1's). */
    cvo_owner = 0;
    pstk_scope_slot = 0;
    pstk_capture_slot = 0;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 2 && test_pvmc_cancels == 3);
    /* Idle manager, the rule off, another caller: as before. */
    state = 1;
    memcpy(manager + 0x1a0, &state, 4);
    cvo_owner = 1;
    pstk_scope_slot = 2;
    pstk_capture_slot = 2;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 3 && test_pvmc_cancels == 3);
    state = 4;
    memcpy(manager + 0x1a0, &state, 4);
    pvehk_menu_conv = 0;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 4 && test_pvmc_cancels == 3);
    pvehk_menu_conv = 1;
    pvehk_menu_site_test = 0;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 5 && test_pvmc_cancels == 3);
    {
        uint64_t none = 0;
        pvehk_menu_site_test = 1;
        memcpy(X4B(pnat_base, CONV_SET), &none, 8);
        pvehk_menu(NULL);
        assert(test_pvmc_opened == 6 && test_pvmc_cancels == 3);
    } /* the conversation system not up */
    assert(pvehk_menu_conv_kept == 3 && pvehk_menu_conv_cancelled == 3);
    memcpy(X4B(pnat_base, CONV_SET), &set_was, 8);
    memcpy(X4B(pnat_base, CONV_MANAGER), &manager_was, 8);
    pvehk_menu_original = NULL;
    conv_cancel_override = NULL;
    pvehk_menu_site_test = -1;
    pvehk_menu_conv = conv_was;
    pvehk_menus_shown = pvehk_menus_kept = pvehk_menu_conv_kept = pvehk_menu_conv_cancelled = 0;
    cvo_armed = cvo_armed_was;
    cvo_owner = cvo_owner_was;
    pstk_scope_slot = scope_was;
    pstk_capture_slot = capture_was;
    pnat_base = base_was;
    printf("seating menu and conversation: another player's conversation kept on every client, the seated player's own "
           "cancelled on every client, else as before PASS\n");
}

static void test_pvehk_menu_undock(void) {
    const unsigned scope_was = pstk_scope_slot, capture_was = pstk_capture_slot;
    const int conv_was = pvehk_menu_conv;
    assert(pvehk_menu_site(0x71b514u)); /* return from the undock menu call */
    assert(!pvehk_menu_site(PVEHK_MENU_UNDOCK) && !pvehk_menu_site(PVEHK_MENU_UNDOCK_END));
    assert(pvehk_menu_site(0x70df36u) && pvehk_menu_site(0x71682cu) &&
           pvehk_menu_site(X4_PLAYER_DOCKED_SEAT_MENU_RETURN)); /* the seating's */
    assert(!pvehk_menu_site(0x122d4c9u) &&
           !pvehk_menu_site(0x1b59c2u)); /* this PC's own key (OnInputAction), Lua's */
    pvehk_menu_original = test_pvmc_original;
    pvehk_menu_site_test = 1;
    pvehk_menu_conv = 0;
    test_pvmc_opened = 0;
    pvehk_menus_shown = pvehk_menus_kept = 0;
    for (unsigned client = 1; client <= 8; client++) {
        pstk_scope_slot = 0;
        pstk_capture_slot = client;
        pvehk_menu(NULL);
    }
    assert(test_pvmc_opened == 1 && pvehk_menus_shown == 1 && pvehk_menus_kept == 7);
    pstk_scope_slot = 0;
    pstk_capture_slot = 0;
    pvehk_menu(NULL);
    assert(test_pvmc_opened == 2); /* a slot-less session */
    pvehk_menu_original = NULL;
    pvehk_menu_site_test = -1;
    pvehk_menu_conv = conv_was;
    test_pvmc_opened = 0;
    pvehk_menus_shown = pvehk_menus_kept = 0;
    pstk_scope_slot = scope_was;
    pstk_capture_slot = capture_was;
    printf("undock key's fast travel menu: a site of the menu rule, slot 1's key opens it on client 1 of 8 only PASS\n");
}

/* Regression: pdeath_release_held accepts and dispatches all replay handlers (stock flight, pilot_foot
 * walking states under the session clock, walking ranges, and split mouselook ranges skipping the camera handler),
 * while staying fail-closed on genuinely foreign handlers and when pilot_foot is unarmed. */
static struct {
    unsigned stock_state, foot_state, foot_range, camera_range, foreign_state;
    int last_stock_id, last_foot_state_id, last_foot_range_ids[4];
    unsigned char last_stock_val, last_foot_state_val;
    float last_foot_range_vals[4];
    double foot_state_clock_seen;
} test_prh;
static int test_prh_time(double *out) {
    *out = 4102.95;
    return 1;
}
static void test_prh_stock_state(int id, unsigned char v) {
    ++test_prh.stock_state;
    test_prh.last_stock_id = id;
    test_prh.last_stock_val = v;
}
static void test_prh_foot_state(int id, unsigned char v) {
    ++test_prh.foot_state;
    test_prh.last_foot_state_id = id;
    test_prh.last_foot_state_val = v;
    memcpy(&test_prh.foot_state_clock_seen, X4B(pnat_base, PFOOT_REAL_TIME), 8);
}
static void test_prh_foot_range(int id, float v) {
    if (test_prh.foot_range < 4) {
        test_prh.last_foot_range_ids[test_prh.foot_range] = id;
        test_prh.last_foot_range_vals[test_prh.foot_range] = v;
    }
    ++test_prh.foot_range;
}
static void test_prh_camera_range(int id, float v) {
    (void)id;
    (void)v;
    ++test_prh.camera_range;
}
static void test_prh_foreign_state(int id, unsigned char v) {
    (void)id;
    (void)v;
    ++test_prh.foreign_state;
}
static void test_pdeath_release_held_foot(void) {
    unsigned char *const base_was = pnat_base;
    unsigned char *const input_was = pnat_input;
    const pnat_fns fn_was = pnat_fn;
    const int foot_was = pfoot_armed;
    CRITICAL_SECTION *const lock_was = pfoot_time_lock;
    const LONG64 clock_was = pfoot_clock_calls;
    const unsigned nodes_was = test_pnat_node_count;
    const void *stk_ptrs_was[PSTK_HANDLERS];
    const void *foot_ptrs_was[3];
    unsigned char held_was[2][512];
    memcpy(stk_ptrs_was, pstk_handler_ptrs, sizeof(stk_ptrs_was));
    memcpy(foot_ptrs_was, pfoot_handler_ptrs, sizeof(foot_ptrs_was));
    memcpy(held_was, pdeath_held, sizeof(held_was));

    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    static __attribute__((aligned(16))) unsigned char input[0x6500];
    memset(input, 0, sizeof(input));
    unsigned char *map = input + 0x63e0;
    for (unsigned kind = 0; kind < 3; kind++) {
        pnat_node *h = (pnat_node *)(map + 0x40 * kind);
        memset(h, 0, 0x40);
        h->parent = h;
    }
    test_pnat_node_count = 0;
    /* Stock flight state 0xd, walking state 0x1a, walking range 0xd, mouselook ranges 7 & 8 (walking + camera). */
    test_pnat_insert(map + 0x40 * PSTK_STATE, 0xd, (void *)test_prh_stock_state);
    test_pnat_insert(map + 0x40 * PSTK_STATE, 0x1a, (void *)test_prh_foot_state);
    test_pnat_insert(map + 0x40 * PSTK_RANGE, 0xd, (void *)test_prh_foot_range);
    test_pnat_insert(map + 0x40 * PSTK_RANGE, 7, (void *)test_prh_foot_range);
    test_pnat_insert(map + 0x40 * PSTK_RANGE, 7, (void *)test_prh_camera_range);
    test_pnat_insert(map + 0x40 * PSTK_RANGE, 8, (void *)test_prh_foot_range);
    test_pnat_insert(map + 0x40 * PSTK_RANGE, 8, (void *)test_prh_camera_range);
    /* A genuinely foreign handler on state 2. */
    test_pnat_insert(map + 0x40 * PSTK_STATE, 2, (void *)test_prh_foreign_state);

    pnat_base = region;
    pnat_input = input;
    pnat_fn.time = test_prh_time;
    pfoot_time_lock = NULL;
    pfoot_armed = 1;
    memset(pstk_handler_ptrs, 0, sizeof(pstk_handler_ptrs));
    pstk_handler_ptrs[1] = (void *)test_prh_stock_state;
    pfoot_handler_ptrs[0] = (void *)test_prh_foot_state;
    pfoot_handler_ptrs[1] = (void *)test_prh_foot_range;
    pfoot_handler_ptrs[2] = NULL;
    memset(pdeath_held, 0, sizeof(pdeath_held));
    memset(&test_prh, 0, sizeof(test_prh));

    const double real_before = 12.25;
    memcpy(X4B(pnat_base, PFOOT_REAL_TIME), &real_before, 8);

    /* Exact reported held state: mouselook ranges 7 (-6.0f) and 8 (+0.5f) left held after walking on foot,
     * plus walking state 0x1a, walking range 0xd, and stock state 0xd. */
    const pstk_event evs[] = {
            {PSTK_STATE, 0xd, 1u},
            {PSTK_STATE, 0x1a, 1u},
            {PSTK_RANGE, 7, 0xc0c00000u},
            {PSTK_RANGE, 8, 0x3f000000u},
            {PSTK_RANGE, 0xd, 0x3f800000u},
    };
    for (unsigned i = 0; i < sizeof(evs) / sizeof(*evs); i++) {
        pdeath_note(&evs[i]);
    }
    assert(pdeath_held[0][0xd] == 1 && pdeath_held[0][0x1a] == 1 && pdeath_held[1][7] == 1 &&
           pdeath_held[1][8] == 1 && pdeath_held[1][0xd] == 1);

    const LONG64 clock_before = pfoot_clock_calls;
    assert(pdeath_release_held() == 1);
    assert(!pdeath_held[0][0xd] && !pdeath_held[0][0x1a] && !pdeath_held[1][7] && !pdeath_held[1][8] &&
           !pdeath_held[1][0xd]);
    assert(test_prh.stock_state == 1 && test_prh.last_stock_id == 0xd && test_prh.last_stock_val == 0);
    assert(test_prh.foot_state == 1 && test_prh.last_foot_state_id == 0x1a && test_prh.last_foot_state_val == 0 &&
           test_prh.foot_state_clock_seen == 4102.95 && pfoot_clock_calls == clock_before + 1);
    {
        double real_after = 0;
        memcpy(&real_after, X4B(pnat_base, PFOOT_REAL_TIME), 8);
        assert(real_after == real_before);
    }
    assert(test_prh.foot_range == 3 && test_prh.camera_range == 0 && test_prh.foreign_state == 0);
    assert(test_prh.last_foot_range_ids[0] == 7 && test_prh.last_foot_range_vals[0] == 0.0f &&
           test_prh.last_foot_range_ids[1] == 8 && test_prh.last_foot_range_vals[1] == 0.0f &&
           test_prh.last_foot_range_ids[2] == 0xd && test_prh.last_foot_range_vals[2] == 0.0f);

    /* Fail closed on a genuinely foreign handler. */
    {
        const pstk_event foreign = {PSTK_STATE, 2, 1u};
        pdeath_note(&foreign);
        assert(pdeath_release_held() == 0 && pdeath_held[0][2] == 1 && test_prh.foreign_state == 0);
        pdeath_held[0][2] = 0;
    }

    /* Fail closed on mouselook range 7 when pilot_foot is unarmed. */
    {
        const pstk_event look = {PSTK_RANGE, 7, 0xc0c00000u};
        pfoot_armed = 0;
        pdeath_note(&look);
        assert(pdeath_release_held() == 0 && pdeath_held[1][7] == 1 && test_prh.foot_range == 3 &&
               test_prh.camera_range == 0);
        pdeath_held[1][7] = 0;
    }

    VirtualFree(region, 0, MEM_RELEASE);
    pnat_base = base_was;
    pnat_input = input_was;
    pnat_fn = fn_was;
    pfoot_armed = foot_was;
    pfoot_time_lock = lock_was;
    pfoot_clock_calls = clock_was;
    test_pnat_node_count = nodes_was;
    memcpy(pstk_handler_ptrs, stk_ptrs_was, sizeof(stk_ptrs_was));
    memcpy(pfoot_handler_ptrs, foot_ptrs_was, sizeof(foot_ptrs_was));
    memcpy(pdeath_held, held_was, sizeof(held_was));
    printf("pilot death held release: stock flight, pilot_foot walking state under session clock, "
           "walking range, split mouselook skipping camera handler, fail-closed on foreign/unarmed PASS\n");
}
