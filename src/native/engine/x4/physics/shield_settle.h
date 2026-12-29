/* Shield settle: a recharged shield is written down as full by the step alone, alike on every PC.
 * X4 keeps a shield as the value and time of its last change and works out the rest when asked; the first
 * to ask after the recharge has ended writes "full, time 0". A menu or the HUD asks on one PC alone. When a
 * generator then comes, goes, breaks or is repaired, X4 reckons on from what stands there: two PCs had two
 * shields (a real game of 27 December). Now asking writes nothing, and right before a group's figures change
 * the step itself writes a full shield down, as X4 does for the ship everybody looks at. A ship's boost
 * energy is kept and asked for in the same way: asking for it writes nothing either.
 * Turn on: native_gate_shield_settle (a session default; Windows gate). History:
 * docs/native/history/shield_state.md */

/* Entry points.
 *   shs_arm()                gate.shield_settle(1), once the pilot modules know the game's image
 *   shs_restore()            the stop: X4's bytes back
 *   shs_status(out, size)    gate.shield_settle_status()
 *   shs_add, shs_remove      called by X4 through the page's two stubs, in place of the calls they replace */

/* ---- The places in X4 ---- */

enum {
    SHS_ASK, /* the getter's write: never taken */
    SHS_ASK_BOOST, /* the same in the boost energy's getter */
    SHS_SHIP_ADD, /* a generator comes to a ship, to a station; one's hull or state changes */
    SHS_STATION_ADD,
    SHS_CHANGE,
    SHS_REMOVE, /* a generator goes */
    SHS_SITES
};
#define SHS_ADD_STUB 0u
#define SHS_REMOVE_STUB 32u
#define SHS_ROWS 24 /* crash note rows, for a reader of the log */

typedef char (*shs_add_fn)(void *group, void *generator);
typedef struct {
    x4_patch_site site[SHS_SITES];
    unsigned char *page;
    const char *why;
    volatile LONG64 changes, settled; /* figures about to change in a step; full shields then written down */
} shs_state;
static shs_state *shs_self(void) {
    static shs_state state = {.why = "-"};
    return &state;
}

/* ---- A full shield is written down ---- */

typedef struct {
    double value, changed, maximum, delay;
    float rate, factor, mods[3];
    uint64_t generators;
} shs_figures;
/* The group's figures, checked as the census checks them (shield_state.h); 0: no shield group. */
static int shs_read(const unsigned char *group, shs_figures *f) {
    const unsigned char *source = NULL, *owner = NULL, *modifiers = NULL;
    uintptr_t list[2] = {0, 0};
    for (unsigned i = 0; i < 3; i++) {
        f->mods[i] = 1.0f;
    }
    if (!group || !x4_shield_group_read_recharge_source_at(group, &source, 8) ||
        source != X4P(X4_RVA_SHIELD_RECHARGE_SOURCE_VTABLE) ||
        !x4_shield_recharge_source_read_group_at(group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE, &owner, 8) ||
        owner != group || !x4_shield_group_read_generators_at(group, list, 16) || list[1] < list[0] ||
        !x4_shield_group_read_value_at(group, &f->value, 8) ||
        !x4_shield_group_read_changed_time_at(group, &f->changed, 8) ||
        !x4_shield_group_read_maximum_at(group, &f->maximum, 8) ||
        !x4_shield_group_read_delay_at(group, &f->delay, 8) ||
        !x4_shield_group_read_rate_at(group, &f->rate, 4) ||
        !x4_shield_group_read_factor_at(group, &f->factor, 4) ||
        !x4_shield_group_read_modifiers_at(group, &modifiers, 8) ||
        (modifiers && !x4_shield_modifiers_read_factors_at(modifiers, f->mods, 12))) {
        return 0;
    }
    f->generators = (list[1] - list[0]) / 8u;
    return 1;
}
/* A shield that is full at now gets value = maximum and time = 0: the census's canonical form, which is alike
 * on every PC whoever has asked for the shield before. 1: it stood there otherwise. */
static int shs_settle_at(unsigned char *group, double now) {
    shs_figures f;
    double full = 0;
    const double never = 0;
    if (!shs_read(group, &f) || !shield_full_at(f.value, f.changed, f.maximum, f.delay, f.rate, f.factor,
                                                f.generators, f.mods, now, &full)) {
        return 0;
    }
    if (!memcmp(&f.value, &full, 8) && !memcmp(&f.changed, &never, 8)) {
        return 0;
    }
    memcpy(group + X4_OFF_SHIELD_GROUP_VALUE, &full, 8);
    memcpy(group + X4_OFF_SHIELD_GROUP_CHANGED_TIME, &never, 8);
    return 1;
}
static void crash_note_write(const char *text, int length); /* diagnostics/crash_note.h */
static void shs_note(const unsigned char *group, double now, LONG64 settled) {
    uint64_t child = 0;
    double value = 0;
    char row[192];
    (void)x4_shield_group_read_child_at(group, &child, 8);
    (void)x4_shield_group_read_value_at(group, &value, 8);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE SHIELD_SETTLED n=%lld tick=%llu time=%.3f child=%llx "
                           "full=%.3f\r\n",
                           (long long)settled, (unsigned long long)stats.completed + 1u, now,
                           (unsigned long long)child, value);
    if (n > 0 && (size_t)n < sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* Right before a group's figures change. In a step alone, by the step's own time: a load puts a group
 * together generator by generator, and its saved value must not be cut to what the first of them holds. */
static void shs_change(unsigned char *group) {
    shs_state *s = shs_self();
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    double now = 0;
    if (!stats.active || boot_phase != 3 || !slots || !slots[0] ||
        !x4_thread_block_read_game_time_at(slots[0], &now, 8) || !isfinite(now)) {
        return;
    }
    InterlockedIncrement64(&s->changes);
    if (shs_settle_at(group, now)) {
        const LONG64 settled = InterlockedIncrement64(&s->settled);
        if (settled <= SHS_ROWS) {
            shs_note(group, now, settled);
        }
    }
}

/* ---- Called by X4 (any thread that builds or steps) ---- */

/* X4's AddGenerator: with a generator on the list already its caller adds up all figures anew. */
static __attribute__((noinline)) char shs_add(unsigned char *group, void *generator) {
    const shs_add_fn x4 = (shs_add_fn)(void *)X4P(X4_RVA_SHIELD_GROUP_ADD_GENERATOR);
    shs_change(group);
    return x4(group, generator);
}
/* X4's memmove over the leaving generator's place in the group's list. The group: the stub, from its rbp. */
static __attribute__((noinline)) void *shs_remove(void *to, const void *from, size_t bytes,
                                                  unsigned char *group) {
    shs_change(group);
    return memmove(to, from, bytes);
}

/* ---- In and out ---- */

static int shs_installed(void) {
    int n = 0;
    for (unsigned i = 0; i < SHS_SITES; i++) {
        n += x4_patch_owned(&shs_self()->site[i]);
    }
    return n;
}
/* Every X4 function whose code we lean on is the one we read. */
static int shs_known(void) {
    static const x4_function *const needs[] = {
            &x4_pin_shield_group_current_value,     &x4_fn_shield_group_add_generator,
            &x4_fn_defensible_component_connected,  &x4_fn_defensible_refresh_shield_group,
            &x4_pin_defensible_removed_generator_loop, &x4_fn_container_component_connected,
            &x4_pin_boost_energy_current_value};
    static unsigned char copy[0x400];
    return shield_canonical_pins() && x4_require(needs, sizeof(needs) / sizeof(needs[0]), copy, sizeof(copy));
}
/* The page's two stubs: a jump to shs_add; mov r9,rbp (the group) and a jump to shs_remove. */
static int shs_stubs(unsigned char *page) {
    DWORD old, ignored;
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(page + SHS_ADD_STUB, (const unsigned char *)(uintptr_t)shs_add);
    page[SHS_REMOVE_STUB] = 0x49;
    page[SHS_REMOVE_STUB + 1u] = 0x89;
    page[SHS_REMOVE_STUB + 2u] = 0xe9;
    pview_abs_jump(page + SHS_REMOVE_STUB + 3u, (const unsigned char *)(uintptr_t)shs_remove);
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PVIEW_PAGE);
    return 1;
}
static void shs_aim(shs_state *s) {
    static const char owner[] = "shield_settle";
    const unsigned char *add = s->page + SHS_ADD_STUB;
    x4_patch_aim_always(&s->site[SHS_ASK], &x4_site_shield_group_current_value_write_branch, owner);
    x4_patch_aim_always(&s->site[SHS_ASK_BOOST], &x4_site_boost_energy_current_value_write_branch, owner);
    x4_patch_aim_call(&s->site[SHS_SHIP_ADD], &x4_site_defensible_connected_add_generator_call, owner, add);
    x4_patch_aim_call(&s->site[SHS_STATION_ADD], &x4_site_container_connected_add_generator_call, owner, add);
    x4_patch_aim_call(&s->site[SHS_CHANGE], &x4_site_defensible_refresh_add_generator_call, owner, add);
    x4_patch_aim_call(&s->site[SHS_REMOVE], &x4_site_defensible_removed_generator_list_call, owner,
                      s->page + SHS_REMOVE_STUB);
}
/* The stop, or an arming that failed half way: X4's bytes back. 1: all of them. */
static int shs_restore(void) {
    int back = 1;
    for (unsigned i = 0; i < SHS_SITES; i++) {
        x4_patch_site *site = &shs_self()->site[i];
        back &= !site->installed || x4_patch_restore(site);
    }
    return back;
}
/* 1: all places are ours. All or none: with some of them the PCs would not be alike. */
static int shs_arm(void) {
    shs_state *s = shs_self();
    if (shs_installed() == SHS_SITES) {
        return 1;
    }
    s->why = !pnat_base ? "no_image" : !shs_known() ? "pins" : "-";
    if (s->why[0] != '-') {
        return 0;
    }
    if (!s->page && !(s->page = pslot_alloc_page())) {
        s->why = "page";
        return 0;
    }
    if (!shs_stubs(s->page)) {
        s->why = "protect";
        return 0;
    }
    shs_aim(s);
    for (unsigned i = 0; i < SHS_SITES; i++) {
        x4_patch_site *site = &s->site[i];
        if (!site->aimed || (i > SHS_ASK_BOOST && !x4_patch_reaches(site, s->page)) ||
            !x4_patch_install(site)) {
            s->why = "site";
            (void)shs_restore();
            return 0;
        }
    }
    return 1;
}
/* sites: ours of all; changes: figures about to change in a step; settled: full shields written down. */
static int shs_status(char *out, size_t capacity) {
    const shs_state *s = shs_self();
    const int n = snprintf(out, capacity, "sites=%d/%d changes=%lld settled=%lld why=%s", shs_installed(),
                           (int)SHS_SITES, (long long)s->changes, (long long)s->settled, s->why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
