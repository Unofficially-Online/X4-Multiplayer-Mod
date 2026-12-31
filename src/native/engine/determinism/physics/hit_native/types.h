/* Hit native, part: claims, pinned entries and the shared records. */

#include "determinism/physics/hit_claims.h"

/* ---- X4 sites and pins ---- */

#define HITN_SITE 0xd4fc61u
#define HITN_BLOCK 0xd4fc60u
#define HITN_CAST 0xbc4d0u
#define HITN_NEAREST 0xb54d0u /* the nearest-hit collector takes a hit (through.h) */
#define HITN_UPDATE X4_RVA_BULLET_UPDATE_FLIGHT
#define HITN_ONHIT 0xd50500u
#define HITN_CANCEL 0x99aa90u
#define HITN_DEFAULTS 0xe645b0u
#define HITN_KILL X4_RVA_COMPONENT_KILL
#define HITN_FLUSH X4_RVA_EVENT_SYSTEM_FLUSH_COMMAND_QUEUE /* pinned by session/join/join/pins.h */
#define HITN_FIND X4_RVA_UNIVERSE_ID_MAP_FIND
#define HITN_MAP X4_RVA_UNIVERSE_ID_MAP
#define HITN_BULLET_VTABLE X4_RVA_BULLET_VTABLE
#define HITN_LINEAR_VTABLE X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE
#define HITN_NAV_VTABLE X4_RVA_NAVIGATION_CONTROLLER_VTABLE
#define HITN_PLAYER_VTABLE X4_RVA_PLAYER_CONTROLLER_VTABLE
#define HITN_KILL_SLOT 0x1548u
#define HITN_STOP_REASON 111u
#define HITN_TABLE 131072u        /* projectile identities, open addressing by runtime ID (hitn_lookup) */
#define HITN_PROBES 64u           /* slots a lookup looks at from its home, + hitn_far */
#define HITN_ORDINALS 1024u       /* per-tick shooter ordinals */
#define HITN_EVICT_TICKS 1800u    /* identities older than 30 s are reused first */
#define HITN_PAGE 0x2000u         /* page 0 code (RX), page 1 data (RW) */
#define HITN_RADIUS_MM 1500000    /* claim point bound around the target */
#define HITN_RANGE 2000.0f        /* m: owner evaluation radius around its ship */
#define HITN_DEPTH 16u
static const unsigned char hitn_block_original[16] = {0xc8, 0xe8, 0x6a, 0xc8, 0x36, 0xff, 0xf3, 0x0f,
                                                      0x10, 0x45, 0x40, 0xbf, 0x10, 0x00, 0x00, 0x00};
/* the running build's bytes (x4/builds.h X4EXPECT; the macro names the array inside itself) */
#define hitn_block_original ((const unsigned char *)X4EXPECT(HITN_BLOCK, hitn_block_original, 16))
static const struct {
    unsigned rva, size;
    const char *sha;
} hitn_pins_list[] = {
        {HITN_BLOCK, 0x10u, "eb7b3b1ef0543dcef6643066be82e1f94ba2c25875acfa8a3b1a8f3fd833083c"},
        {HITN_UPDATE, 0x60u,
         "39ae065c42c7708e6dec09326157db9779e943116c83ed68668a854034718794"}, /* prologue; R14 = bullet */
        {HITN_CAST, 0x7cu, "04ec9321fcf84631fd64d5474383f9d77ac235c7388e2708cfab82cda04097c8"},
        {HITN_NEAREST, 0x3au, "90c65cae0ed0f7836e310308ba97c79d33ee4a37ea314cfda088119199cb4a05"},
        {HITN_ONHIT, 0x179u, "69cefeeff88c8704648ce8e254bed3bcf3773c424a3fae596300360517110ad7"},
        {HITN_CANCEL, 0x84u, "395c5fb2eff06c142fc90e48fcc67d4bb26384cfe89886d88280f740d4fedb12"},
        {HITN_DEFAULTS, 0xc0u, "a9e422d6e9752bb78457efaab2b9b40da8a0ddf0132a5c77f6713e27168249dd"},
        {HITN_KILL, 0x87u, "2cae2b261a6065ebbfada548ae7e86f05ff2d82f09857665408d21c99ccc16d3"},
        {HITN_FIND, 0xb8u, "3209f7be0616de6d0ecc20ce3cfd82fd16d0524c09635d86995210598b0a5f36"}};

/* ---- Records and state, shared by the parts ---- */

/* The eleven stack slots a5..a15 of the cast, forwarded verbatim. */
typedef struct {
    uintptr_t a[11];
} hitn_cast_tail;
typedef uintptr_t (*hitn_cast_fn)(void *, void *, const float *, const float *, uintptr_t, uintptr_t,
                                  uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t,
                                  uintptr_t, uintptr_t);
#define HITN_TAIL(t)                                                                                   \
    (t)->a[0], (t)->a[1], (t)->a[2], (t)->a[3], (t)->a[4], (t)->a[5], (t)->a[6], (t)->a[7], (t)->a[8], \
            (t)->a[9], (t)->a[10]
typedef void (*hitn_onhit_fn)(void *, void *, const float *, const float *, double);
typedef void (*hitn_cancel_fn)(void *, unsigned);
typedef void (*hitn_kill_fn)(void *, unsigned, void *, double);
typedef void (*hitn_flush_fn)(void);
typedef unsigned char *(*hitn_defaults_fn)(uintptr_t);
typedef void *(*hitn_find_fn)(void *, uint64_t, unsigned);
typedef struct {
    unsigned char *object;
    uint64_t runtime, key, shooter, tick;
    unsigned ordinal, flags, shooter_slot;
} hitn_projectile;
/* This client's slot ship as the casts of one tick see it (read once per tick). */
typedef struct {
    uint64_t tick;
    int valid, moved;
    unsigned char *own;
    float body[24];
    predict_pose display;
} hitn_owner_view;
enum {
    HITN_KEYED = 1,
    HITN_BEAM = 2,
    HITN_PIERCE = 4,
    HITN_UNMAPPED = 8,
    HITN_CLAIMED = 16,
    HITN_TOUCHED = 64
}; /* CLAIMED: owner-local, never re-claimed; 32: hit_log.h; TOUCHED: kept.h, the same on every client */
typedef struct {
    uint64_t shooter;
    unsigned count;
} hitn_ordinal;
typedef struct {
    hit_claim claim;
    unsigned char *bullet;
    uint64_t observe;
} hitn_candidate;
/* The text of a tick's hits (hitn_resolve): 41 bytes, then at most 47 for each of HIT_STAGED_MAX. Without room the tick
 * would have no receipt and the session would stop. */
#define HITN_RECEIPT_BYTES 20480u
/* Room for a burst: 12 claims leave a tick behind a firing player's own record (HIT_CLAIMS_MAX without one) and
 * a claim waits HIT_WINDOW ticks, so too many end in expired=, not in dropped=. Both must stay 0; queued_max= says
 * how near a game came (docs/native/history/hit_native.md, 24 Dec). */
#define HITN_QUEUE 256u
/* names.h: a hit named by its shot's touch. Lists for longer than a hit's whole wait and way (kept.h). */
#define HITN_NAMES_STEPS 64u
#define HITN_NAMES_STEP 128u /* touches of one ship in one step */
#define HITN_NAMES_PLACE_BITS 7u
#define HITN_NAMES_WORD_BITS 12u
#define HITN_NAMES_NONE 0xffffu
#define HITN_NAMES_VERSION 3u /* of a hits section, beside hit_claims' 1 and 2 */
#define HITN_NAMES_HEAD 4u
#define HITN_NAMES_DOMAIN 0x4e414d45u /* "NAME" */
_Static_assert(HITN_NAMES_STEP == 1u << HITN_NAMES_PLACE_BITS &&
                       HIT_WINDOW < 1u << (HITN_NAMES_WORD_BITS - HITN_NAMES_PLACE_BITS),
               "a touch's age and its place fit their bits");
