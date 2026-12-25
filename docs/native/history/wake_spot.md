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
