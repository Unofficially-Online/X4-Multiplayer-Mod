/* session/join/join/hits.h: every client forgot the told hits and the shots' names at T: the carried stay out */
static int join_hits_forgotten(void);
static void join_pilots_rows(uint64_t tick); /* session/join/join/pairs.h: the log's rows of player 1's hands */
static unsigned pjoin_ship_adopt; /* bit i: slot i+1's ship on the session is not the one resolved here */

#ifdef X4_RUST_BRIDGE
/* The Rust saver's scratch record uses the same C type as the C saver's local static. */
static inline pjoin_m5 *pjoin_m5_buffer(void) {
    static pjoin_m5 m;
    return &m;
}
#endif
