/* View scenes, part: the types and numbers tests and neighbours use (outside the Rust switch). */

#define VSC_TABLE 15u /* the table's new scenes C, D, E.. */
/* Behind them one per player for the super highways, made only where the PCs share the sectors out (rides.h). */
#define VSC_EXTRA (VSC_TABLE + VIEW_MAX)
static void *volatile vsc_extra[VSC_EXTRA];
/* B and the table's new scenes: one per sector other than view point 1's, and as many again that rest (VSC_GRACE) */
#define VSC_ENTRIES (VSC_TABLE + 1u)
_Static_assert(VSC_ENTRIES >= 2u * (VIEW_MAX - 1u),
               "VSC_TABLE: a scene for every other view point and one more for each that moves away");
#define VSC_GRACE 600u
#define VSC_BODIES 0x10000u
#define VSC_SCENE_A X4_RVA_PHYSICS_SCENE_MAIN
#define VSC_SCENE_B X4_RVA_PHYSICS_SCENE_CUTSCENE
#define VSC_ZONE 0x83fe70u
#define VSC_ZONE_SLOT 0x2b67df8u
#define VSC_HIGHWAY 0x5f9680u
#define VSC_HIGHWAY_SLOT 0x2b0af58u
#define VSC_CTOR 0xba090u
#define VSC_ANCHOR 0xbd410u
#define VSC_STEP X4_RVA_PHYSICS_SCENE_STEP

typedef void *(*vsc_ctor_fn)(void *, void *, uint64_t, uint32_t, uint32_t, uint32_t);
typedef void (*vsc_anchor_fn)(void *, void **, unsigned char);
typedef void (*vsc_step_fn)(void *, double);
typedef void *(*vsc_zone_fn)(void *);
typedef struct {
    char text[16];
    uint64_t size, capacity;
} vsc_name_t; /* std::string, inline */
typedef struct {
    void *scene;
    void *volatile sector;
    void *point;
    uint64_t released;
    void *left; /* the sector it served last, from its release on */
    uint32_t view;
} vsc_entry_t;

/* Rows of X4's answers in a slot's scope (rows.h). */
#define VSC_ASK_ROWS 24u
#define VSC_ASK_FRAMES 12u
typedef struct {
    uint64_t tick, zone, sector, own;
    unsigned scope, home, frames;
    const char *native;
    char cue[56];
    uint32_t rva[VSC_ASK_FRAMES];
} vsc_ask;

/* The walking character (walk.h). */
#define VSC_FPC_OWNER X4_OFF_MOVEMENT_CONTROLLER_OWNER
#define VSC_FPC_MADE 0x81u
#define VSC_FPC_CHARACTER 0x270u
#define VSC_CV_SYSTEM X4_OFF_CHARACTER_VIRTUAL_SYSTEM
#define VSC_CV_INNER X4_OFF_CHARACTER_VIRTUAL_INNER_BODY_ID
#define VSC_SCENE_SYSTEM 0x20u

/* A zone's reference words (anchor.h; the kept C part): its state and its reference count, X4 LONGs. */
#define VSC_ZONE_STATE_WORD(zone) ((volatile LONG *)((zone) + 0x44))
#define VSC_ZONE_COUNT_WORD(zone) ((volatile LONG *)((zone) + 0x40))

/* The ask rows' capture of X4's frames (rows.h; the kept C part): at most VSC_ASK_FRAMES of the first 40
 * frames of the current stack that lie in X4's image, as RVAs into rva[], counted in frames. */
#define VSC_ASK_CAPTURE(rva, frames)                                                       \
    void *at[40];                                                                          \
    const USHORT got = image ? unwind_capture(0, 40, at, NULL) : 0;                        \
    for (unsigned i = 0; i < got && (frames) < VSC_ASK_FRAMES; i++) {                      \
        if ((unsigned char *)at[i] >= image && (unsigned char *)at[i] < X4P(0x1bc0000u)) { \
            (rva)[(frames)++] = (uint32_t)(X4R((uintptr_t)at[i]));                         \
        }                                                                                  \
    }

/* The kept C part both builds see (the Rust imports call it; the C build leaves it unused). */
#include "determinism/attention/view_scenes/c_kept.h"
