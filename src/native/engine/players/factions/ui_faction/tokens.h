/* UI faction, part: tokens: what a create answered, and X4's ID for it. */

/* ---- Tokens: what a create answered the menu, and X4's ID for it (every client the same) ---- */

static uifac_mapping uifac_map[UIFAC_TOKENS];
static unsigned uifac_map_count, uifac_map_next;
static int uifac_is_token(int32_t v) {
    return ((uint32_t)v & UIFAC_TOKEN_MASK) == UIFAC_TOKEN;
}
static void uifac_map_put(unsigned kind, uint32_t token, int32_t id) {
    uifac_mapping *e = &uifac_map[uifac_map_next];
    e->token = token;
    e->id = id;
    e->kind = (unsigned char)kind;
    uifac_map_next = (uifac_map_next + 1) % UIFAC_TOKENS;
    if (uifac_map_count < UIFAC_TOKENS) {
        ++uifac_map_count;
    }
    InterlockedIncrement64(&uifac_tokens_mapped);
}
enum { UIFAC_NUMBERS = UINT16_MAX }; /* the numbers a token has room for */
/* The token of `slot`'s create number `count` (from 1) of the session: the numbers go round. */
static uint32_t uifac_token_of(unsigned slot, uint32_t count) {
    return UIFAC_TOKEN | ((uint32_t)slot << 16) | ((count - 1u) % UIFAC_NUMBERS + 1u);
}
/* The token of a create `slot`'s PC makes for all (gate.ui_replay_mute): `made`, its number there, once it
 * has run; else, as far as it can be told here, the number behind its last one that ran, or behind the one
 * guessed a moment ago (120 steps: longer than a call is on its way). */
static uint32_t uifac_token_theirs(unsigned slot, uint32_t made) {
    static struct {
        uint32_t slot, number;
        uint64_t step;
    } guess;
    uint32_t ran = 0;
    if (made) {
        return uifac_token_of(slot, made);
    }
    for (unsigned i = 1; i <= uifac_map_count && !ran; i++) {
        const uint32_t token = uifac_map[(uifac_map_next + UIFAC_TOKENS - i) % UIFAC_TOKENS].token;
        ran = (token >> 16) == (uifac_token_of(slot, 1) >> 16) ? token & UIFAC_NUMBERS : 0u;
    }
    if (guess.slot == slot && guess.number > ran && stats.issued - guess.step <= 120u) {
        ran = guess.number;
    }
    guess.slot = slot;
    guess.number = ran % UIFAC_NUMBERS + 1u;
    guess.step = stats.issued;
    return uifac_token_of(slot, guess.number);
}
static int uifac_map_find(unsigned kind, uint32_t token, int32_t *id) {
    for (unsigned i = 0; i < uifac_map_count; i++) {
        if (uifac_map[i].token == token && uifac_map[i].kind == kind) {
            *id = uifac_map[i].id;
            return 1;
        }
    }
    return 0;
}
