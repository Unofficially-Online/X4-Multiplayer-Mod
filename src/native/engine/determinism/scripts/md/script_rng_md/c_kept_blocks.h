/* Script RNG MD checks, kept C (both builds): the three calls' original and patched 16-byte blocks
 * (`unsigned __int128`, which the Rust interface does not pass; the tests read them). */

/* Another module's rule: 1 = this listener of a raised cue event must not hear it (a course is one client's own). */
#ifdef SCRIPT_RNG_OWN_PLATFORM
static int md_timed_silent(const unsigned char *listener) {
    (void)listener;
    return 0;
}
#else
static int mpp_course_silent(const unsigned char *listener); /* players/missions/mission_owners.h, behind this file */
static int md_timed_silent(const unsigned char *listener) {
    return mpp_course_silent(listener);
}
#endif

static unsigned __int128 md_timed_original[MD_TIMED_SITES], md_timed_patched[MD_TIMED_SITES];
