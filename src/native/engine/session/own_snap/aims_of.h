#ifndef OWN_SNAP_AIMS_OF_H
#define OWN_SNAP_AIMS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Whom a gun aims at, how far it is with that, and which way it is turned ----
 * In an owned sector the guns work at the owner alone. There a turret chooses whom it shoots at, once every second or two,
 * from the lists a script gave its ship, and keeps that target until it is gone; it turns to it a little in every step. On
 * the other PCs it aims at whom it aimed at when the sector got its owner, or at nobody, with its barrels the way they
 * were. From the hand-over on it works on every PC, and shoots at another ship there (MEASURED in the two saves of
 * s77-first: three turrets with another target; the lists and the turning: READING).
 * So with a turn that closes the sector, and with a ship told once more or crossing, goes for each gun of a ship or a
 * station its shoot controller: of which kind it is, its target or its targets, since when, how well it has it, what it
 * worked out last; and its joints when they are not at rest. And for each ship and station what its guns may shoot at, for
 * each of the ten things a gun can be set to. A gun's own record (drives_of.h) says which kind of controller it has, none
 * too, and has one number for all of this, so that every look at a ship, and a sector's row, sees when it is otherwise.
 * A controller of a player's is left alone: its trigger is common input, and every PC makes it by itself. Who is meant goes
 * by the name all PCs know. X4 makes, sets and takes away the controllers and the lists itself; nothing is posted by that,
 * no die is thrown and no object made (READING). A target this PC does not have is counted, and the gun has none here then:
 * it chooses anew with its next mode update.
 * A missile goes out of a ship's or a station's list on every PC before the list is told (own_snap_aim_lists_clear).
 * X4MP_SECTOR_AIMS=0 (unset: 1): none of it, as before. Every client needs the same.
 * Not covered: the part of a target a script aims at (no save has it either, and no maker of X4's sets it: counted), a
 * gun's heat (heats_of.h has it), and the sound of a beam that stops because its gun has another target.
 * Included by drives_of.h. */

/* Such a gun, or such lists, have some words, and these records in a row, in the place of an engine's
 * (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    uint64_t words[5];
    uint32_t place, mark; /* the first's place among them, and from bit 16 on how many there are; OWN_SNAP_AIM_MARK */
    uint64_t last;        /* the sixth */
} own_snap_aim_rec;
#define OWN_SNAP_AIM_MARK 5u
#define OWN_SNAP_AIM_EACH 6u
#define OWN_SNAP_AIM_RECORDS 200u
#define OWN_SNAP_AIM_WORDS (OWN_SNAP_AIM_RECORDS * OWN_SNAP_AIM_EACH)
_Static_assert(sizeof(own_snap_aim_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_aim_rec, mark) == offsetof(own_snap_drive_rec, on),
               "own_snap_aim_rec: the same place in a piece, and known by its mark");

/* What the words are of: a gun's controller, or a ship's or a station's lists. In the first word, with, for a gun, the
 * number of its joints from bit 8 on, that of its further targets from bit 16, the controller's three flags from bit 32 and
 * that it is charged from bit 56. */
enum {
    OWN_SNAP_AIM_NONE,
    OWN_SNAP_AIM_BASIC,
    OWN_SNAP_AIM_LARGE,
    OWN_SNAP_AIM_SEVERAL,
    OWN_SNAP_AIM_PLAYERS, /* a player's, or one we do not know */
    OWN_SNAP_AIM_LISTS
};
#define OWN_SNAP_AIM_KIND 0xffu
#define OWN_SNAP_AIM_FIXED 14u /* words of every controller, the first one among them */
typedef struct {
    uint32_t n;    /* words */
    uint32_t left; /* what is not among them: a target without a name, or without room, and a part aimed at */
    uint64_t words[OWN_SNAP_AIM_WORDS];
} own_snap_aim;

/* U::Weapon's controller, and U::BasicShootController, which all others begin with (port_owner_level.facts). */
#define OWN_SNAP_AIM_CONTROLLER 0x318u
#define OWN_SNAP_AIM_TARGET 0x10u /* a counted pointer */
#define OWN_SNAP_AIM_PART 0x18u
#define OWN_SNAP_AIM_HOW 0x60u    /* what it worked out last, 32 bytes */
#define OWN_SNAP_AIM_HAS 0x30u    /* how well it has its target (float) */
#define OWN_SNAP_AIM_CONE 0x80u   /* float */
#define OWN_SNAP_AIM_FLAGS 0x84u  /* three bytes, the last is one of its maker's */
#define OWN_SNAP_AIM_CHARGED 0x90u
#define OWN_SNAP_AIM_POINT 0xa0u   /* a large target's: 16 bytes, and a byte behind them; */
#define OWN_SNAP_AIM_POINT_IS 0xb0u
#define OWN_SNAP_AIM_TARGETS 0xa0u /* one with several: its further targets, a vector of counted pointers; */
#define OWN_SNAP_AIM_CHOSE_AT 0xb8u /* when it chose (f64), */
#define OWN_SNAP_AIM_CHOSEN 0xc0u  /* and whom, a counted pointer */
/* its times (f64): the target set, how well it has it, three it waits for, the pilot's delay among them, and charging */
static const uint32_t own_snap_aim_times[] = {0x28u, 0x38u, 0x40u, 0x48u, 0x50u, 0x58u, 0x88u};
_Static_assert(OWN_SNAP_AIM_FIXED == 2u + sizeof(own_snap_aim_times) / sizeof(own_snap_aim_times[0]) + 4u + 1u,
               "the first word, the target, the times, what it worked out, and two floats");
/* A controller of a kind: its bytes. */
static const uint32_t own_snap_aim_bytes[] = {0, 0xa0u, 0xc0u, 0xd0u};
/* U::Defensible: what its guns may shoot at: whose it is, for each of ten modes a list (a vector of counted pointers, on
 * the heap) and one before all others, and with which gun X4 goes on (0x4f0bc0). */
#define OWN_SNAP_AIM_HOLDER_CLASS 0x23u
#define OWN_SNAP_AIM_LISTS_AT 0x6b0u
#define OWN_SNAP_AIM_LISTS_BYTES 0xb0u
#define OWN_SNAP_AIM_MODES 10u
#define OWN_SNAP_AIM_FIRST 0x50u /* the one before all others of mode 1 is 8 bytes behind this */
#define OWN_SNAP_AIM_CURSOR 0xa8u
/* A list has no more names than this. X4 frees a vector of 4 KB and more another way than it was made here (0x31da50). */
#define OWN_SNAP_AIM_LIST_MOST 500u

static int own_snap_aims_want = -1;
static int own_snap_aims_on(void) {
    return own_snap_env_flag("X4MP_SECTOR_AIMS", &own_snap_aims_want, 1);
}

/* Since the start, on a PC that was told: guns, and lists, */
static uint64_t own_snap_aims_told;
/* guns that got another target than they had here, */
static uint64_t own_snap_aims_given;
/* that aim at nobody any more, */
static uint64_t own_snap_aims_cleared;
/* targets that are not here, or a controller or a list that could not be made: has to stay 0, */
static uint64_t own_snap_aims_lost;
/* guns with more joints on their way than they have here: has to stay 0. X4 makes a gun's joints when somebody comes near it,
 * so such a one is not near anybody on this PC yet, and the next look finds its ship unlike, */
static uint64_t own_snap_aims_stiff;
/* ships and stations whose lists were otherwise. */
static uint64_t own_snap_aims_lists;
/* And on the PC that tells: what `own_snap_aim.left` counts. */
static uint64_t own_snap_aims_left;

/* X4's own functions for it. */
static void own_snap_aim_make_native(unsigned kind, unsigned char *controller, unsigned char *target,
                                     unsigned char *const *others, uint32_t n, unsigned char flag, float cone) {
    if (kind == OWN_SNAP_AIM_SEVERAL) {
        unsigned char *const *const list[2] = {others, others + n};
        ((void (*)(void *, unsigned char *const *, const void *, unsigned char, float))(void *)X4P(
                X4_RVA_GUN_CONTROLLER_MAKE_SEVERAL))(controller, &target, list, flag, cone);
        return;
    }
    ((void (*)(void *, unsigned char *const *, unsigned char, float))(void *)X4P(X4_RVA_GUN_CONTROLLER_MAKE))(
            controller, &target, flag, cone);
}
static void own_snap_aim_set_native(unsigned char *gun, unsigned char *controller) {
    ((void (*)(void *, void *))(void *)(X4P(X4_RVA_WEAPON_SET_CONTROLLER)))(gun, controller);
}
/* The controller aims at `target` no longer (its own function, vtable +0xc0), and it goes. */
static void own_snap_aim_drop_native(unsigned char *gun, unsigned char *controller, unsigned char *target) {
    uintptr_t vtable;
    void (*drops)(void *, void *, void *);
    memcpy(&vtable, controller, 8);
    memcpy(&drops, (const void *)(vtable + 0xc0), 8);
    drops(controller, gun, target);
}
static void own_snap_aim_stop_native(unsigned char *gun) {
    ((void (*)(void *))(void *)(X4P(X4_RVA_WEAPON_STOP_SHOOTING)))(gun);
}
/* The list of `mode` is `list` (it takes the memory over and gives back what it had), and `first` goes before all. */
static void own_snap_aim_list_native(unsigned char *lists, uintptr_t list[3], unsigned char *first,
                                     uint32_t mode) {
    ((void (*)(void *, void *, void *, char, char, int))(void *)X4P(X4_RVA_GUN_LISTS_SET))(lists, list, first, 0,
                                                                                           1, (int)mode);
}
/* A list's memory and what it counts go. */
static void own_snap_aim_list_free_native(uintptr_t list[3]) {
    ((void (*)(void *))(void *)(X4P(X4_RVA_GUN_LISTS_FREE_LIST)))(list);
}
static void own_snap_aim_free_native(void *memory) {
    ((void (*)(void *))(void *)(X4P(X4_RVA_MEMORY_FREE)))(memory);
}
/* A test has its own. */
static struct {
    void (*make)(unsigned, unsigned char *, unsigned char *, unsigned char *const *, uint32_t, unsigned char,
                 float);
    void (*set)(unsigned char *, unsigned char *);
    void (*drop)(unsigned char *, unsigned char *, unsigned char *);
    void (*stop)(unsigned char *);
    void (*list)(unsigned char *, uintptr_t *, unsigned char *, uint32_t);
    void (*list_free)(uintptr_t *);
    void (*lists_free)(void *);
} own_snap_aim_x4 = {own_snap_aim_make_native, own_snap_aim_set_native, own_snap_aim_drop_native,
                     own_snap_aim_stop_native, own_snap_aim_list_native, own_snap_aim_list_free_native,
                     own_snap_aim_free_native};

/* ---- What a gun, and a ship, have ---- */

static void own_snap_aim_add(own_snap_aim *a, uint64_t word) {
    if (a->n < OWN_SNAP_AIM_WORDS) {
        a->words[a->n++] = word;
    } else {
        a->left++;
    }
}
/* `bytes` (up to 32) from `at` on, 0 where they can not be read. */
static void own_snap_aim_add_from(own_snap_aim *a, const unsigned char *at, uint32_t bytes) {
    uint64_t words[4] = {0, 0, 0, 0};
    if (!join_read(at, words, bytes)) {
        memset(words, 0, sizeof(words));
    }
    for (uint32_t i = 0; i * 8u < bytes; i++) {
        own_snap_aim_add(a, words[i]);
    }
}
/* The name all PCs know of the object whose pointer is at `at`; 0: nobody. */
static uint64_t own_snap_aim_whom(own_snap_aim *a, const unsigned char *at) {
    unsigned char *object = NULL;
    if (!join_read(at, &object, 8) || !object) {
        return 0;
    }
    const uint64_t key = own_snap_hit_by(object + 8);
    a->left += !key;
    return key;
}
/* The names of those in the vector at `at`; how many. There is room left behind them for all else a gun has. */
static uint32_t own_snap_aim_all(own_snap_aim *a, const unsigned char *at) {
    uintptr_t list[2] = {0, 0};
    uint32_t n = 0;
    if (!join_read(at, list, sizeof(list)) || list[1] < list[0]) {
        return 0;
    }
    for (uintptr_t next = list[0]; next + 8u <= list[1]; next += 8u) {
        if (n >= OWN_SNAP_AIM_LIST_MOST || a->n + 3u * JOIN_IKV_JOINTS >= OWN_SNAP_AIM_WORDS) {
            a->left++;
            continue;
        }
        const uint64_t key = own_snap_aim_whom(a, (const unsigned char *)next);
        if (key) {
            own_snap_aim_add(a, key);
            n++;
        }
    }
    return n;
}
/* A joint: its value, the time of it, how fast it turns and where to. Behind the value lies nothing. */
static void own_snap_aim_joint(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    uint64_t state[3] = {0, 0, 0};
    (void)group;
    (void)joint;
    (void)join_read(at + JOIN_IKV_AT, state, JOIN_IKV_STATE);
    own_snap_aim_add((own_snap_aim *)ctx, state[0] & 0xffffffffu);
    own_snap_aim_add((own_snap_aim *)ctx, state[1]);
    own_snap_aim_add((own_snap_aim *)ctx, state[2]);
}
/* The kind of the controller at `controller`. */
static unsigned own_snap_aim_kind(const unsigned char *controller) {
    static const unsigned char kinds[] = {OWN_SNAP_AIM_BASIC, OWN_SNAP_AIM_LARGE, OWN_SNAP_AIM_PLAYERS,
                                          OWN_SNAP_AIM_SEVERAL, OWN_SNAP_AIM_PLAYERS};
    const uint32_t is = controller ? join_shoot_rva(controller, join_shoot_ctl_vt, 5u) : 0;
    for (unsigned i = 0; is && i < 5u; i++) {
        if (is == join_shoot_ctl_vt[i]) {
            return kinds[i];
        }
    }
    return controller ? OWN_SNAP_AIM_PLAYERS : OWN_SNAP_AIM_NONE;
}
/* The joints of `gun` are at rest, or it has none. */
static int own_snap_aim_rests(unsigned char *gun) {
    unsigned char *const in_place = join_gun_in_place(gun);
    unsigned char there = 1;
    return !in_place || !join_read(in_place, &there, 1) || there;
}
/* What `gun`, a weapon, aims with, into `a`: no word when there is nothing to tell. The kind of its controller. */
static unsigned own_snap_aim_of(unsigned char *gun, own_snap_aim *a) {
    unsigned char *controller = NULL;
    uint64_t targets = 0, joints = 0, flags = 0;
    unsigned char is_charged = 0;
    a->n = 1;
    a->left = 0;
    (void)join_read(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    const unsigned kind = own_snap_aim_kind(controller);
    if (kind != OWN_SNAP_AIM_NONE && kind != OWN_SNAP_AIM_PLAYERS) {
        uint32_t floats[2] = {0, 0};
        uint64_t part = 0;
        own_snap_aim_add(a, own_snap_aim_whom(a, controller + OWN_SNAP_AIM_TARGET));
        for (unsigned i = 0; i < sizeof(own_snap_aim_times) / sizeof(own_snap_aim_times[0]); i++) {
            own_snap_aim_add_from(a, controller + own_snap_aim_times[i], 8);
        }
        own_snap_aim_add_from(a, controller + OWN_SNAP_AIM_HOW, 32);
        (void)join_read(controller + OWN_SNAP_AIM_HAS, &floats[0], 4);
        (void)join_read(controller + OWN_SNAP_AIM_CONE, &floats[1], 4);
        own_snap_aim_add(a, floats[0] | (uint64_t)floats[1] << 32);
        (void)join_read(controller + OWN_SNAP_AIM_FLAGS, &flags, 3);
        (void)join_read(controller + OWN_SNAP_AIM_CHARGED, &is_charged, 1);
        a->left += join_read(controller + OWN_SNAP_AIM_PART, &part, 8) && part;
        if (kind == OWN_SNAP_AIM_LARGE) {
            unsigned char is = 0;
            own_snap_aim_add_from(a, controller + OWN_SNAP_AIM_POINT, 16);
            (void)join_read(controller + OWN_SNAP_AIM_POINT_IS, &is, 1);
            own_snap_aim_add(a, is);
        } else if (kind == OWN_SNAP_AIM_SEVERAL) {
            own_snap_aim_add_from(a, controller + OWN_SNAP_AIM_CHOSE_AT, 8);
            own_snap_aim_add(a, own_snap_aim_whom(a, controller + OWN_SNAP_AIM_CHOSEN));
            targets = own_snap_aim_all(a, controller + OWN_SNAP_AIM_TARGETS);
        }
    }
    if (!own_snap_aim_rests(gun)) {
        const uint32_t before = a->n;
        (void)join_ikv_walk(gun, own_snap_aim_joint, a);
        joints = (a->n - before) / 3u;
        if (joints > 0xffu) { /* no gun of X4's has so many */
            a->left += (uint32_t)joints;
            a->n = before;
            joints = 0;
        }
    }
    a->words[0] = kind | joints << 8 | targets << 16 | flags << 32 | (uint64_t)is_charged << 56;
    if (a->n == 1u) {
        a->n = 0;
    }
    return kind;
}
/* What the guns of `holder`, a ship or a station, may shoot at, into `a`: one word when it has no lists, */
static void own_snap_aim_lists_of(const unsigned char *holder, own_snap_aim *a) {
    unsigned char *lists = NULL;
    a->words[0] = OWN_SNAP_AIM_LISTS;
    a->n = 1;
    a->left = 0;
    if (!join_read(holder + OWN_SNAP_AIM_LISTS_AT, &lists, 8) || !lists) {
        return;
    }
    /* else with which gun X4 goes on, and for each mode that has any: which, how many, whom before all others, whom. X4 has
     * the one before all others in the list, too, and counts it there alone: one that is not among the names is none. */
    own_snap_aim_add_from(a, lists + OWN_SNAP_AIM_CURSOR, 8);
    for (uint32_t mode = 1; mode <= OWN_SNAP_AIM_MODES; mode++) {
        const uint32_t at = a->n;
        unsigned char *list = NULL;
        (void)join_read(lists + 8u * mode, &list, 8);
        const uint64_t first = own_snap_aim_whom(a, lists + OWN_SNAP_AIM_FIRST + 8u * mode);
        own_snap_aim_add(a, 0);
        own_snap_aim_add(a, 0);
        const uint64_t n = list ? own_snap_aim_all(a, list) : 0;
        if (at + 2u > OWN_SNAP_AIM_WORDS || !n) {
            a->n = at;
            continue;
        }
        a->words[at] = mode | n << 8;
        for (uint32_t i = at + 2u; first && i < a->n; i++) {
            a->words[at + 1u] = a->words[i] == first ? first : a->words[at + 1u];
        }
    }
}
static int own_snap_aim_is_gun(const unsigned char *object) {
    return object && join_shoot_rva(object, join_shoot_weapon_vt, 5u) != 0;
}
/* The same of `object`, whatever it is; 0: it has nothing of the kind. */
static int own_snap_aim_has(unsigned char *object, own_snap_aim *a) {
    if (own_snap_aim_is_gun(object)) {
        (void)own_snap_aim_of(object, a);
        return a->n != 0;
    }
    if (!object || !own_snap_drive_class(object, OWN_SNAP_AIM_HOLDER_CLASS)) {
        return 0;
    }
    own_snap_aim_lists_of(object, a);
    return 1;
}
/* One number for it, 0: nothing. */
static uint64_t own_snap_aim_sum(const own_snap_aim *a) {
    return a->n ? own_snap_bytes(a->words, a->n * sizeof(a->words[0]), OWN_SNAP_DRIVES_SEED) : 0;
}

/* One number for what the guns of the ships and stations of `t` may shoot at. */
static uint64_t own_snap_aim_lists_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; own_snap_aims_on() && i < t->nids; i++) {
        unsigned char *const object = join_object(t->ids[i].runtime);
        own_snap_aim a;
        if (object && !own_snap_aim_is_gun(object) && own_snap_aim_has(object, &a)) {
            sum += own_snap_bytes(a.words, a.n * sizeof(a.words[0]), own_snap_fold(t->ids[i].portable));
        }
    }
    return sum;
}

/* The records of the objects of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for
 * `room`; NULL: how many there are. */
static uint32_t own_snap_aims_tell(const join_tables *t, const uint64_t *w, uint32_t nw, own_snap_drive_rec *out,
                                   uint32_t room) {
    uint32_t n = 0;
    for (uint32_t i = 0; own_snap_aims_on() && i < t->nids; i++) {
        const uint64_t key = t->ids[i].portable;
        own_snap_aim a;
        if (!key || (w && !own_snap_has(w, nw, key)) || !own_snap_aim_has(join_object(t->ids[i].runtime), &a)) {
            continue;
        }
        const uint32_t records = (a.n + OWN_SNAP_AIM_EACH - 1u) / OWN_SNAP_AIM_EACH;
        for (uint32_t k = 0; out && k < records && n + records <= room; k++) {
            uint64_t words[OWN_SNAP_AIM_EACH] = {0};
            const uint32_t at = k * OWN_SNAP_AIM_EACH, left = a.n - at;
            const uint32_t has = left < OWN_SNAP_AIM_EACH ? left : OWN_SNAP_AIM_EACH;
            own_snap_aim_rec r;
            memcpy(words, a.words + at, has * sizeof(words[0]));
            r.key = key;
            memcpy(r.words, words, sizeof(r.words));
            r.place = at | a.n << 16;
            r.mark = OWN_SNAP_AIM_MARK;
            r.last = words[OWN_SNAP_AIM_EACH - 1u];
            memcpy(&out[n + k], &r, sizeof(r));
        }
        if (out && n + records > room) {
            own_snap_aims_left += a.n;
            continue;
        }
        own_snap_aims_left += out ? a.left : 0;
        n += records;
    }
    return n;
}

/* ---- And on a PC that is told ---- */

static unsigned char *own_snap_aim_object(uint64_t key) {
    const uint64_t runtime = key ? own_snap_runtime(key) : 0;
    unsigned char *const object = runtime ? join_object(runtime) : NULL;
    own_snap_aims_lost += key && !object;
    return object;
}
/* X4 says that an aim is over, and a burst, when their controller goes: here the owner has said so long since. */
static void own_snap_aim_quiet(unsigned char *gun, unsigned char *controller) {
    const uint32_t nothing = 0;
    const unsigned char no = 0;
    (void)join_poke((uintptr_t)(controller + OWN_SNAP_AIM_HAS), &nothing, 4);
    (void)join_poke((uintptr_t)(gun + OWN_SNAP_GUN_OUT), &no, 1);
}
/* The joints of a gun, one behind the other, as `next` has them; at rest when there is nothing behind it. */
typedef struct {
    const uint64_t *next, *end;
} own_snap_aim_turns;
static void own_snap_aim_joint_put(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    own_snap_aim_turns *turns = (own_snap_aim_turns *)ctx;
    const uint64_t rests[3] = {0, 0, 0};
    const int is_told = turns->end - turns->next >= 3;
    const uint64_t *state = is_told ? turns->next : rests;
    (void)group;
    (void)joint;
    (void)join_poke((uintptr_t)(at + JOIN_IKV_AT), &state[0], 4);
    (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 8u), &state[1], 8);
    (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 16u), &state[2], 8);
    turns->next += is_told ? 3 : 0;
}
/* The joints of `gun` are at rest, or (`turns`) on their way: its own record says which, behind their places. */
static void own_snap_aim_rest(unsigned char *gun, int turns) {
    unsigned char *const in_place = join_gun_in_place(gun);
    const unsigned char there = !turns;
    if (in_place && there && !own_snap_aim_rests(gun)) {
        own_snap_aim_turns none = {NULL, NULL};
        (void)join_ikv_walk(gun, own_snap_aim_joint_put, &none);
    }
    if (in_place) {
        (void)join_poke((uintptr_t)in_place, &there, 1);
    }
}
/* How a joint at rest is otherwise than one that never turned. */
enum { OWN_SNAP_GUN_BESIDE = 1, OWN_SNAP_GUN_SPEED = 2, OWN_SNAP_GUN_TIME = 4, OWN_SNAP_GUN_LATE = 32 };
/* Whether the joint at `at` stands elsewhere, has a speed, or a time it last turned at, is noted at `ctx`. */
static void own_snap_aim_joint_off(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    uint32_t value = 0, speed = 0;
    uint64_t time = 0;
    (void)group;
    (void)joint;
    if (join_read(at + JOIN_IKV_AT, &value, 4) && value) {
        *(uint32_t *)ctx |= OWN_SNAP_GUN_BESIDE;
    }
    if (join_read(at + JOIN_IKV_AT + 16u, &speed, 4) && speed) {
        *(uint32_t *)ctx |= OWN_SNAP_GUN_SPEED;
    }
    if (join_read(at + JOIN_IKV_AT + 8u, &time, 8) && time) {
        *(uint32_t *)ctx |= OWN_SNAP_GUN_TIME;
    }
}
/* `gun` aims at nobody and none of its joints stands elsewhere (`is_off`): X4 says "at rest" with its next idle step. */
static int own_snap_gun_is_home(unsigned char *gun, uint32_t is_off) {
    unsigned char *controller = NULL;
    return !(is_off & OWN_SNAP_GUN_BESIDE) && join_read(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8) &&
           own_snap_aim_kind(controller) == OWN_SNAP_AIM_NONE;
}
/* perf/sector_owner/poses.rs: the joints of `gun`, which is at rest, stand as if it had never turned. X4 lets one that turns
 * all round rest at the next whole turn (0xe1f840), 2 pi k as a float: some last digits beside 0. And a joint that comes to
 * its place keeps the speed it came with; the gun's next aim begins with that. The time it last turned at goes, too: X4 only
 * asks whether it is before now (0xe1f840), and a gun that never turned has 0. Which of the three there was, 0: none.
 * A GUN THAT AIMS AT NOBODY AND HAS ALL JOINTS AT 0 IS AT REST, too, though X4 has not said so: it does in the next idle step of
 * the gun (U::Weapon::StopAiming), and the guns of a ship far from every player have none (perf/sector_owner/homeward.rs).
 * MEASURED (crowd101-0562, 3,754): eight guns of ships at a station were not in their places on one PC, with nothing that
 * was otherwise, and the other PC had turned eight home in one missed step. The sums of the guns were unlike by that from the
 * hand-over on, for 1,700 steps. OWN_SNAP_GUN_LATE: it was such a one, and rests now. */
static uint32_t own_snap_gun_settles(unsigned char *gun) {
    own_snap_aim_turns none = {NULL, NULL};
    unsigned char *const in_place = join_gun_in_place(gun);
    const unsigned char there = 1;
    uint32_t is_off = 0;
    if (!in_place) {
        return 0;
    }
    (void)join_ikv_walk(gun, own_snap_aim_joint_off, &is_off);
    if (!own_snap_aim_rests(gun)) {
        if (!own_snap_gun_is_home(gun, is_off)) {
            return 0; /* it aims, or is on its way home */
        }
        is_off |= OWN_SNAP_GUN_LATE;
        (void)join_poke((uintptr_t)in_place, &there, 1);
    }
    if (is_off) {
        (void)join_ikv_walk(gun, own_snap_aim_joint_put, &none);
    }
    return is_off;
}
/* perf/sector_owner/homeward.rs: one number of the joints of `gun`, their values, times, speeds and where to. 0: it has none,
 * 1: they are in their places. 2: all are at 0 and it aims at nobody, but X4 has not said yet that it is at rest. */
static uint64_t own_snap_gun_joints(unsigned char *gun) {
    own_snap_aim joints;
    uint32_t is_off = 0;
    if (!join_gun_in_place(gun)) {
        return 0;
    }
    if (own_snap_aim_rests(gun)) {
        return 1;
    }
    (void)join_ikv_walk(gun, own_snap_aim_joint_off, &is_off);
    if (own_snap_gun_is_home(gun, is_off)) {
        return 2;
    }
    joints.n = joints.left = 0;
    (void)join_ikv_walk(gun, own_snap_aim_joint, &joints);
    const uint64_t sum = own_snap_aim_sum(&joints);
    return sum > 2u ? sum : 3u;
}
/* The joint at `at` is where it turns to, without a speed, and has the time of one that never turned. */
static void own_snap_aim_joint_arrive(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    uint64_t state[3] = {0, 0, 0};
    (void)ctx;
    (void)group;
    (void)joint;
    if (join_read(at + JOIN_IKV_AT, state, JOIN_IKV_STATE)) {
        const uint64_t to = state[2] >> 32;
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT), &to, 4);
        state[1] = 0;
        state[2] = to << 32;
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 8u), &state[1], 8);
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 16u), &state[2], 8);
    }
}
/* How far the joint at `at` is from where it turns to, in millionths of a radian; the most of them is at
 * `ctx`. */
static void own_snap_aim_joint_way(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    float value = 0.0f, to = 0.0f;
    (void)group;
    (void)joint;
    if (join_read(at + JOIN_IKV_AT, &value, 4) && join_read(at + JOIN_IKV_AT + 20u, &to, 4)) {
        const float way = (to > value ? to - value : value - to) * 1e6f;
        const uint64_t most = way < 1e8f ? (uint64_t)way : 100000000u;
        *(uint64_t *)ctx = most > *(uint64_t *)ctx ? most : *(uint64_t *)ctx;
    }
}
/* What own_snap_ship_mounts does: it only looks, the joints stand straight, they are where they turn to, or
 * it says how far the most is from there. And for row 554 (perf/sector_owner/mounts.rs says why): they turn
 * home from now on, for X4 says anew where to as soon as the ship turns; one that still turns home goes a
 * part of its way, one of as many as stand above the lowest byte; they are where they turn to, on a grid;
 * they stand straight until they are put back, which the last one does. */
enum {
    OWN_SNAP_MOUNTS_LOOK,
    OWN_SNAP_MOUNTS_STRAIGHT,
    OWN_SNAP_MOUNTS_ARRIVE,
    OWN_SNAP_MOUNTS_WAY,
    OWN_SNAP_MOUNTS_HOME,
    OWN_SNAP_MOUNTS_GLIDE,
    OWN_SNAP_MOUNTS_GRID,
    OWN_SNAP_MOUNTS_KEEP,
    OWN_SNAP_MOUNTS_BACK
};
enum { OWN_SNAP_MOUNTS_KEPT = 16 }; /* joints of a ship that can be put back, at most: one with more is let be */
#define OWN_SNAP_TURN 6.283185307179586
#define OWN_SNAP_TURN_PLACES 1024.0 /* of the grid, 0.35 degrees apart: far more than the last digits two PCs have unlike */
/* The same angle, from half a turn back to half a turn on. */
static double own_snap_turn_least(double angle) {
    const double turns = angle / OWN_SNAP_TURN;
    const int64_t whole = turns > -1e6 && turns < 1e6 ? (int64_t)(turns + (turns < 0.0 ? -0.5 : 0.5)) : 0;
    return angle - (double)whole * OWN_SNAP_TURN;
}
/* The place of the grid next to `angle`. */
static float own_snap_turn_on_grid(float angle) {
    const double places = own_snap_turn_least((double)angle) * (OWN_SNAP_TURN_PLACES / OWN_SNAP_TURN);
    int64_t at = (int64_t)(places + (places < 0.0 ? -0.5 : 0.5));
    at = at <= -(int64_t)(OWN_SNAP_TURN_PLACES / 2.0) ? at + (int64_t)OWN_SNAP_TURN_PLACES : at;
    return (float)((double)at * (OWN_SNAP_TURN / OWN_SNAP_TURN_PLACES));
}
/* A joint with the value at `at` turns home from now on, by the shorter way. */
static void own_snap_aim_joint_home(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    const float home = 0.0f;
    float value = 0.0f;
    (void)ctx;
    (void)group;
    (void)joint;
    if (join_read(at + JOIN_IKV_AT, &value, 4)) {
        value = (float)own_snap_turn_least((double)value);
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT), &value, 4);
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 20u), &home, 4);
    }
}
/* One that turns home goes one of the steps at `ctx`. */
static void own_snap_aim_joint_glide(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    const uint32_t steps = *(const uint32_t *)ctx;
    float value = 0.0f, to = 1.0f;
    (void)group;
    (void)joint;
    if (steps && join_read(at + JOIN_IKV_AT, &value, 4) && join_read(at + JOIN_IKV_AT + 20u, &to, 4) &&
        to == 0.0f && value != 0.0f) {
        value = steps == 1u ? 0.0f : value - value / (float)steps;
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT), &value, 4);
    }
}
/* One goes to the place of the grid that is next to where it turns to, if that is known to be a number. */
static void own_snap_aim_joint_grid(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    float to = 0.0f;
    if (join_read(at + JOIN_IKV_AT + 20u, &to, 4)) {
        to = own_snap_turn_on_grid(to);
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT + 20u), &to, 4);
        own_snap_aim_joint_arrive(ctx, group, joint, at);
    }
}
/* The ship whose joints stand straight for a moment, and how they stood. */
static struct {
    const unsigned char *ship;
    uint32_t n, next;
    uint64_t states[OWN_SNAP_MOUNTS_KEPT][3];
} own_snap_mounts_kept;
static void own_snap_aim_joint_keep(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    (void)ctx;
    (void)group;
    (void)joint;
    if (own_snap_mounts_kept.n < OWN_SNAP_MOUNTS_KEPT) {
        (void)join_read(at + JOIN_IKV_AT, own_snap_mounts_kept.states[own_snap_mounts_kept.n], JOIN_IKV_STATE);
    }
    own_snap_mounts_kept.n++;
}
static void own_snap_aim_joint_back(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    (void)ctx;
    (void)group;
    (void)joint;
    if (own_snap_mounts_kept.next < own_snap_mounts_kept.n) {
        (void)join_poke((uintptr_t)(at + JOIN_IKV_AT), own_snap_mounts_kept.states[own_snap_mounts_kept.next++],
                        JOIN_IKV_STATE);
    }
}
/* KEEP and BACK: how many joints stand straight until BACK now, 0: none, and they are as they were; and how many were put back. */
static uint64_t own_snap_mounts_keep(unsigned char *ship, int is_back) {
    if (is_back) {
        const int is_it = own_snap_mounts_kept.ship == ship;
        if (is_it) {
            (void)join_ikv_walk(ship, own_snap_aim_joint_back, NULL);
        }
        own_snap_mounts_kept.ship = NULL;
        return is_it ? own_snap_mounts_kept.next : 0;
    }
    own_snap_aim_turns none = {NULL, NULL};
    own_snap_mounts_kept.ship = NULL;
    own_snap_mounts_kept.n = own_snap_mounts_kept.next = 0;
    if (join_ikv_walk(ship, own_snap_aim_joint_keep, NULL) <= 0 || !own_snap_mounts_kept.n ||
        own_snap_mounts_kept.n > OWN_SNAP_MOUNTS_KEPT) {
        return 0;
    }
    own_snap_mounts_kept.ship = ship;
    (void)join_ikv_walk(ship, own_snap_aim_joint_put, &none);
    return own_snap_mounts_kept.n;
}
/* perf/sector_owner/mounts.rs: how the joints of `ship` itself stand, which carry its engines or its wings
 * and which X4 turns as it flies. 0: it has none, 1: all are at 0, else one number of their values, times
 * and speeds. STRAIGHT: that of before, and they stand from now on as X4 makes them, at 0, and never
 * turned: the byte that says that a gun's joints rest is not asked for a ship's. ARRIVE, HOME, GLIDE and
 * GRID: that of behind it. WAY, KEEP and BACK: no such number, see own_snap_aim_joint_way and
 * own_snap_mounts_keep. */
static uint64_t own_snap_ship_mounts(unsigned char *ship, int32_t what) {
    const int32_t puts = what & 0xff;
    uint32_t steps = (uint32_t)what >> 8;
    own_snap_aim_turns none = {NULL, NULL};
    own_snap_aim joints;
    uint64_t way = 0;
    uint32_t is_off = 0;
    joints.n = joints.left = 0;
    if (puts == OWN_SNAP_MOUNTS_WAY) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_way, &way);
        return way;
    }
    if (puts == OWN_SNAP_MOUNTS_KEEP || puts == OWN_SNAP_MOUNTS_BACK) {
        return own_snap_mounts_keep(ship, puts == OWN_SNAP_MOUNTS_BACK);
    }
    if (puts == OWN_SNAP_MOUNTS_ARRIVE) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_arrive, NULL);
    } else if (puts == OWN_SNAP_MOUNTS_HOME) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_home, NULL);
    } else if (puts == OWN_SNAP_MOUNTS_GLIDE) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_glide, &steps);
    } else if (puts == OWN_SNAP_MOUNTS_GRID) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_grid, NULL);
    }
    if (join_ikv_walk(ship, own_snap_aim_joint, &joints) <= 0 || !joints.n) {
        return 0;
    }
    (void)join_ikv_walk(ship, own_snap_aim_joint_off, &is_off);
    if (puts == OWN_SNAP_MOUNTS_STRAIGHT && is_off) {
        (void)join_ikv_walk(ship, own_snap_aim_joint_put, &none);
    }
    const uint64_t sum = own_snap_aim_sum(&joints);
    return !(is_off & OWN_SNAP_GUN_BESIDE) ? 1u : sum > 1u ? sum : 2u;
}
/* `gun` aims at nobody any more. */
static void own_snap_aim_clear(unsigned char *gun) {
    unsigned char *controller = NULL;
    (void)join_read(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    const unsigned kind = own_snap_aim_kind(controller);
    if (kind == OWN_SNAP_AIM_NONE || kind == OWN_SNAP_AIM_PLAYERS) {
        return;
    }
    own_snap_aim_quiet(gun, controller);
    /* with nobody left it goes without a word */
    for (unsigned i = 0; i < OWN_SNAP_AIM_WORDS; i++) {
        unsigned char *target = NULL;
        uintptr_t list[2] = {0, 0};
        (void)join_read(controller + OWN_SNAP_AIM_TARGET, &target, 8);
        if (!target && kind == OWN_SNAP_AIM_SEVERAL) {
            if (join_read(controller + OWN_SNAP_AIM_TARGETS, list, sizeof(list)) && list[0] < list[1]) {
                (void)join_read((const unsigned char *)list[0], &target, 8);
            } else {
                (void)join_read(controller + OWN_SNAP_AIM_CHOSEN, &target, 8);
            }
        }
        if (!target) {
            break;
        }
        own_snap_aim_x4.drop(gun, controller, target);
    }
    own_snap_aim_x4.stop(gun);
    own_snap_aims_cleared++;
}
/* `gun` gets a new controller of the kind `kind` in place of the one it has: at `target` and the `n` in `keys`. */
static unsigned char *own_snap_aim_new(unsigned char *gun, unsigned kind, unsigned char *target,
                                       const uint64_t *keys, uint32_t n, uint64_t flags, float cone) {
    unsigned char *has = NULL;
    unsigned char *const controller = join_flight_alloc(own_snap_aim_bytes[kind]);
    unsigned char **others = n ? malloc((size_t)n * sizeof(*others)) : NULL;
    uint32_t here = 0;
    if (!controller || (n && !others)) { /* X4's memory stays with it then: there is none left anyway */
        free(others);
        own_snap_aims_lost++;
        return NULL;
    }
    for (uint32_t i = 0; i < n; i++) {
        others[here] = own_snap_aim_object(keys[i]);
        here += others[here] != NULL;
    }
    memset(controller, 0, own_snap_aim_bytes[kind]);
    own_snap_aim_x4.make(kind, controller, target, others, here, (unsigned char)(flags >> 16), cone);
    free(others);
    if (kind == OWN_SNAP_AIM_LARGE) { /* as X4 makes one (0x80c3e0): a basic one, and what it has beside */
        const uintptr_t vtable = (uintptr_t)X4P(join_shoot_ctl_vt[1]);
        memcpy(controller, &vtable, 8);
        controller[OWN_SNAP_AIM_POINT_IS] = 1;
    }
    if (join_read(gun + OWN_SNAP_AIM_CONTROLLER, &has, 8) && has) {
        own_snap_aim_quiet(gun, has);
    }
    own_snap_aim_x4.set(gun, controller);
    own_snap_aims_given++;
    return controller;
}
/* The controller of `gun` is as `a` says, which has one that is no player's; `mine`: what the gun has now, `own` its
 * kind. */
static void own_snap_aim_controller_put(unsigned char *gun, const own_snap_aim *a, const own_snap_aim *mine,
                                        unsigned own) {
    const unsigned kind = (unsigned)a->words[0] & OWN_SNAP_AIM_KIND;
    const uint32_t targets = (uint32_t)(a->words[0] >> 16) & 0xffffu;
    const uint64_t flags = a->words[0] >> 32 & 0xffffffu;
    const uint64_t *w = a->words + 1; /* the target, then what is written, in own_snap_aim_of's order */
    const uint64_t *const times = w + 1;
    const uint64_t *const how = times + sizeof(own_snap_aim_times) / sizeof(own_snap_aim_times[0]);
    const uint64_t *const own_part = how + 5; /* what only a large target's, or one with several, has */
    const uint32_t floats[2] = {(uint32_t)how[4], (uint32_t)(how[4] >> 32)};
    const uint64_t none = 0;
    float cone;
    memcpy(&cone, &floats[1], 4);
    unsigned char *const target = own_snap_aim_object(w[0]);
    if (w[0] && !target) {
        own_snap_aim_clear(gun);
        return;
    }
    const uint32_t mine_targets = mine->n ? (uint32_t)(mine->words[0] >> 16) & 0xffffu : 0;
    int is_same = own == kind && mine->n >= OWN_SNAP_AIM_FIXED && mine->words[1] == w[0];
    if (is_same && kind == OWN_SNAP_AIM_SEVERAL) {
        is_same = mine_targets == targets &&
                  !memcmp(mine->words + OWN_SNAP_AIM_FIXED + 2u, own_part + 2, targets * sizeof(*own_part));
    }
    unsigned char *controller = NULL;
    if (is_same) {
        (void)join_read(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    } else {
        controller = own_snap_aim_new(gun, kind, target, kind == OWN_SNAP_AIM_SEVERAL ? own_part + 2 : NULL,
                                      kind == OWN_SNAP_AIM_SEVERAL ? targets : 0, flags, cone);
    }
    if (!controller) {
        return;
    }
    const uintptr_t at = (uintptr_t)controller;
    const unsigned char is_charged = (unsigned char)(a->words[0] >> 56);
    for (unsigned i = 0; i < sizeof(own_snap_aim_times) / sizeof(own_snap_aim_times[0]); i++) {
        (void)join_poke(at + own_snap_aim_times[i], &times[i], 8);
    }
    (void)join_poke(at + OWN_SNAP_AIM_HOW, how, 32);
    (void)join_poke(at + OWN_SNAP_AIM_HAS, &floats[0], 4);
    (void)join_poke(at + OWN_SNAP_AIM_CONE, &floats[1], 4);
    (void)join_poke(at + OWN_SNAP_AIM_FLAGS, &flags, 3);
    (void)join_poke(at + OWN_SNAP_AIM_CHARGED, &is_charged, 1);
    (void)join_poke(at + OWN_SNAP_AIM_PART, &none, 8); /* the owner's is counted, and the same everywhere it is none */
    if (kind == OWN_SNAP_AIM_LARGE) {
        const unsigned char is = (unsigned char)own_part[2];
        (void)join_poke(at + OWN_SNAP_AIM_POINT, own_part, 16);
        (void)join_poke(at + OWN_SNAP_AIM_POINT_IS, &is, 1);
    } else if (kind == OWN_SNAP_AIM_SEVERAL) {
        (void)join_poke(at + OWN_SNAP_AIM_CHOSE_AT, &own_part[0], 8);
        (void)join_view_parent_set(controller + OWN_SNAP_AIM_CHOSEN, own_snap_aim_object(own_part[1]));
    }
}
/* What `gun` aims with is as `a` says. */
static void own_snap_aim_put(unsigned char *gun, const own_snap_aim *a) {
    own_snap_aim mine;
    const unsigned own = own_snap_aim_of(gun, &mine), kind = (unsigned)a->words[0] & OWN_SNAP_AIM_KIND;
    const uint32_t joints = (uint32_t)(a->words[0] >> 8) & 0xffu;
    if (mine.n == a->n && !memcmp(mine.words, a->words, a->n * sizeof(a->words[0]))) {
        return;
    }
    if (kind != OWN_SNAP_AIM_NONE && kind != OWN_SNAP_AIM_PLAYERS && own != OWN_SNAP_AIM_PLAYERS) {
        own_snap_aim_controller_put(gun, a, &mine, own);
    }
    if (joints) {
        own_snap_aim_turns turns = {a->words + a->n - 3u * joints, a->words + a->n};
        (void)join_ikv_walk(gun, own_snap_aim_joint_put, &turns);
        own_snap_aims_stiff += turns.next < turns.end;
    }
}

/* The list of `mode` in `lists` is of the `n` in `keys`, and `first` goes before all others. */
static void own_snap_aim_list_put(unsigned char *lists, uint32_t mode, uint64_t first, const uint64_t *keys,
                                  uint32_t n) {
    uintptr_t list[3] = {0, 0, 0};
    unsigned char *before = own_snap_aim_object(first);
    unsigned char **objects = n ? join_flight_alloc((size_t)n * sizeof(*objects)) : NULL;
    uint32_t here = 0;
    own_snap_aims_lost += n && !objects;
    for (uint32_t i = 0; objects && i < n; i++) {
        unsigned char *const object = own_snap_aim_object(keys[i]);
        objects[here] = NULL;
        here += object && join_view_parent_set((unsigned char *)&objects[here], object);
    }
    /* X4 has it as a bare pointer: it stays alive, and is taken out at its end, only as one of the list. */
    uint32_t at = 0;
    while (at < here && objects[at] != before) {
        at++;
    }
    if (at == here) {
        before = NULL;
    }
    if (objects) {
        list[0] = (uintptr_t)objects;
        list[1] = (uintptr_t)(objects + here);
        list[2] = (uintptr_t)(objects + n);
    }
    own_snap_aim_x4.list(lists, list, before, mode);
    if (list[0]) {
        own_snap_aim_x4.list_free(list);
    }
}
/* The object whose pointer is at `at` is a missile. */
static int own_snap_aim_is_missile(const unsigned char *at) {
    const unsigned char *object = NULL;
    uintptr_t vtable = 0;
    return join_read(at, &object, 8) && object && join_read(object, &vtable, 8) &&
           vtable == (uintptr_t)X4P(X4_RVA_MISSILE_VTABLE);
}
/* perf/sector_owner/list_missiles.rs: the missiles go out of the lists of `holder`, whatever it is; what else is in them stays, in its
 * order, without a name being asked. How many went, and from bit 16 on how many lists stay as they are: more would be left in them
 * than a list may have that was made here (OWN_SNAP_AIM_LIST_MOST), or there is no memory. */
static uint32_t own_snap_aim_lists_clear(unsigned char *holder) {
    unsigned char *lists = NULL;
    uint32_t gone = 0, stay = 0;
    if (!own_snap_aims_on() || !holder || !own_snap_drive_class(holder, OWN_SNAP_AIM_HOLDER_CLASS) ||
        !join_read(holder + OWN_SNAP_AIM_LISTS_AT, &lists, 8) || !lists) {
        return 0;
    }
    for (uint32_t mode = 1; mode <= OWN_SNAP_AIM_MODES; mode++) {
        const unsigned char *list = NULL;
        unsigned char *first = NULL, *before = NULL, **objects = NULL;
        uintptr_t was[2] = {0, 0};
        uint32_t n = 0, missiles = 0, here = 0;
        if (!join_read(lists + 8u * mode, &list, 8) || !list || !join_read(list, was, sizeof(was)) || was[1] <= was[0]) {
            continue;
        }
        for (uintptr_t at = was[0]; at + 8u <= was[1]; at += 8u) {
            n++;
            missiles += (uint32_t)own_snap_aim_is_missile((const unsigned char *)at);
        }
        if (!missiles) {
            continue;
        }
        const uint32_t rest = n - missiles;
        objects = rest && rest <= OWN_SNAP_AIM_LIST_MOST ? join_flight_alloc((size_t)rest * sizeof(*objects)) : NULL;
        if (rest && !objects) {
            stay++;
            continue;
        }
        (void)join_read(lists + OWN_SNAP_AIM_FIRST + 8u * mode, &first, 8);
        for (uintptr_t at = was[0]; at + 8u <= was[1] && here < rest; at += 8u) {
            unsigned char *object = NULL;
            if (own_snap_aim_is_missile((const unsigned char *)at) || !join_read((const unsigned char *)at, &object, 8) || !object) {
                continue;
            }
            objects[here] = NULL;
            if (join_view_parent_set((unsigned char *)&objects[here], object)) {
                before = object == first ? first : before; /* only as one of the list, as above */
                here++;
            }
        }
        uintptr_t now[3] = {(uintptr_t)objects, (uintptr_t)(objects + here), (uintptr_t)(objects + rest)};
        own_snap_aim_x4.list(lists, now, before, mode);
        if (now[0]) {
            own_snap_aim_x4.list_free(now);
        }
        gone += missiles;
    }
    return (gone < 0xffffu ? gone : 0xffffu) | stay << 16;
}
/* What the guns of `holder` may shoot at is as `a` says. */
static void own_snap_aim_lists_put(unsigned char *holder, const own_snap_aim *a) {
    own_snap_aim mine;
    unsigned char *lists = NULL;
    const unsigned char *none = NULL;
    own_snap_aim_lists_of(holder, &mine);
    if (mine.n == a->n && !memcmp(mine.words, a->words, a->n * sizeof(a->words[0]))) {
        return;
    }
    own_snap_aims_lists++;
    (void)join_read(holder + OWN_SNAP_AIM_LISTS_AT, &lists, 8);
    if (!lists) {
        lists = join_flight_alloc(OWN_SNAP_AIM_LISTS_BYTES);
        if (!lists) {
            own_snap_aims_lost++;
            return;
        }
        memset(lists, 0, OWN_SNAP_AIM_LISTS_BYTES);
        memcpy(lists, &holder, 8);
        (void)join_poke((uintptr_t)(holder + OWN_SNAP_AIM_LISTS_AT), &lists, 8);
    }
    uint32_t at = 2;
    for (uint32_t mode = 1; mode <= OWN_SNAP_AIM_MODES; mode++) {
        const int is_told = at + 2u <= a->n && (a->words[at] & 0xffu) == mode;
        const uint32_t rest = is_told ? a->n - at - 2u : 0, asked = is_told ? (uint32_t)(a->words[at] >> 8) : 0;
        const uint32_t n = asked < rest ? asked : rest;
        own_snap_aim_list_put(lists, mode, is_told ? a->words[at + 1u] : 0, a->words + at + 2u, n);
        at += is_told ? 2u + n : 0;
    }
    if (a->n > 1u) {
        (void)join_poke((uintptr_t)(lists + OWN_SNAP_AIM_CURSOR), &a->words[1], 8);
        return;
    }
    (void)join_poke((uintptr_t)(holder + OWN_SNAP_AIM_LISTS_AT), &none, 8);
    own_snap_aim_x4.lists_free(lists);
}

/* The words that begin with record `i` of the `n` at `bytes` into `a`, and whose they are; how many records of this one lie
 * there, one behind the other. No word: some are missing, or they are no such words. */
static uint32_t own_snap_aim_take(const unsigned char *bytes, uint32_t n, uint32_t i, uint64_t *key,
                                  own_snap_aim *a) {
    own_snap_aim_rec r;
    memcpy(&r, bytes + (size_t)i * sizeof(r), sizeof(r));
    const uint32_t words = r.place >> 16, records = (words + OWN_SNAP_AIM_EACH - 1u) / OWN_SNAP_AIM_EACH;
    uint32_t here = 1;
    *key = r.key;
    a->n = a->left = 0;
    for (; here < n - i; here++) {
        memcpy(&r, bytes + (size_t)(i + here) * sizeof(r), sizeof(r));
        if (r.key != *key || r.mark != OWN_SNAP_AIM_MARK) {
            break;
        }
    }
    if (!words || words > OWN_SNAP_AIM_WORDS || records != here) {
        return here;
    }
    for (uint32_t k = 0; k < records; k++) {
        memcpy(&r, bytes + (size_t)(i + k) * sizeof(r), sizeof(r));
        if (r.place != (k * OWN_SNAP_AIM_EACH | words << 16)) {
            return here;
        }
        memcpy(a->words + k * OWN_SNAP_AIM_EACH, r.words, sizeof(r.words));
        a->words[(k + 1u) * OWN_SNAP_AIM_EACH - 1u] = r.last;
    }
    /* no more than the first word promises */
    const unsigned kind = (unsigned)a->words[0] & OWN_SNAP_AIM_KIND;
    const uint32_t joints = (uint32_t)(a->words[0] >> 8) & 0xffu;
    const uint32_t targets = (uint32_t)(a->words[0] >> 16) & 0xffffu;
    uint32_t wants = 1u;
    if (kind == OWN_SNAP_AIM_BASIC || kind == OWN_SNAP_AIM_LARGE || kind == OWN_SNAP_AIM_SEVERAL) {
        wants = OWN_SNAP_AIM_FIXED + (kind == OWN_SNAP_AIM_LARGE ? 3u : 0u) +
                (kind == OWN_SNAP_AIM_SEVERAL ? 2u + targets : 0u);
    }
    a->n = kind == OWN_SNAP_AIM_LISTS || (kind < OWN_SNAP_AIM_LISTS && words == wants + 3u * joints) ? words : 0;
    return here;
}
/* The gun or the holder of lists with this key, when it is to be written; NULL: it is not here, or not in `sector`, which
 * own_snap_drives_put counts, or something newer was told of it. */
static unsigned char *own_snap_aim_at(uint64_t key, const unsigned char *sector) {
    const uint64_t runtime = own_snap_is_newer(key) ? 0 : own_snap_runtime(key);
    unsigned char *const object = runtime ? join_object(runtime) : NULL;
    return object && (!sector || own_snap_within(object, (uintptr_t)sector)) ? object : NULL;
}
/* The `n` records at `bytes` (at any address): what the guns aim with, and what they may shoot at, is as told. `sector` as
 * own_snap_drives_put has it, which comes behind: a gun's own record says how far it is with a shot, and whether its joints
 * rest. A gun that has no controller by its own record loses the one it has here, before any other gets one. */
static void own_snap_aims_put(const void *bytes, uint32_t n, const unsigned char *sector) {
    const unsigned char *const records = (const unsigned char *)bytes;
    for (uint32_t i = 0; own_snap_aims_on() && i < n; i++) {
        own_snap_drive_rec r;
        memcpy(&r, records + (size_t)i * sizeof(r), sizeof(r));
        if (!(r.on & OWN_SNAP_GUN_AIM_TOLD) ||
            (r.on >> OWN_SNAP_GUN_AIM_AT & OWN_SNAP_GUN_AIM_KINDS) != OWN_SNAP_AIM_NONE) {
            continue;
        }
        unsigned char *const gun = own_snap_aim_at(r.key, sector);
        if (own_snap_aim_is_gun(gun)) {
            own_snap_aim_clear(gun);
        }
    }
    for (uint32_t i = 0; own_snap_aims_on() && i < n;) {
        own_snap_drive_rec r;
        own_snap_aim a;
        uint64_t key = 0;
        memcpy(&r, records + (size_t)i * sizeof(r), sizeof(r));
        if (r.on != OWN_SNAP_AIM_MARK) {
            i++;
            continue;
        }
        i += own_snap_aim_take(records, n, i, &key, &a);
        unsigned char *const object = own_snap_aim_at(key, sector);
        const int is_lists = a.n && (a.words[0] & OWN_SNAP_AIM_KIND) == OWN_SNAP_AIM_LISTS;
        if (!object) {
            continue;
        }
        own_snap_aims_told++;
        if (!a.n) {
            own_snap_aims_lost++;
        } else if (is_lists && own_snap_drive_class(object, OWN_SNAP_AIM_HOLDER_CLASS)) {
            own_snap_aim_lists_put(object, &a);
        } else if (!is_lists && own_snap_aim_is_gun(object)) {
            own_snap_aim_put(object, &a);
        }
    }
}
#endif
#endif
