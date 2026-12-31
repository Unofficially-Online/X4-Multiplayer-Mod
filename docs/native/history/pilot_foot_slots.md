# Foot slots (K2): history

What was found, and why the code is the way it is. The module: `players/on_foot/pilot_foot_slots.h` (slots 2..N get
up and walk, and the pilot chair). Report: reports/LOCKSTEP-ON-FOOT-20261101.txt section 10, with the death module
section 13. Newest last. Bare hex below are 9.00 RVAs.

## What X4 does for its own player (pinned 9.00)

The GetUpEvent's handler (Player vfunc 537, 706cc0) asks 716d80 (may stand up: a control position, the macro flag,
+0x6abc, a docked class 0x54 ancestor whose macro allows it) and the conversation manager (0x38ee230 +0x1a0 == 1),
then 716e20(player, 1, 0): the local camera, StopControl events, the contexts (70e0f0, 70e940), 70eee0 (a
FirstPersonController unless 9fc670 finds one: 3dde10, d7c230, Positional vfunc 829 replacing the movement
controller), the UI event, the placement (8d3f60 -> the connection type; 455f90 on the ship, else 771430 on the docked
class 0x54 ancestor; a class 0x4d target -> 7176f0 animated or 717c30 direct), the control position none (0x6d113d0)
and GET_UP_ACTION withdrawn. The FPC's first pose query (d81ec0 with +0x80 clear) runs d7cdb0: the walking bank reset,
d81d20(1) (this process's FIRST_PERSON contexts, unless 0x38f4e7c says they are requested), +0x2e0 = d7d2e0 (in its
seat: the camera on the player or a control position). d7f8d0 then walks the singleton's FPC once per frame at 9fe604.
The FPC's pose (d81ec0) reads only its own fields after the first update. The walking update never reparents the
player (no ConnectTo, 3d8420/3d8240 or Player::Move below d7f8d0, depth 4).

## K2: the steps, every one on every client at the same tick, in slot k's scope

(The scope: the player singleton = P_k, its banks swapped in.)
- K2-1: slot k's GET_UP (the key on client k, or the docked menu's Get Up claimed for slot k) rides slot k's record.
  Its replay never reaches 71bac0 (a GetUpEvent would reach P_k outside any scope): `pfslot_get_up` consumes it. Slot
  k's walking ids, FP_RUN and mouselook become slot k's replay ids.
- K2-2: the conversation manager idle and 716d80(P_k); refused = kept seated (counted kept).
- K2-3: the seat's controller released (the stock vtable back, the ship's vtable slot 1075). P_k keeps its parent (the
  cockpit room) and its controlled-object vector (9fc550 then answers none).
- K2-4: 70eee0(P_k): its FPC (Positional vfunc 829 replaces what the factory left), then one pose query: its first
  update (d7cdb0) at the seat, as X4's own player's FPC had it long before it stands. This client's FIRST_PERSON flags
  (0x38f4e7c requested = 1, 0x38f4e80 share = 0) are held for the stand-up so d81d20(1) requests nothing.
- K2-5: the placement as 716e20 finds it (8d3f60; 455f90 and the connection's record 455f20 on the ship, else 771430 and
  7713c0 on the docked ancestor; a class 0x4d target), with the routine 716e20 picks: 7176f0 when the record carries
  the get-up tag (image 0x395cac8; with the record's +0x128), else 717c30; both as X4's immediate stand-up calls them
  (flag 1: the FPC posed at the connection the routine finds for the control position). No target: it stands at its
  seat (counted unplaced). Then the control position none, the FPC's seat flag +0x2e0 = 0 (d7d2e0's answer for a player
  without one and no camera on it), P_k's +0x6a0d = 1 without its event (70ecf0's contexts are this process's).
- K2-6: slot k's walking bank: 0x38f4e40..0x38f4e93 without 0x38f4e7c and 0x38f4e80..83 (this client's own), swapped
  by `pslot_enter` / `pslot_leave`; started as d7d6c0's bank half (zero, e70 = -1.0, e7d = 1) after the stand-up. Each
  field is written by its own RVA: 0x38f4e00 is another global, which the hotfix moved apart from the bank.
- K2-7: the call at 9fe604 re-pointed (near page, stub 0xa0): d7f8d0 for the singleton's FPC as X4, then d7f8d0(FPC_k)
  in scope k for every walking slot; a frame without the call runs them from the next pass.
- K2-8: a walking slot stays "seated" for the slot module (its parent, vector and scope) without a controller: no
  d95180, no controller checks. Checked here: its FPC still its movement controller, its parent the room. Client k's
  contexts follow (K1 in `pilot_foot.h`).
- K2-9: client k's eye: the presented pose is P_k's FPC pose (`pilot_eye.h`, stage "walk").
- K2-10: the receipt: `|W<k>:<walking>:<hash>` per stock slot k: its bank and its FPC's pose at the pass.

Slot k's click on a seat of its own ship while it walks (`ui_compslot.h` "seat": the menu's or the crosshair's control
position action, recorded as GET_UP with the value PFOOT_SEAT_CLICK) sits it back down: the take in scope k as at its
seat, the control position back, the seat flag 1, the bank's active flag 0. The walk back to the seat through the pick
is not replayed (W7). A seat click that finds the slot seated (a key's stand-up in the same delay) does nothing.

Not here: MD's player.entity for slot k (no room events), its own contexts on other clients (none), seeing P_k (its body:
`pilot_foot_body.h`), the ship's NPC pilot that 716e20 sends back to its chair at X4's own player's stand-up (0x717159:
signal_pilotreturntochair; see `pilot_helm.h`).

## With the death module

A slot that dies seated (its ship, or its suit's wait) cannot get up: its records are consumed and ignored, and the
docked menu's claim refuses a dead slot. After a respawn it is seated in the new ship as at the start and gets up from
there; its FPC, made at an earlier stand-up, stays P_k's movement controller (70eee0 keeps it). A slot walking when its
ship dies is not aboard (no suit, no death): its walk is in the seat room's frame (upward pointers), which goes with the
ship, so the walk ends there (`pfslot_lose`, as a sit-down leaves P_k but without a seat) and the death module keeps the
slot stranded until a respawn seats it. A walker whose ship died earlier in the frame is not updated in it (the next
pass ends the walk).

## 15 Nov: the tagged placement

Until 15 Nov the placement was always 717c30. In a small ship's cockpit the seat's record carries the tag, and 717c30
looks for another connection, finds none and leaves the FPC at the seat's pose with a fixed step (its own fallback):
slot k stood inside its seat, 0.4 m above the floor, and was pushed out of it in any direction (playtest reports of 14
and 15 Nov: out of the ship, too far forward). Seen with execute breakpoints, two clients: every stand-up of slot 2 took
717c30's fallback (0x717e04); X4's own player's GET_UP ran 7176f0 (call at 0x717391). 7176f0 also queues the seat's
animation on the ship (its event 0x25 with the record's name, 99a3f0), as for X4's own player: every client, the same
tick.

## 16-17 Nov: docked seats

A slot whose ship docked sits in it without a PlayerController, as X4's own player does (X4 took the controller for its
docking one). From there, every step on every client at the same tick:
- get up: as from a flying seat, without the controller's release (there is none); the placement is X4's own for a
  docked ship (the dock's connection).
- sit down in the docked ship: the seat without a take (X4 gives a docked ship no PlayerController): the control
  position, the FPC's seat flag, first person off, the seat "docked" again.
- undocked: the ship is free again (no dock, no docking or undocking controller on it) and the slot sits in it: the
  take, as the sit-down's, in the slot's scope. For X4's own player X4 does it itself and the pass adopts the new
  controller (`pilot_foot.h`).

The undocking controller says nothing by itself: the ship keeps it after X4 has let it go (16 Nov: slot 2's ship hung
30 m above its pad for good, its seat "docked", its thrust keys dead), so there X4's own answer decides. X4 lets an
undocking ship go (5423c0, from the dock's event about 10 s after the request) by connecting it to its zone: no
docking bay (class 0x28) above it any more. The dock connection that 0x7ced40 reads stays (17 Nov: its answer was
"docked" for good), so the parents decide.

## 24 Nov: a ship stored in a carrier

A small ship docked at one of an XL carrier's inner bays goes down the bay's lift into the carrier's storage. There it
has no dock connection (0x7ced40 answers none) and no docking controller, and X4's take of its controls makes none:
slot 2's sit-down from the carrier's bridge took it for a free ship and stopped the session (185
slot_take_controller). A ship with a container (class 0x6f) above it is docked at a station or a ship, or stored in
one: docked here, so the seat is the docked seat until the ship is out in space again. Status `docked=mask/takes`.

## 24 Nov: a sit-down in another ship than the seat's

A slot on foot can stand in another ship than its seat's: the board (its suit docked at any ship, X4 put it on foot
there), a transporter. X4's own player sits down in the chair it clicks, in the ship it stands in; it takes the
controls of a ship of its own faction (a ship just claimed with the suit's repair laser), in a docked or stored one the
docked seat, and an NPC's ship has no seat for it. For slot k (GET_UP while walking, or its seat click):
- the ship around P_k's room is its seat's ship, or its seat's ship is docked or stored under it (its fighter on the
  carrier's pad or in its hangar), or it stands in no ship (a station): the sit-down as before;
- another ship of the slot's own faction (its owner the owner of the slot's ship), alive, nobody else's (no other
  slot's ship, slot 1's player not in it), with the slot ship's vtable: the seat changes there in the next pass,
  outside every scope (the walk ends, the seat released, the slot seated in that ship as a respawn seats it: its ship
  and faction that ship's from then on; the docked seat where it is docked or stored, else the take);
- any other: nothing (counted foreign; stock has no seat for it there). Status `reseat=done/foreign`.

## 24 Nov: the pilot chair (native_gate_pilot_chair, stop 226)

What X4 does for its own player: a small ship's pilot chair (interiors_gen_chair_01: part_chair_01..07, sequences
chair_default_inactive 1-3, _activating 3-33 with a start sound, _active 33-34, _deactivating 34-63 with a start sound;
parts 03..07 with platform collision) is ship state, moved by U::TriggerAnimationEvent (vtable 0x2bab1f0, 0x48 bytes:
+0x18 the trigger, +0x20 the connection record's name, +0x40/+0x41 instant) posted to the ship.
- sit down: 716670's tail (0x716c2e) looks the control position's connection up as 716e20 does and, for a record with
  the get-up tag, calls 7173f0(player, {target, connection}, record, instant). Besides its slot reservation (55b4d0: it
  reconnects the player, which fights the seat's upward pointers here: stop 185 slot_moved) and the UI anchor camera
  (none on P_k: +0x4e8 NULL), 7173f0 (0x717458..0x717599), for a record with a name (+0x128) and a target of class
  0x4d (vtable +0x11e8), builds two events with 9a1830(event, trigger, name, instant, instant) in SMem::Allocate(0x48,
  alignment 0x10) and posts them to the target with PostEvent 99a3f0 at the game time (TLS +0x300), not immediate:
  first the character's chair config (P+0x60 -> 5a3e40 -> +0x368: a name at +0x300, its trigger id from 3148d0 when not
  0, else 0x11 chairconfig_default), then 6 activate_chair. An untagged record goes to 717a90, which posts nothing.
- get up: 7176f0 (the tagged placement, already X4's own for slot k) posts 0x25 deactivate_chair.
- instant: ControlPositionAction (the seat click, 0x35bdc8) and the teleport into a ship's seat (vfunc 76 7052f0 at
  0x7055ff: the suit, the way back, a respawn) pass 0: the chair plays. HelperModule::InitializeUI's seat (7142a0 ->
  0x71430b: the game's start, a load) passes 1: the chair is active at once.

Slot k had none of it: the gate seats P_k itself, so its chair stayed inactive, the deactivate trigger at its get-up
had nothing to play, and player 2 saw no chair move at either end (the get-up looked like a jump out of the seat). Now,
every step on every client at the same tick, in slot k's scope: `pfslot_chair(k, instant)` runs 7173f0's trigger part
(the same lookup, the tag and 7173f0's own tests, X4's chair config, the two events to the target; no tag, no name or
no target: nothing, as stock), never 7173f0 itself. At the sit-down: instant 0, the seat click's. At a seat: the slot's
first seat of the session (take-1, or a late enrollment's) instant 1, as the game's start; every later one (the suit,
the way home, a respawn: X4's teleports) instant 0. A suit's seat has no tagged record: nothing. A joiner's rebuild of
the seats its save holds posts nothing (the save carries the chair's sequence state), counted skipped; it counts as the
slot's seat, so the joiner's later seats take the session's instant flag. The instant flag comes from the replayed step
only, never from this client. The engine's trigger table (16-byte entries {name, id}) is checked for the three ids used.
Status: `chair=stage/posted/untagged/skipped/digest` (digest: tick, slot, target ID, config, instant of every post, the
same on every client) and `chair<k>=posted/untagged/skipped/instant/config`.

## 27 Nov: the FPC's base pose at a stand-up (native_gate_pfslot_seed)

X4's FPC takes its base pose (+0x2a0: translation, rows at +0x2b0..+0x2d0, what d81ec0 composes from) in its first
update: d7cdb0 -> d83220 copies the pose of the universe's camera (Universe +0x3d0: its movement controller's slot 6,
else the camera's +0x590). For X4's seated player that camera is the UIAnchorCameraMovementController 7173f0 / 717a90
made at its seat: 75d110(seat target, the player's room, its control position), the seat's UI anchor in the room. The
stand-up placement then starts from it: 717c30 poses the FPC at the stand-up connection the position names, and where
the target has none (bridge_arg_l_01: con_commander is a standing terminal) its own fallback steps back from the FPC's
pose. For slot k the camera d83220 copied was the canonical one, slot 1's seat in slot 1's room: on a ship like slot
1's the same place, on an L bridge the floor near the room's origin. Live, solo slot 3 on a destroyer: slot 3 stood up
from the commander terminal looking up from the floor, and its second stand-up stood outside the hull, where X4's own
player (the same bridge, X4's seat action) stood one step behind the terminal.

Now, in slot k's scope before X4's placement at every stand-up that places, the FPC's base pose is slot k's seat's UI
anchor: 75d110 of X4's own seat target in P_k's room for its control position, what X4's camera holds for its own
seated player. Counted `stand_seed=seeded/unseeded` (no target, no anchor, no function: left as is). Simulation state
only, the same on every client.

## 27 Nov: the FPC's own pose at a stand-up (native_gate_pfslot_settle, a stopgap)

Live, solo slot 3 with a placement trace: slot k's first stand-up stood where X4's own player stands, (-0.000, 49.026,
-177.676) in the ship's frame; its second, after a sit-down (GET_UP or X4's seat action alike), started at (-0.012,
49.969, -173.278), 4.4 m ahead beyond the commander platform, fell some 50 m to the hull, and X4's out-of-bounds return
put it back above the hull again and again.

X4: the bridge has no stand-up connection for the pilot position (88cc00 of 884260(position) on the target's macro
finds none), so 7176f0 / 717c30 take their fallback: the FPC's pose (FPC vfunc 6, d81ec0; with the seat flag +0x2e0
the base +0x2a0 composed with the FPC's own movement pose +0x20..+0x5f) plus 0.45 m up and 0.45 m back. X4's own player
keeps one FPC through every seat (traced: the same object at both stand-ups). At its seat the own pose is rebased onto
the seat ((0, -0.041, -0.450) at the bridge) and the seated per-frame update (d7f8d0 at 9fe604, seat flag 1) brings it
to identity within about 45 ticks; both of its stand-ups start from the base alone. Slot k's FPC has no frame update
while it sits (K2-7 walks walking slots only), so its own pose stayed what the previous stand-up left there, (-0.012,
0.451, 4.398), through the whole seat, and the second placement started 4.4 m ahead of the seat's anchor.

Stopgap (named; not X4's own path): in slot k's scope at every stand-up that places, before the base pose seed, a seated
FPC (seat flag set) gets the own pose X4's seated update ends with, identity (as d7c230 builds it; a new FPC has it
already). Counted in stand_seed's third field (settled). The board (no placement) leaves it. Why not X4's own update:
d7f8d0's seated part glides the own pose to identity over one second from the seat's start (+0x60, a double) along the
spline at +0x2f0, both prepared by X4's own seat together with the rebased own pose and the seat camera's base; none of
the gate's seats of a slot prepares them, and the same update also writes the player's transform from base and own
pose every frame and skips the glide when IsExternalViewActive (0x9fc0e0, the camera's mode). Running it for seated
slots needs that seat-time preparation at every gate seat plus a proof that the camera test answers the slot's own
replayed view in its scope; until then this sets the glide's end state at the one moment it is read (the placement).

## 4 Dec: the get-up key while walking does nothing

The get-up key while a slot walks does nothing, as for X4's own player (716e20 withdraws GET_UP_ACTION at the stand-up:
the key reaches no handler until the player sits again); counted ignored and walk_keys. Until 4 Dec the key toggled: a
walking slot 2..N pressing it sat down where player 1 stayed standing (a trigger audit run with three clients: players 2
and 3 back in their seats, their next suit_out refused).

## 5 Dec: secondary posts and posts aboard another player's ship

A secondary post (X4's gunner, engineering, navigation, comms, defence consoles): slot k's click on such a seat of its
own ship (`ui_compslot.h`: the action's control position in the record's value) sits it at that post as X4's
ControlPositionAction does for its own player through 716670 (the position into +0x6ab8). The ship is its pilot's, so
no take and no controller (as a docked seat: seated for the scope, docked set, the post its position; X4's docked menu
then opens for the slot's own client). Get Up leaves it as from a docked seat. No helm signal (the NPC pilot keeps its
chair) and no chair animation (that is the pilot's chair).

Several players on one ship (step 1): a secondary post of another ship of the slot's own faction (in coop every
player's ship: another player's carrier, its gunner's or engineer's console while that player flies it). The slot sits
there as at its own ship's post, with two differences: P_k stays in the room it walked to (that ship's bridge; no walk
home to its own seat's room) and the seat records the ship (aboard). Its own ship stays its ship (its controller,
flight and death are that ship's); the pilot's seat of another player's ship stays refused (the take, the owner's
priority: a later step).

## 6 Dec: where player 1 is, read through the presentation scope

Inside this client's presentation scope (`pilot_present.h` pres_enter) the Player's parent pointer is the room slot k
stands in, for X4's UI, and player 1's own is kept aside. A click on client k runs in that scope: read from the Player,
player 1 was in every ship slot k asked about, and the pilot's seat of every ship it had claimed was refused (a hand
test). Player 1's place is now taken from the saved pointer while the scope is open.

## 6 Dec: a dock connection left over from a save

X4's dock connection (0x7ced40) counts only while a docking bay is above the ship. X4 can leave the connection on a ship
that has flown on (after an undocking), and saves it: a battle save had slot 2's ship out in its zone, still connected to
a station's bay (`<connection connection="docking">`). Its first seat was the docked one, so it stood where it was for
good, and a sit-down later in the game was docked again. Now the connection counts only with a docking bay (class 0x28)
above the ship. Status `dock_left=`.

## 24 Dec 2026: a player whose own ship is lost could take no other ship

Players: both own two big ships claimed near each other, the host can fly them, player 2 cannot. Their log: 70 clicks of
player 2 on the pilot's chair, each refused with `seat/owner`, a gunner's seat with `seat/post`. The rule compared the
ship's owner with the owner of the slot's own ship. That ship was no longer working (its row says `dead`), so it did not
belong to the company any more, and from then on no ship did. A ship sold at a yard and one taken by others end the same.

Now the ship's owner is compared with the slot's company (`uitrade_slot_faction`: the own ship's owner, else the company
it last had), as money and missions do. In a game of one company that is X4's player faction even when nothing is
remembered (a game continued after the loss). With own companies and nothing remembered the seat stays refused: whose
ship it is cannot be said. A slot without any ship may take the pilot's chair too; a secondary post still needs a ship of
its own, because the seat it leaves is what the get-up goes back to.

## 28 Dec 2026: the ship left behind waited for ever

A friend's ship stood still with "wait for signal" and took no order any more. X4's pilot waits for a player who has just
got up, and forgets the time of the getting up when that wait ends: by the seat taken again or another ship's, by a new
order, by the order's deletion. For players 2..N the time was forgotten at a seat alone. So for a minute each order that
ended was followed by the next wait, and the last wait, which has no end of its own, stayed. And a docked ship's seat was
no seat to the scripts: "the player starts control" was said at the undocking, not at the sit-down, so a teleport from a
flying ship into a docked one never told the first ship to go on.

Now the pilot notes which getting up it has waited for (of two players' the latest), and waits only for a later one
(native_gate_player_waiting.xml; no global value is written by a ship's script). And a slot's sit-down in a docked ship says "starts control" as X4's own does
(0x716670 -> 0x70dc50, the same call for a docked ship and a flying one), at its own ship's seat (sit.h) and at another
ship's (take.h). The undocking still says it once more, as it does behind a landing: X4's player hears nothing there, and
no script of X4's minds the second word.

## 29 Dec 2026: a docking controller left over on another player's ship

A sharing game (s1-0550h-13-walk): player 2 docked while player 1 was near, and took off alone in his own sector. On
player 1's PC the copy of his ship is put out of its dock at once (`sector_owner/moors.rs`, X4's 0x5423c0). X4 then gives
the controls to the ship of its own player only, and leaves its docking controller on any other. `pfslot_ship_docked`
took that controller for "still docked", so the seat stayed docked for good (`dock2=2c3fdc0/0/1`, `docked=2/0`), the ship
had no player's controls there, and what player 2's hands did was put on nobody when the two met again: out of step.
X4 hangs a ship on its bay first and gives it the docking controller then (0x540530), so that controller counts only with
a docking bay or a container above the ship. Status `dock_left=` counts the left-over ones, too, and the second number of
`docked=` the take that follows.
