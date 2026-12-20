/* Pilot death, part: a slot's suit gets what X4's eject gives: weapon groups, wares, bombs. */

/* ---- The suit's weapon groups ---- */

/* X4's eject builds its player's suit with its equipment, then restores the weapon groups the Player keeps
 * for a suit (two tables of macro pointers) and its active groups. Slot k's suit is MD's: the same calls run
 * on every client at the tick it is seated, from P_k's tables or, while it keeps none, from slot 1's
 * player's.
 * Status: airlock=.../weapons grouped/faults. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_WEAPONS_PRIMARY 0x6a58u
#define PVEHK_WEAPONS_SECONDARY 0x6a70u
#define PVEHK_ACTIVE_PRIMARY 0x6a88u
#define PVEHK_ACTIVE_SECONDARY 0x6a8cu
#define PVEHK_DESCRIPTION_VTABLE 0x2ac18a0u
#endif

/* ---- X4's functions the suit's equipment and start use ---- */

/* the eject's place and push: (ship, out PosRot, out velocity, push m/s, zone, time) */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_PLACE 0x4e7e50u
#define PVEHK_PUSH 2.0f /* the transporter's "Use Spacesuit" (0xef3ca6: eject(player, 0, 1, 0, 0)) */
#define PVEHK_ENTRY_DELAY 5.0 /* seconds a ship without a suit hatch raises its entry time by (the eject's) */
#define PVEHK_VELOCITY 0x3dc040u /* (component, out velocity (8 floats), time, space, 0, 1, NULL) */
#define PVEHK_LINEAR 0xe23440u /* U::LinearVelocityController(memory, &pose, &velocity, time, 1) */
#define PVEHK_LINEAR_SIZE 0xb0u
#define PVEHK_ALLOCATE 0x14b7140u /* SMem::Allocate(size, -, -, -, alignment) */
#define PVEHK_SET_MOVEMENT 829u /* Positional slot 829 (+0x19e8): (object, controller, 1, 0) */
#define PVEHK_MOVEMENT 0x200u /* ...where the setter keeps it (0x745fd9) */
#define PVEHK_ZONE_CLASS 0x6d
#endif
/* a second of the suit's velocity in PILOT_DEATH after an exit (suitv:k@x/y/z) */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_WATCH_TICKS 30u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_state.rs) */
static pvehk_launch_fns pvehk_lf;
static pvehk_exit_state pvehk_x;
static pvehk_functions pvehk_fn;
static uint64_t pvehk_weapons;
static unsigned pvehk_equip_faults;
static void pvehk_use_image(void) {
    pvehk_fn.install = (void (*)(void *, void **, void *))(X4P(0x4d08a0));
    pvehk_fn.group = (void (*)(void *, void *, unsigned, unsigned char))(X4P(0x4e54c0));
    pvehk_fn.activate = (void (*)(void *, unsigned, unsigned char))(X4P(0x4e4a70));
    pvehk_fn.macro_data = (unsigned char *(*)(void *))(X4P(0x59bdb0));
    pvehk_fn.description_end = (void (*)(void *))(X4P(0x11ded0));
    pvehk_lf.place = (void (*)(void *, float *, float *, float, void *, double))(X4P(PVEHK_PLACE));
    pvehk_lf.velocity = (void (*)(void *, float *, double, void *, unsigned char, unsigned char, void *))(
            X4P(PVEHK_VELOCITY));
    pvehk_lf.linear = (void *(*)(void *, const float *, const float *, double, int))(X4P(PVEHK_LINEAR));
    pvehk_lf.allocate = (void *(*)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned))(X4P(PVEHK_ALLOCATE));
    pvehk_x.path_of = (__typeof__(pvehk_x.path_of))(X4P(X4_RVA_SUIT_EXIT_PATH_OF));
    pvehk_x.assist = (__typeof__(pvehk_x.assist))(X4P(X4_RVA_SUIT_EXIT_PATH_FLIGHT_ASSIST));
    pvehk_x.reference = (__typeof__(pvehk_x.reference))(X4P(X4_RVA_SUIT_EXIT_PATH_FORCED_REFERENCE));
    pvehk_x.filter = (__typeof__(pvehk_x.filter))(X4P(X4_RVA_SUIT_EXIT_CHILD_FILTER));
    pvehk_x.first = (__typeof__(pvehk_x.first))(X4P(X4_RVA_SUIT_EXIT_FIRST_CHILD));
    pvehk_x.admit = (__typeof__(pvehk_x.admit))(X4P(X4_RVA_SUIT_EXIT_HATCH_ADMIT));
    pvehk_x.open = (__typeof__(pvehk_x.open))(X4P(X4_RVA_SUIT_EXIT_HATCH_OPEN));
    pvehk_x.hatch_class = (const uint32_t *)(X4P(X4_RVA_SUIT_EXIT_HATCH_CLASS));
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_kit) */
static int pvehk_table_any(const unsigned char *player, unsigned at) {
    unsigned char *begin = NULL, *end = NULL;
    return player && read_local(player + at, &begin, 8) && read_local(player + at + 8, &end, 8) && begin &&
           end > begin;
}
static unsigned pvehk_equip_table(unsigned char *suit, const unsigned char *player, unsigned at,
                                  unsigned char primary) {
    unsigned char *begin = NULL, *end = NULL;
    unsigned n = 0;
    if (!read_local(player + at, &begin, 8) || !read_local(player + at + 8, &end, 8) || !begin ||
        end < begin || (end - begin) % 24 || (end - begin) / 24 > 32) {
        return 0;
    }
    const unsigned groups = (unsigned)((end - begin) / 24);
    for (unsigned g = 0; g < groups; g++) {
        void **m = NULL, **last = NULL;
        if (!read_local(begin + 24u * g, &m, 8) || !read_local(begin + 24u * g + 8, &last, 8) || !m ||
            last < m || last - m > 16) {
            continue;
        }
        for (; m < last; m++) {
            void *macro = NULL, *weapon = NULL, *vtable = X4B(pnat_base, PVEHK_DESCRIPTION_VTABLE);
            const uint64_t four = 4;
            _Alignas(16) unsigned char description[0x60];
            if (!read_local(m, &macro, 8) || !macro) {
                continue;
            }
            memset(description, 0, sizeof(description));
            memcpy(description, &vtable, 8);
            memcpy(description + 0x28, &four, 8);
            memcpy(description + 0x40, &macro, 8);
            pvehk_fn.install(suit, &weapon, description);
            pvehk_fn.description_end(description);
            if (!weapon) {
                continue;
            }
            pvehk_fn.group(suit, weapon, g, primary);
            ++n;
        }
    }
    return n;
}
#endif

/* ---- The suit's equipment from its player's own things, players 2..N ---- */

/* X4's eject builds its player's suit from that player's own wares: the inventory's "equipment"-tagged wares
 * and one of each built-in connection's ware of the suit macro. psuit_wares hands MD the same list for P_k,
 * made by X4's own functions, with P_k's suit macro (gate.pilot_suit_wares). Then the bomb launchers'
 * ammunition: psuit_ammo runs X4's step for slot k's suit at its seat. The eject's operands are read from its
 * own instructions (pinned whole).
 * Status: suitkit=lists/launchers/faults. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PSUIT_INVENTORY 0x398u /* Player: its inventory, a ware map */
#define PSUIT_CHARACTER 0x60u /* Component: its macro (a player's: its character) */
#define PSUIT_BOMB_CHOSEN 0x6a38u /* Player: the bomb ware chosen last */
#define PSUIT_MACRO_WARE 0x1c8u /* a component macro's properties: its ware */
#define PSUIT_EMPTY_MACRO 0x6f0u /* ...in the holder an empty connection reads */
#define PSUIT_COMPONENTS 0xa8u /* Component: its children (+8: the list the walk takes) */
#define PSUIT_WARE_ID 0x10u /* U::Ware: its id (std::string) */
#define PSUIT_MACRO_ID 0x20u /* U::Macro: its name (std::string) */
#define PSUIT_IS_CLASS 572u /* Component vtable +0x11e0: IsClass(class) */
#define PSUIT_LAUNCHER 7u /* ...the bomb launcher's (the eject's test before 81e0d0) */
#define PSUIT_FILTER_TEST 0x8ee5b0u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_state.rs) */
static psuit_functions psuit_fn;
static uint64_t psuit_lists, psuit_launchers;
static unsigned psuit_faults;
/* The running address a rip-relative operand of the eject reaches: the instruction at the 9.00 RVA rva, its
 * rel32 at +field, its length. */
static void *psuit_operand(unsigned rva, unsigned field, unsigned length) {
    int32_t rel = 0;
    memcpy(&rel, X4P(rva + field), 4);
    return X4P(rva + length) + rel;
}
static int psuit_filter_ok(void) {
    void **vtable = NULL;
    void *filter = psuit_operand(0x70f80eu, 3, 7); /* lea r8,[rip+d32] */
    return read_local(filter, &vtable, 8) && vtable == (void **)(X4P(PSUIT_FILTER_VTABLE)) &&
           vtable[3] == (void *)(X4P(PSUIT_FILTER_TEST));
}
static void psuit_use_image(void) {
    psuit_fn.character = (void *(*)(void *))(X4P(0x7ab730));
    psuit_fn.suit_macro = (void *(*)(void *))(X4P(0x55fb00));
    psuit_fn.built_in = (void **(*)(void *, unsigned char))(X4P(0xa2c820));
    psuit_fn.component = (unsigned char *(*)(void *))(X4P(0x490430));
    psuit_fn.fill = (void (*)(void *, psuit_map *, void *, unsigned char))(X4P(0x8eff70));
    psuit_fn.tag_filter = (void *(*)(uint32_t, unsigned char))(X4P(0x8ee1d0));
    psuit_fn.ammo = (void *(*)(void *, psuit_map *, void *))(X4P(0x81e0d0));
    psuit_fn.first = (void *(*)(void *, void *, void *, const unsigned char *))(X4P(0x5b2450));
    psuit_fn.next = (void (*)(void *))(X4P(0x126410));
    psuit_fn.release = (void (*)(void *, size_t, unsigned))(X4P(0x174f74c));
    psuit_fn.filter = psuit_operand(0x70f80eu, 3, 7); /* lea r8,[rip+d32] */
    psuit_fn.bomb_tag = (const uint32_t *)psuit_operand(0x70f835u, 2, 6); /* mov ecx,[rip+d32] */
    psuit_fn.empty = (unsigned char **)psuit_operand(0x70f888u, 3, 7); /* mov rcx,[rip+d32] */
    psuit_fn.mask = (const unsigned char *)psuit_operand(0x70fd98u, 3, 7); /* lea r9,[rip+d32] */
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_kit) */
/* An MSVC std::string (inline below 16 bytes of capacity, size +0x10, capacity +0x18) that reads as an
 * identifier. */
static int psuit_string(const unsigned char *at, char *out, size_t room) {
    uint64_t size = 0, capacity = 0;
    const char *data = (const char *)at;
    if (!at || !read_local(at + 0x10, &size, 8) || !read_local(at + 0x18, &capacity, 8) || !size ||
        size >= room || capacity < size) {
        return 0;
    }
    if (capacity >= 16 && !read_local(at, &data, 8)) {
        return 0;
    }
    if (!data || !read_local(data, out, (size_t)size)) {
        return 0;
    }
    out[size] = 0;
    for (uint64_t i = 0; i < size; i++) {
        const char c = out[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_')) {
            return 0;
        }
    }
    return 1;
}
static void psuit_map_open(psuit_map *m) {
    memset(m, 0, sizeof(*m));
    m->capacity = 2;
}
static const unsigned char *psuit_entries(const psuit_map *m) {
    unsigned char *p = NULL;
    if (m->capacity == 2) {
        return m->storage;
    }
    memcpy(&p, m->storage, 8);
    return p;
}
/* The storage X4 grew a map into, freed as the eject frees L1 and L2. */
static void psuit_map_close(psuit_map *m) {
    void *p = NULL;
    if (m->capacity != 2) {
        memcpy(&p, m->storage, 8);
    }
    if (p && psuit_fn.release) {
        psuit_fn.release(p, (size_t)(((m->capacity << 4) + 0x3f) & ~(uint64_t)0x3f), 0x40u);
    }
    psuit_map_open(m);
}
static void psuit_add(psuit_list *l, const void *ware, uint32_t count) {
    if (!ware || !count) {
        return;
    }
    for (unsigned i = 0; i < l->n; i++) {
        if (l->w[i].ware == ware) {
            l->w[i].count += count;
            return;
        } /* as 8f12e0 adds to a ware it holds */
    }
    if (l->n >= PSUIT_WARES) {
        l->why = "too_many";
        return;
    }
    psuit_ware *w = &l->w[l->n];
    if (!psuit_string((const unsigned char *)ware + PSUIT_WARE_ID, w->id, sizeof(w->id))) {
        l->why = "ware_id";
        return;
    }
    w->ware = ware;
    w->count = count;
    ++l->n;
}
static void psuit_take(psuit_list *l, const psuit_map *m) {
    const unsigned char *e = psuit_entries(m);
    if (m->count > 4u * PSUIT_WARES || (m->count && !e)) {
        l->why = "map";
        return;
    }
    for (uint64_t i = 0; i < m->count; i++, e += 16) {
        uint64_t q = 0;
        uint32_t d = 0;
        if (!read_local(e, &q, 8) || !read_local(e + 8, &d, 4)) {
            l->why = "map";
            return;
        }
        psuit_add(l, (const void *)(uintptr_t)(q ^ (uint64_t)(uintptr_t)e), ((uint32_t)q & 0x7fffffffu) ^ d);
    }
}
/* What X4's eject would build slot k's suit from: P_k's suit macro and its wares, sorted by ware id. */
static int psuit_wares(unsigned k, psuit_list *l) {
    unsigned char *player = k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : NULL;
    volatile int ok = 0;
    psuit_map m;
    memset(l, 0, sizeof(*l));
    l->why = "-";
    psuit_map_open(&m);
    if (!player) {
        l->why = "no_player";
        return 0;
    }
    if (!psuit_fn.fill || !psuit_fn.filter) {
        l->why = "off";
        return 0;
    }
    __try {
        void *character = NULL, *inventory = NULL, *suit = NULL;
        if (read_local(player + PSUIT_CHARACTER, &character, 8) && character) {
            suit = psuit_fn.suit_macro(psuit_fn.character(character));
        }
        if (!suit) {
            l->why = "no_suit_macro";
        } else if (!psuit_string((const unsigned char *)suit + PSUIT_MACRO_ID, l->macro, sizeof(l->macro))) {
            l->why = "suit_macro_name";
        } else {
            if (read_local(player + PSUIT_INVENTORY, &inventory, 8) && inventory) {
                psuit_fn.fill(inventory, &m, psuit_fn.filter, 0);
            }
            psuit_take(l, &m);
            psuit_map_close(&m);
            void **range = psuit_fn.built_in(suit, 0), **at = NULL, **end = NULL;
            if (range && read_local(range, &at, 8) && read_local(range + 1, &end, 8) && at && end >= at &&
                end - at <= 64) {
                for (; at < end && !strcmp(l->why, "-"); at++) {
                    void *item = NULL, *ware = NULL;
                    unsigned char *holder = NULL, *properties = NULL;
                    if (!read_local(at, &item, 8)) {
                        break;
                    }
                    if (!item) {
                        if (!read_local(psuit_fn.empty, &holder, 8) || !holder) {
                            continue;
                        }
                        item = holder + PSUIT_EMPTY_MACRO;
                    }
                    if ((properties = psuit_fn.component(item)) &&
                        read_local(properties + PSUIT_MACRO_WARE, &ware, 8) && ware) {
                        psuit_add(l, ware, 1);
                    }
                }
            }
            ok = !strcmp(l->why, "-");
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        l->why = "fault";
        ok = 0;
        ++psuit_faults;
    }
    if (!ok) {
        return 0;
    }
    for (unsigned i = 1; i < l->n; i++) {
        for (unsigned j = i; j > 0 && strcmp(l->w[j - 1].id, l->w[j].id) > 0; j--) {
            psuit_ware t = l->w[j];
            l->w[j] = l->w[j - 1];
            l->w[j - 1] = t;
        }
    }
    ++psuit_lists;
    return 1;
}
/* "ware:count,..." of a list; its length, 0 when it does not fit. */
static size_t psuit_text(const psuit_list *l, char *out, size_t capacity) {
    size_t n = 0;
    if (!capacity) {
        return 0;
    }
    out[0] = 0;
    for (unsigned i = 0; i < l->n; i++) {
        int more = snprintf(out + n, capacity - n, "%s%s:%u", i ? "," : "", l->w[i].id, l->w[i].count);
        if (more < 0 || (size_t)more >= capacity - n) {
            out[0] = 0;
            return 0;
        }
        n += (size_t)more;
    }
    return n;
}
/* Slot k's suit: X4's ammunition step for each of its bomb launchers, from P_k's bombs. The launchers set. */
static unsigned psuit_ammo(unsigned k, unsigned char *suit) {
    unsigned char *player = k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : NULL;
    volatile unsigned n = 0;
    volatile int fault = 0;
    psuit_map m;
    if (!player || !suit || !psuit_fn.ammo) {
        return 0;
    }
    psuit_map_open(&m);
    __try {
        void *inventory = NULL, *chosen = NULL, *list = NULL, *filter = NULL;
        uint32_t tag = 0;
        _Alignas(16) unsigned char walk[0x28];
        if (read_local(player + PSUIT_INVENTORY, &inventory, 8) && inventory &&
            read_local(psuit_fn.bomb_tag, &tag, 4) && (filter = psuit_fn.tag_filter(tag, 0))) {
            psuit_fn.fill(inventory, &m, filter, 0);
        }
        (void)read_local(player + PSUIT_BOMB_CHOSEN, &chosen, 8);
        if (read_local(suit + PSUIT_COMPONENTS, &list, 8) && list) {
            memset(walk, 0, sizeof(walk));
            psuit_fn.first(walk, (unsigned char *)list + 8, NULL, psuit_fn.mask);
            for (unsigned guard = 0; guard < 256; guard++) {
                unsigned char *bucket = NULL;
                void **items = NULL, **last = NULL, *weapon = NULL, **vtable = NULL;
                uint32_t index = 0;
                memcpy(&bucket, walk, 8);
                if (!bucket) {
                    break;
                }
                memcpy(&index, walk + 0x10, 4);
                if (read_local(bucket, &items, 8) && read_local(bucket + 8, &last, 8) && items &&
                    last > items && index < (size_t)(last - items)) {
                    (void)read_local(items + index, &weapon, 8);
                }
                if (weapon && read_local(weapon, &vtable, 8) && vtable &&
                    ((unsigned char (*)(void *, unsigned))vtable[PSUIT_IS_CLASS])(weapon, PSUIT_LAUNCHER)) {
                    psuit_fn.ammo(weapon, &m, chosen);
                    ++n;
                }
                psuit_fn.next(walk);
            }
        }
        psuit_map_close(&m);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        ++psuit_faults;
    }
    psuit_launchers += n;
    return n;
}
static void pvehk_groups(unsigned k, unsigned char *suit) {
    const unsigned char *from = pslots[k].player;
    volatile unsigned n = 0;
    int fault = 0;
    if (!pvehk_fn.install || !suit) {
        return;
    }
    if (!pvehk_table_any(from, PVEHK_WEAPONS_PRIMARY) && !pvehk_table_any(from, PVEHK_WEAPONS_SECONDARY)) {
        from = pslot_p1; /* P_k keeps none */
    }
    if (!from) {
        return;
    }
    __try {
        n += pvehk_equip_table(suit, from, PVEHK_WEAPONS_PRIMARY, 1);
        n += pvehk_equip_table(suit, from, PVEHK_WEAPONS_SECONDARY, 0);
        int primary = -1, secondary = -1;
        unsigned char *macro = NULL, *data = NULL;
        unsigned primaries = 0, secondaries = 0;
        if (read_local(from + PVEHK_ACTIVE_PRIMARY, &primary, 4) &&
            read_local(from + PVEHK_ACTIVE_SECONDARY, &secondary, 4) && read_local(suit + 0x60, &macro, 8) &&
            macro && (data = pvehk_fn.macro_data(macro)) && read_local(data + 0x10b8, &primaries, 4) &&
            read_local(data + 0x10bc, &secondaries, 4)) {
            if (primary >= 0 && (unsigned)primary < primaries) {
                pvehk_fn.activate(suit, (unsigned)primary, 1);
            }
            if (secondary >= 0 && (unsigned)secondary < secondaries) {
                pvehk_fn.activate(suit, (unsigned)secondary, 0);
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    pvehk_weapons += n;
    if (fault) {
        ++pvehk_equip_faults;
    }
}
/* The rest of X4's eject for a suit it built, in its order: the weapon groups, then the launchers'
 * ammunition. */
static void pvehk_equip(unsigned k, unsigned char *suit) {
    pvehk_groups(k, suit);
    (void)psuit_ammo(k, suit);
}
#endif

/* Pilot death, part: the start of a slot's suit as X4's eject gives it, and a second of its velocity
 * (diagnostic). */

/* ---- The suit's start ---- */

/* X4's transporter "Use Spacesuit" starts the suit at the ship's exit with the ship's velocity plus 2 m/s;
 * MD's suit came out at rest. At the tick slot k is seated in its suit the same steps run for the ship it
 * leaves, on every client: the suit gets X4's exit pose and velocity.
 * Status: launch=launched/skipped/why/the last velocity. */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_state.rs) */
static uint64_t pvehk_launches, pvehk_launch_skips;
static float pvehk_launch_velocity[3];
static const char *pvehk_launch_why = "-";
static pvehk_watch_slot pvehk_watch[PILOT_SLOTS];
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_launch) */
static int pvehk_is(void *component, int cls) {
    void **vtable = NULL;
    if (!component || !read_local(component, &vtable, 8) || !vtable) {
        return 0;
    }
    return ((unsigned char (*)(void *, int))vtable[0x11e8u / 8u])(component, cls) != 0;
}
static unsigned char *pvehk_zone_of(unsigned char *component) {
    unsigned char *p = NULL;
    if (!component || !read_local(component + 0x70, &p, 8)) {
        return NULL;
    }
    for (unsigned depth = 0; p && depth < 16; depth++) {
        if (pvehk_is(p, PVEHK_ZONE_CLASS)) {
            return p;
        }
        if (!read_local(p + 0x70, &p, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static void pvehk_launch_skip(const char *why) {
    pvehk_launch_why = why;
    ++pvehk_launch_skips;
}
/* X4's exit pose and push from the ship, a linear controller of both set on the suit (the setter runs even
 * when the constructor answers NULL): the controller, NULL when no memory; the velocity into `given`. */
static unsigned char *pvehk_motion(unsigned char *suit, void **vtable, unsigned char *ship,
                                   unsigned char *zone, double now, float given[3]) {
    _Alignas(16) float pose[16], velocity[8];
    memset(pose, 0, sizeof(pose));
    pose[4] = pose[9] = pose[14] = 1.0f;
    memset(velocity, 0, sizeof(velocity));
    pvehk_lf.place(ship, pose, velocity, PVEHK_PUSH, zone, now);
    unsigned char *memory = pvehk_lf.allocate(PVEHK_LINEAR_SIZE, 0, 0, 0, 0x10);
    if (!memory) {
        return NULL;
    }
    unsigned char *controller = pvehk_lf.linear(memory, pose, velocity, now, 1);
    ((void (*)(void *, void *, unsigned char, unsigned char))vtable[PVEHK_SET_MOVEMENT])(suit, controller,
                                                                                         1, 0);
    memcpy(given, velocity, 3 * sizeof(float));
    return controller;
}
/* The eject's later steps are on unless the arming's suit value has bit 2 (native_gate_pilot_death_suit_hatch
 * false); every function there. */
static int pvehk_exit_on(void) {
    return !(pdeath_suit & 2);
}
static int pvehk_exit_ready(void) {
    return pvehk_x.path_of && pvehk_x.assist && pvehk_x.reference && pvehk_x.filter && pvehk_x.first &&
           pvehk_x.admit && pvehk_x.open && pvehk_x.hatch_class;
}
/* The suit's path as the eject leaves it: its mode through the path's slot, no flight assist, the ship left
 * (its id) as the forced reference. */
static void pvehk_exit_path(unsigned char *suit, uint64_t ship_id) {
    unsigned char *path = pvehk_x.path_of(suit, 1), **table = NULL;
    if (path && read_local(path, &table, 8) && table) {
        ((void (*)(unsigned char *, unsigned))table[X4_SUIT_EXIT_PATH_MODE_SLOT])(path,
                                                                                  X4_SUIT_EXIT_PATH_MODE);
    }
    pvehk_x.assist(suit, 0);
    if ((path = pvehk_x.path_of(suit, 1))) {
        pvehk_x.reference(path, ship_id);
    }
}
/* The eject's steps after the controller, as X4 runs them for its own player: the suit's path, then the
 * ship's suit hatch (the eject's filter) takes the suit and opens with its door animation (a ship without
 * one: its entry time raised), the ship left noted on a suit with a body. */
static void pvehk_exit(unsigned k, unsigned char *suit, unsigned char *ship, double now) {
    uint64_t ship_id = 0, body = 0;
    (void)read_local(ship + 8, &ship_id, 8);
    pvehk_exit_path(suit, ship_id);
    unsigned char *chosen = pvehk_x.filter(ship, pvehk_x.hatch_class, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0);
    unsigned char *hatch = NULL;
    pvehk_x.first(ship, &hatch, chosen);
    if (hatch) {
        pvehk_x.admit(hatch, suit);
        pvehk_x.open(hatch);
        ++pvehk_x.counts[1];
        pdeath_event("hatch", k);
    } else {
        unsigned char **table = NULL;
        if (read_local(ship, &table, 8) && table) {
            ((void (*)(unsigned char *, double))table[X4_SLOT_CONTAINER_RAISE_OWN_ENTRY_TIME_TO_AT_LEAST])(
                    ship, now + PVEHK_ENTRY_DELAY);
        }
        ++pvehk_x.counts[2];
        pdeath_event("nohatch", k);
    }
    if (read_local(suit + X4_SUIT_EXIT_SUIT_BODY, &body, 8) && body) {
        memcpy(suit + X4_SUIT_EXIT_SUIT_LEFT_SHIP, &ship_id, 8);
        memcpy(suit + X4_SUIT_EXIT_SUIT_LEFT_TIME, &now, 8);
    }
    ++pvehk_x.counts[0];
}
/* Slot k's suit, `ship` the one it leaves: X4's start (above), then (on) the eject's later steps under
 * their own guard. 1 given, 0 not (the why counted). */
static int pvehk_launch(unsigned k, unsigned char *suit, unsigned char *ship) {
    if (!pvehk_lf.place || !pvehk_lf.velocity || !pvehk_lf.linear || !pvehk_lf.allocate) {
        pvehk_launch_skip("functions");
        return 0;
    }
    if (!suit || !ship || suit == ship) {
        pvehk_launch_skip("objects");
        return 0;
    }
    /* The linear controller's pose is interpreted in the suit's own parent zone; prefer the suit's zone
     * (falling back to the ship's zone when the suit has no zone parent yet) so inter-zone differences
     * between ship and suit never offset the suit by the zone origin delta (Known-Issue #35). */
    unsigned char *zone = pvehk_zone_of(suit);
    if (!zone) {
        zone = pvehk_zone_of(ship);
    }
    double now = 0;
    void **vtable = NULL;
    if (!zone) {
        pvehk_launch_skip("zone");
        return 0;
    }
    if (!pnat_fn.time || !pnat_fn.time(&now)) {
        pvehk_launch_skip("time");
        return 0;
    }
    if (!read_local(suit, &vtable, 8) || !vtable || !vtable[PVEHK_SET_MOVEMENT]) {
        pvehk_launch_skip("vtable");
        return 0;
    }
    float velocity[3] = {0, 0, 0};
    int fault = 0;
    unsigned char *controller = NULL;
    __try {
        controller = pvehk_motion(suit, vtable, ship, zone, now, velocity);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        pvehk_launch_skip("fault");
        return 0;
    }
    if (!controller) {
        pvehk_launch_skip("allocate");
        return 0;
    }
    if (pvehk_exit_on() && pvehk_exit_ready()) {
        __try {
            pvehk_exit(k, suit, ship, now);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            pdeath_event("exitfault", k);
        }
    }
    memcpy(pvehk_launch_velocity, velocity, sizeof(pvehk_launch_velocity));
    pvehk_launch_why = "-";
    ++pvehk_launches;
    return 1;
}

/* ---- The suit watch (diagnostic) ---- */

/* A second of a suit's velocity after a slot got into it, as events suitv:k@x/y/z (m/s in the suit's zone),
 * and its movement controller's class at the first row and every change, suitc:k@<vtable RVA, 0 none, h
 * outside>. */
static void pvehk_watch_start(unsigned k, unsigned char *suit, uint64_t tick) {
    uint64_t id = 0;
    if (k < 1 || k > PILOT_SLOTS || !suit || !read_local(suit + 8, &id, 8)) {
        return;
    }
    pvehk_watch[k - 1].suit = suit;
    pvehk_watch[k - 1].id = id;
    pvehk_watch[k - 1].until = tick + PVEHK_WATCH_TICKS;
    pvehk_watch[k - 1].movement = (void *)1;
}
static void pvehk_watch_add(const char *kind) {
    int n = snprintf(pdeath_events + pdeath_event_length, sizeof(pdeath_events) - pdeath_event_length, "%s%s",
                     pdeath_event_length ? "," : "", kind);
    if (n > 0 && pdeath_event_length + (size_t)n < sizeof(pdeath_events)) {
        pdeath_event_length += (size_t)n;
    }
}
static void pvehk_watch_row(unsigned k, uint64_t tick) {
    if (k < 1 || k > PILOT_SLOTS || !pvehk_watch[k - 1].suit) {
        return;
    }
    unsigned char *suit = pvehk_watch[k - 1].suit;
    uint64_t id = 0;
    double now = 0;
    void *movement = NULL, *vtable = NULL;
    char kind[64];
    if (tick > pvehk_watch[k - 1].until || !read_local(suit + 8, &id, 8) || id != pvehk_watch[k - 1].id ||
        !pvehk_lf.velocity) {
        memset(&pvehk_watch[k - 1], 0, sizeof(pvehk_watch[k - 1]));
        return;
    }
    if (read_local(suit + PVEHK_MOVEMENT, &movement, 8) && movement != pvehk_watch[k - 1].movement) {
        pvehk_watch[k - 1].movement = movement;
        if (movement && !read_local(movement, &vtable, 8)) {
            vtable = NULL;
        }
        const uintptr_t at = (uintptr_t)vtable, base = (uintptr_t)image;
        if (!movement) {
            snprintf(kind, sizeof(kind), "suitc:%u@0", k);
        } else if (base && at > base && X4RB(base, at) < 0x8000000u) {
            snprintf(kind, sizeof(kind), "suitc:%u@%x", k, (unsigned)(X4RB(base, at)));
        } else {
            snprintf(kind, sizeof(kind), "suitc:%u@h", k);
        }
        pvehk_watch_add(kind);
    }
    unsigned char *zone = pvehk_zone_of(suit);
    _Alignas(16) float v[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    int fault = 0;
    if (!zone || !pnat_fn.time || !pnat_fn.time(&now)) {
        return;
    }
    __try {
        pvehk_lf.velocity(suit, v, now, zone, 0, 1, NULL);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        return;
    }
    snprintf(kind, sizeof(kind), "suitv:%u@%.3f/%.3f/%.3f", k, v[0], v[1], v[2]);
    pvehk_watch_add(kind);
}
#endif
