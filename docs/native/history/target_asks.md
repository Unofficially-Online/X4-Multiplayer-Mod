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
