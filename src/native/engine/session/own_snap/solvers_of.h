#ifndef OWN_SNAP_SOLVERS_OF_H
#define OWN_SNAP_SOLVERS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- The motion solver of a player's controller ----
 * The controller of a ship a player flies has a motion solver of its own (PCSV, 100 KB), which goes on from what it did in the
 * steps before. Every piece and every turn tells it, but the join writes it only where a game can be joined
 * (native_gate_join_pcsv, a default of the join), so in every other game it was told and never written. MEASURED (docks09-land2,
 * 0509): right behind the puts in the steps 1,804 and 1,904 every part of player 2's ship was the same on both PCs but this one,
 * and the next look found the ship otherwise again, all eight rounds of two meetings, until the sector opened loud. Here it goes
 * in always.
 * A look says that a ship's parameters are otherwise, and not in what. So the row of a crossing begins with what the autopilot of a
 * player's ship had here right before it was put: " had=", two digits for each 16 bytes of its three parameters, and " due=", for
 * each word of the controller from when they are due (0xc0 to 0xf0). It begins with them because the ships' own fields come in
 * the order of the puts, a player's last, and those of more than three have no room.
 * Included by own_snap.h, after steers_of.h. */

/* For the row; "": no player's ship was put in this step. */
static char own_snap_had[768];
/* A player is in the ship `object`, or in one that is aboard it. */
static int own_snap_is_boarded(const unsigned char *object) {
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *const view = (const unsigned char *)x4_component_pointer(view_points[v]);
        if (view && own_snap_within(view, (uintptr_t)object)) {
            return 1;
        }
    }
    return 0;
}
/* Before the ships of `told` are put: what the autopilots of players' ships have here, behind `text`. */
static void own_snap_had_put(const join_tables *told, char *text, size_t room) {
    for (uint32_t i = 0; i < told->nparam; i++) {
        const uint64_t key = told->param[i].portable, runtime = own_snap_runtime(key);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL, *controller = NULL;
        unsigned char *const agent = ship && own_snap_is_boarded(ship) ? join_nav_agent(ship) : NULL;
        uint64_t due[7];
        uint32_t records = 0;
        join_tables own;
        memset(&own, 0, sizeof(own));
        if (agent && join_capture_param(&own, agent, key, &records) && own.nparam == 1 &&
            join_read(ship + JOIN_CONTROLLER, &controller, 8) && join_read(controller + JOIN_NAV_REFRESH, due, sizeof(due))) {
            const size_t used = strlen(text);
            snprintf(text + used, room - used, " ship=%llx", (unsigned long long)key);
            own_snap_marks_put(text, room, "had", own.param->slot, sizeof(own.param->slot), 16);
            own_snap_marks_put(text, room, "due", due, sizeof(due), sizeof(*due));
        }
        join_tables_free(&own);
    }
}

extern void x4sown_sees(uintptr_t agent, uint64_t to[4]); /* perf/sector_owner/anew.rs */
/* The same of any other ship, as many as there is room for: " was=" and its key, then two digits for each 8 bytes of how it flew
 * here in this step (NAV and NAVT), and for each 4 of what its autopilot goes by (AGENT); and what no look sees: how many
 * things it gives way to, and four digits each for these, for the pushes of its probe and for what that hit last. A look says
 * the part that is otherwise;
 * these say which number in it, when the rows of two PCs stand side by side. They matter where a ship is put round after round:
 * MEASURED (test-meets-0517, world 3), 12be1e was alike in every field behind each of seven puts, and otherwise in nav and navt in
 * the next look.
 * They stand in a row of their own, SECTOR_OWNER_WAS (native_gate_probe.lua). In that of the crossings, which begins at its first
 * ship, they were lost where no player's ship stood in front of them (MEASURED, near20-meet, 1,624: 44 ships put, none here). */
#define OWN_SNAP_WAS_ROOM 256u /* what one ship takes, at most */
static char own_snap_was[2944]; /* a log cuts a row at some 3,100 */
static void own_snap_was_put(const join_tables *told, char *text, size_t room) {
    for (uint32_t i = 0; i < told->nnav && strlen(text) + OWN_SNAP_WAS_ROOM < room; i++) {
        const uint64_t key = told->nav[i].portable, runtime = own_snap_runtime(key);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL, *controller = NULL;
        const unsigned char *const agent = ship && !own_snap_is_boarded(ship) ? join_nav_agent(ship) : NULL;
        uint32_t kind = 0;
        join_nav_rec nav;
        join_navt_rec rows;
        join_agent_rec own = {.portable = key};
        if (!agent || !join_read(ship + JOIN_CONTROLLER, &controller, 8) || !controller ||
            join_pose_form(controller, &kind) < 0 || kind != JOIN_NAV_VTABLE ||
            !join_nav_capture(ship, controller, runtime, key, &nav, &rows) || !join_agent_read(agent, &own)) {
            continue;
        }
        const size_t used = strlen(text);
        snprintf(text + used, room - used, " was=%llx", (unsigned long long)key);
        own_snap_marks_put(text, room, "nav", &nav.refresh, sizeof(nav) - offsetof(join_nav_rec, refresh), 8);
        own_snap_marks_put(text, room, "navt", rows.xyz, sizeof(rows.xyz), 8);
        own_snap_marks_put(text, room, "agent", own.value, sizeof(own) - offsetof(join_agent_rec, value), 4);
        uint64_t sees[4] = {0, 0, 0, 0};
        x4sown_sees((uintptr_t)agent, sees);
        const size_t put = strlen(text);
        snprintf(text + put, room - put, " sees=%u:%04x/%04x/%04x", (unsigned)sees[0], (unsigned)(sees[1] & 0xffffu),
                 (unsigned)(sees[2] & 0xffffu), (unsigned)(sees[3] & 0xffffu));
    }
}

/* Behind them, for as many ships as there is still room for: " able=" and the key, " set=" and what the ship can do here in this step
 * (PARAM: the slot the last pass read, the one it wrote, the autopilot's own), two digits for each 16 bytes, and for each 4 where few
 * ships are put. MEASURED why (gate27-df): one ship was otherwise in that part alone behind each of eight puts, and no row said in
 * which number. Then " kept=": 1 when X4 would ask the controller for the ship's place and speed now, for the bank stands in another
 * space than the ship (speed_of.h), and two digits for each of the six rows the controller has. No record tells these, and how far a
 * ship takes to stop is worked out from them then (READING). */
#define OWN_SNAP_ABLE_FEW 2u
static void own_snap_able_put(const join_tables *told, char *text, size_t room) {
    const size_t each = told->nparam <= OWN_SNAP_ABLE_FEW ? 4u : 16u;
    const size_t takes = 2u * sizeof(((join_param_rec *)0)->slot) / each + 64u;
    unsigned read = 0, write = 0;
    const int has_banks = join_param_selectors(&read, &write);
    for (uint32_t i = 0; i < told->nparam && strlen(text) + takes < room; i++) {
        const uint64_t key = told->param[i].portable, runtime = own_snap_runtime(key);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL;
        const unsigned char *const agent = ship && !own_snap_is_boarded(ship) ? join_nav_agent(ship) : NULL;
        uint32_t records = 0;
        join_tables own;
        memset(&own, 0, sizeof(own));
        if (agent && join_capture_param(&own, agent, key, &records) && own.nparam == 1) {
            const size_t used = strlen(text);
            snprintf(text + used, room - used, " able=%llx", (unsigned long long)key);
            own_snap_marks_put(text, room, "set", own.param->slot, sizeof(own.param->slot), each);
            unsigned char kept[OWN_SNAP_SPEED_ROWS * 16u], *controller = NULL;
            if (has_banks && join_read(ship + JOIN_CONTROLLER, &controller, 8) && controller &&
                join_read(controller + OWN_SNAP_SPEED_KEPT, kept, sizeof(kept))) {
                const unsigned char *const bank = agent + OWN_SNAP_SPEED_BANKS + (size_t)read * WORLD_NAV_BANK_BYTES;
                for (unsigned row = 0; row < OWN_SNAP_SPEED_ROWS; row++) {
                    memset(kept + 16u * row + 12u, 0, 4); /* nobody's */
                }
                own_snap_marks_put(text, room, own_snap_speed_is_kept(ship, bank) ? "kept=1" : "kept=0", kept, sizeof(kept), 16);
            }
        }
        join_tables_free(&own);
    }
}

/* ---- A pad in this PC's player's hand ----
 * X4 copies into the solver of every player's controller, in each step, whether THIS PC's player has a pad in hand (its byte
 * CTLS_SHAPE_FLAG, players/input/ctl_setpoint.h). Only the rounding of a turn asks for it, which no session does. So where one
 * player flies with a pad and another with the mouse, that byte is otherwise on the two PCs, a put holds for one step, and every
 * look would find each player's ship otherwise until its place opens loud (READING; test games have no pad). A look has it as 0. */
#define OWN_SNAP_SOLVER_PAD (0x3d0u - JOIN_PCSV_AT)
extern void x4sown_solvers_pads(uint64_t left_out);
static void own_snap_pads_out(join_tables *t) {
    uint64_t out = 0;
    for (uint32_t i = 0; i < t->npcsv; i++) {
        out += t->pcsv[i].data[OWN_SNAP_SOLVER_PAD] != 0;
        t->pcsv[i].data[OWN_SNAP_SOLVER_PAD] = 0;
    }
    x4sown_solvers_pads(out);
}

/* ---- A turn, a piece in front of it and a look say nothing of that solver ----
 * What a player does goes to every PC in the same step, and each works that player's ship out for itself, in a place with an owner
 * too. A turn or a piece (quick.h) is some steps old when the others take it in, 14 in the middle, and its owner goes on from its
 * own: so it set the solver back on the others alone, and the ship flew otherwise there from that step on; one at rest too, for the
 * solver keeps the rest of time that made no whole step, and its own clock. Of a player's ship this was all that a turn told of its
 * flight, for the way and the place are read of X4's own navigation controllers alone.
 * MEASURED (near14-meet, 0514): player 1's ship and the station X4 flies it against were alike to the last bit on both PCs in step
 * 800. A click told nine pieces, 124 KB each, and 100 of that this solver; by step 860 the ship pointed 0.0000003 otherwise on
 * PC 2, which took them in, and at PC 1, their owner, it had not moved. It stayed so for 900 steps, until the players met. That the
 * heading comes from the solver alone is not measured: it is the only thing of its flight that was put.
 * A crossing tells it as before, and so does the put of a meeting: that goes in on every PC. A look that asks what they have (sums.h)
 * names it still.
 * Not covered: a player who ends their autopilot while they are alone in their place. X4 keeps the controller while the autopilot
 * flies, and whether its solver goes on meanwhile the same on every PC no game has shown (share-docks' question). */
extern void x4sown_solvers_left(uint64_t left_out);
static void own_snap_flown_out(join_tables *t) {
    x4sown_solvers_left(t->npcsv);
    t->npcsv = 0;
    t->npbnk = 0; /* the same of its autopilot's two banks */
}

/* ---- Where a player's ship is and how fast, for its autopilot ----
 * A ship's autopilot has that twice, in two banks that change places in each step. Of all other ships they go with the controller's
 * record (NAV, NAVT); a player's ship has another controller, and of it nobody told them: only a join does (PBNK). Yet what a
 * crossing does goes by them: the controller gets its place and speed from the read bank (speed_of.h, which takes it for told), X4
 * turns these into the new space, and what the ship can fly and how far it takes to stop are worked out from them behind it all
 * (powers_of.h). So each PC did it from its own bank, that of another step than the state that was told.
 * MEASURED (kit 0527, four gate games, both logs): of 16 crossings of players' ships two were put down otherwise on the two PCs, in what the
 * ship can fly and how far it takes to stop and in no other part: player 2's in gate27-ap, step 2,964 (196 m and 199 m), and in gate27-ep,
 * 3,105, each a short time after its autopilot was switched off in a sector with an owner; gate30-ap parted by it in 2,965 (85 m and 120 m).
 * A ship flown by hand all the way had them alike. READ, and not seen in a row: that the banks are what was otherwise. While the
 * autopilot flies there, each PC's pathing writes its own, and by hand they go on from these.
 * So a crossing and a put tell them, and every PC takes them in. No turn and no piece in front of one has them: what is said above
 * of the solver holds for them, too. A look has of them where the ship is and how fast (sums.h, `own_snap_sum_helms`). */
extern void x4sown_helm_banks_put(uint32_t told, uint64_t other, uint64_t left, uint64_t sum);
/* Those of `told` went in, and join_pbnk_written, _equal and _unmapped were so many before. One that was neither written nor the
 * same is left, also when nothing was asked to take it in. */
static void own_snap_helms_count(const join_tables *told, uint64_t written, uint64_t equal, uint64_t unmapped) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < told->npbnk; i++) {
        sum += own_snap_bytes((const unsigned char *)&told->pbnk[i], sizeof(told->pbnk[i]), told->pbnk[i].portable);
    }
    if (told->npbnk) {
        const uint64_t other = join_pbnk_written - written, in = other + (join_pbnk_equal - equal);
        x4sown_helm_banks_put(told->npbnk, other, told->npbnk - in + (join_pbnk_unmapped - unmapped), sum);
    }
}

/* ---- The solver of a controller, for the log of a test ----
 * perf/sector_owner/stepped.rs Doors: what it does stands there. It is read here because the library takes the C half of
 * join_world, and Rust has no way into that. */
typedef struct {
    const unsigned char *(*solver)(const unsigned char *controller);
} own_snap_stepped_doors;
extern void x4sown_stepped_by(const own_snap_stepped_doors *doors);
_Static_assert(JOIN_SOLVER_BYTES == 0x18f60u, "stepped.rs SOLVER_BYTES");
static const unsigned char *own_snap_solver_read(const unsigned char *controller) {
    join_solver_rec *const r = &join_solver_scratch;
    memset(r, 0, sizeof(*r));
    if (!join_solver_fill(r, controller + JOIN_PCSV_AT)) {
        return NULL;
    }
    r->data[OWN_SNAP_SOLVER_PAD] = 0;
    return r->data;
}

/* ---- The solver of a ship's autopilot that its owner has not ----
 * An autopilot has a motion solver of the same kind, from the first step X4 steers the ship, and keeps it while the ship flies
 * straight. One that is told is made and written here; that the owner has none was told by nothing, and one that was here stayed.
 * MEASURED (kit 0510): so with three of the 26 ships that crossed with one (test-goon-0510 16,635 and 18,092, near10-long 30,113).
 * X4 goes on with a solver that is there, with its clock and what it kept, and begins a missing one at nothing (READING,
 * JOIN_SOLVER_PREPARE): once the ship is steered in a place everybody works out it would fly otherwise on one PC. And no put made the
 * two alike, so a look could find that ship otherwise in every round. No game has shown harm by it yet.
 * So X4's own function lets it go, as X4 does when a model needs none any longer. */
typedef void (*own_snap_solver_fn)(void *);
#define OWN_SNAP_SOLVER_END 0xe967c0u
/* How it begins: the same in both builds of X4. */
static const uint64_t own_snap_solver_begin[3] = {0x8b4820ec83485340ull, 0xd98b4800000f8081ull,
                                                  0x7c89483d74c08548ull};

/* The solver of `agent` goes; 0: this is not X4's function for it. */
static int own_snap_solver_end_x4(unsigned char *agent) {
    unsigned char *const end = X4P(OWN_SNAP_SOLVER_END);
    uint64_t is[3];
    if (!join_read(end, is, sizeof(is)) || memcmp(is, own_snap_solver_begin, sizeof(is))) {
        return 0;
    }
    ((own_snap_solver_fn)(void *)end)(agent);
    return 1;
}
/* As a test replaces it. */
static int (*own_snap_solver_end)(unsigned char *) = own_snap_solver_end_x4;

/* `told` has a solver of the ship `key`. */
static int own_snap_solver_told(const join_tables *told, uint64_t key) {
    for (uint32_t i = 0; i < told->nsolver; i++) {
        if (told->solver[i].portable == key) {
            return 1;
        }
    }
    return 0;
}
/* Behind a crossing or a put: of the autopilots `told`, those that have a solver here and none at the owner. Told are all, but of
 * more ships that fly straight than a reading takes. */
static void own_snap_solvers_end(const join_tables *told) {
    uint64_t ended = 0, stay = 0;
    for (uint32_t i = 0; i < told->nagent && told->nsolver < JOIN_SOLVER_DORMANT; i++) {
        const uint64_t key = told->agent[i].portable;
        const uint64_t runtime = own_snap_solver_told(told, key) ? 0 : own_snap_runtime(key);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL;
        unsigned char *const agent = ship ? join_nav_agent(ship) : NULL, *solver = NULL;
        if (agent && join_read(agent + JOIN_AGENT_SOLVER, &solver, 8) && solver) {
            const int went = own_snap_solver_end(agent);
            ended += went != 0;
            stay += went == 0;
        }
    }
    x4sown_solvers_ended(ended, stay);
}

/* ---- Which word of an autopilot's solver is otherwise ----
 * MEASURED (s5-0562-18-far-resync, 0562): a ship was unlike in its solver alone behind each of three puts, and no row said in which
 * of its 12,780 words. Into the row of a crossing, for the ship `key` with the autopilot `agent`: " solver=", two digits for each
 * 3,408 bytes of its record; " curve=", a letter for each word of what it keeps of a curve (join_solver_curved): 0 nothing there,
 * m an address of this process, g one where it has no memory any more; and " stray=", where the first word of the record is marked
 * that is of no list and no curve. */
#define OWN_SNAP_SOLVER_EACH 3408u
_Static_assert(JOIN_SOLVER_BYTES % OWN_SNAP_SOLVER_EACH == 0, "a part of the solver is in no mark");
static void own_snap_solver_row(const join_tables *t, uint64_t key, const unsigned char *agent, char *text, size_t room) {
    uint32_t i = 0;
    while (i < t->nsolver && t->solver[i].portable != key) {
        i++;
    }
    if (i == t->nsolver) {
        return;
    }
    own_snap_marks_put(text, room, "solver", t->solver[i].data, JOIN_SOLVER_BYTES, OWN_SNAP_SOLVER_EACH);
#ifndef X4MP_RUST_JOIN_WORLD
    static const uint32_t from[3] = {JOIN_SOLVER_CURVE, JOIN_SOLVER_PATH, JOIN_SOLVER_KNOWN};
    const unsigned char *solver = NULL;
    uint64_t own[JOIN_SOLVER_BLOCKS] = {0}, q[3] = {0};
    char curve[9] = "--------";
    const int is_there = agent && join_read(agent + JOIN_AGENT_SOLVER, &solver, 8) && solver;
    for (unsigned n = 0; is_there && n < 8u; n++) {
        const unsigned list = n < 2u ? 0 : 1u + (n - 2u) / 3u, word = n < 2u ? n : (n - 2u) % 3u;
        if (join_read(solver + from[list] + 8u * word, q, 8)) {
            curve[n] = (char)(!q[0] ? '0' : JOIN_HEAPISH(q[0]) && join_mapped(q[0]) ? 'm' : 'g');
        }
    }
    join_solver_listed(own);
    join_solver_curved(own, t->solver[i].kind);
    uint32_t stray = 0;
    for (uint32_t at = 0; at < JOIN_SOLVER_BYTES && !stray; at += 8u) {
        memcpy(q, t->solver[i].data + at, 8);
        stray = q[0] == JOIN_SOLVER_HEAP && !(own[at / 512u] >> (at / 8u % 64u) & 1u) ? at : 0;
    }
    const size_t used = strlen(text);
    snprintf(text + used, room - used, " curve=%s/%x stray=%x", curve, (unsigned)t->solver[i].kind, (unsigned)stray);
#else
    (void)agent;
#endif
}

/* join_rx.t goes into the running world: of a ship that `crosses` or is put once more, or of a turn. 0: it could not. */
static int own_snap_admit(int crosses) {
    const int is_on = join_pcsv_on, docks_on = join_undk_on;
    const uint64_t helms = join_pbnk_written, helms_same = join_pbnk_equal, helms_lack = join_pbnk_unmapped;
    if (crosses) {
        own_snap_had_put(&join_rx.t, own_snap_had, sizeof(own_snap_had));
        own_snap_was_put(&join_rx.t, own_snap_was, sizeof(own_snap_was));
        own_snap_able_put(&join_rx.t, own_snap_was, sizeof(own_snap_was));
    }
    join_pcsv_on = join_undk_on = 1;
    const int admitted = join_admit_world();
    join_pcsv_on = is_on;
    join_undk_on = docks_on;
    if (admitted) {
        own_snap_helms_count(&join_rx.t, helms, helms_same, helms_lack);
        x4sown_solvers_put(crosses, join_pcsv_written, join_pcsv_equal, join_pcsv_missing + join_pcsv_shape);
        x4sown_does_put(own_snap_does_made, own_snap_does_left,
                        join_rx.t.nundk ? join_undk_missing + join_undk_unmapped + join_dockp_missing + join_dockp_unmapped : 0);
        if (join_rx.t.nundk) {
            x4sown_lines_put(join_lines_taken, join_lines_else);
        }
    }
    if (admitted && crosses) {
        own_snap_solvers_end(&join_rx.t);
    }
    return admitted;
}
#endif
#endif
