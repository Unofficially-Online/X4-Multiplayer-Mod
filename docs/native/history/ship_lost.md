# A player's ship is lost: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/slots/ship_lost`.

## 24 Dec 2026: a ship shot down while the players are apart ended the session

Found on paper (short_check.md's table), not in a game: with `X4MP_SPLIT_ATTENTION=2` and two players in different sectors
the shots at player 1's ship exist on player 1's PC alone. Of 4,958 hits claimed on it in 6,000 steps of a busy save its
own PC applied 4,908, the other PC 45. So the ship was destroyed on one PC while its copy flew on elsewhere, `PIDENT_1`
(`dead`) differed from that step on, and the step check ended the session. The check was right: one PC had a player in a
spacesuit, the other the old ship.

X4 (9.00 RVAs): every damage to a hull ends in `0x51d570` (destructible, points). It never takes the hull below the
destructible's own floor (`+0x278`, 0 as made; the script action `set_object_min_hull` sets it) and posts a
HullDamagedEvent, whose handler `0x518210` ejects the player and kills the ship at 0. The handler names killer and method
from `+0x298` and `+0x2a8`.

Choices:

- The loss is an input of the game: the player's own PC tells it, and every PC, that one too, carries it out in the same
  step. Telling only the others would leave the own PC 5 to 8 steps ahead: another step for the ejection, the spacesuit
  and the new ship, whose lasting names hold the step they were made in, and `dead` would differ meanwhile.
- So the ship has to wait for its own message. X4's floor does that at 1 point of hull (1.0009765625, a number no script
  sets) on every PC, for every player's ship. The player notices nothing: the message takes 5 to 8 steps at 150 ms, 0.1 s.
- The floor is there from the first step with two players on, not only once they are apart: then it is the same on every
  PC, a late joiner needs to know nothing, and the whole step check still holds.
- What follows the last point is X4's own code (`0x51d570` is called with the floor away). Killer and method come with the
  message, else the chat's line would name whoever shot at the copy last, or nobody.
- `0x51d570` may draw a random number (a flicker in the cockpit below 30 percent of hull), by questions about the cockpit
  that need not have the same answer on every PC. We call it between two steps, where the thread's random word is the
  common one of all PCs: the word is put back after the call.
- X4 saves the floor (`<hull min=>`). A save with ours in it would give a ship that never dies in a game without this mod.
  So it is taken away before every save (session/join's one way into X4's save) and at the session's end. X4 saves between
  two steps; the next step puts it back before its world moves.
- A spacesuit has a floor of 1 percent from pilot_death, and a watch over it that schedules its end 15 steps ahead. With
  sector loading on the watch of the player's own PC counts, and the end goes out the same way.
- The row of a player's first ship in the step check says `dead` only when the ship was lost under its player. A ship
  nobody plays in (its player sits in another one, left the game, or never came: an open place has a ship too) is each
  PC's own surroundings' affair, captured or destroyed: the row keeps the owner it had before
  (`native_gate_player_identity.lua`), on a late joiner too.

## 24 Dec 2026: hull and shields above the last point

Measured in games with sector loading on: of 959 hits told on player 1's ship its own PC applied 891 and the other one 44;
of 900, 842 and 44; of 229 on player 2's ship, 229 and none. With it off 699 and 699. So a player's ship was damaged on its
own PC and whole on the others, players who met saw each other's ships whole, and a resync, which gives everybody the
host's world, repaired player 2's ship.

`players/slots/ship_health`: the ship's own PC tells the values, the others set them. Choices:

- Values, not hits: X4 works a hit out from the shot, its weapon and the place it struck, and the other PCs never had it.
  Values also hold what no hit made: collisions, repairs, mines.
- X4 keeps a shield as a value and the game time of its last change, and works out the recharge from the two whenever
  somebody asks. The game time is the same on every PC, so the two numbers say the whole curve and no message is needed
  while a shield recharges. When it has come back X4 writes "full" down only once somebody asks: the pilot's display does,
  another PC's does not. So a shield is always read as X4 would leave it at this step, as the late join does.
- A message is some steps old when it comes. It is held against what the PC had in the step it is about; what differs
  there is added to what it has now. So players who are together, where every PC works out the same hits, lose none of
  them. A ship that was set has no past any more: a second message that was on its way already is taken as told.
- Only the numbers are written, no damage event is made: such an event may draw random numbers and starts scripts.
- They are told every 150 steps (5 seconds) although nothing changed. Measured (two players 139 km apart, 24 Dec, 14:50): player 2's ship
  ran into something on player 1's PC alone, 100 to 60 percent of hull and no shields, while it was whole on its own. Its own
  PC had nothing new to say, so it stayed so for 12,000 steps, also while the two met; a resync would have made it true.
- The last point is not taken: whether a ship ends is ship_lost's.
- `X4MP_SHIP_HEALTH=0` turns it off for all PCs of a game (the host's value counts), so a game can be played again without it
  on the same build. It is on without the switch.

Open:

- A ship's turrets, engines and shield generators have a hull of their own, which stays each PC's own; so does the smoke of
  a damaged ship.
- A ship that a script removes outright (no damage) on one PC only.
- A player's other ships, and a ship its player has left.

## A message that is held up (24 December, evening)

A new game with both players together in a fight went out of sync at step 1,825: player 1's shields stood at 92 per cent on
their own PC and at 100 on player 2's. Nothing of player 1's messages had come through for some 400 steps; then they came one
after the other, and one of step 1,538 said how the shields were then. A PC remembers what it had in the last 64 steps, so it
could not see that the two had agreed in that step, took the old values as news and wrote them over the hits since.

- A message about a step no longer remembered is thrown away, on every PC in the same step. Its sender tells again after 150
  steps at the latest. The row says `late`, and the last number of `ship_health=` counts them.
- The same held for a ship's wares (`ship_hold`, 64 steps) and fittings (`ship_fittings`, 512 steps): both throw it away too.
  `pilot_places` already did, but for a way that every PC plans anew: that no longer begins at a place of long ago.
- Money, standings and trades (`players_property`, `ship_hold/deals.rs`) are told as changes: late ones are still right.

Why it was held up: while a player fires, the stick takes 91 of a step's 240 bytes instead of 47, and 137 are left for one
event. The common look of `players_property` had 159, the longest parts of `ship_hold` and `ship_fittings` 159 and 160: they
waited until the trigger was let go, and everything behind them too, the player's clicks as well (0 events in 404 steps).

- No fact has more than 128 bytes now (`FACT_FIT`): 13 values in a look's message instead of 17, and five messages a look
  instead of four; 14 wares in a part instead of 18; 112 bytes of fittings instead of 144.
- Open: another event of 138 to 160 bytes (a long menu call) still waits for the trigger, with everything behind it.

## 29 December: X4's enemies let go of a player's ship

Read in X4's scripts and in two PCs' saves of a sharing game: a faction's list of what can not be destroyed held a player's ship,
on the PC alone that had worked out the shot. X4's function `0x3521a0` says that a thing can not be destroyed when its macro is
so or when it has a least hull, whatever the number. Ours of 1.0009765625 points made every player's flown ship such a thing,
from the first step with two players on. X4's fight scripts ask it in five places: an attacker breaks off at his first hit and
writes the ship into his side's list (`interrupt.disengage`, `fight.attack.object.bigtarget`), nobody of that side picks it again
(`lib.target.selection`), an escort does not go for it at all (`order.fight.escort`), and who is on an attack order does not turn
on it (`order.fight.attack.object`). Turrets and missiles do not ask.

- `asked.rs` stands in front of the one function that reads the number for others, `0x352030`: exactly our number is none. X4's
  damage (`0x51d570`) reads the field itself, so the floor holds as before. A story's own least hull (20 per cent and more) stays.
- The second one that asks, `0x524140`, writes the number down and gives it back seconds later: ours would have come back to a
  ship its player may have left by then.
- The list in an old save needs nothing: `lib.target.selection` looks into it only behind a yes to the question.
- `X4MP_LEAST_HULL=0` leaves X4's answer (the red game). `3` is for our tests: their word `god` gives a player's ship a least hull of
  100 per cent and their word `hostile` one of 40, so enemies let go of it in nearly all battles we ever played, with sector
  loading on or off. With 3 nothing has any for X4. It needs sector loading, as the floor does.
- Row: `least_hull=mode/door/asked/none`; the last above 0: X4 asked about a player's ship, and was told that it can be destroyed.
