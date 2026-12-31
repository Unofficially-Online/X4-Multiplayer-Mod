# UI missions: history

What was found, and why the code is the way it is. The modules: `players/missions/ui_missions.h` and its Lua surface
`players/missions/ui_missions/ui_missions_lua.h`; the families' Lua half is `tools/dev/native_gate_ui_replay_core.lua`. Newest last.

## 1 Nov 2026: slot 1's missions and conversations replayed

The decision (reports/LOCKSTEP-UI-MISSIONS-20261101.txt, model (a) of its decision section): slot 1's missions and
conversations are replayed on every client; slots 2+ are refused until MD has a player per slot (model (c)). In that
first form the families were off by default, and the guard refused the calls of slots 2+ because MD acts on
`player.entity`, which is slot 1's. Missions per player (`mission_owners.h`) later let slots 2+ capture and apply the
missions family inside their own scope. Conversations stay one manager per process; conversation owners
(`presentation/ui/replay/conversation_owner.h`, `native_gate_conversation_slots`) let other slots start and answer their
own. Both families are now on by default.

## The missions family (op 0x48)

AbortMission, SetActiveMission, MissionBriefingInteractButtonClicked, StartBriefing and StopBriefing are FFI exports the
UI guard hooks (group missions). Each reaches MD at once on the mission's or offer's cue, or sets the mission
manager's active mission (pinned 9.00):

| Export | 9.00 RVA | What it reaches |
|---|---|---|
| AbortMission | 0x175860 | Cue_RaiseCueEvent 0x63b event_mission_aborted |
| StartBriefing | 0x1bbcb0 | 0x63e event_briefing_started (0x11228d0), or 0x641 submission selected |
| StopBriefing | 0x1bc9e0 | 0x63f (0x1122990), or 0x642 |
| MissionBriefingInteractButtonClicked | 0x1b49c0 | 0x640 interact button |
| SetActiveMission | 0x1b7010 | 0x113b760 / 0x113b920 on the manager |

On the clicking client the guard's hook captures the call (which export, the cue as a reference, the briefing's
texture and flag) instead of refusing it, and answers what the menu expects (SetActiveMission: true; the menus do not
read it). Every client calls the export at capture + delay from the probe's frame, in call order with the other
Lua-run events (the replay's bypass: the guard lets it pass). A call of slot k runs inside slot k's call scope of
missions per player, so MD's player is slot k's in what it reaches.

## The conversation family (op 0x49)

StartConversationFromMenu, StartSubConversationFromMenu, ProceedFromMenu, ReturnFromMenu, CancelConversation,
UnsuspendConversation, SelectDialogOption and SelectBackOption are Lua C globals the Lua core wraps by name (the
global's number, then the core's value codec). The four without component arguments are also captured here when a
script reaches the C function past the wrapper (the core UI's dialog menu, or a function value held from before the
arming). SelectDialogOption carries one number, the button, in the core codec's form: count 1, the number tag, the
double's bytes. Applied in the probe's frame through the stock function on every client.

The conversation manager is one per process, updated in U::UniverseFrameUpdate (0x9fdef0 -> ConversationManager::Move
0x1177d60) at game time. StartConversationFromMenu queues a request (+0x1c0) only while the manager is idle (+0x1a0 ==
1, set by X4::GameClient::Init).

Later additions to the family's wire numbers:
- Hiring (16): the Lua core's hire scope around MapMenu.buttonHire (K.HIRE_MONEY). The NPC's fee,
  TransferPlayerMoneyTo the NPC's station, is an event of this family in call order with ProceedFromMenu('g_hire',
  ...). It is a wire number of the op only: no guard entry is claimed for it, because the trade family holds that
  export.
- The answer to a fleet ship's question (17): RaisePlayerInteractionEvent, carried as the notification's sequence
  (`mdv_interaction_seq`, presentation/ui/menus/md_media.h), because an interaction ID is a client's own. The answer
  starts the conversation that follows it. Without conversation owners only player 1 may answer, since that
  conversation is MD's player's. With them any slot gives it, as a start: its apply takes the conversation for its
  slot first (K.ANSWER).
- A mission offer's interaction (19, 18 Dec): the target monitor's click on an offer raises a 'missionoffer
  interaction' (CreateInteractionDescriptor2 with the offer's Lua ID; md.Conversations accepts its param2 with
  accept_offer, and the offer's script opens its conversation and briefing). That ID names no notification, so the
  answer's capture refused it (not_a_question) and the click did nothing for every player. Now an interaction ID
  that is no question is read through X4's handle table (`mdv_offer_interaction`): its first value the text
  'missionoffer interaction', its second a cue value; that cue travels as a reference (1 + 12 bytes), and every
  client raises its own 'missionoffer interaction' for it at the apply (K.OFFER), as the clicking slot: the offer
  claimed for it, the conversation taken for it, in its scope. Any other ID stays refused: a notification's
  question has its own number (17), and the other interactions the UI raises (encyclopedia entries and the like)
  carry no cue. Switch native_gate_offer_monitor (default on; off with Linux players); status `offer_talks=`.

The capture's slot rule, as it stands: slots 2+ are refused, except the missions calls of missions per player and a
conversation's calls of its owner. With conversation owners armed, slot 1 too answers only what it may.

## Cue references

A mission or offer ID is an MD cue's ID in the universe ID map: AbortMission and StartBriefing look it up with
0xced70(map, id, 0) and cast to MD::Cue (vtable 0x2c75170 at offset 0). It travels as the ID and a 32-bit check of
the ID and the cue's script module name (cue +0x160 definition, +0x150 module, +0x18 name). A module that cannot be
read gives no reference, never a guessed check. An ID naming no cue on a client is gone there, the same everywhere
when the worlds agree; a check that differs stops (ui_ref_mismatch, stop 164). The Lua core uses the same reference
for SignalObject's offer argument.

## The managers and the pins

X4::GameClient's mission manager is the pointer at 0x6cf1658 (0x3d0 bytes, constructor 0x1137710). Its offers are a
vector at +0x48..+0x50 of 0x350-byte entries, its missions a vector at +0x60..+0x68 of 0x5d0-byte entries, each with
its ID at +0. The conversation manager is the pointer at 0x38ee230: state at +0x1a0, current conversation at +0x80.

The pins, checked at the arming (9.00), are the code that gives these offsets and events their meaning:

| Pin | 9.00 RVA | What it shows |
|---|---|---|
| AbortMission | 0x175860 | the missions vector +0x60 of 0x5d0, Find(map, id, 0), event 0x63b |
| SetActiveMission | 0x1b7010 | |
| MissionBriefingInteractButtonClicked | 0x1b49c0 | event 0x640 |
| StartBriefing | 0x1bbcb0 | the offers vector +0x48 of 0x350, event 0x641 |
| StopBriefing | 0x1bc9e0 | event 0x642 |
| StartConversationFromMenu | 0x276b01 | queues only while idle: +0x1a0 == 1 |
| the conversation state writer | 0x11784a2 | +0x80 and +0x1a0 |
| the mission manager's creation | 0x12334b0 | stores 0x6cf1658 |
| GameClient::Init | 0x1224bd1 | stores 0x38ee230 |

## The receipt

`|UIMIS_1:` holds, with missions, the manager's offer count and, with conversation, the conversation manager's state
and whether it holds a conversation: a capture or an apply that took on one client only differs there. Mission count
and active mission are rows only (UI_MISSIONS_STATE): the guidance_local feature's own guidance is a mission on one
client by design (reports/LOCKSTEP-UI-REPLAY-20261030.txt, item 14).

## Fail closed

Nothing runs without the families. The arming claims the entries in the guard (dispatch by entry,
docs/LOCKSTEP-REGISTRY.txt section 3); the guard's hook then asks this module first, and it answers "not ours" (refuse
as before) for every call it does not capture. At the replay's first pass the guard must be armed with the families'
groups, so calls of other slots and calls the Lua core does not see are refused.

## 24 Dec 2026: a mission click with dynamic sector loading

What happened: with X4MP_SPLIT_ATTENTION=2 (p1gate-3-01, step 16,175) player 1 took an offer from the board. The event
carried the offer's runtime ID, 2099967. On player 2's PC that ID was nothing ("gone"), so the accept ran on one PC and
the worlds parted; 30 steps later the same the other way round, and again for SetActiveMission. Each PC makes objects
near its own player that the others do not have, so every ID given out after the start differs. The offers themselves
came at the same steps on both PCs; the second had eleven more, the ones a script makes near a player.

Two things follow, both only with sector loading on (`satt_mode` 2; else nothing changed, not a byte on the wire):

1. **A lasting name** (`names_compute.rs`). A cue is named by what is the same on every PC: its script's path key, its
   way up to its root instance, that instance's start (to the six digits a save keeps, so a joiner has the same name),
   and what created it. Several alike: which of how many, in the order they were made. If the numbers differ, the name
   fits none. The runtime ID never travels. The join's own cue key could not be used: it counts the creator's instances,
   and an extra instance near one player shifts that count.
2. **The question first** (`asks_run.rs`). An offer can be on one PC only. A name alone would then still be "gone" on
   the others while the clicking PC takes the mission. So the clicking PC first asks who has it (kind 6 of op 0x48), each
   other PC answers (kind 7), and the click goes out when all of them have it; else it is dropped with a row in the log
   (`not_on_every_pc`, or `no_answer` after 300 steps). Clicks keep their order. A mission every PC has said yes to is
   not asked again. Price: a click on a mission takes about three input delays in place of one, the first time.

The waiting clicks are the clicking PC's own and no part of the simulation; the question and the answer are events like
any other, applied on every PC with the same result, so nothing has to be carried to a joiner.

The answer to a notification's question had the same fault: it went by the number of notifications so far, and in the
same game player 2's PC had one more from step 7,700 on. With sector loading on its number is made of when the
notification started, in whose scope and who calls (`md_media/questions_name.rs`), and the question goes out first as
for a mission, with `QUESTION` as the name's second part.

The accept of an offer is a signal to the person behind it, and that person has another ID on every PC too: the offer's
cue makes them on each PC. The first mission game (24 Dec) asked rightly, and the click after it was "gone" on the other
PC all the same. The signal now travels without the person (`K.offer_signal` in the Lua core); every PC signals the person
of its own offer. The question before an accept is a kind of its own (10), asked every time: a PC that has the offer
without its person says no, and the click goes nowhere on any PC.

## 24 Dec 2026: a click when sectors have owners

With X4MP_SECTOR_OWNER one PC works out a sector and tells the others; sector loading is off then, so everything above
was off as well. Two saves of one step, each from another PC, showed two kinds of difference in the offers after eleven
minutes apart: an offer on one PC only, and the same offer with something else in it (another level or another number of
objectives), which nothing refused: each PC then played a mission of its own. So, whenever a sector has an owner:

1. Missions and offers go by their lasting names and are asked for first, as above. People and talks are not: every PC
   has the people near a player.
2. The question before an accept carries what the offer holds on the clicking PC (`names_find.rs` `content`: type, main
   type, level, reward, each objective's type; no text, for the language differs). Another content is a no, and the
   accept is dropped on every PC (`other content` in the row).
3. Any other click names its objects by runtime ID and identity. An object with an ID of this PC's own list, in a sector
   that has an owner, goes out as nameless (`refs_encode.rs` `NAMELESS`): the click is stale on every PC, the sender's
   too. Every PC knows it from the event's bytes alone. The count is `sown_ck_own` in the step driver's row.

Not covered: an object with a shared ID that the owner has just lost and not told yet; an offer that changes in the few
steps between the answer and the accept.

Wares and people handed over for a mission (`ware_mission_delivery`, `npc_mission_delivery`) signal an object, not an
offer's person. Their question (kind 11) carries the mission and every object the signal names; a PC that lacks one of
them says no. Each PC finds the object by its identity (`uirep_resolve`), so another runtime ID there is no reason.
`C.SignalObjectWithNPCSeedAndMissionID` hands over a person who is no object yet: somebody of a ship's crew, from the hire
map or the crew transfer to a ship of somebody else. Until 30 Dec the guard threw it away for every player, so a mission
"bring us a pilot" could not be finished with one's own crew. It travels as kind 12 of op 0x48 (`persons_hand.rs`): the
mission's cue, the object the person goes to, the ship they are on, their number aboard. Another player's mission is refused
at the click and at the apply. With sector loading on its question is the one above, for both objects, with the person's
number behind them: a PC on which they are not in the ship's own list says no. X4 does nothing for somebody who is not
aboard, so there the mission would stay open while it ends elsewhere. The same is asked just before the call (`:gone`),
for a person who left between the click and its step. The status row counts them: `persons=<sent here>/<run here>`.

The world's one conversation had it as well (24 Dec, found by a reader, not seen in a game): a trader on a station near
player 2 exists on player 2's PC only, so that talk runs there alone, that PC's conversation is busy and player 1's is
free. Player 1's next comm then began on one PC and not on the other. A click that takes the conversation (a start, an
offer's talk, the answer to a question) now asks for it too (kind 8: also "is it free for me"), every time; the answer is
no, yes or busy. Of two clicks within the same steps every PC says yes to the first only, since all see the questions in
the same order: it counts until its click was applied, was refused, or 300 steps passed. That holds for two clicks of one
player too (a reader's model of the clicks: a call to a person only that PC has, then at once one to somebody everybody
has, began the second on the others alone). The clicking PC answers its own question as well.

Hiring a person only one PC has would be paid on that PC alone, so the question for a talk names the person (kind 9: the
component's reference), and a PC that is free but does not have them says so (answer 3). The talk may begin then. Every PC
sees every answer, so all of them know that this talk is not everybody's (`conversation_owner`'s `alone`), and
`talks_verify.rs` holds the one rule for it on the clicking PC: of X4's choices only the goodbye, the two ends of a menu,
the wheel's second page and the details on the map go out; everything else (hiring, money, orders, crew, inventory,
missions, asking for the way, a menu's result, a choice we cannot read) plays the sound and ends the talk in its place
(`person_not_everywhere`). The section a choice leads to is read from X4's conversation (`read_section`).

| choice in X4's standard talk | changes | in such a talk |
|---|---|---|
| goodbye, cancel, finish | nothing but a spoken line | passes |
| more options; the details of a ship or station | nothing | passes |
| work somewhere else, hire, fire, cancel a transfer | money, crew | refused |
| hand over the inventory, a training seminar | inventory, skills | refused |
| join or leave the squad, remove orders, proceed, attack, flee | orders | refused |
| help in a spacesuit, take me there, surrender, drop the cargo | orders, ships, standing | refused |
| back to work, leave the seat, return to the post | the person's own script | refused |
| ask for the way | the player's guidance, a mission | refused |
| trade, missions, every story's and add-on's own choice | money, inventory, missions | refused |

Left open: a conversation that a script starts on one PC alone between the question and the click (some 20 steps), and
what a script does by itself when such a talk begins or ends, which stays on that PC.

A click that goes nowhere plays X4's own sound for it (`ui_target_set_fail`), on the clicking PC; a taken conversation is
also said, with the words of the refusal at the apply. Row UI_ASKED_IN_VAIN.

Not covered: a cue that is neither an offer nor an accepted mission has no name and is refused on the clicking PC.
