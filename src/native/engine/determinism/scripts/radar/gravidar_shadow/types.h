/* Gravidar shadow, part: the sites, the stub page layout, the side table's records and the census record
 * (included first by gravidar_shadow.h, and by rust.h when it is Rust). */

/* The refresh's call of the lookup (worker, id), the bucket lock held. */
#define GSHADOW_READ_SITE X4_RVA_AVOIDANCE_CACHE_REFRESH_UNIT_LOOKUP_SITE
#define GSHADOW_LOOKUP X4_RVA_GRAVIDAR_FIND_UNIT
/* mov dword [rsp+0x20],0x10 opening the create path: rsi node, r13 worker, r14 object */
#define GSHADOW_CREATE_SITE 0x10b2b93u
/* The bytes of the two functions of game code that change an ID's unit (gshadow_registry). */
#define GSHADOW_REGISTER_SIZE 625u
#define GSHADOW_UNREGISTER_SIZE 88u
#define GSHADOW_ACTIVE_VT X4_RVA_ACTIVE_GRAVIDAR_UNIT_VTABLE
#define GSHADOW_ALWAYS_TRUE X4_RVA_STUB_RETURN_TRUE /* the active unit's slot 2 */
#define GSHADOW_PAGE 0x1000u
#define GSHADOW_READ_STUB 0x00u /* jmp [rip]: gshadow_lookup */
/* called from the create site: gshadow_replacing(node's unit, worker, object) */
#define GSHADOW_CREATE_STUB 0x40u
#define GSHADOW_CREATE_STUB_SIZE 39u
#define GSHADOW_ENTRY_STUB 0x80u /* jmp [rip]: gshadow_entry_hook (the lookup's entry, the census) */
#define GSHADOW_TRAMPOLINE 0xa0u /* mov [rsp+8],rbx; jmp [rip]: X4's lookup at +5 */
#define GSHADOW_CODE 0xc0u
#define GSHADOW_CENSUS 64u /* power of two */
#define GSHADOW_VERIFY_EVERY 4u
#define GSHADOW_BUCKETS 16384u
#define GSHADOW_CHUNK (4u << 20)
#define GSHADOW_IDS_MAX (1u << 20) /* contacts of one unit beyond this: refused (a damaged vector) */
typedef void *(*gshadow_lookup_fn)(void *, uint64_t);
typedef struct gshadow_entry {
    struct gshadow_entry *next;
    uint64_t id;
    void *unit; /* a copy: (ID, unit); a pin: (ID, NULL), the unit in pinned */
    void *pinned;
    uint64_t count;
    double time[3];
    volatile LONG written;
    unsigned pad; /* a copy on write took it, or the pass wrote the unit after the close */
    uint64_t ids[];
} gshadow_entry;
typedef struct {
    uint32_t gen, pad;
    gshadow_entry *head;
} gshadow_bucket;
typedef struct gshadow_chunk {
    struct gshadow_chunk *next;
    size_t used, size, pad;
} gshadow_chunk; /* data from +32 */
_Static_assert(sizeof(gshadow_chunk) == 32, "gshadow chunk header");
typedef struct {
    _Alignas(16) unsigned char unit[0xc0];
    int ready;
} gshadow_standin_t;
static const unsigned char gshadow_create_original[8] = {0xc7, 0x44, 0x24, 0x20, 0x10, 0, 0, 0};
/* The lookup's first instruction: mov [rsp+8],rbx. */
static const unsigned char gshadow_entry_head[5] = {0x48, 0x89, 0x5c, 0x24, 0x08};

typedef struct {
    volatile LONG64 key, calls, active;
} gshadow_census_t; /* key: (rva << 3 | thread class) + 1 */
