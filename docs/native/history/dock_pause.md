# A ship without a way to its dock: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/flight/dock_pause.rs`.
Newest last.

## 27 Dec: one ship, 97,200 steps

A player's hour on 0.29.4 was slow, and its rows gave the reason to 99 of 100 parts: the steps waited for the
calculator, 7.6 ms each for most of the hour and 17.4 ms in two stretches. The wait stood on stairs of equal height. One
dock ask without a way is three searches of 10,000 nodes (our limit, `nav_search`), 16.5 ms; asked at every second step
that is the lower stair. 86,761 such asks in a row, in a jam of 3 to 10 docking ships whose hulls touched. Two other
rounds of players show the same with one ship at a time.

## What X4 does (9.00, read in the code)

- The flight step of a ship that wants into a dock (0xec7200) makes a job when none is under way (+0x388) and the ship
  has no way (+0x360 to +0x368) or its time of the next ask (+0x378) has passed. With the job it writes that time anew:
  now + 1.0 + a random number up to 0.5.
- The job (0xecc6f0) first sweeps the straight way. Free: done, with an empty list. Else it searches for the ship's
  radius, a half and a third of it; without a result the list is empty too.
- So the pause X4 sets does not count for a ship without a way: it asks as soon as it has read the answer.
- Plain X4 feels little of it. Its search ends after 0.1 s of the clock on a thread nobody waits for, so such a ship
  asks about every 20 steps. Here every PC needs the answer at the same step, so the step waits, and since our searches
  end after 10,000 nodes the ship asks nine times as often.

## The rule

X4's pause counts for a ship without a way as well. An ask inside it still sweeps the straight way; its searches get no
nodes. Nothing that is found is ever withheld: only an ask whose twin has just found nothing is short.

## Where it is kept

The first plan was a table: ship, target, step. It would have to be alike on every PC, so a joiner would need it, or all
would have to forget it at the same step, and it would need the ship's number, which the job does not have.

X4's own time of the next ask can hold it. X4 reads that field in one place, only for a ship that has a way, and writes
it with each ask; its constructor sets 0; the join carries it bit for bit (`join_steer_ranges`). So while a ship without
a way is in its pause, the time stands there with a minus. The step of X4 can only be reached through our entry in the
vtable (`flight/update_key`), so both moments are seen: a job that was not there before (the ship asked) and one that is
gone (it read the answer). What the job is to do and what came of it stands in the job's last four bytes: X4 allocates
0x60 and its maker (0xe851f0) writes up to +0x5b.

A join lets go of the jobs that are done at its step, on every PC (`join_world`, SJOB). Such a ship has read no answer,
the time stands there without a minus, and it looks in full again: on every PC, and on the joiner.

## What it does not do

- Routes (0xec0cb0) without a way: they end the pilot's order and it begins again. Not touched.
- The full look still costs up to 16.5 ms, once in 1 to 1.5 s and ship.
- Native Linux has its own code for these places: without a twin of this one the switch has to be 0 in a session with
  it. There `nav_search` is off, no search is counted, and no pause begins.
