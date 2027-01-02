/* X4's call that makes the images of its window, seen by us on an Apple card only: the rows of picture_fit.h before and behind it,
 * taken and given back with the picture wait's three calls (picture_wait.h). On every other card that place of X4's table
 * is never written, whatever the switch below says but 1: X4 makes its images as if we were not there. Whose card it is X4's
 * own memory says.
 *
 * The old images first. X4 hands its old images over when it orders new ones and gives them up right
 * behind that. MoltenVK 1.4.1 then leaves the surface at 1 x 1 pixel: the whole screen in one colour (mended in 1.4.2).
 * There the old ones are given up before, the new ones are ordered without old ones, and X4's own giving up of the same
 * ones, which follows at once, is swallowed once. X4 itself takes this order at a change of the display mode: what hangs on
 * the images is gone by then and X4 has waited for the card, by the same calls on both roads.
 * Switch: X4MP_PICTURE_OLD_FIRST=1 on every card (and the rows with it), =0 on none (an Apple card keeps the rows).
 * It stays in X4 when the session ends, for X4 makes images between two sessions as well: the library stays loaded, and the
 * next copy of it goes on top. Not covered: the time before the first session, and a card lost and made again, until the
 * next look. A making that fails: X4 has no images then, and asked for one it hears "out of date" and makes them anew. */
#ifndef X4MP_PICTURE_MAKE_H
#define X4MP_PICTURE_MAKE_H
/* Entry points: picture_make_arm(table), picture_make_rest(table), picture_make_look(table): picture_wait.h */

/* Of x4/graphics/framegen.h, which comes later. */
static int framegen_pins(void);
static int framegen_window_left(void);
static int32_t framegen_screen_mode(void);
static int framegen_size(uint32_t size[2]);

static picture_make_fn picture_make_own; /* X4's */
static picture_place *picture_make_taken;
static const char *picture_make_why = "off";
static int picture_make_here; /* an Apple card, or the switch says 1: nowhere else ours stands in X4's making */

static int32_t WINAPI picture_make(picture_handle device, const picture_order *order, picture_info allocator,
                                   uint64_t *out) {
    picture_order alone;
    picture_fit_before((int64_t)(picture_us() / 1000));
    picture_old.gone = 0;
    if (picture_old.on && order->old) {
        const uint64_t began = picture_us();
        picture_own.give_up(device, order->old, allocator);
        picture_old.us = picture_us() - began;
        picture_old.gone = order->old;
        ++picture_old.firsts;
        alone = *order;
        alone.old = 0;
        order = &alone;
    }
    const int32_t answer = picture_make_own(device, order, allocator, out);
    if (answer) {
        picture_old.gone = 0; /* X4 gives nothing up behind a making that failed */
    }
    picture_fit_after(order, answer);
    return answer;
}
/* X4 gives these images up: 1 when they are gone already, said once. */
static int picture_old_gone(uint64_t chain) {
    if (!chain || chain != picture_old.gone) {
        return 0;
    }
    picture_old.gone = 0;
    ++picture_old.swallowed;
    return 1;
}
/* Whether the old ones go first: by the switch, else by the card's maker. */
static int picture_old_wanted(const char *said, uint32_t maker) {
    return said[0] && !said[1] && (said[0] == '0' || said[0] == '1') ? said[0] == '1'
                                                                    : maker == PICTURE_MAKER_APPLE;
}
static int picture_make_wanted(const char *said, uint32_t maker) {
    return maker == PICTURE_MAKER_APPLE || picture_old_wanted(said, maker);
}
/* Ours into the one place. */
static int picture_make_take(picture_place *at) {
    if (!at || !at[PICTURE_MAKE] || at[PICTURE_MAKE] == (picture_place)picture_make) {
        return 0;
    }
    picture_make_own = (picture_make_fn)at[PICTURE_MAKE];
    at[PICTURE_MAKE] = (picture_place)picture_make;
    picture_make_taken = at;
    return 1;
}
static void picture_make_give_back(picture_place *at) {
    if (picture_make_taken && at == picture_make_taken && at[PICTURE_MAKE] == (picture_place)picture_make) {
        at[PICTURE_MAKE] = (picture_place)picture_make_own;
    }
    picture_make_taken = 0;
}
/* What X4's memory says at a row, and on an Apple card the driver. */
static void picture_make_see(picture_seen *out) {
    out->mode = framegen_screen_mode();
    framegen_size(out->wanted);
    if (picture_make_here) {
        picture_surface_size(out->surface);
    }
}
/* On an Apple card ours goes in and the rows begin; on every other one row, and nothing more this session. */
static void picture_make_begin(picture_place *at, void (*see)(picture_seen *), int (*away)(void)) {
    picture_fit = (picture_fitting){.on = 1, .see = see, .away = away};
    if (!picture_make_here) {
        picture_fit_say("card");
        picture_fit.on = 0;
        picture_make_why = "x4";
        return;
    }
    picture_make_take(at); /* in already where the old images go first */
    picture_make_why = at[PICTURE_MAKE] == (picture_place)picture_make ? "on" : "table";
}
/* Never refuses: a place that is not as we know it stays X4's, and the row says so. */
static void picture_make_arm(picture_place *at) {
    if (!picture_make_pins()) {
        picture_fit = (picture_fitting){.on = 0};
        picture_make_why = "pins";
        return;
    }
    picture_make_begin(at, picture_make_see, framegen_pins() ? framegen_window_left : 0);
}
/* X4 filled its table anew: into it again. */
static void picture_make_look(picture_place *at) {
    if (picture_make_taken) {
        picture_make_take(at);
    }
}
static void picture_make_rest(picture_place *at) {
    if (!picture_old.on) {
        picture_make_give_back(at);
    }
    picture_make_why = picture_old.on ? "stays" : "ended";
    picture_fit.on = 0;
}
#endif
