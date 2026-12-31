# What the scripts are told of their targets: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/scripts/radar/target_asks`. Newest last.

## 26 Dec: attackers that turn off on one PC only

Three games of two players on 0.29.4 parted the same way (steps 48,338, 10,386 and 153,874). 10 to 43 steps after a
large ship had been shot, ships that run `fight.attack.object.bigtarget` ended their fight on one PC and not on the
other: 11 and none, 47 and none, 16 and 5. Each did so in the step of its own radar look, and that look fell in the
same step on both PCs (measured, the rings of both PCs).

At a look the script asks two things of its target: `isclass.ship`, which X4 answers with 'no' for a wreck (+0x68 is
not 0), and `cansee`: the target's number is found, the asker is in a sector, the target is in it, the asker's radar
unit has it as a contact. A ship ends its fight when the first says 'yes' and the second 'no'. Neither stood in any row,
so the players' logs could not say which answer was another one.

The cause is not known yet. Seven games of the same fight on two PCs under Proton shot 210 large ships and stayed in
step, with every answer alike. In the three games of players one PC ran Windows and the other one Proton.

## What a player's version says

Four calls inside `cansee` are ours; each hands on to X4's function and changes nothing. Every answer is kept in memory,
the last 8,192 of them: about two are given a step, in the thick of a big fight about twenty. Nothing is written while a
game is in step.

`DESYNC_TARGET_ASKS`, one line at a desync (`TARGET_ASKS_STOP` at the stop): `ta_armed` 1 the calls are ours, 2 refused;
how often each answer was given; `ta_large_died`, `ta_large_wreck` the large ships that died and those marked as a wreck;
`ta_rows` the answers and deaths kept in this session; `ta_large=` the last four deaths, step/key/`state`, the newest at
place (`ta_large_died` - 1) % 4.

`DESYNC_TARGET_ASK`, one line for each answer from 90 steps before the first unlike step to 5 behind it, the newest
first, 600 at most; before them, 200 at most, those of the 35 steps after that. The two PCs are told of a parting at
different steps, so only what lies up to the smaller `at=` of the two DESYNC_RECORD rows can be compared.
`kind=` 9 the asker sees the target, 4 its radar has no contact with it, 3 the target is in another sector, 6 the asker
is in none, 2 the target's number is nobody's (`state=` that number). `owner=` the asker's ship (for
2 the script's own owner, a ship's pilot), `target=` the target, `state=` from the right a byte each: wreck, death (2 is
dead), nothing, attention; `target_in=` what the target hangs on, `owner_in=` what the asker hangs on, `name=` the script.

`kind=5` is a large ship's death (classes `ship_l`, `ship_xl`), seen in the ships' kill listener that was ours before:
`target=` the ship, `state=` as above behind X4's listener, with the reason on top.

The answers do not stand in the ring of the scripts' runs, as in the test kits: a desync writes 4,096 rows of that one,
which is 56 to 84 steps of a big fight in the players' reports, and a parting is told 20 to 35 steps late.

How to read a parting, for an attacker that ended its fight on PC A only: A has a row 4, 3, 6 or 2 for it in that step,
which names the road of the 'no'. If B has a row 9, `cansee` was answered otherwise. If B has none, B did not ask,
because the target is a wreck there: the ship's death says `wreck` 1 on B and 0 on A.

`isclass` itself has no hook. All scripts ask it all the time, and for a ship it says nothing but the wreck's mark.

The test kits of the 0.29.4 line (contrib/ferrite-0294-target-asks) say more, each 60 steps: sums of all answers, what the
radar held, what X4 answered when it decided about the wreck, and what the radar was told of each object.

## 27 Dec: who had a ship's published place written (`orders`), and since when a PC was alone (`marks`)

Ten games of ours stayed in step where the players' did not: the same fights under Windows with Proton, with the map open,
from outside the ship. So the next parting of players has to name its cause itself.

The answers above say which question was answered with 'no'. The radar takes a target's place from the two copies X4
publishes, and it writes them only on an order (`AddCacheSpecification`, 0x3d5180). An order lasts for two builds; a second
one of the same kind goes into the first, and both last for two builds again. An order of one PC's own marker or effect can
so give a ship's place a third build there, and one copy is another one. No row of a player's log named an order.

`map_specs` stands at that function and hands every order it lets through to `orders`. A row is kept for ships, stations,
zones, sectors and what is above them, asked by X4's class table (slot 572): X4's own `IsClass` (slot 573) says 'no' of a
wreck, and a shot ship is what this is about. Orders for turrets, effects, rooms and cockpits are only counted.

What it costs, measured in a fight of three fleets (x4-ryzen, Proton, 4,405 steps, 20 such orders a step): the first form, a
row for each with two or three walks up the stack, took 0.075 ms a step. Of 1,000 rows 470 neither wrote a place nor met an
order that did, so they could not touch a copy: they are only counted now. Of the rest all but one in a thousand write a
place themselves, and their flags say who ordered: 0x18 is the end of a leg of a flight (0xea9230), 0x19 a thing hung on
another (`ConnectTo`, 0x3d6e50). Only an order without a place that goes into a running one with a place, the third build, is
walked for its callers, for the thing it is about (out of 0x3d7010: something is hung on or taken off) and for whose picture
code runs. So they take 0.017 ms a step in the same fight. (Where X4 keeps the flags does not say it: 1,000 of 1,005 rows
had them on the stack.)

At a desync, behind the answers:

`DESYNC_PLACE_ORDER`: the orders from 90 steps before the first unlike step to 10 behind it, 1,000 at most; and as far back as
they are kept (8,192), 400 at most, those that name one of the last large ships that died or one that somebody did not see
in the 20 steps before. Threads give them, so a step's orders are compared as a set. `kind=`, `flags=` the order (0x18 is the
place), `was=`, `left=` the flags of the one that ran and how many builds it had left (1 and a place in `was`, none in `flags`:
a third build), `scope=` 0 the simulation, else a PC's own picture code, `frame=` 1 the frame thread, `object=` what is
written, `in=` what it hangs on, `moved_0=`, `moved_1=` what has moved since each copy was written, `table=` its class,
`below=` the orders below it, `thing=`, `thing_table=`, `thing_below=` what was hung on it or taken off, `by=` X4's callers,
for an order without a place only; `scope=` is asked for those only too. A thing without a key (0) is one PC's own.

`DESYNC_TARGET_SUMS`: running sums at every 16th step, 1,024 of them, the newest row first: of the answers, then of the
orders of the simulation for objects with a key about things with one, with what they met. The step from which one is unlike
on the two PCs is where to look, also when it lies minutes back. The second is no judge by itself: when a player looks from
outside his ship, X4 gives about one such order more on that PC at the start and one at the end, and the sum stays apart.

`ta_own=` in `DESYNC_TARGET_ASKS` and `TARGET_ASKS_STOP` are counts that are each PC's own: all orders, the nanoseconds all of
this took, rows of objects without a key, rows about things without one, rows by picture code, place orders given a third
build, rows overwritten before they had a key. They are written at a desync and at the stop only, without a step, so nothing
compares them.

## 29 Dec: what scripts asked about people (`people`)

`DESYNC_PEOPLE_ASK`, one line for each question of a script every PC runs, from 90 steps before the first unlike step to 10
behind it, the newest first, 900 at most. `kind=` 1 a property of a person (`question=` its number, `answer=` how everybody has
the person, `more=` where), 2 a way or a lift (`of=` the question's number, `answer=` a number's bits), 3 how many are at a place
(`of=` the room, `question=` which place), 4 the rooms a search goes through (`of=` the first, `question=` how many, `answer=`
one number of them all, the same on every PC, `more=` the same in this PC's own order: not to be compared), 5 the nearest rock
with ore for a miner (`of=` the rock, `question=` how many records of the fields' cells have ore and how far X4 was to look, `answer=`
one number of those records, `more=` the sector's level and the ore in the rock). `owner=` and `name=`
the script. All other fields are the same on every PC while a game is in step. Why: s1-0550h-07-battle3 parted by a script that
moves people, and nothing in its logs named one.

## 27 Dec: what the radar was told of a large ship (`looks`, taken out)

For some hours each entry the radar makes of an object (0x10caef0) was looked at here too, and a large ship's kept as a row
when it said something else than the one before (`DESYNC_TARGET_LOOK`). Two forms of it took 0.11 and 0.12 ms a step with 445
entries a step, twice what a witness may take. `navigation/copy_counts/radar` stands at the same question already: `cc_radar`
says in which step the places are unlike, `cc_radar_sums` and `cc_radar_keyed` whose. So the rows are gone.

How to read a parting from the end to its cause: the answer (`DESYNC_TARGET_ASK`) that is another one; in `PATH_PARALLEL` whether the
radars were given another place before it, and whose (`cc_radar`); then the order for that object whose third build or absence
left the copy behind, its flags or `by=` who gave it; and in the sums the step from which the two PCs went apart.
