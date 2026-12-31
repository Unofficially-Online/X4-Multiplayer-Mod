# What a player's ship is fitted with, its crew and its drones with dynamic sector loading: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/slots/ship_fittings`.
Newest last.

## 24 Dec: a refit done in one world only

`ship_hold` brought the wares a far player buys into everybody's world; its page named what was still missing: parts, crew,
drones, ammunition and software. Two players in different sectors have two worlds, and a far player's ship is docked in its
own player's only. A refit is a click that every PC repeats, so every PC takes the money and makes the build task and the
order about it; but X4 does the task only when the ship is docked. After a resync, which gives everybody the host's world, the
player had paid for parts the ship did not have, and the host's copy still waited for the dock.

Read in X4 9.00:

- One function (0x4fdfe0) compares a ship with a plan (engines, weapons, shields, turrets, groups, missiles, drones, software,
  thrusters) and gives three plans back: what stays, what comes, what goes. A flag says whether it only compares. With an empty
  plan, what goes is all the ship has; X4 reads a ship's loadout that way itself (0x50de60). Without the flag it makes the ship
  like the plan and leaves alone what is the same; a script's `apply_loadout` ends there.
- The crew is a list in the ship (+0x438): macro, seed, role and skills, and when a person arrives who is still on the way.
  Two functions add and remove one (0x457a10, 0x457ec0), the menu's own among their callers.
- An order about a refit holds the task's number (+0x68). Cancelling a task (0x43a080) pays back what was given for it.

## Choices

- What the ship has is told, not what was done: refits, repairs, hires, lost turrets, fired missiles, what scripts give or take
  all come with it, and a message that was wrong once heals with the next.
- Three sets, each told by itself: a fired missile changes one message of 160 bytes, not the names of forty turrets and of a
  hundred people.
- Names go as text, once per set, because X4 loads a macro only when somebody asks for it by name: a number would find nothing
  on a PC where nobody has seen that weapon yet.
- The entries are in the order of their bytes. X4 lists missiles and drones by the address of their macro, which differs on
  each PC.
- All PCs look in the same steps, every 32, and keep the last 16 looks. A message is compared with the look of the step it is of.
  So a refit that both PCs do by themselves is never turned back by a message from the step before it.
- An open refit counts among the parts. Its player's PC says that none is open any more; the others take theirs off, unless
  they first saw it after the step the message is of: then it was ordered since, and is not done. The money in the task is set
  to 0 first: X4 would pay it back, and `players_property` would take that for the host's word and pay everybody. A paint that
  was taken for it is not given back either.
- X4 can also set a state on all parts that stay (what a script's `apply_loadout` does). Not here: this PC says nothing about how
  whole a part is.
- Which weapon fires with which group is not told. X4 puts a new weapon into the first group with one of its kind, or the first
  empty one, when it comes to the ship (0x4e5880): it does so on every PC, and the weapon fires after a resync.
- A click on a part that was made on its player's PC only finds nothing on the others. Its mode and missile are told.
- After a set the ship is read again. Where this PC's copy has less room, or X4 does not know a name, the count `unfit` says so.

## Not covered

- The person in the pilot's seat: a captain hired while the players are apart is in the buyer's world only.
- A paint chosen at a refit, mods on a part that was new on the other PCs, and the groups a player gives a new weapon.
- How damaged a part is (`ship_health` tells the hull).
- The station's side of a refit: its stock and its money are each PC's own.
- Ships of a company that nobody flies: the host's at a resync, as their wares are.
- What changed in the last second before the save of a resync.
- `X4MP_SHIP_FITTINGS=0` turns it off for all PCs of a game (the host's value counts).

## 24 Dec, night: it was never on

Measured in its first live game (candidate 2's second line): no `ship_fittings` in any status row, on either PC. Before its first
step the module compares the functions of X4 it calls with their fingerprints. The one for whole loadouts (0x4fdfe0) calls X4's
walk over a ship's slots twice (0x4fe143, 0x4fe1e8), and our own `slot_walk` turns both calls to itself in every game: X4's code
in memory differs from its file in these two places and nowhere else in the eight functions. So the fingerprint never fitted, and
the module stayed off without a word. The C tests look at X4's file, where nothing is turned.

- The check now puts X4's own targets back into the two calls, in a copy, and compares that.
- `slot_walk` goes on: it gives a walk its own random numbers and puts the thread's word back, on every PC the same way.
- A module that wants to work and must not says `ship_fittings=not_known` in the status row, so that a game shows it at once.

## 28 Dec: it held up what a PC tells of its sectors

Measured in four games of kit 0521 with shared sectors, 150 ms between the PCs. One ship's sets are 45 parts, a part 128 bytes, and
a step's message has 240, 47 of them the stick's. With a part in each step hardly one record had room beside it: 191 records of
that PC's sectors waited, the longest 73 steps, and that for some 50 steps of every 960. When a player teleported into a sector of
that PC just then, the people of the sector took 92 to 105 steps to stop instead of 32 to 40.

- A part leaves the step to a record that may go, as it does to a hit: three steps in a row at most.
- Not when the set would come too late then: what is 512 steps old is thrown away. With 45 parts it can wait until step 400.
- `sown_rec_left_us` in the row PERF_LATEST counts the steps left.
- Not done: telling only the mark of what has not changed. That would need an answer from a PC that has something else.
