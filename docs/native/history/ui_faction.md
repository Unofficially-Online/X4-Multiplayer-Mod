# UI faction: history

What was found, and why the code is the way it is. The modules: `players/factions/ui_faction.h` and its Lua surface
`players/factions/ui_faction/ui_faction_lua.h`; the Lua half is `X4LAN_UI_FACTION` in tools/dev/native_gate_ui_replay_core.lua. Newest last.

## 1 Nov 2026: the faction family of the UI replay

The player faction's settings for every slot, in coop and in factions mode. It is a family of the UI replay (bit
32768 of `native_gate_ui_replay`; on by default since the session defaults turn on every family whose prerequisites
hold). It claims hooks of the UI guard and stops with the replay's stop reason, 164.

- Claims: the UI guard hooks every inventoried entry. This family claims its FFI entries by name (the faction group,
  the per-controllable rules and responses of the fleet group, the trade rules, supply overrides and module pause of
  the trade group; later the commander, wing-group and fleet-name entries and "Mark as hostile"). In a local phase the
  call becomes one record of this client's slot, the menu gets a predicted answer, and X4's function does not run
  here. Everything else (MD, AI, the probe's own frame, an apply) passes as the guard lets it. New claims go at the end
  of the table: a claim's index goes over the wire.
- Records: one claimed call is one record (claim, token, arguments by spec), sent as parts (op 0x5a, all or none)
  through the replay's queue. Every client reassembles it per slot and runs it at capture tick + delay in the probe's
  frame, in slot order and call order, through the entry (the guard passes an apply, the trampoline runs X4's).
- Arguments arrive by a spec of one letter per C argument. A struct the stock prototype takes by value arrives by
  pointer (Win64: larger than 8 bytes). The stock struct layouts (menu_playerinfo.lua, helper.lua,
  menu_station_overview.lua ffi.cdef) are checked by static asserts here and by `ffi.offsetof` in the Lua half.

## Rule IDs (9.00)

Blacklists, fight rules and trade rules live in three world managers (globals 0x6cf1850, 0x6cf1878, 0x6cf17d8). A
create takes ++counter (the manager's first dword) as the new ID, and the rule's owner is g_PlayerFaction at the call
(blacklist create 0x371370, CreateFightRule around 0x179285, trade rule create 0x807760). The same creates in the same
order give the same IDs on every client.

Manager layout (from the listers 0x371280 and 0x807670 and the lookups of RemoveBlacklist 0x1b62e0, RemoveFightRule,
RemoveTradeRule): +0 the ID counter, +0x10 the tree's header (+0x18 root, +0x30 leftmost, +0x38 count). A node: +0
parent, +8 left, +0x10 right, +0x20 the ID, +0x28 the rule. A rule: +0 its owner faction.

The capturing menu reads the ID at once (menu_playerinfo.lua: the defaults right behind the create; the edited rule
keeps it). So it gets a token (0x7f000000 | slot << 16 | sequence), and every client keeps token -> X4's ID when the
create runs. Any later record of that slot naming the token (the defaults in the same click, an update, a removal, a
controllable's rule) runs with the real ID. A token nobody created is skipped (token); one whose create answered 0 too
(depends). The same everywhere.

## Faction scope and authority

- Coop: every slot is `player`; the shared player faction's settings change for everyone.
- Factions mode: each slot's records run in its faction scope (the trade family's scope: g_PlayerFaction = the owner of
  the slot's ship for the call). So what X4 does "for the player" (the rule's owner, the faction's defaults and name)
  is x4lan_player<k>'s. A faction ID argument "player" (and "player" in a rule's faction list) becomes the slot's
  faction ID; another faction's ID is refused (not_owner).
- A rule named by ID must be the slot faction's (else not_owner; a rule that is gone: gone). A component subject
  (controllable, container, module) is checked by the Lua half: the slot faction's, no other slot's ship. "Mark as
  hostile" is the exception: its subject is another faction's object, so the Lua half lets anybody's through.

## Player entity settings

Seven settings live on the player entity (+0x8a6a8..+0x8a720: ships wait, taxi waits, global loadout level, trade
loop cargo reservation, illegal wares; logo, paint and clothing theme through the entity). The setters (0x1f0e70,
0x1b9980, 0x1dcf40, 0x1b99b0) write `[[g_Universe 0x3d198f8] + 0x230] + offset`. The canonical apply changes X4's own
player, the one the simulation reads. Coop: every slot. Factions mode: only a slot whose faction is the player faction
(slot 1); others are refused at capture and skipped at the apply (player_entity), unless the player settings per slot
module holds slot k's own values. Then slot k's record runs with X4's player holding slot k's values (its cover = slot
k's faction, for the logo), the result goes back into slot k's table, and the view shows them.

## The faction view

In factions mode, on this client's own menus only, g_PlayerFaction is this client's slot faction for the length of a
stock menu function the Lua half wraps (the player information menu, Helper's rule lists). The stock queries (the rule
lists and their defaults, the faction's name, its money) then answer the slot's own faction. Only on the UI thread in a
local phase, never during an apply or a trade scope; a pass never finds it open.

## Receipt

`UIFAC_1:<each manager's counter and size>;<each slot faction's rule counts>;<the player entity's settings>;<hash over
every record run or skipped>` joins the pilot receipt, so a rule or setting that took on one client only is a digest
mismatch at that tick. 'x' is a slot without a faction, '?' a manager that cannot be read, 'w-' no player.

## Fail closed

A claim the guard table does not hold or another family holds, a pin that differs (the managers' code, the entity
setters, the trade family's scope pins), a malformed record, references that differ, a fault in a replayed call.

## X4's readers know a rule by our number too (27 Dec)

READING; md-0296m2-gt-fleet is to show it red. A rule made in the session (a blacklist, a fight rule, a trade rule) answers its
page with a number of ours, because X4's is known only when the create has run on every PC. Our own calls and the words to the
scripts know that number; X4's readers did not. A page that keeps the number of the list it made (a mod's list of sectors made
anew from its settings page) asked X4 for it, heard that there is no such list, and made another one at every change until the
next load. X4's six readers of a rule by its number are entries of the UI guard now, in a group of their own (`reads`) that
refuses nothing; the faction family claims them and, for a number of ours whose rule has been made, asks X4's function for
X4's own (`reads_resolve.rs`, C `uifac_read_decide`). Counter: `reads=` in UI_FACTION_STATUS.
Limits: until the create has run X4 still says there is no such rule; what the readers write back into the page's record is X4's
own number. The native Linux build has no such entries yet and stays as it was.

## A mod keeps one list for all companies (27 Dec)

MEASURED (md-0296m6-gt-fleet-own, a company each): a mod's list of forbidden sectors never reached player 2's ships. A mod
knows one player, so it keeps one list and its number, player 1's company's; the word 'this ship gets the list' is
nobody's, so player 1's PC said it, and for player 2's ship it was refused (not_owner), as was every change player 2 made on
the mod's page. Two things, neither by a mod's name:
- a record may name another player's company's rule to give it to a ship of one's own, or to bring it up to date. X4 asks for
  the list's number alone when a ship follows it (0x1ff590). A change runs in the scope of the list's owner: X4 builds what
  the list lets through anew and asks whether the owner is the player's faction (0x370740). Removing it and making it one's
  company's default stay refused. X4's own pages offer a company its own rules alone (the view), so nothing changes there;
- in a script's word that is nobody's (`gate.ui_replay_mute`'s third argument), a claimed call whose subject is this
  player's company's goes out from this player's PC, though the host's gives the answer. The host's PC says it too, and there
  it is refused as before. In one company nothing changes: the subject is everybody's. A late guest who hears the words of
  the beginning again says nothing.
Counters in UI_FACTION_STATUS: `friends=` (records that named another company's rule, alike on every PC), `owners=` (calls
this PC sent for its own player). Other families' calls (orders, trade, names) about player 2's things in such a word are still
the host's PC's and refused.
MEASURED on the kit with it (md-0296m11-gt-fleet-own): player 2's ship followed the list from player 2's own click on (friends=4),
not from player 1's. The mod gives its list out behind a button alone, that word is the clicking player's, and for the other
company's ship it was refused at step 1,699, while the mod's page said "on" to both. So a record that gives a list or a fight
rule to a thing, or takes it off, may name any player's company's thing (`F.GIVEN`, the Lua half's authority; X4's function asks
nobody whose ship it is). A ship a player sits in and everybody else's things stay refused. Counter: `given=`.

## Lost ship replacement (30 Dec)

READ (0.29.6.2 and before): X4's entry "Enable Lost Ship Replacement" of a fleet's leader calls SetFleetManagement (0x1ffc90),
an entry of the UI guard that no family claimed: every player's click was thrown out, the host's too, no fleet came onto X4's
list (the map at 0x6cf1870 the step's fleet pass reads) and no lost ship was ever ordered again. Six claims, at the table's end:
- SetFleetManagement; and the calls about a fleet unit, a lost ship that waits to be built again: RemoveFleetUnit,
  SetFleetUnitCommander, AddFleetUnitSubordinate, SetFleetUnitSubordinateGroupAssignment, ReassignControllableToFleetUnit.
- three letters of the spec: `U` a fleet unit's number, `u` the same or 0, `C` a component or 0 (a byte says which). The number
  goes over the wire as it is: X4 counts it with the counter of the orders, alike on every PC. A record whose number stands in
  no fleet is skipped (gone), one of another company's fleet too (not_owner); the company is the fleet's in the same map.
- the entry shows once md/fleet_reconstitution.xml has seen a yard of the player faction; it now looks for any player's
  company's (native_gate_company_lost_ships.xml).
- "Assign Role" and "Change assignment" about such a ship are open (native_gate_ui_build_core.lua K.UNBLOCK, K.GUARDS) where the
  gate has all the claims (`X4LAN_UI_FACTION.whole`); the native Linux gate has not, and refuses them as before.
The lost ship's loadout ("Edit": SetFleetUnitLoadout) is the build family's: docs/native/history/ui_build.md.

## Position Defence (30 Dec)

READ (0.29.6.2 and before): "Position Defence" of a wing's group, its place dragged on the map and its end
call SetSubordinateGroupProtectedLocation (0x200b50) and ReleaseDetachedSubordinateGroup (0x1fe300), entries
of the UI guard that no family claimed: thrown out for every player, the host too, and nothing was told of it
by "Assign Role" and "Change assignment", which refused that role before. Two claims, at the table's end; the
letter `P` is X4's UIPosRot. The commander is the subject, the slot's company's; the sector is anybody's, but
every PC looks whether it is there (gone: skipped). The role is open where the gate has the claims
(`X4LAN_UI_FACTION.whole`). A place dragged on the map asks once, when it is let go (K.order_drag).

## A fleet's logo (30 Dec)

READ (0.29.6.2 and before): SetFleetLogo (0x1ffb80), by value the UILogo the menu took from X4's list, stood in
the UI guard without a claim: every click thrown out. The claim is by the fleet's leader. The menu sets every
logo clicked at once and the one from before when it is left without a choice, so each click is a record. X4
keeps the file's name and whether it is the player's own (`+0x490`) and has the wing's ships drawn again. A logo of the
player's own is a file of one PC, as with SetPlayerLogo: another PC without that file shows none. A logo without a
file at all (NULL) is refused at the capture and in a record: X4 reads the name without a look.

## Declare war (30 Dec)

READ (0.29.6.2 and before): the faction page's "Declare war" calls SetFactionRelationToPlayerFaction (0x1b7f00) with the
reason "wardeclaration" and -0.32. The entry stands in the UI guard's group of cheats, so the click was thrown out for
every player. The claim takes that one step alone: another reason or value is refused at the capture (`no_war`), and so is
a player's company (`company`), whose war is not a click of this page. Only the other faction's ID is sent.

The call is the Lua half's (`UIFAC_RET_LUA`, X4LAN_UI_FACTION.DEEDS): the native run checks the record and names the
faction. The page's own two looks are made again in the step it is done in, on every PC: at war already
(GetUIRelation, both named, 25 or worse) the step would raise the relation, and a locked relation stays. For players
2 to 8 it runs in the scope of that player (gate.mpp_scope): X4 tells its scripts of a relation at once and as its own
player's (players_property.md, 24 Dec), and they take the ranks and licences that go with it.

## The weapons an attack may use (30 Dec)

READ (0.29.6.2 and before): "Configure weapons" of an attack order, and of the behaviour by default, calls
SetAllowedWeaponSystems (0x224000), an entry of the UI guard's flight group without a claim: thrown out for every player. X4
puts the list together to one word, of the order (`+0x30`) or of the ship (`+0x6b8`). The claim carries the whole list, and
the order by its place in the queue with the count of the player's own orders this PC had seen made (`q`): the queue family's
own way to find an order that came in elsewhere (`uirep_q_map`).

## The pad a stored ship is asked onto (30 Dec)

READ (0.29.6.2 and before): a pad's console, and the page that asks a ship out of a dock's store onto it, call
SetDockingBayReservation (0x1b7d30) every 4 seconds with 5 seconds, so that no other ship lands there meanwhile;
RemoveDockingBayReservation (0x1b65f0) gives the pad back before the ship is asked for. Entries of the UI guard without a
claim: refused every 4 seconds, without a click, each time with a line for the player.

One word holds a pad for 40 seconds of the game on every PC (`+0x370` of the pad is the time it is held until), and
the page is heard again about the same pad after 500 steps: 17 s at 30 steps a second, 25 s where a busy save goes down to
20, always before the hold is over. A page left open sends two to four words a minute. Left without a ship asked for,
the pad is free after 40 seconds at the latest instead of 5; so it is when its player drops out. A pad may be any
station's a ship of the player's is stored at.

## The formation of a wing (30 Dec)

READ (0.29.6.2 and before): both menus that have it (the interact menu's "Change formation", the map's behaviour page) stood in
the block of order entries, and SetFormationShape (0x1b80c0) in the UI guard's fleet group without a claim. The function
puts a word for the leader into the pathing manager's queue and answers with a struct (UIFormationInfo, 40 bytes: the shape and
its radius, roll and ships a line, from the size of the wing), and the page then sets the five formation parameters of every
Escort and SupplyFleet order of the wing with SetOrderParam.

The claim carries the leader and the shape. At its apply the Lua half does what the page does (`R.deeds.SetFormationShape`),
in the scope of the slot's company, from the wing as it stands in that step: every PC asks X4 for the same numbers. The page is
answered with an empty struct (`H`), captured or refused, and leaves its own loop out. Two differences from X4's page: it asks
each order what it is, where the page asks the first one for all; and a ship of the wing another player flies keeps its orders.
