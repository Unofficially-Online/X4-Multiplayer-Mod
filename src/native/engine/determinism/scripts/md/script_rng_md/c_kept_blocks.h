/* Script RNG MD checks, kept C (both builds): the three calls' original and patched 16-byte blocks
 * (`unsigned __int128`, which the Rust interface does not pass; the tests read them). */

/* Another module's rule: 1 = this listener of a raised cue event must not hear it (a course is one client's
 * own; a guest's own load). */
#ifdef SCRIPT_RNG_OWN_PLATFORM
static int md_timed_silent(const unsigned char *listener) {
    (void)listener;
    return 0;
}
static int md_timed_held(const unsigned char *cue) {
    (void)cue;
    return 0;
}
#else
static int
mpp_course_silent(const unsigned char *listener); /* players/missions/mission_owners.h, behind this file */
static int mpp_mod_signal_deaf(const unsigned char *listener); /* x4/mission_owners/mods.h */
static int md_timed_silent(const unsigned char *listener) {
    return mpp_course_silent(listener) || mpp_mod_signal_deaf(listener);
}
static int mpp_hold_back(unsigned kind, const unsigned char *cue); /* x4/mission_owners/hold.h */
/* ...and 1 = this due check was put back for the next step: behind a load its player does not sit yet. */
static int md_timed_held(const unsigned char *cue) {
    return mpp_hold_back(1u, cue);
}
#endif

static unsigned __int128 md_timed_original[MD_TIMED_SITES], md_timed_patched[MD_TIMED_SITES];
