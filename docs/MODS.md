# Other mods in a multiplayer game

The host picks the mods of a game; every player runs exactly those, the same files; a player without them is told which
mod is missing and where to get it, before X4 starts. With no mod picked, nothing changes.

## What counts as a mod
Any extension that is not an official DLC and not our own (`x4_lan_lab`, `x4online_menu`):

- a folder in X4's `extensions\`: a download from a mod site unpacked there, or a Steam Workshop item.

X4 installs Workshop items ITSELF, not Steam (seen in the game's code and on a player's PC, 11 Dec 2026): at every start
without `-noworkshopsync` X4 shows its Workshop sync, lists the account's subscribed items, downloads each new item (and
each one whose Steam update time differs from the `lastupdate` in its `content.xml`) through Steam's old
remote-storage call into `extensions\ws_<item>\`, writes `id="ws_<item>"` and `lastupdate` into its `content.xml` and
renames the folder after the item's file (After the Fall: `extensions\after_the_fall`). Steam itself keeps nothing for
X4 (`steamapps\workshop\content\392160` stays empty; it is read all the same, after X4's folder). So an installed
Workshop mod is a folder of X4's `extensions\` whose `content.xml` id is `ws_<item>`; X4's own copy (with `lastupdate`)
wins over a hand copy of the same item.

A folder `ws_<item>` that holds only a `content.xml` with an `error` attribute is X4's stub, not a mod: error 6 = a
dependency of another installed mod that is not subscribed (other codes: X4 could not install the item at its last
start); a joiner's line says so for the game's mods.

A mod keeps its folder name in a game's views: a mod's Lua and XML may name their own folder in paths
(`extensions\<folder>\...`), so a view never renames one. X4 takes a Workshop item's folder name from the item's own file
(`extensions/<folder>_v<version>...`, set by its author), so every PC with X4's copy has the same name; the game's list
carries the host's name. Any copy of a Workshop item is the same mod (matched by the item, then version and content
hash): a joiner's copy under another folder name (a hand copy) is linked under the HOST's name. A host's hand copy under
another name than X4's makes that name the game's (a mod that names its folder in paths then breaks for everyone, as it
does in single-player). A host's choice kept from before as `ws_<item>` still picks the item. A copy of X4 outside Steam (GOG) has no Workshop: mods are copied by hand into X4's
`extensions\`.

## The game's mod list
Each mod: its view folder name, `content.xml` id, name, version, Workshop item (if any) and a content hash: SHA-256 over
the sorted relative paths (in lower case), sizes and SHA-256 of every file of the mod's folder except `content.xml` (its id
differs between Steam's download and X4's copy of the same item; its version is compared by itself). Loose text files
(`.xml`, `.lua`, `.txt`, ...) count with LF line ends, so a copy that went through a tool writing CRLF is the same mod;
catalogs and other data count as they are. The same files give the same hash on every PC, in any folder order. File hashes are cached in
`.local\x4ls\mod-hashes.json`. The list is part of the game's recipe (`play-recipe.json`, key `mods`), so the session
files a joiner downloads carry it, and saved games keep it in their sidecar.

## Host
The Host form lists the mods that are On (`Mod: <name> (version v)`, On / Off) and an **Add a mod ...** button that opens
every mod installed for this PC's X4 (at most 20 rows at a time; **Find a mod** filters by a part of the name, on Enter;
**Done** closes the list). Each change is one request (`MOD|<folder>|on` or `off`: short, whatever the number of mods
On; `MODS|<folder>,...` still sets the whole list). The choice is kept in `launcher-settings.json` (`host_mods`) for the
next games. Hosting makes them the game's mods: every game view links
them, the profile enables them, our extension loads after them (optional dependencies, so our patches apply on
top of a mod's patches of the same files), the start list reads their game starts, and the session is made with them
(kept apart from sessions without mods).

A mod is listed when its folder name is one Silver's Multiplayer Mod can link safely (letters, digits, `_`, `.`, `-`, space); its id
and name may hold any character (written escaped, as UTF-8).

A mod that needs another one (`<dependency id="...">` without `optional="true"` in its `content.xml`) brings it along: a
click on it turns on what it needs too, at any depth, and turning a mod off turns off those that need it. The form says so
in a line under the mods. X4 does not load a mod whose dependency is missing, off or older than the version it names, so
such a mod stays off and the line says what this PC lacks, a DLC included. A dependency that is only optional is named.
Two picked mods that replace the same file of X4 (their `subst_NN` catalogs, a whole menu file for example) are named as
well: X4 takes the file of the mod it loads last, so only one of them works.

### A mod's own options

What a mod keeps on the PC (a `savedvariable` of storage `userdata` in its `ui.xml`, which X4 writes into the profile's
`uidata.xml`) is different on every PC. In a session the tables a mod hands to its scripts are the game's, one set for
everybody: the save's, or in a new game the host's (`native_gate_mod_options`; the launcher gives the gate their names,
read from the active mods' `ui.xml`, as `native_gate_mod_saved`). Tables only a menu reads stay each player's own.

No player loses their own options by that (`modoptions.py`). The launcher keeps them in the multiplayer profile
(`x4online_mod_options.json`), takes new values only from a game that began new on this PC, and puts them back before X4
starts again. The first time a mod is used in multiplayer, its options come from the player's single-player profile, which
is only read.

### Settings a mod writes at the start of a game

Some mods keep their settings on the player's person: a script that hears the start of a game or a load writes them there if
they are not there yet. X4 has one player, so only player 1's person got them, and what the mod looked up for player 2 was
missing for the whole game, behind a Resync too. Now each other player gets the ones he lacks from player 1's person, five
seconds after his own person stands in the world, once, at the same step on every PC (`modfirsts.py`, log row `MOD_FIRSTS`).
A ship or station a mod notes there stays player 1's. The names are read from the active mods' own scripts, no mod is named
in ours.

A mod whose scripts no PC of the game can read (the same file on each) gives nothing to these lists, and the game starts:
one row in the log names the mod, the file and why. When the PCs differ there, the join stops and says which mod it is and
whose PC cannot read it (`mods.unread_apart`).

### Whose event a mod hears

A mod is written for one player: its background scripts (`md/*.xml`) listen to every ship and then ask whether it is the
player's. With a company each, an event about a ship or station of player 2's company reaches such a script as player 2:
"the player's" is that company, a payment is taken from its money, a message appears on that player's screen
(`native_gate_mod_events`; the launcher gives the gate the scripts' names, read from the active mods' files, as
`native_gate_mod_scripts`). With one company for everybody nothing is different, except that what a player clicks in a
mod's menu stays that player's to its end: the page a script opens behind a click opens on that player's screen alone, also
two seconds later. Player 1's PC says with each word whether it is the player's own or the game's (an answer everybody
needs, a clock); the word carries that until X4 hands it to the scripts.

### If you write a mod: no order before the game runs

X4's interface and its Lua run already while a save still loads, and after the load every PC waits until all the others have
loaded too. That can take a minute and more, and the game time stands still. An order, a build, a trade or a payment that a
mod's script gives in that time is done on the one PC that gave it, and the players' worlds part at the first steps (seen in
test games with a script that ordered a ship at a wharf while the save still loaded). So an order of a menu or a script in
that wait is refused on the PC that gave it, with X4's own sound for it.

So a script must not count seconds from the moment it was loaded. It should wait until the game time has moved on:
`GetCurrentGameTime()` rises. The load itself moves the clock a few times, so wait for some twenty changes before the first order.
What only shows something (a menu, a text, a sound) may come at any time.

### Known problems of a mod
Some mods are known to put a multiplayer game out of sync, or to work in it only in part. The Host form writes one line under
such a mod, On or Off ("Known problem in multiplayer: ..." or "Works in multiplayer with a limit: ..."), and while the game
waits for its Start the lobby names it to the host and to every player (three lines at most). The choice stays the host's:
nothing is turned off, no start or join is stopped. A mod without a line is one of which nothing is known; it does not mean
that the mod was tested.

The list is `src/lockstep/launcher/known_mods.json`, read by `knownmods.py` (the entry's words are described there). Only what
a finished game or a report with both players' logs has shown goes in. The line goes away by itself with the first version of
the mod that we have played without the problem (`fixed`), or with the first version of Silver's Multiplayer Mod that copes with the mod (`from`); a
version newer than the one that showed it is said to be newer and not tried. Each PC reads its own list. It is text only and no
part of a session, so players with different lists play the same game. The launcher's log says once a game which of its mods are
listed.

The list comes with Silver's Multiplayer Mod. When the launcher starts it also looks, at most once a day, whether our release page on GitHub has
a newer one (`knownmodsnews.py`): the file `known_mods.json` of the release entry `mods-list`. Without an answer the newest list
that is here counts. A list with a lower number never takes the place of a newer one, one that is malformed or dated in the
future is not used, and the environment variable `X4MP_UPDATE_CHECK=0` turns the question off together with the one for a new
version. `python tools/mods_list.py FILE` checks a list before it goes there.

If you make a mod and have changed it, or think that an entry is wrong, open an issue at
https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/issues with the mod's Workshop number, its version and what was
changed. We play that version before the line goes.

## Joiner
After the session files arrive and before X4 starts, the launcher compares the game's list with this PC's mods:

- the same mod, version and content hash: the game runs with this PC's copies, every other mod of this PC stays off;
- missing, another version or other files: the join stops with one line per mod, e.g. "This game uses the mod After the
  Fall (version 315), which this PC does not have: get it from Steam Workshop item 3306781107, then join again." With
  another version the line says whose copy is the older one: this PC's (update it here, then join again) or the HOST's
  (the host updates it and opens the game again; nothing is to be done on this PC, so no button for that mod).

### Accept and join
A joiner whose mods do not fit reads the host's list and presses once (`netjoin.mods_accepted`). The join does not end for
it: it waits with its place kept, Steam subscribes, X4 fetches, and the join goes on by itself from the look-up, for the host
may have changed the list or started meanwhile (the lobby server gives the same launcher its place back). Nothing missing: no
question. The page's state has it as `mods_ask`, only while the join waits or fetches, or with the error of a list that no press
brings:

- `rows`: each mod's `name`, `version`, `have` (this PC's version, '' without one), `item` (its Workshop number, '' without one)
  and `state`: `on` (here, gets turned on), `get` (missing, comes from the Workshop), `update` (this PC's copy is the older one
  or has other files), `host` (the host's copy is the older one: the host's turn), `hand` (not in the Workshop, or this X4 is not
  Steam's);
- `accept`: the button is there. False as soon as one row is `host` or `hand`: a press could not do it, and the join ends with the
  lines below;
- of each row also `source` (`workshop` or `host`), `program` (marked `!`: it has program code and is on no list of ours) and
  `comes` (it comes by itself behind the yes);
- `text`: what the press does; `warn`: the one sentence of warning, there when a row is marked; `busy`: pressed, no button any
  more; `key`: this list's short name.

One yes is for the whole list. What counts as program code is looked up on the player's own PC (`modyes.program_in`), never taken
from the host, and whatever the look does not know or cannot read to its end counts: Lua, libraries, `ui/` and every `ui.xml`, packed
files and shaders, a picture that is none, a script that writes a file or calls Lua, a catalogue with a line it cannot read.
Into a mod that X4 has still to fetch nobody can look before, so it is marked, unless these very files are on our list (`checked` in
`known_mods.json`, empty so far). The log names every mod that came with the yes (`MOD_YES`: item or folder, version, sum,
source, program, name), and `mod-yes.json` in `.local/x4ls` keeps them: when X4's sync brings an update of such a mod, and it has
program code, the list is asked about again. A mod the player put there himself is not asked about.

The press is `GETMODS|<key>`: one for any other list is thrown away, and so is one that still lies there when a question begins (the
second of a double click). `MODPAGE|<item>` shows one of the list's items in Steam, for the names are the host's word; `CANCEL` leaves
at every moment. The press counts for the list that was shown: when the host has another one by then, or behind the fetch,
that one is shown and asked for. Nobody waits longer for this player than for any other who is not ready. The host reads it beside
the name: the step `lookup` with the reason `mods?` (reads the list) or `mods` (they are fetched); every lobby server passes
it on, and an older host reads "Joining".

### When the join ends for a mod
Behind the yes, for the Workshop mods among them:

1. A short child process loads the player's own `steam_api64.dll` from the X4 folder, starts the Steam API as X4 (app
   392160) and subscribes to each listed item ("Steam: subscribing you to ..."). Steam's answer to the call itself
   counts (its EResult, in the launcher's log for each item); its mark for "subscribed" (GetItemState) does not, for X4's
   items do not get one. Without an answer within 15 seconds it goes on: X4's own start shows it. Nothing is ever
   unsubscribed; no download is asked of Steam (X4 does that). Under Proton the kit's own Windows Python runs the child.
2. X4 fetches them: the page's X4 closes, and the launcher starts the player's own X4 from its folder, in the player's own
   profile (its Workshop sync runs), and watches X4's `extensions\` until that X4 stands in its start menu (its sync is
   over then; it writes the log `x4online-mods.log` for that; 20 minutes at most).
   - Our icon and Steam's Play: the page says for 8 seconds what will happen (Cancel keeps X4). In its start menu
     the own X4 is closed again, and our X4 comes back on the Multiplayer page. An own X4 that never reaches its
     start menu stays open (on Linux the page's X4 waits until it ends). With the player's own X4 open already nothing is
     fetched: the page asks to close it first, for two X4s would fetch into one folder.
   - Our helper (the page of a Steam-started X4): X4 quits after its notice, and the own X4 stays open; the page
     goes on there.
   With every item there the join goes on from the look-up.

What Steam refuses, or X4's sync does not bring, is one line with the mod's name and the reason, and a button **Open its
Workshop page** (in Steam): press Subscribe there, then **Try again**: the list is asked about once more. A version or file mismatch of
a Workshop mod stands in the same list, for X4's sync updates an item at its start; a copy of X4 outside Steam can fetch none.

## The mod's own starts
A game mod's own game starts (After the Fall's three: a carrier or a scrapper with a fleet, crews, stations, known space)
are in the Host form's Start list while their mod is On, after the base game's, and every player may take them. Player 1
(the host) gets its start exactly as X4 makes it in single player: the session's save is made by X4's own new game with
that start (the capture), so its fleets, stations and crews are X4's and every player loads them.

The other players' start is chosen on the Host form's **Other players** row. It lists the base game's starts and every
start of the game's mods that a player can be given a copy of; the default is a start placed in the host start's own
sector or known space, else Discover (whose sector the mod's galaxy may give to the Xenon). With a start of the base game
as the host's, the row is there too when a mod has such a start (default: the host's own start, as before). A player who
takes a mod's start gets **its own copy** of it, made in the same capture, so it is in the save every PC loads:

- its ship with the start's loadout (also the editor's grouped shields and turrets, drones and crew settings) and its crew
  (the start's people with their fill), at the start's place;
- its money, inventory, blueprints, relations (own companies: that player's company's; coop: the one shared company's, as any
  player's start sets them) and the sectors of its known space;
- the start's stations (each by its construction plan, built and working, at the start's position) and its further ships
  (each with its own loadout, crew and an NPC pilot, followers under their commander as the start sets them), owned by
  the shared company in coop and by the player's own company with own companies.

Two players of one start never build into each other: the n-th copy of a start (the host's own is copy 0) has its ship
300 m along x from the one before and its stations and placed ships n x 20 km along x; ships without a position of their
own are placed near their player's ship. The parts of a start that are not copied are named in the start's tooltip on
the page before the game ("Not copied (the host's alone): ..."): the objects it shows on the map, its story states, its
settings of other factions. A station made from the player headquarters' macro is a station of its copy's company, not
X4's headquarters (research stays where X4 put it: the host's). `--omit K=copies` (session tools) gives slot K the start's
ship and kit without the copies.

A mod's start whose copy cannot be read (an entry of a form this reader does not know, a station without a construction
plan or position) stays the host's and is listed greyed on the Other players row with the reason.

**One start per player.** Under the Other players row the Host form has a **Player k** row for every slot 2..players:
"As the other players" (the default), "Same as the host" (a copy of the host's start when it is a mod's), or any start of
the Other players list. So one game can have the host in a mod's start A, player 2 in its start B and player 3 in its start
C, each with its own copy (HOST's `slots=<k>:<start|host>,...`; the launcher checks every start against the list and
names a refused one). A **joiner** can also pick its own on its page ("Your custom start" lists the game's starts beside its
own editor starts): the pick goes with its ready as its custom start card does (nothing new through the lobby server), the
host checks it against the same list at its Start and makes the game again with it; a pick comes before the host's row
for that slot. A pick changed after the host began preparing the game is not taken: the joiner's page says which start it
plays. The kept session's key holds every slot's start.

A start in a galaxy of its own (a total conversion's, as SW Interworlds' starts: their location names the mod's galaxy
macro) is hosted too: the session's galaxy follows the host's start. The other players then take a start of that same
galaxy (its ship, place and kit: the host's own start when it fits, else another of that galaxy; the **Other players**
row lists only those, every other start greyed with "Another galaxy than the host's"). A galaxy whose starts all need
parts a copy cannot take (a zone whose name does not name its sector) is greyed with that reason. The default galaxy
behaves as before.

What does not work: the copies for a new player of a continued game (it gets the start's ship and kit; its stations and
further ships are made only with the session's capture); a mod start that begins docked or on foot as the host's own (the
hosted capture takes those for no start yet); a copy
for a player of a start in a galaxy of its own (there the other players take that galaxy's starts as before).

The starts are found, not listed by hand: the launcher reads the game's data as the game's mods make it, the way X4
does (`gamedata.py`: the base game's and each DLC's catalogs, every mod's catalogs and its loose files over them, the
mods in X4's load order: a mod after the mods it depends on, else by folder name; each extension's language file
merged for the names), applies every diff to `libraries/gamestarts.xml` (`native_gate_gamestarts.Catalog`), and names
each start by its own text. So any mod's starts appear, also of mods nobody tested, and no line of code names a mod.
A mod's diff operation that does not apply is skipped as X4 skips it (the rest of the mod still counts); the base game's
and the DLCs' data stay strict. Every start of X4's own New Game menu is in the Start list: the ones a hosted game
cannot give yet are greyed, the reason in their tooltip (a tutorial, a cutscene start, a docked or on-foot start, a
mod start whose definition this reader cannot read). The developers' test starts X4 keeps out of its menu stay out.

## No mod picked
A game without mods is made exactly as before the mods feature: `tests/test_launcher_mods_none.py` runs
`tools/dev/mods_none_probe.py` on this tree and on the files of the commit the feature was made on (`X4MP_MODS_BASE`,
default b1c63e34b, the release base the mods were taken onto) and compares, byte for byte, our extension's `content.xml`, a game view's links, the profile's
extensions, the catalogs the start list reads, the start list, the session keys and the new-session command, with a mod
installed but not picked; the recipe's code only adds its `mods` key when there are mods.

## Continue, Resync, Hotjoin
A continued game uses the mods its save's sidecar names (compared like a join), else the extensions its save names.

### Adding mods to a saved game
The Continue form names the mods of the chosen save (they stay on, there is no button on them) and offers this PC's others
under "Add a mod to this save ...", with the Host form's rules: what a mod needs comes with it, a pack the save was made
without counts as missing, a known problem is said. The page asks `SAVEMODS|<save id>`, a press is
`SAVEMOD|<save id>|<folder>|on|off`, the answer is the state's `save_mods` (`{save, own, added, own_line, new_line, note}`),
and the ticks are kept for that one save. `CONTINUE|...|mods=1` says that the ticked ones count; a CONTINUE without it goes
on with the save's own, as ever. (`x4ls host --continue ID --add-mod FOLDER` does the same.)

The recipe of the game that goes on names the save's mods first, in their order, and the new ones behind them. So its joiners
are asked for the new ones by name, its session is kept apart from one without them, and its own saves name the longer list:
a Resync and the next Continue need no tick. A /restart to a save from before a mod was added goes on with the mods the game
runs (the restart round's `mods`). The save it began from and its sidecar are not written to. The order in the record is not
the order X4 loads them in: that is X4's own (a mod after those it depends on, else by folder name) and the same on every PC.
`X4LS_ADD_MODS=0` turns all of it off. The launcher's row: `mods added to this save: <n>: <folder version hash>, ...`.

Players who join or rejoin go through the joiner's check again. An X4 waiting on the Multiplayer page that started with
other mods starts again for the game (X4 reads its extensions only at its start).

## Not done yet
Sending mod files from the host to joiners; a check that a Steam-started X4's sync brings an item when Steam's
"Steam client is required" refuses a directly started X4; the game list showing a game's mods before joining; the start list reading a
mod's patches of DLC scripts; a link field for non-Workshop mods on the page.
