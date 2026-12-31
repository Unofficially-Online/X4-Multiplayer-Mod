/* Mass traffic, part: call sites, pins, configuration constants and pass layout. */

/* ---- X4 sites and pins ---- */

#define MT_TASK X4_RVA_MASS_TRAFFIC_UPDATE_TASK_INSTANCE        /* U::MT::MassTrafficUpdateTask* */
#define MT_REGION_TASK X4_RVA_REGION_MANAGER_INSTANCE /* U::Regions::RegionManager* */
#define MT_LOCK X4_RVA_MASS_TRAFFIC_LOCK        /* g_MassTrafficLock */
#define MT_SEM_START X4_RVA_MOVE_WORKER_SEM_SIM_START   /* g_semSimStart */
#define MT_TRY_SITE 0x834c6eu     /* U::Zone::Move: call [TryEnterCriticalSection] */
#define MT_WAIT_SITE 0xef45eau    /* MoveWorker::Run frame start: call [WaitForSingleObject] */
#define MT_TRY_IAT X4_RVA_IMPORT_TRY_ENTER_CRITICAL_SECTION
#define MT_WAIT_IAT X4_RVA_IMPORT_WAIT_FOR_SINGLE_OBJECT
#define MT_SITES 2u
#define MT_PINS 7u
#define MT_PAGE_SIZE 0x1000u
#define MT_DOMAIN 0x58344c4d41535354ULL        /* "X4LMASST" */
#define MT_REGION_DOMAIN 0x58344c5245475053ULL /* "X4LREGPS" */
#define MT_STOP_REASON 100u
#define MT_STRIDE_MAX 16u
/* The traffic pass and the worker's kick: longer than the relay's patience with a player who stands still (15 s in
 * play), so a slow PC is the relay's question and not ours. One pass with nearly 4,000 draws took 2.9 s on one
 * player's PC and more than the 5 s this was on the other's, whose game stopped. */
#define MT_TIMEOUT_MS 60000u
#define MT_REGION_TIMEOUT_MS 120000u
#define MT_STALL_MS 1000u
#define MT_STALL_FRAMES 6u
#define MT_READY X4_OFF_MASS_TRAFFIC_UPDATE_TASK_READY /* traffic task: pass done, ready for the next kick */
#define MT_TASK_LOCK X4_OFF_MASS_TRAFFIC_UPDATE_TASK_WAKE_LOCK
/* what X4's start of the pass reads (MoveWorker::Run 0xef4777, one of mt_pins) */
#define MT_SUSPENDED 0x18u
#define MT_ENDING 0x1cu
#define MT_GARBAGE 0x20u /* members to delete: a pass although suspended */
#define MT_PARKED 0xa0u  /* the thread waits for its wake event */
#define MT_WAKE 0xa8u
#define MT_REGION_READY X4_OFF_REGION_MANAGER_READY
#define MT_REGION_LOCK 0x118u

/* ---- Records and state, shared by the parts ---- */

enum {
    MT_OFF,
    MT_SYNC,
    MT_OBSERVE
};
static const struct {
    unsigned rva, iat;
} mt_sites[MT_SITES] = {{MT_TRY_SITE, MT_TRY_IAT}, {MT_WAIT_SITE, MT_WAIT_IAT}};
static const struct {
    unsigned rva, size;
    const char *sha;
} mt_pins[MT_PINS] = {
        {0x834c59u, 0x1d0u,
         "c96e35677de50f3d166ce64bd2053c256ada2f13115a0bb5db0f4a06ce6152b7"}, /* Zone::Move traffic part */
        {0xef45deu, 0x17u,
         "3c4f01866599bfb9315b502f298a242a79a97d7a7c7d572146c6ad58f3ab5a26"}, /* MoveWorker frame-start wait */
        {0xef4777u, 0x5du,
         "5fb0b7d0c79256dd31d4b13481a15bf2cdcdd05cd8bef0b26eb87358339e2a8c"}, /* MoveWorker mass traffic kick */
        {0x8c0756u, 0xebu,
         "109b6019fba8b6358e477ced8c563438123c01ebb13db3bd6a6b459a6662e2d2"}, /* traffic Run: ready, park, wake */
        {0x8c0abau, 0xb4u,
         "ccbc04a190bf269c239e665e4801d798b0600c76e00644005dd2bc706e74c528"}, /* traffic Run: per-zone lock and update */
        {0xef47d4u, 0x6au,
         "38dc863d6a3c5aa5c455742b3c47d6cf783ab8bf619076d9ff8637598bd24e5b"}, /* MoveWorker region kick */
        {0xef3133u, 0x152u,
         "0eb22cbcf5ac376de8482a40ffbb211977ccecb4f020acfbcec7022b488a07e4"}}; /* region Run: ready, park, pass */
/* One joined pass: its task object, lock and ready byte, its thread and RNG point. */
typedef struct {
    const char *name;
    const wchar_t *thread;
    unsigned global, lock, ready, timeout_ms;
    uint64_t domain;
    int mode, seeded, sampled, held;
    unsigned char *slot;
    DWORD thread_id;
    uint64_t joins, busy, unknown, absent, wait_us, max_wait_us, total_wait_us, seeds, draws, total_draws,
            draws_unknown, word, seed;
    uint64_t stalls, stall_ms, stall_tick;
    uint32_t stall_rip, stall_stack[MT_STALL_FRAMES];
    unsigned stall_depth;
} mt_pass;
#define MT_WAITER 8u
#define MT_DONE 0x10u
#define MT_APP_FLAGS X4_RVA_APP_STATE_FLAGS
#define MT_TEARDOWN 8u
#define MT_RECORD_WAIT_US 20000u
/* the stores' pass has work (set once, some frames after the world's start) */
#define MT_REGION_WORK X4_OFF_REGION_MANAGER_STORE_PASS_ARMED
#define MT_REGION_REMOVALS X4_OFF_REGION_MANAGER_DELETIONS_PENDING /* regions to take out */
/* counted up and down by the world's load and teardown */
#define MT_REGION_SUSPENDED X4_OFF_REGION_MANAGER_SUSPENDED
#define MT_REGION_PARKED X4_OFF_REGION_MANAGER_PARKED /* the thread waits for its wake event */
#define MT_REGION_WAKE X4_OFF_REGION_MANAGER_WAKE_EVENT
#define MT_QUIT_SITE 0x1226a0au
#define MT_QUIT_SHAPE 0x12269f4u
#define MT_QUIT_SLICE_MS 16u
#define MT_QUIT_NOTE_MS 5000u /* the shutdown's endless wait: one row this often while the MoveWorker lives */
#define MT_QUIT_GIVE_UP_MS 30000u /* the shutdown's endless wait ends X4 itself after this long (row first) */
/* mt_quit_next's acts: wait a slice; the armed save with the world held, then the owed pass; the save's
 * cancel (the world going) and its jobs; the owed pass alone; the long-wait row; the end of X4 */
enum { MT_QUIT_WAIT, MT_QUIT_SAVE_HELD, MT_QUIT_SAVE_GOING, MT_QUIT_PAY, MT_QUIT_NOTE, MT_QUIT_GIVE_UP };
#define MT_QUIET_BEFORE 6u
#define MT_QUIET_AFTER 2u
#define MT_POSE_SITE 0xef4771u
#define MT_SEM_DONE X4_RVA_MOVE_WORKER_SEM_SIM_DONE /* g_semSimDone */
#define MT_RELEASE_IAT X4_RVA_IMPORT_RELEASE_SEMAPHORE /* ReleaseSemaphore */
#define MT_POSE_SLOT (MT_SITES + 1u) /* MT_SITES: the quit site's */
