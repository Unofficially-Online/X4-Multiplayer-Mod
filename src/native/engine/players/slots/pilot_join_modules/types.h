/* ---- The m5 record ---- */
/* 3 (6 Dec 2026): what a continued session's slots still start at (pstart); 4 (27 Dec 2026): vehicle_until;
 * 5: the name of the order a create of the queue made, or vehicle_suit; 6 (28 Dec 2026): both, or vehicle_suit with
 * dropped and drop_from; 7 (28 Dec 2026): all of them */
#define PJOIN_M5_VERSION 7u
typedef struct {
    uint32_t leased, count, empty;
    int32_t group;
    uint64_t runtime[PFIRE_GUNS];
    unsigned char flag[PFIRE_GUNS], foreign[PFIRE_GUNS];
} pjoin_fire_tx;
typedef struct {
    /* armed: 1 death, 2 fire, 4 foot, 8 foot slots, 16 UI replay, 32 native hit claims, 128 room attention */
    uint32_t version, armed;
    uint32_t death_delay, death_suit, death_dead, death_released, death_retired;
    uint32_t missiles, foot_state, walking;
    uint32_t vehicle_suit; /* player 1 flies a spacesuit (pveh_in_suit); players 2 to 8: death[].out */
    /* player 1: until which step another vehicle is expected (asked for a spacesuit, not in it yet), and
     * until which one they may walk into a ship behind a spacesuit (pilot_death/c_kept_vehicle1.h) */
    uint64_t vehicle_until[2];
    /* who fell out of the game by T, and the first proposal tick without their row: the first permit of a
     * joiner names them all as if it had happened then, and their keys were released once more in T+1 */
    uint64_t drop_from[PILOT_SLOTS];
    uint32_t dropped;
    uint64_t runtime[PILOT_SLOTS];
    pdeath_slot death[PILOT_SLOTS];
    pjoin_fire_tx fire[PILOT_SLOTS];
    uint32_t q_count, q_applied[PILOT_SLOTS];
    uirep_q_alias q[UIREP_Q_ALIASES];
    /* [k-1]: slot k's start place still pending (an absent slot's; players/slots/pilot_start.h) */
    pstart_slot start[PILOT_SLOTS];
    /* [k-1]: slot k's post by name ('' none; slot 1's: foot_state) */
    char post[PILOT_SLOTS][PSLOT_POST_NAME_MAX + 1];
} pjoin_m5;

/* ---- The joiner's received state ---- */

/* The record travels as its bytes in hex: its layout is part of the wire between two clients of one build. */
static pjoin_m5 pjoin_m5_rx; /* m5 */
