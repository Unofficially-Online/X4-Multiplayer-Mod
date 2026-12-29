# FPC base: history

What was found, and why the code is the way it is. The module: `players/camera/fpc_base.h`. Newest last.

## 1 Dec 2026: player 1's entity where each client's camera stood

In a four-player capital-ship capture (and the same cause in another kill test's split), a fighter's attack run
(aiscripts/fight.attack.object.fighter.xml -> interrupt.npc.usecases.xml NPCUseCase_AttackRun_Small) signals the
player `npc_usecase` while the player is within chatter range (`this.distanceto.{player.entity}`). Client 2 alone did
at tick 3,522 and started a bridge use case (md/npc_usecases.xml, 17 runtime IDs more than the other clients: split at
3,523). In rows of that AI frame the NPC, its ship, player 1's ship and its zone were equal on every client; player 1's
published local pose in its room (view cache +0x28, both banks) was (0.000, 9.506, -31.947) on client 1 and
(-89.776, 213.945, -808.014) on client 2. 1,954 of 1,988 fighter frames in 3,000..6,600 saw it more than a metre apart.

What X4 does (9.00, pinned; a hardware write watch on those blocks, two clients): the only writer of player 1's
published pose, on every client, is X4's publication outside any client-local scope (U::Component::BuildCache
0x3d4a80 -> Positional vfunc 648 0x7461c0 -> U::FirstPersonController's pose 0xd81ec0, store at 0xd82010). That pose is
the FPC's base pose +0x2a0 (translation; rows +0x2b0..+0x2d0) composed with its own movement pose. The base is a copy:
0xd83220(fpc) copies the universe camera's pose (universe +0x3d0: +0x590..+0x5cf, then its movement controller's slot 6
over it; no camera controller: the identity). It is called from the FPC's first update (0xd7ceaf), from its update
while 0xd7d2e0 holds (0xd813be) and from a view switch (0x9fa1db). The universe camera is each client's own: client 1's
is player 1's, client k's sits at slot k's seat or orbits slot k's ship in the external view. On client 2 player 1's
base changed outside any scope about once a tick from tick ~361 (the orbit of its external camera). So the player's
entity, which the simulation's distances, ranges and attention-free checks read through the published caches, stood
where each client's camera stood.

Fix: 0xd83220's entry (`sub rsp,0x28` and the rip-relative load of the universe, re-issued on a trampoline of a private
near page, then 0xd8322b). For the canonical player's FirstPersonController while the player sits at its seat (its
parent, as the simulation has it, is its ship or the ship's cockpit room), the base is the seat's UI anchor in that
room instead: 0x75d110(ship, out, room, &control position), what X4's own cockpit camera holds for its seated player
(the UIAnchorCameraMovementController made at the seat; see pilot_eye), so the same pose on every client whatever its
camera does. Inside a presentation scope the player's parent and control position are slot k's for the scope's length;
the canonical ones are taken (pilot_present). The simulation random word is held around the call.

## 3 Dec: players 2..N

Seen in a three-player internet game over the relay, split at 10,805 for good. Slot k's player gets a
FirstPersonController of its own at its first stand-up (pilot_foot_slots `pfslot_stand`) and keeps it in every seat
after (X4 keeps one FPC per player). In a seat with its body in the world tree (pilot_foot_body), X4's per-object driver
0x748120 (Positional::Move) runs that controller's vfunc 33 (0xd81340) every tick outside any scope, and 0xd7d2e0 asks
the universe's player there, player 1, who sits: so 0xd813be copied this client's camera into slot k's base every
tick, and the first rule (the canonical controller only) passed it to X4's copy. In that game `original=` grew by one a
tick from 8,203 (slot 3 in its suit after its first stand-up) and by two from 8,843 (slot 2 too), on all three clients
alike. Client 1's camera sat at player 1's cockpit seat, clients 2 and 3 at their own slots' suits: slot 3's player,
the origin of its aim-assist cone (pilot_aim `paim_cone`, folded into the pilot receipt's PFIRE_1 part), stood
elsewhere on client 1. Slot 3 held a target from 10,803 to 10,835 in its suit: cone cosine 0.8936 on client 1, 0.8946
on clients 2 and 3, PFIRE_1 apart at 10,805 and every other part of the digest equal.

Fix: for a controller that is slot k's player's (its movement controller, or the one its stand-up made) at its seat
(seated, not walking, its parent the seat's ship, room or the ship's cockpit room), its base is the seat's UI anchor,
0x75d110(ship, out, parent, slot k's control position), else of the seat's own target where the ship answers none (an L
or XL bridge: `pfslot_seat_lookup`, as the eye and the stand-up's seed ask it). Off its seat (walking: its base is not
read then), at a seat neither answers, or after a fault, slot k's base stays as it is. A slot's controller never gets
this client's camera; the same simulation state answers the same seat on every client.

Anything else goes to X4's copy unchanged: a controller of no player, and the canonical player on foot or at a seat
0x75d110 does not find for its ship (a bridge: its base still follows the local camera there; open).

Cost: player 1's entity stays at its seat in an external view (stock X4 moves it with the camera there); the camera
itself, its view and the HUD are untouched. Fail closed: the entry and the seat function are pinned and checked at the
arm, the hook every gate tick (lost: stop reason 247), and restored at the stop.

## 7 Dec: player 1's map larger than the screen in travel

In a hand test player 1's whole map UI was drawn larger than the screen, its side bars off the edges, for as long as
its ship flew in travel mode. X4 moves a seated player's head with the camera's CockpitHead link (up to 2 cm back in
travel) and an effect's shake with a Shaking link. Stock: 0xd83220 puts both into the FPC's base, so the eye moves, and
the UI's camera (U::Camera::UICameraBridge, vtable 0x2bae138; slot 2 0x9784f0 its place, slot 3 0x978750 its turn)
takes every such link's pose off again, so the UI stays. With the base at the seat the eye no longer moves, and what
the UI's camera takes off moved the UI instead: 2 cm nearer to a UI some 35 cm away, 1.06 times its size about the
screen's centre. Players 2..N have the same cure in their scope (pilot_walk_camera); client 1 has no scope.

Fix: slot 49 (the pose) of those two classes' virtual tables (head 0x988af0, shake 0x989310). Asked by the UI's camera
(return addresses 0x978699 and 0x9789ed) while the canonical player's base is the seat, its control position is one,
and the picture is its camera's in the cockpit (camera mode +0x868 = 0): X4's function runs as always (it carries the
head's state), and its pose is left out. Every other caller, an external view, a player on foot, 'observe' and X4's own
copy get X4's answer. Presentation only; a pin that does not hold leaves it off (`ui=0`). The two bridge functions are
pinned by bytes with no address in them (`mov rdi,[rax+0x188]` ... `call rdi`), the same in every build.

The map watch's diagnostic rows read (and zero) what the UI's camera got of those links: calls, the largest move
(micrometres) and turn (microradians), and the largest move left out.

Status FPC_BASE: `installed= on= mode= calls= p1= seated= original= slots= slot_seated= slot_target= kept= why=
ui=armed/kept/now/max` (slots: calls for a slot's controller; slot_target: of those seated, by the seat's own target;
kept: left as they were; ui: poses left out, the last and the largest movement the UI would have had, micrometres).

Other modules pin 0xd83220 (the foot slots, the walk and seat cameras, armed earlier and asked again at a UI reload):
`fpcb_pin_hash` shows them X4's own bytes, the entry's five stock bytes in place of the jump; the same for the
camera's head functions under head_own's hooks.

## 24 Dec: player 1 seated on another ship or an L/XL bridge

Seen in a two-player vanilla session (tick 306,000, single differing object: slot 1's avatar NPC
`800082e039181c1d` motion in bridge room `0x4055c`). At tick 302,793 slot 1 teleported onto a docked `U::ShipExtraLarge`
(`0x403fe`, bridge `0x40411`) while `pilot_slots[0].object` remained its previous ship (`0x2a05a`), and sat down at
ticks 303,105 and 303,971. Because `fpcb_p1_base` only checked `pilot_slots[0].object` and never asked the seat's own
connection target, every seated tick (`original=` grew by 2,349 ticks) ran X4's `0xd83220`, copying client 1's still
docked camera on client 1 and client 2's flying ship cockpit head (sway + 0.135836 rad yaw) on client 2 into slot 1's
FPC base (`+0x2a0`). On an L/XL bridge with no stand-up connection, X4's stand-up (`0x7176f0`/`0x717c30`) seeds the
standing pose from the FPC's pose (`+0x2a0`), so slot 1 stood up at a different position (tick 303,659) and yaw (tick
305,766: `0` vs `0.135836` rad) and walked 40 cm apart.

Fix: `fpcb_p1_base` (C and Rust twins) checks `CONTROL_POSITION_NONE` to leave on-foot calls alone, then resolves
canonical `(parent, position)` through `pfslot_seat_lookup_at` (safe inside presentation scopes where `p1`'s fields hold
slot k's) whenever `pilot_slots[0].object` does not match or answers no anchor: trying the occupied ship first, then the
seat's own connection target (L/XL bridges and secondary posts). If player 1 is seated aboard a ship and neither answers
an anchor, `fpcb_p1_base` returns `-1` (`kept`, `fpcb_at_seat=0`) and never runs X4's local-camera copy.

## 27 Dec: player 2's map while player 1 stands on foot

The UI camera's stillness asked whether player 1's base is its seat. In a presentation scope the picture is slot k's
from slot k's own seat, and player 1's place says nothing about it: with player 1 on foot (its base not at a seat) every
head, shake and jolt link left on the camera moved player 2's map. Now a scope's picture is still as well: the
position asked there is slot k's (the scope puts it on X4's player), so slot k on foot still gets X4's pose.

The base stays the seat, but a hit shakes the picture again (`own_shake::seat`, pilot_walk_camera.md): the first link on
the camera then answers the UI camera with exactly that movement, every other one with none, as before.
