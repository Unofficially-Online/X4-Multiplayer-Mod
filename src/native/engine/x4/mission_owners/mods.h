/* Mission owners, part: a mod's own background scripts hear an event as the player it concerns.
 * SIMULATION-AFFECTING: the names, the owners of ships and stations and the scopes are the same on every PC. */

/* Such a script listens to the whole galaxy, then asks 'is it the player's' and takes 'the player's money'. In
 * a frame nobody owns that is player 1 and player 1's company, so it passes over the ships of a player with a
 * company of their own. Here a frame of a mod's script is slot k's when its event is about a ship or station
 * of slot k's own company (the event's object, else its parameter: a wingman that left is named there), else
 * when it is heard inside slot k's scope: their click, or what their ship's own script signals. What it makes
 * is slot k's too, so a step that waits stays theirs. An event about player 1's company is left as it was.
 * Heard in nobody's scope and about nobody, it may still say whose it is: a mod tells itself 'this ship needs
 * that' by a signal on the galaxy with the ship in a list or a table beside it (mpp_handed_slot).
 * Player 1's scope is X4's own state, none is open behind their click: the replay marks such a word, and
 * while X4 hands it out (mpp_mod_word_begin) the frame is slot 1's, whatever it is about: their page opens on
 * their PC alone.
 * The names are those of the session's mods (gate.mpp_mod_script); X4's own scripts are never among them. */
static struct {
    unsigned count, rows, said;
    uint64_t names[MPP_MODS];
    uintptr_t seen[MPP_MOD_SEEN]; /* a script object once asked for; its lowest bit: a mod's */
    volatile LONG64 object, param, scoped, held;
} mpp_mods;
#define mpp_mod_count mpp_mods.count
#define mpp_mod_rows mpp_mods.rows
#define mpp_mod_said mpp_mods.said
#define mpp_mod_names mpp_mods.names
#define mpp_mod_seen mpp_mods.seen
#define mpp_mod_object mpp_mods.object
#define mpp_mod_param mpp_mods.param
#define mpp_mod_scoped mpp_mods.scoped
#define mpp_mod_held mpp_mods.held
static unsigned mpp_company_whose(uintptr_t entity); /* players/missions/mission_owners/ai.h */
static uintptr_t mpp_controllable_of(uintptr_t object);
static int mpp_ai_companies_read(void);
static unsigned char *mpp_cmd_component(uint64_t id);
static uint64_t mpp_id_at(const unsigned char *object);
static int mpp_cmd_is_station(const unsigned char *component);

/* gate.mpp_mod_script(name): a script of the session's mods; 1 on the list, 0 no name or no room. */
static int mpp_mod_add(const char *script) {
    const size_t n = script ? strlen(script) : 0;
    if (!n || n >= CUE_PATH_NAME_MAX) {
        return 0;
    }
    const uint64_t key = cue_fnv(CUE_FNV_BASIS, script, n);
    for (unsigned i = 0; i < mpp_mod_count; i++) {
        if (mpp_mod_names[i] == key) {
            return 1;
        }
    }
    if (mpp_mod_count == MPP_MODS) {
        return 0;
    }
    mpp_mod_names[mpp_mod_count++] = key;
    memset(mpp_mod_seen, 0, sizeof(mpp_mod_seen)); /* a script seen before it was named is asked again */
    return 1;
}
/* 1: this cue is of a script on the list. The answer is kept by the script's address from the first step on:
 * a load before it puts another script there. */
static int mpp_mod_script(const unsigned char *cue) {
    uintptr_t def = 0, script = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    if (!sample_read((const void *)(def + CUE_PATH_SCRIPT), &script, 8) || !script) {
        return 0;
    }
    uintptr_t *const seen = &mpp_mod_seen[(script >> 4) % MPP_MOD_SEEN];
    if ((*seen & ~(uintptr_t)1) == script) {
        return (int)(*seen & 1u);
    }
    const int n = cue_string_with(read_local, script + CUE_PATH_SCRIPT_NAME, name, sizeof(name), &size);
    if (n <= 0) {
        return 0;
    }
    const uint64_t key = cue_fnv(CUE_FNV_BASIS, name, (size_t)n);
    unsigned i = 0;
    while (i < mpp_mod_count && mpp_mod_names[i] != key) {
        i++;
    }
    if (stats.issued) {
        *seen = script | (uintptr_t)(i < mpp_mod_count);
    }
    return i < mpp_mod_count;
}
/* 1: a mod's cue. Asked while a guest loads into a running game (native_gate_join_mute_mod_load): their PC
 * alone loads, so what a mod's scripts do at what a load raises would happen there alone. */
static int mpp_mod_load_deaf(const unsigned char *cue) {
    return mpp_mod_count && mpp_mod_script(cue);
}
static int mpp_cue_of_module(const unsigned char *cue, const char *module_name); /* active.h */
/* md_timed_silent, before a listener of a cue's event is checked: 1 while that question is open, for a mod's
 * cue, when the event is one of X4's Setup script. It hears the load too and signals its Start, which X4 names
 * to script writers as the place to begin; the signal is delivered before the admission, on the guest alone.
 * Any other sender's is heard: it may be one the session has waiting. */
static int mpp_mod_signal_deaf(const unsigned char *listener) {
    uint32_t kind = 0;
    uint64_t sender = 0;
    if (!script_rng_load.deaf || !listener || !mpp_mod_load_deaf(listener) ||
        !sample_read(listener + MPP_EVENT_OBJECT_KIND, &kind, 4) || kind != X4_VALUE_SCRIPT_VALUE_TYPE_CUE ||
        !sample_read(listener + MPP_EVENT_OBJECT, &sender, 8) ||
        !mpp_cue_of_module(uimis_cue(sender), "Setup")) {
        return 0;
    }
    InterlockedIncrement64(&script_rng_load.signals);
    return 1;
}
/* The component a typed value of the cue's event names, by its ID; 0 none. */
static uint64_t mpp_event_component(const unsigned char *cue, unsigned kind_at, unsigned value_at) {
    uint32_t kind = 0;
    uint64_t id = 0;
    return sample_read(cue + kind_at, &kind, 4) && kind == MPP_VALUE_COMPONENT &&
                           sample_read(cue + value_at, &id, 8)
                   ? id
                   : 0;
}
/* Around X4's delivery of an event on player 1 (event_order_word): 1 for a word the replay marked as the
 * player's own, until the end; the mark comes off whoever hears it. X4 only queues a menu's word, so nothing
 * the replay says around its call would last. */
static int mpp_mod_word_begin(void *source, void *event) {
    const int own = mpp_ui_word_own(event);
    mpp_mod_said = own && pslot_p1 && source == (void *)pslot_p1 && !pstk_scope_slot;
    return (int)mpp_mod_said;
}
static void mpp_mod_word_end(void) {
    mpp_mod_said = 0;
}
/* At the arming: no script is named yet; the words of player 1 are looked at from now on. */
static void mpp_mod_arm(void) {
    mpp_mod_count = mpp_mod_rows = mpp_mod_said = 0;
    mpp_mod_object = mpp_mod_param = mpp_mod_scoped = mpp_mod_held = 0;
    event_order_word.begin = mpp_mod_word_begin;
    event_order_word.end = mpp_mod_word_end;
}
/* gate.mpp_mod_word(): 1 when a marked word would be heard as player 1's: mods with scripts, our delivery, the
 * slots are taken. */
static int mpp_mod_word(void) {
    return mpp_armed && mpp_mod_count && pslot_p1 && event_order_armed && !event_order_failures &&
           event_order_word.begin == mpp_mod_word_begin;
}
/* Whose the objects are an event hands over: the slot whose company owns the ships among them and the people
 * aboard those; without one, the stations. A ship acts, the station it trades with may be another player's. */
#define MPP_HELD_MIXED (~0u)
typedef struct {
    unsigned left;     /* so many values more may be looked at */
    unsigned whose[2]; /* by ships, by stations: 0 nobody's, MPP_HELD_MIXED two companies' */
} mpp_handed;
static void mpp_handed_object(mpp_handed *h, uint64_t id) {
    const uintptr_t thing = id ? (uintptr_t)mpp_cmd_component(id) : 0;
    const uintptr_t on = thing ? mpp_controllable_of(thing) : 0;
    const unsigned k = on ? mpp_company_whose(thing) : 0; /* a sector is owned too, but nobody's to steer */
    if (k) {
        unsigned *const whose = &h->whose[mpp_cmd_is_station((const unsigned char *)on)];
        *whose = !*whose || *whose == k ? k : MPP_HELD_MIXED;
    }
}
/* 0: more than we look at, or not to be read. */
static int mpp_handed_list(mpp_handed *h, uintptr_t list, int group) {
    const unsigned size = group ? (unsigned)sizeof(uintptr_t) : MPP_VALUE_SIZE;
    uintptr_t at[2] = {0, 0};
    if (!sample_read((const void *)(list + MPP_LIST_VALUES), at, sizeof(at)) || at[1] < at[0] ||
        (at[1] - at[0]) / size > h->left) {
        return 0;
    }
    for (; at[0] < at[1]; at[0] += size, h->left--) {
        const unsigned char *thing = NULL;
        if (!group) {
            mpp_handed_object(h, mpp_event_component((const unsigned char *)at[0], 0, 8));
        } else if (sample_read((const void *)at[0], &thing, 8)) {
            mpp_handed_object(h, mpp_id_at(thing));
        }
    }
    return 1;
}
static int mpp_handed_table(mpp_handed *h, uintptr_t table) {
    uintptr_t nodes[MPP_HELD_MAX + 2u];
    unsigned n = 1;
    if (!sample_read((const void *)(table + MPP_TABLE_ROOT), &nodes[0], 8)) {
        return 0;
    }
    for (unsigned i = 0; i < n && nodes[0]; i++) {
        uintptr_t below[2] = {0, 0};
        if (!h->left || !sample_read((const void *)(nodes[i] + MPP_TABLE_BELOW), below, sizeof(below))) {
            return 0;
        }
        h->left--;
        mpp_handed_object(h, mpp_event_component((const unsigned char *)nodes[i] + MPP_TABLE_VALUE, 0, 8));
        for (unsigned side = 0; side < 2 && n < MPP_HELD_MAX + 2u; side++) {
            if (below[side]) {
                nodes[n++] = below[side];
            }
        }
    }
    return 1;
}
/* The slot (2..N) an event's parameters name; 0 for player 1's things, for two companies', and for more than
 * MPP_HELD_MAX values. All of them are looked at, so the order they stand in says nothing. */
static unsigned mpp_handed_slot(const unsigned char *cue) {
    mpp_handed h = {.left = MPP_HELD_MAX};
    if (!mpp_ai_companies_read()) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_EVENT_PARAMS; i++) {
        const unsigned char *const value = cue + MPP_EVENT_PARAM_KIND + i * MPP_VALUE_SIZE;
        uint32_t kind = 0;
        uintptr_t at = 0;
        if (!sample_read(value, &kind, 4) || !sample_read(value + 8, &at, 8) || !at) {
            continue;
        }
        if (kind == MPP_VALUE_COMPONENT) {
            mpp_handed_object(&h, at);
        } else if (((kind == MPP_VALUE_LIST || kind == MPP_VALUE_GROUP) &&
                    !mpp_handed_list(&h, at, kind == MPP_VALUE_GROUP)) ||
                   (kind == MPP_VALUE_TABLE && !mpp_handed_table(&h, at))) {
            return 0;
        }
    }
    const unsigned k = h.whose[h.whose[0] ? 0 : 1];
    return k >= 2 && k <= PILOT_SLOTS ? k : 0;
}
/* The slot whose frame this event frame of a mod's script is, 0 none. */
static unsigned mpp_mod_slot(const unsigned char *cue) {
    const script_rng_frame *const f = script_rng_current;
    if (!f || f->source != SR_CUE || !mpp_is_cue(cue) || !pslot_frame_thread() || !mpp_mod_script(cue)) {
        return 0;
    }
    const unsigned scope = pstk_scope_slot;
    if (mpp_mod_said && !scope) {
        InterlockedIncrement64(&mpp_mod_scoped);
        return 1;
    }
    const uint64_t about[2] = {mpp_event_component(cue, MPP_EVENT_OBJECT_KIND, MPP_EVENT_OBJECT),
                               mpp_event_component(cue, MPP_EVENT_PARAM_KIND, MPP_EVENT_PARAM)};
    const int scoped = scope >= 2 && scope <= PILOT_SLOTS;
    const int other = mpp_other_side(mpp_event_of(cue)); /* its parameter is whom the player shot at, a target, ... */
    for (unsigned i = 0; i < 2; i++) {
        const unsigned k = about[i] ? mpp_company_whose((uintptr_t)mpp_cmd_component(about[i])) : 0;
        if (i && other) {
            if (k && k != (scoped ? scope : 1u)) {
                InterlockedIncrement64(&mpp_notice_other);
            }
            break;
        }
        if (k == 1) {
            return 0; /* player 1's company's: as it was */
        }
        if (k) {
            InterlockedIncrement64(i ? &mpp_mod_param : &mpp_mod_object);
            return k;
        }
    }
    if (scoped) {
        InterlockedIncrement64(&mpp_mod_scoped);
        return scope;
    }
    const unsigned held = scope || other ? 0 : mpp_handed_slot(cue);
    if (held) {
        InterlockedIncrement64(&mpp_mod_held);
    }
    return held;
}
/* ` mods=<scripts named>/<frames by the event's object>/<by its parameter>/<by the open scope, or player 1's own
 * word>/<by what its lists and tables hold>`: alike on every PC. */
static void mpp_status_mods(status_row *row) {
    status_key(row, "mods");
    status_append_uint(row, mpp_mod_count);
    status_append_text(row, "/");
    status_append_i64(row, mpp_mod_object);
    status_append_text(row, "/");
    status_append_i64(row, mpp_mod_param);
    status_append_text(row, "/");
    status_append_i64(row, mpp_mod_scoped);
    status_append_text(row, "/");
    status_append_i64(row, mpp_mod_held);
}
