/* Research owner, part: the module's types and constants (no variable, no function). */

/* ---- The X4 facts ---- */

#define RSCH_LIBRARY 0x7320u /* the blueprints' vector, then the research's */
#define RSCH_LIBRARY_SIZE 48u
#define RSCH_BLUEPRINTS 0x7320u
#define RSCH_BLUEPRINT_ENTRY 0x40u
#define RSCH_LIST 0x7338u
#define RSCH_ENTRY 0x38u
#define RSCH_ENTRIES_MAX 16384u
#define RSCH_REGION 0x76241du /* the four owner questions and what follows each */
#define RSCH_REGION_SIZE 2700u
#define RSCH_REGION_SHA "feb5eac2726bf2bd3ad79eddd0803f709cf258e166c3810e2464efc96b9c6860"
#define RSCH_CANCEL_REGION 0x763ca9u /* the owner question of a cancelled item and its notice */
#define RSCH_CANCEL_REGION_SIZE 160u
#define RSCH_CANCEL_REGION_SHA "07e4beebbda8f6ef0b874317d52edc523d368c86fb2e4854357782cb1dfb045b"
#define RSCH_ADD 0x154840u /* (player, ware, time x3) */
#define RSCH_ADD_SIZE 105u
#define RSCH_ADD_SHA "95e840fa226e9185718ab74929238ce4730f16f86cd3aa0a200e45448e32cef3"
#define RSCH_HAS 0x7224a0u /* pins the research list's place and its entry size */
#define RSCH_HAS_SIZE 77u
#define RSCH_HAS_SHA "d53a98ef1a96b0fb1e028a4770b56cad382cdf6889b4830c60fd60f5fab2ea5c"
#define RSCH_FIND_BLUEPRINT 0x721c00u /* pins the blueprint list's place and its entry size */
#define RSCH_FIND_BLUEPRINT_SIZE 104u
#define RSCH_FIND_BLUEPRINT_SHA "420e6e51bc90fa8f65a227bcae486604fe824ecf7dfb5517f2952c761ccc9493"
#define RSCH_KNOWS 0x7224f0u /* (player, key): is the item known */
#define RSCH_KNOWS_SIZE 80u
#define RSCH_KNOWS_SHA "2416b1251318405fe1ad4d8fada62c2ddf03f8fa92b3d1bd5a2364fc92fb1caa"
#define RSCH_POST 0x99a3f0u /* EventSource::PostEvent(source, event, time, immediate) */
#define RSCH_POST_SIZE 807u
#define RSCH_POST_SHA "5ca12a5d17041238645af6d6028c718bb3714cc53e9dd6963769d51827087c0d"
#define RSCH_OWNER_VSLOT (0x1620u / 8u)
#define RSCH_STUB 32u
/* What makes a research show (native_gate_research_known): U::Player keeps one known list per library type,
 * {begin, end, capacity} of 16-byte entries, at player + (type + 0x499) * 0x18 (the reader 0x154720; its bytes after
 * its one call are pinned, c_shared.h); 'researchables' is type 33 (X4's name lookup 0x30dbf0, asked at arm). */
#define RSCH_KNOWN_READ 0x154720u
#define RSCH_KNOWN_READ_TAIL 0x1au /* after its call: these bytes are the same in every accepted build */
#define RSCH_KNOWN_READ_TAIL_SIZE 31u
#define RSCH_KNOWN_LOOKUP 0x30dbf0u /* (unused, {text, length}*) -> the library type, 0 for none */
#define RSCH_KNOWN_TYPE 33u /* 'researchables' */
#define RSCH_KNOWN_FIRST 0x499u
#define RSCH_KNOWN_VECTOR 0x18u
#define RSCH_KNOWN_AT ((RSCH_KNOWN_FIRST + RSCH_KNOWN_TYPE) * RSCH_KNOWN_VECTOR) /* 0x7170 */
/* The company's influence and its diplomacy agents (native_gate_diplomacy_company): an int, and a vector {begin, end,
 * capacity} of {agent, the faction it came from}. The gifts a faction is known to like stand between them in a tree whose
 * nodes point at the player's own object: they stay where they are. */
#define RSCH_INFLUENCE_AT 0x8a488u
#define RSCH_INFLUENCE_SIZE 4u
#define RSCH_AGENTS_AT 0x8a788u
#define RSCH_AGENTS_SIZE 0x18u
#define RSCH_INFLUENCE_READ 0x22b2e0u /* GetPlayerInfluence */
#define RSCH_INFLUENCE_READ_TAIL 0x23u /* its last two instructions */
#define RSCH_INFLUENCE_READ_TAIL_SIZE 7u
#define RSCH_AGENTS_READ 0x741d10u /* (player, the caller's vector*): the agents copied out */
#define RSCH_AGENTS_READ_TAIL 0x1cu /* where it takes the vector's end and begin */
#define RSCH_AGENTS_READ_TAIL_SIZE 17u
typedef struct {
    const char *text;
    uint64_t length;
} rsch_name;
typedef uint32_t (*rsch_lookup_fn)(uint64_t, const rsch_name *);
enum {
    RSCH_UNKNOWN = 0,
    RSCH_OWN,
    RSCH_SHARED
};
enum {
    RSCH_USE_POST = 0,
    RSCH_USE_KNOWS,
    RSCH_USE_ADD,
    RSCH_USES
};
#define RSCH_SITES 5u

typedef void (*rsch_add_fn)(void *, void *, double, double, double);
typedef uint64_t (*rsch_post_fn)(void *, void *, double, unsigned char);
typedef uint64_t (*rsch_knows_fn)(void *, void *);

/* The five notice types about a library (the table in c_shared.h). */
#define RSCH_NOTICES 5u

/* Diagnostics only. The event type getter is the one checked with the other library notices. */
#define RSCH_CANCEL_GETTER X4_RVA_PRODUCTION_CANCELLED_EVENT_TYPE_GETTER
#define RSCH_CANCEL_KEEP 4u
#define RSCH_CANCEL_FRAMES 8u
#define RSCH_IMAGE_LIMIT 134217728u
typedef struct {
    uint64_t tick;
    unsigned scope, open, pending;
    unsigned char thread;
    uint32_t frames[RSCH_CANCEL_FRAMES];
} rsch_cancel_rec;
