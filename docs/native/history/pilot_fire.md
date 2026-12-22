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
(R-N5HQ/R-JZ8E tick 213143, R-L8FG/R-5U2W tick 1495).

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

## The stock reference test

native_gate_pilot_fire_stock (test only): the slots whose guns are never leased keep X4's own controllers, so X4's own
player in slot 1 shoots, aims and draws its HUD as in single player: a reference for a one-client run. Not for
sessions: that slot's trigger is no record's.
