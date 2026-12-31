# Pilot fire: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_fire.h` and
its parts in `players/slots/pilot_fire/`; its Lua calls are in `determinism/physics/hit_native/hit_native_lua.h` today. Newest
last.

## 29 Oct: firing through X4's own weapon code

Design: reports/LOCKSTEP-HIT-CLAIMS-NATIVE-20261029.txt, part A. The record applied at tick t (trigger bit 0) makes
the slot ship's primary guns fire at t on every client through X4's weapon code:
- the guns are those of the ship's active primary weapon group (ship `+0x638`: groups of runtime IDs, active index
  `+0x668`) whose class is exactly U::Weapon (`0x2b68278`), so turrets and missile launchers are left out;
- each gets X4's MindlessShootController (vtable `0x2b7cf68`), the controller the MD/AI action <shoot> installs:
  no target, no angle, range or line-of-sight test, gimbals at rest;
- its one-byte trigger (controller `+0xa0`, read by slot 14 `0x7e58a0`) is written from the record every tick at
  the pathing kick (path_release on the MoveWorker, after the pilot frame table is published, before slot 3);
- Weapon::Move `0x8132d0` then does cooldown, heat, ammo, salvo and launch in that tick's component walk, as for any AI
  gun. The launch draws sit in the gun's Move scope (keyed per ship by native_gate_actor_rng_all), and each bullet's
  creation-frame hit test is camera-independent only with native_gate_bullet_cadence = 'every'. Both are required.

Mode 'script' fires every slot (or the slots of native_gate_pilot_fire_slots) on a fixed schedule, 30 of every 120
ticks from the window's start, each slot offset by 7 ticks, for runs without people. 'record' uses the record's
trigger bit. The PFIRE_1 receipt of every tick (the guns firing, their last-shot times and magazines, folded) goes
into the declared state, so two clients compare what their guns did.

A slot that is absent (hot join) gets no trigger before its first record, and its guns stay its AI's until it is
enrolled.

## The lease

At the window start, on every client, in slot order and the group's gun order: a gun without a controller gets one
from `0x819480` (start shooting: installs Mindless, sets the trigger, posts the stock shoot events); a gun with another
controller first goes through `0x819680` (stop shooting: deletes it); a gun that is firing waits for a later tick.
Then the trigger is cleared. X4's SetWeaponGroup lists a weapon twice when asked twice, so duplicates are skipped.
When a slot's ship has no gun to lease, the status says why (`e<k>=`: the groups, the active index, the IDs in the
active group, the first ID's vtable, whether it was found and lies under the ship).

## Who changes a leased gun

Every tick, before the trigger is written, each leased gun is checked: still found by its runtime ID (else it was
destroyed: dropped and counted), its controller still ours (pointer and Mindless vtable), its trigger byte still what
we wrote. Who changed it decides what happens:
- The simulation, on every client at the same tick: an AI-flown slot ship's fight script (<shoot_at> installs
  LargeTarget or Multiple controllers through `0x81ac60`; <stop_shooting> and <shoot> clear or set our trigger through
  `0x819680` / `0x819480`), or the weapon-mode update `0x4ef380`. The gun is taken back at that path_release (stop
  shooting deletes the foreign controller, start shooting installs a Mindless) and the trigger rewritten; counted
  (`retaken`, `trigger_restored`), not fatal. A gun that is firing is not taken mid-shot: it waits (`retake_waits`)
  and its trigger is left alone that tick, as at the lease.
- Possibly this client alone: any change on the local player's ship (its weapon-group and fire keys act there), and
  any player controller class (PlayerShootController `0x2b7d1a8`, PlayerBombLauncherShootController `0x2b7d2c8`,
  recognised by vtable slots only that class uses) on any ship. These stop the gate (reason 112, stage
  controller_replaced): fail closed.

The last replacement seen (tick, slot, gun, controller class, local or simulation) is in the status. The window end
clears the triggers once (a gun the simulation took meanwhile is let go); every stop clears the triggers that are
still ours. The record's trigger bit is masked by its travel bit: X4 refuses to fire during travel only for the local
player's ship, and the mask keeps that decision the same on every client.

## Stock slots

Stock slots (pilot_stock) have no pilot record: 'record' reads the trigger bit of the slot's stock record. X4's own
PlayerShootController is put on such a ship's guns (the seat, each handoff, weapon-mode updates) by replayed records,
in the same tick on every client, so it is taken back like the simulation's. Mindless means gimbals at rest: the guns
shoot straight ahead unless pilot_aim is armed (each slot's manual aim is answered for its leased controllers).

## The lazy magazine refill

`0x81db10(gun, now)` writes the last shot time (`+0x310`) and the magazine (`+0x350`) once the reload time has passed.
X4 calls it from the HUD's FFI readers (GetPrimaryWeapon, GetSecondaryWeapon, GetWeaponDetails*) and cockpit HUD
reload bars (0x81de90) as well as from the simulation, and with presentation each client's HUD reads every weapon
mounted on its local ship — including weapons in inactive primary groups or unchecked from the active group via
SetWeaponGroup. The receipt step calls the refill every tick at the frame's game time not only for currently leased
guns, but also for every U::Weapon in any primary group of each resolved slot ship, any U::Weapon under the ship's
Component::children (depth <= 2, catching weapons unchecked from all groups), and any previously-seen live gun of
that slot (catching guns after switching to an empty group or standing up): the state no longer depends on who asked
(tick 213143, tick 1495). One step was left, the one of the seat itself, where the HUD asks before the receipt holds the
ship's guns: the HUD's question fills nothing now (docs/native/history/hud_weapons.md).

## Missiles

With the UI replay's missile family: the slot's secondary group (`+0x650` groups, `+0x66c` active, as the group
cycle `0x4e4e20` reads them), its U::MissileLauncher weapons. While the record's secondary trigger is held and the
slot's soft target (its player's `+0x6dd0`, replayed by the target family) exists, each launcher gets the controller
the AI's <shoot_at> installs: `0x81ac60(launcher, target, empty list, 0, range 0 = the macro's, 0)`, a
BasicShootController that aims, locks and launches by itself in Weapon::Move. On release, or when the target or group
changes, `0x819680` stops it. Every client, at path_release, in slot order. In the long-range scan mode the secondary
trigger charges the scan instead, as in the stock game. The receipt folds each slot's shooting state and target, and
lists `shooting.launchers` per slot after the fold.

## Hybrid sectors

With native_gate_hybrid an owning slot's guns are reloaded as before but stay out of the receipt's fold and its firing
count: they are its sector's state.

## 24 Nov: whose shot it is

Friendly fire was not the player's: arming pilot fire also arms pilot_attack, so an attack by slot k's ship is posted
on slot k's player as X4 posts the player's (event_player_attacked_object: the relation loss, the warning, the police),
not handed to the attacked object as an NPC's. Its status follows this module's (`attacks=`).

## 1 Dec: aims in the receipt

In a game the gun gimbals were the first state to part between clients, so every leased gun's aims since the last
receipt (pilot_aim) join the PFIRE_1 fold.

## 6 Dec: which guns

With the UI replay's weapon family the lease follows the active group's contents at every path_release, as X4 does
when a gun comes into or leaves the active group (`0x4e62b0` / `0x4e6030`): a gun that left is let go, a new one (a
refit, the ship menu's group boxes) is taken, the others shoot on. Before, only a change of the active group's number
took the guns again: after a refit of all of them none shot. The groups are simulation state, the same on every client
at the tick. A change of the active group's number still clears the old guns' triggers and leases the new group
(`relets`). Status `follow=taken/left`.

## 24 Dec: the secondary trigger did nothing

Players: the secondary fire "didn't seem to do anything" (a key bound to the space bar). The key was fine. In six sessions
of one player the trigger was held for 39 to 754 steps and nothing left, and in 26 of 35 other games in which somebody
pressed it no missile ever did. The step fired two things only: the guns of the active primary group by the primary
trigger, and the launchers of the active secondary group by the secondary one, at the soft target.

X4 has no such split. A weapon that comes into an active group of the ship its player flies gets a PlayerShootController
with the flag of that group (Weapon slots 999 / 1000, `0x81a6e0` / `0x81a760`: `+0xa1` primary, `+0xa2` secondary, both for
a weapon in both), and that class fires (`0x7e8bc0`) when either flag's trigger is held, whatever the weapon's class. The
ship menu puts every weapon into either set. In the long-range scan mode (player `+0x6ab4` == 2) a weapon with the
secondary flag is silent, with the primary trigger too.

`native_gate_pilot_fire_both` (gate.pilot_fire's third argument; with the UI replay's weapon and missile families; a
session default):
- guns: the lease holds the guns of both active groups, the primary one's first; each has the groups that hold it
  (`groups`, made anew from the ship at every step) and fires by its triggers. Aim, lead, receipt and the late join take
  them as they take the others.
- launchers of either group, by their trigger. A missile that is not guided (X4's own answer, launcher slot 995 `0x6092b0`:
  the macro's guided byte `+0xbb1` is 0) leaves straight ahead, target or not, with the Mindless controller the guns have.
  A guided one needs the target as before.
- why a guided one never leaves without a target here: its launch from a player's ship (slot 998, `0x609b50`) takes the
  target of X4's one player (`0x9fccd0`) or what lies under the crosshair of the PC it runs on (player `+0x6c60`..`+0x6c88`),
  which differs between the PCs. X4 itself refuses most of them (slot 1003 `0x6092d0`: a lock time and no retargeting); the
  heat seekers, smart missiles, torpedoes and retargeting swarms, which X4 lets go without one, are the limit that stays.
- a launcher that flies straight is asked again at every step whether its missile is still an unguided one: the player can
  choose another kind while the trigger is held, and X4 takes the next kind itself when one is used up.
- a player who leaves the ship, the end and the stop let the launchers go: a set trigger would launch on.
- the active group changed while its trigger is held: the lease waits until no gun is in a shot, some steps, the same on
  every PC.

Status: `both=1`, and per player `2nd<k>=` steps held / with nothing in the group / gun steps held by it / of these in a
shot / launchers started / launcher steps in a shot / steps a guided one had no target.

## A ship another player flew last (2026-12-25)

READING, by a review of the gifts: in a shared company, a slot on foot keeps the lease of the guns of the ship it flew
last. When another player sits down at that ship's controls, two slots hold the same controllers. The trigger is written
in the order of the slots, the one on foot wanting 0: with the higher number it wrote last, and the ship never fired;
with the lower one the shots came, but the aim is looked up at the first lease that has the controller, the one on foot,
who has no aim: straight ahead, whatever the mouse did. (Player 1 is refused such a ship; players 2..N are not.)

Now, before anybody leases in a step, a slot whose last ship another player (2..N) sits at the controls of lets its guns
and launchers go, and leases nothing while that lasts. Who sits there is the seats' own record (`pslot_at_helm`: seated,
not on foot, not at another post), the same on every client at a step. Nothing else changes: the one on foot in a ship
nobody flies keeps its guns at rest, as before (an AI captain there does not get them: a thing of its own).

With gifts of ships there is a second case, found by the same reviewer: player 1 can sit down in a ship player 2 gave them.
A ship given to another player (`uitrade_ship_given`, the gifts' one rule) is therefore not the giver's for its guns either,
whoever sits in it; an AI captain there has them back too. Synthetic test only: the giver at rest wrote over player 1's
trigger, given the ship shoots.

Status: `yielded=` how often a slot let go. Not in the native Linux gate yet.

## 25 Dec: the guns of a player whose place one PC works out

Sector sharing by the rule `near` gives the place around a player who is alone there to that player's own PC. The first game
of that rule (near90-first, two players, 1,580 steps) parted at 736 in this receipt alone: motion, the world's hash, identity
and paths were equal to the end. MEASURED: the aims folded (`PILOT_AIM_STATUS` `fold=`) stood at 574 on both PCs at 620, then
at 689 and 1,174 at 1,220; last shot, magazine and controller of the guns were equal in every row. PC 1 stopped aiming player
2's guns in the step in which that place went to PC 2, as it should: it works nothing out there.

So such a player's guns are not compared, on any PC, in the same steps (`shots::guns_compared`: the ship's sector has an owner):
neither their aims, asked at the aim itself, so that none is left over in the step in which the place gets or loses its owner,
nor the guns' state, nor the launchers. Those would have been next: which missile a launcher holds, and whether the target is
there, only the owner knows. The magazines are filled as before. In the first step behind the opening they are compared again.
`sown_sh_uncompared` (row PERF_UNLIKE) counts one for each such player and step: the same on every PC, 0 by the rule `far`.

## The guns of a ship its player left are its captain's (2026-12-29)

A player's report on 0.29.6: a miner with a mining laser as main gun, told to mine, looks at its asteroid and stalls. By
READING: X4's script tells such a ship's guns to shoot once and then waits until the rock is broken. In a ship a player had
flown last the slot still held the lease, on foot as well, and `pfire_replaced` threw the captain's controller out and put
ours back, at rest, unless the gun was in a shot just then. A fighting captain asks again and again and so still shoots
(stall-fighter-0296f14r, 29 Dec: its Xenon died, the gun taken back 19 times); the miner's captain asks once for a rock.
In X4 the player's controllers go with the player.

Now a slot leases only while its player is at the controls (`pfire_left_controls`): on foot, or at another post of a ship
(a gunner's seat too), the triggers are cleared, the launchers stopped and the lease ends in that step. Player 1 by the foot
states (`pfoot_stands`, `PFOOT_POST`, and `PFOOT_LEAVING` without a PlayerController: the one step in which they get up
from another post, found in review, else the captain's gun was taken for that step), players 2..N by the seats' record (`pslot_off_helm`), both the same on every client at
a step. Docked in the pilot's seat counts as at the controls. A save made on foot starts without a lease. Sitting down again
leases as at the start: a gun in a shot makes it wait. Our controller, at rest, stays in the gun until the captain's order
puts its own in its place. An order given before has asked once already: it has to be given again.

Status: `captains=` how often a slot let go for this. Before, the captain's order stood as `large_target/sim` or
`multiple/sim` in `last_replaced=`; `retaken=` alone says nothing, it rises in ordinary play too (`none`, `player`).

## The stock reference test

native_gate_pilot_fire_stock (test only): the slots whose guns are never leased keep X4's own controllers, so X4's own
player in slot 1 shoots, aims and draws its HUD as in single player: a reference for a one-client run. Not for
sessions: that slot's trigger is no record's.
