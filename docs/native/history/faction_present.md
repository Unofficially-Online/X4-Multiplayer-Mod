# Faction present: history

What was found, and why the code is the way it is. The module: `players/factions/faction_present.h`. Newest last.

## 19 Nov 2026: player 2's map showed player 1's property as its own

Two clients, a faction per player, each with a station of its own: player 2's map listed player 1's station and ships
under "Property Owned" and drew its own station as a foreign one. X4's menus and HUD ask for the faction named
"player" (193 places in the stock UI's Lua: `GetContainedStationsByOwner("player")`, `faction == "player"`, ...) and
for "is this the player's" (g_PlayerFaction), and both are player 1's faction on every client. The presentation scope
gives client k slot k's ship and player; this module gives it slot k's faction.

## X4's faction table (9.00)

X4 keeps its factions in one tree, ordered by the FNV hash of the faction's id. The faction object lies inside its node
and carries the hash and the id text itself:

| What | Layout |
|---|---|
| table | pointer at image + 0x6cf15f8; the tree's anchor at table + 0x10 (a node's first three words: its own address as the root's parent, the root at +8); the leftmost node at anchor + 0x20 |
| node | +0 parent, +8 left, +0x10 right, +0x18 colour, +0x20 key (the hash), +0x30 the faction |
| faction | +0 vtable, +8 the hash again, +0x10 the id (a string of 0x20 bytes; both ids here are short, held inside it) |

The lookup is inlined wherever a faction is named: GetNumAllFactionShips (0x198910) from 0x198977 on; the id is read at
+0x10 in 0xafe073. The hash (0x19894b): 0x811c9dc5 in a 64-bit word, times 0x1000193, xor the sign-extended byte. Read
from a running client: 148 factions, each key equal to the hash inside its faction ("player" 71c3ba713fbe3c2a,
"x4lan_player2" 9a39ab21d5e005a0).

## The exchange

For the length of a presentation scope of a slot whose faction is not the player faction, the two factions change
places: the two nodes exchange their place in the tree and their keys, the two factions their hash and id, and
g_PlayerFaction names the slot's. Inside the scope "player" finds the slot's faction, the slot's faction says its id is
"player", and player 1's faction is the one named x4lan_player<k>. At the scope's exit the same exchange again puts
every byte back, before any simulation code runs. The probe's own frame runs outside the scope (the presentation
pause), so every replayed call and every gate module sees the canonical names, the same on every client.

A world-changing call a menu makes inside the scope is captured, not run. Where it names its own faction it says
"player", which the families already send as the slot's own (ReserveBuildPlot, the faction family's tokens). Not
covered: a captured call that names player 1's faction by id from client k (a trade rule that lists it) would carry
the exchanged id.

Refused (nothing changes, counted): no faction for the slot, the player faction not named "player", a node the tree
does not find under its key. `changed` counts a scope at whose exit g_PlayerFaction was not the slot's any more;
`broken` an exit after which the tree did not find the player faction.

Other threads: the exchange is a few pointer writes on the frame thread, inside the UI's, the render's and the pick's
part of the frame. A faction lookup by id from another thread in that moment would be unsafe; none is known (ids are
named by scripts, the UI and the loader, all on the frame thread).

## Shared knowledge: "known to"

The map stays the session's one map. X4 keeps "known to" per faction: an object or a space holds the set of factions
that know it, and "is it known to the player" asks that set for g_PlayerFaction (IsKnownToPlayer 0x1b3290 -> virtual
+0x1798 -> 0x4b73b0(set, faction): a flag for all at +0x72, the owner, else a small list of factions). Only X4's player
faction ever discovers anything, so with the exchange alone player 2's map named every sector "Unknown Sector" and
every station but its own "Unknown Station".

0x4b73b0 has eleven callers: the three virtual "known to" functions (objects 0x6d3d50, spaces 0x7ed7c0, 0x554f00) and
eight direct ones, among them a space's name (Space::GetSpokenName 0x7edc60: the name, or "Unknown Sector"). With the
three virtual ones alone the sectors stayed unknown. So the entry of 0x4b73b0 goes through here: its first two
instructions on a trampoline (the short `jne` as a near one to 0x4b7411, its `mov al,1; ret`), X4's own code does the
test. Inside the scope a question about the slot's own faction is also asked about the simulation's player faction:
known when either knows it. The slot's own things are its own; the rest is what the session has discovered.

With sector owners (24 Dec 2026) only the owner's client works in a sector, so what a player's ship found there became
known on that client alone, and stood in that client's save alone. Now nothing in an owned sector becomes known by X4's
setters directly (slot 758: objects 0x6d3df0, spaces 0x7ed860, people 0x554fa0; the script action's slot 756 lets all
know): the owner tells it, and X4's setter does it on every client in the same step, where every mission script that
waits for event_object_known_to_player hears it (perf/sector_owner/known.rs). Read in X4's code, not played yet.

## Own property's information

"Is this piece of information unlocked for the player" (the export IsInfoUnlockedForPlayer and eleven more callers ->
0x643ef0(manager, kind, component)) compares the kind's threshold with the object's revealed share. A station keeps
that share as one number (+0xd68, virtual +0x1940 with -1), which X4 sets to 100 for the player faction's own. A station
of x4lan_player<k> has 0 there: its owner's own "Logical Station Overview" showed "???" in every node, and so it
showed on player 1's client. The entry of 0x643ef0 goes through here: an object whose owner is a player's own faction
(x4lan_player<k> by its id, or the slot's own while the exchange holds its id) is unlocked, for every kind, on every
client and in every part of the frame alike. The answer does not depend on whose client asks, so a script gets the
same everywhere. Players see each other's stations in full, as they do in coop.

## Builds of a player's own faction

X4's build processing asks what "the player" may build: the blueprints of X4's one player, for X4's player faction.
Any other faction is an NPC faction, which builds what its ware lists hold. In a test on 19 Nov player 2's "Confirm
module changes" ran on both clients, X4 made a valid build task, and the station had no planned module at the next
reading: the processor dropped the plan of a faction that is no player's.

The simulation's own call of "bring this container's builds up to a time" (0x4280e0, the entry the UI lazy module
already holds), for a container whose owner is slot k's own faction, runs with that faction as g_PlayerFaction and slot
k's library in X4's player (the research module's exchange). Both go back when it returns. The same on every client:
it depends on the container's owner alone.

## A player's own faction has people

X4 picks the character of a new person (a station's or a build storage's manager, a ship's crew, a hired hand) from
the definitions in libraries/characters.xml whose category lists the person's faction. The stock lists name
`faction.player` and never a faction of this session. That was the root cause of the dropped plan above (19 Nov, both
clients): at player 2's plot X4 logged "Failed to create 'manager' of 'buildstorage_gen_base_01_macro' as no character
definition was found with tags 'manager' or 'officer'", so the build storage had no manager, nothing ran its script
build.buildstorage, and the build task nobody processed was dropped.

The lookup 0x98c5c0(definitions, tags, ?, factions, flag, ?) (six callers: the control entity's creation 0x44e760
twice, MD's people, the crew generators) takes the faction list as a small vector (inline capacity 2: +0x10 capacity,
+0x18 size, the same layout as the "known to" set). Its entry goes through here: a list of one faction that is a
player's own (x4lan_player<k>, or the slot's own while the exchange holds its id) is asked as the simulation's player
faction, so a player's faction draws from exactly the player faction's people (the DLCs' too). The answer depends on
the faction alone, on every client and every thread.

## 1 Dec 2026: a player's own faction discovers where its player goes

In a manual test with own companies, player 2 went through a jump gate into a sector nobody had seen. Its HUD and map
said "Unknown Sector", the map had no own-ship icon there, and the autopilot did not take that sector as its start.

X4: a zone a player-owned object enters is made known to the player faction (Zone slot 129 0x83a4b0; Sector slot 129
0x785040 the same for a sector; 0x6df090 the object, its zone, sector and cluster at an owner or player ship change),
each asking 0x6defa0 "owned by g_PlayerFaction" and calling Object slot 758 SetKnown(g_PlayerFaction). In coop every
player's ship is the player faction's and that is enough (measured: players 2 and 3 flown by hand into the sector,
known at once, Zone and Sector slot 129 each set it). In a factions session player k's ship is x4lan_player<k>'s:
nothing became known to anybody, and the "known to either" rule had nothing to find.

Here, after X4's recompute of a view point's ship at each re-parent (view points, the same on every client), a ship
owned by a player's own faction other than X4's player faction has its zone, sector and cluster made known to that
faction by X4's own SetKnown (slot 758, as 0x6df090 does). That faction knows what X4's player faction would. Not
covered: a pool faction's NPC ships (their scripts' set_known names the player faction), the gates X4 reveals near X4's
own player only (Gate slot 703).

## 30 Dec 2026: a company's own ships are known to it

Own companies, a real Windows PC with pictures: the ship of player 2's agent stood on his page as "Unknown Ship",
player 1's by its name. Measured in a save: a scout player 2 bought at a yard, and his starting ship, were known to
"player" alone; the scout player 1 bought was known to both.

X4 makes an object known at its owner update (0x6df090: the object, its zone, sector and cluster), for g_PlayerFaction
alone. Company vision's call of the source test sits in that function, so the same rule for x4lan_player<k> runs there
(vision_apply.rs own_known; native_gate_company_known): the object and its spaces, by X4's own SetKnown. After a load
company vision counts its sources in the first step already, so older saves' ships should be known from there on (read,
not measured). What player 1's company knows stays visible to the others inside their scope, as before.

## The UI's player faction (18 Dec 2026)

Measured on player 2's own client in own companies (two games, in sync): its diplomacy screen showed its own relation
numbers and enemy flags but player 1's range words and colours ('Hostile (+25)' in red). X4's relation names and
statuses (GetUIRelationName, GetFactionData, the relation status of objects) replace a side that is X4's player
faction by the owner of the universe's player object (a cover's owner when covered); the exchange moves the tree and
g_PlayerFaction to the slot's faction, not that owner. Here (native_gate_faction_ui_owner, a default) the tail jump
of that function goes through the slots' near page to fpres_ui_owner: inside client k's scope on the UI thread the
true player faction answers as the slot's own; a cover's owner stays. Status: ui_owner= (ours) and owner= (answers)
in the FACTION_PRESENT row. Not covered: player 1's company is missing from player 2's diplomacy list (the list is
the player object's encyclopedia, which never lists its own faction).


## The relation colours (18 Dec 2026)

Measured on player 2's own client after the fix above (one game, in sync): Teladi read 'Ally (+25)' but its row stayed
red. The diplomacy list colours a row by X4's UI hostility test of the faction toward the player object (also the
relation status of objects on the map and the target monitor); that test reads the object's owner through its own
slots and the object's own relations, never the UI player faction. Its only callers are those UI functions. Here its
entry (same switch) goes through the slots' near page to fpres_hostile: inside client k's scope on the UI thread,
while the player object's true owner is the true player faction, the test runs with the slot's own faction in that
field and X4's owner back after (the scope's exchange holds the faction tree the same way); a cover's owner and every
other object stay. Status: ui_hostile= (ours) and hostile= (tests) in the FACTION_PRESENT row.

Measured (diplo-c, 5ab117e3d, own companies, in sync 28,841 ticks): the entry was ours (ui_hostile=1) but answered
nothing (hostile=0) and the row stayed red: X4 asks the test while it draws the rows (a colour is a function the
widgets call), outside client k's scope, where the universe's player is player 1's. The wrapper now opens the scope
for the call when none is open (pilot_present's local entry, as other modules' own calls do; hostile_scoped= counts
them) and also reads a cover that holds the true player faction as the slot's own.


## The target monitor's relation value (18 Dec 2026)

The owner's report: after a relation change the map and the relations screen showed the new value, the ship's target
monitor (a station of that faction selected) kept the old one. Reading: the monitor asks X4's relation answer of the
selected object on every update; its value, LED and boost read the owner of the universe's player object through its
slot directly (not the UI player faction) and the monitor asks outside client k's scope, so player 2+ saw the
station's relation to player 1's company, which its own company's change never moved. The answer's entry
(ui_player.relation_of_component; faction present's own near page, the slots' page has no room left) goes to
fpres_target: on the UI thread inside client k's scope (opened for the call), the player object's owner and cover
fields that hold the simulation's player faction hold the slot's own faction for the call (as fpres_hostile). Same
switch. Status: ui_target= (ours) and target= (answers asked with the slot's own) in the FACTION_PRESENT row.


## The player character's owner inside the scope (18 Dec 2026)

Both 0.27.2 entries (fpres_hostile, fpres_target) never answered live (hostile=0, target=0 in every row of the own
companies run): they looked for the player faction in the owner and cover fields of a ship or station, but the object
X4's UI reads is the universe's player character, whose owner and cover sit at the entity's own offsets
(X4_OFF_ENTITY_OWNER / X4_OFF_ENTITY_COVER). The scope swapped g_PlayerFaction and the faction tree but never that
owner, and the relation word, value, LED and boost, the hostility flag of the diplomacy row's colour and the target
system's colour read it directly. Now fpres_enter, after the exchange, puts the slot's own faction in the character's
owner and cover fields that hold the simulation's player faction (a moved mask) for the whole scope; fpres_leave
first puts back the moved fields that still hold the slot's own (one X4 changed meanwhile stays X4's and is counted).
The two entries keep one job: opening the scope for calls made outside it; they count the calls answered with a moved
owner. Those fields are simulation state: fpres_tick, at every step's start (C step.h, Rust steps_run), counts and
puts back a moved field found there (tick_moved= must stay 0). Status: left= moves= restored= kept= tick_moved=.
Slot 1 and coop: nothing moves (fpres_enter returns before).


## A player who joins a running session sees what the others know (26 Dec 2026, X4MP_JOIN_VISION)

Read in half-0295n-latejoin (player 2 joins at 3,195, apart at 10,800): a trader of the players' company found one seller
more on one PC (`tradesknownto`). The company's remembered offers (`known=` of the COMPANY_ACCOUNTS rows) had been apart from
step 3,471 on. The entries, worked back out of the sums, were things that had left the radar's sight, remembered on one PC
alone, now on the one, now on the other. In 66 games whose players began together that sum was alike to the last step.

The two tables of company vision are in the process and in no save. X4 asks our source test at an owner update, and for what
a save brings in it does that by the event UpdateGravidarAccess, which every radar posts when it is made. A PC that joins
throws the events of its own load away for the session's. Rows of that game at the join: sources 64 and 24 on the host, 4 and 2
on the joining PC; things seen 1,497 and 562 against 35 and 0. They stayed that far apart. A thing that enters X4's live view
is then credited to the company whose radar saw it on the one PC, on the other to whoever has a known source in that sector,
or to nobody; "known to" differs, and a container that leaves the live view is remembered only if the player knows it.

Now, right behind the save's step, every PC that plays empties both tables and fills them from X4's radars (`vision_even`),
and the joining PC does the same at its admission. Nothing more has to be carried: the join hands over each radar with its
contacts (GRAV), and the owners are in the save. What the tables alone knew is forgotten on all PCs alike: that a thing was
seen in the last three seconds and is not now, and which finds were made long ago. The next step makes everything known
once more that a company's radars see; X4 adds a faction to the set only when it is not there.

The row JOIN_VISION stands behind the save's step on every PC: `state` is to be 1, the rest alike on all PCs, and from then
on `sources`, `seen` and `credited` of the COMPANY_VISION rows are alike, too.

## The same once more behind the first step (27 Dec 2026)

Seven late joins into a busy save, all with JOIN_VISION alike on both PCs: the joining PC's first COMPANY_VISION row says
sources 57,24 or 58,24, the others' 55,22, and it stays so. The rows begin with the step after the save's, so the joining
PC noted those few in that one step, by an owner update, and no other PC did. Their radars are not active, or the emptying
would have found them on every PC. A source without a radar counts all the same: what comes into sight in its sector is
credited to its company. The remembered offers (`known=`) parted 47 to 482 steps later, in a seventh game at once, and in
one game a trader chose differently at 10,240 and the round ended at 10,533.

Which of X4's calls it is was not found: `make_spaces_known` runs at a change of owner and when a player's parent changes.
So the cure does not ask. From the emptying behind the save's step on no owner update notes a source, on no PC, through
the next step; behind that one both tables are emptied and filled from X4's radars once more. X4's own answer to the owner
update is as ever. If the second time does not come, the hold ends with that step by itself.

The row JOIN_VISION stands twice now on every PC. In the second `held` is how many sources that PC did not note in the step
between and `first` the key of the first. What changed its owner in that step counts on every PC; what is more on the
joining one is what X4 asked after there alone.

## Seen is what the own radars reach, not what lies in the own sector (28 Dec 2026)

A player of 0.29.5.4 with a company of his own saw things near a war that he should not see. The live-view test
(`fpres_live`) had two answers for a thing that is not the company's: "a radar of ours reported it in the last three
seconds", and, for all the rest, "X4's shared answer says live and something of ours is in the same sector". X4's shared
answer is every company's: so one satellite, or one ship, anywhere in a sector showed there all that the other company's
ships saw, two hundred kilometres away or not. It had nothing to do with being allied.

The second answer was put in on 19 December, when only one of the two paths of the radar's update kept what it had seen.
Both keep it since then. X4 makes a thing live in one place only, when a radar with a range reaches it at the scan of the
sector (`0x10b4100`), and the same pass enters it in that radar's list of contacts, from which our stamps come. A thing
without a radar unit of its own has no range (`AI::GravidarUnit`, slot 5) and makes nothing live. So the stamps say all
that X4 would say to a player alone, and nothing else is asked now.

Two things X4 shows without a radar's list, for a radar never lists itself: a thing whose radar X4 lends to the player
(diplomacy's access request), seen while the company is its source, and the ship the player is in, whoever owns it. What
that ship's radar reaches is not shown to a player of another company aboard: a source has one company here.

What stands beside them: a thing that is part of another (a module, a ship in a dock) is seen with it, when X4 says live;
what is no part of a sector (a sector, a cluster) keeps the old rule, and so does everything once the table of seen things
was full, because then a missing stamp says nothing (`full`; the list of what is still to be made known has a counter of
its own, `known_full`, and changes nothing here). `view_other` in the COMPANY_VISION row counts how often X4 said live
and the company had not seen it. Presentation only: outside a player's picture X4's shared answer stays, and what becomes
known to a company (`fpres_credit`) is as before.

## A station on a player's map has its name (1 Jan 2027, X4MP_VISION_PICTURES)

A player on a server, each player with a company of their own, saw many stations as "Unknown Station" on the map. X4 draws a
station and names it by two questions (READ). Drawn (`0x6d5890`, slot 799): it has a snapshot (slot 1001, `0x7eb410`, for
stations alone), or it is in live view (`0x6d5900`, our `fpres_live`). Named (`0x6d4050`): the faction in g_PlayerFaction knows
it (`0x4b73b0`). To a player alone the two agree: a station becomes known as it comes into sight and gets its snapshot as it
leaves it. With a company each they do not. X4 keeps one snapshot of a station for everybody, made as it leaves the sight of
any company's radar, and only the company whose radar it was knows the station. So each trip of one company put stations
without a name on the maps of the others.

MEASURED in a save of that server: of 1,580 stations 213 had a snapshot, and player 2's company knew 186 of these. 21 of the
other 27 were known to another company, 6 to nobody. No name was lost: of the 1,525 stations in two saves six hours apart,
none was forgotten by a company that had known it.

Now `fpres_pictured` stands in X4's table for stations at slot 1001. In a player's own picture, with the player's company in
g_PlayerFaction on that thread, a snapshot counts only when that company knows the station: the very question its name asks.
What only others have found is not drawn until the own ships or satellites reach it, as X4 has it for a player alone; then it
has its name. It uses the frame `fpres_live` uses (`view_company`). It writes nothing: no knowledge, no snapshot, no shared
number. X4's own work asks the same slot and gets X4's answer, so nothing has to arrive in the same step.

`X4MP_VISION_PICTURES=0` counts and holds nothing back: the counter-proof on the same build. In the row COMPANY_VISION
`view_pictures` is 1 (on), 3 (counts alone) or 2 (something else stood in X4's table: X4's answers, and the session goes on);
`view_unnamed` counts the snapshots of stations the looking company does not know; above 0, this acted. Each PC's own.
`credited_nobody` counts things that came into live view while no company's radar had them: a find nobody was told of.

Not covered. X4's map and its scripts also ask slot 753, whether ANYBODY knows a thing ("isknown" in Lua): a sector that only
another company knows is still drawn, as "Unknown Sector". A station the own radar reaches in a sector another PC works out is
drawn at once and named when that PC's record comes. Not played yet. A test must not ask "isknown" for this, but
C.IsKnownToPlayer, as `mapvis_sec` does (`shown=`, `unnamed=`).
