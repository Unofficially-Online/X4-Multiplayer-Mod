# UI compslot: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/ui_compslot.h`. Newest last.
Package 1 of the player actions ("suit and seat"); the class table is shared with package 3 (on-foot clicks).

## What X4 does (pinned 9.00)

The export PerformCompSlotPlayerAction 0x1b5450(UIComponentSlot *slot, uint32_t index) (slot = {UniverseID component;
const char *connection}) finds the component (0xced70, mode 4), resolves the connection by the hash of its name and
asks the component for its action container (vtable +0x1338; Ship 0x7d84d0). A container is
U::SingleActionContainer / InstantActionContainer / MainTypeInstantActionContainer (one action at +0x10, perform
0x3508e0) or U::MultiActionContainer (a vector of actions +0x10..+0x18, perform 0x350d60). The export calls
container->perform(index) (vtable +0x90), which runs the action's own execute (the action's vtable +0x10), and
destroys the container. The actions are U::Action classes, most of them U::TimedAction<5>: U::CycleAirlockAction
(vtable 0x2b45758: its execute posts U::AirlockCycledEvent, whose handler in the room 0x773340 puts the player into a
spacesuit through 0x70efd0, the eject of pilot_death), U::ControlPositionAction (0x2b45548: take a control position,
the seat), U::ActivateTransporterRoomAction (0x2b45a38), U::TeleportLuaAction (0x2b84840), the consoles, the crates,
the doors and more. The menu (menu_interactmenu.lua) lists them with GetCompSlotPlayerActions and calls the export for
the one clicked. Before this module the guard refused the export (group flight), so nothing on foot could be used.

## The mechanism (12 Nov: seat click and transporter terminal live with real clicks)

- Claim: the export's guard entry is this module's (uiguard_claim, as the docked menu's GetUp is pilot_foot_guard's).
- Class: two entry hooks sit on the containers' perform functions. Outside a call of ours they pass (X4's own
  callers). In a peek they note the class of the action asked for (its vtable's RVA) and answer 0 without running
  it; in an apply they run X4's perform when the class is the one the event names.
- Capture: in a local phase on the capturing client the export runs once as a peek through the guard's trampoline
  (the container is made and destroyed, nothing is performed); the class is looked up in the verdict table for this
  client's slot. Allowed: one native event (op 0x08: the component's reference, the action's index, its class, the
  connection's name) and the menu gets true; else the guard's refusal with its info line.
- Apply: every client at capture + delay, slot 1 canonical, slot k in its scope (the replay's native events): the
  reference resolved (gone: stale), the export through the trampoline as an apply. An action that is no longer there,
  or is of another class now, performs nothing on any client (stale).
- Verdicts (`uics_verdicts`): per class which slots may use it; a class goes in with the handling it needs. Slot 1:
  the airlock and the control position (X4's own player; pilot_death adopts the vehicle X4 puts it into). Every other
  class and slot is refused, its class named in the status (last=).

## Seats and airlocks of players 2..N

- Seat: a walking slot's click on the control position of a seat in its own ship is not performed (X4 would seat its
  own player, slot 1's). The click becomes the slot's GET_UP with the value PFOOT_SEAT_CLICK in its stock record,
  which is its sit-down while it walks (pilot_foot_slots `pfslot_get_up`; the get-up key itself, value 0, does nothing
  while it walks, as for X4's own player). A seat of another ship stays refused.
- Airlock: the airlock of the slot's own ship is captured as an event of this module and at the apply never performed
  (X4's event would eject its own player): the death module takes the slot out into a spacesuit of its own
  (pilot_death pvehk_*, needs native_gate_pilot_death_suit).

## Instant actions without the menu (11 Nov)

On foot the target system (targetsystem.lua startSofttargetInteraction) shows a target element for what the crosshair
is on (a seat: "Take Command of Ship") and, for an element with an instant action, a click or the interact key calls
the Lua global PerformAction(messageID, n) (0xb10b70: the message of the id (0xad6ec0), its action container at +0x90,
perform(n-1) through the same vtable slot +0x90). The guard refused it (group flight): in the plain game one click on
the pilot's seat sits the player down, in a session nothing happened (a real click in a test window showed `refused
by=PerformAction`). Its guard entry is claimed too: the message's component and connection come from X4's own
GetMessageDetails3, the class from the container read in place (nothing that performs is called), and from there the
capture is the menu's.

## Transporter terminal (from 16 Nov)

The transporter room's terminal (U::ActivateTransporterRoomAction, an instant action; in a small ship the keypad at the
back of the cockpit: "Use Transporter Room"). Its execute (0x35d5c0) only opens the menu TransporterMenu for the room
(UI, this client's), so for a walking slot at any transporter's terminal (its own ship's, or a station's booth; a
room test on 21 Nov found the own-ship rule refused player 2's click on its dock bay's booth) X4's own PerformAction
runs (through the guard's trampoline, in the presentation scope the UI is in; no event), and X4's own check of the
action (the floor under the player must be the transporter's) decides as for its own player.

The menu lists the room's targets (GetValidTransporterTargets2); every way out ends in the export
TransportPlayerToTarget(UIComponentSlot) (0x1bcc70), which moves X4's own player and was refused by the guard. Its entry
is claimed. "Use Spacesuit" is a zone (the menu's own test, class 0x6d): for a walking slot 2..N that may leave, it
becomes this module's event with the airlock's class on the slot's ship, and at the apply the slot goes out into its
own spacesuit as through the airlock. Slot 1 is X4's own player: its "Use Spacesuit" is the event with the command's
own class (U::TransportPlayerToTargetAction, vtable 0x2c49cb8), applied on every client by X4's export itself: its
execute 0xef3bf0 finds the zone and runs the eject 0x70efd0 at once, and the walking pass adopts the suit. Any other
target is a place to travel to (a station's dock area, a room, back to the ship): the same command with the
transporter connection's name, X4's own transport (16 Nov for slot 1; 17 Nov for walking slots 2..N, whose player
pilot_foot_transport carries at the apply).

## Slot 1's seat and the crosshair (12 Nov)

U::ControlPositionAction's execute (0x35b8a0) first asks the action's own "possible" (its vtable +8, 0x35b400) and does
nothing when that says no. The check reads the crosshair of the process it runs in: X4's player's pick record (+0x6c80
the hit, +0x6c88 the component, +0x6c90 the element, whose interactable 0x8c2c00 walks up to) must be on this seat.
The record is the frame pick of this client's own camera, so on every client but slot 1's the replayed action passed
the class test, entered X4's execute and performed nothing. In a live two-person test slot 1's click applied, both
clients counted it applied, and the first digest mismatch came four ticks later (the seat's call stack allocated IDs on
client 1 only). The click was offered by X4 on the capturing client with the check true there; what is left of the
check is simulation state (the seat's owner, the distance) and the same everywhere. So for the apply of this class the
check is answered yes on every client: the action object gets a copy of its vtable with the one slot replaced for the
length of the call and its own back right after (also after a fault); the image and the class's real vtable are not
touched. Only with both functions pinned and the vtable's two slots being them; else X4's execute runs as it is
(seat=..:plain).

## Station control panels: hacking

Aiming at a station's control panel (in station interiors; md/gm_hackpanel.xml, rml_hack_object.xml) offers
U::HackPanelAction (vtable 0x2b45600), an instant action. Its execute (0x362b40) tests the player (possible 0x3637c0:
the frame pick on the panel, within 4 m, not hacked by this player before (the player's ControlPanelHackMemory at
Player+0x883b0), the money, the panel type's wares in the player's inventory Player+0x398) and then, for a type that is
a hack (the definition's flag, GetControlPanelInfo's ishack), only opens the question (UserQuestionMenu 'hackpanel',
UI). Its Yes calls the export StartControlPanelHack(UIComponentSlot, paneltypeid) (0x1bbf40), which finds the panel's
connection and runs 0x72a150 on X4's player at once: the same tests again, then the hack itself (the price and the
wares off the player, the station's module hacked through 0x443850, the player's memory of the panel, events
ControlPanelHacked on the station and U::PlayerHackedObjectEvent on the player: MD event_player_hacked_object). Nothing
waits or runs later. The guard refused both, so nobody hacked in a session.

Now, for slot 1 and for a walking slot 2..N: the action of a hack type runs X4's own execute on the capturing client
(the question, UI only; a type that is no hack, the access panels, would act at once and stays refused); the export's
entry is claimed and its call is this module's event (the class UICS_CLASS_HACK, the panel's reference and connection
name, the type's id). The apply runs X4's export itself, slot 1 canonical, slot k inside its scope, where X4's player
is slot k's own: its memory, its inventory, its event; the station is everyone's. A slot that no longer walks, or a
slot k outside its scope, does nothing (stale). The presentation's walking scope puts slot k's inventory on X4's player
(pilot_present `pres_foot_enter`), so client k's possible test and target monitor see slot k's wares. Not covered:
the memory of panels slot k hacked is P_k's, which no save and no join package holds (a joiner's P_k forgets them);
client k's possible test reads slot 1's memory.

## Placed bombs

A placed bomb's interact menu (U::Bomb's action list 0x848460): detonate it (U::TriggerBombAction, execute 0x359380:
the bomb's detonation with the universe's player as the one who sets it off), every bomb of the player
(U::TriggerAllBombsAction, 0x359640: 0x710970 on the universe player's list +0x6a40, as its secondary trigger), defuse
it (U::DefuseBombAction, 0x359ac0), detach it (U::DetachBombAction, 0x358fc0). In a session they were refused (no
verdict row). Each acts as X4's player: slot 1's canonically, slot k's in its scope (its player is X4's player there),
on every client at the same tick; the suit's launcher throws the bombs (pilot_bomb).

## Switches in the ring menu (31 Dec)

Six refused presses in three players' games of 0.29.7 (the line "That is not shared between the players yet"): the
status row's `last=` names the kind behind each: three times match speed (2b848f8), three times a laser tower's on and
off (2ab9908); in one game it is the last press of a game that had a single refusal. Neither had a verdict row. All 43
kinds of X4's actions were then compared with the rows: a navigation beacon, a resource probe, a satellite and any
other switchable thing were refused the same way. The five devices share one execute (0x363d50): off when the thing is
on, else on, at the running step's time. X4 allows it only for a thing the player's faction owns
(the switchable thing: any that works), so slot k's apply runs with slot k's company in the player faction's place;
with one shared company nothing changes. Match speed (0x366cf0) ends in what its key does (state 0x5b, 0xd9cd00), on
the flag and the set speed each slot has of its own.

The status row counts them by what X4 answered: `switches=applied:stale:refused`. Stale is a press nobody asked X4 about
(another action there by then, a player outside its scope), refused one X4 was asked about and said no to: the container's
perform (0x3508e0) hands the action's own answer back.

A refused press of this menu names its kind in the guard's row now, as the crosshair's does (`args=action/class...`).
Still refused, no scene yet: TowObjectAction, EjectRecyclableAction, ProcessRecyclableAction.

## Go to Ship (5 Dec)

Several players on one ship. The docked menu's "Go to Ship" (menu_docked.lua, offered to a player on foot) and the
undock key on foot with more than one ship there open the PlatformUndockMenu (menu_platformundock.lua): the ships of
the player faction docked at the station the player stands in, and for the one picked the export
TeleportPlayerTo(ship, allowcontrolling false, instant true, force true) (0x2019c0, its guard entry pinned 9.00): the
universe's player (Universe+0x230) and the ship (0x1551c0) into Player::TeleportTo 0x7154b0(player, ship,
allowcontrolling, instant, 0, force, now, NULL, NULL, 0) (the undock key's own call, pilot_teleport). For instant it
posts the U::TeleportEvent with the place 0x7143c0 picks (the ship's bridge or cockpit transporter), on foot, not into
control; force skips the player's own tests (0xcca590, 0x715080). In coop every player's ship is the player faction's,
so the menu lists another player's docked ship as well: X4's way aboard it. The guard refused the export, and the
transporter lists offer no other docked ship.

Its entry is claimed: a call with allowcontrolling false and instant true by a player on foot (slot 1: X4's player
holds no control position; slot k: walking, with the teleport module live) becomes this module's event: the class
UICS_CLASS_TELEPORT (U::TeleportEvent's vtable; no action has it, so no peek can name it), the ship's reference, force
in the index byte, the name "ship". The apply is X4's export through the guard's trampoline, slot 1 canonical, slot k
inside its scope, so X4's TeleportTo tests and places the same on every client; slot 1's event is X4's own handler,
slot k's reaches pilot_teleport's entry (`ptele_apply`). A slot that sits by then does nothing on any client (stale).
Never the pilot seat (allowcontrolling true is refused; the owner's priority on another player's pilot seat is a later
item). Refused and named in goto=: a seated caller (the docked menu shows "Undock" there, not "Go to Ship"), the map's
remote teleport (instant false: X4's fade and delayed path, not covered) and a call that may seat the player.

## Slot 1 at a post aboard another player's ship (5 Dec)

Slots 2..N sit at a secondary post (gunner, engineering, ...) of another player's ship through pilot_foot_slots
`pfslot_sit_post_aboard`; slot 1's seat on such a ship was refused outright. Now its click on a seat whose control
position (the action's +0x1c) is not the pilot's, while X4's player stands (no control position), is captured as any
seat of slot 1 and applied by X4's own perform on every client: X4 seats its player at the post (0x716670), as at a
post of its own ship. The apply gives no adoption window: slot 1's ship stays its own, and the walking pass takes X4's
player at a post of a slot's ship as at a post (pilot_foot `pfoot_post_other`, PFOOT_POST); a PlayerController there
would stop the session as before. The pilot's seat of another player's ship stays refused for slot 1 (other_seats=).

## A claimed ship's pilot seat for players 2..N (6 Dec)

Until 6 Dec the pilot's seat of a ship a slot 2..N may sit in (one it just claimed with the suit's repair laser or by
boarding, nobody else's) was refused here, so the claim chain's reseat had no click to come from: in a hand test
player 2 could not sit down in the ship it had claimed. `uics_seat_term` now lets that seat through (pfslot_may_sit).

## Talking to a person (6 Dec)

Clicking a person on foot did nothing for player 2 (17 clicks refused by the guard, class 0x2ae9150). U::Entity's
action list (0x55d9b0) is one instant action, U::FirstPersonAction (vtable 0x2ae9150), around a U::CommAction (its +8;
vtable 0x2ae91f0), whose execute (0x358bd0) asks the conversation manager for the conversation "default" with that
person: the interact menu's Comm without the menu. Captured as that: the person's ID is kept here and the Lua core takes
it in its frame (gate.ui_compslot_talk) and calls StartConversationFromMenu('default', person) as this player's click,
which the conversation family replays for any slot (conversation_owner). Slot 1, and a walking slot 2..N. Another
player's stand-in figure has nothing to say: the core leaves it alone.

## Deep scan from the interact menu (7 Dec)

A ship's (or a signal's) deep scan from its interact menu: U::BasicScanAction (vtable 0x2b87b90; U::Ship's and
U::TargetPoint's action lists, 0x7c7f90), the one action the scan key 0x147 performs too (scan_mode). Its execute,
ScanAction::Perform 0x3581f0, only calls U::Player's start 0x735000(universe player, target, data, 0), which is the UI
replay's generic call StartScan: captured on the clicking client, run by every client at the slot's replay inside its
scope. The class had no row, so the menu's "Scan" was refused for every player while the key worked (in a game of 7 Dec
player 2's three interact-menu performs in scan mode did nothing). Now the menu's click runs X4's own perform on the
clicking client, as the key does (no event of this module; X4's own tests in the start decide at the apply).

## Player 1's seat with sector loading on (24 Dec 2026)

Player 1's click on the pilot's seat is X4's own click, run on every PC. X4 looks for the occupant in each PC's own world,
and with sector loading on the ship's pilot walks on each PC by itself (docs/native/history/pilot_helm.md), so one PC could
seat player 1 and the other tell the pilot to leave. Now the clicking PC puts what it found into the two high bits of the
event's action byte (`c_kept_seat.h`; an action's number in its menu stays below 64, a higher one is refused).

At the apply a PC whose own world agrees runs X4's click as before. Where it does not agree:

- told free: X4's click runs so that the pilot is told to leave, then once more with the action's seat type set to one
  nobody has. X4 looks the occupant up by that type and seats the player by the control position, which stays.
- told taken or refused: nothing runs; the player stays on foot, as on the clicking PC.

With sector loading off the byte is the action's number alone, as before.

## A seat in another ship, slots 2..N, with sector loading on (24 Dec 2026)

A walker's room changes are found in its player's Move (`pfbody_move_drive`). With sector loading on that runs only on the
PCs that have the player in their world, so another PC still has it in the ship it got up in. The seat click of the stock
record carries a position and no ship: a player who walked into another ship of their own and sat down there was seated in
the first ship on every other PC.

Now such a click goes as an event of this module (class ControlPositionAction, the ship's ID, the position as four bytes;
`c_kept_seat.h`). Every PC first puts the player into that ship's cockpit room if it has it elsewhere, then sits it down.
The record's click means the slot's own ship on every PC (`pfslot_get_up`): a PC that has the player in another ship puts
it back first.

`UI_REPLAY` status, only once there was one: `seat_walked=A/B/C`. A clicks carried out, equal on all PCs; B the player was
brought to the ship first, each PC's own; C it could not be, always 0.

Open: who holds a post other than the pilot's is still asked in each PC's own world. When two players meet while one is on
foot in another ship, the other PC draws the walker in the room it knew until the next seat click. With sector loading off
nothing changed.

Test: scenario `seatwalked` (`tools/dev/action_tests.py`). Its op `walk_back` (`gate.ui_compslot_walk_back`) puts the walker
back into its first ship on the other player's PC alone, the state a walk leaves there; nothing but test scripts calls it.

## 24 Dec: the comm key

`c_kept_comm.h`: the key's handler on the player's own PC asks X4 (the offered action's check) and keeps the target's
pilot in `uics_talk`; the Lua core's next frame starts the conversation for everybody (`S.talk_click`). Details:
`docs/native/history/pilot_stock.md`, the same day.

## The two teleport keys (25 Dec)

X4's key for the teleport to the target (0x16c) and the open map's own (0x16d) were refused for everybody; two players
pressed one of them in 52 games. X4 registers 0x16c with the handler 0x3574c0 while it offers the action
(U::TeleportLuaAction, vtable slot 9; slot 10 takes it back), for the target at 0x391f440. The handler asks slot 1
(0x3664e0: a ship or station of the player's, or an ally's station, no drone or deployable, and Player::MayTeleport
0x715330: research, range, size) and calls Player::TeleportTo 0x7154b0 with the fade; on a no it makes the sound "not
possible"; while the player talks it does nothing at all. The map's script asks CanTeleportPlayerTo for what is selected
and calls TeleportPlayerTo(id, false, false, false). From the helm X4 goes at once; on foot X4 offers a target only
where it has one.

The fade runs on one PC, so both keys go the way of the map menu's Teleport (K.map_teleport): the key's target, after
X4's own yes, or the export's call that is not instant, waits in `uics_go`; the Lua core's next frame takes it
(gate.ui_compslot_talk's third value, S.talk_click), stands the player up if they sit, asks X4 again and sends the
instant event. Slot 1's address needs no table row: 0x3664e0 does not read the action, so its pointer (0x38f06f8) is not
asked. Rows: UI_TELEPORT_KEY, UI_MAP_TELEPORT; `teleport_keys=asked/refused` in the item_keys part of PILOT_INPUTS.

## Player 1's first click on the pilot's seat (29 Dec 2026)

X4's click on the seat of the ship's NPC pilot tells him to leave and seats nobody. uics_seat_way now answers that click
with two calls in the same step, on every PC: X4's click as it is, then once more with the action's seat type set to one
nobody has, which finds no occupant and seats the player by the control position (the way built on 24 December for a
seat the clicking player's PC had seen free). Only X4's pilot position is treated so; every other seat, a free one and a
pilot who refuses are X4's click alone. The second of two quick clicks finds the player seated and is X4's click alone
as well. Counted in `helm_first=` (docs/native/history/pilot_helm.md).
