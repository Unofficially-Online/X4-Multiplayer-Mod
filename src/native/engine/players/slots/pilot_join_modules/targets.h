/* Pilot join modules, part: tg, what each player has selected at the join save T.
 * X4's save holds a player's activity but not its target, so a load leaves every player without one. The session's
 * target counts in every receipt (PUIREP_1, presentation/ui/replay/ui_replay/frame.h) and in the simulation (match
 * speed, where the guns aim), so a join while anyone had something selected would part at T+1.
 * What goes over are the words of X4's holder of it in the player object: the object's runtime ID, the place on it and
 * whether it is shot at. Nothing is announced: the session's scripts heard of the target when it was chosen.
 * The log's row JOIN_TARGETS (both sides) names each player's target.
 * History: docs/native/history/pilot_join.md, 24 Dec */

#define PJOIN_TG_FROM 0x6dc8u /* the holder at +0x6dc0 without its table; the ID is at +0x6dd0 */
#define PJOIN_TG_WORDS 15u    /* to +0x6e40: the place's frame, the shot-at flag +0x6e20, the place +0x6e30 */
#define PJOIN_TG_LINK 0u      /* an address of this process */
/* The flag is one byte. The seven behind it X4's constructor (0x6fa0b0) leaves as the memory came: with them the
 * joiner's word can look like an address, and the flag would stay its own. */
#define PJOIN_TG_FLAG ((0x6e20u - PJOIN_TG_FROM) / 8u)
typedef struct {
    uint64_t tick; /* T; 0: the saver stood in a slot's scope and nothing went over */
    uint64_t players; /* bit k-1: slot k has its player object */
    uint64_t words[PILOT_SLOTS][PJOIN_TG_WORDS];
} pjoin_tg;
static pjoin_tg pjoin_tg_tx, pjoin_tg_rx;
static int pjoin_tg_seen;

static unsigned char *pjoin_tg_player(unsigned k) {
    return k == 1 ? pjoin_b1_player() : pslots[k].player;
}
static void pjoin_tg_row(const char *side, const pjoin_tg *g, unsigned differed) {
    char row[400];
    int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_TARGETS tick=%llu side=%s differed=%u targets=",
                     (unsigned long long)g->tick, side, differed);
    for (unsigned k = 1; k <= PILOT_SLOTS && n > 0 && n < (int)sizeof(row); k++) {
        n += snprintf(row + n, sizeof(row) - (size_t)n, "%s%llx", k == 1 ? "" : ",",
                      (unsigned long long)g->words[k - 1][(PRES_TARGET - PJOIN_TG_FROM) / 8u]);
    }
    if (n > 0 && n + 2 < (int)sizeof(row)) {
        memcpy(row + n, "\r\n", 3);
        crash_note_write(row, n + 2);
    }
}

/* ---- The saver ---- */

static void pjoin_tg_pack(uint64_t t) {
    pjoin_tg *g = &pjoin_tg_tx;
    memset(g, 0, sizeof(*g));
    if (!pnat_base || pres_open || pstk_scope_slot) {
        return;
    }
    g->tick = t;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        const unsigned char *player = pjoin_tg_player(k);
        if (!player || !read_local(player + PJOIN_TG_FROM, g->words[k - 1], sizeof(g->words[k - 1]))) {
            memset(g->words[k - 1], 0, sizeof(g->words[k - 1]));
            continue;
        }
        g->players |= 1ull << (k - 1);
        g->words[k - 1][PJOIN_TG_FLAG] &= 0xffu;
        for (unsigned i = 0; i < PJOIN_TG_WORDS; i++) {
            if (i == PJOIN_TG_LINK || PJOIN_B1_ADDRESS(g->words[k - 1][i])) {
                g->words[k - 1][i] = PJOIN_B1_OWN;
            }
        }
    }
    pjoin_tg_row("session", g, 0);
}

/* ---- The joiner ---- */

/* After R1 built the slots' players. A slot the session had no player for keeps what it has. */
static void pjoin_tg_apply(void) {
    const pjoin_tg *g = &pjoin_tg_rx;
    unsigned differed = 0;
    if (!pjoin_tg_seen || !g->tick || !pnat_base) {
        return;
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        unsigned char *player = g->players >> (k - 1) & 1u ? pjoin_tg_player(k) : NULL;
        uint64_t own[PJOIN_TG_WORDS];
        if (!player || !read_local(player + PJOIN_TG_FROM, own, sizeof(own))) {
            continue;
        }
        for (unsigned i = 0; i < PJOIN_TG_WORDS; i++) {
            const uint64_t w = g->words[k - 1][i];
            own[i] &= i == PJOIN_TG_FLAG ? 0xffu : ~0ull;
            if (w != PJOIN_B1_OWN && !PJOIN_B1_ADDRESS(own[i]) && own[i] != w) {
                memcpy(player + PJOIN_TG_FROM + i * 8u, &w, i == PJOIN_TG_FLAG ? 1u : 8u);
                ++differed;
            }
        }
    }
    pjoin_tg_row("joiner", g, differed);
}
