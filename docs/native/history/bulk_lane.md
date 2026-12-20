# Bulk lane: history

What was found, and why the code is the way it is. The module: `src/native/engine/core/net/bulk_lane.h` (the relay's
half: `tools/dev/native_gate_bulk_lane.py`). See docs/LOCKSTEP-NSLOT-WIRE.txt "BULK LANE". Newest last.

## 2026-12-19: a station plan beside the inputs
Measured on the owner's save (his 129-module station, 150 ms, 20 steps a second): even in the compact plan record v2
(7.4 KB) a Confirm crossed in 48 in-input parts at about one part a step (only ~165 of the input's 240 bytes are free
once the pilot and order sections took theirs) and applied 52 steps after the click; every other UI action of that
player waited behind the parts (50 steps), and a second Confirm of the same plan sent it all again.
The lane: a long build batch (3 parts or more) is put into the lane as one record named by its SHA-256 (first 16
bytes) and leaves the client at once in datagrams of at most 1,200 bytes (512 record bytes each, no IP fragmentation)
on the relay socket the gate already reads (protocol 5); the relay forwards each chunk to the other present clients,
which acknowledge the record once whole and checked against its name, and tells the sender NGBLOK when everybody
holds it. Only then does the sender's UI queue give the batch's reference (25 bytes, a build part with index 0 and
count 0) to an input, so every client applies the batch at that step from bytes it already holds; the 240-byte input,
the permits, the journal, forwarding and the direct (P2P) input path are unchanged. A loss is a delay (chunks again
every 700 ms until the OK; the OK takes two round trips through the relay, and 250 ms sent every first round twice
at 150 ms). Other families' events pass a reference still waiting for its OK (a plan holds no order
back); build events keep their order behind it. The same bytes again (a re-Confirm) are answered NGBLOK at once
(an offer, no chunks). On only when every present client said NGBLHI (an older gate never does: batches then go as
in-input parts, as before); the launcher's relays run --bulk-lane unless X4LS_BULK_LANE=0. Drop-in games are protocol
4 (hot join): no lane there. A restarted gate (a new NGBLHI nonce) holds nothing; the relay sends it what it lacks.

## 2026-12-19: a re-Confirm as a change of its base
The owner's save showed why a second Confirm of the same plan is not the same record: the plan record carries the
station's planned sequence's fingerprint as its base, and after the first apply that base is new (ptn1: base
4479dc82... then 9e805f37...), so the bytes differ in a few places. A record of the same length as the sender's newest
one every client holds now goes as a change of it: NGBLO names that base and the chunks that are equal, and only the
other chunks travel (one of 15 for the 129-module plan). The relay and every client build it from their copy of the
base and check it by its name as any record; a client without the base gets the whole record from the relay.
