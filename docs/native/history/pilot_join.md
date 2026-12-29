# Pilot join: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_join.h`; its
Lua calls are in `players/slots/pilot_join/pilot_join_lua.h`, its per-slot modules' part in `pilot_join_modules.h`. The design is in
reports/LOCKSTEP-JOIN-IN-WINDOW-20261104.txt (stages W1..W3, steps R1..R6). Newest last.

## 4 Nov: bodies off around a join save (W3 part 1)

X4 loads only a save with exactly one player (UniverseClass::Import `0x8dca31`). With the cockpit bodies connected
(pilot_foot_body) every player 2..N is a saved player component of its seat's room. So a join save at T is armed on
every client of the session, savers or not: taking a body off changes the tree, and a client that skipped it would
part. The body guard takes every body off in T's pass, as for a get-up, on the UI thread where a slot's scope can open
(the frame thread's join boundary cannot: it stopped with park_scope). The bodies come back PFBODY_SETTLE ticks later
the same way. X4's save after step T then holds the real player only.

## 4 Nov: what the joiner needs (pilot_players, pilot_state)

- pilot_players: per seated slot, the ID ranges of its steps, and for every slot a construct or seat step allocated,
  the session's runtime ID (generation << 25 | slot), its created identity and creation tick. The IDs must come back
  in allocation order; the joiner replays them through the hot join's allocator (join_ids_replay) around the rebuild.
- pilot_state: named blobs, each the raw bytes of a table of this build (both sides run the same build; the package's
  build pins say so). Ring entries only for apply ticks after T. All-zero blobs are written as `0`.
- Pointers never travel. A seat's store holds X4's control banks (the image-base regions of virtual_players); the
  region marked pointer (the environment zone that `0xd95180` compares) travels as the zone's portable ID. The
  session's raw pointer once crashed the joiner in `0xd9a478`.
- The loaded ship already has its PlayerController, so the seat adopts it and only the construct's IDs are replayed;
  the session's own controller allocation stays an unused slot on the joiner (set mode never hands a slot out twice).
- R5 (the per-slot modules: death records, leased guns, the UI replay's sections and order aliases, hit claims in
  flight) lives in pilot_join_modules; what is not carried refuses before anything changes.

## 5 Nov: the rebuilt player's and controllers' own values

- A rebuilt player starts three of its fields at their defaults: `+0x6a08` (a flag at `+0x6a0c`), and the two times
  `+0x6e48` / `+0x6e50` (-1.0 on a new player). They are carried as values and written after the seat.
- A load recreates each PlayerController from its saved movement element without many of its own values. Equal on the
  session's two clients but different on a joiner: the times `+0xc0/+0xd0/+0xe8` and their flags (the load's game
  time on a joiner), `+0x58`, `+0x2b8`, `+0x2f8`, `+0x3a8`, three doubles `+0x3b8/+0x3f0/+0x5c8`, the cached rows
  `+0x220..+0x278`, and the double positions `+0x448..+0x4a0`, `+0x550..+0x578`, `+0x5f0..+0x618` (text precision
  after a load). Not carried: the listener ID `+0x18` (the runtime ID registry owns it) and the counters and indices
  `+0x670`, `+0x718`, `+0x788`.
- The current transform (`+0x60` position, `+0x70/+0x80/+0x90` rows) and its copy `+0x100..+0x13f` were added: the
  joiner held the load's exact rows where the session's carry 2^-24 residues, and step T+1 moved them into the
  previous rows, so they were the load's again. A ship 580 m from slot 1's axis-aligned ship showed it. Also the last
  update's time `+0xf0` (T on the session, -1 on the joiner), `+0x1c0/+0x1c8`, and `+0x3e8`; step T+1 had set the
  elapsed times back to one step's dt on the joiner (0.05 against 31.70 and 16.95).
- `+0x438`, `+0x540`, `+0x5e0` are -0.0 on the session and +0.0 after a load.
- A third transform copy `+0x320..+0x35f`, three double quaternions (`+0x428`, `+0x530`, `+0x5d0`: the session's
  with their history's residues, (0,0,0,1) after a load, the source of the rows' 2^-24), the step's dt `+0x3c0`,
  `+0x3f8..+0x408`, the vector `+0x410..+0x420`, `+0x4d8/+0x4e0`, and four factors `+0x6f8..+0x710` (0.8, 0.8,
  0.2, 0.8 on the session, -1 after a load). Not the container `+0x2b0..+0x318` (four heap entries on the session,
  empty after a load).
- Slot 1's controller (X4's own, loaded with its containers) then equals the session's after T+1. A slot k's
  controller, made by the rebuild with empty containers, runs a first update in T+1 that builds them; with all the
  words above its transforms came out 4 km from the session's (without them: ULPs). So those words go to slot 1 only.

## 6 Nov: experiments for slot k

The window's fixture race started from slot 2's ship a few ULPs off at T+1, and the fixture ships' avoidance saw it.
Of the slot-1-only words the three quaternions are the ULP candidates (the 4 km came with all words together).
native_gate_join_slotk_quats lets them through for slot k; native_gate_join_slotk_words (a mask of six groups) the
others. With the quaternions, slot 2's rotation was equal after T+1, its position and velocity still ULPs apart.

## 7-10 Nov

- The object code counter is held over the resume (join_code_hold): the session made what follows before T.
- A session whose only present slot is 1 rebuilds no slot: the resume still makes the slots' near page (the body kill
  stub lives there), installs the slots' frame hook (else hook_lost), and latches the canonical player from the
  singleton as take-2 does (else singleton_changed at the first check).
- native_gate_pilot_first_stores: every slot's first store, absent slots too, is carried, so a late seat or respawn on
  the joiner starts from the block every session client took.
- A joiner adopts a slot's ship that was built after the load (pjoin_m5_adopt_ships) before R1 seats in it.

## 24-27 Nov: chair and helm

The save holds the seat's chair and the ship's NPC pilot state, so the rebuild runs with the chair and helm holds on:
no chair post, no signal.

## 5-7 Dec: posts and walking

A slot at a secondary control post at T takes no controller there, so only the construct's IDs are replayed. Slot 1 at
a post or walking at T: X4's player was loaded there, and the resume starts slot 1 at its post or walking as take+1
does (pilot_native), installing the native layer on the stock slot's ship.

## The per-slot modules' state (pilot_join_modules, step R5)

Carried from the saver in frame T to the joiner in its first pass at T+1, after R1-R4:
- m5, one blob: each slot's death record (states, counts, ticks, runtime IDs), the death module's seat counters, each
  slot's window runtime ID, each slot's leased guns by runtime ID with their group and last trigger, the UI replay's
  order queue aliases and every slot's applied creates (runtime IDs, the same on every client), and for the checks
  the modules' arming, the foot states and the missiles shooting;
- dh: slot 1's held keys (released at a respawn's seat);
- urK_I: the UI replay's staged sections with an apply tick after T, captured before T, in rows the joiner's catch-up
  does not carry;
- hrI: the hit claims staged for an apply tick after T, raw, so a deferred shooter claim keeps its deferred flag;
- hc: the consumed projectile keys.

The joiner binds each leased gun to its own object by runtime ID. The controller comes with the save: the joiner's own
lease at T+1 found every slot gun with its MindlessShootController already, and installed none. A gun that is gone or
whose controller is not a Mindless one refuses. Without the carried lease the joiner leased anew at T+1, and a gun
firing then would have waited on the joiner only.

10 Nov: a slot ship other than the window's (a respawn before T) was refused as slot_respawned. Now the joiner takes
the session's ID for that slot, as the death module's seat does on a session client, and resolves it before R1
rebuilds the slot's player in it; the joiner's objects sit at the session's runtime IDs (native_gate_join_ids).
Refused when no live object has that ID (slot_ship_missing) or it does not resolve (slot_ship_unresolved).

5 Dec (m5 version 2): secondary control posts. Slot 1 at a post at T (X4's own player, loaded at its post from the
save) and a slot k at one (seated without a controller) are carried. m5 holds each slot's post by name: a seated
slot's, or an unseated slot's pending first seat at a post. The joiner takes them as its pending first seats before R1,
so R1 seats a slot at its post untaken and an absent slot keeps its pending post for its handover seat; R3 starts slot 1
at its post as take+1 does.

6 Dec (m5 version 3): what a continued session's slots still start at (pilot_start) is carried too.

24 Dec: the pilots' ledger (pe). Each input record carries its sender's running hash over what every step applied
(players/input/pilot_early.h), and it runs from the session's first step. The package did not carry it: a joiner began
its own at T+1, and the first record it checked (captured at T+1, applied one delay later) ended the join with stop 155
early_ledger, whatever the world was. It lay hidden behind joins that parted earlier: the first quiet join into a busy
save whose 728,344 objects were equal at T+1 stopped at T+7, with the same pilot receipts on both clients. Now pe=
carries T and the ledger through T while pilot early is on; the joiner goes on from it before its first pilot pass. A
package without it for a joiner with pilot early (or the other way round) is refused as state_ledger, and a saver whose
ledger is not T's writes no package. The count that shows it: PILOT_EARLY checked= above 0 on a joiner.
The same search found a second sum that runs from the first step and is compared: the hash of the faction records run
(ui_faction, ;h of the receipt), 0 until a player changes a faction setting. A join after that would have parted at
T+1. uf= carries it, with the table of X4's IDs for the tokens a create answered, which a later record may name.
Two numbers more, not compared but named by later records (cs): the number of the last call or notice started, by which
an answer finds its call (a joiner counted from 0, so an answer after a join met another call or none on the other
clients), and each slot's long-range scan being charged at T, which a joiner started uncharged and so sent at another
step. A call still open at T is not carried; the save waits for it (join.md).
Two gaps in the faction records, found by the reader of uf: a record comes in up to 24 parts, one a step, and a joiner
whose T fell between two of them dropped the rest and stood with another hash; uxK= carries the parts that had come.
And a player who comes back into a slot numbered its new rules from 1 again, while the table answers with the first rule
kept under a number: every client would have changed the old rule. The joiner's numbers now begin behind the highest of
its own slot in the table.
The ships that left a dock exactly in T (bd): they keep the dock's speed limit in T+1 by a list of ours
(body_pose/departures.rs), which a joiner had empty, so such a ship could fly faster there. About nine ships in 6,500
steps needed the list, so one join in some hundred could meet it. Found by a reader, not seen.
The Rust text of this module (not shipped: rust/modules.txt says c) has no pe, uf, cs, uxK, bd, b1 and tg yet.

## 24 Dec 2026: the ship's own speeds

The words `+0xa0..+0xbf` and `+0x140..+0x17f` were added to the carried list, for every slot (102 words before, 114
now). Why: docs/native/history/join_pctl.md, 24 Dec.

## 24 Dec 2026: what player 1's hands hold

The first quiet join with player 1 flying by hand over T, on a build with the ship's own speeds, parted at T+1: place,
speeds and every object of the world equal, player 1's ship turned otherwise by 6e-9 rad in pitch and 7e-10 in yaw.
MEASURED in the package: both axes of the stick were held at T (0.2 and -0.6), and the solver travelled whole.
READING: X4 keeps the stick, the keys, the throttle and their timers in a bank of globals (0x2f4b720 on) and writes an
axis only when it moves. Slots 2..8 have that bank in a store of ours that travels (store<k>); player 1's lies in the
globals, and a load starts it at zero, so on the joiner the stick was let go until each axis moved again. The timers too:
X4 drops an axis' inputs for a moment after its controls start, on the joiner after its own load only.

b1 carries that bank for player 1: the regions of virtual_players that are the simulation's or a device's, as in a slot's
store. Not the zone's address, nor this PC's menu locks, settings and saved mouse steering. With it go player 1's walking bank when it walks at
T, its flight assist's four flags, and every word of its controller that is no address and that no named reason leaves
out (hands.h pjoin_b1_left). That is a rule in place of a list: four joins in a row had each found the next missing word.
The test compares the whole controller, 0x19520 bytes, with the solver as PCSV carries it.
The log's row JOIN_HANDS says on both PCs what went over and how much of it differed on the joiner.
NOT PLAYED when written.

## 24 Dec 2026: what each player has selected

READING, not seen in a game: X4's save holds a player's activity (`+0x6ab4`) but not its target (`+0x6dd0`): nothing in
the player's import writes it, and only 0x3e73f0, 0x3e7560 and 0xaecb60 set the holder at `+0x6dc0`. So a load leaves
every player without a target, while the session's target counts in every receipt (PUIREP_1): a join while any player
had something selected would part at T+1. MEASURED: in none of the 26 late joins whose logs were kept was anything
selected at T, so no game could have shown it.

tg carries, for every player, the holder's words from `+0x6dc8` to `+0x6e40` (its ID, the place on it, the shot-at flag);
an address on either side stays the joiner's own. Nothing is announced on the joiner: the session's scripts heard of the
target when it was chosen, and X4's own setter would post that event once more, with a shared ID.
The log's row JOIN_TARGETS names each player's target on both PCs.
NOT PLAYED when written.

## 24 Dec 2026: the number of the next rule, and the own settings of players 2 to 8

READING, not seen in a game; found by going through everything a step compares and asking how a joiner gets it.

1. The three rule managers (blacklists, fight rules, trade rules) number their rules with a counter. X4's import sets
   it to the highest rule in the save. A session in which the newest rule was deleted stands higher; the receipt
   (UIFAC_1) compares the three counters at every step, and the next rule would get another number on the joiner.
2. `presentation/ui/menus/player_settings` keeps the own paint and clothing theme, loadout level, waits, illegal wares and
   reservation of slots 2 to 8 in a table of ours. It is filled once, when the slot's faction is first known, from
   player 1's settings of that moment. A joiner filled it from player 1's settings at T: apart (part ;P) as soon as
   player 1 or the player concerned had changed one since the start.

st carries the three counters and the tables. A theme goes over by the key of its node in X4's list, a ware by X4's hash
of its ID; the joiner looks both up in its own lists. The list of themes has no address the build table knows, so the
look-up starts at a theme player 1 has and goes up the tree. A slot the session has not filled is not filled on the
joiner either: the next pass fills it on every PC alike. What could not be looked up stays the joiner's own and is
counted (`lost=`). The log's row JOIN_SETTINGS says on both PCs what went over.
NOT PLAYED when written.

## 24 Dec 2026: the frame a ship is held in at a dock

MEASURED in one late join (c1kev-ma-01, T 3,822): the two worlds were equal at T+1, but player 1's ship had another speed
and turn after the joiner's first step, and the join failed there. Of the 320 words of its controller that both PCs wrote
to the log one differed: `+0x19390`, an address on the host's PC and 0 on the joiner's. In two earlier joins it was 0 on
both, and the ship moved alike.

READING: `+0x19390` is the object in whose frame the ship is held while it comes in to a dock. X4's setter (0xd9b3a0)
turns the controller's place, speed and turn into numbers relative to it, sets the flag `+0x19400` and tells the path side
(the agent's `+0xf50`, which a ship's route carries). b1 and the words of every slot's controller carry the relative
numbers, but no address, so the joiner took them for absolute ones.

fr carries for every player the object's runtime ID, its place and motion (`+0x193a0` to `+0x19400`) and the flag. The
joiner takes the object with a count, as X4 does, and gives its own back. A joiner that has no such object refuses the join
before anything is built (stop 91, `frame_object`). The log's row JOIN_FRAMES names each player's object on both PCs.
NOT PLAYED when written.

## 24 Dec 2026: under Wine an address looks like a number

MEASURED in two late joins of a new game under Proton with player 1 flying by hand (c1m2): step T+1 crashed in one and
never ended in the other, both in X4's read of the ship's speed (0xd8b3e0), which walks a list in the controller at
`+0x2e0`. The joiner's log holds the controller twice: before the pilot's restore the list's pool (`+0x318`) is the
joiner's own; after it the same word is the address the host has. Joins on Windows with the same build went past T+1.

b1 left out the two containers as `+0x2a0` to `+0x318`, but the second one ends at `+0x320` and its last word is that
pool. On Windows the rule "a word above 4 GB that is a multiple of 8 is an address" kept it back. Under Wine the heap
lies below 4 GB too, the word passed for a number and went over. By the same way the object a ship is held in at a dock
(`+0x19390`) and the link of a player's target (`+0x6dc8`) would have gone over.

These three are named now and stay the joiner's own whatever they look like. The rule by size stays for words nobody has
named. The solver's own rule for low addresses (session/join/join_world/solver.h) is not used here: it takes one number
in eight for an address where the memory behind it exists, and a ship's place is such a number.
NOT PLAYED when written.

## 24 Dec 2026: a joiner beside a player 1 who walks

MEASURED in three late joins with player 1 on foot on a station (each ended at the check of T+1; three joins with a seated
player 1 beside them as the control): the host's FIRST_PERSON context was on, the joiner's off (`foot_on` 1 and 0, in
the check as `|W<state>.<on>:<bank>`); the walking bank had come with b1 and was empty again; the joiner took two object
numbers more in T+1; its walking controller stood 1e-6 m beside the host's, without the speed.

READING, four causes:
- `pfoot_on` was in no package. The joiner's first walking pass, in T+1 itself, takes X4's context over
  (`pfoot_install`) and there begins the bank anew by `pfoot_on`. So b1 now carries it, and the joiner takes the context
  over before it writes the bank; the first pass finds that done.
- X4's save writes the walking controller (U::FirstPersonController) as text and leaves most of it out. b1 carries what X4's
  own copy of one copies (`0xd66e30`), without its addresses (walk.h).
- The walking body (`+0x270`, `+0x81`) is made in the controller's next update when there is none (`0xd7cf00`): in T+1 on
  the joiner, long ago on the host. Its two numbers are the ones the check told. After T every playing client now ends
  it as X4 does with the controller (`0xd7cc30`), so that every client makes it in T+1 on the same numbers.
- The player is told of a posture (walks, stands, crouches: `+0x3a0`) when it begins and when it is over. The joiner began
  one in T+1, the host did not. It is over on every client at T too.

What the player holds on to (`+0x380`) is a counted address: with one the save waits for another step (`walker_holds`;
wrong, see 25 Dec).
Players 2 to 8 on foot at T are refused as before (`foot_at_T`). Rows JOIN_WALK (every playing client at T) and JOIN_HANDS
(`foot_on=`, `feet=<carried>:<bytes that differed>`).
NOT COMPILED and NOT PLAYED when written.

## 25 Dec 2026: the floor under a walking player 1

MEASURED in one late join of a new game with player 1 walking on a station: the host was asked for the save 21 times in
780 steps and answered `walker_holds` each time; the relay gave the join up.

READING: `+0x380` of the walking controller is not a thing the player holds on to. It is the component under its feet
(`+0x388` the part of it, `+0x390` and `+0x398` the last ones by number): X4's update asks the walking body in every step
what it stands on and sets it (`0xd7df10`). It is empty only while the player falls, so the wait had no end. While there
is a floor the controller counts place, speeds and view from it (`+0x100` is its frame), and a package has no word for a
component's part.

The floor goes at T now, like the body it was found with: X4's own setter with none, on every playing client, as X4 does
itself before it puts the player somewhere else (`0xd7ddf0`, `0xd81b00`). The numbers b1 carries then count from the room.
The update of T+1 finds the floor again on every client from the same numbers. Row JOIN_WALK has `floor=<0|1>`; a floor
that is still there behind it refuses the save by name (`walker_floor`).
NOT PLAYED when written.

## 25 Dec: a player's IDs by name, not as a range (pilot_players v2)

Each step that builds a player noted the ID list's head before and after it, and the package listed every slot between
the two. That holds while the next slot is one more. Since freed slots come back to the front of the list, a player who
joins later than about 3,800 steps into a game can be built from any slots: the range named others, or none (READING; in
one package the next free slot was not one more at 13,589 places). The steps now note the IDs themselves (`pjoin_took`,
at most 32 a step), read off the front of the list before the step, as many as the head has moved. The text's ranges say
which of the listed IDs each step took. A joiner notes the IDs it rebuilt a player with, so its own package of the next
join says the same. Why the replay refused such IDs: join_ids.md, 25 Dec.
NOT PLAYED when written.

## 27 Dec 2026: a joiner fell out in its first step when player 1 was on his feet

MEASURED in one late join (T = 2,989; player 1 had got up from his seat 40 steps before and stood in the cockpit): of
532,499 things of the world one was unlike at T+1, player 1's own figure (U::NPC), by its place alone. Every late join of
that kit with a seated player 1 held; the one other late join with player 1 on foot fell out at T+1 too.

The joiner's log says where the script that keeps the figure beside its player (md.X4LAN_UiReplay.AvatarStep) found
player 1 in T+1: at (0.000001, -0.154947, -0.359397) of the cockpit, the host at (0, 0.077111, -0.915290). The figure
stood at that wrong place then (READING: the script took the way between for a ride on a lift) and was asked for a walk
that X4 refused (FOOT_AVATAR_NOWALK); the host's did nothing.

READING: X4 answers for a walking player's place out of its controller (`0xd81ec0`: `+0x20`). b1 carries those numbers
(24 Dec), but the joiner wrote them in the slots' pass of T+1, and the scripts of that step run before it. So they are
written at the admission now, as pilot_absent and the missions' table are for the same reason; the pass writes them once
more and finds nothing to change (`JOIN_HANDS ... feet=1:0`). Row JOIN_FEET tells both places.
NOT PLAYED when written.

### The same day, later: the numbers counted from the floor

MEASURED in two late joins with that cure (one player 1 standing in his cockpit, one walking on a station): the figure of
player 1 was the one thing apart at T+1 again. JOIN_FEET: the load had him at (0, 0.0778071, -0.9152896), what the host's
own script says; the package at (1e-6, -0.1542512, -0.3593967), and that was written over it. On the host JOIN_HANDS
stands before JOIN_WALK (`floor=1`): b1 is made before the floor is taken off, so its numbers count from the floor and the
joiner took them for the room's. The step before this one was right about the hour of the writing and wrong about what
was written.

The package is made of a copy now, on which X4's own setter has taken the floor off (`x4/input/walker_floor.h`); the
controller is not touched before its time. JOIN_WALK says `apart=` on the PC that made the package: the bytes of it that
are not the controller's once the floor is off, 0 wanted. JOIN_FEET's two places should be the same to a hair.
NOT PLAYED when written.

## A guest who comes while player 1 gets into the spacesuit (27 Dec 2026)

A player who asks for the spacesuit is told to the simulation some steps before X4 has them in it (3,040 and 3,058 in the
test game late-ships-mine-0296lj2); until then `pveh_allow_until` says that another vehicle is expected. A guest who joined
at 3,049 had no such word: their own copy of player 1 changed its vehicle and their game stopped with `foot_controller`.
The m5 record (version 4) carries both of player 1's windows now: this one, and the one behind a left suit in which they
may walk into a ship (`pveh_aboard_until`). The check that stopped the guest is of X4's own player alone;
players 2 to 8 change their vehicle by our own code, whose slots travelled before.

## The walking body of a player 1 who does not walk (27 Dec 2026)

MEASURED in two late joins with player 1 floating in the suit at T (late-rid-0296lj2 and late-rid-0296m7): the guest took two
shared object numbers more in its first step, both in the making of the walking body (`0xd7cf00`, called by the
controller's update). The host took none in any step of the game, although its player 1 had walked about the ship
before: that part of the update needs the body, so it was made before step 1. The numbers parted one step behind the join.

READING: X4's update makes the body as soon as the room is ready, before it asks whether the player sits (`+0x2e0`), and
nothing takes it away until the controller goes. The cure of 24 Dec ended it at T only while player 1 walked. It ends now
whatever player 1 does: the update of T+1 makes it on every PC or on none.
Players 2 to 8 keep their controller, and the body of an earlier walk, in every seat, and get no update there. A joiner has neither
until they stand up, so the two numbers would have come with their next walk (READING; no game has shown it). Theirs end
at T too. Who walks at T still has the save wait (`foot_at_T`).
Rows: JOIN_WALK has `state=`, `seat=` and `slots=`; JOIN_WALK_AGAIN, on every PC behind T+1, says whether player 1 has
a body again (`body=` alike on every PC).
NOT PLAYED when written.

## A guest who comes while player 1 flies in the spacesuit (27 Dec 2026)

MEASURED (late-rid-0296m9, joined 3,545): alike for 27 steps, then the host alone ran the cue `Air` of
`native_gate_pilot_respawn.xml` at 3,571 and took one shared number for it. The probe raises it every 30 steps while
some player is in a spacesuit (`gate.pilot_death_in_suit`). For players 2 to 8 the answer stands in `pdeath_slots`, which
travels with the join; for player 1 it is `pveh_in_suit`, which did not: a joiner sets it only at the window's own start.
The record m5 (version 5) carries it as `vehicle_suit`. READING: the same flag decides how player 1's death and their way
back into a ship are taken, so those would have parted too.
NOT PLAYED when written.

## In a ship's seat the walking body stays (27 Dec 2026)

The cure above ended player 1's walking body in every state. MEASURED in the three late joins of kit 0296m9 with player 1 in
a pilot seat (late-heat, late-field, late-dockseat): the session's X4 made it anew in T+1 and took two shared object
numbers; the joiner's took none, although both had a body behind T+1 (JOIN_WALK_AGAIN). They were out of step at once, and
this is the ordinary join. The joiner's X4 had made the body before T+1, while it loaded (INFERENCE from the numbers).
With player 1 on foot (two games) and in the suit (one) the numbers of T+1 were alike.

So the body, the posture and the floor stay while player 1 sits in a ship, as in every kit before 0296m9. X4 has them
sitting (`+0x2e0`) in the suit too: what tells the two apart is `pveh_in_suit`, which a joiner has from the record's
version 5. JOIN_WALK says `body=0 floor=0` for a seat.

## Somebody fell out before the guest came (28 Dec 2026)

MEASURED (third-gate-0296m20t2): player 2 of two fell out while his game loaded, a third player came in at 3,030. All 729,534
things of the world were alike behind the first common step, the digest was not: PSTOCK_1 had one event of player 2 at the
guest (`S2:1`) and none at the host, and the relay sent the guest away. Who fell out travels as a mask in every permit. A
client notes the tick of the first permit that names somebody and, one delay later, lets go of all their keys and stops
their ship. For a guest the first permit is that of T+1, so it stopped the ship of everybody who had ever fallen out in its
first step; here a ship at rest, a ship under way would have been stopped on one PC alone.
The record (version 6) carries the mask and the ticks; who falls out with the first permit itself keeps the guest's own.
A player who came late and left again was no such case: that slot is absent, not dropped (txr-gone-new joined).
C and Rust tests. NOT PLAYED when written.
