/* Player colours, part: X4's three entries (their numbers, heads and pins), this module's near page,
 * the relation answer and LuaJIT's debug record, hud_boxes' two functions. Included first by the umbrella. */

/* ---- X4 code: the three entries, their pins and the page ---- */

#define PCOL_REL4 0xb06640u /* GetRelationStatus4: rcx the answer (RelationDetails2), rdx the component */
#define PCOL_REL4_SIZE 0x70u
#define PCOL_REL4_SHA "c2f7cdff9a5b7a345c481a530e9047c10bc10f485003d76f96d82d9e2e4056ae"
#define PCOL_REL4_HEAD 6u /* push rbp; push rsi; push rdi; push r14 */
static const unsigned char pcol_rel4_head[PCOL_REL4_HEAD] = {0x40, 0x55, 0x56, 0x57, 0x41, 0x56};
#define PCOL_ELAPSED 0x13a28d0u /* the Anark scripts' getElapsedTime (lua_CFunction) */
#define PCOL_ELAPSED_SIZE 0x40u
#define PCOL_ELAPSED_SHA "56f21c5c3f4e83d27cfb26b1c4e2a6b2132b234018ea1e3dc96d251e58a33d89"
#define PCOL_ELAPSED_HEAD 5u /* mov [rsp+8],rbx */
static const unsigned char pcol_elapsed_head[PCOL_ELAPSED_HEAD] = {0x48, 0x89, 0x5c, 0x24, 0x08};
/* lea rdx,[getElapsedTime] ... lea r8,["getElapsedTime"]: its registration */
#define PCOL_ELAPSED_REG 0x13a2e9au
#define PCOL_ELAPSED_NAME_REG 0x13a2eaeu
#define PCOL_MAP 0xdb6770u /* U::UniverseMapBehavior's icon colour (the map, the HUD radar) */
#define PCOL_MAP_HEAD 5u /* push rbx; push rdi; push r13 */
static const unsigned char pcol_map_head[PCOL_MAP_HEAD] = {0x40, 0x53, 0x57, 0x41, 0x55};
#define PCOL_MAP_RELATIONS 0xdb6909u /* its relation colours: palette +0x40..+0x88, to its last ret */
#define PCOL_MAP_RELATIONS_SIZE 0xf4u
#define PCOL_MAP_RELATIONS_SHA "f08094dd13b488a7bcd6c4dbcd8c1dbd298c16080e701558b7379a3dc03f610f"
#define PCOL_PALETTE_FIRST 0x40u
#define PCOL_PALETTE_LAST 0x88u
/* This module's own near page. */
#define PCOL_REL4_STUB 0x00u
#define PCOL_REL4_TRAMPOLINE 0x20u
#define PCOL_ELAPSED_STUB 0x40u
#define PCOL_ELAPSED_TRAMPOLINE 0x60u
#define PCOL_MAP_STUB 0x80u
#define PCOL_MAP_TRAMPOLINE 0xa0u
#define PCOL_PAGE_USED 0xc0u
#define PCOL_MAX 64u /* objects in the set */
#define PCOL_CODES 24u /* 1..12 a player's colour for its own objects, 13..24 its tint for the fleet */
#define PCOL_STATUS_BASE 6 /* the target system's status for code c: 6 + c (config.relationColor[7 + c]) */
#define PCOL_CHUNK_MAX 8192u
#define PCOL_MARKER "X4LAN_PCOLOUR"

/* ---- Types: LuaJIT's debug record, X4's relation answer, the Lua API ---- */

/* LuaJIT's lua_Debug (Lua 5.1's public part, LUA_IDSIZE 60, then LuaJIT's i_ci), with room to spare. */
typedef struct {
    int event;
    const char *name, *namewhat, *what, *source;
    int currentline, nups, linedefined, lastlinedefined;
    char short_src[60];
    int i_ci;
    unsigned char spare[64];
} pcol_debug;
typedef struct {
    int status, value, led;
    unsigned char boosted;
    const char *faction;
} pcol_relation; /* RelationDetails2 */
typedef pcol_relation *(*pcol_rel4_fn)(pcol_relation *out, uint64_t component, const char *connection);
typedef int (*pcol_cfn)(lua_State *L);
typedef uint64_t (*pcol_map_fn)(void *behavior, uint64_t *out, unsigned char *object,
                                const unsigned char *palette);
#define PCOL_LUA_TNUMBER 3
#define PCOL_LUA_TFUNCTION 6
#define PCOL_LUA_TTABLE 5

/* presentation/ui/hud_boxes.h: the target system's Lua for the boxes of every frame */
static void hbox_note(lua_State *L);
static void hbox_restore(void); /* presentation/ui/hud_boxes.h */
