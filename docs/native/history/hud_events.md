# HUD events: history

What was found, and why the code is the way it is. The module: `src/native/engine/presentation/ui/hud_events.h`. Newest last.

## 6 Dec: the weapon panel of player 2

A player 2 bought guns at a wharf; they shot, but the flight HUD's weapon panel did not show them.

What X4 does (X4.exe 9.00, read in the image). The crosshair script (ui/core/lua/crosshair handling.lua) counts the
ship's weapons and turrets in initWeaponPanel only: at the UI's load, when its presentation is unlocked (a sit-down),
on 'weaponGroupChanged' and on 'teleportSucceeded' (the radar's script takes the latter too). Those two come from
listeners (0xb1fc10, 0xb1fa30) tied to the universe's player of the moment the UI loaded: player 1 on every client.
X4 posts the group event (0x4e54c0, 0x4e5880, 0x4e6730) on the universe's player, and only for a ship with a player at
its controls, so a slot 2..N's event never reaches its own panel.

MD's raise_lua_event does not reach it either: it queues the name without the 'named' flag (0xb3af30 ->
UI::CUIController slot 0x200 -> 0xb39a50), and the UI's frame (0xb380f0) hands such a name on as 'genericEvent', which
only the menu scripts take. Client 2's panel kept asking for player 1's guns after it.

The fix: the same slot 0x200 is called with the flag set. The UI's frame then fires the event by its own name on every
presentation's contract (0xb39970, as X4 fires 'shootinput'), in this client's presentation scope, where the scripts'
questions are answered for the slot's ship. The queue has X4's own lock. Which event and when is the UI replay core's
hud_watch (native_gate_ui_replay_core.lua). Refused on client 1 (X4's own events), off the UI thread, and when a pin or
the controller's class is not X4's.

## 6 Dec: the active mission of player 2

In a continued game, player 2's mission progress looked reset. X4's HUD looks at the mission manager's active mission
when it is set up and at two of the manager's events: the mission panel (ui/core/lua/monitors.lua) at
U::MissionInfoUpdateEvent (posted by 0x113b5a0), and the yellow mark's UI::ICom::MissionObjectiveScanner at
U::MissionObjectiveHintUpdateEvent (type 0x100, the mission at +0x18). At a load or a join that first look finds X4's
one active mission, player 1's, before a client of slot k presents slot k; slot k's own is put in the gate's table,
which posts nothing. Screenshots showed player 2's panel and mark on player 1's mission for 30 s, right from the moment
X4 posted both. A player without an active mission has no call of X4's that makes it look again:
SetActiveMission(none) over none does nothing.

The fix: the probe asks here once, at the same tick on every client (the window's start, a joiner's handover). X4's own
post of the first event, and the second one made as X4 makes it (0x113cde0), with the mission the manager shows: in
this client's presentation scope (slot k's, none or not), on client 1 as it is. Both are dispatched at once to the UI's
listeners; the thread's random word is put back. Nothing of a mission changes.

## 25 Dec: player 2's radar hung in player 1's ship

In a new game player 2's radar had their own ship in its middle, but it was turned like player 1's ship: the arrows and
the disc stood askew as soon as the two ships were not parallel. X4 has one radar map (the third of its map table,
0x3d19a78). SetRadarRenderTarget2 (0xb0abb0) makes it only when there is none (0x773090), in the cockpit its player sits
in at that moment, and UnsetRadarRenderTarget (0xb01aa0) takes it away. At the load X4's player is player 1 on every
client, so the map is hung in player 1's cockpit. X4 itself gets rid of it on the way 'first person' to 'cockpit'
(ui/core/lua/monitors.lua: allowRadar false, then true); a slot 2..N's first presentation runs both in one frame, and X4's
UI keeps only the last (CXAnarkController::ChangeUI: "duplicated call"). 'teleportSucceeded' only gives the old map
another ship to look at. In a player's log it stayed so for about 1,000 steps, in our games to the end or a Resync.

The fix: the event X4's radar option raises, off and on (UI::CUIController slot 77, 0xb447d0; SetHUDRadarActive calls it
behind its write of the setting, which is not called here). The script then takes the map away and makes it in the ship of
this client's presentation. The events of the contracts are kept one by one, so both arrive. When: each new ship of a slot
2..N (hud_watch, K.hud_radar), only while the player has the radar on and the story has given it; told again, five times at
most, until the map is another one. Row UI_HUD_RADAR says made_anew or kept.

## 25 Dec, later: the radar that leaves with a passenger

Two test games, mirror images of each other: one player flies, the other rides along and teleports off the ship. From that
step the driver's radar was turned by another ship in every picture to the end (3,209 with player 1 as the passenger,
3,064 and 3,105 with player 2), on 0.29.3 as well: the ship its map hangs in stood in a zone while the driver was on a
highway. The row RENDER_RADAR names the map's parents now (ids: map, cockpit, ship, ...), and every client looks whether
the third is the ship its own player occupies; at the second look in a row where it is not, the map is made anew as above
(why=left). Player 1's client too, without the scope; there the events for the weapons and the ship stay X4's own.

## 1 Jan 2027: one player's new objective was announced on everybody's screen

Reported from a game on 0.29.9.4: when a player got a new mission objective, the others' screens announced their own,
unchanged objective once more. By reading, no game: X4 posts U::MissionInfoUpdateEvent (0x113b5a0) when the objective of
the manager's active mission is set (0x113c340, 0x113d020 with 0x113cbd0 compare the mission with +0x78). Each player's
own mission stands there while that player's scripts run, on every client (mission_owners.h), so the comparison says yes
everywhere. The event names no mission, and X4's ui/core/lua/monitors.lua blinks whatever mission it is given at every
such event, changed or not. In a game of one that is never seen. The progress bar's event is of the same kind.

The fix (`hud_events/c_kept_news.h`): the events go out as before. Only the HUD's scripts listen to them
(NotifyOnMissionInfoUpdate, NotifyOnMissionObjectiveBarUpdate); X4 hands an event to a listener through the event's own
Dispatch (0x974e30 and 0x974e70, 19 bytes each: a jump to the listener's table slot 0x758 and 0x750). Both begin with a
jump to a page of ours, which asks whose scripts run: this client's own player, its HUD or its plotted course, then X4's
bytes go on, with the caller's stack arguments untouched (the listener reads one). Another player's: held back, as long as
the bytes of this client's own mission before its targets are those of the last announcement. If they are not, something
of the own mission changed without a word (a script outside every player's scope), and the event passes, as it did before.
The first one of a session is held back too, and the own mission as it stands then is the known one: the HUD is told to
look again 24 steps into every session anyway.

Status, in the MPP row: ` news=on/passed/held/changed/why`. The sound that goes with an objective is no part of this: it
starts on the player whose scripts run, and another player's has no place on this client (pilot_present.h).
