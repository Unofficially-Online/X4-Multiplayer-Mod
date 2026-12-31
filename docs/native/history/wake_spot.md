# A ship that wakes and its free place: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/random/wake_spot`.
Newest last.

## 24 Dec: two ships kilometres apart after a warp

A game of two with dynamic sector loading off parted at step 3,242, two steps after both players had been taken to other
sectors. Two woken ships stood somewhere else on the second PC, at the same height, with the same heading and speed.
Everything the step reads was equal up to there. The warp of the second player began with the same random word on both PCs
and drew 102 numbers on the first and 100 on the second (`WARP_RNG_ROW`, measured). The other warp of the step drew 26 on
both. A ship's look for a free place without a direction costs two numbers: one ship more had its look on the first PC.
The directions worked out from the word show that it was neither of the two ships: both had only got their neighbour's
direction, and the ship itself had nothing in its way.

## What X4 does (9.00, read in the code)

- `Component::ConnectTo` 0x3d6e50 gives a component another parent (function 624, a ship's 0x7ccdf0), asks for its view
  cache anew and sets its attention, all in one call.
- Ship's function 701 (0x7d5270, the change of attention) looks for a free place when a ship wakes: not for one in a
  docking bay or without its flight, and not when the parent in the ship's view cache is a docking bay (0x7cfcb0, called
  at 0x7d5366, its only caller) or another one than the ship's parent now (the branch at 0x7d53a7).
- So a ship that comes into a zone and wakes by that very change stays where it came in. For every other ship the view
  cache is meant to be right.
- The look is `Zone::GetSafePos` 0x835b80, called at 0x7d555e without a direction: it draws one, two numbers of the
  thread's word. It reads the zone's own list of children, not the view cache.
- The view cache (+0xe0, two banks of 0x80 bytes) is each PC's own. It is written when somebody asked for it.

Which of a PC's own doings left the old parent in the cache of a ship far away was not found. The answer no longer hangs
on it.

## The rule

A ship whose parent changed in this step stays, and so does one without a parent (there X4 would look in no zone and
fall; its own comparison hid that). Every other one gets its look. The change is noted at function 624 in the
seven tables that hold it, so docking and undocking count too. Each look draws from a word of the step and the ship.

Value 1 leaves everything X4's and counts what would be different (`ws_more`, `ws_less`), with the last ships' step, key,
parent and cached parent (`ws_last`). In the fields of `PATH_PARALLEL` `ws_asked`, `ws_came`, `ws_words`, `ws_moved` and
`ws_hash` are the same on every PC with dynamic sector loading off; `ws_more` and `ws_less` are the PC's own: a difference
there is the fault that is cured. A player who joins late counts from the join on.

Not covered: a ship that changed its parent in the step in which a player came near is not pushed out of another one's
way, as in X4.

## The cause, watched (24 Dec)

145 of X4's functions read the cached parent, and most of a step's questions about a ship's zone and sector go through
it (`Component::GetWorldTransform` 0x3dde10 with 0 as its last argument has 266 callers). Only Ship's function 701 holds
it against the living parent and decides by that. The others are right exactly as long as every PC has published the same
parents. A ship far from everybody is published when its parent changes and not again, so one publishing missed on one PC
stays for long.

`published.rs` looks at every ship eight steps after it got another parent: both banks must hold that parent.
`vc_looked`, `vc_behind` and `vc_hash` in `PATH_PARALLEL` are the same on every PC with dynamic sector loading off, and
`vc_last` names the last ships whose cache stayed behind (`step:ship:parent:bank 0:bank 1`). It changes nothing, and it
costs a look at each ship that changes its parent, a few a step.

## Where sectors have owners (27 Dec)

With dynamic sector loading and owners the caches are not the same on every PC: `vc_hash` was unlike in 6 of 6 such games,
from step 620 to 860 on, and alike to the last step in 8 of 8 without owners (up to 24,500 steps). In test-asks-0516, -0515
and -0514 one PC alone kept a docked ship in the zone it had come from, and the drones of its trade got another way there.

So in such a game a ship that stayed behind is asked for once more, with X4's own two requests for a ship that came to
another place: the place lists anew what hangs on it, and the ship is written anew. It happens on the PC where the ship
stayed behind. `vc_asked` counts those looked at again eight steps later, together with the ships a hand-over asks for;
`vc_left`, those still behind, must be 0. `vc_all_looked`, `vc_all_behind` and `vc_all_hash` are the numbers of the ships in
sectors every PC works out: the same on every PC, or `vc_all_last` names the ship.

## 30 Dec: two things that touched for too long (row 301)

In rope-0570-26walk (a player on foot at a station, sectors with owners) the common random word was unlike at the end of 12 of the rows
from step 7,700 to 8,360, and alike again after. It is laid anew in every step from the step's number, so nothing had stayed over: in
each of those steps client 1 took five numbers and client 2 three (worked out from the word itself). Neither before nor behind that
stretch did they part.

What takes two numbers in every step for a while, and stops: X4's physics step (0xba600). Two things that touch are written down with an
end time, 5 s on, for one kind 30 s, and written anew when they moved against each other. Past the end time the smaller one is put to a
free place nearby (the call of 0x835b80 at 0xbb308, no direction given: two numbers), in every step until the touch ends. Client 1 had
one more group of touching bodies than client 2 from step 7,580 on (`ISLAND_ORDER`), a pair in a sector it worked out alone. That it was this pair is
reasoned, not yet shown: `ws_stuck` counts these looks on each client.

The look has a word of its own now, from the step and the stuck thing's key, as a waking ship's. A pair that one client has alone takes
nothing from the others' word, and a pair all have is put to the same place whatever other pairs there are.
