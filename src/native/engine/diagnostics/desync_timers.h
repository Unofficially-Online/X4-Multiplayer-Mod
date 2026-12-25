/* The scripts' timers beside the log at a desync: whose, which script, until when. Two PCs' lists name a timer that
 * one of them lost or moved (the sum that finds it early: rust/engine/determinism/scripts/ai_timers.rs).
 * The list is the hot join's own capture of the tree (session/join/join/capture.h); before it the scripts that have a
 * deadline and no place in the tree: nothing will wake those at its end. They stand first, because the file is cut
 * at its end when a save has more timers than it holds. Reads only. */
#define DROWS_TIMER_ROWS 65536u
#define DROWS_TIMER_LOST 8u /* beside the capture's own flags: 1 no script name, 2 another deadline, 4 another node */
static const join_tables *drows_timer_tables;
static uint32_t drows_timer_lost; /* how many lost ones stand behind the captured timers in the table */
/* owner, script (its low half), the deadline's bits, reason, flags; a dash for an owner without a portable key. */
static int drows_timer_row(uint64_t index, char *out, size_t cap) {
    if (!drows_timer_tables || index >= drows_timer_tables->nwake) {
        return 0;
    }
    const uint32_t kept = drows_timer_tables->nwake - drows_timer_lost;
    const join_wake_rec *w =
        &drows_timer_tables->wake[index < drows_timer_lost ? kept + index : index - drows_timer_lost];
    int n = w->klass == WORLD_KEY_NONE
                ? snprintf(out, cap, "- %08x %016llx %u %u", (unsigned)w->script, (unsigned long long)w->due,
                           (unsigned)w->reason, (unsigned)w->flags)
                : snprintf(out, cap, "%016llx %08x %016llx %u %u", (unsigned long long)w->owner,
                           (unsigned)w->script, (unsigned long long)w->due, (unsigned)w->reason, (unsigned)w->flags);
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* The scripts whose deadline stands in no node, behind the captured timers; how many, -1 when the list of scripts
 * could not be read. */
static int drows_timers_lost(const join_engine *e, join_tables *t) {
    const uintptr_t header = (uintptr_t)(e->director + JOIN_DIR_TREE);
    uintptr_t *list = NULL;
    uint32_t count = 0, cap = t->nwake;
    int lost = 0;
    if (!join_ctx_list(e, &list, &count)) {
        return -1;
    }
    for (uint32_t i = 0; i < count; i++) {
        double due = 0;
        uintptr_t node = 0;
        join_ctx_rec key;
        unsigned flags = 0;
        if (!join_read((void *)(list[i] + JOIN_CTX_DUE), &due, 8) ||
            !join_read((void *)(list[i] + JOIN_CTX_NODE), &node, 8) || due <= -0.9999 || node != header ||
            !join_ctx_key(e, list[i], &key, &flags)) {
            continue;
        }
        join_wake_rec w = {.owner = key.owner, .script = key.script, .klass = key.klass, .version = key.version};
        memcpy(&w.due, &due, 8);
        w.flags = flags | DROWS_TIMER_LOST;
        join_read((void *)(list[i] + JOIN_CTX_REASON), &w.reason, 4);
        if (!JOIN_PUSH(t->wake, t->nwake, cap, w)) {
            break;
        }
        ++lost;
    }
    free(list);
    return lost;
}
static int drows_timers(const char *path, char *out, size_t cap) {
    join_engine e = join_engine_get();
    if (!stats.active || !e.director) {
        snprintf(out, cap, "refused=state");
        return 0;
    }
    join_tables *t = calloc(1, sizeof(*t));
    if (!t) {
        snprintf(out, cap, "refused=memory");
        return 0;
    }
    int ok = 0;
    if (join_capture_wake(&e, t)) {
        const int lost = drows_timers_lost(&e, t);
        drows_timer_tables = t;
        drows_timer_lost = lost > 0 ? (uint32_t)lost : 0;
        ok = drows_write("TIMER", drows_timer_row, (LONG64)t->nwake, DROWS_TIMER_ROWS, path, out, cap);
        drows_timer_tables = NULL;
        const size_t used = strlen(out);
        snprintf(out + used, cap - used, " lost=%d", lost);
    } else {
        snprintf(out, cap, "refused=tree");
    }
    join_tables_free(t);
    free(t);
    return ok;
}
