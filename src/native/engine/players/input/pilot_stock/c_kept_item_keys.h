/* Pilot stock, part: the keys that use up a ship's items (kept C in both builds): flares, drones, and the keys that
 * put out a satellite, a beacon, a probe, a mine or a laser tower. They ride the record into X4's own handler in the
 * slot's scope (verdict.h). Two of X4's rules around them can answer differently on two PCs, so the replay puts one
 * rule for everybody around the handler:
 *   flares   X4 refuses a second press while the first press's flares still leave the ship. It keeps that list only
 *            where the ship is near this PC's player (sector loading). Here the ship's own cooldown word, which X4
 *            saves with the ship and uses for the flares of scripts, says so on every PC.
 *   deploy   X4 takes the dearest item of a kind; of two at one price the one whose macro lies first in this PC's
 *            memory. Here the one whose macro name comes first (only mods have two at one price).
 * Around each handler the thread's random word is one made of the step, the slot and the key: what the launch of an item
 * draws is the same on every PC, and a PC where the ship is far, which draws less, leaves the step's own word as it was.
 * Status: item_keys=, flares= and item_ties= in the PILOT_INPUTS row, the same on every PC; flares_aside=, comm_keys=,
 * repeat_keys= and wing_keys= are this PC's own. History: docs/native/history/pilot_stock.md */

/* ---- X4's ids and places ---- */

#define PKEY_FLARES 0x133
#define PKEY_DEPLOY_FIRST 0x159 /* satellite, beacon, probe, mine, laser tower */
#define PKEY_DEPLOY_LAST 0x15d
#define PKEY_STOCK 0x510u /* ship: the map macro -> count (a node's macro +0x20, count +0x28) */
#define PKEY_STOCK_FIRST 0x530u /* ship: the map's first node */
#define PKEY_RELEASES 0x670u /* ship: the list of what is still leaving it (macro first, 0x18 bytes each) */
#define PKEY_FLARES_READY 0x678u /* ship: the time its next flares are ready (double, -1 none) */
#define PKEY_FLARE_INTERVAL 0x330u /* a countermeasure's data: seconds from one flare to the next (double) */
#define PKEY_FLARE_COUNT 0x338u /* a countermeasure's data: flares of one press */
#define PKEY_WARE 0x1c8u /* a macro's data: its ware */
#define PKEY_WARE_PRICE 200u /* a ware: its average price (int64) */
#define PKEY_DEPLOYABLE 0x8e8u /* an object macro's data: it can be put out (byte), its kind at +4 */
#define PKEY_CLASS_BITS 0x256d038u /* a class's bits, by class */
#define PKEY_CLASSES 0x79u
#define PKEY_CLASS_OBJECT 0xc0000u /* bits of the word at +0x10: an object's macro */
#define PKEY_WARES 0x6cf1620u /* the ware database: the countermeasure wares at +0x260 to +0x268 */
/* X4 draws each wait between two flares from 0.8 to 1.2 intervals. */
#define PKEY_FLARE_LONGEST 1.2
#define PKEY_FLARE_SPARE 0.1
#define PKEY_TIES 32u

typedef struct {
    void **(*occupied)(void *, void **); /* the universe player's ship: the slot's in its scope */
    unsigned char *(*flare_macro)(void); /* the countermeasure X4's key uses */
    unsigned char *(*flare_data)(void *macro);
    unsigned char *(*macro_data)(void *macro);
    unsigned (*kind)(unsigned char *macro);
    uint64_t *(*word)(void); /* the thread's random word */
} pkey_fns;
static pkey_fns pkey_fn;
static unsigned char *(*pkey_flare_macro_of)(void *ware);
static unsigned char *(*pkey_object_data)(void *macro);
/* What one press changed around X4's handler. */
typedef struct {
    int id;
    unsigned char *ship, *macro;
    double now;
    uint32_t stock;
    uint64_t word;
    int leaving; /* the entry of the release list set aside, -1 none */
    unsigned ties;
    struct {
        unsigned char *node;
        uint32_t count;
    } tie[PKEY_TIES];
} pkey_press;
static volatile LONG64 pkey_presses, pkey_flares_out, pkey_flares_early, pkey_flares_aside, pkey_ties_named;

/* ---- Keys that are closed ---- */

/* Keys the session closes (native_gate_pilot_keys_closed, X4's action ids): the presser's PC refuses them, so a key that
 * is not proven yet can stay out of a release without another build. Everybody else only plays what a presser sent. */
#define PSTK_KEYS 512u
static unsigned char pstk_closed_keys[PSTK_KEYS / 8];
static unsigned pstk_closed_count;
static int pstk_key_closed(unsigned kind, int id) {
    return kind == PSTK_ACTION && pstk_closed_count && id >= 0 && id < (int)PSTK_KEYS &&
           (pstk_closed_keys[id >> 3] >> (id & 7) & 1);
}
/* text: "none" (or nothing), or ids in hex behind 0x with commas between them. Anything else is refused and changes
 * nothing. */
static int pstk_keys_close(const char *text) {
    unsigned char closed[sizeof(pstk_closed_keys)] = {0};
    unsigned count = 0;
    if (text && strcmp(text, "none")) {
        for (const char *at = text;; at++) {
            char *end = NULL;
            if (at[0] != '0' || at[1] != 'x') {
                return 0;
            }
            const unsigned long id = strtoul(at, &end, 16);
            if (end <= at + 2 || !id || id >= PSTK_KEYS || (*end && *end != ',')) {
                return 0;
            }
            count += !(closed[id >> 3] >> (id & 7) & 1);
            closed[id >> 3] |= (unsigned char)(1u << (id & 7));
            at = end;
            if (!*at) {
                break;
            }
        }
    }
    memcpy(pstk_closed_keys, closed, sizeof(closed));
    pstk_closed_count = count;
    return 1;
}

/* ---- X4's functions ---- */

static unsigned char *pkey_flare_macro_native(void) {
    unsigned char *wares = NULL;
    void **first = NULL, **end = NULL;
    void *ware = NULL;
    if (!read_local(X4B(pnat_base, PKEY_WARES), &wares, 8) || !wares ||
        !read_local(wares + 0x260, &first, 8) || !read_local(wares + 0x268, &end, 8) || first == end ||
        !read_local(first, &ware, 8) || !ware) {
        return NULL;
    }
    return pkey_flare_macro_of(ware);
}
/* The kind of item a macro puts out, as X4 numbers them (0: none). */
static unsigned pkey_kind_native(unsigned char *macro) {
    uint32_t class = 0, bits = 0, kind = 0;
    const unsigned char *row = NULL;
    unsigned char on = 0;
    if (!read_local(macro + 0x44, &class, 4) || class >= PKEY_CLASSES ||
        !read_local(X4B(pnat_base, PKEY_CLASS_BITS) + 8u * class, &row, 8) || !row ||
        !read_local(row + 0x10, &bits, 4) || !(bits & PKEY_CLASS_OBJECT)) {
        return 0;
    }
    const unsigned char *data = pkey_object_data(macro);
    return data && read_local(data + PKEY_DEPLOYABLE, &on, 1) && on &&
                           read_local(data + PKEY_DEPLOYABLE + 4, &kind, 4)
                   ? kind
                   : 0;
}
static uint64_t *pkey_word_native(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + X4_THREAD_LOCAL_TLS_SLOTS);
    return slots && slots[0] ? (uint64_t *)((unsigned char *)slots[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}
static void pkey_use_image(void) {
    pkey_fn.occupied = (void **(*)(void *, void **))(X4P(0x9f7a40));
    pkey_fn.flare_macro = pkey_flare_macro_native;
    pkey_fn.flare_data = (unsigned char *(*)(void *))(X4P(0xe678b0));
    pkey_fn.macro_data = (unsigned char *(*)(void *))(X4P(0x490430));
    pkey_fn.kind = pkey_kind_native;
    pkey_fn.word = pkey_word_native;
    pkey_flare_macro_of = (unsigned char *(*)(void *))(X4P(0x8fa5c0));
    pkey_object_data = (unsigned char *(*)(void *))(X4P(0x7a93f0));
}

/* The code these rules stand on: X4's flare core, the player's countermeasure, its data, the data of a macro and of an
 * object, the five deploy keys' picks; the comm key's handler and who answers it (ui_compslot/c_kept_comm.h). */
static const struct {
    unsigned rva, size;
    const char *sha;
} pkey_pin_table[] = {{0x3570d0, 333, "f3e63e33375a94872330d00a872148914fc1ee59736af2e40ce0e0a843565d63"},
                      {0x72b150, 144, "135e41ec03aecefe58e09b8f51efa60f51e41a1272a04fbe9d6dabab7b20fd03"},
                      {0x4ecb90, 787, "6bc7da01c5851cde6939574b9b78f21529f447cfd3684cca4f84ab5346462a8a"},
                      {0x8fa5c0, 37, "5b6944e94e9ec4b1e2f52eab7354cf449310195d3906139b6df0b86bb4a2e1ce"},
                      {0xe678b0, 193, "82efb1e443a993453650ae8a84d54bccc473a0306caddadfbf8f1dfa29337f6e"},
                      {0x490430, 193, "e0dab5c898d9ace2b75a829394bc06caf41eac9f2b617b4c12045fcfb6dee462"},
                      {0x7a93f0, 193, "889cbe89bb20e2eb84a56eaec81101ea625dfbaaaec32449bbf6f3fa693fec35"},
                      {0x9f7a40, 233, "8efce9c56d221e55412198e61584bd1e1085e0551a1ca36db0ccdb650afe2f0d"},
                      {0x73ff50, 829, "21621912cbc5688bfdff0bbf1ac436aa2e97d3c3c2beaa3eb3a51244b6aca38a"},
                      {0x740290, 829, "01558ba528d83e4f1a408bce896ce35175c475be0a80fd4b5fdc8f1d2851f6de"},
                      {0x7405d0, 829, "eb05f40752ffcdeeb77a33f8c9f0e360451a21f3a78162c9641ed9d1305cb705"},
                      {0x740910, 829, "1b35e4a531b42bf452fdbe5dd9e02fa60eac1032556388f08f91bc3ddcb7cba4"},
                      {0x740c50, 829, "e3ceb015c955e90f7eaf87926ed1db4aa6d81656533f44bd5795927375d5e735"}};
static int pkey_pins(void) {
    for (unsigned i = 0; i < sizeof(pkey_pin_table) / sizeof(*pkey_pin_table); i++) {
        if (!hash_ok(X4P(pkey_pin_table[i].rva), pkey_pin_table[i].size, pkey_pin_table[i].sha)) {
            pin_failed_rva = pkey_pin_table[i].rva;
            return 0;
        }
    }
    return 1;
}

/* ---- The ship's stock ---- */

static unsigned char *pkey_node_macro(const pnat_node *n) {
    unsigned char *macro = NULL;
    memcpy(&macro, (const unsigned char *)n + 0x20, 8);
    return macro;
}
static uint32_t pkey_node_count(const pnat_node *n) {
    uint32_t count = 0;
    memcpy(&count, (const unsigned char *)n + 0x28, 4);
    return count;
}
static pnat_node *pkey_stock_first(unsigned char *ship) {
    pnat_node *n = NULL;
    memcpy(&n, ship + PKEY_STOCK_FIRST, 8);
    return n;
}
#define PKEY_EACH(n, ship)                                                                            \
    for (pnat_node *n = pkey_stock_first(ship); n && n != (pnat_node *)(void *)((ship) + PKEY_STOCK); \
         n = pnat_next(n))
static uint32_t pkey_stock_of(unsigned char *ship, const unsigned char *macro) {
    PKEY_EACH(n, ship) {
        if (pkey_node_macro(n) == macro) {
            return pkey_node_count(n);
        }
    }
    return 0;
}
/* A macro's name: a std::string at +0x20 (inline below 16 characters). */
static const char *pkey_name(const unsigned char *macro) {
    uint64_t capacity = 0;
    const char *text = (const char *)(macro + 0x20);
    memcpy(&capacity, macro + 0x38, 8);
    if (capacity > 15) {
        memcpy(&text, macro + 0x20, 8);
    }
    return text;
}

/* ---- Flares ---- */

/* The entry of the release list that this macro still has, -1 none; *at: its macro's place. */
static int pkey_leaving(unsigned char *ship, const unsigned char *macro, unsigned char **at) {
    unsigned char **list = NULL;
    memcpy(&list, ship + PKEY_RELEASES, 8);
    if (list) {
        for (unsigned char *e = list[0]; e != list[1]; e += 0x18) {
            unsigned char *m = NULL;
            memcpy(&m, e, 8);
            if (m == macro) {
                *at = e;
                return (int)((e - list[0]) / 0x18);
            }
        }
    }
    return -1;
}
static double pkey_flares_ready(double now, uint32_t count, double interval) {
    return now + (double)count * PKEY_FLARE_LONGEST * (interval > 0 ? interval : 0) + PKEY_FLARE_SPARE;
}
/* 0: not yet, the key does nothing. A list left over on this PC alone (the ship was near and went far meanwhile)
 * does not refuse: its entry is set aside while X4's handler runs. */
static int pkey_flares_begin(pkey_press *p) {
    double ready = 0;
    memcpy(&ready, p->ship + PKEY_FLARES_READY, 8);
    if (ready > -0.9999 && p->now <= ready) {
        InterlockedIncrement64(&pkey_flares_early);
        return 0;
    }
    p->macro = pkey_fn.flare_macro();
    if (!p->macro) {
        return 1;
    }
    p->stock = pkey_stock_of(p->ship, p->macro);
    unsigned char *at = NULL;
    p->leaving = pkey_leaving(p->ship, p->macro, &at);
    if (p->leaving >= 0) {
        memset(at, 0, 8);
        InterlockedIncrement64(&pkey_flares_aside);
    }
    return 1;
}
static void pkey_flares_end(pkey_press *p) {
    if (!p->macro) {
        return;
    }
    if (p->leaving >= 0) { /* the list may have moved */
        unsigned char **list = NULL;
        memcpy(&list, p->ship + PKEY_RELEASES, 8);
        memcpy(list[0] + 0x18 * (size_t)p->leaving, &p->macro, 8);
    }
    if (pkey_stock_of(p->ship, p->macro) >= p->stock) {
        return; /* X4 let none out */
    }
    InterlockedIncrement64(&pkey_flares_out);
    const unsigned char *data = pkey_fn.flare_data(p->macro);
    uint32_t count = 0;
    double interval = 0;
    if (data && read_local(data + PKEY_FLARE_COUNT, &count, 4) && count &&
        read_local(data + PKEY_FLARE_INTERVAL, &interval, 8)) {
        const double ready = pkey_flares_ready(p->now, count, interval);
        memcpy(p->ship + PKEY_FLARES_READY, &ready, 8);
    }
}

/* ---- The deploy keys ---- */

/* The kind of each deploy key, from PKEY_DEPLOY_FIRST on, as X4 numbers them. */
static const unsigned char pkey_kinds[] = {4, 8, 16, 2, 1};
static int64_t pkey_price(const pnat_node *n, unsigned kind) {
    unsigned char *macro = pkey_node_macro(n), *ware = NULL;
    int64_t price = 0;
    if (!macro || !pkey_node_count(n) || pkey_fn.kind(macro) != kind) {
        return -1;
    }
    const unsigned char *data = pkey_fn.macro_data(macro);
    return data && read_local(data + PKEY_WARE, &ware, 8) && ware &&
                           read_local(ware + PKEY_WARE_PRICE, &price, 8)
                   ? price
                   : -1;
}
/* Of the dearest items at one price only the first by name stays in the stock while X4's handler picks. */
static void pkey_deploy_begin(pkey_press *p) {
    const unsigned kind = pkey_kinds[p->id - PKEY_DEPLOY_FIRST];
    int64_t top = -1;
    const char *first = NULL;
    PKEY_EACH(n, p->ship) {
        const int64_t price = pkey_price(n, kind);
        if (price < 0 || price < top) {
            continue;
        }
        const char *name = pkey_name(pkey_node_macro(n));
        if (price > top || strcmp(name, first) < 0) {
            first = name;
        }
        top = price;
    }
    if (!first) {
        return;
    }
    PKEY_EACH(n, p->ship) {
        if (p->ties < PKEY_TIES && pkey_price(n, kind) == top &&
            strcmp(pkey_name(pkey_node_macro(n)), first)) {
            p->tie[p->ties].node = (unsigned char *)n;
            p->tie[p->ties].count = pkey_node_count(n);
            p->ties++;
        }
    }
    for (unsigned i = 0; i < p->ties; i++) {
        memset(p->tie[i].node + 0x28, 0, 4);
    }
    if (p->ties) {
        InterlockedIncrement64(&pkey_ties_named);
    }
}

/* ---- Around X4's handler (pstk_replay_walk) ---- */

#define PKEY_DOMAIN 0x4954454d4b455953ull /* ASCII "ITEMKEYS" */
static uint64_t pkey_word_of(uint64_t tick, unsigned slot, int id) {
    uint64_t x = PKEY_DOMAIN ^ (tick * 0x9e3779b97f4a7c15ull) ^ ((uint64_t)slot << 32) ^ (uint64_t)id;
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ull;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebull;
    return x ^ (x >> 31);
}

/* 0: the key does nothing now, on any PC. */
static int pkey_begin(unsigned kind, int id, pkey_press *p) {
    p->id = 0;
    if (!pstk_item_key(kind, id)) {
        return 1;
    }
    InterlockedIncrement64(&pkey_presses);
    void *ship = NULL;
    pkey_fn.occupied(NULL, &ship);
    if (!ship || !pnat_fn.time(&p->now)) {
        return 1; /* X4's handler does its own nothing */
    }
    p->ship = ship;
    p->macro = NULL;
    p->stock = 0;
    p->leaving = -1;
    p->ties = 0;
    p->id = id;
    if (id == PKEY_FLARES && !pkey_flares_begin(p)) {
        return 0;
    }
    if (id >= PKEY_DEPLOY_FIRST && id <= PKEY_DEPLOY_LAST) {
        pkey_deploy_begin(p);
    }
    uint64_t *word = pkey_fn.word();
    if (word) {
        p->word = *word;
        *word = pkey_word_of(stats.issued, pstk_scope_slot ? pstk_scope_slot : 1u, id);
    }
    return 1;
}
static void pkey_end(pkey_press *p) {
    uint64_t *word = p->id ? pkey_fn.word() : NULL;
    if (word) {
        *word = p->word;
    }
    if (p->id == PKEY_FLARES) {
        pkey_flares_end(p);
    }
    for (unsigned i = 0; p->id && i < p->ties; i++) {
        memcpy(p->tie[i].node + 0x28, &p->tie[i].count, 4);
    }
}
#ifndef X4MP_RUST_PILOT_STOCK
static int pstk_status(char *out, size_t capacity); /* status.h */
#endif
/* The stock part of the PILOT_INPUTS row, then these keys once one was pressed. */
static int pkey_stock_status(char *out, size_t capacity) {
    const int n = pstk_status(out, capacity);
    if (n <= 0 || (size_t)n >= capacity ||
        !(pkey_presses | uics_comm_asked | uics_comm_refused | uics_comm_lost | uics_repeat_sent |
          uics_repeat_none | uics_wing_asked | uics_go_asked | uics_go_refused)) {
        return n;
    }
    const int m = snprintf(
            out + n, capacity - (size_t)n,
            " item_keys=%lld flares=%lld/%lld item_ties=%lld flares_aside=%lld comm_keys=%lld/%lld/%lld repeat_keys=%lld/%lld wing_keys=%lld teleport_keys=%lld/%lld",
            (long long)pkey_presses, (long long)pkey_flares_out, (long long)pkey_flares_early,
            (long long)pkey_ties_named, (long long)pkey_flares_aside, (long long)uics_comm_asked,
            (long long)uics_comm_refused, (long long)uics_comm_lost, (long long)uics_repeat_sent,
            (long long)uics_repeat_none, (long long)uics_wing_asked, (long long)uics_go_asked,
            (long long)uics_go_refused);
    if (m <= 0 || (size_t)m >= capacity - (size_t)n) {
        out[n] = 0;
        return n;
    }
    return n + m;
}
