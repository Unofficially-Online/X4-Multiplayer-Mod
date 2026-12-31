/* Pilot foot slots, part: failing and slot k's walking bank. */

/* ---- Failing ---- */

static int pfslot_fail(const char *why) {
    why = pslot_leave_named(why); /* "slot_update_leave:parent" (players/slots/pilot_slots.h) */
    pfslot_stage = "failed";
    if (!strcmp(pfslot_why, "-")) {
        pfslot_why = why;
    }
    pfslot_failed = 1;
    pfoot_failed = 1;
    pfoot_why = pfslot_why;
    return 0; /* PFOOT_STOP_REASON */
}
/* X4 or the scope said no before anything of the seat changed. As a failure, but the death pass takes it back
 * (owner.h, pfslot_lost_rise). */
static int pfslot_refused;
static int pfslot_refuse(const char *why) {
    pfslot_refused = 1;
    return pfslot_fail(why);
}
static void pfslot_async(const char *why) {
    why = pslot_leave_named(why);
    pfslot_fail(why);
    pnat_async_fail(why);
}

/* ---- Slot k's walking bank ---- */

/* The bank's bytes that are slot k's: all but this client's own first-person request and count. */
static int pfslot_bank_byte(unsigned i) {
    return i != PFOOT_FP_REQUESTED - PFOOT_BANK &&
           !(i >= PFOOT_COUNTER - PFOOT_BANK && i < PFOOT_COUNTER - PFOOT_BANK + 4u);
}
/* Live <-> slot k's store (pslot_enter / pslot_leave). */
static void pfslot_bank_exchange(unsigned k) {
    if (!pfslot_armed || k < 2 || k > PILOT_SLOTS || !pnat_base) {
        return;
    }
    volatile unsigned char *at = X4B(pnat_base, PFOOT_BANK);
    unsigned char *store = pfslots[k].bank;
    for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
        if (pfslot_bank_byte(i)) {
            unsigned char t = at[i];
            at[i] = store[i];
            store[i] = t;
        }
    }
}
/* Player k's walking bank as it is now: X4's own for player 1 and in slot k's scope, else its store. */
static unsigned char *pfslot_bank_now(unsigned k) {
    return k == 1 || pstk_scope_slot == k ? X4B(pnat_base, PFOOT_BANK) : pfslots[k].bank;
}
/* Player k runs, by their bank. */
static int pfslot_runs(unsigned k) {
    return pfslot_bank_now(k)[PFOOT_RUNS - PFOOT_BANK] != 0;
}
/* Every PC in the same step, for a player whom one PC alone moved: what X4's update writes in the bank begins anew, and they
 * run or not as that PC told. The keys they hold stay held. */
static void pfslot_bank_anew(unsigned k, int runs) {
    unsigned char *const bank = pfslot_bank_now(k);
    for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
        bank[i] = pfoot_bank_moved(i) ? 0 : bank[i];
    }
    bank[PFOOT_RUNS - PFOOT_BANK] = runs != 0;
}
/* The swapped bytes as they are now (the canonical bank outside a scope). */
static uint64_t pfslot_bank_hash_live(void) {
    uint64_t h = 0xcbf29ce484222325ULL;
    if (!pnat_base) {
        return h;
    }
    for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
        if (pfslot_bank_byte(i)) {
            h ^= X4B(pnat_base, PFOOT_BANK + i)[0];
            h *= 0x100000001b3ULL;
        }
    }
    return h;
}
/* X4's bank start after a stand-up, on the live bank (slot k's inside its scope). */
static void pfslot_bank_start(unsigned char active) {
    static const struct {
        unsigned at, size;
    } zero[] = {{0x40, 8}, {0x48, 4}, {0x4c, 8}, {0x54, 4}, {0x58, 8}, {0x60, 4},
                {0x64, 8}, {0x6c, 4}, {0x78, 4}, {0x84, 8}, {0x8c, 4}, {0x90, 1}};
    /* each field by its own RVA: 0x38f4e00 is another global, which the hotfix moved apart from the bank */
    for (unsigned i = 0; i < sizeof(zero) / sizeof(*zero); i++) {
        memset(X4B(pnat_base, 0x38f4e00u + zero[i].at), 0, zero[i].size);
    }
    double minus = -1.0;
    memcpy(X4B(pnat_base, 0x38f4e70u), &minus, 8);
    X4B(pnat_base, PFOOT_ACTIVE)[0] = active;
}
