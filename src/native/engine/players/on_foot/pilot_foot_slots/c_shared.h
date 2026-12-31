/* Pilot foot slots, part: its state that modules included before it read and write (pilot_native,
 * pilot_slots, pilot_death declare it). C in both builds; the Rust module reaches it through imports. */

static int pfslot_armed; /* armed: UI thread at arming; every neighbour reads it */
static const char *pfslot_why = "-"; /* the first failure's reason, "-" none */

/* The game time X4 begins part animations by on this thread; pfslot_chair_stands sets it back while it tells
 * a chair. NULL: the thread has none. A test gives its own. */
static double *pchair_test_clock;
__attribute__((unused)) static double *pchair_clock(void) {
    double now = 0;
    if (pchair_test_clock || !pnat_time_tls(&now)) {
        return pchair_test_clock;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return (double *)(void *)((unsigned char *)slots[0] + 0x300);
}
