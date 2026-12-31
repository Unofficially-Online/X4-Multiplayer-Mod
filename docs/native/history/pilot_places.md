# The players' places with dynamic sector loading: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/slots/pilot_places`.

## 24 Dec 2026: two players who fly to each other never meet

Measured in test games of two players in different sectors with `X4MP_SPLIT_ATTENTION=2`: from step 2,600 on (43 seconds)
each player's ship is more than a kilometre away from where the other PC has it, and it does not come back. A PC works
out only its own player's surroundings in full; the other player's ship flies there by the same inputs, but without its
fights, its bumps and with fewer looks of X4 at its steering, and small differences add up.

Until 24 December the frames of the picture (X4SA) wrote the other ship's place as they came. They landed in another
step on every PC, so the worlds parted where the players were together. Without them nothing set the ship right.

Choices:

- An input of the game, not a frame: every PC takes the place in at the same step. The pilot's PC never moves its own
  ship, so the pilot feels nothing.
- The told place is 5 to 8 steps old when it comes (at 150 ms). It is held against where this PC had the ship in the step
  it was told in, not against now. When players are together the two are the same number for number, so nothing is written.
  Comparing with "now" would move the ship back by the way of 8 steps, on one PC only.
- A copy in the same sector less than 1 km off is moved by the difference (place, speed, spin, turn), so what the pilot
  steered since the message stays. Any other copy is put at the told place, carried on at the told speed for at most 2
  seconds.
- Less than 0.5 m, 0.5 m/s and half a degree is the same: X4's numbers in a sector of 200 km have steps of 1.6 cm, and a
  jolt every quarter of a second for less would be worse than the difference.
- After a write the older places are dropped, else the messages already on their way would set the same difference again.
- "Who is near whom" comes from the told places only (view_points, `split_attention_apply`). Each PC used its own world's
  before: one joined the players' surroundings and the other did not. `PLAYER_SECTOR_RIDS` stays this PC's own: it routes
  this PC's runtime IDs.
- Another player's ship in a dock is X4's to place. It is only brought to the right station, not to the right metre.
- A copy that is gone on this PC (shot here, while its pilot flies on) has a word and a count of its own, `gone`: nothing
  can be set right then, and "unknown", which a joiner's first steps also have, hid it.
- Whoever comes into the game is told at once, not after up to 15 steps.

X4's own functions (9.00 RVAs):

| What | Where |
|---|---|
| place, turn and motion of an object seen from another | 0x3dc690 |
| the same without motion | 0x3db8a0 |
| set the place in the zone: controller and physics body | vtable slot 653 |
| set speed and spin: controller and physics body | vtable slot 655 |
| the zone at a place in a sector, or a new one | 0x7858e0, 0x787660 |
| move an object into a zone, with the events of another sector (X4's own jump ends in it) | 0x83a8e0 |

Open:

- Hull, shields, cargo, crew and the death of the other player's ship, and all ships around the two players: they are each
  PC's own until the players meet, and are not made the same when they do.
- A ship that this PC has in a dock and its pilot's PC does not: X4 alone lets it go.
- On the other PCs a ship crosses into another sector 5 to 8 steps later than on its pilot's.
- A PC that joins late knows no told place for its first 15 steps and takes its own world's.
- The player's other ships.

## 24 Dec: a ship that stays elsewhere says so

Measured in our own line: with sector loading on and the places not told, two players who flew for two and a half minutes
had each other's ships 2.0 and 10.2 km away from where their pilots were, and nobody heard of it: the step check does not
look at the players' surroundings once they were apart.

- A copy that is more than 1 km off, in another sector or missing for twenty seconds in a row is ONE chat line on that PC:
  "Player 2's ship is not where they see it. The host can press Resync." It comes again only when the ship was right in
  between (`drift.rs`). A ship the cure set right is right; one in a dock here, or gone here, is not.
- Twenty seconds (600 steps), because a jump gate and a message on its way take less. 1 km, because a pilot sees another ship that far.
- `X4MP_PILOT_PLACES` unset is 1 (told and compared), so the line works without the cure.
- 2 was played on 24 Dec and is NOT proven: two players 100 km apart met within 0.2 m, but while they were apart the copy
  was set at every message and stood off by the same way at the next one (2.1 m at rest, up to 495 m at travel speed):
  something of X4's works the place out anew and overwrites ours.
- The row of a place that changed nothing is written once in 300 steps for each player, not twice a second.
- For a judge: status `places_apart=<lines>/<player>:<metres|away>` names every ship that is off now.
- Rejected: a banner (the owner wants none), and stopping the game (the players play on, their own ships are right).

## 24 Dec, noon: why the copies stood off, and the cure of both halves

Measured in two games of two players apart, each PC's own rows against the other's:

- **A ship flown by hand stood still on the other PC**: its pilot flew 116 m/s, the copy 0.00, in every row; it moved only
  by the messages. 2,385 hand steps on both PCs, but 2,385 upkeeps on the pilot's and 10 on the other: the far ship is
  not in that PC's object pass, and the upkeep is what gives the engines the pilot's throttle. Cure:
  `pilot_slots/far_upkeep.rs` (see pilot_slots.md). This was the cause; the set was only the bandage.
- **On autopilot the copy flew right but every set was lost**: it stood off by the same 2.07 m for 6,000 steps. X4's
  "set the place" of a player's controller asks X4's own words about its ONE player where the place is kept: on
  autopilot in the path bank, by hand in the controller. We called it outside every slot's scope, so on player 1's PC
  player 1's words decided about player 2's ship. By hand it was written into the controller, and at the end of the step
  the path bank's place was copied over it.
- Cure: the ship's place and speed are read and set with its own pilot's words (`mission_owners::as_player`: the slot's
  scope; for player 1 outside every scope, the presentation paused). Refused is counted, never written.
- On autopilot a set is an order: X4 takes it at the end of the step INSTEAD of the way the ship made in that step
  (read, 9.00: `SetOffsetOrder` 0xe980f0 writes both banks at the join). So it is given one step further on.
- After a crossing the place is set once more: the zone took the ship, its controller may have the old place.
- The step of a set is not noted, and one step later every set is looked at: `places_landed=<stood>/<farthest off, cm>`,
  `places_lost=<X4 kept the old place>/<refused>`. `places_lost` must stay 0/0.
- **On in every game the launcher makes**: `hostswitches.DEFAULTS` sends `X4MP_PILOT_PLACES=2` in the host's list, its record
  and config.lua's line, so every X4 of the game has it. A host that sets 0 or 1 wins on every PC. The library's own default
  stays 1. It does nothing with sector loading off: the library asks for that first.

## 24 Dec, afternoon: on autopilot a set did more harm than good

Two games of the same four flights (by hand and on autopilot, 150 ms apart, dynamic sector loading on), each PC's rows
against the other's:

| autopilot flight | with sets | nothing set |
|---|---|---|
| player 2, to 1,080 m/s | 845 m apart | 18 m |
| player 2, to 2,500 m/s | 4,425 m | 61 m |
| player 1, to 960 m/s | 1,039 m | 15 m |
| player 2, a gate and 2,534 m/s | 15.3 km and growing | 660 m, then 440 m |

- By itself the copy flies the same way one step behind: 3.9 m at 233 m/s, 21 m at 1,051 m/s. Its autopilot goes on a
  step later there. With sets it made 13 of 15 steps' way, at every speed: each set cost it two steps.
- A set place was right one step later and gone in the next: 1 cm, then 16,400 m. On autopilot a ship flies a curve
  that was planned before. X4 (read, 9.00) plans anew when the set order finds that the ship jumped (agent +0xf34,
  the model's entry 6), but it compares with the bank that X4's own set has written already: the jump is always 0.
- Cure, `world.rs` `plan_anew`: behind the orders for place and speed, the flight model is changed for X4's Forced one
  (1, it does nothing) and back through X4's own queue, as X4 does when a ship comes near a player. The next step
  plans from the new place. Not through no model at all (0): X4 then copies the agent's whole bank of before over the
  new one, 'arrived' with it, which it tells once only. Only the models that plan (3 linear, 5 spline). The steering
  model (6) flies on from where it is, and X4 draws two random
  numbers when it makes one: never made here.
- A ship on a planned way is right as long as it is at most two steps' way and two metres off (`place.rs` LATE,
  BESIDE): 10 m at 233 m/s, 86 m at 2,500 m/s. Slower than 10 m/s it must point the same way too. By hand the half
  metre stays.
- `places_landed=<stood>/<farthest off, cm>/<most sets of one ship in a row>`: the third number says whether sets
  last. One step later was no proof.
- Player 1's 1,522 m of the last flight without sets: its copy lay 29 m beside and turned otherwise, came round
  earlier and began its travel climb some 100 steps before its pilot. In the game with sets it began that flight at
  the right place, and both climbed in the same step.

## 24 Dec, evening: ahead on the same way is left alone

- A game of two players who met on autopilot: up to a collision on one PC alone the copy flew one step behind and nothing
  was ever set. The collision moved the copy, so it was set, and from then on it was set 113 times up to the meeting.
- Why once leads to again: a set on autopilot plans the way anew (`plan_anew`), and a fresh plan is not the pilot's older
  one. While the pilot's ship came round slowly at about 100 m/s, the fresh plan was 62 to 75 m ahead 8 steps after each
  set, 74 to 90 m after 12 steps, and only 1 to 12 m beside the way. So the next message set it again, thirty times: the
  copy jumped some 65 m back and forth twice a second, before the other player's eyes. At 350 m/s the same with 90 m, and
  there the lead had begun to shrink by itself.
- Not the damage: later both PCs began a new order in the same step, and with the same damaged hull the copy flew right
  up to 2,200 m/s.
- Now (`place.rs` AHEAD, AHEAD_MOST, BEND): a copy on a planned way that is ahead or behind on the same way is right up to
  one second of that way, 200 m at most. Beside the way the limit is the old one, two steps' way and two metres, and an
  eighth of the lead more, for a bend. By hand nothing changed.
- Still open: a fresh plan on one PC alone. The whole cure is that every PC, the pilot's too, plans anew in the same step
  when a copy had to be set.

## 24 Dec, night: one fresh plan for all (`X4MP_PILOT_PLACES=3`, not the default, not played)

- Left alone, a copy that flies its own fresh plan stays up to a second ahead of its pilot's ship, also when the two
  players meet: some 70 m at 100 m/s. Setting it only begins the same again.
- So the PC whose copy had to be set, or is ahead or behind, says so in its next message (one byte: the players whose
  ships it wants planned anew). The pilot's PC answers in its own message with a flag, and in the step this one is
  applied every PC plans that way anew: the others put their copy where the ship is first, the pilot's PC leaves its
  ship where it is. All begin the same plan from the same place, about a second after the first set.
- Only for a ship in the sector of the PC's own player: a copy nobody sees is set as before, and no pilot's own ship
  plans anew for it.
- By hand there is no plan and nobody waits for one. A ship that is wrong after every fresh plan gets the next after 60
  steps, then after twice as many each time, a minute at most (`anew.rs`): a fresh plan on the pilot's own PC is what X4
  does at every change of its flight model, but it is not free.
- `places_plans=<copies ahead or behind, left alone>/<fresh plans this PC told>/<planned here with all the others>/<no
  planned way here>`. A game proves it when the second number is above 0, the third equals the sum of the second over all
  PCs, and the copy is within two steps' way of the ship from then on.

## 24 Dec, evening: the dock (`X4MP_PILOT_DOCKS=1`, off until a game has shown it)

- MEASURED in a game with dynamic sector loading, players apart: player 2 docked at a station in step 7,213, on their PC.
  On the host's PC the copy never docked. It was set right on its way in, which takes a ship off X4's docking, and after
  that a message said "in a dock" and no more, so the copy was left alone within 1 km and drifted off at 12 m/s.
- What a player sees: a Resync, a saved game that is continued and a late join take the host's world, so the ship lies in
  space beside the station afterwards.
- Now the message names the docking bay (8 bytes more, 111 in all), and a PC whose copy is free puts it in with X4's own
  call for a ship that is made in a dock (0x534990, the script action spawn_docked's): no leave is asked, no way in is
  flown, X4's docked events come. It says no when another ship lies in that bay on this PC or is on its way there: asked
  again every 150 steps.
- Once for each landing: a copy that has been in a dock since is left alone. It may be on its way out a moment before its
  pilot's ship is.
- X4 tells its scripts at once, between two steps. The thread's random word is every PC's common one there, so it is kept.
- Not covered: a copy that stays in a dock its pilot's ship has left (row `docked`), and a ship its player is only aboard.
- `places_docks=<switch>/<copies put in>/<times X4 said no>`; the row of such a message is `known Place(..)=put in dock`.

## 29 Dec: a ship on a highway (row 71)

- MEASURED in hl45f-loop (0545f, sectors shared): from step 831 to 1,533 player 2 rode the ring highways of two sectors their own
  PC worked out. On PC 1 the copy of that ship stood at the far end of the first ring for some 160 steps, and in the second it was
  at the end in every third to fourth look, else 270 to 1,460 m from the ship. The rows said "moved" with 94 to 289 km.
- READING: on a highway X4 keeps how much of the way is done, 0 to 1, where a place's third number stands. The told place was
  turned into the highway's frame and set as metres; X4 cuts that to 1. X4's own controllers make two calls more when a ship comes
  onto a highway (slots 677 and 679 of the space; 676 and 678 lead back), which do nothing in a zone.
- Now ours make them too, on a stand-in of the highway whose frame lies at the beginning of the way, so that a place that every PC
  sets (a sector that opens) has the same bits on all of them.
- What a PC tells of its ship while that rides (`sector_owner/flown.rs`) is in the highway's numbers and was seen as metres when a
  sector opened. No game has shown what that did.
- `sown_hw_put=<ships put on a highway>/<the farthest from where it was told to be, in metres>`, `sown_hw_told=<places told from
  one>`. A game proves it when the first is above 0 and the ship's place is within a kilometre on both PCs in every look.
