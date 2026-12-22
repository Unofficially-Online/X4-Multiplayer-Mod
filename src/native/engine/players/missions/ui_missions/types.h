/* UI missions, part: the module's types and constants (no variable, no function). */

/* ---- Other modules' parts used here (defined behind this file) ---- */

#define UIMIS_OP_MISSION UIREP_OP_MISSION
#define UIMIS_OP_CONVERSATION UIREP_OP_CONVERSATION

/* ---- Families, ops and wire numbers; X4's managers ---- */

#define UIMIS_FAMILIES (UIREP_FAMILY_MISSIONS | UIREP_FAMILY_CONVERSATION)
#define UIMIS_REF 12u
/* The stock briefing widget uses a 98-byte render target name. */
#define UIMIS_TEXTURE_MAX 128u
_Static_assert(1u + UIMIS_REF + 2u + UIMIS_TEXTURE_MAX <= UIREP_EVENT_FIT,
               "a briefing's longest texture must fit a tick");
/* the pointer to X4::GameClient's mission manager */
#define UIMIS_MISSION_MANAGER 0x6cf1658u
#define UIMIS_OFFERS 0x48u /* the offers vector (begin, end); each entry's ID first */
#define UIMIS_OFFER_SIZE 0x350u
#define UIMIS_RAW_OFFERS_MAX 4096u
#define UIMIS_MISSIONS 0x60u /* the missions vector (begin, end); each entry's ID first */
#define UIMIS_MISSION_SIZE 0x5d0u
#define UIMIS_CONVERSATION_MANAGER 0x38ee230u /* the pointer to X4::GameClient's conversation manager */
#define UIMIS_CONV_STATE 0x1a0u
#define UIMIS_CONV_CURRENT 0x80u
#define UIMIS_CUE_DEFINITION 0x160u
#define UIMIS_DEFINITION_MODULE 0x150u
#define UIMIS_MODULE_NAME 0x18u
#define UIMIS_RING 32u
enum {
    UIMIS_ABORT = 1,
    UIMIS_ACTIVE,
    UIMIS_INTERACT,
    UIMIS_BRIEFING_START,
    UIMIS_BRIEFING_STOP,
    UIMIS_KINDS
};
/* The conversation globals in the Lua core's order (native_gate_ui_replay_core.lua K.CONVERSATION): the wire's numbers. */
enum {
    UIMIS_C_START = 1,
    UIMIS_C_SUB,
    UIMIS_C_PROCEED,
    UIMIS_C_RETURN,
    UIMIS_C_CANCEL,
    UIMIS_C_UNSUSPEND,
    UIMIS_C_SELECT,
    UIMIS_C_BACK,
    UIMIS_CONV_KINDS
};
#define UIMIS_CONV_GLOBALS (UIMIS_CONV_KINDS - 1u)
/* Wire numbers beyond the globals.
 * The answer: a fleet ship's question answered (RaisePlayerInteractionEvent), as the notice's sequence.
 * The hire: the NPC's fee, in call order with ProceedFromMenu('g_hire'). It claims no guard entry:
 * the trade family holds TransferPlayerMoneyTo. */
#define UIMIS_C_ANSWER 17u
#define UIMIS_C_SKIPLINE 18u /* dialog handler, no Lua global */
/* A mission offer's interaction raised (the target monitor's click), as the offer cue's reference. */
#define UIMIS_C_OFFER 19u
#define UIMIS_C_HIRE_MONEY 16u
typedef uint64_t (*uimis_call_fn)(uint64_t, uint64_t, uint64_t);
typedef struct {
    uint64_t tick, id;
    unsigned char op, kind;
} uimis_row;

/* ---- Pins and arming ---- */

#define UIMIS_PIN_COUNT (sizeof(uimis_pin_table) / sizeof(*uimis_pin_table))
