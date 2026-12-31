/* X4MP_TALK_WAITS (1, from perf/stations; 0 the rule before it): a talk that waits stays its own player's.
 *
 * X4 has one conversation for the world. A script's start_conversation puts a talk in a line, and X4 begins the
 * next one when the talk before it is over. The rule before this one remembered one frame's player for
 * CVO_MD_PENDING ticks: a talk that waited longer began as nobody's, on every screen and only player 1 could
 * answer it; of two talks queued close together one took the other's player; and what player 1's own story
 * started was never marked, so it showed on the other players' screens too.
 * Here every talk a script queues is kept with its person and the player whose frame queued it (0: nobody's).
 * The one of ours that is no longer in X4's line is the one that began. Alike on every PC: the scripts' frames,
 * the line and the event come in the steps. A save cannot carry it: X4 refuses a save while a talk runs or waits.
 * UI thread only. History: docs/native/history/conversation_owner.md */
enum { CVO_WAITS = 16, CVO_WAIT_UNKNOWN = PILOT_SLOTS + 1 };
static struct {
    int on;
    unsigned count;
    struct {
        cvo_person person;
        unsigned owner;
        uint64_t tick;
    } talk[CVO_WAITS]; /* the oldest first */
    /* talks queued; begun; of them after more than CVO_MD_PENDING ticks; those the rule before this one gave to
     * another player or to nobody; player 1's own; gone without a beginning; begun while somebody held the talk;
     * of them given to their own player, the holder's not having begun, or begun straight behind the holder's */
    volatile LONG64 queued, begun, late, mended, first, lost, held, handed, followed;
    int runs; /* a talk has begun since the owner took it: known before the next look at the manager's state */
} cvo_waits;
#define cvo_waits_on cvo_waits.on
#define cvo_waits_count cvo_waits.count
#define cvo_waits_queued cvo_waits.queued
#define cvo_waits_begun cvo_waits.begun
#define cvo_waits_late cvo_waits.late
#define cvo_waits_mended cvo_waits.mended
#define cvo_waits_first cvo_waits.first
#define cvo_waits_lost cvo_waits.lost
#define cvo_waits_held cvo_waits.held
#define cvo_waits_handed cvo_waits.handed
#define cvo_waits_followed cvo_waits.followed

static int cvo_same_person(const cvo_person *a, const cvo_person *b) {
    return !memcmp(a, b, sizeof(*a));
}
static unsigned cvo_line_of(const cvo_line *line, const cvo_person *who) {
    unsigned n = 0;
    for (unsigned i = 0; i < line->count; ++i) {
        n += (unsigned)cvo_same_person(&line->person[i], who);
    }
    return n;
}
static void cvo_waits_reset(int on) {
    memset(&cvo_waits, 0, sizeof(cvo_waits));
    cvo_waits.on = on;
}
static int cvo_waits_asked(void) {
    char text[8];
    return GetEnvironmentVariableA("X4MP_TALK_WAITS", text, sizeof(text)) == 1 && text[0] == '1';
}
/* A click or an answer holds the talk for its player and nothing of theirs has begun. */
static int cvo_waits_bare_hold(void) {
    return cvo_owner && !cvo_owner_left_idle && !cvo_waits.runs;
}
/* The action put one more talk in the line that was `before`: it is owner's. Player 1's own click runs in nobody's
 * frame while player 1 holds the talk. */
static void cvo_waits_queue(const cvo_line *before, const unsigned char *manager, unsigned owner) {
    cvo_line now;
    if (!cvo_waits.on || !cvo_line_read(manager, &now)) {
        return;
    }
    if (!owner && cvo_owner == 1 && cvo_waits_bare_hold()) {
        owner = 1;
    }
    for (unsigned i = 0; i < now.count; ++i) {
        const cvo_person *const who = &now.person[i];
        if (cvo_line_of(&now, who) <= cvo_line_of(before, who)) {
            continue;
        }
        InterlockedIncrement64(&cvo_waits.queued);
        if (cvo_waits.count == CVO_WAITS) {
            InterlockedIncrement64(&cvo_waits.lost);
            return;
        }
        cvo_waits.talk[cvo_waits.count].person = *who;
        cvo_waits.talk[cvo_waits.count].owner = owner <= PILOT_SLOTS ? owner : 0;
        cvo_waits.talk[cvo_waits.count++].tick = stats.issued;
        return;
    }
}
/* Which of ours is no longer in the line, CVO_WAITS none. Of two for one person the older one went. */
static unsigned cvo_waits_gone(const cvo_line *line) {
    for (unsigned i = 0; i < cvo_waits.count; ++i) {
        const cvo_person *const who = &cvo_waits.talk[i].person;
        unsigned ours = 0;
        for (unsigned j = i; j < cvo_waits.count; ++j) {
            ours += (unsigned)cvo_same_person(&cvo_waits.talk[j].person, who);
        }
        if (ours > cvo_line_of(line, who)) {
            return i;
        }
    }
    return CVO_WAITS;
}
static void cvo_waits_drop(unsigned i) {
    memmove(&cvo_waits.talk[i], &cvo_waits.talk[i + 1u],
            (--cvo_waits.count - i) * sizeof(cvo_waits.talk[0]));
}
/* A talk begins: whose it is; CVO_WAIT_UNKNOWN when it is none of ours. `before` is the earlier rule's answer. */
static unsigned cvo_waits_begin(const unsigned char *manager, unsigned before) {
    cvo_line line;
    if (!cvo_waits.on || !cvo_waits.count || !cvo_line_read(manager, &line)) {
        return CVO_WAIT_UNKNOWN;
    }
    const unsigned i = cvo_waits_gone(&line);
    if (i == CVO_WAITS) {
        return CVO_WAIT_UNKNOWN;
    }
    const unsigned owner = cvo_waits.talk[i].owner;
    InterlockedIncrement64(&cvo_waits.begun);
    if (stats.issued > cvo_waits.talk[i].tick + CVO_MD_PENDING) {
        InterlockedIncrement64(&cvo_waits.late);
    }
    if (before != (owner >= 2 ? owner : 0)) {
        InterlockedIncrement64(&cvo_waits.mended);
    }
    if (owner == 1) {
        InterlockedIncrement64(&cvo_waits.first);
    }
    if (cvo_owner) {
        InterlockedIncrement64(&cvo_waits.held);
    }
    cvo_waits_drop(i);
    return owner;
}
/* A click or an answer holds the talk for its player while nothing runs yet. One of ours that begins meanwhile and is
 * another player's is theirs; the holder's own still waits in the line under the holder's name. */
static int cvo_waits_hands(unsigned named) {
    return named >= 1 && named <= PILOT_SLOTS && cvo_owner != named && cvo_waits_bare_hold();
}
/* X4 ends a talk late in a step and begins the next one of its line before our look of the step after: no look sees it
 * idle between the two. One of ours that begins under another's name behind a talk that ran tells that it is over. */
static int cvo_waits_follows(unsigned named) {
    return named != CVO_WAIT_UNKNOWN && cvo_owner && cvo_owner != named && !cvo_waits_bare_hold();
}
/* The same at the set-up, which X4 also calls inside a talk (another speaker): only from idle does it begin one. */
static int cvo_waits_over(unsigned named) {
    int state = -1, current = 0;
    return cvo_waits_follows(named) && cvo_state && cvo_state(&state, &current) && state == CVO_IDLE;
}
/* X4 sets a talk up before it takes it out of the line: whose is the one that begins now or next. */
static unsigned cvo_waits_next(const unsigned char *manager) {
    cvo_line line;
    if (!cvo_waits.on || !cvo_waits.count || !cvo_line_read(manager, &line)) {
        return CVO_WAIT_UNKNOWN;
    }
    unsigned i = cvo_waits_gone(&line);
    for (unsigned j = 0; i == CVO_WAITS && line.count && j < cvo_waits.count; ++j) {
        if (cvo_same_person(&cvo_waits.talk[j].person, &line.person[0])) {
            i = j;
        }
    }
    return i == CVO_WAITS ? CVO_WAIT_UNKNOWN : cvo_waits.talk[i].owner;
}
/* Once a tick: with no talk running, one that left the line has not begun and never will. */
static void cvo_waits_settle(void) {
    cvo_line line;
    if (!cvo_waits.on || !cvo_waits.count || !cvo_idle() ||
        !cvo_line_read(cvo_manager ? cvo_manager() : NULL, &line)) {
        return;
    }
    for (unsigned i; (i = cvo_waits_gone(&line)) < CVO_WAITS;) {
        cvo_waits_drop(i);
        InterlockedIncrement64(&cvo_waits.lost);
    }
}
/* The player whose talk waits while the talk that runs is another player's, 0 none. A talk nobody owns is player 1's. */
static unsigned cvo_waits_other(void) {
    const unsigned whose = cvo_owner ? cvo_owner : 1u;
    for (unsigned i = 0; i < cvo_waits.count; ++i) {
        const unsigned owner = cvo_waits.talk[i].owner ? cvo_waits.talk[i].owner : 1u;
        if (owner != whose) {
            return owner;
        }
    }
    return 0;
}
/* waits=on/queued/begun:late:mended:player 1's/lost/held:handed:followed/waiting now */
static void cvo_waits_status(status_row *row) {
    status_int(row, "waits", cvo_waits.on);
    status_append_text(row, "/");
    status_append_i64(row, cvo_waits.queued);
    status_append_text(row, "/");
    status_append_i64(row, cvo_waits.begun);
    status_append_text(row, ":");
    status_append_i64(row, cvo_waits.late);
    status_append_text(row, ":");
    status_append_i64(row, cvo_waits.mended);
    status_append_text(row, ":");
    status_append_i64(row, cvo_waits.first);
    status_append_text(row, "/");
    status_append_i64(row, cvo_waits.lost);
    status_append_text(row, "/");
    status_append_i64(row, cvo_waits.held);
    status_append_text(row, ":");
    status_append_i64(row, cvo_waits.handed);
    status_append_text(row, ":");
    status_append_i64(row, cvo_waits.followed);
    status_append_text(row, "/");
    status_append_i64(row, cvo_waits.count);
}
