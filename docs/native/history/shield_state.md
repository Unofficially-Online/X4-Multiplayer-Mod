# Shield state: history

What was found, and why the code is the way it is. The module:
`src/native/engine/determinism/physics/shield_state.h` (before the move `lockstep_state.h`). Newest last.

## 27 Oct: the refresh at a test boundary

The stored shield state is read without calling a lazy recharge getter, which can write. The field layout is pinned
by the executable and ShieldRechargeSource. X4's getter writes value = max and time = 0 only once the recharge is
complete and the requested time is not ahead of the thread's simulation clock. For the actor reads that cache is
materialised at a shared boundary first: GetShieldPercent (`0x51f5b0`) at the thread's game time (TLS `+0x300`),
then the stored state is read.

## 30 Oct: canonical shields in the census

GetShieldPercent `0x51f5b0` -> `0x79ddb0` (through the thunk `0x7c5f0c`) reads value (group `+0x68`), time (`+0x70`)
and the recharge source (`+0x78`, the ShieldRechargeSource at `+0x90`): max (slot 1, `0x790950`), delay (slot 2,
`0x790990` -> `0x791660`) and rate (slot 3, `0x7909b0` -> `0x7916d0`), all from the group's own fields. Once the
recharge is complete at the read time it writes value = max and time = 0. Every reader does this: a client's UI
that shows a ship's shield bar rewrites the state on that client alone, at the first frame the shield is full (three
ships and their weapons in slot 1's sector: the health hash differed from tick 331 to 380 on client 1 only, and was
the same without view scenes). Both forms read and recharge alike from
then on (not true, see 27 Dec: a full shield reads max, damage reads
it first), so the capture hashes the state a read at the capture time would leave: value = max, time = 0 when full,
else the stored fields. The getters are reproduced, nothing of X4 is called and nothing is written. Pins: the read
and the three getters, the source's slots 1..3; checked when armed.

## 6 Nov: an already-full shield

An already-full shield is canonical too: the lazily computed value is the maximum whatever the changed time, and the
first hit overwrites that time, so it carries no state. Docked ships' shield groups built full kept the changed time
each client's load stamped (the load time on the session, T on a joiner); the census told them apart. An already
canonical full shield is not counted as a rewrite, and a NaN value is kept out. The Linux gate shares
`shield_full_at` and reads its own layout.

## 27 Dec: a full shield is written down by the step alone

The two forms are alike only while the group's figures stay as they are. A real two-player game on 0.29.5 parted at
step 97,200 with one row of the census unlike: an XL ship of player 1, the same hull, shield 391,550 at time 0 on the
PC whose menus had read that ship, 391,514 at time 14,445.65 s on the other. When a generator comes, goes, breaks or is
repaired, X4 adds the group's rate, delay and maximum up anew and goes on from the stored value and time. After "full,
time 0" and after the value and time of the last hit that are two different shields, and with no working generator (rate
0) the second one drops back to its old value. The settled form of the census hid it until then: the raw shields
of the two PCs were unlike from the first check of that game on (its row's canonical= counts differ).

`x4/physics/shield_settle.h` (`native_gate_shield_settle`, a session default, Windows gate) does two things:

- X4's getter no longer writes: the jump past its write (`0x79dec4`, `77 1d`) is always taken. It returns what it did.
- Right before a group's figures change, in an admitted step and by that step's own time, a shield that is full by then
  is written down as value = max, time = 0. The places: the three calls of AddGenerator `0x7915c0` (a generator comes to
  a ship `0x4ce463`, to a station `0x3f5717`; the recalculation behind a hit, a repair, a hack or a reset `0x4d65c0`), and
  the memmove in the removal `0x4ce58b`, the only way off the list (the container's removal calls the ship's).

The second is what keeps the PCs alike: it also covers a read before the first step and a player who joins late, whose
shields come in the settled form. The first is the second lock. A load is left alone: it puts a group together generator
by generator, and a cut to what the first of them holds would lose the saved value.

Rows: `SHIELD_SETTLE_ARMED`, `SHIELD_SETTLE tick= sites=5/5 changes= settled= why=-` with every census (alike on all PCs),
and the first 24 settled shields by step, time and ship in the crash note file (`SHIELD_SETTLED`). A free witness: the
census row's `canonical=` is the same on every PC of a game that began with the module.

Searched for others of the kind: of X4's functions only this getter and the boost energy's (its float copy, `0x855bb1`)
write when asked; hull does not. Since the version after 0.29.5.1 asking for the boost energy writes nothing either
(site six, `sites=6/6`); the stored energy itself is not in the census. Open: shield modifications that change only the rate or the delay (`0x792830`,
`0x2182f0`) settle nothing before, and the native Linux gate has no such module yet.
