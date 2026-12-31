/* A mod's background scripts (x4/mission_owners/mods.h). */
enum {
    TMO_MOD = 0x7e0000,
    TMO_MOD_SHIP = 0, /* slot k's company's */
    TMO_MOD_CREW,     /* ...its pilot */
    TMO_MOD_FIRST,    /* player 1's company's ship */
    TMO_MOD_NPC,
    TMO_MOD_YARD,  /* a station */
    TMO_MOD_SPACE, /* player 1's company's sector: no ship and no station */
    TMO_MOD_THINGS,
    TMO_MOD_TEXT /* no object: a word */
};
static _Alignas(16) struct {
    unsigned char thing[TMO_MOD_THINGS][1024], company[3][64], script[3][0x80], cue[3][0x200], made[0x200];
    unsigned char player[256];
    unsigned char first[256]; /* player 1 */
    script_rng_frame frame;
} tmo_mod;
static unsigned char *tmo_mod_component(uint64_t id) {
    return id >= TMO_MOD && id < TMO_MOD + TMO_MOD_THINGS ? tmo_mod.thing[id - TMO_MOD] : NULL;
}
static void tmo_mod_value(unsigned at, unsigned kind_at, unsigned value_at, int thing) {
    const uint32_t kind = thing < 0 ? 0 : MPP_VALUE_COMPONENT;
    const uint64_t id = thing < 0 ? 0 : (uint64_t)(TMO_MOD + thing);
    memcpy(tmo_mod.cue[at] + kind_at, &kind, 4);
    memcpy(tmo_mod.cue[at] + value_at, &id, 8);
}
/* Whose frame cue `at` runs in when it hears an event about `object`, with `param`, inside `scope`; what it
 * makes is theirs too, and X4's player faction is their company meanwhile. */
static unsigned tmo_mod_whose(unsigned at, int object, int param, unsigned scope) {
    tmo_mod_value(at, MPP_EVENT_OBJECT_KIND, MPP_EVENT_OBJECT, object);
    tmo_mod_value(at, MPP_EVENT_PARAM_KIND, MPP_EVENT_PARAM, param);
    pstk_scope_slot = scope;
    const unsigned code = mpp_frame_enter(tmo_mod.cue[at]);
    const unsigned k = code & MPP_FRAME_NOTICE ? mpp_notice_open : 0;
    if (k) {
        assert(mpp_show_slot() == k && test_mpp_cell_value == test_mpp_factions[k]);
        mpp_created_root(tmo_mod.made);
        assert(mpp_owner_of(TMO_MOD + 0x300) == k);
        mpp_count = 0;
    }
    mpp_frame_leave(code);
    assert(!mpp_notice_open && test_mpp_cell_value == (void *)tmo_mod.company[0]);
    pstk_scope_slot = 0;
    return k;
}
/* mods= in the status row. */
static int tmo_mod_row(const char *mods) {
    char text[4096];
    return mpp_status(text, sizeof(text)) > 0 && strstr(text, mods) != NULL;
}
static void tmo_mod_scene(unsigned k) {
    static const char *const names[2] = {"TheirScript", "XsOwn"};
    const uint64_t capacity = 15;
    char pool[16];
    memset(&tmo_mod, 0, sizeof(tmo_mod));
    memset(test_mpp_factions, 0, sizeof(test_mpp_factions));
    snprintf(pool, sizeof(pool), "x4lan_player%u", k);
    test_company_faction(tmo_mod.company[0], "player");
    test_company_faction(tmo_mod.company[1], pool);
    test_company_faction(tmo_mod.company[2], "argon");
    test_company_object(tmo_mod.thing[TMO_MOD_SHIP], tmo_mod.company[1], NULL);
    test_company_person(tmo_mod.thing[TMO_MOD_CREW], tmo_mod.company[1], tmo_mod.thing[TMO_MOD_SHIP]);
    test_company_object(tmo_mod.thing[TMO_MOD_FIRST], tmo_mod.company[0], NULL);
    test_company_object(tmo_mod.thing[TMO_MOD_NPC], tmo_mod.company[2], NULL);
    for (uint64_t i = 0; i < TMO_MOD_THINGS; i++) {
        const uint64_t id = TMO_MOD + i;
        memcpy(tmo_mod.thing[i] + 8, &id, 8);
    }
    test_company_controllables[0] = tmo_mod.thing[TMO_MOD_SHIP];
    test_company_controllables[1] = tmo_mod.thing[TMO_MOD_FIRST];
    test_company_controllables[2] = tmo_mod.thing[TMO_MOD_NPC];
    test_company_controllables[3] = tmo_mod.thing[TMO_MOD_YARD];
    test_company_object(tmo_mod.thing[TMO_MOD_YARD], tmo_mod.company[1], NULL);
    test_company_object(tmo_mod.thing[TMO_MOD_SPACE], tmo_mod.company[0], NULL);
    test_mpp_factions[k] = tmo_mod.company[1];
    test_mpp_cell_value = tmo_mod.company[0];
    for (unsigned i = 0; i < 2; i++) {
        const uint64_t n = strlen(names[i]);
        const uintptr_t script = (uintptr_t)tmo_mod.script[i], def = (uintptr_t)tmo_mod.cue[i];
        memcpy(tmo_mod.script[i] + CUE_PATH_SCRIPT_NAME, names[i], n);
        memcpy(tmo_mod.script[i] + CUE_PATH_SCRIPT_NAME + 0x10, &n, 8);
        memcpy(tmo_mod.script[i] + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
        tmo_cue(tmo_mod.cue[i], (uintptr_t)X4P(SCRIPT_RNG_CUE_VT), TMO_MOD + 0x100 + i, NULL);
        memcpy(tmo_mod.cue[i] + CUE_PATH_DEF, &def, 8);
        memcpy(tmo_mod.cue[i] + CUE_PATH_SCRIPT, &script, 8);
    }
    tmo_cue(tmo_mod.made, (uintptr_t)X4P(SCRIPT_RNG_CUE_VT), TMO_MOD + 0x300, NULL);
    tmo_mod.frame.source = SR_CUE;
    pslots[k].player = tmo_mod.player;
    pslots[k].length = 0;
    mpp_count = mpp_mod_count = mpp_mod_rows = 0;
    mpp_mod_object = mpp_mod_param = mpp_mod_scoped = mpp_mod_held = 0;
    stats.issued += 2; /* the companies are read once a step */
}
/* Slot k's place event reaches a mod's cue, which fires a waiting one beside it at once: the place tree's, so
 * the second is claimed for slot k until it waits again (searches, 27 Dec: the mods' rule stood before the
 * tree's and no tree was opened). */
static void tmo_mod_tree(unsigned k) {
    unsigned char *const heard = tmo_mod.cue[0], *const fired = tmo_mod.cue[2];
    const uint64_t id = TMO_MOD + 0x102;
    const uintptr_t def = (uintptr_t)fired;
    const uint32_t waiting = MPP_STATE_WAITING, complete = MPP_STATE_COMPLETE;
    const LONG64 scoped = mpp_mod_scoped, claims = mpp_tree_claims;
    const LONG64 frames = mpp_place_frames, watched = mpp_tree_watched;
    memcpy(fired, heard, sizeof(tmo_mod.cue[2]));
    memcpy(fired + CUE_PATH_DEF, &def, 8); /* a static cue: its definition is itself */
    memcpy(fired + MPP_CUE_ID, &id, 8);
    memcpy(fired + MPP_CUE_STATE, &waiting, 4);
    pstk_scope_slot = mpp_place_slot = k;
    mpp_place_cue = heard;
    const unsigned root = mpp_frame_enter(heard);
    assert((root & MPP_FRAME_TREE) && !(root & MPP_FRAME_NOTICE) && mpp_tree_slot == k);
    const unsigned inner = mpp_frame_enter(fired);
    assert((inner & MPP_FRAME_WATCH) && !(inner & MPP_FRAME_NOTICE));
    memcpy(fired + MPP_CUE_STATE, &complete, 4);
    mpp_frame_leave(inner);
    mpp_frame_leave(root);
    assert(mpp_owner_of(id) == k && mpp_tree_claims == claims + 1 && mpp_mod_scoped == scoped);
    assert(!mpp_tree_slot && !mpp_tree_top);
    mpp_place_slot = 0;
    mpp_place_cue = NULL;
    pstk_scope_slot = 0;
    mpp_tree_claims = claims;
    mpp_place_frames = frames;
    mpp_tree_watched = watched;
    mpp_count = mpp_once_count = 0;
}
/* What an event hands over: a list or a table with things in it. */
static _Alignas(16) struct {
    unsigned char table[0x30], list[0x28], node[MPP_HELD_MAX + 1u][0x40];
    unsigned char value[MPP_HELD_MAX + 1u][MPP_VALUE_SIZE];
    const unsigned char *member[MPP_HELD_MAX + 1u]; /* a group's */
} tmo_held;
static int tmo_held_station(const unsigned char *component) {
    return component == tmo_mod.thing[TMO_MOD_YARD];
}
static void tmo_held_value(unsigned char *at, int thing) {
    const uint32_t kind = thing == TMO_MOD_TEXT ? 0x54u : MPP_VALUE_COMPONENT;
    const uint64_t id = (uint64_t)(TMO_MOD + thing);
    memcpy(at, &kind, 4);
    memcpy(at + 8, &id, 8);
}
/* 1: a signal on nobody's object in nobody's scope, a word and then `n` things in a value of `kind`, is taken
 * for the ships' owner's; without a store his scope cannot open, that is refused and counted. */
static int tmo_held_heard(unsigned at, uint32_t kind, const int *things, unsigned n) {
    unsigned char *const cue = tmo_mod.cue[at], *const param = cue + MPP_EVENT_PARAM_KIND;
    const LONG64 held = mpp_mod_held, refused = mpp_refused;
    const int group = kind == MPP_VALUE_GROUP;
    const uintptr_t first = group ? (uintptr_t)tmo_held.member : (uintptr_t)tmo_held.value;
    const uintptr_t end = first + (uintptr_t)n * (group ? sizeof(tmo_held.member[0]) : MPP_VALUE_SIZE);
    const uintptr_t root = n ? (uintptr_t)tmo_held.node[0] : 0;
    const uintptr_t value = (uintptr_t)(kind == MPP_VALUE_TABLE ? tmo_held.table : tmo_held.list);
    memset(&tmo_held, 0, sizeof(tmo_held));
    memcpy(tmo_held.list + MPP_LIST_VALUES, &first, 8);
    memcpy(tmo_held.list + MPP_LIST_VALUES + 8, &end, 8);
    memcpy(tmo_held.table + MPP_TABLE_ROOT, &root, 8);
    for (unsigned i = 0; i < n; i++) {
        tmo_held_value(tmo_held.value[i], things[i]);
        tmo_held.member[i] = things[i] == TMO_MOD_TEXT ? NULL : tmo_mod.thing[things[i]];
        tmo_held_value(tmo_held.node[i] + MPP_TABLE_VALUE, things[i]);
        for (unsigned side = 0; side < 2 && 2 * i + 1 + side < n; side++) {
            const uintptr_t below = (uintptr_t)tmo_held.node[2 * i + 1 + side];
            memcpy(tmo_held.node[i] + MPP_TABLE_BELOW + side * 8, &below, 8);
        }
    }
    tmo_mod_value(at, MPP_EVENT_OBJECT_KIND, MPP_EVENT_OBJECT, TMO_MOD_NPC);
    tmo_held_value(param, TMO_MOD_TEXT);
    if (kind == MPP_VALUE_COMPONENT) {
        tmo_held_value(param + MPP_VALUE_SIZE, things[0]);
    } else {
        memcpy(param + MPP_VALUE_SIZE, &kind, 4);
        memcpy(param + MPP_VALUE_SIZE + 8, &value, 8);
    }
    mpp_frame_leave(mpp_frame_enter(cue));
    memset(param, 0, MPP_EVENT_PARAMS * MPP_VALUE_SIZE);
    assert(mpp_refused - refused == mpp_mod_held - held);
    return (int)(mpp_mod_held - held);
}
static void tmo_mod_held(unsigned k) {
    static char text[MPP_NOTICE_ROWS * 160u + 16u];
    char slot[32];
    static const uint32_t kinds[3] = {MPP_VALUE_LIST, MPP_VALUE_GROUP, MPP_VALUE_TABLE};
    const LONG64 held = mpp_mod_held, refused = mpp_refused;
    const unsigned rows = mpp_mod_rows;
    unsigned char *const yard = tmo_mod.thing[TMO_MOD_YARD];
    int many[MPP_HELD_MAX + 1u];
    mpp_cmd_tests.station = tmo_held_station;
    for (unsigned i = 0; i < 3; i++) {
        const uint32_t kind = kinds[i];
        /* the ship, its pilot, among words and what is an NPC's; in a sector that is player 1's */
        assert(tmo_held_heard(0, kind, (const int[]){TMO_MOD_SHIP}, 1) == 1);
        assert(tmo_held_heard(0, kind, (const int[]){TMO_MOD_TEXT, TMO_MOD_CREW, TMO_MOD_NPC}, 3) == 1);
        assert(tmo_held_heard(0, kind, (const int[]){TMO_MOD_SPACE, TMO_MOD_TEXT, TMO_MOD_SHIP}, 3) == 1);
        /* nothing, no company's, player 1's, both players' ships whichever is first: nobody's as before */
        assert(!tmo_held_heard(0, kind, NULL, 0) && !tmo_held_heard(0, kind, (const int[]){TMO_MOD_NPC}, 1));
        assert(!tmo_held_heard(0, kind, (const int[]){TMO_MOD_FIRST}, 1));
        assert(!tmo_held_heard(0, kind, (const int[]){TMO_MOD_FIRST, TMO_MOD_SHIP}, 2));
        assert(!tmo_held_heard(0, kind, (const int[]){TMO_MOD_SHIP, TMO_MOD_FIRST, TMO_MOD_SHIP}, 3));
        /* a station alone says it; beside a ship the ship does */
        assert(tmo_held_heard(0, kind, (const int[]){TMO_MOD_YARD}, 1) == 1);
        assert(!tmo_held_heard(0, kind, (const int[]){TMO_MOD_YARD, TMO_MOD_FIRST}, 2));
        test_company_object(yard, tmo_mod.company[0], NULL);
        assert(!tmo_held_heard(0, kind, (const int[]){TMO_MOD_YARD}, 1));
        assert(tmo_held_heard(0, kind, (const int[]){TMO_MOD_YARD, TMO_MOD_SHIP}, 2) == 1);
        test_company_object(yard, tmo_mod.company[1], NULL);
        /* somebody's book is not looked through; X4's own script is not asked */
        for (unsigned n = 0; n <= MPP_HELD_MAX; n++) {
            many[n] = n ? TMO_MOD_TEXT : TMO_MOD_SHIP;
        }
        assert(tmo_held_heard(0, kind, many, MPP_HELD_MAX) == 1);
        assert(!tmo_held_heard(0, kind, many, MPP_HELD_MAX + 1u));
        assert(!tmo_held_heard(1, kind, (const int[]){TMO_MOD_SHIP}, 1));
    }
    while (mpp_notice_rows_text(text, sizeof(text)) > 0) {
    }
    assert(tmo_held_heard(0, MPP_VALUE_COMPONENT, (const int[]){TMO_MOD_SHIP}, 1) == 1);
    snprintf(slot, sizeof(slot), " slot=%u scope=0 ", k);
    assert(mpp_notice_rows_text(text, sizeof(text)) > 0 && strstr(text, slot));
    mpp_cmd_tests.station = NULL;
    mpp_mod_held = held;
    mpp_refused = refused;
    mpp_mod_rows = rows;
}
/* X4's event of a menu's word whose control is `control`: a std::string, inline or on the heap. */
static unsigned char *tmo_mod_word(const char *control) {
    static _Alignas(16) unsigned char event[0x60];
    static char heap[64];
    const uint64_t n = strlen(control), capacity = n < 16 ? 15 : sizeof(heap) - 1;
    const uintptr_t vtable = (uintptr_t)X4P(X4_RVA_UI_TRIGGERED_EVENT_VTABLE), away = (uintptr_t)heap;
    memset(event, 0, sizeof(event));
    memcpy(event, &vtable, 8);
    if (n < 16) {
        memcpy(event + MPP_UI_WORD_CONTROL, control, n + 1);
    } else {
        memcpy(heap, control, n + 1);
        memcpy(event + MPP_UI_WORD_CONTROL, &away, 8);
    }
    memcpy(event + MPP_UI_WORD_CONTROL + 0x10, &n, 8);
    memcpy(event + MPP_UI_WORD_CONTROL + 0x18, &capacity, 8);
    return event;
}
/* The control's name as a script hears it. */
static int tmo_mod_heard(const unsigned char *event, const char *control) {
    uint64_t n = 0, capacity = 0;
    const char *text = (const char *)event + MPP_UI_WORD_CONTROL;
    memcpy(&n, text + 0x10, 8);
    memcpy(&capacity, text + 0x18, 8);
    if (capacity >= 16) {
        memcpy(&text, text, 8);
    }
    return n == strlen(control) && !strcmp(text, control);
}
/* Player 1's own word: the replay's mark comes off before the scripts hear the name, and until the delivery
 * ends the frame is slot 1's, whatever it is about, and what it makes; not a frame of X4's own script, not a
 * word without the mark, on another player or inside another slot's scope. The mark comes off in all
 * of them. */
static void tmo_mod_said(void) {
    const LONG64 scoped = mpp_mod_scoped;
    static const int about[4] = {-1, TMO_MOD_SHIP, TMO_MOD_FIRST, TMO_MOD_NPC};
    unsigned char *const was = pslot_p1, *const first = tmo_mod.first;
    unsigned char *event = tmo_mod_word("Go\x7f");
    pslot_p1 = first;
    assert(mpp_mod_word_begin(first, event) == 1 && tmo_mod_heard(event, "Go"));
    for (unsigned i = 0; i < 4; i++) {
        tmo_mod_value(0, MPP_EVENT_OBJECT_KIND, MPP_EVENT_OBJECT, about[i]);
        tmo_mod_value(0, MPP_EVENT_PARAM_KIND, MPP_EVENT_PARAM, -1);
        const unsigned code = mpp_frame_enter(tmo_mod.cue[0]);
        assert((code & MPP_FRAME_OWNED1) && (code & MPP_FRAME_NOTICE));
        assert(mpp_show_slot() == 1 && !pstk_scope_slot);
        mpp_notices_on = 1;
        mpp_created_root(tmo_mod.made);
        mpp_notices_on = 0;
        assert(mpp_owner_of(TMO_MOD + 0x300) == 1);
        mpp_count = 0;
        mpp_frame_leave(code);
        assert(!mpp_show_slot() && !mpp_notice_open);
    }
    assert(mpp_mod_scoped == scoped + 4);
    const unsigned own = mpp_frame_enter(tmo_mod.cue[1]);
    assert(!(own & MPP_FRAME_OWNED1) && !mpp_show_slot());
    mpp_frame_leave(own);
    mpp_mod_word_end();
    assert(!tmo_mod_whose(0, -1, -1, 0) && mpp_mod_scoped == scoped + 4);
    event = tmo_mod_word("a control with a long name\x7f");
    assert(mpp_mod_word_begin(first, event) == 1 && tmo_mod_heard(event, "a control with a long name"));
    mpp_mod_word_end();
    event = tmo_mod_word("Go");
    assert(!mpp_mod_word_begin(first, event) && tmo_mod_heard(event, "Go"));
    event = tmo_mod_word("Go\x7f");
    assert(!mpp_mod_word_begin(tmo_mod.player, event) && tmo_mod_heard(event, "Go"));
    /* before the slots are taken: nobody's word, but the mark comes off, and the replay is told to put none */
    event = tmo_mod_word("Go\x7f");
    pslot_p1 = NULL;
    assert(!mpp_mod_word() && !mpp_mod_word_begin(first, event) && tmo_mod_heard(event, "Go"));
    pslot_p1 = first;
    event = tmo_mod_word("Go\x7f");
    pstk_scope_slot = 2;
    assert(!mpp_mod_word_begin(first, event) && tmo_mod_heard(event, "Go"));
    pstk_scope_slot = 0;
    pslot_p1 = was;
    mpp_mod_scoped = scoped;
}
static void tmo_mod_name(unsigned at, const char *name) {
    const uint64_t n = strlen(name), capacity = 15;
    unsigned char *const script = tmo_mod.script[at];
    memcpy(script + CUE_PATH_SCRIPT_NAME, name, n + 1);
    memcpy(script + CUE_PATH_SCRIPT_NAME + 0x10, &n, 8);
    memcpy(script + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
}
/* While a guest loads: the signals of X4's Setup script do not reach a mod's cue; those of another script do,
 * X4's own cues hear all, and so does everybody once the question is taken back. */
static void tmo_mod_signal(void) {
    unsigned char *const theirs = tmo_mod.cue[0], *const stock = tmo_mod.cue[1], *const sender = tmo_mod.made;
    const uirep_fns fns_was = uirep_fn;
    unsigned char *const live_was = test_mpp_live;
    const uint64_t live_id_was = test_mpp_live_id, id = TMO_MOD + 0x300, issued = stats.issued;
    const uint32_t kind = X4_VALUE_SCRIPT_VALUE_TYPE_CUE;
    const uintptr_t script = (uintptr_t)tmo_mod.script[2];
    const LONG64 signals = script_rng_load.signals;
    memcpy(sender + CUE_PATH_SCRIPT, &script, 8);
    tmo_mod_name(2, "Setup");
    test_mpp_live = sender;
    test_mpp_live_id = id;
    uirep_fn.find = test_mpp_find;
    for (unsigned i = 0; i < 2; i++) {
        memcpy(tmo_mod.cue[i] + MPP_EVENT_OBJECT_KIND, &kind, 4);
        memcpy(tmo_mod.cue[i] + MPP_EVENT_OBJECT, &id, 8);
    }
    assert(!mpp_mod_signal_deaf(theirs));
    script_rng_load.deaf = mpp_mod_load_deaf;
    assert(mpp_mod_signal_deaf(theirs) && !mpp_mod_signal_deaf(stock) && !mpp_mod_signal_deaf(NULL));
    assert(script_rng_load.signals == signals + 1);
    tmo_mod_name(2, "Trade");
    assert(!mpp_mod_signal_deaf(theirs));
    tmo_mod_name(2, "Setup");
    test_mpp_live_id = 0; /* a sender that is no more */
    assert(!mpp_mod_signal_deaf(theirs));
    test_mpp_live_id = id;
    tmo_mod_value(0, MPP_EVENT_OBJECT_KIND, MPP_EVENT_OBJECT, TMO_MOD_SHIP); /* an event about a ship */
    assert(!mpp_mod_signal_deaf(theirs));
    script_rng_load.deaf = NULL;
    /* before the first step an address says nothing: the load puts another script there */
    stats.issued = 0;
    assert(!mpp_mod_load_deaf(sender));
    tmo_mod_name(2, "TheirScript");
    assert(mpp_mod_load_deaf(sender));
    stats.issued = issued;
    const uintptr_t none = 0;
    memcpy(sender + CUE_PATH_SCRIPT, &none, 8);
    uirep_fn = fns_was;
    test_mpp_live = live_was;
    test_mpp_live_id = live_id_was;
}
/* An event of a player's own with somebody else's ship as its parameter (whom they shot at): theirs, not the
 * ship's owner's. An attack told by the attacked object still names the attacker as before. */
static void tmo_mod_other(unsigned k) {
    unsigned char *const event = tmo_mod.cue[0] + X4_OFF_MD_CUE_EVENT;
    const LONG64 other = mpp_notice_other, scoped = mpp_mod_scoped, param = mpp_mod_param;
    const unsigned rows = mpp_mod_rows;
    const uint32_t shot = X4_MD_EVENT_PLAYER_ATTACKED_OBJECT, attacked = X4_MD_EVENT_OBJECT_ATTACKED, none = 0;
    memcpy(event, &shot, 4);
    assert(!tmo_mod_whose(0, -1, TMO_MOD_SHIP, 0) && mpp_notice_other == other + 1);
    assert(tmo_mod_whose(0, -1, TMO_MOD_FIRST, k) == k && mpp_notice_other == other + 2);
    assert(tmo_mod_whose(0, -1, TMO_MOD_SHIP, k) == k && mpp_notice_other == other + 2);
    assert(mpp_mod_scoped == scoped + 2 && mpp_mod_param == param);
    memcpy(event, &attacked, 4);
    assert(tmo_mod_whose(0, TMO_MOD_NPC, TMO_MOD_SHIP, k) == k && mpp_mod_param == param + 1);
    memcpy(event, &none, 4);
    mpp_notice_other = other;
    mpp_mod_scoped = scoped;
    mpp_mod_param = param;
    mpp_mod_rows = rows;
}
static void tmo_mod_play(unsigned k) {
    const unsigned other = k == 2 ? 3 : 2;
    tmo_mod_scene(k);
    /* no mod named: as before */
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, k) && tmo_mod_row(" mods=0/0/0/0"));
    assert(!mpp_mod_load_deaf(tmo_mod.cue[0]));
    assert(!mpp_mod_add(NULL) && !mpp_mod_add("") && mpp_mod_add("TheirScript") && mpp_mod_add("TheirScript") &&
           mpp_mod_count == 1);
    /* a guest's own load: the mod's script does not hear it, X4's does */
    assert(mpp_mod_load_deaf(tmo_mod.cue[0]) && !mpp_mod_load_deaf(tmo_mod.cue[1]));
    tmo_mod_signal();
    /* about slot k's company's ship, its pilot, or named as the parameter beside somebody else's */
    assert(tmo_mod_whose(0, TMO_MOD_SHIP, -1, k) == k && tmo_mod_whose(0, TMO_MOD_CREW, -1, k) == k);
    assert(tmo_mod_whose(0, TMO_MOD_NPC, TMO_MOD_SHIP, k) == k && tmo_mod_row(" mods=1/2/1/0"));
    /* heard in slot k's scope, about nobody or an NPC's ship; outside every scope that is nobody's */
    assert(tmo_mod_whose(0, -1, -1, k) == k && tmo_mod_whose(0, TMO_MOD_NPC, -1, k) == k);
    assert(!tmo_mod_whose(0, -1, -1, 0) && !tmo_mod_whose(0, TMO_MOD_NPC, -1, 0));
    /* player 1's company's ship is never slot k's, wherever it is heard; nor is a script of X4's */
    assert(!tmo_mod_whose(0, TMO_MOD_FIRST, TMO_MOD_SHIP, k) && !tmo_mod_whose(0, TMO_MOD_FIRST, -1, 0));
    assert(!tmo_mod_whose(1, TMO_MOD_SHIP, -1, k) && tmo_mod_row(" mods=1/2/1/2"));
    tmo_mod_other(k);
    /* asked for outside every scope and without a store: refused, counted; in another slot's scope: as it is */
    const LONG64 refused = mpp_refused, conflicts = mpp_conflicts;
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, 0) && mpp_refused == refused + 1);
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, other) && mpp_conflicts == conflicts + 1);
    assert(tmo_mod_row(" mods=1/4/1/2"));
    /* a step that is no event, and another thread */
    tmo_mod.frame.source = SR_TIMED;
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, k));
    tmo_mod.frame.source = SR_CUE;
    ++ui_thread;
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, k));
    --ui_thread;
    tmo_mod_tree(k);
    tmo_mod_said();
    tmo_mod_held(k);
    /* one company for both: its ships are nobody's as before, slot k's own scope still says whose deed it is */
    test_mpp_factions[k] = tmo_mod.company[0];
    test_company_object(tmo_mod.thing[TMO_MOD_SHIP], tmo_mod.company[0], NULL);
    stats.issued++;
    assert(!tmo_mod_whose(0, TMO_MOD_SHIP, -1, 0) && tmo_mod_whose(0, TMO_MOD_SHIP, -1, k) == k);
    mpp_cmd_tests.station = tmo_held_station;
    assert(!tmo_held_heard(0, MPP_VALUE_TABLE, (const int[]){TMO_MOD_SHIP}, 1));
    mpp_cmd_tests.station = NULL;
    assert(tmo_mod_row(" mods=1/4/1/3/0") && mpp_mod_rows == 12);
    pslots[k].player = NULL;
}
static void test_mission_owner_mods(void) {
    unsigned char *const base = pnat_base, *const player2 = pslots[2].player, *const player8 = pslots[8].player;
    unsigned char *(*const component_was)(uint64_t) = mpp_cmd_component_test;
    int (*const ship_was)(const unsigned char *) = mpp_cmd_ship_test;
    void *(*const of_was)(unsigned) = mpp_faction_of;
    void *volatile *(*const cell_was)(void) = mpp_faction_cell;
    script_rng_frame *const frame_was = script_rng_current;
    const unsigned scope_was = pstk_scope_slot;
    const DWORD thread_was = ui_thread;
    const uint64_t issued_was = stats.issued;
    const int notices_was = mpp_notices_on, groups_was = mpp_groups_on;
    pnat_base = image;
    mpp_cmd_component_test = tmo_mod_component;
    mpp_cmd_ship_test = test_company_ship;
    mpp_faction_of = test_mpp_faction_of;
    mpp_faction_cell = test_mpp_cell;
    script_rng_current = &tmo_mod.frame;
    ui_thread = GetCurrentThreadId();
    mpp_notices_on = mpp_groups_on = 0;
    mpp_armed = 1;
    pslots[2].player = pslots[8].player = NULL;
    tmo_mod_play(2);
    tmo_mod_play(8);
    pnat_base = base;
    mpp_cmd_component_test = component_was;
    mpp_cmd_ship_test = ship_was;
    mpp_faction_of = of_was;
    mpp_faction_cell = cell_was;
    script_rng_current = frame_was;
    pstk_scope_slot = scope_was;
    ui_thread = thread_was;
    stats.issued = issued_was;
    mpp_notices_on = notices_was;
    mpp_groups_on = groups_was;
    pslots[2].player = player2;
    pslots[8].player = player8;
    memset(test_company_controllables, 0, sizeof(test_company_controllables));
    memset(test_mpp_factions, 0, sizeof(test_mpp_factions));
    mpp_armed = 0;
    mpp_count = mpp_mod_count = mpp_mod_rows = 0;
    mpp_mod_object = mpp_mod_param = mpp_mod_scoped = mpp_mod_held = 0;
    printf("missions per player: a mod's background scripts hear an event as the player it concerns PASS\n");
}
