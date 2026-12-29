/* Timed sweep, kept C part (both builds): the hook's page and the patched entry bytes (c_kept.h writes
 * them). */
static unsigned char *tsw_page;
static unsigned char tsw_patched[5];
/* This thread writes a part of a save in the main thread's place (x4/save_lanes): its reads are a save's. */
static _Thread_local int tsw_saver;
