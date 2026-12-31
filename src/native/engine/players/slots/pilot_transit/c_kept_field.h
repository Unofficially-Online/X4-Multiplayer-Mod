/* players/slots/pilot_transit, kept C part (both builds): the cockpit of players 2..N in a damaging field.
 * X4's FixedDamageSource 0xee1a50 (radiation, the Tide's wave, electrostatic fields) hurts every ship in the field,
 * and shows the field's effect only in the cockpit of X4's own player's ship. Behind its damage call a stub tells us of
 * every hurt ship; one that this client's own player is in is noted with the field's effect, at the field's own
 * delays (kept here: the field's own next time stays X4's player's, simulation state). The next UI frame in the
 * scope starts it as X4 does, through X4's own maker of a cockpit effect 0x3ca1b0, whose look-up of the gate's effect
 * takes the noted one while ours runs. Nothing of the step is written. */

#define PTRAN_FIELD_SITE 0xee1f56u /* cmp byte [rbp+0x298], 0: the damage call's hull answer */
#define PTRAN_FX_SITE 0x3ca422u    /* mov r8, rax; mov rdx, rax: the gate's effect into both arguments */
#define PTRAN_FIELD_HULL 0x1100u   /* DamageField: the effect of a hull hit */
#define PTRAN_FIELD_SHIELD 0x1108u /* the effect of a shield hit */
#define PTRAN_FIELD_DELAYS 0x1110u /* double least, most: seconds between two effects */
#define PTRAN_FIELD_STUB 0x40u     /* the stubs' places in the module's page */
#define PTRAN_FX_STUB 0x60u
#define PTRAN_FIELD_KEPT 16u /* fields whose next time is kept */
static const struct {
    unsigned rva, size;
    const char *sha;
} ptran_field_pins[] = {
        {0xee1f56u, 0xf4u, "16a0fe82f4961f3c31a822cb680f3e6d329aadc3c32d25e6ac439f4fcf326160"}, /* the branch */
        {0xee21deu, 0x42u, "af3657a0ca9f0ad953658a97bc4964ee218d5a8d181f29aedd39c512fbb57237"}, /* the delays */
        {0x9f7a40u, 0xe9u, "8efce9c56d221e55412198e61584bd1e1085e0551a1ca36db0ccdb650afe2f0d"}, /* the ship */
        {0x9f9130u, 0x82u, "74eac97f69c901de540e54524864987a89dad46288df157445f35db75968cf8b"}}; /* the cockpit */
static const unsigned char ptran_field_original[7] = {0x80, 0xbd, 0x98, 0x02, 0, 0, 0};
static const unsigned char ptran_fx_original[6] = {0x4c, 0x8b, 0xc0, 0x48, 0x8b, 0xd0};

static int ptran_field_ready, ptran_field_in; /* X4's code is as read; the two places are ours */
static ptran_out_fn ptran_field_occupied, ptran_field_cockpit;
static unsigned char ptran_field_patched[7], ptran_fx_patched[6];
__attribute__((used)) static void *volatile ptran_fx_wanted; /* read in 0x3ca1b0; NULL: the gate's own effect */
static volatile LONG64 ptran_field_ship; /* the noted ship's runtime ID, 0 none */
static void *ptran_field_effect;
static unsigned ptran_field_last; /* the noted field's place in ptran_field_next */
static struct {
    unsigned char *field;
    double due;
} ptran_field_next[PTRAN_FIELD_KEPT];
static unsigned ptran_field_turn;
/* hits on the own ship; effects started, in the cockpit / on the ship seen from outside; held by the delay; a field
 * without an effect; the player or its cockpit gone; faults */
static volatile LONG64 ptran_field_hits, ptran_field_shown, ptran_field_outside, ptran_field_held, ptran_field_none,
        ptran_field_gone, ptran_field_faults;

static void ptran_field_pins_read(void) {
    ptran_field_ready = 0;
    for (unsigned i = 0; i < sizeof(ptran_field_pins) / sizeof(*ptran_field_pins); i++) {
        if (!hash_ok(X4P(ptran_field_pins[i].rva), ptran_field_pins[i].size, ptran_field_pins[i].sha)) {
            pin_failed_rva = ptran_field_pins[i].rva;
            return;
        }
    }
    ptran_field_occupied = (ptran_out_fn)(void *)(X4P(0x9f7a40u));
    ptran_field_cockpit = (ptran_out_fn)(void *)(X4P(0x9f9130u));
    ptran_field_ready = 1;
}

/* The ship a player is in, on its seat or on foot (X4 asks the same way at 0xee1fca). */
static unsigned char *ptran_field_ship_of(unsigned char *player) {
    unsigned char *c = NULL;
    if (!player || !x4_component_read_parent_at(player, &c, 8)) {
        return NULL;
    }
    __try {
        for (unsigned depth = 0; c && depth < 32; depth++) {
            unsigned char (**vtable)(void *, int) = NULL;
            if (!x4_component_read_vtable_at(c, &vtable, 8) || !vtable) {
                return NULL;
            }
            if (vtable[X4_SLOT_COMPONENT_IS_CLASS](c, X4_COMPONENT_CLASS_SHIP)) {
                return c;
            }
            if (!x4_component_read_parent_at(c, &c, 8)) {
                return NULL;
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return NULL;
    }
    return NULL;
}

/* The place of a field's next time: its own, else a new one in turn. */
static unsigned ptran_field_place(unsigned char *field) {
    for (unsigned i = 0; i < PTRAN_FIELD_KEPT; i++) {
        if (ptran_field_next[i].field == field) {
            return i;
        }
    }
    const unsigned i = ptran_field_turn++ % PTRAN_FIELD_KEPT;
    ptran_field_next[i].field = field;
    ptran_field_next[i].due = -1.0;
    return i;
}

/* Called by the stub behind X4's damage of one ship in a field (the simulation's thread), X4's answers unchanged. */
static void ptran_field_hurt(unsigned char *ship, unsigned char *field, unsigned hull, unsigned shield, float strength,
                             const double *now) {
    if (!ptran_field_in || !ship || !field || (!hull && !shield) || pres_slot < 2 || pres_slot > PILOT_SLOTS ||
        ptran_field_ship_of((unsigned char *)pslots[pres_slot].player) != ship) {
        return;
    }
    InterlockedIncrement64(&ptran_field_hits);
    void *effect = NULL;
    double delays[2] = {0, 0}, time = 0;
    uint64_t id = 0;
    if (!read_local(field + (hull ? PTRAN_FIELD_HULL : PTRAN_FIELD_SHIELD), &effect, 8) || !effect ||
        !read_local(field + PTRAN_FIELD_DELAYS, delays, 16) || !read_local(now, &time, 8) ||
        !read_local(ship + 8, &id, 8) || !id) {
        InterlockedIncrement64(&ptran_field_none);
        return;
    }
    const unsigned place = ptran_field_place(field);
    const double due = ptran_field_next[place].due, longest = delays[0] > delays[1] ? delays[0] : delays[1];
    if (time <= due && due <= time + longest) { /* a due time further off is of another world (a load) */
        InterlockedIncrement64(&ptran_field_held);
        return;
    }
    ptran_field_next[place].due = time + delays[0] + (delays[1] - delays[0]) * (double)(1.0f - strength);
    ptran_field_last = place;
    ptran_field_effect = effect;
    InterlockedExchange64(&ptran_field_ship, (LONG64)id);
}

/* Every UI frame in this client's own presentation scope, behind the gate's: X4's branch for the noted ship. */
static void ptran_field_pass(void) {
    if (!ptran_field_in || !InterlockedCompareExchange(&pres_open, 0, 0)) {
        return;
    }
    const uint64_t noted = (uint64_t)InterlockedExchange64(&ptran_field_ship, 0);
    if (!noted) {
        return;
    }
    int fault = 0;
    volatile int shown = 0;
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    __try {
        void *ship = NULL, *cockpit = NULL;
        uint64_t id = 0;
        ptran_field_occupied(NULL, &ship);
        if (ship && read_local((unsigned char *)ship + 8, &id, 8) && id == noted) {
            ptran_field_cockpit(NULL, &cockpit);
        }
        if (cockpit) {
            /* X4 asks the cockpit's part at +0x58 whether it is in the picture; else the effect goes to the ship */
            unsigned char (***part)(void *, int) = *(unsigned char (****)(void *, int))((unsigned char *)cockpit + 0x58);
            const int inside = (*part)[5](part, 0) != 0;
            ptran_fx_wanted = ptran_field_effect;
            ptran_fn.fx(inside ? cockpit : ship);
            shown = inside ? 1 : 2;
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    ptran_fx_wanted = NULL;
    pres_rng_back(rng, word);
    if (fault) {
        InterlockedIncrement64(&ptran_field_faults);
        ptran_field_in = 0; /* the stubs stay and do nothing; the gate's own part goes on */
    } else if (shown) {
        InterlockedIncrement64(shown == 1 ? &ptran_field_shown : &ptran_field_outside);
    } else {
        ptran_field_next[ptran_field_last].due = -1.0; /* as X4: no effect, no delay */
        InterlockedIncrement64(&ptran_field_gone);
    }
}

/* ---- The two places ---- */

/* X4 comes here from the two places, through a jump in the module's page. */
__attribute__((used)) static void (*ptran_field_hurt_ptr)(unsigned char *, unsigned char *, unsigned, unsigned, float,
                                                          const double *) = ptran_field_hurt;
/* In place of X4's compare behind its damage call: rdi the ship, r12 the field, [rbp+0x298] and [rsp+0x44] of X4's
 * frame the two answers, xmm11 the strength, rbx+r14 the thread's game time. X4's rax goes back, its compare is made
 * last. ptran_field_hurt lets no exception out, so nothing unwinds through here. */
__attribute__((naked)) static void ptran_field_entry(void) {
    __asm__ volatile("subq $0x38, %rsp\n\tmovq %rax, 0x30(%rsp)\n\t"
                     "movq %rdi, %rcx\n\tmovq %r12, %rdx\n\tmovzbl 0x298(%rbp), %r8d\n\tmovzbl 0x84(%rsp), %r9d\n\t"
                     "movss %xmm11, 0x20(%rsp)\n\tleaq (%rbx,%r14), %rax\n\tmovq %rax, 0x28(%rsp)\n\t"
                     "callq *ptran_field_hurt_ptr(%rip)\n\t"
                     "movq 0x30(%rsp), %rax\n\taddq $0x38, %rsp\n\tcmpb $0, 0x298(%rbp)\n\tretq\n\t");
}
/* In place of X4's two moves in 0x3ca1b0: rax the gate's effect, both arguments ours while one is wanted. */
__attribute__((naked)) static void ptran_fx_entry(void) {
    __asm__ volatile("movq ptran_fx_wanted(%rip), %rdx\n\ttestq %rdx, %rdx\n\tcmoveq %rax, %rdx\n\t"
                     "movq %rdx, %r8\n\tretq\n\t");
}
static void ptran_field_write(unsigned char *page) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *const to[2] = {(void *)ptran_field_entry, (void *)ptran_fx_entry};
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *p = page + (i ? PTRAN_FX_STUB : PTRAN_FIELD_STUB);
        memcpy(p, jump, 6);
        memcpy(p + 6, &to[i], 8);
    }
}
/* call rel32 to `to`, then `n - 5` bytes of padding; 0 when it does not reach. */
static int ptran_field_call(unsigned char *out, unsigned n, unsigned site, const unsigned char *to) {
    const intptr_t d = (intptr_t)to - (intptr_t)(X4B(pnat_base, site) + 5);
    if (d < INT32_MIN || d > INT32_MAX) {
        return 0;
    }
    const int32_t rel = (int32_t)d;
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
    if (n == 7) {
        out[5] = 0x66;
    }
    out[n - 1] = 0x90;
    return 1;
}
/* Behind the gate's place (ptran_install): both places or neither. Left out, the row says 0. */
static void ptran_field_install(void) {
    if (!ptran_field_ready || ptran_field_in ||
        !ptran_field_call(ptran_field_patched, 7, PTRAN_FIELD_SITE, ptran_page + PTRAN_FIELD_STUB) ||
        !ptran_field_call(ptran_fx_patched, 6, PTRAN_FX_SITE, ptran_page + PTRAN_FX_STUB) ||
        !pview_cas(PTRAN_FX_SITE, ptran_fx_original, ptran_fx_patched, 6)) {
        return;
    }
    if (!pview_cas(PTRAN_FIELD_SITE, ptran_field_original, ptran_field_patched, 7)) {
        pview_cas(PTRAN_FX_SITE, ptran_fx_patched, ptran_fx_original, 6);
        return;
    }
    memset(ptran_field_next, 0, sizeof(ptran_field_next));
    InterlockedExchange64(&ptran_field_ship, 0);
    ptran_field_in = 1;
}
/* A place already given back or not ours is left as it is: the CAS refuses. */
static void ptran_field_uninstall(void) {
    ptran_field_in = 0;
    if (ptran_field_patched[0]) {
        pview_cas(PTRAN_FIELD_SITE, ptran_field_patched, ptran_field_original, 7);
        pview_cas(PTRAN_FX_SITE, ptran_fx_patched, ptran_fx_original, 6);
        memset(ptran_field_patched, 0, sizeof(ptran_field_patched));
        memset(ptran_fx_patched, 0, sizeof(ptran_fx_patched));
    }
    InterlockedExchange64(&ptran_field_ship, 0);
}
/* The tick check, with the gate's place: 1 while both are ours or the part is out. */
static int ptran_field_intact(void) {
    unsigned char now[7];
    return !ptran_field_in || (read_local(X4B(pnat_base, PTRAN_FIELD_SITE), now, 7) &&
                               !memcmp(now, ptran_field_patched, 7) &&
                               read_local(X4B(pnat_base, PTRAN_FX_SITE), now, 6) && !memcmp(now, ptran_fx_patched, 6));
}

static int ptran_status(char *out, size_t capacity); /* the part's own: in C below, in Rust by its shell */
/* transit= and behind it field=in/hits/shown/outside/held/none/gone/faults, the present row's end. */
static int ptran_row(char *out, size_t capacity) {
    const int n = ptran_status(out, capacity);
    if (!n) {
        return 0;
    }
    const int f = snprintf(out + n, capacity - (size_t)n, " field=%d/%lld/%lld/%lld/%lld/%lld/%lld/%lld", ptran_field_in,
                           (long long)ptran_field_hits, (long long)ptran_field_shown, (long long)ptran_field_outside,
                           (long long)ptran_field_held, (long long)ptran_field_none, (long long)ptran_field_gone,
                           (long long)ptran_field_faults);
    return f > 0 && (size_t)(n + f) < capacity ? n + f : 0;
}
