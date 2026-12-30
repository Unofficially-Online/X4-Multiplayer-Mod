# Research owner: history

What was found, and why the code is the way it is. The module: `players/factions/research_owner.h`. Newest last.

## 16 Nov 2026: the decision

In coop the group shares one headquarters and what it researched. In factions mode each player's faction has its own
headquarters, and its research is that faction's alone. Blueprints go with research: X4's research add itself gives
the blueprints a research unlocks (0x7220f0 calls the blueprint add), so the two lists have one owner.

## Where X4 keeps the library (9.00)

X4 keeps what "the player" knows in two vectors of U::Player, side by side:

| List | Offset | Entry | Walked by | Added by |
|---|---|---|---|---|
| blueprints | +0x7320 {begin, end, capacity} | 0x40 bytes, the ware first | Player's find 0x721c00 | 0x720e30 |
| research | +0x7338 | 0x38 bytes, the ware first | Player::HasResearched 0x7224a0 | 0x154840 (the research module's finish, MD's add_research, the AddResearch export) |

Player's import and export read and write them as `<blueprints>` and `<research>` of that player's component. Every
stock slot k has its own U::Player (pilot slots), saved with the session, so slot k's player's vectors are where slot
k's faction's library is.

## Exchanging the lists for a scope

X4 code reaches the vectors through whichever player it has: the universe's singleton. That is slot k's player
inside slot k's scope, and X4's own player (player 1) everywhere else: client k's menus and a replayed click run on
player 1, which takes slot k's identity for the call. The right library is put there for the length of that scope by
exchanging the 48 bytes of the two pairs of vectors (player 1 with player k), and exchanged back when it closes.
Nothing is copied: a list that grows inside the scope goes back to its owner as it is.

- Slot k has its own faction (factions mode): in client k's presentation scope (its menus) and in a replayed call's
  faction scope (the trade family: its StartResearch, its LearnBlueprint) player 1 shows player k's library. Slot k's
  own scope (its missions, its plot's add_research) has player k with its own already.
- Slot k is of X4's player faction (coop): in slot k's own scope player k shows player 1's library, so its missions
  read and add to the one shared library. Menus and replayed calls have player 1 with it already.

## A production module credits its owner

A production module's update (ProductionModule::Step 0x761720) asks four times for the module's owner (vtable slot
708, +0x1620) and goes on only when that is g_PlayerFaction, each time with the universe's player:

- posts U::ProductionStartedEvent on it (0x7624bf),
- asks it whether the item is known (0x762592),
- adds a finished research to it (0x762aac; another owner's research is dropped),
- posts U::ProductionFinishedEvent on it (0x762e9f).

An item taken out of its queue (0x7639d0) asks the same way and posts U::ProductionCancelledEvent (0x763d3f). MD hears
`event_player_production_started/_finished/_cancelled` and, from the add, `event_player_research_unlocked`, which the
headquarters plot waits for.

For a module of a slot's own faction the owner call answers g_PlayerFaction, and the call that follows is given that
slot's player in place of the universe's. The events are player k's (X4's delivery brings a slot's player's events to
its own missions inside its scope), the question reads its library, and the add runs on player k inside slot k's scope
where one can be opened, as an add_research of its own mission would. X4's own add, events and notice; only the
player differs.

The first form (16 Nov) exchanged the lists and added on player 1: the right list, but the unlock event was player
1's, heard by player 1's plot and not by the owner's.

Install order: the use sites first. With only an owner question in, a slot's module would reach X4's call with X4's
own player. Restore order: the owner questions first; a use site without its question only passes on.

## Library notices stay the faction's

The scripts nobody owns hear every player (the shared listeners' forward): what slot k's player is told is also
handed to player 1's listeners of the world's scripts. For notices about a library that is slot k's faction's alone
that is wrong: the stock research stories, the diplomacy script, the notifications and the tutorials take "the
player researched X" or "the player got blueprint Y" as the one player faction's and act on player 1's headquarters
and list (the embassy room, a story's next step, a notice on player 1's screen). So an event of these five types on
the player of a slot with an own faction goes to that slot's own cues only:

| Event | GetType (vtable slot 1) | Type |
|---|---|---|
| PlayerResearchAddedEvent (research unlocked) | 0x9745c0 | 0x164 |
| ProductionStartedEvent | 0x974020 | 0x175 |
| ProductionFinishedEvent | 0x974030 | 0x172 |
| ProductionCancelledEvent | 0x974060 | 0x171 |
| PlayerBlueprintAddedEvent | 0x9745d0 | 0x151 |

In coop nothing changes: the library is one and its notices are posted on X4's own player. The types are read from
X4's own getters (`mov eax, type; ret`) and checked at arm; a getter that reads otherwise leaves the forwarding as it
was.

## Receipt

`RSCH_2:<slot>=<research count>.<hash>/<blueprint count>.<hash>;...` (FNV-1a over the ware IDs in order), once any
slot from 2 on has anything; none before, so a session without a library per faction has no part. It joins the pilot
receipt through the inventory family.

## Fail closed

The code regions are pinned by SHA-256 and the ten call sites by their bytes (each use site's rel32 must reach its
expected target). A refused arming leaves X4 as it is and the status says why; the probe then stops the session,
since research would otherwise silently go to nobody.

## 25 Dec 2026: the blueprints beside a save

A slot's blueprints stand in its player object alone. While anybody is on foot the gate has the player objects of the slots
2..N off X4's tree (`pilot_foot_body`), so a save made then has none, and the continue gave the player back what a new one on
their start has. `gate.research_list(k, 1)` gives the blueprints' ware IDs (with their count and the word 'blueprints', which
an older gate does not say); the probe writes them in `SAVE_SLOT_BLUEPRINTS` rows of 50 behind the slot's row before every
save, and `milestone.slot_state` takes them when the save has no object of the player. Measured before the cure: no object of
player 2 in any of five saves with player 1 on foot, and one in all ten with both seated. Not yet played with the rows.

## 26 Dec 2026: the library of who was there, for a player who joins

join-call-0295tj-3r: a third player joins a running game of companies and parts in the first step; of the player part of the
check only `RSCH_2` differs, which the joiner does not have at all. A slot's library stands in its player object, which is in
no save. It is given at step 50 of a round, or fourteen steps after the slot's own handover, and `slot_given` told the joiner
that it had been. The join package carried what each player has in the pockets and nothing of the library. A second player who
joins was not hit: that player's own library comes behind the join, on all PCs alike.

The join's Lua state has the provider `library` now: each slot's blueprints and research in the library's own order. The joiner
gives them in its first step in the slot's scope, as the start's kit is given (`KIT_LIBRARY why=join`), and then the
researchables nobody earns (`KIT_KNOWN why=join`). Researchables a player EARNED are not carried: only that player's own
research menu asks for them. In coop there is one library, X4's player's, and it is in the save.

27 Dec 2026: given without the news of it. `LearnBlueprint` (0x1547c0) and `AddResearch` (0x154840) call X4's two adds with
"not silent", and X4 then tells every script that waits for a blueprint: the joiner's scripts alone would act. X4's own load
adds them silently. `x4/scripts/library_quiet.h` takes the two calls (0x154828, 0x15489e) and says "silent" while the joiner's
library is given (`gate.library_quiet(1)` to `(0)`, on that thread alone); the row is at the end of `KIT_LIBRARY why=join`.
Measured on 0296a: a second join behind player 2's library (given at step 4,530) was sent back in its first step by `RSCH_2`
alone, with the whole world alike; with two players the first join comes before the library and holds.

## 29 Dec 2026: influence and diplomacy agents go with the library

Influence (player + 0x8a488) and the hired agents (+0x8a788, a vector) lie in X4's player object, like the library. Each slot
has an object of its own on every PC, and in slot k's own scope the universe's player is that one: an agent hired there, or
influence a script paid there, went into P_k, which no page of a shared company reads. Read, not seen in a game.

`gate.research_diplomacy(1)` (native_gate_diplomacy_company, on by default) lets both change places with the library, in the
same scopes: in a shared company slot k's scope works on the company's, with a company each client k's page shows its own.
Between the two lies the tree of the gifts a faction is known to like; its nodes point back into their own player object, so
it is not moved: a shared company's gifts stay with the player who found them out.

The two readers' bytes (GetPlayerInfluence 0x22b2e0, the agents' copy 0x741d10) are compared at arm. Status: ` diplomacy=` in the
row: on, off, library_off, open, pins. The tabs of the page hang on a note at the player who hired or answered first:
native_gate_company_agents.xml and native_gate_company_diplomacy.xml give it to all players of a shared company.
