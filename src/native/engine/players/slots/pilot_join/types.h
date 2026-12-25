/* Pilot join, part: the types and tables that tests and neighbours use (session/join/join_pctl.h reads the
 * controller word table). */

/* A slot's player and seat as pilot_players lists them (the joiner's parse, players.h). */
#define PJOIN_IDS_MAX 32u
typedef struct {
    unsigned n, listed;
    uint32_t range[PJOIN_STEPS][2]; /* which of ids each step took: the first, and the one behind the last */
    uint64_t ids[PJOIN_IDS_MAX], created[PJOIN_IDS_MAX];
    uint32_t tick[PJOIN_IDS_MAX];
} pjoin_slot_rx;

/* PKAT counters are shared with the attention writer in join_world. */
static int pjoin_pk_attn_on = 1;
static uint64_t pjoin_pk_attn_count[3]; /* written, equal, missing */

/* P_k's offer discovery memory (player + OFD_MEMORY, embedded RB-tree + inline pool, size 0x1320):
 *   +0x00 vtable (+0x08 Add(memory, offer_id, duration) -> inserted without MD event, +0x30 Has)
 *   +0x10 tree sentinel (+0x00 self == tree, +0x08 root, +0x20 leftmost, +0x28 count)
 *   node (0x30 bytes): +0x00 parent, +0x08 left, +0x10 right, +0x20 offer_id, +0x28 double expiry_time */
#define PJOIN_OFD_MEMORY 0x890a0u
#define PJOIN_OFD_MEMORY_ADD 0x08u
#define PJOIN_OFD_TREE 0x10u
#define PJOIN_OFD_TREE_ROOT 0x08u
#define PJOIN_OFD_TREE_LEFTMOST 0x20u
#define PJOIN_OFD_TREE_COUNT 0x28u
#define PJOIN_OFD_NODE_PARENT 0x00u
#define PJOIN_OFD_NODE_LEFT 0x08u
#define PJOIN_OFD_NODE_RIGHT 0x10u
#define PJOIN_OFD_NODE_ID 0x20u
#define PJOIN_OFD_NODE_EXPIRY 0x28u
#define PJOIN_OFD_MAX 512u
typedef unsigned char (*pjoin_ofd_add_fn)(void *memory, uint64_t id, double duration);
typedef struct {
    uint64_t id, expiry_bits;
} pjoin_ofd_entry;

/* The slots' PlayerControllers' own values that a load recreates from <movement class="player"> without them;
 * which words and why: docs/native/history/pilot_join.md. Values only, slot 1's (X4's own controller) and
 * each seated slot k's, written at the resume once the controllers exist. Not the listener ID, the counters,
 * the indices nor the container +0x2b0..+0x318. */
static const unsigned short pjoin_pctl_offsets[] = {
        0x58,  0x60,  0x68,  0x70,  0x78,  0x80,  0x88,  0x90,  0x98,  0xa0,  0xa8,  0xb0,  0xb8,
        0xc0,  0xc8,  0xd0,  0xd8,  0xe0,  0xe8,  0xf0,  0x100, 0x108, 0x110, 0x118, 0x120, 0x128,
        0x130, 0x138, 0x140, 0x148, 0x150, 0x158, 0x160, 0x168, 0x170, 0x178, 0x1c0, 0x1c8, 0x220,
        0x228, 0x230, 0x238, 0x240, 0x248, 0x250, 0x258, 0x260, 0x268, 0x270, 0x278, 0x2b8, 0x2f8,
        0x320, 0x328, 0x330, 0x338, 0x340, 0x348, 0x350, 0x358, 0x3a8, 0x3b8, 0x3c0, 0x3e8, 0x3f0,
        0x3f8, 0x400, 0x408, 0x410, 0x418, 0x420, 0x428, 0x430, 0x438, 0x440, 0x448, 0x450, 0x458,
        0x460, 0x468, 0x470, 0x478, 0x480, 0x488, 0x490, 0x498, 0x4a0, 0x4d8, 0x4e0, 0x530, 0x538,
        0x540, 0x548, 0x550, 0x558, 0x560, 0x568, 0x570, 0x578, 0x5c8, 0x5d0, 0x5d8, 0x5e0, 0x5e8,
        0x5f0, 0x5f8, 0x600, 0x608, 0x610, 0x618, 0x6f8, 0x700, 0x708, 0x710};
#define PJOIN_PCTL_WORDS (sizeof(pjoin_pctl_offsets) / sizeof(*pjoin_pctl_offsets))
