/* Picture wait: a step never waits for the desktop to give an image back.
 * Every step is one frame of X4, and at the frame's end X4 asks the graphics driver for the next image and waits without
 * end. A desktop that shows a window to nobody (covered, another workspace, a sleeping screen) may give the images back
 * once a second only: a few steps go through, the next one waits, and everybody waits for that player.
 * Now X4 waits a moment only. When none comes the images are "held": from then on X4 asks and never waits, and a frame
 * without an image ends by X4's own branch for it, without a picture. As soon as images flow again X4 waits as before.
 * A desktop that holds back the showing itself is met alike: after a few slow ones no picture is asked for for a while.
 * Turn on: native_gate_picture_limit = 200 ms (on in every session; false: X4's own endless wait).
 * Limits: X4's own frame generation and Streamline show pictures by calls of their own; those stay as they are.
 * History: docs/native/history/picture_wait.md */
#ifndef X4MP_PICTURE_WAIT_H
#define X4MP_PICTURE_WAIT_H
/* Entry points:
 *   picture_configure(limit), picture_desk_configure(...)  gate.picture_limit, gate.picture_desk: before the start
 *   picture_arm(), picture_restore()                       with the left window's (presentation/render/minimize.h)
 *   picture_status(out, capacity)                          gate.picture_wait_status: also takes a table X4 filled anew */
#include "x4/graphics/pictures.h"

#define PICTURE_LIMIT_MAX 5000u /* ms */
/* So many images within a second: they flow again (a held desktop gives 3 to 5). In a slow game a second in which every
 * frame that asked got its image says the same. */
#define PICTURE_FLOW 16u
#define PICTURE_STRIKES 3u      /* so many slow shows, each within PICTURE_STRIKE_MS of the last: the showing is held */
#define PICTURE_STRIKE_MS 5000
#define PICTURE_GAP_MS 1000u /* no picture for so long then; doubled each time up to the most */
#define PICTURE_GAP_MAX_MS 8000u
#define PICTURE_OTHER_STEPS 300u /* so many steps and never asked: X4 shows its pictures by other calls */

typedef int32_t(WINAPI *picture_acquire_fn)(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint32_t *);
typedef int32_t(WINAPI *picture_present_fn)(void *, const void *);

/* ---- The rule (X4's main thread only; times in ms) ---- */

typedef struct {
    unsigned limit;     /* 0: off */
    int held;           /* images are held: ask, never wait */
    int64_t second;     /* the running second's start, the images it brought, and whether a frame got none */
    unsigned given;
    int missed;
    unsigned strikes, gap, quick; /* slow shows in a row; how long no picture is asked for; quick shows since */
    int64_t strike, quiet;        /* the last slow show; no picture before this time */
    uint64_t asked, shown, refused, quiets, holds, flows, slow_shows, longest_ask_us, longest_show_us;
    uint64_t first_step, last_step; /* the first and the last step without a picture */
} picture_rule;

/* How long X4 may wait for an image now; -1: no picture is asked for. */
static int picture_may_wait(const picture_rule *r, int64_t now) {
    if (r->gap && now < r->quiet) {
        return -1;
    }
    return r->held ? 0 : (int)r->limit;
}
static void picture_none(picture_rule *r, uint64_t step) {
    if (!r->refused++) {
        r->first_step = step;
    }
    r->last_step = step;
}
/* The second is over: a new one. 1: it was one that gave every frame its image. */
static int picture_second(picture_rule *r, int64_t now) {
    if (now - r->second < 1000) {
        return 0;
    }
    const int good = r->given && !r->missed;
    r->second = now;
    r->given = 0;
    r->missed = 0;
    return good;
}
/* X4 asked and got this answer after so long. */
static void picture_answered(picture_rule *r, int64_t now, uint64_t us, int32_t answer, uint64_t step) {
    ++r->asked;
    if (us > r->longest_ask_us) {
        r->longest_ask_us = us;
    }
    if (answer == PICTURE_NOT_READY || answer == PICTURE_TIMEOUT) {
        picture_none(r, step);
        picture_second(r, now);
        r->missed = 1;
        if (!r->held) {
            r->held = 1;
            ++r->holds;
        }
    } else if (!answer || answer == PICTURE_SUBOPTIMAL) {
        const int good = picture_second(r, now);
        if ((++r->given >= PICTURE_FLOW || good) && r->held) {
            r->held = 0;
            ++r->flows;
        }
    }
}
/* A picture was shown, and the call took so long. */
static void picture_was_shown(picture_rule *r, int64_t now, uint64_t us) {
    ++r->shown;
    if (us > r->longest_show_us) {
        r->longest_show_us = us;
    }
    if (us < (uint64_t)r->limit * 1000) {
        if (r->gap && ++r->quick >= PICTURE_FLOW) {
            r->gap = r->strikes = 0;
        }
        return;
    }
    ++r->slow_shows;
    if (!r->gap && now - r->strike > PICTURE_STRIKE_MS) {
        r->strikes = 0;
    }
    r->strike = now;
    r->quick = 0;
    if (++r->strikes >= PICTURE_STRIKES) {
        r->gap = !r->gap                             ? PICTURE_GAP_MS
                 : r->gap * 2 > PICTURE_GAP_MAX_MS ? PICTURE_GAP_MAX_MS
                                                     : r->gap * 2;
        r->quiet = now + r->gap;
        ++r->quiets;
    }
}

/* ---- Test only: a desktop that holds pictures back, on any PC (native_gate_picture_desk) ---- */

enum { PICTURE_DESK_OFF, PICTURE_DESK_IMAGES, PICTURE_DESK_SHOWS };
#define PICTURE_DESK_COUNT 4u /* the images it gives back at a time */
typedef struct {
    unsigned kind, ms; /* IMAGES: all images come back every `ms`; SHOWS: each show takes `ms` */
    uint64_t from, to; /* the steps it does so in */
    unsigned free;
    int64_t next;
    uint64_t waits, waited_ms;
} picture_desk;

static int picture_desk_on(const picture_desk *d, unsigned kind, uint64_t step) {
    return d->kind == kind && step >= d->from && step < d->to;
}
/* How long until the desktop gives an image (0: now, and it is taken). */
static unsigned picture_desk_image(picture_desk *d, int64_t now) {
    if (now >= d->next) {
        d->free = PICTURE_DESK_COUNT;
        d->next = now + d->ms;
    }
    if (d->free) {
        --d->free;
        return 0;
    }
    return (unsigned)(d->next - now);
}

/* ---- X4's two calls ---- */

static picture_rule picture = {.limit = 0};
static picture_desk picture_test_desk;
static picture_acquire_fn picture_acquire;
static picture_present_fn picture_present;
static void **picture_taken; /* the two places of X4's table that hold ours */
static unsigned picture_takes;
static const char *picture_why = "off";

static uint64_t picture_us(void) {
    static LARGE_INTEGER rate;
    LARGE_INTEGER now;
    if (!rate.QuadPart) {
        QueryPerformanceFrequency(&rate);
    }
    QueryPerformanceCounter(&now);
    return (uint64_t)(now.QuadPart / rate.QuadPart) * 1000000u +
           (uint64_t)(now.QuadPart % rate.QuadPart) * 1000000u / (uint64_t)rate.QuadPart;
}
/* The test's desktop before X4's driver: 1 when it has an image within `ms` (below 0: without end). */
static int picture_desk_gives(int64_t ms) {
    picture_desk *d = &picture_test_desk;
    if (!picture_desk_on(d, PICTURE_DESK_IMAGES, stats.completed)) {
        return 1;
    }
    unsigned wait = picture_desk_image(d, (int64_t)(picture_us() / 1000));
    if (!wait) {
        return 1;
    }
    ++d->waits;
    const int given = ms < 0 || (int64_t)wait <= ms;
    const unsigned now = given ? wait + 1 : (unsigned)ms;
    d->waited_ms += now;
    if (now) {
        Sleep(now);
    }
    while (given && (int64_t)(picture_us() / 1000) < d->next) {
        Sleep(1);
    }
    return given && !picture_desk_image(d, (int64_t)(picture_us() / 1000));
}
static int32_t WINAPI picture_ask(void *device, uint64_t chain, uint64_t ns, uint64_t semaphore, uint64_t fence,
                                  uint32_t *at) {
    const uint64_t began = picture_us(), step = stats.completed;
    int64_t ms = -1;
    if (picture.limit) {
        ms = picture_may_wait(&picture, (int64_t)(began / 1000));
        if (ms < 0) {
            picture_none(&picture, step);
            return PICTURE_NOT_READY;
        }
        if ((uint64_t)ms * 1000000u < ns) {
            ns = (uint64_t)ms * 1000000u;
        }
    }
    const int32_t answer =
            picture_desk_gives(ms) ? picture_acquire(device, chain, ns, semaphore, fence, at) : PICTURE_NOT_READY;
    const uint64_t ended = picture_us();
    picture_answered(&picture, (int64_t)(ended / 1000), ended - began, answer, step);
    return answer;
}
static int32_t WINAPI picture_show(void *queue, const void *info) {
    const uint64_t began = picture_us();
    if (picture_desk_on(&picture_test_desk, PICTURE_DESK_SHOWS, stats.completed)) {
        ++picture_test_desk.waits;
        picture_test_desk.waited_ms += picture_test_desk.ms;
        Sleep(picture_test_desk.ms);
    }
    const int32_t answer = picture_present(queue, info);
    const uint64_t ended = picture_us();
    picture_was_shown(&picture, (int64_t)(ended / 1000), ended - began);
    return answer;
}

/* ---- Taking and giving back ---- */

/* Ours into the two places (present, acquire); X4's own are kept and called. */
static int picture_take(void **at) {
    if (!at || !at[0] || !at[1] || at[0] == (void *)picture_show || at[1] == (void *)picture_ask) {
        return 0;
    }
    picture_present = (picture_present_fn)at[0];
    picture_acquire = (picture_acquire_fn)at[1];
    at[0] = (void *)picture_show;
    at[1] = (void *)picture_ask;
    picture_taken = at;
    ++picture_takes;
    return 1;
}
static void picture_give_back(void **at) {
    if (picture_taken && at == picture_taken) {
        if (picture_taken[0] == (void *)picture_show) {
            picture_taken[0] = (void *)picture_present;
        }
        if (picture_taken[1] == (void *)picture_ask) {
            picture_taken[1] = (void *)picture_acquire;
        }
    }
    if (picture_taken) {
        picture_why = "ended";
    }
    picture_taken = 0;
}
static void picture_restore(void) {
    picture_give_back(picture_taken ? picture_table() : 0);
}
/* Never refuses the start: without it the game plays as before, and the row says why. */
static void picture_arm(void) {
    if (picture_taken || (!picture.limit && !picture_test_desk.kind)) {
        return;
    }
    picture_why = !picture_pins() ? "pins" : picture_take(picture_table()) ? "on" : "table";
}
/* X4 filled its table anew (its graphics device was lost and made again): ours into it again. */
static void picture_look(void **at) {
    if (at && at[0] != (void *)picture_show && at[1] != (void *)picture_ask) {
        picture_take(at);
    }
}
/* Before the start. X4's own UI is loaded anew when the world comes, while the gate runs on: the same numbers again are
 * taken as they are and change nothing, others are refused. */
static int picture_configure(double limit) {
    if (!isfinite(limit) || floor(limit) != limit || limit < 0 || limit > PICTURE_LIMIT_MAX) {
        return 0;
    }
    if (picture_taken) {
        return picture.limit == (unsigned)limit;
    }
    picture = (picture_rule){.limit = (unsigned)limit};
    return 1;
}
static int picture_desk_configure(double kind, double ms, double from, double to) {
    const picture_desk *d = &picture_test_desk;
    if ((kind != PICTURE_DESK_IMAGES && kind != PICTURE_DESK_SHOWS) || !(ms >= 1 && ms <= 5000) ||
        !(from >= 0 && from < to && to <= 1e9)) {
        return 0;
    }
    if (picture_taken) {
        return d->kind == (unsigned)kind && d->ms == (unsigned)ms && d->from == (uint64_t)from && d->to == (uint64_t)to;
    }
    picture_test_desk = (picture_desk){
            .kind = (unsigned)kind, .ms = (unsigned)ms, .from = (uint64_t)from, .to = (uint64_t)to};
    return 1;
}
static int picture_status(char *out, size_t capacity) {
    picture_look(picture_taken ? picture_table() : 0);
    status_row row = status_begin(out, capacity);
    status_key(&row, "state");
    status_append_text(&row, picture_taken && !picture.asked && stats.completed >= PICTURE_OTHER_STEPS ? "other_road"
                                                                                                        : picture_why);
    status_u64(&row, "limit_ms", picture.limit);
    status_u64(&row, "held", (uint64_t)picture.held);
    status_u64(&row, "gap_ms", picture.gap);
    status_u64(&row, "holds", picture.holds);
    status_u64(&row, "flows", picture.flows);
    status_u64(&row, "quiets", picture.quiets);
    status_u64(&row, "asked", picture.asked);
    status_u64(&row, "shown", picture.shown);
    status_u64(&row, "without", picture.refused);
    status_u64(&row, "first_step", picture.first_step);
    status_u64(&row, "last_step", picture.last_step);
    status_u64(&row, "slow_shows", picture.slow_shows);
    status_u64(&row, "longest_ask_us", picture.longest_ask_us);
    status_u64(&row, "longest_show_us", picture.longest_show_us);
    status_u64(&row, "takes", picture_takes);
    status_u64(&row, "desk", picture_test_desk.kind);
    status_u64(&row, "desk_waits", picture_test_desk.waits);
    status_u64(&row, "desk_waited_ms", picture_test_desk.waited_ms);
    return status_end(&row);
}
#endif
