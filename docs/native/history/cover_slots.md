# Cover slots: history

The module: `players/slots/cover_slots.h`. Report: docs/PLAYTEST.md "Cover and stances for players 2..N". Newest last.

## X4's cover (9.00, pinned)

An object has a true owner and a cover owner (Object `+0x348` / `+0x350`, an entity `+0x2c0` / `+0x2c8`); its "owner",
which every relation test reads, is the cover owner when one is set. Setting a controllable's cover (Object slot 722
with notify) goes to its pilot when it has one (Controllable slot 720: the pilot post's entity, P_k inside slot k's
scope), and the pilot's own setter puts the cover on the ship it controls (its vector `+0x308`, notify off) and on
itself: the ship and the player wear the same faction. The player's cover ability is MD's (md/cover.xml
RegisterCoverAbility): a table on the player entity's blackboard, ship -> faction, and a cooldown time. Three readers
ask "the player" (the universe singleton) about it: the ability's faction of a ship (`0x741910`), whether a ship can
take the player's cover (Controllable slot 723: its defaults' flag or that table) and whether the cooldown is over
(CanPlayerActivateCoverAbility). The player's last chosen faction for a ship that may take any cover is U::Player
`+0x8a780`.

## 24-25 Nov: no cover for anyone in a session

Before this module, TOGGLE_COVER (`0x179`) and TOGGLE_STANCE (`0x17d`) were refused for every player (pilot_stock),
and the docked menu's cover button and dropdown (SetObjectCoverFaction, SetPlayerLastCoverFaction) and its stance
dropdown (SetShipStance) were refused by the UI guard: nobody could put a cover on or switch a ship's cloak stance in
a session, player 1 included. Client k's docked menu asked the readers in the presentation scope, whose player is X4's
own (player 1's entity): slot k's ability (on P_k's blackboard, where slot k's story copy put it) never showed, and the
cooldown and the "Cover active as" line were player 1's.

## The design

- Keys: the two keys ride the stock record and their replay runs X4's two cases of U::Player's action handler
  `0x71bac0` for that slot's player (slot 1 canonical, slot k inside its scope, where the singleton is P_k), on every
  client at the same tick: the ship's cover from the ability's faction or the last chosen one, off when the player
  wears one; the next stance of the ship's list. They are restated from the pinned case bytes (`0x71c29c..0x71c4d8`)
  with X4's own calls, so the handler's notice ("Cover activated", "deactivated", "unavailable", the stance's) goes to
  the slot's own client only: X4 shows it on the UI of whoever runs the handler, and here every client runs it.
- Menus: the flight family replays SetObjectCoverFaction, SetPlayerLastCoverFaction and SetShipStance in the slot's
  scope (ui_replay). On a client of slot k >= 2, in its own UI's local phase (the docked menu, the HUD's mission
  ticker, the player name of the menus), the four readers answer for P_k through entry jumps on the four exports. Slot
  1's client, the probe's own frame, an apply and any other thread get X4's function (the entry's first bytes moved to
  a trampoline).
- MD: md/cover.xml's cover ability manager hears every player's ship (the player groups); its lines for the player are
  slot k's in tools/dev/native_gate_player_cover_manager.xml (a diff), and the voice lines run in slot k's scope
  through a signal on P_k (pilot_death's due forward).

## 27 Dec 2026: one player's cover took the others' ships from their menus

While X4's player wears a cover, X4's menus take only the ship the player flies for the company's own (`0x3e88d0`:
`isplayerowned`, so names, orders and everything a menu offers for an own ship), and the standings they show are the
cover's (`0x9f7ef0`, the owner of the player object). The own view exchanged the player's room, ship, target and
company, but not its cover (`+0x2c8`): with player 1 under a cover, player 2's menus knew none of player 2's other ships.
Measured on 0.29.5 in three games, with a company each (md-0295ze-own-1, md-0295ze-own-c1-b) and in one shared company
(md-0295ze-own-s): `isplayerowned` false on player 2's PC for player 2's ship while player 1 wore the cover. And a cover
of player 2's own had no effect in player 2's menus.

Now the scope holds slot k's own cover, like its target and its last ship, and gives slot 1's back at its end. `covers=`
in the PILOT_PRESENT row counts the scopes in which the two were not the same: 0 in a game without a cover.
