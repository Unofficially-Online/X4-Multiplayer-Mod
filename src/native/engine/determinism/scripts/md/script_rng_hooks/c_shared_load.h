/* Script RNG hooks, part: which cues do not hear what a load raises.
 * A load tells the scripts that a game was loaded and that the player was made, and X4's own set-up script
 * then signals 'set up' to those that wait for that. A guest who joins a running game loads alone, so what a
 * script does at any of them happens on their PC alone. session/join asks for it (`on`, the option
 * native_gate_join_mute_mod_load) and puts the question from the package's load to the admission; 1: this
 * cue hears no event but another cue's, and goes on waiting. What the session had due comes after the
 * admission. The events are kept from it in script_rng_cue_muted, the set-up signal in md_timed_silent. */
static struct {
    int (*volatile deaf)(const unsigned char *cue);
    volatile LONG64 unheard; /* cues' events not heard */
    volatile LONG64 signals; /* ...nor a signal of X4's set-up script */
    int on;
    uint64_t made;                /* the step our build last put a body into a room, and one; 0: none */
    volatile LONG64 made_unheard; /* cues' checks of 'player made' then */
} script_rng_load;
/* X4 says 'player made' when a player comes into a room and had no place before: once a load, X4 has one.
 * Our build puts the others' bodies into their rooms so (players/on_foot/pilot_foot_body), at their first
 * seat and again each time everybody sits, and a mod that sets itself up at that word did it again at each:
 * its tables emptied in a running game. No cue hears the word in that step nor in the one behind it; a load's
 * own is heard. */
static void script_rng_player_made(void) {
    script_rng_load.made = stats.issued + 1;
}
static int script_rng_made_now(void) {
    return script_rng_load.made && stats.issued + 1 - script_rng_load.made <= 1;
}
