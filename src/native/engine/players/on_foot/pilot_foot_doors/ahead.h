/* Pilot foot doors, part: a door opens for somebody who walks at it PFDOOR_AHEAD seconds before they come into its
 * reach. X4's reach is 2 m round the door and its halves take two thirds of a second to make room: who walks at 4 m/s
 * stands a quarter of a second before a door that is seen to open, who runs longer. Asked first are X4's room and
 * filter, so a locked door and one that leads elsewhere stay as they are, and a shut one lets nobody through. The
 * motion is the body's own in the trigger component's frame between two asks: the simulation's, alike on every PC.
 * So the answer hangs on the step before as well: a PC that begins to ask about a door a step after the others opens it a
 * step later. Where two steps lie more than PFDOOR_ASKED_AGAIN apart (few steps a second with the game's time sped up)
 * nobody comes early, alike everywhere. It only ever adds a yes.
 * X4MP_DOORS_AHEAD=0: as X4 has it. */
#define PFDOOR_AHEAD 0.45f /* seconds of game time */
#define PFDOOR_ASKED_AGAIN 0.25 /* seconds between two asks that still give a motion */
#define PFDOOR_FASTEST 12.0f /* m/s: more is a placement or a carry */
#define PFDOOR_TRACKS 16u /* components one player's motion is kept for: those of the room they stand in */
typedef struct {
    const void *component;
    double at;
    float place[3], v[3];
    int moves;
} pfdoor_track;
static struct {
    pfdoor_track tracks[PILOT_SLOTS + 1][PFDOOR_TRACKS];
    unsigned asking; /* whose door is being asked, 0 nobody's */
    int on;
} pfdoor_ahead;
static void pfdoor_ahead_arm(void) {
    char text[8];
    const DWORD n = GetEnvironmentVariableA("X4MP_DOORS_AHEAD", text, sizeof(text));
    memset(&pfdoor_ahead, 0, sizeof(pfdoor_ahead)); /* no motion across a session's begin */
    pfdoor_ahead.on = !(n == 1 && text[0] == '0');
}
/* Player 1 on foot, else NULL. X4 asks for them itself; here it is only asked where they will be. */
static unsigned char *pfdoor_first(void) {
    return pfdoor_ahead.on && pfoot_state == PFOOT_WALKING ? pslot_p1 : NULL;
}
/* Notes where the walker of `tracks` is at `now`, and says whether they will stand at the trigger in a moment. */
static int pfdoor_comes(pfdoor_track *tracks, const void *component, double now, const float place[3],
                        const float box[14]) {
    pfdoor_track *t = NULL, *oldest = tracks;
    float ahead[3], fast = 0;
    for (unsigned i = 0; i < PFDOOR_TRACKS && !t; i++) {
        t = tracks[i].component == component ? &tracks[i] : NULL;
        oldest = tracks[i].at < oldest->at ? &tracks[i] : oldest;
    }
    if (!t) {
        t = oldest;
        t->component = component;
        t->at = now;
        t->moves = 0;
        memcpy(t->place, place, sizeof(t->place));
        return 0;
    }
    if (now != t->at) { /* several triggers of one component in one step: the motion of the first ask */
        const double since = now - t->at;
        for (unsigned i = 0; i < 3; i++) {
            t->v[i] = (float)((place[i] - t->place[i]) / since);
            fast += t->v[i] * t->v[i];
        }
        t->moves = since > 0 && since <= PFDOOR_ASKED_AGAIN && fast <= PFDOOR_FASTEST * PFDOOR_FASTEST;
        t->at = now;
        memcpy(t->place, place, sizeof(t->place));
    }
    for (unsigned i = 0; i < 3; i++) {
        ahead[i] = place[i] + t->v[i] * PFDOOR_AHEAD;
    }
    return t->moves && pfdoor_in_cylinder(ahead, box);
}
