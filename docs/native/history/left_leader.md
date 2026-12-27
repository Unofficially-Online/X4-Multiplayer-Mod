# An escort whose leader leaves its space: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/navigation/left_leader`.
Newest last.

## 26 Dec: a reader of the published copy in the pathing itself

A list of everything that reads X4's published copy inside a step had one open row in the pathing: 0xe94cc2. A players'
game had parted in one escort, 6.2 m and 4 degrees off with nothing else unlike, and a game of ours, in which one PC
saved alone, in one ship that flew behind another one, 29 m off. Both fit this reader. That it was this one is not
shown by either: neither game has a row of the call. The counters below are for that.

## What X4 does (9.00, read in the code)

- A ship that flies with another one has its place and speed relative to that one: its reference (agent +0xf48; in the
  two banks +0xb8, beside the space at +0xb0).
- An object that goes to another sector, takes a highway or leaves the world is put on a list of the pathing manager
  (+0xf0, by 0xead160). PathingManager::ApplyQueuedOrders (0xeace40), between the end of a pass and the change of the
  banks, first carries out all orders that wait. One of them (SetContextOrder, 0xe92430) takes the leaver's agent into
  its new space, in both banks. Then every agent is asked whether it refers to something on the list (0xe955b0), and if
  so its reference is taken away (0xe93fd0 with its fourth argument 1).
- The place is turned back at 0xe94cc2: the reference's place and speed in the follower's space by 0x3df3f0, out of the
  published copy. Everywhere else in 0xe93fd0 it is 0xe8a4a0, by the banks. Here that would be wrong: the reference's
  bank is in the new space already. The copy still has the old parent, and the place of the last picture.
- Which step that picture is of hangs on the PC: a save publishes, and so does whoever asks first after a step.

## The rule

The simulation answers with the place the leader had in the newest bank before the orders ran: the same pass that wrote
the follower's place relative to it, so the follower stays where it was in the world.

- `kept`: at X4's three calls of ApplyQueuedOrders (the register's hooks, `perf::v3_register::wake`, now also there with
  the register off) every ship on the list that has an agent is kept, with its space. One that flies behind another ship
  is put on that one's place, up to eight in a row.
- `answer`: the follower's space is the kept one: the kept place. The follower has gone along into the leader's new
  space in the same orders: the leader's place there, which the order has just written. Any other space: the kept place
  carried over by X4's live links (spaces do not move). A reference that is only a part of the ship that left: its place
  in the ship, put behind the ship's.
- Who left without an agent (a station, a wreck) is not kept: X4's own answer stands and is counted in
  `ll_untold`. Such things do not fly, so their published place does not change from picture to picture. That is read,
  not measured.
- A save and a join carry out the waiting orders too, by the same calls, behind the finished pass and before the banks
  change: the same place in the row as the next step's own call, with nothing in between. What a save changes is the
  published copy, and so X4's answer.

In the fields of `PATH_PARALLEL` `ll_asked`, `ll_left`, `ll_along`, `ll_apart`, `ll_untold`, `ll_leavers` and `ll_sum` are
the same on every PC, `ll_full` is 0. `ll_unlike` (X4's own answer was another; mostly the place of an older step),
`ll_x4sum` and `ll_last` are the PC's own. With the same `ll_asked` on two PCs, two values of `ll_x4sum` are the fault
itself: X4 would have put the same followers back to two places. With X4MP_LEFT_LEADER=1 X4's answer stands and the same
is counted.

Not covered: who is put back. 0xe955b0 climbs from the reference to the ship it belongs to by the copy's parents; a
reference that is a ship or a station itself needs no step of that climb. It looks the reference up by its ID first, and
a leader that was destroyed can be gone from that table on one PC and not yet on another for up to a step: then one PC
puts the follower back and the other does not. That is a fault of its own, and an unlike `ll_asked` is its sign; the copy
shows in `ll_x4sum` with the same `ll_asked`.
