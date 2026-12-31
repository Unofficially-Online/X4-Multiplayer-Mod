# Who is in a small traffic that is over hears it from us: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/attention/traffic_tells`.
Newest last.

## 31 Dec: two PCs, one destroyer, two steps

Test game lays79-aside, kit 0586, sectors shared between the PCs; the sector of the parting was everybody's since step 5,641.
Player 2 stood near a yard there, player 1 did not (measured, both logs read):

- The worlds part in step 6,436 (`rid`), the players' game for good in 6,440.
- A destroyer that was being built in the yard's dock got X4's `DetachedFromMassTrafficEvent` in step 6,428 on PC 1 and in
  6,436 on PC 2. Its script had waited for it in the dock.
- Same on both PCs: when the ship was ready (5,858), the groups of the traffic, all throws of the pass, the drones born there,
  and the last of them gone in 6,347.

## What X4 does (9.00, read in the code)

- The pass (0x8c06d0) goes to each zone: is a player near (0x83ef20), switch the traffic on (0x82ed50) or off (0x82f110), then
  0x831440: what is over goes (0x8bb8a0 says whether), and only then the flights of the rest go on.
- 0x8bb8a0: no flights (+0x268, +0x270), the count at +0x288 is 0, every group of drones is past its end.
- The count: +1 for the way of a ship of the traffic, +1 for each copy of it for an effect that moves along (0xd64820), -1 as
  each of these goes (0xe33f10). Effects are each PC's own: its budget, its timers.
- Who goes is told by an event two seconds later, if it is in no other traffic of the zone (0x8bc520).

So the event's step hung on what a PC drew. That it was an effect on PC 2 that lived on is what the code leaves over; no row of
that game says it. `dq_held` counts it from now on.

## What we do

In the pass, before 0x831440, on every PC: a traffic X4 would take away if nothing were drawn tells whoever is in it, by X4's
own event for the same time, and then has nobody in it. X4 takes it away when its count is 0, as ever.

Not done: taking the count for 0. The copies point to the traffic, and it would be gone under them.
