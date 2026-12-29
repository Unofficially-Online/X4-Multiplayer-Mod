/* ---- State and types ---- */

#define UNWIND_ENTRIES 1024u
#define UNWIND_ARENA 0x10000u
#define UNWIND_ARENAS 64u
#define UNWIND_SLOTS 96u          /* unwind code slots of one entry */
#define UNWIND_DEPTH 128u         /* frames a walk follows at most */
/* X4 9.00's exception directory (its .pdata), the build the gate is pinned to */
#define UNWIND_PDATA_RVA 0x6d27000u
#define UNWIND_PDATA_SIZE 0xf1e84u
static uint32_t unwind_pdata_rva = UNWIND_PDATA_RVA,
                unwind_pdata_size = UNWIND_PDATA_SIZE;   /* tests: a synthetic image's */
enum {
    UW_RAX,
    UW_RCX,
    UW_RDX,
    UW_RBX,
    UW_RSP,
    UW_RBP,
    UW_RSI,
    UW_RDI,
    UW_R8,
    UW_R9,
    UW_R10,
    UW_R11,
    UW_R12,
    UW_R13,
    UW_R14,
    UW_R15
};
enum {
    UNWIND_OP_PUSH,
    UNWIND_OP_ALLOC,
    UNWIND_OP_FRAME
};
/* One instruction of a stub's own frame: at = the stub offset just past it. */
typedef struct {
    unsigned char at, op;
    unsigned short value;
} unwind_op_t;
#define UNWIND_PUSH(at, reg) {(unsigned char)(at), UNWIND_OP_PUSH, (unsigned short)(reg)}
#define UNWIND_ALLOC(at, bytes) {(unsigned char)(at), UNWIND_OP_ALLOC, (unsigned short)(bytes)}
/* mov reg,rsp after the pushes (a frame register; offset in 16-byte units: lea reg,[rsp+16*offset]) */
#define UNWIND_FRAME(at, reg, offset) \
    {(unsigned char)(at), UNWIND_OP_FRAME, (unsigned short)((reg) | ((offset) << 4))}
typedef struct {
    RUNTIME_FUNCTION fn; /* first: a walk knows an entry of ours by its address */
    DWORD64 base;
    const char *name;
    const unsigned char *begin;
    unsigned size;
    uint32_t site; /* the image RVA whose frame the stub runs in; 0: the stub is called */
    uint32_t function; /* that frame's function (its first fragment's begin), 0 for a called stub */
    const unsigned char *image; /* the image site and function are in */
    unsigned char *info;
    unsigned info_size;
    volatile LONG64 crossed, odd;
    int added;
} unwind_entry_t;
static unwind_entry_t unwind_entries[UNWIND_ENTRIES];
/* Tests: every entry added, with the ops it was given and whether X4's frame codes are in it.
 * x4/tests/test_unwind.h checks the ops against the stub's bytes and each call's frame against X4's own
 * unwind at the site. */
static void (*unwind_added_hook)(const unwind_entry_t *e, const unwind_op_t *ops, unsigned count, int framed);
static volatile LONG unwind_entry_count;
static SRWLOCK unwind_lock = SRWLOCK_INIT;
typedef struct {
    unsigned char *at;
    unsigned used;
} unwind_arena_t;
static unwind_arena_t unwind_arenas[UNWIND_ARENAS];
static const char *unwind_why = "-";
static volatile LONG64 unwind_captures, unwind_faults, unwind_frameless;
static int read_local(const void *, void *, size_t);
/* The kept unwinds' generation (below, "the walk"): an entry added or dropped starts a new one. */
static volatile LONG unwind_fast_epoch = 1;
/* 0 not looked at, 1 ready, 2 none (no headers: a test's region), 3 being looked at */
static volatile LONG unwind_x4_state;
static const RUNTIME_FUNCTION *unwind_x4_table;
static unsigned unwind_x4_count;
static DWORD64 unwind_x4_base, unwind_x4_span;

/* ---- Kept recipes ---- */

/* A frame's unwind, kept per return address: the frame's size and where each restored register was read, as
 * RtlVirtualUnwind's context pointers report it. Kept only where it is certain: code that stays (X4's image,
 * the gate's module, registered stubs of this generation), the 32 bytes at the address as learned, a frame
 * register as far from rsp as learned, and a result exactly the full unwind's. Everything else takes the full
 * unwind. unwind_fast_mode: 0 off; 1 every 256th walk also done in full and compared; 2 every walk compared.
 * A difference counts (fast_failures), gives the full walk's frames and sets the mode to 0. */
#define UNWIND_FAST_SLOTS 8192u /* a power of two */
#define UNWIND_FAST_PROBES 4u
#define UNWIND_FAST_CODE 32u
#define UNWIND_FAST_REGS 8u
typedef struct {
    volatile LONG seq; /* odd while a writer fills it */
    LONG epoch; /* the stub generation it was learned in */
    uint64_t rip; /* 0: empty */
    int32_t d; /* rsp after = rsp + d; rip after = the word at rsp + d - 8 */
    int32_t guard_delta; /* guard != 0xff: holds while that register - rsp is this */
    int32_t off[UNWIND_FAST_REGS]; /* a restored register's place, from rsp */
    unsigned char mask, guard;
    unwind_entry_t *e; /* a stub of ours: crossed/odd are counted as the full walk counts them */
    volatile LONG64 memo; /* e: (the rip above << 1) | its plausibility, the last one asked */
    unsigned char code[UNWIND_FAST_CODE];
} unwind_fast_t;
static unwind_fast_t unwind_fast[UNWIND_FAST_SLOTS];
static volatile LONG unwind_fast_mode = 1;
static volatile LONG64 unwind_fast_hits, unwind_fast_misses, unwind_fast_learned, unwind_fast_verified,
        unwind_fast_failures;
static const unsigned char unwind_fast_reg[UNWIND_FAST_REGS] = {UW_RBX, UW_RBP, UW_RSI, UW_RDI,
                                                                UW_R12, UW_R13, UW_R14, UW_R15};
static DWORD64 unwind_own_base, unwind_own_span;
static volatile LONG unwind_own_state; /* the gate's own module */

/* The walks' time: processor ticks summed over every capture of every thread (two counter reads a walk),
 * shown in the status row as microseconds (walk_us) by the counter's rate since the first capture. */
static volatile LONG64 unwind_walk_tsc;
static volatile LONG unwind_clock_state;
static uint64_t unwind_clock_tsc0;
static LARGE_INTEGER unwind_clock_qpc0;

/* ---- native_gate_unwind_compare: the old walk beside the new one ---- */

enum {
    UNWIND_TEST_VIEW_UI,
    UNWIND_TEST_ANIML,
    UNWIND_TEST_RID,
    UNWIND_TEST_UI_LUA,
    UNWIND_TESTS
};
static const char *const unwind_test_names[UNWIND_TESTS] = {"view_ui", "animl_cache", "rid_route", "ui_lua"};
static volatile LONG unwind_compare_on;
static volatile LONG64 unwind_compared[UNWIND_TESTS], unwind_differ[UNWIND_TESTS],
        unwind_longer[UNWIND_TESTS];
static volatile LONG unwind_first_tick_set[UNWIND_TESTS];
static uint64_t unwind_first_tick[UNWIND_TESTS];
static uint32_t unwind_first_old[UNWIND_TESTS], unwind_first_new[UNWIND_TESTS];

/* native_gate_unwind_audit: every committed private executable region of the process (the stub pages, the
 * thunk page), its bytes and the entries over it, in rows of 256 bytes. cover has a letter per byte: '.' no
 * entry, '+' an entry not of this module, else the entry's index modulo 36 in base 36. Regions over 1 MB are
 * left out (no stub pages). */
#define UNWIND_AUDIT_REGIONS 512u
#define UNWIND_AUDIT_LARGEST 0x100000u /* larger regions are no stub pages (a JIT's, a test's image copy) */
typedef struct {
    const unsigned char *base;
    size_t size;
    DWORD protect;
} unwind_audit_region_t;
static unwind_audit_region_t unwind_audit_regions[UNWIND_AUDIT_REGIONS];
static unsigned unwind_audit_count;
