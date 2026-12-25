/* Join part: the asteroids X4 keeps for later use, gone before a join's save. Included by session/join/join.h only. */

/* An asteroid that leaves its field does not die: X4's field takes it out of its parent, holds it and keeps it in one
 * pool for the whole game, by its macro (0xedc9a0). The next field that needs an asteroid of that macro takes this one
 * out, with its old runtime ID, and makes a new one only when the pool has none (0xedfaf0). No save holds the pool and
 * a load empties it, so after a join the session takes an old asteroid where the joiner makes a new one: the runtime
 * IDs part, long after the join.
 *
 * So every client that plays empties its pool with X4's own call in step T-1, on X4's step thread and after its event
 * queue's flush: the call destroys each asteroid, which takes it out of the lists of that thread's events, and X4 frees
 * its memory and ID a little later, before the save. (On the main thread our event guard would hold the queue back, and
 * the death X4 orders first would meet a destroyed asteroid in step T.) An asteroid that comes into the pool after that
 * is the session's alone: the saver asks for a later step then. */
#define JOIN_POOL_EMPTY 0xeddd00u /* (): X4's emptying, called at its world's end; its first 16 bytes in both builds: */
#define JOIN_POOL_EMPTY_CODE 0x6c894810245c8948ull
#define JOIN_POOL_EMPTY_CODE_8 0x5720247489481824ull
#define JOIN_POOL_FIRST_AT 0x18u /* there: mov rbx, [the tree's first node]; then lea rdi, [the tree] */
#define JOIN_POOL_TREE_AT 0x1fu
#define JOIN_POOL_FIRST 0x20u /* the tree: the root at +8, its first node, its number of nodes */
#define JOIN_POOL_COUNT 0x28u
#define JOIN_POOL_ENDING 8u /* app state flag: X4 takes its world down */
#define JOIN_POOL_ASKS 8u   /* saves declined in a row at most, counted with the route questions' */
static unsigned char *join_pool_test; /* tests: the tree in place of X4's */
static uint64_t join_pool_step_done;

/* X4's tree, found through the two instructions of the call that name it; NULL when they are not as known. */
static unsigned char *join_pool_tree(void) {
    unsigned char *code = (unsigned char *)X4P(JOIN_POOL_EMPTY);
    uint64_t head[2] = {0, 0}, at[2] = {0, 0};
    int32_t first = 0, tree = 0;
    if (join_pool_test) {
        return join_pool_test;
    }
    if (!join_read(code, head, sizeof(head)) || head[0] != JOIN_POOL_EMPTY_CODE ||
        head[1] != JOIN_POOL_EMPTY_CODE_8 || !join_read(code + JOIN_POOL_FIRST_AT, &at[0], 8) ||
        !join_read(code + JOIN_POOL_TREE_AT, &at[1], 8) || (at[0] & 0xffffffu) != 0x1d8b48u ||
        (at[1] & 0xffffffu) != 0x3d8d48u) {
        return NULL;
    }
    memcpy(&first, (const unsigned char *)&at[0] + 3, 4);
    memcpy(&tree, (const unsigned char *)&at[1] + 3, 4);
    unsigned char *const found = code + JOIN_POOL_TREE_AT + 7 + tree;
    return code + JOIN_POOL_FIRST_AT + 7 + first == found + JOIN_POOL_FIRST ? found : NULL;
}
/* How many asteroids X4 keeps; -1: not known. */
static int64_t join_pool_rocks(void) {
    const unsigned char *tree = join_pool_tree();
    uint64_t count = 0;
    return tree && join_read(tree + JOIN_POOL_COUNT, &count, 8) && count <= INT32_MAX ? (int64_t)count : -1;
}
static void join_pool_empty_native(void) {
    ((void (*)(void))(void *)(X4P(JOIN_POOL_EMPTY)))();
}
static void (*join_pool_empty)(void) = join_pool_empty_native; /* tests replace it */

/* Every step, on X4's step thread behind its flush of the event queue (physics/zone_pending/event_guard.rs). Every
 * client learns T in the same step, a few before it. */
static __attribute__((unused)) void join_pool_step(uint64_t tick) {
    if (!join_shape_hold_on || !join_shape_at || tick + 1u != join_shape_at || tick == join_pool_step_done ||
        (join_shape_joiner && !(join_rx.based && tick > join_rx.t.gate.tick))) {
        return;
    }
    join_pool_step_done = tick;
    const int64_t rocks = join_pool_rocks();
    uint32_t flags = 0;
    const int run = rocks > 0 && (join_pool_test || (join_read(X4P(X4_RVA_APP_STATE_FLAGS), &flags, sizeof(flags)) &&
                                                     !(flags & JOIN_POOL_ENDING)));
    if (run) {
        join_pool_empty();
    }
    char row[160];
    const int n = snprintf(
            row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_POOL tick=%llu rocks=%lld emptied=%d left=%lld\r\n",
            (unsigned long long)tick, (long long)rocks, run, (long long)join_pool_rocks());
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* The saver at T: asteroids that came into the pool since. As an open route question it asks for a later step, on the
 * questions' own counter (counted before every busy test, alike on every saver) and before their test, which clears it;
 * and only where every saver must see the same (path_questions.h). */
static int join_pool_pending(char *why, size_t cap) {
    const int64_t rocks = join_pool_rocks();
    const uint32_t before = join_question_asks ? join_question_asks - 1u : 0;
    if (join_shape_hold_on && rocks > 0 && before < JOIN_POOL_ASKS && join_questions_alike()) {
        snprintf(why, cap, "field_rocks:%lld", (long long)rocks);
        return 1;
    }
    return 0;
}
