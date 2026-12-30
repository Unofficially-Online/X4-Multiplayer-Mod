# Pilot stock: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/input/pilot_stock.h` and
its parts in `players/input/pilot_stock/` (its pieces in X4 are pilot_native's in 'stock' mode). Newest last.

## 29 Oct: stock piloting (stop 155)

Step 2 of the virtual players work. Slot 1, the ship every client sits in, flies with X4's own player control path on
every client, from the capturing client's input delayed through the wire. It reuses pilot_native's dispatcher, cursor
and SPACE entries in their 'stock' mode; the authority predicate and the transform routers stay X4's (the
PlayerController moves the ship itself).
- capture: on the client whose slot is the stock slot (capture source 'stock'), the dispatchers record every control
  id of the replay set as (kind, id, value) in dispatch order instead of running it; the SPACE context edge (menus,
  map) becomes an event in the same order; the three outputs of cursor and direct mouse steering (`0xd88a10`,
  `0x2f4b738..740`) of the frame are recorded. Presentation ids (camera, menus, map, targets, walking, mouse steering
  modes) run locally as before.
- wire: one record per tick, input section 'stock' (kind 0x53).
- replay: every client, in path_release of tick c+d (MoveWorker, pathing pass joined, slots 3, 4 and 6 of the previous
  frame complete): SPACE edges through the simulation half of `0xd88710` (flight control `0x2f4b828`, the bank fields
  it zeroes or times, `0xd9c250` / `0xd9c590`, the Flight Stopped / Started events `0x70ec00` / `0x70eb10`; the input
  object's flags `+0x9062` / `+0x9064` stay this client's), each recorded id through every handler the multimap holds
  for it (only the stock handlers `0xd86c80`, `0xd870b0`, `0xd87f70`, `0x71bac0`, `0x71c640` are accepted), and
  `0xd88a10`'s output in this frame's `0xd95180` (the PlayerController's update) replaced by the recorded values.
  `0xd95180`, the control scheme, the solver `0xd93440`, boost, travel / long-range scan / SETA (md/modes.xml) and
  flight assist then run stock on every client.
- local: a client that does not capture runs no control id of the replay or refused sets (counted as dropped); every
  client keeps the input object side of its own SPACE edges and its own `0xd9cc30` refresh.

Refused everywhere (logged): fire and weapon groups (aim is the camera pick, `0x717ed0`), match speed and scan mode
(they follow the soft target, which was still local), autopilot, guidance, dock / undock, get up, squad orders,
deploys, countermeasures and drones (object creation), cover / stance, the option toggles (autoroll, aim assist,
reduced speed) and the debug features. Later modules moved many of them into the record (UI replay families, cover
slots, foot, scan mode, SETA, cutscene keys).

The settings the stock path reads that are user options (autoroll, stop ship in menus, aim assist, collision assist,
boost toggle, force shooting at cursor (read by `0x7e8e60`), throttle axis mode, invert flags, roll mix, hold / mix
timings, wheel step, aim assist angle and range (read by `0x7e8650`), the mouse response curve sampled through
`0x14e0180`) form a fingerprint in the per-tick receipt: different settings are a relay desync at the first tick.

X4's functions the module calls through `pstk_fn` (filled by pilot_native's `pnat_use_image`): the handoff `0xd9c590`
(controller, authority) and the release `0xd9c250`, the Flight Started / Stopped events `0x70eb10` / `0x70ec00`, the
response curve `0x14e0180`, the authority predicate `0xd8dd50`, PlayerShootController::vfunc21 `0x7e8650`, the
transform of one component in another's frame `0x3dde10`, the player's ship `0x55aeb0`, the camera's cursor ray
`0x719750`, and the player's first class 0x6d ancestor (IsClass, vtable `+0x11e8`, up the parent chain at `+0x70`).
The handlers run in the order of X4's dispatchers `0x1255cd0` / `0x1255dd0` / `0x1255ee0`.

## Aim: slot 1's gimbal weapons posed from each client's camera

Weapon::Move asks its controller for the aim point at `0x8141c2` (vtable slot 21; for the player's guns
PlayerShootController::vfunc21 `0x7e8650`). `0x7e8650` reads the camera pick of `0x717ed0` (player `+0x6c60` point in
the frame of the player's class 0x6d ancestor, `+0x6c80` distance, `+0x6c88` picked component) or, without a pick or
on the own ship, the cursor ray of the local camera (`0x719750`), and decides manual aim from the input object's mouse
steering flag (`+0x9053`, vfunc15 `0x7e8e60`, also aim assist mode 2). Every other input is simulation or a
fingerprinted option. So the record carries slot 1's aim point in the ship's frame and its `+0x9053`, and every client
replays it: PlayerShootController vtable slot 21 is replaced (from the first pass of the session) by a wrapper that,
around each stock call on the frame thread, writes the replayed point (in the player's class 0x6d frame), a valid
distance, a picked component that is not the ship and the replayed `+0x9053`, and puts the four fields back afterwards.
Before the first replayed record (and for a record without aim) the aim is neutral: straight ahead, no mouse steering.
A call from another thread (a presentation reader) or inside a slot scope gets X4's own result and is counted.

## Slots 2..N (stop 161)

Every stock slot's own client captures its record the same way (no aim at first: the aim stayed slot 1's); every
client stages every stock slot's record per slot, pstk_frame keeps slot k's record of the tick, and the slot scope
replays it (pstk_slot_replay) with slot k's player as the singleton and slot k's bank; `0xd88a10`'s outputs and the
view answer per scope. Travel, long-range scan and SETA were refused for slots 2..N at first (they are MD activities of
player.entity, which stays slot 1's); the UI replay's travel adapter and the scan and SETA modules later act on the
slot's own player.

## The verdict, as modules joined it

- The cutscene's keys (STOP_CUTSCENE, letterbox, cinematic camera; X4's handler `0x10f2180`, md_fullscreen) are replay
  ids whose local dispatch runs the id's other handlers and records the handler's part only where the scene is
  presented; their replay runs that handler alone, on every client.
- The cover and stance keys (cover_slots) ride the record; their replay runs X4's two cases of the player handler for
  the replayed slot's player, its notice on that slot's own client only. The container magnet's key is replayed for
  another slot without this client's notice.
- Match speed follows the soft target: with the UI replay's target family it is replayed too.
- The UI replay's families: dock and weapon keys ride the record into their stock handlers in the slot's scope (the
  weapon groups' handler `0xaf1db0` is accepted for the UI replay only); the autopilot key runs on the client's own
  dispatch, where its start and stop are captured with the target its own guidance names (the guidance is not the
  same on every client).
- The scan mode's key rides the record into X4's mode handler like the travel key; the scan key on a target is
  handled by the client's own UI action, which captures the scan's start (StartScan).
- The SETA key rides the record into the handler's SETA case (`0xd86eb9`: stop when the activity is 4).
- Slot 1 on foot (pilot_foot): the walking ids and GET_UP ride the record; mouselook too, split at the local dispatch;
  the pick's interaction click is refused everywhere. A replayed id runs every handler except the camera's under a
  mouselook range of slot 1 walking, and X4's walking state handler runs with the session's clock as its real time
  (the double-tap). Slots 2..N walk only with native_gate_pilot_foot_slots, which consumes GET_UP.

## 9 Nov: two windows on one PC

Keyboard and mouse reach only the window with the focus, but both windows share one cursor, and X4 reads it in the
window without the focus too (outside that window, so at its edge when the cursor is in the other one). Its cursor
steering then turned that client's ship on every client, and its camera pick aimed the guns there. Without the focus
the record carries the neutral cursor and no aim, and an engaging presentation id does not run; a release always runs,
so nothing stays held. Scripted input does not come through the focus test.

## 11 Nov: pause, save and load refused

X4's own pause stopped the pressing client's gate in a live test; a save or a load of one client is no part of a
session. PAUSE (0x75), QUICKSAVE (0x82), QUICKLOAD (0x83) and the save and load menus (0xa0, 0xa1) are refused while
the session is live.

## 14 Nov: cursor steering while player 1 walks

Slot 1 on foot, in a transition or between ships has no PlayerController, so `0xd95180` does not run for it, and a
client of slot 2..N then recorded no cursor at all: its mouse steering was dead for as long as player 1 walked (a
playtest on 14 Nov; the records of that time carry flags without CURSOR). `0xd88a10` reads the device from the
process's input object, the same in the scope, so the cursor is now taken in this client's own slot's scope when no
canonical update ran.

## Local keys in the status

One local action on one client opened the map and parted the world (see view_points, native_gate_view_ui); its
dispatch counter said that much, not which id. The status now names the last eight local action and state dispatches.

## The capture window

Past the window no pass applies a record, so none is built: a run whose window ended 300 ticks before the run did
filled the local ring 62 ticks after the end and stopped the session.

## 24 Nov: record version 4

The steering byte's assist bit is sent with the manual bit (pilot_aim).

## 1 Dec: SETA for every slot

X4's SETA ramp `0x72dac0` reads real time, and one player's SETA would set the speed of everybody's game. Before
1 Dec the SETA key was replayed for slot 1 alone (md/modes.xml Mode_SETA on every client) and refused for 2..N, so the
host's SETA ran for both players. With the SETA module (native_gate_seta) the key rides the record for every slot like
the travel key; the activity is each player's request and the gate sets the speed.

## 1 Dec: a menu over a player 2..N's flight in travel

Player 2 opened the map in travel mode, and at the next tick the travel drive went off and the ship came down from
571 m/s to rest in about 4 s; another time the travel stayed on but the ship was held at its normal top speed, about
157 m/s, until the map closed. X4 keeps its own player's travel drive and speed setting through a menu ('stop ship in
menus' off): the menu's SPACE off edge takes the flight control, and X4's release `0xd9c250` hands the ship to its
agent in mode 6 (the ship's travel drive runs: `0xea1bb0` at `0xd8dd3b`) or 5, through the pathing manager's order
(`0xeac900` -> PathingManager::AddOrder `0xeacd40`). For slot k the same release in slot k's scope left the ship
without its travel (the cause was not seen: the order is the pathing manager's, run outside slot k's scope, where X4's
player is player 1). Now, for a slot 2..N that sits at its controls, flies by hand (no autopilot) with travel on or its
travel drive running, and 'stop ship in menus' off, the menu's off edge keeps the flight control on, so the ship's own
controller keeps the drive and the speed setting (client k sends no flight input while its menu is open: nothing else
changes). The on edge that closes the menu finds the flight control on and leaves it so: X4's own off edge always
clears it, so an on edge that finds it on, in travel, is a held menu's (a take at a sit-down sets the byte too, but no
ship sat down into runs travel). Only the HUD's own edge runs both times. The rule reads the simulation only (the
slot's store in its scope: flight control, autopilot, the option, the activity, the drive), the same on every client,
a hot joiner too (the flight byte rides the store). Player 1, a walking or standing slot, the autopilot, any other
activity, and 'stop ship in menus' on: X4's release as before.

## Drops: the release record

A dropped slot's first silent tick (protocols 4 and 5, or an ABORT of an absent or rejoinable slot) replays its held
states and ranges released and then the stop action (`0x7b`, `0xd86c80`: the occupied ship's engine target to 0): its
ship comes to a stop under flight assist instead of flying on with its last keys. The held values come from the replay
itself, so they are the same on every client. The mouse steering is neutral by itself (no frame).

## 4 Dec: scripted mouse look

A live station walk parted for four ticks under a person's fast mouse look. A scripted mouse look now goes the way a
person's does: with slot 1 or this client's own slot walking, the camera's handlers here and the value recorded for the
walking one in the replay, the window's focus and the device state taken as a person's at the controls.

## 5 Dec: record version 5

The camera pick of a tick with the primary trigger (PSTK_FLAG_PICK: the capturing player's bomb launcher aims and
throws by it, pilot_bomb) and the stall mark (PSTK_FLAG_HITCH, 128 since the pick has 64: this client's capture came
PSTK_HITCH_MS, a second, or more of wall time after its previous one with no save of its own between; with SETA armed
the session stood still here, which cancels SETA for everybody at the record's apply tick). The bound is the relay's
own stall report bound. A save (periodic, milestone, player or join save) holds every client's step on purpose, so the
save's wall time is noted and a capture right after it is no stall.

## 6 Dec: the control options held

The options were in every step's receipt, so a player who turned one over in X4's options menu left the others'
session at that step (and most of them change how the ships fly). Their values at the session's first replayed step
stay: a different one is put back as soon as X4's UI has run and before every step's receipt and replay, so no step
reads it. The menu and the player's config.xml keep what the player chose; the probe says that multiplayer keeps it the
same for every player (held=), and the launcher says so at the next start. Not held: the points of the mouse response
curve (on the heap; the receipt samples them).

## 6 Dec: the pad's steering axis

X4's default pad steers sideways with the range STEERING_PRIMARY 0x15 (0x16 is STEERING_SECONDARY), and X4's handler
`0xd87f70` makes it the yaw or the roll axis: `0xd88151` / `0xd881b0` pick one, `0xd87c10` (yaw) or `0xd87d00` (roll)
negate it when the range set at input `+0x6340` holds that axis (inverted) and write `0x2f4b720` / `0x2f4b728`, which
`0xd95180` flies the ship with. Neither id was recorded, so it ran on the player's own PC alone: player 1's ship turned
there and on no other client, and a player 2..N's write went with its presentation scope. Now the player's own client
makes the same choice and records the axis it gives (STEERING_YAW 1 or STEERING_ROLL 3, whose cases of `0xd87f70`
take the value as it is), so every client replays it like any other axis and needs nothing of this player's settings.
The choice: primary is yaw and secondary roll, the other way round with the player's axis toggle (player `+0x6ab0`);
with adaptive joystick steering (input `+0x9129`, or `+0x912b`) primary is roll when the ship's steering mode
`0x2f4b787` (`0xd8dfa2`, from the ship's turn rates) equals the toggle, else yaw, and secondary the other. Slot k's
mode is its stored bank's and its toggle its own player's: the bank in the image is player 1's ship's. When the choice
changes under a held stick the axis it drove gets a 0, unless the other range drives it now. With adaptive mouse
steering `0xd88a10` asks the same two values whether the sideways mouse is yaw or roll: on the client of slot 2..N the
canonical call has player 1's, so for the length of the body it gets its own slot's.

## The receipt buffer

PSTK_FRAME_TEXT holds the receipt for every slot with every part armed (about 400 bytes with eight slots): a 320-byte
buffer held six slots and stopped an eight-slot session at its first step.

## 8 Dec: the readable layout

The module became an umbrella with fourteen parts in `players/input/pilot_stock/` (text only: the gate DLL's code is
unchanged). `pilot_stock_view.h` and `pilot_foot.h` stay included where they were, between the second and the third
part.

## 24 Dec: the item keys, the comm key and the map's own keys

A player's report: the keys for the laser tower and for the comm did nothing, whatever they were bound to. The ids stood
in the refuse list since the first stock mode, for player 1 too, while the same actions worked through the menus.

- **Flares 0x133, drones 0x149, deploy 0x159..0x15d** ride the record into X4's player handler
  `0x71bac0` in the slot's scope (`pstk_item_key`; with the UI replay's flight family). `c_kept_item_keys.h` stands around
  the handler:
  - *Flares.* The core `0x4ecb90` takes one off the stock and refuses while the macro is in the ship's release list
    (`+0x670`). It makes the entry only where the ship is active at its attention, so with sector loading on a second press
    was refused on the pilot's PC and accepted on the other: other counts. Now the ship's cooldown word (`+0x678`, X4's own
    for the flares of scripts, saved with the ship) decides on every PC: now + count * 1.2 intervals + 0.1 s (X4 waits 0.8
    to 1.2 intervals between two flares). An entry left over on one PC is set aside while the handler runs. The flares
    themselves leave in the ship's Move, whose draws are the ship's own.
  - *Deploy.* X4 copies the stock into a map ordered by the macros' addresses and takes the first of the highest price.
    None of 9.00's items tie; for mods the first by name is left in the stock while the handler picks.
  - The thread's random word is one of (step, slot, key) while the handler runs and is put back after it.
- **The last item again 0x15e..0x160** (of any kind, of the satellite kind, of the mine kind). X4 keeps the three macros in
  its player entity (`+0x8a708`, `+0x8a710`, `+0x8a718`), saved with it; the entities of slots 2..N are the gate's own and
  in no save, so a joiner does not have them and would not launch. So the key is the presser's PC's (`pstk_repeat_key`):
  `ui_compslot/c_kept_repeat.h` reads the presser's own macro and sends the launch by its name, as the ship menu's (`uirep_call`,
  LaunchSatellite and its like, which end in the same cores). None aboard: X4's handler runs with the word empty (its sound).
  The local display keeps the universe pointer on player 1. Its presentation scope supplies the occupied ship,
  but omits those three words. For slots 2 to N read the slot's own player, check its ship against the occupied
  ship and preserve player 1's word when playing the sound. After a resync players 2 to N have no last item
  until they put one out.
- **Comm 0x81** is the player's own PC's (`pstk_verdict`: local with the conversation family). X4's handler `0x3570d0`
  would start the talk on that PC alone; `ui_compslot/c_kept_comm.h` asks X4 whether the talk is possible and hands the
  target's pilot to the Lua core, which starts the conversation as it does for a person clicked on foot. X4's no runs X4's
  handler: its sound, no talk.
- **The open map's keys** 0xd0 (Shift+A), 0x142 travel mode, 0x143 SETA, 0x107 remove order: the map's script handles them
  and the calls it makes were captured already; only the ids were refused.
- **Guidance 0x13f** (a course to the target, or its end) is the player's own PC's. X4's handler reads the soft target, which
  is each client's own, and ends in the same two functions as the menus' SetGuidance and EndGuidance (`0x72cb00`,
  `0x72cd10`); a course is each client's own already (guidance_local.md).

- **The wing keys 0x157 / 0x158** (attack my target, resume). X4 posts an event to its player, and its script's cue hears slot
  1's player and asks this PC's own soft target. So the key is the presser's PC's: `ui_compslot/c_kept_wing.h` keeps it for
  the Lua core (`S.wing_key`), which sends the target it sees now as a signal of ours; every client's MD cue `WingKey` runs it
  as the presser's own (K.SLOT_SIGNALS): the ships that follow its ship drop their orders and attack, or follow again,
  and one pilot answers.

Status, once one was used: `item_keys= flares=out/early item_ties=`, the same on every PC, then this PC's own
`flares_aside= comm_keys=asked/refused/lost repeat_keys=sent/none aboard wing_keys=`. X4's mine launch (`0x4e9ba0`) puts the rest of a
mine that comes in several into the release list too, near or far; no mine of 9.00 has more than one.
**A key can be closed without a build** (`native_gate_pilot_keys_closed`, a session default: `'none'`, or X4's action ids in
hex with commas, `'0x15d,0x81'`). The presser's PC refuses it as it refuses pause (`pstk_key_closed` in front of the
dispatch, a PILOT_NATIVE_REFUSED row at the press); the other PCs only play what a presser sent, so PCs with different lists
stay in step. A list that cannot be read stops the arming (`closed_keys`). PILOT_STOCK_ARMED names the list (`closed=`).

The teleport keys 0x16c / 0x16d work since 25 Dec (ui_compslot.md). For good: pause, save, load and the reduced speed mode 0x176, which slows the whole game's clock
(`0x122c070` ends in X4's time warp factor).

## 25 Dec: the focus rule goes by what X4 alone does

The rule exists for two X4 on one PC, but it asked whether this process owns the window in front. X4 alone (read in its
code) takes its keys from window messages, which Windows sends only to the window with the keyboard; it lets go of the
held keys by itself when its window goes to the back; its sticks and pads are read behind another window too
(DirectInput in the background, XInput without a question); only its mouse movement asks for its own window in front.
So what X4 itself hands over (`pstk_takes`) counts unless the window in front is another X4's (window class "X4",
another process): a stick flies on while the player clicks on another monitor, as in X4 alone, and nobody who types in
another program steers the ship, because those keys never reach X4. The cursor and the aim (`pstk_focused`) stay
neutral while another window is in front.

This was written for two reports of 0.29.2 (no menu by the keyboard any more) and is NOT their cure: `unfocused_drops`
is cursor / aim / keys, and its keys were 0 in both. `front_other=K/R` in the PILOT_INPUTS row: keys and ranges that
counted although the window in front was not ours. The row FRONT_WINDOW (native_gate_chat.lua) names the kind of window
at each change.

## 25 Dec: the last key X4 handed over

The two reports could not say whether the player pressed nothing or the key got lost on its way. `key=N@T/K/I` in the
PILOT_INPUTS row: how many keys and buttons X4 handed over (taken or not, no sticks, no scripted ones), and the last
one's step, kind and action number; never a letter. X4's text mode (ActivateDirectInput: a text field is active) drops
nearly every key in X4's window procedure, before that count. The chat's rows: TEXT_MODE at each change, MENU_STATE
each minute (menus open, last key, text mode since which step, window in front), TEXT_MODE_OFF when the mode was on
for 2 s with no menu open, or at /unstuck: it is then switched off.

## 25 Dec: auto roll, each player's own

A player has "Auto roll" off in X4's options, stands banked, and in a session the ship turned itself level: the option
was held at X4's default for everybody, because X4 has one byte of it and flies every player's ship by it. The owner:
each player's own, as X4 alone does it.

Who reads the byte `0x2f4b9be` in X4 9.00: the flight of a ship by its player (`0xd94700` and `0xd9bdd0`, both under
`0xd95180`: they leave the solver's mode `+0x58` at 0 with the option off), the two autopilots of the pathing pass (slot
5 of U::Path::PlayerAutoPilotBehaviour `0xed09f0` and of U::Path::PlayerAutoPilotBehaviour2 `0xed8a00`), the script word
`player.input.autoroll`, the options menu, the HUD's sign, the key. So (`c_kept_flight.h`):
- the player's own PC puts its choice into every record: the steering byte's bit 3, 0 for X4's default, so the record of
  a player who set nothing is what it was. The bits from 3 up are for such options, in every record, aim or not;
- each step every client takes every slot's choice from that slot's record; a slot without one has X4's default;
- while the world runs, X4's byte is slot 1's choice, and slot k's inside slot k's scope: whatever X4 asks of its player
  (the script word, a reader nobody knows) answers the same on every client;
- while this client's UI runs, the byte is this client's own: the menu and the HUD show it, a change there is taken over
  when the UI has run, a change by anything else at the next step. Player 1's client has no presentation scope, and its
  menus move inside the picture's call (`perf/pipe_hud`, mode 4), so the byte is shown there as well;
- the autopilots run outside the scopes and answer by the slot whose ship they fly (`players/slots/pilot_travel`).
X4's own key for it (action 0x14a, refused until now) runs on the presser's PC as in X4 alone: it turns the byte, and that
is taken over at once, before the ships are flown.
Nothing is held and nothing stands in the receipt, as for the aim assist (`native_gate_pilot_aim_own_options`, the same
switch). Row PILOT_INPUTS, `fly=OWN/SLOT 1.SLOT 2.../turned/told`: 1 = off; how often this client's option was turned;
how often a slot's choice changed by a record. Behind a load a ship is flown by X4's default until its player's first
record is applied, the input delay later.

### Collision avoidance

The same road with one bit more (`PSTK_FLY_NO_AVOID`). X4's byte `0x2f4b9cc` is asked by the options menu, the HUD's sign
(`0xb02760`) and one place that moves a ship: `0xd96dc0`, the end of a flight by its player (`0xd95180`): on, it sends rays
ahead and leaves four numbers in the player's controller (`+0x194d0` to `+0x194dc`), off, four zeros. Nothing is
remembered from step to step, no autopilot asks it. The options stand in one table now (`pstk_fly_options`): byte, bit,
and the byte's value without the bit.

### Boost toggle

`PSTK_FLY_BOOST_TOGGLE`, on = X4's byte `0x38f52d7` is 1 (its default is 0, so the bit says the opposite of the other two).
X4 asks it in its handler of the boost key (state 0x11, `0xd870b0` at `0xd8783f`), and that handler runs on every client
when a player's key is replayed: inside the slot's scope, behind the slot's choice of the same record. The look ahead for
the own ship (`presentation/render/own_throttle`) asks for this client's own choice, not for the byte.

### Maintain speed in menus

`PSTK_FLY_MENU_STOPS`, on = X4's byte `0x2f4b9bf` is 1 ("Maintain Speed in Menus" off). X4's own default is 1: a menu stops
the ship. A session flies on under a menu since 0.24, so a record without the bit says that, unlike the other three, whose
missing bit is X4's default. X4 asks the byte when the flight control is released for a menu (`0xd9c250`: the throttle's
setpoint to 0 and the travel drive's end), in the step of a ship whose player has a menu open (`0xd97e80`) and in the
player controller's test (slot 50, `0xd9c020`, which nobody calls by the table); the first two run on every client in the
replay, inside the slot's scope. The menu hold of a further slot (`pstk_menu_hold_wanted`) had the option in its rule
already: with the bit set X4's own release runs.

Turned to "stops" inside the open menu, X4's own player's ship stops in that step: its flight control is off already and
the player's step sees the byte. A further slot in travel has it still on (the hold), so the edge the hold kept back is
played in the step of the first record with the bit (`pstk_menu_hold_turned`), without a second event for the HUD. A
slot's first record never counts as turned: a late joiner's would. The session's start forgets who had one, so
that the players who were there before a Resync and one who comes with a new X4 say the same of the first record.

## 28 Dec: direct mouse steering for players 2 to 8

X4's direct mouse steering (key 0x144) sends ranges 0x1d to 0x20 to `0xd87f70`, which writes the mouse's way to
`0x2f4b744..74c`; the cursor read `0xd88a10` turns it into the steering output `0x2f4b738..740` and sets the way to zero.
The ranges are local ones, so on a presenting client the handler ran inside the presentation scope, and its end put the
bytes back before the read: the mode did nothing for players 2 and up. The client now keeps the way itself
(`pstk_direct`), taken inside the scope and laid under the one cursor read the record takes.

The read also moves the output from its last value towards the new one (at most twice the frame time a frame). In a
session the last step's replayed record stands there, for player 1 six steps old, for the others player 1's. Both now
begin from this client's own last value, as X4 alone does. Status: `direct=kept/read` in PILOT_STOCK_STATUS.
