# Tick rate: history

The module: `src/native/engine/core/tick_rate.h` and its Lua part `core/lua/tick_rate_lua.h` (were
`lockstep_tick_rate.h`, `lockstep_tick_rate_lua.h`).

## The dynamic step rate (6 Dec 2026)
The session's step rate (dt = 1/hz, tick.h) changes during play. The relay decides from the load the clients measure
and announces each change as a rate entry: epoch E (1, 2, ...), the first step N it holds for, the rate H. Every
permit carries the newest entry the relay held when it issued that permit, frozen with the permit (a resend is byte
for byte the same); a permit issued before the first entry has no field, so the wire of a fixed rate is unchanged.
The relay announces N at least 20 steps past its newest permit, more than the 16-step window of lookahead and
forwarding, so a client that runs step N, on copies or not, holds a permit that carries the entry. It sends one entry
at a time, the next only after every client reported step N.

Every client applies the entry at the same step: in gate_step, after step N's pace hold (step N-1 took the old dt)
and before its FrameTick: the dt word, the rate, the pace origin (rebased to the deadline just held, so the schedule
goes on without a jump), then the presentation modules' hook. The checks that read the step length follow by
themselves; the relay checks each step's real time against its own schedule.

## Checking entries
An older epoch still in the ring must be the same copy. The next epoch is adopted when its step lies after every
step this client ran and no entry is pending. Any other epoch, an invalid rate, a rate outside min..max, an entry at a
gate that did not arm the dynamic rate, or a pending entry whose step was passed stops the session (reason 232). A
hot joiner takes the rate of its step T from its package and accepts the first entry it sees in any epoch; one whose
step it passed must hold that rate.
When a change is announced at T and its step lies ahead (up to 36 steps), the package holds step T's rate and the
number of the change, not its rate: the joiner waits for the change from its first permits (27 Dec 2026). Before, it
noted the old rate under the new number, and the first permit that carried the change stopped it (232 entry_copy;
MEASURED: speak-0296m9-green-rate, joined at 3,042, a change at 3,044).

## Load reports
Load is advisory and never part of the simulation: each step's own work, its period (FrameTick start to FrameTick
start) less the pace hold, the permit wait (with the render-only frames of the gap) and the midstep's MoveWorker
cost. A period over a second (a load, a join, a pause) is left out. Twice a second the gate sends NGLOAD with the mean
and maximum busy time, the step count, its rate and what one more drawn frame takes on this client, so the relay
leaves room for some. It plans from the slowest slot's mean. A lost report only delays a decision.

## Session clock
gate.tick_now returns a session clock in millionths of a start-rate step: each step adds start rate / its rate
(exact integers, the same on every client), so it is the step count at a fixed rate and real time after any switch.

## Test load
native_gate_tick_test_load adds busy time to each step of a window on one slot, so a run can force the rate down and
then back up.

## Not with peer links or wire crypto
gate.tick_dynamic is refused with peer links or wire crypto; the relay refuses the combination too. Mixed sessions
with a Linux client turn it off (the Linux gate keeps one rate).
