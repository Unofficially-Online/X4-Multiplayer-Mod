# Pilot start: history

The module: `players/slots/pilot_start.h`. Newest last.

## 6 Dec: every player resumes where it was saved

A save must resume every player exactly where it was. Live, player 2 saved out in its suit sat in its fighter again
with the suit left floating, and saved standing in the ship it had claimed it sat in its fighter again.

- suit: the slot's hull is the saved suit itself (the launcher's milestone writes it so), so its first seat is in
  it, at the suit's saved place. Left to say: the slot is out in its suit (out 2) and which ship it left (the way home
  and the board need it; the saved ID, reversed). Event "suited", as after an airlock: its oxygen and its HUD.
- foot: the slot's hull is its own ship. Its first seat there is untaken, as the suit's board makes it (no
  controller, the ship's NPC pilot keeps its chair, the bodies leave it alone). Once the window is open it stands up
  without X4's placement and is put into the saved room at the saved place, as the board does it (pilot_teleport):
  the upward pointer, the walk room, X4's own room handler `0x55d2a0`. Event "board". It waits two ticks into the
  window, because the walking hook is live only from then.
- post (the same day): at a secondary post aboard another ship of its faction, it is put on foot in that ship's room
  as above, then at the post in the same step, as its seat click does. Its own ship stays its ship. A ship it may not
  sit in any more, or a post this X4 does not have: it stands there.

What the save named may be gone (the room, or the hull is no suit): the slot keeps its seat, event "nostart". A
joiner takes what is still pending from its join package (pilot_join_modules, m5).

## 7 Dec: the player was not in the universe while it walked

A player standing in a station from a save was not in the universe for X4: MD's distanceto failed at every step and
GetNPCBlackboard said it did not exist. A seat that is taken gets the "in the universe" mark (Component `+0xd1`) with
its body; this seat had none. The start now marks the player as placed before the room handler's events.

## 25 Dec: a load put a player into a stranger's ship

A player's report: behind a Continue player 2 stood in a ship steered by the game, was carried off in it, put out where it
docked and stuck there. Read in their logs: the save's place was the room of that ship, and nothing asked whose it was; the
start only asked whether the room exists.

- The ship that holds the room (the first one above it, not the station it is docked at) must be a player's: X4's player
  faction or a player's company. A station's room is taken whoever owns it. Not the ship's movement: a player who walks in
  its own carrier with a captain at the helm comes back there.
- The place must lie in the room's own box (X4's half sizes and centre; a room without a radius says nothing and is taken) or
  at most 25 m outside it: rooms of a dock lie in each other, and a walker counts for a while as in the one beside.
- Else the slot is in its own ship's pilot seat, as before when the room was gone. That seat was made for somebody who
  stands up at once and left the ship's NPC pilot in the chair, who flew it away with the player in it. The NPC is told to
  leave now, as at any seat at the controls. Events "roomgone", "shipgone", "stranger" or "outside", then "nostart"; "stood"
  when the player is where it was. The probe writes PLAYER_PUT for each and one chat line for a player put into its ship.
- The launcher leaves such a place out before anybody loads (put_back in the continue block); this is the same question
  once more, in the step, for what the launcher does not see.
- 0.29.3 asked a STATION's owner, too, against the first of these lines: the class pfslot_ship_of looks for (0x70) is whatever
  can be controlled, a station as well. Who had stood in a station of another faction sat in their own ship behind a load,
  with "stranger". Only a real ship (class 0x75) is asked now.

The same seat by the player's own word (the second /unstuck): pstart_seat_ask, from any room of any ship or station. It
goes the way of a click on the seat of another ship (pfslot_reseat), not X4's sit-down in the seat's ship, because that one
only moves the player back under its cockpit and expects it aboard; the respawn's seat works across sectors.

Typed: gate.pilot_seat_home(slot) (players/slots/lua/pilot_seat_home_lua.h). The first /unstuck puts right what is this
client's own (keys, menus, a scene) and says so to a player on foot; again within 30 seconds, the chat carries the wire kind
'home', and every client makes the call at that step, whatever its own screen shows. Player 1 has no slot seat: X4's own
"Go to Ship", told to go in any case, puts them aboard, and the chair is a click away. Row CHAT_HOME with why; no chat line
for the others. Not covered: a player without a ship of their own stays where they are and is told so.

## 26 Dec: travel mode behind a Resync or a continued save

A Resync puts every player's ship at rest (milestone.py: a ship saved at full speed flew into the void before its player saw
it). Player 1 all the same went on in travel mode: X4 writes activity="travel" into the line of the player object itself, its
import (0x6fb4d0) reads it, and its setter (0x710ed0) starts the drive. Players 2..N have no object of X4's in the prepared
save, so they stood at 40 m/s where player 1 flew at 200 (esc-02941dr-trav-p1b: player 1 travel, player 2 none, both had
it before; every player's own line in that save has the word).

- The launcher reads the word from each player's own line and hands it on beside the throttle, only for who sat at the helm
  of the ship they flew: not on foot, at a post, in a suit, nor in another ship than the saved one. Not with --keep-flight:
  there the drive itself runs on, and a second start would end it.
- gate.pilot_slot_start_throttle(slot, open, travel) notes a start of the kind PSTART_TRAVEL. At the take of the seats it is
  dropped for a player who is not there, as the throttle is: no ship flies off without its player.
- Two ticks into the window the slot goes into travel mode by the way of its own key (uirep_adapter_start in the slot's
  scope): X4's test whether the ship can, then X4's setter, on every client in the same step.
- Rows: CONTINUE_THROTTLE ... travel=1; PILOT_DEATH travel:K or notravel:K; CONTINUE_TRAVEL slot=K on=1|0.

### The same evening: player 1 had the mode, not the flight

The first paragraph above is wrong about player 1. X4's import only writes the mode down (+0x6ab4); it does not call the
setter, so no drive starts, and the drive that ran is in the engine's own lines, which the rest form leaves out. Read by the
ships' places: in trk-0295i-both both players flew 218 m/s behind the Resync, player 1 with travel mode showing. With the
start above player 2 flew 4,800 m/s and player 1 still 217 (trk-0295r-both, both logs to 2,360).

- ptrv_first (players/slots/pilot_travel/c_kept.h), from the death module's pass at the same tick as players 2..N's: the mode
  is on and no drive runs or charges, so X4's start runs for player 1's ship, as X4's setter does behind the key. The mode is
  never taken off and set again: the script behind the key (md/modes.xml) goes on as saved.
- Nothing with a drive that runs (--keep-flight), with nobody there, or without the mode; the state itself says it, the launcher
  hands nothing on.
- Rows: PILOT_DEATH travel:1 or notravel:1; CONTINUE_TRAVEL slot=1 on=1|0.
