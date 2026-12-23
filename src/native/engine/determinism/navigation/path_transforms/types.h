/* Path transforms, part: the X4 facts, sites, modes, limits and records the C neighbours, the tests and
 * the Rust port share (included first by the umbrella and by the Rust shell). */

/* ---- X4 facts ---- */

#define PTF_HIER 0x3dde10u
#define PTF_HIER_SIZE 0x811u
#define PTF_HIER_SHA "3b757e4ac925248a081c1a675a3491b28a368289fb7434ced473c75dd073d0eb"
#define PTF_FRAME_TRANSFORM X4_RVA_COMPONENT_FRAME_TRANSFORM /* 0x3df3f0: transform + velocity */
#define PTF_GTR X4_RVA_COMPONENT_TRANSFORM_RELATIVE_TO
#define PTF_GTR_SIZE 0x465u
#define PTF_GTR_SHA "6e28847e1ab6eb2e206ec564645b32dee94a0fdd2eefe0884bdedad46da1ad90"
#define PTF_WALK 0xe8a110u
#define PTF_WALK_SIZE 0x383u
#define PTF_WALK_SHA "39ddd07f5a13f364e7931d8795985f638fb050e9e29d4173c7e4a403bfbbfdfa"
#define PTF_MANAGER X4_RVA_PATHING_MANAGER_INSTANCE   /* the PathingManager */
#define PTF_PASS_TIME X4_OFF_PATHING_MANAGER_PASS_TIME /* manager+0x200: the pass's game time (double) */
#define PTF_NAV_VTABLE X4_RVA_NAVIGATION_CONTROLLER_VTABLE
#define PTF_TLS_VIEW X4_OFF_THREAD_STATE_VIEW_SELECTOR
#define PTF_PARENT X4_OFF_COMPONENT_PARENT
#define PTF_CONTROLLER X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER
#define PTF_CLASS_SLOT 0x11e8u /* IsOfClass(int) */
#define PTF_CLASS_OBJECT 0x49 /* the class 0xf231e0 stops at: an object with a controller */
/* the bank index a thread without a view reads */
#define PTF_PUBLISHED_BANK X4_RVA_COMPONENT_VIEW_CACHE_INDEX
#define PTF_PUBLISHED_PARENT 0xe0u /* + bank * 0x80: the published parent */
#define PTF_BANK_INDEX 0x38f4ee4u /* g_PathingStateBufferIndex: the read bank */
typedef void *(*ptf_hier_fn)(void *, float *, void *, uint64_t);
typedef void (*ptf_frame_fn)(void *, float *, float *, void *, uint8_t, uint8_t);
typedef void (*ptf_gtr_fn)(void *, float *, double, void *, unsigned char);
typedef char (*ptf_class_fn)(void *, int);
typedef void (*ptf_walk_fn)(float *, void *, void **, void **);

/* ---- Sites, modes and limits ---- */

#define PTF_DEPTH 32u
#define PTF_SITES 20u
/* 5, 6: the route calculator's two calls (its thread, outside any pass): walked through the pathing walk
 * (read banks for Agent ships, live transforms at the pass time for non-Agent spans and sibling zones) */
#define PTF_SITE_ROUTE 5u
/* 7..19: the steering step's two dock sites, the dock/undock steering behaviours' five sites,
 * BigFightBehaviour / ChaseBehaviour sites, AvoidanceCacheRefresh's three 0x3df3f0 sites (16..18), and
 * TargetPoint::GetTransformInSpace (19: 0xa30e32, called by PathPass & SteeringFlightControlModel);
 * spans of spaces, parts, sibling chains and b==NULL single-link local transforms are diverted through
 * the pathing walk too */
#define PTF_SITE_DOCK 7u
#define PTF_SITE_AVOID 16u
#define PTF_SITE_FORMATION 4u
/* Inline published-parent walk hops replaced with live [comp+0x70] in non-observe modes:
 * 0..3 AvoidanceCacheRefresh (ship walk 0xeafc2b/0xeafc6b, Gravidar neighbor walk 0xeafe12/0xeafe53),
 * 4..6 SplineCalculator::Run (target class-0x23 walk 0xec0ef2, obstacle sector walk 0xec12e2/0xec1322). */
#define PTF_AVOID_WALKS 7u
#define PTF_AVOID_WALK_SIZE 12u
static const struct {
    uint32_t rva;
    unsigned char original[PTF_AVOID_WALK_SIZE];
    unsigned char patched[PTF_AVOID_WALK_SIZE];
} ptf_avoid_walks[PTF_AVOID_WALKS] = {
        {0xeafc2bu,
         {0x48, 0xc1, 0xe7, 0x07, 0x4a, 0x8b, 0xbc, 0x2f, 0xe0, 0x00, 0x00, 0x00},
         {0x49, 0x8b, 0x7d, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xeafc6bu,
         {0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0xbc, 0x38, 0xe0, 0x00, 0x00, 0x00},
         {0x48, 0x8b, 0x7f, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xeafe12u,
         {0x48, 0xc1, 0xe3, 0x07, 0x48, 0x8b, 0x9c, 0x0b, 0xe0, 0x00, 0x00, 0x00},
         {0x48, 0x8b, 0x59, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xeafe53u,
         {0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00},
         {0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xec0ef2u,
         {0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00},
         {0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xec12e2u,
         {0x48, 0xc1, 0xe0, 0x07, 0x4a, 0x8b, 0x9c, 0x28, 0xe0, 0x00, 0x00, 0x00},
         {0x49, 0x8b, 0x5d, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}},
        {0xec1322u,
         {0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00},
         {0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00}}};
#define PTF_RING 4096u
#define PTF_ROWS_PER_TICK 256u
#define PTF_STOP_REASON 180u /* 179 fp redirect */
/* native_gate_path_transforms. */
enum {
    PTF_OFF,
    PTF_SIM,
    PTF_OBSERVE,
    PTF_ALL,
    PTF_ALL_OUTSIDE /* 'all+outside': as 'all', and calls outside a pass at the thread's game time */
};
/* The sixteen calls of the hierarchy transform: five in the pathing code, two in the route calculator's job
 * (the request's component, then each obstacle), two in the Steering step, five in the dock/undock
 * SteeringBehaviours (DockPathBehaviourBase, DockPathBehaviour, UndockPathBehaviour, DockBehaviour), one in
 * BigFightBehaviour (0x3dde10, b=NULL), and one in ChaseBehaviour (0x3df3f0, b=NULL, velocity unused). */
static const struct {
    uint32_t site;
    const char *name;
    uint8_t is_frame;
} ptf_sites[PTF_SITES] = {{0xe8a221u, "walk", 0},
                          {0xe8a416u, "walk_end", 0},
                          {0xe8d5eau, "point_space", 0},
                          {0xe94842u, "agent_space", 0},
                          {0xe9a713u, "formation", 0},
                          {X4_RVA_SPLINE_CALCULATOR_RUN_TRANSFORM_CALL_SITE, "route", 0},
                          {X4_RVA_SPLINE_CALCULATOR_RUN_TRANSFORM_CALL_SITE_2, "route_obstacle", 0},
                          {0xec7cfeu, "dock_point", 0},
                          {0xec7e1bu, "dock_frame", 0},
                          {0xed310bu, "dock_path_base", 0},
                          {0xed37beu, "dock_path", 0},
                          {0xed4149u, "undock_path", 0},
                          {0xed4cd8u, "dock_setup", 0},
                          {0xed5169u, "dock_step", 0},
                          {0xed0e9eu, "big_fight", 0},
                          {0xed6a3cu, "chase", 1},
                          {0xeafa98u, "avoid_fast", 1},
                          {0xeb0193u, "avoid_agent", 1},
                          {0xeb0247u, "avoid_neighbor", 1},
                          {0xa30e32u, "target_point", 0}};
/* Pinned: the calls' argument setup outside the walk (pinned whole), the pass time's store and read
 * (the route calculator's job is pinned whole beside them: x4_fn_spline_calculator_run). */
static const struct {
    uint32_t rva, size;
    const char *sha;
} ptf_pins[15] = {{0xec7cecu, 0x17u, "91dd7f0f0ee28de47dab983b64ffdbafb0085cfd4822d01b0ce5888de99d23c8"},
                  {0xec7e09u, 0x17u, "782801d67c931ef7d5976d0135282bd91004f06f7a8731d9ad607f913b5cf93f"},
                  {0xe8d5dcu, 0x18u, "75692118a89a6db8b99b2dde7b3e44499d4fb01baac1fec01485a98156f982c7"},
                  {0xe94835u, 0x12u, "2334ab86dcfba3ce89d82a2440c24251b4d80934b58ad03e252e19db98235df2"},
                  {0xe9a707u, 0x11u, "a40eb0b04de0975e01a194ad850b2575735d9d111075af12d982af36ceac4c88"},
                  {0xeac058u, 0x37u, "a5c25711b52de8952de8feb587bde3d87496287a827081cec64691712f072d79"},
                  {0xeaed5bu, 0x10u, "179d0a6f39d24ed6350e6308459f7381075a8d99461e62941297eaee8d5a3502"},
                  {0xed30fau, 0x16u, "011e20a4caa7cb9cfdd031e812d29cfe6c3907dc6de887714aa7f6fb7a6ebe24"},
                  {0xed37b1u, 0x12u, "b58d656e721db3d3697d87c2ea6e72ea3f8e4661fe7cc18cb6563d44ae322559"},
                  {0xed4134u, 0x1au, "47de7d182155f720de0f7e3803fa56e0ba7a335a3a755257047bd375c5571319"},
                  {0xed4ccbu, 0x12u, "c49e4fb1cf621526138e7d7744deae22557f361559560019b8db4ef8cd4da184"},
                  {0xed5158u, 0x16u, "7681453b9b9fc42a047c26ae1d25076604091c98df2c6ca5ae5ce68a05f62ded"},
                  {0xed0e90u, 0x13u, "8c166e03a7436473eb96f443300c68d88c6dbbbb6cea79bdce9be8ac83804e8c"},
                  {0xed6a22u, 0x1fu, "a8622de3a65e1ab6fdd6e91fa462363863ebb2dee960b25fe64ea08b47b9b9f0"},
                  {0xa30e24u, 0x13u, "2c9329362f4124f9db638a5b0eaacc33588d3de9ca291286fa1a8d5502a764cb"}};

/* ---- Records ---- */

/* A portable reference: the key of a component or its nearest keyed ancestor, its class, the links walked. */
typedef struct {
    uint64_t key;
    unsigned klass, depth;
} ptf_ref_t;
/* A row of the ring: ready is its index + 1 once written. */
typedef struct {
    volatile LONG64 ready;
    uint64_t tick;
    unsigned site, mode, differs, object;
    ptf_ref_t a, b, obj;
    /* ctrl_vt: the object's controller vtable RVA; in dock and window rows, the thread class. */
    uint32_t ctrl_vt;
    double time;
    float sim[16], native[16];
    /* win: a window row's outcome + 1. dock: 1 a dock row (native[] its inputs), 2 a row naming the ship,
     * 3 a dock gate row. */
    unsigned win;
    ptf_ref_t ship;
    unsigned dock;
} ptf_row_t;
/* What a call did: outcome= in window and dock rows. */
enum {
    PTF_OUT_OUTSIDE,
    PTF_OUT_TRIVIAL,
    PTF_OUT_NAV,
    PTF_OUT_NOT_ANCESTOR,
    PTF_OUT_SPACES,
    PTF_OUT_FAILURE,
    PTF_OUT_OBSERVE,
    PTF_OUT_DIVERTED
};

/* ---- Dock gate rows ---- */

#define PTF_GATES 16384u
#define PTF_GATE_FORGET 600u
/* A ship: its runtime ID, the tick of its last update, its full and cheap updates, the last tuple. */
typedef struct {
    const unsigned char *ship;
    uint64_t id, seen, full, cheap;
    unsigned char tuple[32];
} ptf_gate_t;
