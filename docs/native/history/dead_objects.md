# Dead objects that one PC still finds: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/creation/dead_objects`. Newest last.

## 26 Dec: eleven ships that ended their fight on one PC only

Two players on 0.29.4 went out of sync at step 48,338, in the flight of a few NPC ships, all else alike. Measured in the
rings of both PCs: a large ship was shot dead at step 48,325 and its KillEvent ran at 48,326, on both. Each of eleven
ships that had been shooting at it met its next radar event 9 to 35 steps later, on both PCs in the same step; on the
second PC its fight script ended there, on the first one it went on.

The script asks at that event: is the target a ship, and can I not see it? Then the fight is over. The radar had dropped
the dead ship on both PCs. The other question was answered unlike.

## What X4 does (9.00, read in the code)

- A killed object is marked dead with all below it (+0xd3 = 2, 0x3e5240). X4 tells the scripts of it while it still hangs
  in the world, and then takes it off its parent and all below it off it (0x3e5730, 0x3d25b0), in one go.
- Its number stays in the register of objects until its last holder lets go (0x3d2e70 calls Remove 0xcbe70 at once).
- A script's object is a number, looked up for each question (0xce09a0). When nobody is found, seven questions are
  answered with no and no word in X4's log: `exists`, `isoperational`, `canbeattacked`, `isconstruction`, `istrafficlevel`,
  `isclass`, `isrealclass`. A dead object that is still found answers the first five with no as well, but `isclass.ship`
  with yes.

Who holds a dead object differs from PC to PC: an explosion is made or left out by each PC's own picture, a message or a
page keeps what it shows.

## 26 to 29 Dec: the first form, out of X4's register

Every object that died in a step was held by us to the step's end and then lost the mark 'an object' in the register: found
by nobody any more. In a fight with one PC holding each dead object for 300 steps the game without it parted at the first
death, and with it did not in 7,280 steps.

On 29 Dec the package for a hotfix ended X4 on both PCs in the same step (13,326, X4.exe+af5d44): a ship that had been
killed one step before came into the player's view. X4 posts an event of that (SetKnownToPlayerEvent, 0x7207d0). Its
hand-out (0x9bd140) looks the ship up by its number and hands the answer on without asking, and the listener reads from
address 8. Read then: 247 of X4's 556 kinds of events look a number up when they are handed out, and all 247 call their
listeners whether somebody was found or not. X4 itself can not meet that, for whoever posts such an event mostly holds the
object. The form was taken out before anybody had it.

## 29 Dec: the second form, at the doors of the scripts

The register is X4's again, and nobody is held. What is asked instead: is the object that X4 found dead AND without a
parent? Both become true in the step of the death, at the same moment on every PC, and stay so. So an answer that depends on
nothing else is the same on every PC, whoever holds the object, and from the first question on.

- The scripts' look-ups (99 calls: the property of an object, of a faction, the conditions, the actions) answer nobody for
  such an object. X4 has a way for nobody at each of them.
- An event's values. X4 looks up whom an event names and makes a value for the script from what it found, so a dead
  attacker had a number on one PC and none on the other. The words whose values are made that way were read out of the 347
  answers of X4's script event handler; the same in the two shops' X4. A signal's own values are not touched: they are the
  same number on every PC already.
- Two lists of X4's own lose an entry when its ship is found no more: wares that a container keeps aside (0x413060; it makes
  its trade offers anew then, and an entry is good for an hour) and places in a zone (0x841720).

Left alone, because they have to find whoever is still there: 0xcc9bcf and 0xcc9c0f and the like in the AI's orders, which
count who uses a zone and take the count back; X4's messages; every event's hand-out. And whoever hears of a death itself:
guns, missiles, mines, bombs, the radar. (Not all that a missile flies at: 30 Dec, below.)

## 29 Dec: the third form, found for a few steps, then nobody

In a test game with the second form a script of X4's own heard something else than in X4: 'Materials collected' instead of
'Dropped container collected' (md/notifications.xml asks the collected thing what it is). A pick-up kills the drop at once
and tells the scripts of it by an event that waits in the queue (0x3ce170), so they hear it when the drop is dead and off
the world; X4 finds the drop then, for something of its own still holds it. The second form hid it from the first moment
on: alike on every PC, but not X4's way.

So every PC holds each object that dies, and all that dies in it, from the step of the death on for the same few steps
(X4's own way to hold one: its count), and it is found so long by everybody. Behind that it is nobody at the same doors,
whoever still holds it. The steps are counted from the step of the death. The number is the switch's value.
A save has none of the dead, so right before one for somebody who joins they all are nobody on the PCs that play.

## 30 Dec: a missile and the decoy that drew it away

Two games with the third form parted by one guided missile that left its twin soon after a death (r3dead-green-0297f2,
dead-bounty-0297f2; one PC held each dead object 300 steps more, by the test's switch). A missile listens for the death of the
ship it was shot at. A decoy that draws it away is only a number to it (missile+0x428): in its flight, every 0.05 s
(0x566d20), and at the end of its time (0x606450) it asks X4's find for that number, and with nobody there it turns to
somebody else, flies straight on or explodes, with random numbers in it. Whoever held a burnt-out decoy longer so had
another missile. The two calls are doors now, too: a decoy that is dead is found for the same few steps on every PC.
`dead_decoys` counts how often one was still found behind that; each PC's own.
`dead_decoy_asks` counts every time a missile asks for its decoy: 0, and no missile was drawn away in that game.

The same day, by the second reader: when a ship dies or throws a flare, X4 goes through the missiles that follow it by
their numbers (0x608650, 0x608e50) and draws one random number for each it finds. A dead missile has left that list in
the step of its death as far as we read it; the two calls have a door all the same (`dead_missiles`, goal 0).

MEASURED in a game with 300 calls of X4's find watched in fights, flights and paths (volley-0297ff-finders; the
second PC held each dead object 300 steps more, and parted at 1,846): four of them found somebody who was nobody. Two are
a gun's: where to aim (0x7e5d77) and whether the target is still there (0x8146ce, Weapon::Move), 1,467 times each
from 1,245 to 1,800, the first time for a flare that had burnt out. READING: a gun keeps such a target only as a number, and
nobody tells it of the end; with nobody there it drops the target and looks for the next one, so the PC that still finds
the flare goes on shooting at it. Both have a door now (`dead_guns`). The other two are a flight's: a point that leads to a dead ship (0xe8d8c1) and that
point's end (0xeaa7a8), 17 times each and first at 570, 1,276 steps before the parting. They have none: X4 posts the same
event for a target it does not find and for one that is off the world (0xe8d850, READING).

With X4MP_DEAD_OBJECTS=1 and X4MP_DEAD_ROWS=1 nobody of ours holds anything, and a row DEAD_ASKS tells how long X4 itself
finds the dead (`after1` to `after30`: objects / parts still found so many steps behind the death) and how old they are when a
script asks for them (`asked`: 0, 1, 2 .. steps). The value has to be above the ages at which X4 still answers on every PC.

## 31 Dec: a story's actor

In a player's game on 0.29.8 chapter 8 of Story_Yaki stood still (MEASURED). The script ends the wingmate's ship with the
wingmate aboard and has them speak 7 s later. X4 finds them then, for the story's cue holds its actors, dead or not. We said
nobody: the speech failed, and the step that waits for its end waited for good. `dead_asked` rose by one in the row behind
that moment, and the save made later still had the actor whole under the same number. Two more errors of the kind in the
same round were in Story_Hyperion. Every player in any game with this module can meet it, player 1 as well.

So an actor whom a cue holds is found until the cue lets go. X4 counts the holds of cues at +0xd4 (up at 0x112ecd0, down at
0x112ef50), by the script's own step, so it is the same on every PC (READING). X4 raises that count for cached traffic ships
(0x7cda50), in the zone and highway handler (0x839de0) and for a field's rocks (0xedc9a0), too, and a field depends on the
camera: so the object has to be an NPC or a Computer as well, the two kinds of X4's NonPlayer. `dead_actors` counts how often a
dead one was found so; each PC's own.

Whoever joins by a save has the actor alive, for a save does not say that somebody is dead, while the PCs that play on have
them dead and found. When everybody loads together (the way since 28 Dec) all have them alive. Not looked into for the fast join.
A world that stands still already: `tools/dev/native_gate_story_heal.py`.

## The row

NUMBER_STORE, when the switch is on: `dead_mode`, `dead_armed` (1: the doors are ours), `dead_asked`, `dead_goods`,
`dead_places`, `dead_told`, `dead_decoys`, `dead_guns`: how often a dead object was found that is nobody. `dead_actors`: how
often a dead actor was found whom a story's cue holds. These are each PC's own.
`dead`, `dead_sum`, `dead_set`, `dead_ids`: who died, in which steps and in which order; alike on every PC. `dead_own`: what
only this PC had. `dead_missed` has to be 0. With X4MP_DEAD_HELD or X4MP_DEAD_ROWS (tests): `dead_trial`, `dead_held`.
BACKGROUND, with X4MP_DEAD_TIME=1 alone (a test's): `dead_doors`, `dead_events` and their `_us`, `dead_most_us`: what our
look-ups cost.
