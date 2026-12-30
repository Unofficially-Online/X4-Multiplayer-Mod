# Head own: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/head_own.h`. Newest last.

## 3 Dec and 7 Dec: another player's flying moved this player's map

First seen on 0.25.1 (3 Dec), confirmed on the 0.26.3 line (7 Dec) in a two-player internet game: with player 1
parked and its map open, the map moved and scaled while player 2 flew (sharp turns, boost, travel drive). X4's game
option "Head Movement Intensity" decided how much (config.xml `cockpitcamerascale`, 0..1, X4's default 0.5; the
global 0x2f4b9c8). See also docs/PLAYTEST.md, "Player 2's flying and player 1's map, through the cockpit head".

## What X4 does (9.00, pinned)

- A seated player's head sways with a U::CockpitHeadCameraMovementController (class 7, vtable 0x2bae898) on the chain
  of the player camera (Universe +0x3d0, then the camera's chain at +0x20; see pilot_walk_camera).
- Its pose (slot 49, 0x988af0) comes from the PlayerController it was made for (link +0x90): that controller's
  pathing state (slot 68: the bank at g_PathingStateBufferIndex, +0x60 and +0x70) and the travel and boost shakes it
  owns (Shaking links made with it by 0x987b20, weighted by the controller's 0x60 and 0x1c8), all scaled by the option.
- 0xd895a0(controller) makes one when the camera holds none and X4's player sits in the ship it controls (Player slot
  906 with 0), and puts it on this client's camera for that controller. It is called from a ship's take of control
  (0x4500a0 -> 0xd83550 / 0xd83ae0) and from the player's seat and camera changes (0x71a560, 0x71abd0, Player slot
  217, the load).
- A PlayerController's end (0xd84730, the call at 0xd849e3) drops the camera's FIRST class 7 link (0xd89840),
  whoever's it is. 0x9828a0(camera, link) takes a link off the chain and frees it (0x675f50).
- The head's pose reaches the UI's camera (U::Camera::UICameraBridge slots 2 and 3, which take every head and shake
  link off: since native_gate_fpc_base the eye has none, so the UI moved instead; see fpc_base), the eye of a walking
  player (Camera::GetOffset 0x97a300 applies the chain off a seat) and the zoom (0x97c140 reads the first link's pose).

## Why it went wrong in a session

In a session X4's player is slot k's P_k inside slot k's scope, and slot k's PlayerController C_k is made and ended
there (its take of control at every sit-down, its release at every stand-up, a dock, a death, the session's end), on
every client and against that client's camera (pilot_slots). So on client 1, slot 2's stand-up dropped player 1's own
head (C_1's), and slot 2's next seat made one for C_2. With player 1 off its seat (walking, docked) when slot 2 sat, the
head made was C_2's at once, and it was kept when player 1 sat down (a head was already there). From then on client
1's camera swayed with player 2's ship, as strong as the option says. Client k (2..N) the same way with every other
slot's seats.

## The fix: two hooks and a sweep

- 0xd895a0's entry: the head is made for a slot's player: the slot of the scope open on the frame thread, else the
  slot whose controller it is, else X4's own player's (slot 1: outside every scope X4's player is slot 1's on every
  client). When that slot is not this client's own, X4 makes no head on this client's camera (`skipped`); else X4's
  function runs (`made`).
- 0xd89840 at a PlayerController's end (the controller from 0xd84730's entry, pilot_slots' `pslot_ending`): that
  controller's own head link goes off if this camera holds it (`dropped`); the others stay (`kept`: the camera held a
  head, not this controller's). Called otherwise (a camera's making, 0x71a560): X4's rule, the first class 7 link
  (`plain`). The links are walked and unlinked with X4's own calls (IsOfClass slot 3, the next link slot 20,
  0x9828a0), as 0xd89840 does.
- The sweep, every gate tick outside every scope: a head on this client's camera made for another slot's controller
  (the load's, made before the hooks: on client k X4's own player's, slot 1's) goes off with 0x9828a0 (`swept`), so
  client k's camera gets its own slot's head at that slot's next take of control. A head of no known controller is
  left as it is.
- Presentation only: the camera and its chain are this client's; the simulation reads neither (the canonical
  player's base is its seat, fpc_base). It costs nothing: a head is X4's own player's, as in single player.
- Pins at the arming: 0xd895a0's first 0x40 bytes (of 0x29a: a pinned allocation site lies further in), 0xd89840 and
  0x9828a0 whole. Both hooks are checked every gate tick (lost: stop reason 263) and restored at the stop. Another
  module's pin of these functions sees X4's own bytes through `hown_pin_view` (fpc_base's `fpcb_pin_hash`).

## 24 Dec: a head's draws are taken back

Two games of 14,000 and 5,800 steps stayed equal, but player 1's client had drawn two numbers more in two places: its own
ship's warp out of a dock (7 against 5) and the dock's DetachShipFromDockEvent (3 against 1). At the end of an undocking
(0x5423c0) X4 gives its own player's ship a new PlayerController; with the camera in the cockpit view (camera +0x868 = 0)
its constructor calls 0xd895a0, and the head's Shaking links (0x987b20) draw one number per swaying axis for their phase
from the thread's word: two. This module lets only that client make the head, so only that client drew them.

What draws behind the head in the same scope takes other numbers on that client. In the warp four draws did (measured:
the display draws of that step found the word after draw 1 on client 2 and after draw 3 on client 1; both drew four
more): a ship's OnWarpEvent (0x7ce400) first takes the ship off its dock, which makes the head, and then asks
0x835b80 for a free place, whose two draws are the direction it is pushed to when the place is taken. So a script's warp
of a docked player's ship (Scripts::WarpAction) onto a taken place would have put it metres apart on the clients; in both
games the place was free and nothing parted. In the dock's event the one shared draw comes before the head (read), but
the push angle of a dock without a launch speed of its own (0x5423c0's last part) would come behind it.

So with the module on, the thread's word is put back when the head is made (`dice` counts them). The phase itself still
differs from head to head, as in X4.

## 24 Dec: a camera hung on a slot's own player object

A crash report: player 2 on foot in its flying ship; X4 read address 0 at 0x3dde8b for the interface's places on the
screen. X4's log of that step: a second request for INPUT_CONTEXT_CAMERA_COCKPIT by the PlayerController, and a camera
hanging on player 2's own object, which had no published parent.

- The camera in use hangs on X4's own player's object (slot 1's) on every client; the presentation scope lends that
  object the slot's room. Inside slot k's scope the universe's player is P_k.
- X4 prints that line for these names in two places. A new player object (0x6fa8e0) prints it between two others,
  CAMERA and PLAYER. Alone it comes from 0x71abd0, called when the camera in use is hung on something else: the new
  thing is the universe's player, the old one is not, and the cockpit's keys were active already. So the view was the
  cockpit, on P_1, and went to P_2 (this assumes that the line stood alone in the report).
- That is X4's way back to the cockpit (0x9f9fe0) inside slot 2's scope. Eleven functions of X4 ask for it, and this
  module judges four of them. Who asked in the report is not known. In the cockpit view the player's Move asks
  only while a scene with a letterbox, not a cinematic one, is active (0x10f2110, the manager's +0x48).

The cure is not here but in perf/space_guard/view_player.rs, at the two calls of which all of them pass one (0x8e7730, or
SetAnchor straight while a full-screen scene runs: the manager 0x3d19900, +0xb0): the camera is hung as X4
does it outside every scope, on X4's own player. Only with the universe's player set for that call do the keys' context
and the listener at the thing looked at follow. The row names the asker (`sv_by`).

## 19 Dec: the cinematic camera key, the live stream's twin

The owner's report: "live stream view shows for both players instead of just one". 0.27.1 judged the live stream's UI
call (0x9fb870, site 0x9fb8f3), not the cinematic camera key's (input action 0x161 -> 0x9fb6e0), which the UI replay runs
on every client too: another player's key ran this client's UI controller and reset this client's camera zoom.

- The sixth judged site is the key's controller load, 0x9fb737 (634655: 0x9fb857). Read from both images: from the load
  to the zoom's call (0x71b0b0) the two functions are the same bytes but for the register rdx is reloaded from and the
  call's rel32; the player is in rdx at both loads (Universe+0x230); the code past the zoom's call is the same distance
  away (0x1b) and reads no register the skipped calls may change before it writes it.
- So the stream's stub judges it: a second copy with its own counts, so a live game tells the two apart. HEAD_OWN row:
  `activate=skipped/kept` next to `stream=`; a refused site is `tele_why=activate`. All six sites or none, the same
  switch (`native_gate_head_own_teleport`, on).

## 26 Dec: a head outlived its controller (a players' crash on 0.29.4)

Both players' X4 ended in the same step with an access violation at 0xea75e1 reading 0x60: the pose of a cockpit head
(0x988af0, slot 49) asked its PlayerController for its turn (slot 68). The controller had ended: X4 puts the base class's
table in (so slot 68 is 0xea75d0 and not 0xd8b9b0) and clears its pathing state (+0x30, 0xea5230), then frees it. The head
is a plain pointer to it (+0x90), so X4 takes the head off at the controller's end (0xd849e3 -> 0xd89840).

This module does 0xd89840's work and looked at 64 links; X4 has no bound. New links are put in front, a hit adds a shake,
so in a long fight the head stands behind them. From the crash rows (stack between the pose's buffer and the fault at 0x40
a link) the chain was about 165 links long on one PC and 171 on the other. The head was not found, nothing counted it, the
next picture read it. It needs no second player.

Now the walks go to the chain's end (65,536 links are a guard against a loop), here and in perf/camera_guard, which had
the same bound when a picture helper is open. At its end a controller loses every head. HEAD_OWN row: `links=` the longest
chain seen, `cut=` walks that ended before the chain did (0, or a head may have stayed unseen).

Before X4's pose of a head (fpc_base's hook on slot 49), whatever the mode: a head whose controller is gone loses it, and
X4 sways it with none, which its pose allows (it tests +0x90 before both uses). Gone is: no pathing state at +0x30, or a
table that is neither the PlayerController's nor a slot's copy of it. `pose=` in the row counts the poses asked and, behind
the stroke, the heads that had to be parted: 0, or a head outlived its controller by a road nobody knows yet.

Player 1's head on player 2's PC, found in the same reports: player 2 teleports, and inside its scope the way back to the
cockpit hangs the camera with player 1 lent to X4 as the universe's player (perf/space_guard/view_player.rs, 24 Dec). X4 then
asks for a head for that player's controller, and the maker's rule put the open scope before everything else. Four of ten
players' logs of 0.29.4 have such a head, always from an own teleport on while player 1 sits in a ship. Now the
controller's slot goes before the scope, and while player 1 is lent X4 acts for player 1. A slot's new controller is in no
record yet: it stays the scope's, also when it stands on player 1's last ship.

The sweep never ran in a game. It stood in the gate's tick under 'only on the frame thread', but the gate's tick is on X4's
main thread and the frame thread is another one by definition: swept=0 in every log, and its test called it by hand. Now it
runs in the frame's own call and takes dead heads too (X4 makes no new head beside one). At a controller's end its heads on
the chain that the walk camera has taken off for a scope lose it as well. HEAD_OWN row: `sweeps=` (0: the sweep does not
run), `dead=` heads without a living controller taken off or parted.

## 30 Dec: a change of seat turned everybody's look back

X4 ends every stand-up (0x716e20) and every sit-down (0x716670) with its cockpit key's reset 0x9fbef0: the look round, the
outside view's place and distance and the zoom of its one camera go back to their start. Both run on every PC for every
player, so each change of anybody's seat did that to this PC's camera: seen best in an outside view, which jumped back.

`own_look` (X4MP_OWN_LOOK, on by default) judges both calls by the slot whose scope is open (none: slot 1), as
undock_screen judges the stand-up's UI event behind it: X4's own reset for this client's player, for another one only his
zoom goes to 1 (player +0x6db8), which X4 sets on every PC. Installed at the first tick beside the teleport's sites:
pilot_helm looks at the whole stand-up when it arms. Row: `own_look=on/own/held/why`.
