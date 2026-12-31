# Walk camera: history

What was found, and why the code is the way it is. The module: `players/camera/pilot_walk_camera.h`, a part of the
presentation scope (`players/slots/pilot_present.h`). Windows gate. Newest last.

## What X4 does for its own player (pinned 9.00)

The player camera (universe +0x3d0) hangs on X4's player (camera +0x770) and keeps a chain of movement controllers at
camera +0x20 (each link's next at +0x80; 0x9828a0 unlinks one). A seated player's chain holds two:

| Link | Class | Vtable | Pushed by | Taken off by |
|---|---|---|---|---|
| U::UIAnchorCameraMovementController | 0xc | 0x2b34cb0 | the sit-down, with the seat's UI anchor (0x7173f0 / 0x717a90) | the stand-up (0x7176f0 / 0x717c30 via 0x9828a0) |
| U::CockpitHeadCameraMovementController | 7 | 0x2bae898 | its PlayerController (0xd895a0) | the PlayerController's end (0xd84730 -> 0xd89840) |

So a walking player has no camera chain. Camera::GetOffset (0x97a300) composes the camera from its anchor's pose and
then, only when the chain is not empty and 0xd7d2e0 says the player is not seated (a control position, or an
AnimationCameraController, class 6, on the chain: 0x70eaa0), adds the chain's pose and the camera's own offset
(+0x590). Seated: never; walking: no chain. Either way the camera is the player's own pose, and the HUD's anchor scene
(UIAnchorController, 0x574ef0: walking, GetOffset relative to the player) publishes the identity: the HUD sits on the
eye. The camera's zoom (0x97c140; the FOV the refill 0x979ce0 writes to +0x878) reads the chain too.

## 24 Nov 2026: the walking UI twice its size

On client k (k = 2..N) X4's player is slot 1's, seated in slot 1's ship, so the camera keeps slot 1's chain while slot
k walks. In the presentation scope X4's player has slot k's control position, none, so 0xd7d2e0 answers "walking" and
GetOffset applies slot 1's chain: slot 1's seat UI anchor and its head on top of slot k's eye (pilot_eye stage
"walk"). The camera left the eye while the HUD's anchor stayed on it, so every world-space presentation of the walking
UI (the crosshair and its interaction text, the target monitor, the dialog menu of a conversation or the transporter)
was drawn from a camera in front of it: much too large and cut off at the screen's edges. Reported with player 2
standing in a fighter's cockpit ("Take Command of Ship", the target monitor and the travel prompt about twice their
size); seated and in the suit X4's seated path skips the chain and all was right. The menus and the map on foot hang on
the same anchor about 0.4 m in front of the eye.

Read live with ReadProcessMemory (player 2 of a two-player session, slot 1 seated in the start's scout): the chain was
the CockpitHead link, then the UIAnchorCamera link with slot 1's seat anchor (0, -0.038, -0.149), the scout's
con_uianchor. Player 2 standing in its fighter: the walking HUD at about half size, the map on foot 1796 px wide where
seated it is 2515 (2560x1440 window). With a fighter as slot 1 the anchor sits in front of the eye instead (0.238 m),
and the walking UI came out about twice its size.

Fix: in the presentation scope while this client's own slot walks (eye stage "walk"), the camera's chain is empty, as
X4's stand-up leaves it, when every link is one of those two classes: one compare-and-swap of camera +0x20 at the
scope's entry and one back at its exit. A link of another class (a cutscene's AnimationCameraController) leaves the
chain as it is (counted `other=`). X4's chain is never unlinked or freed, nothing outside the scope sees the change,
and the simulation never runs in it. Live: the walking HUD at its seated size, the map on foot 2515 px wide.

## 24 Nov: the seated UI gliding with the head movement

X4 moves a seated player's head with the chain's class 7 link: the CockpitHead controller pushes it back 2 cm in
travel mode, eases it back in about a second when a menu opens or travel ends, and leans it with the ship's moves.
0xd83220 (from the FirstPersonController's update while seated) takes the head's offset from the camera: its +0x590,
then the chain's pose (slot 6 of the first link). The player's pose, and so the eye and the camera, carry it, and the
HUD's anchor scene answers its inverse (0x574ef0, seated: the seat's UI anchor relative to the player): the HUD stays at
the seat while the eye moves. Read as player 1 in travel: the head link (0, 0, -0.02), the FPC's head offset (+0x2a0)
the scout's seat plus that, the scene (0, 0, +0.02); the radar 398 -> 394 px, the map's buttons unchanged.

On client k the eye module presents slot k at its seat without head movement (pilot_eye stage "seat": the FPC and the
head controller are slot 1's), and the scene's published pose in the scope is the identity; but the chain on X4's
camera kept its head link, and X4 still put that link's push on the world-space UI, not on the eye: the UI moved toward
the eye. Read as player 2 in travel with the map open: the first-run dialog's "No" 418 px (394 at rest), the HUD's
mission bar 626 px (590) and shifted toward the corner; every change of the push showed as the UI gliding (travel on
and off, a sector crossed in travel, the map or a mission menu opening). Holding the head link's translation at 0 from
outside put the HUD back; the published scene held at the identity did not. With the head link off the chain in the
scope: 394 under the same push, and 418 with it on again.

Fix: in the scope, while this client's own slot sits and the eye presents its seat (stage "seat"), the chain starts at
the head link's next link (camera +0x20 = that link; one compare-and-swap each way, no link written), so the UI stays at
the seat where the eye is. A head link that is not the first takes the whole chain off (GetOffset skips a seated
player's chain anyway); no head link: nothing to do; another class on the chain (a zoom, a cutscene) is left as it is.
The eye with X4's head movement (`peye_own_seat` 0) keeps X4's chain.

## 29 Nov: the UI turning with slot 1's shots (camera shake)

An effect with a shake element (EffectObject's maker at 0xd651b9: 0xb0 bytes, U::ShakingCameraMovementController,
vtable 0x2bae680) puts a shaking link on X4's camera chain, and the effects of slot 1's shots and hits are made near view
point 1 on every client (region_camera, the effects' camera). On client k that link made the chain "other": the scope
left it whole, head link and shake, and both landed on the world-space UI while slot 1 fired. In the three-client release
check's HUD fight, clients 2 and 3 in another sector saw their whole UI turn by about 9 degrees of yaw for as long as
slot 1's trigger was held on a target, with `other=` rising exactly then; nothing with fire off, the trigger held at
nothing, or slot 1 only shot at, and all render-only frames, predictions, aim assist and the zoom pulse off: still.

Fix: a shaking link is one of the chain's known classes. The walking rule takes the chain off as before, and a seated
chain with a shake comes off whole in the scope, so client k's UI stays at its seat while slot 1's shots shake slot 1's
camera; X4's own player 1 keeps its shake. Counted `shake=`.

## 30 Nov: chains longer than any bound

Every effect adds its own link: in a fight the chain held more than the walk's first bound of 8 links (`other=` rising
with no class named, the UI still turning), and a big battle stacks more than any bound. So the walk goes up to
PWCAM_LINKS (64, a loop guard; X4's own seated chain has two links) and a longer chain whose links are all of known
classes comes off whole in the scope as well (walking or seated), counted `long=`.

## 30 Nov: the shakes' age

X4 ages a shake out of the chain at the camera's render (U::Camera slot 3, 0x983160): it asks every link's slot 54
whether it is over (the shake's 0x977bf0: its curve at the frame's time; the head's and the UI anchor's 0xb38c0:
never) and takes a finished one off (0x675f50 with free=1; the link's next goes into the camera's +0x20 or into the
link before it). That render runs in the scope, and with the chain off there client k's shakes never went: every
seated scope from slot 1's first hits to the end saw a shake and then more than 64 links.

Keeping the chain on for the render and skipping it only in the UI's camera rotation (U::Camera::UICameraBridge,
0x978750) still let the UI turn (the shakes sit in front of the head link, and the UI's rotation has another reader of
the chain). So the scope keeps the chain off, and at its exit, with X4's chain back, does what the render would have
done: every shaking link whose own slot 54 calls it finished goes, through X4's 0x675f50, the same unlink as the
render's, on the scope's thread in the same frame (the head and the anchor answer never, so only shakes are asked). A
fault in it ends the ageing (counted). Counted `aged=`.

Not then (parity): the shake of client k's own shots and hits, which X4 makes for view point 1's camera only; see the
last part.

## 27 Dec: the hit jolt was never recognised

Reported on 0.29.5 (two players): player 2, seated, saw the map move in and out and the picture shake while player 1
stood on foot in a ship that fired. Besides its shakes an effect may push the camera away from itself: 0xd7a340 puts a
U::TranslationCameraMovementController (vtable 0x2bae460) in front of the chain. 0.28.9 meant to know that class too,
but asked slot 6 of its table (0x986a10, the chain's pose that every link class shares) for the class's own pose
0x989a10, which is slot 49: never equal, so the class stayed unknown, the chain "other", and slot 1's whole chain stood
on client k's camera for as long as a jolt was on it (`walk_cam` third number, vtable 2bae460: 2,286 scopes in one
session of the reporting players, 464 and up in every test game with a hit near player 1).

Fix: slot 6 is compared with the shared pose, slot 54 with the class's own 0x977ce0; slot 49 is not asked (fpc_base
swaps it). The image test reads the three slots, so a wrong one fails there. And a link of another class (slot 1's zoom, a
cutscene) still stays as it is, but slot 1's effects in front of it come off: X4 puts every effect's link in front.
Status: ` cam_jolt=known/scopes/off` (known 0 on an armed client: the class was not recognised).

## 27 Dec: every player's own shake

An effect starts at 0xd79810; its call at 0xd799f7 is the only one of 0xd7a340, which turns it into shakes. That one
measures how far the effect is from what the camera hangs on (universe +0x3d0, its +0x770: player 1 on every client) and,
when it is within the shake's reach, hangs a jolt (0x5c04c0, a curve of 0x125a620) and up to four links a shake
(0x97d050) in front of the camera's chain, gives the controller two rumbles (0xd478d0, 0x658eb0) and pushes loose things
in the zone. The shakes' angles, places and phases are thrown from the thread's simulation word.

So players 2..N felt nothing of their own. `own_shake` does the camera's and the controller's part once more behind X4's
call, for this client's own player and by his distance. X4's makers want of a camera only the word of its chain (+0x20:
0x97d050 read whole), so they get a few words of ours, and the links are a list of ours. The simulation's word is put
back; the makers throw from a word of our own. The push in the zone is not repeated: it is the world's.

On foot the scope puts that list on the camera in place of slot 1's chain, the camera's own offset held at rest
(GetOffset adds it as soon as there is a chain), and the HUD's anchor scene gets the same movement as X4's own
UIAnchorController gives it for a player on foot. Finished links go before the scope opens, by X4's own test and detach,
so X4's camera finds none to free while they stand on it. A link X4 hangs in front of them in the scope (a hit near slot
1) gets slot 1's chain behind it at the exit.

Status (HEAD_OWN row, every client): `own_shake=on/near/links/shown/most/aged/rumbles/why`. X4MP_OWN_SHAKE=0: off.

### In the seat

X4 brings the shake to a seated eye through the first-person controller's base: it copies the camera there, and the
player's place in the world shakes. Since 1 Dec that base is the seat (fpc_base), because the camera is each PC's own;
so nobody's picture shook in the seat, player 1's neither.

`own_shake::seat` puts the shake into the picture alone. X4 fills a table once a step (0x979ce0, called at 0x9fe573):
the camera seen from its player, from the room and so on up to the galaxy. The picture, the picks and the menus' camera
read it, the step does not. Behind X4's refill the movement of the effects' links goes under every row. With `P` the
links' turn, `T` the sum of their ways (0x986a10: the deepest link first, each one's way added, its turn on the right of
the rows) and `A` the seat's turn in the room (the table's own row 2), the eye moves by `A P A'` and `T A'`, seen from
the seat; that is where X4 alone has it. Player 1's PC takes the links X4 hung on his camera, without the head; the
others the own list, which stands on the camera in the seat as well now (X4 asks no chain for a seated player, so the
camera's own offset needs no hold). Only in the inside view: outside X4 has no shake.

The menus' camera takes the pose of every link off the eye's place. In the seat every link answers with nothing (7 Dec),
but the first one answers with exactly the movement that stands in the table the menus' camera reads (row 1: the camera
seen from its player, else at rest). So the map stands still whatever shakes.

What still differs from X4 alone: a shot goes where the seat looks, not where the shaken picture does (the aim is the
world's), and the head's own sway stays out.

Status (HEAD_OWN row, every client): `seat_shake=on/shown/most/left/odd/why`; `most` is the farthest a point a metre
ahead moved, `left` the most of it the menus' camera kept (X4's own word, read a step later), both in micrometres; `odd`
counts tables that were not as studied. X4MP_SEAT_SHAKE=0: off. =2, for a test with
native_gate_fpc_base='observe' and one player: X4's own way stays, and the same numbers say how far it moved the eye.

## 27 Dec: the shake between two steps (own_shake::between)
render_display draws the camera moved on along its last step, by up to a whole step. That is right for a flight and
wrong for a shake: X4's swing 8 or 10 times a second, and at 30 steps a second a line along the last step's change goes up
to 2.6 times as far as the swing itself (at 20 steps: three times). So it was for player 1 on foot since the camera is
drawn between the steps; the seat's shake would have had it too. On foot the walk's prediction took the shake for
walking besides.

Now the links are asked three times a step (they are sums of time alone): at the step's moment, half a step later, at the
next step. A picture between them gets the shake on the way from one to the next (the turn about its one axis), so none
goes beyond X4's own. render_display takes the shake off its sample of the walking camera, moves the rest on as ever
(or along the walk's prediction) and lays the shake of the picture's moment on it; the seat's camera has no other
movement of its own. On foot X4 lays the whole chain on the player's own place (0x97a300), so row 1 of the table is the
chain itself: checked each time, else the step is left as before (`odd`). One step after the last shake nothing is
thrown on either. Without a shake every number is what it was.

Status (HEAD_OWN row, every client): `shake_between=on/drawn/most/odd`; `most` in micrometres a metre ahead, to be read
beside the steps' own `most` in `seat_shake` and `own_shake`. X4MP_SHAKE_BETWEEN=0: thrown on, and `most` says how far.

Status (PILOT_INPUTS present row): `walk_cam=on/scopes/other/lost[/other_vtable]` (lost: the chain was not ours at the
exit; X4's value stays), `seat_cam=on/scopes/whole/shake/long`, `cam_aged=aged/faults`.

## 30 Dec: a shake costs the simulation no number

Two PCs of one game, both worlds alike to the end, had other counts of thrown numbers in due events (EVENT_RNG drawn,
draws, rows) while one player looked at the other's ship through X4's target view in a fight. The rows of both PCs laid
side by side: of 2,891 only 14 differ, all ActivateEffectEvent, each missing on the PC that looked, whichever player.

READING: 0xd7a340 throws a shake's angles, places and phases (six numbers a link whose amplitude is random) from the
thread's word, and only while what the camera hangs on (universe +0x3d0, its +0x770) is the player object (universe
+0x230). In the cockpit and on foot it is; in the outside and in the target view the camera hangs on a ship.

An effect with a delay starts in an event of its own, whose word is put back behind it (event_rng): nothing follows.
Most of X4's shaking effects have none: collisions, flak, limpet mines, leaving a highway, the explosions of ships. They
start in the scope of whatever made them, and what that scope throws afterwards was another number on the PC of the
player who looked from outside.

Now X4's one call of 0xd7a340 (own_shake's hook) runs with the word put back behind it, on every PC. Status (HEAD_OWN
row): `shake_word=on/asked/held`. X4MP_SHAKE_WORD=0: as X4 has it; the host's value is every PC's.
