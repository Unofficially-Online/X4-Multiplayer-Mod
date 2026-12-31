/* UI guard, part: the module's types and constants; it defines no variable and no function.
 * Included first by ui_guard.h. */

/* ---- Entries: kinds, groups, the entry type ---- */

enum {
    UIGUARD_FFI = 0,
    UIGUARD_LUA = 1
};
enum {
    UIGUARD_G_FLIGHT = 0,
    UIGUARD_G_ORDERS,
    UIGUARD_G_FLEET,
    UIGUARD_G_TRADE,
    UIGUARD_G_FACTION,
    UIGUARD_G_ASSETS,
    UIGUARD_G_BUILD,
    UIGUARD_G_CONFLICT,
    UIGUARD_G_MISSIONS,
    UIGUARD_G_EVENTS,
    UIGUARD_G_CONVERSATION,
    UIGUARD_G_SESSION,
    UIGUARD_G_CHEAT,
    UIGUARD_G_EDITOR,
    UIGUARD_G_MODS,
    UIGUARD_G_READS, /* X4's readers a family claims: never refused */
    UIGUARD_GROUPS
};
#define UIGUARD_ALL_GROUPS ((1u << UIGUARD_GROUPS) - 1u)
enum {
    UIGUARD_RET_ZERO = 0,
    UIGUARD_RET_STRING = 1,
    UIGUARD_RET_STRUCT = 2
};
typedef struct {
    const char *name;
    unsigned rva;
    unsigned char kind, group;
    unsigned short covered;
    unsigned char ret, size, strings;
    signed char checkonly; /* refusal value; the check-only argument, -1 none */
    unsigned char prefix;
    unsigned tail;
    unsigned char bytes[16]; /* the entry's first bytes; a tail jump's target */
    unsigned char rip[2];
    unsigned char jcc_at, jcc_len;
    unsigned jcc_target; /* how the prefix moves */
    unsigned pin;
    const char *sha;
} uiguard_entry;
/* An entry's prefix as the running build has it (x4/builds.h X4EXPECT: a RIP-relative load in it moved). */
#define UIGUARD_BYTES(e) ((const unsigned char *)X4EXPECT((e)->rva, (e)->bytes, (e)->prefix))

/* ---- Sizes: the arrays, our code's region, the rows ---- */

#define UIGUARD_MAX 320u
/* The wait before the session's first step (uiguard_wait): armed by Lua, on from the load's request to the first pass. */
enum {
    UIGUARD_WAIT_OFF = 0,
    UIGUARD_WAIT_ARMED = 1,
    UIGUARD_WAIT_ON = 2,
    UIGUARD_WAIT_OVER = 3
};
#define UIGUARD_STRIDE 0x40u
#define UIGUARD_STUB 0x30u /* in a stride: mov r10d,index; jmp shared */
#define UIGUARD_SHARED 0x100u /* the shared routine at the start of the region */
#define UIGUARD_RING 64u
/* Rows name what a person's events call asked (the Lua C functions AddUITriggeredEvent and SignalObject). */
enum {
    UIGUARD_ARGS_NONE = 0,
    UIGUARD_ARGS_UI_EVENT = 1,
    UIGUARD_ARGS_SIGNAL = 2
};
#define UIGUARD_ARG_TEXT 20u
#define UIGUARD_ARGS_TEXT 96u /* two arguments of UIGUARD_ARG_TEXT, or a claim's refusal (uiguard_detail) */

/* ---- Rows and claims ---- */

/* A refusal waiting for the probe's log (uiguard_ring, entries.h). */
typedef struct {
    uint64_t tick;
    unsigned index;
    unsigned char ui_only;
    char args[UIGUARD_ARGS_TEXT];
} uiguard_refusal;
/* A claim's handler (uiguard_claim, entries.h): 1 = handled, *ret its value. */
typedef int (*uiguard_claim_handler)(unsigned index, const uint64_t *frame, uint64_t *ret);
/* How many UI-only events calls the rows know (uiguard_ui_only, decide.h). */
#define UIGUARD_UI_ONLY (sizeof(uiguard_ui_only) / sizeof(*uiguard_ui_only))
