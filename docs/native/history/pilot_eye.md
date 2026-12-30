# Pilot eye: history

What was found, and why the code is the way it is. The module: `players/camera/pilot_eye.h`, a part of the
presentation scope (`players/slots/pilot_present.h`). Newest last.

## What X4 does for its own player (9.00)

0x716670 connects the player to the cockpit room's player slot (filter TemplateConnectionFilterByIsPlayerSlot), and
its U::FirstPersonController (component +0x200, vtable 0x2c3eec0) holds the eye there: the ship's UI-anchor connection
of the control position's group (con_uianchor, group pilotcontrol) expressed in the room. 0x75d110(ship, out, room,
&position) computes exactly that transform (filter TemplateConnectionFilterByIsUIAnchor, then
GetTransformRelativeTo); 0x8e8450 places the HUD's anchor with it. A save shows it: the player of a scout sits at
(0, -0.0383, -0.1493) in its cockpit room = con_uianchor - con_cockpit of ship_arg_s_scout_01.

The camera in cockpit mode is the anchor's origin (Camera::GetOffset 0x97a300, mode 0, player in its cockpit:
0x9fc670 / 0xd7d2e0 skip the head offset), composed up the LIVE chain (0x3db8a0: each link's Positional vfunc 648
0x7461c0 = its movement controller's slot 6); the HUD's anchor and the render walks go through the PUBLISHED view
cache (+0x28 of a bank's entry: a pointer to the link's local PosRot). X4's composition of PosRots (16 floats:
translation, then three rows; row vectors) is computed in all four lanes as its SSE code does (0x3dde10, 0xd81ec0).

## Nov 2026: the eye behind the seat

The scope (pilot_present) re-points the canonical player's parent to slot k's room but kept its local pose, slot 1's
seat in slot 1's room. For the same ship model that is slot k's seat too; for another it is not: ship_arg_s_fighter_01
has its UI anchor at (0.006, -0.0707, 0.2384) in its room, so slot 1's scout pose put the eye 0.39 m back and 3 cm up,
behind the pilot seat (a dark wall with a lit edge, the HUD right).

The correction, in the scope only, every byte back at its exit:
- D = slot k's seat after the inverse of slot 1's seat, both from 0x75d110, taken once per tick outside any scope
  (canonical state, simulation random word held); refused unless slot 1's player sits in its ship's room or the ship
  itself and both seats are rigid. D = identity (the same model) changes nothing at all.
- live: the canonical player's movement controller, when it is a U::FirstPersonController, gets a copy of its vtable
  whose slot 6 answers X4's own pose with D applied (one CAS each way); another controller class is left alone and
  named (`eye_controller=vtable:count`), and nothing is applied.
- published: the view cache entry of the bank this thread reads points to a block holding the published pose with D
  applied (the original pointer back at the exit; a block the engine replaced meanwhile stays the engine's, counted
  lost).

The player's pose relative to its seat stays X4's in both: the controller's own offsets, any head movement, the w
lanes. Nothing outside the scope sees it, and the simulation never runs in it.

Slot 1 on foot (pilot_foot): the canonical player stands in a station room, and its pose there means nothing in slot
k's room. Then the presented pose is slot k's seat itself (stage "seat", from 0x75d110 for slot k's ship only), the w
lanes X4's: client k's eye stays at its own seat while slot 1 walks.

Slot k on foot (pilot_foot_slots): the presented pose is P_k's own FirstPersonController pose (the room P_k is in is
the scope's parent: its seat's, or the one it walked into), live and published (stage "walk"). 0xd81ec0 on P_k's FPC
reads only that FPC's fields once its first update ran, so nothing simulated is touched.

## 12 Nov: slot 1 standing in its own cockpit

Slot 1 walking inside its own ship keeps the cockpit room as its parent but holds no control position (0x716e20
writes the position "none", the global 0x6d113d0), so there is no seat of its own to compare with. In a run slot 2 sat
down while slot 1 stood in its cockpit: `skip:no_seat`, client 2's eye left where it was. Now slot k's seat alone, as
for a station room.

## 14 Nov: client k's view swaying with player 1's mouse

The pose with D applied is X4's own player's pose, and that pose carries its head movement: the FirstPersonController
turns the head of a seated player with what its own ship does (the lean of a spacesuit that turns: FPC +0x2b0, up to
0.13 rad for a full mouse deflection). So client k's view and HUD swayed with player 1's turns while its own suit lay
still (both players in suits, player 1 steering by mouse; the same camera rotation read on both clients, local camera
+0x60, following player 1's cursor). A slot's own head movement is not simulated (its FirstPersonController runs only
while it walks), so client k's eye rests at its seat: stage "seat" by default (`peye_own_seat` = 1). 0 keeps the D
pose, which only the tests use.

## 15 Nov: the other view bank

X4 keeps two banks of every component's view cache. A reader takes its index from 0x38f4ee0 when its thread carries
the MoveWorker's TLS flag (the render walks) and from 0x38f4eb4 when it does not (0x979f0e: every reader on the frame
thread); between two swaps the two indices name different banks. The scope is opened on the frame thread and replaced
the render bank's entry only, so X4's own readers inside the scope still saw the canonical player's real pose: the
cockpit HUD takes the camera's rotation from U::Camera::UICameraBridge (vfunc 3 0x978750 -> 0x979ef0, from the UI's
frame at 0xb2bc24, and the export GetCameraRotation) and turns its elements against it, and on client k it got player
1's head movement (the roll of its lean, 0.103 rad at a held roll key) while the picture came from slot k's seat. With
two clients, client 2 idle and player 1 rolling, pitching and yawing by script: client 2's HUD group slid up to 50 px
and came back seconds after each key; its background did not move. A breakpoint at the query showed render index 1,
frame index 0, bank 1 holding this module's block and bank 0 X4's with the roll in its rows.

Fix: the other bank's entry gets the same pose, built the same way from what that bank publishes, and its own pointer
back at the exit (a block the engine replaced meanwhile stays the engine's, counted lost with the first). Status
`eye_main=`.

## 15 Nov: the HUD's anchor scene

X4 moves a seated pilot's head with the ship's turns: the player's own pose leans (its FirstPersonController, up to
0.13 rad), the camera sits on it, and the cockpit HUD must not lean with it. The HUD hangs on the camera's anchor scene
(camera +0x778: a U::Scene under the player, movement controller U::UIAnchorController, vtable 0x2ad0c20), and that
controller answers the inverse of the head movement, so the scene stays fixed to the cockpit.

This module presents the player at slot k's seat without any head movement, but the scene still published the inverse
of player 1's: on client k the HUD turned against a lean the picture does not have. With two clients, client 2 idle and
player 1 holding a roll key by script: the player's published rows (0.995, -0.103, 0), the scene's (0.995, +0.103, 0) in
both banks, the HUD group up to 50 px off; the same with pitch and yaw, back to rest some seconds after each key
(reported as the camera warping with the other player's steering). The UI's own rotation query (0x978750, asked every
frame at 0xb2bc24) answered 0.103 rad of roll there; with the scene at rest it answers 0 and needs no change.

Fix: in the scope, for a pose held at a seat or at slot k's own walk, the scene's published pose in both banks is the
identity (what it publishes at rest; the w lanes kept), the engine's own pointers back at the exit. The D pose keeps
X4's scene. Display only. Status `eye_anchor=scopes`.

## 24 Nov: no eye for the frames after a room move

X4 moves a walking slot's player between rooms as it walks (pilot_foot_body), inside a tick. Until 24 Nov every later
scope of that tick compared the rooms with the tick's keys and had no eye (nor the walking camera): client k drew X4's
own player's pose in slot k's room for those frames, its camera at slot 1's seat. Seen as flashing in a two-PC game: 10
and 12 scopes without the eye exactly at slot 2's two room moves, the first its step off the fighter's cockpit onto
the pad right after the get-up. Walking, the presented pose is the FPC's own in the room P_k is in now, which is the
scope's parent, so the tick's keys of the two rooms say nothing about it. Now a walk keeps its eye through a room move
(counted `eye_walk=rooms`); a walker that stopped walking since the tick's update gets none (counted stale).

## 27 Nov: L and XL ships (the seat's own target)

Where the ship has no UI anchor for that control position (an L or XL ship: its seat lies in its bridge, a component of
its own), X4 places its player's camera at the UI anchor of the seat's connection target: 0x716670's tail finds the
connection (0x455f90 on the ship: the target is the ship; else 0x771430 on the room the player is in: the target is
that room) and 0x7173f0 / 0x717a90 take 0x75d110(target, out, the player's room, its control position). The ship alone
answered nothing for the Argon destroyer (ship_arg_l_destroyer_02_a, bridge bridge_arg_l_01): `eye=skip:no_seat` every
tick, client 2's camera at X4's own player's scout pose low in the bridge. So when the ship answers none, the seat is
asked of X4's target (pilot_foot_slots `pfslot_seat_lookup`, the same lookup as the chair and the stand-up), counted
`eye_target=`. A seat the ship answers (scouts, fighters, corvettes) is unchanged.

## 26 Dec: one picture from the wrong place when player 1 changes room

Player 1 got up, left in the suit or got a new ship: player 2's PC drew one picture of its own cockpit from metres
behind the seat, with its display in place over it (test games of 0.29.4 and 0.29.5, the same steps in both: 257, and
514 and 954 of the world behind a Resync). In each of these steps ten scopes had no eye, one step's worth of the 606 in
60 steps. The scope compared slot 1's room with the one noted at the tick's update, as D needs it, and gave up; the
picture then had player 1's pose (11.5 m along its new room) in player 2's cockpit. The product presents slot k's own
seat, which nothing of slot 1's is in, so that mode no longer asks for slot 1's room. Slot k's own room is asked as
before.

Status (PILOT_INPUTS present row): `eye=stage/scopes/poses/lost/dx,dy,dz` (stage: on, same, seat, walk, skip:...,
off:...; dx..dz: D's translation in slot k's room, metres), then when non-zero `eye_main= eye_target= eye_anchor=
eye_walk=rooms/stale eye_controller=vtable:count`.

## 30 Dec: the HUD's inner holder rests too

Two players of one game told it (0.29.6.2): whenever player 1 changed his seat the interface of the others was larger,
smaller or gone. X4 hangs HUD, menus and map about 0.3 m in front of the eye on two holders, the camera's anchor scene
and in it the screen positions (Universe +0x470, in a cutscene +0x478). Both have the class U::UIAnchorController and
ask X4's one player where to be. While he sits both are at his seat's place. While he stands the scene takes the
camera's own offset (camera +0x590) and the inner one publishes what undoes it: on his own PC nothing is left.

The canonical player is player 1 on every PC, the camera is this PC's. The scene has rested in the scope since 15 Nov;
the inner one did not, so from player 1's getting up to his sitting down it undid an offset that was no longer there.
Read in X4's code, not yet seen in a game when this was written: the row's numbers decide it.

Fix (`holder_rest`, X4MP_HUD_HOLDER, on by default): in the same scopes and banks the inner holders publish the identity
with X4's w lanes, on the frame thread and on the picture helper. Only from the inside (camera mode 0): in an outside
view the inner one rests by itself. Display only. HEAD_OWN row `hud_holder=on/looks/off/most/lost`, `hud_holder_at=`; with
X4MP_HUD_HOLDER=0 they are only counted. `hud_holder_out=looks/off/most` looks at them in an outside view too and changes
nothing.
