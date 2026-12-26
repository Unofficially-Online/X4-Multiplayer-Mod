# Pilot travel: history

The module: `players/slots/pilot_travel.h`. Newest last.

## 25 Nov: player 2's travel drive did not tell its player

Measured as X4's own player and as player 2 with the same script (an autopilot to an accelerator, a stop, a
superhighway): X4's own player's activity read travel from the autopilot's travel start until the superhighway's entry,
where the computer showed "Travel Mode disrupted" and the ship left the highway's far gate at 157 m/s. Player 2's
activity read none all the time, and its ship left the highway at 2.2 km/s with the travel drive running.

## What X4 does (9.00, read in the image)

Three routines run a ship's travel drive:
- start `0x6d8bf0`: from the ship's StartTravelMode event `0x6d0f10`, the activity setter `0x710ed0`,
  ForceStartTravelMode;
- stop `0x6d9190`: from the ship's StopTravelMode event `0x6d0f20`, the setter's teardown, a container, scripts;
- disrupt `0x6d9600`: from the TravelDisabledEvent a DisableTravelInfluence posts (a superhighway's, for one) through
  the Object slot 258 thunk `0x6d0a70`, damage `0x51fa70`, DisableTravelMode scripts, the player's controller, and the
  action handler `0xd86c80` (a key's: already in slot k's scope, pinned by pilot_native).

Each asks whether the ship is X4's player's (`0x9f7860`, the universe player's ship) and tells that player only. The
start and the stop post TravelModeChargeStarted / TravelModeStarted / ChargeAborted / TravelModeStopped on it, and
U::Player answers them with Start / StopPlayerActivity, so the activity follows the drive. The disrupt stops the
player's travel activity (StopPlayerActivity `0x9fd330`: the activity's end tears the drive down and the computer says
"disrupted"), where for another ship it stops the drive directly (`0x6d9190`). For slot k's ship none of that reached
P_k.

## The fix

Eleven calls of those routines go through trampolines on this module's page to one rule, and four of their posts on
X4's player go to a second rule (the setter's own activity event is ui_replay's). When the ship is a seated slot 2..N
ship and no scope is open (the frame thread, no presentation scope, P_k where its seat says, as the scope's end
checks), X4's routine runs inside slot k's scope: the universe player is P_k there, so X4's own player test answers
slot k's ship and X4's own steps tell P_k. The adapter's travel start that a start routine's own event asks for runs
when the routine has returned, still in the scope, as md/modes.xml does for X4's player. A disrupt whose slot had no
travel activity before also gets X4's direct stop of the drive inside the scope, so no drive is left running. Slot k's
scope open already (its own input's replay): X4's routine as it is. Another scope open, another thread, or a scope that
cannot open: X4's routine as it is, counted.

The posts: inside slot k's scope X4's post is on P_k and X4 delivers it to P_k's own listeners only, at once, while
the scripts nobody owns listen on player 1's object (md/notifications.xml's "Travel Mode charging", for one). A copy
goes to them as slot k's after X4's post, only for an event X4 delivered at once (immediate, due before now + 0.0001 s).

Not covered: md/modes.xml's sounds and cockpit tint for slot k's travel start; the Linux gate.

## 6 Dec: the cruise under a menu

In a hand test player 2 opened the map at 2,224 m/s out of travel, and its ship came down to 290 m/s by the time the
map closed, five seconds later; player 1's throttle was at 0. A menu over manual flight hands the ship to its Agent
(`0xd9c250`: steering model 6, behaviour 0x28, U::Path::PlayerAutoPilotBehaviour), whose slot 17 `0xed0a60` gives the
player's Agent (`+0xf79`) its speed: the forward key's input `0x2f4b790`, else the throttle `0x2f4b760`, times the
Agent's top speed `+0x364`. The pathing pass calls it, where those globals are player 1's, so slot k's ship flew at
player 1's throttle. Slot 5 `0xed09f0` (does the ship roll level) reads player 1's roll input and assist likewise. Both
vtable entries now go through a rule: for slot k's ship the same answer from slot k's own stored values; for any other
ship, or with slot k's own scope open, X4's answer.

## 25 Dec: the autopilots and auto roll

Auto roll became each player's own (`docs/native/history/pilot_stock.md`). The cruise under a menu asks slot k's choice
instead of X4's option. The autopilot, U::Path::PlayerAutoPilotBehaviour2, has the option alone as its slot 5 (`0xed8a00`:
`movzx eax, byte [option]; ret`); the pathing pass calls it outside every scope, where the option is slot 1's, so its
entry now answers with the choice of the slot whose ship it flies. It is taken with the two entries of the cruise and
checked the same way; the function's own bytes are its pin.
