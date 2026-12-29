/* Field scan, part: constants, enums and the per-thread context. */

/* ---- X4's random chain and its candidate loop's frame, and our limits ---- */

#define FSC_A 0x5851f42d4c957f2dull
#define FSC_C 0x14057b7ef767814full
/* The frame of 0xee7290 from its rsp at the call (rbp = rsp + 0x100; its entry rsp = rsp + 0x978). */
#define FSC_F_LOCAL 0x50u /* the candidate's own state: the chain state, then one step per draw */
#define FSC_F_COUNTER 0x58u /* dword: the candidate's index */
#define FSC_F_COUNT 0x90u /* dword [rbp-0x70]: the number of candidates */
#define FSC_F_ORIGIN 0x110u /* [rbp+0x10]: the cell's centre x, y, z */
#define FSC_F_COPY 0x178u /* [rbp+0x78]: the chain state's copy (the generation's state after the loop) */
#define FSC_F_CHAIN 0x1a0u /* [rbp+0xa0]: the chain state, loaded for the next candidate */
#define FSC_F_EXT_Z 0x240u /* [rbp+0x140]: half extent of the first draw's axis (z) */
#define FSC_F_ROWS 0x300u /* [rbp+0x200]: the offset, then the rows of x, y, z (0x10 each) */
#define FSC_F_EXT_X 0x370u /* [rbp+0x270]: of the third draw's axis (x) */
#define FSC_F_EXT_Y 0x380u /* [rbp+0x280]: of the second draw's axis (y) */
/* byte [rbp+0x8b0]: the generation's seventh argument (candidates near a point left out) */
#define FSC_F_ARRIVAL 0x9b0u
#define FSC_F_SIZE 0x9b8u
#define FSC_EXACT 6u /* up to this many capsules: every candidate against each; more: the grid */
#define FSC_SHAPES_MAX 16384u /* capsules of one fill (a tube has one per piece of its spline) */
#define FSC_INCLUDED 64u /* including boundaries of one region */
#define FSC_GROUPS 33u /* the region's own shapes, and one group per tube */
#define FSC_GRID_BITS 6u
#define FSC_GRID 64u /* cells per draw: a row of the grid is one 64-bit word */
#define FSC_MARKS 200000u /* rows of the grid marked by boxes for one fill at most; past that: row by row */
#define FSC_FINE_MIN 4096u /* a fill of this many candidates is marked row by row from the start */
#define FSC_CTXS 16u /* one per thread that fills (the region thread, the main thread, ...) */
#define FSC_AUDIT 16u /* a fill's first candidates after its anchor: compared, none skipped */
#define FSC_MIN 64u /* a fill of fewer candidates is left alone */

/* ---- Kinds and records ---- */

/* fsc_mode */
enum {
    FSC_OFF,
    FSC_CHECK,
    FSC_SKIP
};
/* fsc_fault: the first difference */
enum {
    FSC_OK,
    FSC_FAULT_FRAME,
    FSC_FAULT_CHAIN,
    FSC_FAULT_COUNTER,
    FSC_FAULT_VERDICT,
    FSC_FAULT_POSITION,
    FSC_FAULTS
};
typedef float (*fsc_native_fn)(void *region, float *point);
enum {
    FSC_WHY_OTHER,
    FSC_WHY_FIELD,
    FSC_WHY_FULL,
    FSC_WHYS
};
typedef struct {
    /* The capsule in its group's space: a, b - a, |b - a|^2, (radius with its margin)^2, that radius. */
    double a[3], d[3], dd, r2, reach;
    /* Per draw: the u32 values outside which the candidate is certainly outside this capsule. */
    uint32_t lo[3], hi[3];
    unsigned group;
    /* A candidate's (x - a) . d: at draws 0, 0, 0, then per unit of the u32 draws 1, 2, 3 (from the anchor);
     * the least and the greatest of it between the shape's flat ends, each moved out by its margin. */
    double along[4], ends[2];
} fsc_shape_t;
typedef struct {
    /* A position p of the region (X4's argument to the density) in this group's space: m p + b. */
    double m[3][3], b[3];
    double scale, size, extent, eps;
    double col[3][3]; /* the group-space move of one unit of draw 1, 2, 3 */
    double base[3]; /* the group-space position of draws 0, 0, 0 (from the anchor) */
    double w[3][3], wn[3];
    int boxed; /* draw k of a group-space point x is w[k] . (x - base); |w[k]| */
} fsc_group_t;
typedef struct {
    /* The thread this belongs to: only it reads and writes the rest (the status reads its counters). */
    volatile LONG owner;
    unsigned char *body;
    const unsigned char *region, *field;
    uint32_t count;
    unsigned char frame[0x90], origin[16], ext_z[4];
    int have; /* the fill this is of */
    int usable, prefilter, gridded;
    unsigned shapes, groups, room;
    fsc_shape_t *shape;
    fsc_group_t group[FSC_GROUPS];
    uint32_t lo0[FSC_EXACT], hi0[FSC_EXACT];
    double step[3][3], eps; /* the position's move per unit of draw 1, 2, 3; the position's margin */
    /* Many capsules: [draw 1's cell][draw 2's cell] bit draw 3's cell = a capsule may reach it; slab: draw
     * 1's cells with any. */
    uint64_t slab, grid[FSC_GRID][FSC_GRID];
    uint32_t counter;
    uint64_t state; /* the candidate X4 was last seen at, or the one handed back */
    int anchored;
    uint32_t audited;
    /* The anchor (the fill's first rejected candidate): its draws and X4's position for it. */
    double f0[3], point0[3], worst;
    int predicted;
    uint32_t stop;
    /* The scan from the last rejected candidate: where it stopped, the chain state before that one. */
    uint64_t stop_state;
    uint64_t calls, small, idle, rejected, scans, skipped, handed, longest, checked, would_skip, position_ppm,
            grid_checked, grid_would_skip;
    int fine;
    /* This fill's grid was marked row by row; candidates compared on such grids. */
    uint64_t fine_checked, fine_would_skip;
    unsigned why;
    /* Why this fill has no skip; its candidates by that reason, and those of them X4 sent on. */
    uint64_t idle_by[FSC_WHYS], idle_out[FSC_WHYS];
} fsc_ctx_t;
/* fsc_odd: the kind of function that made a fill's class unknown */
enum {
    FSC_ODD_CONTAINS,
    FSC_ODD_SHAPE,
    FSC_ODD_GROUP,
    FSC_ODD_PIECE,
    FSC_ODD_OFFSET,
    FSC_ODD_NEAR,
    FSC_ODDS
};
/* A boundary as fsc_boundary classifies it; a tube's group of capsules is at FSC_TUBE_GROUP. */
#define FSC_TUBE_GROUP 0x70u
enum {
    FSC_B_OTHER,
    FSC_B_SHAPE,
    FSC_B_BOX,
    FSC_B_TUBE
};
/* The fault names of the status row (fsc_fault). */
static const char *const fsc_fault_names[FSC_FAULTS] = {"none",    "frame",   "chain",
                                                        "counter", "verdict", "position"};
/* A counter over every thread's context. */
#define FSC_SUM(member) fsc_sum(__builtin_offsetof(fsc_ctx_t, member), 0)
#define FSC_MAX(member) fsc_sum(__builtin_offsetof(fsc_ctx_t, member), 1)
