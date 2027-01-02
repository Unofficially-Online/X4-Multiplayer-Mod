/* Picture fit: does X4's picture fit its window, in words for the log.
 * A driver may say of every picture that its images no longer fit the window ("suboptimal"). X4 still shows them, and some
 * drivers then put them on a surface of another size: one point of the picture over the whole screen, and X4 knows nothing.
 * The rows say it: what size X4 wanted, what size the images have, what size the surface gives, what the driver answered,
 * since which step. One row at the first picture, when the window is left and back, before and after X4 makes its images
 * anew, when the answer turns, and once a minute while the images do not fit.
 * All this on an Apple card only (picture_make.h). On every other card one row at the session's start, of what X4's memory
 * says ("card"): nothing of ours listens there and the driver is asked nothing.
 * Limits: X4's own frame generation shows pictures by calls of its own: one row without an answer there. The driver's name is
 * told from the card's maker and the way it counts; its number is the driver's own (MoltenVK 1.4.1: 10401). */
#ifndef X4MP_PICTURE_FIT_H
#define X4MP_PICTURE_FIT_H
/* Entry points (X4's main thread only):
 *   picture_fit.on, .see, .away                       set by picture_make_arm (picture_make.h)
 *   picture_fit_asked, picture_fit_shown, picture_fit_look, picture_fit_before, picture_fit_after   from X4's calls
 *   picture_fit_take(out, capacity)                   gate.picture_wait_status: the rows that wait, one a line */

#define PICTURE_FIT_KEPT 8u /* rows that wait for the log */
#define PICTURE_FIT_ROW 512u
#define PICTURE_FIT_MINUTE_MS 60000
#define PICTURE_FIT_TURN_MS 10000 /* a driver that changes its mind in every picture: one row in so long */
#define PICTURE_FIT_MAKES 20u /* and so for images made anew again and again, from this many on */
#define PICTURE_FIT_START 300u /* so many steps and no picture shown: the first row comes without an answer */

enum {
    PICTURE_FIT_UNKNOWN,
    PICTURE_FIT_YES,
    PICTURE_FIT_NO,
    PICTURE_FIT_REFUSED
};
/* What X4's memory and the driver say now. */
typedef struct {
    int32_t mode; /* X4's display mode, 2: full screen */
    uint32_t wanted[2], surface[2]; /* the size X4 wants; the size the surface gives */
} picture_seen;
typedef struct {
    int on, started;
    void (*see)(picture_seen *); /* 0: only what the calls say */
    int (*away)(void); /* is the window left? */
    int state, said, left; /* said: the answer the last row gave */
    int32_t asked, code; /* the answer to this picture's asking; the last answer that was a refusal */
    uint64_t since, pictures; /* the stretch without a fit: its first step, its pictures */
    uint64_t makes, failed;
    uint32_t images[2], present; /* what X4 made its images with last, as far as we saw it */
    int64_t minute, turned, made;
    int quiet; /* this making gives no rows */
    char row[PICTURE_FIT_KEPT][PICTURE_FIT_ROW];
    unsigned first, waiting;
    uint64_t lost;
} picture_fitting;
static picture_fitting picture_fit;
/* The old images given up before the new ones are made (picture_make.h). */
static struct {
    int on;
    uint64_t gone, us; /* given up by us, and X4 has not done so yet; how long that took */
    uint64_t firsts, swallowed;
} picture_old;

/* ---- The card, as X4's memory has it ---- */

static picture_card_said picture_card;
/* Two drivers name Apple as the maker: MoltenVK counts 10401 for 1.4.1, KosmicKrisp as Mesa does, from 0x400000 on. */
static const char *picture_driver(uint32_t maker, uint32_t number) {
    return maker == PICTURE_MAKER_APPLE ? number < 0x400000u ? "MoltenVK" : "KosmicKrisp"
           : maker == 0x10deu         ? "NVIDIA"
           : maker == 0x1002u         ? "AMD"
           : maker == 0x8086u         ? "Intel"
                                      : "other";
}
/* The card's name for a row: letters and digits, the rest as _. */
static void picture_card_name(const picture_card_said *card, char *out) {
    unsigned i = 0;
    for (; i < sizeof(card->name) - 1 && card->name[i]; i++) {
        const char c = card->name[i];
        out[i] = (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ? c : '_';
    }
    out[i] = 0;
}

/* ---- The rows ---- */

static void picture_fit_size(status_row *row, const char *key, const uint32_t size[2]) {
    status_u64(row, key, size[0]);
    status_append_text(row, "x");
    status_append_u64(row, size[1]);
}
static void picture_fit_say(const char *at) {
    picture_fitting *f = &picture_fit;
    picture_seen seen = {0};
    char card[sizeof(picture_card.name)];
    if (!f->on) {
        return;
    }
    f->said = f->state;
    picture_card_name(&picture_card, card);
    if (f->see) {
        f->see(&seen);
    }
    if (f->waiting == PICTURE_FIT_KEPT) { /* nobody reads: the oldest goes */
        f->first = (f->first + 1) % PICTURE_FIT_KEPT;
        --f->waiting;
        ++f->lost;
    }
    static const char *const answers[] = {"unknown", "fits", "no_longer_fits", "refused"};
    status_row row = status_begin(f->row[(f->first + f->waiting) % PICTURE_FIT_KEPT], PICTURE_FIT_ROW);
    status_text(&row, "at", at);
    status_u64(&row, "step", stats.completed);
    picture_fit_size(&row, "wanted", seen.wanted);
    picture_fit_size(&row, "images", f->images);
    picture_fit_size(&row, "surface", seen.surface);
    status_text(&row, "answer", answers[f->state]);
    status_i64(&row, "code", f->code);
    status_u64(&row, "since", f->since);
    status_u64(&row, "pictures", f->pictures);
    status_u64(&row, "told", picture.told);
    status_u64(&row, "kept", picture.kept);
    status_u64(&row, "makes", f->makes);
    status_u64(&row, "failed", f->failed);
    status_u64(&row, "old_first", (uint64_t)picture_old.on);
    status_u64(&row, "firsts", picture_old.firsts);
    status_u64(&row, "swallowed", picture_old.swallowed);
    status_u64(&row, "left", (uint64_t)f->left);
    status_i64(&row, "mode", seen.mode);
    status_u64(&row, "full", seen.mode == 2);
    status_u64(&row, "sync", f->present);
    status_hex(&row, "maker", picture_card.maker);
    status_text(&row, "driver", picture_driver(picture_card.maker, picture_card.driver));
    status_u64(&row, "number", picture_card.driver);
    status_text(&row, "card", card[0] ? card : "-");
    status_u64(&row, "lost", f->lost);
    if (status_end(&row)) {
        ++f->waiting;
    }
}
/* All rows that wait, one a line; 0: none. */
static int picture_fit_take(char *out, size_t capacity) {
    picture_fitting *f = &picture_fit;
    size_t length = 0;
    while (f->waiting) {
        const char *row = f->row[f->first];
        const size_t size = strlen(row);
        if (length + size + 2 > capacity) {
            break;
        }
        memcpy(out + length, row, size);
        length += size;
        out[length++] = '\n';
        out[length] = 0;
        f->first = (f->first + 1) % PICTURE_FIT_KEPT;
        --f->waiting;
    }
    return (int)length;
}

/* ---- What the driver answers, and what the window does ---- */

static void picture_fit_turn(int state, int64_t now) {
    picture_fitting *f = &picture_fit;
    const int was = f->state, fitted = was == PICTURE_FIT_UNKNOWN || was == PICTURE_FIT_YES;
    if (state != PICTURE_FIT_YES) {
        if (fitted) {
            f->since = stats.completed;
            f->pictures = 0;
            f->minute = now;
        }
        ++f->pictures;
    }
    f->state = state;
    if (!f->started) {
        f->started = 1;
        picture_fit_say("start");
    } else if (state != was && (!f->turned || now - f->turned >= PICTURE_FIT_TURN_MS)) {
        f->turned = now;
        picture_fit_say("answer");
    }
}
/* The driver's own answer to X4's asking for an image. */
static void picture_fit_asked(int32_t answer, int64_t now) {
    if (!picture_fit.on) {
        return;
    }
    picture_fit.asked = answer == PICTURE_SUBOPTIMAL ? answer : 0;
    if (answer < 0) {
        picture_fit.code = answer;
        picture_fit_turn(PICTURE_FIT_REFUSED, now);
    }
}
/* And to its showing: a picture fits when neither of the two says otherwise. */
static void picture_fit_shown(int32_t answer, int64_t now) {
    if (!picture_fit.on) {
        return;
    }
    if (answer < 0) {
        picture_fit.code = answer;
    }
    const int off = answer == PICTURE_SUBOPTIMAL || picture_fit.asked == PICTURE_SUBOPTIMAL;
    picture_fit.asked = 0;
    picture_fit_turn(answer < 0 ? PICTURE_FIT_REFUSED : off ? PICTURE_FIT_NO : PICTURE_FIT_YES, now);
}
/* X4 makes its window's images anew: before the call, and behind it with the driver's answer. */
static void picture_fit_before(int64_t now) {
    picture_fitting *f = &picture_fit;
    f->quiet = f->makes >= PICTURE_FIT_MAKES && now - f->made < PICTURE_FIT_TURN_MS;
    if (!f->quiet) {
        f->made = now;
        picture_fit_say("before");
    }
}
static void picture_fit_after(const picture_order *order, int32_t answer) {
    picture_fitting *f = &picture_fit;
    ++f->makes;
    if (answer) {
        ++f->failed;
        f->code = answer;
    } else {
        memcpy(f->images, order->size, sizeof(f->images));
        f->present = order->present;
    }
    if (!f->quiet) {
        picture_fit_say(answer ? "failed" : "after");
    }
}
/* Before a picture is asked for; and when the log asks for the rows, until the first one came. */
static void picture_fit_look(int64_t now) {
    picture_fitting *f = &picture_fit;
    if (!f->on) {
        return;
    }
    if (!f->started && stats.completed >= PICTURE_FIT_START) {
        f->started = 1;
        picture_fit_say("start");
    }
    const int left = f->away ? f->away() : 0;
    if (left != f->left) {
        f->left = left;
        picture_fit_say(left ? "left" : "back");
    }
    if (f->started && f->state != f->said && now - f->turned >= PICTURE_FIT_TURN_MS) {
        f->turned = now; /* it turned soon after another turn: said now */
        picture_fit_say("answer");
    }
    if (f->state >= PICTURE_FIT_NO && now - f->minute >= PICTURE_FIT_MINUTE_MS) {
        f->minute = now;
        picture_fit_say("minute");
    }
}
#endif
