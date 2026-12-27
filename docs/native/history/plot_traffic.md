# The small traffic round a station whose build plot changes: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/attention/plot_traffic`.
Newest last.

## 27 Dec: players' games stand while a station's plot is set

In a players' game of two the game stood 40 times for more than half a second between the steps 400 and 9,000, 243 s in
all; the longest were 10 s on the first PC and 26 s on the second (measured, both players' own logs). The main thread
waited for the traffic pass, and the pass computed on one thread: X4 laid the ways of the small traffic round the station.
Before every long stand the first player had changed the size of the station's build plot.

- One laying takes 0.5 to 0.65 s on the first PC and about 1.4 s on the second.
- The number of layings behind one change grew from 8 to 17 (`traffic_lanes=`), and the stands with it.
- A test game with a station of 98 modules and ten changes shows how: 1, 2, 3, 4, 5, 6, 7, 8, 9 and 10 layings. One more
  with every change. The players' game counts the same way: 39 behind three changes are 12, 13 and 14; 17 behind two are 8
  and 9; then 10, 15, 16, 17.

## What X4 does (9.00, read in the code)

- `ExtendBuildPlot` (0x1c4a10, 0x7fe600) sets the plot and puts the build storage at its place (0x7ff060). The storage says
  so (`U::BuildStorage`, function 275, 0x3848d0): to the zone's traffic by 0x831050, and by the zone's byte +0x520.
- That byte makes the zone's next move give it a new traffic object (0x834950, 0x82d680). The old one gets an end (+0xe0,
  0x8bb3c0) and goes into the network's list. Its ways end too: nothing more starts, the craft fly home, and the pass
  takes the object away when none is left (0x831440, 0x8bb8a0).
- 0x831050 walks that list, and only that: the objects that are leaving, not the one that works. It marks each (+0x28c),
  and the next pass switches it off and on (0x8aae20, 0x8aacb0). The ways it then gets have no end. 0x8bb8a0 asks the ways
  for theirs, so the object never goes. At the next change there is one more.
- X4 alone does the same, beside the game: nobody waits, and the traffic round the station grows. A session waits for the
  pass, so that its ships come at the same step everywhere.

## The cure, first part (`ended`, switch value 2)

- X4's three calls of 0x831050 behind a storage's place are ours. X4 does its work; then the marks it has just set on
  objects with an end are gone again. They fly home and go, as X4 means them to.
- Whoever has no end (a script's traffic without one) is marked and laid anew as before. A mark that was there before the
  call stays: a join's.
- Not done instead: leaving the object switched off in the pass. The network's own switch-on (0x82ed50) looks for any
  object that is off, and would lay it one pass later.
- Not done instead, and first tried: leaving out calls that name the old place to the same objects. There are never the
  same objects, there is one more each time.
- The two other callers of 0x831050 (0x11bf8db, 0x11ef59f) have a threshold and are X4's own.

Counted in the PATH_PARALLEL row: `pt_told` X4's words about a place, `pt_spared` objects that were not laid anew for them,
`pt_most` the most at one word (it stays small when they do go), `pt_step` the last step with one, `pt_other` words outside
a step, `pt_hash` all of it in one number, the same on every client.

## The cure, second part (`still`, switch value 3)

- X4 puts the storage behind the plot's near side: z of the middle less half the depth less the storage's own size. Of the
  six sides only that one moves it. X4 places it at every size all the same, and says so, and the zone's byte +0x520 asks
  for a new traffic object: one laying, for nothing. In the players' game such layings were the earlier ones to the last
  bit, their order included.
- The plot's call of the placing (0x7fe6cd) is ours. X4 does everything as before, its events too. The storage's place in
  its zone is read before and after; when it is the same, and the byte was not set before, the byte is put back.
- Same means less than half a metre on each axis and the same turn. The sizes go by metres. A client that has just loaded
  has its places from the save's numbers and may differ from the others by a rounding; that must not decide.
- A size that does move the storage costs one laying, as a finished module does.

Counted: `pt_sizes` sizes of a plot, `pt_still` those that left the storage where it is, `pt_kept` zones that kept their
traffic for it, `pt_kept_step` the last step with one, `pt_place_hash` the same on every client.
