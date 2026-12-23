/* Local diagnostics. One frame can start and end an episode before Lua polls the menu state. */
#define PFOOT_STALE_PASSES 8u
#define PFOOT_MENUS_FRESH 50u
typedef struct {
    unsigned count;
    char rows[2][192];
} pfoot_stale_log;

static pfoot_stale_log *pfoot_stale_log_get(void) {
    static pfoot_stale_log log;
    return &log;
}
#define pfoot_stale_row_count (pfoot_stale_log_get()->count)

static void pfoot_stale_note(int opening, unsigned was, unsigned left, int seat, int talk, unsigned requested,
                             int due) {
    pfoot_stale_log *log = pfoot_stale_log_get();
    if (log->count >= 2) {
        return;
    }
    char *const row = log->rows[log->count++];
    if (opening) {
        const char *how = due ? "overrode=fp_request by=unstuck" : "overrode=fp_request";
        snprintf(row, sizeof(log->rows[0]),
                 "K1_FP_STALE tick=%llu slot=%u count=%u left=%u "
                 "seat=%d talk=%d requested=%u %s",
                 (unsigned long long)stats.issued, pstk_capture_slot, was, left, seat, talk, requested, how);
    } else {
        snprintf(row, sizeof(log->rows[0]), "K1_FP_STALE_END tick=%llu slot=%u count=%u",
                 (unsigned long long)stats.issued, pstk_capture_slot, was);
    }
}
