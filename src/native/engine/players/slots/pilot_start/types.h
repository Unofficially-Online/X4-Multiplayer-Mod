/* Pilot start, types: the start window's lag, shared by the C module and its Rust shell
 * (players/slots/pilot_start.h).
 * History: docs/native/history/pilot_start.md */

#ifndef LOCKSTEP_PILOT_START_TYPES_H
#define LOCKSTEP_PILOT_START_TYPES_H

#define PSTART_LAG 2u /* ticks into the window: the walking hook is live by then (pfslot_pass from take on) */
#define PSTART_ACTIVITY 1 /* a player's activity "travel" (ui_replay UIREP_ACTIVITY_TRAVEL) */

#endif /* LOCKSTEP_PILOT_START_TYPES_H */
