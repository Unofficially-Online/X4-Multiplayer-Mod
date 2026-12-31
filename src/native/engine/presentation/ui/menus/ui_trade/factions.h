/* UI trade, part: a slot's faction, its balance and its own account; the faction scope that
 * sets g_PlayerFaction to a slot's faction around a run. */

/* ---- Factions and accounts ---- */

/* An object's owner faction: GetTrueOwner through its vtable; NULL when the object or vtable is gone. */
static void *uitrade_owner(void *object) {
    if (uitrade_owner_fn) {
        return uitrade_owner_fn(object);
    }
    void **vtable = NULL, *getter = NULL;
    if (!object || !read_local(object, &vtable, 8) || !vtable ||
        !read_local(vtable + UITRADE_OWNER_SLOT, &getter, 8) || !getter) {
        return NULL;
    }
    return ((void *(*)(void *))getter)(object);
}
static int fpres_named(const unsigned char *faction, const char *id);
static int fpres_pool_faction(const unsigned char *faction);
static int fpres_holds(const uint8_t *faction);
static void *fpres_company(const char *id);
/* Each slot's company as last read from its ship (slot k at k - 1). */
static void *uitrade_slot_company[PILOT_SLOTS];
/* The slots (bit k - 1) whose company is settled: no ship they fly, gave away or were given changes it any more. */
static volatile LONG uitrade_slot_settled;
/* The number in a settled company's own ID: 12 for x4lan_player12, 0 for X4's player's company. */
static uint32_t uitrade_slot_number[PILOT_SLOTS];
static uint32_t uitrade_id_number(const char *id) {
    static const char pool[] = "x4lan_player";
    uint32_t number = 0;
    for (id = strncmp(id, pool, sizeof(pool) - 1) ? "" : id + sizeof(pool) - 1; *id >= '0' && *id <= '9'; id++) {
        number = number * 10u + (uint32_t)(*id - '0');
    }
    return number;
}
/* Slot k's faction: its settled company (uitrade_company_keep); before that the owner of its ship now (the same on every client) while that is a player's company (X4's
 * player faction or a pool faction x4lan_player<k>); once the ship is no longer one (sold at a yard: the yard's
 * faction owns it; captured; destroyed and gone), the company it last had, while X4 still holds that faction; the
 * owner as it is when the slot never had a company's ship (NULL without a ship). A sold ship never makes the yard's
 * faction the slot's own (the owner's report of 19 Dec: every station of the yard's faction shown as his, his money
 * the yard faction's), and one given to another player never the other's company the giver's. */
static void *uitrade_slot_faction(unsigned slot) {
    if (slot < 1 || slot > pilot_slot_count || slot > PILOT_SLOTS) {
        return NULL;
    }
    unsigned char *ship = pilot_slots[slot - 1].runtime ? uirep_component(pilot_slots[slot - 1].runtime) : NULL;
    unsigned char *owner = ship ? uitrade_owner(ship) : NULL;
    void *const settled = uitrade_slot_company[slot - 1];
    if ((uitrade_slot_settled >> (slot - 1) & 1) != 0 && settled &&
        (owner == settled || fpres_holds((const uint8_t *)settled))) {
        return settled;
    }
    if (owner && (fpres_named(owner, "player") || fpres_pool_faction(owner))) {
        uitrade_slot_company[slot - 1] = owner;
        return owner;
    }
    void *kept = uitrade_slot_company[slot - 1];
    return kept && fpres_holds((const uint8_t *)kept) ? kept : owner;
}
/* The slot's company is this one from now on, whatever ship it flies or gives away (the session's plan; a joiner's slot: as
 * on the session's PCs): 1, or 0 for a slot out of range or a company X4 does not hold. An empty ID: not settled, nothing
 * kept (a new world). */
static int uitrade_company_keep(unsigned slot, const char *id) {
    if (slot < 1 || slot > pilot_slot_count || slot > PILOT_SLOTS) {
        return 0;
    }
    if (!*id) {
        InterlockedAnd(&uitrade_slot_settled, ~(1L << (slot - 1)));
        uitrade_slot_company[slot - 1] = NULL;
        return 1;
    }
    void *company = fpres_company(id);
    if (!company) {
        return 0;
    }
    uitrade_slot_company[slot - 1] = company;
    uitrade_slot_number[slot - 1] = uitrade_id_number(id);
    InterlockedOr(&uitrade_slot_settled, 1L << (slot - 1));
    return 1;
}
/* ship belongs to another player's company than the slot's. World state, the same on every client at a tick. 0 in one
 * shared company, and for a ship X4's own factions have (sold: X4 refuses by its owner). */
static int uitrade_friends_ship(unsigned slot, const unsigned char *ship) {
    if (!ship || slot < 1 || slot > PILOT_SLOTS || !(uitrade_slot_settled >> (slot - 1) & 1)) {
        return 0;
    }
    void *const settled = uitrade_slot_company[slot - 1];
    unsigned char *const owner = settled ? uitrade_owner((void *)ship) : NULL;
    return owner && owner != settled && (fpres_named(owner, "player") || fpres_pool_faction(owner));
}
/* Two players have different companies. World state, the same on every client at a tick. */
static int uitrade_companies_differ(void) {
    void *first = NULL;
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        void *const own = uitrade_slot_settled >> k & 1 ? uitrade_slot_company[k] : NULL;
        if (own && first && own != first) {
            return 1;
        }
        first = first ? first : own;
    }
    return 0;
}
/* The number of the slot's settled company, the same in every save and whoever sits in the slot; of a slot without one: 0
 * while all players share a company, else -1. World state, the same on every client at a tick. */
static int uitrade_company_number(unsigned slot) {
    if (slot >= 1 && slot <= PILOT_SLOTS && uitrade_slot_settled >> (slot - 1) & 1) {
        return (int)uitrade_slot_number[slot - 1];
    }
    return uitrade_companies_differ() ? -1 : 0;
}
/* ship, the one the slot flew last, is another player's company's now (they gave it away, or it was taken) and they sit at
 * no post in it: a ship like any other of its new owner's, by this slot no player's ship any more. The one rule for
 * everything that knows a player by their ship: orders, seats, shots, notices. */
static int uitrade_ship_given(unsigned slot, const unsigned char *ship) {
    return uitrade_friends_ship(slot, ship) && !uirep_sits_in(slot, ship);
}
/* A faction's balance in cents, as GetPlayerMoney reads the player's: 1, or 0 without a faction, -1 without
 * an account. The dummy account counts as none: its balance getter draws from the thread's RNG, and a read
 * must not. */
static int uitrade_balance(void *faction, int64_t *cents) {
    unsigned char *data = NULL;
    if (!faction || !read_local((unsigned char *)faction + UITRADE_FACTION_DATA, &data, 8) || !data) {
        return 0;
    }
    void *handle = data + UITRADE_FACTION_ACCOUNT;
    void *account = uitrade_account_fn
                            ? uitrade_account_fn(handle)
                            : ((void *(*)(void *))(void *)(X4B(pnat_base, UITRADE_ACCOUNT_OF)))(handle);
    if (!account) {
        return -1;
    }
    /* A faction without its own account resolves to X4's dummy: no own account. */
    void *dummy = NULL, **vtable = NULL, *getter = NULL;
    if (read_local(X4B(pnat_base, UITRADE_NULL_ACCOUNT), &dummy, 8) && account == dummy) {
        return -1;
    }
    if (!read_local(account, &vtable, 8) || !vtable ||
        !read_local(vtable + UITRADE_BALANCE_SLOT, &getter, 8) || !getter) {
        return 0;
    }
    if (getter == (void *)(X4B(pnat_base, UITRADE_DUMMY_BALANCE))) {
        return -1;
    }
    *cents = ((int64_t (*)(void *))getter)(account);
    return 1;
}
/* Slot k's faction gets its own account when it has none: 1 made, 0 it has one, -1 refused (no faction or its
 * data, not the UI thread, a scope open). Every client calls it at the same tick of the probe's frame, so the
 * account registry gives the same slot everywhere. */
static int uitrade_account_ensure(unsigned slot) {
    if (GetCurrentThreadId() != ui_thread || uitrade_scope_open) {
        return -1;
    }
    void *faction = uitrade_slot_faction(slot);
    int64_t cents = 0;
    if (!faction) {
        return -1;
    }
    int b = uitrade_balance(faction, &cents);
    if (b > 0) {
        return 0;
    }
    unsigned char *data = NULL;
    if (!read_local((unsigned char *)faction + UITRADE_FACTION_DATA, &data, 8) || !data) {
        return -1;
    }
    unsigned char *account = NULL;
    if (uitrade_new_account_fn) {
        account = uitrade_new_account_fn();
    } else {
        /* SMem::Allocate takes the alignment as its fifth argument, as X4's own caller passes it. */
        account = ((unsigned char *(*)(size_t, void *, void *, void *, uint32_t))(
                void *)(X4B(pnat_base, UITRADE_ALLOCATE)))(UITRADE_ACCOUNT_SIZE, NULL, NULL, NULL, 16u);
        if (account) {
            ((void *(*)(void *, int64_t, int64_t, int64_t))(void *)(X4B(pnat_base, UITRADE_ACCOUNT_NEW)))(
                    account, 0, 0, 0);
        }
    }
    if (!account) {
        return -1;
    }
    uint64_t handle = 0;
    memcpy(&handle, account + 8, 8);
    if (!handle) {
        return -1;
    }
    memcpy(data + UITRADE_FACTION_ACCOUNT, &handle, 8);
    ++uitrade_accounts_made;
    return 1;
}

/* ---- Faction scope ---- */

/* players/factions/research_owner.h: the research view follows the scope. */
static void rsch_view_enter(unsigned k);
static void rsch_view_leave(unsigned k); /* players/factions/research_owner.h */
/* 1 opened: g_PlayerFaction is slot k's faction. 0 nothing to do, it is already. -1 refused: not inside an
 * apply on the frame thread, a scope open, or no faction because the slot has no ship. */
static int uitrade_scope_enter(unsigned slot) {
    if (uitrade_scope_open || GetCurrentThreadId() != ui_thread ||
        !InterlockedCompareExchange(&uirep_replaying, 0, 0) || pres_open || pstk_scope_slot) {
        InterlockedIncrement64(&uitrade_scope_refused);
        return -1;
    }
    void *faction = uitrade_slot_faction(slot), *now = *uitrade_player_faction();
    if (!faction || !now) {
        InterlockedIncrement64(&uitrade_scope_refused);
        return -1;
    }
    if (faction == now) {
        InterlockedIncrement64(&uitrade_scope_same);
        return 0;
    }
    uitrade_scope_saved = now;
    uitrade_scope_faction = faction;
    *uitrade_player_faction() = faction;
    uitrade_scope_open = 1;
    uitrade_scope_slot = slot;
    rsch_view_enter(slot); /* the call reads and changes that faction's research */
    InterlockedIncrement64(&uitrade_scopes);
    return 1;
}
/* 1 the scope closed as it was opened; 0 something changed g_PlayerFaction inside it (it is put back all the
 * same). */
static int uitrade_scope_leave(void) {
    if (!uitrade_scope_open) {
        return 1;
    }
    int ok = *uitrade_player_faction() == uitrade_scope_faction;
    rsch_view_leave(uitrade_scope_slot);
    uitrade_scope_slot = 0;
    *uitrade_player_faction() = uitrade_scope_saved;
    uitrade_scope_open = 0;
    uitrade_scope_saved = uitrade_scope_faction = NULL;
    return ok;
}
