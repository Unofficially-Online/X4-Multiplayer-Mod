/* Join part: the small traffic ships X4 keeps for use again, ended by every client before T.
 * Included by session/join/join.h only. */

/* A traffic ship that leaves is not destroyed. The handler of U::RemoveTempComponentEvent (U::Ship 0x7cda50) takes a hold on
 * it, puts it into a tree by its macro (0x2f5f190) and takes it off its parent; the next traffic ship of that macro comes out
 * of the tree (0x8bfb40), and one is built only when there is none. A ship in the tree has no parent, so no save has it. A
 * join's quiet window (determinism/physics/mass_traffic.h) switches the traffic off from T-6, which puts the ships near a
 * player into the tree: at a busy station the session had 33 ships more than the joiner in step T+1, and when the traffic
 * began again it took them where the joiner built new ones.
 *
 * With native_gate_join_shape_hold every playing client ends these ships at the boundaries of the window before T, in the
 * order of their runtime IDs (the tree's own order is by address, another one on every client). X4's own way for an object
 * that lost its parent: the last hold is given back (0x3e5680), which marks it dying and posts a KillEvent 'removed'. The
 * tree holds the last reference, so X4's clear (0x91d4f0, as when a universe ends) runs at the first boundary at which every
 * ship in it is dead. As in join/cues.h this thread has the MoveWorker's clock for the while.
 * Crash note JOIN_SPARE at T: the ships ended, how often the tree was cleared; left= ships still in the tree, held= of them
 * those something else holds: both must be 0, else the check of T+1 will not agree. */
#define JOIN_SPARE_TREE 0x2f5f190u    /* X4's tree: its first node +0x20, how many +0x28 */
#define JOIN_SPARE_RELEASE 0x3e5680u  /* (component): a hold less; the last one of a parentless component ends it */
#define JOIN_SPARE_CLEAR 0x91d4f0u    /* (): the tree empty, a reference less for each of its ships */
#define JOIN_SPARE_SHIP 0x28u         /* a node: its ship */
#define JOIN_SPARE_RUNTIME 0x8u       /* U::Component: its runtime ID, its parent, its life, its holds */
#define JOIN_SPARE_PARENT 0x70u
#define JOIN_SPARE_LIFE 0xd3u /* 0 alive, 1 dying, 2 dead */
#define JOIN_SPARE_HOLDS 0xd4u
#define JOIN_SPARE_MAX 4096u /* ships of one walk: a bound of ours; more and none is touched */
typedef struct {
    uint64_t runtime;
    unsigned char *ship;
} join_spare_one;
static join_spare_one join_spare_ships[JOIN_SPARE_MAX];
static uint32_t join_spare_count, join_spare_dead, join_spare_held, join_spare_ended, join_spare_cleared;
static void join_spare_release_native(unsigned char *ship) {
    ((void (*)(void *))(void *)(X4P(JOIN_SPARE_RELEASE)))(ship);
}
static void join_spare_clear_native(void) {
    ((void (*)(void))(void *)(X4P(JOIN_SPARE_CLEAR)))();
}
static void (*join_spare_release)(unsigned char *) = join_spare_release_native; /* tests replace the three */
static void (*join_spare_clear)(void) = join_spare_clear_native;
static const unsigned char *join_spare_tree_test;

static int join_spare_order(const void *a, const void *b) {
    const uint64_t x = ((const join_spare_one *)a)->runtime, y = ((const join_spare_one *)b)->runtime;
    return (x > y) - (x < y);
}
/* The ships in the tree that are alive, by runtime ID, into join_spare_ships; the dead and the held ones counted. 0: the
 * tree could not be read whole. */
static int join_spare_read(void) {
    const unsigned char *const tree = join_spare_tree_test ? join_spare_tree_test : X4P(JOIN_SPARE_TREE);
    unsigned char *node = NULL;
    uint64_t count = 0;
    unsigned alive = 0;
    join_spare_count = join_spare_dead = join_spare_held = 0;
    if (!join_read(tree + 0x28, &count, 8) || (count && !join_read(tree + 0x20, &node, 8))) {
        return 0;
    }
    join_spare_count = count > UINT32_MAX ? UINT32_MAX : (uint32_t)count;
    if (count > JOIN_SPARE_MAX) {
        return 0;
    }
    for (uint64_t i = 0; i < count; i++, node = join_evq_next(node)) {
        unsigned char *ship = NULL, *parent = NULL, life = 0;
        uint64_t runtime = 0;
        int32_t holds = 0;
        if (!node || node == tree || !join_read(node + JOIN_SPARE_SHIP, &ship, 8) || !ship ||
            !join_read(ship + JOIN_SPARE_RUNTIME, &runtime, 8) || !join_read(ship + JOIN_SPARE_PARENT, &parent, 8) ||
            !join_read(ship + JOIN_SPARE_LIFE, &life, 1) || !join_read(ship + JOIN_SPARE_HOLDS, &holds, 4)) {
            return 0;
        }
        if (life == 2) {
            ++join_spare_dead;
        } else if (!life && !parent && holds == 1) {
            join_spare_ships[alive++] = (join_spare_one){runtime, ship};
        } else {
            join_spare_held += !life; /* a dying one waits for its event */
        }
    }
    qsort(join_spare_ships, alive, sizeof(join_spare_ships[0]), join_spare_order);
    return (int)alive + 1;
}
static void join_spare_end(unsigned char *unused) {
    (void)unused;
    const int alive = join_spare_read() - 1;
    for (int i = 0; i < alive; i++) {
        join_spare_release(join_spare_ships[i].ship);
        ++join_spare_ended;
    }
    if (alive >= 0 && join_spare_count && join_spare_dead == join_spare_count) {
        join_spare_clear();
        ++join_spare_cleared;
    }
}
/* The boundary after step `completed`, every playing client; T from SAVE_AT. */
static void join_spare_run(uint64_t completed) {
    const unsigned char *const worker = (const unsigned char *)join_cues_worker;
    char row[200];
    if (!join_shape_hold_on || !join_avdc_at || completed > join_avdc_at || !mt_quiet(completed)) {
        return;
    }
    if (completed < join_avdc_at) {
        if (worker) {
            join_as_worker(worker, join_spare_end, NULL);
        }
        return;
    }
    /* T: a ship ended at the last boundary died in T; one that came into the tree in T is too late. */
    const int whole = join_spare_read();
    if (whole && join_spare_count && join_spare_dead == join_spare_count) {
        join_spare_clear();
        ++join_spare_cleared;
        join_spare_count = 0;
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SPARE tick=%llu ended=%u cleared=%u left=%u held=%u read=%d worker=%d",
                           (unsigned long long)completed, join_spare_ended, join_spare_cleared, join_spare_count,
                           join_spare_held, whole != 0, worker != NULL);
    join_moved_write(row, n, (int)sizeof(row));
    join_spare_ended = join_spare_cleared = 0;
}
