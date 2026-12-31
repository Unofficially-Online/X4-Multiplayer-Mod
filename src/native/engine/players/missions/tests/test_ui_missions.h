/* Missions and conversations of slot 1 (players/missions/ui_missions.h) on stand-ins: cue references (resolved, gone, another cue
 * under the ID, not a cue), the capture the UI guard's hook asks for (each export's encoding and answer, slot 2 and a
 * family off left to the refusal, the dialog button read from a stand-in Lua stack), the section rules for both ops, the
 * apply through stand-in exports (gone, mismatch, decode), the prerequisites, the receipt and state rows, and the guard's
 * real hook on an executable region: captured in a local phase, X4's function at the apply and outside the local phases.
 * The image test: the pins, the event numbers and offsets the report reads, and the guard's table holding every entry. */
static __attribute__((aligned(16))) unsigned char test_uimis_cues[3][0x200], test_uimis_definition[3][0x200],
        test_uimis_module[3][0x80];
static unsigned char test_uimis_other[0x200];
static unsigned char *test_uimis_map_token;
static uint64_t test_uimis_calls[8][4];
static unsigned test_uimis_call_count;
/* An MSVC std::string at module+0x18: the name inline (shorter than 16), its size at +16, capacity 15 at +24. */
static void test_uimis_module_name(unsigned i, const char *name) {
    unsigned char *s = test_uimis_module[i] + UIMIS_MODULE_NAME;
    uint64_t size = strlen(name), cap = 15;
    assert(size < 16);
    memset(s, 0, 32);
    memcpy(s, name, size);
    memcpy(s + 16, &size, 8);
    memcpy(s + 24, &cap, 8);
}
static void test_uimis_make_cue(unsigned i, const char *module) {
    unsigned char *cue = test_uimis_cues[i];
    uintptr_t vt = (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT)), def = (uintptr_t)test_uimis_definition[i],
              mod = (uintptr_t)test_uimis_module[i];
    memset(cue, 0, 0x200);
    memcpy(cue, &vt, 8);
    memcpy(cue + UIMIS_CUE_DEFINITION, &def, 8);
    memset(test_uimis_definition[i], 0, 0x200);
    memcpy(test_uimis_definition[i] + UIMIS_DEFINITION_MODULE, &mod, 8);
    test_uimis_module_name(i, module);
}
/* IDs 0x9001..0x9003 are the three cues, 0x9100 an object that is no cue, anything else unknown. */
static void *test_uimis_find(void *map, uint64_t id, unsigned flags) {
    assert(map == test_uimis_map_token);
    if (flags == 4) {
        return NULL; /* the component lookup: cues are no components */
    }
    assert(flags == 0);
    if (id >= 0x9001 && id <= 0x9003) {
        return test_uimis_cues[id - 0x9001];
    }
    if (id == 0x9100) {
        return test_uimis_other;
    }
    return NULL;
}
#define TEST_UIMIS_BRIEFING_CUE 0x9002u
static uint64_t test_uimis_texture_arg(const char *texture) {
    return (uint64_t)(uintptr_t)texture;
}
static const char *test_uimis_texture_name(uint64_t arg) {
    return (const char *)(uintptr_t)arg;
}
static unsigned test_uimis_own_slot = 1;
static unsigned test_uimis_own(void) {
    return test_uimis_own_slot;
}
static unsigned test_uimis_mission_owner_id_9001, test_uimis_mission_owner_id_9002;
static unsigned test_uimis_mission_owner(uint64_t id) {
    return id == 0x9001u                  ? test_uimis_mission_owner_id_9001
           : id == TEST_UIMIS_BRIEFING_CUE ? test_uimis_mission_owner_id_9002
                                           : 0u;
}
static uint64_t test_uimis_export(unsigned k, uint64_t a, uint64_t b, uint64_t c) {
    assert(test_uimis_call_count < 8);
    test_uimis_calls[test_uimis_call_count][0] = k;
    test_uimis_calls[test_uimis_call_count][1] = a;
    test_uimis_calls[test_uimis_call_count][2] = b;
    test_uimis_calls[test_uimis_call_count][3] = c;
    ++test_uimis_call_count;
    if (k == UIMIS_BRIEFING_START) {
        assert(!strcmp(test_uimis_texture_name(b), "x4lan_rt") ||
               !strcmp(test_uimis_texture_name(b), uimis_hidden_texture));
    }
    return k == UIMIS_ACTIVE ? 1 : 0;
}
static uint64_t test_uimis_abort(uint64_t a, uint64_t b, uint64_t c) {
    return test_uimis_export(UIMIS_ABORT, a, b, c);
}
static uint64_t test_uimis_active(uint64_t a, uint64_t b, uint64_t c) {
    return test_uimis_export(UIMIS_ACTIVE, a, b, c);
}
static uint64_t test_uimis_interact(uint64_t a, uint64_t b, uint64_t c) {
    return test_uimis_export(UIMIS_INTERACT, a, b, c);
}
static uint64_t test_uimis_start(uint64_t a, uint64_t b, uint64_t c) {
    return test_uimis_export(UIMIS_BRIEFING_START, a, b, c);
}
static uint64_t test_uimis_stop(uint64_t a, uint64_t b, uint64_t c) {
    return test_uimis_export(UIMIS_BRIEFING_STOP, a, b, c);
}
/* A Lua stack as lua_tonumber answers it: argument 1 only. */
typedef struct {
    double button;
    int none;
} test_uimis_lua_t;
static double test_uimis_number(void *L, int index) {
    const test_uimis_lua_t *s = (const test_uimis_lua_t *)L;
    return index == 1 && !s->none ? s->button : 0.0;
}
/* A mission offer's interaction (x4/md_media/test_offer.h) naming a test cue;
 * X4's handle table answers it for its ID. */
#include "x4/md_media/test_offer.h"
#define TEST_UIMIS_OFFER_ID 24577
static mdv_test_offer_t *test_uimis_offer(void) {
    static mdv_test_offer_t offer;
    return &offer;
}
static void *test_uimis_interaction(int id) {
    return id == TEST_UIMIS_OFFER_ID ? test_uimis_offer()->descriptor : NULL;
}
/* The guard's saved block for a call: r10, r9, r8, rdx, rcx, return address, home space, then the stack arguments. */
static void test_uimis_frame(uint64_t frame[12], uint64_t a, uint64_t b, uint64_t c) {
    memset(frame, 0, 12 * 8);
    frame[4] = a;
    frame[3] = b;
    frame[2] = c;
}
static unsigned test_uimis_queued(unsigned at, unsigned char *op, unsigned char *data) {
    const uirep_event *e = &uirep_queue[(uirep_queue_head + at) % UIREP_QUEUE];
    *op = e->op;
    memcpy(data, e->data, e->length);
    return e->length;
}
uint32_t x4perf_satt_mode_test(uint32_t mode);
static void test_ui_missions(void) {
    /* A mission travels by its ID here, as with sector loading off; the names it has with it on: the Rust tests. */
    const uint32_t saved_loading = x4perf_satt_mode_test(0);
    unsigned char *saved_base = pnat_base, *saved_image = image;
    uirep_fns saved_fn = uirep_fn;
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued, saved_stop = pilot_stop;
    uint64_t saved_start = pstk_capture_start;
    unsigned saved_capture = pstk_capture_slot, saved_families = uirep_families,
             saved_groups = uiguard_groups, saved_mask = pstk_slot_mask;
    int saved_capturing = pstk_capturing, saved_rep = uirep_armed, saved_guard = uiguard_armed;
    unsigned char *region =
            VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(region);
    pnat_base = image = region;
    ui_thread = GetCurrentThreadId();
    test_uirep_reset();
    test_uimis_map_token = region + 0x100;
    {
        void *map = test_uimis_map_token;
        memcpy(region + UIREP_MAP, &map, 8);
    }
    uirep_fn = (uirep_fns){0};
    uirep_fn.find = test_uimis_find;
    test_uimis_make_cue(0, "GM_Find_Object");
    test_uimis_make_cue(1, "X4LAN_UiReplay");
    test_uimis_make_cue(2, "Guidance");
    /* Cue references: the ID and its module's name. */
    {
        unsigned char ref[UIMIS_REF], other[UIMIS_REF];
        uint64_t id = 0;
        assert(uimis_cue(0x9001) == test_uimis_cues[0] && !uimis_cue(0x9100) && !uimis_cue(0x9999) &&
               !uimis_cue(0));
        assert(uimis_put_cue(ref, 0x9001) && ref[0] == 0x01 && ref[1] == 0x90 && !ref[2] && (ref[8] & 1u));
        assert(uimis_resolve(ref, &id) == 1 && id == 0x9001);
        assert(uimis_put_cue(other, TEST_UIMIS_BRIEFING_CUE) &&
               memcmp(ref + 8, other + 8, 4)); /* another ID, another module: another check */
        assert(!uimis_put_cue(other, 0x9100) && !uimis_put_cue(other, 0x9999)); /* no cue: no reference */
        test_uimis_module_name(0, "GM_Patrol");
        assert(uimis_resolve(ref, &id) == -1); /* another cue under the ID: stop */
        test_uimis_module_name(0, "GM_Find_Object");
        assert(uimis_resolve(ref, &id) == 1);
        ref[0] = 0x99;
        assert(!uimis_resolve(ref, &id) && id == 0x9099);
        ref[0] = 0x01; /* gone here */
        {
            uintptr_t zero = 0;
            memcpy(test_uimis_cues[2] + UIMIS_CUE_DEFINITION, &zero, 8);
            assert(!uimis_put_cue(other, 0x9003)); /* unreadable: never guessed */
            test_uimis_make_cue(2, "Guidance");
        }
    }
    /* Arming: the families first, the pins, then the guard with the families' groups. */
    int saved_rid = rid_mode;
    pstk_capturing = 1;
    pstk_capture_start = 10;
    pilot_stop = 1000;
    stats.issued = 100;
    pstk_capture_slot = 1;
    uimis_armed = 0;
    uimis_pins_checked = 1;
    uirep_armed = 1;
    uirep_families = UIREP_FAMILY_EVENTS;
    assert(uimis_ready() && !uimis_arm(test_uimis_number) && !strcmp(uimis_why, "needs_family"));
    uirep_families = UIREP_FAMILY_EVENTS | UIREP_FAMILY_MISSIONS | UIREP_FAMILY_CONVERSATION;
    assert(!uimis_ready() && !strcmp(uimis_why, "ui_missions_not_armed"));
    uiguard_armed = 0;
    assert(!uimis_arm(test_uimis_number) && !strcmp(uimis_why, "ui_missions_need_guard") && !uimis_armed);
    uiguard_armed = 1;
    uiguard_groups = 1u << UIGUARD_G_MISSIONS;
    assert(!uimis_arm(test_uimis_number) && !strcmp(uimis_why, "ui_missions_need_guard_group"));
    uiguard_groups = UIGUARD_ALL_GROUPS;
    uimis_pins_checked = -1;
    assert(!uimis_arm(test_uimis_number) && !strncmp(uimis_why, "pins_ui_missions:", 17));
    uimis_pins_checked = 1;
    assert(uimis_arm(test_uimis_number) && uimis_armed && uimis_ready());
    {
        unsigned claimed = 0;
        for (unsigned i = 0; i < UIGUARD_MAX; i++) {
            claimed += uiguard_claim_by[i] == uimis_claim;
        }
        assert(claimed == 11);
    } /* 6 exports, 4 C functions, the answer to a notification's question */
    /* The pass refuses a missing arming with the replay's stop. */
    {
        int keep = uimis_armed;
        uimis_armed = 0;
        uirep_failed = 0;
        uirep_why = "-";
        uirep_installed = 0;
        rid_mode = RID_SET;
        assert(!uirep_pass(5) && !strcmp(uirep_why, "ui_missions_not_armed"));
        uirep_failed = 0;
        uirep_why = "-";
        uirep_stage_name = "armed";
        uimis_armed = keep;
    }
    uimis_fn[UIMIS_ABORT] = test_uimis_abort;
    uimis_fn[UIMIS_ACTIVE] = test_uimis_active;
    uimis_fn[UIMIS_INTERACT] = test_uimis_interact;
    uimis_fn[UIMIS_BRIEFING_START] = test_uimis_start;
    uimis_fn[UIMIS_BRIEFING_STOP] = test_uimis_stop;
    /* Capture: slot 1's calls become events (nothing runs), in call order. */
    uint64_t frame[12], ret = 7;
    unsigned char op = 0, data[UIREP_EVENT_MAX];
    test_uimis_frame(frame, 0x9001, 0, 0);
    assert(uimis_guard("AbortMission", 0, frame, &ret) == 1 && ret == 0 && uirep_queue_count == 1);
    assert(test_uimis_queued(0, &op, data) == 1 + UIMIS_REF && op == UIREP_OP_MISSION &&
           data[0] == UIMIS_ABORT && data[1] == 0x01 && data[2] == 0x90);
    test_uimis_frame(frame, 0, 0, 0);
    assert(uimis_guard("SetActiveMission", 0, frame, &ret) == 1 &&
           ret == 1); /* none: a zero reference, true */
    assert(test_uimis_queued(1, &op, data) == 1 + UIMIS_REF && data[0] == UIMIS_ACTIVE &&
           !memcmp(data + 1, "\0\0\0\0\0\0\0\0\0\0\0\0", UIMIS_REF));
    test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, test_uimis_texture_arg("x4lan_rt"), 0x101);
    assert(uimis_guard("StartBriefing", 0, frame, &ret) == 1 && ret == 0);
    assert(test_uimis_queued(2, &op, data) == 1 + UIMIS_REF + 2 + 8 && data[0] == UIMIS_BRIEFING_START &&
           data[13] == 1 && data[14] == 8 && !memcmp(data + 15, "x4lan_rt", 8));
    test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, 0x100, 0);
    assert(uimis_guard("StopBriefing", 0, frame, &ret) == 1); /* only the flag's byte counts */
    assert(test_uimis_queued(3, &op, data) == 1 + UIMIS_REF + 1 && data[0] == UIMIS_BRIEFING_STOP &&
           data[13] == 0);
    test_uimis_frame(frame, 0x9001, 0, 0);
    assert(uimis_guard("MissionBriefingInteractButtonClicked", 0, frame, &ret) == 1);
    /* The dialog: the button from the Lua stack, the core codec's encoding of one number; the others take no argument. */
    {
        test_uimis_lua_t L = {3.0, 0};
        test_uimis_frame(frame, (uint64_t)(uintptr_t)&L, 0, 0);
        assert(uimis_guard("SelectDialogOption", 1, frame, &ret) == 1 && ret == 0);
        double three = 3.0;
        assert(test_uimis_queued(5, &op, data) == 11 && op == UIREP_OP_CONVERSATION &&
               data[0] == UIMIS_C_SELECT && data[1] == 1 && data[2] == 3 && !memcmp(data + 3, &three, 8));
        assert(uimis_guard("CancelConversation", 1, frame, &ret) == 1 &&
               test_uimis_queued(6, &op, data) == 2 && data[0] == UIMIS_C_CANCEL && !data[1]);
        L.button = 2.5;
        assert(!uimis_guard("SelectDialogOption", 1, frame, &ret));
        L.button = 300;
        assert(!uimis_guard("SelectDialogOption", 1, frame, &ret));
        L.none = 1;
        L.button = 0;
        assert(uimis_guard("SelectDialogOption", 1, frame, &ret) ==
               1); /* nil reads 0, as the stock function's own read */
        assert(!uimis_guard("StartConversationFromMenu", 1, frame,
                            &ret)); /* component arguments: the Lua core's, else refused */
        assert(!uimis_guard("AddUITriggeredEvent", 1, frame, &ret));
    }
    assert(uirep_queue_count == 8);
    /* A mission offer's interaction (the target monitor's click on an offer) travels as its cue's reference
     * with the monitor's offers on; off, or for another interaction (no question), the guard refuses. */
    {
        const mdv_interaction_fn keep = mdv_fn.interaction;
        const int keep_on = uimis_offer_monitor;
        const LONG64 talks = uimis_offer_talks;
        const uint64_t cue = TEST_UIMIS_BRIEFING_CUE - 1u;
        unsigned char reference[UIMIS_REF];
        test_uimis_lua_t L = {(double)TEST_UIMIS_OFFER_ID, 0};
        mdv_test_offer(test_uimis_offer(), TEST_UIMIS_OFFER_ID, cue);
        mdv_fn.interaction = test_uimis_interaction;
        test_uimis_frame(frame, (uint64_t)(uintptr_t)&L, 0, 0);
        uimis_offer_monitor = 0;
        assert(!uimis_guard("RaisePlayerInteractionEvent", 1, frame, &ret) && uirep_queue_count == 8);
        uimis_offer_monitor = 1;
        assert(uimis_guard("RaisePlayerInteractionEvent", 1, frame, &ret) == 1 && ret == 0 &&
               uirep_queue_count == 9 && uimis_offer_talks == talks + 1);
        assert(uimis_put_cue(reference, cue) && test_uimis_queued(8, &op, data) == 1 + UIMIS_REF &&
               op == UIREP_OP_CONVERSATION && data[0] == UIMIS_C_OFFER &&
               !memcmp(data + 1, reference, UIMIS_REF));
        L.button = (double)(TEST_UIMIS_OFFER_ID + 1); /* no offer's, no question's */
        assert(!uimis_guard("RaisePlayerInteractionEvent", 1, frame, &ret) && uirep_queue_count == 9);
        L.button = (double)TEST_UIMIS_OFFER_ID;
        mdv_test_offer_component(test_uimis_offer(), 1); /* an actor's interaction, no offer's */
        assert(!uimis_guard("RaisePlayerInteractionEvent", 1, frame, &ret) && uirep_queue_count == 9);
        mdv_test_offer_component(test_uimis_offer(), 0);
        mdv_test_offer_cue(test_uimis_offer(), 0x9100u); /* a cue that cannot travel */
        assert(!uimis_guard("RaisePlayerInteractionEvent", 1, frame, &ret) && uirep_queue_count == 9);
        mdv_fn.interaction = keep;
        uimis_offer_monitor = keep_on;
    }
    /* Not ours: unmapped IDs, a long texture, another slot, a family off, the replay off. Each is the guard's refusal then. */
    {
        unsigned before = uirep_queue_count;
        test_uimis_frame(frame, 0x9100, 0, 0);
        assert(!uimis_guard("AbortMission", 0, frame, &ret) && uimis_unmapped >= 1);
        char too_long[UIMIS_TEXTURE_MAX + 2];
        memset(too_long, 't', UIMIS_TEXTURE_MAX + 1);
        too_long[UIMIS_TEXTURE_MAX + 1] = 0;
        test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, test_uimis_texture_arg(too_long), 0);
        assert(!uimis_guard("StartBriefing", 0, frame, &ret));
        test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, 0, 0);
        assert(!uimis_guard("StartBriefing", 0, frame, &ret));
        test_uimis_frame(frame, 0x9001, 0, 0);
        pstk_capture_slot = 2;
        assert(!uimis_guard("AbortMission", 0, frame, &ret));
        pstk_capture_slot = 1;
        uirep_families = UIREP_FAMILY_CONVERSATION;
        assert(!uimis_guard("AbortMission", 0, frame, &ret));
        uirep_families = UIREP_FAMILY_MISSIONS;
        {
            test_uimis_lua_t L = {1.0, 0};
            uint64_t f2[12];
            test_uimis_frame(f2, (uint64_t)(uintptr_t)&L, 0, 0);
            assert(!uimis_guard("SelectDialogOption", 1, f2, &ret));
        }
        uirep_families = UIREP_FAMILY_EVENTS | UIREP_FAMILY_MISSIONS | UIREP_FAMILY_CONVERSATION;
        uirep_armed = 0;
        assert(!uimis_guard("AbortMission", 0, frame, &ret));
        uirep_armed = 1;
        stats.issued = 5;
        assert(!uimis_guard("AbortMission", 0, frame, &ret));
        stats.issued = 100; /* before the window: the replay's not_live */
        assert(uirep_queue_count == before);
    }
    {
        char text[1024];
        assert(uimis_rows_text(text, sizeof(text)) &&
               !strncmp(text,
                        "100:72:AbortMission:36865,100:72:SetActiveMission:0,100:72:StartBriefing:36866,",
                        79) &&
               strstr(text, "100:73:SelectDialogOption:0,100:73:CancelConversation:0") &&
               !uimis_rows_text(text, sizeof(text)));
    }
    /* The 9.00 menu names a 98-byte render target. Exercise the event budget
     * for slot 1 and with missions per player for slots 2, 3 and 8. */
    {
        static const char path[] = "ui\\x4lan\\presentations\\briefing_test\\"
                                   "x4lan_test_recovered\\a_briefing_widget_texture-rendertarget";
        const unsigned length = (unsigned)sizeof(path) - 1u;
        char text[512];
        assert(length > 48u && length <= UIMIS_TEXTURE_MAX &&
               1u + UIMIS_REF + 2u + UIMIS_TEXTURE_MAX <= UIREP_EVENT_FIT);
        static const unsigned slots[] = {1, 2, 3, 8};
        const int keep_mpp = mpp_armed;
        for (unsigned i = 0; i < 4; i++) {
            const unsigned at = uirep_queue_count;
            pstk_capture_slot = slots[i];
            mpp_armed = slots[i] != 1;
            test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, test_uimis_texture_arg(path), 0);
            assert(uimis_guard("StartBriefing", 0, frame, &ret) == 1 && ret == 0);
            assert(uirep_queue_count == at + 1 &&
                   test_uimis_queued(at, &op, data) == 1 + UIMIS_REF + 2 + length && op == UIREP_OP_MISSION);
            assert(data[0] == UIMIS_BRIEFING_START && data[13] == 0 && data[14] == length &&
                   !memcmp(data + 15, path, length));
            const char *why = "";
            assert(uimis_event_ok(slots[i], UIREP_OP_MISSION, data, 1 + UIMIS_REF + 2 + length, &why));
        }
        pstk_capture_slot = 1;
        mpp_armed = 0;
        {
            const char *why = "";
            unsigned char ev[1 + UIMIS_REF + 2 + UIMIS_TEXTURE_MAX + 1] = {UIMIS_BRIEFING_START};
            ev[14] = UIMIS_TEXTURE_MAX + 1; /* longer: not an event */
            assert(!uimis_event_ok(1, UIREP_OP_MISSION, ev, sizeof(ev), &why));
        }
        mpp_armed = keep_mpp;
        assert(uimis_rows_text(text, sizeof(text)) && strstr(text, "100:72:StartBriefing:36866"));
    }
    /* The section: slot 1, the family, exact lengths. */
    {
        const char *why = "";
        unsigned char abort_event[1 + UIMIS_REF] = {UIMIS_ABORT};
        assert(uimis_event_ok(1, UIREP_OP_MISSION, abort_event, sizeof(abort_event), &why));
        assert(!uimis_event_ok(2, UIREP_OP_MISSION, abort_event, sizeof(abort_event), &why) &&
               !strcmp(why, "ui_missions"));
        assert(!uimis_event_ok(1, UIREP_OP_MISSION, abort_event, sizeof(abort_event) - 1, &why));
        abort_event[0] = UIMIS_KINDS;
        assert(!uimis_event_ok(1, UIREP_OP_MISSION, abort_event, sizeof(abort_event), &why));
        abort_event[0] = 0;
        assert(!uimis_event_ok(1, UIREP_OP_MISSION, abort_event, sizeof(abort_event), &why));
        abort_event[0] = UIMIS_ABORT;
        unsigned char start[1 + UIMIS_REF + 2 + 3] = {UIMIS_BRIEFING_START};
        start[13] = 1;
        start[14] = 3;
        assert(uimis_event_ok(1, UIREP_OP_MISSION, start, sizeof(start), &why) &&
               !uimis_event_ok(1, UIREP_OP_MISSION, start, sizeof(start) - 1, &why));
        start[13] = 2;
        assert(!uimis_event_ok(1, UIREP_OP_MISSION, start, sizeof(start), &why));
        start[13] = 1;
        unsigned char conv[2] = {UIMIS_C_CANCEL, 0};
        assert(uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why) &&
               !uimis_event_ok(2, UIREP_OP_CONVERSATION, conv, 2, &why) && !strcmp(why, "ui_conversation"));
        conv[0] = UIMIS_CONV_KINDS;
        assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why));
        conv[0] = UIMIS_C_CANCEL;
        /* The hire scope's fee (players/missions/ui_missions.h UIMIS_C_HIRE_MONEY): slot 1 only, no other number above the globals. */
        conv[0] = UIMIS_C_HIRE_MONEY;
        assert(uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why) &&
               !uimis_event_ok(2, UIREP_OP_CONVERSATION, conv, 2, &why));
        conv[0] = UIMIS_C_HIRE_MONEY - 1;
        assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why));
        conv[0] = UIMIS_C_HIRE_MONEY + 1;
        assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why));
        conv[0] = UIMIS_C_CANCEL;
        /* The answer to a notification's question (UIMIS_C_ANSWER): slot 1 only, one number in the core's codec; with
         * conversation owners any slot's (the apply takes the conversation for it first). */
        {
            unsigned char answer[11] = {UIMIS_C_ANSWER, 1, 3};
            double seq = 4.0;
            memcpy(answer + 3, &seq, 8);
            assert(uimis_event_ok(1, UIREP_OP_CONVERSATION, answer, 11, &why) &&
                   !uimis_event_ok(2, UIREP_OP_CONVERSATION, answer, 11, &why));
            {
                const int was = cvo_armed;
                cvo_armed = 1;
                assert(uimis_event_ok(2, UIREP_OP_CONVERSATION, answer, 11, &why));
                assert(!uimis_event_ok(2, UIREP_OP_CONVERSATION, answer, 10, &why));
                cvo_armed = was;
            }
            assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, answer, 10, &why));
            answer[2] = 4;
            assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, answer, 11, &why));
            assert(uimis_conv_kind_of("RaisePlayerInteractionEvent") == UIMIS_C_ANSWER &&
                   UIMIS_C_ANSWER > UIMIS_CONV_GLOBALS);
        }
        /* A mission offer's interaction (UIMIS_C_OFFER, the monitor's click): the cue's reference only;
         * slot 1's, any slot's with conversation owners. */
        {
            unsigned char offer[2 + UIMIS_REF] = {UIMIS_C_OFFER};
            assert(UIMIS_C_OFFER > UIMIS_CONV_GLOBALS && UIMIS_C_OFFER != UIMIS_C_ANSWER &&
                   UIMIS_C_OFFER != UIMIS_C_SKIPLINE);
            assert(uimis_event_ok(1, UIREP_OP_CONVERSATION, offer, 1 + UIMIS_REF, &why) &&
                   !uimis_event_ok(2, UIREP_OP_CONVERSATION, offer, 1 + UIMIS_REF, &why) &&
                   !uimis_event_ok(1, UIREP_OP_CONVERSATION, offer, UIMIS_REF, &why) &&
                   !uimis_event_ok(1, UIREP_OP_CONVERSATION, offer, 2 + UIMIS_REF, &why));
            {
                const int was = cvo_armed;
                cvo_armed = 1;
                assert(uimis_event_ok(2, UIREP_OP_CONVERSATION, offer, 1 + UIMIS_REF, &why));
                cvo_armed = was;
            }
            offer[0] = UIMIS_C_OFFER + 1;
            assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, offer, 1 + UIMIS_REF, &why));
        }
        assert(!uimis_event_ok(1, 0x4a, conv, 2, &why) && !strcmp(why, "ui_op"));
        uirep_families = UIREP_FAMILY_CONVERSATION;
        assert(!uimis_event_ok(1, UIREP_OP_MISSION, abort_event, sizeof(abort_event), &why));
        uirep_families = UIREP_FAMILY_MISSIONS;
        assert(!uimis_event_ok(1, UIREP_OP_CONVERSATION, conv, 2, &why));
        uirep_families = UIREP_FAMILY_EVENTS | UIREP_FAMILY_MISSIONS | UIREP_FAMILY_CONVERSATION;
        /* through the replay's own section check (its default branch) */
        uint16_t c16 = 0;
        unsigned char s[UIREP_HEAD + 2 + 1 + UIMIS_REF] = {UIREP_VERSION, 1,          0, 1, UIREP_OP_MISSION,
                                                           1 + UIMIS_REF, UIMIS_ABORT};
        assert(uirep_section_ok(1, s, sizeof(s), &c16, &why) &&
               !uirep_section_ok(2, s, sizeof(s), &c16, &why) && !strcmp(why, "ui_missions"));
    }
    /* The apply: the exports with the arguments, gone and mismatch, every client the same. */
    {
        char what[128];
        unsigned char ev[1 + UIMIS_REF + 2 + 8];
        InterlockedExchange(&uirep_replaying, 1);
        test_uimis_call_count = 0;
        ev[0] = UIMIS_ABORT;
        assert(uimis_put_cue(ev + 1, 0x9001));
        assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 &&
               !strcmp(what, "AbortMission(36865)") && test_uimis_call_count == 1 &&
               test_uimis_calls[0][1] == 0x9001);
        ev[0] = UIMIS_ACTIVE;
        memset(ev + 1, 0, UIMIS_REF);
        assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 &&
               !strcmp(what, "SetActiveMission(0)=1") && test_uimis_calls[1][1] == 0);
        ev[0] = UIMIS_BRIEFING_START;
        assert(uimis_put_cue(ev + 1, TEST_UIMIS_BRIEFING_CUE));
        ev[13] = 1;
        ev[14] = 8;
        memcpy(ev + 15, "x4lan_rt", 8);
        assert(uimis_run(1, ev, sizeof(ev), what, sizeof(what)) == 1 &&
               !strcmp(what, "StartBriefing(36866,x4lan_rt,1)") && test_uimis_calls[2][3] == 1);
        ev[0] = UIMIS_BRIEFING_STOP;
        ev[13] = 0;
        assert(uimis_run(1, ev, 1 + UIMIS_REF + 1, what, sizeof(what)) == 1 &&
               !strcmp(what, "StopBriefing(36866,0)") && test_uimis_calls[3][2] == 0);
        ev[0] = UIMIS_INTERACT;
        assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 &&
               !strcmp(what, "MissionBriefingInteractButtonClicked(36866)"));
        LONG64 gone = uimis_gone;
        ev[0] = UIMIS_ABORT;
        ev[1] = 0x77; /* 0x9077: no cue on this client */
        assert(!uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) && !strcmp(what, "AbortMission:gone") &&
               uimis_gone == gone + 1 && test_uimis_call_count == 5);
        assert(uimis_put_cue(ev + 1, 0x9001));
        test_uimis_module_name(0, "GM_Patrol");
        assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == -1 && !strcmp(what, "ref_mismatch") &&
               test_uimis_call_count == 5);
        test_uimis_module_name(0, "GM_Find_Object");
        assert(uimis_run(2, ev, 1 + UIMIS_REF, what, sizeof(what)) == -1 && !strcmp(what, "decode"));
        assert(uimis_run(1, ev, 1 + UIMIS_REF - 1, what, sizeof(what)) == -1);
        /* Only the opener renders to the menu texture. Check the same event
         * on every client, including clients with a hidden target. */
        ev[0] = UIMIS_BRIEFING_START;
        assert(uimis_put_cue(ev + 1, TEST_UIMIS_BRIEFING_CUE));
        ev[13] = 0;
        ev[14] = 8;
        memcpy(ev + 15, "x4lan_rt", 8);
        {
            assert(!strstr(uimis_hidden_texture, "-rendertarget") &&
                   sizeof(uimis_hidden_texture) - 1u <= UIMIS_TEXTURE_MAX);
#ifndef X4MP_RUST_UI_MISSIONS
            static const unsigned slots[] = {1, 2, 3, 8};
            char out[UIMIS_TEXTURE_MAX + 1];
            for (unsigned i = 0; i < 4; i++) {
                for (unsigned j = 0; j < 4; j++) {
                    assert(uimis_briefing_texture(slots[i], slots[j], ev, out) == out &&
                           !strcmp(out, i == j ? "x4lan_rt" : uimis_hidden_texture));
                }
            }
#endif
            const unsigned calls = test_uimis_call_count;
            test_uimis_own_slot = 2;
            mpp_local_slot_test = test_uimis_own; /* client 2 applies player 1's briefing: hidden there */
            assert(uimis_run(1, ev, sizeof(ev), what, sizeof(what)) == 1 &&
                   test_uimis_call_count == calls + 1 && test_uimis_calls[calls][0] == UIMIS_BRIEFING_START);
            assert(!strcmp(test_uimis_texture_name(test_uimis_calls[calls][2]), uimis_hidden_texture) &&
                   strstr(what, "x4lan\\briefing\\hidden"));
            test_uimis_own_slot = 1; /* client 1, its own: the menu's texture */
            assert(uimis_run(1, ev, sizeof(ev), what, sizeof(what)) == 1 &&
                   !strcmp(test_uimis_texture_name(test_uimis_calls[calls + 1][2]), "x4lan_rt"));
            mpp_local_slot_test = NULL;
            test_uimis_call_count = 0;
        }
        /* Mission ownership checks (issue #36): foreign-owned cues are rejected at both capture (uimis_guard)
         * and apply (uimis_run -> 0 with "<Export>:owner") for AbortMission, SetActiveMission,
         * MissionBriefingInteractButtonClicked, and StartBriefing; SetActiveMission(0), StopBriefing,
         * unowned cues, and own-slot cues remain allowed. */
        {
            const int keep_mpp = mpp_armed;
            unsigned (*const keep_owner_test)(uint64_t) = mpp_mission_owner_test;
            const unsigned keep_capture = pstk_capture_slot;
            mpp_armed = 1;
            mpp_mission_owner_test = test_uimis_mission_owner;
            test_uimis_mission_owner_id_9001 = 2; /* owned by slot 2 */
            test_uimis_mission_owner_id_9002 = 1; /* owned by slot 1 */
            /* Capture (slot 1 trying slot 2's cue 0x9001, and slot 2 trying slot 1's cue 0x9002). */
            {
                const unsigned before_q = uirep_queue_count;
                pstk_capture_slot = 1;
                test_uimis_frame(frame, 0x9001, 0, 0);
                assert(!uimis_guard("AbortMission", 0, frame, &ret));
                assert(!uimis_guard("SetActiveMission", 0, frame, &ret));
                assert(!uimis_guard("MissionBriefingInteractButtonClicked", 0, frame, &ret));
                test_uimis_frame(frame, 0x9001, test_uimis_texture_arg("x4lan_rt"), 0);
                assert(!uimis_guard("StartBriefing", 0, frame, &ret));
                assert(uirep_queue_count == before_q);
                /* A person handed over for slot 2's mission: refused, and not counted as a call that got lost. */
                const int64_t before_u = uimis_unmapped;
                test_uimis_frame(frame, 0x9100, test_uimis_texture_arg("npctemplate_mission_delivery"), 0x9001);
                frame[1] = 77; /* the person's number */
                assert(!uimis_guard("SignalObjectWithNPCSeedAndMissionID", 0, frame, &ret));
                assert(uirep_queue_count == before_q && uimis_unmapped == before_u);
                /* StopBriefing on a foreign cue stays allowed so an open briefing can close cleanly. */
                test_uimis_frame(frame, 0x9001, 0, 0);
                assert(uimis_guard("StopBriefing", 0, frame, &ret) == 1 && uirep_queue_count == before_q + 1);
                /* SetActiveMission(0) and own cue 0x9002 stay allowed for slot 1. */
                test_uimis_frame(frame, 0, 0, 0);
                assert(uimis_guard("SetActiveMission", 0, frame, &ret) == 1 && ret == 1);
                test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, 0, 0);
                assert(uimis_guard("AbortMission", 0, frame, &ret) == 1);
                /* Slot 2: rejected on slot 1's cue 0x9002, allowed on own cue 0x9001 and StopBriefing(0x9002). */
                pstk_capture_slot = 2;
                const unsigned before_s2 = uirep_queue_count;
                test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, 0, 0);
                assert(!uimis_guard("AbortMission", 0, frame, &ret));
                assert(!uimis_guard("SetActiveMission", 0, frame, &ret));
                assert(!uimis_guard("MissionBriefingInteractButtonClicked", 0, frame, &ret));
                test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, test_uimis_texture_arg("x4lan_rt"), 0);
                assert(!uimis_guard("StartBriefing", 0, frame, &ret));
                assert(uirep_queue_count == before_s2);
                test_uimis_frame(frame, TEST_UIMIS_BRIEFING_CUE, 0, 0);
                assert(uimis_guard("StopBriefing", 0, frame, &ret) == 1 && uirep_queue_count == before_s2 + 1);
                test_uimis_frame(frame, 0x9001, 0, 0);
                assert(uimis_guard("SetActiveMission", 0, frame, &ret) == 1 && ret == 1);
                /* Drain the rows added during capture tests so status counts stay predictable. */
                char drain[1024];
                while (uimis_rows_text(drain, sizeof(drain))) {
                }
            }
            /* Apply (uimis_run): foreign cues return 0 with "<Export>:owner" and never invoke X4's export. */
            {
                test_uimis_call_count = 0;
                const LONG64 applied_before = uimis_applied;
                ev[0] = UIMIS_ABORT;
                assert(uimis_put_cue(ev + 1, 0x9001));
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                       !strcmp(what, "AbortMission:owner") && test_uimis_call_count == 0);
                ev[0] = UIMIS_ACTIVE;
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                       !strcmp(what, "SetActiveMission:owner") && test_uimis_call_count == 0);
                ev[0] = UIMIS_INTERACT;
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                       !strcmp(what, "MissionBriefingInteractButtonClicked:owner") &&
                       test_uimis_call_count == 0);
                ev[0] = UIMIS_BRIEFING_START;
                ev[13] = 0;
                ev[14] = 8;
                memcpy(ev + 15, "x4lan_rt", 8);
                assert(uimis_run(1, ev, 1 + UIMIS_REF + 2 + 8, what, sizeof(what)) == 0 &&
                       !strcmp(what, "StartBriefing:owner") && test_uimis_call_count == 0);
                /* Slot 2 attempting slot 1's cue 0x9002 also returns 0 without entering mpp_call_enter. */
                ev[0] = UIMIS_ACTIVE;
                assert(uimis_put_cue(ev + 1, TEST_UIMIS_BRIEFING_CUE));
                assert(uimis_run(2, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                       !strcmp(what, "SetActiveMission:owner") && test_uimis_call_count == 0);
                assert(uimis_applied == applied_before);
                /* A dead player's click runs nowhere and stops nobody, on their own cue too (report of 23 Dec:
                 * the scope's exit failed for the dead player and every client stopped with 164). */
                {
                    const unsigned was_dead = pilot_slots[1].dead;
                    pilot_slots[1].dead = 1;
                    ev[0] = UIMIS_ACTIVE;
                    assert(uimis_put_cue(ev + 1, 0x9001));
                    assert(uimis_run(2, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                           !strcmp(what, "SetActiveMission:dead") && test_uimis_call_count == 0);
                    ev[0] = UIMIS_ABORT;
                    assert(uimis_run(2, ev, 1 + UIMIS_REF, what, sizeof(what)) == 0 &&
                           !strcmp(what, "AbortMission:dead") && test_uimis_call_count == 0);
                    assert(uimis_applied == applied_before);
                    pilot_slots[1].dead = was_dead;
                }
                /* StopBriefing on a foreign cue still applies cleanly (returns 1). */
                ev[0] = UIMIS_BRIEFING_STOP;
                assert(uimis_put_cue(ev + 1, 0x9001));
                ev[13] = 0;
                assert(uimis_run(1, ev, 1 + UIMIS_REF + 1, what, sizeof(what)) == 1 &&
                       !strcmp(what, "StopBriefing(36865,0)") && test_uimis_call_count == 1);
                /* Own cue 0x9002 and unowned cue 0x9003 apply cleanly for slot 1. */
                ev[0] = UIMIS_ACTIVE;
                assert(uimis_put_cue(ev + 1, TEST_UIMIS_BRIEFING_CUE));
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 && test_uimis_call_count == 2);
                assert(uimis_put_cue(ev + 1, 0x9003));
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 && test_uimis_call_count == 3);
                /* SetActiveMission(0) applies cleanly for slot 1. */
                memset(ev + 1, 0, UIMIS_REF);
                assert(uimis_run(1, ev, 1 + UIMIS_REF, what, sizeof(what)) == 1 && test_uimis_call_count == 4);
                test_uimis_call_count = 0;
            }
            pstk_capture_slot = keep_capture;
            mpp_mission_owner_test = keep_owner_test;
            mpp_armed = keep_mpp;
            test_uimis_mission_owner_id_9001 = 0;
            test_uimis_mission_owner_id_9002 = 0;
            /* Restore capture counts expected by the status assertion below. */
            uimis_captured[UIMIS_ABORT] = 1;
            uimis_captured[UIMIS_ACTIVE] = 1;
            uimis_captured[UIMIS_INTERACT] = 1;
            uimis_captured[UIMIS_BRIEFING_START] = 5;
            uimis_captured[UIMIS_BRIEFING_STOP] = 1;
        }
        InterlockedExchange(&uirep_replaying, 0);
    }
    /* Receipt and rows: the offers, the conversation manager; the mission count only in the state row. */
    {
        static __attribute__((aligned(16))) unsigned char missions[0x400], conversations[0x400],
                list[0x5d0 * 3];
        void *m = missions, *c = conversations;
        memcpy(region + UIMIS_MISSION_MANAGER, &m, 8);
        memcpy(region + UIMIS_CONVERSATION_MANAGER, &c, 8);
        uintptr_t b[2] = {(uintptr_t)list, (uintptr_t)list + 2 * UIMIS_OFFER_SIZE};
        memcpy(missions + UIMIS_OFFERS, b, 16);
        b[1] = (uintptr_t)list + 3 * UIMIS_MISSION_SIZE;
        memcpy(missions + UIMIS_MISSIONS, b, 16);
        int state = 4;
        uintptr_t current = 0x1234;
        memcpy(conversations + UIMIS_CONV_STATE, &state, 4);
        memcpy(conversations + UIMIS_CONV_CURRENT, &current, 8);
        char text[256];
        assert(uimis_frame_text(text, sizeof(text)) && !strcmp(text, "UIMIS_1:o2/c4.1"));
        uirep_families = UIREP_FAMILY_MISSIONS;
        assert(uimis_frame_text(text, sizeof(text)) && !strcmp(text, "UIMIS_1:o2"));
        uirep_families = UIREP_FAMILY_CONVERSATION;
        state = 1;
        current = 0;
        memcpy(conversations + UIMIS_CONV_STATE, &state, 4);
        memcpy(conversations + UIMIS_CONV_CURRENT, &current, 8);
        assert(uimis_frame_text(text, sizeof(text)) && !strcmp(text, "UIMIS_1:/c1.0"));
        assert(uimis_state_text(text, sizeof(text)) && !strcmp(text, "missions=3 offers=2 conversation=1.0"));
        /* Finding #6: uimis_raw_offers reads all non-zero offer IDs directly from UIMIS_OFFERS, unfiltered. */
        {
            memset(list, 0, sizeof(list));
            uint64_t id0 = 31, id2 = 44, raw_out[4] = {0};
            memcpy(list, &id0, 8);
            memcpy(list + 2 * UIMIS_OFFER_SIZE, &id2, 8);
            list[2 * UIMIS_OFFER_SIZE + 0x2e0] = 1; /* hidden/flagged entry still enumerated */
            b[0] = (uintptr_t)list;
            b[1] = (uintptr_t)list + 3 * UIMIS_OFFER_SIZE;
            memcpy(missions + UIMIS_OFFERS, b, 16);
            assert(uimis_raw_offers(raw_out, 4) == 2 && raw_out[0] == 31 && raw_out[1] == 44);
            assert(uimis_raw_offers(raw_out, 1) == 1 && raw_out[0] == 31);
            b[0] = 0;
            b[1] = 0;
            memcpy(missions + UIMIS_OFFERS, b, 16);
            assert(uimis_raw_offers(raw_out, 4) == 0);
            b[0] = (uintptr_t)list;
            b[1] = (uintptr_t)list + 2 * UIMIS_OFFER_SIZE;
            memcpy(missions + UIMIS_OFFERS, b, 16);
        }
        b[1] = (uintptr_t)list + 5;
        memcpy(missions + UIMIS_OFFERS, b, 16);
        assert(uimis_state_text(text, sizeof(text)) && strstr(text, "offers=-1")); /* not whole entries */
        {
            uint64_t raw_out[4];
            assert(uimis_raw_offers(raw_out, 4) == -1);
        }
        uirep_families = UIREP_FAMILY_EVENTS | UIREP_FAMILY_MISSIONS | UIREP_FAMILY_CONVERSATION;
        assert(uimis_status(text, sizeof(text)) && strstr(text, "ui_missions=armed") &&
               strstr(text, "families=4800") && strstr(text, "captured=1/1/1/5/1"));
    }
    /* The guard's real hook: an export named AbortMission and a Lua C function named SelectDialogOption on an executable
     * region. In a local phase slot 1's calls are captured (X4's function does not run), at the apply and outside the
     * local phases X4's function runs; slot 2's call is the guard's refusal with its row. */
    {
        const uiguard_entry *saved_tab = uiguard_tab;
        unsigned saved_count = uiguard_count;
        int saved_installed = uiguard_installed;
        static const unsigned char ffi_code[] = {
                0x48, 0x89, 0x5c, 0x24, 0x08,
                0x48, 0x8d, 0x41, 0x01, 0xc3}; /* mov [rsp+8],rbx; lea rax,[rcx+1]; ret */
        static const unsigned char lua_code[] = {
                0x48, 0x89, 0x5c, 0x24, 0x08, 0xb8,
                0x01, 0,    0,    0,    0xc3}; /* mov [rsp+8],rbx; mov eax,1; ret */
        test_uiguard_region = region;
        test_uiguard_entry(0, "AbortMission", 0x2000, ffi_code, sizeof(ffi_code), 5, UIGUARD_RET_ZERO, 0, 0,
                           -1, 0, 0, UIGUARD_G_MISSIONS);
        test_uiguard_entry(1, "SelectDialogOption", 0x2100, lua_code, sizeof(lua_code), 5, UIGUARD_RET_ZERO,
                           0, 0, -1, 0, 0, UIGUARD_G_CONVERSATION);
        test_uiguard_entries[1].kind = UIGUARD_LUA;
        uiguard_tab = test_uiguard_entries;
        uiguard_count = 2;
        uiguard_pins_checked = 0;
        assert(uiguard_pins());
        assert(uimis_claim_entries() && uiguard_claim_by[0] == uimis_claim &&
               uiguard_claim_by[1] == uimis_claim); /* this table's entries */
        uiguard_armed = 0;
        assert(uiguard_arm_using(UIGUARD_ALL_GROUPS));
        uiguard_installed = 0;
        rid_probe_frame = 0;
        uirep_stopped = 0;
        assert(uiguard_pass(100) && uiguard_installed_count() == 2);
        typedef uint64_t (*abort_fn)(uint64_t);
        typedef int (*lua_fn)(void *);
        abort_fn abort_entry = (abort_fn)(void *)(region + 0x2000);
        lua_fn select_entry = (lua_fn)(void *)(region + 0x2100);
        test_uimis_lua_t L = {2.0, 0};
        unsigned queued = uirep_queue_count;
        LONG64 refused = uiguard_refused;
        assert(abort_entry(0x9001) == 0x9002 && select_entry(&L) == 1); /* outside the local phases: X4's */
        uirep_ui_depth = 1;
        assert(abort_entry(0x9001) == 0 && select_entry(&L) == 0 && uirep_queue_count == queued + 2 &&
               uiguard_refused == refused); /* captured */
        assert(abort_entry(0x9100) == 0 &&
               uiguard_refused == refused + 1); /* unmapped: the guard's refusal */
        pstk_capture_slot = 2;
        assert(abort_entry(0x9001) == 0 && select_entry(&L) == 0 && uiguard_refused == refused + 3 &&
               uirep_queue_count == queued + 2);
        pstk_capture_slot = 1;
        InterlockedExchange(&uirep_replaying, 1);
        assert(abort_entry(0x9001) == 0x9002 && select_entry(&L) == 1);
        InterlockedExchange(&uirep_replaying, 0);
        uirep_ui_depth = 0;
        {
            char text[1024];
            assert(uiguard_refusals_text(text, sizeof(text)) &&
                   !strcmp(text, "100:AbortMission:missions:refused:-,100:AbortMission:missions:refused:-,"
                                 "100:SelectDialogOption:conversation:refused:-"));
        }
        uiguard_restore();
        assert(!uiguard_installed && region[0x2000] == 0x48);
        uiguard_unclaim(uimis_claim);
        uiguard_tab = saved_tab;
        uiguard_count = saved_count;
        uiguard_pins_checked = 0;
        uiguard_installed = saved_installed;
        if (uiguard_region) {
            VirtualFree(uiguard_region, 0, MEM_RELEASE);
            uiguard_region = NULL;
        }
        uiguard_passed = uiguard_queries = uiguard_refused = uiguard_ring_lost = 0;
        memset((void *)uiguard_refused_by, 0, sizeof(uiguard_refused_by));
        uiguard_ring_head = uiguard_ring_tail = 0;
        uiguard_stage = "off";
        uiguard_why_text = "-";
    }
    /* Everything off. */
    uimis_armed = 0;
    uimis_pins_checked = 0;
    uimis_why = "-";
    uimis_row_head = uimis_row_tail = 0;
    uimis_lua_number = NULL;
    memset(uimis_fn, 0, sizeof(uimis_fn));
    uimis_applied = uimis_gone = uimis_unmapped = uimis_rows_lost = 0;
    memset((void *)uimis_captured, 0, sizeof(uimis_captured));
    memset((void *)uimis_conv_captured, 0, sizeof(uimis_conv_captured));
    test_uirep_reset();
    VirtualFree(region, 0, MEM_RELEASE);
    pnat_base = saved_base;
    image = saved_image;
    uirep_fn = saved_fn;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    pilot_stop = saved_stop;
    pstk_capture_start = saved_start;
    pstk_capture_slot = saved_capture;
    uirep_families = saved_families;
    uiguard_groups = saved_groups;
    pstk_slot_mask = saved_mask;
    pstk_capturing = saved_capturing;
    uirep_armed = saved_rep;
    uiguard_armed = saved_guard;
    rid_mode = saved_rid;
    x4perf_satt_mode_test(saved_loading);
    printf("UI missions and conversations on stand-ins and the guard's hook verified\n");
}
/* The pinned image: the pins, what each export raises, the offsets read, and the guard's table holding every entry the
 * families capture (in its groups missions and conversation). */
static void test_ui_missions_native_image(const char *path) {
    unsigned char *prior = image, *prior_base = pnat_base;
    image = test_pmath_map(path);
    pnat_base = image;
    uimis_pins_checked = 0;
    assert(uimis_pins());
    /* mov edx,<event>; ... call/jmp MD::Cue_RaiseCueEvent 0x111e370 */
    static const struct {
        unsigned at;
        unsigned short event;
    } raises[] = {{0x175902u, 0x63b},
                  {0x1b4acc + 0u, 0x640},
                  {0x1bbe5du, 0x641},
                  {0x1bcaaeu, 0x642},
                  {0x1122959u, 0x63e}};
    for (unsigned i = 0; i < sizeof(raises) / sizeof(*raises); i++) {
        uint32_t value = 0;
        assert(X4P(raises[i].at)[0] == 0xba);
        memcpy(&value, X4P(raises[i].at) + 1, 4);
        assert(value == raises[i].event);
    }
    /* StartBriefing reaches event_briefing_started through 0x11228d0 (call at 0x1bbe93). */
    {
        int32_t rel = 0;
        assert(X4P(0x1bbe93u)[0] == 0xe8);
        memcpy(&rel, X4P(0x1bbe94u), 4);
        assert(X4REL(0x1bbe98u, rel) == 0x11228d0u);
    }
    /* StartConversationFromMenu: cmp dword [rsi+0x1a0],1 on the manager it loaded from 0x38ee230. */
    {
        static const unsigned char idle[] = {0x83, 0xbe, 0xa0, 0x01, 0x00, 0x00, 0x01};
        assert(!memcmp(X4P(0x276b19u), idle, sizeof(idle)));
        int32_t rel = 0;
        memcpy(&rel, X4P(0x276b04u), 4);
        assert(X4REL(0x276b08u, rel) == UIMIS_CONVERSATION_MANAGER);
    }
    /* The mission manager: 0x3d0 bytes, stored at 0x6cf1658. */
    {
        int32_t rel = 0;
        uint32_t size = 0;
        memcpy(&size, X4P(0x12334c9u), 4);
        assert(size == 0x3d0);
        memcpy(&rel, X4P(0x12334e8u), 4);
        assert(X4REL(0x12334ecu, rel) == UIMIS_MISSION_MANAGER);
    }
    /* Every entry of the families is in the guard's table, in its group. */
    for (unsigned k = 1; k < UIMIS_KINDS; k++) {
        unsigned found = 0;
        for (unsigned i = 0; i < UIGUARD_ENTRIES; i++) {
            if (!strcmp(uiguard_table[i].name, uimis_exports[k].name)) {
                assert(uiguard_table[i].kind == UIGUARD_FFI && uiguard_table[i].group == UIGUARD_G_MISSIONS &&
                       uiguard_table[i].rva == uimis_exports[k].rva);
                found = 1;
            }
        }
        assert(found);
    }
    for (unsigned k = 1; k < UIMIS_CONV_KINDS; k++) {
        unsigned found = 0;
        for (unsigned i = 0; i < UIGUARD_ENTRIES; i++) {
            if (!strcmp(uiguard_table[i].name, uimis_conv_names[k])) {
                assert(uiguard_table[i].kind == UIGUARD_LUA &&
                       uiguard_table[i].group == UIGUARD_G_CONVERSATION);
                found = 1;
            }
        }
        assert(found);
    }
    X4P(0x1bbcb0u + 0x40)[0] ^= 1;
    uimis_pins_checked = 0;
    assert(!uimis_pins() && pin_failed_rva == 0x1bbcb0u);
    X4P(0x1bbcb0u + 0x40)[0] ^= 1;
    uimis_pins_checked = 0;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    printf("UI missions verified on the pinned image: pins, event numbers, manager offsets, guard entries\n");
}
