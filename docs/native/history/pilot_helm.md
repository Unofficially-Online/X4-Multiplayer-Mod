# Pilot helm: history

The module: `players/slots/pilot_helm.h`, part of pilot_foot_slots' pass. Newest last.

## 27 Nov: player 2 flew a destroyer from inside its NPC pilot's chair

Slot 2 was given a saved destroyer whose NPC pilot sat in the chair. Player 2 flew it from inside that chair: the NPC
stayed seated, its order scripts kept the ship, and client 2's view had the NPC's legs above it. A session hull made by
MD has no pilot, so no session had shown it.

What X4 does for its own player (9.00; MD md/npc_state_machines.xml, libraries/parameters.xml):
- The chair, taken: U::ControlPositionAction's execute (`0x35b8a0`, the click on a seat or "Take Command of Ship"),
  for the pilot position (type 7: `0x8d3f60` of the pilot position), asks the component the seat belongs to for the
  entity in it: `0x456160(ship, &out, 7)` for a ship's own seat, `0x771600(room, &out, 7)` for a room's (a class 0x54
  component: an L or XL ship's bridge, its commander's terminal). None: `0x716670` seats the player. An entity: when
  the ship's current order is critical and not the player's to cancel (ship `+0x4b0..+0x4b8` orders, `+0x4e0` the
  current one: state `+0x20` == 6, its definition `+0x10` -> `+0x115` == 0) or `0x44f710` (a control entity at the
  post `0x38f4df8`) says so, the entity speaks line 0x13a3 and nothing else happens. Otherwise, for an NPC (class
  0x48): its room slot is let go (`0x55b5d0`), the player takes over that slot's reservation, and the NPC is signalled
  npcstatemachine.signal_leavechair ('npc__leave_post'): `0x622980(config +0x5300, "npcstatemachine",
  "signal_leavechair")` -> `0xd199b0` (the value) -> `0x9cb6f0` (U::ObjectSignalledEvent, 0x30 bytes) ->
  PostEvent(NPC, event, now, immediate). The player is NOT seated by that click; the next one seats it in the empty
  chair.
- The NPC's side: MD's state machine (STATE_ai_pilot_leave_post): deactivate_chair_steering on the chair, the NPC's
  order scripts aborted, busy, a walk to the control room's transporter waypoint (or a service slot within 20 m),
  hidden there when that is no NPC slot. A busy pilot is no control entity of the ship (`0x44d680` asks the entity's
  `+0x1c50(1)`), so the ship is the player's alone.
- A start, a load: the player seated by the start seat (`0x7142a0` -> `0x716670`) in a ship whose pilot also controls
  it: MD's ENTER_ai_pilot / STATE_ai_pilot_at_post send that pilot to leave_post.
- A teleport: Player::vfunc76 (`0x7052f0`) into a ship's seat refuses the seat while `0x44f2d0` finds an aipilot
  control entity; MD that hands the player a crewed ship signals 'npc__leave_post' first.
- The stand-up: `0x716e20` from the pilot position of a ship (class 0x75) signals its aipilot entity (`0x44f380`)
  npcstatemachine.signal_pilotreturntochair ('npc__return_to_post', `0x717159..0x7172d5`) before the placement. MD
  walks it back to the chair (activate_chair_steering), not busy: its order scripts run again and the ship is its. The
  same signal goes to the ship a teleport leaves and, from MD, to player 1's last ship.

For slots 2..N none of it ran: the gate seats P_k itself (P_k is no member of the component tree), MD's tests compare
with player.controlled (player 1's), and `0x716e20` never runs for P_k.

## The fix

Every step on every client at the same tick, decided in slot k's scope from simulation state only:
- seat (a seat at the controls: the session's seat at take-1, a late enrollment, a respawn, the way home; a docked
  ship's seat too, not the board's stand-up seat): the NPC in the pilot seat, else an aipilot control entity at work,
  is signalled to leave, as MD does for X4's own player seated beside it. The seat itself stays (a session handover
  cannot wait).
- sit down (the seat click and Ctrl+D of a walking slot): X4's click. The NPC in the seat is signalled to leave and the
  slot stays on foot (counted waited); its next sit-down takes the empty chair. A critical order keeps the NPC and the
  slot as they are (counted refused; the NPC's line is not spoken). An aipilot control entity outside the seat is
  signalled to leave and the slot sits.
- get up (before the placement): the stand-up's signal to the ship's aipilot entity.

Not done for P_k: the click's room-slot reservation for the player (P_k is no member of the tree, and a reservation
would reconnect it: stop 185 slot_moved); MD's own leave_post moves the NPC's slot itself.

The signal is posted outside every scope, right after the slot's scope is left in the same pass: the NPC's state
machine is everybody's script, and X4's own click posts it in the canonical frame. A joiner's rebuild of a seat its
save holds posts nothing: the save holds the NPC's state.

The NPC lookup also asks the room's seat: live, on a destroyer's bridge, X4's click on the commander's terminal with
the returned pilot there sent it away and did not seat the player; the ship's own lookup alone never finds a bridge's
commander.

## Sector loading: the clicking player's PC says who is in the seat (24 Dec 2026)

A game with sector loading on parted here. Player 2 got up, the ship's pilot went to the chair, player 2 clicked the
seat, the pilot left, player 2 clicked again. On its own PC the chair was empty and player 2 sat down. On the other PC
the pilot was still in it, was told to leave once more, and player 2 stayed on foot there for the rest of the game. The
two rows read `helm2=1/2/1/0` and `helm2=2/1/2/0`. The ship's pilot is everybody's script, but with sector loading on it
walks on each PC by itself, and X4's state machine takes the next "leave" only when its walk has ended.

So the sit-down no longer asks each PC's own world there. The PC of the player who clicks asks once, when it records the
click: the seat is free, taken, or X4 would refuse the click. The answer goes out in the click's own event, and every PC
goes by it (`phelm_sit(k, told)`):

- free: the player sits. A pilot who is still in the chair on another PC is told to leave, as at any seat just made.
- taken: the pilot is told to leave and the player stays on foot, also where the chair is empty.
- refused: the player stays on foot and nobody is told anything.

For slots 2..N the answer rides in GET_UP's value (`PFOOT_SEAT_TOLD` plus 1 to 3 in place of the seat's position), for
player 1 in two bits of its click's event (docs/native/history/ui_compslot.md). The row `helm_told=<told>/<otherwise>`
counts the clicks carried out as told and those where this PC's own world had the seat otherwise; it appears with the
first such click. The left and returned counts of `helm<k>=` may differ between PCs, since the pilots differ; who sits
may not. With sector loading off nothing is told and nothing changes.

Covered by unit tests with both worlds against all three answers; no game has played it yet.

## The first click seats (29 Dec 2026)

A player back from the spacesuit clicked the pilot's seat and stayed on foot; the second click seated him. The same in
0.29.5.6, for player 1 and player 2, in a battleship and in a courier, home by a flight or by the suit's own dock. The
ship's pilot takes the seat whenever the player gets up or goes out, and X4's click on a taken seat only tells him to
leave. That is X4's own rule, and phelm_sit had copied it.

Now a sit-down on a taken seat does both in the same step: the pilot is told to leave and the player sits. That is the
order X4 itself uses at a teleport to a ship's seat, and the order used here since 24 December where the clicking
player's PC had seen the seat free. A pilot under a critical order still refuses. So the answer "taken" above no longer
leaves the player on foot, with sector loading on or off. For player 1 the same is made of X4's own click
(docs/native/history/ui_compslot.md).

The third number of `helm=` and `helm<k>=` counted the sit-downs that waited for the pilot; it counts now those that
sent him away and sat. `helm_first=<player 1>/<players 2 to 8>` stands in every PILOT_INPUTS row.

## The captain asks for every player (31 Dec 2026)

A player of place 2: "sometimes when I am in a ship the captains chair turns when I am sitting in it and the npc captain
goes in". The server's rows of that game show two ways into it.

- Player 2 sat at the controls of a ship and hired a captain for it. 342 steps later the captain sat down in the same
  chair, and his order script began some 150 steps behind that. Nobody had told him to keep out: the signals above go out
  when a player sits down or gets up, and here nobody did.
- Player 2 got up and sat down again 1.5 and 5.7 seconds later. The captain, just sent for, had the seat as his at the
  second click. He was told to leave, and the chair turned for him with the player in it.

X4 asks at each of these moments whether the player steers the ship (MD conversations.xml, where somebody is assigned to
a post; npc_state_machines.xml, before a captain goes to his post), and means player 1. Now each question counts the ships
the players 2 to 8 steer as well, and one more is asked when the captain has come to his post
(native_gate_player_pilots.xml, native_gate_player_askway.xml). They read `.controlled` of each player, which is empty in
the step of the stand-up, before the signal to return goes out. With sector sharing a script's word to turn the chair away
from its desk is not done while a player of places 2 to 8 sits there (perf/sector_owner/helm_chairs.rs), and the same
module counts the steps in which a captain has the seat or is at work beside such a player (`sown_kx_` in PERF_NEXT).

Not cured: two people in one chair for the time the captain needs to get up, when the player's click finds him in it.
