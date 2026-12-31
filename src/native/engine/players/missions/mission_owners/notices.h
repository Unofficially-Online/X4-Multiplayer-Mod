/* Mission owners, part: a player's own notices and the shared groups. */

/* ---- A player's own notices (native_gate_notices_per_player, native_gate_shared_groups) ---- */

/* An event frame of an unowned cue in a notice script, whose event names a player's ship or that player, is
 * that player's frame. Modes frames are player 1's. CinematicCamera has a rule of its own
 * (mpp_camera_slot). With shared groups the rule holds in every script but the denied ones, for slots 2..N,
 * by the event's object only. */
static const char *const mpp_notice_names[MPP_NOTICE_SCRIPTS] = {"Notifications", "NPC_UseCases", "Modes",
                                                                 "CinematicCamera"};
/* The switches (gate.mpp_notices, gate.shared_groups, before step 1) and the frame thread's state. */
static int mpp_notices_on;
static int mpp_groups_on; /* native_gate_shared_groups: the rule in every script, slots 2..N, by the object */
static volatile LONG64 mpp_group_frames;
static int mpp_script_denied(const unsigned char *cue);
static unsigned mpp_notice_open,
        mpp_notice_depth; /* the slot of the notice frames on the MD stack now, and how many */
static uintptr_t mpp_notice_scripts[MPP_NOTICE_SCRIPTS], mpp_notice_not[64];
static volatile LONG64 mpp_notice_frames, mpp_notice_claims, mpp_notice_forwarded;
/* Which notice script this cue is of, counted from 1 in the names' order, 0 none (the script object is
 * remembered either way). */
static int mpp_notice_script(const unsigned char *cue) {
    uintptr_t def = 0, script = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    if (!sample_read((const void *)(def + CUE_PATH_SCRIPT), &script, 8) || !script) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_NOTICE_SCRIPTS; i++) {
        if (mpp_notice_scripts[i] == script) {
            return (int)i + 1;
        }
    }
    const unsigned seen = (unsigned)((script >> 4) % 64u);
    if (mpp_notice_not[seen] == script) {
        return 0;
    }
    const int n = cue_string_with(read_local, script + CUE_PATH_SCRIPT_NAME, name, sizeof(name), &size);
    for (unsigned i = 0; n > 0 && i < MPP_NOTICE_SCRIPTS; i++) {
        if ((size_t)n == strlen(mpp_notice_names[i]) && !memcmp(name, mpp_notice_names[i], (size_t)n)) {
            mpp_notice_scripts[i] = script;
            return (int)i + 1;
        }
    }
    mpp_notice_not[seen] = script;
    return 0;
}
/* A component's ID, 0 when unreadable. */
static uint64_t mpp_id_at(const unsigned char *object) {
    uint64_t id = 0;
    return object && sample_read(object + 8, &id, 8) ? id : 0;
}
/* The slot whose ship (its pilot slot's, or the one it sits in), player or player's ship computer has
 * this component ID; 0 none. */
static unsigned mpp_slot_by_id(uint64_t id) {
    if (!id) {
        return 0;
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        if (pilot_slots[k - 1].resolved && pilot_slots[k - 1].runtime == id) {
            return k;
        }
        if (k >= 2 && ((pslots[k].ship && mpp_id_at(pslots[k].ship) == id) ||
                       (pslots[k].player && mpp_id_at(pslots[k].player) == id))) {
            return k;
        }
    }
    if (pslot_p1 && mpp_id_at(pslot_p1) == id) {
        return 1u;
    }
    return pvehk_computer_slot_by_id(id);
}
static struct {
    volatile LONG64 scoped, param, other, deeds1, camera;
    unsigned camera_by; /* who started the live stream last, 0 nobody yet */
} mpp_notice_counts;
#define mpp_notice_scoped mpp_notice_counts.scoped
#define mpp_notice_param mpp_notice_counts.param
#define mpp_notice_other mpp_notice_counts.other /* the parameter was another player's ship, on the other side */
#define mpp_notice_deeds1 mpp_notice_counts.deeds1
#define mpp_camera_frames mpp_notice_counts.camera
#define mpp_camera_by mpp_notice_counts.camera_by
#include "x4/ui/collection.h"

static int mpp_deed1_now(void) {
    return pslot_p1 && event_order_now_event && event_order_now_source == pslot_p1 && !pvehk_forward_slot &&
           mpp_collect_event(event_order_now_event);
}
/* A frame of another script than the notices': slot k >= 2 whose ship or player its event's object is, 0 none. */
static unsigned mpp_group_slot(const unsigned char *cue, uint64_t id) {
    const unsigned k = mpp_slot_by_id(id);
    if (k < 2 || k > PILOT_SLOTS || mpp_script_denied(cue)) {
        return 0;
    }
    InterlockedIncrement64(&mpp_group_frames);
    return k;
}
static unsigned cvo_event_slot_now(void); /* conversation_owner.h, behind this file */
/* The slot whose live stream this event frame starts or steers, 0 none. X4 tells the script what a player
 * asks of its camera by signals on that player's own entity; a conversation's outcome starts a stream too.
 * Every other event names what the camera watches, maybe a player's ship: that player did nothing, the
 * frame is nobody's and shows for the streamer (mpp_camera_shown). The answer opens scopes, so it never reads
 * who streams: a client that joined during a stream does not know. */
static unsigned mpp_camera_slot(uint64_t id) {
    const unsigned scope = pstk_scope_slot;
    const int scoped = scope >= 2 && scope <= PILOT_SLOTS;
    const int start = !strcmp(script_rng_current->id.name, MPP_CAMERA_START);
    unsigned k = 0;
    if (id && pslot_p1 && mpp_id_at(pslot_p1) == id) {
        k = scoped && pvehk_forward_slot == scope ? scope : 1u; /* slot k's signal, forwarded */
    }
    for (unsigned i = 2; id && !k && i <= PILOT_SLOTS; i++) {
        k = pslots[i].player && mpp_id_at(pslots[i].player) == id ? i : 0u;
    }
    if (!k && start) { /* a conversation: slot k's runs in its scope */
        k = scoped ? scope : !scope && cvo_event_slot_now() == 1 ? 1u : 0u;
    }
    if (k && start) {
        mpp_camera_by = k;
    }
    return k;
}
/* The number of the event a cue holds, 0 none. */
static uint32_t mpp_event_of(const unsigned char *cue) {
    uint32_t event = 0;
    return sample_read(cue + X4_OFF_MD_CUE_EVENT, &event, 4) ? event : 0;
}
/* A player's own event whose parameter is the other side: who attacked, whom the player attacked or killed, what
 * the player's target or the autopilot's is. Another player's ship named there does not make the event theirs. */
static int mpp_other_side(uint32_t event) {
    return event == X4_MD_EVENT_PLAYER_KILLED_OBJECT || event == X4_MD_EVENT_PLAYER_OWNED_ATTACKED ||
           event == X4_MD_EVENT_PLAYER_ATTACKED_OBJECT || event == X4_MD_EVENT_PLAYER_CHANGED_TARGET ||
           event == X4_MD_EVENT_AUTOPILOT_TARGET_SET;
}
/* The slot whose notice this frame is, 0 none: by the event's object, else its parameter (not the other side's),
 * else an open scope of slots 2..N (the scope says whose deed an event about nobody is). */
static unsigned mpp_notice_slot(const unsigned char *cue) {
    const script_rng_frame *const f = script_rng_current;
    uint32_t kind = 0;
    uint64_t id = 0, param = 0;
    uintptr_t vt = 0;
    if (!f || f->source != SR_CUE || !cue || !sample_read(cue, &vt, 8) ||
        vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT))) {
        return 0;
    }
    const unsigned scope = pstk_scope_slot;
    const int named = sample_read(cue + MPP_EVENT_OBJECT_KIND, &kind, 4) && kind == MPP_VALUE_COMPONENT &&
                      sample_read(cue + MPP_EVENT_OBJECT, &id, 8) && id;
    uint32_t param_kind = 0;
    const int by_param = sample_read(cue + MPP_EVENT_PARAM_KIND, &param_kind, 4) &&
                         param_kind == MPP_VALUE_COMPONENT && sample_read(cue + MPP_EVENT_PARAM, &param, 8) &&
                         param;
    const int deed1 = scope < 2 && mpp_notices_on && mpp_deed1_now();
    if (!named && !by_param && !deed1 && (scope < 2 || scope > PILOT_SLOTS)) {
        return 0;
    }
    const int script = mpp_notices_on ? mpp_notice_script(cue) : 0;
    if (!script) {
        return named && mpp_groups_on ? mpp_group_slot(cue, id) : 0u;
    }
    if (script == MPP_NOTICE_CAMERA) {
        return mpp_camera_slot(named ? id : 0);
    }
    unsigned k = named ? mpp_slot_by_id(id) : 0u;
    if (k == 1 && pvehk_forward_slot >= 2 && pstk_scope_slot == pvehk_forward_slot) {
        k = pvehk_forward_slot;
        InterlockedIncrement64(&mpp_notice_forwarded);
    }
    /* An attack by a player's ship (event_player_owned_attacked_object) names it as its parameter. */
    if (!k && by_param && (k = mpp_slot_by_id(param)) != 0) {
        const uint32_t event = mpp_event_of(cue);
        if (k != (scope >= 2 && scope <= PILOT_SLOTS ? scope : 1u) &&
            (event == X4_MD_EVENT_OBJECT_ATTACKED || mpp_other_side(event))) {
            k = 0;
            InterlockedIncrement64(&mpp_notice_other);
        } else {
            InterlockedIncrement64(&mpp_notice_param);
        }
    }
    if (!k && scope >= 2 && scope <= PILOT_SLOTS) {
        k = scope;
        InterlockedIncrement64(&mpp_notice_scoped);
    }
    if (!k && deed1) {
        k = 1;
        InterlockedIncrement64(&mpp_notice_deeds1);
    }
    return k;
}
static mpp_notice_rec mpp_notice_rows[MPP_NOTICE_ROWS];
static unsigned mpp_notice_rows_written, mpp_notice_rows_read;
static void mpp_notice_row(const unsigned char *cue, unsigned k) {
    const unsigned at = mpp_notice_rows_written++ % MPP_NOTICE_ROWS;
    uint32_t keyword = 0;
    if (!cue || !sample_read(cue + 0x18, &keyword, 4)) {
        keyword = 0;
    }
    mpp_notice_rows[at].tick = stats.issued;
    mpp_notice_rows[at].slot = k;
    mpp_notice_rows[at].scope = pstk_scope_slot;
    mpp_notice_rows[at].keyword = keyword;
    snprintf(mpp_notice_rows[at].cue, sizeof(mpp_notice_rows[at].cue), "%s",
             script_rng_current ? script_rng_current->id.name : "-");
}
static int mpp_notice_rows_text(char *out, size_t capacity) {
    size_t n = 0;
    out[0] = 0;
    if (mpp_notice_rows_written - mpp_notice_rows_read > MPP_NOTICE_ROWS) {
        mpp_notice_rows_read = mpp_notice_rows_written - MPP_NOTICE_ROWS;
    }
    while (mpp_notice_rows_read != mpp_notice_rows_written && n + 160 < capacity) {
        const unsigned at = mpp_notice_rows_read++ % MPP_NOTICE_ROWS;
        status_row row = status_begin(out + n, capacity - n);
        status_word(&row, "MPP_NOTICE");
        status_u64(&row, "tick", mpp_notice_rows[at].tick);
        status_uint(&row, "slot", mpp_notice_rows[at].slot);
        status_uint(&row, "scope", mpp_notice_rows[at].scope);
        status_hex(&row, "keyword", mpp_notice_rows[at].keyword);
        status_key(&row, "cue");
        status_append_text(&row, mpp_notice_rows[at].cue[0] ? mpp_notice_rows[at].cue : "-");
        status_append_text(&row, "\n");
        if (!status_fits(&row)) {
            break;
        }
        n += (size_t)status_length(&row);
    }
    return (int)n;
}
static void mpp_notice_enter(unsigned k) {
    if (!mpp_notice_depth++) {
        mpp_notice_open = k;
    }
    InterlockedIncrement64(&mpp_notice_frames);
}
static void mpp_notice_leave(void) {
    if (mpp_notice_depth && !--mpp_notice_depth) {
        mpp_notice_open = 0;
    }
}
