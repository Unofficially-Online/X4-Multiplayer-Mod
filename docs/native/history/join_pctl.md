# Join pctl: history

Why a joiner copies X4's own PlayerController from the session. The module:
`src/native/engine/session/join/join_pctl.h`. Oldest first.

## The controller a load rebuilds (5 Nov 2026)

A load recreates the player ship's PlayerController (vtable `0x2c39488`) from `<movement class="player">`. Its
double quaternions start at (0, 0, 0, 1), and its transform copies, times, factors and step state are the load's
defaults, while the session's carry their history (the word list is `pjoin_pctl_offsets` in
`players/slots/pilot_join.h`).

In the step after the join, the controller's transform check (`0x1191740`) compares the incoming transform with its
stored previous one (`+0x220..+0x258`). On a mismatch it resets its history (`0x11914a0`): the elapsed times
`+0x3f0` and `+0x5c8` go to one step, and the cached rows are rebuilt from the load's quaternions. A late-join test
with the reference watch showed it. Inside the pilot window, where the resume carries the same words, slot 1's
controller was equal to the session's after the first step.

## How it works

The saver writes the package line `join_pctl = v1|<runtime ID of the controlled ship>|<the words, 16 hex digits
each, in pjoin_pctl_offsets order>`. At its admission (main thread) the joiner writes them into its own
PlayerController when that controls the same ship; the join keeps runtime IDs, so the IDs compare. It never
refuses a join; the status says what happened (`no_line`, `saver_none`, `shape`, `no_controller`, `other_ship`,
`written`).

## A join default

Measured neutral in the test that followed, it was still put into the join defaults (JOIN_DEFAULT_ON) with the other
admission opt-ins, so it is on in every play session with joinable slots.

## 24 Dec 2026: the ship's own speeds

Two late joins in a quiet place parted at T+1, a third one held. The first object apart was player 1's own ship: equal
place and turn at T, a little further on the joiner one step later (7 mm and 5 mm). MEASURED, the controller's words of
both clients between T and T+1 (JOIN_PILOT): every carried word equal, the two stored speeds apart. They were never in
the list.

- `+0xa0..+0xbf` is the speed the controller answers with (its GetVelocity `0xea6290`; SetVelocity `0xea5790` writes it).
- `+0x160..+0x17f` is the speed the hand-flying step (`0xd95180`) goes on from, `+0x140..+0x15f` the pair beside it,
  which that step turns by the same rows.

READING: while something else flies the ship these are taken anew from its path state (`0xd98e50`); while the player
does, the step goes on from its own words. `+0x19310`, the time the hand-flying step last ran, says which: T itself in
the two joins that parted, 43 s before T in the one that held. A load leaves the speed of one step earlier there (the
session's `+0x220`), so a ship at a steady speed hides the fault and one that speeds up, brakes or turns shows it.

All twelve words are floats, no address among them, and they go to every slot: a second player's ship is flown by the
same step. Slot 1 through the package line `join_pctl`, every slot through the resume's table `pctl`.
NOT PLAYED when written. Still apart in all three joins, the one that held included, and not carried: `+0x180..+0x218`,
`+0x360..+0x398`, `+0x19310/+0x19318`, `+0x19400..+0x194c8`.
Since the same day the resume carries these four too, for player 1 (b1: docs/native/history/pilot_join.md).
