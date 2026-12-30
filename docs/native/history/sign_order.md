# The signs beside a highway: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/creation/sign_order`. Newest last.

## 30 Dec: a teleport that parted a game of three

A game of three players on 0.29.6.2 went out of step when the host teleported by the map. In that step the host's X4
made two objects more than the other two, and from there on every new object had another number there. Five other
teleports of the same player in the same round stayed in step.

Measured in the three logs: RUNTIME_IDS_ROW has the sum over all callers of a step. The host's sum less the others' is
exactly twice the caller 0x5fd9fe, X4's `CreateObject` for an advertising sign beside a highway. The holders of the
signs were as many on all three.

## What X4 does (9.00, read in the code)

- A highway whose attention rises to 5 or more and that has no signs gets them (function 701, 0x5ffb60, calls 0x5fcdd0).
- 0x5fcdd0 lists the finished stations of the sector that are within 30 km of the highway and 25 km from its ends, each
  with its place on it (0x5f77c0). It sorts them (0x691d90, called at 0x5fd25d): by the place, and two of one place by
  their ADDRESS.
- The place is the nearest one of a search in steps (0x14e55f0, asked for steps of a kilometre): two stations close
  together often have the very same one.
- In each stretch of 25 km every owner has one list of wares, and 0x41b4b0 fills it anew for each station (its last
  argument is 1). So the owner's last station decides. A holder gets a sign for each of its wares that has one in
  adsigns.xml, no picture twice, four at most.

So two stations of an owner at one place are enough: the memory of each PC decides whose wares are shown, and with them
the number of signs. It is no matter of the teleport: any arrival that wakes such a highway can do it, for every player.

## What was done

X4 sorts as before; then the stations of one place stand by the key all PCs share (`world_identity::portable_key`), and
behind it by their number.

## What was not done

- X4 goes through a stretch's owners, and through the wares of a station, by their addresses too. That does not change
  how many signs there are. With more than four pictures to choose from two PCs can show other ones; nothing in the
  simulation asks for them (their parts have no collision).
- A station's own signs (0x7f9bc0) take their picture by a random place in such a list: the same.

## How it is tested

Two X4 on one machine often have the stations in the same order in their memory, so a game that stays in step without
the cure says nothing. X4MP_TEST_SIGN_MEMORY=1 on ONE client turns the stations of each place round behind X4's sort,
as another PC's memory may have them: with X4MP_SIGN_ORDER=0 the two part at the first place whose stations make
another number of signs, with 1 they must not. The row then has `hs_test=1`. No host sends it, and nothing sets it.

## The row

In PATH_PARALLEL, `hs_*`; the fields are described at `fields`. `hs_armed=1` says that it stands, `hs_ties` that the
case came, `hs_turned` that this PC's memory had a pair the other way round. Two PCs with a like `hs_sum` and an unlike
`hs_x4` would have parted, or shown other signs, without it.
