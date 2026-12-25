/* UI missions, part: what stays C while the module is in Rust: other modules' parts declared here (C code
 * behind this file reads them) and the two name tables (tests read them; the Rust reads them through
 * imports). Included at its old place in ui_missions.h and by rust.h. */

/* ---- Other modules' parts used here (defined behind this file) ---- */

/* Missions per player (players/missions/mission_owners.h): slots 2+ capture and apply in their scope. */
static int mpp_armed;
static int mpp_call_enter(unsigned k);
static int mpp_call_leave(unsigned k);
static unsigned mpp_local_slot(void);
static unsigned mpp_mission_owner(uint64_t id);
static void mpp_course_end(unsigned slot);
static unsigned mpp_a1_enter(int md);
static void mpp_a1_leave(void);

/* No render target suffix, so a remote briefing cannot draw into the local map. */
static const char uimis_hidden_texture[] = "x4lan\\briefing\\hidden";
#ifndef X4MP_RUST_CONVERSATION_OWNER
static int cvo_armed;
#else /* the Rust state as presentation/ui/replay/conversation_owner/rust.h declares it, needed before it */
int *x4cvo_state_cvo_armed(void);
#define cvo_armed (*x4cvo_state_cvo_armed())
#endif
/* presentation/ui/replay/conversation_owner.h: may this slot act on the conversation (its owner). */
static int cvo_may(unsigned slot);

/* ---- Families, ops and wire numbers; X4's managers ---- */

static const struct {
    const char *name;
    unsigned rva;
} uimis_exports[UIMIS_KINDS] = {{"", 0},
                                {"AbortMission", 0x175860u},
                                {"SetActiveMission", 0x1b7010u},
                                {"MissionBriefingInteractButtonClicked", 0x1b49c0u},
                                {"StartBriefing", 0x1bbcb0u},
                                {"StopBriefing", 0x1bc9e0u}};
static const char *const uimis_conv_names[UIMIS_CONV_KINDS] = {"",
                                                               "StartConversationFromMenu",
                                                               "StartSubConversationFromMenu",
                                                               "ProceedFromMenu",
                                                               "ReturnFromMenu",
                                                               "CancelConversation",
                                                               "UnsuspendConversation",
                                                               "SelectDialogOption",
                                                               "SelectBackOption"};
static unsigned mdv_interaction_seq(int id); /* presentation/ui/menus/md_media.h */
static uint64_t mdv_offer_interaction(int id); /* presentation/ui/menus/md_media.h */
