# Pilot early: history

The module: `players/input/pilot_early.h`. Newest last.

## 6 Dec: inputs applied in the step they arrive in

A record captured at tick c is in the proposal sealed with c, and every client holds it when step c+lag starts
(lag = k+1): the step cannot start without it. But the probe staged it in slot 6 of that step, and X4's controls were
replayed at the step's start, so it applied one step later: pilot delay k+2, one step (28.6 ms at 35 a second) that
no network needed. Now the gate stages both sections itself at the top of the pilot pass, right before the replay, on
the MoveWorker that replays them, and the plan's pilot delay may be k+1. k, the permits and what a late input does
(the step waits) are unchanged.

- Agreed: the plan's pilot delay comes from the relay in every permit, the same for every client. It is k+1 only
  when the relay runs with --adaptive-early and every client said `NGEARLY|5|<token>|<slot>|1` beside its tick 0
  report. A client without this refuses such a plan (stop 190), so no two clients apply at different steps.
- What ends the session (the pilot pass fails with the name): `early_source` (a section whose capture tick is not the
  proposal tick of the taken inputs), `early_refused` / `early_ui` (the staging refuses one: late, another slot's,
  conflicting, or its apply tick already past), `early_ledger` (see below), and as before `stock_delay_mismatch` /
  `stock_missing`.
- The ledger: each record carries a 32-bit hash of everything its sender had replayed up to its capture tick (which
  record and UI section, of which slot, at which tick). It must equal this client's own hash of that tick: an input
  applied at another step, or not at all, on any client is found one pilot delay later. It is byte 42's top bit (the
  event count's) and four bytes after the record, only while this is on, and left out of a record it would not fit in
  (31 events).
- Checked: the probe decodes the same inputs in slot 6 as ever; a section it would stage differently than the gate
  did is refused there.

## 6 Dec: the delay follows the step rate

With relay --adaptive-delay (once every client said `NGDELAY|5|<token>|<slot>|1`), the delay is the schedule's lag,
and an entry that changes the lag changes the delay at the proposal tick it names, the same on every client. A shorter
delay: the tick before it is quiet and its inputs go into the next record. A longer one: the step whose permit carries
no inputs (a gap) has no record, and the slots hold the last record's stick, aim and trigger, without events
(pilot_held).

## 24 Dec: a held stop really holds

Out of sync, a consistency stop is held, not fired (core/gate/split_hold.h): the step's pilot pass is dropped on that
PC. With pilot early the pass is also what stages the step's records, so the probe's copy of a record of a dropped
step met nothing staged, was refused ("stock record refused slot=1") and ended the game after all, in the very step
of the hold: in all of the four games of 20 and 21 Dec whose reports show a STOP_HELD row. Now the record and the
interface section of a dropped step go with its pass. The running ledger lacks that step from then on, so this PC
neither tells nor compares one until the next session (gate_split.dropped); the other PCs count it as unchecked.

The first game that played this (heldgreen-2, 24 Dec) ended all the same, 60 steps after the hold: "pilot stock capture
failed local_ring_full". This PC keeps its own records in 64 places until a pass has come to their step
(pstk_frame_tick), and with the stop held in every step no pass came any more. A record of a step that was dropped here
(pilot_split_passed) now gives its place free like one a pass replayed.

## 24 Dec: the word that a joined player is gone counts from the step's start

A slot that was open at the session's start and was joined later leaves the session by an ABORT record: the relay puts
it into the first row that is not the slot's own any more, and that row has no pilot record. The probe applied it in
slot 6 of the step that admits the row. Since 6 Dec that step needs the row's record at its start already, so it ended
in `stock_missing_slot` (155): whoever joined a running game and then left, by a crash or by quitting, ended the game
of all the others. MEASURED once (a joiner whose X4 crashed: the host stopped by itself in the step of the ABORT); READ
for the rest. Players who are there from the start leave by the permit's mask, which counts before the pilot pass.

Now `pearly_stage` reads the join section of a row too: an ABORT for the row's own slot is applied there
(`pilot_abort_apply`, the same step, the same numbers), on every PC alike because the rows are. The probe applies it
again in slot 6 and finds it done; what else hangs on it (the join's holds, the chat line) stays there. The status row
counts them as `gone=`. The native Linux gate has its own copy of this module and does not have it yet.
NOT PLAYED when written.
