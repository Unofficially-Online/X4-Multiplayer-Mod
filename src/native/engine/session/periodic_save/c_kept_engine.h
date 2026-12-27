/* Periodic save, kept C part: the engine's checks and X4's save call (join's pins, X4's countdown,
 * IsSavingPossible). The C module's only (it includes this file at its old spot); with the module in Rust
 * both are Rust (rust/engine/session/periodic_save/engine_check.rs, c_api.rs). */

/* The engine's side of the boundary; tests put their own in. */
static int psave_checks_native(char *why, size_t capacity) {
    if (!join_pins_check(why, capacity)) {
        return 0;
    }
    if (*(volatile int *)(X4P(JOIN_SAVE_COUNTDOWN))) {
        snprintf(why, capacity, "engine_save_pending");
        return 0;
    }
    /* X4's answer is a code (1 = yes), kept in the row as is_saving_possible_<code>: 5 no player, 6 somebody is in
     * X4's one conversation, 7 one is about to begin, 8 an animation camera on X4's player (a sit-down or stand-up
     * still playing), 9 a cutscene, 10 a question on this PC's monitor (never with the Rust part: save_question). */
    {
        const unsigned possible = join_save_possible();
        if (possible != 1u) {
            snprintf(why, capacity, "is_saving_possible_%u", possible);
            return 0;
        }
    }
    if (*(volatile unsigned char *)(X4P(JOIN_SAVE_MODIFIED))) {
        *(volatile unsigned char *)(X4P(JOIN_SAVE_MODIFIED)) = 0; /* as the join save */
    }
    return 1;
}
static int psave_save_native(const char *file, const char *title) {
    return join_save_with_tls(file, title, psave.mw_tls);
}
