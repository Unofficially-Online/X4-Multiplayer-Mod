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

## 2026-12-24: the sector owners' pieces
What an owner tells the others about its sectors (a ship that leaves, a sector's turn, sums) went through a folder every X4
could reach: fine for two games on one PC, impossible for two players. It takes the lane now
(session/own_snap/piece_lane.h, native_gate_sector_owner.lane): packed by our own packer (perf/sector_owner/pack.rs; ten
carries of a busy sector, 661,152 bytes, become 3.7 times smaller), cut in records of 512 KB with "X4PC", the slot, the
number and the part in front. The record of the step that names a piece leaves the owner only when the relay says every
client holds it, and what was told after it waits behind it, so no PC waits for a piece in a step and the order holds.
A slow line makes the owners' round longer: no turn begins while too much is on its way (sown_tu_full counts those
steps). What a player does goes before all pieces. The relay forgets a piece ten seconds after everybody had it, or a
joiner would get every piece of the session; and it does not send one again while the answer to it can still be on
its way (its sweep every 0.5 s met most records in flight at 150 ms each way).
Not covered: the stop for a sector with a player in it (ops 4 to 6, 12, 13, 17, 18) still needs the folder.

## 2026-12-24: bytes, and a burst that goes with the line
The owners' round waited for the lane in most steps of a busy game (sown_tu_full): 8 chunks of 512 bytes a step as hex, 4 KB
a step or 120 KB/s at 30 steps, whatever the line could take. Chunks go as they are now, two in a datagram: the same number
of datagrams carries twice as much. And their number follows the line: the relay answers a stamp in the first datagram of
each step with how long it stood in line, and the client sends one more a step or a quarter fewer. The measure is the delay,
not the loss: that datagram goes right behind the player's input, so the input waited as long, and a line's queue grows long
before it drops anything. The two clocks are never compared, only the change of their difference. No set speed and no
question to the player about their line.
A model (the relay's own code behind a line of a fixed speed) chose the rule. With 8 datagrams a step as the least, an input
waited 140 ms on an upload of 2 Mbit/s, 430 ms in the old form: the least is 2 now, and an input waits 7 ms on average. A
line that trembles by 25 ms was taken for a full one: the relay takes twice the trembling off, and the best of four answers
counts. Where the host's own line (10 Mbit/s) was too small for three players the relay's repeats every half second made it
worse: a repeat waits for as long as an answer takes now, longer each time, and what the relay has is sent on by the relay
alone. On a long way the 64 KB an owner lets be on their way were the limit, not the lane: 237 KB/s at 150 ms, 119 at 300 ms.
A sector whose turn is told stands still until its bytes are everywhere, so more than fill the line only cost time: an owner
lets as many be on their way as every client got in the last second, for as long as an answer takes, and a quarter more; 64 KB
at least and 256 KB at most. In the model: 924 KB/s for 593 at 60 ms, 727 for 235 at 150 ms, 377 for 117 at 300 ms, and a piece
takes about as long as it did (159 ms for 126, 315 for 306, 635 for 638). "What the lane carried in half a second" was tried
first: no more at 300 ms, and at 5 Mbit/s a piece took 456 ms for 163 with nothing won.
Old and new gates play in one session: the relay keeps bytes and writes to each client in the form that one reads. What the
simulation sees is the same in every form: a record counts when every client holds it, under its SHA-256.

## 2026-12-25: a sector's turn in parts
Reading a sector was spread over steps already, but three things of its turn were one go each: listing it, putting the piece
together, and taking it in on the others. For the largest sectors (850 KB and more) each took 12 to 13 ms of one step
(sown_tu_begin_max, _end_max, _done_max; 24 Dec), a third of a step at 30 Hz.
With X4MP_SECTOR_PARTS=<KB> the owner lists and puts together in portions, by count, and the piece goes in parts of so many
KB of what changed. Each part is a piece with a record of its own, and a message takes no more of turns than one part may
have: no PC takes in more in one step, while the sector stands still. All parts go into the lane one right after the other,
only while it has room for all of them, and only when the parts of the turn before have gone into messages: else the parts
of all turns of an owner (8 sectors of 23 parts) would stand before everything it tells, and the lane, which keeps 512
records, could drop a piece nobody had read. The first part has besides the zones to make and the whole list of who sits in
which zone or dock: a place is told in the frame of the zone, and every ship lets go before any docks, so that list is never
cut. The last has what is gone, and only with it do the owner's sums of what the others have change. Both ride with what
changed: parts of their own would be two steps more, and an average turn (300 KB) has two or three parts.
An owner that leaves or hands over in the middle ends the turn on every PC in that record's step; the next owner asks one of
the others for its sums, so nothing remembers half a turn. A crossing between two parts stays as it was told: what is taken
in later is asked for its sector again. A list walked over several steps keeps runtime numbers, never addresses: X4 may free
an object meanwhile and put another at its place.
0, or unset, is one piece and one go, as before.

A sector stands still until its first owner has read it, for only then does the owner know what the others have of it. When a
session begins, 70 sectors a PC are read one after the other in 600 steps. The rounds had begun with those read first: eight
stood still for their turns from step 1,110 on (sown_tu_most 501 and 503), no turn could be read before the last of the 70, and
the first ones were told between 1,520 and 1,640. Now a round begins only when nothing new is left to read and no sector is
about to get an owner (sown_tu_first counts the steps it waits); the turns come no sooner, and the eight go on meanwhile.
The 70 themselves stood until each was read: the first player's PC gave all of them away between step 910 and about 1,220,
twice as fast as they are read, so the last ones stood for 300 to 400 steps. (MEASURED in three games of 25 Dec; that all get
their owner in one step, as this said before, was wrong.) Now each PC takes its next cluster itself, when it has fewer than
8,192 objects to read before, some twenty steps' work; until then the sector is everybody's and goes on. Who gets it is as
before: whoever is alone there, else the one with the fewest objects. All that wait are dealt out at one time, by every PC in
its head: when only the one with the least by the plan took its next one, the PCs waited for each other's records and read
nothing half the time (a simulation: 896 to 1,564 steps for all, 617 when dealt at one time). sown_tr_void counts clusters two
PCs took. A large one (23,000 objects) still stands for some 60 steps.
sown_tu_unread_max is the longest such wait in steps, sown_tu_unread all of them together; sown_tu_still_max begins with a turn
and says nothing of it.

## 25 Dec: more on its way, and a burst that waits for the answer to the last one more

A PC with sectors of its own may now have more on its way than 64 KB (blane_fills). MODEL, not a game: the relay's own class,
the burst rule copied by hand, two PCs that both tell turns of 45 KB, 150 and 300 ms there and back, a line of 2 Mbit/s at one
end. With the wider room alone the turns doubled, but a player's own packet behind them waited up to 440 ms once in a while on
the slow line, 175 before: the burst grew by one with every good answer, and an answer tells of a step an answer's time ago.
Now it grows by one only after as many good answers as steps begin in an answer's time, and falls to half, not to three
quarters, when the best of four answers waited for more than 20 ms. The same model, turns in 100 steps a PC, and a packet's wait
in ms (mean, 95 of 100, longest), over six runs:

    there and back        before                      now
    fast, 150 ms          9.9   0 / 0 / 0             17.6   0 / 0 / 0
    fast, 300 ms          6.7   0 / 0 / 0             16.9   0 / 0 / 0
    sends at 2, 150 ms    8.8   23 / 83 / 106         9.8    21 / 88 / 383
    sends at 2, 300 ms    6.3   13 / 69 / 97          10.0   4 / 23 / 177
    receives at 2, 150    9.9   53 / 112 / 128        13.2   25 / 86 / 294
    receives at 2, 300    6.0   56 / 124 / 174        11.5   24 / 99 / 213

The longest single wait is still longer on a slow line. A line whose delay trembles by 30 ms each way counts as full most of
the time, before and now (5 to 7 turns): the relay cannot tell the two apart within a second.

## 2027-01-01: what our packer leaves goes in short codes
The pieces of sectors are most of what a player sends in a busy game. Our packer (perf/sector_owner/pack.rs) names what stood
there before, but each byte it leaves still went with eight bits. Behind it a second stage of our own
(perf/sector_owner/squeeze.rs) gives a byte that comes often a short code and a rare one a long one (Huffman's codes), for eight
kinds of bytes: the steps, the counts that go on, the first byte of how far back and its others, and the new bytes by their
place in the piece, counted in fours. A kind has codes of its own only where they save more than the table of their lengths costs.
Nothing changes for the relay: it keeps and sends these bytes without reading them. A piece's first byte says in which form it
comes (1: as the packer left it, 2: in codes), so a PC of another version reads nothing wrong: it says that it could not
(sown_pc_unread, goal 0). In codes a piece carries a sum of what the packer left; whatever else comes out is refused.
Measured with made-up sectors only (keys, places, speeds, times; much noise): 133,067 bytes behind the packer go as 115,197, and
12,492 as 10,793; 0.25 ms to pack and 0.20 ms to unpack 100 KB, with a game on the same PC. Real sectors repeat more: zlib made
55,932 of the 98,295 bytes our packer leaves of one. What this stage makes of them is to be read in a game: sown_pc_packed are
the bytes before it, sown_pc_coded those that went, sown_pc_plain the pieces that went as they were.
Before a piece goes in codes the PC that sends it reads it once itself: if it does not come out as it was, it goes without them
(sown_pc_miscoded, goal 0). A piece nobody can read would be missed on every other PC at once.
X4MP_PIECE_CODES=0 at the host: no piece goes in codes, and every PC still reads both.
