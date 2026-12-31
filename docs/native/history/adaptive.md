# Adaptive: history

What was found, and why the code is the way it is. The module: `src/native/engine/core/net/adaptive.h` and its Lua
part `core/net/lua/adaptive_lua.h` (were `lockstep_adaptive.h`, `lockstep_adaptive_lua.h`). Wire: docs/LOCKSTEP-NSLOT-WIRE.txt,
PROTOCOL 5 and FORWARDING; relay tools/dev/native_gate_adaptive.py. Newest last.

## 2026-11-01: protocol 5
The protocol 4 input wire, but the relay chooses the input lag. It pings every client while they wait at tick 0,
then announces the plan (entry 1: from proposal tick 0 the lag is L = k+1, the pilot delay P) in every permit before
the first gated step. Later entries ("from proposal tick c the lag is L") change it during a session, each announced
before any tick it changes was sealed. A proposal sealed with tick c applies at c+L(c); a larger lag leaves gap
permits without inputs, a smaller one by d makes the d ticks before c quiet (sealed empty, carried by no permit).
Each permit names the proposal tick it carries, so a client checks every permit against the agreed schedule:
nothing is lost, applied twice or applied before it was sealed, and a permit that disagrees stops the session.
`epoch` counts the schedule entries; a ping's held_us says how long it can have waited unread (0 when it arrived
during a blocking receive).

The Lua methods arm it before gate.start or gate.boot. Once started, a UI reload reruns the arming: only the same
maximum (and the same forwarding value) returns 1. After such a reload the probe re-arms the pilot records with the
plan's delay (gate.adaptive_plan); with the pilot modules in the unit the delay reported is the one they are armed
with now, which follows the step rate.

## 2026-12-03: forwarding (extension 2)
A client says so with NGFWDON beside its tick 0 report. A relay that forwards plans the lag from the slowest pair of
players through it, not from each one's round trip, and sends every report's proposal on at once (NGFWD). With a
fixed plan a client whose next permit has not come runs that tick on the copies when the tick is the apply tick of
the next source and at most m = W-k ticks past F, the newest tick whose permit (and every earlier one) arrived. The
permits still come and confirm every such tick: one that names other inputs stops the session (114), and so do two
different copies of one proposal (115). Gap ticks, a schedule change and a dropped slot's ticks run on permits only.

## 2026-12-06: forwarding window 16
W = k+m was 8. The permits confirm a tick only after every player's report went to the relay and back, so with 8 a
player more than eight steps of round trip away held everybody's steps: in the simulation pings of 20 and 250 ms gave
29 steps a second at 35 Hz, 20 and 200 ms 42 at 60 Hz. The relay now grants W up to 16 (NGFWDW) once every client
said it can; a relay or client of an older release knows neither and the window stays 8. W only says how far a client
may run ahead of the confirmations: the inputs of every tick, and so the world, are the same.

## Journal replay (test only)
With X4LAN_REPLAY_INPUTS=1 the relay serves every slot's proposals from a recorded session's journal, so this
client's own slot in a permit is the recorded player's proposal. The own-slot comparison (stop 56) is skipped and the
permit's blob applies; replay_own counts the permits whose own blob differed.

## 2026-12-06: rate entries
A permit may carry the relay's newest step-rate entry after the mask as <mask>~E.N.H (none before the first entry);
tick_rate.h checks it (stop 232). It is checked also on the permit of a tick run on forwarded copies: its first carrier
can come after such a tick, and its step lies at least TRATE_LEAD steps past that permit, more than the forwarding
window.

## The pilot delay
With the pilot modules in the unit (ADAPT_WITH_PILOT), the plan's pilot delay is adopted before the first gated step:
wire pilot records keep the plan's delay, so a later entry that would make a tick quiet stops with 194 (one of their
apply ticks would have no record). With native_gate_pilot_early the delay may equal the lag instead of exceeding it,
and an entry may change the delay with the lag ("follows"): from then on every record applies in the step its inputs
arrive in, and a record's delay is its proposal's lag. The client tells the relay so beside its tick 0 report
(NGEARLY, NGDELAY), also before the plan.

## 2026-12-18: peer-to-peer input paths (extension 3)
Owner, watching a three-player game whose relay ran on the host's PC: round trips 0.4, 179 and 114 ms, and the delay
covered the two joiners' pair through the host, (179+114)/2 = 147 ms. With gate.adaptive_forward(2) a client also sends
each sealed proposal straight to every other player that answers its probes, from a second UDP socket (the relay socket
is connected to the relay, so the system drops anything else sent to it), and keeps a direct copy as a forwarded one:
the first copy wins, the relay's wins a difference while no tick ran on it. Nothing else changes: a tick still runs on
copies only with every slot's copy within m ticks of F, and the permits confirm it. The relay plans from each pair's
best path, so the joiners' pair costs its direct path and the delay is then set by the slower joiner's leg to the host.
Wire: docs/LOCKSTEP-NSLOT-WIRE.txt P2P; relay part tools/dev/native_gate_p2p.py.
Later the same day, a drop's harvest (haves_answer.rs): a player whose link to the host alone was lost while its direct
links lived could have had ticks run on its direct copies past the relay's drop tick, and the permits then stopped the
session (114). Now the relay first asks the others for the copies of that player they hold (NGP2PHAVE / NGP2PHAD; the
gate answers from its run ring and its copies ring), forwards their union as its own and drops the player past it.

## 2026-12-24: a permit in parts
With 4 and more players a permit passes the 1,472 bytes one packet holds, and a path that drops fragments loses it every
time. A smaller input budget for each slot was tried first and given up: it cured the stall, but hit claims that wait
longer than 8 steps are thrown away, so ships took less damage, the same on every PC and seen by no check. Now the relay
cuts a permit above 1,200 bytes and the client joins it (parts_join.rs; adapt_parts_receive in the C twin).
Wire: docs/LOCKSTEP-NSLOT-WIRE.txt A PERMIT IN PARTS; relay part permit_parts in tools/dev/native_gate_adaptive.py.

## 2026-12-24: one lost permit ended a healthy game
Three player games of 0.28.18.1 stopped with 102 (source_window), both PCs in sync: the relay's packet with one permit
was lost, all later ones came. A client on forwarded copies sent a report again only when it had to wait, so it first
ran the whole window on, then a few ticks more on permits that came while it waited, and so past its 33 reports; the
permit that came again named a report the ring no longer held. In a model of the rings a single loss at 150 ms stopped
70 of 189 games, and in others the client never asked again and stood still until stop 7. Now a tick waits when running
it would overwrite the report that brings F+1 (adapt_in_ring), and that one report goes out again as soon as a later
tick's permit shows the loss (adapt_ask_lost), so at 150 ms nobody waits for it. A waiting client asks from that report
on, however far back it is. The relay is unchanged. Status: lost=<reports asked again while running>/<waits for the ring>.

## 2026-12-24: a lost report of a quiet tick stood the game still
A fault of the cure above, found by its test before any release had it: the waiting client asked from the report that
brings F+1 on. When the delay goes down, the quiet ticks lie right before that report. They free no permit, so nothing
told that one of their reports was lost, and the client did not send it again; the relay takes no later report without
it, so all players stood still until the relay dropped the silent one. The rule before the cure had asked from further
back. Now the oldest report still needed is the first of the quiet ticks before it (adapt_oldest_needed). A second hole
of the same kind was found by reading: when F+1 has not run, the newest two entries do not say how far back its report
lies, because a third is announced while steps of the first delay still wait; there it is F - kmax. The test
plays an outage of one datagram to 25 seconds in either direction, over every change of the delay, with a clean return
or one more permit lost behind it. What ended the player's game was that last one: an outage alone makes the client
wait and ask, only a loss behind it, while it runs on copies again, went unseen for 33 steps.

## 2026-12-24: a waiting client asks for one report, not for kmax
Every report sent again is answered and forwarded to all others. In a model with the real relay, eight players and one
hitch of two seconds, it sent 19,352 datagrams in the worst second (0.29.0.3), and 15,384 when a step that has not run
was asked for from F - kmax on. From F - kmax on, the first report that frees F+1 is known from the schedule: asked from
there it is 3,558, and no game of the tests stands still.

## 2026-12-26: more copies of a report, on a line that loses packets only
Every report takes the one before it along. When both packets are lost, everybody waits for the repeat after 100 ms: a
game with 10 % loss set ran 14.4 steps/s instead of 17.0. Of 60 players' lines four seem to lose more than 0.1 %, one of them
11.9 % for two hours; the others nothing, so a copy for everybody would cost all for a few. Now the relay finds the
line (native_gate_adaptive.LineLoss: a report whose own packet never came, though the copy the next one carries did, and
pings overtaken by later ones that have their answer) and says NGCARRY to that client alone; its reports then take three
older ones along (lookahead's `redundant`), and the relay does the same on the way to it. Sending every packet twice at
once was tried in the model first: worth nothing where packets are lost in bursts of 11 ms. A new session begins with one
again. Status: carry=<older ones along now>/<copies sent so far>. Wire: docs/LOCKSTEP-NSLOT-WIRE.txt.

## 2026-12-29: a line that dies in one direction
Three games of players over Cloudflare (0.29.4, 0.29.5, 0.29.5.6) stood for 45 to 60 s and ended: player 2's X4 waited for a
permit the relay had long sent. Its own words still arrived there (its goodbye did at once, and its launcher was heard all the
time), so the relay called it busy and waited on. In one of them the host's bridge to Cloudflare got no answer to its own requests
in the same seconds; which part of the way was dead is not known for the others. Nothing of ours was due for renewal then.
Now a client that heard no ping for 3 s speaks from a new port (ports_renew.rs). The relay has followed a player to a new port since
24 December. The old port stays open and is listened to, and the two take turns of 2.5 s at speaking: the relay follows only when the
old port was silent for a second, and a line that comes back by itself on the old port must not be lost by the cure. Whichever is
heard first stays, the other is closed with the wait. What it cannot heal: a way that is dead for every port of this player, as
when the host's own way to Cloudflare is gone. Row of the crash note: `LINE_PORT tick= deaf_ms= opened= heard_by=new|old|none stop=`;
status: `ports=<opened>/<the new one heard>`, only when one was opened.
