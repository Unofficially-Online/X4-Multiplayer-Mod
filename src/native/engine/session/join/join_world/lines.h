#ifndef JOIN_WORLD_LINES_H
#define JOIN_WORLD_LINES_H
/* Join world, kept C: UNDK with the numbers its ships have in the lines of the docks.
 * UNDK writes the state of a ship's way into or out of a dock whole, its number in the line among it, and
 * told the station's part nothing: the number the ship had here stayed taken for good and the new one was
 * free for the next ship, which so got another one than on the PC the state came from. Now all ships UNDK
 * names give their numbers back, then the states go in, then each takes the number it has.
 * Included by join_world_parts.h, before admit/world.h. */
#include "x4/navigation/dock_line.h"

/* In the last admission of UNDK: numbers taken as told; those that were not, for another ship has it here. Such a ship keeps the
 * number it was told and flies all the same: X4 only asks whether it has one (READING). */
static uint64_t join_lines_taken, join_lines_else;

/* What flies the ship of `r` on its way here, when that is of the kind told; NULL: nothing is, or UNDK leaves
 * it alone. */
static unsigned char *join_line_of(const join_undk_rec *r, const join_tables *mine) {
    const int in = (r->flags & JOIN_UNDK_DOCK) != 0;
    const unsigned char *const object = join_object(join_runtime_of(mine, r->portable));
    return object && (in ? join_dockp_on : join_undk_on) ? dline_way(join_nav_agent(object), in) : NULL;
}
/* The states of `s` go into the ways here, and the numbers of their ships into the lines of the docks. */
static void join_admit_undk_in_line(const join_tables *s, const join_tables *mine) {
    double now = 0.0;
    const int known = dline_known() && dline_x4.time(&now) && now > 0.0;
    join_lines_taken = join_lines_else = 0;
    for (uint32_t i = 0; known && i < s->nundk; i++) {
        unsigned char *const way = join_line_of(&s->undk[i], mine);
        if (way) {
            dline_leave(way);
        }
    }
    join_admit_undk(s, mine);
    /* also of one whose state did not go in: it has the number it had */
    for (uint32_t i = 0; i < s->nundk; i++) {
        unsigned char *const way = join_line_of(&s->undk[i], mine);
        if (way && dline_number(way) != DLINE_NONE) {
            const int took = known && dline_take(way, now);
            join_lines_taken += took != 0;
            join_lines_else += took == 0;
        }
    }
}
#endif
