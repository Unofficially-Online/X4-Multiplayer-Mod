/* Tempzone order, part: X4's zone request sites and the slot, the limits, the modes and row kinds, the
 * noted request, the row, the pending and record entries and the job context: what the tests, the Linux
 * gate, the C module and the Rust port share (included first by the umbrella and by the Rust shell). */

/* ---- X4 facts (the Linux gate defines its own before it includes this file) ---- */

#ifndef TZ_OWN_PLATFORM
#define TZ_FIND 0x785db0u /* zone at a position; create=1 makes one at it */
#define TZ_FIND_SIZE 0xa8u
#define TZ_FIND_SHA "b9d725f375b615af29bd9141092116e1347b36a943f8d627800eecccf5638c2d"
#define TZ_FIND_TAIL_SHA "0878324228e636043a243681b32762cd149fbe915d63c018821c9e9a05eb41ed" /* +5.. */
#define TZ_LOOKUP X4_RVA_SECTOR_LOOKUP_ZONE_IN_VIEW /* the sector's zones in the thread's component view */
#define TZ_LOOKUP_SIZE 0x21du
#define TZ_LOOKUP_SHA "ed72468a41619d7e554cc8b4aa3635b4404792b2caa5edc8b9ff719f00d7bc1f"
#define TZ_CREATE 0x7877d0u /* allocate the zone, post AddTempZoneEvent with TLS time */
#define TZ_CREATE_SIZE 0xdeu
#define TZ_CREATE_SHA "9831a1d486a8d043311abe4710da53db5af53f18eaac64de0a71b581d15c7f0f"
#define TZ_ACTIVE 0x69ed50u /* zone active in the thread's view */
#define TZ_ACTIVE_SIZE 0x69u
#define TZ_ACTIVE_SHA "f5655dbf71cf8cd3e6934a4d256dcdc2736f4dce4cfa1fe775c14e0783affd90"
#define TZ_RELEASE X4_RVA_COMPONENT_RELEASE_REF /* release a reference held in *ref */
#define TZ_RELEASE_SIZE 0x3bu
#define TZ_RELEASE_SHA "3feb054a27005972334deb6bf6ed8b88fb1f79be0753a317af894752550e82b7"
#define TZ_PATH_BLOCK 0xe91051u /* Agent_UpdatePathing: slot test, create=1, store, create=0 */
#define TZ_PATH_BLOCK_SIZE 0x1f5u
#define TZ_PATH_BLOCK_SHA "96fe36dee49386666a4cf2f104b1d96eb4d0d9cb1c0d6a6718dd3d30e6e1c2a5"
#define TZ_SWITCH_BLOCK 0xe8905cu /* the zone switch 0xe88160: the same request */
#define TZ_SWITCH_BLOCK_SIZE 0xdfu
#define TZ_SWITCH_BLOCK_SHA "22655f00a041afc1d2b51ded17cf86c5138e56e3f6c0d33a26cb8c60b4b7a8bb"
#define TZ_CLEAR_BLOCK 0xeae860u /* RunPass: clear the slot once its zone is active */
#define TZ_CLEAR_BLOCK_SIZE 0x79u
#define TZ_CLEAR_BLOCK_SHA "ea55ccbcb3c5d4dd8220aa48ab07251f29c3646446179d981d39b29fb246aca3"
#define TZ_FLAG X4_RVA_ZONE_TEMP_PENDING_FLAG
#define TZ_ZONE X4_RVA_ZONE_TEMP_PENDING_ZONE
#define TZ_LOCK X4_RVA_ZONE_TEMP_PENDING_LOCK
/* g_ComponentViewCacheIndex: the published view the jobs read */
#define TZ_VIEW X4_RVA_COMPONENT_VIEW_CACHE_INDEX
#define TZ_VIEW_LATEST X4_RVA_COMPONENT_VIEW_CACHE_LATEST_INDEX
#define TZ_PATH_CREATE 0xe910a6u /* return addresses of the four request calls */
#define TZ_PATH_FIND 0xe91241u
#define TZ_SWITCH_CREATE 0xe890a6u
#define TZ_SWITCH_FIND 0xe89136u
#define TZ_THUNK 3024u
#endif
/* a component's live parent (Component::ConnectTo compares and sets it) */
#define TZ_PARENT X4_OFF_COMPONENT_PARENT
#define TZ_COMPONENT_FLAGS X4_OFF_COMPONENT_FLAGS
#define TZ_DESTROYED 0x20000u /* the flag the stock lookup and active test skip */
#define TZ_CLASS_ZONE X4_ZONE_CLASS_ZONE /* the classes the stock lookup asks of a zone (vtable 0x11e8) */
#define TZ_CLASS_SKIPPED 0x33u
#define TZ_CLASS_SECTOR 0x58u /* AddZone connects a zone to its sector */

/* ---- Constants, modes and row kinds ---- */

#define TZ_CANDIDATES 256u
#define TZ_RING 4096u
#define TZ_DOMAIN 0x58344c545a4f4e45ULL /* "X4LTZONE" */
#define TZ_STOP_REASON 144u
#define TZ_PENDING 1024u
#define TZ_PENDING_TICKS 600u
#define TZ_RECORD_CAP 4096u /* zones in flight: mine1 made 55 cells in one pass */
#define TZ_RECORD_LIMIT (TZ_RECORD_CAP * 3u / 4u)
#define TZ_UNSYNCED_FRAMES 10u
#define TZ_NEAR_LIMIT 1e9f /* m from the sector's middle: a day and more of flight for a person */
#define TZ_NEAR_HEIGHT 6e4f /* m over the middle: clear of the stations there */
enum {
    TZ_OFF,
    TZ_ORDER,
    TZ_OBSERVE
};
/* TEMPZONE_ROW kind=. */
enum {
    TZ_ROW_GRANT = 1,
    TZ_ROW_WAIT,
    TZ_ROW_CREATE,
    TZ_ROW_OTHER,
    TZ_ROW_COVERED
};
enum {
    TZ_ROW_UNSYNCED = TZ_ROW_COVERED + 1,
    TZ_ROW_TIMEOUT
};

/* ---- Types ---- */

typedef int64_t *(*tz_find_fn)(void *, int64_t *, const void *, unsigned char);
typedef void (*tz_release_fn)(int64_t *);
typedef int64_t *(*tz_zone_at_fn)(void *sector, int64_t *out, const void *position);
typedef int64_t *(*tz_create_fn)(void *sector, int64_t *out, const void *transform);
/* A noted request: the sector, its runtime ID, the position's bits, the site. */
typedef struct {
    void *sector;
    uint64_t runtime;
    uint32_t position[4], site;
} tz_candidate_t;
/* A TEMPZONE_ROW; klass WORLD_KEY_NONE + 1: sector is a runtime ID, keyed when printed. */
typedef struct {
    uint64_t tick, sector, zone, set;
    uint32_t position[3], site, n, draws;
    uint8_t kind, thread, klass, active;
} tz_row_t;
/* A zone other code made, not active yet (the pending table). */
typedef struct {
    uint64_t sector, tick;
    uint32_t position[3];
    int64_t zone;
} tz_pending_t;
/* A zone of the record: the sector's runtime ID, the cell centre's bits, the zone. */
typedef struct {
    uint64_t sector;
    uint32_t position[3];
    uint32_t owned; /* 1: a sweep found its sector with an owner while it was here */
    int64_t zone;
} tz_record_t;
/* A thread's TLS game time and random word, kept around a call made in the jobs' context. */
typedef struct {
    unsigned char *tls;
    uint64_t time, word, seed, exit;
} tz_context_t;

/* ---- X4 sites the record and the live grants call (Windows; the Linux gate maps neither) ---- */

#ifndef TZ_OWN_PLATFORM
/* U::Sector::FindZoneAt: the zone holding a position, from the live index */
#define TZ_ZONE_AT X4_RVA_SECTOR_FIND_ZONE_AT
#define TZ_ZONE_AT_SIZE 0x1ebu
#define TZ_ZONE_AT_SHA "53cc4c1a65844791e9e04f9fa0f71514601ed48f308fb97d3053141753de17d6"
#define TZ_CLASS_SLOT 0x11e8u /* IsClass, the class test 0x785b90 calls */
#endif
